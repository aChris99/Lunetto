//! Persisted settings: one JSON file, versioned, replaced atomically, saved with a debounce.
//!
//! # Versioning policy
//! * `CONFIG_VERSION` is bumped only for **breaking** changes. Additive changes (a new optional field
//!   or section) keep the version, because every struct uses `#[serde(default)]`.
//! * Older file (or no `version` field, treated as 0): run the migration chain in `migrate`, after
//!   copying the original to `config.json.pre-migration-vN.bak`.
//! * Newer file (written by a newer build): never modified. A copy is kept as `config.json.vN.bak`,
//!   the app runs on in-memory defaults, and saving is disabled (`read_only`). Data we do not
//!   understand is never overwritten.
//! * Unknown fields in a file of the current version are preserved across load and save.
//! * Unreadable or invalid file: quarantined as `config.json.corrupt`; the last good copy
//!   `config.json.bak` is tried; otherwise defaults.
//!
//! # Write serialization
//! Writes come from two places: the background saver thread (debounced) and `save_now()` (on exit).
//! A dedicated write lock serializes the *whole* operation (serialize the current state, back up the
//! previous file, replace it), so two writers can never interleave and the writer that runs last always
//! writes the newest state. Every temporary file also has a unique name (process id plus a counter), so
//! even writes that did overlap could not share one. Leftover temp files from a crash are removed at startup.
//!
//! This module knows nothing about Tauri, so it can be tested on its own.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Sender},
        Arc, Mutex, MutexGuard,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const CONFIG_VERSION: u32 = 1;
const SAVE_DEBOUNCE: Duration = Duration::from_millis(400);
const MAX_COORDINATE: u32 = 1_000_000;
const MAX_DIMENSION: f64 = 16_384.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowState {
    /// Outer position in physical pixels (global desktop coordinates).
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// Logical size. Only meaningful for resizable windows.
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// User intent: should this window be shown? Never changed by transient states such as group minimize.
    pub visible: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self { x: None, y: None, width: None, height: None, visible: true, extra: BTreeMap::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub windows: BTreeMap<String, WindowState>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self { version: CONFIG_VERSION, windows: BTreeMap::new(), extra: BTreeMap::new() }
    }
}

impl AppConfig {
    /// Drops values that cannot be right (hand-edited or damaged files) instead of trusting them.
    fn sanitize(&mut self) {
        let dimension_ok = |v: &f64| v.is_finite() && (1.0..=MAX_DIMENSION).contains(v);
        for state in self.windows.values_mut() {
            state.width = state.width.filter(dimension_ok);
            state.height = state.height.filter(dimension_ok);
            let far = |v: Option<i32>| v.map_or(false, |v| v.unsigned_abs() > MAX_COORDINATE);
            if far(state.x) || far(state.y) {
                state.x = None;
                state.y = None;
            }
        }
    }
}

// ---------------------------------------------------------------- loading

enum Candidate {
    Missing,
    Invalid(String),
    TooNew(u64),
    Valid { config: AppConfig, migrated_from: Option<u32> },
}

pub struct Loaded {
    pub config: AppConfig,
    pub read_only: bool,
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn read_candidate(path: &Path) -> Candidate {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Candidate::Missing,
        Err(err) => return Candidate::Invalid(format!("unreadable: {err}")),
    };
    let mut value: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(err) => return Candidate::Invalid(format!("not valid JSON: {err}")),
    };
    if !value.is_object() {
        return Candidate::Invalid("top-level value is not an object".into());
    }
    let version = match value.get("version") {
        None => 0, // written before versioning existed
        Some(v) => match v.as_u64() {
            Some(n) => n,
            None => return Candidate::Invalid("\"version\" is not a non-negative integer".into()),
        },
    };
    if version > u64::from(CONFIG_VERSION) {
        return Candidate::TooNew(version);
    }
    let from = version as u32;
    if let Err(err) = migrate(&mut value, from) {
        return Candidate::Invalid(err);
    }
    match serde_json::from_value::<AppConfig>(value) {
        Ok(mut config) => {
            config.sanitize();
            Candidate::Valid { config, migrated_from: (from < CONFIG_VERSION).then_some(from) }
        }
        Err(err) => Candidate::Invalid(format!("unexpected structure: {err}")),
    }
}

