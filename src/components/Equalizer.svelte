<script lang="ts">
  import { api, type EqSettings } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  const BANDS = ["31", "62", "125", "250", "500", "1K", "2K", "4K", "8K", "16K"];
  const PRESETS: Record<string, number[]> = {
    Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    "Bass Boost": [6, 5, 4, 2, 0.5, 0, 0, 0, 0, 0],
    "Bass Reducer": [-6, -5, -4, -2, -0.5, 0, 0, 0, 0, 0],
    "Treble Boost": [0, 0, 0, 0, 0, 0.5, 2, 3.5, 5, 6],
    Vocal: [-2, -2, -1, 1, 3, 3.5, 3, 1.5, 0, -1],
    Rock: [4.5, 3.5, 2, 0, -1, -0.5, 1.5, 3, 4, 4.5],
    Electronic: [4.5, 4, 1.5, 0, -2, 2, 1, 1.5, 4, 5],
    "Hip-Hop": [5, 4.5, 1.5, 3, -1, -1, 1.5, -0.5, 2, 3],
    Acoustic: [4.5, 4.5, 3.5, 1, 2, 1.5, 3, 3.5, 3, 2],
    Jazz: [4, 3, 1.5, 2, -1.5, -1.5, 0, 1.5, 3, 3.5],
    Classical: [4.5, 3.5, 3, 2.5, -1.5, -1.5, 0, 2, 3, 3.5],
    "Late Night": [3, 2, 1, 0, -1, -1, 0, 1, 1.5, 0],
  };

  let eq = $state<EqSettings>({ enabled: false, preamp: 0, gains: Array(10).fill(0) });
  let preset = $derived(
    Object.entries(PRESETS).find(([, g]) => g.every((v, i) => Math.abs(v - eq.gains[i]) < 0.05))?.[0] ?? "Custom",
  );

  $effect(() => {
    if (store.eqOpen) api.eq().then((e) => (eq = e));
  });

  let pending: ReturnType<typeof setTimeout> | undefined;
  function push() {
    clearTimeout(pending);
    pending = setTimeout(() => api.setEq($state.snapshot(eq) as EqSettings), 30);
  }

  function setGain(i: number, v: number) {
    eq.gains[i] = Math.round(v * 2) / 2;
    eq.enabled = true;
    push();
  }

  function applyPreset(name: string) {
    eq.gains = [...PRESETS[name]];
    eq.enabled = name !== "Flat" || eq.enabled;
    push();
  }

  // Draw the response curve as a smooth path through the band points.
  const curve = $derived.by(() => {
    const w = 400,
      h = 120;
    const pts = eq.gains.map((g, i) => [(i / 9) * w, h / 2 - (g / 12) * (h / 2 - 6)]);
    let d = `M ${pts[0][0]} ${pts[0][1]}`;
    for (let i = 1; i < pts.length; i++) {
      const [x0, y0] = pts[i - 1];
      const [x1, y1] = pts[i];
      const cx = (x0 + x1) / 2;
      d += ` C ${cx} ${y0}, ${cx} ${y1}, ${x1} ${y1}`;
    }
    return d;
  });
</script>

