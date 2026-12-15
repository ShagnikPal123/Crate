<script lang="ts">
  import { store } from "../lib/state.svelte";
  import { quality } from "../lib/format";
  import Cover from "../components/Cover.svelte";
  import Visualizer from "../components/Visualizer.svelte";
  import RightPanel from "../components/RightPanel.svelte";
  import Icon from "../components/Icon.svelte";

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
        <button role="tab" aria-selected={store.stage === "lyrics"} class:on={store.stage === "lyrics"} onclick={() => (store.stage = "lyrics")}><Icon name="lyrics" size={16} /> Lyrics</button>
        <button role="tab" aria-selected={store.stage === "bars"} class:on={store.stage === "bars"} onclick={() => (store.stage = "bars")}><Icon name="eq" size={16} /> Spectrum</button>
        <button role="tab" aria-selected={store.stage === "wave"} class:on={store.stage === "wave"} onclick={() => (store.stage = "wave")}><Icon name="wave" size={16} /> Waveform</button>
      </div>
      <div class="stage">
        {#if store.stage === "lyrics"}
          <RightPanel big />
        {:else}
          {#key store.stage}<Visualizer mode={store.stage} />{/key}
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
    /* Exactly as tall as the space it has, so it never scrolls unless the window is tiny. */
    height: 100%;
    min-height: 340px;
    display: grid;
    grid-template-columns: minmax(0, 0.9fr) minmax(0, 1.1fr);
    grid-template-rows: minmax(0, 1fr);
    gap: clamp(20px, 4cqw, 48px);
    padding: clamp(16px, 5cqh, 48px) clamp(18px, 4cqw, 48px) clamp(14px, 4cqh, 32px);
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
    gap: clamp(14px, 3cqh, 28px);
    min-width: 0;
    min-height: 0;
  }
  .art {
    /* Leaves room below for the title, artist, album and quality. */
    width: min(100%, 440px, max(96px, 100cqh - 250px));
    flex-shrink: 0;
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
    font-size: clamp(22px, 3.6cqw, 34px);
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
  /* Too narrow for two columns: the song becomes a strip along the top. */
  @container page (max-width: 680px) {
    .np {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr);
      gap: clamp(12px, 3cqh, 22px);
    }
    .left {
      flex-direction: row;
      align-items: center;
      justify-content: flex-start;
      gap: 18px;
    }
    .art {
      width: clamp(72px, 20cqh, 150px);
    }
    .meta {
      flex: 1;
    }
    h1 {
      font-size: 22px;
    }
    .artist {
      font-size: 15px;
    }
    .q {
      margin-top: 6px;
    }
    .seg {
      margin-bottom: 10px;
    }
  }
</style>
