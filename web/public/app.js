// Screens. Data is in library.js, playback in player.js, the full-screen player in nowplaying.js.
import { ask, confirm, count, drag, emit, h, hold, icon, iconButton, menu, on, setIcon, sheet, slider, swipeRow, time, toast, toggleSwitch } from "./ui.js";
import {
  addToPlaylist, albumKey, albums, artists, createPlaylist, deletePlaylist, deleteSong, forgetTaste, genres, isLiked, lib, load, mixes, newest, played,
  playlists, pref, radio, removeFromPlaylist, renamePlaylist, setLiked, setPref, src, store, taste, tint, undoDelete, waitingToGo,
} from "./library.js";
import { audio, dropSong, next, P, playing, playList, previous, queue, queuedAt, relink, restore, shuffleList, toggle, unqueue } from "./player.js";
import { setupBar, setupNowPlaying } from "./nowplaying.js";

const $ = (id) => document.getElementById(id);
const go = (hash) => { location.hash = hash; };
const link = (...parts) => "#/" + parts.map(encodeURIComponent).join("/");

// ---------- pieces ----------

/** Artwork for one song or, with four different covers, a collage. */
export function cover(tracks, { big = false, name = "music", cls = "" } = {}) {
  const arts = [...new Map(tracks.filter((t) => t?.art).map((t) => [t.art, t])).values()];
  const img = (t) => h("img", { src: src((big && t.artBig) || t.art), alt: "", loading: big ? "eager" : "lazy", decoding: "async", draggable: false, onerror: (e) => e.target.remove() });
  const box = h(`div.cover${cls}`, { "aria-hidden": "true" }, icon(name, big ? 64 : 22));
  if (arts.length >= 4) box.append(h("div.collage", {}, arts.slice(0, 4).map(img)));
  else if (arts.length) box.append(img(arts[0]));
  return box;
}
const likedCover = (size = 22) => h("div.cover.liked", { "aria-hidden": "true" }, icon("heart-fill", size));
const songsCover = (size = 22) => h("div.cover.all", { "aria-hidden": "true" }, icon("music", size));

export function heart(t, size = 22) {
  const b = iconButton("heart", "", () => {
    const liked = !isLiked(t);
    setLiked(t, liked);
    b.classList.toggle("pop", liked);
    toast(liked ? "Added to Liked Songs" : "Removed from Liked Songs");
  }, size, ".heart");
  b.dataset.heart = t.file;
  b.dataset.size = size;
  paintHeart(b);
  return b;
}
function paintHeart(b) {
  const liked = isLiked(lib.byFile.get(b.dataset.heart));
  setIcon(b, liked ? "heart-fill" : "heart", liked ? "Remove from Liked Songs" : "Save to Liked Songs", b.dataset.size);
  b.setAttribute("aria-pressed", liked);
}

function askDelete(t) {
  confirm(`Delete ${t.title}?`, "It leaves Crate here right away. The next time Crate is open on your PC, the file moves to the Recycle Bin there. Until then you can undo this in Settings.", "Delete song", () => {
    deleteSong(t);
    dropSong(t);
    toast(`Deleted ${t.title}`);
  });
}
/** What swiping a song to the left does depends on where it is. */
function takeAway(t) {
  const [name, ...rest] = parts(here()), id = rest.join("/");
  if (name === "playlist" && playlists().find((p) => p.id === id)?.added.includes(t)) { removeFromPlaylist(id, t); return toast("Removed from this playlist"); }
  if (name === "liked") { setLiked(t, false); return toast("Removed from Liked Songs"); }
  askDelete(t);
}

export function songMenu(t, playlistId) {
  const at = queuedAt(t);
  const list = playlistId && playlists().find((p) => p.id === playlistId);
  const liked = isLiked(t);
  menu(h("div.sheet-head", {}, cover([t]), h("div", {}, h("b", {}, t.title), h("span", {}, t.artist))), [
    { icon: liked ? "heart-fill" : "heart", label: liked ? "Remove from Liked Songs" : "Save to Liked Songs", action: () => setLiked(t, !liked) },
    { icon: "plus", label: "Add to playlist", action: () => pickPlaylist([t]) },
    list?.added.includes(t) && { icon: "trash", label: "Remove from this playlist", action: () => removeFromPlaylist(playlistId, t) },
    { icon: "top", label: "Play next", action: () => queue([t], "top") },
    { icon: "up", label: "Add to priority queue", action: () => queue([t], "first") },
    { icon: "end", label: "Add to the end of the queue", action: () => queue([t], "end") },
    at >= 0 && t !== P.current && { icon: "close", label: "Remove from queue", action: () => { unqueue(at); toast("Removed from the queue"); } },
    { icon: "radio", label: "Go to song radio", action: () => playList(radio(t), 0, { name: `${t.title} Radio`, hash: "" }) },
    t.artist && { icon: "user", label: "Go to artist", action: () => { emit("close"); go(link("artist", t.artist)); } },
    t.album && { icon: "disc", label: "Go to album", action: () => { emit("close"); go(link("album", albumKey(t))); } },
    { icon: "trash", label: "Delete song", danger: true, action: () => askDelete(t) },
  ]);
}

