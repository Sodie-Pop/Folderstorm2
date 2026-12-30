use super::store::{Back, Entry, MAX, Store, only_copy, returned_after};
use super::*;
use aurora_net::inventory::InvItem;
use aurora_net::types::ParcelInfo;
use egui::{Pos2, Rect, pos2, vec2};
use uuid::Uuid;

const ME: Uuid = Uuid::from_u128(42);
const MAKER: Uuid = Uuid::from_u128(7);
const NOW: i64 = 1_798_257_600;
/// Everything, and everything but Copy.
const ALL: u32 = 0x7fff_ffff;
const NO_COPY: u32 = ALL & !crate::world::inventory::actions::COPY;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn object(n: u128, name: &str, acquired: i64) -> InvItem {
    InvItem {
        id: id(n),
        name: name.into(),
        asset_type: 6,
        inv_type: 6,
        owner: ME,
        owner_mask: NO_COPY,
        base_mask: NO_COPY,
        creator: MAKER,
        created_at: acquired,
        ..Default::default()
    }
}

fn entry(n: u128, name: &str, left: i64) -> Entry {
    Entry {
        item: id(n),
        name: name.into(),
        creator: MAKER,
        region: "Ahern".into(),
        local: [128.4, 40.0, 23.0],
        place: [256_128.0, 256_040.0, 23.0],
        left,
        returned_after: 10,
        back: Back::No,
        not: Vec::new(),
    }
}

fn store(entries: Vec<Entry>) -> Store {
    let mut store = Store::default();
    for entry in entries {
        store.left(ME, entry);
    }
    store
}

#[test]
fn only_objects_the_agent_may_not_copy_are_guarded() {
    assert!(only_copy(&object(1, "Bed", 0), ME));
    let copyable = InvItem {
        owner_mask: ALL,
        ..object(1, "Bed", 0)
    };
    assert!(!only_copy(&copyable, ME));
    let script = InvItem {
        asset_type: 10,
        ..object(1, "Script", 0)
    };
    assert!(!only_copy(&script, ME));
}

#[test]
fn land_returns_what_is_neither_the_owners_nor_its_groups() {
    let (owner, group) = (id(100), id(200));
    let parcel = ParcelInfo {
        owner_id: owner,
        group_id: group,
        other_clean_time: 10,
        ..Default::default()
    };
    assert_eq!(returned_after(&parcel, ME, Uuid::nil()), Some(10));
    assert_eq!(returned_after(&parcel, ME, id(201)), Some(10), "another group");
    assert_eq!(returned_after(&parcel, ME, group), None, "set to the land's group");
    assert_eq!(returned_after(&parcel, owner, Uuid::nil()), None, "our own land");
    let no_group = ParcelInfo {
        group_id: Uuid::nil(),
        ..parcel.clone()
    };
    assert_eq!(
        returned_after(&no_group, ME, Uuid::nil()),
        Some(10),
        "no group is not a group in common"
    );
    for off in [0, -1] {
        let keeps = ParcelInfo {
            other_clean_time: off,
            ..parcel.clone()
        };
        assert_eq!(returned_after(&keeps, ME, Uuid::nil()), None);
    }
}

#[test]
fn an_item_that_comes_back_is_recognised() {
    let mut store = store(vec![entry(1, "Bed", NOW)]);
    // an older one of the same thing, another maker's, a copyable one
    let other_maker = InvItem {
        creator: id(8),
        ..object(3, "Bed", NOW + 600)
    };
    let copyable = InvItem {
        owner_mask: ALL,
        ..object(4, "Bed", NOW + 600)
    };
    let mut items = vec![object(2, "Bed", NOW - 86_400), other_maker, copyable, object(5, "Lamp", NOW + 600)];
    assert!(!store.look(ME, items.iter(), NOW + 700));
    items.push(object(6, "Bed", NOW + 600));
    assert!(store.look(ME, items.iter(), NOW + 700));
    assert_eq!(store.list(ME)[0].back, Back::Item(id(6)));
    assert!(!store.any_out(ME) && !store.look(ME, items.iter(), NOW + 800), "once");
    // rezzed again from there: one line, the new one
    store.left(ME, entry(6, "Bed", NOW + 900));
    assert_eq!(store.list(ME).len(), 1);
    assert!(store.list(ME)[0].is_out());
}

#[test]
fn one_item_back_ticks_one_of_several_alike() {
    let mut store = store(vec![entry(1, "Chair", NOW), entry(2, "Chair", NOW + 60)]);
    let items = [object(3, "Chair", NOW + 600)];
    assert!(store.look(ME, items.iter(), NOW + 700));
    let back: Vec<_> = store.list(ME).iter().map(|e| (e.item, e.is_out())).collect();
    assert_eq!(back, [(id(2), true), (id(1), false)], "the first left is the first back");
    assert!(!store.look(ME, items.iter(), NOW + 710), "the same item is not used twice");
}

