//! Lyrics: .lrc next to the file → lyrics inside the file → cache → LRCLIB (free, no key).

use crate::library::db::{Db, Track};
use serde::Serialize;
use std::path::Path;
use std::time::Duration;

pub const USER_AGENT: &str = "Crate/0.1.0 ( desktop music player for local files )";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Line {
    pub time: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub synced: Option<Vec<Line>>,
    pub plain: Option<String>,
    pub source: String,
}

fn parse_stamp(s: &str) -> Option<f64> {
    let (m, rest) = s.split_once(':')?;
    let m: f64 = m.trim().parse().ok()?;
    let sec: f64 = rest.trim().replace(':', ".").parse().ok()?;
    Some(m * 60.0 + sec)
}

/// Parses LRC text. Returns None if it has no timestamps.
pub fn parse_lrc(text: &str) -> Option<Vec<Line>> {
    let mut offset = 0.0;
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            } else if let Some(t) = parse_stamp(tag) {
                stamps.push(t);
            }
            rest = rest[end + 1..].trim_start();
        }
        // Strip word-level timing tags like <00:12.34>.
        let mut text = String::new();
        let mut in_tag = false;
        for c in rest.chars() {
            match c {
                '<' => in_tag = true,
                '>' if in_tag => in_tag = false,
                _ if !in_tag => text.push(c),
                _ => {}
            }
        }
        for t in stamps {
            lines.push(Line { time: (t - offset).max(0.0), text: text.trim().to_string() });
        }
    }
    if lines.is_empty() {
        return None;
    }
    lines.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
    Some(lines)
}

fn read_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    Some(match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(), // Latin-1 fallback
    })
}

pub fn from_text(text: &str, source: &str) -> Lyrics {
    match parse_lrc(text) {
        Some(lines) => Lyrics { synced: Some(lines), plain: None, source: source.into() },
        None => Lyrics { synced: None, plain: Some(text.trim().to_string()), source: source.into() },
    }
}

pub fn get(db: &Db, track: &Track, online: bool) -> Lyrics {
    let p = Path::new(&track.path);
    for ext in ["lrc", "LRC"] {
        if let Some(text) = read_text(&p.with_extension(ext)) {
            if !text.trim().is_empty() {
                return from_text(&text, "file");
            }
        }
    }
    if let Some(text) = db.embedded_lyrics(track.id) {
        return from_text(&text, "embedded");
    }
    if let Some((synced, plain, source)) = db.lyrics_cache_get(track.id) {
        let mut l = Lyrics { synced: synced.as_deref().and_then(parse_lrc), plain, source };
        if l.source == "none" {
            l.source.clear();
        }
        return l;
    }
    if !online || track.title.is_empty() || track.artist.is_empty() {
        return Lyrics::default();
    }
    match fetch_lrclib(track) {
        Ok(Some((synced, plain, instrumental))) => {
            let source = if instrumental { "instrumental" } else { "lrclib" };
            db.lyrics_cache_put(track.id, synced.as_deref(), plain.as_deref(), source);
            Lyrics { synced: synced.as_deref().and_then(parse_lrc), plain, source: source.into() }
        }
        Ok(None) => {
            db.lyrics_cache_put(track.id, None, None, "none");
            Lyrics::default()
        }
        Err(_) => Lyrics::default(), // offline: don't cache, try again later
    }
}

type LrcResult = Result<Option<(Option<String>, Option<String>, bool)>, ()>;

fn fetch_lrclib(t: &Track) -> LrcResult {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).user_agent(USER_AGENT).build();
    let mut url = format!(
        "https://lrclib.net/api/get?artist_name={}&track_name={}",
        urlencoding::encode(&t.artist),
        urlencoding::encode(&t.title)
    );
    if !t.album.is_empty() {
        url.push_str(&format!("&album_name={}", urlencoding::encode(&t.album)));
    }
    if t.duration > 0.0 {
        url.push_str(&format!("&duration={}", t.duration.round() as i64));
    }
    let pick = |v: &serde_json::Value| {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from).filter(|x| !x.trim().is_empty());
        let instrumental = v.get("instrumental").and_then(|x| x.as_bool()).unwrap_or(false);
        (s("syncedLyrics"), s("plainLyrics"), instrumental)
    };
    match agent.get(&url).call() {
        Ok(resp) => {
            let v: serde_json::Value = resp.into_json().map_err(|_| ())?;
            return Ok(Some(pick(&v)));
        }
        Err(ureq::Error::Status(404, _)) => {}
        Err(ureq::Error::Status(_, _)) => return Ok(None),
        Err(_) => return Err(()),
    }
    let url = format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        urlencoding::encode(&t.title),
        urlencoding::encode(&t.artist)
    );
    let resp = agent.get(&url).call().map_err(|_| ())?;
    let list: Vec<serde_json::Value> = resp.into_json().map_err(|_| ())?;
    let best = list.iter().find(|v| {
        let d = v.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.0);
        t.duration <= 0.0 || (d - t.duration).abs() < 5.0
    });
    Ok(best.map(pick))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_with_multi_stamps_and_offset() {
        let text = "[ar:Someone]\n[offset:500]\n[00:10.00][01:00.50]Chorus\n[00:05.20]<00:05.20>Hello <00:06.00>world";
        let l = parse_lrc(text).unwrap();
        assert_eq!(l.len(), 3);
        assert!((l[0].time - 4.7).abs() < 1e-9);
        assert_eq!(l[0].text, "Hello world");
        assert!((l[1].time - 9.5).abs() < 1e-9);
        assert_eq!(l[2].text, "Chorus");
    }

    #[test]
    fn plain_text_is_not_lrc() {
        assert!(parse_lrc("just some words\nmore words").is_none());
    }
}
