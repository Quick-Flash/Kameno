/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The runner both emulators share: one static [`Runner`] per emulator holds
//! the published machine, and the firmware's `emu_task` calls [`Runner::step`]
//! on each.
//!
//! The session publishes its machine while playing and revokes it before
//! touching the machine itself (saving, switching ROM, leaving). `step` sets
//! `busy` while it may use the machine; `revoke` unpublishes, then spins until
//! `busy` is clear.
//!
//! What differs per emulator is a [`Machine`]: the Game Boy runs on a fixed
//! 59.73 Hz deadline with catch-up; the NES runs when the display asks for a
//! frame (`docs/emulators/nes.md#frame-pacing-the-rolling-picture-bug`).

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering::SeqCst};
use supren_no_panic::{no_panic, panic_boundary, panic_unproven};

/// One emulator's side of a [`Runner`]. Implemented by a marker type per
/// emulator, so the two machine types stay separate.
pub trait Machine: 'static {
    /// The emulated machine the session publishes.
    type Vm;
    /// The runner's own state; only `publish` and `run` use it, under `busy`.
    type State;
    /// The state before the first publish.
    const INIT: Self::State;
    /// Called by [`Runner::publish`] before the machine is published, while
    /// nothing else uses `state`.
    fn publish(state: &mut Self::State);
    /// Runs what is due at `now_us`. Returns when to call `step` again.
    fn run(vm: &mut Self::Vm, state: &mut Self::State, now_us: u64) -> u64;
}

/// Runs a published machine of kind `M`.
pub struct Runner<M: Machine> {
    active: AtomicPtr<M::Vm>,
    /// Set by `step` while it may use `active`'s machine.
    busy: AtomicBool,
    state: UnsafeCell<M::State>,
}

// SAFETY: one runner task calls `step`; nothing else touches `state`.
unsafe impl<M: Machine> Sync for Runner<M> {}

impl<M: Machine> Runner<M> {
    #[no_panic]
    pub(crate) const fn new() -> Self {
        Self {
            active: AtomicPtr::new(core::ptr::null_mut()),
            busy: AtomicBool::new(false),
            state: UnsafeCell::new(M::INIT),
        }
    }

    /// Starts running `vm` from now. It must stay valid and untouched by
    /// anything else until [`revoke`](Self::revoke) returns.
    #[no_panic]
    pub fn publish(&self, vm: *mut M::Vm) {
        // SAFETY: nothing is published, so `step` is not using `state`.
        M::publish(unsafe { &mut *self.state.get() });
        self.active.store(vm, SeqCst);
        call_waker();
    }

    /// Stops the runner using `vm` (if published); returns once it is not.
    #[no_panic]
    pub fn revoke(&self, vm: *mut M::Vm) {
        let _ = self
            .active
            .compare_exchange(vm, core::ptr::null_mut(), SeqCst, SeqCst);
        while self.busy.load(SeqCst) {
            core::hint::spin_loop();
        }
    }

    /// Firmware runner task: runs what is due at `now_us`. Returns when to
    /// call again, or `None` (nothing published) to wait for the waker.
    #[inline(never)]
    #[panic_unproven(
        reason = "calls into the emulator cores, which are not under the panic policy"
    )]
    pub fn step(&self, now_us: u64) -> Option<u64> {
        self.busy.store(true, SeqCst);
        let vm = self.active.load(SeqCst);
        if vm.is_null() {
            self.busy.store(false, SeqCst);
            return None;
        }
        // SAFETY: published, and `revoke` waits while `busy`; `state` is
        // only used here.
        let (vm, state) = unsafe { (&mut *vm, &mut *self.state.get()) };
        let next = M::run(vm, state, now_us);
        self.busy.store(false, SeqCst);
        Some(next)
    }
}

/// The firmware's waker, shared by both runners (one runner task).
static WAKER: AtomicPtr<fn()> = AtomicPtr::new(core::ptr::null_mut());

/// Firmware: `wake` makes the runner task call `step` soon.
#[no_panic]
pub fn set_waker(wake: &'static fn()) {
    WAKER.store(core::ptr::from_ref(wake).cast_mut(), SeqCst);
}

#[panic_boundary(reason = "calls the firmware's waker, outside the panic policy")]
fn call_waker() {
    // SAFETY: only `set_waker` stores non-null values, from a `&'static fn()`.
    if let Some(wake) = unsafe { WAKER.load(SeqCst).as_ref() } {
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::AtomicU32;

    struct Counter;
    impl Machine for Counter {
        type Vm = u32;
        type State = u64;
        const INIT: u64 = 7;
        fn publish(state: &mut u64) {
            *state = 0;
        }
        fn run(vm: &mut u32, state: &mut u64, now_us: u64) -> u64 {
            *vm += 1;
            *state += 1;
            now_us + *state
        }
    }

    static WAKES: AtomicU32 = AtomicU32::new(0);
    fn wake() {
        WAKES.fetch_add(1, SeqCst);
    }
    static WAKE_FN: fn() = wake;

    #[test]
    fn publish_resets_state_wakes_and_revoke_stops() {
        let runner = Runner::<Counter>::new();
        let mut vm = 0u32;
        assert_eq!(runner.step(5), None);
        runner.publish(&mut vm);
        assert_eq!(WAKES.load(SeqCst), 0, "no waker yet");
        set_waker(&WAKE_FN);
        runner.publish(&mut vm);
        assert_eq!(WAKES.load(SeqCst), 1);
        // Publishing resets the state; steps keep it.
        assert_eq!(runner.step(10), Some(11));
        assert_eq!(runner.step(30), Some(32));
        assert_eq!(vm, 2);
        // Revoking another machine leaves this one published.
        runner.revoke(core::ptr::null_mut::<u32>().wrapping_add(1));
        assert!(runner.step(50).is_some());
        runner.revoke(&mut vm);
        assert_eq!(runner.step(60), None);
        runner.publish(&mut vm);
        assert_eq!(runner.step(70), Some(71));
    }
}
