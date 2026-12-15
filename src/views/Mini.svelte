<script lang="ts">
  import { api, artUrl } from "../lib/api";
  import { REPEAT_LABEL, store } from "../lib/state.svelte";
  import { time } from "../lib/format";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import Slider from "../components/Slider.svelte";

  let seeking = $state<number | null>(null);
  const t = $derived(store.current);
  const duration = $derived(store.player.duration || t?.duration || 0);
  const pos = $derived(seeking ?? Math.min(duration, store.livePos));
</script>

<!-- The window has no frame: the empty parts move it. -->
<div class="mini" data-tauri-drag-region style:--tint={t?.color ?? "#ff7a5c"}>
  {#key t?.art}
    {#if t?.art}<img class="glow" src={artUrl(t.art, true)} alt="" draggable="false" />{/if}
  {/key}
  <button class="art" aria-label="Open Crate" title="Open Crate" onclick={() => api.toggleMini()}>
    <Cover hash={t?.art} label={t ? t.album || t.title : ""} radius="10px" />
  </button>
  <div class="side" data-tauri-drag-region>
    <div class="head" data-tauri-drag-region>
      <div class="meta" data-tauri-drag-region>
        <b class="ellipsis" data-tauri-drag-region>{t?.title ?? "Nothing playing"}</b>
        <span class="ellipsis" data-tauri-drag-region>{t ? t.artist || "Unknown artist" : "Pick a song in Crate"}</span>
      </div>
      {#if t}
        <button class="icon-btn" class:on={t.liked} aria-pressed={t.liked} aria-label={t.liked ? "Remove from Liked Songs" : "Save to Liked Songs"} onclick={() => store.setLiked([t.id], !t.liked)}>
          <Icon name={t.liked ? "heart-fill" : "heart"} size={16} />
        </button>
      {/if}
      <button class="icon-btn" aria-label="Back to full player" title="Back to full player" onclick={() => api.toggleMini()}><Icon name="expand" size={16} /></button>
    </div>
    <div class="controls" data-tauri-drag-region>
      <button class="icon-btn" class:on={store.player.shuffle} aria-pressed={store.player.shuffle} aria-label="Shuffle" title={store.player.shuffle ? "Shuffle is on" : "Shuffle is off"} onclick={() => store.toggleShuffle()}><Icon name="shuffle" size={16} /></button>
      <button class="icon-btn" aria-label="Previous" title="Previous" onclick={() => api.previous()}><Icon name="prev" size={18} /></button>
      <button class="play" aria-label={store.player.playing ? "Pause" : "Play"} onclick={() => api.toggle()}><Icon name={store.player.playing ? "pause" : "play"} size={18} /></button>
      <button class="icon-btn" aria-label="Next" title="Next" onclick={() => api.next()}><Icon name="next" size={18} /></button>
      <button class="icon-btn" class:on={store.player.repeat !== "off"} aria-label={REPEAT_LABEL[store.player.repeat]} title={REPEAT_LABEL[store.player.repeat]} onclick={() => store.cycleRepeat()}>
        <Icon name={store.player.repeat === "one" ? "repeat-one" : "repeat"} size={16} />
      </button>
    </div>
    <div class="progress" data-tauri-drag-region>
      <span class="num">{time(pos)}</span>
      <Slider value={pos} max={duration || 1} label="Seek" format={time} onchange={(v) => (seeking = v)} oncommit={(v) => { seeking = null; store.seek(v); }} />
      <span class="num">{time(duration)}</span>
    </div>
  </div>
</div>

<style>
  /* Always dark, with the song's own cover blurred behind it and its color on the controls. */
  .mini {
    --vivid: oklch(from var(--tint) 0.82 max(c, 0.09) h);
    --accent: var(--vivid);
    --text-1: #fff;
    --text-2: rgba(255, 255, 255, 0.8);
    --bg-3: rgba(255, 255, 255, 0.26);
    position: relative;
    height: 100vh;
    display: flex;
    gap: 14px;
    padding: 12px;
    overflow: hidden;
    color: var(--text-1);
    background: #101013;
  }
  .glow {
    position: absolute;
    inset: -40%;
    width: 180%;
    height: 180%;
    object-fit: cover;
    pointer-events: none;
    filter: blur(34px) saturate(1.9) brightness(0.8);
    animation: glow 500ms ease-out;
  }
  @keyframes glow {
    from {
      opacity: 0;
    }
  }
  .mini::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: 1;
    pointer-events: none;
    background: linear-gradient(100deg, rgba(8, 8, 10, 0.3), rgba(8, 8, 10, 0.6) 45%);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .art,
  .side {
    position: relative;
    z-index: 2;
  }
  .art {
    height: 100%;
    aspect-ratio: 1;
    flex: none;
    border-radius: 10px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
    transition: transform var(--dur) var(--ease-spring);
  }
  .art:hover {
    transform: scale(1.03);
  }
  .side {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .head {
    display: flex;
    align-items: flex-start;
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .meta b {
    font-size: 15px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .meta span {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    max-width: 230px;
  }
  .mini .icon-btn {
    width: 28px;
    height: 28px;
    color: var(--text-1);
  }
  .mini .icon-btn.on {
    color: var(--vivid);
  }
  .play {
    width: 36px;
    height: 36px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--vivid);
    color: #0c0c0e;
    transition: transform var(--dur-fast) var(--ease-spring);
  }
  .play:hover {
    transform: scale(1.07);
  }
  .play:active {
    transform: scale(0.95);
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--text-2);
  }
  .progress :global(.fill) {
    background: var(--vivid);
  }
</style>
