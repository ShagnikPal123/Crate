import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { api, type Part, type Place, type Track } from "./api";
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

/** Headphones or speaker, going by the device's name. */
export function outputIcon(name: string | null): string {
  return /head|ear|buds|airpods/i.test(name ?? "") ? "headphones" : "speaker";
}

/** Every audio output, one click each, with a tick on the current choice. */
export function outputPicker(): MenuItem[] {
  const o = store.outputs;
  return [
    { label: "System default", icon: o.selected == null ? "check" : "speaker", action: () => store.setOutput(null) },
    { separator: true },
    ...o.devices.map((d) => ({ label: d, icon: o.selected === d ? "check" : outputIcon(d), action: () => store.setOutput(d) })),
  ];
}

export const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];

/** Playback speeds, with a tick on the current one. */
export function speedPicker(): MenuItem[] {
  const now = store.player.speed;
  return SPEEDS.map((s) => ({
    label: s === 1 ? "Normal speed" : `${s}× ${s < 1 ? "slower" : "faster"}`,
    icon: s === now ? "check" : undefined,
    action: async () => {
      await api.setSpeed(s);
      store.toast(s === 1 ? "Playing at normal speed" : `Playing at ${s}× speed`);
    },
  }));
}

/** How many more times this song plays. */
export function repeatPicker(): MenuItem[] {
  const p = store.player;
  const pick = (times: number | null, label: string) => ({
    label,
    icon: p.repeat === "one" && p.repeatLeft === times ? "check" : undefined,
    action: () => store.repeat("one", times),
  });
  return [
    { label: "Repeat this song", disabled: true },
    ...[1, 2, 3, 5, 10].map((n) => pick(n, n === 1 ? "1 more time" : `${n} more times`)),
    pick(null, "Until I turn it off"),
    { separator: true },
    { label: "Repeat the whole list", icon: p.repeat === "all" ? "check" : undefined, action: () => store.repeat("all") },
    { label: "Don't repeat", icon: p.repeat === "off" ? "check" : undefined, action: () => store.repeat("off") },
  ];
}

const BOOSTS = [1, 1.25, 1.5, 2, 2.5, 3];

/** Volume boost, with a tick on the current one. */
export function boostPicker(): MenuItem[] {
  const now = store.player.boost;
  return BOOSTS.map((b) => ({
    label: b === 1 ? "No boost" : `${b * 100}% volume`,
    icon: b === now ? "check" : undefined,
    action: async () => {
      await api.setBoost(b);
      store.toast(b === 1 ? "Volume boost is off" : `Volume boosted to ${b * 100}%`);
    },
  }));
}

/** Opens a menu next to an element: below it, or above it in the lower half of the window, e.g. a ⋯ or + button. */
export function openMenuAt(el: HTMLElement, items: MenuItem[]) {
  const r = el.getBoundingClientRect();
  const up = r.top > window.innerHeight / 2;
  store.menu = { x: r.left, y: up ? r.top - 8 : r.bottom + 4, items, up };
}

const PLACES: [Place, string, string, string][] = [
  ["top", "Play next", "top", "Playing next"],
  ["first", "Add to priority queue", "up", "Added to your priority queue"],
  ["end", "Add to the end of the queue", "end", "Added to the end of the queue"],
];
function queueItems(ids: number[]): MenuItem[] {
  return PLACES.map(([place, label, icon, done]) => ({ label, icon, action: () => { api.addToQueue(ids, place); store.toast(done); } }));
}

/** For song `n` in the queue. */
export function queueMenu(t: Track, n: number, part: Part): MenuItem[] {
  const last = store.queue.upcoming.filter((u) => u.part !== "again").length - 1;
  return [
    { label: "Play now", icon: "play", action: () => api.jumpQueue(n) },
    { label: "Play next", icon: "top", action: () => api.prioritizeInQueue(n, true) },
    ...(part === "first" ? [] : [{ label: "Move to priority queue", icon: "up", action: () => api.prioritizeInQueue(n) }]),
    ...(n >= last ? [] : [{ label: "Move to the end", icon: "end", action: () => api.moveInQueue(n, last) }]),
    { label: "Remove from queue", icon: "close", action: () => api.removeFromQueue(n) },
    { separator: true },
    ...trackMenu([t]).slice(PLACES.length),
  ];
}

/** Context menu for one or more selected tracks. */
export function trackMenu(tracks: Track[], opts: { playlistId?: number; removeIndices?: number[] } = {}): MenuItem[] {
  const ids = tracks.map((t) => t.id);
  const one = tracks.length === 1 ? tracks[0] : null;
  const allLiked = tracks.every((t) => t.liked);
  const items: MenuItem[] = [
    ...queueItems(ids),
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
  items.push({ label: one ? "Delete song…" : `Delete ${ids.length} songs…`, icon: "trash", danger: true, action: () => store.deleteSongs(tracks) });
  return items;
}

export function collectionMenu(ids: number[], name: string): MenuItem[] {
  return [
    { label: "Play", icon: "play", action: () => store.playIds(ids, 0, name) },
    { label: "Shuffle play", icon: "shuffle", action: async () => { await api.setShuffle(true); await store.playIds(ids, Math.floor(Math.random() * ids.length), name); } },
    ...queueItems(ids),
    { label: "Add to playlist", icon: "plus", submenu: playlistSubmenu(ids) },
  ];
}
