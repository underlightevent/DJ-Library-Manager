import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ACCENTS, DEFAULTS, READABLE, contrast, contrastProblems, cssVars, effective, parseColors, readableAccent } from "./appearance";
import { splitArtists, withArtist } from "./artists";

const tokens = readFileSync("src/styles/tokens.css", "utf8");
const [lightCss, darkCss] = tokens.split(":root[data-theme=\"dark\"] {");

describe("couleurs personnalisées", () => {
  it("les couleurs d'origine sont celles de tokens.css", () => {
    for (const [css, d] of [[lightCss, DEFAULTS.light], [darkCss, DEFAULTS.dark]] as const) {
      expect(css).toContain(`--color-bg: ${d.bg};`);
      expect(css).toContain(`--color-surface: ${d.surface};`);
      expect(css).toContain(`--color-text: ${d.text};`);
      expect(css).toContain(`--color-accent: ${d.accent};`);
    }
  });
  it("sans choix, rien n'est remplacé", () => {
    expect(cssVars({}, "light")).toEqual({});
    expect(contrastProblems({}, "light")).toEqual([]);
    expect(contrastProblems({}, "dark")).toEqual([]);
  });
  it("les huit accents restent lisibles dans les deux thèmes", () => {
    expect(ACCENTS).toHaveLength(8);
    for (const a of ACCENTS)
      for (const theme of ["light", "dark"] as const) {
        const e = effective({ accent: a.color }, theme);
        expect(contrast(e.accent, e.surface)).toBeGreaterThanOrEqual(READABLE);
        expect(contrast(cssVars({ accent: a.color }, theme)["--color-on-accent"], e.accent)).toBeGreaterThanOrEqual(READABLE);
      }
    expect(contrast(readableAccent("#ffff00", "#ffffff"), "#ffffff")).toBeGreaterThanOrEqual(READABLE);
  });
  it("prévient quand le texte devient illisible", () => {
    expect(contrastProblems({ light: { text: "#dddddd" } }, "light")).toEqual(["bg", "surface"]);
    expect(contrastProblems({ light: { text: "#dddddd" } }, "dark")).toEqual([]);
  });
  it("une valeur abîmée est ignorée", () => {
    expect(parseColors("pas du json")).toEqual({});
    expect(parseColors('{"accent":"rouge","light":{"bg":"#ABCDEF"}}')).toEqual({ accent: undefined, light: { bg: "#abcdef", surface: undefined, text: undefined }, dark: undefined });
  });
  it("contraste des textes d'état sur fond clair et sombre", () => {
    for (const [part, surface] of [[lightCss, "#ffffff"], [darkCss, "#1c1917"]] as const)
      for (const name of ["success", "warning", "error", "text-secondary"]) {
        const c = new RegExp(`--color-${name}: (#[0-9a-f]{6})`).exec(part)?.[1] ?? "";
        expect(contrast(c, surface), `${name} sur ${surface}`).toBeGreaterThanOrEqual(READABLE);
      }
  });
});

describe("artistes", () => {
  it("un nom qui finit par « s » est gardé entier", () => {
    expect(splitArtists("Les Artistes, Groupes; Duos")).toEqual(["Les Artistes", "Groupes", "Duos"]);
    expect(splitArtists("")).toEqual([]);
  });
  it("ajouter un artiste garde ceux du morceau, sans doublon", () => {
    expect(withArtist(["A"], "B")).toEqual(["A", "B"]);
    expect(withArtist(["A", "b"], "B")).toEqual(["A", "b"]);
  });
});
