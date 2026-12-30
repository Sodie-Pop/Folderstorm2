//! The jump box: its chat words, what it lists and finds, and its window
//! driven by the keyboard. `FOLDERSTORM_TEST_CAPTURE_DIR=<folder>` keeps
//! pictures of the window (`jump-box*.png`).

use super::find::{self, Entry, MAX_RESULTS, Target};
use super::window::{self, field_id};
use super::words::{self, Settings};
use crate::folderstorm::desktop::Facts;
use crate::gestures::{Entry as Gesture, Manager};
use crate::ui::skin::ToolButton;
use crate::ui::toolbar::commands::{Catalogue, Entry as Row};
use crate::world::inventory::Inventory;
use egui::{Event, Key, Modifiers};
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

/// Active gestures with these triggers.
fn gestures(triggers: &[&str]) -> Manager {
    let mut manager = Manager::default();
    for (n, trigger) in triggers.iter().enumerate() {
        let id = Uuid::from_u128(1 + n as u128);
        let definition = aurora_assets::gesture::Gesture {
            trigger: (*trigger).into(),
            ..Default::default()
        };
        manager.entries.insert(
            id,
            Gesture {
                asset: Uuid::nil(),
                definition,
            },
        );
        manager.active.insert(id);
    }
    manager
}

#[test]
fn only_a_whole_word_opens_the_box() {
    let settings = Settings::default();
    let query = |text: &str| words::parse(&settings, text).map(|line| line.query);
    assert_eq!(query("/j").as_deref(), Some(""));
    assert_eq!(query("/jump").as_deref(), Some(""));
    assert_eq!(query("/j bloom").as_deref(), Some("bloom"));
    assert_eq!(query("  /JUMP   blue  lagoon ").as_deref(), Some("blue  lagoon"));
    for text in ["/joy", "/jumping", "j", "jump over", "/ j", "say /j", "/5 /j", "", "/j one\ntwo"] {
        assert_eq!(query(text), None, "“{text}” is a line to send");
    }
}

#[test]
fn the_words_can_be_changed_and_turned_off() {
    let settings = Settings {
        short: " /Go ".into(),
        long: String::new(),
    };
    assert_eq!(words::query(&settings, None, "/go home").as_deref(), Some("home"));
    for text in ["/j", "/jump", "", " "] {
        assert_eq!(words::query(&settings, None, text), None, "“{text}”");
    }
    // a settings file from before the box has both words
    let read: Settings = serde_json::from_str("{}").expect("read");
    assert_eq!(read, Settings::default());
}

/// A gesture named exactly like a word keeps it in nearby chat only: a
/// conversation plays no gesture, so the line would be sent.
#[test]
fn a_gesture_of_that_very_name_keeps_the_word_in_nearby_chat() {
    let settings = Settings::default();
    let named = gestures(&["/J"]);
    assert_eq!(words::query(&settings, Some(&named), "/j"), None);
    assert_eq!(words::query(&settings, Some(&named), "/jump").as_deref(), Some(""));
    assert_eq!(words::query(&settings, None, "/j Jane").as_deref(), Some("Jane"));
    let longer = gestures(&["/joy", "/jig"]);
    assert_eq!(words::query(&settings, Some(&longer), "/j").as_deref(), Some(""));
}

/// The chat bar with an active gesture `/joy`: what is left in the field
/// once `typed` is typed, and the line Enter sends.
fn chat_bar(typed: &str, published: Option<&Settings>) -> (String, Option<String>) {
    let ctx = egui::Context::default();
    crate::theme::Theme::default().apply(&ctx, 1.0);
    words::publish(&ctx, published);
    ctx.memory_mut(|m| m.request_focus(egui::Id::unique("nearby_chat_input")));
    let mut chat = crate::ui::chat::ChatUi::default();
    let gestures = gestures(&["/joy"]);
    let mut frame = |events: Vec<Event>| {
        let mut sent = None;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))),
                events,
                ..Default::default()
            },
            |ui| {
                ui.horizontal(|ui| {
                    let p = crate::theme::Theme::default().palette();
                    sent = crate::ui::chat::bar(ui, &p, &mut chat, &gestures, 400.0);
                });
            },
        );
        output.textures_delta.clear();
        (chat.input.clone(), sent.map(|line| line.message))
    };
    for _ in 0..3 {
        frame(Vec::new());
    }
    for letter in typed.chars() {
        frame(vec![Event::Text(letter.to_string())]);
    }
    let (left, _) = frame(Vec::new());
    let (_, sent) = frame(vec![key(Key::Enter, true)]);
    (left, sent)
}

