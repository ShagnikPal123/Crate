// Small building blocks: elements, icons, sheets, toasts, drags. Text always goes in as text, never as HTML.

/** h("button.icon", { onclick, "aria-label": "Play" }, child, "text") */
export function h(spec, props = {}, ...kids) {
  const [tag, ...classes] = spec.split(".");
  const el = document.createElement(tag || "div");
  if (classes.length) el.className = classes.join(" ");
  if (tag === "button") el.type = "button";
  for (const [k, v] of Object.entries(props ?? {})) {
    if (v == null || v === false) continue;
    if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k.startsWith("--")) el.style.setProperty(k, v);
    else if (k in el && k !== "list") el[k] = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  el.append(...kids.flat(Infinity).filter((c) => c != null && c !== false));
  return el;
}

// The same icons as the desktop app: 24px grid, 1.8 stroke, filled transport controls.
const STROKE = {
  speed: "M4.9 18.2a9 9 0 1 1 14.2 0M12 13.2l3.8-4.4M12 14.4a1.2 1.2 0 1 0 0-2.4 1.2 1.2 0 0 0 0 2.4z",
  check: "M5 12.5l4.5 4.5L19 7.5",
  home: "M3.5 10.5 12 3.8l8.5 6.7V20a1 1 0 0 1-1 1h-4.8v-6.2H9.3V21H4.5a1 1 0 0 1-1-1z",
  search: "M10.8 18.1a7.3 7.3 0 1 0 0-14.6 7.3 7.3 0 0 0 0 14.6zM16 16l4.5 4.5",
  library: "M4 3.5v17M9 3.5v17M14 4.2l5.6 15.6",
  plus: "M12 5v14M5 12h14",
  heart: "M12 20.3s-7.8-4.6-8.9-10A4.9 4.9 0 0 1 12 6.6a4.9 4.9 0 0 1 8.9 3.7c-1.1 5.4-8.9 10-8.9 10z",
  shuffle: "M3 17h3.5c2 0 3.2-1 4.3-2.6l2.4-4.8C14.3 8 15.5 7 17.5 7H21M18 4l3 3-3 3M3 7h3.5c1.4 0 2.4.5 3.2 1.4M21 17h-3.5c-1.4 0-2.4-.5-3.2-1.4M18 14l3 3-3 3",
  repeat: "M17 2.5 20.5 6 17 9.5M3.5 11V9.5A3.5 3.5 0 0 1 7 6h13.5M7 21.5 3.5 18 7 14.5M20.5 13v1.5A3.5 3.5 0 0 1 17 18H3.5",
  queue: "M3.5 6h11M3.5 12h11M3.5 18h7M17.5 14.5v6M14.5 17.5h6",
  lyrics: "M4 5.5h16v10H9.5L5.5 19v-3.5H4zM8 9h8M8 12h5",
  close: "M6 6l12 12M18 6 6 18",
  back: "M15 5l-7 7 7 7",
  down: "M6 9l6 6 6-6",
  more: "M5 12h.01M12 12h.01M19 12h.01",
  music: "M9 18.5V5.5l11-2v13M9 18.5a2.8 2.8 0 1 1-5.6 0 2.8 2.8 0 0 1 5.6 0zM20 16.5a2.8 2.8 0 1 1-5.6 0 2.8 2.8 0 0 1 5.6 0z",
  disc: "M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM12 14.2a2.2 2.2 0 1 0 0-4.4 2.2 2.2 0 0 0 0 4.4z",
  user: "M12 12a4.2 4.2 0 1 0 0-8.4 4.2 4.2 0 0 0 0 8.4zM4 20.5c.9-3.9 4-6 8-6s7.1 2.1 8 6",
  settings: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 13.5l1.6 1.3-1.8 3.1-2-.7a7 7 0 0 1-2 1.2L14.8 21h-3.6l-.4-2.1a7 7 0 0 1-2-1.2l-2 .7-1.8-3.1 1.6-1.3a7 7 0 0 1 0-2.4L5 10.2l1.8-3.1 2 .7a7 7 0 0 1 2-1.2L11.2 3h3.6l.4 2.1a7 7 0 0 1 2 1.2l2-.7 1.8 3.1-1.6 1.3a7 7 0 0 1 0 2.5z",
  radio: "M8.5 8.5a5 5 0 0 0 0 7M15.5 8.5a5 5 0 0 1 0 7M5.6 5.6a9 9 0 0 0 0 12.8M18.4 5.6a9 9 0 0 1 0 12.8M12 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2z",
  trash: "M4.5 7h15M9.5 7V4.5h5V7M6.5 7l.8 13h9.4l.8-13",
  edit: "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4",
  lock: "M6 10.5h12a1 1 0 0 1 1 1V19a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-7.5a1 1 0 0 1 1-1zM8 10.5V8a4 4 0 0 1 8 0v2.5",
  vol0: "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM16 9.5l5 5M21 9.5l-5 5",
  vol2: "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9.5a3.5 3.5 0 0 1 0 5M18 7a7 7 0 0 1 0 10",
  output: "M6 16.5H4.5a1 1 0 0 1-1-1v-10a1 1 0 0 1 1-1h15a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H18M12 14.5l5 5.5H7z",
  wave: "M3 12h2M7 8v8M11 4v16M15 7v10M19 10v4M21 12h0",
  up: "M12 19.5V5M5.5 11.5 12 5l6.5 6.5",
  top: "M12 20V8.5M6 14.5l6-6 6 6M5 4h14",
  end: "M12 4v11.5M6 9.5l6 6 6-6M5 20h14",
  handle: "M4.5 9h15M4.5 15h15",
  gap: "M3.5 8v8M7 5.5v13M17 5.5v13M20.5 8v8M10.5 12h.01M13.5 12h.01",
  phone: "M8 3h8a1.5 1.5 0 0 1 1.5 1.5v15A1.5 1.5 0 0 1 16 21H8a1.5 1.5 0 0 1-1.5-1.5v-15A1.5 1.5 0 0 1 8 3zM11 18h2",
  undo: "M8 5 3.5 9.5 8 14M4 9.5h10a5.5 5.5 0 0 1 0 11h-3",
  sparkle: "M12 3.5l1.8 5 5 1.8-5 1.8-1.8 5-1.8-5-5-1.8 5-1.8zM18.5 16l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z",
};
const FILL = {
  play: "M8 5.2v13.6a.9.9 0 0 0 1.4.8l10.4-6.8a.9.9 0 0 0 0-1.6L9.4 4.4A.9.9 0 0 0 8 5.2z",
  pause: "M7 4.5h3.2v15H7zM13.8 4.5H17v15h-3.2z",
  next: "M5.5 5.6v12.8a.8.8 0 0 0 1.3.6l8.7-6.4a.8.8 0 0 0 0-1.2L6.8 5a.8.8 0 0 0-1.3.6zM16.8 5h2.4v14h-2.4z",
  prev: "M18.5 5.6v12.8a.8.8 0 0 1-1.3.6l-8.7-6.4a.8.8 0 0 1 0-1.2L17.2 5a.8.8 0 0 1 1.3.6zM4.8 5h2.4v14H4.8z",
  "heart-fill": STROKE.heart,
};

