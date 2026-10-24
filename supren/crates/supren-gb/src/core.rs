/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */


// C2Rust output from Walnut-CGB; see retained upstream MIT license files.
use crate::apu::{minigb_apu_audio_read, minigb_apu_audio_write};

/// Audio register access through the APU owned by this core.



/// Cartridge memory-bank controller. `RomOnly` is the zero value, which
/// [`Gb::init_in_place`] relies on.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Mbc {
    #[default]
    RomOnly,
    Mbc1,
    Mbc2,
    Mbc3,
    Mbc5,
}

/// One IO register byte at `0xFF00..=0xFFFF` (HRAM/IO window).
///
/// `#[repr(transparent)]` keeps the array layout identical to `[u8; 256]`.
/// Bitwise operators act on the raw byte, so register masks read the same as
/// the hardware documentation.
impl<H: Host> Gb<H> {
    /// Reads `IO_JOYP`.
    #[inline]
    pub fn joyp(&self) -> u8 {
        self.hram_io[IO_JOYP].0
    }

    /// Writes `IO_JOYP`.
    #[inline]
    pub fn set_joyp(&mut self, value: u8) {
        self.hram_io[IO_JOYP] = IoReg(value);
    }

    /// Reads `IO_SB`.
    #[inline]
    pub fn sb(&self) -> u8 {
        self.hram_io[IO_SB].0
    }

    /// Writes `IO_SB`.
    #[inline]
    pub fn set_sb(&mut self, value: u8) {
        self.hram_io[IO_SB] = IoReg(value);
    }

    /// Reads `IO_SC`.
    #[inline]
    pub fn sc(&self) -> u8 {
        self.hram_io[IO_SC].0
    }

    /// Writes `IO_SC`.
    #[inline]
    pub fn set_sc(&mut self, value: u8) {
        self.hram_io[IO_SC] = IoReg(value);
    }

    /// Reads `IO_DIV`.
    #[inline]
    pub fn div(&self) -> u8 {
        self.hram_io[IO_DIV].0
    }

    /// Writes `IO_DIV`.
    #[inline]
    pub fn set_div(&mut self, value: u8) {
        self.hram_io[IO_DIV] = IoReg(value);
    }

    /// Reads `IO_TIMA`.
    #[inline]
    pub fn tima(&self) -> u8 {
        self.hram_io[IO_TIMA].0
    }

    /// Writes `IO_TIMA`.
    #[inline]
    pub fn set_tima(&mut self, value: u8) {
        self.hram_io[IO_TIMA] = IoReg(value);
    }

    /// Reads `IO_TMA`.
    #[inline]
    pub fn tma(&self) -> u8 {
        self.hram_io[IO_TMA].0
    }

    /// Writes `IO_TMA`.
    #[inline]
    pub fn set_tma(&mut self, value: u8) {
        self.hram_io[IO_TMA] = IoReg(value);
    }

    /// Reads `IO_TAC`.
    #[inline]
    pub fn tac(&self) -> u8 {
        self.hram_io[IO_TAC].0
    }

    /// Writes `IO_TAC`.
    #[inline]
    pub fn set_tac(&mut self, value: u8) {
        self.hram_io[IO_TAC] = IoReg(value);
    }

    /// Reads `IO_IF`.
    #[inline]
    pub fn interrupt_flag(&self) -> u8 {
        self.hram_io[IO_IF].0
    }

    /// Writes `IO_IF`.
    #[inline]
    pub fn set_interrupt_flag(&mut self, value: u8) {
        self.hram_io[IO_IF] = IoReg(value);
    }

    /// Reads `IO_LCDC`.
    #[inline]
    pub fn lcdc(&self) -> u8 {
        self.hram_io[IO_LCDC].0
    }

    /// Writes `IO_LCDC`.
    #[inline]
    pub fn set_lcdc(&mut self, value: u8) {
        self.hram_io[IO_LCDC] = IoReg(value);
    }

    /// Reads `IO_STAT`.
    #[inline]
    pub fn stat(&self) -> u8 {
        self.hram_io[IO_STAT].0
    }

    /// Writes `IO_STAT`.
    #[inline]
    pub fn set_stat(&mut self, value: u8) {
        self.hram_io[IO_STAT] = IoReg(value);
    }

    /// Reads `IO_SCY`.
    #[inline]
    pub fn scy(&self) -> u8 {
        self.hram_io[IO_SCY].0
    }

    /// Writes `IO_SCY`.
    #[inline]
    pub fn set_scy(&mut self, value: u8) {
        self.hram_io[IO_SCY] = IoReg(value);
    }

    /// Reads `IO_SCX`.
    #[inline]
    pub fn scx(&self) -> u8 {
        self.hram_io[IO_SCX].0
    }

    /// Writes `IO_SCX`.
    #[inline]
    pub fn set_scx(&mut self, value: u8) {
        self.hram_io[IO_SCX] = IoReg(value);
    }

    /// Reads `IO_LY`.
    #[inline]
    pub fn ly(&self) -> u8 {
        self.hram_io[IO_LY].0
    }

