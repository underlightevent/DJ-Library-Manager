/** Phase 8 : structure des morceaux, similaires, générateur de set, essai d'enchaînement,
 * DJ edit, séparation des pistes, détection des voix, contrôle de clé USB. */
import { invoke } from "./invoke";
import { inTauri } from "./api";

export interface Section {
  kind: "intro" | "build" | "drop" | "break" | "outro" | "main";
  startMs: number;
  endMs: number;
  startBar: number;
  bars: number;
}

export interface Cue {
  /** 0 = A, 1 = B… ; null = repère mémoire. */
  hot: number | null;
  name: string;
  ms: number;
}

export interface Structure {
  bpm: number;
  firstBeatMs: number;
  bars: number;
  sections: Section[];
  cues: Cue[];
  leadSilenceMs: number;
  tailSilenceMs: number;
  durationMs: number;
  timbre: number[];
  confidence: number;
  /** Modifiée à la main (outil Structure) : jamais remplacée par une analyse. */
  edited?: boolean;
  /** Grille à tempo variable : à partir de atMs, la grille passe à bpm. */
  tempoChanges?: { atMs: number; bpm: number }[];
}

export interface Similar {
  id: number;
  score: number;
  keyCompat: string | null;
  bpmDiff: number | null;
  sound: number | null;
}

export type Curve = "rise" | "plateau" | "wave" | "fall";

export interface SetPlan {
  minutes: number;
  curve: Curve;
  bpmMin: number | null;
  bpmMax: number | null;
  pool: number[];
  start: number | null;
}

export interface TransitionPlan {
  aFromMs: number;
  mixAtMs: number;
  mixMs: number;
  bFromMs: number;
  bSpeed: number;
  totalMs: number;
  bars: number;
  aSpeed?: number;
  mixBar?: number;
  bBar?: number;
  mixBpm?: number;
  afterBpm?: number;
  bAfterSpeed?: number;
  glideMs?: number;
  mixOutMs?: number;
}

/** Réglages d'un enchaînement (absents : calage automatique). Mesures comptées depuis 0. */
export interface MixOpts {
  bars?: number;
  mixBar?: number;
  bBar?: number;
  nudgeMs?: number;
  mixBpm?: number;
  afterBpm?: number;
  leadBars?: number;
  /** Échange des basses au milieu du mélange (0.9.40). */
  bassSwap?: boolean;
}

/** Origine du son d'un extrait : morceau complet, ou piste séparée. */
export type ClipSource = "full" | "drums" | "instruments" | "instrumental" | "vocals";

/** Extrait posé dans l'arrangeur du DJ edit. */
export interface Clip {
  source: ClipSource;
  /** Passage du morceau (ms). */
  startMs: number;
  endMs: number;
  /** Position dans le résultat (ms). */
  atMs: number;
  lane: number;
  reps: number;
  gainDb: number;
  fadeInMs: number;
  fadeOutMs: number;
  muted: boolean;
}

export interface Arrangement {
  clips: Clip[];
  /** BPM choisi pour l'edit : écrit dans le nouveau fichier seulement (absent : celui de l'original). */
  bpm?: number | null;
}

export interface EditResult {
  trackId: number;
  fileName: string;
  durationMs: number;
}

export interface StemsStatus {
  supported: boolean;
  installed: boolean;
  downloadBytes: number;
}

export type StemsKind = "instrumental" | "acapella" | "both" | "all";

export type UsbProfile = "old" | "nxs2" | "cdj3000";

export interface UsbIssue {
  path: string;
  kind: "unreadable" | "format" | "rate" | "depth" | "float" | "path_long" | "big_file" | "cover_heavy";
  detail: string;
}

export interface UsbReport {
  filesystem: string | null;
  filesystemOk: boolean | null;
  files: number;
  ok: number;
  issues: UsbIssue[];
  rekordboxExport: boolean;
  bytes: number;
}

