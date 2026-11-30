import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowDown, ArrowUp, Lock, LockOpen, Printer, Radio, RefreshCw, Replace, Save, Shuffle, SlidersHorizontal, Wand2, X } from "lucide-react";
import { defaultCriteria, setlistAlternatives, setlistAnalyze, setlistGenerate, setlistLoad, setlistSave, type Criteria, type Generated } from "../core/setlist";
import { libraryQuery, libraryRows, emptyQuery, type TrackRow } from "../core/library";
import { playlistsList, type Playlist } from "../core/rekordbox";
import { genreTree, type GenreNode } from "../core/genres";
import { formatDuration, formatKey } from "../core/format";
import { COMMON_LANGS, langLabel } from "./QuickFilters";
import { HelpTip } from "./HelpUi";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

interface Props {
  selection: number[];
  keyNotation: "camelot" | "musical";
  onPlay: (id: number) => void;
  onContinuous: (ids: number[]) => void;
  onExport: (ids: number[]) => void;
  onTestTransition: (a: number, b: number) => void;
  onToast: Toast;
}

const KEY = "setlist.criteria.v1";

function loadCriteria(): Criteria {
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? { ...defaultCriteria, ...(JSON.parse(raw) as Partial<Criteria>), locked: [] } : defaultCriteria;
  } catch {
    return defaultCriteria;
  }
}