    /// Writes `IO_LY`.
    #[inline]
    pub fn set_ly(&mut self, value: u8) {
        self.hram_io[IO_LY] = IoReg(value);
    }

    /// Reads `IO_LYC`.
    #[inline]
    pub fn lyc(&self) -> u8 {
        self.hram_io[IO_LYC].0
    }

    /// Writes `IO_LYC`.
    #[inline]
    pub fn set_lyc(&mut self, value: u8) {
        self.hram_io[IO_LYC] = IoReg(value);
    }

    /// Reads `IO_DMA`.
    #[inline]
    pub fn dma(&self) -> u8 {
        self.hram_io[IO_DMA].0
    }

    /// Writes `IO_DMA`.
    #[inline]
    pub fn set_dma(&mut self, value: u8) {
        self.hram_io[IO_DMA] = IoReg(value);
    }

    /// Reads `IO_BGP`.
    #[inline]
    pub fn bgp(&self) -> u8 {
        self.hram_io[IO_BGP].0
    }

    /// Writes `IO_BGP`.
    #[inline]
    pub fn set_bgp(&mut self, value: u8) {
        self.hram_io[IO_BGP] = IoReg(value);
    }

    /// Reads `IO_OBP0`.
    #[inline]
    pub fn obp0(&self) -> u8 {
        self.hram_io[IO_OBP0].0
    }

    /// Writes `IO_OBP0`.
    #[inline]
    pub fn set_obp0(&mut self, value: u8) {
        self.hram_io[IO_OBP0] = IoReg(value);
    }

    /// Reads `IO_OBP1`.
    #[inline]
    pub fn obp1(&self) -> u8 {
        self.hram_io[IO_OBP1].0
    }

    /// Writes `IO_OBP1`.
    #[inline]
    pub fn set_obp1(&mut self, value: u8) {
        self.hram_io[IO_OBP1] = IoReg(value);
    }

    /// Reads `IO_WY`.
    #[inline]
    pub fn wy(&self) -> u8 {
        self.hram_io[IO_WY].0
    }

    /// Writes `IO_WY`.
    #[inline]
    pub fn set_wy(&mut self, value: u8) {
        self.hram_io[IO_WY] = IoReg(value);
    }

    /// Reads `IO_WX`.
    #[inline]
    pub fn wx(&self) -> u8 {
        self.hram_io[IO_WX].0
    }

    /// Writes `IO_WX`.
    #[inline]
    pub fn set_wx(&mut self, value: u8) {
        self.hram_io[IO_WX] = IoReg(value);
    }

    /// Reads `IO_BOOT`.
    #[inline]
    pub fn boot(&self) -> u8 {
        self.hram_io[IO_BOOT].0
    }

    /// Writes `IO_BOOT`.
    #[inline]
    pub fn set_boot(&mut self, value: u8) {
        self.hram_io[IO_BOOT] = IoReg(value);
    }

    /// Reads `IO_IE`.
    #[inline]
    pub fn interrupt_enable(&self) -> u8 {
        self.hram_io[IO_IE].0
    }

    /// Writes `IO_IE`.
    #[inline]
    pub fn set_interrupt_enable(&mut self, value: u8) {
        self.hram_io[IO_IE] = IoReg(value);
    }
}

#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct IoReg(pub u8);

impl From<u8> for IoReg {
    fn from(value: u8) -> Self {
        IoReg(value)
    }
}

impl From<IoReg> for u8 {
    fn from(reg: IoReg) -> u8 {
        reg.0
    }
}

macro_rules! io_reg_bitop {
    ($tr:ident, $fn:ident, $op:tt) => {
        impl ::core::ops::$tr<u8> for IoReg {
            type Output = u8;
            fn $fn(self, rhs: u8) -> u8 { self.0 $op rhs }
        }
        impl ::core::ops::$tr<IoReg> for IoReg {
            type Output = u8;
            fn $fn(self, rhs: IoReg) -> u8 { self.0 $op rhs.0 }
        }
        impl ::core::ops::$tr<IoReg> for u8 {
            type Output = u8;
            fn $fn(self, rhs: IoReg) -> u8 { self $op rhs.0 }
        }
    };
}
io_reg_bitop!(BitAnd, bitand, &);
io_reg_bitop!(BitOr, bitor, |);
io_reg_bitop!(BitXor, bitxor, ^);

