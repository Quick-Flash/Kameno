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
use display_interface_spi::SPIInterface;
use embassy_rp::gpio::{Level, Output};
use embassy_rp::spi::Config as SpiConfig;
use embassy_rp::spi::Spi;
use embassy_time::Delay;
use embassy_time::Instant;
use embedded_hal_bus::spi::ExclusiveDevice;
use oled_async::{Builder, prelude::*};
use supren_core::ui::calibration::CalibrationWizard;
use supren_core::ui::display::DisplayData;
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
    spi_config.frequency = 40_000_000; // Lower frequency for better compatibility across clock speeds
    spi_config.phase = spi::Phase::CaptureOnFirstTransition;
    spi_config.polarity = spi::Polarity::IdleLow;

    let cs = Output::new(cs_pin, Level::High);
    let dc = Output::new(dc_pin, Level::High);
    let mut reset = Output::new(reset_pin, Level::High);

    // Initialize the SPI peripheral
    let spi = Spi::new_txonly(spi, sck, mosi, dma, _irq, spi_config);

    let spi_dev = ExclusiveDevice::new(spi, cs, delay.clone()).expect("SPI device creation failed");
    let di = SPIInterface::new(spi_dev, dc);

    let raw_disp = Builder::new(oled_async::displays::sh1108::Sh1108_128_160 {})
        .with_rotation(DisplayRotation::Rotate180)
        .connect(di);

    let mut disp: GraphicsMode<_, _> = raw_disp.into();

    disp.reset(&mut reset, &mut delay).unwrap();
    disp.init().await.unwrap();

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

        // Clear display
        disp.clear();

        let cpu_stats = CPU_STATE.try_take().unwrap_or(last_cpu_stats);
        last_cpu_stats = cpu_stats;

        // Render the current state using core logic
        supren_core::ui::display::render_display::<
            _,
            TOTAL_TASKS,
            TOTAL_CORES,
            TWO_POS_SWITCH_MAX_COUNT,
            THREE_POS_SWITCH_MAX_COUNT,
        >(
            &mut disp,
            &menu_system.current_page,
            &data,
            &last_cpu_stats,
            Instant::now().as_micros(),
            startup_instant.as_micros(),
            settings,
            calib_wizard.as_ref(),
        );

        // Draw menu overlay (if applicable)
        menu_system.draw_menu_overlay(&mut disp);

        // Flush to physical display
        disp.flush().await.unwrap();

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
