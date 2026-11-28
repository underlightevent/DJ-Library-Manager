import { useEffect, useMemo, useRef, useState, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { Play, Repeat, Scissors, Square, TriangleAlert } from "lucide-react";
import { Modal } from "./Modal";
import { onEvent, type TrackRow } from "../core/library";
import { playerCommand, waveform } from "../core/player";
import {
  SECTION_COLORS,
  djeditExport,
  djeditLoopPreview,
  djeditPreview,
  stemsStatus,
  structureGet,
  structureRun,
  type EditPlan,
  type Structure,
} from "../core/prep";
import { prepError } from "./PrepDialogs";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
type Part = "intro" | "outro";

const W = 1000;
const H = 120;

const label = (r: TrackRow) => `${r.mainArtist ? `${r.mainArtist} – ` : ""}${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}`;

/** DJ edit : zones de boucle choisies sur la forme d'onde, écoute en boucle, batterie seule. */
export function DjEditDialog({ row, onClose, onToast, onOpenTrack }: { row: TrackRow; onClose: () => void; onToast: Toast; onOpenTrack: (id: number) => void }) {
  const { t, i18n } = useTranslation();
  const [st, setSt] = useState<Structure | null | undefined>(undefined);
  const [peaks, setPeaks] = useState<number[] | null>(null);
  const [stemsReady, setStemsReady] = useState(false);
  const [loop, setLoop] = useState(8);
  const [active, setActive] = useState<Part>("intro");
  const [plan, setPlan] = useState<{ intro: number; outro: number; introDrums: boolean; outroDrums: boolean }>({ intro: 16, outro: 0, introDrums: false, outroDrums: false });
  /** Début de chaque boucle, en numéro de mesure depuis le premier temps. */
  const [startBar, setStartBar] = useState<{ intro: number; outro: number } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  const canvas = useRef<HTMLCanvasElement>(null);
  const dragging = useRef(false);

  useEffect(() => {
    void waveform(row.id).then(setPeaks).catch(() => setPeaks(null));
    void stemsStatus().then((s) => setStemsReady(s.installed)).catch(() => {});
  }, [row.id]);
  useEffect(() => onEvent("library:changed", () => setTick((n) => n + 1)), []);
  useEffect(() => {
    void structureGet(row.id).then(setSt).catch(() => setSt(null));
  }, [row.id, tick]);

  // Grille : longueur d'une mesure, fin de la dernière mesure complète, nombre de mesures.
  const grid = useMemo(() => {
    if (!st) return null;
    const bar = 240_000 / st.bpm;
    const musicEnd = st.durationMs - st.tailSilenceMs;
    const bars = Math.floor((musicEnd - st.firstBeatMs) / bar);
    return { bar, bars, first: st.firstBeatMs, total: st.durationMs };
  }, [st]);

  // Zones par défaut : début de l'intro, fin de l'outro.
  useEffect(() => {
    if (grid && !startBar) setStartBar({ intro: 0, outro: Math.max(0, grid.bars - loop) });
  }, [grid, startBar, loop]);

  const clampBar = (b: number) => (grid ? Math.max(0, Math.min(grid.bars - loop, Math.round(b))) : 0);
  const msOf = (bar: number) => (grid ? grid.first + bar * grid.bar : 0);
  const x = (ms: number) => (grid ? (ms / grid.total) * W : 0);

  // Dessin : forme d'onde, sections, mesures, zones de boucle.
  useEffect(() => {
    const c = canvas.current;
    if (!c || !grid || !startBar) return;
    const dpr = window.devicePixelRatio || 1;
    c.width = Math.round(W * dpr);
    c.height = Math.round(H * dpr);
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, W, H);
    const css = getComputedStyle(c);
    const col = (v: string, d: string) => css.getPropertyValue(v).trim() || d;
    // Zones de boucle (dessous).
    const zone = (p: Part, color: string) => {
      const a = x(msOf(startBar[p]));
      const b = x(msOf(startBar[p] + loop));
      ctx.fillStyle = color;
      ctx.globalAlpha = p === active ? 0.28 : 0.14;
      ctx.fillRect(a, 0, b - a, H - 10);
      ctx.globalAlpha = 1;
      ctx.fillStyle = color;
      ctx.fillRect(a, 0, 2, H - 10);
      ctx.fillRect(b - 2, 0, 2, H - 10);
    };
    if (plan.intro > 0 || active === "intro") zone("intro", col("--color-accent", "#4f46e5"));
    if (plan.outro > 0 || active === "outro") zone("outro", col("--section-break", "#14b8a6"));
    // Mesures (toutes les 8, plus marquées toutes les 32).
    for (let b = 0; b <= grid.bars; b += 8) {
      ctx.fillStyle = col("--color-border", "#ddd");
      ctx.fillRect(x(msOf(b)), 0, b % 32 === 0 ? 1.5 : 0.7, H - 10);
    }
    // Forme d'onde.
    const n = Math.floor(W / 2);
    ctx.fillStyle = col("--color-text-secondary", "#888");
    for (let i = 0; i < n; i++) {
      const v = peaks ? peaks[Math.floor((i / n) * peaks.length)] / 255 : 0.1;
      const bh = Math.max(1, v * (H - 16));
      ctx.fillRect(i * 2, (H - 10 - bh) / 2, 1.4, bh);
    }
    // Sections.
    for (const s of st?.sections ?? []) {
      ctx.fillStyle = col(`--section-${s.kind === "main" ? "intro" : s.kind}`, "#aaa");
      ctx.fillRect(x(s.startMs), H - 7, x(s.endMs) - x(s.startMs), 6);
    }
  }, [grid, peaks, startBar, loop, active, plan.intro, plan.outro, st]);

  const pick = (e: PointerEvent<HTMLCanvasElement>) => {
    if (!grid) return;
    const r = e.currentTarget.getBoundingClientRect();
    const ms = ((e.clientX - r.left) / r.width) * grid.total;
    // La zone se place pour que le point cliqué soit au milieu de la boucle.
    const bar = clampBar((ms - grid.first) / grid.bar - loop / 2);
    setStartBar((s) => (s ? { ...s, [active]: bar } : s));
  };

  const fullPlan = (): EditPlan | null =>
    startBar && grid
      ? {
          introBars: plan.intro,
          outroBars: plan.outro,
          loopBars: loop,
          introFromMs: msOf(startBar.intro),
          outroFromMs: msOf(startBar.outro),
          introDrums: plan.introDrums,
          outroDrums: plan.outroDrums,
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

  const listenLoop = (p: Part) =>
    run(`loop-${p}`, async () => {
      if (!startBar) return;
      await djeditLoopPreview(row.id, msOf(startBar[p]), loop, p === "intro" ? plan.introDrums : plan.outroDrums);
    });
  const listenEdit = (p: Part) =>
    run(`edit-${p}`, async () => {
      const fp = fullPlan();
      if (fp) await djeditPreview(row.id, fp, p);
    });
  const exportEdit = () =>
    run("export", async () => {
      const fp = fullPlan();
      if (!fp) return;
      playerCommand("stop");
      const r = await djeditExport(row.id, fp);
      onToast(t("prep.djeditDone", { name: r.fileName }), { label: t("remaster.open"), run: () => onOpenTrack(r.trackId) });
      onClose();
    });

  const clock = (ms: number) => {
    const s = ms / 1000;
    return `${Math.floor(s / 60)}:${(s % 60).toLocaleString(i18n.language, { minimumIntegerDigits: 2, minimumFractionDigits: 1, maximumFractionDigits: 1 })}`;
  };
  const options = [0, 8, 16, 32, 64].filter((n) => n % loop === 0);
  const extraMs = grid ? (plan.intro + plan.outro) * grid.bar : 0;
  const drumsBusy = busy?.startsWith("loop") && (busy === "loop-intro" ? plan.introDrums : plan.outroDrums);

  const partControls = (p: Part) => {
    const added = p === "intro" ? plan.intro : plan.outro;
    const drums = p === "intro" ? plan.introDrums : plan.outroDrums;
    return (
      <div className={`djedit-part${active === p ? " active" : ""}`} onClick={() => setActive(p)}>
        <div className="djedit-part-head">
          <span className={`djedit-swatch ${p}`} />
          <strong>{t(`prep.djedit.${p}`)}</strong>
          {startBar && grid && (
            <span className="muted small tabular">
              {t("prep.djedit.where", { from: startBar[p] + 1, to: startBar[p] + loop, start: clock(msOf(startBar[p])), end: clock(msOf(startBar[p] + loop)) })}
            </span>
          )}
        </div>
        <div className="folder-actions">
          <label className="chip-select">
            {t("prep.djedit.add")}
            <select value={added} onChange={(e) => setPlan({ ...plan, [p]: Number(e.target.value) })}>
              {options.map((n) => <option key={n} value={n}>{n ? `+ ${t("prep.bars", { count: n })}` : t("prep.none")}</option>)}
            </select>
          </label>
          <label className="checks" title={stemsReady ? undefined : t("prep.djedit.drumsNeedModel")}>
            <span>
              <input
                type="checkbox"
                disabled={!stemsReady}
                checked={drums}
                onChange={(e) => setPlan({ ...plan, [p === "intro" ? "introDrums" : "outroDrums"]: e.target.checked })}
              />{" "}
              {t("prep.djedit.drums")}
            </span>
          </label>
          <span className="spacer" />
          <button className="btn btn-small" disabled={busy != null || !startBar} onClick={(e) => { e.stopPropagation(); setActive(p); void listenLoop(p); }}>
            <Repeat size={14} aria-hidden /> {busy === `loop-${p}` ? (drums ? t("prep.djedit.preparingDrums") : t("prep.working")) : t("prep.djedit.listenLoop")}
          </button>
          <button className="btn btn-small" disabled={busy != null || added === 0} onClick={(e) => { e.stopPropagation(); void listenEdit(p); }}>
            <Play size={14} aria-hidden /> {busy === `edit-${p}` ? t("prep.working") : t(`prep.djedit.listenEdit.${p}`)}
          </button>
        </div>
      </div>
    );
  };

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
          <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
          <button className="btn btn-primary" disabled={busy != null || plan.intro + plan.outro === 0 || !grid} onClick={() => void exportEdit()}>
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
        <p className="text-warning small">
          <TriangleAlert size={14} aria-hidden /> {t("prep.gridUncertain")}
        </p>
      )}
      {grid && (
        <>
          <div className="folder-actions">
            <div className="segmented" role="group" aria-label={t("prep.djedit.zone")}>
              {(["intro", "outro"] as Part[]).map((p) => (
                <button key={p} aria-pressed={active === p} onClick={() => setActive(p)}>{t(`prep.djedit.${p}`)}</button>
              ))}
            </div>
            <span className="muted small">{t("prep.djedit.clickHint")}</span>
            <span className="spacer" />
            <label className="chip-select">
              {t("prep.loopBars")}
              <select
                value={loop}
                onChange={(e) => {
                  const l = Number(e.target.value);
                  setLoop(l);
                  setPlan((pl) => ({ ...pl, intro: pl.intro - (pl.intro % l), outro: pl.outro - (pl.outro % l) }));
                  setStartBar((s) => (s && grid ? { intro: Math.min(s.intro, grid.bars - l), outro: Math.min(s.outro, grid.bars - l) } : s));
                }}
              >
                {[4, 8, 16].map((n) => <option key={n} value={n}>{t("prep.bars", { count: n })}</option>)}
              </select>
            </label>
          </div>
          <canvas
            ref={canvas}
            className="djedit-wave"
            style={{ aspectRatio: `${W} / ${H}` }}
            role="slider"
            aria-label={t("prep.djedit.zone")}
            aria-valuenow={startBar ? startBar[active] + 1 : 1}
            onPointerDown={(e) => {
              dragging.current = true;
              e.currentTarget.setPointerCapture(e.pointerId);
              pick(e);
            }}
            onPointerMove={(e) => dragging.current && pick(e)}
            onPointerUp={() => (dragging.current = false)}
          />
          <div className="djedit-legend small muted">
            {[...new Set((st?.sections ?? []).map((s) => s.kind))].map((k) => (
              <span key={k}><span className="djedit-dot" style={{ background: SECTION_COLORS[k] }} /> {t(`prep.sections.${k}`)}</span>
            ))}
          </div>
          {partControls("intro")}
          {partControls("outro")}
          {!stemsReady && <p className="hint small">{t("prep.djedit.drumsNeedModel")}</p>}
          {drumsBusy && <p className="hint small">{t("prep.djedit.drumsSlow")}</p>}
          {plan.intro + plan.outro > 0 && <p className="small tabular">{t("prep.djeditLonger", { seconds: Math.round(extraMs / 1000) })}</p>}
          <p className="hint small">{t("prep.newFileHint")}</p>
        </>
      )}
    </Modal>
  );
}
