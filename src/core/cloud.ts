import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";

/** Services cloud proposés (dossier de leur application officielle). */
export const CLOUD_PROVIDERS = ["gdrive", "onedrive", "dropbox", "icloud", "nas", "other"] as const;
export type CloudProvider = (typeof CLOUD_PROVIDERS)[number];

export interface Merged {
  tracks: number;
  tags: number;
  playlists: number;
  analyses: number;
}

export interface SyncStatus {
  roots: number;
  /** Autres ordinateurs vus : [nom, date de leur dernier envoi (s)]. */
  computers: [string, number][];
  lastSync: number;
  merged: Merged;
  error: string | null;
}

export async function cloudDetect(path: string): Promise<CloudProvider> {
  if (!inTauri) return "onedrive";
  return invoke<CloudProvider>("cloud_detect", { path });
}

export async function libraryAddCloudRoot(path: string, provider: CloudProvider): Promise<number> {
  if (!inTauri) return 1;
  return invoke<number>("library_add_cloud_root", { path, provider });
}

export async function cloudSync(now: boolean): Promise<SyncStatus> {
  if (!inTauri)
    return { roots: 1, computers: [["PORTABLE-STUDIO", Math.floor(Date.now() / 1000) - 300]], lastSync: Math.floor(Date.now() / 1000), merged: { tracks: 0, tags: 0, playlists: 0, analyses: 0 }, error: null };
  return invoke<SyncStatus>("cloud_sync", { now });
}
