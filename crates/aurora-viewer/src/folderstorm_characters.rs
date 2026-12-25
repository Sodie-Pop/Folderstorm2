//! Folderstorm: several characters on one PC, checkpoint 1 of the session
//! host (`folderstorm/plans/session-host.md`, FEATURES.md 5.1). The rules
//! are in the `folderstorm-session` crate; this module holds what the
//! viewer keeps of them:
//! - [`profile`]: `--profile <name>`, its folders, its lease, its link
//!   hand-over scope, its log name and window title;
//! - [`Settings`]: Preferences › Graphics › "3D while another Folderstorm2
//!   window is in front", and whether the profile shares the main cache;
//! - [`State`]: what the frames keep of it (the `impl App` glue is in
//!   `app/folderstorm_characters.rs`).
//!
//! Checkpoint 2, the session host:
//! - [`host`]: `aurora-viewer --session-host`, the window that starts up to
//!   five characters, switches between them and watches over them;
//! - [`managed`]: `--managed`, a viewer's link to the host that started it;
//! - [`transport`]: the private local endpoint between the two.
//!
//! Checkpoint 3, the shared chat:
//! - [`chat_export`]: what a managed viewer tells the host of its
//!   conversations, read from the world as its own window shows it.
//!
//! Checkpoint 4, comfort:
//! - [`profile_copy`]: "New character profile…", the files of a new
//!   profile made from another one (the host's quick actions and global
//!   hotkeys are in [`host`]).
//!
//! Checkpoint 5, monitors:
//! - [`Monitoring`]: what a managed viewer keeps of the pictures it takes
//!   for the host (the `impl App` glue is in
//!   `app/folderstorm_characters/monitor.rs`; the host's side in [`host`]).
//!
//! Follow-ups to checkpoint 7:
//! - [`foreground`]: the window brought to the front without releasing an
//!   Alt key the user holds (the global hotkeys).
//!
//! Checkpoint 8, the docked bar:
//! - [`bar`]: the row from which the characters are driven, drawn at the
//!   top of a managed viewer's window (`app/folderstorm_characters/bar.rs`)
//!   and in the host's compact window;
//! - [`taskbar`]: a background character's window off the taskbar and out
//!   of Alt-Tab (Windows), and everything put back.
//!
//! A splash per character (follow-up to the upstream startup splash):
//! - [`splash`]: a character's splash names it, in its language, and the
//!   host's characters' splashes do not stack.
//!
//! Alert sounds of background characters (FEATURES.md 5.2): the choices
//! and rules are in `crate::folderstorm::background_alerts`; this module
//! keeps a character's own choices ([`Settings::background_alerts`]) and
//! its player ([`State::alerts`]).
//!
//! Video memory (`folderstorm/plans/gpu-memory.md`):
//! - [`economy_render`]: the reflection probes and the shadows lowered
//!   while Economy has given the memory back, the settings untouched.
//!
//! Updates (release plan, PR 3):
//! - [`updates`]: a character of the host never installs an update; the
//!   host says to close all characters first.
//!
//! Aurora's files reach this through small hooks marked `// Folderstorm:`.

pub mod bar;
pub mod chat_export;
pub mod economy_render;
pub mod foreground;
pub mod host;
pub mod launch;
pub mod managed;
pub mod profile;
pub mod profile_copy;
pub mod splash;
pub mod taskbar;
pub mod transport;
pub mod updates;

use ::folderstorm_session::behind::{self, Behind3d};
use serde::{Deserialize, Serialize};

/// This profile's choices, saved in its own settings file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// What this window does while another Folderstorm2 window is in front:
    /// Off for a named profile, Normal (as before) for the main one.
    pub behind_3d: Behind3d,
    /// Frames per second behind with Off or Limited (2 to 15).
    pub behind_fps: u32,
    /// A named profile reads and writes the main profile's asset cache
    /// instead of its own (applies at the next start).
    pub share_main_cache: bool,
    /// This character's own choices for the alert sounds it plays while
    /// the session host keeps it in the background
    /// (`crate::folderstorm::background_alerts`); the shared ones are in
    /// the main profile's folder. Left out of a profile copy with the rest
    /// of this group (`copy::strip_settings`): an inventory sound is one
    /// account's.
    #[serde(skip_serializing_if = "crate::folderstorm::background_alerts::Override::is_default")]
    pub background_alerts: crate::folderstorm::background_alerts::Override,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            behind_3d: Behind3d::default_for(profile::current().is_some()),
            behind_fps: behind::FPS_DEFAULT,
            share_main_cache: false,
            background_alerts: Default::default(),
        }
    }
}

