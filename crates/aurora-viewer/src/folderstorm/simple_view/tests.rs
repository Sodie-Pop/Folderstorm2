use super::menu::{FULL, KEEP, SWITCH};
use super::store::{FILE, Kept, OFFERS, Saved, Windows};
use super::*;
use crate::settings::{ChatThumbnails, Settings, interface_account::Account};
use crate::ui::skin::{Layout, ToolButton};
use crate::ui::toolbar::{commands, presets::Preset, profile, ready};
use std::path::PathBuf;
use uuid::Uuid;

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aurora-simple-view-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn flush() {
    assert!(crate::saves::wait(std::time::Duration::from_secs(10)));
}

fn with(preset: Preset) -> Settings {
    let mut settings = Settings::default();
    preset.apply(&mut settings, &Layout::default());
    settings
}

/// What an account keeps of its interface, all of it.
fn interface(settings: &Settings) -> Account {
    Account::current(settings).expect("the bars are in place")
}

fn show(ctx: &egui::Context, simple: bool, pay_limit: Option<i32>) {
    publish(
        ctx,
        Shown {
            account: true,
            unavailable: false,
            simple,
            pay_limit,
        },
    );
}

/// One frame of `body`, and the texts it painted.
fn frame_of(ctx: &egui::Context, events: Vec<egui::Event>, body: impl FnMut(&mut egui::Ui)) -> Vec<(String, egui::Rect)> {
    fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => out.push((text.galley.text().to_owned(), text.visual_bounding_rect())),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts(shape, out)),
            _ => {}
        }
    }
    let input = egui::RawInput {
        events,
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, body);
    output.textures_delta.clear();
    let mut out = Vec::new();
    for clipped in &output.shapes {
        texts(&clipped.shape, &mut out);
    }
    out
}

#[test]
fn the_simple_bars_are_a_valid_interface_that_no_migration_changes() {
    let bars = bars::bundled();
    assert!(bars.locked, "a stray drag must not move a newcomer's buttons");
    let mut same = bars.clone();
    let layout = Layout::default();
    same.sanitize();
    assert!(!same.migrate_vr_button());
    assert!(!same.migrate_director_button());
    assert!(!same.migrate_build_icons());
    assert!(!same.compose_chat(&layout));
    assert!(!same.ensure_import_bar(&layout));
    assert!(!same.single_gaps());
    assert_eq!(&same, bars);
    let buttons: Vec<&ToolButton> = bars.top.iter().chain(bars.buttons.iter().flatten()).collect();
    let controls = buttons
        .iter()
        .filter(|button| button.icon != "separator-vertical")
        .inspect(|button| {
            assert!(ready(&button.command) || button.command == FULL, "{}", button.command);
        })
        .count();
    assert_eq!(controls, 17, "folderstorm/plans/new-user-mode.md, section 4.1");
    assert!(buttons.iter().any(|button| button.command == FULL), "the way out is on the bar");
}

/// Buttons, base, selected and previous interface, lock: everything comes
/// back, for each built-in interface and for one the user arranged.
#[test]
fn leaving_gives_back_exactly_the_interface_the_account_had() {
    let layout = Layout::default();
    let mut arranged = with(Preset::Photographer);
    {
        let toolbar = arranged.toolbar.as_mut().unwrap();
        toolbar.locked = true;
        toolbar.address_visible = Some(false);
        toolbar.left.push(ToolButton {
            command: "radar".into(),
            icon: "radar-filled".into(),
            tooltip: String::new(),
        });
    }
    arranged.toolbar_previous = Some(profile::snapshot(with(Preset::Legacy).toolbar.as_ref().unwrap(), &layout, false));
    let windows = Windows {
        people: true,
        minimap: false,
        conversations: true,
    };
    arranged.chat_thumbnails = ChatThumbnails::ChatBar;
    for mut settings in Preset::ALL.into_iter().map(with).chain([arranged]) {
        let before = interface(&settings);
        let thumbnails = settings.chat_thumbnails;
        let mut saved = Saved::first_use();
        bars::enter(&mut settings, &mut saved, windows);
        assert!(bars::in_place(&settings) && saved.simple && saved.offers == 0);
        assert!(!settings.classic_bars && settings.toolbar.as_ref().is_some_and(|toolbar| toolbar.locked));
        assert_eq!(settings.chat_thumbnails, ChatThumbnails::TopRight, "at the Conversations button");
        // asked twice, the bars kept are still the account's
        bars::enter(&mut settings, &mut saved, Windows::default());
        // and through its file, as after a restart
        let mut saved: Saved = serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(bars::leave(&mut settings, &mut saved, &layout), windows);
        assert_eq!(interface(&settings), before);
        assert_eq!(settings.chat_thumbnails, thumbnails);
        assert_eq!(saved, Saved::default());
    }
}

