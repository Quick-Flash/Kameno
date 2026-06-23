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
    DMA_CH0, DMA_CH1, DMA_CH2, I2C0, I2C1, PIO0, PIO1, PIO2, UART0, UART1, USB,
};
use embassy_rp::pio::Pio;
use embassy_rp::pio_programs::ws2812::{PioWs2812, PioWs2812Program};
use embassy_rp::spi::{Config as SpiConfig, Spi};
use embassy_rp::uart::{BufferedUart, Config as UartConfig, DataBits, Parity, StopBits};
use embassy_rp::{bind_interrupts, dma, i2c, spi, uart, usb};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use static_cell::StaticCell;
pub const TWO_POS_SWITCH_MAX_COUNT: usize = 4;
pub const THREE_POS_SWITCH_MAX_COUNT: usize = 4;

#[allow(unused_imports)]
use supren_core::io::{
    Active, DfPlayerPins, DisplayPins, EncoderConfig, InputConfig, Mcp23017Pins, NeoPixelPins,
    RadioIOConfig, SwitchesConfig, ThreePosSwitchConfig, TrimButtonsConfig, TwoPosSwitchConfig,
    UIButtonsConfig,
};
use supren_settings_macros::extend_registry;
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::{define_cpu_monitor_task, spawn_all_tasks_core, spawn_task};

use crate::bus::{AnyI2c, AnySpiBus, AnyWs2812};
use crate::pin_pool::PinPool;
use crate::tasks::dfplayer::dfplayer_task;
use crate::tasks::display::display_task;
use crate::tasks::main_loop_task;
use crate::tasks::mcp23017::mcp23017_task;
use crate::tasks::neopixel::neopixel_task;
use crate::{define_storage_task, define_usb_task};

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
                    pin: u8 = 7 in 0..=32,
                    active: Active = Active::Low,
                },
                roll_down: InputConfig {
                    pin: u8 = 8 in 0..=32,
                    active: Active = Active::Low,
                },
                pitch_up: InputConfig {
                    pin: u8 = 9 in 0..=32,
                    active: Active = Active::Low,
                },
                pitch_down: InputConfig {
                    pin: u8 = 10 in 0..=32,
                    active: Active = Active::Low,
                },
                yaw_up: InputConfig {
                    pin: u8 = 11 in 0..=32,
                    active: Active = Active::Low,
                },
                yaw_down: InputConfig {
                    pin: u8 = 12 in 0..=32,
                    active: Active = Active::Low,
                },
                throttle_up: InputConfig {
                    pin: u8 = 13 in 0..=32,
                    active: Active = Active::Low,
                },
                throttle_down: InputConfig {
                    pin: u8 = 14 in 0..=32,
                    active: Active = Active::Low,
                },
            },
            switches: SwitchesConfig {
                two_pos: [TwoPosSwitchConfig; TWO_POS_SWITCH_MAX_COUNT = 4] {
                    pin: InputConfig {
                        pin: u8 = 15 step 1 in 0..=32,
                        active: Active = Active::Low,
                    },
                },
                three_pos: [ThreePosSwitchConfig; THREE_POS_SWITCH_MAX_COUNT = 4] {
                    high: InputConfig {
                        pin: u8 = (15 + TWO_POS_SWITCH_MAX_COUNT) as u8 step 2 in 0..=32,
                        active: Active = Active::Low,
                    },
                    low: InputConfig {
                        pin: u8 = (15 + TWO_POS_SWITCH_MAX_COUNT + 1) as u8 step 2 in 0..=32,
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
        },
        mcp23017: Mcp23017Pins {
            i2c: u8 = 1 in 0..=1, // 0 → I2C0 (sda12/scl13), 1 → I2C1 (sda2/scl3)
            inta: u8 = 5 in 0..=29,
            intb: u8 = 6 in 0..=29,
        },
        dfplayer: DfPlayerPins {
            uart: u8 = 0 in 0..=1, // 0 → UART0 (tx0/rx1), 1 → UART1 (tx26/rx27)
            busy: u8 = 8 in 0..=29,
        },
        neopixel: NeoPixelPins {
            pio: u8 = 0 in 0..=2, // 0 → PIO0, 1 → PIO1, 2 → PIO2
            data: u8 = 21 in 0..=29,
        },
    }
    registry {
        hardware_settings: HardwareSettings,
    }
}

pub const CORE0_TASK_LEN: usize = 7;
pub const CORE1_TASK_LEN: usize = 1;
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
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>, dma::InterruptHandler<DMA_CH1>, dma::InterruptHandler<DMA_CH2>;
    UART0_IRQ => uart::BufferedInterruptHandler<UART0>;
    UART1_IRQ => uart::BufferedInterruptHandler<UART1>;
    USBCTRL_IRQ => usb::InterruptHandler<USB>;
});

