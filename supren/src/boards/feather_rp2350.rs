/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_executor::Spawner;
use embassy_rp::executor::{Executor, InterruptExecutor};
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::i2c::{Config as I2cConfig, I2c};
use embassy_rp::multicore::{Stack, spawn_core1};
// Only types named directly (in `bind_interrupts!` and the neopixel/usb task macros)
// are imported here. The runtime pin matches reach pins as fields of `p`
// (`p.PIN_22`, `p.SPI0`, …), which needs no type import.
use embassy_rp::interrupt::InterruptExt;
use embassy_rp::peripherals::{
    DMA_CH0, DMA_CH1, DMA_CH2, DMA_CH3, DMA_CH4, DMA_CH5, DMA_CH6, DMA_CH7, I2C0, I2C1, PIO0, PIO1,
    PIO2, USB,
};
use embassy_rp::pio::Pio;
use embassy_rp::pio_programs::spi::Spi as PioSpi;
use embassy_rp::pio_programs::ws2812::{PioWs2812, PioWs2812Program};
use embassy_rp::pwm::Pwm;
use embassy_rp::{bind_interrupts, dma, i2c, interrupt, usb};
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

// Trace attribution must use physical core for both workers and IRQ executors.
#[unsafe(no_mangle)]
pub extern "Rust" fn __supren_trace_current_core() -> u8 {
    embassy_rp::multicore::current_core() as u8
}

use crate::bus::{AnyI2c, AnyPioSm, AnyWs2812};
use crate::define_usb_task;
use crate::driver::pio_i2s::PioI2sRing;
use crate::driver::pio_spi;
use crate::driver::pio_spi::PioDisplay;
use crate::pin_pool::PinPool;
use crate::tasks::adc::{adc_process_task, adc_task, init_adc};
use crate::tasks::audio::{audio_playback_task, audio_sd_client_task};
use crate::tasks::display::{backlight_config, display_task};
use crate::tasks::main_loop_task;
use crate::tasks::mcp23017::mcp23017_task;
use crate::tasks::neopixel::neopixel_task;
use crate::tasks::rm2::rm2_bluetooth_task;
use crate::tasks::sd_card::sd_card_task;
use crate::tasks::sd_service::split_playback_channels;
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
        // Peripheral hardware selection, applied at boot in init_and_spawn.
        //
        // Each bus picks a *controller instance*; that instance's sck/mosi (SPI),
        // sda/scl (I2C) or tx/rx (UART) pins follow the board's canonical wiring for
        // that controller (the move-once nature of `Peri` tokens, against a 30-pin
        // budget, makes per-instance pin sub-menus infeasible to offer broadly). The
        // auxiliary GPIO lines (cs/dc/reset/inta/intb/busy) are independent and can be
        // any free pin (claimed from the shared `PinPool` in init_and_spawn); the
        // neopixel data pin is selectable from a PIO-pin match. Out-of-range or
        // conflicting values fall back to the default. Defaults match Supren's Feather RP2350 wiring.
        //
        // To pin any field on a board with fixed wiring, add `#[readonly]` above it —
        // the protocol/UI will then reject writes to it.
        display: DisplayPins {
            spi: u8 = 0 in 0..=1, // 0 → SPI0 (sck22/mosi23), 1 → SPI1 (sck10/mosi11)
            cs: u8 = 20 in 0..=29,
            dc: u8 = 25 in 0..=29,
            reset: u8 = 8 in 0..=29,
            backlight: u8 = 24 in 0..=29, // PWM dimming; slice derived from the pin
        },
        mcp23017: Mcp23017Pins {
            i2c: u8 = 1 in 0..=1, // 0 → I2C0 (sda12/scl13), 1 → I2C1 (sda2/scl3)
            inta: u8 = 4 in 0..=29,
            intb: u8 = 5 in 0..=29,
            inta2: u8 = 6 in 0..=29,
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

pub const TOTAL_TASKS: usize = 13;
pub const TOTAL_CORES: usize = 2;

const CORE1_STACK_SIZE: usize = 128 * 1024;
const GAME_ENTRY_STACK_RESERVE: usize = 8 * 1024;

// Generated game constructors are kept out of `enter_game` and write through
// a destination pointer, so entry itself stays small. Individual constructors
// can still need close to two active-game-sized temporaries while assembling a
// large session. Reject growth that consumes core1's constructor/ISR reserve.
const _: () = assert!(
    CORE1_STACK_SIZE
        >= supren_games::host::ACTIVE_GAME_STORAGE_BYTES * 2 + GAME_ENTRY_STACK_RESERVE
);

// SUPREN: was `Stack<4096>`. Movable Send tasks can run on core1, including
// DISPLAY, whose selected game constructor can transiently retain multiple
// large session values. Retain room for constructor frames and ISRs.
// Compile-time guard above keeps stack size coupled to active-game storage.
// Stable symbol for halted-debugger stack dumps. Paint only before core 1 starts.
#[unsafe(no_mangle)]
static mut SUPREN_CORE1_STACK: Stack<CORE1_STACK_SIZE> = Stack::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();
static ADC_EXECUTOR: InterruptExecutor = InterruptExecutor::new();

struct AdcExecutorInterrupt;

impl interrupt::typelevel::Handler<interrupt::typelevel::SWI_IRQ_0> for AdcExecutorInterrupt {
    unsafe fn on_interrupt() {
        unsafe { ADC_EXECUTOR.on_interrupt() };
    }
}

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
    SWI_IRQ_0 => AdcExecutorInterrupt;
});