/// Upgrades `value` in place from version `from` to `CONFIG_VERSION`, one step at a time.
fn migrate(value: &mut Value, from: u32) -> Result<(), String> {
    let mut version = from;
    while version < CONFIG_VERSION {
        match version {
            // 0 -> 1: the first files had no "version" field. The shape is otherwise identical.
            0 => {}
            other => return Err(format!("no migration path from version {other}")),
        }
        version += 1;
    }
    value["version"] = Value::from(CONFIG_VERSION);
    Ok(())
}

pub fn load_config(path: &Path) -> Loaded {
    let defaults = |read_only| Loaded { config: AppConfig::default(), read_only };

    match read_candidate(path) {
        Candidate::Valid { config, migrated_from } => {
            if let Some(from) = migrated_from {
                let backup = with_suffix(path, &format!(".pre-migration-v{from}.bak"));
                if let Err(err) = fs::copy(path, &backup) {
                    eprintln!("[config] could not back up before migration: {err}");
                }
                eprintln!("[config] migrated settings from version {from} to {CONFIG_VERSION}");
            }
            Loaded { config, read_only: false }
        }
        Candidate::TooNew(version) => {
            eprintln!(
                "[config] {} was written by a newer version ({version} > {CONFIG_VERSION}); \
                 leaving it untouched and not saving settings in this session",
                path.display()
            );
            let _ = fs::copy(path, with_suffix(path, &format!(".v{version}.bak")));
            defaults(true)
        }
        Candidate::Missing => restore_from_backup(path).unwrap_or_else(|| defaults(false)),
        Candidate::Invalid(reason) => {
            eprintln!("[config] {} is unusable ({reason}); quarantining it", path.display());
            let _ = fs::rename(path, with_suffix(path, ".corrupt"));
            restore_from_backup(path).unwrap_or_else(|| defaults(false))
        }
    }
}

fn restore_from_backup(path: &Path) -> Option<Loaded> {
    match read_candidate(&with_suffix(path, ".bak")) {
        Candidate::Valid { config, .. } => {
            eprintln!("[config] restored settings from the last good backup");
            Some(Loaded { config, read_only: false })
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- writing

/// Replaces `path` with `bytes`: write a temp file in the same directory, flush it to disk, then rename it
/// over the destination.
///
/// `std::fs::rename` already replaces an existing destination on Windows and Unix (MoveFileExW with
/// SetFileInformationByHandle fallback). The real Windows failure mode is a *transient* refusal
/// (ERROR_ACCESS_DENIED / SHARING_VIOLATION) when another process, typically antivirus, the search
/// indexer, a backup tool or a text editor, holds the destination open without FILE_SHARE_DELETE.
/// That case is retried with a short backoff; a failure is reported and the next save tries again.
fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = temp_path(path);
    {
        let mut file = File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    if let Err(err) = replace_file(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        if let Ok(dir) = File::open(dir) {
            let _ = dir.sync_all(); // make the rename itself durable
        }
    }
    Ok(())
}

/// A temp file name that is unique per call: `<file>.<pid>-<counter>.tmp`.
fn temp_path(path: &Path) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    with_suffix(path, &format!(".{}-{n}.tmp", std::process::id()))
}

/// Removes temp files left behind by a crash. Files younger than a minute are kept, in case a second
/// instance of the app is writing right now.
fn cleanup_stale_temp_files(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else { return };
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(file_name) = file_name.to_str() else { continue };
        let ours = file_name.starts_with(&format!("{name}.")) && file_name.ends_with(".tmp");
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .map_or(false, |age| age > Duration::from_secs(60));
        if ours && stale {
            let _ = fs::remove_file(entry.path());
        }
    }
}

const REPLACE_ATTEMPTS: u32 = 8;

fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    let mut delay = Duration::from_millis(15);
    let mut attempt = 1;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) if attempt < REPLACE_ATTEMPTS && is_transient(&err) => {
                thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(250));
                attempt += 1;
            }
            Err(err) => return Err(err),
        }
    }
}

