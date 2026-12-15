//! Glue between the queue, the audio engine, the library and the UI/OS.

use crate::audio::{EndReason, Engine};
use crate::library::Library;
use crate::media::MediaMsg;
use crate::queue::{Place, Queue, Repeat, Upcoming};
use crate::suggest;
use crossbeam_channel::Sender;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub track_id: Option<i64>,
    pub position: f64,
    pub duration: f64,
    pub playing: bool,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// How many more times this song repeats, if you chose a number.
    pub repeat_left: Option<u32>,
    pub speed: f64,
    pub boost: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueView {
    pub current: Option<i64>,
    pub context_name: String,
    pub upcoming: Vec<Upcoming>,
}

#[derive(Serialize, Deserialize)]
struct Session {
    queue: Queue,
    position: f64,
    volume: f32,
}

pub struct Player {
    pub engine: Engine,
    pub queue: Arc<Mutex<Queue>>,
    lib: Arc<Library>,
    app: AppHandle,
    pub media: Mutex<Option<Sender<MediaMsg>>>,
    finished: AtomicBool,
    duration: Mutex<f64>,
    speed: Mutex<f64>,
    heard: Mutex<Heard>,
}

/// The song that is playing and how much of it you have heard.
#[derive(Default)]
struct Heard {
    id: Option<i64>,
    seconds: f64,
    /// You pressed Next or picked something else from the queue.
    skipped: bool,
}

/// Seconds of quiet between songs when you have not chosen.
const GAP: f64 = 0.3;

impl Player {
    pub fn new(lib: Arc<Library>, app: AppHandle) -> Arc<Self> {
        let engine = Engine::new(lib.db.setting("output_device").filter(|v| !v.is_empty()));
        let queue = Arc::new(Mutex::new(Queue::default()));
        let (q, l) = (queue.clone(), lib.clone());
        engine.set_provider(Arc::new(move |after| {
            // What follows `after`? Simulate on a copy in case `after` isn't audible yet.
            let mut copy = q.lock().clone();
            if copy.current != Some(after) {
                copy.on_started(after);
            }
            let id = copy.peek_next()?;
            Some((id, l.db.track_path(id)?))
        }));
        let p = Arc::new(Self {
            engine,
            queue,
            lib,
            app,
            media: Mutex::new(None),
            finished: AtomicBool::new(false),
            duration: Mutex::new(0.0),
            speed: Mutex::new(1.0),
            heard: Mutex::new(Heard::default()),
        });
        let weak = Arc::downgrade(&p);
        std::thread::Builder::new()
            .name("player-poll".into())
            .spawn(move || poll_loop(weak))
            .expect("spawn poller");
        p
    }

    fn load(&self, id: i64, start: f64, play: bool) {
        self.finished.store(false, Ordering::Relaxed);
        match self.lib.db.track_path(id) {
            Some(path) => self.engine.load(id, path, start, play),
            None => {
                let _ = self.app.emit("player-error", "That song is no longer in your library.");
            }
        }
        self.emit_queue();
    }

    pub fn play_tracks(&self, ids: Vec<i64>, start: usize, name: String) {
        if ids.is_empty() {
            return;
        }
        let cur = {
            let mut q = self.queue.lock();
            q.set_context(ids, start, name);
            q.current
        };
        self.keep_going();
        if let Some(id) = cur {
            self.load(id, 0.0, true);
        }
    }

    pub fn toggle(&self) {
        if self.finished.load(Ordering::Relaxed) || self.engine.status().track_id.is_none() {
            let id = {
                let mut q = self.queue.lock();
                if self.finished.load(Ordering::Relaxed) {
                    q.restart()
                } else {
                    q.current
                }
            };
            if let Some(id) = id {
                self.load(id, 0.0, true);
            }
            return;
        }
        self.engine.set_paused(!self.engine.is_paused());
        self.emit_state();
    }

