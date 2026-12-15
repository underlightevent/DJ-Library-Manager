import { describe, expect, it } from "vitest";
import fr from "../locales/fr.json";
import en from "../locales/en.json";
import { busyKey, isQuiet } from "./busy";
import { sortCovers, withoutRepeatedCovers, type Candidate, type CoverPreview } from "./online";

describe("indicateur « Travail en cours »", () => {
  it("nomme l'opération et ignore les appels d'arrière-plan", () => {
    expect(busyKey("tidal_connect")).toBe("connect");
    expect(busyKey("tidal_playlists")).toBe("account");
    expect(busyKey("tracks_move")).toBe("files");
    expect(busyKey("set_generate")).toBe("sets");
    expect(busyKey("set_setting")).toBeNull();
    expect(isQuiet("online_cover_previews")).toBe(true);
    expect(isQuiet("tracks_edit")).toBe(false);
  });
  it("a un texte français et anglais pour chaque opération", () => {
    expect(Object.keys(fr.busy.what).sort()).toEqual(Object.keys(en.busy.what).sort());
    for (const cmd of ["spotify_connect", "library_query", "usb_copy", "update_install", "lyrics_get", "player_load"]) {
      expect(fr.busy.what).toHaveProperty(busyKey(cmd)!);
    }
  });
});

describe("pochettes proposées", () => {
  it("ne télécharge chaque adresse qu'une fois", () => {
    const c = (...urls: string[]) => ({ covers: urls.map((url) => ({ url })) }) as unknown as Candidate;
    const r = withoutRepeatedCovers([c("a", "b"), c("a"), c("b", "c")]);
    expect(r.map((x) => x.covers.map((v) => v.url))).toEqual([["a", "b"], ["c"]]);
  });
  it("met les carrées puis les grandes d'abord", () => {
    const p = (url: string, width: number, height: number) => ({ url, width, height }) as CoverPreview;
    expect(sortCovers([p("large", 2000, 1000), p("petite", 500, 500), p("grande", 1400, 1400)]).map((x) => x.url)).toEqual(["grande", "petite", "large"]);
  });
});
