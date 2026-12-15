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
  let bands = Array(BANDS).fill(0), peaks = Array(BANDS).fill(0);
  let swell = [0, 0, 0], flow = 0; // how strong bass, mids and highs are, slowly; how far the line has rolled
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
      const pull = ease(380);
      [mean(bands, 0, BASS_END), mean(bands, BASS_END, MIDS_END), mean(bands, MIDS_END, BANDS)].forEach((v, i) => (swell[i] += (v - swell[i]) * pull));
      flow += dt * (0.0009 + swell[0] * 0.0012);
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

  /** One line that rolls along slowly and swells with the music. */
  function drawWave(w, height) {
    // Each color takes up as much of the line as its part of the music does. Quiet parts keep a little.
    const share = swell.map((v) => v + 0.06), total = share[0] + share[1] + share[2], a = share[0] / total, b = (share[0] + share[1]) / total;
    const paint = ctx.createLinearGradient(0, 0, w, 0);
    for (const [stop, p, level] of [[0, 0, 0], [a, 0.25, 0], [(a + b) / 2, 0.5, 1], [b, 0.75, 2], [1, 1, 2]]) paint.addColorStop(Math.min(1, stop), color(p, swell[level]));
    const at = (x) => Math.sin(Math.PI * x) * (Math.sin(x * 7.2 - flow) * (0.1 + swell[0] * 0.72) + Math.sin(x * 12.6 - flow * 1.35 + 1.3) * swell[1] * 0.3 + Math.sin(x * 19 - flow * 1.7 + 4) * swell[2] * 0.14);
    ctx.beginPath();
    for (let i = 0; i <= 120; i++) ctx.lineTo((i / 120) * w, height / 2 - at(i / 120) * height * 0.44);
    ctx.lineJoin = ctx.lineCap = "round";
    ctx.strokeStyle = paint;
    ctx.globalAlpha = 0.2;
    ctx.lineWidth = 16 * dpr;
    ctx.stroke();
    ctx.globalAlpha = 1;
    ctx.lineWidth = 4 * dpr;
    ctx.stroke();
  }

  raf = requestAnimationFrame(draw);
  return () => { alive = false; pcm = null; cancelAnimationFrame(raf); size.disconnect(); };
}
