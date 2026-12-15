<script lang="ts">
  import { store } from "../lib/state.svelte";
  import { plural } from "../lib/format";
  import { openMenu, collectionMenu } from "../lib/menus";
  import Card from "../components/Card.svelte";

  let { kind }: { kind: "albums" | "artists" } = $props();
  let sort = $state<"recent" | "name" | "plays">("recent");

  const albums = $derived.by(() => {
    const list = [...store.albums.values()];
    if (sort === "name") return list.sort((a, b) => a.title.localeCompare(b.title));
    if (sort === "plays") return list.sort((a, b) => b.plays - a.plays);
    return list.sort((a, b) => b.addedAt - a.addedAt);
  });
  const artists = $derived.by(() => {
    const list = [...store.artists.values()];
    if (sort === "name") return list.sort((a, b) => a.name.localeCompare(b.name));
    if (sort === "plays") return list.sort((a, b) => b.plays - a.plays);
    return list.sort((a, b) => Math.max(...b.tracks.map((t) => t.addedAt)) - Math.max(...a.tracks.map((t) => t.addedAt)));
  });
</script>

<div class="view-pad">
  <div class="head">
    <h1>{kind === "albums" ? "Albums" : "Artists"}</h1>
    <div class="sorts" role="radiogroup" aria-label="Sort">
      {#each [["recent", "Recently added"], ["name", "A–Z"], ["plays", "Most played"]] as [k, l]}
        <button class="pill small" role="radio" aria-checked={sort === k} class:selected={sort === k} onclick={() => (sort = k as typeof sort)}>{l}</button>
      {/each}
    </div>
  </div>
  <div class="card-grid">
    {#if kind === "albums"}
      {#each albums as a (a.key)}
        <Card
          title={a.title}
          subtitle={a.artist || "Unknown artist"}
          art={a.art}
          icon="disc"
          onopen={() => store.go({ name: "album", key: a.key })}
          onplay={() => store.playIds(a.tracks.map((t) => t.id), 0, a.title)}
          oncontext={(e) => openMenu(e, collectionMenu(a.tracks.map((t) => t.id), a.title))}
        />
      {/each}
    {:else}
      {#each artists as a (a.key)}
        <Card
          title={a.name}
          subtitle={plural(a.tracks.length, "song")}
          art={a.art}
          round
          icon="user"
          onopen={() => store.go({ name: "artist", key: a.key })}
          onplay={() => store.playIds(a.tracks.map((t) => t.id), 0, a.name)}
          oncontext={(e) => openMenu(e, collectionMenu(a.tracks.map((t) => t.id), a.name))}
        />
      {/each}
    {/if}
  </div>
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    margin: 12px 0 16px;
  }
  h1 {
    font-size: 30px;
    font-weight: 800;
  }
  .sorts {
    display: flex;
    gap: 6px;
  }
</style>