// ---------- Aperçu navigateur ----------
const demoStructure = (id: number): Structure => {
  const bpm = 124 + (id % 5);
  const bar = 240_000 / bpm;
  const plan: [Section["kind"], number][] = [["intro", 16], ["build", 8], ["drop", 32], ["break", 16], ["drop", 32], ["outro", 16]];
  let b = 0;
  const sections = plan.map(([kind, bars]) => {
    const s = { kind, startMs: 120 + b * bar, endMs: 120 + (b + bars) * bar, startBar: b, bars };
    b += bars;
    return s;
  });
  return {
    bpm,
    firstBeatMs: 120,
    bars: b,
    sections,
    cues: [
      { hot: 0, name: "start", ms: 120 },
      { hot: 1, name: "drop", ms: sections[2].startMs },
      { hot: 2, name: "break", ms: sections[3].startMs },
      { hot: 3, name: "outro", ms: sections[5].startMs },
    ],
    leadSilenceMs: 110,
    tailSilenceMs: 2400,
    durationMs: 120 + b * bar + 2400,
    timbre: [],
    confidence: id % 3 === 0 ? 0.1 : 0.7,
  };
};

export async function structureRun(ids: number[] | null): Promise<boolean> {
  if (!inTauri) return true;
  return invoke<boolean>("structure_run", { ids });
}

export async function structureGet(id: number): Promise<Structure | null> {
  if (!inTauri) return id % 4 === 3 ? null : demoStructure(id);
  return invoke<Structure | null>("structure_get", { id });
}

export async function similarTracks(id: number, limit = 30): Promise<Similar[]> {
  if (!inTauri)
    return Array.from({ length: 12 }, (_, i) => ({ id: ((id + i * 7) % 40) + 1, score: 92 - i * 4, keyCompat: ["same", "adjacent", "relative", "clash"][i % 4], bpmDiff: (i % 5) - 2, sound: 80 - i * 3 }));
  return invoke<Similar[]>("similar_tracks", { id, limit });
}

/** Bouton « Titres similaires » du lecteur : même artiste, genre et année proches. */
export async function similarPlay(id: number): Promise<number[]> {
  if (!inTauri) return Array.from({ length: 12 }, (_, i) => ((id + 7 + i * 7) % 90) + 1).filter((x) => x !== id);
  return invoke<number[]>("similar_play", { id });
}

export async function setGenerate(name: string, plan: SetPlan): Promise<[number, number]> {
  if (!inTauri) return [1, Math.round(plan.minutes / 5)];
  return invoke<[number, number]>("set_generate", { name, plan });
}

export async function transitionPlay(a: number, b: number, bars: number): Promise<TransitionPlan> {
  if (!inTauri) return { aFromMs: 300_000, mixAtMs: 315_000, mixMs: 31_000, bFromMs: 120, bSpeed: 1.016, totalMs: 76_000, bars };
  return invoke<TransitionPlan>("transition_play", { a, b, bars });
}

const demoPlan = (o: MixOpts): TransitionPlan => ({
  aFromMs: 300_000, mixAtMs: 315_000, mixMs: 31_000, bFromMs: 120, bSpeed: 1.016, totalMs: 76_000, bars: o.bars ?? 16,
  aSpeed: o.mixBpm ? o.mixBpm / 124 : 1, mixBar: o.mixBar ?? 96, bBar: o.bBar ?? 0, mixBpm: o.mixBpm ?? 124, afterBpm: o.afterBpm ?? o.mixBpm ?? 124, bAfterSpeed: 1.016, glideMs: 0, mixOutMs: 15_000,
});
export async function mixPlay(a: number, b: number, opts: MixOpts): Promise<TransitionPlan> {
  if (!inTauri) return demoPlan(opts);
  return invoke<TransitionPlan>("mix_play", { a, b, opts });
}
export async function mixPlan(a: number, b: number, opts: MixOpts): Promise<TransitionPlan> {
  if (!inTauri) return demoPlan(opts);
  return invoke<TransitionPlan>("mix_plan", { a, b, opts });
}
const demoMixes = new Map<string, MixOpts>();
export async function mixGet(set: number, a: number, b: number): Promise<MixOpts> {
  if (!inTauri) return demoMixes.get(`${set}:${a}:${b}`) ?? {};
  return invoke<MixOpts>("mix_get", { set, a, b });
}
export async function mixSave(set: number, a: number, b: number, opts: MixOpts): Promise<void> {
  if (!inTauri) {
    demoMixes.set(`${set}:${a}:${b}`, opts);
    return;
  }
  return invoke<void>("mix_save", { set, a, b, opts });
}

