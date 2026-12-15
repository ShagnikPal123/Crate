<script lang="ts">
  // Horizontal slider used for seek and volume. Reports live values while dragging and
  // commits on release, so seeking doesn't spam the audio engine.
  let {
    value,
    max = 1,
    label,
    onchange,
    oncommit,
    format,
  }: {
    value: number;
    max?: number;
    label: string;
    onchange?: (v: number) => void;
    oncommit?: (v: number) => void;
    format?: (v: number) => string;
  } = $props();

  let el: HTMLDivElement;
  let dragging = $state(false);
  let dragValue = $state(0);
  let hover = $state<number | null>(null);
  const shown = $derived(dragging ? dragValue : value);
  const pct = $derived(max > 0 ? Math.min(100, Math.max(0, (shown / max) * 100)) : 0);

  function at(e: PointerEvent) {
    const r = el.getBoundingClientRect();
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * max;
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    el.setPointerCapture(e.pointerId);
    dragging = true;
    dragValue = at(e);
    onchange?.(dragValue);
  }
  function move(e: PointerEvent) {
    hover = at(e);
    if (!dragging) return;
    dragValue = at(e);
    onchange?.(dragValue);
  }
  function up(e: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    oncommit?.(at(e));
  }
  function key(e: KeyboardEvent) {
    const step = max / (max > 10 ? 60 : 20);
    let v = value;
    if (e.key === "ArrowRight" || e.key === "ArrowUp") v = Math.min(max, value + step);
    else if (e.key === "ArrowLeft" || e.key === "ArrowDown") v = Math.max(0, value - step);
    else if (e.key === "Home") v = 0;
    else if (e.key === "End") v = max;
    else return;
    e.preventDefault();
    e.stopPropagation();
    onchange?.(v);
    oncommit?.(v);
  }
</script>

<div
  class="slider"
  class:dragging
  bind:this={el}
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-valuemin="0"
  aria-valuemax={max}
  aria-valuenow={Math.round(shown * 100) / 100}
  aria-valuetext={format ? format(shown) : undefined}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointerleave={() => (hover = null)}
  onkeydown={key}
>
  <div class="track">
    <div class="fill" style:width="{pct}%"></div>
  </div>
  <div class="thumb" style:left="{pct}%"></div>
  {#if hover != null && format}
    <div class="tip num" style:left="{(hover / max) * 100}%">{format(hover)}</div>
  {/if}
</div>

<style>
  .slider {
    position: relative;
    height: 16px;
    display: flex;
    align-items: center;
    flex: 1;
    touch-action: none;
  }
  .track {
    width: 100%;
    height: 4px;
    border-radius: 2px;
    background: var(--bg-3);
    overflow: hidden;
    transition: height var(--dur-fast);
  }
  .fill {
    height: 100%;
    background: var(--text-1);
    border-radius: 2px;
  }
  .slider:hover .fill,
  .dragging .fill {
    background: var(--accent);
  }
  .slider:hover .track,
  .dragging .track {
    height: 5px;
  }
  .thumb {
    position: absolute;
    top: 50%;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--text-1);
    transform: translate(-50%, -50%) scale(0);
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.4);
    transition: transform var(--dur-fast) var(--ease-out);
  }
  .slider:hover .thumb,
  .dragging .thumb,
  .slider:focus-visible .thumb {
    transform: translate(-50%, -50%) scale(1);
  }
  .tip {
    position: absolute;
    bottom: 20px;
    transform: translateX(-50%);
    background: var(--bg-3);
    color: var(--text-1);
    font-size: 11px;
    padding: 2px 6px;
    border-radius: 4px;
    pointer-events: none;
    white-space: nowrap;
  }
</style>
