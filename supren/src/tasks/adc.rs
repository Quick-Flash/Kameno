/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core-1 analog stick sampler.

use core::sync::atomic::{AtomicU32, Ordering, compiler_fence};
use embassy_rp::Peri;
use embassy_rp::adc::{Adc, Channel, Config};
use embassy_rp::dma;
use embassy_rp::pac;
use embassy_rp::peripherals::{ADC, DMA_CH3, PIN_26, PIN_27, PIN_28, PIN_29};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::Instant;
use pac::dma::vals::{DataSize, TransCountMode, TreqSel};
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

use crate::boards::get_cached_hardware_settings;

// 4 channels on the current RP2350A Feather board (PIN_26-29, ADC0-3). The
// planned RP2350B board exposes 8 (PIN_40-47, ADC0-7) — bump this to 8 and
// TARGET_SAMPLE_RATE_HZ to 62_500 (500 kS/s aggregate, the ADC's hardware
// ceiling, split 8 ways) once that board's pins are wired in; everything
// below scales off these two constants.
const CHANNEL_COUNT: usize = 4;
const SAMPLES_PER_AXIS: usize = 64;
const BLOCK_SAMPLES: usize = CHANNEL_COUNT * SAMPLES_PER_AXIS;
const RING_SAMPLES: usize = BLOCK_SAMPLES * 4;
const RING_BYTES: usize = RING_SAMPLES * core::mem::size_of::<u16>();
const RING_MASK: usize = RING_SAMPLES - 1;

const TARGET_SAMPLE_RATE_HZ: u32 = 64_000;

// clk_adc is the fixed 48 MHz USB/ADC reference clock, independent of
// clk_sys — the overclock preset doesn't affect this math. Per the DIV
// register's own doc ("Total period is 1 + INT + FRAC/256"), sample period
// in clk_adc cycles is `1 + ADC_DIVIDER` (FRAC left at 0); the hardware
// floors that period at 96 cycles regardless (one conversion's fixed cost),
// which is what makes 500 kS/s aggregate the ADC's absolute ceiling.
const ADC_CLOCK_HZ: u32 = 48_000_000;
const ADC_DIVIDER: u16 = (ADC_CLOCK_HZ / (TARGET_SAMPLE_RATE_HZ * CHANNEL_COUNT as u32) - 1) as u16;

#[repr(C, align(2048))]
struct SampleRing([u16; RING_SAMPLES]);

// The DMA ring-wrap (CTRL_TRIG.RING_SIZE, set from RING_BYTES below) only
// works if the buffer's actual alignment matches its size exactly — bumping
// CHANNEL_COUNT changes RING_BYTES, so `align(2048)` above must be bumped
// to match by hand (repr(align) needs a literal, it can't reference
// RING_BYTES directly). This catches a forgotten update at compile time
// instead of a silently-corrupted ring at runtime.
const _: () = assert!(core::mem::align_of::<SampleRing>() as usize == RING_BYTES);

/// Latest filtered stick values, one per ADC channel in channel order
/// (GPIO26, GPIO27, GPIO28, GPIO29 on the current 4-channel board).
/// Values are 12-bit ADC readings, averaged from SAMPLES_PER_AXIS consecutive
/// samples.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default)]
pub struct StickValues {
    pub values: [u16; CHANNEL_COUNT],
    pub normalized: [f32; CHANNEL_COUNT],
}

#[allow(dead_code)]
pub static STICK_VALUES: Signal<CriticalSectionRawMutex, StickValues> = Signal::new();

static ADC_DMA_OVERRUNS: AtomicU32 = AtomicU32::new(0);

pub fn adc_dma_overruns() -> u32 {
    ADC_DMA_OVERRUNS.load(Ordering::Relaxed)
}

fn newest_complete_block_start(produced: usize) -> usize {
    let completed_end = produced & !(BLOCK_SAMPLES - 1);
    completed_end.wrapping_sub(BLOCK_SAMPLES) & RING_MASK
}

/// Samples CHANNEL_COUNT ADC channels at TARGET_SAMPLE_RATE_HZ per channel,
/// then publishes one SAMPLES_PER_AXIS-sample average per channel.
#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn adc_task(
    _handle: &'static TaskHandle,
    adc_peripheral: Peri<'static, ADC>,
    dma_peripheral: Peri<'static, DMA_CH3>,
    pin26: Peri<'static, PIN_26>,
    pin27: Peri<'static, PIN_27>,
    pin28: Peri<'static, PIN_28>,
    pin29: Peri<'static, PIN_29>,
) -> impl Future<Output = ()> + Send {
    adc_task_impl(
        _handle,
        adc_peripheral,
        dma_peripheral,
        pin26,
        pin27,
        pin28,
        pin29,
    )
}

