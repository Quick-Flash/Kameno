/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fixed four-block ADC ring bookkeeping, independent of hardware registers.

pub const CHANNEL_COUNT: usize = 4;
pub const SAMPLES_PER_AXIS: usize = 64;
pub const BLOCK_SAMPLES: usize = CHANNEL_COUNT * SAMPLES_PER_AXIS;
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
pub const ADC_DIVIDER: u16 =
    (ADC_CLOCK_HZ / (TARGET_SAMPLE_RATE_HZ * CHANNEL_COUNT as u32) - 1) as u16;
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

/// Keep one complete block in reserve to tolerate late/early timer jitter.
/// Consume one block per service tick; discard only excess backlog.
/// A modulo cursor alone cannot detect
/// a full lap, so elapsed observation time must also participate in loss checks.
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
        assert_eq!(FULL_RING_US, 3989);
        assert!(!copy_is_valid(0, 256, 256, 3990));
    }

    #[test]
    fn partial_block_waits_and_delayed_reader_preserves_one_reserve() {
        assert!(select_block(0, 0, 255, 999).start.is_none());
        let next = select_block(0, 0, 800, 3100);
        assert_eq!(next.start, Some(256));
        assert_eq!(next.stale_blocks, 1);
        assert!(!next.overrun);
    }

    #[test]
    fn completed_block_across_wrap_retains_channel_alignment() {
        let next = select_block(768, 1000, 20, 1000);
        assert_eq!(next.start, Some(768));
        assert_eq!(next.stale_blocks, 0);
        assert!(!next.overrun);
    }

    #[test]
    fn full_lap_with_unchanged_cursor_is_loss_not_stale_drop() {
        let next = select_block(0, 10, 10, FULL_RING_US);
        assert!(next.overrun);
        assert_eq!(next.start, Some(768));
        assert_eq!(next.stale_blocks, 0);
        // An incomplete lap can also overwrite an already unread block.
        assert!(select_block(0, 900, 10, 1000).overrun);
    }

    #[test]
    fn preempted_copy_rejects_overwrite_and_hidden_full_lap() {
        assert!(copy_is_valid(768, 20, 767, 2900));
        assert!(!copy_is_valid(768, 20, 768, 2900));
        assert!(!copy_is_valid(768, 20, 20, FULL_RING_US));
        assert!(copy_is_valid(512, 800, 10, 1000));
    }

    #[test]
    fn jitter_and_three_tick_worker_stalls_never_overrun_and_worker_always_advances() {
        use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
        use embassy_sync::signal::Signal;

        // Mirrors the real handoff (adc.rs's SAMPLE_BLOCK): `Signal`
        // overwrites whatever the worker hasn't taken yet rather than
        // queuing every produced block — see the design-correction section
        // at the top of docs/smp-adc-validation.md. A worker that stalls
        // must skip straight to the newest sample, never work through a
        // backlog of increasingly stale ones, so there is no "every block
        // gets processed" property to preserve here, unlike the FIFO this
        // test used to validate.
        let slot: Signal<CriticalSectionRawMutex, SampleBlock> = Signal::new();
        let mut consumed = 0;
        let mut last_produced = 0;
        let mut last_us = 0;
        let mut handoff_drops = 0;
        let mut last_seen_tick: Option<u64> = None;
        // First service follows two-block startup fill. Later deadlines alternate
        // late/on-time; producer uses actual 48 MHz / 187 divider timing.
        for tick in 0..10_000u64 {
            let now_us = 2000 + tick * 1000 + if tick % 2 == 0 { 300 } else { 0 };
            let produced = ((now_us * 48 / 187) as usize) & RING_MASK;
            let selected = select_block(consumed, last_produced, produced, now_us - last_us);
            assert!(!selected.overrun);
            let start = selected
                .start
                .expect("one complete block every service tick");
            consumed = (start + BLOCK_SAMPLES) & RING_MASK;
            last_produced = produced;
            last_us = now_us;
            if slot.signaled() {
                handoff_drops += 1;
            }
            slot.signal([tick as u16; BLOCK_SAMPLES]);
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
        // Skipping is the expected cost of never buffering (adc_handoff_drops_total
        // in production) — assert it actually happened under this stall
        // pattern rather than pinning an exact count, which is an artifact
        // of the stall/producer timing, not a contract.
        assert!(handoff_drops > 0);
        assert!(last_seen_tick.is_some());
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
