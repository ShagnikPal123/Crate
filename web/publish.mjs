// Sends your Crate library to your own site. Usage:
//   node publish.mjs --url https://crate-web.you.workers.dev [--db path] [--dry-run] [--allow-paid] [--no-lookup]
// It asks for your key, or reads it from the CRATE_KEY environment variable.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, extname, join } from "node:path";
import { createInterface } from "node:readline";
import { DatabaseSync } from "node:sqlite";
import { parseArgs } from "node:util";

const { values: opt } = parseArgs({
  options: { url: { type: "string" }, db: { type: "string" }, "dry-run": { type: "boolean" }, "allow-paid": { type: "boolean" }, "no-lookup": { type: "boolean" } },
});
const die = (msg) => { console.error(msg); process.exit(1); };
const dbPath = opt.db ?? join(process.env.APPDATA ?? join(homedir(), ".local/share"), "app.crate.player", "crate.db");
if (!opt.url) die("Need --url https://your-site");
if (!/^https:|^http:\/\/(localhost|127\.0\.0\.1)/.test(opt.url)) die("Use an https:// URL so your key is not sent in the clear.");
if (!existsSync(dbPath)) die(`No Crate library at ${dbPath}. Open Crate and add a folder first, or pass --db.`);

const PLAYABLE = new Set(["mp3", "m4a", "aac", "flac", "wav", "ogg", "oga", "opus"]);
const MAX_UPLOAD = 25 * 1024 * 1024; // KV's limit per file
const FREE_BYTES = 950e6; // KV gives 1 GB free; leave headroom

const db = new DatabaseSync(dbPath, { readOnly: true });
const rows = db.prepare(`SELECT t.*, a.color, (SELECT COUNT(*) FROM plays WHERE track_id = t.id) plays
  FROM tracks t LEFT JOIN art a ON a.hash = t.art ORDER BY artist, album, disc_no, track_no, title`).all();

/** What Crate on the PC measured and learned, if it has: silence at both ends, and how much you enjoy a song. */
const extra = (sql, ...args) => { try { return db.prepare(sql).get(...args); } catch { return undefined; /* an older Crate */ } };
function measured(t) {
  const f = extra("SELECT head, tail FROM sent_files WHERE path = ?", t.path), h = extra("SELECT * FROM habits WHERE track_id = ?", t.id);
  const taste = h ? Math.min(12, h.seconds / (t.duration || 200)) * 0.5 + Math.min(12, h.finished) * 0.4 + Math.min(6, h.repeats) + Math.min(5, h.added) * 0.8 - Math.min(8, h.skipped) * 0.9 : 0;
  return { head: f?.head ?? null, tail: f?.tail ?? null, taste };
}

const local = new Map(); // remote name -> { path, size }
const tracks = [];
const sources = new Map(); // remote name of a song -> its database row
const skipped = [];
for (const t of rows) {
  let ext = extname(t.path).slice(1).toLowerCase();
  if (!PLAYABLE.has(ext)) { skipped.push(`${t.path} (browsers cannot play .${ext})`); continue; }
  if (ext === "oga") ext = "ogg";
  let data;
  try { data = readFileSync(t.path); } catch { skipped.push(`${t.path} (cannot read)`); continue; }
  if (data.length > MAX_UPLOAD) { skipped.push(`${t.path} (over 25 MB)`); continue; }
  const file = `songs/${createHash("sha256").update(data).digest("hex")}.${ext}`;
  local.set(file, { path: t.path, size: data.length });

  sources.set(file, t);

  const artFile = (name) => {
    const path = join(dirname(dbPath), "art", name);
    if (!t.art || !/^[a-f0-9]{1,64}$/.test(t.art) || !existsSync(path)) return null;
    local.set(`art/${name}`, { path, size: statSync(path).size });
    return `art/${name}`;
  };
  tracks.push({
    id: t.id, file, art: artFile(`${t.art}_s.jpg`), artBig: artFile(`${t.art}.jpg`), color: /^#[a-f0-9]{6}$/i.test(t.color ?? "") ? t.color : null,
    title: t.title, artist: t.artist, album: t.album, albumArtist: t.album_artist, genre: t.genre, year: t.year, trackNo: t.track_no, discNo: t.disc_no,
    duration: t.duration, liked: !!t.liked, addedAt: t.added_at, plays: t.plays, ...measured(t),
  });
}

