/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{
    BackgroundTileCacheEntry, TileRow, nes_draw_background_tile, nes_draw_background_tile_cached,
};

fn slot(lo: u8, hi: u8, palette: u8) -> usize {
    let pattern = u32::from(lo) | (u32::from(hi) << 8);
    let key = (pattern | (u32::from(palette) << 14)).wrapping_mul(0x9e37_79b1);
    (key >> 26) as usize
}

fn palette_key(palette: &[u32; 16], palette_index: u8) -> u32 {
    let base = usize::from(palette_index);
    u32::from_le_bytes([
        palette[base] as u8,
        palette[base + 1] as u8,
        palette[base + 2] as u8,
        palette[base + 3] as u8,
    ])
}

fn render_cached(
    cache: &mut [BackgroundTileCacheEntry; 64],
    palette: &[u32; 16],
    show_left: bool,
    opacity: &mut [u8; 256],
    output: &mut [u8; 256],
    x: u8,
    tile: TileRow,
) {
    nes_draw_background_tile_cached(
        cache,
        palette,
        show_left,
        (opacity, output),
        x,
        tile,
        palette_key(palette, tile.palette),
    );
}

#[test]
fn complete_edge_tiles_preserve_neighboring_pixels() {
    let palette = core::array::from_fn(|index| index as u32 * 0x0101_0101);
    let mut opacity = [0xa5; 256];
    let mut output = [u8::MAX; 256];
    nes_draw_background_tile(
        &palette,
        false,
        &mut opacity,
        &mut output,
        248,
        TileRow { lo: 0x81, hi: 0x42, palette: 12 },
    );
    assert_eq!(&output[248..], &[13, 14, 12, 12, 12, 12, 14, 13]);
    assert_eq!(&opacity[248..], &[1, 1, 0, 0, 0, 0, 1, 1]);
    assert!(output[..248].iter().all(|&pixel| pixel == u8::MAX));
    assert!(opacity[..248].iter().all(|&pixel| pixel == 0xa5));
    nes_draw_background_tile(
        &palette,
        false,
        &mut opacity,
        &mut output,
        0,
        TileRow { lo: 0xff, hi: 0xff, palette: 12 },
    );
    assert_eq!(&output[..8], &[0; 8]);
    assert_eq!(&opacity[..8], &[0; 8]);
    assert!(output[8..248].iter().all(|&pixel| pixel == u8::MAX));
}

#[test]
fn background_tile_decodes_all_bitplanes_and_left_edge_clipping() {
    let palette = core::array::from_fn(|index| (0x20 + index as u32) * 0x0101_0101);
    for lo in 0_u16..=u8::MAX.into() {
        for hi in 0_u16..=u8::MAX.into() {
            for show_background_left in [false, true] {
                let mut bg_opaque = [0xa5; 256];
                let mut output = [u8::MAX; 256];
                nes_draw_background_tile(
                    &palette,
                    show_background_left,
                    &mut bg_opaque,
                    &mut output,
                    3,
                    TileRow { lo: lo as u8, hi: hi as u8, palette: 8 },
                );

                for pixel in 0..8 {
                    let shift = 7 - pixel;
                    let value = ((lo as u8 >> shift) & 1) | (((hi as u8 >> shift) & 1) << 1);
                    let index = 3 + pixel;
                    if index < 8 && !show_background_left {
                        assert_eq!(bg_opaque[index], 0);
                        assert_eq!(output[index], palette[0] as u8);
                    } else {
                        assert_eq!(bg_opaque[index], u8::from(value != 0));
                        assert_eq!(output[index], palette[8 + usize::from(value)] as u8);
                    }
                }
            }
        }
    }
}

