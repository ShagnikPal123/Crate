<script lang="ts">
  import { store, type MenuItem } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  let el = $state<HTMLDivElement>();
  let pos = $state({ x: 0, y: 0 });
  let open = $state<number | null>(null);
  let subLeft = $state(false);
  let subUp = $state(false);
  $effect(() => {
    store.menu;
    open = null;
  });

  $effect(() => {
    const m = store.menu;
    if (!m || !el) return;
    // offsetWidth/Height ignore the opening animation's scale.
    const [w, h] = [el.offsetWidth, el.offsetHeight];
    // Not read back from `pos`: that would make this effect run itself again.
    const x = Math.max(8, Math.min(m.x, window.innerWidth - w - 8));
    const y = Math.max(8, Math.min(m.up ? m.y - h : m.y, window.innerHeight - h - 8));
    pos = { x, y };
    subUp = y + h / 2 > window.innerHeight / 2;
    subLeft = x + w * 2 > window.innerWidth;
    el.querySelector<HTMLButtonElement>("button")?.focus();
  });

  function run(item: MenuItem) {
    if (item.disabled) return;
    if (item.submenu) {
      drillIn(item);
      return;
    }
    store.menu = null;
    item.action?.();
  }

  // Clicking an item with a submenu swaps the menu to that list in place, so choosing a
  // playlist never depends on steering the pointer into a fly-out.
  function drillIn(item: MenuItem) {
    const m = store.menu;
    if (!m || !item.submenu) return;
    const parent = m.items;
    store.menu = {
      x: pos.x,
      y: pos.y,
      items: [{ label: "Back", icon: "back", keepOpen: true, action: () => (store.menu = { x: pos.x, y: pos.y, items: parent }) }, { separator: true }, ...item.submenu],
    };
  }

  // Hover opens fly-outs; leaving waits briefly so a diagonal move into the fly-out doesn't close it.
  let closeTimer: ReturnType<typeof setTimeout> | undefined;
  function hover(i: number, item: MenuItem) {
    clearTimeout(closeTimer);
    if (item.submenu) open = i;
    else if (open != null) closeTimer = setTimeout(() => (open = null), 300);
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") store.menu = null;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const btns = [...(el?.querySelectorAll<HTMLButtonElement>(":scope > .item > button") ?? [])];
      const i = btns.indexOf(document.activeElement as HTMLButtonElement);
      const n = e.key === "ArrowDown" ? (i + 1) % btns.length : (i - 1 + btns.length) % btns.length;
      btns[n]?.focus();
    }
  }
</script>

<svelte:window onkeydown={(e) => store.menu && keydown(e)} />

{#if store.menu}
  <div class="scrim" role="presentation" onpointerdown={() => (store.menu = null)} oncontextmenu={(e) => { e.preventDefault(); store.menu = null; }}></div>
  <div class="menu" class:rise={store.menu.up} role="menu" bind:this={el} style:left="{pos.x}px" style:top="{pos.y}px">
    {#each store.menu.items as item, i}
      {#if item.separator}
        <div class="sep"></div>
      {:else}
        <!-- The click is handled on the row so it works anywhere on it; the button inside keeps keyboard focus and Enter. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="item" role="none" onpointerenter={() => hover(i, item)} onclick={(e) => { if ((e.target as HTMLElement).closest(".sub")) return; item.keepOpen ? item.action?.() : run(item); }}>
        <button
          role="menuitem"
          class:danger={item.danger}
          disabled={item.disabled}
          aria-haspopup={item.submenu ? "menu" : undefined}
        >
          {#if item.icon}<Icon name={item.icon} size={16} />{:else}<span class="blank"></span>{/if}
          <span class="label ellipsis">{item.label}</span>
          {#if item.submenu}<Icon name="forward" size={14} />{/if}
        </button>
          {#if item.submenu && open === i}
            <div class="menu sub" class:left={subLeft} class:up={subUp} role="menu" tabindex="-1" onpointerenter={() => clearTimeout(closeTimer)}>
              {#each item.submenu as s}
                {#if s.separator}
                  <div class="sep"></div>
                {:else}
                  <button role="menuitem" disabled={s.disabled} onclick={(e) => { e.stopPropagation(); run(s); }}>
                    {#if s.icon}<Icon name={s.icon} size={16} />{:else}<span class="blank"></span>{/if}
                    <span class="label ellipsis">{s.label}</span>
                  </button>
                {/if}
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 90;
  }
  .menu {
    position: fixed;
    z-index: 100;
    min-width: 220px;
    max-width: 300px;
    padding: 4px;
    background: var(--bg-2);
    border: 1px solid var(--sep);
    border-radius: var(--radius-m);
    box-shadow: var(--shadow);
    animation: pop 140ms var(--ease-out);
    transform-origin: top left;
  }
  .rise {
    transform-origin: bottom left;
  }
  .sub {
    position: absolute;
    left: calc(100% - 4px);
    top: -5px;
    max-height: 60vh;
    overflow-y: auto;
  }
  .sub.up {
    top: auto;
    bottom: -5px;
  }
  .sub.left {
    left: auto;
    right: calc(100% - 4px);
  }
  .item {
    position: relative;
  }
  button {
    position: relative;
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius-s);
    color: var(--text-1);
    text-align: left;
  }
  button:hover,
  button:focus-visible {
    background: var(--hover);
    outline: none;
  }
  button:disabled {
    opacity: 0.4;
  }
  .label {
    flex: 1;
  }
  .blank {
    width: 16px;
  }
  .danger {
    color: #ff6b6b;
  }
  .sep {
    height: 1px;
    margin: 4px 6px;
    background: var(--sep);
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: scale(0.97);
    }
  }
</style>
