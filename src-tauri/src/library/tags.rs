//! Reads tags, audio properties, artwork and lyrics from a file (lofty, with ffprobe fallback).

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::tag::{Accessor, ItemKey, Tag};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Default, Clone)]
pub struct Meta {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub duration: f64,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub bitrate: Option<u32>,
    pub channels: Option<u32>,
    pub picture: Option<Vec<u8>>,
    pub lyrics: Option<String>,
}

fn clean(s: Option<std::borrow::Cow<'_, str>>) -> Option<String> {
    s.map(|v| v.trim().trim_matches('\0').to_string()).filter(|v| !v.is_empty())
}

pub fn parse_year(s: &str) -> Option<i32> {
    let digits: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take(4).collect();
    digits.parse().ok().filter(|y| (1000..=2999).contains(y))
}

/// ID3v1-style numeric genres like "(17)" or "17".
fn fix_genre(g: String) -> String {
    let inner = g.trim_start_matches('(').split(')').next().unwrap_or("").to_string();
    if let Ok(n) = inner.parse::<usize>() {
        const G: &[&str] = &[
            "Blues", "Classic Rock", "Country", "Dance", "Disco", "Funk", "Grunge", "Hip-Hop", "Jazz", "Metal",
            "New Age", "Oldies", "Other", "Pop", "R&B", "Rap", "Reggae", "Rock", "Techno", "Industrial",
            "Alternative", "Ska", "Death Metal", "Pranks", "Soundtrack", "Euro-Techno", "Ambient", "Trip-Hop",
            "Vocal", "Jazz+Funk", "Fusion", "Trance", "Classical", "Instrumental", "Acid", "House", "Game",
            "Sound Clip", "Gospel", "Noise", "Alternative Rock", "Bass", "Soul", "Punk", "Space", "Meditative",
            "Instrumental Pop", "Instrumental Rock", "Ethnic", "Gothic", "Darkwave", "Techno-Industrial",
            "Electronic", "Pop-Folk", "Eurodance", "Dream", "Southern Rock", "Comedy", "Cult", "Gangsta",
            "Top 40", "Christian Rap", "Pop/Funk", "Jungle", "Native American", "Cabaret", "New Wave",
            "Psychedelic", "Rave", "Showtunes", "Trailer", "Lo-Fi", "Tribal", "Acid Punk", "Acid Jazz", "Polka",
            "Retro", "Musical", "Rock & Roll", "Hard Rock",
        ];
        if let Some(name) = G.get(n) {
            return name.to_string();
        }
    }
    g
}

fn from_tag(m: &mut Meta, tag: &Tag) {
    m.title = m.title.take().or_else(|| clean(tag.title()));
    m.artist = m.artist.take().or_else(|| clean(tag.artist()));
    m.album = m.album.take().or_else(|| clean(tag.album()));
    m.genre = m.genre.take().or_else(|| clean(tag.genre()).map(fix_genre));
    m.album_artist = m
        .album_artist
        .take()
        .or_else(|| tag.get_string(&ItemKey::AlbumArtist).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
    m.track_no = m.track_no.or_else(|| tag.track());
    m.disc_no = m.disc_no.or_else(|| tag.disk());
    if m.year.is_none() {
        m.year = [ItemKey::Year, ItemKey::RecordingDate, ItemKey::OriginalReleaseDate]
            .iter()
            .find_map(|k| tag.get_string(k).and_then(parse_year));
    }
    if m.lyrics.is_none() {
        m.lyrics = tag.get_string(&ItemKey::Lyrics).map(|s| s.to_string()).filter(|s| !s.trim().is_empty());
    }
    if m.picture.is_none() {
        let pics = tag.pictures();
        let front = pics
            .iter()
            .find(|p| p.pic_type() == PictureType::CoverFront)
            .or_else(|| pics.first());
        m.picture = front.map(|p| p.data().to_vec());
    }
}

pub fn read(path: &Path) -> Option<Meta> {
    match lofty::read_from_path(path) {
        Ok(tagged) => {
            let mut m = Meta::default();
            let props = tagged.properties();
            m.duration = props.duration().as_secs_f64();
            m.sample_rate = props.sample_rate();
            m.bit_depth = props.bit_depth().map(|b| b as u32);
            m.bitrate = props.audio_bitrate();
            m.channels = props.channels().map(|c| c as u32);
            if let Some(t) = tagged.primary_tag() {
                from_tag(&mut m, t);
            }
            for t in tagged.tags() {
                from_tag(&mut m, t);
            }
            Some(m)
        }
        Err(_) => ffprobe(path),
    }
}

/// Fallback for formats lofty can't read (WMA, DSD...). Requires ffprobe on PATH.
pub fn ffprobe(path: &Path) -> Option<Meta> {
    let exe = crate::audio::source::ffmpeg_tool("ffprobe")?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"]).arg(path);
    crate::audio::source::hide_window(&mut cmd);
    let out = cmd.output().ok()?;
    let v: Value = serde_json::from_slice(&out.stdout).ok()?;
    let fmt = v.get("format")?;
    let tags = fmt.get("tags").cloned().unwrap_or(Value::Null);
    let tag = |k: &str| -> Option<String> {
        tags.as_object()?
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(k))
            .and_then(|(_, v)| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let stream = v.get("streams").and_then(|s| s.as_array()).and_then(|a| {
        a.iter().find(|s| s.get("codec_type").and_then(|c| c.as_str()) == Some("audio")).cloned()
    });
    let num = |val: Option<&Value>| -> Option<f64> {
        val.and_then(|x| x.as_str().and_then(|s| s.parse().ok()).or_else(|| x.as_f64()))
    };
    Some(Meta {
        title: tag("title"),
        artist: tag("artist"),
        album: tag("album"),
        album_artist: tag("album_artist").or_else(|| tag("albumartist")),
        genre: tag("genre"),
        year: tag("date").or_else(|| tag("year")).and_then(|s| parse_year(&s)),
        track_no: tag("track").and_then(|s| s.split('/').next().and_then(|n| n.trim().parse().ok())),
        disc_no: tag("disc").and_then(|s| s.split('/').next().and_then(|n| n.trim().parse().ok())),
        duration: num(fmt.get("duration")).unwrap_or(0.0),
        sample_rate: num(stream.as_ref().and_then(|s| s.get("sample_rate"))).map(|x| x as u32),
        bit_depth: None,
        bitrate: num(fmt.get("bit_rate")).map(|b| (b / 1000.0) as u32),
        channels: stream.as_ref().and_then(|s| s.get("channels")).and_then(|c| c.as_u64()).map(|c| c as u32),
        picture: None,
        lyrics: tag("lyrics"),
    })
}
