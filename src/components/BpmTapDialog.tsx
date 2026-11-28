import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { RotateCcw, Save } from "lucide-react";
import { Modal } from "./Modal";
import type { TrackRow } from "../core/library";

/** Au-delà de cette pause, un nouveau tap recommence la mesure. */
const RESET_MS = 2500;
/** Nombre de derniers intervalles pris en compte (moyenne glissante). */
const WINDOW = 16;

/** BPM moyen d'une suite de taps (ms) ; null tant qu'il y en a moins de deux. */
export function bpmFromTaps(taps: number[]): number | null {
  if (taps.length < 2) return null;
  const last = taps.slice(-(WINDOW + 1));
  const span = last[last.length - 1] - last[0];
  return span > 0 ? (60_000 * (last.length - 1)) / span : null;
}

/** Régularité des taps (0 à 100 %) : 100 = intervalles identiques. */
function steadiness(taps: number[]): number | null {
  if (taps.length < 4) return null;
  const last = taps.slice(-(WINDOW + 1));
  const iv = last.slice(1).map((t, i) => t - last[i]);
  const mean = iv.reduce((a, b) => a + b, 0) / iv.length;
  const sd = Math.sqrt(iv.reduce((a, b) => a + (b - mean) ** 2, 0) / iv.length);
  return Math.max(0, Math.round(100 - (sd / mean) * 400));
}

/** Outil BPM : taper en rythme sur un gros bouton (ou une touche), BPM en direct, puis
 * l'enregistrer dans le morceau en lecture. */
export function BpmTapDialog({ track, onClose, onSave }: { track: TrackRow | null; onClose: () => void; onSave: (bpm: number) => Promise<void> }) {
  const { t, i18n } = useTranslation();
  const [taps, setTaps] = useState<number[]>([]);
  const [factor, setFactor] = useState(1);
  const [round, setRound] = useState(true);
  const [flash, setFlash] = useState(false);
  const [saving, setSaving] = useState(false);
  const button = useRef<HTMLButtonElement>(null);

  const tap = useCallback(() => {
    const now = performance.now();
    setTaps((ts) => (ts.length && now - ts[ts.length - 1] > RESET_MS ? [now] : [...ts, now].slice(-64)));
    setFactor(1);
    setFlash(true);
    window.setTimeout(() => setFlash(false), 90);
  }, []);

  // Clavier : Espace, Entrée ou T tapent (sauf dans un champ).
  useEffect(() => {
    button.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (el && ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName)) return;
      if (e.key === " " || e.key === "Enter" || e.key.toLowerCase() === "t") {
        if (e.repeat) return;
        e.preventDefault();
        e.stopImmediatePropagation();
        tap();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [tap]);

  const raw = bpmFromTaps(taps);
  const bpm = raw != null ? raw * factor : null;
  const shown = bpm != null ? (round ? Math.round(bpm) : Math.round(bpm * 10) / 10) : null;
  const steady = steadiness(taps);
  const nf = (v: number) => v.toLocaleString(i18n.language, { maximumFractionDigits: round ? 0 : 1, minimumFractionDigits: round ? 0 : 1 });
  const title = track ? `${track.mainArtist ? `${track.mainArtist} – ` : ""}${track.title ?? track.fileName}` : null;

  return (
    <Modal
      title={t("bpmTap.title")}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>{t("common.close")}</button>
          <button
            className="btn btn-primary"
            disabled={!track || shown == null || saving || taps.length < 4}
            onClick={async () => {
              if (shown == null) return;
              setSaving(true);
              try {
                await onSave(shown);
                onClose();
              } finally {
                setSaving(false);
              }
            }}
          >
            <Save size={16} aria-hidden /> {t("bpmTap.save")}
          </button>
        </>
      }
    >
      {title ? (
        <p className="small">
          {t("bpmTap.track")} <strong>{title}</strong>
          {track?.bpm ? <span className="muted"> · {t("bpmTap.current", { bpm: nf(track.bpm) })}</span> : <span className="muted"> · {t("bpmTap.noBpm")}</span>}
        </p>
      ) : (
        <p className="text-warning small">{t("bpmTap.noTrack")}</p>
      )}
      <div className="bpm-tap">
        <div className="bpm-value tabular" aria-live="polite">
          {shown != null ? nf(shown) : "—"}
          <span className="bpm-unit">BPM</span>
        </div>
        <button ref={button} className={`bpm-button${flash ? " flash" : ""}`} onPointerDown={(e) => { e.preventDefault(); tap(); }}>
          {t("bpmTap.tap")}
        </button>
        <p className="muted small tabular">
          {t("bpmTap.count", { count: taps.length })}
          {steady != null && ` · ${t("bpmTap.steady", { value: steady })}`}
        </p>
      </div>
      <div className="folder-actions bpm-tools">
        <button className="btn btn-small" disabled={bpm == null} onClick={() => setFactor((f) => f / 2)}>÷ 2</button>
        <button className="btn btn-small" disabled={bpm == null} onClick={() => setFactor((f) => f * 2)}>× 2</button>
        <label className="checks">
          <span><input type="checkbox" checked={round} onChange={(e) => setRound(e.target.checked)} /> {t("bpmTap.round")}</span>
        </label>
        <span className="spacer" />
        <button className="btn btn-small" onClick={() => { setTaps([]); setFactor(1); }}>
          <RotateCcw size={14} aria-hidden /> {t("bpmTap.reset")}
        </button>
      </div>
      <p className="hint small">{t("bpmTap.hint")}</p>
    </Modal>
  );
}
