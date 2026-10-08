/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cryomancer level metadata and persistent progress.

pub mod audio;
pub mod data;
pub mod game;
pub mod session;

pub use game::CryomancerGame;
pub use session::CryomancerLive;
use supren_no_panic::no_panic;

pub const LEVEL_COUNT: usize = 31;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelDescriptor {
    pub map_x: u8,
    pub map_y: u8,
    pub width: u8,
    pub height: u8,
}

/// `leveldata` from `cryomancer.p8:19-49`, kept in source order by level.
pub const LEVELS: [LevelDescriptor; LEVEL_COUNT] = [
    LevelDescriptor {
        map_x: 0,
        map_y: 0,
        width: 8,
        height: 8,
    },
    LevelDescriptor {
        map_x: 8,
        map_y: 0,
        width: 8,
        height: 8,
    },
    LevelDescriptor {
        map_x: 16,
        map_y: 0,
        width: 10,
        height: 8,
    },
    LevelDescriptor {
        map_x: 26,
        map_y: 0,
        width: 10,
        height: 8,
    },
    LevelDescriptor {
        map_x: 36,
        map_y: 0,
        width: 8,
        height: 8,
    },
    LevelDescriptor {
        map_x: 43,
        map_y: 0,
        width: 12,
        height: 9,
    },
    LevelDescriptor {
        map_x: 55,
        map_y: 0,
        width: 14,
        height: 9,
    },
    LevelDescriptor {
        map_x: 69,
        map_y: 0,
        width: 12,
        height: 8,
    },
    LevelDescriptor {
        map_x: 81,
        map_y: 0,
        width: 10,
        height: 10,
    },
    LevelDescriptor {
        map_x: 91,
        map_y: 0,
        width: 12,
        height: 11,
    },
    LevelDescriptor {
        map_x: 0,
        map_y: 9,
        width: 8,
        height: 8,
    },
    LevelDescriptor {
        map_x: 8,
        map_y: 9,
        width: 10,
        height: 10,
    },
    LevelDescriptor {
        map_x: 103,
        map_y: 0,
        width: 12,
        height: 10,
    },
    LevelDescriptor {
        map_x: 114,
        map_y: 0,
        width: 12,
        height: 11,
    },
    LevelDescriptor {
        map_x: 18,
        map_y: 9,
        width: 10,
        height: 9,
    },
    LevelDescriptor {
        map_x: 29,
        map_y: 9,
        width: 10,
        height: 12,
    },
    LevelDescriptor {
        map_x: 39,
        map_y: 9,
        width: 12,
        height: 12,
    },
    LevelDescriptor {
        map_x: 51,
        map_y: 9,
        width: 12,
        height: 12,
    },
    LevelDescriptor {
        map_x: 63,
        map_y: 9,
        width: 12,
        height: 12,
    },
    LevelDescriptor {
        map_x: 75,
        map_y: 10,
        width: 10,
        height: 14,
    },
    LevelDescriptor {
        map_x: 60,
        map_y: 21,
        width: 8,
        height: 9,
    },
    LevelDescriptor {
        map_x: 85,
        map_y: 11,
        width: 10,
        height: 9,
    },
    LevelDescriptor {
        map_x: 68,
        map_y: 21,
        width: 8,
        height: 8,
    },
    LevelDescriptor {
        map_x: 114,
        map_y: 11,
        width: 14,
        height: 13,
    },
    LevelDescriptor {
        map_x: 0,
        map_y: 19,
        width: 14,
        height: 13,
    },
    LevelDescriptor {
        map_x: 29,
        map_y: 22,
        width: 10,
        height: 8,
    },
    LevelDescriptor {
        map_x: 99,
        map_y: 12,
        width: 14,
        height: 13,
    },
    LevelDescriptor {
        map_x: 40,
        map_y: 21,
        width: 8,
        height: 11,
    },
    LevelDescriptor {
        map_x: 48,
        map_y: 21,
        width: 12,
        height: 10,
    },
    LevelDescriptor {
        map_x: 84,
        map_y: 20,
        width: 14,
        height: 12,
    },
    LevelDescriptor {
        map_x: 1,
        map_y: 49,
        width: 14,
        height: 14,
    },
];

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
pub struct CryomancerSaveData {
    #[serde(with = "serde_u16_37")]
    pub best_actions: [u16; 37],
}

