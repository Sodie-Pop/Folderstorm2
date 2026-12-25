//! The small files read whole and written whole (an account's pinned groups,
//! voice volumes, HUD locks…), kept safe by one set of rules
//! (folderstorm/reviews/memory-crash-unsafe.md, findings 1, 2, 4 and 5):
//!
//! - a file is replaced at once (`atomic_file`), never written in place: a
//!   crash or a full disk leaves the previous one whole;
//! - a refused write is kept, read back by the next [`read`], tried again
//!   and tried once more at exit (`save_retry::OwedFiles`);
//! - a file that is there but could not be read is not taken for an absent
//!   one: nothing replaces it until it is read again ([`held`]), the rule
//!   `settings.json` follows;
//! - a file that does not parse, or only in part, is copied aside
//!   (`tolerant::backup`) before a save can replace it.
//!
//! Aurora's own files reach this module through hooks marked
//! `// Folderstorm:`.

use crate::atomic_file::Published;
use serde::de::DeserializeOwned;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The files whose write was refused, the latest bytes of each.
static OWED: crate::save_retry::OwedFiles = crate::save_retry::OwedFiles::new("folderstorm-small-files", "small files");

/// The files that are there and could not be read: not replaced.
static HELD: parking_lot::Mutex<BTreeSet<PathBuf>> = parking_lot::Mutex::new(BTreeSet::new());

