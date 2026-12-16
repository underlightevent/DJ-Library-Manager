import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAction } from "../core/keys";
import { useShortcutText } from "./Shortcuts";
import { Globe, ListTodo, Loader2, Moon, MoreHorizontal, PanelRight, PenLine, Search, Sun, X, ArrowUpCircle } from "lucide-react";
import type { ResolvedTheme } from "../core/theme";
import type { TaskInfo } from "../core/library";
import { TasksPanel } from "./TasksPanel";
import { UniversalSearch } from "./UniversalSearch";

export interface MoreAction {
  id: string;
  label: string;
  /** Raccourci affiché (registre d'actions). */
  hint?: string;
  disabled?: boolean;
  run: () => void;
}

/** Menu « … » rangé par thème ; une action qui n'est dans aucun groupe va dans le dernier. */
const GROUPS: { id: string; actions: string[] }[] = [
  { id: "tags", actions: ["clean", "parse", "swap", "copy", "paste", "tags", "languages", "latin", "dates"] },
  { id: "analyze", actions: ["analyze", "analyze-qs", "bpmtap", "similar", "transition"] },
  { id: "create", actions: ["remaster", "djedit", "stems", "convert"] },
  { id: "play", actions: ["playlist-add", "import-playlist", "continuous"] },
  { id: "files", actions: ["reveal", "export-to", "usb", "usbcheck", "cloud-free", "quarantine"] },
  { id: "app", actions: [] },
];

function grouped(list: MoreAction[]) {
  const known = new Set(GROUPS.flatMap((g) => g.actions));
  return GROUPS.map((g) => ({
    id: g.id,
    items: g.id === "app" ? list.filter((a) => !known.has(a.id)) : g.actions.flatMap((id) => list.filter((a) => a.id === id)),
  })).filter((g) => g.items.length > 0);
}

interface Props {
  /** Nouvelle version trouvée au démarrage (pastille cliquable), sinon null. */
  updateVersion?: string | null;
  onOpenUpdate?: () => void;
  onSearchOnline: () => void;
  /** Recherches en attente dans la file, et coupure détectée par le cœur. */
  onlineQueued: number;
  onlineCoreOffline: boolean;
  onRename: () => void;
  renameDisabled: boolean;
  moreActions: MoreAction[];
  search: string;
  onSearchChange: (s: string) => void;
  resolvedTheme: ResolvedTheme;
  onToggleTheme: () => void;
  detailOpen: boolean;
  onToggleDetail: () => void;
  tasks: TaskInfo[];
  runningTasks: number;
  modKey: string;
  /** Recherche universelle (lot B1). */
  onPlayTrack: (id: number) => void;
  onToast: (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
  previewBlocked?: () => boolean;
  onApplyFilters?: (patch: Partial<import("../core/library").LibraryQuery>) => void;
  onImportLink?: (url: string) => void;
}

function useOnline() {
  const [online, setOnline] = useState(navigator.onLine);
  useEffect(() => {
    const on = () => setOnline(true);
    const off = () => setOnline(false);
    window.addEventListener("online", on);
    window.addEventListener("offline", off);
    return () => {
      window.removeEventListener("online", on);
      window.removeEventListener("offline", off);
    };
  }, []);
  return online;
}

export function TopBar(p: Props) {
  const { t } = useTranslation();
  const online = useOnline();
  const [tasksOpen, setTasksOpen] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const [uOpen, setUOpen] = useState(false);
  const themeLabel = p.resolvedTheme === "dark" ? t("topbar.themeToLight") : t("topbar.themeToDark");

  // Raccourci (registre) : aller dans la recherche.
  useAction("search.focus", () => {
    searchRef.current?.focus();
    searchRef.current?.select();
  });
  const sc = useShortcutText();

  return (
    <header className="topbar" data-tauri-drag-region>
      <div className="search-wrap">
      <label className="search">
        <Search size={16} aria-hidden />
        <span className="visually-hidden">{t("topbar.searchPlaceholder")}</span>
        <input
          ref={searchRef}
          type="text"
          spellCheck={false}
          placeholder={`${t("topbar.searchPlaceholder")} (${sc("search.focus")})`}
          value={p.search}
          onChange={(e) => {
            p.onSearchChange(e.target.value);
            setUOpen(true);
          }}
          onFocus={() => setUOpen(true)}
          onBlur={() => setUOpen(false)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              if (uOpen && p.search) {
                setUOpen(false);
                return;
              }
              p.onSearchChange("");
              (e.target as HTMLInputElement).blur();
            }
          }}
        />
        {p.search && (
          <button className="icon-btn small" onClick={() => p.onSearchChange("")} aria-label={t("topbar.clearSearch")}>
            <X size={14} aria-hidden />
          </button>
        )}
      </label>
      <UniversalSearch
        text={p.search}
        open={uOpen}
        onClose={() => setUOpen(false)}
        onPlayTrack={(id) => {
          setUOpen(false);
          p.onPlayTrack(id);
        }}
        onShowAll={() => {
          setUOpen(false);
          searchRef.current?.blur();
        }}
        onToast={p.onToast}
        previewBlocked={p.previewBlocked}
        onApplyFilters={(patch) => {
          setUOpen(false);
          p.onApplyFilters?.(patch);
        }}
        onImportLink={(u) => {
          setUOpen(false);
          p.onImportLink?.(u);
        }}
      />
      </div>

