//! The list of the event reminders (World › Event reminders…).

use super::store::{BEFORE, Reminder, Stage};
use super::{WINDOW, before_text, set_open, until, when};
use crate::theme::Palette;
use crate::ui::widgets::{self, ActionKind, Floater};
use aurora_i18n::tr;
use egui::{RichText, Vec2, pos2, vec2};
use glam::DVec3;

/// What a click asks of the app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Teleport(DVec3),
    Map(DVec3),
    /// The reminder of this event goes.
    Remove(u32),
    /// "Minutes before", for all of them.
    Before(u16),
    /// Search opens on its events.
    FindEvents,
}

/// Draws the window; the clicks of this frame.
pub fn show(ctx: &egui::Context, p: &Palette, list: &[Reminder], before: u16, now: i64) -> Option<Request> {
    let mut open = super::is_open(ctx);
    if !open {
        return None;
    }
    let area = crate::ui::layout::work_area(ctx);
    let mut out = None;
    Floater::new(
        WINDOW,
        tr!("fs-reminder-title"),
        pos2(area.left() + 90.0, area.top() + 90.0),
        vec2(400.0, 300.0),
    )
    .help(tr!("fs-reminder-help"))
    .steady_size()
    .show(ctx, p, &mut open, |ui| body(ui, p, list, before, now, &mut out));
    if !open {
        set_open(ctx, false);
    }
    out
}

fn body(ui: &mut egui::Ui, p: &Palette, list: &[Reminder], before: u16, now: i64, out: &mut Option<Request>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tr!("fs-reminder-notice-label")).color(p.ink));
        egui::ComboBox::from_id_salt("fs_event_reminders_before")
            .selected_text(RichText::new(before_text(before)).color(p.ink))
            .show_ui(ui, |ui| {
                for choice in BEFORE {
                    if ui.selectable_label(choice == before, before_text(choice)).clicked() && choice != before {
                        *out = Some(Request::Before(choice));
                    }
                }
            });
    });
    ui.add_space(4.0);
    if list.is_empty() {
        ui.add_space(8.0);
        ui.add(egui::Label::new(RichText::new(tr!("fs-reminder-none")).color(p.muted)).wrap());
        ui.add_space(8.0);
        let find = widgets::action_button(ui, p, "search", tr!("fs-reminder-find"), ActionKind::Primary, Vec2::new(0.0, 26.0));
        if find.clicked() {
            *out = Some(Request::FindEvents);
        }
        return;
    }
    crate::ui::scroll_area::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for reminder in list {
                row(ui, p, reminder, now, out);
            }
        });
}

fn row(ui: &mut egui::Ui, p: &Palette, r: &Reminder, now: i64, out: &mut Option<Request>) {
    let zone = crate::ui::bars::clock::zone();
    egui::Frame::new()
        .fill(p.field)
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            // the name's line, then the small ones: a row as high as its text
            let small = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(12.0)));
            let height = ui.text_style_height(&egui::TextStyle::Body) + if r.region.is_empty() { 1.0 } else { 2.0 } * (small + 2.0);
            let size = vec2(ui.available_width(), height);
            ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if widgets::icon_button(ui, p, "trash-filled", tr!("fs-reminder-remove"), true) {
                    *out = Some(Request::Remove(r.event));
                }
                let place = r.position();
                if widgets::icon_button(ui, p, "map", tr!("common-map"), place.is_some()) {
                    *out = place.map(Request::Map);
                }
                if widgets::icon_button(ui, p, "location-filled", tr!("common-teleport-3"), place.is_some()) {
                    *out = place.map(Request::Teleport);
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let line = |ui: &mut egui::Ui, text: RichText, whole: &str| {
                        ui.add(egui::Label::new(text).truncate()).on_hover_text(whole);
                    };
                    line(ui, RichText::new(&r.name).strong().color(p.ink), &r.name);
                    let time = format!("{} · {}", when(r.start, zone), until(Stage::of(r.start, now)));
                    line(ui, RichText::new(&time).size(12.0).color(p.ink), &time);
                    if !r.region.is_empty() {
                        line(ui, RichText::new(&r.region).size(12.0).color(p.muted), &r.region);
                    }
                });
            });
        });
}
