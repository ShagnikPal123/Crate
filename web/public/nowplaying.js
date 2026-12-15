// The bar above the tabs and the full-screen player it opens.
import { count, drag, h, hold, icon, iconButton, menu, on, setIcon, setText, sheet, slider, swipeRow, time, toast } from "./ui.js";
import { lyrics, pref, store, tint } from "./library.js";
import {
  audio, canPickOutput, clock, cycleRepeat, jump, length, moveQueued, next, onWireless, P, peek, pickOutput, playing, previous, prioritize, repeatSong, seek,
  setSpeed, step, toggle, toggleShuffle, unqueue, upcoming,
} from "./player.js";
import { cover, heart, songMenu } from "./app.js";
import { visualize } from "./visualizer.js";

let openPlayer, pullUp;

// ---------- swiping between songs ----------

/** Far or fast enough to count, and in the direction it started. */
const enough = (d, v, width) => Math.abs(d) > width * 0.3 || (Math.abs(v) > 0.35 && v * d > 0);

/** Holds one song and slides to the one before or after it, under the finger or by itself. */
function pager(el, pane) {
  const track = h("div.track");
  el.append(track);
  let x = 0, sides = [], timer, current;
  const place = (to, smooth) => {
    track.style.transition = smooth ? "transform 300ms var(--ease)" : "none";
    track.style.transform = to ? `translateX(${to}px)` : "";
  };
  const tidy = () => { clearTimeout(timer); sides.forEach((s) => s.remove()); sides = []; };
  const beside = (p, way) => { p.style.left = `${way * 100}%`; track.append(p); sides.push(p); };
  const rest = () => { x = 0; place(0, true); timer = setTimeout(tidy, 310); };
  drag(el, { axis: "x", begin() {
    tidy();
    const shown = {};
    return {
      move(d) {
        const way = d < 0 ? 1 : -1, t = peek(way);
        if (t && !shown[way]) { shown[way] = true; beside(pane(t), way); }
        // With nothing there, it pulls back like a rubber band.
        place((x = t ? d : d * 0.22), false);
      },
      end(d, v) {
        const way = d < 0 ? 1 : -1;
        d && peek(way) && enough(d, v, el.clientWidth) ? step(way) : rest();
      },
    };
  } });
  return (t, way) => {
    const old = current, width = el.clientWidth;
    tidy();
    track.replaceChildren((current = pane(t)));
    if (!way || !old || !width) { x = 0; return place(0, false); }
    beside(old, -way);
    place(x + way * width, false);
    void track.offsetWidth; // starts the slide from here
    rest();
  };
}

// ---------- shared controls ----------

function scrubber() {
  const now = h("span.t", {}, "0:00"), end = h("span.t", {}, "0:00");
  let held = false;
  const line = slider({
    label: "Position in song", format: (v) => `${time(v * length())} of ${time(length())}`,
    onslide: (v) => { held = true; now.textContent = time(v * length()); },
    onchange: (v) => { held = false; seek(v * length()); },
  });
  const update = () => {
    end.textContent = time(length());
    if (held) return;
    now.textContent = time(clock());
    line.set(length() ? clock() / length() : 0);
  };
  for (const type of ["time", "track", "state"]) on(type, update);
  return h("div.scrub", {}, now, line, end);
}

const REPEAT = { off: "Repeat is off", all: "Repeating the whole list", one: "Repeating this song" };
const repeatLabel = () => (P.repeat === "one" && P.left ? `Repeating this song ${P.left} more time${P.left === 1 ? "" : "s"}` : REPEAT[P.repeat]);
function repeatMenu() {
  if (!P.current) return;
  const pick = (times, label) => ({ icon: P.repeat === "one" && P.left === times ? "check" : "", label, action: () => { repeatSong(times); toast(repeatLabel()); } });
  menu(h("h2.sheet-title", {}, "Repeat this song"), [1, 2, 3, 5, 10].map((n) => pick(n, n === 1 ? "1 more time" : `${n} more times`)).concat(pick(null, "Until I turn it off")));
}
function transport(size) {
  const small = Math.round(size * 0.8);
  const shuffle = iconButton("shuffle", "Shuffle", () => { toggleShuffle(); toast(P.shuffle ? "Shuffle is on" : "Shuffle is off"); }, small, ".mode");
  const repeat = iconButton("repeat", "Repeat", () => { cycleRepeat(); toast(repeatLabel()); }, small, ".mode");
  repeat.addEventListener("contextmenu", (e) => { e.preventDefault(); repeatMenu(); });
  hold(repeat, () => { repeatMenu(); return true; });
  const play = h("button.play-round", { onclick: toggle });
  const update = () => {
    shuffle.setAttribute("aria-pressed", P.shuffle);
    repeat.setAttribute("aria-pressed", P.repeat !== "off");
    const times = P.repeat === "one" && P.left;
    setIcon(repeat, P.repeat === "one" && !times ? "repeat-one" : "repeat", `${repeatLabel()}. Hold to choose how many times.`, small);
    repeat.querySelector(".times")?.remove();
    if (times) repeat.append(h("span.times", { "aria-hidden": "true" }, `×${times}`));
    setIcon(play, playing() ? "pause" : "play", playing() ? "Pause" : "Play", size);
  };
  for (const type of ["mode", "track", "state"]) on(type, update);
  update();
  return h("div.transport", {}, shuffle, iconButton("prev", "Previous", () => previous(), size), play, iconButton("next", "Next", () => next(), size), repeat);
}

