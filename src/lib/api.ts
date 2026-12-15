import { invoke, convertFileSrc } from "@tauri-apps/api/core";

export interface Track {
  id: number;
  path: string;
  title: string;
  artist: string;
  album: string;
  albumArtist: string;
  genre: string;
  year: number | null;
  trackNo: number | null;
  discNo: number | null;
  duration: number;
  format: string;
  sampleRate: number | null;
  bitDepth: number | null;
  bitrate: number | null;
  channels: number | null;
  art: string | null;
  color: string | null;
  liked: boolean;
  likedAt: number | null;
  addedAt: number;
  plays: number;
  lastPlayed: number | null;
}

export interface Folder { id: number; path: string; tracks: number }
export interface Playlist { id: number; name: string; trackIds: number[]; createdAt: number; updatedAt: number }
export type Repeat = "off" | "all" | "one";
export interface PlayerState {
  trackId: number | null;
  position: number;
  duration: number;
  playing: boolean;
  volume: number;
  muted: boolean;
  shuffle: boolean;
  repeat: Repeat;
  /** How many more times this song plays; null means until you turn it off. */
  repeatLeft: number | null;
  /** 1 is normal. The pitch stays the same. */
  speed: number;
  /** 1 is normal, 3 is 300%. */
  boost: number;
}
/** The priority queue, the rest of the list, songs added to keep going, and the list's next time around. */
export type Part = "first" | "list" | "more" | "again";
/** Right after this song, at the end of the priority queue, or after the rest of the list. */
export type Place = "top" | "first" | "end";
export interface Upcoming { id: number; part: Part }
export interface QueueView { current: number | null; contextName: string; upcoming: Upcoming[] }
export interface EqSettings { enabled: boolean; preamp: number; gains: number[] }
export interface LyricLine { time: number; text: string }
export interface Lyrics { synced: LyricLine[] | null; plain: string | null; source: string }
export interface Card {
  kind: "mix" | "album" | "artist";
  id: string;
  title: string;
  subtitle: string;
  trackIds: number[];
  art: string[];
  color: string | null;
}
export interface Section { id: string; title: string; cards: Card[] }
export interface ScanProgress { scanning: boolean; done: number; total: number; folder: string }
export interface Outputs {
  devices: string[];
  /** What Windows uses by default. */
  default: string | null;
  /** The saved choice; null follows the default. */
  selected: string | null;
  /** What is playing right now. */
  active: string | null;
}
export interface SiteInfo { url: string; connected: boolean; lastSent: number | null }
export interface SiteProgress { state: "sending" | "done" | "error"; done: number; total: number; text: string; asked: boolean }
export interface SystemInfo { ffmpeg: boolean; sampleRate: number; dataDir: string }

export const api = {
  library: () => invoke<Track[]>("get_library"),
  folders: () => invoke<Folder[]>("get_folders"),
  addFolder: (path: string) => invoke<void>("add_folder", { path }),
  removeFolder: (id: number) => invoke<void>("remove_folder", { id }),
  rescan: () => invoke<void>("rescan"),
  importPaths: (paths: string[]) => invoke<number>("import_paths", { paths }),
  setLiked: (ids: number[], liked: boolean) => invoke<void>("set_liked", { ids, liked }),
  identifyNow: () => invoke<void>("identify_now"),

  play: (ids: number[], start: number, name: string) => invoke<void>("play_tracks", { ids, start, name }),
  toggle: () => invoke<void>("toggle_play"),
  next: () => invoke<void>("next_track"),
  previous: () => invoke<void>("previous_track"),
  seek: (secs: number) => invoke<void>("seek", { secs }),
  setVolume: (volume: number) => invoke<void>("set_volume", { volume }),
  setMuted: (muted: boolean) => invoke<void>("set_muted", { muted }),
  setShuffle: (on: boolean) => invoke<void>("set_shuffle", { on }),
  setRepeat: (mode: Repeat, times: number | null = null) => invoke<void>("set_repeat", { mode, times }),
  playerState: () => invoke<PlayerState>("get_player_state"),
  queue: () => invoke<QueueView>("get_queue"),
  addToQueue: (ids: number[], place: Place) => invoke<void>("add_to_queue", { ids, place }),
  moveInQueue: (from: number, to: number) => invoke<void>("move_in_queue", { from, to }),
  prioritizeInQueue: (index: number, top = false) => invoke<void>("prioritize_in_queue", { index, top }),
  jumpQueue: (index: number) => invoke<void>("jump_queue", { index }),
  removeFromQueue: (index: number) => invoke<void>("remove_from_queue", { index }),
  eq: () => invoke<EqSettings>("get_eq"),
  setEq: (settings: EqSettings) => invoke<void>("set_eq", { settings }),
  spectrum: () => invoke<{ bands: number[]; wave: number[] }>("get_spectrum"),

  playlists: () => invoke<Playlist[]>("get_playlists"),
  createPlaylist: (name: string, ids: number[] = []) => invoke<number>("create_playlist", { name, ids }),
  renamePlaylist: (id: number, name: string) => invoke<void>("rename_playlist", { id, name }),
  deletePlaylist: (id: number) => invoke<void>("delete_playlist", { id }),
  addToPlaylist: (id: number, ids: number[]) => invoke<void>("add_to_playlist", { id, ids }),
  setPlaylistTracks: (id: number, ids: number[]) => invoke<void>("set_playlist_tracks", { id, ids }),

  setBoost: (boost: number) => invoke<void>("set_boost", { boost }),
  setSpeed: (speed: number) => invoke<void>("set_speed", { speed }),
  translation: (id: number) => invoke<Record<string, string>>("get_translation", { id }),
  lyrics: (id: number) => invoke<Lyrics>("get_lyrics", { id }),
  home: () => invoke<Section[]>("get_home"),
  radio: (id: number) => invoke<number[]>("get_radio", { id }),

  deleteSongs: (ids: number[]) => invoke<number>("delete_songs", { ids }),
  site: () => invoke<SiteInfo>("get_site"),
  setSite: (url: string, key: string) => invoke<void>("set_site", { url, key }),
  forgetSite: () => invoke<void>("forget_site"),
  sendToSite: () => invoke<void>("send_to_site"),
  favorites: () => invoke<[number, number][]>("get_favorites"),
  forgetHabits: () => invoke<void>("forget_habits"),

  settings: () => invoke<Record<string, string>>("get_settings"),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  systemInfo: () => invoke<SystemInfo>("system_info"),
  outputs: () => invoke<Outputs>("get_outputs"),
  setOutput: (device: string | null) => invoke<void>("set_output", { device }),
  toggleMini: () => invoke<void>("toggle_mini"),
  quit: () => invoke<void>("quit_app"),
};

export function artUrl(hash: string | null | undefined, small = false): string | null {
  if (!hash) return null;
  return convertFileSrc(small ? `${hash}_s` : hash, "art");
}
