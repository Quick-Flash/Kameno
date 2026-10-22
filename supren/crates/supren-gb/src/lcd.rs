/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! LCD scanline rendering: background, window and sprite pixels.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::core::*;

pub(crate) fn compare_sprites(sd1: &sprite_data, sd2: &sprite_data) -> i32 {
    let x_res = i32::from(sd1.x) - i32::from(sd2.x);
    if x_res != 0 {
        return x_res;
    }
    i32::from(sd1.sprite_number) - i32::from(sd2.sprite_number)
}

pub(crate) unsafe fn __gb_draw_line(gb: &mut gb_s) {
    let mut pixels: [u8; 160] = [0; 160];
    let hram_io_ly: u8 = gb.ly();
    let cgbMode: u8 = gb.cgb.cgbMode;
    if gb.display.lcd_draw_line.is_none() {
        return;
    }
    if gb.direct.frame_skip() && !gb.display.frame_skip_count() {
        return;
    }
    let mut pixelsPrio: [u8; 160] = [0; 160];
    if gb.direct.interlace() {
        if !gb.display.interlace_count()
            && hram_io_ly as i32 & 1 == 0
            || gb.display.interlace_count()
                && hram_io_ly as i32 & 1
                    == 1
        {
            if gb.lcdc() & LCDC_WINDOW_ENABLE != 0
                && hram_io_ly as i32 >= gb.display.WY as i32
                && (gb.wx() as i32) <= 166
            {
                gb.display.window_clear = gb.display.window_clear.wrapping_add(1);
            }
            return;
        }
    }
    if cgbMode != 0
        || gb.lcdc() & LCDC_BG_ENABLE != 0
    {
        let mut bg_y: u8 = 0;
        let mut disp_x: u8 = 0;
        let mut bg_x: u8 = 0;
        let mut idx: u8 = 0;
        let mut py: u8 = 0;
        let mut px: u8 = 0;
        let mut t1: u8 = 0;
        let mut t2: u8 = 0;
        let mut bg_map: u16 = 0;
        let mut tile: u16 = 0;
        bg_y = (hram_io_ly as i32
            + (gb.scy() as i32)) as u8;
        bg_map = ((if gb.lcdc() & LCDC_BG_MAP != 0 {
            VRAM_BMAP_2
        } else {
            VRAM_BMAP_1
        }) + (bg_y as i32 >> 3)
            * 0x20) as u16;
        disp_x = (LCD_WIDTH - 1) as u8;
        bg_x = (disp_x as i32 + (gb.scx() as i32))
            as u8;
        idx = gb.vram[(bg_map as i32
            + (bg_x as i32 >> 3))
            as usize];
        let mut idxAtt: u8 = gb.vram[(bg_map as i32
            + (bg_x as i32 >> 3)
            + 0x2000) as usize];
        py = (bg_y as i32 & 0x7) as u8;
        px = (7 - (bg_x as i32 & 0x7))
            as u8;
        if gb.lcdc() & LCDC_TILE_SELECT != 0 {
            tile =
                (VRAM_TILES_1 + idx as i32 * 0x10) as u16;
        } else {
            tile = (VRAM_TILES_2
                + (idx as i32 + 0x80)
                    % 0x100
                    * 0x10) as u16;
        }
        if cgbMode != 0 {
            if idxAtt as i32 & 0x8 != 0 {
                tile = (tile as i32 + 0x2000) as u16;
            }
            if idxAtt as i32 & 0x40 != 0 {
                tile = (tile as i32
                    + 2
                        * (7 - py as i32))
                    as u16;
            }
        }
        if idxAtt as i32 & 0x40 == 0 {
            tile = (tile as i32 + 2 * py as i32)
                as u16;
        }
        if cgbMode != 0
            && idxAtt as i32 & 0x20 != 0
        {
            t1 = ((gb.vram[tile as usize] as i32) << px as i32)
                as u8;
            t2 = ((gb.vram[(tile as i32 + 1) as usize]
                as i32)
                << px as i32) as u8;
        } else {
            t1 = (gb.vram[tile as usize] as i32 >> px as i32)
                as u8;
            t2 = (gb.vram[(tile as i32 + 1) as usize]
                as i32
                >> px as i32) as u8;
        }
        while disp_x != 0xff {
            let mut c: u8 = 0;
            if px as i32 == 8 {
                px = 0;
                bg_x = (disp_x as i32
                    + (gb.scx() as i32))
                    as u8;
                idx = gb.vram[(bg_map as i32
                    + (bg_x as i32 >> 3))
                    as usize];
                idxAtt = gb.vram[(bg_map as i32
                    + (bg_x as i32 >> 3)
                    + 0x2000) as usize];
                if gb.lcdc() & LCDC_TILE_SELECT != 0 {
                    tile = (VRAM_TILES_1 + idx as i32 * 0x10)
                        as u16;
                } else {
                    tile = (VRAM_TILES_2
                        + (idx as i32 + 0x80)
                            % 0x100
                            * 0x10) as u16;
                }
                if cgbMode != 0 {
                    if idxAtt as i32 & 0x8 != 0 {
                        tile =
                            (tile as i32 + 0x2000) as u16;
                    }
                    if idxAtt as i32 & 0x40 != 0 {
                        tile = (tile as i32
                            + 2
                                * (7 - py as i32))
                            as u16;
                    }
                }
                if idxAtt as i32 & 0x40 == 0 {
                    tile = (tile as i32
                        + 2 * py as i32)
                        as u16;
                }
                t1 = gb.vram[tile as usize];
                t2 = gb.vram[(tile as i32 + 1) as usize];
            }
            if cgbMode != 0
                && idxAtt as i32 & 0x20 != 0
            {
                c = (((t1 as i32 & 0x80)
                    >> 1
                    | t2 as i32 & 0x80)
                    >> 6) as u8;
                pixels[disp_x as usize] = (((idxAtt as i32
                    & 0x7)
                    << 2)
                    + c as i32) as u8;
                pixelsPrio[disp_x as usize] =
                    (idxAtt as i32 >> 7) as u8;
                t1 = ((t1 as i32) << 1) as u8;
                t2 = ((t2 as i32) << 1) as u8;
            } else {
                c = (t1 as i32 & 0x1
                    | (t2 as i32 & 0x1)
                        << 1) as u8;
                if cgbMode != 0 {
                    pixels[disp_x as usize] =
                        (((idxAtt as i32 & 0x7)
                            << 2)
                            + c as i32) as u8;
                    pixelsPrio[disp_x as usize] =
                        (idxAtt as i32 >> 7) as u8;
                } else {
                    pixels[disp_x as usize] = gb.display.bg_palette[c as usize];
                    pixels[disp_x as usize] =
                        (pixels[disp_x as usize] as i32 | LCD_PALETTE_BG) as u8;
                }
                t1 = (t1 as i32 >> 1) as u8;
                t2 = (t2 as i32 >> 1) as u8;
            }
            px = px.wrapping_add(1);
            disp_x = disp_x.wrapping_sub(1);
        }
    }
    if gb.lcdc() & LCDC_WINDOW_ENABLE != 0
        && hram_io_ly as i32 >= gb.display.WY as i32
        && (gb.wx() as i32) <= 166
    {
        let mut win_line: u16 = 0;
        let mut tile_0: u16 = 0;
        let mut disp_x_0: u8 = 0;
        let mut win_x: u8 = 0;
        let mut py_0: u8 = 0;
        let mut px_0: u8 = 0;
        let mut idx_0: u8 = 0;
        let mut t1_0: u8 = 0;
        let mut t2_0: u8 = 0;
        let mut end: u8 = 0;
        win_line = (if gb.lcdc() & LCDC_WINDOW_MAP != 0
        {
            VRAM_BMAP_2
        } else {
            VRAM_BMAP_1
        }) as u16;
        win_line = (win_line as i32
            + (gb.display.window_clear as i32 >> 3)
                * 0x20) as u16;
        disp_x_0 = (LCD_WIDTH - 1) as u8;
        win_x = (disp_x_0 as i32
            - (gb.wx() as i32)
            + 7) as u8;
        py_0 = (gb.display.window_clear as i32 & 0x7)
            as u8;
        px_0 = (7 - (win_x as i32 & 0x7))
            as u8;
        idx_0 = gb.vram[(win_line as i32
            + (win_x as i32 >> 3))
            as usize];
        let mut idxAtt_0: u8 = gb.vram[(win_line as i32
            + (win_x as i32 >> 3)
            + 0x2000)
            as usize];
        if gb.lcdc() & LCDC_TILE_SELECT != 0 {
            tile_0 = (VRAM_TILES_1 + idx_0 as i32 * 0x10)
                as u16;
        } else {
            tile_0 = (VRAM_TILES_2
                + (idx_0 as i32 + 0x80)
                    % 0x100
                    * 0x10) as u16;
        }
        if cgbMode != 0 {
            if idxAtt_0 as i32 & 0x8 != 0 {
                tile_0 = (tile_0 as i32 + 0x2000) as u16;
            }
            if idxAtt_0 as i32 & 0x40 != 0 {
                tile_0 = (tile_0 as i32
                    + 2
                        * (7 - py_0 as i32))
                    as u16;
            }
        }
        if idxAtt_0 as i32 & 0x40 == 0 {
            tile_0 = (tile_0 as i32
                + 2 * py_0 as i32)
                as u16;
        }
        if cgbMode != 0
            && idxAtt_0 as i32 & 0x20 != 0
        {
            t1_0 = ((gb.vram[tile_0 as usize] as i32)
                << px_0 as i32) as u8;
            t2_0 = ((gb.vram[(tile_0 as i32 + 1) as usize]
                as i32)
                << px_0 as i32) as u8;
        } else {
            t1_0 = (gb.vram[tile_0 as usize] as i32 >> px_0 as i32)
                as u8;
            t2_0 = (gb.vram[(tile_0 as i32 + 1) as usize]
                as i32
                >> px_0 as i32) as u8;
        }
        end = ((if ((gb.wx() as i32)) < 7 {
            0
        } else {
            (gb.wx() as i32) - 7
        }) - 1) as u8;
        while disp_x_0 as i32 != end as i32 {
            let mut c_0: u8 = 0;
            if px_0 as i32 == 8 {
                px_0 = 0;
                win_x = (disp_x_0 as i32
                    - (gb.wx() as i32)
                    + 7) as u8;
                idx_0 = gb.vram[(win_line as i32
                    + (win_x as i32 >> 3))
                    as usize];
                idxAtt_0 = gb.vram[(win_line as i32
                    + (win_x as i32 >> 3)
                    + 0x2000) as usize];
                if gb.lcdc() & LCDC_TILE_SELECT != 0 {
                    tile_0 = (VRAM_TILES_1
                        + idx_0 as i32 * 0x10)
                        as u16;
                } else {
                    tile_0 = (VRAM_TILES_2
                        + (idx_0 as i32 + 0x80)
                            % 0x100
                            * 0x10) as u16;
                }
                if cgbMode != 0 {
                    if idxAtt_0 as i32 & 0x8 != 0 {
                        tile_0 = (tile_0 as i32 + 0x2000)
                            as u16;
                    }
                    if idxAtt_0 as i32 & 0x40 != 0 {
                        tile_0 = (tile_0 as i32
                            + 2
                                * (7 - py_0 as i32))
                            as u16;
                    }
                }
                if idxAtt_0 as i32 & 0x40 == 0 {
                    tile_0 = (tile_0 as i32
                        + 2 * py_0 as i32)
                        as u16;
                }
                t1_0 = gb.vram[tile_0 as usize];
                t2_0 =
                    gb.vram[(tile_0 as i32 + 1) as usize];
            }
            if idxAtt_0 as i32 & 0x20 != 0 {
                c_0 = (((t1_0 as i32 & 0x80)
                    >> 1
                    | t2_0 as i32 & 0x80)
                    >> 6) as u8;
                pixels[disp_x_0 as usize] =
                    (((idxAtt_0 as i32 & 0x7)
                        << 2)
                        + c_0 as i32) as u8;
                pixelsPrio[disp_x_0 as usize] =
                    (idxAtt_0 as i32 >> 7) as u8;
                t1_0 = ((t1_0 as i32) << 1) as u8;
                t2_0 = ((t2_0 as i32) << 1) as u8;
            } else {
                c_0 = (t1_0 as i32 & 0x1
                    | (t2_0 as i32 & 0x1)
                        << 1) as u8;
                if cgbMode != 0 {
                    pixels[disp_x_0 as usize] =
                        (((idxAtt_0 as i32 & 0x7)
                            << 2)
                            + c_0 as i32) as u8;
                    pixelsPrio[disp_x_0 as usize] =
                        (idxAtt_0 as i32 >> 7) as u8;
                } else {
                    pixels[disp_x_0 as usize] = gb.display.bg_palette[c_0 as usize];
                    pixels[disp_x_0 as usize] = (pixels[disp_x_0 as usize] as i32
                        | LCD_PALETTE_BG)
                        as u8;
                }
                t1_0 = (t1_0 as i32 >> 1) as u8;
                t2_0 = (t2_0 as i32 >> 1) as u8;
            }
            px_0 = px_0.wrapping_add(1);
            disp_x_0 = disp_x_0.wrapping_sub(1);
        }
        gb.display.window_clear = gb.display.window_clear.wrapping_add(1);
    }
    if gb.lcdc() & LCDC_OBJ_ENABLE != 0 {
        let mut sprite_number: u8 = 0;
        let mut number_of_sprites: u8 = 0;
        let mut sprites_to_render: [sprite_data; 11] = [sprite_data {
            sprite_number: 0,
            x: 0,
        }; 11];
        sprite_number = 0;
        while (sprite_number as i32) < NUM_SPRITES {
            let mut OY: u8 = gb.oam[(4
                * sprite_number as i32
                + 0) as usize];
            let mut OX: u8 = gb.oam[(4
                * sprite_number as i32
                + 1) as usize];
            if !(hram_io_ly as i32
                + (if gb.lcdc() & LCDC_OBJ_SIZE != 0 {
                    0
                } else {
                    8
                })
                >= OY as i32
                || (hram_io_ly as i32 + 16)
                    < OY as i32)
            {
                if cgbMode == 0 {
                    let mut current: sprite_data = sprite_data {
                        sprite_number: 0,
                        x: 0,
                    };
                    current.sprite_number = sprite_number;
                    current.x = OX;
                    let mut place: u8 = 0;
                    place = number_of_sprites;
                    while place != 0 {
                        if compare_sprites(
                            &sprites_to_render[(place as i32 - 1) as usize],
                            &current,
                        ) < 0
                        {
                            break;
                        }
                        place = place.wrapping_sub(1);
                    }
                    if !(place as i32 >= MAX_SPRITES_LINE) {
                        let mut i: u8 = number_of_sprites;
                        while i as i32 > place as i32 {
                            sprites_to_render[i as usize] = sprites_to_render
                                [(i as i32 - 1) as usize];
                            i = i.wrapping_sub(1);
                        }
                        if (number_of_sprites as i32) < MAX_SPRITES_LINE {
                            number_of_sprites = number_of_sprites.wrapping_add(1);
                        }
                        sprites_to_render[place as usize] = current;
                    }
                } else if !(number_of_sprites as i32 >= MAX_SPRITES_LINE) {
                    sprites_to_render[number_of_sprites as usize].sprite_number = sprite_number;
                    sprites_to_render[number_of_sprites as usize].x = OX;
                    number_of_sprites = number_of_sprites.wrapping_add(1);
                }
            }
            sprite_number = sprite_number.wrapping_add(1);
        }
        sprite_number =
            (number_of_sprites as i32 - 1) as u8;
        while sprite_number != 0xff {
            let mut s: u8 = sprites_to_render[sprite_number as usize].sprite_number;
            let mut py_1: u8 = 0;
            let mut t1_1: u8 = 0;
            let mut t2_1: u8 = 0;
            let mut dir: u8 = 0;
            let mut start: u8 = 0;
            let mut end_0: u8 = 0;
            let mut shift: u8 = 0;
            let mut disp_x_1: u8 = 0;
            let mut OY_0: u8 = gb.oam[(4 * s as i32
                + 0) as usize];
            let mut OX_0: u8 = gb.oam[(4 * s as i32
                + 1) as usize];
            let mut OT: u8 = (gb.oam[(4 * s as i32
                + 2) as usize]
                as i32
                & (if gb.lcdc() & LCDC_OBJ_SIZE != 0 {
                    0xfe
                } else {
                    0xff
                })) as u8;
            let mut OF: u8 = gb.oam[(4 * s as i32
                + 3) as usize];
            if !(OX_0 == 0
                || OX_0 as i32 >= 168)
            {
                py_1 = (hram_io_ly as i32 - OY_0 as i32
                    + 16) as u8;
                if OF as i32 & OBJ_FLIP_Y != 0 {
                    py_1 = ((if gb.lcdc()
                        & LCDC_OBJ_SIZE
                        != 0
                    {
                        15
                    } else {
                        7
                    }) - py_1 as i32) as u8;
                }
                if cgbMode != 0 {
                    t1_1 = gb.vram[(((OF as i32 & OBJ_BANK)
                        << 10)
                        + VRAM_TILES_1
                        + OT as i32 * 0x10
                        + 2 * py_1 as i32)
                        as usize];
                    t2_1 = gb.vram[(((OF as i32 & OBJ_BANK)
                        << 10)
                        + VRAM_TILES_1
                        + OT as i32 * 0x10
                        + 2 * py_1 as i32
                        + 1) as usize];
                } else {
                    t1_1 = gb.vram[(VRAM_TILES_1
                        + OT as i32 * 0x10
                        + 2 * py_1 as i32)
                        as usize];
                    t2_1 = gb.vram[(VRAM_TILES_1
                        + OT as i32 * 0x10
                        + 2 * py_1 as i32
                        + 1) as usize];
                }
                if OF as i32 & OBJ_FLIP_X != 0 {
                    dir = 1;
                    start = (if (OX_0 as i32) < 8 {
                        0
                    } else {
                        OX_0 as i32 - 8
                    }) as u8;
                    end_0 = (if (OX_0 as i32) < 160 {
                        OX_0 as i32
                    } else {
                        160
                    }) as u8;
                    shift = (8 - OX_0 as i32
                        + start as i32) as u8;
                } else {
                    dir = 0xff;
                    start = ((if (OX_0 as i32) < 160 {
                        OX_0 as i32
                    } else {
                        160
                    }) - 1) as u8;
                    end_0 = ((if (OX_0 as i32) < 8 {
                        0
                    } else {
                        OX_0 as i32 - 8
                    }) - 1) as u8;
                    shift = (OX_0 as i32
                        - (start as i32 + 1))
                        as u8;
                }
                t1_1 = (t1_1 as i32 >> shift as i32) as u8;
                t2_1 = (t2_1 as i32 >> shift as i32) as u8;
                disp_x_1 = start;
                while disp_x_1 as i32 != end_0 as i32 {
                    let mut c_1: u8 = (t1_1 as i32 & 0x1
                        | (t2_1 as i32 & 0x1)
                            << 1)
                        as u8;
                    if cgbMode != 0 {
                        let mut isBackgroundDisabled: u8 = (c_1 != 0
                            && gb.lcdc()
                                & LCDC_BG_ENABLE
                                == 0)
                            as i32
                            as u8;
                        let mut isPixelPriorityNonConflicting: u8 =
                            (c_1 != 0
                                && !(pixelsPrio[disp_x_1 as usize] != 0
                                    && pixels[disp_x_1 as usize] as i32
                                        & 0x3
                                        != 0)
                                && !(OF as i32 & OBJ_PRIORITY != 0
                                    && pixels[disp_x_1 as usize] as i32
                                        & 0x3
                                        != 0)) as i32
                                as u8;
                        if isBackgroundDisabled != 0
                            || isPixelPriorityNonConflicting != 0
                        {
                            pixels[disp_x_1 as usize] = (((OF as i32
                                & OBJ_CGB_PALETTE)
                                << 2)
                                + c_1 as i32
                                + 0x20)
                                as u8;
                        }
                    } else if c_1 != 0
                        && !(OF as i32 & OBJ_PRIORITY != 0
                            && !(pixels[disp_x_1 as usize] as i32
                                & 0x3
                                == gb.display.bg_palette[0]
                                    as i32))
                    {
                        pixels[disp_x_1 as usize] = (if OF as i32 & OBJ_PALETTE != 0
                        {
                            gb.display.sp_palette
                                [(c_1 as i32 + 4) as usize]
                                as i32
                        } else {
                            gb.display.sp_palette[c_1 as usize] as i32
                        }) as u8;
                        pixels[disp_x_1 as usize] = (pixels[disp_x_1 as usize]
                            as i32
                            | OF as i32 & OBJ_PALETTE)
                            as u8;
                        pixels[disp_x_1 as usize] =
                            (pixels[disp_x_1 as usize] as i32 & !LCD_PALETTE_BG)
                                as u8;
                    }
                    t1_1 = (t1_1 as i32 >> 1) as u8;
                    t2_1 = (t2_1 as i32 >> 1) as u8;
                    disp_x_1 =
                        (disp_x_1 as i32 + dir as i32) as u8;
                }
            }
            sprite_number = sprite_number.wrapping_sub(1);
        }
    }
    (*gb)
        .display
        .lcd_draw_line
        .expect("non-null function pointer")(
        gb,
        &pixels,
        gb.ly(),
    );
}

pub unsafe fn gb_init_lcd(
    gb: &mut gb_s,
    mut lcd_draw_line: Option<fn(&mut gb_s, &[u8], u8) -> ()>,
) {
    gb.display.lcd_draw_line = lcd_draw_line;
    gb.direct.set_interlace((false_0 != 0) as bool);
    gb.display.set_interlace_count((false_0 != 0) as bool);
    gb.direct.set_frame_skip((false_0 != 0) as bool);
    gb.display.set_frame_skip_count((false_0 != 0) as bool);
    gb.display.window_clear = 0;
    gb.display.WY = 0;
}
