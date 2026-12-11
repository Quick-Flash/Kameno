/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The translator's connection to the machine: entering generated code from
//! the batch loop, the slow-path helpers it calls, and tracking writes to
//! translated work RAM code.

use alloc::boxed::Box;

use super::{GameBoyAdvance, IWRAM_WORDS, SystemBus};
use crate::arm7tdmi::CpuState;
use crate::arm7tdmi::memory::{BusIO, MemoryAccess, MemoryInterface};
use crate::jit::code::CodeMemory;
use crate::jit::runtime::{self, Helper, Memory, Runtime, Stats};
use crate::jit::translate::Guest;
use crate::jit::{EXIT_SEQ, EXIT_THUMB, Exit, HELPER_LOAD, HELPER_SHIFT, HELPER_SLOTS, HELPER_STORE, JitCtx, LoadKind, key, reload_cycles, translatable};
use crate::ram::Words;

/// Code-write tracking kept by the bus (also for interpreter and DMA writes).
pub(super) struct CodeTrack {
    pub(super) iw: Box<[u32]>,
    pub(super) ew: Box<[u32]>,
    hits: [u32; 8],
    count: usize,
    /// Drop every block: too many hits, a RAM reset or a WAITCNT change.
    flush: bool,
    /// Writes to translated code, and flushes because too many came at once.
    pub(super) hit_total: u32,
    pub(super) overflows: u32,
}

impl CodeTrack {
    pub(super) fn new() -> Self {
        let (iw, ew) = runtime::bitmaps();
        Self { iw, ew, hits: [0; 8], count: 0, flush: false, hit_total: 0, overflows: 0 }
    }

    #[inline(always)]
    pub(super) fn write(&mut self, addr: u32) {
        let (bitmap, mask) = if addr >> 24 == 3 { (&self.iw, 0x7fff) } else { (&self.ew, 0x3ffff) };
        let index = ((addr & mask) >> 2) as usize;
        let bit = bitmap.get(index >> 5).map_or(0, |word| word >> (index & 31) & 1);
        if bit != 0 {
            self.hit(addr);
        }
    }

    #[cold]
    fn hit(&mut self, addr: u32) {
        self.hit_total += 1;
        if self.hits[..self.count].contains(&addr) {
            return;
        }
        match self.hits.get_mut(self.count) {
            Some(slot) => {
                *slot = addr;
                self.count += 1;
            }
            None => {
                self.overflows += u32::from(!self.flush);
                self.flush = true;
            }
        }
    }

    pub(super) fn flush_all(&mut self) {
        self.flush = true;
    }

    fn pending(&self) -> bool {
        self.count != 0 || self.flush
    }
}

struct View<'a, R: AsRef<[u32]>, I: Words<IWRAM_WORDS>>(&'a SystemBus<R, I>);

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> View<'_, R, I> {
    fn word(&self, addr: u32) -> Option<u32> {
        let bus = self.0;
        match addr >> 24 {
            2 => Some(bus.ewram.read_32(addr)),
            3 => Some(bus.iwram.read_32(addr)),
            8..=13 => bus.rom_word(addr).or_else(|| {
                // 0xC0-0xCF: plain ROM unless the RTC's GPIO port reads back.
                if bus.gpio_read(addr).is_some() {
                    return None;
                }
                let offset = (addr & super::ROM_MASK & !3) as usize;
                let bytes = bus.rom_bytes().get(offset..)?.first_chunk::<4>()?;
                Some(u32::from_le_bytes(*bytes))
            }),
            _ => None,
        }
    }
}

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> Guest for View<'_, R, I> {
    fn timing(&self) -> &[[[u8; 2]; 2]; 16] {
        &self.0.timing
    }

    fn peek16(&self, addr: u32) -> Option<u16> {
        self.word(addr).map(|word| (word >> ((addr & 2) * 8)) as u16)
    }

    fn peek32(&self, addr: u32) -> Option<u32> {
        self.word(addr)
    }

    fn rom_constant(&self, addr: u32) -> bool {
        matches!(addr >> 24, 8..=13) && self.0.rom_word(addr).is_some()
    }
}