#[cfg(windows)]
fn is_transient(err: &io::Error) -> bool {
    // 5 = ERROR_ACCESS_DENIED, 32 = ERROR_SHARING_VIOLATION, 33 = ERROR_LOCK_VIOLATION
    matches!(err.raw_os_error(), Some(5 | 32 | 33))
}

#[cfg(not(windows))]
fn is_transient(_err: &io::Error) -> bool {
    false
}

// ---------------------------------------------------------------- store

struct Inner {
    path: PathBuf,
    read_only: bool,
    config: Mutex<AppConfig>,
    /// Held for the entire write operation (serialize, back up, replace). `config` is only locked briefly
    /// inside it and never the other way round, so the two locks cannot deadlock.
    write_lock: Mutex<()>,
    /// Test hook: runs inside `write()` right after the state was serialized, so a test can freeze a writer
    /// at the exact point where an unserialized implementation would go wrong.
    #[cfg(test)]
    pause_after_serialize: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, AppConfig> {
        self.config.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self) {
        if self.read_only {
            return;
        }
        let _write = self.write_lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // Serialize *inside* the write lock, so a slow writer can never overwrite newer state with older.
        let json = match serde_json::to_string_pretty(&*self.lock()) {
            Ok(json) => json,
            Err(err) => return eprintln!("[config] could not serialize settings: {err}"),
        };
        #[cfg(test)]
        {
            let hook = self.pause_after_serialize.lock().unwrap_or_else(|p| p.into_inner()).clone();
            if let Some(hook) = hook {
                hook();
            }
        }
        self.back_up_current_file();
        if let Err(err) = atomic_write(&self.path, json.as_bytes()) {
            eprintln!("[config] could not write {}: {err}", self.path.display());
        }
    }

    /// Keeps the previous good file as `config.json.bak` (fallback for `load_config`). The backup is itself
    /// written to a unique temp file and renamed, so a crash cannot leave a half-written backup.
    fn back_up_current_file(&self) {
        if !self.path.exists() {
            return;
        }
        let backup = with_suffix(&self.path, ".bak");
        let tmp = temp_path(&backup);
        if fs::copy(&self.path, &tmp).is_ok() && replace_file(&tmp, &backup).is_ok() {
            return;
        }
        let _ = fs::remove_file(&tmp);
    }
}

pub struct ConfigStore {
    inner: Arc<Inner>,
    dirty: Option<Sender<()>>,
    worker: Option<JoinHandle<()>>,
}

impl ConfigStore {
    pub fn load(path: PathBuf) -> Self {
        cleanup_stale_temp_files(&path);
        let Loaded { config, read_only } = load_config(&path);
        let inner = Arc::new(Inner { path, read_only, config: Mutex::new(config),
            write_lock: Mutex::new(()),
            #[cfg(test)]
            pause_after_serialize: Mutex::new(None),
        });
        let (dirty, signal) = mpsc::channel::<()>();

        // Saver thread: wait for a change, wait for 400 ms of quiet, then write once.
        let saver = Arc::clone(&inner);
        let worker = thread::Builder::new()
            .name("config-saver".into())
            .spawn(move || {
                while signal.recv().is_ok() {
                    while signal.recv_timeout(SAVE_DEBOUNCE).is_ok() {}
                    saver.write();
                }
            })
            .expect("failed to start the config saver thread");

        Self { inner, dirty: Some(dirty), worker: Some(worker) }
    }

    /// A copy of the saved state for a window (defaults if none was saved).
    pub fn window_state(&self, label: &str) -> WindowState {
        self.inner.lock().windows.get(label).cloned().unwrap_or_default()
    }

    pub fn update_window(&self, label: &str, change: impl FnOnce(&mut WindowState)) {
        change(self.inner.lock().windows.entry(label.to_owned()).or_default());
        if let Some(dirty) = &self.dirty {
            let _ = dirty.send(());
        }
    }

    /// Synchronous flush, used on exit.
    pub fn save_now(&self) {
        self.inner.write();
    }

