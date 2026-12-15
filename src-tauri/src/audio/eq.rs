//! 10-band graphic equalizer (RBJ peaking biquads) with lock-free parameter updates.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub const BANDS: [f64; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
const Q: f64 = 1.41;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EqSettings {
    pub enabled: bool,
    pub preamp: f32,
    pub gains: [f32; 10],
}

impl Default for EqSettings {
    fn default() -> Self {
        Self { enabled: false, preamp: 0.0, gains: [0.0; 10] }
    }
}

/// Shared between the UI thread (writer) and the audio callback (reader).
pub struct EqParams {
    enabled: AtomicBool,
    preamp: AtomicU32,
    gains: [AtomicU32; 10],
    generation: AtomicU64,
}

impl Default for EqParams {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            preamp: AtomicU32::new(0f32.to_bits()),
            gains: std::array::from_fn(|_| AtomicU32::new(0f32.to_bits())),
            generation: AtomicU64::new(1),
        }
    }
}

impl EqParams {
    pub fn set(&self, s: &EqSettings) {
        self.enabled.store(s.enabled, Ordering::Relaxed);
        self.preamp.store(s.preamp.clamp(-12.0, 12.0).to_bits(), Ordering::Relaxed);
        for (a, g) in self.gains.iter().zip(s.gains.iter()) {
            a.store(g.clamp(-12.0, 12.0).to_bits(), Ordering::Relaxed);
        }
        self.generation.fetch_add(1, Ordering::Release);
    }

    pub fn get(&self) -> EqSettings {
        EqSettings {
            enabled: self.enabled.load(Ordering::Relaxed),
            preamp: f32::from_bits(self.preamp.load(Ordering::Relaxed)),
            gains: std::array::from_fn(|i| f32::from_bits(self.gains[i].load(Ordering::Relaxed))),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Coeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

/// RBJ audio-EQ-cookbook peaking filter, normalized so a0 = 1.
pub fn peaking(fs: f64, f0: f64, q: f64, gain_db: f64) -> Coeffs {
    let f0 = f0.min(fs * 0.45);
    let a = 10f64.powf(gain_db / 40.0);
    let w0 = 2.0 * std::f64::consts::PI * f0 / fs;
    let alpha = w0.sin() / (2.0 * q);
    let cos = w0.cos();
    let a0 = 1.0 + alpha / a;
    Coeffs {
        b0: (1.0 + alpha * a) / a0,
        b1: (-2.0 * cos) / a0,
        b2: (1.0 - alpha * a) / a0,
        a1: (-2.0 * cos) / a0,
        a2: (1.0 - alpha / a) / a0,
    }
}

/// Lives inside the audio callback. Recomputes coefficients only when parameters change.
pub struct EqProcessor {
    fs: f64,
    channels: usize,
    seen: u64,
    enabled: bool,
    preamp: f32,
    active: Vec<(usize, Coeffs)>,
    /// state[channel][band] = (z1, z2), transposed direct form II.
    state: Vec<[(f64, f64); 10]>,
}

impl EqProcessor {
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        Self {
            fs: sample_rate as f64,
            channels,
            seen: 0,
            enabled: false,
            preamp: 1.0,
            active: Vec::new(),
            state: vec![[(0.0, 0.0); 10]; channels.max(1)],
        }
    }

    fn refresh(&mut self, p: &EqParams) {
        let generation = p.generation.load(Ordering::Acquire);
        if generation == self.seen {
            return;
        }
        self.seen = generation;
        let s = p.get();
        let was = self.enabled;
        self.enabled = s.enabled;
        self.preamp = 10f32.powf(s.preamp / 20.0);
        self.active = s
            .gains
            .iter()
            .enumerate()
            .filter(|(_, g)| g.abs() > 0.05)
            .map(|(i, g)| (i, peaking(self.fs, BANDS[i], Q, *g as f64)))
            .collect();
        if !was && self.enabled {
            for ch in self.state.iter_mut() {
                *ch = [(0.0, 0.0); 10];
            }
        }
    }

    /// Processes interleaved samples in place.
    pub fn process(&mut self, buf: &mut [f32], params: &EqParams) {
        self.refresh(params);
        if !self.enabled {
            return;
        }
        let ch = self.channels.max(1);
        for (i, s) in buf.iter_mut().enumerate() {
            let c = i % ch;
            let mut x = (*s * self.preamp) as f64;
            let st = &mut self.state[c];
            for (band, k) in &self.active {
                let (z1, z2) = st[*band];
                let y = k.b0 * x + z1;
                st[*band] = (k.b1 * x - k.a1 * y + z2, k.b2 * x - k.a2 * y);
                x = y;
            }
            *s = soft_clip(x as f32);
        }
    }
}

/// Transparent below 0.9, smoothly limits above to avoid harsh clipping when boosting.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.9 {
        x
    } else {
        x.signum() * (0.9 + 0.1 * ((a - 0.9) / 0.1).tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f64, fs: f64, n: usize) -> Vec<f32> {
        (0..n).map(|i| (0.25 * (2.0 * std::f64::consts::PI * freq * i as f64 / fs).sin()) as f32).collect()
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().skip(buf.len() / 2).fold(0f32, |m, x| m.max(x.abs()))
    }

    #[test]
    fn zero_gain_is_identity() {
        let p = EqParams::default();
        p.set(&EqSettings { enabled: true, preamp: 0.0, gains: [0.0; 10] });
        let mut eq = EqProcessor::new(48000, 1);
        let orig = sine(1000.0, 48000.0, 4800);
        let mut buf = orig.clone();
        eq.process(&mut buf, &p);
        assert_eq!(buf, orig);
    }

    #[test]
    fn boost_at_center_frequency() {
        let p = EqParams::default();
        let mut gains = [0.0; 10];
        gains[5] = 6.0; // 1 kHz
        p.set(&EqSettings { enabled: true, preamp: 0.0, gains });
        let mut eq = EqProcessor::new(48000, 1);
        let mut buf = sine(1000.0, 48000.0, 9600);
        eq.process(&mut buf, &p);
        let ratio = peak(&buf) / 0.25;
        assert!((ratio - 1.995).abs() < 0.08, "ratio {ratio}");
    }

    #[test]
    fn disabled_bypasses() {
        let p = EqParams::default();
        let mut gains = [0.0; 10];
        gains[0] = 12.0;
        p.set(&EqSettings { enabled: false, preamp: 6.0, gains });
        let mut eq = EqProcessor::new(44100, 2);
        let orig = sine(31.0, 44100.0, 4410);
        let mut buf = orig.clone();
        eq.process(&mut buf, &p);
        assert_eq!(buf, orig);
    }
}
