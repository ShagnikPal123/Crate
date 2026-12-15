//! OS media integration: hardware media keys and the Windows media overlay (SMTC),
//! MPRIS on Linux, Now Playing on macOS (via souvlaki).

use crossbeam_channel::{unbounded, Sender};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::path::PathBuf;
use std::time::Duration;

pub enum MediaMsg {
    Meta { title: String, artist: String, album: String, cover: Option<PathBuf>, duration: f64 },
    Playback { playing: bool, position: f64 },
    Stopped,
}

pub fn spawn(hwnd: Option<isize>, on_event: impl Fn(MediaControlEvent) + Send + 'static) -> Option<Sender<MediaMsg>> {
    let (tx, rx) = unbounded::<MediaMsg>();
    let (ok_tx, ok_rx) = crossbeam_channel::bounded::<bool>(1);
    std::thread::Builder::new()
        .name("media-controls".into())
        .spawn(move || {
            let config = PlatformConfig {
                dbus_name: "crate_player",
                display_name: "Crate",
                hwnd: hwnd.map(|h| h as *mut std::ffi::c_void),
            };
            let mut controls = match MediaControls::new(config) {
                Ok(c) => c,
                Err(e) => {
                    log::warn!("media controls unavailable: {e:?}");
                    let _ = ok_tx.send(false);
                    return;
                }
            };
            if controls.attach(on_event).is_err() {
                let _ = ok_tx.send(false);
                return;
            }
            let _ = ok_tx.send(true);
            while let Ok(msg) = rx.recv() {
                let r = match msg {
                    MediaMsg::Meta { title, artist, album, cover, duration } => {
                        let cover_url = cover.map(|p| format!("file:///{}", p.to_string_lossy().replace('\\', "/")));
                        controls.set_metadata(MediaMetadata {
                            title: Some(&title),
                            artist: Some(&artist),
                            album: Some(&album),
                            cover_url: cover_url.as_deref(),
                            duration: Some(Duration::from_secs_f64(duration.max(0.0))),
                        })
                    }
                    MediaMsg::Playback { playing, position } => {
                        let progress = Some(MediaPosition(Duration::from_secs_f64(position.max(0.0))));
                        controls.set_playback(if playing {
                            MediaPlayback::Playing { progress }
                        } else {
                            MediaPlayback::Paused { progress }
                        })
                    }
                    MediaMsg::Stopped => controls.set_playback(MediaPlayback::Stopped),
                };
                if let Err(e) = r {
                    log::debug!("media controls update failed: {e:?}");
                }
            }
        })
        .ok()?;
    if ok_rx.recv().unwrap_or(false) {
        Some(tx)
    } else {
        None
    }
}
