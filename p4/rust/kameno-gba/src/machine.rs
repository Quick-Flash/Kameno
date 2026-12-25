/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use alloc::boxed::Box;

use crate::arm7tdmi::{
    Arm7tdmiCore, CpuMode, CpuState,
    exception::IRQ_STUB_RETURN,
    memory::{Addr, BusIO, MemoryAccess, MemoryInterface},
};
use crate::audio::Audio;
use crate::dma::{Channel, Transfer, Trigger};
use crate::ram::{Ram, Words, word_bytes, zeroed_words};
use crate::rtc::{self, Rtc};
use crate::save::{Save, SaveType};
use crate::timer::Timer;
use crate::video::{FrameRenderer, Gpu, GpuMemoryMappedIO, RenderMode};

pub const BIOS_SIZE: usize = 0x4000;
pub const MAX_ROM_SIZE: usize = 32 * 1024 * 1024;
pub const MASTER_CLOCK_HZ: u32 = 16_777_216;
pub const AUDIO_RATE: u32 = 32_768;
/// Interleaved stereo samples sufficient for one steady-state GBA frame.
pub const AUDIO_FRAME_SAMPLES: usize = 1100;
const AUDIO_CYCLES: u64 = (MASTER_CLOCK_HZ / AUDIO_RATE) as u64;

const GAMEPAK: u32 = 0x0800_0000;
pub(crate) const ROM_MASK: u32 = 0x01ff_ffff;
const INTERRUPTS: u16 = 0x3fff;

/// Minimal guest IRQ trampoline for high-level BIOS mode. The game supplies
/// the ARM callback address at the top of mirrored internal work RAM.
///
/// The CPU core runs it in one go where it can (`irq_through_stub` and
/// `return_through_stub`, which must match it).
fn firmware_irq_byte(address: u32) -> u8 {
    const IRQ: [u32; 6] = [
        0xe92d_500f, // push {r0-r3,r12,lr}
        0xe3a0_0301, // mov r0, #0x04000000
        0xe1a0_e00f, // mov lr, pc
        0xe510_f004, // ldr pc, [r0, #-4]
        0xe8bd_500f, // pop {r0-r3,r12,lr}
        0xe25e_f004, // subs pc, lr, #4
    ];
    let word = match address >> 2 {
        6 => 0xea00_0038, // branch to 0x100
        slot @ 64..=69 => IRQ[(slot - 64) as usize],
        _ => 0xeaff_fffe, // unimplemented exception vector
    };
    (word >> ((address & 3) * 8)) as u8
}

/// What reads past the cartridge space give. A real GBA gives the opcodes it
/// fetched last; this is a Thumb `nop` twice, as following the fetches would
/// cost every instruction. It must not be zero: The Minish Cap reads a list
/// there after its introduction, and only a nonzero length ends it.
const OPEN_BUS: u32 = 0x46c0_46c0;

/// More than either half of the stub takes with its stack in work RAM.
const STUB_CYCLES: u64 = 32;

// Quarter-wave 1.14 fixed-point sine for the BIOS affine services.
const SINE_1_14: [i32; 65] = [
    0, 402, 803, 1205, 1605, 2005, 2404, 2801, 3196, 3589, 3980, 4369, 4756, 5139, 5519, 5896,
    6269, 6639, 7005, 7366, 7723, 8075, 8423, 8765, 9102, 9434, 9759, 10079, 10393, 10701, 11002,
    11297, 11585, 11866, 12139, 12406, 12665, 12916, 13159, 13395, 13622, 13842, 14053, 14255,
    14449, 14634, 14810, 14978, 15136, 15286, 15426, 15557, 15678, 15790, 15892, 15985, 16069,
    16142, 16206, 16260, 16305, 16339, 16364, 16379, 16384,
];

fn sine(angle: u8) -> i32 {
    let index = usize::from(angle & 63);
    let value = SINE_1_14[if angle & 64 == 0 { index } else { 64 - index }];
    if angle & 128 == 0 { value } else { -value }
}

/// The BIOS's arc tangent (`ArcTan`): of a slope with 14 fraction bits, in
/// 65536ths of a turn.
fn arc_tan(slope: i32) -> i32 {
    let square = -(slope.wrapping_mul(slope) >> 14);
    let sum = [0x390, 0x91c, 0xfb6, 0x16aa, 0x2081, 0x3651, 0xa2f9]
        .iter()
        .fold(0xa9i32, |sum, term| (sum.wrapping_mul(square) >> 14) + term);
    slope.wrapping_mul(sum) >> 16
}

/// The BIOS's `ArcTan2`: the direction of (x, y), 0 to 0xffff for a turn.
fn arc_tan2(x: i32, y: i32) -> u16 {
    let slope = |a: i32, b: i32| arc_tan((a << 14).wrapping_div(b));
    let angle = if y == 0 {
        if x < 0 { 0x8000 } else { 0 }
    } else if x == 0 {
        if y < 0 { 0xc000 } else { 0x4000 }
    } else if x.unsigned_abs() >= y.unsigned_abs() {
        slope(y, x) + if x < 0 { 0x8000 } else { 0 }
    } else {
        (if y < 0 { 0xc000 } else { 0x4000 }) - slope(x, y)
    };
    angle as u16
}

/// Little-endian ROM words from cartridge bytes, zero-padded to a whole word.
/// The emulator reads ROM as words; a host that already holds the ROM in
/// 4-byte-aligned memory can view it as words instead of copying.
pub fn rom_words(bytes: &[u8]) -> alloc::vec::Vec<u32> {
    bytes
        .chunks(4)
        .map(|chunk| {
            let mut word = [0; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            u32::from_le_bytes(word)
        })
        .collect()
}

/// Boot can start with a locally supplied BIOS or directly at the cartridge entry.
pub enum Boot {
    Bios(Box<[u8; BIOS_SIZE]>),
    Cartridge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    RomTooShort,
    RomTooLarge,
}

/// A bounded run result. The frame remains readable until emulation resumes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunResult {
    BudgetReached,
    FrameReady,
}

/// Snapshot for the headless debugger and hardware test logs.
#[derive(Debug, Clone, Copy)]
pub struct CpuStatus {
    pub pc: u32,
    pub cpsr: u32,
    pub next_opcode: u32,
    pub irq_enabled: u16,
    pub irq_pending: u16,
    pub irq_master: bool,
    pub irq_vector: u32,
}

/// Counts of emulation work since boot, for finding slow frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct Work {
    /// Instructions run by the interpreter inside batches.
    pub interpreted: u32,
    /// DMA transfer units.
    pub dma_units: u32,
    /// High-level BIOS calls, and the bus accesses they made.
    pub bios_calls: u32,
    pub bios_accesses: u32,
    /// The most recent BIOS call.
    pub last_bios_call: u8,
}

/// Words of internal work RAM (32 KiB), the GBA's fastest memory.
pub const IWRAM_WORDS: usize = 0x2000;

#[cfg(feature = "jit")]
#[path = "machine_jit.rs"]
mod jit_glue;

pub struct GameBoyAdvance<R: AsRef<[u32]>, I: Words<IWRAM_WORDS> = Box<[u32; IWRAM_WORDS]>> {
    /// Block translator, when enabled (see `enable_jit`). First, so it is
    /// dropped first: dropping it stops a background worker reading the ROM.
    #[cfg(feature = "jit")]
    jit: Option<Box<crate::jit::runtime::Runtime>>,
    cpu: Arm7tdmiCore<SystemBus<R, I>>,
    /// State at the most recent loop branch, for idle-loop detection.
    last_loop: Option<LoopSnapshot>,
}

/// Machine state at the end of a loop iteration. Two equal snapshots with
/// no memory writes (or time-dependent reads) between them mean every later
/// iteration is identical until a scheduled event changes something.
#[derive(Clone, Copy, PartialEq, Eq)]
struct LoopSnapshot {
    pc: u32,
    cpsr: u32,
    registers: [u32; 15],
    effects: u32,
    cycles: u64,
}

/// Copy 15 registers in two halves: a single 60-byte copy becomes a call
/// to the ROM's `memcpy` on RISC-V (LLVM inlines at most 8 stores), and
/// this runs at every entry to and exit from translated code and at every
/// idle-loop check.
#[inline(always)]
fn copy_registers(to: &mut [u32], from: &[u32]) {
    to[..8].copy_from_slice(&from[..8]);
    to[8..15].copy_from_slice(&from[8..15]);
}

/// Whether two register sets are equal, without the ROM's `memcmp`.
#[inline(always)]
fn same_registers(a: &[u32; 15], b: &[u32; 15]) -> bool {
    a.iter().zip(b).fold(0, |differ, (a, b)| differ | (a ^ b)) == 0
}

impl<R: AsRef<[u32]>> GameBoyAdvance<R> {
    pub fn new(rom: R, boot: Boot) -> Result<Self, LoadError> {
        let kind = SaveType::detect(word_bytes(rom.as_ref()));
        Self::with_save_type(rom, boot, kind)
    }

