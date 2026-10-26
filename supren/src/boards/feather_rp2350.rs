/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_executor::Spawner;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::i2c::{Config as I2cConfig, I2c};
// Only types named directly (in `bind_interrupts!` and the neopixel/usb task macros)
// are imported here. The runtime pin matches reach pins as fields of `p`
// (`p.PIN_22`, `p.SPI0`, …), which needs no type import.
use embassy_rp::dma;
use embassy_rp::pio::Pio;
use embassy_rp::pio_programs::spi::Spi as PioSpi;
use embassy_rp::pio_programs::ws2812::{PioWs2812, PioWs2812Program};
use embassy_rp::pwm::Pwm;
pub const TWO_POS_SWITCH_MAX_COUNT: usize = 4;
/// 3, not 4 — freed up one three-position switch's worth of bits (2 bits) so
/// the 6 new face/start/back buttons (`ui.a/b/x/y/start/back`, pins 7-12,
/// placed right after up/down/left/right/center/encoder) still fit inside
/// Physical capacity is 32 MCP GPIO inputs. Calibration enforces
/// `two_pos + 2 * three_pos <= 11`, so four three-position switches fit
/// when at most three two-position switches are selected.
pub const THREE_POS_SWITCH_MAX_COUNT: usize = 4;

#[allow(unused_imports)]
use supren_core::io::{
    Active, DisplayPins, EncoderConfig, InputConfig, Mcp23017Pins, NeoPixelPins, RadioIOConfig,
    StickAxisCalibration, StickCalibration, SwitchesConfig, ThreePosSwitchConfig,
    TrimButtonsConfig, TwoPosSwitchConfig, UIButtonsConfig,
};
use supren_core::settings::{ArmSwitch, CrsfBaud};
use supren_settings_macros::extend_registry;

use crate::bus::{AnyI2c, AnyPioSm, AnyWs2812};
use crate::driver::pio_i2s::PioI2sRing;
use crate::driver::pio_spi;
use crate::driver::pio_spi::PioDisplay;
use crate::pin_pool::PinPool;
use crate::platform::crsf_rp2350::{Alarm, RpCrsf};
use crate::platform::rp2350::{Irqs, initialize_storage};
use crate::runtime::radio_profile::{
    AdcResources, AudioResources, DisplayResources, MassStorageResources, Mcp23017Resources,
    NormalResources, Rm2Resources, SdResources, run_mass_storage, run_normal,
};
use crate::tasks::display::backlight_config;
use crate::ws2812_take_pin;
use crate::{build_backlight, claim_input, claim_output, pin_options, reclaim_into_pool};

