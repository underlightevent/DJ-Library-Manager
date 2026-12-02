/** Lecteur audio : ordres envoyés au cœur, état reçu par l'événement « player:state ». */
import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";

export interface PlayerState {
  trackId: number | null;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  volume: number;
  ended: boolean;
  error: string | null;
  /** Extrait d'un titre de l'écran Sorties (pas un fichier de la bibliothèque). */
  external?: ExternalTrack | null;
}

export interface ExternalTrack {
  key: string;
  title: string;
  version: string | null;
  artists: string[];
  coverUrl: string | null;
  service: string;
}

export const initialPlayerState: PlayerState = {
  trackId: null,
  playing: false,
  positionMs: 0,
  durationMs: 0,
  volume: 0.8,
  ended: false,
  error: null,
};

export async function playerLoad(id: number, autoplay = true): Promise<void> {
  if (!inTauri) {
    // Aperçu navigateur : le lecteur fait comme s'il jouait le morceau.
    const detail: PlayerState = { ...initialPlayerState, trackId: id, playing: autoplay, durationMs: 240000, positionMs: 30000 };
    window.dispatchEvent(new CustomEvent("demo:player:state", { detail }));
    return;
  }
  await invoke("player_load", { id, autoplay });
}

export function playerCommand(action: "play" | "pause" | "stop" | "seek" | "volume", value?: number) {
  if (!inTauri) return;
  void invoke("player_command", { action, value: value ?? null });
}

export async function playerState(): Promise<PlayerState> {
  if (!inTauri) return initialPlayerState;
  return invoke<PlayerState>("player_state");
}

export async function waveform(id: number): Promise<number[] | null> {
  if (!inTauri) {
    // Aperçu navigateur : onde factice
    return Array.from({ length: 1000 }, (_, i) => Math.round(120 + 100 * Math.sin(i / 23) * Math.cos(i / 97)));
  }
  return invoke<number[] | null>("waveform", { id });
}

/** Fichiers audio ouverts depuis l'ordinateur (double-clic, « Ouvrir avec »), en attente. */
export async function openedFilesTake(): Promise<string[]> {
  if (!inTauri) return [];
  return invoke<string[]>("opened_files_take");
}

/** Lit un fichier ouvert depuis l'ordinateur : le morceau de la bibliothèque, sinon lecture directe. */
export async function openFilePlay(path: string): Promise<{ id: number | null; title: string }> {
  if (!inTauri) return { id: null, title: path };
  return invoke("open_file_play", { path });
}

/** Ouvre les réglages « Applications par défaut » de Windows (false ailleurs). */
export async function openDefaultApps(): Promise<boolean> {
  if (!inTauri) return false;
  return invoke<boolean>("open_default_apps");
}