#[test]
fn the_users_own_shortcuts_still_work_in_simple_view() {
    let mut settings = with(Preset::Light);
    let binding = |key: &str| crate::keybinds::Binding {
        input: crate::keybinds::Input::Key(key.into()),
        ctrl: true,
        shift: true,
        alt: false,
    };
    let own = &mut settings.toolbar.as_mut().unwrap().shortcuts;
    own.insert("gestures".into(), binding("KeyY"));
    own.insert("block:gestures".into(), binding("KeyU"));
    own.insert("drawer:mine".into(), binding("KeyI"));
    bars::enter(&mut settings, &mut Saved::default(), Windows::default());
    let shortcuts = &settings.toolbar.as_ref().unwrap().shortcuts;
    assert!(
        shortcuts.contains_key("gestures"),
        "a button not on the simple bars runs like its menu entry"
    );
    assert!(shortcuts.contains_key("drawer:import_bar"), "Ctrl+U");
    assert!(!shortcuts.contains_key("block:gestures") && !shortcuts.contains_key("drawer:mine"));
}

/// Whatever the two files of the account say, the bars and the view agree.
#[test]
fn a_login_puts_the_bars_and_the_view_in_agreement() {
    let layout = Layout::default();
    let full = with(Preset::OldSchool);
    let mut simple = full.clone();
    let mut kept = Saved::default();
    bars::enter(&mut simple, &mut kept, Windows::default());

    // both agree: nothing moves
    let mut settings = full.clone();
    assert!(!bars::at_login(&mut settings, &mut Saved::default(), &layout));
    let mut settings = simple.clone();
    assert!(!bars::at_login(&mut settings, &mut kept.clone(), &layout));

    // simple, but its interface's file is gone: the simple bars again, and
    // the bars to put back are still the first ones
    let mut settings = with(Preset::Legacy);
    let mut saved = kept.clone();
    assert!(bars::at_login(&mut settings, &mut saved, &layout));
    assert!(bars::in_place(&settings));
    bars::leave(&mut settings, &mut saved, &layout);
    assert_eq!(interface(&settings), interface(&full));

    // the full viewer, but the simple bars another account of the PC left:
    // the standard interface, unlocked
    let mut settings = simple.clone();
    settings.classic_pay_window = true;
    assert!(bars::at_login(&mut settings, &mut Saved::first_use(), &layout));
    assert!(settings.classic_pay_window, "the look of the PC's windows is not the bars'");
    assert!(!bars::in_place(&settings));
    assert_eq!(settings.toolbar, with(Preset::Light).toolbar);
    assert!(!settings.toolbar.as_ref().unwrap().locked);
}

#[test]
fn another_interface_loaded_over_the_simple_bars_wins() {
    let layout = Layout::default();
    let mut settings = with(Preset::Light);
    let mut saved = Saved::default();
    assert!(!bars::replaced(&settings, &mut saved));
    bars::enter(&mut settings, &mut saved, Windows::default());
    assert!(!bars::replaced(&settings, &mut saved));
    Preset::Photographer.apply(&mut settings, &layout);
    assert!(bars::replaced(&settings, &mut saved));
    assert_eq!(saved, Saved::default());
}

/// `settings.json` is the PC's: after a logout the next account, and the
/// login screen, do not start from the simple bars.
#[test]
fn a_session_that_ends_leaves_the_full_bars_to_the_other_accounts() {
    let layout = Layout::default();
    let mut settings = with(Preset::Photographer);
    let before = interface(&settings);
    let mut saved = Saved::default();
    let windows = Windows {
        people: true,
        ..Default::default()
    };
    bars::enter(&mut settings, &mut saved, windows);
    let own = saved.clone();
    assert_eq!(bars::session_ends(&mut settings, &saved, &layout), Some(windows));
    assert_eq!(interface(&settings), before);
    assert_eq!(saved, own, "the account itself stays in Simple view");
    assert_eq!(bars::session_ends(&mut settings, &Saved::default(), &layout), None);
}

