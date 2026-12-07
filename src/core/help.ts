/**
 * Aide intégrée (lot F) : visites guidées par écran, bulles « ? » des fonctions avancées,
 * astuces au démarrage, recherche tolérante du centre d'aide, panneau Nouveautés.
 * Tous les textes sont dans les fichiers de traduction (help.tours, help.bubbles, help.tips).
 */

/** Étape d'une visite : élément mis en surbrillance (sélecteur CSS) et clé de texte. */
export interface TourStep {
  target: string;
  key: string;
}

const MAIN = ".main";
const NAV = `.sidebar [aria-current="page"]`;

/** Visites : une par écran, plus les fonctions qui s'ouvrent ailleurs (3 à 6 étapes). */
export const TOURS: Record<string, TourStep[]> = {
  library: [
    { target: ".search-wrap", key: "search" },
    { target: ".quick-filters", key: "filters" },
    { target: ".table-wrap", key: "table" },
    { target: ".split-toggle", key: "split" },
    { target: ".detail", key: "detail" },
  ],
  inbox: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: ".detail", key: "detail" }],
  review: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "keys" }],
  duplicates: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "safe" }],
  health: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "click" }],
  quarantine: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "restore" }],
  playlists: [{ target: NAV, key: "what" }, { target: MAIN, key: "smart" }, { target: MAIN, key: "import" }],
  sets: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "mix" }],
  setlist: [
    { target: ".sl-form", key: "criteria" },
    { target: ".sl-generate", key: "generate" },
    { target: ".sl-result", key: "result" },
    { target: ".sl-result", key: "adjust" },
  ],
  continuous: [
    { target: NAV, key: "what" },
    { target: MAIN, key: "start" },
    { target: MAIN, key: "protect" },
    { target: MAIN, key: "phones" },
  ],
  studio: [
    { target: ".sx-deck-a", key: "decks" },
    { target: ".sx-mixer", key: "mixer" },
    { target: ".sx-zooms", key: "waves" },
    { target: ".sx-steps", key: "prepare" },
    { target: ".sx-library", key: "save" },
  ],
  remaster: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "safe" }],
  watch: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "wishlist" }],
  stats: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "history" }],
  folders: [{ target: NAV, key: "what" }, { target: MAIN, key: "main" }, { target: MAIN, key: "cloud" }],
  help: [{ target: ".help-search", key: "search" }, { target: ".help-toc", key: "toc" }, { target: ".help-main", key: "try" }],
  settings: [{ target: NAV, key: "what" }, { target: MAIN, key: "genres" }, { target: MAIN, key: "shortcuts" }],
  // Fonctions ouvertes depuis un autre écran.
  split: [{ target: ".split-a", key: "a" }, { target: ".split-panel", key: "b" }, { target: ".split-sep", key: "sep" }],
  universal: [{ target: ".search-wrap", key: "type" }, { target: ".search-wrap", key: "sections" }, { target: ".search-wrap", key: "phrase" }],
  import: [{ target: ".pl-import", key: "link" }, { target: ".pl-import", key: "result" }, { target: ".pl-import", key: "actions" }],
  genres: [{ target: ".genre-proposals, .genre-tree", key: "proposals" }, { target: ".genre-tree", key: "drag" }, { target: ".genre-tree", key: "merge" }],
  shortcuts: [{ target: ".shortcut-table", key: "list" }, { target: ".shortcut-table", key: "edit" }, { target: ".shortcut-table", key: "scope" }],
};

/** Écrans de la barre latérale qui doivent avoir leur visite (vérifié par un test). */
export const SCREENS = [
  "library",
  "inbox",
  "review",
  "duplicates",
  "health",
  "quarantine",
  "playlists",
  "sets",
  "setlist",
  "continuous",
  "studio",
  "remaster",
  "watch",
  "stats",
  "folders",
  "help",
  "settings",
] as const;

/** Bulles « ? » des fonctions avancées : texte (help.bubbles.<id>) et rubrique du guide. */
export const BUBBLES: Record<string, string> = {
  rhythm: "Générateur de set list",
  harmony: "Générateur de set list",
  remixes: "Générateur de set list",
  diversity: "Générateur de set list",
  protection: "Lecture continue",
  phones: "Lecture continue",
  sync: "Studio : banc d'essai de transitions",
  keylock: "Studio : banc d'essai de transitions",
  latin: "Rechercher dans la bibliothèque",
  genreProposals: "Réglages",
  shortcutScope: "Raccourcis clavier",
  matching: "Recherche universelle",
  naturalSearch: "Recherche en langage courant",
  quickFilters: "Filtres rapides",
};

/** Fonctions marquées « avancées » : chacune doit avoir sa bulle (vérifié par un test). */
export const ADVANCED = Object.keys(BUBBLES);

