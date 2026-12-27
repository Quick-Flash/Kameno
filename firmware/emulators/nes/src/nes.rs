/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::bus::BusCallbacks;
use crate::nes_ppu::PpuBus;
use crate::output::{LineJob, TileRow};
#[cfg(test)]
use alloc::boxed::Box;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

#[repr(C)]
pub struct Machine<'a> {
    pub scanline: u16,
    pub cpu: Cpu,
    pub irq: Interrupts,
    /// Internal CPU RAM exposed through the CPU bus, separate from registers.
    pub cpu_ram: [u8; 2048],
    pub joypad: Joypad,
    pub ppu: Ppu,
    pub timing: Timing,
    pub apu: Apu,
    /// Native six-bit palette indices, borrowed directly by line output.
    pub nes_draw_data: [u8; 256],
    pub cart: Cartridge<'a>,
}

/// The cartridge: its PRG window (bank tables and the instruction fetch
/// cache), the mapper and the host that holds the ROM and RAM.
#[repr(C)]
pub struct Cartridge<'a> {
    /// Mapped byte offsets, including the bus's PRG/CHR storage bases.
    pub prg_offsets: [u32; 4],
    pub chr_offsets: [u32; 8],
    pub prg_banks: [PrgBank; 4],
    // Base zero is invalid: only immutable $8000..$ffff ROM is cached.
    pub(crate) fetch_base: u16,
    pub(crate) fetch_bytes: [u8; 16],
    // Host capability is stable until reset.
    pub(crate) prefetch_enabled: bool,
    /// CPU writes since the current instruction began (MMC1 ignores the second
    /// of two consecutive writes).
    pub write_burst: u8,
    pub(crate) owned_storage: bool,
    pub bus: BusCallbacks<'a>,
    pub mapper: Mapper,
    // Cold owned ROM/RAM buffers must not force wide offsets for hot fields.
    pub rom: RomInfo,
}
impl Default for Cartridge<'_> {
    fn default() -> Self {
        Self {
            prg_offsets: [0; 4],
            chr_offsets: [0; 8],
            prg_banks: [PrgBank::Unmapped; 4],
            fetch_base: 0,
            fetch_bytes: [0; 16],
            prefetch_enabled: false,
            write_burst: 0,
            owned_storage: false,
            bus: BusCallbacks::empty(),
            mapper: Mapper::default(),
            rom: RomInfo::default(),
        }
    }
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper {
    /// The tile range that calls the mapper's PPU hook; empty unless the
    /// mapper sets one.
    pub mapper_ppu_tile_min: u8,
    pub mapper_ppu_tile_max: u8,
    pub mapper_chr_hi: u8,
    pub mapper_audio: u8,
    /// Whether the CPU clocks the mapper (`Machine::mapper_cpu_clock`) after
    /// each instruction. MMC3 disarms it once its A12 filter has saturated.
    pub cpu_clock_armed: bool,
    /// The active mapper's registers and memory; only one mapper is live.
    pub state: crate::mapper_state::MapperState,
}
impl Default for Mapper {
    /// No mapper selected, and an empty PPU tile range so the PPU hook is
    /// never called until a mapper sets one.
    fn default() -> Self {
        Self {
            mapper_ppu_tile_min: u8::MAX,
            mapper_ppu_tile_max: 0,
            mapper_chr_hi: 0,
            mapper_audio: 0,
            cpu_clock_armed: false,
            state: crate::mapper_state::MapperState::None,
        }
    }
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Apu {
    pub pulse1: Pulse,
    pub pulse2: Pulse,
    pub triangle: Triangle,
    pub noise: Noise,
    pub dmc: Dmc,
    pub status: ApuStatus,
    pub frame_counter: ApuFrameCounter,
    pub clock_count: u64,
    pub irq_line: u8,
    /// Quarter of the frame's sample buffer the next APU step renders. Kept
    /// apart from `clock_count`, which a $4017 write resets: games that write
    /// $4017 every frame would otherwise restart mid-frame and skip handing
    /// the frame's samples to the host.
    pub segment: u8,
    pub exp_audio: ApuExp,
    pub sample_buffer: [u8; 882],
    pub sample_index: u16,
}
impl Default for Apu {
    fn default() -> Self {
        Self {
            pulse1: Pulse::default(),
            pulse2: Pulse::default(),
            triangle: Triangle::default(),
            noise: Noise::default(),
            dmc: Dmc::default(),
            status: ApuStatus::default(),
            frame_counter: ApuFrameCounter::default(),
            clock_count: 0,
            irq_line: 0,
            segment: 0,
            exp_audio: ApuExp::default(),
            sample_buffer: [0; 882],
            sample_index: 0,
        }
    }
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct ApuExp {
    pub vrc6_pulse: [Vrc6PulseChannel; 2],
    pub vrc6_saw: Vrc6SawChannel,
    pub vrc6_shift: u8,
    pub vrc6_halt: u8,
    pub n163_ram: [u8; 128],
    pub n163_channel_out: [i16; 8],
    pub n163_ram_position: u8,
    pub n163_auto_increment: u8,
    pub n163_update_counter: u8,
    pub n163_current_channel: i8,
    pub n163_last_output: i16,
    pub n163_disable: u8,
    pub n163_acc: u32,
    pub s5b_regs: [u8; 16],
    pub s5b_current_register: u8,
    pub s5b_volume_lut: [u8; 16],
    pub s5b_timer: [i16; 3],
    pub s5b_step: [u8; 3],
    pub s5b_acc: u32,
    pub mmc5_square: [ApuMmc5Square; 2],
    pub mmc5_pcm_output: u8,
    pub mmc5_pcm_read_mode: u8,
    pub mmc5_pcm_irq_enabled: u8,
    pub vrc7: Vrc7,
}
impl Default for ApuExp {
    fn default() -> Self {
        Self {
            vrc6_pulse: [Vrc6PulseChannel::default(); 2],
            vrc6_saw: Vrc6SawChannel::default(),
            vrc6_shift: 0,
            vrc6_halt: 0,
            n163_ram: [0; 128],
            n163_channel_out: [0; 8],
            n163_ram_position: 0,
            n163_auto_increment: 0,
            n163_update_counter: 0,
            n163_current_channel: 0,
            n163_last_output: 0,
            n163_disable: 0,
            n163_acc: 0,
            s5b_regs: [0; 16],
            s5b_current_register: 0,
            s5b_volume_lut: [0; 16],
            s5b_timer: [0; 3],
            s5b_step: [0; 3],
            s5b_acc: 0,
            mmc5_square: [ApuMmc5Square::default(); 2],
            mmc5_pcm_output: 0,
            mmc5_pcm_read_mode: 0,
            mmc5_pcm_irq_enabled: 0,
            vrc7: Vrc7::default(),
        }
    }
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Vrc7 {
    pub reg: [u8; 64],
    pub inst_dump: [u8; 8],
    pub slot: [Vrc7Slot; 12],
    pub volume: [u8; 6],
    pub key_status: u8,
    pub active: u8,
    pub muted: u8,
    pub current_reg: u8,
    pub eg_acc: u32,
    pub out: i16,
}
impl Default for Vrc7 {
    fn default() -> Self {
        Self {
            reg: [0; 64],
            inst_dump: [0; 8],
            slot: [Vrc7Slot::default(); 12],
            volume: [0; 6],
            key_status: 0,
            active: 0,
            muted: 0,
            current_reg: 0,
            eg_acc: 0,
            out: 0,
        }
    }
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Vrc7Slot {
    pub phase: u32,
    pub inc: u32,
    pub eg: u16,
    pub eg_state: u8,
    pub key: u8,
    pub mul: u8,
    pub tl: u8,
    pub ar: u8,
    pub dr: u8,
    pub sl: u8,
    pub rr: u8,
    pub am: u8,
    pub vib: u8,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct ApuMmc5Square {
    pub duty: u8,
    pub volume: u8,
    pub constant_volume: u8,
    pub halt: u8,
    pub enabled: u8,
    pub duty_pos: u8,
    pub period: u16,
    pub timer: i32,
    pub length_counter: u8,
    pub length_reload: u8,
    pub env_start: u8,
    pub env_divider: u8,
    pub env_decay: u8,
    pub tick_acc: u32,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Vrc6SawChannel {
    pub acc_rate: u8,
    pub accumulator: u8,
    pub frequency: u16,
    pub enabled: u8,
    pub timer: i32,
    pub step: u8,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Vrc6PulseChannel {
    pub volume: u8,
    pub duty: u8,
    pub ignore_duty: u8,
    pub frequency: u16,
    pub enabled: u8,
    pub timer: i32,
    pub step: u8,
}
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct ApuStatus(pub u8);

impl ApuStatus {
    #[inline]
    pub const fn pulse1(self) -> u8 {
        self.0 & 0x01
    }
    #[inline]
    pub const fn pulse2(self) -> u8 {
        (self.0 >> 1) & 1
    }
    #[inline]
    pub const fn triangle(self) -> u8 {
        (self.0 >> 2) & 1
    }
    #[inline]
    pub const fn noise(self) -> u8 {
        (self.0 >> 3) & 1
    }
    #[inline]
    pub const fn dmc(self) -> u8 {
        (self.0 >> 4) & 1
    }
    #[inline]
    pub const fn frame_interrupt(self) -> u8 {
        (self.0 >> 6) & 1
    }
    #[inline]
    pub fn set_frame_interrupt(&mut self, value: u8) {
        self.0 = (self.0 & !0x40) | ((value & 1) << 6);
    }
}

#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct ApuFrameCounter(pub u8);

impl ApuFrameCounter {
    #[inline]
    pub const fn irq_inhibit(self) -> u8 {
        (self.0 >> 6) & 1
    }
    #[inline]
    pub const fn mode(self) -> u8 {
        self.0 >> 7
    }
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Dmc {
    pub control0: DmcControl0,
    pub control1: DmcControl1,
    pub sample_address: u8,
    pub sample_length: u8,
    pub enabled: u8,
    pub irq_flag: u8,
    pub cur_address: u16,
    pub bytes_remaining: u16,
    pub timer_period: u16,
    pub sample_buffer: u8,
    pub shift_reg: u8,
    pub bits_remaining: u8,
    pub silence: u8,
    pub out_level: u8,
    pub timer_acc: u32,
}
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct DmcControl0(pub u8);

impl DmcControl0 {
    #[inline]
    pub const fn frequency(self) -> u8 {
        self.0 & 0x0f
    }
    #[inline]
    pub const fn loop_sample(self) -> u8 {
        (self.0 >> 6) & 1
    }
    #[inline]
    pub const fn irq_enable(self) -> u8 {
        self.0 >> 7
    }
}

#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct DmcControl1(pub u8);

#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Noise {
    pub control0: NoiseControl0,
    pub control2: NoiseControl2,
    pub control3: NoiseControl3,
    pub lfsr: u16,
    pub length_counter: u8,
    pub envelope_restart: u8,
    pub envelope_divider: u8,
    pub envelope_volume: u8,
    pub lfsr_acc: u32,
}
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct NoiseControl0(pub u8);

impl NoiseControl0 {
    #[inline]
    pub const fn volume_envelope(self) -> u8 {
        self.0 & 0x0f
    }
    #[inline]
    pub const fn constant_volume(self) -> u8 {
        (self.0 >> 4) & 1
    }
    #[inline]
    pub const fn len_counter_halt(self) -> u8 {
        (self.0 >> 5) & 1
    }
}

#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct NoiseControl2(pub u8);

impl NoiseControl2 {
    #[inline]
    pub const fn noise_period(self) -> u8 {
        self.0 & 0x0f
    }
    #[inline]
    pub const fn loop_noise(self) -> u8 {
        self.0 >> 7
    }
}

#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct NoiseControl3(pub u8);

impl NoiseControl3 {
    #[inline]
    pub const fn len_counter_load(self) -> u8 {
        self.0 >> 3
    }
}

#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Triangle {
    pub control0: TriangleControl0,
    pub timer_low: u8,
    pub control3: TriangleControl3,
    pub length_counter: u8,
    pub linear_counter: u8,
    pub linear_restart: u8,
    pub cur_period: u16,
    pub phase_acc: u32,
}
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct TriangleControl0(pub u8);

impl TriangleControl0 {
    #[inline]
    pub const fn linear_counter_load(self) -> u8 {
        self.0 & 0x7f
    }
    #[inline]
    pub const fn len_counter_halt(self) -> u8 {
        self.0 >> 7
    }
}

#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct TriangleControl3(pub u8);

impl TriangleControl3 {
    #[inline]
    pub const fn timer_high(self) -> u8 {
        self.0 & 0x07
    }
    #[inline]
    pub const fn len_counter_load(self) -> u8 {
        self.0 >> 3
    }
}

#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Pulse {
    pub control0: PulseControl,
    pub control1: PulseSweepControl,
    pub timer_low: u8,
    pub control3: PulseControl3,
    pub length_counter: u8,
    pub sweep_reload: u8,
    pub envelope_restart: u8,
    pub cur_period: u16,
    pub sweep_divider: u8,
    pub envelope_divider: u8,
    pub envelope_volume: u8,
    pub phase_acc: u32,
}
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct PulseControl3(pub u8);

impl PulseControl3 {
    #[inline]
    pub const fn timer_high(self) -> u8 {
        self.0 & 0x07
    }
    #[inline]
    pub const fn len_counter_load(self) -> u8 {
        self.0 >> 3
    }
}

#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct PulseSweepControl(pub u8);

impl PulseSweepControl {
    #[inline]
    pub const fn shift(self) -> u8 {
        self.0 & 0x07
    }
    #[inline]
    pub const fn negate(self) -> u8 {
        (self.0 >> 3) & 1
    }
    #[inline]
    pub const fn period(self) -> u8 {
        (self.0 >> 4) & 0x07
    }
    #[inline]
    pub const fn enabled(self) -> u8 {
        self.0 >> 7
    }
}

#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct PulseControl(pub u8);

impl PulseControl {
    #[inline]
    pub const fn envelope_lowers(self) -> u8 {
        self.0 & 0x0f
    }
    #[inline]
    pub const fn constant_volume(self) -> u8 {
        (self.0 >> 4) & 1
    }
    #[inline]
    pub const fn len_counter_halt(self) -> u8 {
        (self.0 >> 5) & 1
    }
    #[inline]
    pub const fn duty(self) -> u8 {
        self.0 >> 6
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Timing {
    pub line_clocks: u16,
    pub line_split: u8,
    pub remainder_add: u8,
    pub remainder_mod: u8,
    pub vblank_lines: u8,
    pub apu_frame_divisor: u8,
    pub cpu_clock: u32,
    pub samples_per_frame: u16,
    pub frame_rate: u8,
}
impl Timing {
    pub(crate) const fn ntsc() -> Self {
        Self {
            line_clocks: 113,
            line_split: 85,
            remainder_add: 2,
            remainder_mod: 3,
            vblank_lines: 20,
            apu_frame_divisor: 66,
            cpu_clock: 1789773,
            samples_per_frame: 735,
            frame_rate: 60,
        }
    }
}
/// Raw, unclipped output for one pattern row and its four palette colors.
/// Full content keys make CHR bank/RAM and palette changes self-invalidating.
#[derive(Copy, Clone, Default)]
#[repr(C)]
struct BackgroundTileCacheEntry {
    pattern: u32,
    palette: u32,
    pixels: [u8; 8],
    opaque: [u8; 8],
}

#[repr(C)]
pub struct Ppu {
    pub control: crate::registers::PpuControl,
    pub mask: crate::registers::PpuMask,
    pub status: crate::registers::PpuStatus,
    pub scroll_latch: crate::registers::ScrollLatch,
    pub oam_addr: u8,
    pub buffer: u8,
    pub v: crate::registers::PpuAddress,
    pub t: crate::registers::PpuAddress,
    // Hot bank metadata also aligns following pixel/palette arrays for word copies.
    pub banks: PpuBankMap,
    pub ppu_vram: [[u8; 1024]; 4],
    pub oam: crate::registers::Oam,
    pub palette_indexes: [u8; 32],
    pub bg_opaque: [u8; 256],
    // Zeroed entries correctly represent all-zero pattern and palette data.
    background_tiles: [BackgroundTileCacheEntry; 64],
    background_palette_keys: [u32; 4],
    pub background_palette: [u32; 16],
    pub sprite_palette: [u32; 16],
}
impl Default for Ppu {
    fn default() -> Self {
        Self {
            control: Default::default(),
            mask: Default::default(),
            status: Default::default(),
            scroll_latch: Default::default(),
            oam_addr: 0,
            buffer: 0,
            v: Default::default(),
            t: Default::default(),
            banks: PpuBankMap::default(),
            ppu_vram: [[0; 1024]; 4],
            oam: Default::default(),
            palette_indexes: [0; 32],
            bg_opaque: [0; 256],
            background_tiles: [BackgroundTileCacheEntry::default(); 64],
            background_palette_keys: [0; 4],
            background_palette: [0; 16],
            sprite_palette: [0; 16],
        }
    }
}
#[repr(C)]
pub struct PpuBankMap {
    pub pattern: [PpuPatternBank; 8],
    pub nametable: [PpuNameBank; 4],
}
impl Default for PpuBankMap {
    fn default() -> Self {
        Self {
            pattern: [PpuPatternBank::Delegated; 8],
            nametable: [PpuNameBank::Vram(0); 4],
        }
    }
}
#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum PpuPatternBank {
    Delegated = 0,
}
#[derive(Copy, Clone)]
#[repr(u8)]
pub enum PpuNameBank {
    Vram(u8),
    ChrRom(u32),
    Mapper5Exram,
    Mapper5Fill,
}

#[cfg(test)]
mod ppu_bank_map_tests;

pub use crate::registers::{ControllerButtons, CpuStatus};
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Cpu {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub sp: u8,
    pub pc: u16,
    pub status: CpuStatus,
    pub opcode: u8,
    pub cycles: u16,
}

/// Interrupt lines shared by the CPU, PPU, APU and mapper.
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Interrupts {
    pub counter: u8,
    pub nmi: u8,
    pub nmi_delay: u8,
    pub pending: u8,
}

#[derive(Copy, Clone)]
#[repr(u8)]
pub enum PrgBank {
    Unmapped = 0,
    Rom(u32),
    Mapper31(u8),
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Joypad {
    pub offset1: u8,
    pub offset2: u8,
    pub mask: u8,
    pub exp_keyboard: u8,
    pub buttons: ControllerButtons,
}
impl Joypad {
    /// Read the live button state in the original modulo-eight serial order.
    #[inline(always)]
    pub fn read(&mut self, address: u16) -> u8 {
        match address {
            0x4016 => {
                let value = self.buttons.player1_serial_bit(self.offset1 & self.mask);
                self.offset1 = self.offset1.wrapping_add(1);
                value
            }
            0x4017 if self.exp_keyboard != 0 => 0x1e,
            0x4017 => {
                let value = self.buttons.player2_serial_bit(self.offset2 & self.mask);
                self.offset2 = self.offset2.wrapping_add(1);
                value
            }
            _ => 0,
        }
    }

    #[inline(always)]
    pub fn write(&mut self, data: u8) {
        // The only masks installed by execution are 0 (strobe) and 7 (serial).
        self.mask = if data & 1 != 0 { 0 } else { 7 };
        if data & 1 != 0 {
            self.offset1 = 0;
            self.offset2 = 0;
        }
        self.exp_keyboard = u8::from(data & 4 != 0);
    }
}
#[repr(C)]
pub struct RomInfo {
    pub prg_rom_size: u16,
    pub chr_rom_size: u16,
    pub prg_rom_offset: u32,
    pub chr_rom_offset: u32,
    pub mapper_number: u16,
    pub mirroring_type: u8,
    pub four_screen: u8,
    pub save_ram: u8,
    pub rom_crc: u32,
    pub vrc4d: u8,
    pub mirror_override: u8,
    pub mmc1_strict: u8,
    pub prg_ram: u8,
    pub sram_dirty: u8,
    pub sram_persist: u8,
    pub rom_path: [u8; 256],
}
impl Default for RomInfo {
    fn default() -> Self {
        Self {
            prg_rom_size: 0,
            chr_rom_size: 0,
            prg_rom_offset: 0,
            chr_rom_offset: 0,
            mapper_number: 0,
            mirroring_type: 0,
            four_screen: 0,
            save_ram: 0,
            rom_crc: 0,
            vrc4d: 0,
            mirror_override: 0,
            mmc1_strict: 0,
            prg_ram: 0,
            sram_dirty: 0,
            sram_persist: 0,
            rom_path: [0; 256],
        }
    }
}

#[derive(Copy, Clone, Default)]
// Sprite snapshots and enclosing line jobs cross cores as word-aligned copies.
#[repr(C, align(4))]
pub struct SpriteLine {
    pub sprite_numbers: u8,
    pub sprite: [SpriteLineEntry; 8],
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct SpriteLineEntry {
    pub sprite_id: u8,
    pub sprite_info: crate::registers::Sprite,
    pub bit0: u8,
    pub bit1: u8,
}
pub const NES_DRAW_SIZE: i32 = NES_WIDTH * NES_HEIGHT;
pub const NES_APU_SAMPLE_RATE: i32 = 44100_i32;
pub const NES_WIDTH: i32 = 256_i32;
pub const NES_HEIGHT: i32 = 240_i32;
pub const NES_OK: i32 = 0_i32;

pub(crate) fn nes_timing_set_pal(timing: &mut Timing) {
    timing.line_clocks = 106_u16;
    timing.line_split = 80_u8;
    timing.remainder_add = 9_u8;
    timing.remainder_mod = 16_u8;
    timing.vblank_lines = 70_u8;
    timing.frame_rate = 50_u8;
    timing.apu_frame_divisor = 78_u8;
    timing.cpu_clock = 1662607_u32;
    timing.samples_per_frame = 882;
}
pub(crate) fn nes_timing_set_ntsc(timing: &mut Timing) {
    *timing = Timing::ntsc();
}
impl<'a> Machine<'a> {
    /// Initializes a whole machine in `slot`, power-on state, NTSC timing and
    /// no cartridge attached. The value is too large for the firmware's stack
    /// (the mapper state alone is 32 KB), so each field is built from its
    /// `Default` straight into place instead of through a `Machine` temporary.
    #[inline(never)]
    pub(crate) fn init(slot: &mut MaybeUninit<Self>) -> &mut Self {
        let this = slot.as_mut_ptr();
        // SAFETY: `this` is valid, aligned and exclusively borrowed through
        // `slot`. `addr_of_mut!` projects without forming references to
        // uninitialized fields, and every field of `Machine` is written exactly
        // once below; `Machine` has no `Drop` to run on the overwritten bytes.
        unsafe {
            addr_of_mut!((*this).scanline).write(0);
            addr_of_mut!((*this).cpu).write(Cpu::default());
            addr_of_mut!((*this).irq).write(Interrupts::default());
            addr_of_mut!((*this).cpu_ram).write([0; 2048]);
            addr_of_mut!((*this).joypad).write(Joypad::default());
            addr_of_mut!((*this).ppu).write(Ppu::default());
            addr_of_mut!((*this).timing).write(Timing::ntsc());
            addr_of_mut!((*this).apu).write(Apu::default());
            addr_of_mut!((*this).nes_draw_data).write([0; 256]);
            addr_of_mut!((*this).cart).write(Cartridge::default());
            &mut *this
        }
    }

    /// A machine on the heap, for the tests.
    #[cfg(test)]
    pub(crate) fn boxed() -> Box<Machine<'static>> {
        let mut allocation = Box::<Machine<'static>>::new_uninit();
        Machine::init(&mut allocation);
        // SAFETY: `init` wrote every field.
        unsafe { allocation.assume_init() }
    }
}
pub(crate) fn nes_palette_generate_state(ppu: &mut Ppu) {
    let palette_indexes = ppu.palette_indexes;
    for (index, palette_index) in palette_indexes.into_iter().enumerate() {
        let color = u32::from(palette_index & 0x3f) * 0x0101_0101;
        if index < 16 {
            ppu.background_palette[index] = color;
        } else {
            ppu.sprite_palette[index - 16] = color;
        }
    }
    for palette_index in 1..8 {
        let index = 4 * palette_index;
        if index < 16 {
            ppu.background_palette[index] = ppu.background_palette[0];
        } else {
            ppu.sprite_palette[index - 16] = ppu.background_palette[0];
        }
    }
    // Palette writes already regenerate this cache. Build each content key
    // once here instead of loading/packing four colors for every tile row.
    let colors = &ppu.background_palette;
    for (group, key) in ppu.background_palette_keys.iter_mut().enumerate() {
        let base = group * 4;
        *key = u32::from_le_bytes([
            colors[base] as u8,
            colors[base + 1] as u8,
            colors[base + 2] as u8,
            colors[base + 3] as u8,
        ]);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_mapper_ppu_tile_fetch")
)]
fn nes_mapper_ppu_tile_fetch(ppu: &mut Ppu, bus: &mut PpuBus, tile: u8, address: u16) {
    if tile >= bus.cart.mapper.mapper_ppu_tile_min && tile <= bus.cart.mapper.mapper_ppu_tile_max {
        bus.mapper_ppu(ppu, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_capture_host_chr_row")
)]
fn nes_capture_host_chr_row(cart: &Cartridge, slot: u8, pattern: u8, row: u8) -> (u8, u8) {
    let host = cart.bus.host;
    let offset = cart.chr_offsets[usize::from(slot)] + u32::from(pattern & 0x3f) * 16;
    let bytes = host.chr_read_row(offset + u32::from(row));
    (bytes as u8, (bytes >> 8) as u8)
}

#[cfg(all(test, any(feature = "mapper-all", feature = "mapper9")))]
mod host_mmc2_render_tests;
#[inline]
fn nes_draw_background_pixel(
    background_palette: &[u32; 16],
    show_background_left: bool,
    bg_opaque: &mut [u8; 256],
    draw_data: &mut [u8; 256],
    x: u8,
    palette_index: u8,
) {
    let x = usize::from(x);
    let palette_index = usize::from(palette_index);
    if x < 8 && !show_background_left {
        bg_opaque[x] = 0;
        draw_data[x] = background_palette[0] as u8;
    } else {
        bg_opaque[x] = u8::from(palette_index & 0x3 != 0);
        draw_data[x] = background_palette[palette_index] as u8;
    };
}
/// One MMC5 extended-attribute background tile: its pattern row and
/// palette bits. Out of line so other cartridges' tile loops stay small.
#[cold]
#[inline(never)]
fn nes_extended_bg_tile(
    cart: &Cartridge,
    ex_4k_banks: u16,
    tile_y: u8,
    tile_x: u8,
    pattern_id: u8,
    dy: u8,
) -> ((u8, u8), u8) {
    #[cfg(feature = "mapper-all")]
    let ex_offset = usize::from(tile_y) * 32 + usize::from(tile_x);
    #[cfg(feature = "mapper-all")]
    let ex_byte = match &cart.mapper.state {
        crate::mapper_state::MapperState::Mapper5(state) => state.exram[ex_offset],
        _ => 0,
    };
    #[cfg(not(feature = "mapper-all"))]
    let ex_byte = {
        let _ = (tile_y, tile_x);
        0
    };
    let ex_bank =
        (u16::from(ex_byte & 0x3f) | (u16::from(cart.mapper.mapper_chr_hi) << 6)) % ex_4k_banks;
    let row = nes_extended_bg_row(cart, ex_bank, pattern_id, dy);
    (row, ((ex_byte >> 6) & 0x3) << 2)
}
#[inline]
fn nes_extended_bg_row(
    cart: &Cartridge,
    ex_bank: u16,
    pattern_id: u8,
    fine_y: u8,
) -> (u8, u8) {
    let address = u32::from(ex_bank)
        .wrapping_mul(4096_u32)
        .wrapping_add(u32::from(pattern_id) << 4)
        .wrapping_add(u32::from(fine_y));
    let bytes = cart
        .bus
        .host
        .chr_read_row(cart.bus.chr_base.wrapping_add(address));
    (bytes as u8, (bytes >> 8) as u8)
}
// Each nibble becomes four byte masks, MSB pixel first. Keep hot lookup data
// with the copied NES code rather than paying XIP reads for every tile.
static TILE_MASKS: [u32; 16] = [
    0x0000_0000,
    0xff00_0000,
    0x00ff_0000,
    0xffff_0000,
    0x0000_ff00,
    0xff00_ff00,
    0x00ff_ff00,
    0xffff_ff00,
    0x0000_00ff,
    0xff00_00ff,
    0x00ff_00ff,
    0xffff_00ff,
    0x0000_ffff,
    0xff00_ffff,
    0x00ff_ffff,
    0xffff_ffff,
];

#[inline(always)]
/// `x <= 248` and `palette` is one of 0, 4, 8, 12. Callers emit only
/// complete eight-pixel tiles; partial first/last tiles use the pixel path.
fn nes_draw_background_tile(
    background_palette: &[u32; 16],
    show_background_left: bool,
    bg_opaque: &mut [u8; 256],
    out: &mut [u8; 256],
    x: u8,
    TileRow { lo, hi, palette }: TileRow,
) {
    let x = usize::from(x);
    let palette = usize::from(palette);
    let backdrop = background_palette[0] as u8;
    let colors = &background_palette[palette..palette + 4];
    let bg_opaque = &mut bg_opaque[x..x + 8];
    let out = &mut out[x..x + 8];
    decode_tile(colors, lo, hi, bg_opaque, out);
    if x < 8 && !show_background_left {
        bg_opaque[..8 - x].fill(0);
        out[..8 - x].fill(backdrop);
    }
}

#[inline(always)]
fn decode_tile(colors: &[u32], lo: u8, hi: u8, bg_opaque: &mut [u8], out: &mut [u8]) {
    let color0 = colors[0];
    let color2 = colors[2];
    let delta01 = color0 ^ colors[1];
    let delta23 = color2 ^ colors[3];
    for half in 0..2 {
        let shift = 4 - half * 4;
        let low_mask = TILE_MASKS[usize::from((lo >> shift) & 15)];
        let high_mask = TILE_MASKS[usize::from((hi >> shift) & 15)];
        // Select color 0/1 and 2/3 using low plane, then select between
        // those pairs with high plane. Each byte holds one complete pixel.
        let lower = color0 ^ (delta01 & low_mask);
        let upper = color2 ^ (delta23 & low_mask);
        let pixels = lower ^ ((lower ^ upper) & high_mask);
        let opaque = (low_mask | high_mask) & 0x0101_0101;
        let start = half * 4;
        out[start..start + 4].copy_from_slice(&pixels.to_le_bytes());
        bg_opaque[start..start + 4].copy_from_slice(&opaque.to_le_bytes());
    }
}

/// Same bounds contract as nes_draw_background_tile. palette_key packs the
/// current selected palette's four indices, refreshed by nes_palette_generate_state.
/// Mapper fetches already happened; a hit skips only pixel expansion.
#[inline(always)]
fn nes_draw_background_tile_cached(
    cache: &mut [BackgroundTileCacheEntry; 64],
    background_palette: &[u32; 16],
    show_background_left: bool,
    (bg_opaque, out): (&mut [u8; 256], &mut [u8; 256]),
    x: u8,
    tile: TileRow,
    palette_key: u32,
) {
    let TileRow { lo, hi, palette } = tile;
    let pattern = u32::from(lo) | (u32::from(hi) << 8);
    // Mix all pattern bits before choosing a slot; high-plane high bits must
    // not collide systematically with blank rows. Palette group spreads rows
    // shared by different palettes without changing their full content key.
    let hash_key = pattern | (u32::from(palette) << 14);
    let slot = (hash_key.wrapping_mul(0x9e37_79b1) >> 26) as usize;
    let entry = &mut cache[slot];
    if entry.pattern != pattern || entry.palette != palette_key {
        let base = usize::from(palette);
        decode_tile(&background_palette[base..base + 4], lo, hi, &mut entry.opaque, &mut entry.pixels);
        entry.pattern = pattern;
        entry.palette = palette_key;
    }
    // Clip only the output. The cache always holds the complete tile.
    let pixels = &mut out[usize::from(x)..usize::from(x) + 8];
    let opaque = &mut bg_opaque[usize::from(x)..usize::from(x) + 8];
    pixels.copy_from_slice(&entry.pixels);
    opaque.copy_from_slice(&entry.opaque);
    if x < 8 && !show_background_left {
        opaque[..usize::from(8 - x)].fill(0);
        pixels[..usize::from(8 - x)].fill(background_palette[0] as u8);
    }
}

#[cfg(test)]
mod background_tile_tests;

#[cfg(test)]
mod initialization_tests;

#[inline(always)]
fn nes_render_background_line(
    ppu: &mut Ppu,
    bus: &mut PpuBus,
    scanline: u16,
    draw_data: &mut [u8; 256],
) {
    nes_background_line::<false>(ppu, bus, scanline, draw_data, core::ptr::null_mut());
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_background_line")
)]
fn nes_background_line<const CAPTURE: bool>(
    ppu: &mut Ppu,
    bus: &mut PpuBus,
    _scanline: u16,
    draw_data: &mut [u8; 256],
    job: *mut LineJob,
) {
    unsafe {
        let mut captured = 0_usize;
        if CAPTURE {
            (*job).fine_x = ppu.scroll_latch.fine_x();
        }
        let mut p: u8 = 0_u8;
        let mut m = 7 - ppu.scroll_latch.fine_x();
        let dx = ppu.v.coarse_x();
        let dy = ppu.v.fine_y();
        let tile_y = ppu.v.coarse_y();
        let mut nametable_id = ppu.v.nametable();
        let bg_base = if ppu.control.background_pattern_high() {
            4_u8
        } else {
            0_u8
        };
        let tile_y_offset = usize::from(tile_y) * 32;
        let attr_y_offset = 960 + usize::from(tile_y >> 2) * 8;
        let attr_y_shift = (tile_y & 2) << 1;
        #[cfg(feature = "mapper-all")]
        let exram_enabled = matches!(&bus.cart.mapper.state, crate::mapper_state::MapperState::Mapper5(state) if state.exram_mode == 1);
        #[cfg(not(feature = "mapper-all"))]
        let exram_enabled = false;
        let ex_4k_banks = if exram_enabled && bus.cart.rom.chr_rom_size != 0 {
            bus.cart.rom.chr_rom_size.wrapping_mul(2)
        } else {
            0_u16
        };
        let show_background_left = ppu.mask.show_background_left();
        let mut tile_x: u8 = dx;
        while tile_x < 32 {
            let name_offset = usize::from(tile_x) + tile_y_offset;
            let pattern_id = crate::nes_ppu::name_bank_read(
                ppu,
                bus.cart,
                usize::from(nametable_id),
                name_offset,
            );
            let pattern_row;
            let high_bit: u8;
            if ex_4k_banks != 0 {
                (pattern_row, high_bit) =
                    nes_extended_bg_tile(bus.cart, ex_4k_banks, tile_y, tile_x, pattern_id, dy);
            } else {
                let pattern_address = u16::from(bg_base)
                    .wrapping_mul(0x400)
                    .wrapping_add(u16::from(pattern_id).wrapping_mul(16))
                    .wrapping_add(u16::from(dy));
                let slot = bg_base.wrapping_add(pattern_id >> 6);
                pattern_row = nes_capture_host_chr_row(bus.cart, slot, pattern_id, dy);
                let attribute = crate::nes_ppu::name_bank_read(
                    ppu,
                    bus.cart,
                    usize::from(nametable_id),
                    attr_y_offset + usize::from(tile_x >> 2),
                );
                nes_mapper_ppu_tile_fetch(ppu, bus, pattern_id, pattern_address.wrapping_add(8));
                high_bit = ((attribute >> (attr_y_shift | (tile_x & 2))) & 3) << 2;
            }
            let (bit0, bit1) = pattern_row;
            if CAPTURE {
                // Coarse X is 0..31: both nametable loops fetch exactly 33 rows.
                (*job).background[captured] = TileRow {
                    lo: bit0,
                    hi: bit1,
                    palette: high_bit,
                };
                captured += 1;
            } else if m == 7 {
                let background_palette = &ppu.background_palette;
                // SAFETY: full tiles end before the final partial tile (p <= 248).
                // Attribute decoding limits high_bit to 0, 4, 8 or 12.
                nes_draw_background_tile_cached(
                    &mut ppu.background_tiles,
                    background_palette,
                    show_background_left,
                    (&mut ppu.bg_opaque, draw_data),
                    p,
                    TileRow { lo: bit0, hi: bit1, palette: high_bit },
                    ppu.background_palette_keys[usize::from(high_bit >> 2) & 3],
                );
                p = p.wrapping_add(8);
            } else {
                loop {
                    let low_bit = ((bit0 >> m) & 1) | (((bit1 >> m) & 1) << 1);
                    let background_palette = &ppu.background_palette;
                        nes_draw_background_pixel(
                        background_palette,
                        show_background_left,
                        &mut ppu.bg_opaque,
                        draw_data,
                        p,
                        high_bit | low_bit,
                    );
                    p = p.wrapping_add(1);
                    if m == 0 {
                        break;
                    }
                    m -= 1;
                }
            }
            m = 7;
            tile_x = tile_x.wrapping_add(1);
        }
        nametable_id ^= 1;
        let mut tile_x_0: u8 = 0_u8;
        while tile_x_0 <= dx {
            let name_offset_0 = usize::from(tile_x_0) + tile_y_offset;
            let pattern_id_0 = crate::nes_ppu::name_bank_read(
                ppu,
                bus.cart,
                usize::from(nametable_id),
                name_offset_0,
            );
            let pattern_row_0;
            let high_bit_0: u8;
            if ex_4k_banks != 0 {
                (pattern_row_0, high_bit_0) =
                    nes_extended_bg_tile(bus.cart, ex_4k_banks, tile_y, tile_x_0, pattern_id_0, dy);
            } else {
                let pattern_address_0 = u16::from(bg_base)
                    .wrapping_mul(0x400)
                    .wrapping_add(u16::from(pattern_id_0).wrapping_mul(16))
                    .wrapping_add(u16::from(dy));
                let slot_0 = bg_base.wrapping_add(pattern_id_0 >> 6);
                pattern_row_0 = nes_capture_host_chr_row(bus.cart, slot_0, pattern_id_0, dy);
                let attribute_0 = crate::nes_ppu::name_bank_read(
                    ppu,
                    bus.cart,
                    usize::from(nametable_id),
                    attr_y_offset + usize::from(tile_x_0 >> 2),
                );
                nes_mapper_ppu_tile_fetch(
                    ppu,
                    bus,
                    pattern_id_0,
                    pattern_address_0.wrapping_add(8),
                );
                high_bit_0 = ((attribute_0 >> (attr_y_shift | (tile_x_0 & 2))) & 3) << 2;
            }
            let (bit0_0, bit1_0) = pattern_row_0;
            if CAPTURE {
                (*job).background[captured] = TileRow {
                    lo: bit0_0,
                    hi: bit1_0,
                    palette: high_bit_0,
                };
                captured += 1;
            }
            let mut skew: u8 = 0_u8;
            if tile_x_0 == dx {
                if ppu.scroll_latch.fine_x() == 0 {
                    break;
                }
                skew = 8 - ppu.scroll_latch.fine_x();
            }
            if CAPTURE {
                // Pixel generation is deferred; keep the fetch and latch sequence.
            } else if m == 7 && skew == 0 {
                let background_palette = &ppu.background_palette;
                // SAFETY: skew == 0 selects a complete tile before the final
                // partial tile; p <= 248 and high_bit_0 is a two-bit palette << 2.
                nes_draw_background_tile_cached(
                    &mut ppu.background_tiles,
                    background_palette,
                    show_background_left,
                    (&mut ppu.bg_opaque, draw_data),
                    p,
                    TileRow { lo: bit0_0, hi: bit1_0, palette: high_bit_0 },
                    ppu.background_palette_keys[usize::from(high_bit_0 >> 2) & 3],
                );
                p = p.wrapping_add(8);
            } else {
                loop {
                    let low_bit_0 = ((bit0_0 >> m) & 1) | (((bit1_0 >> m) & 1) << 1);
                    let background_palette = &ppu.background_palette;
                        nes_draw_background_pixel(
                        background_palette,
                        show_background_left,
                        &mut ppu.bg_opaque,
                        draw_data,
                        p,
                        high_bit_0 | low_bit_0,
                    );
                    p = p.wrapping_add(1);
                    if m == skew {
                        break;
                    }
                    m -= 1;
                }
            }
            m = 7;
            tile_x_0 = tile_x_0.wrapping_add(1);
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_prepare_sprite_line")
)]
fn nes_prepare_sprite_line(
    ppu: &mut Ppu,
    bus: &mut PpuBus,
    scanline: u16,
    sprite_line: &mut SpriteLine,
) {
    let sprite_size = if ppu.control.large_sprites() {
        16_u8
    } else {
        8_u8
    };
    sprite_line.sprite_numbers = 0;
    let mut i: u8 = 0_u8;
    while i < 64 {
        let sprite_info = ppu.oam.sprite(i);
        if sprite_info.y < 0xef {
            let sprite_y = sprite_info.y + 1;
            let sprite_top = u16::from(sprite_y);
            let sprite_bottom = sprite_top + u16::from(sprite_size);
            if scanline >= sprite_top && scanline < sprite_bottom {
                if sprite_line.sprite_numbers == 8 {
                    ppu.status
                        .set(crate::registers::PpuStatus::SPRITE_OVERFLOW, true);
                    break;
                } else {
                    let large_sprites = ppu.control.large_sprites();
                    let spr_base = if large_sprites {
                        if sprite_info.tile.pattern_8x16() {
                            4_u8
                        } else {
                            0_u8
                        }
                    } else if ppu.control.sprite_pattern_high() {
                        4_u8
                    } else {
                        0_u8
                    };
                    let spr_tile = if large_sprites {
                        sprite_info.tile.tile_index_8x16() << 1
                    } else {
                        sprite_info.tile.bits()
                    };
                    let mut spr_pattern = spr_tile;
                    let mut dy = (scanline - sprite_top) as u8;
                    if large_sprites {
                        if sprite_info.attributes.flip_vertical() {
                            if dy < 8 {
                                spr_pattern = spr_pattern.wrapping_add(1);
                                dy = sprite_size - dy - 1 - 8;
                            } else {
                                dy = sprite_size - dy - 1;
                            }
                        } else if dy > 7 {
                            spr_pattern = spr_pattern.wrapping_add(1);
                            dy -= 8;
                        }
                    } else if sprite_info.attributes.flip_vertical() {
                        dy = sprite_size - dy - 1;
                    }
                    let pattern_address = u16::from(spr_base)
                        .wrapping_mul(0x400)
                        .wrapping_add(u16::from(spr_pattern).wrapping_mul(16))
                        .wrapping_add(u16::from(dy));
                    let sprite_slot = spr_base.wrapping_add(spr_pattern >> 6);
                    let (sprite_bit0, sprite_bit1) =
                        nes_capture_host_chr_row(bus.cart, sprite_slot, spr_pattern, dy);
                    let index = usize::from(sprite_line.sprite_numbers);
                    let entry = &mut sprite_line.sprite[index];
                    entry.sprite_id = i;
                    entry.sprite_info = sprite_info;
                    entry.bit0 = sprite_bit0;
                    entry.bit1 = sprite_bit1;
                    sprite_line.sprite_numbers = sprite_line.sprite_numbers.wrapping_add(1);
                    nes_mapper_ppu_tile_fetch(
                        ppu,
                        bus,
                        spr_pattern,
                        pattern_address.wrapping_add(8),
                    );
                }
            }
        }
        i = i.wrapping_add(1);
    }
}
fn nes_render_sprite_line(
    sprite_line: &SpriteLine,
    sprite_palette: &[u32; 16],
    bg_opaque: &[u8; 256],
    mask: crate::registers::PpuMask,
    status: &mut crate::registers::PpuStatus,
    draw_data: &mut [u8; 256],
) {
    let show_sprites_left = mask.show_sprites_left();
    let show_background_left = mask.show_background_left();
    let show_background = mask.show_background();
    // Lowest-numbered opaque sprite pixel owns each x, even when it is behind
    // the background: then the background shows and hides any higher-numbered
    // sprite there too. Games use this to mask items (SMB3 piranha plants,
    // items rising out of blocks).
    let mut claimed = [0_u64; 4];
    for entry in sprite_line
        .sprite
        .iter()
        .take(usize::from(sprite_line.sprite_numbers))
        .copied()
    {
        let sprite_id = entry.sprite_id;
        let sprite_info = entry.sprite_info;
        let sprite_bit0 = entry.bit0;
        let sprite_bit1 = entry.bit1;
        let sprite_data = sprite_bit0 | sprite_bit1;
        if sprite_data != 0 {
            let mut x = sprite_info.x;
            let palette_base = sprite_info.attributes.palette() << 2;
            let flip_horizontal = sprite_info.attributes.flip_horizontal();
            for offset in 0..8_u8 {
                let bit = if flip_horizontal { offset } else { 7 - offset };
                let low = ((sprite_bit0 >> bit) & 1) | (((sprite_bit1 >> bit) & 1) << 1);
                let word = usize::from(x >> 6);
                let owner = 1_u64 << (x & 63);
                if low != 0 && (x >= 8 || show_sprites_left) && claimed[word] & owner == 0 {
                    claimed[word] |= owner;
                    let palette_index = usize::from(palette_base | low);
                    if !sprite_info.attributes.behind_background() || bg_opaque[usize::from(x)] == 0
                    {
                        draw_data[usize::from(x)] = sprite_palette[palette_index] as u8;
                    }
                }
                if x == u8::MAX {
                    break;
                }
                x = x.wrapping_add(1);
            }

            if sprite_id == 0
                && show_background
                && !status.contains(crate::registers::PpuStatus::SPRITE_ZERO_HIT)
            {
                let mut x = sprite_info.x;
                for offset in 0..8_u8 {
                    if x == u8::MAX {
                        break;
                    }
                    let bit = if flip_horizontal { offset } else { 7 - offset };
                    let background_pixel_visible =
                        x >= 8 || (show_background_left && show_sprites_left);
                    if sprite_data & (1 << bit) != 0
                        && background_pixel_visible
                        && bg_opaque[usize::from(x)] != 0
                    {
                        status.set(crate::registers::PpuStatus::SPRITE_ZERO_HIT, true);
                        break;
                    }
                    x = x.wrapping_add(1);
                }
            }
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.begin_frame")
)]
fn begin_frame(nes: &mut Machine) {
    nes_palette_generate_state(&mut nes.ppu);
    nes.step_apu();
    nes.ppu
        .status
        .set(crate::registers::PpuStatus::SPRITE_ZERO_HIT, false);
    nes.ppu
        .status
        .set(crate::registers::PpuStatus::SPRITE_OVERFLOW, false);
    nes.scanline = 0_u16;
}

/// Generate pixels from copied input only. Safe to run on a second core;
/// no emulated state, mapper callback or cartridge access occurs here.
pub fn render_line_job(job: &LineJob, out: &mut [u8; 256]) {
    let mask = crate::registers::PpuMask::from_bits(job.mask);
    let mut palette = [0_u32; 32];
    for (color, &index) in palette.iter_mut().zip(job.palette_indexes.iter()) {
        *color = u32::from(index & 63) * 0x0101_0101;
    }
    for group in 1..8 {
        palette[group * 4] = palette[0];
    }
    // SAFETY: these are the two exact halves of the 32-word palette.
    let (background_palette, sprite_palette) = palette.split_at(16);
    let background_palette: &[u32; 16] = background_palette.try_into().unwrap();
    let sprite_palette: &[u32; 16] = sprite_palette.try_into().unwrap();
    let mut opaque = [0_u8; 256];
    if mask.show_background() {
        let fine_x = usize::from(job.fine_x & 7);
        let mut x = 0_usize;
        while x < 256 {
            let source = x + fine_x;
            let tile = job.background[source >> 3];
            if source & 7 == 0 && x <= 248 {
                nes_draw_background_tile(
                    background_palette,
                    mask.show_background_left(),
                    &mut opaque,
                    out,
                    x as u8,
                    TileRow { lo: tile.lo, hi: tile.hi, palette: tile.palette & 12 },
                );
                x += 8;
            } else {
                let bit = 7 - (source & 7);
                let value = ((tile.lo >> bit) & 1) | (((tile.hi >> bit) & 1) << 1);
                nes_draw_background_pixel(
                    background_palette,
                    mask.show_background_left(),
                    &mut opaque,
                    out,
                    x as u8,
                    (tile.palette & 12) | value,
                );
                x += 1;
            }
        }
    } else {
        out.fill(background_palette[0] as u8);
    }
    if mask.show_sprites() {
        // Zero-hit was already applied to the live CPU-visible status. The
        // worker renders colors using a local status with that work disabled.
        let mut status =
            crate::registers::PpuStatus::from_bits(crate::registers::PpuStatus::SPRITE_ZERO_HIT);
        nes_render_sprite_line(
            &job.sprites,
            sprite_palette,
            &opaque,
            mask,
            &mut status,
            out,
        );
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.line_job_zero_hit")
)]
fn line_job_zero_hit(job: &LineJob, status: &mut crate::registers::PpuStatus) {
    let mask = crate::registers::PpuMask::from_bits(job.mask);
    if !mask.show_background()
        || !mask.show_sprites()
        || status.contains(crate::registers::PpuStatus::SPRITE_ZERO_HIT)
    {
        return;
    }
    for entry in job
        .sprites
        .sprite
        .iter()
        .take(usize::from(job.sprites.sprite_numbers))
    {
        if entry.sprite_id != 0 {
            continue;
        }
        let data = entry.bit0 | entry.bit1;
        let mut x = entry.sprite_info.x;
        for offset in 0..8_u8 {
            if x == 255 {
                break;
            }
            let bit = if entry.sprite_info.attributes.flip_horizontal() {
                offset
            } else {
                7 - offset
            };
            if data & (1 << bit) != 0
                && (x >= 8 || (mask.show_background_left() && mask.show_sprites_left()))
            {
                let source = usize::from(x) + usize::from(job.fine_x & 7);
                let tile = job.background[source >> 3];
                if (tile.lo | tile.hi) & (1 << (7 - (source & 7))) != 0 {
                    status.set(crate::registers::PpuStatus::SPRITE_ZERO_HIT, true);
                    return;
                }
            }
            x = x.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod line_job_tests;

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.step_visible_line")
)]
fn step_visible_line(nes: &mut Machine, mut dot_remainder: u8) -> u8 {
    unsafe {
        // Every indexed path fills whole row. Accepted jobs need no prior pixels.
        let mut draw_target = [0_u8; 256];
        let mut scanline_ticks: u16 = nes.timing.line_clocks;
        let mut sprite_line: SpriteLine = SpriteLine {
            sprite_numbers: 0_u8,
            sprite: [SpriteLineEntry {
                sprite_id: 0,
                sprite_info: crate::registers::Sprite::default(),
                bit0: 0,
                bit1: 0,
            }; 8],
        };
        let line_mask = nes.ppu.mask.bits();
        let use_line_job = nes.cart.bus.host.supports_line_jobs();
        // The job is built where the host will read it (its queue slot), or
        // here for lines the host builds no slot for.
        let slot = if use_line_job {
            nes.cart.bus.host.line_job_slot(nes.scanline)
        } else {
            None
        };
        let mut local_job;
        let job: *mut LineJob = match slot {
            Some(slot) => slot.as_ptr(),
            None => {
                local_job = LineJob::default();
                &raw mut local_job
            }
        };
        dot_remainder = dot_remainder.wrapping_add(nes.timing.remainder_add);
        if dot_remainder >= nes.timing.remainder_mod {
            dot_remainder = dot_remainder.wrapping_sub(nes.timing.remainder_mod);
            scanline_ticks = scanline_ticks.wrapping_add(1);
        }
        if nes.ppu.mask.show_sprites() {
            let sprites = if use_line_job {
                &mut (*job).sprites
            } else {
                &mut sprite_line
            };
            let scanline = nes.scanline;
            let (ppu, mut bus) = nes.ppu_bus();
            nes_prepare_sprite_line(ppu, &mut bus, scanline, sprites);
        }
        if nes.ppu.mask.show_background() {
            #[cfg(feature = "mapper-all")]
            nes.mapper_render_screen(1_u8);
            if use_line_job {
                let scanline = nes.scanline;
                let (ppu, mut bus) = nes.ppu_bus();
                nes_background_line::<true>(ppu, &mut bus, scanline, &mut draw_target, job);
            } else {
                let scanline = nes.scanline;
                let (ppu, mut bus) = nes.ppu_bus();
                nes_render_background_line(ppu, &mut bus, scanline, &mut draw_target);
            }
        } else if !use_line_job {
            draw_target.fill(nes.ppu.background_palette[0_usize] as u8);
            nes.ppu.bg_opaque.fill(0);
        }
        if nes.ppu.mask.show_sprites() {
            #[cfg(feature = "mapper-all")]
            nes.mapper_render_screen(0_u8);
            if !use_line_job {
                let ppu = &mut nes.ppu;
                nes_render_sprite_line(
                    &sprite_line,
                    &ppu.sprite_palette,
                    &ppu.bg_opaque,
                    ppu.mask,
                    &mut ppu.status,
                    &mut draw_target,
                );
            }
        }
        let deferred = if use_line_job {
            let host = nes.cart.bus.host;
            let job = &mut *job;
            job.mask = line_mask;
            job.palette_indexes = nes.ppu.palette_indexes;
            if !nes.ppu.mask.show_sprites() {
                job.sprites.sprite_numbers = 0;
            }
            line_job_zero_hit(job, &mut nes.ppu.status);
            let scanline = nes.scanline;
            let accepted = if slot.is_some() {
                host.commit_line_job(scanline);
                true
            } else {
                host.draw_line_job(scanline, job)
            };
            if !accepted {
                render_line_job(job, &mut draw_target);
            }
            accepted
        } else {
            false
        };
        if !deferred {
            let scanline = nes.scanline;
            let host = nes.cart.bus.host;
            host.draw_line(scanline, &draw_target, line_mask);
            nes.nes_draw_data = draw_target;
        }
        nes.run_cpu(u16::from(nes.timing.line_split));
        if nes.ppu.mask.show_background() || nes.ppu.mask.show_sprites() {
            nes.ppu.oam_addr = 0_u8;
            if nes.ppu.v.fine_y() < 7 {
                nes.ppu.v.set_fine_y(nes.ppu.v.fine_y() + 1);
            } else {
                nes.ppu.v.set_fine_y(0);
                let mut y = nes.ppu.v.coarse_y();
                if y == 29 {
                    y = 0_u8;
                    nes.ppu.v = crate::registers::PpuAddress::from_bits(nes.ppu.v.bits() ^ 0x800);
                } else if y == 31 {
                    y = 0_u8;
                } else {
                    y = y.wrapping_add(1);
                }
                nes.ppu.v.set_coarse_y(y);
            }
            nes.ppu.v = crate::registers::PpuAddress::from_bits(
                (nes.ppu.v.bits() & 0xfbe0) | (nes.ppu.t.bits() & 0x41f),
            );
        }
        nes.mapper_hsync();
        nes.run_cpu(scanline_ticks.wrapping_sub(u16::from(nes.timing.line_split)));
        if nes.scanline % u16::from(nes.timing.apu_frame_divisor)
            == u16::from(nes.timing.apu_frame_divisor.wrapping_sub(1))
        {
            nes.step_apu();
        }
        nes.scanline = nes.scanline.wrapping_add(1);
        dot_remainder
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.finish_frame")
)]
fn finish_frame(nes: &mut Machine, mut dot_remainder: u8) -> u8 {
    let mut scanline_ticks_0: u16 = nes.timing.line_clocks;
    dot_remainder = dot_remainder.wrapping_add(nes.timing.remainder_add);
    if dot_remainder >= nes.timing.remainder_mod {
        dot_remainder = dot_remainder.wrapping_sub(nes.timing.remainder_mod);
        scanline_ticks_0 = scanline_ticks_0.wrapping_add(1);
    }
    nes.run_cpu(scanline_ticks_0);
    nes.ppu
        .status
        .set(crate::registers::PpuStatus::VBLANK, true);
    #[cfg(feature = "mapper-all")]
    nes.mapper_vsync();
    if nes.ppu.control.nmi_enabled() {
        nes.irq.nmi = 1_u8;
    }
    let mut i: u8 = 0_u8;
    while i < nes.timing.vblank_lines {
        let mut scanline_ticks_1: u16 = nes.timing.line_clocks;
        dot_remainder = dot_remainder.wrapping_add(nes.timing.remainder_add);
        if dot_remainder >= nes.timing.remainder_mod {
            dot_remainder = dot_remainder.wrapping_sub(nes.timing.remainder_mod);
            scanline_ticks_1 = scanline_ticks_1.wrapping_add(1);
        }
        nes.run_cpu(scanline_ticks_1);
        i = i.wrapping_add(1);
    }
    nes.ppu.status = crate::registers::PpuStatus::from_bits(0_u8);
    let mut scanline_ticks_2: u16 = nes.timing.line_clocks;
    dot_remainder = dot_remainder.wrapping_add(nes.timing.remainder_add);
    if dot_remainder >= nes.timing.remainder_mod {
        dot_remainder = dot_remainder.wrapping_sub(nes.timing.remainder_mod);
        scanline_ticks_2 = scanline_ticks_2.wrapping_add(1);
    }
    if nes.cart.rom.mapper_number == 4 {
        // MMC3 approximation includes pre-render A12 rise at scanline split.
        nes.run_cpu(u16::from(nes.timing.line_split));
        nes.mapper_hsync();
        nes.run_cpu(scanline_ticks_2.wrapping_sub(u16::from(nes.timing.line_split)));
    } else {
        nes.run_cpu(scanline_ticks_2);
    }
    if nes.ppu.mask.show_background() || nes.ppu.mask.show_sprites() {
        nes.ppu.v = crate::registers::PpuAddress::from_bits(nes.ppu.t.bits());
    }
    let host = nes.cart.bus.host;
    host.frame();
    dot_remainder
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct FrameStepper {
    pub(crate) dot_remainder: u8,
    pub(crate) in_frame: bool,
}

impl FrameStepper {
    pub(crate) const fn new(dot_remainder: u8) -> Self {
        Self {
            dot_remainder,
            in_frame: false,
        }
    }
}

#[cfg(test)]
mod sprite_line_tests;

#[inline(never)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.step_scanline")
)]
pub(crate) fn step_scanline(nes: &mut Machine, stepper: &mut FrameStepper) -> bool {
    if !stepper.in_frame {
        begin_frame(nes);
        stepper.in_frame = true;
    }
    stepper.dot_remainder = step_visible_line(nes, stepper.dot_remainder);
    if i32::from(nes.scanline) == NES_HEIGHT {
        stepper.dot_remainder = finish_frame(nes, stepper.dot_remainder);
        stepper.in_frame = false;
        true
    } else {
        false
    }
}

#[cfg(test)]
pub(crate) fn run_frame(nes: &mut Machine, dot_remainder: u8) -> u8 {
    let mut stepper = FrameStepper::new(dot_remainder);
    while !step_scanline(nes, &mut stepper) {}
    stepper.dot_remainder
}