/// Untimed read of the instruction at `addr` for refilling the pipeline.
fn peek_code<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>>(bus: &mut SystemBus<R, I>, addr: u32, thumb: bool) -> u32 {
    let word = match addr >> 24 {
        0 => {
            let base = addr & !3;
            u32::from_le_bytes(core::array::from_fn(|i| {
                let byte_addr = base + i as u32;
                match &bus.bios {
                    Some(bios) => bios.get(byte_addr as usize).copied().unwrap_or(0),
                    None => super::firmware_irq_byte(byte_addr),
                }
            }))
        }
        2 => bus.ewram.read_32(addr),
        3 => bus.iwram.read_32(addr),
        5..=7 => {
            let base = addr & !3;
            u32::from_le_bytes(core::array::from_fn(|i| bus.video.read_8(base + i as u32)))
        }
        8..=13 => View(bus).word(addr).unwrap_or(0),
        _ => 0,
    };
    if thumb { (word >> ((addr & 2) * 8)) & 0xffff } else { word }
}

unsafe fn machine<'a, R: AsRef<[u32]>, I: Words<IWRAM_WORDS>>(ctx: &JitCtx) -> &'a mut GameBoyAdvance<R, I> {
    // SAFETY: `jit_try` stores a pointer to the running machine and does not
    // touch the machine while generated code runs.
    unsafe { &mut *(ctx.machine as *mut GameBoyAdvance<R, I>) }
}

fn sync_in<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>>(bus: &mut SystemBus<R, I>, ctx: &JitCtx) {
    bus.ticks = ctx.budget.wrapping_sub(ctx.cycles_left as u32);
    bus.effects = ctx.effects;
}

fn sync_out<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>>(bus: &SystemBus<R, I>, ctx: &mut JitCtx) {
    ctx.cycles_left = ctx.budget.wrapping_sub(bus.ticks) as i32;
    ctx.effects = bus.effects;
}

fn access(op: u32) -> MemoryAccess {
    if op >> 4 & 1 != 0 { MemoryAccess::Seq } else { MemoryAccess::NonSeq }
}

unsafe extern "C" fn helper_load<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>>(ctx: *mut JitCtx, addr: u32, _: u32, op: u32) -> u64 {
    // SAFETY: generated code passes the live context.
    let ctx = unsafe { &mut *ctx };
    let machine = unsafe { machine::<R, I>(ctx) };
    let bus = &mut machine.cpu.bus;
    sync_in(bus, ctx);
    let access = access(op);
    let value = match LoadKind::from_index(op & 15) {
        LoadKind::U8 => u32::from(bus.load_8(addr, access)),
        LoadKind::S8 => bus.load_8(addr, access) as i8 as i32 as u32,
        LoadKind::U16 if addr & 1 != 0 => {
            let value = u32::from(bus.load_16(addr & !1, access)).rotate_right(8);
            ctx.c = value >> 31;
            value
        }
        LoadKind::U16 => u32::from(bus.load_16(addr, access)),
        LoadKind::S16 if addr & 1 != 0 => bus.load_8(addr, access) as i8 as i32 as u32,
        LoadKind::S16 => bus.load_16(addr, access) as i16 as i32 as u32,
        LoadKind::Word if addr & 3 != 0 => {
            let value = bus.load_32(addr & !3, access).rotate_right((addr & 3) * 8);
            ctx.c = value >> 31;
            value
        }
        LoadKind::Word | LoadKind::Raw32 => bus.load_32(addr, access),
    };
    // A timer read limits idle-loop skips (see `skip_limit`): end this run
    // there, moving the budget and the snapshot time (both counted from
    // the budget) together. The limit stays for `skip_idle_loop`, which
    // may run next (a loop exit); one already passed is dropped.
    bus.expire_skip_limit();
    let limit = bus.skip_limit;
    let end = bus.cycles + u64::from(ctx.budget);
    if limit < end {
        let early = (end - limit) as u32;
        ctx.budget = ctx.budget.wrapping_sub(early);
        ctx.snap_cycles_left = ctx.snap_cycles_left.wrapping_sub(early as i32);
    }
    sync_out(bus, ctx);
    u64::from(value)
}

