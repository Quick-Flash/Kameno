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
use embedded_graphics::pixelcolor::Rgb565;
use lcd_async::raw_framebuf::RawFrameBuf;
use supren_core::settings::{NUM_PROFILES, PROFILE_NAME_SETTING_ID, PROFILES_ENTITY_GROUP};
use supren_core::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, supren_canvas_color, supren_style};
use supren_core::ui::renderer::UiRenderer;
use supren_protocol::entity::EntityValue;
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::event_task;
use task_runtime::macros::{advance_deadline, looprate_to_interval_us};
use task_runtime::task_handle::TaskHandle;

// Two full-frame Rgb565 framebuffers, owned exclusively by the display task
// and ping-ponged: one streams to the panel over SPI while the other is
// rendered into, so the (CPU-bound) render and the (DMA-bound) transmit
// overlap instead of running back to back — see the main loop.
const FRAMEBUF_SIZE: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2;
static mut FRAMEBUF_A: [u8; FRAMEBUF_SIZE] = [0u8; FRAMEBUF_SIZE];
static mut FRAMEBUF_B: [u8; FRAMEBUF_SIZE] = [0u8; FRAMEBUF_SIZE];

// ── Real strip/DMA-window renderer (rendering overhaul's literal Phase 5,
// design doc Sections 5-6) — About page only so far (Section 20: "adopted
// first by whichever migrated UI page ... is simplest, not by Balmung").
// Two small window-sized buffers, ping-ponged the exact same way
// `FRAMEBUF_A`/`FRAMEBUF_B` are above, just re-scoped from one whole frame
// to one 16-row window — see the main loop's `wants_strip_render` branch.
// `STRIP_HEIGHT` is a tunable choice, not a load-bearing constant (Section
// 5's "a strip is one DMA-window choice, not the design" framing) —
// 320 % 32 == 0 so every window is a full `STRIP_HEIGHT` rows, no partial
// last window to special-case.
//
// Retuned 32 -> 80 after on-device A/B testing (design doc Section 7.4
// item 4): measured CPU on the scrolling hardware settings page dropped
// from ~67% to ~50%. **Reverted back to 32** after that change (~45 KB
// more RAM for the strip buffers) reduced free RAM enough to reintroduce
// a real crash: selecting Balmung froze the whole UI (see
// `project-balmung-draw-side-effects` memory) — `BalmungLive` alone is
// ~50 KB (its own `Tic80State` owns a full mutable copy of the world
// map), and at STRIP_HEIGHT=80 there wasn't enough headroom left for it
// to construct safely. Confirmed directly: reverting this to 32 (this
// change, nothing else) made the freeze go away. Don't re-raise this
// without either (a) reducing Balmung's own resident size first (the
// user's stated direction: move large one-off game state like this onto
// a small heap via `Box`/an allocator, instead of embedding it directly
// in `ActiveGame`/`GamesHost`/`UiRenderer`'s static storage — not done
// yet, tracked as future work), or (b) re-confirming on hardware that
// Balmung still loads at whatever new value is tried.
const STRIP_HEIGHT: usize = 32;
const NUM_STRIPS: usize = DISPLAY_HEIGHT as usize / STRIP_HEIGHT;
type AboutStrip = supren_render::StripBuffer<
    { DISPLAY_WIDTH as usize },
    STRIP_HEIGHT,
    { DISPLAY_WIDTH as usize * STRIP_HEIGHT * 2 },
>;
static mut STRIP_BUF_A: AboutStrip = AboutStrip::new();
static mut STRIP_BUF_B: AboutStrip = AboutStrip::new();

