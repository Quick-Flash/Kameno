/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_executor::{Executor, Spawner};
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::i2c::{Config as I2cConfig, I2c};
use embassy_rp::multicore::{Stack, spawn_core1};
// Only types named directly (in `bind_interrupts!` and the neopixel/usb task macros)
// are imported here. The runtime pin matches reach pins as fields of `p`
// (`p.PIN_22`, `p.SPI0`, …), which needs no type import.
use embassy_rp::peripherals::{
    DMA_CH0, DMA_CH1, DMA_CH2, DMA_CH3, DMA_CH4, DMA_CH5, DMA_CH6, DMA_CH7, I2C0, I2C1, PIO0, PIO1,
    PIO2, USB,
};
use embassy_rp::pio::Pio;
#[cfg(feature = "board-controller-wiring")]
use embassy_rp::pio_programs::spi::Spi as PioSpi;
use embassy_rp::pio_programs::ws2812::{PioWs2812, PioWs2812Program};
use embassy_rp::pwm::Pwm;
use embassy_rp::{bind_interrupts, dma, i2c, usb};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use static_cell::StaticCell;
pub const TWO_POS_SWITCH_MAX_COUNT: usize = 4;
/// 3, not 4 — freed up one three-position switch's worth of bits (2 bits) so
/// the 6 new face/start/back buttons (`ui.a/b/x/y/start/back`, pins 7-12,
/// placed right after up/down/left/right/center/encoder) still fit inside
/// the single `u32` GPIO word (`RadioIO::update`'s `io` param) without
/// widening it: 11 ui buttons + 2 encoder + 8 trims + 4 two-pos + 3*2
/// three-pos = 31 bits used, pin 31 free.
pub const THREE_POS_SWITCH_MAX_COUNT: usize = 3;

#[allow(unused_imports)]
use supren_core::io::{
    Active, DisplayPins, EncoderConfig, InputConfig, Mcp23017Pins, NeoPixelPins, RadioIOConfig,
    StickAxisCalibration, StickCalibration, SwitchesConfig, ThreePosSwitchConfig,
    TrimButtonsConfig, TwoPosSwitchConfig, UIButtonsConfig,
};
use supren_settings_macros::extend_registry;
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::{define_cpu_monitor_task, spawn_all_tasks_core, spawn_task};

use crate::bus::{AnyI2c, AnyPioSm, AnyWs2812};
use crate::define_usb_task;
use crate::driver::pio_i2s::PioI2sRing;
use crate::driver::pio_spi;
use crate::driver::pio_spi::PioDisplay;
use crate::pin_pool::PinPool;
use crate::tasks::adc::adc_task;
use crate::tasks::audio::{AudioSpi, audio_playback_task, audio_task};
use crate::tasks::display::{backlight_config, display_task};
use crate::tasks::main_loop_task;
use crate::tasks::mcp23017::mcp23017_task;
use crate::tasks::neopixel::neopixel_task;
use crate::tasks::rm2::rm2_bluetooth_task;
use crate::tasks::storage::storage_task;
use crate::ws2812_take_pin;
use crate::{build_backlight, claim_input, claim_output, pin_options, reclaim_into_pool};

