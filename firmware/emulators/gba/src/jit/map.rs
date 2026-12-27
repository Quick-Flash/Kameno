/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Block keys to values in one open-addressing table: an insert or lookup
//! touches a slot or two of one allocation, where a B-tree walks (and
//! allocates) nodes in PSRAM.

use alloc::vec::Vec;

/// Map from nonzero `u32` keys, linear probing, backward-shift removal.
pub struct KeyMap<V> {
    slots: Vec<Option<(u32, V)>>,
    len: usize,
}

impl<V> Default for KeyMap<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> KeyMap<V> {
    pub const fn new() -> Self {
        Self { slots: Vec::new(), len: 0 }
    }

    /// With room for three quarters of `slots` (a power of two) entries
    /// before the table grows.
    pub fn with_slots(slots: usize) -> Self {
        debug_assert!(slots.is_power_of_two());
        let mut table = Vec::with_capacity(slots);
        table.resize_with(slots, || None);
        Self { slots: table, len: 0 }
    }

    /// Preferred slot of `key` (the table length is a power of two).
    fn home(&self, key: u32) -> usize {
        let bits = self.slots.len().trailing_zeros();
        (key.wrapping_mul(0x9e37_79b9) >> (32 - bits)) as usize
    }

    /// Slot holding `key`, if present.
    fn find(&self, key: u32) -> Option<usize> {
        if self.slots.is_empty() {
            return None;
        }
        let mask = self.slots.len() - 1;
        let mut index = self.home(key);
        loop {
            match &self.slots[index] {
                None => return None,
                Some((k, _)) if *k == key => return Some(index),
                Some(_) => index = (index + 1) & mask,
            }
        }
    }

    pub fn get(&self, key: &u32) -> Option<&V> {
        self.find(*key).and_then(|index| self.slots[index].as_ref()).map(|(_, value)| value)
    }

    /// Whether another key makes the table grow.
    pub fn is_full(&self) -> bool {
        (self.len + 1) * 4 > self.slots.len() * 3
    }

    pub fn contains_key(&self, key: &u32) -> bool {
        self.find(*key).is_some()
    }

    pub fn insert(&mut self, key: u32, value: V) {
        debug_assert!(key != 0);
        // At most three quarters full.
        if self.is_full() {
            self.grow();
        }
        let mask = self.slots.len() - 1;
        let mut index = self.home(key);
        loop {
            match &mut self.slots[index] {
                slot @ None => {
                    *slot = Some((key, value));
                    self.len += 1;
                    return;
                }
                Some((k, v)) if *k == key => {
                    *v = value;
                    return;
                }
                Some(_) => index = (index + 1) & mask,
            }
        }
    }

    pub fn remove(&mut self, key: &u32) -> Option<V> {
        self.remove_at(self.find(*key)?)
    }

    fn remove_at(&mut self, mut hole: usize) -> Option<V> {
        let (_, value) = self.slots[hole].take()?;
        self.len -= 1;
        // Pull later entries of the run back over the hole when their
        // preferred slot is not between the hole and where they sit.
        let mask = self.slots.len() - 1;
        let mut index = hole;
        loop {
            index = (index + 1) & mask;
            let Some((k, _)) = &self.slots[index] else { break };
            let home = self.home(*k);
            let stays = if hole <= index { hole < home && home <= index } else { hole < home || home <= index };
            if !stays {
                self.slots[hole] = self.slots[index].take();
                hole = index;
            }
        }
        Some(value)
    }

    /// Remove matches in place. Recheck each hole after backward shifting.
    /// Entries that wrap around may be visited again, so the predicate must
    /// give the same result for a retained entry.
    pub fn remove_matching(&mut self, mut matches: impl FnMut(u32, &V) -> bool) {
        for i in 0..self.slots.len() {
            while self.slots[i].as_ref().is_some_and(|(key, value)| matches(*key, value)) {
                self.remove_at(i);
            }
        }
    }

    pub fn clear(&mut self) {
        self.slots.iter_mut().for_each(|slot| *slot = None);
        self.len = 0;
    }

    #[cfg(any(test, debug_assertions))]
    pub fn iter(&self) -> impl Iterator<Item = (&u32, &V)> {
        self.slots.iter().filter_map(|slot| slot.as_ref().map(|(key, value)| (key, value)))
    }

    fn grow(&mut self) {
        let size = (self.slots.len() * 2).max(1024);
        let old = core::mem::replace(&mut self.slots, Vec::with_capacity(size));
        self.slots.resize_with(size, || None);
        self.len = 0;
        for (key, value) in old.into_iter().flatten() {
            self.insert(key, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeMap;

    #[test]
    fn remove_matching_handles_wrapped_clusters() {
        let mut map = KeyMap::with_slots(16);
        let keys: Vec<_> = (1..500).filter(|&key| map.home(key) == 14).take(10).collect();
        for (i, &key) in keys.iter().enumerate() {
            map.insert(key, i);
        }
        map.remove_matching(|_, &i| i % 3 != 1);
        for (i, key) in keys.iter().enumerate() {
            assert_eq!(map.get(key).copied(), (i % 3 == 1).then_some(i));
        }
        assert_eq!(map.len, 3);
    }

    /// Inserts and removes that collide and wrap agree with a B-tree.
    #[test]
    fn matches_btree() {
        let mut map = KeyMap::new();
        let mut reference = BTreeMap::new();
        let mut seed = 1u32;
        for step in 0..20_000u32 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            // Few distinct keys, so removes hit and runs are long.
            let key = (seed % 3000) * 2 + 0x0800_0001;
            if seed & 0x300 == 0 {
                assert_eq!(map.remove(&key), reference.remove(&key), "step {step}");
            } else {
                map.insert(key, step);
                reference.insert(key, step);
            }
            assert_eq!(map.get(&key), reference.get(&key), "step {step}");
        }
        let mut all: Vec<(u32, u32)> = map.iter().map(|(&k, &v)| (k, v)).collect();
        all.sort();
        assert_eq!(all, reference.into_iter().collect::<Vec<_>>());
    }
}
