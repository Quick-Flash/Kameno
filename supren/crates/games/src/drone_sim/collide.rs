/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Drone against the city: a sphere against the map polygons.
//! Contacts push the sphere out on the side it came from, so a fast step
//! that crosses a thin wall still stops in front of it, and velocity into
//! the surface is removed, so the drone slides along walls.
use super::world::{UNITS, World};
use supren_no_panic::no_panic;

pub const RADIUS: f32 = 0.3;
/// Surfaces whose normal points this far up hold the drone like ground.
const FLOOR_NORMAL_Y: f32 = 0.7;

/// Legacy envelope for scene-clearance regression tests and Custom aircraft.
#[cfg(test)]
#[no_panic]
pub fn resolve(
    world: &World,
    previous: [f32; 3],
    position: &mut [f32; 3],
    velocity: &mut [f32; 3],
) -> bool {
    resolve_with_radius(world, RADIUS, previous, position, velocity)
}

/// Resolves contacts after a step from `previous` to `position`. Returns
/// whether a floor holds the drone.
#[no_panic]
pub fn resolve_with_radius(
    world: &World,
    radius: f32,
    previous: [f32; 3],
    position: &mut [f32; 3],
    velocity: &mut [f32; 3],
) -> bool {
    let mut floor = false;
    // Chunks whose polygons can reach the drone: its own and neighbors (the
    // sphere crosses borders), widened by the world's polygon reach.
    let (gx, gy) = world.cell(position[0], position[2]);
    let around = 1 + world.reach;
    for cx in gx - around..=gx + around {
        for cy in gy - around..=gy + around {
            let Some(chunk) = world.chunk(cx, cy) else {
                continue;
            };
            // Chunk-local meters.
            let (x, z) = world.origin(cx, cy);
            let origin = [x, 0.0, z];
            let from = sub(previous, origin);
            let mut to = sub(*position, origin);
            // Swept sphere bounds in map units.
            let low = [0, 1, 2].map(|axis| (from[axis].min(to[axis]) - radius) * UNITS[axis]);
            let high = [0, 1, 2].map(|axis| (from[axis].max(to[axis]) + radius) * UNITS[axis]);
            let overlaps = |lower: [i16; 3], upper: [i16; 3]| {
                (0..3).all(|axis| {
                    f32::from(lower[axis]) <= high[axis] && f32::from(upper[axis]) >= low[axis]
                })
            };
            if chunk.count == 0 || !overlaps(chunk.lower, chunk.upper) {
                continue;
            }
            for polygon in world.polygons.iter().skip(chunk.start).take(chunk.count) {
                let count = if polygon.vertices[3] == polygon.vertices[2] {
                    3
                } else {
                    4
                };
                let corners = polygon.vertices.map(|index| {
                    world
                        .vertices
                        .get(chunk.vertex_start + usize::from(index))
                        .copied()
                        .unwrap_or_default()
                });
                let mut lower = [i16::MAX; 3];
                let mut upper = [i16::MIN; 3];
                for corner in corners.iter().take(count) {
                    for axis in 0..3 {
                        lower[axis] = lower[axis].min(corner[axis]);
                        upper[axis] = upper[axis].max(corner[axis]);
                    }
                }
                if !overlaps(lower, upper) {
                    continue;
                }
                let points = corners
                    .map(|corner| [0, 1, 2].map(|axis| f32::from(corner[axis]) / UNITS[axis]));
                if let Some(points) = points.get(..count) {
                    floor |= push_out(points, radius, from, &mut to, velocity);
                }
            }
            *position = add(to, origin);
        }
    }
    floor
}

/// One convex polygon. Returns whether it holds the drone as a floor.
#[no_panic]
fn push_out(
    points: &[[f32; 3]],
    radius: f32,
    previous: [f32; 3],
    position: &mut [f32; 3],
    velocity: &mut [f32; 3],
) -> bool {
    let [p0, p1, p2, ..] = points else {
        return false;
    };
    let winding = cross(sub(*p1, *p0), sub(*p2, *p0));
    let length = supren_math::sqrt(dot(winding, winding));
    if length < 1e-9 {
        return false;
    }
    let mut normal = scale(winding, 1.0 / length);
    // Face the side the drone came from.
    if dot(normal, sub(previous, *p0)) < 0.0 {
        normal = scale(normal, -1.0);
    }
    let distance = dot(normal, sub(*position, *p0));
    if distance >= radius {
        return false;
    }
    // Past the plane: test where the step crossed it. The end point's own
    // projection can miss a steep polygon the step went straight through.
    let projected = if distance < 0.0 {
        let before = dot(normal, sub(previous, *p0));
        let t = before / (before - distance).max(1e-9);
        [0, 1, 2].map(|k| previous[k] + (position[k] - previous[k]) * t)
    } else {
        sub(*position, scale(normal, distance))
    };
    // Direction to push and the surface point the sphere rests against.
    let (push, contact) = if inside(points, projected, winding) {
        (normal, projected)
    } else if distance < 0.0 {
        // Crossed the plane beside the polygon, not through it.
        return false;
    } else {
        // A flat floor/ceiling is tiled into polygons. Its internal
        // edges must not shove a sphere sideways before the neighboring
        // face resolves it. Vertical sides still handle real slab corners.
        if normal[1].abs() > 0.9999 {
            return false;
        }
        // Edge or corner contact.
        let closest = closest_on_edges(points, *position);
        let offset = sub(*position, closest);
        let gap = supren_math::sqrt(dot(offset, offset));
        if !(1e-6..radius).contains(&gap) {
            return false;
        }
        (scale(offset, 1.0 / gap), closest)
    };
    *position = add(contact, scale(push, radius));
    let into = dot(*velocity, push);
    if into < 0.0 {
        *velocity = sub(*velocity, scale(push, into));
    }
    push[1] > FLOOR_NORMAL_Y
}