extend_registry! {
    base = supren_core::settings,
    pub struct HardwareSettings {
        io_config: RadioIOConfig<TWO_POS_SWITCH_MAX_COUNT, THREE_POS_SWITCH_MAX_COUNT> {
            ui: UIButtonsConfig {
                left: InputConfig {
                    pin: u8 = 0 in 0..=32,
                    active: Active = Active::Low,
                },
                up: InputConfig {
                    pin: u8 = 1 in 0..=32,
                    active: Active = Active::Low,
                },
                right: InputConfig {
                    pin: u8 = 2 in 0..=32,
                    active: Active = Active::Low,
                },
                down: InputConfig {
                    pin: u8 = 3 in 0..=32,
                    active: Active = Active::Low,
                },
                center: InputConfig {
                    pin: u8 = 4 in 0..=32,
                    active: Active = Active::Low,
                },
                // Pins 7-12 — right after up/down/left/right/center (0-4)
                // and the encoder (5-6) — see `THREE_POS_SWITCH_MAX_COUNT`'s
                // doc comment for why trims/switches shifted down to make
                // room here instead of these being appended at the end.
                a: InputConfig {
                    pin: u8 = 7 in 0..=32,
                    active: Active = Active::Low,
                },
                b: InputConfig {
                    pin: u8 = 8 in 0..=32,
                    active: Active = Active::Low,
                },
                x: InputConfig {
                    pin: u8 = 9 in 0..=32,
                    active: Active = Active::Low,
                },
                y: InputConfig {
                    pin: u8 = 10 in 0..=32,
                    active: Active = Active::Low,
                },
                start: InputConfig {
                    pin: u8 = 11 in 0..=32,
                    active: Active = Active::Low,
                },
                back: InputConfig {
                    pin: u8 = 12 in 0..=32,
                    active: Active = Active::Low,
                },
            },
            encoder: EncoderConfig {
                a: InputConfig {
                    pin: u8 = 5 in 0..=32,
                    active: Active = Active::Low,
                },
                b: InputConfig {
                    pin: u8 = 6 in 0..=32,
                    active: Active = Active::Low,
                },
            },
            trims: TrimButtonsConfig {
                roll_up: InputConfig {
                    pin: u8 = 13 in 0..=32,
                    active: Active = Active::Low,
                },
                roll_down: InputConfig {
                    pin: u8 = 14 in 0..=32,
                    active: Active = Active::Low,
                },
                pitch_up: InputConfig {
                    pin: u8 = 15 in 0..=32,
                    active: Active = Active::Low,
                },
                pitch_down: InputConfig {
                    pin: u8 = 16 in 0..=32,
                    active: Active = Active::Low,
                },
                yaw_up: InputConfig {
                    pin: u8 = 17 in 0..=32,
                    active: Active = Active::Low,
                },
                yaw_down: InputConfig {
                    pin: u8 = 18 in 0..=32,
                    active: Active = Active::Low,
                },
                throttle_up: InputConfig {
                    pin: u8 = 19 in 0..=32,
                    active: Active = Active::Low,
                },
                throttle_down: InputConfig {
                    pin: u8 = 20 in 0..=32,
                    active: Active = Active::Low,
                },
            },
            switches: SwitchesConfig {
                two_pos: [TwoPosSwitchConfig; TWO_POS_SWITCH_MAX_COUNT = 4] {
                    pin: InputConfig {
                        pin: u8 = 21 step 1 in 0..=32,
                        active: Active = Active::Low,
                    },
                },
                three_pos: [ThreePosSwitchConfig; THREE_POS_SWITCH_MAX_COUNT = 3] {
                    high: InputConfig {
                        pin: u8 = (21 + TWO_POS_SWITCH_MAX_COUNT) as u8 step 2 in 0..=32,
                        active: Active = Active::Low,
                    },
                    low: InputConfig {
                        pin: u8 = (21 + TWO_POS_SWITCH_MAX_COUNT + 1) as u8 step 2 in 0..=32,
                        active: Active = Active::Low,
                    },
                },
            },
        },
        // Peripheral hardware selection, applied at runtime in init_and_spawn.
        //
        // Each bus picks a *controller instance*; that instance's sck/mosi (SPI),
        // sda/scl (I2C) or tx/rx (UART) pins follow the board's canonical wiring for
        // that controller (the move-once nature of `Peri` tokens, against a 30-pin
        // budget, makes per-instance pin sub-menus infeasible to offer broadly). The
        // auxiliary GPIO lines (cs/dc/reset/inta/intb/busy) are independent and can be
        // any free pin (claimed from the shared `PinPool` in init_and_spawn); the
        // neopixel data pin is selectable from a PIO-pin match. Out-of-range or
        // conflicting values fall back to the default. Defaults match the Feather wiring.
        //
        // To pin any field on a board with fixed wiring, add `#[readonly]` above it —
        // the protocol/UI will then reject writes to it.
        display: DisplayPins {
            spi: u8 = 0 in 0..=1, // 0 → SPI0 (sck22/mosi23), 1 → SPI1 (sck10/mosi11)
            cs: u8 = 20 in 0..=29,
            dc: u8 = 25 in 0..=29,
            reset: u8 = 24 in 0..=29,
            backlight: u8 = 7 in 0..=29, // PWM dimming; slice derived from the pin
        },
        mcp23017: Mcp23017Pins {
            i2c: u8 = 1 in 0..=1, // 0 → I2C0 (sda12/scl13), 1 → I2C1 (sda2/scl3)
            inta: u8 = 5 in 0..=29,
            intb: u8 = 6 in 0..=29,
            inta2: u8 = 4 in 0..=29,
            intb2: u8 = 9 in 0..=29,
        },
        neopixel: NeoPixelPins {
            pio: u8 = 0 in 0..=2, // 0 → PIO0, 1 → PIO1, 2 → PIO2
            data: u8 = 21 in 0..=29,
        },
        sticks: StickCalibration {
            axes: [StickAxisCalibration; 4] {
                source: u8 = 0 step 1 in 0..=3,
                min: u16 = 0 in 0..=4095,
                center: u16 = 2048 in 0..=4095,
                max: u16 = 4095 in 0..=4095,
            },
        },
    }
    registry {
        hardware_settings: HardwareSettings,
    }
}

