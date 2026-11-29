import { useEffect, useMemo, useRef, useState, type PointerEvent, type WheelEvent } from "react";
import { useTranslation } from "react-i18next";
import { isCoreError } from "../core/api";
import { eqCurve } from "../core/eqcurve";
import { remasterSpectrum, type Band, type Compare, type RemasterSettings } from "../core/remaster";

const F_MIN = 20;
const F_MAX = 20_000;
const DB = 15; // échelle de l'égaliseur : ±15 dB
const PAD = { l: 34, r: 34, t: 14, b: 22 };
const TICKS = [30, 50, 100, 200, 500, 1000, 2000, 5000, 10_000];
const COLORS = ["#ef4444", "#f59e0b", "#22c55e", "#06b6d4", "#6366f1", "#d946ef"];

/** Mesures avant / après pour le spectre, recalculées 0,4 s après chaque changement. */
export function useCompare(id: number | null, settings: RemasterSettings) {
  const { t } = useTranslation();
  const [data, setData] = useState<Compare | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const seq = useRef(0);
  const key = JSON.stringify(settings);
  useEffect(() => setData(null), [id]);
  useEffect(() => {
    if (id == null) return;
    const n = ++seq.current;
    const timer = window.setTimeout(() => {
      setBusy(true);
      remasterSpectrum(id, JSON.parse(key) as RemasterSettings)
        .then((c) => {
          if (n !== seq.current) return;
          setData(c);
          setError(null);
        })
        .catch((e) => n === seq.current && setError(isCoreError(e) ? t(`errors.${e.code}`, { defaultValue: e.detail }) : t("errors.internal")))
        .finally(() => n === seq.current && setBusy(false));
    }, 400);
    return () => window.clearTimeout(timer);
  }, [id, key, t]);
  return { data, busy, error };
}

/** Égaliseur sur le spectre : l'original en gris, le résultat en couleur, la courbe
 * d'égalisation et 6 points à déplacer (fréquence à l'horizontale, gain à la verticale ;
 * molette : largeur de la cloche ; double-clic : remise à zéro). */
