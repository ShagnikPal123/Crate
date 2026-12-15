// Plays songs. Sound goes straight from one <audio> element to the phone, which is what keeps it going
// on the lock screen, in AirPods and headsets, over AirPlay and in the car. Routing it through Web Audio
// would allow an equalizer, but iPhones then stop it when they lock.
import { emit, on, toast } from "./ui.js";
import { learn, lib, notePlayed, pref, src, store } from "./library.js";
import * as Q from "./queue.js";
import { P } from "./queue.js";

export { following, P, peek, upcoming } from "./queue.js";

export const audio = new Audio();
audio.preload = "auto";
audio.defaultPlaybackRate = audio.playbackRate = store.get("speed", 1);
audio.setAttribute("x-webkit-airplay", "allow");
// Plays as music: not muted by the ring switch, and other apps' audio makes way.
try { if (navigator.audioSession) navigator.audioSession.type = "playback"; } catch { /* older Safari */ }

let failures = 0, noted = null, startAt = 0, target = null;
/** want: music should be playing. blocked: the phone refused to start it and waits for a touch. bridge: the quiet moment between two songs. */
let want = false, blocked = false, bridge = 0, cut = 0;

export const playing = () => !audio.paused || bridge > 0;
/** Where the song is, or where you just moved it to while it gets there. */
export const clock = () => target ?? (startAt || audio.currentTime);
export const length = () => (Number.isFinite(audio.duration) && audio.duration ? audio.duration : P.current?.duration || 0);

let hiddenAt = 0, stale = false;
/** Only one Crate plays at a time: another tab or window that starts quiets this one. */
let others = null;
try { others = new BroadcastChannel("crate"); others.onmessage = () => { if (playing()) { pause(); emit("state"); } }; } catch { /* older browsers */ }

function begin() {
  want = true;
  // After a long while in the background an iPhone can play without any sound. A freshly loaded song does not.
  if (stale && P.current && audio.paused) { stale = false; return load(P.current, true, clock()); }
  others?.postMessage("playing");
  audio.play().then(() => (blocked = false), (e) => { if (e.name === "NotAllowedError") blocked = true; });
}
function pause() {
  want = blocked = false;
  stopBridge();
  audio.pause();
}
// A swipe ends just before the phone counts it as a touch, so the first try can be refused. This is the second.
for (const type of ["touchend", "click", "keydown"]) window.addEventListener(type, () => { if (blocked && want && audio.paused) begin(); }, true);

function load(t, play, from) {
  clearTimeout(cut);
  cut = 0;
  stopBridge();
  target = null;
  startAt = from;
  // Over AirPlay the speaker may fetch the song itself, and it cannot see what is stored here.
  audio.src = (!onWireless() && stash.get(t.file)?.url) || src(t.file);
  if (play) begin();
  else want = false;
}
function start(t, { play = true, from = 0, remember = true } = {}) {
  if (remember && P.current && P.current !== t) P.past = [...P.past.slice(-99), P.current];
  P.current = t;
  Q.keepGoing();
  load(t, play, from);
  describe(t);
  emit("track");
  P.moved = 0;
  save();
}

export function playList(tracks, index, from) {
  if (!tracks.length) return;
  leave();
  Q.setList(tracks, index, from);
  start(P.order[P.at]);
}
export function shuffleList(tracks, from) {
  P.shuffle = true;
  playList(tracks, tracks.indexOf(Q.mixUp(tracks)[0]), from);
}

export function toggle() {
  if (!P.current) return void (lib.tracks.length && shuffleList(lib.tracks, { name: "All Songs", hash: "#/songs" }));
  playing() ? pause() : begin();
  emit("state");
}

/** Choosing another song starts it, also when the music was paused, unless Settings says otherwise. */
const carryOn = () => playing() || pref("autoplay");

