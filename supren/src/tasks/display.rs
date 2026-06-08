/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_rp::spi;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

use crate::boards::{
    THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT, get_cached_global_settings,
    update_and_queue_hardware_settings,
};
use crate::tasks::mcp23017::{RAW_IO, UI_CONTROLS};
use crate::tasks::storage::CACHE_UPDATE_COUNT;
use crate::{CPU_STATE, TOTAL_CORES, TOTAL_TASKS};
use core::sync::atomic::Ordering;
use embassy_rp::gpio::{Level, Output};
use embassy_rp::spi::Config as SpiConfig;
use embassy_rp::spi::Spi;
use embassy_time::Delay;
use embassy_time::Instant;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_hal_bus::spi::ExclusiveDevice;
use lcd_async::Builder;
use lcd_async::interface::SpiInterface;
use lcd_async::models::ST7789;
use lcd_async::options::{ColorInversion, Orientation, Rotation};
use lcd_async::raw_framebuf::RawFrameBuf;
use matrix_gui::prelude::*;
use supren_core::io::ButtonAction;
use supren_core::ui::calibration::CalibrationWizard;
use supren_core::ui::display::{
    CALIBRATION_BODY, DISPLAY_HEIGHT, DISPLAY_WIDTH, DisplayData, MAIN_MENU_COUNTER,
    MAIN_MENU_STATUS, MAIN_MENU_VALUES, MENU_OVERLAY, REGIONID_COUNT, RegionId, render_about,
    render_calibration, render_main_menu, render_settings, render_startup, supren_canvas_color,
    supren_style,
};
use supren_core::ui::menu::{MenuState, MenuSystem, handle_ui_controls};
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::macros::looprate_to_interval_us;
use task_runtime::task_handle::TaskHandle;

use crate::tasks::main_loop::DISPLAY_CHANNEL;

pub type DisplayChannel = Channel<
    CriticalSectionRawMutex,
    DisplayData<TWO_POS_SWITCH_MAX_COUNT, THREE_POS_SWITCH_MAX_COUNT>,
    2,
>;

