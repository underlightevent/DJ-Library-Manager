/**
 * Apparence choisie par l'utilisateur (cahier des charges, « Design et langues ») : couleurs et
 * taille du texte. Les couleurs remplacent les jetons de `tokens.css` sur la page ; tout ce qui en
 * dépend (survol, bordures, texte posé sur l'accent) est recalculé pour rester lisible.
 */
import { inTauri } from "./api";
import type { ResolvedTheme } from "./theme";

/** Couleurs d'un thème modifiables (l'accent est commun aux deux thèmes). */
export interface Surfaces {
  bg?: string;
  surface?: string;
  text?: string;
}
export interface Colors {
  accent?: string;
  light?: Surfaces;
  dark?: Surfaces;
}

/** Couleurs d'origine (mêmes valeurs que `tokens.css`). */
export const DEFAULTS: Record<ResolvedTheme, Required<Surfaces> & { accent: string }> = {
  light: { bg: "#fafaf9", surface: "#ffffff", text: "#1c1917", accent: "#4f46e5" },
  dark: { bg: "#0c0a09", surface: "#1c1917", text: "#fafaf9", accent: "#818cf8" },
};

/** Les huit couleurs d'accent proposées (nom : `settings.accents.<id>`). */
export const ACCENTS = [
  { id: "indigo", color: "#4f46e5" },
  { id: "blue", color: "#2563eb" },
  { id: "teal", color: "#0f766e" },
  { id: "green", color: "#15803d" },
  { id: "orange", color: "#c2410c" },
  { id: "red", color: "#dc2626" },
  { id: "pink", color: "#be185d" },
  { id: "purple", color: "#7e22ce" },
] as const;

export const TEXT_SCALES = ["90", "100", "110", "120", "130"] as const;

const HEX = /^#[0-9a-f]{6}$/i;
const rgb = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
const hex = (v: number[]) => `#${v.map((x) => Math.round(Math.max(0, Math.min(255, x))).toString(16).padStart(2, "0")).join("")}`;

/** `a` et `b` mélangés (`part` de `a`, de 0 à 1). */
export function mix(a: string, b: string, part: number): string {
  const [x, y] = [rgb(a), rgb(b)];
  return hex(x.map((v, i) => v * part + y[i] * (1 - part)));
}

function luminance(c: string): number {
  const [r, g, b] = rgb(c).map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** Contraste entre deux couleurs (WCAG, de 1 à 21). */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** Contraste minimal d'un texte lisible (WCAG AA). */
export const READABLE = 4.5;

/** Accent rendu lisible sur `surface` : éclairci ou foncé par petits pas, seulement si besoin. */
export function readableAccent(accent: string, surface: string): string {
  const toward = luminance(surface) > 0.4 ? "#000000" : "#ffffff";
  let c = accent;
  for (let i = 0; i < 20 && contrast(c, surface) < READABLE; i++) c = mix(c, toward, 0.9);
  return c;
}

export function parseColors(json: string | undefined): Colors {
  let raw: unknown;
  try {
    raw = JSON.parse(json || "{}");
  } catch {
    return {};
  }
  if (!raw || typeof raw !== "object") return {};
  const r = raw as Record<string, unknown>;
  const col = (v: unknown) => (typeof v === "string" && HEX.test(v) ? v.toLowerCase() : undefined);
  const side = (v: unknown): Surfaces | undefined => {
    if (!v || typeof v !== "object") return undefined;
    const s = v as Record<string, unknown>;
    return { bg: col(s.bg), surface: col(s.surface), text: col(s.text) };
  };
  return { accent: col(r.accent), light: side(r.light), dark: side(r.dark) };
}

/** Couleurs réellement affichées dans un thème. */
export function effective(colors: Colors, theme: ResolvedTheme) {
  const d = DEFAULTS[theme];
  const s = colors[theme] ?? {};
  const surface = s.surface ?? d.surface;
  return { bg: s.bg ?? d.bg, surface, text: s.text ?? d.text, accent: colors.accent ? readableAccent(colors.accent, surface) : d.accent };
}

/** Variables CSS à remplacer ; vide : couleurs d'origine. */
export function cssVars(colors: Colors, theme: ResolvedTheme): Record<string, string> {
  const s = colors[theme] ?? {};
  const own = !!(s.bg || s.surface || s.text);
  if (!own && !colors.accent) return {};
  const e = effective(colors, theme);
  const out: Record<string, string> = {};
  if (own) {
    out["--color-bg"] = e.bg;
    out["--color-surface"] = e.surface;
    out["--color-text"] = e.text;
    out["--color-text-secondary"] = mix(e.text, e.surface, 0.68);
    out["--color-surface-hover"] = mix(e.text, e.surface, 0.06);
    out["--color-border"] = mix(e.text, e.surface, 0.14);
  }
  if (colors.accent || s.surface) {
    out["--color-accent"] = e.accent;
    out["--color-focus"] = e.accent;
    out["--color-accent-soft"] = mix(e.accent, e.surface, theme === "dark" ? 0.2 : 0.1);
    out["--color-on-accent"] = contrast("#ffffff", e.accent) >= contrast("#0c0a09", e.accent) ? "#ffffff" : "#0c0a09";
  }
  return out;
}

/** Choix qui rendraient le texte difficile à lire. */
export function contrastProblems(colors: Colors, theme: ResolvedTheme): ("bg" | "surface")[] {
  const e = effective(colors, theme);
  return (["bg", "surface"] as const).filter((k) => contrast(e.text, e[k]) < READABLE);
}

const VARS = ["--color-bg", "--color-surface", "--color-text", "--color-text-secondary", "--color-surface-hover", "--color-border", "--color-accent", "--color-focus", "--color-accent-soft", "--color-on-accent"];

export function applyColors(colors: Colors, theme: ResolvedTheme) {
  const vars = cssVars(colors, theme);
  for (const v of VARS) {
    if (vars[v]) document.documentElement.style.setProperty(v, vars[v]);
    else document.documentElement.style.removeProperty(v);
  }
}

/** Taille du texte : agrandissement de toute l'interface par le moteur d'affichage, pour que les
 * icônes, les lignes et les espacements suivent le texte. */
export async function applyTextScale(percent: string) {
  const f = Number(percent) / 100;
  if (!inTauri || !(f >= 0.9 && f <= 1.3)) return;
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  await getCurrentWebview().setZoom(f);
}
