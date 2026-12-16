/** Modification des tags, historique (annuler / rétablir) et pochettes. */
import { invoke } from "./invoke";
import { inTauri } from "./api";

export interface CoverData {
  mime: string;
  /** base64 */
  data: string;
}

/** Champs à modifier. Absent : inchangé ; null : vidé. */
export interface Changes {
  title?: string | null;
  version?: string | null;
  artists?: string[];
  album?: string | null;
  year?: number | null;
  genre?: string | null;
  bpm?: number | null;
  key?: string | null;
  rating?: number;
  cover?: CoverData | null;
}

export interface EditFailure {
  trackId: number;
  fileName: string;
  code: string;
  message: string;
}

export interface EditReport {
  batchId: number | null;
  ok: number;
  failures: EditFailure[];
}

export interface HistoryResult {
  report: EditReport;
  label: string | null;
}

export interface PreparedCover {
  cover: CoverData;
  width: number;
  height: number;
  notSquare: boolean;
  preview: string;
}

export const EDITABLE_FIELDS = ["title", "version", "artists", "album", "year", "genre", "bpm", "key", "rating", "cover"] as const;
export type EditableField = (typeof EDITABLE_FIELDS)[number];

export async function tracksEdit(ids: number[], changes: Changes): Promise<EditReport> {
  if (!inTauri) return { batchId: null, ok: ids.length, failures: [] };
  return invoke<EditReport>("tracks_edit", { ids, changes });
}

export async function tracksEditEach(items: [number, Changes][], label: string): Promise<EditReport> {
  if (!inTauri) return { batchId: null, ok: items.length, failures: [] };
  return invoke<EditReport>("tracks_edit_each", { items, label });
}

export async function tracksSetLock(ids: number[], field: EditableField, locked: boolean): Promise<void> {
  if (!inTauri) return;
  await invoke("tracks_set_lock", { ids, field, locked });
}

export async function historyApply(redo: boolean, batch?: number): Promise<HistoryResult> {
  if (!inTauri) return { report: { batchId: null, ok: 0, failures: [] }, label: null };
  return invoke<HistoryResult>("history_apply", { batch: batch ?? null, redo });
}

export async function trackCover(id: number, size = 600): Promise<string | null> {
  if (!inTauri) return null;
  return invoke<string | null>("track_cover", { id, size });
}

export interface CoverEdit {
  x: number;
  y: number;
  w: number;
  h: number;
  rotate: number;
}

export async function coverPrepare(source: { path?: string; data?: string }, edit?: CoverEdit): Promise<PreparedCover> {
  return invoke<PreparedCover>("cover_prepare", { path: source.path ?? null, data: source.data ?? null, edit: edit ?? null });
}

/** Image d'un fichier local, pour l'éditeur de recadrage. */
export async function imageData(path: string): Promise<string> {
  return invoke<string>("image_data", { path });
}

export async function libraryGenres(): Promise<string[]> {
  if (!inTauri) return ["Techno", "House", "Trance"];
  return invoke<string[]>("library_genres");
}

export const IMAGE_EXTENSIONS = ["jpg", "jpeg", "png", "webp", "gif", "bmp"];

export function isImagePath(p: string): boolean {
  const ext = p.split(".").pop()?.toLowerCase() ?? "";
  return IMAGE_EXTENSIONS.includes(ext);
}

/** Choix d'une image dans la fenêtre native du système. */
export async function pickImage(title: string): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ multiple: false, title, filters: [{ name: "Images", extensions: IMAGE_EXTENSIONS }] });
  return typeof r === "string" ? r : null;
}

/** Remet des morceaux de dossiers cloud « en ligne seulement » (0.9.40). */
export async function cloudFree(ids: number[]): Promise<number> {
  if (!inTauri) return 0;
  return invoke<number>("cloud_free", { ids });
}

/** Image d'une adresse web (copiée depuis un navigateur), en base64. */
export async function coverFromUrl(url: string): Promise<string> {
  return invoke<string>("cover_from_url", { url });
}

/** Adresse d'image du presse-papiers (texte commençant par http), sinon null. */
export async function clipboardImageUrl(): Promise<string | null> {
  try {
    const text = (await navigator.clipboard.readText()).trim();
    return /^https?:\/\/\S+$/i.test(text) ? text : null;
  } catch {
    return null;
  }
}

/** Image du presse-papiers (base64), si le presse-papiers contient une image. */
export async function clipboardImage(): Promise<string | null> {
  try {
    const items = await navigator.clipboard.read();
    for (const item of items) {
      const type = item.types.find((t) => t.startsWith("image/"));
      if (!type) continue;
      const blob = await item.getType(type);
      const buf = new Uint8Array(await blob.arrayBuffer());
      let bin = "";
      for (let i = 0; i < buf.length; i += 0x8000) bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
      return btoa(bin);
    }
  } catch {
    /* accès refusé ou pas d'image */
  }
  return null;
}

/** Aperçu de la nouvelle présentation du titre : [nombre de morceaux, exemples]. */
export async function titleFormatPreview(): Promise<[number, string[]]> {
  if (!inTauri) return [1234, ["Artiste - Titre (Extended Mix)", "Autre artiste - Morceau (Original Mix)"]];
  return invoke<[number, string[]]>("title_format_preview");
}

/** Réécrit le champ titre de tous les fichiers selon les réglages (annulable par Ctrl+Z). */
export async function titleFormatApply(): Promise<EditReport> {
  if (!inTauri) return { batchId: null, ok: 1234, failures: [] };
  return invoke<EditReport>("title_format_apply");
}

export interface ArtistFix {
  id: number;
  fileName: string;
  current: string[];
  proposed: string[];
}

/** Artistes ayant perdu un « s » à cause d'un défaut corrigé en 0.9.46 (rien n'est écrit). */
export async function artistsRepairList(): Promise<ArtistFix[]> {
  if (!inTauri) return [{ id: 1, fileName: "Kungs - This Girl.mp3", current: ["Kung", "Cookin' On 3 Burners"], proposed: ["Kungs", "Cookin' On 3 Burners"] }];
  return invoke<ArtistFix[]>("artists_repair_list");
}