function outputButton(size) {
  if (!canPickOutput) return null;
  const b = iconButton("output", "Choose speakers or headphones", pickOutput, size, ".output");
  on("state", () => b.classList.toggle("on", onWireless()));
  return b;
}

const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];
function speedButton(size, cls = "") {
  const b = iconButton("speed", "", () => menu(h("h2.sheet-title", {}, "Playback speed"), SPEEDS.map((s) => ({
    icon: s === audio.defaultPlaybackRate ? "check" : "", label: s === 1 ? "Normal" : `${s}× ${s < 1 ? "slower" : "faster"}`, action: () => setSpeed(s),
  }))), size, `.speed${cls}`);
  const update = () => {
    const s = audio.defaultPlaybackRate;
    b.classList.toggle("on", s !== 1);
    s === 1 ? setIcon(b, "speed", "Playback speed: normal", size) : setText(b, `${s}×`, `Playback speed: ${s}×`);
  };
  on("mode", update);
  update();
  return b;
}

// ---------- the bar ----------

export function setupBar(bar) {
  const song = h("button.bar-song", { onclick: () => openPlayer("art") });
  const line = h("i");
  const play = iconButton("play", "Play", toggle, 28, ".bar-play");
  const like = h("span.bar-like");
  const volume = slider({ label: "Volume", value: 1, format: (v) => `${Math.round(v * 100)}%`, onslide: (v) => (audio.volume = v) });
  bar.append(song, like, h("div.bar-wide", {}, transport(22), scrubber()),
    h("div.bar-side", {}, iconButton("lyrics", "Lyrics", () => openPlayer("lyrics"), 20, ".wide"), iconButton("wave", "Visualizer", () => openPlayer("visualizer"), 20, ".wide"),
      iconButton("queue", "Queue", showQueue, 20, ".wide"), speedButton(20, ".wide"), outputButton(22), h("span.bar-volume", {}, icon("vol2", 20), volume), play),
    h("div.bar-line", { "aria-hidden": "true" }, line));

  const showSong = pager(song, (t) => h("span.pane", {}, cover([t]), h("span.text", {}, h("b", {}, t.title), h("small", {}, t.artist))));
  drag(bar, { axis: "y", begin: (d) => d < 0 && pullUp() });

  on("track", async () => {
    const t = P.current;
    bar.hidden = false;
    document.body.classList.add("has-bar");
    showSong(t, P.moved);
    song.setAttribute("aria-label", `Open player: ${t.title} by ${t.artist}`);
    like.replaceChildren(heart(t, 22));
    const color = await tint(t);
    if (P.current === t) document.documentElement.style.setProperty("--tint", color);
  });
  on("state", () => setIcon(play, playing() ? "pause" : "play", playing() ? "Pause" : "Play", 28));
  on("time", () => line.style.setProperty("--p", `${length() ? (clock() / length()) * 100 : 0}%`));
  on("stopped", () => { bar.hidden = true; document.body.classList.remove("has-bar"); });
}

// ---------- the full-screen player ----------

