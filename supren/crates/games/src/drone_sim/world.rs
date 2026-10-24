/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One flyable map. `cargo xtask drone-city` generates every world in
//! `worlds/` from `assets/drone_city/*.blend`.
use super::movers::Mover;
use super::renderer::{Chunk, IndexedPolygon};
use supren_no_panic::no_panic;

/// Chunk side, meters.
pub const CHUNK_SIZE: f32 = 10.0;
/// Stored vertex units per meter along X, Y, Z: heights are coarser so
/// they reach 256 m in an i16.
pub const UNITS: [f32; 3] = [1024.0, 128.0, 1024.0];

pub struct World {
    /// Shown in the settings.
    pub name: &'static str,
    /// Chunks per side: the map is `size` x `size` chunks centered on the
    /// origin. Chunk `gx * size + gy` spans Z row `gx` and X column `gy`.
    pub size: usize,
    pub chunks: &'static [Chunk],
    /// Chunks a polygon reaches past its own chunk, at most: collisions
    /// search this far around the drone.
    pub reach: i32,
    /// Chunk-relative positions in `UNITS`.
    pub vertices: &'static [[i16; 3]],
    pub polygons: &'static [IndexedPolygon],
    /// Fills everything below the horizon.
    pub ground: u16,
    /// Flight ceiling, meters: above the tallest geometry.
    pub ceiling: f32,
    /// Draw distance, meters: as far as the world's density allows.
    pub far: f32,
    /// Where the drone starts, on the ground, and its horizontal heading.
    pub spawn: [f32; 3],
    pub spawn_forward: [f32; 3],
    /// Benchmark circle: center X, height, center Z, radius.
    pub orbit: [f32; 4],
    /// Menu preview standpoint where no circle round a course will do:
    /// X, height, Z, and the heading it looks along (radians from +X
    /// toward +Z). The converter picks the point on a course line with the
    /// longest views.
    pub view: [f32; 4],
    /// Race tracks, by name; empty when the world has no race.
    pub tracks: &'static [Track],
    /// Seamless ways into other worlds.
    pub portals: &'static [Portal],
    /// All inside rock (caves, tunnels): no clouds, no boundary fence.
    pub enclosed: bool,
    /// Things moving on the world clock.
    pub movers: &'static [Mover],
    /// Volumes that fill the view with one color: spray, smoke, a
    /// waterfall's curtain. A portal inside one needs no matching
    /// surroundings.
    pub fogs: &'static [Fog],
    /// Sky and cloud colors, and whether the sun shows.
    pub sky: u16,
    pub clouds: u16,
    pub sun: bool,
}

/// A box (center and three half-size axes) that fills the view with
/// `color` while the camera is inside it.
pub struct Fog {
    pub center: [f32; 3],
    pub axes: [[f32; 3]; 3],
    pub color: u16,
}
impl Fog {
    /// A three-meter soft edge outside the opaque box. The original box
    /// stays opaque, including the entire portal opening on both sides.
    #[no_panic]
    pub fn opacity(&self, point: [f32; 3]) -> f32 {
        let offset = [0, 1, 2].map(|k| point[k] - self.center[k]);
        let outside = self.axes.iter().fold(0.0f32, |distance, axis| {
            let length = supren_math::sqrt(dot(*axis, *axis)).max(1e-9);
            distance.max(dot(offset, *axis).abs() / length - length)
        });
        let t = (1.0 - outside / 3.0).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    #[no_panic]
    pub fn contains(&self, point: [f32; 3]) -> bool {
        let offset = [0, 1, 2].map(|k| point[k] - self.center[k]);
        self.axes
            .iter()
            .all(|axis| dot(offset, *axis).abs() <= dot(*axis, *axis))
    }
}

/// A seamless way into another world: the middle of a tunnel (or a
/// curtain or cloud) that both worlds model the same way around it.
/// Crossing the opening either way moves the drone to the same spot
/// around the matching portal in `to`.
pub struct Portal {
    /// The crossing rectangle; `through` points the same way in both
    /// worlds relative to the shared surroundings. `point` is unused.
    pub opening: Gate,
    pub to: &'static World,
    /// The matching portal's index in `to.portals`.
    pub exit: usize,
}
impl Portal {
    /// The matching portal in `to`.
    #[no_panic]
    pub fn exit(&self) -> Option<&'static Portal> {
        self.to.portals.get(self.exit)
    }

