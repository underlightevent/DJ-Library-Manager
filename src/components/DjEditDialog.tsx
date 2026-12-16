import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent as RPointerEvent, type WheelEvent } from "react";
import { useTranslation } from "react-i18next";
import { ArrowDownToLine, CheckCircle2, ChevronsLeft, Loader2, ChevronsRight, Copy, Hand, Keyboard, Maximize2, Minus, Play, Plus, Redo2, Repeat, RotateCcw, Scissors, SkipBack, Square, Trash2, TriangleAlert, Undo2, Volume2, VolumeX, ZoomIn, ZoomOut } from "lucide-react";
import { bpmFromTaps } from "./BpmTapDialog";
import { Modal } from "./Modal";
import { useAction } from "../core/keys";
import { useShortcutText } from "./Shortcuts";
import { NumInput } from "./RemasterView";
import { onEvent, type TrackRow } from "../core/library";
import { playerCommand, waveform, type PlayerState } from "../core/player";
import {
  djeditClipLoop,
  djeditExport,
  djeditPlay,
  djeditStemsPrepare,
  djeditStemsRelease,
  djeditWaveform,
  stemsStatus,
  structureGet,
  structureSave,
  structureRun,
  type Clip,
  type ClipSource,
  type StemsProgress,
  type Structure,
} from "../core/prep";
import { prepError } from "./PrepDialogs";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
/** Extrait de l'arrangeur, avec un identifiant pour l'écran. */
type UClip = Clip & { uid: number };
/** État de l'arrangement gardé pour annuler / rétablir. */
type Snap = { clips: UClip[]; lanes: number };
type ClipDragKind = "move" | "reps" | "trimL" | "trimR" | "fadeIn" | "fadeOut";
type Gesture = { kind: "new"; anchor: number; x0: number } | { kind: "start" | "end" } | { kind: "move"; offset: number; len: number };

const W = 1000;
const H = 120;
const TOP = 14;
const BOTTOM = H - 8;
const SOURCES: ClipSource[] = ["full", "drums", "instruments", "instrumental", "vocals"];
const SRC_COLOR: Record<ClipSource, string> = { full: "--color-accent", drums: "--section-build", instruments: "--src-instruments", instrumental: "--section-break", vocals: "--zone-pink" };
const LANE_H = 64;
/** Colonnes de la forme d'onde en 3 bandes : une toutes les 10 ms. */
const BAND_MS = 10;
const BAND_COLORS = ["--wave-low", "--wave-mid", "--wave-high"] as const;
let uidSeq = 1;

/** Arrangement gardé tout seul pour chaque morceau, jusqu'à son export (0.9.46). */
interface Draft {
  clips: Clip[];
  lanes: number;
  bpm: number | null;
  at: number;
}
const DRAFTS = "djedit.drafts";
const MAX_DRAFTS = 30;

function readDrafts(): Record<string, Draft> {
  try {
    return JSON.parse(localStorage.getItem(DRAFTS) ?? "{}") as Record<string, Draft>;
  } catch {
    return {};
  }
}

function saveDraft(id: number, d: Draft | null) {
  const all = readDrafts();
  if (d) all[id] = d;
  else delete all[id];
  const kept = Object.entries(all).sort((a, b) => b[1].at - a[1].at).slice(0, MAX_DRAFTS);
  try {
    localStorage.setItem(DRAFTS, JSON.stringify(Object.fromEntries(kept)));
  } catch {
    /* mémoire pleine : le brouillon précédent reste */
  }
}

const label = (r: TrackRow) => `${r.mainArtist ? `${r.mainArtist} – ` : ""}${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}`;

/** DJ edit en arrangeur : on choisit un extrait sur la forme d'onde du morceau (son complet ou
 * piste séparée), on le pose sur une piste, on le déplace, on le répète ; tout est mixé. */