#[test]
fn only_an_account_new_to_this_viewer_is_asked_and_twice_at_most() {
    let new = scratch();
    let mut saved = store::open(&new).unwrap();
    assert_eq!(saved, Saved::first_use());
    assert_eq!(saved.offers, OFFERS);
    // put off at the first login, the second one asks again, not the third
    saved.offers -= 1;
    store::save(new.join(FILE), &saved);
    flush();
    assert_eq!(store::open(&new).unwrap().offers, 1);
    // an answer ends it
    saved.chosen(false);
    store::save(new.join(FILE), &saved);
    flush();
    assert_eq!(store::open(&new).unwrap().offers, 0);

    // an account that already had its interface here
    let old = scratch();
    std::fs::write(old.join(crate::settings::interface_account::FILE), b"{}").unwrap();
    assert_eq!(store::open(&old), Some(Saved::default()));
}

#[test]
fn a_file_that_cannot_be_read_is_the_full_viewer() {
    for broken in ["", "{", "[]", r#"{"simple":true,"kept":{"interface":{"toolbar":7}}}"#] {
        let dir = scratch();
        std::fs::write(dir.join(FILE), broken).unwrap();
        assert_eq!(store::open(&dir), None, "{broken}");
        assert_eq!(
            std::fs::read(crate::tolerant::backup_path(&dir.join(FILE))).unwrap(),
            broken.as_bytes()
        );
    }
    // a limit that would mean something else than an amount is none
    let saved: Saved = serde_json::from_str(r#"{"simple":true,"pay_limit":-5,"later":1}"#).unwrap();
    assert!(saved.simple && saved.pay_limit.is_none());
}

#[test]
fn an_unknown_toolbar_mode_preserves_the_original_and_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let mut settings = with(Preset::Legacy);
    let mut saved = Saved::default();
    bars::enter(&mut settings, &mut saved, Windows::default());
    let mut newer = serde_json::to_value(&saved).unwrap();
    newer["kept"]["interface"]["toolbar"]["top_style"]["mode"] = "future_mode".into();
    let bytes = serde_json::to_vec_pretty(&newer).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    assert_eq!(store::open(dir.path()), None);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(std::fs::read(crate::tolerant::backup_path(&path)).unwrap(), bytes);
}

#[test]
fn what_is_kept_is_written_and_read_back() {
    let dir = scratch();
    let settings = with(Preset::Legacy);
    let saved = Saved {
        simple: true,
        offers: 0,
        pay_limit: Some(250),
        kept: Some(Kept {
            interface: interface(&settings),
            windows: Windows {
                minimap: true,
                ..Default::default()
            },
            thumbnails: ChatThumbnails::Off,
        }),
    };
    store::save(dir.join(FILE), &saved);
    flush();
    assert_eq!(store::open(&dir), Some(saved));
}

fn catalogue(ctx: &egui::Context) -> std::sync::Arc<commands::Catalogue> {
    let p = crate::theme::Theme::default().palette();
    let mut panels = crate::ui::Panels::from_settings(&Settings::default());
    let mut st = crate::ui::bars::islands::tests::status(true, true);
    st.marketplace = true;
    st.avatar_welcome = true;
    st.destinations = true;
    st.grid_help = Some(crate::ui::bars::GridHelp {
        grid: "Demo".into(),
        url: "https://example.org/".into(),
    });
    frame_of(ctx, Vec::new(), |ui| crate::ui::bars::collect_menu(ui, &p, &mut panels, &st));
    commands::catalogue(ctx)
}

/// An upstream rename fails here, instead of hiding a row in silence.
#[test]
fn every_menu_row_kept_exists() {
    let ctx = egui::Context::default();
    show(&ctx, true, None);
    let catalogue = catalogue(&ctx);
    for id in KEEP {
        // (only a published build looks for updates)
        if *id != "menu:common-help/update-check" {
            assert!(catalogue.find(id).is_some(), "{id} is not in the main menu any more");
        }
    }
    assert!(catalogue.unnamed.is_empty(), "{:?}", catalogue.unnamed);
}