{#if store.eqOpen}
  <div class="backdrop" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && (store.eqOpen = false)}>
    <div class="eq" role="dialog" aria-modal="true" aria-label="Equalizer" tabindex="-1" onkeydown={(e) => e.key === "Escape" && (store.eqOpen = false)}>
      <header>
        <h2>Equalizer</h2>
        <label class="switch">
          <input type="checkbox" bind:checked={eq.enabled} onchange={push} />
          <span class="knob" aria-hidden="true"></span>
          <span class="sr">Equalizer on</span>
        </label>
        <span class="spacer"></span>
        <button class="icon-btn" aria-label="Close equalizer" onclick={() => (store.eqOpen = false)}><Icon name="close" size={16} /></button>
      </header>

      <div class="presets" role="radiogroup" aria-label="Presets">
        {#each Object.keys(PRESETS) as p}
          <button class="pill small" class:selected={preset === p} role="radio" aria-checked={preset === p} onclick={() => applyPreset(p)}>{p}</button>
        {/each}
      </div>

      <div class="graph" class:off={!eq.enabled}>
        <svg viewBox="0 0 400 120" preserveAspectRatio="none" aria-hidden="true">
          <line x1="0" x2="400" y1="60" y2="60" class="zero" />
          <path d={curve} class="curve" />
        </svg>
        <div class="bands">
          {#each BANDS as label, i}
            <div class="band">
              <input
                type="range"
                min="-12"
                max="12"
                step="0.5"
                value={eq.gains[i]}
                oninput={(e) => setGain(i, +e.currentTarget.value)}
                ondblclick={() => setGain(i, 0)}
                aria-label="{label} Hz"
                aria-valuetext="{eq.gains[i] > 0 ? '+' : ''}{eq.gains[i]} dB"
              />
              <span class="val num">{eq.gains[i] > 0 ? "+" : ""}{eq.gains[i]}</span>
              <span class="hz">{label}</span>
            </div>
          {/each}
        </div>
      </div>

      <div class="preamp">
        <span>Preamp</span>
        <input type="range" min="-12" max="12" step="0.5" bind:value={eq.preamp} oninput={push} aria-label="Preamp" />
        <span class="num">{eq.preamp > 0 ? "+" : ""}{eq.preamp} dB</span>
      </div>
      <p class="note">Processed in Crate's audio engine with a soft limiter, so boosts won't clip. Double-click a slider to reset it.</p>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 80;
    display: grid;
    place-items: end center;
    padding-bottom: 100px;
    background: rgba(0, 0, 0, 0.25);
  }
  .eq {
    width: min(620px, calc(100vw - 32px));
    background: var(--bg-2);
    border: 1px solid var(--sep);
    border-radius: 18px;
    padding: 18px 20px 16px;
    box-shadow: var(--shadow);
    animation: rise 240ms var(--ease-out);
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 12px;
  }
  h2 {
    font-size: 18px;
  }
  .spacer {
    flex: 1;
  }
  .switch {
    position: relative;
    width: 38px;
    height: 22px;
  }
  .switch input {
    position: absolute;
    opacity: 0;
    inset: 0;
    margin: 0;
  }
  .knob {
    position: absolute;
    inset: 0;
    border-radius: 999px;
    background: var(--bg-3);
    transition: background var(--dur);
  }
  .knob::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.3);
    transition: transform var(--dur) var(--ease-spring);
  }
  .switch input:checked + .knob {
    background: var(--accent);
  }
  .switch input:checked + .knob::after {
    transform: translateX(16px);
  }
  .switch input:focus-visible + .knob {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 14px;
  }
  .graph {
    position: relative;
    height: 200px;
    transition: opacity var(--dur);
  }
  .graph.off {
    opacity: 0.45;
  }
  svg {
    position: absolute;
    left: 5%;
    right: 5%;
    top: 0;
    width: 90%;
    height: 150px;
    overflow: visible;
  }
  .zero {
    stroke: var(--sep);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .curve {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.5;
    vector-effect: non-scaling-stroke;
    filter: drop-shadow(0 0 6px color-mix(in srgb, var(--accent) 60%, transparent));
  }
  .bands {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-columns: repeat(10, 1fr);
  }
  .band {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .band input {
    writing-mode: vertical-lr;
    direction: rtl;
    width: 28px;
    height: 150px;
    margin: 0;
    background: transparent;
    -webkit-appearance: none;
    appearance: none;
  }
  .band input::-webkit-slider-runnable-track {
    width: 4px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--text-1) 10%, transparent);
  }
  .band input::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--text-1);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.4);
    margin-left: -6px;
  }
  .val {
    font-size: 10px;
    color: var(--text-2);
  }
  .hz {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-2);
  }
  .preamp {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 10px;
    color: var(--text-2);
  }
  .preamp input {
    flex: 1;
    accent-color: var(--accent);
  }
  .note {
    font-size: 11px;
    color: var(--text-3);
    margin: 10px 0 0;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
  }
</style>
