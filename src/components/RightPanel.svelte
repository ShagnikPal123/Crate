<script lang="ts">
  import { api, type Lyrics } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import { time } from "../lib/format";
  import QueueList from "./QueueList.svelte";
  import Icon from "./Icon.svelte";

  let { big = false }: { big?: boolean } = $props();

  let lyrics = $state<Lyrics | null>(null);
  let loadingFor = $state<number | null>(null);
  let meanings = $state<Record<string, string>>({});
  const placing = $derived(store.settings.lyrics_translation ?? "below");
  let lyricsEl = $state<HTMLDivElement>();
  let userScrolledAt = 0;

  $effect(() => {
    const id = store.player.trackId;
    if (id == null || (store.panel !== "lyrics" && !big)) return;
    if (loadingFor === id) return;
    loadingFor = id;
    lyrics = null;
    meanings = {};
    api.lyrics(id).then((l) => {
      if (store.player.trackId === id) lyrics = l;
    });
  });

  let meaningsFor: Lyrics | null = null;
  $effect(() => {
    const id = store.player.trackId;
    if (id == null || !lyrics || placing === "off" || meaningsFor === lyrics) return;
    meaningsFor = lyrics;
    api.translation(id).then((m) => {
      if (store.player.trackId === id) meanings = m;
    }, () => {});
  });

  const activeLine = $derived.by(() => {
    const lines = lyrics?.synced;
    if (!lines?.length) return -1;
    const p = store.livePos + 0.15;
    let lo = 0,
      hi = lines.length - 1,
      ans = -1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (lines[mid].time <= p) {
        ans = mid;
        lo = mid + 1;
      } else hi = mid - 1;
    }
    return ans;
  });

  $effect(() => {
    const i = activeLine;
    if (i < 0 || !lyricsEl || performance.now() - userScrolledAt < 3000) return;
    const el = lyricsEl.querySelector<HTMLElement>(`[data-line="${i}"]`);
    if (!el) return;
    const target = el.offsetTop - lyricsEl.clientHeight * 0.38;
    lyricsEl.scrollTo({ top: target, behavior: "smooth" });
  });

  const cur = $derived(store.current);
</script>

