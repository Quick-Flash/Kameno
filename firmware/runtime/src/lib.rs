/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Kameno on ESP32-P4: the app, run by the `kameno-p4` binary.
//!
//! `kameno-p4` calls [`core_entry`] on each HP core with its core number. Core 0's worker spawns the
//! application; core 1's worker starts empty and receives work through the
//! executor fork's placement and stealing.

#![no_std]

extern crate alloc;

mod board_settings;
mod chime;
mod clock;
mod diagnostics;
mod games;
mod media;
mod network;
mod recipes;
mod session;
mod storage;
mod settings;
mod ui;
mod update;

use diagnostics::task_stats;
use games::{controller, gameboy, gba, nes, pico8};
use media::photo;
use network::protocol;

use embassy_executor::Spawner;
use log::info;
use platform::executor::Executor;
use static_cell::StaticCell;

static EXECUTOR0: StaticCell<Executor> = StaticCell::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

/// Worker entry for `core`, called once per core after `platform::init`.
pub fn core_entry(core: u32) -> ! {
    platform::pie::enable();
    #[cfg(feature = "bench")]
    info!("BENCH vector loops, core {core}: {} results wrong", platform::pie::selftest());
    if core == 0 {
        info!("core 0 worker starting");
        platform::watch_for_freezes();
        EXECUTOR0
            .init(Executor::new_for_core(0))
            .run(|spawner| task_stats::spawn(spawner, "boot", boot(spawner).unwrap()))
    } else {
        #[cfg(feature = "pc-profile")]
        platform::profile::bind_this_core();
        EXECUTOR1.init(Executor::new_for_core(1)).run(|_spawner| {
            // Pinned to core 1: a long poll on core 0 must not hide itself
            // by starving its own profiler.
            #[cfg(feature = "ps1")]
            task_stats::spawn(_spawner, "ps1_draw", games::ps1::draw().unwrap());
            #[cfg(feature = "pc-profile")]
            task_stats::spawn(_spawner, "pc_profile", diagnostics::pc_profile::run().unwrap());
        })
    }
}

#[embassy_executor::task]
async fn boot(spawner: Spawner) {
    info!("Kameno boot on core {}", platform::core_id());
    task_stats::spawn(spawner, "log_drain", platform::logger::drain().unwrap());
    task_stats::spawn(spawner, "audio_keep_fed", platform::audio::keep_fed().unwrap());
    task_stats::spawn(spawner, "heartbeat", heartbeat().unwrap());
    task_stats::spawn(spawner, "load_monitor", load_monitor().unwrap());
    #[cfg(feature = "update-selftest")]
    update::selftest::spawn(spawner);
    // Boxed: this task's future is internal RAM that is never freed.
    match alloc::boxed::Box::pin(settings::storage::init_storage()).await {
        Ok(()) => info!("settings: registry loaded (schema hash {:08x})", board_settings::SCHEMA_HASH),
        Err(e) => log::warn!("settings: storage unavailable ({:?}); using defaults", e),
    }
    task_stats::spawn(spawner, "storage_task", storage_task().unwrap());
    if option_env!("KAMENO_BENCH_MUTE").is_some() {
        let result = board_settings::update_and_queue_global_settings(|settings| {
            settings.volume = 0;
            settings.backlight = 5;
        }).await;
        if result.is_ok() && settings::storage::wait_for_flash_queue_empty().await.is_ok() {
            info!("benchmark settings saved: volume 0%, backlight 5%");
        }
    }
    apply_settings();
    task_stats::spawn(spawner, "settings_watch", settings_watch().unwrap());
    #[cfg(feature = "sched-probe")]
    diagnostics::sched_probe::spawn(spawner);
    #[cfg(not(feature = "sched-probe"))]
    {
        ui::spawn(spawner);
        storage::card::spawn(spawner);
        games::spawn(spawner);
        chime::spawn(spawner);
        task_stats::spawn(spawner, "protocol_task", protocol_task().unwrap());
        task_stats::spawn(spawner, "protocol_usb_hs_task", protocol_usb_hs_task().unwrap());
        task_stats::spawn(spawner, "usb_host", usb_host_task().unwrap());
        task_stats::spawn(spawner, "controller", controller_task().unwrap());
        network::wifi::spawn(spawner);
        #[cfg(feature = "bench")]
        task_stats::spawn(spawner, "bench", diagnostics::bench::run().unwrap());
    }
}

/// The USB port, and the game link, which may use it. The USB driver is not
/// `Send`, so this task keeps its boot pin.
#[embassy_executor::task]
async fn usb_host_task() {
    // Its buffers for every port of a hub would eat into core 0's stack.
    let mut usb = alloc::boxed::Box::pin(platform::gamepad::run());
    let mut link = alloc::boxed::Box::pin(games::link::run());
    // One task, and the port on both sides of the link: a message goes from
    // one to the other without waiting for its turn among the tasks, which
    // draw a game's picture then.
    core::future::poll_fn(|cx| {
        let _ = usb.as_mut().poll(cx);
        let _ = link.as_mut().poll(cx);
        let _ = usb.as_mut().poll(cx);
        core::task::Poll::<()>::Pending
    })
    .await;
}

#[embassy_executor::task]
async fn controller_task() {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    controller::run().await;
}

#[embassy_executor::task]
async fn protocol_task() {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    alloc::boxed::Box::pin(protocol::run_usb()).await;
}