/** ended: the song finished by itself, so repeating applies. from: skips silence at the start. */
export function next(ended = false, from = 0) {
  if (!P.current) return;
  const play = ended || carryOn(), was = P.current, mode = P.repeat + P.left;
  leave(ended ? "ended" : "skipped");
  const repeats = ended && P.repeat === "one";
  const t = Q.advance(ended);
  if (repeats && t === was) {
    learn(t, "repeats");
    load(t, true, from);
    if (P.repeat + P.left !== mode) emit("mode");
    return save();
  }
  P.moved = 1;
  if (t) return start(t, { play, from });
  // The end of the list, with nothing set to follow: back to its first song, waiting.
  if (!P.order.length) return;
  P.at = 0;
  start(P.order[0], { play: false });
}
/** always: goes back even when the song is past its first seconds, as a swipe does. */
export function previous(always = false) {
  if (!P.current) return;
  if (always !== true && clock() > 3) return seek(0);
  // The song you heard last, also when shuffled. Next then brings you back to this one.
  const play = carryOn(), last = P.past.pop();
  if (!last) return seek(0);
  leave();
  P.moved = -1;
  if (P.current === P.order[P.at] && last === P.order[P.at - 1]) P.at--;
  else P.next.unshift(P.current);
  start(last, { play, remember: false });
}
export const step = (way) => (way > 0 ? next() : previous(true));

export function seek(seconds) {
  const to = Math.max(0, Math.min(seconds, length() - 0.25));
  clearTimeout(cut);
  cut = 0;
  if (audio.readyState) {
    target = to;
    audio.currentTime = to;
  } else startAt = to;
  emit("time");
}

// ---------- choices ----------

const changed = () => { emit("mode"); save(); prepare(); };
export function toggleShuffle() { Q.setShuffle(!P.shuffle); changed(); }
export function cycleRepeat() { Q.setRepeat({ off: "all", all: "one", one: "off" }[P.repeat]); changed(); }
/** Plays this song again `times` more times, then goes on as before. null: until you turn it off. */
export function repeatSong(times) { Q.setRepeat("one", times); changed(); }

/** Faster or slower at the same pitch. Kept for every song until you change it. */
export function setSpeed(speed) {
  // A new song starts at the default rate, so both are set.
  audio.defaultPlaybackRate = audio.playbackRate = speed;
  store.set("speed", speed);
  clearTimeout(cut);
  cut = 0;
  position();
  emit("mode");
}

const ADDED = { top: "Playing next", first: "Added to your priority queue", end: "Added to the end of the queue" };
export function queue(tracks, where) {
  if (!P.current) return playList(tracks, 0, { name: "Queue", hash: "" });
  for (const t of tracks) learn(t, "added");
  Q.enqueue(tracks, where);
  toast(ADDED[where]);
  changed();
}
export function unqueue(n) { Q.removeAt(n); changed(); }
export function moveQueued(from, to) { Q.move(from, to); changed(); }
export function prioritize(n, top) { Q.prioritize(n, top); changed(); }
export function jump(n) { leave("skipped"); P.moved = 1; start(Q.jump(n)); }
/** Where a song is in the upcoming stack, or -1. */
export const queuedAt = (t) => Q.upcoming(Infinity).findIndex((u) => u.t === t && u.part !== "again");
/** The library was loaded again: the same songs, as new objects. */
export function relink() {
  if (!P.current) return;
  const s = Q.pack();
  P.current = lib.byFile.get(s.current) ?? P.current;
  Q.unpack(s);
}
/** After a song is deleted. */
export function dropSong(t) {
  const gone = P.current === t, play = playing();
  Q.forget(t);
  if (!gone) return P.current && changed();
  P.current = null;
  const then = Q.advance(false);
  if (then) return start(then, { play });
  audio.pause();
  audio.removeAttribute("src");
  store.set("player", null);
  emit("stopped");
}

// ---------- from one song to the next ----------

// The next song is fetched while this one plays. A locked phone gives a web app no time to wait for the
// network between songs, and it ends the sound for good once nothing is playing.
const stash = new Map(); // file -> { url, stop }, for this song and the next
let retryAt = 0;

