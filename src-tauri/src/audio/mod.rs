//! Audio engine: a decode thread fills a ring buffer that the output callback drains.
//! Track boundaries are recorded by sample index, so gapless transitions and the exact
//! playback position are known without stopping the stream.

pub mod eq;
pub mod output;
pub mod resample;
pub mod source;
pub mod spectrum;
mod stretch;

use crossbeam_channel::{bounded, unbounded, Receiver, RecvTimeoutError, Sender};
use output::Shared;
use parking_lot::Mutex;
use resample::Converter;
use source::Source;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use stretch::Stretcher;

#[derive(Debug, Clone)]
struct Boundary {
    start: u64,
    id: i64,
    path: PathBuf,
    offset: f64,
    /// Seconds of song per second of sound.
    speed: f64,
    /// Goes up with every song that starts, also when the same one plays again.
    serial: u64,
    /// This song followed the one before it by itself.
    followed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EndReason {
    /// Nothing more to play.
    Finished,
    /// Track `id` couldn't be opened.
    Failed { id: i64, error: String },
}

/// Supplies the track that should follow `after` (for gapless preloading).
pub type NextProvider = Arc<dyn Fn(i64) -> Option<(i64, PathBuf)> + Send + Sync>;

enum Ctl {
    Load { id: i64, path: PathBuf, start: f64 },
    Seek(f64),
    Stop,
    Speed(f64),
    /// The output now runs at this (rate, channels).
    Reconfigure(u32, usize),
}

struct Inner {
    boundaries: Mutex<VecDeque<Boundary>>,
    pushed: AtomicU64,
    ended: Mutex<Option<EndReason>>,
    format: Mutex<(u32, usize)>,
    speed: Mutex<f64>,
    /// Seconds of quiet between songs.
    gap: Mutex<f64>,
}

/// Below this, about -55 dB, counts as silence.
pub const SILENT: f32 = 0.0018;
/// Silence longer than this is part of the song.
const LONGEST_SILENCE: f64 = 20.0;

pub struct Engine {
    pub shared: Arc<Shared>,
    inner: Arc<Inner>,
    ctl: Sender<Ctl>,
    wake: Sender<output::Wake>,
    provider: Arc<Mutex<Option<NextProvider>>>,
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    pub track_id: Option<i64>,
    pub position: f64,
    pub ended: Option<EndReason>,
    pub serial: u64,
    pub followed: bool,
}

impl Engine {
    /// `output` is the name of the output to play through; `None` follows the system default.
    pub fn new(output: Option<String>) -> Self {
        let shared = Arc::new(Shared::default());
        let (producer, consumer) = rtrb::RingBuffer::<f32>::new(48000 * 2);
        let consumer = Arc::new(Mutex::new(consumer));
        let inner = Arc::new(Inner {
            boundaries: Mutex::new(VecDeque::new()),
            pushed: AtomicU64::new(0),
            ended: Mutex::new(None),
            format: Mutex::new((48000, 2)),
            speed: Mutex::new(1.0),
            gap: Mutex::new(0.3),
        });
        let (ctl, rx) = unbounded();
        let ctl_change = ctl.clone();
        let (fmt, wake) = output::start(
            shared.clone(),
            consumer,
            output,
            Box::new(move |rate, ch| {
                let _ = ctl_change.send(Ctl::Reconfigure(rate, ch));
            }),
        );
        *inner.format.lock() = fmt;
        let provider: Arc<Mutex<Option<NextProvider>>> = Arc::new(Mutex::new(None));
        let (s, i, p) = (shared.clone(), inner.clone(), provider.clone());
        std::thread::Builder::new()
            .name("decoder".into())
            .spawn(move || decode_loop(s, i, p, producer, rx))
            .expect("spawn decoder");
        Self { shared, inner, ctl, wake, provider }
    }

    pub fn set_provider(&self, p: NextProvider) {
        *self.provider.lock() = Some(p);
    }

    /// Moves playback to another output without losing the place in the song. On failure the
    /// previous output keeps playing.
    pub fn select_output(&self, output: Option<String>) -> Result<(), String> {
        let (tx, rx) = bounded(1);
        let _ = self.wake.send(output::Wake::Select(output, tx));
        rx.recv_timeout(Duration::from_secs(8)).map_err(|_| "the audio device is not responding".to_string())?
    }

