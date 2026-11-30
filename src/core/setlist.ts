import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";
import type { Range } from "./library";

export interface Weights {
  harmony: number;
  bpm: number;
  curve: number;
  rating: number;
  favorite: number;
  remix: number;
  version: number;
  genreShare: number;
}

export interface Criteria {
  minutes: number;
  startTime: string | null;
  genres: string[];
  genreShare: [string, number][];
  years: Range | null;
  languages: string[];
  minRating: number;
  sources: number[];
  favArtists: string[];
  favTitles: { id: number; kind: "must" | "prefer" }[];
  banGenres: string[];
  banArtists: string[];
  banTitles: number[];
  banLowQuality: boolean;
  banRecentDays: number | null;
  banOverplayed: number | null;
  rhythm: "progressive" | "dynamic" | "stable" | "custom";
  periodMin: number;
  customCurve: number[];
  remixes: "avoid" | "neutral" | "favor";
  versions: "extended" | "radio" | "any";
  bpmMin: number | null;
  bpmMax: number | null;
  maxGapPct: number;
  harmony: "strict" | "soft" | "ignore";
  artistEvery: number;
  genreRun: number;
  seed: number;
  mixOverlapS: number;
  weights: Weights;
  locked: [number, number][];
}

export const defaultCriteria: Criteria = {
  minutes: 120,
  startTime: null,
  genres: [],
  genreShare: [],
  years: null,
  languages: [],
  minRating: 0,
  sources: [],
  favArtists: [],
  favTitles: [],
  banGenres: [],
  banArtists: [],
  banTitles: [],
  banLowQuality: true,
  banRecentDays: 14,
  banOverplayed: 30,
  rhythm: "progressive",
  periodMin: 30,
  customCurve: [3, 4, 5, 6, 7, 8, 9, 7],
  remixes: "neutral",
  versions: "any",
  bpmMin: null,
  bpmMax: null,
  maxGapPct: 6,
  harmony: "strict",
  artistEvery: 10,
  genreRun: 4,
  seed: 1,
  mixOverlapS: 0,
  weights: { harmony: 0.25, bpm: 0.2, curve: 0.3, rating: 0.1, favorite: 0.15, remix: 0.1, version: 0.05, genreShare: 0.15 },
  locked: [],
};

export interface Transition {
  key: "same" | "compatible" | "close" | "clash" | "unknown";
  bpmGapPct: number | null;
  weak: boolean;
}

export interface SetItem {
  id: number;
  startMs: number;
  targetBpm: number;
  targetEnergy: number;
  bpm: number | null;
  energy: number | null;
  transition: Transition | null;
  reasons: string[];
}

export interface SetAlert {
  kind: string;
  index: number | null;
  id: number | null;
}

export interface Generated {
  ids: number[];
  items: SetItem[];
  alerts: SetAlert[];
  totalMs: number;
  targetMs: number;
  bpmMin: number;
  bpmMax: number;
  seed: number;
  pool: number;
}

export interface Saved {
  criteria: Criteria;
  versions: { label: string; at: number; tracks: { id: number; a: string; t: string }[] }[];
}

function demo(c: Criteria): Generated {
  const n = Math.round(c.minutes / 5);
  const items: SetItem[] = Array.from({ length: n }, (_, i) => {
    const t = i / Math.max(1, n - 1);
    return {
      id: ((i * 7 + c.seed * 13) % 1900) + 1,
      startMs: i * 300000,
      targetBpm: 118 + 12 * t,
      targetEnergy: 3 + 6 * t,
      bpm: 118 + 12 * t + ((i % 3) - 1),
      energy: Math.round(3 + 6 * t),
      transition: i === 0 ? null : { key: i % 7 === 0 ? "clash" : i % 2 ? "compatible" : "same", bpmGapPct: 1.2, weak: i % 7 === 0 },
      reasons: i % 5 === 0 ? ["curve", "rating"] : ["curve"],
    };
  });
  return { ids: items.map((x) => x.id), items, alerts: items.filter((x) => x.transition?.weak).map((x, k) => ({ kind: "weak_transition", index: k, id: x.id })), totalMs: n * 300000, targetMs: c.minutes * 60000, bpmMin: 118, bpmMax: 130, seed: c.seed, pool: 2000 };
}

export async function setlistGenerate(criteria: Criteria): Promise<Generated> {
  if (!inTauri) return demo(criteria);
  return invoke<Generated>("setlist_generate", { criteria });
}

export async function setlistAnalyze(criteria: Criteria, ids: number[], bpmMin: number, bpmMax: number): Promise<Generated> {
  if (!inTauri) {
    const g = demo(criteria);
    return { ...g, ids, items: ids.map((id, i) => ({ ...(g.items[i] ?? g.items[0]), id })) };
  }
  return invoke<Generated>("setlist_analyze", { criteria, ids, bpmMin, bpmMax });
}

export async function setlistAlternatives(criteria: Criteria, ids: number[], index: number): Promise<number[]> {
  if (!inTauri) return [1500, 1501, 1502, 1503, 1504];
  return invoke<number[]>("setlist_alternatives", { criteria, ids, index });
}

export async function setlistSave(id: number | null, name: string, criteria: Criteria, ids: number[], label: string): Promise<number> {
  if (!inTauri) return id ?? 99;
  return invoke<number>("setlist_save", { id, name, criteria, ids, label });
}

export async function setlistLoad(id: number): Promise<Saved | null> {
  if (!inTauri) return null;
  return invoke<Saved | null>("setlist_load", { id });
}
