/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Transport contract and synchronization for a single CRSF link.

use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use crate::crsf::TxFrame;

/// Board implementations own pins, UART/DMA, RX buffering and deadline IRQs.
/// Static TX methods are called by one deadline interrupt; worker methods by
/// one task. Implementations must serialize baud changes with TX, never block
/// in the interrupt, and accept a whole frame or none of it. No FIFO capacity,
/// peripheral number, timer or execution core is assumed by the link engine.
pub trait Transport: Send + 'static {
    const MAX_FRAME_BYTES: usize;
    fn now_us() -> u32;
    fn tx_ready() -> bool;
    fn try_send(bytes: &[u8]) -> bool;
    /// False means busy: retry later without changing link state.
    fn set_baudrate(&mut self, baud: u32) -> bool;
    /// Drain RX; report lost/possibly overwritten data *before* delivering
    /// subsequent bytes, so the caller can discard its partial frame.
    fn receive(&mut self, consume: impl FnMut(Result<&[u8], ()>));
}

#[inline(always)]
pub fn inputs_fresh(
    now: u32,
    sticks_at: u32,
    worker_at: u32,
    switches_at: Option<u32>,
    max_age: u32,
) -> bool {
    now.wrapping_sub(sticks_at) <= max_age
        && now.wrapping_sub(worker_at) <= max_age
        && switches_at.is_none_or(|at| now.wrapping_sub(at) <= max_age)
}

/// A forced disarm cannot be undone by a preempted worker publishing its
/// earlier decision. The worker publishes the epoch it actually inspected;
/// only a command for the current epoch can reach the channel encoder.
pub struct ArmLatch {
    epoch: AtomicU32,
    command: AtomicU32,
}
impl Default for ArmLatch {
    fn default() -> Self {
        Self::new()
    }
}
impl ArmLatch {
    pub const fn new() -> Self {
        Self {
            epoch: AtomicU32::new(0),
            command: AtomicU32::new(0),
        }
    }
    #[inline(always)]
    pub fn epoch(&self) -> u32 {
        self.epoch.load(Ordering::Acquire)
    }
    #[inline(always)]
    pub fn inhibit(&self) {
        self.epoch.fetch_add(2, Ordering::AcqRel);
    }
    #[inline(always)]
    pub fn publish(&self, armed: bool, observed_epoch: u32) {
        self.command
            .store(observed_epoch | u32::from(armed), Ordering::Release);
    }
    #[inline(always)]
    pub fn armed(&self) -> bool {
        self.command.load(Ordering::Acquire) == (self.epoch() | 1)
    }
}

#[derive(Clone, Copy)]
pub struct ControlFrame {
    pub frame: TxFrame,
    pub session: u32,
    pub model: bool,
}

/// Nonblocking slot. 0 = empty, 1 = producer owns storage, 2 = published,
/// 3 = consumer owns storage. Reserving before touching storage is essential
/// even when all current callers happen to run on the same execution core.
pub struct ControlSlot {
    value: UnsafeCell<MaybeUninit<ControlFrame>>,
    state: AtomicU8,
}

// SAFETY: only a successful CAS grants access to value; Release/Acquire
// transfers ownership between producers and the single interrupt consumer.
unsafe impl Sync for ControlSlot {}

impl Default for ControlSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlSlot {
    pub const fn new() -> Self {
        Self {
            value: UnsafeCell::new(MaybeUninit::uninit()),
            state: AtomicU8::new(0),
        }
    }

    pub fn try_queue(&self, frame: ControlFrame) -> bool {
        if self
            .state
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return false;
        }
        // SAFETY: this producer exclusively owns state 1.
        unsafe { (*self.value.get()).write(frame) };
        self.state.store(2, Ordering::Release);
        true
    }

    /// Explicit lease keeps the ISR body directly inlineable into RAM; it
    /// never needs a callback that LLVM could outline into flash.
    #[inline(always)]
    pub fn claim(&self) -> Option<ControlLease<'_>> {
        if self
            .state
            .compare_exchange(2, 3, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return None;
        }
        // SAFETY: state 2 was published only after a complete initialization;
        // state 3 grants this consumer exclusive access until finish().
        Some(ControlLease { slot: self })
    }
    pub fn take(&self) -> Option<ControlFrame> {
        let lease = self.claim()?;
        let frame = *lease.frame();
        lease.finish(true);
        Some(frame)
    }
    pub fn consume_if(&self, consume: impl FnOnce(ControlFrame) -> bool) {
        if let Some(lease) = self.claim() {
            let accepted = consume(*lease.frame());
            lease.finish(accepted);
        }
    }
}

/// Must be explicitly finished. Forgetting a lease leaves the slot reserved,
/// which loses liveness but cannot expose partially initialized storage.
#[must_use]
pub struct ControlLease<'a> {
    slot: &'a ControlSlot,
}
impl ControlLease<'_> {
    #[inline(always)]
    pub fn frame(&self) -> &ControlFrame {
        // SAFETY: claim acquired the published, initialized slot and keeps it
        // reserved. This borrow cannot outlive the lease or its finish call.
        unsafe { (*self.slot.value.get()).assume_init_ref() }
    }
    #[inline(always)]
    pub fn finish(self, accepted: bool) {
        self.slot
            .state
            .store(if accepted { 0 } else { 2 }, Ordering::Release);
    }
}

