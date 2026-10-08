/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Compact effects and full NPCs share source's ordered entity list.

use super::blocks::{Actor, Debris, Explosion, MAX_ACTORS, MAX_DEBRIS, MAX_EXPLOSIONS};
use supren_no_panic::no_panic;

pub(super) const MAX_REGULAR: usize = MAX_ACTORS - MAX_DEBRIS - MAX_EXPLOSIONS;
const SHARD: u16 = 0x4000;
const EXPLOSION: u16 = 0x8000;
const INDEX: u16 = 0x3fff;
const _: () = assert!(MAX_ACTORS < SHARD as usize);

pub struct ActorStore {
    regular: heapless::Vec<Actor, MAX_REGULAR>,
    debris: heapless::Vec<Debris, MAX_DEBRIS>,
    explosions: heapless::Vec<Explosion, MAX_EXPLOSIONS>,
    order: heapless::Vec<u16, MAX_ACTORS>,
}

impl ActorStore {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            regular: heapless::Vec::new(),
            debris: heapless::Vec::new(),
            explosions: heapless::Vec::new(),
            order: heapless::Vec::new(),
        }
    }

    /// # Safety
    /// Destination must be aligned, writable, and exclusively owned.
    #[no_panic]
    pub(super) unsafe fn init_in_place(destination: *mut Self) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).regular).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).debris).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).explosions).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).order).write(heapless::Vec::new());
        }
    }

    #[no_panic]
    pub fn len(&self) -> usize {
        self.order.len()
    }
    #[no_panic]
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    #[no_panic]
    pub fn clear(&mut self) {
        self.regular.clear();
        self.debris.clear();
        self.explosions.clear();
        self.order.clear();
    }
    #[no_panic]
    pub fn push(&mut self, actor: Actor) -> Result<(), Actor> {
        if self.order.is_full()
            || (actor.id == 45 && self.debris.is_full())
            || (actor.id != 45
                && !(actor.id == 41 && !self.explosions.is_full())
                && self.regular.is_full())
        {
            return Err(actor);
        }
        // Capacity was checked above, so these pushes cannot fail.
        let slot = if actor.id == 45 {
            let slot = SHARD | self.debris.len() as u16;
            let _ = self.debris.push(Debris::pack(actor));
            slot
        } else if actor.id == 41 && !self.explosions.is_full() {
            // Dedicated capacity covers projectile explosions. Enemy explosions
            // can also use ordinary slots when this pool fills.
            let slot = EXPLOSION | self.explosions.len() as u16;
            let _ = self.explosions.push(Explosion::pack(actor));
            slot
        } else {
            let slot = self.regular.len() as u16;
            let _ = self.regular.push(actor);
            slot
        };
        let _ = self.order.push(slot);
        Ok(())
    }
    #[no_panic]
    pub fn get(&self, index: usize) -> Option<Actor> {
        self.order.get(index).map(|&slot| self.read_slot(slot))
    }
    #[no_panic]
    fn read_slot(&self, slot: u16) -> Actor {
        let stored = if slot & SHARD != 0 {
            self.debris
                .get(usize::from(slot & INDEX))
                .map(|d| d.expand())
        } else if slot & EXPLOSION != 0 {
            self.explosions
                .get(usize::from(slot & INDEX))
                .map(|e| e.expand())
        } else {
            self.regular.get(usize::from(slot)).copied()
        };
        stored.unwrap_or(Actor::BLANK)
    }
    #[no_panic]
    pub fn at(&self, index: usize) -> Actor {
        self.get(index).unwrap_or(Actor::BLANK)
    }
    #[no_panic]
    pub fn set(&mut self, index: usize, actor: Actor) {
        let Some(&slot) = self.order.get(index) else {
            return;
        };
        debug_assert_eq!(slot & SHARD != 0, actor.id == 45);
        if slot & SHARD != 0 {
            if let Some(debris) = self.debris.get_mut(usize::from(slot & INDEX)) {
                *debris = Debris::pack(actor);
            }
        } else if slot & EXPLOSION != 0 {
            debug_assert_eq!(actor.id, 41);
            if let Some(explosion) = self.explosions.get_mut(usize::from(slot & INDEX)) {
                *explosion = Explosion::pack(actor);
            }
        } else if let Some(regular) = self.regular.get_mut(usize::from(slot)) {
            *regular = actor;
        }
    }
    #[no_panic]
    pub(super) fn regular_mut(&mut self, index: usize) -> Option<&mut Actor> {
        let slot = *self.order.get(index)?;
        debug_assert!(
            slot & !INDEX == 0,
            "compact effects require copy/update/set"
        );
        if slot & !INDEX != 0 {
            return None;
        }
        self.regular.get_mut(usize::from(slot))
    }
    #[no_panic]
    pub(super) fn regular_iter_mut(&mut self) -> core::slice::IterMut<'_, Actor> {
        self.regular.iter_mut()
    }
    #[no_panic]
    pub fn last(&self) -> Option<Actor> {
        self.order.last().map(|&slot| self.read_slot(slot))
    }
    /// The most recently pushed regular actor.
    #[no_panic]
    pub(super) fn newest_mut(&mut self) -> Option<&mut Actor> {
        self.regular_mut(self.len().wrapping_sub(1))
    }
    #[no_panic]
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = Actor> + ExactSizeIterator + '_ {
        self.order.iter().map(|&slot| self.read_slot(slot))
    }
    #[no_panic]
    pub fn retain(&mut self, mut keep: impl FnMut(&Actor) -> bool) {
        let mut regular = 0;
        let mut debris = 0;
        let mut explosions = 0;
        let mut order = 0;
        // Each pool's slots occur in ascending order. Stable compaction writes
        // behind current read position, preserving source's mixed entity order.
        for index in 0..self.order.len() {
            let actor = self.at(index);
            if !keep(&actor) {
                continue;
            }
            // Every write index trails `index`, so each slot exists.
            let slot = if actor.id == 45 {
                if let Some(slot) = self.debris.get_mut(debris) {
                    *slot = Debris::pack(actor);
                }
                let slot = SHARD | debris as u16;
                debris += 1;
                slot
            } else if self
                .order
                .get(index)
                .is_some_and(|&slot| slot & EXPLOSION != 0)
            {
                if let Some(slot) = self.explosions.get_mut(explosions) {
                    *slot = Explosion::pack(actor);
                }
                let slot = EXPLOSION | explosions as u16;
                explosions += 1;
                slot
            } else {
                if let Some(slot) = self.regular.get_mut(regular) {
                    *slot = actor;
                }
                let slot = regular as u16;
                regular += 1;
                slot
            };
            if let Some(entry) = self.order.get_mut(order) {
                *entry = slot;
            }
            order += 1;
        }
        self.regular.truncate(regular);
        self.debris.truncate(debris);
        self.explosions.truncate(explosions);
        self.order.truncate(order);
    }
}

