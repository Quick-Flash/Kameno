/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A small, generic pixel-patch cache — see `rendering_overhaul_design.md`
//! Sections 8-9 (sprite/tile cache) and 22.1-22.2 (glyph cache, UI row
//! cache). Deliberately generic over the key type and sized by const
//! generics chosen by the caller: this crate doesn't know about
//! Balmung's tile ids, a font's glyph ids, or a UI row's content hash —
//! those are Phase 4+ concerns for whoever instantiates this.
//!
//! **Sizing discipline, not a suggestion**: this exists specifically
//! because two attempts to add a single 32KB cache directly (as a
//! struct field, then as a `static`) crashed the firmware on real
//! hardware — see Section 3 of the design doc. Every instantiation of
//! this type should start with a small `SLOTS`/`PATCH_BYTES` (a few KB
//! total, worked out as `SLOTS * (size_of::<K>() + PATCH_BYTES)`
//! bytes) and grow only in small increments, each one verified on real
//! hardware, never jumped to a large size in one step.

use supren_no_panic::no_panic;

/// A fixed-capacity, direct-mapped (linear-scan, no hashing needed at
/// this scale) cache of `SLOTS` entries, each an owned `PATCH_BYTES`-byte
/// packed RGB444 patch keyed by `K`. Eviction is round-robin once full — no
/// attempt at real LRU tracking, since at the small sizes this is meant
/// to run at (see the module doc), the bookkeeping cost of true LRU
/// isn't obviously worth it over "just cycle through slots"; revisit if
/// a real workload shows a low hit rate.
pub struct PatchCache<K, const SLOTS: usize, const PATCH_BYTES: usize> {
    entries: [Option<(K, [u8; PATCH_BYTES])>; SLOTS],
    next_evict: usize,
}

impl<K, const SLOTS: usize, const PATCH_BYTES: usize> PatchCache<K, SLOTS, PATCH_BYTES>
where
    K: Copy + PartialEq,
{
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            entries: [None; SLOTS],
            next_evict: 0,
        }
    }

    /// Looks up `key`; `None` on a cache miss. Callers are expected to
    /// resolve the miss themselves (rasterize the sprite/tile/glyph)
    /// and call [`PatchCache::insert`] — this type never blocks or
    /// resolves misses on its own (Section 16's "never block rendering
    /// waiting on a cache fill").
    #[no_panic]
    pub fn get(&self, key: K) -> Option<&[u8; PATCH_BYTES]> {
        self.entries.iter().find_map(|entry| match entry {
            Some((k, patch)) if *k == key => Some(patch),
            _ => None,
        })
    }

    /// Inserts (or overwrites, if `key` is already cached) a patch.
    /// Prefers an empty slot; once full, evicts round-robin.
    #[no_panic]
    pub fn insert(&mut self, key: K, patch: [u8; PATCH_BYTES]) {
        if let Some(slot) = self
            .entries
            .iter_mut()
            .find(|entry| matches!(entry, Some((k, _)) if *k == key))
        {
            *slot = Some((key, patch));
            return;
        }
        if let Some(slot) = self.entries.iter_mut().find(|entry| entry.is_none()) {
            *slot = Some((key, patch));
            return;
        }
        self.entries[self.next_evict] = Some((key, patch));
        self.next_evict = (self.next_evict + 1) % SLOTS;
    }

    /// Drops every cached entry — for a whole-cache invalidation event
    /// (e.g. a palette change, Section 8's `palette_generation` idea),
    /// cheaper and simpler than diffing individual entries.
    #[no_panic]
    pub fn clear(&mut self) {
        self.entries = [None; SLOTS];
        self.next_evict = 0;
    }

    #[no_panic]
    pub fn len(&self) -> usize {
        self.entries.iter().filter(|e| e.is_some()).count()
    }

    #[no_panic]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[no_panic]
    pub const fn capacity(&self) -> usize {
        SLOTS
    }
}

impl<K, const SLOTS: usize, const PATCH_BYTES: usize> Default for PatchCache<K, SLOTS, PATCH_BYTES>
where
    K: Copy + PartialEq,
{
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn miss_on_empty_cache() {
        let cache: PatchCache<u16, 4, 8> = PatchCache::new();
        assert_eq!(cache.get(1), None);
        assert!(cache.is_empty());
        assert_eq!(cache.capacity(), 4);
    }

    #[test]
    fn insert_then_hit() {
        let mut cache: PatchCache<u16, 4, 8> = PatchCache::new();
        let patch = [7u8; 8];
        cache.insert(42, patch);
        assert_eq!(cache.get(42), Some(&patch));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn insert_overwrites_existing_key_in_place() {
        let mut cache: PatchCache<u16, 4, 8> = PatchCache::new();
        cache.insert(1, [1u8; 8]);
        cache.insert(1, [2u8; 8]);
        assert_eq!(cache.get(1), Some(&[2u8; 8]));
        assert_eq!(
            cache.len(),
            1,
            "must not grow when overwriting the same key"
        );
    }

    #[test]
    fn different_keys_do_not_collide() {
        let mut cache: PatchCache<u16, 4, 8> = PatchCache::new();
        cache.insert(1, [1u8; 8]);
        cache.insert(2, [2u8; 8]);
        assert_eq!(cache.get(1), Some(&[1u8; 8]));
        assert_eq!(cache.get(2), Some(&[2u8; 8]));
    }

    #[test]
    fn eviction_is_round_robin_once_full() {
        let mut cache: PatchCache<u16, 2, 4> = PatchCache::new();
        cache.insert(1, [1u8; 4]);
        cache.insert(2, [2u8; 4]);
        assert_eq!(cache.len(), 2);
        // both slots full; inserting a third key evicts slot 0 (key 1) first
        cache.insert(3, [3u8; 4]);
        assert_eq!(cache.get(1), None, "key 1 should have been evicted");
        assert_eq!(cache.get(2), Some(&[2u8; 4]), "key 2 must survive");
        assert_eq!(cache.get(3), Some(&[3u8; 4]));
    }

    #[test]
    fn clear_empties_every_slot() {
        let mut cache: PatchCache<u16, 4, 8> = PatchCache::new();
        cache.insert(1, [1u8; 8]);
        cache.insert(2, [2u8; 8]);
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.get(1), None);
        assert_eq!(cache.get(2), None);
    }

    #[test]
    fn works_with_a_non_integer_key_type() {
        #[derive(Clone, Copy, PartialEq)]
        struct GlyphKey {
            font: u8,
            ch: char,
        }
        let mut cache: PatchCache<GlyphKey, 4, 8> = PatchCache::new();
        let key = GlyphKey { font: 0, ch: 'A' };
        cache.insert(key, [9u8; 8]);
        assert_eq!(cache.get(key), Some(&[9u8; 8]));
        let other = GlyphKey { font: 0, ch: 'B' };
        assert_eq!(cache.get(other), None);
    }
}
