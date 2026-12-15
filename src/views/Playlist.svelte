<script lang="ts">
  import { api } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import Collection from "./Collection.svelte";
  import Icon from "../components/Icon.svelte";

  let { id }: { id: number } = $props();
  const p = $derived(store.playlists.find((p) => p.id === id));
  const tracks = $derived(p ? p.trackIds.map((i) => store.byId.get(i)).filter((t) => t != null) : []);
  const arts = $derived([...new Set(tracks.map((t) => t.art).filter((a): a is string => !!a))]);
  const color = $derived(tracks.find((t) => t.color)?.color ?? "#3d5a66");

  function rename() {
    if (!p) return;
    store.ask("Rename playlist", p.name, "Save", async (name) => {
      if (name.trim()) await api.renamePlaylist(id, name.trim());
      await store.loadPlaylists();
    });
  }
  async function remove() {
    if (!p) return;
    const name = p.name;
    await api.deletePlaylist(id);
    await store.loadPlaylists();
    store.goBack();
    store.toast(`Deleted ${name}`);
  }
</script>

{#if p}
  <Collection kind="Playlist" title={p.name} {tracks} art={arts[0] ?? null} collage={arts} {color} playlistId={id}>
    {#snippet extraActions()}
      <button class="icon-btn" aria-label="Rename playlist" title="Rename" onclick={rename}><Icon name="edit" size={22} /></button>
      <button class="icon-btn" aria-label="Delete playlist" title="Delete" onclick={remove}><Icon name="trash" size={22} /></button>
    {/snippet}
    {#snippet empty()}
      <div class="empty-state">
        <h2>Let's find something for your playlist</h2>
        <p>Click the <b>⋯</b> next to any song (or right-click it) and choose <b>Add to playlist</b>. The <b>+</b> beside the heart in the player adds the song that's playing. Select several songs with Ctrl or Shift to add them at once.</p>
        <button class="pill" onclick={() => store.go({ name: "songs" })}>Browse all songs</button>
      </div>
    {/snippet}
  </Collection>
{:else}
  <div class="empty-state"><h2>Playlist not found</h2></div>
{/if}
