/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Board bring-up checks (PLAN.md step 4): panel, backlight, touch.
//! Every check logs a `MILESTONE` or `FAIL` line for unattended runs.

use embassy_time::{Duration, Timer};
use esp_hal::peripherals::{GPIO7, GPIO8, GPIO23, GPIO32, GPIO33, I2C0, LEDC, MIPI_DSI, VDMA_CH0};
use log::{info, warn};
use platform_p4::backlight::Backlight;
use platform_p4::display::{Display, HEIGHT, WIDTH};
use platform_p4::board::install_i2c;
use platform_p4::touch::{MAX_TOUCH_POINTS, Touch, TouchPoint};

pub struct Board {
    pub dsi: MIPI_DSI<'static>,
    pub vdma: VDMA_CH0<'static>,
    pub lcd_reset: GPIO33<'static>,
    pub ledc: LEDC<'static>,
    pub backlight: GPIO32<'static>,
    pub i2c: I2C0<'static>,
    pub sda: GPIO7<'static>,
    pub scl: GPIO8<'static>,
    pub touch_reset: GPIO23<'static>,
}

/// Eight vertical color bars (RGB565): white, yellow, cyan, green,
/// magenta, red, blue, black.
const BARS: [u16; 8] = [0xFFFF, 0xFFE0, 0x07FF, 0x07E0, 0xF81F, 0xF800, 0x001F, 0x0000];

fn draw_bars(pixels: &mut [u16], shift: usize) {
    for (y, row) in pixels.chunks_exact_mut(WIDTH).enumerate() {
        for (x, px) in row.iter_mut().enumerate() {
            let bar = (x * BARS.len() / WIDTH + shift) % BARS.len();
            // A 1-pixel white frame shows the edges line up.
            let edge = x == 0 || y == 0 || x == WIDTH - 1 || y == HEIGHT - 1;
            *px = if edge { 0xFFFF } else { BARS.get(bar).copied().unwrap_or(0) };
        }
    }
}

