//! Output device: a cpal stream fed from a lock-free ring buffer. The callback applies
//! pause fades, volume, EQ and feeds the visualizer. Switches device on request, follows the
//! system default, and falls back to it if the chosen device goes away.

use super::eq::{EqParams, EqProcessor};
use super::spectrum::Analysis;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use crossbeam_channel::{bounded, unbounded, Receiver, RecvTimeoutError, Sender};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct Shared {
    pub paused: AtomicBool,
    pub volume: AtomicU32,
    pub muted: AtomicBool,
    /// Samples (not frames) taken from the ring, including flushed ones.
    pub consumed: AtomicU64,
    pub flush: AtomicBool,
    pub eq: EqParams,
    pub analysis: Analysis,
    pub rate: AtomicU32,
    pub channels: AtomicU32,
    /// Name of the output that is playing right now.
    pub output: Mutex<Option<String>>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            paused: AtomicBool::new(true),
            volume: AtomicU32::new(0.8f32.to_bits()),
            muted: AtomicBool::new(false),
            consumed: AtomicU64::new(0),
            flush: AtomicBool::new(false),
            eq: EqParams::default(),
            analysis: Analysis::default(),
            rate: AtomicU32::new(48000),
            channels: AtomicU32::new(2),
            output: Mutex::new(None),
        }
    }
}

pub type Consumer = Arc<Mutex<rtrb::Consumer<f32>>>;

struct CallbackState {
    gain: f32,
    vol: f32,
    eq: EqProcessor,
    scratch: Vec<f32>,
}

fn fill(shared: &Shared, consumer: &Consumer, st: &mut CallbackState, out: &mut [f32], channels: usize, rate: u32) {
    let Some(mut cons) = consumer.try_lock() else {
        out.fill(0.0);
        return;
    };
    if shared.flush.load(Ordering::Acquire) {
        let n = cons.slots();
        if let Ok(chunk) = cons.read_chunk(n) {
            chunk.commit_all();
        }
        shared.consumed.fetch_add(n as u64, Ordering::AcqRel);
        shared.analysis.clear();
        shared.flush.store(false, Ordering::Release);
    }
    let target = if shared.paused.load(Ordering::Relaxed) { 0.0 } else { 1.0 };
    if target == 0.0 && st.gain <= 0.0 {
        out.fill(0.0);
        return;
    }
    // Fade over ~12 ms to avoid clicks on pause/resume.
    let step = 1.0 / (rate as f32 * 0.012);
    let want_vol = if shared.muted.load(Ordering::Relaxed) {
        0.0
    } else {
        let v = f32::from_bits(shared.volume.load(Ordering::Relaxed));
        v * v
    };
    let frames = out.len() / channels;
    let avail = cons.slots().min(out.len()) / channels * channels;
    let mut taken = 0usize;
    if avail > 0 {
        if let Ok(chunk) = cons.read_chunk(avail) {
            let (a, b) = chunk.as_slices();
            out[..a.len()].copy_from_slice(a);
            out[a.len()..a.len() + b.len()].copy_from_slice(b);
            chunk.commit_all();
            taken = avail;
        }
    }
    out[taken..].fill(0.0);
    shared.consumed.fetch_add(taken as u64, Ordering::AcqRel);
    drop(cons);

    st.eq.process(out, &shared.eq);
    for f in 0..frames {
        st.gain = if st.gain < target { (st.gain + step).min(1.0) } else { (st.gain - step).max(0.0) };
        st.vol += (want_vol - st.vol) * 0.002;
        let g = st.gain * st.vol;
        for c in 0..channels {
            out[f * channels + c] *= g;
        }
    }
    shared.analysis.push(out, channels);
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared: Arc<Shared>,
    consumer: Consumer,
    wake: Sender<Wake>,
    stream_id: u64,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let rate = config.sample_rate.0;
    let mut st = CallbackState {
        gain: 0.0,
        vol: { let v = f32::from_bits(shared.volume.load(Ordering::Relaxed)); v * v },
        eq: EqProcessor::new(rate, channels),
        scratch: Vec::new(),
    };
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                if st.scratch.len() != data.len() {
                    st.scratch.resize(data.len(), 0.0);
                }
                let mut scratch = std::mem::take(&mut st.scratch);
                fill(&shared, &consumer, &mut st, &mut scratch, channels, rate);
                for (d, s) in data.iter_mut().zip(scratch.iter()) {
                    *d = T::from_sample(*s);
                }
                st.scratch = scratch;
            },
            move |e| {
                log::warn!("audio stream error: {e}");
                let _ = wake.send(Wake::Broken(stream_id));
            },
            None,
        )
        .map_err(|e| e.to_string())
}