export function EqGraph({
  settings,
  data,
  busy,
  selected,
  onSelect,
  onBands,
}: {
  settings: RemasterSettings;
  data: Compare | null;
  busy: boolean;
  selected: number | null;
  onSelect: (i: number | null) => void;
  onBands: (bands: Band[]) => void;
}) {
  const { t, i18n } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  const [W, setW] = useState(900);
  const H = 300;
  const drag = useRef<number | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setW(Math.max(360, Math.round(el.clientWidth))));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const x = (f: number) => PAD.l + (Math.log(f / F_MIN) / Math.log(F_MAX / F_MIN)) * (W - PAD.l - PAD.r);
  const fAt = (px: number) => F_MIN * (F_MAX / F_MIN) ** ((px - PAD.l) / (W - PAD.l - PAD.r));
  const y = (db: number) => PAD.t + ((DB - Math.max(-DB, Math.min(DB, db))) / (2 * DB)) * (H - PAD.t - PAD.b);
  const dbAt = (py: number) => DB - ((py - PAD.t) / (H - PAD.t - PAD.b)) * 2 * DB;

  // Spectres (dB) placés sur la hauteur du graphique : le haut du spectre vers +9 dB.
  const spec = useMemo(() => {
    if (!data) return null;
    const shift = data.after.lufs - data.before.lufs;
    const before = data.before.bands.map((v) => v + shift);
    const after = data.after.bands;
    const top = Math.max(...before, ...after);
    const sy = (v: number) => y(((v - top) / 60) * (2 * DB) + DB * 0.6);
    const line = (v: number[]) => v.map((d, i) => `${i ? "L" : "M"}${x(data.freqs[i]).toFixed(1)},${sy(d).toFixed(1)}`).join(" ");
    const area = (v: number[]) => `${line(v)} L${x(data.freqs[data.freqs.length - 1])},${H - PAD.b} L${x(data.freqs[0])},${H - PAD.b} Z`;
    return { before: area(before), after: line(after) };
  }, [data, W]); // eslint-disable-line react-hooks/exhaustive-deps

  const freqs = useMemo(() => Array.from({ length: 220 }, (_, i) => F_MIN * (F_MAX / F_MIN) ** (i / 219)), []);
  const curve = useMemo(() => eqCurve(settings.bands, settings.eqOn, settings.highpassHz, freqs), [settings.bands, settings.eqOn, settings.highpassHz, freqs]);
  const curvePath = curve.map((d, i) => `${i ? "L" : "M"}${x(freqs[i]).toFixed(1)},${y(d).toFixed(1)}`).join(" ");
  const fill = `${curvePath} L${x(F_MAX)},${y(0)} L${x(F_MIN)},${y(0)} Z`;

  const setBand = (i: number, patch: Partial<Band>) => onBands(settings.bands.map((b, k) => (k === i ? { ...b, ...patch } : b)));
  const pointer = (e: PointerEvent<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    return { px: ((e.clientX - r.left) / r.width) * W, py: ((e.clientY - r.top) / r.height) * H };
  };
  const nearest = (px: number, py: number) => {
    let best: number | null = null;
    let bd = 18 * 18;
    settings.bands.forEach((b, i) => {
      const d = (x(b.freq) - px) ** 2 + (y(b.gainDb) - py) ** 2;
      if (d < bd) {
        bd = d;
        best = i;
      }
    });
    return best;
  };
  const onDown = (e: PointerEvent<SVGSVGElement>) => {
    if (!settings.eqOn) return;
    const { px, py } = pointer(e);
    const i = nearest(px, py);
    onSelect(i);
    if (i != null) {
      e.currentTarget.setPointerCapture(e.pointerId);
      drag.current = i;
    }
  };
  const onMove = (e: PointerEvent<SVGSVGElement>) => {
    const { px, py } = pointer(e);
    if (drag.current == null) {
      setHover(nearest(px, py));
      return;
    }
    const f = Math.round(Math.max(20, Math.min(20_000, fAt(px))));
    const g = Math.round(Math.max(-12, Math.min(12, dbAt(py))) * 10) / 10;
    setBand(drag.current, { freq: f, gainDb: g });
  };
  const onWheel = (e: WheelEvent<SVGSVGElement>) => {
    const i = selected ?? hover;
    if (i == null || !settings.eqOn) return;
    const b = settings.bands[i];
    if (b.kind !== "peak") return;
    const q = Math.max(0.2, Math.min(8, b.q * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
    setBand(i, { q: Math.round(q * 100) / 100 });
  };
  const fLabel = (f: number) => (f >= 1000 ? `${(f / 1000).toLocaleString(i18n.language, { maximumFractionDigits: 1 })} k` : `${Math.round(f)}`);

  return (
    <div className={`eq-graph${settings.eqOn ? "" : " off"}`} ref={box}>
      <svg
        width={W}
        height={H}
        viewBox={`0 0 ${W} ${H}`}
        role="application"
        aria-label={t("remaster.eqGraph")}
        style={{ cursor: hover != null || drag.current != null ? "grab" : "default" }}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={() => (drag.current = null)}
        onPointerLeave={() => setHover(null)}
        onWheel={onWheel}
        onDoubleClick={() => selected != null && setBand(selected, { gainDb: 0 })}
      >
        {/* Grille */}
        {[-12, -6, 0, 6, 12].map((d) => (
          <g key={d}>
            <line x1={PAD.l} x2={W - PAD.r} y1={y(d)} y2={y(d)} className={d === 0 ? "eq-zero" : "eq-grid"} />
            <text x={W - PAD.r + 4} y={y(d) + 3} className="eq-label">{d > 0 ? `+${d}` : d}</text>
          </g>
        ))}
        {TICKS.map((f) => (
          <g key={f}>
            <line x1={x(f)} x2={x(f)} y1={PAD.t} y2={H - PAD.b} className="eq-grid" />
            <text x={x(f)} y={H - 6} className="eq-label" textAnchor="middle">{fLabel(f)}</text>
          </g>
        ))}
        {/* Spectres */}
        {spec && <path d={spec.before} className="eq-spec-before" />}
        {spec && <path d={spec.after} className="eq-spec-after" />}
        {/* Courbe d'égalisation */}
        <path d={fill} className="eq-fill" />
        <path d={curvePath} className="eq-curve" />
        {settings.highpassHz > 0 && <line x1={x(settings.highpassHz)} x2={x(settings.highpassHz)} y1={PAD.t} y2={H - PAD.b} className="eq-hp" />}
        {/* Points */}
        {settings.bands.map((b, i) => (
          <g key={i} className={`eq-node${selected === i ? " selected" : ""}${hover === i ? " hover" : ""}`}>
            <circle cx={x(b.freq)} cy={y(b.gainDb)} r={selected === i ? 11 : 9} fill={COLORS[i % COLORS.length]} />
            <text x={x(b.freq)} y={y(b.gainDb) + 4} textAnchor="middle" className="eq-node-num">{i + 1}</text>
          </g>
        ))}
      </svg>
      <div className="eq-legend small muted">
        <span><span className="rm-key before" /> {t("remaster.original")}</span>
        <span><span className="rm-key after" /> {t("remaster.result")}</span>
        <span><span className="eq-key" /> {t("remaster.eqCurve")}</span>
        {busy && <span>{t("remaster.computing")}</span>}
        <span className="spacer" />
        <span>{t("remaster.eqHelp")}</span>
      </div>
    </div>
  );
}

export const EQ_COLORS = COLORS;
