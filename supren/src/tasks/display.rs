/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_rp::gpio::Output;
use embassy_rp::peripherals::{DMA_CH0, PIN_22, PIN_23, SPI0};
use embassy_rp::{Peri, spi};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::{Channel, Receiver};

use crate::storage::get_cached_global_settings;
use crate::tasks::mcp23017::UI_CONTROLS;
use crate::{CPU_STATE, TOTAL_CORES, TOTAL_TASKS};
use display_interface_spi::SPIInterface;
use embassy_rp::spi::Spi;
use embassy_time::Instant;
use embedded_hal_bus::spi::ExclusiveDevice;
use oled_async::{Builder, prelude::*};
use supren_core::ui::display::DisplayData;
use supren_core::ui::menu::{MenuSystem, handle_ui_controls};
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

// Channel type for sending display updates
pub type DisplayChannel = Channel<CriticalSectionRawMutex, DisplayData, 2>;

pub struct DisplayPins {
    pub spi: Peri<'static, SPI0>,
    pub sck: Peri<'static, PIN_22>,
    pub mosi: Peri<'static, PIN_23>,
    pub dma: Peri<'static, DMA_CH0>,
    pub cs: Output<'static>,
    pub dc: Output<'static>,
    pub reset: Output<'static>,
}

#[embassy_executor::task]
pub async fn display_task(
    handle: &'static TaskHandle,
    pins: DisplayPins,
    receiver: Receiver<'static, CriticalSectionRawMutex, DisplayData, 2>,
) {
    let DisplayPins {
        spi,
        sck,
        mosi,
        dma,
        cs,
        dc,
        mut reset,
    } = pins;

    use embassy_rp::spi::Config as SpiConfig;
    use embassy_time::Delay;
    let mut delay = Delay;

    // Configure SPI
    let mut spi_config = SpiConfig::default();
    spi_config.frequency = 62_500_000;
    spi_config.phase = spi::Phase::CaptureOnFirstTransition;
    spi_config.polarity = spi::Polarity::IdleLow;

    // Initialize the SPI peripheral
    let spi = Spi::new_txonly(spi, sck, mosi, dma, spi_config);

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

    let mut data = receiver.receive().await;

    // TODO allow this to be updated if the settings are updated
    let settings = get_cached_global_settings();
    let target_fps = settings.target_fps;
    let startup_instant = Instant::now();

    let mut last_cpu_stats: CpuStats<TOTAL_TASKS, TOTAL_CORES> =
        CpuStats::<TOTAL_TASKS, TOTAL_CORES>::new();

    // Main display loop
    periodic_task!(handle = handle, looprate = target_fps as u32, {
        // Handle button input
        if let Some(ui_controls) = UI_CONTROLS.try_take() {
            handle_ui_controls(&mut menu_system, ui_controls);
        }

        if let Ok(new_data) = receiver.try_receive() {
            data = new_data;
        }

        // Check for transition conditions
        menu_system.transition(get_cached_global_settings().startup_time_ms as u64);

        // Clear display
        disp.clear();

        let cpu_stats = CPU_STATE.try_take().unwrap_or(last_cpu_stats);

        last_cpu_stats = cpu_stats;

        // Render the current state using core logic
        supren_core::ui::display::render_display::<_, TOTAL_TASKS, TOTAL_CORES>(
            &mut disp,
            &menu_system.current_page,
            &data,
            &last_cpu_stats,
            Instant::now().as_micros(),
            startup_instant.as_micros(),
            settings,
        );

        // Draw menu overlay (if applicable)
        menu_system.draw_menu_overlay(&mut disp);

        // Flush to physical display
        disp.flush().await.unwrap();
    });
}
