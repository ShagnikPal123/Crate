# Crate Implementation Plan

**Goal:** Spotify-style local music player (Tauri 2 + Rust core + Svelte 5 UI) per `docs/design.md`.
**Execution:** native, in one session (user asked for a one-shot build).

## Global constraints
- No API keys, no login, no downloading. Network only to musicbrainz.org, coverartarchive.org, lrclib.net, all toggleable.
- User files are never moved, renamed or written.
- Windows first; no Windows-only code outside `media.rs` cfg blocks.

## File map
```
src-tauri/src/
  lib.rs            app setup, state, tray, events, command registration
  commands.rs       all #[tauri::command] fns (thin; delegate)
  audio/mod.rs      Engine: control thread, status poller, public API
  audio/output.rs   cpal stream, callback (ring consume, pause ramp, volume, EQ, analysis tap)
  audio/source.rs   Source trait; SymphoniaSource; FfmpegSource
  audio/resample.rs rubato adapter + channel mapping to device layout
  audio/eq.rs       RBJ peaking biquads, 10 bands, lock-free params        [tests]
  audio/spectrum.rs analysis ring + FFT → 64 log bands + waveform
  queue.rs          context queue + user queue, shuffle/repeat, peek/advance [tests]
  library/db.rs     rusqlite schema + queries
  library/scan.rs   walk, filter by ext, incremental by mtime/size, rayon tag read
  library/tags.rs   lofty read → TrackMeta + art bytes + embedded lyrics
  library/names.rs  filename/folder parsing + junk stripping                [tests]
  library/art.rs    art store (hash, 800px + 200px jpg, dominant color)
  library/watch.rs  notify debouncer → rescan
  identify.rs       MusicBrainz + Cover Art Archive background filler
  lyrics.rs         .lrc sidecar → embedded → LRCLIB; LRC parser           [tests]
  suggest.rs        home sections, mixes, radio                            [tests]
  media.rs          souvlaki SMTC thread (media keys + overlay)
src/ (Svelte 5 + TS)
  app.css, main.ts, App.svelte, lib/{api.ts,state.svelte.ts,format.ts,keys.ts}
  components/{Sidebar,PlayerBar,RightPanel,TrackList,Cover,Menu,Equalizer,Visualizer,Slider,Toast}.svelte
  views/{Home,Search,Songs,Liked,Playlist,Album,Albums,Artist,Artists,Settings,NowPlaying,Mini}.svelte
```

## Tasks
1. Scaffold (package.json, vite, tauri.conf, Cargo.toml, icons). Verify: `cargo check`.
2. Pure logic with tests: names.rs, lyrics LRC parser, eq.rs, queue.rs, suggest.rs radio scoring. Verify: `cargo test`.
3. Audio engine (source/resample/output/spectrum/mod). Verify: compiles; manual play test with a generated WAV.
4. Library (db/tags/art/scan/watch) + identify + lyrics fetch. Verify: scan a temp folder of generated files.
5. Commands + lib.rs wiring, tray, mini window, media controls, state persistence.
6. UI (impeccable + apple-design guidance). Verify: `npm run build`, launch dev app, click through every view.

## Review focus
- Folder with thousands of files / nested dirs / non-audio files: scan stays responsive, progress shown.
- Untagged files ("01 - Artist - Title (Official Video).mp3"): sensible title/artist.
- Unsupported codec without FFmpeg: clear message, skip to next track, no hang.
- Seeking and next/prev rapidly: no stale audio, no deadlock.
- Offline (no network): identification/lyrics fail quietly, app fully usable.
