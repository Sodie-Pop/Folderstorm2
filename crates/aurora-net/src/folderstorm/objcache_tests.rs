//! The index of the children (`folderstorm/child_index.rs`) against the search
//! of every entry it replaces in `RegionObjectCache::kill`. A module of
//! `objcache.rs`, for the fields of the cache.

use super::*;

/// A compressed blob's fixed header, enough for `compressed_parent`: a root
/// (0), or a child of `parent`.
fn blob(parent: u32) -> Vec<u8> {
    let mut data = vec![0; 64];
    let flags: u32 = if parent != 0 { 0x20 } else { 0 };
    data.extend_from_slice(&flags.to_le_bytes());
    data.extend_from_slice(&[0; 16]);
    if parent != 0 {
        data.extend_from_slice(&parent.to_le_bytes());
    }
    data
}

/// Over a long run of random changes.
#[test]
fn the_children_index_finds_what_a_full_search_finds() {
    let dir = std::env::temp_dir().join(format!("aurora-objc-{}", Uuid::new_v4()));
    let region = Uuid::new_v4();
    let parent = |e: &Entry| crate::objects::compressed_parent(&e.data).filter(|p| *p != 0);
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut roll = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n) as u32
    };
    let mut c = RegionObjectCache::load(&dir, region);
    let mut killed_children = 0;
    for step in 0..20_000 {
        match roll(10) {
            // new objects, and known ones that change parent or data
            0..=6 => {
                let id = 1 + roll(120);
                let data = match roll(12) {
                    0..=4 => blob(0),
                    5 => vec![1, 2, 3], // too short to tell its parent
                    _ => blob(1 + roll(30)),
                };
                c.put(id, step, 0, &data);
                c.set_gltf_override(id, Some(b"{}"));
            }
            7..=8 => {
                let ids: Vec<u32> = (0..=roll(4)).map(|_| 1 + roll(120)).collect();
                // what the full search removed, on the cache as it is
                let mut left = c.entries.clone();
                let mut roots = Vec::new();
                for id in &ids {
                    if left
                        .remove(id)
                        .is_some_and(|e| crate::objects::compressed_parent(&e.data) == Some(0))
                    {
                        roots.push(*id);
                    }
                }
                let before = left.len();
                left.retain(|_, e| parent(e).is_none_or(|p| !roots.contains(&p)));
                killed_children += before - left.len();
                c.kill(&ids);
                let ids_of = |entries: &HashMap<u32, Entry>| entries.keys().copied().collect::<std::collections::BTreeSet<_>>();
                assert_eq!(ids_of(&c.entries), ids_of(&left), "step {step}");
                assert!(c.overrides.keys().all(|id| left.contains_key(id)), "step {step}");
            }
            _ if step % 50 == 0 => c.reset(),
            _ if step % 7 == 0 => {
                // left and visited again
                if let Some(snapshot) = c.snapshot() {
                    snapshot.write().expect("written");
                    c = RegionObjectCache::load(&dir, region);
                }
            }
            _ => {}
        }
        let mut pairs: Vec<_> = c.entries.iter().filter_map(|(id, e)| Some((parent(e)?, *id))).collect();
        pairs.sort_unstable();
        assert_eq!(c.children.pairs(), pairs, "step {step}");
    }
    assert!(killed_children > 100, "the run removed children: {killed_children}");
    let _ = std::fs::remove_dir_all(&dir);
}