    /// Flushes synchronously, then drops the store (which also waits for the saver thread to finish).
    #[cfg(test)]
    fn save_now_and_drop(self) {
        self.save_now();
    }

    #[allow(dead_code)] // surfaced in the UI in a later phase
    pub fn is_read_only(&self) -> bool {
        self.inner.read_only
    }
}

impl Drop for ConfigStore {
    /// Stops the saver thread after it has written any pending change, so dropping the store flushes it.
    fn drop(&mut self) {
        drop(self.dirty.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir()
                .join(format!("lunetto-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn file(&self) -> PathBuf {
            self.0.join("config.json")
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> =
                fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            names
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn repeated_saves_replace_an_existing_file() {
        let dir = TempDir::new();
        let path = dir.file();
        for i in 0..300 {
            let body = format!("{{\"n\":{i}}}");
            atomic_write(&path, body.as_bytes()).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), body);
        }
        assert_eq!(dir.names(), vec!["config.json"], "no temp files may be left behind");
    }

    #[cfg(windows)]
    #[test]
    fn destination_held_open_is_retried_until_released() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = TempDir::new();
        let path = dir.file();
        fs::write(&path, b"old").unwrap();
        // FILE_SHARE_READ only: without FILE_SHARE_DELETE the file cannot be replaced while this handle lives.
        let holder = fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            drop(holder);
        });
        atomic_write(&path, b"new").unwrap();
        release.join().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[test]
    fn temp_names_are_unique_per_call() {
        let path = PathBuf::from("dir/config.json");
        let names: std::collections::BTreeSet<PathBuf> = (0..1000).map(|_| temp_path(&path)).collect();
        assert_eq!(names.len(), 1000);
        assert!(names.iter().all(|n| n.to_string_lossy().ends_with(".tmp")));
    }

    #[test]
    fn stale_temp_files_are_removed_and_fresh_ones_kept() {
        let dir = TempDir::new();
        let stale = dir.0.join("config.json.111-0.tmp");
        let fresh = dir.0.join("config.json.222-0.tmp");
        let unrelated = dir.0.join("other.tmp");
        for f in [&stale, &fresh, &unrelated] {
            fs::write(f, b"x").unwrap();
        }
        let an_hour_ago = std::time::SystemTime::now() - Duration::from_secs(3600);
        fs::OpenOptions::new().write(true).open(&stale).unwrap().set_modified(an_hour_ago).unwrap();
        let _store = ConfigStore::load(dir.file());
        assert!(!stale.exists(), "stale temp file should be removed");
        assert!(fresh.exists(), "a fresh temp file might belong to another running instance");
        assert!(unrelated.exists(), "files that are not ours are never touched");
    }

