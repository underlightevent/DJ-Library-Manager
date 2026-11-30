import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { inTauri } from "./api";
import { onEvent } from "./library";

/** État de la lecture continue (lot C2). */
export interface ContinuousStatus {
  active: boolean;
  current: number | null;
  next: number | null;
  nextReady: boolean;
  /** À venir, le suivant en premier. */
  queue: number[];
  positionMs: number;
  durationMs: number;
  fadeMs: number;
  /** « fade », « filter », « echo », « cut ». */
  kind: string;
  matchBpm: boolean;
  /** Vitesse du morceau en cours (1 = tempo d'origine, autre pendant un calage). */
  rate: number;
  skipped: [number, string][];
  output: string;
  stopping: boolean;
}

export const idleStatus: ContinuousStatus = {
  active: false,
  current: null,
  next: null,
  nextReady: false,
  queue: [],
  positionMs: 0,
  durationMs: 0,
  fadeMs: 6000,
  kind: "fade",
  matchBpm: true,
  rate: 1,
  skipped: [],
  output: "",
  stopping: false,
};

// Aperçu navigateur : une lecture continue simulée.
let demo: ContinuousStatus = { ...idleStatus };
const demoListeners = new Set<(s: ContinuousStatus) => void>();
const demoEmit = () => demoListeners.forEach((f) => f({ ...demo }));

export async function continuousStart(ids: number[]): Promise<void> {
  if (!inTauri) {
    demo = { ...idleStatus, active: true, current: ids[0] ?? null, next: ids[1] ?? null, nextReady: true, queue: ids.slice(1), durationMs: 240000, positionMs: 30000 };
    demoEmit();
    return;
  }
  return invoke("continuous_start", { ids });
}

/** `at` : 0 = lire ensuite ; null = à la fin. */
export async function continuousAdd(ids: number[], at: number | null): Promise<void> {
  if (!inTauri) {
    const q = [...demo.queue];
    q.splice(at ?? q.length, 0, ...ids);
    demo = { ...demo, queue: q, next: q[0] ?? null };
    demoEmit();
    return;
  }
  return invoke("continuous_add", { ids, at });
}

/** Index dans la file à venir, hors morceau suivant déjà préparé. */
export async function continuousRemove(index: number): Promise<void> {
  if (!inTauri) return;
  return invoke("continuous_remove", { index });
}

export async function continuousMove(from: number, to: number): Promise<void> {
  if (!inTauri) return;
  return invoke("continuous_move", { from, to });
}

export async function continuousSkip(): Promise<void> {
  if (!inTauri) return;
  return invoke("continuous_skip");
}

export async function continuousStop(): Promise<void> {
  if (!inTauri) {
    demo = { ...idleStatus };
    demoEmit();
    return;
  }
  return invoke("continuous_stop");
}

export async function continuousFade(ms: number): Promise<void> {
  if (!inTauri) return;
  return invoke("continuous_fade", { ms });
}

/** Type de transition et calage des tempos. */
export async function continuousOptions(kind: string, matchBpm: boolean): Promise<void> {
  if (!inTauri) return;
  return invoke("continuous_options", { kind, matchBpm });
}

export async function audioOutputs(): Promise<string[]> {
  if (!inTauri) return ["Haut-parleurs", "Casque USB"];
  return invoke<string[]>("audio_outputs");
}

export async function audioSetHeadphone(name: string | null): Promise<void> {
  if (!inTauri) return;
  return invoke("audio_set_headphone", { name });
}

export async function appQuitConfirmed(): Promise<void> {
  if (!inTauri) return;
  return invoke("app_quit_confirmed");
}

/** État de la lecture continue, mis à jour par le cœur. */
export function useContinuous(): ContinuousStatus {
  const [s, setS] = useState<ContinuousStatus>(inTauri ? idleStatus : demo);
  useEffect(() => {
    if (!inTauri) {
      demoListeners.add(setS);
      return () => void demoListeners.delete(setS);
    }
    void invoke<ContinuousStatus>("continuous_status").then(setS).catch(() => {});
    return onEvent<ContinuousStatus>("continuous:state", setS);
  }, []);
  return s;
}
