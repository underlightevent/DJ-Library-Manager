/** Rekordbox, playlists et filtres intelligents, conversion WAV → AIFF, mises à jour (phase 4). */
import { invoke } from "./invoke";
import { inTauri } from "./api";
import type { EditReport } from "./edit";

export interface RekordboxStatus {
  file: string | null;
  importedAt: number | null;
  xmlTracks: number;
  matched: number;
  stale: boolean;
  reloadCount: number;
  journalCount: number;
  protected: boolean;
}

export interface ImportReport {
  xmlTracks: number;
  matched: number;
  unmatchedExamples: string[];
}

export interface Rule {
  field: string;
  op: string;
  value: string;
}

export interface Rules {
  matchAll: boolean;
  rules: Rule[];
}

export interface Playlist {
  id: number;
  name: string;
  kind: "static" | "smart" | "set";
  rules: Rules | null;
  count: number;
}

export interface ConvertItem {
  trackId: number;
  fileName: string;
  targetName: string;
  status: "ok" | "lossy" | "same" | "unsupported" | "exists" | "offline";
  detail: string | null;
  inRekordbox: boolean;
}

export interface UpdateInfo {
  current: string;
  latest: string;
  newer: boolean;
  url: string;
  notes: string | null;
  /** Installateur pour cet ordinateur (Windows), avec son empreinte. */
  installer?: { name: string; url: string; size: number; sha256: string | null } | null;
  /** Mise à jour signée disponible : installable en un clic, Windows et Mac. */
  signed?: boolean;
}

/** Champs des règles des filtres intelligents, avec leur type. */
export const RULE_FIELDS: Record<string, "text" | "number" | "bool"> = {
  genre: "text",
  artist: "text",
  title: "text",
  version: "text",
  album: "text",
  label: "text",
  key: "text",
  format: "text",
  fileName: "text",
  year: "number",
  bpm: "number",
  rating: "number",
  duration: "number",
  rekordbox: "bool",
  hasCover: "bool",
  // Phase 6
  userTag: "text",
  plays: "number",
  energy: "number",
  lufs: "number",
  // 0.9.37
  addedDays: "number",
  quality: "text",
};

/** Résultats possibles du contrôle qualité (règle « Contrôle qualité »). */
export const QUALITY_VERDICTS = ["ok", "suspect", "corrupt"];

export const RULE_OPS: Record<"text" | "number" | "bool", string[]> = {
  text: ["contains", "not_contains", "is", "is_not", "empty", "not_empty"],
  number: ["gte", "lte", "eq", "empty"],
  bool: ["is_true", "is_false"],
};

// ---------- Aperçu navigateur ----------
const now = Math.floor(Date.now() / 1000);
let previewPlaylists: Playlist[] = [
  { id: 1, name: "Warm-up vendredi", kind: "static", rules: null, count: 24 },
  { id: 7, name: "Mariage – ouverture du bal", kind: "set", rules: null, count: 4 },
  { id: 2, name: "Peak time", kind: "static", rules: null, count: 38 },
  {
    id: 3,
    name: "Techno 4 étoiles et plus",
    kind: "smart",
    rules: { matchAll: true, rules: [{ field: "genre", op: "contains", value: "Techno" }, { field: "rating", op: "gte", value: "4" }] },
    count: 167,
  },
  { id: 4, name: "Sans pochette dans Rekordbox", kind: "smart", rules: { matchAll: true, rules: [{ field: "rekordbox", op: "is_true", value: "" }, { field: "hasCover", op: "is_false", value: "" }] }, count: 12 },
];
const previewStatus: RekordboxStatus = {
  file: "C:\\Users\\DJ\\Documents\\rekordbox.xml",
  importedAt: now - 86400 * 2,
  xmlTracks: 1874,
  matched: 1802,
  stale: false,
  reloadCount: 7,
  journalCount: 31,
  protected: true,
};

// ---------- Fenêtres du système ----------
export async function pickSave(title: string, defaultName: string, ext: string, filterName: string): Promise<string | null> {
  if (!inTauri) return null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  const p = await save({ title, defaultPath: defaultName, filters: [{ name: filterName, extensions: [ext] }] });
  return p ?? null;
}

