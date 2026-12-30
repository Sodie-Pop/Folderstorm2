//! Folderstorm: the sorts by column followed change by change
//! (`view/follow.rs`) are held to a view sorted from nothing.

use super::*;
use std::sync::Arc;

/// The same numbers at every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// The items' creators (99 to 103), those `known` of them named.
fn context(known: u128, turn: u64, worn: &HashSet<Uuid>) -> SortContext {
    let mut creators = HashMap::new();
    for n in 99..104 {
        for owner in [id(99), id(98), Uuid::nil()] {
            // (names change too: a display name read again)
            let name = (n - 99 < known).then(|| format!("Creator {}", (n as u64 * 7 + turn) % 11));
            creators.insert((id(n), owner), name);
        }
    }
    SortContext::new(Arc::new(creators), worn.clone())
}

fn check(warm: &ViewCache, inv: &Inventory, sort: Sort, context: &SortContext, step: usize) {
    let mut cold = ViewCache::default();
    cold.set_context(context.clone());
    cold.prepare(inv, sort);
    for id in &cold.order {
        let (a, b) = (&warm.entries[id], &cold.entries[id]);
        assert_eq!((&a.key, a.rank), (&b.key, b.rank), "key of {id} after step {step} ({sort:?})");
    }
    assert_eq!(warm.order, cold.order, "order after step {step} ({sort:?})");
    let lists = |cache: &ViewCache| -> std::collections::BTreeMap<Uuid, Vec<Uuid>> {
        let filled = cache.children.iter().filter(|(_, list)| !list.is_empty());
        filled.map(|(parent, list)| (*parent, list.clone())).collect()
    };
    assert_eq!(lists(warm), lists(&cold), "lists after step {step} ({sort:?})");
}

#[test]
fn column_sorts_followed_match_a_view_built_again() {
    let columns = [
        SortColumn::Kind,
        SortColumn::Rights,
        SortColumn::Creator,
        SortColumn::Worn,
        SortColumn::Count,
        SortColumn::Description,
    ];
    for (column, descending) in columns.into_iter().flat_map(|c| [(c, false), (c, true)]) {
        let sort = Sort {
            column: Some(column),
            descending,
            system_first: !descending,
            ..Sort::default()
        };
        let (mut inv, _) = fixture();
        inv.owner = id(99);
        for n in 20..32 {
            let parent = if n < 24 { inv.root } else { id(20 + (n % 4)) };
            folder(&mut inv, n, parent, -1, &format!("folder {}", n % 5));
        }
        let mut dice = Dice(0x2545_f491);
        let any = |dice: &mut Dice, n: u128| {
            let mut it = item(n, id(20 + n % 12), &format!("item {}", n % 23), dice.below(1000) as i64);
            it.creator = id(99 + n % 5);
            it.asset_type = [0, 5, 6, 7, 10][dice.below(5) as usize];
            it
        };
        inv.add_items((100..260).map(|n| any(&mut dice, n)).collect());
        // links to items, to links, and to nothing yet
        let link = |n: u128, target: u128| {
            let mut it = item(n, id(20 + n % 12), &format!("link {}", n % 9), 5);
            it.asset_type = if n.is_multiple_of(17) { 25 } else { 24 };
            it.asset_id = id(target);
            it
        };
        inv.add_items((300..420).map(|n| link(n, 100 + (n * 7) % 340)).collect());
        inv.generation += 1;
        let (mut known, mut worn) = (2, HashSet::new());
        let mut now = context(known, 0, &worn);
        let mut warm = ViewCache::default();
        warm.set_context(now.clone());
        warm.prepare(&inv, sort);
        for step in 0..160 {
            let target = id(100 + u128::from(dice.below(340)));
            match dice.below(11) {
                // an original goes, or comes back: its links break and mend
                0 => inv.remove(&[target]),
                1 => {
                    let n = 100 + u128::from(dice.below(200));
                    let it = any(&mut dice, n);
                    inv.add_items(vec![it]);
                }
                // its rights, its type or its creator change
                2 => {
                    if let Some(it) = inv.items.get_mut(&target) {
                        it.owner_mask = [0, rules::COPY, rules::COPY | rules::MODIFY][dice.below(3) as usize];
                    }
                }
                3 => {
                    if let Some(it) = inv.items.get_mut(&target)
                        && !matches!(it.asset_type, 24 | 25)
                    {
                        it.asset_type = [0, 5, 6, 7, 10][dice.below(5) as usize];
                        it.creator = id(99 + u128::from(dice.below(5)));
                    }
                }
                // a link points elsewhere
                4 => {
                    if let Some(it) = inv.items.get_mut(&target)
                        && matches!(it.asset_type, 24 | 25)
                    {
                        it.asset_id = id(100 + u128::from(dice.below(340)));
                    }
                }
                // a folder is read, or read again
                5 => {
                    if let Some(f) = inv.folders.get_mut(&id(20 + u128::from(dice.below(12)))) {
                        f.state = if dice.below(2) == 0 {
                            FetchState::Fetched
                        } else {
                            FetchState::Fetching
                        };
                        f.items.truncate(dice.below(12) as usize);
                        if dice.below(2) == 0 {
                            f.info.name = format!("folder {}", dice.below(7));
                        }
                    }
                }
                // what the avatar wears, the creators' names
                6 | 7 => {
                    if !worn.remove(&target) {
                        worn.insert(target);
                    }
                    now = context(known, 0, &worn);
                }
                8 => {
                    known = (known + 1) % 6;
                    now = context(known, dice.below(4), &worn);
                }
                // whose inventory it is
                9 if dice.below(4) == 0 => inv.owner = id(98 + u128::from(dice.below(2))),
                _ => {}
            }
            // (several of these steps at a time, as a frame may see them)
            if dice.below(3) == 0 {
                continue;
            }
            inv.generation += 1;
            warm.set_context(now.clone());
            warm.prepare(&inv, sort);
            check(&warm, &inv, sort, &now, step);
        }
    }
}

