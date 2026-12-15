<script lang="ts">
  import { addFolder } from "../lib/actions";
  import { api } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import { openMenu, collectionMenu } from "../lib/menus";
  import { plural } from "../lib/format";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";

  let filterText = $state("");

  const r = $derived(store.route);
  const ft = $derived(filterText.trim().toLowerCase());

  const albums = $derived(
    [...store.albums.values()]
      .filter((a) => !ft || a.title.toLowerCase().includes(ft) || a.artist.toLowerCase().includes(ft))
      .sort((a, b) => b.addedAt - a.addedAt),
  );
  const artists = $derived(
    [...store.artists.values()]
      .filter((a) => !ft || a.name.toLowerCase().includes(ft))
      .sort((a, b) => b.plays - a.plays || b.tracks.length - a.tracks.length),
  );
  const playlists = $derived(store.playlists.filter((p) => !ft || p.name.toLowerCase().includes(ft)));

  function playlistMenu(e: MouseEvent, id: number) {
    const p = store.playlists.find((p) => p.id === id);
    if (!p) return;
    openMenu(e, [
      ...collectionMenu(p.trackIds, p.name),
      { separator: true },
      {
        label: "Rename",
        icon: "edit",
        action: () =>
          store.ask("Rename playlist", p.name, "Save", async (name) => {
            if (name.trim()) await api.renamePlaylist(id, name.trim());
            await store.loadPlaylists();
          }),
      },
      {
        label: "Delete",
        icon: "trash",
        danger: true,
        action: async () => {
          await api.deletePlaylist(id);
          await store.loadPlaylists();
          if (store.route.name === "playlist" && store.route.id === id) store.go({ name: "home" });
          store.toast(`Deleted ${p.name}`);
        },
      },
    ]);
  }

  const scanPct = $derived(store.scan.total ? Math.round((store.scan.done / store.scan.total) * 100) : 0);
</script>

