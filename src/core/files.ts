import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";

/** Fichier texte choisi par l'utilisateur (import d'un profil, d'un arbre…). */
export async function pickTextFile(title: string, ext: string): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title, multiple: false, directory: false, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
  return typeof r === "string" ? r : null;
}

export async function readTextFile(path: string): Promise<string> {
  return invoke<string>("text_file_read", { path });
}

export async function writeTextFile(path: string, content: string): Promise<void> {
  if (!inTauri) return;
  return invoke<void>("text_file_write", { path, content });
}
