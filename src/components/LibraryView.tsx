import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { tagsList, type UserTag } from "../core/djtools";
import { librarySuggest, onEvent } from "../core/library";
import { Columns2, FolderPlus, SearchX, Unplug } from "lucide-react";
import type { LibraryQuery, RootInfo, SortKey, TrackRow, VolumeStatus } from "../core/library";
import { TrackTable } from "./table/TrackTable";
import { QuickFilters } from "./QuickFilters";


/** Tris proposés dans la barre de filtres (le tableau permet aussi de cliquer sur les colonnes). */
const SORT_PRESETS: Record<string, SortKey[]> = {
  none: [],
  ratingDesc: [
    { field: "rating", desc: true },
    { field: "mainArtist", desc: false },
    { field: "title", desc: false },
  ],
  ratingAsc: [
    { field: "rating", desc: false },
    { field: "mainArtist", desc: false },
    { field: "title", desc: false },
  ],
  recent: [{ field: "added", desc: true }],
  artist: [
    { field: "mainArtist", desc: false },
    { field: "title", desc: false },
  ],
  title: [{ field: "title", desc: false }],
  year: [
    { field: "year", desc: true },
    { field: "mainArtist", desc: false },
  ],
  genre: [
    { field: "genre", desc: false },
    { field: "mainArtist", desc: false },
  ],
  language: [
    { field: "language", desc: false },
    { field: "mainArtist", desc: false },
  ],
  bpm: [{ field: "bpm", desc: false }],
  random: [{ field: "random:1", desc: false }],
};

const sameSort = (a: SortKey[], b: SortKey[]) =>
  a.length === b.length && a.every((k, i) => k.field === b[i].field && k.desc === b[i].desc);