async fn adc_task_impl(
    _handle: &'static TaskHandle,
    adc_peripheral: Peri<'static, ADC>,
    dma_peripheral: Peri<'static, DMA_CH3>,
    pin26: Peri<'static, PIN_26>,
    pin27: Peri<'static, PIN_27>,
    pin28: Peri<'static, PIN_28>,
    pin29: Peri<'static, PIN_29>,
) {
    // SAFETY: task wrapper return type proves complete future is Send.
    unsafe { embassy_executor::raw::release_boot_pin().await };

    // Keep Embassy's ADC setup for peripheral reset and analog pin setup. DMA
    // then runs continuously through the RP2350 PAC because Embassy's public
    // ADC transfer API is finite-buffer only.
    let _adc = Adc::new(adc_peripheral, crate::Irqs, Config::default());
    let dma = dma::Channel::new(dma_peripheral, crate::Irqs);
    let _channels = [
        Channel::new_pin(pin26, embassy_rp::gpio::Pull::None),
        Channel::new_pin(pin27, embassy_rp::gpio::Pull::None),
        Channel::new_pin(pin28, embassy_rp::gpio::Pull::None),
        Channel::new_pin(pin29, embassy_rp::gpio::Pull::None),
    ];
    let mut ring = SampleRing([0; RING_SAMPLES]);

    let adc = pac::ADC;
    let dma_regs = dma.regs();

    // Configure ADC round-robin FIFO over channels 0..CHANNEL_COUNT.
    adc.cs().modify(|w| {
        w.set_ainsel(0);
        w.set_rrobin((1u16 << CHANNEL_COUNT) - 1);
        w.set_err_sticky(true);
        w.set_start_many(false);
    });
    while !adc.cs().read().ready() {}
    while !adc.fcs().read().empty() {
        adc.fifo().read();
    }
    adc.fcs().write(|w| {
        w.set_thresh(1);
        w.set_dreq_en(true);
        w.set_shift(false);
        w.set_en(true);
        w.set_err(false);
    });

    adc.div().modify(|w| w.set_int(ADC_DIVIDER));

    // DMA_CH3: ADC FIFO -> aligned 2048-byte ring. ENDLESS never decrements
    // the count and never triggers another channel; ring_size wraps the
    // write address. RP DMA disables chaining by pointing CHAIN_TO back at
    // this channel. Leaving its reset value of zero would trigger DMA_CH0 if
    // this transfer ever completed.
    dma_regs.read_addr().write_value(adc.fifo().as_ptr() as u32);
    dma_regs
        .write_addr()
        .write_value(ring.0.as_mut_ptr() as u32);
    dma_regs.trans_count().write(|w| {
        w.set_mode(TransCountMode::ENDLESS);
        w.set_count(RING_SAMPLES as u32);
    });
    dma_regs.ctrl_trig().write(|w| {
        w.set_treq_sel(TreqSel::ADC);
        w.set_data_size(DataSize::SIZE_HALFWORD);
        w.set_incr_read(false);
        w.set_incr_write(true);
        w.set_chain_to(3);
        w.set_ring_size(RING_BYTES.trailing_zeros() as u8);
        w.set_ring_sel(true);
        w.set_bswap(false);
        w.set_en(true);
    });
    compiler_fence(Ordering::SeqCst);
    adc.cs().modify(|w| w.set_start_many(true));

    let ring_base = ring.0.as_ptr() as usize;
    let mut consumed = 0usize;
    let mut last_produced = 0usize;
    let mut last_observed_at = Instant::now();
    // One complete block arrives every millisecond. The ADC task now runs on
    // its high-priority RP interrupt executor, so timer polling need not wake
    // four times per block and inflate scheduler load.
    periodic_task!(handle = _handle, interval_us = 1000, {
        // DMA write address points at next destination. Acquire fence keeps
        // CPU reads after DMA writes visible on the bus.
        compiler_fence(Ordering::Acquire);
        let write_addr = dma.write_addr() as usize;
        let produced = (write_addr.wrapping_sub(ring_base) & (RING_BYTES - 1)) / 2;
        let now = Instant::now();
        let advanced = produced.wrapping_sub(last_produced) & RING_MASK;
        let unread_before = last_produced.wrapping_sub(consumed) & RING_MASK;
        let free_before = RING_SAMPLES - unread_before - 1;
        let full_ring_us = (RING_SAMPLES as u64 * 1_000_000)
            .div_ceil(u64::from(TARGET_SAMPLE_RATE_HZ) * CHANNEL_COUNT as u64);

        if now.duration_since(last_observed_at).as_micros() >= full_ring_us
            || advanced > free_before
        {
            ADC_DMA_OVERRUNS.fetch_add(1, Ordering::Relaxed);
            // DMA has overwritten unread samples. Resume from newest complete
            // block; old modulo cursor no longer identifies valid history.
            consumed = newest_complete_block_start(produced);
        }
        last_produced = produced;
        last_observed_at = now;

        let mut available = produced.wrapping_sub(consumed) & RING_MASK;

        // Stick state wants newest complete average. After one delayed poll,
        // consuming one old block per 1 ms tick can never catch 1 ms/block
        // producer, permanently spending ring headroom. Drop stale complete
        // blocks and resume at newest one; partial DMA block remains untouched.
        if available >= BLOCK_SAMPLES * 2 {
            consumed = newest_complete_block_start(produced);
            available = BLOCK_SAMPLES;
        }

        if available >= BLOCK_SAMPLES {
            let mut sums = [0u32; CHANNEL_COUNT];
            for offset in 0..BLOCK_SAMPLES {
                let index = (consumed + offset) & RING_MASK;
                let sample = unsafe { core::ptr::read_volatile(ring.0.as_ptr().add(index)) };
                sums[offset % CHANNEL_COUNT] += u32::from(sample);
            }
            consumed = (consumed + BLOCK_SAMPLES) & RING_MASK;
            let values =
                core::array::from_fn(|index| (sums[index] / SAMPLES_PER_AXIS as u32) as u16);
            STICK_VALUES.signal(StickValues {
                values,
                normalized: get_cached_hardware_settings().sticks.normalize(values),
            });
        }
    });
}
