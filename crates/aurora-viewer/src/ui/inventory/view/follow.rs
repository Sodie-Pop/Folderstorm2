//! Folderstorm: the sorted inventory follows more changes by the records
//! they touch, instead of sorting everything again.
//!
//! - The sorts by type, rights, creator, worn and count (`Sort::column`)
//!   read more than an entry's own record: a link shows what its original
//!   is, a folder counts what it holds. Those entries are looked for here
//!   and follow like the others (`ViewCache::update`).
//! - The creators' names arrive one by one and the worn items change with
//!   each attachment: only the entries whose place changes move.
//! - A search reads every entry again when one changed: 30 to 60 ms with
//!   100,000 items, at every frame while the folders load. The results then
//!   stay for up to `RESULTS_AGAIN`; anything the user changes in the
//!   search still shows at once.
//! - The selectors' order (`picker_order`) keeps its view from one change
//!   to the next. It was made from nothing at each change of the
//!   inventory: 0.1 s with 100,000 items, several times a second while the
//!   folders load.
//!
//! A child module of `view`, so that it reaches the cache's private fields
//! without widening them.

use super::*;
use crate::world::inventory::FetchState;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The entries past which a search is felt in a frame.
const RESULTS_LONG: usize = 10_000;

/// How long the results of a long inventory stay while it loads.
const RESULTS_AGAIN: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct Follow {
    /// Whose rights the entries were sorted by (`rights_rank`).
    pub owner: Uuid,
    /// The results are older than the entries (`results_wait`).
    pub behind: bool,
    last: Option<Search>,
}

/// The search the results come from: what for, over which order, and when.
struct Search {
    query: Query,
    basis: Option<(Uuid, Uuid, Sort, &'static str, u64)>,
    at: Instant,
}

/// Whether folders are still arriving.
fn loading(inv: &Inventory) -> bool {
    !inv.queue.is_empty() || inv.folders.values().any(|f| f.state == FetchState::Fetching)
}

impl ViewCache {
    /// Whether the results stay for now, though entries changed since: the
    /// same search over a long inventory that is loading, a moment ago, and
    /// all it lists still there.
    pub(super) fn results_wait(&mut self, inv: &Inventory, query: &Query) -> bool {
        self.follow.behind = self.entries.len() > RESULTS_LONG
            && self
                .follow
                .last
                .as_ref()
                .is_some_and(|last| last.at.elapsed() < RESULTS_AGAIN && last.basis == self.basis && last.query == *query)
            && loading(inv)
            && self.result_children.keys().all(|id| inv.folders.contains_key(id))
            && self.results.par_iter().all(|id| self.entries.contains_key(id));
        self.follow.behind
    }

    /// The results are those of `query` over the entries as they are.
    pub(super) fn searched(&mut self, query: &Query) {
        self.follow.behind = false;
        self.follow.last = (self.entries.len() > RESULTS_LONG).then(|| Search {
            query: query.clone(),
            basis: self.basis,
            at: Instant::now(),
        });
    }

    /// As if the results had been searched `ago` earlier.
    #[cfg(test)]
    pub(super) fn search_ago(&mut self, ago: Duration) {
        if let Some(last) = &mut self.follow.last {
            last.at -= ago;
        }
    }

    /// The next search does not wait (`results_wait`).
    pub(super) fn search_now(&mut self) {
        self.follow.last = None;
    }

    /// Adds to the records that changed (`items`, and the folders `added`,
    /// `removed` and `renamed`) those the sorted column reads through them:
    /// the links to them, by whatever number of links, and the folders that
    /// count otherwise. False when everything must be sorted again.
    pub(super) fn follow_column(
        &self,
        inv: &Inventory,
        sort: Sort,
        items: &mut IdSet,
        renamed: &mut Vec<Uuid>,
        added: &[Uuid],
        removed: &[Uuid],
    ) -> bool {
        match sort.column {
            None | Some(SortColumn::Description) => true,
            Some(SortColumn::Count) => {
                let named: IdSet = renamed.iter().copied().collect();
                let mut entry = Key::default().0;
                for id in inv.folders.keys().filter(|id| !named.contains(*id)) {
                    // (a new folder has no entry yet: it is in `added`)
                    let Some(old) = self.entries.get(id) else { continue };
                    entry.id = *id;
                    entry.folder = true;
                    self.sort_key(inv, SortColumn::Count, &mut entry);
                    if entry.rank != old.rank {
                        renamed.push(*id);
                    }
                }
                renamed.len() <= UPDATE_MAX
            }
            Some(SortColumn::Rights) if self.follow.owner != inv.owner => false,
            Some(SortColumn::Kind | SortColumn::Rights | SortColumn::Creator | SortColumn::Worn) => {
                let mut reached: IdSet = items.iter().chain(added).chain(removed).copied().collect();
                if reached.is_empty() {
                    return true;
                }
                let links: Vec<(Uuid, Uuid)> = inv
                    .items
                    .par_iter()
                    .filter(|(_, it)| matches!(it.asset_type, 24 | 25))
                    .map(|(id, it)| (*id, it.asset_id))
                    .collect();
                // a link to a link: one more turn each, until none is new
                loop {
                    let new: Vec<Uuid> = links
                        .iter()
                        .filter(|(id, target)| reached.contains(target) && !reached.contains(id))
                        .map(|(id, _)| *id)
                        .collect();
                    if new.is_empty() {
                        return true;
                    }
                    if items.len() + new.len() > UPDATE_MAX {
                        return false;
                    }
                    items.extend(new.iter().copied());
                    reached.extend(new);
                }
            }
        }
    }

