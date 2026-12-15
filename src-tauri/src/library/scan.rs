//! Folder scanning: walk, skip unchanged files, read tags in parallel, write in batches.

use super::db::TrackRecord;
use super::{art::find_folder_image, names, tags, Library};
use parking_lot::Mutex;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const AUDIO_EXT: &[&str] = &[
    "mp3", "flac", "wav", "wave", "m4a", "m4b", "mp4", "aac", "alac", "ogg", "oga", "opus", "aif", "aiff", "aifc",
    "wma", "ape", "wv", "mka", "webm", "caf", "dsf", "dff", "mpc", "mp2", "mp1", "ac3", "amr", "tta",
];

pub fn is_audio(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name.starts_with("._") {
        return false;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub scanning: bool,
    pub done: usize,
    pub total: usize,
    pub folder: String,
}

type DirArt = Mutex<HashMap<PathBuf, Option<(String, String)>>>;

pub fn file_stamp(path: &Path) -> (i64, i64) {
    std::fs::metadata(path)
        .map(|m| {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            (mtime, m.len() as i64)
        })
        .unwrap_or((0, 0))
}

pub fn build_record(
    lib: &Library,
    path: &Path,
    root: Option<&Path>,
    folder_id: Option<i64>,
    dir_art: &DirArt,
) -> TrackRecord {
    let (mtime, size) = file_stamp(path);
    let meta = tags::read(path).unwrap_or_default();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let parsed = names::parse_filename(stem);
    let dirs: Vec<String> = match (root, path.parent()) {
        (Some(root), Some(parent)) => parent
            .strip_prefix(root)
            .map(|rel| rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect())
            .unwrap_or_default(),
        _ => vec![],
    };
    let (dir_artist, dir_album, dir_year) = names::infer_from_dirs(&dirs);
    let has_tags = meta.title.is_some();
    // A folder name is only trusted as the album when it plausibly is one for this file:
    // the file names no artist, the folder's artist matches it, or the file is numbered like an album track.
    let file_artist = meta.artist.clone().or_else(|| if has_tags { None } else { parsed.artist.clone() });
    let dir_fits = match (&file_artist, &dir_artist) {
        (None, _) => true,
        (Some(a), Some(d)) => a.eq_ignore_ascii_case(d),
        (Some(_), None) => meta.track_no.or(parsed.track_no).is_some(),
    };
    let (dir_artist, dir_album, dir_year) = if dir_fits { (dir_artist, dir_album, dir_year) } else { (None, None, None) };

    let mut art = None;
    if let Some(bytes) = &meta.picture {
        art = lib.art.store(bytes);
    }
    if art.is_none() {
        if let Some(dir) = path.parent() {
            let cached = dir_art.lock().get(dir).cloned();
            art = match cached {
                Some(v) => v,
                None => {
                    let found = find_folder_image(dir).and_then(|p| lib.art.store_file(&p));
                    dir_art.lock().insert(dir.to_path_buf(), found.clone());
                    found
                }
            };
        }
    }

    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_uppercase();
    TrackRecord {
        path: path.to_string_lossy().to_string(),
        folder_id,
        title: meta.title.clone().unwrap_or_else(|| if parsed.title.is_empty() { stem.to_string() } else { parsed.title.clone() }),
        artist: meta
            .artist
            .clone()
            .or_else(|| meta.album_artist.clone())
            .or_else(|| if has_tags { None } else { parsed.artist.clone() })
            .or(dir_artist)
            .unwrap_or_default(),
        album: meta.album.clone().or(dir_album).unwrap_or_default(),
        album_artist: meta.album_artist.clone().unwrap_or_default(),
        genre: meta.genre.clone().unwrap_or_default(),
        year: meta.year.or(dir_year),
        track_no: meta.track_no.or(parsed.track_no),
        disc_no: meta.disc_no,
        duration: meta.duration,
        format: ext,
        sample_rate: meta.sample_rate,
        bit_depth: meta.bit_depth,
        bitrate: meta.bitrate,
        channels: meta.channels,
        art: art.as_ref().map(|a| a.0.clone()),
        art_color: art.map(|a| a.1),
        mtime,
        size,
        has_tags,
        embedded_lyrics: meta.lyrics,
    }
}

/// Scans one watched folder incrementally.
pub fn scan_folder(lib: &Library, folder_id: i64, root: &Path, progress: &dyn Fn(ScanProgress)) -> usize {
    let label = root.to_string_lossy().to_string();
    progress(ScanProgress { scanning: true, done: 0, total: 0, folder: label.clone() });

    let files: Vec<PathBuf> = WalkDir::new(root)
        .follow_links(true)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && is_audio(e.path()))
        .map(|e| e.into_path())
        .collect();

    let existing = lib.db.file_index(Some(folder_id)).unwrap_or_default();
    let seen: HashSet<String> = files.iter().map(|p| p.to_string_lossy().to_string()).collect();
    let removed: Vec<i64> = existing.iter().filter(|(p, _)| !seen.contains(*p)).map(|(_, v)| v.0).collect();
    if !removed.is_empty() {
        let _ = lib.db.delete_tracks(&removed);
    }

    let changed: Vec<PathBuf> = files
        .into_iter()
        .filter(|p| {
            let key = p.to_string_lossy().to_string();
            match existing.get(&key) {
                Some((_, mtime, size)) => file_stamp(p) != (*mtime, *size),
                None => true,
            }
        })
        .collect();

    let total = changed.len();
    let dir_art: DirArt = Mutex::new(HashMap::new());
    let mut done = 0;
    for chunk in changed.chunks(48) {
        let recs: Vec<TrackRecord> =
            chunk.par_iter().map(|p| build_record(lib, p, Some(root), Some(folder_id), &dir_art)).collect();
        if let Err(e) = lib.db.upsert_tracks(&recs) {
            log::error!("db write failed: {e}");
        }
        done += chunk.len();
        progress(ScanProgress { scanning: true, done, total, folder: label.clone() });
    }
    total + removed.len()
}