/// `repr(C)` keeps the hot small fields at the start: Thumb-2 loads reach
/// 4 KiB offsets in one instruction, so they must not sit behind the memories.
/// The host goes last because it may hold large buffers.
#[repr(C)]
pub struct Gb<H> {
    pub flags: CoreFlags,
    pub cpu_reg: Registers,
    pub counter: Counters,
    pub cgb: CgbState,
    pub display: DisplayState,
    pub direct: DirectIo,
    pub mbc: Mbc,
    pub cart_ram: u8,
    pub num_rom_banks_mask: u16,
    pub num_ram_banks: u8,
    pub selected_rom_bank: u16,
    pub cart_ram_bank: u8,
    pub enable_cart_ram: u8,
    pub cart_mode_select: u8,
    pub rtc_latched: [u8; 5],
    pub rtc_real: [u8; 5],
    pub hram_io: [IoReg; 256],
    pub apu: crate::apu::ApuCtx,
    pub oam: [u8; 160],
    pub vram: [u8; 16384],
    pub wram: [u8; 32768],
    /// Cartridge storage and outputs, owned by this instance.
    pub host: H,
}
/// What a [`Gb`] needs from its owner: cartridge storage and the optional
/// outputs. Each emulator instance owns one host, so two instances (for example
/// both ends of a link cable) never share state through the core.
///
/// Only [`Host::rom_read`] and [`Host::rom_len`] are required. The defaults
/// behave like an absent C callback: no cartridge RAM, no boot ROM, no line
/// output, and an unconnected serial port.
pub trait Host {
    /// Reads cartridge ROM at a linear offset (bank * 0x4000 + address).
    fn rom_read(&mut self, addr: u32) -> u8;
    /// Size of the cartridge image in bytes; `Gb::init` rejects headers that
    /// declare more banks than this.
    fn rom_len(&self) -> u32;
    fn rom_read16(&mut self, addr: u32) -> u16 {
        u16::from(self.rom_read(addr)) | (u16::from(self.rom_read(addr.wrapping_add(1))) << 8)
    }
    fn rom_read32(&mut self, addr: u32) -> u32 {
        u32::from(self.rom_read16(addr)) | (u32::from(self.rom_read16(addr.wrapping_add(2))) << 16)
    }
    fn cart_ram_read(&mut self, _addr: u32) -> u8 {
        0xff
    }
    fn cart_ram_write(&mut self, _addr: u32, _value: u8) {}
    /// Reports an invalid access or opcode. The core continues afterwards.
    fn error(&mut self, _kind: GbError, _addr: u16) {}
    /// Whether a boot ROM is mapped at reset.
    fn has_bootrom(&self) -> bool {
        false
    }
    fn bootrom_read(&mut self, _addr: u32) -> u8 {
        0xff
    }
    /// Whether the core should render lines. When false, line rendering is
    /// skipped entirely.
    fn draws_lines(&self) -> bool {
        false
    }
    /// Receives one rendered line of palette indices. `cgb` holds the palette
    /// RAM needed to turn CGB indices into colors.
    fn draw_line(&mut self, _cgb: &CgbState, _pixels: &[u8; 160], _line: u8) {}
    fn serial_tx(&mut self, _byte: u8) {}
    fn serial_rx(&mut self, _byte: &mut u8) -> GbSerialRxRet {
        GbSerialRxRet::NoConnection
    }
    /// Profiling: the core is entering `zone`. Calls nest; time outside any
    /// zone belongs to [`ProfileZone::Cpu`]. The empty defaults compile away.
    #[inline(always)]
    fn profile_enter(&mut self, _zone: ProfileZone) {}
    /// Profiling: the core is leaving the innermost zone.
    #[inline(always)]
    fn profile_exit(&mut self) {}
}

/// Where emulation time goes, for [`Host::profile_enter`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ProfileZone {
    /// Instruction execution and bus accesses (everything not below).
    Cpu = 0,
    /// The DIV/TIMA per-cycle loop.
    Timer = 1,
    /// Audio channel and frame-sequencer advance.
    Apu = 2,
    /// The OAM DMA per-cycle loop.
    OamDma = 3,
    /// LCD state machine, serial, RTC and HDMA after each instruction.
    Peripherals = 4,
    /// Rendering one LCD line, including the host's `draw_line`.
    Render = 5,
}

impl ProfileZone {
    /// Number of zones.
    pub const COUNT: usize = 6;
}

impl<H: Host> Gb<H> {
    /// Builds the same machine as [`Gb::new`] directly in `slot`, so the
    /// ~50 KB value never passes through the stack (firmware task stacks are
    /// smaller than the machine).
    ///
    /// # Safety
    ///
    /// `slot` must be valid for writes and aligned for `Gb<H>`. Any previous
    /// value is overwritten without being dropped. On return the value is
    /// fully initialized.
    pub unsafe fn init_in_place(slot: *mut Self, host: H) {
        // SAFETY: the caller guarantees `slot` is writable and aligned. Every
        // field except `host` is integers, bools, arrays of those, or `Mbc`
        // (`repr(u8)` with zero = `RomOnly`), so all-zero bytes are a valid
        // value and equal `Gb::new`'s defaults. `host` is then written
        // without reading or dropping the zeroed bytes.
        unsafe {
            core::ptr::write_bytes(slot, 0, 1);
            core::ptr::addr_of_mut!((*slot).host).write(host);
        }
    }

    /// Returns to the powered-off state of [`Gb::new`], keeping the host.
    pub fn reinit(&mut self) {
        // SAFETY: `host` is moved out and straight back by `init_in_place`,
        // which neither reads nor drops the old bytes and cannot fail.
        unsafe {
            let host = core::ptr::read(&self.host);
            Self::init_in_place(self, host);
        }
    }