define_cpu_monitor_task!(task_count = TOTAL_TASKS, core_count = TOTAL_CORES);
pub static CPU_STATE: Signal<CriticalSectionRawMutex, CpuStats<TOTAL_TASKS, TOTAL_CORES>> =
    Signal::new();

define_usb_task!(usb = USB, irq = Irqs);
crate::define_usb_mass_storage_task!(usb = USB, irq = Irqs);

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

    // ── Display (ST7789 over PIO SPI) ─────────────────────────────────────
    // Reserve BOTH SPI bus-pin pairs before the pool sweep so they aren't
    // reclaimed as AnyPin (PIO needs typed PioPin tokens). The unused pair
    // is dropped — those are bus-dedicated pins with no other default role.
    let mut d = hw.display;
    d.spi = 0;
    d.cs = 20;
    d.dc = 25;
    d.reset = 8;
    d.backlight = 24;
    let spi0_clk = t22.take();
    let spi0_mosi = t23.take();
    let rm2_dio = t7.take();
    let rm2_clk = t19.take();
    let display_spi_freq = 60_000_000;

    macro_rules! configure_display_spi {
        ($common:expr, $sm:expr) => {{
            pio_spi::configure_sm(
                $common,
                $sm,
                spi0_clk.expect("SPI0 CLK"),
                spi0_mosi.expect("SPI0 MOSI"),
                display_spi_freq,
            );
        }};
    }

    // ── MCP23017 (I2C) ────────────────────────────────────────────────────
    let mut i2c_config = I2cConfig::default();
    i2c_config.frequency = 1_000_000; // 1 MHz (Fast mode plus)
    let mut m = hw.mcp23017;
    m.i2c = 1;
    m.inta = 4;
    m.intb = 5;
    m.inta2 = 6;
    m.intb2 = 9;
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
    n.pio = 0;
    n.data = 21;
    let Pio {
        mut common,
        sm0,
        mut sm1,
        sm2,
        ..
    } = Pio::new(p.PIO0, Irqs);
    let program = PioWs2812Program::new(&mut common);
    let ws2812 = ws2812_take_pin!(Pio0, &mut common, sm0, p.DMA_CH1, Irqs, &program,
    n.data, default t21, [
        0 => t0, 1 => t1, 2 => t2, 3 => t3, 4 => t4, 5 => t5, 6 => t6, 7 => t7,
        8 => t8, 9 => t9, 10 => t10, 11 => t11, 12 => t12, 13 => t13, 14 => t14,
        15 => t15, 16 => t16, 17 => t17, 18 => t18, 19 => t19, 20 => t20, 21 => t21,
        22 => t22, 23 => t23, 24 => t24, 25 => t25, 26 => t26, 27 => t27, 28 => t28,
        29 => t29,
    ]);
    configure_display_spi!(&mut common, &mut sm1);
    let mut config = embassy_rp::spi::Config::default();
    config.frequency = 400_000;
    let sd_spi = Some(PioSpi::new(
        &mut common,
        sm2,
        t14.take().unwrap(),
        t15.take().unwrap(),
        t12.take().unwrap(),
        p.DMA_CH6,
        p.DMA_CH7,
        Irqs,
        config,
    ));
    let disp_sm = AnyPioSm::Pio0(sm1);

    // ── Display backlight (PWM dimming) ───────────────────────────────────
    // Runtime-selectable pin (default GPIO24). Each GPIO maps to a fixed PWM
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
    let reset = claim_output!(gpio, d.reset, default 8, Level::High);

    // Wrap the pre-configured SM1 with cs/dc/reset + DMA to form PioDisplay.
    // `init_display()` runs inside boot-pinned `display_task`, serialized
    // against AUDIO's boot-pinned SD-card init on shared PIO0.
    let dma_ch = dma::Channel::new(p.DMA_CH0, Irqs);
    let disp = PioDisplay::new(disp_sm, dma_ch, dc, cs, reset);
    let inta = claim_input!(gpio, m.inta, default 4, Pull::Up);
    let intb = claim_input!(gpio, m.intb, default 5, Pull::Up);
    let inta2 = claim_input!(gpio, m.inta2, default 6, Pull::Up);
    let intb2 = claim_input!(gpio, m.intb2, default 9, Pull::Up);
    let audio_cs = Some(claim_output!(gpio, 13, default 13, Level::High));
    let rm2_cs = Some(claim_output!(gpio, 10, default 10, Level::High));
    let rm2_reg_on = Some(claim_output!(gpio, 11, default 11, Level::Low));

    // SUPREN: normal tasks are spawned right here, via core0's own Spawner,
    // entirely BEFORE core1 is started below. Regular (unpinned) tasks get
    // idle-aware placed across both cores' local run queues at wake time
    // (see vendored executor's `placement_target`). Non-Send tasks stay
    // pinned to this executor.
    //
    // Spawning everything from one place, to completion, before core1 even
    // exists removes that race entirely and makes the boot code honestly
    // reflect the runtime model: core1 is a pure worker for later wakes of
    // movable tasks. ADC remains explicitly registered so its timing and
    // overrun counters stay visible in telemetry. Which physical core actually runs a movable task is
    // recorded from physical core ID in trace hooks (`TaskHandle::core`)
    // rather than assigned at spawn time.
    let ((playback_requests_tx, playback_requests_rx), (playback_replies_tx, playback_replies_rx)) =
        split_playback_channels();
    let (audio_producer, audio_consumer) = crate::tasks::audio::split_audio_pool();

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
                name = "AUDIO_PLAYBACK",
                task = audio_playback_task(i2s, audio_consumer)
            },
            {
                name = "AUDIO_SD_CLIENT",
                task = audio_sd_client_task(playback_requests_tx, playback_replies_rx, audio_producer)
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
                    Some(p.PIO2),
                    rm2_dio,
                    rm2_clk,
                    Some(p.DMA_CH4),
                    rm2_reg_on,
                    rm2_cs
                )
            },
            { name = "MAIN_LOOP", task = main_loop_task() },
        ]
    );

    // Pure worker: movable Send tasks can be queued here after releasing
    // their boot pin. Non-Send driver tasks remain on core0.
    // SAFETY: core 1 has not started; no executor or ISR uses this storage yet.
    // Use the reset-time core-0 paint value so both dumps share one decoder.
    unsafe {
        core::ptr::addr_of_mut!(SUPREN_CORE1_STACK)
            .cast::<u8>()
            .write_bytes(cortex_m_rt::STACK_PAINT_VALUE as u8, CORE1_STACK_SIZE);
    }
    spawn_core1(
        p.CORE1,
        unsafe { &mut *core::ptr::addr_of_mut!(SUPREN_CORE1_STACK) },
        move || {
            let sampler = init_adc(p.ADC, p.DMA_CH3, adc_pin26, adc_pin27, adc_pin28, adc_pin29);
            interrupt::SWI_IRQ_0.set_priority(interrupt::Priority::P1);
            let adc_spawner = ADC_EXECUTOR.start(interrupt::SWI_IRQ_0);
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
                    name = "SD_CARD",
                    task = sd_card_task(
                        sd_spi,
                        audio_cs,
                        playback_requests_rx,
                        playback_replies_tx
                    )
                );
            });
        },
    );
}

