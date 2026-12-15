//! Commands the UI calls. Kept thin: they delegate to the library and player.

use crate::audio::eq::EqSettings;
use crate::audio::output;
use crate::audio::spectrum::Spectrum;
use crate::library::db::{now, Folder, Playlist, Track};
use crate::library::ScanJob;
use crate::lyrics::Lyrics;
use crate::player::{PlayerState, QueueView};
use crate::queue::{Place, Repeat};
use crate::suggest::Section;
use crate::AppState;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::{AppHandle, State};

type R<T> = Result<T, String>;

fn e<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

// ---------------- library ----------------

#[tauri::command(async)]
pub fn get_library(s: State<AppState>) -> R<Vec<Track>> {
    s.lib.db.all_tracks().map_err(e)
}

#[tauri::command(async)]
pub fn get_folders(s: State<AppState>) -> R<Vec<Folder>> {
    s.lib.db.folders().map_err(e)
}

#[tauri::command(async)]
pub fn add_folder(s: State<AppState>, path: String) -> R<()> {
    let p = PathBuf::from(&path);
    if !p.is_dir() {
        return Err("That folder doesn't exist.".into());
    }
    let id = s.lib.db.add_folder(&p.to_string_lossy()).map_err(e)?;
    s.watcher.rewatch(&s.lib, s.scan_tx.clone());
    s.scan_tx.send(ScanJob::Folder(id)).map_err(e)
}

#[tauri::command(async)]
pub fn remove_folder(s: State<AppState>, id: i64) -> R<()> {
    s.lib.db.remove_folder(id).map_err(e)?;
    s.watcher.rewatch(&s.lib, s.scan_tx.clone());
    (s.on_library_changed)();
    Ok(())
}

#[tauri::command(async)]
pub fn rescan(s: State<AppState>) -> R<()> {
    s.scan_tx.send(ScanJob::All).map_err(e)
}

/// Dropped files/folders: folders become watched library folders; files are indexed as-is.
#[tauri::command(async)]
pub fn import_paths(s: State<AppState>, paths: Vec<String>) -> R<usize> {
    let mut files = Vec::new();
    let mut added = 0;
    for p in paths.iter().map(PathBuf::from) {
        if p.is_dir() {
            let id = s.lib.db.add_folder(&p.to_string_lossy()).map_err(e)?;
            let _ = s.scan_tx.send(ScanJob::Folder(id));
            added += 1;
        } else if crate::library::scan::is_audio(&p) {
            files.push(p);
        }
    }
    if added > 0 {
        s.watcher.rewatch(&s.lib, s.scan_tx.clone());
    }
    let n = files.len();
    if n > 0 {
        s.scan_tx.send(ScanJob::Files(files)).map_err(e)?;
    }
    Ok(added + n)
}

#[tauri::command(async)]
pub fn set_liked(s: State<AppState>, ids: Vec<i64>, liked: bool) -> R<()> {
    s.lib.db.set_liked(&ids, liked).map_err(e)?;
    (s.on_library_changed)();
    Ok(())
}

#[tauri::command]
pub fn identify_now(s: State<AppState>) {
    let _ = s.identify_tx.send(());
}

// ---------------- playback ----------------

#[tauri::command]
pub fn play_tracks(s: State<AppState>, ids: Vec<i64>, start: usize, name: String) {
    s.player.play_tracks(ids, start, name);
}

#[tauri::command]
pub fn toggle_play(s: State<AppState>) {
    s.player.toggle();
}

#[tauri::command]
pub fn next_track(s: State<AppState>) {
    s.player.next();
}

#[tauri::command]
pub fn previous_track(s: State<AppState>) {
    s.player.previous();
}

#[tauri::command]
pub fn seek(s: State<AppState>, secs: f64) {
    s.player.seek(secs);
}

#[tauri::command]
pub fn set_volume(s: State<AppState>, volume: f32) {
    s.player.engine.set_volume(volume);
    s.player.emit_state();
}

#[tauri::command]
pub fn set_speed(s: State<AppState>, speed: f64) {
    s.player.set_speed(speed);
}

#[tauri::command]
pub fn set_boost(s: State<AppState>, boost: f32) {
    s.player.set_boost(boost);
}

#[tauri::command]
pub fn set_muted(s: State<AppState>, muted: bool) {
    s.player.engine.shared.muted.store(muted, std::sync::atomic::Ordering::Relaxed);
    s.player.emit_state();
}

#[tauri::command]
pub fn set_shuffle(s: State<AppState>, on: bool) {
    s.player.set_shuffle(on);
}

#[tauri::command]
pub fn set_repeat(s: State<AppState>, mode: Repeat, times: Option<u32>) {
    s.player.set_repeat(mode, times);
}

