//! The board window drawn frame by frame, with the software painter:
//! what it shows, what a click plays, the pages, full names, the search
//! (Ctrl+F) on all boards or one, an inventory drop and the editor.
//! `FOLDERSTORM_TEST_CAPTURE_DIR=<folder>` keeps the pictures
//! (`gesture-board*.png`).

use super::super::dialogs::Dialog;
use super::super::store::Account;
use super::super::window::{View, view_id};
use super::super::{self as boards, Facts, Kind, Request};
use super::{id, inventory, item};
use crate::world::inventory::Inventory;
use aurora_i18n::tr;
use egui::{Pos2, Rect, pos2, vec2};
use uuid::Uuid;

const WIDTH: u32 = 720;
const HEIGHT: u32 = 460;

struct Bench {
    ctx: egui::Context,
    p: crate::theme::Palette,
    _icons: crate::ui::icons::Icons,
    account: Account,
    inv: Inventory,
    no_inventory: bool,
    blocked: Option<&'static str>,
    time: f64,
    texts: Vec<(String, Rect, bool)>,
    out: Vec<Request>,
    pixels: Vec<u32>,
    painter: crate::crash::software::Painter,
    pointer: Pos2,
}

/// Gestures 200.., sounds 300.., one long name, in the test folder.
fn seeded() -> (Inventory, Account) {
    let mut inv = inventory();
    let mine = id(8000);
    let names = [
        "Bow",
        "Clap clap clap",
        "Dance a little jig with everyone around",
        "Laugh",
        "Shrug",
        "Thumbs up",
        "Wave goodbye",
    ];
    let sounds = ["Chime", "Applause", "Drum roll please", "Crickets"];
    let mut items = Vec::new();
    for (n, name) in names.iter().enumerate() {
        items.push(item(200 + n as u128, mine, name, 21, id(1200 + n as u128)));
    }
    for (n, name) in sounds.iter().enumerate() {
        items.push(item(300 + n as u128, mine, name, 1, id(1300 + n as u128)));
    }
    inv.add_items(items);
    let mut account = Account::default();
    let greetings = account.new_board("Greetings").expect("board");
    let mut tiles = vec![id(100), id(101)];
    tiles.extend((200..207).map(id));
    tiles.extend((300..304).map(id));
    tiles.push(id(999)); // gone
    account.add_items(greetings, &tiles, None).expect("added");
    {
        let board = account.board_mut(greetings).expect("board");
        board.tiles[0].label = Some("Hi!".into());
        board.tiles[0].color = Some([46, 125, 50]);
        board.tiles[1].color = Some([255, 179, 0]);
        board.tiles[3].size = Some([150.0, 44.0]);
    }
    let party = account.new_board("Party").expect("board");
    account.add_items(party, &[id(301), id(206), id(101)], None).expect("added");
    account.selected = Some(greetings);
    (inv, account)
}