    /// A powered-off machine that owns `host`. Call [`Gb::init`] next.
    pub fn new(host: H) -> Self {
        Gb {
            host,
            flags: CoreFlags::default(),
            mbc: Mbc::default(),
            cart_ram: 0,
            num_rom_banks_mask: 0,
            num_ram_banks: 0,
            selected_rom_bank: 0,
            cart_ram_bank: 0,
            enable_cart_ram: 0,
            cart_mode_select: 0,
            rtc_latched: [0; 5],
            rtc_real: [0; 5],
            cpu_reg: Registers::default(),
            counter: Counters::default(),
            wram: [0; 32768],
            vram: [0; 16384],
            oam: [0; 160],
            hram_io: [IoReg(0); 256],
            display: DisplayState::default(),
            cgb: CgbState::default(),
            direct: DirectIo::default(),
            apu: crate::apu::ApuCtx::default(),
        }
    }
}

impl Default for CgbState {
    fn default() -> Self {
        CgbState {
            cgb_mode: 0,
            double_speed: 0,
            double_speed_prep: 0,
            wram_bank: 0,
            wram_bank_offset: 0,
            vram_bank: 0,
            vram_bank_offset: 0,
            fix_palette: [0; 64],
            oam_palette: [0; 64],
            bg_palette: [0; 64],
            oam_palette_id: 0,
            bg_palette_id: 0,
            oam_palette_inc: 0,
            bg_palette_inc: 0,
            dma_active: 0,
            dma_mode: 0,
            dma_size: 0,
            dma_source: 0,
            dma_dest: 0,
        }
    }
}

#[derive(Copy, Clone, Default)]
pub struct DirectIo {
    pub interlace: bool,
    pub frame_skip: bool,
    pub joypad: u8,
}
#[derive(Copy, Clone)]
pub struct CgbState {
    pub cgb_mode: u8,
    pub double_speed: u8,
    pub double_speed_prep: u8,
    pub wram_bank: u8,
    pub wram_bank_offset: u16,
    pub vram_bank: u8,
    pub vram_bank_offset: u16,
    pub fix_palette: [u16; 64],
    pub oam_palette: [u8; 64],
    pub bg_palette: [u8; 64],
    pub oam_palette_id: u8,
    pub bg_palette_id: u8,
    pub oam_palette_inc: u8,
    pub bg_palette_inc: u8,
    pub dma_active: u8,
    pub dma_mode: u8,
    pub dma_size: u8,
    pub dma_source: u16,
    pub dma_dest: u16,
}
#[derive(Copy, Clone, Default)]
pub struct DisplayState {
    pub bg_palette: [u8; 4],
    pub sp_palette: [u8; 8],
    pub window_clear: u8,
    pub window_y: u8,
    pub frame_skip_count: bool,
    pub interlace_count: bool,
}
#[derive(Copy, Clone, Default)]
pub struct Counters {
    pub lcd_count: u32,
    pub div_count: u32,
    pub tima_count: u32,
    pub tima_reload_delay: u8,
    pub tima_reload_cycle: u8,
    pub ime_enable_delay: u8,
    pub stop_requested: bool,
    pub stop_state: u8,
    pub speed_switch_remaining: u32,
    pub cpu_bus_timing: u8,
    pub cpu_bus_cycles: u32,
    pub cpu_timer_cycles: u32,
    pub oam_dma_active: u8,
    pub oam_dma_source: u8,
    pub oam_dma_pending_source: u8,
    pub oam_dma_delay: u8,
    pub oam_dma_restart_delay: u8,
    pub oam_dma_cycle: u8,
    pub oam_dma_bus_read: u8,
    pub oam_dma_index: u32,
    pub serial_count: u32,
    pub rtc_count: u32,
    pub lcd_off_count: u32,
    /// Instructions shorter than this many cycles reach no timer, LCD or RTC
    /// event, so they only advance counters. Derived; zero forces the full
    /// path, which recomputes it.
    pub quiet_cycles: u32,
    /// Cycles of quiet instructions not yet applied to the divider, APU wave
    /// timer, LCD and RTC counters. Only `run_frame` defers; everything that
    /// reads those counters calls `flush_quiet` first.
    pub quiet_pending: u32,
}

#[derive(Copy, Clone, Default)]
pub struct Registers {
    pub f: u8,
    pub a: u8,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub sp: u16,
    pub pc: u16,
}

/// Byte halves of the 16-bit register pairs. `b` is the high byte of `bc`,
/// `c` the low byte, and so on; `pc_c`/`pc_p` are the low/high bytes of `pc`.
impl Registers {
    #[inline]
    pub fn b(&self) -> u8 {
        (self.bc >> 8) as u8
    }
    #[inline]
    pub fn set_b(&mut self, value: u8) {
        self.bc = (self.bc & 0x00ff) | (u16::from(value) << 8);
    }

    #[inline]
    pub fn c(&self) -> u8 {
        self.bc as u8
    }
    #[inline]
    pub fn set_c(&mut self, value: u8) {
        self.bc = (self.bc & 0xff00) | u16::from(value);
    }

    #[inline]
    pub fn d(&self) -> u8 {
        (self.de >> 8) as u8
    }
    #[inline]
    pub fn set_d(&mut self, value: u8) {
        self.de = (self.de & 0x00ff) | (u16::from(value) << 8);
    }

