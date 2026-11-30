import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Circle, Download, Headphones, Link2, Lock, LockOpen, Pause, Play, RotateCcw, Save, Square, Wand2 } from "lucide-react";
import {
  studioDeck,
  studioExport,
  studioGrid,
  studioLoad,
  studioOpen,
  studioPrepare,
  studioReplay,
  studioSave,
  studioSet,
  studioState,
  studioStop,
  studioTransitions,
  studioWaveform,
  type DeckState,
  type StudioState,
  type TransitionInfo,
} from "../core/studio";
import { libraryRows, type TrackRow } from "../core/library";
import { formatDuration, formatKey } from "../core/format";
import { useDropTarget } from "../core/dnd";
import { useAction } from "../core/keys";
import { pickSave } from "../core/rekordbox";
import { isCoreError } from "../core/api";
import { HelpTip } from "./HelpUi";
import { Knob } from "./Knob";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

/** Compatibilité de deux tonalités Camelot (« 8A », « 9A »). */
function camelotCompat(a?: string | null, b?: string | null): "same" | "compatible" | "close" | "clash" | "unknown" {
  const p = (k?: string | null) => {
    const m = /^(\d{1,2})([AB])$/i.exec(k ?? "");
    return m ? { n: Number(m[1]), l: m[2].toUpperCase() } : null;
  };
  const x = p(a);
  const y = p(b);
  if (!x || !y) return "unknown";
  const d = (((y.n - x.n) % 12) + 12) % 12;
  if (d === 0 && x.l === y.l) return "same";
  if ((d === 0 && x.l !== y.l) || ((d === 1 || d === 11) && x.l === y.l)) return "compatible";
  if ((d === 2 || d === 10) && x.l === y.l) return "close";
  return "clash";
}

/** Forme d'onde : vue générale (tout le morceau) ou zoomée (±`span` s autour de la position). */
function Wave({ peaks, d, zoom, color }: { peaks: number[]; d: DeckState; zoom?: number; color: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const w = (c.width = c.clientWidth * devicePixelRatio);
    const h = (c.height = c.clientHeight * devicePixelRatio);
    const g = c.getContext("2d");
    if (!g) return;
    g.clearRect(0, 0, w, h);
    if (!peaks.length || !d.duration) return;
    const from = zoom ? d.pos - zoom : 0;
    const to = zoom ? d.pos + zoom : d.duration;
    const sx = (t: number) => ((t - from) / (to - from)) * w;
    // Pics : 1 valeur toutes les 10 ms.
    g.fillStyle = color;
    for (let x = 0; x < w; x++) {
      const t0 = from + (x / w) * (to - from);
      const t1 = from + ((x + 1) / w) * (to - from);
      let m = 0;
      for (let i = Math.max(0, Math.floor(t0 * 100)); i <= Math.min(peaks.length - 1, Math.floor(t1 * 100)); i++) m = Math.max(m, peaks[i]);
      const y = (m / 255) * (h / 2);
      g.fillRect(x, h / 2 - y, 1, y * 2 || 1);
    }
    // Grille : temps et mesures.
    if (zoom && d.grid) {
      const beat = 60 / d.grid.bpm;
      let k = Math.ceil((from - d.grid.start) / beat);
      for (let t = d.grid.start + k * beat; t < to; t += beat, k++) {
        const bar = k % 4 === 0;
        g.fillStyle = bar ? "rgba(255,255,255,0.85)" : "rgba(255,255,255,0.35)";
        g.fillRect(sx(t), 0, bar ? 2 : 1, h);
        if (bar) {
          g.fillStyle = "rgba(255,255,255,0.8)";
          g.font = `${10 * devicePixelRatio}px sans-serif`;
          g.fillText(String(Math.floor(k / 4) + 1), sx(t) + 3, 11 * devicePixelRatio);
        }
      }
    }
    // Repères : point d'entrée, de sortie, cue, boucle.
    const mark = (t: number | null, col: string) => {
      if (t == null || t < from || t > to) return;
      g.fillStyle = col;
      g.fillRect(sx(t) - 1, 0, 2, h);
    };
    mark(d.entry, "#2ecc71");
    mark(d.exit, "#e74c3c");
    mark(d.cue, "#f1c40f");
    if (d.looping) {
      g.fillStyle = "rgba(52,152,219,0.25)";
      g.fillRect(sx(d.looping[0]), 0, sx(d.looping[1]) - sx(d.looping[0]), h);
    }
    // Tête de lecture.
    g.fillStyle = "#fff";
    g.fillRect(zoom ? w / 2 - 1 : sx(d.pos) - 1, 0, 2, h);
  }, [peaks, d, zoom, color]);
  return <canvas ref={ref} className={zoom ? "st-wave zoom" : "st-wave"} />;
}

