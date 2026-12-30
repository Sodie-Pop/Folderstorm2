//! The window of the cards.

use super::cards::{Card, Open};
use super::{WINDOW, keep, load, ordered};
use crate::keybinds::Action;
use crate::theme::Palette;
use crate::ui::widgets::{self, ActionKind, Floater};
use aurora_i18n::tr;
use egui::{RichText, Vec2, pos2, vec2};

/// What a click asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Open(Open),
    /// The row of Preferences this link leads to.
    Setting(String),
    AddButtons,
    /// "No, thanks" to the buttons.
    Decline,
}

/// What the window needs to know.
pub struct Facts<'a> {
    /// The first key of an action, as it is shown.
    pub key: &'a dyn Fn(Action) -> Option<String>,
    /// The toolbar buttons offered; none, no offer.
    pub offer: &'a [&'static str],
}

const BUTTON: Vec2 = Vec2::new(0.0, 26.0);

/// Draws the window; the click of this frame.
pub fn show(ctx: &egui::Context, p: &Palette, facts: &Facts) -> Option<Request> {
    let state = load(ctx);
    if !state.open {
        return None;
    }
    let mut open = true;
    let mut out = None;
    let area = crate::ui::layout::work_area(ctx);
    Floater::new(
        WINDOW,
        super::title(),
        pos2(area.left() + 120.0, area.top() + 60.0),
        vec2(470.0, 520.0),
    )
    .steady_size()
    .show(ctx, p, &mut open, |ui| {
        if !facts.offer.is_empty() {
            offer(ui, p, facts.offer, &mut out);
        }
        crate::ui::scroll_area::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (card, fresh) in ordered(&state.fresh) {
                    ui.push_id(card.id, |ui| row(ui, p, card, fresh, facts, &mut out));
                }
            });
    });
    if !open {
        let mut state = load(ctx);
        state.open = false;
        keep(ctx, state);
    }
    out
}

fn frame(ui: &egui::Ui, fill: egui::Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .inner_margin(egui::Margin::symmetric(10, 8))
}

/// The toolbar buttons, above the cards.
fn offer(ui: &mut egui::Ui, p: &Palette, buttons: &[&str], out: &mut Option<Request>) {
    let names: Vec<&str> = buttons
        .iter()
        .filter_map(|id| crate::ui::toolbar::command(id))
        .map(|command| command.label())
        .collect();
    frame(ui, p.raised).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(tr!("fs-tour-buttons")).color(p.ink)).wrap());
        ui.horizontal_wrapped(|ui| {
            let add = widgets::action_button(ui, p, "plus", tr!("fs-tour-buttons-add"), ActionKind::Primary, BUTTON);
            if add.on_hover_text(names.join(" · ")).clicked() {
                *out = Some(Request::AddButtons);
            }
            if widgets::flat_button(ui, p, tr!("fs-tour-buttons-no")).clicked() {
                *out = Some(Request::Decline);
            }
        });
    });
    ui.add_space(6.0);
}

fn row(ui: &mut egui::Ui, p: &Palette, card: &Card, fresh: bool, facts: &Facts, out: &mut Option<Request>) {
    frame(ui, p.field).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            if let Some(icon) = crate::ui::icons::global(card.icon) {
                ui.add(egui::Image::new((icon.id(), Vec2::splat(16.0))).tint(p.violet));
            }
            ui.add(egui::Label::new(RichText::new(aurora_i18n::text(card.title)).strong().color(p.ink)).truncate());
            if fresh {
                let (ink, fill) = widgets::active_tag_colors(p);
                let (galley, width) = widgets::tag_pill_layout(ui, tr!("fs-tour-new"), ink);
                let (rect, _) = ui.allocate_exact_size(vec2(width, 18.0), egui::Sense::hover());
                widgets::paint_tag_pill(ui, galley, rect, ink, fill);
            }
        });
        ui.add(egui::Label::new(RichText::new(aurora_i18n::text(card.text)).size(12.5).color(p.muted)).wrap());
        ui.horizontal_wrapped(|ui| {
            if let Some(open) = card.open {
                let label = match open {
                    Open::Inventory => tr!("fs-tour-open-inventory"),
                    Open::Appearance => tr!("fs-tour-open-appearance"),
                    _ => tr!("common-open"),
                };
                if widgets::action_button(ui, p, "arrow-right", label, ActionKind::Flat, BUTTON).clicked() {
                    *out = Some(Request::Open(open));
                }
            }
            if let Some(link) = card.setting
                && widgets::action_button(ui, p, "settings-filled", tr!("fs-tour-setting"), ActionKind::Flat, BUTTON).clicked()
            {
                *out = Some(Request::Setting(link.to_owned()));
            }
            if let Some(action) = card.key {
                let key = (facts.key)(action);
                let label = key.as_deref().unwrap_or(tr!("fs-tour-key"));
                let button = widgets::action_button(ui, p, "keyboard-filled", label, ActionKind::Flat, BUTTON);
                let tip = if key.is_some() {
                    tr!("fs-tour-key-change")
                } else {
                    tr!("fs-tour-key-tip")
                };
                if button.on_hover_text(tip).clicked() {
                    *out = Some(Request::Setting(key_link(action)));
                }
            }
        });
    });
}

/// The link of an action's row in Preferences › Shortcuts
/// (`pages/folderstorm_search.rs`, `shortcut_link`).
pub fn key_link(action: Action) -> String {
    match action {
        Action::Folderstorm(key) => format!("keybinds.Folderstorm.{key:?}"),
        other => format!("keybinds.{other:?}"),
    }
}
