import { useTranslation } from "react-i18next";
import wordmark from "../assets/logo.png";
import { useDropTarget } from "../core/dnd";
import {
  BarChart3,
  BookOpen,
  CopyX,
  Folder,
  HeartPulse,
  Inbox,
  Library,
  ListChecks,
  ListMusic,
  ListOrdered,
  PanelLeftClose,
  WandSparkles,
  Radar,
  PanelLeftOpen,
  Settings,
  ShieldAlert,
  Radio,
  SlidersHorizontal,
  Scissors,
  VolumeX,
  Layers,
  Sparkles,
  Disc3,
  type LucideIcon,
} from "lucide-react";

export type ViewId =
  | "library"
  | "inbox"
  | "review"
  | "duplicates"
  | "health"
  | "quarantine"
  | "playlists"
  | "sets"
  | "remaster"
  | "stats"
  | "watch"
  | "folders"
  | "help"
  | "continuous"
  | "studio"
  | "setlist"
  | "djedit"
  | "silence"
  | "structure"
  | "camelot"
  | "settings";

interface NavEntry {
  id: ViewId;
  icon: LucideIcon;
}

const COLLECTION: NavEntry[] = [
  { id: "library", icon: Library },
  { id: "inbox", icon: Inbox },
  { id: "review", icon: ListChecks },
  { id: "duplicates", icon: CopyX },
];

const TOOLS: NavEntry[] = [
  { id: "health", icon: HeartPulse },
  { id: "quarantine", icon: ShieldAlert },
  { id: "playlists", icon: ListMusic },
  { id: "sets", icon: ListOrdered },
  { id: "camelot", icon: Disc3 },
  { id: "continuous", icon: Radio },
  { id: "studio", icon: SlidersHorizontal },
  { id: "remaster", icon: WandSparkles },
  { id: "djedit", icon: Scissors },
  { id: "silence", icon: VolumeX },
  { id: "structure", icon: Layers },
  { id: "watch", icon: Radar },
  { id: "stats", icon: BarChart3 },
  { id: "folders", icon: Folder },
  { id: "help", icon: BookOpen },
];

interface Props {
  current: ViewId;
  onSelect: (v: ViewId) => void;
  collapsed: boolean;
  onToggleCollapsed: () => void;
  /** Arborescence des dossiers, affichée sous « Dossiers ». */
  tree?: React.ReactNode;
  /** Nombre d'éléments à traiter par écran (Inbox, À valider, Doublons). */
  badges?: Partial<Record<ViewId, number>>;
  /** Morceaux glissés depuis le tableau sur « Playlists » ou « Sets » (phase 6). */
  onDropTracks?: (ids: number[]) => void;
  /** Playlists montrées sous « Playlists » : clic pour ouvrir, dépôt de morceaux pour ajouter. */
  playlists?: { id: number; name: string; kind: string }[];
  openPlaylistId?: number | null;
  onOpenPlaylist?: (id: number) => void;
  onDropOnPlaylist?: (id: number, ids: number[]) => void;
}

/** Une playlist dans la barre latérale ; accepte les morceaux glissés si ce n'est pas un filtre. */
function PlaylistItem({ p, open, onOpen, onDrop }: { p: { id: number; name: string; kind: string }; open: boolean; onOpen?: (id: number) => void; onDrop?: (id: number, ids: number[]) => void }) {
  const { t } = useTranslation();
  const accepts = p.kind === "static" && !!onDrop;
  const ref = useDropTarget<HTMLButtonElement>("tracks", (d) => d.kind === "tracks" && onDrop?.(p.id, d.ids), accepts);
  const Icon = p.kind === "smart" ? Sparkles : ListMusic;
  return (
    <button ref={ref} className="nav-item nav-sub" aria-current={open ? "page" : undefined} onClick={() => onOpen?.(p.id)} title={accepts ? t("nav.playlistDrop") : p.name}>
      <Icon size={14} strokeWidth={1.75} aria-hidden />
      <span className="nav-label">{p.name}</span>
    </button>
  );
}

/** Entrée de la barre latérale ; « Playlists » et « Sets » acceptent des morceaux glissés
 * depuis le tableau (glisser-déposer interne, voir core/dnd). */
function NavItem({ entry, current, collapsed, badge, onSelect, onDropTracks }: {
  entry: NavEntry;
  current: ViewId;
  collapsed: boolean;
  badge?: number;
  onSelect: (v: ViewId) => void;
  onDropTracks?: (ids: number[]) => void;
}) {
  const { t } = useTranslation();
  const { id, icon: Icon } = entry;
  const accepts = (id === "playlists" || id === "sets") && !!onDropTracks;
  const ref = useDropTarget<HTMLButtonElement>("tracks", (p) => p.kind === "tracks" && onDropTracks?.(p.ids), accepts);
  return (
    <button
      ref={ref}
      className="nav-item"
      aria-current={current === id ? "page" : undefined}
      onClick={() => onSelect(id)}
      title={collapsed ? t(`nav.${id}`) : accepts ? t("nav.dropHint") : undefined}
    >
      <Icon size={20} strokeWidth={1.75} aria-hidden />
      <span className="nav-label">{t(`nav.${id}`)}</span>
      {!!badge && (
        <span className="nav-badge tabular" aria-label={t("nav.toHandle", { count: badge })}>
          {badge > 999 ? "999+" : badge}
        </span>
      )}
    </button>
  );
}

export function Sidebar({ current, onSelect, collapsed, onToggleCollapsed, tree, badges, onDropTracks, playlists, openPlaylistId, onOpenPlaylist, onDropOnPlaylist }: Props) {
  const { t } = useTranslation();

  const item = (entry: NavEntry) => (
    <NavItem key={entry.id} entry={entry} current={current} collapsed={collapsed} badge={badges?.[entry.id]} onSelect={onSelect} onDropTracks={onDropTracks} />
  );

  return (
    <nav className="sidebar" aria-label={t("app.name")}>
      <div className="sidebar-header" data-tauri-drag-region>
        <span className="app-name" data-tauri-drag-region>
          <img className="app-wordmark brand-img" src={wordmark} alt={t("app.name")} title={t("app.creator")} />
        </span>
        <button
          className="icon-btn"
          onClick={onToggleCollapsed}
          aria-label={collapsed ? t("nav.expand") : t("nav.collapse")}
          title={collapsed ? t("nav.expand") : t("nav.collapse")}
        >
          {collapsed ? <PanelLeftOpen size={20} aria-hidden /> : <PanelLeftClose size={20} aria-hidden />}
        </button>
      </div>

      <div className="sidebar-scroll">
      <div className="sidebar-section">
        <div className="sidebar-section-title">{t("nav.sectionCollection")}</div>
        {COLLECTION.map(item)}
      </div>
      <div className="sidebar-section">
        <div className="sidebar-section-title">{t("nav.sectionTools")}</div>
        {TOOLS.map((entry) =>
          entry.id === "playlists" && !collapsed && playlists?.length ? (
            <div key={entry.id}>
              {item(entry)}
              <div className="nav-sublist">
                {playlists.filter((p) => p.kind !== "set").map((p) => (
                  <PlaylistItem key={p.id} p={p} open={openPlaylistId === p.id && current === "library"} onOpen={onOpenPlaylist} onDrop={onDropOnPlaylist} />
                ))}
              </div>
            </div>
          ) : (
            item(entry)
          ),
        )}
        {!collapsed && tree}
      </div>
      </div>

      <div className="sidebar-footer">{item({ id: "settings", icon: Settings })}</div>
    </nav>
  );
}