#[tauri::command]
pub fn get_player_state(s: State<AppState>) -> PlayerState {
    s.player.state()
}

#[tauri::command]
pub fn get_queue(s: State<AppState>) -> QueueView {
    s.player.queue_view()
}

#[tauri::command]
pub fn add_to_queue(s: State<AppState>, ids: Vec<i64>, place: Place) {
    s.player.add(&ids, place);
}

#[tauri::command]
pub fn move_in_queue(s: State<AppState>, from: usize, to: usize) {
    s.player.shift(from, to);
}

#[tauri::command]
pub fn prioritize_in_queue(s: State<AppState>, index: usize, top: bool) {
    s.player.prioritize(index, top);
}

/// Moves the songs' files to the Recycle Bin and takes them out of Crate.
#[tauri::command(async)]
pub fn delete_songs(s: State<AppState>, ids: Vec<i64>) -> R<usize> {
    let (done, errors) = crate::delete_songs(&s.lib, &s.player, &ids);
    (s.on_library_changed)();
    let _ = s.site_tx.send(crate::site::Job::Auto);
    match errors.first() {
        Some(e) => Err(e.clone()),
        None => Ok(done),
    }
}

// ---------------- your site ----------------

#[tauri::command(async)]
pub fn get_site(s: State<AppState>) -> crate::site::SiteInfo {
    crate::site::info(&s.lib)
}

/// Checks the address and key before keeping them. The key goes to Windows' own password store.
#[tauri::command(async)]
pub fn set_site(s: State<AppState>, url: String, key: String) -> R<()> {
    crate::site::connect(&s.lib, &url, &key)?;
    let _ = s.site_tx.send(crate::site::Job::Check);
    Ok(())
}

#[tauri::command(async)]
pub fn forget_site(s: State<AppState>) {
    crate::site::disconnect(&s.lib);
}

#[tauri::command]
pub fn send_to_site(s: State<AppState>) {
    let _ = s.site_tx.send(crate::site::Job::Send);
}

// ---------------- what you enjoy ----------------

/// The songs you seem to enjoy most, with how much compared to the first.
#[tauri::command(async)]
pub fn get_favorites(s: State<AppState>) -> R<Vec<(i64, f64)>> {
    let all = s.lib.db.all_tracks().map_err(e)?;
    let mut list: Vec<(i64, f64)> = crate::suggest::taste(&all, &s.lib.db.habits()).into_iter().filter(|x| x.1 >= 1.0).collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    list.truncate(5);
    let most = list.first().map_or(1.0, |x| x.1);
    Ok(list.into_iter().map(|(id, v)| (id, v / most)).collect())
}

#[tauri::command(async)]
pub fn forget_habits(s: State<AppState>) {
    s.lib.db.forget_habits();
}

#[tauri::command]
pub fn jump_queue(s: State<AppState>, index: usize) {
    s.player.jump(index);
}

#[tauri::command]
pub fn remove_from_queue(s: State<AppState>, index: usize) {
    s.player.remove_upcoming(index);
}

#[tauri::command]
pub fn get_eq(s: State<AppState>) -> EqSettings {
    s.player.engine.shared.eq.get()
}

#[tauri::command]
pub fn set_eq(s: State<AppState>, settings: EqSettings) {
    s.player.engine.shared.eq.set(&settings);
    if let Ok(json) = serde_json::to_string(&settings) {
        s.lib.db.set_setting("eq", &json);
    }
}

#[tauri::command]
pub fn get_spectrum(s: State<AppState>) -> Spectrum {
    s.player.engine.shared.analysis.spectrum(s.player.engine.sample_rate())
}

// ---------------- playlists ----------------

#[tauri::command(async)]
pub fn get_playlists(s: State<AppState>) -> R<Vec<Playlist>> {
    s.lib.db.playlists().map_err(e)
}

#[tauri::command(async)]
pub fn create_playlist(s: State<AppState>, name: String, ids: Vec<i64>) -> R<i64> {
    s.lib.db.create_playlist(&name, &ids).map_err(e)
}

#[tauri::command(async)]
pub fn rename_playlist(s: State<AppState>, id: i64, name: String) -> R<()> {
    s.lib.db.rename_playlist(id, &name).map_err(e)
}

#[tauri::command(async)]
pub fn delete_playlist(s: State<AppState>, id: i64) -> R<()> {
    s.lib.db.delete_playlist(id).map_err(e)
}

#[tauri::command(async)]
pub fn add_to_playlist(s: State<AppState>, id: i64, ids: Vec<i64>) -> R<()> {
    let mut cur = s.lib.db.playlist_track_ids(id).map_err(e)?;
    for id in &ids {
        s.lib.db.learn(*id, "added", 1.0);
    }
    cur.extend(ids);
    s.lib.db.set_playlist_tracks(id, &cur).map_err(e)
}

