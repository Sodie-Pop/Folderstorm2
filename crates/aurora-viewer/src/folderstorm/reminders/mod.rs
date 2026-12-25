//! Event reminders: *Remind me* on an event of Search, a notice before it
//! starts, and a window that lists them (World › Event reminders…).
//!
//! The Legacy Viewer has *Remind me* too (LLEventNotifier): it keeps the
//! list on the server and shows its alert five minutes before. Aurora draws
//! the button greyed. Ours keeps the list in the settings, per account, and
//! lets the user choose how long before.
//!
//! - [`store`]: the reminders and when each one rings. Pure.
//! - `window`: the list.
//! - [`look`], [`toggle`]: the button of the two event pages
//!   (`ui/search/details.rs`, `ui/search/aurora_details.rs`), which know
//!   neither the settings nor the account: the app publishes the reminders
//!   once a frame ([`publish`]) and takes the clicks ([`take_asked`]).
//! - `app/folderstorm_reminders.rs`: gives the notices, answers their
//!   buttons and saves the settings.

pub mod store;
#[cfg(test)]
mod tests;
mod window;

use crate::settings::ClockZone;
use crate::theme::Palette;
use aurora_i18n::tr;
use std::sync::Arc;
use store::{Reminder, Stage};

pub use window::{Request, show};

/// The window's id.
pub const WINDOW: &str = "fs_event_reminders";
/// The icon in the menu and on a button whose reminder is set.
pub const ICON: &str = "bell-ringing-filled";

fn open_id() -> egui::Id {
    egui::Id::unique("fs_event_reminders_open")
}

fn asked_id() -> egui::Id {
    egui::Id::unique("fs_event_reminders_asked")
}

fn published_id() -> egui::Id {
    egui::Id::unique("fs_event_reminders_published")
}

/// Whether the window is open.
pub fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false)
}

fn set_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(open_id(), open));
}

/// The menu entry: a window shown closes, a minimized one expands, a closed
/// one opens (`widgets::toggle_floater`).
fn toggle_window(ctx: &egui::Context) {
    let mut open = is_open(ctx);
    crate::ui::widgets::toggle_floater(ctx, WINDOW, &mut open);
    set_open(ctx, open);
}

/// Opens the window (expanded).
pub fn open(ctx: &egui::Context) {
    let mut open = is_open(ctx);
    crate::ui::widgets::open_floater(ctx, WINDOW, &mut open);
    set_open(ctx, open);
}

/// The World menu's entry (the hook of `ui/bars.rs`).
pub fn menu_item(ui: &mut egui::Ui, p: &Palette) {
    if crate::ui::menu::command(ui, p, "fs-reminder-menu").item(ICON, tr!("fs-reminder-menu")) {
        toggle_window(ui.ctx());
    }
}

/// What the event pages know of the reminders.
#[derive(Clone, Default)]
struct Published {
    events: Arc<Vec<u32>>,
    before: u16,
    now: i64,
}

/// Tells the event pages which events have a reminder (once a frame,
/// before Search is drawn or after: a frame late does not matter).
pub fn publish(ctx: &egui::Context, list: &[Reminder], before: u16, now: i64) {
    ctx.data_mut(|d| {
        let known = d.get_temp_mut_or_default::<Published>(published_id());
        if !known.events.iter().copied().eq(list.iter().map(|r| r.event)) {
            known.events = Arc::new(list.iter().map(|r| r.event).collect());
        }
        known.before = before;
        known.now = now;
    });
}

/// How the button of an event page looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub icon: &'static str,
    /// The page's own label while no reminder is set.
    pub label: &'static str,
    pub enabled: bool,
    pub tip: String,
}

