use super::cards::{CARDS, Open};
use super::*;
use crate::keybinds::Action;
use egui::{Pos2, Rect, pos2, vec2};

#[test]
fn a_card_is_new_once_and_never_at_the_first_visit() {
    let mut store = Store::default();
    assert!(store.visit().is_empty(), "all of them would be");
    assert_eq!(store.seen.len(), CARDS.len());
    // an update brings two cards, and an older version's settings are read
    store.seen.remove("backup");
    store.seen.remove("viewport");
    store.seen.insert("of-a-later-version".into());
    assert_eq!(store.visit(), BTreeSet::from(["backup", "viewport"]));
    assert!(store.visit().is_empty());
    assert!(store.seen.contains("of-a-later-version"));
}

#[test]
fn new_cards_come_first_and_every_card_is_there_once() {
    let fresh = BTreeSet::from([CARDS[5].id, CARDS[2].id]);
    let shown: Vec<_> = ordered(&fresh).map(|(card, new)| (card.id, new)).collect();
    assert_eq!(shown[..2], [(CARDS[2].id, true), (CARDS[5].id, true)]);
    assert_eq!(shown[2], (CARDS[0].id, false));
    let ids: BTreeSet<_> = shown.iter().map(|(id, _)| *id).collect();
    assert_eq!((shown.len(), ids.len()), (CARDS.len(), CARDS.len()));
}

#[test]
fn every_card_has_its_texts_an_icon_and_a_button() {
    for card in CARDS {
        assert!(crate::ui::icons::embedded(card.icon), "{}", card.icon);
        assert!(card.open.is_some() || card.setting.is_some(), "{}", card.id);
        for language in ["en", "fr", "ja"] {
            for key in [card.title, card.text] {
                assert_ne!(aurora_i18n::text_in(language, key), key, "{language}");
            }
        }
    }
    for id in BUTTONS {
        assert!(crate::ui::toolbar::command(id).is_some_and(|command| command.ready), "{id}");
    }
}

#[test]
fn the_settings_are_read_leniently() {
    let store: Store = serde_json::from_str("{}").expect("an older file");
    assert_eq!(store, Store::default());
    let store = Store {
        seen: BTreeSet::from(["viewport".into()]),
        buttons_offered: true,
    };
    let text = serde_json::to_string(&store).expect("written");
    assert_eq!(serde_json::from_str::<Store>(&text).expect("read"), store);
}

/// The window, drawn with the software painter.
/// `FOLDERSTORM_TEST_CAPTURE_DIR=<folder>` keeps the pictures.
struct Bench {
    ctx: egui::Context,
    p: Palette,
    _icons: crate::ui::icons::Icons,
    offer: Vec<&'static str>,
    key: Option<String>,
    texts: Vec<(String, Rect)>,
    pixels: Vec<u32>,
    painter: crate::crash::software::Painter,
    pointer: Pos2,
    time: f64,
}

const SIZE: [usize; 2] = [560, 640];

impl Bench {
    fn new(offer: Vec<&'static str>) -> Self {
        let theme = crate::theme::Theme::default();
        let ctx = egui::Context::default();
        theme.apply(&ctx, 1.0);
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let icons = crate::ui::icons::Icons::load(&ctx, None);
        crate::ui::widgets::place_floater(&ctx, WINDOW, pos2(30.0, 20.0), vec2(500.0, 600.0));
        toggle(&ctx);
        let mut store = Store::default();
        _ = store.visit();
        store.seen.remove("backup");
        assert!(count_visit(&ctx, &mut store) && !count_visit(&ctx, &mut store), "once an opening");
        let mut bench = Bench {
            ctx,
            p: theme.skin_palette(),
            _icons: icons,
            offer,
            key: None,
            texts: Vec::new(),
            pixels: vec![0; SIZE[0] * SIZE[1]],
            painter: Default::default(),
            pointer: pos2(5.0, 5.0),
            time: 0.0,
        };
        bench.frames(4);
        bench
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Option<Request> {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0] as f32, SIZE[1] as f32));
        self.time += 1.0 / 60.0;
        let (p, key) = (self.p, self.key.clone());
        let key = move |action| key.clone().filter(|_| action == Action::NewInventoryWindow);
        let facts = Facts {
            key: &key,
            offer: &self.offer,
        };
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
            out = show(ui.ctx(), &p, &facts);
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

    fn click(&mut self, at: Pos2) -> Option<Request> {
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

#[test]
fn the_buttons_of_the_cards_ask_what_they_say() {
    let mut bench = Bench::new(vec!["workspaces", "gesture_board"]);
    bench.key = Some("Ctrl+Shift+I".into());
    bench.frames(3);
    bench.capture("tour.png");
    // the card that is new since the last visit is on top
    let new = bench.text(tr!("fs-tour-new"));
    let backup = bench.text(tr!("fs-tour-backup"));
    assert!((new.center().y - backup.center().y).abs() < 4.0 && new.left() > backup.right());
    assert!(backup.top() < bench.text(tr!("fs-tour-layouts")).top());
    // texts stay inside their card
    for (text, rect) in &bench.texts {
        assert!(rect.right() <= 530.0, "{text:?} is cut: {rect:?}");
    }
    let at = bench.text(tr!("fs-tour-setting")).center();
    assert_eq!(bench.click(at), Some(Request::Setting("folderstorm_backup.export".into())));
    let at = bench.text(tr!("common-open")).center();
    assert_eq!(bench.click(at), Some(Request::Open(Open::Layouts)));
    let at = bench.text(tr!("fs-tour-key")).center();
    assert_eq!(
        bench.click(at),
        Some(Request::Setting("keybinds.Folderstorm.LayoutSwitcher".into()))
    );
    let at = bench.text("Ctrl+Shift+I").center();
    assert_eq!(bench.click(at), Some(Request::Setting("keybinds.NewInventoryWindow".into())));
}

#[test]
fn the_toolbar_buttons_are_offered_and_added_one_a_frame() {
    let mut bench = Bench::new(vec!["workspaces", "gesture_board"]);
    let at = bench.text(tr!("fs-tour-buttons-add")).center();
    assert_eq!(bench.click(at), Some(Request::AddButtons));
    let at = bench.text(tr!("fs-tour-buttons-no")).center();
    assert_eq!(bench.click(at), Some(Request::Decline));
    bench.offer.clear();
    bench.frames(2);
    assert!(!bench.texts.iter().any(|(text, _)| text == tr!("fs-tour-buttons-add")));

    // through the toolbars' own path, each once
    let ctx = &bench.ctx;
    let layout = crate::ui::skin::Layout::default();
    let mut toolbar = crate::ui::toolbar::ToolbarUi::default();
    let mut settings = crate::ui::toolbar::ToolbarSettings::default();
    add_buttons(ctx, BUTTONS.to_vec());
    for _ in 0..BUTTONS.len() + 1 {
        if let Some(command) = next_button(ctx) {
            crate::ui::toolbar::add_from_menu(ctx, command);
        }
        toolbar.commit_with_menus(ctx, &layout, &mut settings);
    }
    for command in BUTTONS {
        assert!(settings.placed(command, &layout), "{command}");
    }
}

#[test]
fn tour_uses_the_current_board_title() {
    assert_eq!(tr!("fs-tour-gesture-boards"), tr!("fs-gesture-board-title"));
}
