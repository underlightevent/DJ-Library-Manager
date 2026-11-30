import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowLeftRight, Copy, Search, X } from "lucide-react";
import { emptyQuery, type LibraryQuery, type RootInfo, type SortKey } from "../core/library";
import { useLibrary } from "../core/useLibrary";
import { playlistsList, type Playlist } from "../core/rekordbox";
import { wishlistList, type WishItem } from "../core/watch";
import { TrackTable } from "./table/TrackTable";
import { QuickFilters } from "./QuickFilters";

/** Source d'un panneau de la vue partagée. */
export type PanelSource =
  | { kind: "library" }
  | { kind: "playlist"; id: number; name: string; plKind: string }
  | { kind: "folder"; volumeId: number; relPath: string; name: string }
  | { kind: "inbox" }
  | { kind: "wishlist" };

export interface SplitState {
  open: boolean;
  /** Empilé (l'un sous l'autre) au lieu de côte à côte. */
  stacked: boolean;
  /** Part du premier panneau (0,2 à 0,8). */
  ratio: number;
  source: PanelSource;
  query: LibraryQuery;
}

const KEY = "split.layout.v1";

export function loadSplit(): SplitState {
  const def: SplitState = { open: false, stacked: false, ratio: 0.5, source: { kind: "library" }, query: emptyQuery };
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? { ...def, ...(JSON.parse(raw) as Partial<SplitState>), query: { ...emptyQuery, ...((JSON.parse(raw) as Partial<SplitState>).query ?? {}) } } : def;
  } catch {
    return def;
  }
}

export function saveSplit(s: SplitState) {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    /* simple confort */
  }
}

/** Requête d'un panneau selon sa source. */
export function sourceQuery(src: PanelSource, q: LibraryQuery, roots: RootInfo[]): LibraryQuery {
  switch (src.kind) {
    case "playlist":
      return { ...q, playlist: src.id };
    case "folder":
      return { ...q, folder: [src.volumeId, src.relPath] };
    case "inbox": {
      const inbox = roots.find((r) => r.kind === "inbox");
      return { ...q, rootId: inbox?.id ?? -1 };
    }
    default:
      return q;
  }
}

/** Source équivalente d'une requête (pour « Afficher dans l'autre panneau »). */
export function sourceOf(q: LibraryQuery, playlists: Playlist[], roots: RootInfo[]): PanelSource {
  if (q.playlist != null) {
    const p = playlists.find((x) => x.id === q.playlist);
    return { kind: "playlist", id: q.playlist, name: p?.name ?? "…", plKind: p?.kind ?? "static" };
  }
  if (q.folder) return { kind: "folder", volumeId: q.folder[0], relPath: q.folder[1], name: q.folder[1].split("/").pop() || "/" };
  if (q.rootId != null && roots.find((r) => r.id === q.rootId)?.kind === "inbox") return { kind: "inbox" };
  return { kind: "library" };
}

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

interface Props {
  state: SplitState;
  onChange: (s: SplitState) => void;
  roots: RootInfo[];
  active: boolean;
  onFocus: () => void;
  selection: Set<number>;
  onSelectionChange: (s: Set<number>) => void;
  onPlay: (id: number) => void;
  onRowContextMenu: (x: number, y: number) => void;
  density: "compact" | "comfortable";
  keyNotation: "camelot" | "musical";
  onDropTracks: (ids: number[], index: number, ev: MouseEvent, from: string | undefined, query: LibraryQuery, shown: number[]) => void;
  onSwap: () => void;
  onShowInOther: () => void;
  onClose: () => void;
  onToast: Toast;
}

/** Second panneau de la vue partagée (lot C1) : sa source, sa recherche, ses filtres, son tri
 * et ses colonnes. */
