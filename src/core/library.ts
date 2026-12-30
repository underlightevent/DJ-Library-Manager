/**
 * Appels du cœur pour la bibliothèque, les disques et les tâches de fond.
 * Hors de Tauri (aperçu navigateur), un faux jeu de données permet de voir l'interface.
 */
import { invoke } from "./invoke";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { inTauri } from "./api";

export interface SortKey {
  field: string;
  desc: boolean;
}

export interface LibraryQuery {
  search: string;
  formats: string[];
  noCover: boolean;
  minRating: number;
  status: string | null;
  rootId: number | null;
  /** Dossier : [disque, chemin relatif] — ses morceaux et ceux de ses sous-dossiers. */
  folder: [number, string] | null;
  /** Compteur du tableau de bord « Santé de la bibliothèque ». */
  health: string | null;
  /** Playlist ou filtre intelligent. */
  playlist: number | null;
  /** « in » : dans Rekordbox ; « reload » : à recharger dans Rekordbox. */
  rekordbox: string | null;
  /** Étiquette personnelle (phase 6). */
  tag: number | null;
  /** Historique de jeu : « never » ou « recent » (30 jours). */
  played: string | null;
  sort: SortKey[];
  // ---------- Filtres rapides (lot A4) ----------
  years?: Range | null;
  genres?: string[];
  genresNot?: string[];
  /** Décoche « Inclure les sous-genres ». */
  genreNoSub?: boolean;
  languages?: string[];
  languagesNot?: string[];
  bpm?: Range | null;
  /** Clés Camelot. */
  keys?: string[];
  energy?: Range | null;
  /** Secondes. */
  duration?: Range | null;
  formatsNot?: string[];
  hasCover?: boolean;
  suspect?: boolean | null;
  /** Complétés en ligne et validés (vrai), ou pas encore (faux). */
  onlineDone?: boolean | null;
  addedDays?: number | null;
  notPlayedDays?: number | null;
  artists?: string[];
  artistsNot?: string[];
}

export interface Range {
  min: number | null;
  max: number | null;
}

export interface Facet {
  value: string;
  count: number;
}

/** Compteurs des filtres rapides : chaque valeur, selon les autres filtres actifs. */
export interface Facets {
  years: Facet[];
  genres: Facet[];
  languages: Facet[];
  formats: Facet[];
  keys: Facet[];
  rating: Facet[];
  energy: Facet[];
}

/** Filtres rapides actifs (pour « Tout effacer » et « Enregistrer »). */
export function quickFiltersActive(q: LibraryQuery): boolean {
  return !!(
    q.years ||
    q.genres?.length ||
    q.genresNot?.length ||
    q.languages?.length ||
    q.languagesNot?.length ||
    q.bpm ||
    q.keys?.length ||
    q.energy ||
    q.duration ||
    q.formatsNot?.length ||
    q.hasCover ||
    q.suspect != null ||
    q.onlineDone != null ||
    q.addedDays != null ||
    q.notPlayedDays != null ||
    q.artists?.length ||
    q.artistsNot?.length
  );
}

export const clearedQuickFilters: Partial<LibraryQuery> = {
  years: null,
  genres: [],
  genresNot: [],
  genreNoSub: false,
  languages: [],
  languagesNot: [],
  bpm: null,
  keys: [],
  energy: null,
  duration: null,
  formatsNot: [],
  hasCover: false,
  suspect: null,
  onlineDone: null,
  addedDays: null,
  notPlayedDays: null,
  artists: [],
  artistsNot: [],
  formats: [],
  noCover: false,
  minRating: 0,
  status: null,
  tag: null,
  played: null,
};

export const emptyQuery: LibraryQuery = {
  search: "",
  formats: [],
  noCover: false,
  minRating: 0,
  status: null,
  rootId: null,
  folder: null,
  health: null,
  playlist: null,
  rekordbox: null,
  tag: null,
  played: null,
  sort: [],
};