    pub fn load(&self, id: i64, path: PathBuf, start: f64, play: bool) {
        self.shared.paused.store(!play, Ordering::Relaxed);
        let _ = self.ctl.send(Ctl::Load { id, path, start });
    }

    pub fn seek(&self, secs: f64) {
        let _ = self.ctl.send(Ctl::Seek(secs));
    }

    pub fn stop(&self) {
        self.shared.paused.store(true, Ordering::Relaxed);
        let _ = self.ctl.send(Ctl::Stop);
    }

    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.shared.paused.load(Ordering::Relaxed)
    }

    pub fn set_volume(&self, v: f32) {
        self.shared.volume.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    /// Plays louder than full volume, up to 3 times.
    pub fn set_boost(&self, v: f32) {
        let v = if v.is_finite() { v.clamp(1.0, 3.0) } else { 1.0 };
        self.shared.boost.store(v.to_bits(), Ordering::Relaxed);
    }

    pub fn boost(&self) -> f32 {
        f32::from_bits(self.shared.boost.load(Ordering::Relaxed))
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.shared.volume.load(Ordering::Relaxed))
    }

    /// Plays faster or slower at the same pitch. 1.0 leaves the sound untouched.
    pub fn set_speed(&self, speed: f64) {
        let _ = self.ctl.send(Ctl::Speed(speed.clamp(0.25, 2.0)));
    }

    /// Quiet between songs, in seconds. Silence the songs bring themselves counts towards it and is cut down to it.
    pub fn set_gap(&self, seconds: f64) {
        *self.inner.gap.lock() = if seconds.is_finite() { seconds.clamp(0.0, 5.0) } else { 0.3 };
    }

    pub fn sample_rate(&self) -> u32 {
        self.inner.format.lock().0
    }

    pub fn status(&self) -> Status {
        let consumed = self.shared.consumed.load(Ordering::Acquire);
        let (rate, ch) = *self.inner.format.lock();
        let per_sec = (rate as f64) * (ch as f64);
        let mut b = self.inner.boundaries.lock();
        // Drop boundaries that playback has fully moved past.
        while b.len() > 1 && b[1].start <= consumed {
            b.pop_front();
        }
        let (track_id, position) = match b.front() {
            Some(f) if f.start <= consumed => (Some(f.id), (f.offset + (consumed - f.start) as f64 / per_sec * f.speed).max(0.0)),
            Some(f) => (Some(f.id), f.offset.max(0.0)),
            None => (None, 0.0),
        };
        let (serial, followed) = b.front().map_or((0, false), |f| (f.serial, f.followed));
        drop(b);
        let pushed = self.inner.pushed.load(Ordering::Acquire);
        let ended = if consumed >= pushed { self.inner.ended.lock().clone() } else { None };
        Status { track_id, position, ended, serial, followed }
    }

    pub fn clear_ended(&self) {
        *self.inner.ended.lock() = None;
    }
}

struct Current {
    id: i64,
    source: Box<dyn Source>,
    conv: Converter,
    stretch: Option<Stretcher>,
}

fn open_current(id: i64, path: PathBuf, start: f64, fmt: (u32, usize), speed: f64) -> Result<Current, String> {
    let mut source = source::open(&path, fmt.0)?;
    if start > 0.25 {
        let _ = source.seek(start);
    }
    let conv = Converter::new(source.sample_rate(), source.channels(), fmt.0, fmt.1);
    let stretch = (speed != 1.0).then(|| Stretcher::new(fmt.0, fmt.1, speed));
    Ok(Current { id, source, conv, stretch })
}

struct Decoder {
    shared: Arc<Shared>,
    inner: Arc<Inner>,
    provider: Arc<Mutex<Option<NextProvider>>>,
    producer: rtrb::Producer<f32>,
    cur: Option<Current>,
    buf: Vec<f32>,
    raw: Vec<f32>,
    converted: Vec<f32>,
    /// Sound that just came out, before it is sorted into `buf` and `quiet`.
    fresh: Vec<f32>,
    /// Silence held back: it may turn out to be the end of the song.
    quiet: Vec<f32>,
    /// Still in the silence before a song that follows another.
    leading: bool,
    /// Seconds of the gap that the end of the last song already filled.
    filled: f64,
    serial: u64,
    /// The current source hit its end; hand over once `buf` is fully pushed.
    eof: bool,
}

