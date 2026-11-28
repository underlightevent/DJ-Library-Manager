import { useCallback, useEffect, useMemo, useRef, useState, type PointerEvent, type WheelEvent } from "react";
import { useTranslation } from "react-i18next";
import { ChevronLeft, ChevronRight, Drum, Flag, Maximize2, Minus, Play, Plus, Repeat, RotateCcw, Scissors, Square, Trash2, TriangleAlert, ZoomIn, ZoomOut } from "lucide-react";
import { Modal } from "./Modal";
import { NumInput } from "./RemasterView";
import { onEvent, type TrackRow } from "../core/library";
import { playerCommand, waveform, type PlayerState } from "../core/player";
import { djeditDrumsPrepare, djeditDrumsRelease, djeditExport, djeditPartPreview, djeditPreview, stemsStatus, structureGet, structureRun, type EditPlan, type PartPlan, type Structure, type Zone } from "../core/prep";
import { prepError } from "./PrepDialogs";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
type Part = "intro" | "outro";
type ZoneTarget = "introMain" | "introDrums" | "outroMain" | "outroDrums";
/** Repères : où la musique reprend après l'ajout d'intro, où commence l'ajout d'outro. */
type PointTarget = "resume" | "outroAt";
type Target = ZoneTarget | PointTarget;
/** Geste en cours sur la forme d'onde. */
type Gesture = { kind: "new"; anchor: number; x0: number } | { kind: "start" | "end" | "point" } | { kind: "move"; offset: number; len: number };

const W = 1000;
const H = 170;
const TOP = 16;
const BOTTOM = H - 10;
const TARGETS: ZoneTarget[] = ["introMain", "introDrums", "outroMain", "outroDrums"];
const TAB_ROWS: Target[][] = [
  ["introMain", "introDrums", "resume"],
  ["outroMain", "outroDrums", "outroAt"],
];
const POINT_COLORS: Record<PointTarget, string> = { resume: "--color-success", outroAt: "--color-error" };
const COLORS: Record<ZoneTarget, string> = { introMain: "--color-accent", introDrums: "--section-build", outroMain: "--section-break", outroDrums: "--zone-pink" };
const REPS = [0, 1, 2, 3, 4, 6, 8, 12, 16];
const MIN_FREE = 250;

const label = (r: TrackRow) => `${r.mainArtist ? `${r.mainArtist} – ` : ""}${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}`;
const partOf = (tg: Target): Part => (tg.startsWith("intro") || tg === "resume" ? "intro" : "outro");
const isDrums = (tg: Target) => tg.endsWith("Drums");
const isPoint = (tg: Target): tg is PointTarget => tg === "resume" || tg === "outroAt";

/** DJ edit, en trois étapes : 1. choisir les passages (forme d'onde, zoom, poignées, écoute en
 * boucle avec Espace) ; 2. régler les ajouts (répétitions, batterie) ; 3. vérifier et créer. */
