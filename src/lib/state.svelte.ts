import { listen } from "@tauri-apps/api/event";
import { api, type Folder, type Outputs, type PlayerState, type Playlist, type QueueView, type Repeat, type ScanProgress, type SiteInfo, type SiteProgress, type Track } from "./api";
import { norm } from "./format";

export interface Album {
  key: string;
  title: string;
  artist: string;
  year: number | null;
  art: string | null;
  color: string | null;
  tracks: Track[];
  addedAt: number;
  plays: number;
}

export interface Artist {
  key: string;
  name: string;
  tracks: Track[];
  albums: Album[];
  art: string | null;
  color: string | null;
  plays: number;
}

export type Route =
  | { name: "home" }
  | { name: "search"; q?: string }
  | { name: "songs" }
  | { name: "liked" }
  | { name: "albums" }
  | { name: "artists" }
  | { name: "album"; key: string }
  | { name: "artist"; key: string }
  | { name: "playlist"; id: number }
  | { name: "mix"; title: string; subtitle: string; ids: number[]; art: string[]; color: string | null }
  | { name: "genre"; genre: string }
  | { name: "settings" }
  | { name: "nowplaying" };

export interface MenuItem {
  label?: string;
  icon?: string;
  action?: () => void;
  submenu?: MenuItem[];
  danger?: boolean;
  separator?: boolean;
  disabled?: boolean;
  /** Run the action without closing the menu (used by the submenu "Back" item). */
  keepOpen?: boolean;
}

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "error";
}

export function albumKeyOf(t: Track): string {
  return `${(t.albumArtist || t.artist).toLowerCase()}\u001f${t.album.toLowerCase()}`;
}

function byDiscTrack(a: Track, b: Track) {
  return (a.discNo ?? 1) - (b.discNo ?? 1) || (a.trackNo ?? 9999) - (b.trackNo ?? 9999) || a.title.localeCompare(b.title);
}

class Store {
  tracks = $state.raw<Track[]>([]);
  byId = $state.raw(new Map<number, Track>());
  playlists = $state.raw<Playlist[]>([]);
  folders = $state.raw<Folder[]>([]);
  loaded = $state(false);

  player = $state<PlayerState>({
    trackId: null, position: 0, duration: 0, playing: false, volume: 0.8, muted: false, shuffle: false, repeat: "off", repeatLeft: null, speed: 1, boost: 1,
  });
  /** performance.now() when `player.position` was last received, for smooth interpolation. */
  positionAt = $state(0);
  /** Ticks every animation frame while playing (driven by App). */
  now = $state(performance.now());
  livePos = $derived(
    Math.min(
      this.player.duration || Number.MAX_VALUE,
      this.player.position + (this.player.playing ? (Math.max(0, this.now - this.positionAt) / 1000) * (this.player.speed || 1) : 0),
    ),
  );
  queue = $state.raw<QueueView>({ current: null, contextName: "", upcoming: [] });

  route = $state<Route>({ name: "home" });
  back: Route[] = [];
  forward: Route[] = [];
  canBack = $state(false);
  canForward = $state(false);
  /** Which way the last navigation went, so pages slide in from that side. */
  navDir: 1 | -1 = 1;

  panel = $state<"queue" | "lyrics" | null>(null);
  /** What the Now Playing page shows next to the cover. */
  stage = $state<"lyrics" | "bars" | "wave">("lyrics");
  /** Lyrics are in one place at a time: on Now Playing they belong to the page, so the panel steps aside. */
  side = $derived(this.route.name === "nowplaying" && this.panel === "lyrics" ? null : this.panel);
  lyricsOpen = $derived(this.route.name === "nowplaying" ? this.stage === "lyrics" : this.panel === "lyrics");
  eqOpen = $state(false);
  /** With `up`, the menu sits above `y` instead of below it. */
  menu = $state<{ x: number; y: number; items: MenuItem[]; up?: boolean } | null>(null);
  toasts = $state<Toast[]>([]);
  /** With `text`, it asks for a yes instead of a name. */
  dialog = $state<{ title: string; value: string; confirm: string; text?: string; onSubmit: (v: string) => void } | null>(null);
  site = $state.raw<SiteInfo>({ url: "", connected: false, lastSent: null });
  sending = $state.raw<SiteProgress | null>(null);
  scan = $state<ScanProgress>({ scanning: false, done: 0, total: 0, folder: "" });
  identify = $state<[number, number]>([0, 0]);
  settings = $state<Record<string, string>>({});
  dragOver = $state(false);
  outputs = $state.raw<Outputs>({ devices: [], default: null, selected: null, active: null });
  sidebarFilter = $state<"playlists" | "albums" | "artists">("playlists");