    #[inline]
    pub fn e(&self) -> u8 {
        self.de as u8
    }
    #[inline]
    pub fn set_e(&mut self, value: u8) {
        self.de = (self.de & 0xff00) | u16::from(value);
    }

    #[inline]
    pub fn h(&self) -> u8 {
        (self.hl >> 8) as u8
    }
    #[inline]
    pub fn set_h(&mut self, value: u8) {
        self.hl = (self.hl & 0x00ff) | (u16::from(value) << 8);
    }

    #[inline]
    pub fn l(&self) -> u8 {
        self.hl as u8
    }
    #[inline]
    pub fn set_l(&mut self, value: u8) {
        self.hl = (self.hl & 0xff00) | u16::from(value);
    }

    #[inline]
    pub fn s(&self) -> u8 {
        (self.sp >> 8) as u8
    }
    #[inline]
    pub fn set_s(&mut self, value: u8) {
        self.sp = (self.sp & 0x00ff) | (u16::from(value) << 8);
    }

    #[inline]
    pub fn p(&self) -> u8 {
        self.sp as u8
    }
    #[inline]
    pub fn set_p(&mut self, value: u8) {
        self.sp = (self.sp & 0xff00) | u16::from(value);
    }

    #[inline]
    pub fn pc_c(&self) -> u8 {
        self.pc as u8
    }
    #[inline]
    pub fn set_pc_c(&mut self, value: u8) {
        self.pc = (self.pc & 0xff00) | u16::from(value);
    }

    #[inline]
    pub fn pc_p(&self) -> u8 {
        (self.pc >> 8) as u8
    }
    #[inline]
    pub fn set_pc_p(&mut self, value: u8) {
        self.pc = (self.pc & 0x00ff) | (u16::from(value) << 8);
    }

    /// Reads one flag bit (`FLAG_Z`, `FLAG_N`, `FLAG_H` or `FLAG_C`) as 0 or 1.
    #[inline]
    pub fn flag(&self, mask: u8) -> u8 {
        (self.f & mask) >> mask.trailing_zeros()
    }
    /// Sets or clears one flag bit. Only the low bit of `value` is used.
    #[inline]
    pub fn set_flag(&mut self, mask: u8, value: u8) {
        self.f = if value & 1 != 0 { self.f | mask } else { self.f & !mask };
    }
}

/// Flag bits of the `f` register. The low nibble is always zero.
pub const FLAG_Z: u8 = 0x80;
pub const FLAG_N: u8 = 0x40;
pub const FLAG_H: u8 = 0x20;
pub const FLAG_C: u8 = 0x10;

/// Real-time clock registers, stored as five bytes in this order.
/// `RTC_DAY_LOW` is the low byte of the day counter and `RTC_DAY_HIGH` holds
/// its high bit plus the halt and carry flags.
pub const RTC_SEC: usize = 0;
pub const RTC_MIN: usize = 1;
pub const RTC_HOUR: usize = 2;
pub const RTC_DAY_LOW: usize = 3;
pub const RTC_DAY_HIGH: usize = 4;

#[derive(Copy, Clone, Default)]
pub struct CoreFlags {
    pub gb_halt: bool,
    pub gb_ime: bool,
    pub gb_frame: bool,
    pub lcd_blank: bool,
    pub cart_is_mbc3: bool,
    /// Set by an undefined opcode: the CPU stops fetching for good while the
    /// rest of the machine keeps running.
    pub cpu_locked: bool,
}
/// Result of the serial receive callback.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum GbSerialRxRet {
    Success = 0,
    NoConnection = 1,
}

/// Error kinds reported through the core error callback.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum GbError {
    UnknownError = 0,
    InvalidOpcode = 1,
    InvalidRead = 2,
    InvalidWrite = 3,
    HaltForever = 4,
}
#[derive(Copy, Clone)]
pub struct Tm {
    pub tm_sec: i32,
    pub tm_min: i32,
    pub tm_hour: i32,
    pub tm_mday: i32,
    pub tm_mon: i32,
    pub tm_year: i32,
    pub tm_wday: i32,
    pub tm_yday: i32,
    pub tm_isdst: i32,
    pub tm_gmtoff: i32,
}
#[derive(Copy, Clone)]
pub struct SpriteData {
    pub sprite_number: u8,
    pub x: u8,
}
/// Errors returned by `gb_init` for an unusable cartridge image.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum GbInitError {
    NoError = 0,
    CartridgeUnsupported = 1,
    InvalidChecksum = 2,
}
pub const INT_FAST16_MAX: u32 = 0x7fff_ffff;
pub const SEEK_SET: i32 = 0;
pub const SEEK_END: i32 = 2;
pub const AUDIO_SAMPLE_RATE: i32 = 32768;
pub const AUDIO_SAMPLES: u32 =
    (AUDIO_SAMPLE_RATE as u64 * SCREEN_REFRESH_CYCLES as u64 / DMG_CLOCK_FREQ as u64) as u32;
pub const AUDIO_SAMPLES_TOTAL: u32 =
    AUDIO_SAMPLES.wrapping_mul(2);
