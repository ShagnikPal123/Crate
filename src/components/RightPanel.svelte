<script lang="ts">
  import { api, type Lyrics } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import { openMenu, trackMenu } from "../lib/menus";
  import { time } from "../lib/format";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";

  let { big = false }: { big?: boolean } = $props();

  // ---------- lyrics ----------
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

  // ---------- queue ----------
  const cur = $derived(store.current);
  const userItems = $derived(store.queue.upcoming.map((u, i) => ({ ...u, i })).filter((u) => u.fromUser));
  const ctxItems = $derived(store.queue.upcoming.map((u, i) => ({ ...u, i })).filter((u) => !u.fromUser));
</script>

{#snippet words(text: string)}
  {@const meaning = placing === "off" ? undefined : meanings[text.trim()]}
  {#if !meaning}{text || "♪"}
  {:else if placing === "beside"}{text} <span class="meaning">({meaning})</span>
  {:else if placing === "first"}{meaning} <span class="meaning">({text})</span>
  {:else}{text}<span class="meaning under">{meaning}</span>{/if}
{/snippet}

{#snippet qrow(id: number, index: number)}
  {@const t = store.byId.get(id)}
  {#if t}
    <div
      class="qrow"
      role="button"
      tabindex="0"
      ondblclick={() => api.jumpQueue(index)}
      onkeydown={(e) => e.key === "Enter" && api.jumpQueue(index)}
      oncontextmenu={(e) =>
        openMenu(e, [
          { label: "Play now", icon: "play", action: () => api.jumpQueue(index) },
          { label: "Remove from queue", icon: "trash", action: () => api.removeFromQueue(index) },
          { separator: true },
          ...trackMenu([t]).slice(2),
        ])}
    >
      <div class="qart"><Cover hash={t.art} small label={t.album || t.title} /></div>
      <div class="qmeta">
        <div class="qname ellipsis">{t.title}</div>
        <div class="qsub ellipsis">{t.artist || "Unknown artist"}</div>
      </div>
      <button class="icon-btn qrm" aria-label="Remove {t.title} from queue" onclick={() => api.removeFromQueue(index)}><Icon name="close" size={14} /></button>
    </div>
  {/if}
{/snippet}

<aside class="panel" class:big aria-label={store.panel === "lyrics" || big ? "Lyrics" : "Queue"}>
  {#if !big}
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={store.panel === "queue"} class:on={store.panel === "queue"} onclick={() => (store.panel = "queue")}>Queue</button>
      <button role="tab" aria-selected={store.panel === "lyrics"} class:on={store.panel === "lyrics"} onclick={() => (store.panel = "lyrics")}>Lyrics</button>
      <span class="spacer"></span>
      <button class="icon-btn" aria-label="Close panel" onclick={() => (store.panel = null)}><Icon name="close" size={16} /></button>
    </div>
  {/if}

  {#if store.panel === "queue" && !big}
    <div class="scroll">
      {#if cur}
        <h3>Now playing</h3>
        <div class="qrow now">
          <div class="qart"><Cover hash={cur.art} small label={cur.album || cur.title} /></div>
          <div class="qmeta">
            <div class="qname ellipsis accent">{cur.title}</div>
            <div class="qsub ellipsis">{cur.artist || "Unknown artist"}</div>
          </div>
        </div>
      {/if}
      {#if userItems.length}
        <h3>Next in queue</h3>
        {#each userItems as u (u.i + ":" + u.id)}{@render qrow(u.id, u.i)}{/each}
      {/if}
      {#if ctxItems.length}
        <h3>Next from: {store.queue.contextName || "your library"}</h3>
        {#each ctxItems as u (u.i + ":" + u.id)}{@render qrow(u.id, u.i)}{/each}
      {/if}
      {#if !cur && !store.queue.upcoming.length}
        <p class="empty">Your queue is empty. Right-click any song and choose <b>Add to queue</b>.</p>
      {/if}
    </div>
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
  .scroll {
    flex: 1;
    overflow-y: auto;
    padding: 0 8px 12px;
  }
  h3 {
    font-size: 14px;
    margin: 14px 8px 6px;
    font-family: var(--font);
    letter-spacing: 0;
  }
  .qrow {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--radius-s);
  }
  .qrow:hover {
    background: var(--hover);
  }
  .qart {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
  }
  .qmeta {
    flex: 1;
    min-width: 0;
  }
  .qname {
    font-size: 13px;
  }
  .accent {
    color: var(--accent);
  }
  .qsub {
    font-size: 12px;
    color: var(--text-2);
  }
  .qrm {
    opacity: 0;
    width: 26px;
    height: 26px;
  }
  .qrow:hover .qrm,
  .qrm:focus-visible {
    opacity: 1;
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