pub struct CrsfAlarm;
impl Alarm for CrsfAlarm {
    const TIMER: embassy_rp::pac::timer::Timer = embassy_rp::pac::TIMER0;
    const NUMBER: usize = 1;
    const IRQ: embassy_rp::interrupt::Interrupt = embassy_rp::interrupt::Interrupt::TIMER0_IRQ_1;
}
pub type CrsfTransport = RpCrsf<embassy_rp::peripherals::UART0, CrsfAlarm>;
#[allow(non_snake_case)]
#[supren_no_panic::no_panic]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.ramfunc")]
unsafe extern "C" fn TIMER0_IRQ_1() {
    CrsfTransport::on_interrupt();
}
pub fn start_crsf_deadlines_on_core(core: u8) {
    // This board uses core 1. Other boards may select a different IRQ core.
    if core == 1 {
        CrsfTransport::start_deadlines(crate::tasks::crsf::init_tx_deadline());
    }
}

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
            two_pos_count: u8 = 0 in 0..=4,
            three_pos_count: u8 = 0 in 0..=4,
            switches: SwitchesConfig {
                two_pos: [TwoPosSwitchConfig; TWO_POS_SWITCH_MAX_COUNT = 4] {
                    pin: InputConfig {
                        pin: u8 = 21 step 1 in 0..=32,
                        active: Active = Active::Low,
                    },
                },
                three_pos: [ThreePosSwitchConfig; THREE_POS_SWITCH_MAX_COUNT = 4] {
                    high: InputConfig {
                        pin: u8 = 25 step 2 in 0..=31,
                        active: Active = Active::Low,
                    },
                    low: InputConfig {
                        // Defaults only; calibration replaces enabled inputs.
                        pin: u8 = 24 step 2 in 0..=31,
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
    // ExpressLRS link. Own entity so a new field never resets calibration.
    pub struct ElrsSettings {
        baud: CrsfBaud = CrsfBaud::Baud1870k,
        arm_switch: ArmSwitch = ArmSwitch::None,
    }
    // Battery sense on ADS7830 CH0. Own entity for the same reason.
    pub struct BatterySettings {
        // Battery volts per ADC-pin volt, x1000. Equal divider resistors = 2000.
        voltage_scale: u16 = 2000 in 2000..=4000 by 1,
        // PT1 filter time constant.
        filter_time_s: u8 = 10 in 1..=60,
    }
    registry {
        hardware_settings: HardwareSettings,
        elrs_settings: ElrsSettings,
        battery_settings: BatterySettings,
    }
}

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
    run_normal(spawner, build_normal_resources(p).await);
}

/// Essential PIO hardware failed before any radio tasks started. Retain no
/// extra async state; leave boot stopped, sleeping between interrupts.
fn pio_setup_failed(error: crate::driver::PioSetupError) -> ! {
    defmt::error!("PIO setup failed: {:?}", error);
    loop {
        cortex_m::asm::wfi();
    }
}

/// Builds Feather's normal-mode hardware resources after settings load.
async fn build_normal_resources(p: embassy_rp::Peripherals) -> NormalResources {
    initialize_storage(p.FLASH, p.DMA_CH2).await;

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

    // ExpressLRS UART0: GPIO0 TX → module RX, GPIO1 RX ← module TX. Configured
    // here so core 1's send interrupt never touches an unclocked UART.
    let crsf = CrsfTransport::new(
        p.UART0,
        t0.take().unwrap(),
        t1.take().unwrap(),
        p.DMA_CH8,
        Irqs,
        get_cached_elrs_settings().baud.hz(),
    )
    .expect("CRSF backend already initialized");

    // Reserve ADC pins before reclaiming remaining GPIO tokens into pool.
    let adc_pin26 = t26.take().unwrap();
    let adc_pin27 = t27.take().unwrap();
    let adc_pin28 = t28.take().unwrap();
    let adc_pin29 = t29.take().unwrap();

    let i2s = Some({
        let Pio {
            mut common, sm0, ..
        } = Pio::new(p.PIO1, Irqs);
        match PioI2sRing::new::<_, 44_100, 16>(
            &mut common,
            sm0,
            p.DMA_CH5,
            Irqs,
            t18.take().unwrap(),
            t16.take().unwrap(),
            t17.take().unwrap(),
        ) {
            Ok(i2s) => i2s,
            Err(error) => pio_setup_failed(error),
        }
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

    macro_rules! configure_display_spi {
        ($common:expr, $sm:expr) => {{
            if let Err(error) = pio_spi::configure_sm::<_, _, 60_000_000>(
                $common,
                $sm,
                spi0_clk.expect("SPI0 CLK"),
                spi0_mosi.expect("SPI0 MOSI"),
            ) {
                pio_setup_failed(error);
            }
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

    NormalResources {
        usb: p.USB,
        display: DisplayResources {
            display: disp,
            backlight: backlight_pwm,
        },
        mcp23017: Mcp23017Resources {
            i2c,
            inta,
            intb,
            inta2,
            intb2,
        },
        neopixel: ws2812,
        audio: AudioResources { i2s },
        sd: SdResources {
            spi: sd_spi,
            cs: audio_cs,
        },
        adc: AdcResources {
            adc: p.ADC,
            dma: p.DMA_CH3,
            pin26: adc_pin26,
            pin27: adc_pin27,
            pin28: adc_pin28,
            pin29: adc_pin29,
        },
        rm2: Rm2Resources {
            pio: Some(p.PIO2),
            dio: rm2_dio,
            clk: rm2_clk,
            dma: Some(p.DMA_CH4),
            power: rm2_reg_on,
            cs: rm2_cs,
        },
        crsf,
        core1: p.CORE1,
    }
}

/// Mass-storage boot mode: a small, standalone task set with no
/// audio/display/game tasks at all, so there's no possibility of touching
/// the audio/I2S path while acting as a USB drive. Deliberately NOT built
/// from `init_and_spawn` (see the plan this implements) — MSC mode needs
/// only the SD SPI pins and the USB peripheral, none of the runtime
/// hardware-settings/PinPool machinery the normal boot path needs.
///
/// Shared runtime spawns bare tasks, avoiding normal-mode task accounting.
pub async fn init_and_spawn_mass_storage(spawner: Spawner, p: embassy_rp::Peripherals) {
    run_mass_storage(spawner, build_mass_storage_resources(p).await).await;
}

/// Builds Feather's mass-storage USB and SD resources.
async fn build_mass_storage_resources(p: embassy_rp::Peripherals) -> MassStorageResources {
    initialize_storage(p.FLASH, p.DMA_CH2).await;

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

    MassStorageResources {
        usb: p.USB,
        sd_spi,
        sd_cs,
    }
}