#[embassy_executor::task]
pub async fn run(board: Board) {
    let mut backlight = Backlight::new(board.ledc, board.backlight);

    let mut display = match Display::new::<2>(board.dsi, board.vdma, board.lcd_reset) {
        Ok(d) => d,
        Err(e) => {
            warn!("FAIL display init {:?}", e);
            return;
        }
    };
    draw_bars(display.back_buffer(), 0);
    display.present();
    if display.wait_presented(200) {
        info!("MILESTONE display streaming");
    } else {
        warn!("FAIL display: scanout did not pick up the frame");
    }
    backlight.set(100);

    // Frame timing: count vsyncs over one second.
    let start = platform_p4::now_us();
    let mut frames = 0u32;
    while platform_p4::now_us() - start < 1_000_000 {
        display.vsync().await;
        frames += 1;
    }
    info!("MILESTONE display vsync {} Hz", frames);

    // Page flips: shift the bars each frame for two seconds.
    let start = platform_p4::now_us();
    let mut flips = 0usize;
    let mut late = 0u32;
    while platform_p4::now_us() - start < 2_000_000 {
        flips += 1;
        draw_bars(display.back_buffer(), flips / 30);
        display.present();
        if !display.wait_presented(100) {
            late += 1;
        }
    }
    info!("MILESTONE display flips {} in 2 s, {} late", flips, late);

    // PSRAM bandwidth with scanout running (PLAN.md step 4: 2 or 3 buffers).
    let bytes = WIDTH * HEIGHT * 2;
    let mut scratch = alloc::vec![0u16; WIDTH * HEIGHT];
    let t = platform_p4::now_us();
    for _ in 0..10 {
        display.back_buffer().fill(0x1234);
    }
    let fill_us = (platform_p4::now_us() - t).max(1);
    let t = platform_p4::now_us();
    for _ in 0..10 {
        scratch.copy_from_slice(display.back_buffer());
    }
    let copy_us = (platform_p4::now_us() - t).max(1);
    info!(
        "MILESTONE psram fill {} MB/s, copy {} MB/s (scanout running, {} KB frames)",
        10 * bytes as u64 / fill_us,
        10 * bytes as u64 / copy_us,
        bytes / 1024
    );
    drop(scratch);

    // Hardware fill, copy and scale of a full screen, scanout still running
    // (each averaged over 10 runs, in tenths of a millisecond).
    {
        let ptr = display.back_buffer().as_mut_ptr();
        let t = platform_p4::now_us();
        for i in 0..10u16 {
            // SAFETY: the whole back buffer, which nothing else touches.
            unsafe { platform_p4::dma::fill_rows(ptr, WIDTH, 0, WIDTH, 0, HEIGHT, 0x1234 + i) };
        }
        let fill_us = (platform_p4::now_us() - t) / 10;
        let mut copy_us = 0;
        if let Some(mut dst) = platform_p4::gfx::PsramBuf::for_dma(bytes) {
            let mut copier = platform_p4::dma::DmaCopier::with_burst(128).unwrap_or_else(|_| unreachable!());
            let t = platform_p4::now_us();
            for _ in 0..10 {
                // SAFETY: distinct PSRAM buffers of `bytes` bytes, untouched meanwhile.
                let _ = unsafe { copier.copy(dst.as_mut_slice().as_mut_ptr(), ptr.cast::<u8>(), bytes) }.await;
            }
            copy_us = (platform_p4::now_us() - t) / 10;
        }
        let mut scale_us = 0;
        if let Some(image) = platform_p4::gfx::Image::blank(256, 240) {
            let t = platform_p4::now_us();
            for _ in 0..10 {
                // SAFETY: the whole back buffer, which nothing else touches.
                unsafe { platform_p4::gfx::blit_fit_raw(&image, ptr, WIDTH as u32, HEIGHT as u32) };
            }
            scale_us = (platform_p4::now_us() - t) / 10;
        }
        info!(
            "MILESTONE hw fill {}.{} ms copy {}.{} ms scale {}.{} ms",
            fill_us / 1000,
            fill_us % 1000 / 100,
            copy_us / 1000,
            copy_us % 1000 / 100,
            scale_us / 1000,
            scale_us % 1000 / 100
        );
    }

    // Backlight sweep for a human to see: 100 -> 10 -> 100 %.
    for p in (10..=100u8).rev().step_by(10).chain((10..=100u8).step_by(10)) {
        backlight.set(p);
        Timer::after(Duration::from_millis(100)).await;
    }
    backlight.set(100);
    info!("MILESTONE backlight sweep done");

    install_i2c(board.i2c, board.sda, board.scl);
    let mut touch = match Touch::new(board.touch_reset) {
        Ok(t) => t,
        Err(e) => {
            warn!("FAIL touch init {:?}", e);
            return;
        }
    };
    info!("MILESTONE touch ready");
    // Touch canvas for a human check: dark screen, white squares where touched.
    for _ in 0..2 {
        display.back_buffer().fill(0x0841);
        display.present();
        display.wait_presented(100);
    }
    let mut points = [TouchPoint::default(); MAX_TOUCH_POINTS];
    loop {
        match touch.read(&mut points) {
            Ok(0) => {}
            Ok(n) => {
                let touched = points.get(..n).unwrap_or(&[]);
                for p in touched {
                    info!("touch id {} x {} y {}", p.id, p.x, p.y);
                }
                // Draw into both buffers so the canvas stays the same after flips.
                for _ in 0..2 {
                    let pixels = display.back_buffer();
                    for p in touched {
                        square(pixels, p.x.into(), p.y.into());
                    }
                    display.present();
                    display.wait_presented(100);
                }
            }
            Err(e) => warn!("touch read {:?}", e),
        }
        Timer::after(Duration::from_millis(20)).await;
    }
}

fn square(pixels: &mut [u16], cx: usize, cy: usize) {
    for y in cy.saturating_sub(6)..(cy + 6).min(HEIGHT) {
        let row = pixels.get_mut(y * WIDTH..(y + 1) * WIDTH).unwrap_or(&mut []);
        for px in row.get_mut(cx.saturating_sub(6)..(cx + 6).min(WIDTH)).unwrap_or(&mut []) {
            *px = 0xFFFF;
        }
    }
}
