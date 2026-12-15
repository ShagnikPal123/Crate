<script lang="ts">
  import { api } from "../lib/api";
  import { animationsOn, store } from "../lib/state.svelte";

  let { mode = "bars" }: { mode?: "bars" | "wave" } = $props();

  let canvas = $state<HTMLCanvasElement>();
  const reduced = !animationsOn();

  const BANDS = 64;
  // The bands run from 30 Hz to 16 kHz; these are the ones where 250 Hz and 4 kHz fall.
  const BASS_END = 22;
  const MIDS_END = 50;
  const PARTS = [
    { name: "Bass", hue: 30 },
    { name: "Mids", hue: 160 },
    { name: "Highs", hue: 295 },
  ];
  /** Position from low to high notes (0 to 1) and the hue there. */
  const HUES = [[0, 22], [0.3, 60], [0.5, 150], [0.75, 225], [1, 305]];

  function hueAt(p: number): number {
    const i = Math.max(1, HUES.findIndex(([at]) => p <= at));
    const [[a, from], [b, to]] = [HUES[i - 1], HUES[i]];
    return from + ((to - from) * (p - a)) / (b - a);
  }

  const mean = (v: number[], from: number, to: number) => v.slice(from, to).reduce((a, b) => a + b, 0) / (to - from);

  /** Averages each point with its neighbours, `reach` to either side. */
  function soften(v: number[], reach: number): number[] {
    return v.map((_, i) => mean(v, Math.max(0, i - reach), Math.min(v.length, i + reach + 1)));
  }

  /** Starts the wave where it rises through zero, so it holds still instead of jittering sideways. */
  function steady(wave: number[]): number[] {
    const room = Math.floor(wave.length / 4);
    let at = 0;
    for (let i = 1; i < room; i++) {
      if (wave[i - 1] <= 0 && wave[i] > 0) {
        at = i;
        break;
      }
    }
    return wave.slice(at, at + wave.length - room);
  }

  $effect(() => {
    if (!canvas || reduced) return;
    const ctx = canvas.getContext("2d")!;
    const dpr = devicePixelRatio;
    let raf = 0;
    let alive = true;
    let busy = false;
    let last = performance.now();

    // What the music is doing (target) and what is on screen (eased towards it every frame).
    let target: number[] = Array(BANDS).fill(0);
    let bands: number[] = Array(BANDS).fill(0);
    let peaks: number[] = Array(BANDS).fill(0);
    let waveTarget: number[] = [];
    let wave: number[] = [];

    let usualBass = 0;
    let lastBeat = 0;
    let beat = 0; // jumps to 1 on a beat, then fades
    let turn = 0; // moves on with every beat, so colors sway at the song's tempo
    let sway = 0;

    const resize = () => {
      const r = canvas!.getBoundingClientRect();
      canvas!.width = Math.max(1, Math.round(r.width * dpr));
      canvas!.height = Math.max(1, Math.round(r.height * dpr));
    };
    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(canvas);

    function listen(raw: number[], now: number) {
      target = soften(raw, 1);
      const bass = mean(raw, 0, 14);
      if (bass > 0.25 && bass - usualBass > 0.05 && now - lastBeat > 240) {
        beat = 1;
        turn += Math.PI / 4;
        lastBeat = now;
      }
      usualBass += (bass - usualBass) * 0.08;
    }

    const draw = (now: number) => {
      if (!alive) return;
      raf = requestAnimationFrame(draw);
      const dt = Math.min(100, Math.max(0, now - last));
      last = now;
      const ease = (ms: number) => 1 - Math.exp(-dt / ms);

      if (!store.player.playing) {
        target.fill(0);
        waveTarget = waveTarget.map(() => 0);
      } else if (!busy) {
        busy = true;
        api.spectrum().then((s) => {
          busy = false;
          if (!store.player.playing) return;
          listen(s.bands, performance.now());
          waveTarget = steady(soften(s.wave, 2));
        }, () => (busy = false));
      }

      const [rise, fall] = [ease(35), ease(170)];
      for (let i = 0; i < BANDS; i++) {
        bands[i] += (target[i] - bands[i]) * (target[i] > bands[i] ? rise : fall);
        peaks[i] = Math.max(peaks[i] - dt * 0.00035, bands[i]);
      }
      if (wave.length !== waveTarget.length) wave = waveTarget.map(() => 0);
      const follow = ease(40);
      for (let i = 0; i < wave.length; i++) wave[i] += (waveTarget[i] - wave[i]) * follow;
      beat *= 1 - ease(180);
      sway += (turn - sway) * ease(220);

      const w = canvas!.width;
      const h = canvas!.height;
      ctx.clearRect(0, 0, w, h);
      const light = getComputedStyle(document.documentElement).getPropertyValue("--bg-1").trim() === "#ffffff";
      const levels = [mean(bands, 0, BASS_END), mean(bands, BASS_END, MIDS_END), mean(bands, MIDS_END, BANDS)];
      const shift = Math.sin(sway) * 14;
      /** The color at a position from low to high notes: livelier when that part is loud, and on beats. */
      const color = (p: number, level: number, alpha = 1) => {
        const kick = beat * Math.max(0, 1 - p * 2);
        const l = (light ? 0.5 : 0.64) + level * 0.14 + kick * 0.1;
        const c = 0.11 + level * 0.08 + kick * 0.03;
        return `oklch(${l.toFixed(3)} ${c.toFixed(3)} ${(hueAt(p) + shift).toFixed(1)} / ${alpha})`;
      };

      if (mode === "wave") drawWave(w, h, levels, color);
      else drawBars(w, h, color);
    };

    type Color = (p: number, level: number, alpha?: number) => string;

    function drawWave(w: number, h: number, levels: number[], color: Color) {
      if (wave.length < 3) return;
      // Each color takes up as much of the line as its part of the music does.
      const total = levels[0] + levels[1] + levels[2] + 0.001;
      const a = levels[0] / total;
      const b = (levels[0] + levels[1]) / total;
      const paint = ctx.createLinearGradient(0, 0, w, 0);
      paint.addColorStop(0, color(0, levels[0]));
      paint.addColorStop(Math.min(1, a), color(0.25, levels[0]));
      paint.addColorStop(Math.min(1, (a + b) / 2), color(0.5, levels[1]));
      paint.addColorStop(Math.min(1, b), color(0.75, levels[2]));
      paint.addColorStop(1, color(1, levels[2]));

      // The slow bass movement sits behind as a wide band; the full wave is drawn on top.
      ctx.lineJoin = ctx.lineCap = "round";
      ctx.strokeStyle = color(0.05, levels[0], 0.16 + beat * 0.22);
      ctx.lineWidth = (10 + levels[0] * 14 + beat * 12) * dpr;
      trace(soften(wave, 9), w, h);
      ctx.strokeStyle = paint;
      ctx.shadowColor = color(a > 0.45 ? 0.1 : 0.6, 0.5, 0.8);
      ctx.shadowBlur = (12 + beat * 16) * dpr;
      ctx.lineWidth = (2.5 + beat) * dpr;
      trace(wave, w, h);
      ctx.shadowBlur = 0;
    }

    /** A curve through the points rather than straight lines between them. */
    function trace(points: number[], w: number, h: number) {
      const x = (i: number) => (i / (points.length - 1)) * w;
      // tanh lifts quiet passages and keeps loud ones inside the canvas.
      const y = (i: number) => h / 2 - Math.tanh(points[i] * 2.2) * h * 0.42;
      ctx.beginPath();
      ctx.moveTo(x(0), y(0));
      for (let i = 1; i < points.length - 1; i++) {
        ctx.quadraticCurveTo(x(i), y(i), (x(i) + x(i + 1)) / 2, (y(i) + y(i + 1)) / 2);
      }
      ctx.lineTo(x(points.length - 1), y(points.length - 1));
      ctx.stroke();
    }

    function drawBars(w: number, h: number, color: Color) {
      const gap = 3 * dpr;
      const bw = (w - gap * (BANDS - 1)) / BANDS;
      for (let i = 0; i < BANDS; i++) {
        const p = i / (BANDS - 1);
        const bh = Math.max(2 * dpr, bands[i] * h * 0.92);
        const x = i * (bw + gap);
        ctx.fillStyle = color(p, bands[i]);
        ctx.beginPath();
        ctx.roundRect(x, h - bh, bw, bh, Math.min(bw / 2, 4 * dpr));
        ctx.fill();
        ctx.fillStyle = color(p, bands[i], 0.55);
        ctx.fillRect(x, h - peaks[i] * h * 0.92 - 4 * dpr, bw, 2 * dpr);
      }
      // A soft highlight towards the top of whatever has been drawn.
      const shine = ctx.createLinearGradient(0, h, 0, 0);
      shine.addColorStop(0.2, "rgba(255,255,255,0)");
      shine.addColorStop(1, "rgba(255,255,255,0.45)");
      ctx.globalCompositeOperation = "source-atop";
      ctx.fillStyle = shine;
      ctx.fillRect(0, 0, w, h);
      ctx.globalCompositeOperation = "source-over";
    }

    raf = requestAnimationFrame(draw);
    return () => {
      alive = false;
      cancelAnimationFrame(raf);
      ro.disconnect();
    };
  });
</script>

{#if reduced}
  <p class="note">The visualizer is off because animations are off. Turn them on in Settings.</p>
{:else}
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  <div class="key" aria-hidden="true">
    {#each PARTS as part}<span style:--hue={part.hue}>{part.name}</span>{/each}
  </div>
{/if}

<style>
  canvas {
    width: 100%;
    flex: 1;
    min-height: 0;
    display: block;
  }
  .key {
    display: flex;
    justify-content: center;
    gap: 18px;
    padding-top: 12px;
    font-size: 12px;
    color: var(--text-2);
  }
  .key span {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .key span::before {
    content: "";
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: oklch(0.7 0.17 var(--hue));
  }
  .note {
    color: var(--text-2);
    text-align: center;
  }
</style>
