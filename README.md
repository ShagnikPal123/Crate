# Crate

A fast desktop music player for the music you already own. It looks and feels like a streaming app, with no account, no subscription and no API keys, and it never downloads music.

Point Crate at a folder (or drop one onto the window). It finds every song, works out what each one is, and fills in titles, artists, albums and cover art.

## Features

- **Plays almost anything:** MP3, FLAC, WAV, AAC/M4A, ALAC, OGG Vorbis and AIFF built in. Opus, WMA, APE, WavPack and more work when FFmpeg is installed.
- **Sound quality:** a Rust audio engine with 32-bit float output, gapless playback, high-quality resampling only when the device needs it, and a 10-band equalizer with presets. Pick the speakers or headphones to play through from the player bar or Settings.
- **Knows your music:** reads tags and embedded art, falls back to folder images and smart filename parsing ("Artist - Title (Official Video)" → *Artist*, *Title*), and can look up missing info and covers from the free MusicBrainz and Cover Art Archive databases.
- **Suggestions from your own library:** daily mixes, "Because you listened to…", song radio and rediscoveries, all built only from songs you have.
- **Synced lyrics** from `.lrc` files, embedded tags or LRCLIB, with click-to-seek.
- **Playlists, Liked Songs, queue, search, genres, Now Playing view with visualizer.**
- **Windows media keys and overlay, tray icon, mini player, keyboard shortcuts.**
- Light and dark themes, plus reduced-motion and high-contrast support.

## Listen from your phone

[Crate Web](web/README.md) puts your library on a private site that you host yourself for free.

## Requirements

- [Node.js](https://nodejs.org) 20 or newer
- [Rust](https://rustup.rs) (stable) with the MSVC toolchain on Windows
- Windows 10/11 (WebView2 is built into Windows 11)
- Optional: FFmpeg on your PATH for extra formats (`winget install ffmpeg`)

## Run it

```powershell
npm install
npm run tauri dev
```

## Build an installer

```powershell
npm run tauri build
```

The installer is written to `src-tauri/target/release/bundle/nsis/`.

## Tests

```powershell
cd src-tauri
cargo test
```

Two extra tests play real files on your sound device and scan a real folder. They are skipped by default; run them with:

```powershell
$env:CRATE_TEST_MUSIC = "C:\path\to\some\music"
cargo test -- --ignored --nocapture
```

## Privacy

Your library stays on your computer unless you choose to publish it to your own site with [Crate Web](web/README.md). Crate keeps its database and artwork cache in your app-data folder (`%APPDATA%\app.crate.player`) and the desktop app never uploads or moves your files. When online lookup is on (you can turn it off in Settings), only the artist, title and album names of songs missing info are sent to MusicBrainz, Cover Art Archive and LRCLIB.

## Project layout

- `src/`: the interface (Svelte 5 + TypeScript)
- `src-tauri/src/audio/`: decoding, resampling, EQ, output and the spectrum analyzer
- `src-tauri/src/library/`: scanning, tags, artwork and the SQLite database
- `src-tauri/src/identify.rs`, `lyrics.rs`, `suggest.rs`: song lookup, lyrics and recommendations
- `docs/`: the design notes

## License

MIT. See [LICENSE](LICENSE).
