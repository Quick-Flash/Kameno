/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Menu previews: a slow orbit around the course, as StickTime's menu does.
//! No physics runs in a menu. Open worlds circle the course's bounds above
//! whatever stands under the circle; enclosed worlds, where a circle would
//! cut through rock, look out from the world's standpoint.
use super::renderer::Camera;
use super::world::{Track, UNITS, World};
use supren_no_panic::no_panic;

/// Screen rows the scene is framed for: the menu panel covers the rest.
pub const VIEW_HEIGHT: f32 = 180.0;
const FOCAL: f32 = 120.0;
/// Share of a world's draw distance a preview uses: tipped down over a
/// world, the view holds more than the polygon capacity at the full
/// distance the converter picked for flying through it.
pub const PREVIEW_FAR: f32 = 0.55;
/// Orbit speed, radians per second.
const SPIN: f32 = 0.12;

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

/// The course circled: the one picked, else the world's first local one.
/// A journey course runs on through other stages: its stage's own view
/// shows it best.
#[no_panic]
fn course<'a>(world: &'a World, selected: Option<&'a Track>) -> Option<&'a Track> {
    selected.filter(|t| t.gate_worlds.is_empty()).or_else(|| {
        world
            .tracks
            .iter()
            .find(|track| track.gate_worlds.is_empty())
    })
}

/// Bounds of the course's flown line, and its first point.
#[no_panic]
fn bounds(track: &Track) -> Option<([f32; 3], [f32; 3], [f32; 3])> {
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for point in track.path {
        for axis in 0..3 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    track.path.first().map(|first| (low, high, *first))
}

/// `forward` tipped down so what it looks at sits in the middle of the rows
/// above the menu panel rather than the middle of the screen.
#[no_panic]
pub(super) fn framed(position: [f32; 3], forward: [f32; 3]) -> Camera {
    let forward = unit(forward);
    let right = unit(cross(forward, [0.0, 1.0, 0.0]));
    let up = cross(right, forward);
    let tip = (super::renderer::HEIGHT as f32 * 0.5 - VIEW_HEIGHT * 0.5) / FOCAL;
    let hypot = supren_math::sqrt(1.0 + tip * tip);
    let (s, c) = (tip / hypot, 1.0 / hypot);
    Camera {
        position,
        basis: [
            right,
            [0, 1, 2].map(|k| up[k] * c + forward[k] * s),
            [0, 1, 2].map(|k| forward[k] * c - up[k] * s),
        ],
        focal: FOCAL,
    }
}

/// Top of the geometry whose chunk bounds hold world `x`, `z`, with a
/// couple of meters to spare.
#[no_panic]
fn top_near(world: &World, x: f32, z: f32) -> f32 {
    const SPARE: f32 = 2.0;
    let (gx, gy) = world.cell(x, z);
    let mut top = 0.0f32;
    for dx in -1..=1 {
        for dy in -1..=1 {
            let Some(chunk) = world
                .chunk(gx + dx, gy + dy)
                .filter(|chunk| chunk.count > 0)
            else {
                continue;
            };
            let (ox, oz) = world.origin(gx + dx, gy + dy);
            let inside = |value: f32, axis: usize| {
                (f32::from(chunk.lower[axis]) / UNITS[axis] - SPARE
                    ..=f32::from(chunk.upper[axis]) / UNITS[axis] + SPARE)
                    .contains(&value)
            };
            if inside(x - ox, 0) && inside(z - oz, 2) {
                top = top.max(f32::from(chunk.upper[1]) / UNITS[1]);
            }
        }
    }
    top
}

/// Enclosed worlds, or courses walled in: the world's standpoint (the
/// converter's pick of the most open spot on a course line), swinging
/// slowly either side of its longest view.
#[no_panic]
fn standpoint(elapsed_ms: u64, world: &World) -> Camera {
    let [x, y, z, heading] = world.view;
    let (swing, _) = supren_math::sincos((elapsed_ms % 600_000) as f32 * 0.000_25);
    let (sin, cos) = supren_math::sincos(heading + 0.3 * swing);
    framed([x, y, z], [cos, -0.12, sin])
}

/// The preview camera, and whether the view stands back far enough to
/// draw the course over it: looking around from its start, its line would
/// fill the screen.
#[no_panic]
pub(super) fn camera(elapsed_ms: u64, world: &World, track: Option<&Track>) -> (Camera, bool) {
    // The flown line: gate checkpoints can be tall virtual planes.
    let Some((low, mut high, start)) = course(world, track)
        .filter(|_| !world.enclosed)
        .and_then(bounds)
    else {
        return (standpoint(elapsed_ms, world), false);
    };
    let mut center = [
        (low[0] + high[0]) * 0.5,
        (low[1] + high[1]) * 0.5,
        (low[2] + high[2]) * 0.5,
    ];
    let edge = world.half() - 2.0;
    let wide = (high[0] - low[0] + high[2] - low[2]) * 0.35 + 18.0;
    // The circle stays well inside the preview's draw distance; a course
    // too big for it to take in is shown around its start instead.
    let radius = wide.min(edge).min(world.far * PREVIEW_FAR * 0.6);
    if radius < wide {
        center = start;
        high[1] = start[1];
    }
    let angle = (elapsed_ms % 600_000) as f32 * 0.001 * SPIN;
    let (bob, _) = supren_math::sincos(angle * 1.7);
    // Low, as StickTime's, but high enough to see the course over whatever
    // stands between: the view down to the course center clears the
    // geometry on its way. The clearance needed a little ahead and behind
    // counts less the further away it is, so the camera rises smoothly.
    let at = |angle: f32| {
        let (sin, cos) = supren_math::sincos(angle);
        [
            (center[0] + radius * sin).max(-edge).min(edge),
            (center[2] + radius * cos).max(-edge).min(edge),
        ]
    };
    let needed = |x: f32, z: f32, base: f32| {
        let mut needed = base;
        for t in [1.0, 0.8, 0.65] {
            let top = top_near(
                world,
                center[0] + (x - center[0]) * t,
                center[2] + (z - center[2]) * t,
            ) + 3.0;
            needed = needed.max(center[1] + (top - center[1]) / t);
        }
        needed
    };
    // Where the course cannot be seen from under the ceiling all the way
    // round, a look around from its start shows it instead.
    let ceiling = world.ceiling - 2.0;
    if (0..32).any(|step| {
        let [x, z] = at(step as f32 * (core::f32::consts::TAU / 32.0));
        needed(x, z, 0.0) > ceiling
    }) {
        return (standpoint(elapsed_ms, world), false);
    }
    let base = high[1] + 9.0 + 3.0 * bob;
    let mut lift = base;
    for step in -5..=5_i32 {
        let [x, z] = at(angle + step as f32 * 0.08);
        let weight = 1.0 - (step as f32 / 5.0) * (step as f32 / 5.0);
        lift = lift.max(base + (needed(x, z, base) - base) * weight);
    }
    let [x, z] = at(angle);
    let position = [x, lift.min(ceiling), z];
    (
        framed(
            position,
            [
                center[0] - position[0],
                center[1] - position[1],
                center[2] - position[2],
            ],
        ),
        true,
    )
}
