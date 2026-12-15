// Your songs, plus what you change from this site: likes, added songs and playlists made here.
import { emit } from "./ui.js";

export const src = (name) => `/api/file/${name}`;
/** deletes: songs you removed, by file: { title, artist, at, undone }. stats: how each song went, see learn(). */
const blank = () => ({ updated: 0, likes: {}, adds: {}, playlists: [], deletes: {}, stats: {}, forgot: 0 });

/** all: every song on the site. tracks: without the ones you deleted. */
export const lib = { all: [], tracks: [], pcPlaylists: [], byId: new Map(), byFile: new Map(), mine: blank() };

const store = {
  get(key, fallback) { try { return JSON.parse(localStorage.getItem(key)) ?? fallback; } catch { return fallback; } },
  set(key, value) { try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* full or blocked */ } },
};
export { store };

/** Choices kept on this device. gap: seconds of quiet between songs. */
const PREFS = { gap: 0.3, autoplay: true, keepGoing: true, awake: true };
export const pref = (key) => store.get("prefs", {})[key] ?? PREFS[key];
export function setPref(key, value) { store.set("prefs", { ...store.get("prefs", {}), [key]: value }); emit("pref", key); }

/** Loads everything. Returns the HTTP status: 401 means locked. */
let lyricsFile = null;
export async function load() {
  const res = await fetch(src("library.json"));
  if (!res.ok && res.status !== 404) return res.status;
  const data = res.ok ? await res.json() : { tracks: [], playlists: [] };
  // Older uploads lack some of these.
  const empty = { albumArtist: "", genre: "", year: null, trackNo: null, discNo: null, addedAt: 0, plays: 0, color: null, artBig: null, head: null, tail: null, taste: 0 };
  lib.all = data.tracks.map((t) => ({ ...empty, ...t }));
  lib.pcPlaylists = data.playlists;
  lyricsFile = null;
  lib.mine = clean(store.get("mine", null));
  hideDeleted();
  await syncMine();
  return 200;
}
function hideDeleted() {
  lib.tracks = lib.all.filter((t) => !isDeleted(t));
  lib.byId = new Map(lib.tracks.map((t) => [t.id, t]));
  lib.byFile = new Map(lib.tracks.map((t) => [t.file, t]));
  loves = null;
}

// ---------- changes made here ----------

const clean = (m) => ({ ...blank(), ...(m && typeof m === "object" ? m : {}) });
let saving;

/** For likes and playlists, whichever copy changed last wins: this device's or the site's. What you deleted and how songs went is added up. */
export async function syncMine() {
  const res = await fetch(src("state.json")).catch(() => null);
  if (!res || (!res.ok && res.status !== 404)) return;
  const remote = clean(res.ok ? await res.json() : null), mine = lib.mine;
  const deletes = { ...remote.deletes };
  for (const [file, d] of Object.entries(mine.deletes)) if (!(deletes[file]?.at > d.at)) deletes[file] = d;
  const { stats, forgot } = mergeStats(mine, remote);
  const newer = remote.updated > mine.updated, hidden = lib.tracks.length;
  lib.mine = { ...(newer ? remote : mine), deletes, stats, forgot };
  store.set("mine", lib.mine);
  hideDeleted();
  if (newer || hidden !== lib.tracks.length) emit("library");
  if (JSON.stringify(lib.mine) !== JSON.stringify(remote)) push();
}
function mergeStats(a, b) {
  if (a.forgot !== b.forgot) { const { stats, forgot } = a.forgot > b.forgot ? a : b; return { stats, forgot }; }
  const stats = { ...b.stats };
  for (const [file, s] of Object.entries(a.stats)) {
    const other = stats[file];
    stats[file] = other ? Object.fromEntries(Object.keys({ ...other, ...s }).map((k) => [k, Math.max(s[k] ?? 0, other[k] ?? 0)])) : s;
  }
  return { stats, forgot: a.forgot };
}

async function push() {
  clearTimeout(saving);
  saving = null;
  const body = JSON.stringify(lib.mine);
  // keepalive lets it finish when the app is being closed; browsers allow that up to 64 KB.
  await fetch(src("state.json"), { method: "PUT", body, keepalive: body.length < 60000 }).catch(() => {});
}