impl Bench {
    fn new(size: egui::Vec2) -> Self {
        let theme = crate::theme::Theme::default();
        let p = theme.skin_palette();
        let ctx = egui::Context::default();
        theme.apply(&ctx, 1.0);
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let icons = crate::ui::icons::Icons::load(&ctx, None);
        let (inv, account) = seeded();
        let mut bench = Bench {
            ctx,
            p,
            _icons: icons,
            account,
            inv,
            blocked: None,
            no_inventory: false,
            time: 0.0,
            texts: Vec::new(),
            out: Vec::new(),
            pixels: vec![0; (WIDTH * HEIGHT) as usize],
            painter: Default::default(),
            pointer: pos2(5.0, 5.0),
        };
        crate::ui::widgets::place_floater(&bench.ctx, boards::WINDOW, pos2(40.0, 40.0), size);
        boards::open(&bench.ctx);
        bench.frames(4);
        bench
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(WIDTH as f32, HEIGHT as f32));
        self.time += 1.0 / 60.0;
        let blocked = self.blocked;
        let no_inventory = self.no_inventory;
        let inv = &self.inv;
        let account = &mut self.account;
        let p = self.p;
        let mut out = Vec::new();
        let mut output = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(self.time),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| {
                let ctx = ui.ctx();
                crate::ui::layout::set_work_area(ctx, screen);
                crate::ui::layout::set_move_area(ctx, screen);
                let playing = |_: Uuid| false;
                let workspaces = ["Building".to_owned(), "Party".to_owned()];
                let facts = Facts {
                    inv,
                    playing: &playing,
                    gestures_blocked: blocked,
                    no_inventory,
                    workspaces: &workspaces,
                    desktop: Default::default(),
                };
                out = boards::show(ctx, &p, account, &facts);
            },
        );
        self.out.extend(out);
        self.texts.clear();
        fn collect(shape: &egui::Shape, out: &mut Vec<(String, Rect, bool)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                egui::Shape::Text(t) => out.push((
                    t.galley.text().to_owned(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                    t.galley.elided,
                )),
                _ => {}
            }
        }
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut self.texts);
        }
        let shapes = std::mem::take(&mut output.shapes);
        let primitives = self.ctx.tessellate(shapes, output.pixels_per_point);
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
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![egui::Event::PointerMoved(self.pointer)]);
        }
    }

    /// Drawn whole (not cut short).
    fn shown(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _, elided)| t == text && !elided)
    }

    /// Drawn cut short.
    fn cut(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _, elided)| t == text && *elided)
    }

    fn rect(&self, text: &str) -> Rect {
        self.texts
            .iter()
            .find(|(t, _, _)| t == text)
            .map(|(_, r, _)| *r)
            .unwrap_or_else(|| {
                panic!(
                    "“{text}” is drawn; drawn: {:?}",
                    self.texts.iter().map(|(t, _, _)| t).collect::<Vec<_>>()
                )
            })
    }

    fn at(&self, text: &str) -> Pos2 {
        self.rect(text).center()
    }

    fn click_with(&mut self, at: Pos2, button: egui::PointerButton) {
        self.pointer = at;
        self.frame(vec![egui::Event::PointerMoved(at)]);
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![press(true)]);
        self.frame(vec![press(false)]);
        self.frames(2);
    }

    fn click(&mut self, at: Pos2) {
        self.click_with(at, egui::PointerButton::Primary);
    }

    fn key(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![egui::Event::PointerMoved(self.pointer), event(true)]);
        self.frame(vec![event(false)]);
        self.frames(2);
    }

    fn type_text(&mut self, text: &str) {
        self.frame(vec![egui::Event::Text(text.to_owned())]);
        self.frames(2);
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

    fn current(&self) -> &super::super::store::Board {
        self.account.current().expect("a board")
    }
}

/// The board as it opens: its name, its tiles (labels, the item's name
/// when there is none, a long name cut short, the gone item), and pages.
#[test]
fn the_board_is_drawn() {
    let mut bench = Bench::new(vec2(380.0, 230.0));
    bench.capture("gesture-board");
    for text in [
        tr!("fs-gesture-board-title"),
        "Greetings",
        "Hi!",
        "Air horn",
        "Bow",
        "Clap clap clap",
    ] {
        assert!(bench.shown(text), "“{text}” is drawn");
    }
    // the same size for all: the long name is cut short
    assert!(bench.cut("Dance a little jig with everyone around"));
    // 13 tiles do not fit: pages
    assert!(bench.shown(&tr!("fs-gesture-board-page", page = 1, count = 2)));
    assert!(!bench.shown(tr!("fs-gesture-board-unavailable")), "the gone item is on page 2");
    // the next page
    let label = bench.rect(&tr!("fs-gesture-board-page", page = 1, count = 2));
    let next = pos2(label.right() + 14.0, label.center().y);
    bench.click(next);
    assert!(bench.shown(&tr!("fs-gesture-board-page", page = 2, count = 2)), "page 2");
    assert!(bench.shown(tr!("fs-gesture-board-unavailable")));
    bench.capture("gesture-board-page-2");
    // a wider window holds the board on one page
    crate::ui::widgets::place_floater(&bench.ctx, boards::WINDOW, pos2(40.0, 40.0), vec2(600.0, 300.0));
    bench.frames(4);
    assert!(!bench.texts.iter().any(|(t, _, _)| t.contains(" / ")), "no pages row");
}

