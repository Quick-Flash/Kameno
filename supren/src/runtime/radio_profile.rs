/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Standard Supren radio task profile for RP2350 boards.
//!
//! Boards construct concrete, uniquely-owned resources. This module owns task
//! topology and core placement, so similar boards never duplicate it.

use embassy_executor::Spawner;
use embassy_rp::Peri;
use embassy_rp::executor::Executor;
use embassy_rp::gpio::{Input, Output};
use embassy_rp::interrupt::InterruptExt;
use embassy_rp::multicore::spawn_core1;
use embassy_rp::peripherals::{ADC, CORE1, DMA_CH3, DMA_CH4, PIN_7, PIN_19, PIO1, PIO2, USB};
use embassy_rp::pwm::Pwm;

use crate::boards::{CrsfTransport, start_crsf_deadlines_on_core};
use crate::bus::{AnyI2c, AnyWs2812};
use crate::driver::pio_i2s::PioI2sRing;
use crate::driver::pio_spi::PioDisplay;
use crate::driver::sd_init::SdBus;
use crate::platform::rp2350::{
    ADC_EXECUTOR, CPU_STATE, EXECUTOR1, Irqs, SUPREN_CORE1_STACK, TOTAL_TASKS, cpu_monitor_task,
    enable_raster_doorbell, paint_core1_stack, usb_task,
};
use crate::tasks::adc::{adc_process_task, adc_task, init_adc};
use crate::tasks::audio::audio_task;
use crate::tasks::crsf::crsf_task;
use crate::tasks::display::display_task;
use crate::tasks::gb_emu::gb_emu_task;
use crate::tasks::mcp23017::mcp23017_task;
use crate::tasks::neopixel::neopixel_task;
use crate::tasks::nes_pack::nes_pack_task;
use crate::tasks::rm2::rm2_bluetooth_task;
use crate::tasks::sd_card::sd_card_task;
use crate::tasks::sd_service::split_playback_channels;
use crate::tasks::storage::storage_task;
use task_runtime::{spawn_all_tasks_core, spawn_task};

pub struct DisplayResources {
    pub display: PioDisplay,
    pub backlight: Pwm<'static>,
}

pub struct Mcp23017Resources {
    pub i2c: AnyI2c,
    pub inta: Input<'static>,
    pub intb: Input<'static>,
    pub inta2: Input<'static>,
    pub intb2: Input<'static>,
}

pub struct AudioResources {
    pub i2s: Option<PioI2sRing<'static, PIO1, 0>>,
}

pub struct SdResources {
    pub spi: Option<SdBus>,
    pub cs: Option<Output<'static>>,
}

pub struct AdcResources {
    pub adc: Peri<'static, ADC>,
    pub dma: Peri<'static, DMA_CH3>,
    pub pin26: Peri<'static, embassy_rp::peripherals::PIN_26>,
    pub pin27: Peri<'static, embassy_rp::peripherals::PIN_27>,
    pub pin28: Peri<'static, embassy_rp::peripherals::PIN_28>,
    pub pin29: Peri<'static, embassy_rp::peripherals::PIN_29>,
}

pub struct Rm2Resources {
    pub pio: Option<Peri<'static, PIO2>>,
    pub dio: Option<Peri<'static, PIN_7>>,
    pub clk: Option<Peri<'static, PIN_19>>,
    pub dma: Option<Peri<'static, DMA_CH4>>,
    pub power: Option<Output<'static>>,
    pub cs: Option<Output<'static>>,
}

pub struct NormalResources {
    pub usb: Peri<'static, USB>,
    pub display: DisplayResources,
    pub mcp23017: Mcp23017Resources,
    pub neopixel: AnyWs2812,
    pub audio: AudioResources,
    pub sd: SdResources,
    pub adc: AdcResources,
    pub rm2: Rm2Resources,
    pub crsf: CrsfTransport,
    pub core1: Peri<'static, CORE1>,
}

pub struct MassStorageResources {
    pub usb: Peri<'static, USB>,
    pub sd_spi: SdBus,
    pub sd_cs: Output<'static>,
}

