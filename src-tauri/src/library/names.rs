//! Best-effort song info from file and folder names, for files with missing tags.

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ParsedName {
    pub title: String,
    pub artist: Option<String>,
    pub track_no: Option<u32>,
}

const JUNK_WORDS: &[&str] = &[
    "official", "video", "audio", "lyric", "lyrics", "visualizer", "visualiser", "hd", "hq", "4k",
    "kbps", "320", "128", "256", "mv", "m/v", "free download", "music video", "clip officiel",
];

fn is_youtube_id(s: &str) -> bool {
    s.len() == 11 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && s.chars().any(|c| c.is_ascii_uppercase())
        && s.chars().any(|c| c.is_ascii_digit() || c == '_' || c == '-')
}

fn bracket_is_junk(inner: &str) -> bool {
    let l = inner.to_lowercase();
    if is_youtube_id(inner.trim()) {
        return true;
    }
    JUNK_WORDS.iter().any(|w| {
        if w.len() >= 4 {
            l.contains(w)
        } else {
            l.split(|c: char| !c.is_alphanumeric() && c != '/').any(|tok| tok == *w)
        }
    })
}

/// Removes "(Official Video)", "[320kbps]", YouTube ids, underscores and stray separators.
pub fn clean_junk(input: &str) -> String {
    let s = input.replace('_', " ");
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let close = match c {
            '(' => Some(')'),
            '[' => Some(']'),
            '{' => Some('}'),
            _ => None,
        };
        if let Some(close) = close {
            if let Some(rel) = chars[i + 1..].iter().position(|&x| x == close) {
                let inner: String = chars[i + 1..i + 1 + rel].iter().collect();
                if bracket_is_junk(&inner) {
                    i += rel + 2;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    // Trailing "-dQw4w9WgXcQ" style YouTube id.
    let trimmed = out.trim().to_string();
    let out = match trimmed.rsplit_once('-') {
        Some((head, tail)) if is_youtube_id(tail.trim()) => head.to_string(),
        _ => trimmed,
    };
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .trim_matches(|c: char| c == '-' || c == '.' || c == ' ' || c == '–' || c == '—')
        .to_string()
}

fn split_dash(s: &str) -> Vec<String> {
    let normalized = s.replace(" – ", " - ").replace(" — ", " - ");
    normalized
        .split(" - ")
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Strips a leading track number like "01 ", "01. ", "1 - ", "03)" (not "1979" or "99 Problems").
fn take_track_no(s: &str) -> (Option<u32>, String) {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 3 {
        return (None, s.to_string());
    }
    let rest = &s[digits.len()..];
    let leading_zero = digits.len() >= 2 && digits.starts_with('0');
    let sep_rest = rest.trim_start();
    let has_sep = sep_rest.starts_with('.') || sep_rest.starts_with('-') || sep_rest.starts_with(')');
    let valid = (has_sep && !rest.is_empty()) || (leading_zero && rest.starts_with(' '));
    if !valid {
        return (None, s.to_string());
    }
    let remainder = sep_rest
        .trim_start_matches(|c: char| c == '.' || c == '-' || c == ')' || c == ' ')
        .to_string();
    if remainder.is_empty() {
        return (None, s.to_string());
    }
    (digits.parse().ok(), remainder)
}

/// Parses a filename stem (no extension).
pub fn parse_filename(stem: &str) -> ParsedName {
    let cleaned = clean_junk(stem);
    let (track_no, rest) = take_track_no(&cleaned);
    let parts = split_dash(&rest);
    match parts.len() {
        0 => ParsedName { title: cleaned, artist: None, track_no },
        1 => ParsedName { title: parts[0].clone(), artist: None, track_no },
        _ => {
            // "Artist - Title" or "Artist - Album - 03 - Title"
            let (n2, title) = take_track_no(parts.last().unwrap());
            ParsedName {
                title,
                artist: Some(parts[0].clone()),
                track_no: track_no.or(n2),
            }
        }
    }
}

fn is_disc_dir(name: &str) -> bool {
    let l = name.to_lowercase().replace(' ', "");
    (l.starts_with("cd") || l.starts_with("disc") || l.starts_with("disk"))
        && l.chars().filter(|c| c.is_ascii_digit()).count() > 0
        && l.len() <= 7
}

/// Removes "2011 - " prefixes and " (2011)" / " [2011]" suffixes; returns (name, year).
pub fn strip_year(name: &str) -> (String, Option<i32>) {
    let n = name.trim();
    if n.len() > 7 && n[..4].chars().all(|c| c.is_ascii_digit()) {
        let rest = n[4..].trim_start();
        if rest.starts_with('-') || rest.starts_with('.') {
            let year = n[..4].parse().ok();
            return (rest.trim_start_matches(['-', '.', ' ']).trim().to_string(), year);
        }
    }
    for (o, c) in [('(', ')'), ('[', ']')] {
        if n.ends_with(c) {
            if let Some(start) = n.rfind(o) {
                let inner = &n[start + 1..n.len() - 1];
                if inner.len() == 4 && inner.chars().all(|c| c.is_ascii_digit()) {
                    return (n[..start].trim().to_string(), inner.parse().ok());
                }
            }
        }
    }
    (n.to_string(), None)
}

/// Guesses (artist, album, year) from folders between the library root and the file.
/// `dirs` is ordered from the root downward, excluding the root itself.
/// Folder names that hold loose songs rather than one album.
pub fn is_generic_dir(name: &str) -> bool {
    const GENERIC: &[&str] = &[
        "loose", "music", "my music", "downloads", "download", "unsorted", "misc", "miscellaneous", "new folder", "singles",
        "various", "various artists", "songs", "tracks", "audio", "mp3", "flac", "playlist", "playlists", "favorites",
        "favourites", "unknown", "unknown album", "other", "temp", "inbox", "to sort", "import", "imports",
    ];
    let n = name.trim().to_lowercase();
    GENERIC.contains(&n.as_str()) || n.starts_with("new folder")
}

pub fn infer_from_dirs(dirs: &[String]) -> (Option<String>, Option<String>, Option<i32>) {
    let mut d: Vec<&String> = dirs.iter().collect();
    while d.last().map(|s| is_disc_dir(s)).unwrap_or(false) {
        d.pop();
    }
    if d.last().map(|s| is_generic_dir(s)).unwrap_or(false) {
        return (None, None, None);
    }
    d.retain(|s| !is_generic_dir(s));
    match d.len() {
        0 => (None, None, None),
        1 => {
            let parts = split_dash(d[0]);
            if parts.len() == 2 {
                let (album, year) = strip_year(&parts[1]);
                (Some(parts[0].clone()), Some(album), year)
            } else {
                let (album, year) = strip_year(d[0]);
                (None, Some(album), year)
            }
        }
        n => {
            let (album, year) = strip_year(d[n - 1]);
            let parts = split_dash(&album);
            if parts.len() == 2 && parts[0].eq_ignore_ascii_case(d[n - 2]) {
                return (Some(d[n - 2].clone()), Some(parts[1].clone()), year);
            }
            (Some(d[n - 2].clone()), Some(album), year)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_folders_are_not_albums() {
        assert_eq!(infer_from_dirs(&["Loose".into()]), (None, None, None));
        assert_eq!(infer_from_dirs(&["Downloads".into(), "New folder (2)".into()]), (None, None, None));
        let (artist, album, _) = infer_from_dirs(&["Music".into(), "Adele".into(), "25".into()]);
        assert_eq!((artist.as_deref(), album.as_deref()), (Some("Adele"), Some("25")));
    }

    #[test]
    fn artist_title_with_junk() {
        let p = parse_filename("01 - Daft Punk - One More Time (Official Video)");
        assert_eq!(p.title, "One More Time");
        assert_eq!(p.artist.as_deref(), Some("Daft Punk"));
        assert_eq!(p.track_no, Some(1));
    }

    #[test]
    fn underscores_and_brackets() {
        let p = parse_filename("Radiohead_-_Karma_Police_[320kbps]");
        assert_eq!(p.title, "Karma Police");
        assert_eq!(p.artist.as_deref(), Some("Radiohead"));
    }

    #[test]
    fn number_titles_kept() {
        assert_eq!(parse_filename("1979").title, "1979");
        let p = parse_filename("99 Problems");
        assert_eq!(p.title, "99 Problems");
        assert_eq!(p.track_no, None);
    }

    #[test]
    fn track_prefix_styles() {
        let p = parse_filename("03. Paranoid Android");
        assert_eq!((p.title.as_str(), p.track_no), ("Paranoid Android", Some(3)));
        let p = parse_filename("07 Let Down");
        assert_eq!((p.title.as_str(), p.track_no), ("Let Down", Some(7)));
    }

    #[test]
    fn youtube_suffix() {
        let p = parse_filename("Rick Astley - Never Gonna Give You Up-dQw4w9WgXcQ");
        assert_eq!(p.title, "Never Gonna Give You Up");
    }

    #[test]
    fn remaster_kept() {
        let p = parse_filename("Queen - Bohemian Rhapsody (Remastered 2011)");
        assert_eq!(p.title, "Bohemian Rhapsody (Remastered 2011)");
    }

    #[test]
    fn dirs_artist_album() {
        let dirs = vec!["Radiohead".into(), "1997 - OK Computer".into(), "CD1".into()];
        assert_eq!(
            infer_from_dirs(&dirs),
            (Some("Radiohead".into()), Some("OK Computer".into()), Some(1997))
        );
        let dirs = vec!["Portishead - Dummy (1994)".into()];
        assert_eq!(
            infer_from_dirs(&dirs),
            (Some("Portishead".into()), Some("Dummy".into()), Some(1994))
        );
    }
}
