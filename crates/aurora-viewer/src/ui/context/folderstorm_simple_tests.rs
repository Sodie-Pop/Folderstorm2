use super::super::{Facts, Target, entries};
use super::*;
use crate::world::objects::ObjKey;
use glam::Vec3;
use uuid::Uuid;

const ID: Uuid = Uuid::from_u128(77);

fn object() -> Target {
    Target::Object {
        key: ObjKey { region: 1, local_id: 42 },
        full_id: ID,
        offset: Vec3::ZERO,
    }
}

fn worn() -> Target {
    Target::Attachment {
        key: ObjKey { region: 1, local_id: 42 },
    }
}

fn avatar(own: bool) -> Target {
    Target::Avatar {
        id: ID,
        own,
        attachment: None,
    }
}

/// Everything allowed: an object to touch, sit on, buy, pay, open and take.
fn facts() -> Facts {
    let mut facts = Facts {
        voice: true,
        ..Default::default()
    };
    facts.object.id = ID;
    facts.object.touch = true;
    facts.object.sit = true;
    facts.object.buy = true;
    facts.object.pay = true;
    facts.object.open = true;
    facts.object.take = true;
    facts.object.detach = true;
    facts
}

fn keys(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            Kind::Action(action) => Some(action_key(action)),
            _ => None,
        })
        .collect()
}

/// Every action of a menu, its submenus included, with whether it is
/// enabled.
fn all(entries: &[Entry]) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = entries
        .iter()
        .flat_map(|entry| match &entry.kind {
            Kind::Action(action) => vec![(action_key(action), entry.enabled)],
            Kind::Submenu(children) => all(children),
            _ => Vec::new(),
        })
        .collect();
    out.sort();
    out
}

fn menu(target: &Target, facts: &Facts) -> Vec<Entry> {
    simplify(entries::world_menu(target, facts, Vec3::ZERO))
}

#[test]
fn an_object_shows_what_to_do_with_it_first() {
    assert_eq!(
        keys(&menu(&object(), &facts())),
        [
            "Touch",
            "Sit",
            "Buy",
            "Open",
            "Take",
            "ObjectProfile",
            "Pay",
            "Zoom",
            "ToggleBlockObject",
            "ReportAbuse"
        ]
    );
    // what this object cannot do is not in the way
    let mut plain = Facts::default();
    plain.object.id = ID;
    let first = keys(&menu(&object(), &plain));
    for key in ["Touch", "Sit", "Buy", "Pay", "Open", "Take"] {
        assert!(!first.contains(&key.to_owned()), "{key}");
    }
}

#[test]
fn somebody_shows_the_social_rows_then_block_and_report() {
    assert_eq!(
        keys(&menu(&avatar(false), &facts())),
        [
            "Profile",
            "Im",
            "AddFriend",
            "Call",
            "OfferTeleport",
            "PayResident",
            "Zoom",
            "ToggleBlock",
            "ReportAbuse"
        ]
    );
}

#[test]
fn our_own_avatar_and_what_it_wears_can_always_be_undone() {
    let own = menu(&avatar(true), &facts());
    assert_eq!(keys(&own), ["SitGround", "ToggleFly", OUTFIT, "Profile", "ResetCamera"]);
    assert!(
        own.iter().any(|entry| entry.label == aurora_i18n::tr!("common-remove")),
        "clothing and attachments come off from the first rows"
    );
    let seated = Facts { seated: true, ..facts() };
    for target in [avatar(true), Target::Ground] {
        assert!(keys(&menu(&target, &seated)).contains(&"StandUp".to_owned()));
    }
    let mut stuck = facts();
    stuck.object.stand = true;
    stuck.seated = true;
    assert!(
        keys(&menu(&object(), &stuck)).contains(&"StandUp".to_owned()),
        "from the seat itself"
    );
    assert!(keys(&menu(&worn(), &facts())).contains(&"Detach".to_owned()));
}

#[test]
fn the_ground_shows_sitting_and_the_land() {
    assert_eq!(keys(&menu(&Target::Ground, &facts())), ["SitAt", "Zoom", "AboutLand"]);
}

