import { describe, expect, it } from "vitest";
import fr from "./locales/fr.json";
import en from "./locales/en.json";
import { ACTIONS, descKeyOf, labelKeyOf } from "./core/actions";
import { bindingsOf, clash, comboFromEvent, conflictOf, formatCombo, normalizeCombo, reservedReason, resolve, setOverridesJson, toAccelerator } from "./core/keys";

const get = (o: unknown, path: string): unknown => path.split(".").reduce<unknown>((x, k) => (x && typeof x === "object" ? (x as Record<string, unknown>)[k] : undefined), o);
const key = (k: string, extra: Partial<KeyboardEvent> = {}) => ({ key: k, code: "", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...extra });

describe("registre d'actions", () => {
  it("chaque action a un libellé et une description en français et en anglais", () => {
    const missing: string[] = [];
    for (const a of ACTIONS) {
      for (const [lang, dict] of [["fr", fr], ["en", en]] as const) {
        if (typeof get(dict, labelKeyOf(a)) !== "string") missing.push(`${lang} ${labelKeyOf(a)}`);
        if (typeof get(dict, descKeyOf(a)) !== "string") missing.push(`${lang} ${descKeyOf(a)}`);
      }
    }
    expect(missing).toEqual([]);
  });

  it("identifiants uniques, deux raccourcis au plus, aucun conflit entre raccourcis par défaut", () => {
    const ids = ACTIONS.map((a) => a.id);
    expect(new Set(ids).size).toBe(ids.length);
    const conflicts: string[] = [];
    for (const a of ACTIONS) {
      expect(a.defaults.length).toBeLessThanOrEqual(2);
      for (const c of a.defaults) {
        expect(normalizeCombo(c)).toBe(c);
        for (const b of ACTIONS) if (clash(a, b) && b.defaults.includes(c)) conflicts.push(`${a.id} / ${b.id} : ${c}`);
      }
    }
    expect(conflicts).toEqual([]);
  });
});

describe("combinaisons", () => {
  it("lit les appuis (Mod = Ctrl sous Windows, Cmd sous macOS)", () => {
    expect(comboFromEvent(key("k", { ctrlKey: true }), false)).toBe("Mod+K");
    expect(comboFromEvent(key("k", { metaKey: true }), true)).toBe("Mod+K");
    expect(comboFromEvent(key("Z", { ctrlKey: true, shiftKey: true }), false)).toBe("Mod+Shift+Z");
    expect(comboFromEvent(key(" "), false)).toBe("Space");
    expect(comboFromEvent(key("Shift", { shiftKey: true }), false)).toBe(null);
    // AZERTY : « & » sur la touche 1, « / » obtenu avec Maj.
    expect(comboFromEvent(key("&", { code: "Digit1" }), false)).toBe("1");
    expect(comboFromEvent(key("/", { code: "Period", ctrlKey: true, shiftKey: true }), false)).toBe("Mod+/");
  });

  it("affiche ⌘ sur Mac et Ctrl sous Windows pour le même réglage", () => {
    expect(formatCombo("Mod+Shift+K", {}, true)).toBe("⌘⇧K");
    expect(formatCombo("Mod+Shift+K", { Shift: "Maj" }, false)).toBe("Ctrl+Maj+K");
    expect(formatCombo("Shift+ArrowLeft", {}, false)).toBe("Maj+←");
  });

  it("refuse les combinaisons réservées par le système", () => {
    expect(reservedReason("Mod+Q", true)).toBe("system");
    expect(reservedReason("Alt+F4", false)).toBe("system");
    expect(reservedReason("Meta+D", false)).toBe("windowsKey");
    expect(reservedReason("Mod+R", false)).toBe(null);
  });

  it("signale l'action qui utilise déjà une combinaison", () => {
    expect(conflictOf("library.rename", "Mod+K")?.id).toBe("general.palette");
    expect(conflictOf("djedit.play", "Mod+K")).toBe(null); // fenêtre : pas de conflit avec l'écran derrière
  });

  it("un raccourci modifié remplace le défaut, partout", () => {
    setOverridesJson(JSON.stringify({ "library.rename": ["Mod+Shift+N"] }));
    expect(bindingsOf("library.rename")).toEqual(["Mod+Shift+N"]);
    setOverridesJson("{}");
    expect(bindingsOf("library.rename")).toEqual(["Mod+R"]);
  });

  it("raccourcis système : seulement avec un modificateur ou une touche multimédia", () => {
    expect(toAccelerator("Mod+Shift+P")).toBe("CommandOrControl+Shift+P");
    expect(toAccelerator("MediaPlayPause")).toBe("MediaPlayPause");
    expect(toAccelerator("Space")).toBe(null);
  });

  it("une touche seule ne fait rien dans un champ de texte (taper « 5 » ne note pas)", () => {
    // Aucune action branchée dans ce test : on vérifie la règle sur une action inscrite.
    expect(resolve("5", { typing: true, windowOpen: false })).toBe(null);
  });
});
