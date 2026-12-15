//! Fills missing artist / album / year / cover art using MusicBrainz and the Cover Art Archive.
//! Both are free and need no API key. Only empty fields are filled; file tags always win.

use crate::library::db::{IdentifyPatch, Track};
use crate::library::Library;
use crate::lyrics::USER_AGENT;
use crossbeam_channel::{unbounded, Sender};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub type Notify = Arc<dyn Fn(usize, usize) + Send + Sync>;

struct Client {
    agent: ureq::Agent,
    last_mb: Option<Instant>,
}

#[derive(Debug)]
enum NetError {
    Offline,
    Busy,
}

impl Client {
    fn new() -> Self {
        Self {
            agent: ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).user_agent(USER_AGENT).build(),
            last_mb: None,
        }
    }

    /// MusicBrainz asks for at most one request per second.
    fn mb(&mut self, path_and_query: &str) -> Result<Value, NetError> {
        if let Some(t) = self.last_mb {
            let wait = Duration::from_millis(1100).saturating_sub(t.elapsed());
            std::thread::sleep(wait);
        }
        self.last_mb = Some(Instant::now());
        let url = format!("https://musicbrainz.org/ws/2/{path_and_query}");
        for attempt in 0..3u64 {
            match self.agent.get(&url).set("Accept", "application/json").call() {
                Ok(r) => return Ok(r.into_json().unwrap_or(Value::Null)),
                // Rate limited: back off and retry.
                Err(ureq::Error::Status(503, _)) => std::thread::sleep(Duration::from_secs(2 + attempt * 2)),
                // Bad query etc.: treat as "no match" so the track isn't retried forever.
                Err(ureq::Error::Status(_, _)) => return Ok(Value::Null),
                Err(_) => return Err(NetError::Offline),
            }
        }
        Err(NetError::Busy)
    }

    fn bytes(&self, url: &str) -> Result<Option<Vec<u8>>, NetError> {
        match self.agent.get(url).call() {
            Ok(r) => {
                let mut v = Vec::new();
                if r.into_reader().take(15_000_000).read_to_end(&mut v).is_err() {
                    return Ok(None);
                }
                Ok(Some(v))
            }
            Err(ureq::Error::Status(_, _)) => Ok(None),
            Err(_) => Err(NetError::Offline),
        }
    }
}

fn q(s: &str) -> String {
    let escaped: String = s
        .chars()
        .flat_map(|c| {
            if "+-&|!(){}[]^\"~*?:\\/".contains(c) {
                vec!['\\', c]
            } else {
                vec![c]
            }
        })
        .collect();
    format!("\"{escaped}\"")
}

fn credit(v: &Value) -> Option<String> {
    let arr = v.get("artist-credit")?.as_array()?;
    let s: String = arr
        .iter()
        .map(|c| {
            format!(
                "{}{}",
                c.get("name").and_then(|n| n.as_str()).unwrap_or(""),
                c.get("joinphrase").and_then(|n| n.as_str()).unwrap_or("")
            )
        })
        .collect();
    Some(s.trim().to_string()).filter(|s| !s.is_empty())
}

fn year_of(v: &Value) -> Option<i32> {
    v.get("date").and_then(|d| d.as_str()).and_then(crate::library::tags::parse_year)
}

/// Ranks releases: official studio albums first, then singles/EPs, compilations last.
fn release_rank(r: &Value) -> i32 {
    let mut score = 0;
    if r.get("status").and_then(|s| s.as_str()) == Some("Official") {
        score += 4;
    }
    let rg = r.get("release-group");
    match rg.and_then(|g| g.get("primary-type")).and_then(|t| t.as_str()) {
        Some("Album") => score += 3,
        Some("EP") | Some("Single") => score += 1,
        _ => {}
    }
    let secondary = rg.and_then(|g| g.get("secondary-types")).and_then(|t| t.as_array()).map(|a| a.len()).unwrap_or(0);
    score -= 3 * secondary as i32;
    score
}

