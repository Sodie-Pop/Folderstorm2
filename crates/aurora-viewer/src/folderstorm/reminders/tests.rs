use super::store::{BEFORE, DEFAULT_BEFORE, MAX, Refusal, Reminder, Stage, Store};
use super::*;
use egui::{Pos2, Rect, pos2, vec2};
use uuid::Uuid;

const ME: Uuid = Uuid::from_u128(42);
const ALT: Uuid = Uuid::from_u128(43);
const NOW: i64 = 1_800_000_000;
const MINUTE: i64 = 60;

fn reminder(event: u32, start: i64) -> Reminder {
    Reminder {
        event,
        name: format!("Event {event}"),
        region: "Aurora Demo".into(),
        place: Some([256_128.0, 256_128.0, 30.0]),
        start,
        duration: 60,
        told: false,
        at_start: false,
    }
}

#[test]
fn portable_settings_only_carry_the_reminder_lead_time() {
    use crate::settings::{Settings, backup::Backup};
    let mut current = Settings::default();
    for (account, event) in [(ME, 1), (ALT, 2)] {
        current
            .folderstorm_reminders
            .add(account, reminder(event, NOW + 3600), NOW)
            .unwrap();
    }
    current.folderstorm_reminders.before = 30;
    let mut exported = serde_json::to_value(Backup::new(&current, None)).unwrap();
    let section = &exported["settings"]["folderstorm_reminders"];
    assert!(section.get("accounts").is_none());
    assert_eq!(section["before"], 30);
    current.folderstorm_reminders.before = 5;
    let restore = |value: &serde_json::Value| {
        let backup = Backup::parse(&serde_json::to_vec(value).unwrap()).unwrap();
        let saved = backup.settings(&current).unwrap().folderstorm_reminders;
        assert_eq!(saved.accounts, current.folderstorm_reminders.accounts);
        saved.before
    };
    assert_eq!(restore(&exported), 30);
    // Older exports may include other accounts or predate reminders entirely.
    exported["settings"]["folderstorm_reminders"]["accounts"] = serde_json::json!({});
    assert_eq!(restore(&exported), 30);
    exported["settings"].as_object_mut().unwrap().remove("folderstorm_reminders");
    assert_eq!(restore(&exported), DEFAULT_BEFORE);
}

fn events(store: &Store) -> Vec<u32> {
    store.list(ME).iter().map(|r| r.event).collect()
}

#[test]
fn a_notice_comes_once_ten_minutes_before_and_the_event_leaves_at_its_end() {
    let mut store = Store::default();
    let start = NOW + 60 * MINUTE;
    store.add(ME, reminder(1, start), NOW).expect("set");
    assert_eq!(store.due(ME, start - 10 * MINUTE - 1), Default::default(), "too early");
    let due = store.due(ME, start - 10 * MINUTE);
    assert_eq!(due.rings.len(), 1);
    assert_eq!(due.rings[0].1, Stage::Soon(10));
    assert!(due.changed && due.missed.is_empty());
    assert_eq!(store.due(ME, start - 9 * MINUTE), Default::default(), "once");
    // it stays in the list, to teleport from there, until it ends
    assert_eq!(events(&store), [1]);
    assert_eq!(store.due(ME, start + 59 * MINUTE), Default::default());
    let due = store.due(ME, start + 60 * MINUTE);
    assert!(
        due.changed && due.missed.is_empty() && due.rings.is_empty(),
        "told already: not missed"
    );
    assert!(store.accounts.is_empty());
}

#[test]
fn a_viewer_that_was_closed_says_what_started_and_what_ended() {
    let mut store = Store::default();
    for (event, start) in [(1, 60), (2, 170), (3, 185), (4, 600)] {
        store.add(ME, reminder(event, NOW + start * MINUTE), NOW).expect("set");
    }
    // back three hours later: 1 is over, 2 runs, 3 starts soon, 4 is far
    let due = store.due(ME, NOW + 180 * MINUTE);
    assert_eq!(due.missed, ["Event 1"]);
    let rings: Vec<_> = due.rings.iter().map(|(r, stage)| (r.event, *stage)).collect();
    assert_eq!(rings, [(2, Stage::Running(10)), (3, Stage::Soon(5))]);
    assert_eq!(events(&store), [2, 3, 4]);
    // another account's reminders are its own
    assert!(store.list(ALT).is_empty());
    assert_eq!(store.due(ALT, NOW + 10_000 * MINUTE), Default::default());
}

