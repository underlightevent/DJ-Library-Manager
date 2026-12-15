/**
 * Appel au moteur (Rust) avec suivi des appels en cours.
 *
 * Toutes les fonctions de l'interface passent par ici plutôt que par l'`invoke` de Tauri : on sait
 * ainsi à tout moment si le moteur travaille encore pour nous. Un appel qui dure plus d'une seconde
 * fait apparaître l'indicateur « Travail en cours » (voir `BusyIndicator`), pour que l'on voie que
 * le logiciel n'a pas planté pendant une opération longue sans fenêtre de progression.
 */
import { invoke as tauriInvoke, type InvokeArgs } from "@tauri-apps/api/core";
import { isQuiet } from "./busy";

/** Au-delà, l'appel est noté dans le journal (nom de l'opération seulement) pour un diagnostic. */
const SLOW_MS = 30_000;

let nextId = 1;
const pending = new Map<number, { cmd: string; since: number }>();
const listeners = new Set<() => void>();

function changed() {
  for (const l of listeners) l();
}

export async function invoke<T>(cmd: string, args?: InvokeArgs): Promise<T> {
  if (isQuiet(cmd)) return tauriInvoke<T>(cmd, args);
  const id = nextId++;
  const slow = setTimeout(() => {
    void tauriInvoke("log_message", { level: "warn", message: `Opération longue : ${cmd} (plus de ${SLOW_MS / 1000} s)` }).catch(() => {});
  }, SLOW_MS);
  pending.set(id, { cmd, since: Date.now() });
  changed();
  try {
    return await tauriInvoke<T>(cmd, args);
  } finally {
    clearTimeout(slow);
    pending.delete(id);
    changed();
  }
}

/** Appel en cours le plus ancien (heure de début), ou `null` si le moteur ne travaille pas pour nous. */
export function oldestPending(): { cmd: string; since: number } | null {
  let oldest: { cmd: string; since: number } | null = null;
  for (const p of pending.values()) if (!oldest || p.since < oldest.since) oldest = p;
  return oldest;
}

export function pendingCount(): number {
  return pending.size;
}

export function onPendingChange(l: () => void): () => void {
  listeners.add(l);
  return () => listeners.delete(l);
}
