mod audio;
mod commands;
mod identify;
mod library;
mod lyrics;
mod media;
mod player;
mod queue;
mod site;
mod suggest;
mod translate;

use crossbeam_channel::Sender;
use library::{Library, ScanJob, Watcher};
use player::Player;
use souvlaki::{MediaControlEvent, SeekDirection};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub struct AppState {
    pub lib: Arc<Library>,
    pub player: Arc<Player>,
    pub scan_tx: Sender<ScanJob>,
    pub identify_tx: Sender<()>,
    pub watcher: Watcher,
    pub data_dir: PathBuf,
    pub on_library_changed: Arc<dyn Fn() + Send + Sync>,
    pub site_tx: Sender<site::Job>,
}

/// Moves songs to the Recycle Bin and takes them out of the library and the queue.
/// Returns how many went, and what went wrong with the rest.
pub fn delete_songs(lib: &Library, player: &Player, ids: &[i64]) -> (usize, Vec<String>) {
    let (mut gone, mut errors) = (HashSet::new(), Vec::new());
    let files: Vec<(i64, PathBuf)> = ids.iter().filter_map(|id| Some((*id, lib.db.track_path(*id)?))).collect();
    // First out of the queue, so nothing is still reading the file.
    player.forget(&files.iter().map(|f| f.0).collect());
    for (id, path) in files {
        match path.exists().then(|| trash::delete(&path)) {
            Some(Err(e)) => errors.push(format!("Couldn't delete {}: {e}", path.display())),
            _ => drop(gone.insert(id)),
        }
    }
    if let Err(e) = lib.db.delete_tracks(&gone.iter().copied().collect::<Vec<_>>()) {
        errors.push(e.to_string());
    }
    (gone.len(), errors)
}

