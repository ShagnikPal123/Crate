//! Converts a source's channel layout and sample rate to the output device's.

use rubato::{FftFixedIn, Resampler};

pub struct Converter {
    in_ch: usize,
    out_ch: usize,
    resampler: Option<FftFixedIn<f32>>,
    /// Per-channel input waiting for a full resampler chunk.
    pending: Vec<Vec<f32>>,
    /// Output frames still to drop (resampler start-up delay).
    trim: usize,
    ratio: f64,
    in_frames: u64,
    out_frames: u64,
    /// When set, emit stops after this many total output frames (end-of-track padding).
    cap: Option<u64>,
}

const CHUNK: usize = 1024;

impl Converter {
    pub fn new(in_rate: u32, in_ch: usize, out_rate: u32, out_ch: usize) -> Self {
        let work_ch = out_ch.min(2).max(1);
        let resampler = if in_rate != out_rate {
            FftFixedIn::<f32>::new(in_rate as usize, out_rate as usize, CHUNK, 2, work_ch).ok()
        } else {
            None
        };
        let trim = resampler.as_ref().map(|r| r.output_delay()).unwrap_or(0);
        Self {
            in_ch: in_ch.max(1),
            out_ch: out_ch.max(1),
            resampler,
            pending: vec![Vec::new(); work_ch],
            trim,
            ratio: out_rate as f64 / in_rate.max(1) as f64,
            in_frames: 0,
            out_frames: 0,
            cap: None,
        }
    }

    fn work_ch(&self) -> usize {
        self.pending.len()
    }

    /// Splits interleaved input into 1 or 2 working channels (downmixing surround to stereo).
    fn deinterleave(&mut self, input: &[f32]) {
        let ic = self.in_ch;
        let wc = self.work_ch();
        self.in_frames += (input.len() / ic) as u64;
        for f in input.chunks_exact(ic) {
            if wc == 1 {
                let sum: f32 = f.iter().sum();
                self.pending[0].push(sum / ic as f32);
                continue;
            }
            let (l, r) = match ic {
                1 => (f[0], f[0]),
                2 => (f[0], f[1]),
                _ => {
                    // FL FR FC LFE BL BR (SL SR): ITU-style downmix.
                    let c = f.get(2).copied().unwrap_or(0.0) * 0.707;
                    let bl = f.get(4).copied().unwrap_or(0.0) * 0.707;
                    let br = f.get(5).copied().unwrap_or(0.0) * 0.707;
                    let norm = 1.0 / (1.0 + 0.707 + 0.707);
                    ((f[0] + c + bl) * norm, (f[1] + c + br) * norm)
                }
            };
            self.pending[0].push(l);
            self.pending[1].push(r);
        }
    }

    fn emit(&mut self, chans: &[Vec<f32>], out: &mut Vec<f32>) {
        let frames = chans.first().map(|c| c.len()).unwrap_or(0);
        let start = self.trim.min(frames);
        self.trim -= start;
        let mut frames = frames;
        if let Some(cap) = self.cap {
            let room = cap.saturating_sub(self.out_frames) as usize;
            frames = frames.min(start + room);
        }
        self.out_frames += (frames - start) as u64;
        let oc = self.out_ch;
        out.reserve((frames - start) * oc);
        for i in start..frames {
            let l = chans[0][i];
            let r = if chans.len() > 1 { chans[1][i] } else { l };
            match oc {
                1 => out.push((l + r) * 0.5),
                _ => {
                    out.push(l);
                    out.push(r);
                    for _ in 2..oc {
                        out.push(0.0);
                    }
                }
            }
        }
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.deinterleave(input);
        if self.resampler.is_none() {
            let wc = self.work_ch();
            let chans = std::mem::replace(&mut self.pending, vec![Vec::new(); wc]);
            self.emit(&chans, out);
            return;
        }
        loop {
            let need = self.resampler.as_ref().unwrap().input_frames_next();
            if self.pending[0].len() < need {
                break;
            }
            let chunk: Vec<Vec<f32>> = self.pending.iter_mut().map(|c| c.drain(..need).collect()).collect();
            match self.resampler.as_mut().unwrap().process(&chunk, None) {
                Ok(res) => self.emit(&res, out),
                Err(e) => {
                    log::warn!("resample error: {e}");
                    break;
                }
            }
        }
    }

    /// Flushes everything buffered at end of track.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        let Some(r) = self.resampler.as_mut() else { return };
        self.cap = Some((self.in_frames as f64 * self.ratio).round() as u64);
        let rest: Vec<Vec<f32>> = std::mem::replace(&mut self.pending, vec![Vec::new(); 0]);
        let wc = rest.len();
        let mut produced = Vec::new();
        if rest.first().map(|c| !c.is_empty()).unwrap_or(false) {
            if let Ok(res) = r.process_partial(Some(&rest), None) {
                produced.push(res);
            }
        }
        if let Ok(res) = r.process_partial::<Vec<f32>>(None, None) {
            produced.push(res);
        }
        self.pending = vec![Vec::new(); wc];
        for res in produced {
            self.emit(&res, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_stereo() {
        let mut c = Converter::new(48000, 2, 48000, 2);
        let mut out = vec![];
        c.push(&[0.1, 0.2, 0.3, 0.4], &mut out);
        assert_eq!(out, vec![0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn mono_to_stereo() {
        let mut c = Converter::new(44100, 1, 44100, 2);
        let mut out = vec![];
        c.push(&[0.5, -0.5], &mut out);
        assert_eq!(out, vec![0.5, 0.5, -0.5, -0.5]);
    }

    #[test]
    fn resample_length_is_close() {
        let mut c = Converter::new(44100, 2, 48000, 2);
        let input: Vec<f32> = (0..44100 * 2).map(|i| ((i / 2) as f32 * 0.01).sin() * 0.3).collect();
        let mut out = vec![];
        c.push(&input, &mut out);
        c.flush(&mut out);
        let frames = out.len() / 2;
        assert!((frames as i64 - 48000).abs() <= 2, "frames {frames}");
    }
}