/// Hidden, never removed: "More" holds the rest, greyed rows included, and
/// nothing is there twice.
#[test]
fn every_row_of_the_full_menu_is_still_there() {
    for target in [object(), worn(), avatar(true), avatar(false), Target::Ground] {
        for facts in [facts(), Facts::default(), Facts { seated: true, ..facts() }] {
            let full = entries::world_menu(&target, &facts, Vec3::ZERO);
            let simple = simplify(full.clone());
            assert_eq!(all(&simple), all(&full));
            assert!(simple.len() <= 14, "{} rows", simple.len());
            let more = simple.iter().filter(|entry| entry.icon == MORE).collect::<Vec<_>>();
            assert_eq!(more.len(), 1);
            assert!(matches!(&simple.last().expect("rows").kind, Kind::Submenu(children) if !children.is_empty()));
        }
    }
}

#[test]
fn no_line_stands_at_an_end_or_beside_another() {
    fn check(entries: &[Entry]) {
        let line = |entry: &Entry| matches!(entry.kind, Kind::Separator);
        assert!(!entries.first().is_some_and(line) && !entries.last().is_some_and(line));
        assert!(entries.windows(2).all(|pair| !(line(&pair[0]) && line(&pair[1]))));
        for entry in entries {
            if let Kind::Submenu(children) = &entry.kind {
                assert!(!children.is_empty());
                check(children);
            }
        }
    }
    for target in [object(), worn(), avatar(true), avatar(false), Target::Ground] {
        // (a greyed or Remove submenu stays as the full viewer draws it)
        let mut rows = menu(&target, &facts());
        rows.retain(|entry| entry.label != aurora_i18n::tr!("common-remove"));
        check(&rows);
    }
}

/// Eight slices, one "More", and nothing lost on the way.
#[test]
fn the_pie_has_one_more_slice_with_all_the_rest() {
    for target in [object(), worn(), avatar(true), avatar(false), Target::Ground] {
        let full = entries::world_menu(&target, &facts(), Vec3::ZERO);
        let pie = for_pie(simplify(full.clone()));
        assert!(pie.len() <= 8);
        assert_eq!(all(&pie), all(&full));
        let more = pie.last().expect("rows");
        assert!(more.icon == MORE);
        assert!(matches!(&more.kind, Kind::Submenu(children) if children.iter().all(|entry| entry.icon != MORE)));
    }
}

/// The texts of a right click on `target`, and whether the preferences of
/// the menus changed.
fn drawn(ctx: &egui::Context, target: &Target, prefs: &mut super::super::Preferences) -> (Vec<String>, bool) {
    fn texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts(shape, out)),
            _ => {}
        }
    }
    let p = crate::theme::Theme::default().palette();
    let mut customization = super::super::Customization::default();
    let mut shown = Some(ContextMenu {
        pos: egui::pos2(100.0, 100.0),
        point: Vec3::ZERO,
        target: target.clone(),
        pie_path: Vec::new(),
        pie_input_frame: None,
    });
    let mut changed = false;
    let mut out = Vec::new();
    for _ in 0..4 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            changed |= super::super::show(ui.ctx(), &p, &mut shown, &facts(), false, prefs, &mut customization);
        });
        output.textures_delta.clear();
        out.clear();
        for clipped in &output.shapes {
            texts(&clipped.shape, &mut out);
        }
    }
    assert!(shown.is_some(), "the menu stays open");
    (out, changed)
}

#[test]
fn the_menu_drawn_is_the_simple_one_and_leaves_the_arrangements_alone() {
    let ctx = egui::Context::default();
    let mut prefs = super::super::Preferences::default();
    let more = aurora_i18n::tr!("fs-simple-view-more").to_owned();
    let edit = aurora_i18n::tr!("common-edit").to_owned();

    let (full, _) = drawn(&ctx, &object(), &mut prefs);
    assert!(full.contains(&edit) && !full.contains(&more), "{full:?}");

    crate::folderstorm::simple_view::publish(
        &ctx,
        crate::folderstorm::simple_view::Shown {
            account: true,
            unavailable: false,
            simple: true,
            pay_limit: None,
        },
    );
    let before = prefs.clone();
    let (simple, changed) = drawn(&ctx, &object(), &mut prefs);
    assert!(simple.contains(&more) && !simple.contains(&edit), "{simple:?}");
    assert!(simple.contains(&aurora_i18n::tr!("common-open").to_owned()));
    assert!(!changed && prefs == before);
}
