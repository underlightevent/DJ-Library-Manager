import { askText } from "../core/dialogs";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Ban, ChevronDown, Save, X } from "lucide-react";
import { clearedQuickFilters, libraryFacets, onEvent, quickFiltersActive, type Facet, type Facets, type LibraryQuery, type Range } from "../core/library";
import { genreTree, type GenreNode } from "../core/genres";
import { playlistCreate } from "../core/rekordbox";
import { HelpTip } from "./HelpUi";

/** Langues proposées même quand aucun morceau ne les porte encore. */
export const COMMON_LANGS = ["fr", "en", "es", "it", "de", "pt", "nl", "ar", "ja", "ko", "zh", "ru", "el", "he", "tr", "pl", "sv", "wo", "ln", "sw"];

/** Nom d'une langue dans la langue de l'interface (« fr » → « français »). */
export function langLabel(code: string, ui: string): string {
  try {
    return new Intl.DisplayNames([ui], { type: "language" }).of(code) ?? code;
  } catch {
    return code;
  }
}

const CAMELOT = Array.from({ length: 12 }, (_, i) => i + 1).flatMap((n) => [`${n}A`, `${n}B`]);

/** Clés compatibles (même clé, ±1, relative A/B). */
export function compatibleKeys(k: string): string[] {
  const m = /^(\d{1,2})([AB])$/i.exec(k.trim());
  if (!m) return [];
  const n = Number(m[1]);
  const l = m[2].toUpperCase();
  const wrap = (x: number) => ((x + 11) % 12) + 1;
  return [`${n}${l}`, `${wrap(n - 1)}${l}`, `${wrap(n + 1)}${l}`, `${n}${l === "A" ? "B" : "A"}`];
}

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

interface Props {
  query: LibraryQuery;
  onChange: (patch: Partial<LibraryQuery>) => void;
  onToast?: Toast;
}

/** Une puce de filtre qui ouvre un petit panneau. */
function Pop({ label, active, children, onClear }: { label: ReactNode; active: boolean; children: ReactNode; onClear?: () => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);
  return (
    <div className="qf" ref={ref}>
      <button className="chip" aria-pressed={active} aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        {label} <ChevronDown size={12} aria-hidden />
      </button>
      {active && onClear && (
        <button className="qf-clear" aria-label={t("quickFilters.clearOne")} title={t("quickFilters.clearOne")} onClick={onClear}>
          <X size={12} aria-hidden />
        </button>
      )}
      {open && <div className="qf-pop" role="dialog">{children}</div>}
    </div>
  );
}

/** Plage avec deux champs (min, max). */
function RangeBox({ value, onChange, step = 1, unit }: { value: Range | null | undefined; onChange: (r: Range | null) => void; step?: number; unit?: string }) {
  const { t } = useTranslation();
  const num = (v: string) => (v.trim() === "" ? null : Number(v.replace(",", ".")));
  const set = (min: number | null, max: number | null) => onChange(min == null && max == null ? null : { min, max });
  return (
    <div className="qf-range">
      <label>
        {t("quickFilters.from")}
        <input className="text-input" type="number" step={step} value={value?.min ?? ""} onChange={(e) => set(num(e.target.value), value?.max ?? null)} />
      </label>
      <label>
        {t("quickFilters.to")}
        <input className="text-input" type="number" step={step} value={value?.max ?? ""} onChange={(e) => set(value?.min ?? null, num(e.target.value))} />
      </label>
      {unit && <span className="muted small">{unit}</span>}
    </div>
  );
}

/** Liste de valeurs avec compteur : clic = inclure (OU), ⊘ = exclure. */
function ValueList({ items, included, excluded, onToggle, onExclude, label, filter }: {
  items: Facet[];
  included: string[];
  excluded: string[];
  onToggle: (v: string) => void;
  onExclude: (v: string) => void;
  label: (v: string) => string;
  filter?: string;
}) {
  const { t, i18n } = useTranslation();
  const nf = new Intl.NumberFormat(i18n.language);
  const has = (list: string[], v: string) => list.some((x) => x.toLowerCase() === v.toLowerCase());
  const shown = items.filter((f) => !filter || fold(label(f.value)).includes(fold(filter)));
  return (
    <ul className="qf-values">
      {shown.map((f) => (
        <li key={f.value} className={has(excluded, f.value) ? "excluded" : undefined}>
          <label>
            <input type="checkbox" checked={has(included, f.value)} onChange={() => onToggle(f.value)} />
            <span>{label(f.value)}</span>
          </label>
          <span className="muted small tabular">{nf.format(f.count)}</span>
          <button
            className="icon-btn"
            aria-pressed={has(excluded, f.value)}
            aria-label={t("quickFilters.exclude", { name: label(f.value) })}
            title={t("quickFilters.exclude", { name: label(f.value) })}
            onClick={() => onExclude(f.value)}
          >
            <Ban size={12} aria-hidden />
          </button>
        </li>
      ))}
      {shown.length === 0 && <li className="muted small">{t("quickFilters.none")}</li>}
    </ul>
  );
}