function changed() {
  for (const [file, liked] of Object.entries(lib.mine.likes)) {
    if (!lib.byFile.has(file) || lib.byFile.get(file).liked === liked) delete lib.mine.likes[file];
  }
  // Your PC has deleted these by now.
  const here = new Set(lib.all.map((t) => t.file));
  for (const key of ["deletes", "stats"]) for (const file of Object.keys(lib.mine[key])) if (!here.has(file)) delete lib.mine[key][file];
  loves = null;
  lib.mine.updated = Date.now();
  store.set("mine", lib.mine);
  clearTimeout(saving);
  saving = setTimeout(push, 1500);
  emit("library");
}

document.addEventListener("visibilitychange", () => {
  if (document.hidden) { if (saving) push(); }
  else if (lib.tracks.length) syncMine();
});

export const isLiked = (t) => lib.mine.likes[t.file] ?? t.liked;
export function setLiked(t, liked) {
  lib.mine.likes[t.file] = liked;
  changed();
}

export function playlists() {
  const files = (list) => list.map((f) => lib.byFile.get(f)).filter(Boolean);
  return [
    ...lib.pcPlaylists.map((p) => {
      const own = p.trackIds.map((id) => lib.byId.get(id)).filter(Boolean);
      const added = files(lib.mine.adds[p.name] ?? []).filter((t) => !own.includes(t));
      return { id: `pc:${p.name}`, name: p.name, tracks: [...own, ...added], added };
    }),
    ...lib.mine.playlists.map((p) => { const tracks = files(p.files); return { id: `me:${p.id}`, name: p.name, tracks, added: tracks, mine: true }; }),
  ];
}

const listOf = (id) => (id.startsWith("pc:") ? (lib.mine.adds[id.slice(3)] ??= []) : lib.mine.playlists.find((p) => `me:${p.id}` === id).files);

export function addToPlaylist(id, tracks) {
  const have = new Set(playlists().find((p) => p.id === id).tracks);
  const fresh = tracks.filter((t) => !have.has(t));
  if (fresh.length) { listOf(id).push(...fresh.map((t) => t.file)); for (const t of fresh) learn(t, "added"); changed(); }
  return fresh.length;
}
export function removeFromPlaylist(id, t) {
  const list = listOf(id), at = list.indexOf(t.file);
  if (at >= 0) { list.splice(at, 1); changed(); }
}
export function createPlaylist(name, tracks = []) {
  const id = Date.now().toString(36);
  lib.mine.playlists.push({ id, name, files: tracks.map((t) => t.file) });
  changed();
  return `me:${id}`;
}
export function renamePlaylist(id, name) { lib.mine.playlists.find((p) => `me:${p.id}` === id).name = name; changed(); }
export function deletePlaylist(id) { lib.mine.playlists = lib.mine.playlists.filter((p) => `me:${p.id}` !== id); changed(); }

// ---------- deleting songs ----------

const isDeleted = (t) => lib.mine.deletes[t.file] && !lib.mine.deletes[t.file].undone;
/** Hides a song here and asks Crate on the PC to delete its file. */
export function deleteSong(t) {
  lib.mine.deletes[t.file] = { title: t.title, artist: t.artist, at: Date.now() };
  hideDeleted();
  changed();
}
export function undoDelete(file) {
  lib.mine.deletes[file] = { ...lib.mine.deletes[file], at: Date.now(), undone: true };
  hideDeleted();
  changed();
}
export const waitingToGo = () => lib.all.filter(isDeleted);

// ---------- what you enjoy ----------

/** Adds to what Crate knows about a song: seconds, finished, skipped, repeats or added (to the queue or a playlist). */
export function learn(t, what, n = 1) {
  const s = (lib.mine.stats[t.file] ??= {});
  s[what] = (s[what] ?? 0) + n;
  loves = null;
  store.set("mine", lib.mine);
  unsent = true;
}
let unsent = false;
setInterval(() => { if (unsent && !document.hidden) { unsent = false; syncMine(); } }, 5 * 60000);
export function forgetTaste() {
  lib.mine.stats = {};
  lib.mine.forgot = Date.now();
  changed();
}

