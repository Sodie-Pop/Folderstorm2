//! The no-copy items rezzed from this viewer, as `settings.json` keeps them
//! (field `folderstorm_left_in_world`), per account, and the two rules of
//! the guard: which land returns an object, and which inventory item is one
//! that came back. Pure: nothing here touches egui or the network.
//!
//! An entry keeps the item's name, its creator, its inventory item id and
//! where it was left: never an asset id.
//!
//! Reading never fails: an entry that cannot be read is left out, the
//! others stay.

use crate::world::inventory::actions as rules;
use aurora_net::inventory::InvItem;
use aurora_net::types::ParcelInfo;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

/// At most this many items for an account.
pub const MAX: usize = 500;
const MAX_NAME: usize = 128;
/// An item that comes back carries the date it entered the inventory: this
/// much (seconds) before the rez is allowed, for clocks that disagree.
const CLOCKS: i64 = 120;
/// The item itself back in the inventory within this time (seconds): the
/// region refused the rez.
const REFUSED: i64 = 120;
/// LLAssetType::AT_OBJECT.
const OBJECT: i32 = 6;

/// Every account's items, and the guard's two choices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    #[serde(deserialize_with = "accounts")]
    pub accounts: BTreeMap<Uuid, Vec<Entry>>,
    /// Ask before the only copy goes on land that returns objects.
    #[serde(deserialize_with = "yes")]
    pub warn: bool,
    /// Keep the list.
    #[serde(deserialize_with = "yes")]
    pub remember: bool,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            accounts: BTreeMap::new(),
            warn: true,
            remember: true,
        }
    }
}

/// One no-copy item left in the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The inventory item it was (gone from the inventory since).
    pub item: Uuid,
    pub name: String,
    #[serde(default)]
    pub creator: Uuid,
    #[serde(default)]
    pub region: String,
    /// Where in the region.
    #[serde(default)]
    pub local: [f32; 3],
    /// The same place on the grid, for the map.
    pub place: [f64; 3],
    /// Seconds since the epoch (UTC).
    pub left: i64,
    /// The land returned objects after this many minutes (0: not ours).
    #[serde(default)]
    pub returned_after: u32,
    #[serde(default)]
    pub back: Back,
    /// Items the user said are not this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not: Vec<Uuid>,
}

/// Whether it is back in the inventory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Back {
    /// Still out, as far as this viewer knows.
    #[default]
    No,
    /// This inventory item looks like it.
    Item(Uuid),
    /// The user ticked it off.
    Said,
}

fn accounts<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<Uuid, Vec<Entry>>, D::Error> {
    let serde_json::Value::Object(map) = serde_json::Value::deserialize(d)? else {
        return Ok(BTreeMap::new());
    };
    let read = |list: serde_json::Value| -> Vec<Entry> {
        let serde_json::Value::Array(list) = list else {
            return Vec::new();
        };
        list.into_iter()
            .filter_map(|e| serde_json::from_value::<Entry>(e).ok())
            .filter_map(Entry::normalized)
            .take(MAX)
            .collect()
    };
    Ok(map
        .into_iter()
        .filter_map(|(account, list)| Some((account.parse().ok()?, read(list))))
        .collect())
}

fn yes<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_bool().unwrap_or(true))
}

impl Entry {
    fn normalized(mut self) -> Option<Self> {
        let line: String = self.name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        self.name = line.trim().chars().take(MAX_NAME).collect();
        self.region = self.region.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
        let finite = self.place.iter().all(|v| v.is_finite()) && self.local.iter().all(|v| v.is_finite());
        finite.then_some(self)
    }

    pub fn is_out(&self) -> bool {
        self.back == Back::No
    }

    pub fn position(&self) -> glam::DVec3 {
        glam::DVec3::from_array(self.place)
    }
}

/// An object the agent may not copy: rezzing it takes it out of the
/// inventory.
pub fn only_copy(item: &InvItem, agent: Uuid) -> bool {
    item.asset_type == OBJECT && rules::agent_mask(item, agent) & rules::COPY == 0
}

/// The minutes after which `parcel` returns an object of `agent` rezzed
/// under `group`. None when it keeps it: auto-return is off, the land is
/// the agent's, or the object is set to the land's group.
pub fn returned_after(parcel: &ParcelInfo, agent: Uuid, group: Uuid) -> Option<u32> {
    let minutes = u32::try_from(parcel.other_clean_time).ok().filter(|m| *m > 0)?;
    let ours = parcel.owner_id == agent || (!group.is_nil() && parcel.group_id == group);
    (!ours).then_some(minutes)
}