/// Interrupt request bits shared by `IF` and `IE`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Interrupt {
    VBlank = 0x01,
    LcdStat = 0x02,
    Timer = 0x04,
    Serial = 0x08,
    Joypad = 0x10,
}

impl Interrupt {
    /// Every interrupt bit; `IF`/`IE` use only the low five bits.
    pub const ALL_MASK: u8 = 0x1f;

    /// The bit this interrupt occupies in `IF` and `IE`.
    #[inline]
    pub const fn mask(self) -> u8 {
        self as u8
    }
}
pub const VRAM_SIZE: i32 = 0x4000;
pub const OAM_SIZE: u32 = 0xa0;
pub const VRAM_ADDR: i32 = 0x8000;
pub const CART_RAM_ADDR: i32 = 0xa000;
pub const WRAM_0_ADDR: i32 = 0xc000;
pub const WRAM_1_ADDR: i32 = 0xd000;
pub const ECHO_ADDR: i32 = 0xe000;
pub const OAM_ADDR: i32 = 0xfe00;
pub const UNUSED_ADDR: i32 = 0xfea0;
pub const IO_ADDR: u16 = 0xff00;
/// Offset into `hram_io` for a bus address inside the `0xFF00..=0xFFFF` window.
#[inline]
pub const fn hram_io_index(addr: i32) -> usize {
    (addr - (IO_ADDR as i32)) as usize
}

pub const HRAM_ADDR: i32 = 0xff80;
pub const INTR_EN_ADDR: i32 = 0xffff;
pub const ROM_BANK_SIZE: i32 = 0x4000;
pub const CRAM_BANK_SIZE: i32 = 0x2000;
pub const DIV_CYCLES: u32 = 256;
pub const SERIAL_CYCLES: u32 = 4096;
pub const SERIAL_CYCLES_1KB: u32 =
    SERIAL_CYCLES.wrapping_div(1);
pub const SERIAL_CYCLES_32KB: u32 =
    SERIAL_CYCLES.wrapping_div(32);
pub const DMG_CLOCK_FREQ: u32 = 4194304;
pub const SCREEN_REFRESH_CYCLES: u32 = 70224;
pub const RTC_CYCLES: u32 = DMG_CLOCK_FREQ;
pub const SERIAL_SC_TX_START: u8 = 0x80;
pub const SERIAL_SC_CLOCK_SRC: u8 = 0x1;
pub const STAT_LYC_INTR: u8 = 0x40;
pub const STAT_MODE_2_INTR: u8 = 0x20;
pub const STAT_MODE_1_INTR: u8 = 0x10;
pub const STAT_MODE_0_INTR: u8 = 0x8;
pub const STAT_LYC_COINC: u8 = 0x4;
pub const STAT_MODE: u8 = 0x3;
pub const STAT_USER_BITS: u8 = 0xf8;
pub const LCDC_ENABLE: u8 = 0x80;
pub const LCDC_WINDOW_MAP: u8 = 0x40;
pub const LCDC_WINDOW_ENABLE: u8 = 0x20;
pub const LCDC_TILE_SELECT: u8 = 0x10;
pub const LCDC_BG_MAP: u8 = 0x8;
pub const LCDC_OBJ_SIZE: u8 = 0x4;
pub const LCDC_OBJ_ENABLE: u8 = 0x2;
pub const LCDC_BG_ENABLE: u8 = 0x1;
pub const LCD_VERT_LINES: u8 = 154;
pub const LCD_WIDTH: u8 = 160;
pub const LCD_HEIGHT: u8 = 144;
pub const LCD_LINE_CYCLES: u32 = 456;
pub const LCD_MODE0_HBLANK_MAX_DRUATION: i32 = 204;
pub const LCD_MODE2_OAM_SCAN_DURATION: i32 = 80;
pub const LCD_MODE3_LCD_DRAW_MIN_DURATION: u32 = 172;
pub const LCD_FRAME_CYCLES: u32 = LCD_LINE_CYCLES * LCD_VERT_LINES as u32;
pub const LCD_MODE2_OAM_SCAN_END: u32 = 80;
pub const LCD_MODE3_LCD_DRAW_END: u32 =
    LCD_MODE2_OAM_SCAN_END + LCD_MODE3_LCD_DRAW_MIN_DURATION;