export async function djeditExport(id: number, arr: Arrangement): Promise<EditResult> {
  if (!inTauri) return { trackId: id, fileName: "Morceau (DJ Edit).wav", durationMs: 420_000 };
  return invoke<EditResult>("djedit_export", { id, arr });
}

/** Écoute en boucle sans fin d'un extrait ; renvoie la longueur de la boucle (ms). */
export async function djeditClipLoop(id: number, clip: Clip): Promise<number> {
  if (!inTauri) return clip.endMs - clip.startMs;
  return invoke<number>("djedit_clip_loop", { id, clip });
}

/** Écoute de l'arrangement depuis une position (2 minutes au plus) ; renvoie la durée jouée. */
export async function djeditPlay(id: number, arr: Arrangement, fromMs: number): Promise<number> {
  if (!inTauri) return 120_000;
  return invoke<number>("djedit_play", { id, arr, fromMs });
}

/** Prépare les pistes séparées de tout le morceau (événement « stems:ready »). */
/** Sépare en tâche de fond les passages `ranges` ([début, fin] en ms) ; renvoie le nombre de
 * fenêtres à calculer (0 : déjà prêt). Suivi : « stems:progress », puis « stems:ready » / « stems:failed ». */
export async function djeditStemsPrepare(id: number, ranges: [number, number][]): Promise<number> {
  if (!inTauri) return 0;
  return invoke<number>("djedit_stems_prepare", { id, ranges });
}
export interface StemsProgress {
  id: number;
  done: number;
  total: number;
}

/** Efface les pistes préparées (fenêtre fermée). */
/** Forme d'onde détaillée en 3 bandes : [graves, médiums, aigus] par colonne de 10 ms (0 à 255). */
export async function djeditWaveform(id: number): Promise<number[] | null> {
  if (!inTauri) {
    return Array.from({ length: 42_000 * 3 }, (_, i) => {
      const c = Math.floor(i / 3);
      const k = i % 3;
      const beat = Math.exp(-((c % 48) / 9));
      return Math.round(255 * Math.min(1, k === 0 ? 0.25 + 0.75 * beat : k === 1 ? 0.45 + 0.25 * Math.sin(c / 70) ** 2 : 0.2 + (0.5 * ((c * 7919) % 13)) / 13));
    });
  }
  return invoke<number[] | null>("djedit_waveform", { id });
}

export async function djeditStemsRelease(id: number): Promise<void> {
  if (!inTauri) return;
  return invoke<void>("djedit_stems_release", { id });
}

let demoInstalled = false;
export async function stemsStatus(): Promise<StemsStatus> {
  if (!inTauri) return { supported: true, installed: demoInstalled, downloadBytes: demoInstalled ? 0 : 221_884_896 };
  return invoke<StemsStatus>("stems_status");
}

export async function stemsInstall(): Promise<boolean> {
  if (!inTauri) {
    demoInstalled = true;
    return true;
  }
  return invoke<boolean>("stems_install");
}

export async function stemsRemove(): Promise<void> {
  if (!inTauri) {
    demoInstalled = false;
    return;
  }
  await invoke("stems_remove");
}

export async function stemsSeparate(id: number, kind: StemsKind): Promise<boolean> {
  if (!inTauri) return true;
  return invoke<boolean>("stems_separate", { id, kind });
}

/** Codes de langue pour les noms affichés dans le commentaire (« Paroles (français) »). */
export const LYRICS_LANGS = ["fr", "en", "es", "de", "it", "pt", "nl"];

/** Nom d'une langue dans la langue de l'interface (« fr » → « français »). */
export function langName(code: string, ui: string): string {
  try {
    return new Intl.DisplayNames([ui], { type: "language" }).of(code) ?? code;
  } catch {
    return code;
  }
}

export interface LyricsOpts {
  word: string;
  names: Record<string, string>;
}

export async function vocalsDetect(ids: number[], yesTag: string, noTag: string): Promise<boolean> {
  if (!inTauri) return true;
  return invoke<boolean>("vocals_detect", { ids, yesTag, noTag });
}

