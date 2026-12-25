//! Folderstorm: the items "Add more" lists (`add_list`), kept from one frame
//! to the next.
//!
//! Every frame read every item of the inventory, sorted those that match
//! by names put in lower case again at each comparison, and laid out a row
//! for each: 0.24 s a frame for one letter typed over 100,000 items. The
//! list is read again when the words, the inventory or what is worn change,
//! and only the rows in sight are laid out.

use super::{in_sight, model};
use crate::folderstorm::kept::{AGAIN, kept};
use crate::world::inventory::Inventory;
use rayon::prelude::*;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;
use uuid::Uuid;

/// The clothes, body parts and objects not worn whose name holds `words`
/// (in lower case), sorted by name; without words, those that lie in no
/// folder. An item listed may be gone since.
pub(super) fn list(ctx: &egui::Context, inv: &Inventory, words: &str) -> Arc<Vec<Uuid>> {
    let key = (words.to_owned(), inv.root);
    kept(ctx, "add_more", key, inv.generation, AGAIN, || found(inv, words))
}

fn found(inv: &Inventory, words: &str) -> Vec<Uuid> {
    let worn: HashSet<Uuid> = model::cof(inv)
        .map(|id| model::folder_links(inv, id))
        .unwrap_or_default()
        .into_iter()
        .map(|link| link.target)
        .collect();
    let mut items: Vec<_> = inv
        .items
        .par_iter()
        .filter(|(id, it)| {
            matches!(it.asset_type, 5 | 6 | 13)
                && (!words.is_empty() || it.parent == inv.root)
                && !worn.contains(*id)
                && inv.folders.get(&it.parent).is_some_and(|f| !f.library)
                && (words.is_empty() || it.name.to_lowercase().contains(words))
        })
        .map(|(id, it)| (crate::natural_order::key(&it.name), *id))
        .collect();
    // (equal names keep one order from one reading to the next)
    items.par_sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    items.into_iter().map(|(_, id)| id).collect()
}

/// Of `rows` rows of `pitch` points, the first starting at `top`, those in
/// sight of the viewport `view`, give or take a row (`in_sight`).
pub(super) fn rows_in_sight(top: f32, pitch: f32, rows: usize, view: egui::Rect) -> Range<usize> {
    let at = |y: f32| ((y - top) / pitch).clamp(0.0, rows as f32) as usize;
    let mut range = at(view.top()).saturating_sub(3)..(at(view.bottom()) + 3).min(rows);
    while !range.is_empty() && !in_sight(top + range.start as f32 * pitch, pitch, view) {
        range.start += 1;
    }
    while !range.is_empty() && !in_sight(top + (range.end - 1) as f32 * pitch, pitch, view) {
        range.end -= 1;
    }
    range
}

