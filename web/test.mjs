// End-to-end check against a local Worker. Needs Node 22.13+. Run: node test.mjs
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const tmp = mkdtempSync(join(tmpdir(), "crate-web-"));
const KEY = "test-key-that-is-long-enough-123456";
const URL_ = "http://127.0.0.1:8799";

const db = new DatabaseSync(join(tmp, "crate.db"));
db.exec(`CREATE TABLE tracks(id INTEGER PRIMARY KEY, path TEXT, title TEXT, artist TEXT, album TEXT, duration REAL, art TEXT, liked INTEGER, disc_no INTEGER, track_no INTEGER,
  album_artist TEXT DEFAULT '', genre TEXT DEFAULT '', year INTEGER, added_at INTEGER DEFAULT 1, embedded_lyrics TEXT);
CREATE TABLE art(hash TEXT PRIMARY KEY, color TEXT); CREATE TABLE plays(track_id INTEGER, played_at INTEGER); CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT);
CREATE TABLE lyrics_cache(track_id INTEGER PRIMARY KEY, synced TEXT, plain TEXT, source TEXT);
INSERT INTO art VALUES('ab12', '#aa3344'); INSERT INTO lyrics_cache VALUES(2, NULL, '안녕하세요', 'lrclib');
CREATE TABLE translations(text TEXT PRIMARY KEY, meaning TEXT); INSERT INTO translations VALUES('안녕하세요', 'Hello');
CREATE TABLE playlists(id INTEGER PRIMARY KEY, name TEXT); CREATE TABLE playlist_tracks(playlist_id INTEGER, position INTEGER, track_id INTEGER);`);
const add = db.prepare("INSERT INTO tracks(id, path, title, artist, album, duration, art, liked, disc_no, track_no) VALUES(?,?,?,?,?,?,?,?,?,?)");
mkdirSync(join(tmp, "art"));
writeFileSync(join(tmp, "art", "ab12_s.jpg"), "jpg");
writeFileSync(join(tmp, "art", "ab12.jpg"), "big jpg");
writeFileSync(join(tmp, "one.lrc"), "[00:01.50]First line\n[00:04.00]Second line");
for (const [id, name] of [[1, "one.mp3"], [2, "two.mp3"], [3, "three.wma"]]) {
  writeFileSync(join(tmp, name), `audio-${id}-0123456789`);
  add.run(id, join(tmp, name), name, "Artist", "Album", 10, "ab12", 0, 1, id);
}

// A song near KV's 25 MB limit, and one just over it.
const big = randomBytes(24 * 1024 * 1024);
for (const [id, name, data] of [[4, "big.mp3", big], [5, "huge.flac", Buffer.alloc(25 * 1024 * 1024 + 1)]]) {
  writeFileSync(join(tmp, name), data);
  add.run(id, join(tmp, name), name, "Artist", "Album", 10, null, 0, 1, id);
}

const server = spawn("npx", ["--yes", "wrangler@4", "dev", "--port", "8799", "--var", `CRATE_KEY:${KEY}`, "--persist-to", join(tmp, "state")],
  { cwd: here, stdio: "ignore", shell: process.platform === "win32", detached: process.platform !== "win32" });
const publish = () => execFileSync(process.execPath, [join(here, "publish.mjs"), "--url", URL_, "--db", join(tmp, "crate.db"), "--no-lookup"],
  { env: { ...process.env, CRATE_KEY: KEY }, encoding: "utf8" });
const get = (path, headers = {}) => fetch(URL_ + path, { headers });
const owner = { Authorization: `Bearer ${KEY}` };

