//! Folderstorm: the guard for no-copy items in the app (the rules are in
//! `crate::folderstorm::left_in_world`). A drop of the only copy of an item
//! waits here while the land under it is asked for, then while the question
//! is open; once it goes, it is written in the list.

use super::inventory_drag::InventoryDrop;
use super::*;
use crate::folderstorm::left_in_world::{
    self as left,
    store::{self, Back, Entry},
};
use aurora_net::build::BuildCmd;
use aurora_net::inventory::rez::RezInventory;
use uuid::Uuid;

/// Ask about an unknown return policy after this long.
const LAND_WAIT: Duration = Duration::from_secs(2);
/// The inventory is looked at this often at most.
const LOOK_EVERY: Duration = Duration::from_secs(3);

/// The guard's state between frames (`InventoryDrag::guard`).
#[derive(Default)]
pub(super) struct Guard {
    held: std::collections::VecDeque<Held>,
    /// The inventory generation last looked at, and when.
    looked: Option<(u64, Instant)>,
    seeded: bool,
}

/// A question, including its checkbox, belongs to one drop only.
struct Held {
    drop: InventoryDrop,
    rez: Box<RezInventory>,
    since: Instant,
    question: Option<Land>,
    never: bool,
}

impl Guard {
    /// Keeps a drop `folderstorm_holds_rez` asked to hold.
    pub(super) fn hold(&mut self, drop: InventoryDrop, rez: Box<RezInventory>) {
        self.held.push_back(Held {
            drop,
            rez,
            since: Instant::now(),
            question: None,
            never: false,
        });
    }

    /// Only the drop removed here can proceed. A late parcel reply cannot
    /// dismiss a question already on screen, and a new RLVa lock can still
    /// cancel the rez without changing the user's warning preference.
    pub(super) fn poll(
        &mut self,
        world: &World,
        land: Land,
        now: Instant,
        ask: impl FnOnce(Option<u32>, &mut bool) -> Option<left::Answer>,
    ) -> Option<(InventoryDrop, Land, bool)> {
        let held = self.held.front_mut()?;
        let land = held.question.unwrap_or(land);
        let answer = match land {
            Land::Keeps => left::Answer::Rez,
            Land::Unknown if now.duration_since(held.since) < LAND_WAIT => return None,
            _ => {
                held.question = Some(land);
                let minutes = match land {
                    Land::Returns(minutes) => Some(minutes),
                    _ => None,
                };
                ask(minutes, &mut held.never)?
            }
        };
        let held = self.held.pop_front()?;
        if answer == left::Answer::Keep || !world.rlva_can_rez(None) {
            return None;
        }
        Some((held.drop, land, answer == left::Answer::RezAlways))
    }
}

/// What the land under a drop does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Land {
    /// Not known yet.
    Unknown,
    Keeps,
    /// It returns it after this many minutes.
    Returns(u32),
}

/// The grid's time, as the clock's SLT.
fn grid_now() -> i64 {
    use crate::ui::bars::clock;
    clock::clock_timestamp(crate::settings::ClockZone::Slt, clock::now_unix())
}

impl App {
    /// In `apply_inventory_drop`, before anything is sent. The rez to hold
    /// back (`Guard::hold`) when this is the only copy of an item and the
    /// land has to be asked for, or returns objects; None to go on: the
    /// item is then written in the list.
    pub(super) fn folderstorm_holds_rez(&mut self, command: &BuildCmd, consume: Option<Uuid>) -> Option<Box<RezInventory>> {
        let BuildCmd::RezInventory(rez) = command else {
            return None;
        };
        if consume.is_none() || !store::only_copy(&rez.item, self.world.agent_id) {
            return None;
        }
        let land = self.folderstorm_land_under(rez);
        if self.settings.folderstorm_left_in_world.warn && land != Land::Keeps {
            return Some(rez.clone());
        }
        self.folderstorm_note_rez(rez, land);
        None
    }

    fn folderstorm_land_under(&mut self, rez: &RezInventory) -> Land {
        let (handle, at) = (rez.handle, rez.ray_end);
        let origin = aurora_net::handle_to_origin(handle);
        let seen = self.hover_tips.parcels.at(handle, at, origin).map(|p| p.as_ref());
        if let Some(parcel) = self.world.known_parcel_at(handle, at, seen) {
            return match store::returned_after(parcel, self.world.agent_id, rez.group) {
                Some(minutes) => Land::Returns(minutes),
                None => Land::Keeps,
            };
        }
        if let Some(cmd) = self.hover_tips.parcels.request(handle, at, origin, Instant::now()) {
            self.send(cmd);
        }
        Land::Unknown
    }

    fn folderstorm_note_rez(&mut self, rez: &RezInventory, land: Land) {
        if !self.settings.folderstorm_left_in_world.remember {
            return;
        }
        let (x, y) = aurora_net::handle_to_origin(rez.handle);
        let at = rez.ray_end;
        let entry = Entry {
            item: rez.item.id,
            name: rez.item.name.clone(),
            creator: rez.item.creator,
            region: self.world.regions.get(&rez.handle).map(|r| r.name.clone()).unwrap_or_default(),
            local: at.to_array(),
            place: [f64::from(x) + f64::from(at.x), f64::from(y) + f64::from(at.y), f64::from(at.z)],
            left: grid_now(),
            returned_after: match land {
                Land::Returns(minutes) => minutes,
                _ => 0,
            },
            back: Back::No,
            not: Vec::new(),
        };
        self.settings.folderstorm_left_in_world.left(self.world.agent_id, entry);
        self.settings.save();
    }

