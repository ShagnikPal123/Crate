//! SQLite library database.

use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub duration: f64,
    pub format: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub bitrate: Option<u32>,
    pub channels: Option<u32>,
    pub art: Option<String>,
    pub color: Option<String>,
    pub liked: bool,
    pub liked_at: Option<i64>,
    pub added_at: i64,
    pub plays: i64,
    pub last_played: Option<i64>,
}

/// What the scanner writes for one file.
#[derive(Debug, Clone, Default)]
pub struct TrackRecord {
    pub path: String,
    pub folder_id: Option<i64>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub duration: f64,
    pub format: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub bitrate: Option<u32>,
    pub channels: Option<u32>,
    pub art: Option<String>,
    pub art_color: Option<String>,
    pub mtime: i64,
    pub size: i64,
    pub has_tags: bool,
    pub embedded_lyrics: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: i64,
    pub path: String,
    pub tracks: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub track_ids: Vec<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// How a song went so far.
#[derive(Debug, Clone, Copy, Default)]
pub struct Habits {
    pub seconds: f64,
    pub finished: f64,
    pub skipped: f64,
    pub repeats: f64,
    pub added: f64,
}

/// What Crate worked out about a file it sends to your site.
#[derive(Debug, Clone)]
pub struct SentFile {
    pub mtime: i64,
    pub size: i64,
    pub sha: String,
    /// Seconds of silence at the start and end.
    pub head: f64,
    pub tail: f64,
}

/// Fields the online identifier may fill in.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct IdentifyPatch {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<i32>,
    pub art: Option<String>,
}