function pickPlaylist(tracks) {
  const close = sheet("Add to playlist", h("h2.sheet-title", {}, "Add to playlist"), h("div.menu", {},
    h("button.menu-item", { onclick: () => { close(); newPlaylist(tracks); } }, h("div.cover", {}, icon("plus", 22)), h("span", {}, "New playlist")),
    playlists().map((p) => h("button.menu-item", {
      onclick: () => { close(); toast(addToPlaylist(p.id, tracks) ? `Added to ${p.name}` : `Already in ${p.name}`); },
    }, cover(p.tracks), h("span", {}, p.name, h("small", {}, count(p.tracks.length, "song")))))));
}
const newPlaylist = (tracks = []) => ask("New playlist", "Create", "My playlist", (name) => {
  const id = createPlaylist(name, tracks);
  tracks.length ? toast(`Added to ${name}`) : go(link("playlist", id));
});

/** Song rows. from: the list they play from. */
function songs(tracks, from, { numbers = false, art = true, playlistId } = {}) {
  return h("div.songs", {}, tracks.map((t, i) => h("div.song", { "data-file": t.file, oncontextmenu: (e) => { e.preventDefault(); songMenu(t, playlistId); } },
    h("button.hit", { onclick: () => (t === P.current && P.from.hash === from.hash ? toggle() : playList(tracks, i, from)), "aria-label": `Play ${t.title} by ${t.artist || "unknown artist"}` },
      numbers && h("span.n", {}, String(numbers === "album" ? t.trackNo ?? i + 1 : i + 1)),
      art && cover([t]),
      h("span.text", {}, h("b", {}, t.title), h("small", {}, t.artist || "Unknown artist")),
      h("span.album", {}, t.album),
      h("i.eq", { "aria-hidden": "true" }, h("i"), h("i"), h("i"))),
    isLiked(t) && h("span.liked-mark", { title: "Liked" }, icon("heart-fill", 14)),
    h("span.time", {}, time(t.duration)),
    iconButton("more", `More options for ${t.title}`, () => songMenu(t, playlistId), 22))));
}

const card = ({ title, sub, tracks, hash, round, art }) => h(`div.card${round ? ".round" : ""}`, {},
  h("a", { href: hash }, h("div.card-art", {}, art ?? cover(tracks, { name: round ? "user" : "music" })), h("b", {}, title), sub && h("small", {}, sub)),
  h("button.play-dot", { "aria-label": `Play ${title}`, onclick: () => playList(tracks, 0, { name: title, hash }) }, icon("play", 22)));
const shelf = (title, cards, more) => cards.length > 0 && h("section.shelf", {},
  h("div.shelf-head", {}, h("h2", {}, title), more && h("a", { href: more }, "Show all")), h("div.shelf-row", {}, cards));

const names = (tracks) => {
  const all = [...new Set(tracks.map((t) => t.artist).filter(Boolean))];
  return all.slice(0, 3).join(", ") + (all.length > 3 ? " and more" : "");
};
const albumCard = (a) => ({ title: a.title, sub: a.artist, tracks: a.tracks, hash: link("album", a.key) });
const artistCard = (a) => ({ title: a.name, sub: "Artist", tracks: a.tracks, hash: link("artist", a.name), round: true });
const listCard = (p) => ({ title: p.name, sub: `Playlist · ${count(p.tracks.length, "song")}`, tracks: p.tracks, hash: link("playlist", p.id) });
const mixCard = (m) => ({ title: m.title, sub: names(m.tracks), tracks: m.tracks, hash: link("mix", m.id) });

const back = () => iconButton("back", "Back", () => (history.length > 1 ? history.back() : go("#/")), 26, ".back");
const pageHead = (title, ...extra) => h("header.page-head", {}, h("h1", {}, title), h("span.grow"), extra);

const plain = (s) => s.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase();
let filter = { hash: "", text: "" };
/** A search box for one list. It hides rows rather than building a new list, so playing carries on through all of it. */
function listSearch(hash, title, list, tracks) {
  if (filter.hash !== hash) filter = { hash, text: "" };
  const keys = tracks.map((t) => plain(`${t.title} ${t.artist} ${t.album}`)), none = h("p.stage-note", { hidden: true });
  const clear = iconButton("close", "Clear", () => { input.value = ""; show(); input.focus(); }, 16, ".clear");
  const input = h("input", {
    type: "search", placeholder: `Search in ${title}`, "aria-label": `Search in ${title}`, value: filter.text, autocomplete: "off",
    autocapitalize: "off", spellcheck: false, enterKeyHint: "search", oninput: () => show(), onkeydown: (e) => e.key === "Enter" && input.blur(),
  });
  function show() {
    filter.text = input.value;
    clear.hidden = !input.value;
    const words = plain(input.value).split(/\s+/).filter(Boolean);
    let hits = 0;
    [...list.children].forEach((row, i) => { const hit = words.every((w) => keys[i].includes(w)); row.hidden = !hit; hits += hit; });
    none.hidden = hits > 0;
    none.textContent = `No songs here match "${input.value.trim()}"`;
  }
  show();
  return [h("label.field.find", {}, icon("search", 18), input, clear), none];
}

