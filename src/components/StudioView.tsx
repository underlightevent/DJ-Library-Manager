import { memo, useEffect, useMemo, useRef, useState, type PointerEvent as RPointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { Circle, Download, Headphones, Link2, Lock, LockOpen, Pause, Play, RotateCcw, Save, Search, SkipBack, Square, Wand2 } from "lucide-react";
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
import { emptyQuery, libraryRows, type SortKey, type TrackRow } from "../core/library";
import { useLibrary } from "../core/useLibrary";
import { formatDuration, formatKey } from "../core/format";
import { useDropTarget } from "../core/dnd";
import { useAction } from "../core/keys";
import { pickSave } from "../core/rekordbox";
import { isCoreError } from "../core/api";
import { HelpTip } from "./HelpUi";
import { Knob } from "./Knob";
import { TrackTable } from "./table/TrackTable";
import { useShortcutText } from "./Shortcuts";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
type D = "a" | "b";
const COLOR: Record<D, string> = { a: "#4aa3df", b: "#f0a030" };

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

/** Position actuelle, calculée à chaque image entre deux nouvelles du cœur (affichage fluide). */
function livePos(d: DeckState, at: number): number {
  if (!d.playing) return d.pos;
  let p = d.pos + ((performance.now() - at) / 1000) * d.tempo;
  if (d.looping && p >= d.looping[1]) p = d.looping[0] + ((p - d.looping[0]) % (d.looping[1] - d.looping[0]));
  return Math.min(p, d.duration);
}

/** Forme d'onde dessinée à chaque image : générale (tout le morceau) ou zoomée (±`span` s).
 * Un clic (ou un glissé) place la lecture à cet endroit. */
function Wave({ peaks, state, color, span, onSeek, label }: {
  peaks: number[];
  state: { d: DeckState; at: number };
  color: string;
  span?: number;
  onSeek: (t: number) => void;
  label: string;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const live = useRef(state);
  live.current = state;
  const cache = useRef<HTMLCanvasElement | null>(null);
  // Formes d'onde en couleurs : 4 valeurs toutes les 10 ms (crête, rouge = graves, vert = médiums,
  // bleu = aigus). Les couleurs sont préparées une fois pour un dessin rapide à chaque image.
  const wave = useMemo(() => {
    const n = Math.floor(peaks.length / 4);
    const pk = new Uint8Array(n);
    const col: string[] = new Array(n);
    for (let i = 0; i < n; i++) {
      pk[i] = peaks[i * 4];
      col[i] = `rgb(${peaks[i * 4 + 1]},${peaks[i * 4 + 2]},${peaks[i * 4 + 3]})`;
    }
    return { n, pk, col };
  }, [peaks]);
  useEffect(() => {
    cache.current = null;
  }, [peaks, span]);
  useEffect(() => {
    let raf = 0;
    const draw = () => {
      raf = requestAnimationFrame(draw);
      const c = ref.current;
      if (!c) return;
      const dpr = window.devicePixelRatio || 1;
      const w = Math.max(1, Math.round(c.clientWidth * dpr));
      const h = Math.max(1, Math.round(c.clientHeight * dpr));
      if (c.width !== w || c.height !== h) {
        c.width = w;
        c.height = h;
        cache.current = null;
      }
      const g = c.getContext("2d");
      if (!g) return;
      const { d, at } = live.current;
      const pos = livePos(d, at);
      g.clearRect(0, 0, w, h);
      if (!wave.n || !d.duration) return;
      const bars = (from: number, to: number, ctx: CanvasRenderingContext2D) => {
        const per = (to - from) / w;
        for (let x = 0; x < w; x++) {
          const t0 = from + x * per;
          let m = 0;
          let at = -1;
          const i0 = Math.max(0, Math.floor(t0 * 100));
          const i1 = Math.min(wave.n - 1, Math.floor((t0 + per) * 100));
          for (let i = i0; i <= i1; i++)
            if (wave.pk[i] >= m) {
              m = wave.pk[i];
              at = i;
            }
          const y = (m / 255) * (h / 2 - 2);
          if (y > 0 && at >= 0) {
            ctx.fillStyle = wave.col[at];
            ctx.fillRect(x, h / 2 - y, 1, y * 2);
          }
        }
        // Repère de la platine (A bleue, B orange) : fin liseré en haut.
        ctx.fillStyle = color;
        ctx.fillRect(0, 0, w, Math.max(2, Math.round(h / 40)));
      };
      const from = span ? pos - span : 0;
      const to = span ? pos + span : d.duration;
      const sx = (t: number) => ((t - from) / (to - from)) * w;
      if (span) {
        bars(from, to, g);
      } else {
        // Vue générale : dessinée une fois de côté, puis recopiée à chaque image.
        if (!cache.current) {
          const off = document.createElement("canvas");
          off.width = w;
          off.height = h;
          const oc = off.getContext("2d");
          if (oc) bars(0, d.duration, oc);
          cache.current = off;
        }
        g.drawImage(cache.current, 0, 0);
        // Partie déjà jouée assombrie.
        g.fillStyle = "rgba(0,0,0,0.35)";
        g.fillRect(0, 0, sx(pos), h);
      }
      // Grille : temps, mesures et leur numéro (vue zoomée).
      if (span && d.grid) {
        const beat = 60 / d.grid.bpm;
        let k = Math.ceil((from - d.grid.start) / beat);
        g.font = `${10 * dpr}px sans-serif`;
        for (let t = d.grid.start + k * beat; t < to; t += beat, k++) {
          const bar = ((k % 4) + 4) % 4 === 0;
          g.fillStyle = bar ? "rgba(255,255,255,0.8)" : "rgba(255,255,255,0.25)";
          g.fillRect(Math.round(sx(t)), 0, bar ? 2 : 1, h);
          if (bar) g.fillText(String(Math.floor(k / 4) + 1), sx(t) + 4, 12 * dpr);
        }
      }
      const mark = (t: number | null, col: string) => {
        if (t == null || t < from || t > to) return;
        g.fillStyle = col;
        g.fillRect(Math.round(sx(t)) - 1, 0, 3, h);
      };
      mark(d.entry, "#2ecc71");
      mark(d.exit, "#e74c3c");
      mark(d.cue, "#f1c40f");
      if (d.looping) {
        g.fillStyle = "rgba(52,152,219,0.25)";
        g.fillRect(sx(d.looping[0]), 0, sx(d.looping[1]) - sx(d.looping[0]), h);
      }
      g.fillStyle = "#fff";
      g.fillRect(Math.round(span ? w / 2 : sx(pos)) - 1, 0, 2, h);
    };
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, [wave, color, span]);
  const seekAt = (e: RPointerEvent<HTMLCanvasElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    const x = (e.clientX - box.left) / box.width;
    const { d, at } = live.current;
    if (!d.duration) return;
    const t = span ? livePos(d, at) + (x - 0.5) * 2 * span : x * d.duration;
    onSeek(Math.max(0, Math.min(d.duration, t)));
  };
  return (
    <canvas
      ref={ref}
      className={span ? "sx-wave zoom" : "sx-wave"}
      role="slider"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={Math.round(state.d.duration)}
      aria-valuenow={Math.round(state.d.pos)}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        seekAt(e);
      }}
      onPointerMove={(e) => e.buttons === 1 && seekAt(e)}
    />
  );
}

/** Niveau en dB ↔ gain linéaire ; −26 dB ou moins = coupure totale. */
const KILL_DB = -26;
const dbToLin = (d: number) => (d <= KILL_DB ? 0 : Math.round(10 ** (d / 20) * 1000) / 1000);
const linToDb = (l: number) => (l <= 0 ? KILL_DB : Math.max(KILL_DB, Math.min(6, Math.round(20 * Math.log10(l) * 2) / 2)));
const dbText = (d: number, kill: string) => (d <= KILL_DB ? kill : `${d > 0 ? "+" : ""}${d.toLocaleString(undefined, { maximumFractionDigits: 1 })} dB`);

function MixKnob({ label, lin, min, onChange, kill }: { label: string; lin: number; min: number; onChange: (lin: number) => void; kill?: boolean }) {
  const { t } = useTranslation();
  const db = linToDb(lin);
  return (
    <div className="sx-knob">
      <Knob compact label={label} value={Math.max(min, db)} min={min} max={6} step={0.5} def={0} display={dbText(db, t("studio.killed"))} onChange={(d) => onChange(dbToLin(d))} />
      {kill && (
        <button className={`sx-kill${lin === 0 ? " on" : ""}`} onClick={() => onChange(lin === 0 ? 1 : 0)} title={t("studio.kill")} aria-pressed={lin === 0}>
          {t("studio.killShort")}
        </button>
      )}
    </div>
  );
}

/** Platine : en-tête bien lisible, forme d'onde cliquable, commandes groupées. */
function Deck({ which, d, at, row, otherKey, peaks, keyNotation, canCue, onLoad, onToast }: {
  which: D;
  d: DeckState;
  at: number;
  row?: TrackRow;
  otherKey?: string | null;
  peaks: number[];
  keyNotation: "camelot" | "musical";
  canCue: boolean;
  onLoad: (id: number) => void;
  onToast: Toast;
}) {
  const { t } = useTranslation();
  const sc = useShortcutText();
  const [range, setRange] = useState(8);
  const [taps, setTaps] = useState<number[]>([]);
  const [more, setMore] = useState<"loops" | "grid" | null>(null);
  const drop = useDropTarget<HTMLDivElement>("tracks", (p) => p.kind === "tracks" && p.ids[0] != null && onLoad(p.ids[0]));
  const cmd = (a: string, v?: number) =>
    void studioDeck(which, a, v).catch((e) =>
      onToast(isCoreError(e) && e.detail.includes("continuous_active") ? t("continuous.previewBlocked") : isCoreError(e) && e.detail.includes("no_bpm") ? t("studio.noBpm") : t("errors.internal"), undefined, "error"),
    );
  const keyA = d.key ? formatKey(d.key, "camelot") : null;
  const compat = camelotCompat(keyA, otherKey ? formatKey(otherKey, "camelot") : null);
  const [bpmText, setBpmText] = useState<string | null>(null);
  const setBpm = (v: number) => d.bpmOrig && v > 0 && cmd("tempo", Math.max(0.5, Math.min(1.5, v / d.bpmOrig)));
  // Recalage en direct : tant que le bouton est appuyé (Maj : plus fort).
  const bendDown = (sign: number) => (e: React.PointerEvent<HTMLButtonElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    cmd("bend", sign * (e.shiftKey ? 0.06 : 0.02));
  };
  const bendUp = () => d.bend !== 0 && cmd("bend", 0);
  const pct = (d.tempo - 1) * 100;
  const tap = () => {
    const now = performance.now();
    const list = [...taps.filter((x) => now - x < 3000), now];
    setTaps(list);
    if (list.length >= 4) {
      const iv = (list[list.length - 1] - list[0]) / (list.length - 1);
      void studioGrid(which, d.grid?.start ?? d.pos, Math.round((60000 / iv) * 10) / 10);
    }
  };
  const loaded = d.id != null;
  return (
    <section className={`sx-deck sx-deck-${which}${loaded ? "" : " empty"}`} ref={drop} aria-label={t(`studio.deck${which.toUpperCase()}`)} style={{ ["--deck" as string]: COLOR[which] }}>
      <header className="sx-head">
        <span className="sx-letter">{which.toUpperCase()}</span>
        <div className="sx-names">
          <div className="sx-title">{row ? row.title ?? row.fileName : t("studio.dropHere")}</div>
          <div className="sx-artist">{row ? `${row.mainArtist ?? ""}${row.version ? ` · ${row.version}` : ""}` : t("studio.dropHint")}</div>
        </div>
        <div className="sx-bpm">
          <strong className="tabular">{d.bpm ? d.bpm.toFixed(1) : d.analyzing ? "…" : "—"}</strong>
          <span>BPM</span>
        </div>
      </header>
      <div className="sx-meta small">
        <span className="sx-badge">{d.key ? formatKey(d.key, keyNotation) : d.analyzing ? t("studio.analyzing") : t("studio.noKey")}</span>
        {d.gridSource === "analysis" && <span className="muted">{t("studio.fromAnalysis")}</span>}
        <span className={`match-badge key-${compat}`}>{t(`setlist.keys.${compat}`)}</span>
        <span className="tabular">{formatDuration(d.pos * 1000)}</span>
        <span className="tabular muted">−{formatDuration(Math.max(0, d.duration - d.pos) * 1000)}</span>
        {d.stretching && <span className="sx-busy">{t("studio.stretching")}</span>}
      </div>
      <Wave peaks={peaks} state={{ d, at }} color={COLOR[which]} onSeek={(s) => cmd("seek", s)} label={t("studio.waveSeek")} />

      <div className="sx-transport">
        <button className="sx-play" onClick={() => cmd("toggle")} disabled={!loaded} title={`${t("studio.play")} (${sc(which === "a" ? "studio.playA" : "studio.playB")})`}>
          {d.playing ? <Pause size={22} aria-hidden /> : <Play size={22} aria-hidden />}
        </button>
        <button className="sx-btn" onClick={() => cmd("cue")} disabled={!loaded} title={t("studio.cueHint")}><SkipBack size={14} aria-hidden /> CUE</button>
        <button className="sx-btn" onClick={() => cmd("set_cue")} disabled={!loaded}>{t("studio.setCue")}</button>
        <button className="sx-btn sx-sync" onClick={() => cmd("sync")} disabled={!d.bpmOrig} title={d.bpmOrig ? t("studio.syncHint") : t("studio.noBpm")}>
          <Link2 size={14} aria-hidden /> SYNC
        </button>
        <HelpTip id="sync" />
        <span className="sx-spacer" />
        <button className={`sx-btn${d.keylock ? " on" : ""}`} aria-pressed={d.keylock} onClick={() => cmd("keylock", d.keylock ? 0 : 1)} title={t("studio.keylock")}>
          {d.keylock ? <Lock size={14} aria-hidden /> : <LockOpen size={14} aria-hidden />} {t("studio.keylockShort")}
        </button>
        <HelpTip id="keylock" />
        <button className={`sx-btn${d.pfl ? " on" : ""}`} aria-pressed={d.pfl} disabled={!canCue} onClick={() => cmd("pfl", d.pfl ? 0 : 1)} title={canCue ? t("studio.pfl") : t("studio.pflOff")}>
          <Headphones size={14} aria-hidden />
        </button>
      </div>

      <div className="sx-tempo">
        <span className="sx-label">{t("studio.tempo")}</span>
        <input className="sx-range" type="range" min={-range} max={range} step={0.02} value={Math.max(-range, Math.min(range, pct))} onChange={(e) => cmd("tempo", 1 + Number(e.target.value) / 100)} onDoubleClick={() => cmd("tempo", 1)} aria-label={t("studio.tempo")} />
        <strong className="tabular sx-pct">{pct >= 0 ? "+" : ""}{pct.toFixed(1)} %</strong>
        <select className="text-input sx-select" value={range} onChange={(e) => setRange(Number(e.target.value))} aria-label={t("studio.range")}>
          {[8, 16, 50].map((r) => (
            <option key={r} value={r}>±{r} %</option>
          ))}
        </select>
      </div>
      <div className="sx-tempo">
        <span className="sx-label">BPM</span>
        <button className="sx-btn small" disabled={!d.bpm} onClick={() => d.bpm && setBpm(d.bpm - 0.1)} title={t("studio.bpmMinus")}>−0,1</button>
        <input
          className="text-input sx-bpm-input tabular"
          inputMode="decimal"
          disabled={!d.bpmOrig}
          value={bpmText ?? (d.bpm ? d.bpm.toFixed(2) : "")}
          placeholder="—"
          aria-label={t("studio.bpmType")}
          title={t("studio.bpmType")}
          onFocus={(e) => setBpmText(e.target.value)}
          onChange={(e) => setBpmText(e.target.value)}
          onBlur={() => {
            if (bpmText != null) setBpm(Number(bpmText.replace(",", ".")));
            setBpmText(null);
          }}
          onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
        />
        <button className="sx-btn small" disabled={!d.bpm} onClick={() => d.bpm && setBpm(d.bpm + 0.1)} title={t("studio.bpmPlus")}>+0,1</button>
        <button className="sx-btn small" disabled={!d.bpmOrig} onClick={() => cmd("tempo", 1)} title={t("studio.bpmReset")}>{t("studio.bpmOrig")}</button>
      </div>
      <div className="sx-tempo sx-bend">
        <span className="sx-label">{t("studio.realign")}</span>
        <button className={`sx-btn${d.bend < 0 ? " on" : ""}`} disabled={!d.playing} onPointerDown={bendDown(-1)} onPointerUp={bendUp} onPointerCancel={bendUp} title={t("studio.slowHint")}>
          ⏪ {t("studio.slow")}
        </button>
        <button className={`sx-btn${d.bend > 0 ? " on" : ""}`} disabled={!d.playing} onPointerDown={bendDown(1)} onPointerUp={bendUp} onPointerCancel={bendUp} title={t("studio.fastHint")}>
          {t("studio.fast")} ⏩
        </button>
        <button className="sx-btn small" onClick={() => cmd("nudge", -0.01)} title={t("studio.nudge")}>−10 ms</button>
        <button className="sx-btn small" onClick={() => cmd("nudge", 0.01)} title={t("studio.nudge")}>+10 ms</button>
      </div>

      <div className="sx-tabs">
        <button className={`sx-tab${more === "loops" ? " on" : ""}`} onClick={() => setMore(more === "loops" ? null : "loops")}>{t("studio.loopsJumps")}</button>
        <button className={`sx-tab${more === "grid" ? " on" : ""}`} onClick={() => setMore(more === "grid" ? null : "grid")}>
          {t("studio.gridTab")} {loaded && d.gridSource !== "rekordbox" && <span className="sx-dot" title={t("studio.gridTag")} />}
        </button>
      </div>
      {more === "loops" && (
        <div className="sx-pad">
          <div className="sx-row">
            <span className="sx-label">{t("studio.jump")}</span>
            {[-16, -4, -1, 1, 4, 16].map((n) => (
              <button key={n} className="sx-chip" onClick={() => cmd("jump", n)}>{n > 0 ? `+${n}` : n}</button>
            ))}
          </div>
          <div className="sx-row">
            <span className="sx-label">{t("studio.loop")}</span>
            {[1, 2, 4, 8, 16, 32].map((n) => (
              <button key={n} className="sx-chip" aria-pressed={!!d.looping && Math.abs(((d.looping[1] - d.looping[0]) * (d.grid?.bpm ?? 120)) / 60 - n) < 0.01} onClick={() => cmd("loop", n)}>{n}</button>
            ))}
            <button className="sx-chip" onClick={() => cmd("loop_off")} disabled={!d.looping}>{t("studio.loopOff")}</button>
          </div>
        </div>
      )}
      {more === "grid" && (
        <div className="sx-pad">
          <p className="small muted">{d.gridSource === "rekordbox" ? t("studio.gridRekordbox") : d.gridSource === "manual" ? t("studio.gridManual") : d.gridSource === "tag" ? t("studio.gridTag") : t("studio.gridNone")}</p>
          <div className="sx-row">
            <button className="sx-chip" disabled={!d.bpmOrig} onClick={() => void studioGrid(which, d.pos, d.bpmOrig ?? 120)}>{t("studio.firstBeatHere")}</button>
            <button className="sx-chip" disabled={!d.grid} onClick={() => d.grid && void studioGrid(which, d.grid.start - 0.01, d.grid.bpm)}>−10 ms</button>
            <button className="sx-chip" disabled={!d.grid} onClick={() => d.grid && void studioGrid(which, d.grid.start + 0.01, d.grid.bpm)}>+10 ms</button>
            <button className="sx-chip" onClick={tap}>{t("studio.tap")}</button>
          </div>
        </div>
      )}
    </section>
  );
}

/** Bibliothèque intégrée en bas : chercher, puis glisser sur une platine ou « → A / → B ». */
const StudioLibrary = memo(function StudioLibrary({ keyNotation, onLoad }: { keyNotation: "camelot" | "musical"; onLoad: (d: D | "auto", id: number) => void }) {
  const { t } = useTranslation();
  const [search, setSearch] = useState("");
  const [sort, setSort] = useState<SortKey[]>([]);
  const [sel, setSel] = useState<Set<number>>(new Set());
  const lib = useLibrary({ ...emptyQuery, search, sort });
  const first = [...sel][0];
  return (
    <section className="sx-library" aria-label={t("studio.library")}>
      <div className="sx-lib-bar">
        <strong>{t("studio.library")}</strong>
        <label className="search sx-lib-search">
          <Search size={14} aria-hidden />
          <input value={search} placeholder={t("studio.libSearch")} aria-label={t("studio.libSearch")} onChange={(e) => setSearch(e.target.value)} />
        </label>
        <span className="muted small">{t("studio.libHint")}</span>
        <span className="sx-spacer" />
        <button className="sx-btn sx-to-a" disabled={first == null} onClick={() => first != null && onLoad("a", first)}>{t("studio.toA")}</button>
        <button className="sx-btn sx-to-b" disabled={first == null} onClick={() => first != null && onLoad("b", first)}>{t("studio.toB")}</button>
      </div>
      <div className="sx-lib-table">
        <TrackTable
          ids={lib.ids}
          rows={lib.rows}
          staleRows={lib.staleRows}
          rowsVersion={lib.rowsVersion}
          onNeedRows={lib.needRows}
          sort={sort}
          onSortChange={setSort}
          selection={sel}
          onSelectionChange={(s) => setSel(s)}
          onActivate={(id) => onLoad("auto", id)}
          density="compact"
          keyNotation={keyNotation}
          columnsKey="table.columns.studio"
          dragFrom="studio"
        />
      </div>
    </section>
  );
});

/** Studio (lot E) : deux platines, une table de mixage, les étapes d'une transition, et la
 * bibliothèque en bas pour charger les morceaux. */
export function StudioView({ pair, keyNotation, onToast }: { pair: [number, number] | null; selection?: number[]; keyNotation: "camelot" | "musical"; onToast: Toast }) {
  const { t } = useTranslation();
  const sc = useShortcutText();
  const [s, setS] = useState<StudioState | null>(null);
  const [at, setAt] = useState(() => performance.now());
  const [rows, setRows] = useState<Map<number, TrackRow>>(new Map());
  const [peaks, setPeaks] = useState<{ a: number[]; b: number[] }>({ a: [], b: [] });
  const [bars, setBars] = useState(8);
  const [rating, setRating] = useState(0);
  const [comment, setComment] = useState("");
  const [saved, setSaved] = useState<TransitionInfo[]>([]);
  const sRef = useRef<StudioState | null>(null);
  sRef.current = s;
  useEffect(() => {
    let alive = true;
    const tick = () =>
      void studioState()
        .then((x) => {
          if (!alive) return;
          setS(x);
          setAt(performance.now());
        })
        .catch(() => {});
    tick();
    const h = setInterval(tick, 150);
    return () => {
      alive = false;
      clearInterval(h);
    };
  }, []);
  const load = async (d: D | "auto", id: number) => {
    const cur = sRef.current;
    // Double-clic dans la bibliothèque : la platine vide, sinon celle qui ne joue pas.
    const deck: D = d !== "auto" ? d : cur?.a.id == null ? "a" : cur?.b.id == null ? "b" : cur.a.playing ? "b" : "a";
    try {
      await studioLoad(deck, id);
      setPeaks((p) => ({ ...p, [deck]: [] }));
      const w = await studioWaveform(deck);
      setPeaks((p) => ({ ...p, [deck]: w }));
    } catch {
      onToast(t("studio.loadError"), undefined, "error");
    }
  };
  const loadRef = useRef(load);
  loadRef.current = load;
  const [stableLoad] = useState(() => (d: D | "auto", id: number) => void loadRef.current(d, id));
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
    void (async () => {
      const all = [...(ida != null ? await studioTransitions(ida) : []), ...(idb != null ? await studioTransitions(idb) : [])];
      setSaved(all.filter((x, i) => all.findIndex((y) => y.id === x.id) === i));
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ida, idb]);
  const err = (e: unknown) => {
    const d = isCoreError(e) ? e.detail : "";
    onToast(d.includes("continuous_active") ? t("continuous.previewBlocked") : d.includes("two_tracks") ? t("studio.twoTracks") : d.includes("not_prepared") ? t("studio.notPrepared") : t("errors.internal"), undefined, "error");
  };
  const set = (ctl: string, v: number) => void studioSet(ctl, v).catch(err);
  const prepare = () => void studioPrepare(bars).catch(err);
  const replay = (record = false) => void studioReplay(record).catch(err);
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
    const p = await pickSave(t("studio.export"), `${x.aTitle} → ${x.bTitle}.aiff`.replace(/[\\/:*?"<>|]/g, "_"), "aiff", "AIFF");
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
  const both = ida != null && idb != null;
  const vu = (v: number) => (
    <span className="sx-vu" aria-hidden>
      <span style={{ height: `${Math.min(100, v * 100)}%` }} className={v > 0.95 ? "hot" : undefined} />
    </span>
  );
  const strip = (d: D) => {
    const c = s[d].ch;
    return (
      <div className="sx-strip" style={{ ["--deck" as string]: COLOR[d] }}>
        <div className="sx-strip-head">{d.toUpperCase()}</div>
        <div className="sx-strip-body">
        <div className="sx-knobs">
        <MixKnob label={t("studio.gain")} lin={c.gain} min={-12} onChange={(v) => set(`${d}.gain`, v)} />
        <MixKnob label={t("studio.high")} lin={c.high} min={KILL_DB} kill onChange={(v) => set(`${d}.high`, v)} />
        <MixKnob label={t("studio.mid")} lin={c.mid} min={KILL_DB} kill onChange={(v) => set(`${d}.mid`, v)} />
        <MixKnob label={t("studio.low")} lin={c.low} min={KILL_DB} kill onChange={(v) => set(`${d}.low`, v)} />
        <div className="sx-knob">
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
        </div>
        <div className="sx-fader">
          <input className="sx-range vertical" type="range" min={0} max={1} step={0.01} value={c.fader} onChange={(e) => set(`${d}.fader`, Number(e.target.value))} onDoubleClick={() => set(`${d}.fader`, 1)} aria-label={`${t("studio.fader")} ${d.toUpperCase()}`} />
          {vu(s.vu[d === "a" ? 0 : 1])}
        </div>
        </div>
      </div>
    );
  };
  const step = !both ? 0 : !s.prepared ? 1 : s.gestures === 0 && !s.recording ? 2 : 3;
  return (
    <div className="sx">
      <div className="sx-top">
        <Deck which="a" d={s.a} at={at} row={ida != null ? rows.get(ida) : undefined} otherKey={s.b.key} peaks={peaks.a} keyNotation={keyNotation} canCue={s.canCue} onLoad={(id) => void load("a", id)} onToast={onToast} />
        <div className="sx-mixer" aria-label={t("studio.mixer")}>
          <div className="sx-strips">
            {strip("a")}
            {strip("b")}
          </div>
          <div className="sx-master">
            <MixKnob label={t("studio.master")} lin={s.master} min={-24} onChange={(v) => set("master", Math.min(1.5, v))} />
            {vu(s.vu[2])}
          </div>
          <div className="sx-xfader">
            <span className="sx-xa">A</span>
            <input className="sx-range" type="range" min={-1} max={1} step={0.01} value={s.xfader} onChange={(e) => set("xfader", Number(e.target.value))} onDoubleClick={() => set("xfader", 0)} aria-label={t("studio.crossfader")} />
            <span className="sx-xb">B</span>
          </div>
          <label className="sx-curve small">
            <input type="checkbox" checked={s.sharp} onChange={(e) => set("curve", e.target.checked ? 1 : 0)} /> {t("studio.sharp")}
          </label>
        </div>
        <Deck which="b" d={s.b} at={at} row={idb != null ? rows.get(idb) : undefined} otherKey={s.a.key} peaks={peaks.b} keyNotation={keyNotation} canCue={s.canCue} onLoad={(id) => void load("b", id)} onToast={onToast} />
      </div>

      <div className="sx-zooms">
        <Wave peaks={peaks.a} state={{ d: s.a, at }} color={COLOR.a} span={4} onSeek={(x) => void studioDeck("a", "seek", x)} label={t("studio.waveSeek")} />
        <Wave peaks={peaks.b} state={{ d: s.b, at }} color={COLOR.b} span={4} onSeek={(x) => void studioDeck("b", "seek", x)} label={t("studio.waveSeek")} />
      </div>

      <div className="sx-steps" role="group" aria-label={t("studio.steps")}>
        <div className={`sx-step${step === 0 ? " now" : " done"}`}>
          <span className="sx-n">1</span>
          <span>{both ? t("studio.step1Done") : t("studio.step1")}</span>
        </div>
        <div className={`sx-step${step === 1 ? " now" : step > 1 ? " done" : ""}`}>
          <span className="sx-n">2</span>
          <select className="text-input sx-select" value={bars} onChange={(e) => setBars(Number(e.target.value))} aria-label={t("studio.prelisten")}>
            {[4, 8, 16, 32].map((b) => (
              <option key={b} value={b}>{t("studio.bars", { n: b })}</option>
            ))}
          </select>
          <button className="sx-btn primary" disabled={!both} onClick={prepare} title={sc("studio.prepare")}><Wand2 size={14} aria-hidden /> {t("studio.prepare")}</button>
        </div>
        <div className={`sx-step${step === 2 ? " now" : step > 2 ? " done" : ""}`}>
          <span className="sx-n">3</span>
          <button className={`sx-btn${s.recording ? " rec" : ""}`} disabled={!s.prepared} onClick={() => replay(true)} title={sc("studio.record")}><Circle size={14} aria-hidden /> {s.recording ? t("studio.recording") : t("studio.record")}</button>
          <button className="sx-btn" disabled={!s.prepared} onClick={() => replay(false)} title={sc("studio.replay")}><RotateCcw size={14} aria-hidden /> {t("studio.replay")}</button>
          <button className="sx-btn" onClick={() => void studioStop()}><Square size={14} aria-hidden /> {t("studio.stop")}</button>
          <span className="muted small">{t("studio.gestures", { n: s.gestures })}</span>
        </div>
        <div className={`sx-step${step === 3 ? " now" : ""}`}>
          <span className="sx-n">4</span>
          <span className="sx-stars" role="radiogroup" aria-label={t("studio.rating")}>
            {[1, 2, 3, 4, 5].map((n) => (
              <button key={n} className={`sx-star${n <= rating ? " on" : ""}`} onClick={() => setRating(n === rating ? 0 : n)} aria-label={`${n}`}>★</button>
            ))}
          </span>
          <input className="text-input sx-comment" value={comment} placeholder={t("studio.comment")} onChange={(e) => setComment(e.target.value)} aria-label={t("studio.comment")} />
          <button className="sx-btn" disabled={!s.prepared} onClick={() => void save()}><Save size={14} aria-hidden /> {t("studio.saveShort")}</button>
        </div>
      </div>
      {saved.length > 0 && (
        <details className="sx-saved small">
          <summary>{t("studio.savedList")} ({saved.length})</summary>
          {saved.map((x) => (
            <div key={x.id} className="sx-saved-row">
              <span>{x.aTitle} → {x.bTitle}</span>
              <span className="muted">{"★".repeat(x.rating)} {x.comment}</span>
              <button className="sx-btn small" onClick={() => void studioOpen(x.id).then(async () => setPeaks({ a: await studioWaveform("a"), b: await studioWaveform("b") })).catch(err)}>{t("studio.open")}</button>
              <button className="sx-btn small" onClick={() => void exportOne(x)}><Download size={12} aria-hidden /> AIFF</button>
            </div>
          ))}
        </details>
      )}

      <StudioLibrary keyNotation={keyNotation} onLoad={stableLoad} />
    </div>
  );
}