#[test]
fn a_rez_the_region_refused_is_forgotten() {
    let mut store = store(vec![entry(1, "Bed", NOW)]);
    // the very same item is in the inventory again a moment later
    assert!(store.look(ME, [object(1, "Bed", NOW - 86_400)].iter(), NOW + 5));
    assert!(store.list(ME).is_empty());
}

#[test]
fn a_wrong_guess_is_corrected_by_hand_and_not_made_again() {
    let mut store = store(vec![entry(1, "Bed", NOW)]);
    let items = [object(2, "Bed", NOW + 600)];
    assert!(store.look(ME, items.iter(), NOW + 700));
    assert!(store.tick(ME, id(1), false));
    assert!(!store.look(ME, items.iter(), NOW + 710));
    assert!(store.any_out(ME));
    assert!(store.tick(ME, id(1), true));
    assert_eq!(store.list(ME)[0].back, Back::Said);
    assert!(store.forget_back(ME) && store.accounts.is_empty());
    assert!(!store.tick(ME, id(1), true) && !store.forget(ME, id(1)));
}

#[test]
fn a_full_list_loses_what_is_back_first() {
    let mut store = store((0..MAX as u128).map(|n| entry(n + 1, "Bed", NOW + n as i64)).collect());
    assert_eq!(store.list(ME).len(), MAX);
    assert!(store.tick(ME, id(40), true));
    store.left(ME, entry(9_000, "Bed", NOW + 9_000));
    let ids: Vec<Uuid> = store.list(ME).iter().map(|e| e.item).collect();
    assert_eq!(ids.len(), MAX);
    assert!(ids[0] == id(9_000) && ids.contains(&id(1)) && !ids.contains(&id(40)));
    store.left(ME, entry(9_001, "Bed", NOW + 9_001));
    assert!(!store.list(ME).iter().any(|e| e.item == id(1)), "then the oldest");
}

#[test]
fn a_damaged_file_loses_only_what_cannot_be_read() {
    let mut store = store(vec![entry(1, "Bed", NOW), entry(2, "Lamp", NOW + 1)]);
    store.tick(ME, id(1), true);
    store.warn = false;
    let text = serde_json::to_string(&store).expect("written");
    assert_eq!(serde_json::from_str::<Store>(&text).expect("read"), store);
    let damaged = serde_json::json!({
        "accounts": {
            ME.to_string(): [
                {"item": id(1), "name": "Good\nname", "place": [1.0, 2.0, 3.0], "left": NOW},
                {"item": "one", "name": "Bad id", "place": [1.0, 2.0, 3.0], "left": NOW},
                {"item": id(3), "name": "No place", "left": NOW},
                "nothing"
            ],
            "not an account": []
        },
        "warn": "maybe"
    });
    let read: Store = serde_json::from_value(damaged).expect("never fails");
    assert_eq!(read.list(ME).len(), 1);
    assert_eq!(read.list(ME)[0].name, "Good name");
    // what cannot be read is on, as at first
    assert!(read.warn && read.remember);
    assert_eq!(
        serde_json::from_str::<Store>("{\"accounts\": 3}").expect("never fails"),
        Store::default()
    );
}

#[test]
fn backup_moves_preferences_but_keeps_each_accounts_history_local() {
    use crate::settings::{Settings, backup::Backup};
    let mut current = Settings::default();
    current.folderstorm_left_in_world.left(ME, entry(1, "Private bed", NOW));
    current.folderstorm_left_in_world.left(id(18), entry(2, "Private lamp", NOW));
    let history = &current.folderstorm_left_in_world.accounts;
    let mut saved = Settings::default();
    saved.folderstorm_left_in_world.accounts.clone_from(history);
    saved.folderstorm_left_in_world.warn = false;
    saved.folderstorm_left_in_world.remember = false;
    let bytes = Backup::new(&saved, None).to_bytes().unwrap();
    let mut portable: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let key = "folderstorm_left_in_world";
    assert!(portable["settings"][key].get("accounts").is_none());
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(!text.contains("Private bed") && !text.contains("Private lamp"));
    let restored = Backup::parse(&bytes).unwrap().settings(&current).unwrap().folderstorm_left_in_world;
    assert!(!restored.warn && !restored.remember);
    assert_eq!(&restored.accounts, history);

    // A backup from before the guard and one containing another PC's
    // history must both preserve the current accounts.
    let restore = |value: &serde_json::Value| {
        Backup::parse(&serde_json::to_vec(value).unwrap())
            .unwrap()
            .settings(&current)
            .unwrap()
            .folderstorm_left_in_world
            .accounts
    };
    portable["settings"].as_object_mut().unwrap().remove(key);
    assert_eq!(&restore(&portable), history);
    portable["settings"][key] = serde_json::to_value(store(vec![entry(3, "Other", NOW)])).unwrap();
    assert_eq!(&restore(&portable), history);
}