    /// Stress test (a smoke detector for torn files, not a proof of the lock): many threads save at once (each also
    /// triggers the debounced background saver) while a reader keeps opening the file. Every successful read must be a complete, valid document, and the final file must
    /// contain every writer's last value. No temp files may remain.
    #[test]
    fn concurrent_saves_are_serialized_and_never_tear() {
        use std::sync::atomic::AtomicBool;
        const WRITERS: usize = 8;
        const ROUNDS: usize = 25;
        let dir = TempDir::new();
        let path = dir.file();
        let store = Arc::new(ConfigStore::load(path.clone()));

        let stop = Arc::new(AtomicBool::new(false));
        let reader = {
            let (path, stop) = (path.clone(), Arc::clone(&stop));
            thread::spawn(move || {
                let mut torn = 0u32;
                while !stop.load(Ordering::Relaxed) {
                    // A read can fail while the file is being swapped on Windows; only successful reads count.
                    if let Ok(text) = fs::read_to_string(&path) {
                        if serde_json::from_str::<Value>(&text).is_err() {
                            torn += 1;
                        }
                    }
                }
                torn
            })
        };

        let pad = "x".repeat(16 * 1024); // 8 windows x 16 KB: big enough that a torn write would be visible
        let writers: Vec<_> = (0..WRITERS)
            .map(|t| {
                let (store, pad) = (Arc::clone(&store), pad.clone());
                thread::spawn(move || {
                    for round in 0..ROUNDS {
                        store.update_window(&format!("w{t}"), |s| {
                            s.x = Some(round as i32);
                            s.extra.insert("pad".into(), Value::String(pad.clone()));
                        });
                        store.save_now();
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
        stop.store(true, Ordering::Relaxed);
        assert_eq!(reader.join().unwrap(), 0, "a reader saw a partially written file");

        Arc::try_unwrap(store).ok().expect("no other owners").save_now_and_drop();
        let saved = load_config(&path).config;
        for t in 0..WRITERS {
            assert_eq!(saved.windows[&format!("w{t}")].x, Some(ROUNDS as i32 - 1), "writer {t} lost its last update");
        }
        let backup: Value = serde_json::from_str(&fs::read_to_string(with_suffix(&path, ".bak")).unwrap()).unwrap();
        assert!(backup.get("version").is_some(), "the backup must be a complete document too");
        assert_eq!(dir.names(), vec!["config.json", "config.json.bak"], "no temp files may remain");
    }

    /// Deterministic check of the write lock. Writer A serializes the OLD state and is frozen right there.
    /// Writer B then writes the NEW state. Without a lock B finishes first and A, resuming, overwrites the
    /// file with OLD. With the lock B must wait for A, then serializes NEW itself. This test fails if the
    /// lock (or serializing inside it) is removed.
    #[test]
    fn a_slow_writer_cannot_overwrite_newer_state_with_older() {
        use std::sync::atomic::AtomicBool;
        let dir = TempDir::new();
        let path = dir.file();
        let store = ConfigStore::load(path.clone());
        let inner = Arc::clone(&store.inner);
        // Mutate directly (no change signal), so the background saver does not interfere.
        inner.lock().windows.entry("main".into()).or_default().x = Some(1);

        let (entered_tx, entered_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let release_rx = Mutex::new(release_rx);
        let first = AtomicBool::new(true);
        *inner.pause_after_serialize.lock().unwrap() = Some(Arc::new(move || {
            if first.swap(false, Ordering::SeqCst) {
                entered_tx.send(()).unwrap();
                let _ = release_rx.lock().unwrap().recv();
            }
        }));

        let writer_a = {
            let inner = Arc::clone(&inner);
            thread::spawn(move || inner.write())
        };
        entered_rx.recv().unwrap(); // A has serialized x=1 and is frozen

        inner.lock().windows.entry("main".into()).or_default().x = Some(2);
        let writer_b = {
            let inner = Arc::clone(&inner);
            thread::spawn(move || inner.write())
        };
        thread::sleep(Duration::from_millis(300)); // B either finished (no lock) or is waiting for A (lock)
        release_tx.send(()).unwrap();
        writer_a.join().unwrap();
        writer_b.join().unwrap();

        assert_eq!(load_config(&path).config.windows["main"].x, Some(2), "an older write overwrote newer state");
    }

    /// Stress variant: a save_now() racing the background saver ends with the newest state.
    /// (A smoke test; the deterministic test above is the one that proves the lock.)
    #[test]
    fn save_now_racing_the_background_saver_ends_with_the_newest_state() {
        let dir = TempDir::new();
        let path = dir.file();
        let store = Arc::new(ConfigStore::load(path.clone()));

        let updater = {
            let store = Arc::clone(&store);
            thread::spawn(move || {
                for i in 0..300 {
                    store.update_window("main", |s| s.x = Some(i));
                    if i % 50 == 0 {
                        thread::sleep(Duration::from_millis(450)); // let the debounced saver fire mid-run
                    }
                }
            })
        };
        let flusher = {
            let store = Arc::clone(&store);
            thread::spawn(move || {
                for _ in 0..40 {
                    store.save_now();
                    thread::sleep(Duration::from_millis(5));
                }
            })
        };
        updater.join().unwrap();
        flusher.join().unwrap();

        store.update_window("main", |s| s.x = Some(999));
        Arc::try_unwrap(store).ok().expect("no other owners").save_now_and_drop();
        assert_eq!(load_config(&path).config.windows["main"].x, Some(999));
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = TempDir::new();
        let loaded = load_config(&dir.file());
        assert!(!loaded.read_only);
        assert_eq!(loaded.config.version, CONFIG_VERSION);
        assert!(loaded.config.windows.is_empty());
    }

    #[test]
    fn store_round_trips_window_state() {
        let dir = TempDir::new();
        let store = ConfigStore::load(dir.file());
        store.update_window("playlist", |s| {
            s.x = Some(-120);
            s.y = Some(40);
            s.width = Some(512.5);
            s.height = Some(333.0);
            s.visible = false;
        });
        store.save_now();
        let again = load_config(&dir.file()).config.windows["playlist"].clone();
        assert_eq!((again.x, again.y, again.width, again.height, again.visible), (Some(-120), Some(40), Some(512.5), Some(333.0), false));
    }

    #[test]
    fn unversioned_file_is_migrated_and_backed_up() {
        let dir = TempDir::new();
        fs::write(dir.file(), r#"{"windows":{"main":{"x":5,"y":6,"visible":true}}}"#).unwrap();
        let loaded = load_config(&dir.file());
        assert!(!loaded.read_only);
        assert_eq!(loaded.config.version, CONFIG_VERSION);
        assert_eq!(loaded.config.windows["main"].x, Some(5));
        assert!(dir.names().contains(&"config.json.pre-migration-v0.bak".to_string()), "{:?}", dir.names());
    }

    #[test]
    fn newer_file_is_never_overwritten() {
        let dir = TempDir::new();
        let original = r#"{"version":99,"windows":{},"future":true}"#;
        fs::write(dir.file(), original).unwrap();
        let store = ConfigStore::load(dir.file());
        assert!(store.is_read_only());
        store.update_window("main", |s| s.x = Some(1));
        store.save_now();
        assert_eq!(fs::read_to_string(dir.file()).unwrap(), original);
        assert!(dir.names().contains(&"config.json.v99.bak".to_string()), "{:?}", dir.names());
    }

    #[test]
    fn corrupt_file_is_quarantined() {
        let dir = TempDir::new();
        fs::write(dir.file(), "garbage").unwrap();
        let loaded = load_config(&dir.file());
        assert!(!loaded.read_only && loaded.config.windows.is_empty());
        assert!(!dir.file().exists());
        assert!(dir.names().contains(&"config.json.corrupt".to_string()));
    }

    #[test]
    fn corrupt_file_is_restored_from_the_backup() {
        let dir = TempDir::new();
        fs::write(with_suffix(&dir.file(), ".bak"), r#"{"version":1,"windows":{"main":{"x":9,"y":9,"visible":true}}}"#).unwrap();
        fs::write(dir.file(), "{ not json").unwrap();
        assert_eq!(load_config(&dir.file()).config.windows["main"].x, Some(9));
    }

    #[test]
    fn unknown_fields_survive_a_save() {
        let dir = TempDir::new();
        fs::write(
            dir.file(),
            r#"{"version":1,"future_section":{"a":1},"windows":{"main":{"x":1,"y":2,"visible":true,"skin_slot":"s"}}}"#,
        )
        .unwrap();
        let store = ConfigStore::load(dir.file());
        store.update_window("main", |s| s.x = Some(3));
        store.save_now();
        let saved: Value = serde_json::from_str(&fs::read_to_string(dir.file()).unwrap()).unwrap();
        assert_eq!(saved["future_section"]["a"], 1);
        assert_eq!(saved["windows"]["main"]["skin_slot"], "s");
        assert_eq!(saved["windows"]["main"]["x"], 3);
    }

    #[test]
    fn implausible_values_are_dropped() {
        let dir = TempDir::new();
        fs::write(
            dir.file(),
            r#"{"version":1,"windows":{"playlist":{"x":2000000000,"y":5,"width":-5,"height":1e9,"visible":true}}}"#,
        )
        .unwrap();
        let state = load_config(&dir.file()).config.windows["playlist"].clone();
        assert_eq!((state.x, state.y, state.width, state.height), (None, None, None, None));
    }
}
