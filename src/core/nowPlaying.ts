// Morceau en cours de lecture, partagé avec les tableaux sans repasser par toutes les
// propriétés (0.9.40). Seules les deux lignes concernées (ancienne et nouvelle) se redessinent.
import { useSyncExternalStore } from "react";

let current: number | null = null;
let playing = false;
const listeners = new Set<() => void>();

export function setNowPlaying(id: number | null, isPlaying: boolean) {
  if (id === current && isPlaying === playing) return;
  current = id;
  playing = isPlaying;
  listeners.forEach((l) => l());
}

function subscribe(l: () => void) {
  listeners.add(l);
  return () => listeners.delete(l);
}

/** « playing » (lecture), « paused » (morceau chargé en pause) ou null. */
export function useNowPlaying(id: number): "playing" | "paused" | null {
  return useSyncExternalStore(subscribe, () => (current === id ? (playing ? "playing" : "paused") : null));
}