  current = $derived(this.player.trackId != null ? this.byId.get(this.player.trackId) ?? null : null);

  albums = $derived.by(() => {
    const map = new Map<string, Album>();
    for (const t of this.tracks) {
      if (!t.album) continue;
      const k = albumKeyOf(t);
      let a = map.get(k);
      if (!a) {
        a = { key: k, title: t.album, artist: t.albumArtist || t.artist, year: t.year, art: t.art, color: t.color, tracks: [], addedAt: t.addedAt, plays: 0 };
        map.set(k, a);
      }
      a.tracks.push(t);
      a.art ??= t.art;
      a.color ??= t.color;
      a.year ??= t.year;
      a.addedAt = Math.max(a.addedAt, t.addedAt);
      a.plays += t.plays;
    }
    for (const a of map.values()) a.tracks.sort(byDiscTrack);
    return map;
  });

  artists = $derived.by(() => {
    const map = new Map<string, Artist>();
    const add = (name: string, t: Track) => {
      const k = name.toLowerCase();
      let a = map.get(k);
      if (!a) {
        a = { key: k, name, tracks: [], albums: [], art: null, color: null, plays: 0 };
        map.set(k, a);
      }
      a.tracks.push(t);
      a.art ??= t.art;
      a.color ??= t.color;
      a.plays += t.plays;
    };
    for (const t of this.tracks) {
      if (t.artist) add(t.artist, t);
      if (t.albumArtist && t.albumArtist.toLowerCase() !== t.artist.toLowerCase()) add(t.albumArtist, t);
    }
    for (const al of this.albums.values()) {
      const a = map.get(al.artist.toLowerCase());
      if (a) a.albums.push(al);
    }
    for (const a of map.values()) a.albums.sort((x, y) => (y.year ?? 0) - (x.year ?? 0));
    return map;
  });

  liked = $derived(this.tracks.filter((t) => t.liked).sort((a, b) => (b.likedAt ?? 0) - (a.likedAt ?? 0)));

  // ---------------- navigation ----------------
  go(r: Route) {
    if (JSON.stringify(r) === JSON.stringify(this.route)) return;
    if (r.name === "nowplaying" && this.panel === "lyrics") this.stage = "lyrics";
    this.back.push($state.snapshot(this.route) as Route);
    this.forward = [];
    this.navDir = 1;
    this.route = r;
    this.syncNav();
    document.getElementById("main-scroll")?.scrollTo({ top: 0 });
  }
  goBack() {
    const r = this.back.pop();
    if (!r) return;
    this.forward.push($state.snapshot(this.route) as Route);
    this.navDir = -1;
    this.route = r;
    this.syncNav();
  }
  goForward() {
    const r = this.forward.pop();
    if (!r) return;
    this.back.push($state.snapshot(this.route) as Route);
    this.navDir = 1;
    this.route = r;
    this.syncNav();
  }
  private syncNav() {
    this.canBack = this.back.length > 0;
    this.canForward = this.forward.length > 0;
  }
  goAlbum(t: Track) {
    if (t.album) this.go({ name: "album", key: albumKeyOf(t) });
  }
  goArtist(name: string) {
    if (name) this.go({ name: "artist", key: name.toLowerCase() });
  }

  // ---------------- data ----------------
  async loadLibrary() {
    const [tracks, playlists, folders] = await Promise.all([api.library(), api.playlists(), api.folders()]);
    this.tracks = tracks;
    this.byId = new Map(tracks.map((t) => [t.id, t]));
    this.playlists = playlists;
    this.folders = folders;
    this.loaded = true;
  }
  async loadOutputs() {
    this.outputs = await api.outputs();
  }
  async setOutput(device: string | null) {
    try {
      await api.setOutput(device);
      await this.loadOutputs();
      this.toast(`Playing on ${this.outputs.active ?? "your default output"}`);
    } catch (e) {
      this.toast(`Couldn't switch: ${e}`, "error");
      await this.loadOutputs();
    }
  }
  async loadPlaylists() {
    this.playlists = await api.playlists();
  }