/// Indexes individual files (dropped onto the window), not tied to a watched folder.
pub fn scan_files(lib: &Library, paths: &[PathBuf]) -> usize {
    let dir_art: DirArt = Mutex::new(HashMap::new());
    let recs: Vec<TrackRecord> = paths
        .par_iter()
        .filter(|p| p.is_file() && is_audio(p))
        .map(|p| build_record(lib, p, None, None, &dir_art))
        .collect();
    let n = recs.len();
    let _ = lib.db.upsert_tracks(&recs);
    n
}

/// Removes loose (non-folder) tracks whose files are gone.
pub fn prune_loose(lib: &Library) {
    if let Ok(idx) = lib.db.file_index(None) {
        let gone: Vec<i64> = idx.iter().filter(|(p, _)| !Path::new(p).exists()).map(|(_, v)| v.0).collect();
        if !gone.is_empty() {
            let _ = lib.db.delete_tracks(&gone);
        }
    }
}

#[cfg(test)]
mod scan_smoke {
    use super::*;

    /// CRATE_TEST_MUSIC=<dir> cargo test scan_smoke -- --ignored --nocapture
    #[test]
    #[ignore]
    fn scan_smoke() {
        let root = PathBuf::from(std::env::var("CRATE_TEST_MUSIC").unwrap());
        let data = std::env::temp_dir().join(format!("crate-scan-{}", std::process::id()));
        let lib = Library::open(data.clone()).unwrap();
        let fid = lib.db.add_folder(&root.to_string_lossy()).unwrap();
        let n = scan_folder(&lib, fid, &root, &|_| {});
        let tracks = lib.db.all_tracks().unwrap();
        for t in &tracks {
            println!(
                "{:<28} | {:<14} | {:<12} | {:<10} | #{:?} {:?} | {:>5.1}s | {} {:?}Hz {:?}bit | art={}",
                t.title, t.artist, t.album, t.genre, t.track_no, t.year, t.duration, t.format, t.sample_rate, t.bit_depth,
                t.art.is_some()
            );
        }
        assert_eq!(n, 6);
        let by = |title: &str| tracks.iter().find(|t| t.title == title).unwrap_or_else(|| panic!("missing {title}"));
        let neon = by("Neon Avenue");
        assert_eq!(neon.artist, "Lumen Fields");
        assert_eq!(neon.year, Some(2023));
        assert!(neon.art.is_some());
        assert!(by("Afterglow").art.is_some(), "folder cover.png should be used for the untagged-art mp3");
        let moons = by("Paper Moons");
        assert_eq!(moons.artist, "Velvet Static");
        let hours = by("Small Hours");
        assert_eq!(hours.artist, "Orbit Lane");
        let tide = by("High Tide");
        assert_eq!(tide.sample_rate, Some(96000));
        // Second scan is incremental: nothing changes.
        assert_eq!(scan_folder(&lib, fid, &root, &|_| {}), 0);
        drop(lib);
        let _ = std::fs::remove_dir_all(data);
    }
}