let loves = null;
/** How much you seem to enjoy each song. Songs you have not played yet borrow a little from their artist and genre. */
export function taste() {
  if (loves) return loves;
  const own = new Map(), sums = new Map();
  const groups = (t) => [t.artist && `a:${t.artist}`, t.genre && `g:${t.genre}`].filter(Boolean);
  for (const t of lib.tracks) {
    const s = lib.mine.stats[t.file] ?? {};
    const score = (isLiked(t) ? 3 : 0) + Math.min(12, (s.seconds ?? 0) / (t.duration || 200)) * 0.5 + Math.min(12, s.finished ?? 0) * 0.4
      + Math.min(6, s.repeats ?? 0) + Math.min(5, s.added ?? 0) * 0.8 - Math.min(8, s.skipped ?? 0) * 0.9 + Math.log1p(t.plays) * 0.7 + t.taste;
    own.set(t, score);
    for (const g of groups(t)) { const x = sums.get(g) ?? [0, 0]; x[0] += score; x[1]++; sums.set(g, x); }
  }
  loves = new Map(lib.tracks.map((t) => {
    const borrowed = groups(t).map((g) => sums.get(g)[0] / sums.get(g)[1]);
    return [t, own.get(t) + (borrowed.length ? borrowed.reduce((a, b) => a + b) / borrowed.length : 0) * 0.5];
  }));
  return loves;
}

/** Songs by chance, where the ones you enjoy come up more often and every other song still can. */
export function picks(n, { not = new Set(), like, random = Math.random, pull = 0.7 } = {}) {
  const score = taste(), weight = (t) => 1 + Math.max(0, score.get(t)) * pull + (like && t.artist === like.artist ? 2 : 0) + (like?.genre && t.genre === like.genre ? 1.5 : 0);
  return lib.tracks.filter((t) => !not.has(t)).map((t) => [random() ** (1 / weight(t)), t]).sort((a, b) => b[0] - a[0]).slice(0, n).map(([, t]) => t);
}

// ---------- what this device played ----------

export const played = () => store.get("played", []).map((f) => lib.byFile.get(f)).filter(Boolean);
export function notePlayed(t) {
  store.set("played", [t.file, ...store.get("played", []).filter((f) => f !== t.file)].slice(0, 60));
}

// ---------- groups ----------

const byName = (a, b) => a.localeCompare(b, undefined, { sensitivity: "base" });
const group = (key) => {
  const out = new Map();
  for (const t of lib.tracks) {
    const k = key(t);
    if (k) out.get(k)?.push(t) ?? out.set(k, [t]);
  }
  return out;
};

export const albumKey = (t) => (t.album ? `${(t.albumArtist || t.artist).toLowerCase()}\u001f${t.album.toLowerCase()}` : "");
export const albums = () => [...group(albumKey)].map(([key, tracks]) => ({
  key, title: tracks[0].album, artist: tracks[0].albumArtist || tracks[0].artist, year: tracks[0].year, addedAt: Math.max(...tracks.map((t) => t.addedAt)),
  tracks: tracks.sort((a, b) => (a.discNo ?? 1) - (b.discNo ?? 1) || (a.trackNo ?? 0) - (b.trackNo ?? 0) || byName(a.title, b.title)),
})).sort((a, b) => byName(a.title, b.title));
export const artists = () => [...group((t) => t.artist)].map(([name, tracks]) => ({ name, tracks })).sort((a, b) => byName(a.name, b.name));
export const genres = () => [...group((t) => t.genre.split(/[/;,|]/)[0].trim())].map(([name, tracks]) => ({ name, tracks })).sort((a, b) => b.tracks.length - a.tracks.length);
export const newest = () => [...lib.tracks].sort((a, b) => b.addedAt - a.addedAt || byName(a.title, b.title));

// ---------- mixes: the same all day, new tomorrow ----------

