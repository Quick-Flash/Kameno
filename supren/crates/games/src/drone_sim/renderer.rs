/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Flat-shaded perspective renderer. No allocation or per-pixel division.
use super::world::{CHUNK_SIZE, Gate, Track, UNITS, World};
use supren_no_panic::no_panic;
use supren_render::{PixelRow, STRIP_HEIGHT};

pub const WIDTH: usize = 240;
pub const HEIGHT: usize = 320;
const CAPACITY: usize = 2048;
/// Each core's share of `CAPACITY`.
const PART_CAPACITY: usize = CAPACITY / 2;
const NEAR: f32 = 0.25;
/// Far clip plane: the longest draw distance a world gets
/// (`World::far`, which the converter sets from its density).
const FAR: f32 = 250.0;
/// Smallest drawn polygon, in `edge` units: twice its area in quarter
/// pixels squared, so 32 per screen pixel. Smaller ones are skipped.
const MIN_AREA: i32 = 32;
/// Generated chunks hold at most this many vertices (u8 indices).
const MAX_CHUNK_VERTICES: usize = 256;
/// Focal length in pixels the projection is written for: 74 degrees
/// across the 240-pixel width. Other fields of view scale the camera's
/// right and up axes instead.
pub const FOCAL: f32 = 160.0;
const DEPTH_SCALE: f32 = NEAR * 65535.0;
pub(super) const SKY_COLOR: u16 = 0x8bd;

/// Tests can show the sky in enclosed worlds, to find holes.
#[cfg(test)]
pub(super) static SHOW_SKY: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
fn show_sky() -> bool {
    SHOW_SKY.load(core::sync::atomic::Ordering::Relaxed)
}
#[cfg(not(test))]
#[no_panic]
fn show_sky() -> bool {
    false
}
/// Tests can paint the background below the horizon in this color: where
/// the world should cover everything below the horizon, any of it showing
/// is a hole.
#[cfg(test)]
pub(super) static MARK_GROUND: core::sync::atomic::AtomicU16 =
    core::sync::atomic::AtomicU16::new(0);
/// Sign of a front face's screen-space `edge` area.
const FRONT_SIGN: i32 = -1;
/// Fence box around the flyable space. Tall posts cost a span per row, so
/// they stay sparse; rails and ceiling grid lines are cheap.
const FENCE_COLOR: u16 = 0xf70;
/// The boundary at night: dim, so it doesn't outshine the lights.
const FENCE_NIGHT: u16 = 0x531;
const FENCE_POST_SPACING: f32 = 30.0;
const FENCE_RAIL_SPACING: f32 = 10.0;
const CEILING_GRID_SPACING: f32 = 20.0;
const FENCE_POST_HALF_WIDTH: f32 = 0.25;
const FENCE_RAIL_HALF_HEIGHT: f32 = 0.15;
/// Direction toward the sun (unnormalized) and its disc radius in pixels.
const SUN_DIRECTION: [f32; 3] = [0.45, 0.55, -0.7];
const SUN_RADIUS: f32 = 11.0;
const SUN_COLOR: u16 = 0xff9;
/// Race course ribbon, and the stretch into the next gate with its outline.
const COURSE_COLOR: u16 = 0xa0a;
const NEXT_COLOR: u16 = 0xff0;
/// Race field gate outlines: thin frames that would vanish at distance.
const FIELD_GATE_COLOR: u16 = 0xffe;
/// Ribbon pieces per stretch between two path points: one per this many
/// meters, up to `COURSE_STEPS`.
const COURSE_STEPS: usize = 6;
const COURSE_PIECE: f32 = 8.0;
/// High clouds, flat and seen from below, drifting slowly this high above
/// the ceiling: each a few overlapping stretched hexagons, so the outline
/// is rounded. The layout repeats every `DECK_TILE` meters.
const DECK_ABOVE: f32 = 30.0;
const DECK_TILE: f32 = 256.0;
const DECK_WIND: f32 = 0.6;
/// Hexagons: center x, z within the tile, half length along x (the
/// wind), half width along z.
const DECK: [[f32; 4]; 26] = [
    [102.3, 88.1, 12.6, 8.4],
    [112.5, 97.1, 17.6, 11.7],
    [125.0, 91.4, 15.7, 10.5],
    [135.6, 97.9, 11.1, 7.4],
    [199.4, 254.6, 12.9, 8.6],
    [214.5, 0.3, 22.1, 14.7],
    [227.8, 6.6, 21.0, 14.0],
    [244.6, 4.0, 13.5, 9.0],
    [23.8, 55.0, 9.9, 6.6],
    [40.1, 62.3, 19.3, 12.9],
    [57.1, 62.1, 11.8, 7.9],
    [109.1, 248.2, 13.5, 9.0],
    [131.8, 242.8, 26.8, 17.9],
    [153.8, 235.4, 17.3, 11.6],
    [172.2, 97.7, 17.5, 11.7],
    [198.4, 97.5, 25.8, 17.2],
    [220.6, 112.1, 15.1, 10.1],
    [8.2, 164.8, 20.3, 13.5],
    [30.3, 146.1, 32.7, 21.8],
    [56.3, 138.1, 18.2, 12.1],
    [35.3, 1.1, 10.3, 6.9],
    [52.0, 2.3, 17.2, 11.5],
    [68.3, 255.8, 12.2, 8.1],
    [170.1, 190.9, 10.9, 7.3],
    [187.2, 188.4, 18.8, 12.5],
    [200.4, 176.4, 12.2, 8.1],
];
/// Unit hexagon (cos, sin) at 60 degree steps.
const HEXAGON: [(f32, f32); 6] = [
    (1.0, 0.0),
    (0.5, 0.866_025_4),
    (-0.5, 0.866_025_4),
    (-1.0, 0.0),
    (-0.5, -0.866_025_4),
    (0.5, -0.866_025_4),
];

/// Chunk-local vertex indices. Triangles repeat their last vertex
/// (`vertices[3] == vertices[2]`); quads are coplanar and strictly convex.
pub struct IndexedPolygon {
    pub vertices: [u8; 4],
    pub color: u16,
}
pub struct Chunk {
    pub start: usize,
    pub count: usize,
    pub vertex_start: usize,
    pub vertex_count: usize,
    pub lower: [i16; 3],
    pub upper: [i16; 3],
}
#[derive(Clone, Copy)]
pub(super) struct Vertex {
    x: f32,
    y: f32,
    z: f32,
}
#[derive(Clone, Copy)]
struct ProjectedVertex {
    xy: [i16; 2],
    depth: f32,
    outcode: u8,
}
impl ProjectedVertex {
    const ZERO: Self = Self {
        xy: [0; 2],
        depth: 0.0,
        outcode: 0,
    };
}
impl Vertex {
    const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    #[no_panic]
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            z: self.z + (other.z - self.z) * t,
        }
    }
}
/// Convex screen polygon, 3 or 4 vertices with positive winding. Depth plane
/// comes from the first three vertices. Raster reads only vertex C depth plus
/// slopes; strip masks live in `Scratch::bands` so strip scans touch two
/// bytes per polygon.
#[derive(Clone, Copy)]
pub(super) struct ScreenPolygon {
    xy: [[i16; 2]; 4],
    qc: f32,
    qa_step: f32,
    qb_step: f32,
    depth_step: i32,
    color: [u8; 2],
    count: u8,
}
impl ScreenPolygon {
    const EMPTY: Self = Self {
        xy: [[0; 2]; 4],
        qc: 0.0,
        qa_step: 0.0,
        qb_step: 0.0,
        depth_step: 0,
        color: [0; 2],
        // All-zero keeps Scratch in .bss (no flash image or boot copy).
        count: 0,
    };
}
/// View pose: world position plus orthonormal view basis rows
/// (right, up, forward), and the focal length in pixels. World Y is up.
#[derive(Clone, Copy)]
pub struct Camera {
    pub position: [f32; 3],
    pub basis: [[f32; 3]; 3],
    pub focal: f32,
}
impl Camera {
    /// The basis to project with, and the world-up components the sky fill
    /// casts its rays with. A shorter focal length widens the view:
    /// shrinking right and up makes everything project as if through it,
    /// culling included; rays out through pixels take the inverse scale.
    #[no_panic]
    fn view(&self) -> ([[f32; 3]; 3], [f32; 3]) {
        let zoom = (self.focal / FOCAL).max(0.1);
        let [right, up, forward] = self.basis;
        (
            [right.map(|v| v * zoom), up.map(|v| v * zoom), forward],
            [right[1] / zoom, up[1] / zoom, forward[1]],
        )
    }

    /// Deterministic 48-second orbit around the world's benchmark circle,
    /// looking inward and down; same path for every hardware run.
    #[no_panic]
    pub fn orbit(elapsed_ms: u64, world: &World) -> Self {
        let angle = (elapsed_ms % 48_000) as f32 * (core::f32::consts::TAU / 48_000.0);
        let (s, c) = supren_math::sincos(angle);
        let [x, height, z, radius] = world.orbit;
        let (sp, cp) = supren_math::sincos(0.70);
        Self {
            position: [x + s * radius, height, z + c * radius],
            basis: [
                [c, 0.0, -s],
                [-sp * s, cp, -sp * c],
                [-cp * s, -sp, -cp * c],
            ],
            focal: FOCAL,
        }
    }
}
/// What the race overlay draws: the course line and the gate to fly next.
#[derive(Clone, Copy)]
pub struct Course<'a> {
    /// Multi-world track whose separate approaches belong to different worlds.
    pub journey: Option<&'a Track>,
    pub gates: &'a [Gate],
    /// The line's points; see `Track::path`.
    pub path: &'a [[f32; 3]],
    pub next: usize,
    /// Journey approaches are open polylines; local courses are smooth loops.
    pub closed: bool,
}

/// Point `u` (0..1) of the centripetal Catmull-Rom curve from `p1` to
/// `p2`: knots spaced by the square root of the point distances, so the
/// curve neither loops nor overshoots where points bunch up (the
/// Barry-Goldman pyramid). The converter routes the course with the same
/// curve.
#[no_panic]
pub(super) fn catmull_rom(
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    p3: [f32; 3],
    u: f32,
) -> [f32; 3] {
    let knot = |a: [f32; 3], b: [f32; 3]| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        supren_math::sqrt(supren_math::sqrt(dot(d, d))).max(1e-3)
    };
    let t1 = knot(p0, p1);
    let t2 = t1 + knot(p1, p2);
    let t3 = t2 + knot(p2, p3);
    let t = t1 + (t2 - t1) * u;
    let mix = |a: [f32; 3], b: [f32; 3], ta: f32, tb: f32| {
        let w = (t - ta) / (tb - ta);
        [0, 1, 2].map(|axis| a[axis] + (b[axis] - a[axis]) * w)
    };
    let a1 = mix(p0, p1, 0.0, t1);
    let a2 = mix(p1, p2, t1, t2);
    let a3 = mix(p2, p3, t2, t3);
    let b1 = mix(a1, a2, 0.0, t2);
    let b2 = mix(a2, a3, t1, t3);
    mix(b1, b2, t1, t2)
}

/// Counters reset each prepared frame; times cover CPU preparation/drawing.
#[derive(Clone, Copy, Default)]
pub struct FrameStats {
    pub triangles: u32,
    pub dropped: u32,
    pub prepare_us: u64,
    pub raster_us: u64,
    pub max_strip_us: u64,
    /// Pixels depth-tested (summed span widths); divide by 76,800 for
    /// overdraw. Counted in host tests only, to keep firmware rows lean.
    pub pixels: u32,
    /// Nonempty span rows started. Host tests only, like `pixels`.
    pub spans: u32,
}

/// Per-row raster counters, compiled in for host tests only.
#[derive(Clone, Copy, Default)]
pub(super) struct RasterCounts {
    spans: u32,
    pixels: u32,
}
/// One core's share of a frame's preparation: its own polygon list (half
/// the capacity) and vertex scratch, so both cores can prepare at once.
pub(super) struct Part {
    polygons: [ScreenPolygon; PART_CAPACITY],
    bands: [u16; PART_CAPACITY],
    len: usize,
    chunk_vertices: [Vertex; MAX_CHUNK_VERTICES],
    projected_vertices: [ProjectedVertex; MAX_CHUNK_VERTICES],
    /// The fence and course are seen from both sides; world polygons and
    /// clouds only from the front, as Pico3D drew them.
    two_sided: bool,
    /// The boundary's color this frame.
    fence: u16,
    /// Polygons that did not fit.
    dropped: u32,
    /// Draw distance this frame.
    far: f32,
}
impl Part {
    const EMPTY: Self = Self {
        polygons: [ScreenPolygon::EMPTY; PART_CAPACITY],
        bands: [0; PART_CAPACITY],
        len: 0,
        chunk_vertices: [Vertex::ZERO; MAX_CHUNK_VERTICES],
        projected_vertices: [ProjectedVertex::ZERO; MAX_CHUNK_VERTICES],
        two_sided: false,
        fence: FENCE_COLOR,
        dropped: 0,
        far: FAR,
    };

    /// The odd chunks, then the clouds: the share offered to the other core.
    /// `clock`, seconds, moves the clouds.
    #[no_panic]
    pub(super) fn prepare_odd(
        &mut self,
        world: &World,
        clock: f32,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        self.prepare_chunks(world, 1, camera, basis);
        self.prepare_deck(world, clock, camera, basis);
    }

    /// This part's chunks (one color of a checkerboard), nearest rings first:
    /// bounded capacity favors nearby geometry.
    #[no_panic]
    pub(super) fn prepare_chunks(
        &mut self,
        world: &World,
        parity: i32,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        let (grid_x, grid_y) = world.cell(camera.x, camera.z);
        let rings = (self.far.min(FAR) / CHUNK_SIZE) as i32 + 1;
        // Chunks whose centers are past the draw distance plus half a
        // chunk diagonal hold nothing to draw.
        let reach = self.far + CHUNK_SIZE * 0.71;
        for radius in 0..=rings {
            let x0 = grid_x - radius;
            let x1 = grid_x + radius;
            let y0 = grid_y - radius;
            let y1 = grid_y + radius;
            for gx in x0..=x1 {
                let step = if gx == x0 || gx == x1 { 1 } else { y1 - y0 };
                let mut gy = y0;
                while gy <= y1 {
                    if (gx + gy) & 1 == parity {
                        let (x, z) = world.origin(gx, gy);
                        let (dx, dz) = (x - camera.x, z - camera.z);
                        if dx * dx + dz * dz <= reach * reach {
                            self.prepare_chunk(world, gx, gy, camera, basis);
                        }
                    }
                    gy += step.max(1);
                }
            }
        }
    }

