import { askConfirm } from "../core/dialogs";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { consumeDragClick, startDrag, useDropTarget } from "../core/dnd";
import { useTranslation } from "react-i18next";
import { Check, ChevronDown, ChevronRight, CornerLeftUp, Download, Pencil, Plus, Trash2, Upload, X } from "lucide-react";
import {
  genreAccept,
  genreAdd,
  genreDelete,
  genreProposals,
  genreRefuse,
  genreRename,
  genreSetParent,
  genreTree,
  genreTreeExport,
  genreTreeImport,
  type GenreNode,
  type GenreProposal,
} from "../core/genres";
import { onEvent } from "../core/library";
import { pickSave } from "../core/rekordbox";
import { pickTextFile, readTextFile, writeTextFile } from "../core/files";
import { isCoreError } from "../core/api";
import { HelpTip } from "./HelpUi";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Ligne de l'arbre : se glisse, et reçoit un autre genre (glisser-déposer interne : celui du
 * système ne marche pas dans la fenêtre sous Windows). */
function GenreRow({ name, level, onMove, children }: { name: string; level: number; onMove: (genre: string) => void; children: ReactNode }) {
  const ref = useDropTarget<HTMLDivElement>("genre", (p) => p.kind === "genre" && onMove(p.name));
  return (
    <div
      ref={ref}
      className="genre-row"
      style={{ paddingLeft: 8 + level * 20 }}
      onMouseDown={(e) => {
        if (!(e.target as HTMLElement).closest("button, input")) startDrag(e, () => ({ kind: "genre", name }), () => name);
      }}
      onClickCapture={(e) => {
        if (consumeDragClick()) e.stopPropagation();
      }}
    >
      {children}
    </div>
  );
}

/** Réglages › Genres : l'arbre des genres (famille, genre, sous-genre), les propositions de
 * rattachement à valider, le renommage et la fusion (tags corrigés, annulable). */
