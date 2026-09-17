use core::cell::Cell;
use core::task::Waker;

use crate::blocking_mutex::Mutex;
use crate::blocking_mutex::raw::{CriticalSectionRawMutex, RawMutex};

/// Utility struct to register and wake a waker.
/// If a waker is registered, registering another waker will replace the previous one without waking it.
/// Intended to wake a task from an interrupt. Therefore, it is generally not expected,
/// that multiple tasks register try to register a waker simultaneously.
pub struct GenericAtomicWaker<M: RawMutex> {
    waker: Mutex<M, Cell<Option<Waker>>>,
}

impl<M: RawMutex> GenericAtomicWaker<M> {
    /// Create a new `AtomicWaker`.
    pub const fn new(mutex: M) -> Self {
        Self {
            waker: Mutex::const_new(mutex, Cell::new(None)),
        }
    }

    /// Register a waker. Overwrites the previous waker, if any.
    // SUPREN PATCH: forced into RAM (`.data.ramfunc`) — this is the
    // register/wake path for every `Signal`/`Channel` in the firmware
    // (Supren's own `SAMPLE_BLOCK`, `STICK_VALUES`, `CPU_STATE`, etc., plus
    // every embassy_sync primitive using the default `AtomicWaker`), called
    // far more often in aggregate than any single task's own hot path.
    // Same reasoning as the scheduler hot path forced into RAM in
    // vendor/embassy-executor/src/raw/mod.rs (see `record_migration`'s doc
    // comment there) and `supren::tasks::adc::adc_poll_once`, both of which
    // this project measured real average-case CPU cost from XIP flash-cache
    // contention on (see docs/smp-adc-validation.md).
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    pub fn register(&self, w: &Waker) {
        self.waker.lock(|cell| {
            cell.set(match cell.replace(None) {
                Some(w2) if (w2.will_wake(w)) => Some(w2),
                _ => Some(w.clone()),
            })
        })
    }

    /// Wake the registered waker, if any.
    // See `register`'s doc comment above.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    pub fn wake(&self) {
        self.waker.lock(|cell| {
            if let Some(w) = cell.replace(None) {
                w.wake_by_ref();
                cell.set(Some(w));
            }
        })
    }
}

/// Utility struct to register and wake a waker.
pub struct AtomicWaker {
    waker: GenericAtomicWaker<CriticalSectionRawMutex>,
}

impl AtomicWaker {
    /// Create a new `AtomicWaker`.
    pub const fn new() -> Self {
        Self {
            waker: GenericAtomicWaker::new(CriticalSectionRawMutex::new()),
        }
    }

    /// Register a waker. Overwrites the previous waker, if any.
    // See `GenericAtomicWaker::register`'s doc comment above — marked here
    // too so this thin forward doesn't stay a flash-resident trampoline in
    // front of the now-RAM-resident real logic.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    pub fn register(&self, w: &Waker) {
        self.waker.register(w);
    }

    /// Wake the registered waker, if any.
    // See `GenericAtomicWaker::register`'s doc comment above.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    pub fn wake(&self) {
        self.waker.wake();
    }
}
