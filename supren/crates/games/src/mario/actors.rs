/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Compact effects and full NPCs share source's ordered entity list.

use super::blocks::{Actor, Debris, Explosion, MAX_ACTORS, MAX_DEBRIS, MAX_EXPLOSIONS};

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
    pub(super) unsafe fn init_in_place(destination: *mut Self) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).regular).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).debris).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).explosions).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).order).write(heapless::Vec::new());
        }
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn clear(&mut self) {
        self.regular.clear();
        self.debris.clear();
        self.explosions.clear();
        self.order.clear();
    }
    pub fn push(&mut self, actor: Actor) -> Result<(), Actor> {
        if self.order.is_full()
            || (actor.id == 45 && self.debris.is_full())
            || (actor.id != 45
                && !(actor.id == 41 && !self.explosions.is_full())
                && self.regular.is_full())
        {
            return Err(actor);
        }
        let slot = if actor.id == 45 {
            let slot = SHARD | self.debris.len() as u16;
            self.debris.push(Debris::pack(actor)).ok().unwrap();
            slot
        } else if actor.id == 41 && !self.explosions.is_full() {
            // Dedicated capacity covers projectile explosions. Enemy explosions
            // can also use ordinary slots when this pool fills.
            let slot = EXPLOSION | self.explosions.len() as u16;
            self.explosions.push(Explosion::pack(actor)).ok().unwrap();
            slot
        } else {
            let slot = self.regular.len() as u16;
            self.regular.push(actor).unwrap();
            slot
        };
        self.order.push(slot).unwrap();
        Ok(())
    }
    pub fn get(&self, index: usize) -> Option<Actor> {
        self.order.get(index).map(|&slot| self.read_slot(slot))
    }
    fn read_slot(&self, slot: u16) -> Actor {
        if slot & SHARD != 0 {
            self.debris[usize::from(slot & INDEX)].expand()
        } else if slot & EXPLOSION != 0 {
            self.explosions[usize::from(slot & INDEX)].expand()
        } else {
            self.regular[usize::from(slot)]
        }
    }
    pub fn at(&self, index: usize) -> Actor {
        self.read_slot(self.order[index])
    }
    pub fn set(&mut self, index: usize, actor: Actor) {
        let slot = self.order[index];
        assert_eq!(slot & SHARD != 0, actor.id == 45);
        if slot & SHARD != 0 {
            self.debris[usize::from(slot & INDEX)] = Debris::pack(actor);
        } else if slot & EXPLOSION != 0 {
            assert_eq!(actor.id, 41);
            self.explosions[usize::from(slot & INDEX)] = Explosion::pack(actor);
        } else {
            self.regular[usize::from(slot)] = actor;
        }
    }
    pub(super) fn regular_mut(&mut self, index: usize) -> &mut Actor {
        let slot = self.order[index];
        assert!(
            slot & !INDEX == 0,
            "compact effects require copy/update/set"
        );
        &mut self.regular[usize::from(slot)]
    }
    pub(super) fn regular_iter_mut(&mut self) -> core::slice::IterMut<'_, Actor> {
        self.regular.iter_mut()
    }
    pub fn last(&self) -> Option<Actor> {
        self.order.last().map(|&slot| self.read_slot(slot))
    }
    pub(super) fn last_mut(&mut self) -> Option<&mut Actor> {
        if self.is_empty() {
            None
        } else {
            Some(self.regular_mut(self.len() - 1))
        }
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = Actor> + ExactSizeIterator + '_ {
        self.order.iter().map(|&slot| self.read_slot(slot))
    }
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
            self.order[order] = if actor.id == 45 {
                self.debris[debris] = Debris::pack(actor);
                let slot = SHARD | debris as u16;
                debris += 1;
                slot
            } else if self.order[index] & EXPLOSION != 0 {
                self.explosions[explosions] = Explosion::pack(actor);
                let slot = EXPLOSION | explosions as u16;
                explosions += 1;
                slot
            } else {
                self.regular[regular] = actor;
                let slot = regular as u16;
                regular += 1;
                slot
            };
            order += 1;
        }
        self.regular.truncate(regular);
        self.debris.truncate(debris);
        self.explosions.truncate(explosions);
        self.order.truncate(order);
    }
}

impl Default for ActorStore {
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