    /// Box around the flyable space: posts and rails on the four walls, a
    /// grid on the ceiling, and one on the floor where the ground is sky.
    /// A wall or grid fully outside one frustum plane is skipped whole.
    #[no_panic]
    fn prepare_fence(&mut self, world: &World, camera: Vertex, basis: &[[f32; 3]; 3]) {
        let edge = world.half();
        let top = world.ceiling;
        let posts = (2.0 * edge / FENCE_POST_SPACING) as u32;
        let rails = (top / FENCE_RAIL_SPACING) as u32;
        let (w, h) = (FENCE_POST_HALF_WIDTH, FENCE_RAIL_HALF_HEIGHT);
        // Walls: X = side or Z = side; `along` runs on the other axis.
        for (on_x, side) in [(true, -edge), (true, edge), (false, -edge), (false, edge)] {
            let at = |along: f32, y: f32| {
                if on_x {
                    [side, y, along]
                } else {
                    [along, y, side]
                }
            };
            let wall = [at(-edge, 0.0), at(edge, 0.0), at(edge, top), at(-edge, top)];
            if outside(wall, camera, basis) {
                continue;
            }
            for step in 0..=posts {
                let along = step as f32 * FENCE_POST_SPACING - edge;
                self.push_world_quad(
                    [
                        at(along - w, 0.0),
                        at(along + w, 0.0),
                        at(along + w, top),
                        at(along - w, top),
                    ],
                    camera,
                    basis,
                );
            }
            for rail in 1..=rails {
                let y = rail as f32 * FENCE_RAIL_SPACING;
                self.push_world_quad(
                    [
                        at(-edge, y - h),
                        at(edge, y - h),
                        at(edge, y + h),
                        at(-edge, y + h),
                    ],
                    camera,
                    basis,
                );
            }
        }
        self.prepare_grid(edge, top, camera, basis);
        if world.ground == world.sky {
            self.prepare_grid(edge, 0.0, camera, basis);
        }
    }

    /// Grid lines across the box at height `y`; the wall rails or tops
    /// already draw its border.
    #[no_panic]
    fn prepare_grid(&mut self, edge: f32, y: f32, camera: Vertex, basis: &[[f32; 3]; 3]) {
        let plane = [
            [-edge, y, -edge],
            [edge, y, -edge],
            [edge, y, edge],
            [-edge, y, edge],
        ];
        if outside(plane, camera, basis) {
            return;
        }
        let w = FENCE_POST_HALF_WIDTH;
        for step in 1..(2.0 * edge / CEILING_GRID_SPACING) as u32 {
            let a = step as f32 * CEILING_GRID_SPACING - edge;
            self.push_world_quad(
                [
                    [a - w, y, -edge],
                    [a + w, y, -edge],
                    [a + w, y, edge],
                    [a - w, y, edge],
                ],
                camera,
                basis,
            );
            self.push_world_quad(
                [
                    [-edge, y, a - w],
                    [edge, y, a - w],
                    [edge, y, a + w],
                    [-edge, y, a + w],
                ],
                camera,
                basis,
            );
        }
    }

    #[no_panic]
    fn push_world_quad(&mut self, corners: [[f32; 3]; 4], camera: Vertex, basis: &[[f32; 3]; 3]) {
        self.push_world_polygon(corners, camera, basis, self.fence);
    }