{#snippet words(text: string)}
  {@const meaning = placing === "off" ? undefined : meanings[text.trim()]}
  {#if !meaning}{text || "♪"}
  {:else if placing === "beside"}{text} <span class="meaning">({meaning})</span>
  {:else if placing === "first"}{meaning} <span class="meaning">({text})</span>
  {:else}{text}<span class="meaning under">{meaning}</span>{/if}
{/snippet}

<aside class="panel" class:big aria-label={store.panel === "lyrics" || big ? "Lyrics" : "Queue"}>
  {#if !big}
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={store.panel === "queue"} class:on={store.panel === "queue"} onclick={() => (store.panel = "queue")}>Queue</button>
      <!-- On Now Playing the page itself has the lyrics. -->
      {#if store.route.name !== "nowplaying"}
        <button role="tab" aria-selected={store.panel === "lyrics"} class:on={store.panel === "lyrics"} onclick={() => (store.panel = "lyrics")}>Lyrics</button>
      {/if}
      <span class="spacer"></span>
      <button class="icon-btn" aria-label="Close panel" onclick={() => (store.panel = null)}><Icon name="close" size={16} /></button>
    </div>
  {/if}

  {#if store.panel === "queue" && !big}
    <QueueList />
  {:else}
    <div
      class="lyrics"
      class:big
      bind:this={lyricsEl}
      onwheel={() => (userScrolledAt = performance.now())}
      style:--tint={cur?.color ?? "var(--coral)"}
    >
      {#if !cur}
        <p class="empty">Play something to see its lyrics.</p>
      {:else if !lyrics}
        <p class="empty">Looking for lyrics…</p>
      {:else if lyrics.synced}
        <div class="pad"></div>
        {#each lyrics.synced as line, i}
          <button
            class="line"
            class:active={i === activeLine}
            class:past={i < activeLine}
            data-line={i}
            onclick={() => { api.seek(line.time); store.player.position = line.time; store.positionAt = performance.now(); userScrolledAt = 0; }}
            title={time(line.time)}
          >
            {@render words(line.text)}
          </button>
        {/each}
        <div class="pad"></div>
      {:else if lyrics.plain}
        <div class="plain">{#each lyrics.plain.split("\n") as line}<div>{#if line.trim()}{@render words(line)}{:else}&nbsp;{/if}</div>{/each}</div>
      {:else if lyrics.source === "instrumental"}
        <p class="empty">♪ Instrumental</p>
      {:else}
        <p class="empty">
          No lyrics found for this song.<br />
          <span class="hint">Put a <code>.lrc</code> file with the same name next to the song to add your own.</span>
        </p>
      {/if}
      {#if lyrics?.source && lyrics.source !== "instrumental"}
        <p class="source">Lyrics from {lyrics.source === "lrclib" ? "LRCLIB" : lyrics.source === "file" ? "a .lrc file" : "the song file"}{Object.keys(meanings).length && placing !== "off" ? ". Translated by MyMemory, so some lines may be off." : ""}</p>
      {/if}
    </div>
  {/if}
</aside>

<style>
  .panel {
    background: var(--bg-1);
    border-radius: var(--radius-l);
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
    animation: panel-in 260ms var(--ease-out);
  }
  @keyframes panel-in {
    from {
      opacity: 0;
      transform: translateX(24px);
    }
  }
  .panel.big {
    background: none;
    animation: none;
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 10px 10px 6px 12px;
  }
  .tabs > button[role="tab"] {
    padding: 6px 10px;
    border-radius: 999px;
    font-weight: 700;
    color: var(--text-2);
  }
  .tabs > button.on {
    color: var(--text-1);
    background: var(--active);
  }
  .spacer {
    flex: 1;
  }
  .empty {
    color: var(--text-2);
    padding: 24px 12px;
    line-height: 1.6;
  }
  .hint {
    font-size: 12px;
    color: var(--text-3);
  }
  .lyrics {
    flex: 1;
    overflow-y: auto;
    padding: 8px 18px 24px;
    scroll-behavior: smooth;
    background: linear-gradient(180deg, color-mix(in srgb, var(--tint) 22%, transparent), transparent 60%);
    mask-image: linear-gradient(180deg, transparent 0, #000 40px, #000 calc(100% - 40px), transparent);
  }
  .lyrics.big {
    background: none;
    padding: 0 8px;
  }
  .pad {
    height: 30%;
  }
  .line {
    display: block;
    width: 100%;
    text-align: left;
    font-family: var(--font-display);
    font-size: 20px;
    font-weight: 700;
    line-height: 1.3;
    letter-spacing: -0.01em;
    padding: 6px 0;
    color: var(--text-3);
    transition: color 300ms var(--ease-out), transform 300ms var(--ease-out);
    transform-origin: left center;
  }
  .big .line {
    font-size: clamp(20px, 3.8cqw, 30px);
    padding: 8px 0;
  }
  .meaning {
    font-size: 0.72em;
    font-weight: 500;
    letter-spacing: 0;
    opacity: 0.82;
  }
  .meaning.under {
    display: block;
    margin-top: 2px;
  }
  .line.past {
    color: color-mix(in srgb, var(--text-1) 55%, transparent);
  }
  .line.active {
    color: var(--text-1);
  }
  .line:hover {
    color: var(--text-1);
  }
  .plain {
    white-space: pre-wrap;
    font-size: 16px;
    line-height: 1.7;
    color: var(--text-1);
    padding: 12px 0;
    user-select: text;
  }
  .source {
    font-size: 11px;
    color: var(--text-3);
    margin-top: 16px;
  }
  code {
    background: var(--bg-3);
    padding: 1px 5px;
    border-radius: 4px;
  }
</style>
