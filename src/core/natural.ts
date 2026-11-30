import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";
import type { LibraryQuery, Range } from "./library";

/** Phrase comprise par la recherche en langage courant (lot B2). */
export interface Parsed {
  recognized: boolean;
  query: LibraryQuery;
  rest: string;
}

export async function naturalParse(text: string): Promise<Parsed | null> {
  if (!inTauri) {
    const m = /(\d{4})-(\d{4})/.exec(text);
    if (!/house|techno/i.test(text) && !m) return null;
    const q = { genres: /house/i.test(text) ? ["House"] : /techno/i.test(text) ? ["Techno"] : [], years: m ? { min: Number(m[1]), max: Number(m[2]) } : null } as Partial<LibraryQuery>;
    return { recognized: true, query: q as LibraryQuery, rest: text.replace(/house|techno|\d{4}-\d{4}/gi, "").trim() };
  }
  return invoke<Parsed>("natural_parse", { text });
}

/** Champs de filtre posés par la phrase (pour les appliquer sans toucher au reste). */
export function parsedPatch(p: Parsed): Partial<LibraryQuery> {
  const q = p.query;
  const out: Partial<LibraryQuery> = { search: p.rest };
  const lists = ["genres", "genresNot", "languages", "languagesNot", "keys", "artists", "artistsNot"] as const;
  for (const k of lists) if ((q[k] as string[] | undefined)?.length) (out as Record<string, unknown>)[k] = q[k];
  const ranges = ["years", "bpm", "energy", "duration"] as const;
  for (const k of ranges) if (q[k]) (out as Record<string, unknown>)[k] = q[k];
  if (q.minRating) out.minRating = q.minRating;
  if (q.played) out.played = q.played;
  if (q.notPlayedDays != null) out.notPlayedDays = q.notPlayedDays;
  if (q.addedDays != null) out.addedDays = q.addedDays;
  if (q.tag != null) out.tag = q.tag;
  return out;
}

const r = (x: Range | null | undefined, unit = "") =>
  x ? `${x.min != null ? Math.round(x.min * 10) / 10 : "…"}–${x.max != null ? Math.round(x.max * 10) / 10 : "…"}${unit}` : "";

/** Libellés lisibles des filtres reconnus : « House · Français · 2010–2015 ». */
export function parsedLabels(p: Parsed, t: (k: string, o?: Record<string, unknown>) => string, lang: (c: string) => string): string[] {
  const q = p.query;
  const out: string[] = [];
  out.push(...(q.genres ?? []));
  out.push(...(q.genresNot ?? []).map((g) => `${t("quickFilters.except")} ${g}`));
  out.push(...(q.languages ?? []).map(lang));
  out.push(...(q.languagesNot ?? []).map((l) => `${t("quickFilters.except")} ${lang(l)}`));
  if (q.years) out.push(r(q.years));
  if (q.bpm) out.push(r(q.bpm, " BPM"));
  if (q.keys?.length) out.push(q.keys.join(", "));
  if (q.energy) out.push(`${t("quickFilters.energy")} ${r(q.energy)}`);
  if (q.duration) out.push(`${t("quickFilters.duration")} ${r(q.duration && { min: q.duration.min != null ? q.duration.min / 60 : null, max: q.duration.max != null ? q.duration.max / 60 : null }, " min")}`);
  if (q.minRating) out.push(`${"★".repeat(q.minRating)}+`);
  if (q.played === "never") out.push(t("library.playedNever"));
  if (q.notPlayedDays != null) out.push(t("quickFilters.notPlayedSince", { n: q.notPlayedDays }));
  if (q.addedDays != null) out.push(t("quickFilters.addedLabel", { n: q.addedDays }));
  out.push(...(q.artists ?? []));
  out.push(...(q.artistsNot ?? []).map((a) => `${t("quickFilters.except")} ${a}`));
  if (q.tag != null) out.push(t("natural.tag"));
  return out;
}
