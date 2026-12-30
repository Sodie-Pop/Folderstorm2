//! The pages of Preferences in Simple view: a short list, and a row that
//! shows them all until the window closes. The search and a link to a page
//! reach every setting as before.

use super::{active, frame, just_drawn};
use crate::theme::Palette;
use crate::ui::options::Page;

/// The pages kept in the list.
pub const PAGES: [Page; 8] = [
    Page::Aurora,
    Page::Graphics,
    Page::Chat,
    Page::Sound,
    Page::Privacy,
    Page::Appearance,
    Page::Accessibility,
    Page::Controls,
];

/// The frame at which the whole list was last asked for and drawn.
fn all_id() -> egui::Id {
    egui::Id::unique("fs_simple_view_all_pages")
}

/// Whether the list is the short one. "Show all settings" holds as long as
/// the list is drawn frame after frame: closing Preferences ends it.
pub fn short(ctx: &egui::Context, searching: bool) -> bool {
    if !active(ctx) {
        return false;
    }
    let all = ctx.data(|d| d.get_temp::<u64>(all_id())).is_some_and(|last| just_drawn(ctx, last));
    if all {
        let frame = frame(ctx);
        ctx.data_mut(|d| d.insert_temp(all_id(), frame));
    }
    !all && !searching
}

/// Whether the list shows `page`: the page open always is, whatever led
/// there.
pub fn listed(short: bool, page: Page, open: Page) -> bool {
    !short || page == open || PAGES.contains(&page)
}

/// The last row of the short list.
pub fn all_row(ui: &mut egui::Ui, p: &Palette, short: bool) {
    if !short {
        return;
    }
    ui.add_space(8.0);
    let label = aurora_i18n::tr!("fs-simple-view-all-settings");
    if crate::ui::widgets::navigation_beside(ui, p, "adjustments-filled", label, false, 0.0).clicked() {
        let frame = frame(ui.ctx());
        ui.ctx().data_mut(|d| d.insert_temp(all_id(), frame));
    }
}
