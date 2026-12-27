/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{
    LineJob, SpriteLine, SpriteLineEntry, TileRow, line_job_zero_hit,
    nes_draw_background_pixel, nes_render_sprite_line, render_line_job,
};
use crate::registers::{PpuMask, PpuStatus, Sprite, SpriteAttributes, SpriteTile};

fn entry(sprite_id: u8, x: u8, attributes: u8, bit0: u8, bit1: u8) -> SpriteLineEntry {
    SpriteLineEntry {
        sprite_id,
        sprite_info: Sprite {
            y: 0,
            tile: SpriteTile::from_bits(0),
            attributes: SpriteAttributes::from_bits(attributes),
            x,
        },
        bit0,
        bit1,
    }
}

fn job(fine_x: u8, mask: u8) -> LineJob {
    let blank = entry(1, 0, 0, 0, 0);
    let mut sprites = SpriteLine {
        sprite_numbers: 4,
        sprite: [blank; 8],
    };
    sprites.sprite[0] = entry(0, 7, 0x40, 0xa5, 0x5a);
    sprites.sprite[1] = entry(1, 7, 0x20, 0xf0, 0x0f);
    sprites.sprite[2] = entry(2, 250, 0, 0x81, 0x42);
    sprites.sprite[3] = entry(3, 255, 0x40, 0xff, 0xff);
    LineJob {
        background: core::array::from_fn(|index| TileRow {
            lo: (index as u8).wrapping_mul(31).wrapping_add(0x5a),
            hi: (index as u8).wrapping_mul(53).wrapping_add(0xa5),
            palette: ((index as u8) & 3) << 2,
        }),
        fine_x,
        mask,
        palette_indexes: core::array::from_fn(|index| {
            ((index as u8).wrapping_mul(7).wrapping_add(0x2d)) & 63
        }),
        sprites,
    }
}

fn palettes(job: &LineJob) -> ([u32; 16], [u32; 16]) {
    let mut all = [0_u32; 32];
    for (color, &index) in all.iter_mut().zip(job.palette_indexes.iter()) {
        *color = u32::from(index & 63) * 0x0101_0101;
    }
    for group in 1..8 {
        all[group * 4] = all[0];
    }
    let background = core::array::from_fn(|index| all[index]);
    let sprites = core::array::from_fn(|index| all[index + 16]);
    (background, sprites)
}

fn indexed_reference(job: &LineJob) -> ([u8; 256], [u8; 256], PpuStatus) {
    let mask = PpuMask::from_bits(job.mask);
    let (background, sprites) = palettes(job);
    let mut opaque = [0_u8; 256];
    let mut output = [0xacu8; 256];
    if mask.show_background() {
        for x in 0..256 {
            let source = x + usize::from(job.fine_x & 7);
            let tile = job.background[source >> 3];
            let bit = 7 - (source & 7);
            let value = ((tile.lo >> bit) & 1) | (((tile.hi >> bit) & 1) << 1);
            nes_draw_background_pixel(
                &background,
                mask.show_background_left(),
                &mut opaque,
                &mut output,
                x as u8,
                (tile.palette & 12) | value,
            );
        }
    } else {
        output.fill(background[0] as u8);
    }
    let mut status = PpuStatus::default();
    if mask.show_sprites() {
        nes_render_sprite_line(
            &job.sprites,
            &sprites,
            &opaque,
            mask,
            &mut status,
            &mut output,
        );
    }
    (output, opaque, status)
}

#[test]
fn job_pixels_match_indexed_path_for_fine_scroll_masks_clipping_and_sprites() {
    for fine_x in 0..8 {
        for mask in [0x00, 0x08, 0x0a, 0x10, 0x14, 0x1e] {
            let job = job(fine_x, mask);
            let (expected, _, _) = indexed_reference(&job);
            let mut actual = [0xacu8; 256];
            render_line_job(&job, &mut actual);
            assert_eq!(actual, expected, "fine_x={fine_x}, mask={mask:#04x}");
        }
    }
}

#[test]
fn zero_hit_matches_indexed_path_for_scroll_and_left_edge_masks() {
    for fine_x in 0..8 {
        for mask in [0x18, 0x1a, 0x1c, 0x1e] {
            let mut job = job(fine_x, mask);
            job.sprites.sprite_numbers = 1;
            job.sprites.sprite[0] = entry(0, 7, 0x40, 0xa5, 0x5a);
            let (_, _, indexed_status) = indexed_reference(&job);
            let mut job_status = PpuStatus::default();
            line_job_zero_hit(&job, &mut job_status);
            assert_eq!(
                job_status.contains(PpuStatus::SPRITE_ZERO_HIT),
                indexed_status.contains(PpuStatus::SPRITE_ZERO_HIT),
                "fine_x={fine_x}, mask={mask:#04x}"
            );
        }
    }
}