#[tauri::command(async)]
pub fn set_playlist_tracks(s: State<AppState>, id: i64, ids: Vec<i64>) -> R<()> {
    s.lib.db.set_playlist_tracks(id, &ids).map_err(e)
}

// ---------------- discovery ----------------

#[tauri::command]
pub async fn get_lyrics(app: AppHandle, id: i64) -> R<Lyrics> {
    use tauri::Manager;
    let st = app.state::<AppState>();
    let lib = st.lib.clone();
    let online = lib.db.setting("online_lookup").map(|v| v != "0").unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        let t = lib.db.track(id).map_err(e)?.ok_or("not found")?;
        Ok(crate::lyrics::get(&lib.db, &t, online))
    })
    .await
    .map_err(e)?
}

/// What each line of a song's lyrics means in English, for lines in another script.
#[tauri::command]
pub async fn get_translation(app: AppHandle, id: i64) -> R<std::collections::HashMap<String, String>> {
    use tauri::Manager;
    let lib = app.state::<AppState>().lib.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let online = lib.db.setting("online_lookup").map(|v| v != "0").unwrap_or(true);
        let t = lib.db.track(id).map_err(e)?.ok_or("not found")?;
        Ok(crate::translate::get(&lib.db, &crate::lyrics::get(&lib.db, &t, online), online))
    })
    .await
    .map_err(e)?
}

#[tauri::command(async)]
pub fn get_home(s: State<AppState>) -> R<Vec<Section>> {
    let all = s.lib.db.all_tracks().map_err(e)?;
    let plays = s.lib.db.recent_plays(2000).map_err(e)?;
    Ok(crate::suggest::home(&all, &crate::suggest::taste(&all, &s.lib.db.habits()), &plays, now()))
}

#[tauri::command(async)]
pub fn get_radio(s: State<AppState>, id: i64) -> R<Vec<i64>> {
    let all = s.lib.db.all_tracks().map_err(e)?;
    let plays = s.lib.db.recent_plays(5000).map_err(e)?;
    let seed = all.iter().find(|t| t.id == id).ok_or("not found")?;
    let co = crate::suggest::coplay(&plays, id);
    Ok(crate::suggest::radio(seed, &all, &crate::suggest::taste(&all, &s.lib.db.habits()), &co, 60, now() as u64))
}

// ---------------- settings & system ----------------

#[tauri::command]
pub fn get_settings(s: State<AppState>) -> HashMap<String, String> {
    let mut m = s.lib.db.all_settings();
    m.remove("session");
    m.retain(|k, _| !k.starts_with("site_") || k == "site_auto");
    m
}

#[tauri::command]
pub fn set_setting(s: State<AppState>, key: String, value: String) {
    // The address your key goes to only changes in set_site, together with the key.
    if key.starts_with("site_") && key != "site_auto" {
        return;
    }
    s.lib.db.set_setting(&key, &value);
    s.player.apply_setting(&key);
    if key == "online_lookup" && value != "0" {
        let _ = s.identify_tx.send(());
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outputs {
    devices: Vec<String>,
    /// What Windows uses by default.
    default: Option<String>,
    /// The saved choice; `None` follows the default.
    selected: Option<String>,
    /// What is playing right now. Differs from `selected` while that device is unplugged.
    active: Option<String>,
}

#[tauri::command(async)]
pub fn get_outputs(s: State<AppState>) -> Outputs {
    Outputs {
        devices: output::output_names(),
        default: output::default_name(),
        selected: s.lib.db.setting("output_device").filter(|v| !v.is_empty()),
        active: s.player.engine.shared.output.lock().clone(),
    }
}

#[tauri::command(async)]
pub fn set_output(s: State<AppState>, device: Option<String>) -> R<()> {
    s.player.engine.select_output(device.clone())?;
    s.lib.db.set_setting("output_device", &device.unwrap_or_default());
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    ffmpeg: bool,
    sample_rate: u32,
    data_dir: String,
}

#[tauri::command(async)]
pub fn system_info(s: State<AppState>) -> R<SystemInfo> {
    Ok(SystemInfo {
        ffmpeg: crate::audio::source::ffmpeg_available(),
        sample_rate: s.player.engine.sample_rate(),
        data_dir: s.data_dir.to_string_lossy().to_string(),
    })
}

/// Must be async: building a window from a synchronous command deadlocks on Windows.
#[tauri::command]
pub async fn toggle_mini(app: AppHandle) {
    crate::toggle_mini(&app);
}

#[tauri::command]
pub async fn quit_app(app: AppHandle) {
    crate::quit(&app);
}