const playlists = db.prepare("SELECT id, name FROM playlists ORDER BY name").all().map((p) => ({
  name: p.name,
  trackIds: db.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ? ORDER BY position").all(p.id).map((r) => r.track_id),
}));

// An empty result usually means an unplugged drive. Never wipe the site over that.
if (!tracks.length) die(`Nothing to publish.\n${skipped.join("\n")}`);
const total = [...local.values()].reduce((n, f) => n + f.size, 0);
console.log(`${tracks.length} songs, ${(total / 1e6).toFixed(0)} MB, ${skipped.length} skipped`);
for (const s of skipped) console.log(`  skipped: ${s}`);
if (total > FREE_BYTES && !opt["allow-paid"]) die("That is over the free 1 GB. Publish a smaller library, or add --allow-paid if you have Cloudflare's Workers Paid plan.");
if (opt["dry-run"]) process.exit(0);

/** Reads the key without showing it. */
function askKey() {
  if (!process.stdin.isTTY) die("Set the CRATE_KEY environment variable, or run this in a terminal.");
  return new Promise((done) => {
    const rl = createInterface({ input: process.stdin, output: process.stdout, terminal: true });
    rl.question("Paste your key and press Enter (it stays hidden): ", (answer) => { rl.close(); console.log(); done(answer.trim()); });
    rl._writeToOutput = () => {};
  });
}
const key = process.env.CRATE_KEY || (await askKey());
if (!key) die("No key entered. Nothing was sent.");

async function api(path, method = "GET", body) {
  const res = await fetch(new URL(path, opt.url), { method, body, headers: { Authorization: `Bearer ${key}` } });
  if (!res.ok) die(`${method} ${path} failed: ${res.status} ${await res.text()}\nRun the same command again to resume. If it mentions a daily limit, wait until tomorrow (00:00 UTC).`);
  return res.json();
}