const svgEl = (tag, attrs) => {
  const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  return el;
};

export function icon(name, size = 24) {
  const fill = name in FILL;
  const svg = svgEl("svg", {
    width: size, height: size, viewBox: "0 0 24 24", "aria-hidden": "true", fill: fill ? "currentColor" : "none",
    stroke: fill ? "none" : "currentColor", "stroke-width": name === "more" ? 3.2 : 1.8, "stroke-linecap": "round", "stroke-linejoin": "round",
  });
  svg.append(svgEl("path", { d: FILL[name] ?? STROKE[name === "repeat-one" ? "repeat" : name] ?? "" }));
  if (name === "repeat-one") {
    svg.append(svgEl("circle", { cx: 18.5, cy: 6, r: 6, fill: "currentColor", stroke: "none" }), svgEl("path", { d: "M17 4.6 18.9 3.3v5.6", stroke: "#101012", "stroke-width": 1.9 }));
  }
  return svg;
}

export const iconButton = (name, label, onclick, size, cls = "") =>
  h(`button.icon${cls}`, { onclick, "aria-label": label, title: label }, icon(name, size));

/** Swaps the icon and label of a button made with iconButton. */
export function setIcon(button, name, label, size) {
  if (button.dataset.icon !== name) {
    button.dataset.icon = name;
    button.replaceChildren(icon(name, size));
  }
  button.setAttribute("aria-label", label);
  button.title = label;
}
/** Shows a few characters in place of the icon, such as 1.5×. */
export function setText(button, text, label) {
  button.dataset.icon = "";
  button.replaceChildren(text);
  button.setAttribute("aria-label", label);
  button.title = label;
}