    /// In the interface's pass: the question, the window, and what came
    /// back.
    pub(super) fn folderstorm_left_in_world(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        self.folderstorm_left_demo(ctx);
        self.folderstorm_held_rez(ctx, p);
        self.folderstorm_look_for_returns();
        if !left::is_open(ctx) {
            return;
        }
        let inv = &self.world.inventory;
        let folder = |item: Uuid| {
            let folder = inv.folders.get(&inv.items.get(&item)?.parent)?;
            Some(folder.info.name.clone())
        };
        let agent = self.world.agent_id;
        let request = left::show(
            ctx,
            p,
            &left::View {
                store: &self.settings.folderstorm_left_in_world,
                account: agent,
                hidden: self.world.rlva.has("showloc"),
                folder: &folder,
            },
        );
        let store = &mut self.settings.folderstorm_left_in_world;
        let changed = match request {
            None => false,
            Some(left::Request::Teleport(at)) => {
                self.world.map.track_location(at.x, at.y, at.z as f32, true);
                false
            }
            Some(left::Request::Map(at)) => {
                self.show_on_map(at.x, at.y, at.z as f32);
                false
            }
            Some(left::Request::Tick(item, back)) => {
                // (still out: looked for again, without the item it was not)
                self.inventory_drag.guard.looked = None;
                store.tick(agent, item, back)
            }
            Some(left::Request::Forget(item)) => store.forget(agent, item),
            Some(left::Request::ForgetBack) => store.forget_back(agent),
            Some(left::Request::Warn(on)) => {
                store.warn = on;
                true
            }
            Some(left::Request::Remember(on)) => {
                store.remember = on;
                true
            }
        };
        if changed {
            self.settings.save();
        }
    }

    /// The first drop held: it goes, is asked about, or waits for its land.
    fn folderstorm_held_rez(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        let Some(held) = self.inventory_drag.guard.held.front() else {
            return;
        };
        let rez = held.rez.clone();
        // gone from the inventory, or its region left meanwhile: the drop
        // is off, and the item stays where it is
        let still = matches!(self.screen, Screen::World)
            && !self.world.teleporting
            && self.world.regions.contains_key(&rez.handle)
            && self.world.inventory.items.contains_key(&rez.item.id);
        if !still {
            self.inventory_drag.guard.held.pop_front();
            return;
        }
        let land = held.question.unwrap_or_else(|| self.folderstorm_land_under(&rez));
        let guard = &mut self.inventory_drag.guard;
        let accepted = guard.poll(&self.world, land, Instant::now(), |minutes, never| {
            left::ask(ctx, p, rez.item.id, &rez.item.name, minutes, never)
        });
        let Some((drop, land, never)) = accepted else {
            if !guard.held.is_empty() {
                ctx.request_repaint();
            }
            return;
        };
        if never {
            self.settings.folderstorm_left_in_world.warn = false;
            self.settings.save();
        }
        self.folderstorm_note_rez(&rez, land);
        self.queue_inventory_drop(drop);
    }

    /// The inventory changed since the last look: what is back in it?
    fn folderstorm_look_for_returns(&mut self) {
        let agent = self.world.agent_id;
        let store = &mut self.settings.folderstorm_left_in_world;
        if !store.any_out(agent) {
            return;
        }
        let generation = self.world.inventory.generation;
        let looked = &mut self.inventory_drag.guard.looked;
        if looked.is_some_and(|(seen, at)| seen == generation || at.elapsed() < LOOK_EVERY) {
            return;
        }
        *looked = Some((generation, Instant::now()));
        if store.look(agent, self.world.inventory.items.values(), grid_now()) {
            self.settings.save();
        }
    }

    /// `AURORA_DEMO_LEFT_IN_WORLD=1` (docs/TESTING.md): the window with
    /// three items, one of them back; the plaza becomes someone else's land
    /// that returns objects after 10 minutes, to try the question.
    fn folderstorm_left_demo(&mut self, ctx: &egui::Context) {
        if !self.demo || self.inventory_drag.guard.seeded || self.frame_count < 30 {
            return;
        }
        self.inventory_drag.guard.seeded = true;
        if std::env::var("AURORA_DEMO_LEFT_IN_WORLD").is_err() {
            return;
        }
        if let Some(parcel) = self.world.parcel.as_mut() {
            let parcel = Arc::make_mut(parcel);
            parcel.other_clean_time = 10;
            parcel.owner_id = Uuid::from_u128(0xA0_7A55);
            parcel.group_id = Uuid::nil();
            parcel.is_group_owned = false;
        }
        const DAY: i64 = 24 * 3600;
        let entry = |n: u128, name: &str, days: i64, returned_after: u32, back: Back| Entry {
            item: Uuid::from_u128(n),
            name: name.to_owned(),
            creator: Uuid::nil(),
            region: aurora_i18n::tr!("common-aurora-demo").to_owned(),
            local: [140.0, 130.0, 32.0],
            place: [256_140.0, 256_130.0, 32.0],
            left: grid_now() - days * DAY,
            returned_after,
            back,
            not: Vec::new(),
        };
        let list = vec![
            entry(0xF501, "Carved oak four-poster bed (rare, winter gacha #3)", 1, 240, Back::No),
            entry(0xF502, "Fountain", 12, 0, Back::No),
            entry(0xF503, "Market stall", 30, 10, Back::Said),
        ];
        self.settings.folderstorm_left_in_world.accounts.insert(self.world.agent_id, list);
        left::open(ctx);
    }
}
