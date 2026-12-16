/** Découpe une liste d'artistes tapée à la main (« Kungs, Cookin' On 3 Burners ; Air »). */
export function splitArtists(text: string): string[] {
  return text
    .split(/\s*[,;]\s*/)
    .map((x) => x.trim())
    .filter(Boolean);
}

/** Ajoute un artiste à la fin d'une liste, sauf s'il y est déjà (majuscules ignorées). */
export function withArtist(artists: string[], name: string): string[] {
  const n = name.trim();
  return !n || artists.some((a) => a.toLowerCase() === n.toLowerCase()) ? artists : [...artists, n];
}