    /// The race course as a ribbon through the path points (a closed
    /// Catmull-Rom curve for local races, an open polyline for Journey
    /// approaches), facing the camera and widening with distance so it stays
    /// visible; the stretch into the next gate and that gate's outline
    /// stand out. Drawn two-sided.
    #[no_panic]
    fn prepare_course(
        &mut self,
        course: Course<'_>,
        world: &World,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        if let Some(track) = course.journey {
            for (index, owner) in track.gate_worlds.iter().enumerate() {
                if core::ptr::eq(*owner, world) {
                    self.prepare_course_path(
                        &Course {
                            journey: None,
                            gates: course.gates,
                            path: track.approach(index),
                            next: course.next,
                            closed: false,
                        },
                        index == course.next,
                        camera,
                        basis,
                    );
                }
            }
        } else {
            self.prepare_course_path(&course, true, camera, basis);
        }
        let active_world = course.journey.is_none_or(|track| {
            track
                .gate_worlds
                .get(course.next)
                .is_some_and(|owner| core::ptr::eq(*owner, world))
        });
        if let Some(gate) = course.gates.get(course.next).filter(|_| active_world) {
            let marker = if super::race_field::is_field(world) && gate.up[1] > 20.0 {
                course
                    .path
                    .get(gate.point)
                    .map(|center| super::world::Gate {
                        center: *center,
                        across: if dot(gate.across, gate.across) > 400.0 {
                            gate.across.map(|v| v * 0.02)
                        } else {
                            gate.across
                        },
                        up: [0.0, 0.6, 0.0],
                        through: gate.through,
                        point: gate.point,
                    })
            } else {
                None
            };
            let gate = marker.as_ref().unwrap_or(gate);
            let eye = [camera.x, camera.y, camera.z];
            let corner = |a: f32, u: f32| {
                [0, 1, 2].map(|axis| {
                    gate.center[axis] + gate.across[axis] * a * 1.15 + gate.up[axis] * u * 1.15
                })
            };
            let ring = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ];
            for (k, &a) in ring.iter().enumerate() {
                let b = ring.get(k + 1).copied().unwrap_or(ring[0]);
                self.push_ribbon(a, b, eye, (0.009, 0.18), NEXT_COLOR, true, camera, basis);
            }
        }
    }

    #[no_panic]
    fn prepare_course_path(
        &mut self,
        course: &Course<'_>,
        active: bool,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        let (gates, path) = (course.gates, course.path);
        let count = path.len();
        let eye = [camera.x, camera.y, camera.z];
        let point = |k: usize| {
            let k = if k >= count { k - count } else { k };
            path.get(k).copied().unwrap_or([0.0; 3])
        };
        // Path points from the gate before the next one up to the next one;
        // the stretch into the start gate runs from the last gate around.
        let next_point = gates.get(course.next).map_or(0, |gate| gate.point);
        let previous_point = match course.next.checked_sub(1) {
            Some(previous) => gates.get(previous).map_or(0, |gate| gate.point),
            None => gates.last().map_or(0, |gate| gate.point),
        };
        for k in 0..if course.closed {
            count
        } else {
            count.saturating_sub(1)
        } {
            // Stretch from point k to point k + 1.
            let [p0, p1, p2, p3] = [point(k + count - 1), point(k), point(k + 1), point(k + 2)];
            let into_next = if !course.closed {
                active
            } else if previous_point < next_point {
                (previous_point..next_point).contains(&k)
            } else {
                k >= previous_point || k < next_point
            };
            let color = if into_next { NEXT_COLOR } else { COURSE_COLOR };
            let mut previous = p1;
            let chord = [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]];
            let steps = ((supren_math::sqrt(dot(chord, chord)) / COURSE_PIECE) as usize + 1)
                .min(COURSE_STEPS);
            for step in 1..=steps {
                let u = step as f32 / steps as f32;
                let point = if course.closed {
                    catmull_rom(p0, p1, p2, p3, u)
                } else {
                    [0, 1, 2].map(|axis| p1[axis] + (p2[axis] - p1[axis]) * u)
                };
                self.push_ribbon(
                    previous,
                    point,
                    eye,
                    (0.006, 0.12),
                    color,
                    into_next,
                    camera,
                    basis,
                );
                previous = point;
            }
        }
    }

    /// Every real gate of the race field course as a camera-facing outline
    /// along its frame. Up close it hides inside the frame bars; far away,
    /// where the bars shrink below a pixel, it keeps the gate in sight. The
    /// next gate of a race is left to the course overlay.
    #[no_panic]
    fn prepare_field_gates(
        &mut self,
        track: &super::world::Track,
        next: Option<usize>,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        let eye = [camera.x, camera.y, camera.z];
        for (index, gate) in track.gates.iter().enumerate() {
            // Flags and hurdles time through tall virtual planes.
            if Some(index) == next || gate.up[1] > 20.0 {
                continue;
            }
            // On the bars' center lines: the bars, 10 cm thick
            // (`PIPE` in build_race_field.py), sit just outside the clear
            // opening.
            const HALF_BAR: f32 = 0.05;
            let a = 1.0 + HALF_BAR / supren_math::sqrt(dot(gate.across, gate.across)).max(0.1);
            let u = 1.0 + HALF_BAR / gate.up[1].max(0.1);
            let corner = |x: f32, y: f32| {
                [0, 1, 2].map(|axis| {
                    gate.center[axis] + gate.across[axis] * x * a + gate.up[axis] * y * u
                })
            };
            let ring = [
                corner(-1.0, -1.0),
                corner(-1.0, 1.0),
                corner(1.0, 1.0),
                corner(1.0, -1.0),
            ];
            // The bottom is open: the posts stand on the ground.
            for pair in ring.windows(2) {
                if let [a, b] = pair {
                    self.push_ribbon(
                        *a,
                        *b,
                        eye,
                        (0.006, HALF_BAR),
                        FIELD_GATE_COLOR,
                        false,
                        camera,
                        basis,
                    );
                }
            }
        }
    }

    /// Camera-facing strip from `a` to `b`: half `width.0` of the distance
    /// wide, at least `width.1` meters.
    /// With `front`, its corners are pulled toward the eye along their view
    /// rays: the same place on screen, but nearer, so it shows over course
    /// line drawn in the same place (a track doubling back over itself).
    #[no_panic]
    #[allow(clippy::too_many_arguments)]
    fn push_ribbon(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        eye: [f32; 3],
        width: (f32, f32),
        color: u16,
        front: bool,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        let along = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let mid = [0, 1, 2].map(|axis| (a[axis] + b[axis]) * 0.5 - eye[axis]);
        let side = cross(along, mid);
        let length = supren_math::sqrt(dot(side, side));
        if length < 1e-6 {
            return;
        }
        let half = |p: [f32; 3]| {
            let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
            (supren_math::sqrt(dot(d, d)) * width.0).max(width.1) / length
        };
        let (ha, hb) = (half(a), half(b));
        let offset = |p: [f32; 3], h: f32, sign: f32| {
            let corner = [0, 1, 2].map(|axis| p[axis] + side[axis] * h * sign);
            if !front {
                return corner;
            }
            // Half a meter plus 1/64 of the distance: at least two depth
            // steps out to the far plane, never more than halfway.
            let ray = [0, 1, 2].map(|axis| eye[axis] - corner[axis]);
            let distance = supren_math::sqrt(dot(ray, ray));
            let pull = (0.5 + distance / 64.0).min(distance * 0.5) / distance.max(1e-6);
            [0, 1, 2].map(|axis| corner[axis] + ray[axis] * pull)
        };
        self.push_world_polygon(
            [
                offset(a, ha, -1.0),
                offset(a, ha, 1.0),
                offset(b, hb, 1.0),
                offset(b, hb, -1.0),
            ],
            camera,
            basis,
            color,
        );
    }

    /// The world's movers posed at `clock`, those within the draw distance.
    /// A pair of glimmers points through the thin curtain even at its
    /// opaque core. Only these cues render there, never unmatched scenery.
    #[no_panic]
    fn prepare_mist_guides(
        &mut self,
        fog: &super::world::Fog,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        let thin = fog
            .axes
            .iter()
            .min_by(|a, b| dot(**a, **a).total_cmp(&dot(**b, **b)))
            .copied()
            .unwrap_or([0., 0., 1.]);
        let length = supren_math::sqrt(dot(thin, thin)).max(1e-9);
        let direction = thin.map(|v| v / length);
        let [across, up, forward] = basis.map(|axis| {
            let length = supren_math::sqrt(dot(axis, axis)).max(1e-9);
            axis.map(|v| v / length)
        });
        let position = [camera.x, camera.y, camera.z];
        let offset = [0, 1, 2].map(|k| position[k] - fog.center[k]);
        let facing = dot(direction, forward);
        // Facing across the curtain: point to its nearest edge rather
        // than losing both guides outside the view or edge-on.
        let side = if facing.abs() > 0.2 {
            facing
        } else {
            dot(offset, direction)
        };
        let sign = if side >= 0. { 1. } else { -1. };
        let horizontal = dot(direction, across) * sign * 0.9;
        let vertical = dot(direction, up) * sign * 0.9;
        let color = if fog.color >> 8 > 8 { 0x0cf } else { 0xfa0 };
        self.two_sided = true;
        for side in [-1., 1.] {
            let center = [0, 1, 2].map(|k| {
                position[k]
                    + forward[k] * 5.
                    + across[k] * (horizontal + side * 0.45)
                    + up[k] * vertical
            });
            let points = [(0., 0.22), (0.22, 0.), (0., -0.22), (-0.22, 0.)].map(|(x, y)| {
                view_space(
                    [0, 1, 2].map(|k| center[k] + across[k] * x + up[k] * y),
                    camera,
                    basis,
                )
            });
            self.clip_polygon_with_codes(points, 4, color, points.map(outcode));
        }
        self.two_sided = false;
    }

    #[no_panic]
    fn prepare_movers(&mut self, world: &World, clock: f32, camera: Vertex, basis: &[[f32; 3]; 3]) {
        for mover in world.movers {
            let pose = mover.pose(clock);
            let [x, y, z] = pose.position;
            let (dx, dy, dz) = (x - camera.x, y - camera.y, z - camera.z);
            let reach = self.far + mover.radius;
            if dx * dx + dy * dy + dz * dz > reach * reach {
                continue;
            }
            for polygon in mover.polygons {
                let count = if polygon.vertices[3] == polygon.vertices[2] {
                    3
                } else {
                    4
                };
                let corners = polygon.vertices.map(|index| {
                    let local = mover
                        .vertices
                        .get(usize::from(index))
                        .copied()
                        .unwrap_or_default();
                    view_space(pose.point(local), camera, basis)
                });
                self.clip_polygon_with_codes(corners, count, polygon.color, corners.map(outcode));
            }
            if let Some(color) = mover.water {
                self.prepare_water_cap(mover, clock, camera, basis, color);
            }
        }
    }

    /// Close the near-plane cut through water so the riverbed cannot show
    /// through the clipped surface while skimming or looking down.
    #[no_panic]
    fn prepare_water_cap(
        &mut self,
        mover: &super::movers::Mover,
        clock: f32,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
        color: u16,
    ) {
        if mover
            .water_depth(clock, [camera.x, camera.y, camera.z])
            .is_none_or(|depth| depth >= 0.)
        {
            return;
        }
        let z = NEAR * 1.001;
        let x = (WIDTH as f32 * 0.5 + 1.) / FOCAL * z;
        let y = (HEIGHT as f32 * 0.5 + 1.) / FOCAL * z;
        let corners = [
            Vertex { x: -x, y: -y, z },
            Vertex { x, y: -y, z },
            Vertex { x, y, z },
            Vertex { x: -x, y, z },
        ];
        let inverse = basis.map(|axis| {
            let scale = dot(axis, axis).max(1e-9);
            axis.map(|v| v / scale)
        });
        let depth_at = |v: Vertex| {
            let point = [
                camera.x + inverse[0][0] * v.x + inverse[1][0] * v.y + inverse[2][0] * v.z,
                camera.y + inverse[0][1] * v.x + inverse[1][1] * v.y + inverse[2][1] * v.z,
                camera.z + inverse[0][2] * v.x + inverse[1][2] * v.y + inverse[2][2] * v.z,
            ];
            mover.water_depth(clock, point).unwrap_or(-1.)
        };
        let depth = [
            depth_at(corners[0]),
            depth_at(corners[1]),
            depth_at(corners[2]),
            depth_at(corners[3]),
        ];
        let mut clipped = [Vertex { x: 0., y: 0., z }; 8];
        let mut count = 0;
        let (mut previous, mut before) = (corners[3], depth[3]);
        for (current, after) in corners.into_iter().zip(depth) {
            if (before > 0.) != (after > 0.) {
                let t = before / (before - after);
                let vertex = Vertex {
                    x: previous.x + (current.x - previous.x) * t,
                    y: previous.y + (current.y - previous.y) * t,
                    z,
                };
                if let Some(slot) = clipped.get_mut(count) {
                    *slot = vertex;
                    count += 1;
                }
            }
            if after > 0.
                && let Some(slot) = clipped.get_mut(count)
            {
                *slot = current;
                count += 1;
            }
            (previous, before) = (current, after);
        }
        let was_two_sided = self.two_sided;
        self.two_sided = true;
        let mut previous = clipped[1];
        for &current in clipped.iter().take(count).skip(2) {
            self.project([clipped[0], previous, current], color);
            previous = current;
        }
        self.two_sided = was_two_sided;
    }

    #[no_panic]
    fn push_world_polygon(
        &mut self,
        corners: [[f32; 3]; 4],
        camera: Vertex,
        basis: &[[f32; 3]; 3],
        color: u16,
    ) {
        let vertices = corners.map(|corner| view_space(corner, camera, basis));
        self.clip_polygon_with_codes(vertices, 4, color, vertices.map(outcode));
    }

    /// The high clouds within the draw distance of the camera (over and
    /// beyond the map), drifting with the wind: each hexagon a flat,
    /// downward-facing sheet of two quads.
    #[no_panic]
    fn prepare_deck(&mut self, world: &World, clock: f32, camera: Vertex, basis: &[[f32; 3]; 3]) {
        if world.enclosed {
            return;
        }
        let y = world.ceiling + DECK_ABOVE;
        let drift = wrap(clock * DECK_WIND, DECK_TILE);
        let reach = self.far;
        let tile = |value: f32| supren_math::floor(value / DECK_TILE) as i32;
        let down = [0.0, -1.0, 0.0];
        for tz in tile(camera.z - reach)..=tile(camera.z + reach) {
            for tx in tile(camera.x - drift - reach)..=tile(camera.x - drift + reach) {
                for [bx, bz, rx, rz] in DECK {
                    let x = bx + tx as f32 * DECK_TILE + drift;
                    let z = bz + tz as f32 * DECK_TILE;
                    let (dx, dz) = (x - camera.x, z - camera.z);
                    let near = (supren_math::sqrt(dx * dx + dz * dz) - rx).max(0.0);
                    if near > reach {
                        continue;
                    }
                    let [h0, h1, h2, h3, h4, h5] =
                        HEXAGON.map(|(cos, sin)| [x + cos * rx, y, z + sin * rz]);
                    if outside([h0, h1, h2, h3, h4, h5], camera, basis) {
                        continue;
                    }
                    self.push_facing([h0, h1, h2, h3], down, world.clouds, camera, basis);
                    self.push_facing([h3, h4, h5, h0], down, world.clouds, camera, basis);
                }
            }
        }
    }

    /// World quad wound so its front faces `facing`.
    #[no_panic]
    fn push_facing(
        &mut self,
        corners: [[f32; 3]; 4],
        facing: [f32; 3],
        color: u16,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        let [a, b, c, d] = corners;
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let corners = if dot(normal, facing) < 0.0 {
            [a, d, c, b]
        } else {
            corners
        };
        self.push_world_polygon(corners, camera, basis, color);
    }

    // Hot per-frame path: RAM keeps it off the shared XIP cache.
    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn prepare_chunk(
        &mut self,
        world: &World,
        gx: i32,
        gy: i32,
        camera: Vertex,
        basis: &[[f32; 3]; 3],
    ) {
        if let Some(chunk) = world.chunk(gx, gy) {
            let (x, z) = world.origin(gx, gy);
            let offset = Vertex {
                x: x - camera.x,
                y: -camera.y,
                z: z - camera.z,
            };
            if chunk.count == 0 || chunk_outside_frustum(chunk, offset, basis) {
                return;
            }
            // Project while the transformed vertex is still in registers;
            // retain camera-space vertices for polygons that need clipping.
            for ((vertex, projected), xyz) in self
                .chunk_vertices
                .iter_mut()
                .zip(self.projected_vertices.iter_mut())
                .zip(
                    world
                        .vertices
                        .iter()
                        .skip(chunk.vertex_start)
                        .take(chunk.vertex_count),
                )
            {
                let transformed = transform(*xyz, offset, basis);
                *vertex = transformed;
                *projected = project_vertex(transformed);
            }
            for polygon in world.polygons.iter().skip(chunk.start).take(chunk.count) {
                let indices = polygon.vertices.map(usize::from);
                let count = if polygon.vertices[3] == polygon.vertices[2] {
                    3
                } else {
                    4
                };
                // SAFETY: generated local indices are below chunk.vertex_count.
                let codes = indices
                    .map(|index| unsafe { self.projected_vertices.get_unchecked(index).outcode });
                if codes[0] | codes[1] | codes[2] | codes[3] == 0 {
                    // SAFETY: as above.
                    let projected = indices
                        .map(|index| unsafe { *self.projected_vertices.get_unchecked(index) });
                    // Back faces and polygons too small to show end here,
                    // before any per-polygon call. Dropping specks is the
                    // level of detail: far windows, lamps and cars vanish.
                    let [a, b, c, d] = projected.map(|vertex| vertex.xy);
                    let area = (edge(a, b, c[0] as i32, c[1] as i32)
                        + edge(a, c, d[0] as i32, d[1] as i32))
                        * FRONT_SIGN;
                    if area < MIN_AREA {
                        continue;
                    }
                    self.project_polygon(projected, count, polygon.color);
                } else {
                    // SAFETY: as above.
                    let vertices =
                        indices.map(|index| unsafe { *self.chunk_vertices.get_unchecked(index) });
                    self.clip_polygon_with_codes(vertices, count, polygon.color, codes);
                }
            }
        }
    }

    #[cfg(test)]
    #[no_panic]
    fn clip_triangle(&mut self, vertices: [Vertex; 3], color: u16) {
        let [a, b, c] = vertices;
        let vertices = [a, b, c, c];
        self.clip_polygon_with_codes(vertices, 3, color, vertices.map(outcode));
    }

    /// `count` (3 or 4) vertices are used; a triangle's fourth repeats its third.
    /// Always inlined: a standalone copy lands in flash, and the city path
    /// in `prepare_chunk` must keep running from RAM.
    #[inline(always)]
    #[no_panic]
    fn clip_polygon_with_codes(
        &mut self,
        vertices: [Vertex; 4],
        count: usize,
        color: u16,
        codes: [u8; 4],
    ) {
        let [a, b, c, d] = codes;
        if a & b & c & d != 0 {
            return;
        }
        let crossed = a | b | c | d;
        if crossed == 0 {
            self.project_polygon(
                vertices.map(|vertex| project_with_code(vertex, 0)),
                count,
                color,
            );
            return;
        }
        // A quad clipped by six planes has at most 4 + 6 = 10 vertices.
        let mut polygon = [Vertex::ZERO; 10];
        let mut output = [Vertex::ZERO; 10];
        for (dst, src) in polygon.iter_mut().zip(vertices).take(count) {
            *dst = src;
        }
        let mut len = count;
        // Clip before projection: bounded screen coordinates prevent edge overflow.
        for plane in 0..6 {
            if crossed & (1 << plane) == 0 {
                continue;
            }
            let mut count = 0;
            let Some(input) = polygon.get(..len) else {
                return;
            };
            let Some(&last) = input.last() else {
                return;
            };
            let mut previous = last;
            let mut dp = plane_distance(previous, plane);
            for &current in input {
                let dc = plane_distance(current, plane);
                if (dp >= 0.0) != (dc >= 0.0) {
                    // Opposite signs imply nonzero denominator for finite city vertices.
                    if let Some(slot) = output.get_mut(count) {
                        *slot = previous.lerp(current, dp / (dp - dc));
                        count += 1;
                    } else {
                        self.dropped += 1;
                        return;
                    }
                }
                if dc >= 0.0 {
                    if let Some(slot) = output.get_mut(count) {
                        *slot = current;
                        count += 1;
                    } else {
                        self.dropped += 1;
                        return;
                    }
                }
                previous = current;
                dp = dc;
            }
            core::mem::swap(&mut polygon, &mut output);
            len = count;
        }
        let Some(input) = polygon.get(..len) else {
            return;
        };
        let Some((&first, rest)) = input.split_first() else {
            return;
        };
        for pair in rest.windows(2) {
            let [b, c] = pair else {
                continue;
            };
            self.project([first, *b, *c], color);
        }
    }

    /// Inlined with `clip_polygon_with_codes`, for the same reason.
    #[inline(always)]
    #[no_panic]
    fn project(&mut self, vertices: [Vertex; 3], color: u16) {
        let [a, b, c] = vertices.map(|vertex| project_with_code(vertex, 0));
        self.project_polygon([a, b, c, c], 3, color);
    }

    /// Quads that rounding made non-convex fall back to their two triangles.
    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn project_polygon(&mut self, vertices: [ProjectedVertex; 4], count: usize, color: u16) {
        let xy = vertices.map(|vertex| vertex.xy);
        let depth = vertices.map(|vertex| vertex.depth);
        if count == 4 {
            let turns = [0usize, 1, 2, 3].map(|k| {
                let c = xy[(k + 2) & 3];
                edge(xy[k], xy[(k + 1) & 3], c[0] as i32, c[1] as i32)
            });
            if !(turns.iter().all(|&turn| turn > 0) || turns.iter().all(|&turn| turn < 0)) {
                let [p0, p1, p2, p3] = xy;
                let [q0, q1, q2, q3] = depth;
                self.push_polygon([p0, p1, p2, p2], [q0, q1, q2, q2], 3, color);
                self.push_polygon([p0, p2, p3, p3], [q0, q2, q3, q3], 3, color);
                return;
            }
        }
        self.push_polygon(xy, depth, count, color);
    }

    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn push_polygon(
        &mut self,
        mut xy: [[i16; 2]; 4],
        mut depth: [f32; 4],
        count: usize,
        color: u16,
    ) {
        let [a, b, c, _] = xy;
        let area = edge(a, b, c[0] as i32, c[1] as i32);
        // Back faces: Pico3D's winding shows the front with FRONT_SIGN area.
        if area == 0 || (!self.two_sided && area * FRONT_SIGN < 0) {
            return;
        }
        if area < 0 {
            // Reverse winding, keeping vertex 0 first.
            if count == 4 {
                xy.swap(1, 3);
                depth.swap(1, 3);
            } else {
                xy.swap(1, 2);
                depth.swap(1, 2);
            }
        }
        let [a, b, c, d] = xy;
        let area = edge(a, b, c[0] as i32, c[1] as i32);
        let [qa, qb, qc, _] = depth;
        let reciprocal = 1.0 / area as f32;
        let qa_step = (qa - qc) * reciprocal;
        let qb_step = (qb - qc) * reciprocal;
        let dx0 = 4 * (b[1] as i32 - c[1] as i32);
        let dx1 = 4 * (c[1] as i32 - a[1] as i32);
        let qdx = dx0 as f32 * qa_step + dx1 as f32 * qb_step;
        // A triangle's fourth vertex repeats one of its own, so min/max hold.
        let min_y = a[1].min(b[1]).min(c[1]).min(d[1]) as u32 / 4;
        let max_y = (a[1].max(b[1]).max(c[1]).max(d[1]) as u32 / 4).min(319);
        if min_y > max_y {
            return;
        }
        let first = min_y / 32;
        let last = max_y / 32;
        let polygon = ScreenPolygon {
            xy,
            qc,
            qa_step,
            qb_step,
            depth_step: (qdx * 16384.0) as i32,
            color: color.to_be_bytes(),
            count: count as u8,
        };
        if let (Some(slot), Some(band)) = (
            self.polygons.get_mut(self.len),
            self.bands.get_mut(self.len),
        ) {
            *slot = polygon;
            *band = ((1u16 << (last + 1)) - 1) & !((1u16 << first) - 1);
            self.len += 1;
        } else {
            self.dropped += 1;
        }
    }
}

