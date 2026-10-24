/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! LCD scanline rendering: background, window and sprite pixels.


use crate::core::*;

#[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
pub(crate) fn compare_sprites(sd1: &SpriteData, sd2: &SpriteData) -> i32 {
    let x_res = i32::from(sd1.x) - i32::from(sd2.x);
    if x_res != 0 {
        return x_res;
    }
    i32::from(sd1.sprite_number) - i32::from(sd2.sprite_number)
}






/// Bit i of a nibble in byte i: the four shifted copies the multiply makes
/// do not overlap, so nothing carries.
#[inline(always)]
fn spread4(nibble: u32) -> u32 {
    (nibble & 15).wrapping_mul(0x0020_4081) & 0x0101_0101
}

/// One tile row as 2-bit colour indices, one per byte, leftmost pixel in
/// the lowest byte of the first word: bit 0 of each index from `low`, bit 1
/// from `high`. `flip` mirrors the row.
#[inline(always)]
fn tile_bytes(low: u8, high: u8, flip: bool) -> [u32; 2] {
    // Bit 7 is the leftmost pixel; spreading puts bit i in byte i.
    let (low, high) = if flip { (low, high) } else { (low.reverse_bits(), high.reverse_bits()) };
    let (low, high) = (u32::from(low), u32::from(high));
    [spread4(low) | spread4(high) << 1, spread4(low >> 4) | spread4(high >> 4) << 1]
}

/// Line buffers carry `PAD` spare bytes on each side, so every tile is one
/// whole 8-byte store at its tile-aligned position: the first tile of a
/// scrolled line starts left of the screen, and the last ends right of it
/// (or under the window, which is drawn after).
const PAD: usize = 8;
const LINE: usize = PAD + 160 + PAD;

/// A tile row's colours: CGB colours are `base` plus the index; DMG colours
/// come from `dmg_colors`.
#[inline(always)]
fn tile_colors(indices: [u32; 2], cgb_base: Option<u8>, dmg_colors: &[u8; 4]) -> [u8; 8] {
    let [left, right] = match cgb_base {
        // Indices are at most 3 and bases at most 28: no byte carries.
        Some(base) => [indices[0] + u32::from(base) * 0x0101_0101, indices[1] + u32::from(base) * 0x0101_0101],
        None => {
            let color = |word: u32, byte: u32| u32::from(dmg_colors[((word >> (8 * byte)) & 3) as usize]) << (8 * byte);
            let word = |w: u32| color(w, 0) | color(w, 1) | color(w, 2) | color(w, 3);
            [word(indices[0]), word(indices[1])]
        }
    };
    (u64::from(left) | u64::from(right) << 32).to_le_bytes()
}

/// Stores `bytes` at `at` in a line buffer.
#[inline(always)]
fn put8(line: &mut [u8; LINE], at: usize, bytes: [u8; 8]) {
    if let Some(slot) = line.get_mut(at..).and_then(|rest| rest.first_chunk_mut::<8>()) {
        *slot = bytes;
    }
}

impl<H: Host> Gb<H> {
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn draw_line(&mut self) {
        self.host.profile_enter(ProfileZone::Render);
        self.draw_line_body();
        self.host.profile_exit();
    }

