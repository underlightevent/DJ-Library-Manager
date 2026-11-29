import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";

/** Logiciels DJ proposés à l'export (Réglages › Mes logiciels DJ). */
export const DJ_SOFTWARE = ["rekordbox", "serato", "traktor", "virtualdj", "engine"] as const;
export type DjSoftware = (typeof DJ_SOFTWARE)[number];

/** Logiciels choisis (réglage « dj_software », séparés par des virgules ; par défaut Rekordbox). */
export function chosenSoftware(values: Record<string, string>): DjSoftware[] {
  const raw = values.dj_software ?? "rekordbox";
  return raw
    .split(",")
    .map((s) => s.trim())
    .filter((s): s is DjSoftware => (DJ_SOFTWARE as readonly string[]).includes(s));
}

export interface SeratoResult {
  written: string[];
  tracks: number;
  missing: string[];
}

export async function exportSerato(ids: number[], name: string): Promise<SeratoResult> {
  if (!inTauri) return { written: [`E:\\_Serato_\\Subcrates\\${name}.crate`], tracks: ids.length, missing: [] };
  return invoke<SeratoResult>("export_serato", { ids, name });
}

export async function exportTraktor(ids: number[], name: string, path: string): Promise<number> {
  if (!inTauri) return ids.length;
  return invoke<number>("export_traktor", { ids, name, path });
}

export async function exportVirtualdj(ids: number[], name: string): Promise<string> {
  if (!inTauri) return `C:\\Users\\moi\\Documents\\VirtualDJ\\Playlists\\${name}.m3u`;
  return invoke<string>("export_virtualdj", { ids, name });
}
