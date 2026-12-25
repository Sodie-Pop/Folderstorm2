//! Folderstorm: a long list of cards of any height lays out the ones in
//! sight only.
//!
//! A card's height is known once it was laid out: a list lays all its
//! cards out the first time, then leaves the room of those out of sight.
//! The heights are forgotten when what they depend on changes for all of
//! them (the list's width, the size of the text).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

/// Cards this far above or below the list are laid out too, in points.
const AROUND: f32 = 60.0;

/// The width, the pixels per point and the text's height, as bits.
type Room = [u32; 3];

type Known = Arc<Mutex<(Room, HashMap<u64, f32>)>>;

pub struct Cards {
    known: Known,
}

impl Cards {
    /// The cards of the list `name`, `count` of them, about to be drawn in
    /// `ui` one below the other.
    pub fn new(ui: &egui::Ui, name: &'static str, count: usize) -> Self {
        let id = egui::Id::unique("folderstorm_cards").with(name);
        let room = [
            ui.available_width(),
            ui.ctx().pixels_per_point(),
            ui.text_style_height(&egui::TextStyle::Body),
        ]
        .map(f32::to_bits);
        let known = ui.data_mut(|data| data.get_temp_mut_or_default::<Known>(id).clone());
        {
            let mut kept = known.lock().unwrap_or_else(PoisonError::into_inner);
            // (cards that are gone, or that changed, leave their heights)
            if kept.0 != room || kept.1.len() > count * 2 + 64 {
                *kept = (room, HashMap::new());
            }
        }
        Self { known }
    }

    /// Draws a card, or leaves its room when it is out of sight (None).
    /// `what` is all that its height depends on: cards alike there share it.
    pub fn show<R>(&self, ui: &mut egui::Ui, what: impl Hash, draw: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        what.hash(&mut hasher);
        let key = hasher.finish();
        let height = self.known.lock().unwrap_or_else(PoisonError::into_inner).1.get(&key).copied();
        if let Some(height) = height {
            let (top, view) = (ui.cursor().top(), ui.clip_rect().expand(AROUND));
            if top > view.bottom() || top + height < view.top() {
                // (one automatic id, as `scope` below takes: the cards
                // after it keep theirs)
                ui.allocate_space(egui::vec2(0.0, height));
                return None;
            }
        }
        let drawn = ui.scope(draw);
        let height = drawn.response.rect.height();
        self.known.lock().unwrap_or_else(PoisonError::into_inner).1.insert(key, height);
        Some(drawn.inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cards laid out and where they lie, with the list's height, at a
    /// scroll offset; `all`: every card is laid out.
    fn frame(ctx: &egui::Context, lines: &[usize], offset: f32, all: bool) -> (Vec<(usize, f32, egui::Id)>, f32) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))),
            ..Default::default()
        };
        let mut drawn = Vec::new();
        let mut height = 0.0;
        let mut output = ctx.run_ui(raw, |ui| {
            drawn.clear();
            let list = crate::ui::scroll_area::ScrollArea::vertical()
                .max_height(200.0)
                .auto_shrink([false, false])
                .vertical_scroll_offset(offset)
                .show(ui, |ui| {
                    let cards = Cards::new(ui, if all { "all" } else { "sight" }, lines.len());
                    if all {
                        *cards.known.lock().unwrap() = Default::default();
                    }
                    for (i, lines) in lines.iter().enumerate() {
                        cards.show(ui, lines, |ui| {
                            let top = ui.cursor().top();
                            let text = vec![format!("card {i}"); *lines].join("\n");
                            let label = egui::Frame::group(ui.style()).show(ui, |ui| ui.label(text)).inner;
                            drawn.push((i, top, label.id));
                        });
                    }
                });
            height = list.content_size.y;
        });
        output.textures_delta.clear();
        (drawn, height)
    }

    #[test]
    fn cards_in_sight_lie_where_the_whole_list_puts_them() {
        let ctx = egui::Context::default();
        let mut lines: Vec<usize> = (0..200).map(|i| 1 + i * 7 % 5).collect();
        let first = frame(&ctx, &lines, 0.0, false).0;
        assert!(first.len() >= 5, "no height is known yet"); // (five heights in all)
        for offset in [0.0, 333.0, 5000.0, 9000.0] {
            frame(&ctx, &lines, offset, false);
            let (some, height) = frame(&ctx, &lines, offset, false);
            let (every, whole) = frame(&ctx, &lines, offset, true);
            assert!(some.len() > 3 && some.len() < 25, "{} cards at {offset}", some.len());
            assert_eq!(height, whole);
            let there: Vec<_> = every.into_iter().filter(|card| some.iter().any(|s| s.0 == card.0)).collect();
            assert_eq!(some, there, "the same places and ids at {offset}");
        }
        // a card that changed is laid out again, wherever it is
        lines[150] = 9;
        assert!(frame(&ctx, &lines, 0.0, false).0.iter().any(|card| card.0 == 150));
        assert!(!frame(&ctx, &lines, 0.0, false).0.iter().any(|card| card.0 == 150));
    }
}