/** The header, big play button and song list shared by albums, artists, playlists and mixes. */
function collection({ kind, title, tracks, sub, hash, round, art, color, options = {}, actions = [], after }) {
  const from = { name: title, hash };
  const seconds = tracks.reduce((n, t) => n + t.duration, 0);
  const length = seconds >= 3600 ? `${Math.floor(seconds / 3600)} hr ${Math.floor((seconds % 3600) / 60)} min` : `${Math.round(seconds / 60)} min`;
  const playAll = () => (P.from.hash === hash && P.current ? toggle() : playList(tracks, P.shuffle ? Math.floor(Math.random() * tracks.length) : 0, from));
  const list = tracks.length > 0 && songs(tracks, from, options);
  const [find, none] = tracks.length > 1 ? listSearch(hash, title, list, tracks) : [];
  const view = h("div.collection", { "--c": color ?? "#3a3a44" },
    h("div.top", {}, back(), h("span.top-title", {}, title)),
    h("header.hero", {}, art ?? cover(tracks, { big: true, cls: round ? ".round" : "" }),
      h("div.hero-text", {}, h("small", {}, kind), h("h1", { className: title.length > 22 ? "long" : "" }, title), sub && h("p", {}, sub),
        h("p.meta", {}, tracks.length ? `${count(tracks.length, "song")}, ${length}` : "No songs yet"))),
    (tracks.length > 0 || actions.length > 0) && h("div.actions", {}, actions, h("span.grow"), tracks.length > 0 && [
      iconButton("shuffle", `Shuffle ${title}`, () => shuffleList(tracks, from), 26),
      h("button.play-big", { "data-from": hash, onclick: playAll }, icon("play", 28))]),
    find, list || h("div.empty", {}, h("p", {}, "Tap ⋯ next to any song and choose Add to playlist.")),
    none, after);
  if (!color) tint(tracks.find((t) => t.art)).then((c) => view.style.setProperty("--c", c));
  return view;
}

// ---------- screens ----------

const GREETINGS = {
  late: ["Late night listening", "Still up?", "Songs for the small hours", "The quiet hours"],
  early: ["Up early", "Good morning", "First song of the day?", "Ease into the day"],
  morning: ["Good morning", "Morning, what's playing?", "Start the day with a song", "Morning soundtrack"],
  afternoon: ["Good afternoon", "Afternoon soundtrack", "Keep the day moving", "Time for a good song?"],
  evening: ["Good evening", "Wind down with something good", "Evening soundtrack", "How about some music?"],
  night: ["Good evening", "Night mode", "One more song?", "Lights low, volume up"],
};
let greeted = {};
function greeting() {
  const hour = new Date().getHours();
  const part = hour < 5 ? "late" : hour < 8 ? "early" : hour < 12 ? "morning" : hour < 17 ? "afternoon" : hour < 21 ? "evening" : "night";
  if (greeted.part !== part) {
    const lines = GREETINGS[part].filter((l) => l !== store.get("greeting", ""));
    greeted = { part, line: lines[Math.floor(Math.random() * lines.length)] };
    store.set("greeting", greeted.line);
  }
  return greeted.line;
}

const gone = (what) => h("div.empty", {}, h("h2", {}, `That ${what} isn't here`), h("p", {}, "It may have been removed from your library."), h("a.pill", { href: "#/" }, "Go Home"));

function home() {
  if (!lib.tracks.length) return h("div.empty", {}, icon("music", 44), h("h2", {}, "No songs yet"), h("p", {}, "Send your library from your computer with publish.mjs, then reopen Crate."));
  const all = albums(), byKey = new Map(all.map((a) => [a.key, a]));
  const jump = [...new Set(played().map(albumKey))].map((k) => byKey.get(k)).filter(Boolean);
  const daily = mixes(), lists = playlists().filter((p) => p.tracks.length);
  const fresh = [...all].sort((a, b) => b.addedAt - a.addedAt);
  const top = artists().sort((a, b) => b.tracks.length - a.tracks.length);
  const tiles = [
    { title: "Liked Songs", hash: "#/liked", art: likedCover() },
    { title: "All Songs", hash: "#/songs", art: songsCover() },
    ...lists.slice(0, 2).map(listCard), ...jump.slice(0, 3).map(albumCard), ...daily.map(mixCard), ...fresh.map(albumCard),
  ].slice(0, 8);
  return h("div.home", {}, h("div.glow"),
    pageHead(greeting(), iconButton("settings", "Settings", settings, 24)),
    installCard(),
    h("div.tiles", {}, tiles.map((t) => h("a.tile", { href: t.hash }, t.art ?? cover(t.tracks), h("b", {}, t.title)))),
    shelf("Jump back in", jump.slice(0, 12).map(albumCard).map(card)),
    shelf("Made for you", daily.map(mixCard).map(card)),
    shelf(fresh[0]?.addedAt ? "Recently added" : "Albums", fresh.slice(0, 14).map(albumCard).map(card), "#/library/albums"),
    shelf("Your top artists", top.slice(0, 14).map(artistCard).map(card), "#/library/artists"),
    shelf("Your playlists", lists.map(listCard).map(card), "#/library"));
}

