//! Offline suggestions built only from the user's own library and listening history.

use crate::library::db::{Habits, Track};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// "mix" | "album" | "artist"
    pub kind: String,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub track_ids: Vec<i64>,
    pub art: Vec<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub title: String,
    pub cards: Vec<Card>,
}

const DAY: i64 = 86_400;
/// Most albums or artists a Home group lists; the full lists have their own pages.
const GROUP_LIMIT: usize = 36;

pub fn album_artist(t: &Track) -> &str {
    if !t.album_artist.is_empty() {
        &t.album_artist
    } else {
        &t.artist
    }
}

/// Same key the UI uses to identify an album.
pub fn album_key(t: &Track) -> String {
    format!("{}\u{1f}{}", album_artist(t).to_lowercase(), t.album.to_lowercase())
}

fn genre_tokens(g: &str) -> HashSet<String> {
    g.to_lowercase()
        .split(|c: char| c == '/' || c == ';' || c == ',' || c == '|')
        .flat_map(|part| {
            let p = part.trim().to_string();
            let mut v: Vec<String> = p.split([' ', '-']).filter(|w| w.len() > 2).map(String::from).collect();
            v.push(p);
            v
        })
        .filter(|s| !s.is_empty())
        .collect()
}

fn primary_genre(g: &str) -> Option<String> {
    let first = g.split(['/', ';', ',', '|']).next()?.trim();
    if first.is_empty() {
        return None;
    }
    let mut c = first.chars();
    Some(c.next()?.to_uppercase().collect::<String>() + c.as_str())
}

fn collage(tracks: &[&Track]) -> Vec<String> {
    let mut seen = HashSet::new();
    tracks.iter().filter_map(|t| t.art.clone()).filter(|a| seen.insert(a.clone())).take(4).collect()
}

fn artist_names(tracks: &[&Track], n: usize) -> String {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for t in tracks {
        if !t.artist.is_empty() {
            *counts.entry(t.artist.as_str()).or_default() += 1;
        }
    }
    let mut v: Vec<(&str, usize)> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let names: Vec<&str> = v.iter().take(n).map(|x| x.0).collect();
    match names.len() {
        0 => String::new(),
        _ if v.len() > n => format!("{} and more", names.join(", ")),
        _ => names.join(", "),
    }
}

pub type Taste = HashMap<i64, f64>;

/// What listening says about one song, apart from likes and plays. The website adds those itself.
pub fn habit_score(h: &Habits, duration: f64) -> f64 {
    let length = if duration > 0.0 { duration } else { 200.0 };
    (h.seconds / length).min(12.0) * 0.5 + h.finished.min(12.0) * 0.4 + h.repeats.min(6.0) + h.added.min(5.0) * 0.8 - h.skipped.min(8.0) * 0.9
}

/// How much you seem to enjoy each song. Songs you have not played yet borrow a little from their artist and genre.
pub fn taste(all: &[Track], habits: &HashMap<i64, Habits>) -> Taste {
    let groups = |t: &Track| {
        let artist = (!t.artist.is_empty()).then(|| format!("a:{}", t.artist.to_lowercase()));
        let genre = primary_genre(&t.genre).map(|g| format!("g:{}", g.to_lowercase()));
        artist.into_iter().chain(genre).collect::<Vec<_>>()
    };
    let own: Taste = all
        .iter()
        .map(|t| {
            let learned = habits.get(&t.id).map_or(0.0, |h| habit_score(h, t.duration));
            (t.id, learned + if t.liked { 3.0 } else { 0.0 } + (t.plays as f64).ln_1p() * 0.7)
        })
        .collect();
    let mut sums: HashMap<String, (f64, f64)> = HashMap::new();
    for t in all {
        for g in groups(t) {
            let s = sums.entry(g).or_default();
            s.0 += own[&t.id];
            s.1 += 1.0;
        }
    }
    all.iter()
        .map(|t| {
            let near: Vec<f64> = groups(t).iter().map(|g| sums[g].0 / sums[g].1).collect();
            let borrowed = if near.is_empty() { 0.0 } else { near.iter().sum::<f64>() / near.len() as f64 };
            (t.id, own[&t.id] + borrowed * 0.5)
        })
        .collect()
}

