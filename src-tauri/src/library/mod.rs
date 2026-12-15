pub mod art;
pub mod db;
pub mod names;
pub mod scan;
pub mod tags;

use crossbeam_channel::{unbounded, Receiver, Sender};
use notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub struct Library {
    pub db: db::Db,
    pub art: art::ArtStore,
}

impl Library {
    pub fn open(data_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        let db = db::Db::open(&data_dir.join("crate.db")).map_err(|e| e.to_string())?;
        Ok(Self { db, art: art::ArtStore::new(data_dir.join("art")) })
    }
}

#[derive(Debug, Clone)]
pub enum ScanJob {
    Folder(i64),
    All,
    Files(Vec<PathBuf>),
}

pub type ProgressFn = Arc<dyn Fn(scan::ScanProgress) + Send + Sync>;
pub type DoneFn = Arc<dyn Fn() + Send + Sync>;

/// One background thread that runs scans in order, merging duplicate requests.
pub fn spawn_scanner(lib: Arc<Library>, progress: ProgressFn, done: DoneFn) -> Sender<ScanJob> {
    let (tx, rx): (Sender<ScanJob>, Receiver<ScanJob>) = unbounded();
    std::thread::Builder::new()
        .name("scanner".into())
        .spawn(move || {
            while let Ok(first) = rx.recv() {
                std::thread::sleep(Duration::from_millis(150));
                let mut jobs = vec![first];
                jobs.extend(rx.try_iter());
                let mut folders: HashSet<i64> = HashSet::new();
                let mut files: Vec<PathBuf> = vec![];
                let mut all = false;
                for j in jobs {
                    match j {
                        ScanJob::All => all = true,
                        ScanJob::Folder(id) => {
                            folders.insert(id);
                        }
                        ScanJob::Files(f) => files.extend(f),
                    }
                }
                let list = lib.db.folders().unwrap_or_default();
                for f in list.iter().filter(|f| all || folders.contains(&f.id)) {
                    let root = PathBuf::from(&f.path);
                    if root.is_dir() {
                        scan::scan_folder(&lib, f.id, &root, &*progress);
                    }
                }
                if all {
                    scan::prune_loose(&lib);
                }
                if !files.is_empty() {
                    progress(scan::ScanProgress { scanning: true, done: 0, total: files.len(), folder: String::new() });
                    scan::scan_files(&lib, &files);
                }
                progress(scan::ScanProgress::default());
                done();
            }
        })
        .expect("spawn scanner");
    tx
}

/// Watches every library folder and requests a rescan when something changes.
pub struct Watcher {
    inner: Mutex<Option<Debouncer<notify::RecommendedWatcher>>>,
}

impl Watcher {
    pub fn new() -> Self {
        Self { inner: Mutex::new(None) }
    }

    pub fn rewatch(&self, lib: &Library, scan_tx: Sender<ScanJob>) {
        let folders = lib.db.folders().unwrap_or_default();
        let roots: Vec<(i64, PathBuf)> = folders.iter().map(|f| (f.id, PathBuf::from(&f.path))).collect();
        let roots_cb = roots.clone();
        let debouncer = new_debouncer(Duration::from_secs(2), move |res: DebounceEventResult| {
            if let Ok(events) = res {
                let mut ids = HashSet::new();
                for e in events {
                    if let Some((id, _)) = roots_cb.iter().find(|(_, r)| e.path.starts_with(r)) {
                        ids.insert(*id);
                    }
                }
                for id in ids {
                    let _ = scan_tx.send(ScanJob::Folder(id));
                }
            }
        });
        match debouncer {
            Ok(mut d) => {
                for (_, root) in &roots {
                    if let Err(e) = d.watcher().watch(root, RecursiveMode::Recursive) {
                        log::warn!("cannot watch {}: {e}", root.display());
                    }
                }
                *self.inner.lock() = Some(d);
            }
            Err(e) => log::warn!("file watcher unavailable: {e}"),
        }
    }
}