export function DjEditDialog({ row, onClose, onToast, onCreated }: { row: TrackRow; onClose: () => void; onToast: Toast; onCreated: (id: number) => void }) {
  const { t, i18n } = useTranslation();
  const [st, setSt] = useState<Structure | null | undefined>(undefined);
  const [peaks, setPeaks] = useState<number[] | null>(null);
  const [stemsReady, setStemsReady] = useState(false);
  const [snap, setSnap] = useState<"bar" | "free">("bar");
  const [zoom, setZoom] = useState(1);
  const [viewStart, setViewStart] = useState(0);
  const [target, setTarget] = useState<Target>("introMain");
  const [zones, setZones] = useState<Record<ZoneTarget, Zone | null> | null>(null);
  /** Repères choisis (ms) ; null = valeur par défaut (premier temps, fin de la dernière mesure). */
  const [points, setPoints] = useState<Record<PointTarget, number | null>>({ resume: null, outroAt: null });
  /** Batterie de tout le morceau, préparée en cache pour des écoutes instantanées. */
  const [drumsCache, setDrumsCache] = useState<"idle" | "preparing" | "ready" | "failed">("idle");
  const [parts, setParts] = useState({ intro: { reps: 2, gain: 0 }, outro: { reps: 0, gain: 0 } });
  const [busy, setBusy] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  /** Boucle en écoute : quoi, début et longueur (ms), heure du départ. */
  const [loop, setLoop] = useState<{ what: string; start: number; len: number; t0: number } | null>(null);
  const [now, setNow] = useState(0);
  const [hoverCursor, setHoverCursor] = useState("crosshair");
  const canvas = useRef<HTMLCanvasElement>(null);
  const gesture = useRef<Gesture | null>(null);

  useEffect(() => {
    void waveform(row.id).then(setPeaks).catch(() => setPeaks(null));
    void stemsStatus().then((s) => setStemsReady(s.installed)).catch(() => {});
  }, [row.id]);
  useEffect(() => onEvent("library:changed", () => setTick((n) => n + 1)), []);
  // Batterie préparée : prévenu par le cœur ; effacée quand la fenêtre se ferme.
  useEffect(() => {
    const a = onEvent<number>("drums:ready", (id) => id === row.id && setDrumsCache("ready"));
    const b = onEvent<number>("drums:failed", (id) => id === row.id && setDrumsCache("failed"));
    return () => {
      a();
      b();
      void djeditDrumsRelease(row.id).catch(() => {});
    };
  }, [row.id]);
  const prepareDrums = () => {
    if (drumsCache !== "idle" && drumsCache !== "failed") return;
    setDrumsCache("preparing");
    void djeditDrumsPrepare(row.id)
      .then((ok) => !ok && setDrumsCache("idle"))
      .catch((e) => {
        setDrumsCache("failed");
        onToast(prepError(t, e), undefined, "error");
      });
  };
  useEffect(() => {
    void structureGet(row.id).then(setSt).catch(() => setSt(null));
  }, [row.id, tick]);
  // La boucle s'arrête si le lecteur passe à autre chose.
  useEffect(
    () =>
      onEvent<PlayerState>("player:state", (s) => {
        if (!s.playing || s.external?.service !== "djeditLoop") setLoop(null);
      }),
    [],
  );
  // Repère de lecture animé pendant l'écoute.
  useEffect(() => {
    if (!loop) return;
    let raf = 0;
    const step = () => {
      setNow(performance.now());
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [loop]);

  const grid = useMemo(() => {
    if (!st) return null;
    const bar = 240_000 / st.bpm;
    const musicEnd = st.durationMs - st.tailSilenceMs;
    const bars = Math.max(1, Math.floor((musicEnd - st.firstBeatMs) / bar));
    return { bar, bars, first: st.firstBeatMs, total: st.durationMs };
  }, [st]);
  const barMs = useCallback((b: number) => (grid ? grid.first + b * grid.bar : 0), [grid]);

  // Passages par défaut : 8 mesures au début et à la fin ; la batterie se choisit ensuite.
  useEffect(() => {
    if (!grid || zones) return;
    const n = Math.min(8, grid.bars);
    setZones({ introMain: { startMs: barMs(0), endMs: barMs(n) }, introDrums: null, outroMain: { startMs: barMs(grid.bars - n), endMs: barMs(grid.bars) }, outroDrums: null });
  }, [grid, zones, barMs]);

  // Fenêtre affichée.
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
  const minLen = grid ? (snap === "bar" ? grid.bar : MIN_FREE) : MIN_FREE;
  const setZone = (tg: ZoneTarget, z: Zone | null) => setZones((zs) => (zs ? { ...zs, [tg]: z } : zs));
  const az = isPoint(target) ? null : zones?.[target] ?? null;
  const zt = target as ZoneTarget;
  /** Valeur effective d'un repère (choisie, ou par défaut). */
  const pointValue = (p: PointTarget) => {
    if (!grid) return 0;
    return points[p] ?? (p === "resume" ? grid.first : barMs(grid.bars));
  };
  const setPoint = (p: PointTarget, ms: number | null) => setPoints((ps) => ({ ...ps, [p]: ms }));

  /** Plan d'export / d'écoute. `only` : un seul passage (écoute du passage choisi). */
  const partPlan = (p: Part, only?: ZoneTarget): PartPlan => {
    const main = zones?.[`${p}Main`] ?? null;
    const drums = zones?.[`${p}Drums`] ?? null;
    return {
      reps: parts[p].reps,
      main: only ? (isDrums(only) ? null : zones?.[only] ?? null) : main,
      drums: only ? (isDrums(only) ? zones?.[only] ?? null : null) : drums,
      drumsGainDb: parts[p].gain,
    };
  };
  const plan = (): EditPlan => ({ intro: partPlan("intro"), outro: partPlan("outro"), resumeMs: points.resume, outroAtMs: points.outroAt });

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

  const stopLoop = () => {
    playerCommand("stop");
    setLoop(null);
  };
  /** Écoute en boucle : le passage choisi seul, ou l'ajout complet d'une partie. */
  const playLoop = (what: "zone" | Part) =>
    run(`loop-${what}`, async () => {
      if (!zones) return;
      if (what === "zone" && isPoint(target)) return;
      const p = what === "zone" ? partOf(target) : what;
      const pl: EditPlan = { intro: partPlan("intro"), outro: partPlan("outro") };
      pl[p] = what === "zone" ? partPlan(p, zt) : partPlan(p);
      if (!pl[p].main && !pl[p].drums) return;
      const [start, len] = await djeditPartPreview(row.id, pl, p);
      setLoop({ what, start, len, t0: performance.now() });
    });

  // Espace : écouter / arrêter la boucle du passage choisi (pas le morceau en arrière-plan).
  const playLoopRef = useRef(playLoop);
  playLoopRef.current = playLoop;
  const loopRef = useRef(loop);
  loopRef.current = loop;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (e.key !== " " || (el && ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName))) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (loopRef.current) stopLoop();
      else void playLoopRef.current("zone");
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // Passage modifié pendant l'écoute : la boucle reprend avec le nouveau passage.
  const azKey = az ? `${az.startMs}-${az.endMs}` : "";
  useEffect(() => {
    if (!loopRef.current || loopRef.current.what !== "zone" || gesture.current) return;
    const id = window.setTimeout(() => void playLoopRef.current("zone"), 250);
    return () => window.clearTimeout(id);
  }, [azKey, target]);

  // ---------- Dessin ----------
  useEffect(() => {
    const c = canvas.current;
    if (!c || !grid || !zones) return;
    const dpr = window.devicePixelRatio || 1;
    c.width = Math.round(W * dpr);
    c.height = Math.round(H * dpr);
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, W, H);
    const css = getComputedStyle(c);
    const col = (v: string, d: string) => css.getPropertyValue(v).trim() || d;
    // Passages (les autres en pâle, le passage choisi avec ses poignées).
    for (const tg of TARGETS) {
      const z = zones[tg];
      if (!z) continue;
      const color = col(COLORS[tg], "#4f46e5");
      const a = xOf(z.startMs);
      const b = xOf(z.endMs);
      const on = tg === target;
      ctx.globalAlpha = on ? 0.28 : 0.1;
      ctx.fillStyle = color;
      ctx.fillRect(a, TOP, b - a, BOTTOM - TOP);
      ctx.globalAlpha = on ? 1 : 0.5;
      ctx.fillRect(a - 1, TOP, 2, BOTTOM - TOP);
      ctx.fillRect(b - 1, TOP, 2, BOTTOM - TOP);
      if (on) {
        // Poignées.
        for (const x of [a, b]) {
          ctx.fillRect(x - 5, TOP + (BOTTOM - TOP) / 2 - 14, 10, 28);
        }
      }
      ctx.globalAlpha = 1;
    }
    // Mesures et temps.
    const pxPerBar = (grid.bar / span) * W;
    const step = [1, 2, 4, 8, 16, 32].find((s) => s * pxPerBar >= 28) ?? 64;
    ctx.font = "10px system-ui, sans-serif";
    for (let b = 0; b <= grid.bars; b++) {
      const x = xOf(barMs(b));
      if (x < -2 || x > W + 2) continue;
      if (b % step === 0) {
        ctx.fillStyle = col("--color-border", "#ccc");
        ctx.fillRect(x, TOP, b % (step * 4) === 0 ? 1.5 : 1, BOTTOM - TOP);
        ctx.fillStyle = col("--color-text-secondary", "#777");
        ctx.fillText(String(b + 1), x + 2, 11);
      } else if (pxPerBar >= 6) {
        ctx.fillStyle = col("--color-border", "#ccc");
        ctx.globalAlpha = 0.5;
        ctx.fillRect(x, TOP, 0.6, BOTTOM - TOP);
        ctx.globalAlpha = 1;
      }
      if (pxPerBar >= 80) {
        ctx.fillStyle = col("--color-border", "#ddd");
        ctx.globalAlpha = 0.4;
        for (let k = 1; k < 4; k++) ctx.fillRect(x + (pxPerBar * k) / 4, TOP, 0.5, BOTTOM - TOP);
        ctx.globalAlpha = 1;
      }
    }
    // Forme d'onde.
    ctx.fillStyle = col("--color-text-secondary", "#888");
    if (peaks) {
      for (let px = 0; px < W; px += 2) {
        const ms = vStart + (px / W) * span;
        const i = Math.floor((ms / grid.total) * peaks.length);
        const v = (peaks[Math.max(0, Math.min(peaks.length - 1, i))] ?? 0) / 255;
        const bh = Math.max(1, v * (BOTTOM - TOP - 4));
        ctx.fillRect(px, TOP + (BOTTOM - TOP - bh) / 2, 1.4, bh);
      }
    }
    // Sections.
    for (const s of st?.sections ?? []) {
      ctx.fillStyle = col(`--section-${s.kind === "main" ? "intro" : s.kind}`, "#aaa");
      ctx.fillRect(xOf(s.startMs), H - 7, xOf(s.endMs) - xOf(s.startMs), 6);
    }
    // Repères : reprise de la musique, début de l'outro.
    for (const p of ["resume", "outroAt"] as PointTarget[]) {
      const x = xOf(pointValue(p));
      if (x < -10 || x > W + 10) continue;
      const color = col(POINT_COLORS[p], p === "resume" ? "#16a34a" : "#dc2626");
      ctx.fillStyle = color;
      ctx.globalAlpha = target === p ? 1 : 0.7;
      ctx.fillRect(x - 1, TOP, target === p ? 3 : 2, BOTTOM - TOP);
      ctx.beginPath();
      ctx.moveTo(x, TOP);
      ctx.lineTo(x + (p === "resume" ? 10 : -10), TOP + 6);
      ctx.lineTo(x, TOP + 12);
      ctx.fill();
      ctx.globalAlpha = 1;
    }
    // Repère de lecture de la boucle.
    if (loop && loop.len > 0) {
      const pos = loop.start + ((now - loop.t0) % loop.len);
      const x = xOf(pos);
      ctx.fillStyle = col("--color-text", "#111");
      ctx.fillRect(x - 1, TOP - 4, 2, BOTTOM - TOP + 4);
    }
  }, [grid, peaks, zones, points, target, zoom, vStart, span, st, loop, now]); // eslint-disable-line react-hooks/exhaustive-deps

  // ---------- Souris : nouvelle sélection, poignées, déplacement ----------
  const hitTest = (clientX: number, rect: DOMRect): "start" | "end" | "inside" | "outside" => {
    if (!az) return "outside";
    const px = ((clientX - rect.left) / rect.width) * W;
    const a = xOf(az.startMs);
    const b = xOf(az.endMs);
    if (Math.abs(px - a) <= 8) return "start";
    if (Math.abs(px - b) <= 8) return "end";
    return px > a && px < b ? "inside" : "outside";
  };
  const onDown = (e: PointerEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const rect = e.currentTarget.getBoundingClientRect();
    const ms = msAt(e.clientX, rect);
    if (isPoint(target)) {
      gesture.current = { kind: "point" };
      setPoint(target, snapMs(ms));
      return;
    }
    const hit = hitTest(e.clientX, rect);
    if (hit === "start" || hit === "end") gesture.current = { kind: hit };
    else if (hit === "inside" && az) gesture.current = { kind: "move", offset: ms - az.startMs, len: az.endMs - az.startMs };
    else gesture.current = { kind: "new", anchor: ms, x0: e.clientX };
  };
  const onMove = (e: PointerEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const g = gesture.current;
    if (!g) {
      const hit = isPoint(target) ? "outside" : hitTest(e.clientX, rect);
      setHoverCursor(isPoint(target) ? "col-resize" : hit === "start" || hit === "end" ? "ew-resize" : hit === "inside" ? "grab" : "crosshair");
      return;
    }
    const ms = msAt(e.clientX, rect);
    if (g.kind === "point" && isPoint(target)) {
      setPoint(target, snapMs(ms));
      return;
    }
    if (g.kind === "new") {
      if (Math.abs(e.clientX - g.x0) < 4) return;
      let a = snapMs(Math.min(g.anchor, ms), "floor");
      let b = snapMs(Math.max(g.anchor, ms), "ceil");
      if (b - a < minLen) b = a + minLen;
      a = Math.max(0, a);
      b = Math.min(grid.total, b);
      setZone(zt, { startMs: a, endMs: b });
    } else if (g.kind === "start" && az) {
      setZone(zt, { startMs: Math.max(0, Math.min(snapMs(ms), az.endMs - minLen)), endMs: az.endMs });
    } else if (g.kind === "end" && az) {
      setZone(zt, { startMs: az.startMs, endMs: Math.min(grid.total, Math.max(snapMs(ms), az.startMs + minLen)) });
    } else if (g.kind === "move") {
      const a = Math.max(0, Math.min(grid.total - g.len, snapMs(ms - g.offset)));
      setZone(zt, { startMs: a, endMs: a + g.len });
    }
  };
  const onUp = (e: PointerEvent<HTMLCanvasElement>) => {
    const g = gesture.current;
    gesture.current = null;
    if (!grid || !g) return;
    // Simple clic hors du passage : le passage s'y déplace (même longueur).
    if (g.kind === "new" && Math.abs(e.clientX - g.x0) < 4 && az) {
      const len = az.endMs - az.startMs;
      const a = Math.max(0, Math.min(grid.total - len, snapMs(g.anchor, "floor")));
      setZone(zt, { startMs: a, endMs: a + len });
    }
    // Relâché : la boucle en écoute reprend avec le passage ajusté.
    if (loopRef.current?.what === "zone") window.setTimeout(() => void playLoopRef.current("zone"), 50);
  };
  const onWheel = (e: WheelEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    if (e.ctrlKey || e.metaKey) {
      const at = msAt(e.clientX, e.currentTarget.getBoundingClientRect());
      const z = Math.max(1, Math.min(128, zoom * (e.deltaY < 0 ? 1.4 : 1 / 1.4)));
      setZoom(z);
      setViewStart(at - ((at - vStart) / span) * (grid.total / z));
    } else {
      setViewStart(vStart + (e.deltaY + e.deltaX) * (span / W) * 1.5);
    }
  };
  const zoomBy = (f: number) => {
    if (!grid) return;
    const center = az && zoom > 1 ? (az.startMs + az.endMs) / 2 : vStart + span / 2;
    setZoom((z0) => {
      const z = Math.max(1, Math.min(128, z0 * f));
      setViewStart(center - grid.total / z / 2);
      return z;
    });
  };
  const fitZone = (z = az) => {
    if (!z || !grid) return;
    const len = z.endMs - z.startMs;
    const zz = Math.max(1, Math.min(128, grid.total / (len * 1.6)));
    setZoom(zz);
    setViewStart(z.startMs - (grid.total / zz - len) / 2);
  };

  // ---------- Textes ----------
  const fmt = (ms: number) => {
    const s = Math.max(0, ms) / 1000;
    return `${Math.floor(s / 60)}:${(s % 60).toLocaleString(i18n.language, { minimumIntegerDigits: 2, minimumFractionDigits: 3, maximumFractionDigits: 3 })}`;
  };
  const barsText = (z: Zone) => {
    if (!grid) return "";
    const n = (z.endMs - z.startMs) / grid.bar;
    const b0 = (z.startMs - grid.first) / grid.bar + 1;
    const whole = Math.abs(n - Math.round(n)) < 0.01 && Math.abs(b0 - Math.round(b0)) < 0.01;
    return whole
      ? t("prep.djedit.barsAt", { count: Math.round(n), at: Math.round(b0) })
      : t("prep.djedit.seconds", { s: ((z.endMs - z.startMs) / 1000).toLocaleString(i18n.language, { maximumFractionDigits: 3 }) });
  };
  /** « (mesure N) » quand le point tombe sur une mesure. */
  const barAt = (ms: number) => {
    if (!grid) return "";
    const b = (ms - grid.first) / grid.bar;
    return Math.abs(b - Math.round(b)) < 0.01 ? ` · ${t("prep.djedit.barN", { n: Math.round(b) + 1 })}` : "";
  };
  const addedMs = (p: Part) => {
    if (!zones || parts[p].reps === 0) return 0;
    const z = zones[`${p}Main`] ?? zones[`${p}Drums`];
    return z ? parts[p].reps * (z.endMs - z.startMs) : 0;
  };
  const totalAdded = addedMs("intro") + addedMs("outro");
  const shortFmt = (ms: number) => `${Math.floor(ms / 60_000)}:${String(Math.round((ms % 60_000) / 1000)).padStart(2, "0")}`;

  /** Choisir un passage à modifier (le crée s'il n'existe pas encore). */
  const choose = (tg: Target) => {
    if (!grid || !zones) return;
    if (isDrums(tg) && !stemsReady) {
      onToast(t("prep.djedit.drumsNeedModel"));
      return;
    }
    setTarget(tg);
    if (isPoint(tg)) return;
    if (isDrums(tg)) prepareDrums();
    if (!zones[tg]) {
      const drop = st?.sections.find((s) => s.kind === "drop");
      const a = drop ? drop.startMs : barMs(0);
      const z = { startMs: a, endMs: Math.min(grid.total, a + 4 * grid.bar) };
      setZone(tg, z);
      fitZone(z);
    }
  };

  const loopBusy = busy?.startsWith("loop-");
  const loopingZone = loop?.what === "zone";

  return (
    <Modal
      wide
      title={t("prep.djeditTitle", { name: label(row) })}
      onClose={() => {
        stopLoop();
        onClose();
      }}
      footer={
        <>
          <span className="muted small tabular">{totalAdded > 0 ? t("prep.djedit.longer", { time: shortFmt(totalAdded) }) : t("prep.djedit.nothingAdded")}</span>
          <span className="spacer" />
          <button className="btn" onClick={() => { stopLoop(); onClose(); }}>{t("common.cancel")}</button>
          <button
            className="btn btn-primary"
            disabled={busy != null || totalAdded === 0}
            onClick={() =>
              void run("export", async () => {
                stopLoop();
                const r = await djeditExport(row.id, plan());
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
      {st === null && (
        <div className="folder-actions">
          <span className="muted">{t("prep.notAnalyzed")}</span>
          <button className="btn btn-small" onClick={() => void structureRun([row.id])}>{t("prep.analyze")}</button>
        </div>
      )}
      {st && st.confidence < 0.15 && (
        <p className="text-warning small"><TriangleAlert size={14} aria-hidden /> {t("prep.gridUncertain")}</p>
      )}
      {grid && zones && (
        <>
          {/* ---------- Étape 1 : les passages ---------- */}
          <h3 className="djedit-step"><span className="step-num">1</span> {t("prep.djedit.step1")}</h3>
          <p className="hint small">{t("prep.djedit.step1Hint")}</p>
          <div className="djedit-tabs" role="tablist">
            {TAB_ROWS.flat().map((tg) => (
              <button
                key={tg}
                role="tab"
                aria-selected={target === tg}
                className={`djedit-tab${target === tg ? " active" : ""}${isPoint(tg) ? (points[tg] == null ? " empty" : "") : zones[tg] ? "" : " empty"}`}
                onClick={() => choose(tg)}
                title={isDrums(tg) && !stemsReady ? t("prep.djedit.drumsNeedModel") : t(`prep.djedit.tabHint.${tg}`)}
              >
                {isPoint(tg) ? <Flag size={12} aria-hidden style={{ color: `var(${POINT_COLORS[tg]})` }} /> : <span className="djedit-swatch" style={{ background: `var(${COLORS[tg]})` }} />}
                {t(`prep.djedit.targets.${tg}`)}
                <span className="muted small">
                  {isPoint(tg)
                    ? points[tg] == null
                      ? t(`prep.djedit.default.${tg}`)
                      : `${fmt(points[tg]!)}${barAt(points[tg]!)}`
                    : zones[tg]
                      ? barsText(zones[tg]!)
                      : t("prep.djedit.notUsed")}
                </span>
              </button>
            ))}
          </div>
          {(zones.introDrums || zones.outroDrums || drumsCache !== "idle") && (
            <p className={`small ${drumsCache === "failed" ? "text-error" : "muted"}`}>
              <Drum size={13} aria-hidden /> {t(`prep.djedit.drumsCache.${drumsCache}`)}
              {drumsCache === "failed" && (
                <button className="btn btn-small" onClick={prepareDrums}>{t("prep.djedit.retry")}</button>
              )}
            </p>
          )}

          <div className="folder-actions">
            <div className="segmented" role="group" aria-label={t("prep.djedit.snap")}>
              <button aria-pressed={snap === "bar"} onClick={() => setSnap("bar")} title={t("prep.djedit.snapBarHint")}>{t("prep.djedit.snapBar")}</button>
              <button aria-pressed={snap === "free"} onClick={() => setSnap("free")} title={t("prep.djedit.snapFreeHint")}>{t("prep.djedit.snapFree")}</button>
            </div>
            <span className="spacer" />
            <button className="icon-btn" onClick={() => zoomBy(1 / 2)} disabled={zoom <= 1} aria-label={t("prep.djedit.zoomOut")} title={t("prep.djedit.zoomOut")}><ZoomOut size={16} aria-hidden /></button>
            <span className="small tabular muted djedit-zoom">× {Math.round(zoom)}</span>
            <button className="icon-btn" onClick={() => zoomBy(2)} disabled={zoom >= 128} aria-label={t("prep.djedit.zoomIn")} title={t("prep.djedit.zoomIn")}><ZoomIn size={16} aria-hidden /></button>
            <button className="btn btn-small" onClick={() => fitZone()} disabled={!az} title={t("prep.djedit.fit")}><Maximize2 size={14} aria-hidden /> {t("prep.djedit.fitShort")}</button>
            <button className="btn btn-small" onClick={() => { setZoom(1); setViewStart(0); }} disabled={zoom === 1}>{t("prep.djedit.wholeTrack")}</button>
          </div>

          <canvas
            ref={canvas}
            className="djedit-wave"
            style={{ aspectRatio: `${W} / ${H}`, cursor: hoverCursor }}
            role="application"
            aria-label={t("prep.djedit.waveLabel")}
            onPointerDown={onDown}
            onPointerMove={onMove}
            onPointerUp={onUp}
            onDoubleClick={() => void playLoop("zone")}
            onWheel={onWheel}
          />
          {zoom > 1 && (
            <input className="djedit-scroll" type="range" aria-label={t("prep.djedit.scroll")} min={0} max={Math.max(0, grid.total - span)} step={10} value={vStart} onChange={(e) => setViewStart(Number(e.target.value))} />
          )}
          <p className="hint small">{t("prep.djedit.mouseHint")}</p>

          {az ? (
            <div className="djedit-transport">
              <button
                className={`btn ${loopingZone ? "" : "btn-primary"}`}
                disabled={loopBusy && !loopingZone}
                onClick={() => (loopingZone ? stopLoop() : void playLoop("zone"))}
                title={t("prep.djedit.spaceHint")}
              >
                {loopingZone ? <Square size={16} aria-hidden /> : <Repeat size={16} aria-hidden />}{" "}
                {loopingZone ? t("prep.djedit.stopLoop") : busy === "loop-zone" ? (isDrums(target) ? t("prep.djedit.preparingDrums") : t("prep.working")) : t("prep.djedit.playZone")}
                <kbd>{t("prep.djedit.space")}</kbd>
              </button>
              <div className="djedit-fields">
                <label className="chip-select">
                  {t("prep.djedit.start")}
                  <NumInput label={t("prep.djedit.start")} value={az.startMs / 1000} min={0} max={grid.total / 1000} step={0.001} onChange={(v) => setZone(zt, { startMs: Math.min(v * 1000, az.endMs - minLen), endMs: az.endMs })} /> s
                </label>
                <label className="chip-select" title={t("prep.djedit.barsLenHint", { bpm: st?.bpm.toLocaleString(i18n.language, { maximumFractionDigits: 2 }) })}>
                  {t("prep.djedit.barsLen")}
                  <NumInput
                    label={t("prep.djedit.barsLen")}
                    value={(az.endMs - az.startMs) / grid.bar}
                    min={snap === "bar" ? 1 : 0.25}
                    max={Math.max(1, (grid.total - az.startMs) / grid.bar)}
                    step={snap === "bar" ? 1 : 0.25}
                    onChange={(n) => setZone(zt, { startMs: az.startMs, endMs: Math.min(grid.total, az.startMs + n * grid.bar) })}
                  />
                </label>
                <label className="chip-select">
                  {t("prep.djedit.end")}
                  <NumInput label={t("prep.djedit.end")} value={az.endMs / 1000} min={0} max={grid.total / 1000} step={0.001} onChange={(v) => setZone(zt, { startMs: az.startMs, endMs: Math.max(v * 1000, az.startMs + minLen) })} /> s
                </label>
                <span className="small muted tabular">{fmt(az.startMs)} → {fmt(az.endMs)} · {barsText(az)}</span>
              </div>
              <div className="djedit-nudge">
                {(() => {
                  const d = snap === "bar" ? grid.bar : 10;
                  const unit = snap === "bar" ? t("prep.djedit.oneBar") : "10 ms";
                  const shift = (dd: number) => az.startMs + dd >= 0 && az.endMs + dd <= grid.total && setZone(zt, { startMs: az.startMs + dd, endMs: az.endMs + dd });
                  const grow = (dd: number) => az.endMs + dd - az.startMs >= minLen && az.endMs + dd <= grid.total && setZone(zt, { startMs: az.startMs, endMs: az.endMs + dd });
                  return (
                    <>
                      <span className="small muted">{t("prep.djedit.move")}</span>
                      <button className="btn btn-small" onClick={() => shift(-d)} title={t("prep.djedit.moveEarlier", { unit })}><ChevronLeft size={14} aria-hidden /> {unit}</button>
                      <button className="btn btn-small" onClick={() => shift(d)} title={t("prep.djedit.moveLater", { unit })}>{unit} <ChevronRight size={14} aria-hidden /></button>
                      <span className="small muted">{t("prep.djedit.length")}</span>
                      <button className="btn btn-small" onClick={() => grow(-d)} title={t("prep.djedit.shorter", { unit })}><Minus size={14} aria-hidden /> {unit}</button>
                      <button className="btn btn-small" onClick={() => grow(d)} title={t("prep.djedit.longerBy", { unit })}><Plus size={14} aria-hidden /> {unit}</button>
                      <span className="spacer" />
                      <button className="btn btn-small" onClick={() => { stopLoop(); setZone(zt, null); }} title={t("prep.djedit.removeHint")}>
                        <Trash2 size={14} aria-hidden /> {t("prep.djedit.remove")}
                      </button>
                    </>
                  );
                })()}
              </div>
            </div>
          ) : isPoint(target) ? (
            <div className="djedit-transport">
              <p className="small">
                <Flag size={14} aria-hidden style={{ color: `var(${POINT_COLORS[target]})` }} /> <strong>{t(`prep.djedit.targets.${target}`)}</strong> — {t(`prep.djedit.pointHint.${target}`)}
              </p>
              <div className="djedit-fields">
                <label className="chip-select">
                  {t("prep.djedit.position")}
                  <NumInput label={t("prep.djedit.position")} value={pointValue(target) / 1000} min={0} max={grid.total / 1000} step={0.001} onChange={(v) => setPoint(target, v * 1000)} /> s
                </label>
                <span className="small muted tabular">{fmt(pointValue(target))}{barAt(pointValue(target))}</span>
                <button className="btn btn-small" onClick={() => setPoint(target, Math.max(0, pointValue(target) - (snap === "bar" ? grid.bar : 10)))}>
                  <ChevronLeft size={14} aria-hidden /> {snap === "bar" ? t("prep.djedit.oneBar") : "10 ms"}
                </button>
                <button className="btn btn-small" onClick={() => setPoint(target, Math.min(grid.total, pointValue(target) + (snap === "bar" ? grid.bar : 10)))}>
                  {snap === "bar" ? t("prep.djedit.oneBar") : "10 ms"} <ChevronRight size={14} aria-hidden />
                </button>
                <span className="spacer" />
                <button className="btn btn-small" disabled={points[target] == null} onClick={() => setPoint(target, null)}>
                  <RotateCcw size={14} aria-hidden /> {t("prep.djedit.resetPoint")}
                </button>
              </div>
            </div>
          ) : (
            <p className="muted small">{t("prep.djedit.noZoneHint")}</p>
          )}

          {/* ---------- Étape 2 : les ajouts ---------- */}
          <h3 className="djedit-step"><span className="step-num">2</span> {t("prep.djedit.step2")}</h3>
          <div className="djedit-parts">
            {(["intro", "outro"] as Part[]).map((p) => {
              const main = zones[`${p}Main`];
              const dr = zones[`${p}Drums`];
              const looping = loop?.what === p;
              return (
                <div key={p} className="djedit-part">
                  <div className="djedit-part-head">
                    <strong>{t(`prep.djedit.${p}`)}</strong>
                    <span className="muted small">{t(`prep.djedit.${p}Where`)}</span>
                  </div>
                  <ul className="djedit-summary small">
                    <li><span className="djedit-swatch" style={{ background: `var(${COLORS[`${p}Main`]})` }} /> {t("prep.djedit.loopUsed")} : {main ? barsText(main) : t("prep.djedit.notUsed")}</li>
                    <li><span className="djedit-swatch" style={{ background: `var(${COLORS[`${p}Drums`]})` }} /> {t("prep.djedit.drumsUsed")} : {dr ? `${barsText(dr)}${main ? ` · ${t("prep.djedit.onTop")}` : ` · ${t("prep.djedit.alone")}`}` : t("prep.djedit.notUsed")}</li>
                  </ul>
                  <div className="folder-actions">
                    <label className="chip-select" title={t("prep.djedit.repsHint")}>
                      <Repeat size={14} aria-hidden /> {t("prep.djedit.reps")}
                      <select value={parts[p].reps} onChange={(e) => setParts({ ...parts, [p]: { ...parts[p], reps: Number(e.target.value) } })}>
                        {REPS.map((n) => <option key={n} value={n}>{n ? `× ${n}` : t("prep.djedit.noAdd")}</option>)}
                      </select>
                    </label>
                    {addedMs(p) > 0 && <span className="muted small tabular">+ {shortFmt(addedMs(p))}</span>}
                  </div>
                  {dr && (
                    <div className="rm-slider">
                      <span className="rm-slider-label"><Drum size={14} aria-hidden /> {t("prep.djedit.drumsGain")}</span>
                      <input type="range" min={-18} max={6} step={0.5} value={parts[p].gain} onChange={(e) => setParts({ ...parts, [p]: { ...parts[p], gain: Number(e.target.value) } })} />
                      <NumInput label={t("prep.djedit.drumsGain")} value={parts[p].gain} min={-18} max={6} step={0.5} onChange={(v) => setParts({ ...parts, [p]: { ...parts[p], gain: v } })} />
                      <span className="rm-slider-unit muted">dB</span>
                    </div>
                  )}
                  <button
                    className="btn btn-small"
                    disabled={(!main && !dr) || (loopBusy && !looping)}
                    onClick={() => (looping ? stopLoop() : void playLoop(p))}
                    title={t("prep.djedit.playPartHint")}
                  >
                    {looping ? <Square size={14} aria-hidden /> : <Repeat size={14} aria-hidden />}{" "}
                    {looping ? t("prep.djedit.stopLoop") : busy === `loop-${p}` ? t("prep.working") : t("prep.djedit.playPart")}
                  </button>
                </div>
              );
            })}
          </div>

          {/* ---------- Étape 3 : vérifier ---------- */}
          <h3 className="djedit-step"><span className="step-num">3</span> {t("prep.djedit.step3")}</h3>
          <div className="folder-actions">
            {(["intro", "outro"] as Part[]).map((p) => (
              <button
                key={p}
                className="btn btn-small"
                disabled={busy != null || addedMs(p) === 0}
                onClick={() => void run(`edit-${p}`, async () => { setLoop(null); await djeditPreview(row.id, plan(), p); })}
                title={t(`prep.djedit.listenEditHint.${p}`)}
              >
                <Play size={14} aria-hidden /> {busy === `edit-${p}` ? t("prep.working") : t(`prep.djedit.listenEdit.${p}`)}
              </button>
            ))}
            <button className="btn btn-small" onClick={stopLoop}><Square size={14} aria-hidden /> {t("prep.djedit.stop")}</button>
          </div>
          <p className="hint small">{t("prep.newFileHint")}</p>
        </>
      )}
    </Modal>
  );
}
