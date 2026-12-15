// End-to-end check against a local Worker. Needs Node 22.13+. Run: node test.mjs
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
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
db.exec(`CREATE TABLE tracks(id INTEGER PRIMARY KEY, path TEXT, title TEXT, artist TEXT, album TEXT, duration REAL, art TEXT, liked INTEGER, disc_no INTEGER, track_no INTEGER);
CREATE TABLE playlists(id INTEGER PRIMARY KEY, name TEXT); CREATE TABLE playlist_tracks(playlist_id INTEGER, position INTEGER, track_id INTEGER);`);
mkdirSync(join(tmp, "art"));
writeFileSync(join(tmp, "art", "ab12_s.jpg"), "jpg");
for (const [id, name] of [[1, "one.mp3"], [2, "two.mp3"], [3, "three.wma"]]) {
  writeFileSync(join(tmp, name), `audio-${id}-0123456789`);
  db.prepare("INSERT INTO tracks VALUES(?,?,?,?,?,?,?,?,?,?)").run(id, join(tmp, name), name, "Artist", "Album", 10, "ab12", 0, 1, id);
}

const server = spawn("npx", ["--yes", "wrangler@4", "dev", "--port", "8799", "--var", `CRATE_KEY:${KEY}`, "--persist-to", join(tmp, "state")],
  { cwd: here, stdio: "ignore", shell: process.platform === "win32", detached: process.platform !== "win32" });
const publish = () => execFileSync(process.execPath, [join(here, "publish.mjs"), "--url", URL_, "--db", join(tmp, "crate.db")],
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

  assert.match(publish(), /2 songs.*1 skipped[\s\S]*3 uploaded/);
  assert.match(publish(), /0 uploaded, 0 removed/, "second run uploads nothing");

  const login = await fetch(URL_ + "/api/login", { method: "POST", body: JSON.stringify({ key: KEY }) });
  const Cookie = login.headers.get("set-cookie").split(";")[0];
  const lib = await (await get("/api/file/library.json", { Cookie })).json();
  assert.equal(lib.tracks.length, 2);
  assert.equal((await get("/api/file/library.json", { Cookie: Cookie.slice(0, -1) + (Cookie.endsWith("0") ? "1" : "0") })).status, 401, "forged cookie");

  const song = `/api/file/${lib.tracks[0].file}`;
  const part = await get(song, { Cookie, Range: "bytes=2-5" });
  assert.equal(part.status, 206);
  assert.equal(await part.text(), "dio-");
  assert.equal((await get(song, { Cookie, Range: "bytes=-4" }).then((r) => r.text())), "6789");
  assert.equal((await get(song, { Cookie, Range: "bytes=999-" })).status, 416);
  for (const method of ["PUT", "DELETE"]) {
    assert.equal((await fetch(URL_ + song, { method, headers: { Cookie }, body: method === "PUT" ? "x" : undefined })).status, 405, `cookie cannot ${method}`);
  }

  db.exec("DELETE FROM tracks WHERE id = 2");
  assert.match(publish(), /1 removed/);
  assert.equal((await (await get("/api/files", owner)).json()).filter((f) => f.key.startsWith("songs/")).length, 1);

  db.exec("DELETE FROM tracks");
  assert.throws(publish, "empty library must not wipe the site");
  assert.equal((await (await get("/api/files", owner)).json()).length, 3);
  console.log("All checks passed.");
} finally {
  db.close();
  if (process.platform === "win32") execFileSync("taskkill", ["/pid", String(server.pid), "/t", "/f"], { stdio: "ignore" });
  else process.kill(-server.pid);
  try { rmSync(tmp, { recursive: true, force: true }); } catch { /* Windows may hold the folder briefly */ }
}