impl Decoder {
    /// Asks the output callback to drop everything buffered and waits until it has.
    fn flush(&self) {
        self.shared.flush.store(true, Ordering::Release);
        let t = Instant::now();
        while self.shared.flush.load(Ordering::Acquire) && t.elapsed() < Duration::from_millis(300) {
            std::thread::sleep(Duration::from_millis(1));
        }
        // Whatever was pushed has now been played or dropped; keep counters aligned.
        self.shared.consumed.store(self.inner.pushed.load(Ordering::Acquire), Ordering::Release);
    }

    fn reset(&mut self) {
        self.flush();
        self.buf.clear();
        self.quiet.clear();
        self.leading = false;
        self.cur = None;
        self.eof = false;
        self.inner.boundaries.lock().clear();
        *self.inner.ended.lock() = None;
    }

    /// Plays from `start`. The same song at another place keeps its serial.
    fn restart(&mut self, id: i64, path: PathBuf, start: f64, again: bool) {
        let consumed = self.shared.consumed.load(Ordering::Acquire);
        let kept = {
            let b = self.inner.boundaries.lock();
            b.iter().rev().find(|x| x.start <= consumed).or(b.front()).filter(|_| again).map(|b| (b.serial, b.followed))
        };
        self.reset();
        let (serial, followed) = kept.unwrap_or_else(|| {
            self.serial += 1;
            (self.serial, false)
        });
        let fmt = *self.inner.format.lock();
        let speed = *self.inner.speed.lock();
        let pushed = self.inner.pushed.load(Ordering::Acquire);
        self.inner.boundaries.lock().push_back(Boundary { start: pushed, id, path: path.clone(), offset: start, speed, serial, followed });
        match open_current(id, path, start, fmt, speed) {
            Ok(c) => self.cur = Some(c),
            Err(error) => *self.inner.ended.lock() = Some(EndReason::Failed { id, error }),
        }
    }

    /// The boundary that is audible right now, with its current position.
    fn audible(&self) -> Option<(i64, PathBuf, f64)> {
        let consumed = self.shared.consumed.load(Ordering::Acquire);
        let (rate, ch) = *self.inner.format.lock();
        let b = self.inner.boundaries.lock();
        b.iter()
            .rev()
            .find(|x| x.start <= consumed)
            .or(b.front())
            .map(|x| (x.id, x.path.clone(), (x.offset + consumed.saturating_sub(x.start) as f64 / (rate as f64 * ch as f64) * x.speed).max(0.0)))
    }

    fn handle(&mut self, mut cmds: Vec<Ctl>) {
        // Only the last load/stop matters when the user clicks quickly.
        if let Some(i) = cmds.iter().rposition(|c| matches!(c, Ctl::Load { .. } | Ctl::Stop)) {
            for skipped in cmds.drain(..i) {
                match skipped {
                    Ctl::Reconfigure(rate, ch) => *self.inner.format.lock() = (rate, ch),
                    Ctl::Speed(speed) => *self.inner.speed.lock() = speed,
                    _ => {}
                }
            }
        }
        for c in cmds {
            match c {
                Ctl::Load { id, path, start } => self.restart(id, path, start, false),
                Ctl::Stop => self.reset(),
                Ctl::Seek(secs) => {
                    if let Some((id, path, _)) = self.audible() {
                        self.restart(id, path, secs, true);
                    }
                }
                Ctl::Speed(speed) => {
                    let at = self.audible();
                    *self.inner.speed.lock() = speed;
                    // Once the queue has run out there is nothing to continue.
                    let ended = self.inner.ended.lock().is_some();
                    if let (Some((id, path, pos)), false) = (at, ended) {
                        self.restart(id, path, pos, true);
                    }
                }
                Ctl::Reconfigure(rate, ch) => {
                    // Work out the position before the format changes: it counts samples.
                    let at = self.audible();
                    *self.inner.format.lock() = (rate, ch);
                    if let Some((id, path, pos)) = at {
                        self.restart(id, path, pos, true);
                    }
                }
            }
        }
    }