    pub fn with_save_type(rom: R, boot: Boot, kind: SaveType) -> Result<Self, LoadError> {
        Self::with_memory(rom, boot, kind, zeroed_words())
    }
}

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> GameBoyAdvance<R, I> {
    /// Like [`new`](GameBoyAdvance::new), with internal work RAM in `iwram`,
    /// which the host may place in faster memory. It is cleared first.
    pub fn with_memory(rom: R, boot: Boot, kind: SaveType, iwram: I) -> Result<Self, LoadError> {
        let size = rom.as_ref().len() * 4;
        if size < 0xc0 {
            return Err(LoadError::RomTooShort);
        }
        if size > MAX_ROM_SIZE {
            return Err(LoadError::RomTooLarge);
        }
        let bios = match boot {
            Boot::Bios(bytes) => Some(bytes),
            Boot::Cartridge => None,
        };
        let mut cpu = Arm7tdmiCore::new(SystemBus::new(rom, bios, kind, iwram));
        if cpu.bus.bios.is_none() {
            cpu.bus.video.skip_bios();
            cpu.cpsr.set(0x5f);
            cpu.banks.gpr_banked_r13[2] = 0x0300_7fa0;
            cpu.banks.gpr_banked_r13[3] = 0x0300_7fe0;
            cpu.gpr[13] = 0x0300_7f00;
            cpu.pc = GAMEPAK;
        }
        cpu.reload_pipeline32();
        Ok(Self {
            cpu,
            last_loop: None,
            #[cfg(feature = "jit")]
            jit: None,
        })
    }

    /// Bits use the native GBA order. Set bits mean pressed.
    pub fn set_keys(&mut self, keys: u16) {
        self.cpu.bus.keyinput = !keys & 0x03ff;
        self.cpu.bus.update_key_irq();
    }

    pub fn attach_tail(&mut self, tail: crate::packed::Tail) {
        if tail.rtc && self.cpu.bus.rtc.is_none() {
            self.cpu.bus.rtc = Some(Rtc::new());
        }
        self.cpu.bus.tail = Some(tail);
    }

    /// Whether the cartridge has a real-time clock.
    pub fn has_rtc(&self) -> bool {
        self.cpu.bus.rtc.is_some()
    }

    /// Wall-clock time for the cartridge RTC, in Unix seconds. Call it at
    /// least once a second while running; the guest latches it on each read.
    pub fn set_rtc_time(&mut self, unix_seconds: i64) {
        if let Some(rtc) = &mut self.cpu.bus.rtc {
            rtc.set_time(unix_seconds);
        }
    }

    pub fn save_type(&self) -> SaveType {
        self.cpu.bus.save.kind()
    }

    pub fn save_data(&self) -> &[u8] {
        self.cpu.bus.save.bytes()
    }

    pub fn load_save(&mut self, bytes: &[u8]) -> bool {
        self.cpu.bus.save.load(bytes)
    }

    pub fn save_dirty(&self) -> bool {
        self.cpu.bus.save.is_dirty()
    }

    /// Call once the current save bytes have been persisted.
    pub fn mark_save_clean(&mut self) {
        self.cpu.bus.save.mark_clean();
    }

    /// Copy the buffered native-rate PCM and clear the producer buffer.
    pub fn copy_audio(&mut self, output: &mut [i16]) -> usize {
        self.cpu.bus.catch_up_audio();
        let samples = self.cpu.bus.audio_samples.min(output.len() & !1);
        output[..samples].copy_from_slice(&self.cpu.bus.pcm[..samples]);
        self.cpu.bus.audio_samples = 0;
        samples
    }

    pub fn unhandled_bios_call(&self) -> Option<u8> {
        self.cpu.bus.unhandled_bios_call
    }

    pub fn cpu_status(&self) -> CpuStatus {
        let bus = &self.cpu.bus;
        let irq_vector = bus.iwram.read_32(0x7ffc);
        CpuStatus {
            pc: self.cpu.get_next_pc(),
            cpsr: self.cpu.cpsr.get(),
            next_opcode: self.cpu.get_decoded_opcode(),
            irq_enabled: bus.enabled_irq,
            irq_pending: bus.irq_flags,
            irq_master: bus.irq_master,
            irq_vector,
        }
    }

    /// Work counters since boot (see [`Work`]).
    pub fn work(&self) -> Work {
        self.cpu.bus.work
    }

    /// General registers r0-r14 (for host debugging tools).
    pub fn registers(&self) -> [u32; 15] {
        self.cpu.gpr
    }

    pub fn cycles(&self) -> u64 {
        self.cpu.bus.now()
    }

    /// Draw (or skip drawing) the coming frames. A skipped frame leaves the
    /// previous picture in [`frame`](Self::frame); emulation is unaffected.
    pub fn set_rendering(&mut self, rendering: bool) {
        self.set_render_mode(if rendering {
            RenderMode::Inline
        } else {
            RenderMode::Skip
        });
    }

    /// Choose where scanlines are drawn. In [`RenderMode::Deferred`], call
    /// [`hand_off_frame`](Self::hand_off_frame) at each [`RunResult::FrameReady`].
    pub fn set_render_mode(&mut self, mode: RenderMode) {
        self.cpu.bus.video.set_mode(mode);
    }

    /// Give `target` the frame that just ended, to draw with
    /// [`FrameRenderer::render`]. Only the video memory written since the
    /// previous hand-off is copied.
    pub fn hand_off_frame(&mut self, target: &mut FrameRenderer) {
        self.cpu.bus.video.hand_off(target);
    }

    /// Whether the frame that just ended can look different from the one
    /// last handed off; if not, there is no need to draw it.
    pub fn picture_changed(&self) -> bool {
        self.cpu.bus.video.picture_changed()
    }

    /// 240×160 pixels in native GBA RGB555 order, least significant red.
    pub fn frame(&self) -> &[u16] {
        self.cpu.bus.video.get_frame_buffer()
    }

    /// Fold identical unconditional branches in immutable ROM. Preserve the
    /// branch's fetch-cycle grid and stop before DMA, timer, video or IRQ work.
    fn advance_idle_branch(&mut self, end: u64) -> bool {
        if !matches!(self.cpu.next_fetch_access(), MemoryAccess::Seq) {
            return false;
        }
        let pc = self.cpu.get_next_pc();
        let instruction = self.cpu.get_decoded_opcode();
        let word = match self.cpu.get_cpu_state() {
            crate::arm7tdmi::CpuState::ARM if instruction == 0xeaff_fffe => true,
            crate::arm7tdmi::CpuState::THUMB if instruction == 0xe7fe => false,
            _ => return false,
        };
        if !(8..=13).contains(&(pc >> 24)) {
            return false;
        }
        let bus = &mut self.cpu.bus;
        bus.sync_clock();
        let width = if word { 4 } else { 2 };
        let branch_cycles = u64::from(
            bus.bus_cycles(pc + 2 * width, MemoryAccess::Seq, word)
                + bus.bus_cycles(pc, MemoryAccess::NonSeq, word)
                + bus.bus_cycles(pc + width, MemoryAccess::Seq, word),
        );
        let before_event = bus.next_event().min(end).saturating_sub(bus.cycles);
        let skip = before_event / branch_cycles * branch_cycles;
        bus.cycles += skip;
        skip != 0
    }

    /// Skip whole iterations of a loop that cannot change state before the
    /// next scheduled event, such as polling a flag an interrupt sets.
    fn skip_idle_loop(&mut self, end: u64) {
        self.cpu.bus.sync_clock();
        self.cpu.bus.expire_skip_limit();
        let bus = &self.cpu.bus;
        let (pc, cpsr, effects, cycles) = (self.cpu.get_next_pc(), self.cpu.cpsr.get(), bus.effects, bus.cycles);
        if let Some(previous) = &self.last_loop
            && (previous.pc, previous.cpsr, previous.effects) == (pc, cpsr, effects)
            && same_registers(&previous.registers, &self.cpu.gpr)
            && cycles > previous.cycles
        {
            let period = cycles - previous.cycles;
            let until = bus.next_event().min(end).min(bus.skip_limit).saturating_sub(cycles);
            self.cpu.bus.cycles += until / period * period;
        }
        self.cpu.bus.skip_limit = u64::MAX;
        // In place, for the reason in `copy_registers`.
        let snapshot = self.last_loop.get_or_insert_with(|| LoopSnapshot {
            pc: 0,
            cpsr: 0,
            registers: [0; 15],
            effects: 0,
            cycles: 0,
        });
        (snapshot.pc, snapshot.cpsr, snapshot.effects, snapshot.cycles) = (pc, cpsr, effects, self.cpu.bus.cycles);
        copy_registers(&mut snapshot.registers, &self.cpu.gpr);
    }

    /// Execute instructions until the next scheduled event, without the
    /// per-instruction DMA and halt checks. I/O writes that may start DMA
    /// or halt end the batch, and so does an interrupt the CPU can take.
    #[inline]
    fn run_batch(&mut self, end: u64) {
        let bus = &mut self.cpu.bus;
        bus.sync_clock();
        bus.batch_break = false;
        // Count in 32 bits in the loop; events are never far apart.
        let budget = bus
            .next_event()
            .min(end)
            .saturating_sub(bus.cycles)
            .min(u64::from(u32::MAX)) as u32;
        while self.cpu.bus.ticks < budget
            && !self.cpu.bus.batch_break
            && !(self.cpu.bus.irq_waiting() && !self.cpu.cpsr.irq_disabled())
        {
            #[cfg(feature = "jit")]
            if self.jit.is_some() && self.jit_try(budget) {
                continue;
            }
            if self.leave_irq_stub(budget) {
                continue;
            }
            self.cpu.bus.work.interpreted = self.cpu.bus.work.interpreted.wrapping_add(1);
            self.cpu.step();
        }
        self.cpu.bus.sync_clock();
    }

    /// Take an interrupt. Without a BIOS image, run its stub up to the
    /// game's handler natively, unless an event is due inside it.
    fn take_irq(&mut self, end: u64) {
        if self.cpu.cpsr.irq_disabled() {
            return;
        }
        let bus = &self.cpu.bus;
        let left = bus.next_event().min(end).saturating_sub(bus.now());
        if bus.bios.is_none() && left >= STUB_CYCLES && self.cpu.banks.gpr_banked_r13[CpuMode::Irq.bank_index()] >> 24 == 3 {
            self.cpu.irq_through_stub();
        } else {
            self.cpu.irq();
        }
    }

    /// The end of the interrupt stub, natively, if the CPU is there and no
    /// event is due inside it.
    fn leave_irq_stub(&mut self, budget: u32) -> bool {
        let cpu = &mut self.cpu;
        if cpu.get_next_pc() != IRQ_STUB_RETURN
            || cpu.bus.bios.is_some()
            || cpu.cpsr.state() != CpuState::ARM
            || cpu.gpr[13] >> 24 != 3
            || u64::from(budget - cpu.bus.ticks) < STUB_CYCLES
        {
            return false;
        }
        cpu.return_through_stub();
        true
    }

    /// Run until the start of VBlank or the caller's cycle budget. One CPU
    /// instruction or DMA unit may finish past the budget.
    pub fn run(&mut self, cycle_budget: u32) -> RunResult {
        let end = self.cycles().saturating_add(u64::from(cycle_budget));
        while self.cycles() < end {
            if self.cpu.bus.advance_timing() {
                #[cfg(feature = "jit")]
                self.jit_new_frame();
                return RunResult::FrameReady;
            }
            if self.cpu.bus.dma_step() {
                continue;
            }
            let pending = self.cpu.bus.enabled_irq & self.cpu.bus.irq_flags != 0;
            if pending {
                if self.cpu.bus.bios_wait & self.cpu.bus.irq_flags != 0 {
                    self.cpu.bus.bios_wait = 0;
                    self.cpu.bus.halted = false;
                } else if self.cpu.bus.bios_wait == 0 || self.cpu.bus.wait_again {
                    self.cpu.bus.halted = false;
                } else if self.cpu.bus.irq_master && !self.cpu.cpsr.irq_disabled() {
                    // Not the interrupt waited for: its handler runs now and
                    // returns to the BIOS call, which waits on.
                    self.cpu.bus.halted = false;
                    self.cpu.bus.wait_again = true;
                    self.cpu.pc = self.cpu.pc.wrapping_sub(self.cpu.word_size() as u32);
                }
                if self.cpu.bus.irq_master {
                    self.take_irq(end);
                }
            }
            if self.cpu.bus.halted {
                self.cpu.bus.sync_clock();
                self.cpu.bus.cycles = self.cpu.bus.next_event().min(end);
            } else if !self.advance_idle_branch(end) {
                self.run_batch(end);
                if self.cpu.bus.loop_branch {
                    self.cpu.bus.loop_branch = false;
                    self.skip_idle_loop(end);
                }
            }
        }
        if self.cpu.bus.advance_timing() {
            #[cfg(feature = "jit")]
            self.jit_new_frame();
            RunResult::FrameReady
        } else {
            RunResult::BudgetReached
        }
    }
}