#[embassy_executor::task]
async fn protocol_usb_hs_task() {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    alloc::boxed::Box::pin(protocol::run_usb_hs()).await;
}

#[embassy_executor::task]
async fn protocol_tcp_task() {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    alloc::boxed::Box::pin(protocol::run_tcp()).await;
}

/// Start the TCP protocol listener (once Wi-Fi has an address).
pub(crate) fn start_tcp_protocol(spawner: embassy_executor::Spawner) {
    task_stats::spawn(spawner, "protocol_tcp_task", protocol_tcp_task().unwrap());
}

static PANEL_CENTI_HZ: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Every 10 s: feeds the watchdog, and logs per-core worker wakes and
/// offload progress.
#[embassy_executor::task]
async fn heartbeat() {
    // SAFETY: the future holds only plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    use core::sync::atomic::Ordering::Relaxed;
    let mut previous_game_frames = 0;
    let mut previous_us = platform::now_us();
    loop {
        embassy_time::Timer::after(embassy_time::Duration::from_secs(10)).await;
        platform::feed_watchdog();
        #[cfg(feature = "pc-profile")]
        platform::profile::alive();
        let now_us = platform::now_us();
        // Hundredths of a hertz: 60 Hz games want the panel at 60.0.
        let scanout_centi_hz = PANEL_CENTI_HZ.load(Relaxed);
        let game_frames = gameboy::FRAMES.load(Relaxed).wrapping_add(nes::FRAMES.load(Relaxed)).wrapping_add(gba::FRAMES.load(Relaxed)).wrapping_add(pico8::FRAMES.load(Relaxed));
        let game_centi_hz = u64::from(game_frames.wrapping_sub(previous_game_frames)) * 100_000_000
            / now_us.wrapping_sub(previous_us).max(1);
        previous_game_frames = game_frames;
        previous_us = now_us;
        info!(
            "heartbeat: core {} | sleeps c0 {} c1 {} | offload {}/{} | panel {}.{:02} Hz | game {}.{:02} fps, worst frame {} us | stack c0 {}/{} c1 {}/{}",
            platform::core_id(),
            platform::executor::sleeps(0),
            platform::executor::sleeps(1),
            platform::offload::IO.finished_jobs.load(Relaxed),
            platform::offload::IO.started_jobs.load(Relaxed),
            scanout_centi_hz / 100,
            scanout_centi_hz % 100,
            game_centi_hz / 100,
            game_centi_hz % 100,
            gameboy::FRAME_US_MAX.load(Relaxed).max(nes::FRAME_US_MAX.load(Relaxed)).max(gba::FRAME_US_MAX.load(Relaxed)).max(pico8::FRAME_US_MAX.load(Relaxed)),
            platform::core0_stack_used().0,
            platform::core0_stack_used().1,
            platform::core1_stack_used().0,
            platform::core1_stack_used().1,
        );
    }
}

/// Per-core load (×10) from executor idle time, once a second, for the
/// status screen and protocol telemetry, whatever app is in front.
#[embassy_executor::task]
async fn load_monitor() {
    // SAFETY: the future holds only plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    use core::sync::atomic::Ordering::Relaxed;
    use platform::executor::idle_us;
    let mut previous_scanouts = platform::board::scanout_frames();
    let mut last_idle = [idle_us(0), idle_us(1)];
    let mut last_us = platform::now_us();
    loop {
        embassy_time::Timer::after(embassy_time::Duration::from_secs(1)).await;
        let now_us = platform::now_us();
        let elapsed = now_us.wrapping_sub(last_us).max(1);
        last_us = now_us;
        let scanouts = platform::board::scanout_frames();
        let rate = u64::from(scanouts.wrapping_sub(previous_scanouts)) * 100_000_000 / elapsed;
        PANEL_CENTI_HZ.store(rate as u32, Relaxed);
        previous_scanouts = scanouts;
        task_stats::sample(elapsed);
        for (core, (last, slot)) in last_idle.iter_mut().zip(&protocol::CPU_LOAD_X10).enumerate() {
            let idle = idle_us(core);
            let delta = u64::from(idle.wrapping_sub(*last)).min(elapsed);
            *last = idle;
            slot.store(1000 - (delta * 1000 / elapsed) as u32, Relaxed);
        }
    }
}

/// Flash writer for the settings registry. `sequential-storage` futures are
/// not `Send`, so this task keeps its boot pin.
#[embassy_executor::task]
async fn storage_task() {
    settings::storage::storage_task().await;
}

/// Push the registry's values to the running app.
fn apply_settings() {
    use core::sync::atomic::Ordering::Relaxed;
    let cache = settings::storage::get_cached_app_cache();
    ui::BRIGHTNESS.store(cache.global_settings.backlight, Relaxed);
    photo::SLIDE_SECONDS.store(u32::from(cache.hardware_settings.slide_seconds), Relaxed);
}

/// Re-apply settings whenever the registry changes (e.g. a Set from the GUI).
#[embassy_executor::task]
async fn settings_watch() {
    // SAFETY: the future holds only plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    use core::sync::atomic::Ordering::Acquire;
    let mut seen = settings::storage::CACHE_UPDATE_COUNT.load(Acquire);
    loop {
        embassy_time::Timer::after(embassy_time::Duration::from_millis(200)).await;
        let now = settings::storage::CACHE_UPDATE_COUNT.load(Acquire);
        if now != seen {
            seen = now;
            apply_settings();
            info!("settings: applied update #{}", now);
        }
    }
}