    fn hand_over(&mut self) {
        self.eof = false;
        let finished = match self.cur.take() {
            Some(c) => c.id,
            None => return,
        };
        let next = self.provider.lock().clone().and_then(|p| p(finished));
        match next {
            Some((id, path)) => {
                let fmt = *self.inner.format.lock();
                let speed = *self.inner.speed.lock();
                let start = self.inner.pushed.load(Ordering::Acquire);
                match open_current(id, path.clone(), 0.0, fmt, speed) {
                    Ok(n) => {
                        self.inner.boundaries.lock().push_back(Boundary { start, id, path, offset: 0.0, speed, serial: self.serial + 1, followed: true });
                        self.serial += 1;
                        self.leading = true;
                        self.cur = Some(n);
                    }
                    Err(error) => *self.inner.ended.lock() = Some(EndReason::Failed { id, error }),
                }
            }
            None => *self.inner.ended.lock() = Some(EndReason::Finished),
        }
    }

    /// Puts what was just decoded in line to play, and cuts the silence between two songs to the chosen gap.
    fn sort(&mut self) {
        let (rate, ch) = *self.inner.format.lock();
        let per_sec = rate as f64 * ch as f64;
        let frames = |secs: f64| (secs.max(0.0) * rate as f64).round() as usize * ch;
        let loud = |s: &f32| s.abs() > SILENT;
        let gap = *self.inner.gap.lock();
        if self.leading {
            let first = self.fresh.iter().position(loud).map(|i| i / ch * ch);
            let quiet_end = first.unwrap_or(self.fresh.len());
            self.quiet.extend(self.fresh.drain(..quiet_end));
            if first.is_none() && !self.eof && (self.quiet.len() as f64) < LONGEST_SILENCE * per_sec {
                return;
            }
            let room = frames(gap - self.filled);
            let kept = room.min(self.quiet.len());
            let (cut, wait) = (self.quiet.len() - kept, room - kept);
            self.buf.extend(std::iter::repeat(0.0).take(wait));
            self.buf.extend(self.quiet.drain(cut..));
            self.quiet.clear();
            if let Some(b) = self.inner.boundaries.lock().back_mut() {
                b.offset += (cut as f64 - wait as f64) / per_sec * b.speed;
            }
            self.leading = false;
        }
        if let Some(last) = self.fresh.iter().rposition(loud) {
            let end = (last / ch + 1) * ch;
            self.buf.append(&mut self.quiet);
            self.buf.extend(self.fresh.drain(..end.min(self.fresh.len())));
        }
        self.quiet.append(&mut self.fresh);
        if self.eof {
            let kept = frames(gap).min(self.quiet.len());
            self.filled = kept as f64 / per_sec;
            self.buf.extend(self.quiet.drain(..kept));
            self.quiet.clear();
        } else if self.quiet.len() as f64 > LONGEST_SILENCE * per_sec {
            self.buf.append(&mut self.quiet);
        }
    }