/** Niveau en dB ↔ gain linéaire ; −26 dB ou moins = coupure totale. */
const KILL_DB = -26;
const dbToLin = (d: number) => (d <= KILL_DB ? 0 : Math.round(10 ** (d / 20) * 1000) / 1000);
const linToDb = (l: number) => (l <= 0 ? KILL_DB : Math.max(KILL_DB, Math.min(6, Math.round(20 * Math.log10(l) * 2) / 2)));
const dbText = (d: number, kill: string) => (d <= KILL_DB ? kill : `${d > 0 ? "+" : ""}${d.toLocaleString(undefined, { maximumFractionDigits: 1 })} dB`);

/** Bouton rotatif d'une voie (comme dans Remaster), avec coupure totale pour l'égaliseur. */
function MixKnob({ label, lin, min, onChange, kill }: { label: string; lin: number; min: number; onChange: (lin: number) => void; kill?: boolean }) {
  const { t } = useTranslation();
  const db = linToDb(lin);
  return (
    <div className="st-knob">
      <Knob compact label={label} value={Math.max(min, db)} min={min} max={6} step={0.5} def={0} display={dbText(db, t("studio.killed"))} onChange={(d) => onChange(dbToLin(d))} />
      {kill && (
        <button className={`st-kill${lin === 0 ? " on" : ""}`} onClick={() => onChange(lin === 0 ? 1 : 0)} title={t("studio.kill")} aria-pressed={lin === 0}>
          {t("studio.killShort")}
        </button>
      )}
    </div>
  );
}

