import { describe, expect, it } from "vitest";
import i18n from "../i18n";
import fr from "../locales/fr.json";
import en from "../locales/en.json";
import { pluralDict } from "./plurals";

const texts = (o: unknown): string[] => (typeof o === "string" ? [o] : o && typeof o === "object" ? Object.values(o).flatMap(texts) : []);

describe("pluriels", () => {
  it("suit le nombre affiché", () => {
    expect(i18n.t("split.added", { count: 1, name: "Titre(s)" })).toBe("1 morceau ajouté à « Titre(s) ».");
    expect(i18n.t("split.added", { count: 3, name: "Set" })).toBe("3 morceaux ajoutés à « Set ».");
    void i18n.changeLanguage("en");
    expect(i18n.t("split.added", { count: 0, name: "Set" })).toBe("0 tracks added to “Set”.");
    expect(i18n.t("split.added", { count: 1, name: "Set" })).toBe("1 track added to “Set”.");
    void i18n.changeLanguage("fr");
  });
  it("aucun « (s) » ne reste à l'écran", () => {
    for (const dict of [fr, en]) expect(texts(pluralDict(dict)).filter((s) => /\p{L}\((s|x|es|aux)\)/u.test(s))).toEqual([]);
  });
});