function dice(seed) {
  let a = [...String(seed)].reduce((n, c) => Math.imul(n ^ c.charCodeAt(0), 16777619), 2166136261);
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
export function shuffled(list, random = Math.random) {
  const out = [...list];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** Songs most like this one, starting with it: same artist, genre and years score highest. */
export function radio(seed, random = Math.random) {
  const score = (t) => (t.artist === seed.artist ? 3 : 0) + (t.genre && t.genre === seed.genre ? 3 : 0)
    + (t.year && seed.year ? Math.max(0, 2 - Math.abs(t.year - seed.year) / 4) : 0) + Math.max(-1, Math.min(2, taste().get(t) * 0.25)) + random() * 1.5;
  const rest = lib.tracks.filter((t) => t !== seed).map((t) => [score(t), t]).sort((a, b) => b[0] - a[0]);
  return [seed, ...rest.map(([, t]) => t)].slice(0, 50);
}

let made = { key: "" };
export function mixes() {
  const day = new Date().toDateString(), key = `${day}|${lib.tracks.length}|${lib.tracks.filter(isLiked).length}`;
  if (made.key !== key) made = { key, list: makeMixes(day) };
  return made.list;
}
function makeMixes(day) {
  const out = artists().filter((a) => a.tracks.length >= 3).sort((a, b) => b.tracks.length - a.tracks.length || byName(a.name, b.name)).slice(0, 5)
    .map((a) => ({ id: `artist:${a.name}`, title: `${a.name} Mix`, tracks: radio(a.tracks[0], dice(day + a.name)) }));
  const liked = lib.tracks.filter(isLiked);
  if (liked.length >= 5) out.unshift({ id: "liked", title: "Liked Mix", tracks: shuffled(liked, dice(`${day}liked`)) });
  for (const [decade, tracks] of group((t) => t.year && `${Math.floor(t.year / 10) * 10}s`)) {
    if (tracks.length >= 6) out.push({ id: `decade:${decade}`, title: `${decade} Mix`, tracks: shuffled(tracks, dice(day + decade)) });
  }
  if (lib.tracks.length >= 10) out.unshift({ id: "daily", title: "Daily Mix", tracks: picks(50, { random: dice(day) }) });
  const loved = lib.tracks.filter((t) => taste().get(t) >= 2.5);
  if (loved.length >= 5) out.unshift({ id: "favorites", title: "Your Favorites", tracks: picks(Math.min(40, Math.ceil(loved.length * 1.3)), { random: dice(`${day}love`), pull: 6 }) });
  return out;
}

// ---------- lyrics ----------

export async function lyrics(t) {
  lyricsFile ??= fetch(src("lyrics.json")).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  const all = await lyricsFile;
  if (!all) { lyricsFile = null; return { missing: true }; }
  const found = all[t.file];
  return { synced: found?.synced ? parseLrc(found.synced) : null, plain: found?.plain || null, meanings: found?.meanings ?? {} };
}

function parseLrc(text) {
  const lines = [];
  for (const raw of text.split(/\r?\n/)) {
    const stamps = [...raw.matchAll(/\[(\d+):(\d+(?:[.:]\d+)?)\]/g)];
    const words = raw.replace(/\[[^\]]*\]/g, "").replace(/<[^>]*>/g, "").trim();
    for (const [, m, s] of stamps) lines.push({ time: m * 60 + Number(s.replace(":", ".")), text: words });
  }
  return lines.length ? lines.sort((a, b) => a.time - b.time) : null;
}

// ---------- colors ----------

const tints = new Map();

/** A color from the artwork, dark enough for white text on top. */
export async function tint(t) {
  if (!t?.art) return "#3a3a44";
  if (!tints.has(t.art)) tints.set(t.art, (t.color ? Promise.resolve(rgb(t.color)) : sample(src(t.art))).then(darken, () => "#3a3a44"));
  return tints.get(t.art);
}
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

async function sample(url) {
  const img = new Image();
  img.src = url;
  await img.decode();
  const c = document.createElement("canvas");
  c.width = c.height = 24;
  const ctx = c.getContext("2d");
  ctx.drawImage(img, 0, 0, 24, 24);
  const px = ctx.getImageData(0, 0, 24, 24).data;
  const sum = [0, 0, 0];
  let total = 0;
  for (let i = 0; i < px.length; i += 4) {
    // Vivid pixels count for more, so a little color beats a lot of black.
    const weight = 4 + Math.max(px[i], px[i + 1], px[i + 2]) - Math.min(px[i], px[i + 1], px[i + 2]);
    for (let k = 0; k < 3; k++) sum[k] += px[i + k] * weight;
    total += weight;
  }
  return sum.map((v) => v / total);
}

function darken([r, g, b]) {
  [r, g, b] = [r / 255, g / 255, b / 255];
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min, l = (max + min) / 2;
  const s = d ? d / (1 - Math.abs(2 * l - 1)) : 0;
  const hue = !d ? 0 : max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return `hsl(${Math.round(hue * 60)} ${Math.round(Math.min(0.6, s) * 100)}% ${Math.round(Math.min(0.32, Math.max(0.2, l)) * 100)}%)`;
}