    pub fn set_playing(&self, playing: bool) {
        if playing && self.engine.is_paused() {
            self.toggle();
        } else if !playing {
            self.engine.set_paused(true);
            self.emit_state();
        }
    }

    fn on(&self, key: &str) -> bool {
        self.lib.db.setting(key).map_or(true, |v| v != "0")
    }

    /// Choosing another song starts it, also when the music was paused, unless Settings says otherwise.
    fn carries_on(&self) -> bool {
        !self.engine.is_paused() || self.on("skip_plays")
    }

    /// When a list is about to run out and nothing repeats, songs you are likely to enjoy follow it.
    fn keep_going(&self) {
        let (around, context, current) = {
            let mut q = self.queue.lock();
            if !self.on("keep_going") {
                q.stop_going();
                return;
            }
            let Some(current) = q.current.filter(|_| q.running_out()) else { return };
            (q.around(), q.context.iter().copied().collect::<HashSet<_>>(), current)
        };
        let Ok(all) = self.lib.db.all_tracks() else { return };
        let taste = suggest::taste(&all, &self.lib.db.habits());
        let like = all.iter().find(|t| t.id == current);
        let not: HashSet<i64> = around.union(&context).copied().collect();
        let mut found = suggest::picks(&all, &taste, &not, like, 10);
        if found.len() < 5 {
            let not = around.iter().chain(&found).copied().collect();
            found.extend(suggest::picks(&all, &taste, &not, like, 10 - found.len()));
        }
        let mut q = self.queue.lock();
        if q.running_out() {
            q.keep_going(&found);
        }
    }

    pub fn next(&self) {
        let play = self.carries_on();
        self.heard.lock().skipped = true;
        let id = self.queue.lock().advance(true);
        if let Some(id) = id {
            self.keep_going();
            self.load(id, 0.0, play);
        }
    }

    pub fn previous(&self) {
        if self.engine.status().position > 3.0 {
            self.seek(0.0);
            return;
        }
        let id = self.queue.lock().previous();
        if let Some(id) = id {
            let play = self.carries_on() || self.finished.load(Ordering::Relaxed);
            self.load(id, 0.0, play);
        }
    }

    pub fn seek(&self, secs: f64) {
        if self.finished.load(Ordering::Relaxed) {
            if let Some(id) = self.queue.lock().current {
                self.load(id, secs, false);
            }
            return;
        }
        self.engine.seek(secs.max(0.0));
    }

    pub fn set_shuffle(&self, on: bool) {
        self.queue.lock().set_shuffle(on);
        self.keep_going();
        self.emit_queue();
        self.emit_state();
    }

    pub fn set_repeat(&self, r: Repeat, times: Option<u32>) {
        self.queue.lock().set_repeat(r, times);
        self.keep_going();
        self.emit_queue();
        self.emit_state();
    }

    pub fn add(&self, ids: &[i64], place: Place) {
        self.queue.lock().enqueue(ids, place);
        for id in ids {
            self.lib.db.learn(*id, "added", 1.0);
        }
        self.emit_queue();
    }

    pub fn shift(&self, from: usize, to: usize) {
        self.queue.lock().shift(from, to);
        self.emit_queue();
    }

    pub fn prioritize(&self, index: usize, top: bool) {
        self.queue.lock().prioritize(index, top);
        self.emit_queue();
    }

    /// Takes deleted songs out of the queue, and moves on if one of them is playing.
    pub fn forget(&self, ids: &HashSet<i64>) {
        let play = !self.engine.is_paused();
        let now = self.queue.lock().forget(ids);
        if now {
            match self.queue.lock().advance(true).filter(|id| !ids.contains(id)) {
                Some(id) => self.load(id, 0.0, play),
                None => {
                    self.queue.lock().current = None;
                    self.engine.stop();
                    *self.duration.lock() = 0.0;
                }
            }
        }
        self.keep_going();
        self.emit_queue();
        self.emit_state();
    }

