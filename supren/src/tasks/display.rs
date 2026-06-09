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
use embedded_graphics::pixelcolor::Rgb565;
use embedded_hal_bus::spi::ExclusiveDevice;
use lcd_async::Builder;
use lcd_async::interface::SpiInterface;
use lcd_async::models::ST7789;
use lcd_async::options::{ColorInversion, Orientation, Rotation};
use lcd_async::raw_framebuf::RawFrameBuf;
use supren_core::ui::display::{
    DISPLAY_HEIGHT, DISPLAY_WIDTH, DisplayData, supren_canvas_color, supren_style,
};
use supren_core::ui::renderer::UiRenderer;
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::macros::looprate_to_interval_us;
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

    let mut last_cache_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
    let mut settings = get_cached_global_settings();
    let mut ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros(
        looprate_to_interval_us(settings.target_fps as u32),
    ));

    let mut back_is_a = true;
    let mut pending_dirty_rows: Option<(i32, i32)> = None;

    loop {
        if let Some(ui_controls) = UI_CONTROLS.try_take() {
            renderer.handle_input(ui_controls);
        }

        while let Ok(raw) = RAW_IO.try_receive() {
            renderer.feed_raw_io(raw);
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
                Err(e) => defmt::warn!("calibration save failed: {:?}", defmt::Debug2Format(&e)),
            }
        }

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

        handle.update_stats();

        // Rebuild the ticker on full-screen repaints (startup frames and page
        // transitions) so its absolute-time schedule resets to now.  Without
        // this, slow startup frames accumulate missed ticks and fire a burst of
        // >120fps frames when the animation ends and fast rendering resumes.
        if new_dirty_rows == Some((0, DISPLAY_HEIGHT)) {
            ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros(
                looprate_to_interval_us(settings.target_fps as u32),
            ));
        }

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
