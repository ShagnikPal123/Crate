<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api } from "./lib/api";
  import { animationsOn, store } from "./lib/state.svelte";
  import Titlebar from "./components/Titlebar.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import PlayerBar from "./components/PlayerBar.svelte";
  import RightPanel from "./components/RightPanel.svelte";
  import Equalizer from "./components/Equalizer.svelte";
  import Menu from "./components/Menu.svelte";
  import Toasts from "./components/Toasts.svelte";
  import Dialog from "./components/Dialog.svelte";
  import Icon from "./components/Icon.svelte";
  import Home from "./views/Home.svelte";
  import Search from "./views/Search.svelte";
  import Songs from "./views/Songs.svelte";
  import Liked from "./views/Liked.svelte";
  import Grid from "./views/Grid.svelte";
  import Album from "./views/Album.svelte";
  import Artist from "./views/Artist.svelte";
  import Playlist from "./views/Playlist.svelte";
  import Mix from "./views/Mix.svelte";
  import Genre from "./views/Genre.svelte";
  import Settings from "./views/Settings.svelte";
  import NowPlaying from "./views/NowPlaying.svelte";
  import Mini from "./views/Mini.svelte";

  const isMini = location.hash === "#/mini" || (window as unknown as { __CRATE_MINI__?: boolean }).__CRATE_MINI__ === true;
  let titlebar = $state<Titlebar>();

  // Drive the shared clock for smooth progress and lyric sync.
  $effect(() => {
    let raf = 0;
    const tick = () => {
      store.now = performance.now();
      raf = requestAnimationFrame(tick);
    };
    if (store.player.playing) raf = requestAnimationFrame(tick);
    else store.now = performance.now();
    return () => cancelAnimationFrame(raf);
  });

  // Drag and drop folders or files from Explorer.
  $effect(() => {
    if (isMini) return;
    let un: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent(async (e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") store.dragOver = true;
        else if (p.type === "leave") store.dragOver = false;
        else if (p.type === "drop") {
          store.dragOver = false;
          if (!p.paths.length) return;
          try {
            const n = await api.importPaths(p.paths);
            store.toast(n > 0 ? `Adding ${n === 1 ? "1 item" : `${n} items`} to your library…` : "No music found in what you dropped");
            store.folders = await api.folders();
          } catch (err) {
            store.toast(String(err), "error");
          }
        }
      })
      .then((f) => (un = f));
    return () => un?.();
  });

  function typing(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    return el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName);
  }

  function onKey(e: KeyboardEvent) {
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key;
    if (ctrl && (k === "k" || k === "K" || k === "f" || k === "F")) {
      e.preventDefault();
      titlebar?.focusSearch();
      return;
    }
    if (e.altKey && k === "ArrowLeft") return void (e.preventDefault(), store.goBack());
    if (e.altKey && k === "ArrowRight") return void (e.preventDefault(), store.goForward());
    if (typing(e)) return;
    if (k === " " && !(e.target as HTMLElement).closest("button,[role=button],[role=slider]")) {
      e.preventDefault();
      api.toggle();
    } else if (ctrl && k === "ArrowRight") {
      e.preventDefault();
      api.next();
    } else if (ctrl && k === "ArrowLeft") {
      e.preventDefault();
      api.previous();
    } else if (e.shiftKey && (k === "ArrowRight" || k === "ArrowLeft")) {
      e.preventDefault();
      const p = Math.max(0, store.livePos + (k === "ArrowRight" ? 5 : -5));
      store.player.position = p;
      store.positionAt = performance.now();
      api.seek(p);
    } else if (ctrl && (k === "ArrowUp" || k === "ArrowDown")) {
      e.preventDefault();
      const v = Math.min(1, Math.max(0, store.player.volume + (k === "ArrowUp" ? 0.05 : -0.05)));
      store.player.volume = v;
      api.setVolume(v);
    } else if (ctrl && (k === "l" || k === "L")) {
      e.preventDefault();
      const t = store.current;
      if (t) store.setLiked([t.id], !t.liked);
    } else if (ctrl && (k === "e" || k === "E")) {
      e.preventDefault();
      store.eqOpen = !store.eqOpen;
    } else if (ctrl && (k === "m" || k === "M")) {
      e.preventDefault();
      api.toggleMini();
    } else if (k === "Escape") {
      if (store.eqOpen) store.eqOpen = false;
      else if (store.route.name === "nowplaying") store.goBack();
    }
  }

  function onMouse(e: MouseEvent) {
    if (e.button === 3) store.goBack();
    if (e.button === 4) store.goForward();
  }

  // Scroll bars stay hidden and only show while you scroll. This listens to the wheel rather
  // than to scrolling, because the lyrics scroll on their own.
  const scrolling = new Map<Element, ReturnType<typeof setTimeout>>();
  function onWheel(e: WheelEvent) {
    let el = e.target instanceof Element ? e.target : null;
    while (el && !(el.scrollHeight > el.clientHeight && getComputedStyle(el).overflowY === "auto")) el = el.parentElement;
    if (!el) return;
    const bar = el;
    bar.classList.add("scrolling");
    clearTimeout(scrolling.get(bar));
    scrolling.set(bar, setTimeout(() => {
      bar.classList.remove("scrolling");
      scrolling.delete(bar);
    }, 900));
  }

  const r = $derived(store.route);

  // Each page fades and slides in from the side you are heading towards. Typing in search
  // changes the route but not the page, so it doesn't replay.
  let page = $state<HTMLDivElement>();
  const pageId = $derived.by(() => {
    const { q: _, ...rest } = r as { q?: string };
    return JSON.stringify(rest);
  });
  $effect(() => {
    pageId;
    if (!animationsOn()) return;
    page?.animate(
      [{ opacity: 0, transform: `translateX(${store.navDir * 22}px)` }, { opacity: 1, transform: "none" }],
      { duration: 280, easing: "cubic-bezier(0.22, 1, 0.36, 1)" },
    );
  });
  const tint = $derived(store.current?.color ?? null);
