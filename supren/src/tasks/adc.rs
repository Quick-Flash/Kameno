/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core-1 analog stick sampler.

use core::sync::atomic::{Ordering, compiler_fence};
use embassy_rp::Peri;
use embassy_rp::adc::{Adc, Channel, Config};
use embassy_rp::dma;
use embassy_rp::pac;
use embassy_rp::peripherals::{ADC, DMA_CH3, PIN_26, PIN_27, PIN_28, PIN_29};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use pac::dma::vals::{DataSize, TransCountMode, TreqSel};
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

use crate::boards::get_cached_hardware_settings;

const CHANNEL_COUNT: usize = 4;
const SAMPLES_PER_AXIS: usize = 64;
const BLOCK_SAMPLES: usize = CHANNEL_COUNT * SAMPLES_PER_AXIS;
const RING_SAMPLES: usize = 1024;
const RING_BYTES: usize = RING_SAMPLES * core::mem::size_of::<u16>();
const RING_MASK: usize = RING_SAMPLES - 1;

#[repr(C, align(2048))]
struct SampleRing([u16; RING_SAMPLES]);

/// Latest filtered stick values. Array order: GPIO26, GPIO27, GPIO28, GPIO29.
/// Values are 12-bit ADC readings, averaged from 64 consecutive samples.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default)]
pub struct StickValues {
    pub values: [u16; CHANNEL_COUNT],
    pub normalized: [f32; CHANNEL_COUNT],
}

#[allow(dead_code)]
pub static STICK_VALUES: Signal<CriticalSectionRawMutex, StickValues> = Signal::new();

/// Samples four ADC channels at approximately 64 kS/s per channel, then
/// publishes one 64-sample average per channel.
#[embassy_executor::task]
pub async fn adc_task(
    _handle: &'static TaskHandle,
    adc_peripheral: Peri<'static, ADC>,
    dma_peripheral: Peri<'static, DMA_CH3>,
    pin26: Peri<'static, PIN_26>,
    pin27: Peri<'static, PIN_27>,
    pin28: Peri<'static, PIN_28>,
    pin29: Peri<'static, PIN_29>,
) {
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

    // Configure ADC round-robin FIFO: GPIO26, GPIO27, GPIO28, GPIO29.
    adc.cs().modify(|w| {
        w.set_ainsel(0);
        w.set_rrobin(0b1111);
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

    // ADC conversion takes 96 ADC clock cycles. Divider 186 gives roughly
    // 256 k conversions/sec aggregate, or 64 kS/s per channel.
    const ADC_DIVIDER: u16 = 186;

    adc.div().modify(|w| w.set_int(ADC_DIVIDER));

    // DMA_CH3: ADC FIFO -> aligned 2048-byte ring. TRIGGER_SELF reloads the
    // ring-length count and starts the next pass; ring_size wraps the write
    // address.
    dma_regs.read_addr().write_value(adc.fifo().as_ptr() as u32);
    dma_regs
        .write_addr()
        .write_value(ring.0.as_mut_ptr() as u32);
    dma_regs.trans_count().write(|w| {
        w.set_mode(TransCountMode::TRIGGER_SELF);
        w.set_count(RING_SAMPLES as u32);
    });
    dma_regs.ctrl_trig().write(|w| {
        w.set_treq_sel(TreqSel::ADC);
        w.set_data_size(DataSize::SIZE_HALFWORD);
        w.set_incr_read(false);
        w.set_incr_write(true);
        w.set_ring_size(RING_BYTES.trailing_zeros() as u8);
        w.set_ring_sel(true);
        w.set_chain_to(3);
        w.set_bswap(false);
        w.set_en(true);
    });
    compiler_fence(Ordering::SeqCst);
    adc.cs().modify(|w| w.set_start_many(true));

    let ring_base = ring.0.as_ptr() as usize;
    let mut consumed = 0usize;
    periodic_task!(handle = _handle, interval_us = 1000, {
        // DMA write address points at next destination. Acquire fence keeps
        // CPU reads after DMA writes visible on the bus.
        compiler_fence(Ordering::Acquire);
        let write_addr = dma.write_addr() as usize;
        let produced = (write_addr.wrapping_sub(ring_base) & (RING_BYTES - 1)) / 2;
        let available = produced.wrapping_sub(consumed) & RING_MASK;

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