/// The clash of folderstorm/reviews/ux-and-features.md section 2: `/j` and
/// Enter must open the box, not play `/joy`.
#[test]
fn a_gesture_does_not_complete_the_words() {
    let settings = Settings::default();
    let line = |text: &str| (text.to_owned(), Some(text.to_owned()));
    assert_eq!(chat_bar("/j", Some(&settings)), line("/j"));
    assert_eq!(chat_bar("/jo", Some(&settings)), line("/joy"), "longer, it still completes");
    assert_eq!(chat_bar("/j", None), line("/joy"), "chat commands off: as before");
}

fn row(id: &str, name: &str, parent: &str, group: bool, enabled: bool) -> Row {
    Row {
        button: ToolButton {
            command: format!("menu:{id}"),
            icon: "settings-filled".into(),
            tooltip: name.into(),
        },
        parent: if parent.is_empty() {
            String::new()
        } else {
            format!("menu:{parent}")
        },
        group,
        info: false,
        separator: false,
        enabled,
        checked: None,
    }
}

fn catalogue() -> Catalogue {
    Catalogue {
        entries: vec![
            row("world", "World", "", true, true),
            row("world/sky", "Environment", "world", true, true),
            row("world/sky/noon", "Midday", "world/sky", false, true),
            row("world/sky/bloom", "Bloom", "world/sky", false, false),
            row("me", "Me", "", true, true),
            row("me/inventory", "Inventory…", "me", false, true),
        ],
        unnamed: Vec::new(),
    }
}

fn commands() -> Vec<Entry> {
    find::commands(&catalogue(), &BTreeMap::new(), &Facts::default())
}

fn named<'a>(entries: &'a [Entry], name: &str) -> Vec<&'a Entry> {
    entries.iter().filter(|entry| entry.name == name).collect()
}

/// Every menu row once with its path, the menus themselves left out, and a
/// toolbar command only when no menu row has its name.
#[test]
fn the_menus_and_the_toolbar_are_listed_once() {
    let entries = commands();
    let noon = named(&entries, "Midday");
    assert_eq!(noon.len(), 1);
    assert_eq!(noon[0].detail, "World › Environment");
    assert_eq!(noon[0].greyed, None);
    assert!(named(&entries, "Bloom")[0].greyed.is_some(), "a greyed row says so");
    assert!(named(&entries, "World").is_empty(), "a menu is not a command");
    assert_eq!(named(&entries, "Inventory…").len(), 1);
    assert!(named(&entries, "Inventory").is_empty(), "the toolbar's button opens the same");
    let snapshot = Target::Command("snapshot".into());
    assert!(
        entries.iter().any(|entry| entry.target == snapshot),
        "a toolbar command no menu row covers"
    );
    let speak = Target::Command("speak".into());
    assert!(!entries.iter().any(|entry| entry.target == speak), "its button is its control");
    // a row the user moved to another menu has its new path
    let moved = BTreeMap::from([("menu:me".to_owned(), vec!["menu:world/sky/noon".to_owned()])]);
    let entries = find::commands(&catalogue(), &moved, &Facts::default());
    assert_eq!(named(&entries, "Midday")[0].detail, "Me");
}

fn entry(name: &str, detail: &str) -> Entry {
    Entry::new(Target::Layout(name.into()), name, detail, "")
}

fn found<'a>(entries: &'a [Entry], query: &str) -> Vec<&'a str> {
    find::search(entries, query)
        .0
        .into_iter()
        .map(|at| entries[at].name.as_str())
        .collect()
}

#[test]
fn the_best_answer_comes_first() {
    let entries = [
        entry("Rebuild", ""),
        entry("Avatar", "Build › Tools"),
        entry("Build tools", ""),
        entry("Build…", ""),
        entry("My build", ""),
        entry("Fly", ""),
    ];
    let order = ["Build…", "Build tools", "My build", "Rebuild", "Avatar"];
    assert_eq!(found(&entries, "BUILD"), order);
    assert_eq!(found(&entries, "tools avatar"), ["Avatar"], "the path counts, in any order");
    assert!(found(&entries, "swim").is_empty());
    assert!(found(&entries, "  ").is_empty(), "nothing typed finds nothing");
    let many: Vec<Entry> = (0..80).map(|n| entry(&format!("Shop {n}"), "")).collect();
    let (at, total) = find::search(&many, "shop");
    assert_eq!((at.len(), total), (MAX_RESULTS, 80));
}