    /// A choice in Settings that changes how songs follow each other.
    pub fn apply_setting(&self, key: &str) {
        match key {
            "gap" => self.engine.set_gap(self.lib.db.setting("gap").and_then(|v| v.parse().ok()).unwrap_or(GAP)),
            "keep_going" => {
                self.keep_going();
                self.emit_queue();
            }
            _ => {}
        }
    }

    pub fn jump(&self, index: usize) {
        let id = self.queue.lock().jump(index);
        if let Some(id) = id {
            self.heard.lock().skipped = true;
            self.keep_going();
            self.load(id, 0.0, true);
        }
    }

    pub fn remove_upcoming(&self, index: usize) {
        self.queue.lock().remove_upcoming(index);
        self.keep_going();
        self.emit_queue();
    }

    pub fn queue_view(&self) -> QueueView {
        let q = self.queue.lock();
        QueueView { current: q.current, context_name: q.context_name.clone(), upcoming: q.upcoming(200) }
    }

    pub fn state(&self) -> PlayerState {
        let s = self.engine.status();
        let q = self.queue.lock();
        PlayerState {
            track_id: s.track_id.or(q.current),
            position: s.position,
            duration: *self.duration.lock(),
            playing: !self.engine.is_paused() && s.track_id.is_some() && !self.finished.load(Ordering::Relaxed),
            volume: self.engine.volume(),
            muted: self.engine.shared.muted.load(Ordering::Relaxed),
            shuffle: q.shuffle,
            repeat: q.repeat,
            repeat_left: q.left,
            speed: *self.speed.lock(),
            boost: self.engine.boost(),
        }
    }

    pub fn set_boost(&self, boost: f32) {
        self.engine.set_boost(boost);
        self.lib.db.set_setting("boost", &self.engine.boost().to_string());
        self.emit_state();
    }

    pub fn set_speed(&self, speed: f64) {
        let speed = if speed.is_finite() { speed.clamp(0.25, 2.0) } else { 1.0 };
        *self.speed.lock() = speed;
        self.engine.set_speed(speed);
        self.lib.db.set_setting("speed", &speed.to_string());
        self.emit_state();
    }

    pub fn emit_state(&self) {
        let st = self.state();
        if let Some(tx) = self.media.lock().as_ref() {
            let _ = tx.send(MediaMsg::Playback { playing: st.playing, position: st.position });
        }
        let _ = self.app.emit("player-state", st);
    }

    pub fn emit_queue(&self) {
        let _ = self.app.emit("queue-changed", self.queue_view());
    }

    /// Notes how the last song went. Skipping it early counts against it.
    fn learn(&self, next: i64, followed: bool) {
        let last = std::mem::replace(&mut *self.heard.lock(), Heard { id: Some(next), ..Default::default() });
        let Some(id) = last.id.filter(|_| last.seconds > 2.0) else { return };
        let length = *self.duration.lock();
        self.lib.db.learn(id, "seconds", last.seconds.round());
        if followed || last.seconds > length * 0.8 {
            self.lib.db.learn(id, "finished", 1.0);
            if followed && id == next {
                self.lib.db.learn(id, "repeats", 1.0);
            }
        } else if last.skipped && last.seconds < (length * 0.3).min(30.0) {
            self.lib.db.learn(id, "skipped", 1.0);
        }
    }

    /// `followed`: the song before it ended by itself.
    fn on_track_changed(&self, id: i64, followed: bool) {
        self.learn(id, followed);
        {
            let mut q = self.queue.lock();
            if followed || q.current != Some(id) {
                q.on_started(id);
            }
        }
        self.keep_going();
        if !self.engine.is_paused() {
            let _ = self.lib.db.record_play(id);
        }
        if let Ok(Some(t)) = self.lib.db.track(id) {
            *self.duration.lock() = t.duration;
            if let Some(tx) = self.media.lock().as_ref() {
                let cover = t.art.as_ref().map(|h| self.lib.art.path(h, false));
                let _ = tx.send(MediaMsg::Meta {
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    album: t.album.clone(),
                    cover,
                    duration: t.duration,
                });
            }
        }
        let _ = self.app.emit("track-changed", id);
        self.emit_queue();
        self.save_session();
    }

