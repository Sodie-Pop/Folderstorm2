//! Folderstorm: event reminders in the app (the rules are in
//! `crate::folderstorm::reminders`): the notices when they are due, their
//! buttons, the window, and *Remind me* on the event pages of Search.

use super::*;
use crate::folderstorm::reminders::{
    self,
    store::{Reminder, Stage},
};
use crate::world::notifications::{Data, Kind, Response};

/// The grid's time (event starts are the grid's), as the clock's SLT.
fn grid_now() -> i64 {
    use crate::ui::bars::clock;
    clock::clock_timestamp(crate::settings::ClockZone::Slt, clock::now_unix())
}

/// The reminder of an event whose details arrived, at the start the event's
/// page shows: the details' own, else the one of its row in the list
/// (`ui::search::event_start`).
fn event_reminder(search: &crate::world::search::Search, event: u32) -> Option<Reminder> {
    use crate::world::search::{Key, Tab, Value};
    let details = search.events.get(&event)?;
    let listed = || {
        let rows = &search.list(Tab::Events)?.rows;
        let row = rows.iter().find(|row| row.key == Key::Event(event))?;
        match row.values.first() {
            Some(Value::Dated { unix, .. }) => Some(*unix),
            _ => None,
        }
    };
    let start = Some(details.date_utc).filter(|t| *t != 0).or_else(listed)?;
    Reminder::of(details, i64::from(start))
}

impl App {
    /// Every frame, before the renderer is taken: a character the session
    /// host hibernates runs that half only, and its reminders ring too.
    pub(super) fn folderstorm_reminders_due(&mut self) {
        // (once the world is shown: a notice given on the loading screen
        // would be gone before it is seen)
        if !matches!(self.screen, Screen::World) || !self.world.notifications.started {
            return;
        }
        let account = self.world.agent_id;
        if self.settings.folderstorm_reminders.list(account).is_empty() {
            return;
        }
        let due = self.settings.folderstorm_reminders.due(account, grid_now());
        for (reminder, stage) in &due.rings {
            self.folderstorm_reminder_ring(reminder, *stage);
        }
        if !due.missed.is_empty() {
            let (title, body) = reminders::missed_notice(&due.missed);
            self.folderstorm_reminder_tell(title, body, Data::None);
        }
        if due.changed {
            self.settings.save();
        }
    }

    fn folderstorm_reminder_ring(&mut self, reminder: &Reminder, stage: Stage) {
        let (title, body) = reminders::notice(reminder, stage, crate::ui::bars::clock::zone());
        log::info!("event reminder: event {}, {stage:?}", reminder.event);
        let place = reminder.position();
        self.folderstorm_reminder_tell(title, body, Data::FolderstormReminder { place });
    }

    /// Under the bell with its toast and a sound, and to the system when
    /// the viewer is behind (Preferences decide).
    fn folderstorm_reminder_tell(&mut self, title: String, body: String, data: Data) {
        use crate::world::attention::{Cause, Open};
        let id = self.world.notifications.push(Kind::Info, title, body, data);
        self.world.ui_sounds.push(UiSound::Alert);
        if let Some(notice) = self.world.notice_of(id, Open::Notifications) {
            self.tell_system(Cause::Notice, notice);
        }
    }

    /// The answer to a reminder's notice; false for another notice.
    pub(super) fn folderstorm_reminder_answer(&mut self, id: u64, answer: &Response) -> bool {
        let Some(place) = self.world.notifications.list.iter().find_map(|n| match n.data {
            Data::FolderstormReminder { place } if n.id == id => Some(place),
            _ => None,
        }) else {
            return false;
        };
        match (answer, place) {
            (Response::Accept, Some(place)) => self.folderstorm_reminder_teleport(place),
            (Response::Button(_), Some(place)) => self.show_on_map(place.x, place.y, place.z as f32),
            _ => {}
        }
        let _ = self.world.respond_notification(id, answer.clone());
        true
    }

    /// As *Teleport* on the event's page (`SearchAction::Teleport`).
    fn folderstorm_reminder_teleport(&mut self, place: glam::DVec3) {
        self.world.map.track_location(place.x, place.y, place.z as f32, true);
    }

