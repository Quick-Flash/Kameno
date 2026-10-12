/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Race records, persisted as the game's scores: per track, the fastest
//! laps and the fastest `STREAK` laps in a row, in tenths of a second as
//! the HUD shows them. Tracks are found by a hash of their world's and
//! their own name, so adding, removing or reordering tracks keeps every
//! other track's records.
use super::race::STREAK;
use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_no_panic::no_panic;

/// Times kept per table: laps, and `STREAK` laps in a row.
pub const TOP: usize = 3;
pub const STREAK_TOP: usize = 3;
/// Tracks with records at once. Every copy of the records costs stack in
/// the save path, so slots stay small and near the number of tracks.
const SLOTS: usize = 22;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct Records {
    tracks: [TrackRecords; SLOTS],
}

/// One track's tables, in tenths of a second, fastest first; 0 is empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct TrackRecords {
    /// `key` of the track; 0 is a free slot.
    track: u16,
    pub laps: [u16; TOP],
    pub streaks: [u16; STREAK_TOP],
}

impl Records {
    /// The tables of `world`'s `track`; empty if it has none.
    #[no_panic]
    pub fn get(&self, world: &str, track: &str) -> TrackRecords {
        let key = key(world, track);
        self.tracks
            .iter()
            .find(|slot| slot.track == key)
            .copied()
            .unwrap_or_default()
    }

    /// Enters a lap of `lap` seconds, and the `STREAK` laps ending with it
    /// if there were that many. Returns where each placed (0 is first).
    /// `exists` says whether a key belongs to a track that still exists, so
    /// a removed track's slot can be reused.
    #[no_panic]
    pub fn submit(
        &mut self,
        world: &str,
        track: &str,
        exists: impl Fn(u16) -> bool,
        lap: f32,
        streak: Option<f32>,
    ) -> (Option<usize>, Option<usize>) {
        let key = key(world, track);
        let found = self.tracks.iter().position(|slot| slot.track == key);
        let free = || {
            self.tracks
                .iter()
                .position(|slot| slot.track == 0)
                .or_else(|| self.tracks.iter().position(|slot| !exists(slot.track)))
        };
        let Some(slot) = found
            .or_else(free)
            .and_then(|index| self.tracks.get_mut(index))
        else {
            return (None, None);
        };
        if slot.track != key {
            *slot = TrackRecords {
                track: key,
                ..TrackRecords::default()
            };
        }
        (
            insert(&mut slot.laps, lap),
            streak.and_then(|streak| insert(&mut slot.streaks, streak)),
        )
    }
}

/// Places `seconds` in a fastest-first table; returns its place.
#[no_panic]
fn insert<const N: usize>(table: &mut [u16; N], seconds: f32) -> Option<usize> {
    let tenths = (seconds * 10.0 + 0.5).min(f32::from(u16::MAX)) as u16;
    if tenths == 0 {
        return None;
    }
    let rank = table.iter().position(|&t| t == 0 || tenths < t)?;
    let rest = table.get_mut(rank..)?;
    rest.rotate_right(1);
    *rest.first_mut()? = tenths;
    Some(rank)
}

/// FNV-1a of `world/track`, folded to 16 bits; never 0, which marks a
/// free slot.
#[no_panic]
pub fn key(world: &str, track: &str) -> u16 {
    let bytes = world.bytes().chain([b'/']).chain(track.bytes());
    let hash = bytes.fold(0x811c_9dc5u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    ((hash >> 16) as u16 ^ hash as u16).max(1)
}

const _: () = assert!(STREAK > 1);

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn tables_rank_fastest_first_per_track() {
        let mut records = Records::default();
        let all = |_| true;
        assert_eq!(records.submit("CITY", "", all, 20.0, None), (Some(0), None));
        assert_eq!(records.submit("CITY", "", all, 18.0, None), (Some(0), None));
        assert_eq!(
            records.submit("CITY", "", all, 19.04, Some(57.0)),
            (Some(1), Some(0))
        );
        assert_eq!(
            records.submit("ISLES", "LAGOON", all, 30.0, None),
            (Some(0), None)
        );
        let city = records.get("CITY", "");
        assert_eq!(city.laps, [180, 190, 200]);
        assert_eq!(city.streaks, [570, 0, 0]);
        assert_eq!(records.get("ISLES", "LAGOON").laps[0], 300);
        assert_eq!(records.get("ISLES", "VOLCANO"), TrackRecords::default());
        // A full table only takes faster times.
        for _ in 0..TOP {
            records.submit("CITY", "", all, 10.0, None);
        }
        assert_eq!(records.submit("CITY", "", all, 11.0, None), (None, None));
    }

    /// Every track has its own key and a slot.
    #[test]
    fn every_track_has_its_own_slot() {
        let mut keys: std::vec::Vec<u16> = super::super::worlds::ALL
            .iter()
            .flat_map(|world| {
                world
                    .tracks
                    .iter()
                    .map(move |track| key(world.name, track.name))
            })
            .collect();
        let count = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), count, "two tracks share a key");
        assert!(count <= SLOTS, "{count} tracks, {SLOTS} slots");
    }

    #[test]
    fn removed_tracks_give_up_their_slots() {
        let mut records = Records::default();
        let names: std::vec::Vec<std::string::String> =
            (0..SLOTS).map(|n| std::format!("T{n}")).collect();
        for name in &names {
            records.submit("W", name, |_| true, 5.0, None);
        }
        // Full, and every track still exists: no room.
        assert_eq!(
            records.submit("W", "NEW", |_| true, 5.0, None),
            (None, None)
        );
        // T0 is gone: NEW takes its slot, fresh.
        let gone = key("W", "T0");
        assert_eq!(
            records.submit("W", "NEW", |k| k != gone, 6.0, None),
            (Some(0), None)
        );
        assert_eq!(records.get("W", "NEW").laps, [60, 0, 0]);
        assert_eq!(records.get("W", "T1").laps[0], 50);
    }
}
