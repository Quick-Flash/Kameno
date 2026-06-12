/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_rp::spi;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

use crate::boards::{
    THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT, all_setting_descriptors,
    dispatch_apply_setting, dispatch_get, get_cached_active_profiles, get_cached_global_settings,
    get_cached_hardware_settings, load_instance_into_cache, update_and_queue_hardware_settings,
};
use crate::tasks::mcp23017::{RAW_IO, UI_CONTROLS};
use crate::tasks::storage::{CACHE_UPDATE_COUNT, get_cached_app_cache};
use crate::{CPU_STATE, TOTAL_CORES, TOTAL_TASKS};
use core::sync::atomic::Ordering;
use embassy_rp::gpio::{Level, Output};
use embassy_rp::spi::Config as SpiConfig;
use embassy_rp::spi::Spi;
use embassy_time::Delay;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_hal_bus::spi::ExclusiveDevice;
use lcd_async::Builder;
use lcd_async::interface::SpiInterface;
use lcd_async::models::ST7789;
use lcd_async::options::{ColorInversion, Orientation, Rotation};
use lcd_async::raw_framebuf::RawFrameBuf;
use supren_core::settings::{NUM_PROFILES, PROFILE_NAME_SETTING_ID, PROFILES_ENTITY_GROUP};
use supren_core::ui::display::{
    DISPLAY_HEIGHT, DISPLAY_WIDTH, DisplayData, supren_canvas_color, supren_style,
};
use supren_core::ui::renderer::UiRenderer;
use supren_protocol::entity::EntityValue;
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::event_task;
use task_runtime::macros::{advance_deadline, looprate_to_interval_us};
use task_runtime::task_handle::TaskHandle;

use crate::tasks::main_loop::DISPLAY_CHANNEL;

pub type DisplayChannel = Channel<
    CriticalSectionRawMutex,
    DisplayData<TWO_POS_SWITCH_MAX_COUNT, THREE_POS_SWITCH_MAX_COUNT>,
    2,
>;

// Two full-frame Rgb565 framebuffers, owned exclusively by the display task
// and ping-ponged: one streams to the panel over SPI while the other is
// rendered into, so the (CPU-bound) render and the (DMA-bound) transmit
// overlap instead of running back to back — see the main loop.
const FRAMEBUF_SIZE: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2;
static mut FRAMEBUF_A: [u8; FRAMEBUF_SIZE] = [0u8; FRAMEBUF_SIZE];
static mut FRAMEBUF_B: [u8; FRAMEBUF_SIZE] = [0u8; FRAMEBUF_SIZE];

#[macro_export]
macro_rules! define_display_task {
    (
        spi   = $spi:ty,
        sck   = $sck:ty,
        mosi  = $mosi:ty,
        dma   = $dma:ty,
        cs    = $cs:ty,
        dc    = $dc:ty,
        reset = $reset:ty
    ) => {
        #[embassy_executor::task]
        pub async fn display_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            spi: embassy_rp::Peri<'static, $spi>,
            sck: embassy_rp::Peri<'static, $sck>,
            mosi: embassy_rp::Peri<'static, $mosi>,
            dma: embassy_rp::Peri<'static, $dma>,
            _irq: $crate::Irqs,
            cs_pin: embassy_rp::Peri<'static, $cs>,
            dc_pin: embassy_rp::Peri<'static, $dc>,
            reset_pin: embassy_rp::Peri<'static, $reset>,
        ) {
            $crate::tasks::display::display_task_impl::<$spi, $sck, $mosi, $dma, $cs, $dc, $reset>(
                handle, spi, sck, mosi, dma, _irq, cs_pin, dc_pin, reset_pin,
            )
            .await;
        }
    };
}