    /// When only the creators' names or the worn items changed since the
    /// entries were sorted, moves those whose place depends on them; the
    /// view is then in the order of `basis`. Nothing is done otherwise.
    pub(super) fn follow_context(&mut self, inv: &Inventory, sort: Sort, basis: (Uuid, Uuid, Sort, &'static str, u64)) {
        let (Some(old), Some(column)) = (self.basis, sort.column) else {
            return;
        };
        if old == basis || (old.0, old.1, old.2, old.3) != (basis.0, basis.1, basis.2, basis.3) {
            return;
        }
        let this = &*self;
        let moved: Vec<(Uuid, String, u32)> = this
            .entries
            .par_iter()
            .map_init(Key::default, |key, (id, old)| {
                let new = &mut key.0;
                (new.id, new.folder) = (*id, old.folder);
                if column == SortColumn::Description {
                    new.desc.clone_from(&old.desc);
                }
                this.sort_key(inv, column, new);
                (new.key != old.key || new.rank != old.rank).then(|| (*id, new.key.clone(), new.rank))
            })
            .flatten()
            .collect();
        if moved.len() > UPDATE_MAX {
            return;
        }
        let ids: Vec<Uuid> = moved.iter().map(|(id, ..)| *id).collect();
        self.unlist(&ids, sort);
        for (id, key, rank) in moved {
            if let Some(entry) = self.entries.get_mut(&id) {
                (entry.key, entry.rank) = (key, rank);
            }
        }
        self.list(&ids, sort);
        self.library_last(inv);
        self.query = None;
        self.basis = Some(basis);
    }
}

/// An entry to work a key out in (`ViewCache::sort_key`).
struct Key(Entry);

impl Default for Key {
    fn default() -> Self {
        Self(Entry {
            id: Uuid::nil(),
            parent: Uuid::nil(),
            name: String::new(),
            desc: String::new(),
            date: 0,
            group: 0,
            folder: false,
            trash: false,
            outfit: false,
            library: false,
            key: String::new(),
            rank: 0,
        })
    }
}

/// The view the selectors' order is read from, and when it last was (the
/// interface's clock).
#[derive(Clone)]
struct PickerView {
    view: Arc<Mutex<ViewCache>>,
    used: f64,
}

/// A selector's view unused for this long is let go: it holds every
/// item's name.
const PICKER_REST: f64 = 60.0;

fn picker_view_id() -> egui::Id {
    egui::Id::unique("folderstorm_picker_view")
}

/// The selectors' view, kept from one order to the next.
pub(super) fn picker_view(ctx: &egui::Context) -> Arc<Mutex<ViewCache>> {
    let used = ctx.input(|i| i.time);
    ctx.data_mut(|data| {
        let kept = data.get_temp_mut_or_insert_with(picker_view_id(), || PickerView {
            view: Arc::default(),
            used,
        });
        kept.used = used;
        kept.view.clone()
    })
}

/// Once a frame: lets the selectors' view go when none has asked for it
/// lately.
pub(super) fn rest_picker_view(ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|data| {
        if data
            .get_temp::<PickerView>(picker_view_id())
            .is_some_and(|kept| now - kept.used > PICKER_REST)
        {
            data.remove::<PickerView>(picker_view_id());
        }
    });
}

/// The rank of every entry of `view`, the user's items before the
/// Library's. (The Library's start past all the others: only the order of
/// the ranks counts.)
pub(super) fn picker_ranks(view: &ViewCache) -> IdMap<usize> {
    let after = view.order.len();
    let mut ranks = IdMap::default();
    ranks.reserve(after);
    ranks.par_extend(view.order.par_iter().enumerate().filter_map(|(at, id)| {
        let entry = view.entries.get(id)?;
        Some((*id, if entry.library { after + at } else { at }))
    }));
    ranks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selectors_view_goes_once_unused() {
        let ctx = egui::Context::default();
        let frame = |time: f64| {
            let raw = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            crate::ui::login::test_output(ctx.run_ui(raw, |ui| rest_picker_view(ui.ctx())));
        };
        let there = || ctx.data(|data| data.get_temp::<PickerView>(picker_view_id())).is_some();
        frame(10.0);
        let view = picker_view(&ctx);
        assert!(Arc::ptr_eq(&view, &picker_view(&ctx)), "kept from one order to the next");
        frame(10.0 + PICKER_REST / 2.0);
        assert!(there());
        picker_view(&ctx);
        frame(20.0 + PICKER_REST);
        assert!(there(), "used since");
        frame(20.0 + PICKER_REST * 2.0);
        assert!(!there());
    }
}