/// Mass-storage boot mode: a small, standalone task set with no
/// audio/display/game tasks at all, so there's no possibility of touching
/// the audio/I2S path while acting as a USB drive. Deliberately NOT built
/// from `init_and_spawn` (see the plan this implements) — MSC mode needs
/// only the SD SPI pins and the USB peripheral, none of the runtime
/// hardware-settings/PinPool machinery the normal boot path needs.
///
/// Tasks are spawned via bare `Spawner::spawn`, not `spawn_task!`/
/// `spawn_all_tasks_core!` — those macros add entries to a linker section
/// that Normal mode's `cpu_monitor_task` indexes via the manually-maintained
/// `TOTAL_TASKS` constant. Adding entries here (this function is compiled
/// into the same binary as `init_and_spawn` regardless of which one runs)
/// would perturb that bookkeeping and risk breaking CPU stats, or worse, an
/// out-of-bounds panic, in Normal mode. Bare `spawn` sidesteps this
/// entirely; mass-storage mode has no use for per-task CPU telemetry.
pub async fn init_and_spawn_mass_storage(spawner: Spawner, p: embassy_rp::Peripherals) {
    crate::tasks::storage::init_storage(p.FLASH, p.DMA_CH2, Irqs).await;

    // Fail-safe: clear the flag before doing anything else, so a crash or
    // power loss while in mass-storage mode falls back to Normal on the
    // next boot instead of getting stuck here.
    crate::tasks::storage::write_boot_mode(supren_core::boot_config::BootMode::Normal).await;

    static STORAGE_HANDLE: task_runtime::task_handle::TaskHandle =
        task_runtime::task_handle::TaskHandle::new("STORAGE");
    spawner.spawn(
        crate::tasks::storage::storage_task(&STORAGE_HANDLE).expect("Failed to create task"),
    );

    // Same SD SPI wiring as the normal audio/file-management path
    // (`init_and_spawn`'s `sd_spi`/`audio_cs` construction) — PIO0 sm2,
    // GPIO14/15/12 for the bus, GPIO13 for chip select.
    let Pio {
        mut common, sm2, ..
    } = Pio::new(p.PIO0, Irqs);
    let mut spi_config = embassy_rp::spi::Config::default();
    spi_config.frequency = 400_000;
    let sd_spi = PioSpi::new(
        &mut common,
        sm2,
        p.PIN_14,
        p.PIN_15,
        p.PIN_12,
        p.DMA_CH6,
        p.DMA_CH7,
        Irqs,
        spi_config,
    );
    let sd_cs = Output::new(p.PIN_13, Level::High);

    static CDC_HANDLE: task_runtime::task_handle::TaskHandle =
        task_runtime::task_handle::TaskHandle::new("USB_MSC_CDC");
    spawner.spawn(
        usb_mass_storage_task(&CDC_HANDLE, p.USB, Irqs, sd_spi, sd_cs)
            .expect("Failed to create task"),
    );

    // The SD card's FAT layer isn't mounted in this boot mode (MSC owns the
    // raw block device instead) — any FileList/Delete/Mkdir/Rename that
    // still arrives over the CDC channel (e.g. the GUI's own reconnect
    // auto-refresh) must get a fast `Err` rather than hang `dispatch_request`
    // forever waiting on a reply nobody will send.
    static FILE_OP_STUB_HANDLE: task_runtime::task_handle::TaskHandle =
        task_runtime::task_handle::TaskHandle::new("FILE_OP_STUB");
    // Own split of the playback rings: this boot mode never runs alongside
    // `init_and_spawn`'s audio_client, so nothing else contends for either
    // half.
    let ((_playback_requests_tx, playback_requests_rx), (playback_replies_tx, _playback_replies_rx)) =
        split_playback_channels();
    spawner.spawn(
        crate::tasks::sd_card::file_op_stub_task(
            &FILE_OP_STUB_HANDLE,
            playback_requests_rx,
            playback_replies_tx,
        )
        .expect("Failed to create task"),
    );
}
