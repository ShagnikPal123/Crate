export function time(secs: number): string {
  if (!isFinite(secs) || secs < 0) secs = 0;
  const s = Math.floor(secs);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${r}` : `${m}:${r}`;
}

export function totalTime(secs: number): string {
  const m = Math.round(secs / 60);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  return `${h} hr ${m % 60} min`;
}

export function plural(n: number, one: string, many = one + "s"): string {
  return `${n.toLocaleString()} ${n === 1 ? one : many}`;
}

export function ago(unix: number): string {
  const d = Date.now() / 1000 - unix;
  if (d < 60) return "just now";
  if (d < 3600) return `${Math.floor(d / 60)} min ago`;
  if (d < 86400) return `${Math.floor(d / 3600)} hr ago`;
  if (d < 86400 * 30) return `${Math.floor(d / 86400)} days ago`;
  return new Date(unix * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" });
}

export function quality(t: { format: string; sampleRate: number | null; bitDepth: number | null; bitrate: number | null }): string {
  const parts = [t.format];
  const lossless = ["FLAC", "WAV", "WAVE", "AIFF", "AIF", "ALAC", "APE", "WV", "TTA", "DSF", "DFF"].includes(t.format);
  if (lossless && t.bitDepth && t.sampleRate) parts.push(`${t.bitDepth}-bit / ${(t.sampleRate / 1000).toFixed(1).replace(/\.0$/, "")} kHz`);
  else if (t.bitrate) parts.push(`${t.bitrate} kbps`);
  return parts.join(" · ");
}

export function isHiRes(t: { sampleRate: number | null; bitDepth: number | null }): boolean {
  return (t.bitDepth ?? 0) >= 24 || (t.sampleRate ?? 0) > 48000;
}

/** Lowercase, strip accents, for search matching. */
export function norm(s: string): string {
  return s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}