interface Props {
  /** Nom de la playlist affichée (filtre « playlist »). */
  playlistName: string | null;
  query: LibraryQuery;
  onQueryChange: (q: LibraryQuery) => void;
  ids: number[];
  rows: Map<number, TrackRow>;
  staleRows: Map<number, TrackRow>;
  rowsVersion: number;
  needRows: (ids: number[]) => void;
  loading: boolean;
  roots: RootInfo[];
  volumes: VolumeStatus[];
  selection: Set<number>;
  onSelectionChange: (s: Set<number>, focus: number | null) => void;
  onAddFolder: () => void;
  onActivate: (id: number) => void;
  onRowContextMenu: (x: number, y: number) => void;
  reveal: { id: number } | null;
  onRevealed: () => void;
  density: "compact" | "comfortable";
  keyNotation: "camelot" | "musical";
  onToast?: (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
  /** Vue partagée (lot C1). */
  splitOpen?: boolean;
  onToggleSplit?: () => void;
  onDropTracks?: (ids: number[], index: number, ev: MouseEvent, from?: string) => void;
  onEditCell?: (id: number, column: string, value: string) => void;
  genres?: string[];
}

export function LibraryView(p: Props) {
  const { t, i18n } = useTranslation();
  const [suggestion, setSuggestion] = useState<string | null>(null);
  const searchText = p.query.search;
  useEffect(() => {
    setSuggestion(null);
    if (!searchText.trim()) return;
    let alive = true;
    const timer = setTimeout(() => {
      void librarySuggest(searchText)
        .then((v) => alive && setSuggestion(v))
        .catch(() => {});
    }, 200);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [searchText]);
  const { query, onQueryChange } = p;
  const set = (patch: Partial<LibraryQuery>) => onQueryChange({ ...query, ...patch });
  const nf = new Intl.NumberFormat(i18n.language);
  // Étiquettes personnelles (phase 6), pour le filtre.
  const [tags, setTags] = useState<UserTag[]>([]);
  useEffect(() => {
    const load = () => void tagsList().then(setTags).catch(() => {});
    load();
    return onEvent("library:changed", load);
  }, []);

  // Disques utilisés par la bibliothèque mais débranchés.
  const usedVolumes = new Set(p.roots.map((r) => r.volumeId));
  const offline = p.volumes.filter((v) => usedVolumes.has(v.id) && !v.online);

  if (!p.loading && p.roots.length === 0) {
    return (
      <div className="empty">
        <FolderPlus size={40} strokeWidth={1.5} className="empty-icon" aria-hidden />
        <h1>{t("views.library.title")}</h1>
        <p>{t("views.library.text")}</p>
        <button className="btn btn-primary" onClick={p.onAddFolder}>
          <FolderPlus size={16} aria-hidden />
          {t("views.library.action")}
        </button>
        <p className="phase-note">{t("views.library.dropHint")}</p>
      </div>
    );
  }

  const filtersActive = query.status != null || query.tag != null;

  return (
    <div className="library">
      {offline.map((v) => (
        <div key={v.id} className="banner" role="status">
          <Unplug size={16} aria-hidden />
          {t("library.diskOffline", { disk: v.label })}
        </div>
      ))}

      <div className="filter-bar" role="toolbar" aria-label={t("library.filters")}>
        {query.playlist != null && (
          <button className="chip" aria-pressed onClick={() => set({ playlist: null })} title={t("library.clearHealth")}>
            {t("library.playlistFilter", { name: p.playlistName ?? "…" })} ×
          </button>
        )}
        {query.rekordbox && (
          <button className="chip" aria-pressed onClick={() => set({ rekordbox: null })} title={t("library.clearHealth")}>
            {t(`library.rekordboxFilter.${query.rekordbox}`)} ×
          </button>
        )}
        {query.health && (
          <button className="chip" aria-pressed onClick={() => set({ health: null })} title={t("library.clearHealth")}>
            {t(`health.keys.${query.health}`)} ×
          </button>
        )}
        {query.folder && (
          <button className="chip" aria-pressed onClick={() => set({ folder: null })} title={t("library.clearFolder")}>
            {t("library.folderFilter", { name: query.folder[1].split("/").pop() || "/" })} ×
          </button>
        )}
        <button
          className="chip"
          aria-pressed={query.status === "problems"}
          onClick={() => set({ status: query.status === "problems" ? null : "problems" })}
        >
          {t("library.problems")}
        </button>
        {tags.length > 0 && (
          <label className="chip-select">
            {t("library.tag")}
            <select value={query.tag ?? ""} onChange={(e) => set({ tag: e.target.value ? Number(e.target.value) : null })}>
              <option value="">{t("library.anyTag")}</option>
              {tags.map((g) => (
                <option key={g.id} value={g.id}>{g.name} ({g.count})</option>
              ))}
            </select>
          </label>
        )}
        <label className="chip-select">
          {t("library.sortBy")}
          <select
            value={query.sort[0]?.field.startsWith("random") ? "random" : (Object.keys(SORT_PRESETS).find((k) => sameSort(SORT_PRESETS[k], query.sort)) ?? "custom")}
            onChange={(e) =>
              SORT_PRESETS[e.target.value] &&
              set({ sort: e.target.value === "random" ? [{ field: `random:${Math.floor(Math.random() * 1e6)}`, desc: false }] : SORT_PRESETS[e.target.value] })
            }
          >
            {Object.keys(SORT_PRESETS).map((k) => (
              <option key={k} value={k}>
                {t(`library.sort.${k}`)}
              </option>
            ))}
            {!query.sort[0]?.field.startsWith("random") && !Object.values(SORT_PRESETS).some((s) => sameSort(s, query.sort)) && (
              <option value="custom">{t("library.sort.custom")}</option>
            )}
          </select>
        </label>
        {filtersActive && (
          <button className="chip chip-clear" onClick={() => set({ formats: [], noCover: false, minRating: 0, status: null, tag: null, played: null })}>
            {t("library.clearFilters")}
          </button>
        )}
        {p.onToggleSplit && (
          <button className="chip split-toggle" aria-pressed={!!p.splitOpen} onClick={p.onToggleSplit} title={t("split.toggleHint")}>
            <Columns2 size={12} aria-hidden /> {t("split.toggle")}
          </button>
        )}
        <span className="filter-count tabular" aria-live="polite">
          {t("library.count", { count: p.ids.length, formatted: nf.format(p.ids.length) })}
          {p.selection.size > 1 && ` · ${t("library.selected", { count: p.selection.size, formatted: nf.format(p.selection.size) })}`}
        </span>
      </div>

      <QuickFilters query={query} onChange={set} onToast={p.onToast} />
      {suggestion && (
        <p className="did-you-mean" role="status">
          {t("library.didYouMean")}{" "}
          <button className="link-btn" onClick={() => set({ search: suggestion })}>{suggestion}</button>
          {" ?"}
        </p>
      )}
      {p.ids.length === 0 && !p.loading ? (
        <div className="empty">
          <SearchX size={40} strokeWidth={1.5} className="empty-icon" aria-hidden />
          <h1>{t("library.noResults")}</h1>
          <p>{t("library.noResultsHint")}</p>
        </div>
      ) : (
        <TrackTable
          ids={p.ids}
          rows={p.rows}
          staleRows={p.staleRows}
          rowsVersion={p.rowsVersion}
          onNeedRows={p.needRows}
          sort={query.sort}
          onSortChange={(sort: SortKey[]) => set({ sort })}
          selection={p.selection}
          onSelectionChange={p.onSelectionChange}
          onActivate={p.onActivate}
          onRowContextMenu={p.onRowContextMenu}
          reveal={p.reveal}
          onRevealed={p.onRevealed}
          dragFrom="a"
          onDropTracks={p.onDropTracks}
          onEditCell={p.onEditCell}
          genres={p.genres}
          density={p.density}
          keyNotation={p.keyNotation}
        />
      )}
    </div>
  );
}
