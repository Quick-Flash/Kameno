// SPDX-License-Identifier: GPL-3.0-or-later

//! PS1 emulation: the C core (`core/`, `glue.c`) and its host.
//!
//! The core keeps its state in C globals: there is one [`Machine`] at a time,
//! and one thread uses it. [`Machine::step`] runs it up to the next thing the
//! host has to do, which may be to read part of the disc.

#![no_std]

extern crate alloc;

#[cfg(target_os = "none")]
mod coroutine;
mod bios;
mod cdrom;
mod counters;
mod database;
mod decode_xa;
mod disc;
mod dma;
mod events;
mod gpu;
mod gte;
mod gte_divider;
mod host;
mod hw;
mod interpreter;
#[cfg(target_os = "none")]
mod jit;
#[cfg(target_os = "none")]
mod libc;
mod mdec;
mod mem;
mod pad_sio;
#[cfg(not(target_os = "none"))]
mod pc;
mod r3000a;
mod regs;
#[cfg(any(target_os = "none", test))]
mod rvc;
#[cfg(any(target_os = "none", test))]
mod rv32_decode;
#[cfg(any(target_os = "none", test))]
mod rv32_gte;
#[cfg(any(target_os = "none", test))]
mod rv32_link;
#[cfg(target_os = "none")]
mod rv32_gen;
#[cfg(any(target_os = "none", test))]
mod rv32rec;
mod sio;
mod spu;
mod system;
#[cfg(target_os = "none")]
mod threads;

pub use host::{draw, picture_size};
#[cfg(target_os = "none")]
pub use host::{Picture, set_picture_publish};
#[cfg(target_os = "none")]
pub use jit::set_publish;
#[cfg(not(target_os = "none"))]
pub use pc::set_reader;
#[cfg(target_os = "none")]
pub use threads::{
    gpu_detail_profile, gpu_profile, run_gpu, set_gpu_wake, take_core_cycles, take_wait_cycles,
};

use alloc::boxed::Box;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

unsafe extern "C" {
    fn ps1_start() -> i32;
    fn ps1_run_frame(pad: u32);
    fn ps1_sticks(sticks: *const u8);
    fn ps1_stop();
    fn ps1_pc() -> u32;
    fn ps1_memory_card() -> *mut u8;
}

/// A memory card's bytes.
pub const CARD: usize = 128 * 1024;

/// Buttons of the PS1 pad, a bit each, as [`Machine::step`] takes them.
pub mod pad {
    pub const SELECT: u16 = 1 << 0;
    pub const L3: u16 = 1 << 1;
    pub const R3: u16 = 1 << 2;
    pub const START: u16 = 1 << 3;
    pub const UP: u16 = 1 << 4;
    pub const RIGHT: u16 = 1 << 5;
    pub const DOWN: u16 = 1 << 6;
    pub const LEFT: u16 = 1 << 7;
    pub const L2: u16 = 1 << 8;
    pub const R2: u16 = 1 << 9;
    pub const L1: u16 = 1 << 10;
    pub const R1: u16 = 1 << 11;
    pub const TRIANGLE: u16 = 1 << 12;
    pub const CIRCLE: u16 = 1 << 13;
    pub const CROSS: u16 = 1 << 14;
    pub const SQUARE: u16 = 1 << 15;
}

#[derive(Debug)]
pub enum StartError {
    /// A machine exists already.
    Again,
    /// The image is not whole 2352-byte sectors.
    Image,
    NoMemory,
}

/// What [`Machine::step`] came to.
pub enum Step<'a> {
    /// Fill `into` from the disc image at `offset`, then step again (or call
    /// [`Machine::read_failed`] first).
    Read { offset: u64, into: &'a mut [u8] },
    /// The console is on; the next steps are frames.
    Started,
    /// Ran up to the next vertical blank.
    Frame,
    /// The step of `ps1_start` in `glue.c` that failed.
    Failed(i32),
}

static EXISTS: AtomicBool = AtomicBool::new(false);
/// What the core's stack is asked to do, and what came of it.
static HELD: AtomicU32 = AtomicU32::new(0);
static DONE: AtomicI32 = AtomicI32::new(BUSY);
const BUSY: i32 = -1;
const STARTED: i32 = 0;
const FRAME: i32 = 100;