    /// `vector` turned from this opening's frame into the exit's.
    #[no_panic]
    pub fn carry_vector(&self, vector: [f32; 3]) -> [f32; 3] {
        let Some(exit) = self.exit() else {
            return vector;
        };
        let (from, to) = (frame(&self.opening), frame(&exit.opening));
        let local = from.map(|axis| dot(vector, axis));
        [0, 1, 2].map(|k| local[0] * to[0][k] + local[1] * to[1][k] + local[2] * to[2][k])
    }

    /// `point` moved from around this opening to around the exit's.
    #[no_panic]
    pub fn carry_point(&self, point: [f32; 3]) -> [f32; 3] {
        let Some(exit) = self.exit() else {
            return point;
        };
        let center = self.opening.center;
        let offset = self.carry_vector([0, 1, 2].map(|k| point[k] - center[k]));
        [0, 1, 2].map(|k| exit.opening.center[k] + offset[k])
    }
}

/// An opening's unit axes: across, up, through.
#[no_panic]
fn frame(opening: &Gate) -> [[f32; 3]; 3] {
    [opening.across, opening.up, opening.through].map(|axis| {
        let length = supren_math::sqrt(dot(axis, axis)).max(1e-9);
        axis.map(|value| value / length)
    })
}

#[no_panic]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// One race through a world's gates.
pub struct Track {
    /// Empty for a world's only, unnamed track.
    pub name: &'static str,
    /// Gates in flying order; a sprint ends at the last, a lap at the first.
    pub gates: &'static [Gate],
    /// World for each checkpoint; empty for a local course.
    pub gate_worlds: &'static [&'static World],
    /// A one-way run finishes at its last checkpoint.
    pub sprint: bool,
    /// The drawn course line's points: every gate center, with points
    /// between gates that bend the line around obstacles. Local paths loop;
    /// journey paths concatenate open approaches ending at each Gate.point.
    pub path: &'static [[f32; 3]],
    /// Where a race starts: normally 10 m before the start gate;
    /// Journey uses a closer spot when a neighboring frame blocks that approach.
    pub start: [f32; 3],
}

impl Track {
    /// Open approach to a journey checkpoint, in that checkpoint's world.
    #[no_panic]
    pub fn approach(&self, next: usize) -> &'static [[f32; 3]] {
        let begin = next
            .checked_sub(1)
            .and_then(|previous| self.gates.get(previous))
            .map_or(0, |gate| gate.point.saturating_add(1));
        let end = self
            .gates
            .get(next)
            .map_or(0, |gate| gate.point.saturating_add(1));
        self.path.get(begin..end).unwrap_or(&[])
    }

    /// The next checkpoint is only active in its assigned world.
    #[no_panic]
    pub fn checkpoint(&self, world: &World, home: &World, next: usize) -> Option<&'static Gate> {
        let owner = self.gate_worlds.get(next).copied().unwrap_or(home);
        if core::ptr::eq(owner, world) {
            self.gates.get(next)
        } else {
            None
        }
    }
}

/// A race gate's opening: a rectangle the drone must cross forward.
pub struct Gate {
    pub center: [f32; 3],
    /// Half the opening's width, along the frame.
    pub across: [f32; 3],
    /// Half the opening's height.
    pub up: [f32; 3],
    /// Unit direction the drone flies through.
    pub through: [f32; 3],
    /// This gate's index in `World::path`.
    pub point: usize,
}
impl Gate {
    /// A bearing cue for an exit, including exits beyond the draw distance.
    #[no_panic]
    pub fn bearing(&self, position: [f32; 3], basis: [[f32; 3]; 3]) -> &'static str {
        let [cx, cy, cz] = self.center;
        let offset = [cx - position[0], cy - position[1], cz - position[2]];
        let [right, up, forward] = basis.map(|axis| dot(offset, axis));
        if forward > right.abs() + up.abs() {
            "AHEAD"
        } else if up.abs() > right.abs().max(forward.abs() * 0.5) {
            if up > 0.0 { "UP" } else { "DOWN" }
        } else if forward < 0.0 && right.abs() < -forward * 0.5 {
            "BEHIND"
        } else if right < 0.0 {
            "LEFT"
        } else {
            "RIGHT"
        }
    }
}

