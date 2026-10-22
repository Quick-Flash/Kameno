/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Packed RGB444 pixel storage. Two pixels occupy three bytes in ST7789 order.

use supren_no_panic::no_panic;

pub const STRIP_WIDTH: usize = 240;
pub const STRIP_HEIGHT: usize = 32;
pub const ROW_BYTES: usize = STRIP_WIDTH / 2 * 3;
/// One panel row, stored as 120 pairs: RG, BR, GB.
pub type PixelRow = [[u8; 3]; STRIP_WIDTH / 2];

/// Read a packed pixel as 0RGB. Out-of-range reads return black.
#[inline]
#[no_panic]
pub fn read_rgb444(pairs: &[[u8; 3]], x: usize) -> u16 {
    let Some(&[a, b, c]) = pairs.get(x / 2) else {
        return 0;
    };
    if x & 1 == 0 {
        (u16::from(a) << 4) | u16::from(b >> 4)
    } else {
        (u16::from(b & 15) << 8) | u16::from(c)
    }
}

/// Write a packed pixel, preserving its neighbor's shared nibble.
#[inline]
#[no_panic]
pub fn write_rgb444(pairs: &mut [[u8; 3]], x: usize, value: u16) {
    let Some([a, b, c]) = pairs.get_mut(x / 2) else {
        return;
    };
    if x & 1 == 0 {
        *a = (value >> 4) as u8;
        *b = (*b & 15) | ((value as u8 & 15) << 4);
    } else {
        *b = (*b & 0xf0) | ((value >> 8) as u8 & 15);
        *c = value as u8;
    }
}

#[inline]
#[no_panic]
pub fn write_color_bytes(pairs: &mut [[u8; 3]], x: usize, value: [u8; 2]) {
    write_rgb444(pairs, x, u16::from_be_bytes(value));
}

#[inline]
#[no_panic]
pub fn read_color_bytes(pairs: &[[u8; 3]], x: usize) -> [u8; 2] {
    read_rgb444(pairs, x).to_be_bytes()
}

/// Fill clipped columns, writing complete pairs between optional edge pixels.
#[no_panic]
pub fn fill_row(row: &mut PixelRow, x0: usize, x1: usize, pixel: [u8; 2]) {
    let start = x0.min(STRIP_WIDTH);
    let end = x1.min(STRIP_WIDTH);
    if start >= end {
        return;
    }
    let value = u16::from_be_bytes(pixel) & 0xfff;
    if start & 1 != 0 {
        write_rgb444(row, start, value);
    }
    let first = start.div_ceil(2);
    let last = end / 2;
    let pair = [
        (value >> 4) as u8,
        ((value & 15) << 4 | (value >> 8)) as u8,
        value as u8,
    ];
    if let Some(pairs) = row.get_mut(first..last) {
        pairs.fill(pair);
    }
    if end & 1 != 0 {
        write_rgb444(row, end - 1, value);
    }
}

#[inline(never)]
#[no_panic]
pub fn fill_rect_rows(rows: &mut [PixelRow], x0: i32, x1: i32, y0: i32, y1: i32, pixel: [u8; 2]) {
    let first = y0.max(0) as usize;
    let last = (y1.max(0) as usize).min(rows.len());
    for row in rows.get_mut(first..last).unwrap_or_default() {
        fill_row(row, x0.max(0) as usize, x1.max(0) as usize, pixel);
    }
}

pub trait RawPixelBytes {
    fn as_mut_rgb444_bytes(&mut self) -> &mut [u8];
    fn width_px(&self) -> usize;

    #[no_panic]
    fn pixel_rows(&mut self) -> &mut [PixelRow] {
        debug_assert_eq!(self.width_px(), STRIP_WIDTH);
        self.as_mut_rgb444_bytes()
            .as_chunks_mut::<3>()
            .0
            .as_chunks_mut::<{ STRIP_WIDTH / 2 }>()
            .0
    }

    #[no_panic]
    fn window_rows(&self) -> Option<(i32, i32)> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_pairs_round_trip_and_preserve_neighbor() {
        for value in 0..4096 {
            let mut pair = [[0xa5, 0x5a, 0x93]];
            let other = read_rgb444(&pair, 1);
            write_rgb444(&mut pair, 0, value);
            assert_eq!(read_rgb444(&pair, 0), value);
            assert_eq!(read_rgb444(&pair, 1), other);
            write_rgb444(&mut pair, 1, value);
            assert_eq!(read_rgb444(&pair, 0), value);
            assert_eq!(read_rgb444(&pair, 1), value);
        }
        let mut pair = [[0; 3]];
        write_rgb444(&mut pair, 0, 0xf00);
        write_rgb444(&mut pair, 1, 0x0f0);
        assert_eq!(pair, [[0xf0, 0x00, 0xf0]]);
        write_rgb444(&mut pair, 0, 0xfff);
        write_rgb444(&mut pair, 1, 0xfff);
        assert_eq!(pair, [[0xff; 3]]);
    }

    #[test]
    fn fills_clip_and_preserve_edge_nibbles() {
        let xs = [i32::MIN, -1, 0, 1, 2, 3, 239, 240, 241, i32::MAX];
        let ys = [i32::MIN, -1, 0, 1, 3, 4, 5, i32::MAX];
        for x0 in xs {
            for x1 in xs {
                for y0 in ys {
                    for y1 in ys {
                        let mut actual = [[[0xa5, 0x5a, 0x93]; STRIP_WIDTH / 2]; 4];
                        let mut expected = actual;
                        fill_rect_rows(&mut actual, x0, x1, y0, y1, [0x12, 0x34]);
                        for (y, row) in expected.iter_mut().enumerate() {
                            for x in 0..STRIP_WIDTH {
                                if x as i32 >= x0
                                    && (x as i32) < x1
                                    && y as i32 >= y0
                                    && (y as i32) < y1
                                {
                                    write_color_bytes(row, x, [0x12, 0x34]);
                                }
                            }
                        }
                        assert_eq!(actual, expected, "{x0},{x1},{y0},{y1}");
                    }
                }
            }
        }
    }
}
