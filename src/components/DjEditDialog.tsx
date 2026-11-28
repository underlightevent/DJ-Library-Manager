import { useEffect, useMemo, useRef, useState, type PointerEvent, type WheelEvent } from "react";
import { useTranslation } from "react-i18next";
import { Drum, Maximize2, Play, Repeat, Scissors, Square, TriangleAlert, ZoomIn, ZoomOut } from "lucide-react";
import { Modal } from "./Modal";
import { NumInput } from "./RemasterView";
import { onEvent, type TrackRow } from "../core/library";
import { playerCommand, waveform } from "../core/player";
import { djeditExport, djeditPartPreview, djeditPreview, stemsStatus, structureGet, structureRun, type EditPlan, type Structure, type Zone } from "../core/prep";
import { prepError } from "./PrepDialogs";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
type Part = "intro" | "outro";
type Target = "introMain" | "introDrums" | "outroMain" | "outroDrums";

const W = 1000;
const H = 150;
const TARGETS: Target[] = ["introMain", "introDrums", "outroMain", "outroDrums"];
const COLORS: Record<Target, string> = { introMain: "--color-accent", introDrums: "--section-build", outroMain: "--section-break", outroDrums: "--zone-pink" };
const REPS = [0, 1, 2, 3, 4, 6, 8, 12, 16];

const label = (r: TrackRow) => `${r.mainArtist ? `${r.mainArtist} – ` : ""}${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}`;

/** DJ edit : passages choisis librement ou par mesure (avec zoom), boucle principale et
 * batterie d'un autre passage, écoute de chaque ajout et du résultat avant création. */
