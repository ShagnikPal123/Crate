# Crate — design

## Intent
A Spotify-style desktop music player for music the user already owns (bought or found on their own).
No Spotify, no account, no login, no API keys, no downloading from inside the app.
Same layout/feel as Spotifast (crmne/spotifast), with an Apple-design + impeccable visual polish.

## Goals
- Point at folders; the app scans, watches, identifies songs, finds cover art.
- Play almost any audio file with the best possible quality and speed (Rust audio path).
- Spotify-like UI: sidebar (Home, Search, Liked, Playlists, Artists, Albums), main view, right panel (Queue / Lyrics), bottom player bar.
- Suggestions built only from the user's library.
- Extras: synced lyrics, 10-band EQ, media keys + Windows media overlay + tray + mini player, visualizer.

## Non-goals / anti-goals
- No downloading music, no streaming service, no login, no API keys to paste.
- No online "discovery" of songs the user doesn't own.
- Must not copy/move the user's files.

## Approaches considered
1. **Pure Rust egui** (like Spotifast): fastest, single binary; glass/typography/motion look rough. Rejected.
2. **Tauri 2: Rust core + web UI** — chosen. Rust does decode/playback/EQ/FFT/scan/DB/lookups; UI in a system WebView2 (no bundled browser). Gets both speed and the polished look.
3. Electron: heavy, not Rust. Rejected.

## Decided how
- Tauri 2, Svelte 5 + Vite frontend, TypeScript.
- Audio: symphonia (decode MP3/FLAC/WAV/AAC/M4A/ALAC/OGG Vorbis/AIFF/ADPCM), cpal output, rubato resample when device rate differs, biquad 10-band EQ, rustfft spectrum. Opus/WMA via FFmpeg on PATH if present (transcode to PCM pipe), otherwise reported as unsupported.
- Library: rusqlite (bundled), lofty for tags + embedded art, notify for folder watching, rayon for parallel scan. Files referenced in place.
- Identification (no keys): tags → filename/folder parsing → MusicBrainz search (UA header, 1 req/s) → Cover Art Archive. Cached; toggle in Settings.
- Lyrics: sidecar .lrc → embedded lyrics → LRCLIB (no key).
- Suggestions: offline mixes (On repeat, genre, decade, Because you played, Rediscover, song radio by artist/genre/year/co-play).
- Desktop: souvlaki (SMTC media overlay + media keys), Tauri tray, mini player window.
- Windows first; code kept portable.

## Builder's calls
- App name "Crate", dark theme default with light option, accent derived from artwork.
- Data stored in the OS app-data dir (crate.db, art cache).