unsafe extern "C" fn helper_store<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>>(ctx: *mut JitCtx, addr: u32, value: u32, op: u32) -> u64 {
    // SAFETY: as in `helper_load`.
    let ctx = unsafe { &mut *ctx };
    let machine = unsafe { machine::<R, I>(ctx) };
    let bus = &mut machine.cpu.bus;
    sync_in(bus, ctx);
    let access = access(op);
    match op & 15 {
        0 => bus.store_8(addr, value as u8, access),
        1 => bus.store_16(addr, value as u16, access),
        _ => bus.store_32(addr, value, access),
    }
    sync_out(bus, ctx);
    let status = u32::from(bus.batch_break || bus.code.pending());
    ctx.status |= status;
    u64::from(status)
}

/// The interpreter's register-specified barrel shift: `(result, carry)`.
pub(crate) fn shift_by_register(kind: u32, val: u32, amount: u32, carry: bool) -> (u32, bool) {
    match (kind, amount) {
        (_, 0) => (val, carry),
        (0, 1..=31) => (val << amount, (val >> (32 - amount)) & 1 != 0),
        (0, 32) => (0, val & 1 != 0),
        (0, _) => (0, false),
        (1, 1..=31) => (val >> amount, (val >> (amount - 1)) & 1 != 0),
        (1, 32) => (0, val >> 31 != 0),
        (1, _) => (0, false),
        (2, 1..=31) => (((val as i32) >> amount) as u32, (val >> (amount - 1)) & 1 != 0),
        (2, _) => (((val as i32) >> 31) as u32, val >> 31 != 0),
        _ => {
            let result = val.rotate_right(amount % 32);
            (result, result >> 31 != 0)
        }
    }
}

