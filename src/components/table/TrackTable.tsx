import { memo, useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { consumeDragClick, startDrag, useDropTarget } from "../../core/dnd";
import { useTranslation } from "react-i18next";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp, Check } from "lucide-react";
import type { SortKey, TrackRow } from "../../core/library";
import { useNowPlaying } from "../../core/nowPlaying";
import { COLUMNS, loadColumnState, saveColumnState, type ColumnState, type RenderCtx } from "./columns";

interface Props {
  ids: number[];
  rows: Map<number, TrackRow>;
  /** Lignes d'avant le dernier rafraîchissement, affichées en attendant les nouvelles. */
  staleRows: Map<number, TrackRow>;
  /** Change quand de nouvelles lignes sont arrivées. */
  rowsVersion: number;
  /** Demande le chargement des lignes visibles. */
  onNeedRows: (ids: number[]) => void;
  sort: SortKey[];
  onSortChange: (sort: SortKey[]) => void;
  selection: Set<number>;
  onSelectionChange: (sel: Set<number>, focusId: number | null) => void;
  onActivate?: (id: number) => void;
  /** Morceau à montrer (défilement jusqu'à lui), par exemple un fichier qui vient d'être créé. */
  reveal?: { id: number } | null;
  /** Le morceau demandé a été amené à l'écran (une seule fois : la liste ne revient plus dessus ensuite). */
  onRevealed?: () => void;
  /** Clic droit sur une ligne (la sélection est déjà à jour). */
  onRowContextMenu?: (x: number, y: number) => void;
  density: "compact" | "comfortable";
  keyNotation: "camelot" | "musical";
  /** Colonnes propres à ce tableau (vue partagée : chaque panneau garde les siennes). */
  columnsKey?: string;
  /** Nom de ce tableau dans un glissement (vue partagée). */
  dragFrom?: string;
  /** Dépôt de morceaux à un endroit du tableau (avant la ligne `index`). */
  onDropTracks?: (ids: number[], index: number, ev: globalThis.MouseEvent, from?: string) => void;
  /** Modification directe d'une cellule (clic lent sur une ligne déjà choisie). Absent : cellules non modifiables. */
  onEditCell?: (id: number, column: string, value: string) => void;
  /** Genres de Réglages › Genres (la cellule « Genre » propose cette liste). */
  genres?: string[];
}

/** Colonnes modifiables directement dans le tableau. */
export const EDITABLE_COLUMNS = ["mainArtist", "title", "version", "artists", "album", "year", "genre", "bpm"];

/** Texte de départ d'une cellule en cours de modification. */
function cellText(row: TrackRow, column: string): string {
  switch (column) {
    case "mainArtist": return row.mainArtist ?? "";
    case "title": return row.title ?? "";
    case "version": return row.version ?? "";
    case "artists": return row.artists.join(", ");
    case "album": return row.album ?? "";
    case "year": return row.year != null ? String(row.year) : "";
    case "genre": return row.genre ?? "";
    case "bpm": return row.bpm != null ? String(row.bpm) : "";
    default: return "";
  }
}

/** Champ de saisie d'une cellule : Entrée enregistre, Échap annule, Tab passe à la cellule suivante. */
function CellEditor(p: { initial: string; genres?: string[]; column: string; onDone: (value: string | null, next?: 1 | -1) => void }) {
  const [value, setValue] = useState(p.initial);
  const done = useRef(false);
  const finish = (v: string | null, next?: 1 | -1) => {
    if (done.current) return;
    done.current = true;
    p.onDone(v, next);
  };
  const keys = (e: KeyboardEvent) => {
    e.stopPropagation();
    if (e.key === "Enter") { e.preventDefault(); finish(value); }
    else if (e.key === "Escape") { e.preventDefault(); finish(null); }
    else if (e.key === "Tab") { e.preventDefault(); finish(value, e.shiftKey ? -1 : 1); }
  };
  const stop = (e: MouseEvent) => e.stopPropagation();
  if (p.column === "genre" && p.genres) {
    const list = p.genres.includes(p.initial) || !p.initial ? p.genres : [p.initial, ...p.genres];
    return (
      <select className="cell-editor" autoFocus value={value} onChange={(e) => { setValue(e.target.value); finish(e.target.value); }} onKeyDown={keys} onBlur={() => finish(null)} onMouseDown={stop} onDoubleClick={stop}>
        <option value="">—</option>
        {list.map((g) => <option key={g} value={g}>{g}</option>)}
      </select>
    );
  }
  return (
    <input
      className="cell-editor"
      autoFocus
      value={value}
      inputMode={p.column === "year" || p.column === "bpm" ? "decimal" : undefined}
      onFocus={(e) => e.currentTarget.select()}
      onChange={(e) => setValue(e.target.value)}
      onKeyDown={keys}
      onBlur={() => finish(value)}
      onMouseDown={stop}
      onDoubleClick={stop}
    />
  );
}