    fn run(mut self, rx: Receiver<Ctl>) {
        loop {
            let mut cmds = Vec::new();
            if self.cur.is_none() && self.buf.is_empty() && !self.eof {
                match rx.recv() {
                    Ok(c) => cmds.push(c),
                    Err(_) => return,
                }
            }
            cmds.extend(rx.try_iter());
            if !cmds.is_empty() {
                self.handle(cmds);
            }

            if !self.buf.is_empty() {
                let n = self.producer.slots().min(self.buf.len());
                if n == 0 {
                    match rx.recv_timeout(Duration::from_millis(8)) {
                        Ok(c) => {
                            let mut v = vec![c];
                            v.extend(rx.try_iter());
                            self.handle(v);
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    continue;
                }
                if let Ok(chunk) = self.producer.write_chunk_uninit(n) {
                    let written = chunk.fill_from_iter(self.buf.drain(..n));
                    self.inner.pushed.fetch_add(written as u64, Ordering::AcqRel);
                }
                continue;
            }

            if self.eof {
                self.hand_over();
                continue;
            }

            let Some(c) = self.cur.as_mut() else { continue };
            self.raw.clear();
            let out = if c.stretch.is_some() { &mut self.converted } else { &mut self.fresh };
            match c.source.read(&mut self.raw) {
                Ok(true) => c.conv.push(&self.raw, out),
                Ok(false) | Err(_) => {
                    c.conv.flush(out);
                    self.eof = true;
                }
            }
            if let Some(s) = c.stretch.as_mut() {
                s.push(&self.converted, &mut self.fresh);
                self.converted.clear();
                if self.eof {
                    s.flush(&mut self.fresh);
                }
            }
            self.sort();
        }
    }
}

fn decode_loop(
    shared: Arc<Shared>,
    inner: Arc<Inner>,
    provider: Arc<Mutex<Option<NextProvider>>>,
    producer: rtrb::Producer<f32>,
    rx: Receiver<Ctl>,
) {
    Decoder {
        shared,
        inner,
        provider,
        producer,
        cur: None,
        buf: Vec::with_capacity(16384),
        raw: Vec::with_capacity(16384),
        converted: Vec::new(),
        fresh: Vec::new(),
        quiet: Vec::new(),
        leading: false,
        filled: 0.0,
        serial: 0,
        eof: false,
    }
    .run(rx);
}

#[cfg(test)]
mod device_tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn lib() -> PathBuf {
        PathBuf::from(std::env::var("CRATE_TEST_MUSIC").expect("set CRATE_TEST_MUSIC"))
    }

    fn wait_for(engine: &Engine, secs: f64, mut f: impl FnMut(&Status) -> bool) -> Status {
        let t0 = Instant::now();
        loop {
            let s = engine.status();
            if f(&s) || t0.elapsed().as_secs_f64() > secs {
                return s;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Plays real files through the default output device. Run with:
    /// CRATE_TEST_MUSIC=<dir> cargo test device_smoke -- --ignored --nocapture
    #[test]
    #[ignore]
    fn device_smoke() {
        let dir = lib().join("Lumen Fields").join("Night Drive (2023)");
        let a = dir.join("01 - Neon Avenue.flac");
        let b = dir.join("03 - Afterglow.mp3");
        let engine = Engine::new(None);
        let b2 = b.clone();
        engine.set_provider(Arc::new(move |id| if id == 1 { Some((2, b2.clone())) } else { None }));
        engine.set_volume(0.15);

        // Start 17 s into a 20 s track so the gapless hand-off happens quickly.
        engine.load(1, a, 17.0, true);
        let s = wait_for(&engine, 3.0, |s| s.track_id == Some(1) && s.position > 17.3);
        println!("flac: {:?} rate={}", s, engine.sample_rate());
        assert_eq!(s.track_id, Some(1));
        assert!(s.position > 17.3, "position did not advance: {}", s.position);

        let s = wait_for(&engine, 6.0, |s| s.track_id == Some(2));
        println!("after hand-off: {:?}", s);
        assert_eq!(s.track_id, Some(2), "gapless hand-off to mp3 did not happen");
        assert!(s.position < 2.0);

        engine.seek(10.0);
        let s = wait_for(&engine, 2.0, |s| s.position >= 10.2);
        println!("after seek: {:?}", s);
        assert!(s.position >= 10.0 && s.position < 12.0, "seek landed at {}", s.position);

        engine.set_paused(true);
        std::thread::sleep(Duration::from_millis(300));
        let p1 = engine.status().position;
        std::thread::sleep(Duration::from_millis(500));
        let p2 = engine.status().position;
        println!("paused: {p1} -> {p2}");
        assert!((p2 - p1).abs() < 0.05, "position moved while paused");
        engine.set_paused(false);

        // Opus via FFmpeg and a 96 kHz 24-bit WAV through the resampler.
        for (id, f) in [(10, "Loose/Velvet Static - Paper Moons.opus"), (11, "Loose/Coral Static - High Tide.wav")] {
            engine.load(id, lib().join(f), 0.0, true);
            let s = wait_for(&engine, 4.0, |s| s.track_id == Some(id) && s.position > 0.5);
            println!("{f}: {:?}", s);
            assert_eq!(s.track_id, Some(id));
            assert!(s.position > 0.5, "{f} did not play");
            assert!(s.ended.is_none(), "{f} failed: {:?}", s.ended);
        }
        engine.stop();
    }

    /// Plays through every connected output in turn and back to the default. Run with:
    /// CRATE_TEST_MUSIC=<dir> cargo test output_switching -- --ignored --nocapture
    #[test]
    #[ignore]
    fn output_switching() {
        let file = lib().join("Lumen Fields").join("Night Drive (2023)").join("01 - Neon Avenue.flac");
        let engine = Engine::new(Some("Not a real device".into()));
        engine.set_volume(0.0);
        let default = output::default_name();
        assert_eq!(*engine.shared.output.lock(), default, "a missing output should fall back to the default");
        engine.load(1, file, 0.0, true);
        wait_for(&engine, 3.0, |s| s.position > 0.5);

        assert!(engine.select_output(Some("Not a real device".into())).is_err());
        assert_eq!(*engine.shared.output.lock(), default, "a failed switch should keep the old output");

        for name in output::output_names() {
            let before = engine.status().position;
            let result = engine.select_output(Some(name.clone()));
            std::thread::sleep(Duration::from_millis(900));
            let s = engine.status();
            println!("{name}: {result:?} rate={} {before:.2} -> {:.2}", engine.sample_rate(), s.position);
            if result.is_ok() {
                assert_eq!(engine.shared.output.lock().as_deref(), Some(name.as_str()));
                assert!(s.position > before && s.position < before + 2.5, "lost its place on {name}");
            }
        }
        engine.select_output(None).unwrap();
        assert_eq!(*engine.shared.output.lock(), default);
        engine.stop();
    }

    /// Silent check on the real output: the song moves along at the chosen speed and keeps its place.
    #[test]
    #[ignore]
    fn speed_changes() {
        let file = lib().join("Lumen Fields").join("Night Drive (2023)").join("01 - Neon Avenue.flac");
        let engine = Engine::new(None);
        engine.set_volume(0.0);
        engine.set_boost(9.0);
        assert_eq!(engine.boost(), 3.0);
        engine.load(1, file, 0.0, true);
        wait_for(&engine, 3.0, |s| s.position > 0.3);
        for speed in [1.5, 0.25, 2.0, 1.0] {
            let before = engine.status().position;
            engine.set_speed(speed);
            std::thread::sleep(Duration::from_millis(700));
            let (a, t) = (engine.status().position, Instant::now());
            assert!(a > before - 0.2 && a < before + 2.0, "lost its place at {speed}x: {before} -> {a}");
            std::thread::sleep(Duration::from_millis(1500));
            let real = (engine.status().position - a) / t.elapsed().as_secs_f64();
            println!("{speed}x plays at {real:.2}x");
            assert!((real - speed).abs() < 0.12, "{speed}x plays at {real}x");
        }
        engine.stop();
    }

    /// Silent check on the real output: the same song with 1 s of quiet at both ends, played twice
    /// in a row, with the chosen gap between.
    #[test]
    #[ignore]
    fn gap_between_songs() {
        let (rate, path) = (44100usize, std::env::temp_dir().join("crate-gap.wav"));
        let mut pcm: Vec<u8> = Vec::new();
        for i in 0..rate * 4 {
            let on = (rate..rate * 3).contains(&i);
            let v = if on { ((i as f32 * 0.05).sin() * 9000.0) as i16 } else { 0 };
            pcm.extend(v.to_le_bytes());
        }
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        wav[4..8].copy_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
        wav.extend((rate as u32).to_le_bytes());
        wav.extend((rate as u32 * 2).to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend((pcm.len() as u32).to_le_bytes());
        wav.extend(pcm);
        std::fs::write(&path, wav).unwrap();

        let engine = Engine::new(None);
        engine.set_volume(0.0);
        let p = path.clone();
        engine.set_provider(Arc::new(move |_| Some((1, p.clone()))));
        for gap in [0.0, 0.5, 2.5] {
            engine.set_gap(gap);
            engine.load(1, path.clone(), 0.0, true);
            std::thread::sleep(Duration::from_millis(300));
            let first = engine.status();
            // From 2.5 s into the song (0.5 s of sound left) to 1.25 s into the next time.
            wait_for(&engine, 6.0, |s| s.position >= 2.5);
            let t = Instant::now();
            let s = wait_for(&engine, 9.0, |s| s.serial == first.serial + 1 && s.position >= 1.25);
            assert!(s.followed && !first.followed, "the same song again counts as a new start");
            let took = t.elapsed().as_secs_f64() - 0.75;
            println!("gap {gap}: heard {took:.2} s of quiet");
            assert!((took - gap).abs() < 0.2, "gap {gap} took {took}");
        }
        engine.stop();
        let _ = std::fs::remove_file(path);
    }
}
