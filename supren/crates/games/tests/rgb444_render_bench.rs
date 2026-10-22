/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Mixed sprites, text, filled rectangles, clipping, and both palette banks.
// Timing is host-only; checksum comes from native RGB444 before optimization.
use std::{hint::black_box, time::Instant};
use supren_games::pico8::{
    Pico8,
    renderer::{Pico8Screen, Pico8State, ScreenTarget},
};
use supren_render::raw_pixels::PixelRow;

static GFX: [u8; 512] = [0x78; 512];

#[test]
#[ignore = "host timing tool: run with --release --ignored --nocapture"]
fn render_workload_timing() {
    let mut state = Pico8State::new();
    let mut pixels: Vec<PixelRow> = vec![[[0; 3]; 120]; 256];
    let mut timings = Vec::new();
    for _ in 0..7 {
        let start = Instant::now();
        for frame in 0..1500 {
            let mut screen = Pico8Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut pixels,
                    origin_x: -8,
                    origin_y: 0,
                    scale: 2,
                    crop_x: 4,
                    native_h: 128,
                },
            )
            .with_gfx(&GFX);
            screen.pal(7, frame & 31);
            screen.rectfill(0, 0, 127, 127, frame & 15);
            for tile in 0..64 {
                screen.spr(
                    tile & 15,
                    (tile & 7) * 16,
                    (tile >> 3) * 16,
                    1,
                    1,
                    false,
                    false,
                );
            }
            for line in 0..8 {
                screen.print(black_box("0123456789 score"), 1, line * 16 + 8, line & 15);
                screen.rectfill(60, line * 16, 90, line * 16 + 6, (line + frame) & 15);
            }
            black_box(&pixels);
        }
        timings.push(start.elapsed().as_micros());
    }
    timings.sort();
    let hash = pixels
        .iter()
        .flatten()
        .flatten()
        .fold(0x811c9dc5u32, |h, b| {
            (h ^ u32::from(*b)).wrapping_mul(0x01000193)
        });
    println!(
        "median_us={} samples_us={timings:?} hash={hash:08x}",
        timings[3]
    );
    assert_eq!(hash, 0x33ec6489, "pre-optimization native RGB444 output");
}