define_cpu_monitor_task!(task_count = TOTAL_TASKS, core_count = TOTAL_CORES);
pub static CPU_STATE: Signal<CriticalSectionRawMutex, CpuStats<TOTAL_TASKS, TOTAL_CORES>> =
    Signal::new();

define_usb_task!(usb = USB, irq = Irqs);
define_storage_task!();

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

/// Bind each listed pin as a typed `Option<Peri<PIN_n>>` local. Whichever consumer
/// claims it first (`bus.take()` or `neopixel.take()`) gets it; everything still
/// `Some` afterwards is swept into the GPIO pool. Keeping the token *typed* (not
/// erased) is what lets the neopixel feed it to `PioWs2812::new` without a fork.
macro_rules! pin_options {
    ($p:ident, [ $($name:ident => $pin:ident),+ $(,)? ]) => {
        $( let mut $name = Some($p.$pin); )+
    };
}

/// Claim a plain-GPIO `Output` from the pool: try the configured pin, else the
/// default. Panics only if both are already taken (a self-conflicting custom config) —
/// the stock config never conflicts because the defaults are distinct.
macro_rules! claim_output {
    ($pool:expr, $sel:expr, default $d:literal, $level:expr) => {
        Output::new(
            $pool
                .take($sel)
                .or_else(|| $pool.take($d))
                .expect("gpio pin pool exhausted (conflicting pin assignment)"),
            $level,
        )
    };
}

/// Claim a plain-GPIO `Input` from the pool. See [`claim_output`] for the fallback.
macro_rules! claim_input {
    ($pool:expr, $sel:expr, default $d:literal, $pull:expr) => {
        Input::new(
            $pool
                .take($sel)
                .or_else(|| $pool.take($d))
                .expect("gpio pin pool exhausted (conflicting pin assignment)"),
            $pull,
        )
    };
}

/// Select the WS2812 data pin from the typed `Option` tokens, for an already-built PIO
/// `common`/state-machine/program. Takes the configured pin if still available, else
/// falls back to the default token `$dopt` (PIN_21, never a bus pin so always free when
/// the neopixel runs before the pool sweep). Concrete (typed) pin → no fork needed.
macro_rules! ws2812_take_pin {
    ($variant:ident, $common:expr, $sm:expr, $dma:expr, $irq:expr, $prog:expr,
     $sel:expr, default $dopt:ident, [ $($lit:literal => $opt:ident),+ $(,)? ]) => {
        match $sel {
            $(
                $lit => match $opt.take() {
                    Some(__pin) => AnyWs2812::$variant(PioWs2812::new($common, $sm, $dma, $irq, __pin, $prog)),
                    None => AnyWs2812::$variant(PioWs2812::new($common, $sm, $dma, $irq,
                        $dopt.take().expect("neopixel default pin unavailable"), $prog)),
                },
            )+
            _ => AnyWs2812::$variant(PioWs2812::new($common, $sm, $dma, $irq,
                $dopt.take().expect("neopixel default pin unavailable"), $prog)),
        }
    };
}

/// Build the `AnyWs2812` for the selected PIO instance, then pick its data pin from the
/// shared typed-`Option` tokens. The candidate list is written once and reused across
/// all three PIO arms.
macro_rules! build_neopixel {
    ($p:ident, $irq:expr, $dma:ident, pio = $pio_sel:expr, data = $data_sel:expr,
     default $dopt:ident, [ $($lit:literal => $opt:ident),+ $(,)? ]) => {
        match $pio_sel {
            1 => {
                let Pio { mut common, sm0, .. } = Pio::new($p.PIO1, $irq);
                let program = PioWs2812Program::new(&mut common);
                ws2812_take_pin!(Pio1, &mut common, sm0, $p.$dma, $irq, &program,
                    $data_sel, default $dopt, [ $($lit => $opt),+ ])
            }
            2 => {
                let Pio { mut common, sm0, .. } = Pio::new($p.PIO2, $irq);
                let program = PioWs2812Program::new(&mut common);
                ws2812_take_pin!(Pio2, &mut common, sm0, $p.$dma, $irq, &program,
                    $data_sel, default $dopt, [ $($lit => $opt),+ ])
            }
            _ => {
                let Pio { mut common, sm0, .. } = Pio::new($p.PIO0, $irq);
                let program = PioWs2812Program::new(&mut common);
                ws2812_take_pin!(Pio0, &mut common, sm0, $p.$dma, $irq, &program,
                    $data_sel, default $dopt, [ $($lit => $opt),+ ])
            }
        }
    };
}

