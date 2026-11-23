/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::board_settings::{
    AppCache, all_setting_descriptors, dispatch_apply_setting, dispatch_get,
    load_instance_into_cache, update_and_queue_hardware_settings,
};
use crate::driver::pio_spi::PioDisplay;
use crate::tasks::adc::{STICK_VALUES, drain_stick_history, hid_axes};
use crate::tasks::crsf::{MENU_REQUESTS, MODULE_FRAMES, MenuRequest, link_state, menu_session};
use crate::tasks::file_ops::{FileOpReply, UI_LIST_QUEUE, UI_LIST_REPLY};
use crate::tasks::game_audio::GAME_AUDIO_EVENTS;
use crate::tasks::mcp23017::{RAW_IO, UI_CONTROLS};
use crate::tasks::playback::{NOW_PLAYING, PLAYBACK_CONTROL, TRACK_FRAMES, TRACK_LENGTH_S};
use crate::tasks::storage::{CACHE_UPDATE_COUNT, get_cached_app_cache};
use crate::tasks::usb_serial::hid_buttons;
use crate::{CPU_STATE, TOTAL_CORES, TOTAL_TASKS};
use core::future::Future;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU16, Ordering};
use embassy_rp::pwm::{Config as PwmConfig, Pwm};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use supren_core::elrs_menu::ElrsMenu;
use supren_core::settings::{NUM_PROFILES, PROFILE_NAME_SETTING_ID, PROFILES_ENTITY_GROUP};
use supren_core::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH};
use supren_core::ui::renderer::{FrameCadence, GlyphCache, ScreenSession, UiRenderer};
use supren_protocol::entity::EntityValue;
use supren_protocol::messages::CalibrationTarget;
use supren_render::STRIP_HEIGHT;
use task_runtime::event_task;
use task_runtime::macros::advance_deadline;
use task_runtime::task_handle::TaskHandle;

// ── Strip / DMA-window renderer ─────────────────────────────────────────
// All pages now render through strips — no full-frame buffers remain.
// Two small window-sized buffers, ping-ponged: render strip N into
// the idle buffer while strip N-1 streams out over SPI/DMA.
// `STRIP_HEIGHT` is a tunable choice, not a load-bearing constant —
// 320 % STRIP_HEIGHT must equal 0 for even division. 32 rows = 10 strips
// per frame. Smaller strips reduce cooperative poll latency but measured
// 29fps versus 42fps, so scheduler work stealing handles latency instead.
type AboutStrip = supren_render::StripBuffer<
    { DISPLAY_WIDTH as usize },
    STRIP_HEIGHT,
    { DISPLAY_WIDTH as usize * STRIP_HEIGHT / 2 * 3 },
>;
static mut STRIP_BUF_A: AboutStrip = AboutStrip::new();
static mut STRIP_BUF_B: AboutStrip = AboutStrip::new();
static mut GLYPH_CACHE: GlyphCache = GlyphCache::new();
static mut ELRS_MENU: ElrsMenu = ElrsMenu::new();
/// The live game or Ink screen state: the largest single piece of UI state,
/// kept here so it is never built by value or held in the task's future.
/// Uninitialized so it lands in `.bss`: `Empty` is not all-zero bytes, and a
/// `.data` image would be copied from flash at every boot.
static mut SCREEN_SESSION: MaybeUninit<ScreenSession> = MaybeUninit::uninit();

pub static CALIBRATION_REQUEST: Signal<CriticalSectionRawMutex, CalibrationTarget> = Signal::new();
/// Game to open, from the USB `StartGame` request.
pub static GAME_REQUEST: Signal<CriticalSectionRawMutex, supren_games::GameId> = Signal::new();

// ── Backlight PWM dimming ─────────────────────────────────────────────────
/// PWM `top` (counter wrap). Duty = `compare_b / (top + 1)`; a compare of
/// `top + 1` drives the output fully high. Chosen so the PWM frequency
/// (`sys_clk / (BL_TOP + 1)`, no divider) sits at ~20–37 kHz across the
/// 150–275 MHz clock presets — above audible range and flicker-free.
const BL_TOP: u16 = 7499;

