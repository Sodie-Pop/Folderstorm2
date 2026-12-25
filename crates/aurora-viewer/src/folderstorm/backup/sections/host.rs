//! The session host's characters (row 5.1, the host's `session-host.json`
//! in the main profile's folder): for each one its slot, its profile's
//! name, the name and colour the host shows for it, its standby and its
//! sound behind. Nothing else of that file: its windows and places belong to
//! this PC, and the controller access is given on each PC.
//!
//! The host keeps its file while it runs: an import waits until it is
//! closed (its lock is free).

use super::super::section::{Env, Exported, How, Mode, Outcome, Section, Target};
use crate::atomic_file::Published;
use ::folderstorm_session::host::{Config, SlotConfig};
use ::folderstorm_session::ipc::MAX_SLOTS;
use aurora_i18n::tr;
use serde_json::{Map, Value};
use std::path::Path;

/// What a character carries in a backup.
const KEYS: &[&str] = &["slot", "profile", "alias", "colour", "standby", "sound"];

pub struct Characters;

fn path(main: &Path) -> std::path::PathBuf {
    main.join(folderstorm_brand::SESSION_HOST_FILE)
}

/// The host's file, as the host reads it (a value of a newer build costs
/// that value only): None when there is none, an error when it is there and
/// cannot be read, which is never taken for a host without characters.
fn read(main: &Path) -> std::io::Result<Option<crate::tolerant::Read<Config>>> {
    match crate::atomic_file::read_published(&path(main)) {
        Published::Bytes(bytes) => crate::tolerant::from_slice(&bytes, folderstorm_brand::SESSION_HOST_FILE)
            .map(Some)
            .ok_or_else(|| std::io::ErrorKind::InvalidData.into()),
        Published::Absent => Ok(None),
        Published::Refused(e) => Err(e),
    }
}

/// The session host's hold on its settings folder, taken while its file is
/// changed so that none starts meanwhile. None when a host has it, or when
/// that cannot be told: the file is then left alone.
fn hold(main: &Path) -> Option<std::fs::File> {
    let file = std::fs::create_dir_all(main).and_then(|()| {
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(main.join(folderstorm_brand::SESSION_HOST_LOCK))
    });
    match file.map(|file| file.try_lock().map(|()| file)) {
        Ok(Ok(file)) => Some(file),
        Ok(Err(std::fs::TryLockError::WouldBlock)) => None,
        Ok(Err(std::fs::TryLockError::Error(e))) | Err(e) => {
            log::warn!("backup: the session host's lock was not taken ({e})");
            None
        }
    }
}

/// One character as a backup has it.
fn entry(slot: &SlotConfig) -> Value {
    match serde_json::to_value(slot) {
        Ok(Value::Object(all)) => Value::Object(all.into_iter().filter(|(k, _)| KEYS.contains(&k.as_str())).collect()),
        _ => Value::Null,
    }
}

impl Section for Characters {
    fn id(&self) -> &'static str {
        "session_host"
    }

    fn label(&self) -> String {
        tr!("fs-backup-section-session-host").to_owned()
    }

    fn export(&self, env: &Env) -> Option<Exported> {
        let config = read(env.main_config).ok()??.value;
        let list: Vec<Value> = config.slots.iter().map(entry).filter(Value::is_object).collect();
        Some(Exported::value(Value::Array(list)))
    }

    fn unreadable(&self, env: &Env) -> bool {
        read(env.main_config).is_err()
    }

    fn import(&self, target: &mut Target, value: Value, how: &How) -> Result<Outcome, String> {
        let Value::Array(items) = value else {
            return Err(tr!("fs-backup-unreadable").to_owned());
        };
        // (held until the file is written)
        let Some(_hold) = hold(target.main_config) else {
            return Err(tr!("fs-backup-host-running").to_owned());
        };
        let mut out = Outcome::default();
        let mut config = match read(target.main_config) {
            Ok(None) => Config::default(),
            Ok(Some(read)) => {
                if read.repaired() {
                    crate::tolerant::backup(&path(target.main_config));
                }
                read.value
            }
            // the characters of this PC may be in it: nothing replaces them
            Err(e) => {
                log::warn!("backup: the session host's file does not read ({e})");
                return Err(tr!("fs-backup-unreadable").to_owned());
            }
        };
        let mut incoming = Vec::new();
        for item in items {
            let Value::Object(item) = item else { continue };
            let only: Map<String, Value> = item.into_iter().filter(|(k, _)| KEYS.contains(&k.as_str())).collect();
            if let Ok(slot) = serde_json::from_value::<SlotConfig>(Value::Object(only)) {
                incoming.push(slot);
            }
        }
        let same = |a: &SlotConfig, b: &SlotConfig| a.profile.trim().eq_ignore_ascii_case(b.profile.trim());
        let wanted = incoming.len();
        match how.mode {
            Mode::Replace => {
                let before = std::mem::take(&mut config.slots);
                for mut slot in incoming {
                    // what this PC keeps of a character it has already
                    if let Some(mine) = before.iter().find(|m| same(m, &slot)) {
                        let mut kept = mine.clone();
                        (kept.slot, kept.alias, kept.colour, kept.standby, kept.sound) =
                            (slot.slot, slot.alias.take(), slot.colour, slot.standby, slot.sound);
                        slot = kept;
                    }
                    config.slots.push(slot);
                }
            }
            Mode::Merge => {
                for mut slot in incoming {
                    if config.slots.iter().any(|m| same(m, &slot)) {
                        continue;
                    }
                    if config.slots.iter().any(|m| m.slot == slot.slot) {
                        let Some(free) = (0..MAX_SLOTS as u8).find(|n| !config.slots.iter().any(|m| m.slot == *n)) else {
                            continue;
                        };
                        slot.slot = free;
                    }
                    config.slots.push(slot);
                }
            }
        }
        let config = config.cleaned();
        let kept = config.slots.len();
        let written = serde_json::to_vec_pretty(&config)
            .map_err(std::io::Error::other)
            .and_then(|bytes| crate::atomic_file::write(&path(target.main_config), &bytes));
        if let Err(e) = written {
            log::warn!("backup: the session host's file was not written ({e})");
            return Err(tr!("fs-backup-write-failed").to_owned());
        }
        if how.mode == Mode::Replace && kept < wanted {
            out.note(tr!("fs-backup-note-limit", count = wanted - kept));
        }
        Ok(out)
    }
}