impl CryomancerSaveData {
    #[no_panic]
    pub const fn new_game() -> Self {
        Self {
            best_actions: [0; 37],
        }
    }

    #[no_panic]
    pub fn has_save(&self) -> bool {
        self.best_actions[0] != 0
    }

    #[no_panic]
    pub fn completed_levels(&self) -> usize {
        self.best_actions[1..=LEVEL_COUNT]
            .iter()
            .filter(|&&actions| actions != 0)
            .count()
    }

    /// Mirrors `select_start()` unlock rules. Level 31 unlocks after level 30.
    #[no_panic]
    pub fn level_max(&self) -> usize {
        if self.best_actions[10] == 0 {
            return if self.completed_levels() < 8 { 9 } else { 10 };
        }
        if self.best_actions[20] == 0 {
            return if self.completed_levels() < 16 { 19 } else { 20 };
        }
        if self.best_actions[30] == 0 {
            return if self.completed_levels() < 24 { 29 } else { 30 };
        }
        31
    }

    #[no_panic]
    pub fn record_level(&mut self, level: usize, actions: u16) {
        debug_assert!((1..=LEVEL_COUNT).contains(&level));
        let Some(slot) = self.best_actions.get_mut(level) else {
            return;
        };
        if *slot == 0 || actions < *slot {
            *slot = actions;
        }
        self.best_actions[0] = 1;
    }
}

impl Default for CryomancerSaveData {
    #[no_panic]
    fn default() -> Self {
        Self::new_game()
    }
}

mod serde_u16_37 {
    use serde::{
        Deserializer, Serializer,
        de::{SeqAccess, Visitor},
        ser::SerializeTuple,
    };
    use supren_no_panic::no_panic;

    #[no_panic]
    pub fn serialize<S: Serializer>(value: &[u16; 37], serializer: S) -> Result<S::Ok, S::Error> {
        let mut tuple = serializer.serialize_tuple(37)?;
        for item in value {
            tuple.serialize_element(item)?;
        }
        tuple.end()
    }

    #[no_panic]
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u16; 37], D::Error> {
        struct ArrayVisitor;
        impl<'de> Visitor<'de> for ArrayVisitor {
            type Value = [u16; 37];
            #[no_panic]
            fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("37-element u16 tuple")
            }
            #[no_panic]
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut value = [0; 37];
                for (index, item) in value.iter_mut().enumerate() {
                    *item = seq
                        .next_element()?
                        .ok_or_else(|| serde::de::Error::invalid_length(index, &self))?;
                }
                Ok(value)
            }
        }
        deserializer.deserialize_tuple(37, ArrayVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_table_matches_cart() {
        assert_eq!(LEVELS.len(), LEVEL_COUNT);
        assert_eq!(
            LEVELS[9],
            LevelDescriptor {
                map_x: 91,
                map_y: 0,
                width: 12,
                height: 11
            }
        );
        assert_eq!(
            LEVELS[30],
            LevelDescriptor {
                map_x: 1,
                map_y: 49,
                width: 14,
                height: 14
            }
        );
    }

    #[test]
    fn progress_unlocks_in_cart_order() {
        let mut save = CryomancerSaveData::new_game();
        assert_eq!(save.level_max(), 9);
        for level in 1..=24 {
            save.record_level(level, 10);
        }
        assert_eq!(save.level_max(), 30);
        save.record_level(30, 10);
        assert_eq!(save.level_max(), 31);
    }

    #[test]
    fn record_keeps_best_actions() {
        let mut save = CryomancerSaveData::new_game();
        save.record_level(1, 12);
        save.record_level(1, 15);
        assert_eq!(save.best_actions[1], 12);
    }
}
