import { invoke } from "./invoke";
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

/** Genre de la liste (Réglages › Genres) le plus proche d'un genre venu d'ailleurs, sinon null. */
export async function genreNearest(input: string): Promise<string | null> {
  if (!inTauri) {
    const names = demo.map((g) => g.name);
    return catalogGenre(input, names) ?? names.filter((g) => input.toLowerCase().includes(g.toLowerCase())).sort((x, y) => y.length - x.length)[0] ?? null;
  }
  return invoke<string | null>("genre_nearest", { input });
}

// ---------- Arborescence (lot A3) ----------

export interface GenreNode {
  name: string;
  parent: string | null;
  /** Morceaux de ce genre exactement. */
  count: number;
  /** Morceaux du genre et de ses sous-genres. */
  total: number;
}

export interface GenreProposal {
  genre: string;
  parent: string;
  /** « taxonomy » ou « name ». */
  reason: string;
  count: number;
}

let demoTree: Record<string, string> = { "Deep House": "House" };
let demoRefused: string[] = [];

export async function genreTree(): Promise<GenreNode[]> {
  if (!inTauri) {
    const counts = new Map(demo.map((g) => [g.name, g.count]));
    const desc = (g: string): string[] => [g, ...Object.entries(demoTree).filter(([, p]) => p === g).flatMap(([c]) => desc(c))];
    return demo.map((g) => ({ name: g.name, parent: demoTree[g.name] ?? null, count: g.count, total: desc(g.name).reduce((s, d) => s + (counts.get(d) ?? 0), 0) }));
  }
  return invoke<GenreNode[]>("genre_tree");
}

export async function genreSetParent(genre: string, parent: string | null): Promise<void> {
  if (!inTauri) {
    if (parent) demoTree[genre] = parent;
    else delete demoTree[genre];
    demoTree = { ...demoTree };
    return;
  }
  return invoke<void>("genre_set_parent", { genre, parent });
}

export async function genreProposals(): Promise<GenreProposal[]> {
  if (!inTauri) {
    const all: GenreProposal[] = [
      { genre: "Afro House", parent: "House", reason: "taxonomy", count: 35 },
      { genre: "Melodic Techno", parent: "Techno", reason: "name", count: 20 },
    ];
    return all.filter((p) => !demoTree[p.genre] && !demoRefused.includes(`${p.genre}>${p.parent}`));
  }
  return invoke<GenreProposal[]>("genre_proposals");
}

export async function genreAccept(pairs: [string, string][]): Promise<number> {
  if (!inTauri) {
    for (const [g, p] of pairs) demoTree[g] = p;
    demoTree = { ...demoTree };
    return pairs.length;
  }
  return invoke<number>("genre_accept", { pairs });
}

export async function genreRefuse(genre: string, parent: string): Promise<void> {
  if (!inTauri) {
    demoRefused = [...demoRefused, `${genre}>${parent}`];
    return;
  }
  return invoke<void>("genre_refuse", { genre, parent });
}

export async function genreTreeExport(): Promise<string> {
  if (!inTauri) return JSON.stringify({ tree: demoTree });
  return invoke<string>("genre_tree_export");
}

export async function genreTreeImport(json: string): Promise<number> {
  if (!inTauri) return 0;
  return invoke<number>("genre_tree_import", { json });
}
