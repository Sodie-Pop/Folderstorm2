//! Folderstorm: the account's small files, saved off the frame thread.
//!
//! The pinned groups, the notices read, the voice volumes, the invisible
//! status and the group titles by region are each written whole at a click.
//! They were written on the frame thread, straight over the old file: a
//! hitch while the disk is busy, and a cut file after a crash in the middle
//! of the write. They now go the way of the settings: a save thread
//! (`saves`), and a new file that replaces the old one once it is on the
//! disk (`atomic_file`).

use std::path::Path;

/// Writes `bytes` as the file at `path`, in place of its saves not started
/// yet. `what` names the file in the log.
pub fn save(path: &Path, bytes: impl Into<Vec<u8>>, what: &'static str) {
    let (path, bytes) = (path.to_owned(), bytes.into());
    crate::saves::replace(path.clone(), move || {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = crate::atomic_file::write(&path, &bytes) {
            log::warn!("{what} not saved ({e}): {}", path.display());
        }
    });
}

/// Reads the file at `path`, once its saves under way are written.
pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    crate::saves::wait_for(path, crate::saves::BEFORE_READ);
    std::fs::read(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_file_is_read_back_as_last_saved() {
        let dir = std::env::temp_dir().join(format!("folderstorm-small-files-{}", std::process::id()));
        let path = dir.join("account").join("pins.xml");
        for n in 0..20 {
            save(&path, format!("state {n}"), "test file");
        }
        assert_eq!(read(&path).expect("the folder is made, the file written"), b"state 19");
        assert!(read(&dir.join("none.xml")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