unsafe extern "C" fn helper_shift(ctx: *mut JitCtx, val: u32, amount: u32, kind: u32) -> u64 {
    // SAFETY: generated code passes the live context.
    let ctx = unsafe { &mut *ctx };
    let (result, carry) = shift_by_register(kind, val, amount & 0xff, ctx.c != 0);
    u64::from(result) | u64::from(carry) << 32
}

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> GameBoyAdvance<R, I> {
    /// Run guest code through the block translator from now on. Generated
    /// code goes to `code`.
    pub fn enable_jit(&mut self, code: Box<dyn CodeMemory>) {
        let mut helpers: [Helper; HELPER_SLOTS] = [helper_shift; HELPER_SLOTS];
        helpers[HELPER_LOAD] = helper_load::<R, I>;
        helpers[HELPER_STORE] = helper_store::<R, I>;
        helpers[HELPER_SHIFT] = helper_shift;
        self.jit = Some(Box::new(Runtime::new(code, helpers)));
        self.cpu.bus.code.flush_all();
    }

    /// Compute every flag (exact intermediate states, for comparisons).
    pub fn set_jit_flag_liveness(&mut self, enabled: bool) {
        if let Some(jit) = &mut self.jit {
            jit.liveness = enabled;
            self.cpu.bus.code.flush_all();
        }
    }

    /// Debug hook for each translated block: (key, exec address, words).
    pub fn set_jit_dump(&mut self, dump: fn(u32, u32, &[u32])) {
        if let Some(jit) = &mut self.jit {
            jit.dump = Some(dump);
        }
    }

    /// Debug hook after each run of generated code.
    pub fn set_jit_trace(&mut self, trace: fn(u32, u32, u32, i32)) {
        if let Some(jit) = &mut self.jit {
            jit.trace = Some(trace);
        }
    }

    /// Interpret without discarding translations (for A/B measurements).
    pub fn set_jit_paused(&mut self, paused: bool) {
        if let Some(jit) = &mut self.jit {
            jit.paused = paused;
        }
    }

    pub fn jit_paused(&self) -> bool {
        self.jit.as_ref().is_some_and(|jit| jit.paused)
    }

    /// Translate at most `blocks` new blocks per frame (0: no limit).
    pub fn set_jit_frame_budget(&mut self, blocks: u32) {
        if let Some(jit) = &mut self.jit {
            jit.frame_budget = blocks;
        }
    }

    /// Limit translation to `us` microseconds per frame (needs a clock).
    pub fn set_jit_frame_time_budget(&mut self, us: u32) {
        if let Some(jit) = self.jit.as_mut() {
            jit.frame_us_budget = us;
        }
    }

    /// Allow `factor` times the translation budget in a frame that has
    /// already interpreted much code (a scene loading).
    pub fn set_jit_slow_frame_factor(&mut self, factor: u32) {
        if let Some(jit) = self.jit.as_mut() {
            jit.slow_frame_factor = factor;
        }
    }

    /// A microsecond clock, for translation time in the statistics.
    pub fn set_jit_clock(&mut self, clock: fn() -> u64) {
        if let Some(jit) = &mut self.jit {
            jit.clock = Some(clock);
        }
    }

    /// Reset the per-frame translation peak (after reading the statistics).
    pub fn reset_jit_translate_peak(&mut self) {
        if let Some(jit) = &mut self.jit {
            jit.stats.translate_frame_max_us = 0;
        }
    }

    pub(super) fn jit_new_frame(&mut self) {
        if let Some(jit) = &mut self.jit {
            jit.new_frame();
        }
        self.jit_frame_interpreted = self.cpu.bus.work.interpreted;
    }

    /// Translation budget for a slow frame: this many instructions
    /// interpreted in it.
    const SLOW_FRAME_INTERPRETED: u32 = 3_000;

    pub fn disable_jit(&mut self) {
        self.jit = None;
    }

    /// Writes to translated code, and flushes forced by bursts of them.
    pub fn jit_code_writes(&self) -> (u32, u32) {
        (self.cpu.bus.code.hit_total, self.cpu.bus.code.overflows)
    }

    pub fn jit_stats(&self) -> Option<Stats> {
        self.jit.as_ref().map(|jit| jit.stats)
    }

    /// RISC-V instructions the host emulator ran (0 on the device).
    pub fn jit_emulated_steps(&self) -> u64 {
        self.jit.as_ref().map_or(0, |jit| jit.emulated_steps())
    }

    fn jit_maintain(&mut self, jit: &mut Runtime) {
        let code = &mut self.cpu.bus.code;
        if !code.pending() {
            return;
        }
        if code.flush {
            jit.flush(&mut code.iw, &mut code.ew);
        } else {
            for index in 0..code.count {
                let addr = code.hits[index];
                jit.invalidate(addr, &mut code.iw, &mut code.ew);
            }
        }
        code.count = 0;
        code.flush = false;
    }

    /// Start translating deferred ROM code in a worker that another task
    /// runs (see [`crate::jit::background`]).
    ///
    /// # Safety
    ///
    /// The worker reads the ROM in place: the machine must not move while
    /// the worker exists (dropping the machine stops it first).
    pub unsafe fn jit_worker(&mut self) -> Option<crate::jit::background::Worker> {
        let rom = self.cpu.bus.rom.as_ref();
        self.jit.as_mut().map(|jit| jit.worker(rom))
    }

    fn jit_install_ready(&mut self) {
        let Some(jit) = self.jit.as_mut() else {
            return;
        };
        let bus = &mut self.cpu.bus;
        let (iw, ew) = (&mut bus.code.iw as *mut Box<[u32]>, &mut bus.code.ew as *mut Box<[u32]>);
        let view = View(&self.cpu.bus);
        // SAFETY: as in `jit_block`.
        unsafe { jit.install_ready(&view, &mut *iw, &mut *ew) }
    }

    fn jit_block(&mut self, jit: &mut Runtime, block_key: u32) -> Option<u32> {
        if !translatable(block_key & !crate::jit::CHECKED) {
            return None;
        }
        let bus = &mut self.cpu.bus;
        let (iw, ew) = (&mut bus.code.iw as *mut Box<[u32]>, &mut bus.code.ew as *mut Box<[u32]>);
        let view = View(&self.cpu.bus);
        // SAFETY: the bitmaps are separate fields from everything `view`
        // reads (timing, RAM and ROM).
        unsafe { jit.block(&view, block_key, &mut *iw, &mut *ew) }
    }

    /// Run translated code from the current instruction. Returns false if
    /// nothing ran (the interpreter should step).
    pub(super) fn jit_try(&mut self, budget: u32) -> bool {
        if !matches!(self.cpu.next_fetch_access(), MemoryAccess::Seq) {
            return false;
        }
        let pc = self.cpu.get_next_pc();
        let thumb = self.cpu.cpsr.state() == CpuState::THUMB;
        let size = if thumb { 2 } else { 4 };
        if pc == self.jit_skip {
            // Still in that straight run. A block starting inside it is
            // entered after the next branch instead.
            self.jit_skip = pc.wrapping_add(size);
            return false;
        }
        if !translatable(pc) {
            return false;
        }
        let Some(jit) = self.jit.as_ref() else {
            return false;
        };
        if jit.paused {
            return false;
        }
        if jit.ready() {
            self.jit_install_ready();
        }
        let Some(jit) = self.jit.as_mut() else {
            return false;
        };
        if !jit.can_run(key(pc, thumb)) {
            jit.request(key(pc, thumb), &self.cpu.bus.timing);
            let interpreted = self.cpu.bus.work.interpreted.wrapping_sub(self.jit_frame_interpreted);
            if interpreted < Self::SLOW_FRAME_INTERPRETED || jit.extended() {
                self.jit_skip = pc.wrapping_add(size);
                return false;
            }
            if let Some(jit) = self.jit.as_mut() {
                jit.extend_budget();
            }
        }
        let Some(mut jit) = self.jit.take() else {
            return false;
        };
        self.jit_maintain(&mut jit);
        let Some(mut entry) = self.jit_block(&mut jit, key(pc, thumb)) else {
            self.jit = Some(jit);
            return false;
        };

        let start_ticks = self.cpu.bus.ticks;
        let bus = &mut self.cpu.bus;
        // A pending idle-skip limit (see `skip_limit`) ends this run, as in
        // `helper_load`: the loop may be checked before the next read.
        bus.expire_skip_limit();
        let limit = bus.skip_limit;
        let budget = if limit < bus.cycles + u64::from(budget) {
            (limit - bus.cycles) as u32
        } else {
            budget
        };
        let memory = Memory {
            iwram: bus.iwram.as_mut_ptr(),
            ewram: bus.ewram.as_mut_ptr(),
            rom: bus.rom.as_ref().as_ptr().cast(),
            rom_len: bus.rom.as_ref().len() * 4,
            iw_bitmap: bus.code.iw.as_mut_ptr(),
            ew_bitmap: bus.code.ew.as_mut_ptr(),
        };
        jit.bind(&memory);
        {
            let ctx = &mut jit.ctx;
            super::copy_registers(&mut ctx.r[..15], &self.cpu.gpr);
            ctx.set_cpsr_flags(self.cpu.cpsr.get());
            ctx.budget = budget;
            ctx.cycles_left = budget.wrapping_sub(self.cpu.bus.ticks) as i32;
            ctx.effects = self.cpu.bus.effects;
            (ctx.last_target, ctx.last_effects) = self.cpu.bus.last_branch;
            ctx.machine = self as *mut Self as usize;
            ctx.control = self.cpu.cpsr.get() & 0x0fff_ffff;
            ctx.snap_updated = 0;
            ctx.snap_valid = u32::from(self.last_loop.is_some());
            if let Some(snapshot) = &self.last_loop {
                // Snapshot time as cycles left in this batch (larger: earlier).
                // It may lie inside this batch (taken by an earlier run).
                let since_base = snapshot.cycles as i64 - self.cpu.bus.cycles as i64;
                let left = i64::from(budget) - since_base;
                ctx.snap_cycles_left = left.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                ctx.snap_pc = snapshot.pc;
                ctx.snap_cpsr = snapshot.cpsr;
                ctx.snap_effects = snapshot.effects;
                super::copy_registers(&mut ctx.snap_r, &snapshot.registers);
            }
        }
        let (resume_pc, resume_thumb, resume_seq) = loop {
            // SAFETY: memory is bound above and the machine is not used
            // until the call returns.
            unsafe { jit.run(entry) };
            let info = jit.ctx.exit_info;
            let at = jit.ctx.r[15];
            let state_thumb = info & EXIT_THUMB != 0;
            match Exit::from_info(info) {
                Exit::Link => {
                    // A direct branch's target, or a block's checked copy.
                    let site = jit.ctx.exit_aux;
                    let target_thumb = at & 1 != 0;
                    let target = at & !1 & !crate::jit::CHECKED;
                    self.cpu.bus.effects = jit.ctx.effects;
                    let epoch = jit.epoch();
                    if let Some(next) = self.jit_block(&mut jit, at) {
                        // Translating may have evicted the block holding the site.
                        if jit.epoch() == epoch {
                            jit.link(site, at, next);
                        }
                        if jit.ctx.cycles_left > 0 {
                            entry = next;
                            continue;
                        }
                    }
                    break (target, target_thumb, true);
                }
                Exit::Indirect => {
                    let target_thumb = at & 1 != 0;
                    let target = if target_thumb { at & !1 } else { at & !3 };
                    let refill = reload_cycles(&self.cpu.bus.timing, target, target_thumb);
                    jit.ctx.cycles_left -= refill as i32;
                    if jit.ctx.cycles_left > 0
                        && let Some(next) = self.jit_block(&mut jit, key(target, target_thumb))
                    {
                        entry = next;
                        continue;
                    }
                    break (target, target_thumb, true);
                }
                Exit::Loop => {
                    self.cpu.bus.loop_branch = true;
                    self.cpu.bus.batch_break = true;
                    break (at, state_thumb, info & EXIT_SEQ != 0);
                }
                Exit::Budget | Exit::Status | Exit::Interp => break (at, state_thumb, info & EXIT_SEQ != 0),
            }
        };

        let ctx = &jit.ctx;
        if ctx.snap_updated != 0 {
            let ticks = ctx.budget.wrapping_sub(ctx.snap_cycles_left as u32);
            let cycles = self.cpu.bus.cycles + u64::from(ticks);
            // In place: building a new snapshot zeroes or copies its
            // registers through the ROM's `memset`/`memcpy`.
            let snapshot = self.last_loop.get_or_insert_with(|| super::LoopSnapshot {
                pc: 0,
                cpsr: 0,
                registers: [0; 15],
                effects: 0,
                cycles: 0,
            });
            (snapshot.pc, snapshot.cpsr, snapshot.effects, snapshot.cycles) = (ctx.snap_pc, ctx.snap_cpsr, ctx.snap_effects, cycles);
            super::copy_registers(&mut snapshot.registers, &ctx.snap_r);
        }
        super::copy_registers(&mut self.cpu.gpr, &ctx.r[..15]);
        let cpsr = (self.cpu.cpsr.get() & 0x0fff_ffff) | ctx.cpsr_flags();
        self.cpu.cpsr.set(cpsr);
        let bus = &mut self.cpu.bus;
        bus.ticks = ctx.budget.wrapping_sub(ctx.cycles_left as u32);
        bus.effects = ctx.effects;
        bus.last_branch = (ctx.last_target, ctx.last_effects);
        let size = if resume_thumb { 2 } else { 4 };
        let decoded = peek_code(bus, resume_pc, resume_thumb);
        let prefetched = peek_code(bus, resume_pc.wrapping_add(size), resume_thumb);
        self.cpu.resume(resume_pc, resume_thumb, resume_seq, decoded, prefetched);
        self.jit = Some(jit);
        // Back where it started without running anything (a block whose
        // budget-checked copy could not be made yet): let the interpreter step.
        !(resume_pc == pc && resume_thumb == thumb && self.cpu.bus.ticks == start_ticks)
    }
}
