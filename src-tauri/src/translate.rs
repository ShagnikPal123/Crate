//! Explains lyrics written in another script (Korean, Japanese, Chinese, Russian…) in English.
//! Uses MyMemory: free, no account, about 5,000 characters a day. Every line is kept, so it is
//! only ever asked for once.

use crate::library::db::Db;
use crate::lyrics::{Lyrics, USER_AGENT};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// MyMemory takes up to 500 bytes at a time.
const MAX_BYTES: usize = 480;

fn script(c: char) -> Option<&'static str> {
    Some(match c as u32 {
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => "ko",
        0x3040..=0x30FF => "ja",
        0x3400..=0x9FFF => "zh-CN",
        0x0400..=0x04FF => "ru",
        0x0370..=0x03FF => "el",
        0x0590..=0x05FF => "he",
        0x0600..=0x06FF => "ar",
        0x0900..=0x097F => "hi",
        0x0E00..=0x0E7F => "th",
        _ => return None,
    })
}

/// The language of the whole song. Japanese also uses Chinese characters, so kana decides.
fn language(lines: &[&str]) -> Option<&'static str> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for s in lines.iter().flat_map(|l| l.chars()).filter_map(script) {
        *counts.entry(s).or_default() += 1;
    }
    if counts.contains_key("ja") && !counts.contains_key("ko") {
        return Some("ja");
    }
    let best = counts.into_iter().max_by_key(|(s, n)| (*n, *s))?.0;
    ["ko", "ja", "zh-CN", "ru", "el", "he", "ar", "hi", "th"].into_iter().find(|s| *s == best)
}

/// Groups lines into requests that stay under the size limit.
fn batches<'a>(lines: &[&'a str]) -> Vec<Vec<&'a str>> {
    let mut out: Vec<Vec<&str>> = Vec::new();
    let mut size = 0;
    for l in lines.iter().filter(|l| l.len() <= MAX_BYTES) {
        if out.is_empty() || size + l.len() + 1 > MAX_BYTES {
            out.push(vec![]);
            size = 0;
        }
        size += l.len() + 1;
        out.last_mut().unwrap().push(l);
    }
    out
}

fn ask(agent: &ureq::Agent, text: &str, from: &str) -> Option<String> {
    let url = format!("https://api.mymemory.translated.net/get?q={}&langpair={}%7Cen", urlencoding::encode(text), from);
    let v: serde_json::Value = agent.get(&url).call().ok()?.into_json().ok()?;
    let status = &v["responseStatus"];
    let ok = status.as_i64() == Some(200) || status.as_str() == Some("200");
    let text = v["responseData"]["translatedText"].as_str()?;
    if !ok || v["quotaFinished"].as_bool() == Some(true) || text.starts_with("MYMEMORY WARNING") {
        return None;
    }
    Some(text.replace("&#39;", "'").replace("&#10;", "\n").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

/// Meaning by lyric line. Lines already in the Latin alphabet are left out.
pub fn get(db: &Db, lyrics: &Lyrics, online: bool) -> HashMap<String, String> {
    let lines: Vec<&str> = match (&lyrics.synced, &lyrics.plain) {
        (Some(s), _) => s.iter().map(|l| l.text.trim()).collect(),
        (None, Some(p)) => p.lines().map(str::trim).collect(),
        _ => return HashMap::new(),
    };
    let Some(from) = language(&lines) else { return HashMap::new() };
    let mut out = HashMap::new();
    let mut seen = HashSet::new();
    let mut missing = Vec::new();
    for l in lines.into_iter().filter(|l| l.chars().any(|c| script(c).is_some())) {
        if !seen.insert(l) {
            continue;
        }
        match db.translation(l) {
            Some(t) => drop(out.insert(l.to_string(), t)),
            None => missing.push(l),
        }
    }
    if !online || missing.is_empty() {
        return out;
    }
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(12)).user_agent(USER_AGENT).build();
    let mut todo = batches(&missing);
    todo.reverse();
    while let Some(batch) = todo.pop() {
        // Offline or out of allowance: show what there is and try the rest another time.
        let Some(text) = ask(&agent, &batch.join("\n"), from) else { break };
        let mut parts: Vec<String> = text.split('\n').map(|p| p.trim().to_string()).collect();
        if batch.len() == 1 {
            parts = vec![parts.join(" ").trim().to_string()];
        } else if parts.len() != batch.len() {
            // Two lines came back as one. Smaller pieces keep each meaning next to its own line.
            let (a, b) = batch.split_at(batch.len() / 2);
            todo.extend([b.to_vec(), a.to_vec()]);
            continue;
        }
        for (line, meaning) in batch.into_iter().zip(parts).filter(|(_, m)| !m.is_empty()) {
            db.translation_put(line, &meaning);
            out.insert(line.to_string(), meaning);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_language() {
        assert_eq!(language(&["오늘은 날씨가 좋아요", "Oh yeah"]), Some("ko"));
        assert_eq!(language(&["今日は天気がいい"]), Some("ja"));
        assert_eq!(language(&["今天天气很好"]), Some("zh-CN"));
        assert_eq!(language(&["Сегодня хорошая погода"]), Some("ru"));
        assert_eq!(language(&["The weather is nice", "Qué buen día"]), None);
    }

    #[test]
    fn requests_stay_under_the_limit() {
        let long = "가".repeat(100); // 300 bytes
        let lines = vec![long.as_str(), long.as_str(), "나", "다"];
        let b = batches(&lines);
        assert_eq!(b.iter().map(Vec::len).collect::<Vec<_>>(), vec![1, 3]);
        assert!(b.iter().all(|x| x.join("\n").len() <= MAX_BYTES));
        let huge = "가".repeat(400);
        assert!(batches(&[huge.as_str()]).is_empty());
    }

    /// Asks the real service. Run with: cargo test translates_online -- --ignored
    #[test]
    #[ignore]
    fn translates_online_and_remembers() {
        let db = Db::memory();
        let lyrics = Lyrics { synced: None, plain: Some("오늘은 날씨가 좋아요\nOh yeah\n내일 다시 만나요".into()), source: String::new() };
        let first = get(&db, &lyrics, true);
        println!("{first:?}");
        assert_eq!(first.len(), 2);
        assert!(first["오늘은 날씨가 좋아요"].to_lowercase().contains("weather"));
        assert_eq!(get(&db, &lyrics, false), first, "the second time comes from the library, offline");
    }
}
