//! The guard for no-copy items: rezzing one takes it out of the inventory,
//! and the viewer kept no trace of it.
//!
//! - It asks first when the land returns other people's objects ("Your only
//!   copy. This land returns objects after 10 minutes.").
//! - It remembers where each one was left: World › Left in-world…, with
//!   *Teleport*, *Show on map*, and a mark once the item is back in the
//!   inventory.
//!
//! What came back is recognised by its name, its creator and the date it
//! entered the inventory: the server does not say which object an item was.
//! So it can be wrong, and the user can tick a line by hand.
//!
//! The list is on this PC only, and knows only what this viewer rezzed.
//!
//! - [`store`]: the list and the rules. Pure.
//! - `window`: the list and the question.
//! - `app/folderstorm_left_in_world.rs`: holds a drop while the question is
//!   open, writes the list and looks for what came back.

pub mod store;
#[cfg(test)]
mod tests;
mod window;

use crate::theme::Palette;
use aurora_i18n::tr;

pub use window::{Answer, Request, View, ask, show};

/// The window's id.
pub const WINDOW: &str = "fs_left_in_world";
const ICON: &str = "package";

fn open_id() -> egui::Id {
    egui::Id::unique("fs_left_in_world_open")
}

/// Whether the window is open.
pub fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false)
}

fn set_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(open_id(), open));
}

/// Opens the window (expanded).
pub fn open(ctx: &egui::Context) {
    let mut open = is_open(ctx);
    crate::ui::widgets::open_floater(ctx, WINDOW, &mut open);
    set_open(ctx, open);
}

/// The World menu's entry (the hook of `ui/bars.rs`): a window shown
/// closes, a minimized one expands, a closed one opens.
pub fn menu_item(ui: &mut egui::Ui, p: &Palette) {
    if crate::ui::menu::command(ui, p, "fs-left-menu").item(ICON, tr!("fs-left-menu")) {
        let ctx = ui.ctx();
        let mut open = is_open(ctx);
        crate::ui::widgets::toggle_floater(ctx, WINDOW, &mut open);
        set_open(ctx, open);
    }
}

/// "10 minutes", "4 hours".
pub fn duration(minutes: u32) -> String {
    if minutes >= 60 && minutes.is_multiple_of(60) {
        tr!("fs-left-hours", count = minutes / 60)
    } else {
        tr!("fs-left-minutes", count = minutes)
    }
}

/// "26 Dec 2026, 20:00 SLT", in the clock's zone and its 12 or 24 hours.
fn when(unix: i64) -> String {
    use crate::ui::{bars::clock, land};
    let zone = clock::zone();
    let (year, month, day, _, hour, minute, _) = land::parts_at(unix, clock::offset(zone, unix));
    tr!(
        "fs-left-when",
        day = day,
        month = land::months()[(month.max(1) - 1).min(11)],
        year = year.to_string(),
        time = clock::hour_text(hour, minute, "", clock::chat_twelve_hours()),
        zone = clock::zone_name(zone, unix)
    )
}