const bus = new EventTarget();
export const on = (type, fn) => bus.addEventListener(type, (e) => fn(e.detail));
export const emit = (type, detail) => bus.dispatchEvent(new CustomEvent(type, { detail }));

export const time = (s) => {
  s = Math.max(0, Math.floor(s || 0));
  const m = Math.floor(s / 60);
  return (m >= 60 ? `${Math.floor(m / 60)}:${String(m % 60).padStart(2, "0")}` : m) + `:${String(s % 60).padStart(2, "0")}`;
};
export const count = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

let toastTimer;
export function toast(text) {
  let el = document.querySelector(".toast");
  if (!el) document.body.append((el = h("div.toast", { role: "status" })));
  el.textContent = text;
  el.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove("show"), 2400);
}

/** The finger was swiping or holding, so the click that follows is not a tap. */
function swallowClick() {
  const stop = (c) => { c.stopPropagation(); c.preventDefault(); };
  const done = () => setTimeout(() => window.removeEventListener("click", stop, true), 60);
  window.addEventListener("click", stop, true);
  return done;
}

/**
 * Follows a finger along one axis. move(distance) and end(distance, speed) can be given directly, or
 * begin(distance, start) can pick them once the direction is known. begin returning nothing ignores the swipe.
 * touch: fingers only. skip(element): leaves swipes that start there alone.
 */
export function drag(el, { axis, touch, skip, begin, move, end }) {
  let start = null, act = null, last = null;
  const at = (e) => (axis === "x" ? e.clientX : e.clientY);
  const off = (e) => (axis === "x" ? e.clientY : e.clientX);
  el.addEventListener("pointerdown", (e) => {
    if (!e.isPrimary) return;
    start = act = null;
    if (e.button || (touch && e.pointerType !== "touch") || e.target.closest("input, .slider, .handle") || skip?.(e.target)) return;
    start = { a: at(e), b: off(e), x: e.clientX, target: e.target };
    last = { a: start.a, t: e.timeStamp, v: 0 };
  });
  el.addEventListener("pointermove", (e) => {
    if (!start || !e.isPrimary) return;
    const d = at(e) - start.a, side = Math.abs(off(e) - start.b);
    if (!act) {
      if (side > 10 && side >= Math.abs(d)) return void (start = null);
      if (Math.abs(d) < 10 || Math.abs(d) <= side) return;
      act = begin ? begin(d, start) : { move, end };
      if (!act) return void (start = null);
      el.setPointerCapture(e.pointerId);
    }
    // Speed over the last moments, so a slow drag that ends in a flick counts as a flick.
    const dt = e.timeStamp - last.t;
    if (dt > 0) last = { a: at(e), t: e.timeStamp, v: last.v * 0.4 + ((at(e) - last.a) / dt) * 0.6 };
    act.move?.(d);
  });
  const done = (e) => {
    if (!e.isPrimary) return;
    if (start && act) {
      const gone = e.type === "pointercancel";
      swallowClick()();
      act.end(gone ? 0 : at(e) - start.a, gone || e.timeStamp - last.t > 90 ? 0 : last.v);
    }
    start = act = null;
  };
  el.addEventListener("pointerup", done);
  el.addEventListener("pointercancel", done);
}

