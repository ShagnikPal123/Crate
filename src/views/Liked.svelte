<script lang="ts">
  import { store } from "../lib/state.svelte";
  import Collection from "./Collection.svelte";
  import Icon from "../components/Icon.svelte";
</script>

<Collection kind="Playlist" title="Liked Songs" tracks={store.liked} color="#6a3fd0" showAdded addedAt={(t) => t.likedAt}>
  {#snippet special()}
    <div class="tile"><Icon name="heart-fill" size={72} /></div>
  {/snippet}
  {#snippet empty()}
    <div class="empty-state">
      <Icon name="heart" size={40} />
      <h2>Songs you like will appear here</h2>
      <p>Save songs by tapping the heart icon, or press Ctrl+L while a song plays.</p>
    </div>
  {/snippet}
</Collection>

<style>
  .tile {
    aspect-ratio: 1;
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, #ff7a5c, #b8338a 55%, #4b2bbd);
  }
</style>
