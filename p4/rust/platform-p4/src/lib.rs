/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Kameno platform layer on bare esp-hal (no ESP-IDF, no FreeRTOS).
//!
//! Replaces `platform-idf` module by module, keeping its interface so
//! `supren-p4` barely changes. See PLAN.md step 3.

#![no_std]

extern crate alloc;

pub mod audio;
pub mod backlight;
pub mod board;
pub mod display;
pub mod dma;
pub mod executor;
pub mod ffi;
pub mod gamepad;
pub mod gfx;
pub mod heap;
pub mod logger;
pub mod net;
pub mod offload;
pub mod ota;
pub mod sd;
pub mod storage;
pub mod time;
pub mod touch;
pub mod usb;
pub mod wifi;

mod task_runtime_hooks;

/// What `init` leaves for the binary.
pub struct PlatformParts {
    /// Starts core 1.
    pub cpu_ctrl: esp_hal::peripherals::CPU_CTRL<'static>,
}

/// Start-up: logger (Info), PSRAM heap, time driver (SYSTIMER alarm0), and
/// the board peripherals for the drivers' `init()` calls. Call once on core 0.
pub fn init(p: esp_hal::peripherals::Peripherals) -> PlatformParts {
    logger::init(log::LevelFilter::Info);
    heap::init(p.PSRAM);
    time::init(esp_hal::timer::systimer::SystemTimer::new(p.SYSTIMER).alarm0);
    board::install(board::BoardPins {
        dsi: p.MIPI_DSI,
        vdma: p.VDMA_CH0,
        lcd_reset: p.GPIO33,
        ledc: p.LEDC,
        backlight: p.GPIO32,
        i2c: p.I2C0,
        sda: p.GPIO7,
        scl: p.GPIO8,
        touch_reset: p.GPIO23,
    });
    // Each driver below takes its peripherals here (one line each):
    storage::install(p.FLASH);
    usb::install(p.USB_DEVICE, p.GPIO25, p.GPIO24);
    sd::install(sd::SdPins {
        sdhost: p.SDHOST,
        clk: p.GPIO43,
        cmd: p.GPIO44,
        d0: p.GPIO39,
        d1: p.GPIO40,
        d2: p.GPIO41,
        d3: p.GPIO42,
        power: p.GPIO45,
    });
    audio::install(p.I2S0, p.DMA_CH2, p.GPIO13, p.GPIO12, p.GPIO10, p.GPIO9, p.GPIO53);
    dma::install(p.DMA_AXI_CH0, p.PPA, p.DMA2D_TX_CH0, p.DMA2D_RX_CH0);
    PlatformParts { cpu_ctrl: p.CPU_CTRL }
}

/// The core this code runs on (0 or 1).
#[inline(always)]
pub fn core_id() -> u8 {
    esp_hal::system::Cpu::current() as u8
}

/// CPU cycle counter (`mcycle`, low 32 bits).
#[inline(always)]
pub fn cycles() -> u32 {
    let c: u32;
    // SAFETY: reads a user-readable counter CSR; no side effects.
    unsafe { core::arch::asm!("csrr {0}, mcycle", out(reg) c) };
    c
}

/// Microseconds since boot (SYSTIMER).
#[inline(always)]
pub fn now_us() -> u64 {
    esp_hal::time::Instant::now().duration_since_epoch().as_micros()
}

/// Current heap usage. Only the PSRAM heap exists here.
pub fn heap_stats() -> ffi::HeapStats {
    let h = heap::heap_stats();
    let psram_free = h.free as u32;
    ffi::HeapStats { psram_free, psram_total: (h.free + h.used) as u32, ..Default::default() }
}