/// The button of `event`, whose details arrived (`known`) and which starts
/// at `start`. `label` is the page's "Remind me".
pub fn look(ctx: &egui::Context, event: u32, known: bool, start: Option<i64>, label: &'static str) -> Look {
    let published = ctx.data(|d| d.get_temp::<Published>(published_id())).unwrap_or_default();
    let mut look = Look {
        icon: "bell-filled",
        label,
        enabled: true,
        tip: String::new(),
    };
    if published.events.contains(&event) {
        look.icon = ICON;
        look.label = tr!("fs-reminder-set");
        look.tip = tr!("fs-reminder-set-tip").to_owned();
        return look;
    }
    let start = start.filter(|_| known);
    look.enabled = start.is_some_and(|start| start > published.now) && published.events.len() < store::MAX;
    look.tip = match start {
        None => tr!("common-loading-2").to_owned(),
        Some(start) if start <= published.now => tr!("fs-reminder-started-tip").to_owned(),
        Some(_) if !look.enabled => tr!("fs-reminder-full", count = store::MAX),
        Some(_) => tr!("fs-reminder-tip", time = before_text(published.before)),
    };
    look
}

/// A click on that button: the app sets or removes the reminder.
pub fn toggle(ctx: &egui::Context, event: u32) {
    ctx.data_mut(|d| d.insert_temp(asked_id(), event));
}

/// The event clicked since the last call.
pub fn take_asked(ctx: &egui::Context) -> Option<u32> {
    ctx.data_mut(|d| d.remove_temp::<u32>(asked_id()))
}

/// "10 minutes before", "1 hour before".
pub fn before_text(minutes: u16) -> String {
    if minutes >= 60 && minutes.is_multiple_of(60) {
        tr!("fs-reminder-before-hours", count = minutes / 60)
    } else {
        tr!("fs-reminder-before-minutes", count = minutes)
    }
}

/// "Fri 26 Dec, 20:00 SLT" in the clock's zone and its 12 or 24 hours, as
/// Search writes the times of its events.
pub fn when(start: i64, zone: ClockZone) -> String {
    use crate::ui::{bars::clock, land};
    let (_, month, day, weekday, hour, minute, _) = land::parts_at(start, clock::offset(zone, start));
    tr!(
        "fs-reminder-when",
        weekday = land::weekdays()[weekday.min(6)],
        day = day,
        month = land::months()[(month.max(1) - 1).min(11)],
        time = clock::hour_text(hour, minute, "", clock::chat_twelve_hours()),
        zone = clock::zone_name(zone, start)
    )
}

/// "in 25 min", "in 3 h 20 min", "in 2 days", "now", "started 5 min ago".
pub fn until(stage: Stage) -> String {
    match stage {
        Stage::Soon(minutes) if minutes < 60 => tr!("fs-reminder-in-minutes", count = minutes),
        Stage::Soon(minutes) if minutes < 24 * 60 => {
            tr!("fs-reminder-in-hours", hours = minutes / 60, minutes = minutes % 60)
        }
        Stage::Soon(minutes) => tr!("fs-reminder-in-days", count = minutes / (24 * 60)),
        Stage::Now => tr!("fs-reminder-now").to_owned(),
        Stage::Running(minutes) => tr!("fs-reminder-started", count = minutes),
    }
}

/// The title and the text of a notice.
pub fn notice(reminder: &Reminder, stage: Stage, zone: ClockZone) -> (String, String) {
    let title = match stage {
        Stage::Soon(minutes) => tr!("fs-reminder-notice-soon", count = minutes),
        Stage::Now => tr!("fs-reminder-notice-now").to_owned(),
        Stage::Running(minutes) => tr!("fs-reminder-notice-started", count = minutes),
    };
    let mut body = format!("{}\n{}", reminder.name, when(reminder.start, zone));
    if !reminder.region.is_empty() {
        body.push_str(" · ");
        body.push_str(&reminder.region);
    }
    (title, body)
}

/// The names a notice of missed events lists; the others are counted.
const MISSED_LISTED: usize = 5;

/// The notice of the events that ended while the viewer was closed.
pub fn missed_notice(names: &[String]) -> (String, String) {
    let mut body = tr!("fs-reminder-notice-missed-text").to_owned();
    for name in names.iter().take(MISSED_LISTED) {
        body.push_str("\n• ");
        body.push_str(name);
    }
    if names.len() > MISSED_LISTED {
        body.push('\n');
        body.push_str(&tr!("fs-reminder-notice-missed-more", count = names.len() - MISSED_LISTED));
    }
    (tr!("fs-reminder-notice-missed", count = names.len()), body)
}