/// Sweep any still-unclaimed typed pin token (an idle bus instance's pin) into the
/// GPIO pool, erased to `AnyPin`. A pin a bus already took is `None` and skipped.
macro_rules! reclaim_into_pool {
    ($pool:expr, [ $($n:literal => $opt:ident),+ $(,)? ]) => {
        $( if let Some(__pin) = $opt.take() { $pool.insert($n, __pin.into()); } )+
    };
}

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

    // ── Display (ST7789 over SPI) ─────────────────────────────────────────
    let mut spi_config = SpiConfig::default();
    spi_config.frequency = 80_000_000;
    spi_config.phase = spi::Phase::CaptureOnFirstTransition;
    spi_config.polarity = spi::Polarity::IdleLow;
    let d = hw.display;
    let spi = match d.spi {
        1 => AnySpiBus::Spi1(Spi::new_txonly(
            p.SPI1,
            t10.take().unwrap(),
            t11.take().unwrap(),
            p.DMA_CH0,
            Irqs,
            spi_config,
        )),
        _ => AnySpiBus::Spi0(Spi::new_txonly(
            p.SPI0,
            t22.take().unwrap(),
            t23.take().unwrap(),
            p.DMA_CH0,
            Irqs,
            spi_config,
        )),
    };

    // ── MCP23017 (I2C) ────────────────────────────────────────────────────
    let mut i2c_config = I2cConfig::default();
    i2c_config.frequency = 1_000_000; // 1 MHz (Fast mode plus)
    let m = hw.mcp23017;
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

    // ── DFPlayer Mini (UART) ──────────────────────────────────────────────
    let mut uart_config = UartConfig::default();
    uart_config.baudrate = 9600;
    uart_config.data_bits = DataBits::DataBits8;
    uart_config.stop_bits = StopBits::STOP1;
    uart_config.parity = Parity::ParityNone;
    static DF_TX_BUF: StaticCell<[u8; 64]> = StaticCell::new();
    static DF_RX_BUF: StaticCell<[u8; 64]> = StaticCell::new();
    let df_tx_buf = &mut DF_TX_BUF.init([0; 64])[..];
    let df_rx_buf = &mut DF_RX_BUF.init([0; 64])[..];
    let f = hw.dfplayer;
    let uart = match f.uart {
        1 => BufferedUart::new(
            p.UART1,
            t26.take().unwrap(),
            t27.take().unwrap(),
            Irqs,
            df_tx_buf,
            df_rx_buf,
            uart_config,
        ),
        _ => BufferedUart::new(
            p.UART0,
            t0.take().unwrap(),
            t1.take().unwrap(),
            Irqs,
            df_tx_buf,
            df_rx_buf,
            uart_config,
        ),
    };

    // ── NeoPixel (WS2812 over PIO) ────────────────────────────────────────
    // Takes its data pin (any pin) as a *typed* token — typed so `PioWs2812::new`'s
    // `impl PioPin` bound is met without a fork. Runs before the pool sweep so it gets
    // first claim; a pin a bus is already driving (or a duplicate) falls back to PIN_21.
    // PioWs2812 keeps only the state machine + DMA, so `common`/`program` drop as locals.
    let n = hw.neopixel;
    let ws2812 = build_neopixel!(
        p, Irqs, DMA_CH1, pio = n.pio, data = n.data, default t21,
        [
            0 => t0, 1 => t1, 2 => t2, 3 => t3, 4 => t4, 5 => t5, 6 => t6, 7 => t7,
            8 => t8, 9 => t9, 10 => t10, 11 => t11, 12 => t12, 13 => t13, 14 => t14,
            15 => t15, 16 => t16, 17 => t17, 18 => t18, 19 => t19, 20 => t20, 21 => t21,
            22 => t22, 23 => t23, 24 => t24, 25 => t25, 26 => t26, 27 => t27, 28 => t28,
            29 => t29,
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
    let inta = claim_input!(gpio, m.inta, default 5, Pull::Up);
    let intb = claim_input!(gpio, m.intb, default 6, Pull::Up);
    let busy = claim_input!(gpio, f.busy, default 8, Pull::None);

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
                    tasks = [{ name = "MAIN_LOOP", task = main_loop_task() }]
                );
            });
        },
    );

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
                task = display_task(spi, cs, dc, reset)
            },
            {
                name = "MCP23017",
                task = mcp23017_task(i2c, inta, intb)
            },
            {
                name = "NEOPIXEL",
                task = neopixel_task(ws2812)
            },
            {
                name = "DFPLAYER",
                task = dfplayer_task(uart, busy)
            },
            {
                name = "USB",
                task = usb_task(p.USB, Irqs)
            },
            {
                name = "STORAGE",
                task = storage_task()
            },
        ]
    );
}