/** Barre de filtres rapides (lot A4) : année, genre (arbre), langue, BPM, tonalité, énergie,
 * durée, qualité, date d'ajout, lecture, divers. Compteurs en direct. */
export function QuickFilters({ query, onChange, onToast }: Props) {
  const { t, i18n } = useTranslation();
  const [facets, setFacets] = useState<Facets | null>(null);
  const [tree, setTree] = useState<GenreNode[]>([]);
  const [genreSearch, setGenreSearch] = useState("");
  const [compat, setCompat] = useState("");
  const ui = i18n.language;
  // Compteurs recalculés après chaque changement (petite attente pendant la frappe).
  const key = JSON.stringify({ ...query, sort: [] });
  useEffect(() => {
    let alive = true;
    const timer = setTimeout(() => void libraryFacets(query).then((f) => alive && setFacets(f)).catch(() => {}), 150);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  useEffect(() => {
    const load = () => void genreTree().then(setTree).catch(() => {});
    load();
    const off = onEvent("library:changed", load);
    window.addEventListener("genres:changed", load);
    return () => {
      off();
      window.removeEventListener("genres:changed", load);
    };
  }, []);

  const toggle = (list: string[] | undefined, v: string) => {
    const l = list ?? [];
    return l.some((x) => x.toLowerCase() === v.toLowerCase()) ? l.filter((x) => x.toLowerCase() !== v.toLowerCase()) : [...l, v];
  };
  // Genres : compteurs de l'arbre (sous-genres compris) depuis les compteurs à plat.
  const genreItems = useMemo(() => {
    const flat = new Map((facets?.genres ?? []).map((g) => [fold(g.value), g.count]));
    const kids = new Map<string, string[]>();
    for (const n of tree) if (n.parent) kids.set(fold(n.parent), [...(kids.get(fold(n.parent)) ?? []), n.name]);
    const total = (name: string, seen = new Set<string>()): number => {
      if (seen.has(fold(name))) return 0;
      seen.add(fold(name));
      return (flat.get(fold(name)) ?? 0) + (query.genreNoSub ? 0 : (kids.get(fold(name)) ?? []).reduce((s, k) => s + total(k, seen), 0));
    };
    const depth = (n: GenreNode): number => {
      let d = 0;
      let cur: GenreNode | undefined = n;
      while (cur?.parent && d < 3) {
        const p: string = cur.parent;
        cur = tree.find((x) => fold(x.name) === fold(p));
        d++;
      }
      return d;
    };
    const names = new Set([...tree.map((n) => n.name)]);
    for (const g of facets?.genres ?? []) if (![...names].some((n) => fold(n) === fold(g.value))) names.add(g.value);
    // Ordre de l'arbre : chaque parent suivi de ses enfants.
    const out: { value: string; count: number; depth: number }[] = [];
    const visit = (name: string, d: number) => {
      const c = total(name);
      if (c > 0 || (query.genres ?? []).includes(name) || (query.genresNot ?? []).includes(name)) out.push({ value: name, count: c, depth: d });
      for (const k of (kids.get(fold(name)) ?? []).sort((a, b) => a.localeCompare(b, ui))) visit(k, d + 1);
    };
    const roots = [...names].filter((n) => {
      const node = tree.find((x) => fold(x.name) === fold(n));
      return !node || !node.parent || depth(node) === 0;
    });
    roots.sort((a, b) => total(b) - total(a));
    for (const r of roots) visit(r, 0);
    return out;
  }, [facets, tree, query.genreNoSub, query.genres, query.genresNot, ui]);

  const langItems = useMemo(() => {
    const have = facets?.languages ?? [];
    return [...have, ...COMMON_LANGS.filter((c) => !have.some((h) => h.value === c)).map((value) => ({ value, count: 0 }))];
  }, [facets]);

  const decades = [1970, 1980, 1990, 2000, 2010, 2020];
  const yr = query.years;
  const rangeText = (r: Range | null | undefined, unit = "") => (r ? `${r.min ?? "…"}–${r.max ?? "…"}${unit}` : "");
  const listText = (inc: string[] | undefined, exc: string[] | undefined, label: (v: string) => string = (v) => v) => {
    const a = (inc ?? []).map(label);
    const b = (exc ?? []).map((v) => `${t("quickFilters.except")} ${label(v)}`);
    const all = [...a, ...b];
    return all.length > 2 ? `${all.slice(0, 2).join(", ")} +${all.length - 2}` : all.join(", ");
  };
  const ratingCount = (n: number) => (facets?.rating ?? []).filter((f) => Number(f.value) >= n).reduce((s, f) => s + f.count, 0);

  const save = async () => {
    const name = await askText({ title: t("quickFilters.saveName"), initial: t("quickFilters.saveDefault") });
    if (!name?.trim()) return;
    const { sort: _s, playlist: _p, ...rest } = query;
    void _s;
    void _p;
    await playlistCreate(name.trim(), { matchAll: true, rules: [{ field: "filters", op: "is", value: JSON.stringify(rest) }] });
    onToast?.(t("quickFilters.saved", { name: name.trim() }));
  };

  return (
    <div className="filter-bar quick-filters" role="toolbar" aria-label={t("quickFilters.title")}>
      <Pop label={yr ? `${t("quickFilters.year")} ${rangeText(yr)}` : t("quickFilters.year")} active={!!yr} onClear={() => onChange({ years: null })}>
        <div className="qf-decades">
          {decades.map((d) => (
            <button key={d} className="chip" aria-pressed={yr?.min === d && yr?.max === d + 9} onClick={() => onChange({ years: { min: d, max: d + 9 } })}>
              {t("quickFilters.decade", { d: d < 2000 ? String(d).slice(2) : String(d) })}
            </button>
          ))}
        </div>
        <RangeBox value={yr} onChange={(r) => onChange({ years: r })} />
        <ul className="qf-values compact">
          {(facets?.years ?? []).slice().sort((a, b) => Number(b.value) - Number(a.value)).slice(0, 30).map((f) => (
            <li key={f.value}>
              <button className="link-btn" onClick={() => onChange({ years: { min: Number(f.value), max: Number(f.value) } })}>{f.value}</button>
              <span className="muted small tabular">{f.count}</span>
            </li>
          ))}
        </ul>
      </Pop>

      <Pop label={query.genres?.length || query.genresNot?.length ? `${t("quickFilters.genre")} : ${listText(query.genres, query.genresNot)}` : t("quickFilters.genre")} active={!!(query.genres?.length || query.genresNot?.length)} onClear={() => onChange({ genres: [], genresNot: [] })}>
        <input className="text-input" placeholder={t("quickFilters.searchGenre")} value={genreSearch} onChange={(e) => setGenreSearch(e.target.value)} aria-label={t("quickFilters.searchGenre")} />
        <label className="small qf-check">
          <input type="checkbox" checked={!query.genreNoSub} onChange={(e) => onChange({ genreNoSub: !e.target.checked })} /> {t("quickFilters.includeSub")}
        </label>
        <ul className="qf-values">
          {genreItems.filter((g) => !genreSearch || fold(g.value).includes(fold(genreSearch))).map((g) => {
            const inc = (query.genres ?? []).some((x) => fold(x) === fold(g.value));
            const exc = (query.genresNot ?? []).some((x) => fold(x) === fold(g.value));
            return (
              <li key={g.value} className={exc ? "excluded" : undefined} style={{ paddingLeft: g.depth * 14 }}>
                <label>
                  <input type="checkbox" checked={inc} onChange={() => onChange({ genres: toggle(query.genres, g.value) })} />
                  <span>{g.value}</span>
                </label>
                <span className="muted small tabular">{g.count}</span>
                <button className="icon-btn" aria-pressed={exc} aria-label={t("quickFilters.exclude", { name: g.value })} title={t("quickFilters.exclude", { name: g.value })} onClick={() => onChange({ genresNot: toggle(query.genresNot, g.value) })}>
                  <Ban size={12} aria-hidden />
                </button>
              </li>
            );
          })}
        </ul>
      </Pop>

      <Pop label={query.languages?.length || query.languagesNot?.length ? `${t("quickFilters.language")} : ${listText(query.languages, query.languagesNot, (v) => langLabel(v, ui))}` : t("quickFilters.language")} active={!!(query.languages?.length || query.languagesNot?.length)} onClear={() => onChange({ languages: [], languagesNot: [] })}>
        <ValueList
          items={langItems}
          included={query.languages ?? []}
          excluded={query.languagesNot ?? []}
          onToggle={(v) => onChange({ languages: toggle(query.languages, v) })}
          onExclude={(v) => onChange({ languagesNot: toggle(query.languagesNot, v) })}
          label={(v) => langLabel(v, ui)}
        />
        <p className="hint small">{t("quickFilters.languageHint")}</p>
      </Pop>

      <Pop label={query.minRating ? `${"★".repeat(query.minRating)}+` : t("quickFilters.rating")} active={query.minRating > 0} onClear={() => onChange({ minRating: 0 })}>
        <ul className="qf-values compact">
          {[1, 2, 3, 4, 5].map((n) => (
            <li key={n}>
              <button className="link-btn" aria-pressed={query.minRating === n} onClick={() => onChange({ minRating: n })}>{t("quickFilters.atLeast", { stars: "★".repeat(n) })}</button>
              <span className="muted small tabular">{facets ? ratingCount(n) : ""}</span>
            </li>
          ))}
        </ul>
      </Pop>

      <Pop label={query.bpm ? `BPM ${rangeText(query.bpm)}` : "BPM"} active={!!query.bpm} onClear={() => onChange({ bpm: null })}>
        <RangeBox value={query.bpm} onChange={(r) => onChange({ bpm: r })} unit="BPM" />
      </Pop>

      <Pop label={query.keys?.length ? `${t("quickFilters.key")} : ${listText(query.keys, [])}` : t("quickFilters.key")} active={!!query.keys?.length} onClear={() => onChange({ keys: [] })}>
        <div className="qf-wheel">
          {CAMELOT.map((k) => {
            const n = facets?.keys.find((f) => f.value.toUpperCase() === k)?.count ?? 0;
            return (
              <button key={k} className="chip" aria-pressed={(query.keys ?? []).includes(k)} onClick={() => onChange({ keys: toggle(query.keys, k) })} title={String(n)}>
                {k} <span className="muted small">{n}</span>
              </button>
            );
          })}
        </div>
        <div className="qf-range">
          <label>
            {t("quickFilters.compatibleWith")}
            <input className="text-input" value={compat} placeholder="8A" onChange={(e) => setCompat(e.target.value)} onKeyDown={(e) => e.key === "Enter" && compatibleKeys(compat).length && onChange({ keys: compatibleKeys(compat) })} />
          </label>
          <button className="btn btn-small" disabled={!compatibleKeys(compat).length} onClick={() => onChange({ keys: compatibleKeys(compat) })}>{t("common.ok")}</button>
        </div>
      </Pop>

      <Pop label={query.energy ? `${t("quickFilters.energy")} ${rangeText(query.energy)}` : t("quickFilters.energy")} active={!!query.energy} onClear={() => onChange({ energy: null })}>
        <RangeBox value={query.energy} onChange={(r) => onChange({ energy: r })} unit="/ 10" />
      </Pop>

      <Pop label={query.duration ? `${t("quickFilters.duration")} ${rangeText(query.duration && { min: query.duration.min && Math.round(query.duration.min / 60), max: query.duration.max && Math.round(query.duration.max / 60) }, " min")}` : t("quickFilters.duration")} active={!!query.duration} onClear={() => onChange({ duration: null })}>
        <RangeBox
          value={query.duration ? { min: query.duration.min != null ? query.duration.min / 60 : null, max: query.duration.max != null ? query.duration.max / 60 : null } : null}
          onChange={(r) => onChange({ duration: r ? { min: r.min != null ? r.min * 60 : null, max: r.max != null ? r.max * 60 : null } : null })}
          step={0.5}
          unit="min"
        />
      </Pop>

      <Pop label={query.formats.length || query.formatsNot?.length || query.suspect != null ? `${t("quickFilters.quality")} : ${listText(query.formats.map((f) => f.toUpperCase()), (query.formatsNot ?? []).map((f) => f.toUpperCase()))}${query.suspect != null ? ` ${query.suspect ? t("quickFilters.suspectOnly") : t("quickFilters.notSuspect")}` : ""}` : t("quickFilters.quality")} active={!!(query.formats.length || query.formatsNot?.length || query.suspect != null)} onClear={() => onChange({ formats: [], formatsNot: [], suspect: null })}>
        <ValueList
          items={facets?.formats ?? []}
          included={query.formats}
          excluded={query.formatsNot ?? []}
          onToggle={(v) => onChange({ formats: toggle(query.formats, v) })}
          onExclude={(v) => onChange({ formatsNot: toggle(query.formatsNot, v) })}
          label={(v) => v.toUpperCase()}
        />
        <div className="qf-decades">
          <button className="chip" aria-pressed={query.suspect === false} onClick={() => onChange({ suspect: query.suspect === false ? null : false })}>{t("quickFilters.notSuspect")}</button>
          <button className="chip" aria-pressed={query.suspect === true} onClick={() => onChange({ suspect: query.suspect === true ? null : true })}>{t("quickFilters.suspectOnly")}</button>
        </div>
      </Pop>

      <Pop label={query.onlineDone != null ? t(query.onlineDone ? "quickFilters.onlineDone" : "quickFilters.onlineTodo") : t("columns.onlineDone")} active={query.onlineDone != null} onClear={() => onChange({ onlineDone: null })}>
        <ul className="qf-values compact">
          <li><button className="link-btn" aria-pressed={query.onlineDone === false} onClick={() => onChange({ onlineDone: false })}>{t("quickFilters.onlineTodo")}</button></li>
          <li><button className="link-btn" aria-pressed={query.onlineDone === true} onClick={() => onChange({ onlineDone: true })}>{t("quickFilters.onlineDone")}</button></li>
        </ul>
      </Pop>

      <Pop label={query.addedDays != null ? t("quickFilters.addedLabel", { n: query.addedDays }) : t("quickFilters.added")} active={query.addedDays != null} onClear={() => onChange({ addedDays: null })}>
        <ul className="qf-values compact">
          {[1, 7, 30, 90, 365].map((d) => (
            <li key={d}>
              <button className="link-btn" aria-pressed={query.addedDays === d} onClick={() => onChange({ addedDays: d })}>{t("quickFilters.addedLabel", { n: d })}</button>
            </li>
          ))}
        </ul>
      </Pop>

      <Pop label={query.played || query.notPlayedDays != null ? t(query.notPlayedDays != null ? "quickFilters.notPlayedSince" : query.played === "never" ? "library.playedNever" : "library.playedRecent", { n: query.notPlayedDays }) : t("library.played")} active={!!query.played || query.notPlayedDays != null} onClear={() => onChange({ played: null, notPlayedDays: null })}>
        <ul className="qf-values compact">
          <li><button className="link-btn" aria-pressed={query.played === "never"} onClick={() => onChange({ played: "never", notPlayedDays: null })}>{t("library.playedNever")}</button></li>
          <li><button className="link-btn" aria-pressed={query.played === "recent"} onClick={() => onChange({ played: "recent", notPlayedDays: null })}>{t("library.playedRecent")}</button></li>
          {[30, 90, 180, 365].map((d) => (
            <li key={d}><button className="link-btn" aria-pressed={query.notPlayedDays === d} onClick={() => onChange({ notPlayedDays: d, played: null })}>{t("quickFilters.notPlayedSince", { n: d })}</button></li>
          ))}
        </ul>
      </Pop>

      <Pop label={t("quickFilters.misc")} active={!!(query.rekordbox || query.hasCover || query.noCover)} onClear={() => onChange({ rekordbox: null, hasCover: false, noCover: false })}>
        <div className="qf-decades">
          <button className="chip" aria-pressed={query.rekordbox === "in"} onClick={() => onChange({ rekordbox: query.rekordbox === "in" ? null : "in" })}>{t("quickFilters.inRekordbox")}</button>
          <button className="chip" aria-pressed={query.rekordbox === "out"} onClick={() => onChange({ rekordbox: query.rekordbox === "out" ? null : "out" })}>{t("quickFilters.notInRekordbox")}</button>
          <button className="chip" aria-pressed={!!query.hasCover} onClick={() => onChange({ hasCover: !query.hasCover, noCover: false })}>{t("quickFilters.withCover")}</button>
          <button className="chip" aria-pressed={query.noCover} onClick={() => onChange({ noCover: !query.noCover, hasCover: false })}>{t("library.noCover")}</button>
        </div>
        <p className="hint small">{t("quickFilters.miscHint")}</p>
      </Pop>

      <HelpTip id="quickFilters" />
      {(quickFiltersActive(query) || query.minRating > 0 || query.formats.length > 0 || query.played != null || query.noCover) && (
        <>
          <button className="chip chip-clear" onClick={() => onChange(clearedQuickFilters)}>
            <X size={12} aria-hidden /> {t("quickFilters.clearAll")}
          </button>
          <button className="chip" onClick={() => void save()} title={t("quickFilters.saveHint")}>
            <Save size={12} aria-hidden /> {t("quickFilters.save")}
          </button>
        </>
      )}
    </div>
  );
}
