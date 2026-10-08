/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fissure Blade's own cart data — tilemap, tile flags, and sprite sheet.
//!
//! **Provenance**: extracted from `fissure_blade.p8.png`, not the
//! `fissureblade.p8` text export sitting alongside it in
//! `FOSS-games-source/todo/Fissure Blade - Full Source Code/` — the two
//! disagree on the *map*. Cross-checked byte-for-byte: the `.p8` text
//! export's map is missing the wizard-boss (tile 44) and first-sword-boss
//! (tile 60) trigger tiles entirely (confirmed via a raw byte-frequency
//! count over the whole `__map__` section — not a decode bug, those
//! byte values simply don't occur anywhere in that export's map data), so
//! porting it verbatim would make two of the three bosses unreachable
//! dead code. The `.p8.png` — a later, complete build — has both, plus
//! more NPCs/checkpoints, and ~27% different sprite-sheet bytes
//! (touched-up art). Its compressed Lua *code* section was decompressed
//! (a literal port of Lexaloffle's own reference `pxa_decompress`,
//! <https://github.com/dansanderson/lexaloffle/blob/main/pxa_compress_snippets.c>)
//! and diffed against the unpacked `.lua` tabs: byte-identical (the only
//! differences were blank-line/EOF artifacts from naively concatenating
//! the tabs, not real content) — so the `.lua` files remain the source
//! this port's game logic is read from, only the binary gfx/map/flags
//! blobs come from the PNG.
//!
//! PICO-8 old-format shared-memory layout (same trick this project's
//! Celeste port already relies on): nothing in the Lua source references
//! a sprite index >= 128, so the lower half of the 128×128 sprite canvas
//! is safely reused as extended map storage for rows 32-63.

// ── Raw binary data (embedded at compile time) ─────────────────────────

/// Sprite sheet — 128×64 pixels, raw PICO-8 PNG/cart packing (low nibble =
/// left pixel). `Pico8Screen::with_raw_cart_gfx` converts this convention at
/// draw time because shared renderer assets use high-nibble-left packing.
/// Sprites 0-127 (16 per row, 8 rows).
use supren_no_panic::no_panic;
pub static GFX_DATA: &[u8; 4096] = include_bytes!("data/gfx.bin");

/// Per-tile flags, indexed by sprite index (0..127). Bit 0 = solid
/// (`engine/physics.lua`'s `map_collision`), bits 0+1 both set (value 3)
/// = solid water (`player.lua`'s water-hazard check).
pub static TILE_FLAGS: &[u8; 128] = include_bytes!("data/tile_flags.bin");

/// 128×64 tilemap — one byte per tile, row-major. Rooms are 16×16 tiles;
/// room (rx, ry) starts at tile (rx*16, ry*16) — 8 rooms wide × 4 tall.
pub static TILEMAP_DATA: &[u8; 8192] = include_bytes!("data/tilemap.bin");
/// Raw PICO-8 SFX bank. Stays in flash; decoder reads one note at a time.
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");
pub static MUSIC_DATA: &[u8; 256] = include_bytes!("data/music.bin");
/// Raw PICO-8 SFX bank. Stays in flash; decoder reads one note at a time.

// ── Dimensions ─────────────────────────────────────────────────────────

pub const GFX_W: usize = 128;
pub const GFX_H: usize = 64;
pub const GFX_ROW_BYTES: usize = GFX_W / 2; // 64

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 64;

/// Room size in tiles (`maps.lua`'s `read_map`: `for x = 0,15 do for y = 0,15`).
pub const ROOM_TILES: usize = 16;
/// World grid, in rooms (128/16 × 64/16).
pub const WORLD_ROOMS_X: usize = 8;
pub const WORLD_ROOMS_Y: usize = 4;

// ── Special map-trigger tile ids (`maps.lua`'s `map_map` dict) ─────────

/// `map_map[25] = ape_boss`.
pub const TILE_APE_BOSS: u8 = 25;
/// `map_map[43] = create_npc`.
pub const TILE_NPC: u8 = 43;
/// `map_map[44] = wizard_boss`.
pub const TILE_WIZARD_BOSS: u8 = 44;
/// `map_map[103] = checkpoint`. Also within `is_top_layer`'s 103-107 range.
pub const TILE_CHECKPOINT: u8 = 103;
/// `map_map[60] = sword_boss_phase1`.
pub const TILE_SWORD_BOSS_PHASE1: u8 = 60;
/// `map_map[61] = final_boss_transition_cutscene`.
pub const TILE_FINAL_BOSS_TRANSITION: u8 = 61;
/// `map_map[62] = sword_boss_phase2`.
pub const TILE_SWORD_BOSS_PHASE2: u8 = 62;
/// `map_map[63] = ending_cutscene`.
pub const TILE_ENDING_CUTSCENE: u8 = 63;

/// `maps.lua`'s `is_top_layer(map_spr) = map_spr >= 103 and map_spr <= 107`
/// — decorative tiles drawn as gameobjects on top of the background fill,
/// same as any `map_map`-keyed tile, but without a spawn function.
#[no_panic]
pub fn is_top_layer(map_spr: u8) -> bool {
    (103..=107).contains(&map_spr)
}

/// `maps.lua`'s `pre_read_map`: the background-fill tile a special/cached
/// cell gets overwritten with depends on which horizontal third of the
/// world it's in (`x` is an absolute tile column, 0..127).
#[no_panic]
pub fn background_fill_tile(x: usize) -> u8 {
    if (48..=80).contains(&x) {
        114
    } else if x > 80 {
        102
    } else {
        116
    }
}