// ── Hardware vertical scroll geometry (ST7789 VSCRDEF/VSCSAD) ────────────────
// The scroll region is the settings-list area; the title and hint sit in the
// fixed areas so they don't scroll. VSCRDEF/VSCSAD operate in NATIVE line
// coordinates (0..319), which the driver does NOT rotate. With the panel at
// Rotation::Deg180, native_line = 319 - user_y, so the user-space top/bottom
// margins map to the native bottom/top fixed areas respectively:
//   list user y [32, 296)  -> native lines [24, 288)  (the 264px scroll area)
//   title/top user y [0,32) -> native [288,320)        -> bottom fixed area
//   hint/bottom user y [296,320) -> native [0,24)      -> top fixed area
// These are the first knobs to tune on hardware: if the list is shifted or
// clipped when entering a group, TFA/BFA are off; if it looks pre-scrolled,
// SCROLL_BASE is off.
//
// TFA is 23 (not 24) on purpose: the VSA's bottom boundary line doesn't scroll
// (it's the scroll seam), so the scroll area is extended one line down into the
// blank slack below the last row. That puts the stuck seam line on a blank
// pixel instead of the bottom row of list text, leaving VSA = 265 native lines
// while the content ring stays 264 (22 rows); the extra line is always blank.
const SCROLL_TFA: u16 = 23; // native top fixed area (hint + bottom margin)
const SCROLL_BFA: u16 = 32; // native bottom fixed area (title + top margin)
/// VSCSAD value for "no scroll" — the frame-memory line shown at the top of
/// the vertical scroll area. Equals the TFA for an un-scrolled region.
const SCROLL_BASE: u16 = SCROLL_TFA;
/// Height of the scroll area in native lines (mirrors `settings_group::VSA_PX`).
const SCROLL_VSA: i32 = 264;
/// Sign mapping the ring scroll offset to the VSCSAD register. Under Deg180 the
/// native scan is reversed, so the default negates the offset. **If the list
/// scrolls the wrong way (or shows the wrong rows) on hardware, this is the one
/// knob to flip** (-1 ↔ +1).
const SCROLL_DIR: i32 = -1;

/// Converts a ring scroll offset (px within the VSA) to the VSCSAD register
/// value. Kept here next to the other hardware scroll constants so the Deg180
/// mapping has a single home.
fn scroll_offset_to_vscsad(ring_px: i32) -> u16 {
    (SCROLL_BASE as i32 + (SCROLL_DIR * ring_px).rem_euclid(SCROLL_VSA)) as u16
}

