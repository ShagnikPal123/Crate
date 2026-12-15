//! Artwork cache: deduplicated by content hash, stored as a large and a small JPEG,
//! plus a dominant color used to tint the UI.

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub struct ArtStore {
    dir: PathBuf,
}

pub const LARGE: u32 = 800;
pub const SMALL: u32 = 240;

impl ArtStore {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    pub fn path(&self, hash: &str, small: bool) -> PathBuf {
        self.dir.join(if small { format!("{hash}_s.jpg") } else { format!("{hash}.jpg") })
    }

    pub fn hash_bytes(bytes: &[u8]) -> String {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        bytes.len().hash(&mut h);
        bytes.hash(&mut h);
        format!("{:016x}", h.finish())
    }

    /// Stores image bytes. Returns (hash, dominant color) or None if it isn't a decodable image.
    pub fn store(&self, bytes: &[u8]) -> Option<(String, String)> {
        let hash = Self::hash_bytes(bytes);
        let img = image::load_from_memory(bytes).ok()?;
        if img.width() < 16 || img.height() < 16 {
            return None;
        }
        let color = dominant_color(&img);
        let large = self.path(&hash, false);
        let small = self.path(&hash, true);
        if !large.exists() {
            write_jpeg(&img, LARGE, &large)?;
        }
        if !small.exists() {
            write_jpeg(&img, SMALL, &small)?;
        }
        Some((hash, color))
    }

    pub fn store_file(&self, path: &Path) -> Option<(String, String)> {
        let bytes = std::fs::read(path).ok()?;
        self.store(&bytes)
    }
}

fn write_jpeg(img: &DynamicImage, max: u32, path: &Path) -> Option<()> {
    let (w, h) = img.dimensions();
    let resized = if w.max(h) > max { img.resize(max, max, FilterType::Lanczos3) } else { img.clone() };
    let rgb = resized.to_rgb8();
    // Unique temp name: several tracks often share one cover and are scanned in parallel.
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("{}-{n}.tmp", std::process::id()));
    let written = (|| {
        let file = std::fs::File::create(&tmp).ok()?;
        let mut w = std::io::BufWriter::new(file);
        JpegEncoder::new_with_quality(&mut w, 88).encode_image(&rgb).ok()?;
        w.into_inner().ok()?.sync_all().ok()
    })();
    let ok = written.is_some() && std::fs::rename(&tmp, path).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    // Another thread may have written the same image first; that counts as success.
    (ok || path.exists()).then_some(())
}

/// Saturation-weighted average color, nudged to a lightness that reads well on dark UI.
pub fn dominant_color(img: &DynamicImage) -> String {
    let small = img.resize_exact(24, 24, FilterType::Triangle).to_rgb8();
    let (mut r, mut g, mut b, mut wsum) = (0f64, 0f64, 0f64, 0f64);
    for p in small.pixels() {
        let [pr, pg, pb] = p.0.map(|c| c as f64 / 255.0);
        let max = pr.max(pg).max(pb);
        let min = pr.min(pg).min(pb);
        let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
        let w = 0.05 + sat * sat * max;
        r += pr * w;
        g += pg * w;
        b += pb * w;
        wsum += w;
    }
    let (r, g, b) = (r / wsum, g / wsum, b / wsum);
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let (r, g, b) = hsl_to_rgb(h, (s * 1.1).min(0.85), l.clamp(0.32, 0.55));
    format!("#{:02x}{:02x}{:02x}", (r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-9 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    if s == 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |mut t: f64| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}

/// Looks for cover.jpg / folder.jpg / front.png etc. in a directory.
pub fn find_folder_image(dir: &Path) -> Option<PathBuf> {
    const NAMES: &[&str] = &["cover", "folder", "front", "album", "albumart", "artwork", "albumartsmall"];
    let entries: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    let is_img = |p: &PathBuf| {
        matches!(
            p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
            Some("jpg" | "jpeg" | "png" | "webp")
        )
    };
    for name in NAMES {
        if let Some(p) = entries.iter().find(|p| {
            is_img(p) && p.file_stem().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case(name)).unwrap_or(false)
        }) {
            return Some(p.clone());
        }
    }
    let imgs: Vec<&PathBuf> = entries.iter().filter(|p| is_img(p)).collect();
    if imgs.len() == 1 {
        return Some(imgs[0].clone());
    }
    None
}
