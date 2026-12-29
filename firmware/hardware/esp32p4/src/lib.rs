/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Kameno platform layer on bare esp-hal (no ESP-IDF, no FreeRTOS).
//! See `docs/architecture.md`.

#![no_std]

extern crate alloc;

pub mod audio;
pub mod backlight;
pub mod board;
pub mod code;
pub mod display;
pub mod dma;
pub mod executor;
pub mod ffi;
pub mod cable;
pub mod gamepad;
pub mod gfx;
pub mod heap;
pub mod hosted;
pub mod jpeg;
pub mod logger;
mod mem;
pub mod net;
pub mod offload;
pub mod ota;
#[cfg(feature = "pc-profile")]
pub mod profile;
pub mod battery;
pub mod sd;
pub mod storage;
pub mod time;
pub mod touch;
pub mod usb;
pub mod usb_hs;
pub mod wifi;

pub use kameno_pie as pie;

mod task_runtime_hooks;

// Only its `uart` feature is needed here (and its macros by profile.rs):
// esp-backtrace prints panics through it.
use esp_println as _;

/// What `init` leaves for the binary.
pub struct PlatformParts {
    /// Starts core 1.
    pub cpu_ctrl: esp_hal::peripherals::CPU_CTRL<'static>,
}

/// Start-up: logger (Info), PSRAM heap, time driver (SYSTIMER alarm0), and
/// the board peripherals for the drivers' `init()` calls. Call once on core 0.
pub fn init(p: esp_hal::peripherals::Peripherals) -> PlatformParts {
    logger::init(log::LevelFilter::Info);
    battery::install(p.ADC1, p.GPIO20, p.LPWR);
    battery::stay_asleep();
    heap::init(p.PSRAM);
    time::init(esp_hal::timer::systimer::SystemTimer::new(p.SYSTIMER).alarm0);
    // Before anything else powers up: a flat cell (2.5-3.3 V; less reads
    // as no battery) sleeps again at once. After a low-battery sleep it
    // must have charged further, so the boot's load doesn't drop it back.
    if let Some(mv) = battery::millivolts() {
        log::info!("battery: {mv} mV");
        let needed = if battery::woke_from_sleep() { 3500 } else { 3300 };
        if battery::is_flat(needed) {
            battery::power_off();
        }
    }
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
    gamepad::install(p.USB_HS);
    usb::install(p.USB_DEVICE, p.GPIO25, p.GPIO24);
    sd::install_host(p.SDHOST);
    sd::install(sd::SdPins {
        clk: p.GPIO43,
        cmd: p.GPIO44,
        d0: p.GPIO39,
        d1: p.GPIO40,
        d2: p.GPIO41,
        d3: p.GPIO42,
        power: p.GPIO45,
    });
    hosted::install(hosted::HostedPins {
        clk: p.GPIO18,
        cmd: p.GPIO19,
        d0: p.GPIO14,
        d1: p.GPIO15,
        d2: p.GPIO16,
        d3: p.GPIO17,
        reset: p.GPIO54,
    });
    audio::install(p.I2S0, p.DMA_CH2, p.GPIO13, p.GPIO12, p.GPIO10, p.GPIO9, p.GPIO53);
    dma::install(p.DMA_AXI_CH0, p.PPA, p.DMA2D_TX_CH0, p.DMA2D_RX_CH0);
    #[cfg(feature = "pc-profile")]
    profile::install(p.TIMG0, p.TIMG1);
    PlatformParts { cpu_ctrl: p.CPU_CTRL }
}

/// Restart the chip (and the app), as a power cycle would.
pub fn restart() -> ! {
    use esp_hal::system::Cpu;
    if Cpu::current() == Cpu::ProCpu {
        esp_hal::system::software_reset()
    }
    // esp-hal's reset stalls core 1 first (P4), so on core 1 it would stop
    // here: have the RTC watchdog reset the whole system instead.
    start_watchdog(esp_hal::time::Duration::from_millis(10));
    loop {
        core::hint::spin_loop();
    }
}

/// How long a core may go without passing through its executor loop.
const FREEZE_LIMIT: esp_hal::time::Duration = esp_hal::time::Duration::from_secs(30);

fn watchdog() -> esp_hal::rtc_cntl::Rwdt {
    // SAFETY: only the watchdog is used, and only one task at a time does.
    esp_hal::rtc_cntl::Rtc::new(unsafe { esp_hal::peripherals::RTC_TIMER::steal() }).rwdt
}

