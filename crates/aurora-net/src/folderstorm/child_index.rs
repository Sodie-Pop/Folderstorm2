//! The children of each cached object, by their parent's local id.
//!
//! `RegionObjectCache::kill` found the children of a removed root by going
//! through the whole cache: 1 to 13 ms for each message (measured, 20,000 to
//! 60,000 objects), on the loop that also reads the circuits' packets.
//!
//! The index holds what `compressed_parent` says of each entry, and must
//! follow every change of the entries: `objcache_tests.rs` compares it
//! with the full search.

use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct ChildIndex(HashMap<u32, Vec<u32>>);

/// The parent of a cached object; None for a root, and for data too short to
/// tell.
fn parent_of(data: &[u8]) -> Option<u32> {
    crate::objects::compressed_parent(data).filter(|parent| *parent != 0)
}

impl ChildIndex {
    pub(crate) fn of<'a>(entries: impl Iterator<Item = (u32, &'a [u8])>) -> Self {
        let mut index = Self::default();
        for (id, data) in entries {
            index.add(id, data);
        }
        index
    }

    /// An entry is written with this data. The one it replaces is removed
    /// first (`remove`).
    pub(crate) fn add(&mut self, id: u32, data: &[u8]) {
        if let Some(parent) = parent_of(data) {
            self.0.entry(parent).or_default().push(id);
        }
    }

    /// The entry with this data goes.
    pub(crate) fn remove(&mut self, id: u32, data: &[u8]) {
        let Some(parent) = parent_of(data) else {
            return;
        };
        if let Some(children) = self.0.get_mut(&parent) {
            if let Some(at) = children.iter().position(|child| *child == id) {
                children.swap_remove(at);
            }
            if children.is_empty() {
                self.0.remove(&parent);
            }
        }
    }

    /// The children of this object, which all go.
    pub(crate) fn take(&mut self, parent: u32) -> Vec<u32> {
        self.0.remove(&parent).unwrap_or_default()
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// Every (parent, child), sorted.
    #[cfg(test)]
    pub(crate) fn pairs(&self) -> Vec<(u32, u32)> {
        let mut pairs: Vec<_> = self.0.iter().flat_map(|(p, c)| c.iter().map(|c| (*p, *c))).collect();
        pairs.sort_unstable();
        pairs
    }
}