/// The demo's inventory under a root of its own, with a landmark (9100), a
/// link to it (9101) and a landmark in the Trash (9102).
fn inventory() -> Inventory {
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::{InvFolder, InvItem};
    let root = Uuid::from_u128(1);
    let mut inv = Inventory {
        root,
        ..Default::default()
    };
    let folder = Folder {
        info: InvFolder {
            id: root,
            type_default: 8,
            version: 1,
            ..Default::default()
        },
        children: Vec::new(),
        items: Vec::new(),
        state: FetchState::Fetched,
        library: false,
    };
    inv.folders.insert(root, folder);
    crate::world::inventory::demo::seed(&mut inv, Uuid::from_u128(42));
    let trash = crate::world::inventory::actions::system(&inv, 14).expect("a Trash");
    let mine = Uuid::from_u128(8001);
    let items = [
        (9100, mine, "Blue Lagoon", 3, 77),
        (9101, mine, "Blue Lagoon (link)", 24, 9100),
        (9102, trash, "Old club", 3, 78),
    ];
    inv.add_items(
        items
            .into_iter()
            .map(|(id, parent, name, asset_type, asset)| InvItem {
                id: Uuid::from_u128(id),
                parent,
                name: name.into(),
                asset_type,
                inv_type: 3,
                asset_id: Uuid::from_u128(asset),
                ..Default::default()
            })
            .collect(),
    );
    inv
}

/// Folders, outfits and landmarks with their path, nothing of the Trash,
/// and nothing at all while RLVa hides the Inventory.
#[test]
fn the_inventory_is_listed_unless_hidden() {
    assert!(find::things(&Inventory::default(), false).is_empty(), "not known yet");
    let inv = inventory();
    let things = find::things(&inv, false);
    let of = |target: Target| things.iter().find(|entry| entry.target == target);
    let folder = of(Target::Folder(Uuid::from_u128(8001))).expect("a folder in a folder");
    let above = aurora_i18n::tr!("world-inventory-demo-right-click-tests");
    assert_eq!(folder.detail, format!("{} · {above}", aurora_i18n::tr!("fs-jump-folder")));
    // (a folder of My Outfits is an outfit, not a folder)
    let outfit = Uuid::from_u128(702);
    assert!(of(Target::Outfit(outfit)).is_some() && of(Target::Folder(outfit)).is_none());
    let landmarks: Vec<_> = things
        .iter()
        .filter(|entry| matches!(entry.target, Target::Landmark(_)))
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(landmarks, ["Blue Lagoon"], "once, and none of the Trash");
    let landmark = of(Target::Landmark(Uuid::from_u128(9100))).expect("the landmark");
    let subfolder = aurora_i18n::tr!("world-inventory-demo-subfolder");
    assert_eq!(
        landmark.detail,
        format!("{} · {above} / {subfolder}", aurora_i18n::tr!("common-landmark"))
    );
    let trash = crate::world::inventory::actions::system(&inv, 14).expect("a Trash");
    assert!(of(Target::Folder(trash)).is_none());
    assert!(find::things(&inv, true).is_empty(), "@showinv");
}

/// A key going down or up; egui itself tells a held key's repeats.
fn key(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

const WIDTH: u32 = 720;
const HEIGHT: u32 = 520;

struct Bench {
    ctx: egui::Context,
    p: crate::theme::Palette,
    _icons: crate::ui::icons::Icons,
    entries: Arc<Vec<Entry>>,
    time: f64,
    texts: Vec<String>,
    pixels: Vec<u32>,
    painter: crate::crash::software::Painter,
}

impl Bench {
    fn new() -> Self {
        let theme = crate::theme::Theme::default();
        let ctx = egui::Context::default();
        theme.apply(&ctx, 1.0);
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let mut entries = commands();
        entries.push(Entry::new(
            Target::Friend(Uuid::from_u128(7)),
            "Blooming Rose",
            "Friend · online",
            "user-filled",
        ));
        Bench {
            p: theme.skin_palette(),
            _icons: crate::ui::icons::Icons::load(&ctx, None),
            ctx,
            entries: Arc::new(entries),
            time: 0.0,
            texts: Vec::new(),
            pixels: vec![0; (WIDTH * HEIGHT) as usize],
            painter: Default::default(),
        }
    }

    fn frame(&mut self, events: Vec<Event>) -> Option<Target> {
        fn collect(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
                _ => {}
            }
        }
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDTH as f32, HEIGHT as f32));
        self.time += 1.0 / 60.0;
        let mut picked = None;
        let mut output = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(self.time),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| {
                crate::ui::layout::set_work_area(ui.ctx(), screen);
                crate::ui::layout::set_move_area(ui.ctx(), screen);
                picked = window::show(ui.ctx(), &self.p, &self.entries);
            },
        );
        self.texts.clear();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut self.texts);
        }
        let primitives = self.ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
        self.pixels.fill(0);
        self.painter.paint(
            &mut self.pixels,
            [WIDTH as usize, HEIGHT as usize],
            &primitives,
            &output.textures_delta,
            output.pixels_per_point,
            self.p.navy,
        );
        output.textures_delta.clear();
        picked
    }

    fn open(&mut self, query: &str) {
        window::open(&self.ctx, query);
        for _ in 0..3 {
            assert_eq!(self.frame(Vec::new()), None, "nothing runs on its own");
        }
    }

    fn press(&mut self, which: Key) -> Option<Target> {
        let picked = self.frame(vec![key(which, true)]);
        self.frame(vec![key(which, false)]);
        picked
    }

    fn shown(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t == text)
    }

    fn is_open(&self) -> bool {
        window::is_open(&self.ctx)
    }

    fn capture(&self, name: &str) {
        if let Some(dir) = std::env::var_os("FOLDERSTORM_TEST_CAPTURE_DIR") {
            let rgba: Vec<_> = self
                .pixels
                .iter()
                .flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8, 255])
                .collect();
            let path = std::path::Path::new(&dir).join(format!("{name}.png"));
            image::save_buffer(path, &rgba, WIDTH, HEIGHT, image::ColorType::Rgba8).expect("capture written");
        }
    }
}

