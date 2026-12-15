<script lang="ts">
  import { api } from "../lib/api";
  import { REPEAT_LABEL, store } from "../lib/state.svelte";
  import { boostPicker, openMenu, openMenuAt, outputIcon, outputPicker, playlistPicker, speedPicker, trackMenu } from "../lib/menus";
  import { quality, time, isHiRes } from "../lib/format";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";
  import Slider from "./Slider.svelte";

  let seeking = $state<number | null>(null);
  let volPreview = $state<number | null>(null);

  const t = $derived(store.current);
  const duration = $derived(store.player.duration || t?.duration || 0);
  const pos = $derived(seeking ?? Math.min(duration, store.livePos));
  const volume = $derived(volPreview ?? store.player.volume);
  const volIcon = $derived(store.player.muted || volume === 0 ? "vol0" : volume < 0.5 ? "vol1" : "vol2");

  function commitSeek(v: number) {
    seeking = null;
    store.seek(v);
  }

  function wheelVolume(e: WheelEvent) {
    e.preventDefault();
    const v = Math.min(1, Math.max(0, store.player.volume + (e.deltaY < 0 ? 0.05 : -0.05)));
    store.player.volume = v;
    api.setVolume(v);
  }

  function togglePanel(p: "queue" | "lyrics") {
    store.panel = store.panel === p ? null : p;
  }
</script>