#[test]
fn returns_use_creation_time_then_id_and_skip_a_rejected_match() {
    let mut oldest = entry(1, "Chair", NOW);
    oldest.not.push(id(98));
    let mut store = store(vec![oldest, entry(2, "Chair", NOW + 300), entry(3, "Chair", NOW + 301)]);
    let items = [
        object(100, "Chair", NOW + 600),
        object(99, "Chair", NOW + 600),
        object(98, "Chair", NOW + 60),
        object(97, "Chair", NOW + 90),
    ];
    assert!(store.look(ME, items.iter(), NOW + 700));
    let back: Vec<_> = store.list(ME).iter().rev().map(|entry| entry.back).collect();
    assert_eq!(back, [Back::Item(id(97)), Back::Item(id(99)), Back::Item(id(100))]);
}

#[test]
fn large_inventory_with_a_full_history() {
    // Time the scan alone. Keep the assertion independent of machine speed.
    let mut store = store((1..=MAX as u128).map(|n| entry(n, &format!("Item {n}"), NOW)).collect());
    let mut items: Vec<_> = (1..=100_000).map(|n| object(100_000 + n, "Unrelated", NOW)).collect();
    for (index, item) in items.iter_mut().step_by(200).enumerate() {
        item.name = format!("Item {}", index + 1);
    }
    let start = std::time::Instant::now();
    assert!(store.look(ME, items.iter(), NOW + 30));
    eprintln!("100,000 inventory items, {MAX} recently rezzed objects: {:?}", start.elapsed());
    for (index, entry) in store.list(ME).iter().rev().enumerate() {
        assert_eq!(entry.back, Back::Item(items[index * 200].id));
    }
}

/// The windows, drawn with the software painter.
/// `FOLDERSTORM_TEST_CAPTURE_DIR=<folder>` keeps the pictures.
struct Bench {
    ctx: egui::Context,
    p: Palette,
    _icons: crate::ui::icons::Icons,
    store: Store,
    hidden: bool,
    asks: bool,
    minutes: Option<u32>,
    never: bool,
    texts: Vec<(String, Rect)>,
    pixels: Vec<u32>,
    painter: crate::crash::software::Painter,
    pointer: Pos2,
    time: f64,
}

const SIZE: [usize; 2] = [500, 400];

#[derive(Debug, PartialEq)]
enum Out {
    Window(Request),
    Answer(Answer),
}

impl Bench {
    fn new(store: Store, asks: bool) -> Self {
        let theme = crate::theme::Theme::default();
        let ctx = egui::Context::default();
        theme.apply(&ctx, 1.0);
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let icons = crate::ui::icons::Icons::load(&ctx, None);
        crate::ui::widgets::place_floater(&ctx, WINDOW, pos2(25.0, 20.0), vec2(450.0, 350.0));
        if !asks {
            open(&ctx);
        }
        let mut bench = Bench {
            ctx,
            p: theme.skin_palette(),
            _icons: icons,
            store,
            hidden: false,
            asks,
            minutes: Some(240),
            never: false,
            texts: Vec::new(),
            pixels: vec![0; SIZE[0] * SIZE[1]],
            painter: Default::default(),
            pointer: pos2(5.0, 5.0),
            time: 0.0,
        };
        bench.frames(4);
        bench
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Option<Out> {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0] as f32, SIZE[1] as f32));
        self.time += 1.0 / 60.0;
        let (p, store, hidden, asks) = (self.p, &self.store, self.hidden, self.asks);
        let mut out = None;
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| {
            crate::ui::layout::set_work_area(ui.ctx(), screen);
            crate::ui::layout::set_move_area(ui.ctx(), screen);
            let view = View {
                store,
                account: ME,
                hidden,
                folder: &|item| (item == id(90)).then(|| "Lost And Found".to_owned()),
            };
            out = show(ui.ctx(), &p, &view).map(Out::Window);
            if asks {
                out = ask(ui.ctx(), &p, id(1), "Carved bed", self.minutes, &mut self.never).map(Out::Answer);
                if out.is_some() {
                    self.never = false;
                }
            }
        });
        fn collect(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))),
                _ => {}
            }
        }
        self.texts.clear();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut self.texts);
        }
        let shapes = std::mem::take(&mut output.shapes);
        let primitives = self.ctx.tessellate(shapes, output.pixels_per_point);
        self.pixels.fill(0);
        self.painter.paint(
            &mut self.pixels,
            SIZE,
            &primitives,
            &output.textures_delta,
            output.pixels_per_point,
            self.p.navy,
        );
        output.textures_delta.clear();
        out
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            let _ = self.frame(vec![egui::Event::PointerMoved(self.pointer)]);
        }
    }

    fn click(&mut self, at: Pos2) -> Option<Out> {
        self.pointer = at;
        self.frames(2);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let down = self.frame(vec![button(true)]);
        let up = self.frame(vec![button(false)]);
        down.or(up)
    }

    fn text(&self, wanted: &str) -> Rect {
        let found = self.texts.iter().find(|(text, _)| text == wanted);
        found.unwrap_or_else(|| panic!("{wanted:?} is not in {:?}", self.texts)).1
    }

    fn has(&self, wanted: &str) -> bool {
        self.texts.iter().any(|(text, _)| text.contains(wanted))
    }

    fn capture(&self, name: &str) {
        let Ok(folder) = std::env::var("FOLDERSTORM_TEST_CAPTURE_DIR") else {
            return;
        };
        let mut picture = image::RgbImage::new(SIZE[0] as u32, SIZE[1] as u32);
        for (pixel, value) in picture.pixels_mut().zip(&self.pixels) {
            *pixel = image::Rgb([(value >> 16) as u8, (value >> 8) as u8, *value as u8]);
        }
        picture
            .save(std::path::Path::new(&folder).join(name))
            .expect("the picture is written");
    }
}