export function setupNowPlaying(np) {
  let mode = "art", look = "bars", stop = null, before = null, lines = [], active = -1, touched = 0;
  const app = document.getElementById("app");
  const isOpen = () => np.classList.contains("open");
  // Lyrics and the visualizer are for watching, so the phone does not dim or lock meanwhile.
  let lock = null;
  async function stayAwake() {
    const need = isOpen() && mode !== "art" && playing() && !document.hidden && pref("awake");
    if (need === !!lock) return;
    if (!need) { lock.release?.(); lock = null; return; }
    lock = {};
    const got = await navigator.wakeLock?.request("screen").catch(() => null);
    if (!lock) return void got?.release();
    lock = got ?? null;
    got?.addEventListener("release", () => { if (lock === got) lock = null; });
  }
  for (const type of ["state", "pref"]) on(type, stayAwake);
  const from = h("span.np-from"), art = h("div.np-art"), stage = h("div.np-stage"), title = h("div.np-title");
  const tabs = { lyrics: iconButton("lyrics", "Lyrics", () => show("lyrics"), 23), visualizer: iconButton("wave", "Visualizer", () => show("visualizer"), 23) };
  const top = h("header.np-top", {}, iconButton("down", "Close player", () => close(), 28), from, iconButton("more", "More options", () => P.current && songMenu(P.current), 24));
  np.append(h("div.np-bg"), top, h("div.np-body", {}, art, stage),
    h("div.np-controls", {}, title, scrubber(), transport(34), h("div.np-foot", {}, outputButton(23), speedButton(23), h("span.grow"), tabs.lyrics, tabs.visualizer, iconButton("queue", "Queue", showQueue, 23))));

  openPlayer = (want) => {
    if (!P.current) return;
    mode = want;
    if (np.inert) {
      before = document.activeElement;
      np.inert = false;
      app.inert = true;
    }
    np.classList.add("open");
    fill();
  };
  // Pulling the bar up brings the player along with the finger.
  pullUp = () => {
    if (!P.current) return;
    const height = window.innerHeight;
    mode = "art";
    np.classList.add("held", "open");
    fill();
    return {
      move: (d) => (np.style.transform = `translateY(${Math.max(0, height + d)}px)`),
      end: (d, v) => {
        np.classList.remove("held");
        np.style.transform = "";
        d < -height * 0.25 || v < -0.35 ? openPlayer("art") : np.classList.remove("open");
      },
    };
  };
  function close() {
    if (!isOpen()) return;
    np.classList.remove("open");
    np.style.transform = "";
    np.inert = true;
    app.inert = false;
    before?.focus?.({ preventScroll: true });
    halt();
    stayAwake();
  }
  function halt() { stop?.(); stop = null; }
  on("close", close);
  on("stopped", close);
  np.addEventListener("keydown", (e) => e.key === "Escape" && close());

  const pullDown = {
    move: (d) => { np.classList.add("held"); np.style.transform = `translateY(${Math.max(0, d)}px)`; },
    end: (d, v) => {
      np.classList.remove("held");
      np.style.transform = "";
      if (d > 120 || v > 0.5) close();
    },
  };
  for (const part of [top, art]) drag(part, { axis: "y", ...pullDown });
  // Lyrics scroll up and down, so there only the top pulls the player away.
  drag(stage, { axis: "y", touch: true, begin: () => mode === "visualizer" && pullDown });

  const showArt = pager(art, (t) => h("div.pane", {}, cover([t], { big: true })));
  const slide = (to, ms) => {
    stage.style.transition = ms ? `transform ${ms}ms var(--ease), opacity ${ms}ms` : "none";
    stage.style.transform = to ? `translateX(${to}px)` : "";
    stage.style.opacity = to ? 1 - Math.min(0.85, Math.abs(to) / stage.clientWidth) : "";
  };
  drag(stage, { axis: "x", touch: true, move: (d) => slide(peek(d < 0 ? 1 : -1) ? d : d * 0.22, 0), end: (d, v) => {
    const way = d < 0 ? 1 : -1, width = stage.clientWidth;
    if (!d || !peek(way) || !enough(d, v, width)) return slide(0, 220);
    slide(-way * width, 150);
    setTimeout(() => {
      step(way);
      slide(way * width, 0);
      void stage.offsetWidth;
      slide(0, 280);
    }, 150);
  } });

  function show(want) { mode = mode === want ? "art" : want; fill(); }

  function fill(way = 0) {
    const t = P.current;
    if (!t || !isOpen()) return;
    np.dataset.mode = mode;
    from.replaceChildren(h("small", {}, "Playing from"), h("b", {}, P.from.name || "Your library"));
    title.replaceChildren(h("div.text", {}, h("h2", {}, t.title), h("p", {}, t.artist)), heart(t, 27));
    if (art.dataset.song !== t.file) { art.dataset.song = t.file; showArt(t, way); }
    for (const [name, b] of Object.entries(tabs)) b.setAttribute("aria-pressed", mode === name);
    halt();
    stayAwake();
    if (mode === "lyrics") showLyrics(t);
    else if (mode === "visualizer") showVisualizer();
    else stage.replaceChildren();
  }

  function showVisualizer() {
    const canvas = h("canvas", { "aria-hidden": "true" }), note = h("p.stage-note", { role: "status" });
    const pick = (id, label) => h("button.chip", { "aria-pressed": String(look === id), onclick: () => { look = id; fill(); } }, label);
    stage.replaceChildren(h("div.chips", {}, pick("bars", "Spectrum"), pick("wave", "Waveform")), h("div.viz", {}, canvas, note),
      h("div.key", { "aria-hidden": "true" }, h("span.bass", {}, "Bass"), h("span.mids", {}, "Mids"), h("span.highs", {}, "Highs")));
    stop = visualize(canvas, look, (text) => (note.textContent = text));
  }

  async function showLyrics(t) {
    lines = [];
    active = -1;
    stage.replaceChildren(h("p.stage-note", {}, "Looking for lyrics…"));
    const found = await lyrics(t);
    if (P.current !== t || mode !== "lyrics") return;
    const words = (text) => withMeaning(text, found.meanings[text.trim()]);
    if (found.synced) {
      lines = found.synced.map((l) => ({ time: l.time, el: h("button.line", { onclick: () => { touched = 0; seek(l.time); audio.play().catch(() => {}); } }, words(l.text)) }));
      const hold = () => (touched = Date.now());
      stage.replaceChildren(h("div.lyrics", { ontouchstart: hold, onwheel: hold }, lines.map((l) => l.el)));
      follow();
    } else if (found.plain) stage.replaceChildren(h("div.lyrics.plain", {}, found.plain.split("\n").map((l) => h("div", {}, l.trim() ? words(l) : "\u00a0"))));
    else stage.replaceChildren(h("p.stage-note", {}, found.missing ? "Lyrics arrive the next time you send your library from your PC." : "No lyrics for this song."));
  }
  function follow() {
    if (mode !== "lyrics" || !lines.length || !isOpen()) return;
    let i = -1;
    while (i + 1 < lines.length && lines[i + 1].time <= clock() + 0.25) i++;
    if (i === active) return;
    active = i;
    lines.forEach((l, n) => { l.el.classList.toggle("active", n === i); l.el.classList.toggle("past", n < i); });
    // Leaves you alone for a few seconds after you scroll by hand.
    if (Date.now() - touched < 4000) return;
    const box = stage.querySelector(".lyrics"), el = lines[Math.max(0, i)].el;
    box.scrollTo({ top: el.offsetTop - box.clientHeight * 0.36, behavior: "smooth" });
  }
  on("time", follow);
  on("track", () => fill(P.moved));
  on("translation", () => fill());
  // Nothing is drawn while the phone is locked or Crate is in the background. The music plays on.
  document.addEventListener("visibilitychange", () => {
    stayAwake();
    if (mode !== "visualizer" || !isOpen()) return;
    document.hidden ? halt() : fill();
  });
}

