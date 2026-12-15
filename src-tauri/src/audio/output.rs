//! Output device: a cpal stream fed from a lock-free ring buffer. The callback applies
//! pause fades, volume, EQ and feeds the visualizer. Rebuilds itself if the device goes away.

use super::eq::{EqParams, EqProcessor};
use super::spectrum::Analysis;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use crossbeam_channel::{bounded, Sender};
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
    err_tx: Sender<()>,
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
                let _ = err_tx.try_send(());
            },
            None,
        )
        .map_err(|e| e.to_string())
}

fn open_stream(shared: &Arc<Shared>, consumer: &Consumer, err_tx: &Sender<()>) -> Result<(cpal::Stream, u32, usize), String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let fmt = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let (s, c) = (shared.clone(), consumer.clone());
    let e = err_tx.clone();
    let stream = match fmt {
        SampleFormat::F32 => build::<f32>(&device, &config, s, c, e),
        SampleFormat::I16 => build::<i16>(&device, &config, s, c, e),
        SampleFormat::U16 => build::<u16>(&device, &config, s, c, e),
        SampleFormat::I32 => build::<i32>(&device, &config, s, c, e),
        SampleFormat::F64 => build::<f64>(&device, &config, s, c, e),
        other => Err(format!("unsupported sample format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, config.sample_rate.0, config.channels as usize))
}

/// Starts the output thread. Returns the initial (rate, channels). `on_change` is called
/// with the new (rate, channels) if the stream had to be rebuilt with a different format.
pub fn start(
    shared: Arc<Shared>,
    consumer: Consumer,
    on_change: Box<dyn Fn(u32, usize) + Send>,
) -> (u32, usize) {
    let (init_tx, init_rx) = bounded(1);
    std::thread::Builder::new()
        .name("audio-out".into())
        .spawn(move || {
            let (err_tx, err_rx) = bounded::<()>(4);
            let mut current: Option<(u32, usize)> = None;
            let mut first = true;
            loop {
                match open_stream(&shared, &consumer, &err_tx) {
                    Ok((stream, rate, ch)) => {
                        shared.rate.store(rate, Ordering::Relaxed);
                        shared.channels.store(ch as u32, Ordering::Relaxed);
                        if first {
                            let _ = init_tx.send((rate, ch));
                            first = false;
                        } else if current != Some((rate, ch)) {
                            on_change(rate, ch);
                        }
                        current = Some((rate, ch));
                        // Block until the device errors (unplugged, default changed...).
                        let _ = err_rx.recv();
                        drop(stream);
                        while err_rx.try_recv().is_ok() {}
                        std::thread::sleep(Duration::from_millis(400));
                    }
                    Err(e) => {
                        if first {
                            log::error!("no audio output: {e}");
                            let _ = init_tx.send((48000, 2));
                            first = false;
                        }
                        // Keep the ring draining so the decoder never deadlocks.
                        if shared.flush.load(Ordering::Acquire) {
                            let mut c = consumer.lock();
                            let n = c.slots();
                            if let Ok(chunk) = c.read_chunk(n) {
                                chunk.commit_all();
                            }
                            shared.consumed.fetch_add(n as u64, Ordering::AcqRel);
                            shared.flush.store(false, Ordering::Release);
                        }
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            }
        })
        .expect("spawn audio output");
    init_rx.recv().unwrap_or((48000, 2))
}