<aside class="sidebar" aria-label="Your Library">
  <div class="head">
    <button class="title" onclick={() => store.go({ name: "songs" })}>
      <Icon name="library" />
      <span>Your Library</span>
    </button>
    <div class="actions">
      <button class="icon-btn" aria-label="Add music folder" title="Add music folder" onclick={addFolder}><Icon name="folder" size={18} /></button>
      <button class="icon-btn" aria-label="Create playlist" title="Create playlist" onclick={() => store.newPlaylist()}><Icon name="plus" size={18} /></button>
    </div>
  </div>

  <div class="chips" role="tablist" aria-label="Library filter">
    {#each [["playlists", "Playlists"], ["albums", "Albums"], ["artists", "Artists"]] as [k, label]}
      <button
        role="tab"
        aria-selected={store.sidebarFilter === k}
        class="pill small"
        class:selected={store.sidebarFilter === k}
        onclick={() => (store.sidebarFilter = k as typeof store.sidebarFilter)}>{label}</button
      >
    {/each}
  </div>

  <div class="filter">
    <Icon name="search" size={14} />
    <input placeholder="Filter" bind:value={filterText} aria-label="Filter your library" spellcheck="false" />
  </div>

  <nav class="list">
    {#if store.sidebarFilter === "playlists"}
      <button class="item" class:active={r.name === "liked"} onclick={() => store.go({ name: "liked" })}>
        <div class="art liked"><Icon name="heart-fill" size={20} /></div>
        <div class="meta">
          <div class="name ellipsis">Liked Songs</div>
          <div class="sub ellipsis">Playlist · {plural(store.liked.length, "song")}</div>
        </div>
      </button>
      <button class="item" class:active={r.name === "songs"} onclick={() => store.go({ name: "songs" })}>
        <div class="art all"><Icon name="music" size={20} /></div>
        <div class="meta">
          <div class="name ellipsis">All Songs</div>
          <div class="sub ellipsis">{plural(store.tracks.length, "song")}</div>
        </div>
      </button>
      {#each playlists as p (p.id)}
        {@const arts = p.trackIds.map((id) => store.byId.get(id)?.art).filter((a): a is string => !!a)}
        <button
          class="item"
          class:active={r.name === "playlist" && r.id === p.id}
          onclick={() => store.go({ name: "playlist", id: p.id })}
          oncontextmenu={(e) => playlistMenu(e, p.id)}
        >
          <div class="art"><Cover collage={[...new Set(arts)]} hash={arts[0]} small label={p.name} /></div>
          <div class="meta">
            <div class="name ellipsis">{p.name}</div>
            <div class="sub ellipsis">Playlist · {plural(p.trackIds.length, "song")}</div>
          </div>
        </button>
      {/each}
    {:else if store.sidebarFilter === "albums"}
      {#each albums as a (a.key)}
        <button
          class="item"
          class:active={r.name === "album" && r.key === a.key}
          onclick={() => store.go({ name: "album", key: a.key })}
          oncontextmenu={(e) => openMenu(e, collectionMenu(a.tracks.map((t) => t.id), a.title))}
        >
          <div class="art"><Cover hash={a.art} small label={a.title} icon="disc" /></div>
          <div class="meta">
            <div class="name ellipsis">{a.title}</div>
            <div class="sub ellipsis">Album · {a.artist || "Unknown artist"}</div>
          </div>
        </button>
      {/each}
    {:else}
      {#each artists as a (a.key)}
        <button
          class="item"
          class:active={r.name === "artist" && r.key === a.key}
          onclick={() => store.go({ name: "artist", key: a.key })}
          oncontextmenu={(e) => openMenu(e, collectionMenu(a.tracks.map((t) => t.id), a.name))}
        >
          <div class="art round"><Cover hash={a.art} small round label={a.name} icon="user" /></div>
          <div class="meta">
            <div class="name ellipsis">{a.name}</div>
            <div class="sub ellipsis">Artist</div>
          </div>
        </button>
      {/each}
    {/if}
  </nav>

  {#if store.scan.scanning}
    <div class="status" role="status">
      <div class="status-line">
        <span class="ellipsis">Scanning{store.scan.total ? ` · ${store.scan.done.toLocaleString()} of ${store.scan.total.toLocaleString()}` : "…"}</span>
      </div>
      <div class="bar"><div style:width="{store.scan.total ? scanPct : 8}%" class:indeterminate={!store.scan.total}></div></div>
    </div>
  {:else if store.identify[1] > 0}
    <div class="status" role="status">
      <div class="status-line">
        <Icon name="sparkle" size={14} />
        <span class="ellipsis">Finding song info and artwork · {store.identify[0]} of {store.identify[1]}</span>
      </div>
      <div class="bar"><div style:width="{(store.identify[0] / store.identify[1]) * 100}%"></div></div>
    </div>
  {/if}
</aside>

<style>
  .sidebar {
    background: var(--bg-1);
    border-radius: var(--radius-l);
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 12px 8px 16px;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 700;
    font-size: 15px;
    color: var(--text-2);
    transition: color var(--dur-fast);
  }
  .title:hover {
    color: var(--text-1);
  }
  .actions {
    display: flex;
    gap: 2px;
  }
  .chips {
    display: flex;
    gap: 6px;
    padding: 4px 16px 8px;
  }
  @media (max-width: 1100px) {
    .chips {
      gap: 4px;
      padding-inline: 10px;
    }
    .chips :global(.pill) {
      padding: 0 9px;
    }
  }
  .filter {
    margin: 0 12px 4px;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 10px;
    border-radius: var(--radius-s);
    color: var(--text-3);
  }
  .filter:focus-within {
    background: var(--bg-3);
    color: var(--text-2);
  }
  .filter input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    outline: none;
    font-size: 13px;
    color: var(--text-1);
  }
  .filter input::placeholder {
    color: var(--text-3);
  }
  .list {
    flex: 1;
    overflow-y: auto;
    padding: 0 8px 8px;
  }
  .item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 8px;
    border-radius: var(--radius-s);
    text-align: left;
  }
  .item:hover {
    background: var(--hover);
  }
  .item.active {
    background: var(--active);
  }
  .item.active .name {
    color: var(--accent);
  }
  .art {
    width: 48px;
    height: 48px;
    flex-shrink: 0;
    border-radius: var(--radius-s);
    overflow: hidden;
  }
  .art.liked {
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, #ff7a5c, #b8338a 60%, #4b2bbd);
  }
  .art.all {
    display: grid;
    place-items: center;
    color: var(--text-1);
    background: linear-gradient(135deg, var(--bg-3), var(--bg-2));
  }
  .art.round {
    border-radius: 50%;
  }
  .meta {
    min-width: 0;
  }
  .name {
    font-size: 14px;
    font-weight: 500;
  }
  .sub {
    font-size: 12px;
    color: var(--text-2);
    margin-top: 2px;
  }
  .status {
    padding: 10px 16px 14px;
    border-top: 1px solid var(--sep);
    font-size: 12px;
    color: var(--text-2);
  }
  .status-line {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-bottom: 6px;
  }
  .bar {
    height: 3px;
    border-radius: 2px;
    background: var(--bg-3);
    overflow: hidden;
  }
  .bar div {
    height: 100%;
    background: var(--accent);
    transition: width 300ms var(--ease-out);
  }
  .bar .indeterminate {
    width: 30% !important;
    animation: slide 1.1s ease-in-out infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(340%);
    }
  }
</style>
