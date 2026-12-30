//! The lines of the transcripts whose write was refused (a file open in
//! another program, a full disk, a folder that went away): kept in memory in
//! their order, tried again a little later, then less and less often
//! (`save_retry::Backoff`), and once more at the viewer's exit
//! (folderstorm/reviews/memory-crash-unsafe.md, finding 3). The transcript
//! thread (`world/chat_log/store.rs`) used to drop them.
//!
//! New lines of a file wait behind its refused ones, so the transcript stays
//! in order; the other files are written meanwhile.

use crate::save_retry::Backoff;
use std::io::Write;
use std::time::{Duration, Instant};

/// Text kept for all the files together; past it the newest lines are
/// dropped, as when the queue is full: a disk that never answers must not
/// grow the memory without end.
const MOST: usize = 4 * 1024 * 1024;

/// A write that failed, and how much of it reached the file before: only
/// the rest is written again, never a line twice.
#[derive(Debug)]
pub struct Refused {
    pub written: usize,
    pub error: std::io::Error,
}

impl From<std::io::Error> for Refused {
    fn from(error: std::io::Error) -> Self {
        Refused { written: 0, error }
    }
}

/// `Write::write_all`, telling how much was written when it fails.
pub fn write_all(file: &mut impl Write, bytes: &[u8]) -> Result<(), Refused> {
    let mut written = 0;
    while written < bytes.len() {
        match file.write(&bytes[written..]) {
            Ok(0) => {
                return Err(Refused {
                    written,
                    error: std::io::ErrorKind::WriteZero.into(),
                });
            }
            Ok(n) => written += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(Refused { written, error }),
        }
    }
    Ok(())
}

/// The refused text of each target, `T` naming a transcript.
pub struct OwedLines<T> {
    waiting: Vec<(T, Vec<u8>)>,
    backoff: Backoff,
    most: usize,
    /// Lines were dropped since the last success (said once).
    full: bool,
}

impl<T> Default for OwedLines<T> {
    fn default() -> Self {
        OwedLines {
            waiting: Vec::new(),
            backoff: Backoff::default(),
            most: MOST,
            full: false,
        }
    }
}

impl<T: PartialEq> OwedLines<T> {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// The time before the next try.
    pub fn left(&self, now: Instant) -> Duration {
        self.backoff.left(now)
    }

    /// Writes `text` for `target` with `write`, or keeps it when it is
    /// refused or when earlier lines of the target still wait.
    pub fn append(&mut self, target: T, text: &[u8], now: Instant, mut write: impl FnMut(&T, &[u8]) -> Result<(), Refused>) {
        if self.waiting.iter().any(|(t, _)| *t == target) {
            self.keep(target, text);
            self.retry_due(now, write);
            return;
        }
        if let Err(refused) = write(&target, text) {
            self.keep(target, text.get(refused.written..).unwrap_or_default());
            if self.backoff.due(now) {
                self.backoff.failed(now);
            }
        }
    }

    fn keep(&mut self, target: T, text: &[u8]) {
        let held: usize = self.waiting.iter().map(|(_, text)| text.len()).sum();
        if held + text.len() > self.most {
            if !self.full {
                self.full = true;
                log::warn!("conversation transcripts: too many lines wait for the disk, the newest are not kept");
            }
            return;
        }
        match self.waiting.iter_mut().find(|(t, _)| *t == target) {
            Some((_, waiting)) => waiting.extend_from_slice(text),
            None => self.waiting.push((target, text.to_vec())),
        }
    }

    /// [`Self::retry`] once the wait is over.
    pub fn retry_due(&mut self, now: Instant, write: impl FnMut(&T, &[u8]) -> Result<(), Refused>) {
        if self.backoff.due(now) {
            self.retry(now, write);
        }
    }

    /// Every target's lines tried again now; those still refused wait
    /// longer.
    pub fn retry(&mut self, now: Instant, mut write: impl FnMut(&T, &[u8]) -> Result<(), Refused>) {
        if self.waiting.is_empty() {
            return;
        }
        let mut last = None;
        self.waiting.retain_mut(|(target, text)| match write(target, text) {
            Ok(()) => false,
            Err(refused) => {
                text.drain(..refused.written.min(text.len()));
                last = Some(refused.error);
                true
            }
        });
        match last {
            None => {
                log::info!("conversation transcripts: the lines kept are written");
                self.backoff.succeeded();
                self.full = false;
            }
            Some(e) => {
                let wait = self.backoff.failed(now);
                log::warn!(
                    "conversation transcripts: still not written ({e}); tried again in {} s",
                    wait.as_secs()
                );
            }
        }
    }

