//! Plays music faster or slower without changing its pitch (WSOLA): the song is cut into short
//! pieces that are laid down closer together or further apart. Each piece is nudged to where it
//! lines up best with the one before it, and the two are cross-faded.

pub struct Stretcher {
    ch: usize,
    speed: f64,
    /// All in frames: length of a piece, of the cross-fade, and how far a piece may be nudged.
    hop: usize,
    overlap: usize,
    search: usize,
    /// Interleaved input still needed.
    input: Vec<f32>,
    /// Frame in `input` where the next piece belongs.
    at: f64,
    /// Frame in `input` that would follow the last piece naturally.
    follow: usize,
    started: bool,
}

impl Stretcher {
    pub fn new(rate: u32, channels: usize, speed: f64) -> Self {
        let frames = |ms: usize| rate as usize * ms / 1000;
        Self {
            ch: channels.max(1),
            speed,
            hop: frames(50),
            overlap: frames(12),
            search: frames(15),
            input: Vec::new(),
            at: 0.0,
            follow: 0,
            started: false,
        }
    }

    pub fn push(&mut self, samples: &[f32], out: &mut Vec<f32>) {
        self.input.extend_from_slice(samples);
        let ch = self.ch;
        loop {
            let have = self.input.len() / ch;
            if !self.started {
                if have < self.hop {
                    return;
                }
                out.extend_from_slice(&self.input[..self.hop * ch]);
                self.follow = self.hop;
                self.at = self.hop as f64 * self.speed;
                self.started = true;
            }
            let wanted = self.at.round() as usize;
            let last = wanted + self.search;
            if have < last.max(self.follow) + self.hop + self.overlap {
                return;
            }
            let best = self.best_start(wanted.saturating_sub(self.search), last);
            for i in 0..self.overlap {
                let fade = 0.5 - 0.5 * (std::f32::consts::PI * (i as f32 + 0.5) / self.overlap as f32).cos();
                for c in 0..ch {
                    let old = self.input[(self.follow + i) * ch + c];
                    let new = self.input[(best + i) * ch + c];
                    out.push(old + (new - old) * fade);
                }
            }
            out.extend_from_slice(&self.input[(best + self.overlap) * ch..(best + self.hop) * ch]);
            self.follow = best + self.hop;
            self.at += self.hop as f64 * self.speed;

            let done = self.follow.min((self.at as usize).saturating_sub(self.search + 1));
            self.input.drain(..done * ch);
            self.follow -= done;
            self.at -= done as f64;
        }
    }

    /// Plays out what is left at the end of a song.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        let from = if self.started { self.follow * self.ch } else { 0 };
        out.extend_from_slice(self.input.get(from..).unwrap_or(&[]));
        self.input.clear();
        self.started = false;
    }

    fn mono(&self, frame: usize) -> f32 {
        self.input[frame * self.ch..(frame + 1) * self.ch].iter().sum()
    }

    /// Where in `lo..=hi` the sound is most like what would have come next.
    fn best_start(&self, lo: usize, hi: usize) -> usize {
        let score = |start: usize, stride: usize| {
            let (mut dot, mut energy) = (0.0f32, 1e-6f32);
            for i in (0..self.overlap).step_by(stride) {
                let (a, b) = (self.mono(self.follow + i), self.mono(start + i));
                dot += a * b;
                energy += b * b;
            }
            dot / energy.sqrt()
        };
        let pick = |starts: &mut dyn Iterator<Item = usize>, stride: usize| {
            starts.map(|s| (score(s, stride), s)).fold((f32::MIN, lo), |a, b| if b.0 > a.0 { b } else { a }).1
        };
        let near = pick(&mut (lo..=hi).step_by(4), 4);
        pick(&mut (near.saturating_sub(4).max(lo)..=(near + 4).min(hi)), 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stretches a stereo tone and returns (output frames, its frequency, biggest jump between samples).
    fn run(speed: f64) -> (usize, f64, f32) {
        let (rate, hz, secs) = (48000u32, 440.0f64, 4);
        let tone: Vec<f32> = (0..rate as usize * secs)
            .flat_map(|i| {
                let v = (i as f64 * hz * std::f64::consts::TAU / rate as f64).sin() as f32 * 0.5;
                [v, v]
            })
            .collect();
        let (mut s, mut out) = (Stretcher::new(rate, 2, speed), Vec::new());
        for chunk in tone.chunks(2 * 1111) {
            s.push(chunk, &mut out);
        }
        s.flush(&mut out);
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        let rises = left.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let jump = left.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        (left.len(), rises as f64 * rate as f64 / left.len() as f64, jump)
    }

    #[test]
    fn changes_length_but_not_pitch() {
        for speed in [0.5, 0.75, 0.9, 1.1, 1.25, 1.5, 2.0] {
            let (frames, hz, jump) = run(speed);
            let wanted = 48000.0 * 4.0 / speed;
            assert!((frames as f64 - wanted).abs() < 48000.0 * 0.15, "{speed}x gave {frames} frames, wanted {wanted}");
            assert!((hz - 440.0).abs() < 4.0, "{speed}x changed the pitch to {hz}");
            // The tone itself moves at most 0.029 per sample, so anything much larger is a click.
            assert!(jump < 0.06, "{speed}x clicks: {jump}");
        }
    }

    #[test]
    fn short_and_empty_input_is_safe() {
        let (mut s, mut out) = (Stretcher::new(44100, 2, 1.5), Vec::new());
        s.flush(&mut out);
        assert!(out.is_empty());
        s.push(&[0.1; 200], &mut out);
        s.flush(&mut out);
        assert_eq!(out.len(), 200);
    }
}
