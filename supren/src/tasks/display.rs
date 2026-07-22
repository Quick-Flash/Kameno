/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::boards::{
    all_setting_descriptors, dispatch_apply_setting, dispatch_get, get_cached_active_profiles,
    get_cached_global_settings, get_cached_hardware_settings, load_instance_into_cache,
    update_and_queue_hardware_settings,
};
use crate::driver::pio_spi::PioDisplay;
use crate::tasks::mcp23017::{RAW_IO, UI_CONTROLS};
use crate::tasks::storage::{
    CACHE_UPDATE_COUNT, SPRINT_SCORES_KEY, game_scores_key, get_cached_app_cache, load_value,
    try_queue_flash_write,
};
use crate::{CPU_STATE, TOTAL_CORES, TOTAL_TASKS};
use core::sync::atomic::Ordering;
use embassy_rp::pwm::{Config as PwmConfig, Pwm};
use embassy_time::Delay;
use supren_core::settings::{NUM_PROFILES, PROFILE_NAME_SETTING_ID, PROFILES_ENTITY_GROUP};
use supren_core::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH};
use supren_core::ui::renderer::UiRenderer;
use supren_protocol::entity::EntityValue;
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::event_task;
use task_runtime::macros::{advance_deadline, looprate_to_interval_us};
use task_runtime::task_handle::TaskHandle;

/// Yield to the Embassy executor once, giving other pending tasks a
/// chance to run. Returns `Pending` on the first poll, `Ready` on the
/// second — the executor sees `Pending`, polls other woken tasks, then
/// comes back.
fn yield_now() -> impl core::future::Future<Output = ()> {
    let mut yielded = false;
    core::future::poll_fn(move |cx| {
        if yielded {
            core::task::Poll::Ready(())
        } else {
            yielded = true;
            cx.waker().wake_by_ref();
            core::task::Poll::Pending
        }
    })
}

// ── Strip / DMA-window renderer ─────────────────────────────────────────
// All pages now render through strips — no full-frame buffers remain.
// Two small window-sized buffers, ping-ponged: render strip N into
// the idle buffer while strip N-1 streams out over SPI/DMA.
// `STRIP_HEIGHT` is a tunable choice, not a load-bearing constant —
// 320 % STRIP_HEIGHT must equal 0 for even division. 80 rows = 4 strips
// per frame, balancing render-per-strip cost (especially for games that
// redraw every strip) against buffer RAM (2 × 240 × 80 × 2 = 75 KB).
const STRIP_HEIGHT: usize = 80;
const NUM_STRIPS: usize = DISPLAY_HEIGHT as usize / STRIP_HEIGHT;
type AboutStrip = supren_render::StripBuffer<
    { DISPLAY_WIDTH as usize },
    STRIP_HEIGHT,
    { DISPLAY_WIDTH as usize * STRIP_HEIGHT * 2 },
>;
static mut STRIP_BUF_A: AboutStrip = AboutStrip::new();
static mut STRIP_BUF_B: AboutStrip = AboutStrip::new();

// ── Backlight PWM dimming ─────────────────────────────────────────────────
/// PWM `top` (counter wrap). Duty = `compare_b / (top + 1)`; a compare of
/// `top + 1` drives the output fully high. Chosen so the PWM frequency
/// (`sys_clk / (BL_TOP + 1)`, no divider) sits at ~20–37 kHz across the
/// 150–275 MHz clock presets — above audible range and flicker-free.
const BL_TOP: u16 = 7499;

/// Builds a PWM config for a backlight brightness percentage (0–100).
/// `compare_b = brightness * 75` maps 0 → off and 100 → `BL_TOP + 1` (full on).
/// Public so the board can build the initial `Pwm` before handing it to the task.
pub fn backlight_config(brightness: u8) -> PwmConfig {
    let mut cfg = PwmConfig::default();
    cfg.top = BL_TOP;
    cfg.compare_b = brightness.min(100) as u16 * 75;
    cfg
}