/// The core's zeroed statics are in RAM that the emulators take turns in
/// (`main/overlay.x`), so they are cleared here and not at boot. Its other
/// statics are copied there from flash, with its code, by the host.
#[cfg(target_os = "none")]
fn clear_statics() {
    unsafe extern "C" {
        static mut kameno_ps1_bss: u8;
        static mut kameno_ps1_bss_end: u8;
    }
    // SAFETY: the linker puts these around the core's statics, and nothing
    // runs that uses the space.
    unsafe {
        let start = &raw mut kameno_ps1_bss;
        start.write_bytes(0, (&raw mut kameno_ps1_bss_end) as usize - start as usize);
    }
}

/// What the core does on its stack, one [`Step`] at a time.
fn run_once(started: bool) -> i32 {
    // SAFETY: called for the one machine, started before its first frame.
    unsafe {
        if started {
            ps1_run_frame(HELD.load(Ordering::Relaxed));
            FRAME
        } else {
            ps1_start()
        }
    }
}

#[cfg(target_os = "none")]
extern "C" fn core_entry() -> ! {
    let mut started = false;
    loop {
        DONE.store(run_once(started), Ordering::Relaxed);
        started = true;
        // SAFETY: this is the core's stack.
        unsafe { coroutine::suspend() };
    }
}

pub struct Machine {
    #[cfg(target_os = "none")]
    _stack: coroutine::Stack,
    #[cfg(target_os = "none")]
    _starts: Box<[*const u16; 4097]>,
    /// The card to put in when the console has started; empty: a new one.
    card: Box<[u8]>,
    started: bool,
    /// Failed to start, late enough to need stopping.
    loaded: bool,
}

impl Machine {
    /// A console with a disc of `length` bytes (one data track, as a `.bin`
    /// holds it) and the memory card `card` (empty: a blank formatted one).
    /// On the frame, the core's code is in RAM already.
    pub fn new(length: u64, sheet: &[u8], card: &[u8]) -> Result<Self, StartError> {
        if length == 0 || !length.is_multiple_of(disc::SECTOR as u64) {
            return Err(StartError::Image);
        }
        if EXISTS.swap(true, Ordering::AcqRel) {
            return Err(StartError::Again);
        }
        #[cfg(target_os = "none")]
        clear_statics();
        host::reset();
        let fail = || {
            #[cfg(target_os = "none")]
            rv32rec::ahead::release();
            EXISTS.store(false, Ordering::Release);
            StartError::NoMemory
        };
        if !disc::insert(length, sheet) {
            return Err(fail());
        }
        DONE.store(BUSY, Ordering::Relaxed);
        #[cfg(target_os = "none")]
        rv32rec::ahead::allocate();
        Ok(Self {
            #[cfg(target_os = "none")]
            _stack: coroutine::Stack::new(core_entry).ok_or_else(fail)?,
            #[cfg(target_os = "none")]
            _starts: mdec::allocate(),
            card: card.into(),
            started: false,
            loaded: false,
        })
    }

