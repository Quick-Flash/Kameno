/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Static game data — full sprite sheet, sprite flags, and map.
//!
//! Binary blobs were extracted from the PICO-8 `just_one_boss.p8` cartridge
//! by `extract_data.py` and are embedded at compile time.

// ── Raw binary data (embedded at compile time) ─────────────────────────

/// Full 128×128 sprite sheet — 4-bit packed (high nibble = left pixel).
/// Unlike Celeste's 128×64 upper-half sheet, Just One Boss uses the full
/// PICO-8 sprite area: 16×16 sprites of 8×8 px each = 256 sprites total.
use supren_no_panic::no_panic;
pub static GFX_DATA: &[u8; 8192] = include_bytes!("data/gfx.bin");

/// Per-sprite flags (256 bytes, one per sprite slot).
///
/// Just One Boss encodes entity properties in groups of 6 consecutive sprite
/// flags per entity class. For entity class `class_id`, the base sprite index
/// is `sid = 6 * class_id - 6`, and the flags are:
///
/// - `fget(sid + 0)` → `render_layer` (full byte value)
/// - `fget(sid + 1)` → `frames_to_death` (full byte value)
/// - `fget(sid + 2, bit 0)` → `is_boss_generated`
/// - `fget(sid + 2, bit 1)` → `is_pause_immune`
/// - `fget(sid + 3)` → `extends` (parent entity class id, 0 = none)
/// - `fget(sid + 4)` → `hitbox_channel` (full byte value)
pub static SPRITE_FLAGS: &[u8; 256] = include_bytes!("data/sprite_flags.bin");

/// Map data — 128×32 tiles, one byte per tile. Mostly empty (sparse).
/// Used to draw the decorative background pattern.
pub static MAP_DATA: &[u8; 4096] = include_bytes!("data/map.bin");
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");
pub static MUSIC_DATA: &[u8; 256] = include_bytes!("data/music.bin");

// ── Dimensions ─────────────────────────────────────────────────────────

pub const GFX_W: usize = 128;
pub const GFX_H: usize = 128;
pub const GFX_ROW_BYTES: usize = GFX_W / 2; // 64

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 32;

// ── Grid constants ─────────────────────────────────────────────────────

/// Play area grid dimensions.
pub const GRID_COLS: i32 = 8;
pub const GRID_ROWS: i32 = 5;
/// Grid cell size in pixels.
pub const CELL_W: i32 = 10;
pub const CELL_H: i32 = 8;

// ── Pixel accessors ────────────────────────────────────────────────────

/// Read a single pixel from the full sprite sheet. Returns color index 0–15.
/// Out-of-range coordinates return 0.
#[inline]
#[no_panic]
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    if x >= GFX_W || y >= GFX_H {
        return 0;
    }
    let byte = GFX_DATA[y * GFX_ROW_BYTES + x / 2];
    if x & 1 == 0 { byte >> 4 } else { byte & 0x0F }
}

// ── Flag accessors ─────────────────────────────────────────────────────

/// Return the full flag byte for a sprite slot.
#[inline]
#[no_panic]
pub fn fget_raw(sprite: usize) -> u8 {
    if sprite >= SPRITE_FLAGS.len() {
        return 0;
    }
    SPRITE_FLAGS[sprite]
}

/// Return whether bit `flag` is set on `sprite`'s flags.
#[inline]
#[no_panic]
pub fn fget_bit(sprite: usize, flag: u8) -> bool {
    (fget_raw(sprite) >> flag) & 1 != 0
}

// ── Map accessors ──────────────────────────────────────────────────────

/// Return the tile index at map cell `(x, y)`. Out-of-bounds returns 0.
#[inline]
#[no_panic]
pub fn mget(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    MAP_DATA[y as usize * MAP_W + x as usize] as i32
}

// ── Entity class property helpers ──────────────────────────────────────

/// Properties loaded from sprite flags for each entity class.
#[derive(Clone, Copy, Debug)]
pub struct EntityClassProps {
    pub render_layer: u8,
    pub frames_to_death: u8,
    pub is_boss_generated: bool,
    pub is_pause_immune: bool,
    pub extends: u8,
    pub hitbox_channel: u8,
}

/// Read entity class properties from the sprite flag data.
/// `class_id` is 1-indexed (1..=29).
#[no_panic]
pub fn entity_class_props(class_id: u8) -> EntityClassProps {
    let sid = 6 * class_id as usize - 6;
    EntityClassProps {
        render_layer: fget_raw(sid),
        frames_to_death: fget_raw(sid + 1),
        is_boss_generated: fget_bit(sid + 2, 0),
        is_pause_immune: fget_bit(sid + 2, 1),
        extends: fget_raw(sid + 3),
        hitbox_channel: fget_raw(sid + 4),
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gfx_data_size() {
        assert_eq!(GFX_DATA.len(), 8192);
    }

    #[test]
    fn sprite_flags_size() {
        assert_eq!(SPRITE_FLAGS.len(), 256);
    }

    #[test]
    fn map_data_size() {
        assert_eq!(MAP_DATA.len(), 4096);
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
        assert_eq!(gfx_pixel(0, 128), 0);
        assert_eq!(gfx_pixel(200, 200), 0);
    }

    #[test]
    fn entity_class_props_curtains() {
        // Entity class 4 = curtains. sid = 18.
        let props = entity_class_props(4);
        assert_eq!(props.render_layer, 0x0e); // 14
        assert!(props.is_pause_immune); // curtains are pause-immune
        assert!(!props.is_boss_generated);
    }

    #[test]
    fn entity_class_props_player() {
        // Entity class 11 = player. sid = 60.
        let props = entity_class_props(11);
        // Player should not be boss-generated
        assert!(!props.is_boss_generated);
    }

    #[test]
    fn entity_class_extends() {
        // Entity class 6 = title_screen. sid = 30.
        // title_screen extends entity class 5 (screen).
        let props = entity_class_props(6);
        assert_eq!(props.extends, 5, "title_screen should extend screen");

        // Entity class 16 = player_reflection. sid = 90.
        // player_reflection extends entity class 11 (player).
        let props = entity_class_props(16);
        assert_eq!(props.extends, 11, "player_reflection should extend player");

        // Entity class 23 = magic_mirror_reflection. sid = 132.
        // extends entity class 22 (magic_mirror).
        let props = entity_class_props(23);
        assert_eq!(
            props.extends, 22,
            "mirror_reflection should extend magic_mirror"
        );
    }

    #[test]
    fn entity_class_no_extends() {
        // Entity class 1 = top_hat. sid = 0.
        let props = entity_class_props(1);
        assert_eq!(props.extends, 0, "top_hat should not extend anything");

        // Entity class 11 = player. sid = 60.
        let props = entity_class_props(11);
        assert_eq!(props.extends, 0, "player should not extend anything");
    }

    #[test]
    fn mget_bounds() {
        assert_eq!(mget(-1, 0), 0);
        assert_eq!(mget(0, -1), 0);
        assert_eq!(mget(128, 0), 0);
        assert_eq!(mget(0, 32), 0);
    }

    #[test]
    fn map_has_some_nonzero_tiles() {
        let nonzero = MAP_DATA.iter().filter(|&&b| b != 0).count();
        assert!(nonzero > 0, "Map should have some tiles");
    }
}