/// What the frames keep: whether the window is behind another Folderstorm2
/// window (as of the last frame), the demo's stand-in for that other
/// window, and a device loss left to wait while not in front.
#[derive(Debug, Default)]
pub struct State {
    /// Behind another Folderstorm2 window, as of the last frame.
    pub behind: bool,
    /// The 3D is paused by the Off policy, as of the last frame.
    pub paused: bool,
    /// The frames a second the loop is held to, as of the last frame
    /// (0: not held).
    pub held_to_fps: f32,
    /// `AURORA_DEMO_SESSION_BEHIND`: ended by a click in the window.
    pub demo_released: bool,
    /// Where the window is for the GPU rules, as of the last frame.
    pub place: ::folderstorm_session::gpu::Place,
    /// A GPU device loss is waiting for the window to come to the front.
    pub loss_waiting: bool,
    /// A GPU stall behind whose box was held back has been logged.
    pub stall_held: bool,
    /// The session host's hold on this viewer (`--managed`).
    pub managed: ::folderstorm_session::managed::Managed,
    /// What the host is told of this viewer.
    pub report: Report,
    /// What the host is told of this viewer's conversations.
    pub chat: chat_export::Export,
    /// The session host asked this viewer to quit.
    pub quit_by_host: bool,
    /// The window's own focus as last read from it. A frame takes the
    /// window out of the app while it is drawn: the rules asked during the
    /// frame go by what the window said just before.
    pub window_focus: std::cell::Cell<Option<bool>>,
    /// The monitor's pictures taken for the session host (checkpoint 5).
    pub monitor: Monitoring,
    /// The session host's share of the video memory and Economy's release
    /// (`app/folderstorm_characters/memory.rs`).
    pub memory: MemoryState,
    /// Hibernation: the renderer let go while minimised
    /// (`app/folderstorm_characters/sleep.rs`).
    pub sleep: SleepState,
    /// The bar the session host asks this viewer to draw (checkpoint 8):
    /// kept here only, for the bar's drawing only, and dropped with the
    /// link. Nothing of it (an alias, a colour, another character's name)
    /// is used anywhere else in the viewer.
    pub bar: Option<::folderstorm_session::bar::State>,
    /// What this window was last made on the taskbar (checkpoint 8).
    pub taskbar: taskbar::Tracker,
    /// The memory picture of the last minute and the loss written down
    /// (folderstorm/gpu_diag, app/folderstorm_characters/gpu_diag.rs).
    pub gpu_diag: crate::folderstorm::gpu_diag::Recorder,
    /// The alert sounds of a background character (FEATURES.md 5.2).
    pub alerts: crate::folderstorm::background_alerts::player::Player,
    /// The inventory's generation last listed for Preferences' choice of
    /// an inventory sound.
    pub alerts_inventory: Option<u64>,
    /// When what the alerts may play was last fetched ahead.
    pub alerts_prefetched: Option<std::time::Instant>,
    /// `AURORA_DEMO_BACKGROUND_ALERTS`: ended by a click in the window, and
    /// when its next made-up event is due.
    pub alerts_demo: (bool, Option<(std::time::Instant, u32)>),
}

/// What a managed viewer keeps of its monitor (plan section 12): when the
/// next picture is due, and the one asked of the renderer and not
/// answered yet. No picture is kept here: it goes to the link at once.
#[derive(Debug, Default)]
pub struct Monitoring {
    pub schedule: ::folderstorm_session::monitor::Schedule,
    /// The size of the picture asked of the renderer, until its answer.
    pub asked: Option<(u32, u32)>,
    /// The host asked for pictures as of the last frame.
    pub ordered: bool,
    /// The number of the last picture sent.
    pub seq: u64,
    /// What the host was last told of the monitor.
    pub state: ::folderstorm_session::monitor::State,
    /// Pictures sent, and the time their frames took in all, for the log.
    pub sent: u64,
    pub waited: std::time::Duration,
}

/// The window's focus for the session's rules: as the window says when it
/// is there to ask (`window`: None while a frame holds it, or before it is
/// made), which is then remembered; otherwise as it last said. None: no
/// window ever said anything.
pub fn window_focus(remembered: &std::cell::Cell<Option<bool>>, window: Option<bool>) -> Option<bool> {
    if window.is_some() {
        remembered.set(window);
    }
    remembered.get()
}

/// What a managed viewer keeps of the host's video memory word
/// (`folderstorm_session::memory`): the release before Economy's minimise,
/// the texture passes when it began, and the share last handed to the
/// textures.
#[derive(Debug, Default)]
pub struct MemoryState {
    pub releasing: ::folderstorm_session::memory::Releasing,
    pub since_passes: u64,
    pub began: Option<std::time::Instant>,
    pub applied: ::folderstorm_session::ipc::Memory,
    /// What the release began from, for its line in the log.
    pub before: Option<ReleaseFigures>,
    /// The culling buffers were asked back and the probes and shadows
    /// lowered for this release (once the 3D paused).
    pub lowered: bool,
    /// The window was minimised at the host's word and not shown since:
    /// a monitor that shows it again brings it back behind.
    pub minimised_by_host: bool,
    /// Whether the texture pages stopped dropping during the release.
    pub pages: ::folderstorm_session::memory::Plateau,
    /// When Economy's release minimised the window, until the pages are
    /// logged again (`memory::PAGES_AFTER_MINIMISE` later).
    pub minimised_at: Option<std::time::Instant>,
}