struct SystemBus<R, I: Words<IWRAM_WORDS>> {
    rom: R,
    tail: Option<crate::packed::Tail>,
    bios: Option<Box<[u8; BIOS_SIZE]>>,
    save: Save,
    rtc: Option<Rtc>,
    ewram: Ram<0x1_0000>,
    iwram: Ram<IWRAM_WORDS, I>,
    video: Gpu,
    /// Bus clock: `cycles` plus the `ticks` the hot path has added since the
    /// last [`sync_clock`](Self::sync_clock). 32-bit adds are cheaper on the
    /// RV32 target than 64-bit ones.
    cycles: u64,
    ticks: u32,
    next_video: u64,
    /// When a quiet line end (see `Gpu::line_end_quiet`) is due, if one
    /// is put off until the next video event; else `u64::MAX`.
    line_end_at: u64,
    dma: [Channel; 4],
    dma_latch: u32,
    dma_active: u8,
    keyinput: u16,
    key_control: u16,
    key_irq_match: bool,
    timers: [Timer; 4],
    timers_at: u64,
    /// The next timer event: an overflow that raises an interrupt, makes a
    /// cascaded timer overflow or asks for a sound FIFO refill. Other overflows
    /// are applied late, in order (see `advance_timers`).
    next_timer: u64,
    /// The next overflow of any timer.
    next_overflow: u64,
    audio: Audio,
    next_sample: u64,
    audio_samples: usize,
    pcm: [i16; AUDIO_FRAME_SAMPLES],
    enabled_irq: u16,
    irq_flags: u16,
    irq_master: bool,
    wait_control: u16,
    /// Access cycles per 16 MiB region, indexed `[region][word][sequential]`,
    /// derived from `wait_control`.
    timing: [[[u8; 2]; 2]; 16],
    post_boot: u16,
    halted: bool,
    /// Set by scheduling-relevant I/O writes and loop branches; ends a
    /// [`GameBoyAdvance::run_batch`].
    batch_break: bool,
    /// A backward branch was taken (see [`GameBoyAdvance::skip_idle_loop`]).
    loop_branch: bool,
    /// Counts memory writes and reads whose value depends on time.
    effects: u32,
    /// Target and `effects` at the most recent backward branch.
    last_branch: (u32, u32),
    /// The last timer counter read, as `index << 16 | value`.
    last_timer_read: u32,
    /// Idle loops may be skipped only up to here: when a timer counter read
    /// twice with the same value next changes.
    skip_limit: u64,
    /// The interrupts a BIOS call waits for; the CPU is halted until then.
    bios_wait: u16,
    /// The handler of another interrupt interrupted that wait and returns to
    /// the BIOS call.
    wait_again: bool,
    unhandled_bios_call: Option<u8>,
    /// Work counters for diagnosing slow frames.
    work: Work,
    /// Translated work RAM code, for invalidation on writes.
    #[cfg(feature = "jit")]
    code: jit_glue::CodeTrack,
}

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> SystemBus<R, I> {
    fn new(rom: R, bios: Option<Box<[u8; BIOS_SIZE]>>, kind: SaveType, iwram: I) -> Self {
        let video = Gpu::new();
        Self {
            rtc: Rtc::detect(word_bytes(rom.as_ref())).then(Rtc::new),
            rom,
            tail: None,
            bios,
            save: Save::new(kind),
            ewram: Ram::new(),
            iwram: Ram::with_storage(iwram),
            next_video: video.initial_event_cycles() as u64,
            line_end_at: u64::MAX,
            video,
            cycles: 0,
            ticks: 0,
            dma: core::array::from_fn(|_| Channel::default()),
            dma_latch: 0,
            dma_active: 0,
            keyinput: 0x03ff,
            key_control: 0,
            key_irq_match: false,
            timers: core::array::from_fn(|_| Timer::default()),
            timers_at: 0,
            next_timer: u64::MAX,
            next_overflow: u64::MAX,
            audio: Audio::new(),
            next_sample: AUDIO_CYCLES,
            audio_samples: 0,
            pcm: [0; AUDIO_FRAME_SAMPLES],
            enabled_irq: 0,
            irq_flags: 0,
            irq_master: false,
            wait_control: 0,
            timing: access_timing(0),
            post_boot: 0,
            halted: false,
            batch_break: false,
            loop_branch: false,
            effects: 0,
            last_branch: (0, 0),
            last_timer_read: u32::MAX,
            skip_limit: u64::MAX,
            bios_wait: 0,
            wait_again: false,
            unhandled_bios_call: None,
            work: Work::default(),
            #[cfg(feature = "jit")]
            code: jit_glue::CodeTrack::new(),
        }
    }

    /// The bus clock, including cycles not yet folded into `cycles`.
    fn now(&self) -> u64 {
        self.cycles + u64::from(self.ticks)
    }

    /// Fold `ticks` into `cycles`. Only between batches (see `run_batch`).
    #[inline(always)]
    fn sync_clock(&mut self) {
        self.cycles += u64::from(core::mem::take(&mut self.ticks));
    }

    fn next_event(&self) -> u64 {
        self.next_video.min(self.next_timer)
    }

    fn update_next_timer(&mut self) {
        (self.next_timer, self.next_overflow) = (u64::MAX, u64::MAX);
        let fed = self.dma[1].feeds(1) | self.dma[2].feeds(2);
        for (index, timer) in self.timers.iter().enumerate() {
            let Some(cycles) = timer.cycles_until_overflow() else {
                continue;
            };
            let first = self.timers_at + cycles;
            self.next_overflow = self.next_overflow.min(first);
            let mut quiet = if timer.irq_enabled() {
                0
            } else if index < 2 {
                self.audio.quiet_overflows(index as u8, fed).min(1 << 16)
            } else {
                1 << 16
            };
            // Counted by the next timer: until that one overflows.
            if let Some(next) = self.timers.get(index + 1).filter(|next| next.counts_overflows()) {
                quiet = quiet.min(next.ticks_until_overflow() - 1);
            }
            self.next_timer = self.next_timer.min(first + quiet * timer.period());
        }
    }

    fn advance_timers(&mut self) {
        self.count_timers();
        self.update_next_timer();
    }

    /// Bring the timers up to now; `update_next_timer` must follow.
    fn count_timers(&mut self) {
        // Read the clock without folding `ticks`: this can run in the middle
        // of a batch, whose budget counts `ticks`.
        let now = self.now();
        let before = self.timers_at;
        let elapsed = now - before;
        self.timers_at = now;
        if now < self.next_overflow {
            for timer in &mut self.timers {
                timer.count(elapsed);
            }
            return;
        }
        let mut overflows = 0;
        let mut refill = 0;
        for (index, timer) in self.timers.iter_mut().enumerate() {
            let (first, period) = (timer.cycles_until_overflow().map(|cycles| before + cycles), timer.period());
            overflows = timer.advance(elapsed, overflows);
            if overflows != 0 {
                if timer.irq_enabled() {
                    self.irq_flags |= 1 << (3 + index);
                }
                if index < 2 {
                    for overflow in 0..overflows {
                        // Samples before each overflow hear the FIFO as it
                        // was. A cascaded timer's overflows count as now.
                        let at = first.map_or(now, |first| first + overflow * period);
                        while self.next_sample < at {
                            if let Some(pair) =
                                self.pcm.get_mut(self.audio_samples..self.audio_samples + 2)
                            {
                                pair.copy_from_slice(&self.audio.sample());
                                self.audio_samples += 2;
                            }
                            self.next_sample += AUDIO_CYCLES;
                        }
                        refill |= self.audio.timer_overflow(index as u8);
                    }
                }
            }
        }
        if refill != 0 {
            for (index, channel) in self.dma.iter_mut().enumerate() {
                channel.trigger_fifo(index, refill);
            }
            self.refresh_dma();
        }
    }

    fn update_key_irq(&mut self) {
        let selected = self.key_control & 0x03ff;
        let pressed = !self.keyinput & selected;
        let matches = if self.key_control & 0x8000 != 0 {
            selected != 0 && pressed == selected
        } else {
            pressed != 0
        };
        if matches && !self.key_irq_match && self.key_control & 0x4000 != 0 {
            self.irq_flags |= 1 << 12;
        }
        self.key_irq_match = matches;
    }

    /// Emit the samples due before now. Output depends only on the sound
    /// state, so samples are produced lazily: before that state changes or
    /// is read, and when the frame's audio is collected.
    fn catch_up_audio(&mut self) {
        let now = self.now();
        if now >= self.next_overflow {
            self.advance_timers();
        }
        while self.next_sample < now {
            if let Some(pair) = self.pcm.get_mut(self.audio_samples..self.audio_samples + 2) {
                pair.copy_from_slice(&self.audio.sample());
                self.audio_samples += 2;
            }
            self.next_sample += AUDIO_CYCLES;
        }
    }

    fn advance_timing(&mut self) -> bool {
        self.sync_clock();
        if self.cycles >= self.next_timer {
            self.advance_timers();
        }
        while self.cycles >= self.next_video {
            self.catch_up_line_end(self.cycles);
            let video = self.video.advance();
            self.next_video += video.next_cycles as u64;
            // Running on to the next line's HBlank in one batch saves a
            // stop at every line.
            if self.video.line_end_quiet() {
                self.line_end_at = self.next_video;
                self.next_video += crate::video::consts::CYCLES_HDRAW as u64;
            }
            self.irq_flags |= video.irq_mask;
            if video.hblank_dma || video.vblank_dma {
                let trigger = if video.hblank_dma {
                    Trigger::HBlank
                } else {
                    Trigger::VBlank
                };
                for (index, channel) in self.dma.iter_mut().enumerate() {
                    channel.trigger(index, trigger);
                }
                self.refresh_dma();
            }
            if video.frame_ready {
                return true;
            }
        }
        false
    }

    /// Before a read of DISPSTAT or VCOUNT: bring the line up to date.
    fn read_line_state(&mut self) {
        if self.line_end_at != u64::MAX {
            // A loop polling these is not idle while a line end is put
            // off: skipping its iterations would run past the change.
            self.effects = self.effects.wrapping_add(1);
            self.catch_up_line_end(self.now());
        }
    }

    /// A passed idle-skip limit (see `skip_limit`): the counter polled may
    /// read differently now, so a loop polling it is no longer idle.
    fn expire_skip_limit(&mut self) {
        if self.skip_limit <= self.now() {
            self.skip_limit = u64::MAX;
            self.effects = self.effects.wrapping_add(1);
        }
    }

    /// Start the next line now if a put-off line end is due by `now`.
    fn catch_up_line_end(&mut self, now: u64) {
        if now >= self.line_end_at {
            self.line_end_at = u64::MAX;
            let video = self.video.advance();
            debug_assert!(video.irq_mask == 0 && !video.vblank_dma && !video.frame_ready);
        }
    }

    fn refresh_dma_channel(&mut self, index: usize) {
        let mask = 1 << index;
        if self.dma[index].active() {
            self.dma_active |= mask;
        } else {
            self.dma_active &= !mask;
        }
    }

    fn refresh_dma(&mut self) {
        for index in 0..self.dma.len() {
            self.refresh_dma_channel(index);
        }
    }

    /// Run the highest-priority DMA channel for one unit, and on while
    /// nothing else can happen: before the next event, with plain memory on
    /// both sides (no I/O, save or BIOS), no other channel can start or
    /// preempt it and nothing reads the time.
    fn dma_step(&mut self) -> bool {
        if self.dma_active == 0 {
            return false;
        }
        let index = self.dma_active.trailing_zeros() as usize;
        let Some(mut transfer) = self.dma[index].transfer() else {
            self.refresh_dma_channel(index);
            return false;
        };
        if transfer.destination >> 24 == 4 && self.dma_registers(index, &transfer) {
            return true;
        }
        loop {
            self.dma_unit(index, &transfer);
            match self.dma[index].transfer() {
                Some(next)
                    if self.now() < self.next_event()
                        && matches!(next.source >> 24, 2 | 3 | 5..=0xc)
                        && matches!(next.destination >> 24, 2 | 3 | 5..=7) =>
                {
                    if self.dma_bulk(index, &next) {
                        match self.dma[index].transfer() {
                            Some(next) if self.now() < self.next_event() => transfer = next,
                            _ => break,
                        }
                    } else {
                        transfer = next;
                    }
                }
                _ => break,
            }
        }
        self.refresh_dma_channel(index);
        true
    }

    /// Run a whole transfer to [`LINE_REGISTERS`] or a refill of a sound
    /// FIFO at once, if it ends before the next event: nothing can happen in
    /// between. Games do hundreds of these a frame. Whether it ran.
    fn dma_registers(&mut self, index: usize, transfer: &Transfer) -> bool {
        let units = transfer.remaining;
        let (source_step, destination_step) = self.dma[index].steps(transfer);
        let source_last = transfer.source.wrapping_add(source_step.wrapping_mul(units - 1));
        let last = transfer.destination.wrapping_add(destination_step.wrapping_mul(units - 1));
        let fifo = matches!(transfer.destination, 0x0400_00a0 | 0x0400_00a4) && destination_step == 0 && transfer.word && units == 4;
        let word = transfer.word;
        let most = self.bus_cycles(transfer.source, MemoryAccess::NonSeq, word)
            + self.bus_cycles(transfer.destination, MemoryAccess::NonSeq, word);
        if transfer.sequential
            || !(fifo || LINE_REGISTERS.contains(&transfer.destination) && LINE_REGISTERS.contains(&last))
            || !matches!(transfer.source >> 24, 2 | 3 | 8..=12)
            || source_last >> 24 != transfer.source >> 24
            || self.now() + u64::from(2 + units * most) >= self.next_event()
        {
            return false;
        }
        if fifo {
            self.catch_up_audio();
        }
        let (mut from, mut to) = (transfer.source, transfer.destination);
        self.ticks += 2;
        // Per-line effects from a table in work RAM, thousands of units a
        // frame (Final Fantasy VI): the time is counted once.
        let table = !fifo && from >> 24 <= 3;
        if table {
            let cost = |access| self.bus_cycles(from, access, word) + self.bus_cycles(to, access, word);
            self.ticks += cost(MemoryAccess::NonSeq) + (units - 1) * cost(MemoryAccess::Seq);
            for _ in 0..units {
                // The word around it; halfwords count twice in the latch.
                let value = if from >> 24 == 2 { self.ewram.read_32(from) } else { self.iwram.read_32(from) };
                self.dma_latch = if word { value } else { (value >> ((from & 2) * 8) & 0xffff) * 0x1_0001 };
                self.video.regs.write(to & 0x3fe, self.dma_latch as u16);
                if word {
                    self.video.regs.write((to + 2) & 0x3fe, (self.dma_latch >> 16) as u16);
                }
                from = from.wrapping_add(source_step);
                to = to.wrapping_add(destination_step);
            }
        }
        for unit in 0..if table { 0 } else { units } {
            let access = if unit == 0 { MemoryAccess::NonSeq } else { MemoryAccess::Seq };
            self.dma_latch = if word {
                self.load_32(from, access)
            } else {
                u32::from(self.load_16(from, access)) * 0x1_0001
            };
            self.ticks += self.bus_cycles(to, access, word);
            let (low, high) = (self.dma_latch as u16, (self.dma_latch >> 16) as u16);
            if fifo {
                self.audio.write(to, low);
                self.audio.write(to + 2, high);
            } else {
                self.write_io(to, low);
                if word {
                    self.write_io(to + 2, high);
                }
            }
            from = from.wrapping_add(source_step);
            to = to.wrapping_add(destination_step);
        }
        if fifo {
            self.update_next_timer();
        }
        self.effects = self.effects.wrapping_add(units);
        self.work.dma_units = self.work.dma_units.wrapping_add(units);
        self.dma[index].retire(units - 1, source_last, last);
        let end = Transfer { source: source_last, destination: last, word, sequential: true, remaining: 1 };
        if self.dma[index].finish(&end) {
            self.irq_flags |= 1 << (8 + index);
        }
        self.refresh_dma_channel(index);
        true
    }

    /// Run the units `dma_step` would run next one at a time, but in one
    /// go: work RAM or cartridge to work RAM or video memory, all before the
    /// next event and the transfer's last unit (which `dma_unit` retires).
    /// Whether it ran any.
    fn dma_bulk(&mut self, index: usize, transfer: &Transfer) -> bool {
        let (source, destination) = (transfer.source >> 24, transfer.destination >> 24);
        if !transfer.sequential || !matches!(source, 2 | 3 | 8..=12) || !matches!(destination, 2 | 3 | 5..=7) {
            return false;
        }
        let word = transfer.word;
        let width = if word { 4 } else { 2 };
        let mut most = transfer.remaining - 1;
        if source >= 8 {
            // Up to the next 128 KiB boundary, where the unit costs more. The
            // whole run must be plain ROM, past the clock's port at 0xC4.
            let offset = transfer.source & ROM_MASK;
            most = most.min((0x2_0000 - offset % 0x2_0000) / width);
            if offset % 0x2_0000 == 0 || offset < 0x100 || (offset + most * width) as usize > self.rom.as_ref().len() * 4 {
                return false;
            }
        }
        let cost = self.bus_cycles(transfer.source, MemoryAccess::Seq, word)
            + self.bus_cycles(transfer.destination, MemoryAccess::Seq, word);
        // Units start while the time is before the next event.
        let until = self.next_event().saturating_sub(self.now());
        let units = until.div_ceil(u64::from(cost)).min(u64::from(most)) as u32;
        let (source_step, destination_step) = self.dma[index].steps(transfer);
        let source_end = transfer.source.wrapping_add(source_step.wrapping_mul(units));
        let destination_end = transfer.destination.wrapping_add(destination_step.wrapping_mul(units));
        // Both sides stay in their regions (the last unit's addresses too).
        if units == 0 || source_end >> 24 != source || destination_end >> 24 != destination {
            return false;
        }
        let (from, mut to) = (transfer.source, transfer.destination);
        // A fill (a fixed source) of VRAM forwards, short of the mirror.
        let offset = to & 0x1_ffff;
        if destination == 6 && source_step == 0 && destination_step == width && offset + units * width <= 0x1_8000 {
            let value = if word {
                if source == 2 { self.ewram.read_32(from) } else { self.iwram.read_32(from) }
            } else {
                let half = u32::from(if source == 2 { self.ewram.read_16(from) } else { self.iwram.read_16(from) });
                half | half << 16
            };
            self.video.fill_vram(offset, units * width, value);
            self.dma_latch = value;
            to = to.wrapping_add(units * width);
        } else {
            to = self.dma_copy(transfer, units, source_step, destination_step);
        }
        let from = from.wrapping_add(source_step.wrapping_mul(units));
        self.ticks += units * cost;
        self.effects = self.effects.wrapping_add(units);
        self.work.dma_units = self.work.dma_units.wrapping_add(units);
        self.dma[index].retire(units, from, to);
        true
    }

    /// `dma_bulk`'s units one at a time; returns the next destination.
    fn dma_copy(&mut self, transfer: &Transfer, units: u32, source_step: u32, destination_step: u32) -> u32 {
        let (source, destination, word) = (transfer.source >> 24, transfer.destination >> 24, transfer.word);
        let (mut from, mut to) = (transfer.source, transfer.destination);
        for _ in 0..units {
            if word {
                let value = match source {
                    2 => self.ewram.read_32(from),
                    3 => self.iwram.read_32(from),
                    _ => self.cartridge_word((from & ROM_MASK) as usize).unwrap_or(0),
                };
                match destination {
                    2 => self.ewram.write_32(to, value),
                    3 => self.iwram.write_32(to, value),
                    _ => {
                        self.video.write_16(to, value as u16);
                        self.video.write_16(to + 2, (value >> 16) as u16);
                    }
                }
                self.dma_latch = value;
            } else {
                let value = match source {
                    2 => self.ewram.read_16(from),
                    3 => self.iwram.read_16(from),
                    _ => (self.cartridge_word((from & ROM_MASK) as usize).unwrap_or(0) >> ((from & 2) * 8)) as u16,
                };
                match destination {
                    2 => self.ewram.write_16(to, value),
                    3 => self.iwram.write_16(to, value),
                    _ => self.video.write_16(to, value),
                }
                self.dma_latch = u32::from(value) | u32::from(value) << 16;
            }
            #[cfg(feature = "jit")]
            if destination <= 3 {
                self.code.write(to);
            }
            from = from.wrapping_add(source_step);
            to = to.wrapping_add(destination_step);
        }
        to
    }

    fn dma_unit(&mut self, index: usize, transfer: &Transfer) {
        self.work.dma_units = self.work.dma_units.wrapping_add(1);
        let access = if transfer.sequential {
            MemoryAccess::Seq
        } else {
            MemoryAccess::NonSeq
        };
        if !transfer.sequential {
            self.ticks += 2;
            if index == 3
                && !transfer.word
                && self.save.is_eeprom(transfer.destination, self.rom_len())
            {
                self.save.configure_eeprom_dma(transfer.remaining);
            }
        }
        if transfer.word {
            if transfer.source >= 0x0200_0000 {
                self.dma_latch = self.load_32(transfer.source, access);
            }
            self.store_32(transfer.destination, self.dma_latch, access);
        } else {
            if transfer.source >= 0x0200_0000 {
                let word = u32::from(self.load_16(transfer.source, access));
                self.dma_latch = word | word << 16;
            }
            self.store_16(transfer.destination, self.dma_latch as u16, access);
        }
        if self.dma[index].finish(transfer) {
            self.irq_flags |= 1 << (8 + index);
        }
    }

    fn read_io(&mut self, address: Addr) -> u16 {
        match address & 0x3fe {
            0x000 => self.video.regs.dispcnt.read(),
            0x004 => {
                self.read_line_state();
                self.video.dispstat.read()
            }
            0x006 => {
                self.read_line_state();
                self.video.regs.vcount as u16
            }
            0x008..=0x00e => self.video.regs.bgcnt[((address & 0x3fe) as usize - 8) / 2].read(),
            0x0ba | 0x0c6 | 0x0d2 | 0x0de => {
                self.dma[((address & 0x3fe) as usize - 0xba) / 12].control()
            }
            0x048 => self.video.regs.win0.flags.bits() | (self.video.regs.win1.flags.bits() << 8),
            0x04a => {
                self.video.regs.winout_flags.bits() | (self.video.regs.winobj_flags.bits() << 8)
            }
            0x050 => self.video.regs.bldcnt.read(),
            0x060..=0x0a6 => {
                self.catch_up_audio();
                self.audio.read(address & !1)
            }
            0x052 => self.video.regs.bldalpha.read(),
            offset @ 0x100..=0x10e => {
                let index = ((offset - 0x100) / 4) as usize;
                let now = self.now();
                if offset & 2 != 0 {
                    self.effects = self.effects.wrapping_add(1);
                    return self.timers[index].control();
                }
                if now >= self.next_overflow {
                    self.advance_timers();
                }
                // No timer overflows before `next_overflow`: work the
                // counter out without advancing them (games poll it).
                let since = now - self.timers_at;
                let value = self.timers[index].counter_after(since);
                // A loop polling the counter is idle until it changes: the
                // same value read again bounds the skip instead of ending it.
                let read = (index as u32) << 16 | u32::from(value);
                match self.timers[index].cycles_until_change(since) {
                    Some(cycles) if read == self.last_timer_read => {
                        self.skip_limit = self.skip_limit.min(now + cycles);
                    }
                    _ => self.effects = self.effects.wrapping_add(1),
                }
                self.last_timer_read = read;
                value
            }
            0x130 => self.keyinput,
            0x132 => self.key_control,
            0x200 => self.enabled_irq,
            0x202 => self.irq_flags,
            0x204 => self.wait_control,
            0x208 => u16::from(self.irq_master),
            0x300 => self.post_boot,
            _ => 0,
        }
    }

    /// The value of an aligned `LoadKind::U16` or `Word` read (`kind`) of an
    /// interrupt register, the buttons or the line counter, and whether it is a word;
    /// `None` for anything else, or if time has to be caught up first.
    #[cfg(feature = "jit")]
    #[inline(always)]
    fn quick_io(&self, addr: Addr, kind: u32) -> Option<(u32, bool)> {
        match (addr, kind) {
            // Polled by wait loops (Advance Wars: 1500 times a frame).
            (0x0400_0130, 2) => Some((u32::from(self.keyinput), false)),
            (0x0400_0200, 2) => Some((u32::from(self.enabled_irq), false)),
            (0x0400_0202, 2) => Some((u32::from(self.irq_flags), false)),
            (0x0400_0208, 2) => Some((u32::from(self.irq_master), false)),
            (0x0400_0200, 4) => Some((u32::from(self.enabled_irq) | u32::from(self.irq_flags) << 16, true)),
            (0x0400_0006, 2) if self.line_end_at == u64::MAX => Some((self.video.regs.vcount & 0xffff, false)),
            _ => None,
        }
    }

    /// An interrupt is raised and enabled: the CPU takes it as soon as its
    /// status register allows.
    fn irq_waiting(&self) -> bool {
        self.irq_master && self.enabled_irq & self.irq_flags != 0
    }

    /// Write IE (0x200), IF (0x202) or IME (0x208).
    #[inline(always)]
    fn read_save(&mut self, addr: Addr) -> u8 {
        // Games only poll a busy flash chip: pass the wait at once, up to
        // the next event, instead of running the polling loop.
        let now = self.now();
        let ready = self.save.busy_until().min(self.next_event());
        if ready > now {
            self.ticks += (ready - now) as u32;
            // More time than an idle loop's iteration takes went by.
            self.effects = self.effects.wrapping_add(1);
        }
        self.save.read(addr as u16, self.now())
    }

    fn write_irq_register(&mut self, offset: u32, value: u16) {
        match offset {
            0x200 => self.enabled_irq = value & INTERRUPTS,
            0x202 => self.irq_flags &= !value,
            0x208 => self.irq_master = value & 1 != 0,
            _ => {}
        }
    }

    fn write_io(&mut self, address: Addr, value: u16) {
        let offset = address & 0x3fe;
        // Writes that can start DMA, change bus timing or halt end the batch
        // (timers below, if their next event moves closer). Graphics and
        // sound registers cannot, and `run_batch` looks for interrupts itself.
        if matches!(offset, 0x0b0..=0x0de | 0x132 | 0x204 | 0x300) {
            self.batch_break = true;
        }
        match offset {
            0x000 => self.video.write_dispcnt(value),
            0x004 => {
                self.catch_up_line_end(self.now());
                self.video.dispstat.write(value);
                // A new VCOUNT match may make the put-off line end raise
                // an interrupt: then it is an event again.
                if self.line_end_at != u64::MAX && !self.video.line_end_quiet() {
                    self.next_video = core::mem::replace(&mut self.line_end_at, u64::MAX);
                    self.batch_break = true;
                }
            }
            0x008..=0x054 => self.video.regs.write(offset, value),
            0x060..=0x0a6 => {
                self.catch_up_audio();
                self.audio.write(address & !1, value);
                // A FIFO or routing change can bring a refill request
                // closer.
                let next_timer = self.next_timer;
                self.update_next_timer();
                if self.next_timer < next_timer {
                    self.batch_break = true;
                }
            }
            0x0b0..=0x0de => {
                let reg = offset - 0x0b0;
                let channel = (reg / 12) as usize;
                // Overflows until now request what was fed until now.
                let sound = matches!(channel, 1 | 2);
                if sound {
                    self.count_timers();
                }
                self.dma[channel].write(channel, reg % 12, value);
                if sound {
                    self.update_next_timer();
                }
                self.refresh_dma_channel(channel);
            }
            0x100..=0x10e => {
                let index = ((offset - 0x100) / 4) as usize;
                if offset & 2 == 0 && !self.timers[index].enabled() {
                    self.timers[index].set_reload(value);
                    return;
                }
                // Off and staying off: flash routines do this for every byte.
                if offset & 2 != 0 && !self.timers[index].enabled() && value & 0x80 == 0 {
                    self.timers[index].set_control(index, value);
                    return;
                }
                let next_timer = self.next_timer;
                self.count_timers();
                if offset & 2 == 0 {
                    self.timers[index].set_reload(value);
                } else {
                    self.timers[index].set_control(index, value);
                }
                self.update_next_timer();
                if self.next_timer < next_timer || self.dma_active != 0 {
                    self.batch_break = true;
                }
            }
            0x132 => {
                self.key_control = value & 0xc3ff;
                self.update_key_irq();
            }
            0x200 | 0x202 | 0x208 => self.write_irq_register(offset, value),
            0x204 => {
                self.wait_control = value & 0x5fff;
                let timing = access_timing(self.wait_control);
                // Translated blocks carry costs for the old wait states.
                #[cfg(feature = "jit")]
                if crate::jit::code_timing(&timing) != crate::jit::code_timing(&self.timing) {
                    self.code.flush_all();
                }
                self.timing = timing;
            }
            0x300 => {
                self.post_boot |= value & 1;
                self.halted = true;
            }
            _ => {}
        }
    }

    fn copy_firmware(&mut self, source: u32, destination: u32, options: u32, fast: bool) {
        use MemoryAccess::{NonSeq, Seq};
        let word = fast || options & (1 << 26) != 0;
        let width = if word { 4 } else { 2 };
        let source = source & !(width - 1);
        let destination = destination & !(width - 1);
        let fill = options & (1 << 24) != 0;
        let mut count = options & 0x1f_ffff;
        if fast {
            count = count.next_multiple_of(8);
        }
        // Internal work RAM is the largest supported transfer destination.
        if count == 0 || source < 0x0200_0000 || count > 0x40000 / width {
            return;
        }
        // Whether all of it at `addr` is short of the mirror.
        let inside = |addr: u32| {
            let (mirror, size) = match addr >> 24 {
                2 => (0x4_0000, 0x4_0000),
                3 => (0x8000, 0x8000),
                5 | 7 => (0x400, 0x400),
                6 => (0x2_0000, 0x1_8000),
                _ => return false,
            };
            (addr & (mirror - 1)) + count * width <= size
        };
        // A fill of work RAM or VRAM (scene changes clear all of it): in
        // bulk, as `count` stores would.
        if fill && matches!(destination >> 24, 2 | 3 | 6) && inside(destination) {
            let value = if word {
                self.load_32(source, NonSeq)
            } else {
                let half = u32::from(self.load_16(source, NonSeq));
                half | half << 16
            };
            self.ticks += self.bus_cycles(destination, NonSeq, word) + (count - 1) * self.bus_cycles(destination, Seq, word);
            self.effects = self.effects.wrapping_add(count);
            let bytes = count * width;
            match destination >> 24 {
                2 => self.ewram.fill(destination, bytes, value),
                3 => self.iwram.fill(destination, bytes, value),
                _ => return self.video.fill_vram(destination & 0x1_ffff, bytes, value),
            }
            #[cfg(feature = "jit")]
            self.code.write_range(destination, bytes);
            return;
        }
        // From nowhere to nowhere (Super Mario Advance 4 follows an empty
        // pointer for a second, 18,000 words a frame): only time passes.
        // Not across a cartridge burst's end, which costs more (`bus_cycles`).
        let nowhere = |addr: u32| addr >> 24 >= 16 && (addr & 0x1_ffff) + count * width <= 0x2_0000;
        if !fill && nowhere(source) && nowhere(destination) {
            self.ticks += self.bus_cycles(source, NonSeq, word)
                + self.bus_cycles(destination, NonSeq, word)
                + (count - 1) * (self.bus_cycles(source, Seq, word) + self.bus_cycles(destination, Seq, word));
            self.effects = self.effects.wrapping_add(count);
            return;
        }
        // Work RAM to work RAM or video memory, each side inside one
        // mirror (the per-frame sprite copy to OAM, buffer copies): the
        // same stores without the bus decode per access.
        if matches!(source >> 24, 2 | 3) && inside(source) && inside(destination) {
            let to = destination >> 24;
            self.ticks += self.bus_cycles(source, NonSeq, word)
                + if fill { 0 } else { (count - 1) * self.bus_cycles(source, Seq, word) }
                + self.bus_cycles(destination, NonSeq, word)
                + (count - 1) * self.bus_cycles(destination, Seq, word);
            self.effects = self.effects.wrapping_add(count);
            let mut value = 0;
            for index in 0..count {
                let (from, at) = (source + index * width, destination + index * width);
                if index == 0 || !fill {
                    value = match (source >> 24 == 2, word) {
                        (true, true) => self.ewram.read_32(from),
                        (true, false) => u32::from(self.ewram.read_16(from)),
                        (false, true) => self.iwram.read_32(from),
                        (false, false) => u32::from(self.iwram.read_16(from)),
                    };
                }
                match to {
                    2 | 3 => {
                        match (to == 2, word) {
                            (true, true) => self.ewram.write_32(at, value),
                            (true, false) => self.ewram.write_16(at, value as u16),
                            (false, true) => self.iwram.write_32(at, value),
                            (false, false) => self.iwram.write_16(at, value as u16),
                        }
                        #[cfg(feature = "jit")]
                        self.code.write(at);
                    }
                    _ => {
                        self.video.write_16(at, value as u16);
                        if word {
                            self.video.write_16(at + 2, (value >> 16) as u16);
                        }
                    }
                }
            }
            return;
        }
        let mut value = 0;
        for index in 0..count {
            let offset = index * width;
            let access = if index == 0 { NonSeq } else { Seq };
            if index == 0 || !fill {
                value = if word {
                    self.load_32(source.wrapping_add(offset), access)
                } else {
                    u32::from(self.load_16(source.wrapping_add(offset), access))
                };
            }
            if word {
                self.store_32(destination.wrapping_add(offset), value, access);
            } else {
                self.store_16(destination.wrapping_add(offset), value as u16, access);
            }
        }
    }

    fn affine_firmware(&mut self, registers: &[u32; 15], objects: bool) {
        use MemoryAccess::NonSeq;
        let mut source = registers[0];
        let mut destination = registers[1];
        let stride = if objects { registers[3] } else { 2 };
        for _ in 0..registers[2].min(128) {
            let scale = source.wrapping_add(if objects { 0 } else { 12 });
            let sx = self.load_16(scale, NonSeq) as i16 as i32;
            let sy = self.load_16(scale.wrapping_add(2), NonSeq) as i16 as i32;
            let angle = (self.load_16(scale.wrapping_add(4), NonSeq) >> 8) as u8;
            let sin = sine(angle);
            let cos = sine(angle.wrapping_add(64));
            let matrix = [
                (sx * cos) >> 14,
                (-sx * sin) >> 14,
                (sy * sin) >> 14,
                (sy * cos) >> 14,
            ];
            for (i, value) in matrix.into_iter().enumerate() {
                self.store_16(
                    destination.wrapping_add(stride.wrapping_mul(i as u32)),
                    value as u16,
                    NonSeq,
                );
            }
            if objects {
                source = source.wrapping_add(8);
                destination = destination.wrapping_add(stride.wrapping_mul(4));
            } else {
                let ox = self.load_32(source, NonSeq) as i32;
                let oy = self.load_32(source.wrapping_add(4), NonSeq) as i32;
                let cx = self.load_16(source.wrapping_add(8), NonSeq) as i16 as i32;
                let cy = self.load_16(source.wrapping_add(10), NonSeq) as i16 as i32;
                let x = ox.wrapping_sub(matrix[0] * cx + matrix[1] * cy);
                let y = oy.wrapping_sub(matrix[2] * cx + matrix[3] * cy);
                self.store_32(destination.wrapping_add(8), x as u32, NonSeq);
                self.store_32(destination.wrapping_add(12), y as u32, NonSeq);
                source = source.wrapping_add(20);
                destination = destination.wrapping_add(16);
            }
        }
    }

    /// [`Self::decompress_lz77`] into video RAM at `start`, with the cycles
    /// and effects of reading back each byte and storing halfwords.
    fn decompress_to_vram(&mut self, mut source: u32, start: u32, length: u32) {
        use MemoryAccess::Seq;
        let cycles = self.bus_cycles(0x0600_0000, Seq, false);
        let mut written = 0;
        while written < length {
            let flags = self.load_8(source, Seq);
            source = source.wrapping_add(1);
            for bit in (0..8).rev() {
                if written == length {
                    break;
                }
                let encoded = self.load_8(source, Seq);
                source = source.wrapping_add(1);
                let before = written;
                if flags & (1 << bit) == 0 {
                    self.video.unpack_byte(start + written, encoded);
                    written += 1;
                } else {
                    let tail = u32::from(self.load_8(source, Seq));
                    source = source.wrapping_add(1);
                    let offset = (u32::from(encoded & 15) << 8 | tail) + 1;
                    if offset > written {
                        return;
                    }
                    let count = (u32::from(encoded >> 4) + 3).min(length - written);
                    self.video.unpack_run(start + written, offset, count);
                    written += count;
                    // The first byte of a halfword is not read back from
                    // memory for its second.
                    let kept = if offset == 1 { written / 2 - before / 2 } else { 0 };
                    self.ticks += (count - kept) * cycles;
                }
                let halfwords = written / 2 - before / 2;
                self.ticks += halfwords * cycles;
                self.effects = self.effects.wrapping_add(halfwords);
            }
        }
        if written & 1 != 0 {
            self.video.unpack_byte(start + written, 0);
            self.ticks += cycles;
            self.effects = self.effects.wrapping_add(1);
        }
    }

    fn decompress_lz77(&mut self, mut source: u32, destination: u32, halfword_output: bool) {
        use MemoryAccess::Seq;
        let header = self.load_32(source, MemoryAccess::NonSeq);
        let length = header >> 8;
        if header as u8 != 0x10
            || length > 0x40000
            || !(0x02..=0x0d).contains(&(source >> 24))
            || !matches!(destination >> 24, 2 | 3 | 5 | 6)
        {
            return;
        }
        source = source.wrapping_add(4);
        let destination = if halfword_output {
            destination & !1
        } else {
            destination
        };
        // Halfwords to VRAM short of the mirror: most graphics.
        if halfword_output && destination >> 24 == 6 && (destination & 0x1_ffff) + length <= 0x1_8000 {
            return self.decompress_to_vram(source, destination & 0x1_ffff, length);
        }
        // Bytes to work RAM short of the mirror: without the bus for each.
        let size = if destination >> 24 == 2 { 0x4_0000 } else { 0x8000 };
        let direct = !halfword_output && matches!(destination >> 24, 2 | 3) && (destination & (size - 1)) + length <= size;
        let cycles = self.bus_cycles(destination, Seq, false);
        let mut written = 0;
        let mut low = 0;
        'all: while written < length {
            let flags = self.load_8(source, Seq);
            source = source.wrapping_add(1);
            for bit in (0..8).rev() {
                if written == length {
                    break;
                }
                let copy = flags & (1 << bit) != 0;
                let encoded = self.load_8(source, Seq);
                source = source.wrapping_add(1);
                let (count, offset) = if copy {
                    let tail = u32::from(self.load_8(source, Seq));
                    source = source.wrapping_add(1);
                    (
                        u32::from(encoded >> 4) + 3,
                        (u32::from(encoded & 15) << 8 | tail) + 1,
                    )
                } else {
                    (1, 0)
                };
                if offset > written {
                    break 'all;
                }
                if direct {
                    let addr = destination + written;
                    let count = count.min(length - written);
                    match (copy, destination >> 24) {
                        (false, 2) => self.ewram.write_8(addr, encoded),
                        (false, _) => self.iwram.write_8(addr, encoded),
                        (true, 2) => self.ewram.repeat(addr, offset, count),
                        (true, _) => self.iwram.repeat(addr, offset, count),
                    }
                    self.ticks += count * cycles * if copy { 2 } else { 1 };
                    self.effects = self.effects.wrapping_add(count);
                    written += count;
                    continue;
                }
                for _ in 0..count.min(length - written) {
                    let addr = destination.wrapping_add(written);
                    let byte = if !copy {
                        encoded
                    } else if halfword_output && written & 1 != 0 && offset == 1 {
                        low
                    } else {
                        self.load_8(addr.wrapping_sub(offset), Seq)
                    };
                    if !halfword_output {
                        self.store_8(addr, byte, Seq);
                    } else if written & 1 == 0 {
                        low = byte;
                    } else {
                        self.store_16(addr - 1, u16::from_le_bytes([low, byte]), Seq);
                    }
                    written += 1;
                }
            }
        }
        #[cfg(feature = "jit")]
        if direct {
            self.code.write_range(destination, written);
        }
        if halfword_output && written == length && written & 1 != 0 {
            self.store_16(destination.wrapping_add(written - 1), u16::from(low), Seq);
        }
    }

    /// `RLUnCompWram`, `RLUnCompVram`: runs of one byte, and bytes as they are.
    fn unpack_runs(&mut self, mut source: u32, destination: u32, halfword_output: bool) {
        use MemoryAccess::Seq;
        let header = self.load_32(source, MemoryAccess::NonSeq);
        let length = header >> 8;
        if header as u8 & 0xf0 != 0x30
            || length > 0x40000
            || !(0x02..=0x0d).contains(&(source >> 24))
            || !matches!(destination >> 24, 2 | 3 | 5 | 6)
        {
            return;
        }
        source = source.wrapping_add(4);
        let mut next = |bus: &mut Self| {
            let byte = bus.load_8(source, Seq);
            source = source.wrapping_add(1);
            byte
        };
        let mut written = 0;
        let mut low = 0;
        while written < length {
            let flags = next(self);
            let run = flags & 0x80 != 0;
            let count = u32::from(flags & 0x7f) + if run { 3 } else { 1 };
            let mut byte = if run { next(self) } else { 0 };
            for _ in 0..count.min(length - written) {
                if !run {
                    byte = next(self);
                }
                let addr = destination.wrapping_add(written);
                if !halfword_output {
                    self.store_8(addr, byte, Seq);
                } else if written & 1 == 0 {
                    low = byte;
                } else {
                    self.store_16(addr & !1, u16::from_le_bytes([low, byte]), Seq);
                }
                written += 1;
            }
        }
        if halfword_output && written & 1 != 0 {
            self.store_16(destination.wrapping_add(written - 1), u16::from(low), Seq);
        }
    }

    /// Cartridge GPIO registers, when the RTC has made them readable.
    #[inline]
    fn gpio_read(&self, addr: Addr) -> Option<u16> {
        let offset = addr & ROM_MASK & !1;
        if offset.wrapping_sub(rtc::GPIO_DATA) > rtc::GPIO_CONTROL - rtc::GPIO_DATA {
            return None;
        }
        self.rtc.as_ref()?.read(offset)
    }

    #[inline(always)]
    fn bus_cycles(&self, address: Addr, access: MemoryAccess, word: bool) -> u32 {
        let region = (address >> 24) as usize & 15;
        // A cartridge burst restarts at each 128 KiB boundary.
        let sequential =
            matches!(access, MemoryAccess::Seq) && (region < 8 || address & 0x1ffff != 0);
        u32::from(self.timing[region][usize::from(word)][usize::from(sequential)])
    }
}