/** Calls run(element) after a finger rests on something. iPhones have no right click, so this opens menus. */
export function hold(el, run) {
  let timer, from;
  el.addEventListener("pointerdown", (e) => {
    clearTimeout(timer);
    if (e.pointerType !== "touch" || !e.isPrimary) return;
    from = [e.clientX, e.clientY];
    timer = setTimeout(() => {
      if (!run(e.target)) return;
      const done = swallowClick();
      window.addEventListener("pointerup", done, { once: true });
      window.addEventListener("pointercancel", done, { once: true });
    }, 450);
  });
  el.addEventListener("pointermove", (e) => { if (from && Math.hypot(e.clientX - from[0], e.clientY - from[1]) > 8) clearTimeout(timer); });
  for (const type of ["pointerup", "pointercancel"]) el.addEventListener(type, () => clearTimeout(timer));
}

/** Slides a song row aside to show what letting go will do. way: 1 to the right, -1 to the left. */
export function swipeRow(row, way, name, run) {
  const tag = h("span.swipe-tag", { "aria-hidden": "true" }, icon(name, 22));
  row.append(tag);
  row.classList.remove("settle");
  row.classList.add(way > 0 ? "swipe-right" : "swipe-left");
  const set = (x) => row.style.setProperty("--x", `${way * x}px`);
  return {
    move(d) {
      const x = Math.max(0, d * way);
      set(x < 90 ? x : 90 + (x - 90) * 0.25);
      tag.classList.toggle("armed", x > 64);
    },
    end(d, v) {
      row.classList.add("settle");
      set(0);
      setTimeout(() => { tag.remove(); row.classList.remove("settle", "swipe-right", "swipe-left"); }, 240);
      if (d * way > 64 || (d * way > 24 && v * way > 0.5)) run();
    },
  };
}

/**
 * A line you drag along. The whole strip takes your finger, not just the dot, and picking up the dot does not
 * make it jump. onslide: while it moves. onchange: when you let go. Returns the element; set(value) moves it.
 */