pub const CORE0_TASK_LEN: usize = 9;
pub const CORE1_TASK_LEN: usize = 2;
pub const TOTAL_TASKS: usize = CORE0_TASK_LEN + CORE1_TASK_LEN;
pub const TOTAL_CORES: usize = 2;

static mut CORE1_STACK: Stack<4096> = Stack::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

// Every candidate instance's interrupt is bound up front. `bind_interrupts!` is a
// link-time manifest of vectors → handlers (instance-level, never pin-level); binding
// an instance the board ends up not using just leaves a dead ISR symbol. SPI needs no
// entry — it is DMA-driven, covered by DMA_IRQ_0.
bind_interrupts!(pub struct Irqs {
    I2C0_IRQ => i2c::InterruptHandler<I2C0>;
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
    PIO0_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO0>;
    PIO1_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO1>;
    PIO2_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO2>;
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>, dma::InterruptHandler<DMA_CH1>, dma::InterruptHandler<DMA_CH2>, dma::InterruptHandler<DMA_CH3>, dma::InterruptHandler<DMA_CH4>, dma::InterruptHandler<DMA_CH5>, dma::InterruptHandler<DMA_CH6>, dma::InterruptHandler<DMA_CH7>;
    ADC_IRQ_FIFO => embassy_rp::adc::InterruptHandler;
    USBCTRL_IRQ => usb::InterruptHandler<USB>;
});

define_cpu_monitor_task!(task_count = TOTAL_TASKS, core_count = TOTAL_CORES);
pub static CPU_STATE: Signal<CriticalSectionRawMutex, CpuStats<TOTAL_TASKS, TOTAL_CORES>> =
    Signal::new();

define_usb_task!(usb = USB, irq = Irqs);

// ── Runtime peripheral selection ─────────────────────────────────────────────
//
// Two kinds of choice happen here, both resolved at boot from the hardware-settings
// cache:
//
//  * Controller instance (SPI0/1, I2C0/1, UART0/1, PIO0/1/2). Instances are distinct
//    types with no erased form, so a `match` on the stored instance number builds the
//    matching driver and wraps SPI/I2C/PIO in the `Any*` enums from `crate::bus`
//    (UART needs no wrapper — `BufferedUart` is already instance-erased). Each
//    instance uses that controller's canonical bus pins.
//  * Auxiliary GPIO lines (cs/dc/reset/inta/intb/busy). Every GPIO can mux to SIO, so
//    any pin is valid here — they draw from a shared `PinPool` of the board's free
//    pins (any pin, runtime single-use) rather than a fixed per-line menu. The
//    neopixel data pin is similar but goes through PIO (`PioPin` isn't erasable to
//    `AnyPin`), so it stays a small `match`.
//
// Each bus candidate pin is named in exactly one `match`, and each pooled pin is moved
// into the pool exactly once: a `Peri` is a move-once token, so a pin offered to two
// owners would fail to compile — which keeps the per-board wiring provably
// conflict-free. Bad flash data can't brick the board: unknown bus values hit the
// default arm, and unknown/duplicate GPIO values fall back to the line's default pin.