/// `/j midday`: the box opens with the word typed and the keyboard in its
/// field; Enter picks the first answer and closes it.
#[test]
fn enter_picks_the_first_answer() {
    let mut bench = Bench::new();
    bench.open("midday");
    bench.capture("jump-box");
    assert!(bench.ctx.memory(|m| m.has_focus(field_id())), "ready to type");
    assert!(bench.shown("Midday") && bench.shown("World › Environment"));
    // typing goes on after what was there
    bench.frame(vec![Event::Text("x".into())]);
    bench.frame(Vec::new());
    assert!(bench.shown("middayx"), "the caret is at the end: {:?}", bench.texts);
    bench.press(Key::Backspace);
    assert_eq!(bench.press(Key::Enter), Some(Target::Command("menu:world/sky/noon".into())));
    assert!(!bench.is_open());
}

#[test]
fn enter_uses_the_edit_in_its_own_frame() {
    for edit in [Event::Text("x".into()), Event::Paste("x".into())] {
        let mut bench = Bench::new();
        bench.open("midday");
        let picked = bench.frame(vec![edit, key(Key::Enter, true)]);
        assert_eq!(picked, Some(Target::Preferences("middayx".into())));
    }
}

/// The Enter that sent `/j midday`, still held down, picks nothing.
#[test]
fn a_held_enter_picks_nothing() {
    let mut bench = Bench::new();
    bench.frame(vec![key(Key::Enter, true)]);
    window::open(&bench.ctx, "midday");
    for _ in 0..20 {
        assert_eq!(bench.frame(vec![key(Key::Enter, true)]), None);
    }
    assert!(bench.is_open());
    assert!(bench.ctx.memory(|m| m.has_focus(field_id())), "the field keeps the keyboard");
    bench.frame(vec![key(Key::Enter, false)]);
    assert!(bench.press(Key::Enter).is_some(), "let go and pressed again, it picks");
}

/// A greyed entry is listed, says why when it is picked, and the box stays;
/// the arrows go on to the friend, then to the search of Preferences.
#[test]
fn a_greyed_entry_says_why_and_the_arrows_choose_another() {
    let mut bench = Bench::new();
    bench.open("bloom");
    assert_eq!(bench.press(Key::Enter), None);
    assert!(bench.is_open());
    assert!(bench.shown(aurora_i18n::tr!("fs-jump-greyed")), "{:?}", bench.texts);
    bench.capture("jump-box-greyed");
    bench.press(Key::ArrowDown);
    assert!(bench.shown(aurora_i18n::tr!("fs-jump-keys")));
    bench.press(Key::ArrowDown);
    assert_eq!(bench.press(Key::Enter), Some(Target::Preferences("bloom".into())));
    bench.open("bloom");
    bench.press(Key::ArrowDown);
    assert_eq!(bench.press(Key::Enter), Some(Target::Friend(Uuid::from_u128(7))));
}

/// An empty box lists what was opened lately; Enter alone opens nothing.
#[test]
fn an_empty_box_lists_what_was_opened_lately() {
    let mut bench = Bench::new();
    bench.open("");
    assert!(bench.shown(aurora_i18n::tr!("fs-jump-empty")));
    assert_eq!(bench.press(Key::Enter), None);
    assert!(bench.is_open());
    assert_eq!(bench.press(Key::Escape), None);
    assert!(!bench.is_open(), "Esc closes");
    bench.open("midday");
    bench.press(Key::Enter);
    bench.open("");
    bench.capture("jump-box-recent");
    assert!(bench.shown("Midday"));
    assert_eq!(bench.press(Key::Enter), None, "nothing is chosen yet");
    bench.press(Key::ArrowDown);
    assert_eq!(bench.press(Key::Enter), Some(Target::Command("menu:world/sky/noon".into())));
}