/// Saves the session and exits the whole app, closing every window.
pub fn quit(app: &AppHandle) {
    if let Some(s) = app.try_state::<AppState>() {
        s.player.engine.set_paused(true);
        s.player.save_session();
    }
    if let Some(m) = app.get_webview_window("mini") {
        let _ = m.destroy();
    }
    app.exit(0);
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn toggle_mini(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("mini") {
        let _ = w.close();
        show_main(app);
        return;
    }
    // The page reads this flag (a URL hash is not reliably preserved by every asset resolver).
    let built = WebviewWindowBuilder::new(app, "mini", WebviewUrl::App("index.html".into()))
        .initialization_script("window.__CRATE_MINI__ = true;")
        .title("Crate Mini Player")
        .inner_size(420.0, 136.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .build();
    if built.is_ok() {
        if let Some(m) = app.get_webview_window("main") {
            let _ = m.minimize();
        }
    }
}

/// Coalesces bursts of "library changed" into at most a few UI refreshes per second.
fn debounced_emitter(app: AppHandle) -> Arc<dyn Fn() + Send + Sync> {
    let pending = Arc::new(AtomicBool::new(false));
    Arc::new(move || {
        if pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let (app, pending) = (app.clone(), pending.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            pending.store(false, Ordering::Release);
            let _ = app.emit("library-changed", ());
        });
    })
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let data_dir = app.path().app_data_dir()?;
    let lib = Arc::new(Library::open(data_dir.clone())?);
    let player = Player::new(lib.clone(), handle.clone());
    let changed = debounced_emitter(handle.clone());

    // Background identifier (MusicBrainz / Cover Art Archive).
    let lib_for_flag = lib.clone();
    let enabled = Arc::new(move || lib_for_flag.db.setting("online_lookup").map(|v| v != "0").unwrap_or(true));
    let h = handle.clone();
    let id_notify: identify::Notify = Arc::new(move |done, total| {
        let _ = h.emit("identify-progress", (done, total));
    });
    let identify_tx = identify::spawn(lib.clone(), enabled, id_notify, changed.clone());

    // Scanner.
    let h = handle.clone();
    let last = Arc::new(parking_lot::Mutex::new(Instant::now()));
    let progress: library::ProgressFn = Arc::new(move |p| {
        let mut l = last.lock();
        if !p.scanning || p.done == p.total || l.elapsed() > Duration::from_millis(120) {
            *l = Instant::now();
            let _ = h.emit("scan-progress", p);
        }
    });
    let site_tx = site::spawn(lib.clone(), player.clone(), handle.clone(), changed.clone());
    let (c2, itx, stx) = (changed.clone(), identify_tx.clone(), site_tx.clone());
    let done: library::DoneFn = Arc::new(move || {
        c2();
        let _ = itx.send(());
        let _ = stx.send(site::Job::Auto);
    });
    let scan_tx = library::spawn_scanner(lib.clone(), progress, done);

    let watcher = Watcher::new();
    watcher.rewatch(&lib, scan_tx.clone());

    // Restore EQ + last session.
    if let Some(eq) = lib.db.setting("eq").and_then(|j| serde_json::from_str(&j).ok()) {
        player.engine.shared.eq.set(&eq);
    }
    player.restore_session();

    // Media keys / Windows media overlay.
    let hwnd: Option<isize> = {
        #[cfg(windows)]
        {
            app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize)
        }
        #[cfg(not(windows))]
        {
            None
        }
    };
    let p = player.clone();
    let mh = handle.clone();
    *player.media.lock() = media::spawn(hwnd, move |ev| match ev {
        MediaControlEvent::Play => p.set_playing(true),
        MediaControlEvent::Pause => p.set_playing(false),
        MediaControlEvent::Toggle => p.toggle(),
        MediaControlEvent::Next => p.next(),
        MediaControlEvent::Previous => p.previous(),
        MediaControlEvent::Stop => p.set_playing(false),
        MediaControlEvent::SetPosition(pos) => p.seek(pos.0.as_secs_f64()),
        MediaControlEvent::Seek(dir) | MediaControlEvent::SeekBy(dir, _) => {
            let pos = p.state().position;
            p.seek(if matches!(dir, SeekDirection::Forward) { pos + 10.0 } else { pos - 10.0 });
        }
        MediaControlEvent::Raise => show_main(&mh),
        MediaControlEvent::Quit => quit(&mh),
        _ => {}
    });

    // Tray.
    let toggle = MenuItem::with_id(app, "toggle", "Play / Pause", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next", true, None::<&str>)?;
    let prev = MenuItem::with_id(app, "prev", "Previous", true, None::<&str>)?;
    let mini = MenuItem::with_id(app, "mini", "Mini player", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Show Crate", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&toggle, &next, &prev, &sep1, &mini, &show, &sep2, &quit])?;
    let tray_player = player.clone();
    let mut tray = TrayIconBuilder::with_id("crate").tooltip("Crate").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(move |app, event| match event.id.as_ref() {
        "toggle" => tray_player.toggle(),
        "next" => tray_player.next(),
        "prev" => tray_player.previous(),
        "mini" => toggle_mini(app),
        "show" => show_main(app),
        "quit" => crate::quit(app),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            show_main(tray.app_handle());
        }
    })
    .build(app)?;

    let _ = identify_tx.send(());
    app.manage(AppState {
        lib,
        player,
        scan_tx,
        identify_tx,
        watcher,
        data_dir,
        on_library_changed: changed,
        site_tx,
    });
    Ok(())
}

fn serve_art(app: &AppHandle, path: &str) -> tauri::http::Response<Vec<u8>> {
    let name = path.trim_start_matches('/');
    let small = name.ends_with("_s");
    let hash: String = name.trim_end_matches("_s").chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let file = app.try_state::<AppState>().map(|s| s.lib.art.path(&hash, small));
    match file.and_then(|f| std::fs::read(f).ok()) {
        Some(bytes) => tauri::http::Response::builder()
            .header("Content-Type", "image/jpeg")
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .header("Access-Control-Allow-Origin", "*")
            .body(bytes)
            .unwrap(),
        None => tauri::http::Response::builder().status(404).body(Vec::new()).unwrap(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol("art", |ctx, request| serve_art(ctx.app_handle(), request.uri().path()))
        .setup(|app| setup(app))
        .on_window_event(|window, event| {
            if window.label() != "main" {
                if let WindowEvent::Destroyed = event {
                    show_main(window.app_handle());
                }
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let to_tray = window
                    .app_handle()
                    .try_state::<AppState>()
                    .and_then(|s| s.lib.db.setting("close_to_tray"))
                    .map(|v| v == "1")
                    .unwrap_or(false);
                api.prevent_close();
                if to_tray {
                    let _ = window.hide();
                } else {
                    quit(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_library,
            commands::get_folders,
            commands::add_folder,
            commands::remove_folder,
            commands::rescan,
            commands::import_paths,
            commands::set_liked,
            commands::identify_now,
            commands::play_tracks,
            commands::toggle_play,
            commands::next_track,
            commands::previous_track,
            commands::seek,
            commands::set_volume,
            commands::set_muted,
            commands::set_shuffle,
            commands::set_repeat,
            commands::get_player_state,
            commands::get_queue,
            commands::add_to_queue,
            commands::jump_queue,
            commands::remove_from_queue,
            commands::move_in_queue,
            commands::prioritize_in_queue,
            commands::delete_songs,
            commands::get_site,
            commands::set_site,
            commands::forget_site,
            commands::send_to_site,
            commands::get_favorites,
            commands::forget_habits,
            commands::get_eq,
            commands::set_eq,
            commands::get_spectrum,
            commands::get_playlists,
            commands::create_playlist,
            commands::rename_playlist,
            commands::delete_playlist,
            commands::add_to_playlist,
            commands::set_playlist_tracks,
            commands::get_lyrics,
            commands::get_translation,
            commands::set_speed,
            commands::set_boost,
            commands::get_home,
            commands::get_radio,
            commands::get_settings,
            commands::set_setting,
            commands::system_info,
            commands::get_outputs,
            commands::set_output,
            commands::toggle_mini,
            commands::quit_app,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Crate");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            if let Some(s) = handle.try_state::<AppState>() {
                s.player.save_session();
            }
        }
    });
}
