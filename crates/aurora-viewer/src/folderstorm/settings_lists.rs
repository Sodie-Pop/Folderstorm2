//! Folderstorm: the inventory's settings items (skies, waters, days) as the
//! pickers and the environment editors list them, read once for all of
//! them and kept (`kept.rs`). Each went through the whole inventory at
//! every frame it was open.

use super::kept::kept;
use crate::ui::environment::{ListRanks, list_ranks, lists_by_name};
use crate::ui::inventory::view::picker_sort;
use crate::world::env_select::{SettingsCatalog, SettingsKind, scan_step};
use crate::world::inventory::Inventory;
use std::sync::{Arc, OnceLock};
use uuid::Uuid;

/// The seconds between two readings while the inventory loads, as the
/// environment window's lists (`EnvironmentUi::refresh`).
const AGAIN: f64 = 1.0;

/// The seconds between two looks for folders to load while the inventory
/// does not change.
const SCAN_AGAIN: f64 = 0.25;

/// The lists, in the order of the inventory's selectors.
pub struct SettingsLists {
    pub ranks: Arc<ListRanks>,
    pub catalog: SettingsCatalog,
    /// Each kind's items, read when an editor first asks for them.
    items: [OnceLock<Vec<(Uuid, String)>>; 3],
}

impl SettingsLists {
    /// The items of `kind` an editor can load (`SettingsCatalog::items_of`).
    pub fn items(&self, inv: &Inventory, kind: SettingsKind) -> &[(Uuid, String)] {
        let at = match kind {
            SettingsKind::Sky => 0,
            SettingsKind::Water => 1,
            SettingsKind::Day => 2,
        };
        self.items[at].get_or_init(|| SettingsCatalog::items_of(inv, kind, |id| self.ranks.rank(id)))
    }
}

pub fn settings_lists(ctx: &egui::Context, inv: &Inventory) -> Arc<SettingsLists> {
    let key = (
        inv.root,
        inv.lib_root,
        picker_sort(ctx),
        aurora_i18n::language(),
        lists_by_name(ctx),
    );
    kept(ctx, "settings_lists", key, inv.generation, AGAIN, || {
        let ranks = list_ranks(ctx, inv);
        SettingsLists {
            catalog: SettingsCatalog::build(inv, |id| ranks.rank(id)),
            ranks,
            items: Default::default(),
        }
    })
}

#[derive(Clone, Copy)]
struct Scan {
    root: Uuid,
    generation: u64,
    at: f64,
    left: usize,
}

/// `scan_step`, at each change of the inventory: asks for the next folders
/// to load, and says how many are left. A folder read, or asked for, is
/// such a change, so the loading keeps its pace.
pub fn scan(ctx: &egui::Context, inv: &mut Inventory) -> usize {
    let id = egui::Id::unique("folderstorm_settings_scan");
    let now = ctx.input(|i| i.time);
    if let Some(last) = ctx.data(|data| data.get_temp::<Scan>(id))
        && last.root == inv.root
        && last.generation == inv.generation
        && (0.0..SCAN_AGAIN).contains(&(now - last.at))
    {
        return last.left;
    }
    // (the change its own requests make is not looked at again)
    let left = scan_step(inv);
    let scan = Scan {
        root: inv.root,
        generation: inv.generation,
        at: now,
        left,
    };
    ctx.data_mut(|data| data.insert_temp(id, scan));
    left
}

#[cfg(test)]
mod tests {
    use super::super::kept::tests::at;
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::{InvFolder, InvItem};

    fn folder(inv: &mut Inventory, n: u128, state: FetchState) {
        let id = Uuid::from_u128(n);
        let info = InvFolder {
            id,
            parent: inv.root,
            type_default: -1,
            name: format!("folder {n}"),
            ..Default::default()
        };
        let folder = Folder {
            info,
            children: vec![],
            items: vec![],
            state,
            library: false,
        };
        inv.folders.insert(id, folder);
        inv.generation += 1;
    }

    fn sky(n: u128, name: &str) -> InvItem {
        InvItem {
            id: Uuid::from_u128(n),
            parent: Uuid::from_u128(2),
            name: name.into(),
            asset_type: 56,
            inv_type: 25,
            asset_id: Uuid::from_u128(n + 1000),
            ..Default::default()
        }
    }

    #[test]
    fn the_settings_lists_are_those_read_at_once() {
        let ctx = egui::Context::default();
        let mut inv = Inventory {
            root: Uuid::from_u128(1),
            ..Default::default()
        };
        folder(&mut inv, 2, FetchState::Fetched);
        inv.add_items(vec![sky(10, "Dawn"), sky(11, "Dusk")]);
        inv.generation += 1;
        at(&ctx, 5.0);
        let lists = settings_lists(&ctx, &inv);
        let ranks = list_ranks(&ctx, &inv);
        let rank = |id: Uuid| ranks.rank(id);
        assert_eq!(lists.catalog.sky, SettingsCatalog::build(&inv, rank).sky);
        assert_eq!(
            lists.items(&inv, SettingsKind::Sky),
            SettingsCatalog::items_of(&inv, SettingsKind::Sky, rank)
        );
        assert_eq!(lists.items(&inv, SettingsKind::Sky).len(), 2);
        assert!(lists.items(&inv, SettingsKind::Day).is_empty());
        // one more: shown within the second
        inv.add_items(vec![sky(12, "Noon")]);
        inv.generation += 1;
        assert_eq!(settings_lists(&ctx, &inv).items(&inv, SettingsKind::Sky).len(), 2);
        at(&ctx, 5.0 + AGAIN * 1.1);
        assert_eq!(settings_lists(&ctx, &inv).items(&inv, SettingsKind::Sky).len(), 3);
        assert_eq!(settings_lists(&ctx, &inv).catalog.sky.len(), 3);
    }

    #[test]
    fn the_scan_asks_for_the_next_folders_as_soon_as_some_are_read() {
        let ctx = egui::Context::default();
        let mut inv = Inventory {
            root: Uuid::from_u128(1),
            ..Default::default()
        };
        for n in 2..300 {
            folder(&mut inv, n, FetchState::Unknown);
        }
        // the same steps as scanning at each frame, on a clock that stands
        // still (nothing but the changes counts)
        let mut each = inv.folders.clone();
        at(&ctx, 5.0);
        for _ in 0..200 {
            let left = scan(&ctx, &mut inv);
            let asked: Vec<Uuid> = inv.queue.drain(..).map(|(id, _)| id).collect();
            for id in &asked {
                assert!(each.remove(id).is_some(), "asked for once");
            }
            // (a frame with no reply asks for nothing more than each frame did)
            if asked.is_empty() && left == 0 {
                break;
            }
            for id in asked {
                inv.folders.get_mut(&id).expect("folder").state = FetchState::Fetched;
                inv.generation += 1;
            }
        }
        assert!(each.is_empty(), "{} folders never asked for", each.len());
        assert_eq!(scan(&ctx, &mut inv), 0);
    }
}