/** En-tête de colonne : clic pour trier, glisser pour réordonner, poignée pour la largeur. */
function HeaderCell(p: {
  id: string;
  label: string;
  ariaSort?: "ascending" | "descending";
  className: string;
  title?: string;
  onClick: (e: MouseEvent) => void;
  onDropColumn: (from: string) => void;
  indicator: ReactNode;
  onResizeStart: (e: MouseEvent) => void;
}) {
  const ref = useDropTarget<HTMLDivElement>("column", (payload) => {
    if (payload.kind === "column") p.onDropColumn(payload.id);
  });
  return (
    <div
      ref={ref}
      role="columnheader"
      aria-sort={p.ariaSort}
      className={p.className}
      onMouseDown={(e) => startDrag(e, () => ({ kind: "column", id: p.id }), () => p.label || "—")}
      onClick={(e) => {
        if (!consumeDragClick()) p.onClick(e);
      }}
      title={p.title}
    >
      <span className="th-label">{p.label}</span>
      {p.indicator}
      <span className="resize-handle" onMouseDown={(e) => { e.stopPropagation(); p.onResizeStart(e); }} onClick={(e) => e.stopPropagation()} aria-hidden />
    </div>
  );
}

interface RowProps {
  id: number;
  index: number;
  top: number;
  height: number;
  row: TrackRow | undefined;
  selected: boolean;
  template: string;
  width: number;
  visible: { state: ColumnState; def: (typeof COLUMNS)[number] }[];
  ctx: RenderCtx;
  onDown: (e: MouseEvent, index: number) => void;
  onActivate: (id: number) => void;
  onContext: (e: MouseEvent) => void;
  /** Colonne en cours de modification sur cette ligne. */
  editing: string | null;
  onCellClick?: (e: MouseEvent, id: number, column: string) => void;
  onEditDone: (id: number, column: string, value: string | null, next?: 1 | -1) => void;
  genres?: string[];
}

/** Une ligne du tableau. Mémorisée : le défilement ne redessine pas les lignes inchangées. */
const Row = memo(function Row(p: RowProps) {
  const { row } = p;
  const np = useNowPlaying(p.id);
  const cls = ["tr", p.selected ? "selected" : "", np ? `now-playing np-${np}` : "", row && !row.online ? "offline" : "", row?.status === "missing" ? "missing" : "", p.index % 2 ? "odd" : ""].join(" ");
  return (
    <div
      role="row"
      aria-rowindex={p.index + 2}
      aria-selected={p.selected}
      aria-current={np ? "true" : undefined}
      aria-disabled={row && !row.online ? true : undefined}
      className={cls}
      style={{ transform: `translateY(${p.top}px)`, height: p.height, gridTemplateColumns: p.template, width: p.width }}
      onMouseDown={(e) => p.onDown(e, p.index)}
      onDoubleClick={() => p.onActivate(p.id)}
      onClick={
        p.onCellClick && row
          ? (e) => {
              // Colonne trouvée d'après la position du clic : marche aussi au-dessus ou au-dessous du texte.
              const cells = Array.from(e.currentTarget.children) as HTMLElement[];
              const i = cells.findIndex((c) => {
                const r = c.getBoundingClientRect();
                return e.clientX >= r.left && e.clientX < r.right;
              });
              if (i >= 0 && p.visible[i]) p.onCellClick!(e, p.id, p.visible[i].state.id);
            }
          : undefined
      }
      onContextMenu={p.onContext}
    >
      {np && (
        <span className="np-mark" aria-hidden>
          <i />
          <i />
          <i />
        </span>
      )}
      {row ? (
        p.visible.map(({ state, def }) => (
          <div
            key={state.id}
            role="gridcell"
            className={`td align-${def.align ?? "left"}${p.editing === state.id ? " editing" : ""}`}
          >
            {p.editing === state.id ? (
              <CellEditor initial={cellText(row, state.id)} column={state.id} genres={p.genres} onDone={(v, next) => p.onEditDone(p.id, state.id, v, next)} />
            ) : (
              def.render(row, p.ctx)
            )}
          </div>
        ))
      ) : (
        <div className="td loading" role="gridcell" />
      )}
    </div>
  );
});