/// Whether `point` (on the polygon's plane) lies inside the convex
/// polygon, or within a millimeter of it: a point on an edge two polygons
/// share must count for one of them despite rounding.
#[no_panic]
fn inside(points: &[[f32; 3]], point: [f32; 3], winding: [f32; 3]) -> bool {
    let size = supren_math::sqrt(dot(winding, winding));
    let mut previous = points.last().copied().unwrap_or_default();
    for &current in points {
        let side = sub(current, previous);
        let edge = cross(side, sub(point, previous));
        let slack = 1e-3 * supren_math::sqrt(dot(side, side)) * size;
        if dot(edge, winding) < -slack {
            return false;
        }
        previous = current;
    }
    true
}

#[no_panic]
fn closest_on_edges(points: &[[f32; 3]], point: [f32; 3]) -> [f32; 3] {
    let mut best = points.first().copied().unwrap_or_default();
    let mut best_distance = f32::MAX;
    let mut previous = points.last().copied().unwrap_or_default();
    for &current in points {
        let edge = sub(current, previous);
        let length = dot(edge, edge);
        let t = if length > 0.0 {
            (dot(sub(point, previous), edge) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let candidate = add(previous, scale(edge, t));
        let offset = sub(point, candidate);
        let distance = dot(offset, offset);
        if distance < best_distance {
            best_distance = distance;
            best = candidate;
        }
        previous = current;
    }
    best
}

#[no_panic]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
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
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[no_panic]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[no_panic]
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    a.map(|value| value * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_aircraft_clear_real_gate_posts_and_large_aircraft_touch_them() {
        let world = &super::super::race_field::WORLD;
        let gate = &world.tracks[0].gates[0];
        // 16 cm inside the clear opening, beside a post.
        let near_post = [
            gate.center[0] + gate.across[0].abs() - 0.16,
            gate.center[1],
            gate.center[2],
        ];
        let mut whoop = near_post;
        let mut racer = near_post;
        resolve_with_radius(world, 0.05, near_post, &mut whoop, &mut [0.0; 3]);
        resolve_with_radius(world, 0.17, near_post, &mut racer, &mut [0.0; 3]);
        assert_eq!(whoop, near_post);
        assert!(racer[0] < near_post[0] - 0.005, "{racer:?}");
        // A smaller envelope must still stop a fast crossing of a solid face.
        let face = [
            [0.0, -2.0, -2.0],
            [0.0, 2.0, -2.0],
            [0.0, 2.0, 2.0],
            [0.0, -2.0, 2.0],
        ];
        let mut position = [1.0, 0.0, 0.0];
        let mut velocity = [120.0, 0.0, 0.0];
        push_out(&face, 0.05, [-1.0, 0.0, 0.0], &mut position, &mut velocity);
        assert!((position[0] + 0.05).abs() < 1e-6);
        assert_eq!(velocity[0], 0.0);
    }

    /// A step straight up through a steep face: the end point projects
    /// outside the triangle, but the step went through it.
    #[test]
    fn ceiling_seams_do_not_shove_the_drone_sideways() {
        let left = [
            [-1., 6.5, -1.],
            [0., 6.5, -1.],
            [0., 6.5, 1.],
            [-1., 6.5, 1.],
        ];
        let right = [[0., 6.5, -1.], [1., 6.5, -1.], [1., 6.5, 1.], [0., 6.5, 1.]];
        let start = [0.1, 6.37, 0.];
        for faces in [[left, right], [right, left]] {
            let mut position = start;
            for face in faces {
                push_out(&face, RADIUS, start, &mut position, &mut [0.; 3]);
            }
            assert!((position[0] - start[0]).abs() < 1e-5);
            assert!((position[1] - 6.2).abs() < 1e-5);
        }
        // A real slab corner is still solid through its vertical side.
        let side = [[0., -2., -1.], [0., 0., -1.], [0., 0., 1.], [0., -2., 1.]];
        let start = [0.1, 0.1, 0.];
        let mut position = start;
        push_out(&side, RADIUS, start, &mut position, &mut [0.; 3]);
        assert!(position[0] > 0.2 && position[1] > 0.2);
    }

    #[test]
    fn steep_faces_stop_a_step_through_them() {
        let face = [[6.25, 2.19, 25.0], [0.0, 9.91, 18.75], [6.25, 2.0, 18.75]];
        let mut position = [2.0, 9.8, 20.0];
        let mut velocity = [0.0, 3.0, 0.0];
        push_out(
            &face,
            RADIUS,
            [2.0, 6.8, 20.0],
            &mut position,
            &mut velocity,
        );
        assert!(position[1] < 8.0, "{position:?}");
        assert!(velocity[1] < 3.0, "{velocity:?}");
    }
}
