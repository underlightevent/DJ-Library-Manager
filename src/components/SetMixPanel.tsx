import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronLeft, ChevronRight, Play, RotateCcw, Square, X } from "lucide-react";
import { prepError } from "./PrepDialogs";
import { NumInput } from "./RemasterView";
import { onEvent } from "../core/library";
import { playerCommand, type PlayerState } from "../core/player";
import { formatKey } from "../core/format";
import { mixGet, mixPlan, mixPlay, mixSave, type MixOpts, type TransitionPlan } from "../core/prep";
import type { SetTrack } from "../core/djtools";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
const LENGTHS = [4, 8, 16, 32, 64];
const LEADS = [1, 4, 8];

/** Réglage d'un enchaînement du set (A → B) : calage automatique ou manuel, longueur,
 * tempos ; écoute immédiate, réglages enregistrés avec le set. */
export function SetMixPanel({
  setId,
  index,
  a,
  b,
  count,
  keyNotation,
  onNav,
  onClose,
}: {
  setId: number;
  index: number;
  a: SetTrack;
  b: SetTrack;
  count: number;
  keyNotation: "camelot" | "musical";
  onNav: (delta: number) => void;
  onClose: () => void;
  onToast: Toast;
}) {
  const { t, i18n } = useTranslation();
  const [opts, setOpts] = useState<MixOpts | null>(null);
  const [plan, setPlan] = useState<TransitionPlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);
  const playingRef = useRef(false);
  playingRef.current = playing;
  const nf = (v: number, d = 1) => v.toLocaleString(i18n.language, { maximumFractionDigits: d });

  useEffect(() => {
    setOpts(null);
    setPlan(null);
    void mixGet(setId, a.id, b.id).then(setOpts).catch(() => setOpts({}));
  }, [setId, a.id, b.id]);
  useEffect(
    () =>
      onEvent<PlayerState>("player:state", (s) => {
        if (!s.playing || s.external?.service !== "transition") setPlaying(false);
      }),
    [],
  );
  // Chaque changement : calage recalculé, enregistré ; l'écoute en cours reprend.
  useEffect(() => {
    if (!opts) return;
    const id = window.setTimeout(() => {
      void mixSave(setId, a.id, b.id, opts).catch(() => {});
      const go = playingRef.current ? mixPlay(a.id, b.id, opts) : mixPlan(a.id, b.id, opts);
      void go
        .then((p) => {
          setPlan(p);
          setError(null);
        })
        .catch((e: unknown) => {
          setError(prepError(t, e));
          setPlan(null);
        });
    }, 250);
    return () => window.clearTimeout(id);
  }, [opts]); // eslint-disable-line react-hooks/exhaustive-deps

  const play = async () => {
    if (!opts) return;
    try {
      setPlan(await mixPlay(a.id, b.id, opts));
      setPlaying(true);
      setError(null);
    } catch (e) {
      setError(prepError(t, e));
    }
  };
  const stop = () => {
    playerCommand("stop");
    setPlaying(false);
  };
  const set = (patch: Partial<MixOpts>) => setOpts((o) => ({ ...(o ?? {}), ...patch }));
  /** Passage en calage manuel : on part du calage automatique actuel. */
  const manual = (patch: Partial<MixOpts>) => set({ mixBar: plan?.mixBar ?? 0, bBar: plan?.bBar ?? 0, ...patch });
  const isManual = opts?.mixBar != null || opts?.bBar != null || (opts?.nudgeMs ?? 0) !== 0;
  const pct = (s: number | undefined) => (s == null ? "" : `${s >= 1 ? "+" : ""}${nf((s - 1) * 100, 1)} %`);
  const label = (x: SetTrack) => `${x.artist ? `${x.artist} – ` : ""}${x.title ?? ""}`;
  const bars = opts?.bars || 16;
  const lead = opts?.leadBars || 8;
  const mixBar = opts?.mixBar ?? plan?.mixBar ?? 0;
  const bBar = opts?.bBar ?? plan?.bBar ?? 0;

  return (
    <section className="mix-panel" aria-label={t("mix.title")}>
      <header className="mix-head">
        <button className="icon-btn" disabled={index <= 1} onClick={() => onNav(-1)} aria-label={t("mix.prev")} title={t("mix.prev")}><ChevronLeft size={16} aria-hidden /></button>
        <div className="mix-pair">
          <span className="small muted">{t("mix.title")} {index} → {index + 1} / {count}</span>
          <strong>{label(a)} <span className="muted small">({a.bpm ? nf(a.bpm) : "?"} BPM · {formatKey(a.key, keyNotation)})</span></strong>
          <strong>→ {label(b)} <span className="muted small">({b.bpm ? nf(b.bpm) : "?"} BPM · {formatKey(b.key, keyNotation)})</span></strong>
        </div>
        <button className="icon-btn" disabled={index >= count - 1} onClick={() => onNav(1)} aria-label={t("mix.next")} title={t("mix.next")}><ChevronRight size={16} aria-hidden /></button>
        <span className="spacer" />
        <button className={`btn ${playing ? "" : "btn-primary"}`} disabled={!opts} onClick={() => (playing ? stop() : void play())}>
          {playing ? <Square size={14} aria-hidden /> : <Play size={14} aria-hidden />} {playing ? t("mix.stop") : t("mix.play")}
        </button>
        <button className="icon-btn" onClick={() => { stop(); onClose(); }} aria-label={t("common.close")} title={t("common.close")}><X size={16} aria-hidden /></button>
      </header>
      {error && <p className="text-error small">{error}</p>}
      {opts && (
        <div className="mix-grid">
          <div className="dje-group">
            <span className="dje-cap">{t("mix.align")}</span>
            <div className="segmented">
              <button aria-pressed={!isManual} onClick={() => set({ mixBar: undefined, bBar: undefined, nudgeMs: 0 })}>{t("mix.auto")}</button>
              <button aria-pressed={isManual} onClick={() => !isManual && manual({})}>{t("mix.manual")}</button>
            </div>
          </div>
          <div className="dje-group">
            <span className="dje-cap" title={t("mix.mixBarHint")}>{t("mix.mixBar")}</span>
            <div className="dje-row">
              <button className="btn btn-small" onClick={() => manual({ mixBar: Math.max(0, mixBar - 4) })}>−4</button>
              <button className="btn btn-small" onClick={() => manual({ mixBar: Math.max(0, mixBar - 1) })}>−1</button>
              <NumInput label={t("mix.mixBar")} value={mixBar + 1} min={1} max={9999} step={1} onChange={(v) => manual({ mixBar: Math.max(0, Math.round(v) - 1) })} />
              <button className="btn btn-small" onClick={() => manual({ mixBar: mixBar + 1 })}>+1</button>
              <button className="btn btn-small" onClick={() => manual({ mixBar: mixBar + 4 })}>+4</button>
            </div>
          </div>
          <div className="dje-group">
            <span className="dje-cap" title={t("mix.bBarHint")}>{t("mix.bBar")}</span>
            <div className="dje-row">
              <button className="btn btn-small" onClick={() => manual({ bBar: Math.max(0, bBar - 4) })}>−4</button>
              <button className="btn btn-small" onClick={() => manual({ bBar: Math.max(0, bBar - 1) })}>−1</button>
              <NumInput label={t("mix.bBar")} value={bBar + 1} min={1} max={9999} step={1} onChange={(v) => manual({ bBar: Math.max(0, Math.round(v) - 1) })} />
              <button className="btn btn-small" onClick={() => manual({ bBar: bBar + 1 })}>+1</button>
              <button className="btn btn-small" onClick={() => manual({ bBar: bBar + 4 })}>+4</button>
            </div>
          </div>
          <div className="dje-group">
            <span className="dje-cap" title={t("mix.nudgeHint")}>{t("mix.nudge")}</span>
            <div className="dje-row">
              <button className="btn btn-small" onClick={() => manual({ nudgeMs: (opts.nudgeMs ?? 0) - 10 })}>−10</button>
              <input type="range" min={-250} max={250} step={1} value={opts.nudgeMs ?? 0} onChange={(e) => manual({ nudgeMs: Number(e.target.value) })} aria-label={t("mix.nudge")} />
              <button className="btn btn-small" onClick={() => manual({ nudgeMs: (opts.nudgeMs ?? 0) + 10 })}>+10</button>
              <span className="small tabular">{nf(opts.nudgeMs ?? 0, 0)} ms</span>
            </div>
          </div>
          <div className="dje-group">
            <span className="dje-cap">{t("mix.length")}</span>
            <div className="segmented">
              {LENGTHS.map((n) => (
                <button key={n} aria-pressed={bars === n} onClick={() => set({ bars: n })}>{n}</button>
              ))}
            </div>
          </div>
          <div className="dje-group">
            <span className="dje-cap" title={t("mix.mixBpmHint")}>{t("mix.mixBpm")}</span>
            <div className="dje-row">
              <NumInput label={t("mix.mixBpm")} value={opts.mixBpm ?? plan?.mixBpm ?? a.bpm ?? 120} min={60} max={200} step={0.1} onChange={(v) => set({ mixBpm: v })} />
              {a.bpm && <button className="btn btn-small" onClick={() => set({ mixBpm: undefined })}>= A ({nf(a.bpm)})</button>}
              {b.bpm && <button className="btn btn-small" onClick={() => set({ mixBpm: b.bpm ?? undefined })}>= B ({nf(b.bpm)})</button>}
            </div>
          </div>
          <div className="dje-group">
            <span className="dje-cap" title={t("mix.afterBpmHint")}>{t("mix.afterBpm")}</span>
            <div className="dje-row">
              <NumInput label={t("mix.afterBpm")} value={opts.afterBpm ?? plan?.afterBpm ?? opts.mixBpm ?? a.bpm ?? 120} min={60} max={200} step={0.1} onChange={(v) => set({ afterBpm: v })} />
              <button className="btn btn-small" onClick={() => set({ afterBpm: undefined })}>{t("mix.sameAsMix")}</button>
              {b.bpm && <button className="btn btn-small" onClick={() => set({ afterBpm: b.bpm ?? undefined })}>= B ({nf(b.bpm)})</button>}
            </div>
          </div>
          <div className="dje-group">
            <span className="dje-cap">{t("mix.lead")}</span>
            <div className="segmented">
              {LEADS.map((n) => (
                <button key={n} aria-pressed={lead === n} onClick={() => set({ leadBars: n })}>{n}</button>
              ))}
            </div>
          </div>
          <div className="dje-group">
            <span className="dje-cap" title={t("mix.bassSwapHint")}>{t("mix.bassSwapCap")}</span>
            <label className="check-row" title={t("mix.bassSwapHint")}>
              <input type="checkbox" checked={!!opts.bassSwap} onChange={(e) => set({ bassSwap: e.target.checked || undefined })} /> {t("mix.bassSwap")}
            </label>
          </div>
          <div className="dje-group">
            <span className="dje-cap">&nbsp;</span>
            <button className="btn btn-small" onClick={() => setOpts({})} title={t("mix.resetHint")}>
              <RotateCcw size={14} aria-hidden /> {t("mix.reset")}
            </button>
          </div>
        </div>
      )}
      {plan && (
        <p className="small muted tabular">
          {t("mix.summary", { a: pct(plan.aSpeed), b: pct(plan.bSpeed), after: pct(plan.bAfterSpeed), bpm: nf(plan.mixBpm ?? 0), bars: plan.bars })}
        </p>
      )}
    </section>
  );
}