/// Owned by one live session. Large buffers stay outside ActiveGame.
pub struct Scratch {
    /// Even and odd chunks; the second may be prepared on the other core.
    parts: [Part; 2],
    depth: [[u16; WIDTH]; STRIP_HEIGHT],
    /// World-up component of the view basis rows (right, up, forward);
    /// splits each row's background into sky and ground.
    view_up: [f32; 3],
    /// Sun disc center on screen; offscreen far away when behind the camera.
    sun: [f32; 2],
    /// The world's ground color, below the horizon, and its sky's.
    ground: u16,
    sky: u16,
    /// Menu preview: no boundary cage, and part of the world's draw
    /// distance: a preview looks over a whole world from above, more than
    /// the polygon capacity holds at the full distance.
    pub preview: bool,
    pub stats: FrameStats,
}
impl Scratch {
    /// Makes `this` equal to [`Scratch::EMPTY`] without a stack temporary.
    ///
    /// # Safety
    /// `this` must be valid for writes and aligned.
    #[no_panic]
    pub unsafe fn reset_in_place(this: *mut Self) {
        // SAFETY: all-zero bytes are a valid Scratch (numbers, bools and
        // arrays of them); the fields EMPTY sets differently follow.
        unsafe {
            core::ptr::write_bytes(this, 0, 1);
            let scratch = &mut *this;
            scratch.sky = SKY_COLOR;
            for part in &mut scratch.parts {
                part.fence = FENCE_COLOR;
                part.far = FAR;
            }
        }
    }

    pub const EMPTY: Self = Self {
        parts: [Part::EMPTY, Part::EMPTY],
        depth: [[0; WIDTH]; STRIP_HEIGHT],
        view_up: [0.0; 3],
        sun: [0.0; 2],
        ground: 0,
        sky: SKY_COLOR,
        preview: false,
        stats: FrameStats {
            triangles: 0,
            dropped: 0,
            prepare_us: 0,
            raster_us: 0,
            max_strip_us: 0,
            pixels: 0,
            spans: 0,
        },
    };

    /// `clock`, seconds, moves the clouds.
    #[no_panic]
    pub fn prepare(
        &mut self,
        camera: Camera,
        world: &World,
        clock: f32,
        course: Option<Course<'_>>,
    ) {
        // Host tests run in parallel; only the dual-core test shares work.
        let shared = !cfg!(test) && super::parallel::helper_ready();
        self.prepare_with(camera, world, clock, course, shared);
    }

    /// Prepares the frame; with `shared`, the odd chunks are offered to the
    /// other core, which this core takes back if it has not started them.
    /// The result is the same either way.
    #[no_panic]
    fn prepare_with(
        &mut self,
        camera: Camera,
        world: &World,
        clock: f32,
        course: Option<Course<'_>>,
        shared: bool,
    ) {
        self.stats = FrameStats::default();
        let [x, y, z] = camera.position;
        let position = Vertex { x, y, z };
        let (basis, view_up) = camera.view();
        self.view_up = view_up;
        self.sun = project_direction(SUN_DIRECTION, &basis);
        self.ground = world.ground;
        self.sky = world.sky;
        #[cfg(test)]
        if let mark @ 1.. = MARK_GROUND.load(core::sync::atomic::Ordering::Relaxed) {
            self.ground = mark;
        }
        if !world.sun {
            self.sun = [-1.0e4; 2];
        }
        let [even, odd] = &mut self.parts;
        for part in [&mut *even, &mut *odd] {
            part.len = 0;
            part.dropped = 0;
            part.far = if self.preview {
                world.far * super::preview::PREVIEW_FAR
            } else {
                world.far
            };
            part.two_sided = false;
        }
        if world.enclosed && !show_sky() {
            // All inside rock: no sky, and specks too small to draw show
            // the floor's color, not daylight.
            self.view_up = [0.0, 0.0, -1.0];
            self.sun = [-1.0e4; 2];
        }
        let fog = world
            .fogs
            .iter()
            .map(|fog| (fog, fog.opacity(camera.position)))
            .filter(|(_, opacity)| *opacity > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((fog, _)) = fog.filter(|(_, opacity)| *opacity >= 1.0) {
            // Inside a fog nothing shows: every row reads as ground, in
            // the fog's color, with no sun.
            self.view_up = [0.0, 0.0, -1.0];
            self.sun = [-1.0e4; 2];
            self.ground = fog.color;
            even.prepare_mist_guides(fog, position, &basis);
            self.stats.triangles = even.len as u32;
            return;
        }
        // SAFETY: `odd` stays borrowed here, untouched, until `finish`.
        let offer = shared
            .then(|| unsafe { super::parallel::offer_prepare(odd, world, clock, position, basis) });
        even.prepare_chunks(world, 0, position, &basis);
        even.two_sided = true;
        if !world.enclosed && !self.preview {
            even.fence = if world.sun { FENCE_COLOR } else { FENCE_NIGHT };
            even.prepare_fence(world, position, &basis);
        }
        if let Some(track) = super::race_field::track_of(world) {
            even.prepare_field_gates(track, course.map(|c| c.next), position, &basis);
        }
        if let Some(course) = course {
            even.prepare_course(course, world, position, &basis);
        }
        even.two_sided = false;
        even.prepare_movers(world, clock, position, &basis);
        if !offer.is_some_and(super::parallel::finish) {
            odd.prepare_odd(world, clock, position, &basis);
        }
        let water = world
            .movers
            .iter()
            .filter_map(|mover| {
                let color = mover.water?;
                let depth = mover.water_depth(clock, camera.position)?;
                (depth > 0.).then_some((color, (0.25 + depth * 0.1).min(0.86)))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let tint = fog
            .map(|(fog, opacity)| (fog.color, opacity))
            .into_iter()
            .chain(water)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((color, opacity)) = tint {
            let amount = (opacity * 256.0) as u32;
            self.ground = fog_color(self.ground, color, amount);
            self.sky = fog_color(self.sky, color, amount);
            self.sun = [-1.0e4; 2];
            for part in [&mut *even, &mut *odd] {
                for polygon in part.polygons.iter_mut().take(part.len) {
                    polygon.color =
                        fog_color(u16::from_be_bytes(polygon.color), color, amount).to_be_bytes();
                }
            }
        }
        self.stats.triangles = (even.len + odd.len) as u32;
        self.stats.dropped = even.dropped + odd.dropped;
    }

    /// Polygons prepared this frame.
    #[no_panic]
    pub fn polygon_count(&self) -> usize {
        self.parts[0].len + self.parts[1].len
    }

    /// Accepts arbitrary strip offsets/heights, using display-strip-sized depth scratch.
    #[no_panic]
    pub fn draw(&mut self, rows: &mut [PixelRow], window_y0: i32) {
        let mut counts = RasterCounts::default();
        let frame = Frame::new(&self.parts, self.view_up, self.sun, self.ground, self.sky);
        for (block, pixels) in rows.chunks_mut(STRIP_HEIGHT).enumerate() {
            let y0 = window_y0 + (block * STRIP_HEIGHT) as i32;
            counts.add(draw_band(&frame, pixels, &mut self.depth, y0));
        }
        self.stats.spans = self.stats.spans.wrapping_add(counts.spans);
        self.stats.pixels = self.stats.pixels.wrapping_add(counts.pixels);
    }

    /// One display strip on both cores: this core draws the top
    /// half, and the other core the bottom half if it claims it before this
    /// core gets there; otherwise this core draws both. Same pixels as
    /// [`Self::draw`].
    #[no_panic]
    pub fn draw_shared(&mut self, rows: &mut [PixelRow], window_y0: i32) {
        if rows.len() > STRIP_HEIGHT || rows.len() < 2 || !super::parallel::helper_ready() {
            self.draw(rows, window_y0);
            return;
        }
        let frame = Frame::new(&self.parts, self.view_up, self.sun, self.ground, self.sky);
        let split = rows.len() / 2;
        let (top_rows, bottom_rows) = rows.split_at_mut(split);
        let (top_depth, bottom_depth) = self.depth.split_at_mut(split);
        let bottom_y0 = window_y0 + split as i32;
        // SAFETY: `frame`, `bottom_rows` and `bottom_depth` stay borrowed
        // until `finish` returns, and nothing here touches the bottom half
        // until then unless the helper never claimed it.
        let offer = unsafe {
            super::parallel::offer(
                &frame,
                bottom_rows.as_mut_ptr(),
                bottom_depth.as_mut_ptr(),
                bottom_rows.len(),
                bottom_y0,
            )
        };
        let mut counts = draw_band(&frame, top_rows, top_depth, window_y0);
        if !super::parallel::finish(offer) {
            counts.add(draw_band(&frame, bottom_rows, bottom_depth, bottom_y0));
        }
        self.stats.spans = self.stats.spans.wrapping_add(counts.spans);
        self.stats.pixels = self.stats.pixels.wrapping_add(counts.pixels);
    }
}

/// Read-only frame data a strip is drawn from; shared by both cores.
pub(super) struct Frame<'a> {
    /// Each part's polygons and band masks.
    parts: [(&'a [ScreenPolygon], &'a [u16]); 2],
    view_up: [f32; 3],
    sun: [f32; 2],
    ground: u16,
    sky: u16,
}
impl<'a> Frame<'a> {
    /// From `Scratch` fields, borrowed apart from its depth scratch.
    #[no_panic]
    fn new(parts: &'a [Part; 2], view_up: [f32; 3], sun: [f32; 2], ground: u16, sky: u16) -> Self {
        let filled = |part: &'a Part| {
            let len = part.len.min(PART_CAPACITY);
            (
                part.polygons.get(..len).unwrap_or(&[]),
                part.bands.get(..len).unwrap_or(&[]),
            )
        };
        Self {
            parts: [filled(&parts[0]), filled(&parts[1])],
            view_up,
            sun,
            ground,
            sky,
        }
    }
}

impl RasterCounts {
    #[no_panic]
    fn add(&mut self, other: Self) {
        self.spans = self.spans.wrapping_add(other.spans);
        self.pixels = self.pixels.wrapping_add(other.pixels);
    }
}

/// Draws rows `y0..` with their depth rows, selecting all touched 32-row mask bands.
// Hot per-strip path, run by both cores: RAM keeps it off the shared XIP
// cache, and a standalone function keeps its registers apart from callers.
#[inline(never)]
#[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
#[no_panic]
pub(super) fn draw_band(
    frame: &Frame<'_>,
    rows: &mut [PixelRow],
    depth: &mut [[u16; WIDTH]],
    y0: i32,
) -> RasterCounts {
    let mut counts = RasterCounts::default();
    for (index, (row, depth)) in rows.iter_mut().zip(depth.iter_mut()).enumerate() {
        fill_background(
            row,
            y0 + index as i32,
            frame.view_up,
            frame.sun,
            frame.ground,
            frame.sky,
        );
        depth.fill(0);
    }
    let first = y0.max(0) as u32 / 32;
    let last = (y0 + rows.len() as i32 - 1).clamp(0, 319) as u32 / 32;
    let mask = if first <= last && first < 10 {
        ((1u16 << (last + 1)) - 1) & !((1u16 << first) - 1)
    } else {
        0
    };
    for (polygons, bands) in frame.parts {
        for (polygon, &band) in polygons.iter().zip(bands) {
            if band & mask != 0 {
                rasterize(polygon, rows, depth, y0, &mut counts);
            }
        }
    }
    counts
}

/// RGB444 interpolation done once per polygon, with no per-pixel fog work.
#[no_panic]
fn fog_color(from: u16, to: u16, amount: u32) -> u16 {
    let amount = amount.min(256);
    let channel = |shift: u32, mask: u16| {
        let a = u32::from((from >> shift) & mask);
        let b = u32::from((to >> shift) & mask);
        (((a * (256 - amount) + b * amount) >> 8) as u16) << shift
    };
    channel(8, 15) | channel(4, 15) | channel(0, 15)
}

/// `value` wrapped into -period/2..period/2.
#[no_panic]
fn wrap(value: f32, period: f32) -> f32 {
    value - supren_math::floor(value / period + 0.5) * period
}

#[no_panic]
fn view_space(point: [f32; 3], camera: Vertex, basis: &[[f32; 3]; 3]) -> Vertex {
    let [right, up, forward] = basis;
    let d = [
        point[0] - camera.x,
        point[1] - camera.y,
        point[2] - camera.z,
    ];
    Vertex {
        x: dot(*right, d),
        y: dot(*up, d),
        z: dot(*forward, d),
    }
}

/// Whether world-space points lie wholly outside one frustum plane.
#[no_panic]
fn outside<const N: usize>(corners: [[f32; 3]; N], camera: Vertex, basis: &[[f32; 3]; 3]) -> bool {
    corners
        .map(|corner| outcode(view_space(corner, camera, basis)))
        .iter()
        .fold(0x3f, |all, code| all & code)
        != 0
}

/// Sky above the horizon, ground color below: the infinite ground plane
/// the dropped flat grass was part of. A pixel shows ground when its view
/// ray points down: `right.y * x + up.y * y + forward.y < 0` in camera space.
/// Inlined into `draw_band`, so it runs from RAM with it.
#[inline(always)]
#[no_panic]
fn fill_background(
    row: &mut PixelRow,
    screen_y: i32,
    view_up: [f32; 3],
    sun: [f32; 2],
    ground: u16,
    sky: u16,
) {
    let [right_y, up_y, forward_y] = view_up;
    // World-up component of the ray through this row's center column.
    let center = up_y * (160.0 - (screen_y as f32 + 0.5)) / FOCAL + forward_y;
    let sky = sky.to_be_bytes();
    let ground = ground.to_be_bytes();
    if right_y.abs() < 1e-6 {
        supren_render::raw_pixels::fill_row(row, 0, WIDTH, if center < 0.0 { ground } else { sky });
        fill_sun(row, screen_y, sun);
        return;
    }
    // Column where the ray is level; ground lies on the side where the
    // ray tilts down.
    // Pixels left of it (centers at x + 0.5) number ceil(boundary).
    let boundary = (119.5 - center * FOCAL / right_y).clamp(0.0, WIDTH as f32);
    let floor = boundary as usize;
    let level = floor + usize::from((floor as f32) < boundary);
    let (left, right) = if right_y > 0.0 {
        (ground, sky)
    } else {
        (sky, ground)
    };
    supren_render::raw_pixels::fill_row(row, 0, level.min(WIDTH), left);
    supren_render::raw_pixels::fill_row(row, level.min(WIDTH), WIDTH, right);
    fill_sun(row, screen_y, sun);
}

/// Sun disc span on this row. The sun sits above the horizon, so the disc
/// always lands on sky.
#[inline(always)]
#[no_panic]
fn fill_sun(row: &mut PixelRow, screen_y: i32, sun: [f32; 2]) {
    let dy = screen_y as f32 + 0.5 - sun[1];
    let reach = SUN_RADIUS * SUN_RADIUS - dy * dy;
    if reach <= 0.0 {
        return;
    }
    let half = supren_math::sqrt(reach);
    let start = (sun[0] - half).clamp(0.0, WIDTH as f32) as usize;
    let end = (sun[0] + half).clamp(0.0, WIDTH as f32) as usize;
    supren_render::raw_pixels::fill_row(row, start, end, SUN_COLOR.to_be_bytes());
}

/// Screen position of a world direction at infinity; far offscreen when it
/// points behind the camera.
#[no_panic]
fn project_direction(direction: [f32; 3], basis: &[[f32; 3]; 3]) -> [f32; 2] {
    let [right, up, forward] = basis;
    let z = dot(*forward, direction);
    if z <= 0.05 {
        return [-1000.0, -1000.0];
    }
    [
        120.0 + FOCAL * dot(*right, direction) / z,
        160.0 - FOCAL * dot(*up, direction) / z,
    ]
}

#[no_panic]
fn project_vertex(v: Vertex) -> ProjectedVertex {
    let outcode = outcode(v);
    if outcode != 0 {
        return ProjectedVertex {
            outcode,
            ..ProjectedVertex::ZERO
        };
    }
    project_with_code(v, outcode)
}

#[no_panic]
fn project_with_code(v: Vertex, outcode: u8) -> ProjectedVertex {
    let reciprocal = 1.0 / v.z;
    ProjectedVertex {
        xy: [
            ((120.0 + FOCAL * v.x * reciprocal) * 4.0).clamp(0.0, 960.0) as i16,
            ((160.0 - FOCAL * v.y * reciprocal) * 4.0).clamp(0.0, 1280.0) as i16,
        ],
        depth: reciprocal * DEPTH_SCALE,
        outcode,
    }
}

#[no_panic]
fn transform(xyz: [i16; 3], offset: Vertex, basis: &[[f32; 3]; 3]) -> Vertex {
    let [x, y, z] = xyz;
    let d = [
        x as f32 / UNITS[0] + offset.x,
        y as f32 / UNITS[1] + offset.y,
        z as f32 / UNITS[2] + offset.z,
    ];
    let [right, up, forward] = basis;
    Vertex {
        x: dot(*right, d),
        y: dot(*up, d),
        z: dot(*forward, d),
    }
}

#[inline(always)]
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
fn chunk_outside_frustum(chunk: &Chunk, offset: Vertex, basis: &[[f32; 3]; 3]) -> bool {
    let [lx, ly, lz] = chunk.lower;
    let [ux, uy, uz] = chunk.upper;
    let hx = (ux as f32 - lx as f32) * (0.5 / UNITS[0]);
    let hy = (uy as f32 - ly as f32) * (0.5 / UNITS[1]);
    let hz = (uz as f32 - lz as f32) * (0.5 / UNITS[2]);
    let dx = (lx as f32 + ux as f32) * (0.5 / UNITS[0]) + offset.x;
    let dy = (ly as f32 + uy as f32) * (0.5 / UNITS[1]) + offset.y;
    let dz = (lz as f32 + uz as f32) * (0.5 / UNITS[2]) + offset.z;
    let d = [dx, dy, dz];
    let [right, up, forward] = basis;
    let center = Vertex {
        x: dot(*right, d),
        y: dot(*up, d),
        z: dot(*forward, d),
    };
    // Box half-extent projected onto each view axis.
    let h = [hx, hy, hz];
    let rx = dot(right.map(f32::abs), h);
    let ry = dot(up.map(f32::abs), h);
    let rz = dot(forward.map(f32::abs), h);
    let plane_radii = [rz, rz, rx + 0.75 * rz, rx + 0.75 * rz, rz + ry, rz + ry];
    for (plane, radius) in plane_radii.into_iter().enumerate() {
        // Small margin covers floating-point rounding at frustum boundaries.
        if plane_distance(center, plane as u8) + radius < -0.01 {
            return true;
        }
    }
    false
}

#[no_panic]
fn outcode(v: Vertex) -> u8 {
    let mut mask = 0;
    for plane in 0..6 {
        mask |= u8::from(plane_distance(v, plane) < 0.0) << plane;
    }
    mask
}

#[no_panic]
fn plane_distance(v: Vertex, plane: u8) -> f32 {
    match plane {
        0 => v.z - NEAR,
        1 => FAR - v.z,
        2 => v.z * 0.75 + v.x,
        3 => v.z * 0.75 - v.x,
        4 => v.z + v.y,
        _ => v.z - v.y,
    }
}
#[no_panic]
fn edge(a: [i16; 2], b: [i16; 2], x: i32, y: i32) -> i32 {
    (b[0] as i32 - a[0] as i32) * (y - a[1] as i32)
        - (b[1] as i32 - a[1] as i32) * (x - a[0] as i32)
}
// Inlined into `draw_band`, so it runs from RAM with it.
#[inline(always)]
#[no_panic]
fn rasterize(
    t: &ScreenPolygon,
    rows: &mut [PixelRow],
    depth: &mut [[u16; WIDTH]],
    y0: i32,
    counts: &mut RasterCounts,
) {
    let [a, b, c, d] = t.xy;
    let qc = t.qc;
    let top = a[1].min(b[1]).min(c[1]).min(d[1]) as i32;
    let bottom = a[1].max(b[1]).max(c[1]).max(d[1]) as i32;
    let min_y = ((top + 1) / 4).max(y0).max(0);
    let max_y = ((bottom + 1) / 4 - 1)
        .min(y0 + rows.len() as i32 - 1)
        .min(319);
    if min_y > max_y {
        return;
    }
    // SAFETY: projection clips coordinates to viewport, rejects zero area,
    // orients winding positively and keeps quads strictly convex. min_y/max_y
    // select pixel centers in [top, bottom), with nonempty range.
    let mut spans =
        unsafe { super::spans::PolygonSpans::new(t.xy, usize::from(t.count), min_y * 4 + 2) };
    let mut depths = super::depth::Depth::new(t.depth_step);
    let qa_step = t.qa_step;
    let qb_step = t.qb_step;
    // Local copy: pixel stores could otherwise force a reload per pixel.
    let color = t.color;
    let dx0 = 4 * (b[1] as i32 - c[1] as i32);
    let dx1 = 4 * (c[1] as i32 - a[1] as i32);
    let mut sample_y = min_y * 4 + 2;
    // Exact edge weights at column zero. Advance rows with integer additions;
    // move to first covered pixel before converting weights to float.
    let mut weights = [
        edge(b, c, 2, sample_y),
        edge(c, a, 2, sample_y),
        edge(a, b, 2, sample_y),
    ];
    let dy = [
        4 * (c[0] as i32 - b[0] as i32),
        4 * (a[0] as i32 - c[0] as i32),
        4 * (b[0] as i32 - a[0] as i32),
    ];
    let start = (min_y - y0) as usize;
    let count = (max_y - min_y + 1) as usize;
    for (row, zrow) in rows
        .iter_mut()
        .zip(depth.iter_mut())
        .skip(start)
        .take(count)
    {
        let (left, right) = spans.bounds(sample_y);
        if left < right {
            // Host tests only: pose-determined, so host counts equal hardware.
            if cfg!(test) {
                counts.spans = counts.spans.wrapping_add(1);
                counts.pixels = counts.pixels.wrapping_add((right - left) as u32);
            }
            // Evaluate at first covered pixel. Bounding-box extrapolation and
            // skipped-distance multiplication can cancel huge terms on skinny
            // triangles. Here edge weights are nonnegative and bounded by area.
            let left = left as i32;
            let value = qc
                + (weights[0] + left * dx0) as f32 * qa_step
                + (weights[1] + left * dx1) as f32 * qb_step;
            depths.start((value * 16384.0) as i32);
            let left = left as usize;
            for x in left..right {
                // SAFETY: PolygonSpans bounds clamp to 0..WIDTH.
                let z = unsafe { zrow.get_unchecked_mut(x) };
                let candidate = depths.next();
                if candidate > *z {
                    *z = candidate;
                    supren_render::raw_pixels::write_color_bytes(row, x, color);
                }
            }
        }
        spans.advance();
        sample_y += 4;
        for (weight, step) in weights.iter_mut().zip(dy) {
            *weight += step;
        }
    }
}

#[cfg(test)]
fn screen_triangle(xy: [[i16; 2]; 3], depth: [f32; 3], color: [u8; 2]) -> ScreenPolygon {
    let [a, b, c] = xy;
    let [qa, qb, qc] = depth;
    screen_polygon([a, b, c, c], [qa, qb, qc, qc], 3, color)
}

/// Same plane setup as `push_polygon`, without its winding/convexity handling.
#[cfg(test)]
fn screen_polygon(xy: [[i16; 2]; 4], depth: [f32; 4], count: u8, color: [u8; 2]) -> ScreenPolygon {
    let [a, b, c, _] = xy;
    let reciprocal = 1.0 / edge(a, b, c[0] as i32, c[1] as i32) as f32;
    let [qa, qb, qc, _] = depth;
    let qa_step = (qa - qc) * reciprocal;
    let qb_step = (qb - qc) * reciprocal;
    let dx0 = 4 * (b[1] as i32 - c[1] as i32);
    let dx1 = 4 * (c[1] as i32 - a[1] as i32);
    let depth_step = ((dx0 as f32 * qa_step + dx1 as f32 * qb_step) * 16384.0) as i32;
    ScreenPolygon {
        xy,
        qc,
        qa_step,
        qb_step,
        depth_step,
        color,
        count,
    }
}

#[cfg(test)]
mod tests {

