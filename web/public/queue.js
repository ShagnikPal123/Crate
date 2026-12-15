// What plays and in which order. Knows nothing about sound: player.js does that.
import { lib, picks, pref, shuffled } from "./library.js";

/**
 * base: the list as shown. order: the same list as played, then songs added to keep going (the last `more`).
 * again: the order of the next time around. next: the priority queue, which plays before the rest of the list.
 * past: what you heard, newest last. left: how many more times this song repeats, null for endlessly.
 * before: the repeat mode to go back to after that. moved: which way the last change went, for animations.
 */
export const P = {
  current: null, base: [], order: [], at: -1, more: 0, again: null, next: [], past: [], moved: 0,
  shuffle: false, repeat: "off", left: null, before: "off", from: { name: "", hash: "" },
};

/** Any order is equally likely, except that the last 3 songs you heard wait until the second half. */
export function mixUp(tracks) {
  const recent = new Set([...P.past, P.current].slice(-3));
  const out = shuffled(tracks.filter((t) => !recent.has(t)));
  const half = Math.ceil(out.length / 2);
  for (const t of shuffled(tracks.filter((x) => recent.has(x)))) out.splice(half + Math.floor(Math.random() * (out.length - half + 1)), 0, t);
  if (out.length > 1 && out[0] === P.current) out.push(out.shift());
  return out;
}

export function setList(tracks, index, from) {
  P.base = [...tracks];
  P.from = from;
  P.more = 0;
  P.again = null;
  P.order = P.shuffle ? [tracks[index], ...mixUp(tracks.filter((_, i) => i !== index))] : [...tracks];
  P.at = P.shuffle ? 0 : index;
}

/** The list once more, for repeat all. Shuffled lists get a new order every time. */
const round = () => (P.again ??= P.shuffle ? mixUp(P.base) : [...P.base]);

/** When a list is about to run out and nothing repeats, songs you are likely to enjoy follow it. */
export function keepGoing() {
  if (P.repeat !== "off" || !pref("keepGoing") || !P.current || P.order.length - P.at > 3) return;
  const not = new Set([...P.order.slice(Math.max(0, P.at - 12)), ...P.next, ...P.past.slice(-12), P.current]);
  let found = picks(10, { not: new Set([...not, ...P.base]), like: P.current });
  if (found.length < 5) found = [...found, ...picks(10 - found.length, { not: new Set([...not, ...found]), like: P.current })];
  P.order.push(...found);
  P.more += found.length;
}
function stopGoing() {
  const unheard = Math.min(P.more, P.order.length - P.at - 1);
  if (unheard > 0) P.order.splice(P.order.length - unheard);
  P.more = 0;
}

/** Moves to the song that follows. ended: the song finished by itself, so repeating it applies. Returns null at the very end. */
export function advance(ended) {
  if (P.repeat === "one") {
    if (ended && P.left === null) return P.current;
    if (ended && P.left > 0) {
      if (--P.left === 0) endCount();
      return P.current;
    }
    if (P.left !== null) endCount();
  }
  if (P.next.length) return P.next.shift();
  if (P.at + 1 < P.order.length) return P.order[++P.at];
  if (!P.base.length) return null;
  if (P.repeat === "off" && ended) return null;
  P.order = round();
  P.again = null;
  P.more = 0;
  P.at = 0;
  return P.order[0];
}
function endCount() { P.repeat = P.before; P.left = null; }

/** What plays when this song ends, without moving. */
export function following() {
  if (P.repeat === "one" && P.left !== 0) return P.current;
  return P.next[0] ?? P.order[P.at + 1] ?? (P.repeat === "all" ? round()[0] : null) ?? null;
}
/** What a swipe would bring in. */
export const peek = (way) => (way > 0 ? P.next[0] ?? P.order[P.at + 1] ?? round()[0] : P.past.at(-1)) ?? null;

export function setShuffle(on) {
  P.shuffle = on;
  P.again = null;
  P.more = 0;
  const now = P.order[P.at];
  P.order = on ? [...(now ? [now] : []), ...mixUp(P.base.filter((t) => t !== now))] : [...P.base];
  P.at = on ? (now ? 0 : -1) : P.order.indexOf(now);
  keepGoing();
}
/** left: how many more times this song plays, or null for endlessly. Only for "one". */
export function setRepeat(mode, left = null) {
  if (P.repeat !== "one") P.before = P.repeat;
  P.repeat = mode;
  P.left = mode === "one" ? left : null;
  if (mode === "all") stopGoing();
  keepGoing();
}