/// BG0CNT to BLDY: a write only changes how lines are drawn. Games send
/// these by DMA at every HBlank.
const LINE_REGISTERS: core::ops::Range<u32> = 0x0400_0008..0x0400_0056;

/// Bus cycles for each region and access kind under the `WAITCNT` value.
const fn access_timing(wait_control: u16) -> [[[u8; 2]; 2]; 16] {
    const NONSEQ: [u8; 4] = [4, 3, 2, 8];
    let mut timing = [[[1; 2]; 2]; 16];
    timing[2] = [[3, 3], [6, 6]];
    timing[5][1] = [2, 2];
    timing[6][1] = [2, 2];
    let mut region = 8;
    while region < 14 {
        let bank = (region - 8) / 2;
        let wait = wait_control >> (2 + 3 * bank);
        let nonseq = NONSEQ[(wait & 3) as usize];
        let seq = if wait & 4 == 0 { 2 << bank } else { 1 };
        timing[region] = [[nonseq, seq], [nonseq + seq, seq + seq]];
        region += 1;
    }
    let sram = NONSEQ[(wait_control & 3) as usize];
    timing[14] = [[sram; 2]; 2];
    timing[15] = [[sram; 2]; 2];
    timing
}

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> SystemBus<R, I> {
    /// The cartridge ROM word holding `addr`, for the inline fast path. The
    /// GPIO registers (0xC4-0xC9) and reads past the ROM take the full
    /// decoder.
    #[inline(always)]
    fn rom_word(&self, addr: Addr) -> Option<u32> {
        let offset = addr & ROM_MASK;
        if offset & !0xf == 0xc0 {
            return None;
        }
        self.cartridge_word(offset as usize)
    }

    #[inline(always)]
    fn cartridge_word(&self, offset: usize) -> Option<u32> {
        self.rom.as_ref().get(offset >> 2).copied()
            .or_else(|| self.tail.as_ref()?.word(offset))
    }

    fn rom_len(&self) -> usize {
        self.rom.as_ref().len() * 4 + self.tail.as_ref().map_or(0, |tail| tail.len)
    }

    #[cfg(feature = "jit")]
    /// The ROM as bytes, for the full decoder.
    fn rom_bytes(&self) -> &[u8] {
        word_bytes(self.rom.as_ref())
    }
}

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> BusIO for SystemBus<R, I> {
    #[inline(never)]
    fn read_8(&mut self, addr: Addr) -> u8 {
        match addr >> 24 {
            0 if addr < BIOS_SIZE as u32 => self
                .bios
                .as_ref()
                .map_or_else(|| firmware_irq_byte(addr), |bios| bios[addr as usize]),
            2 => self.ewram.read_8(addr),
            3 => self.iwram.read_8(addr),
            4 if addr <= 0x0400_03ff => (self.read_io(addr) >> (8 * (addr & 1))) as u8,
            5..=7 => self.video.read_8(addr),
            8..=13 => match self.gpio_read(addr) {
                Some(value) => (value >> (8 * (addr & 1))) as u8,
                None => self.cartridge_word((addr & ROM_MASK) as usize)
                    .map(|word| (word >> (8 * (addr & 3))) as u8)
                    .unwrap_or_else(|| ((addr >> 1) >> (8 * (addr & 1))) as u8),
            },
            14 | 15 => self.read_save(addr),
            16.. => (OPEN_BUS >> (8 * (addr & 3))) as u8,
            _ => 0,
        }
    }

    #[inline(never)]
    fn read_16(&mut self, addr: Addr) -> u16 {
        match addr >> 24 {
            4 if addr <= 0x0400_03ff => self.read_io(addr),
            13 if self.save.is_eeprom(addr, self.rom_len()) => {
                self.effects = self.effects.wrapping_add(1);
                self.save.eeprom_read(self.now())
            }
            14 | 15 => u16::from(self.read_save(addr)) * 0x0101,
            2 => self.ewram.read_16(addr),
            3 => self.iwram.read_16(addr),
            5..=7 => self.video.read_16(addr & !1),
            8..=13 => {
                if let Some(value) = self.gpio_read(addr) {
                    return value;
                }
                let offset = (addr & ROM_MASK & !1) as usize;
                self.cartridge_word(offset)
                    .map(|word| (word >> (8 * (addr & 2))) as u16)
                    .unwrap_or((addr >> 1) as u16)
            }
            _ => self.default_read_16(addr & !1),
        }
    }

    #[inline(never)]
    fn read_32(&mut self, addr: Addr) -> u32 {
        let address = addr & !3;
        match addr >> 24 {
            2 => self.ewram.read_32(address),
            3 => self.iwram.read_32(address),
            8..=13 => {
                let offset = (address & ROM_MASK) as usize;
                if self.gpio_read(address).is_some() {
                    return u32::from(self.read_16(address))
                        | (u32::from(self.read_16(address + 2)) << 16);
                }
                if let Some(word) = self.cartridge_word(offset) {
                    return word;
                }
                u32::from(self.read_16(address)) | (u32::from(self.read_16(address + 2)) << 16)
            }
            14 | 15 => u32::from(self.read_save(addr)) * 0x0101_0101,
            _ => u32::from(self.read_16(address)) | (u32::from(self.read_16(address + 2)) << 16),
        }
    }

    #[inline(never)]
    fn write_8(&mut self, addr: Addr, value: u8) {
        match addr >> 24 {
            2 => self.ewram.write_8(addr, value),
            3 => self.iwram.write_8(addr, value),
            4 if addr == 0x0400_0300 => self.post_boot |= u16::from(value & 1),
            4 if addr == 0x0400_0301 => {
                self.halted = true;
                self.batch_break = true;
            }
            4 if addr <= 0x0400_03ff => {
                let shift = 8 * (addr & 1);
                let previous = if addr & !1 == 0x0400_0202 {
                    0
                } else {
                    self.read_io(addr)
                };
                self.write_io(
                    addr,
                    (previous & !(0xff << shift)) | (u16::from(value) << shift),
                );
            }
            5..=7 => self.video.write_8(addr, value),
            14 | 15 => self.save.write(addr as u16, value, self.now()),
            _ => {}
        }
    }

    #[inline(never)]
    fn write_16(&mut self, addr: Addr, value: u16) {
        match addr >> 24 {
            4 if addr <= 0x0400_03ff => self.write_io(addr, value),
            5..=7 => self.video.write_16(addr & !1, value),
            13 if self.save.is_eeprom(addr, self.rom_len()) => {
                self.save.eeprom_write(self.now(), value)
            }
            8..=13 => {
                if let Some(rtc) = &mut self.rtc {
                    rtc.write(addr & ROM_MASK & !1, value);
                }
            }
            14 | 15 => self.save.write(addr as u16, (value >> (8 * (addr & 1))) as u8, self.now()),
            _ => self.default_write_16(addr & !1, value),
        }
    }

    #[inline(never)]
    fn write_32(&mut self, addr: Addr, value: u32) {
        if matches!(addr >> 24, 14 | 15) {
            self.save.write(addr as u16, (value >> (8 * (addr & 3))) as u8, self.now());
        } else {
            let addr = addr & !3;
            self.write_16(addr, value as u16);
            self.write_16(addr + 2, (value >> 16) as u16);
        }
    }
}

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> MemoryInterface for SystemBus<R, I> {
    // Work RAM and cartridge ROM are decoded inline; everything else goes
    // through the out-of-line `BusIO` decoder.

    /// Thumb code runs from wait state 0 ROM almost always.
    #[inline(always)]
    fn fetch_16(&mut self, addr: u32, access: MemoryAccess) -> u16 {
        if addr >> 24 == 8
            && let Some(word) = self.rom_word(addr)
        {
            let sequential = matches!(access, MemoryAccess::Seq) && addr & 0x1ffff != 0;
            self.ticks += u32::from(self.timing[8][0][usize::from(sequential)]);
            return (word >> ((addr & 2) * 8)) as u16;
        }
        self.load_16(addr, access)
    }

    /// ARM code runs from internal work RAM or wait state 0 ROM.
    #[inline(always)]
    fn fetch_32(&mut self, addr: u32, access: MemoryAccess) -> u32 {
        match addr >> 24 {
            3 => {
                self.ticks += u32::from(self.timing[3][1][0]);
                self.iwram.read_32(addr)
            }
            8 => match self.rom_word(addr) {
                Some(word) => {
                    let sequential = matches!(access, MemoryAccess::Seq) && addr & 0x1ffff != 0;
                    self.ticks += u32::from(self.timing[8][1][usize::from(sequential)]);
                    word
                }
                None => self.load_32(addr, access),
            },
            _ => self.load_32(addr, access),
        }
    }

    #[inline(always)]
    fn load_8(&mut self, addr: u32, access: MemoryAccess) -> u8 {
        self.ticks += self.bus_cycles(addr, access, false);
        match addr >> 24 {
            2 => self.ewram.read_8(addr),
            3 => self.iwram.read_8(addr),
            8..=13 => match self.rom_word(addr) {
                Some(word) => (word >> ((addr & 3) * 8)) as u8,
                None => self.read_8(addr),
            },
            _ => self.read_8(addr),
        }
    }

    #[inline(always)]
    fn load_16(&mut self, addr: u32, access: MemoryAccess) -> u16 {
        self.ticks += self.bus_cycles(addr, access, false);
        match addr >> 24 {
            2 => self.ewram.read_16(addr),
            3 => self.iwram.read_16(addr),
            8..=13 => match self.rom_word(addr) {
                Some(word) => (word >> ((addr & 2) * 8)) as u16,
                None => self.read_16(addr),
            },
            _ => self.read_16(addr),
        }
    }

    #[inline(always)]
    fn load_32(&mut self, addr: u32, access: MemoryAccess) -> u32 {
        self.ticks += self.bus_cycles(addr, access, true);
        match addr >> 24 {
            2 => self.ewram.read_32(addr),
            3 => self.iwram.read_32(addr),
            8..=13 => match self.rom_word(addr) {
                Some(word) => word,
                None => self.read_32(addr),
            },
            _ => self.read_32(addr),
        }
    }

    #[inline(always)]
    fn store_8(&mut self, addr: u32, value: u8, access: MemoryAccess) {
        self.ticks += self.bus_cycles(addr, access, false);
        self.effects = self.effects.wrapping_add(1);
        match addr >> 24 {
            2 => self.ewram.write_8(addr, value),
            3 => self.iwram.write_8(addr, value),
            _ => return self.write_8(addr, value),
        }
        #[cfg(feature = "jit")]
        self.code.write(addr);
    }

    #[inline(always)]
    fn store_16(&mut self, addr: u32, value: u16, access: MemoryAccess) {
        self.ticks += self.bus_cycles(addr, access, false);
        self.effects = self.effects.wrapping_add(1);
        match addr >> 24 {
            2 => self.ewram.write_16(addr, value),
            3 => self.iwram.write_16(addr, value),
            _ => return self.write_16(addr, value),
        }
        #[cfg(feature = "jit")]
        self.code.write(addr);
    }

    #[inline(always)]
    fn store_32(&mut self, addr: u32, value: u32, access: MemoryAccess) {
        self.ticks += self.bus_cycles(addr, access, true);
        self.effects = self.effects.wrapping_add(1);
        match addr >> 24 {
            2 => self.ewram.write_32(addr, value),
            3 => self.iwram.write_32(addr, value),
            _ => return self.write_32(addr, value),
        }
        #[cfg(feature = "jit")]
        self.code.write(addr);
    }

    #[inline]
    fn firmware_call(&mut self, number: u8, registers: &mut [u32; 15]) -> bool {
        if self.bios.is_some() {
            return false;
        }
        self.work.bios_calls = self.work.bios_calls.wrapping_add(1);
        self.work.last_bios_call = number;
        let effects_before = self.effects;
        match number {
            1 => {
                let flags = registers[0];
                if flags & 1 != 0 {
                    self.ewram.clear(0..0x4_0000);
                }
                if flags & 2 != 0 {
                    self.iwram.clear(0..0x7e00);
                }
                #[cfg(feature = "jit")]
                if flags & 3 != 0 {
                    self.code.flush_all();
                }
                if flags & 4 != 0 {
                    self.video.clear_palette();
                }
                self.video.clear_vram_and_oam(flags & 8 != 0, flags & 16 != 0);
                self.video.write_dispcnt(0x80);
            }
            2 | 3 => self.halted = true,
            4 | 5 if core::mem::take(&mut self.wait_again) => self.halted = self.bios_wait != 0,
            4 | 5 => {
                let vblank = number == 5;
                self.bios_wait = if vblank {
                    1
                } else {
                    registers[1] as u16 & INTERRUPTS
                };
                if registers[0] != 0 || vblank {
                    self.irq_flags &= !self.bios_wait;
                }
                self.irq_master = true;
                self.halted = self.bios_wait != 0;
            }
            6 | 7 => {
                let swapped = usize::from(number == 7);
                let numerator = registers[swapped] as i32;
                let denominator = registers[1 - swapped] as i32;
                let (quotient, remainder) = if denominator == 0 {
                    (if numerator < 0 { -1 } else { 1 }, numerator)
                } else {
                    (
                        numerator.wrapping_div(denominator),
                        numerator.wrapping_rem(denominator),
                    )
                };
                registers[0] = quotient as u32;
                registers[1] = remainder as u32;
                registers[3] = quotient.unsigned_abs();
            }
            8 => registers[0] = registers[0].isqrt(),
            9 => registers[0] = arc_tan(registers[0] as i32) as u32,
            0x0a => registers[0] = arc_tan2(registers[0] as i16 as i32, registers[1] as i16 as i32).into(),
            0x0b | 0x0c => {
                self.copy_firmware(registers[0], registers[1], registers[2], number == 0x0c)
            }
            0x0e | 0x0f => self.affine_firmware(registers, number == 0x0f),
            0x11 | 0x12 => self.decompress_lz77(registers[0], registers[1], number == 0x12),
            0x14 | 0x15 => self.unpack_runs(registers[0], registers[1], number == 0x15),
            _ => {
                self.unhandled_bios_call = Some(number);
                return false;
            }
        }
        self.work.bios_accesses = self.work.bios_accesses.wrapping_add(self.effects.wrapping_sub(effects_before));
        // A service may halt or change interrupt state.
        self.batch_break = true;
        self.idle_cycle();
        true
    }

    fn idle_cycle(&mut self) {
        self.ticks += 1;
    }

    /// A loop is a candidate for [`GameBoyAdvance::skip_idle_loop`] only when
    /// it returns to the same place without writing memory in between, so
    /// loops doing real work stay in the fast batch loop.
    #[inline(always)]
    fn backward_branch(&mut self, target: u32) {
        if (target, self.effects) == self.last_branch {
            self.loop_branch = true;
            self.batch_break = true;
        } else {
            self.last_branch = (target, self.effects);
        }
    }
}