try {
  for (let i = 0; ; i++) {
    try { await get("/"); break; } catch (e) { if (i > 240) throw e; await new Promise((r) => setTimeout(r, 500)); }
  }
  assert.equal((await get("/api/file/library.json")).status, 401, "locked without a key");
  assert.equal((await get("/api/files", { Authorization: "Bearer wrong" })).status, 401);
  assert.equal((await fetch(URL_ + "/api/login", { method: "POST", body: '{"key":"nope"}' })).status, 401);

  assert.match(publish(), /3 songs.*2 skipped[\s\S]*over 25 MB[\s\S]*Lyrics for 2 of 3[\s\S]*5 uploaded/);
  assert.match(publish(), /0 uploaded, 0 removed/, "second run uploads nothing");

  const login = await fetch(URL_ + "/api/login", { method: "POST", body: JSON.stringify({ key: KEY }) });
  const Cookie = login.headers.get("set-cookie").split(";")[0];
  const lib = await (await get("/api/file/library.json", { Cookie })).json();
  assert.equal(lib.tracks.length, 3);
  assert.equal((await get("/api/file/library.json", { Cookie: Cookie.slice(0, -1) + (Cookie.endsWith("0") ? "1" : "0") })).status, 401, "forged cookie");

  const one = lib.tracks.find((t) => t.title === "one.mp3");
  assert.equal(one.color, "#aa3344");
  assert.equal(await (await get(`/api/file/${one.artBig}`, { Cookie })).text(), "big jpg");
  assert.match((await (await get("/api/file/lyrics.json", { Cookie })).json())[one.file].synced, /First line/);

  const two = lib.tracks.find((t) => t.id === 2);
  assert.deepEqual((await (await get("/api/file/lyrics.json", { Cookie })).json())[two.file].meanings, { "안녕하세요": "Hello" });

  // Likes and playlists made on the phone: an unlocked browser may write that one file and nothing else.
  const put = (path, body, headers) => fetch(URL_ + path, { method: "PUT", headers, body });
  assert.equal((await get("/api/file/state.json", { Cookie })).status, 404);
  assert.equal((await put("/api/file/state.json", "{}", {})).status, 401, "locked browsers cannot write");
  for (const bad of ["nope", "[]", "null", JSON.stringify({ x: "y".repeat(600 * 1024) })]) assert.equal((await put("/api/file/state.json", bad, { Cookie })).status, 400);
  assert.equal((await put("/api/file/state.json", '{"updated":5}', { Cookie })).status, 200);
  for (const path of ["/api/file/library.json", "/api/file/lyrics.json"]) assert.equal((await put(path, "{}", { Cookie })).status, 405, `cookie cannot write ${path}`);
  assert.equal((await fetch(URL_ + "/api/file/state.json", { method: "DELETE", headers: { Cookie } })).status, 405);

  const song = `/api/file/${lib.tracks[0].file}`;
  const part = await get(song, { Cookie, Range: "bytes=2-5" });
  assert.equal(part.status, 206);
  assert.equal(await part.text(), "dio-");
  assert.equal((await get(song, { Cookie, Range: "bytes=-4" }).then((r) => r.text())), "6789");
  assert.equal((await get(song, { Cookie, Range: "bytes=999-" })).status, 416);
  // Phones probe with two bytes, then ask for the rest or jump around.
  const bigSong = `/api/file/${lib.tracks.find((t) => t.title === "big.mp3").file}`;
  for (const [range, from, to] of [[null, 0, big.length], ["bytes=0-", 0, big.length], ["bytes=0-1", 0, 2], ["bytes=12345678-", 12345678, big.length], ["bytes=9000000-9999999", 9000000, 10000000]]) {
    const res = await get(bigSong, range ? { Cookie, Range: range } : { Cookie });
    assert.equal(res.status, range ? 206 : 200, `status for ${range}`);
    assert.equal(res.headers.get("content-length"), String(to - from), `length for ${range}`);
    if (range) assert.equal(res.headers.get("content-range"), `bytes ${from}-${to - 1}/${big.length}`);
    assert.ok(big.subarray(from, to).equals(Buffer.from(await res.arrayBuffer())), `bytes for ${range}`);
  }
  const head = await fetch(URL_ + bigSong, { method: "HEAD", headers: { Cookie } });
  assert.equal(head.headers.get("content-length"), String(big.length));
  assert.equal((await get(`/api/file/songs/${"0".repeat(64)}.mp3`, { Cookie })).status, 404);
  const tooBig = await fetch(`${URL_}/api/file/songs/${"0".repeat(64)}.mp3`, { method: "PUT", headers: owner, body: Buffer.alloc(25 * 1024 * 1024 + 1) });
  assert.equal(tooBig.status, 413);

  for (const method of ["PUT", "DELETE"]) {
    assert.equal((await fetch(URL_ + song, { method, headers: { Cookie }, body: method === "PUT" ? "x" : undefined })).status, 405, `cookie cannot ${method}`);
  }

  db.exec("DELETE FROM tracks WHERE id = 2");
  assert.match(publish(), /1 removed/);
  assert.equal((await (await get("/api/files", owner)).json()).filter((f) => f.key.startsWith("songs/")).length, 2);

  db.exec("DELETE FROM tracks");
  assert.throws(publish, "empty library must not wipe the site");
  // Two songs, two sizes of art, library, lyrics, and the state the phone wrote.
  assert.equal((await (await get("/api/files", owner)).json()).length, 7);
  const page = await get("/");
  assert.match(page.headers.get("content-security-policy"), /script-src 'self'/);
  for (const path of ["/app.js", "/app.css", "/apple-touch-icon.png", "/manifest.webmanifest"]) assert.equal((await get(path)).status, 200, path);
  console.log("All checks passed.");
} finally {
  db.close();
  if (process.platform === "win32") execFileSync("taskkill", ["/pid", String(server.pid), "/t", "/f"], { stdio: "ignore" });
  else process.kill(-server.pid);
  try { rmSync(tmp, { recursive: true, force: true }); } catch { /* Windows may hold the folder briefly */ }
}
