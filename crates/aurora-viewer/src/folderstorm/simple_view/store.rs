//! What an account keeps of Simple view: one file of its own folder, beside
//! `interface.json` (`settings/interface_account.rs`), so that the other
//! accounts of the PC, and another viewer open on one of them, are never
//! touched. It holds no chat, place nor person, and nothing of it is sent.
//!
//! A file that cannot be read is the full viewer: nobody is left between
//! the two views.

use crate::settings::{ChatThumbnails, interface_account::Account as Interface};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "simple_view.json";

/// The logins of a new account that ask which view it wants, until it
/// answers.
pub const OFFERS: u8 = 2;

/// The amount proposed with "Don't ask again" (L$).
pub const PAY_LIMIT: i32 = 250;

/// The windows Simple view closes, as they were.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Windows {
    pub people: bool,
    pub minimap: bool,
    pub conversations: bool,
}

/// What the full viewer gets back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The bars: buttons, base, selected and previous interface, lock.
    pub interface: Interface,
    #[serde(default)]
    pub windows: Windows,
    /// Where the open conversations showed (Preferences › Chat).
    #[serde(default)]
    pub thumbnails: ChatThumbnails,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// Simple view is on.
    pub simple: bool,
    /// The logins that may still ask which view the account wants.
    pub offers: u8,
    /// `Shown::pay_limit`.
    #[serde(deserialize_with = "limit", skip_serializing_if = "Option::is_none")]
    pub pay_limit: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept: Option<Kept>,
}

/// An amount no payment can have is no limit: every payment is confirmed.
fn limit<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<i32>, D::Error> {
    Ok(Option::<i32>::deserialize(d)?.filter(|limit| *limit > 0))
}

impl Saved {
    /// An account this viewer sees for the first time.
    pub fn first_use() -> Self {
        Self {
            offers: OFFERS,
            ..Default::default()
        }
    }

    /// The account chose its view: it is not asked again.
    pub fn chosen(&mut self, simple: bool) {
        self.simple = simple;
        self.offers = 0;
    }
}

/// The state of the account whose folder is `dir`, at its login, before its
/// interface is first written: an account with neither file is new to this
/// viewer. A save still under way (a logout followed at once by a login) is
/// waited for, as for the other files read back (saves.rs).
pub fn open(dir: &Path) -> Saved {
    let path = dir.join(FILE);
    let interface = dir.join(crate::settings::interface_account::FILE);
    crate::saves::wait_for(&path, crate::saves::BEFORE_READ);
    crate::saves::wait_for(&interface, crate::saves::BEFORE_READ);
    match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            log::warn!("simple view: {} cannot be read ({e}), the full viewer is used", path.display());
            Saved::default()
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !interface.exists() => Saved::first_use(),
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::warn!("simple view: {} cannot be read ({e}), the full viewer is used", path.display());
            }
            Saved::default()
        }
    }
}

/// Hands the state to the save thread, on the disk before it replaces the
/// older one (`atomic_file::write`, as for `interface.json`).
pub fn save(path: PathBuf, saved: &Saved) {
    let saved = saved.clone();
    crate::saves::replace(path.clone(), move || {
        if let Err(e) = write(&path, &saved) {
            log::warn!("simple view: {e}");
        }
    });
}

fn write(path: &Path, saved: &Saved) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(saved).map_err(|e| format!("cannot encode the view: {e}"))?;
    crate::atomic_file::write(path, &bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