function prepare() {
  if (!P.current) return;
  const then = Q.following();
  const keep = new Set([P.current.file, then?.file]);
  for (const [file, s] of stash) {
    if (keep.has(file)) continue;
    s.stop.abort();
    if (s.url) URL.revokeObjectURL(s.url);
    stash.delete(file);
  }
  if (!then || stash.has(then.file) || Date.now() < retryAt) return;
  const s = { url: null, stop: new AbortController() };
  stash.set(then.file, s);
  fetch(src(then.file), { signal: s.stop.signal }).then(async (res) => {
    if (!res.ok) throw new Error(String(res.status));
    const blob = await res.blob();
    if (stash.get(then.file) === s) s.url = URL.createObjectURL(blob);
  }).catch(() => {
    if (stash.get(then.file) !== s) return;
    stash.delete(then.file);
    retryAt = Date.now() + 8000;
  });
}

/**
 * Most songs have some silence at both ends. The gap setting says how much of it you hear:
 * stop: where this song ends. from: where the next one starts. wait: what the songs' own silence does not cover.
 */
function seam(a, b) {
  const gap = pref("gap"), tail = Math.min(a.tail ?? 0, gap), head = Math.min(b?.head ?? 0, gap - tail);
  const end = Math.max(length(), a.duration || 0);
  return { stop: end - (a.tail ?? 0) + tail, from: (b?.head ?? 0) - head, wait: Math.max(0, gap - tail - head) };
}
function watchEnd() {
  if (cut || audio.paused || !audio.duration || target !== null) return;
  const s = seam(P.current, Q.following());
  // Moves on a moment early: a phone lets one song follow another, but not a song follow silence.
  const left = (Math.min(s.stop, length() - 0.05) - audio.currentTime) / audio.playbackRate;
  // Timers run late in the background, so there it counts on this being called several times a second.
  if (document.hidden) { if (left < 0.3) finish(); }
  else if (left < 0.6) cut = setTimeout(finish, Math.max(0, left * 1000));
}
function finish() {
  clearTimeout(cut);
  cut = 0;
  const then = Q.following(), { from, wait } = seam(P.current, then);
  if (!then || wait < 0.05 || document.hidden) return next(true, from);
  bridge = setTimeout(() => { bridge = 0; next(true, from); }, wait * 1000);
  audio.pause();
}
function stopBridge() { clearTimeout(bridge); bridge = 0; }

// ---------- what you enjoy ----------

let heard = 0, lastAt = 0;
/** Notes how a song went as you leave it. Skipping it early counts against it. */
function leave(how) {
  const t = P.current;
  if (t && heard > 2) {
    learn(t, "seconds", Math.round(heard));
    if (how === "ended" || heard > length() * 0.8) learn(t, "finished");
    else if (how === "skipped" && heard < Math.min(30, length() * 0.3)) learn(t, "skipped");
  }
  heard = 0;
}

// ---------- remembers where you were ----------

function save() {
  if (P.current) store.set("player", { ...Q.pack(), time: clock() });
}
export function restore() {
  const s = store.get("player", null), current = s && lib.byFile.get(s.current);
  if (!current || P.current) return;
  Q.unpack(s);
  if (!P.order.length) { P.order = [current]; P.base = [current]; P.at = 0; }
  start(current, { play: false, from: s.time || 0 });
}

// ---------- the audio element ----------

let savedAt = 0;
audio.addEventListener("loadedmetadata", () => {
  if (startAt) { target = startAt; audio.currentTime = startAt; }
  startAt = 0;
  position();
});
audio.addEventListener("seeked", () => { target = null; lastAt = audio.currentTime; emit("time"); });
audio.addEventListener("timeupdate", () => {
  // Not every phone says when a jump is done.
  if (target !== null && !audio.seeking && Math.abs(audio.currentTime - target) < 1.5) target = null;
  emit("time");
  if (!P.current) return;
  const now = audio.currentTime, passed = now - lastAt;
  if (passed > 0 && passed < 3) heard += passed;
  lastAt = now;
  if (now > 10 && noted !== P.current) { noted = P.current; notePlayed(P.current); }
  if (Math.abs(now - savedAt) > 5) { savedAt = now; save(); }
  if (!audio.paused && now > 3) prepare();
  watchEnd();
});
for (const type of ["play", "pause", "playing", "waiting"]) {
  audio.addEventListener(type, () => {
    if (type === "playing") failures = 0;
    if (type === "pause") {
      clearTimeout(cut);
      cut = 0;
      save();
      // Paused from outside, such as by taking out an AirPod: it should not come back by itself later.
      setTimeout(() => { if (audio.paused && !bridge && !blocked && navigator.audioSession?.state !== "interrupted") want = false; }, 500);
    }
    if (session) session.playbackState = playing() ? "playing" : "paused";
    position();
    emit("state");
  });
}
audio.addEventListener("ended", finish);
audio.addEventListener("error", async () => {
  if (!audio.getAttribute("src") || !P.current) return;
  const t = P.current, res = await fetch(src(t.file), { method: "HEAD" }).catch(() => null);
  if (P.current !== t) return;
  if (res?.status === 401) return emit("locked");
  if (!res) return toast("No connection");
  toast(`Could not play ${t.title}`);
  if (++failures < 3) next();
});
window.addEventListener("pagehide", () => { save(); });

