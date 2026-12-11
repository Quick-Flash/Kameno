/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Code cache: shared routines, translated blocks, the indirect-branch
//! hash table, direct-branch links and invalidation of overwritten code.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use alloc::sync::Arc;

use super::background::{self, Shared, Worker};
use super::code::CodeMemory;
use super::rv::{self, *};
use super::translate::{Guest, Output, Tramps, Translator};
use super::{HELPER_LOAD, HELPER_SHIFT, HELPER_SLOTS, HELPER_STORE, JitCtx, LOAD_KINDS, STORE_WIDTHS, off, reload_cycles};

/// A helper called from generated code: `(ctx, a1, a2, op) -> a0 | a1 << 32`.
pub type Helper = unsafe extern "C" fn(*mut JitCtx, u32, u32, u32) -> u64;

pub const HASH_ENTRIES: usize = 4096;
const EMPTY: u32 = u32::MAX;
/// Words of the IWRAM (32 KiB) and EWRAM (256 KiB) code bitmaps.
pub const IW_BITMAP_WORDS: usize = 0x8000 / 4 / 32;
pub const EW_BITMAP_WORDS: usize = 0x40000 / 4 / 32;

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub blocks: u32,
    pub guest_insns: u32,
    pub bytes: u32,
    pub flushes: u32,
    pub invalidated: u32,
    pub links: u32,
    pub entries: u32,
    /// Translations put off to a later frame by `frame_budget`.
    pub deferred: u32,
    /// Blocks translated by the background worker and installed.
    pub background: u32,
    /// Arena chunks reused (their blocks evicted) when the arena was full.
    pub evictions: u32,
    /// Microseconds spent translating, and the most in one frame (with a
    /// clock from `Runtime::clock`).
    pub translate_us: u32,
    pub translate_frame_max_us: u32,
    /// Microseconds spent installing the worker's blocks.
    pub install_us: u32,
    /// Exits by reason (`Exit` order).
    pub exits: [u32; 6],
}

/// About 30 bytes per block in all (map entry plus links): this metadata
/// lives in PSRAM next to the arena and grows until the arena flushes.
struct Block {
    entry: u32,
    start: u32,
    end: u32,
    /// Byte offset of the code in the arena, and its length (checked by
    /// debug builds only).
    offset: u32,
    #[cfg(debug_assertions)]
    len: u32,
    /// Debug: the words as translated.
    #[cfg(debug_assertions)]
    words: Vec<u32>,
}

/// A patched direct branch: site address, its original first word, and
/// the key of the block it now jumps to.
#[derive(Clone, Copy)]
struct Link {
    site: u32,
    original: u32,
    target: u32,
    /// The block holding the site (debug ownership checks).
    #[cfg(debug_assertions)]
    source: u32,
}

/// Host memory the generated code accesses.
pub struct Memory {
    pub iwram: *mut u8,
    pub ewram: *mut u8,
    pub rom: *const u8,
    pub rom_len: usize,
    pub iw_bitmap: *mut u32,
    pub ew_bitmap: *mut u32,
}

pub struct Runtime {
    code: Box<dyn CodeMemory>,
    pub ctx: super::code::Context,
    tramps: Tramps,
    enter: u32,
    tramp_end: usize,
    /// End of the shared memory routines (rebuilt for new wait states).
    shared_end: usize,
    shared_timing: Option<[[[u8; 2]; 2]; 16]>,
    next: usize,
    /// The arena chunk being filled; entering another evicts it first.
    filling: usize,
    blocks: BTreeMap<u32, Block>,
    links: Vec<Link>,
    /// Debug: which block key wrote each arena word.
    #[cfg(debug_assertions)]
    owner: Vec<u32>,
    /// Bumped whenever code is evicted or flushed: a link site saved before
    /// may now hold other code.
    epoch: u32,
    rejected: BTreeSet<u32>,
    /// Translation on another core (see `background`), once started.
    background: Option<Arc<Shared>>,
    /// Keys queued there and not yet back.
    requested: BTreeSet<u32>,
    hash: Box<[[u32; 4]; HASH_ENTRIES]>,
    out: Output,
    /// The translator's buffers, kept between blocks.
    scratch: super::translate::Scratch,
    helpers: [Helper; HELPER_SLOTS],
    pub stats: Stats,
    /// Flag liveness (off for exact state comparisons in tests).
    pub liveness: bool,
    /// Interpret instead (translations are kept).
    pub paused: bool,
    /// Microsecond clock for translation statistics (none on the host).
    pub clock: Option<fn() -> u64>,
    translate_frame_us: u32,
    /// New blocks translated per frame at most (0: no limit). Beyond it the
    /// interpreter runs untranslated code until the next frame, so a burst
    /// of new code costs several frames a little instead of one frame a lot.
    pub frame_budget: u32,
    /// Translation time allowed per frame in microseconds (0: no limit;
    /// needs `clock`). Translating a scene change all at once can take a
    /// few frames' worth.
    pub frame_us_budget: u32,
    /// Times `frame_us_budget` in a frame that is already slow (see
    /// `extend_budget`): there, translating hot code beats interpreting it.
    pub slow_frame_factor: u32,
    extended: bool,
    translated_this_frame: u32,
    /// Debug hook called with (key, exec address, words) for each new block.
    pub dump: Option<fn(u32, u32, &[u32])>,
    /// Debug hook called after each run: (entry, exit info, r15, cycles left).
    pub trace: Option<fn(u32, u32, u32, i32)>,
    #[cfg(not(target_arch = "riscv32"))]
    emu: super::emu::Emu,
}

