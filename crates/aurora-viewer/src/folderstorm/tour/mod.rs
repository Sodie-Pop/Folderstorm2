//! Help › What Folderstorm2 adds: one short card per feature of the fork,
//! with the buttons that open it, show its setting or give it a key.
//!
//! The window never opens by itself. A card that was not there at the last
//! visit comes first and is marked "New"; at the first visit none is, since
//! all of them would be. The fork's toolbar buttons are offered here too,
//! until they are added or the offer is turned down.

pub mod cards;
#[cfg(test)]
mod tests;
mod window;

#[cfg(test)]
pub use window::key_link;
pub use window::{Facts, Request, show};

use crate::theme::Palette;
use aurora_i18n::tr;
use cards::{CARDS, Card};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const WINDOW: &str = "fs_tour";
pub const ICON: &str = "sparkles-filled";

/// The fork's toolbar commands, in the order they are added.
pub const BUTTONS: [&str; 3] = ["workspaces", "layout_toggle", "gesture_board"];

/// What is kept in the settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    /// The cards shown at an earlier visit. Those of a later version are
    /// kept as they are.
    pub seen: BTreeSet<String>,
    /// The toolbar buttons were added from here, or the offer turned down.
    pub buttons_offered: bool,
}

impl Store {
    /// The window opens: the cards that are new since the last visit. All
    /// of them count as seen from now on.
    pub fn visit(&mut self) -> BTreeSet<&'static str> {
        let first = self.seen.is_empty();
        let mut fresh = BTreeSet::new();
        for card in CARDS {
            if self.seen.insert(card.id.to_owned()) && !first {
                fresh.insert(card.id);
            }
        }
        fresh
    }
}

/// The cards in the order they are shown: the new ones first.
fn ordered(fresh: &BTreeSet<&'static str>) -> impl Iterator<Item = (&'static Card, bool)> {
    let pick = |new: bool| {
        CARDS
            .iter()
            .map(|card| (card, fresh.contains(card.id)))
            .filter(move |(_, is_new)| *is_new == new)
    };
    pick(true).chain(pick(false))
}

/// What the window keeps while the viewer runs.
#[derive(Clone, Default)]
struct State {
    open: bool,
    /// This opening was counted (`Store::visit`).
    counted: bool,
    fresh: BTreeSet<&'static str>,
    /// Toolbar buttons still to add. The toolbar takes one change a frame.
    adding: Vec<&'static str>,
}

fn state_id() -> egui::Id {
    egui::Id::unique("fs_tour_state")
}

fn load(ctx: &egui::Context) -> State {
    ctx.data(|d| d.get_temp(state_id())).unwrap_or_default()
}

fn keep(ctx: &egui::Context, state: State) {
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
}

pub fn is_open(ctx: &egui::Context) -> bool {
    load(ctx).open
}

/// A shown window closes, a minimized one expands, a closed one opens.
pub fn toggle(ctx: &egui::Context) {
    let mut state = load(ctx);
    crate::ui::widgets::toggle_floater(ctx, WINDOW, &mut state.open);
    keep(ctx, state);
}

/// Counts a new opening: true once for each, when the settings changed.
pub fn count_visit(ctx: &egui::Context, store: &mut Store) -> bool {
    let mut state = load(ctx);
    if state.open == state.counted {
        return false;
    }
    state.counted = state.open;
    let before = store.seen.len();
    if state.open {
        state.fresh = store.visit();
    }
    keep(ctx, state);
    store.seen.len() != before
}

/// The buttons to add, one a frame.
pub fn add_buttons(ctx: &egui::Context, buttons: Vec<&'static str>) {
    let mut state = load(ctx);
    state.adding = buttons;
    keep(ctx, state);
}

pub fn next_button(ctx: &egui::Context) -> Option<&'static str> {
    let mut state = load(ctx);
    if state.adding.is_empty() {
        return None;
    }
    let next = state.adding.remove(0);
    ctx.request_repaint();
    keep(ctx, state);
    Some(next)
}

/// The window's title and its menu entry.
pub fn title() -> String {
    tr!("fs-tour-title", product = folderstorm_brand::PRODUCT)
}

/// The Help menu's entry (the hook of `ui/bars.rs`).
pub fn menu_item(ui: &mut egui::Ui, p: &Palette) {
    if crate::ui::menu::command(ui, p, "fs-tour-title").item(ICON, &title()) {
        toggle(ui.ctx());
    }
}
