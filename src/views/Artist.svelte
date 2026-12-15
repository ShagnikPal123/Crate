<script lang="ts">
  import { store } from "../lib/state.svelte";
  import { api } from "../lib/api";
  import { plural } from "../lib/format";
  import { openMenu, collectionMenu } from "../lib/menus";
  import CollectionHeader from "../components/CollectionHeader.svelte";
  import TrackList from "../components/TrackList.svelte";
  import Card from "../components/Card.svelte";
  import Icon from "../components/Icon.svelte";

  let { key }: { key: string } = $props();
  const artist = $derived(store.artists.get(key));
  let showAll = $state(false);

  const popular = $derived(
    artist
      ? [...artist.tracks].sort((a, b) => b.plays - a.plays || +b.liked - +a.liked || (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0))
      : [],
  );
  const allIds = $derived(popular.map((t) => t.id));
  const singles = $derived(artist ? artist.tracks.filter((t) => !t.album) : []);
  const isPlayingThis = $derived(store.player.playing && artist != null && store.queue.contextName === artist.name);
</script>

{#if artist}
  <CollectionHeader kind="Artist" title={artist.name} art={artist.art} color={artist.color} round icon="user">
    {#snippet meta()}
      <span>{plural(artist.tracks.length, "song")} • {plural(artist.albums.length, "album")} in your library</span>
    {/snippet}
  </CollectionHeader>
  <div class="fade" style:--c={artist.color ?? "#5a5a66"}>
    <div class="actions-row">
      <button class="play-fab" aria-label={isPlayingThis ? "Pause" : `Play ${artist.name}`} onclick={() => (isPlayingThis ? api.toggle() : store.playIds(allIds, 0, artist.name))}>
        <Icon name={isPlayingThis ? "pause" : "play"} size={24} />
      </button>
      <button class="icon-btn" class:on={store.player.shuffle} aria-pressed={store.player.shuffle} aria-label="Shuffle" onclick={() => api.setShuffle(!store.player.shuffle)}><Icon name="shuffle" size={24} /></button>
      <button class="pill" onclick={() => popular[0] && store.startRadio(popular[0])}><Icon name="radio" size={16} /> Artist radio</button>
      <button class="icon-btn" aria-label="More options" onclick={(e) => openMenu(e, collectionMenu(allIds, artist.name))}><Icon name="more" size={24} /></button>
    </div>
    <div class="view-pad top">
      <h2 class="section-title">Popular</h2>
      <div class="list">
        <TrackList tracks={popular.slice(0, showAll ? 50 : 5)} contextName={artist.name} />
      </div>
      {#if popular.length > 5}
        <button class="see" onclick={() => (showAll = !showAll)}>{showAll ? "Show less" : "See more"}</button>
      {/if}

      {#if artist.albums.length}
        <h2 class="section-title">Discography</h2>
        <div class="card-grid">
          {#each artist.albums as a (a.key)}
            <Card
              title={a.title}
              subtitle={[a.year, a.tracks.length <= 3 ? "Single" : a.tracks.length <= 6 ? "EP" : "Album"].filter(Boolean).join(" • ")}
              art={a.art}
              icon="disc"
              onopen={() => store.go({ name: "album", key: a.key })}
              onplay={() => store.playIds(a.tracks.map((t) => t.id), 0, a.title)}
              oncontext={(e) => openMenu(e, collectionMenu(a.tracks.map((t) => t.id), a.title))}
            />
          {/each}
        </div>
      {/if}
      {#if singles.length}
        <h2 class="section-title">Other songs</h2>
        <div class="list"><TrackList tracks={singles} contextName={artist.name} /></div>
      {/if}
    </div>
  </div>
{:else}
  <div class="empty-state"><h2>Artist not found</h2></div>
{/if}

<style>
  .top {
    padding-top: 0;
  }
  .list {
    margin: 0 -16px;
  }
  .see {
    margin: 8px 0 12px;
    font-weight: 700;
    font-size: 13px;
    color: var(--text-2);
  }
  .see:hover {
    color: var(--text-1);
  }
  .actions-row .pill {
    gap: 6px;
  }
</style>