// #[allow(clippy::too_many_arguments)]
pub async fn display_task_impl<SPI, SCK, MOSI, DMA, CsPin, DcPin, ResetPin>(
    handle: &'static TaskHandle,
    spi: embassy_rp::Peri<'static, SPI>,
    sck: embassy_rp::Peri<'static, SCK>,
    mosi: embassy_rp::Peri<'static, MOSI>,
    dma: embassy_rp::Peri<'static, DMA>,
    _irq: crate::Irqs,
    cs_pin: embassy_rp::Peri<'static, CsPin>,
    dc_pin: embassy_rp::Peri<'static, DcPin>,
    reset_pin: embassy_rp::Peri<'static, ResetPin>,
) where
    SPI: embassy_rp::spi::Instance,
    SCK: embassy_rp::spi::ClkPin<SPI>,
    MOSI: embassy_rp::spi::MosiPin<SPI>,
    DMA: embassy_rp::dma::ChannelInstance,
    CsPin: embassy_rp::gpio::Pin,
    DcPin: embassy_rp::gpio::Pin,
    ResetPin: embassy_rp::gpio::Pin,
    crate::Irqs: embassy_rp::interrupt::typelevel::Binding<
            <DMA as embassy_rp::dma::ChannelInstance>::Interrupt,
            embassy_rp::dma::InterruptHandler<DMA>,
        >,
{
    let mut delay = Delay;

    let mut spi_config = SpiConfig::default();
    spi_config.frequency = 80_000_000;
    spi_config.phase = spi::Phase::CaptureOnFirstTransition;
    spi_config.polarity = spi::Polarity::IdleLow;

    let cs = Output::new(cs_pin, Level::High);
    let dc = Output::new(dc_pin, Level::High);
    let reset = Output::new(reset_pin, Level::High);

    let spi = Spi::new_txonly(spi, sck, mosi, dma, _irq, spi_config);
    let spi_dev = ExclusiveDevice::new(spi, cs, delay.clone()).expect("SPI device creation failed");
    let di = SpiInterface::new(spi_dev, dc);

    let mut disp = Builder::new(ST7789, di)
        .reset_pin(reset)
        .display_size(DISPLAY_WIDTH as u16, DISPLAY_HEIGHT as u16)
        .orientation(Orientation::new().rotate(Rotation::Deg180))
        .invert_colors(ColorInversion::Inverted)
        .init(&mut delay)
        .await
        .expect("display init failed");

    // SAFETY: these statics are exclusively owned by this task — it's the
    // only place FRAMEBUF_A/FRAMEBUF_B are named, and the task never yields
    // while holding a `RawFrameBuf` over either across an await that could
    // re-enter here (it's a single, non-reentrant embassy task; the buffers
    // are ping-ponged, never aliased).
    let framebuf_a: &'static mut [u8; FRAMEBUF_SIZE] =
        unsafe { &mut *core::ptr::addr_of_mut!(FRAMEBUF_A) };
    let framebuf_b: &'static mut [u8; FRAMEBUF_SIZE] =
        unsafe { &mut *core::ptr::addr_of_mut!(FRAMEBUF_B) };

    let style = supren_style();
    let canvas_color = supren_canvas_color();

    let mut renderer = UiRenderer::<
        TOTAL_TASKS,
        TOTAL_CORES,
        TWO_POS_SWITCH_MAX_COUNT,
        THREE_POS_SWITCH_MAX_COUNT,
    >::new();

    let main_loop_receiver = DISPLAY_CHANNEL.receiver();
    let mut data = main_loop_receiver.receive().await;
    let mut last_cpu_stats: CpuStats<TOTAL_TASKS, TOTAL_CORES> = CpuStats::new();

    renderer.set_descriptor_table(all_setting_descriptors());

    let mut last_cache_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
    let mut settings = get_cached_global_settings();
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
                    renderer.handle_input(ui_controls);
                    input_received = true;
                }
                embassy_futures::select::Either3::Third(raw) => {
                    renderer.feed_raw_io(raw);
                    input_received = true;
                }
            }
        }

        if let Ok(new_data) = main_loop_receiver.try_receive() {
            data = new_data;
        }

        let cpu_stats_updated = if let Some(fresh) = CPU_STATE.try_take() {
            last_cpu_stats = fresh;
            true
        } else {
            false
        };

        renderer.update(settings.startup_time_ms as u64);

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
        if renderer.should_render(back_is_a) || input_received || cache_changed {
            let (front_bytes, back_storage): (&[u8], &mut [u8]) = if back_is_a {
                (&framebuf_b[..], &mut framebuf_a[..])
            } else {
                (&framebuf_a[..], &mut framebuf_b[..])
            };

            let (tx_result, new_dirty_rows): (Result<(), _>, Option<(i32, i32)>) =
                embassy_futures::join::join(
                    async {
                        let Some((y0, y1)) = pending_dirty_rows else {
                            return Ok(());
                        };
                        let y0 = y0.clamp(0, DISPLAY_HEIGHT) as u16;
                        let y1 = y1.clamp(0, DISPLAY_HEIGHT) as u16;
                        let height = y1.saturating_sub(y0);
                        if height == 0 {
                            return Ok(());
                        }
                        let stride = DISPLAY_WIDTH as usize * 2;
                        let bytes = &front_bytes[y0 as usize * stride..y1 as usize * stride];
                        disp.show_raw_data(0, y0, DISPLAY_WIDTH as u16, height, bytes)
                            .await
                    },
                    async {
                        let mut back_fbuf = RawFrameBuf::<Rgb565, _>::new(
                            back_storage,
                            DISPLAY_WIDTH as usize,
                            DISPLAY_HEIGHT as usize,
                        );
                        renderer.render(
                            &mut back_fbuf,
                            back_is_a,
                            &data,
                            &last_cpu_stats,
                            cpu_stats_updated,
                            &style,
                            canvas_color,
                            settings.animation_time_ms,
                        )
                    },
                )
                .await;

            tx_result.unwrap();
            pending_dirty_rows = new_dirty_rows;
            back_is_a = !back_is_a;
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
                    .await
                    .unwrap();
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
