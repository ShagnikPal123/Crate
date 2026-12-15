//! Lock-free analysis tap written by the audio callback, read by the visualizer.

use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

const SIZE: usize = 4096;
const FFT: usize = 2048;
pub const BANDS: usize = 64;

pub struct Analysis {
    buf: Box<[AtomicU32]>,
    write: AtomicUsize,
}

impl Default for Analysis {
    fn default() -> Self {
        Self { buf: (0..SIZE).map(|_| AtomicU32::new(0)).collect(), write: AtomicUsize::new(0) }
    }
}

#[derive(Serialize, Clone, Default)]
pub struct Spectrum {
    pub bands: Vec<f32>,
    pub wave: Vec<f32>,
}

impl Analysis {
    /// Called from the audio callback with interleaved output.
    pub fn push(&self, interleaved: &[f32], channels: usize) {
        let ch = channels.max(1);
        let mut w = self.write.load(Ordering::Relaxed);
        for frame in interleaved.chunks_exact(ch) {
            let m = if ch >= 2 { (frame[0] + frame[1]) * 0.5 } else { frame[0] };
            self.buf[w % SIZE].store(m.to_bits(), Ordering::Relaxed);
            w = w.wrapping_add(1);
        }
        self.write.store(w, Ordering::Release);
    }

    pub fn clear(&self) {
        for s in self.buf.iter() {
            s.store(0, Ordering::Relaxed);
        }
    }

    fn latest(&self, n: usize) -> Vec<f32> {
        let w = self.write.load(Ordering::Acquire);
        (0..n).map(|i| f32::from_bits(self.buf[(w.wrapping_sub(n) + i) % SIZE].load(Ordering::Relaxed))).collect()
    }

    pub fn spectrum(&self, sample_rate: u32) -> Spectrum {
        let samples = self.latest(FFT);
        let mut data: Vec<Complex<f32>> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (FFT - 1) as f32).cos();
                Complex::new(s * w, 0.0)
            })
            .collect();
        FftPlanner::<f32>::new().plan_fft_forward(FFT).process(&mut data);
        let bin_hz = sample_rate as f32 / FFT as f32;
        let (lo, hi) = (30f32, 16000f32.min(sample_rate as f32 / 2.0));
        let bands = (0..BANDS)
            .map(|b| {
                let f0 = lo * (hi / lo).powf(b as f32 / BANDS as f32);
                let f1 = lo * (hi / lo).powf((b + 1) as f32 / BANDS as f32);
                let i0 = ((f0 / bin_hz) as usize).max(1);
                let i1 = ((f1 / bin_hz) as usize).max(i0 + 1).min(FFT / 2);
                let mag = data[i0..i1].iter().map(|c| c.norm()).fold(0f32, f32::max) / (FFT as f32 / 4.0);
                let db = 20.0 * mag.max(1e-9).log10();
                ((db + 70.0) / 70.0).clamp(0.0, 1.0)
            })
            .collect();
        let step = FFT / 256;
        let wave = samples.chunks(step).map(|c| c.iter().copied().fold(0f32, |a, b| if b.abs() > a.abs() { b } else { a })).collect();
        Spectrum { bands, wave }
    }
}
