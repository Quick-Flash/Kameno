/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Deterministic sightseeing along the authored, obstacle-cleared course lines.
//! No physics/autopilot runs in a menu; benchmark orbits remain unchanged.
use super::renderer::{Camera, catmull_rom};
use super::world::{Track, World};
use core::num::NonZeroUsize;
use supren_no_panic::no_panic;

#[no_panic]
fn route(world: &World, selected: Option<&Track>) -> (&'static [[f32; 3]], bool) {
    let track = selected.or_else(|| {
        world
            .tracks
            .iter()
            .find(|track| track.gate_worlds.is_empty())
    });
    if let Some(track) = track {
        if track.gate_worlds.is_empty() {
            return (track.path, true);
        }
        if let Some(index) = track
            .gate_worlds
            .iter()
            .position(|owner| core::ptr::eq(*owner, world))
        {
            return (track.approach(index), false);
        }
    }
    (&[], false)
}

#[no_panic]
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    supren_math::sqrt(
        [0, 1, 2]
            .into_iter()
            .map(|i| (b[i] - a[i]) * (b[i] - a[i]))
            .sum(),
    )
}

#[no_panic]
fn point(path: &[[f32; 3]], index: usize, count: NonZeroUsize) -> [f32; 3] {
    path.get(index % count.get()).copied().unwrap_or([0.0; 3])
}

#[no_panic]
fn length(path: &[[f32; 3]], count: NonZeroUsize, closed: bool) -> f32 {
    let segments = count.get() - usize::from(!closed);
    (0..segments)
        .map(|i| distance(point(path, i, count), point(path, i + 1, count)))
        .sum()
}

/// Chord distances choose the segment; the same curve as the course renderer
/// supplies the position. Open Journey approaches stay in their owning world.
#[no_panic]
fn sample(path: &[[f32; 3]], count: NonZeroUsize, closed: bool, mut along: f32) -> [f32; 3] {
    let segments = count.get() - usize::from(!closed);
    for i in 0..segments {
        let p1 = point(path, i, count);
        let p2 = point(path, i + 1, count);
        let span = distance(p1, p2).max(0.001);
        if along <= span || i + 1 == segments {
            let u = (along / span).clamp(0.0, 1.0);
            return if closed {
                catmull_rom(
                    point(path, i + count.get() - 1, count),
                    p1,
                    p2,
                    point(path, i + 2, count),
                    u,
                )
            } else {
                [0, 1, 2].map(|axis| p1[axis] + (p2[axis] - p1[axis]) * u)
            };
        }
        along -= span;
    }
    point(path, 0, count)
}

#[no_panic]
fn unit(vector: [f32; 3]) -> [f32; 3] {
    let length = supren_math::sqrt(vector.into_iter().map(|v| v * v).sum()).max(0.0001);
    vector.map(|v| v / length)
}

#[no_panic]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[no_panic]
pub(super) fn camera(elapsed_ms: u64, world: &World, track: Option<&Track>) -> Camera {
    let (path, closed) = route(world, track);
    let Some(count) = NonZeroUsize::new(path.len()) else {
        return Camera::orbit(elapsed_ms, world);
    };
    let total = length(path, count, closed).max(0.001);
    let duration = (total / 4.0).max(12.0);
    let turns = (elapsed_ms % 600_000) as f32 * 0.001 / duration;
    let phase = turns - supren_math::floor(turns);
    let (along, ahead) = if closed {
        let along = phase * total;
        let ahead = along + 3.0;
        (along, ahead - supren_math::floor(ahead / total) * total)
    } else {
        let (sin, cos) = supren_math::sincos(phase * core::f32::consts::TAU);
        let along = (1.0 - cos) * 0.5 * total;
        (
            along,
            (along + if sin >= 0.0 { 3.0 } else { -3.0 })
                .max(0.0)
                .min(total),
        )
    };
    let position = sample(path, count, closed, along);
    let look = sample(path, count, closed, ahead);
    let delta = [0, 1, 2].map(|i| look[i] - position[i]);
    let forward = unit(if distance(position, look) < 0.01 {
        world.spawn_forward
    } else {
        delta
    });
    let horizontal = forward[0] * forward[0] + forward[2] * forward[2];
    let right = unit(cross(
        forward,
        if horizontal < 0.001 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        },
    ));
    Camera {
        position,
        basis: [right, cross(right, forward), forward],
        focal: 120.0,
    }
}