#[test]
fn zeroed_cache_entry_matches_zero_pattern_and_palette() {
    let palette = [0; 16];
    let mut cache = [BackgroundTileCacheEntry::default(); 64];
    let mut expected_opacity = [0x5a; 256];
    let mut expected_output = [0xa5; 256];
    let mut actual_opacity = expected_opacity;
    let mut actual_output = expected_output;
    nes_draw_background_tile(
        &palette,
        true,
        &mut expected_opacity,
        &mut expected_output,
        16,
        TileRow { lo: 0, hi: 0, palette: 0 },
    );
    render_cached(
        &mut cache,
        &palette,
        true,
        &mut actual_opacity,
        &mut actual_output,
        16,
        TileRow { lo: 0, hi: 0, palette: 0 },
    );
    assert_eq!(actual_opacity, expected_opacity);
    assert_eq!(actual_output, expected_output);
    assert_eq!(cache[0].pattern, 0);
    assert_eq!(cache[0].palette, 0);
    assert_eq!(cache[0].pixels, [0; 8]);
    assert_eq!(cache[0].opaque, [0; 8]);
}

#[test]
fn cache_miss_matches_reference_and_exact_key_hit_copies_entry() {
    let palette = core::array::from_fn(|index| (0x20 + index as u32) * 0x0101_0101);
    let lo = 0x96;
    let hi = 0x69;
    let palette_index = 4;
    let mut cache = [BackgroundTileCacheEntry::default(); 64];
    let mut expected_opacity = [0x5a; 256];
    let mut expected_output = [0xa5; 256];
    let mut actual_opacity = expected_opacity;
    let mut actual_output = expected_output;
    nes_draw_background_tile(
        &palette,
        true,
        &mut expected_opacity,
        &mut expected_output,
        24,
        TileRow { lo, hi, palette: palette_index },
    );
    render_cached(
        &mut cache,
        &palette,
        true,
        &mut actual_opacity,
        &mut actual_output,
        24,
        TileRow { lo, hi, palette: palette_index },
    );
    assert_eq!(actual_opacity, expected_opacity);
    assert_eq!(actual_output, expected_output);

    let entry = &mut cache[slot(lo, hi, palette_index)];
    assert_eq!(entry.pattern, u32::from(lo) | (u32::from(hi) << 8));
    entry.pixels = [0x9b; 8];
    entry.opaque = [0x7c; 8];
    actual_opacity.fill(0x5a);
    actual_output.fill(0xa5);
    render_cached(
        &mut cache,
        &palette,
        true,
        &mut actual_opacity,
        &mut actual_output,
        24,
        TileRow { lo, hi, palette: palette_index },
    );
    assert_eq!(&actual_output[24..32], &[0x9b; 8]);
    assert_eq!(&actual_opacity[24..32], &[0x7c; 8]);
    assert_eq!(&actual_output[..24], &[0xa5; 24]);
    assert_eq!(&actual_opacity[..24], &[0x5a; 24]);
}

#[test]
fn hash_collision_with_changed_pattern_forces_miss() {
    let palette = core::array::from_fn(|index| (index as u32 + 1) * 0x0101_0101);
    let first = (0, 1);
    let collision = (0, 61);
    let palette_index = 8;
    let mut cache = [BackgroundTileCacheEntry::default(); 64];
    assert_eq!(
        slot(first.0, first.1, palette_index),
        slot(collision.0, collision.1, palette_index)
    );

    for (lo, hi) in [first, collision, first] {
        let mut expected_opacity = [0x5a; 256];
        let mut expected_output = [0xa5; 256];
        let mut actual_opacity = expected_opacity;
        let mut actual_output = expected_output;
        nes_draw_background_tile(
            &palette,
            true,
            &mut expected_opacity,
            &mut expected_output,
            40,
            TileRow { lo, hi, palette: palette_index },
        );
        render_cached(
            &mut cache,
            &palette,
            true,
            &mut actual_opacity,
            &mut actual_output,
            40,
            TileRow { lo, hi, palette: palette_index },
        );
        assert_eq!(actual_opacity, expected_opacity);
        assert_eq!(actual_output, expected_output);
        assert_eq!(
            cache[slot(lo, hi, palette_index)].pattern,
            u32::from(lo) | (u32::from(hi) << 8)
        );
    }
}