#[test]
fn the_menu_is_short_in_simple_view_and_whole_in_the_full_viewer() {
    let ctx = egui::Context::default();
    show(&ctx, true, None);
    let catalogue = catalogue(&ctx);
    let layout = Default::default();
    let ids = |parent: &str| -> Vec<String> {
        let mut children = catalogue.children(parent, &layout);
        menu::keep(&ctx, &mut children);
        children.iter().map(|entry| entry.button.command.clone()).collect()
    };
    let simple = ids("");
    assert_eq!(
        simple,
        [
            "menu:common-me",
            "menu:ui-bars-communicate",
            "menu:common-world",
            "menu:common-contents",
            "menu:common-help",
            FULL
        ]
    );
    // safety is always in reach, and Help keeps its key hints
    let me = ids("menu:common-me");
    for id in [
        "common-go-home",
        "common-stand-up",
        "ui-bars-preferences",
        "ui-bars-log-out",
        "ui-bars-quit-aurora-viewer",
    ] {
        assert!(me.contains(&format!("menu:common-me/{id}")), "{id}");
    }
    let help = ids("menu:common-help");
    assert!(help.contains(&"menu:common-help/report-abuse-title".to_owned()) && help.contains(&SWITCH.to_owned()));
    let hints = catalogue
        .children("menu:common-help", &layout)
        .iter()
        .filter(|entry| entry.info)
        .count();
    let kept = help.iter().filter(|id| catalogue.find(id).is_some_and(|entry| entry.info)).count();
    assert!(hints >= 5 && kept == hints);
    assert!(ids("menu:common-world").len() < 20);

    let whole = catalogue.children("", &layout).len();
    show(&ctx, false, None);
    assert_eq!(ids("").len(), whole, "the full viewer draws every row");
    assert!(whole > simple.len());
}

#[test]
fn separators_only_stand_between_two_rows() {
    use menu::{Part::*, drawn};
    assert_eq!(
        drawn(&[Separator, Kept, Hidden, Separator, Separator, Hidden, Kept, Separator, Hidden]),
        [false, true, false, false, true, false, true, false, false]
    );
    assert_eq!(drawn(&[Separator, Hidden, Separator]), [false; 3]);
}

#[test]
fn the_menus_rows_leave_a_request() {
    let ctx = egui::Context::default();
    let p = crate::theme::Theme::default().palette();
    let mut panels = crate::ui::Panels::from_settings(&Settings::default());
    let st = crate::ui::bars::islands::tests::status(true, true);
    let mut run = |id: &str| {
        frame_of(&ctx, Vec::new(), |ui| {
            crate::ui::bars::collect_menu(ui, &p, &mut panels, &st);
            commands::request(ui.ctx(), id);
            crate::ui::bars::dispatch_menu(ui, &p, &mut panels, &st);
        });
        take_requests(&ctx)
    };
    // on the login screen there is no account whose view could change
    assert_eq!(run(SWITCH), []);
    show(&ctx, false, None);
    assert_eq!(run(SWITCH), [Request::Simple(true)]);
    assert_eq!(run(FULL), [], "no way to the full viewer from itself");
    show(&ctx, true, None);
    assert_eq!(run(SWITCH), [Request::Simple(false)]);
    assert_eq!(run(FULL), [Request::Simple(false)]);
}

#[test]
fn preferences_keep_their_first_pages_and_the_one_open() {
    use crate::ui::options::Page;
    let short: Vec<Page> = Page::ALL
        .into_iter()
        .filter(|page| prefs::listed(true, *page, Page::Graphics))
        .collect();
    assert_eq!(short, prefs::PAGES);
    assert!(prefs::listed(true, Page::Rlva, Page::Rlva), "a link to a hidden page shows it");
    assert!(Page::ALL.into_iter().all(|page| prefs::listed(false, page, Page::Graphics)));

    let ctx = egui::Context::default();
    assert!(!prefs::short(&ctx, false), "the full viewer");
    show(&ctx, true, None);
    assert!(prefs::short(&ctx, false));
    assert!(!prefs::short(&ctx, true), "the search reads every page");
}