export interface TrackRow {
  id: number;
  title: string | null;
  version: string | null;
  artists: string[];
  mainArtist: string | null;
  album: string | null;
  year: number | null;
  genre: string | null;
  bpm: number | null;
  key: string | null;
  rating: number;
  format: string;
  codec: string | null;
  bitrate: number | null;
  sampleRate: number | null;
  bitDepth: number | null;
  channels: number | null;
  durationMs: number | null;
  size: number;
  fileName: string;
  relPath: string;
  volumeId: number;
  volumeLabel: string;
  status: "ok" | "missing" | "unreadable" | "quarantined" | "cloud";
  error: string | null;
  online: boolean;
  path: string | null;
  coverCount: number;
  coverWidth: number | null;
  wavDesync: boolean;
  locked: string[];
  /** Présent dans la collection Rekordbox importée. */
  inRekordbox: boolean;
  /** Tags modifiés depuis : à recharger dans Rekordbox. */
  reload: boolean;
  /** Phase 6 */
  userTags: { id: number; name: string; color: string }[];
  playCount: number;
  lastPlayed: string | null;
  lufs: number | null;
  energy: number | null;
  /** Nom latin (lot A2) et son origine. */
  latin: string | null;
  latinSource: "auto" | "musicbrainz" | "manual" | null;
  /** Langues (codes ISO 639-1), lot A4. */
  languages: string[];
  /** Date d'ajout (secondes). */
  addedAt: number | null;
  /** Complété par la recherche en ligne et validé : plus relu en lot. */
  onlineDone: boolean;
}

export interface RootInfo {
  id: number;
  volumeId: number;
  volumeLabel: string;
  relPath: string;
  path: string | null;
  online: boolean;
  kind: string;
  trackCount: number;
  /** Service cloud (« onedrive »…), absent pour un dossier local. */
  cloud?: string | null;
}

export interface VolumeStatus {
  id: number;
  label: string;
  online: boolean;
  mount: string | null;
}

export interface TaskInfo {
  id: number;
  label: string;
  detail: string | null;
  done: number;
  total: number;
  state: "running" | "done" | "cancelled" | "error";
  error: string | null;
  started_ms: number;
}

// ---------- Aperçu navigateur : données fictives (?rows=100000 pour le test de défilement) ----------
const previewCount = typeof location !== "undefined" ? Number(new URLSearchParams(location.search).get("rows")) || 2000 : 2000;
const previewRows: TrackRow[] = Array.from({ length: previewCount }, (_, i) => ({
  id: i + 1,
  title: `Morceau ${i + 1}`,
  version: i % 3 === 0 ? "Extended Mix" : i % 3 === 1 ? "Original Mix" : null,
  artists: [`Artiste ${i % 40}`, ...(i % 5 === 0 ? ["Invité"] : [])],
  mainArtist: `Artiste ${i % 40}`,
  album: i % 2 ? `Album ${i % 25}` : null,
  year: 2015 + (i % 10),
  genre: ["Techno", "House", "Trance", "Drum & Bass"][i % 4],
  bpm: 120 + (i % 30),
  key: ["Am", "C", "F#m", "Eb"][i % 4],
  rating: i % 6,
  format: ["wav", "mp3", "flac", "aiff"][i % 4],
  codec: null,
  bitrate: i % 4 === 1 ? 320000 : 1411000,
  sampleRate: 44100,
  bitDepth: 16,
  channels: 2,
  durationMs: 180000 + i * 1000,
  size: 50_000_000,
  fileName: `Artiste ${i % 40} - Morceau ${i + 1}.wav`,
  relPath: `Musique/Morceau ${i + 1}.wav`,
  volumeId: 1,
  volumeLabel: "MUSIQUE",
  status: i === 7 ? "missing" : "ok",
  error: null,
  online: i % 50 !== 3,
  path: null,
  coverCount: i % 7 === 0 ? 0 : 1,
  coverWidth: 1000,
  wavDesync: false,
  locked: [],
  inRekordbox: i % 3 !== 2,
  reload: i % 40 === 0,
  userTags: i % 9 === 0 ? [{ id: 1, name: "Mariage", color: "pink" }] : i % 13 === 0 ? [{ id: 3, name: "Dancefloor", color: "orange" }] : [],
  playCount: i % 5,
  lastPlayed: i % 5 ? "2026-11-" + String(1 + (i % 27)).padStart(2, "0") : null,
  lufs: -6 - (i % 9),
  energy: 1 + (i % 10),
  latin: null,
  latinSource: null,
  languages: i % 3 === 0 ? ["fr"] : i % 3 === 1 ? ["en"] : [],
  addedAt: 1_760_000_000 + i * 3600,
  onlineDone: i % 4 === 1,
}));
// Aperçu : un morceau en cyrillique, pour voir le nom latin.
if (previewRows[4]) Object.assign(previewRows[4], { title: "Группа крови", mainArtist: "Кино", artists: ["Кино"], latin: "Kino – Gruppa krovi", latinSource: "auto" });

