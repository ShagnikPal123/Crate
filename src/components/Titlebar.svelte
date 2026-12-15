<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import { addFolder } from "../lib/actions";
  import { openMenu } from "../lib/menus";
  import Icon from "./Icon.svelte";

  const win = getCurrentWindow();
  let query = $state("");
  let input = $state<HTMLInputElement>();

  $effect(() => {
    if (store.route.name !== "search") query = "";
  });

  export function focusSearch() {
    input?.focus();
    input?.select();
  }

  function onInput() {
    if (store.route.name === "search") store.route = { name: "search", q: query };
    else store.go({ name: "search", q: query });
  }

  function appMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    openMenu(
      { clientX: r.left, clientY: r.bottom + 6, preventDefault() {}, stopPropagation() {} } as MouseEvent,
      [
        { label: "Add music folder…", icon: "folder", action: addFolder },
        { label: "Create playlist", icon: "plus", action: () => store.newPlaylist() },
        { label: "Rescan library", icon: "sort", action: () => { api.rescan(); store.toast("Rescanning your music…"); } },
        { separator: true },
        { label: "Mini player", icon: "mini", action: () => api.toggleMini() },
        { label: "Equalizer", icon: "eq", action: () => (store.eqOpen = true) },
        { label: "Settings", icon: "settings", action: () => store.go({ name: "settings" }) },
        { separator: true },
        { label: "Quit Crate", icon: "close", action: () => api.quit() },
      ],
    );
  }
</script>

<div class="titlebar" data-tauri-drag-region>
  <div class="left" data-tauri-drag-region>
    <button class="icon-btn" aria-label="Crate menu" title="Menu" onclick={appMenu}><Icon name="more" size={20} /></button>
    <button class="icon-btn nudge-left" aria-label="Back" title="Back (Alt+←)" disabled={!store.canBack} onclick={() => store.goBack()}><Icon name="back" size={18} /></button>
    <button class="icon-btn nudge-right" aria-label="Forward" title="Forward (Alt+→)" disabled={!store.canForward} onclick={() => store.goForward()}><Icon name="forward" size={18} /></button>
  </div>

  <div class="center" data-tauri-drag-region>
    <button class="home" class:on={store.route.name === "home"} aria-label="Home" title="Home" onclick={() => store.go({ name: "home" })}>
      <Icon name={store.route.name === "home" ? "home-fill" : "home"} size={20} />
    </button>
    <label class="search" class:on={store.route.name === "search"}>
      <Icon name="search" size={18} />
      <input
        bind:this={input}
        bind:value={query}
        oninput={onInput}
        onfocus={() => store.route.name !== "search" && store.go({ name: "search", q: query })}
        placeholder="What do you want to play?"
        aria-label="Search your library"
        spellcheck="false"
      />
      <kbd>Ctrl K</kbd>
    </label>
  </div>

  <div class="right" data-tauri-drag-region>
    <button class="icon-btn gear" class:on={store.route.name === "settings"} aria-label="Settings" title="Settings" onclick={() => store.go({ name: "settings" })}><Icon name="settings" size={18} /></button>
    <div class="win">
      <button aria-label="Minimize" onclick={() => win.minimize()}><Icon name="minimize" size={16} /></button>
      <button aria-label="Maximize" onclick={() => win.toggleMaximize()}><Icon name="maximize" size={14} /></button>
      <button class="close" aria-label="Close" onclick={() => win.close()}><Icon name="close" size={16} /></button>
    </div>
  </div>
</div>

<style>
  .gear :global(svg),
  .nudge-left :global(svg),
  .nudge-right :global(svg) {
    transition: transform 500ms var(--ease-out);
  }
  /* The gear leans in on hover, turns as Settings opens and turns back when you leave. */
  .gear:hover :global(svg) {
    transform: rotate(60deg);
  }
  .gear.on :global(svg) {
    transform: rotate(180deg);
  }
  .gear.on:hover :global(svg) {
    transform: rotate(240deg);
  }
  .nudge-left:hover :global(svg) {
    transform: translateX(-2px);
  }
  .nudge-right:hover :global(svg) {
    transform: translateX(2px);
  }
  .titlebar {
    height: 56px;
    display: grid;
    grid-template-columns: 1fr minmax(320px, 520px) 1fr;
    align-items: center;
    gap: 12px;
    padding-left: 8px;
  }
  .left,
  .right {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .right {
    justify-content: flex-end;
    height: 100%;
  }
  .center {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .home {
    flex-shrink: 0;
    width: 46px;
    height: 46px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--bg-2);
    color: var(--text-2);
    transition: color var(--dur-fast), transform var(--dur-fast);
  }
  .home:hover {
    color: var(--text-1);
    transform: scale(1.04);
  }
  .home.on {
    color: var(--text-1);
  }
  .search {
    flex: 1;
    height: 46px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px;
    border-radius: 999px;
    background: var(--bg-2);
    color: var(--text-2);
    border: 1px solid transparent;
    transition: border-color var(--dur-fast), background var(--dur-fast);
  }
  .search:hover {
    background: var(--bg-3);
  }
  .search:focus-within {
    border-color: var(--text-1);
    color: var(--text-1);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: none;
    font-size: 14px;
  }
  .search input::placeholder {
    color: var(--text-2);
  }
  kbd {
    font: 11px var(--font);
    color: var(--text-3);
    border: 1px solid var(--sep);
    border-radius: 4px;
    padding: 1px 5px;
  }
  .win {
    display: flex;
    height: 100%;
    margin-left: 8px;
  }
  .win button {
    width: 46px;
    height: 100%;
    display: grid;
    place-items: center;
    color: var(--text-2);
  }
  .win button:hover {
    background: var(--hover);
    color: var(--text-1);
  }
  .win .close:hover {
    background: #c42b1c;
    color: #fff;
  }
</style>
