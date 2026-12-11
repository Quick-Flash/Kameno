/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Translating ROM blocks off the emulator's core.
//!
//! Past its translation budget the emulator interprets new code. Blocks
//! in ROM (which never changes) are then also queued for a [`Worker`],
//! which another task (on the idle core) runs: it translates them as the
//! runtime would and hands back the code, laid out for exec address 0.
//! The runtime moves each to its place in the arena on its next lookup
//! (only absolute calls depend on the address: [`super::rv::relocate`]).
//!
//! A request carries the wait states and shared routines it was made
//! with; a result made with others is dropped, since the code depends on
//! them.

use alloc::collections::VecDeque;
use alloc::sync::Arc;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::translate::{Guest, Output, Scratch, Tramps, Translator};

pub(crate) type Timing = [[[u8; 2]; 2]; 16];

/// Queued requests at most; more wait for the next deferral.
pub(crate) const MAX_REQUESTS: usize = 256;

#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub key: u32,
    pub timing: Timing,
    pub tramps: Tramps,
    pub liveness: bool,
}

pub(crate) struct Done {
    pub request: Request,
    /// The block, or `None` if the worker could not translate it (the
    /// runtime may still, with the guest's full view).
    pub out: Option<Output>,
}

#[derive(Default)]
struct Queues {
    requests: VecDeque<Request>,
    done: VecDeque<Done>,
    stopped: bool,
    /// The worker is translating (reading the ROM).
    busy: bool,
}

pub(crate) struct Shared {
    lock: AtomicBool,
    queues: UnsafeCell<Queues>,
    /// Results waiting, readable without the lock.
    ready: AtomicU32,
}

// SAFETY: `queues` is only reached through `with`, which holds `lock`.
unsafe impl Sync for Shared {}
// SAFETY: as above; the queued data is plain owned values.
unsafe impl Send for Shared {}

impl Shared {
    pub(crate) fn new() -> Self {
        Self { lock: AtomicBool::new(false), queues: UnsafeCell::new(Queues::default()), ready: AtomicU32::new(0) }
    }

    /// Run `f` on the queues under the lock (held for queue operations only).
    fn with<T>(&self, f: impl FnOnce(&mut Queues) -> T) -> T {
        while self.lock.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        // SAFETY: the lock gives this the only reference.
        let result = f(unsafe { &mut *self.queues.get() });
        self.lock.store(false, Ordering::Release);
        result
    }

    pub(crate) fn request(&self, request: Request) {
        self.with(|queues| queues.requests.push_back(request));
    }

    pub(crate) fn ready(&self) -> bool {
        self.ready.load(Ordering::Acquire) != 0
    }

    pub(crate) fn take_done(&self) -> VecDeque<Done> {
        let done = self.with(|queues| core::mem::take(&mut queues.done));
        self.ready.fetch_sub(done.len() as u32, Ordering::AcqRel);
        done
    }

    /// Stop the worker and wait until it no longer reads the ROM.
    pub(crate) fn stop(&self) {
        self.with(|queues| {
            queues.stopped = true;
            queues.requests.clear();
        });
        while self.with(|queues| queues.busy) {
            core::hint::spin_loop();
        }
    }
}

/// The ROM, read by the worker in place.
struct RomGuest {
    rom: *const u32,
    words: usize,
    timing: Timing,
}

impl RomGuest {
    fn word(&self, addr: u32) -> Option<u32> {
        let offset = addr & super::super::machine::ROM_MASK;
        // The RTC's GPIO port (0xC4-0xC9) may read back: leave those
        // words to the runtime.
        if !matches!(addr >> 24, 8..=13) || offset & !0xf == 0xc0 {
            return None;
        }
        let index = (offset >> 2) as usize;
        // SAFETY: `index` is in bounds, and the ROM outlives the worker
        // (see `Worker`).
        (index < self.words).then(|| unsafe { self.rom.add(index).read() })
    }
}

impl Guest for RomGuest {
    fn timing(&self) -> &Timing {
        &self.timing
    }

    fn peek16(&self, addr: u32) -> Option<u16> {
        self.word(addr).map(|word| (word >> ((addr & 2) * 8)) as u16)
    }

    fn peek32(&self, addr: u32) -> Option<u32> {
        self.word(addr)
    }

    fn rom_constant(&self, addr: u32) -> bool {
        self.word(addr).is_some()
    }
}

/// Translates queued ROM blocks, from another task or core: see the
/// module documentation. Made by `GameBoyAdvance::jit_worker`.
pub struct Worker {
    shared: Arc<Shared>,
    rom: *const u32,
    words: usize,
    scratch: Scratch,
}

// SAFETY: the worker only reads the ROM, which never changes, and the
// runtime stops it (waiting while it reads) before the ROM goes away.
unsafe impl Send for Worker {}

impl Worker {
    pub(crate) fn new(shared: Arc<Shared>, rom: &[u32]) -> Self {
        Self { shared, rom: rom.as_ptr(), words: rom.len(), scratch: Scratch::default() }
    }

    /// Whether the emulator is gone: the worker's task can end.
    pub fn stopped(&self) -> bool {
        self.shared.with(|queues| queues.stopped)
    }

    /// Translate one queued block. Returns false if none was waiting.
    pub fn run(&mut self) -> bool {
        let Some(request) = self.shared.with(|queues| {
            let request = if queues.stopped { None } else { queues.requests.pop_front() };
            queues.busy = request.is_some();
            request
        }) else {
            return false;
        };
        let guest = RomGuest { rom: self.rom, words: self.words, timing: request.timing };
        let mut translator = Translator::with_scratch(&guest, request.tramps, core::mem::take(&mut self.scratch));
        translator.liveness = request.liveness;
        let mut out = Output::default();
        let result = translator.translate(request.key, 0, &mut out);
        self.scratch = translator.into_scratch();
        let done = Done { request, out: result.ok().map(|()| out) };
        self.shared.with(|queues| {
            queues.busy = false;
            if !queues.stopped {
                queues.done.push_back(done);
                self.shared.ready.fetch_add(1, Ordering::AcqRel);
            }
        });
        true
    }
}