export async function libraryQuery(query: LibraryQuery): Promise<number[]> {
  if (!inTauri) {
    const s = query.search.toLowerCase();
    let rows = previewRows.filter(
      (r) =>
        (!s || `${r.title} ${r.mainArtist} ${r.genre}`.toLowerCase().includes(s)) &&
        (query.formats.length === 0 || query.formats.includes(r.format)) &&
        (!query.noCover || r.coverCount === 0) &&
        (query.onlineDone == null || r.onlineDone === query.onlineDone) &&
        r.rating >= query.minRating &&
        (!query.years || ((query.years.min == null || (r.year ?? 0) >= query.years.min) && (query.years.max == null || (r.year ?? 0) <= query.years.max))) &&
        (!query.genres?.length || query.genres.some((g) => r.genre?.toLowerCase().includes(g.toLowerCase()))) &&
        (!query.genresNot?.length || !query.genresNot.some((g) => r.genre?.toLowerCase().includes(g.toLowerCase()))) &&
        (!query.languages?.length || query.languages.some((l) => r.languages.includes(l))) &&
        (!query.bpm || ((query.bpm.min == null || (r.bpm ?? 0) >= query.bpm.min) && (query.bpm.max == null || (r.bpm ?? 0) <= query.bpm.max))),
    );
    const k = query.sort[0];
    if (k) {
      const get = (r: TrackRow) => (r as unknown as Record<string, unknown>)[k.field] as string | number | null;
      rows = [...rows].sort((a, b) => {
        const x = get(a) ?? "";
        const y = get(b) ?? "";
        return (x < y ? -1 : x > y ? 1 : 0) * (k.desc ? -1 : 1);
      });
    }
    return rows.map((r) => r.id);
  }
  return invoke<number[]>("library_query", { query });
}

/** « Vouliez-vous dire… » : correction proposée quand rien ne répond exactement. */
export async function librarySuggest(text: string): Promise<string | null> {
  if (!inTauri) return text.toLowerCase() === "beyonse" ? "beyonce" : null;
  return invoke<string | null>("library_suggest", { text });
}

/** Nom latin saisi à la main (verrouillé) ; vide : retour au calcul automatique. */
export async function trackSetLatin(id: number, value: string | null): Promise<void> {
  if (!inTauri) return;
  await invoke("track_set_latin", { id, value });
}

export interface LatinReport {
  musicbrainz: number;
  automatic: number;
}

/** « Générer les noms latins » pour les morceaux choisis. */
export async function latinGenerate(ids: number[]): Promise<LatinReport> {
  if (!inTauri) return { musicbrainz: 0, automatic: ids.length };
  return invoke<LatinReport>("latin_generate", { ids });
}

function countBy(rows: TrackRow[], get: (r: TrackRow) => (string | number | null)[]): Facet[] {
  const m = new Map<string, number>();
  for (const r of rows) for (const v of get(r)) if (v != null && v !== "") m.set(String(v), (m.get(String(v)) ?? 0) + 1);
  return [...m.entries()].map(([value, count]) => ({ value, count })).sort((a, b) => b.count - a.count);
}

