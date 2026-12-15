// Sends your Crate library to your own site. Usage:
//   CRATE_KEY=... node publish.mjs --url https://crate-web.you.workers.dev [--db path] [--dry-run] [--allow-paid]
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, extname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { parseArgs } from "node:util";

const { values: opt } = parseArgs({
  options: { url: { type: "string" }, db: { type: "string" }, "dry-run": { type: "boolean" }, "allow-paid": { type: "boolean" } },
});
const die = (msg) => { console.error(msg); process.exit(1); };
const key = process.env.CRATE_KEY;
const dbPath = opt.db ?? join(process.env.APPDATA ?? join(homedir(), ".local/share"), "app.crate.player", "crate.db");
if (!opt.url || !key) die("Need --url and the CRATE_KEY environment variable.");
if (!/^https:|^http:\/\/(localhost|127\.0\.0\.1)/.test(opt.url)) die("Use an https:// URL so your key is not sent in the clear.");
if (!existsSync(dbPath)) die(`No Crate library at ${dbPath}. Open Crate and add a folder first, or pass --db.`);

const PLAYABLE = new Set(["mp3", "m4a", "aac", "flac", "wav", "ogg", "oga", "opus"]);
const MAX_UPLOAD = 100e6; // Cloudflare free plan request limit
const FREE_BYTES = 9.5e9; // R2 gives 10 GB free; leave headroom

const db = new DatabaseSync(dbPath, { readOnly: true });
const rows = db.prepare("SELECT id, path, title, artist, album, duration, art, liked FROM tracks ORDER BY artist, album, disc_no, track_no, title").all();

const local = new Map(); // remote name -> { path, size }
const tracks = [];
const skipped = [];
for (const t of rows) {
  let ext = extname(t.path).slice(1).toLowerCase();
  if (!PLAYABLE.has(ext)) { skipped.push(`${t.path} (browsers cannot play .${ext})`); continue; }
  if (ext === "oga") ext = "ogg";
  let data;
  try { data = readFileSync(t.path); } catch { skipped.push(`${t.path} (cannot read)`); continue; }
  if (data.length > MAX_UPLOAD) { skipped.push(`${t.path} (over 100 MB)`); continue; }
  const file = `songs/${createHash("sha256").update(data).digest("hex")}.${ext}`;
  local.set(file, { path: t.path, size: data.length });

  let art = null;
  if (t.art && /^[a-f0-9]{1,64}$/.test(t.art)) {
    const path = join(dirname(dbPath), "art", `${t.art}_s.jpg`);
    if (existsSync(path)) {
      art = `art/${t.art}_s.jpg`;
      local.set(art, { path, size: readFileSync(path).length });
    }
  }
  tracks.push({ id: t.id, file, art, title: t.title, artist: t.artist, album: t.album, duration: t.duration, liked: !!t.liked });
}

const playlists = db.prepare("SELECT id, name FROM playlists ORDER BY name").all().map((p) => ({
  name: p.name,
  trackIds: db.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ? ORDER BY position").all(p.id).map((r) => r.track_id),
}));

// An empty result usually means an unplugged drive. Never wipe the site over that.
if (!tracks.length) die(`Nothing to publish.\n${skipped.join("\n")}`);
const total = [...local.values()].reduce((n, f) => n + f.size, 0);
console.log(`${tracks.length} songs, ${(total / 1e9).toFixed(2)} GB, ${skipped.length} skipped`);
for (const s of skipped) console.log(`  skipped: ${s}`);
if (total > FREE_BYTES && !opt["allow-paid"]) die("That is over the free 10 GB. Publish a smaller library, or add --allow-paid to accept charges.");
if (opt["dry-run"]) process.exit(0);

async function api(path, method = "GET", body) {
  const res = await fetch(new URL(path, opt.url), { method, body, headers: { Authorization: `Bearer ${key}` } });
  if (!res.ok) die(`${method} ${path} failed: ${res.status} ${await res.text()}\nRun the same command again to resume.`);
  return res.json();
}

const remote = new Set((await api("/api/files")).map((f) => f.key));
const missing = [...local].filter(([name]) => !remote.has(name));
for (const [i, [name, f]] of missing.entries()) {
  console.log(`[${i + 1}/${missing.length}] ${f.path}`);
  await api(`/api/file/${name}`, "PUT", readFileSync(f.path));
}
// Library first, deletes second: the site never points at a song that is gone.
await api("/api/file/library.json", "PUT", JSON.stringify({ tracks, playlists }));
const stale = [...remote].filter((name) => /^(songs|art)\//.test(name) && !local.has(name));
for (const name of stale) await api(`/api/file/${name}`, "DELETE");
console.log(`Done: ${missing.length} uploaded, ${stale.length} removed.`);
