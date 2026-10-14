/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One field, with immutable geometry/collisions selected alongside the course.
//! Real dimensions come from published diagrams, not the adapted StickTime data.
mod data;
use super::race;
use super::world::{Gate, World};
use supren_no_panic::no_panic;

pub(super) use data::WORLD;

struct Maneuver {
    next: usize,
    gate: Gate,
}
struct Course {
    world: &'static World,
    maneuvers: &'static [Maneuver],
}

/// An active scene shares field metadata and the track catalog but contains
/// only the chosen course's physical frames. No inactive gates enter collision
/// or rendering, and no mutable global course state is needed.
#[no_panic]
pub(super) fn scene(world: &'static World, track: usize) -> &'static World {
    if core::ptr::eq(world, &WORLD) {
        data::COURSES
            .get(track)
            .map_or(world, |course| course.world)
    } else {
        world
    }
}

#[no_panic]
pub(super) fn is_field(world: &World) -> bool {
    data::COURSES
        .iter()
        .any(|course| core::ptr::eq(world, course.world))
}

/// A path point over/around an obstacle must be crossed before its following
/// timing checkpoint can count. This retains real loops instead of accepting
/// the shortened weave which can satisfy the same physical gate sequence.
#[no_panic]
pub(super) fn allow_checkpoint(
    track: usize,
    next: usize,
    from: [f32; 3],
    to: [f32; 3],
    armed: &mut bool,
) -> bool {
    let maneuver = data::COURSES
        .get(track)
        .and_then(|course| course.maneuvers.iter().find(|m| m.next == next));
    let Some(maneuver) = maneuver else {
        return true;
    };
    if race::crossing(&maneuver.gate, from, to).is_some() {
        *armed = true;
    }
    *armed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_routes_complete_with_mandatory_loops() {
        for (index, track) in WORLD.tracks.iter().enumerate() {
            let mut race = race::Race::default();
            let mut armed = false;
            let count = track.path.len();
            let point = |k: usize| track.path[k % count];
            let mut previous = point(0);
            let mut time = 0.0;
            for k in 0..count * 2 {
                for step in 1..=100 {
                    let next = super::super::renderer::catmull_rom(
                        point(k + count - 1),
                        point(k),
                        point(k + 1),
                        point(k + 2),
                        step as f32 / 100.0,
                    );
                    let before = (race.next, race.laps);
                    if allow_checkpoint(index, race.next, previous, next, &mut armed) {
                        race.advance(track.gates, previous, next, time, time + 0.01);
                    }
                    if before != (race.next, race.laps) {
                        armed = false;
                    }
                    previous = next;
                    time += 0.01;
                }
            }
            assert!(
                race.laps >= 1,
                "{} stopped at checkpoint {}",
                track.name,
                race.next
            );
        }
    }

    #[test]
    fn original_dimensions_and_course_selection() {
        assert_eq!(WORLD.tracks.len(), 6);
        for (index, course) in data::COURSES.iter().enumerate() {
            assert!(core::ptr::eq(scene(&WORLD, index), course.world));
            assert!(is_field(course.world));
            assert_eq!(course.world.tracks.len(), 6);
        }
        assert!(!core::ptr::eq(
            scene(&WORLD, 0).polygons,
            scene(&WORLD, 1).polygons
        ));
        let gate = &WORLD.tracks[0].gates[0];
        assert!((gate.across[0].abs() - 0.762).abs() < 0.0001);
        assert!((gate.up[1] - 0.762).abs() < 0.0001);
        let distance = WORLD.tracks[0].gates[1].center[2] - gate.center[2];
        assert!((distance - 184.0 * 0.3048).abs() < 0.0001);
    }

    #[test]
    fn additional_utts_keep_published_dimensions_and_directions() {
        let tracks = &WORLD.tracks[3..];
        assert_eq!(
            [tracks[0].name, tracks[1].name, tracks[2].name],
            ["UTT 2 TSUNAMI", "UTT 3 BESSEL RUN", "UTT 4 HIGH VOLTAGE"]
        );
        for track in tracks {
            assert_eq!(track.gates.len(), 5);
            for gate in track.gates {
                let width = gate.across.iter().map(|v| v * v).sum::<f32>().sqrt();
                assert!((width - 0.762).abs() < 0.0001);
                assert!((gate.up[1] - 0.762).abs() < 0.0001);
            }
        }
        let feet = |metres: f32, expected: f32| assert!((metres / 0.3048 - expected).abs() < 0.001);
        feet(
            tracks[0].gates[3].center[2] - tracks[0].gates[2].center[2],
            16.0,
        );
        feet(
            tracks[1].gates[3].center[0] - tracks[1].gates[4].center[0],
            23.0,
        );
        feet(
            tracks[2].gates[4].center[0] - tracks[2].gates[0].center[0],
            138.0,
        );
        assert_eq!(tracks[0].gates[2].through, [-1.0, 0.0, 0.0]);
        assert_eq!(tracks[0].gates[3].through, [1.0, 0.0, 0.0]);
        assert_eq!(tracks[1].gates[1].through, [0.0, 0.0, 1.0]);
        assert_eq!(tracks[1].gates[2].through, [0.0, 0.0, -1.0]);
        assert_eq!(tracks[2].gates[0].through, [-1.0, 0.0, 0.0]);
    }

    #[test]
    fn loops_require_the_far_side_before_the_return_gate() {
        for (index, course) in data::COURSES.iter().enumerate() {
            for maneuver in course.maneuvers {
                let target = &WORLD.tracks[index].gates[maneuver.next];
                let at = |gate: &Gate, offset: f32| {
                    [0, 1, 2].map(|k| gate.center[k] + offset * gate.through[k])
                };
                let mut armed = false;
                assert!(!allow_checkpoint(
                    index,
                    maneuver.next,
                    at(target, -0.1),
                    at(target, 0.1),
                    &mut armed
                ));
                assert!(allow_checkpoint(
                    index,
                    maneuver.next,
                    at(&maneuver.gate, -0.1),
                    at(&maneuver.gate, 0.1),
                    &mut armed
                ));
                assert!(allow_checkpoint(
                    index,
                    maneuver.next,
                    at(target, -0.1),
                    at(target, 0.1),
                    &mut armed
                ));
            }
        }
    }
}