<footer class="bar" aria-label="Player">
  <div class="left">
    {#if t}
      <button class="art" aria-label="Open Now Playing" onclick={() => store.go({ name: "nowplaying" })}>
        <Cover hash={t.art} small label={t.album || t.title} />
      </button>
      <div class="meta" oncontextmenu={(e) => openMenu(e, trackMenu([t]))} role="group" aria-label="Current song">
        <button class="name ellipsis link" onclick={() => store.goAlbum(t)}>{t.title}</button>
        <button class="artist ellipsis link" onclick={() => store.goArtist(t.artist)}>{t.artist || "Unknown artist"}</button>
      </div>
      <button
        class="icon-btn like"
        class:on={t.liked}
        aria-pressed={t.liked}
        aria-label={t.liked ? "Remove from Liked Songs" : "Save to Liked Songs"}
        onclick={() => store.setLiked([t.id], !t.liked)}
      >
        <Icon name={t.liked ? "heart-fill" : "heart"} size={18} />
      </button>
      <button
        class="icon-btn"
        aria-label="Add to playlist"
        title="Add to playlist"
        onclick={(e) => openMenuAt(e.currentTarget, playlistPicker([t.id]))}
      >
        <Icon name="plus" size={18} />
      </button>
    {/if}
  </div>

  <div class="center">
    <div class="controls">
      <button class="icon-btn" class:on={store.player.shuffle} aria-pressed={store.player.shuffle} aria-label="Shuffle" title={store.player.shuffle ? "Shuffle is on" : "Shuffle is off"} onclick={() => store.toggleShuffle()}>
        <Icon name="shuffle" size={18} />
        {#if store.player.shuffle}<span class="dot"></span>{/if}
      </button>
      <button class="icon-btn" aria-label="Previous" title="Previous (Ctrl+←)" onclick={() => api.previous()}><Icon name="prev" size={18} /></button>
      <button class="play" aria-label={store.player.playing ? "Pause" : "Play"} title="Play/Pause (Space)" onclick={() => api.toggle()}>
        <Icon name={store.player.playing ? "pause" : "play"} size={18} />
      </button>
      <button class="icon-btn" aria-label="Next" title="Next (Ctrl+→)" onclick={() => api.next()}><Icon name="next" size={18} /></button>
      <button
        class="icon-btn"
        class:on={store.player.repeat !== "off"}
        aria-label={REPEAT_LABEL[store.player.repeat]}
        title={REPEAT_LABEL[store.player.repeat]}
        onclick={() => store.cycleRepeat()}
      >
        <Icon name={store.player.repeat === "one" ? "repeat-one" : "repeat"} size={18} />
        {#if store.player.repeat !== "off"}<span class="dot"></span>{/if}
      </button>
    </div>
    <div class="progress">
      <span class="time num">{time(pos)}</span>
      <Slider
        value={pos}
        max={duration || 1}
        label="Seek"
        format={time}
        onchange={(v) => (seeking = v)}
        oncommit={commitSeek}
      />
      <span class="time num">{time(duration)}</span>
    </div>
  </div>

  <div class="right">
    {#if t}
      <span class="quality" class:hires={isHiRes(t)} title={quality(t)}>{isHiRes(t) ? "Hi-Res" : t.format}</span>
    {/if}
    <button class="icon-btn" class:on={store.route.name === "nowplaying"} aria-label="Now Playing view" title="Now Playing" onclick={() => (store.route.name === "nowplaying" ? store.goBack() : store.go({ name: "nowplaying" }))}>
      <Icon name="wave" size={18} />
    </button>
    <button class="icon-btn" class:on={store.panel === "lyrics"} aria-pressed={store.panel === "lyrics"} aria-label="Lyrics" title="Lyrics" onclick={() => togglePanel("lyrics")}>
      <Icon name="lyrics" size={18} />
    </button>
    <button class="icon-btn" class:on={store.panel === "queue"} aria-pressed={store.panel === "queue"} aria-label="Queue" title="Queue" onclick={() => togglePanel("queue")}>
      <Icon name="queue" size={18} />
    </button>
    <button class="icon-btn" class:on={store.eqOpen} aria-label="Equalizer" title="Equalizer (Ctrl+E)" onclick={() => (store.eqOpen = !store.eqOpen)}>
      <Icon name="eq" size={18} />
    </button>
    <button
      class="icon-btn small-text"
      class:on={store.player.speed !== 1}
      aria-label="Playback speed: {store.player.speed}×"
      title="Playback speed"
      onclick={(e) => openMenuAt(e.currentTarget, speedPicker())}
    >
      {#if store.player.speed === 1}<Icon name="speed" size={18} />{:else}{store.player.speed}×{/if}
    </button>
    <!-- The list is refreshed as the pointer arrives, so it is current by the time of the click. -->
    <button
      class="icon-btn"
      aria-label="Audio output: {store.outputs.active ?? 'none'}"
      title="Playing on {store.outputs.active ?? 'no output'}"
      onpointerenter={() => store.loadOutputs()}
      onfocus={() => store.loadOutputs()}
      onclick={(e) => openMenuAt(e.currentTarget, outputPicker())}
    >
      <Icon name={outputIcon(store.outputs.active)} size={18} />
    </button>
    <div class="volume" onwheel={wheelVolume}>
      <button class="icon-btn" aria-label={store.player.muted ? "Unmute" : "Mute"} title="Mute" onclick={() => api.setMuted(!store.player.muted)}>
        <Icon name={volIcon} size={18} />
      </button>
      <div class="vol-slider">
        <Slider
          value={store.player.muted ? 0 : volume}
          max={1}
          label="Volume"
          format={(v) => `${Math.round(v * 100)}%`}
          onchange={(v) => { volPreview = v; api.setVolume(v); if (store.player.muted) api.setMuted(false); }}
          oncommit={(v) => { volPreview = null; store.player.volume = v; api.setVolume(v); }}
        />
      </div>
      <button
        class="icon-btn small-text"
        class:on={store.player.boost > 1}
        aria-label="Volume boost: {store.player.boost * 100}%"
        title="Volume boost"
        onclick={(e) => openMenuAt(e.currentTarget, boostPicker())}
      >
        {#if store.player.boost === 1}<Icon name="boost" size={17} />{:else}{store.player.boost * 100}%{/if}
      </button>
    </div>
    <button class="icon-btn" aria-label="Mini player" title="Mini player (Ctrl+M)" onclick={() => api.toggleMini()}>
      <Icon name="mini" size={18} />
    </button>
  </div>
</footer>

<style>
  .bar {
    position: relative;
    height: 76px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(230px, 1.35fr) minmax(auto, 1fr);
    align-items: center;
    gap: 16px;
    padding: 0 12px;
    border-radius: var(--radius-l);
    background: var(--glass);
    -webkit-backdrop-filter: blur(28px) saturate(1.5);
    backdrop-filter: blur(28px) saturate(1.5);
    border: 1px solid var(--glass-border);
  }
  .left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .art {
    width: 52px;
    height: 52px;
    border-radius: var(--radius-s);
    overflow: hidden;
    flex-shrink: 0;
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.35);
    transition: transform var(--dur) var(--ease-spring);
  }
  .art:hover {
    transform: scale(1.04);
  }
  .meta {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    min-width: 0;
  }
  .name {
    font-size: 14px;
    font-weight: 600;
    max-width: 100%;
    text-align: left;
  }
  .artist {
    font-size: 12px;
    color: var(--text-2);
    max-width: 100%;
    text-align: left;
  }
  .like.on {
    color: var(--accent);
  }
  .like.on :global(svg) {
    animation: pop 380ms var(--ease-spring);
  }
  @keyframes pop {
    from {
      transform: scale(0.6);
    }
  }
  .center {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .controls .icon-btn {
    position: relative;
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
  .play {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--text-1);
    color: var(--bg-1);
    transition: transform var(--dur-fast) var(--ease-spring);
  }
  .play:hover {
    transform: scale(1.07);
  }
  .play:active {
    transform: scale(0.95);
  }
  .progress {
    width: 100%;
    max-width: 640px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .time {
    font-size: 11px;
    color: var(--text-2);
    min-width: 40px;
    text-align: center;
  }
  .right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
  }
  .right .icon-btn,
  .left .icon-btn {
    flex-shrink: 0;
  }
  .small-text {
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .quality {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.04em;
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--text-2);
    border: 1px solid var(--sep);
    margin-right: 6px;
  }
  .quality.hires {
    color: #e8c46a;
    border-color: rgba(232, 196, 106, 0.4);
  }
  .volume {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .vol-slider {
    flex: 0 1 96px;
    width: 96px;
    min-width: 40px;
    display: flex;
  }
  /* Narrow windows: the buttons stay, the badge and then the slider give way. */
  @media (max-width: 1400px) {
    .quality {
      display: none;
    }
  }
  @media (max-width: 1160px) {
    .vol-slider {
      display: none;
    }
  }
</style>
