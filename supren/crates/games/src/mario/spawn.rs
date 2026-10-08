/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Source `tp` scheduler. Attempts precede actor-specific spawn gates.

use super::{
    data,
    level::{Level, MAX_SPAWN_POINTS},
    player::ONE,
};
use supren_no_panic::no_panic;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnAttempt {
    pub entity: u8,
    pub x: i32,
    pub y: i32,
    pub center_x: i32,
    pub center_y: i32,
    pub xv: u16,
    pub yv: u16,
    pub group_index: u8,
}

pub struct SpawnState {
    counts: [u8; MAX_SPAWN_POINTS],
}

impl Default for SpawnState {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl SpawnState {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            counts: [0; MAX_SPAWN_POINTS],
        }
    }

    /// New map requires fresh state. Each group is attempted once, even when
    /// actor creation later rejects members (quest/frob/level gates).
    #[no_panic]
    pub fn step(
        &mut self,
        level: &Level,
        camera: i32,
    ) -> heapless::Vec<SpawnAttempt, { data::MAX_SPAWN_ATTEMPTS }> {
        let mut attempts = heapless::Vec::new();
        let range = if level.kind == 4 { 384 } else { 136 } * ONE;
        for (index, point) in level.spawn_points.iter().enumerate() {
            let x = i32::from(point.x) * ONE;
            let y = i32::from(point.y) * ONE;
            if self.counts.get(index).is_none_or(|&count| count != 0)
                || !(point.pattern == 9 && x >= camera || x >= camera + 128 * ONE)
                || x >= camera + range
            {
                continue;
            }
            let Some(Some(pattern)) = data::SPAWN_PATTERNS.get(usize::from(point.pattern - 1))
            else {
                continue;
            };
            for (group_index, &(dx, dy)) in pattern.offsets.iter().enumerate() {
                let pushed = attempts.push(SpawnAttempt {
                    entity: pattern.entity,
                    x: x + i32::from(dx) * ONE,
                    y: y + i32::from(dy) * ONE,
                    center_x: x + 4 * ONE,
                    center_y: y + 4 * ONE,
                    xv: point.xv,
                    yv: point.yv,
                    group_index: group_index as u8,
                });
                if pushed.is_ok()
                    && let Some(count) = self.counts.get_mut(index)
                {
                    *count += 1;
                }
            }
        }
        attempts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write;

    #[test]
    fn scheduling_matches_original_lua_for_all_maps_and_camera_boundaries() {
        let mut reference = include_str!("data/spawn_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut total = 0;
        for map in 1..=38 {
            let mut level = Level::new();
            level.load(map).unwrap();
            let mut state = SpawnState::new();
            for step in 0..=1448 {
                let camera = if step < 2 || step > 1444 {
                    0
                } else {
                    let k = step - 2;
                    k / 3 * 8 * ONE + k % 3 - 1
                };
                let attempts = state.step(&level, camera);
                if attempts.is_empty() {
                    continue;
                }
                let frame = reference.next().unwrap();
                let mut expected = heapless::String::<32>::new();
                write!(expected, "F,{map},{step},{}", attempts.len()).unwrap();
                assert_eq!(frame, expected.as_str());
                for attempt in attempts {
                    let line = reference.next().unwrap();
                    let mut fields = line.split(',');
                    assert_eq!(fields.next(), Some("A"));
                    assert_eq!(
                        attempt.entity,
                        fields.next().unwrap().parse::<u8>().unwrap()
                    );
                    for actual in [attempt.x, attempt.y, attempt.center_x, attempt.center_y] {
                        let expected = fields.next().unwrap().parse::<f64>().unwrap();
                        assert_eq!(f64::from(actual) / f64::from(ONE), expected);
                    }
                    for actual in [attempt.xv, attempt.yv, u16::from(attempt.group_index)] {
                        assert_eq!(
                            f64::from(actual),
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                    }
                    assert!(fields.next().is_none());
                    total += 1;
                }
            }
        }
        assert!(reference.next().is_none());
        assert_eq!(total, 893);
    }
}