    /// In the interface's pass: the window, and what the event pages asked.
    pub(super) fn folderstorm_reminders(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        self.folderstorm_reminders_demo(ctx);
        let (account, now) = (self.world.agent_id, grid_now());
        let mut changed = self.folderstorm_reminders_refresh(account, now);
        if let Some(event) = reminders::take_asked(ctx) {
            changed |= self.folderstorm_reminder_toggle(account, event, now);
        }
        let store = &mut self.settings.folderstorm_reminders;
        let request = reminders::show(ctx, p, store.list(account), store.before, now);
        match request {
            None => {}
            Some(reminders::Request::Remove(event)) => changed |= store.remove(account, event),
            Some(reminders::Request::Before(minutes)) => {
                store.set_before(minutes, now);
                changed = true;
            }
            Some(reminders::Request::Teleport(place)) => self.folderstorm_reminder_teleport(place),
            Some(reminders::Request::Map(place)) => self.show_on_map(place.x, place.y, place.z as f32),
            Some(reminders::Request::FindEvents) => {
                self.search_ui.open_tab(crate::world::search::Tab::Events);
                ui::widgets::open_floater(ctx, ui::search::WINDOW, &mut self.panels.search);
            }
        }
        let store = &self.settings.folderstorm_reminders;
        reminders::publish(ctx, store.list(account), store.before, now);
        if changed {
            self.settings.save();
        }
    }

    /// *Remind me* on an event: sets its reminder, or removes it.
    fn folderstorm_reminder_toggle(&mut self, account: uuid::Uuid, event: u32, now: i64) -> bool {
        let store = &mut self.settings.folderstorm_reminders;
        if store.remove(account, event) {
            return true;
        }
        let Some(reminder) = event_reminder(&self.world.search, event) else {
            return false;
        };
        match store.add(account, reminder, now) {
            Ok(()) => true,
            // (the button is greyed then)
            Err(refusal) => {
                log::info!("event reminder: not set ({refusal:?})");
                false
            }
        }
    }

    /// An event seen again in Search may have a new name, place or time.
    fn folderstorm_reminders_refresh(&mut self, account: uuid::Uuid, now: i64) -> bool {
        let store = &mut self.settings.folderstorm_reminders;
        let latest: Vec<Reminder> = store
            .list(account)
            .iter()
            .filter_map(|r| event_reminder(&self.world.search, r.event))
            .collect();
        let mut changed = false;
        for reminder in latest {
            changed |= store.refresh(account, &reminder, now);
        }
        changed
    }

    /// `AURORA_DEMO_REMINDERS=<mode>` (docs/TESTING.md): `1` opens the
    /// window with three reminders; `ring` adds one due now, whose notice
    /// comes at once; `missed` adds two that ended while the viewer was
    /// closed and one that has started.
    fn folderstorm_reminders_demo(&mut self, ctx: &egui::Context) {
        if !self.demo || self.frame_count < 30 {
            return;
        }
        let done = egui::Id::unique("fs_event_reminders_demo");
        if ctx.data(|d| d.get_temp::<bool>(done)).is_some() {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(done, true));
        let Ok(mode) = std::env::var("AURORA_DEMO_REMINDERS") else {
            return;
        };
        const HOUR: i64 = 3600;
        let now = grid_now();
        let place = Some([256_000.0 + 128.0, 256_000.0 + 128.0, 30.0]);
        let region = aurora_i18n::tr!("common-aurora-demo");
        let reminder = |event: u32, name: &str, start: i64, duration: u32| Reminder {
            event,
            name: name.to_owned(),
            region: region.to_owned(),
            place,
            start,
            duration,
            told: false,
            at_start: false,
        };
        let mut list = vec![
            reminder(1, "Live at the lighthouse", now + 3 * HOUR + 1200, 90),
            reminder(2, "Sailing race around the northern isles, third leg", now + 26 * HOUR, 120),
            reminder(3, "Sculpture garden tour", now + 75 * HOUR, 60),
        ];
        let before = i64::from(self.settings.folderstorm_reminders.before) * 60;
        match mode.as_str() {
            "ring" => list.push(reminder(4, "Jazz night", now + before - 5, 60)),
            "missed" => list.extend([
                reminder(5, "Morning yoga", now - 5 * HOUR, 60),
                reminder(6, "Building class", now - 3 * HOUR, 60),
                reminder(7, "Jazz night", now - 1500, 60),
            ]),
            _ => {}
        }
        list.sort_by_key(|r| r.start);
        self.settings.folderstorm_reminders.accounts.insert(self.world.agent_id, list);
        reminders::open(ctx);
    }
}