impl Store {
    /// The items of `account`, the last one left first.
    pub fn list(&self, account: Uuid) -> &[Entry] {
        self.accounts.get(&account).map_or(&[], Vec::as_slice)
    }

    /// An item was just rezzed. A full list loses the oldest that is back,
    /// else the oldest.
    pub fn left(&mut self, account: Uuid, entry: Entry) {
        let Some(entry) = entry.normalized() else {
            return;
        };
        let list = self.accounts.entry(account).or_default();
        // taken back, then rezzed again: one line, the new one
        list.retain(|e| e.item != entry.item && e.back != Back::Item(entry.item));
        if list.len() >= MAX {
            let oldest = list.iter().rposition(|e| !e.is_out()).unwrap_or(list.len() - 1);
            list.remove(oldest);
        }
        list.insert(0, entry);
    }

    /// Something to look for in the inventory?
    pub fn any_out(&self, account: Uuid) -> bool {
        self.list(account).iter().any(Entry::is_out)
    }

    /// The inventory changed: marks what came back, and forgets a rez the
    /// region refused. True when the list changed.
    pub fn look<'a>(&mut self, account: Uuid, items: impl Iterator<Item = &'a InvItem>, now: i64) -> bool {
        let Some(list) = self.accounts.get_mut(&account) else {
            return false;
        };
        // Index the outstanding entries once. Even a large inventory needs
        // just one pass, without comparing each item with the whole history.
        let mut recent = HashSet::new();
        let mut used = HashSet::new();
        let mut wanted = HashSet::new();
        let mut since = i64::MAX;
        for entry in list.iter() {
            match entry.back {
                Back::No => {
                    if now.saturating_sub(entry.left) < REFUSED {
                        recent.insert(entry.item);
                    }
                    wanted.insert((entry.creator, entry.name.as_str()));
                    since = since.min(entry.left.saturating_sub(CLOCKS));
                }
                Back::Item(id) => {
                    used.insert(id);
                }
                Back::Said => {}
            }
        }
        if wanted.is_empty() {
            return false;
        }
        let mut refused = HashSet::new();
        let mut candidates: HashMap<_, Vec<&InvItem>> = HashMap::new();
        for item in items {
            if recent.contains(&item.id) {
                refused.insert(item.id);
            } else if item.created_at >= since && only_copy(item, account) {
                let key = (item.creator, item.name.as_str());
                if wanted.contains(&key) {
                    candidates.entry(key).or_default().push(item);
                }
            }
        }
        for group in candidates.values_mut() {
            group.sort_unstable_by_key(|item| (item.created_at, item.id));
        }
        let before = list.len();
        list.retain(|e| !refused.contains(&e.item));
        let mut changed = list.len() != before;
        // Several of the same thing: the first left is the first back.
        for entry in list.iter_mut().rev().filter(|e| e.is_out()) {
            let Some(group) = candidates.get(&(entry.creator, entry.name.as_str())) else {
                continue;
            };
            let first = group.partition_point(|item| item.created_at < entry.left.saturating_sub(CLOCKS));
            let found = group[first..]
                .iter()
                .find(|item| item.id != entry.item && !used.contains(&item.id) && !entry.not.contains(&item.id));
            if let Some(item) = found {
                used.insert(item.id);
                entry.back = Back::Item(item.id);
                changed = true;
            }
        }
        changed
    }

    /// The user's own tick: back, or still out (then the item found is not
    /// this one).
    pub fn tick(&mut self, account: Uuid, item: Uuid, back: bool) -> bool {
        let Some(entry) = self.accounts.get_mut(&account).and_then(|l| l.iter_mut().find(|e| e.item == item)) else {
            return false;
        };
        if back {
            entry.back = Back::Said;
        } else {
            if let Back::Item(found) = entry.back {
                entry.not.push(found);
            }
            entry.back = Back::No;
        }
        true
    }

    /// Takes one line off the list; it changes nothing in the world.
    pub fn forget(&mut self, account: Uuid, item: Uuid) -> bool {
        self.keep(account, |e| e.item != item)
    }

    /// Takes off the list what is back.
    pub fn forget_back(&mut self, account: Uuid) -> bool {
        self.keep(account, Entry::is_out)
    }

    fn keep(&mut self, account: Uuid, keep: impl Fn(&Entry) -> bool) -> bool {
        let Some(list) = self.accounts.get_mut(&account) else {
            return false;
        };
        let before = list.len();
        list.retain(keep);
        let changed = list.len() != before;
        if list.is_empty() {
            self.accounts.remove(&account);
        }
        changed
    }
}