export function slider({ label, min = 0, max = 1, step = 0, value = min, format = String, onslide, onchange, cls = "" }) {
  const el = h(`div.slider${cls}`, { role: "slider", tabIndex: 0, "aria-label": label, "aria-valuemin": min, "aria-valuemax": max }, h("span.rail", {}, h("i")), h("b.knob"));
  let held = false, grab = 0;
  const show = (v) => {
    value = Math.min(max, Math.max(min, v));
    el.style.setProperty("--p", max > min ? (value - min) / (max - min) : 0);
    el.setAttribute("aria-valuenow", Math.round(value * 1000) / 1000);
    el.setAttribute("aria-valuetext", format(value));
  };
  const slide = (x) => {
    const r = el.getBoundingClientRect(), v = min + ((x - grab - r.left) / r.width) * (max - min);
    const old = value;
    show(step ? Math.round(v / step) * step : v);
    if (value !== old) onslide?.(value);
  };
  el.addEventListener("pointerdown", (e) => {
    if (e.button || !e.isPrimary) return;
    e.preventDefault();
    el.setPointerCapture(e.pointerId);
    held = true;
    el.classList.add("held");
    const r = el.getBoundingClientRect(), off = e.clientX - (r.left + ((value - min) / (max - min || 1)) * r.width);
    grab = Math.abs(off) < 26 ? off : 0;
    slide(e.clientX);
    onslide?.(value);
  });
  el.addEventListener("pointermove", (e) => held && e.isPrimary && slide(e.clientX));
  // However the touch ends, where the dot is counts.
  for (const type of ["pointerup", "pointercancel", "lostpointercapture"]) el.addEventListener(type, () => {
    if (!held) return;
    held = false;
    el.classList.remove("held");
    onchange?.(value);
  });
  el.addEventListener("keydown", (e) => {
    const by = step || (max - min) / 50, to = { ArrowRight: value + by, ArrowUp: value + by, ArrowLeft: value - by, ArrowDown: value - by, Home: min, End: max }[e.key];
    if (to === undefined || e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    show(to);
    onslide?.(value);
    onchange?.(value);
  });
  show(value);
  el.set = (v) => held || show(v);
  return el;
}

/** An on/off switch. */
export function toggleSwitch(label, on, onchange) {
  const b = h("button.switch", { role: "switch", "aria-checked": String(on), "aria-label": label, onclick: () => {
    const now = b.getAttribute("aria-checked") !== "true";
    b.setAttribute("aria-checked", String(now));
    onchange(now);
  } }, h("i"));
  return b;
}

/** A panel that slides up from the bottom. Returns a function that closes it. */
export function sheet(label, ...content) {
  const before = document.activeElement;
  const grip = h("div.grip");
  const body = h("div.sheet-body", {}, content);
  const panel = h("div.sheet", { role: "dialog", "aria-modal": "true", "aria-label": label, tabIndex: -1 }, grip, body);
  const back = h("div.backdrop", { onclick: (e) => e.target === back && close() }, panel);
  function close() {
    if (back.classList.contains("leaving")) return;
    back.classList.add("leaving");
    panel.style.transform = "";
    document.removeEventListener("keydown", key, true);
    setTimeout(() => back.remove(), 240);
    before?.focus?.({ preventScroll: true });
  }
  function key(e) {
    if (e.key === "Escape") { e.stopPropagation(); close(); }
    if (e.key !== "Tab") return;
    const stops = [...panel.querySelectorAll("button, input, a[href], [tabindex='0']")];
    const edge = e.shiftKey ? stops[0] : stops.at(-1);
    if (document.activeElement === edge || !panel.contains(document.activeElement)) {
      e.preventDefault();
      (e.shiftKey ? stops.at(-1) : stops[0])?.focus();
    }
  }
  // Short panels can be pulled down from anywhere. Long ones scroll, so those go by their top.
  drag(panel, {
    axis: "y",
    skip: (el) => !panel.classList.contains("fits") && !el.closest(".grip, .sheet-title, .sheet-head"),
    move: (d) => { panel.style.transition = "none"; panel.style.transform = `translateY(${d > 0 ? d : d * 0.08}px)`; },
    end: (d, v) => { panel.style.transition = ""; d > 90 || v > 0.5 ? close() : (panel.style.transform = ""); },
  });
  document.addEventListener("keydown", key, true);
  document.body.append(back);
  panel.classList.toggle("fits", body.scrollHeight <= body.clientHeight + 1);
  panel.focus({ preventScroll: true });
  return close;
}

/** items: [{ icon, label, action, danger }], empty ones are skipped. */
export function menu(head, items) {
  const close = sheet("Options", head, h("div.menu", {}, items.filter(Boolean).map((i) =>
    h(`button.menu-item${i.danger ? ".danger" : ""}`, { onclick: () => { close(); i.action(); } }, icon(i.icon, 22), h("span", {}, i.label)))));
}

/** Asks for one line of text. */
export function ask(title, action, value, done) {
  const input = h("input.text", { value, maxLength: 80, "aria-label": title, enterKeyHint: "done", autocomplete: "off" });
  const close = sheet(title, h("form.ask", {
    onsubmit: (e) => {
      e.preventDefault();
      const name = input.value.trim();
      if (!name) return input.focus();
      close();
      done(name);
    },
  }, h("h2", {}, title), input, h("button.pill.primary", { type: "submit" }, action)));
  input.focus();
  input.select();
}

export function confirm(title, text, action, done) {
  const close = sheet(title, h("div.ask", {}, h("h2", {}, title), h("p", {}, text),
    h("button.pill.danger", { onclick: () => { close(); done(); } }, action), h("button.pill", { onclick: () => close() }, "Cancel")));
}
