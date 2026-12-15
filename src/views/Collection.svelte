<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Track } from "../lib/api";
  import { api } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import { openMenu, collectionMenu } from "../lib/menus";
  import { plural, totalTime } from "../lib/format";
  import CollectionHeader from "../components/CollectionHeader.svelte";
  import TrackList from "../components/TrackList.svelte";
  import Icon from "../components/Icon.svelte";

  let {
    kind,
    title,
    tracks,
    art = null,
    collage = [],
    color = null,
    round = false,
    icon = "music",
    byline,
    special,
    extraActions,
    empty,
    showAlbum = true,
    showArt = true,
    showAdded = false,
    numbering = "index",
    playlistId,
    addedAt,
  }: {
    kind: string;
    title: string;
    tracks: Track[];
    art?: string | null;
    collage?: string[];
    color?: string | null;
    round?: boolean;
    icon?: string;
    byline?: Snippet;
    special?: Snippet;
    extraActions?: Snippet;
    empty?: Snippet;
    showAlbum?: boolean;
    showArt?: boolean;
    showAdded?: boolean;
    numbering?: "index" | "trackNo";
    playlistId?: number;
    addedAt?: (t: Track) => number | null;
  } = $props();

  const ids = $derived(tracks.map((t) => t.id));
  const duration = $derived(tracks.reduce((s, t) => s + t.duration, 0));
  const isPlayingThis = $derived(
    store.player.playing && store.queue.contextName === title && store.player.trackId != null && ids.includes(store.player.trackId),
  );

  function playAll() {
    if (isPlayingThis) api.toggle();
    else store.playIds(ids, store.player.shuffle ? Math.floor(Math.random() * ids.length) : 0, title);
  }
</script>

<CollectionHeader {kind} {title} {art} {collage} {color} {round} {icon} {special}>
  {#snippet meta()}
    {#if byline}{@render byline()}<span class="dot">•</span>{/if}
    <span>{plural(tracks.length, "song")}{tracks.length ? `, ${totalTime(duration)}` : ""}</span>
  {/snippet}
</CollectionHeader>

<div class="fade" style:--c={color ?? "#5a5a66"}>
  <div class="actions-row">
    <button class="play-fab" aria-label={isPlayingThis ? "Pause" : `Play ${title}`} disabled={!tracks.length} onclick={playAll}>
      <Icon name={isPlayingThis ? "pause" : "play"} size={24} />
    </button>
    <button
      class="icon-btn"
      class:on={store.player.shuffle}
      aria-pressed={store.player.shuffle}
      aria-label="Shuffle"
      title="Shuffle"
      onclick={() => api.setShuffle(!store.player.shuffle)}><Icon name="shuffle" size={24} /></button
    >
    {#if extraActions}{@render extraActions()}{/if}
    <button class="icon-btn" aria-label="More options for {title}" title="More" disabled={!tracks.length} onclick={(e) => openMenu(e, collectionMenu(ids, title))}>
      <Icon name="more" size={24} />
    </button>
  </div>
  <div class="list">
    {#if tracks.length}
      <TrackList {tracks} contextName={title} {showAlbum} {showArt} {showAdded} {numbering} {playlistId} {addedAt} sortable />
    {:else if empty}
      {@render empty()}
    {/if}
  </div>
</div>

<style>
  .dot {
    opacity: 0.7;
  }
  .list {
    padding: 0 12px 40px;
  }
  .play-fab:disabled {
    opacity: 0.4;
  }
</style>