pub const VRAM_TILES_1: i32 = 0x8000 - VRAM_ADDR;
pub const VRAM_TILES_2: i32 = 0x8800 - VRAM_ADDR;
pub const VRAM_BMAP_1: i32 = 0x9800 - VRAM_ADDR;
pub const VRAM_BMAP_2: i32 = 0x9c00 - VRAM_ADDR;
pub const VBLANK_INTR_ADDR: i32 = 0x40;
pub const LCDC_INTR_ADDR: u8 = 0x48;
pub const TIMER_INTR_ADDR: i32 = 0x50;
pub const SERIAL_INTR_ADDR: i32 = 0x58;
pub const CONTROL_INTR_ADDR: i32 = 0x60;
pub const NUM_SPRITES: i32 = 0x28;
pub const MAX_SPRITES_LINE: i32 = 0xa;
pub const OBJ_PRIORITY: i32 = 0x80;
pub const OBJ_FLIP_Y: i32 = 0x40;
pub const OBJ_FLIP_X: i32 = 0x20;
pub const OBJ_PALETTE: i32 = 0x10;
pub const OBJ_BANK: i32 = 0x8;
pub const OBJ_CGB_PALETTE: i32 = 0x7;
pub const ROM_HEADER_CHECKSUM_LOC: i32 = 0x14d;
#[inline]
pub(crate) fn bgr555_to_rgb565_accurate(c: u16) -> u16 {
    let r: u16 = (c as i32 & 0x1f) as u16;
    let mut g: u16 = (c as i32 >> 5
        & 0x1f) as u16;
    let b: u16 = (c as i32 >> 10
        & 0x1f) as u16;
    g = ((g as i32) << 1
        | g as i32 >> 4) as u16;
    return ((r as i32) << 11
        | (g as i32) << 5
        | b as i32) as u16;
}
pub const LCD_PALETTE_BG: i32 = 0x20;
pub const IO_JOYP: usize = 0;
pub const IO_SB: usize = 0x1;
pub const IO_SC: usize = 0x2;
pub const IO_DIV: usize = 0x4;
pub const IO_TIMA: usize = 0x5;
pub const IO_TMA: usize = 0x6;
pub const IO_TAC: usize = 0x7;
pub const IO_IF: usize = 0xf;
pub const IO_LCDC: usize = 0x40;
pub const IO_STAT: usize = 0x41;
pub const IO_SCY: usize = 0x42;
pub const IO_SCX: usize = 0x43;
pub const IO_LY: usize = 0x44;
pub const IO_LYC: usize = 0x45;
pub const IO_DMA: usize = 0x46;
pub const IO_BGP: usize = 0x47;
pub const IO_OBP0: usize = 0x48;
pub const IO_OBP1: usize = 0x49;
pub const IO_WY: usize = 0x4a;
pub const IO_WX: usize = 0x4b;
pub const IO_BOOT: usize = 0x50;
pub const IO_RP: usize = 0x56;
pub const IO_IE: usize = 0xff;
pub const IO_TAC_RATE_MASK: u8 = 0x3;
pub const IO_TAC_ENABLE_MASK: u8 = 0x4;
pub const IO_STAT_MODE_HBLANK: u8 = 0;
pub const IO_STAT_MODE_VBLANK: u8 = 1;
pub const IO_STAT_MODE_OAM_SCAN: u8 = 2;
pub const IO_STAT_MODE_LCD_DRAW: u8 = 3;



pub const ROM_TITLE_START_ADDR: i32 = 0x134;
pub const ROM_TITLE_END_ADDR: i32 = 0x143;


#[cfg(test)]
mod flag_tests {
    use super::*;

    /// The F register's low nibble is never set: flag writes touch only their
    /// own bit, so no sequence of writes can leave low bits behind.
    #[test]
    fn flag_writes_keep_low_nibble_zero() {
        let mut regs = Registers {
            f: 0,
            a: 0,
            bc: 0,
            de: 0,
            hl: 0,
            sp: 0,
            pc: 0,
        };
        for value in [0u8, 1, 0xfe, 0xff] {
            regs.set_flag(FLAG_Z, value);
            regs.set_flag(FLAG_N, value);
            regs.set_flag(FLAG_H, value);
            regs.set_flag(FLAG_C, value);
            assert_eq!(regs.f & 0x0f, 0);
        }
        regs.set_flag(FLAG_Z, 1);
        assert_eq!(regs.flag(FLAG_Z), 1);
        assert_eq!(regs.flag(FLAG_C), 1);
        regs.set_flag(FLAG_Z, 0);
        assert_eq!(regs.flag(FLAG_Z), 0);
        assert_eq!(regs.flag(FLAG_C), 1);
    }
}

#[cfg(test)]
mod timer_tests {
    use super::*;

    // Blargg's start_timer loop observes TIMA across three M-cycles. With the
    // four possible machine-cycle phases it must find a zero within four loops.
    // Source: gb-test-roms c240dd7, instr_timing/source/common/timer.s.
    struct TimerSyncRom;

    impl Host for TimerSyncRom {
        fn rom_read(&mut self, address: u32) -> u8 {
            const PROGRAM: [u8; 8] = [0xaf, 0xe0, 0x05, 0xf0, 0x05, 0xb7, 0x20, 0xf8];
            if (0x100..0x108).contains(&address) {
                PROGRAM[(address - 0x100) as usize]
            } else {
                0
            }
        }
        fn rom_len(&self) -> u32 {
            0x8000
        }
    }

    fn check_timer_sync_phase(phase: u32) {
        let mut gb = std::boxed::Box::new(Gb::new(TimerSyncRom));
        gb.cpu_reg.pc = 0x100;
        gb.set_boot(1);
        gb.set_tac(0b101);
        gb.counter.div_count = phase;

        for _ in 0..20 {
            gb.step_cpu_x();
            if gb.cpu_reg.pc == 0x108 {
                return;
            }
        }
        panic!("timer synchronization did not finish in four loops, DIV phase {phase}");
    }

