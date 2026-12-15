// The bar above the tabs and the full-screen player it opens.
import { count, drag, h, icon, iconButton, menu, on, setIcon, sheet, swipeRow, time, toast } from "./ui.js";
import { lyrics, store, tint } from "./library.js";
import {
  audio, canPickOutput, cycleRepeat, jumpQueued, jumpTo, length, next, onWireless, P, peek, pickOutput, previous, seek, setSpeed, step, toggle, toggleShuffle, unqueue,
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
  const input = h("input.range", { type: "range", min: 0, max: 1000, value: 0, "aria-label": "Position in song" });
  const now = h("span.t", {}, "0:00"), end = h("span.t", {}, "0:00");
  let held = false;
  const fill = () => input.style.setProperty("--p", `${input.value / 10}%`);
  const at = () => (input.value / 1000) * length();
  input.addEventListener("input", () => { held = true; now.textContent = time(at()); fill(); });
  input.addEventListener("change", () => { seek(at()); held = false; });
  const update = () => {
    end.textContent = time(length());
    if (held) return;
    now.textContent = time(audio.currentTime);
    input.value = length() ? (audio.currentTime / length()) * 1000 : 0;
    input.setAttribute("aria-valuetext", `${time(audio.currentTime)} of ${time(length())}`);
    fill();
  };
  for (const type of ["time", "track", "state"]) on(type, update);
  return h("div.scrub", {}, now, input, end);
}

const REPEAT = { off: "Repeat is off", all: "Repeating all", one: "Repeating this song" };
function transport(size) {
  const small = Math.round(size * 0.8);
  const shuffle = iconButton("shuffle", "Shuffle", () => { toggleShuffle(); toast(P.shuffle ? "Shuffle is on" : "Shuffle is off"); }, small, ".mode");
  const repeat = iconButton("repeat", "Repeat", () => { cycleRepeat(); toast(REPEAT[P.repeat]); }, small, ".mode");
  const play = h("button.play-round", { onclick: toggle });
  const update = () => {
    shuffle.setAttribute("aria-pressed", P.shuffle);
    repeat.setAttribute("aria-pressed", P.repeat !== "off");
    setIcon(repeat, P.repeat === "one" ? "repeat-one" : "repeat", REPEAT[P.repeat], small);
    setIcon(play, audio.paused ? "play" : "pause", audio.paused ? "Play" : "Pause", size);
  };
  for (const type of ["mode", "track", "state"]) on(type, update);
  update();
  return h("div.transport", {}, shuffle, iconButton("prev", "Previous", previous, size), play, iconButton("next", "Next", () => next(), size), repeat);
}

function outputButton(size) {
  if (!canPickOutput) return null;
  const b = iconButton("output", "Choose speakers or headphones", pickOutput, size, ".output");
  on("state", () => b.classList.toggle("on", onWireless()));
  return b;
}

const SPEEDS = [0.5, 0.75, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2];
function speedButton(size, cls = "") {
  const b = iconButton("speed", "", () => menu(h("h2.sheet-title", {}, "Playback speed"), SPEEDS.map((s) => ({
    icon: s === audio.playbackRate ? "check" : "", label: s === 1 ? "Normal" : `${s}× ${s < 1 ? "slower" : "faster"}`, action: () => setSpeed(s),
  }))), size, `.speed${cls}`);
  const update = () => {
    const s = audio.playbackRate;
    setIcon(b, "speed", `Playback speed: ${s}×`, size);
    b.classList.toggle("on", s !== 1);
    if (s !== 1) b.replaceChildren(`${s}×`);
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
  const volume = h("input.range", { type: "range", min: 0, max: 100, value: 100, "aria-label": "Volume", "--p": "100%", oninput: () => { audio.volume = volume.value / 100; volume.style.setProperty("--p", `${volume.value}%`); } });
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
  on("state", () => setIcon(play, audio.paused ? "play" : "pause", audio.paused ? "Play" : "Pause", 28));
  on("time", () => line.style.setProperty("--p", `${length() ? (audio.currentTime / length()) * 100 : 0}%`));
}

// ---------- the full-screen player ----------

export function setupNowPlaying(np) {
  let mode = "art", look = "bars", stop = null, before = null, lines = [], active = -1, touched = 0;
  const app = document.getElementById("app");
  const isOpen = () => np.classList.contains("open");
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
  }
  function halt() { stop?.(); stop = null; }
  on("close", close);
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
    while (i + 1 < lines.length && lines[i + 1].time <= audio.currentTime + 0.25) i++;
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

function showQueue() {
  const list = h("div.queue");
  const line = (t, act, remove) => {
    const row = h("div.song", {},
      h("button.hit", { onclick: act, "aria-label": `Play ${t.title}` }, cover([t]), h("span.text", {}, h("b", {}, t.title), h("small", {}, t.artist))),
      remove && iconButton("close", `Remove ${t.title} from the queue`, remove, 18));
    if (remove) drag(row, { axis: "x", touch: true, begin: (d) => d < 0 && swipeRow(row, -1, "trash", remove) });
    return row;
  };
  const then = (act) => () => { act(); fill(); };
  function fill() {
    const rest = P.order.slice(P.at + 1, P.at + 51), left = P.order.length - P.at - 1;
    list.replaceChildren(...[
      P.current && h("h3", {}, "Now playing"), P.current && h("div.now", {}, line(P.current, toggle)),
      P.next.length > 0 && h("h3", {}, "Next in queue"), ...P.next.map((t, i) => line(t, then(() => jumpQueued(i)), then(() => unqueue(i)))),
      rest.length > 0 && h("h3", {}, `Next from ${P.from.name || "your library"} · ${count(left, "song")}`), ...rest.map((t, i) => line(t, then(() => jumpTo(P.at + 1 + i)))),
      !rest.length && !P.next.length && h("p.stage-note", {}, P.repeat === "all" ? "Starts again from the top after this song." : "Nothing else is queued."),
    ].filter(Boolean));
  }
  fill();
  sheet("Queue", h("h2.sheet-title", {}, "Queue"), list);
}
