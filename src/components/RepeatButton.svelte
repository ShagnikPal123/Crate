<script lang="ts">
  import { repeatLabel, store } from "../lib/state.svelte";
  import { openMenuAt, repeatPicker } from "../lib/menus";
  import Icon from "./Icon.svelte";

  // `menu` is off in the mini player, whose window is too small for it.
  let { size = 18, menu = true }: { size?: number; menu?: boolean } = $props();

  const label = $derived(repeatLabel(store.player));
  const times = $derived(store.player.repeat === "one" ? store.player.repeatLeft : null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let held = false;

  const pick = (el: HTMLElement) => menu && openMenuAt(el, repeatPicker());
  function down(e: PointerEvent) {
    held = false;
    const el = e.currentTarget as HTMLElement;
    if (menu && e.button === 0) timer = setTimeout(() => { held = true; pick(el); }, 420);
  }
  function click() {
    clearTimeout(timer);
    if (!held) store.cycleRepeat();
    held = false;
  }
</script>

<button
  class="icon-btn repeat"
  class:on={store.player.repeat !== "off"}
  aria-label={label}
  title={menu ? `${label}. Hold or right-click to choose how many times.` : label}
  onpointerdown={down}
  onpointerleave={() => clearTimeout(timer)}
  onclick={click}
  oncontextmenu={(e) => { e.preventDefault(); pick(e.currentTarget); }}
>
  <Icon name={store.player.repeat === "one" && times == null ? "repeat-one" : "repeat"} {size} />
  {#if times != null}<span class="times" aria-hidden="true">×{times}</span>
  {:else if store.player.repeat !== "off"}<span class="dot"></span>{/if}
</button>

<style>
  .repeat {
    position: relative;
  }
  .times {
    position: absolute;
    top: -1px;
    right: -5px;
    min-width: 17px;
    padding: 0 3px;
    border-radius: 8px;
    font-size: 10px;
    font-weight: 800;
    line-height: 15px;
    color: var(--on-accent);
    background: var(--accent);
    animation: pop 260ms var(--ease-spring);
  }
  .dot {
    position: absolute;
    bottom: 2px;
    left: 50%;
    width: 4px;
    height: 4px;
    margin-left: -2px;
    border-radius: 50%;
    background: var(--accent);
  }
  @keyframes pop {
    from {
      transform: scale(0.5);
    }
  }
</style>