// Scrollbar column geometry (mirrors `settings_group`), used to retransmit just
// the 2px-wide scrollbar after a partial scroll step (the thumb moves outside
// the redrawn row band). Spans the VSA plus the one seam line below it.
const SCROLLBAR_X: u16 = 238; // settings_group draw_scrollbar TRACK_X
const SCROLLBAR_W: u16 = 2; // settings_group::SCROLLBAR_W
const SCROLLBAR_TOP: u16 = 32; // settings_group::LIST_TOP
const SCROLLBAR_H: u16 = SCROLL_VSA as u16 + 1;
// Gather buffer for the non-contiguous scrollbar column (row-major 2×H pixels).
static mut SCROLLBAR_COL: [u8; SCROLLBAR_W as usize * SCROLLBAR_H as usize * 2] =
    [0; SCROLLBAR_W as usize * SCROLLBAR_H as usize * 2];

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
    // only place FRAMEBUF_A/FRAMEBUF_B are named, and the task never yields
    // while holding a `RawFrameBuf` over either across an await that could
    // re-enter here (it's a single, non-reentrant embassy task; the buffers
    // are ping-ponged, never aliased).
    let framebuf_a: &'static mut [u8; FRAMEBUF_SIZE] =
        unsafe { &mut *core::ptr::addr_of_mut!(FRAMEBUF_A) };
    let framebuf_b: &'static mut [u8; FRAMEBUF_SIZE] =
        unsafe { &mut *core::ptr::addr_of_mut!(FRAMEBUF_B) };

    // SAFETY: same reasoning as `FRAMEBUF_A`/`FRAMEBUF_B` above — exclusive,
    // non-reentrant ownership by this task, ping-ponged, never aliased.
    let strip_buf_a: &'static mut AboutStrip =
        unsafe { &mut *core::ptr::addr_of_mut!(STRIP_BUF_A) };
    let strip_buf_b: &'static mut AboutStrip =
        unsafe { &mut *core::ptr::addr_of_mut!(STRIP_BUF_B) };

    let style = supren_style();
    let canvas_color = supren_canvas_color();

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

    let mut back_is_a = true;
    let mut pending_dirty_rows: Option<(i32, i32)> = None;
    let mut input_received = false;
    // Whether the previous frame used single-buffer (list) mode, so we can set
    // up / tear down the hardware vertical scroll region on the transition.
    let mut prev_hw_scroll = false;
    // Last VSCSAD value written, to avoid redundant register writes.
    let mut last_vscsad: u16 = SCROLL_BASE;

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
    // Further Balmung-specific sub-split of `render_us_accum`, sourced
    // from `GamesHost::balmung_draw_timings` (only `Some` while
    // Balmung is the active game) — see
    // `balmung::game::DrawPhaseTimings`'s own doc comment. A permanent
    // rendering-pipeline profiling breakdown, not a one-off diagnostic.
    let mut balmung_tile_clear_us_accum: u64 = 0;
    let mut balmung_map_blit_us_accum: u64 = 0;
    let mut balmung_entities_us_accum: u64 = 0;
    let mut balmung_hud_us_accum: u64 = 0;
    let mut balmung_sample_count: u32 = 0;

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

        // Most pages (settings, menus, etc.) only change in response to
        // input or a settings change — re-running render's widget diffing
        // every tick on those is wasted work that eats into the frame
        // budget. Pages that animate on their own (startup, main menu,
        // calibration), or a buffer that's still showing a stale page after
        // a navigation, always render.
        // Set up the hardware vertical scroll region when entering the list
        // page, and tear it down (restore full-screen, no scroll) when leaving.
        let single_buffer = renderer.wants_single_buffer();
        // Hardware vertical scroll is settings-only; a single-buffered page
        // (e.g. Snake) must NOT enable it or the whole frame would shift.
        let hw_scroll = renderer.wants_hw_scroll();
        if hw_scroll != prev_hw_scroll {
            if hw_scroll {
                disp.set_vertical_scroll_region(SCROLL_TFA, SCROLL_BFA);
                disp.set_vertical_scroll_offset(SCROLL_BASE);
                last_vscsad = SCROLL_BASE;
            } else {
                disp.set_vertical_scroll_offset(0);
                disp.set_vertical_scroll_region(0, 0);
            }
            prev_hw_scroll = hw_scroll;
        }

        if renderer.wants_strip_render() {
            // Real strip/DMA-window path (rendering overhaul's literal
            // Phase 5) — all alt-UI pages.
            //
            // `should_render_strip` checks animation + stale buffer only
            // (NOT continuous), because rendering 20 full-screen strips
            // every frame at 60 Hz is far too expensive.  Continuous
            // sources — CPU-stats (1 Hz), cursor blink (2 Hz) — are
            // explicit triggers here instead.
            //
            // `strip_blink_changed` has an internal side-effect (updates
            // last-blink state), so it must be evaluated every frame
            // regardless of the other conditions — compute it first.
            let blink_dirty = renderer.strip_blink_changed();
            // Benchmark mode: About page forces continuous rendering so
            // the defmt log shows raw strip throughput (render + SPI).
            // Intentional — a baseline measurement for a near-empty
            // full-screen update. Leave this on until told to remove it.
            let strip_bench = renderer.is_about_page();

            if renderer.should_render_strip()
                || input_received
                || cache_changed
                || cpu_stats_updated
                || blink_dirty
                || strip_bench
            {
                // Dirty-strip tracking: only render+send strips that
                // overlap the dirty Y-pixel range, matching the
                // framebuffer path's partial-update efficiency.
                // Benchmark mode forces full-screen for throughput measurement.
                let (dirty_y0, dirty_y1) = if strip_bench {
                    (0i32, DISPLAY_HEIGHT)
                } else {
                    renderer.strip_dirty_rows()
                };
                let first_strip = (dirty_y0 / STRIP_HEIGHT as i32).max(0) as usize;
                let last_strip = (((dirty_y1 + STRIP_HEIGHT as i32 - 1) / STRIP_HEIGHT as i32)
                    as usize)
                    .min(NUM_STRIPS);

                // Rendering overhaul Phase 8: one-time per-frame prep
                // (currently just rebuilds SettingsGroup's descriptor
                // cache) — must run before the per-strip loop, never
                // once per strip. See `UiRenderer::prepare_strip_frame`'s
                // own doc comment.
                renderer.prepare_strip_frame();

                let frame_t0 = embassy_time::Instant::now();
                let mut cpu_render_us: u64 = 0;
                // Set the display window once for the entire dirty region.
                // The display auto-increments its write pointer after RAMWR,
                // so subsequent send_pixels calls stream contiguously.
                disp.begin_window(
                    0,
                    (first_strip * STRIP_HEIGHT) as u16,
                    DISPLAY_WIDTH as u16,
                    ((last_strip - first_strip) * STRIP_HEIGHT) as u16,
                );
                // Ping-ponged the same way `FRAMEBUF_A`/`FRAMEBUF_B` are in
                // the whole-frame path below, just re-scoped to one
                // `STRIP_HEIGHT`-row window: render window N into the
                // buffer not currently being transmitted, while window
                // N-1 streams out over SPI/DMA.
                let mut cur_is_a = true;
                let mut prev_sent: Option<usize> = None;
                for i in first_strip..last_strip {
                    let window_y0 = (i * STRIP_HEIGHT) as i32;

                    let (prev_buf, render_buf): (&AboutStrip, &mut AboutStrip) = if cur_is_a {
                        (&*strip_buf_b, &mut *strip_buf_a)
                    } else {
                        (&*strip_buf_a, &mut *strip_buf_b)
                    };

                    let prev_to_send = prev_sent;
                    embassy_futures::join::join(
                        async {
                            if prev_to_send.is_some() {
                                disp.send_pixels(prev_buf.as_bytes()).await;
                            }
                        },
                        async {
                            let strip_t0 = embassy_time::Instant::now();
                            renderer.render_strip_window(
                                render_buf,
                                window_y0,
                                STRIP_HEIGHT as i32,
                                &last_cpu_stats,
                            );
                            cpu_render_us += strip_t0.elapsed().as_micros();
                        },
                    )
                    .await;
                    prev_sent = Some(i);
                    cur_is_a = !cur_is_a;
                }
                // The last rendered strip has no following strip to
                // overlap its transmit with — send it now on its own.
                if prev_sent.is_some() {
                    let last_buf: &AboutStrip = if cur_is_a {
                        &*strip_buf_b
                    } else {
                        &*strip_buf_a
                    };
                    disp.send_pixels(last_buf.as_bytes()).await;
                }

                let frame_us = frame_t0.elapsed().as_micros();
                render_us_accum += frame_us;
                strip_cpu_us_accum += cpu_render_us;
                renderer.mark_strip_rendered();

                tick_render_sample_count += 1;
                if tick_render_sample_count >= TICK_RENDER_LOG_EVERY {
                    let strips_rendered = last_strip - first_strip;
                    defmt::info!(
                        "strip avg over {} frames: total={}us cpu={}us spi~={}us ({}fps, {}/{} strips)",
                        tick_render_sample_count,
                        render_us_accum / tick_render_sample_count as u64,
                        strip_cpu_us_accum / tick_render_sample_count as u64,
                        (render_us_accum - strip_cpu_us_accum) / tick_render_sample_count as u64,
                        (1_000_000u64 * tick_render_sample_count as u64)
                            .checked_div(render_us_accum)
                            .unwrap_or(0),
                        strips_rendered,
                        NUM_STRIPS,
                    );
                    tick_us_accum = 0;
                    render_us_accum = 0;
                    strip_cpu_us_accum = 0;
                    tick_render_sample_count = 0;
                }
            }
            // The strip path never touches FRAMEBUF_A/B — a stale pending
            // band from before must not be replayed once another page
            // returns to the ping-pong path below.
            pending_dirty_rows = None;
        } else {
            if single_buffer {
                // Single-buffer list mode: render the page into one fixed buffer
                // and transmit its dirty band sequentially (no ping-pong). The
                // upcoming hardware scroll needs the panel's GRAM — not a second
                // MCU frame — as the persistent surface, and the per-frame work
                // here is tiny (a row recolor or a one-row scroll write), so the
                // render/transmit overlap isn't worth the dual-buffer bookkeeping.
                // `render` is always called with `back_is_a = true` (buffer 0).
                if renderer.should_render(true) || input_received || cache_changed {
                    let dirty = {
                        let mut back_fbuf = RawFrameBuf::<Rgb565, _>::new(
                            &mut framebuf_a[..],
                            DISPLAY_WIDTH as usize,
                            DISPLAY_HEIGHT as usize,
                        );
                        renderer.render(
                            &mut back_fbuf,
                            true,
                            &last_cpu_stats,
                            cpu_stats_updated,
                            &style,
                            canvas_color,
                            settings.animation_time_ms,
                        )
                    };
                    if let Some(swap) = renderer.take_row_swap() {
                        swap.apply(
                            &mut framebuf_a[..],
                            DISPLAY_WIDTH as usize,
                            DISPLAY_HEIGHT as usize,
                        );
                    }
                    if let Some((y0, y1)) = dirty {
                        let y0 = y0.clamp(0, DISPLAY_HEIGHT) as u16;
                        let y1 = y1.clamp(0, DISPLAY_HEIGHT) as u16;
                        let height = y1.saturating_sub(y0);
                        if height > 0 {
                            let stride = DISPLAY_WIDTH as usize * 2;
                            let bytes = &framebuf_a[y0 as usize * stride..y1 as usize * stride];
                            disp.show_raw_data(0, y0, DISPLAY_WIDTH as u16, height, bytes)
                                .await;
                        }
                    }
                    // Rotate the panel to the new scroll position immediately after
                    // the row band (which holds the moved highlight) reaches GRAM,
                    // and BEFORE the slower scrollbar-column transfer. Otherwise the
                    // panel can scan the new highlight under the old scroll for the
                    // duration of the scrollbar transfer, flashing it at the very
                    // edge for a frame before the scroll catches up.
                    if let Some(px) = renderer.take_scroll_offset() {
                        let vscsad = scroll_offset_to_vscsad(px);
                        if vscsad != last_vscsad {
                            disp.set_vertical_scroll_offset(vscsad);
                            last_vscsad = vscsad;
                        }
                    }
                    // On a partial scroll step the row band above doesn't cover the
                    // scrollbar (the thumb moved elsewhere), so gather and retransmit
                    // the 2px scrollbar column from the freshly drawn framebuffer.
                    if renderer.take_transmit_scrollbar() {
                        let col = unsafe { &mut *core::ptr::addr_of_mut!(SCROLLBAR_COL) };
                        let stride = DISPLAY_WIDTH as usize * 2;
                        let px_w = SCROLLBAR_W as usize * 2;
                        let mut n = 0;
                        for y in SCROLLBAR_TOP..SCROLLBAR_TOP + SCROLLBAR_H {
                            let off = y as usize * stride + SCROLLBAR_X as usize * 2;
                            col[n..n + px_w].copy_from_slice(&framebuf_a[off..off + px_w]);
                            n += px_w;
                        }
                        disp.show_raw_data(
                            SCROLLBAR_X,
                            SCROLLBAR_TOP,
                            SCROLLBAR_W,
                            SCROLLBAR_H,
                            &col[..n],
                        )
                        .await;
                    }
                }
                // A stale band from before must not be replayed when we return to
                // the ping-pong path on the next page.
                pending_dirty_rows = None;
            } else if renderer.should_render(back_is_a) || input_received || cache_changed {
                let (front_bytes, back_storage): (&[u8], &mut [u8]) = if back_is_a {
                    (&framebuf_b[..], &mut framebuf_a[..])
                } else {
                    (&framebuf_a[..], &mut framebuf_b[..])
                };

                let ((), new_dirty_rows): ((), Option<(i32, i32)>) = embassy_futures::join::join(
                    async {
                        let Some((y0, y1)) = pending_dirty_rows else {
                            return;
                        };
                        let y0 = y0.clamp(0, DISPLAY_HEIGHT) as u16;
                        let y1 = y1.clamp(0, DISPLAY_HEIGHT) as u16;
                        let height = y1.saturating_sub(y0);
                        if height == 0 {
                            return;
                        }
                        let stride = DISPLAY_WIDTH as usize * 2;
                        let bytes = &front_bytes[y0 as usize * stride..y1 as usize * stride];
                        disp.show_raw_data(0, y0, DISPLAY_WIDTH as u16, height, bytes)
                            .await;
                    },
                    async {
                        let render_t0 = embassy_time::Instant::now();
                        let dirty = {
                            let mut back_fbuf = RawFrameBuf::<Rgb565, _>::new(
                                &mut *back_storage,
                                DISPLAY_WIDTH as usize,
                                DISPLAY_HEIGHT as usize,
                            );
                            renderer.render(
                                &mut back_fbuf,
                                back_is_a,
                                &last_cpu_stats,
                                cpu_stats_updated,
                                &style,
                                canvas_color,
                                settings.animation_time_ms,
                            )
                        };
                        render_us_accum += render_t0.elapsed().as_micros();
                        if let Some(t) = renderer.balmung_draw_timings() {
                            balmung_tile_clear_us_accum += t.tile_clear_us as u64;
                            balmung_map_blit_us_accum += t.map_blit_us as u64;
                            balmung_entities_us_accum += t.entities_us as u64;
                            balmung_hud_us_accum += t.hud_us as u64;
                            balmung_sample_count += 1;
                        }
                        // In-place row recolor for an in-view selection move —
                        // applied to the raw back-buffer bytes instead of
                        // re-rendering any text (see `RowSwap`).
                        if let Some(swap) = renderer.take_row_swap() {
                            swap.apply(
                                back_storage,
                                DISPLAY_WIDTH as usize,
                                DISPLAY_HEIGHT as usize,
                            );
                        }
                        dirty
                    },
                )
                .await;

                pending_dirty_rows = new_dirty_rows;
                back_is_a = !back_is_a;

                tick_render_sample_count += 1;
                if tick_render_sample_count >= TICK_RENDER_LOG_EVERY {
                    defmt::info!(
                        "tick/render avg over {} frames: tick={}us render={}us",
                        tick_render_sample_count,
                        tick_us_accum / tick_render_sample_count as u64,
                        render_us_accum / tick_render_sample_count as u64,
                    );
                    tick_us_accum = 0;
                    render_us_accum = 0;
                    tick_render_sample_count = 0;

                    if balmung_sample_count > 0 {
                        defmt::info!(
                            "balmung render split avg over {} frames: tile_clear={}us map_blit={}us entities={}us hud={}us",
                            balmung_sample_count,
                            balmung_tile_clear_us_accum / balmung_sample_count as u64,
                            balmung_map_blit_us_accum / balmung_sample_count as u64,
                            balmung_entities_us_accum / balmung_sample_count as u64,
                            balmung_hud_us_accum / balmung_sample_count as u64,
                        );
                    }
                    balmung_tile_clear_us_accum = 0;
                    balmung_map_blit_us_accum = 0;
                    balmung_entities_us_accum = 0;
                    balmung_hud_us_accum = 0;
                    balmung_sample_count = 0;
                }
            } else if let Some((y0, y1)) = pending_dirty_rows.take() {
                // Nothing new was rendered this tick, but the previous frame's
                // render still needs to reach the panel.
                let front_bytes: &[u8] = if back_is_a {
                    &framebuf_b[..]
                } else {
                    &framebuf_a[..]
                };
                let y0 = y0.clamp(0, DISPLAY_HEIGHT) as u16;
                let y1 = y1.clamp(0, DISPLAY_HEIGHT) as u16;
                let height = y1.saturating_sub(y0);
                if height > 0 {
                    let stride = DISPLAY_WIDTH as usize * 2;
                    let bytes = &front_bytes[y0 as usize * stride..y1 as usize * stride];
                    disp.show_raw_data(0, y0, DISPLAY_WIDTH as u16, height, bytes)
                        .await;
                }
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
