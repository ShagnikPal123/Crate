import type { Track } from "./api";

/** Stable, readable color for a genre name (white text sits on it at ≥4.5:1). */
export function genreColor(name: string): string {
  let h = 0;
  for (const c of name.toLowerCase()) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return `hsl(${h % 360} 58% 38%)`;
}

export function splitGenres(g: string): string[] {
  return g
    .split(/[;,/]/)
    .map((s) => s.trim())
    .filter(Boolean);
}

/** Genres in the library, most tracks first. */
export function genreCounts(tracks: Track[]): { name: string; count: number; art: string | null }[] {
  const map = new Map<string, { name: string; count: number; art: string | null }>();
  for (const t of tracks)
    for (const g of splitGenres(t.genre)) {
      const k = g.toLowerCase();
      const e = map.get(k) ?? { name: g, count: 0, art: null };
      e.count++;
      e.art ??= t.art;
      map.set(k, e);
    }
  return [...map.values()].sort((a, b) => b.count - a.count);
}