impl Default for ActorStore {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mario::{data, player::ONE};

    fn actor(id: u8, sequence: i32) -> Actor {
        Actor::from_definition(
            &data::BLOCK_ACTORS[usize::from(id - 2)],
            sequence * ONE,
            20 * ONE,
            false,
        )
    }

    #[test]
    fn mutable_lookup_rejects_missing_actors_without_dummy_storage() {
        let mut store = ActorStore::new();
        assert!(store.newest_mut().is_none());
        assert!(store.regular_mut(usize::MAX).is_none());
        store.push(actor(2, 1)).unwrap();
        store.newest_mut().unwrap().dx = ONE;
        assert_eq!(store.regular_mut(0).unwrap().dx, ONE);
        assert!(store.regular_mut(1).is_none());
    }

    #[test]
    fn mixed_pools_match_flat_source_list_through_updates_and_compaction() {
        let mut store = ActorStore::new();
        let mut flat = heapless::Vec::<Actor, 128>::new();
        for frame in 0..500 {
            for offset in 0..3 {
                let id = [45, 28, 41, 2, 45, 33][(frame + offset) % 6];
                let value = actor(id, (frame * 3 + offset) as i32);
                store.push(value).unwrap();
                flat.push(value).unwrap();
            }
            for (index, value) in flat.iter_mut().enumerate() {
                value.x += ONE / 2;
                value.y += ONE / 4;
                value.dy += ONE / 8;
                value.age += 1;
                if value.id == 41 {
                    value.sprite = [138, 137, 136][usize::from(value.age / 2 % 3)];
                    value.set_countdown(5 - (value.age % 6) as i16);
                }
                if !matches!(value.id, 41 | 45) {
                    value.set_hp((index % 6) as u8);
                }
                store.set(index, *value);
            }
            assert!(store.iter().eq(flat.iter().copied()));
            assert!(store.iter().rev().eq(flat.iter().rev().copied()));
            assert_eq!(store.last(), flat.last().copied());
            store.retain(|value| value.age <= 17 && (value.x / ONE) % 7 != 0);
            flat.retain(|value| value.age <= 17 && (value.x / ONE) % 7 != 0);
            assert!(store.iter().eq(flat.iter().copied()), "frame {frame}");
            assert_eq!(store.get(store.len()), None);
        }
        store.clear();
        assert!(store.is_empty());
        store.push(actor(45, 7)).unwrap();
        assert_eq!(store.at(0), actor(45, 7));
    }