export function SplitPanel(p: Props) {
  const { t } = useTranslation();
  const { state } = p;
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [wish, setWish] = useState<WishItem[]>([]);
  useEffect(() => {
    void playlistsList().then(setPlaylists).catch(() => {});
  }, [state.source]);
  useEffect(() => {
    if (state.source.kind === "wishlist") void wishlistList().then(setWish).catch(() => {});
  }, [state.source]);
  const query = sourceQuery(state.source, state.query, p.roots);
  const lib = useLibrary(state.source.kind === "wishlist" ? { ...emptyQuery, playlist: -1 } : query);
  const setQuery = (patch: Partial<LibraryQuery>) => p.onChange({ ...state, query: { ...state.query, ...patch } });
  const srcValue =
    state.source.kind === "playlist" ? `p:${state.source.id}` : state.source.kind === "folder" ? `f:${state.source.volumeId}:${state.source.relPath}` : state.source.kind;
  const pick = (v: string) => {
    let source: PanelSource = { kind: "library" };
    if (v.startsWith("p:")) {
      const pl = playlists.find((x) => x.id === Number(v.slice(2)));
      if (pl) source = { kind: "playlist", id: pl.id, name: pl.name, plKind: pl.kind };
    } else if (v.startsWith("f:")) {
      const [, vol, ...rest] = v.split(":");
      const rel = rest.join(":");
      source = { kind: "folder", volumeId: Number(vol), relPath: rel, name: rel.split("/").pop() || "/" };
    } else if (v === "inbox" || v === "wishlist") source = { kind: v };
    p.onChange({ ...state, source, query: { ...emptyQuery, search: state.query.search } });
  };
  const folderRoots = p.roots.filter((r) => r.kind !== "inbox");
  return (
    <section className={`split-panel${p.active ? " active" : ""}`} onMouseDown={p.onFocus} aria-label={t("split.panelB")}>
      <div className="split-head">
        <select className="text-input" value={srcValue} onChange={(e) => pick(e.target.value)} aria-label={t("split.source")}>
          <option value="library">{t("split.sources.library")}</option>
          <option value="inbox">{t("split.sources.inbox")}</option>
          <option value="wishlist">{t("split.sources.wishlist")}</option>
          {playlists.length > 0 && (
            <optgroup label={t("split.sources.playlists")}>
              {playlists.map((pl) => (
                <option key={pl.id} value={`p:${pl.id}`}>
                  {pl.kind === "set" ? "♫ " : pl.kind === "smart" ? "⚙ " : ""}
                  {pl.name}
                </option>
              ))}
            </optgroup>
          )}
          {folderRoots.length > 0 && (
            <optgroup label={t("split.sources.folders")}>
              {folderRoots.map((r) => (
                <option key={r.id} value={`f:${r.volumeId}:${r.relPath}`}>{r.path ?? `${r.volumeLabel}/${r.relPath}`}</option>
              ))}
              {state.source.kind === "folder" && !folderRoots.some((r) => r.volumeId === (state.source as { volumeId: number }).volumeId && r.relPath === (state.source as { relPath: string }).relPath) && (
                <option value={srcValue}>{state.source.name}</option>
              )}
            </optgroup>
          )}
        </select>
        <label className="search split-search">
          <Search size={14} aria-hidden />
          <input
            type="text"
            value={state.query.search}
            placeholder={t("split.search")}
            aria-label={t("split.search")}
            onChange={(e) => setQuery({ search: e.target.value })}
          />
        </label>
        <span className="muted small tabular">{t("library.count", { count: lib.ids.length, formatted: String(lib.ids.length) })}</span>
        <span className="spacer" />
        <button className="icon-btn" onClick={p.onSwap} title={t("split.swap")} aria-label={t("split.swap")} disabled={state.source.kind === "wishlist"}>
          <ArrowLeftRight size={16} aria-hidden />
        </button>
        <button className="icon-btn" onClick={p.onShowInOther} title={t("split.showInOther")} aria-label={t("split.showInOther")} disabled={state.source.kind === "wishlist"}>
          <Copy size={16} aria-hidden />
        </button>
        <button className="icon-btn" onClick={p.onClose} title={t("split.close")} aria-label={t("split.close")}>
          <X size={16} aria-hidden />
        </button>
      </div>
      {state.source.kind === "wishlist" ? (
        <div className="split-wishlist">
          <p className="hint small">{t("split.wishlistHint")}</p>
          <ul>
            {wish
              .filter((w) => !state.query.search || `${w.title} ${w.artists.join(" ")}`.toLowerCase().includes(state.query.search.toLowerCase()))
              .map((w) => (
                <li key={w.id}>
                  <strong>{w.title}</strong>
                  {w.version ? ` (${w.version})` : ""} <span className="muted">— {w.artists.join(", ")}</span>
                  <span className="match-badge">{t(`universal.wishStatus.${w.status}`)}</span>
                </li>
              ))}
          </ul>
        </div>
      ) : (
        <>
          <QuickFilters query={state.query} onChange={(patch) => setQuery(patch)} onToast={p.onToast} />
          <TrackTable
            ids={lib.ids}
            rows={lib.rows}
            staleRows={lib.staleRows}
            rowsVersion={lib.rowsVersion}
            onNeedRows={lib.needRows}
            sort={state.query.sort}
            onSortChange={(sort: SortKey[]) => setQuery({ sort })}
            selection={p.selection}
            onSelectionChange={(s) => p.onSelectionChange(s)}
            onActivate={p.onPlay}
            onRowContextMenu={p.onRowContextMenu}
            density={p.density}
            keyNotation={p.keyNotation}
            columnsKey="table.columns.split"
            dragFrom="b"
            onDropTracks={(ids, index, ev, from) => p.onDropTracks(ids, index, ev, from, query, lib.ids)}
          />
        </>
      )}
    </section>
  );
}