impl World {
    /// Meters from the center to the map edge along X and Z.
    #[no_panic]
    pub fn half(&self) -> f32 {
        self.size as f32 * CHUNK_SIZE * 0.5
    }

    /// Chunk at grid row `gx` (Z) and column `gy` (X); `None` off the map.
    #[no_panic]
    pub fn chunk(&self, gx: i32, gy: i32) -> Option<&'static Chunk> {
        let size = self.size as i32;
        if !(0..size).contains(&gx) || !(0..size).contains(&gy) {
            return None;
        }
        self.chunks.get((gx * size + gy) as usize)
    }

    /// World X and Z of a chunk's center.
    #[no_panic]
    pub fn origin(&self, gx: i32, gy: i32) -> (f32, f32) {
        let center = |cell: i32| (cell as f32 + 0.5) * CHUNK_SIZE - self.half();
        (center(gy), center(gx))
    }

    /// Grid row and column holding world X, Z (may be off the map).
    #[no_panic]
    pub fn cell(&self, x: f32, z: f32) -> (i32, i32) {
        let cell = |value: f32| supren_math::floor((value + self.half()) / CHUNK_SIZE) as i32;
        (cell(z), cell(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn world(name: &'static str, portals: &'static [Portal]) -> World {
        World {
            name,
            size: 0,
            chunks: &[],
            reach: 0,
            vertices: &[],
            polygons: &[],
            ground: 0,
            ceiling: 60.0,
            far: 160.0,
            spawn: [0.0; 3],
            spawn_forward: [0.0, 0.0, -1.0],
            orbit: [0.0; 4],
            view: [0.0; 4],
            tracks: &[],
            portals,
            enclosed: false,
            movers: &[],
            fogs: &[],
            sky: 0x8bd,
            clouds: 0xeee,
            sun: true,
        }
    }
    // A tunnel along -Z in A, its copy in B turned to run along +X and
    // set 50 m higher.
    static A: World = world(
        "A",
        &[Portal {
            opening: Gate {
                center: [10.0, 5.0, -20.0],
                across: [3.0, 0.0, 0.0],
                up: [0.0, 2.0, 0.0],
                through: [0.0, 0.0, -1.0],
                point: 0,
            },
            to: &B,
            exit: 0,
        }],
    );
    static B: World = world(
        "B",
        &[Portal {
            opening: Gate {
                center: [-40.0, 55.0, 7.0],
                across: [0.0, 0.0, 3.0],
                up: [0.0, 2.0, 0.0],
                through: [1.0, 0.0, 0.0],
                point: 0,
            },
            to: &A,
            exit: 0,
        }],
    );

    #[test]
    fn fog_has_a_soft_edge_and_an_opaque_portal_core() {
        let fog = Fog {
            center: [0.0; 3],
            axes: [[0.0, 0.0, 4.0], [0.0, 2.0, 0.0], [-8.0, 0.0, 0.0]],
            color: 0,
        };
        assert_eq!(fog.opacity([0.0; 3]), 1.0);
        assert_eq!(fog.opacity([8.0, 2.0, 4.0]), 1.0);
        assert_eq!(fog.opacity([9.5, 0.0, 0.0]), 0.5);
        assert_eq!(fog.opacity([11.0, 0.0, 0.0]), 0.0);
        assert_eq!(fog.opacity([0.0, 3.5, 0.0]), 0.5);
        assert_eq!(fog.opacity([0.0, 0.0, 5.5]), 0.5);
    }

    #[test]
    fn portals_carry_the_drone_into_the_same_spot_and_back() {
        let portal = &A.portals[0];
        // 1 m past the opening, 1 m right, 0.5 m up.
        let point = [11.0, 5.5, -21.0];
        let carried = portal.carry_point(point);
        let expect = [-39.0, 55.5, 8.0];
        assert!(
            (0..3).all(|k| (carried[k] - expect[k]).abs() < 1e-5),
            "{carried:?}"
        );
        // Flying through: still through.
        assert_eq!(portal.carry_vector([0.0, 0.0, -2.0]), [2.0, 0.0, 0.0]);
        assert_eq!(portal.carry_vector([0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]);
        let back = B.portals[0].carry_point(carried);
        assert!(
            (0..3).all(|k| (back[k] - point[k]).abs() < 1e-5),
            "{back:?}"
        );
        assert!(core::ptr::eq(portal.to, &B));
    }

    /// Around every generated portal, both worlds hold the same geometry:
    /// a sphere anywhere near the opening is pushed the same way in each.
    /// Samples stay inside the opening's cross-section, where the drone
    /// can fly, clear of the floor, where the ground clamp holds it. Faces may be split into triangles differently in each
    /// world, and a sphere touching a flat face near an inner diagonal
    /// gets a slightly sideways push, hence the tolerance.
    #[test]
    fn generated_portals_have_the_same_surroundings_in_both_worlds() {
        use super::super::{collide, worlds};
        let mut checked = 0;
        for world in worlds::ALL {
            for portal in world.portals {
                let exit = portal.exit().expect("paired portal");
                assert!(core::ptr::eq(exit.exit().expect("paired back"), portal));
                let center = portal.opening.center;
                if world.fogs.iter().any(|fog| fog.contains(center)) {
                    // Hidden in fog: both sides only need room to fly.
                    assert!(
                        portal
                            .to
                            .fogs
                            .iter()
                            .any(|fog| fog.contains(exit.opening.center))
                    );
                    // The whole opening must be hidden, even at its corners.
                    // Check both generated ends, not only their centers.
                    for a in [-1.0, 0.0, 1.0] {
                        for b in [-1.0, 0.0, 1.0] {
                            let point = [0, 1, 2].map(|k| {
                                center[k] + a * portal.opening.across[k] + b * portal.opening.up[k]
                            });
                            let carried = portal.carry_point(point);
                            assert!(
                                world.fogs.iter().any(|fog| fog.opacity(point) == 1.0),
                                "{}: exposed portal at {point:?}",
                                world.name
                            );
                            assert!(
                                portal.to.fogs.iter().any(|fog| fog.opacity(carried) == 1.0),
                                "{}: exposed exit at {carried:?}",
                                portal.to.name
                            );
                        }
                    }
                    continue;
                }
                let [ax, up, th] = frame(&portal.opening);
                let half = [portal.opening.across, portal.opening.up]
                    .map(|axis| supren_math::sqrt(dot(axis, axis)));
                for a in -7..=7 {
                    for b in -7..=8 {
                        for c in -14..=14 {
                            let (a, b, c) = (
                                a as f32 * 0.13 * half[0],
                                b as f32 * 0.12 * half[1],
                                c as f32,
                            );
                            let p = [0, 1, 2].map(|k| {
                                portal.opening.center[k] + a * ax[k] + b * up[k] + c * th[k]
                            });
                            let moved = |world: &World, p: [f32; 3]| {
                                let mut q = p;
                                collide::resolve(world, p, &mut q, &mut [0.0; 3]);
                                q
                            };
                            let here = portal.carry_point(moved(world, p));
                            let there = moved(portal.to, portal.carry_point(p));
                            let gap = (0..3)
                                .map(|k| (here[k] - there[k]).abs())
                                .fold(0.0, f32::max);
                            assert!(
                                gap < 0.1,
                                "{} -> {} at {p:?}: {here:?} vs {there:?}",
                                world.name,
                                portal.to.name
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(checked > 0);
    }
}