/// Songs by chance, where the ones you enjoy come up more often and every other song still can.
pub fn picks(all: &[Track], taste: &Taste, not: &HashSet<i64>, like: Option<&Track>, n: usize) -> Vec<i64> {
    let mut rng = rand::thread_rng();
    let mut scored: Vec<(f64, i64)> = all
        .iter()
        .filter(|t| !not.contains(&t.id))
        .map(|t| {
            let artist = like.is_some_and(|l| !l.artist.is_empty() && l.artist.eq_ignore_ascii_case(&t.artist));
            let genre = like.is_some_and(|l| primary_genre(&l.genre).is_some() && primary_genre(&l.genre) == primary_genre(&t.genre));
            let w = 1.0 + taste.get(&t.id).copied().unwrap_or(0.0).max(0.0) * 0.7 + if artist { 2.0 } else { 0.0 } + if genre { 1.5 } else { 0.0 };
            (rng.gen::<f64>().powf(1.0 / w), t.id)
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().take(n).map(|s| s.1).collect()
}

/// Weighted shuffle: songs you enjoy surface more, with variety per artist.
fn mix_order(mut tracks: Vec<&Track>, taste: &Taste, rng: &mut StdRng, limit: usize) -> Vec<i64> {
    let mut scored: Vec<(f64, &Track)> = tracks
        .drain(..)
        .map(|t| {
            let w = 1.0 + taste.get(&t.id).copied().unwrap_or(0.0).max(0.0) * 0.7;
            (rng.gen::<f64>().powf(1.0 / w), t)
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let mut per_artist: HashMap<&str, usize> = HashMap::new();
    let mut out = Vec::new();
    let mut overflow = Vec::new();
    for (_, t) in scored {
        let c = per_artist.entry(t.artist.as_str()).or_default();
        if *c < 4 {
            *c += 1;
            out.push(t.id);
        } else {
            overflow.push(t.id);
        }
        if out.len() >= limit {
            break;
        }
    }
    out.extend(overflow.into_iter().take(limit.saturating_sub(out.len())));
    out
}

/// "Song radio": tracks most like `seed`, seed first.
pub fn radio(seed: &Track, all: &[Track], taste: &Taste, coplay: &HashMap<i64, u32>, limit: usize, rng_seed: u64) -> Vec<i64> {
    let mut rng = StdRng::seed_from_u64(rng_seed);
    let sg = genre_tokens(&seed.genre);
    let mut scored: Vec<(f64, &Track)> = all
        .iter()
        .filter(|t| t.id != seed.id)
        .map(|t| {
            let mut s = 0.0;
            if !seed.artist.is_empty() && t.artist.eq_ignore_ascii_case(&seed.artist) {
                s += 3.0;
            }
            if !seed.album.is_empty() && album_key(t) == album_key(seed) {
                s += 0.5;
            }
            let tg = genre_tokens(&t.genre);
            if !sg.is_empty() && !tg.is_empty() {
                let inter = sg.intersection(&tg).count() as f64;
                let union = sg.union(&tg).count() as f64;
                s += 4.0 * inter / union;
            }
            if let (Some(a), Some(b)) = (seed.year, t.year) {
                let d = (a - b).abs();
                s += if d <= 3 { 2.0 } else if d <= 8 { 1.0 } else { 0.0 };
            }
            s += (*coplay.get(&t.id).unwrap_or(&0) as f64).min(3.0) * 0.7;
            s += (taste.get(&t.id).copied().unwrap_or(0.0) * 0.25).clamp(-1.0, 2.0);
            s += rng.gen::<f64>() * 1.5;
            (s, t)
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let mut per_artist: HashMap<String, usize> = HashMap::new();
    let mut out = vec![seed.id];
    for (_, t) in scored {
        let key = t.artist.to_lowercase();
        let cap = if t.artist.eq_ignore_ascii_case(&seed.artist) { 6 } else { 3 };
        let c = per_artist.entry(key).or_default();
        if *c >= cap {
            continue;
        }
        *c += 1;
        out.push(t.id);
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// Tracks played within 30 minutes of `seed` in history, with counts.
pub fn coplay(plays: &[(i64, i64)], seed: i64) -> HashMap<i64, u32> {
    let mut out = HashMap::new();
    let times: Vec<i64> = plays.iter().filter(|p| p.0 == seed).map(|p| p.1).collect();
    for (id, at) in plays {
        if *id != seed && times.iter().any(|t| (t - at).abs() < 1800) {
            *out.entry(*id).or_insert(0) += 1;
        }
    }
    out
}

fn album_card(key: &str, tracks: &[&Track]) -> Card {
    let t = tracks[0];
    Card {
        kind: "album".into(),
        id: key.to_string(),
        title: if t.album.is_empty() { "Unknown album".into() } else { t.album.clone() },
        subtitle: album_artist(t).to_string(),
        track_ids: tracks.iter().map(|t| t.id).collect(),
        art: collage(tracks).into_iter().take(1).collect(),
        color: t.color.clone(),
    }
}

fn artist_card(name: &str, tracks: &[&Track]) -> Card {
    Card {
        kind: "artist".into(),
        id: name.to_lowercase(),
        title: name.to_string(),
        subtitle: "Artist".into(),
        track_ids: tracks.iter().map(|t| t.id).collect(),
        art: collage(tracks).into_iter().take(1).collect(),
        color: tracks.iter().find_map(|t| t.color.clone()),
    }
}

/// The Home groups. The same library, history and day always give the same cards in the same
/// order, so nothing moves around between reloads. (That is why these maps are sorted.)
pub fn home(all: &[Track], taste: &Taste, plays: &[(i64, i64)], now: i64) -> Vec<Section> {
    if all.is_empty() {
        return vec![];
    }
    let mut rng = StdRng::seed_from_u64((now / DAY) as u64);
    let by_id: HashMap<i64, &Track> = all.iter().map(|t| (t.id, t)).collect();
    let mut albums: BTreeMap<String, Vec<&Track>> = BTreeMap::new();
    let mut artists: BTreeMap<String, Vec<&Track>> = BTreeMap::new();
    for t in all {
        if !t.album.is_empty() {
            albums.entry(album_key(t)).or_default().push(t);
        }
        if !t.artist.is_empty() {
            artists.entry(t.artist.clone()).or_default().push(t);
        }
    }
    let mut sections = Vec::new();

    // Jump back in: albums from recent plays.
    let mut seen = HashSet::new();
    let recent_albums: Vec<Card> = plays
        .iter()
        .filter_map(|(id, _)| by_id.get(id))
        .filter(|t| !t.album.is_empty())
        .map(|t| album_key(t))
        .filter(|k| seen.insert(k.clone()))
        .take(8)
        .filter_map(|k| albums.get(&k).map(|ts| album_card(&k, ts)))
        .collect();
    if !recent_albums.is_empty() {
        sections.push(Section { id: "jump".into(), title: "Jump back in".into(), cards: recent_albums });
    }

    // Made for you: genre mixes, On Repeat, Liked mix, Rediscover.
    let mut made = Vec::new();
    let month_ago = now - 30 * DAY;
    let mut recent_counts: HashMap<i64, usize> = HashMap::new();
    for (id, at) in plays {
        if *at >= month_ago {
            *recent_counts.entry(*id).or_default() += 1;
        }
    }
    let mut on_repeat: Vec<(i64, usize)> = recent_counts.iter().filter(|(_, c)| **c >= 2).map(|(a, b)| (*a, *b)).collect();
    on_repeat.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    if on_repeat.len() >= 5 {
        let ts: Vec<&Track> = on_repeat.iter().take(30).filter_map(|(id, _)| by_id.get(id).copied()).collect();
        made.push(Card {
            kind: "mix".into(),
            id: "mix:repeat".into(),
            title: "On Repeat".into(),
            subtitle: "Songs you can't stop playing".into(),
            track_ids: ts.iter().map(|t| t.id).collect(),
            art: collage(&ts),
            color: ts.iter().find_map(|t| t.color.clone()),
        });
    }

    // The songs you enjoy most, judging by how you listen.
    let mut loved: Vec<&Track> = all.iter().filter(|t| taste.get(&t.id).is_some_and(|s| *s >= 2.5)).collect();
    if loved.len() >= 5 {
        loved.sort_by(|a, b| taste[&b.id].total_cmp(&taste[&a.id]).then(a.id.cmp(&b.id)));
        loved.truncate(40);
        made.push(Card {
            kind: "mix".into(),
            id: "mix:favorites".into(),
            title: "Your Favorites".into(),
            subtitle: "Picked from how you listen".into(),
            track_ids: mix_order(loved.clone(), taste, &mut rng, 40),
            art: collage(&loved),
            color: loved.iter().find_map(|t| t.color.clone()),
        });
    }

    let mut genres: BTreeMap<String, Vec<&Track>> = BTreeMap::new();
    for t in all {
        if let Some(g) = primary_genre(&t.genre) {
            genres.entry(g).or_default().push(t);
        }
    }
    let mut genre_rank: Vec<(String, f64)> = genres
        .iter()
        .filter(|(_, ts)| ts.len() >= 8)
        .map(|(g, ts)| (g.clone(), ts.len() as f64 + 3.0 * ts.iter().map(|t| t.plays as f64).sum::<f64>()))
        .collect();
    genre_rank.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    for (g, _) in genre_rank.iter().take(6) {
        let ts = genres[g].clone();
        let ids = mix_order(ts.clone(), taste, &mut rng, 50);
        let picked: Vec<&Track> = ids.iter().filter_map(|id| by_id.get(id).copied()).collect();
        made.push(Card {
            kind: "mix".into(),
            id: format!("mix:genre:{}", g.to_lowercase()),
            title: format!("{g} Mix"),
            subtitle: artist_names(&picked, 3),
            track_ids: ids,
            art: collage(&picked),
            color: picked.iter().find_map(|t| t.color.clone()),
        });
    }
    // No genres tagged? Fall back to artist-based mixes.
    if genre_rank.is_empty() {
        let mut top: Vec<(&String, &Vec<&Track>)> = artists.iter().filter(|(_, v)| v.len() >= 3).collect();
        top.sort_by(|a, b| {
            let pa: i64 = a.1.iter().map(|t| t.plays).sum();
            let pb: i64 = b.1.iter().map(|t| t.plays).sum();
            pb.cmp(&pa).then(b.1.len().cmp(&a.1.len()))
        });
        for (name, _) in top.into_iter().take(4) {
            let seed = artists[name][0];
            let ids = radio(seed, all, taste, &HashMap::new(), 50, (now / DAY) as u64);
            let picked: Vec<&Track> = ids.iter().filter_map(|id| by_id.get(id).copied()).collect();
            made.push(Card {
                kind: "mix".into(),
                id: format!("mix:artist:{}", name.to_lowercase()),
                title: format!("{name} Mix"),
                subtitle: artist_names(&picked, 3),
                track_ids: ids,
                art: collage(&picked),
                color: seed.color.clone(),
            });
        }
    }
    let liked: Vec<&Track> = all.iter().filter(|t| t.liked).collect();
    if liked.len() >= 5 {
        let ids = mix_order(liked.clone(), taste, &mut rng, 60);
        made.push(Card {
            kind: "mix".into(),
            id: "mix:liked".into(),
            title: "Liked Mix".into(),
            subtitle: "Favorites, freshly shuffled".into(),
            track_ids: ids,
            art: collage(&liked),
            color: liked.iter().find_map(|t| t.color.clone()),
        });
    }
    let stale: Vec<&Track> = all
        .iter()
        .filter(|t| (t.plays > 0 && t.last_played.map(|l| l < now - 60 * DAY).unwrap_or(false)) || (t.liked && t.plays == 0))
        .collect();
    if stale.len() >= 5 {
        let ids = mix_order(stale.clone(), taste, &mut rng, 40);
        let picked: Vec<&Track> = ids.iter().filter_map(|id| by_id.get(id).copied()).collect();
        made.push(Card {
            kind: "mix".into(),
            id: "mix:rediscover".into(),
            title: "Rediscover".into(),
            subtitle: "Old favorites you haven't played lately".into(),
            track_ids: ids,
            art: collage(&picked),
            color: picked.iter().find_map(|t| t.color.clone()),
        });
    }
    if !made.is_empty() {
        sections.push(Section { id: "made".into(), title: "Made for you".into(), cards: made });
    }

    // Because you listened to <artist>.
    if let Some(last) = plays.iter().filter_map(|(id, _)| by_id.get(id)).find(|t| !t.artist.is_empty()) {
        let sg = genre_tokens(&last.genre);
        let mut similar: Vec<(f64, &String)> = artists
            .iter()
            .filter(|(name, _)| !name.eq_ignore_ascii_case(&last.artist))
            .map(|(name, ts)| {
                let tg: HashSet<String> = ts.iter().flat_map(|t| genre_tokens(&t.genre)).collect();
                let overlap = if sg.is_empty() { 0.0 } else { sg.intersection(&tg).count() as f64 };
                let years = match last.year {
                    Some(y) => ts.iter().filter(|t| t.year.map(|ty| (ty - y).abs() <= 6).unwrap_or(false)).count() as f64 / ts.len() as f64,
                    None => 0.0,
                };
                (overlap * 2.0 + years + rng.gen::<f64>() * 0.5, name)
            })
            .filter(|(s, _)| *s > 1.0)
            .collect();
        similar.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let cards: Vec<Card> = similar.iter().take(8).map(|(_, n)| artist_card(n, &artists[*n])).collect();
        if cards.len() >= 3 {
            sections.push(Section {
                id: "because".into(),
                title: format!("Because you listened to {}", last.artist),
                cards,
            });
        }
    }

    // Recently added albums.
    let mut recent: Vec<(&String, i64)> = albums.iter().map(|(k, ts)| (k, ts.iter().map(|t| t.added_at).max().unwrap_or(0))).collect();
    recent.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let cards: Vec<Card> = recent.iter().take(GROUP_LIMIT).map(|(k, _)| album_card(k, &albums[*k])).collect();
    if !cards.is_empty() {
        sections.push(Section { id: "recent".into(), title: "Recently added".into(), cards });
    }

    // Your top artists.
    let mut top: Vec<(&String, i64, usize)> =
        artists.iter().map(|(n, ts)| (n, ts.iter().map(|t| t.plays).sum::<i64>(), ts.len())).collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(b.0)));
    let cards: Vec<Card> = top.iter().take(GROUP_LIMIT).map(|(n, _, _)| artist_card(n, &artists[*n])).collect();
    if !cards.is_empty() {
        sections.push(Section { id: "artists".into(), title: "Your top artists".into(), cards });
    }

    // Through the years: decade mixes.
    let mut decades: HashMap<i32, Vec<&Track>> = HashMap::new();
    for t in all {
        if let Some(y) = t.year {
            decades.entry(y / 10 * 10).or_default().push(t);
        }
    }
    let mut ds: Vec<i32> = decades.iter().filter(|(_, v)| v.len() >= 10).map(|(d, _)| *d).collect();
    ds.sort_by(|a, b| b.cmp(a));
    let cards: Vec<Card> = ds
        .iter()
        .map(|d| {
            let ids = mix_order(decades[d].clone(), taste, &mut rng, 50);
            let picked: Vec<&Track> = ids.iter().filter_map(|id| by_id.get(id).copied()).collect();
            Card {
                kind: "mix".into(),
                id: format!("mix:decade:{d}"),
                title: format!("{}s Mix", d),
                subtitle: artist_names(&picked, 3),
                track_ids: ids,
                art: collage(&picked),
                color: picked.iter().find_map(|t| t.color.clone()),
            }
        })
        .collect();
    if cards.len() >= 2 {
        sections.push(Section { id: "decades".into(), title: "Through the years".into(), cards });
    }

    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: i64, artist: &str, genre: &str, year: i32) -> Track {
        Track {
            id,
            path: format!("{id}.mp3"),
            title: format!("Song {id}"),
            artist: artist.into(),
            album: format!("{artist} album"),
            album_artist: String::new(),
            genre: genre.into(),
            year: Some(year),
            track_no: None,
            disc_no: None,
            duration: 200.0,
            format: "MP3".into(),
            sample_rate: None,
            bit_depth: None,
            bitrate: None,
            channels: None,
            art: None,
            color: None,
            liked: false,
            liked_at: None,
            added_at: id,
            plays: 0,
            last_played: None,
        }
    }

    #[test]
    fn radio_starts_with_seed_and_prefers_similar() {
        let mut lib = vec![t(1, "A", "Rock", 1995)];
        for i in 2..20 {
            lib.push(t(i, &format!("R{i}"), "Rock", 1996));
        }
        for i in 20..40 {
            lib.push(t(i, &format!("J{i}"), "Jazz", 1960));
        }
        let r = radio(&lib[0], &lib, &Taste::new(), &HashMap::new(), 10, 7);
        assert_eq!(r[0], 1);
        assert!(r[1..].iter().all(|id| *id < 20), "{r:?}");
    }

    #[test]
    fn home_on_fresh_library() {
        assert!(home(&[], &Taste::new(), &[], 0).is_empty());
        let lib: Vec<Track> = (1..30).map(|i| t(i, &format!("Artist {}", i % 5), "Pop", 2000 + (i as i32 % 3))).collect();
        let s = home(&lib, &Taste::new(), &[], 1_700_000_000);
        assert!(s.iter().any(|s| s.id == "made"));
        assert!(s.iter().any(|s| s.id == "recent"));
    }

    #[test]
    fn home_is_the_same_on_every_reload() {
        // Equal play counts and dates everywhere, so only the tie-breaking decides the order.
        for genre in ["", "Pop"] {
            let lib: Vec<Track> = (1..60)
                .map(|i| Track { added_at: 5, ..t(i, &format!("Artist {}", i % 12), genre, 2000 + (i as i32 % 30)) })
                .collect();
            let plays: Vec<(i64, i64)> = (1..60).map(|i| (i, 1_700_000_000 - i)).collect();
            let cards = || serde_json::to_string(&home(&lib, &taste(&lib, &HashMap::new()), &plays, 1_700_000_000)).unwrap();
            let first = cards();
            for _ in 0..20 {
                assert_eq!(cards(), first);
            }
        }
    }

    #[test]
    fn songs_you_enjoy_come_up_more_but_every_song_can() {
        let lib: Vec<Track> = (1..=10).map(|i| t(i, &format!("A{i}"), "", 2000)).collect();
        let good = Habits { seconds: 1000.0, finished: 5.0, repeats: 1.0, ..Default::default() };
        let habits = HashMap::from([(1, good), (2, Habits { skipped: 5.0, ..Default::default() })]);
        let taste = taste(&lib, &habits);
        assert!(taste[&1] > 4.0 && taste[&2] < 0.0);
        let mut counts: HashMap<i64, usize> = HashMap::new();
        for _ in 0..3000 {
            *counts.entry(picks(&lib, &taste, &HashSet::from([10]), None, 1)[0]).or_default() += 1;
        }
        assert!(counts[&1] > counts[&3] * 2, "{counts:?}");
        assert_eq!(counts.len(), 9, "all but the one that was ruled out");
    }
}