/// The bytes of the file at `path`, after its saves under way: those still
/// owed, else the file's. None when there is none, or when it is refused:
/// it is then [`held`]. `what` names the file in the log.
pub fn read(path: &Path, what: &str) -> Option<Vec<u8>> {
    crate::saves::wait_for(path, crate::saves::BEFORE_READ);
    if let Some(bytes) = OWED.owed(path) {
        return Some(bytes);
    }
    // (a file refused the last time is not waited for again)
    let found = if held(path) {
        match std::fs::read(path) {
            Ok(bytes) => Published::Bytes(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Published::Absent,
            Err(e) => Published::Refused(e),
        }
    } else {
        crate::atomic_file::read_published(path)
    };
    match found {
        Published::Bytes(bytes) => {
            HELD.lock().remove(path);
            crate::disk_io::read(crate::disk_io::Origin::Other, bytes.len());
            Some(bytes)
        }
        Published::Absent => {
            HELD.lock().remove(path);
            None
        }
        Published::Refused(e) => {
            if HELD.lock().insert(path.to_owned()) {
                log::warn!("{what}: the file is there but cannot be read ({e}); it is left as it is, and changes are not saved");
            }
            None
        }
    }
}

/// The bytes [`read`] gives, for a copy of the file only (a settings backup):
/// refused, the file is not [`held`] for it, as the session that has it
/// loaded goes on saving it.
pub fn copy(path: &Path) -> std::io::Result<Vec<u8>> {
    crate::saves::wait_for(path, crate::saves::BEFORE_READ);
    OWED.owed(path).map_or_else(|| std::fs::read(path), Ok)
}

/// Whether the last [`read`] of `path` was refused: it is not replaced.
pub fn held(path: &Path) -> bool {
    HELD.lock().contains(path)
}

/// [`read`] as JSON, keeping what is understood; the file is copied aside
/// when something is not.
pub fn json<T: DeserializeOwned>(path: &Path, what: &str) -> Option<T> {
    let bytes = read(path, what)?;
    let read = crate::tolerant::from_slice::<T>(&bytes, what);
    if read.as_ref().is_none_or(crate::tolerant::Read::repaired) {
        crate::tolerant::backup(path);
    }
    read.map(|read| read.value)
}

/// [`read`] as LLSD (XML); a file that is not is copied aside.
pub fn llsd(path: &Path, what: &str) -> Option<aurora_llsd::Llsd> {
    let bytes = read(path, what)?;
    match aurora_llsd::from_xml(&bytes) {
        Ok(value) => Some(value),
        Err(e) => {
            log::warn!("{what}: the file does not read ({e})");
            crate::tolerant::backup(path);
            None
        }
    }
}

/// Writes the whole file on a save thread (saves.rs): the frame does not
/// wait for the disk, and only the latest of several saves is written.
pub fn save(path: &Path, what: &'static str, bytes: Vec<u8>) {
    let path = path.to_owned();
    crate::saves::replace(path.clone(), move || write(&path, what, bytes));
}

/// Writes the whole file on this thread, for a thread of its own; refused,
/// it is kept and tried again.
pub fn write(path: &Path, what: &'static str, bytes: Vec<u8>) {
    if held(path) {
        log::warn!("{what}: not saved, the file could not be read");
        return;
    }
    if let Err(e) = OWED.write(path, bytes) {
        log::warn!("{what}: not saved ({e}); kept, tried again later");
    }
}

/// Writes the whole file on this thread, the error to the caller, which
/// tries again itself (`save_retry::write_latest`). A [`held`] file is left
/// alone, which is no error to try again.
pub fn publish(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if held(path) {
        log::warn!(
            "{}: not saved, the file could not be read",
            path.file_name().unwrap_or_default().display()
        );
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::atomic_file::write(path, bytes)
}

/// The viewer closing, after the save threads: what is still owed is tried
/// once more.
pub fn save_before_exit() {
    OWED.finish();
}

/// The retry's run, at once.
#[cfg(test)]
pub fn retry_now() {
    OWED.retry_now();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> tempfile::TempDir {
        tempfile::tempdir().expect("temp dir")
    }

    #[test]
    fn a_saved_file_is_read_back_and_an_absent_one_is_not_held() {
        let dir = temp();
        let path = dir.path().join("account").join("list.json");
        assert_eq!(read(&path, "test"), None);
        assert!(!held(&path));
        save(&path, "test", b"[1]".to_vec());
        save(&path, "test", b"[1,2]".to_vec());
        assert_eq!(json::<Vec<u32>>(&path, "test"), Some(vec![1, 2]), "the latest, waited for");
        assert!(!crate::tolerant::backup_path(&path).exists());
    }

    #[test]
    fn a_copy_is_the_last_save_and_a_refused_one_holds_nothing() {
        let dir = temp();
        let path = dir.path().join("list.json");
        save(&path, "test", b"[1]".to_vec());
        save(&path, "test", b"[1,2]".to_vec());
        assert_eq!(copy(&path).unwrap(), b"[1,2]");
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(copy(&path).is_err());
        assert!(!held(&path));
    }

    /// The account's folder refuses the write (a file stands in its place).
    #[test]
    fn a_refused_write_is_read_back_and_written_later() {
        let dir = temp();
        let account = dir.path().join("account");
        std::fs::write(&account, b"in the way").unwrap();
        let path = account.join("list.json");
        save(&path, "test", b"[7]".to_vec());
        assert_eq!(json::<Vec<u32>>(&path, "test"), Some(vec![7]), "kept in memory");
        std::fs::remove_file(&account).unwrap();
        retry_now();
        assert_eq!(std::fs::read(&path).unwrap(), b"[7]");
    }

    /// A folder in the file's place cannot be read: refused, not absent.
    #[test]
    fn a_file_that_cannot_be_read_is_never_replaced_until_it_is() {
        let dir = temp();
        let path = dir.path().join("list.json");
        std::fs::create_dir(&path).unwrap();
        assert_eq!(read(&path, "test"), None);
        assert!(held(&path));
        // readable again, with what was there before the session
        std::fs::remove_dir(&path).unwrap();
        std::fs::write(&path, b"[1,2,3]").unwrap();
        save(&path, "test", b"[9]".to_vec());
        assert!(crate::saves::wait_for(&path, crate::saves::BEFORE_READ));
        write(&path, "test", b"[9]".to_vec());
        publish(&path, b"[9]").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"[1,2,3]", "left as it is");
        // read: from here on it is written as usual
        assert_eq!(json::<Vec<u32>>(&path, "test"), Some(vec![1, 2, 3]));
        assert!(!held(&path));
        publish(&path, b"[9]").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"[9]");
    }

    #[test]
    fn a_file_that_does_not_parse_is_copied_aside() {
        let dir = temp();
        // cut short, as a write in place leaves it
        let cut = dir.path().join("cut.json");
        std::fs::write(&cut, b"[1,2").unwrap();
        assert_eq!(json::<Vec<u32>>(&cut, "test"), None);
        assert_eq!(std::fs::read(crate::tolerant::backup_path(&cut)).unwrap(), b"[1,2");
        // one value of a newer build
        let part = dir.path().join("part.json");
        std::fs::write(&part, br#"[1,"two",3]"#).unwrap();
        assert_eq!(json::<Vec<u32>>(&part, "test"), Some(vec![1, 3]));
        assert_eq!(std::fs::read(crate::tolerant::backup_path(&part)).unwrap(), br#"[1,"two",3]"#);
        let xml = dir.path().join("cut.xml");
        std::fs::write(&xml, b"<llsd><array>").unwrap();
        assert!(llsd(&xml, "test").is_none());
        assert!(crate::tolerant::backup_path(&xml).exists());
    }
}