pub struct Db {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = r#"
PRAGMA journal_mode=WAL;
PRAGMA synchronous=NORMAL;
PRAGMA foreign_keys=OFF;
CREATE TABLE IF NOT EXISTS folders(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, added_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS tracks(
  id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, folder_id INTEGER,
  title TEXT NOT NULL DEFAULT '', artist TEXT NOT NULL DEFAULT '', album TEXT NOT NULL DEFAULT '',
  album_artist TEXT NOT NULL DEFAULT '', genre TEXT NOT NULL DEFAULT '', year INTEGER,
  track_no INTEGER, disc_no INTEGER, duration REAL NOT NULL DEFAULT 0, format TEXT NOT NULL DEFAULT '',
  sample_rate INTEGER, bit_depth INTEGER, bitrate INTEGER, channels INTEGER, art TEXT,
  mtime INTEGER NOT NULL DEFAULT 0, size INTEGER NOT NULL DEFAULT 0, added_at INTEGER NOT NULL,
  liked INTEGER NOT NULL DEFAULT 0, liked_at INTEGER, id_state INTEGER NOT NULL DEFAULT 0,
  has_tags INTEGER NOT NULL DEFAULT 0, embedded_lyrics TEXT);
CREATE INDEX IF NOT EXISTS tracks_folder ON tracks(folder_id);
CREATE TABLE IF NOT EXISTS art(hash TEXT PRIMARY KEY, color TEXT);
CREATE TABLE IF NOT EXISTS playlists(id INTEGER PRIMARY KEY, name TEXT NOT NULL, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS playlist_tracks(playlist_id INTEGER NOT NULL, position INTEGER NOT NULL, track_id INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS pt_playlist ON playlist_tracks(playlist_id, position);
CREATE TABLE IF NOT EXISTS plays(track_id INTEGER NOT NULL, played_at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS plays_track ON plays(track_id);
CREATE TABLE IF NOT EXISTS lyrics_cache(track_id INTEGER PRIMARY KEY, synced TEXT, plain TEXT, source TEXT NOT NULL, fetched_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS translations(text TEXT PRIMARY KEY, meaning TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS habits(track_id INTEGER PRIMARY KEY, seconds REAL NOT NULL DEFAULT 0, finished REAL NOT NULL DEFAULT 0,
  skipped REAL NOT NULL DEFAULT 0, repeats REAL NOT NULL DEFAULT 0, added REAL NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS sent_files(path TEXT PRIMARY KEY, mtime INTEGER NOT NULL, size INTEGER NOT NULL, sha TEXT NOT NULL, head REAL NOT NULL, tail REAL NOT NULL);
CREATE TABLE IF NOT EXISTS mb_cache(key TEXT PRIMARY KEY, value TEXT, fetched_at INTEGER NOT NULL);
"#;

const TRACK_SELECT: &str = "SELECT t.id, t.path, t.title, t.artist, t.album, t.album_artist, t.genre, t.year, t.track_no, t.disc_no,
  t.duration, t.format, t.sample_rate, t.bit_depth, t.bitrate, t.channels, t.art, a.color, t.liked, t.liked_at, t.added_at,
  COALESCE(p.n, 0), p.last
  FROM tracks t
  LEFT JOIN art a ON a.hash = t.art
  LEFT JOIN (SELECT track_id, COUNT(*) n, MAX(played_at) last FROM plays GROUP BY track_id) p ON p.track_id = t.id";

fn row_to_track(r: &rusqlite::Row) -> rusqlite::Result<Track> {
    Ok(Track {
        id: r.get(0)?,
        path: r.get(1)?,
        title: r.get(2)?,
        artist: r.get(3)?,
        album: r.get(4)?,
        album_artist: r.get(5)?,
        genre: r.get(6)?,
        year: r.get(7)?,
        track_no: r.get(8)?,
        disc_no: r.get(9)?,
        duration: r.get(10)?,
        format: r.get(11)?,
        sample_rate: r.get(12)?,
        bit_depth: r.get(13)?,
        bitrate: r.get(14)?,
        channels: r.get(15)?,
        art: r.get(16)?,
        color: r.get(17)?,
        liked: r.get::<_, i64>(18)? != 0,
        liked_at: r.get(19)?,
        added_at: r.get(20)?,
        plays: r.get(21)?,
        last_played: r.get(22)?,
    })
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        Self { conn: Mutex::new(conn) }
    }

    // ---------- folders ----------
    pub fn add_folder(&self, path: &str) -> rusqlite::Result<i64> {
        let c = self.conn.lock();
        c.execute("INSERT OR IGNORE INTO folders(path, added_at) VALUES(?1, ?2)", params![path, now()])?;
        c.query_row("SELECT id FROM folders WHERE path = ?1", [path], |r| r.get(0))
    }

    pub fn remove_folder(&self, id: i64) -> rusqlite::Result<()> {
        let c = self.conn.lock();
        c.execute("DELETE FROM tracks WHERE folder_id = ?1", [id])?;
        c.execute("DELETE FROM folders WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn folders(&self) -> rusqlite::Result<Vec<Folder>> {
        let c = self.conn.lock();
        let mut st = c.prepare(
            "SELECT f.id, f.path, (SELECT COUNT(*) FROM tracks t WHERE t.folder_id = f.id) FROM folders f ORDER BY f.path",
        )?;
        let rows = st.query_map([], |r| Ok(Folder { id: r.get(0)?, path: r.get(1)?, tracks: r.get(2)? }))?;
        rows.collect()
    }

    // ---------- tracks ----------
    pub fn all_tracks(&self) -> rusqlite::Result<Vec<Track>> {
        let c = self.conn.lock();
        let mut st = c.prepare(&format!("{TRACK_SELECT} ORDER BY t.id"))?;
        let rows = st.query_map([], row_to_track)?;
        rows.collect()
    }

    pub fn track(&self, id: i64) -> rusqlite::Result<Option<Track>> {
        let c = self.conn.lock();
        c.query_row(&format!("{TRACK_SELECT} WHERE t.id = ?1"), [id], row_to_track).optional()
    }

    pub fn track_path(&self, id: i64) -> Option<PathBuf> {
        let c = self.conn.lock();
        c.query_row("SELECT path FROM tracks WHERE id = ?1", [id], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
            .map(PathBuf::from)
    }

    pub fn embedded_lyrics(&self, id: i64) -> Option<String> {
        let c = self.conn.lock();
        c.query_row("SELECT embedded_lyrics FROM tracks WHERE id = ?1", [id], |r| r.get::<_, Option<String>>(0))
            .optional()
            .ok()
            .flatten()
            .flatten()
    }

    /// path -> (id, mtime, size) for every track under a folder (or loose files when None).
    pub fn file_index(&self, folder_id: Option<i64>) -> rusqlite::Result<HashMap<String, (i64, i64, i64)>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT path, id, mtime, size FROM tracks WHERE folder_id IS ?1")?;
        let rows = st.query_map([folder_id], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?;
        rows.collect()
    }

    pub fn upsert_tracks(&self, recs: &[TrackRecord]) -> rusqlite::Result<()> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        {
            let mut art = tx.prepare("INSERT OR IGNORE INTO art(hash, color) VALUES(?1, ?2)")?;
            let mut st = tx.prepare(
                "INSERT INTO tracks(path, folder_id, title, artist, album, album_artist, genre, year, track_no, disc_no,
                   duration, format, sample_rate, bit_depth, bitrate, channels, art, mtime, size, added_at, has_tags, embedded_lyrics, id_state)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,0)
                 ON CONFLICT(path) DO UPDATE SET folder_id=excluded.folder_id, title=excluded.title, artist=excluded.artist,
                   album=excluded.album, album_artist=excluded.album_artist, genre=excluded.genre, year=excluded.year,
                   track_no=excluded.track_no, disc_no=excluded.disc_no, duration=excluded.duration, format=excluded.format,
                   sample_rate=excluded.sample_rate, bit_depth=excluded.bit_depth, bitrate=excluded.bitrate,
                   channels=excluded.channels, art=COALESCE(excluded.art, tracks.art), mtime=excluded.mtime, size=excluded.size,
                   has_tags=excluded.has_tags, embedded_lyrics=excluded.embedded_lyrics, id_state=0",
            )?;
            let t = now();
            for r in recs {
                if let (Some(h), Some(col)) = (&r.art, &r.art_color) {
                    art.execute(params![h, col])?;
                }
                st.execute(params![
                    r.path, r.folder_id, r.title, r.artist, r.album, r.album_artist, r.genre, r.year, r.track_no,
                    r.disc_no, r.duration, r.format, r.sample_rate, r.bit_depth, r.bitrate, r.channels, r.art,
                    r.mtime, r.size, t, r.has_tags as i64, r.embedded_lyrics
                ])?;
            }
        }
        tx.commit()
    }

    pub fn delete_tracks(&self, ids: &[i64]) -> rusqlite::Result<()> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        for id in ids {
            tx.execute("DELETE FROM tracks WHERE id = ?1", [id])?;
            tx.execute("DELETE FROM playlist_tracks WHERE track_id = ?1", [id])?;
            tx.execute("DELETE FROM lyrics_cache WHERE track_id = ?1", [id])?;
            tx.execute("DELETE FROM habits WHERE track_id = ?1", [id])?;
            tx.execute("DELETE FROM plays WHERE track_id = ?1", [id])?;
        }
        tx.commit()
    }

    pub fn set_liked(&self, ids: &[i64], liked: bool) -> rusqlite::Result<()> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        let t = now();
        for id in ids {
            tx.execute(
                "UPDATE tracks SET liked = ?2, liked_at = CASE WHEN ?2 = 1 THEN ?3 ELSE NULL END WHERE id = ?1",
                params![id, liked as i64, t],
            )?;
        }
        tx.commit()
    }

    pub fn record_play(&self, id: i64) -> rusqlite::Result<()> {
        self.conn.lock().execute("INSERT INTO plays(track_id, played_at) VALUES(?1, ?2)", params![id, now()])?;
        Ok(())
    }

    /// (track_id, played_at) newest first, limited.
    pub fn recent_plays(&self, limit: usize) -> rusqlite::Result<Vec<(i64, i64)>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT track_id, played_at FROM plays ORDER BY played_at DESC, rowid DESC LIMIT ?1")?;
        let rows = st.query_map([limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect()
    }

    // ---------- what you enjoy ----------
    /// Adds to one of the `habits` columns: seconds, finished, skipped, repeats or added.
    pub fn learn(&self, id: i64, what: &str, n: f64) {
        debug_assert!(["seconds", "finished", "skipped", "repeats", "added"].contains(&what));
        let _ = self.conn.lock().execute(
            &format!("INSERT INTO habits(track_id, {what}) VALUES(?1, ?2) ON CONFLICT(track_id) DO UPDATE SET {what} = {what} + ?2"),
            params![id, n],
        );
    }

    pub fn habits(&self) -> HashMap<i64, Habits> {
        let c = self.conn.lock();
        let Ok(mut st) = c.prepare("SELECT track_id, seconds, finished, skipped, repeats, added FROM habits") else { return HashMap::new() };
        st.query_map([], |r| {
            Ok((r.get(0)?, Habits { seconds: r.get(1)?, finished: r.get(2)?, skipped: r.get(3)?, repeats: r.get(4)?, added: r.get(5)? }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn forget_habits(&self) {
        let _ = self.conn.lock().execute("DELETE FROM habits", []);
    }

    // ---------- files sent to your site ----------
    pub fn sent_file(&self, path: &str) -> Option<SentFile> {
        self.conn
            .lock()
            .query_row("SELECT mtime, size, sha, head, tail FROM sent_files WHERE path = ?1", [path], |r| {
                Ok(SentFile { mtime: r.get(0)?, size: r.get(1)?, sha: r.get(2)?, head: r.get(3)?, tail: r.get(4)? })
            })
            .ok()
    }

    pub fn sent_file_put(&self, path: &str, f: &SentFile) {
        let _ = self.conn.lock().execute(
            "INSERT OR REPLACE INTO sent_files(path, mtime, size, sha, head, tail) VALUES(?1,?2,?3,?4,?5,?6)",
            params![path, f.mtime, f.size, f.sha, f.head, f.tail],
        );
    }

    // ---------- identification ----------
    /// Tracks that still miss artist, album or artwork and haven't been looked up.
    pub fn needs_identify(&self, limit: usize) -> rusqlite::Result<Vec<Track>> {
        let c = self.conn.lock();
        let mut st = c.prepare(&format!(
            "{TRACK_SELECT} WHERE t.id_state = 0 AND (t.artist = '' OR t.album = '' OR t.art IS NULL) LIMIT ?1"
        ))?;
        let rows = st.query_map([limit as i64], row_to_track)?;
        rows.collect()
    }

    pub fn mark_identified(&self, id: i64, state: i64) -> rusqlite::Result<()> {
        self.conn.lock().execute("UPDATE tracks SET id_state = ?2 WHERE id = ?1", params![id, state])?;
        Ok(())
    }

    /// Fills only empty fields, never overwrites what the file's own tags say.
    pub fn apply_patch(&self, id: i64, p: &IdentifyPatch, art_color: Option<&str>) -> rusqlite::Result<()> {
        let c = self.conn.lock();
        if let (Some(h), Some(col)) = (&p.art, art_color) {
            c.execute("INSERT OR IGNORE INTO art(hash, color) VALUES(?1, ?2)", params![h, col])?;
        }
        c.execute(
            "UPDATE tracks SET
               title = CASE WHEN has_tags = 0 AND ?2 IS NOT NULL THEN ?2 ELSE title END,
               artist = CASE WHEN artist = '' AND ?3 IS NOT NULL THEN ?3 ELSE artist END,
               album = CASE WHEN album = '' AND ?4 IS NOT NULL THEN ?4 ELSE album END,
               year = COALESCE(year, ?5),
               art = COALESCE(art, ?6),
               id_state = 1
             WHERE id = ?1",
            params![id, p.title, p.artist, p.album, p.year, p.art],
        )?;
        Ok(())
    }

    pub fn mb_cache_get(&self, key: &str) -> Option<Option<String>> {
        let c = self.conn.lock();
        c.query_row("SELECT value FROM mb_cache WHERE key = ?1", [key], |r| r.get::<_, Option<String>>(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn mb_cache_put(&self, key: &str, value: Option<&str>) {
        let _ = self.conn.lock().execute(
            "INSERT OR REPLACE INTO mb_cache(key, value, fetched_at) VALUES(?1, ?2, ?3)",
            params![key, value, now()],
        );
    }

    // ---------- lyrics cache ----------
    pub fn lyrics_cache_get(&self, id: i64) -> Option<(Option<String>, Option<String>, String)> {
        let c = self.conn.lock();
        c.query_row("SELECT synced, plain, source FROM lyrics_cache WHERE track_id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .ok()
        .flatten()
    }

    pub fn lyrics_cache_put(&self, id: i64, synced: Option<&str>, plain: Option<&str>, source: &str) {
        let _ = self.conn.lock().execute(
            "INSERT OR REPLACE INTO lyrics_cache(track_id, synced, plain, source, fetched_at) VALUES(?1,?2,?3,?4,?5)",
            params![id, synced, plain, source, now()],
        );
    }

    pub fn translation(&self, text: &str) -> Option<String> {
        self.conn.lock().query_row("SELECT meaning FROM translations WHERE text = ?1", [text], |r| r.get(0)).ok()
    }

    pub fn translation_put(&self, text: &str, meaning: &str) {
        let _ = self.conn.lock().execute("INSERT OR REPLACE INTO translations(text, meaning) VALUES(?1,?2)", params![text, meaning]);
    }

    // ---------- playlists ----------
    pub fn playlists(&self) -> rusqlite::Result<Vec<Playlist>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT id, name, created_at, updated_at FROM playlists ORDER BY updated_at DESC")?;
        let mut lists: Vec<Playlist> = st
            .query_map([], |r| {
                Ok(Playlist { id: r.get(0)?, name: r.get(1)?, track_ids: vec![], created_at: r.get(2)?, updated_at: r.get(3)? })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut st = c.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position")?;
        for p in lists.iter_mut() {
            p.track_ids = st.query_map([p.id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        }
        Ok(lists)
    }

    pub fn create_playlist(&self, name: &str, ids: &[i64]) -> rusqlite::Result<i64> {
        let id = {
            let c = self.conn.lock();
            c.execute("INSERT INTO playlists(name, created_at, updated_at) VALUES(?1, ?2, ?2)", params![name, now()])?;
            c.last_insert_rowid()
        };
        self.set_playlist_tracks(id, ids)?;
        Ok(id)
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> rusqlite::Result<()> {
        self.conn.lock().execute(
            "UPDATE playlists SET name = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, name, now()],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> rusqlite::Result<()> {
        let c = self.conn.lock();
        c.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id])?;
        c.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_playlist_tracks(&self, id: i64, ids: &[i64]) -> rusqlite::Result<()> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id])?;
        {
            let mut st = tx.prepare("INSERT INTO playlist_tracks(playlist_id, position, track_id) VALUES(?1, ?2, ?3)")?;
            for (i, t) in ids.iter().enumerate() {
                st.execute(params![id, i as i64, t])?;
            }
        }
        tx.execute("UPDATE playlists SET updated_at = ?2 WHERE id = ?1", params![id, now()])?;
        tx.commit()
    }

    pub fn playlist_track_ids(&self, id: i64) -> rusqlite::Result<Vec<i64>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position")?;
        let rows = st.query_map([id], |r| r.get(0))?;
        rows.collect()
    }

    // ---------- settings ----------
    pub fn setting(&self, key: &str) -> Option<String> {
        let c = self.conn.lock();
        c.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        let _ = self
            .conn
            .lock()
            .execute("INSERT OR REPLACE INTO settings(key, value) VALUES(?1, ?2)", params![key, value]);
    }

    pub fn all_settings(&self) -> HashMap<String, String> {
        let c = self.conn.lock();
        let mut st = match c.prepare("SELECT key, value FROM settings") {
            Ok(s) => s,
            Err(_) => return HashMap::new(),
        };
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_like_and_patch() {
        let db = Db::memory();
        let fid = db.add_folder("C:/Music").unwrap();
        db.upsert_tracks(&[TrackRecord {
            path: "C:/Music/a.mp3".into(),
            folder_id: Some(fid),
            title: "Song".into(),
            has_tags: true,
            ..Default::default()
        }])
        .unwrap();
        let t = &db.all_tracks().unwrap()[0];
        assert_eq!(db.needs_identify(10).unwrap().len(), 1);
        db.set_liked(&[t.id], true).unwrap();
        db.apply_patch(
            t.id,
            &IdentifyPatch { title: Some("Other".into()), artist: Some("Band".into()), ..Default::default() },
            None,
        )
        .unwrap();
        let t = db.track(t.id).unwrap().unwrap();
        assert!(t.liked);
        assert_eq!(t.title, "Song"); // tagged title kept
        assert_eq!(t.artist, "Band");
        assert!(db.needs_identify(10).unwrap().is_empty());
    }
}
