//! The list of the no-copy items left in the world, and the question before
//! one goes on land that returns objects.

use super::store::{Back, Entry, Store};
use super::{WINDOW, duration, set_open, when};
use crate::theme::Palette;
use crate::ui::widgets::{self, ActionKind, Floater, Modal};
use aurora_i18n::tr;
use egui::{RichText, pos2, vec2};
use glam::DVec3;
use uuid::Uuid;

/// What a click asks of the app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Teleport(DVec3),
    Map(DVec3),
    /// The user says that this one is back (or still out).
    Tick(Uuid, bool),
    /// Off the list.
    Forget(Uuid),
    ForgetBack,
    Warn(bool),
    Remember(bool),
}

/// What the window shows besides the list.
pub struct View<'a> {
    pub store: &'a Store,
    pub account: Uuid,
    /// RLVa `@showloc`: no line says where.
    pub hidden: bool,
    /// The folder an item that came back is in now.
    pub folder: &'a dyn Fn(Uuid) -> Option<String>,
}

/// Draws the window; the click of this frame.
pub fn show(ctx: &egui::Context, p: &Palette, view: &View) -> Option<Request> {
    let mut open = super::is_open(ctx);
    if !open {
        return None;
    }
    let area = crate::ui::layout::work_area(ctx);
    let mut out = None;
    Floater::new(
        WINDOW,
        tr!("fs-left-title"),
        pos2(area.left() + 110.0, area.top() + 110.0),
        vec2(430.0, 340.0),
    )
    .help(tr!("fs-left-help"))
    .steady_size()
    .show(ctx, p, &mut open, |ui| body(ui, p, view, &mut out));
    if !open {
        set_open(ctx, false);
    }
    out
}

fn body(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Option<Request>) {
    let choice = |ui: &mut egui::Ui, on: bool, label: &str| {
        let mut now = on;
        let _ = widgets::checkbox(ui, p, &mut now, RichText::new(label).color(p.ink));
        (now != on).then_some(now)
    };
    if let Some(on) = choice(ui, view.store.warn, tr!("fs-left-warn")) {
        *out = Some(Request::Warn(on));
    }
    if let Some(on) = choice(ui, view.store.remember, tr!("fs-left-remember")) {
        *out = Some(Request::Remember(on));
    }
    ui.add_space(6.0);
    let list = view.store.list(view.account);
    if list.is_empty() {
        ui.add(egui::Label::new(RichText::new(tr!("fs-left-none")).color(p.muted)).wrap());
        return;
    }
    if list.iter().any(|e| !e.is_out()) {
        let clear = widgets::action_button(ui, p, "check", tr!("fs-left-clear-back"), ActionKind::Flat, vec2(0.0, 24.0));
        if clear.clicked() {
            *out = Some(Request::ForgetBack);
        }
        ui.add_space(4.0);
    }
    crate::ui::scroll_area::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            // what is still out first, the last one left on top
            for entry in list.iter().filter(|e| e.is_out()).chain(list.iter().filter(|e| !e.is_out())) {
                row(ui, p, view, entry, out);
            }
        });
}

fn row(ui: &mut egui::Ui, p: &Palette, view: &View, e: &Entry, out: &mut Option<Request>) {
    egui::Frame::new()
        .fill(p.field)
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            // the name's line, then the small ones: a row as high as its text
            let small = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(12.0)));
            let height = ui.text_style_height(&egui::TextStyle::Body) + 2.0 * (small + 2.0);
            let size = vec2(ui.available_width(), height);
            ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if widgets::icon_button(ui, p, "x", tr!("fs-left-forget"), true) {
                    *out = Some(Request::Forget(e.item));
                }
                let (icon, tip) = if e.is_out() {
                    ("check", tr!("fs-left-tick-back"))
                } else {
                    ("arrow-back-up", tr!("fs-left-tick-out"))
                };
                if widgets::icon_button(ui, p, icon, tip, true) {
                    *out = Some(Request::Tick(e.item, e.is_out()));
                }
                if e.is_out() {
                    if widgets::icon_button(ui, p, "map", tr!("common-map"), !view.hidden) {
                        *out = Some(Request::Map(e.position()));
                    }
                    if widgets::icon_button(ui, p, "location-filled", tr!("common-teleport-3"), !view.hidden) {
                        *out = Some(Request::Teleport(e.position()));
                    }
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let line = |ui: &mut egui::Ui, text: RichText, whole: &str| {
                        ui.add(egui::Label::new(text).truncate()).on_hover_text(whole);
                    };
                    let color = if e.is_out() { p.ink } else { p.muted };
                    line(ui, RichText::new(&e.name).strong().color(color), &e.name);
                    let place = place(e, view.hidden);
                    line(ui, RichText::new(&place).size(12.0).color(color), &place);
                    let state = state(e, view);
                    line(ui, RichText::new(&state).size(12.0).color(p.muted), &state);
                });
            });
        });
}

/// "Ahern (128, 40, 23)".
pub(super) fn place(e: &Entry, hidden: bool) -> String {
    if hidden {
        return tr!("rlva-hidden-region").to_owned();
    }
    let [x, y, z] = e.local.map(|v| v.round() as i32);
    format!("{} ({x}, {y}, {z})", e.region)
}

/// The date, then what the land does or where the item is now.
pub(super) fn state(e: &Entry, view: &View) -> String {
    let date = when(e.left);
    let more = match e.back {
        Back::No if e.returned_after > 0 => tr!("fs-left-land-returns", time = duration(e.returned_after)),
        Back::No => return date,
        Back::Said => tr!("fs-left-back").to_owned(),
        Back::Item(item) => match (view.folder)(item) {
            Some(folder) => tr!("fs-left-back-in", folder = folder),
            None => tr!("fs-left-back").to_owned(),
        },
    };
    format!("{date} · {more}")
}

/// The answer to the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Rez,
    /// Rez, and never ask again.
    RezAlways,
    Keep,
}

/// "Your only copy": before `name` goes on land that returns objects after
/// `minutes`.
pub fn ask(ctx: &egui::Context, p: &Palette, name: &str, minutes: u32) -> Option<Answer> {
    let never_id = egui::Id::unique("fs_left_in_world_never");
    let mut never = ctx.data(|d| d.get_temp::<bool>(never_id)).unwrap_or(false);
    let mut answer = None;
    let response = Modal::new(egui::Id::unique("fs_left_in_world_ask")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new(tr!("fs-left-ask-title")).size(15.0).strong().color(p.ink));
        ui.add_space(6.0);
        let text = tr!("fs-left-ask", name = name, time = duration(minutes));
        ui.add(egui::Label::new(RichText::new(text).color(p.ink)).wrap());
        ui.add_space(8.0);
        let _ = widgets::checkbox(ui, p, &mut never, RichText::new(tr!("fs-left-ask-never")).color(p.ink));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let size = vec2(0.0, 28.0);
            if widgets::action_button(ui, p, "x", tr!("fs-left-ask-keep"), ActionKind::Primary, size).clicked() {
                answer = Some(Answer::Keep);
            }
            if widgets::action_button(ui, p, "cube", tr!("fs-left-ask-rez"), ActionKind::Flat, size).clicked() {
                answer = Some(if never { Answer::RezAlways } else { Answer::Rez });
            }
        });
    });
    if response.should_close() && answer.is_none() {
        answer = Some(Answer::Keep);
    }
    ctx.data_mut(|d| {
        if answer.is_some() {
            d.remove::<bool>(never_id);
        } else {
            d.insert_temp(never_id, never);
        }
    });
    answer
}
