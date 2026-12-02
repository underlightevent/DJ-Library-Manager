import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";

export interface Channel {
  gain: number;
  low: number;
  mid: number;
  high: number;
  filter: number;
  fader: number;
}

export interface DeckState {
  id: number | null;
  pos: number;
  duration: number;
  bpmOrig: number | null;
  bpm: number | null;
  tempo: number;
  keylock: boolean;
  playing: boolean;
  cue: number;
  looping: [number, number] | null;
  grid: { start: number; bpm: number } | null;
  gridSource: "rekordbox" | "manual" | "tag" | "analysis" | "none" | null;
  ch: Channel;
  pfl: boolean;
  stretching: boolean;
  /** Analyse automatique du BPM et de la tonalité en cours. */
  analyzing: boolean;
  /** Tonalité (tag, sinon analyse). */
  key: string | null;
  /** Recalage en direct en cours (−0,08 à +0,08). */
  bend: number;
  exit: number | null;
  entry: number | null;
}

export interface StudioState {
  a: DeckState;
  b: DeckState;
  xfader: number;
  sharp: boolean;
  master: number;
  vu: [number, number, number];
  recording: boolean;
  gestures: number;
  armed: boolean;
  canCue: boolean;
  prepared: boolean;
}

export interface TransitionInfo {
  id: number;
  aId: number;
  bId: number;
  aTitle: string;
  bTitle: string;
  rating: number;
  comment: string;
  updatedAt: number;
}

const ch: Channel = { gain: 1, low: 1, mid: 1, high: 1, filter: 0, fader: 1 };
const deck = (id: number | null): DeckState => ({ id, pos: 32, duration: 360, bpmOrig: 124, bpm: 124, tempo: 1, keylock: true, playing: false, cue: 0, looping: null, grid: { start: 0.1, bpm: 124 }, gridSource: "tag", ch, pfl: false, stretching: false, analyzing: false, key: "Am", bend: 0, exit: 300, entry: 0.1 });
let demo: StudioState = { a: deck(null), b: deck(null), xfader: 0, sharp: false, master: 0.9, vu: [0, 0, 0], recording: false, gestures: 0, armed: false, canCue: false, prepared: false };

export async function studioState(): Promise<StudioState> {
  if (!inTauri) return demo;
  return invoke<StudioState>("studio_state");
}
export async function studioLoad(d: "a" | "b", id: number): Promise<void> {
  if (!inTauri) {
    demo = { ...demo, [d]: deck(id) };
    return;
  }
  return invoke("studio_load", { deck: d, id });
}
export async function studioDeck(d: "a" | "b", action: string, value?: number): Promise<void> {
  if (!inTauri) {
    const k = demo[d];
    if (action === "toggle") demo = { ...demo, [d]: { ...k, playing: !k.playing } };
    if (action === "tempo") demo = { ...demo, [d]: { ...k, tempo: value ?? 1, bpm: (k.bpmOrig ?? 0) * (value ?? 1) } };
    return;
  }
  return invoke("studio_deck", { deck: d, action, value: value ?? null });
}
export async function studioSet(ctl: string, value: number): Promise<void> {
  if (!inTauri) {
    if (ctl === "xfader") demo = { ...demo, xfader: value };
    return;
  }
  return invoke("studio_set", { ctl, value });
}
export async function studioPrepare(bars: number): Promise<void> {
  if (!inTauri) {
    demo = { ...demo, prepared: true, armed: true };
    return;
  }
  return invoke("studio_prepare", { bars });
}
export async function studioReplay(record: boolean): Promise<void> {
  if (!inTauri) {
    demo = { ...demo, recording: record };
    return;
  }
  return invoke("studio_replay", { record });
}
export async function studioStop(): Promise<void> {
  if (!inTauri) return;
  return invoke("studio_stop");
}
export async function studioWaveform(d: "a" | "b"): Promise<number[]> {
  if (!inTauri)
    // Aperçu navigateur : crête puis rouge, vert, bleu toutes les 10 ms.
    return Array.from({ length: 36000 }, (_, i) => {
      const k = (i / 50) % 4 < 1;
      return [Math.round(120 + 100 * Math.sin(i / 40) * Math.sin(i / 900)), k ? 240 : 90, 60 + Math.round(120 * Math.abs(Math.sin(i / 700))), 60 + Math.round(150 * Math.abs(Math.sin(i / 230)))];
    }).flat();
  return invoke<number[]>("studio_waveform", { deck: d });
}
export async function studioGrid(d: "a" | "b", start: number, bpm: number): Promise<void> {
  if (!inTauri) return;
  return invoke("studio_grid", { deck: d, start, bpm });
}
export async function studioSave(rating: number, comment: string): Promise<number> {
  if (!inTauri) return 1;
  return invoke<number>("studio_save", { rating, comment });
}
export async function studioOpen(id: number): Promise<void> {
  if (!inTauri) return;
  return invoke("studio_open", { id });
}
export async function studioTransitions(trackId: number): Promise<TransitionInfo[]> {
  if (!inTauri) return [];
  return invoke<TransitionInfo[]>("studio_transitions", { trackId });
}
export async function studioExport(id: number, path: string): Promise<void> {
  if (!inTauri) return;
  return invoke("studio_export", { id, path });
}
