//! The main menu in Simple view: the rows to keep, and the rows that switch
//! the view.
//!
//! The menu is drawn from a list of rows with stable ids
//! (`ui/toolbar/commands.rs`). Simple view draws the ids it knows, so that a
//! row upstream adds stays out until it is chosen here. The menu's search
//! still finds every row.

use super::{Request, active, request};
use crate::theme::Palette;
use crate::ui::menu;
use crate::ui::toolbar::{ToolbarUi, commands::Entry};

/// The row and the top bar's button that go to the full viewer, in Simple
/// view only.
pub const FULL: &str = "menu:fs-full-viewer";
const FULL_KEY: &str = "fs-full-viewer";
pub const FULL_ICON: &str = "layout-dashboard-filled";
/// Help › Simple view, in both views.
pub const SWITCH: &str = "menu:common-help/fs-simple-view";
const SWITCH_KEY: &str = "fs-simple-view";
/// Simple view's icon.
pub const ICON: &str = "leaf-filled";

/// The rows kept, by id. A menu not listed goes away with all its rows.
pub const KEEP: &[&str] = &[
    "menu:common-me",
    "menu:common-me/ui-bars-appearance",
    "menu:common-me/ui-bars-profile",
    "menu:common-me/ui-bars-avatar-welcome-pack",
    "menu:common-me/common-go-home",
    "menu:common-me/ui-bars-sit-on-ground",
    "menu:common-me/common-stand-up",
    "menu:common-me/fly",
    "menu:common-me/currency-menu",
    "menu:common-me/ui-bars-preferences",
    "menu:common-me/ui-bars-log-out",
    "menu:common-me/ui-bars-quit-aurora-viewer",
    "menu:ui-bars-communicate",
    "menu:ui-bars-communicate/common-conversations",
    "menu:ui-bars-communicate/entry-users",
    "menu:ui-bars-communicate/entry-radar-filled",
    "menu:ui-bars-communicate/entry-users-group",
    "menu:ui-bars-communicate/entry-ban",
    "menu:ui-bars-communicate/voice",
    "menu:common-world",
    "menu:common-world/toolbar-command-destinations",
    "menu:common-world/common-world-map",
    "menu:common-world/common-mini-map",
    "menu:common-world/common-places",
    "menu:common-world/search-title",
    "menu:common-world/marketplace-menu",
    "menu:common-world/landmark-create-here",
    "menu:common-world/photo-title",
    "menu:common-world/controls-camera-title",
    "menu:common-world/controls-movement-title",
    "menu:common-world/ui-bars-reset-camera-esc",
    "menu:common-contents",
    "menu:common-contents/common-inventory",
    HELP,
    "menu:common-help/ui-bars-wiki",
    "menu:common-help/ui-bars-knowledge-base",
    "menu:common-help/grid_status",
    "menu:common-help/update-check",
    "menu:common-help/bug-title",
    "menu:common-help/report-abuse-title",
    "menu:common-help/about",
    SWITCH,
    FULL,
];

/// Its lines of information (the version, the five key hints) stay too.
const HELP: &str = "menu:common-help";

/// A row's part in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Kept,
    Hidden,
    Separator,
}

fn part(entry: &Entry) -> Part {
    if entry.separator {
        Part::Separator
    } else if KEEP.contains(&entry.button.command.as_str()) || (entry.info && entry.parent == HELP) {
        Part::Kept
    } else {
        Part::Hidden
    }
}

/// The rows of `parts` to draw: a separator only between two rows drawn.
pub(super) fn drawn(parts: &[Part]) -> Vec<bool> {
    let mut out = vec![false; parts.len()];
    let mut separator = None;
    let mut any = false;
    for (i, part) in parts.iter().enumerate() {
        match part {
            Part::Hidden => {}
            Part::Separator => separator = any.then_some(i),
            Part::Kept => {
                if let Some(at) = separator.take() {
                    out[at] = true;
                }
                out[i] = true;
                any = true;
            }
        }
    }
    out
}

/// The hook of `commands::show_children`: only the rows to keep, in Simple
/// view. Everything while a search is typed or the interface is edited.
pub fn keep(ctx: &egui::Context, children: &mut Vec<&Entry>) {
    if active(ctx) && !menu::filtering() && !ToolbarUi::editing(ctx) {
        simplify(children);
    }
}

pub(super) fn simplify(children: &mut Vec<&Entry>) {
    let parts: Vec<Part> = children.iter().map(|entry| part(entry)).collect();
    let mut drawn = drawn(&parts).into_iter();
    children.retain(|_| drawn.next().unwrap_or(false));
}

/// The hook of the Help menu (`ui/bars.rs`): Simple view, ticked while on.
pub fn help_menu_item(ui: &mut egui::Ui, p: &Palette) {
    let shown = super::shown(ui.ctx());
    if menu::command(ui, p, SWITCH_KEY).check(ICON, aurora_i18n::tr!("fs-simple-view"), shown.simple, shown.account) {
        request(ui.ctx(), Request::Simple(!shown.simple));
    }
}

/// The hook at the end of the main menu (`ui/bars.rs`): Full viewer, in
/// Simple view. The top bar's button runs this same row.
pub fn main_menu_item(ui: &mut egui::Ui, p: &Palette) {
    if active(ui.ctx()) && menu::command(ui, p, FULL_KEY).item(FULL_ICON, aurora_i18n::tr!("fs-simple-view-full")) {
        request(ui.ctx(), Request::Simple(false));
    }
}

/// The hook of every bar's right click (`ToolbarUi::interface_edit_menu`):
/// in Simple view the way to the full viewer, in place of the interface's
/// lock and editor. True when it was drawn.
pub fn bar_menu_item(ui: &mut egui::Ui, p: &Palette) -> bool {
    if !active(ui.ctx()) {
        return false;
    }
    if menu::item(ui, p, FULL_ICON, aurora_i18n::tr!("fs-simple-view-full")) {
        request(ui.ctx(), Request::Simple(false));
    }
    true
}