/// Display task. The SPI bus, the cs/dc/reset GPIO lines, and the backlight PWM
/// are constructed in the board's `init_and_spawn` (which picks the physical
/// pins at runtime from the stored hardware settings) and handed in already
/// type-erased, so this task is not generic over the pin set. The backlight
/// brightness is driven from the `backlight` global setting on cache changes.
#[embassy_executor::task]
pub async fn display_task(
    handle: &'static TaskHandle,
    mut disp: PioDisplay,
    mut backlight: Pwm<'static>,
) {
    let mut delay = Delay;

    disp.init_display(&mut delay).await;

    // SAFETY: these statics are exclusively owned by this task — it's the
    // only place STRIP_BUF_A/STRIP_BUF_B are named, and the task never yields
    // while holding a reference over either across an await that could
    // re-enter here (it's a single, non-reentrant embassy task; the buffers
    // are ping-ponged, never aliased).
    let strip_buf_a: &'static mut AboutStrip =
        unsafe { &mut *core::ptr::addr_of_mut!(STRIP_BUF_A) };
    let strip_buf_b: &'static mut AboutStrip =
        unsafe { &mut *core::ptr::addr_of_mut!(STRIP_BUF_B) };

    let mut renderer = UiRenderer::<TOTAL_TASKS, TOTAL_CORES>::new();

    let mut last_cpu_stats: CpuStats<TOTAL_TASKS, TOTAL_CORES> = CpuStats::new();

    renderer.set_descriptor_table(all_setting_descriptors());

    // Score tables live under their own flash keys (one per game), outside
    // the settings registry. Loaded lazily on the first event-loop pass below
    // rather than here — same runtime context as the profile-name flash
    // reads. (An init load was once suspected of a boot hard fault; the true
    // cause turned out to be a codegen-units=1 miscompile — see the root
    // Cargo.toml — but the lazy load is harmless and keeps task init lean.)
    let mut game_scores = [supren_games::HighScores::default(); supren_games::GameId::COUNT];
    let mut sprint_scores = supren_games::SprintScores::default();
    let mut high_scores_loaded = false;

    let mut last_cache_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
    let mut settings = get_cached_global_settings();
    backlight.set_config(&backlight_config(settings.backlight));
    let hw = get_cached_hardware_settings();
    let hw_bytes = unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(hw) as *const u8,
            core::mem::size_of_val(hw),
        )
    };
    renderer.update_hardware_snapshot(hw_bytes);
    let active_idx = get_cached_app_cache()._selection.profiles;
    renderer.update_settings_snapshot(*settings, *get_cached_active_profiles(), active_idx);
    let mut frame_interval =
        embassy_time::Duration::from_micros(looprate_to_interval_us(settings.target_fps as u32));
    let mut next_deadline = embassy_time::Instant::now() + frame_interval;

    let mut input_received = false;

    // Rough tick-vs-render CPU split, `defmt`-logged every
    // `TICK_RENDER_LOG_EVERY` render passes — a coarse diagnostic to
    // find out whether the game-logic tick (`renderer.update`,
    // dominated by `GamesHost::tick` while a game is active) or the
    // actual pixel-pushing render (`renderer.render`) is the bigger
    // per-frame cost, instead of guessing from static analysis alone.
    // Remove once no longer needed — not meant to be permanent.
    const TICK_RENDER_LOG_EVERY: u32 = 60;
    let mut tick_us_accum: u64 = 0;
    let mut render_us_accum: u64 = 0;
    let mut strip_cpu_us_accum: u64 = 0;
    let mut tick_render_sample_count: u32 = 0;

    event_task!(handle = handle, {
        // Wait for the next frame deadline, applying button/raw-IO input to
        // the menu system as soon as it arrives. Only the render itself is
        // gated to `next_deadline` — input is never delayed by the frame
        // rate, and arriving input doesn't trigger an out-of-cadence render.
        loop {
            match embassy_futures::select::select3(
                embassy_time::Timer::at(next_deadline),
                UI_CONTROLS.wait(),
                RAW_IO.receive(),
            )
            .await
            {
                embassy_futures::select::Either3::First(()) => break,
                embassy_futures::select::Either3::Second(ui_controls) => {
                    // Only flag a render if the input actually changed something
                    // — a held button bound to nothing on this page is a no-op
                    // and shouldn't drive per-frame redraws.
                    input_received |= renderer.handle_input(ui_controls);
                }
                embassy_futures::select::Either3::Third(raw) => {
                    // Raw IO only feeds the always-rendered pages (startup, main
                    // menu, calibration), which redraw on their own cadence, so
                    // it never needs to force a render here.
                    renderer.feed_raw_io(raw, embassy_time::Instant::now().as_millis());
                }
            }
        }

        let cpu_stats_updated = if let Some(fresh) = CPU_STATE.try_take() {
            supren_core::telemetry::SYSTEM_TELEMETRY.set_cpu_load(
                fresh.executor_stats[0].total_cpu_percent,
                fresh.executor_stats[1].total_cpu_percent,
            );
            *crate::cpu_telem::LAST_CPU_SNAPSHOT.lock().await = Some(fresh.clone());
            last_cpu_stats = fresh;
            true
        } else {
            false
        };

        let tick_t0 = embassy_time::Instant::now();
        renderer.update(
            settings.startup_time_ms as u64,
            embassy_time::Instant::now().as_millis(),
        );
        tick_us_accum += tick_t0.elapsed().as_micros();

        if let Some((id, bytes)) = renderer.take_pending_setting() {
            match dispatch_apply_setting(id, &bytes).await {
                Ok(()) => defmt::info!("setting {} applied", id),
                Err(e) => defmt::warn!("setting apply failed: {:?}", defmt::Debug2Format(&e)),
            }
        }

        if let Some(new_idx) = renderer.take_pending_profile() {
            let id = supren_core::settings::SELECTION_STATE_PROFILES_SETTING_ID;
            match dispatch_apply_setting(id, &[new_idx]).await {
                Ok(()) => defmt::info!("profile switched to {}", new_idx),
                Err(e) => defmt::warn!("profile switch failed: {:?}", defmt::Debug2Format(&e)),
            }
        }

        if renderer.take_profile_names_request() {
            let mut names = [[0u8; 16]; NUM_PROFILES];
            for (idx, name) in names.iter_mut().enumerate() {
                let mut temp_cache = *get_cached_app_cache();
                temp_cache.active_profiles = supren_core::settings::Profile::const_default();
                load_instance_into_cache(PROFILES_ENTITY_GROUP, idx, &mut temp_cache).await;
                if let Some(EntityValue::Bytes(b)) =
                    dispatch_get(PROFILE_NAME_SETTING_ID, &temp_cache)
                {
                    let len = b.len().min(name.len());
                    name[..len].copy_from_slice(&b[..len]);
                }
            }
            renderer.update_profile_names(&names);
        }

        if !high_scores_loaded {
            high_scores_loaded = true;
            game_scores = crate::tasks::storage::load_all_high_scores().await;
            for game in supren_games::GameId::ALL {
                renderer.set_high_scores(game, game_scores[game.index()]);
            }
            for data in crate::tasks::storage::load_all_pending_game_data().await {
                renderer.load_game_data(data);
            }
            sprint_scores = load_value(SPRINT_SCORES_KEY).await.unwrap_or_default();
            renderer.set_sprint_scores(sprint_scores);
        }

        if let Some(entry) = renderer.take_pending_sprint()
            && sprint_scores.submit(entry)
        {
            match try_queue_flash_write(SPRINT_SCORES_KEY, &sprint_scores) {
                Ok(()) => defmt::info!("sprint time {} queued for flash", entry.time_ms),
                Err(e) => defmt::warn!("sprint save failed: {:?}", defmt::Debug2Format(&e)),
            }
            renderer.set_sprint_scores(sprint_scores);
        }

        while let Some(data) = renderer.take_next_pending_game_data() {
            if let Err(e) = crate::tasks::storage::write_pending_game_data(&data) {
                defmt::warn!("game data save failed: {:?}", defmt::Debug2Format(&e));
            }
        }

        if let Some((game, entry)) = renderer.take_pending_score()
            && game_scores[game.index()].submit(entry)
        {
            if let Some(key) = game_scores_key(game) {
                match try_queue_flash_write(key, &game_scores[game.index()]) {
                    Ok(()) => defmt::info!("high score {} queued for flash", entry.score),
                    Err(e) => {
                        defmt::warn!("high score save failed: {:?}", defmt::Debug2Format(&e))
                    }
                }
            }
            renderer.set_high_scores(game, game_scores[game.index()]);
        }

        if let Some(result) = renderer.take_calib_result() {
            let ui = result.ui;
            let enc = result.encoder;
            match update_and_queue_hardware_settings(|s| {
                s.io_config.ui = ui;
                s.io_config.encoder = enc;
            })
            .await
            {
                Ok(()) => defmt::info!("calibration queued for flash"),
                Err(e) => {
                    defmt::warn!("calibration save failed: {:?}", defmt::Debug2Format(&e))
                }
            }
        }

        let current_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
        let cache_changed = current_version != last_cache_version;
        if cache_changed {
            last_cache_version = current_version;
            let new_settings = get_cached_global_settings();
            if new_settings.target_fps != settings.target_fps {
                frame_interval = embassy_time::Duration::from_micros(looprate_to_interval_us(
                    new_settings.target_fps as u32,
                ));
                next_deadline = embassy_time::Instant::now() + frame_interval;
            }
            if new_settings.backlight != settings.backlight {
                backlight.set_config(&backlight_config(new_settings.backlight));
            }
            settings = new_settings;
            let new_hw = get_cached_hardware_settings();
            let new_hw_bytes = unsafe {
                core::slice::from_raw_parts(
                    core::ptr::from_ref(new_hw) as *const u8,
                    core::mem::size_of_val(new_hw),
                )
            };
            renderer.update_hardware_snapshot(new_hw_bytes);
            let new_active_idx = get_cached_app_cache()._selection.profiles;
            renderer.update_settings_snapshot(
                *new_settings,
                *get_cached_active_profiles(),
                new_active_idx,
            );
        }

        // ── Strip rendering ──────────────────────────────────────────────
        // All pages render through strips. `should_render_strip` checks
        // animation + stale buffer; continuous sources (CPU-stats 1 Hz,
        // cursor blink 2 Hz) are explicit triggers.
        //
        // `strip_blink_changed` has an internal side-effect (updates
        // last-blink state), so it must be evaluated every frame
        // regardless of the other conditions — compute it first.
        let blink_dirty = renderer.strip_blink_changed();
        // Benchmark mode: About page forces continuous rendering so
        // the defmt log shows raw strip throughput (render + SPI).
        let strip_bench = renderer.is_about_page();

        if renderer.should_render_strip()
            || input_received
            || cache_changed
            || cpu_stats_updated
            || blink_dirty
            || strip_bench
        {
            let dirty_regions = if strip_bench {
                [Some((0i32, DISPLAY_HEIGHT)), None, None]
            } else {
                renderer.strip_dirty_regions()
            };

            renderer.prepare_strip_frame();

            let frame_t0 = embassy_time::Instant::now();
            let mut cpu_render_us: u64 = 0;
            let mut strips_rendered = 0usize;
            for region in dirty_regions.into_iter().flatten() {
                let window_y0 = region.0.clamp(0, DISPLAY_HEIGHT);
                let window_y1 = region.1.clamp(window_y0, DISPLAY_HEIGHT);
                if window_y0 == window_y1 {
                    continue;
                }
                let window_count = ((window_y1 - window_y0) as usize).div_ceil(STRIP_HEIGHT);
                strips_rendered += window_count;
                disp.begin_window(
                    0,
                    window_y0 as u16,
                    DISPLAY_WIDTH as u16,
                    (window_y1 - window_y0) as u16,
                );
                // Ping-ponged strip buffers within this disjoint damage band.
                let mut cur_is_a = true;
                let mut prev_sent: Option<usize> = None;
                for i in 0..window_count {
                    let strip_y0 = window_y0 + (i * STRIP_HEIGHT) as i32;
                    let strip_height = (window_y1 - strip_y0).min(STRIP_HEIGHT as i32);
                    let strip_bytes = DISPLAY_WIDTH as usize * strip_height as usize * 2;
                    let (prev_buf, render_buf): (&AboutStrip, &mut AboutStrip) = if cur_is_a {
                        (&*strip_buf_b, &mut *strip_buf_a)
                    } else {
                        (&*strip_buf_a, &mut *strip_buf_b)
                    };
                    let prev_to_send = prev_sent;
                    embassy_futures::join::join(
                        async {
                            if let Some(bytes) = prev_to_send {
                                disp.send_pixels(&prev_buf.as_bytes()[..bytes]).await;
                            }
                        },
                        async {
                            let strip_t0 = embassy_time::Instant::now();
                            renderer.render_strip_window(
                                render_buf,
                                strip_y0,
                                strip_height,
                                &last_cpu_stats,
                            );
                            cpu_render_us += strip_t0.elapsed().as_micros();
                        },
                    )
                    .await;
                    prev_sent = Some(strip_bytes);
                    cur_is_a = !cur_is_a;
                    yield_now().await;
                }
                if let Some(last_bytes) = prev_sent {
                    let last_buf: &AboutStrip = if cur_is_a {
                        &*strip_buf_b
                    } else {
                        &*strip_buf_a
                    };
                    disp.send_pixels(&last_buf.as_bytes()[..last_bytes]).await;
                }
            }

            let frame_us = frame_t0.elapsed().as_micros();
            render_us_accum += frame_us;
            strip_cpu_us_accum += cpu_render_us;
            renderer.mark_strip_rendered();

            tick_render_sample_count += 1;
            if tick_render_sample_count >= TICK_RENDER_LOG_EVERY {
                defmt::info!(
                    "strip avg over {} frames: tick={}us total={}us cpu={}us spi~={}us ({}fps, {}/{} strips)",
                    tick_render_sample_count,
                    tick_us_accum / tick_render_sample_count as u64,
                    render_us_accum / tick_render_sample_count as u64,
                    strip_cpu_us_accum / tick_render_sample_count as u64,
                    (render_us_accum - strip_cpu_us_accum) / tick_render_sample_count as u64,
                    (1_000_000u64 * tick_render_sample_count as u64)
                        .checked_div(render_us_accum)
                        .unwrap_or(0),
                    strips_rendered,
                    NUM_STRIPS,
                );
                if let Some(t) = renderer.balmung_draw_timings() {
                    defmt::info!(
                        "balmung clear={}us map={}us entities={}us hud={}us",
                        t.tile_clear_us,
                        t.map_blit_us,
                        t.entities_us,
                        t.hud_us,
                    );
                }
                tick_us_accum = 0;
                render_us_accum = 0;
                strip_cpu_us_accum = 0;
                tick_render_sample_count = 0;
            }
        }

        // Fixed-rate schedule anchored to wall-clock time (no drift). A frame
        // that runs slightly long still fires right away on its next tick;
        // only once it's more than one `frame_interval` behind do we skip
        // ahead — bounding catch-up to a single immediate tick instead of
        // bursting through every missed deadline (what caused hangs at
        // >60fps).
        next_deadline = advance_deadline(next_deadline, frame_interval);
        input_received = false;
    });
}
