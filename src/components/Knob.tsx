import { useRef, type PointerEvent, type WheelEvent } from "react";
import { NumInput } from "./RemasterView";

/** Bouton rotatif (comme sur une console) : glisser vers le haut / le bas, molette, double-clic
 * pour revenir à la valeur par défaut ; la valeur reste modifiable au clavier en dessous. */
export function Knob(p: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  def: number;
  unit?: string;
  /** Échelle logarithmique (fréquences). */
  log?: boolean;
  disabled?: boolean;
  /** Variante compacte (Studio) : la valeur est affichée en texte, sans case de saisie. */
  compact?: boolean;
  /** Texte de la valeur (variante compacte). */
  display?: string;
  onChange: (v: number) => void;
}) {
  const drag = useRef<{ y: number; pos: number } | null>(null);
  const toPos = (v: number) => (p.log ? Math.log(v / p.min) / Math.log(p.max / p.min) : (v - p.min) / (p.max - p.min));
  const fromPos = (x: number) => {
    const c = Math.max(0, Math.min(1, x));
    const v = p.log ? p.min * (p.max / p.min) ** c : p.min + c * (p.max - p.min);
    const k = Math.round(v / p.step) * p.step;
    return Number(Math.max(p.min, Math.min(p.max, k)).toFixed(4));
  };
  const pos = Math.max(0, Math.min(1, toPos(p.value)));
  const a0 = (-135 * Math.PI) / 180;
  const ang = a0 + pos * ((270 * Math.PI) / 180);
  const r = 18;
  const pt = (a: number) => [24 + r * Math.sin(a), 24 - r * Math.cos(a)];
  const [sx, sy] = pt(a0);
  const [ex, ey] = pt(ang);
  const large = pos * 270 > 180 ? 1 : 0;
  const onDown = (e: PointerEvent<SVGSVGElement>) => {
    if (p.disabled) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { y: e.clientY, pos };
  };
  const onMove = (e: PointerEvent<SVGSVGElement>) => {
    if (!drag.current) return;
    // 160 px pour toute la course ; Maj : 10 fois plus fin.
    const d = ((drag.current.y - e.clientY) / 160) * (e.shiftKey ? 0.1 : 1);
    p.onChange(fromPos(drag.current.pos + d));
  };
  const onWheel = (e: WheelEvent<SVGSVGElement>) => {
    if (p.disabled) return;
    const dir = e.deltaY < 0 ? 1 : -1;
    p.onChange(p.log ? fromPos(pos + dir * 0.01) : Number(Math.max(p.min, Math.min(p.max, p.value + dir * p.step)).toFixed(4)));
  };
  return (
    <div className={`knob${p.compact ? " compact" : ""}${p.disabled ? " disabled" : ""}`} title={p.label}>
      <svg
        width={48}
        height={48}
        viewBox="0 0 48 48"
        role="slider"
        aria-label={p.label}
        aria-valuemin={p.min}
        aria-valuemax={p.max}
        aria-valuenow={p.value}
        tabIndex={p.disabled ? -1 : 0}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={() => (drag.current = null)}
        onDoubleClick={() => !p.disabled && p.onChange(p.def)}
        onWheel={onWheel}
        onKeyDown={(e) => {
          if (p.disabled) return;
          if (e.key === "ArrowUp" || e.key === "ArrowRight") p.onChange(p.log ? fromPos(pos + 0.01) : Math.min(p.max, p.value + p.step));
          else if (e.key === "ArrowDown" || e.key === "ArrowLeft") p.onChange(p.log ? fromPos(pos - 0.01) : Math.max(p.min, p.value - p.step));
          else return;
          e.preventDefault();
        }}
      >
        <circle cx={24} cy={24} r={r} className="knob-track" />
        <path d={`M ${sx} ${sy} A ${r} ${r} 0 ${large} 1 ${ex} ${ey}`} className="knob-value" />
        <circle cx={24} cy={24} r={12} className="knob-cap" />
        <line x1={24} y1={24} x2={24 + 10 * Math.sin(ang)} y2={24 - 10 * Math.cos(ang)} className="knob-needle" />
      </svg>
      <span className="knob-label">{p.label}</span>
      {p.compact ? (
        <span className="knob-display tabular">{p.display ?? `${p.value}${p.unit ? ` ${p.unit}` : ""}`}</span>
      ) : (
        <span className="knob-input">
          <NumInput label={p.label} value={p.value} min={p.min} max={p.max} step={p.step} disabled={p.disabled} onChange={p.onChange} />
          {p.unit && <span className="muted">{p.unit}</span>}
        </span>
      )}
    </div>
  );
}
