import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";

/** Catalogue des genres (Réglages › Genres). */
export interface GenreInfo {
  name: string;
  count: number;
}

let demo: GenreInfo[] = ["Afro House", "Deep House", "Drum & Bass", "House", "Melodic Techno", "Techno", "Trance"].map((name, i) => ({ name, count: 40 - i * 5 }));

export async function genresList(): Promise<GenreInfo[]> {
  if (!inTauri) return [...demo];
  return invoke<GenreInfo[]>("genres_list");
}

export async function genreAdd(name: string): Promise<string> {
  if (!inTauri) {
    const n = name.trim();
    const found = demo.find((g) => g.name.toLowerCase() === n.toLowerCase());
    if (found) return found.name;
    demo = [...demo, { name: n, count: 0 }].sort((a, b) => a.name.localeCompare(b.name));
    return n;
  }
  return invoke<string>("genre_add", { name });
}

export async function genreRename(old: string, name: string, apply: boolean): Promise<number> {
  if (!inTauri) {
    demo = demo.filter((g) => g.name !== old);
    await genreAdd(name);
    return 0;
  }
  return invoke<number>("genre_rename", { old, new: name, apply });
}

export async function genreDelete(name: string): Promise<void> {
  if (!inTauri) {
    demo = demo.filter((g) => g.name !== name);
    return;
  }
  return invoke<void>("genre_delete", { name });
}

/** Écriture du catalogue pour une saisie (sans tenir compte des majuscules ni des accents), sinon null. */
export function catalogGenre(input: string, catalog: string[]): string | null {
  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").trim().toLowerCase();
  const f = fold(input);
  return catalog.find((g) => fold(g) === f) ?? null;
}