/** Petite recherche de morceau (favoris, bannis, insertion). */
function TrackPicker({ onPick, placeholder }: { onPick: (r: TrackRow) => void; placeholder: string }) {
  const [q, setQ] = useState("");
  const [found, setFound] = useState<TrackRow[]>([]);
  useEffect(() => {
    if (!q.trim()) return setFound([]);
    let alive = true;
    const h = setTimeout(async () => {
      const ids = await libraryQuery({ ...emptyQuery, search: q });
      const rows = await libraryRows(ids.slice(0, 6));
      if (alive) setFound(rows);
    }, 200);
    return () => {
      alive = false;
      clearTimeout(h);
    };
  }, [q]);
  return (
    <div className="sl-picker">
      <input className="text-input" value={q} placeholder={placeholder} aria-label={placeholder} onChange={(e) => setQ(e.target.value)} />
      {found.length > 0 && (
        <div className="sl-picker-list">
          {found.map((r) => (
            <button key={r.id} className="link-btn small" onClick={() => { onPick(r); setQ(""); }}>
              {r.mainArtist} – {r.title ?? r.fileName}
              {r.version ? ` (${r.version})` : ""}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** Courbe dessinée à la souris : un clic ou un glissé place l'énergie de chaque point. */
function CurveEditor({ value, onChange }: { value: number[]; onChange: (v: number[]) => void }) {
  const W = 320;
  const H = 100;
  const n = value.length;
  const set = (e: React.MouseEvent<SVGSVGElement>) => {
    if (e.type === "mousemove" && e.buttons !== 1) return;
    const box = e.currentTarget.getBoundingClientRect();
    const i = Math.round(((e.clientX - box.left) / box.width) * (n - 1));
    const v = Math.round((1 - (e.clientY - box.top) / box.height) * 9 + 1);
    const next = [...value];
    next[Math.max(0, Math.min(n - 1, i))] = Math.max(1, Math.min(10, v));
    onChange(next);
  };
  const pts = value.map((v, i) => `${(i / (n - 1)) * W},${H - ((v - 1) / 9) * H}`).join(" ");
  return (
    <svg className="sl-curve" viewBox={`0 0 ${W} ${H}`} onMouseDown={set} onMouseMove={set} role="img" aria-label="courbe">
      <polyline points={pts} fill="none" stroke="var(--color-accent)" strokeWidth={2} />
      {value.map((v, i) => (
        <circle key={i} cx={(i / (n - 1)) * W} cy={H - ((v - 1) / 9) * H} r={4} fill="var(--color-accent)" />
      ))}
    </svg>
  );
}

/** Graphique : BPM et énergie réels sur la courbe visée. */
function Chart({ g }: { g: Generated }) {
  const { t } = useTranslation();
  const W = 600;
  const H = 140;
  const n = g.items.length;
  if (n < 2) return null;
  const lo = Math.min(g.bpmMin, ...g.items.map((i) => i.bpm ?? g.bpmMin)) - 2;
  const hi = Math.max(g.bpmMax, ...g.items.map((i) => i.bpm ?? g.bpmMax)) + 2;
  const x = (i: number) => (i / (n - 1)) * W;
  const yb = (b: number) => H - ((b - lo) / (hi - lo)) * H;
  const ye = (e: number) => H - ((e - 1) / 9) * H;
  const line = (f: (i: number) => number | null) =>
    g.items
      .map((_, i) => f(i))
      .map((v, i) => (v == null ? null : `${x(i)},${v}`))
      .filter(Boolean)
      .join(" ");
  return (
    <figure className="sl-chart">
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label={t("setlist.chart")}>
        <polyline points={line((i) => yb(g.items[i].targetBpm))} fill="none" stroke="var(--color-accent)" strokeDasharray="5 4" strokeWidth={1.5} />
        <polyline points={line((i) => (g.items[i].bpm != null ? yb(g.items[i].bpm!) : null))} fill="none" stroke="var(--color-accent)" strokeWidth={2} />
        <polyline points={line((i) => ye(g.items[i].targetEnergy))} fill="none" stroke="#e67e22" strokeDasharray="5 4" strokeWidth={1.5} />
        <polyline points={line((i) => (g.items[i].energy != null ? ye(g.items[i].energy!) : null))} fill="none" stroke="#e67e22" strokeWidth={2} />
      </svg>
      <figcaption className="small muted">
        <span className="sl-legend bpm" /> {t("setlist.legendBpm")} <span className="sl-legend energy" /> {t("setlist.legendEnergy")} · {t("setlist.legendDashed")}
      </figcaption>
    </figure>
  );
}

/** Générateur de set list (lot D2). */
export function SetlistView(p: Props) {
  const { t, i18n } = useTranslation();
  const [c, setC] = useState<Criteria>(loadCriteria);
  const [g, setG] = useState<Generated | null>(null);
  const [rows, setRows] = useState<Map<number, TrackRow>>(new Map());
  const [busy, setBusy] = useState(false);
  const [tree, setTree] = useState<GenreNode[]>([]);
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [savedId, setSavedId] = useState<number | null>(null);
  const [name, setName] = useState(t("setlist.defaultName"));
  const [versions, setVersions] = useState<{ label: string; ids: number[] }[]>([]);
  const [alts, setAlts] = useState<{ index: number; ids: number[] } | null>(null);
  const [labels, setLabels] = useState<Map<number, string>>(new Map());
  useEffect(() => {
    void genreTree().then(setTree).catch(() => {});
    void playlistsList().then(setPlaylists).catch(() => {});
  }, []);
  useEffect(() => {
    try {
      localStorage.setItem(KEY, JSON.stringify({ ...c, locked: [] }));
    } catch {
      /* confort */
    }
  }, [c]);
  const upd = (patch: Partial<Criteria>) => setC((x) => ({ ...x, ...patch }));
  const ids = g?.ids ?? [];
  const key = ids.join(",");
  useEffect(() => {
    const missing = ids.filter((id) => !rows.has(id));
    const extra = [...(alts?.ids ?? []), ...c.favTitles.map((f) => f.id), ...c.banTitles].filter((id) => !rows.has(id));
    const want = [...new Set([...missing, ...extra])];
    if (!want.length) return;
    void libraryRows(want.slice(0, 900)).then((r) => setRows((m) => new Map([...m, ...r.map((x) => [x.id, x] as const)])));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, alts, c.favTitles, c.banTitles]);
  const name_ = (id: number) => {
    const r = rows.get(id);
    return r ? `${r.mainArtist ? `${r.mainArtist} – ` : ""}${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}` : labels.get(id) ?? `#${id}`;
  };

  const generate = async (seed?: number, keepLocked = false) => {
    setBusy(true);
    const crit = { ...c, seed: seed ?? c.seed, locked: keepLocked ? c.locked : [] };
    try {
      const r = await setlistGenerate(crit);
      setC(crit);
      setG(r);
      setAlts(null);
      if (!r.ids.length) p.onToast(t("setlist.empty"), undefined, "error");
    } catch {
      p.onToast(t("errors.internal"), undefined, "error");
    } finally {
      setBusy(false);
    }
  };
  const reanalyze = async (next: number[]) => {
    if (!g) return;
    const r = await setlistAnalyze(c, next, g.bpmMin, g.bpmMax);
    setG({ ...r, bpmMin: g.bpmMin, bpmMax: g.bpmMax, pool: g.pool });
  };
  const move = (i: number, d: number) => {
    const next = [...ids];
    const j = i + d;
    if (j < 0 || j >= next.length) return;
    [next[i], next[j]] = [next[j], next[i]];
    void reanalyze(next);
  };
  const isLocked = (id: number) => c.locked.some((l) => l[1] === id);
  const toggleLock = (i: number, id: number) => upd({ locked: isLocked(id) ? c.locked.filter((l) => l[1] !== id) : [...c.locked, [i, id]] });
  const save = async () => {
    if (!g) return;
    const id = await setlistSave(savedId, name, c, ids, "");
    setSavedId(id);
    const s = await setlistLoad(id);
    if (s) setVersions(s.versions.map((v) => ({ label: v.label, ids: v.tracks.map((x) => x.id).filter((x) => x > 0) })));
    else setVersions((v) => [...v, { label: `v${v.length + 1}`, ids }]);
    p.onToast(t("setlist.saved", { name }));
  };
  const startClock = (ms: number) => {
    if (!c.startTime) return formatDuration(ms);
    const [h, m] = c.startTime.split(":").map(Number);
    const d = new Date(2000, 0, 1, h || 0, m || 0);
    d.setTime(d.getTime() + ms);
    return d.toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" });
  };
  const genreNames = useMemo(() => tree.map((n) => n.name).sort((a, b) => a.localeCompare(b, i18n.language)), [tree, i18n.language]);
  const toggle = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
  const hours = Array.from({ length: (600 - 15) / 5 + 1 }, (_, i) => 15 + i * 5);

  return (
    <div className="setlist">
      <aside className="sl-form" aria-label={t("setlist.criteria")}>
        <h2>{t("setlist.title")}</h2>
        <section>
          <h3>{t("setlist.duration")}</h3>
          <div className="qf-range">
            <label>
              {t("setlist.length")}
              <select className="text-input" value={c.minutes} onChange={(e) => upd({ minutes: Number(e.target.value) })}>
                {hours.map((m) => (
                  <option key={m} value={m}>{m >= 60 ? `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")}` : `${m} min`}</option>
                ))}
              </select>
            </label>
            <label>
              {t("setlist.startTime")}
              <input className="text-input" type="time" value={c.startTime ?? ""} onChange={(e) => upd({ startTime: e.target.value || null })} />
            </label>
          </div>
        </section>
        <section>
          <h3>{t("setlist.include")}</h3>
          <div className="sl-chips">
            {genreNames.map((g0) => (
              <button key={g0} className="chip" aria-pressed={c.genres.includes(g0)} onClick={() => upd({ genres: toggle(c.genres, g0) })}>{g0}</button>
            ))}
          </div>
          {c.genres.length > 1 && (
            <div className="sl-shares">
              <span className="small muted">{t("setlist.shares")}</span>
              {c.genres.map((g0) => (
                <label key={g0} className="small">
                  {g0} <input className="text-input" type="number" min={0} max={100} value={c.genreShare.find((x) => x[0] === g0)?.[1] ?? ""} onChange={(e) => upd({ genreShare: [...c.genreShare.filter((x) => x[0] !== g0), ...(e.target.value ? [[g0, Number(e.target.value)] as [string, number]] : [])] })} /> %
                </label>
              ))}
            </div>
          )}
          <div className="qf-range">
            <label>
              {t("quickFilters.year")} {t("quickFilters.from")}
              <input className="text-input" type="number" value={c.years?.min ?? ""} onChange={(e) => upd({ years: e.target.value || c.years?.max != null ? { min: e.target.value ? Number(e.target.value) : null, max: c.years?.max ?? null } : null })} />
            </label>
            <label>
              {t("quickFilters.to")}
              <input className="text-input" type="number" value={c.years?.max ?? ""} onChange={(e) => upd({ years: e.target.value || c.years?.min != null ? { min: c.years?.min ?? null, max: e.target.value ? Number(e.target.value) : null } : null })} />
            </label>
            <label>
              {t("quickFilters.rating")}
              <select className="text-input" value={c.minRating} onChange={(e) => upd({ minRating: Number(e.target.value) })}>
                {[0, 1, 2, 3, 4, 5].map((n) => (
                  <option key={n} value={n}>{n ? `${"★".repeat(n)}+` : "—"}</option>
                ))}
              </select>
            </label>
          </div>
          <div className="sl-chips">
            {COMMON_LANGS.slice(0, 10).map((l) => (
              <button key={l} className="chip" aria-pressed={c.languages.includes(l)} onClick={() => upd({ languages: toggle(c.languages, l) })}>{langLabel(l, i18n.language)}</button>
            ))}
          </div>
          <label className="small">
            {t("setlist.sources")}
            <select className="text-input" multiple value={c.sources.map(String)} onChange={(e) => upd({ sources: [...e.target.selectedOptions].map((o) => Number(o.value)) })}>
              {playlists.map((pl) => (
                <option key={pl.id} value={pl.id}>{pl.name}</option>
              ))}
            </select>
          </label>
          <label className="small">
            {t("setlist.favArtists")}
            <input className="text-input" value={c.favArtists.join(", ")} onChange={(e) => upd({ favArtists: e.target.value.split(",").map((x) => x.trim()).filter(Boolean) })} />
          </label>
          <div className="small">{t("setlist.favTitles")}</div>
          <TrackPicker placeholder={t("setlist.addFavorite")} onPick={(r) => { setLabels((m) => new Map(m).set(r.id, `${r.mainArtist} – ${r.title}`)); upd({ favTitles: [...c.favTitles.filter((f) => f.id !== r.id), { id: r.id, kind: "prefer" }] }); }} />
          <ul className="sl-list">
            {c.favTitles.map((f) => (
              <li key={f.id}>
                <span>{name_(f.id)}</span>
                <select className="text-input" value={f.kind} onChange={(e) => upd({ favTitles: c.favTitles.map((x) => (x.id === f.id ? { ...x, kind: e.target.value as "must" | "prefer" } : x)) })}>
                  <option value="must">{t("setlist.must")}</option>
                  <option value="prefer">{t("setlist.prefer")}</option>
                </select>
                <button className="icon-btn" aria-label={t("common.cancel")} onClick={() => upd({ favTitles: c.favTitles.filter((x) => x.id !== f.id) })}><X size={12} aria-hidden /></button>
              </li>
            ))}
          </ul>
        </section>
        <section>
          <h3>{t("setlist.ban")}</h3>
          <div className="sl-chips">
            {genreNames.map((g0) => (
              <button key={g0} className="chip" aria-pressed={c.banGenres.includes(g0)} onClick={() => upd({ banGenres: toggle(c.banGenres, g0) })}>{g0}</button>
            ))}
          </div>
          <label className="small">
            {t("setlist.banArtists")}
            <input className="text-input" value={c.banArtists.join(", ")} onChange={(e) => upd({ banArtists: e.target.value.split(",").map((x) => x.trim()).filter(Boolean) })} />
          </label>
          <TrackPicker placeholder={t("setlist.banTitle")} onPick={(r) => { setLabels((m) => new Map(m).set(r.id, `${r.mainArtist} – ${r.title}`)); upd({ banTitles: [...new Set([...c.banTitles, r.id])] }); }} />
          <ul className="sl-list">
            {c.banTitles.map((id) => (
              <li key={id}>
                <span>{name_(id)}</span>
                <button className="icon-btn" aria-label={t("common.cancel")} onClick={() => upd({ banTitles: c.banTitles.filter((x) => x !== id) })}><X size={12} aria-hidden /></button>
              </li>
            ))}
          </ul>
          <label className="check-row small"><input type="checkbox" checked={c.banLowQuality} onChange={(e) => upd({ banLowQuality: e.target.checked })} /> {t("setlist.banLowQuality")}</label>
          <label className="check-row small"><input type="checkbox" checked={c.banRecentDays != null} onChange={(e) => upd({ banRecentDays: e.target.checked ? 14 : null })} /> {t("setlist.banRecent")}
            {c.banRecentDays != null && <input className="text-input sl-num" type="number" min={1} value={c.banRecentDays} onChange={(e) => upd({ banRecentDays: Number(e.target.value) || 1 })} />} {c.banRecentDays != null && t("setlist.days")}
          </label>
          <label className="check-row small"><input type="checkbox" checked={c.banOverplayed != null} onChange={(e) => upd({ banOverplayed: e.target.checked ? 30 : null })} /> {t("setlist.banOverplayed")}
            {c.banOverplayed != null && <input className="text-input sl-num" type="number" min={1} value={c.banOverplayed} onChange={(e) => upd({ banOverplayed: Number(e.target.value) || 1 })} />}
          </label>
        </section>
        <section>
          <h3>{t("setlist.options")}</h3>
          <label className="small">
            <span>{t("setlist.rhythm")} <HelpTip id="rhythm" /></span>
            <select className="text-input" value={c.rhythm} onChange={(e) => upd({ rhythm: e.target.value as Criteria["rhythm"] })}>
              {(["progressive", "dynamic", "stable", "custom"] as const).map((r) => (
                <option key={r} value={r}>{t(`setlist.rhythms.${r}`)}</option>
              ))}
            </select>
          </label>
          {c.rhythm === "dynamic" && (
            <label className="small">
              {t("setlist.period", { n: c.periodMin })}
              <input type="range" min={20} max={60} step={5} value={c.periodMin} onChange={(e) => upd({ periodMin: Number(e.target.value) })} />
            </label>
          )}
          {c.rhythm === "custom" && <CurveEditor value={c.customCurve} onChange={(v) => upd({ customCurve: v })} />}
          <div className="qf-range">
            <label>
              <span>{t("setlist.remixes")} <HelpTip id="remixes" /></span>
              <select className="text-input" value={c.remixes} onChange={(e) => upd({ remixes: e.target.value as Criteria["remixes"] })}>
                {(["avoid", "neutral", "favor"] as const).map((r) => (
                  <option key={r} value={r}>{t(`setlist.remixesOpt.${r}`)}</option>
                ))}
              </select>
            </label>
            <label>
              {t("setlist.versions")}
              <select className="text-input" value={c.versions} onChange={(e) => upd({ versions: e.target.value as Criteria["versions"] })}>
                {(["extended", "radio", "any"] as const).map((r) => (
                  <option key={r} value={r}>{t(`setlist.versionsOpt.${r}`)}</option>
                ))}
              </select>
            </label>
          </div>
          <div className="qf-range">
            <label>BPM min<input className="text-input" type="number" value={c.bpmMin ?? ""} placeholder={t("setlist.auto")} onChange={(e) => upd({ bpmMin: e.target.value ? Number(e.target.value) : null })} /></label>
            <label>BPM max<input className="text-input" type="number" value={c.bpmMax ?? ""} placeholder={t("setlist.auto")} onChange={(e) => upd({ bpmMax: e.target.value ? Number(e.target.value) : null })} /></label>
            <label>{t("setlist.gap")}<input className="text-input" type="number" min={1} max={20} value={c.maxGapPct} onChange={(e) => upd({ maxGapPct: Number(e.target.value) || 6 })} /></label>
          </div>
          <label className="small">
            <span>{t("setlist.harmony")} <HelpTip id="harmony" /></span>
            <select className="text-input" value={c.harmony} onChange={(e) => upd({ harmony: e.target.value as Criteria["harmony"] })}>
              {(["strict", "soft", "ignore"] as const).map((r) => (
                <option key={r} value={r}>{t(`setlist.harmonyOpt.${r}`)}</option>
              ))}
            </select>
          </label>
          <div className="qf-range">
            <label><span>{t("setlist.artistEvery")} <HelpTip id="diversity" /></span><input className="text-input" type="number" min={1} value={c.artistEvery} onChange={(e) => upd({ artistEvery: Number(e.target.value) || 1 })} /></label>
            <label>{t("setlist.genreRun")}<input className="text-input" type="number" min={1} value={c.genreRun} onChange={(e) => upd({ genreRun: Number(e.target.value) || 1 })} /></label>
            <label>{t("setlist.overlap")}<input className="text-input" type="number" min={0} max={120} value={c.mixOverlapS} onChange={(e) => upd({ mixOverlapS: Number(e.target.value) || 0 })} /></label>
          </div>
          <details>
            <summary className="small"><SlidersHorizontal size={12} aria-hidden /> {t("setlist.advanced")}</summary>
            {(Object.keys(c.weights) as (keyof Criteria["weights"])[]).map((k) => (
              <label key={k} className="small sl-weight">
                {t(`setlist.weights.${k}`)}
                <input type="range" min={0} max={0.6} step={0.05} value={c.weights[k]} onChange={(e) => upd({ weights: { ...c.weights, [k]: Number(e.target.value) } })} />
                <span className="tabular">{c.weights[k].toFixed(2)}</span>
              </label>
            ))}
          </details>
        </section>
        <div className="sl-generate">
          <button className="btn btn-primary" disabled={busy} onClick={() => void generate()}>
            <Wand2 size={16} aria-hidden /> {busy ? t("setlist.generating") : t("setlist.generate")}
          </button>
          <button className="btn" disabled={busy} onClick={() => void generate(Math.floor(Math.random() * 1e9))} title={t("setlist.newSeedHint")}>
            <Shuffle size={16} aria-hidden /> {t("setlist.newSeed")}
          </button>
        </div>
      </aside>

      <section className="sl-result" aria-label={t("setlist.result")}>
        {!g ? (
          <p className="hint">{t("setlist.intro")}</p>
        ) : (
          <>
            <div className="row-between sl-head">
              <div>
                <strong>{t("setlist.summary", { count: g.ids.length, got: formatDuration(g.totalMs), target: formatDuration(g.targetMs) })}</strong>
                <div className="small muted">{t("setlist.poolInfo", { pool: g.pool, seed: g.seed, lo: Math.round(g.bpmMin), hi: Math.round(g.bpmMax) })}</div>
              </div>
              <div className="sl-actions">
                <input className="text-input" value={name} onChange={(e) => setName(e.target.value)} aria-label={t("setlist.name")} />
                <button className="btn btn-small" onClick={() => void save()}><Save size={14} aria-hidden /> {t("setlist.save")}</button>
                <button className="btn btn-small" disabled={busy || !c.locked.length} onClick={() => void generate(Math.floor(Math.random() * 1e9), true)}><RefreshCw size={14} aria-hidden /> {t("setlist.regenLocked")}</button>
                <button className="btn btn-small" onClick={() => p.onContinuous(ids)}><Radio size={14} aria-hidden /> {t("setlist.continuous")}</button>
                <button className="btn btn-small" onClick={() => p.onExport(ids)}>{t("setlist.export")}</button>
                <button className="btn btn-small" onClick={() => window.print()}><Printer size={14} aria-hidden /> {t("setlist.print")}</button>
              </div>
            </div>
            {versions.length > 0 && (
              <div className="sl-versions small">
                {t("setlist.versionsLabel")}{" "}
                {versions.map((v, i) => {
                  const prev = versions[i - 1]?.ids ?? [];
                  const diff = i ? v.ids.filter((x) => !prev.includes(x)).length : 0;
                  return (
                    <button key={i} className="chip" onClick={() => void reanalyze(v.ids)} title={i ? t("setlist.diff", { n: diff }) : undefined}>
                      {v.label}
                      {i > 0 && <span className="muted"> ±{diff}</span>}
                    </button>
                  );
                })}
              </div>
            )}
            {g.alerts.length > 0 && (
              <details className="sl-alerts" open={g.alerts.some((a) => a.kind !== "no_key" && a.kind !== "no_bpm")}>
                <summary>{t("setlist.alerts", { count: g.alerts.length })}</summary>
                <ul className="small">
                  {g.alerts.map((a, i) => (
                    <li key={i}>
                      {t(`setlist.alert.${a.kind}`, { n: a.index != null ? a.index + 1 : "", name: a.id != null ? name_(a.id) : "" })}
                    </li>
                  ))}
                </ul>
              </details>
            )}
            <Chart g={g} />
            <ol className="sl-items">
              {g.items.map((it, i) => {
                const r = rows.get(it.id);
                const tr = it.transition;
                return (
                  <li key={`${it.id}-${i}`} className={tr?.weak ? "weak" : undefined}>
                    {tr && (
                      <div className="sl-trans small">
                        <span className={`match-badge key-${tr.key}`}>{t(`setlist.keys.${tr.key}`)}</span>
                        {tr.bpmGapPct != null && <span className="muted"> {tr.bpmGapPct > 0 ? "+" : ""}{tr.bpmGapPct} %</span>}
                        {i > 0 && (
                          <button className="link-btn small" onClick={() => p.onTestTransition(ids[i - 1], it.id)}>{t("setlist.test")}</button>
                        )}
                      </div>
                    )}
                    <div className="sl-row">
                      <span className="tabular sl-time">{startClock(it.startMs)}</span>
                      <button className="link-btn sl-name" onClick={() => p.onPlay(it.id)}>{name_(it.id)}</button>
                      <span className="tabular small">{r?.bpm ? Math.round(r.bpm) : "—"} · {r?.key ? formatKey(r.key, p.keyNotation) : "—"} · {it.energy ?? "—"}</span>
                      <span className="sl-reasons">
                        {it.reasons.map((x) => (
                          <span key={x} className="match-badge">{t(`setlist.reasons.${x}`)}</span>
                        ))}
                      </span>
                      <button className="icon-btn" aria-pressed={isLocked(it.id)} onClick={() => toggleLock(i, it.id)} title={t("setlist.lock")} aria-label={t("setlist.lock")}>
                        {isLocked(it.id) ? <Lock size={14} aria-hidden /> : <LockOpen size={14} aria-hidden />}
                      </button>
                      <button className="icon-btn" onClick={() => void setlistAlternatives(c, ids, i).then((a) => setAlts({ index: i, ids: a }))} title={t("setlist.alternatives")} aria-label={t("setlist.alternatives")}>
                        <Replace size={14} aria-hidden />
                      </button>
                      <button className="icon-btn" disabled={i === 0} onClick={() => move(i, -1)} aria-label={t("continuous.up")}><ArrowUp size={14} aria-hidden /></button>
                      <button className="icon-btn" disabled={i === ids.length - 1} onClick={() => move(i, 1)} aria-label={t("continuous.down")}><ArrowDown size={14} aria-hidden /></button>
                      <button className="icon-btn" onClick={() => void reanalyze(ids.filter((_, k) => k !== i))} aria-label={t("setlist.remove")}><X size={14} aria-hidden /></button>
                    </div>
                    {alts?.index === i && (
                      <div className="sl-alts small">
                        {alts.ids.map((a) => (
                          <button key={a} className="chip" onClick={() => { const next = [...ids]; next[i] = a; setAlts(null); void reanalyze(next); }}>{name_(a)}</button>
                        ))}
                        <button className="link-btn small" onClick={() => setAlts(null)}>{t("common.cancel")}</button>
                      </div>
                    )}
                  </li>
                );
              })}
            </ol>
            {p.selection.length > 0 && (
              <button className="btn btn-small" onClick={() => void reanalyze([...ids, ...p.selection.filter((x) => !ids.includes(x))])}>{t("setlist.insertSelection", { count: p.selection.length })}</button>
            )}
          </>
        )}
      </section>
    </div>
  );
}