    extern crate std;
    use super::*;
    use std::{boxed::Box, vec, vec::Vec};

    fn scratch() -> Box<Scratch> {
        Box::new(Scratch::EMPTY)
    }

    fn city() -> &'static World {
        super::super::worlds::find("CITY").unwrap()
    }

    /// At any field of view, the sky fill's horizon passes through where
    /// level directions project.
    #[test]
    fn skimming_rising_water_does_not_expose_the_riverbed() {
        let world = super::super::worlds::find("JOURNEY CANYON").unwrap();
        let water = world
            .movers
            .iter()
            .find(|mover| mover.water.is_some())
            .unwrap();
        let mut scratch = scratch();
        let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        for clock in [6., 16., 26., 36.] {
            let level = water.pose(clock).position[1] + 1.;
            for focal in [120., 240.] {
                for angle in [60_f32.to_radians(), 90_f32.to_radians()] {
                    let (s, c) = angle.sin_cos();
                    scratch.prepare(
                        Camera {
                            position: [62., level + 0.301, 18.],
                            basis: [[1., 0., 0.], [0., c, -s], [0., -s, -c]],
                            focal,
                        },
                        world,
                        clock,
                        None,
                    );
                    scratch.draw(&mut rows, 0);
                    let color = water.water.unwrap().to_be_bytes();
                    for (y, row) in rows.iter().enumerate().skip(HEIGHT / 2) {
                        for x in WIDTH / 4..WIDTH * 3 / 4 {
                            let pixel = supren_render::raw_pixels::read_color_bytes(row, x);
                            assert_eq!(
                                pixel, color,
                                "riverbed visible at {x},{y}, clock={clock}, focal={focal}, angle={angle}"
                            );
                        }
                    }
                    assert_eq!(scratch.stats.dropped, 0);
                }
            }
        }
    }

    #[test]
    fn underwater_camera_keeps_geometry_with_a_blue_tint() {
        let world = super::super::worlds::find("JOURNEY CANYON").unwrap();
        let water = world
            .movers
            .iter()
            .find(|mover| mover.water.is_some())
            .unwrap();
        let mut scratch = scratch();
        let camera = Camera {
            position: [62., 5., 18.],
            basis: [[1., 0., 0.], [0., 1., 0.], [0., 0., -1.]],
            focal: 120.,
        };
        scratch.prepare(camera, world, 6., None);
        let flooded_sky = scratch.sky;
        assert!(scratch.polygon_count() > 0);
        let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        scratch.draw(&mut rows, 0);
        let colors = rows
            .iter()
            .flat_map(|row| row.iter().copied())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            colors.len() > 3,
            "underwater view became a featureless fill"
        );