/** Astuces au démarrage : texte (help.tips.<n>) et, s'il y en a, l'action dont le raccourci
 * réellement réglé s'affiche dans le texte ({{key}}). */
export const TIPS: { action?: string }[] = [
  { action: "general.palette" },
  { action: "search.focus" },
  { action: "general.undo" },
  { action: "general.toggleDetail" },
  { action: "library.rename" },
  { action: "library.editTitle" },
  { action: "help.cheatsheet" },
  { action: "player.playPause" },
  { action: "search.addWishlist" },
  { action: "split.toggle" },
  { action: "split.switch" },
  { action: "continuous.skip" },
  { action: "continuous.fullscreen" },
  { action: "studio.prepare" },
  { action: "studio.replay" },
  { action: "studio.record" },
  { action: "studio.syncB" },
  { action: "search.online" },
  { action: "library.reveal" },
  { action: "general.redo" },
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
  {},
];

/** Texte d'une astuce, avec le raccourci réellement réglé. */
export function tipText(i: number, t: (k: string, o?: Record<string, unknown>) => string, sc: (id: string) => string): string {
  const tip = TIPS[i];
  const key = tip?.action ? sc(tip.action) || t("help.noShortcut") : "";
  return t(`help.tips.${i}`, { key });
}

// ---------- Recherche tolérante (même règles que la bibliothèque, lot A2) ----------

/** Mots normalisés : minuscules, sans accents, ligatures, ponctuation unifiée. */
export function words(s: string): string[] {
  return s
    .replace(/œ/gi, "oe")
    .replace(/æ/gi, "ae")
    .replace(/ß/g, "ss")
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/['’.]/g, "")
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
}

/** Distance de Damerau-Levenshtein (transpositions comprises), arrêtée au-delà de `max`. */
export function distance(a: string, b: string, max: number): number {
  if (Math.abs(a.length - b.length) > max) return max + 1;
  const d: number[][] = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]);
  for (let j = 0; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++) {
    let best = Infinity;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let v = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) v = Math.min(v, d[i - 2][j - 2] + 1);
      d[i][j] = v;
      best = Math.min(best, v);
    }
    if (best > max) return max + 1;
  }
  return d[a.length][b.length];
}

/** Fautes tolérées : 0 jusqu'à 3 lettres, 1 de 4 à 7, 2 au-delà. */
export const tolerance = (n: number) => (n <= 3 ? 0 : n <= 7 ? 1 : 2);

/** Score d'un texte pour une recherche : chaque mot cherché doit y répondre (exact, début de
 * mot ou approché). 0 = ne répond pas. */
export function fuzzyScore(text: string | string[], query: string): number {
  const q = words(query);
  if (!q.length) return 1;
  const vocab = new Set(Array.isArray(text) ? text : words(text));
  let score = 0;
  for (const w of q) {
    if (vocab.has(w)) {
      score += 3;
      continue;
    }
    let best = 0;
    for (const v of vocab) {
      if (v.startsWith(w)) best = Math.max(best, 2);
      else if (best < 1 && distance(w, v, tolerance(w.length)) <= tolerance(w.length)) best = 1;
      if (best === 2) break;
    }
    if (!best) return 0;
    score += best;
  }
  return score;
}

// ---------- Nouveautés ----------

export interface ReleaseNote {
  version: string;
  title: string;
  items: string[];
}

/** Rubriques du journal des versions (« ## 0.9.25 — Titre », puis des puces). */
export function parseChangelog(md: string): ReleaseNote[] {
  const out: ReleaseNote[] = [];
  for (const line of md.split(/\r?\n/)) {
    const m = /^## (\d+\.\d+\.\d+)\s*[—-]\s*(.*)$/.exec(line);
    if (m) {
      out.push({ version: m[1], title: m[2].replace(/\s*\(.*?\)\s*$/, ""), items: [] });
    } else if (out.length && /^- /.test(line)) {
      out[out.length - 1].items.push(line.slice(2).replace(/\*\*/g, ""));
    }
  }
  return out;
}

/** Versions plus récentes que `seen` (comparaison numérique). */
export function newerThan(notes: ReleaseNote[], seen: string | null): ReleaseNote[] {
  if (!seen) return notes.slice(0, 1);
  const n = (v: string) => v.split(".").map(Number).reduce((a, x) => a * 1000 + x, 0);
  return notes.filter((r) => n(r.version) > n(seen));
}

/** Visite à proposer pour une version (nouvelle fonction de la phase). */
export const VERSION_TOUR: Record<string, string> = {
  "0.9.16": "shortcuts",
  "0.9.18": "genres",
  "0.9.19": "library",
  "0.9.20": "universal",
  "0.9.21": "split",
  "0.9.22": "continuous",
  "0.9.23": "import",
  "0.9.24": "setlist",
  "0.9.25": "studio",
  "0.9.26": "help",
  "0.9.28": "continuous",
};