/** The same places the desktop app looks: an .lrc file, the song itself, what Crate saved, then LRCLIB. */
async function lyricsFor(t) {
  const text = (s) => (/^\s*\[\d+:\d/m.test(s) ? { synced: s } : { plain: s });
  const lrc = t.path.replace(/\.[^.\\/]+$/, ".lrc");
  if (existsSync(lrc)) return text(readFileSync(lrc, "utf8"));
  if (t.embedded_lyrics) return text(t.embedded_lyrics);
  const saved = db.prepare("SELECT synced, plain FROM lyrics_cache WHERE track_id = ?").get(t.id);
  if (saved) return { synced: saved.synced, plain: saved.plain };
  if (!online || !t.title || !t.artist) return undefined;
  const query = new URLSearchParams({ artist_name: t.artist, track_name: t.title });
  if (t.album) query.set("album_name", t.album);
  if (t.duration) query.set("duration", Math.round(t.duration));
  const headers = { "User-Agent": "Crate/0.1.0 ( desktop music player for local files )" };
  const get = (url) => fetch(url, { headers, signal: AbortSignal.timeout(15000) });
  try {
    let res = await get(`https://lrclib.net/api/get?${query}`), found = res.ok ? await res.json() : null;
    if (res.status === 404) {
      res = await get(`https://lrclib.net/api/search?${new URLSearchParams({ artist_name: t.artist, track_name: t.title })}`);
      if (res.ok) found = (await res.json()).find((x) => Math.abs(x.duration - t.duration) <= 3) ?? null;
    }
    if (!res.ok) return undefined; // busy: try again next time
    return { synced: found?.syncedLyrics || null, plain: found?.plainLyrics || null };
  } catch { return undefined; }
}
const setting = db.prepare("SELECT value FROM settings WHERE key = 'online_lookup'").get();
const online = !opt["no-lookup"] && setting?.value !== "0";

const files = await api("/api/files");
const remote = new Set(files.map((f) => f.key));
const missing = [...local].filter(([name]) => !remote.has(name));
const stale = [...remote].filter((name) => /^(songs|art)\//.test(name) && !local.has(name));
const removeStale = async () => { for (const name of stale) await api(`/api/file/${name}`, "DELETE"); };
// Normally deletes come last, so the site never points at a song that is gone.
// If old and new songs do not fit together, the old ones have to make room first.
const peak = [...files.map((f) => f.size), ...missing.map(([, f]) => f.size)].reduce((a, b) => a + b, 0);
const makeRoom = peak > FREE_BYTES && !opt["allow-paid"];
if (makeRoom) await removeStale();
for (const [i, [name, f]] of missing.entries()) {
  console.log(`[${i + 1}/${missing.length}] ${f.path}`);
  await api(`/api/file/${name}`, "PUT", readFileSync(f.path));
}
// Keeps lyrics it sent before, so each song is only looked up once.
const before = remote.has("lyrics.json") ? await api("/api/file/lyrics.json") : {};
const lyrics = {};
for (const [file, t] of sources) {
  const had = before[file];
  lyrics[file] = had?.synced || had?.plain ? had : ((await lyricsFor(t)) ?? had);
}
// Adds what each line means in English. Crate on the PC keeps the ones it already looked up.
const SCRIPTS = [["ko", /[\uac00-\ud7af]/], ["ja", /[\u3040-\u30ff]/], ["zh-CN", /[\u3400-\u9fff]/], ["ru", /[\u0400-\u04ff]/], ["el", /[\u0370-\u03ff]/],
  ["he", /[\u0590-\u05ff]/], ["ar", /[\u0600-\u06ff]/], ["hi", /[\u0900-\u097f]/], ["th", /[\u0e00-\u0e7f]/]];
const bytes = (s) => Buffer.byteLength(s);
let known = new Map(), allowance = online;
try { known = new Map(db.prepare("SELECT text, meaning FROM translations").all().map((r) => [r.text, r.meaning])); } catch { /* an older Crate */ }

/** Asks MyMemory (free, no account, about 5,000 characters a day). null: nothing came back. */
async function translate(text, from) {
  try {
    const res = await fetch(`https://api.mymemory.translated.net/get?${new URLSearchParams({ q: text, langpair: `${from}|en` })}`, { signal: AbortSignal.timeout(15000) });
    const body = await res.json(), out = body.responseData?.translatedText;
    if (Number(body.responseStatus) !== 200 || body.quotaFinished || !out || out.startsWith("MYMEMORY WARNING")) return null;
    return out.replaceAll("&#39;", "'").replaceAll("&#10;", "\n").replaceAll("&quot;", '"').replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&amp;", "&");
  } catch { return null; }
}
async function meaningsFor(l, had = {}) {
  const all = (l.synced ? l.synced.split(/\r?\n/).map((x) => x.replace(/\[[^\]]*\]|<[^>]*>/g, "")) : l.plain.split(/\r?\n/)).map((x) => x.trim());
  const from = SCRIPTS.find(([, letters]) => all.some((x) => letters.test(x)))?.[0];
  if (!from) return undefined;
  const lines = [...new Set(all)].filter((x) => SCRIPTS.some(([, letters]) => letters.test(x)));
  const out = {}, todo = [[]];
  for (const line of lines) {
    const meaning = known.get(line) ?? had[line];
    if (meaning) { out[line] = meaning; continue; }
    if (bytes(line) > 480) continue;
    if (bytes([...todo.at(-1), line].join("\n")) > 480) todo.push([]);
    todo.at(-1).push(line);
  }
  while (allowance && todo.length) {
    const batch = todo.shift();
    if (!batch.length) continue;
    const text = await translate(batch.join("\n"), from);
    if (!text) { allowance = false; break; }
    const parts = batch.length === 1 ? [text.replaceAll("\n", " ")] : text.split("\n");
    // Two lines came back as one: smaller pieces keep each meaning next to its own line.
    if (parts.length !== batch.length) { todo.unshift(batch.slice(0, batch.length >> 1), batch.slice(batch.length >> 1)); continue; }
    batch.forEach((line, i) => { if (parts[i].trim()) { out[line] = parts[i].trim(); known.set(line, out[line]); } });
  }
  return out;
}
for (const [file, l] of Object.entries(lyrics)) if (l?.synced || l?.plain) l.meanings = await meaningsFor(l, before[file]?.meanings);
await api("/api/file/lyrics.json", "PUT", JSON.stringify(lyrics));
await api("/api/file/library.json", "PUT", JSON.stringify({ tracks, playlists }));
console.log(`Lyrics for ${Object.values(lyrics).filter((l) => l?.synced || l?.plain).length} of ${sources.size} songs.`);
if (online && !allowance) console.log("Some translations are missing: the free daily allowance ran out or the service was busy. Run this again tomorrow to fill them in.");
if (!makeRoom) await removeStale();
console.log(`Done: ${missing.length} uploaded, ${stale.length} removed.`);
