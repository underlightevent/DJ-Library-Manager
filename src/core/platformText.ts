// Textes adaptés au système (0.9.40) : sur Mac, les raccourcis écrits « Ctrl+… » dans les
// traductions deviennent « ⌘… » (la touche Commande remplace Ctrl sur Mac).

/** « Ctrl+Z annule » → « ⌘Z annule » ; « Ctrl+clic » → « ⌘-clic ». */
export function macText(s: string): string {
  return s
    .replace(/Ctrl\+C \/ Cmd\+C/g, "⌘C")
    .replace(/Ctrl\+clic/g, "⌘-clic")
    .replace(/Ctrl\+click/g, "⌘-click")
    .replace(/Ctrl\+/g, "⌘");
}

/** Applique `macText` à toutes les chaînes d'un dictionnaire de traduction. */
export function macDict<T>(o: T): T {
  if (typeof o === "string") return macText(o) as T;
  if (Array.isArray(o)) return o.map(macDict) as T;
  if (o && typeof o === "object") return Object.fromEntries(Object.entries(o).map(([k, v]) => [k, macDict(v)])) as T;
  return o;
}
