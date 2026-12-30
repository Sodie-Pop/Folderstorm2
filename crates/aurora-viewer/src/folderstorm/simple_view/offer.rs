//! The question of an account's first logins in this viewer: Simple view or
//! the full one (`Saved::offers`). An answer ends it; put off, it comes back
//! once.

use super::menu::{FULL_ICON, ICON};
use crate::theme::Palette;
use crate::ui::widgets;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Simple,
    Full,
    /// Nothing chosen: the full viewer stays, and the next login asks again
    /// if it still may.
    Later,
}

/// The question. Escape and a click outside choose nothing.
pub fn show(ctx: &egui::Context, p: &Palette) -> Option<Answer> {
    let mut answer = None;
    let modal = widgets::Modal::new(egui::Id::unique("fs_simple_view_offer")).show(ctx, |ui| {
        ui.set_width(440.0);
        let text = |ui: &mut egui::Ui, text: &str, color| {
            ui.add(egui::Label::new(egui::RichText::new(text).size(12.5).color(color)).wrap());
        };
        ui.label(
            egui::RichText::new(aurora_i18n::tr!("fs-simple-view-offer-title"))
                .size(15.0)
                .strong()
                .color(p.ink),
        );
        ui.add_space(6.0);
        text(ui, aurora_i18n::tr!("fs-simple-view-offer-text"), p.ink);
        ui.add_space(6.0);
        text(ui, aurora_i18n::tr!("fs-simple-view-offer-later"), p.muted);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let size = egui::vec2(0.0, 28.0);
            for (choice, icon, label, kind) in [
                (
                    Answer::Simple,
                    ICON,
                    aurora_i18n::tr!("fs-simple-view-offer-simple"),
                    widgets::ActionKind::Primary,
                ),
                (
                    Answer::Full,
                    FULL_ICON,
                    aurora_i18n::tr!("fs-simple-view-full"),
                    widgets::ActionKind::Flat,
                ),
                (
                    Answer::Later,
                    "",
                    aurora_i18n::tr!("fs-simple-view-offer-not-now"),
                    widgets::ActionKind::Flat,
                ),
            ] {
                if widgets::action_button(ui, p, icon, label, kind, size).clicked() {
                    answer = Some(choice);
                }
            }
        });
    });
    if modal.should_close() && answer.is_none() {
        answer = Some(Answer::Later);
    }
    answer
}
