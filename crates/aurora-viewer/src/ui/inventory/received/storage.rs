//! Ordered per-account unread state, outside the disposable inventory cache.

use super::Saved;
use crossbeam_channel::{Receiver, Sender};
use std::path::PathBuf;
use std::thread::JoinHandle;

pub(super) struct Storage {
    pub(super) loaded: Receiver<Saved>,
    writer: Option<Sender<Saved>>,
    worker: Option<JoinHandle<()>>,
}

impl Storage {
    pub(super) fn start(path: PathBuf) -> Option<Self> {
        let (loaded_tx, loaded) = crossbeam_channel::unbounded();
        let (writer, writes) = crossbeam_channel::unbounded::<Saved>();
        let worker = std::thread::Builder::new().name("aurora-received-read".into()).spawn(move || {
            // Folderstorm: an unreadable file is kept, not replaced (folderstorm/small_files.rs)
            let saved = crate::folderstorm::small_files::json::<Saved>(&path, "received inventory state").unwrap_or_default();
            let _ = loaded_tx.send(saved);
            // a refused write is tried again, and once more when the
            // storage goes (save_retry)
            crate::save_retry::write_latest("received inventory state", &writes, |saved| {
                let bytes = serde_json::to_vec(saved).map_err(std::io::Error::other)?;
                crate::folderstorm::small_files::publish(&path, &bytes) // Folderstorm: was atomic_file::write
            });
        });
        match worker {
            Ok(worker) => Some(Self {
                loaded,
                writer: Some(writer),
                worker: Some(worker),
            }),
            Err(error) => {
                log::warn!("Cannot start received inventory storage: {error}");
                None
            }
        }
    }

    pub(super) fn save(&self, saved: Saved) {
        if let Some(writer) = &self.writer {
            let _ = writer.send(saved);
        }
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        self.writer.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