/// Starts normal-mode task profile with board-owned hardware.
pub fn run_normal(spawner: Spawner, resources: NormalResources) {
    let NormalResources {
        usb,
        display,
        mcp23017,
        neopixel,
        audio,
        sd,
        adc,
        rm2,
        crsf,
        core1,
    } = resources;
    let ((playback_requests_tx, playback_requests_rx), (playback_replies_tx, playback_replies_rx)) =
        split_playback_channels();

    spawn_all_tasks_core!(
        spawner = spawner,
        task_count = TOTAL_TASKS - 3,
        tasks = [
            {
                name = "CPU_MONITOR",
                task = cpu_monitor_task(1_000_000, &CPU_STATE)
            },
            {
                name = "DISPLAY",
                task = display_task(display.display, display.backlight)
            },
            {
                name = "MCP23017",
                task = mcp23017_task(
                    mcp23017.i2c,
                    mcp23017.inta,
                    mcp23017.intb,
                    mcp23017.inta2,
                    mcp23017.intb2
                )
            },
            { name = "NEOPIXEL", task = neopixel_task(neopixel) },
            { name = "GB_EMU", task = gb_emu_task() },
            {
                name = "AUDIO",
                task = audio_task(playback_requests_tx, playback_replies_rx, audio.i2s)
            },
            { name = "USB", task = usb_task(usb, Irqs, None) },
            { name = "STORAGE", task = storage_task() },
            { name = "CRSF", task = crsf_task(crsf) },
            {
                name = "RM2_BLUETOOTH",
                task = rm2_bluetooth_task(
                    spawner,
                    rm2.pio,
                    rm2.dio,
                    rm2.clk,
                    rm2.dma,
                    rm2.power,
                    rm2.cs
                )
            },
        ]
    );

    start_crsf_deadlines_on_core(0);
    enable_raster_doorbell();
    // SAFETY: core 1 has not started; no executor or ISR uses this storage yet.
    unsafe { paint_core1_stack() };
    spawn_core1(
        core1,
        unsafe { &mut *core::ptr::addr_of_mut!(SUPREN_CORE1_STACK) },
        move || {
            #[cfg(feature = "diagnostics")]
            task_runtime::perf::enable_cycle_counter();
            let sampler = init_adc(adc.adc, adc.dma, adc.pin26, adc.pin27, adc.pin28, adc.pin29);
            embassy_rp::interrupt::SWI_IRQ_0.set_priority(embassy_rp::interrupt::Priority::P1);
            enable_raster_doorbell();
            start_crsf_deadlines_on_core(1);
            supren_games::drone_sim::set_raster_helper_ready();
            let adc_spawner = ADC_EXECUTOR.start(embassy_rp::interrupt::SWI_IRQ_0);
            task_runtime::spawn_task!(
                spawner = adc_spawner,
                name = "ADC",
                task = adc_task(sampler)
            );
            let executor = EXECUTOR1.init(Executor::new_for_core(1));
            executor.run(|spawner| {
                task_runtime::spawn_task!(
                    spawner = spawner,
                    name = "ADC_PROCESS",
                    task = adc_process_task()
                );
                task_runtime::spawn_task!(
                    spawner = spawner,
                    name = "NES_PACK",
                    task = nes_pack_task()
                );
                task_runtime::spawn_task!(
                    spawner = spawner,
                    name = "SD_CARD",
                    task = sd_card_task(sd.spi, sd.cs, playback_requests_rx, playback_replies_tx)
                );
            });
        },
    );
}

/// Starts mass-storage task profile after board storage initialization.
pub async fn run_mass_storage(spawner: Spawner, resources: MassStorageResources) {
    // Fail-safe: clear the flag before doing anything else, so a crash or
    // power loss while in mass-storage mode falls back to Normal on next boot.
    crate::tasks::storage::write_boot_mode(supren_core::boot_config::BootMode::Normal).await;

    static STORAGE_HANDLE: task_runtime::task_handle::TaskHandle =
        task_runtime::task_handle::TaskHandle::new("STORAGE");
    spawner.spawn(
        crate::tasks::storage::storage_task(&STORAGE_HANDLE).expect("Failed to create task"),
    );

    static CDC_HANDLE: task_runtime::task_handle::TaskHandle =
        task_runtime::task_handle::TaskHandle::new("USB_MSC_CDC");
    spawner.spawn(
        usb_task(
            &CDC_HANDLE,
            resources.usb,
            Irqs,
            Some((resources.sd_spi, resources.sd_cs)),
        )
        .expect("Failed to create task"),
    );

    // MSC owns raw SD. CDC file requests must fail quickly because no FAT task
    // exists in this profile.
    static FILE_OP_STUB_HANDLE: task_runtime::task_handle::TaskHandle =
        task_runtime::task_handle::TaskHandle::new("FILE_OP_STUB");
    let (
        (_playback_requests_tx, playback_requests_rx),
        (playback_replies_tx, _playback_replies_rx),
    ) = split_playback_channels();
    spawner.spawn(
        crate::tasks::sd_card::file_op_stub_task(
            &FILE_OP_STUB_HANDLE,
            playback_requests_rx,
            playback_replies_tx,
        )
        .expect("Failed to create task"),
    );
}