/** A lyric line with its English meaning, placed the way Settings says. */
function withMeaning(text, meaning) {
  const place = store.get("translation", "below");
  if (!meaning || place === "off") return text || "♪";
  if (place === "beside") return [text, " ", h("span.meaning", {}, `(${meaning})`)];
  if (place === "first") return [meaning, " ", h("span.meaning", {}, `(${text})`)];
  return [text, h("span.meaning.under", {}, meaning)];
}

// ---------- the queue ----------

const PARTS = { first: "Priority queue", more: "Then, songs picked for you", again: "Then it repeats" };
function showQueue() {
  const list = h("div.queue");
  let rows = [];
  const act = (run, said) => { run(); fill(); if (said) toast(said); };
  const options = (t, n, part) => menu(h("div.sheet-head", {}, cover([t]), h("div", {}, h("b", {}, t.title), h("span", {}, t.artist))), [
    { icon: "play", label: "Play now", action: () => act(() => jump(n)) },
    { icon: "top", label: "Play next", action: () => act(() => prioritize(n, true), "Playing next") },
    part !== "first" && { icon: "up", label: "Move to priority queue", action: () => act(() => prioritize(n), "Moved to your priority queue") },
    { icon: "end", label: "Move to the end", action: () => act(() => moveQueued(n, rows.filter((r) => r.part !== "again").length - 1), "Moved to the end") },
    { icon: "trash", label: "Remove from queue", danger: true, action: () => act(() => unqueue(n)) },
  ]);
  const line = (t, n, part) => {
    const row = h("div.song", { "data-n": n, oncontextmenu: (e) => { e.preventDefault(); options(t, n, part); } },
      h("button.hit", { onclick: () => act(() => jump(n)), "aria-label": `Play ${t.title}` }, cover([t]), h("span.text", {}, h("b", {}, t.title), h("small", {}, t.artist))),
      h("button.icon.handle", { "aria-label": `Move ${t.title}. Use the up and down arrow keys.`, onkeydown: (e) => {
        const to = n + ({ ArrowUp: -1, ArrowDown: 1 }[e.key] ?? 0);
        if (to === n || to < 0 || to >= rows.length) return;
        e.preventDefault();
        act(() => moveQueued(n, to));
        list.querySelector(`[data-n="${to}"] .handle`)?.focus();
      } }, icon("handle", 20)));
    drag(row, { axis: "x", touch: true, begin: (d) => (d < 0
      ? swipeRow(row, -1, "trash", () => act(() => unqueue(n)))
      : swipeRow(row, 1, part === "first" ? "top" : "up", () => act(() => prioritize(n, part === "first"), part === "first" ? "Playing next" : "Moved to your priority queue"))) });
    lift(row, n);
    return row;
  };

  /** Dragging the handle carries a song to another place; the others make room. */
  function lift(row, n) {
    const grip = row.querySelector(".handle");
    let move = null;
    grip.addEventListener("pointerdown", (e) => {
      if (e.button || !e.isPrimary) return;
      e.preventDefault();
      grip.setPointerCapture(e.pointerId);
      const box = list.closest(".sheet-body"), all = [...list.querySelectorAll("[data-n]")];
      const mids = all.map((r) => r.offsetTop + r.offsetHeight / 2), tall = row.offsetHeight, from = e.clientY, scrolled = box.scrollTop;
      let y = from, to = n, raf = 0;
      list.classList.add("lifting");
      row.classList.add("lifted");
      const place = () => {
        const by = y - from + box.scrollTop - scrolled, mid = mids[n] + by;
        row.style.transform = `translateY(${by}px) scale(1.02)`;
        to = n;
        while (to > 0 && mid < mids[to - 1]) to--;
        while (to < mids.length - 1 && mid > mids[to + 1]) to++;
        all.forEach((r, i) => { if (i !== n) r.style.transform = i >= to && i < n ? `translateY(${tall}px)` : i <= to && i > n ? `translateY(${-tall}px)` : ""; });
      };
      // Near the top or bottom edge, the list scrolls along.
      const follow = () => {
        raf = requestAnimationFrame(follow);
        const r = box.getBoundingClientRect(), edge = 64;
        const push = y < r.top + edge ? y - r.top - edge : y > r.bottom - edge ? y - r.bottom + edge : 0;
        if (push) { box.scrollTop += Math.max(-14, Math.min(14, push / 4)); place(); }
      };
      follow();
      move = {
        to: (at) => { y = at; place(); },
        end: (keep) => {
          cancelAnimationFrame(raf);
          move = null;
          list.classList.remove("lifting");
          if (keep && to !== n) moveQueued(n, to);
          const top = box.scrollTop;
          fill();
          box.scrollTop = top;
        },
      };
    });
    grip.addEventListener("pointermove", (e) => move?.to(e.clientY));
    grip.addEventListener("pointerup", () => move?.end(true));
    grip.addEventListener("pointercancel", () => move?.end(false));
  }

  function fill() {
    rows = upcoming();
    const out = [];
    if (P.current) out.push(h("h3", {}, "Now playing"), h("div.now", {}, h("div.song", {}, h("button.hit", { onclick: toggle, "aria-label": "Play or pause" }, cover([P.current]), h("span.text", {}, h("b", {}, P.current.title), h("small", {}, P.current.artist))))));
    rows.forEach(({ t, part }, n) => {
      if (part !== rows[n - 1]?.part) out.push(h("h3", {}, PARTS[part] ?? `Next from ${P.from.name || "your library"}`, part === "first" && h("small", {}, "Plays before everything else")));
      out.push(line(t, n, part));
    });
    if (!rows.length) out.push(h("p.stage-note", {}, "Nothing else is queued."));
    else out.push(h("p.hint", {}, "Swipe right for priority, left to remove. Drag the lines to move a song, or hold it for more."));
    list.replaceChildren(...out);
  }
  fill();
  hold(list, (el) => {
    const row = el.closest("[data-n]");
    if (!row || el.closest(".handle")) return false;
    const n = Number(row.dataset.n);
    options(rows[n].t, n, rows[n].part);
    return true;
  });
  const close = sheet("Queue", h("h2.sheet-title", {}, "Queue"), list);
  const alive = () => document.body.contains(list);
  refill = () => { if (alive() && !list.classList.contains("lifting")) fill(); };
  return close;
}
// The open queue keeps up when the song changes.
let refill = () => {};
on("track", () => refill());
on("mode", () => refill());
