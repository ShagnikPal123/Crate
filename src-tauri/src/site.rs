//! Keeps your own website (see web/README.md) up to date: sends new songs, covers, lyrics and
//! playlists, and deletes the songs you deleted on your phone. web/publish.mjs does the same
//! sending from the command line, and both write the same files.

use crate::audio::source;
use crate::library::db::{Habits, SentFile, Track};
use crate::library::{scan, Library};
use crate::lyrics::{self, Lyrics};
use crate::player::Player;
use crate::{suggest, translate};
use crossbeam_channel::{unbounded, RecvTimeoutError, Sender};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// What browsers can play.
const PLAYABLE: &[&str] = &["mp3", "m4a", "aac", "flac", "wav", "ogg", "oga", "opus"];
/// The site's limit per file.
const MAX_FILE: u64 = 25 * 1024 * 1024;
/// Cloudflare gives 1 GB free; this leaves some room.
const MAX_TOTAL: u64 = 950_000_000;
/// How often Crate asks the site whether you deleted anything on your phone.
const CHECK_EVERY: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// You pressed Send.
    Send,
    /// Songs were added or changed. Only sends if that is turned on.
    Auto,
    /// See whether the phone asked for anything.
    Check,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteInfo {
    url: String,
    /// There is a saved key. The key itself never leaves this file.
    connected: bool,
    last_sent: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Progress {
    /// "sending", "done" or "error"
    state: &'static str,
    done: usize,
    total: usize,
    text: String,
    /// You asked for this, so it may speak up.
    asked: bool,
}

// ---------------- the key ----------------

fn keeper() -> Result<keyring::Entry, String> {
    keyring::Entry::new("Crate", "website key").map_err(|e| e.to_string())
}
fn saved_key() -> Option<String> {
    keeper().ok()?.get_password().ok().filter(|k| !k.is_empty())
}

pub fn info(lib: &Library) -> SiteInfo {
    SiteInfo {
        url: lib.db.setting("site_url").unwrap_or_default(),
        connected: saved_key().is_some() && lib.db.setting("site_url").is_some_and(|u| !u.is_empty()),
        last_sent: lib.db.setting("site_sent_at").and_then(|v| v.parse().ok()),
    }
}

/// Only the address itself, and only where the key cannot be read on the way.
fn clean_url(url: &str) -> Result<String, String> {
    let url = url.trim().split(['#', '?']).next().unwrap_or("").trim_end_matches('/');
    let url = if url.contains("://") { url.to_string() } else { format!("https://{url}") };
    let local = ["http://localhost:", "http://127.0.0.1:"].iter().any(|l| url.starts_with(l));
    let host = url.split("://").nth(1).unwrap_or("");
    if !(url.starts_with("https://") && host.contains('.') || local) || host.contains(['/', '@', ' ']) {
        return Err("Enter your site's address, such as https://crate-web.yourname.workers.dev".into());
    }
    Ok(url)
}

pub fn connect(lib: &Library, url: &str, key: &str) -> Result<(), String> {
    let (url, key) = (clean_url(url)?, key.trim());
    Site::new(&url, key).files()?;
    keeper()?.set_password(key).map_err(|e| format!("Windows couldn't save the key: {e}"))?;
    lib.db.set_setting("site_url", &url);
    lib.db.set_setting("site_sent", "");
    Ok(())
}

pub fn disconnect(lib: &Library) {
    if let Ok(k) = keeper() {
        let _ = k.delete_credential();
    }
    lib.db.set_setting("site_url", "");
}

// ---------------- talking to the site ----------------

struct Site {
    agent: ureq::Agent,
    url: String,
    auth: String,
}

impl Site {
    fn new(url: &str, key: &str) -> Self {
        // No redirects: the key only ever goes to the address you entered.
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout(Duration::from_secs(300)).redirects(0).build();
        Self { agent, url: url.into(), auth: format!("Bearer {key}") }
    }

    fn call(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<Option<ureq::Response>, String> {
        let req = self.agent.request(method, &format!("{}/api/{path}", self.url)).set("Authorization", &self.auth);
        let res = match body {
            Some(b) => req.send_bytes(b),
            None => req.call(),
        };
        match res {
            Ok(r) if r.status() < 300 => Ok(Some(r)),
            Ok(_) => Err("That address isn't a Crate website.".into()),
            Err(ureq::Error::Status(404, _)) => Ok(None),
            Err(ureq::Error::Status(401, _)) => Err("Your site didn't accept the key. Paste it again in Settings.".into()),
            Err(ureq::Error::Status(code, r)) => {
                let why = r.into_json::<Value>().ok().and_then(|v| v["error"].as_str().map(String::from)).unwrap_or_default();
                Err(format!("Your site said no ({code}). {why} If it mentions a daily limit, try again tomorrow."))
            }
            Err(ureq::Error::Transport(_)) => Err("Couldn't reach your site. Check your connection.".into()),
        }
    }

    /// Everything stored on the site, with sizes.
    fn files(&self) -> Result<HashMap<String, u64>, String> {
        #[derive(Deserialize)]
        struct Stored {
            key: String,
            size: u64,
        }
        let list: Vec<Stored> =
            self.call("GET", "files", None)?.and_then(|r| r.into_json().ok()).ok_or("That address isn't a Crate website.")?;
        Ok(list.into_iter().map(|f| (f.key, f.size)).collect())
    }
    fn get(&self, name: &str) -> Result<Value, String> {
        let Some(r) = self.call("GET", &format!("file/{name}"), None)? else { return Ok(json!({})) };
        serde_json::from_reader(r.into_reader()).map_err(|_| format!("Couldn't read {name} from your site."))
    }
    fn put(&self, name: &str, body: &[u8]) -> Result<(), String> {
        self.call("PUT", &format!("file/{name}"), Some(body))?.map(|_| ()).ok_or_else(|| format!("Your site wouldn't take {name}."))
    }
    fn delete(&self, name: &str) -> Result<(), String> {
        self.call("DELETE", &format!("file/{name}"), None).map(|_| ())
    }
}

// ---------------- looking at your songs ----------------

/// Seconds of silence at the start and end of a song.
fn silence(path: &Path) -> (f64, f64) {
    let Ok(mut s) = source::open(path, 48_000) else { return (0.0, 0.0) };
    let (ch, rate) = (s.channels().max(1), s.sample_rate() as f64);
    let (mut buf, mut total, mut first, mut last) = (Vec::new(), 0usize, None, 0usize);
    while let Ok(more) = s.read(&mut buf) {
        let loud = |x: &f32| x.abs() > crate::audio::SILENT;
        if let Some(i) = buf.iter().rposition(loud) {
            last = total + i / ch + 1;
            first = first.or_else(|| buf.iter().position(loud).map(|i| total + i / ch));
        }
        total += buf.len() / ch;
        buf.clear();
        if !more {
            break;
        }
    }
    match first {
        Some(f) => (f as f64 / rate, (total - last) as f64 / rate),
        None => (0.0, 0.0),
    }
}

/// The song's name on the site is its content, so the same song is never sent twice.
fn look_at(lib: &Library, t: &Track) -> Option<(String, SentFile)> {
    let path = Path::new(&t.path);
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !PLAYABLE.contains(&ext.as_str()) {
        return None;
    }
    let name = |sha: &str| format!("songs/{sha}.{}", if ext == "oga" { "ogg" } else { &ext });
    let known = lib.db.sent_file(&t.path);
    if !path.exists() {
        // The drive may be unplugged. What was sent before stays on the site.
        return known.map(|k| (name(&k.sha), k));
    }
    let (mtime, size) = scan::file_stamp(path);
    if let Some(k) = known.filter(|k| (k.mtime, k.size) == (mtime, size)) {
        return Some((name(&k.sha), k));
    }
    if size as u64 > MAX_FILE {
        return None;
    }
    let sha = format!("{:x}", Sha256::digest(std::fs::read(path).ok()?));
    let (head, tail) = silence(path);
    let f = SentFile { mtime, size, sha, head, tail };
    lib.db.sent_file_put(&t.path, &f);
    Some((name(&f.sha), f))
}

struct Outgoing {
    /// Name on the site -> file here and its size.
    files: BTreeMap<String, (PathBuf, u64)>,
    songs: Vec<(String, Track, SentFile)>,
    skipped: usize,
}

fn gather(lib: &Library) -> Result<Outgoing, String> {
    let mut all = lib.db.all_tracks().map_err(|e| e.to_string())?;
    all.sort_by(|a, b| (&a.artist, &a.album, a.disc_no, a.track_no, &a.title).cmp(&(&b.artist, &b.album, b.disc_no, b.track_no, &b.title)));
    let mut out = Outgoing { files: BTreeMap::new(), songs: vec![], skipped: 0 };
    for t in all {
        match look_at(lib, &t) {
            Some((name, f)) => {
                out.files.insert(name.clone(), (PathBuf::from(&t.path), f.size as u64));
                out.songs.push((name, t, f));
            }
            // Sending without it would take it off the phone, though it may only be on an unplugged drive.
            None if !Path::new(&t.path).exists() => {
                return Err(format!("Couldn't find {}. If its drive is unplugged, connect it. Otherwise press Rescan all.", t.path));
            }
            None => out.skipped += 1,
        }
    }
    for hash in out.songs.iter().filter_map(|s| s.1.art.clone()).collect::<HashSet<_>>() {
        for small in [true, false] {
            let path = lib.art.path(&hash, small);
            if let Ok(m) = std::fs::metadata(&path) {
                out.files.insert(format!("art/{hash}{}.jpg", if small { "_s" } else { "" }), (path, m.len()));
            }
        }
    }
    Ok(out)
}

fn library_json(lib: &Library, out: &Outgoing) -> Result<Value, String> {
    let (habits, phone) = (lib.db.habits(), phone_stats(lib));
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let art = |t: &Track, end: &str| t.art.as_ref().map(|h| format!("art/{h}{end}.jpg")).filter(|n| out.files.contains_key(n));
    let tracks: Vec<Value> = out
        .songs
        .iter()
        .map(|(file, t, f)| {
            json!({
                "id": t.id, "file": file, "art": art(t, "_s"), "artBig": art(t, ""), "color": t.color,
                "title": t.title, "artist": t.artist, "album": t.album, "albumArtist": t.album_artist, "genre": t.genre,
                "year": t.year, "trackNo": t.track_no, "discNo": t.disc_no, "duration": t.duration, "liked": t.liked,
                "addedAt": t.added_at, "plays": t.plays, "head": round(f.head), "tail": round(f.tail),
                "taste": round(habits.get(&t.id).map_or(0.0, |h| suggest::habit_score(&without_phone(h, phone.get(file)), t.duration))),
            })
        })
        .collect();
    let mut lists = lib.db.playlists().map_err(|e| e.to_string())?;
    lists.sort_by(|a, b| a.name.cmp(&b.name));
    let lists: Vec<Value> = lists.iter().map(|p| json!({ "name": p.name, "trackIds": p.track_ids })).collect();
    Ok(json!({ "tracks": tracks, "playlists": lists }))
}

/// Changes when there is something new to send. Plays and taste alone are not worth sending for.
fn fingerprint(library: &Value) -> String {
    let mut v = library.clone();
    for t in v["tracks"].as_array_mut().into_iter().flatten() {
        if let Some(t) = t.as_object_mut() {
            t.remove("plays");
            t.remove("taste");
        }
    }
    format!("{:x}", Sha256::digest(v.to_string()))
}

fn lrc(l: &Lyrics) -> Option<String> {
    let lines = l.synced.as_ref()?;
    Some(lines.iter().map(|x| format!("[{:02}:{:05.2}]{}", (x.time / 60.0) as u32, x.time % 60.0, x.text)).collect::<Vec<_>>().join("\n"))
}

// ---------------- sending ----------------

/// Returns how many files were sent and how many songs had to stay behind.
fn send(lib: &Library, site: &Site, asked: bool, progress: &dyn Fn(usize, usize, String)) -> Result<Option<(usize, usize)>, String> {
    let out = gather(lib)?;
    // Nothing here usually means a drive is unplugged. Never empty the site over that.
    if out.songs.is_empty() {
        return Err("There are no songs to send.".into());
    }
    let total: u64 = out.files.values().map(|f| f.1).sum();
    if total > MAX_TOTAL {
        return Err(format!("Your library is {} MB. The free site holds 950 MB.", total / 1_000_000));
    }
    let library = library_json(lib, &out)?;
    let print = fingerprint(&library);
    if !asked && lib.db.setting("site_sent").as_deref() == Some(&print) {
        return Ok(None);
    }

    let there = site.files()?;
    let missing: Vec<_> = out.files.iter().filter(|(n, _)| !there.contains_key(*n)).collect();
    let stale: Vec<&String> = there.keys().filter(|n| (n.starts_with("songs/") || n.starts_with("art/")) && !out.files.contains_key(*n)).collect();
    // Deletes normally come last, so the site never lists a song that is gone. If old and new
    // songs do not fit together, the old ones have to make room first.
    let make_room = there.values().sum::<u64>() + missing.iter().map(|m| m.1 .1).sum::<u64>() > MAX_TOTAL;
    let sweep = || stale.iter().try_for_each(|n| site.delete(n));
    if make_room {
        sweep()?;
    }
    for (i, (name, (path, _))) in missing.iter().enumerate() {
        let title = out.songs.iter().find(|s| s.0 == **name).map_or("Covers".to_string(), |s| s.1.title.clone());
        progress(i, missing.len() + 1, title);
        let body = std::fs::read(path).map_err(|_| format!("Couldn't read {}.", path.display()))?;
        site.put(name, &body)?;
    }

    // Lyrics sent before are kept, so each song is only looked up once.
    progress(missing.len(), missing.len() + 1, "Lyrics".into());
    let before = if there.contains_key("lyrics.json") { site.get("lyrics.json")? } else { json!({}) };
    let allowed = lib.db.setting("online_lookup").map_or(true, |v| v != "0");
    let mut words = serde_json::Map::new();
    for (file, t, _) in &out.songs {
        let had = &before[file];
        let text = |k: &str| had[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        let online = allowed && (asked || had.is_null());
        let mut l = lyrics::get(&lib.db, t, online);
        let (synced, plain) = match (text("synced"), text("plain")) {
            (None, None) => (lrc(&l), l.plain.clone()),
            kept => {
                l = lyrics::from_text(kept.0.as_deref().or(kept.1.as_deref()).unwrap_or(""), "");
                kept
            }
        };
        let mut meanings: BTreeMap<String, String> = serde_json::from_value(had["meanings"].clone()).unwrap_or_default();
        let complete = !meanings.is_empty();
        meanings.extend(translate::get(&lib.db, &l, online && !complete));
        let mut entry = json!({ "synced": synced, "plain": plain });
        if !meanings.is_empty() {
            entry["meanings"] = json!(meanings);
        }
        words.insert(file.clone(), entry);
    }
    let words = Value::Object(words);
    if words != before {
        site.put("lyrics.json", words.to_string().as_bytes())?;
    }
    site.put("library.json", library.to_string().as_bytes())?;
    if !make_room {
        sweep()?;
    }
    lib.db.set_setting("site_sent", &print);
    lib.db.set_setting("site_sent_at", &crate::library::db::now().to_string());
    Ok(Some((missing.len(), out.skipped)))
}

// ---------------- what you did on your phone ----------------

#[derive(Deserialize, Default)]
#[serde(default)]
struct Wish {
    at: i64,
    undone: bool,
}

/// The songs you deleted on your phone that are still here. Each request counts once, so a song
/// you add again later stays.
fn wishes(lib: &Library, state: &Value) -> Vec<(i64, String)> {
    let asked: HashMap<String, Wish> = serde_json::from_value(state["deletes"].clone()).unwrap_or_default();
    let mut done: HashMap<String, i64> = lib.db.setting("site_deleted").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let todo: HashMap<&String, &Wish> = asked.iter().filter(|(f, w)| !w.undone && w.at > done.get(*f).copied().unwrap_or(0)).collect();
    if todo.is_empty() {
        return vec![];
    }
    let all = lib.db.all_tracks().unwrap_or_default();
    let hits = all.iter().filter(|t| look_at(lib, t).is_some_and(|(name, _)| todo.contains_key(&name))).map(|t| (t.id, t.title.clone())).collect();
    for (f, w) in todo {
        done.insert(f.clone(), w.at);
    }
    lib.db.set_setting("site_deleted", &serde_json::to_string(&done).unwrap_or_default());
    hits
}

/// How songs went on your phone, as if you had listened here. Only what is new since last time is added.
fn learn_from_phone(lib: &Library, state: &Value) {
    let now: Stats = serde_json::from_value(state["stats"].clone()).unwrap_or_default();
    let mut seen = phone_stats(lib);
    if now == seen {
        return;
    }
    let all = lib.db.all_tracks().unwrap_or_default();
    let ids: HashMap<String, i64> = all.iter().filter_map(|t| Some((look_at(lib, t)?.0, t.id))).collect();
    for (file, stats) in &now {
        let (Some(id), old) = (ids.get(file), seen.entry(file.clone()).or_default()) else { continue };
        for what in ["seconds", "finished", "skipped", "repeats", "added"] {
            let (n, had) = (stats.get(what).copied().unwrap_or(0.0), old.get(what).copied().unwrap_or(0.0));
            if n > had {
                lib.db.learn(*id, what, n - had);
            }
        }
    }
    lib.db.set_setting("site_stats", &serde_json::to_string(&now).unwrap_or_default());
}

type Stats = HashMap<String, HashMap<String, f64>>;
fn phone_stats(lib: &Library) -> Stats {
    lib.db.setting("site_stats").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
/// What came from the phone is already counted there, so the site only gets the rest.
fn without_phone(all: &Habits, phone: Option<&HashMap<String, f64>>) -> Habits {
    let rest = |total: f64, what: &str| (total - phone.and_then(|p| p.get(what)).copied().unwrap_or(0.0)).max(0.0);
    Habits {
        seconds: rest(all.seconds, "seconds"),
        finished: rest(all.finished, "finished"),
        skipped: rest(all.skipped, "skipped"),
        repeats: rest(all.repeats, "repeats"),
        added: rest(all.added, "added"),
    }
}

/// One background thread does all of this, one thing at a time.
pub fn spawn(lib: Arc<Library>, player: Arc<Player>, app: AppHandle, changed: Arc<dyn Fn() + Send + Sync>) -> Sender<Job> {
    let (tx, rx) = unbounded();
    let work = move || loop {
        let mut jobs = match rx.recv_timeout(CHECK_EVERY) {
            Ok(j) => vec![j],
            Err(RecvTimeoutError::Timeout) => vec![Job::Check],
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if jobs[0] == Job::Auto {
            // Songs tend to arrive a few at a time.
            std::thread::sleep(Duration::from_secs(4));
        }
        jobs.extend(rx.try_iter());
        let asked = jobs.contains(&Job::Send);
        let say = |state: &'static str, done: usize, total: usize, text: String| {
            let _ = app.emit("site-progress", Progress { state, done, total, text, asked });
        };
        let (Some(url), Some(key)) = (lib.db.setting("site_url").filter(|u| !u.is_empty()), saved_key()) else {
            if asked {
                say("error", 0, 0, "Connect your site first.".into());
            }
            continue;
        };
        let site = Site::new(&url, &key);
        let state = match site.get("state.json") {
            Ok(s) => s,
            Err(e) => {
                if asked {
                    say("error", 0, 0, e);
                }
                continue;
            }
        };
        learn_from_phone(&lib, &state);
        let gone = wishes(&lib, &state);
        if !gone.is_empty() {
            let (n, errors) = crate::delete_songs(&lib, &player, &gone.iter().map(|g| g.0).collect::<Vec<_>>());
            changed();
            let what = if gone.len() == 1 { gone[0].1.clone() } else { format!("{n} songs") };
            let note = errors.first().cloned().unwrap_or(format!("Moved {what} to the Recycle Bin, as you asked on your phone"));
            let _ = app.emit("site-note", note);
        }
        let auto = jobs.contains(&Job::Auto) && lib.db.setting("site_auto").map_or(true, |v| v != "0");
        if !(asked || auto || !gone.is_empty()) {
            continue;
        }
        match send(&lib, &site, asked, &|done, total, text| say("sending", done, total, text)) {
            Ok(Some((0, _))) => say("done", 1, 1, "Your phone is up to date".into()),
            Ok(Some((_, 0))) => say("done", 1, 1, "Everything is on your phone".into()),
            Ok(Some((_, n))) => say("done", 1, 1, format!("Sent. {n} songs can't play on a phone or are over 25 MB")),
            Ok(None) => {}
            Err(e) => say("error", 0, 0, e),
        }
    };
    std::thread::Builder::new().name("site".into()).spawn(work).expect("spawn site thread");
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_takes_addresses_that_keep_the_key_private() {
        assert_eq!(clean_url(" crate-web.me.workers.dev/ ").unwrap(), "https://crate-web.me.workers.dev");
        assert_eq!(clean_url("https://a.dev/#/songs").unwrap(), "https://a.dev");
        assert_eq!(clean_url("http://localhost:8798").unwrap(), "http://localhost:8798");
        for bad in ["http://a.dev", "", "https://", "https://me@evil.dev", "ftp://a.dev", "http://localhost.evil.dev"] {
            assert!(clean_url(bad).is_err(), "{bad}");
        }
    }

    /// Sends real files to a local copy of the site and deletes one from "the phone". Run web/ with
    /// wrangler dev and an empty store, then:
    /// CRATE_TEST_SITE=http://localhost:8798 CRATE_TEST_KEY=<its key> CRATE_TEST_MUSIC=<dir> cargo test site_round_trip -- --ignored --nocapture
    #[test]
    #[ignore]
    fn site_round_trip() {
        let var = |k: &str| std::env::var(k).expect(k);
        let dir = std::env::temp_dir().join(format!("crate-site-{}", std::process::id()));
        let lib = Library::open(dir.clone()).unwrap();
        lib.db.set_setting("online_lookup", "0");
        let music = PathBuf::from(var("CRATE_TEST_MUSIC"));
        let folder = lib.db.add_folder(&music.to_string_lossy()).unwrap();
        scan::scan_folder(&lib, folder, &music, &|_| {});
        let site = Site::new(&clean_url(&var("CRATE_TEST_SITE")).unwrap(), &var("CRATE_TEST_KEY"));
        assert!(Site::new(&site.url, "wrong").files().unwrap_err().contains("key"));

        let (sent, _) = send(&lib, &site, true, &|a, b, t| println!("{a}/{b} {t}")).unwrap().unwrap();
        assert!(sent >= 6);
        assert!(send(&lib, &site, false, &|_, _, _| {}).unwrap().is_none(), "nothing new, nothing sent");
        let there = site.get("library.json").unwrap();
        let tracks = there["tracks"].as_array().unwrap();
        println!("{} songs, first: {}", tracks.len(), tracks[0]);
        assert_eq!(tracks.len(), lib.db.all_tracks().unwrap().iter().filter(|t| look_at(&lib, t).is_some()).count());

        let file = tracks[0]["file"].as_str().unwrap().to_string();
        let state = json!({ "deletes": { file.clone(): { "at": 5 }, "songs/other.mp3": { "at": 5, "undone": true } }, "stats": { file.clone(): { "finished": 2 } } });
        learn_from_phone(&lib, &state);
        learn_from_phone(&lib, &state);
        let id = tracks[0]["id"].as_i64().unwrap();
        assert_eq!(lib.db.habits()[&id].finished, 2.0, "counted once");
        assert_eq!(wishes(&lib, &state).iter().map(|w| w.0).collect::<Vec<_>>(), [id]);
        assert!(wishes(&lib, &state).is_empty(), "each request counts once");
        let other = tracks.iter().find(|t| t["id"] != id).unwrap()["id"].as_i64().unwrap();
        let mut lost = lib.db.all_tracks().unwrap().into_iter().find(|t| t.id == other).unwrap();
        lost.path = "Z:/unplugged/song.mp3".into();
        assert!(look_at(&lib, &lost).is_none());
        lib.db.delete_tracks(&[id]).unwrap();
        send(&lib, &site, false, &|_, _, _| {}).unwrap().unwrap();
        assert!(!site.files().unwrap().contains_key(&file), "its file leaves the site");
        drop(lib);
        let _ = std::fs::remove_dir_all(dir);
    }
}