export function DjEditDialog({ row, onClose, onToast, onCreated }: { row: TrackRow; onClose: () => void; onToast: Toast; onCreated: (id: number) => void }) {
  const { t, i18n } = useTranslation();
  const [st, setSt] = useState<Structure | null | undefined>(undefined);
  const [peaks, setPeaks] = useState<number[] | null>(null);
  const [stemsReady, setStemsReady] = useState(false);
  const [snap, setSnap] = useState<"bar" | "free">("bar");
  const [zoom, setZoom] = useState(1);
  const [viewStart, setViewStart] = useState(0);
  const [target, setTarget] = useState<Target>("introMain");
  const [zones, setZones] = useState<Record<Target, Zone | null> | null>(null);
  const [parts, setParts] = useState({ intro: { reps: 2, gain: 0 }, outro: { reps: 0, gain: 0 } });
  const [busy, setBusy] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  const canvas = useRef<HTMLCanvasElement>(null);
  const drag = useRef<number | null>(null);

  useEffect(() => {
    void waveform(row.id).then(setPeaks).catch(() => setPeaks(null));
    void stemsStatus().then((s) => setStemsReady(s.installed)).catch(() => {});
  }, [row.id]);
  useEffect(() => onEvent("library:changed", () => setTick((n) => n + 1)), []);
  useEffect(() => {
    void structureGet(row.id).then(setSt).catch(() => setSt(null));
  }, [row.id, tick]);

  const grid = useMemo(() => {
    if (!st) return null;
    const bar = 240_000 / st.bpm;
    const musicEnd = st.durationMs - st.tailSilenceMs;
    const bars = Math.max(1, Math.floor((musicEnd - st.firstBeatMs) / bar));
    return { bar, bars, first: st.firstBeatMs, total: st.durationMs };
  }, [st]);
  const barMs = (b: number) => (grid ? grid.first + b * grid.bar : 0);

  // Passages par défaut : début de l'intro, fin de l'outro (8 mesures), batterie à choisir.
  useEffect(() => {
    if (!grid || zones) return;
    const n = Math.min(8, grid.bars);
    setZones({ introMain: { startMs: barMs(0), endMs: barMs(n) }, introDrums: null, outroMain: { startMs: barMs(grid.bars - n), endMs: barMs(grid.bars) }, outroDrums: null });
  }, [grid, zones, st]); // eslint-disable-line react-hooks/exhaustive-deps

  // Fenêtre affichée (zoom).
  const span = grid ? grid.total / zoom : 1;
  const vStart = grid ? Math.max(0, Math.min(viewStart, grid.total - span)) : 0;
  const xOf = (ms: number) => ((ms - vStart) / span) * W;
  const msOf = (clientX: number, rect: DOMRect) => vStart + ((clientX - rect.left) / rect.width) * span;

  /** Ramène sur une mesure (mode « par mesure »). */
  const snapMs = (ms: number, mode: "floor" | "ceil" | "round" = "round") => {
    if (!grid || snap === "free") return Math.max(0, Math.min(grid?.total ?? ms, ms));
    const k = (ms - grid.first) / grid.bar;
    const b = Math.max(0, Math.min(grid.bars, mode === "floor" ? Math.floor(k) : mode === "ceil" ? Math.ceil(k) : Math.round(k)));
    return barMs(b);
  };

  const setZone = (tg: Target, z: Zone | null) => setZones((zs) => (zs ? { ...zs, [tg]: z } : zs));

  // Dessin.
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
    const top = 14;
    const bottom = H - 10;
    // Passages.
    for (const tg of TARGETS) {
      const z = zones[tg];
      if (!z) continue;
      const color = col(COLORS[tg], "#4f46e5");
      const a = xOf(z.startMs);
      const b = xOf(z.endMs);
      ctx.globalAlpha = tg === target ? 0.3 : 0.12;
      ctx.fillStyle = color;
      ctx.fillRect(a, top, b - a, bottom - top);
      ctx.globalAlpha = 1;
      ctx.fillRect(a - 1, top, 2, bottom - top);
      ctx.fillRect(b - 1, top, 2, bottom - top);
    }
    // Mesures : pas adapté au zoom, numéros en haut.
    const pxPerBar = (grid.bar / span) * W;
    const step = [1, 2, 4, 8, 16, 32].find((s) => s * pxPerBar >= 28) ?? 64;
    ctx.font = "10px system-ui, sans-serif";
    for (let b = 0; b <= grid.bars; b += 1) {
      const x = xOf(barMs(b));
      if (x < -2 || x > W + 2) continue;
      if (b % step === 0) {
        ctx.fillStyle = col("--color-border", "#ccc");
        ctx.fillRect(x, top, b % (step * 4) === 0 ? 1.5 : 1, bottom - top);
        ctx.fillStyle = col("--color-text-secondary", "#777");
        ctx.fillText(String(b + 1), x + 2, 10);
      } else if (pxPerBar >= 6) {
        ctx.fillStyle = col("--color-border", "#ccc");
        ctx.globalAlpha = 0.5;
        ctx.fillRect(x, top, 0.6, bottom - top);
        ctx.globalAlpha = 1;
      }
      // Temps (au fort zoom).
      if (pxPerBar >= 80) {
        for (let k = 1; k < 4; k++) {
          ctx.fillStyle = col("--color-border", "#ddd");
          ctx.globalAlpha = 0.4;
          ctx.fillRect(x + (pxPerBar * k) / 4, top, 0.5, bottom - top);
          ctx.globalAlpha = 1;
        }
      }
    }
    // Forme d'onde de la fenêtre.
    ctx.fillStyle = col("--color-text-secondary", "#888");
    if (peaks) {
      for (let px = 0; px < W; px += 2) {
        const ms = vStart + (px / W) * span;
        const i = Math.floor((ms / grid.total) * peaks.length);
        const v = (peaks[Math.max(0, Math.min(peaks.length - 1, i))] ?? 0) / 255;
        const bh = Math.max(1, v * (bottom - top - 4));
        ctx.fillRect(px, top + (bottom - top - bh) / 2, 1.4, bh);
      }
    }
    // Sections.
    for (const s of st?.sections ?? []) {
      ctx.fillStyle = col(`--section-${s.kind === "main" ? "intro" : s.kind}`, "#aaa");
      ctx.fillRect(xOf(s.startMs), H - 7, xOf(s.endMs) - xOf(s.startMs), 6);
    }
  }, [grid, peaks, zones, target, zoom, vStart, span, st]); // eslint-disable-line react-hooks/exhaustive-deps

  const onDown = (e: PointerEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const ms = msOf(e.clientX, e.currentTarget.getBoundingClientRect());
    drag.current = ms;
    const a = snapMs(ms, "floor");
    setZone(target, { startMs: a, endMs: snap === "bar" ? barMs(Math.min(grid.bars, Math.round((a - grid.first) / grid.bar) + 1)) : a + 250 });
  };
  const onMove = (e: PointerEvent<HTMLCanvasElement>) => {
    if (drag.current == null || !grid) return;
    const ms = msOf(e.clientX, e.currentTarget.getBoundingClientRect());
    const a0 = drag.current;
    let a = snapMs(Math.min(a0, ms), "floor");
    let b = snapMs(Math.max(a0, ms), "ceil");
    if (snap === "bar" && b - a < grid.bar - 1) b = a + grid.bar;
    if (snap === "free" && b - a < 250) b = a + 250;
    a = Math.max(0, a);
    b = Math.min(grid.total, b);
    setZone(target, { startMs: a, endMs: b });
  };
  const onWheel = (e: WheelEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    if (e.ctrlKey || e.metaKey) {
      const at = msOf(e.clientX, e.currentTarget.getBoundingClientRect());
      const z = Math.max(1, Math.min(128, zoom * (e.deltaY < 0 ? 1.4 : 1 / 1.4)));
      const newSpan = grid.total / z;
      setZoom(z);
      setViewStart(at - ((at - vStart) / span) * newSpan);
    } else {
      setViewStart(vStart + (e.deltaY + e.deltaX) * (span / W) * 1.5);
    }
  };
  const zoomBy = (f: number) => {
    if (!grid) return;
    const center = vStart + span / 2;
    const z = Math.max(1, Math.min(128, zoom * f));
    setZoom(z);
    setViewStart(center - grid.total / z / 2);
  };
  const fitZone = () => {
    const z = zones?.[target];
    if (!z || !grid) return;
    const len = z.endMs - z.startMs;
    const zz = Math.max(1, Math.min(128, grid.total / (len * 1.6)));
    setZoom(zz);
    setViewStart(z.startMs - (grid.total / zz - len) / 2);
  };

  const plan = (): EditPlan | null =>
    zones
      ? {
          intro: { reps: parts.intro.reps, main: zones.introMain, drums: zones.introDrums, drumsGainDb: parts.intro.gain },
          outro: { reps: parts.outro.reps, main: zones.outroMain, drums: zones.outroDrums, drumsGainDb: parts.outro.gain },
        }
      : null;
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
  const lenMs = (z: Zone | null) => (z ? z.endMs - z.startMs : 0);
  const addedMs = (p: Part) => {
    const reps = parts[p].reps;
    if (!zones || reps === 0) return 0;
    return reps * (lenMs(zones[`${p}Main`]) || lenMs(zones[`${p}Drums`]));
  };
  const totalAdded = addedMs("intro") + addedMs("outro");

  const fmt = (ms: number) => {
    const s = Math.max(0, ms) / 1000;
    return `${Math.floor(s / 60)}:${(s % 60).toLocaleString(i18n.language, { minimumIntegerDigits: 2, minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  };
  const describe = (z: Zone | null) => {
    if (!z || !grid) return t("prep.djedit.noZone");
    const bars = (z.endMs - z.startMs) / grid.bar;
    const b0 = (z.startMs - grid.first) / grid.bar + 1;
    const barsTxt = Math.abs(bars - Math.round(bars)) < 0.01 && Math.abs(b0 - Math.round(b0)) < 0.01 ? t("prep.djedit.barsAt", { count: Math.round(bars), at: Math.round(b0) }) : t("prep.djedit.seconds", { s: ((z.endMs - z.startMs) / 1000).toLocaleString(i18n.language, { maximumFractionDigits: 2 }) });
    return `${fmt(z.startMs)} → ${fmt(z.endMs)} · ${barsTxt}`;
  };

  const zoneRow = (tg: Target) => {
    const drums = tg.endsWith("Drums");
    const z = zones?.[tg] ?? null;
    const on = z != null;
    return (
      <div className={`djedit-zone${target === tg ? " active" : ""}`}>
        <label className="checks">
          <span>
            <input
              type="checkbox"
              checked={on}
              disabled={drums && !stemsReady}
              onChange={(e) => {
                if (!grid) return;
                setTarget(tg);
                if (!e.target.checked) return setZone(tg, null);
                const drop = st?.sections.find((s) => s.kind === "drop");
                const a = drop ? drop.startMs : barMs(0);
                setZone(tg, { startMs: a, endMs: Math.min(grid.total, a + 4 * grid.bar) });
              }}
            />{" "}
            <span className="djedit-swatch" style={{ background: `var(${COLORS[tg]})` }} /> {t(`prep.djedit.targets.${tg}`)}
          </span>
        </label>
        <span className="muted small tabular">{describe(z)}</span>
        <span className="spacer" />
        <button className="btn btn-small" disabled={!on} aria-pressed={target === tg} onClick={() => { setTarget(tg); setTimeout(fitZone, 0); }}>
          {target === tg ? t("prep.djedit.editing") : t("prep.djedit.select")}
        </button>
      </div>
    );
  };

  const partCard = (p: Part) => {
    const main = zones?.[`${p}Main`] ?? null;
    const dr = zones?.[`${p}Drums`] ?? null;
    return (
      <div className="djedit-part">
        <div className="djedit-part-head">
          <strong>{t(`prep.djedit.${p}`)}</strong>
          <label className="chip-select">
            <Repeat size={14} aria-hidden /> {t("prep.djedit.reps")}
            <select value={parts[p].reps} onChange={(e) => setParts({ ...parts, [p]: { ...parts[p], reps: Number(e.target.value) } })}>
              {REPS.map((n) => <option key={n} value={n}>{n ? `× ${n}` : t("prep.none")}</option>)}
            </select>
          </label>
          {addedMs(p) > 0 && <span className="muted small tabular">+ {fmt(addedMs(p))}</span>}
        </div>
        {zoneRow(`${p}Main`)}
        {zoneRow(`${p}Drums`)}
        {dr && (
          <div className="rm-slider">
            <span className="rm-slider-label"><Drum size={14} aria-hidden /> {t("prep.djedit.drumsGain")}</span>
            <input type="range" min={-18} max={6} step={0.5} value={parts[p].gain} onChange={(e) => setParts({ ...parts, [p]: { ...parts[p], gain: Number(e.target.value) } })} />
            <NumInput label={t("prep.djedit.drumsGain")} value={parts[p].gain} min={-18} max={6} step={0.5} onChange={(v) => setParts({ ...parts, [p]: { ...parts[p], gain: v } })} />
            <span className="rm-slider-unit muted">dB</span>
          </div>
        )}
        {main && dr && <p className="hint small">{t("prep.djedit.layerHint")}</p>}
        <div className="folder-actions">
          <button className="btn btn-small" disabled={busy != null || (!main && !dr)} onClick={() => void run(`part-${p}`, async () => { const pl = plan(); if (pl) await djeditPartPreview(row.id, pl, p); })}>
            <Repeat size={14} aria-hidden /> {busy === `part-${p}` ? (dr ? t("prep.djedit.preparingDrums") : t("prep.working")) : t("prep.djedit.listenPart")}
          </button>
          <button className="btn btn-small" disabled={busy != null || parts[p].reps === 0 || (!main && !dr)} onClick={() => void run(`edit-${p}`, async () => { const pl = plan(); if (pl) await djeditPreview(row.id, pl, p); })}>
            <Play size={14} aria-hidden /> {busy === `edit-${p}` ? t("prep.working") : t(`prep.djedit.listenEdit.${p}`)}
          </button>
        </div>
      </div>
    );
  };

  const az = zones?.[target] ?? null;
  return (
    <Modal
      wide
      title={t("prep.djeditTitle", { name: label(row) })}
      onClose={() => {
        playerCommand("stop");
        onClose();
      }}
      footer={
        <>
          <button className="btn" onClick={() => playerCommand("stop")}>
            <Square size={14} aria-hidden /> {t("prep.djedit.stop")}
          </button>
          <span className="spacer" />
          {totalAdded > 0 && <span className="muted small tabular">{t("prep.djedit.longer", { time: fmt(totalAdded) })}</span>}
          <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
          <button
            className="btn btn-primary"
            disabled={busy != null || totalAdded === 0}
            onClick={() =>
              void run("export", async () => {
                const pl = plan();
                if (!pl) return;
                playerCommand("stop");
                const r = await djeditExport(row.id, pl);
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
      <p className="hint">{t("prep.djedit.hint")}</p>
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
          <div className="folder-actions">
            <div className="segmented" role="group" aria-label={t("prep.djedit.snap")}>
              <button aria-pressed={snap === "bar"} onClick={() => setSnap("bar")}>{t("prep.djedit.snapBar")}</button>
              <button aria-pressed={snap === "free"} onClick={() => setSnap("free")}>{t("prep.djedit.snapFree")}</button>
            </div>
            <span className="muted small">{t(`prep.djedit.editingNow`, { what: t(`prep.djedit.targets.${target}`) })}</span>
            <span className="spacer" />
            <button className="icon-btn" onClick={() => zoomBy(1 / 2)} disabled={zoom <= 1} aria-label={t("prep.djedit.zoomOut")} title={t("prep.djedit.zoomOut")}><ZoomOut size={16} aria-hidden /></button>
            <span className="small tabular muted">× {zoom.toLocaleString(i18n.language, { maximumFractionDigits: 1 })}</span>
            <button className="icon-btn" onClick={() => zoomBy(2)} aria-label={t("prep.djedit.zoomIn")} title={t("prep.djedit.zoomIn")}><ZoomIn size={16} aria-hidden /></button>
            <button className="icon-btn" onClick={fitZone} disabled={!az} aria-label={t("prep.djedit.fit")} title={t("prep.djedit.fit")}><Maximize2 size={16} aria-hidden /></button>
          </div>
          <canvas
            ref={canvas}
            className="djedit-wave"
            style={{ aspectRatio: `${W} / ${H}` }}
            role="application"
            aria-label={t("prep.djedit.waveLabel")}
            onPointerDown={onDown}
            onPointerMove={onMove}
            onPointerUp={() => (drag.current = null)}
            onWheel={onWheel}
          />
          {zoom > 1 && (
            <input
              className="djedit-scroll"
              type="range"
              aria-label={t("prep.djedit.scroll")}
              min={0}
              max={Math.max(0, grid.total - span)}
              step={10}
              value={vStart}
              onChange={(e) => setViewStart(Number(e.target.value))}
            />
          )}
          <p className="hint small">{t("prep.djedit.mouseHint")}</p>
          {az && (
            <div className="folder-actions djedit-fine">
              <span className="small">{t(`prep.djedit.targets.${target}`)} :</span>
              <label className="chip-select">
                {t("prep.djedit.start")}
                <NumInput label={t("prep.djedit.start")} value={az.startMs / 1000} min={0} max={grid.total / 1000} step={snap === "bar" ? 0.01 : 0.001} onChange={(v) => setZone(target, { startMs: Math.min(v * 1000, az.endMs - 250), endMs: az.endMs })} /> s
              </label>
              <label className="chip-select">
                {t("prep.djedit.end")}
                <NumInput label={t("prep.djedit.end")} value={az.endMs / 1000} min={0} max={grid.total / 1000} step={snap === "bar" ? 0.01 : 0.001} onChange={(v) => setZone(target, { startMs: az.startMs, endMs: Math.max(v * 1000, az.startMs + 250) })} /> s
              </label>
              {snap === "bar" && (
                <>
                  <button className="btn btn-small" onClick={() => setZone(target, { startMs: az.startMs - grid.bar >= 0 ? az.startMs - grid.bar : az.startMs, endMs: az.endMs - grid.bar > az.startMs - grid.bar ? az.endMs - grid.bar : az.endMs })}>◀ {t("prep.djedit.oneBar")}</button>
                  <button className="btn btn-small" onClick={() => az.endMs + grid.bar <= grid.total && setZone(target, { startMs: az.startMs + grid.bar, endMs: az.endMs + grid.bar })}>{t("prep.djedit.oneBar")} ▶</button>
                  <button className="btn btn-small" onClick={() => az.endMs - grid.bar > az.startMs && setZone(target, { startMs: az.startMs, endMs: az.endMs - grid.bar })}>− 1</button>
                  <button className="btn btn-small" onClick={() => az.endMs + grid.bar <= grid.total && setZone(target, { startMs: az.startMs, endMs: az.endMs + grid.bar })}>+ 1</button>
                </>
              )}
            </div>
          )}
          {!stemsReady && <p className="hint small">{t("prep.djedit.drumsNeedModel")}</p>}
          <div className="djedit-parts">
            {partCard("intro")}
            {partCard("outro")}
          </div>
          <p className="hint small">{t("prep.newFileHint")}</p>
        </>
      )}
    </Modal>
  );
}