export function DjEditDialog({ row, onClose, onToast, onCreated }: { row: TrackRow; onClose: () => void; onToast: Toast; onCreated: (id: number) => void }) {
  const { t, i18n } = useTranslation();
  const [st, setSt] = useState<Structure | null | undefined>(undefined);
  const [peaks, setPeaks] = useState<number[] | null>(null);
  const [bands, setBands] = useState<number[] | null>(null);
  // BPM propre à l'edit (grille de la fenêtre) ; null : celui de l'analyse.
  const [bpmEdit, setBpmEdit] = useState<number | null>(null);
  const taps = useRef<number[]>([]);
  const [tapN, setTapN] = useState(0);
  const [modelReady, setModelReady] = useState(false);
  // Séparation des passages en cours (fenêtres faites / à faire), puis message de fin bien visible.
  const [stemJob, setStemJob] = useState<{ done: number; total: number; t0: number } | null>(null);
  const [stemMsg, setStemMsg] = useState<"ready" | "failed" | null>(null);
  const stemWaiters = useRef<((ok: boolean) => void)[]>([]);
  const jobActive = useRef(false);
  const lastRanges = useRef<[number, number][]>([]);
  const [tick, setTick] = useState(0);
  const [busy, setBusy] = useState<string | null>(null);
  // Haut : sélection d'un extrait du morceau.
  const [snap, setSnap] = useState<"bar" | "free">("bar");
  const [zoom, setZoom] = useState(1);
  const [viewStart, setViewStart] = useState(0);
  const [sel, setSel] = useState<{ startMs: number; endMs: number } | null>(null);
  const [source, setSource] = useState<ClipSource>("full");
  const [hoverCursor, setHoverCursor] = useState("crosshair");
  const canvas = useRef<HTMLCanvasElement>(null);
  const gesture = useRef<Gesture | null>(null);
  // Bas : l'arrangement.
  const [clips, setClips] = useState<UClip[] | null>(null);
  const [lanes, setLanes] = useState(3);
  const [restored, setRestored] = useState(false);
  const exported = useRef(false);
  // Aimantation des déplacements dans l'arrangeur (indépendante de la sélection en haut).
  const [arrSnap, setArrSnap] = useState<"bar" | "beat" | "free">("bar");
  // Annuler / rétablir (état de l'arrangement avant chaque changement).
  const [past, setPast] = useState<Snap[]>([]);
  const [future, setFuture] = useState<Snap[]>([]);
  const dragSnap = useRef<Snap | null>(null);
  const hscroll = useRef<HTMLDivElement>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const [pxPerBar, setPxPerBar] = useState(18);
  const [playhead, setPlayhead] = useState(0);
  const [playing, setPlaying] = useState<{ kind: "arr" | "loop"; from: number; len: number; t0: number } | null>(null);
  const [now, setNow] = useState(0);
  const tl = useRef<HTMLDivElement>(null);
  const clipDrag = useRef<{ uid: number; kind: ClipDragKind; x0: number; y0: number; at0: number; lane0: number; reps0: number; start0: number; end0: number; fi0: number; fo0: number } | null>(null);
  const zoomAnchor = useRef<number | null>(null);

  useEffect(() => {
    void waveform(row.id).then(setPeaks).catch(() => setPeaks(null));
    void djeditWaveform(row.id).then(setBands).catch(() => setBands(null));
    void stemsStatus().then((s) => setModelReady(s.installed)).catch(() => {});
  }, [row.id]);
  useEffect(() => onEvent("library:changed", () => setTick((n) => n + 1)), []);
  useEffect(() => {
    void structureGet(row.id).then(setSt).catch(() => setSt(null));
  }, [row.id, tick]);
  // Pistes séparées : prévenu par le cœur ; effacées à la fermeture de la fenêtre.
  useEffect(() => {
    const settle = (ok: boolean) => {
      const w = stemWaiters.current;
      stemWaiters.current = [];
      w.forEach((f) => f(ok));
      if (jobActive.current) setStemMsg(ok ? "ready" : "failed");
      jobActive.current = false;
      setStemJob(null);
    };
    const a = onEvent<number>("stems:ready", (id) => id === row.id && settle(true));
    const b = onEvent<number>("stems:failed", (id) => id === row.id && settle(false));
    const c = onEvent<StemsProgress>("stems:progress", (p) => p.id === row.id && setStemJob((j) => ({ done: p.done, total: p.total, t0: j?.t0 ?? performance.now() })));
    return () => {
      a();
      b();
      c();
      void djeditStemsRelease(row.id).catch(() => {});
    };
  }, [row.id]);
  useEffect(
    () =>
      onEvent<PlayerState>("player:state", (s) => {
        if (!s.playing || (s.external?.service !== "djeditLoop" && s.external?.service !== "djeditPreview")) setPlaying(null);
      }),
    [],
  );
  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    const step = () => {
      setNow(performance.now());
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [playing]);

  const bpm = bpmEdit ?? st?.bpm ?? 120;
  const grid = useMemo(() => {
    if (!st) return null;
    const bar = 240_000 / (bpmEdit ?? st.bpm);
    const musicEnd = st.durationMs - st.tailSilenceMs;
    const bars = Math.max(1, Math.floor((musicEnd - st.firstBeatMs) / bar));
    return { bar, bars, first: st.firstBeatMs, total: st.durationMs };
  }, [st, bpmEdit]);
  const setBpm = (v: number) => {
    const b = Math.round(Math.max(40, Math.min(250, v)) * 100) / 100;
    setBpmEdit(st && Math.abs(b - st.bpm) < 0.005 ? null : b);
  };
  /** Taper en rythme : le BPM suit à chaque clic (pause de plus de 2 s : on recommence). */
  const tap = () => {
    const t0 = performance.now();
    const prev = taps.current;
    taps.current = prev.length && t0 - prev[prev.length - 1] > 2000 ? [t0] : [...prev, t0];
    setTapN(taps.current.length);
    const b = bpmFromTaps(taps.current);
    if (b && taps.current.length >= 4) setBpm(b);
  };
  const barMs = useCallback((b: number) => (grid ? grid.first + b * grid.bar : 0), [grid]);

  // Arrangement vide au départ (modèles rapides proposés) ; sélection sur les 8 premières mesures.
  useEffect(() => {
    if (!grid || clips) return;
    const d = readDrafts()[row.id];
    setClips(d ? d.clips.map((c) => ({ ...c, uid: uidSeq++ })) : []);
    if (d) {
      setLanes(d.lanes);
      setBpmEdit(d.bpm);
      setRestored(true);
    }
    setSel({ startMs: barMs(0), endMs: barMs(Math.min(8, grid.bars)) });
  }, [grid, clips, barMs, row.id]);
  // Brouillon : chaque changement est gardé, fermer la fenêtre (ou Échap) ne perd plus rien.
  useEffect(() => {
    if (!clips || exported.current) return;
    const id = window.setTimeout(() => saveDraft(row.id, clips.length ? { clips: clips.map(({ uid: _, ...c }) => c), lanes, bpm: bpmEdit, at: Date.now() } : null), 250);
    return () => window.clearTimeout(id);
  }, [clips, lanes, bpmEdit, row.id]);
  const latest = useRef({ clips, lanes, bpmEdit });
  latest.current = { clips, lanes, bpmEdit };
  /** Fermeture sans exporter : l'arrangement est gardé, et on le dit. */
  const leave = () => {
    const { clips: cs, lanes: l, bpmEdit: b } = latest.current;
    if (cs?.length) {
      saveDraft(row.id, { clips: cs.map(({ uid: _, ...c }) => c), lanes: l, bpm: b, at: Date.now() });
      onToast(t("prep.arr.draftKept"));
    }
    onClose();
  };

  // Message « prêt » : visible quelques secondes.
  useEffect(() => {
    if (stemMsg !== "ready") return;
    const id = window.setTimeout(() => setStemMsg(null), 6000);
    return () => window.clearTimeout(id);
  }, [stemMsg]);
  /** Sépare (si besoin) les passages `ranges` ; vrai quand les pistes sont prêtes. */
  const ensureStems = async (ranges: [number, number][]): Promise<boolean> => {
    if (!ranges.length) return true;
    if (!modelReady) {
      onToast(t("prep.djedit.drumsNeedModel"));
      return false;
    }
    lastRanges.current = ranges;
    try {
      const n = await djeditStemsPrepare(row.id, ranges);
      if (n === 0) return true;
      jobActive.current = true;
      setStemMsg(null);
      setStemJob((j) => j ?? { done: 0, total: n, t0: performance.now() });
      return await new Promise<boolean>((res) => stemWaiters.current.push(res));
    } catch (e) {
      onToast(prepError(t, e), undefined, "error");
      return false;
    }
  };
  const stemRanges = (cs: Clip[]): [number, number][] => cs.filter((c) => c.source !== "full" && !c.muted).map((c) => [c.startMs, c.endMs]);
  const chooseSource = (s: ClipSource) => {
    setSource(s);
    if (s !== "full" && sel) void ensureStems([[sel.startMs, sel.endMs]]);
  };

  // ---------- Forme d'onde du morceau (sélection) ----------
  const span = grid ? grid.total / zoom : 1;
  const vStart = grid ? Math.max(0, Math.min(viewStart, grid.total - span)) : 0;
  const xOf = (ms: number) => ((ms - vStart) / span) * W;
  const msAt = (clientX: number, rect: DOMRect) => vStart + ((clientX - rect.left) / rect.width) * span;
  const snapMs = (ms: number, mode: "floor" | "ceil" | "round" = "round") => {
    if (!grid) return ms;
    if (snap === "free") return Math.max(0, Math.min(grid.total, ms));
    const k = (ms - grid.first) / grid.bar;
    const b = Math.max(0, Math.min(grid.bars, mode === "floor" ? Math.floor(k) : mode === "ceil" ? Math.ceil(k) : Math.round(k)));
    return barMs(b);
  };
  const minLen = grid ? (snap === "bar" ? grid.bar : 250) : 250;

  useEffect(() => {
    const c = canvas.current;
    if (!c || !grid) return;
    const dpr = window.devicePixelRatio || 1;
    c.width = Math.round(W * dpr);
    c.height = Math.round(H * dpr);
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, W, H);
    const css = getComputedStyle(c);
    const col = (v: string, d: string) => css.getPropertyValue(v).trim() || d;
    if (sel) {
      const color = col(SRC_COLOR[source], "#4f46e5");
      const a = xOf(sel.startMs);
      const b = xOf(sel.endMs);
      ctx.globalAlpha = 0.28;
      ctx.fillStyle = color;
      ctx.fillRect(a, TOP, b - a, BOTTOM - TOP);
      ctx.globalAlpha = 1;
      ctx.fillRect(a - 1, TOP, 2, BOTTOM - TOP);
      ctx.fillRect(b - 1, TOP, 2, BOTTOM - TOP);
      for (const x of [a, b]) ctx.fillRect(x - 5, TOP + (BOTTOM - TOP) / 2 - 12, 10, 24);
    }
    const ppb = (grid.bar / span) * W;
    // Fond : une phrase (4 mesures) sur deux légèrement teintée.
    const b0 = Math.max(0, Math.floor((vStart - grid.first) / grid.bar) - 1);
    const b1 = Math.min(grid.bars + 4, Math.ceil((vStart + span - grid.first) / grid.bar) + 1);
    ctx.fillStyle = col("--color-text", "#000");
    ctx.globalAlpha = 0.045;
    for (let bb = b0 - (b0 % 8); bb <= b1; bb += 8) {
      const x0 = xOf(barMs(bb + 4));
      const x1 = xOf(barMs(bb + 8));
      ctx.fillRect(x0, TOP, x1 - x0, BOTTOM - TOP);
    }
    ctx.globalAlpha = 1;
    // Forme d'onde : graves, médiums et aigus en couleurs (sinon, onde simple).
    const mid = (TOP + BOTTOM) / 2;
    const half = (BOTTOM - TOP - 4) / 2;
    if (bands && bands.length >= 3) {
      const n = bands.length / 3;
      const colors = BAND_COLORS.map((v, k) => col(v, ["#2563eb", "#f59e0b", "#e5e7eb"][k]));
      for (let px = 0; px < W; px++) {
        const i0 = Math.max(0, Math.floor((vStart + (px / W) * span) / BAND_MS));
        const i1 = Math.min(n, Math.max(i0 + 1, Math.floor((vStart + ((px + 1) / W) * span) / BAND_MS)));
        if (i0 >= n) break;
        for (let k = 0; k < 3; k++) {
          let v = 0;
          for (let i = i0; i < i1; i++) v = Math.max(v, bands[i * 3 + k]);
          const h = Math.max(0.5, (v / 255) * half * (k === 0 ? 1 : k === 1 ? 0.78 : 0.55));
          ctx.fillStyle = colors[k];
          ctx.fillRect(px, mid - h, 1, 2 * h);
        }
      }
    } else if (peaks) {
      ctx.fillStyle = col("--color-text-secondary", "#888");
      for (let px = 0; px < W; px += 2) {
        const ms = vStart + (px / W) * span;
        const i = Math.floor((ms / grid.total) * peaks.length);
        const v = (peaks[Math.max(0, Math.min(peaks.length - 1, i))] ?? 0) / 255;
        const bh = Math.max(1, v * (BOTTOM - TOP - 4));
        ctx.fillRect(px, TOP + (BOTTOM - TOP - bh) / 2, 1.4, bh);
      }
    }
    // Grille par-dessus : temps (si assez de place), mesures, phrases de 4 mesures (plus marquées).
    const step = [1, 2, 4, 8, 16, 32].find((k) => k * ppb >= 28) ?? 64;
    const ink = col("--color-text", "#111");
    ctx.font = "600 10px system-ui, sans-serif";
    if (ppb / 4 >= 7) {
      ctx.fillStyle = ink;
      ctx.globalAlpha = 0.3;
      for (let bb = b0; bb <= b1; bb++)
        for (let q = 1; q < 4; q++) {
          const x = xOf(barMs(bb) + (q * grid.bar) / 4);
          if (x >= 0 && x <= W) ctx.fillRect(x, TOP, 0.7, BOTTOM - TOP);
        }
    }
    for (let bb = b0; bb <= Math.min(grid.bars, b1); bb++) {
      const x = xOf(barMs(bb));
      if (x < -2 || x > W + 2) continue;
      const phrase = bb % 4 === 0;
      if (ppb >= 5 || phrase) {
        ctx.fillStyle = ink;
        ctx.globalAlpha = phrase ? 0.75 : ppb >= 14 ? 0.45 : 0.3;
        ctx.fillRect(x - (phrase ? 0.75 : 0.5), TOP, phrase ? 1.5 : 1, BOTTOM - TOP);
      }
      if (bb % step === 0) {
        ctx.globalAlpha = 1;
        ctx.fillStyle = col("--color-text-secondary", "#777");
        ctx.fillText(String(bb + 1), x + 2, 10);
      }
    }
    ctx.globalAlpha = 1;
    for (const s of st?.sections ?? []) {
      ctx.fillStyle = col(`--section-${s.kind === "main" ? "intro" : s.kind}`, "#aaa");
      ctx.fillRect(xOf(s.startMs), H - 6, xOf(s.endMs) - xOf(s.startMs), 5);
    }
    // Repère de lecture de la boucle d'extrait.
    if (playing?.kind === "loop" && sel && playing.len > 0) {
      const x = xOf(sel.startMs + ((now - playing.t0) % playing.len));
      ctx.fillStyle = col("--color-text", "#111");
      ctx.fillRect(x - 1, TOP - 4, 2, BOTTOM - TOP + 4);
    }
  }, [grid, peaks, bands, sel, source, zoom, vStart, span, st, playing, now]); // eslint-disable-line react-hooks/exhaustive-deps

  const hitTest = (clientX: number, rect: DOMRect) => {
    if (!sel) return "outside";
    const px = ((clientX - rect.left) / rect.width) * W;
    const a = xOf(sel.startMs);
    const b = xOf(sel.endMs);
    if (Math.abs(px - a) <= 8) return "start";
    if (Math.abs(px - b) <= 8) return "end";
    return px > a && px < b ? "inside" : "outside";
  };
  const onDown = (e: RPointerEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      /* pointeur simulé */
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const ms = msAt(e.clientX, rect);
    const hit = hitTest(e.clientX, rect);
    if (hit === "start" || hit === "end") gesture.current = { kind: hit };
    else if (hit === "inside" && sel) gesture.current = { kind: "move", offset: ms - sel.startMs, len: sel.endMs - sel.startMs };
    else gesture.current = { kind: "new", anchor: ms, x0: e.clientX };
  };
  const onMove = (e: RPointerEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const g = gesture.current;
    if (!g) {
      const hit = hitTest(e.clientX, rect);
      setHoverCursor(hit === "start" || hit === "end" ? "ew-resize" : hit === "inside" ? "grab" : "crosshair");
      return;
    }
    const ms = msAt(e.clientX, rect);
    if (g.kind === "new") {
      if (Math.abs(e.clientX - g.x0) < 4) return;
      let a = snapMs(Math.min(g.anchor, ms), "floor");
      let b = snapMs(Math.max(g.anchor, ms), "ceil");
      if (b - a < minLen) b = a + minLen;
      a = Math.max(0, a);
      b = Math.min(grid.total, b);
      setSel({ startMs: a, endMs: b });
    } else if (g.kind === "start" && sel) {
      setSel({ startMs: Math.max(0, Math.min(snapMs(ms), sel.endMs - minLen)), endMs: sel.endMs });
    } else if (g.kind === "end" && sel) {
      setSel({ startMs: sel.startMs, endMs: Math.min(grid.total, Math.max(snapMs(ms), sel.startMs + minLen)) });
    } else if (g.kind === "move") {
      const a = Math.max(0, Math.min(grid.total - g.len, snapMs(ms - g.offset)));
      setSel({ startMs: a, endMs: a + g.len });
    }
  };
  const onUp = (e: RPointerEvent<HTMLCanvasElement>) => {
    const g = gesture.current;
    gesture.current = null;
    if (!grid || !g) return;
    if (g.kind === "new" && Math.abs(e.clientX - g.x0) < 4 && sel) {
      const len = sel.endMs - sel.startMs;
      const a = Math.max(0, Math.min(grid.total - len, snapMs(g.anchor, "floor")));
      setSel({ startMs: a, endMs: a + len });
    }
  };
  const onWheel = (e: WheelEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    if (e.ctrlKey || e.metaKey) {
      const at = msAt(e.clientX, e.currentTarget.getBoundingClientRect());
      const z = Math.max(1, Math.min(128, zoom * (e.deltaY < 0 ? 1.4 : 1 / 1.4)));
      setZoom(z);
      setViewStart(at - ((at - vStart) / span) * (grid.total / z));
    } else setViewStart(vStart + (e.deltaY + e.deltaX) * (span / W) * 1.5);
  };
  const fitSel = (z = sel) => {
    if (!z || !grid) return;
    const len = z.endMs - z.startMs;
    const zz = Math.max(1, Math.min(128, grid.total / (len * 1.6)));
    setZoom(zz);
    setViewStart(z.startMs - (grid.total / zz - len) / 2);
  };

  // ---------- Arrangement ----------
  const bar = grid?.bar ?? 2000;
  const pxPerMs = pxPerBar / bar;
  const clipLen = (c: Clip) => (c.endMs - c.startMs) * Math.max(1, c.reps);
  const total = clips ? clips.reduce((m, c) => Math.max(m, c.atMs + clipLen(c)), 0) : 0;
  const tlWidth = Math.max(800, (total + 16 * bar) * pxPerMs);
  const unit = arrSnap === "bar" ? bar : arrSnap === "beat" ? bar / 4 : 0;
  const snapTl = (ms: number) => (unit ? Math.max(0, Math.round(ms / unit) * unit) : Math.max(0, Math.round(ms)));
  const snapshot = (): Snap => ({ clips: clips ?? [], lanes });
  /** À appeler avant chaque changement de l'arrangement (annulable). */
  const record = (snap: Snap = snapshot()) => {
    setPast((p) => [...p.slice(-99), snap]);
    setFuture([]);
  };
  const undo = () => {
    if (!past.length) return;
    setFuture((f) => [snapshot(), ...f]);
    const prev = past[past.length - 1];
    setPast((p) => p.slice(0, -1));
    setClips(prev.clips);
    setLanes(prev.lanes);
    setSelected(null);
  };
  const redo = () => {
    if (!future.length) return;
    setPast((p) => [...p, snapshot()]);
    const next = future[0];
    setFuture((f) => f.slice(1));
    setClips(next.clips);
    setLanes(next.lanes);
    setSelected(null);
  };
  /** Modèles rapides : morceau entier, intro répétée puis morceau, morceau puis outro répétée. */
  const applyTemplate = (kind: "full" | "intro" | "outro") => {
    if (!grid) return;
    const n = Math.min(8, grid.bars);
    const base = { source: "full" as ClipSource, gainDb: 0, fadeInMs: 5, fadeOutMs: 5, muted: false, lane: 0 };
    const whole = { ...base, uid: uidSeq++, startMs: barMs(0), endMs: barMs(grid.bars), reps: 1 };
    record();
    if (kind === "full") setClips([{ ...whole, atMs: 0 }]);
    else if (kind === "intro") setClips([{ ...base, uid: uidSeq++, startMs: barMs(0), endMs: barMs(n), atMs: 0, reps: 2 }, { ...whole, atMs: 2 * n * bar }]);
    else setClips([{ ...whole, atMs: 0 }, { ...base, uid: uidSeq++, startMs: barMs(grid.bars - n), endMs: barMs(grid.bars), atMs: grid.bars * bar, reps: 2 }]);
    setSelected(null);
  };
  const selClip = clips?.find((c) => c.uid === selected) ?? null;
  const updClip = (uid: number, patch: Partial<Clip>) => setClips((cs) => (cs ? cs.map((c) => (c.uid === uid ? { ...c, ...patch } : c)) : cs));
  /** Changement depuis les réglages de l'extrait (annulable). */
  const editClip = (uid: number, patch: Partial<Clip>) => {
    record();
    updClip(uid, patch);
  };
  const plain = (c: UClip): Clip => ({ source: c.source, startMs: c.startMs, endMs: c.endMs, atMs: c.atMs, lane: c.lane, reps: c.reps, gainDb: c.gainDb, fadeInMs: c.fadeInMs, fadeOutMs: c.fadeOutMs, muted: c.muted });
  const arr = () => ({ clips: (clips ?? []).map(plain), bpm: bpmEdit });

  const addClip = () => {
    if (!sel || !clips) return;
    // Piste séparée : le passage se calcule en arrière-plan, l'extrait est posé tout de suite.
    if (source !== "full") void ensureStems([[sel.startMs, sel.endMs]]);
    const lane = selClip ? selClip.lane : 0;
    const c: UClip = { uid: uidSeq++, source, startMs: sel.startMs, endMs: sel.endMs, atMs: snapTl(playhead), lane, reps: 1, gainDb: 0, fadeInMs: 5, fadeOutMs: 5, muted: false };
    record();
    setClips([...clips, c]);
    setSelected(c.uid);
  };

  const onClipDown = (e: RPointerEvent<HTMLElement>, c: UClip, kind: ClipDragKind) => {
    e.stopPropagation();
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      /* pointeur simulé */
    }
    setSelected(c.uid);
    dragSnap.current = snapshot();
    clipDrag.current = { uid: c.uid, kind, x0: e.clientX, y0: e.clientY, at0: c.atMs, lane0: c.lane, reps0: c.reps, start0: c.startMs, end0: c.endMs, fi0: c.fadeInMs, fo0: c.fadeOutMs };
  };
  const onClipMove = (e: RPointerEvent<HTMLElement>) => {
    const d = clipDrag.current;
    if (!d) return;
    const dx = (e.clientX - d.x0) / pxPerMs;
    const c = clips?.find((x) => x.uid === d.uid);
    if (!c) return;
    if (d.kind === "move") {
      const lane = Math.max(0, Math.min(lanes - 1, d.lane0 + Math.round((e.clientY - d.y0) / LANE_H)));
      updClip(d.uid, { atMs: snapTl(d.at0 + dx), lane });
    } else if (d.kind === "reps") {
      const one = c.endMs - c.startMs;
      updClip(d.uid, { reps: Math.max(1, Math.min(64, Math.round((d.reps0 * one + dx) / one))) });
    } else if (d.kind === "fadeIn" || d.kind === "fadeOut") {
      // Fondus : tirés depuis les coins du haut ; au plus la moitié de l'extrait.
      const half = clipLen(c) / 2;
      const u = arrSnap === "free" ? 0 : bar / 4;
      const q = (v: number) => Math.max(0, Math.min(half, u ? Math.round(v / u) * u : Math.round(v)));
      if (d.kind === "fadeIn") updClip(d.uid, { fadeInMs: Math.max(5, q(d.fi0 + dx)) });
      else updClip(d.uid, { fadeOutMs: Math.max(5, q(d.fo0 - dx)) });
    } else if (d.kind === "trimL") {
      // Bord gauche : le début de l'extrait recule ou avance, le son reste à sa place dans le temps.
      const s = Math.max(0, d.at0 > 0 ? d.start0 - d.at0 : d.start0, Math.min(d.end0 - minTrim, snapSrc(d.start0 + dx)));
      updClip(d.uid, { startMs: s, atMs: Math.max(0, d.at0 + (s - d.start0)) });
    } else {
      // Bord droit : la fin de l'extrait (chaque répétition est raccourcie de la même façon).
      const end = Math.min(grid?.total ?? d.end0, Math.max(d.start0 + minTrim, snapSrc(d.end0 + dx)));
      updClip(d.uid, { endMs: end });
    }
  };
  /** Raccourcir : sur les temps de la grille du morceau (mode Par mesure) ou au milliseconde (Libre). */
  const snapSrc = (ms: number) => {
    if (arrSnap === "free" || !grid) return Math.round(ms);
    const u = arrSnap === "bar" ? grid.bar : grid.bar / 4;
    return grid.first + Math.round((ms - grid.first) / u) * u;
  };
  const minTrim = arrSnap === "free" || !grid ? 50 : grid.bar / 4;
  const removeLane = (lane: number) => {
    if (lanes <= 1) return;
    if ((clips ?? []).some((c) => c.lane === lane)) {
      onToast(t("prep.arr.laneNotEmpty", { n: lane + 1 }));
      return;
    }
    record();
    setClips((cs) => (cs ? cs.map((c) => (c.lane > lane ? { ...c, lane: c.lane - 1 } : c)) : cs));
    setLanes((n) => n - 1);
  };
  const onClipUp = () => {
    clipDrag.current = null;
    // Le geste compte pour « Annuler » seulement s'il a changé quelque chose.
    const before = dragSnap.current;
    dragSnap.current = null;
    if (before && JSON.stringify(before.clips) !== JSON.stringify(clips)) record(before);
  };
  const onTimelineClick = (e: RPointerEvent<HTMLDivElement>) => {
    const inner = tl.current?.querySelector(".arr-inner");
    const r = (inner ?? e.currentTarget).getBoundingClientRect();
    setPlayhead(snapTl((e.clientX - r.left) / pxPerMs));
    setSelected(null);
  };

  const run = async (key: string, f: () => Promise<unknown>) => {
    setBusy(key);
    try {
      await f();
    } catch (e) {
      onToast(prepError(t, e), undefined, "error");
    } finally {
      setBusy(null);
    }
  };
  const stop = () => {
    playerCommand("stop");
    setPlaying(null);
  };
  const playArr = (from = playhead) =>
    run("play", async () => {
      if (!clips?.length) return;
      if (!(await ensureStems(stemRanges(clips)))) return;
      const len = await djeditPlay(row.id, arr(), from);
      setPlaying({ kind: "arr", from, len, t0: performance.now() });
    });
  const loopSel = () =>
    run("loop", async () => {
      if (!sel) return;
      if (source !== "full" && !(await ensureStems([[sel.startMs, sel.endMs]]))) return;
      const len = await djeditClipLoop(row.id, { source, startMs: sel.startMs, endMs: sel.endMs, atMs: 0, lane: 0, reps: 1, gainDb: 0, fadeInMs: 0, fadeOutMs: 0, muted: false });
      setPlaying({ kind: "loop", from: sel.startMs, len, t0: performance.now() });
    });

  /** Zoom de l'arrangeur, centré sur le repère d'écoute (il garde sa place à l'écran). */
  const zoomTl = (factor: number) => {
    const el = tl.current;
    if (el) {
      const x = playPos * pxPerMs - el.scrollLeft;
      zoomAnchor.current = x >= 0 && x <= el.clientWidth ? x : el.clientWidth / 2;
    }
    setPxPerBar((p) => Math.max(3, Math.min(200, p * factor)));
  };
  /** Repère rouge : déplacé de `bars` mesures (ou placé en `to`) ; l'écoute en cours suit. */
  const jump = (bars: number, to?: number) => {
    const cur = playing?.kind === "arr" ? playing.from + Math.min(playing.len, performance.now() - playing.t0) : playhead;
    const target = Math.max(0, to ?? Math.round((cur + bars * bar) / bar) * bar);
    setPlayhead(target);
    if (playing?.kind === "arr") void playArr(target);
  };
  const delSelected = () => {
    if (selected == null) return;
    record();
    setClips((cs) => (cs ? cs.filter((c) => c.uid !== selected) : cs));
    setSelected(null);
  };

  // Espace : écouter / arrêter depuis le repère ; L : boucle de la sélection ; T : taper le
  // tempo ; ← → : reculer / avancer d'une mesure (Maj : 4) ; Début / Fin ; Ctrl+Z / Ctrl+Y :
  // annuler / rétablir ; Suppr : retirer l'extrait choisi.
  // Raccourcis du registre d'actions (outil « DJ edit », actifs tant que la fenêtre est ouverte).
  useAction("djedit.play", () => (playing ? stop() : void playArr()));
  useAction("djedit.loop", () => (playing?.kind === "loop" ? stop() : void loopSel()));
  useAction("djedit.tap", tap);
  useAction("djedit.back", () => jump(-1));
  useAction("djedit.fwd", () => jump(1));
  useAction("djedit.back4", () => jump(-4));
  useAction("djedit.fwd4", () => jump(4));
  useAction("djedit.start", () => jump(0, 0));
  useAction("djedit.end", () => jump(0, total));
  useAction("djedit.undo", undo);
  useAction("djedit.redo", redo);
  useAction("djedit.delete", delSelected);
  const sc = useShortcutText();

  // Zoom de l'arrangeur : le repère reste au même endroit à l'écran.
  useLayoutEffect(() => {
    const el = tl.current;
    if (!el || zoomAnchor.current == null) return;
    el.scrollLeft = Math.max(0, playPos * pxPerMs - zoomAnchor.current);
    zoomAnchor.current = null;
  }, [pxPerBar]); // eslint-disable-line react-hooks/exhaustive-deps
  // Molette sur l'arrangeur, comme sur la forme d'onde : Ctrl + molette = zoom (sur le repère),
  // molette seule = défilement horizontal.
  const zoomRef = useRef(zoomTl);
  zoomRef.current = zoomTl;
  useEffect(() => {
    const el = tl.current;
    if (!el) return;
    const onWheel = (e: globalThis.WheelEvent) => {
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        zoomRef.current(e.deltaY < 0 ? 1.25 : 1 / 1.25);
      } else if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
        e.preventDefault();
        el.scrollLeft += e.deltaY;
      }
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [grid]);

  // Barre de défilement de la forme d'onde (comme celle de l'arrangeur).
  useEffect(() => {
    const el = hscroll.current;
    if (!el || !grid) return;
    const want = (vStart / grid.total) * el.scrollWidth;
    if (Math.abs(el.scrollLeft - want) > 1) el.scrollLeft = want;
  }, [vStart, zoom, grid]);

  const playPos = playing?.kind === "arr" ? playing.from + Math.min(playing.len, now - playing.t0) : playhead;
  const fmt = (ms: number) => {
    const s = Math.max(0, ms) / 1000;
    return `${Math.floor(s / 60)}:${(s % 60).toLocaleString(i18n.language, { minimumIntegerDigits: 2, minimumFractionDigits: 1, maximumFractionDigits: 1 })}`;
  };
  const barsOf = (ms: number) => (grid ? ms / grid.bar : 0);
  const nf = (v: number, d = 2) => v.toLocaleString(i18n.language, { maximumFractionDigits: d });
  const rulerStep = [1, 2, 4, 8, 16, 32].find((s) => s * pxPerBar >= 26) ?? 64;
  // Grille de l'arrangeur : phrases (4 mesures) marquées, mesures, et temps quand il y a la place.
  const tlGrid = [
    `repeating-linear-gradient(to right, var(--grid-phrase) 0 1.5px, transparent 1.5px ${4 * pxPerBar}px)`,
    pxPerBar >= 5 ? `repeating-linear-gradient(to right, var(--grid-bar) 0 1px, transparent 1px ${pxPerBar}px)` : "",
    pxPerBar / 4 >= 7 ? `repeating-linear-gradient(to right, var(--grid-beat) 0 1px, transparent 1px ${pxPerBar / 4}px)` : "",
  ]
    .filter(Boolean)
    .join(", ");

  const kbd = (k: string) => <kbd>{k}</kbd>;
  return (
    <Modal
      wide
      title={t("prep.djeditTitle", { name: label(row) })}
      onClose={() => {
        stop();
        leave();
      }}
      footer={
        <>
          <span className="dje-step-chip"><span className="step-num">3</span> {t("prep.arr.guide3")}</span>
          <span className="muted small tabular">{t("prep.arr.total", { time: fmt(total), bars: nf(barsOf(total), 1) })}</span>
          <span className="spacer" />
          <button className="btn" onClick={() => { stop(); leave(); }}>{t("common.close")}</button>
          <button
            className="btn btn-primary"
            disabled={busy != null || !clips?.length}
            title={!clips?.length ? t("prep.arr.emptyHint") : undefined}
            onClick={() =>
              void run("export", async () => {
                stop();
                if (!(await ensureStems(stemRanges(clips ?? [])))) return;
                const r = await djeditExport(row.id, arr());
                exported.current = true;
                saveDraft(row.id, null);
                onToast(t("prep.djeditDone", { name: r.fileName }));
                onCreated(r.trackId);
                onClose();
              })
            }
          >
            <Scissors size={16} aria-hidden /> {busy === "export" ? t("prep.working") : t("prep.djeditRun")}
          </button>
        </>
      }
    >
      {restored && clips && clips.length > 0 && (
        <div className="folder-actions">
          <span className="muted">{t("prep.arr.draftFound")}</span>
          <button className="btn btn-small" onClick={() => { record(); setClips([]); setSelected(null); setRestored(false); }}>{t("prep.arr.draftDrop")}</button>
        </div>
      )}
      {st === null && (
        <div className="folder-actions">
          <span className="muted">{t("prep.notAnalyzed")}</span>
          <button className="btn btn-small" onClick={() => void structureRun([row.id])}>{t("prep.analyze")}</button>
        </div>
      )}
      {st && st.confidence < 0.15 && <p className="text-warning small"><TriangleAlert size={14} aria-hidden /> {t("prep.gridUncertain")}</p>}
      {stemJob && (
        <div className="dje-stems-banner busy" role="status">
          <Loader2 size={18} className="spin" aria-hidden />
          <div>
            <strong>{t("prep.arr.stemsBusy")}</strong>
            <span className="small">
              {t("prep.arr.stemsProgress", { done: stemJob.done, total: stemJob.total })}
              {stemJob.done > 0 && ` · ${t("prep.arr.stemsLeft", { s: Math.max(1, Math.round(((performance.now() - stemJob.t0) / stemJob.done) * (stemJob.total - stemJob.done) / 1000)) })}`}
            </span>
            <progress max={stemJob.total} value={stemJob.done} />
          </div>
        </div>
      )}
      {!stemJob && stemMsg === "ready" && (
        <div className="dje-stems-banner ok" role="status">
          <CheckCircle2 size={18} aria-hidden /> <strong>{t("prep.arr.stemsDone")}</strong>
        </div>
      )}
      {!stemJob && stemMsg === "failed" && (
        <div className="dje-stems-banner err" role="alert">
          <TriangleAlert size={18} aria-hidden /> <strong>{t("prep.arr.stemsFailed")}</strong>
          <button className="btn btn-small" onClick={() => void ensureStems(lastRanges.current)}>{t("prep.djedit.retry")}</button>
        </div>
      )}
      {grid && (
        <>
          {/* Fil conducteur : les trois étapes. */}
          <ol className="dje-guide">
            {[1, 2, 3].map((n) => (
              <li key={n}>
                <span className="step-num">{n}</span>
                <span>
                  <strong>{t(`prep.arr.guide${n}`)}</strong>
                  <span className="muted small">{t(`prep.arr.guide${n}Hint`)}</span>
                </span>
              </li>
            ))}
          </ol>

          {/* ---------- 1. Choisir un extrait ---------- */}
          <section className="dje-card">
            <header className="dje-head">
              <span className="step-num">1</span>
              <h3>{t("prep.arr.step1")}</h3>
              <span className="muted small">{t("prep.arr.step1Hint")}</span>
            </header>
            <div className="dje-toolbar">
              <div className="dje-group">
                <span className="dje-cap">{t("prep.arr.cap.sound")}</span>
                <div className="segmented" role="group" aria-label={t("prep.arr.source")}>
                  {SOURCES.map((x) => (
                    <button key={x} aria-pressed={source === x} onClick={() => chooseSource(x)} title={t(`prep.arr.sourceHint.${x}`)}>
                      <span className="djedit-swatch" style={{ background: `var(${SRC_COLOR[x]})` }} /> {t(`prep.arr.sources.${x}`)}
                    </button>
                  ))}
                </div>
              </div>
              <div className="dje-group">
                <span className="dje-cap">{t("prep.arr.cap.selection")}</span>
                <div className="segmented" role="group" aria-label={t("prep.djedit.snap")}>
                  <button aria-pressed={snap === "bar"} onClick={() => setSnap("bar")} title={t("prep.djedit.snapBarHint")}>{t("prep.djedit.snapBar")}</button>
                  <button aria-pressed={snap === "free"} onClick={() => setSnap("free")} title={t("prep.djedit.snapFreeHint")}>{t("prep.djedit.snapFree")}</button>
                </div>
              </div>
              <div className="dje-group">
                <span className="dje-cap">{t("prep.arr.cap.zoom")}</span>
                <div className="dje-row">
                  <button className="icon-btn" onClick={() => setZoom((z) => Math.max(1, z / 2))} disabled={zoom <= 1} aria-label={t("prep.djedit.zoomOut")} title={t("prep.djedit.zoomOut")}><ZoomOut size={16} aria-hidden /></button>
                  <button className="icon-btn" onClick={() => setZoom((z) => Math.min(128, z * 2))} aria-label={t("prep.djedit.zoomIn")} title={t("prep.djedit.zoomIn")}><ZoomIn size={16} aria-hidden /></button>
                  <button className="btn btn-small" onClick={() => fitSel()} disabled={!sel}><Maximize2 size={14} aria-hidden /> {t("prep.djedit.fitShort")}</button>
                  <button className="btn btn-small" onClick={() => { setZoom(1); setViewStart(0); }} disabled={zoom === 1}>{t("prep.djedit.wholeTrack")}</button>
                </div>
              </div>
            </div>
            <div className="dje-toolbar">
              <div className="dje-group">
                <span className="dje-cap" title={t("prep.arr.bpmHint")}>{t("prep.arr.cap.tempo")}</span>
                <div className="dje-row djedit-bpm">
                  <NumInput label={t("prep.arr.bpm")} value={bpm} min={40} max={250} step={0.01} onChange={setBpm} />
                  <span className="small muted">BPM</span>
                  <button className="btn btn-small" onClick={() => setBpm(bpm - 0.1)} title={t("prep.arr.bpmFine")}>−0,1</button>
                  <button className="btn btn-small" onClick={() => setBpm(bpm + 0.1)} title={t("prep.arr.bpmFine")}>+0,1</button>
                  <button className="btn btn-small" onClick={() => setBpm(bpm / 2)}>÷2</button>
                  <button className="btn btn-small" onClick={() => setBpm(bpm * 2)}>×2</button>
                  <button className="btn btn-small" onClick={tap} title={t("prep.arr.tapHint")}>
                    <Hand size={14} aria-hidden /> {t("prep.arr.tap")} {kbd(sc("djedit.tap"))}
                  </button>
                  {tapN > 0 && tapN < 4 && <span className="small muted">{t("prep.arr.tapMore", { n: 4 - tapN })}</span>}
                  {/* 0.9.40 : caler la grille à la main, le premier temps au début de la sélection. */}
                  <button
                    className="btn btn-small"
                    disabled={!st || !sel || Math.abs((sel?.startMs ?? 0) - (st?.firstBeatMs ?? 0)) < 1}
                    title={t("prep.djedit.firstBeatHint")}
                    onClick={() => {
                      if (!st || !sel) return;
                      const bar = 240_000 / st.bpm;
                      // Le premier temps est ramené dans la première mesure du morceau.
                      const first = ((sel.startMs % bar) + bar) % bar;
                      void structureSave(row.id, { ...st, firstBeatMs: first, edited: true })
                        .then((s) => {
                          setSt(s);
                          onToast(t("prep.djedit.firstBeatDone"));
                        })
                        .catch(() => onToast(t("prep.djedit.firstBeatFailed"), undefined, "error"));
                    }}
                  >
                    {t("prep.djedit.firstBeat")}
                  </button>
                  {bpmEdit != null && st && (
                    <button className="btn btn-small" onClick={() => { setBpmEdit(null); taps.current = []; setTapN(0); }}>
                      <RotateCcw size={14} aria-hidden /> {t("prep.arr.bpmReset", { bpm: nf(st.bpm, 2) })}
                    </button>
                  )}
                </div>
              </div>
              <span className="spacer" />
              <span className="djedit-legend small muted">
                {BAND_COLORS.map((v, k) => (
                  <span key={v}><span className="djedit-swatch" style={{ background: `var(${v})` }} /> {t(`prep.arr.band.${k}`)}</span>
                ))}
              </span>
            </div>
            {bpmEdit != null && <p className="small muted">{t("prep.arr.bpmOnlyEdit")}</p>}
            {source !== "full" && <p className="small muted">{modelReady ? t("prep.arr.stemsHow") : t("prep.djedit.drumsNeedModel")}</p>}
            <canvas
              ref={canvas}
              className="djedit-wave"
              style={{ aspectRatio: `${W} / ${H}`, cursor: hoverCursor }}
              role="application"
              aria-label={t("prep.djedit.waveLabel")}
              onPointerDown={onDown}
              onPointerMove={onMove}
              onPointerUp={onUp}
              onDoubleClick={() => void loopSel()}
              onWheel={onWheel}
            />
            <div
              ref={hscroll}
              className={`dje-hscroll${zoom > 1 ? "" : " idle"}`}
              aria-label={t("prep.djedit.scroll")}
              onScroll={(e) => {
                const el = e.currentTarget;
                setViewStart((el.scrollLeft / Math.max(1, el.scrollWidth)) * grid.total);
              }}
            >
              <div style={{ width: `${zoom * 100}%` }} />
            </div>
            {sel && (
              <div className="dje-selbar">
                <span className="dje-cap">{t("prep.arr.cap.chosen")}</span>
                <label className="chip-select">
                  {t("prep.djedit.start")}
                  <NumInput label={t("prep.djedit.start")} value={sel.startMs / 1000} min={0} max={grid.total / 1000} step={0.001} onChange={(v) => setSel({ startMs: Math.min(v * 1000, sel.endMs - minLen), endMs: sel.endMs })} /> s
                </label>
                <label className="chip-select" title={t("prep.djedit.barsLenHint", { bpm: bpm.toLocaleString(i18n.language, { maximumFractionDigits: 2 }) })}>
                  {t("prep.djedit.barsLen")}
                  <NumInput label={t("prep.djedit.barsLen")} value={(sel.endMs - sel.startMs) / grid.bar} min={snap === "bar" ? 1 : 0.25} max={Math.max(1, (grid.total - sel.startMs) / grid.bar)} step={snap === "bar" ? 1 : 0.25} onChange={(n) => setSel({ startMs: sel.startMs, endMs: Math.min(grid.total, sel.startMs + n * grid.bar) })} />
                </label>
                <label className="chip-select">
                  {t("prep.djedit.end")}
                  <NumInput label={t("prep.djedit.end")} value={sel.endMs / 1000} min={0} max={grid.total / 1000} step={0.001} onChange={(v) => setSel({ startMs: sel.startMs, endMs: Math.max(v * 1000, sel.startMs + minLen) })} /> s
                </label>
                <span className="spacer" />
                <button className="btn btn-small" disabled={busy === "loop"} onClick={() => (playing?.kind === "loop" ? stop() : void loopSel())} title={t("prep.arr.loopHint")}>
                  {playing?.kind === "loop" ? <Square size={14} aria-hidden /> : <Repeat size={14} aria-hidden />} {playing?.kind === "loop" ? t("prep.djedit.stopLoop") : busy === "loop" ? t("prep.working") : t("prep.arr.loopSel")} {kbd(sc("djedit.loop"))}
                </button>
                {selClip && (
                  <button className="btn btn-small" onClick={() => editClip(selClip.uid, { startMs: sel.startMs, endMs: sel.endMs, source })} title={t("prep.arr.replaceHint")}>
                    <ArrowDownToLine size={14} aria-hidden /> {t("prep.arr.replace")}
                  </button>
                )}
                <button className="btn btn-small btn-primary" onClick={addClip} title={t("prep.arr.addHint")}>
                  <Plus size={14} aria-hidden /> {t("prep.arr.add")}
                </button>
              </div>
            )}
          </section>

          {/* ---------- 2. Arranger ---------- */}
          <section className="dje-card">
            <header className="dje-head">
              <span className="step-num">2</span>
              <h3>{t("prep.arr.step2")}</h3>
              <span className="muted small">{t("prep.arr.step2Hint")}</span>
            </header>
            <div className="dje-toolbar">
              <div className="dje-group">
                <span className="dje-cap">{t("prep.arr.cap.play")}</span>
                <div className="dje-row">
                  <button className="icon-btn" onClick={() => jump(0, 0)} title={`${t("prep.arr.toStart")} (${t("prep.arr.keyHome")})`} aria-label={t("prep.arr.toStart")}><SkipBack size={16} aria-hidden /></button>
                  <button className="icon-btn" onClick={() => jump(-1)} title={`${t("prep.arr.back")} (←, Maj+← : 4)`} aria-label={t("prep.arr.back")}><ChevronsLeft size={16} aria-hidden /></button>
                  <button className={`btn btn-small ${playing?.kind === "arr" ? "" : "btn-primary"}`} disabled={busy === "play" || !clips?.length} onClick={() => (playing?.kind === "arr" ? stop() : void playArr())}>
                    {playing?.kind === "arr" ? <Square size={14} aria-hidden /> : <Play size={14} aria-hidden />} {playing?.kind === "arr" ? t("prep.djedit.stop") : busy === "play" ? t("prep.working") : t("prep.arr.play")} {kbd(sc("djedit.play"))}
                  </button>
                  <button className="icon-btn" onClick={() => jump(1)} title={`${t("prep.arr.fwd")} (→, Maj+→ : 4)`} aria-label={t("prep.arr.fwd")}><ChevronsRight size={16} aria-hidden /></button>
                  <span className="small muted tabular dje-pos">{t("prep.arr.at", { time: fmt(playPos), bar: nf(barsOf(playPos) + 1, 2) })}</span>
                </div>
              </div>
              <div className="dje-group">
                <span className="dje-cap">{t("prep.arr.cap.snap")}</span>
                <div className="segmented" role="group" aria-label={t("prep.arr.cap.snap")}>
                  {(["bar", "beat", "free"] as const).map((m) => (
                    <button key={m} aria-pressed={arrSnap === m} onClick={() => setArrSnap(m)} title={t(`prep.arr.snapHint.${m}`)}>{t(`prep.arr.snapMode.${m}`)}</button>
                  ))}
                </div>
              </div>
              <div className="dje-group">
                <span className="dje-cap">{t("prep.arr.cap.edit")}</span>
                <div className="dje-row">
                  <button className="icon-btn" onClick={undo} disabled={!past.length} title={`${t("prep.arr.undo")} (Ctrl+Z)`} aria-label={t("prep.arr.undo")}><Undo2 size={16} aria-hidden /></button>
                  <button className="icon-btn" onClick={redo} disabled={!future.length} title={`${t("prep.arr.redo")} (Ctrl+Y)`} aria-label={t("prep.arr.redo")}><Redo2 size={16} aria-hidden /></button>
                </div>
              </div>
              <div className="dje-group">
                <span className="dje-cap">{t("prep.arr.cap.templates")}</span>
                <div className="dje-row">
                  {(["full", "intro", "outro"] as const).map((k) => (
                    <button key={k} className="btn btn-small" onClick={() => applyTemplate(k)} title={t(`prep.arr.templateHint.${k}`)}>{t(`prep.arr.template.${k}`)}</button>
                  ))}
                </div>
              </div>
              <span className="spacer" />
              <div className="dje-group">
                <span className="dje-cap">{t("prep.arr.cap.view")}</span>
                <div className="dje-row">
                  <button className="btn btn-small" onClick={() => { record(); setLanes((n) => Math.min(8, n + 1)); }}><Plus size={14} aria-hidden /> {t("prep.arr.lane")}</button>
                  <button className="icon-btn" onClick={() => zoomTl(1 / 1.5)} aria-label={t("prep.djedit.zoomOut")} title={`${t("prep.djedit.zoomOut")} (Ctrl + molette)`}><ZoomOut size={16} aria-hidden /></button>
                  <button className="icon-btn" onClick={() => zoomTl(1.5)} aria-label={t("prep.djedit.zoomIn")} title={`${t("prep.djedit.zoomIn")} (Ctrl + molette)`}><ZoomIn size={16} aria-hidden /></button>
                </div>
              </div>
            </div>
            <div className="arr" ref={tl}>
              <div className="arr-inner" style={{ width: tlWidth, height: 22 + lanes * LANE_H, backgroundImage: tlGrid }}>
                <div className="arr-ruler" onPointerDown={onTimelineClick}>
                  {Array.from({ length: Math.ceil(tlWidth / pxPerMs / bar) + 1 }, (_, b) => b)
                    .filter((b) => b % rulerStep === 0)
                    .map((b) => (
                      <span key={b} className="arr-tick" style={{ left: b * bar * pxPerMs }}>{b + 1}</span>
                    ))}
                </div>
                {Array.from({ length: lanes }, (_, lane) => (
                  <div key={lane} className="arr-lane" style={{ top: 22 + lane * LANE_H, height: LANE_H }} onPointerDown={onTimelineClick}>
                    <span className="arr-lane-name">
                      {t("prep.arr.laneName", { n: lane + 1 })}
                      {lanes > 1 && !(clips ?? []).some((c) => c.lane === lane) && (
                        <button className="arr-lane-del" onPointerDown={(e) => e.stopPropagation()} onClick={() => removeLane(lane)} title={t("prep.arr.laneRemove")} aria-label={t("prep.arr.laneRemove")}>
                          <Minus size={11} aria-hidden />
                        </button>
                      )}
                    </span>
                  </div>
                ))}
                {(clips ?? []).map((c) => {
                  const one = c.endMs - c.startMs;
                  return (
                    <div
                      key={c.uid}
                      className={`arr-clip${selected === c.uid ? " selected" : ""}${c.muted ? " muted" : ""}`}
                      style={{ left: c.atMs * pxPerMs, width: Math.max(6, clipLen(c) * pxPerMs), top: 22 + c.lane * LANE_H + 3, height: LANE_H - 6, ["--src" as string]: `var(${SRC_COLOR[c.source]})` }}
                      onPointerDown={(e) => onClipDown(e, c, "move")}
                      onPointerMove={onClipMove}
                      onPointerUp={onClipUp}
                      onDoubleClick={() => {
                        setSel({ startMs: c.startMs, endMs: c.endMs });
                        setSource(c.source);
                      }}
                      title={t("prep.arr.clipHint")}
                    >
                      <ClipWave bands={bands} startMs={c.startMs} endMs={c.endMs} reps={c.reps} width={Math.max(6, clipLen(c) * pxPerMs)} height={LANE_H - 6} />
                      {Array.from({ length: c.reps - 1 }, (_, k) => (
                        <span key={k} className="arr-rep" style={{ left: (k + 1) * one * pxPerMs }} />
                      ))}
                      <FadeShape width={Math.max(6, clipLen(c) * pxPerMs)} fi={Math.min(clipLen(c) / 2, c.fadeInMs) * pxPerMs} fo={Math.min(clipLen(c) / 2, c.fadeOutMs) * pxPerMs} />
                      <span className="arr-fade-h in" style={{ left: Math.min(clipLen(c) / 2, c.fadeInMs) * pxPerMs }} onPointerDown={(e) => onClipDown(e, c, "fadeIn")} onPointerMove={onClipMove} onPointerUp={onClipUp} title={t("prep.arr.fadeInHandle")} />
                      <span className="arr-fade-h out" style={{ right: Math.min(clipLen(c) / 2, c.fadeOutMs) * pxPerMs }} onPointerDown={(e) => onClipDown(e, c, "fadeOut")} onPointerMove={onClipMove} onPointerUp={onClipUp} title={t("prep.arr.fadeOutHandle")} />
                      <span className="arr-clip-label">
                        {t(`prep.arr.sources.${c.source}`)} · {nf(barsOf(one), 2)} {t("prep.arr.barsShort")}
                        {c.reps > 1 ? ` × ${c.reps}` : ""}
                      </span>
                      <span className="arr-clip-trim left" onPointerDown={(e) => onClipDown(e, c, "trimL")} onPointerMove={onClipMove} onPointerUp={onClipUp} title={t("prep.arr.trimL")} />
                      <span className="arr-clip-trim right" style={{ left: Math.max(6, one * pxPerMs) - 7 }} onPointerDown={(e) => onClipDown(e, c, "trimR")} onPointerMove={onClipMove} onPointerUp={onClipUp} title={t("prep.arr.trimR")} />
                      <span className="arr-clip-handle" onPointerDown={(e) => onClipDown(e, c, "reps")} onPointerMove={onClipMove} onPointerUp={onClipUp} title={t("prep.arr.repsHandle")}>
                        <Repeat size={10} aria-hidden />
                      </span>
                    </div>
                  );
                })}
                <div className="arr-playhead" style={{ left: playPos * pxPerMs, height: 22 + lanes * LANE_H }} />
              </div>
              {clips?.length === 0 && (
                <div className="arr-empty">
                  <strong>{t("prep.arr.empty")}</strong>
                  <span className="muted small">{t("prep.arr.emptyHint")}</span>
                  <div className="dje-row">
                    {(["full", "intro", "outro"] as const).map((k) => (
                      <button key={k} className="btn btn-small" onClick={() => applyTemplate(k)} title={t(`prep.arr.templateHint.${k}`)}>{t(`prep.arr.template.${k}`)}</button>
                    ))}
                  </div>
                </div>
              )}
            </div>

            {selClip ? (
              <div className="arr-inspector">
                <strong className="dje-insp-title">
                  <span className="djedit-swatch" style={{ background: `var(${SRC_COLOR[selClip.source]})` }} /> {t("prep.arr.clip")}
                  <span className="muted small tabular">{t("prep.arr.from", { a: fmt(selClip.startMs), b: fmt(selClip.endMs) })}</span>
                </strong>
                <label className="chip-select">
                  {t("prep.arr.source")}
                  <select
                    value={selClip.source}
                    onChange={(e) => {
                      const x = e.target.value as ClipSource;
                      if (x !== "full") void ensureStems([[selClip.startMs, selClip.endMs]]);
                      editClip(selClip.uid, { source: x });
                    }}
                  >
                    {SOURCES.map((x) => <option key={x} value={x}>{t(`prep.arr.sources.${x}`)}</option>)}
                  </select>
                </label>
                <label className="chip-select">
                  {t("prep.arr.position")}
                  <NumInput label={t("prep.arr.position")} value={barsOf(selClip.atMs) + 1} min={1} max={9999} step={arrSnap === "free" ? 0.01 : arrSnap === "beat" ? 0.25 : 1} onChange={(v) => editClip(selClip.uid, { atMs: Math.max(0, (v - 1) * bar) })} />
                </label>
                <label className="chip-select" title={t("prep.arr.lengthHint")}>
                  {t("prep.arr.length")}
                  <NumInput
                    label={t("prep.arr.length")}
                    value={barsOf(selClip.endMs - selClip.startMs)}
                    min={arrSnap === "free" ? 0.01 : 0.25}
                    max={9999}
                    step={arrSnap === "free" ? 0.01 : 0.25}
                    onChange={(n) => editClip(selClip.uid, { endMs: Math.min(grid?.total ?? Infinity, Math.max(selClip.startMs + 50, selClip.startMs + n * bar)) })}
                  />
                </label>
                <label className="chip-select">
                  {t("prep.djedit.reps")}
                  <NumInput label={t("prep.djedit.reps")} value={selClip.reps} min={1} max={64} step={1} onChange={(v) => editClip(selClip.uid, { reps: Math.round(v) })} />
                </label>
                <label className="chip-select">
                  {t("prep.arr.gain")}
                  <NumInput label={t("prep.arr.gain")} value={selClip.gainDb} min={-30} max={12} step={0.5} onChange={(v) => editClip(selClip.uid, { gainDb: v })} /> dB
                </label>
                <label className="chip-select">
                  {t("prep.arr.fadeIn")}
                  <NumInput label={t("prep.arr.fadeIn")} value={selClip.fadeInMs} min={0} max={Math.round(clipLen(selClip) / 2)} step={10} onChange={(v) => editClip(selClip.uid, { fadeInMs: v })} /> ms
                </label>
                <label className="chip-select">
                  {t("prep.arr.fadeOut")}
                  <NumInput label={t("prep.arr.fadeOut")} value={selClip.fadeOutMs} min={0} max={Math.round(clipLen(selClip) / 2)} step={10} onChange={(v) => editClip(selClip.uid, { fadeOutMs: v })} /> ms
                </label>
                <span className="spacer" />
                <button className="icon-btn" onClick={() => editClip(selClip.uid, { muted: !selClip.muted })} title={selClip.muted ? t("prep.arr.unmute") : t("prep.arr.mute")} aria-label={selClip.muted ? t("prep.arr.unmute") : t("prep.arr.mute")}>
                  {selClip.muted ? <VolumeX size={16} aria-hidden /> : <Volume2 size={16} aria-hidden />}
                </button>
                <button
                  className="icon-btn"
                  title={t("prep.arr.loopClip")}
                  aria-label={t("prep.arr.loopClip")}
                  onClick={() =>
                    void run("loopclip", async () => {
                      const len = await djeditClipLoop(row.id, plain(selClip));
                      setSel({ startMs: selClip.startMs, endMs: selClip.endMs });
                      setPlaying({ kind: "loop", from: selClip.startMs, len, t0: performance.now() });
                    })
                  }
                >
                  <Repeat size={16} aria-hidden />
                </button>
                <button
                  className="icon-btn"
                  title={t("prep.arr.duplicate")}
                  aria-label={t("prep.arr.duplicate")}
                  onClick={() => {
                    const c = { ...selClip, uid: uidSeq++, atMs: selClip.atMs + clipLen(selClip) };
                    record();
                    setClips((cs) => (cs ? [...cs, c] : cs));
                    setSelected(c.uid);
                  }}
                >
                  <Copy size={16} aria-hidden />
                </button>
                <button className="icon-btn" title={t("prep.arr.remove")} aria-label={t("prep.arr.remove")} onClick={delSelected}>
                  <Trash2 size={16} aria-hidden />
                </button>
              </div>
            ) : (
              clips?.length ? <p className="muted small">{t("prep.arr.noClip")}</p> : null
            )}
          </section>

          <details className="dje-help">
            <summary><Keyboard size={14} aria-hidden /> {t("prep.arr.helpTitle")}</summary>
            <ul className="small">
              {["space", "loop", "tap", "arrows", "home", "zoom", "undo", "del", "dbl", "edges"].map((k) => (
                <li key={k}>{t(`prep.arr.help.${k}`)}</li>
              ))}
            </ul>
            <p className="hint small">{t("prep.newFileHint")}</p>
          </details>
        </>
      )}
    </Modal>
  );
}