function DeckPanel({ which, d, row, other, peaks, keyNotation, canCue, onLoad, onToast }: {
  which: "a" | "b";
  d: DeckState;
  row?: TrackRow;
  other?: TrackRow;
  peaks: number[];
  keyNotation: "camelot" | "musical";
  canCue: boolean;
  onLoad: (id: number) => void;
  onToast: Toast;
}) {
  const { t } = useTranslation();
  const [range, setRange] = useState(8);
  const [taps, setTaps] = useState<number[]>([]);
  const drop = useDropTarget<HTMLDivElement>("tracks", (p) => p.kind === "tracks" && p.ids[0] != null && onLoad(p.ids[0]));
  const cmd = (a: string, v?: number) =>
    void studioDeck(which, a, v).catch((e) => onToast(isCoreError(e) && e.detail.includes("continuous_active") ? t("continuous.previewBlocked") : isCoreError(e) && e.detail.includes("no_bpm") ? t("studio.noBpm") : t("errors.internal"), undefined, "error"));
  const keyA = row?.key ? formatKey(row.key, "camelot") : null;
  const keyB = other?.key ? formatKey(other.key, "camelot") : null;
  const compat = camelotCompat(keyA, keyB);
  const pct = (d.tempo - 1) * 100;
  const tap = () => {
    const now = performance.now();
    const list = [...taps.filter((x) => now - x < 3000), now];
    setTaps(list);
    if (list.length >= 4) {
      const iv = (list[list.length - 1] - list[0]) / (list.length - 1);
      const bpm = Math.round((60000 / iv) * 10) / 10;
      void studioGrid(which, d.grid?.start ?? d.pos, bpm);
    }
  };
  return (
    <section className={`st-deck deck-${which}`} ref={drop} aria-label={t(`studio.deck${which.toUpperCase()}`)}>
      <header>
        <strong className="st-letter">{which.toUpperCase()}</strong>
        <div className="st-title">
          {row ? `${row.mainArtist ? `${row.mainArtist} – ` : ""}${row.title ?? row.fileName}${row.version ? ` (${row.version})` : ""}` : t("studio.dropHere")}
        </div>
      </header>
      <div className="st-info tabular small">
        <span>{d.bpmOrig ? `${d.bpmOrig.toFixed(1)} → ${d.bpm?.toFixed(2)} BPM` : t("studio.noBpmShort")}</span>
        <span>{row?.key ? formatKey(row.key, keyNotation) : "—"}</span>
        <span className={`match-badge key-${compat}`}>{t(`setlist.keys.${compat}`)}</span>
        <span>{formatDuration(d.pos * 1000)} / −{formatDuration(Math.max(0, d.duration - d.pos) * 1000)}</span>
        {d.stretching && <span className="muted">{t("studio.stretching")}</span>}
      </div>
      <Wave peaks={peaks} d={d} color={which === "a" ? "#5dade2" : "#f5b041"} />
      <div className="st-buttons">
        <button className="btn" onClick={() => cmd("toggle")} disabled={d.id == null}>{d.playing ? <Pause size={16} aria-hidden /> : <Play size={16} aria-hidden />}</button>
        <button className="btn btn-small" onClick={() => cmd("cue")}>CUE</button>
        <button className="btn btn-small" onClick={() => cmd("set_cue")}>{t("studio.setCue")}</button>
        <button className="btn btn-small" onClick={() => cmd("sync")} disabled={!d.bpmOrig} title={d.bpmOrig ? t("studio.syncHint") : t("studio.noBpm")}><Link2 size={14} aria-hidden /> SYNC</button>
        <HelpTip id="sync" />
        <button className="icon-btn" aria-pressed={d.keylock} onClick={() => cmd("keylock", d.keylock ? 0 : 1)} title={t("studio.keylock")}>{d.keylock ? <Lock size={14} aria-hidden /> : <LockOpen size={14} aria-hidden />}</button>
        <HelpTip id="keylock" />
        <button className="icon-btn" aria-pressed={d.pfl} disabled={!canCue} onClick={() => cmd("pfl", d.pfl ? 0 : 1)} title={canCue ? t("studio.pfl") : t("studio.pflOff")}><Headphones size={14} aria-hidden /></button>
      </div>
      <div className="st-tempo">
        <select className="text-input" value={range} onChange={(e) => setRange(Number(e.target.value))} aria-label={t("studio.range")}>
          {[8, 16, 50].map((r) => (
            <option key={r} value={r}>±{r} %</option>
          ))}
        </select>
        <input className="st-range" type="range" min={-range} max={range} step={0.02} value={Math.max(-range, Math.min(range, pct))} onChange={(e) => cmd("tempo", 1 + Number(e.target.value) / 100)} onDoubleClick={() => cmd("tempo", 1)} aria-label={t("studio.tempo")} />
        <span className="tabular small">{pct >= 0 ? "+" : ""}{pct.toFixed(2)} %</span>
        <button className="btn btn-small" onClick={() => cmd("nudge", -0.01)} title={t("studio.nudge")}>−10 ms</button>
        <button className="btn btn-small" onClick={() => cmd("nudge", 0.01)} title={t("studio.nudge")}>+10 ms</button>
      </div>
      <div className="st-jumps small">
        {[-32, -16, -4, -1, 1, 4, 16, 32].map((n) => (
          <button key={n} className="chip" onClick={() => cmd("jump", n)}>{n > 0 ? `+${n}` : n}</button>
        ))}
        <span className="st-sep" />
        {[1, 2, 4, 8, 16, 32].map((n) => (
          <button key={n} className="chip" aria-pressed={!!d.looping && Math.abs((d.looping[1] - d.looping[0]) * (d.grid?.bpm ?? 120) / 60 - n) < 0.01} onClick={() => cmd("loop", n)}>⟳{n}</button>
        ))}
        <button className="chip" onClick={() => cmd("loop_off")} disabled={!d.looping}>{t("studio.loopOff")}</button>
      </div>
      {d.id != null && d.gridSource !== "rekordbox" && (
        <div className="st-grid small">
          <span className="muted">{d.gridSource === "manual" ? t("studio.gridManual") : d.gridSource === "tag" ? t("studio.gridTag") : t("studio.gridNone")}</span>
          <button className="btn btn-small" disabled={!d.bpmOrig} onClick={() => void studioGrid(which, d.pos, d.bpmOrig ?? 120)}>{t("studio.firstBeatHere")}</button>
          <button className="btn btn-small" disabled={!d.grid} onClick={() => d.grid && void studioGrid(which, d.grid.start - 0.01, d.grid.bpm)}>−10 ms</button>
          <button className="btn btn-small" disabled={!d.grid} onClick={() => d.grid && void studioGrid(which, d.grid.start + 0.01, d.grid.bpm)}>+10 ms</button>
          <button className="btn btn-small" onClick={tap}>{t("studio.tap")}</button>
        </div>
      )}
    </section>
  );
}