/// A click plays a gesture or a sound; a gone item plays nothing; a
/// gesture blocked (RLVa) plays nothing, a sound still does.
#[test]
fn a_click_plays_its_gesture_or_sound() {
    let mut bench = Bench::new(vec2(600.0, 300.0));
    let hi = bench.at("Hi!");
    bench.click(hi);
    assert_eq!(
        bench.out,
        [Request::Play {
            original: id(100),
            kind: Kind::Gesture
        }]
    );
    bench.out.clear();
    let horn = bench.at("Air horn");
    bench.click(horn);
    assert_eq!(
        bench.out,
        [Request::Play {
            original: id(101),
            kind: Kind::Sound
        }]
    );
    bench.out.clear();
    let gone = bench.at(tr!("fs-gesture-board-unavailable"));
    bench.click(gone);
    assert!(bench.out.is_empty(), "a gone item plays nothing");
    bench.blocked = Some(tr!("fs-gesture-board-blocked-rlva"));
    bench.frames(2);
    bench.click(hi);
    assert!(bench.out.is_empty(), "a blocked gesture plays nothing");
    bench.click(horn);
    assert_eq!(
        bench.out,
        [Request::Play {
            original: id(101),
            kind: Kind::Sound
        }]
    );
}

/// "Show full names": a tile as wide as its name, never wider than the
/// board.
#[test]
fn full_names_widen_the_tiles() {
    let mut bench = Bench::new(vec2(600.0, 300.0));
    assert!(bench.cut("Dance a little jig with everyone around"));
    let board = bench.account.current_id().expect("board");
    bench.account.board_mut(board).expect("board").full_names = true;
    bench.frames(3);
    bench.capture("gesture-board-full-names");
    assert!(bench.shown("Dance a little jig with everyone around"), "the whole name");
    // a board narrower than the name: cut to the board
    crate::ui::widgets::place_floater(&bench.ctx, boards::WINDOW, pos2(40.0, 40.0), vec2(230.0, 300.0));
    bench.frames(4);
    bench.capture("gesture-board-full-names-narrow");
    assert!(!bench.shown("Dance a little jig with everyone around"));
}

/// Ctrl+F searches all the boards; "This board only" keeps the board
/// shown; Esc goes back to the page.
#[test]
fn ctrl_f_searches_all_boards_or_this_one() {
    let mut bench = Bench::new(vec2(420.0, 260.0));
    bench.pointer = pos2(120.0, 140.0);
    bench.frames(2);
    bench.key(egui::Key::F, egui::Modifiers::COMMAND);
    assert!(bench.shown(tr!("fs-gesture-board-search-empty")), "the search is open");
    bench.type_text("a");
    bench.capture("gesture-board-search-typed");
    // "Applause" is on both boards; "Party"'s tiles come after
    bench.type_text("pplause");
    assert!(bench.shown(&tr!("fs-gesture-board-found", count = 2)));
    bench.capture("gesture-board-search");
    let only = bench.rect(tr!("fs-gesture-board-search-current"));
    bench.click(pos2(only.left() - 10.0, only.center().y));
    assert!(bench.account.search_current, "remembered for the account");
    assert!(bench.shown(&tr!("fs-gesture-board-found", count = 1)));
    // a result plays as the tile does
    let applause = bench.at("Applause");
    bench.click(applause);
    assert_eq!(
        bench.out,
        [Request::Play {
            original: id(301),
            kind: Kind::Sound
        }]
    );
    // Esc: back to the board
    bench.ctx.memory_mut(|m| m.request_focus(super::super::window::search_field_id()));
    bench.frames(1);
    bench.key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!bench.shown(tr!("fs-gesture-board-search-current")), "the search is closed");
    assert!(bench.shown("Hi!"));
}