  seek(seconds: number) {
    this.player.position = seconds;
    this.positionAt = performance.now();
    api.seek(seconds);
  }
  toggleShuffle() {
    this.toast(this.player.shuffle ? "Shuffle is off" : "Shuffle is on");
    api.setShuffle(!this.player.shuffle);
  }
  cycleRepeat() {
    this.repeat(({ off: "all", all: "one", one: "off" } as const)[this.player.repeat]);
  }
  /** `times`: how many more times this song plays. */
  repeat(mode: Repeat, times: number | null = null) {
    this.toast(repeatLabel({ repeat: mode, repeatLeft: times }));
    api.setRepeat(mode, times);
  }
  toggleLyrics() {
    if (this.route.name !== "nowplaying") this.panel = this.panel === "lyrics" ? null : "lyrics";
    else this.stage = this.stage === "lyrics" ? "wave" : "lyrics";
  }

  toast(text: string, kind: "info" | "error" = "info") {
    const id = Math.random();
    this.toasts = [...this.toasts, { id, text, kind }];
    setTimeout(() => (this.toasts = this.toasts.filter((t) => t.id !== id)), kind === "error" ? 6000 : 2800);
  }

  async setLiked(ids: number[], liked: boolean) {
    // Optimistic update, then reconcile with the library-changed event.
    const now = Date.now() / 1000;
    this.tracks = this.tracks.map((t) => (ids.includes(t.id) ? { ...t, liked, likedAt: liked ? now : null } : t));
    this.byId = new Map(this.tracks.map((t) => [t.id, t]));
    await api.setLiked(ids, liked);
    this.toast(liked ? (ids.length > 1 ? `Added ${ids.length} songs to Liked Songs` : "Added to Liked Songs") : "Removed from Liked Songs");
  }

  async playIds(ids: number[], start = 0, name = "") {
    if (!ids.length) return;
    await api.play(ids, start, name);
  }

  async startRadio(t: Track) {
    const ids = await api.radio(t.id);
    await api.play(ids, 0, `${t.title} Radio`);
    this.toast(`Playing ${t.title} Radio`);
  }

  ask(title: string, value: string, confirm: string, onSubmit: (v: string) => void) {
    this.dialog = { title, value, confirm, onSubmit };
  }

  confirm(title: string, text: string, confirm: string, onSubmit: () => void) {
    this.dialog = { title, value: "", confirm, text, onSubmit };
  }

  /** The files go to the Recycle Bin, so this can be undone there. */
  deleteSongs(tracks: Track[]) {
    const one = tracks.length === 1;
    const what = one ? tracks[0].title : `${tracks.length} songs`;
    const text =
      (one ? "Its file moves to the Recycle Bin, where you can still get it back." : "Their files move to the Recycle Bin, where you can still get them back.") +
      (this.site.connected ? ` ${one ? "It's" : "They're"} also removed from your phone.` : "");
    this.confirm(`Delete ${what}?`, text, "Delete", async () => {
      try {
        await api.deleteSongs(tracks.map((t) => t.id));
        this.toast(`Moved ${what} to the Recycle Bin`);
      } catch (e) {
        this.toast(String(e), "error");
      }
    });
  }

  async loadSite() {
    this.site = await api.site();
  }
  sendToPhone() {
    if (!this.site.connected) return this.go({ name: "settings" });
    this.sending = { state: "sending", done: 0, total: 0, text: "Looking for new songs", asked: true };
    api.sendToSite();
  }
  private onSite(p: SiteProgress) {
    this.sending = p;
    if (p.state === "sending") return;
    if (p.state === "done") this.loadSite();
    if (p.asked || p.state === "done") this.toast(p.text, p.state === "error" ? "error" : "info");
  }

  async newPlaylist(ids: number[] = []) {
    const n = this.playlists.length + 1;
    this.ask("Create playlist", `My Playlist #${n}`, "Create", async (name) => {
      const id = await api.createPlaylist(name.trim() || `My Playlist #${n}`, ids);
      await this.loadPlaylists();
      this.go({ name: "playlist", id });
      if (ids.length) this.toast(`Added to ${name}`);
    });
  }