struct Match {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    year: Option<i32>,
    releases: Vec<(String, Option<String>)>, // (release id, release-group id)
}

fn best_recording(v: &Value, t: &Track, artist_known: bool) -> Option<Match> {
    let recs = v.get("recordings")?.as_array()?;
    let min_score = if artist_known { 90 } else { 98 };
    let rec = recs.iter().find(|r| {
        let score = r.get("score").and_then(|s| s.as_i64()).unwrap_or(0);
        let len_ok = match (r.get("length").and_then(|l| l.as_f64()), t.duration > 0.0) {
            (Some(ms), true) => (ms / 1000.0 - t.duration).abs() < 8.0,
            _ => true,
        };
        score >= min_score && len_ok
    })?;
    let mut releases: Vec<&Value> = rec.get("releases").and_then(|r| r.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
    releases.sort_by_key(|r| -release_rank(r));
    let first = releases.first();
    Some(Match {
        title: rec.get("title").and_then(|s| s.as_str()).map(String::from),
        artist: credit(rec),
        album: first.and_then(|r| r.get("title")).and_then(|s| s.as_str()).map(String::from),
        year: first.and_then(|r| year_of(r)).or_else(|| rec.get("first-release-date").and_then(|d| d.as_str()).and_then(crate::library::tags::parse_year)),
        releases: releases
            .iter()
            .take(4)
            .filter_map(|r| {
                let id = r.get("id")?.as_str()?.to_string();
                let rg = r.get("release-group").and_then(|g| g.get("id")).and_then(|i| i.as_str()).map(String::from);
                Some((id, rg))
            })
            .collect(),
    })
}

fn best_release(v: &Value) -> Option<Match> {
    let rels = v.get("releases")?.as_array()?;
    let mut good: Vec<&Value> = rels.iter().filter(|r| r.get("score").and_then(|s| s.as_i64()).unwrap_or(0) >= 90).collect();
    if good.is_empty() {
        return None;
    }
    good.sort_by_key(|r| -release_rank(r));
    let first = good[0];
    Some(Match {
        title: None,
        artist: credit(first),
        album: first.get("title").and_then(|s| s.as_str()).map(String::from),
        year: year_of(first),
        releases: good
            .iter()
            .take(4)
            .filter_map(|r| {
                let id = r.get("id")?.as_str()?.to_string();
                let rg = r.get("release-group").and_then(|g| g.get("id")).and_then(|i| i.as_str()).map(String::from);
                Some((id, rg))
            })
            .collect(),
    })
}

fn fetch_cover(client: &Client, lib: &Library, releases: &[(String, Option<String>)]) -> Result<Option<(String, String)>, NetError> {
    for (rel, rg) in releases {
        let mut urls = vec![format!("https://coverartarchive.org/release/{rel}/front-500")];
        if let Some(rg) = rg {
            urls.push(format!("https://coverartarchive.org/release-group/{rg}/front-500"));
        }
        for u in urls {
            if let Some(bytes) = client.bytes(&u)? {
                if let Some(stored) = lib.art.store(&bytes) {
                    return Ok(Some(stored));
                }
            }
        }
    }
    Ok(None)
}

fn album_key(t: &Track) -> String {
    let artist = if t.album_artist.is_empty() { &t.artist } else { &t.album_artist };
    format!("{}\u{1f}{}", artist.to_lowercase(), t.album.to_lowercase())
}

fn run_batch(lib: &Library, client: &mut Client, notify: &Notify) -> Result<usize, NetError> {
    let tracks = lib.db.needs_identify(200).unwrap_or_default();
    if tracks.is_empty() {
        return Ok(0);
    }
    let total = tracks.len();
    // Albums with artist + album but no art: one lookup per album.
    let mut albums: HashMap<String, Vec<&Track>> = HashMap::new();
    let mut singles: Vec<&Track> = Vec::new();
    for t in &tracks {
        if !t.artist.is_empty() && !t.album.is_empty() {
            albums.entry(album_key(t)).or_default().push(t);
        } else {
            singles.push(t);
        }
    }
    let mut done = 0;
    for (key, group) in albums {
        let t0 = group[0];
        let artist = if t0.album_artist.is_empty() { &t0.artist } else { &t0.album_artist };
        let cache_key = format!("rel:{key}");
        let m = match lib.db.mb_cache_get(&cache_key) {
            Some(Some(json)) => serde_json::from_str::<Value>(&json).ok().and_then(|v| best_release(&v)),
            Some(None) => None,
            None => {
                let query = format!("release:{} AND artist:{}", q(&t0.album), q(artist));
                let v = client.mb(&format!("release?query={}&fmt=json&limit=8", urlencoding::encode(&query)))?;
                lib.db.mb_cache_put(&cache_key, Some(&v.to_string()));
                best_release(&v)
            }
        };
        let cover = match &m {
            Some(m) => fetch_cover(client, lib, &m.releases)?,
            None => None,
        };
        for t in &group {
            match (&m, &cover) {
                (Some(m), cover) => {
                    let patch = IdentifyPatch {
                        year: m.year,
                        art: cover.as_ref().map(|c| c.0.clone()),
                        ..Default::default()
                    };
                    let _ = lib.db.apply_patch(t.id, &patch, cover.as_ref().map(|c| c.1.as_str()));
                }
                _ => {
                    let _ = lib.db.mark_identified(t.id, 2);
                }
            }
            done += 1;
        }
        notify(done, total);
    }
    for t in singles {
        let artist_known = !t.artist.is_empty();
        let cache_key = format!("rec:{}\u{1f}{}", t.artist.to_lowercase(), t.title.to_lowercase());
        let raw = match lib.db.mb_cache_get(&cache_key) {
            Some(v) => v.and_then(|j| serde_json::from_str::<Value>(&j).ok()),
            None => {
                let mut query = format!("recording:{}", q(&t.title));
                if artist_known {
                    query.push_str(&format!(" AND artist:{}", q(&t.artist)));
                }
                let v = client.mb(&format!("recording?query={}&fmt=json&limit=10", urlencoding::encode(&query)))?;
                lib.db.mb_cache_put(&cache_key, Some(&v.to_string()));
                Some(v)
            }
        };
        let m = raw.as_ref().and_then(|v| best_recording(v, t, artist_known));
        match m {
            Some(m) => {
                let cover = if t.art.is_none() { fetch_cover(client, lib, &m.releases)? } else { None };
                let patch = IdentifyPatch {
                    title: m.title,
                    artist: m.artist,
                    album: m.album,
                    year: m.year,
                    art: cover.as_ref().map(|c| c.0.clone()),
                };
                let _ = lib.db.apply_patch(t.id, &patch, cover.as_ref().map(|c| c.1.as_str()));
            }
            None => {
                let _ = lib.db.mark_identified(t.id, 2);
            }
        }
        done += 1;
        notify(done, total);
    }
    Ok(total)
}

/// Background identifier. Send `()` to wake it (after scans, at startup).
pub fn spawn(lib: Arc<Library>, enabled: Arc<dyn Fn() -> bool + Send + Sync>, notify: Notify, changed: Arc<dyn Fn() + Send + Sync>) -> Sender<()> {
    let (tx, rx) = unbounded::<()>();
    std::thread::Builder::new()
        .name("identify".into())
        .spawn(move || {
            let mut client = Client::new();
            while rx.recv().is_ok() {
                while rx.try_recv().is_ok() {}
                if !enabled() {
                    continue;
                }
                loop {
                    match run_batch(&lib, &mut client, &notify) {
                        Ok(0) => break,
                        Ok(_) => changed(),
                        Err(NetError::Offline) => {
                            log::info!("identify: offline, will retry later");
                            break;
                        }
                        Err(NetError::Busy) => {
                            log::info!("identify: MusicBrainz busy, will retry later");
                            break;
                        }
                    }
                    if !enabled() {
                        break;
                    }
                }
                notify(0, 0);
                changed();
            }
        })
        .expect("spawn identify");
    tx
}
