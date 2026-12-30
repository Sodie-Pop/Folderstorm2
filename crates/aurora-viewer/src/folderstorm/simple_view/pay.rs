//! Payments in Simple view: every one is confirmed, unless the resident
//! said not to ask up to an amount of their own. The confirmation is
//! Aurora's (`ui/pay.rs`, `needs_confirmation`), given other rules; the
//! account's own settings are left alone and hold again in the full viewer.

use super::{Request, active, frame, just_drawn, request, shown, store::PAY_LIMIT};
use crate::theme::Palette;
use crate::ui::widgets;

/// Whether payments are confirmed, and above which amount: the settings'
/// (`own`), or Simple view's.
pub fn rules(ctx: &egui::Context, own: (bool, i32)) -> (bool, i32) {
    let shown = shown(ctx);
    if shown.simple { (true, shown.pay_limit.unwrap_or(0)) } else { own }
}

/// Why the payment is asked, when no amount is let through: in place of
/// "Asked above L$ 0". True when it was said.
pub fn why(ui: &mut egui::Ui, p: &Palette) -> bool {
    let shown = shown(ui.ctx());
    let every = shown.simple && shown.pay_limit.is_none();
    if every {
        let text = egui::RichText::new(aurora_i18n::tr!("fs-simple-view-pay-why"));
        ui.label(text.size(11.5).color(p.muted));
    }
    every
}

/// The "Don't ask again" line of the confirmation on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    on: bool,
    limit: i32,
    /// The frame it was last drawn.
    frame: u64,
}

fn line_id() -> egui::Id {
    egui::Id::unique("fs_simple_view_pay_line")
}

/// The line, while the confirmation stays on screen; a new confirmation
/// starts unticked.
fn line(ctx: &egui::Context) -> Option<Line> {
    ctx.data(|d| d.get_temp::<Line>(line_id()))
        .filter(|line| just_drawn(ctx, line.frame))
}

/// An amount of L$ to choose, at least 1.
pub fn amount(ui: &mut egui::Ui, limit: &mut i32) -> egui::Response {
    ui.add(
        egui::DragValue::new(limit)
            .custom_parser(aurora_i18n::parse_number)
            .range(1..=i32::MAX)
            .speed(1.0)
            .suffix(format!(" {}", aurora_i18n::currency())),
    )
}

/// The hook of each payment confirmation: "Don't ask again for payments up
/// to" an amount, in Simple view. Kept only if the payment is made
/// ([`sent`]).
pub fn dont_ask(ui: &mut egui::Ui, p: &Palette) {
    if !active(ui.ctx()) {
        return;
    }
    let mut line = line(ui.ctx()).unwrap_or(Line {
        on: false,
        limit: shown(ui.ctx()).pay_limit.unwrap_or(PAY_LIMIT),
        frame: 0,
    });
    ui.horizontal_wrapped(|ui| {
        widgets::checkbox(ui, p, &mut line.on, aurora_i18n::tr!("fs-simple-view-pay-dont-ask"));
        if amount(ui, &mut line.limit).changed() {
            line.on = true;
        }
    });
    line.frame = frame(ui.ctx());
    ui.ctx().data_mut(|d| d.insert_temp(line_id(), line));
}

/// A payment leaves: the line of its confirmation, if ticked, is kept.
pub fn sent(ctx: &egui::Context) {
    let Some(line) = line(ctx) else { return };
    ctx.data_mut(|d| d.remove::<Line>(line_id()));
    if line.on && active(ctx) {
        request(ctx, Request::PayLimit(Some(line.limit)));
    }
}
