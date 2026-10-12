/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One flyable map. `cargo xtask drone-city` generates every world in
//! `worlds/` from `assets/drone_city/*.blend`.
use super::renderer::{Chunk, IndexedPolygon};
use supren_no_panic::no_panic;

/// Chunk side, meters.
pub const CHUNK_SIZE: f32 = 10.0;
/// Stored vertex units per meter along X, Y, Z: heights are coarser so
/// they reach 128 m in an i16.
pub const UNITS: [f32; 3] = [1024.0, 256.0, 1024.0];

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
    /// Race tracks, by name; empty when the world has no race.
    pub tracks: &'static [Track],
}

/// One race through a world's gates.
pub struct Track {
    /// Empty for a world's only, unnamed track.
    pub name: &'static str,
    /// Gates in flying order; the first is the start and finish.
    pub gates: &'static [Gate],
    /// The drawn course line's points: every gate center, with points
    /// between gates that bend the line around obstacles. A closed loop.
    pub path: &'static [[f32; 3]],
    /// Where a race starts, landed 10 m before the start gate.
    pub start: [f32; 3],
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