/// Height of the next strip with `remaining` rows left in the window. Tapered
/// windows end with 24, 16, 12, 8 and 4 row strips; otherwise strips are full.
fn strip_height(remaining: i32, taper: bool) -> i32 {
    let full = STRIP_HEIGHT as i32;
    if !taper {
        return remaining.min(full);
    }
    match remaining {
        r if r > 64 => (r - 64).min(full),
        r if r > 40 => r - 40,
        r if r > 24 => r - 24,
        r if r > 12 => r - 12,
        r if r > 4 => r - 4,
        r => r,
    }
}

/// Volume (percent) the audio task plays at instead of the saved setting,
/// while an emulator menu previews it; `NO_VOLUME_OVERRIDE` otherwise.
pub static VOLUME_OVERRIDE: AtomicU16 = AtomicU16::new(NO_VOLUME_OVERRIDE);
pub const NO_VOLUME_OVERRIDE: u16 = u16::MAX;

/// Builds a PWM config for a backlight brightness percentage (0–100).
/// `compare_b = brightness * 75` maps 0 → off and 100 → `BL_TOP + 1` (full on).
/// Public so the board can build the initial `Pwm` before handing it to the task.
pub fn backlight_config(brightness: u8) -> PwmConfig {
    let mut cfg = PwmConfig::default();
    cfg.top = BL_TOP;
    let duty = brightness.min(100) as u16 * 75;
    // Feather's original backlight pin uses channel B; the controller target
    // uses GPIO24, which is channel A. Keep both channels configured so the
    // selected physical backlight pin receives the requested duty cycle.
    cfg.compare_a = duty;
    cfg.compare_b = duty;
    cfg
}

/// Applies one coherent cache snapshot. Both startup and cache-version changes
/// use this path so renderer state cannot drift between them.
fn apply_cache_snapshot<const TASKS: usize, const CORES: usize>(
    renderer: &mut UiRenderer<TASKS, CORES>,
    snapshot: &AppCache,
) {
    let hardware = snapshot.hardware_settings;
    let hardware_bytes = unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(&hardware).cast::<u8>(),
            core::mem::size_of_val(&hardware),
        )
    };
    renderer.update_hardware_snapshot(hardware_bytes);
    let elrs = snapshot.elrs_settings;
    renderer.update_elrs_settings_snapshot(unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(&elrs).cast::<u8>(),
            core::mem::size_of_val(&elrs),
        )
    });
    let battery = snapshot.battery_settings;
    renderer.update_battery_settings_snapshot(unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(&battery).cast::<u8>(),
            core::mem::size_of_val(&battery),
        )
    });
    renderer.set_calibration_center(hardware.io_config.ui.center);
    renderer.update_settings_snapshot(
        snapshot.global_settings,
        snapshot.active_profiles,
        snapshot._selection.profiles,
    );
}

/// Services one folder-listing request (music, or a console's ROMs). File
/// browsing owns a dedicated queue/reply pair because USB file operations
/// have a different consumer.
async fn refresh_list<const TASKS: usize, const CORES: usize>(
    renderer: &mut UiRenderer<TASKS, CORES>,
) {
    let Some((folder, start)) = renderer.take_list_request() else {
        return;
    };

    UI_LIST_QUEUE.send((folder, start)).await;
    // The SD task lists only the files `folder` accepts, and their total.
    if let FileOpReply::List {
        entries,
        next_start_index,
        ..
    } = UI_LIST_REPLY.wait().await
    {
        renderer.update_list(
            entries
                .as_slice()
                .iter()
                .map(|entry| (&entry.name, entry.name_len, entry.size)),
            next_start_index,
            true,
        );
    } else {
        renderer.update_list(core::iter::empty(), 0, false);
    }
}

/// Loads profile labels only after the profile selector requests them.
async fn refresh_profile_names<const TASKS: usize, const CORES: usize>(
    renderer: &mut UiRenderer<TASKS, CORES>,
) {
    if !renderer.take_profile_names_request() {
        return;
    }

    // Renderer is exclusively borrowed for this refresh; no frame can expose
    // partially refreshed names between awaited loads.
    for idx in 0..NUM_PROFILES {
        let mut cache = get_cached_app_cache();
        cache.active_profiles = supren_core::settings::Profile::const_default();
        load_instance_into_cache(PROFILES_ENTITY_GROUP, idx, &mut cache).await;
        if let Some(EntityValue::Bytes(bytes)) = dispatch_get(PROFILE_NAME_SETTING_ID, &cache) {
            renderer.update_profile_name(idx, bytes);
        } else {
            renderer.update_profile_name(idx, &[]);
        }
    }
}

