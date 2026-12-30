//! The event reminders as `settings.json` keeps them (field
//! `folderstorm_reminders`), per account, and when each one rings. Pure:
//! nothing here touches egui, the clock or the network.
//!
//! Reading never fails: a reminder that cannot be read (a damaged or
//! hand-edited file) is left out, the others stay.

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// At most this many reminders for an account.
pub const MAX: usize = 100;
/// The choices of "minutes before".
pub const BEFORE: [u16; 6] = [5, 10, 15, 30, 60, 120];
pub const DEFAULT_BEFORE: u16 = 10;
/// A name or a region's name has at most this many characters.
const MAX_NAME: usize = 128;
/// How long an event without a duration is taken to last, in minutes.
const USUAL_DURATION: u32 = 60;

/// Every account's reminders.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    #[serde(deserialize_with = "accounts")]
    pub accounts: BTreeMap<Uuid, Vec<Reminder>>,
    /// The notice comes this many minutes before the start.
    #[serde(deserialize_with = "before")]
    pub before: u16,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            accounts: BTreeMap::new(),
            before: DEFAULT_BEFORE,
        }
    }
}

/// One event to be reminded of, with what its notice says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    /// The event's id in the directory.
    pub event: u32,
    pub name: String,
    /// The region's name.
    #[serde(default)]
    pub region: String,
    /// The global position; None when the directory gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<[f64; 3]>,
    /// Seconds since the epoch (UTC).
    pub start: i64,
    /// Minutes (0: unknown).
    #[serde(default)]
    pub duration: u32,
    /// Its notice was given.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
    /// Set when less than "minutes before" was left: it rings at the start.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_start: bool,
}

fn accounts<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<Uuid, Vec<Reminder>>, D::Error> {
    let serde_json::Value::Object(map) = serde_json::Value::deserialize(d)? else {
        return Ok(BTreeMap::new());
    };
    let read = |list: serde_json::Value| -> Vec<Reminder> {
        let serde_json::Value::Array(list) = list else {
            return Vec::new();
        };
        list.into_iter()
            .filter_map(|r| serde_json::from_value::<Reminder>(r).ok())
            .filter_map(Reminder::normalized)
            .take(MAX)
            .collect()
    };
    Ok(map
        .into_iter()
        .filter_map(|(account, list)| Some((account.parse().ok()?, read(list))))
        .collect())
}

fn before<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let read = serde_json::Value::deserialize(d)?.as_u64();
    Ok(read
        .and_then(|n| BEFORE.into_iter().find(|b| u64::from(*b) == n))
        .unwrap_or(DEFAULT_BEFORE))
}

/// One line, without control characters, cut at [`MAX_NAME`].
fn clean(text: &str) -> String {
    let line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    line.trim().chars().take(MAX_NAME).collect()
}

impl Reminder {
    /// The reminder of an event's details, starting at `start`. None
    /// without a start.
    pub fn of(event: &aurora_net::search::EventInfo, start: i64) -> Option<Self> {
        Self {
            event: event.id,
            name: event.name.clone(),
            region: event.sim_name.clone(),
            place: (event.global != glam::DVec3::ZERO).then(|| event.global.to_array()),
            start,
            duration: event.duration,
            told: false,
            at_start: false,
        }
        .normalized()
    }

    fn normalized(mut self) -> Option<Self> {
        self.name = clean(&self.name);
        self.region = clean(&self.region);
        self.place = self.place.filter(|p| p.iter().all(|v| v.is_finite()));
        (self.start > 0).then_some(self)
    }

    pub fn position(&self) -> Option<glam::DVec3> {
        self.place.map(glam::DVec3::from_array)
    }

    /// The end of the event.
    pub fn end(&self) -> i64 {
        let minutes = if self.duration == 0 { USUAL_DURATION } else { self.duration };
        self.start.saturating_add(i64::from(minutes) * 60)
    }

    /// When its notice comes.
    fn rings_at(&self, before: u16) -> i64 {
        if self.at_start {
            self.start
        } else {
            self.start - i64::from(before) * 60
        }
    }
}

