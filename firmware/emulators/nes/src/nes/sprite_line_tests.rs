/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{SpriteLine, SpriteLineEntry, nes_render_sprite_line};
use crate::registers::{PpuMask, PpuStatus, SpriteAttributes, SpriteTile};

fn sprite_entry(sprite_id: u8, x: u8, attributes: u8, bit0: u8, bit1: u8) -> SpriteLineEntry {
    SpriteLineEntry {
        sprite_id,
        sprite_info: crate::registers::Sprite {
            y: 0,
            tile: SpriteTile::from_bits(0),
            attributes: SpriteAttributes::from_bits(attributes),
            x,
        },
        bit0,
        bit1,
    }
}

#[test]
fn lower_behind_background_sprite_masks_higher_sprite() {
    let blank = sprite_entry(2, 0, 0, 0, 0);
    let mut line = SpriteLine {
        sprite_numbers: 2,
        sprite: [blank; 8],
    };
    // Slot 0 is the lower-numbered sprite, behind the background. Slot 1
    // is a front sprite on the same pixels, as SMB3 stacks a mask over an
    // item rising out of a block.
    line.sprite[0] = sprite_entry(1, 10, 0x20, 0x80, 0);
    line.sprite[1] = sprite_entry(2, 10, 0x00, 0xc0, 0);
    let palette = core::array::from_fn(|index| (0x20 + index as u32) * 0x0101_0101);
    let mut bg_opaque = [0; 256];
    bg_opaque[10] = 1;
    let mut output = [u8::MAX; 256];
    let mut status = PpuStatus::default();

    nes_render_sprite_line(
        &line,
        &palette,
        &bg_opaque,
        PpuMask::from_bits(0x1e),
        &mut status,
        &mut output,
    );

    // Mask wins x=10 and loses to opaque background: background shows.
    assert_eq!(output[10], u8::MAX);
    // At x=11 only the front sprite has a pixel, so it draws.
    assert_eq!(output[11], palette[1] as u8);

    // Over transparent background the mask sprite itself draws.
    bg_opaque[10] = 0;
    output.fill(u8::MAX);
    nes_render_sprite_line(
        &line,
        &palette,
        &bg_opaque,
        PpuMask::from_bits(0x1e),
        &mut status,
        &mut output,
    );
    assert_eq!(output[10], palette[1] as u8);
}

#[test]
fn sprite_pixel_order_and_behind_background_are_preserved() {
    let blank = sprite_entry(1, 0, 0, 0, 0);
    let mut line = SpriteLine {
        sprite_numbers: 1,
        sprite: [blank; 8],
    };
    line.sprite[0] = sprite_entry(0, 10, 0x20, 0x80, 0);
    let palette = core::array::from_fn(|index| (0x20 + index as u32) * 0x0101_0101);
    let mut bg_opaque = [0; 256];
    bg_opaque[10] = 1;
    let mut output = [u8::MAX; 256];
    let mut status = PpuStatus::default();

    nes_render_sprite_line(
        &line,
        &palette,
        &bg_opaque,
        PpuMask::from_bits(0x1e),
        &mut status,
        &mut output,
    );

    assert_eq!(output[10], u8::MAX);
    assert!(status.contains(PpuStatus::SPRITE_ZERO_HIT));

    line.sprite[0] = sprite_entry(1, 10, 0x40, 0x80, 0);
    bg_opaque[10] = 0;
    output.fill(u8::MAX);
    status = PpuStatus::default();
    nes_render_sprite_line(
        &line,
        &palette,
        &bg_opaque,
        PpuMask::from_bits(0x16),
        &mut status,
        &mut output,
    );

    assert_eq!(output[10], u8::MAX);
    assert_eq!(output[17], palette[1] as u8);
    assert!(!status.contains(PpuStatus::SPRITE_ZERO_HIT));
}

#[test]
fn sprite_zero_hit_respects_left_edge_masks() {
    let blank = sprite_entry(0, 0, 0, 0, 0);
    let mut line = SpriteLine {
        sprite_numbers: 1,
        sprite: [blank; 8],
    };
    line.sprite[0] = sprite_entry(0, 4, 0, 0x80, 0);
    let palette = [0; 16];
    let mut bg_opaque = [0; 256];
    bg_opaque[4] = 1;
    let mut output = [0; 256];
    let mut status = PpuStatus::default();

    nes_render_sprite_line(
        &line,
        &palette,
        &bg_opaque,
        PpuMask::from_bits(0x1c),
        &mut status,
        &mut output,
    );
    assert!(!status.contains(PpuStatus::SPRITE_ZERO_HIT));

    nes_render_sprite_line(
        &line,
        &palette,
        &bg_opaque,
        PpuMask::from_bits(0x1e),
        &mut status,
        &mut output,
    );
    assert!(status.contains(PpuStatus::SPRITE_ZERO_HIT));
}