let searched = "";
function search() {
  const results = h("div.results");
  const clear = iconButton("close", "Clear search", () => { input.value = ""; show(); input.focus(); }, 18, ".clear");
  const input = h("input", {
    type: "search", placeholder: "Songs, artists, albums", "aria-label": "Search your library", value: searched, autocomplete: "off",
    autocapitalize: "off", spellcheck: false, enterKeyHint: "search", oninput: () => show(), onkeydown: (e) => e.key === "Enter" && input.blur(),
  });
  function show() {
    searched = input.value;
    clear.hidden = !searched;
    results.replaceChildren(...(searched.trim() ? found(searched) : browse()));
    paint();
  }
  show();
  return h("div.search", {}, pageHead("Search"), h("label.field", {}, icon("search", 20), input, clear), results);
}
function found(text) {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  const hit = (s) => words.every((w) => s.toLowerCase().includes(w));
  const starts = (s) => (s.toLowerCase().startsWith(words[0]) ? 0 : 1);
  const tracks = lib.tracks.filter((t) => hit(`${t.title} ${t.artist} ${t.album}`)).sort((a, b) => starts(a.title) - starts(b.title));
  const people = artists().filter((a) => hit(a.name)), records = albums().filter((a) => hit(`${a.title} ${a.artist}`)), lists = playlists().filter((p) => hit(p.name));
  if (!tracks.length && !people.length && !records.length && !lists.length) {
    return [h("div.empty", {}, h("h2", {}, `Nothing found for "${text.trim()}"`), h("p", {}, "Check the spelling, or try fewer words."))];
  }
  return [
    tracks.length > 0 && h("section.shelf", {}, h("div.shelf-head", {}, h("h2", {}, "Songs")), songs(tracks.slice(0, 40), { name: `Search: ${text.trim()}`, hash: `search:${text.trim()}` })),
    shelf("Artists", people.slice(0, 10).map(artistCard).map(card)),
    shelf("Albums", records.slice(0, 14).map(albumCard).map(card)),
    shelf("Playlists", lists.map(listCard).map(card)),
  ].filter(Boolean);
}
function browse() {
  const tile = (title, hash, tracks) => {
    const el = h("a.browse", { href: hash }, h("b", {}, title), cover(tracks.slice(0, 1)));
    tint(tracks.find((t) => t.art)).then((c) => el.style.setProperty("--c", c));
    return el;
  };
  const top = artists().sort((a, b) => b.tracks.length - a.tracks.length);
  return [h("h2.browse-title", {}, "Browse your music"), h("div.browse-grid", {},
    genres().slice(0, 12).map((g) => tile(g.name, link("genre", g.name), g.tracks)),
    mixes().map((m) => tile(m.title, link("mix", m.id), m.tracks)),
    top.slice(0, 12).map((a) => tile(a.name, link("artist", a.name), a.tracks)))];
}

function libraryItems(tab) {
  const item = (c, sub) => h(`a.item${c.round ? ".round" : ""}`, { href: c.hash }, c.art ?? cover(c.tracks, { name: c.round ? "user" : "music" }), h("span.text", {}, h("b", {}, c.title), h("small", {}, sub ?? c.sub)));
  if (tab === "artists") return artists().map((a) => item(artistCard(a), `Artist · ${count(a.tracks.length, "song")}`));
  if (tab === "albums") return albums().map((a) => item(albumCard(a), `Album · ${a.artist}`));
  return [
    item({ title: "Liked Songs", hash: "#/liked", art: likedCover(), sub: `Playlist · ${count(lib.tracks.filter(isLiked).length, "song")}` }),
    item({ title: "All Songs", hash: "#/songs", art: songsCover(), sub: count(lib.tracks.length, "song") }),
    ...playlists().map((p) => item(listCard(p))),
  ];
}
const library = (tab = "playlists") => h("div.library", {}, pageHead("Your Library", iconButton("plus", "New playlist", () => newPlaylist(), 26)),
  h("div.chips", {}, [["playlists", "Playlists"], ["artists", "Artists"], ["albums", "Albums"]].map(([id, label]) => h("a.chip", { href: `#/library/${id}`, "aria-current": id === tab && "page" }, label))),
  h("div.items", {}, libraryItems(tab)));