    #[test]
    fn timer_sync_phase_0() {
        check_timer_sync_phase(0);
    }

    #[test]
    fn timer_sync_phase_4() {
        check_timer_sync_phase(4);
    }

    #[test]
    fn timer_sync_phase_8() {
        check_timer_sync_phase(8);
    }

    #[test]
    fn timer_sync_phase_12() {
        check_timer_sync_phase(12);
    }

    #[test]
    fn timer_overflow_reloads_after_four_t_cycles() {
        let mut gb = std::boxed::Box::new(Gb::new(TimerSyncRom));
        gb.set_tac(0b101);
        gb.set_tima(0xff);
        gb.set_tma(0x5a);
        gb.counter.div_count = 15;

        gb.tick_timer(1);
        assert_eq!(gb.tima(), 0);
        assert_eq!(gb.interrupt_flag() & Interrupt::Timer.mask() as u8, 0);

        gb.tick_timer(3);
        assert_eq!(gb.tima(), 0);
        assert_eq!(gb.interrupt_flag() & Interrupt::Timer.mask() as u8, 0);

        gb.tick_timer(1);
        assert_eq!(gb.tima(), 0x5a);
        assert_ne!(gb.interrupt_flag() & Interrupt::Timer.mask() as u8, 0);
    }
}

#[cfg(test)]
mod lcd_timing_tests {
    use super::*;



    /// HALT at the entry point.
    struct HaltRom;

    impl Host for HaltRom {
        fn rom_read(&mut self, address: u32) -> u8 {
            if address == 0x100 { 0x76 } else { 0 }
        }
        fn rom_len(&self) -> u32 {
            0x8000
        }
    }

    /// NOP everywhere.
    struct NopRom;

    impl Host for NopRom {
        fn rom_read(&mut self, _address: u32) -> u8 {
            0
        }
        fn rom_len(&self) -> u32 {
            0x8000
        }
    }

    fn machine<H: Host>(
        rom: H,
        ly: u8,
        mode: u8,
        lcd_count: u32,
        speed: u8,
    ) -> std::boxed::Box<Gb<H>> {
        let mut gb = std::boxed::Box::new(Gb::new(rom));
        gb.cpu_reg.pc = 0x100;
        gb.set_boot(1);
        gb.set_lcdc(LCDC_ENABLE as u8);
        gb.set_stat(mode);
        gb.set_ly(ly);
        gb.set_interrupt_enable(Interrupt::VBlank.mask() as u8);
        gb.counter.lcd_count = lcd_count;
        gb.cgb.cgb_mode = u8::from(speed != 0);
        gb.cgb.double_speed = speed;
        gb.flags.lcd_blank = true;
        gb
    }

    fn check_halted_lines(speed: u8) {
        for ly in [0u8, 142, 143] {
            for (mode, start) in [(2u8, 0), (3, 80), (0, 252), (2, 79), (3, 251), (0, 452)] {
                let mut gb = machine(HaltRom, ly, mode, start, speed);
                gb.step_cpu_x();
                let expected = ((144 - u32::from(ly)) * 456 - start) << speed;
                let divider =
                    u32::from(gb.div()) * 256 + gb.counter.div_count;
                assert_eq!(
                    divider,
                    expected & 0xffff,
                    "LY={ly} mode={mode} start={start} speed={speed}"
                );
                assert_eq!(gb.ly(), 144);
                assert_eq!(gb.counter.lcd_count, 0);
                assert_eq!(gb.interrupt_flag() & Interrupt::VBlank.mask() as u8, 1);
            }
        }
    }

    #[test]
    fn halt_wait_uses_456_dot_lines() {
        check_halted_lines(0);
    }

    #[test]
    fn double_speed_halt_wait_scales_cpu_cycles() {
        check_halted_lines(1);
    }

    #[test]
    fn instruction_crossing_line_keeps_elapsed_dots() {
        for speed in [0u8, 1] {
            let dots = 4 >> speed;
            for ly in [142u8, 153] {
                for start in (456 - dots)..456 {
                    let mode = if ly < 144 { 0 } else { 1 };
                    let mut gb = machine(NopRom, ly, mode, start, speed);
                    gb.step_cpu_x();
                    assert_eq!(
                        gb.ly(),
                        if ly == 153 { 0 } else { ly + 1 }
                    );
                    assert_eq!(
                        gb.counter.lcd_count,
                        start + dots - 456,
                        "LY={ly} start={start} speed={speed}"
                    );
                    assert_eq!(gb.stat() & 3, 2);
                }
            }
        }
    }
}


impl<H: Host> Gb<H> {
    pub(crate) fn audio_read(&mut self, addr: u16) -> u8 {
        self.catch_up_cpu_timer(self.counter.cpu_bus_cycles.saturating_sub(1));
        minigb_apu_audio_read(&mut self.apu, addr)
    }
    pub(crate) fn audio_write(&mut self, addr: u16, val: u8) {
        self.catch_up_cpu_timer(self.counter.cpu_bus_cycles.saturating_sub(1));
        self.apu.cgb_mode = self.cgb.cgb_mode != 0;
        minigb_apu_audio_write(&mut self.apu, addr, val)
    }
}