export function GenresSettings({ onToast }: { onToast: Toast }) {
  const { t, i18n } = useTranslation();
  const [nodes, setNodes] = useState<GenreNode[]>([]);
  const [props, setProps] = useState<GenreProposal[]>([]);
  const [name, setName] = useState("");
  const [editing, setEditing] = useState<{ old: string; value: string; apply: boolean } | null>(null);
  const [filter, setFilter] = useState("");
  const [open, setOpen] = useState<Set<string>>(new Set());
  const nf = new Intl.NumberFormat(i18n.language);
  const refresh = () => {
    void genreTree().then(setNodes).catch(() => {});
    void genreProposals().then(setProps).catch(() => {});
    window.dispatchEvent(new Event("genres:changed"));
  };
  useEffect(refresh, []);
  useEffect(() => onEvent("library:changed", refresh), []);
  useEffect(() => onEvent("settings:changed", refresh), []);

  const children = useMemo(() => {
    const m = new Map<string, GenreNode[]>();
    for (const n of nodes) {
      const k = n.parent ? fold(n.parent) : "";
      m.set(k, [...(m.get(k) ?? []), n]);
    }
    for (const l of m.values()) l.sort((a, b) => a.name.localeCompare(b.name, i18n.language));
    return m;
  }, [nodes, i18n.language]);

  const fail = (e: unknown) => {
    const code = isCoreError(e) ? e.detail : "";
    onToast(code.includes("genre_loop") ? t("genreTree.loop") : code.includes("genre_depth") ? t("genreTree.depth") : t("errors.internal"), undefined, "error");
  };
  const add = async () => {
    if (!name.trim()) return;
    const kept = await genreAdd(name);
    onToast(t("genres.added", { name: kept }));
    setName("");
    refresh();
  };
  const save = async () => {
    if (!editing || !editing.value.trim()) return;
    const target = nodes.find((n) => fold(n.name) === fold(editing.value.trim()) && n.name !== editing.old);
    const source = nodes.find((n) => n.name === editing.old);
    // Fusion : aperçu du nombre de morceaux corrigés avant d'écrire.
    if (target && !(await askConfirm({ title: t("genreTree.mergeTitle"), text: t("genreTree.mergeConfirm", { from: editing.old, to: target.name, count: source?.count ?? 0 }), okLabel: t("genreTree.mergeOk") }))) return;
    const n = await genreRename(editing.old, editing.value, editing.apply);
    onToast(editing.apply ? t("genres.renamedApplied", { count: n }) : t("genres.renamed"));
    setEditing(null);
    refresh();
  };
  const move = async (genre: string, parent: string | null) => {
    if (parent && fold(parent) === fold(genre)) return;
    try {
      await genreSetParent(genre, parent);
      if (parent) setOpen((o) => new Set(o).add(fold(parent)));
      refresh();
    } catch (e) {
      fail(e);
    }
  };
  const accept = async (list: GenreProposal[]) => {
    const n = await genreAccept(list.map((p) => [p.genre, p.parent]));
    onToast(t("genreTree.accepted", { count: n }));
    for (const p of list) setOpen((o) => new Set(o).add(fold(p.parent)));
    refresh();
  };
  const refuse = async (p: GenreProposal) => {
    await genreRefuse(p.genre, p.parent);
    refresh();
  };
  const exportTree = async () => {
    const p = await pickSave(t("genreTree.export"), "genres.json", "json", "JSON");
    if (!p) return;
    await writeTextFile(p, await genreTreeExport());
    onToast(t("genreTree.exported"));
  };
  const importTree = async () => {
    const p = await pickTextFile(t("genreTree.import"), "json");
    if (!p) return;
    try {
      const n = await genreTreeImport(await readTextFile(p));
      onToast(t("genreTree.imported", { count: n }));
      refresh();
    } catch {
      onToast(t("genreTree.badFile"), undefined, "error");
    }
  };

  /** Suppression ; « Annuler » rend aussi le genre à sa famille et lui rend ses sous-genres. */
  const remove = async (n: GenreNode) => {
    const kids = (children.get(fold(n.name)) ?? []).map((k) => k.name);
    try {
      await genreDelete(n.name);
    } catch (e) {
      fail(e);
      return;
    }
    refresh();
    const restore = async () => {
      const name = await genreAdd(n.name);
      if (n.parent) await genreSetParent(name, n.parent);
      for (const k of kids) await genreSetParent(k, name);
    };
    onToast(t("genres.deleted", { name: n.name }), { label: t("common.undo"), run: () => void restore().catch(fail).finally(refresh) });
  };

  const filtering = filter.trim() !== "";
  const matches = (n: GenreNode): boolean => fold(n.name).includes(fold(filter)) || (children.get(fold(n.name)) ?? []).some(matches);

  const row = (n: GenreNode, level: number) => {
    const kids = children.get(fold(n.name)) ?? [];
    const isOpen = filtering || open.has(fold(n.name));
    if (filtering && !matches(n)) return null;
    return (
      <li key={n.name} role="treeitem" aria-level={level + 1} aria-expanded={kids.length ? isOpen : undefined}>
        {editing?.old === n.name ? (
          <div className="genre-row editing" style={{ paddingLeft: 8 + level * 20 }}>
            <input className="text-input" autoFocus value={editing.value} onChange={(e) => setEditing({ ...editing, value: e.target.value })} onKeyDown={(e) => e.key === "Enter" && void save()} aria-label={t("genres.rename")} />
            {n.count > 0 && (
              <label className="small">
                <input type="checkbox" checked={editing.apply} onChange={(e) => setEditing({ ...editing, apply: e.target.checked })} /> {t("genres.applyTracks", { count: n.count })}
              </label>
            )}
            <span className="small muted">{t("genreTree.mergeHint")}</span>
            <button className="icon-btn" onClick={() => void save()} aria-label={t("common.ok")} title={t("common.ok")}><Check size={16} aria-hidden /></button>
            <button className="icon-btn" onClick={() => setEditing(null)} aria-label={t("common.cancel")} title={t("common.cancel")}><X size={16} aria-hidden /></button>
          </div>
        ) : (
          <GenreRow name={n.name} level={level} onMove={(g) => void move(g, n.name)}>
            {kids.length > 0 ? (
              <button
                className="icon-btn"
                aria-label={isOpen ? t("genreTree.collapse") : t("genreTree.expand")}
                onClick={() => setOpen((o) => {
                  const s = new Set(o);
                  if (s.has(fold(n.name))) s.delete(fold(n.name));
                  else s.add(fold(n.name));
                  return s;
                })}
              >
                {isOpen ? <ChevronDown size={14} aria-hidden /> : <ChevronRight size={14} aria-hidden />}
              </button>
            ) : (
              <span className="genre-spacer" />
            )}
            <span className="genre-name">{n.name}</span>
            <span className="small muted tabular" title={t("genreTree.totalHint")}>
              {kids.length ? t("genreTree.total", { n: nf.format(n.total), own: nf.format(n.count) }) : t("genres.count", { count: n.count, n: nf.format(n.count) })}
            </span>
            <span className="spacer" />
            {n.parent && (
              <button className="icon-btn" onClick={() => void move(n.name, null)} aria-label={t("genreTree.detach")} title={t("genreTree.detach")}><CornerLeftUp size={14} aria-hidden /></button>
            )}
            <button className="icon-btn" onClick={() => setEditing({ old: n.name, value: n.name, apply: true })} aria-label={t("genres.rename")} title={t("genreTree.renameHint")}><Pencil size={14} aria-hidden /></button>
            <button
              className="icon-btn"
              onClick={() => void remove(n)}
              aria-label={t("genres.delete")}
              title={t("genres.deleteHint")}
            >
              <Trash2 size={14} aria-hidden />
            </button>
          </GenreRow>
        )}
        {kids.length > 0 && isOpen && <ul role="group">{kids.map((k) => row(k, level + 1))}</ul>}
      </li>
    );
  };

  const roots = children.get("") ?? [];
  const top = useDropTarget<HTMLUListElement>("genre", (p) => p.kind === "genre" && void move(p.name, null));
  return (
    <section>
      <h2>{t("genres.title")}</h2>
      <p className="hint">{t("genres.hint")} {t("genreTree.hint")}</p>

      {props.length > 0 && (
        <div className="genre-proposals" role="region" aria-label={t("genreTree.proposals")}>
          <div className="row-between">
            <h3>{t("genreTree.proposals")} <span className="nav-badge tabular">{props.length}</span> <HelpTip id="genreProposals" /></h3>
            <button className="btn btn-small btn-primary" onClick={() => void accept(props)}>{t("genreTree.acceptAll")}</button>
          </div>
          <p className="hint small">{t("genreTree.proposalsHint")}</p>
          <ul>
            {props.map((p) => (
              <li key={`${p.genre}>${p.parent}`}>
                <span>
                  <strong>{p.genre}</strong> → {p.parent}
                  <span className="small muted"> · {t(`genreTree.reason.${p.reason}`)} · {t("genres.count", { count: p.count, n: nf.format(p.count) })}</span>
                </span>
                <span className="spacer" />
                <button className="btn btn-small" onClick={() => void accept([p])}>{t("genreTree.accept")}</button>
                <button className="btn btn-small" onClick={() => void refuse(p)}>{t("genreTree.refuse")}</button>
              </li>
            ))}
          </ul>
        </div>
      )}

      <div className="folder-actions">
        <input
          className="text-input"
          value={name}
          placeholder={t("genres.newPlaceholder")}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void add()}
          aria-label={t("genres.newPlaceholder")}
        />
        <button className="btn" onClick={() => void add()} disabled={!name.trim()}>
          <Plus size={14} aria-hidden /> {t("genres.add")}
        </button>
        <span className="spacer" />
        <input className="text-input" value={filter} placeholder={t("genres.filter")} onChange={(e) => setFilter(e.target.value)} aria-label={t("genres.filter")} />
        <button className="btn btn-small" onClick={() => void exportTree()}><Download size={14} aria-hidden /> {t("genreTree.export")}</button>
        <button className="btn btn-small" onClick={() => void importTree()}><Upload size={14} aria-hidden /> {t("genreTree.import")}</button>
      </div>
      <p className="hint small">{t("genreTree.dragHint")}</p>
      <ul ref={top} className="genre-list genre-tree" role="tree" aria-label={t("genres.title")}>
        {roots.map((n) => row(n, 0))}
      </ul>
      {nodes.length === 0 && <p className="muted small">{t("genres.empty")}</p>}
    </section>
  );
}
