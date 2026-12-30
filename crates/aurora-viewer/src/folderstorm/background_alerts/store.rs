//! The shared choices' file, `background-alerts.json` in the main
//! profile's folder: every character's viewer reads it, and Preferences in
//! any of them writes it. A change made in another viewer is read again
//! within a few seconds; the last one written wins.

use super::Shared;
use crate::folderstorm::small_files;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};

pub const FILE: &str = "background-alerts.json";
/// The file's name in the log.
const NAME: &str = "background alerts' shared choices";
/// How often the file is looked at for another viewer's change.
const CHECK_EVERY: Duration = Duration::from_secs(2);
/// A change is written once the edits stop for this long (a slider).
const SAVE_AFTER: Duration = Duration::from_millis(600);

/// The choices as last read or edited, and the file's state.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    value: Shared,
    /// The file's modification time when it was last read.
    stamp: Option<SystemTime>,
    checked: Option<Instant>,
    /// Edited and not written yet, since.
    edited: Option<Instant>,
    /// A write is under way: the file on the disk is older than `value`.
    writing: Arc<AtomicBool>,
}

impl Store {
    pub fn at(path: PathBuf) -> Self {
        // (refused: no stamp, so that `get` reads it again)
        let (value, stamp) = read(&path).unwrap_or_default();
        Self {
            path,
            value,
            stamp,
            checked: None,
            edited: None,
            writing: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The choices, read again when another viewer changed the file (at
    /// most every [`CHECK_EVERY`]; never over an edit not written yet).
    pub fn get(&mut self, now: Instant) -> &Shared {
        let due = self.checked.is_none_or(|at| now.saturating_duration_since(at) >= CHECK_EVERY);
        if due && self.edited.is_none() && !self.writing.load(Ordering::Acquire) {
            self.checked = Some(now);
            if modified(&self.path) != self.stamp {
                // (refused, another viewer's write perhaps: the next look)
                let Some((value, stamp)) = read(&self.path) else {
                    return &self.value;
                };
                if value != self.value {
                    log::info!("background alerts: the shared choices changed in another window");
                }
                self.value = value;
                self.stamp = stamp;
            }
        }
        &self.value
    }

    /// Edits the choices; written shortly after ([`Store::flush`]).
    pub fn set(&mut self, value: Shared, now: Instant) {
        let value = value.cleaned();
        if value != self.value {
            self.value = value;
            self.edited = Some(now);
        }
    }

    /// Whether an edit waits long enough to be written.
    pub fn due(&self, now: Instant) -> bool {
        self.edited.is_some_and(|since| now.saturating_duration_since(since) >= SAVE_AFTER)
    }

    /// Writes an edit that waits long enough, off the frame's thread.
    pub fn flush(&mut self, now: Instant) {
        if self.due(now) {
            self.save();
        }
    }

    /// The viewer closing, before the save threads are waited for: an edit
    /// made just before is written too.
    pub fn save_before_exit(&mut self) {
        if self.edited.is_some() {
            self.save();
        }
    }

    /// The edit handed to a save thread (saves.rs); refused by the disk, it
    /// is kept and tried again (`small_files`).
    fn save(&mut self) {
        self.edited = None;
        let bytes = match serde_json::to_vec_pretty(&self.value) {
            Ok(bytes) => bytes,
            Err(e) => {
                log::warn!("{NAME}: not encoded ({e})");
                return;
            }
        };
        // (a save that takes the place of one not started ends it as well)
        self.writing.store(true, Ordering::Release);
        let (path, writing) = (self.path.clone(), self.writing.clone());
        crate::saves::replace(self.path.clone(), move || {
            small_files::write(&path, NAME, bytes);
            writing.store(false, Ordering::Release);
        });
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The file's choices, or the defaults when there is none or it does not
/// parse (an older or broken file never stops the viewer; it is copied
/// aside). None when it is there and cannot be read.
fn read(path: &Path) -> Option<(Shared, Option<SystemTime>)> {
    let stamp = modified(path);
    let value = small_files::json::<Shared>(path, NAME).map(Shared::cleaned).unwrap_or_default();
    (!small_files::held(path)).then_some((value, stamp))
}

/// This installation's shared choices.
pub fn shared() -> MutexGuard<'static, Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE
        .get_or_init(|| Mutex::new(Store::at(crate::folderstorm_characters::profile::main_config_dir().join(FILE))))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