#[test]
fn palette_change_invalidates_same_pattern_entry() {
    let mut palette = core::array::from_fn(|index| (index as u32 + 1) * 0x0101_0101);
    let mut cache = [BackgroundTileCacheEntry::default(); 64];
    let (lo, hi, palette_index) = (0x5a, 0xa5, 12);
    let slot = slot(lo, hi, palette_index);
    let mut first = [0; 256];
    let mut opacity = [0; 256];
    render_cached(
        &mut cache,
        &palette,
        true,
        &mut opacity,
        &mut first,
        32,
        TileRow { lo, hi, palette: palette_index },
    );
    let old_key = cache[slot].palette;
    palette[14] ^= 0x0101_0101;
    let mut expected = [0; 256];
    let mut actual = [0; 256];
    let mut expected_opacity = [0; 256];
    let mut actual_opacity = [0; 256];
    nes_draw_background_tile(
        &palette,
        true,
        &mut expected_opacity,
        &mut expected,
        32,
        TileRow { lo, hi, palette: palette_index },
    );
    render_cached(
        &mut cache,
        &palette,
        true,
        &mut actual_opacity,
        &mut actual,
        32,
        TileRow { lo, hi, palette: palette_index },
    );
    assert_ne!(cache[slot].palette, old_key);
    assert_eq!(actual_opacity, expected_opacity);
    assert_eq!(actual, expected);
    assert_ne!(&actual[32..40], &first[32..40]);
}

#[test]
fn palette_generation_refreshes_masked_mirrored_palette_keys() {
    let mut instance = super::Machine::boxed();
    for (index, value) in instance.ppu.palette_indexes.iter_mut().enumerate() {
        *value = 0x80 | index as u8;
    }

    super::nes_palette_generate_state(&mut instance.ppu);
    let ppu = &instance.ppu;
    let colors = &ppu.background_palette;
    for (group, &key) in ppu.background_palette_keys.iter().enumerate() {
        let base = group * 4;
        assert_eq!(
            key,
            u32::from_le_bytes([
                colors[base] as u8,
                colors[base + 1] as u8,
                colors[base + 2] as u8,
                colors[base + 3] as u8,
            ])
        );
    }
    assert_eq!(colors[0], colors[4]);
    assert_eq!(colors[0], colors[8]);
    assert_eq!(colors[0], colors[12]);

    let old_key = ppu.background_palette_keys[1];
    instance.ppu.palette_indexes[6] ^= 1;
    super::nes_palette_generate_state(&mut instance.ppu);
    assert_ne!(instance.ppu.background_palette_keys[1], old_key);
}

#[test]
fn left_clip_uses_current_backdrop_after_raw_cache_hit() {
    let mut palette = core::array::from_fn(|index| (index as u32 + 0x20) * 0x0101_0101);
    let mut cache = [BackgroundTileCacheEntry::default(); 64];
    let (lo, hi, palette_index) = (0x81, 0x42, 4);
    let mut warm_output = [0; 256];
    let mut warm_opacity = [0; 256];
    render_cached(
        &mut cache,
        &palette,
        true,
        &mut warm_opacity,
        &mut warm_output,
        0,
        TileRow { lo, hi, palette: palette_index },
    );
    palette[0] = 0x77_77_77_77;
    let mut expected = [0xa5; 256];
    let mut actual = expected;
    let mut expected_opacity = [0x5a; 256];
    let mut actual_opacity = expected_opacity;
    nes_draw_background_tile(
        &palette,
        false,
        &mut expected_opacity,
        &mut expected,
        3,
        TileRow { lo, hi, palette: palette_index },
    );
    render_cached(
        &mut cache,
        &palette,
        false,
        &mut actual_opacity,
        &mut actual,
        3,
        TileRow { lo, hi, palette: palette_index },
    );
    assert_eq!(actual_opacity, expected_opacity);
    assert_eq!(actual, expected);
    assert_eq!(&actual[3..8], &[0x77; 5]);
    assert_eq!(&actual_opacity[3..8], &[0; 5]);
    assert_eq!(&actual[..3], &[0xa5; 3]);
}