/// The names or the worn items alone changed: no record did.
#[test]
fn new_names_and_worn_items_move_their_entries_only() {
    let (mut inv, _) = fixture();
    let root = inv.root;
    folder(&mut inv, 20, root, -1, "things");
    inv.add_items(
        (100..200)
            .map(|n| {
                let mut it = item(n, id(20), &format!("item {n}"), 5);
                it.creator = id(99 + n % 5);
                it
            })
            .collect(),
    );
    for column in [SortColumn::Creator, SortColumn::Worn] {
        let sort = Sort {
            column: Some(column),
            ..Sort::default()
        };
        let mut warm = ViewCache::default();
        for (step, (known, worn)) in [(0, vec![]), (1, vec![140]), (4, vec![140, 150]), (5, vec![150])]
            .into_iter()
            .enumerate()
        {
            let now = context(known, 0, &worn.into_iter().map(id).collect());
            warm.set_context(now.clone());
            let built = warm.built();
            warm.prepare(&inv, sort);
            assert_ne!(built, warm.built(), "the lists are shown again");
            check(&warm, &inv, sort, &now, step);
        }
    }
}

/// The selectors' order, asked for at each change, is the one a new
/// selector would get.
#[test]
fn the_selectors_order_follows_the_inventory() {
    let ctx = egui::Context::default();
    let (mut inv, _) = fixture();
    for n in 20..26 {
        let parent = inv.root;
        folder(&mut inv, n, parent, -1, &format!("folder {}", n % 4));
    }
    let mut dice = Dice(0x9e37_79b9);
    for step in 0..80_u128 {
        match dice.below(4) {
            0 => inv.remove(&[id(100 + u128::from(dice.below(60)))]),
            1 => set_picker_sort(
                &ctx,
                Sort {
                    by_date: dice.below(2) == 0,
                    ..Sort::default()
                },
            ),
            _ => {
                let n = 100 + u128::from(dice.below(60));
                let parent = if dice.below(4) == 0 { inv.lib_root } else { id(20 + n % 6) };
                inv.add_items(vec![item(n, parent, &format!("item {}", dice.below(30)), step as i64)]);
            }
        }
        inv.generation += 1;
        let (warm, cold) = (picker_order(&ctx, &inv), {
            let new = egui::Context::default();
            set_picker_sort(&new, picker_sort(&ctx));
            picker_order(&new, &inv)
        });
        let sorted = |order: &PickerOrder| {
            let mut ids: Vec<Uuid> = inv.items.keys().chain(inv.folders.keys()).copied().collect();
            assert!(ids.iter().all(|id| order.rank(*id) != usize::MAX));
            ids.sort_by_key(|id| order.rank(*id));
            ids
        };
        assert_eq!(sorted(&warm), sorted(&cold), "after step {step}");
        for folder in inv.folders.keys() {
            assert_eq!(warm.children(*folder), cold.children(*folder), "{folder} after step {step}");
        }
    }
}

/// While a long inventory loads, the results of a search stay a moment;
/// what the user asks for never waits.
#[test]
fn results_wait_while_a_long_inventory_loads() {
    let (mut inv, _) = fixture();
    inv.add_items((1000..12_000).map(|n| item(n, id(2), &format!("thing {n}"), 5)).collect());
    let root = inv.root;
    folder(&mut inv, 50, root, -1, "arriving");
    let state = |inv: &mut Inventory, state: FetchState| {
        inv.folders.get_mut(&id(50)).expect("the folder").state = state;
        inv.generation += 1;
    };
    let prefs = InventoryPreferences::default();
    let results = |view: &mut ViewCache, inv: &Inventory, text: &str, prefs: &InventoryPreferences| {
        view.search(
            inv,
            inv.root,
            text,
            prefs,
            &Filters::default(),
            0,
            None,
            &Facts::default(),
            id(99),
            1000,
        );
        let mut found = view.results.clone();
        found.sort();
        found
    };
    let mut arrivals = 20_000..;
    let mut arrive = |inv: &mut Inventory| {
        let n = arrivals.next().expect("a number");
        inv.add_items(vec![item(n, id(50), &format!("zqx {n}"), 5)]);
        inv.generation += 1;
        id(n)
    };
    let mut view = ViewCache::default();
    state(&mut inv, FetchState::Fetching);
    let first = arrive(&mut inv);
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first]);
    // more arrive: a moment later only
    let second = arrive(&mut inv);
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first]);
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first], "asked again");
    let words = format!("zqx {}", second.as_u128());
    assert_eq!(results(&mut view, &inv, &words, &prefs), [second], "other words: at once");
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first, second]);
    // the other order at once too, with what came since
    let third = arrive(&mut inv);
    let mut down = prefs.clone();
    down.sort_for_mut(0).descending ^= true;
    assert_eq!(results(&mut view, &inv, "zqx", &down), [first, second, third]);
    // what is gone goes at once
    inv.remove(&[second]);
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first, third]);
    // the moment is over
    let fourth = arrive(&mut inv);
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first, third]);
    view.search_ago(std::time::Duration::from_secs(1));
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first, third, fourth]);
    // the last folder is there: at once
    let fifth = arrive(&mut inv);
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first, third, fourth]);
    state(&mut inv, FetchState::Fetched);
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first, third, fourth, fifth]);
    let sixth = arrive(&mut inv);
    assert_eq!(results(&mut view, &inv, "zqx", &prefs), [first, third, fourth, fifth, sixth]);
}