export function TrackTable(props: Props) {
  const { ids, rows, onNeedRows, sort, onSortChange, selection, onSelectionChange, density, keyNotation } = props;
  const { t, i18n } = useTranslation();
  const scrollRef = useRef<HTMLDivElement>(null);
  const [cols, setCols] = useState<ColumnState[]>(() => loadColumnState(props.columnsKey));
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const anchor = useRef<number | null>(null);
  const focus = useRef<number | null>(null);
  const rowHeight = density === "compact" ? 28 : 36;

  useEffect(() => saveColumnState(cols, props.columnsKey), [cols, props.columnsKey]);
  // Dépôt de morceaux : la ligne visée se déduit de la position de la souris.
  const dropRef = useDropTarget<HTMLDivElement>(
    "tracks",
    (payload, ev) => {
      if (payload.kind !== "tracks" || !props.onDropTracks || !scrollRef.current) return;
      const box = scrollRef.current.getBoundingClientRect();
      const y = ev.clientY - box.top + scrollRef.current.scrollTop - 32;
      const index = Math.max(0, Math.min(ids.length, Math.round(y / rowHeight)));
      props.onDropTracks(payload.ids, index, ev, payload.from);
    },
    !!props.onDropTracks,
  );

  const visible = useMemo(
    () => cols.filter((c) => c.visible).map((c) => ({ state: c, def: COLUMNS.find((d) => d.id === c.id)! })),
    [cols],
  );
  const visibleRef = useRef(visible);
  visibleRef.current = visible;
  const idsRef = useRef(ids);
  idsRef.current = ids;
  const template = visible.map((c) => `${c.state.width}px`).join(" ");
  const totalWidth = visible.reduce((s, c) => s + c.state.width, 0);

  // L'en-tête collant occupe le haut de la zone de défilement.
  const headerHeight = 32;
  const virtualizer = useVirtualizer({
    count: ids.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 15,
    scrollMargin: headerHeight,
    scrollPaddingStart: headerHeight,
  });
  useEffect(() => virtualizer.measure(), [rowHeight, virtualizer]);

  const items = virtualizer.getVirtualItems();
  const first = items[0]?.index ?? 0;
  const last = items[items.length - 1]?.index ?? 0;

  // Charger les lignes visibles d'abord, puis une marge de part et d'autre (défilement fluide).
  useEffect(() => {
    if (ids.length === 0) return;
    const margin = 150;
    const visibleIds = ids.slice(first, last + 1);
    const around = [...ids.slice(last + 1, Math.min(ids.length, last + 1 + margin)), ...ids.slice(Math.max(0, first - margin), first)];
    const missing = [...visibleIds, ...around].filter((id) => !rows.has(id));
    if (missing.length) onNeedRows(missing);
  }, [first, last, ids, rows, onNeedRows, props.rowsVersion]);

  const ctx = useMemo(() => ({ t, locale: i18n.language, keyNotation }), [t, i18n.language, keyNotation]);
  // Gestionnaires stables : une ligne n'est redessinée que si son contenu change.
  const handlers = useRef<{ down: (e: MouseEvent, i: number) => void; activate: (id: number) => void; context?: (x: number, y: number) => void }>({ down: () => {}, activate: () => {} });
  // ---------- Modification directe d'une cellule ----------
  // Un clic lent (sans double-clic) sur la ligne déjà seule choisie ouvre la cellule.
  const [editing, setEditing] = useState<{ id: number; column: string } | null>(null);
  const wasOnlySelected = useRef<number | null>(null);
  const editTimer = useRef<number | null>(null);
  const cancelEditTimer = () => {
    if (editTimer.current != null) window.clearTimeout(editTimer.current);
    editTimer.current = null;
  };
  useEffect(() => () => cancelEditTimer(), []);
  const selectionRefForEdit = useRef(selection);
  selectionRefForEdit.current = selection;
  const editHandlers = useRef<{ edit?: Props["onEditCell"]; cols: string[] }>({ cols: [] });
  editHandlers.current = { edit: props.onEditCell, cols: [] };
  const rowDown = useCallback((e: MouseEvent, i: number) => {
    const sel = selectionRefForEdit.current;
    const id = idsRef.current[i];
    wasOnlySelected.current = e.button === 0 && !e.shiftKey && !e.ctrlKey && !e.metaKey && sel.size === 1 && sel.has(id) ? id : null;
    handlers.current.down(e, i);
  }, []);
  const rowActivate = useCallback((id: number) => {
    cancelEditTimer();
    handlers.current.activate(id);
  }, []);
  const onCellClick = useCallback((e: MouseEvent, id: number, column: string) => {
    if (!editHandlers.current.edit || e.detail !== 1 || wasOnlySelected.current !== id || !EDITABLE_COLUMNS.includes(column)) return;
    cancelEditTimer();
    editTimer.current = window.setTimeout(() => setEditing({ id, column }), 450);
  }, []);
  const onEditDone = useCallback((id: number, column: string, value: string | null, next?: 1 | -1) => {
    setEditing(null);
    if (value != null) editHandlers.current.edit?.(id, column, value);
    if (next) {
      const order = visibleRef.current.map((v) => v.state.id).filter((c) => EDITABLE_COLUMNS.includes(c));
      const at = order.indexOf(column) + next;
      if (at >= 0 && at < order.length) setEditing({ id, column: order[at] });
    } else scrollRef.current?.focus();
  }, []);
  const reveal = props.reveal;
  const onRevealed = useRef(props.onRevealed);
  onRevealed.current = props.onRevealed;
  useEffect(() => {
    if (!reveal) return;
    const i = ids.indexOf(reveal.id);
    if (i < 0) return;
    virtualizer.scrollToIndex(i, { align: "center" });
    onRevealed.current?.();
  }, [reveal, ids]); // eslint-disable-line react-hooks/exhaustive-deps
  const rowContext = useCallback((e: MouseEvent) => {
    e.preventDefault();
    handlers.current.context?.(e.clientX, e.clientY);
  }, []);

  // ---------- Tri ----------
  const DESC_FIRST = ["rating"];
  const onHeaderClick = (e: MouseEvent, field?: string) => {
    if (!field) return;
    const existing = sort.find((s) => s.field === field);
    if (e.shiftKey) {
      // Tri sur plusieurs colonnes
      if (!existing) onSortChange([...sort, { field, desc: false }]);
      else onSortChange(sort.map((s) => (s.field === field ? { ...s, desc: !s.desc } : s)));
      return;
    }
    // Note : les mieux notés d'abord au premier clic (puis l'inverse, puis sans tri).
    const first = DESC_FIRST.includes(field);
    if (!existing || sort.length > 1) onSortChange([{ field, desc: first }]);
    else if (existing.desc === first) onSortChange([{ field, desc: !first }]);
    else onSortChange([]);
  };

  // ---------- Redimensionnement ----------
  const startResize = (e: MouseEvent, id: string) => {
    e.preventDefault();
    e.stopPropagation();
    const startX = e.clientX;
    const startW = cols.find((c) => c.id === id)!.width;
    const min = COLUMNS.find((c) => c.id === id)?.minWidth ?? 40;
    const move = (ev: globalThis.MouseEvent) =>
      setCols((cs) => cs.map((c) => (c.id === id ? { ...c, width: Math.max(min, startW + ev.clientX - startX) } : c)));
    const up = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  // ---------- Réorganisation des colonnes par glisser-déposer ----------
  const dropOn = (dragged: string, targetId: string) => {
    if (dragged === targetId) return;
    setCols((cs) => {
      const from = cs.findIndex((c) => c.id === dragged);
      const to = cs.findIndex((c) => c.id === targetId);
      if (from < 0 || to < 0) return cs;
      const next = [...cs];
      const [moved] = next.splice(from, 1);
      next.splice(to, 0, moved);
      return next;
    });
  };

  // Glisser des morceaux (vers un dossier) : la sélection, ou la ligne saisie.
  const selectionRef = useRef(selection);
  selectionRef.current = selection;

  // ---------- Sélection ----------
  const selectIndex = useCallback(
    (index: number, mode: "single" | "toggle" | "range") => {
      const id = ids[index];
      if (id == null) return;
      let next: Set<number>;
      if (mode === "toggle") {
        next = new Set(selection);
        if (next.has(id)) next.delete(id);
        else next.add(id);
        anchor.current = index;
      } else if (mode === "range" && anchor.current != null) {
        const [a, b] = [anchor.current, index].sort((x, y) => x - y);
        next = new Set(ids.slice(a, b + 1));
      } else {
        next = new Set([id]);
        anchor.current = index;
      }
      focus.current = index;
      onSelectionChange(next, id);
    },
    [ids, selection, onSelectionChange],
  );

  const onRowClick = (e: MouseEvent, index: number) => {
    scrollRef.current?.focus({ preventScroll: true });
    const id = ids[index];
    // Clic droit : garde la sélection si la ligne en fait partie, sinon sélectionne la ligne.
    if (e.button === 2) {
      if (!selection.has(id)) selectIndex(index, "single");
      return;
    }
    // Un clic sur une ligne déjà sélectionnée garde la sélection (pour pouvoir la faire glisser) ;
    // relâché sans glisser, il ne sélectionne plus que cette ligne.
    const keep = selection.has(id) && !e.shiftKey && !e.ctrlKey && !e.metaKey && selection.size > 1;
    if (!keep) {
      selectIndex(index, e.shiftKey ? "range" : e.ctrlKey || e.metaKey ? "toggle" : "single");
    }
    if (!e.shiftKey && !e.ctrlKey && !e.metaKey) {
      startDrag(
        e,
        () => {
          const sel = selectionRef.current;
          return { kind: "tracks", ids: sel.has(id) ? ids.filter((x) => sel.has(x)) : [id], from: props.dragFrom };
        },
        () => {
          const sel = selectionRef.current;
          const n = sel.has(id) ? sel.size : 1;
          return t("table.dragTracks", { count: n });
        },
        keep ? () => selectIndex(index, "single") : undefined,
      );
    }
  };

  handlers.current = { down: onRowClick, activate: (id) => props.onActivate?.(id), context: props.onRowContextMenu };

  const onKeyDown = (e: KeyboardEvent) => {
    const current = focus.current ?? -1;
    const page = Math.max(1, Math.floor((scrollRef.current?.clientHeight ?? 400) / rowHeight) - 1);
    let target: number | null = null;
    if (e.key === "ArrowDown") target = Math.min(ids.length - 1, current + 1);
    else if (e.key === "ArrowUp") target = Math.max(0, current - 1);
    else if (e.key === "PageDown") target = Math.min(ids.length - 1, current + page);
    else if (e.key === "PageUp") target = Math.max(0, current - page);
    else if (e.key === "Home") target = 0;
    else if (e.key === "End") target = ids.length - 1;
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
      e.preventDefault();
      onSelectionChange(new Set(ids), ids[current] ?? ids[0] ?? null);
      return;
    } else if (e.key === "F2" && e.shiftKey && props.onEditCell && current >= 0) {
      // Maj+F2 : modifier le titre de la ligne choisie directement dans le tableau.
      e.preventDefault();
      e.stopPropagation();
      const first = visible.map((v) => v.state.id).find((c) => EDITABLE_COLUMNS.includes(c));
      if (first) setEditing({ id: ids[current], column: visible.some((v) => v.state.id === "title") ? "title" : first });
      return;
    } else if (e.key === "Enter" && current >= 0) {
      props.onActivate?.(ids[current]);
      return;
    }
    if (target == null || ids.length === 0) return;
    e.preventDefault();
    selectIndex(target, e.shiftKey ? "range" : "single");
    virtualizer.scrollToIndex(target, { align: "auto" });
  };

  const sortIndicator = (field?: string) => {
    if (!field) return null;
    const i = sort.findIndex((s) => s.field === field);
    if (i < 0) return null;
    const Icon = sort[i].desc ? ArrowDown : ArrowUp;
    return (
      <span className="sort-indicator">
        <Icon size={12} aria-hidden />
        {sort.length > 1 && <sup>{i + 1}</sup>}
      </span>
    );
  };

  return (
    <div className="table-wrap" ref={dropRef}>
      <div
        ref={scrollRef}
        className={`table-scroll density-${density}`}
        role="grid"
        aria-rowcount={ids.length + 1}
        aria-multiselectable
        aria-label={t("table.label")}
        tabIndex={0}
        onKeyDown={onKeyDown}
      >
        <div className="table-header" role="row" style={{ gridTemplateColumns: template, width: totalWidth }} onContextMenu={(e) => { e.preventDefault(); setMenu({ x: e.clientX, y: e.clientY }); }}>
          {visible.map(({ state, def }) => {
            const sorted = sort.find((s) => s.field === def.sortField);
            return (
              <HeaderCell
                key={state.id}
                id={state.id}
                label={state.id === "cover" ? "" : t(`columns.${state.id}`)}
                ariaSort={sorted ? (sorted.desc ? "descending" : "ascending") : undefined}
                className={`th ${def.sortField ? "sortable" : ""} align-${def.align ?? "left"}`}
                title={def.sortField ? t("table.sortHint") : undefined}
                onClick={(e) => onHeaderClick(e, def.sortField)}
                onDropColumn={(from) => dropOn(from, state.id)}
                indicator={sortIndicator(def.sortField)}
                onResizeStart={(e) => startResize(e, state.id)}
              />
            );
          })}
        </div>

        <div style={{ height: virtualizer.getTotalSize(), width: totalWidth, position: "relative" }}>
          {items.map((vi) => {
            const id = ids[vi.index];
            return (
              <Row
                key={id}
                id={id}
                index={vi.index}
                top={vi.start - headerHeight}
                height={rowHeight}
                row={rows.get(id) ?? props.staleRows.get(id)}
                selected={selection.has(id)}
                template={template}
                width={totalWidth}
                visible={visible}
                ctx={ctx}
                onDown={rowDown}
                onActivate={rowActivate}
                onContext={rowContext}
                editing={editing?.id === id ? editing.column : null}
                onCellClick={props.onEditCell ? onCellClick : undefined}
                onEditDone={onEditDone}
                genres={props.genres}
              />
            );
          })}
        </div>
      </div>

      {menu && (
        <>
          <div className="menu-backdrop" onClick={() => setMenu(null)} onContextMenu={(e) => { e.preventDefault(); setMenu(null); }} />
          <div className="menu" style={{ left: menu.x, top: menu.y }} role="menu" aria-label={t("table.columnsMenu")}>
            {cols.map((c) => (
              <button
                key={c.id}
                role="menuitemcheckbox"
                aria-checked={c.visible}
                className="menu-item"
                onClick={() => setCols((cs) => cs.map((x) => (x.id === c.id ? { ...x, visible: !x.visible } : x)))}
              >
                <span className="menu-check">{c.visible && <Check size={14} aria-hidden />}</span>
                {t(`columns.${c.id}`)}
              </button>
            ))}
            <div className="menu-sep" />
            <button className="menu-item" onClick={() => { setCols(COLUMNS.map((c) => ({ id: c.id, width: c.width, visible: c.defaultVisible }))); setMenu(null); }}>
              <span className="menu-check" />
              {t("table.resetColumns")}
            </button>
          </div>
        </>
      )}
    </div>
  );
}