/// How an event stands now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// It starts in this many minutes (at least 1).
    Soon(i64),
    /// It is starting.
    Now,
    /// It started this many minutes ago.
    Running(i64),
}

impl Stage {
    pub fn of(start: i64, now: i64) -> Self {
        let left = start - now;
        if left > 30 {
            // (59 s after the notice was due, still "10 minutes")
            Stage::Soon((left + 59) / 60)
        } else if left > -60 {
            Stage::Now
        } else {
            Stage::Running(-left / 60)
        }
    }
}

/// What [`Store::due`] found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Due {
    /// To tell now, by start.
    pub rings: Vec<(Reminder, Stage)>,
    /// The names of the events that ended before their notice could be given
    /// (the viewer was closed), by start.
    pub missed: Vec<String>,
    /// The store changed and must be saved.
    pub changed: bool,
}

/// Why a reminder cannot be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The event has started.
    Started,
    /// [`MAX`] reminders already.
    Full,
}

impl Store {
    /// The reminders of `account`, by start.
    pub fn list(&self, account: Uuid) -> &[Reminder] {
        self.accounts.get(&account).map_or(&[], Vec::as_slice)
    }

    /// Sets a reminder, `now` before its start.
    pub fn add(&mut self, account: Uuid, mut reminder: Reminder, now: i64) -> Result<(), Refusal> {
        if reminder.start <= now {
            return Err(Refusal::Started);
        }
        let list = self.accounts.entry(account).or_default();
        list.retain(|r| r.event != reminder.event);
        if list.len() >= MAX {
            return Err(Refusal::Full);
        }
        reminder.told = false;
        reminder.at_start = reminder.start - i64::from(self.before) * 60 <= now;
        list.push(reminder);
        list.sort_by_key(|r| (r.start, r.event));
        Ok(())
    }

    /// Removes the reminder of `event`; true when there was one.
    pub fn remove(&mut self, account: Uuid, event: u32) -> bool {
        let Some(list) = self.accounts.get_mut(&account) else {
            return false;
        };
        let len = list.len();
        list.retain(|r| r.event != event);
        let removed = list.len() != len;
        if list.is_empty() {
            self.accounts.remove(&account);
        }
        removed
    }

    /// Changes "minutes before". A reminder this would make late rings at
    /// the event's start instead of at once.
    pub fn set_before(&mut self, before: u16, now: i64) {
        self.before = before;
        for r in self.accounts.values_mut().flatten().filter(|r| !r.told) {
            r.at_start = r.start - i64::from(before) * 60 <= now;
        }
    }

    /// The details of an event seen again: its reminder follows a changed
    /// name, place or time. True when it changed.
    pub fn refresh(&mut self, account: Uuid, latest: &Reminder, now: i64) -> bool {
        let before = i64::from(self.before) * 60;
        let Some(list) = self.accounts.get_mut(&account) else {
            return false;
        };
        let Some(kept) = list.iter_mut().find(|r| r.event == latest.event) else {
            return false;
        };
        let moved = kept.start != latest.start;
        let next = Reminder {
            // (a new time still ahead is told again)
            told: kept.told && !(moved && latest.start > now),
            at_start: if moved { latest.start - before <= now } else { kept.at_start },
            ..latest.clone()
        };
        if *kept == next {
            return false;
        }
        *kept = next;
        list.sort_by_key(|r| (r.start, r.event));
        true
    }

    /// The notices due at `now`, each given once. An event that ended is
    /// taken off the list.
    pub fn due(&mut self, account: Uuid, now: i64) -> Due {
        let mut due = Due::default();
        let before = self.before;
        let Some(list) = self.accounts.get_mut(&account) else {
            return due;
        };
        list.retain_mut(|r| {
            if now >= r.end() {
                due.changed = true;
                if !r.told {
                    due.missed.push(r.name.clone());
                }
                return false;
            }
            if !r.told && now >= r.rings_at(before) {
                r.told = true;
                due.changed = true;
                due.rings.push((r.clone(), Stage::of(r.start, now)));
            }
            true
        });
        if list.is_empty() {
            self.accounts.remove(&account);
        }
        due
    }
}