    pub fn save_session(&self) {
        let s = Session { queue: self.queue.lock().clone(), position: self.engine.status().position, volume: self.engine.volume() };
        if let Ok(json) = serde_json::to_string(&s) {
            self.lib.db.set_setting("session", &json);
        }
    }

    pub fn restore_session(&self) {
        self.apply_setting("gap");
        let Some(json) = self.lib.db.setting("session") else { return };
        let Ok(s) = serde_json::from_str::<Session>(&json) else { return };
        self.engine.set_volume(s.volume);
        if let Some(speed) = self.lib.db.setting("speed").and_then(|v| v.parse().ok()) {
            *self.speed.lock() = speed;
            self.engine.set_speed(speed);
        }
        if let Some(boost) = self.lib.db.setting("boost").and_then(|v| v.parse().ok()) {
            self.engine.set_boost(boost);
        }
        let cur = s.queue.current;
        {
            let mut q = self.queue.lock();
            *q = s.queue;
            q.repair();
        }
        if let Some(id) = cur {
            if let Ok(Some(t)) = self.lib.db.track(id) {
                *self.duration.lock() = t.duration;
                self.load(id, s.position, false);
            }
        }
    }
}

fn poll_loop(weak: std::sync::Weak<Player>) {
    let mut last_track: (Option<i64>, u64) = (None, 0);
    let mut last_tick = Instant::now();
    let mut last_emit = Instant::now();
    let mut last_save = Instant::now();
    let mut failures = 0u32;
    loop {
        std::thread::sleep(Duration::from_millis(100));
        let Some(p) = weak.upgrade() else { return };
        let st = p.engine.status();
        let tick = last_tick.elapsed().as_secs_f64().min(1.0);
        last_tick = Instant::now();
        if !p.engine.is_paused() && st.ended.is_none() {
            p.heard.lock().seconds += tick;
        }
        if (st.track_id, st.serial) != last_track {
            last_track = (st.track_id, st.serial);
            if let Some(id) = st.track_id {
                p.on_track_changed(id, st.followed);
            }
            p.emit_state();
        }
        if let Some(end) = st.ended {
            p.engine.clear_ended();
            match end {
                EndReason::Finished => {
                    failures = 0;
                    p.engine.set_paused(true);
                    p.finished.store(true, Ordering::Relaxed);
                    if let Some(id) = st.track_id {
                        p.learn(id, true);
                        p.heard.lock().id = None;
                    }
                    if let Some(tx) = p.media.lock().as_ref() {
                        let _ = tx.send(MediaMsg::Stopped);
                    }
                    p.emit_state();
                }
                EndReason::Failed { id, error } => {
                    failures += 1;
                    let title = p.lib.db.track(id).ok().flatten().map(|t| t.title).unwrap_or_default();
                    let _ = p.app.emit("player-error", format!("Couldn't play “{title}”. {error}"));
                    let next = {
                        let mut q = p.queue.lock();
                        if q.current != Some(id) {
                            q.on_started(id);
                        }
                        if failures < 8 {
                            q.advance(true).filter(|n| *n != id)
                        } else {
                            None
                        }
                    };
                    match next {
                        Some(n) => p.load(n, 0.0, true),
                        None => {
                            failures = 0;
                            p.engine.set_paused(true);
                            p.finished.store(true, Ordering::Relaxed);
                            p.emit_state();
                        }
                    }
                }
            }
        }
        if !p.engine.is_paused() && last_emit.elapsed() >= Duration::from_millis(250) {
            last_emit = Instant::now();
            p.emit_state();
        }
        if !p.engine.is_paused() && last_save.elapsed() >= Duration::from_secs(10) {
            last_save = Instant::now();
            p.save_session();
        }
    }
}