#[test]
fn an_event_that_starts_very_soon_rings_at_its_start() {
    let mut store = Store::default();
    let start = NOW + 5 * MINUTE;
    store.add(ME, reminder(1, start), NOW).expect("set");
    assert_eq!(store.due(ME, NOW), Default::default(), "not at the click");
    assert_eq!(store.due(ME, start).rings[0].1, Stage::Now);
    // started, or too many: refused
    assert_eq!(store.add(ME, reminder(2, NOW), NOW), Err(Refusal::Started));
    let mut full = Store::default();
    for event in 0..MAX as u32 {
        full.add(ME, reminder(event, start), NOW).expect("room");
    }
    assert_eq!(full.add(ME, reminder(1000, start), NOW), Err(Refusal::Full));
    // set again: the same one, not a second
    assert_eq!(full.add(ME, reminder(3, start), NOW), Ok(()));
    assert_eq!(full.list(ME).len(), MAX);
}

#[test]
fn a_longer_notice_never_rings_at_once() {
    let mut store = Store::default();
    let start = NOW + 40 * MINUTE;
    store.add(ME, reminder(1, start), NOW).expect("set");
    store.set_before(60, NOW);
    assert_eq!(store.due(ME, NOW), Default::default());
    // back to a time still ahead: before the start again
    store.set_before(30, NOW);
    assert_eq!(store.due(ME, start - 30 * MINUTE).rings[0].1, Stage::Soon(30));
}

#[test]
fn an_event_moved_by_its_organizer_moves_its_reminder() {
    let mut store = Store::default();
    let start = NOW + 60 * MINUTE;
    store.add(ME, reminder(1, start), NOW).expect("set");
    assert!(!store.refresh(ME, &reminder(1, start), NOW), "nothing new");
    assert!(!store.refresh(ME, &reminder(9, start), NOW), "no such reminder");
    let _ = store.due(ME, start - 10 * MINUTE);
    let later = Reminder {
        region: "Elsewhere".into(),
        ..reminder(1, start + 120 * MINUTE)
    };
    assert!(store.refresh(ME, &later, start - 5 * MINUTE));
    assert_eq!(store.list(ME)[0].region, "Elsewhere");
    // told for the old time: told again for the new one
    assert_eq!(store.due(ME, start), Default::default());
    assert_eq!(store.due(ME, start + 110 * MINUTE).rings[0].1, Stage::Soon(10));
    assert!(store.remove(ME, 1) && !store.remove(ME, 1));
}

#[test]
fn a_damaged_file_loses_only_what_cannot_be_read() {
    let mut store = Store {
        before: 30,
        ..Default::default()
    };
    store.add(ME, reminder(1, NOW + 3600), NOW).expect("set");
    let text = serde_json::to_string(&store).expect("written");
    assert_eq!(serde_json::from_str::<Store>(&text).expect("read"), store);
    let damaged = serde_json::json!({
        "accounts": {
            ME.to_string(): [
                {"event": 1, "name": "Good\nname", "start": NOW},
                {"event": "two", "name": "Bad id", "start": NOW},
                {"event": 3, "name": "No start"},
                {"event": 4, "name": "Before time", "start": 0},
                7
            ],
            ALT.to_string(): "nothing",
            "not an account": []
        },
        "before": 7
    });
    let read: Store = serde_json::from_value(damaged).expect("never fails");
    assert_eq!(events(&read), [1]);
    assert_eq!(read.list(ME)[0].name, "Good name");
    assert_eq!(read.list(ME)[0].position(), None);
    assert_eq!(read.before, DEFAULT_BEFORE);
    for broken in ["{\"accounts\": 3}", "{\"before\": \"soon\"}", "{}"] {
        assert_eq!(serde_json::from_str::<Store>(broken).expect("never fails"), Store::default());
    }
}

#[test]
fn times_are_written_in_the_clocks_zone() {
    // 2026-12-26 04:00 UTC: Friday 20:00 in SLT (winter), 2026-07-04 03:00
    // UTC: Friday 20:00 in SLT (summer)
    for (start, day, month) in [(1_798_257_600, 25, 11), (1_783_134_000, 3, 6)] {
        let text = when(start, ClockZone::Slt);
        let month = crate::ui::land::months()[month];
        assert_eq!(
            text,
            tr!(
                "fs-reminder-when",
                weekday = crate::ui::land::weekdays()[5],
                day = day,
                month = month,
                time = "20:00",
                zone = "SLT"
            )
        );
    }
    let (title, body) = notice(&reminder(1, 1_798_257_600), Stage::Soon(10), ClockZone::Slt);
    assert_eq!(title, tr!("fs-reminder-notice-soon", count = 10));
    assert!(body.starts_with("Event 1\n") && body.ends_with("SLT · Aurora Demo"), "{body}");
    let names: Vec<String> = (0..7).map(|n| format!("Event {n}")).collect();
    let (_, body) = missed_notice(&names);
    assert!(body.contains("• Event 4") && !body.contains("• Event 5"));
    assert!(body.ends_with(&tr!("fs-reminder-notice-missed-more", count = 2)));
    // every choice of the window has a text of its own
    let texts: std::collections::HashSet<String> = BEFORE.into_iter().map(before_text).collect();
    assert_eq!(texts.len(), BEFORE.len());
}