#[cfg(test)]
mod red_rescue;

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn arc_tangents_match_the_directions() {
        for (x, y, angle) in [(1, 0, 0), (0, 5, 0x4000), (-3, 0, 0x8000), (0, -9, 0xc000)] {
            assert_eq!(arc_tan2(x, y), angle);
        }
        // 45 degrees apart, the eighths of a turn; and in between.
        for (x, y) in [(100i32, 100i32), (-100, 100), (-100, -100), (100, -100), (32767, 1), (-32768, -32768), (30, -70), (-7, 250)] {
            let exact = f64::from(y).atan2(f64::from(x)) / core::f64::consts::TAU * 65536.0;
            let error = f64::from(arc_tan2(x, y).wrapping_sub(exact.round() as i32 as u16) as i16);
            assert!(error.abs() < 16.0, "{x} {y}: {error}");
        }
    }

    /// The shortcut for a copy between addresses without memory takes the
    /// time that the copy does, which a burst's end still goes through.
    #[test]
    fn copies_to_nowhere_only_take_time() {
        for (source, words) in [(0xeb01_1afc, 0x30), (0xeb01_ff40, 0x30), (0xeb01_ff40, 0x38), (0x4600_0000, 8)] {
            for (number, width) in [(0x0c, 4), (0x0b, 2)] {
                let mut machine = GameBoyAdvance::new([0u32; 0xc0 / 4], Boot::Cartridge).unwrap();
                let bus = &mut machine.cpu.bus;
                let mut registers = [0; 15];
                registers[..3].copy_from_slice(&[source, 0x46c0_56c0, words]);
                let (ticks, effects) = (bus.ticks, bus.effects);
                assert!(bus.firmware_call(number, &mut registers));
                let mut expected = 1; // the call itself
                for index in 0..words {
                    let access = if index == 0 { MemoryAccess::NonSeq } else { MemoryAccess::Seq };
                    expected += bus.bus_cycles(source + index * width, access, width == 4)
                        + bus.bus_cycles(0x46c0_56c0 + index * width, access, width == 4);
                }
                assert_eq!((bus.ticks - ticks, bus.effects - effects), (expected, words), "{source:x} {words} {width}");
            }
        }
    }

    #[test]
    fn runs_unpack_to_both_kinds_of_memory() {
        let mut machine = GameBoyAdvance::new([0u32; 0xc0 / 4], Boot::Cartridge).unwrap();
        let bus = &mut machine.cpu.bus;
        // 9 bytes: five times 7, then 1, 2, 3, 4.
        for (i, byte) in [0x30, 9, 0, 0, 0x82, 7, 3, 1, 2, 3, 4].into_iter().enumerate() {
            bus.write_8(0x0200_0000 + i as u32, byte);
        }
        for (number, to) in [(0x14, 0x0200_1000), (0x15, 0x0600_0000)] {
            let mut registers = [0; 15];
            registers[..2].copy_from_slice(&[0x0200_0000, to]);
            assert!(bus.firmware_call(number, &mut registers));
            let bytes: std::vec::Vec<u8> = (0..9).map(|i| bus.load_8(to + i, MemoryAccess::Seq)).collect();
            assert_eq!(bytes, [7, 7, 7, 7, 7, 1, 2, 3, 4]);
        }
    }

    #[test]
    fn pending_irq_stops_the_batch_when_cpsr_unmasks_it() {
        let mut rom = [0; 0xc0 / 4];
        rom[..3].copy_from_slice(&[
            0xe1a0_0000, // mov r0, r0
            0xe321_f05f, // msr cpsr_c, #0x5f
            0xe3a0_0055, // mov r0, #0x55
        ]);
        let mut bios = Box::new([0; BIOS_SIZE]);
        bios[0x18..0x1c].copy_from_slice(&0xeaff_fffeu32.to_le_bytes());
        let mut machine = GameBoyAdvance::new(rom, Boot::Bios(bios)).unwrap();
        machine.cpu.cpsr.set(0xdf);
        machine.cpu.pc = GAMEPAK;
        machine.cpu.reload_pipeline32();
        machine.cpu.bus.enabled_irq = 1;
        machine.cpu.bus.irq_flags = 1;
        machine.cpu.bus.irq_master = true;

        machine.run(100);

        assert_eq!(machine.cpu.get_next_pc(), 0x18);
        assert_eq!(
            machine.cpu.gpr[0], 0,
            "the IRQ must precede the next guest instruction"
        );
    }

    #[cfg(feature = "jit")]
    #[test]
    fn translated_cartridge_loads_follow_cache_eviction() {
        use crate::packed::{PAGE, PREFIX, SLOTS, Tail};
        let mut rom = alloc::vec![0; PREFIX + PAGE * (SLOTS + 1)];
        // ldr r1,[r0]; ldrb r2,[r0,#1]; ldrh r3,[r0,#2]; b start
        for (i, op) in [0xe590_1000u32, 0xe5d0_2001, 0xe1d0_30b2, 0xeaff_fffb].into_iter().enumerate() {
            rom[4 * i..4 * i + 4].copy_from_slice(&op.to_le_bytes());
        }
        let mut tail = Tail::new(&rom[..PREFIX]).unwrap();
        let mut scratch = alloc::vec![0; Tail::scratch_size()];
        for i in 0..=SLOTS {
            let pos = PREFIX + i * PAGE;
            rom[pos + PAGE - 4..pos + PAGE].copy_from_slice(&(0x1234_5678u32 + i as u32 * 0x10101).to_le_bytes());
            tail.push(&rom[pos - 16..pos + PAGE], &mut scratch).unwrap();
        }
        let mut jit = GameBoyAdvance::new(rom_words(&rom[..PREFIX]), Boot::Cartridge).unwrap();
        jit.attach_tail(tail);
        jit.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
        jit.set_jit_exact(true);
        let mut reference = GameBoyAdvance::new(rom_words(&rom), Boot::Cartridge).unwrap();
        for i in (0..=SLOTS).chain([0, SLOTS]) {
            let addr = GAMEPAK + (PREFIX + (i + 1) * PAGE - 4) as u32;
            for machine in [&mut jit, &mut reference] {
                machine.cpu.gpr[0] = addr;
                machine.run(4096);
            }
            assert_eq!(jit.cycles(), reference.cycles());
            assert_eq!(jit.registers(), reference.registers());
            assert_eq!(jit.registers()[1], 0x1234_5678 + i as u32 * 0x10101);
        }
        assert!(jit.work().interpreted < reference.work().interpreted / 2);
    }

    /// Code on the stack (Pokemon's flash routines) must not send every
    /// push to the interpreter, but a push over that code must be seen.
    #[cfg(feature = "jit")]
    #[test]
    fn pushes_beside_translated_code_stay_translated() {
        const CODE: u32 = 0x0300_7e40;
        const CODE_WORD: u32 = 0x4738_3501; // add r5, #1; bx r7
        let mut rom = [0; 0x100 / 4];
        rom[0] = 0xbc0f_b40f; // push {r0-r3}; pop {r0-r3}
        rom[1] = 0x4730_3401; // add r4, #1; bx r6
        rom[2] = 0xe7fa; // b 0
        let make = |sp| {
            let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
            let cpu = &mut machine.cpu;
            cpu.cpsr.set(0x3f);
            cpu.gpr = [0; 15];
            cpu.gpr[2] = CODE_WORD;
            cpu.gpr[6] = CODE | 1;
            cpu.gpr[7] = GAMEPAK + 9;
            cpu.gpr[13] = sp;
            cpu.pc = GAMEPAK;
            cpu.reload_pipeline16();
            cpu.bus.ticks = 0;
            cpu.bus.iwram.write_32(CODE, CODE_WORD);
            machine
        };
        // Below the code, across two bitmap words, right under it, over it.
        for (sp, over) in [(CODE - 0x20, false), (CODE - 0x38, false), (CODE, false), (CODE + 8, true)] {
            let (mut jit, mut interpreter) = (make(sp), make(sp));
            jit.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
            jit.set_jit_exact(true);
            for _ in 0..200 {
                jit.run(501);
                interpreter.run(501);
                assert_eq!((jit.cycles(), jit.registers()), (interpreter.cycles(), interpreter.registers()), "sp {sp:#x}");
            }
            assert!(jit.registers()[5] > 1000);
            let share = jit.work().interpreted as f32 / interpreter.work().interpreted as f32;
            assert!(if over { share > 0.1 } else { share < 0.01 }, "sp {sp:#x}: {share}");
        }
    }

    /// Code patched back and forth: each version is translated once, and
    /// removing one block leaves the marks of the next in the same word.
    #[cfg(feature = "jit")]
    #[test]
    fn patched_code_runs_as_written() {
        const CODE: u32 = 0x0300_1000;
        let mut rom = [0; 0x100 / 4];
        rom[0] = 0x4740_4730; // bx r6; bx r8
        rom[1] = 0xe7fc; // b 0
        let make = || {
            let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
            let cpu = &mut machine.cpu;
            cpu.cpsr.set(0x3f);
            cpu.gpr = [0; 15];
            cpu.gpr[6] = CODE | 1; // add r4, #1; add r4, #0; bx r7
            cpu.gpr[7] = GAMEPAK + 3;
            cpu.gpr[8] = (CODE + 6) | 1; // add r5, #1; bx r9
            cpu.gpr[9] = GAMEPAK + 5;
            cpu.pc = GAMEPAK;
            cpu.reload_pipeline16();
            cpu.bus.ticks = 0;
            cpu.bus.iwram.write_32(CODE, 0x3400_3401);
            cpu.bus.iwram.write_32(CODE + 4, 0x3501_4738);
            cpu.bus.iwram.write_32(CODE + 8, 0x4748);
            machine
        };
        let (mut jit, mut interpreter) = (make(), make());
        jit.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
        jit.set_jit_exact(true);
        // Removing the first block leaves the shared word marked.
        let mut runtime = jit.jit.take().unwrap();
        for key in [CODE | 1, (CODE + 6) | 1] {
            assert!(jit.jit_block(&mut runtime, key).is_some());
        }
        let code = &mut jit.cpu.bus.code;
        runtime.invalidate(&[CODE..CODE + 4], &mut code.iw, &mut code.ew);
        let word = (CODE & 0x7fff) / 4;
        assert_eq!(code.iw[word as usize / 32] >> (word % 32) & 7, 0b110);
        jit.jit = Some(runtime);
        for step in 0..400u32 {
            for machine in [&mut jit, &mut interpreter] {
                machine.run(501);
                // The first block's own word when it has run, and the shared
                // word before it runs again.
                for (pc, addr, value) in [
                    (GAMEPAK + 2, CODE, 0x3400_3401 + step % 2),
                    (GAMEPAK + 4, CODE + 4, 0x3501_4738 + (step % 3 << 16)),
                ] {
                    while machine.cpu_status().pc != pc {
                        machine.run(1);
                    }
                    machine.cpu.bus.store_32(addr, value, MemoryAccess::Seq);
                }
            }
            assert_eq!((jit.cycles(), jit.registers()), (interpreter.cycles(), interpreter.registers()), "step {step}");
        }
        let stats = jit.jit_stats().unwrap();
        assert!(stats.blocks < 60 && stats.revived > 300, "{stats:?}");
    }

    #[test]
    fn reads_past_the_cartridge_are_not_zero() {
        let mut machine = GameBoyAdvance::new(alloc::vec![0u32; 64], Boot::Cartridge).unwrap();
        let bus = &mut machine.cpu.bus;
        assert_eq!(bus.read_32(0xeaff_fffc), OPEN_BUS);
        assert_eq!(bus.read_16(0xeaff_fffe), 0x46c0);
        assert_eq!((bus.read_8(0xeaff_fffe), bus.read_8(0xeaff_ffff)), (0xc0, 0x46));
    }

    /// BIOS calls that only copy or compute run without leaving translated
    /// code, with the same state and time as stepping through them.
    #[cfg(feature = "jit")]
    #[test]
    fn bios_calls_stay_translated() {
        // add r4, #1; r0-r2 = r5-r7; bl 0x20; mov r3, r4; b 0
        let mut rom = [0; 0x100 / 4];
        rom[..4].copy_from_slice(&[0x1c28_3401, 0x1c3a_1c31, 0xf80a_f000, 0xe7f7_1c23]);
        for (call, r6, r7) in [(0x0bu32, 0x0200_0100, 16), (0x0c, 0x0600_0000, 8), (0x0b, 0x0300_0000, 1 << 24 | 40), (0x06, 7, 0)] {
            rom[8] = 0x4770_df00 | call; // svc call; bx lr
            let make = || {
                let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
                let cpu = &mut machine.cpu;
                cpu.cpsr.set(0x3f);
                cpu.gpr = [0; 15];
                (cpu.gpr[5], cpu.gpr[6], cpu.gpr[7]) = (GAMEPAK, r6, r7);
                cpu.pc = GAMEPAK;
                cpu.reload_pipeline16();
                cpu.bus.ticks = 0;
                machine
            };
            let (mut jit, mut interpreter) = (make(), make());
            jit.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
            jit.set_jit_exact(true);
            for _ in 0..200 {
                jit.run(5003);
                interpreter.run(5003);
                assert_eq!((jit.cycles(), jit.registers()), (interpreter.cycles(), interpreter.registers()), "call {call:#x}");
            }
            assert!(jit.registers()[4] > 1000);
            assert_eq!(jit.work().bios_calls, interpreter.work().bios_calls);
            let share = jit.work().interpreted as f32 / interpreter.work().interpreted as f32;
            assert!(share < 0.05, "call {call:#x}: {share}");
        }
    }

    /// VBlankIntrWait lets the handlers of other interrupts run when they are
    /// due, and waits on after them.
    #[test]
    fn a_wait_for_vblank_runs_other_handlers_on_time() {
        let mut rom = [0; 0x100 / 4];
        rom[0] = 0x3401_df05; // swi 5; add r4, #1
        rom[1] = 0x46c0_e7fc; // b 0
        rom[0x80 / 4..0x80 / 4 + 6].copy_from_slice(&[
            0xe285_5001, // add r5, r5, #1
            0xe1d0_60b6, // ldrh r6, [r0, #6]
            0xe280_0c02, // add r0, r0, #0x200
            0xe1d0_10b2, // ldrh r1, [r0, #2]
            0xe1c0_10b2, // strh r1, [r0, #2]
            0xe12f_ff1e, // bx lr
        ]);
        let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
        let cpu = &mut machine.cpu;
        cpu.cpsr.set(0x3f);
        cpu.banks.gpr_banked_r13[CpuMode::Irq.bank_index()] = 0x0300_7fa0;
        cpu.gpr = [0; 15];
        cpu.gpr[13] = 0x0300_7f00;
        cpu.pc = GAMEPAK;
        cpu.reload_pipeline16();
        cpu.bus.ticks = 0;
        cpu.bus.iwram.write_32(0x0300_7ffc, GAMEPAK + 0x80);
        cpu.bus.video.dispstat.write(80 << 8 | 1 << 5 | 1 << 3); // VCount 80 and VBlank
        cpu.bus.enabled_irq = 5;
        for frame in 0..3 {
            while machine.cpu.bus.video.regs.vcount != 90 {
                machine.run(1000);
            }
            let r = machine.registers();
            assert_eq!((r[4], r[5], r[6]), (frame, 2 * frame + 1, 80));
            while machine.cpu.bus.video.regs.vcount != 170 {
                machine.run(1000);
            }
            let r = machine.registers();
            assert_eq!((r[4], r[5], r[6]), (frame + 1, 2 * frame + 2, 160));
        }
    }

    /// Without a BIOS image the interrupt stub runs in one go: the same
    /// state at every cycle count as stepping through the same code.
    #[test]
    fn native_irq_stub_matches_its_instructions() {
        let mut bios = Box::new([0; BIOS_SIZE]);
        for (addr, byte) in bios.iter_mut().enumerate() {
            *byte = firmware_irq_byte(addr as u32);
        }
        // Counts in r4 (Thumb); an HBlank interrupt handler counts in r5.
        let mut rom = [0; 0x100 / 4];
        rom[0] = 0x3401_3401; // add r4, #1 (twice)
        rom[1] = 0xe7fc_3401; // add r4, #1; b 0
        rom[0x80 / 4..0x80 / 4 + 5].copy_from_slice(&[
            0xe285_5001, // add r5, r5, #1
            0xe280_0c02, // add r0, r0, #0x200
            0xe3a0_1002, // mov r1, #2
            0xe1c0_10b2, // strh r1, [r0, #2]
            0xe12f_ff1e, // bx lr
        ]);
        let make = |boot| {
            let mut machine = GameBoyAdvance::new(rom, boot).unwrap();
            let cpu = &mut machine.cpu;
            cpu.cpsr.set(0x3f);
            cpu.banks.gpr_banked_r13[CpuMode::Irq.bank_index()] = 0x0300_7fa0;
            cpu.gpr = [0; 15];
            cpu.gpr[13] = 0x0300_7f00;
            cpu.pc = GAMEPAK;
            cpu.reload_pipeline16();
            cpu.bus.ticks = 0;
            cpu.bus.iwram.write_32(0x0300_7ffc, GAMEPAK + 0x80);
            cpu.bus.video.dispstat.write(1 << 4);
            cpu.bus.enabled_irq = 2;
            cpu.bus.irq_master = true;
            machine
        };
        let (mut native, mut stepped) = (make(Boot::Cartridge), make(Boot::Bios(bios)));
        for slice in 0..20_000 {
            let budget = 1 + slice * 7 % 97;
            assert!(native.run(budget) == stepped.run(budget));
            let state = |machine: &GameBoyAdvance<_>| {
                let cpu = &machine.cpu;
                (machine.cycles(), cpu.gpr, cpu.pc, cpu.cpsr.get(), cpu.spsr.get(), cpu.bus.effects)
            };
            assert_eq!(state(&native), state(&stepped), "slice {slice}");
            assert_eq!(native.cpu.next_fetch_access() as u8, stepped.cpu.next_fetch_access() as u8);
        }
        assert!(native.cpu.gpr[5] > 500);
        assert!(native.work().interpreted < stepped.work().interpreted);
    }

    #[test]
    fn dma_runs_in_bulk_as_a_unit_at_a_time() {
        let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
        let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
        let bus = &mut machine.cpu.bus;
        const UNITS: u32 = 3000;
        for i in 0..UNITS {
            bus.iwram.write_16(0x0300_0000 + 2 * i, i as u16 ^ 0x5a5a);
        }
        bus.sync_clock();
        let start = bus.now();
        // DMA 3: halfwords from the end of the table backwards into VRAM,
        // now, with an interrupt at the end.
        bus.write_io(0x0400_00d4, (2 * (UNITS - 1)) as u16);
        bus.write_io(0x0400_00d6, 0x0300);
        bus.write_io(0x0400_00d8, 0);
        bus.write_io(0x0400_00da, 0x0600);
        bus.write_io(0x0400_00dc, UNITS as u16);
        bus.write_io(0x0400_00de, 0x8000 | 0x4000 | 0x80);
        while bus.dma_step() {}
        for i in 0..UNITS {
            assert_eq!(bus.video.renderer.vram.read_16(2 * i), (UNITS - 1 - i) as u16 ^ 0x5a5a, "unit {i}");
        }
        // The first unit is non-sequential (2 extra cycles); each reads
        // IWRAM and writes VRAM in a cycle apiece.
        assert_eq!(bus.now() - start, 2 + 2 * u64::from(UNITS));
        assert_eq!(bus.work.dma_units, UNITS);
        assert_eq!(bus.dma_latch, 0x5a5a_5a5a);
        assert_ne!(bus.irq_flags & 1 << 11, 0);
        assert_eq!(bus.dma_active, 0);

        // A fill: words from a fixed source over the whole of VRAM below its
        // mirror (0x6000 units, in runs up to each event).
        bus.iwram.write_32(0x0300_7000, 0x1234_abcd);
        bus.sync_clock();
        let start = bus.now();
        bus.write_io(0x0400_00d4, 0x7000);
        bus.write_io(0x0400_00d6, 0x0300);
        bus.write_io(0x0400_00d8, 0);
        bus.write_io(0x0400_00da, 0x0600);
        bus.write_io(0x0400_00dc, 0x6000);
        bus.write_io(0x0400_00de, 0x8000 | 0x400 | 0x100);
        while bus.dma_step() {}
        for offset in (0..0x1_8000).step_by(4) {
            assert_eq!(bus.video.renderer.vram.read_32(offset), 0x1234_abcd, "offset {offset:#x}");
        }
        // A word: one cycle from IWRAM, two into VRAM (16-bit bus).
        assert_eq!(bus.now() - start, 2 + 3 * 0x6000);
        assert_eq!(bus.work.dma_units, UNITS + 0x6000);
    }

    /// From the cartridge, across a 128 KiB boundary: the same bytes and
    /// time as the units add up to, and no unit starts after an event.
    #[test]
    fn dma_from_rom_runs_in_bulk() {
        const FIRST: u32 = 0x1_f000;
        let mut rom = alloc::vec![0u32; 0x4_0000 / 4];
        for (i, word) in rom.iter_mut().enumerate() {
            *word = (i as u32).wrapping_mul(0x9e37_79b1);
        }
        for (word, destination) in [(true, 0x0600_0000u32), (false, 0x0600_0000), (true, 0x0200_0000), (false, 0x0300_0000)] {
            let mut machine = GameBoyAdvance::new(rom.clone(), Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
            let bus = &mut machine.cpu.bus;
            let (width, units) = if word { (4, 0x800) } else { (2, 0x1000) };
            let mut expected = 2;
            for i in 0..units {
                let access = if i == 0 { MemoryAccess::NonSeq } else { MemoryAccess::Seq };
                expected += bus.bus_cycles(GAMEPAK + FIRST + i * width, access, word)
                    + bus.bus_cycles(destination + i * width, access, word);
            }
            bus.sync_clock();
            let start = bus.now();
            bus.write_io(0x0400_00d4, FIRST as u16);
            bus.write_io(0x0400_00d6, ((GAMEPAK + FIRST) >> 16) as u16);
            bus.write_io(0x0400_00d8, destination as u16);
            bus.write_io(0x0400_00da, (destination >> 16) as u16);
            bus.write_io(0x0400_00dc, units as u16);
            bus.write_io(0x0400_00de, 0x8000 | if word { 0x400 } else { 0 });
            let mut steps = 0;
            loop {
                let due = bus.next_event();
                if !bus.dma_step() {
                    break;
                }
                assert!(bus.now() < due + 16, "a unit started after the event");
                bus.advance_timing();
                steps += 1;
            }
            assert!(steps < units / 8, "{steps} steps");
            assert_eq!(bus.now() - start, u64::from(expected));
            for i in 0..units * width / 4 {
                let at = destination + 4 * i;
                let value = bus.read_32(at);
                assert_eq!(value, rom[((FIRST + 4 * i) / 4) as usize], "{at:x}");
            }
        }
    }

    #[test]
    fn quiet_sound_timer_overflows_wait_for_the_refill_request() {
        let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
        let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
        let bus = &mut machine.cpu.bus;
        bus.write_io(0x0400_0084, 0x80); // sound on
        bus.write_io(0x0400_0082, 0x0300); // FIFO A on both sides; both on timer 0
        bus.write_io(0x0400_00c0, 0x00a0); // DMA 1 refills A; nothing refills B
        bus.write_io(0x0400_00c2, 0x0400);
        bus.write_io(0x0400_00c6, 0xb600);
        for word in 0..8 {
            bus.write_io(0x0400_00a0, word);
            bus.write_io(0x0400_00a2, word);
        }
        bus.write_io(0x0400_0100, 0xff00); // an overflow every 256 cycles
        bus.write_io(0x0400_0102, 0x80);
        bus.sync_clock();
        let start = bus.timers_at;
        // 32 bytes: the 16th overflow leaves 16 and asks for more.
        assert_eq!((bus.next_overflow, bus.next_timer), (start + 256, start + 16 * 256));

        bus.cycles = start + 3 * 256 + 10;
        assert_eq!(bus.read_io(0x0400_0100), 0xff0a);
        assert_eq!(bus.audio.quiet_overflows(0, 1), 32 - 3 - 17);
        assert_eq!(bus.next_overflow, start + 4 * 256);

        // A sixth word in the FIFO puts the request further off.
        bus.write_io(0x0400_00a0, 0);
        assert_eq!(bus.next_timer, start + 18 * 256);
    }

    #[test]
    fn a_counted_timer_is_an_event_when_the_counting_one_overflows() {
        let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
        let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
        let bus = &mut machine.cpu.bus;
        bus.write_io(0x0400_0104, 0xfffb); // timer 1: every 5 overflows of timer 0
        bus.write_io(0x0400_0106, 0xc4);
        bus.write_io(0x0400_0100, 0xff00); // an overflow every 256 cycles
        bus.write_io(0x0400_0102, 0x80);
        let start = bus.timers_at;
        assert_eq!((bus.next_overflow, bus.next_timer), (start + 256, start + 5 * 256));

        // Reads in between see the overflows that are not events.
        bus.cycles = start + 3 * 256 + 10;
        assert_eq!((bus.read_io(0x0400_0104), bus.irq_flags), (0xfffe, 0));
        assert_eq!(bus.next_timer, start + 5 * 256);
        bus.cycles = start + 5 * 256;
        bus.advance_timing();
        assert_eq!((bus.read_io(0x0400_0104), bus.irq_flags), (0xfffb, 1 << 4));
        assert_eq!(bus.next_timer, start + 10 * 256);
    }

    #[test]
    fn put_off_line_end_shows_in_reads_and_returns_for_a_vcount_irq() {
        let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
        let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
        machine.cpu.pc = GAMEPAK;
        machine.cpu.reload_pipeline32();
        while machine.cpu.bus.line_end_at == u64::MAX {
            machine.run(100);
        }
        let bus = &mut machine.cpu.bus;
        bus.sync_clock();
        let (due, line) = (bus.line_end_at, bus.read_io(0x0400_0006));
        bus.cycles = due - 1;
        assert_eq!(bus.read_io(0x0400_0006), line, "before the line end");
        bus.cycles = due;
        assert_eq!(bus.read_io(0x0400_0006), line + 1, "at the line end");
        assert_eq!(bus.line_end_at, u64::MAX);

        // Asking for a VCOUNT interrupt at the next line makes its start an
        // event again.
        while machine.cpu.bus.line_end_at == u64::MAX {
            machine.run(100);
        }
        let bus = &mut machine.cpu.bus;
        let (due, next_line) = (bus.line_end_at, bus.video.regs.vcount as u16 + 1);
        bus.write_io(0x0400_0004, 1 << 5 | next_line << 8);
        assert_eq!((bus.next_video, bus.line_end_at), (due, u64::MAX));
    }

    #[test]
    fn timer_polled_without_change_bounds_idle_skips() {
        let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
        let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
        let bus = &mut machine.cpu.bus;
        bus.sync_clock();
        bus.write_io(0x0400_010e, 0x81); // timer 3 on, 64 cycles a count
        let effects = bus.effects;
        let first = bus.read_io(0x0400_010c);
        assert_eq!(bus.effects, effects + 1, "a new value is an effect");
        assert_eq!(bus.skip_limit, u64::MAX);
        let second = bus.read_io(0x0400_010c);
        assert_eq!(second, first);
        assert_eq!(bus.effects, effects + 1, "the same value again is not");
        let limit = bus.skip_limit;
        assert!(limit > bus.now() && limit <= bus.now() + 64);

        // Past the limit the counter may differ: the loop is no longer idle.
        bus.cycles = limit;
        bus.expire_skip_limit();
        assert_eq!((bus.skip_limit, bus.effects), (u64::MAX, effects + 2));
        assert_eq!(bus.read_io(0x0400_010c), first.wrapping_add(1));
    }

    /// Unpacking into video RAM goes its own way: the same bytes, cycles and
    /// effects as into work RAM of the same speed.
    #[test]
    fn unpacking_to_vram_matches_work_ram() {
        // Literals; an overlapping run from an odd and an even place at
        // offset 1; offsets 2, 3 and 13; an odd length, ending inside a run.
        let packed: [u8; 21] = [
            0x10, 47, 0, 0, 0b0001_1011, 1, 2, 3, 0x20, 0, 0x30, 1, 9, 0x50, 2, 0x10, 0, 0b1100_0000, 0x90, 12, 0xf0,
        ];
        let mut rom = [0; 0x100 / 4];
        for (at, byte) in packed.into_iter().enumerate() {
            rom[at / 4] |= u32::from(byte) << (8 * (at % 4));
        }
        let unpack = |destination| {
            let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
            let bus = &mut machine.cpu.bus;
            let (ticks, effects) = (bus.ticks, bus.effects);
            bus.decompress_lz77(GAMEPAK, destination, true);
            let used = (bus.ticks - ticks, bus.effects.wrapping_sub(effects));
            let bytes: [u8; 50] = core::array::from_fn(|at| bus.load_8(destination + at as u32, MemoryAccess::Seq));
            (used, bytes)
        };
        let (used, bytes) = unpack(0x0600_03f0);
        assert_eq!((used, bytes), unpack(0x0300_03f0));
        assert_eq!(bytes[..8], [1, 2, 3, 3, 3, 3, 3, 3]);
        // Bytes: in bulk, and one by one across the mirror.
        for (start, across) in [(0x0200_03f1, 0x0203_fff1), (0x0300_03f1, 0x0300_7ff1)] {
            let mut results = [start, across].map(|destination| {
                let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
                let bus = &mut machine.cpu.bus;
                let (ticks, effects) = (bus.ticks, bus.effects);
                bus.decompress_lz77(GAMEPAK, destination, false);
                let used = (bus.ticks - ticks, bus.effects.wrapping_sub(effects));
                (used, core::array::from_fn::<u8, 50, _>(|at| bus.load_8(destination + at as u32, MemoryAccess::Seq)))
            });
            assert_eq!(results[0], results[1]);
            results[0].1[47] = bytes[47];
            assert_eq!(results[0].1, bytes);
        }
    }

    /// Fills in bulk do what those store by store do, which cross the
    /// mirror here.
    #[test]
    fn bulk_fills_match_single_stores() {
        for (region, size) in [(0x0200_0000, 0x4_0000), (0x0300_0000, 0x8000)] {
            for (offset, options) in [(0, 0x0500_0009), (2, 0x0100_0009), (4, 0x0100_0007), (2, 0x0100_0001), (6, 0x0100_0010)] {
                let fill = |destination: u32| {
                    let mut machine = GameBoyAdvance::new([0x1234_5678; 0x100 / 4], Boot::Cartridge).unwrap();
                    let bus = &mut machine.cpu.bus;
                    let (ticks, effects) = (bus.ticks, bus.effects);
                    bus.copy_firmware(GAMEPAK, destination, options, false);
                    let used = (bus.ticks - ticks, bus.effects.wrapping_sub(effects));
                    let at = destination - 8;
                    (used, core::array::from_fn::<u8, 64, _>(|i| bus.load_8(at + i as u32, MemoryAccess::Seq)))
                };
                let (single, bulk) = (fill(region + size - 8 + offset), fill(region + 0x100 + offset));
                assert_eq!(single, bulk, "{region:x} {offset} {options:x}");
                assert_ne!(bulk.1[8..10], [0, 0]);
                assert_eq!(bulk.1[..8], [0; 8]);
            }
        }
    }

    /// Code learned in one session is translated before the game runs in
    /// the next, and the game then runs the same.
    #[cfg(feature = "jit")]
    #[test]
    fn learned_code_is_translated_ahead() {
        let mut rom = [0; 0x100 / 4];
        rom[0] = 0xe284_4001; // add r4, r4, #1
        rom[1] = 0xea00_0006; // b 0x24
        rom[9] = 0xe285_5001; // add r5, r5, #1
        rom[10] = 0xeaff_fff4; // b 0
        let make = || {
            let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
            machine.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
            machine.cpu.pc = GAMEPAK;
            machine.cpu.reload_pipeline32();
            machine
        };
        let mut first = make();
        first.run(5000);
        let learned = first.jit_learned().to_vec();
        assert!(learned.contains(&GAMEPAK) && learned.contains(&(GAMEPAK + 0x24)), "{learned:x?}");

        let mut second = make();
        // A damaged list: work RAM, and past the end of the cartridge.
        second.jit_learn([0x0300_0000, 0x09ff_fff0].into_iter().chain(learned.iter().copied()));
        second.jit_prefill(|| false);
        assert_eq!(second.jit_stats().unwrap().blocks, 0, "no time, no work");
        second.jit_prefill(|| true);
        let blocks = second.jit_stats().unwrap().blocks;
        assert!(blocks as usize >= learned.len());
        assert!(second.jit_stats().unwrap().links > 0, "link to the first block during prefill");
        second.run(5000);
        assert_eq!(second.registers(), first.registers());
        assert!(second.registers()[4] > 10);
    }
}
