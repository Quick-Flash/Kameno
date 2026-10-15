/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fixed two-block ADC ring bookkeeping, independent of hardware registers.

pub const CHANNEL_COUNT: usize = 4;
pub const SAMPLES_PER_AXIS: usize = 64;
pub const BLOCK_SAMPLES: usize = CHANNEL_COUNT * SAMPLES_PER_AXIS;
/// Four blocks: one DMA block, one CPU copy block, and two blocks of timing
/// slack for service-timer jitter around block boundaries.
pub const RING_SAMPLES: usize = BLOCK_SAMPLES * 4;
pub type SampleBlock = [u16; BLOCK_SAMPLES];
/// Sequence travels with samples, so overwrite accounting cannot race reception.
/// Producer starts at one; consumer starts with previous sequence zero.
pub struct SequencedBlock {
    pub sequence: u32,
    pub samples: SampleBlock,
}

impl SequencedBlock {
    pub fn skipped_since(&self, previous: &mut u32) -> u32 {
        let skipped = self.sequence.wrapping_sub(*previous).wrapping_sub(1);
        *previous = self.sequence;
        skipped
    }
}

pub const RING_MASK: usize = RING_SAMPLES - 1;
pub const TARGET_SAMPLE_RATE_HZ: u32 = 64_000;
pub const ADC_CLOCK_HZ: u32 = 48_000_000;
/// Cycles per sample in 1/256 units. The ADC takes `1 + INT + FRAC/256`
/// cycles, so the fraction makes one block exactly 1 ms: an integer-only
/// divider ran 0.27% fast and dropped a stale block every ~375 ms, a skipped
/// stick sample on 1 kHz CRSF output.
const DIV_X256: u32 = (ADC_CLOCK_HZ as u64 * 256
    / (TARGET_SAMPLE_RATE_HZ as u64 * CHANNEL_COUNT as u64)) as u32
    - 256;
pub const ADC_DIVIDER: u16 = (DIV_X256 >> 8) as u16;
pub const ADC_DIVIDER_FRAC: u8 = DIV_X256 as u8;
// Use actual integer divider, rounded down: a full lap must not hide below timeout.
pub const FULL_RING_US: u64 =
    RING_SAMPLES as u64 * (ADC_DIVIDER as u64 + 1) * 1_000_000 / ADC_CLOCK_HZ as u64;

pub struct BlockSelection {
    pub start: Option<usize>,
    pub overrun: bool,
    pub stale_blocks: u32,
}

pub fn newest_complete_block_start(produced: usize) -> usize {
    (produced & !(BLOCK_SAMPLES - 1)).wrapping_sub(BLOCK_SAMPLES) & RING_MASK
}

/// Consume one block per service tick; discard only excess backlog on a
/// real overrun (`stale_blocks` is always 0 at the current `RING_SAMPLES =
/// BLOCK_SAMPLES * 2` — see that const's doc comment). A modulo cursor
/// alone cannot detect a full lap, so elapsed observation time must also
/// participate in loss checks.
pub fn select_block(
    consumed: usize,
    last_produced: usize,
    produced: usize,
    elapsed_us: u64,
) -> BlockSelection {
    let advanced = produced.wrapping_sub(last_produced) & RING_MASK;
    let unread_before = last_produced.wrapping_sub(consumed) & RING_MASK;
    let overrun = elapsed_us >= FULL_RING_US || advanced > RING_SAMPLES - unread_before - 1;
    let available = produced.wrapping_sub(consumed) & RING_MASK;
    let stale_blocks = if overrun {
        0
    } else {
        (available / BLOCK_SAMPLES).saturating_sub(2) as u32
    };
    BlockSelection {
        start: if overrun {
            Some(newest_complete_block_start(produced))
        } else if available >= BLOCK_SAMPLES {
            Some((consumed + stale_blocks as usize * BLOCK_SAMPLES) & RING_MASK)
        } else {
            None
        },
        overrun,
        stale_blocks,
    }
}