export async function pickFile(title: string, ext: string, filterName: string): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title, multiple: false, directory: false, filters: [{ name: filterName, extensions: [ext] }] });
  return typeof r === "string" ? r : null;
}

/** Ouvre une page du projet sur GitHub dans le navigateur. */
export async function openReleasePage(url: string): Promise<void> {
  if (!inTauri) {
    window.open(url, "_blank");
    return;
  }
  await invoke("open_release_page", { url });
}

// ---------- Rekordbox ----------
export async function rekordboxImport(path: string): Promise<ImportReport> {
  return invoke<ImportReport>("rekordbox_import", { path });
}

export async function rekordboxStatus(): Promise<RekordboxStatus> {
  if (!inTauri) return previewStatus;
  return invoke<RekordboxStatus>("rekordbox_status");
}

export async function rekordboxReloadClear(ids: number[] | null): Promise<void> {
  if (!inTauri) return;
  await invoke("rekordbox_reload_clear", { ids });
}

/** Renvoie [morceaux exportés, morceaux ignorés (disque débranché)]. */
export async function exportM3u(ids: number[] | null, path: string): Promise<[number, number]> {
  return invoke<[number, number]>("export_m3u", { ids, path });
}

export async function rekordboxJournalExport(path: string, onlyRekordbox: boolean): Promise<void> {
  await invoke("rekordbox_journal_export", { path, onlyRekordbox });
}

export async function rekordboxExportXml(ids: number[] | null, playlistIds: number[], path: string): Promise<[number, number]> {
  return invoke<[number, number]>("rekordbox_export_xml", { ids, playlistIds, path });
}

// ---------- Playlists ----------
export async function playlistsList(): Promise<Playlist[]> {
  if (!inTauri) return previewPlaylists;
  return invoke<Playlist[]>("playlists_list");
}

export async function playlistCreate(name: string, rules: Rules | null, ids: number[] | null = null): Promise<number> {
  if (!inTauri) {
    const id = Math.max(0, ...previewPlaylists.map((p) => p.id)) + 1;
    previewPlaylists = [...previewPlaylists, { id, name, kind: rules ? "smart" : "static", rules, count: ids?.length ?? 0 }];
    return id;
  }
  return invoke<number>("playlist_create", { name, rules, ids });
}

export interface FindOptions {
  order: "artist" | "bpm_asc" | "bpm_desc" | "rating" | "recent" | "random";
  maxTracks: number | null;
  maxMinutes: number | null;
  onePerArtist: boolean;
}
export interface FoundTrack {
  id: number;
  title: string;
  artists: string;
  bpm: number | null;
  key: string | null;
  durationMs: number | null;
}
export interface Found {
  matching: number;
  tracks: FoundTrack[];
  totalMs: number;
}

/** Règles complètes seulement (une règle dont la valeur n'est pas encore tapée est ignorée). */
export function completeRules(r: Rules): Rules {
  return { ...r, rules: r.rules.filter((x) => ["empty", "not_empty", "is_true", "is_false"].includes(x.op) || x.field === "filters" || x.value.trim() !== "") };
}

