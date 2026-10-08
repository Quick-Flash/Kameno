/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `BalmungSaveData` — verbatim port of `balmung.lua`'s `pmem` layout
//! (`PMEM_X`/`PMEM_Y`/.../`PMEM_SPAWNS`, balmung.lua:2810-2821) and
//! `ResetGame`'s fresh-save defaults (balmung.lua:2898-2923). Goes
//! through the project's generic flash pipeline (`Persisted<T>`/
//! `PendingGameData`/`storage.rs`), same as Ardynia's save — wiring
//! lands in phase 8, this is just the plain data.
//!
//! Field widths are chosen for this port's own needs, not to mirror
//! TIC-80's literal `pmem` byte layout — this save format was never
//! meant to be binary-compatible with a real TIC-80 cartridge's save
//! (see `data.rs`'s `SAVELOCS` doc comment for the same reasoning
//! applied to bit-index assignment).

use postcard::experimental::max_size::MaxSize;
use supren_no_panic::no_panic;

use super::data;

/// Number of bytes needed for one bit per `data::SAVELOCS` entry.
pub const SAVELOCS_BYTES: usize = data::NUM_SAVELOCS.div_ceil(8);

/// balmung.lua:2810-2821 pmem layout, as plain fields; `keys`/`savelocs`
/// as packed bitsets (`PMEM_KEYS`/`PMEM_SPAWNS`, :2820-2821).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, MaxSize)]
pub struct BalmungSaveData {
    /// Tile coordinates (not pixels) — `RespawnPlayer` positions the
    /// player at `spawn_x*8+4, spawn_y*8+4` (balmung.lua:2624-2625).
    pub spawn_x: u8,
    pub spawn_y: u8,
    pub max_health: u16,
    pub max_stamina: u16,
    pub attack_power: u16,
    /// Floored to a whole number when saved in the source
    /// (`player.curse//1`, balmung.lua:2849) — live gameplay curse can
    /// be fractional, the saved value never is.
    pub curse: u32,
    pub deaths: u32,
    pub money: u32,
    /// `PMEM_HBUY`/`PMEM_SBUY` — the next health/stamina upgrade's
    /// price, which climbs each time one's bought (phase 5c's Shop
    /// kinds own the actual price-increase logic).
    pub health_buy_price: u32,
    pub stamina_buy_price: u32,
    /// One bit per keystone id: bit `n` = key `157+n` held
    /// (balmung.lua:2854-2856,2872-2877 `SaveKey`/`LoadGame`).
    pub keys: u8,
    /// One bit per `data::SAVELOCS` entry — bosses defeated, keys
    /// taken, shards/gems collected (balmung.lua:2832-2841,2878-2883
    /// `SaveDespawn`/`LoadGame`).
    pub savelocs: [u8; SAVELOCS_BYTES],
}

impl BalmungSaveData {
    /// `key` is the keystone id (157/158/159), matching `SaveKey`'s own
    /// parameter (balmung.lua:2854).
    #[no_panic]
    pub fn has_key(&self, key: u8) -> bool {
        let bit = key.wrapping_sub(157);
        bit < 3 && self.keys & (1 << bit) != 0
    }

    #[no_panic]
    pub fn set_key(&mut self, key: u8) {
        let bit = key.wrapping_sub(157);
        if bit < 3 {
            self.keys |= 1 << bit;
        }
    }

    /// `index` is a position into `data::SAVELOCS` (the same list
    /// `SaveDespawn`'s linear search over `savelocs` matches against —
    /// balmung.lua:2832-2841 — just precomputed here instead of scanned
    /// at runtime; see `data.rs`'s `SAVELOCS` doc comment).
    #[no_panic]
    pub fn is_saveloc_set(&self, index: usize) -> bool {
        index < data::NUM_SAVELOCS && self.savelocs[index / 8] & (1 << (index % 8)) != 0
    }

    #[no_panic]
    pub fn set_saveloc(&mut self, index: usize) {
        if index < data::NUM_SAVELOCS {
            self.savelocs[index / 8] |= 1 << (index % 8);
        }
    }
}

impl Default for BalmungSaveData {
    /// balmung.lua:2898-2923 `ResetGame` — `spawn_x`/`spawn_y` are that
    /// function's own fallback (`x=37,y=111`, balmung.lua:2899-2900):
    /// its search for a tile-160 "default spawn" marker never matches
    /// anything on this map (verified by scanning `data::MAP_DATA`), so
    /// the fallback is the only value a fresh save ever gets.
    #[no_panic]
    fn default() -> Self {
        Self {
            spawn_x: 37,
            spawn_y: 111,
            max_health: 50,
            max_stamina: 30,
            attack_power: 10,
            curse: 0,
            deaths: 0,
            money: 0,
            health_buy_price: 100,
            stamina_buy_price: 120,
            keys: 0,
            savelocs: [0; SAVELOCS_BYTES],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_matches_reset_game() {
        let s = BalmungSaveData::default();
        assert_eq!((s.spawn_x, s.spawn_y), (37, 111));
        assert_eq!(s.max_health, 50);
        assert_eq!(s.max_stamina, 30);
        assert_eq!(s.attack_power, 10);
        assert_eq!(s.health_buy_price, 100);
        assert_eq!(s.stamina_buy_price, 120);
        assert_eq!(s.keys, 0);
        assert!(s.savelocs.iter().all(|&b| b == 0));
    }

    #[test]
    fn key_bits_roundtrip() {
        let mut s = BalmungSaveData::default();
        assert!(!s.has_key(157));
        s.set_key(158);
        assert!(!s.has_key(157));
        assert!(s.has_key(158));
        assert!(!s.has_key(159));
        s.set_key(157);
        s.set_key(159);
        assert!(s.has_key(157) && s.has_key(158) && s.has_key(159));
    }

    #[test]
    fn saveloc_bits_roundtrip() {
        let mut s = BalmungSaveData::default();
        assert!(!s.is_saveloc_set(0));
        s.set_saveloc(0);
        s.set_saveloc(30);
        assert!(s.is_saveloc_set(0));
        assert!(s.is_saveloc_set(30));
        assert!(!s.is_saveloc_set(1));
        // Out of range: no-op / reads false, never panics.
        s.set_saveloc(999);
        assert!(!s.is_saveloc_set(999));
    }
}
