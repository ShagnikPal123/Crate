<script lang="ts">
  import { store } from "../lib/state.svelte";
  import { addFolder } from "../lib/actions";
  import Collection from "./Collection.svelte";
  import Icon from "../components/Icon.svelte";

  const tracks = $derived([...store.tracks].sort((a, b) => b.addedAt - a.addedAt));
</script>

<Collection kind="Library" title="All Songs" {tracks} color="#4a5b7a" showAdded>
  {#snippet special()}
    <div class="tile"><Icon name="music" size={72} /></div>
  {/snippet}
  {#snippet empty()}
    <div class="empty-state">
      <h2>No songs yet</h2>
      <p>Add a folder of music you own and it shows up here.</p>
      <button class="pill primary" onclick={addFolder}>Add a music folder</button>
    </div>
  {/snippet}
</Collection>

<style>
  .tile {
    aspect-ratio: 1;
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, #5b6d93, #2b3550);
  }
</style>
