import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { api, type Track } from "./api";
import { store, type MenuItem } from "./state.svelte";

export function openMenu(e: MouseEvent, items: MenuItem[]) {
  e.preventDefault();
  e.stopPropagation();
  store.menu = { x: e.clientX, y: e.clientY, items };
}

function playlistSubmenu(ids: number[]): MenuItem[] {
  return playlistPicker(ids);
}

/** Flat list of playlists to add the given songs to (no submenu needed). */
export function playlistPicker(ids: number[]): MenuItem[] {
  const pls = store.playlists;
  return [
    { label: "New playlist…", icon: "plus", action: () => store.newPlaylist(ids) },
    ...(pls.length ? [{ separator: true } as MenuItem] : []),
    ...pls.map((p) => {
      const has = ids.every((id) => p.trackIds.includes(id));
      return { label: has ? `${p.name} (already added)` : p.name, icon: has ? "check" : "list", disabled: has, action: () => store.addToPlaylist(p.id, ids) };
    }),
  ];
}

/** Opens a menu anchored under an element, e.g. a ⋯ or + button. */
export function openMenuAt(el: HTMLElement, items: MenuItem[]) {
  const r = el.getBoundingClientRect();
  store.menu = { x: r.left, y: r.bottom + 4, items };
}

/** Context menu for one or more selected tracks. */
export function trackMenu(tracks: Track[], opts: { playlistId?: number; removeIndices?: number[] } = {}): MenuItem[] {
  const ids = tracks.map((t) => t.id);
  const one = tracks.length === 1 ? tracks[0] : null;
  const allLiked = tracks.every((t) => t.liked);
  const items: MenuItem[] = [
    { label: "Play next", icon: "queue", action: () => { api.addToQueue(ids, true); store.toast(one ? "Playing next" : `${ids.length} songs play next`); } },
    { label: "Add to queue", icon: "list", action: () => { api.addToQueue(ids, false); store.toast("Added to queue"); } },
    { label: "Add to playlist", icon: "plus", submenu: playlistSubmenu(ids) },
    { label: allLiked ? "Remove from Liked Songs" : "Save to Liked Songs", icon: allLiked ? "heart-fill" : "heart", action: () => store.setLiked(ids, !allLiked) },
  ];
  if (opts.playlistId != null && opts.removeIndices) {
    const pid = opts.playlistId;
    const remove = new Set(opts.removeIndices);
    items.push({
      label: "Remove from this playlist",
      icon: "trash",
      action: async () => {
        const p = store.playlists.find((p) => p.id === pid);
        if (!p) return;
        await api.setPlaylistTracks(pid, p.trackIds.filter((_, i) => !remove.has(i)));
        await store.loadPlaylists();
      },
    });
  }
  if (one) {
    items.push(
      { separator: true },
      { label: "Go to song radio", icon: "radio", action: () => store.startRadio(one) },
      { label: "Go to artist", icon: "user", disabled: !one.artist, action: () => store.goArtist(one.artist) },
      { label: "Go to album", icon: "disc", disabled: !one.album, action: () => store.goAlbum(one) },
      { separator: true },
      { label: "Show in folder", icon: "reveal", action: () => revealItemInDir(one.path) },
    );
  }
  return items;
}

export function collectionMenu(ids: number[], name: string): MenuItem[] {
  return [
    { label: "Play", icon: "play", action: () => store.playIds(ids, 0, name) },
    { label: "Shuffle play", icon: "shuffle", action: async () => { await api.setShuffle(true); await store.playIds(ids, Math.floor(Math.random() * ids.length), name); } },
    { label: "Play next", icon: "queue", action: () => { api.addToQueue(ids, true); store.toast("Playing next"); } },
    { label: "Add to queue", icon: "list", action: () => { api.addToQueue(ids, false); store.toast("Added to queue"); } },
    { label: "Add to playlist", icon: "plus", submenu: playlistSubmenu(ids) },
  ];
}