/// Leaves the room of `rows` rows that are not drawn, and the automatic ids
/// they would have taken (`skip_row`).
pub(super) fn skip_rows(ui: &mut egui::Ui, rows: usize, pitch: f32) {
    if rows > 0 {
        ui.add_space(rows as f32 * pitch);
        ui.skip_ahead_auto_ids(rows);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AppearanceUi, tests};
    use super::*;
    use crate::folderstorm::kept::tests::at;
    use aurora_net::inventory::InvItem;

    fn item(n: u128, parent: Uuid, name: &str) -> InvItem {
        InvItem {
            id: Uuid::from_u128(n),
            parent,
            name: name.into(),
            asset_type: 6,
            inv_type: 6,
            ..Default::default()
        }
    }

    fn names(inv: &Inventory, ids: &[Uuid]) -> Vec<String> {
        ids.iter().map(|id| inv.items[id].name.clone()).collect()
    }

    /// An outfit folder that is not the Library's.
    fn somewhere(inv: &Inventory) -> Uuid {
        let mut ids: Vec<_> = inv.folders.values().filter(|f| !f.library).map(|f| f.info.id).collect();
        ids.sort();
        ids[0]
    }

    #[test]
    fn add_more_lists_the_items_not_worn_by_name() {
        let mut world = tests::wardrobe(0);
        let inv = &mut world.inventory;
        let folder = somewhere(inv);
        let mut note = item(9_004, folder, "Zqx note");
        note.asset_type = 7;
        inv.add_items(vec![
            item(9_001, folder, "zqx 10"),
            item(9_002, folder, "ZQX 9"),
            item(9_003, Uuid::from_u128(1), "zqx nowhere"),
            note,
        ]);
        let ctx = egui::Context::default();
        at(&ctx, 5.0);
        assert_eq!(names(inv, &list(&ctx, inv, "zqx")), ["ZQX 9", "zqx 10"], "numbers by value");
        // the same words of the same inventory: not read again
        assert!(Arc::ptr_eq(&list(&ctx, inv, "zqx"), &list(&ctx, inv, "zqx")));
        assert_eq!(list(&ctx, inv, "zqx 1").len(), 1, "other words: at once");
        // worn: no more to add
        let cof = model::cof(inv).expect("the current outfit");
        let mut link = item(9_006, cof, "ZQX 9");
        link.asset_type = 24;
        link.asset_id = Uuid::from_u128(9_002);
        inv.add_items(vec![link, item(9_005, folder, "Zqx 1")]);
        inv.generation += 1;
        at(&ctx, 6.0);
        assert_eq!(names(inv, &list(&ctx, inv, "zqx")), ["Zqx 1", "zqx 10"]);
    }

    #[test]
    fn rows_in_sight_are_those_one_by_one() {
        let view = egui::Rect::from_min_max(egui::pos2(0.0, 100.0), egui::pos2(200.0, 400.0));
        for rows in [0, 1, 5, 40, 3000] {
            for top in [-70_000.0, -5000.0, -26.0, 0.0, 99.0, 100.0, 380.0, 425.0, 900.0] {
                let range = rows_in_sight(top, 25.0, rows, view);
                let one_by_one: Vec<_> = (0..rows).filter(|i| in_sight(top + *i as f32 * 25.0, 25.0, view)).collect();
                assert_eq!(range.collect::<Vec<_>>(), one_by_one, "{rows} rows from {top}");
            }
        }
    }

    /// Scrolled down a long list, the rows in sight are those the whole
    /// list has there, and few others are laid out.
    #[test]
    fn a_long_list_of_items_to_add_lays_out_what_is_in_sight() {
        let ctx = egui::Context::default();
        crate::theme::Theme::default().apply(&ctx, 1.0);
        let mut world = tests::wardrobe(0);
        let folder = somewhere(&world.inventory);
        world
            .inventory
            .add_items((0..2000).map(|n| item(50_000 + n, folder, &format!("zqx {n}"))).collect());
        world.inventory.generation += 1;
        let mut st = AppearanceUi::default();
        st.open(1, true);
        st.adding = true;
        st.add_search = "zqx".into();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let mut frame = |events: Vec<egui::Event>| {
            let time = ctx.input(|i| i.time) + 0.1;
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(time),
                events,
                ..Default::default()
            };
            fn rows(shape: &egui::Shape, into: &mut Vec<(usize, f32)>) {
                match shape {
                    egui::Shape::Text(text) => {
                        let number = text.galley.text().strip_prefix("zqx ").and_then(|n| n.parse().ok());
                        into.extend(number.map(|n| (n, text.pos.y)));
                    }
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| rows(shape, into)),
                    _ => {}
                }
            }
            let mut drawn = Vec::new();
            for clipped in &tests::draw_output(&ctx, &mut world, &mut st, raw).1 {
                rows(&clipped.shape, &mut drawn);
            }
            drawn
        };
        for _ in 0..4 {
            frame(vec![]);
        }
        let first = frame(vec![]);
        assert_eq!(first[0].0, 0, "the top of the list");
        assert!(first.len() > 5 && first.len() < 60, "{} rows laid out", first.len());
        let pitch = first[1].1 - first[0].1;
        assert!(
            first
                .windows(2)
                .all(|two| two[1].0 == two[0].0 + 1 && (two[1].1 - two[0].1 - pitch).abs() < 0.1)
        );
        // over the list, down by thousands of points
        let over = egui::pos2(300.0, first[4].1);
        for _ in 0..30 {
            frame(vec![
                egui::Event::PointerMoved(over),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -1000.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        // (off the list again: a row's tip holds its name too)
        let mut last = frame(vec![egui::Event::PointerGone]);
        for _ in 0..20 {
            last = frame(vec![]);
        }
        assert!(last[0].0 > 500, "scrolled to {}", last[0].0);
        assert!(last.len() > 5 && last.len() < 60, "{} rows laid out", last.len());
        // each row lies where the rows before it put it
        let scrolled = first[0].1 - last[0].1 + last[0].0 as f32 * pitch;
        for (n, y) in last {
            assert!((first[0].1 + n as f32 * pitch - scrolled - y).abs() < 1.0, "row {n}");
        }
    }
}