/// Every connected output with a unique label. Identical devices get " (2)", " (3)"...
fn outputs() -> Vec<(String, cpal::Device)> {
    let Ok(devices) = cpal::default_host().devices() else { return Vec::new() };
    let mut found: Vec<(String, cpal::Device)> = Vec::new();
    for d in devices.filter(|d| d.default_output_config().is_ok()) {
        let Ok(name) = d.name() else { continue };
        let label = unique_label(&name, found.iter().map(|(n, _)| n.as_str()));
        found.push((label, d));
    }
    found
}

fn unique_label<'a>(name: &str, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    let mut label = name.to_string();
    let mut n = 2;
    while taken.clone().any(|t| t == label) {
        label = format!("{name} ({n})");
        n += 1;
    }
    label
}

pub fn output_names() -> Vec<String> {
    outputs().into_iter().map(|(name, _)| name).collect()
}

/// The output Windows uses by default right now.
pub fn default_name() -> Option<String> {
    cpal::default_host().default_output_device()?.name().ok()
}

struct Opened {
    /// Keeps the sound going; dropping it stops this output.
    _stream: cpal::Stream,
    name: String,
    format: (u32, usize),
}

/// Opens the output called `wanted`, or the system default for `None`.
fn open_stream(wanted: Option<&str>, shared: &Arc<Shared>, consumer: &Consumer, wake: &Sender<Wake>, stream_id: u64) -> Result<Opened, String> {
    let (name, device) = match wanted {
        Some(w) => outputs().into_iter().find(|(n, _)| n == w).ok_or_else(|| format!("{w} is not connected"))?,
        None => {
            let d = cpal::default_host().default_output_device().ok_or("no output device")?;
            (d.name().unwrap_or_default(), d)
        }
    };
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let fmt = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let (s, c, w) = (shared.clone(), consumer.clone(), wake.clone());
    let stream = match fmt {
        SampleFormat::F32 => build::<f32>(&device, &config, s, c, w, stream_id),
        SampleFormat::I16 => build::<i16>(&device, &config, s, c, w, stream_id),
        SampleFormat::U16 => build::<u16>(&device, &config, s, c, w, stream_id),
        SampleFormat::I32 => build::<i32>(&device, &config, s, c, w, stream_id),
        SampleFormat::F64 => build::<f64>(&device, &config, s, c, w, stream_id),
        other => Err(format!("unsupported sample format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Opened { _stream: stream, name, format: (config.sample_rate.0, config.channels as usize) })
}

/// Wakes the output thread.
pub enum Wake {
    /// The stream with this id broke (unplugged, driver reset...).
    Broken(u64),
    /// Switch to this output (`None` follows the system default) and report how it went.
    Select(Option<String>, Sender<Result<(), String>>),
}

/// Starts the output thread on `wanted`. Returns the initial (rate, channels) and the sender
/// that controls it. `on_change` is called with the new (rate, channels) when they change.
pub fn start(
    shared: Arc<Shared>,
    consumer: Consumer,
    wanted: Option<String>,
    on_change: Box<dyn Fn(u32, usize) + Send>,
) -> ((u32, usize), Sender<Wake>) {
    let (init_tx, init_rx) = bounded(1);
    let (wake, wake_rx) = unbounded();
    let control = wake.clone();
    std::thread::Builder::new()
        .name("audio-out".into())
        .spawn(move || output_loop(shared, consumer, wanted, on_change, init_tx, wake, wake_rx))
        .expect("spawn audio output");
    (init_rx.recv().unwrap_or((48000, 2)), control)
}

fn output_loop(
    shared: Arc<Shared>,
    consumer: Consumer,
    mut wanted: Option<String>,
    on_change: Box<dyn Fn(u32, usize) + Send>,
    init_tx: Sender<(u32, usize)>,
    wake: Sender<Wake>,
    wake_rx: Receiver<Wake>,
) {
    let mut format: Option<(u32, usize)> = None;
    let mut stream_id = 0u64;
    // Set while switching because someone asked: the previous choice and where to report.
    let mut request: Option<(Option<String>, Sender<Result<(), String>>)> = None;
    loop {
        stream_id += 1;
        let mut opened = open_stream(wanted.as_deref(), &shared, &consumer, &wake, stream_id);
        let mut answer = None;
        if let Some((previous, reply)) = request.take() {
            let result = opened.as_ref().map(|_| ()).map_err(Clone::clone);
            if result.is_err() {
                wanted = previous;
                opened = open_stream(wanted.as_deref(), &shared, &consumer, &wake, stream_id);
            }
            answer = Some((reply, result));
        }
        // The chosen output is missing or busy: keep the music going on the default one.
        let fallback = opened.is_err() && wanted.is_some();
        if fallback {
            opened = open_stream(None, &shared, &consumer, &wake, stream_id);
        }
        if let Err(e) = &opened {
            log::error!("no audio output: {e}");
        }
        let name = opened.as_ref().ok().map(|o| o.name.clone());
        *shared.output.lock() = name.clone();
        let now = opened.as_ref().map(|o| o.format).unwrap_or(format.unwrap_or((48000, 2)));
        shared.rate.store(now.0, Ordering::Relaxed);
        shared.channels.store(now.1 as u32, Ordering::Relaxed);
        match format {
            None => drop(init_tx.send(now)),
            Some(old) if old != now => on_change(now.0, now.1),
            Some(_) => {}
        }
        format = Some(now);
        if let Some((reply, result)) = answer {
            let _ = reply.send(result);
        }

        // Only go back to a missing output once it has been seen to reappear, so one that is
        // connected but refuses to open doesn't interrupt playback over and over.
        let mut seen_missing = false;
        loop {
            match wake_rx.recv_timeout(Duration::from_secs(2)) {
                Ok(Wake::Broken(id)) if id == stream_id => {
                    drop(opened);
                    std::thread::sleep(Duration::from_millis(400));
                    break;
                }
                Ok(Wake::Broken(_)) => {}
                Ok(Wake::Select(next, reply)) => {
                    request = Some((std::mem::replace(&mut wanted, next), reply));
                    drop(opened);
                    break;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if opened.is_err() {
                        drain(&shared, &consumer);
                        break;
                    }
                    if fallback {
                        let connected = output_names().iter().any(|n| Some(n) == wanted.as_ref());
                        if connected && seen_missing {
                            drop(opened);
                            break;
                        }
                        seen_missing |= !connected;
                    }
                    // Follow Windows when the default output changes.
                    if wanted.is_none() || fallback {
                        let default = default_name();
                        if default.is_some() && default != name {
                            drop(opened);
                            break;
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

/// With no output at all, keep the ring draining so the decoder never deadlocks.
fn drain(shared: &Shared, consumer: &Consumer) {
    if shared.flush.load(Ordering::Acquire) {
        let mut c = consumer.lock();
        let n = c.slots();
        if let Ok(chunk) = c.read_chunk(n) {
            chunk.commit_all();
        }
        shared.consumed.fetch_add(n as u64, Ordering::AcqRel);
        shared.flush.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::unique_label;

    #[test]
    fn identical_outputs_get_distinct_labels() {
        let taken = ["Monitor", "Monitor (2)"];
        assert_eq!(unique_label("Headphones", taken.iter().copied()), "Headphones");
        assert_eq!(unique_label("Monitor", taken.iter().copied()), "Monitor (3)");
    }
}