#[test]
fn the_button_says_what_it_does_or_why_it_cannot() {
    let ctx = egui::Context::default();
    let list = [reminder(1, NOW + 3600)];
    publish(&ctx, &list, 10, NOW);
    let look = |event, known, start| look(&ctx, event, known, start, "Remind me");
    let ready = look(2, true, Some(NOW + 60));
    assert!(ready.enabled && ready.label == "Remind me" && ready.icon == "bell-filled");
    assert_eq!(ready.tip, tr!("fs-reminder-tip", time = before_text(10)));
    let set = look(1, true, Some(NOW + 3600));
    assert!(set.enabled && set.label == tr!("fs-reminder-set") && set.icon == ICON);
    let started = look(2, true, Some(NOW));
    assert!(!started.enabled && started.tip == tr!("fs-reminder-started-tip"));
    // details not there yet, or an event without a date
    assert!(!look(2, false, Some(NOW + 60)).enabled && !look(2, true, None).enabled);
    // one removed can still be set again on an event of the list
    assert!(look(1, false, None).enabled);
    assert_eq!(take_asked(&ctx), None);
    toggle(&ctx, 2);
    assert_eq!((take_asked(&ctx), take_asked(&ctx)), (Some(2), None));
}

/// The window, drawn with the software painter.
/// `FOLDERSTORM_TEST_CAPTURE_DIR=<folder>` keeps the pictures.
struct Bench {
    ctx: egui::Context,
    p: Palette,
    _icons: crate::ui::icons::Icons,
    list: Vec<Reminder>,
    texts: Vec<(String, Rect)>,
    pixels: Vec<u32>,
    painter: crate::crash::software::Painter,
    pointer: Pos2,
    time: f64,
}

const SIZE: [usize; 2] = [480, 360];

impl Bench {
    fn new(list: Vec<Reminder>) -> Self {
        let theme = crate::theme::Theme::default();
        let ctx = egui::Context::default();
        theme.apply(&ctx, 1.0);
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let icons = crate::ui::icons::Icons::load(&ctx, None);
        crate::ui::widgets::place_floater(&ctx, WINDOW, pos2(30.0, 20.0), vec2(420.0, 310.0));
        open(&ctx);
        let mut bench = Bench {
            ctx,
            p: theme.skin_palette(),
            _icons: icons,
            list,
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
        let (p, list) = (self.p, &self.list);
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
            out = show(ui.ctx(), &p, list, 10, NOW);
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
fn the_window_lists_the_reminders_and_its_buttons_act() {
    let mut list = vec![reminder(1, NOW + 200 * MINUTE), reminder(2, NOW + 26 * 60 * MINUTE)];
    list[0].name = "A very long event name that does not fit on one line of the window".into();
    list[1].place = None;
    let mut bench = Bench::new(list);
    bench.capture("event-reminders.png");
    bench.text("Event 2");
    let time = format!(
        "{} · {}",
        when(NOW + 200 * MINUTE, crate::ui::bars::clock::zone()),
        until(Stage::Soon(200))
    );
    let row = bench.text(&time);
    // along the row, from the window's right edge: its three icons in order
    let mut icons: Vec<Request> = (0..30)
        .filter_map(|n| bench.click(pos2(450.0 - 5.0 * n as f32, row.center().y)))
        .collect();
    icons.dedup();
    let place = glam::DVec3::new(256_128.0, 256_128.0, 30.0);
    assert_eq!(icons, [Request::Remove(1), Request::Map(place), Request::Teleport(place)]);
}

#[test]
fn an_empty_window_leads_to_the_events_of_search() {
    let mut bench = Bench::new(Vec::new());
    bench.capture("event-reminders-empty.png");
    bench.text(tr!("fs-reminder-none"));
    let find = bench.text(tr!("fs-reminder-find"));
    assert_eq!(bench.click(find.center()), Some(Request::FindEvents));
}
