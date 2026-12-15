<script lang="ts">
  import { store } from "../lib/state.svelte";
  import { openMenu, collectionMenu, trackMenu } from "../lib/menus";
  import { genreColor, genreCounts } from "../lib/genre";
  import { time } from "../lib/format";
  import Card from "../components/Card.svelte";
  import Cover from "../components/Cover.svelte";
  import TrackList from "../components/TrackList.svelte";
  import Icon from "../components/Icon.svelte";

  let { q = "" }: { q?: string } = $props();
  import { untrack } from "svelte";
  let debounced = $state(untrack(() => q));
  $effect(() => {
    const v = q;
    const h = setTimeout(() => (debounced = v), 90);
    return () => clearTimeout(h);
  });

  const results = $derived(store.search(debounced));
  const genres = $derived(genreCounts(store.tracks).slice(0, 40));
  const top = $derived.by(() => {
    const a = results.artists[0];
    const al = results.albums[0];
    const t = results.tracks[0];
    const nq = debounced.trim().toLowerCase();
    if (a && a.name.toLowerCase() === nq) return { kind: "artist" as const, a };
    if (al && al.title.toLowerCase() === nq) return { kind: "album" as const, al };
    if (t) return { kind: "track" as const, t };
    if (a) return { kind: "artist" as const, a };
    if (al) return { kind: "album" as const, al };
    return null;
  });
  const none = $derived(debounced.trim() && !results.tracks.length && !results.albums.length && !results.artists.length);
</script>

<div class="view-pad">
  {#if !debounced.trim()}
    <h2 class="section-title">Browse your genres</h2>
    {#if genres.length}
      <div class="genres">
        {#each genres as g (g.name)}
          <button class="genre" style:background={genreColor(g.name)} onclick={() => store.go({ name: "genre", genre: g.name })}>
            <span class="gname">{g.name}</span>
            <span class="gcount">{g.count}</span>
            {#if g.art}<div class="gart"><Cover hash={g.art} small label={g.name} /></div>{/if}
          </button>
        {/each}
      </div>
    {:else}
      <p class="hint">Genres appear here once your songs have genre tags.</p>
    {/if}
    <div class="tiles">
      <button class="genre" style:background="#4a5b7a" onclick={() => store.go({ name: "albums" })}><span class="gname">All albums</span></button>
      <button class="genre" style:background="#7a4a63" onclick={() => store.go({ name: "artists" })}><span class="gname">All artists</span></button>
      <button class="genre" style:background="#3f6b4f" onclick={() => store.go({ name: "songs" })}><span class="gname">All songs</span></button>
    </div>
  {:else if none}
    <div class="empty-state">
      <h2>No results found for “{debounced}”</h2>
      <p>Check the spelling, or try fewer words. Search only covers music in your library.</p>
    </div>
  {:else}
    <div class="top-grid">
      {#if top}
        <section>
          <h2 class="section-title">Top result</h2>
          {#if top.kind === "artist"}
            <button class="top" onclick={() => store.go({ name: "artist", key: top.a.key })}>
              <div class="tart round"><Cover hash={top.a.art} round label={top.a.name} icon="user" /></div>
              <div class="tname ellipsis">{top.a.name}</div>
              <div class="tsub">Artist</div>
            </button>
          {:else if top.kind === "album"}
            <button class="top" onclick={() => store.go({ name: "album", key: top.al.key })} oncontextmenu={(e) => openMenu(e, collectionMenu(top.al.tracks.map((t) => t.id), top.al.title))}>
              <div class="tart"><Cover hash={top.al.art} label={top.al.title} icon="disc" /></div>
              <div class="tname ellipsis">{top.al.title}</div>
              <div class="tsub">Album • {top.al.artist}</div>
            </button>
          {:else}
            <button class="top" ondblclick={() => store.playIds([top.t.id], 0, top.t.title)} onclick={() => store.goAlbum(top.t)} oncontextmenu={(e) => openMenu(e, trackMenu([top.t]))}>
              <div class="tart"><Cover hash={top.t.art} label={top.t.title} /></div>
              <div class="tname ellipsis">{top.t.title}</div>
              <div class="tsub">Song • {top.t.artist || "Unknown artist"} • {time(top.t.duration)}</div>
            </button>
          {/if}
        </section>
      {/if}
      {#if results.tracks.length}
        <section class="songs">
          <h2 class="section-title">Songs</h2>
          <div class="list"><TrackList tracks={results.tracks.slice(0, 4)} contextName={`Search: ${debounced}`} showAlbum={false} /></div>
        </section>
      {/if}
    </div>

    {#if results.tracks.length > 4}
      <h2 class="section-title">All matching songs</h2>
      <div class="list wide"><TrackList tracks={results.tracks} contextName={`Search: ${debounced}`} /></div>
    {/if}
    {#if results.artists.length}
      <h2 class="section-title">Artists</h2>
      <div class="card-row">
        {#each results.artists as a (a.key)}
          <Card title={a.name} subtitle="Artist" art={a.art} round icon="user" onopen={() => store.go({ name: "artist", key: a.key })} onplay={() => store.playIds(a.tracks.map((t) => t.id), 0, a.name)} />
        {/each}
      </div>
    {/if}
    {#if results.albums.length}
      <h2 class="section-title">Albums</h2>
      <div class="card-row">
        {#each results.albums as a (a.key)}
          <Card title={a.title} subtitle={a.artist} art={a.art} icon="disc" onopen={() => store.go({ name: "album", key: a.key })} onplay={() => store.playIds(a.tracks.map((t) => t.id), 0, a.title)} />
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .genres,
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 16px;
  }
  .tiles {
    margin-top: 28px;
  }
  .genre {
    position: relative;
    height: 108px;
    border-radius: var(--radius-m);
    overflow: hidden;
    text-align: left;
    padding: 14px 16px;
    color: #fff;
    transition: transform var(--dur) var(--ease-out);
  }
  .genre:hover {
    transform: scale(1.02);
  }
  .gname {
    display: block;
    font-size: 20px;
    font-weight: 800;
    letter-spacing: -0.01em;
    max-width: 70%;
    text-transform: capitalize;
  }
  .gcount {
    font-size: 12px;
    opacity: 0.85;
  }
  .gart {
    position: absolute;
    right: -14px;
    bottom: -6px;
    width: 76px;
    transform: rotate(25deg);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.35);
  }
  .hint {
    color: var(--text-2);
  }
  .top-grid {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    gap: 24px;
  }
  @container page (max-width: 720px) {
    .top-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .top {
    width: 100%;
    text-align: left;
    padding: 20px;
    border-radius: var(--radius-m);
    background: var(--bg-2);
    transition: background var(--dur);
  }
  .top:hover {
    background: var(--bg-3);
  }
  .tart {
    width: 96px;
    margin-bottom: 18px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  }
  .tart.round {
    border-radius: 50%;
  }
  .tname {
    font-size: 30px;
    font-weight: 800;
    letter-spacing: -0.02em;
  }
  .tsub {
    color: var(--text-2);
    font-size: 14px;
    margin-top: 4px;
  }
  .list {
    margin: 0 -16px;
  }
  .list.wide {
    margin-bottom: 12px;
  }
</style>