/// "Show all settings" holds while Preferences stays open.
#[test]
fn all_the_pages_show_until_preferences_closes() {
    let ctx = egui::Context::default();
    let p = crate::theme::Theme::default().palette();
    show(&ctx, true, None);
    let mut short = Vec::new();
    let mut page = |events: Vec<egui::Event>| {
        let mut now = false;
        let texts = frame_of(&ctx, events, |ui| {
            now = prefs::short(ui.ctx(), false);
            prefs::all_row(ui, &p, now);
        });
        short.push(now);
        texts
    };
    page(Vec::new());
    let texts = page(Vec::new());
    let row = texts
        .iter()
        .find(|(text, _)| text == aurora_i18n::tr!("fs-simple-view-all-settings"))
        .expect("the row")
        .1
        .center();
    let click = |pressed| egui::Event::PointerButton {
        pos: row,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    page(vec![egui::Event::PointerMoved(row), click(true)]);
    page(vec![click(false)]);
    for _ in 0..10 {
        page(Vec::new());
    }
    assert_eq!(short[short.len() - 8..], [false; 8]);
    // closed for a while
    for _ in 0..5 {
        frame_of(&ctx, Vec::new(), |_| {});
    }
    assert!(prefs::short(&ctx, false));
}

#[test]
fn payments_are_all_confirmed_unless_under_the_residents_limit() {
    use crate::ui::pay::needs_confirmation;
    let ctx = egui::Context::default();
    let asks = |own: (bool, i32), amount: i32| {
        let (confirm, threshold) = pay::rules(&ctx, own);
        needs_confirmation(confirm, threshold, amount, Some(1_000_000), false)
    };
    // the full viewer keeps the account's own settings
    show(&ctx, false, Some(250));
    assert!(!asks((false, 200), 5000) && !asks((true, 200), 200) && asks((true, 200), 201));
    // Simple view asks every time, even with the setting off
    show(&ctx, true, None);
    assert!(asks((false, 200), 1) && asks((true, 5000), 1));
    // up to the limit, that amount included, it does not
    show(&ctx, true, Some(250));
    assert!(!asks((true, 0), 250) && asks((false, 5000), 251));
}

/// "Don't ask again" counts once its payment is made, not when the question
/// is refused, and a new question starts unticked.
#[test]
fn dont_ask_again_is_kept_with_the_payment_only() {
    let ctx = egui::Context::default();
    let p = crate::theme::Theme::default().palette();
    let draw = |events: Vec<egui::Event>| frame_of(&ctx, events, |ui| pay::dont_ask(ui, &p));
    let label = aurora_i18n::tr!("fs-simple-view-pay-dont-ask");
    show(&ctx, false, None);
    assert!(draw(Vec::new()).is_empty(), "the full viewer's confirmation is Aurora's own");
    show(&ctx, true, None);
    draw(Vec::new());
    let texts = draw(Vec::new());
    assert!(texts.iter().any(|(text, _)| text.contains("250")), "{texts:?}");
    let at = texts.iter().find(|(text, _)| text == label).expect("the line").1.center();
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // unticked: paying changes nothing
    pay::sent(&ctx);
    assert_eq!(take_requests(&ctx), []);
    let tick = || {
        draw(Vec::new());
        draw(vec![egui::Event::PointerMoved(at), click(true)]);
        draw(vec![click(false)]);
    };
    // ticked, then refused: the question leaves the screen
    tick();
    for _ in 0..5 {
        frame_of(&ctx, Vec::new(), |_| {});
    }
    pay::sent(&ctx);
    assert_eq!(take_requests(&ctx), []);
    // ticked and paid
    tick();
    pay::sent(&ctx);
    assert_eq!(take_requests(&ctx), [Request::PayLimit(Some(store::PAY_LIMIT))]);
    pay::sent(&ctx);
    assert_eq!(take_requests(&ctx), [], "once");
}

#[test]
fn the_offer_answers_with_its_buttons_and_escape_chooses_nothing() {
    let p = crate::theme::Theme::default().palette();
    let ask = |label: Option<&str>| {
        let ctx = egui::Context::default();
        let mut answer = None;
        let mut texts = Vec::new();
        for _ in 0..4 {
            texts = frame_of(&ctx, Vec::new(), |ui| {
                assert_eq!(offer::show(ui.ctx(), &p), None);
            });
        }
        let events = match label {
            Some(label) => {
                let at = texts.iter().find(|(text, _)| text == label).expect("the button").1.center();
                let click = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                vec![vec![egui::Event::PointerMoved(at), click(true)], vec![click(false)]]
            }
            None => vec![vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]],
        };
        for events in events {
            frame_of(&ctx, events, |ui| answer = answer.or(offer::show(ui.ctx(), &p)));
        }
        answer
    };
    assert_eq!(
        ask(Some(aurora_i18n::tr!("fs-simple-view-offer-simple"))),
        Some(offer::Answer::Simple)
    );
    assert_eq!(ask(Some(aurora_i18n::tr!("fs-simple-view-full"))), Some(offer::Answer::Full));
    assert_eq!(
        ask(Some(aurora_i18n::tr!("fs-simple-view-offer-not-now"))),
        Some(offer::Answer::Later)
    );
    assert_eq!(ask(None), Some(offer::Answer::Later));
}

#[test]
fn the_icons_are_embedded() {
    let buttons = bars::bundled().top.iter().chain(bars::bundled().buttons.iter().flatten());
    for icon in buttons
        .map(|button| button.icon.as_str())
        .chain([menu::ICON, menu::FULL_ICON, "dots", "adjustments-filled"])
    {
        assert!(crate::ui::icons::embedded(icon), "{icon}");
    }
}