        scratch.prepare(camera, world, 36., None);
        assert_ne!(flooded_sky, scratch.sky);
        assert!(water.water_depth(6., camera.position).unwrap() > 0.);
        assert!(water.water_depth(36., camera.position).unwrap() < 0.);
    }

    #[test]
    fn opaque_mist_keeps_exit_glimmers_visible() {
        let world = super::super::worlds::find("JOURNEY CANYON").unwrap();
        let fog = &world.fogs[0];
        let mut scratch = scratch();
        let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        for basis in [
            [[1., 0., 0.], [0., 1., 0.], [0., 0., -1.]],
            [[0., 0., 1.], [0., 1., 0.], [1., 0., 0.]],
            [[1., 0., 0.], [0., 0., 1.], [0., 1., 0.]],
        ] {
            for focal in [120., 240.] {
                scratch.prepare(
                    Camera {
                        position: fog.center,
                        basis,
                        focal,
                    },
                    world,
                    0.,
                    None,
                );
                assert!(
                    scratch.polygon_count() > 0,
                    "opaque crossing lost its guide lights"
                );
                scratch.draw(&mut rows, 0);
                assert!(
                    crate::plugin::test_rows::pixels(&rows)
                        .any(|pixel| pixel != fog.color.to_be_bytes())
                );
            }
        }
    }

    #[test]
    fn sky_horizon_follows_field_of_view() {
        let (sp, cp) = supren_math::sincos(0.2);
        let (sr, cr) = supren_math::sincos(0.3);
        let (right, up) = ([1.0, 0.0, 0.0], [0.0, cp, -sp]);
        let basis = [
            [0, 1, 2].map(|axis| right[axis] * cr + up[axis] * sr),
            [0, 1, 2].map(|axis| up[axis] * cr - right[axis] * sr),
            [0.0, -sp, -cp],
        ];
        for focal in [FOCAL, 120.0, 70.0] {
            let camera = Camera {
                position: [0.0; 3],
                basis,
                focal,
            };
            let (projecting, view_up) = camera.view();
            for d in [[0.3, 0.0, -1.0], [-0.4, 0.0, -1.0]] {
                let [sx, sy] = project_direction(d, &projecting);
                let mut row = [[0u8; 3]; (WIDTH) / 2];
                fill_background(&mut row, sy as i32, view_up, [-1e3, -1e3], 0, SKY_COLOR);
                let level = (0..WIDTH)
                    .position(|x| {
                        supren_render::raw_pixels::read_rgb444(&row, x)
                            != supren_render::raw_pixels::read_rgb444(&row, 0)
                    })
                    .unwrap();
                assert!(
                    (level as f32 - sx).abs() < 3.0,
                    "focal {focal}: horizon at {level}, direction at {sx}"
                );
            }
        }
    }

    #[test]
    fn clipped_vertices_stay_inside_view_and_depth_range() {
        let mut scratch = scratch();
        scratch.parts[0].clip_triangle(
            [
                Vertex {
                    x: -5.0,
                    y: 2.0,
                    z: 0.1,
                },
                Vertex {
                    x: 5.0,
                    y: -2.0,
                    z: 3.0,
                },
                Vertex {
                    x: 0.0,
                    y: 5.0,
                    z: 2.0,
                },
            ],
            0x0fff,
        );
        assert!(scratch.parts[0].len > 0);
        for t in &scratch.parts[0].polygons[..scratch.parts[0].len] {
            // Recover vertex depths: plane through C with stored slopes.
            let [a, b, c, _] = t.xy;
            let area = edge(a, b, c[0] as i32, c[1] as i32) as f32;
            let depth = [t.qc + t.qa_step * area, t.qc + t.qb_step * area, t.qc];
            for ([x, y], q) in t.xy.into_iter().zip(depth) {
                assert!((0..=960).contains(&x) && (0..=1280).contains(&y));
                assert!(q.is_finite() && q > 0.0 && q <= 65535.1);
            }
        }
        scratch.parts[0].len = 0;
        scratch.parts[0].clip_triangle(
            [Vertex {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            }; 3],
            0x0fff,
        );
        assert_eq!(scratch.parts[0].len, 0);
    }

    #[test]
    fn depth_is_order_independent_and_varies_across_triangle() {
        let mut scratch = scratch();
        let base = [[0, 0], [960, 0], [0, 1280]];
        let far = screen_triangle(base, [1000.0; 3], 0x0f00u16.to_be_bytes());
        let near = screen_triangle(base, [2000.0, 500.0, 2000.0], 0x00f0u16.to_be_bytes());
        let mut first = vec![[[0u8; 3]; (WIDTH) / 2]; 32];
        let mut second = first.clone();
        scratch.parts[0].polygons[0] = far;
        scratch.parts[0].polygons[1] = near;
        scratch.parts[0].bands[..2].fill(1023);
        scratch.parts[0].len = 2;
        scratch.draw(&mut first, 0);
        scratch.parts[0].polygons[0] = near;
        scratch.parts[0].polygons[1] = far;
        scratch.draw(&mut second, 0);
        assert_eq!(first, second);
        assert_eq!(
            supren_render::raw_pixels::read_color_bytes(&first[4], 20),
            near.color
        );
        assert_eq!(
            supren_render::raw_pixels::read_color_bytes(&first[4], 190),
            far.color
        );
    }

    #[test]
    fn fixed_depth_covers_near_far_limits_and_both_slopes() {
        for depths in [
            [65535.0; 3],
            [DEPTH_SCALE / FAR; 3],
            [65535.0, DEPTH_SCALE / FAR, 65535.0],
            [DEPTH_SCALE / FAR, 65535.0, DEPTH_SCALE / FAR],
        ] {
            let triangle = screen_triangle([[0, 0], [960, 0], [0, 1280]], depths, [0x0f, 0xff]);
            for y0 in (0..HEIGHT).step_by(STRIP_HEIGHT) {
                let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; STRIP_HEIGHT];
                let mut depth = [[0u16; WIDTH]; STRIP_HEIGHT];
                rasterize(
                    &triangle,
                    &mut rows,
                    &mut depth,
                    y0 as i32,
                    &mut RasterCounts::default(),
                );
                for (dy, (pixels, zs)) in rows.iter().zip(&depth).enumerate() {
                    for (x, &z) in zs.iter().enumerate() {
                        let pixel = supren_render::raw_pixels::read_color_bytes(pixels, x);
                        if pixel == [0; 2] {
                            continue;
                        }
                        let u = (x as f64 + 0.5) / WIDTH as f64;
                        let v = (y0 as f64 + dy as f64 + 0.5) / HEIGHT as f64;
                        let [a, b, c] = depths.map(f64::from);
                        let expected = (a * (1.0 - u - v) + b * u + c * v) as u16;
                        assert!(
                            z.abs_diff(expected) <= 2,
                            "depth={depths:?} x={x} y={} got={z} expected={expected}",
                            y0 + dy
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn journey_checkpoint_draws_without_a_local_course_path() {
        let world = super::super::worlds::find("JOURNEY CAVES").unwrap();
        let track = &world.tracks[0];
        let gate = &track.gates[0];
        let unit = |axis: [f32; 3]| {
            let length = supren_math::sqrt(dot(axis, axis));
            axis.map(|value| value / length)
        };
        let camera = Camera {
            position: [0, 1, 2].map(|axis| gate.center[axis] - gate.through[axis] * 10.),
            basis: [unit(gate.across), unit(gate.up), gate.through],
            focal: 120.,
        };
        let mut scratch = scratch();
        scratch.prepare(camera, world, 0., None);
        let scenery = scratch.stats.triangles;
        scratch.prepare(
            camera,
            world,
            0.,
            Some(Course {
                journey: None,
                gates: core::slice::from_ref(gate),
                path: &[],
                next: 0,
                closed: false,
            }),
        );
        assert!(
            scratch.stats.triangles > scenery,
            "checkpoint ring was omitted"
        );
    }

    #[test]
    fn journey_draws_future_sections_only_in_their_world() {
        let home = super::super::worlds::find("JOURNEY CITY").unwrap();
        let track = home
            .tracks
            .iter()
            .find(|track| track.name == "GRAND JOURNEY")
            .unwrap();
        let owner = super::super::worlds::find("JOURNEY CANYON").unwrap();
        let next = track
            .gate_worlds
            .iter()
            .position(|world| core::ptr::eq(*world, owner))
            .unwrap();
        let gate = &track.gates[next];
        let unit = |v: [f32; 3]| {
            let length = supren_math::sqrt(dot(v, v));
            v.map(|n| n / length)
        };
        let camera = Camera {
            position: [0, 1, 2].map(|axis| gate.center[axis] - gate.through[axis] * 10.),
            basis: [unit(gate.across), unit(gate.up), gate.through],
            focal: 120.,
        };
        let mut scratch = scratch();
        scratch.prepare(
            camera,
            owner,
            3.,
            Some(Course {
                journey: Some(track),
                gates: track.gates,
                path: track.path,
                next,
                closed: false,
            }),
        );
        assert!(
            scratch.parts.iter().any(|part| part.polygons[..part.len]
                .iter()
                .any(|polygon| polygon.color == COURSE_COLOR.to_be_bytes())),
            "future path sections were omitted"
        );
        scratch.parts[0].len = 0;
        scratch.parts[1].len = 0;
        let unrelated = super::super::worlds::find("MOUNTAINS").unwrap();
        scratch.parts[0].prepare_course(
            Course {
                journey: Some(track),
                gates: track.gates,
                path: track.path,
                next,
                closed: false,
            },
            unrelated,
            Vertex {
                x: camera.position[0],
                y: camera.position[1],
                z: camera.position[2],
            },
            &camera.basis,
        );
        assert_eq!(scratch.parts[0].len, 0, "another world's path was drawn");
    }

    #[test]
    fn journey_approaches_fit_render_capacity() {
        let mut scratch = scratch();
        let unit = |v: [f32; 3]| {
            let length = supren_math::sqrt(dot(v, v));
            v.map(|component| component / length)
        };
        for home in super::super::worlds::ALL {
            for track in home
                .tracks
                .iter()
                .filter(|track| !track.gate_worlds.is_empty())
            {
                for (index, (gate, owner)) in track.gates.iter().zip(track.gate_worlds).enumerate()
                {
                    let path = track.approach(index);
                    for &position in path {
                        scratch.prepare(
                            Camera {
                                position,
                                basis: [unit(gate.across), unit(gate.up), gate.through],
                                focal: 120.,
                            },
                            owner,
                            3.,
                            Some(Course {
                                journey: Some(track),
                                gates: track.gates,
                                path: track.path,
                                next: index,
                                closed: false,
                            }),
                        );
                        assert_eq!(
                            scratch.stats.dropped, 0,
                            "{} approach {index} overflows renderer at {position:?}",
                            track.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn strip_partition_does_not_change_frame() {
        let mut scratch = scratch();
        scratch.prepare(Camera::orbit(6000, city()), city(), 6.0, None);
        let mut a = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        let mut b = a.clone();
        scratch.draw(&mut a, 0);
        let whole = scratch.stats.pixels;
        scratch.stats.pixels = 0;
        for (i, rows) in b.chunks_mut(17).enumerate() {
            scratch.draw(rows, (i * 17) as i32);
        }
        assert_eq!(a, b);
        assert!(whole >= (WIDTH * HEIGHT) as u32 / 2, "pixels={whole}");
        assert_eq!(scratch.stats.pixels, whole);
    }

    fn reference_clip(scratch: &mut Scratch, vertices: [Vertex; 3], color: u16) {
        let mut polygon = [Vertex::ZERO; 10];
        let mut output = [Vertex::ZERO; 10];
        for (dst, src) in polygon.iter_mut().zip(vertices) {
            *dst = src;
        }
        let mut len = 3;
        // Clip before projection: bounded screen coordinates prevent edge overflow.
        for plane in 0..6 {
            let mut count = 0;
            let Some(input) = polygon.get(..len) else {
                return;
            };
            let Some(&last) = input.last() else {
                return;
            };
            let mut previous = last;
            let mut dp = plane_distance(previous, plane);
            for &current in input {
                let dc = plane_distance(current, plane);
                if (dp >= 0.0) != (dc >= 0.0) {
                    // Opposite signs imply nonzero denominator for finite city vertices.
                    if let Some(slot) = output.get_mut(count) {
                        *slot = previous.lerp(current, dp / (dp - dc));
                        count += 1;
                    } else {
                        scratch.stats.dropped += 1;
                        return;
                    }
                }
                if dc >= 0.0 {
                    if let Some(slot) = output.get_mut(count) {
                        *slot = current;
                        count += 1;
                    } else {
                        scratch.stats.dropped += 1;
                        return;
                    }
                }
                previous = current;
                dp = dc;
            }
            core::mem::swap(&mut polygon, &mut output);
            len = count;
        }
        let Some(input) = polygon.get(..len) else {
            return;
        };
        let Some((&first, rest)) = input.split_first() else {
            return;
        };
        for pair in rest.windows(2) {
            let [b, c] = pair else {
                continue;
            };
            scratch.parts[0].project([first, *b, *c], color);
        }
    }

    #[test]
    fn clipping_fast_paths_match_full_clipping() {
        let mut fast = scratch();
        let mut reference = scratch();
        let mut seed = 17u32;
        for _ in 0..4000 {
            let vertices = core::array::from_fn(|_| {
                let mut next = || {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 8) as f32 / 16777216.0
                };
                Vertex {
                    x: next() * 120.0 - 60.0,
                    y: next() * 120.0 - 60.0,
                    z: next() * 100.0 - 10.0,
                }
            });
            fast.parts[0].len = 0;
            reference.parts[0].len = 0;
            fast.parts[0].clip_triangle(vertices, 0x0fff);
            reference_clip(&mut reference, vertices, 0x0fff);
            assert_eq!(fast.parts[0].len, reference.parts[0].len);
            for (a, b) in fast.parts[0].polygons[..fast.parts[0].len]
                .iter()
                .zip(&reference.parts[0].polygons[..reference.parts[0].len])
            {
                assert_eq!(a.xy, b.xy);
                assert_eq!(a.qc, b.qc);
                assert_eq!(a.qa_step, b.qa_step);
                assert_eq!(a.qb_step, b.qb_step);
                assert_eq!(a.depth_step, b.depth_step);
            }
        }
    }

    #[test]
    fn background_splits_sky_and_ground_at_the_horizon() {
        let sky = SKY_COLOR.to_be_bytes();
        let ground_color = 0x174;
        let ground = u16::to_be_bytes(ground_color);
        let mut row = [[0u8; 3]; (WIDTH) / 2];
        // Level: horizon between rows 159 and 160.
        let level = [0.0, 1.0, 0.0];
        fill_background(&mut row, 159, level, [-1000.0; 2], ground_color, SKY_COLOR);
        assert!((0..WIDTH).all(|x| supren_render::raw_pixels::read_color_bytes(&row, x) == sky));
        fill_background(&mut row, 160, level, [-1000.0; 2], ground_color, SKY_COLOR);
        assert!((0..WIDTH).all(|x| supren_render::raw_pixels::read_color_bytes(&row, x) == ground));
        // Rolled 90 degrees right: world up is screen left, so the right
        // half of every row is ground.
        let rolled = [-1.0, 0.0, 0.0];
        for y in [0, 160, 319] {
            fill_background(&mut row, y, rolled, [-1000.0; 2], ground_color, SKY_COLOR);
            assert!(
                (0..120).all(|x| supren_render::raw_pixels::read_color_bytes(&row, x) == sky),
                "row {y}"
            );
            assert!(
                (120..WIDTH)
                    .all(|x| supren_render::raw_pixels::read_color_bytes(&row, x) == ground),
                "row {y}"
            );
        }
    }

    #[test]
    fn imported_bounds_enclose_every_chunk_vertex() {
        for world in super::super::worlds::ALL {
            assert_eq!(world.chunks.len(), world.size * world.size);
            for chunk in world.chunks {
                assert!(chunk.vertex_count <= super::MAX_CHUNK_VERTICES);
                for xyz in world
                    .vertices
                    .iter()
                    .skip(chunk.vertex_start)
                    .take(chunk.vertex_count)
                {
                    for ((&value, &lower), &upper) in xyz.iter().zip(&chunk.lower).zip(&chunk.upper)
                    {
                        assert!((lower..=upper).contains(&value));
                    }
                }
                for polygon in world.polygons.iter().skip(chunk.start).take(chunk.count) {
                    for index in polygon.vertices {
                        assert!((index as usize) < chunk.vertex_count);
                    }
                }
            }
        }
    }

    #[test]
    fn fast_chunk_cull_never_rejects_a_corner_visible_to_old_test() {
        for world in super::super::worlds::ALL {
            for step in 0..48 {
                let camera = Camera::orbit(step * 1000, world);
                let [camera_x, camera_y, camera_z] = camera.position;
                for gx in 0..world.size as i32 {
                    for gy in 0..world.size as i32 {
                        let Some(chunk) = world.chunk(gx, gy).filter(|c| c.count > 0) else {
                            continue;
                        };
                        let (x, z) = world.origin(gx, gy);
                        let offset = Vertex {
                            x: x - camera_x,
                            y: -camera_y,
                            z: z - camera_z,
                        };
                        let mut old_outside = 0x3f;
                        for x in [chunk.lower[0], chunk.upper[0]] {
                            for y in [chunk.lower[1], chunk.upper[1]] {
                                for z in [chunk.lower[2], chunk.upper[2]] {
                                    old_outside &=
                                        outcode(transform([x, y, z], offset, &camera.basis));
                                }
                            }
                        }
                        if old_outside == 0 {
                            assert!(!chunk_outside_frustum(chunk, offset, &camera.basis));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn orbit_fits_capacity_in_every_world() {
        for world in super::super::worlds::ALL {
            if super::super::race_field::is_field(world) {
                for index in 0..world.tracks.len() {
                    orbit_fits_capacity(super::super::race_field::scene(world, index));
                }
            } else {
                orbit_fits_capacity(world);
            }
        }
    }

    fn orbit_fits_capacity(world: &World) {
        let mut scratch = scratch();
        let mut peak = 0;
        // Overdraw is pose-determined, so host counts match hardware runs.
        let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        let (mut pixels, mut pixels_max, mut spans, mut drawn) = (0u64, 0u32, 0u64, 0u64);
        let mut spans_max = 0;
        for (frame, time) in (0..1440).map(|frame| (frame, frame * 1000 / 30)) {
            scratch.prepare(
                Camera::orbit(time, world),
                world,
                time as f32 / 1000.0,
                None,
            );
            peak = peak.max(scratch.polygon_count());
            assert_eq!(
                scratch.stats.dropped,
                0,
                "at {time} ms, {} triangles",
                scratch.polygon_count()
            );
            // Sparse race equipment can disappear below a pixel at distance;
            // dense scenery must remain populated at every pose.
            assert!(
                super::super::race_field::is_field(world) || scratch.polygon_count() > 10,
                "{} at {time} ms",
                world.name
            );
            if frame % 10 == 0 {
                scratch.draw(&mut rows, 0);
                pixels += u64::from(scratch.stats.pixels);
                pixels_max = pixels_max.max(scratch.stats.pixels);
                spans += u64::from(scratch.stats.spans);
                spans_max = spans_max.max(scratch.stats.spans);
                drawn += 1;
                // Optional raw RGB444 frames for before/after image comparison.
                if frame % 30 == 0
                    && let Ok(dir) = std::env::var("DRONE_FRAMES_DIR")
                {
                    let bytes: Vec<u8> =
                        crate::plugin::test_rows::pixels(&rows).flatten().collect();
                    let name = world.name;
                    std::fs::write(std::format!("{dir}/{name}{frame:04}.raw"), bytes).unwrap();
                }
            }
        }
        assert!(peak > 10, "{} orbit never sees its geometry", world.name);
        let screen = (WIDTH * HEIGHT) as u64;
        std::println!(
            "{} orbit peak={peak}; scratch={} bytes; screen triangle={} bytes; \
             overdraw_x100 avg={} max={}; spans avg={} max={spans_max}",
            world.name,
            core::mem::size_of::<Scratch>(),
            core::mem::size_of::<ScreenPolygon>(),
            pixels * 100 / drawn / screen,
            u64::from(pixels_max) * 100 / screen,
            spans / drawn,
        );
        // Optional deterministic preview, generated from exactly firmware renderer.
        if let Ok(path) = std::env::var("DRONE_PREVIEW_PPM") {
            scratch.prepare(Camera::orbit(6000, world), world, 6.0, None);
            let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
            scratch.draw(&mut rows, 0);
            let mut image: Vec<u8> = std::format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
            for row in rows {
                for x in 0..WIDTH {
                    let color =
                        u16::from_be_bytes(supren_render::raw_pixels::read_color_bytes(&row, x));
                    image.extend_from_slice(&[
                        ((color >> 8) * 17) as u8,
                        (((color >> 4) & 15) * 17) as u8,
                        ((color & 15) * 17) as u8,
                    ]);
                }
            }
            std::fs::write(std::format!("{path}.{}.ppm", world.name), image).unwrap();
        }
    }

    #[test]
    fn capacity_overflow_is_reported_without_overwrite() {
        let mut scratch = scratch();
        let triangle = [
            Vertex {
                x: -1.0,
                y: -1.0,
                z: 5.0,
            },
            Vertex {
                x: 1.0,
                y: -1.0,
                z: 5.0,
            },
            Vertex {
                x: 0.0,
                y: 1.0,
                z: 5.0,
            },
        ];
        for _ in 0..(PART_CAPACITY + 3) {
            scratch.parts[0].project(triangle, 0x0fff);
        }
        assert_eq!(scratch.parts[0].len, PART_CAPACITY);
        assert_eq!(scratch.parts[0].dropped, 3);
    }

    /// The drawn course line, swept like the drone through each world,
    /// touches nothing: it never leads through a wall, roof or hill.
    #[test]
    fn course_lines_clear_obstacles() {
        let mut blocked = Vec::new();
        let tracks = super::super::worlds::ALL.iter().flat_map(|world| {
            world
                .tracks
                .iter()
                .enumerate()
                .flat_map(move |(index, track)| {
                    if track.gate_worlds.is_empty() {
                        std::vec![(
                            super::super::race_field::scene(world, index),
                            track.path,
                            true
                        )]
                    } else {
                        track
                            .gate_worlds
                            .iter()
                            .enumerate()
                            .map(|(index, owner)| {
                                assert!(
                                    track.approach(index).len() >= 2,
                                    "{} missing approach {index}",
                                    track.name
                                );
                                (*owner, track.approach(index), false)
                            })
                            .collect()
                    }
                })
        });
        for (world, path, closed) in tracks {
            let count = path.len();
            let point = |k: usize| path[k % count];
            for k in 0..if closed {
                count
            } else {
                count.saturating_sub(1)
            } {
                let [p0, p1, p2, p3] = [point(k + count - 1), point(k), point(k + 1), point(k + 2)];
                let mut previous = p1;
                // Steps of about a quarter meter.
                let length = supren_math::sqrt(dot(
                    [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]],
                    [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]],
                ));
                let steps = (length * 4.0) as usize + 1;
                for step in 1..=steps {
                    let u = step as f32 / steps as f32;
                    let next = if closed {
                        catmull_rom(p0, p1, p2, p3, u)
                    } else {
                        [0, 1, 2].map(|axis| p1[axis] + (p2[axis] - p1[axis]) * u)
                    };
                    let mut position = next;
                    let mut velocity = [0.0; 3];
                    super::super::collide::resolve(world, previous, &mut position, &mut velocity);
                    // Positions round-trip through chunk-local meters:
                    // only a real push counts.
                    let moved = (0..3).any(|axis| (position[axis] - next[axis]).abs() > 1e-3);
                    if moved || next[1] < super::super::collide::RADIUS {
                        blocked.push(std::format!(
                            "{} after point {k} at {:?}",
                            world.name,
                            next.map(|v| v.round())
                        ));
                        break;
                    }
                    previous = next;
                }
            }
        }
        assert!(blocked.is_empty(), "{blocked:#?}");
    }

    #[test]
    fn menu_previews_fit_capacity_and_stay_clear_of_geometry() {
        let mut scratch = scratch();
        scratch.preview = true;
        let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        let mut problems = Vec::new();
        for world in super::super::worlds::ALL {
            for track in core::iter::once(None).chain(world.tracks.iter().map(Some)) {
                let index = track
                    .and_then(|t| {
                        world
                            .tracks
                            .iter()
                            .position(|other| core::ptr::eq(t, other))
                    })
                    .unwrap_or(0);
                let world = super::super::race_field::scene(world, index);
                let name = track.map_or("", |track| track.name);
                for time in (0..60_000).step_by(1500) {
                    let (camera, shows_course) = super::super::preview::camera(time, world, track);
                    for axis in camera.basis {
                        assert!(
                            (dot(axis, axis) - 1.0).abs() < 0.003,
                            "{} camera axis",
                            world.name
                        );
                    }
                    let mut position = camera.position;
                    super::super::collide::resolve(
                        world,
                        camera.position,
                        &mut position,
                        &mut [0.0; 3],
                    );
                    if distance_squared(position, camera.position) > 1e-5 {
                        problems.push(std::format!(
                            "{} {name}: inside geometry at {time}: {:?}",
                            world.name,
                            camera.position
                        ));
                    }
                    let course = track.filter(|_| shows_course).map(|track| Course {
                        journey: (!track.gate_worlds.is_empty()).then_some(track),
                        gates: track.gates,
                        path: track.path,
                        next: 0,
                        closed: track.gate_worlds.is_empty(),
                    });
                    scratch.prepare(camera, world, time as f32 * 0.001, course);
                    if scratch.stats.dropped > 0 {
                        problems.push(std::format!(
                            "{} {name}: {} dropped at {time}",
                            world.name,
                            scratch.stats.dropped
                        ));
                    }
                    if time % 15_000 == 6000
                        && let Ok(dir) = std::env::var("DRONE_PREVIEW_DIR")
                    {
                        scratch.draw(&mut rows, 0);
                        let bytes: Vec<u8> =
                            crate::plugin::test_rows::pixels(&rows).flatten().collect();
                        std::fs::write(
                            std::format!(
                                "{dir}/{}-{}-{time}.raw",
                                world.name.replace(' ', "-"),
                                name.replace(' ', "-")
                            ),
                            bytes,
                        )
                        .unwrap();
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    fn distance_squared(a: [f32; 3], b: [f32; 3]) -> f32 {
        [0, 1, 2]
            .into_iter()
            .map(|i| (a[i] - b[i]) * (a[i] - b[i]))
            .sum()
    }

    #[test]
    fn scripted_flight_fits_capacity_in_every_world() {
        for world in super::super::worlds::ALL {
            scripted_flight_fits_capacity(world);
        }
    }

    fn scripted_flight_fits_capacity(world: &World) {
        use super::super::physics::Drone;
        use crate::input::Sticks;
        let tuning = super::super::options::DroneOptions::default().tuning();
        let mut scratch = scratch();
        let spawn = Drone::spawn(world, super::super::collide::RADIUS);
        let mut drone = spawn;
        let mut peak = 0;
        let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        // Frame the current maneuver began; legs shuttle through the center.
        let mut turn_start = None;
        for frame in 0..60 * 30u32 {
            // Hold 25 m, above the tallest building. Cruise tipped forward;
            // 40 m from spawn, level, yaw 180 degrees (9 frames at full
            // rate) and tip forward again.
            let hold =
                0.25 / drone.up[1] + 0.05 * (25.0 - drone.position[1]) - 0.05 * drone.velocity[1];
            let offset = [0, 2].map(|axis| drone.position[axis] - spawn.position[axis]);
            let along = offset[0] * spawn.forward[0] + offset[1] * spawn.forward[2];
            let heading = drone.forward[0] * spawn.forward[0] + drone.forward[2] * spawn.forward[2];
            let outward = along * heading > 0.0;
            if turn_start.is_none() && along.abs() > 40.0 && outward {
                turn_start = Some(frame);
            }
            let phase = turn_start.map(|start| frame - start);
            let (pitch, yaw) = match phase {
                _ if frame == 60 => (0.5, 0.0),
                Some(0) => (-0.5, 0.0),
                Some(1..=9) => (0.0, 1.0),
                Some(10) => (0.5, 0.0),
                _ => (0.0, 0.0),
            };
            if phase == Some(10) {
                turn_start = None;
            }
            let sticks = Sticks {
                throttle: hold,
                yaw,
                pitch,
                roll: 0.0,
            };
            drone.frame(sticks, &tuning, world);
            scratch.prepare(
                Camera {
                    position: drone.position,
                    basis: drone.camera_basis(tuning.camera_tilt),
                    focal: tuning.focal,
                },
                world,
                frame as f32 / 30.0,
                None,
            );
            peak = peak.max(scratch.polygon_count());
            assert_eq!(scratch.stats.dropped, 0, "frame {frame}: {drone:?}");
            if frame % 150 == 0
                && let Ok(dir) = std::env::var("DRONE_FLIGHT_DIR")
            {
                scratch.draw(&mut rows, 0);
                let bytes: Vec<u8> = crate::plugin::test_rows::pixels(&rows).flatten().collect();
                std::fs::write(std::format!("{dir}/flight{frame:04}.raw"), bytes).unwrap();
                std::println!("frame {frame}: {drone:?}");
            }
        }
        std::println!("{} scripted flight peak={peak}", world.name);
    }
}

#[cfg(test)]
mod span_tests {
    extern crate std;
    use super::*;
    use std::vec;

    fn bias(a: [i16; 2], b: [i16; 2]) -> i32 {
        let dy = b[1] - a[1];
        let dx = b[0] - a[0];
        if dy < 0 || (dy == 0 && dx > 0) { 0 } else { -1 }
    }

    fn rasterize_reference(
        t: &ScreenPolygon,
        vertex_depths: [f32; 3],
        rows: &mut [PixelRow],
        depth: &mut [[u16; WIDTH]; STRIP_HEIGHT],
        y0: i32,
    ) {
        let [a, b, c, _] = t.xy;
        let [qa, qb, qc] = vertex_depths;
        let min_x = (a[0].min(b[0]).min(c[0]) as i32 / 4).clamp(0, 239) as usize;
        let max_x = (a[0].max(b[0]).max(c[0]) as i32 / 4).clamp(0, 239) as usize;
        let min_y = (a[1].min(b[1]).min(c[1]) as i32 / 4).max(y0).max(0);
        let max_y = (a[1].max(b[1]).max(c[1]) as i32 / 4)
            .min(y0 + rows.len() as i32 - 1)
            .min(319);
        if min_y > max_y {
            return;
        }
        let area = edge(a, b, c[0] as i32, c[1] as i32) as f32;
        let dx = [
            4 * (b[1] as i32 - c[1] as i32),
            4 * (c[1] as i32 - a[1] as i32),
            4 * (a[1] as i32 - b[1] as i32),
        ];
        let dy = [
            4 * (c[0] as i32 - b[0] as i32),
            4 * (a[0] as i32 - c[0] as i32),
            4 * (b[0] as i32 - a[0] as i32),
        ];
        let [dx0, dx1, dx2] = dx;
        let [dy0, dy1, dy2] = dy;
        let x = min_x as i32 * 4 + 2;
        let y = min_y * 4 + 2;
        let mut e0 = edge(b, c, x, y);
        let mut e1 = edge(c, a, x, y);
        let mut e2 = edge(a, b, x, y);
        let reciprocal = 1.0 / area;
        let qdx = (dx0 as f32 * qa + dx1 as f32 * qb + dx2 as f32 * qc) * reciprocal;
        let qdy = (dy0 as f32 * qa + dy1 as f32 * qb + dy2 as f32 * qc) * reciprocal;
        let mut q = (e0 as f32 * qa + e1 as f32 * qb + e2 as f32 * qc) * reciprocal;
        let [bias0, bias1, bias2] = [bias(b, c), bias(c, a), bias(a, b)];
        let start = (min_y - y0) as usize;
        let count = (max_y - min_y + 1) as usize;
        for (row, zrow) in rows
            .iter_mut()
            .zip(depth.iter_mut())
            .skip(start)
            .take(count)
        {
            let mut w0 = e0 + bias0;
            let mut w1 = e1 + bias1;
            let mut w2 = e2 + bias2;
            let mut value = q;
            for (x, z) in zrow
                .iter_mut()
                .enumerate()
                .skip(min_x)
                .take(max_x - min_x + 1)
            {
                if (w0 | w1 | w2) >= 0 {
                    let candidate = value as u16;
                    if candidate > *z {
                        *z = candidate;
                        supren_render::raw_pixels::write_color_bytes(row, x, t.color);
                    }
                }
                w0 += dx0;
                w1 += dx1;
                w2 += dx2;
                value += qdx;
            }
            e0 += dy0;
            e1 += dy1;
            e2 += dy2;
            q += qdy;
        }
    }

    fn compare(mut xy: [[i16; 2]; 3], y0: i32, rows: usize) {
        let [a, b, c] = xy;
        let area = edge(a, b, c[0] as i32, c[1] as i32);
        if area == 0 {
            return;
        }
        if area < 0 {
            xy.swap(1, 2);
        }
        let vertex_depths = [5000.0, 15000.0, 60000.0];
        let triangle = screen_triangle(xy, vertex_depths, [0x0b, 0xcd]);
        let mut expected = vec![[[0u8; 3]; (WIDTH) / 2]; rows];
        let mut actual = expected.clone();
        let mut expected_depth = [[0u16; WIDTH]; STRIP_HEIGHT];
        let mut actual_depth = expected_depth;
        rasterize_reference(
            &triangle,
            vertex_depths,
            &mut expected,
            &mut expected_depth,
            y0,
        );
        rasterize(
            &triangle,
            &mut actual,
            &mut actual_depth,
            y0,
            &mut RasterCounts::default(),
        );
        assert_eq!(actual, expected, "coverage xy={xy:?} y0={y0}");
        // High-precision plane oracle avoids reference loop's extrapolation drift.
        let [a, b, c] = xy;
        let area = edge(a, b, c[0] as i32, c[1] as i32) as f64;
        for (y, (row, depths)) in actual.iter().zip(actual_depth.iter()).enumerate() {
            for (x, &depth) in depths.iter().enumerate() {
                if supren_render::raw_pixels::read_color_bytes(row, x) == [0, 0] {
                    continue;
                }
                let sx = x as i32 * 4 + 2;
                let sy = (y0 + y as i32) * 4 + 2;
                let exact = (edge(b, c, sx, sy) as f64 * 5000.0
                    + edge(c, a, sx, sy) as f64 * 15000.0
                    + edge(a, b, sx, sy) as f64 * 60000.0)
                    / area;
                assert!(
                    depth.abs_diff(exact as u16) <= 2,
                    "depth {depth} vs {exact}, xy={xy:?} y0={y0}"
                );
            }
        }
    }

    #[test]
    fn exact_span_coverage_for_exhaustive_subpixel_triangles() {
        // Includes flat tops/bottoms, every pixel-center alignment, all windings,
        // skinny/degenerate triangles and vertices on viewport top/left edges.
        for a in 0..36 {
            for b in 0..36 {
                for c in 0..36 {
                    let point = |i| [(i % 6) as i16, (i / 6) as i16];
                    compare([point(a), point(b), point(c)], 0, 2);
                }
            }
        }
    }

    #[test]
    fn exact_span_coverage_for_seeded_viewport_triangles_and_strips() {
        let mut seed = 0x936bc72du32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed
        };
        for _ in 0..2000 {
            let xy = core::array::from_fn(|_| [(next() % 961) as i16, (next() % 1281) as i16]);
            let y0 = (next() % 320) as i32;
            compare(xy, y0, 32.min((320 - y0) as usize));
        }
        for xy in [
            [[0, 0], [960, 0], [0, 1280]],
            [[960, 1280], [0, 1280], [960, 0]],
            [[0, 2], [960, 2], [480, 1278]],
            [[2, 0], [2, 1280], [958, 640]],
            [[480, 0], [481, 1280], [479, 1280]],
        ] {
            for y0 in (0..320).step_by(17) {
                compare(xy, y0, 32.min((320 - y0) as usize));
            }
        }
    }
}

#[cfg(test)]
mod quad_tests {
    extern crate std;
    use super::*;
    use std::vec;

    /// Depth plane sampled at subpixel vertex positions, as projection does.
    fn plane(xy: [i16; 2]) -> f32 {
        20000.0 + 3.0 * xy[0] as f32 + 5.0 * xy[1] as f32
    }

    fn turns(xy: [[i16; 2]; 4]) -> [i32; 4] {
        [0usize, 1, 2, 3].map(|k| {
            let c = xy[(k + 2) & 3];
            edge(xy[k], xy[(k + 1) & 3], c[0] as i32, c[1] as i32)
        })
    }

    /// Positive-winding strictly convex ordering of four points, if any.
    fn convex_quad(points: [[i16; 2]; 4]) -> Option<[[i16; 2]; 4]> {
        let [p0, p1, p2, p3] = points;
        for mut quad in [[p0, p1, p2, p3], [p0, p1, p3, p2], [p0, p2, p1, p3]] {
            let t = turns(quad);
            if t.iter().all(|&v| v < 0) {
                quad.swap(1, 3);
                return Some(quad);
            }
            if t.iter().all(|&v| v > 0) {
                return Some(quad);
            }
        }
        None
    }

    /// Quad coverage must equal its two triangles' union exactly; depth stays
    /// within quantization of the shared plane.
    fn compare(quad: [[i16; 2]; 4], y0: i32, rows: usize) {
        let depth = quad.map(plane);
        let color = [0x02, 0x34];
        let polygon = screen_polygon(quad, depth, 4, color);
        let [p0, p1, p2, p3] = quad;
        let [q0, q1, q2, q3] = depth;
        let halves = [
            screen_polygon([p0, p1, p2, p2], [q0, q1, q2, q2], 3, color),
            screen_polygon([p0, p2, p3, p3], [q0, q2, q3, q3], 3, color),
        ];
        let mut quad_rows = vec![[[0u8; 3]; (WIDTH) / 2]; rows];
        let mut pair_rows = quad_rows.clone();
        let mut quad_depth = [[0u16; WIDTH]; STRIP_HEIGHT];
        let mut pair_depth = quad_depth;
        rasterize(
            &polygon,
            &mut quad_rows,
            &mut quad_depth,
            y0,
            &mut RasterCounts::default(),
        );
        for half in &halves {
            rasterize(
                half,
                &mut pair_rows,
                &mut pair_depth,
                y0,
                &mut RasterCounts::default(),
            );
        }
        assert_eq!(quad_rows, pair_rows, "coverage quad={quad:?} y0={y0}");
        for (a, b) in quad_depth.iter().flatten().zip(pair_depth.iter().flatten()) {
            assert!(a.abs_diff(*b) <= 2, "depth {a} vs {b}, quad={quad:?}");
        }
    }

    #[test]
    fn quad_coverage_matches_triangle_pair_exhaustively() {
        // Every strictly convex quad on a 5x5 subpixel lattice spanning two pixels.
        let point = |i: usize| [(i % 5 * 2) as i16, (i / 5 * 2) as i16];
        let mut tested = 0;
        for a in 0..25 {
            for b in 0..25 {
                for c in 0..25 {
                    for d in 0..25 {
                        if let Some(quad) = convex_quad([point(a), point(b), point(c), point(d)]) {
                            compare(quad, 0, 3);
                            tested += 1;
                        }
                    }
                }
            }
        }
        assert!(tested > 1000, "tested={tested}");
    }

    #[test]
    fn quad_coverage_matches_triangle_pair_across_viewport() {
        let mut seed = 0x51ed_270bu32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed
        };
        let mut tested = 0;
        while tested < 2000 {
            let points = core::array::from_fn(|_| [(next() % 961) as i16, (next() % 1281) as i16]);
            if let Some(quad) = convex_quad(points) {
                let y0 = (next() % 320) as i32;
                compare(quad, y0, 32.min((320 - y0) as usize));
                tested += 1;
            }
        }
    }

    #[test]
    fn shared_strips_match_single_core_drawing() {
        let _serial = super::super::parallel::test_support::SERIAL.lock().unwrap();
        extern crate std;
        use std::sync::atomic::{AtomicBool, Ordering};
        static STOP: AtomicBool = AtomicBool::new(false);
        super::super::parallel::set_helper_ready();
        let helper = std::thread::spawn(|| {
            let mut drawn = 0u32;
            while !STOP.load(Ordering::Acquire) {
                drawn += u32::from(super::super::parallel::help());
            }
            drawn
        });
        // One core prepares and draws; two cores prepare and draw.
        let mut alone = std::boxed::Box::new(Scratch::EMPTY);
        let mut both = std::boxed::Box::new(Scratch::EMPTY);
        let mut single = std::vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        let mut shared = std::vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        for world in super::super::worlds::ALL {
            let course = world.tracks.first().map(|track| Course {
                journey: None,
                gates: track.gates,
                path: track.path,
                next: 1,
                closed: true,
            });
            for time in (0..48_000).step_by(3_000) {
                alone.prepare_with(
                    Camera::orbit(time, world),
                    world,
                    time as f32 / 1000.0,
                    course,
                    false,
                );
                alone.draw(&mut single, 0);
                both.prepare_with(
                    Camera::orbit(time, world),
                    world,
                    time as f32 / 1000.0,
                    course,
                    true,
                );
                assert_eq!(
                    alone.polygon_count(),
                    both.polygon_count(),
                    "{} at {time} ms",
                    world.name
                );
                for (strip, rows) in shared.chunks_mut(STRIP_HEIGHT).enumerate() {
                    both.draw_shared(rows, (strip * STRIP_HEIGHT) as i32);
                }
                assert!(single == shared, "{} at {time} ms", world.name);
            }
        }
        STOP.store(true, Ordering::Release);
        // The helper really took work, not just the offering core.
        assert!(helper.join().unwrap() > 0);
    }

    #[test]
    fn back_faces_are_culled_unless_two_sided() {
        let mut scratch = Box::new(Scratch::EMPTY);
        let vertex = |x, y| ProjectedVertex {
            xy: [x, y],
            depth: 30000.0,
            outcode: 0,
        };
        let front = [
            vertex(100, 100),
            vertex(100, 400),
            vertex(400, 100),
            vertex(400, 100),
        ];
        let back = [
            vertex(100, 100),
            vertex(400, 100),
            vertex(100, 400),
            vertex(100, 400),
        ];
        scratch.parts[0].project_polygon(front, 3, 0x0fff);
        scratch.parts[0].project_polygon(back, 3, 0x0fff);
        assert_eq!(scratch.parts[0].len, 1);
        scratch.parts[0].two_sided = true;
        scratch.parts[0].project_polygon(back, 3, 0x0fff);
        assert_eq!(scratch.parts[0].len, 2);
    }

    #[test]
    fn nonconvex_rounded_quads_fall_back_to_triangles() {
        let mut scratch = Box::new(Scratch::EMPTY);
        // Winding is not under test here.
        scratch.parts[0].two_sided = true;
        let vertex = |x, y| ProjectedVertex {
            xy: [x, y],
            depth: 30000.0,
            outcode: 0,
        };
        // Reflex corner at (200, 220): not convex.
        scratch.parts[0].project_polygon(
            [
                vertex(100, 100),
                vertex(400, 100),
                vertex(200, 220),
                vertex(100, 400),
            ],
            4,
            0x0fff,
        );
        assert_eq!(scratch.parts[0].len, 2);
        assert!(scratch.parts[0].polygons[..2].iter().all(|p| p.count == 3));
        scratch.parts[0].len = 0;
        scratch.parts[0].project_polygon(
            [
                vertex(100, 100),
                vertex(400, 100),
                vertex(400, 400),
                vertex(100, 400),
            ],
            4,
            0x0fff,
        );
        assert_eq!(scratch.parts[0].len, 1);
        assert_eq!(scratch.parts[0].polygons[0].count, 4);
    }
    use std::boxed::Box;
}
