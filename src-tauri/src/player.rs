//! Glue between the queue, the audio engine, the library and the UI/OS.

use crate::audio::{EndReason, Engine};
use crate::library::Library;
use crate::media::MediaMsg;
use crate::queue::{Queue, Repeat, Upcoming};
use crossbeam_channel::Sender;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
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
}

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

    pub fn next(&self) {
        let id = self.queue.lock().advance(true);
        match id {
            Some(id) => self.load(id, 0.0, true),
            None => {
                let first = self.queue.lock().restart();
                if let Some(id) = first {
                    self.load(id, 0.0, false);
                }
            }
        }
    }

    pub fn previous(&self) {
        if self.engine.status().position > 3.0 {
            self.seek(0.0);
            return;
        }
        let id = self.queue.lock().previous();
        if let Some(id) = id {
            let playing = !self.engine.is_paused();
            self.load(id, 0.0, playing || self.finished.load(Ordering::Relaxed));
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
        self.emit_queue();
        self.emit_state();
    }

    pub fn set_repeat(&self, r: Repeat) {
        self.queue.lock().repeat = r;
        self.emit_queue();
        self.emit_state();
    }

    pub fn add(&self, ids: &[i64], next: bool) {
        {
            let mut q = self.queue.lock();
            if next {
                q.play_next(ids)
            } else {
                q.add(ids)
            }
        }
        self.emit_queue();
    }

    pub fn jump(&self, index: usize) {
        let id = self.queue.lock().jump(index);
        if let Some(id) = id {
            self.load(id, 0.0, true);
        }
    }

    pub fn remove_upcoming(&self, index: usize) {
        self.queue.lock().remove_upcoming(index);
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
        let speed = if speed.is_finite() { speed.clamp(0.5, 2.0) } else { 1.0 };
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

    fn on_track_changed(&self, id: i64) {
        {
            let mut q = self.queue.lock();
            if q.current != Some(id) {
                q.on_started(id);
            }
        }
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
        *self.queue.lock() = s.queue;
        if let Some(id) = cur {
            if let Ok(Some(t)) = self.lib.db.track(id) {
                *self.duration.lock() = t.duration;
                self.load(id, s.position, false);
            }
        }
    }
}

fn poll_loop(weak: std::sync::Weak<Player>) {
    let mut last_track: Option<i64> = None;
    let mut last_emit = Instant::now();
    let mut last_save = Instant::now();
    let mut failures = 0u32;
    loop {
        std::thread::sleep(Duration::from_millis(100));
        let Some(p) = weak.upgrade() else { return };
        let st = p.engine.status();
        if st.track_id != last_track {
            last_track = st.track_id;
            if let Some(id) = st.track_id {
                p.on_track_changed(id);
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
