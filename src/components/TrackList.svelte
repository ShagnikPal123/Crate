<script lang="ts">
  import type { Track } from "../lib/api";
  import { api } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import { openMenu, openMenuAt, trackMenu } from "../lib/menus";
  import { ago, norm, time } from "../lib/format";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";

  type SortKey = "default" | "title" | "album" | "added" | "duration";

  let {
    tracks,
    contextName,
    showAlbum = true,
    showArt = true,
    showAdded = false,
    numbering = "index",
    sortable = false,
    playlistId,
    addedAt,
    filter = "",
  }: {
    tracks: Track[];
    contextName: string;
    showAlbum?: boolean;
    showArt?: boolean;
    showAdded?: boolean;
    numbering?: "index" | "trackNo";
    sortable?: boolean;
    playlistId?: number;
    addedAt?: (t: Track) => number | null;
    /** Only shows songs that match. Playing one still plays the whole list. */
    filter?: string;
  } = $props();

  const ROW = 56;
  const OVERSCAN = 8;

  let sort = $state<SortKey>("default");
  let desc = $state(false);
  let selected = $state(new Set<number>());
  let anchor = $state<number | null>(null);
  let listEl = $state<HTMLDivElement>();
  let range = $state({ start: 0, end: 40 });

  const sorted = $derived.by(() => {
    const indexed = tracks.map((t, i) => ({ t, i }));
    if (sort === "default") return desc ? indexed.reverse() : indexed;
    const cmp: Record<Exclude<SortKey, "default">, (a: Track, b: Track) => number> = {
      title: (a, b) => a.title.localeCompare(b.title),
      album: (a, b) => a.album.localeCompare(b.album) || (a.trackNo ?? 0) - (b.trackNo ?? 0),
      added: (a, b) => (addedAt?.(a) ?? a.addedAt) - (addedAt?.(b) ?? b.addedAt),
      duration: (a, b) => a.duration - b.duration,
    };
    const c = cmp[sort];
    return indexed.sort((a, b) => (desc ? -c(a.t, b.t) : c(a.t, b.t)));
  });

  const words = $derived(norm(filter).split(/\s+/).filter(Boolean));
  const matches = (t: Track) => {
    const all = norm(`${t.title} ${t.artist} ${t.album}`);
    return words.every((w) => all.includes(w));
  };
  const rows = $derived(words.length ? sorted.filter((r) => matches(r.t)) : sorted);

  // Drop optional columns when the list is narrow (e.g. with the side panel open) so the
  // duration and ⋯ button always stay visible.
  let width = $state(1200);
  const albumCol = $derived(showAlbum && width >= 620);
  const addedCol = $derived(showAdded && width >= 820);
  const tight = $derived(width < 480);
  const cols = $derived(
    [tight ? "24px" : "40px", "minmax(0, 4fr)", albumCol ? "minmax(0, 3fr)" : null, addedCol ? "minmax(0, 1.6fr)" : null, tight ? "136px" : "166px"]
      .filter(Boolean)
      .join(" "),
  );

  function measure() {
    const scroller = document.getElementById("main-scroll");
    if (!listEl || !scroller) return;
    const sr = scroller.getBoundingClientRect();
    const lr = listEl.getBoundingClientRect();
    const first = Math.floor((sr.top - lr.top) / ROW);
    const count = Math.ceil(sr.height / ROW);
    const start = Math.max(0, first - OVERSCAN);
    const end = Math.min(rows.length, Math.max(0, first) + count + OVERSCAN);
    if (start !== range.start || end !== range.end) range = { start, end };
  }

  $effect(() => {
    const scroller = document.getElementById("main-scroll");
    rows.length;
    measure();
    if (!scroller) return;
    const onScroll = () => requestAnimationFrame(measure);
    scroller.addEventListener("scroll", onScroll, { passive: true });
    const resized = new ResizeObserver(onScroll);
    resized.observe(scroller);
    return () => {
      scroller.removeEventListener("scroll", onScroll);
      resized.disconnect();
    };
  });

  // Clear selection when the list changes identity.
  $effect(() => {
    tracks;
    filter;
    selected = new Set();
  });

  function setSort(k: SortKey) {
    if (!sortable) return;
    if (sort === k) {
      if (desc) {
        sort = "default";
        desc = false;
      } else desc = true;
    } else {
      sort = k;
      desc = false;
    }
  }

  function play(pos: number) {
    store.playIds(sorted.map((r) => r.t.id), sorted.indexOf(rows[pos]), contextName);
  }

  function click(e: MouseEvent, pos: number) {
    if (e.shiftKey && anchor != null) {
      const [a, b] = [Math.min(anchor, pos), Math.max(anchor, pos)];
      const s = e.ctrlKey || e.metaKey ? new Set(selected) : new Set<number>();
      for (let i = a; i <= b; i++) s.add(i);
      selected = s;
    } else if (e.ctrlKey || e.metaKey) {
      const s = new Set(selected);
      s.has(pos) ? s.delete(pos) : s.add(pos);
      selected = s;
      anchor = pos;
    } else {
      selected = new Set([pos]);
      anchor = pos;
    }
  }

  function menuFor(pos: number) {
    if (!selected.has(pos)) {
      selected = new Set([pos]);
      anchor = pos;
    }
    const picked = [...selected].sort((a, b) => a - b).map((p) => rows[p]);
    return trackMenu(
      picked.map((r) => r.t),
      playlistId != null ? { playlistId, removeIndices: picked.map((r) => r.i) } : {},
    );
  }

  function context(e: MouseEvent, pos: number) {
    openMenu(e, menuFor(pos));
  }

  function key(e: KeyboardEvent) {
    if (!selected.size) return;
    const cur = anchor ?? 0;
    if (e.key === "Enter") {
      e.preventDefault();
      play(Math.min(...selected));
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = Math.max(0, Math.min(rows.length - 1, cur + (e.key === "ArrowDown" ? 1 : -1)));
      selected = new Set([n]);
      anchor = n;
      const scroller = document.getElementById("main-scroll");
      const row = listEl?.querySelector<HTMLElement>(`[data-pos="${n}"]`);
      row?.scrollIntoView({ block: "nearest" });
      if (!row && scroller && listEl) scroller.scrollTop += (e.key === "ArrowDown" ? 1 : -1) * ROW;
    } else if (e.key === "Delete" && playlistId == null) {
      e.preventDefault();
      store.deleteSongs([...selected].map((p) => rows[p].t));
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
      e.preventDefault();
      selected = new Set(rows.map((_, i) => i));
    } else if (e.key === "Escape") {
      selected = new Set();
    }
  }

  const playingId = $derived(store.player.trackId);