/** Forme d'onde (3 bandes) du passage d'un extrait, répétée, dans son bloc de l'arrangeur. */
function ClipWave({ bands, startMs, endMs, reps, width, height }: { bands: number[] | null; startMs: number; endMs: number; reps: number; width: number; height: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const w = Math.max(1, Math.min(8192, Math.round(width)));
  useEffect(() => {
    const c = ref.current;
    if (!c || !bands || bands.length < 3) return;
    const dpr = window.devicePixelRatio || 1;
    c.width = Math.round(w * Math.min(dpr, 2));
    c.height = Math.round(height * Math.min(dpr, 2));
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(c.width / w, 0, 0, c.height / height, 0, 0);
    ctx.clearRect(0, 0, w, height);
    const css = getComputedStyle(c);
    const colors = ["--wave-low", "--wave-mid", "--wave-high"].map((v, k) => css.getPropertyValue(v).trim() || ["#2563eb", "#f59e0b", "#e5e7eb"][k]);
    const n = bands.length / 3;
    const one = Math.max(1, endMs - startMs);
    const total = one * Math.max(1, reps);
    const mid = height / 2 + 4;
    const half = height / 2 - 6;
    for (let px = 0; px < w; px++) {
      const t0 = (px / w) * total;
      const t1 = ((px + 1) / w) * total;
      const i0 = Math.max(0, Math.floor((startMs + (t0 % one)) / BAND_MS));
      const i1 = Math.min(n, Math.max(i0 + 1, Math.floor((startMs + Math.min(one, (t0 % one) + (t1 - t0))) / BAND_MS)));
      if (i0 >= n) continue;
      for (let k = 0; k < 3; k++) {
        let v = 0;
        for (let i = i0; i < i1; i++) v = Math.max(v, bands[i * 3 + k]);
        const h = Math.max(0.5, (v / 255) * half * (k === 0 ? 1 : k === 1 ? 0.78 : 0.55));
        ctx.fillStyle = colors[k];
        ctx.fillRect(px, mid - h, 1, 2 * h);
      }
    }
  }, [bands, startMs, endMs, reps, w, height]);
  return <canvas ref={ref} className="arr-clip-wave" aria-hidden />;
}

/** Fondus d'un extrait : zones assombries au début et à la fin (pente du volume). */
function FadeShape({ width, fi, fo }: { width: number; fi: number; fo: number }) {
  const w = Math.max(1, width);
  return (
    <svg className="arr-fade-shape" viewBox={`0 0 ${w} 100`} preserveAspectRatio="none" aria-hidden>
      {fi > 1 && <polygon points={`0,0 ${fi},0 0,100`} />}
      {fo > 1 && <polygon points={`${w},0 ${w - fo},0 ${w},100`} />}
      {fi > 1 && <line x1={0} y1={100} x2={fi} y2={0} />}
      {fo > 1 && <line x1={w - fo} y1={0} x2={w} y2={100} />}
    </svg>
  );
}
