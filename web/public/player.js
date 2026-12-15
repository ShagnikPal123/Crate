// Plays songs and runs the queue. Sound goes straight from one <audio> element to the phone, which
// is what keeps it going on the lock screen, in AirPods and headsets, over AirPlay and in the car.
// Routing it through Web Audio would allow an equalizer, but iPhones then stop it when they lock.
import { emit, toast } from "./ui.js";
import { lib, notePlayed, shuffled, src, store } from "./library.js";

export const audio = new Audio();
audio.preload = "metadata";
audio.defaultPlaybackRate = audio.playbackRate = store.get("speed", 1);
audio.setAttribute("x-webkit-airplay", "allow");
// Plays as music: not muted by the ring switch, and other apps' audio makes way.
try { if (navigator.audioSession) navigator.audioSession.type = "playback"; } catch { /* older Safari */ }

/** base: the list as shown. order: the same list as played. moved: which way the last change went, for animations. next: songs you queued by hand. past: what you heard, newest last. */
export const P = { current: null, base: [], order: [], at: -1, next: [], past: [], moved: 0, shuffle: false, repeat: "off", from: { name: "", hash: "" } };

let failures = 0, noted = null, startAt = 0;

function start(t, play = true, from = 0, remember = true) {
  if (remember && P.current && P.current !== t) P.past = [...P.past.slice(-99), P.current];
  P.current = t;
  startAt = from;
  audio.src = src(t.file);
  if (play) audio.play().catch(() => {});
  describe(t);
  emit("track");
  P.moved = 0;
  save();
}
/** What a swipe would bring in. */
export const peek = (way) => (way > 0 ? P.next[0] ?? P.order[P.at + 1] ?? P.order[0] : P.past.at(-1)) ?? null;
export const step = (way) => (way > 0 ? next() : previous(true));

export function playList(tracks, index, from) {
  if (!tracks.length) return;
  P.base = [...tracks];
  P.from = from;
  P.order = P.shuffle ? [tracks[index], ...shuffled(tracks.filter((_, i) => i !== index))] : [...tracks];
  P.at = P.shuffle ? 0 : index;
  start(P.order[P.at]);
}
export function shuffleList(tracks, from) {
  P.shuffle = true;
  playList(tracks, Math.floor(Math.random() * tracks.length), from);
}

export function toggle() {
  if (!P.current) return void (lib.tracks.length && shuffleList(lib.tracks, { name: "All Songs", hash: "#/songs" }));
  audio.paused ? audio.play().catch(() => {}) : audio.pause();
}

/** ended: the song finished by itself, so repeat applies. */
export function next(ended = false) {
  if (!P.current) return;
  P.moved = 1;
  if (ended && P.repeat === "one") { P.moved = 0; audio.currentTime = 0; return void audio.play().catch(() => {}); }
  if (P.next.length) return start(P.next.shift());
  if (P.at + 1 < P.order.length) return start(P.order[++P.at]);
  P.at = 0;
  start(P.order[0], !ended || P.repeat === "all");
}
/** always: goes back even when the song is past its first seconds, as a swipe does. */
export function previous(always = false) {
  if (!P.current) return;
  if (!always && audio.currentTime > 3) return seek(0);
  // The song you heard last, also when shuffled. Next then brings you back to this one.
  const last = P.past.pop();
  if (!last) return seek(0);
  P.moved = -1;
  if (P.current === P.order[P.at] && last === P.order[P.at - 1]) P.at--;
  else P.next.unshift(P.current);
  start(last, true, 0, false);
}
export function seek(seconds) {
  audio.currentTime = Math.max(0, Math.min(seconds, length() - 0.25));
  emit("time");
}
export const length = () => (Number.isFinite(audio.duration) && audio.duration ? audio.duration : P.current?.duration || 0);

