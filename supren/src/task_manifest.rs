/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Permanent task slots. Declaration order defines application IDs and CPU rows.
//! Core policy preserves existing boot-pin release behavior, including EMU.

task_runtime::define_task_manifest! {
    pub mod tasks {
        cores: 2;
        tracked {
            CpuMonitor => cpu_monitor {
                name: "CPU_MONITOR", core: 0, policy: Movable,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::platform::rp2350::cpu_monitor_task,
                args: (report_interval_usecs: u64, cpu_state: &'static embassy_sync::signal::Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, task_runtime::cpu_monitor::CpuStats<{super::TELEMETRY_COUNT}, {super::CORE_COUNT}>>)
            }
            Display => display {
                name: "DISPLAY", core: 0, policy: Movable,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::display::display_task,
                args: (display: crate::driver::pio_spi::PioDisplay, backlight: embassy_rp::pwm::Pwm<'static>)
            }
            Mcp23017 => mcp23017 {
                name: "MCP23017", core: 0, policy: Movable,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::mcp23017::mcp23017_task,
                args: (i2c: crate::bus::AnyI2c, inta: embassy_rp::gpio::Input<'static>, intb: embassy_rp::gpio::Input<'static>, inta2: embassy_rp::gpio::Input<'static>, intb2: embassy_rp::gpio::Input<'static>)
            }
            Neopixel => neopixel {
                name: "NEOPIXEL", core: 0, policy: Movable,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::neopixel::neopixel_task,
                args: (ws2812: crate::bus::AnyWs2812)
            }
            Emu => emu {
                name: "EMU", core: 0, policy: Affine,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::emu::emu_task, args: ()
            }
            Audio => audio {
                name: "AUDIO", core: 0, policy: Movable,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::audio::audio_task,
                args: (requests: crate::tasks::sd_service::RequestSender, replies: crate::tasks::sd_service::ReplyReceiver, i2s: Option<crate::driver::pio_i2s::PioI2sRing<'static, embassy_rp::peripherals::PIO1, 0>>)
            }
            Usb => usb {
                name: "USB", core: 0, policy: Affine,
                profiles: task_runtime::manifest::NORMAL | task_runtime::manifest::MASS_STORAGE,
                task: crate::platform::rp2350::usb_task,
                args: (usb: embassy_rp::Peri<'static, embassy_rp::peripherals::USB>, irq: crate::platform::rp2350::Irqs, mass_storage: Option<(crate::driver::sd_init::SdBus, embassy_rp::gpio::Output<'static>)>)
            }
            Storage => storage {
                name: "STORAGE", core: 0, policy: Affine,
                profiles: task_runtime::manifest::NORMAL | task_runtime::manifest::MASS_STORAGE,
                task: crate::tasks::storage::storage_task, args: ()
            }
            Crsf => crsf {
                name: "CRSF", core: 0, policy: Movable,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::crsf::crsf_task,
                args: (transport: crate::boards::CrsfTransport)
            }
            Rm2Bluetooth => rm2_bluetooth {
                name: "RM2_BLUETOOTH", core: 0, policy: Affine,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::rm2::rm2_bluetooth_task,
                args: (runner_spawner: embassy_executor::Spawner, pio: Option<embassy_rp::Peri<'static, embassy_rp::peripherals::PIO2>>, dio: Option<embassy_rp::Peri<'static, embassy_rp::peripherals::PIN_7>>, clk: Option<embassy_rp::Peri<'static, embassy_rp::peripherals::PIN_19>>, dma: Option<embassy_rp::Peri<'static, embassy_rp::peripherals::DMA_CH4>>, power: Option<embassy_rp::gpio::Output<'static>>, cs: Option<embassy_rp::gpio::Output<'static>>)
            }
            Adc => adc {
                name: "ADC", core: 1, policy: Interrupt,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::adc::adc_task,
                args: (sampler: crate::tasks::adc::AdcSampler)
            }
            AdcProcess => adc_process {
                name: "ADC_PROCESS", core: 1, policy: Movable,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::adc::adc_process_task, args: ()
            }
            SdCard => sd_card {
                name: "SD_CARD", core: 1, policy: Affine,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::sd_card::sd_card_task,
                args: (spi: Option<crate::driver::sd_init::SdBus>, cs: Option<embassy_rp::gpio::Output<'static>>, requests: crate::tasks::sd_service::RequestReceiver, replies: crate::tasks::sd_service::ReplySender)
            }
        }
        services {
            Cyw43 => cyw43 {
                name: "CYW43", core: 0, policy: Affine,
                profiles: task_runtime::manifest::NORMAL,
                task: crate::tasks::rm2::cyw43_runner, arguments: plain,
                args: (runner: cyw43::Runner<'static, cyw43::SpiBus<embassy_rp::gpio::Output<'static>, cyw43_pio::PioSpi<'static, embassy_rp::peripherals::PIO2, 0>>>)
            }
            FileOpStub => file_op_stub {
                name: "FILE_OP_STUB", core: 0, policy: Affine,
                profiles: task_runtime::manifest::MASS_STORAGE,
                task: crate::tasks::sd_card::file_op_stub_task, arguments: with_handle,
                args: (requests: crate::tasks::sd_service::RequestReceiver, replies: crate::tasks::sd_service::ReplySender)
            }
            Boot => boot {
                name: "main", core: 0, policy: Startup,
                profiles: task_runtime::manifest::NORMAL | task_runtime::manifest::MASS_STORAGE,
                task: crate::main_future, arguments: plain,
                args: (startup_spawner: embassy_executor::Spawner)
            }
        }
        external {}
    }
}

const _: () = assert!(tasks::TASK_COUNT <= 16 && tasks::IRQ_COUNT == 1);