    /// The lines whose target `gone` names are dropped: their transcripts
    /// were erased.
    pub fn forget(&mut self, gone: impl Fn(&T) -> bool) {
        self.waiting.retain(|(target, _)| !gone(target));
        if self.waiting.is_empty() {
            self.backoff.succeeded();
        }
    }

    /// The targets, to follow transcripts that moved.
    pub fn targets(&mut self) -> impl Iterator<Item = &mut T> {
        self.waiting.iter_mut().map(|(target, _)| target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Files in memory; those in `refused` take `room` bytes, then no more.
    #[derive(Default)]
    struct Disk {
        files: HashMap<&'static str, Vec<u8>>,
        refused: Vec<&'static str>,
        room: usize,
    }

    impl Disk {
        fn write(&mut self, target: &'static str, bytes: &[u8]) -> Result<(), Refused> {
            let file = self.files.entry(target).or_default();
            if self.refused.contains(&target) {
                let written = self.room.min(bytes.len());
                file.extend_from_slice(&bytes[..written]);
                self.room -= written;
                return Err(Refused {
                    written,
                    error: std::io::ErrorKind::StorageFull.into(),
                });
            }
            file.extend_from_slice(bytes);
            Ok(())
        }
    }

    #[test]
    fn refused_lines_are_written_later_in_order_and_never_twice() {
        let t = Instant::now();
        let mut disk = Disk {
            refused: vec!["jane"],
            // the disk fills in the middle of the first line
            room: 3,
            ..Disk::default()
        };
        let mut owed = OwedLines::default();
        owed.append("jane", b"one\n1\n", t, |f, b| disk.write(f, b));
        assert_eq!(disk.files["jane"], b"one");
        // another file goes on, and Jane's next lines wait their turn
        owed.append("bob", b"hello\n", t, |f, b| disk.write(f, b));
        assert_eq!(disk.files["bob"], b"hello\n");
        disk.refused.clear();
        owed.append("jane", b"two\n", t, |f, b| disk.write(f, b));
        assert_eq!(disk.files["jane"], b"one", "not before the wait is over");
        assert!(!owed.is_empty() && owed.left(t) > Duration::ZERO);
        owed.retry_due(t + owed.left(t), |f, b| disk.write(f, b));
        assert_eq!(disk.files["jane"], b"one\n1\ntwo\n");
        assert!(owed.is_empty());
        owed.append("jane", b"three\n", t, |f, b| disk.write(f, b));
        assert_eq!(disk.files["jane"], b"one\n1\ntwo\nthree\n");
    }

    #[test]
    fn what_is_kept_is_bounded_and_erased_transcripts_do_not_come_back() {
        let t = Instant::now();
        let mut owed = OwedLines {
            most: 8,
            ..OwedLines::default()
        };
        let refuse = |_: &&str, _: &[u8]| Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied).into());
        owed.append("jane", b"1234\n", t, refuse);
        owed.append("jane", b"5678\n", t, refuse);
        owed.append("bob", b"ab\n", t, refuse);
        let mut disk = Disk::default();
        owed.forget(|target| *target == "bob");
        owed.retry(t, |f, b| disk.write(f, b));
        assert_eq!(disk.files.get("jane").map(Vec::as_slice), Some(&b"1234\n"[..]));
        assert!(!disk.files.contains_key("bob") && owed.is_empty());
    }

    #[test]
    fn a_short_write_says_how_much_reached_the_file() {
        struct Short(Vec<u8>);
        impl Write for Short {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                if self.0.len() >= 5 {
                    return Err(std::io::ErrorKind::StorageFull.into());
                }
                let n = bytes.len().min(2);
                self.0.extend_from_slice(&bytes[..n]);
                Ok(n)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut file = Short(Vec::new());
        assert_eq!(write_all(&mut file, b"abcdefgh").unwrap_err().written, 6);
        assert_eq!(file.0, b"abcdef");
        assert!(write_all(&mut Short(Vec::new()), b"abc").is_ok());
    }
}