// ── Pixel accessors ────────────────────────────────────────────────────

/// Read a single pixel from the sprite sheet. Returns a color index 0-15.
/// Out-of-range coordinates return 0.
#[inline]
#[no_panic]
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    if x >= GFX_W || y >= GFX_H {
        return 0;
    }
    let byte = GFX_DATA[y * GFX_ROW_BYTES + x / 2];
    if x & 1 == 0 { byte & 0x0F } else { byte >> 4 }
}

// ── Flag accessors ─────────────────────────────────────────────────────

/// Full flag byte for a sprite slot. Out-of-range returns 0.
#[inline]
#[no_panic]
pub fn fget_raw(sprite: u8) -> u8 {
    TILE_FLAGS.get(sprite as usize).copied().unwrap_or(0)
}

/// Whether bit `flag` is set on `sprite`'s flags.
#[inline]
#[no_panic]
pub fn fget_bit(sprite: u8, flag: u8) -> bool {
    (fget_raw(sprite) >> flag) & 1 != 0
}

// ── Map accessors ──────────────────────────────────────────────────────

/// Tile index at absolute map cell `(x, y)`. Out-of-bounds returns 0.
#[inline]
#[no_panic]
pub fn mget(x: i32, y: i32) -> u8 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    TILEMAP_DATA[y as usize * MAP_W + x as usize]
}

// ── NPC dialogue (`npcs.lua`'s `npc_lines`, keyed by the NPC tile's x) ──

/// `npcs.lua`: "uses the X position as the index into the dialogue
/// (map_x % 16) * 8 + 4 = index" — a fixed one-shot line per distinct x
/// column an NPC tile can occupy; several physical NPC tiles across
/// different rooms can share the same column and line.
#[no_panic]
pub fn npc_dialogue(x: i32) -> Option<&'static str> {
    Some(match x {
        20 => "insects form a community\nbeneath the noble mushrooms.",
        28 => "a large flower bathes in the\nthin sunbeams of the fissure.",
        36 => "noble mushrooms sprout\ntogether, always connected.",
        60 => "somehow in this dark cave\na small sapling has sprouted.",
        68 => "a sapling grows, hoping to\nsomeday provide shade in\nthis fissure.",
        84 => "the flowers here have been\ntorn up.",
        92 => "golden flowers bloom near\nthe water.",
        100 => "brave mushrooms grow at\nthe edge of their cave,\nstronger together.",
        108 => "a frog eyes you curiously\nfrom beneath the mushrooms.",
        116 => "a tiny sapling has sprouted,\nenjoying the sunlight.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gfx_data_size() {
        assert_eq!(GFX_DATA.len(), 4096);
    }

    #[test]
    fn tile_flags_size() {
        assert_eq!(TILE_FLAGS.len(), 128);
    }

    #[test]
    fn tilemap_data_size() {
        assert_eq!(TILEMAP_DATA.len(), 8192);
    }

    #[test]
    fn gfx_pixel_range() {
        for y in 0..GFX_H {
            for x in 0..GFX_W {
                assert!(gfx_pixel(x, y) < 16, "pixel ({x},{y}) out of range");
            }
        }
    }

    #[test]
    fn gfx_pixel_oob_returns_zero() {
        assert_eq!(gfx_pixel(128, 0), 0);
        assert_eq!(gfx_pixel(0, 64), 0);
    }

    #[test]
    fn mget_bounds() {
        assert_eq!(mget(-1, 0), 0);
        assert_eq!(mget(0, -1), 0);
        assert_eq!(mget(128, 0), 0);
        assert_eq!(mget(0, 64), 0);
    }

    /// Every trigger tile `maps.lua`'s `map_map` dict knows about must
    /// actually occur somewhere in the shipped map — this is exactly the
    /// gap that made the `.p8` text export's map unusable (see module
    /// doc), so this test pins the PNG-derived data staying correct.
    #[test]
    fn every_special_trigger_tile_is_placed_at_least_once() {
        let tiles = [
            TILE_APE_BOSS,
            TILE_NPC,
            TILE_WIZARD_BOSS,
            TILE_CHECKPOINT,
            TILE_SWORD_BOSS_PHASE1,
            TILE_FINAL_BOSS_TRANSITION,
            TILE_SWORD_BOSS_PHASE2,
            TILE_ENDING_CUTSCENE,
        ];
        for &tile in &tiles {
            let count = TILEMAP_DATA.iter().filter(|&&b| b == tile).count();
            assert!(count > 0, "tile {tile} never appears in the map");
        }
    }

    #[test]
    fn is_top_layer_range() {
        assert!(!is_top_layer(102));
        assert!(is_top_layer(103));
        assert!(is_top_layer(107));
        assert!(!is_top_layer(108));
    }

    #[test]
    fn background_fill_zones() {
        assert_eq!(background_fill_tile(0), 116);
        assert_eq!(background_fill_tile(47), 116);
        assert_eq!(background_fill_tile(48), 114);
        assert_eq!(background_fill_tile(80), 114);
        assert_eq!(background_fill_tile(81), 102);
        assert_eq!(background_fill_tile(127), 102);
    }

    #[test]
    fn npc_dialogue_known_and_unknown() {
        assert!(npc_dialogue(20).is_some());
        assert!(npc_dialogue(116).is_some());
        assert!(npc_dialogue(21).is_none());
    }
}