  async addToPlaylist(pid: number, ids: number[]) {
    await api.addToPlaylist(pid, ids);
    await this.loadPlaylists();
    const p = this.playlists.find((p) => p.id === pid);
    this.toast(`Added to ${p?.name ?? "playlist"}`);
  }

  search(q: string) {
    const terms = norm(q).split(/\s+/).filter(Boolean);
    if (!terms.length) return { tracks: [] as Track[], albums: [] as Album[], artists: [] as Artist[] };
    const score = (fields: string[]): number => {
      let s = 0;
      for (const term of terms) {
        let best = 0;
        for (let i = 0; i < fields.length; i++) {
          const f = fields[i];
          const w = i === 0 ? 3 : 1;
          if (f.startsWith(term)) best = Math.max(best, 4 * w);
          else if (f.includes(" " + term)) best = Math.max(best, 3 * w);
          else if (f.includes(term)) best = Math.max(best, 1 * w);
        }
        if (!best) return 0;
        s += best;
      }
      return s;
    };
    const tracks = this.tracks
      .map((t) => [score([norm(t.title), norm(t.artist), norm(t.album)]) + Math.min(t.plays, 20) * 0.05, t] as const)
      .filter(([s]) => s > 0)
      .sort((a, b) => b[0] - a[0])
      .slice(0, 100)
      .map(([, t]) => t);
    const albums = [...this.albums.values()]
      .map((a) => [score([norm(a.title), norm(a.artist)]), a] as const)
      .filter(([s]) => s > 0)
      .sort((a, b) => b[0] - a[0])
      .slice(0, 20)
      .map(([, a]) => a);
    const artists = [...this.artists.values()]
      .map((a) => [score([norm(a.name)]), a] as const)
      .filter(([s]) => s > 0)
      .sort((a, b) => b[0] - a[0] || b[1].tracks.length - a[1].tracks.length)
      .slice(0, 20)
      .map(([, a]) => a);
    return { tracks, albums, artists };
  }

  // ---------------- events ----------------
  async init() {
    await Promise.all([
      this.loadLibrary(),
      api.playerState().then((s) => this.setPlayer(s)),
      api.queue().then((q) => (this.queue = q)),
      api.settings().then((s) => (this.settings = s)),
      this.loadOutputs().catch(() => {}),
      this.loadSite().catch(() => {}),
    ]);
    applyTheme(this.settings.theme);
    applyMotion(this.settings.motion);
    listen<PlayerState>("player-state", (e) => this.setPlayer(e.payload));
    listen<QueueView>("queue-changed", (e) => (this.queue = e.payload));
    listen("library-changed", () => this.loadLibrary());
    listen<ScanProgress>("scan-progress", (e) => (this.scan = e.payload));
    listen<[number, number]>("identify-progress", (e) => (this.identify = e.payload));
    listen<SiteProgress>("site-progress", (e) => this.onSite(e.payload));
    listen<string>("site-note", (e) => this.toast(e.payload));
    listen<string>("player-error", (e) => this.toast(e.payload, "error"));
  }

  setPlayer(s: PlayerState) {
    this.player = s;
    this.positionAt = performance.now();
  }
}

export function repeatLabel(p: { repeat: Repeat; repeatLeft: number | null }): string {
  if (p.repeat === "one" && p.repeatLeft != null) return `Repeating this song ${p.repeatLeft === 1 ? "1 more time" : `${p.repeatLeft} more times`}`;
  return { off: "Repeat is off", all: "Repeating the whole list", one: "Repeating this song" }[p.repeat];
}

export function applyTheme(theme: string | undefined) {
  const t = theme === "light" || theme === "dark" ? theme : "system";
  document.documentElement.dataset.theme = t;
}

const windowsCalm = window.matchMedia("(prefers-reduced-motion: reduce)");
let motionSetting: string | undefined;

/** "on" and "off" win; anything else follows the Windows "Animation effects" setting. */
export function applyMotion(setting: string | undefined) {
  motionSetting = setting;
  document.documentElement.dataset.motion = animationsOn() ? "on" : "off";
}
windowsCalm.addEventListener("change", () => applyMotion(motionSetting));

export function animationsOn(): boolean {
  return motionSetting === "on" || (motionSetting !== "off" && !windowsCalm.matches);
}

export const store = new Store();