// Playing but not moving: the connection or the phone dropped the song. Fetches it again where it was.
let stuckAt = -1, stuckFor = 0, rescues = 0;
setInterval(() => {
  if (!want || audio.paused || bridge || !P.current) return void (stuckFor = 0);
  if (audio.currentTime !== stuckAt) { stuckAt = audio.currentTime; stuckFor = 0; rescues = 0; return; }
  if (++stuckFor < 3 || rescues > 3) return;
  stuckFor = 0;
  rescues++;
  load(P.current, true, clock());
}, 3000);
document.addEventListener("visibilitychange", () => {
  if (document.hidden && bridge) { stopBridge(); return next(true, seam(P.current, Q.following()).from); }
  if (document.hidden) { hiddenAt = Date.now(); save(); }
  else if (audio.paused && Date.now() - hiddenAt > 30000) stale = true;
  if (!document.hidden && blocked && want && audio.paused) begin();
});
// After a phone call or Siri, the music comes back.
try {
  let resume = false;
  navigator.audioSession?.addEventListener("statechange", () => {
    const state = navigator.audioSession.state;
    if (state === "interrupted") resume = want;
    else if (state === "active" && resume) { resume = false; if (want && audio.paused) begin(); }
  });
} catch { /* older Safari */ }
on("pref", () => { clearTimeout(cut); cut = 0; Q.keepGoing(); emit("mode"); });

// ---------- lock screen, AirPods, headsets, CarPlay ----------

const session = navigator.mediaSession;
function describe(t) {
  if (!session) return;
  const art = [t.artBig && { src: src(t.artBig), sizes: "640x640", type: "image/jpeg" }, t.art && { src: src(t.art), sizes: "128x128", type: "image/jpeg" }].filter(Boolean);
  session.metadata = new MediaMetadata({ title: t.title, artist: t.artist, album: t.album, artwork: art });
}
function position() {
  const duration = length();
  if (!session?.setPositionState || !duration) return;
  try { session.setPositionState({ duration, playbackRate: audio.playbackRate, position: Math.min(clock(), duration) }); } catch { /* between songs */ }
}
// No skip-10-seconds handlers: an iPhone would show those instead of next and previous.
const controls = {
  play: begin, pause, stop: pause,
  nexttrack: () => next(),
  previoustrack: () => previous(),
  seekto: (e) => seek(e.seekTime),
};
for (const [action, run] of Object.entries(controls)) {
  try { session?.setActionHandler(action, run); } catch { /* not offered here */ }
}

// ---------- where the sound goes ----------

// iPhones and Macs show their own list (this phone, AirPods, AirPlay speakers, TVs). Some laptop
// browsers can list outputs too. Otherwise the sound follows whatever the device is set to.
const apple = "webkitShowPlaybackTargetPicker" in audio;
export const canPickOutput = apple || ("setSinkId" in audio && !!navigator.mediaDevices?.selectAudioOutput);
export async function pickOutput() {
  if (apple) return audio.webkitShowPlaybackTargetPicker();
  try {
    const device = await navigator.mediaDevices.selectAudioOutput();
    await audio.setSinkId(device.deviceId);
    toast(`Playing on ${device.label}`);
  } catch { /* closed without choosing */ }
}
export function onWireless() { return audio.webkitCurrentPlaybackTargetIsWireless === true; }
audio.addEventListener("webkitcurrentplaybacktargetiswirelesschanged", () => emit("state"));