/// Explicit connection/model barrier. Queuing a model frame is not delivery.
pub struct Session {
    pub generation: u32,
    pub model: u8,
    pub alive: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub const fn new() -> Self {
        Self {
            generation: 1,
            model: 0,
            alive: false,
        }
    }

    pub fn update(&mut self, model: u8, alive: bool, baud_changed: bool) -> bool {
        let changed = model != self.model || alive != self.alive || baud_changed;
        if changed {
            self.generation = self.generation.wrapping_add(1);
            self.model = model;
            self.alive = alive;
        }
        changed
    }

    pub fn ready(&self, delivered: u32, have_info: bool) -> bool {
        self.alive && delivered == self.generation && have_info
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn fresh_sticks_do_not_mask_a_failed_switch_source_or_worker() {
        assert!(!inputs_fresh(500, 500, 500, Some(0), 50));
        assert!(!inputs_fresh(500, 500, 0, Some(500), 50));
        assert!(!inputs_fresh(500, 0, 500, Some(500), 50));
        assert!(inputs_fresh(10, u32::MAX - 5, 10, Some(10), 50));
        // No switch sample yet permits bootstrap UART traffic, but the worker
        // independently inhibits arming until the first successful IO sample.
        assert!(inputs_fresh(10, 10, 10, None, 50));
    }

    #[test]
    fn concurrent_producers_publish_whole_frames() {
        let slot = ControlSlot::new();
        std::thread::scope(|scope| {
            for producer in 0..4u32 {
                let slot = &slot;
                scope.spawn(move || {
                    for index in 0..128u32 {
                        let session = producer * 128 + index;
                        let control = ControlFrame {
                            frame: TxFrame::model_id((session % 64) as u8),
                            session,
                            model: true,
                        };
                        while !slot.try_queue(control) {
                            std::thread::yield_now();
                        }
                    }
                });
            }
            let mut received = 0;
            while received < 512 {
                if let Some(control) = slot.take() {
                    assert_eq!(
                        control.frame,
                        TxFrame::model_id((control.session % 64) as u8)
                    );
                    assert!(control.model);
                    received += 1;
                } else {
                    std::thread::yield_now();
                }
            }
        });
    }

    #[test]
    fn preempted_worker_cannot_restore_arm_after_interrupt_fault() {
        let latch = ArmLatch::new();
        let observed = latch.epoch();
        latch.publish(true, observed);
        assert!(latch.armed());
        // IRQ preempts a worker that has already decided to remain armed.
        latch.inhibit();
        latch.publish(true, observed);
        assert!(!latch.armed());
        // Worker must inspect the new epoch and run its fresh-flip rule.
        let mut arming = crate::crsf::Arming::new();
        arming.inhibit();
        assert_eq!(
            arming.update(Some(true), crate::crsf::CHANNEL_MIN, latch.armed()),
            crate::crsf::ArmState::Blocked
        );
        arming.update(Some(false), crate::crsf::CHANNEL_MIN, false);
        arming.update(Some(true), crate::crsf::CHANNEL_MIN, false);
        latch.publish(arming.armed(), latch.epoch());
        assert!(latch.armed());
    }

    #[test]
    fn rejected_transmit_retains_ownership_and_the_original_frame() {
        let slot = ControlSlot::new();
        let frame = ControlFrame {
            frame: TxFrame::model_id(4),
            session: 2,
            model: true,
        };
        assert!(slot.try_queue(frame));
        slot.consume_if(|_| {
            assert!(!slot.try_queue(ControlFrame {
                frame: TxFrame::ping(),
                ..frame
            }));
            false
        });
        assert_eq!(slot.take().unwrap().frame, frame.frame);
    }

    #[test]
    fn reservation_prevents_two_producers_from_overwriting() {
        let slot = ControlSlot::new();
        let first = ControlFrame {
            frame: TxFrame::model_id(3),
            session: 7,
            model: true,
        };
        assert!(slot.try_queue(first));
        assert!(!slot.try_queue(ControlFrame {
            frame: TxFrame::ping(),
            ..first
        }));
        let received = slot.take().unwrap();
        assert_eq!(received.frame, first.frame);
        assert_eq!(received.session, 7);
        assert!(slot.take().is_none());
        assert!(slot.try_queue(first));
    }

    #[test]
    fn reconnect_profile_and_baud_each_require_new_delivery() {
        let mut session = Session::new();
        assert!(!session.ready(1, true));
        assert!(session.update(3, true, false));
        let delivered = session.generation;
        assert!(!session.ready(delivered, false));
        assert!(session.ready(delivered, true));
        assert!(session.update(4, true, false));
        assert!(!session.ready(delivered, true));
        assert!(session.update(4, false, false));
        assert!(session.update(4, true, false));
        assert!(!session.ready(delivered, true));
        assert!(session.update(4, true, true));
        assert!(!session.ready(delivered, true));
    }
}