</script>

<svelte:window onkeydown={onKey} onmouseup={onMouse} />
<svelte:document onwheel={onWheel} oncontextmenu={(e) => { if (!(e.target as HTMLElement).closest("input,textarea")) e.preventDefault(); }} />

{#if isMini}
  <Mini />
{:else}
  <div class="shell" class:with-panel={store.panel} style:--tint={tint ?? "transparent"}>
    <div class="titlebar-area"><Titlebar bind:this={titlebar} /></div>
    <Sidebar />
    <main id="main-scroll" class="main" class:np={r.name === "nowplaying"} aria-live="off">
      <div class="page" bind:this={page}>
      {#if r.name === "home"}<Home />
      {:else if r.name === "search"}<Search q={r.q ?? ""} />
      {:else if r.name === "songs"}<Songs />
      {:else if r.name === "liked"}<Liked />
      {:else if r.name === "albums"}<Grid kind="albums" />
      {:else if r.name === "artists"}<Grid kind="artists" />
      {:else if r.name === "album"}{#key r.key}<Album key={r.key} />{/key}
      {:else if r.name === "artist"}{#key r.key}<Artist key={r.key} />{/key}
      {:else if r.name === "playlist"}{#key r.id}<Playlist id={r.id} />{/key}
      {:else if r.name === "mix"}{#key r.title}<Mix title={r.title} subtitle={r.subtitle} ids={r.ids} art={r.art} color={r.color} />{/key}
      {:else if r.name === "genre"}{#key r.genre}<Genre genre={r.genre} />{/key}
      {:else if r.name === "settings"}<Settings />
      {:else if r.name === "nowplaying"}<NowPlaying />
      {/if}
      </div>
    </main>
    {#if store.panel}<RightPanel />{/if}
    <div class="player-area"><PlayerBar /></div>
  </div>

  {#if store.dragOver && store.tracks.length > 0}
    <div class="drop-overlay" aria-hidden="true">
      <div class="drop-card">
        <Icon name="drop" size={36} />
        <div class="dt">Drop to add to your library</div>
        <div class="ds">Folders and audio files are scanned in place. Nothing is copied or moved.</div>
      </div>
    </div>
  {/if}

  <Equalizer />
  <Dialog />
{/if}
<Menu />
<!-- Too big for the mini window, where the buttons themselves show what changed. -->
{#if !isMini}<Toasts />{/if}

<style>
  .shell {
    height: 100vh;
    display: grid;
    --side: clamp(216px, 22vw, 300px);
    grid-template-columns: var(--side) minmax(0, 1fr);
    grid-template-rows: 56px 1fr 76px;
    grid-template-areas:
      "title title"
      "side main"
      "player player";
    gap: 8px;
    padding: 0 8px 8px;
    background: var(--bg-0);
    overflow: hidden;
  }
  .shell.with-panel {
    grid-template-columns: var(--side) minmax(0, 1fr) clamp(250px, 24vw, 340px);
    grid-template-areas:
      "title title title"
      "side main panel"
      "player player player";
  }
  .titlebar-area {
    grid-area: title;
    margin: 0 -8px;
  }
  .shell > :global(.sidebar) {
    grid-area: side;
  }
  .shell > :global(.panel) {
    grid-area: panel;
  }
  .player-area {
    grid-area: player;
    position: relative;
  }
  .player-area::before {
    /* Artwork glow behind the frosted bar, so the glass has something to refract. */
    content: "";
    position: absolute;
    inset: 10px 25% -20px 0;
    background: radial-gradient(60% 120% at 10% 50%, color-mix(in srgb, var(--tint) 55%, transparent), transparent 70%);
    filter: blur(24px);
    pointer-events: none;
    transition: background 800ms;
  }
  .main {
    grid-area: main;
    position: relative;
    /* Pages size themselves to this space (@container page), not to the window, so they
       still fit when the queue or lyrics panel is open. */
    container: page / size;
    background: var(--bg-1);
    border-radius: var(--radius-l);
    overflow-y: auto;
    overflow-x: hidden;
    min-width: 0;
    scroll-behavior: auto;
  }
  .page {
    height: 100%;
  }
  .drop-overlay {
    position: fixed;
    inset: 0;
    z-index: 90;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--bg-0) 70%, transparent);
    backdrop-filter: blur(6px);
    animation: fade 150ms var(--ease-out);
  }
  .drop-card {
    text-align: center;
    padding: 40px 56px;
    border-radius: 22px;
    border: 2px dashed var(--accent);
    background: var(--bg-2);
    color: var(--accent);
    box-shadow: var(--shadow);
  }
  .dt {
    margin-top: 12px;
    font-size: 20px;
    font-weight: 800;
    color: var(--text-1);
  }
  .ds {
    margin-top: 6px;
    font-size: 13px;
    color: var(--text-2);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