function album(key) {
  const a = albums().find((x) => x.key === key);
  if (!a) return gone("album");
  return collection({
    kind: "Album", title: a.title, tracks: a.tracks, hash: link("album", key), options: { numbers: "album", art: false },
    sub: h("a", { href: link("artist", a.artist) }, a.artist + (a.year ? ` · ${a.year}` : "")),
    after: shelf(`More by ${a.artist}`, albums().filter((x) => x.artist === a.artist && x.key !== key).map(albumCard).map(card)),
  });
}
function artist(name) {
  const tracks = lib.tracks.filter((t) => t.artist === name);
  if (!tracks.length) return gone("artist");
  const own = albums().filter((a) => a.tracks.some((t) => t.artist === name));
  return collection({ kind: "Artist", title: name, tracks, hash: link("artist", name), round: true, options: { numbers: true }, after: shelf("Albums", own.map(albumCard).map(card)) });
}
function playlist(id) {
  const p = playlists().find((x) => x.id === id);
  if (!p) return gone("playlist");
  const options = p.mine && iconButton("more", "Playlist options", () => menu(h("h2.sheet-title", {}, p.name), [
    { icon: "edit", label: "Rename", action: () => ask("Rename playlist", "Save", p.name, (n) => renamePlaylist(id, n)) },
    { icon: "trash", label: "Delete playlist", danger: true, action: () => confirm(`Delete ${p.name}?`, "Your songs stay in your library.", "Delete", () => { deletePlaylist(id); go("#/library"); }) },
  ]), 26);
  return collection({ kind: p.mine ? "Playlist" : "Playlist from your PC", title: p.name, tracks: p.tracks, hash: link("playlist", id), options: { playlistId: id }, actions: options ? [options] : [] });
}
function mix(id) {
  const m = mixes().find((x) => x.id === id);
  return m ? collection({ kind: "Made for you", title: m.title, tracks: m.tracks, sub: names(m.tracks), hash: link("mix", id) }) : gone("mix");
}
function genre(name) {
  const g = genres().find((x) => x.name === name);
  return g ? collection({ kind: "Genre", title: name, tracks: g.tracks, hash: link("genre", name) }) : gone("genre");
}
const liked = () => collection({ kind: "Playlist", title: "Liked Songs", tracks: lib.tracks.filter(isLiked), hash: "#/liked", art: likedCover(72), color: "#7a2f86" });
const allSongs = () => collection({ kind: "Library", title: "All Songs", tracks: newest(), hash: "#/songs", art: songsCover(72), color: "#3b4a66" });

const PLACES = [["below", "Below"], ["beside", "Beside"], ["first", "Translation first"], ["off", "Off"]];
function translationChoice() {
  const row = h("div.chips", { role: "group", "aria-label": "Translate lyrics to English" });
  const fill = () => row.replaceChildren(...PLACES.map(([id, label]) => h("button.chip", {
    "aria-pressed": String(store.get("translation", "below") === id), onclick: () => { store.set("translation", id); fill(); emit("translation"); },
  }, label)));
  fill();
  return row;
}

// ---------- on the Home Screen ----------

const installed = () => navigator.standalone === true || matchMedia("(display-mode: standalone)").matches;
const iPhone = /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
const STEPS = ["If there is already a Crate icon on your Home Screen, hold it and choose Delete Bookmark.", "Tap Share in Safari, then Add to Home Screen.", "Leave Open as Web App on, then tap Add.", "Open Crate from the new icon and paste your key once."];
const steps = () => h("ol.steps", {}, STEPS.map((s) => h("li", {}, s)));
/** In Safari every link can land in another tab. As an app there is only ever one Crate. */
function installCard() {
  if (!iPhone || installed() || store.get("noInstall", false)) return null;
  const el = h("section.install", {}, h("img", { src: "/icon.svg", alt: "", width: 44, height: 44 }),
    h("div", {}, h("b", {}, "Make Crate a real app"), h("p", {}, "You are in a Safari tab. Added as a web app, Crate always opens in the same place.")),
    h("button.pill", { onclick: () => sheet("Add Crate to your Home Screen", h("h2.sheet-title", {}, "Add Crate to your Home Screen"), steps()) }, "Show me how"),
    iconButton("close", "Hide this", () => { store.set("noInstall", true); el.remove(); }, 16));
  return el;
}

/**
 * On an iPhone app the page can end above the bottom of the screen. The room for the line at the bottom
 * is then already there, and adding it again would push the tabs up.
 */
function fitScreen() {
  const probe = h("div", { "--x": 0 });
  probe.className = "probe";
  document.body.append(probe);
  const top = probe.offsetHeight;
  probe.remove();
  const tall = window.innerHeight > window.innerWidth;
  document.documentElement.classList.toggle("short", iPhone && installed() && tall && top > 0 && screen.height - window.innerHeight >= top - 2);
}
let tallest = 0;
window.addEventListener("resize", () => { tallest = Math.max(tallest, window.innerHeight); fitScreen(); });
// The keyboard can leave the page shorter than the screen after it closes. Laying it out again undoes that.
document.addEventListener("focusout", () => iPhone && installed() && setTimeout(() => {
  if (tallest - window.innerHeight <= 4 || document.activeElement?.matches("input")) return;
  const app = $("app"), top = main.scrollTop;
  app.style.display = "none";
  void app.offsetHeight;
  app.style.display = "";
  main.scrollTop = top;
}, 160));