/// Grows `dirty` to also cover the Y-extent of `region`, so the SPI blit at
/// the end of the frame can cover every region that was force-redrawn with a
/// single contiguous band.
fn extend_dirty_rows(dirty: &mut Option<(i32, i32)>, region: &Region<RegionId>) {
    let rect = region.rectangle();
    let y0 = rect.top_left.y;
    let y1 = y0 + rect.size.height as i32;
    *dirty = Some(match *dirty {
        Some((lo, hi)) => (lo.min(y0), hi.max(y1)),
        None => (y0, y1),
    });
}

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

    // Configure SPI
    let mut spi_config = SpiConfig::default();
    spi_config.frequency = 80_000_000;
    spi_config.phase = spi::Phase::CaptureOnFirstTransition;
    spi_config.polarity = spi::Polarity::IdleLow;

    let cs = Output::new(cs_pin, Level::High);
    let dc = Output::new(dc_pin, Level::High);
    let reset = Output::new(reset_pin, Level::High);

    // Initialize the SPI peripheral
    let spi = Spi::new_txonly(spi, sck, mosi, dma, _irq, spi_config);

    let spi_dev = ExclusiveDevice::new(spi, cs, delay.clone()).expect("SPI device creation failed");
    let di = SpiInterface::new(spi_dev, dc);

    let mut disp = Builder::new(ST7789, di)
        .reset_pin(reset)
        .display_size(DISPLAY_WIDTH as u16, DISPLAY_HEIGHT as u16)
        .orientation(Orientation::new().rotate(Rotation::Deg180))
        // This panel's hardware reports luminance inverted relative to the
        // controller's "normal" mode — without this, dark colors in the
        // framebuffer render bright on-screen and vice versa (the cause of
        // "I made the theme darker but the panel still looks bright").
        .invert_colors(ColorInversion::Inverted)
        .init(&mut delay)
        .await
        .expect("display init failed");

    // SAFETY: these statics are exclusively owned by this task — it's the
    // only place FRAMEBUF_A/FRAMEBUF_B are named, and the task never yields
    // while holding a `RawFrameBuf` over either across an await that could
    // re-enter here (it's a single, non-reentrant embassy task; the buffers
    // are ping-ponged, never aliased — see the main loop).
    let framebuf_a: &'static mut [u8; FRAMEBUF_SIZE] =
        unsafe { &mut *core::ptr::addr_of_mut!(FRAMEBUF_A) };
    let framebuf_b: &'static mut [u8; FRAMEBUF_SIZE] =
        unsafe { &mut *core::ptr::addr_of_mut!(FRAMEBUF_B) };

    // matrix-gui scaffolding. Each framebuffer gets its own dirty-tracking
    // state, since the two buffers hold different historical frames — a
    // region marked "already rendered" in buffer A's tracker says nothing
    // about whether buffer B's copy of those pixels is current.
    let smartstates_a = RenderState::new_array::<REGIONID_COUNT>();
    let smartstates_b = RenderState::new_array::<REGIONID_COUNT>();
    let widget_states_a = WidgetStates::new(&smartstates_a);
    let widget_states_b = WidgetStates::new(&smartstates_b);
    let style = supren_style();
    let canvas_color = supren_canvas_color();

    // Initialize the menu UI state
    let mut menu_system = MenuSystem::new();

    let main_loop_receiver = DISPLAY_CHANNEL.receiver();
    let mut data = main_loop_receiver.receive().await;

    let startup_instant = Instant::now();
    let mut last_cpu_stats: CpuStats<TOTAL_TASKS, TOTAL_CORES> =
        CpuStats::<TOTAL_TASKS, TOTAL_CORES>::new();

    let mut last_cache_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
    let mut settings = get_cached_global_settings();
    let mut ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros(
        looprate_to_interval_us(settings.target_fps as u32),
    ));

    // Calibration wizard state (Some only while MenuState::Calibration is active)
    let mut calib_wizard: Option<CalibrationWizard> = None;

    // Per-buffer page/menu-overlay history: each buffer (0 = A, 1 = B) holds
    // a different historical frame, so each independently needs to know
    // whether its *own* content matches the page/overlay state we're about
    // to render — that's what decides "full repaint" vs. "just the regions
    // that change every frame" below (matrix-gui already skips widgets whose
    // content hasn't changed within a buffer; we just need to tell it *when*
    // something has, per buffer).
    let mut buffer_page_kind: [Option<core::mem::Discriminant<MenuState>>; 2] = [None, None];
    let mut buffer_menu_open: [bool; 2] = [false, false];

    // Ping-pong bookkeeping: `back_is_a` selects which buffer the *next*
    // frame renders into (the other buffer is "front" — the most recently
    // rendered frame, which we stream to the panel concurrently). Rendering
    // and transmitting overlap via `join`, so the SPI bus stays busy instead
    // of idling while the CPU draws — that's the whole point of pipelining.
    // `pending_dirty_rows` is the front buffer's dirty band from when *it*
    // was last rendered; `None` on the first iteration, since nothing has
    // been rendered yet and there's nothing to send.
    let mut back_is_a = true;
    let mut pending_dirty_rows: Option<(i32, i32)> = None;

    // MAIN_MENU_STATUS (target-fps + button state) only changes on settings
    // updates or input events — far rarer than every frame. Track the last
    // rendered value so it's only marked dirty when it actually changed,
    // same pattern as `cpu_stats_updated` below (and for the same reason:
    // both buffers' trackers need the update, since whichever buffer isn't
    // rendering next would otherwise carry stale status text forward).
    let mut last_status: Option<(u16, ButtonAction)> = None;

    // Main display loop
    loop {
        // Handle button input
        if let Some(ui_controls) = UI_CONTROLS.try_take() {
            handle_ui_controls(&mut menu_system, ui_controls);
        }

        if let Ok(new_data) = main_loop_receiver.try_receive() {
            data = new_data;
        }

        // Check for transition conditions
        menu_system.transition(settings.startup_time_ms as u64);

        // Calibration wizard lifecycle
        let is_calibration = matches!(menu_system.current_page, MenuState::Calibration);
        if is_calibration {
            if calib_wizard.is_none() {
                calib_wizard = Some(CalibrationWizard::new());
            }
        } else {
            calib_wizard = None;
        }

        // Feed raw IO into the wizard — drain all buffered transitions to preserve ordering.
        if let Some(ref mut w) = calib_wizard {
            while let Ok(raw) = RAW_IO.try_receive() {
                w.update(raw);
            }
        }

        // Save and exit when calibration completes
        if let Some(result) = calib_wizard.as_ref().and_then(|w| w.final_result()) {
            let ui = result.ui;
            let enc = result.encoder;
            match update_and_queue_hardware_settings(|s| {
                s.io_config.ui = ui;
                s.io_config.encoder = enc;
            })
            .await
            {
                Ok(()) => defmt::info!("calibration queued for flash"),
                Err(e) => defmt::warn!("calibration save failed: {:?}", defmt::Debug2Format(&e)),
            }
            calib_wizard = None;
            menu_system.goto_main();
        }

        // The cpu_monitor only posts a fresh `CpuStats` snapshot at its
        // report rate (~1 Hz) — far slower than this loop runs. Track
        // whether *this* frame actually got new data, so the (expensive,
        // nearly full-height) stats table only gets rebuilt and redrawn when
        // its source data changed, not on every single frame.
        let cpu_stats_updated = if let Some(fresh) = CPU_STATE.try_take() {
            last_cpu_stats = fresh;
            true
        } else {
            false
        };

        // Pick the buffer to render the *next* frame into ("back") and the
        // buffer holding the most recently rendered frame ("front" — the one
        // we stream out below). Swapped every iteration: see `back_is_a`.
        let (front_bytes, back_storage, back_widget_states): (&[u8], &mut [u8], &WidgetStates) =
            if back_is_a {
                (&framebuf_b[..], &mut framebuf_a[..], &widget_states_a)
            } else {
                (&framebuf_a[..], &mut framebuf_b[..], &widget_states_b)
            };
        let back_idx = usize::from(!back_is_a);

        // Transmit the front buffer's dirty band while rendering the next
        // frame into the back buffer — overlapping the (DMA-bound) transfer
        // with the (CPU-bound) render is what lets the SPI bus stay busy
        // instead of idling while the CPU draws, and the CPU stay busy
        // instead of blocking on the transfer.
        let (tx_result, new_dirty_rows): (Result<(), _>, Option<(i32, i32)>) =
            embassy_futures::join::join(
                async {
                    // `None` means the front buffer's last render didn't change
                    // anything visible (e.g. a static page with the menu closed)
                    // — nothing to send. The framebuffer is row-major, so a
                    // full-width vertical band is a contiguous byte range we can
                    // hand straight to the panel without repacking.
                    let Some((y0, y1)) = pending_dirty_rows else {
                        return Ok(());
                    };
                    let y0 = y0.clamp(0, DISPLAY_HEIGHT) as u16;
                    let y1 = y1.clamp(0, DISPLAY_HEIGHT) as u16;
                    let height = y1.saturating_sub(y0);
                    if height == 0 {
                        return Ok(());
                    }

                    // Rgb565 is 2 bytes/pixel — matches FRAMEBUF_SIZE's stride.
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

                    // Startup is a continuous animation drawn directly onto the
                    // framebuffer (it clears and redraws its own moving parts
                    // each frame, across most of the screen, so it's always a
                    // full-frame update); every other page is built from
                    // matrix-gui widgets sharing one `Ui`, which only repaints
                    // regions we mark dirty below (so the menu overlay draws on
                    // top of the page content within the same frame, and
                    // "CPU USAGE"-style static labels are painted once per
                    // buffer rather than every frame).
                    match menu_system.current_page {
                        MenuState::Startup { .. } => {
                            // render_startup only erases a thin strip around the
                            // moving quetzal image, not the whole frame —
                            // without a full clear each frame, old image
                            // positions ghost/stack on screen.
                            //
                            // Clear to the theme's *canvas* color, not
                            // `style.background_color` — widgets clear their
                            // own regions to the latter, so using the same
                            // color here would make every panel blend into
                            // the backdrop. `supren_canvas_color()` is paired
                            // with `supren_style()` so both stay in lockstep
                            // (and swap together) if this becomes a
                            // selectable theme.
                            back_fbuf.clear(canvas_color).unwrap();

                            render_startup(
                                &mut back_fbuf,
                                Instant::now().as_micros(),
                                startup_instant.as_micros(),
                                settings.animation_time_ms,
                            );

                            let page_kind = core::mem::discriminant(&menu_system.current_page);
                            buffer_page_kind[back_idx] = Some(page_kind);
                            buffer_menu_open[back_idx] = false;

                            Some((0, DISPLAY_HEIGHT))
                        }
                        current_page => {
                            let page_kind = core::mem::discriminant(&current_page);

                            // Each buffer holds a different historical frame, so
                            // "does this need a full repaint" has to be judged
                            // against *this buffer's* last contents — not a
                            // single shared previous-frame flag (a region marked
                            // "rendered" from a stale page in this buffer's
                            // tracker would otherwise get skipped, leaving wrong
                            // pixels behind for the new page).
                            let needs_full_repaint = buffer_page_kind[back_idx] != Some(page_kind)
                                || (buffer_menu_open[back_idx] && !menu_system.menu_open);

                            let mut dirty_rows = None;

                            if needs_full_repaint {
                                // Region layouts differ between pages (and the
                                // overlay can poke outside any single content
                                // region), so wipe this buffer and have every
                                // widget repaint from scratch rather than
                                // tracking exactly which of its pixels are stale.
                                back_fbuf.clear(canvas_color).unwrap();
                                back_widget_states.force_redraw_all();
                                dirty_rows = Some((0, DISPLAY_HEIGHT));
                            } else {
                                // Mark only the regions whose content changes
                                // every frame as dirty; static labels
                                // ("CPU USAGE", "CALIBRATE", "Settings", "About")
                                // are painted once per buffer and skipped
                                // thereafter by matrix-gui's own dirty-tracking.
                                match current_page {
                                    MenuState::MainMenu => {
                                        // The frame counter changes every
                                        // frame — keep it cheap and separate
                                        // from the stats table.
                                        back_widget_states.force_redraw(RegionId::MainMenuCounter);
                                        extend_dirty_rows(&mut dirty_rows, MAIN_MENU_COUNTER);

                                        // MAIN_MENU_NAMES is intentionally
                                        // never force-redrawn here — it's
                                        // compile-time-fixed (task/core
                                        // identities don't change at
                                        // runtime), so the one-time draw from
                                        // `force_redraw_all` on first use of
                                        // each buffer is all it ever needs
                                        // (same treatment as "CPU USAGE").
                                        //
                                        // MAIN_MENU_VALUES only needs
                                        // redrawing when `cpu_stats` actually
                                        // refreshed (~1 Hz). When it does,
                                        // mark *both* buffers' trackers — the
                                        // data won't be "fresh" again next
                                        // iteration, but the other buffer
                                        // still needs to pick up this same
                                        // update once it's its turn to render
                                        // (a one-time redundant-but-correct
                                        // redraw of identical content).
                                        if cpu_stats_updated {
                                            widget_states_a.force_redraw(RegionId::MainMenuValues);
                                            widget_states_b.force_redraw(RegionId::MainMenuValues);
                                            extend_dirty_rows(&mut dirty_rows, MAIN_MENU_VALUES);
                                        }

                                        // MAIN_MENU_STATUS changes only when
                                        // target-fps or button state actually
                                        // changes — gate its redraw on that,
                                        // same reasoning (and same
                                        // both-buffers fix-up) as
                                        // MAIN_MENU_VALUES above.
                                        let current_status =
                                            (data.target_fps, data.io_state.ui.left);
                                        if last_status != Some(current_status) {
                                            last_status = Some(current_status);
                                            widget_states_a.force_redraw(RegionId::MainMenuStatus);
                                            widget_states_b.force_redraw(RegionId::MainMenuStatus);
                                            extend_dirty_rows(&mut dirty_rows, MAIN_MENU_STATUS);
                                        }
                                    }
                                    MenuState::Calibration => {
                                        back_widget_states.force_redraw(RegionId::CalibrationBody);
                                        extend_dirty_rows(&mut dirty_rows, CALIBRATION_BODY);
                                    }
                                    _ => {}
                                }

                                // MENU_OVERLAY overlaps the page's body region,
                                // which we just force-redrew above (it changes
                                // every frame on MainMenu/Calibration) — that
                                // repaint would otherwise cover the overlay back
                                // up. Keep painting the overlay on top every
                                // frame while it's open, not just when its own
                                // content (selection) changes.
                                if menu_system.menu_open {
                                    back_widget_states.force_redraw(RegionId::MenuOverlay);
                                    extend_dirty_rows(&mut dirty_rows, MENU_OVERLAY);
                                }
                            }

                            let mut ui =
                                Ui::new_fullscreen(&mut back_fbuf, back_widget_states, &style);
                            match current_page {
                                MenuState::MainMenu => {
                                    render_main_menu::<
                                        _,
                                        TOTAL_TASKS,
                                        TOTAL_CORES,
                                        TWO_POS_SWITCH_MAX_COUNT,
                                        THREE_POS_SWITCH_MAX_COUNT,
                                    >(
                                        &mut ui, &data, &last_cpu_stats
                                    );
                                }
                                MenuState::Calibration => {
                                    render_calibration(&mut ui, calib_wizard.as_ref());
                                }
                                MenuState::Settings => render_settings(&mut ui),
                                MenuState::About => render_about(&mut ui),
                                MenuState::Startup { .. } => unreachable!(),
                            }
                            menu_system.draw_menu_overlay(&mut ui);

                            buffer_page_kind[back_idx] = Some(page_kind);
                            buffer_menu_open[back_idx] = menu_system.menu_open;

                            dirty_rows
                        }
                    }
                },
            )
            .await;

        tx_result.unwrap();
        pending_dirty_rows = new_dirty_rows;
        back_is_a = !back_is_a;

        handle.update_stats();

        // Rebuild ticker if target_fps changed
        let current_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
        if current_version != last_cache_version {
            last_cache_version = current_version;
            let new_settings = get_cached_global_settings();
            if new_settings.target_fps != settings.target_fps {
                ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros(
                    looprate_to_interval_us(new_settings.target_fps as u32),
                ));
            }
            settings = new_settings;
        }

        ticker.next().await;
    }
}