/// Sends the ELRS menu's next request. Nothing while armed: the send path
/// would hold it until disarm, then apply a stale edit.
fn send_elrs_request<const TASKS: usize, const CORES: usize>(
    renderer: &mut UiRenderer<TASKS, CORES>,
    now_ms: u64,
) {
    renderer.update_elrs_link(link_state());
    let Some(session) = menu_session() else {
        return;
    };
    if let Some(frame) = renderer.elrs_request(now_ms)
        && MENU_REQUESTS
            .try_send(MenuRequest { frame, session })
            .is_ok()
    {
        renderer.elrs_accepted(now_ms, frame);
    }
}

/// Display task. The SPI bus, the cs/dc/reset GPIO lines, and the backlight PWM
/// are constructed in the board's `init_and_spawn` (which picks the physical
/// pins at runtime from the stored hardware settings) and handed in already
/// type-erased, so this task is not generic over the pin set. The backlight
/// brightness is driven from the `backlight` global setting on cache changes.
#[allow(clippy::manual_async_fn)]
pub fn display_task(
    handle: &'static TaskHandle,
    disp: PioDisplay,
    backlight: Pwm<'static>,
) -> impl Future<Output = ()> + Send {
    display_task_impl(handle, disp, backlight)
}

async fn display_task_impl(
    handle: &'static TaskHandle,
    mut disp: PioDisplay,
    mut backlight: Pwm<'static>,
) {
    let mut delay = embassy_time::Delay;
    disp.init_display(&mut delay).await;
    // SAFETY: wrapper return type proves complete future is Send. Stack
    // reserves remain unchanged pending call-chain/high-water validation.
    unsafe { embassy_executor::raw::release_boot_pin().await };

    // SAFETY: these statics are exclusively owned by this task — it's the
    // only place STRIP_BUF_A/STRIP_BUF_B are named, and the task never yields
    // while holding a reference over either across an await that could
    // re-enter here (it's a single, non-reentrant embassy task; the buffers
    // are ping-ponged, never aliased).
    let strip_buf_a: &'static mut AboutStrip =
        unsafe { &mut *core::ptr::addr_of_mut!(STRIP_BUF_A) };
    let strip_buf_b: &'static mut AboutStrip =
        unsafe { &mut *core::ptr::addr_of_mut!(STRIP_BUF_B) };

    // SAFETY: only named here; ownership moves into the renderer.
    let mut renderer = UiRenderer::<TOTAL_TASKS, TOTAL_CORES>::new(
        unsafe { &mut *core::ptr::addr_of_mut!(GLYPH_CACHE) },
        unsafe { &mut *core::ptr::addr_of_mut!(ELRS_MENU) },
        // Writing `Empty` stores only its tag; no payload passes the stack.
        unsafe { (*core::ptr::addr_of_mut!(SCREEN_SESSION)).write(ScreenSession::Empty) },
    );

    let mut last_cpu_stats: supren_core::cpu_stats::CpuStats<TOTAL_TASKS, TOTAL_CORES> =
        supren_core::cpu_stats::CpuStats::new();

    renderer.set_descriptor_table(all_setting_descriptors());

    // Game-data (options, scores, saves) live under their own flash keys
    // outside the settings registry. Loaded lazily on the first event-loop
    // pass below; the callback feeds each PendingGameData directly into the
    // renderer without a large intermediate stack allocation.
    let mut game_data_loaded = false;

    let mut last_cache_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
    let snapshot = get_cached_app_cache();
    let mut settings = snapshot.global_settings;
    backlight.set_config(&backlight_config(settings.backlight));
    let mut applied_backlight = settings.backlight;
    apply_cache_snapshot(&mut renderer, &snapshot);
    let initial_rate_millihz = u32::from(settings.target_fps.max(1)) * 1_000;
    let mut cadence = FrameCadence::new(initial_rate_millihz);
    let mut frame_interval = embassy_time::Duration::from_micros(cadence.next_interval_us());
    let mut next_deadline = embassy_time::Instant::now() + frame_interval;

    let mut input_received = false;
    let mut stick_history_cursor = 0u32;

    // Rough tick-vs-render CPU split, logged in five-second windows — a
    // coarse diagnostic to
    // find out whether the game-logic tick (`renderer.update`,
    // dominated by `GamesHost::tick` while a game is active) or the
    // actual pixel-pushing render (`renderer.render`) is the bigger
    // per-frame cost, instead of guessing from static analysis alone.
    // Remove once no longer needed — not meant to be permanent.
    let mut tick_us_accum: u64 = 0;
    let mut render_us_accum: u64 = 0;
    let mut strip_cpu_us_accum: u64 = 0;
    let mut tick_render_sample_count: u32 = 0;
    let mut tick_render_window_t0 = embassy_time::Instant::now();
    let mut drone_run_active = false;
    // A new run starts only after the previous bench page has ended.
    let mut drone_run_armed = true;
    let mut drone_run_t0 = embassy_time::Instant::now();
    let mut drone_run_frames = 0u32;
    let mut drone_triangles_total = 0u64;
    let mut drone_triangles_min = u32::MAX;
    let mut drone_triangles_max = 0u32;
    let mut drone_prepare_total = 0u64;
    let mut drone_prepare_min = u64::MAX;
    let mut drone_prepare_max = 0u64;
    let mut drone_raster_total = 0u64;
    let mut drone_raster_min = u64::MAX;
    let mut drone_raster_max = 0u64;
    let mut drone_cpu_total = 0u64;
    let mut drone_cpu_min = u64::MAX;
    let mut drone_cpu_max = 0u64;
    let mut drone_dropped_total = 0u64;
    let mut drone_run_seq = 0u32;

    event_task!(handle = handle, {
        if let Some(target) = CALIBRATION_REQUEST.try_take() {
            match target {
                CalibrationTarget::Buttons => renderer.start_button_calibration(),
                CalibrationTarget::Sticks => renderer.start_stick_calibration(),
            }
            input_received = true;
        }
        if let Some(game) = GAME_REQUEST.try_take() {
            renderer.start_game(game);
            input_received = true;
        }

        // Wait for the next frame deadline, applying button/raw-IO input to
        // the menu system as soon as it arrives. Only the render itself is
        // gated to `next_deadline` — input is never delayed by the frame
        // rate, and arriving input doesn't trigger an out-of-cadence render.
        loop {
            match embassy_futures::select::select4(
                embassy_time::Timer::at(next_deadline),
                UI_CONTROLS.wait(),
                RAW_IO.receive(),
                MODULE_FRAMES.receive(),
            )
            .await
            {
                embassy_futures::select::Either4::First(()) => break,
                embassy_futures::select::Either4::Second(ui_controls) => {
                    // Only flag a render if the input actually changed something
                    // — a held button bound to nothing on this page is a no-op
                    // and shouldn't drive per-frame redraws.
                    input_received |= renderer.handle_input(ui_controls);
                }
                embassy_futures::select::Either4::Third(raw) => {
                    // Raw IO only feeds the always-rendered pages (startup, main
                    // menu, calibration), which redraw on their own cadence, so
                    // it never needs to force a render here.
                    renderer.feed_raw_io(raw, embassy_time::Instant::now().as_millis());
                }
                embassy_futures::select::Either4::Fourth(frame) => {
                    // Answer right away: the parameter tree loads one
                    // request per reply, not one per display frame.
                    let now = embassy_time::Instant::now().as_millis();
                    let link = link_state();
                    renderer.update_elrs_link(link);
                    if frame.session == link.session && link.ready {
                        renderer.elrs_frame(frame.as_bytes(), now);
                    }
                    send_elrs_request(&mut renderer, now);
                }
            }
        }
        renderer.update_elrs_link(link_state());
        send_elrs_request(&mut renderer, embassy_time::Instant::now().as_millis());

        if renderer.is_stick_inputs_page() {
            drain_stick_history(&mut stick_history_cursor, |sequence, axes| {
                renderer.push_stick_sample(sequence, axes)
            });
        }
        let stick_values_updated = if let Some(stick_values) = STICK_VALUES.try_take() {
            renderer.update_stick_values(
                stick_values.values,
                stick_values.normalized,
                embassy_time::Instant::now().as_millis(),
            )
        } else {
            false
        };
        let hid_outputs_updated = renderer.update_hid_outputs(hid_axes(), hid_buttons());
        renderer.update_switches(crate::tasks::crsf::switches());
        let track_time_updated = renderer.update_track_time(
            TRACK_FRAMES.load(core::sync::atomic::Ordering::Relaxed) / 44_100,
            TRACK_LENGTH_S.load(core::sync::atomic::Ordering::Relaxed),
        );
        let battery_updated =
            renderer.update_battery_mv(supren_core::telemetry::SYSTEM_TELEMETRY.battery_mv());

        let cpu_stats_updated = if let Some(fresh) = CPU_STATE.try_take() {
            supren_core::telemetry::SYSTEM_TELEMETRY.set_cpu_load(
                fresh.executor_stats[0].total_cpu_percent,
                fresh.executor_stats[1].total_cpu_percent,
            );
            supren_core::telemetry::SYSTEM_TELEMETRY.set_scheduler_overhead(
                fresh.executor_stats[0].scheduler_overhead_percent,
                fresh.executor_stats[1].scheduler_overhead_percent,
            );
            // Cloning here (instead of converting `fresh` first, then moving
            // the original into the lock) looks like a redundant copy, but
            // isn't free to remove: moving a *named* local across an
            // `.await` gave it a wider live range in this function's async
            // state than the tightly-scoped temporary `.clone()` produces,
            // which measurably grew display_task_impl's already-over-budget
            // stack frame (~14.3KB -> ~19.1KB, see docs/stack-budget.md) to
            // save a sub-1KB/sec struct copy at ~1Hz. Tried and reverted.
            *crate::cpu_telem::LAST_CPU_SNAPSHOT.lock().await = Some(fresh.clone());
            last_cpu_stats = runtime_cpu_stats_to_core(&fresh);
            true
        } else {
            false
        };

        let tick_t0 = embassy_time::Instant::now();
        renderer.update(
            settings.startup_time_ms as u64,
            embassy_time::Instant::now().as_millis(),
        );
        while let Some(event) = renderer.take_game_audio_event() {
            if matches!(
                event,
                supren_games::GameAudioEvent::Mario(_) | supren_games::GameAudioEvent::NesStream
            ) {
                // Packed RAM writes and playback calls must retain source order.
                GAME_AUDIO_EVENTS.send(event).await;
                continue;
            }
            if GAME_AUDIO_EVENTS.try_send(event).is_err() {
                // SFX voice is replacement-only. Dropping a burst beyond this
                // bounded queue keeps UI simulation non-blocking.
                break;
            }
        }
        tick_us_accum += tick_t0.elapsed().as_micros();
        // Checkmate AI search limits each update chunk to 1 ms. Keep display
        // non-ready briefly so other tasks run.
        embassy_time::Timer::after_micros(5).await;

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

        refresh_list(&mut renderer).await;

        if let Some(command) = renderer.take_pending_playback_command() {
            PLAYBACK_CONTROL.signal(command);
        }

        if let Some(now_playing) = NOW_PLAYING.try_take() {
            renderer.update_now_playing(now_playing);
        }

        refresh_profile_names(&mut renderer).await;

        if !game_data_loaded {
            game_data_loaded = true;
            crate::tasks::storage::load_game_data_into(|key, bytes| {
                renderer.apply_game_data_bytes(key, bytes);
            })
            .await;
        }

        while let Some(data) = renderer.take_next_pending_game_data() {
            if let Err(error) = crate::tasks::storage::write_pending_game_data(&data) {
                defmt::warn!("game data save failed: {:?}", defmt::Debug2Format(&error));
            }
        }

        if let Some(result) = renderer.take_calib_result() {
            let ui = result.ui;
            let enc = result.encoder;
            let trims = result.trims;
            let two_pos_count = result.two_pos_count;
            let three_pos_count = result.three_pos_count;
            let two_pos = result.two_pos;
            let three_pos = result.three_pos;
            match update_and_queue_hardware_settings(|s| {
                if result.updates_controls() {
                    s.io_config.ui = ui;
                    s.io_config.encoder = enc;
                    s.io_config.trims = trims;
                    s.io_config.two_pos_count = two_pos_count;
                    s.io_config.three_pos_count = three_pos_count;
                    s.io_config.switches.two_pos = two_pos;
                    s.io_config.switches.three_pos = three_pos;
                }
                if result.updates_sticks() {
                    s.sticks = result.sticks;
                }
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
            let snapshot = get_cached_app_cache();
            settings = snapshot.global_settings;
            apply_cache_snapshot(&mut renderer, &snapshot);
        }
        // An emulator menu's unsaved levels apply live.
        let level_override = renderer.level_override();
        let live_backlight = level_override.map_or(settings.backlight, |l| l.backlight);
        if live_backlight != applied_backlight {
            backlight.set_config(&backlight_config(live_backlight));
            applied_backlight = live_backlight;
        }
        VOLUME_OVERRIDE.store(
            level_override.map_or(NO_VOLUME_OVERRIDE, |l| u16::from(l.volume)),
            Ordering::Relaxed,
        );

        let effective_rate_millihz = renderer
            .preferred_game_frame_rate_millihz()
            .unwrap_or(u32::from(settings.target_fps.max(1)) * 1_000)
            .max(1);
        let cadence_reanchored = if cadence.rate_millihz() != effective_rate_millihz {
            cadence.set_rate_millihz(effective_rate_millihz);
            frame_interval = embassy_time::Duration::from_micros(cadence.next_interval_us());
            next_deadline = embassy_time::Instant::now() + frame_interval;
            true
        } else {
            false
        };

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
            || stick_values_updated
            || hid_outputs_updated
            || track_time_updated
            || battery_updated
            || blink_dirty
            || strip_bench
        {
            let dirty_regions = if strip_bench {
                [Some((0i32, DISPLAY_HEIGHT)), None, None]
            } else {
                renderer.strip_dirty_regions()
            };

            let frame_t0 = embassy_time::Instant::now();
            renderer.prepare_strip_frame();
            let mut cpu_render_us: u64 = frame_t0.elapsed().as_micros();
            // A region's final strip stays pending until the next region's
            // window opens, so the frame's very last send can overlap work.
            // Stored as (buffer is A, bytes), not a reference, so the
            // buffers can be borrowed mutably again in the next region.
            let mut pending_last: Option<(bool, usize)> = None;
            for region in dirty_regions.into_iter().flatten() {
                let window_y0 = region.0.clamp(0, DISPLAY_HEIGHT);
                let window_y1 = region.1.clamp(window_y0, DISPLAY_HEIGHT);
                if window_y0 == window_y1 {
                    continue;
                }
                if let Some((is_a, bytes)) = pending_last.take() {
                    let buf: &AboutStrip = if is_a { &*strip_buf_a } else { &*strip_buf_b };
                    disp.send_pixels(&buf.as_bytes()[..bytes]).await;
                }
                // Large windows taper their last strips so each send hides under
                // the next, shorter render and the final send (which nothing
                // overlaps) is only a few rows.
                let taper = window_y1 - window_y0 >= 96;
                disp.begin_window(
                    0,
                    window_y0 as u16,
                    DISPLAY_WIDTH as u16,
                    (window_y1 - window_y0) as u16,
                );
                // Ping-ponged strip buffers within this disjoint damage band.
                let mut cur_is_a = true;
                let mut prev_sent: Option<usize> = None;
                let mut strip_y0 = window_y0;
                while strip_y0 < window_y1 {
                    let strip_height = strip_height(window_y1 - strip_y0, taper);
                    let strip_bytes = DISPLAY_WIDTH as usize * strip_height as usize / 2 * 3;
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
                    strip_y0 += strip_height;
                }
                // The last rendered strip is in the buffer just toggled away from.
                pending_last = prev_sent.map(|bytes| (!cur_is_a, bytes));
            }
            // Next frame's background animation runs while the final strip
            // streams out, instead of before the next frame's first strip.
            let last_buf: Option<&AboutStrip> =
                pending_last.map(|(is_a, _)| if is_a { &*strip_buf_a } else { &*strip_buf_b });
            embassy_futures::join::join(
                async {
                    if let (Some(buf), Some((_, bytes))) = (last_buf, pending_last) {
                        disp.send_pixels(&buf.as_bytes()[..bytes]).await;
                    }
                },
                async {
                    let advance_t0 = embassy_time::Instant::now();
                    renderer.advance_background();
                    cpu_render_us += advance_t0.elapsed().as_micros();
                },
            )
            .await;

            let frame_us = frame_t0.elapsed().as_micros();
            #[cfg(feature = "nes-diagnostics")]
            {
                let late_us = embassy_time::Instant::now()
                    .saturating_duration_since(next_deadline + frame_interval)
                    .as_micros();
                supren_games::nes::diag::display_frame(
                    frame_us as u32,
                    cpu_render_us as u32,
                    late_us.min(u64::from(u32::MAX)) as u32,
                );
            }
            render_us_accum += frame_us;
            strip_cpu_us_accum += cpu_render_us;
            renderer.mark_strip_rendered();
            supren_core::telemetry::SYSTEM_TELEMETRY.count_frame();

            // Drone City reports stats only while its 48 s orbit bench runs.
            let drone_stats = renderer.drone_frame_stats();
            if drone_stats.is_none() {
                drone_run_armed = true;
            }
            if let Some(t) = drone_stats.filter(|_| drone_run_active || drone_run_armed) {
                if !drone_run_active {
                    drone_run_active = true;
                    drone_run_armed = false;
                    drone_run_t0 = embassy_time::Instant::now();
                    drone_run_seq = drone_run_seq.wrapping_add(1);
                    defmt::info!(
                        "========== DRONE_BENCH_BEGIN run={} duration_s=48 ==========",
                        drone_run_seq
                    );
                }
                drone_run_frames += 1;
                let cpu_us = t.prepare_us + t.raster_us;
                drone_triangles_total += u64::from(t.triangles);
                drone_triangles_min = drone_triangles_min.min(t.triangles);
                drone_triangles_max = drone_triangles_max.max(t.triangles);
                drone_prepare_total += t.prepare_us;
                drone_prepare_min = drone_prepare_min.min(t.prepare_us);
                drone_prepare_max = drone_prepare_max.max(t.prepare_us);
                drone_raster_total += t.raster_us;
                drone_raster_min = drone_raster_min.min(t.raster_us);
                drone_raster_max = drone_raster_max.max(t.raster_us);
                drone_cpu_total += cpu_us;
                drone_cpu_min = drone_cpu_min.min(cpu_us);
                drone_cpu_max = drone_cpu_max.max(cpu_us);
                drone_dropped_total += u64::from(t.dropped);
            }
            // Run closes at 48 s, or when the bench page ends. The game times
            // its bench in frames, so it can leave a frame before this wall
            // clock reaches 48 s; anything shorter than 47 s was aborted.
            let drone_elapsed = drone_run_t0.elapsed();
            if drone_run_active
                && (drone_stats.is_none() || drone_elapsed >= embassy_time::Duration::from_secs(48))
            {
                if drone_elapsed < embassy_time::Duration::from_secs(47) {
                    defmt::info!(
                        "========== DRONE_BENCH_ABORT run={} elapsed_ms={} ==========",
                        drone_run_seq,
                        drone_elapsed.as_millis()
                    );
                } else {
                    let samples = u64::from(drone_run_frames);
                    let elapsed_us = drone_run_t0.elapsed().as_micros();
                    defmt::info!(
                        "========== DRONE_BENCH_END run={} elapsed_s={} frames={} fps={} triangles_min_avg_max={}_{}_{} prep_us_min_avg_max={}_{}_{} raster_us_min_avg_max={}_{}_{} cpu_us_min_avg_max={}_{}_{} dropped={} ==========",
                        drone_run_seq,
                        elapsed_us / 1_000_000,
                        drone_run_frames,
                        (1_000_000u64 * samples)
                            .checked_div(elapsed_us)
                            .unwrap_or(0),
                        drone_triangles_min,
                        drone_triangles_total / samples,
                        drone_triangles_max,
                        drone_prepare_min,
                        drone_prepare_total / samples,
                        drone_prepare_max,
                        drone_raster_min,
                        drone_raster_total / samples,
                        drone_raster_max,
                        drone_cpu_min,
                        drone_cpu_total / samples,
                        drone_cpu_max,
                        drone_dropped_total,
                    );
                }
                drone_run_active = false;
                drone_run_frames = 0;
                drone_triangles_total = 0;
                drone_triangles_min = u32::MAX;
                drone_triangles_max = 0;
                drone_prepare_total = 0;
                drone_prepare_min = u64::MAX;
                drone_prepare_max = 0;
                drone_raster_total = 0;
                drone_raster_min = u64::MAX;
                drone_raster_max = 0;
                drone_cpu_total = 0;
                drone_cpu_min = u64::MAX;
                drone_cpu_max = 0;
                drone_dropped_total = 0;
            }
            tick_render_sample_count += 1;
            if tick_render_window_t0.elapsed() >= embassy_time::Duration::from_secs(5) {
                let samples = u64::from(tick_render_sample_count.max(1));
                defmt::info!(
                    "PERF display frames={} fps={} tick_avg_us={} frame_avg_us={} cpu_avg_us={} spi_avg_us={}",
                    tick_render_sample_count,
                    // Wall clock includes scheduling and time outside render.
                    (1_000_000u64 * tick_render_sample_count as u64)
                        .checked_div(tick_render_window_t0.elapsed().as_micros())
                        .unwrap_or(0),
                    tick_us_accum / samples,
                    render_us_accum / samples,
                    strip_cpu_us_accum / samples,
                    render_us_accum.saturating_sub(strip_cpu_us_accum) / samples,
                );
                if let Some(t) = renderer.balmung_draw_timings() {
                    defmt::info!(
                        "PERF balmung clear_us={} map_us={} entities_us={} hud_us={}",
                        t.tile_clear_us,
                        t.map_blit_us,
                        t.entities_us,
                        t.hud_us,
                    );
                }
                tick_render_window_t0 = embassy_time::Instant::now();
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
        if !cadence_reanchored {
            frame_interval = embassy_time::Duration::from_micros(cadence.next_interval_us());
            next_deadline = advance_deadline(next_deadline, frame_interval);
        }
        input_received = false;

        // Keep an overdue frame from immediately re-entering this loop and
        // monopolizing the executor after a long update or render.
        embassy_time::Timer::after_micros(5).await;
    });
}

fn runtime_cpu_stats_to_core<const TASKS: usize, const CORES: usize>(
    stats: &task_runtime::cpu_monitor::CpuStats<TASKS, CORES>,
) -> supren_core::cpu_stats::CpuStats<TASKS, CORES> {
    let audio_health = crate::tasks::audio::audio_health_stats();
    supren_core::cpu_stats::CpuStats {
        task_stats: core::array::from_fn(|i| {
            let task = stats.task_stats[i];
            supren_core::cpu_stats::TaskCpuStats {
                core: task.core,
                name: task.name,
                cpu_percent: task.cpu_percent,
                run_count: task.run_count,
                avg_runtime_ticks: task.avg_runtime_ticks,
                max_runtime_ticks: task.max_runtime_ticks,
                min_runtime_ticks: task.min_runtime_ticks,
                missed_deadlines: task.missed_deadlines,
                max_lateness_ticks: task.max_lateness_ticks,
                max_poll_ticks: task.max_poll_ticks,
                migrations: task.migrations,
            }
        }),
        executor_stats: core::array::from_fn(|i| {
            let executor = stats.executor_stats[i];
            supren_core::cpu_stats::ExecutorTotalStats {
                core: executor.core,
                total_cpu_percent: executor.total_cpu_percent,
                task_ticks: executor.task_ticks,
                non_task_ticks: executor.non_task_ticks,
                scheduler_overhead_ticks: executor.scheduler_overhead_ticks,
                scheduler_overhead_percent: executor.scheduler_overhead_percent,
                migrations_in: executor.migrations_in,
                tasks_stolen: executor.tasks_stolen,
            }
        }),
        audio_underruns: audio_health.underruns,
        dma_delayed_stops: audio_health.delayed_stops,
        adc_dma_overruns: crate::tasks::adc::adc_dma_overruns(),
        adc_stale_blocks: crate::tasks::adc::adc_stale_blocks(),
        adc_handoff_drops: crate::tasks::adc::adc_handoff_drops(),
    }
}
