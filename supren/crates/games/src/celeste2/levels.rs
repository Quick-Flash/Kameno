/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Level definitions — dimensions, camera modes, music, and visual
//! properties for all 8 levels. Direct port of `gamestate.lua`.

/// Static level metadata — everything except the tile map data itself.
use supren_no_panic::no_panic;
#[derive(Clone, Copy)]
pub struct LevelDef {
    pub width: i32,
    pub height: i32,
    pub camera_mode: u8,
    pub music: i32,
    pub title: Option<&'static str>,
    /// Palette swap: `(from, to)` pairs. Up to 2 swaps per level.
    pub pal_swaps: [(i32, i32); 2],
    pub pal_swap_count: u8,
    /// Background color (default 0 = black).
    pub bg: i32,
    /// Cloud color (default 13 = lavender). -1 = no clouds.
    pub clouds: i32,
    /// Fog mode: 0 = none, 1 = dither fog, 2 = solid fog.
    pub fogmode: u8,
    /// Whether to draw background columns.
    pub columns: bool,
    /// Column color (1 = dark_blue).
    pub column_color: i32,
    /// Camera barrier X positions (tile coordinates).
    pub camera_barriers_x: [i32; 2],
    pub camera_barriers_x_count: u8,
    /// Camera barrier Y position (tile coordinate), for mode 3.
    pub camera_barrier_y: i32,
    /// Whether this level has a right-edge flag (level 8).
    pub right_edge: bool,
}

impl LevelDef {
    #[no_panic]
    pub const fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            camera_mode: 1,
            music: 0,
            title: None,
            pal_swaps: [(0, 0); 2],
            pal_swap_count: 0,
            bg: 0,
            clouds: 13,
            fogmode: 0,
            columns: false,
            column_color: 1,
            camera_barriers_x: [0; 2],
            camera_barriers_x_count: 0,
            camera_barrier_y: 0,
            right_edge: false,
        }
    }
}

/// All 8 level definitions, indexed 0–7 (level_index 1–8 maps to index 0–7).
pub static LEVELS: [LevelDef; 8] = [
    // Level 1 (index 0)
    LevelDef {
        width: 96,
        height: 16,
        camera_mode: 1,
        music: 38,
        title: None,
        pal_swaps: [(0, 0); 2],
        pal_swap_count: 0,
        bg: 0,
        clouds: 13,
        fogmode: 0,
        columns: false,
        column_color: 1,
        camera_barriers_x: [0; 2],
        camera_barriers_x_count: 0,
        camera_barrier_y: 0,
        right_edge: false,
    },
    // Level 2 (index 1)
    LevelDef {
        width: 32,
        height: 32,
        camera_mode: 2,
        music: 36,
        title: None,
        pal_swaps: [(0, 0); 2],
        pal_swap_count: 0,
        bg: 0,
        clouds: 0,
        fogmode: 1,
        columns: true,
        column_color: 1,
        camera_barriers_x: [0; 2],
        camera_barriers_x_count: 0,
        camera_barrier_y: 0,
        right_edge: false,
    },
    // Level 3 (index 2)
    LevelDef {
        width: 128,
        height: 22,
        camera_mode: 3,
        music: 2,
        title: Some("trailhead"),
        pal_swaps: [(0, 0); 2],
        pal_swap_count: 0,
        bg: 0,
        clouds: 13,
        fogmode: 0,
        columns: false,
        column_color: 1,
        camera_barriers_x: [38, 0],
        camera_barriers_x_count: 1,
        camera_barrier_y: 6,
        right_edge: false,
    },
    // Level 4 (index 3)
    LevelDef {
        width: 128,
        height: 32,
        camera_mode: 4,
        music: 2,
        title: Some("glacial caves"),
        pal_swaps: [(2, 12), (5, 2)],
        pal_swap_count: 2,
        bg: 0,
        clouds: 13,
        fogmode: 0,
        columns: true,
        column_color: 1,
        camera_barriers_x: [0; 2],
        camera_barriers_x_count: 0,
        camera_barrier_y: 0,
        right_edge: false,
    },
    // Level 5 (index 4)
    LevelDef {
        width: 128,
        height: 16,
        camera_mode: 5,
        music: 2,
        title: Some("golden valley"),
        pal_swaps: [(2, 14), (5, 2)],
        pal_swap_count: 2,
        bg: 13,
        clouds: 15,
        fogmode: 2,
        columns: false,
        column_color: 1,
        camera_barriers_x: [0; 2],
        camera_barriers_x_count: 0,
        camera_barrier_y: 0,
        right_edge: false,
    },
    // Level 6 (index 5)
    LevelDef {
        width: 128,
        height: 16,
        camera_mode: 6,
        music: 2,
        title: None,
        pal_swaps: [(2, 14), (5, 2)],
        pal_swap_count: 2,
        bg: 13,
        clouds: 15,
        fogmode: 2,
        columns: false,
        column_color: 1,
        camera_barriers_x: [105, 0],
        camera_barriers_x_count: 1,
        camera_barrier_y: 0,
        right_edge: false,
    },
    // Level 7 (index 6)
    LevelDef {
        width: 128,
        height: 16,
        camera_mode: 7,
        music: 2,
        title: None,
        pal_swaps: [(2, 12), (5, 2)],
        pal_swap_count: 2,
        bg: 13,
        clouds: 7,
        fogmode: 2,
        columns: false,
        column_color: 1,
        camera_barriers_x: [0; 2],
        camera_barriers_x_count: 0,
        camera_barrier_y: 0,
        right_edge: false,
    },
    // Level 8 (index 7)
    LevelDef {
        width: 16,
        height: 62,
        camera_mode: 8,
        music: 2,
        title: Some("destination"),
        pal_swaps: [(2, 1), (7, 11)],
        pal_swap_count: 2,
        bg: 15,
        clouds: 7,
        fogmode: 2,
        columns: false,
        column_color: 1,
        camera_barriers_x: [0; 2],
        camera_barriers_x_count: 0,
        camera_barrier_y: 0,
        right_edge: true,
    },
];