// ---------- settings ----------

const seconds = (v) => (v < 0.05 ? "No gap" : `${v.toFixed(1)} s`);
function gapSetting() {
  const now = h("output", {}, seconds(pref("gap")));
  const song = () => h("span.gap-song", {}, [5, 9, 14, 8, 12, 17, 10, 6].map((n, i) => h("i", { "--h": `${n * 5}%`, "--i": i })));
  const view = h("div.gap-view", { "aria-hidden": "true", "--g": pref("gap") / 3 }, song(), h("span.gap-dot"), song());
  const line = slider({
    label: "Gap between songs", max: 3, step: 0.1, value: pref("gap"), format: seconds,
    onslide: (v) => { now.textContent = seconds(v); view.style.setProperty("--g", v / 3); view.classList.add("live"); },
    onchange: (v) => { setPref("gap", Math.round(v * 10) / 10); view.classList.remove("live"); },
  });
  return h("div.set-block", {}, h("div.set-line", {}, h("b", {}, "Gap between songs"), now), view, line,
    h("p", {}, "Crate also trims the silence many songs start and end with down to this. While your iPhone is locked the gap stays short, because an iPhone stops apps that go quiet."));
}
const choice = (key, title, text) => h("div.set-line", {}, h("span", {}, h("b", {}, title), h("small", {}, text)), toggleSwitch(title, pref(key), (v) => setPref(key, v)));
const group = (name, title, ...kids) => h("section.set", {}, h("h3", {}, h("i", {}, icon(name, 17)), title), h("div.set-card", {}, kids));

function tasteSetting() {
  const box = h("div.set-block");
  const fill = () => {
    const top = [...taste()].filter(([, v]) => v >= 1).sort((a, b) => b[1] - a[1]).slice(0, 5), most = top[0]?.[1] || 1;
    box.replaceChildren(h("p", {}, "Crate notices what you add, finish, repeat and skip. Songs you enjoy come up a bit more often in mixes and after a list ends. Every other song still gets its turn."),
      ...(top.length ? top.map(([t, v]) => h("div.love", {}, cover([t]), h("span.text", {}, h("b", {}, t.title), h("span.meter", { "--p": v / most }, h("i"))))) : [h("p", {}, "Play a few songs and your favorites show up here.")]),
      top.length > 0 && h("button.pill.small", { onclick: () => confirm("Start over?", "Crate forgets how often you played, repeated and skipped songs. Your likes stay.", "Forget it", () => { forgetTaste(); fill(); }) }, "Start over"));
  };
  fill();
  return box;
}
function goneSetting() {
  const box = h("div");
  const fill = () => {
    const list = waitingToGo();
    box.replaceChildren(...(list.length ? [group("trash", "Deleted songs", h("p.set-note", {}, "These files move to the Recycle Bin the next time Crate is open on your PC."),
      list.map((t) => h("div.love", {}, cover([t]), h("span.text", {}, h("b", {}, t.title), h("small", {}, t.artist)),
        h("button.pill.small", { onclick: () => { undoDelete(t.file); fill(); toast(`${t.title} is back`); } }, "Undo"))))] : []));
  };
  fill();
  return box;
}

function settings() {
  const hours = lib.tracks.reduce((n, t) => n + t.duration, 0) / 3600;
  const close = sheet("Settings",
    h("header.set-head", {}, h("img", { src: "/icon.svg", alt: "", width: 56, height: 56 }), h("div", {}, h("h2", {}, "Settings"), h("p", {}, `${count(lib.tracks.length, "song")}, ${hours < 1 ? `${Math.round(hours * 60)} minutes` : `${hours.toFixed(1)} hours`} of music`))),
    group("play", "Playback", gapSetting(),
      choice("autoplay", "Play when I skip", "Next and previous start the song, even if the music was paused"),
      choice("keepGoing", "Keep the music going", "When a list ends, songs you are likely to enjoy follow")),
    group("lyrics", "Lyrics", h("div.set-block", {}, h("b", {}, "Translate to English"), translationChoice(),
      h("p", {}, "For songs in another alphabet, such as Korean or Japanese. Translations are automatic, so some lines may be off.")),
      choice("awake", "Keep the screen on", "While lyrics or the visualizer are open and music plays")),
    group("sparkle", "What you enjoy", tasteSetting()),
    goneSetting(),
    iPhone && group("phone", "On your Home Screen", installed() ? h("p.set-note", {}, "Crate is running as an app. It remembers your song, your queue and the page you were on.") : [h("p.set-note", {}, "Crate is open in a Safari tab. To have one Crate that always opens in the same place:"), steps()]),
    group("music", "Your library", h("p.set-note", {}, "Songs come from Crate on your PC. Likes and playlists you make here are saved to your site, so your other devices get them too."),
      h("button.menu-item.danger", {
        onclick: async () => {
          close();
          audio.pause();
          await fetch("/api/logout", { method: "POST" }).catch(() => {});
          localStorage.clear();
          location.replace("/");
        },
      }, icon("lock", 22), h("span", {}, "Lock this device", h("small", {}, "You'll need your key to open it again")))));
}