      <button className="btn" aria-label={t("topbar.searchOnline")} onClick={p.onSearchOnline} disabled={p.renameDisabled} title={`${t("topbar.searchOnline")} (${p.modKey}+L)`}>
        <Globe size={16} aria-hidden />
        <span className="btn-text">{t("topbar.searchOnline")}</span>
      </button>
      <button className="btn" aria-label={t("topbar.rename")} onClick={p.onRename} disabled={p.renameDisabled} title={`${t("topbar.rename")} (${p.modKey}+R)`}>
        <PenLine size={16} aria-hidden />
        <span className="btn-text">{t("topbar.rename")}</span>
      </button>
      <div className="popover-anchor">
        <button className="icon-btn" onClick={() => setMoreOpen((o) => !o)} aria-label={t("topbar.more")} aria-expanded={moreOpen} title={t("topbar.more")}>
          <MoreHorizontal size={20} aria-hidden />
        </button>
        {moreOpen && (
          <>
            <div className="menu-backdrop" onClick={() => setMoreOpen(false)} />
            <div className="menu more-menu" role="menu">
              {grouped(p.moreActions).map((g) => (
              <div key={g.id} role="group" aria-label={t(`topbar.groups.${g.id}`)} className="menu-group">
              <div className="menu-title">{t(`topbar.groups.${g.id}`)}</div>
              {g.items.map((a) => (
                <button
                  key={a.id}
                  role="menuitem"
                  className="menu-item"
                  disabled={a.disabled}
                  onClick={() => {
                    setMoreOpen(false);
                    a.run();
                  }}
                >
                  {a.label}
                  {(a.hint ?? sc(`menu.${a.id}`)) && <kbd className="menu-kbd">{a.hint ?? sc(`menu.${a.id}`)}</kbd>}
                </button>
              ))}
              </div>
              ))}
            </div>
          </>
        )}
      </div>

      <div className="topbar-spacer drag-region" data-tauri-drag-region />

      {p.updateVersion && (
        <button className="btn btn-small update-pill" onClick={p.onOpenUpdate} title={t("update.available", { version: p.updateVersion })}>
          <ArrowUpCircle size={14} aria-hidden /> {t("update.pill", { version: p.updateVersion })}
        </button>
      )}
      <span className="status-pill" role="status" title={p.onlineQueued ? t("topbar.queueHint") : undefined}>
        <span className={`status-dot ${online && !p.onlineCoreOffline ? "online" : "offline"}`} aria-hidden />
        {online && !p.onlineCoreOffline ? t("topbar.online") : t("topbar.offline")}
        {p.onlineQueued > 0 && <span className="tabular"> · {t("topbar.queued", { count: p.onlineQueued })}</span>}
      </span>

      <div className="popover-anchor">
        <button
          className={`icon-btn ${p.runningTasks ? "active" : ""}`}
          onClick={() => setTasksOpen((o) => !o)}
          aria-label={t("topbar.tasks")}
          aria-expanded={tasksOpen}
          title={t("topbar.tasks")}
        >
          {p.runningTasks ? <Loader2 size={20} className="spin" aria-hidden /> : <ListTodo size={20} aria-hidden />}
        </button>
        {tasksOpen && <TasksPanel list={p.tasks} onClose={() => setTasksOpen(false)} />}
      </div>
      <button className="icon-btn" onClick={p.onToggleTheme} aria-label={themeLabel} title={themeLabel}>
        {p.resolvedTheme === "dark" ? <Sun size={20} aria-hidden /> : <Moon size={20} aria-hidden />}
      </button>
      <button
        className="icon-btn"
        onClick={p.onToggleDetail}
        aria-pressed={p.detailOpen}
        aria-label={t("topbar.toggleDetail")}
        title={`${t("topbar.toggleDetail")} (${p.modKey}+I)`}
      >
        <PanelRight size={20} aria-hidden />
      </button>
    </header>
  );
}