/** Recherche en ligne des paroles (base LRCLIB) ; bilan par « lyrics:report ». */
export async function lyricsSearch(ids: number[], opts: LyricsOpts): Promise<boolean> {
  if (!inTauri) return true;
  return invoke<boolean>("lyrics_search", { ids, opts });
}

export interface Lyrics {
  found: boolean;
  instrumental: boolean;
  language: string | null;
  text: string;
  searchedAt: number;
}
export async function lyricsGet(id: number): Promise<Lyrics | null> {
  if (!inTauri)
    return id % 3 === 0
      ? { found: true, instrumental: false, language: "fr", text: "Bonjour à tous, ce soir on danse\nJusqu'au lever du soleil\nLa musique est notre liberté", searchedAt: 0 }
      : null;
  return invoke<Lyrics | null>("lyrics_get", { id });
}
export interface LyricsReport {
  written: number[];
  instrumental: number[];
  notFound: number[];
  offline: boolean;
}

export async function usbCheck(path: string, profile: UsbProfile): Promise<UsbReport> {
  if (!inTauri)
    return {
      filesystem: "exFAT",
      filesystemOk: profile === "cdj3000",
      files: 248,
      ok: 243,
      issues: [
        { path: "Sets/Mariage/Artiste - Titre.flac", kind: "format", detail: "FLAC" },
        { path: "Sets/Club/Remix (32 bits).wav", kind: "float", detail: "32 bits flottant" },
        { path: "Sets/Club/Abîmé.mp3", kind: "unreadable", detail: "fin de fichier inattendue" },
      ],
      rekordboxExport: true,
      bytes: 3_200_000_000,
    };
  return invoke<UsbReport>("usb_check", { path, profile });
}

/** Couleur d'une section (forme d'onde, détail). */
export const SECTION_COLORS: Record<Section["kind"], string> = {
  intro: "var(--section-intro)",
  build: "var(--section-build)",
  drop: "var(--section-drop)",
  break: "var(--section-break)",
  outro: "var(--section-outro)",
  main: "var(--section-intro)",
};

// ---------- Suppression du silence ----------

export interface SilenceDetection {
  durationMs: number;
  leadMs: number;
  tailMs: number;
  keepStartMs: number;
  keepEndMs: number;
  peaks: number[];
  format: string;
  unsupported: string | null;
  nothing: boolean;
  inRekordbox: boolean;
}

export interface SilenceApplied {
  trackId: number;
  fileName: string;
  removedMs: number;
  quarantined: boolean;
}

export const SILENCE_DEFAULT_DB = -50;

export async function silenceDetect(id: number, thresholdDb: number): Promise<SilenceDetection> {
  if (!inTauri) {
    const peaks = Array.from({ length: 600 }, (_, i) => (i < 30 || i > 570 ? 0.002 : 0.3 + 0.5 * Math.abs(Math.sin(i / 17))));
    return { durationMs: 240000, leadMs: 12000, tailMs: 11000, keepStartMs: 11990, keepEndMs: 229010, peaks, format: "mp3", unsupported: null, nothing: false, inRekordbox: false };
  }
  return invoke<SilenceDetection>("silence_detect", { id, thresholdDb });
}

/** Écoute l'original (`after` faux) ou le résultat (`after` vrai) à partir de `fromMs`. */
export async function silenceListen(id: number, thresholdDb: number, after: boolean, fromMs: number): Promise<void> {
  if (!inTauri) return;
  return invoke("silence_listen", { id, thresholdDb, after, fromMs });
}

export async function silenceApply(id: number, thresholdDb: number, keepOriginal: boolean, label: string): Promise<SilenceApplied> {
  if (!inTauri) return { trackId: id, fileName: "demo.mp3", removedMs: 23000, quarantined: !keepOriginal };
  return invoke<SilenceApplied>("silence_apply", { id, thresholdDb, keepOriginal, label });
}

// ---------- Structure modifiée à la main ----------

export async function structureSave(id: number, structure: Structure): Promise<Structure> {
  if (!inTauri) return { ...structure, edited: true };
  return invoke<Structure>("structure_save", { id, structure });
}

export async function structureReset(id: number): Promise<Structure> {
  if (!inTauri) throw new Error("demo");
  return invoke<Structure>("structure_reset", { id });
}
