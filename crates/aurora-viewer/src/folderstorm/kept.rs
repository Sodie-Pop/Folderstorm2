//! Folderstorm: what a window reads from the inventory, kept from one frame
//! to the next.
//!
//! Lists that go through the whole inventory are read again when it changes
//! (`Inventory::generation`). While it loads it changes at almost every
//! frame, so they were read at every frame after all; some were read at
//! every frame anyway. [`kept`] reads a list again at once when what is
//! asked for changes (the words, the sort, the account), and at most every
//! so often when the inventory alone does: the first change after a quiet
//! moment still shows at once.

use std::sync::Arc;

/// The seconds between two readings of a list for the inventory's changes
/// alone.
pub const AGAIN: f64 = 0.5;

struct Kept<K, V> {
    key: K,
    generation: u64,
    /// The interface's clock at the last reading.
    at: f64,
    value: Arc<V>,
}

/// The value of `read` kept under `name` (one per use), read again when
/// `key` changes, or when `generation` does and the last reading is `again`
/// seconds old.
pub fn kept<K, V>(ctx: &egui::Context, name: &'static str, key: K, generation: u64, again: f64, read: impl FnOnce() -> V) -> Arc<V>
where
    K: PartialEq + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    let id = egui::Id::unique("folderstorm_kept").with(name);
    let now = ctx.input(|i| i.time);
    if let Some(kept) = ctx.data(|data| data.get_temp::<Arc<Kept<K, V>>>(id))
        && kept.key == key
        && (kept.generation == generation || (0.0..again).contains(&(now - kept.at)))
    {
        return kept.value.clone();
    }
    // (outside of `data`: `read` may use the context)
    let value = Arc::new(read());
    let new = Kept {
        key,
        generation,
        at: now,
        value: value.clone(),
    };
    ctx.data_mut(|data| data.insert_temp(id, Arc::new(new)));
    value
}

/// The generation a list that goes through the inventory is to be at: it
/// follows `generation` at once after a quiet moment, and every [`AGAIN`]
/// seconds while the inventory loads. For the lists that keep their own
/// rows by generation. What an item may do is still asked of the inventory
/// itself when it is used.
pub fn list_generation(ctx: &egui::Context, generation: u64) -> u64 {
    let id = egui::Id::unique("folderstorm_list_generation");
    let now = ctx.input(|i| i.time);
    if let Some((shown, at)) = ctx.data(|data| data.get_temp::<(u64, f64)>(id))
        && (shown == generation || (0.0..AGAIN).contains(&(now - at)))
    {
        return shown;
    }
    ctx.data_mut(|data| data.insert_temp(id, (generation, now)));
    generation
}

/// Whether the lists are to follow the inventory's `generation` now
/// ([`list_generation`]).
pub fn lists_due(ctx: &egui::Context, generation: u64) -> bool {
    list_generation(ctx, generation) == generation
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Moves the interface's clock.
    pub fn at(ctx: &egui::Context, time: f64) {
        let raw = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw, |_| {});
        output.textures_delta.clear();
    }

    #[test]
    fn a_kept_list_is_read_again_when_it_has_to_be() {
        let ctx = egui::Context::default();
        let reads = std::cell::Cell::new(0);
        let list = |key: &str, generation: u64| {
            *kept(&ctx, "test", key.to_owned(), generation, AGAIN, || {
                reads.set(reads.get() + 1);
                reads.get()
            })
        };
        at(&ctx, 10.0);
        assert_eq!(list("a", 1), 1);
        assert_eq!(list("a", 1), 1, "nothing changed");
        assert_eq!(list("b", 1), 2, "other words: at once");
        assert_eq!(list("b", 2), 2, "the inventory loads: not at every frame");
        at(&ctx, 10.0 + AGAIN / 2.0);
        assert_eq!(list("b", 3), 2);
        at(&ctx, 10.0 + AGAIN * 1.5);
        assert_eq!(list("b", 3), 3);
        at(&ctx, 60.0);
        assert_eq!(list("b", 3), 3, "nothing changed for long");
        assert_eq!(list("b", 4), 4, "the first change after a quiet moment: at once");
    }

    #[test]
    fn a_kept_generation_follows_the_loading_inventory_now_and_then() {
        let ctx = egui::Context::default();
        at(&ctx, 10.0);
        assert!(lists_due(&ctx, 1));
        assert_eq!(list_generation(&ctx, 2), 1, "it loads: not at every frame");
        assert!(!lists_due(&ctx, 2));
        at(&ctx, 10.0 + AGAIN * 1.5);
        assert_eq!(list_generation(&ctx, 3), 3);
        at(&ctx, 60.0);
        assert!(lists_due(&ctx, 3), "nothing changed");
        assert!(lists_due(&ctx, 4), "the first change after a quiet moment: at once");
    }
}
