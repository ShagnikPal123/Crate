<script lang="ts">
  import { api } from "../lib/api";
  import { store } from "../lib/state.svelte";

  let { mode = "bars" }: { mode?: "bars" | "wave" } = $props();

  let canvas = $state<HTMLCanvasElement>();
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  $effect(() => {
    if (!canvas) return;
    const ctx = canvas.getContext("2d")!;
    let raf = 0;
    let alive = true;
    let busy = false;
    let bands: number[] = Array(64).fill(0);
    let peaks: number[] = Array(64).fill(0);
    let wave: number[] = [];

    const resize = () => {
      const r = canvas!.getBoundingClientRect();
      canvas!.width = Math.max(1, Math.round(r.width * devicePixelRatio));
      canvas!.height = Math.max(1, Math.round(r.height * devicePixelRatio));
    };
    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(canvas);

    const draw = () => {
      if (!alive) return;
      raf = requestAnimationFrame(draw);
      if (!busy && store.player.playing) {
        busy = true;
        api.spectrum().then((s) => {
          busy = false;
          for (let i = 0; i < s.bands.length; i++) {
            const v = s.bands[i];
            bands[i] = v > bands[i] ? bands[i] * 0.35 + v * 0.65 : bands[i] * 0.86 + v * 0.14;
            peaks[i] = Math.max(peaks[i] - 0.006, bands[i]);
          }
          wave = s.wave;
        }, () => (busy = false));
      } else if (!store.player.playing) {
        bands = bands.map((b) => b * 0.92);
        peaks = peaks.map((p) => Math.max(0, p - 0.01));
      }
      const w = canvas!.width;
      const h = canvas!.height;
      ctx.clearRect(0, 0, w, h);
      const tint = getComputedStyle(canvas!).getPropertyValue("--viz").trim() || "#ff7a5c";
      if (mode === "wave") {
        ctx.lineWidth = 2.5 * devicePixelRatio;
        ctx.strokeStyle = tint;
        ctx.shadowColor = tint;
        ctx.shadowBlur = 16 * devicePixelRatio;
        ctx.beginPath();
        wave.forEach((v, i) => {
          const x = (i / Math.max(1, wave.length - 1)) * w;
          const y = h / 2 - v * h * 0.42;
          i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
        });
        ctx.stroke();
        return;
      }
      const n = bands.length;
      const gap = 3 * devicePixelRatio;
      const bw = (w - gap * (n - 1)) / n;
      const grad = ctx.createLinearGradient(0, h, 0, 0);
      grad.addColorStop(0, tint);
      grad.addColorStop(1, "rgba(255,255,255,0.9)");
      ctx.fillStyle = grad;
      for (let i = 0; i < n; i++) {
        const bh = Math.max(2 * devicePixelRatio, bands[i] * h * 0.92);
        const x = i * (bw + gap);
        ctx.globalAlpha = 0.9;
        ctx.beginPath();
        ctx.roundRect(x, h - bh, bw, bh, Math.min(bw / 2, 4 * devicePixelRatio));
        ctx.fill();
        ctx.globalAlpha = 0.6;
        ctx.fillRect(x, h - peaks[i] * h * 0.92 - 3 * devicePixelRatio, bw, 2 * devicePixelRatio);
      }
      ctx.globalAlpha = 1;
    };
    if (!reduced) draw();
    return () => {
      alive = false;
      cancelAnimationFrame(raf);
      ro.disconnect();
    };
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>
{#if reduced}<p class="note">The visualizer is off because your system asks for reduced motion.</p>{/if}

<style>
  canvas {
    width: 100%;
    height: 100%;
    display: block;
  }
  .note {
    color: var(--text-2);
    text-align: center;
  }
</style>