pub async fn init_and_spawn(spawner: Spawner, p: embassy_rp::Peripherals) {
    crate::tasks::storage::init_storage(p.FLASH, p.DMA_CH2, Irqs).await;

    // Storage is loaded, so the hardware-settings cache (pin assignments) is live.
    let hw = get_cached_hardware_settings();

    // Every GPIO as a typed token. Buses take their instance pins and the neopixel takes
    // its data pin — all by runtime `Option::take`; whatever is left sweeps into the GPIO
    // pool. So PIO and GPIO share the whole pin budget at runtime, fork-free and without
    // `unsafe`: each pin is named exactly once, goes to whichever consumer claims it
    // first, and a pin already driving a bus is `None` (skipped/fallback), never aliased.
    pin_options!(
        p,
        [
            t0 => PIN_0, t1 => PIN_1, t2 => PIN_2, t3 => PIN_3, t4 => PIN_4,
            t5 => PIN_5, t6 => PIN_6, t7 => PIN_7, t8 => PIN_8, t9 => PIN_9,
            t10 => PIN_10, t11 => PIN_11, t12 => PIN_12, t13 => PIN_13, t14 => PIN_14,
            t15 => PIN_15, t16 => PIN_16, t17 => PIN_17, t18 => PIN_18, t19 => PIN_19,
            t20 => PIN_20, t21 => PIN_21, t22 => PIN_22, t23 => PIN_23, t24 => PIN_24,
            t25 => PIN_25, t26 => PIN_26, t27 => PIN_27, t28 => PIN_28, t29 => PIN_29,
        ]
    );

    // Reserve ADC pins before reclaiming remaining GPIO tokens into pool.
    let adc_pin26 = t26.take().unwrap();
    let adc_pin27 = t27.take().unwrap();
    let adc_pin28 = t28.take().unwrap();
    let adc_pin29 = t29.take().unwrap();

    #[cfg(feature = "board-controller-wiring")]
    let i2s = Some({
        let Pio {
            mut common, sm0, ..
        } = Pio::new(p.PIO1, Irqs);
        PioI2sRing::new(
            &mut common,
            sm0,
            p.DMA_CH5,
            Irqs,
            t18.take().unwrap(),
            t16.take().unwrap(),
            t17.take().unwrap(),
            44_100,
            16,
        )
    });
    #[cfg(not(feature = "board-controller-wiring"))]
    let i2s = None;

    // ── Display (ST7789 over PIO SPI) ─────────────────────────────────────
    // Reserve BOTH SPI bus-pin pairs before the pool sweep so they aren't
    // reclaimed as AnyPin (PIO needs typed PioPin tokens). The unused pair
    // is dropped — those are bus-dedicated pins with no other default role.
    let mut d = hw.display;
    #[cfg(feature = "board-controller-wiring")]
    {
        // Controller target: ST7789 CS is tied low and RESET is GPIO8.
        d.spi = 0;
        d.cs = 20;
        d.dc = 25;
        d.reset = 8;
        d.backlight = 24;
    }
    let spi0_clk = t22.take();
    let spi0_mosi = t23.take();
    #[cfg(feature = "board-controller-wiring")]
    let rm2_dio = t7.take();
    #[cfg(feature = "board-controller-wiring")]
    let rm2_clk = t19.take();
    #[cfg(not(feature = "board-controller-wiring"))]
    let spi1_clk = t10.take();
    #[cfg(not(feature = "board-controller-wiring"))]
    let spi1_mosi = t11.take();
    let display_spi_freq = 60_000_000;

    macro_rules! configure_display_spi {
        ($common:expr, $sm:expr) => {{
            #[cfg(feature = "board-controller-wiring")]
            {
                pio_spi::configure_sm(
                    $common,
                    $sm,
                    spi0_clk.expect("SPI0 CLK"),
                    spi0_mosi.expect("SPI0 MOSI"),
                    display_spi_freq,
                );
            }
            #[cfg(not(feature = "board-controller-wiring"))]
            {
                match d.spi {
                    1 => pio_spi::configure_sm(
                        $common,
                        $sm,
                        spi1_clk.expect("SPI1 CLK"),
                        spi1_mosi.expect("SPI1 MOSI"),
                        display_spi_freq,
                    ),
                    _ => pio_spi::configure_sm(
                        $common,
                        $sm,
                        spi0_clk.expect("SPI0 CLK"),
                        spi0_mosi.expect("SPI0 MOSI"),
                        display_spi_freq,
                    ),
                };
            }
        }};
    }

    // ── MCP23017 (I2C) ────────────────────────────────────────────────────
    let mut i2c_config = I2cConfig::default();
    i2c_config.frequency = 1_000_000; // 1 MHz (Fast mode plus)
    let mut m = hw.mcp23017;
    #[cfg(feature = "board-controller-wiring")]
    {
        m.i2c = 1;
        m.inta = 4;
        m.intb = 5;
        m.inta2 = 6;
        m.intb2 = 9;
    }
    let i2c = match m.i2c {
        0 => AnyI2c::I2c0(I2c::new_async(
            p.I2C0,
            t13.take().unwrap(),
            t12.take().unwrap(),
            Irqs,
            i2c_config,
        )),
        _ => AnyI2c::I2c1(I2c::new_async(
            p.I2C1,
            t3.take().unwrap(),
            t2.take().unwrap(),
            Irqs,
            i2c_config,
        )),
    };

    // ── NeoPixel + Display SPI (shared PIO block) ────────────────────────
    // Both peripherals share the same PIO instance: SM0 for NeoPixel, SM1
    // for display SPI. Instruction memory holds both programs (6 of 32
    // words). The NeoPixel data pin is a typed token (PioPin bound); the
    // display SPI CLK/MOSI pins were reserved above.
    let mut n = hw.neopixel;
    #[cfg(feature = "board-controller-wiring")]
    {
        n.pio = 0;
        n.data = 21;
    }
    let (ws2812, disp_sm, sd_spi): (_, _, Option<AudioSpi>) = match n.pio {
        #[cfg(not(feature = "board-controller-wiring"))]
        1 => {
            let Pio {
                mut common,
                sm0,
                mut sm1,
                ..
            } = Pio::new(p.PIO1, Irqs);
            let program = PioWs2812Program::new(&mut common);
            let ws = ws2812_take_pin!(Pio1, &mut common, sm0, p.DMA_CH1, Irqs, &program,
            n.data, default t21, [
                0 => t0, 1 => t1, 2 => t2, 3 => t3, 4 => t4, 5 => t5, 6 => t6, 7 => t7,
                8 => t8, 9 => t9, 10 => t10, 11 => t11, 12 => t12, 13 => t13, 14 => t14,
                15 => t15, 16 => t16, 17 => t17, 18 => t18, 19 => t19, 20 => t20, 21 => t21,
                22 => t22, 23 => t23, 24 => t24, 25 => t25, 26 => t26, 27 => t27, 28 => t28,
                29 => t29,
            ]);
            configure_display_spi!(&mut common, &mut sm1);
            (ws, AnyPioSm::Pio1(sm1), None)
        }
        #[cfg(not(feature = "board-controller-wiring"))]
        2 => {
            let Pio {
                mut common,
                sm0,
                mut sm1,
                ..
            } = Pio::new(p.PIO2, Irqs);
            let program = PioWs2812Program::new(&mut common);
            let ws = ws2812_take_pin!(Pio2, &mut common, sm0, p.DMA_CH1, Irqs, &program,
            n.data, default t21, [
                0 => t0, 1 => t1, 2 => t2, 3 => t3, 4 => t4, 5 => t5, 6 => t6, 7 => t7,
                8 => t8, 9 => t9, 10 => t10, 11 => t11, 12 => t12, 13 => t13, 14 => t14,
                15 => t15, 16 => t16, 17 => t17, 18 => t18, 19 => t19, 20 => t20, 21 => t21,
                22 => t22, 23 => t23, 24 => t24, 25 => t25, 26 => t26, 27 => t27, 28 => t28,
                29 => t29,
            ]);
            configure_display_spi!(&mut common, &mut sm1);
            (ws, AnyPioSm::Pio2(sm1), None)
        }
        _ => {
            let Pio {
                mut common,
                sm0,
                mut sm1,
                sm2,
                ..
            } = Pio::new(p.PIO0, Irqs);
            let program = PioWs2812Program::new(&mut common);
            let ws = ws2812_take_pin!(Pio0, &mut common, sm0, p.DMA_CH1, Irqs, &program,
            n.data, default t21, [
                0 => t0, 1 => t1, 2 => t2, 3 => t3, 4 => t4, 5 => t5, 6 => t6, 7 => t7,
                8 => t8, 9 => t9, 10 => t10, 11 => t11, 12 => t12, 13 => t13, 14 => t14,
                15 => t15, 16 => t16, 17 => t17, 18 => t18, 19 => t19, 20 => t20, 21 => t21,
                22 => t22, 23 => t23, 24 => t24, 25 => t25, 26 => t26, 27 => t27, 28 => t28,
                29 => t29,
            ]);
            configure_display_spi!(&mut common, &mut sm1);
            #[cfg(feature = "board-controller-wiring")]
            let sd_spi = {
                let mut config = embassy_rp::spi::Config::default();
                config.frequency = 400_000;
                Some(PioSpi::new(
                    &mut common,
                    sm2,
                    t14.take().unwrap(),
                    t15.take().unwrap(),
                    t12.take().unwrap(),
                    p.DMA_CH6,
                    p.DMA_CH7,
                    Irqs,
                    config,
                ))
            };
            #[cfg(not(feature = "board-controller-wiring"))]
            let sd_spi = None;
            (ws, AnyPioSm::Pio0(sm1), sd_spi)
        }
    };

    // ── Display backlight (PWM dimming) ───────────────────────────────────
    // Runtime-selectable pin (default GPIO7). Each GPIO maps to a fixed PWM
    // slice + channel (see the arm table), so unlike the plain cs/dc/reset
    // GPIOs the slice is chosen alongside the pin here, before the pool sweep,
    // so the typed token isn't reclaimed. Brightness is driven from the
    // `backlight` global setting by the display task.
    let backlight_pwm = build_backlight!(
        p,
        d.backlight,
        backlight_config(get_cached_global_settings().backlight),
        default (PWM_SLICE3, t7, b),
        [
            0 => (PWM_SLICE0, t0, a),   1 => (PWM_SLICE0, t1, b),
            2 => (PWM_SLICE1, t2, a),   3 => (PWM_SLICE1, t3, b),
            4 => (PWM_SLICE2, t4, a),   5 => (PWM_SLICE2, t5, b),
            6 => (PWM_SLICE3, t6, a),   7 => (PWM_SLICE3, t7, b),
            8 => (PWM_SLICE4, t8, a),   9 => (PWM_SLICE4, t9, b),
            10 => (PWM_SLICE5, t10, a), 11 => (PWM_SLICE5, t11, b),
            12 => (PWM_SLICE6, t12, a), 13 => (PWM_SLICE6, t13, b),
            14 => (PWM_SLICE7, t14, a), 15 => (PWM_SLICE7, t15, b),
            16 => (PWM_SLICE0, t16, a), 17 => (PWM_SLICE0, t17, b),
            18 => (PWM_SLICE1, t18, a), 19 => (PWM_SLICE1, t19, b),
            20 => (PWM_SLICE2, t20, a), 21 => (PWM_SLICE2, t21, b),
            22 => (PWM_SLICE3, t22, a), 23 => (PWM_SLICE3, t23, b),
            24 => (PWM_SLICE4, t24, a), 25 => (PWM_SLICE4, t25, b),
            26 => (PWM_SLICE5, t26, a), 27 => (PWM_SLICE5, t27, b),
            28 => (PWM_SLICE6, t28, a), 29 => (PWM_SLICE6, t29, b),
        ]
    );

    // ── GPIO pool: every token not claimed by a bus or the neopixel above ─────────
    let mut gpio = PinPool::new();
    reclaim_into_pool!(
        gpio,
        [
            0 => t0, 1 => t1, 2 => t2, 3 => t3, 4 => t4, 5 => t5, 6 => t6, 7 => t7,
            8 => t8, 9 => t9, 10 => t10, 11 => t11, 12 => t12, 13 => t13, 14 => t14,
            15 => t15, 16 => t16, 17 => t17, 18 => t18, 19 => t19, 20 => t20, 21 => t21,
            22 => t22, 23 => t23, 24 => t24, 25 => t25, 26 => t26, 27 => t27, 28 => t28,
            29 => t29,
        ]
    );

    let cs = claim_output!(gpio, d.cs, default 20, Level::High);
    let dc = claim_output!(gpio, d.dc, default 25, Level::High);
    let reset = claim_output!(gpio, d.reset, default 24, Level::High);

    // Wrap the pre-configured SM1 with cs/dc/reset + DMA to form PioDisplay.
    let dma_ch = dma::Channel::new(p.DMA_CH0, Irqs);
    let disp = PioDisplay::new(disp_sm, dma_ch, dc, cs, reset);
    let inta = claim_input!(gpio, m.inta, default 5, Pull::Up);
    let intb = claim_input!(gpio, m.intb, default 6, Pull::Up);
    let inta2 = claim_input!(gpio, m.inta2, default 4, Pull::Up);
    let intb2 = claim_input!(gpio, m.intb2, default 9, Pull::Up);
    #[cfg(feature = "board-controller-wiring")]
    let audio_cs = Some(claim_output!(gpio, 13, default 13, Level::High));
    #[cfg(not(feature = "board-controller-wiring"))]
    let audio_cs = None;

    #[cfg(feature = "board-controller-wiring")]
    let rm2_cs = Some(claim_output!(gpio, 10, default 10, Level::High));
    #[cfg(not(feature = "board-controller-wiring"))]
    let rm2_cs = None;

    #[cfg(feature = "board-controller-wiring")]
    let rm2_reg_on = Some(claim_output!(gpio, 11, default 11, Level::Low));
    #[cfg(not(feature = "board-controller-wiring"))]
    let rm2_reg_on = None;

    spawn_core1(
        p.CORE1,
        unsafe { &mut *core::ptr::addr_of_mut!(CORE1_STACK) },
        move || {
            let executor = EXECUTOR1.init(Executor::new());
            executor.run(|spawner| {
                spawn_all_tasks_core!(
                    spawner = spawner,
                    core = 1,
                    task_count = CORE1_TASK_LEN,
                    tasks = [
                        { name = "MAIN_LOOP", task = main_loop_task() },
                        {
                            name = "ADC",
                            task = adc_task(
                                p.ADC,
                                p.DMA_CH3,
                                adc_pin26,
                                adc_pin27,
                                adc_pin28,
                                adc_pin29
                            )
                        }
                    ]
                );
            });
        },
    );

    defmt::warn!("Audio BFF task registered");
    spawn_all_tasks_core!(
        spawner = spawner,
        core = 0,
        task_count = CORE0_TASK_LEN,
        tasks = [
            {
                name = "CPU_MONITOR",
                task = cpu_monitor_task(1_000_000, &CPU_STATE)
            },
            {
                name = "DISPLAY",
                task = display_task(disp, backlight_pwm)
            },
            {
                name = "MCP23017",
                task = mcp23017_task(i2c, inta, intb, inta2, intb2)
            },
            {
                name = "NEOPIXEL",
                task = neopixel_task(ws2812)
            },
            {
                name = "AUDIO",
                task = audio_task(sd_spi, audio_cs)
            },
            {
                name = "AUDIO_PLAYBACK",
                task = audio_playback_task(i2s)
            },
            {
                name = "USB",
                task = usb_task(p.USB, Irqs)
            },
            {
                name = "STORAGE",
                task = storage_task()
            },
            {
                name = "RM2_BLUETOOTH",
                task = rm2_bluetooth_task(
                    spawner,
                    #[cfg(feature = "board-controller-wiring")]
                    Some(p.PIO2),
                    #[cfg(not(feature = "board-controller-wiring"))]
                    None,
                    #[cfg(feature = "board-controller-wiring")]
                    rm2_dio,
                    #[cfg(not(feature = "board-controller-wiring"))]
                    None,
                    #[cfg(feature = "board-controller-wiring")]
                    rm2_clk,
                    #[cfg(not(feature = "board-controller-wiring"))]
                    None,
                    #[cfg(feature = "board-controller-wiring")]
                    Some(p.DMA_CH4),
                    #[cfg(not(feature = "board-controller-wiring"))]
                    None,
                    rm2_reg_on,
                    rm2_cs
                )
            },
        ]
    );
}
