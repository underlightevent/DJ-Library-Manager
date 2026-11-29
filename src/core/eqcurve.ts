/** Courbe de l'égaliseur du Remaster, calculée comme le cœur (filtres de R. Bristow-Johnson),
 * pour l'afficher en direct sur le spectre. */
import type { Band } from "./remaster";

const FS = 44_100;

type Coef = [number, number, number, number, number, number];

function bandCoef(b: Band): Coef {
  const a = 10 ** (b.gainDb / 40);
  const w = (2 * Math.PI * Math.min(b.freq, FS * 0.45)) / FS;
  const c = Math.cos(w);
  const s = Math.sin(w);
  if (b.kind === "peak") {
    const alpha = s / (2 * b.q);
    return [1 + alpha * a, -2 * c, 1 - alpha * a, 1 + alpha / a, -2 * c, 1 - alpha / a];
  }
  const alpha = (s / 2) * Math.SQRT2;
  const sq = 2 * Math.sqrt(a) * alpha;
  if (b.kind === "lowShelf") {
    return [
      a * (a + 1 - (a - 1) * c + sq),
      2 * a * (a - 1 - (a + 1) * c),
      a * (a + 1 - (a - 1) * c - sq),
      a + 1 + (a - 1) * c + sq,
      -2 * (a - 1 + (a + 1) * c),
      a + 1 + (a - 1) * c - sq,
    ];
  }
  return [
    a * (a + 1 + (a - 1) * c + sq),
    -2 * a * (a - 1 + (a + 1) * c),
    a * (a + 1 + (a - 1) * c - sq),
    a + 1 - (a - 1) * c + sq,
    2 * (a - 1 - (a + 1) * c),
    a + 1 - (a - 1) * c - sq,
  ];
}

function highpassCoef(f: number): Coef {
  const w = (2 * Math.PI * f) / FS;
  const c = Math.cos(w);
  const s = Math.sin(w);
  const alpha = s / (2 * Math.SQRT1_2);
  return [(1 + c) / 2, -(1 + c), (1 + c) / 2, 1 + alpha, -2 * c, 1 - alpha];
}

/** Gain (dB) d'un filtre à la fréquence `f`. */
function respDb([b0, b1, b2, a0, a1, a2]: Coef, f: number): number {
  const w = (2 * Math.PI * f) / FS;
  const c1 = Math.cos(w);
  const s1 = Math.sin(w);
  const c2 = Math.cos(2 * w);
  const s2 = Math.sin(2 * w);
  const nr = b0 + b1 * c1 + b2 * c2;
  const ni = -(b1 * s1 + b2 * s2);
  const dr = a0 + a1 * c1 + a2 * c2;
  const di = -(a1 * s1 + a2 * s2);
  return 10 * Math.log10((nr * nr + ni * ni) / (dr * dr + di * di) || 1e-12);
}

/** Courbe totale (dB) aux fréquences `freqs` : bandes (si actives) et coupe des infra-graves. */
export function eqCurve(bands: Band[], eqOn: boolean, highpassHz: number, freqs: number[]): number[] {
  const coefs = eqOn ? bands.map(bandCoef) : [];
  const hp = highpassHz > 0 ? [highpassCoef(highpassHz), highpassCoef(highpassHz)] : [];
  return freqs.map((f) => coefs.reduce((a, c) => a + respDb(c, f), 0) + hp.reduce((a, c) => a + respDb(c, f), 0));
}

/** Six points par défaut (comme le cœur). */
export const SIX_BANDS: Band[] = [
  { kind: "lowShelf", freq: 80, gainDb: 0, q: 0.7 },
  { kind: "peak", freq: 220, gainDb: 0, q: 1 },
  { kind: "peak", freq: 700, gainDb: 0, q: 1 },
  { kind: "peak", freq: 2000, gainDb: 0, q: 1 },
  { kind: "peak", freq: 4500, gainDb: 0, q: 1 },
  { kind: "highShelf", freq: 11000, gainDb: 0, q: 0.7 },
];

/** Réglages enregistrés avec une autre organisation des bandes (anciennes versions : 5 points)
 * ramenés à 6 points : chaque point reprend le gain de la bande ancienne la plus proche. */
export function toSixBands(bands: Band[]): Band[] {
  if (bands.length === 6) return bands;
  return SIX_BANDS.map((d) => {
    const near = bands.reduce<Band | null>((best, b) => (!best || Math.abs(Math.log(b.freq / d.freq)) < Math.abs(Math.log(best.freq / d.freq)) ? b : best), null);
    return near && Math.abs(Math.log(near.freq / d.freq)) < 0.8 ? { ...d, gainDb: near.gainDb } : d;
  });
}