</script>

<div class="tracklist" class:tight bind:clientWidth={width} role="grid" aria-label={contextName} aria-rowcount={rows.length} tabindex="0" onkeydown={key}>
  <div class="head" style:grid-template-columns={cols} role="row">
    <button class="c num" role="columnheader" onclick={() => setSort("default")} aria-label="Sort by original order">#</button>
    <button class="c" role="columnheader" onclick={() => setSort("title")}>
      Title {#if sort === "title"}<span class="arrow">{desc ? "▾" : "▴"}</span>{/if}
    </button>
    {#if albumCol}
      <button class="c" role="columnheader" onclick={() => setSort("album")}>
        Album {#if sort === "album"}<span class="arrow">{desc ? "▾" : "▴"}</span>{/if}
      </button>
    {/if}
    {#if addedCol}
      <button class="c" role="columnheader" onclick={() => setSort("added")}>
        Date added {#if sort === "added"}<span class="arrow">{desc ? "▾" : "▴"}</span>{/if}
      </button>
    {/if}
    <button class="c end" role="columnheader" onclick={() => setSort("duration")} aria-label="Duration">
      {#if sort === "duration"}<span class="arrow">{desc ? "▾" : "▴"}</span>{/if}<Icon name="clock" size={16} />
    </button>
  </div>

  <div class="body" bind:this={listEl} style:height="{rows.length * ROW}px">
    {#each rows.slice(range.start, range.end) as r, k (r.t.id + ":" + r.i)}
      {@const pos = range.start + k}
      {@const t = r.t}
      {@const isCur = t.id === playingId}
      <!-- Keyboard navigation is handled by the grid container (arrows, Enter, Ctrl+A). -->
      <!-- svelte-ignore a11y_interactive_supports_focus, a11y_click_events_have_key_events -->
      <div
        class="row"
        class:sel={selected.has(pos)}
        class:cur={isCur}
        data-pos={pos}
        role="row"
        aria-selected={selected.has(pos)}
        style:top="{pos * ROW}px"
        style:grid-template-columns={cols}
        onclick={(e) => click(e, pos)}
        ondblclick={() => play(pos)}
        oncontextmenu={(e) => context(e, pos)}
      >
        <div class="c num idx" role="gridcell">
          {#if isCur && store.player.playing}
            <span class="bars" aria-label="Now playing"><i></i><i></i><i></i></span>
          {:else}
            <span class="n">{numbering === "trackNo" ? (t.trackNo ?? pos + 1) : pos + 1}</span>
          {/if}
          <button class="hover-play" aria-label="Play {t.title}" onclick={(e) => { e.stopPropagation(); isCur ? api.toggle() : play(pos); }}>
            <Icon name={isCur && store.player.playing ? "pause" : "play"} size={16} />
          </button>
        </div>
        <div class="c title" role="gridcell">
          {#if showArt}
            <div class="art"><Cover hash={t.art} small label={t.album || t.title} /></div>
          {/if}
          <div class="tt">
            <div class="name ellipsis">{t.title}</div>
            <div class="sub ellipsis">
              {#if t.artist}
                <span class="link" role="link" tabindex="-1" onclick={(e) => { e.stopPropagation(); store.goArtist(t.artist); }} onkeydown={() => {}}>{t.artist}</span>
              {:else}
                <span class="unknown">Unknown artist</span>
              {/if}
            </div>
          </div>
        </div>
        {#if albumCol}
          <div class="c sub ellipsis" role="gridcell">
            {#if t.album}
              <span class="link" role="link" tabindex="-1" onclick={(e) => { e.stopPropagation(); store.goAlbum(t); }} onkeydown={() => {}}>{t.album}</span>
            {/if}
          </div>
        {/if}
        {#if addedCol}
          <div class="c sub ellipsis" role="gridcell">{ago(addedAt?.(t) ?? t.addedAt)}</div>
        {/if}
        <div class="c end" role="gridcell">
          <button
            class="more"
            aria-label="Add {t.title} to the priority queue"
            title="Add to priority queue"
            onclick={(e) => { e.stopPropagation(); api.addToQueue([t.id], "first"); store.toast("Added to your priority queue"); }}
          >
            <Icon name="up" size={16} />
          </button>
          <button
            class="like"
            class:on={t.liked}
            aria-label={t.liked ? "Remove from Liked Songs" : "Save to Liked Songs"}
            aria-pressed={t.liked}
            onclick={(e) => { e.stopPropagation(); store.setLiked([t.id], !t.liked); }}
          >
            <Icon name={t.liked ? "heart-fill" : "heart"} size={16} />
          </button>
          <span class="dur num">{time(t.duration)}</span>
          <button
            class="more"
            aria-label="More options for {t.title}"
            title="Add to playlist, queue and more"
            onclick={(e) => { e.stopPropagation(); openMenuAt(e.currentTarget, menuFor(pos)); }}
          >
            <Icon name="more" size={16} />
          </button>
        </div>
      </div>
    {/each}
  </div>
  {#if words.length && !rows.length}<p class="none">Nothing in {contextName} matches "{filter.trim()}".</p>{/if}
</div>

<style>
  .none {
    padding: 28px 16px;
    color: var(--text-2);
    font-size: 14px;
  }
  .tracklist {
    outline: none;
  }
  .head {
    display: grid;
    gap: 16px;
    padding: 0 16px;
    height: 36px;
    align-items: center;
    border-bottom: 1px solid var(--sep);
    margin-bottom: 8px;
    color: var(--text-2);
    position: sticky;
    top: 0;
    z-index: 2;
    background: var(--bg-1);
  }
  .head .c {
    font-size: 12px;
    text-align: left;
    color: var(--text-2);
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .head .c:hover {
    color: var(--text-1);
  }
  .head .num {
    justify-content: center;
  }
  .head .end {
    justify-content: flex-end;
    padding-right: 46px;
  }
  .arrow {
    color: var(--accent);
  }
  .body {
    position: relative;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 56px;
    display: grid;
    gap: 16px;
    padding: 0 16px;
    align-items: center;
    border-radius: var(--radius-s);
  }
  .row:hover {
    background: var(--hover);
  }
  .row.sel {
    background: var(--active);
  }
  .c {
    min-width: 0;
  }
  .tight .head,
  .tight .row {
    gap: 10px;
    padding: 0 8px;
  }
  .tight .end {
    gap: 8px;
  }
  .tight .head .end {
    padding-right: 40px;
  }
  .num {
    text-align: center;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .idx {
    position: relative;
    display: grid;
    place-items: center;
    height: 100%;
  }
  .hover-play {
    position: absolute;
    inset: 0;
    display: none;
    place-items: center;
    color: var(--text-1);
  }
  .row:hover .hover-play {
    display: grid;
  }
  .row:hover .n,
  .row:hover .bars {
    visibility: hidden;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .art {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
  }
  .tt {
    min-width: 0;
  }
  .name {
    font-size: 14px;
    color: var(--text-1);
  }
  .cur .name {
    color: var(--accent);
  }
  .sub {
    color: var(--text-2);
    font-size: 13px;
  }
  .unknown {
    color: var(--text-3);
  }
  .end {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 14px;
    color: var(--text-2);
  }
  .dur {
    width: 40px;
    text-align: right;
  }
  .like {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    color: var(--text-2);
    opacity: 0;
    transition: opacity var(--dur-fast), transform var(--dur-fast) var(--ease-spring);
  }
  .row:hover .like,
  .like.on,
  .like:focus-visible {
    opacity: 1;
  }
  .like.on {
    color: var(--accent);
  }
  .more {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 4px;
    color: var(--text-2);
    opacity: 0;
    transition: opacity var(--dur-fast);
  }
  .row:hover .more,
  .row.sel .more,
  .more:focus-visible {
    opacity: 1;
  }
  .more:hover {
    color: var(--text-1);
    background: var(--hover);
  }
  .like:hover {
    color: var(--text-1);
    transform: scale(1.12);
  }
  .like.on:hover {
    color: var(--accent);
  }
  .bars {
    display: flex;
    gap: 2px;
    align-items: flex-end;
    height: 14px;
  }
  .bars i {
    width: 3px;
    background: var(--accent);
    border-radius: 1px;
    animation: eq 900ms ease-in-out infinite alternate;
  }
  .bars i:nth-child(2) {
    animation-delay: -300ms;
  }
  .bars i:nth-child(3) {
    animation-delay: -600ms;
  }
  @keyframes eq {
    from {
      height: 3px;
    }
    to {
      height: 14px;
    }
  }
</style>
