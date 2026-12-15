// The desktop app's spectrum and waveform. It decodes its own copy of the song and reads it at the
// playback position, so what you hear is never touched (see player.js).
import { audio, P } from "./player.js";
import { src } from "./library.js";

const RATE = 24000, SIZE = 2048, BANDS = 64, LOW = 30, HIGH = 11500;
const HUES = [[0, 22], [0.3, 60], [0.5, 150], [0.75, 225], [1, 305]];
const hueAt = (p) => {
  const i = Math.max(1, HUES.findIndex(([at]) => p <= at)), [a, from] = HUES[i - 1], [b, to] = HUES[i];
  return from + ((to - from) * (p - a)) / (b - a);
};
const bandOf = (hz) => Math.round((BANDS * Math.log(hz / LOW)) / Math.log(HIGH / LOW));
const BASS_END = bandOf(250), MIDS_END = bandOf(4000);
const mean = (v, from, to) => { let n = 0; for (let i = from; i < to; i++) n += v[i]; return n / (to - from); };
const soften = (v, reach) => v.map((_, i) => mean(v, Math.max(0, i - reach), Math.min(v.length, i + reach + 1)));
const hann = Float32Array.from({ length: SIZE }, (_, i) => 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (SIZE - 1)));

/** In-place radix-2 FFT. */
function fft(re, im) {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) { [re[i], re[j]] = [re[j], re[i]]; [im[i], im[j]] = [im[j], im[i]]; }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const step = (-2 * Math.PI) / len;
    for (let k = 0; k < len / 2; k++) {
      const c = Math.cos(step * k), s = Math.sin(step * k);
      for (let i = k; i < n; i += len) {
        const j = i + len / 2, x = re[j] * c - im[j] * s, y = re[j] * s + im[j] * c;
        re[j] = re[i] - x; im[j] = im[i] - y; re[i] += x; im[i] += y;
      }
    }
  }
}

function spectrum(pcm, at) {
  const re = new Float32Array(SIZE), im = new Float32Array(SIZE);
  for (let i = 0; i < SIZE; i++) re[i] = (pcm[at + i] ?? 0) * hann[i];
  fft(re, im);
  const hz = RATE / SIZE;
  return Array.from({ length: BANDS }, (_, b) => {
    const from = Math.max(1, Math.floor((LOW * (HIGH / LOW) ** (b / BANDS)) / hz));
    const to = Math.max(from + 1, Math.floor((LOW * (HIGH / LOW) ** ((b + 1) / BANDS)) / hz));
    let peak = 0;
    for (let i = from; i < to; i++) peak = Math.max(peak, Math.hypot(re[i], im[i]));
    return Math.min(1, Math.max(0, (20 * Math.log10(Math.max(1e-9, peak / (SIZE / 4))) + 70) / 70));
  });
}

/** Starts where the wave rises through zero, so it holds still instead of jittering sideways. */
function wave(pcm, at) {
  let from = at;
  for (let i = at + 1; i < at + 500; i++) if (pcm[i - 1] <= 0 && pcm[i] > 0) { from = i; break; }
  return soften(Array.from({ length: 192 }, (_, i) => pcm[from + i * 7] ?? 0), 2);
}

async function decode(t) {
  const data = await (await fetch(src(t.file))).arrayBuffer();
  const Offline = window.OfflineAudioContext ?? window.webkitOfflineAudioContext;
  const song = await new Offline(1, 1, RATE).decodeAudioData(data);
  const left = song.getChannelData(0);
  if (song.numberOfChannels < 2) return left;
  const right = song.getChannelData(1), both = new Float32Array(left.length);
  for (let i = 0; i < both.length; i++) both[i] = (left[i] + right[i]) / 2;
  return both;
}

