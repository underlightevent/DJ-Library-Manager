import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import fr from "./locales/fr.json";
import en from "./locales/en.json";
import { ADVANCED, BUBBLES, SCREENS, TIPS, TOURS, fuzzyScore, newerThan, parseChangelog, tipText, words } from "./core/help";
import { ACTIONS, helpIdOf } from "./core/actions";
import { bindingsOf, formatCombo, setOverridesJson } from "./core/keys";

const get = (o: unknown, path: string): unknown => path.split(".").reduce<unknown>((x, k) => (x && typeof x === "object" ? (x as Record<string, unknown>)[k] : undefined), o);
const both = (path: string) => (["fr", "en"] as const).filter((l) => typeof get(l === "fr" ? fr : en, path) !== "string").map((l) => `${l} ${path}`);
const guide = readFileSync("docs/GUIDE_UTILISATEUR.md", "utf8");
const sections = guide.split(/\r?\n/).filter((l) => l.startsWith("## ")).map((l) => l.slice(3).trim());

describe("aide intégrée (lot F)", () => {
  it("chaque écran a sa visite, de 3 à 6 étapes, complète en français et en anglais", () => {
    const missing: string[] = [];
    for (const s of SCREENS) {
      const steps = TOURS[s];
      if (!steps) {
        missing.push(`visite absente : ${s}`);
        continue;
      }
      expect(steps.length, s).toBeGreaterThanOrEqual(3);
      expect(steps.length, s).toBeLessThanOrEqual(6);
    }
    for (const [id, steps] of Object.entries(TOURS)) {
      for (const st of steps) missing.push(...both(`help.tours.${id}.${st.key}.title`), ...both(`help.tours.${id}.${st.key}.text`));
    }
    expect(missing).toEqual([]);
  });

  it("chaque fonction avancée a sa bulle d'aide, reliée à une rubrique du guide", () => {
    const missing: string[] = [];
    for (const id of ADVANCED) {
      missing.push(...both(`help.bubbles.${id}`));
      if (!sections.includes(BUBBLES[id])) missing.push(`rubrique « ${BUBBLES[id]} » introuvable pour ${id}`);
    }
    expect(missing).toEqual([]);
    for (const id of ["rhythm", "harmony", "remixes", "diversity", "protection", "sync", "keylock", "latin", "genreProposals", "shortcutScope", "matching"]) expect(ADVANCED).toContain(id);
  });

  it("au moins 50 astuces, complètes ; le raccourci affiché est celui réellement réglé", () => {
    expect(TIPS.length).toBeGreaterThanOrEqual(50);
    const missing: string[] = [];
    TIPS.forEach((_, i) => missing.push(...both(`help.tips.${i}`)));
    expect(missing).toEqual([]);
    const t = (k: string, o?: Record<string, unknown>) => String(get(fr, k)).replace("{{key}}", String(o?.key ?? ""));
    const sc = (id: string) => bindingsOf(id).map((c) => formatCombo(c, {}, false)).join(" / ");
    expect(tipText(0, t, sc)).toContain("Ctrl+K");
    setOverridesJson(JSON.stringify({ "general.palette": ["Mod+Shift+P"] }));
    expect(tipText(0, t, sc)).toMatch(/Ctrl\+(Maj|Shift)\+P/);
    expect(tipText(0, t, sc)).not.toContain("Ctrl+K");
    setOverridesJson("{}");
  });

  it("le centre d'aide trouve « lecture continu » malgré la faute, hors connexion", () => {
    const score = (title: string) => {
      const i = guide.indexOf(`## ${title}`);
      const body = guide.slice(i, guide.indexOf("\n## ", i + 3));
      return fuzzyScore(words(body), "lecture continu") + (fuzzyScore(words(title), "lecture continu") ? 10 : 0);
    };
    const ranked = sections.map((s) => [s, score(s)] as const).filter((x) => x[1] > 0).sort((a, b) => b[1] - a[1]);
    expect(ranked[0][0]).toBe("Lecture continue");
    expect(fuzzyScore(words("Studio : banc d'essai"), "stuido")).toBeGreaterThan(0);
    expect(fuzzyScore(words("Lecture continue"), "xyz")).toBe(0);
  });

  it("le panneau Nouveautés ne montre que les versions plus récentes", () => {
    const notes = parseChangelog("# J\n\n## 0.9.26 — Aide (lot F)\n- Visites\n\n## 0.9.25 — Studio\n- Platines\n");
    expect(notes.map((n) => n.version)).toEqual(["0.9.26", "0.9.25"]);
    expect(notes[0].title).toBe("Aide");
    expect(newerThan(notes, "0.9.25").map((n) => n.version)).toEqual(["0.9.26"]);
    expect(newerThan(notes, "0.9.26")).toEqual([]);
  });

  it("chaque action du registre a un identifiant d'aide", () => {
    for (const a of ACTIONS) expect(helpIdOf(a)).toBe(`action:${a.id}`);
  });
});
