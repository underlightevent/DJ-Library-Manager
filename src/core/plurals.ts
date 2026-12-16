import type { i18n as I18n } from "i18next";
// « {{count}} morceau(x) » dans les traductions : la marque du pluriel suit le nombre affiché
// juste avant (« 1 morceau », « 3 morceaux »), même quand un texte en contient plusieurs.

const MARK = /([\p{L}])\((s|x|es)\)/gu;

/** Remplace « mot(s) » par « mot{{variable, plural_s}} », variable = la dernière rencontrée avant. */
export function pluralText(text: string): string {
  return text.replace(MARK, (whole, letter: string, end: string, at: number) => {
    const before = [...text.slice(0, at).matchAll(/\{\{\s*(\w+)[^}]*\}\}/g)].pop();
    return before ? `${letter}{{${before[1]}, plural_${end}}}` : whole;
  });
}

export function pluralDict<T>(o: T): T {
  if (typeof o === "string") return pluralText(o) as T;
  if (Array.isArray(o)) return o.map(pluralDict) as T;
  if (o && typeof o === "object") return Object.fromEntries(Object.entries(o).map(([k, v]) => [k, pluralDict(v)])) as T;
  return o;
}

/** Marque à écrire : en français 0 et 1 sont au singulier, en anglais 1 seulement. */
export function pluralEnd(value: unknown, lng: string | undefined, end: string): string {
  const n = typeof value === "number" ? value : Number(String(value).replace(/[^\d]/g, "") || NaN);
  if (Number.isNaN(n)) return end;
  return (lng?.startsWith("en") ? n === 1 : n < 2) ? "" : end;
}

export function installPlurals(i18n: I18n) {
  for (const end of ["s", "x", "es"]) i18n.services.formatter?.add(`plural_${end}`, (v, lng) => pluralEnd(v, lng, end));
}