// ---------- navigation ----------

const SCREENS = { "": home, search, library, liked, songs: allSongs, album, artist, playlist, mix, genre };
const main = $("main");
const scrolls = new Map();
let shown = null;
/** The pages you came through, so a swipe back can show the one before. */
const trail = [];
const here = () => location.hash || "#/";
const parts = (hash) => hash.replace(/^#\/?/, "").split("/").map(decodeURIComponent);

function build(hash) {
  const [name, ...rest] = parts(hash);
  return (Object.hasOwn(SCREENS, name) ? SCREENS[name] : home)(...(rest.length ? [rest.join("/")] : []));
}

function render() {
  const hash = here(), [name] = parts(hash);
  if (shown !== null) scrolls.set(shown, main.scrollTop);
  // A swipe has already built the page and slid it in.
  const swiped = peeked?.hash === hash ? peeked.box.firstElementChild : null;
  const view = swiped ?? build(hash);
  if (shown !== hash) {
    if (!swiped) view.classList.add("enter");
    trail.at(-2) === hash ? trail.pop() : trail.push(hash);
  }
  main.replaceChildren(view);
  main.scrollTop = scrolls.get(hash) ?? 0;
  for (const row of main.querySelectorAll(".shelf-row")) row.classList.toggle("fits", row.scrollWidth <= row.clientWidth + 1);
  if (shown !== hash) endSwipe();
  shown = hash;
  const tab = name === "search" || name === "" ? name : "library";
  for (const a of $("nav").querySelectorAll(".tab")) a.dataset.tab === tab ? a.setAttribute("aria-current", "page") : a.removeAttribute("aria-current");
  stickTop();
  paint();
}

function buildNav() {
  const tab = (id, name, label) => h("a.tab", {
    href: `#/${id}`, "data-tab": id,
    onclick: () => { if ((location.hash || "#/") === `#/${id}`) main.scrollTo({ top: 0, behavior: "smooth" }); },
  }, icon(name, 25), h("span", {}, label));
  $("nav").replaceChildren(h("a.brand", { href: "#/" }, h("img", { src: "/icon.svg", alt: "", width: 34, height: 34 }), "Crate"),
    tab("", "home", "Home"), tab("search", "search", "Search"), tab("library", "library", "Your Library"), h("div.side-list", { id: "side" }));
}

/** An album or playlist name moves into the top bar once its header scrolls away. */
function stickTop() {
  main.querySelector(".top")?.classList.toggle("solid", main.scrollTop > main.querySelector(".hero").offsetHeight - 120);
}
main.addEventListener("scroll", stickTop, { passive: true });

// ---------- swiping ----------

const TABS = ["", "search", "library"];
let peeked = null; // { hash, box }: the page being swiped in

function endSwipe() {
  clearTimeout(peeked?.timer);
  peeked?.box?.remove();
  peeked = null;
  main.style.transition = main.style.transform = "";
}
/** The tab beside this one or, on an album or playlist, the page you came from. */
function beside(way) {
  const tab = TABS.indexOf(parts(here())[0]);
  if (tab >= 0) return TABS[tab + way] === undefined ? null : `#/${TABS[tab + way]}`;
  return way < 0 ? trail.at(-2) ?? "#/" : null;
}
function swipePage(d) {
  const way = d < 0 ? 1 : -1, hash = beside(way), width = main.clientWidth;
  const box = hash && h("div.main.peek", { inert: true }, build(hash));
  if (box) {
    main.after(box);
    box.scrollTop = scrolls.get(hash) ?? 0;
    paint();
  }
  peeked = { hash: null, box };
  const place = (x, ms) => {
    for (const [el, base] of [[main, 0], [box, way * width]]) {
      if (!el) continue;
      el.style.transition = ms ? `transform ${ms}ms var(--ease)` : "none";
      el.style.transform = `translateX(${base + x}px)`;
    }
  };
  const along = (x) => (hash && x * way < 0 ? x : x * 0.18);
  place(along(d));
  return {
    move: (x) => place(along(x)),
    end(x, v) {
      const far = hash && (-way * x > width * 0.32 || (-way * x > 20 && -way * v > 0.35));
      place(far ? -way * width : 0, 280);
      peeked.timer = setTimeout(() => {
        if (!far) return endSwipe();
        peeked.hash = hash;
        // If the browser had nowhere to go back to, this still ends the swipe.
        peeked.timer = setTimeout(endSwipe, 700);
        !TABS.includes(parts(here())[0]) && trail.length > 1 ? history.back() : go(hash);
      }, 270);
    },
  };
}
const phone = matchMedia("(max-width: 899px), (max-height: 520px)");
drag(main, {
  axis: "x", touch: true,
  skip: (el) => { const row = el.closest(".shelf-row"); return row && !row.classList.contains("fits"); },
  begin(d, start) {
    // The very edge belongs to the iPhone's own back swipe.
    if (peeked || start.x < 22) return null;
    const row = start.target.closest(".song");
    const t = row && lib.byFile.get(row.dataset.file);
    if (t) return d > 0 ? swipeRow(row, 1, "up", () => queue([t], "first")) : swipeRow(row, -1, "trash", () => takeAway(t));
    return phone.matches ? swipePage(d) : null;
  },
});
hold(main, (el) => {
  const row = el.closest(".song"), list = parts(here());
  if (!row) return false;
  songMenu(lib.byFile.get(row.dataset.file), list[0] === "playlist" ? list.slice(1).join("/") : undefined);
  return true;
});
// Pulling a page down past its top checks for new songs, as there is no reload button on the Home Screen version.
main.addEventListener("touchend", async () => {
  if (main.scrollTop > -70) return;
  const before = lib.tracks.length;
  const status = await load().catch(() => 0);
  if (status === 401) return unlockScreen();
  if (status !== 200) return toast("No connection");
  relink();
  emit("library");
  const more = lib.tracks.length - before;
  toast(more > 0 ? `${count(more, "new song")}` : "Your library is up to date");
}, { passive: true });

/** Marks the song and the list that are playing. */
function paint() {
  const on = playing();
  document.body.classList.toggle("playing", on);
  for (const el of document.querySelectorAll("[data-file]")) el.classList.toggle("current", el.dataset.file === P.current?.file);
  for (const el of document.querySelectorAll(".play-big")) {
    const here = on && P.from.hash === el.dataset.from;
    setIcon(el, here ? "pause" : "play", here ? "Pause" : "Play", 28);
  }
}

window.addEventListener("hashchange", () => { emit("close"); filter = { hash: "", text: "" }; render(); store.set("page", { hash: here(), at: Date.now() }); });
// iPhones may close an app that is in the background and not playing. It then opens again where you left it.
document.addEventListener("visibilitychange", () => document.hidden && store.set("page", { hash: here(), at: Date.now() }));
on("library", () => {
  document.querySelectorAll("[data-heart]").forEach(paintHeart);
  // Leaves the search box and its keyboard alone while someone is typing.
  if (document.activeElement?.type !== "search") render();
  $("side").replaceChildren(...libraryItems());
});
on("state", paint);
on("track", paint);
on("stopped", paint);
on("locked", unlockScreen);

document.addEventListener("keydown", (e) => {
  if (e.target.closest("input")) return;
  const ctrl = e.ctrlKey || e.metaKey;
  if (e.key === " " && !e.target.closest("button, a, .slider")) { e.preventDefault(); toggle(); }
  if (ctrl && e.key === "ArrowRight") { e.preventDefault(); next(); }
  if (ctrl && e.key === "ArrowLeft") { e.preventDefault(); previous(); }
});

// ---------- unlocking ----------

async function login(key) {
  const res = await fetch("/api/login", { method: "POST", body: JSON.stringify({ key }) }).catch(() => null);
  if (!res?.ok) $("error").textContent = !res ? "No connection. Try again." : res.status === 401 ? "That key isn't right. Check that you copied all of it." : (await res.json()).error;
  return !!res?.ok;
}
function unlockScreen() {
  audio.pause();
  emit("close");
  $("login").hidden = false;
  $("app").hidden = true;
}
async function open() {
  const status = await load().catch(() => 0);
  if (status !== 200) {
    unlockScreen();
    if (status !== 401) $("error").textContent = status === 503 ? "This site has no key yet. Run setup.mjs on your computer." : "Can't reach your library. Check your connection.";
    return;
  }
  $("login").hidden = true;
  $("app").hidden = false;
  restore();
  const page = store.get("page", null);
  if (installed() && !location.hash && page && Date.now() - page.at < 12 * 3600e3) history.replaceState(null, "", page.hash);
  render();
  $("side").replaceChildren(...libraryItems());
}
$("login").addEventListener("submit", async (e) => {
  e.preventDefault();
  $("error").textContent = "";
  if (await login($("key").value.trim())) { $("key").value = ""; open(); }
});

tallest = window.innerHeight;
fitScreen();
buildNav();
setupBar($("bar"));
setupNowPlaying($("np"));
// A link like /#key=... unlocks once. The part after # never reaches the server, and it is erased here.
const given = new URLSearchParams(location.hash.slice(1)).get("key");
if (given) history.replaceState(null, "", "/");
(given ? login(given) : Promise.resolve()).then(open);
