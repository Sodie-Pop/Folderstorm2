//! The simple bars, put in place and taken back. They are an ordinary
//! interface (`simple.json`, the format of `ui/toolbar/profile.rs`) kept out
//! of the built-in presets, whose list belongs to "Customize interface".
//!
//! They are known by a separator of their own ([`MARK`]): bars without it
//! are another interface's, whatever the account's file says.

use super::store::{Kept, Saved, Windows};
use crate::settings::{ChatThumbnails, Settings, interface_account::Account};
use crate::ui::skin::Layout;
use crate::ui::toolbar::{ToolbarSettings, drawers, presets::Preset, profile, selection::Selection, shortcuts};
use std::sync::LazyLock;

/// The separator that only the simple bars have.
pub const MARK: &str = "separator:fs-simple-view";

static SIMPLE: LazyLock<ToolbarSettings> = LazyLock::new(|| {
    profile::read(include_str!("simple.json"))
        .expect("the bundled simple bars must be a valid interface (checked by a test)")
        .toolbar
});

/// The simple bars as bundled.
pub fn bundled() -> &'static ToolbarSettings {
    &SIMPLE
}

/// The bars in place are the simple ones.
pub fn in_place(settings: &Settings) -> bool {
    settings
        .toolbar
        .as_ref()
        .is_some_and(|toolbar| toolbar.top.iter().any(|button| button.command == MARK))
}

/// Simple view: what the full viewer gets back is kept, and the simple bars
/// take the place of the account's.
pub fn enter(settings: &mut Settings, saved: &mut Saved, windows: Windows) {
    if !in_place(settings) {
        saved.kept = kept(settings, windows);
    }
    saved.chosen(true);
    put(settings);
}

fn kept(settings: &Settings, windows: Windows) -> Option<Kept> {
    Account::current(settings).map(|interface| Kept {
        interface,
        windows,
        thumbnails: settings.chat_thumbnails,
    })
}

/// The simple bars, locked, with the user's own shortcuts: one whose button
/// is not there runs like its menu entry (`toolbar::shortcuts::fallback`).
/// Those of blocks and drawers the simple bars do not have wait with them.
fn put(settings: &mut Settings) {
    let mut toolbar = bundled().clone();
    if let Some(own) = &settings.toolbar {
        let mut shortcuts = own.shortcuts.clone();
        shortcuts.retain(|key, _| !key.starts_with(shortcuts::BLOCK) && (!drawers::is_drawer(key) || toolbar.drawers.contains_key(key)));
        toolbar.shortcuts = shortcuts;
    }
    settings.classic_bars = false;
    settings.show_bug_report = false;
    settings.toolbar = Some(toolbar);
    settings.toolbar_selection = None;
    // the open conversations stand at their button, as in the built-in
    // interfaces (`Preset::apply`)
    settings.chat_thumbnails = ChatThumbnails::TopRight;
}

/// The full viewer: the account's own bars, or the standard interface when
/// there are none to put back. Returns the windows to open again.
pub fn leave(settings: &mut Settings, saved: &mut Saved, layout: &Layout) -> Windows {
    saved.chosen(false);
    restore(settings, saved.kept.take(), layout)
}

fn restore(settings: &mut Settings, kept: Option<Kept>, layout: &Layout) -> Windows {
    let Some(Kept {
        interface,
        windows,
        thumbnails,
    }) = kept
    else {
        // the standard bars, unlocked, as `Preset::apply` puts them; the
        // look of the windows is the PC's and stays
        settings.classic_bars = false;
        settings.show_bug_report = true;
        settings.toolbar = Some(Preset::Light.layout(layout));
        settings.toolbar_selection = Some(Selection::builtin(Preset::Light, layout));
        settings.chat_thumbnails = ChatThumbnails::TopRight;
        return Windows::default();
    };
    interface.apply(settings);
    settings.chat_thumbnails = thumbnails;
    if let Some(toolbar) = &mut settings.toolbar {
        // read back from the account's file, like `interface.json`'s
        toolbar.sanitize();
    }
    windows
}

/// Another interface was loaded over the simple bars: the user's choice
/// wins, the view is the full one and the kept bars are dropped.
pub fn replaced(settings: &Settings, saved: &mut Saved) -> bool {
    if !saved.simple || settings.toolbar.is_none() || in_place(settings) {
        return false;
    }
    saved.chosen(false);
    saved.kept = None;
    true
}

/// The bars and the view agree from the first frame in the world, whatever
/// the account's two files say. True when the bars in place were replaced.
pub fn at_login(settings: &mut Settings, saved: &mut Saved, layout: &Layout) -> bool {
    match (saved.simple, in_place(settings)) {
        (false, false) => false,
        (true, true) => {
            // the PC's own choice came back at the last logout
            settings.chat_thumbnails = ChatThumbnails::TopRight;
            false
        }
        // its interface's file is gone or older: the simple bars again, and
        // the bars in place kept unless others are already
        (true, false) => {
            if saved.kept.is_none() {
                saved.kept = kept(settings, Windows::default());
            }
            put(settings);
            true
        }
        // simple bars with no Simple view: left by another account of the
        // PC, or its own file is gone
        (false, true) => {
            restore(settings, saved.kept.take(), layout);
            true
        }
    }
}

/// At logout, once the account's interface is written: `settings` holds
/// what the login screen and the other accounts of the PC start from, so the
/// full bars and windows go back there. The account's own view stays.
pub fn session_ends(settings: &mut Settings, saved: &Saved, layout: &Layout) -> Option<Windows> {
    (saved.simple && in_place(settings)).then(|| restore(settings, saved.kept.clone(), layout))
}