    #[inline(always)]
    fn draw_line_body(&mut self) {
        let mut pixels = [0u8; LINE];
        let hram_io_ly: u8 = self.ly();
        let cgb_mode: u8 = self.cgb.cgb_mode;
        if !self.host.draws_lines() {
            return;
        }
        if self.direct.frame_skip && !self.display.frame_skip_count {
            return;
        }
        let mut pixels_prio = [0u8; LINE];
        if self.direct.interlace {
            if !self.display.interlace_count
                && i32::from(hram_io_ly) & 1 == 0
                || self.display.interlace_count
                    && i32::from(hram_io_ly) & 1
                        == 1
            {
                if self.lcdc() & LCDC_WINDOW_ENABLE != 0
                    && i32::from(hram_io_ly) >= i32::from(self.display.window_y)
                    && (self.wx() as i32) <= 166
                {
                    self.display.window_clear = self.display.window_clear.wrapping_add(1);
                }
                return;
            }
        }
        // DMG background and window colours by 2-bit index.
        let dmg_colors = self.display.bg_palette.map(|shade| shade | LCD_PALETTE_BG as u8);
        let window_visible = self.lcdc() & LCDC_WINDOW_ENABLE != 0
            && i32::from(hram_io_ly) >= i32::from(self.display.window_y)
            && (self.wx() as i32) <= 166;
        // The window overwrites every column from its left edge, priority
        // included, so the background stops there.
        let background_end = if window_visible {
            (i32::from(self.wx()) - 7).max(0) as usize
        } else {
            usize::from(LCD_WIDTH)
        };
        if cgb_mode != 0
            || self.lcdc() & LCDC_BG_ENABLE != 0
        {
            // Each pixel depends only on its own column, so fetch once per
            // tile and emit the tile's visible pixels.
            let scx = self.scx();
            let bg_y = hram_io_ly.wrapping_add(self.scy());
            let bg_map = (if self.lcdc() & LCDC_BG_MAP != 0 {
                VRAM_BMAP_2
            } else {
                VRAM_BMAP_1
            }) + (i32::from(bg_y) >> 3) * 0x20;
            let py = i32::from(bg_y & 0x7);
            let tile_select = self.lcdc() & LCDC_TILE_SELECT != 0;
            let mut disp_x: usize = 0;
            while disp_x < background_end {
                let bg_x = (disp_x as u8).wrapping_add(scx);
                let column = bg_map + (i32::from(bg_x) >> 3);
                let idx = i32::from(self.vram[column as usize]);
                let idx_att = self.vram[(column + 0x2000) as usize];
                let mut tile = if tile_select {
                    VRAM_TILES_1 + idx * 0x10
                } else {
                    VRAM_TILES_2 + (idx + 0x80) % 0x100 * 0x10
                };
                if cgb_mode != 0 {
                    if idx_att & 0x8 != 0 {
                        tile += 0x2000;
                    }
                    if idx_att & 0x40 != 0 {
                        tile += 2 * (7 - py);
                    }
                }
                if idx_att & 0x40 == 0 {
                    tile += 2 * py;
                }
                let t1 = self.vram[tile as u16 as usize];
                let t2 = self.vram[(tile + 1) as u16 as usize];
                let flip = cgb_mode != 0 && idx_att & 0x20 != 0;
                let first = bg_x & 0x7;
                let count = usize::from(8 - first).min(background_end - disp_x);
                let at = PAD + disp_x - usize::from(first);
                let base = (cgb_mode != 0).then_some((idx_att & 0x7) << 2);
                put8(&mut pixels, at, tile_colors(tile_bytes(t1, t2, flip), base, &dmg_colors));
                if cgb_mode != 0 {
                    // Only CGB background tiles carry a priority bit.
                    put8(&mut pixels_prio, at, [idx_att >> 7; 8]);
                }
                disp_x += count;
            }
        }
        if window_visible {
            // Per tile, as for the background. The window ignores
            // `cgb_mode` when testing X flip; in DMG mode the attribute bank
            // is never written and reads zero, so the outcome is the same.
            let wx = i32::from(self.wx());
            let win_line = (if self.lcdc() & LCDC_WINDOW_MAP != 0 {
                VRAM_BMAP_2
            } else {
                VRAM_BMAP_1
            }) + (i32::from(self.display.window_clear) >> 3) * 0x20;
            let py = i32::from(self.display.window_clear & 0x7);
            let tile_select = self.lcdc() & LCDC_TILE_SELECT != 0;
            let mut disp_x = (wx - 7).max(0) as usize;
            while disp_x < usize::from(LCD_WIDTH) {
                let win_x = (disp_x as i32 - wx + 7) as u8;
                let column = win_line + (i32::from(win_x) >> 3);
                let idx = i32::from(self.vram[column as usize]);
                let idx_att = self.vram[(column + 0x2000) as usize];
                let mut tile = if tile_select {
                    VRAM_TILES_1 + idx * 0x10
                } else {
                    VRAM_TILES_2 + (idx + 0x80) % 0x100 * 0x10
                };
                if cgb_mode != 0 {
                    if idx_att & 0x8 != 0 {
                        tile += 0x2000;
                    }
                    if idx_att & 0x40 != 0 {
                        tile += 2 * (7 - py);
                    }
                }
                if idx_att & 0x40 == 0 {
                    tile += 2 * py;
                }
                let t1 = self.vram[tile as u16 as usize];
                let t2 = self.vram[(tile + 1) as u16 as usize];
                let flip = cgb_mode != 0 && idx_att & 0x20 != 0;
                let first = win_x & 0x7;
                let count = usize::from(8 - first).min(usize::from(LCD_WIDTH) - disp_x);
                let at = PAD + disp_x - usize::from(first);
                let base = (cgb_mode != 0).then_some((idx_att & 0x7) << 2);
                put8(&mut pixels, at, tile_colors(tile_bytes(t1, t2, flip), base, &dmg_colors));
                if cgb_mode != 0 {
                    // Only CGB background tiles carry a priority bit.
                    put8(&mut pixels_prio, at, [idx_att >> 7; 8]);
                }
                disp_x += count;
            }
            self.display.window_clear = self.display.window_clear.wrapping_add(1);
        }
        if self.lcdc() & LCDC_OBJ_ENABLE != 0 {
            let background_disabled = self.lcdc() & LCDC_BG_ENABLE == 0;
            let mut sprite_number: u8;
            let mut number_of_sprites: u8 = 0;
            let mut sprites_to_render: [SpriteData; 11] = [SpriteData {
                sprite_number: 0,
                x: 0,
            }; 11];
            sprite_number = 0;
            while i32::from(sprite_number) < NUM_SPRITES {
                let oam_y: u8 = self.oam[(4
                    * i32::from(sprite_number)
                    + 0) as usize];
                let oam_x: u8 = self.oam[(4
                    * i32::from(sprite_number)
                    + 1) as usize];
                if !(i32::from(hram_io_ly)
                    + (if self.lcdc() & LCDC_OBJ_SIZE != 0 {
                        0
                    } else {
                        8
                    })
                    >= i32::from(oam_y)
                    || (i32::from(hram_io_ly) + 16)
                        < i32::from(oam_y))
                {
                    if cgb_mode == 0 {
                        let mut current: SpriteData = SpriteData {
                            sprite_number: 0,
                            x: 0,
                        };
                        current.sprite_number = sprite_number;
                        current.x = oam_x;
                        let mut place: u8;
                        place = number_of_sprites;
                        while place != 0 {
                            if compare_sprites(
                                &sprites_to_render[(i32::from(place) - 1) as usize],
                                &current,
                            ) < 0
                            {
                                break;
                            }
                            place = place.wrapping_sub(1);
                        }
                        if !(i32::from(place) >= MAX_SPRITES_LINE) {
                            let mut i: u8 = number_of_sprites;
                            while i32::from(i) > i32::from(place) {
                                sprites_to_render[usize::from(i)] = sprites_to_render
                                    [(i32::from(i) - 1) as usize];
                                i = i.wrapping_sub(1);
                            }
                            if i32::from(number_of_sprites) < MAX_SPRITES_LINE {
                                number_of_sprites = number_of_sprites.wrapping_add(1);
                            }
                            sprites_to_render[usize::from(place)] = current;
                        }
                    } else if !(i32::from(number_of_sprites) >= MAX_SPRITES_LINE) {
                        sprites_to_render[usize::from(number_of_sprites)].sprite_number = sprite_number;
                        sprites_to_render[usize::from(number_of_sprites)].x = oam_x;
                        number_of_sprites = number_of_sprites.wrapping_add(1);
                    }
                }
                sprite_number = sprite_number.wrapping_add(1);
            }
            sprite_number =
                number_of_sprites.wrapping_sub(1);
            while sprite_number != 0xff {
                let s: u8 = sprites_to_render[usize::from(sprite_number)].sprite_number;
                let mut py_1: u8;
                let t1_1: u8;
                let t2_1: u8;
                let oam_y_0: u8 = self.oam[(4 * i32::from(s)
                    + 0) as usize];
                let oam_x_0: u8 = self.oam[(4 * i32::from(s)
                    + 1) as usize];
                let oam_tile: u8 = (self.oam[(4 * i32::from(s)
                    + 2) as usize]
                    as i32
                    & (if self.lcdc() & LCDC_OBJ_SIZE != 0 {
                        0xfe
                    } else {
                        0xff
                    })) as u8;
                let oam_flags: u8 = self.oam[(4 * i32::from(s)
                    + 3) as usize];
                if !(oam_x_0 == 0
                    || i32::from(oam_x_0) >= 168)
                {
                    py_1 = (i32::from(hram_io_ly) - i32::from(oam_y_0)
                        + 16) as u8;
                    if i32::from(oam_flags) & OBJ_FLIP_Y != 0 {
                        py_1 = ((if self.lcdc()
                            & LCDC_OBJ_SIZE
                            != 0
                        {
                            15
                        } else {
                            7
                        }) - i32::from(py_1)) as u8;
                    }
                    if cgb_mode != 0 {
                        t1_1 = self.vram[(((i32::from(oam_flags) & OBJ_BANK)
                            << 10)
                            + VRAM_TILES_1
                            + i32::from(oam_tile) * 0x10
                            + 2 * i32::from(py_1))
                            as usize];
                        t2_1 = self.vram[(((i32::from(oam_flags) & OBJ_BANK)
                            << 10)
                            + VRAM_TILES_1
                            + i32::from(oam_tile) * 0x10
                            + 2 * i32::from(py_1)
                            + 1) as usize];
                    } else {
                        t1_1 = self.vram[(VRAM_TILES_1
                            + i32::from(oam_tile) * 0x10
                            + 2 * i32::from(py_1))
                            as usize];
                        t2_1 = self.vram[(VRAM_TILES_1
                            + i32::from(oam_tile) * 0x10
                            + 2 * i32::from(py_1)
                            + 1) as usize];
                    }
                    // Each column is written at most once per sprite, so
                    // the order the eight are visited in does not matter.
                    let indices = tile_bytes(t1_1, t2_1, i32::from(oam_flags) & OBJ_FLIP_X != 0);
                    let left = i32::from(oam_x_0) - 8;
                    let behind = i32::from(oam_flags) & OBJ_PRIORITY != 0;
                    let cgb_color = (((i32::from(oam_flags) & OBJ_CGB_PALETTE) << 2) + 0x20) as u8;
                    let dmg_palette = if i32::from(oam_flags) & OBJ_PALETTE != 0 { 4 } else { 0 };
                    let [left_half, right_half] = indices;
                    let row = left_half.to_le_bytes().into_iter().chain(right_half.to_le_bytes());
                    for (k, c_1) in row.enumerate() {
                        let Ok(x) = usize::try_from(left + k as i32) else {
                            continue;
                        };
                        if x >= usize::from(LCD_WIDTH) {
                            continue;
                        }
                        let (Some(pixel), Some(&prio)) = (pixels.get_mut(PAD + x), pixels_prio.get(PAD + x)) else {
                            continue;
                        };
                        if c_1 == 0 {
                            continue;
                        }
                        if cgb_mode != 0 {
                            let under = *pixel & 0x3 != 0;
                            if background_disabled || !(prio != 0 && under) && !(behind && under) {
                                *pixel = cgb_color + c_1;
                            }
                        } else if !(behind && *pixel & 0x3 != self.display.bg_palette[0]) {
                            *pixel = (self.display.sp_palette[usize::from(c_1) + dmg_palette]
                                | (i32::from(oam_flags) & OBJ_PALETTE) as u8)
                                & !(LCD_PALETTE_BG as u8);
                        }
                    }
                }
                sprite_number = sprite_number.wrapping_sub(1);
            }
        }
        let line = self.ly();
        if let Some(visible) = pixels.get(PAD..).and_then(|rest| rest.first_chunk::<160>()) {
            self.host.draw_line(&self.cgb, visible, line);
        }
    }
    pub fn init_lcd(&mut self) {
        self.direct.interlace = false;
        self.display.interlace_count = false;
        self.direct.frame_skip = false;
        self.display.frame_skip_count = false;
        self.display.window_clear = 0;
        self.display.window_y = 0;
    }
}