    /// Run up to the next vertical blank, with the buttons `held`, or up to
    /// the next read of the disc. The first steps start the console.
    pub fn step(&mut self, held: u16) -> Step<'_> {
        HELD.store(u32::from(held), Ordering::Relaxed);
        #[cfg(target_os = "none")]
        {
            DONE.store(BUSY, Ordering::Relaxed);
            // SAFETY: the stack is alive, and this is not it.
            unsafe { coroutine::resume() };
            // Others ran while the core waited: the vector registers changed.
        }
        #[cfg(not(target_os = "none"))]
        DONE.store(run_once(self.started), Ordering::Relaxed);
        match DONE.load(Ordering::Relaxed) {
            BUSY => {
                let (offset, into) = disc::wanted();
                Step::Read { offset, into }
            }
            FRAME => Step::Frame,
            STARTED => {
                self.started = true;
                self.put_card();
                disc::fill_cache();
                Step::Started
            }
            step => {
                // Plugins are loaded from step 3 on: there is something to give back.
                self.loaded = step >= 3;
                Step::Failed(step)
            }
        }
    }

    /// Spends up to `idle` cycles on code that the game will run soon, so that it does not wait for it
    /// then; or up to `least` if there is any.
    pub fn prepare(&mut self, idle: u32, least: u32) {
        // SAFETY: the console is not running.
        #[cfg(target_os = "none")]
        unsafe {
            rv32rec::ahead::translate_ahead(idle, least);
        }
        #[cfg(not(target_os = "none"))]
        let _ = (idle, least);
    }

    /// The list of code that [`Self::prepare`] goes by. The console adds to it: see
    /// [`Self::take_code_learned`]. The host keeps it from one play of a game to the next.
    #[cfg(target_os = "none")]
    pub fn code_list(&mut self) -> &mut [u8] {
        rv32rec::ahead::list()
    }

    /// The host filled the code list, or has none. Call it before the first step.
    #[cfg(target_os = "none")]
    pub fn code_listed(&mut self, filled: bool) {
        rv32rec::ahead::listed(filled);
    }

    /// Whether the code list changed since the last call.
    #[cfg(target_os = "none")]
    pub fn take_code_learned(&mut self) -> bool {
        rv32rec::ahead::take_learned()
    }

    /// The sticks of the pad (left x, y, right x, y; 128 centred, y down), or
    /// `None` for a pad without them.
    pub fn set_sticks(&mut self, sticks: Option<[u8; 4]>) {
        // SAFETY: the console is not running; it reads four bytes, at once.
        unsafe { ps1_sticks(sticks.as_ref().map_or(core::ptr::null(), |s| s.as_ptr())) };
    }

    /// A part of the disc image that will be wanted soon, to be read while the
    /// console runs on; [`Self::ahead_done`] says when it is there. A
    /// [`Step::Read`] of the same offset means: wait for this read.
    pub fn read_ahead(&mut self) -> Option<(u64, &'static mut [u8])> {
        disc::read_ahead()
    }

    pub fn ahead_done(&mut self, read: bool) {
        disc::ahead_done(read);
    }

    /// Give up the disc's cache (3.6 MB) while the console is not run, after
    /// any read ahead is over. [`Self::restore_memory`] before the next step.
    pub fn free_memory(&mut self) {
        disc::drop_cache();
    }

    /// False while there is not enough memory yet.
    #[must_use]
    pub fn restore_memory(&mut self) -> bool {
        disc::fill_cache()
    }

    /// The last [`Step::Read`] could not be done: the console sees a disc error.
    pub fn read_failed(&mut self) {
        disc::read_failed();
    }

    fn put_card(&mut self) {
        // SAFETY: the console has started, so the card is allocated, and it
        // is not running.
        let card = unsafe { core::slice::from_raw_parts_mut(ps1_memory_card(), CARD) };
        if self.card.len() == CARD {
            card.copy_from_slice(&self.card);
        } else {
            format(card);
        }
        self.card = Box::default();
    }

    /// The memory card, once started.
    pub fn card(&self) -> Option<&[u8]> {
        // SAFETY: allocated by the start, and the console is not running.
        self.started
            .then(|| unsafe { core::slice::from_raw_parts(ps1_memory_card(), CARD) })
    }

    /// Whether the game wrote to the card since the last call.
    pub fn card_written(&mut self) -> bool {
        host::take_card_written()
    }

    /// The sound made since the last call: stereo at 44100 Hz.
    pub fn take_sound(&mut self, out: &mut alloc::vec::Vec<i16>) {
        host::take_sound(out);
    }

    /// Where the PS1 processor is.
    pub fn pc(&self) -> u32 {
        // SAFETY: reads a word of the machine.
        unsafe { ps1_pc() }
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        if self.started || self.loaded {
            // SAFETY: started, and not running: frees the console's memory.
            unsafe { ps1_stop() };
        }
        disc::eject();
        #[cfg(target_os = "none")]
        {
            jit::release();
            rv32rec::ahead::release();
        }
        host::reset();
        EXISTS.store(false, Ordering::Release);
    }
}

/// A blank card as the console formats one: its header and fifteen free blocks.
fn format(card: &mut [u8]) {
    card.fill(0);
    let mut frame = |at: usize, fill: &dyn Fn(&mut [u8])| {
        let Some(frame) = card.get_mut(at * 128..(at + 1) * 128) else {
            return;
        };
        fill(frame);
        frame[127] = frame[..127].iter().fold(0, |sum, &byte| sum ^ byte);
    };
    frame(0, &|f| f[..2].copy_from_slice(b"MC"));
    for block in 1..16 {
        frame(block, &|f| {
            f[0] = 0xa0;
            f[8..10].fill(0xff);
        });
    }
    // No broken sectors.
    for broken in 16..36 {
        frame(broken, &|f| {
            f[..4].fill(0xff);
            f[8..10].fill(0xff);
        });
    }
}