export async function libraryFacets(query: LibraryQuery): Promise<Facets> {
  if (!inTauri) {
    const ids = new Set(await libraryQuery(query));
    const rows = previewRows.filter((r) => ids.has(r.id));
    return {
      years: countBy(rows, (r) => [r.year]),
      genres: countBy(rows, (r) => [r.genre]),
      languages: countBy(rows, (r) => r.languages),
      formats: countBy(rows, (r) => [r.format]),
      keys: countBy(rows, (r) => [r.key === "Am" ? "8A" : r.key === "C" ? "8B" : r.key === "F#m" ? "11A" : "5B"]),
      rating: countBy(rows, (r) => [r.rating]),
      energy: countBy(rows, (r) => [r.energy]),
    };
  }
  return invoke<Facets>("library_facets", { query });
}

/** Langues des morceaux : « set » remplace, « add » ajoute, « remove » retire. */
export async function tracksSetLanguages(ids: number[], languages: string[], mode: "set" | "add" | "remove"): Promise<number> {
  if (!inTauri) {
    for (const id of ids) {
      const r = previewRows[id - 1];
      if (!r) continue;
      r.languages = mode === "set" ? [...languages] : mode === "add" ? [...new Set([...r.languages, ...languages])] : r.languages.filter((l) => !languages.includes(l));
    }
    return ids.length;
  }
  return invoke<number>("tracks_set_languages", { ids, languages, mode });
}

export async function libraryRows(ids: number[]): Promise<TrackRow[]> {
  if (!inTauri) return ids.map((id) => previewRows[id - 1]).filter(Boolean);
  return invoke<TrackRow[]>("library_rows", { ids });
}

export async function libraryRoots(): Promise<RootInfo[]> {
  if (!inTauri)
    return [
      { id: 1, volumeId: 1, volumeLabel: "MUSIQUE", relPath: "Musique", path: "E:\\Musique", online: true, kind: "library", trackCount: 2000 },
    ];
  return invoke<RootInfo[]>("library_roots");
}

export async function libraryVolumes(): Promise<VolumeStatus[]> {
  if (!inTauri) return [{ id: 1, label: "MUSIQUE", online: true, mount: "E:\\" }];
  return invoke<VolumeStatus[]>("library_volumes");
}

export async function libraryAddRoot(path: string, kind = "library"): Promise<number> {
  return invoke<number>("library_add_root", { path, kind });
}

export async function libraryRemoveRoot(id: number): Promise<void> {
  await invoke("library_remove_root", { id });
}

export async function libraryRescan(): Promise<void> {
  if (!inTauri) return;
  await invoke("library_rescan");
}

export async function tasksList(): Promise<TaskInfo[]> {
  if (!inTauri) return [];
  return invoke<TaskInfo[]>("tasks_list");
}

export async function taskCancel(id: number): Promise<void> {
  await invoke("task_cancel", { id });
}

/** Choix d'un dossier dans la fenêtre native du système. */
export async function pickFolder(title: string): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true, multiple: false, title });
  return typeof r === "string" ? r : null;
}

export function onEvent<T>(name: string, handler: (payload: T) => void): () => void {
  if (!inTauri) {
    // Aperçu navigateur : événements simulés (« demo:<nom> » sur la fenêtre).
    const h = (e: Event) => handler((e as CustomEvent<T>).detail);
    window.addEventListener(`demo:${name}`, h);
    return () => window.removeEventListener(`demo:${name}`, h);
  }
  let un: UnlistenFn | null = null;
  let cancelled = false;
  void listen<T>(name, (e) => handler(e.payload)).then((f) => {
    if (cancelled) f();
    else un = f;
  });
  return () => {
    cancelled = true;
    un?.();
  };
}

/** Morceaux lus pour le panneau de détail ; les actions, elles, lisent toute la sélection. */
export const DETAIL_ROWS = 5000;

/** Fiches de tous ces morceaux, par paquets (le cœur en rend 1 000 au plus par demande). */
export async function rowsFor(ids: number[], stale: () => boolean = () => false): Promise<TrackRow[]> {
  const out: TrackRow[] = [];
  for (let i = 0; i < ids.length && !stale(); i += 1000) out.push(...(await libraryRows(ids.slice(i, i + 1000))));
  return out;
}