/** Studio (lot E) : deux platines, une table de mixage, préparer, rejouer, enregistrer. */
export function StudioView({ pair, selection, keyNotation, onToast }: { pair: [number, number] | null; selection: number[]; keyNotation: "camelot" | "musical"; onToast: Toast }) {
  const { t } = useTranslation();
  const [s, setS] = useState<StudioState | null>(null);
  const [rows, setRows] = useState<Map<number, TrackRow>>(new Map());
  const [peaks, setPeaks] = useState<{ a: number[]; b: number[] }>({ a: [], b: [] });
  const [bars, setBars] = useState(8);
  const [rating, setRating] = useState(0);
  const [comment, setComment] = useState("");
  const [saved, setSaved] = useState<TransitionInfo[]>([]);
  const refresh = () => void studioState().then(setS).catch(() => {});
  useEffect(() => {
    refresh();
    const h = setInterval(refresh, 120);
    return () => clearInterval(h);
  }, []);
  const load = async (d: "a" | "b", id: number) => {
    try {
      await studioLoad(d, id);
      setPeaks((p) => ({ ...p, [d]: [] }));
      const w = await studioWaveform(d);
      setPeaks((p) => ({ ...p, [d]: w }));
    } catch {
      onToast(t("studio.loadError"), undefined, "error");
    }
  };
  // « Tester cette transition » (set list, suggestions) : les deux morceaux, puis préparer.
  useEffect(() => {
    if (!pair) return;
    void (async () => {
      await load("a", pair[0]);
      await load("b", pair[1]);
      await studioPrepare(bars).catch(() => {});
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pair?.[0], pair?.[1]]);
  const ida = s?.a.id ?? null;
  const idb = s?.b.id ?? null;
  useEffect(() => {
    const want = [ida, idb].filter((x): x is number => x != null && !rows.has(x));
    if (want.length) void libraryRows(want).then((r) => setRows((m) => new Map([...m, ...r.map((x) => [x.id, x] as const)])));
    const list = async () => {
      const all = [...(ida != null ? await studioTransitions(ida) : []), ...(idb != null ? await studioTransitions(idb) : [])];
      setSaved(all.filter((x, i) => all.findIndex((y) => y.id === x.id) === i));
    };
    void list();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ida, idb]);
  const err = (e: unknown) => {
    const d = isCoreError(e) ? e.detail : "";
    onToast(d.includes("continuous_active") ? t("continuous.previewBlocked") : d.includes("two_tracks") ? t("studio.twoTracks") : d.includes("not_prepared") ? t("studio.notPrepared") : t("errors.internal"), undefined, "error");
  };
  const set = (ctl: string, v: number) => void studioSet(ctl, v).catch(err);
  const prepare = () => void studioPrepare(bars).then(refresh).catch(err);
  const replay = (record = false) => void studioReplay(record).then(refresh).catch(err);
  useAction("studio.playA", () => void studioDeck("a", "toggle").catch(err), true);
  useAction("studio.playB", () => void studioDeck("b", "toggle").catch(err), true);
  useAction("studio.syncB", () => void studioDeck("b", "sync").catch(err), true);
  useAction("studio.prepare", prepare, true);
  useAction("studio.replay", () => replay(false), true);
  useAction("studio.record", () => replay(true), true);
  const save = async () => {
    try {
      await studioSave(rating, comment);
      onToast(t("studio.saved"));
      if (ida != null) setSaved(await studioTransitions(ida));
    } catch (e) {
      err(e);
    }
  };
  const exportOne = async (x: TransitionInfo) => {
    const p = await pickSave(t("studio.export"), `${x.aTitle} → ${x.bTitle}.wav`.replace(/[\\/:*?"<>|]/g, "_"), "wav", "WAV");
    if (!p) return;
    try {
      onToast(t("studio.exporting"));
      await studioExport(x.id, p);
      onToast(t("studio.exported"));
    } catch (e) {
      onToast(isCoreError(e) && e.detail.includes("exists") ? t("studio.exists") : t("errors.internal"), undefined, "error");
    }
  };
  if (!s) return null;
  const vu = (v: number) => <span className="st-vu"><span style={{ height: `${Math.min(100, v * 100)}%` }} className={v > 0.95 ? "hot" : undefined} /></span>;
  const strip = (d: "a" | "b") => {
    const c = s[d].ch;
    return (
      <div className="st-strip">
        <strong>{d.toUpperCase()}</strong>
        <MixKnob label={t("studio.gain")} lin={c.gain} min={-12} onChange={(v) => set(`${d}.gain`, v)} />
        <MixKnob label={t("studio.high")} lin={c.high} min={KILL_DB} kill onChange={(v) => set(`${d}.high`, v)} />
        <MixKnob label={t("studio.mid")} lin={c.mid} min={KILL_DB} kill onChange={(v) => set(`${d}.mid`, v)} />
        <MixKnob label={t("studio.low")} lin={c.low} min={KILL_DB} kill onChange={(v) => set(`${d}.low`, v)} />
        <div className="st-knob">
          <Knob
            compact
            label={t("studio.filter")}
            value={Math.round(c.filter * 100)}
            min={-100}
            max={100}
            step={1}
            def={0}
            display={Math.abs(c.filter) < 0.02 ? t("studio.filterOff") : c.filter < 0 ? `${t("studio.lowPass")} ${Math.round(-c.filter * 100)} %` : `${t("studio.highPass")} ${Math.round(c.filter * 100)} %`}
            onChange={(v) => set(`${d}.filter`, v / 100)}
          />
        </div>
        <label className="st-fader">
          <input className="st-range" type="range" min={0} max={1} step={0.01} value={c.fader} onChange={(e) => set(`${d}.fader`, Number(e.target.value))} onDoubleClick={() => set(`${d}.fader`, 1)} aria-label={t("studio.fader")} />
          {vu(s.vu[d === "a" ? 0 : 1])}
        </label>
      </div>
    );
  };
  return (
    <div className="studio">
      <div className="st-decks">
        <DeckPanel which="a" d={s.a} row={ida != null ? rows.get(ida) : undefined} other={idb != null ? rows.get(idb) : undefined} peaks={peaks.a} keyNotation={keyNotation} canCue={s.canCue} onLoad={(id) => void load("a", id)} onToast={onToast} />
        <div className="st-mixer" aria-label={t("studio.mixer")}>
          {strip("a")}
          {strip("b")}
          <div className="st-master">
            <label className="small">
              {t("studio.crossfader")}
              <input className="st-range" type="range" min={-1} max={1} step={0.01} value={s.xfader} onChange={(e) => set("xfader", Number(e.target.value))} onDoubleClick={() => set("xfader", 0)} />
            </label>
            <label className="check-row small">
              <input type="checkbox" checked={s.sharp} onChange={(e) => set("curve", e.target.checked ? 1 : 0)} /> {t("studio.sharp")}
            </label>
            <MixKnob label={t("studio.master")} lin={s.master} min={-24} onChange={(v) => set("master", Math.min(1.5, v))} />
            {vu(s.vu[2])}
          </div>
        </div>
        <DeckPanel which="b" d={s.b} row={idb != null ? rows.get(idb) : undefined} other={ida != null ? rows.get(ida) : undefined} peaks={peaks.b} keyNotation={keyNotation} canCue={s.canCue} onLoad={(id) => void load("b", id)} onToast={onToast} />
      </div>
      <div className="st-zooms">
        <Wave peaks={peaks.a} d={s.a} zoom={4} color="#5dade2" />
        <Wave peaks={peaks.b} d={s.b} zoom={4} color="#f5b041" />
      </div>
      <div className="st-transport">
        <button className="btn btn-small" disabled={!selection.length} onClick={() => void load("a", selection[0])}>{t("studio.loadA")}</button>
        <button className="btn btn-small" disabled={!selection.length} onClick={() => void load("b", selection[selection.length > 1 ? 1 : 0])}>{t("studio.loadB")}</button>
        <span className="st-sep" />
        <label className="small">
          {t("studio.prelisten")}
          <select className="text-input" value={bars} onChange={(e) => setBars(Number(e.target.value))}>
            {[4, 8, 16, 32].map((b) => (
              <option key={b} value={b}>{t("studio.bars", { n: b })}</option>
            ))}
          </select>
        </label>
        <button className="btn btn-primary" disabled={ida == null || idb == null} onClick={prepare}><Wand2 size={14} aria-hidden /> {t("studio.prepare")}</button>
        <button className="btn" disabled={!s.prepared} onClick={() => replay(false)}><RotateCcw size={14} aria-hidden /> {t("studio.replay")}</button>
        <button className={`btn${s.recording ? " st-rec" : ""}`} disabled={!s.prepared} onClick={() => replay(true)}><Circle size={14} aria-hidden /> {s.recording ? t("studio.recording") : t("studio.record")}</button>
        <button className="btn" onClick={() => void studioStop()}><Square size={14} aria-hidden /> {t("studio.stop")}</button>
        <span className="muted small">{t("studio.gestures", { n: s.gestures })}</span>
        <span className="st-sep" />
        <span className="st-stars" role="radiogroup" aria-label={t("studio.rating")}>
          {[1, 2, 3, 4, 5].map((n) => (
            <button key={n} className={`st-star${n <= rating ? " on" : ""}`} onClick={() => setRating(n === rating ? 0 : n)} aria-label={`${n}`}>★</button>
          ))}
        </span>
        <input className="text-input" value={comment} placeholder={t("studio.comment")} onChange={(e) => setComment(e.target.value)} aria-label={t("studio.comment")} />
        <button className="btn" disabled={!s.prepared} onClick={() => void save()}><Save size={14} aria-hidden /> {t("studio.save")}</button>
      </div>
      {saved.length > 0 && (
        <div className="st-saved small">
          <strong>{t("studio.savedList")}</strong>
          {saved.map((x) => (
            <div key={x.id} className="st-saved-row">
              <span>{x.aTitle} → {x.bTitle}</span>
              <span className="muted">{"★".repeat(x.rating)} {x.comment}</span>
              <button className="btn btn-small" onClick={() => void studioOpen(x.id).then(async () => { setPeaks({ a: await studioWaveform("a"), b: await studioWaveform("b") }); }).catch(err)}>{t("studio.open")}</button>
              <button className="btn btn-small" onClick={() => void exportOne(x)}><Download size={12} aria-hidden /> {t("studio.exportShort")}</button>
            </div>
          ))}
        </div>
      )}
      <p className="hint small">{t("studio.hint")}</p>
    </div>
  );
}