/** Titres qui respectent les règles, pour une playlist sur mesure (ne modifie rien). */
export async function playlistFind(rules: Rules, options: FindOptions): Promise<Found> {
  if (!inTauri) {
    const genres = ["Techno", "House", "Tech House", "Melodic Techno"];
    const all: FoundTrack[] = Array.from({ length: 64 }, (_, i) => ({
      id: 1000 + i,
      title: `Titre démo ${i + 1}`,
      artists: `Artiste ${(i % 17) + 1}`,
      bpm: 118 + (i * 7) % 22,
      key: `${(i % 12) + 1}A`,
      durationMs: 300_000 + (i % 5) * 45_000,
      genre: genres[i % 4],
    })).filter((t) => rules.rules.every((r) => r.field !== "genre" || r.op !== "contains" || t.genre.toLowerCase().includes(r.value.toLowerCase())));
    if (options.order === "bpm_asc") all.sort((a, b) => (a.bpm ?? 0) - (b.bpm ?? 0));
    if (options.order === "bpm_desc") all.sort((a, b) => (b.bpm ?? 0) - (a.bpm ?? 0));
    if (options.order === "random") all.sort(() => Math.random() - 0.5);
    const tracks: FoundTrack[] = [];
    const seen = new Set<string>();
    let totalMs = 0;
    for (const t of all) {
      if (options.maxTracks && tracks.length >= options.maxTracks) break;
      if (options.onePerArtist && seen.has(t.artists)) continue;
      seen.add(t.artists);
      if (options.maxMinutes && totalMs + (t.durationMs ?? 0) > options.maxMinutes * 60_000) continue;
      totalMs += t.durationMs ?? 0;
      tracks.push(t);
    }
    return { matching: all.length, tracks, totalMs };
  }
  return invoke<Found>("playlist_find", { rules, options });
}

export async function playlistUpdate(id: number, name: string | null, rules: Rules | null): Promise<void> {
  if (!inTauri) {
    previewPlaylists = previewPlaylists.map((p) => (p.id === id ? { ...p, name: name ?? p.name, rules: rules ?? p.rules } : p));
    return;
  }
  await invoke("playlist_update", { id, name, rules });
}

export async function playlistDelete(id: number): Promise<void> {
  if (!inTauri) {
    previewPlaylists = previewPlaylists.filter((p) => p.id !== id);
    return;
  }
  await invoke("playlist_delete", { id });
}

export async function playlistAdd(id: number, ids: number[]): Promise<number> {
  if (!inTauri) return ids.length;
  return invoke<number>("playlist_add", { id, ids });
}

export async function playlistRemove(id: number, ids: number[]): Promise<void> {
  if (!inTauri) return;
  await invoke("playlist_remove", { id, ids });
}

/** Ajoute (ou déplace) des morceaux avant la position `at` d'une playlist ou d'un set. */
export async function playlistInsert(id: number, ids: number[], at: number | null, moveExisting: boolean): Promise<number> {
  if (!inTauri) return ids.length;
  return invoke<number>("playlist_insert", { id, ids, at, moveExisting });
}

export async function playlistTrackIds(id: number): Promise<number[]> {
  if (!inTauri) return [1, 2, 3];
  return invoke<number[]>("playlist_track_ids", { id });
}

// ---------- Conversion WAV → AIFF ----------
/** Format voulu (phase 8) : AIFF ou WAV, profondeur gardée (null) ou 16 / 24 bits. */
export interface ConvertTarget {
  format: "aiff" | "wav" | "flac";
  bits: 16 | 24 | null;
}

export async function convertPreview(ids: number[], target: ConvertTarget = { format: "aiff", bits: null }): Promise<ConvertItem[]> {
  if (!inTauri)
    return ids.slice(0, 3).map((id, i) => ({
      trackId: id,
      fileName: `Artiste ${id} - Morceau ${id}.wav`,
      targetName: `Artiste ${id} - Morceau ${id}.${target.format}`,
      status: i === 2 ? "lossy" : "ok",
      detail: null,
      inRekordbox: i === 0,
    }));
  return invoke<ConvertItem[]>("convert_preview", { ids, target });
}

export async function convertApply(ids: number[], target: ConvertTarget = { format: "aiff", bits: null }): Promise<EditReport> {
  if (!inTauri) return { batchId: null, ok: ids.length, failures: [] };
  return invoke<EditReport>("convert_apply", { ids, target });
}

// ---------- Mises à jour ----------
export async function updateCheck(): Promise<UpdateInfo> {
  if (!inTauri) return { current: "0.5.0", latest: "0.5.0", newer: false, url: "", notes: null };
  return invoke<UpdateInfo>("update_check");
}

/** Télécharge, vérifie et lance l'installateur de la dernière version, puis ferme l'application. */
export async function updateInstall(): Promise<void> {
  if (!inTauri) return;
  return invoke("update_install");
}
