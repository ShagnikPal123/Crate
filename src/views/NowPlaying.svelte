<script lang="ts">
  import { store } from "../lib/state.svelte";
  import { quality } from "../lib/format";
  import Cover from "../components/Cover.svelte";
  import Visualizer from "../components/Visualizer.svelte";
  import RightPanel from "../components/RightPanel.svelte";
  import Icon from "../components/Icon.svelte";

  let mode = $state<"lyrics" | "bars" | "wave">("lyrics");
  const t = $derived(store.current);
</script>

<div class="np" style:--tint={t?.color ?? "#3a3a44"}>
  <div class="bg" aria-hidden="true"></div>
  {#if t}
    <div class="left">
      <div class="art" class:playing={store.player.playing}><Cover hash={t.art} label={t.album || t.title} radius="14px" /></div>
      <div class="meta">
        <h1 class="ellipsis">{t.title}</h1>
        <button class="link artist" onclick={() => store.goArtist(t.artist)}>{t.artist || "Unknown artist"}</button>
        {#if t.album}<button class="link album" onclick={() => store.goAlbum(t)}>{t.album}{t.year ? ` • ${t.year}` : ""}</button>{/if}
        <div class="q">{quality(t)}</div>
      </div>
    </div>
    <div class="right">
      <div class="seg" role="tablist" aria-label="View">
        <button role="tab" aria-selected={mode === "lyrics"} class:on={mode === "lyrics"} onclick={() => (mode = "lyrics")}><Icon name="lyrics" size={16} /> Lyrics</button>
        <button role="tab" aria-selected={mode === "bars"} class:on={mode === "bars"} onclick={() => (mode = "bars")}><Icon name="eq" size={16} /> Spectrum</button>
        <button role="tab" aria-selected={mode === "wave"} class:on={mode === "wave"} onclick={() => (mode = "wave")}><Icon name="wave" size={16} /> Waveform</button>
      </div>
      <div class="stage" style:--viz={t.color ?? "#ff7a5c"}>
        {#if mode === "lyrics"}
          <RightPanel big />
        {:else}
          {#key mode}<Visualizer mode={mode} />{/key}
        {/if}
      </div>
    </div>
  {:else}
    <div class="empty-state"><h2>Nothing playing</h2><p>Pick a song from your library to get started.</p></div>
  {/if}
</div>

<style>
  .np {
    position: relative;
    min-height: 100%;
    display: grid;
    grid-template-columns: minmax(280px, 0.9fr) 1.1fr;
    gap: 48px;
    padding: 48px 48px 32px;
    isolation: isolate;
    overflow: hidden;
  }
  .bg {
    position: absolute;
    inset: 0;
    z-index: -1;
    background:
      radial-gradient(120% 80% at 10% 10%, color-mix(in srgb, var(--tint) 70%, transparent), transparent 60%),
      radial-gradient(90% 70% at 100% 100%, color-mix(in srgb, var(--tint) 35%, transparent), transparent 70%),
      var(--bg-1);
    transition: background 900ms;
  }
  .left {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 28px;
    min-width: 0;
  }
  .art {
    width: min(100%, 440px);
    border-radius: 14px;
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5);
    transform: scale(0.94);
    transition: transform 600ms var(--ease-spring);
  }
  .art.playing {
    transform: scale(1);
  }
  .meta {
    min-width: 0;
  }
  h1 {
    font-size: 34px;
    font-weight: 800;
    letter-spacing: -0.025em;
    margin-bottom: 6px;
  }
  .artist {
    display: block;
    font-size: 18px;
    font-weight: 600;
    color: var(--text-1);
  }
  .album {
    display: block;
    margin-top: 2px;
    color: var(--text-2);
    font-size: 14px;
  }
  .q {
    margin-top: 12px;
    font-size: 12px;
    color: var(--text-2);
  }
  .right {
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
    height: calc(100vh - 56px - 76px - 16px - 80px);
  }
  .seg {
    align-self: flex-start;
    display: inline-flex;
    padding: 3px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text-1) 8%, transparent);
    margin-bottom: 16px;
  }
  .seg button {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 6px 14px;
    border-radius: 999px;
    color: var(--text-2);
    font-weight: 600;
    font-size: 13px;
  }
  .seg button.on {
    background: var(--text-1);
    color: var(--bg-1);
  }
  .stage {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .stage :global(.panel) {
    flex: 1;
  }
  @media (max-width: 1100px) {
    .np {
      grid-template-columns: 1fr;
      gap: 24px;
      padding: 32px;
    }
    .art {
      width: 240px;
    }
    .right {
      height: 420px;
    }
  }
</style>