/** Draws on the canvas until the returned function is called. say(text) shows a note, or clears it. */
export function visualize(canvas, mode, say) {
  const ctx = canvas.getContext("2d");
  const dpr = Math.min(2, devicePixelRatio);
  let alive = true, raf = 0, last = performance.now(), track = null, pcm = null;
  let bands = Array(BANDS).fill(0), peaks = Array(BANDS).fill(0), line = Array(192).fill(0);
  let usualBass = 0, lastBeat = 0, beat = 0, turn = 0, sway = 0, color;

  const size = new ResizeObserver(() => {
    canvas.width = Math.max(1, Math.round(canvas.clientWidth * dpr));
    canvas.height = Math.max(1, Math.round(canvas.clientHeight * dpr));
  });
  size.observe(canvas);

  async function follow(t) {
    track = t;
    pcm = null;
    if (!t) return;
    say("Getting the visualizer ready…");
    try {
      const got = await decode(t);
      if (!alive || track !== t) return;
      pcm = got;
      say("");
    } catch {
      if (alive && track === t) say("The visualizer can't read this song.");
    }
  }

  function draw(now) {
    if (!alive) return;
    raf = requestAnimationFrame(draw);
    if (P.current !== track) follow(P.current);
    const dt = Math.min(100, Math.max(0, now - last));
    last = now;
    const ease = (ms) => 1 - Math.exp(-dt / ms);
    const live = pcm && !audio.paused;
    const at = live ? Math.max(0, Math.floor(audio.currentTime * RATE) - SIZE / 2) : 0;

    const raw = live ? spectrum(pcm, at) : Array(BANDS).fill(0);
    const bass = mean(raw, 0, 14);
    if (bass > 0.25 && bass - usualBass > 0.05 && now - lastBeat > 240) { beat = 1; turn += Math.PI / 4; lastBeat = now; }
    usualBass += (bass - usualBass) * 0.08;
    const target = soften(raw, 1), [rise, fall] = [ease(35), ease(170)];
    for (let i = 0; i < BANDS; i++) {
      bands[i] += (target[i] - bands[i]) * (target[i] > bands[i] ? rise : fall);
      peaks[i] = Math.max(peaks[i] - dt * 0.00035, bands[i]);
    }
    if (mode === "wave") {
      const goal = live ? wave(pcm, at) : null, pull = ease(40);
      for (let i = 0; i < line.length; i++) line[i] += ((goal?.[i] ?? 0) - line[i]) * pull;
    }
    beat *= 1 - ease(180);
    sway += (turn - sway) * ease(220);

    const shift = Math.sin(sway) * 14;
    color = (p, level, alpha = 1) => {
      const kick = beat * Math.max(0, 1 - p * 2);
      return `oklch(${(0.64 + level * 0.14 + kick * 0.1).toFixed(3)} ${(0.11 + level * 0.08 + kick * 0.03).toFixed(3)} ${(hueAt(p) + shift).toFixed(1)} / ${alpha})`;
    };
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    mode === "wave" ? drawWave(canvas.width, canvas.height) : drawBars(canvas.width, canvas.height);
  }

  function drawBars(w, height) {
    const gap = Math.max(1, Math.round(w / 280)) * dpr, bw = (w - gap * (BANDS - 1)) / BANDS;
    for (let i = 0; i < BANDS; i++) {
      const p = i / (BANDS - 1), bh = Math.max(2 * dpr, bands[i] * height * 0.92), x = i * (bw + gap);
      ctx.fillStyle = color(p, bands[i]);
      ctx.beginPath();
      ctx.roundRect ? ctx.roundRect(x, height - bh, bw, bh, Math.min(bw / 2, 4 * dpr)) : ctx.rect(x, height - bh, bw, bh);
      ctx.fill();
      ctx.fillStyle = color(p, bands[i], 0.55);
      ctx.fillRect(x, height - peaks[i] * height * 0.92 - 4 * dpr, bw, 2 * dpr);
    }
  }

  function drawWave(w, height) {
    const levels = [mean(bands, 0, BASS_END), mean(bands, BASS_END, MIDS_END), mean(bands, MIDS_END, BANDS)];
    // Each color takes up as much of the line as its part of the music does.
    const total = levels[0] + levels[1] + levels[2] + 0.001, a = levels[0] / total, b = (levels[0] + levels[1]) / total;
    const paint = ctx.createLinearGradient(0, 0, w, 0);
    for (const [stop, p, level] of [[0, 0, 0], [a, 0.25, 0], [(a + b) / 2, 0.5, 1], [b, 0.75, 2], [1, 1, 2]]) paint.addColorStop(Math.min(1, stop), color(p, levels[level]));
    const trace = (v) => {
      const x = (i) => (i / (v.length - 1)) * w, y = (i) => height / 2 - Math.tanh(v[i] * 2.2) * height * 0.42;
      ctx.beginPath();
      ctx.moveTo(x(0), y(0));
      for (let i = 1; i < v.length - 1; i++) ctx.quadraticCurveTo(x(i), y(i), (x(i) + x(i + 1)) / 2, (y(i) + y(i + 1)) / 2);
      ctx.stroke();
    };
    ctx.lineJoin = ctx.lineCap = "round";
    ctx.strokeStyle = color(0.05, levels[0], 0.16 + beat * 0.22);
    ctx.lineWidth = (10 + levels[0] * 14 + beat * 12) * dpr;
    trace(soften(line, 7));
    ctx.strokeStyle = paint;
    ctx.lineWidth = (2.5 + beat) * dpr;
    trace(line);
  }

  raf = requestAnimationFrame(draw);
  return () => { alive = false; pcm = null; cancelAnimationFrame(raf); size.disconnect(); };
}