impl Drop for Runtime {
    fn drop(&mut self) {
        if let Some(shared) = &self.background {
            shared.stop();
        }
    }
}

// SAFETY: the runtime is owned by one emulator, which uses it from one task
// at a time; generated code is never modified while it runs.
unsafe impl Send for Runtime {}

const FRAME: i32 = 64;

impl Runtime {
    pub fn new(mut code: Box<dyn CodeMemory>, helpers: [Helper; HELPER_SLOTS]) -> Self {
        let ctx = super::code::Context::new(&mut *code);
        let mut runtime = Self {
            code,
            ctx,
            tramps: Tramps::default(),
            enter: 0,
            tramp_end: 0,
            shared_end: 0,
            shared_timing: None,
            next: 0,
            filling: 0,
            blocks: BTreeMap::new(),
            links: Vec::new(),
            #[cfg(debug_assertions)]
            owner: Vec::new(),
            epoch: 0,
            rejected: BTreeSet::new(),
            background: None,
            requested: BTreeSet::new(),
            // Built on the heap: a 64 KiB temporary would overflow task stacks.
            hash: vec![[EMPTY, 0, 0, 0]; HASH_ENTRIES].into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!()),
            out: Output::default(),
            scratch: Default::default(),
            helpers,
            stats: Stats::default(),
            liveness: true,
            paused: false,
            clock: None,
            translate_frame_us: 0,
            frame_budget: 0,
            frame_us_budget: 0,
            slow_frame_factor: 1,
            extended: false,
            translated_this_frame: 0,
            dump: None,
            trace: None,
            #[cfg(not(target_arch = "riscv32"))]
            emu: super::emu::Emu::new(),
        };
        runtime.build_routines();
        runtime
    }

    fn exec(&self, offset: usize) -> u32 {
        self.code.exec_address(offset)
    }

    fn place(&mut self, asm: &mut Asm, words: &mut Vec<u32>) -> u32 {
        let base = self.exec(self.next);
        asm.finish(base, words).expect("routine fits");
        self.code.write(self.next, words);
        self.next += words.len() * 4;
        base
    }

    fn build_routines(&mut self) {
        let mut asm = Asm::new();
        let mut words = Vec::new();
        let guest = super::translate::host;

        // EXIT: t0 = r15, t1 = info, t2 = aux.
        asm.emit(sw(T0, S0, off::R + 60));
        asm.emit(sw(T1, S0, off::EXIT_INFO));
        asm.emit(sw(T2, S0, off::EXIT_AUX));
        asm.emit(sw(S1, S0, off::CYCLES));
        for r in 0..15 {
            asm.emit(sw(guest(r), S0, off::R + 4 * r as i32));
        }
        asm.emit(lw(RA, SP, 48));
        for (index, reg) in (9..=9).chain(18..=27).enumerate() {
            asm.emit(lw(reg, SP, 4 * (index as i32 + 1)));
        }
        asm.emit(lw(S0, SP, 0));
        asm.emit(addi(SP, SP, FRAME));
        asm.emit(jalr(ZERO, RA, 0));
        self.tramps.exit = self.place(&mut asm, &mut words);

        // ENTER: a0 = ctx, a1 = block entry.
        asm.clear();
        asm.emit(addi(SP, SP, -FRAME));
        asm.emit(sw(S0, SP, 0));
        for (index, reg) in (9..=9).chain(18..=27).enumerate() {
            asm.emit(sw(reg, SP, 4 * (index as i32 + 1)));
        }
        asm.emit(sw(RA, SP, 48));
        asm.emit(addi(S0, A0, 0));
        asm.emit(lw(S1, S0, off::CYCLES));
        for r in 0..15 {
            asm.emit(lw(guest(r), S0, off::R + 4 * r as i32));
        }
        asm.emit(lw(T3, S0, off::IWRAM));
        asm.emit(lw(T4, S0, off::EWRAM));
        asm.emit(lw(T5, S0, off::ROM));
        asm.emit(lw(T6, S0, off::ROM_LEN));
        asm.emit(jalr(ZERO, A1, 0));
        self.enter = self.place(&mut asm, &mut words);

        // LOOP_CHECK: t1 = loop target. `skip_idle_loop` without leaving:
        // if the state matches the last snapshot, skip whole loop periods
        // up to the batch end; then record the snapshot.
        asm.clear();
        let store = asm.label();
        asm.emit(addi(A0, ZERO, 0));
        asm.emit(lw(A1, S0, off::N));
        asm.emit(srli(A1, A1, 31));
        asm.emit(slli(A0, A1, 31));
        asm.emit(lw(A1, S0, off::Z));
        asm.emit(sltiu(A1, A1, 1));
        asm.emit(slli(A1, A1, 30));
        asm.emit(or(A0, A0, A1));
        asm.emit(lw(A1, S0, off::C));
        asm.emit(slli(A1, A1, 29));
        asm.emit(or(A0, A0, A1));
        asm.emit(lw(A1, S0, off::V));
        asm.emit(slli(A1, A1, 28));
        asm.emit(or(A0, A0, A1));
        asm.emit(lw(A1, S0, off::CONTROL));
        asm.emit(or(A0, A0, A1));
        asm.emit(lw(T0, S0, off::SNAP_VALID));
        asm.branch(Cond::Eq, T0, ZERO, store);
        asm.emit(lw(T0, S0, off::SNAP_PC));
        asm.branch(Cond::Ne, T0, T1, store);
        asm.emit(lw(T0, S0, off::SNAP_CPSR));
        asm.branch(Cond::Ne, T0, A0, store);
        asm.emit(lw(T0, S0, off::SNAP_EFFECTS));
        asm.emit(lw(T2, S0, off::EFFECTS));
        asm.branch(Cond::Ne, T0, T2, store);
        for r in 0..15 {
            asm.emit(lw(T0, S0, off::SNAP_R + 4 * r as i32));
            asm.branch(Cond::Ne, T0, guest(r), store);
        }
        // period = snapshot time - now; skip = until / period * period.
        asm.emit(lw(T0, S0, off::SNAP_CYCLES));
        asm.emit(sub(T0, T0, S1));
        asm.branch(Cond::Ge, ZERO, T0, store);
        asm.branch(Cond::Ge, ZERO, S1, store);
        asm.emit(divu(T2, S1, T0));
        asm.emit(mul(T2, T2, T0));
        asm.emit(sub(S1, S1, T2));
        asm.bind(store);
        asm.emit(addi(T0, ZERO, 1));
        asm.emit(sw(T0, S0, off::SNAP_VALID));
        asm.emit(sw(T0, S0, off::SNAP_UPDATED));
        asm.emit(sw(T1, S0, off::SNAP_PC));
        asm.emit(sw(A0, S0, off::SNAP_CPSR));
        asm.emit(lw(T2, S0, off::EFFECTS));
        asm.emit(sw(T2, S0, off::SNAP_EFFECTS));
        asm.emit(sw(S1, S0, off::SNAP_CYCLES));
        for r in 0..15 {
            asm.emit(sw(guest(r), S0, off::SNAP_R + 4 * r as i32));
        }
        asm.emit(jalr(ZERO, RA, 0));
        self.tramps.loop_check = self.place(&mut asm, &mut words);

        // DISPATCH: a0 = key.
        asm.clear();
        let miss = asm.label();
        asm.emit(lw(T0, S0, off::HASH));
        asm.emit(slli(T1, A0, 19));
        asm.emit(srli(T1, T1, 20));
        asm.emit(slli(T1, T1, 4));
        asm.emit(add(T0, T0, T1));
        asm.emit(lw(T1, T0, 0));
        asm.branch(Cond::Ne, T1, A0, miss);
        asm.emit(lw(T1, T0, 8));
        asm.emit(sub(S1, S1, T1));
        asm.emit(lw(T1, T0, 4));
        asm.emit(jalr(ZERO, T1, 0));
        asm.bind(miss);
        asm.emit(addi(T0, A0, 0));
        asm.emit(addi(T1, ZERO, super::Exit::Indirect as i32));
        asm.emit(addi(T2, ZERO, 0));
        asm.far(ZERO, RA, self.tramps.exit);
        self.tramps.dispatch = self.place(&mut asm, &mut words);

        for kind in 0..LOAD_KINDS {
            for seq in 0..2 {
                let op = kind as u32 | (seq as u32) << 4;
                self.tramps.load[kind][seq] = self.helper_routine(&mut asm, &mut words, HELPER_LOAD, op);
            }
        }
        for width in 0..STORE_WIDTHS {
            for seq in 0..2 {
                let op = width as u32 | (seq as u32) << 4;
                self.tramps.store[width][seq] = self.helper_routine(&mut asm, &mut words, HELPER_STORE, op);
            }
        }
        for kind in 0..4 {
            self.tramps.shift[kind] = self.helper_routine(&mut asm, &mut words, HELPER_SHIFT, kind as u32);
        }
        self.tramp_end = self.next;
        self.code.publish(0, self.tramp_end);
    }

    fn helper_routine(&mut self, asm: &mut Asm, words: &mut Vec<u32>, slot: usize, op: u32) -> u32 {
        asm.clear();
        asm.emit(addi(SP, SP, -16));
        asm.emit(sw(RA, SP, 12));
        asm.emit(sw(S1, S0, off::CYCLES));
        for r in 10..15 {
            asm.emit(sw(super::translate::host(r), S0, off::R + 4 * r as i32));
        }
        asm.emit(addi(A0, S0, 0));
        asm.li(A3, op);
        asm.emit(lw(T0, S0, off::HELPERS + 4 * slot as i32));
        asm.emit(jalr(RA, T0, 0));
        asm.emit(lw(S1, S0, off::CYCLES));
        for r in 10..15 {
            asm.emit(lw(super::translate::host(r), S0, off::R + 4 * r as i32));
        }
        asm.emit(lw(T3, S0, off::IWRAM));
        asm.emit(lw(T4, S0, off::EWRAM));
        asm.emit(lw(T5, S0, off::ROM));
        asm.emit(lw(T6, S0, off::ROM_LEN));
        asm.emit(lw(RA, SP, 12));
        asm.emit(addi(SP, SP, 16));
        asm.emit(jalr(ZERO, RA, 0));
        self.place(asm, words)
    }

    /// Drop every block (the arena is reused from the start).
    pub fn flush(&mut self, iw_bitmap: &mut [u32], ew_bitmap: &mut [u32]) {
        self.blocks.clear();
        self.links.clear();
        self.epoch = self.epoch.wrapping_add(1);
        self.rejected.clear();
        self.hash.fill([EMPTY, 0, 0, 0]);
        self.next = self.shared_end.max(self.tramp_end);
        self.filling = self.next / self.code.contiguous();
        iw_bitmap.fill(0);
        ew_bitmap.fill(0);
        self.ctx.iw_pages = 0;
        self.ctx.ew_pages = [0; 8];
        self.stats.flushes += 1;
    }

    /// Drop the blocks whose code lies in arena bytes `[start, end)`, so the
    /// space can be reused: links into them are unpatched, links out of them
    /// forgotten, and work RAM code marks recomputed.
    fn evict(&mut self, start: usize, end: usize, iw_bitmap: &mut [u32], ew_bitmap: &mut [u32]) {
        let range = start as u32..end as u32;
        let victims: BTreeSet<u32> =
            self.blocks.iter().filter(|(_, block)| range.contains(&block.offset)).map(|(&key, _)| key).collect();
        if victims.is_empty() {
            return;
        }
        self.epoch = self.epoch.wrapping_add(1);
        let mut ram = false;
        for victim in &victims {
            if let Some(block) = self.blocks.remove(victim) {
                ram |= matches!(block.start >> 24, 2 | 3);
                if ram {
                    mark(block.start, block.end, iw_bitmap, ew_bitmap, false);
                }
            }
            let slot = Self::slot(*victim);
            if self.hash[slot][0] == *victim {
                self.hash[slot] = [EMPTY, 0, 0, 0];
            }
        }
        let code = &mut self.code;
        #[cfg(debug_assertions)]
        let owner = &self.owner;
        self.links.retain(|link| {
            let Some(site) = code.offset_of(link.site) else { return false };
            if range.contains(&(site as u32)) {
                return false;
            }
            if victims.contains(&link.target) {
                #[cfg(debug_assertions)]
                assert_eq!(owner[site / 4], link.source, "evict unpatch: site {:#x} now owned by {:#x}, link from {:#x}", link.site, owner[site / 4], link.source);
                code.write(site, &[link.original, NOP]);
                code.publish(site, 8);
                return false;
            }
            true
        });
        if ram {
            let remaining: Vec<(u32, u32)> = self
                .blocks
                .values()
                .filter(|block| matches!(block.start >> 24, 2 | 3))
                .map(|block| (block.start, block.end))
                .collect();
            for (start, end) in remaining {
                mark(start, end, iw_bitmap, ew_bitmap, true);
            }
            self.refresh_pages(iw_bitmap, ew_bitmap);
        }
        self.stats.evictions += 1;
        #[cfg(debug_assertions)]
        {
            self.check_evicted(start, end);
            // Poison the freed code: a stale jump into it traps at once.
            let zeros = alloc::vec![0u32; (end - start) / 4];
            self.code.write(start, &zeros);
        }
    }

    /// Nothing may still refer to evicted arena bytes `[start, end)`.
    #[cfg(debug_assertions)]
    fn check_evicted(&self, start: usize, end: usize) {
        let (lo, hi) = (self.exec(start), self.exec(start).wrapping_add((end - start) as u32));
        for entry in self.hash.iter() {
            assert!(entry[0] == EMPTY || !(lo..hi).contains(&entry[1]), "hash {:#x} -> {:#x} in evicted {lo:#x}..{hi:#x}", entry[0], entry[1]);
        }
        for (key, block) in &self.blocks {
            assert!(!(lo..hi).contains(&block.entry), "block {key:#x} at {:#x} in evicted range", block.entry);
        }
        for link in &self.links {
            assert!(!(lo..hi).contains(&link.site), "link site {:#x} in evicted range", link.site);
            assert!(self.blocks.contains_key(&link.target), "link to missing block {:#x}", link.target);
        }
    }

    /// (Re)build the shared load/store routines for the current wait
    /// states. Blocks call them with costs baked in, so they go too.
    fn build_shared(&mut self, guest: &dyn Guest, iw_bitmap: &mut [u32], ew_bitmap: &mut [u32]) {
        self.shared_end = self.tramp_end;
        self.flush(iw_bitmap, ew_bitmap);
        self.next = self.tramp_end;
        let mut words = Vec::new();
        for kind in 0..LOAD_KINDS {
            for seq in 0..2 {
                let base = self.exec(self.next);
                let mut t = Translator::new(guest, self.tramps);
                t.shared_load_routine(super::LoadKind::from_index(kind as u32), seq == 1);
                t.finish_routine(base, &mut words).expect("routine fits");
                self.code.write(self.next, &words);
                self.next += words.len() * 4;
                self.tramps.shared_load[kind][seq] = base;
            }
        }
        for width in 0..STORE_WIDTHS {
            for seq in 0..2 {
                let base = self.exec(self.next);
                let mut t = Translator::new(guest, self.tramps);
                t.shared_store_routine(width, seq == 1);
                t.finish_routine(base, &mut words).expect("routine fits");
                self.code.write(self.next, &words);
                self.next += words.len() * 4;
                self.tramps.shared_store[width][seq] = base;
            }
        }
        self.code.publish(self.tramp_end, self.next - self.tramp_end);
        self.shared_end = self.next;
        self.shared_timing = Some(*guest.timing());
        self.stats.flushes -= 1;
    }

    #[inline]
    fn slot(key: u32) -> usize {
        ((key >> 1) as usize) & (HASH_ENTRIES - 1)
    }

    /// Start translating deferred ROM blocks in a [`Worker`] that another
    /// task runs. `rom` must outlive the runtime (which stops the worker
    /// when dropped).
    pub fn worker(&mut self, rom: &[u32]) -> Worker {
        let shared = Arc::new(Shared::new());
        self.background = Some(shared.clone());
        Worker::new(shared, rom)
    }

    /// Queue `block_key` for the worker if it is untranslated ROM code
    /// (called when the budget defers it). `timing`: the bus's now.
    pub fn request(&mut self, block_key: u32, timing: &background::Timing) {
        let Some(shared) = &self.background else {
            return;
        };
        if block_key & super::CHECKED != 0
            || !matches!(block_key >> 24, 8..=13)
            || self.shared_timing.as_ref() != Some(timing)
            || self.requested.len() >= background::MAX_REQUESTS
            || self.requested.contains(&block_key)
            || self.blocks.contains_key(&block_key)
            || self.rejected.contains(&block_key)
        {
            return;
        }
        self.requested.insert(block_key);
        shared.request(background::Request { key: block_key, timing: *timing, tramps: self.tramps, liveness: self.liveness });
    }

    /// Whether the worker has blocks to install (see `install_ready`).
    #[inline]
    pub fn ready(&self) -> bool {
        self.background.as_ref().is_some_and(|shared| shared.ready())
    }

    /// Put the worker's finished blocks in place. Those made for other wait
    /// states (or shared routines) are dropped.
    pub fn install_ready(&mut self, guest: &dyn Guest, iw_bitmap: &mut [u32], ew_bitmap: &mut [u32]) {
        let Some(shared) = &self.background else {
            return;
        };
        let started = self.clock.map(|clock| clock());
        // Published a run of neighbours at a time: each publish costs tens
        // of microseconds whatever its length, and a scene change brings
        // hundreds of blocks. Nothing runs until this returns.
        let mut unpublished: Option<(usize, usize)> = None;
        for done in shared.take_done() {
            let key = done.request.key;
            self.requested.remove(&key);
            let current = self.shared_timing.as_ref() == Some(guest.timing())
                && done.request.timing == *guest.timing()
                && done.request.tramps == self.tramps
                && done.request.liveness == self.liveness;
            if let Some(mut out) = done.out
                && current
                && !self.blocks.contains_key(&key)
            {
                if self.install(guest, key, &mut out, 0, iw_bitmap, ew_bitmap, false).is_some() {
                    let end = self.next;
                    let start = end - out.words.len() * 4;
                    unpublished = match unpublished {
                        Some((first, last)) if last == start => Some((first, end)),
                        Some((first, last)) => {
                            self.code.publish(first, last - first);
                            Some((start, end))
                        }
                        None => Some((start, end)),
                    };
                }
                self.stats.background += 1;
            }
        }
        if let Some((first, last)) = unpublished {
            self.code.publish(first, last - first);
        }
        if let (Some(clock), Some(started)) = (self.clock, started) {
            let us = clock().saturating_sub(started) as u32;
            self.stats.install_us = self.stats.install_us.wrapping_add(us);
        }
    }

    /// Entry of the block for `key`, translating it if needed.
    pub fn block(
        &mut self,
        guest: &dyn Guest,
        block_key: u32,
        iw_bitmap: &mut [u32],
        ew_bitmap: &mut [u32],
    ) -> Option<u32> {
        let slot = Self::slot(block_key);
        if self.hash[slot][0] == block_key {
            return Some(self.hash[slot][1]);
        }
        // Out of translations for this frame: only the hash (cheap) counts,
        // since the interpreter asks again before every instruction.
        if self.over_budget() {
            self.stats.deferred += 1;
            return None;
        }
        if let Some(block) = self.blocks.get(&block_key) {
            let entry = block.entry;
            if block_key & super::CHECKED == 0 {
                self.insert_hash(guest, block_key, entry);
            }
            return Some(entry);
        }
        if self.rejected.contains(&block_key) {
            return None;
        }
        if self.over_budget() {
            self.stats.deferred += 1;
            return None;
        }
        self.translated_this_frame += 1;
        let started = self.clock.map(|clock| clock());
        let entry = self.translate_new(guest, block_key, iw_bitmap, ew_bitmap);
        if let (Some(clock), Some(started)) = (self.clock, started) {
            let us = clock().saturating_sub(started) as u32;
            self.stats.translate_us = self.stats.translate_us.wrapping_add(us);
            self.translate_frame_us += us;
            self.stats.translate_frame_max_us = self.stats.translate_frame_max_us.max(self.translate_frame_us);
        }
        entry
    }

    fn translate_new(&mut self, guest: &dyn Guest, block_key: u32, iw_bitmap: &mut [u32], ew_bitmap: &mut [u32]) -> Option<u32> {
        if self.shared_timing.as_ref() != Some(guest.timing()) {
            self.build_shared(guest, iw_bitmap, ew_bitmap);
        }
        let base = self.exec(self.next);
        let mut translator = Translator::with_scratch(guest, self.tramps, core::mem::take(&mut self.scratch));
        translator.liveness = self.liveness;
        let result = translator.translate(block_key, base, &mut self.out);
        self.scratch = translator.into_scratch();
        if let Err(fail) = result {
            if let Some(trace) = self.trace {
                trace(u32::MAX, fail as u32, block_key, 0);
            }
            self.rejected.insert(block_key);
            return None;
        }
        let mut out = core::mem::take(&mut self.out);
        let entry = self.install(guest, block_key, &mut out, base, iw_bitmap, ew_bitmap, true);
        self.out = out;
        entry
    }

    /// Place a translated block, laid out for exec address `base`, in the
    /// arena and make it reachable.
    fn install(
        &mut self,
        guest: &dyn Guest,
        block_key: u32,
        out: &mut Output,
        mut base: u32,
        iw_bitmap: &mut [u32],
        ew_bitmap: &mut [u32],
        publish: bool,
    ) -> Option<u32> {
        let bytes = out.words.len() * 4;
        for _ in 0..3 {
            let at = self.exec(self.next);
            if at != base {
                rv::relocate(&mut out.words, &out.calls, at);
                base = at;
            }
            let run = self.code.contiguous();
            // Reached the next chunk exactly at its start (the last block
            // ended on the boundary): it still has to be evicted first.
            if self.next / run != self.filling && self.next + bytes <= self.code.capacity() {
                let chunk = self.next / run;
                let start = (chunk * run).max(self.shared_end.max(self.tramp_end));
                self.evict(start, chunk * run + run, iw_bitmap, ew_bitmap);
                self.filling = chunk;
            }
            if self.next % run + bytes > run || self.next + bytes > self.code.capacity() {
                // Doesn't fit the rest of this chunk: continue in the next
                // one, wrapping around to the oldest, whose blocks are
                // evicted (the rest stay). Moved there below.
                let mut start = self.next.next_multiple_of(run);
                if start + bytes > self.code.capacity() {
                    start = 0;
                }
                let end = start + run;
                let start = start.max(self.shared_end.max(self.tramp_end));
                self.evict(start, end, iw_bitmap, ew_bitmap);
                self.next = start;
                self.filling = start / run;
                continue;
            }
            let offset = self.next;
            if let Some(dump) = self.dump {
                dump(block_key, base, &out.words);
            }
            self.code.write(offset, &out.words);
            #[cfg(debug_assertions)]
            {
                let words = self.code.capacity() / 4;
                self.owner.resize(words, u32::MAX);
                for word in &mut self.owner[offset / 4..offset / 4 + out.words.len()] {
                    *word = block_key;
                }
            }
            if publish {
                self.code.publish(offset, bytes);
            }
            self.next += bytes;
            let entry = base;
            self.blocks.insert(block_key, Block { entry, start: out.start, end: out.end, offset: offset as u32,
                #[cfg(debug_assertions)]
                len: bytes as u32,
                #[cfg(debug_assertions)]
                words: out.words.clone(),
            });
            mark(out.start, out.end, iw_bitmap, ew_bitmap, true);
            self.mark_pages(out.start, out.end);
            if block_key & super::CHECKED == 0 {
                self.insert_hash(guest, block_key, entry);
            }
            self.stats.blocks += 1;
            self.stats.guest_insns += out.guest_insns as u32;
            self.stats.bytes += bytes as u32;
            return Some(entry);
        }
        None
    }

    fn insert_hash(&mut self, guest: &dyn Guest, block_key: u32, entry: u32) {
        let thumb = block_key & 1 != 0;
        let refill = reload_cycles(guest.timing(), block_key & !1, thumb);
        self.hash[Self::slot(block_key)] = [block_key, entry, refill, 0];
    }

    /// Changes whenever code is evicted or flushed (see `link`).
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// Patch the link site at `site` to jump to the block for `target`.
    /// The caller must have read `epoch` before the exit that reported the
    /// site and checked it is unchanged: otherwise the site may be gone.
    pub fn link(&mut self, site: u32, target: u32, entry: u32) {
        if !self.blocks.contains_key(&target) {
            return;
        }
        let Some(offset) = self.code.offset_of(site) else {
            return;
        };
        #[cfg(debug_assertions)]
        assert!(
            self.blocks.values().any(|b| (b.offset..b.offset + b.len).contains(&(offset as u32))),
            "link site {site:#x} is not in a live block"
        );
        // An unpatched site still holds its jump to the exit stub.
        let original = self.code.read(offset);
        #[cfg(debug_assertions)]
        {
            assert_eq!(original & 0x7f, 0x6f, "site {site:#x} already patched ({original:#010x})");
            assert_eq!(self.blocks.get(&target).map(|b| b.entry), Some(entry), "stale entry for {target:#x}");
            assert!(!self.links.iter().any(|l| l.site == site), "site {site:#x} linked twice");
        }
        #[cfg(debug_assertions)]
        let source = self.owner[offset / 4];
        self.links.push(Link {
            site,
            original,
            target,
            #[cfg(debug_assertions)]
            source,
        });
        self.code.write(offset, &rv::far_jump(site, entry));
        self.code.publish(offset, 8);
        self.stats.links += 1;
    }

    /// Remove blocks covering the guest word at `addr`.
    pub fn invalidate(&mut self, addr: u32, iw_bitmap: &mut [u32], ew_bitmap: &mut [u32]) {
        let word = addr & !3;
        let victims: Vec<u32> = self
            .blocks
            .iter()
            .filter(|(_, block)| block.start < word.wrapping_add(4) && word < block.end && block.start >> 24 == addr >> 24)
            .map(|(&key, _)| key)
            .collect();
        for victim in victims {
            let Some(block) = self.blocks.remove(&victim) else { continue };
            let mut index = 0;
            while index < self.links.len() {
                let link = self.links[index];
                if link.target != victim {
                    index += 1;
                    continue;
                }
                if let Some(offset) = self.code.offset_of(link.site) {
                    #[cfg(debug_assertions)]
                    assert_eq!(self.owner[offset / 4], link.source, "invalidate unpatch: site {:#x} now owned by {:#x}, link from {:#x}", link.site, self.owner[offset / 4], link.source);
                    self.code.write(offset, &[link.original, NOP]);
                    self.code.publish(offset, 8);
                }
                self.links.swap_remove(index);
            }
            let slot = Self::slot(victim);
            if self.hash[slot][0] == victim {
                self.hash[slot] = [EMPTY, 0, 0, 0];
            }
            mark(block.start, block.end, iw_bitmap, ew_bitmap, false);
            self.stats.invalidated += 1;
        }
        // Blocks that still overlap the cleared range keep their bits.
        let remaining: Vec<(u32, u32)> = self
            .blocks
            .values()
            .filter(|block| matches!(block.start >> 24, 2 | 3))
            .map(|block| (block.start, block.end))
            .collect();
        for (start, end) in remaining {
            mark(start, end, iw_bitmap, ew_bitmap, true);
        }
        self.refresh_pages(iw_bitmap, ew_bitmap);
        self.rejected.clear();
    }

    /// Set the page summary bits for new code in `[start, end)` (work RAM
    /// only; ROM blocks need none).
    fn mark_pages(&mut self, start: u32, end: u32) {
        let (mask, iw) = match start >> 24 {
            3 => (0x7fffu32, true),
            2 => (0x3ffffu32, false),
            _ => return,
        };
        let mut page = (start & mask) >> 10;
        let last = (end.wrapping_sub(1) & mask) >> 10;
        loop {
            if iw {
                self.ctx.iw_pages |= 1 << (page & 31);
            } else if let Some(word) = self.ctx.ew_pages.get_mut((page >> 5) as usize) {
                *word |= 1 << (page & 31);
            }
            if page == last {
                break;
            }
            page = (page + 1) & (mask >> 10);
        }
    }

    /// Page summaries (1 KiB = 8 bitmap words) of the code bitmaps.
    fn refresh_pages(&mut self, iw_bitmap: &[u32], ew_bitmap: &[u32]) {
        let page = |bitmap: &[u32], index: usize| bitmap.get(index * 8..index * 8 + 8).is_some_and(|words| words.iter().any(|&w| w != 0));
        let mut iw = 0;
        for index in 0..32 {
            iw |= u32::from(page(iw_bitmap, index)) << index;
        }
        self.ctx.iw_pages = iw;
        let mut pages = [0; 8];
        for (word, bits) in pages.iter_mut().enumerate() {
            for bit in 0..32 {
                *bits |= u32::from(page(ew_bitmap, word * 32 + bit)) << bit;
            }
        }
        self.ctx.ew_pages = pages;
    }

    /// Point the context at the memory generated code uses.
    pub fn bind(&mut self, memory: &Memory) {
        #[cfg(target_arch = "riscv32")]
        {
            let ctx = &mut self.ctx;
            ctx.iwram = memory.iwram as u32;
            ctx.ewram = memory.ewram as u32;
            ctx.rom = memory.rom as u32;
            ctx.rom_len = memory.rom_len as u32;
            ctx.iw_bitmap = memory.iw_bitmap as u32;
            ctx.ew_bitmap = memory.ew_bitmap as u32;
            ctx.hash = self.hash.as_ptr() as u32;
            for (slot, helper) in self.helpers.iter().enumerate() {
                ctx.helpers[slot] = *helper as usize as u32;
            }
        }
        #[cfg(not(target_arch = "riscv32"))]
        {
            use super::emu::*;
            let emu = &mut self.emu;
            emu.map(IWRAM_BASE, memory.iwram, 0x8000);
            emu.map(EWRAM_BASE, memory.ewram, 0x40000);
            emu.map(ROM_BASE, memory.rom as *mut u8, memory.rom_len);
            emu.map(IWBMP_BASE, memory.iw_bitmap.cast(), IW_BITMAP_WORDS * 4);
            emu.map(EWBMP_BASE, memory.ew_bitmap.cast(), EW_BITMAP_WORDS * 4);
            emu.map(HASH_BASE, self.hash.as_mut_ptr().cast(), HASH_ENTRIES * 16);
            emu.map(CODE_BASE, self.code.host_ptr(), self.code.capacity());
            emu.map(CTX_BASE, (&mut *self.ctx as *mut JitCtx).cast(), off::SHARED);
            let ctx = &mut self.ctx;
            ctx.iwram = IWRAM_BASE;
            ctx.ewram = EWRAM_BASE;
            ctx.rom = ROM_BASE;
            ctx.rom_len = memory.rom_len as u32;
            ctx.iw_bitmap = IWBMP_BASE;
            ctx.ew_bitmap = EWBMP_BASE;
            ctx.hash = HASH_BASE;
            for (slot, helper) in ctx.helpers.iter_mut().enumerate() {
                *helper = HELPER_BASE + 16 * slot as u32;
            }
        }
    }

    /// Run generated code from `entry` until it exits.
    ///
    /// # Safety
    /// `bind` must describe live memory, and the context's `machine` must
    /// point at the emulator the helpers expect, with no other references
    /// to it in use.
    pub unsafe fn run(&mut self, entry: u32) {
        #[cfg(debug_assertions)]
        assert!(self.blocks.values().any(|b| b.entry == entry), "entering {entry:#x}, not a live block");
        #[cfg(debug_assertions)]
        if self.stats.entries % 512 == 0 {
            for (key, block) in &self.blocks {
                for (i, &want) in block.words.iter().enumerate() {
                    let offset = block.offset as usize + i * 4;
                    let at = self.exec(offset);
                    let patched = self.links.iter().any(|l| l.site == at || l.site.wrapping_add(4) == at);
                    let got = self.code.read(offset);
                    assert!(patched || got == want, "block {key:#x} word {i} at {at:#x}: {got:#010x}, translated {want:#010x}");
                }
            }
            for slot in self.hash.iter() {
                if slot[0] != EMPTY {
                    assert_eq!(self.blocks.get(&slot[0]).map(|b| b.entry), Some(slot[1]), "hash entry for {:#x} stale", slot[0]);
                }
            }
        }
        self.stats.entries += 1;
        self.ctx.status = 0;
        #[cfg(target_arch = "riscv32")]
        {
            self.code.prepare_execute();
            // SAFETY: `enter` is the published ENTER routine, which follows
            // the C calling convention and returns through EXIT.
            let enter: extern "C" fn(*mut JitCtx, u32) = unsafe { core::mem::transmute(self.enter as usize) };
            enter(&mut *self.ctx, entry);
        }
        #[cfg(not(target_arch = "riscv32"))]
        {
            let ctx: *mut JitCtx = &mut *self.ctx;
            // SAFETY: the caller guarantees the bound memory and context.
            unsafe { self.emu.call(self.enter, &[super::emu::CTX_BASE, entry], ctx, &self.helpers) };
        }
        if let Some(count) = self.stats.exits.get_mut((self.ctx.exit_info & 0xff) as usize) {
            *count += 1;
        }
        if let Some(trace) = self.trace {
            trace(entry, self.ctx.exit_info, self.ctx.r[15], self.ctx.cycles_left);
        }
    }

    pub fn emulated_steps(&self) -> u64 {
        #[cfg(not(target_arch = "riscv32"))]
        {
            self.emu.steps
        }
        #[cfg(target_arch = "riscv32")]
        {
            0
        }
    }

    /// Whether `block_key` could run now: it is in the hash table, or the
    /// frame's translation budget allows translating it. Cheap, for the
    /// interpreter to ask before every instruction.
    #[inline]
    pub fn can_run(&self, block_key: u32) -> bool {
        !self.over_budget() || self.hash[Self::slot(block_key)][0] == block_key
    }

    /// This frame's translation budget (blocks or time) is spent.
    fn over_budget(&self) -> bool {
        let factor = if self.extended { self.slow_frame_factor } else { 1 };
        (self.frame_budget != 0 && self.translated_this_frame >= self.frame_budget * factor)
            || (self.frame_us_budget != 0 && self.translate_frame_us >= self.frame_us_budget * factor)
    }

    /// This frame is slow already (much code interpreted): allow it
    /// `slow_frame_factor` times the translation.
    pub fn extend_budget(&mut self) {
        self.extended = true;
    }

    pub fn extended(&self) -> bool {
        self.extended
    }

    /// A frame is done: the translation budget starts over.
    pub fn new_frame(&mut self) {
        self.translated_this_frame = 0;
        self.translate_frame_us = 0;
        self.extended = false;
    }

    pub fn arena_used(&self) -> usize {
        self.next
    }
}

/// Set or clear code bits for guest `[start, end)` in work RAM.
fn mark(start: u32, end: u32, iw_bitmap: &mut [u32], ew_bitmap: &mut [u32], set: bool) {
    let (bitmap, mask) = match start >> 24 {
        3 => (iw_bitmap, 0x7fffu32),
        2 => (ew_bitmap, 0x3ffffu32),
        _ => return,
    };
    let mut addr = start & !3;
    while addr < end {
        let index = ((addr & mask) >> 2) as usize;
        if let Some(word) = bitmap.get_mut(index >> 5) {
            if set {
                *word |= 1 << (index & 31);
            } else {
                *word &= !(1 << (index & 31));
            }
        }
        addr += 4;
    }
}

/// Zeroed bitmaps for the bus.
pub fn bitmaps() -> (Box<[u32]>, Box<[u32]>) {
    (vec![0; IW_BITMAP_WORDS].into_boxed_slice(), vec![0; EW_BITMAP_WORDS].into_boxed_slice())
}
