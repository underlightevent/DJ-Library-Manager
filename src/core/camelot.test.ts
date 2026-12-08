import { describe, expect, it } from "vitest";
import { CAMELOT_KEYS, camelotKey, compatible, compatibleCodes } from "./camelot";
import { toCamelot } from "./format";

const ascii = (s: string) => s.replace(/♯/g, "#").replace(/♭/g, "b");

describe("roue de Camelot", () => {
  it("24 tonalités, notations cohérentes avec la conversion de la bibliothèque", () => {
    expect(CAMELOT_KEYS).toHaveLength(24);
    for (const k of CAMELOT_KEYS) {
      expect(toCamelot(ascii(k.en))).toBe(k.code);
      if (k.enAlt) expect(toCamelot(ascii(k.enAlt))).toBe(k.code);
    }
    expect(camelotKey("8A")).toMatchObject({ en: "Am", fr: "La m", frLong: "La mineur" });
    expect(camelotKey("3b")).toMatchObject({ code: "3B", en: "D♭", enAlt: "C♯", fr: "Ré♭" });
    expect(camelotKey("13A")).toBeNull();
    expect(camelotKey("Am")).toBeNull();
  });

  it("enchaînements compatibles, en passant par 12 et 1", () => {
    expect(compatibleCodes("8A")).toEqual(["8A", "9A", "7A", "8B"]);
    expect(compatibleCodes("12B")).toEqual(["12B", "1B", "11B", "12A"]);
    expect(compatibleCodes("1A", true)).toEqual(["1A", "2A", "12A", "1B", "3A", "8A", "2B"]);
    const rel = Object.fromEntries(compatible("8B").map((c) => [c.relation, c.key.code]));
    expect(rel).toMatchObject({ boost: "10B", semitone: "3B", diagonal: "7A" });
    expect(compatible("x")).toEqual([]);
  });
});
