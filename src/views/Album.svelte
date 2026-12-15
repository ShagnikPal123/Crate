<script lang="ts">
  import { store } from "../lib/state.svelte";
  import { plural } from "../lib/format";
  import { openMenu, collectionMenu } from "../lib/menus";
  import Collection from "./Collection.svelte";
  import Card from "../components/Card.svelte";

  let { key }: { key: string } = $props();
  const album = $derived(store.albums.get(key));
  const more = $derived(
    album ? (store.artists.get(album.artist.toLowerCase())?.albums ?? []).filter((a) => a.key !== album.key) : [],
  );
  const multiDisc = $derived(album ? new Set(album.tracks.map((t) => t.discNo ?? 1)).size > 1 : false);
</script>

{#if album}
  <Collection
    kind={album.tracks.length <= 3 ? "Single" : album.tracks.length <= 6 ? "EP" : "Album"}
    title={album.title}
    tracks={album.tracks}
    art={album.art}
    color={album.color}
    icon="disc"
    showAlbum={false}
    showArt={multiDisc}
    numbering="trackNo"
  >
    {#snippet byline()}
      {#if album.artist}
        <button class="artist link" onclick={() => store.goArtist(album.artist)}>{album.artist}</button>
      {:else}
        <span>Unknown artist</span>
      {/if}
      {#if album.year}<span class="dot">•</span><span>{album.year}</span>{/if}
    {/snippet}
  </Collection>
  {#if more.length}
    <div class="view-pad">
      <h2 class="section-title">More by {album.artist}</h2>
      <div class="card-row">
        {#each more as a (a.key)}
          <Card
            title={a.title}
            subtitle={[a.year, plural(a.tracks.length, "song")].filter(Boolean).join(" • ")}
            art={a.art}
            icon="disc"
            onopen={() => store.go({ name: "album", key: a.key })}
            onplay={() => store.playIds(a.tracks.map((t) => t.id), 0, a.title)}
            oncontext={(e) => openMenu(e, collectionMenu(a.tracks.map((t) => t.id), a.title))}
          />
        {/each}
      </div>
    </div>
  {/if}
{:else}
  <div class="empty-state"><h2>Album not found</h2><p>It may have been removed from your library.</p></div>
{/if}

<style>
  .artist {
    font-weight: 700;
    color: #fff;
  }
  .dot {
    opacity: 0.7;
  }
</style>