/// What a managed viewer keeps of Hibernation
/// (`folderstorm_session::sleep`, `app/folderstorm_characters/sleep.rs`).
#[derive(Debug, Default)]
pub struct SleepState {
    /// The grace before hibernating.
    pub grace: ::folderstorm_session::sleep::Grace,
    /// Why it last stayed in Economy past the grace (logged once).
    pub stayed: Option<::folderstorm_session::sleep::Stay>,
    /// Asleep: the window, kept without a renderer.
    pub asleep: Option<Asleep>,
    /// A wake under way: why, and when it began (the renderer is made
    /// once the window has a size).
    pub waking: Option<(::folderstorm_session::sleep::Wake, std::time::Instant)>,
    pub rebuild: ::folderstorm_session::sleep::Rebuild,
    /// The first half of the frame while asleep.
    pub pacer: ::folderstorm_session::sleep::Pacer,
    /// The window was asked to close while asleep (`window_event`): it
    /// wakes at the next turn.
    pub closing: bool,
    /// When the world was entered (for `sleep::MIN_IN_WORLD`).
    pub in_world_since: Option<std::time::Instant>,
}

/// A hibernating viewer's window: what the renderer is made for again.
pub struct Asleep {
    pub window: std::sync::Arc<winit::window::Window>,
    pub maximized: bool,
    pub since: std::time::Instant,
    /// The keyboard layout's watch: the connection's, not the window's, so
    /// it carries over to the new renderer, as a GPU recovery's does.
    pub layout_watch: Option<crate::keybinds::LayoutWatch>,
}

impl std::fmt::Debug for Asleep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asleep")
            .field("window", &self.window)
            .field("maximized", &self.maximized)
            .field("since", &self.since)
            .finish_non_exhaustive()
    }
}

/// The video memory when Economy's release began, or when it ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReleaseFigures {
    /// What the driver counts for this process ("taken from the driver").
    pub driver_mb: u64,
    /// The texture pages.
    pub pages_mb: u64,
}

/// What a managed viewer keeps of its reports to the host.
#[derive(Debug, Default)]
pub struct Report {
    /// Changes at every login and logout.
    pub generation: u32,
    /// Logged in (or logging in) as of the last report.
    pub logged_in: bool,
    /// The last status looked at, and when; the last one sent, and when.
    pub checked: Option<std::time::Instant>,
    pub sent: Option<(::folderstorm_session::ipc::Status, std::time::Instant)>,
    /// The host asked for the window before there was one: brought forward
    /// (on that stage, if any) as soon as it exists.
    pub show: Option<Option<::folderstorm_session::ipc::Stage>>,
}

/// `AURORA_DEMO_SESSION_BEHIND=1|off|limited|normal`, demo only: the window
/// counts as behind another Folderstorm2 window (the instances registry is
/// off in demo mode) until a click in it; `1` keeps this profile's policy,
/// the others replace it for the run.
pub fn demo_behind() -> Option<Option<Behind3d>> {
    static VALUE: std::sync::OnceLock<Option<Option<Behind3d>>> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        std::env::var_os("AURORA_DEMO")?;
        parse_demo(&std::env::var("AURORA_DEMO_SESSION_BEHIND").ok()?)
    })
}

fn parse_demo(value: &str) -> Option<Option<Behind3d>> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "yes" => Some(None),
        "off" => Some(Some(Behind3d::Off)),
        "limited" => Some(Some(Behind3d::Limited)),
        "normal" => Some(Some(Behind3d::Normal)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_variable_keeps_or_replaces_the_policy() {
        assert_eq!(parse_demo("1"), Some(None));
        assert_eq!(parse_demo(" Off "), Some(Some(Behind3d::Off)));
        assert_eq!(parse_demo("limited"), Some(Some(Behind3d::Limited)));
        assert_eq!(parse_demo("normal"), Some(Some(Behind3d::Normal)));
        assert_eq!(parse_demo("0"), None);
        assert_eq!(parse_demo(""), None);
    }

    #[test]
    fn the_window_s_focus_is_remembered_while_a_frame_holds_the_window() {
        let remembered = std::cell::Cell::new(None);
        // no window yet: nothing is known, never focused
        assert_eq!(window_focus(&remembered, None), None);
        // the window says it has the keyboard, then the frame takes it
        assert_eq!(window_focus(&remembered, Some(true)), Some(true));
        assert_eq!(window_focus(&remembered, None), Some(true), "during the frame: as it last said");
        // it lost the keyboard between two frames
        assert_eq!(window_focus(&remembered, Some(false)), Some(false));
        assert_eq!(window_focus(&remembered, None), Some(false));
    }

    #[test]
    fn the_main_profile_keeps_today_s_behaviour_by_default() {
        // (unit tests run as the main profile)
        let s = Settings::default();
        assert_eq!(s.behind_3d, Behind3d::Normal);
        assert_eq!(s.behind_fps, behind::FPS_DEFAULT);
        assert!(!s.share_main_cache);
        // an older settings file without the group reads as the defaults
        let read: Settings = serde_json::from_str("{}").expect("defaults");
        assert_eq!(read, s);
    }
}
