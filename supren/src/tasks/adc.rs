/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core-1 analog stick sampler.

use core::sync::atomic::{AtomicU32, Ordering, compiler_fence};
use embassy_rp::Peri;
use embassy_rp::adc::{Adc, Async, Channel, Config};
use embassy_rp::dma;
use embassy_rp::pac;
use embassy_rp::peripherals::{ADC, DMA_CH3, PIN_26, PIN_27, PIN_28, PIN_29};
use embassy_rp::spinlock_mutex::SpinlockRawMutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::Instant;
use pac::dma::vals::{DataSize, TransCountMode, TreqSel};
use static_cell::StaticCell;
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

use crate::boards::get_cached_hardware_settings;

// 4 channels on the current RP2350A Feather board (PIN_26-29, ADC0-3). The
// planned RP2350B board exposes 8 (PIN_40-47, ADC0-7) — bump this to 8 and
// TARGET_SAMPLE_RATE_HZ to 62_500 (500 kS/s aggregate, the ADC's hardware
// ceiling, split 8 ways) once that board's pins are wired in; everything
// below scales off these two constants.
use supren_core::adc_ring::{
    ADC_DIVIDER, BLOCK_SAMPLES, CHANNEL_COUNT, RING_MASK, RING_SAMPLES, SAMPLES_PER_AXIS,
    SampleBlock, SequencedBlock, copy_is_valid, newest_complete_block_start, select_block,
};
const RING_BYTES: usize = RING_SAMPLES * core::mem::size_of::<u16>();

#[repr(C, align(1024))]
struct SampleRing([u16; RING_SAMPLES]);

// The DMA ring-wrap (CTRL_TRIG.RING_SIZE, set from RING_BYTES below) only
// works if the buffer's actual alignment matches its size exactly — bumping
// CHANNEL_COUNT or adc_ring::RING_SAMPLES changes RING_BYTES, so
// `align(1024)` above must be bumped to match by hand (repr(align) needs a
// literal, it can't reference RING_BYTES directly). This catches a
// forgotten update at compile time instead of a silently-corrupted ring at
// runtime.
const _: () = assert!(core::mem::align_of::<SampleRing>() as usize == RING_BYTES);

/// Latest filtered stick values, one per ADC channel in channel order
/// (GPIO26, GPIO27, GPIO28, GPIO29 on the current 4-channel board).
/// Values are 12-bit ADC readings, averaged from SAMPLES_PER_AXIS consecutive
/// samples.
#[derive(Clone, Copy, Debug, Default)]
pub struct StickValues {
    pub values: [u16; CHANNEL_COUNT],
    pub normalized: [f32; CHANNEL_COUNT],
}

// Tried a dedicated hardware spinlock here (same reasoning as SAMPLE_BLOCK
// below: ~1kHz publish rate, same class of hot path) — measured DIAG data
// under identical conditions instead showed a real regression (core_total
// up ~30pm, display fps dropped 45->34) with no identified mechanism.
// Reverted pending a clean isolated re-test; don't retry without one.
pub static STICK_VALUES: Signal<CriticalSectionRawMutex, StickValues> = Signal::new();

static ADC_DMA_OVERRUNS: AtomicU32 = AtomicU32::new(0);

pub fn adc_dma_overruns() -> u32 {
    ADC_DMA_OVERRUNS.load(Ordering::Relaxed)
}

// Overwrite-latest, not a queue: this device must emit stick reports on a
// rigid 1kHz cadence, so a worker that falls behind must skip straight to
// the newest sample, never work through a backlog of increasingly stale
// ones. A FIFO here would trade "never miss a block" for "sometimes report
// stale positions late" — wrong tradeoff for a fixed-rate command stream.
// `Signal` already gives exactly this: publishing overwrites whatever the
// worker hasn't consumed yet, and the worker always wakes to the latest.
//
// Dedicated hardware spinlock (SIO spinlock 0, unused elsewhere) instead of
// CriticalSectionRawMutex: this is now the single hottest handoff in the
// firmware (1kHz, two lock acquisitions per block), and the shared global
// spinlock measurably dragged up unrelated tasks (MCP23017, SD_CARD) when
// this ran on it — see DIAG comparison in the ADC overwrite-latest change.
// Also placed in a dedicated, non-striped bank (see memory.x / RING's own
// doc comment above) for the same reason: same class of change already
// helped this exact handoff once (the spinlock), so it's worth an isolated
// DIAG A/B — but note STICK_VALUES right above tried the *identical*
// "give it a dedicated resource" idea and regressed for no identified
// reason, so don't trust this without measuring it.
#[unsafe(link_section = ".sram9")]
static SAMPLE_BLOCK: Signal<SpinlockRawMutex<0>, SequencedBlock> = Signal::new();
static ADC_STALE_BLOCKS: AtomicU32 = AtomicU32::new(0);
// Counts a sample overwritten before the worker ever read it — i.e. an
// input sample that got skipped, not "lost" data needing recovery. Nonzero
// under load is expected and fine; it's the visible cost of never buffering.
// Worker counts sequence gaps on reception; pending overwrites appear then.
static ADC_HANDOFF_DROPS: AtomicU32 = AtomicU32::new(0);