fn start_watchdog(timeout: esp_hal::time::Duration) {
    use esp_hal::rtc_cntl::{RwdtStage, RwdtStageAction};
    let mut rwdt = watchdog();
    rwdt.set_stage_action(RwdtStage::Stage0, RwdtStageAction::ResetSystem);
    rwdt.set_timeout(RwdtStage::Stage0, timeout);
    rwdt.enable();
}

/// From here on a frozen or panicked core restarts the frame: call
/// [`feed_watchdog`] every 10 s.
pub fn watch_for_freezes() {
    start_watchdog(FREEZE_LIMIT);
}

/// Hold the watchdog off, if both cores still run their executor.
pub fn feed_watchdog() {
    if executor::both_alive() {
        watchdog().feed();
    }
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
/// Core 1's stack, recorded by the binary for [`core1_stack_used`].
static CORE1_STACK: core::sync::atomic::AtomicPtr<u32> = core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());
static CORE1_STACK_WORDS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// Record core 1's stack (zeroed `.bss`, grows down) so its high-water mark
/// can be read. Call before starting core 1.
pub fn set_core1_stack(bottom: *mut u32, bytes: usize) {
    CORE1_STACK.store(bottom, core::sync::atomic::Ordering::Relaxed);
    CORE1_STACK_WORDS.store(bytes / 4, core::sync::atomic::Ordering::Relaxed);
}

/// Deepest use of core 1's stack so far, in bytes: from the top down to the
/// lowest word that is no longer zero, ignoring esp-hal's guard word.
/// (A zero written at the very bottom is missed; good enough for sizing.)
pub fn core1_stack_used() -> (usize, usize) {
    let bottom = CORE1_STACK.load(core::sync::atomic::Ordering::Relaxed);
    let words = CORE1_STACK_WORDS.load(core::sync::atomic::Ordering::Relaxed);
    if bottom.is_null() {
        return (0, 0);
    }
    stack_used(bottom, words)
}

/// High-water mark of the stack `bottom..bottom + words` (grows down,
/// zero where never used).
fn stack_used(bottom: *mut u32, words: usize) -> (usize, usize) {
    // esp-hal writes its stack-guard word 60 bytes above the bottom
    // (`ESP_HAL_CONFIG_STACK_GUARD_OFFSET`), so start the scan above it.
    let untouched = 16 + (16..words)
        // SAFETY: `bottom..bottom + words` is a whole stack; volatile reads
        // of live stack words are fine.
        .take_while(|&i| unsafe { core::ptr::read_volatile(bottom.add(i)) } == 0)
        .count();
    ((words - untouched) * 4, words * 4)
}

unsafe extern "C" {
    /// Core 0's (main) stack: what internal RAM leaves after `.bss`.
    static _stack_end_cpu0: u32;
    static _stack_start_cpu0: u32;
}

fn core0_stack() -> (*mut u32, usize) {
    let bottom = core::ptr::addr_of!(_stack_end_cpu0) as usize;
    let top = core::ptr::addr_of!(_stack_start_cpu0) as usize;
    (bottom as *mut u32, (top - bottom) / 4)
}

/// Zero the unused part of core 0's stack so [`core0_stack_used`] can find
/// its high-water mark. Call first in `main`.
#[inline(never)]
pub fn paint_core0_stack() {
    let sp: usize;
    // SAFETY: reads the stack pointer.
    unsafe { core::arch::asm!("mv {0}, sp", out(reg) sp) };
    let (bottom, _) = core0_stack();
    // Above the guard word; below this frame with room to spare.
    let mut at = bottom as usize + 64;
    while at + 1024 < sp {
        // SAFETY: unused stack below the live frames.
        unsafe { core::ptr::write_volatile(at as *mut u32, 0) };
        at += 4;
    }
}

/// Deepest use of core 0's stack so far, and its size, in bytes.
pub fn core0_stack_used() -> (usize, usize) {
    let (bottom, words) = core0_stack();
    stack_used(bottom, words)
}

pub fn heap_stats() -> ffi::HeapStats {
    let h = heap::heap_stats();
    let psram_free = h.free as u32;
    ffi::HeapStats { psram_free, psram_total: (h.free + h.used) as u32, ..Default::default() }
}