    #[test]
    fn pool_rejection_preserves_other_pool_and_order() {
        let mut store = ActorStore::new();
        for index in 0..MAX_REGULAR {
            store.push(actor(2, index as i32)).unwrap();
        }
        let rejected = actor(2, 999);
        assert_eq!(store.push(rejected), Err(rejected));
        assert_eq!(store.len(), MAX_REGULAR);
        for index in 0..MAX_DEBRIS {
            store.push(actor(45, index as i32)).unwrap();
        }
        for index in 0..MAX_EXPLOSIONS {
            store.push(actor(41, index as i32)).unwrap();
        }
        assert_eq!(store.len(), MAX_ACTORS);
        let rejected = actor(45, 999);
        assert_eq!(store.push(rejected), Err(rejected));
        for index in 0..MAX_ACTORS {
            let expected = if index < MAX_REGULAR {
                actor(2, index as i32)
            } else if index < MAX_REGULAR + MAX_DEBRIS {
                actor(45, (index - MAX_REGULAR) as i32)
            } else {
                actor(41, (index - MAX_REGULAR - MAX_DEBRIS) as i32)
            };
            assert_eq!(store.at(index), expected);
        }
    }

    #[test]
    fn explosion_overflow_uses_regular_slots_and_retains_source_order() {
        assert_eq!(core::mem::size_of::<Explosion>(), 24);
        let mut store = ActorStore::new();
        for index in 0..MAX_EXPLOSIONS + 7 {
            store.push(actor(41, index as i32)).unwrap();
        }
        assert_eq!(store.regular.len(), 7);
        store.retain(|value| (value.x / ONE) % 3 != 0);
        let expected = (0..MAX_EXPLOSIONS + 7)
            .filter(|index| index % 3 != 0)
            .map(|index| actor(41, index as i32));
        assert!(store.iter().eq(expected));
        store.push(actor(41, 999)).unwrap();
        assert_eq!(store.last(), Some(actor(41, 999)));
    }

    #[test]
    #[should_panic(expected = "unsupported mutable explosion state")]
    fn compact_explosion_rejects_unrepresented_state() {
        let mut store = ActorStore::new();
        let mut value = actor(41, 7);
        value.set_width(16);
        let _ = store.push(value);
    }

    #[test]
    #[should_panic(expected = "unsupported mutable debris state")]
    fn compact_debris_rejects_unrepresented_state_instead_of_discarding_it() {
        let mut store = ActorStore::new();
        let mut value = actor(45, 7);
        value.sprite = 205;
        let _ = store.push(value);
    }
}
