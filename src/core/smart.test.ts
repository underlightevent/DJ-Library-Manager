import { describe, expect, it } from "vitest";
import { completeRules, playlistFind } from "./rekordbox";

describe("playlist intelligente", () => {
  it("ignore les règles dont la valeur n'est pas encore tapée", () => {
    const r = completeRules({
      matchAll: true,
      rules: [
        { field: "genre", op: "contains", value: "" },
        { field: "bpm", op: "gte", value: "124" },
        { field: "hasCover", op: "is_false", value: "" },
      ],
    });
    expect(r.rules.map((x) => x.field)).toEqual(["bpm", "hasCover"]);
  });

  it("cherche les titres et applique les limites (aperçu)", async () => {
    const rules = { matchAll: true, rules: [{ field: "genre", op: "contains", value: "techno" }] };
    const all = await playlistFind(rules, { order: "bpm_asc", maxTracks: null, maxMinutes: null, onePerArtist: false });
    expect(all.matching).toBeGreaterThan(0);
    const bpms = all.tracks.map((t) => t.bpm ?? 0);
    expect([...bpms].sort((a, b) => a - b)).toEqual(bpms);
    const few = await playlistFind(rules, { order: "artist", maxTracks: 5, maxMinutes: null, onePerArtist: false });
    expect(few.tracks).toHaveLength(5);
    const short = await playlistFind(rules, { order: "artist", maxTracks: null, maxMinutes: 20, onePerArtist: false });
    expect(short.totalMs).toBeLessThanOrEqual(20 * 60_000);
  });
});