export function toggleShuffle() {
  P.shuffle = !P.shuffle;
  const now = P.order[P.at];
  if (now) {
    P.order = P.shuffle ? [now, ...shuffled(P.base.filter((t) => t !== now))] : [...P.base];
    P.at = P.order.indexOf(now);
  }
  emit("mode");
  save();
}
export function cycleRepeat() {
  P.repeat = { off: "all", all: "one", one: "off" }[P.repeat];
  emit("mode");
  save();
}

/** Faster or slower at the same pitch. Kept for every song until you change it. */
export function setSpeed(speed) {
  // A new song starts at the default rate, so both are set.
  audio.defaultPlaybackRate = audio.playbackRate = speed;
  store.set("speed", speed);
  position();
  emit("mode");
}

export function queue(tracks, soon) {
  if (!P.current) return playList(tracks, 0, { name: "Queue", hash: "" });
  soon ? P.next.unshift(...tracks) : P.next.push(...tracks);
  toast(soon ? "Playing next" : "Added to queue");
  emit("mode");
  save();
}
export function unqueue(i) { P.next.splice(i, 1); emit("mode"); save(); }
export function jumpQueued(i) { const [t] = P.next.splice(0, i + 1).slice(-1); start(t); }
export function jumpTo(i) { P.at = i; start(P.order[i]); }

// ---------- remembers where you were ----------

const files = (list) => list.map((t) => t.file);
function save() {
  if (!P.current) return;
  store.set("player", {
    current: P.current.file, time: audio.currentTime || startAt, base: files(P.base), order: files(P.order), at: P.at,
    next: files(P.next), past: files(P.past), shuffle: P.shuffle, repeat: P.repeat, from: P.from,
  });
}
export function restore() {
  const s = store.get("player", null);
  const tracks = (list) => (list ?? []).map((f) => lib.byFile.get(f)).filter(Boolean);
  const current = s && lib.byFile.get(s.current);
  if (!current || P.current) return;
  Object.assign(P, { base: tracks(s.base), order: tracks(s.order), next: tracks(s.next), past: tracks(s.past), shuffle: !!s.shuffle, repeat: s.repeat ?? "off", from: s.from ?? { name: "", hash: "" } });
  const anchor = lib.byFile.get(s.order?.[s.at]);
  P.at = Math.max(0, P.order.indexOf(anchor));
  if (!P.order.length) P.order = P.base = [current];
  start(current, false, s.time || 0);
}

// ---------- the audio element ----------

let savedAt = 0;
audio.addEventListener("loadedmetadata", () => {
  if (startAt) audio.currentTime = startAt;
  startAt = 0;
  position();
});
audio.addEventListener("timeupdate", () => {
  emit("time");
  if (audio.currentTime > 10 && noted !== P.current) { noted = P.current; notePlayed(P.current); }
  if (Math.abs(audio.currentTime - savedAt) > 5) { savedAt = audio.currentTime; save(); }
});
for (const type of ["play", "pause", "playing", "waiting", "seeked"]) {
  audio.addEventListener(type, () => {
    if (type === "playing") failures = 0;
    if (type === "pause") save();
    if (session) session.playbackState = audio.paused ? "paused" : "playing";
    position();
    emit("state");
  });
}
audio.addEventListener("ended", () => next(true));
audio.addEventListener("error", async () => {
  if (!audio.getAttribute("src")) return;
  const res = await fetch(audio.src, { method: "HEAD" }).catch(() => null);
  if (res?.status === 401) return emit("locked");
  if (!res) return toast("No connection");
  toast(`Could not play ${P.current.title}`);
  if (++failures < 3) next();
});
window.addEventListener("pagehide", save);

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
  try { session.setPositionState({ duration, playbackRate: audio.playbackRate, position: Math.min(audio.currentTime, duration) }); } catch { /* between songs */ }
}
// No skip-10-seconds handlers: an iPhone would show those instead of next and previous.
const controls = {
  play: () => audio.play().catch(() => {}),
  pause: () => audio.pause(),
  stop: () => audio.pause(),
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
export const onWireless = () => audio.webkitCurrentPlaybackTargetIsWireless === true;
audio.addEventListener("webkitcurrentplaybacktargetiswirelesschanged", () => emit("state"));
