//! Simple view (FEATURES 6.4, folderstorm/plans/new-user-mode.md): fewer
//! buttons, menu rows, right-click rows and Preferences pages on screen for
//! somebody new to Second Life, and one button to the full viewer and back.
//!
//! It filters what is drawn and nothing else: no handler, shortcut, link or
//! permission changes, the menu's and the Preferences' searches still reach
//! everything, and the bars an account had come back exactly.
//!
//! - [`store`]: the account's file (its view, the offer, the payments let
//!   through, the bars to put back). No interface.
//! - [`bars`]: the simple bars (`simple.json`), put in place and taken back.
//! - [`menu`]: the main menu's rows to keep, and the switch's own rows.
//! - [`prefs`]: the Preferences pages to keep.
//! - [`pay`]: every payment confirmed, unless under the resident's limit.
//! - [`offer`]: the question of an account's first logins.
//! - `ui/context/folderstorm_simple.rs`: the right-click menus (a child of
//!   `ui::context`, whose rows are private to it).
//! - `app/folderstorm_simple_view.rs`: the app's side, which holds the state.
//!
//! The interface only sees [`Shown`], published at each frame in egui's
//! memory, and leaves its clicks as [`Request`]s for the app's next frame.

pub mod bars;
pub mod menu;
pub mod offer;
pub mod pay;
pub mod prefs;
pub mod store;
#[cfg(test)]
mod tests;

/// What the interface knows of the view of the account logged in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// A session is available to accept changes to the account's view.
    pub account: bool,
    /// The account's file could not be read this login.
    pub unavailable: bool,
    /// Simple view is on.
    pub simple: bool,
    /// Payments up to this many L$ leave without a question in Simple view;
    /// none: every payment is confirmed.
    pub pay_limit: Option<i32>,
}

/// A click of the interface, for the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Simple view on, or the full viewer.
    Simple(bool),
    /// `Shown::pay_limit`, changed.
    PayLimit(Option<i32>),
}

fn shown_id() -> egui::Id {
    egui::Id::unique("fs_simple_view_shown")
}

fn requests_id() -> egui::Id {
    egui::Id::unique("fs_simple_view_requests")
}

pub fn publish(ctx: &egui::Context, shown: Shown) {
    ctx.data_mut(|d| d.insert_temp(shown_id(), shown));
}

pub fn shown(ctx: &egui::Context) -> Shown {
    ctx.data(|d| d.get_temp(shown_id())).unwrap_or_default()
}

/// Whether the interface is drawn in Simple view.
pub fn active(ctx: &egui::Context) -> bool {
    shown(ctx).simple
}

pub fn request(ctx: &egui::Context, request: Request) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<Request>>(requests_id()).push(request));
}

pub fn take_requests(ctx: &egui::Context) -> Vec<Request> {
    ctx.data_mut(|d| d.remove_temp(requests_id())).unwrap_or_default()
}

/// The interface's frame, the same for a window of its own on the desktop.
fn frame(ctx: &egui::Context) -> u64 {
    ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT)
}

/// Something last drawn at the frame `last` was on screen until now.
fn just_drawn(ctx: &egui::Context, last: u64) -> bool {
    frame(ctx).saturating_sub(last) <= 2
}
