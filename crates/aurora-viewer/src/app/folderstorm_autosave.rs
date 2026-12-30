//! Folderstorm: the settings saved shortly after they change, wherever they
//! were changed.
//!
//! Each place that changes a setting is to save it, and some do not: the
//! Preferences closed by their shortcut, a toolbar button or the login
//! screen's, the Debug settings, the full screen, "Don't ask again" on a
//! deletion, the windows left open. Those were written with the next save
//! of something else, or at a clean exit: a crash or a forced close lost
//! them. As the layout's `ui::layout::Autosave`: a few seconds after the
//! user did something, the settings are compared with the last ones seen,
//! off the frame thread, and saved when they differ.

use super::App;
use crate::settings::Settings;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long after a click or a key the settings are looked at. What
/// follows within it is seen by the same look.
const DELAY: Duration = Duration::from_secs(4);

#[derive(Default)]
pub(super) struct SettingsAutosave {
    due: Option<Instant>,
    /// The settings last seen (`print`).
    seen: Arc<Mutex<Option<u64>>>,
    /// The look found settings that differ: they are to be saved.
    changed: Arc<AtomicBool>,
}

impl SettingsAutosave {
    /// Whether the settings are due for a look: `acted`, the user did
    /// something this frame; `held`, a mouse button is down (a slider being
    /// dragged is saved once let go).
    fn due(&mut self, acted: bool, held: bool, now: Instant) -> bool {
        if acted && self.due.is_none() {
            self.due = Some(now + DELAY);
        }
        if held || self.due.is_none_or(|due| now < due) {
            return false;
        }
        self.due = None;
        true
    }

    /// Compares `settings`, as they would be written, with the last seen.
    fn look(&self, settings: Settings) {
        let (seen, changed) = (Arc::clone(&self.seen), Arc::clone(&self.changed));
        rayon::spawn(move || {
            let print = print(&settings);
            let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
            if print.is_some() && *seen != print {
                *seen = print;
                changed.store(true, Ordering::Release);
            }
        });
    }
}

/// A number that tells settings apart. (Through a `Value`, whose objects
/// are sorted: a map's own order is not a change.)
fn print(settings: &Settings) -> Option<u64> {
    let text = serde_json::to_value(settings).ok()?.to_string();
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    Some(hasher.finish())
}

impl App {
    /// Once a frame, after the interface.
    pub(super) fn folderstorm_autosave(&mut self, ctx: &egui::Context, now: Instant) {
        // (the viewfinder's or the assistant's lens is not the user's)
        let fov = self.snapshots.fov_before.or_else(crate::mcp_bridge::fov_before);
        if self.settings_autosave.changed.swap(false, Ordering::Acquire) {
            log::debug!("settings changed: saved");
            self.settings.save_with_fov(fov);
        }
        let (acted, held) = ctx.input(|i| {
            let acted = i.events.iter().any(|e| {
                !matches!(
                    e,
                    egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_) | egui::Event::PointerGone | egui::Event::WindowFocused(_)
                )
            });
            (acted, i.pointer.any_down())
        });
        if self.settings_autosave.due(acted, held, now) {
            let mut copy = self.settings.to_saved();
            if let Some(fov) = fov {
                copy.camera.fov = fov;
            }
            self.settings_autosave.look(copy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_are_looked_at_once_after_the_user_acts() {
        let mut autosave = SettingsAutosave::default();
        let start = Instant::now();
        let at = |seconds: f32| start + Duration::from_secs_f32(seconds);
        assert!(!autosave.due(false, false, at(0.0)), "nothing was done");
        assert!(!autosave.due(true, true, at(1.0)));
        // the keys and clicks that follow do not put the look off
        assert!(!autosave.due(true, false, at(4.0)));
        assert!(!autosave.due(true, true, at(5.1)), "a slider is being dragged");
        assert!(autosave.due(false, false, at(6.0)));
        assert!(!autosave.due(false, false, at(60.0)), "once");
    }

    #[test]
    fn only_settings_that_differ_are_saved() {
        let autosave = SettingsAutosave::default();
        let look = |settings: &Settings| {
            autosave.look(settings.clone());
            // (the look's own thread)
            let end = Instant::now() + Duration::from_secs(20);
            let print = print(settings);
            while *autosave.seen.lock().unwrap() != print && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(1));
            }
            std::thread::sleep(Duration::from_millis(20));
            autosave.changed.swap(false, Ordering::Acquire)
        };
        let mut settings = Settings::default();
        assert!(look(&settings), "the first look: what the session starts with");
        assert!(!look(&settings));
        settings.inventory.confirm_delete = !settings.inventory.confirm_delete;
        assert!(look(&settings));
        assert!(!look(&settings));
        settings.bridge.insert(uuid::Uuid::from_u128(1), Default::default());
        settings.bridge.insert(uuid::Uuid::from_u128(2), Default::default());
        assert!(look(&settings));
        // the same map in another order is no change
        let mut other = settings.clone();
        other.bridge = Default::default();
        for id in [2, 1] {
            other.bridge.insert(uuid::Uuid::from_u128(id), Default::default());
        }
        assert!(!look(&other));
    }
}