/// An inventory gesture or sound dropped on the board is added (once);
/// anything else is refused.
#[test]
fn an_inventory_drop_adds_a_tile() {
    let mut bench = Bench::new(vec2(600.0, 300.0));
    // a new board, empty
    bench.account.new_board("Empty").expect("board");
    bench.frames(2);
    assert!(bench.shown(tr!("fs-gesture-board-empty-tiles")));
    let room = bench.at(tr!("fs-gesture-board-empty-tiles"));
    let drop = |bench: &mut Bench, item: Uuid| {
        egui::DragAndDrop::set_payload(&bench.ctx, crate::ui::inventory::InvDrag(item));
        bench.pointer = room;
        bench.frames(2);
        bench.frame(vec![egui::Event::PointerButton {
            pos: room,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        bench.frames(2);
    };
    drop(&mut bench, id(203));
    assert_eq!(bench.current().tiles.iter().map(|t| t.item).collect::<Vec<_>>(), [id(203)]);
    drop(&mut bench, id(203));
    assert_eq!(bench.current().tiles.len(), 1, "once");
    assert!(bench.shown(tr!("fs-gesture-board-already")));
    drop(&mut bench, id(103));
    assert_eq!(bench.current().tiles.len(), 1, "an object is refused");
    assert!(bench.shown(tr!("fs-gesture-board-drop-refused")));
    drop(&mut bench, id(104));
    assert_eq!(bench.current().tiles.len(), 1, "one in the Trash too");
}

/// A whole folder dropped on the board: every gesture and sound of it and
/// of its sub-folders, in the walk's order, and a summary; a folder not
/// loaded yet is asked for; a selection of several entries works the same;
/// the Trash is refused.
#[test]
fn a_folder_drop_adds_its_gestures_and_sounds() {
    use super::folders::{DROPPED, add_board_stuff, folder};
    let mut bench = Bench::new(vec2(680.0, 300.0));
    add_board_stuff(&mut bench.inv);
    folder(
        &mut bench.inv,
        607300,
        id(DROPPED),
        "Unloaded",
        crate::world::inventory::FetchState::Unknown,
    );
    bench.account.new_board("Empty").expect("board");
    bench.frames(2);
    let room = bench.at(tr!("fs-gesture-board-empty-tiles"));
    let release = |bench: &mut Bench| {
        bench.pointer = room;
        bench.frames(2);
        bench.frame(vec![egui::Event::PointerButton {
            pos: room,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        bench.frames(2);
    };
    egui::DragAndDrop::set_payload(&bench.ctx, crate::ui::inventory::FolderDrag(id(DROPPED)));
    release(&mut bench);
    bench.capture("gesture-board-folder-drop");
    let items: Vec<u128> = bench.current().tiles.iter().map(|t| t.item.as_u128()).collect();
    assert_eq!(items, [610702, 610701, 610704, 610711, 617111, 610721]);
    assert_eq!(
        bench.out,
        [Request::FetchFolders(vec![id(607300)])],
        "the folder not loaded is asked for"
    );
    let added = tr!("fs-gesture-board-folder-added", count = 6);
    assert!(
        bench.texts.iter().any(|(t, _, _)| t.starts_with(&added)),
        "the summary: {:?}",
        bench.texts.iter().map(|(t, _, _)| t).collect::<Vec<_>>()
    );
    // a selection: the folder again (nothing new) and a gesture
    bench.out.clear();
    crate::ui::inventory::drag::demo_carry(&bench.ctx, vec![id(DROPPED), id(200)]);
    release(&mut bench);
    assert_eq!(bench.current().tiles.len(), 7, "only the gesture is new");
    assert_eq!(bench.current().tiles[6].item, id(200));
    // the Trash: refused
    let trash = crate::world::appearance::system_folder(&bench.inv, 14).expect("a Trash");
    egui::DragAndDrop::set_payload(&bench.ctx, crate::ui::inventory::FolderDrag(trash));
    release(&mut bench);
    assert_eq!(bench.current().tiles.len(), 7);
    assert!(egui::DragAndDrop::payload::<crate::ui::inventory::FolderDrag>(&bench.ctx).is_none());
}

/// Right-click › Edit…: a label and a colour, saved; the inventory item
/// keeps its name.
#[test]
fn a_tile_is_edited() {
    let mut bench = Bench::new(vec2(600.0, 300.0));
    let bow = bench.at("Bow");
    bench.click_with(bow, egui::PointerButton::Secondary);
    let edit = bench.at(tr!("fs-gesture-board-edit"));
    bench.click(edit);
    assert!(bench.shown(tr!("fs-gesture-board-edit-title")));
    bench.ctx.memory_mut(|m| m.surrender_focus(m.focused().unwrap_or(egui::Id::NULL)));
    // the label field: click it, type
    let label_field = bench.at(tr!("fs-gesture-board-label")) + vec2(60.0, 22.0);
    bench.click(label_field);
    bench.type_text("Deep bow");
    // the first swatch
    let theme = bench.rect(tr!("fs-gesture-board-theme-color"));
    bench.click(pos2(theme.right() + 18.0, theme.center().y));
    bench.capture("gesture-board-edit");
    bench.click(bench.at(tr!("common-save")));
    let tile = bench.current().tiles.iter().find(|t| t.item == id(200)).expect("tile");
    assert_eq!(tile.label.as_deref(), Some("Deep bow"));
    assert!(tile.color.is_some());
    assert_eq!(bench.inv.items[&id(200)].name, "Bow", "the item keeps its name");
    assert!(bench.shown("Deep bow"));
}

/// The Add picker lists the user's gestures and sounds (not the Trash's,
/// not the Library's), marks those already on the board, and adds the
/// chosen ones.
#[test]
fn the_picker_adds_gestures_and_sounds() {
    let mut bench = Bench::new(vec2(600.0, 300.0));
    let empty = bench.account.new_board("Empty").expect("board");
    bench.account.add_items(empty, &[id(101)], None).expect("added");
    bench
        .ctx
        .data_mut(|d| d.get_temp_mut_or_default::<View>(view_id()).dialog = Some(Dialog::add()));
    bench.frames(3);
    bench.capture("gesture-board-add");
    for text in ["Air horn", "Applause", "Chime", "Bow"] {
        assert!(bench.shown(text), "“{text}” is listed");
    }
    let listed: Vec<String> = super::super::dialogs::catalogue(&bench.inv)
        .into_iter()
        .map(|(_, name, _)| name)
        .collect();
    for text in ["Wave hello", "Air horn", "Bow", "Chime"] {
        assert!(listed.iter().any(|n| n == text), "“{text}” is listed");
    }
    for text in ["Old bow", "Library chime", "Box", "Wave (link)"] {
        assert!(!listed.iter().any(|n| n == text), "“{text}” is not listed: {listed:?}");
    }
    bench.click(bench.at("Chime"));
    bench.click(bench.at("Bow"));
    bench.click(bench.at(&tr!("fs-gesture-board-add-count", count = 2)));
    let items: Vec<_> = bench.current().tiles.iter().map(|t| t.item).collect();
    assert_eq!(items, [id(101), id(200), id(300)], "in the picker's order, after the tiles there");
}

/// The plus › *Add a line of chat…*: a line on a channel, sent once a
/// click; its editor changes it.
#[test]
fn a_line_of_chat_is_added_sent_and_edited() {
    use super::super::store::{Act, To};
    let mut bench = Bench::new(vec2(600.0, 300.0));
    let board = bench.account.new_board("Empty").expect("board");
    bench
        .ctx
        .data_mut(|d| d.get_temp_mut_or_default::<View>(view_id()).dialog = Some(Dialog::new_text(board)));
    bench.frames(3);
    // nothing to send yet: Save does nothing
    bench.click(bench.at(tr!("common-save")));
    assert!(bench.current().tiles.is_empty() && bench.shown(tr!("fs-gesture-board-text")));
    bench.click(bench.at(tr!("fs-gesture-board-text")) + vec2(40.0, 22.0));
    bench.type_text("menu");
    bench.click(bench.at(tr!("fs-gesture-board-channel")));
    bench.capture("action-board-text");
    bench.click(bench.at(tr!("common-save")));
    let sent = Act::Text {
        text: "menu".into(),
        to: To::Channel(1),
    };
    assert_eq!(bench.current().tiles[0].act, Some(sent.clone()));
    bench.click(bench.at("menu"));
    assert_eq!(bench.out, [Request::Do(sent)], "one click, one line");
    // edited: shouted instead, under a label
    bench.click_with(bench.at("menu"), egui::PointerButton::Secondary);
    bench.click(bench.at(tr!("fs-gesture-board-edit")));
    bench.click(bench.at(tr!("fs-gesture-board-shout")));
    bench.click(bench.at(tr!("common-save")));
    assert_eq!(
        bench.current().tiles[0].act,
        Some(Act::Text {
            text: "menu".into(),
            to: To::Shout
        })
    );
    assert_eq!(bench.current().tiles.len(), 1);
}

fn loaded_board() -> Bench {
    let mut bench = Bench::new(vec2(600.0, 300.0));
    // (without a root the inventory counts as not loaded yet)
    bench.inv.root = id(90_000);
    for folder in bench.inv.folders.values_mut() {
        if folder.info.parent.is_nil() && !folder.library {
            folder.info.parent = id(90_000);
        }
    }
    bench
}

#[test]
fn showinv_discards_open_item_and_outfit_pickers_and_hides_tiles() {
    let mut bench = loaded_board();
    let board = bench.current().id;
    bench.inv.add_items(vec![item(400, id(8000), "A beach", 3, id(1400))]);
    let outfit = bench.inv.folders[&id(704)].info.name.clone();
    for (dialog, name) in [(Dialog::add(), "A beach"), (Dialog::choose(board, Kind::Outfit), outfit.as_str())] {
        bench
            .ctx
            .data_mut(|d| d.get_temp_mut_or_default::<View>(view_id()).dialog = Some(dialog));
        bench.frames(3);
        assert!(bench.shown(name), "{name} available before restriction");
        bench.no_inventory = true;
        bench.frames(1);
        assert!(!bench.shown(name) && !bench.shown("Hi!"));
        assert!(
            bench
                .ctx
                .data_mut(|d| d.get_temp_mut_or_default::<View>(view_id()).dialog.is_none())
        );
        bench.no_inventory = false;
        bench.frames(2);
        assert!(!bench.shown(name) && bench.shown("Hi!"));
    }
    assert!(bench.out.is_empty());
}

/// An outfit, a workspace and a command are chosen from their list; a
/// landmark and an outfit are dropped.
#[test]
fn the_other_tiles_are_added_and_ask_what_they_do() {
    use super::super::store::Act;
    let mut bench = loaded_board();
    let landmark = id(400);
    bench.inv.add_items(vec![item(400, id(8000), "Beach club", 3, id(1400))]);
    let board = bench.account.new_board("Empty").expect("board");
    for (kind, row) in [
        (Kind::Workspace, "Building"),
        (Kind::Command, crate::ui::toolbar::command("inventory").expect("command").label()),
    ] {
        bench
            .ctx
            .data_mut(|d| d.get_temp_mut_or_default::<View>(view_id()).dialog = Some(Dialog::choose(board, kind)));
        bench.frames(3);
        if kind == Kind::Command {
            // (the list is long: its search first)
            bench.click(bench.at(tr!("fs-gesture-board-filter")));
            bench.type_text(row);
            bench.capture("action-board-commands");
            let rows: Vec<Pos2> = bench.texts.iter().filter(|(t, ..)| t == row).map(|(_, r, _)| r.center()).collect();
            bench.click(*rows.last().expect("the command is listed"));
        } else {
            bench.click(bench.at(row));
        }
    }
    // (an outfit of the demo)
    let outfit = (id(704), bench.inv.folders[&id(704)].info.name.clone());
    // (above the line at the bottom that says what a drop did)
    let empty = bench.rect(tr!("fs-gesture-board-title")).center() + vec2(200.0, 170.0);
    for carried in [landmark, outfit.0] {
        crate::ui::inventory::drag::demo_carry(&bench.ctx, vec![carried]);
        bench.pointer = empty;
        bench.frames(2);
        bench.frame(vec![egui::Event::PointerButton {
            pos: empty,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        bench.frames(2);
    }
    bench.capture("action-board");
    let wear = Act::Outfit {
        folder: outfit.0,
        add: false,
    };
    let acts: Vec<_> = bench.current().tiles.iter().map(|t| (t.item, t.act.clone())).collect();
    assert_eq!(
        acts,
        [
            (Uuid::nil(), Some(Act::Workspace { name: "Building".into() })),
            (Uuid::nil(), Some(Act::Command { id: "inventory".into() })),
            (landmark, None),
            (Uuid::nil(), Some(wear.clone())),
        ]
    );
    let name = bench.inv.items[&landmark].name.clone();
    bench.click(bench.at(&name));
    bench.click(bench.at(&outfit.1));
    bench.click(bench.at("Building"));
    assert_eq!(
        bench.out,
        [
            Request::Play {
                original: landmark,
                kind: Kind::Landmark
            },
            Request::Do(wear),
            Request::Do(Act::Workspace { name: "Building".into() }),
        ]
    );
}