// ---------- the stack you see ----------

/** Everything coming up, in order. part: "first" (priority queue), "list", "more" (added to keep going) or "again". */
export function upcoming(limit = 60) {
  const own = P.order.length - P.more;
  const out = [...P.next.map((t) => ({ t, part: "first" })), ...P.order.slice(P.at + 1).map((t, i) => ({ t, part: P.at + 1 + i < own ? "list" : "more" }))];
  if (P.repeat === "all" && out.length < limit) out.push(...round().map((t) => ({ t, part: "again" })));
  return out.slice(0, limit);
}
/** Which array a place in upcoming() belongs to, and where. */
function place(n) {
  if (n < P.next.length) return [P.next, n];
  n -= P.next.length;
  const rest = P.order.length - P.at - 1;
  return n < rest ? [P.order, P.at + 1 + n] : [round(), n - rest];
}
function takeOut(n) {
  const [list, i] = place(n);
  if (list === P.order && i >= P.order.length - P.more) P.more--;
  return list.splice(i, 1)[0];
}
export function removeAt(n) { takeOut(n); keepGoing(); }

/** Moves a song up or down the stack. Dropping it among the priority songs makes it one of them. */
export function move(from, to) {
  if (from === to) return;
  const was = from < P.next.length;
  const t = takeOut(from);
  // On the line between the two, it stays on the side it came from.
  if (to < P.next.length || (to === P.next.length && was)) return void P.next.splice(to, 0, t);
  // The end of the list is still the list, not the next time around.
  const [list, i] = to - P.next.length <= P.order.length - P.at - 1 ? [P.order, P.at + 1 + to - P.next.length] : place(to);
  list.splice(i, 0, t);
  if (list === P.order && i > P.order.length - P.more - 1) P.more++;
}
/** Into the priority queue: at its end or, with top, right after this song. */
export function prioritize(n, top) {
  const t = takeOut(n);
  top ? P.next.unshift(t) : P.next.push(t);
}
/** where: "top" plays next, "first" joins the priority queue, "end" goes after the rest of the list. */
export function enqueue(tracks, where) {
  if (where === "top") P.next.unshift(...tracks);
  else if (where === "first") P.next.push(...tracks);
  else P.order.splice(P.order.length - P.more, 0, ...tracks);
}
export function jump(n) {
  const [list, i] = place(n);
  if (list === P.next) return P.next.splice(0, i + 1).at(-1);
  if (list !== P.order) { P.order = round(); P.again = null; P.more = 0; }
  P.at = i;
  return P.order[i];
}
/** Takes a deleted song out everywhere. */
export function forget(t) {
  const before = P.order.slice(0, P.at + 1).filter((x) => x === t).length;
  const extra = P.order.slice(P.order.length - P.more).filter((x) => x === t).length;
  for (const key of ["next", "order", "base", "past"]) P[key] = P[key].filter((x) => x !== t);
  P.again = null;
  P.at -= before;
  P.more -= extra;
}

// ---------- saving ----------

const files = (list) => list.map((t) => t.file);
export const pack = () => ({
  current: P.current.file, base: files(P.base), order: files(P.order), at: P.at, more: P.more, next: files(P.next), past: files(P.past),
  shuffle: P.shuffle, repeat: P.repeat, left: P.left, before: P.before, from: P.from,
});
export function unpack(s) {
  const tracks = (list) => (list ?? []).map((f) => lib.byFile.get(f)).filter(Boolean);
  const own = tracks(s.order?.slice(0, s.order.length - (s.more ?? 0))), more = tracks(s.more ? s.order.slice(-s.more) : []);
  Object.assign(P, {
    base: tracks(s.base), order: [...own, ...more], more: more.length, next: tracks(s.next), past: tracks(s.past), shuffle: !!s.shuffle,
    repeat: s.repeat ?? "off", left: s.left ?? null, before: s.before ?? "off", from: s.from ?? { name: "", hash: "" },
  });
  P.at = tracks(s.order?.slice(0, s.at + 1)).length - 1;
}