/// The clicks along a row, from the window's right edge.
fn along(bench: &mut Bench, y: f32) -> Vec<Out> {
    let mut found: Vec<Out> = (0..34).filter_map(|n| bench.click(pos2(466.0 - 5.0 * n as f32, y))).collect();
    found.dedup();
    found
}

#[test]
fn the_window_says_where_each_item_is_and_its_buttons_act() {
    let mut back = entry(2, "Fountain", NOW - 86_400);
    back.back = Back::Item(id(90));
    let mut bench = Bench::new(store(vec![back, entry(1, "Bed", NOW)]), false);
    bench.capture("left-in-world.png");
    assert!(bench.has(&tr!("fs-left-land-returns", time = duration(10))));
    assert!(bench.has(&tr!("fs-left-back-in", folder = "Lost And Found")));
    let (bed, fountain) = (bench.text("Ahern (128, 40, 23)"), bench.text("Fountain"));
    assert!(bed.top() < fountain.top(), "what is out comes first");
    let place = glam::DVec3::new(256_128.0, 256_040.0, 23.0);
    let expected = [
        Request::Forget(id(1)),
        Request::Tick(id(1), true),
        Request::Map(place),
        Request::Teleport(place),
    ];
    assert_eq!(along(&mut bench, bed.center().y), expected.map(Out::Window));
    let clear = bench.text(tr!("fs-left-clear-back"));
    assert_eq!(bench.click(clear.center()), Some(Out::Window(Request::ForgetBack)));
    let warn = bench.text(tr!("fs-left-warn"));
    assert_eq!(bench.click(warn.center()), Some(Out::Window(Request::Warn(false))));
    // RLVa @showloc: no line says where, nor leads there
    bench.hidden = true;
    bench.frames(2);
    assert!(!bench.has("Ahern") && bench.has(tr!("rlva-hidden-region")));
    let shown = along(&mut bench, bed.center().y);
    assert_eq!(shown, expected[..2].iter().map(|r| Out::Window(*r)).collect::<Vec<_>>());
}

#[test]
fn the_question_names_the_item_and_escape_keeps_it() {
    let mut bench = Bench::new(Store::default(), true);
    bench.capture("left-in-world-ask.png");
    assert!(bench.has("Carved bed") && bench.has(&duration(240)));
    let (keep, rez) = (bench.text(tr!("fs-left-ask-keep")), bench.text(tr!("fs-left-ask-rez")));
    assert_eq!(bench.click(rez.center()), Some(Out::Answer(Answer::Rez)));
    let never = bench.text(tr!("fs-left-ask-never"));
    assert_eq!(bench.click(never.center()), None);
    assert_eq!(bench.click(rez.center()), Some(Out::Answer(Answer::RezAlways)));
    // the box is empty again at the next question
    assert_eq!(bench.click(rez.center()), Some(Out::Answer(Answer::Rez)));
    assert_eq!(bench.click(keep.center()), Some(Out::Answer(Answer::Keep)));
    let mut bench = Bench::new(Store::default(), true);
    bench.minutes = None;
    bench.frames(3);
    assert!(bench.has(&tr!("fs-left-ask-unknown", name = "Carved bed")));
    assert!(!bench.has(&duration(240)));
    let press = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let enter = bench.frame(vec![press(egui::Key::Enter)]).or_else(|| bench.frame(vec![]));
    assert_eq!(enter, Some(Out::Answer(Answer::Keep)));
    assert_eq!(bench.frame(vec![press(egui::Key::Escape)]), Some(Out::Answer(Answer::Keep)));
}