pub fn adc_stale_blocks() -> u32 {
    ADC_STALE_BLOCKS.load(Ordering::Relaxed)
}

pub fn adc_handoff_drops() -> u32 {
    ADC_HANDOFF_DROPS.load(Ordering::Relaxed)
}

pub struct AdcSampler {
    // Keep peripheral owners alive for the lifetime of the endless DMA stream.
    _adc: Adc<'static, Async>,
    dma: dma::Channel<'static>,
    _channels: [Channel<'static>; CHANNEL_COUNT],
    ring: &'static mut SampleRing,
}

/// Initialize on core 1 in thread mode, before enabling the ADC executor.
/// All peripheral setup and readiness waits remain outside interrupt polls.
pub fn init_adc(
    adc_peripheral: Peri<'static, ADC>,
    dma_peripheral: Peri<'static, DMA_CH3>,
    pin26: Peri<'static, PIN_26>,
    pin27: Peri<'static, PIN_27>,
    pin28: Peri<'static, PIN_28>,
    pin29: Peri<'static, PIN_29>,
) -> AdcSampler {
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
    // Dedicated, non-striped bank (see memory.x): this ring is written
    // continuously by the ADC's own DMA channel and read periodically by
    // the CPU here. Giving it a bank nothing else lives in removes
    // contention with every *other* subsystem's DMA traffic (audio I2S, SD
    // SPI, display, USB) during that read — a plausible contributor to the
    // residual max-poll-duration jitter RAM-residency alone didn't close
    // (see docs/smp-adc-validation.md). Needs a real DIAG A/B to confirm,
    // same as every other placement change this project has made.
    #[unsafe(link_section = ".sram8")]
    static RING: StaticCell<SampleRing> = StaticCell::new();
    let ring = RING.init(SampleRing([0; RING_SAMPLES]));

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
    AdcSampler {
        _adc,
        dma,
        _channels,
        ring,
    }
}

/// The actual per-millisecond hot path: DMA cursor check plus at most one
/// 512-byte copy. Forced into RAM (`.data.ramfunc`, copied from flash by
/// `cortex-m-rt` at boot alongside `.data` — same technique already used
/// for `TaskHandle::update_stats`/`task_id` and `radio_io.rs`) rather than
/// executing from flash via the shared XIP cache: measured poll-duration
/// spikes (199-371us against a 50us target) correlated consistently with
/// lower XIP cache hit rates from cross-core contention (confirmed via the
/// RP2350's `XIP_CTRL` hit/access counters — see docs/smp-adc-validation.md).
/// RAM residency removes that dependency entirely instead of just reducing
/// its odds. `#[inline(never)]` keeps this a real function so it actually
/// lands in its own linker section rather than being folded back into
/// `adc_task`'s (flash-resident) body.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
fn adc_poll_once(
    dma: &dma::Channel<'static>,
    ring: &SampleRing,
    ring_base: usize,
    consumed: &mut usize,
    last_produced: &mut usize,
    last_observed_at: &mut Instant,
    sequence: &mut u32,
) {
    // DMA write address points at next destination. Acquire fence keeps
    // CPU reads after DMA writes visible on the bus.
    compiler_fence(Ordering::Acquire);
    let now = Instant::now();
    let write_addr = dma.write_addr() as usize;
    let produced = (write_addr.wrapping_sub(ring_base) & (RING_BYTES - 1)) / 2;
    let selected = select_block(
        *consumed,
        *last_produced,
        produced,
        now.duration_since(*last_observed_at).as_micros(),
    );
    if selected.overrun {
        ADC_DMA_OVERRUNS.fetch_add(1, Ordering::Relaxed);
    }
    ADC_STALE_BLOCKS.fetch_add(selected.stale_blocks, Ordering::Relaxed);
    *last_produced = produced;
    *last_observed_at = now;

    if let Some(start) = selected.start {
        let copy_started = now;
        let mut samples = [0u16; BLOCK_SAMPLES];
        for (offset, sample) in samples.iter_mut().enumerate() {
            let index = (start + offset) & RING_MASK;
            // DMA owns the ring. Read each sample once into CPU-owned storage.
            *sample = unsafe { core::ptr::read_volatile(ring.0.as_ptr().add(index)) };
        }
        compiler_fence(Ordering::SeqCst);
        let after_observed_at = Instant::now();
        let after = (dma.write_addr() as usize).wrapping_sub(ring_base) & (RING_BYTES - 1);
        let after = after / 2;
        if !copy_is_valid(
            start,
            produced,
            after,
            Instant::now().duration_since(copy_started).as_micros(),
        ) {
            ADC_DMA_OVERRUNS.fetch_add(1, Ordering::Relaxed);
            *consumed = newest_complete_block_start(after);
            *last_produced = after;
            *last_observed_at = after_observed_at;
        } else {
            *consumed = (start + BLOCK_SAMPLES) & RING_MASK;
            *sequence = sequence.wrapping_add(1);
            SAMPLE_BLOCK.signal(SequencedBlock {
                sequence: *sequence,
                samples,
            });
        }
    }
}

/// Core-affine IRQ service: one cursor check and at most one 512-byte copy.
/// No settings, filtering, floating point, logging, or hardware readiness waits.
#[embassy_executor::task]
pub async fn adc_task(_handle: &'static TaskHandle, sampler: AdcSampler) {
    let AdcSampler {
        _adc,
        dma,
        _channels,
        ring,
    } = sampler;
    let ring_base = ring.0.as_ptr() as usize;
    pac::ADC.cs().modify(|w| w.set_start_many(true));
    let mut sequence = 0u32;
    let mut consumed = 0usize;
    let mut last_produced = 0usize;
    let mut last_observed_at = Instant::now();

    // One complete block arrives every millisecond. The ADC task now runs on
    // its high-priority RP interrupt executor, so timer polling need not wake
    // four times per block and inflate scheduler load.
    periodic_task!(handle = _handle, interval_us = 1000, {
        adc_poll_once(
            &dma,
            ring,
            ring_base,
            &mut consumed,
            &mut last_produced,
            &mut last_observed_at,
            &mut sequence,
        );
    });
}

/// Worker owns averaging, calibration/settings access, and publication.
///
/// Tried pinning this to its spawning core (core1, alongside SD_CARD) to
/// kill its near-100%-of-wakes migration rate — measured DIAG data instead:
/// migrations did go to 0 and this task's own cpu_pm dropped ~1pp, but
/// concentrating SD_CARD + ADC + this task permanently on core1 (vs.
/// sharing this task's load across both cores via migration) measurably
/// worsened AUDIO_PLAYBACK's worst-case scheduling latency (max_late_us
/// 3-4x higher, consistently, across repeated captures) and coincided with
/// a steadily climbing audio_underruns_total. Reverted: an inaudible ~1pp
/// CPU saving isn't worth trading for audible underruns. Migrating stays
/// the better trade here until core1's other residents get lighter.
/// Sums each channel's `SAMPLES_PER_AXIS` samples and averages. This is the
/// actual CPU-heavy part of every `adc_process_task` iteration (256 loop
/// iterations, ~1kHz) — pulled out as its own sync (no `.await`) function
/// so it can be forced into RAM, same reasoning and pattern as
/// `adc_poll_once` above: this runs often enough, at a fixed high rate, to
/// be sensitive to which XIP flash-cache line it happens to land in, and a
/// real hardware DIAG capture confirmed this exact task regressing from an
/// unrelated flash-layout shift elsewhere in the binary. Unlike extracting
/// an *async* handler (proven to backfire on `dispatch_request` — the
/// extracted Future still needs its own state-machine slot), a plain sync
/// function has no such cost.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
fn average_block(samples: &SampleBlock) -> [u16; CHANNEL_COUNT] {
    let mut sums = [0u32; CHANNEL_COUNT];
    for (offset, sample) in samples.iter().enumerate() {
        sums[offset % CHANNEL_COUNT] += u32::from(*sample);
    }
    core::array::from_fn(|index| (sums[index] / SAMPLES_PER_AXIS as u32) as u16)
}

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn adc_process_task(handle: &'static TaskHandle) -> impl Future<Output = ()> + Send {
    async move {
        // SAFETY: the complete future is Send; it owns no hardware endpoint.
        unsafe { embassy_executor::raw::release_boot_pin().await };
        let mut previous_sequence = 0;
        loop {
            let block = SAMPLE_BLOCK.wait().await;
            let skipped = block.skipped_since(&mut previous_sequence);
            if skipped != 0 {
                ADC_HANDOFF_DROPS.fetch_add(skipped, Ordering::Relaxed);
            }
            let values = average_block(&block.samples);
            STICK_VALUES.signal(StickValues {
                values,
                normalized: get_cached_hardware_settings().sticks.normalize(values),
            });
            handle.update_stats();
        }
    }
}
