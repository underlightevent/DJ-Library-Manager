// Roue de Camelot (0.9.39) : les 24 tonalités, leurs trois notations (Camelot, anglaise,
// française) et les enchaînements harmoniques compatibles. Les tonalités sont rangées dans la
// bibliothèque en notation anglaise (« Am », « F#m », « Eb ») ; le filtre de la bibliothèque
// accepte les codes Camelot (« 8A »).

export type Letter = "A" | "B";

export interface CamelotKey {
  /** Code Camelot : « 8A ». */
  code: string;
  num: number;
  letter: Letter;
  /** Notation anglaise courte : « Am », « D♭ ». */
  en: string;
  /** Autre écriture de la même note, s'il y en a une : « G♯m » pour « A♭m ». */
  enAlt: string | null;
  /** Notation française courte : « La m », « Ré♭ ». */
  fr: string;
  /** Notation française complète : « La mineur ». */
  frLong: string;
}

// Note tonique de chaque numéro, en majeur (B) et en mineur (A), écrite comme dans la
// plupart des logiciels DJ. [anglais, autre écriture, français]
const MAJOR: [string, string | null, string][] = [
  ["B", "C♭", "Si"], // 1B
  ["F♯", "G♭", "Fa♯"], // 2B
  ["D♭", "C♯", "Ré♭"], // 3B
  ["A♭", "G♯", "La♭"], // 4B
  ["E♭", "D♯", "Mi♭"], // 5B
  ["B♭", "A♯", "Si♭"], // 6B
  ["F", null, "Fa"], // 7B
  ["C", null, "Do"], // 8B
  ["G", null, "Sol"], // 9B
  ["D", null, "Ré"], // 10B
  ["A", null, "La"], // 11B
  ["E", null, "Mi"], // 12B
];
const MINOR: [string, string | null, string][] = [
  ["A♭", "G♯", "La♭"], // 1A
  ["E♭", "D♯", "Mi♭"], // 2A
  ["B♭", "A♯", "Si♭"], // 3A
  ["F", null, "Fa"], // 4A
  ["C", null, "Do"], // 5A
  ["G", null, "Sol"], // 6A
  ["D", null, "Ré"], // 7A
  ["A", null, "La"], // 8A
  ["E", null, "Mi"], // 9A
  ["B", null, "Si"], // 10A
  ["F♯", "G♭", "Fa♯"], // 11A
  ["C♯", "D♭", "Do♯"], // 12A
];

function build(num: number, letter: Letter): CamelotKey {
  const [en, alt, fr] = (letter === "A" ? MINOR : MAJOR)[num - 1];
  const minor = letter === "A";
  return {
    code: `${num}${letter}`,
    num,
    letter,
    en: minor ? `${en}m` : en,
    enAlt: alt ? (minor ? `${alt}m` : alt) : null,
    fr: minor ? `${fr} m` : fr,
    frLong: `${fr} ${minor ? "mineur" : "majeur"}`,
  };
}

export const CAMELOT_KEYS: CamelotKey[] = Array.from({ length: 12 }, (_, i) => i + 1).flatMap((n) => [build(n, "A"), build(n, "B")]);

export function camelotKey(code: string): CamelotKey | null {
  const m = /^(\d{1,2})([AB])$/i.exec(code.trim());
  if (!m) return null;
  const n = Number(m[1]);
  if (n < 1 || n > 12) return null;
  return build(n, m[2].toUpperCase() as Letter);
}

/** Type d'enchaînement depuis la tonalité choisie. */
export type Relation = "same" | "up" | "down" | "relative" | "boost" | "semitone" | "diagonal";

/** Enchaînements « sûrs » (toujours harmonieux) puis « audacieux » (changement d'énergie). */
export const SAFE: Relation[] = ["same", "up", "down", "relative"];
export const BOLD: Relation[] = ["boost", "semitone", "diagonal"];

const wrap = (x: number) => ((((x - 1) % 12) + 12) % 12) + 1;

/** Tonalités compatibles avec `code`, dans l'ordre d'affichage, avec le type de lien. */
export function compatible(code: string): { key: CamelotKey; relation: Relation }[] {
  const k = camelotKey(code);
  if (!k) return [];
  const other: Letter = k.letter === "A" ? "B" : "A";
  const list: [number, Letter, Relation][] = [
    [k.num, k.letter, "same"],
    [wrap(k.num + 1), k.letter, "up"],
    [wrap(k.num - 1), k.letter, "down"],
    [k.num, other, "relative"],
    [wrap(k.num + 2), k.letter, "boost"],
    [wrap(k.num + 7), k.letter, "semitone"],
    // Diagonale : de la mineure vers la majeure un cran au-dessus, et inversement.
    k.letter === "A" ? [wrap(k.num + 1), "B", "diagonal"] : [wrap(k.num - 1), "A", "diagonal"],
  ];
  return list.map(([n, l, relation]) => ({ key: build(n, l), relation }));
}

/** Codes compatibles (sûrs seulement, ou aussi audacieux). */
export function compatibleCodes(code: string, bold = false): string[] {
  return compatible(code)
    .filter((c) => SAFE.includes(c.relation) || (bold && BOLD.includes(c.relation)))
    .map((c) => c.key.code);
}