/// Reject copies whose source could have been overwritten during preemption.
/// `elapsed_us` starts before reading the initial DMA cursor.
pub fn copy_is_valid(start: usize, produced: usize, after: usize, elapsed_us: u64) -> bool {
    let advanced = after.wrapping_sub(produced) & RING_MASK;
    let headroom = RING_SAMPLES - (produced.wrapping_sub(start) & RING_MASK);
    elapsed_us < FULL_RING_US && advanced < headroom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_uses_actual_divider_instead_of_requested_sample_rate() {
        assert_eq!(ADC_DIVIDER, 186);
        assert_eq!(ADC_DIVIDER_FRAC, 128);
        // 1 + 186.5 cycles per sample → exactly 1000 blocks/s.
        assert_eq!(
            ADC_CLOCK_HZ as u64 * 256 / ((256 + DIV_X256 as u64) * BLOCK_SAMPLES as u64),
            1000
        );
        assert_eq!(FULL_RING_US, 3989);
        assert!(!copy_is_valid(0, 256, 256, 3990));
    }

    #[test]
    fn partial_block_waits_then_completed_block_is_consumed() {
        assert!(select_block(0, 0, 255, 999).start.is_none());
        let next = select_block(0, 0, 256, 999);
        assert_eq!(next.start, Some(0));
        assert_eq!(next.stale_blocks, 0);
        assert!(!next.overrun);
    }

    #[test]
    fn backlog_across_wrap_discards_only_stale_blocks() {
        let next = select_block(256, 500, 10, 1000);
        assert_eq!(next.start, Some(512));
        assert_eq!(next.stale_blocks, 1);
        assert!(!next.overrun);
    }

    #[test]
    fn full_lap_with_unchanged_cursor_is_loss_not_stale_drop() {
        let next = select_block(0, 10, 10, FULL_RING_US);
        assert!(next.overrun);
        assert_eq!(next.start, Some(768));
        assert_eq!(next.stale_blocks, 0);
        // An incomplete lap can also overwrite an already unread block.
        assert!(select_block(0, 450, 10, 1000).overrun);
    }

    #[test]
    fn preempted_copy_rejects_overwrite_and_hidden_full_lap() {
        assert!(copy_is_valid(256, 10, 255, 1000));
        assert!(!copy_is_valid(256, 10, 256, 1000));
        assert!(!copy_is_valid(256, 10, 10, FULL_RING_US));
        assert!(copy_is_valid(0, 100, 500, 1000));
    }

    #[test]
    fn jitter_recovers_via_overrun_and_worker_always_advances() {
        use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
        use embassy_sync::signal::Signal;

        // Four blocks absorb this deliberately rough ±300us service jitter.
        let slot: Signal<CriticalSectionRawMutex, SampleBlock> = Signal::new();
        let mut consumed = 0;
        let mut last_produced = 0;
        let mut last_us = 0;
        let mut handoff_drops = 0;
        let mut ring_overruns = 0;
        let mut last_seen_tick: Option<u64> = None;
        // First service follows two-block startup fill. Later deadlines alternate
        // late/on-time; producer uses actual 48 MHz / 187 divider timing.
        for tick in 0..10_000u64 {
            let now_us = 2000 + tick * 1000 + if tick % 2 == 0 { 300 } else { 0 };
            let produced = ((now_us * 48 / 187) as usize) & RING_MASK;
            let selected = select_block(consumed, last_produced, produced, now_us - last_us);
            if selected.overrun {
                ring_overruns += 1;
            }
            // Mirrors adc.rs's adc_poll_once: last_produced/last_us always
            // advance to track the real cursor, but consumed (and the
            // downstream signal) only advance when a full block was
            // actually ready this tick — `start: None` (short tick, less
            // than one block produced since last service) is a normal
            // "nothing to do yet" outcome at this ring depth, not an error.
            last_produced = produced;
            last_us = now_us;
            if let Some(start) = selected.start {
                consumed = (start + BLOCK_SAMPLES) & RING_MASK;
                if slot.signaled() {
                    handoff_drops += 1;
                }
                slot.signal([tick as u16; BLOCK_SAMPLES]);
            }
            // Worker can be unavailable for three consecutive service ticks.
            if tick % 10 >= 3
                && let Some(block) = slot.try_take()
            {
                let seen_tick = u64::from(block[0]);
                if let Some(last) = last_seen_tick {
                    // Overwrite-latest: the worker only ever advances to a
                    // newer block than the last one it saw, never rewinds.
                    assert!(seen_tick > last);
                }
                last_seen_tick = Some(seen_tick);
            }
        }
        assert!(handoff_drops > 0);
        assert!(last_seen_tick.is_some());
        assert_eq!(ring_overruns, 0);
    }
}

#[cfg(test)]
mod handoff_tests {
    use super::*;
    use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};

    #[test]
    fn latest_block_counts_only_unconsumed_sequences_and_wraps() {
        let signal = Signal::<CriticalSectionRawMutex, SequencedBlock>::new();
        let mut previous = 0;
        let publish = |sequence| {
            signal.signal(SequencedBlock {
                sequence,
                samples: [0; BLOCK_SAMPLES],
            })
        };
        publish(1);
        assert_eq!(signal.try_take().unwrap().skipped_since(&mut previous), 0);
        publish(2);
        publish(3);
        assert_eq!(signal.try_take().unwrap().skipped_since(&mut previous), 1);
        publish(4);
        assert_eq!(signal.try_take().unwrap().skipped_since(&mut previous), 0);
        previous = u32::MAX;
        publish(0);
        assert_eq!(signal.try_take().unwrap().skipped_since(&mut previous), 0);
        previous = u32::MAX - 1;
        publish(1);
        assert_eq!(signal.try_take().unwrap().skipped_since(&mut previous), 2);
    }
}
