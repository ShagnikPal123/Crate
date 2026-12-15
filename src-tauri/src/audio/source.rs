//! Decoded audio sources: Symphonia (pure Rust) first, FFmpeg as a fallback for exotic formats.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

pub trait Source: Send {
    fn sample_rate(&self) -> u32;
    fn channels(&self) -> usize;
    /// Appends interleaved f32 samples. Returns Ok(false) at end of stream.
    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool, String>;
    /// Seeks; returns the position actually reached in seconds.
    fn seek(&mut self, secs: f64) -> Result<f64, String>;
}

/// Extensions Symphonia can't decode; these need FFmpeg.
pub const FFMPEG_ONLY: &[&str] = &["opus", "wma", "ape", "wv", "webm", "dsf", "dff", "mpc", "ac3", "amr", "tta"];

pub fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Finds ffmpeg/ffprobe on PATH or next to the executable.
pub fn ffmpeg_tool(name: &str) -> Option<PathBuf> {
    if let Ok(p) = which::which(name) {
        return Some(p);
    }
    let exe_name = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let beside = std::env::current_exe().ok()?.parent()?.join(&exe_name);
    beside.exists().then_some(beside)
}

pub fn ffmpeg_available() -> bool {
    ffmpeg_tool("ffmpeg").is_some()
}

pub fn open(path: &Path, device_rate: u32) -> Result<Box<dyn Source>, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !path.exists() {
        return Err(format!("File not found: {}", path.display()));
    }
    if FFMPEG_ONLY.contains(&ext.as_str()) {
        return FfmpegSource::open(path, device_rate).map(|s| Box::new(s) as Box<dyn Source>).map_err(|_| {
            format!(".{ext} files need FFmpeg installed. Install it (e.g. `winget install ffmpeg`) and restart Crate.")
        });
    }
    match SymphoniaSource::open(path) {
        Ok(s) => Ok(Box::new(s)),
        Err(e) => FfmpegSource::open(path, device_rate)
            .map(|s| Box::new(s) as Box<dyn Source>)
            .map_err(|_| format!("Can't play this file ({e})")),
    }
}

// ---------------------------------------------------------------- Symphonia

pub struct SymphoniaSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    rate: u32,
    channels: usize,
    pending: Vec<f32>,
    sbuf: Option<SampleBuffer<f32>>,
    skip_frames: u64,
}

// The boxed reader/decoder are only ever used from the decode thread.
unsafe impl Send for SymphoniaSource {}

impl SymphoniaSource {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
            .map_err(|e| e.to_string())?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or("no audio track")?;
        let track_id = track.id;
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| e.to_string())?;
        let rate = track.codec_params.sample_rate.unwrap_or(0);
        let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(0);
        let mut s = Self { format, decoder, track_id, rate, channels, pending: vec![], sbuf: None, skip_frames: 0 };
        // Decode the first packet now so rate/channels are known even for streams that omit them.
        let mut first = vec![];
        if !s.decode_next(&mut first)? && first.is_empty() {
            return Err("empty audio stream".into());
        }
        s.pending = first;
        if s.rate == 0 || s.channels == 0 {
            return Err("unknown audio format".into());
        }
        Ok(s)
    }

    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        let mut errors = 0;
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(false),
                Err(SymError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(e) => {
                    errors += 1;
                    if errors > 20 {
                        return Err(e.to_string());
                    }
                    continue;
                }
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    if self.rate == 0 {
                        self.rate = spec.rate;
                    }
                    if self.channels == 0 {
                        self.channels = spec.channels.count();
                    }
                    let cap = decoded.capacity() as u64;
                    let need_new = self.sbuf.as_ref().map(|b| b.capacity() < cap as usize * spec.channels.count()).unwrap_or(true);
                    if need_new {
                        self.sbuf = Some(SampleBuffer::<f32>::new(cap, spec));
                    }
                    let sbuf = self.sbuf.as_mut().unwrap();
                    sbuf.copy_interleaved_ref(decoded);
                    let mut samples = sbuf.samples();
                    if self.skip_frames > 0 {
                        let ch = self.channels.max(1);
                        let frames = samples.len() / ch;
                        let skip = (self.skip_frames as usize).min(frames);
                        samples = &samples[skip * ch..];
                        self.skip_frames -= skip as u64;
                    }
                    out.extend_from_slice(samples);
                    return Ok(true);
                }
                Err(SymError::DecodeError(_)) => {
                    errors += 1;
                    if errors > 50 {
                        return Err("too many decode errors".into());
                    }
                    continue;
                }
                Err(SymError::IoError(_)) => return Ok(false),
                Err(e) => return Err(e.to_string()),
            }
        }
    }
}

impl Source for SymphoniaSource {
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn channels(&self) -> usize {
        self.channels
    }
    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        if !self.pending.is_empty() {
            out.append(&mut self.pending);
            return Ok(true);
        }
        self.decode_next(out)
    }
    fn seek(&mut self, secs: f64) -> Result<f64, String> {
        self.pending.clear();
        let seeked = self
            .format
            .seek(SeekMode::Accurate, SeekTo::Time { time: Time::from(secs.max(0.0)), track_id: Some(self.track_id) })
            .map_err(|e| e.to_string())?;
        self.decoder.reset();
        self.skip_frames = seeked.required_ts.saturating_sub(seeked.actual_ts);
        Ok(secs)
    }
}

// ---------------------------------------------------------------- FFmpeg

pub struct FfmpegSource {
    path: PathBuf,
    rate: u32,
    child: Option<Child>,
    stdout: Option<ChildStdout>,
    leftover: Vec<u8>,
}

impl FfmpegSource {
    pub fn open(path: &Path, rate: u32) -> Result<Self, String> {
        let mut s = Self { path: path.to_path_buf(), rate, child: None, stdout: None, leftover: vec![] };
        s.spawn(0.0)?;
        Ok(s)
    }

    fn spawn(&mut self, start: f64) -> Result<(), String> {
        self.kill();
        let exe = ffmpeg_tool("ffmpeg").ok_or("ffmpeg not found")?;
        let mut cmd = Command::new(exe);
        cmd.args(["-v", "quiet", "-nostdin"]);
        if start > 0.0 {
            cmd.args(["-ss", &format!("{start:.3}")]);
        }
        cmd.arg("-i")
            .arg(&self.path)
            .args(["-vn", "-f", "f32le", "-ac", "2", "-ar", &self.rate.to_string(), "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null());
        hide_window(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        self.stdout = child.stdout.take();
        self.child = Some(child);
        self.leftover.clear();
        Ok(())
    }

    fn kill(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.stdout = None;
    }
}

impl Drop for FfmpegSource {
    fn drop(&mut self) {
        self.kill();
    }
}

impl Source for FfmpegSource {
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn channels(&self) -> usize {
        2
    }
    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        let Some(stdout) = self.stdout.as_mut() else { return Ok(false) };
        let mut buf = [0u8; 32768];
        let n = stdout.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(false);
        }
        self.leftover.extend_from_slice(&buf[..n]);
        let whole = self.leftover.len() / 4 * 4;
        out.extend(self.leftover[..whole].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        self.leftover.drain(..whole);
        Ok(true)
    }
    fn seek(&mut self, secs: f64) -> Result<f64, String> {
        self.spawn(secs.max(0.0))?;
        Ok(secs)
    }
}
