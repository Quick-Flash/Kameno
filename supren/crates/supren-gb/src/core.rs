/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Function-wide unsafe operations are retained from the mechanical translation.
// Narrowing these scopes belongs to the correctness-gated idiomatic cleanup.
#![allow(unsafe_op_in_unsafe_fn)]

// C2Rust output from Walnut-CGB; see retained upstream MIT license files.
pub use crate::cpu::__gb_step_cpu_x;
pub use crate::machine::{gb_colour_hash, gb_init, gb_init_serial, gb_reset, gb_run_frame, gb_run_frame_dualfetch, gb_set_bootrom, gb_set_rtc, gb_tick_rtc};
pub use crate::bus::{__gb_read, __gb_read16, __gb_read32, __gb_write, __gb_write16, __gb_write32};
pub use crate::lcd::gb_init_lcd;
pub use crate::cartridge::{gb_get_rom_name, gb_get_save_size, gb_get_save_size_s};
use crate::lcd::{__gb_draw_line, compare_sprites};
use crate::cpu::{__gb_execute_cb, __gb_step_cpu};
pub use crate::peripherals::__gb_advance_peripherals;
use crate::timing::{
    __gb_catch_up_cpu_timer, __gb_halt_cycles_until_event, __gb_tick_cpu_bus, __gb_tick_oam_dma,
    __gb_tick_timer, __gb_timer_cycles_until_edge, __gb_timer_signal, __gb_increment_tima,
    __gb_oam_dma_byte,
};
use crate::apu::{
    minigb_apu_audio_callback, minigb_apu_audio_init, minigb_apu_audio_read, minigb_apu_audio_write,
};

/// Audio register access through the APU owned by this core.
pub(crate) unsafe fn audio_read(gb: &mut gb_s, addr: u16) -> u8 {
    unsafe { minigb_apu_audio_read(&mut gb.apu, addr) }
}

pub(crate) unsafe fn audio_write(gb: &mut gb_s, addr: u16, val: u8) {
    unsafe { minigb_apu_audio_write(&mut gb.apu, addr, val) }
}
/// Cartridge memory-bank controller. `RomOnly` is the zero value.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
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
impl gb_s {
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

#[derive(Copy, Clone)]
#[repr(C)]
pub struct gb_s {
    pub gb_rom_read: Option<fn(&mut gb_s, u32) -> u8>,
    pub gb_rom_read_16bit: Option<fn(&mut gb_s, u32) -> u16>,
    pub gb_rom_read_32bit: Option<fn(&mut gb_s, u32) -> u32>,
    pub gb_cart_ram_read: Option<fn(&mut gb_s, u32) -> u8>,
    pub gb_cart_ram_write: Option<fn(&mut gb_s, u32, u8) -> ()>,
    pub gb_error: Option<fn(&mut gb_s, gb_error_e, u16) -> ()>,
    pub gb_serial_tx: Option<fn(&mut gb_s, u8) -> ()>,
    pub gb_serial_rx: Option<fn(&mut gb_s, &mut u8) -> gb_serial_rx_ret_e>,
    pub gb_bootrom_read: Option<fn(&mut gb_s, u32) -> u8>,
    pub flags: CoreFlags,
    pub mbc: Mbc,
    pub cart_ram: u8,
    pub num_rom_banks_mask: u16,
    pub num_ram_banks: u8,
    pub selected_rom_bank: u16,
    pub cart_ram_bank: u8,
    pub enable_cart_ram: u8,
    pub cart_mode_select: u8,
    pub rtc_latched: cart_rtc,
    pub rtc_real: cart_rtc,
    pub cpu_reg: cpu_registers_s,
    pub counter: count_s,
    pub wram: [u8; 32768],
    pub vram: [u8; 16384],
    pub oam: [u8; 160],
    pub hram_io: [IoReg; 256],
    pub display: DisplayState,
    pub cgb: CgbState,
    pub direct: DirectIo,
    pub apu: crate::apu::minigb_apu_ctx,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct DirectIo {
    #[bitfield(name = "interlace", ty = "bool", bits = "0..=0")]
    #[bitfield(name = "frame_skip", ty = "bool", bits = "1..=1")]
    pub interlace_frame_skip: [u8; 1],
    pub joypad: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct CgbState {
    pub cgbMode: u8,
    pub doubleSpeed: u8,
    pub doubleSpeedPrep: u8,
    pub wramBank: u8,
    pub wramBankOffset: u16,
    pub vramBank: u8,
    pub vramBankOffset: u16,
    pub fixPalette: [u16; 64],
    pub OAMPalette: [u8; 64],
    pub BGPalette: [u8; 64],
    pub OAMPaletteID: u8,
    pub BGPaletteID: u8,
    pub OAMPaletteInc: u8,
    pub BGPaletteInc: u8,
    pub dmaActive: u8,
    pub dmaMode: u8,
    pub dmaSize: u8,
    pub dmaSource: u16,
    pub dmaDest: u16,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct DisplayState {
    pub lcd_draw_line: Option<fn(&mut gb_s, &[u8], u8) -> ()>,
    pub bg_palette: [u8; 4],
    pub sp_palette: [u8; 8],
    pub window_clear: u8,
    pub WY: u8,
    #[bitfield(name = "frame_skip_count", ty = "bool", bits = "0..=0")]
    #[bitfield(name = "interlace_count", ty = "bool", bits = "1..=1")]
    pub frame_skip_count_interlace_count: [u8; 1],
    #[bitfield(padding)]
    pub _padding: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct count_s {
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
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct cpu_registers_s {
    pub f: FlagsRegister,
    pub a: u8,
    pub bc: BcRegister,
    pub de: DeRegister,
    pub hl: HlRegister,
    pub sp: SpRegister,
    pub pc: PcRegister,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union PcRegister {
    pub bytes: PcBytes,
    pub reg: u16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct PcBytes {
    pub c: u8,
    pub p: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union SpRegister {
    pub bytes: SpBytes,
    pub reg: u16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct SpBytes {
    pub p: u8,
    pub s: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union HlRegister {
    pub bytes: HlBytes,
    pub reg: u16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct HlBytes {
    pub l: u8,
    pub h: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union DeRegister {
    pub bytes: DeBytes,
    pub reg: u16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct DeBytes {
    pub e: u8,
    pub d: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union BcRegister {
    pub bytes: BcBytes,
    pub reg: u16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct BcBytes {
    pub c: u8,
    pub b: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union FlagsRegister {
    pub f_bits: FlagBits,
    pub reg: u8,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct FlagBits {
    #[bitfield(name = "state", ty = "u8", bits = "0..=3")]
    #[bitfield(name = "c", ty = "u8", bits = "4..=4")]
    #[bitfield(name = "h", ty = "u8", bits = "5..=5")]
    #[bitfield(name = "n", ty = "u8", bits = "6..=6")]
    #[bitfield(name = "z", ty = "u8", bits = "7..=7")]
    pub bits: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union cart_rtc {
    pub reg: RtcRegisters,
    pub bytes: [u8; 5],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct RtcRegisters {
    pub sec: u8,
    pub min: u8,
    pub hour: u8,
    pub yday: u8,
    pub high: u8,
}
#[derive(Copy, Clone, Default)]
pub struct CoreFlags {
    pub gb_halt: bool,
    pub gb_ime: bool,
    pub gb_frame: bool,
    pub lcd_blank: bool,
    pub cart_is_mbc3: bool,
}
pub type gb_serial_rx_ret_e = u32;
pub const GB_SERIAL_RX_NO_CONNECTION: gb_serial_rx_ret_e = 1;
pub const GB_SERIAL_RX_SUCCESS: gb_serial_rx_ret_e = 0;
pub type gb_error_e = u32;
pub const GB_INVALID_MAX: gb_error_e = 5;
pub const GB_HALT_FOREVER: gb_error_e = 4;
pub const GB_INVALID_WRITE: gb_error_e = 3;
pub const GB_INVALID_READ: gb_error_e = 2;
pub const GB_INVALID_OPCODE: gb_error_e = 1;
pub const GB_UNKNOWN_ERROR: gb_error_e = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct tm {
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
#[repr(C)]
pub struct sprite_data {
    pub sprite_number: u8,
    pub x: u8,
}
pub type gb_init_error_e = u32;
pub const GB_INIT_INVALID_MAX: gb_init_error_e = 3;
pub const GB_INIT_INVALID_CHECKSUM: gb_init_error_e = 2;
pub const GB_INIT_CARTRIDGE_UNSUPPORTED: gb_init_error_e = 1;
pub const GB_INIT_NO_ERROR: gb_init_error_e = 0;
pub const INT_FAST16_MAX: i32 = i32::MAX;
pub const SEEK_SET: i32 = 0;
pub const SEEK_END: i32 = 2;
pub const AUDIO_SAMPLE_RATE: i32 = 32768;
pub const AUDIO_SAMPLES: u32 =
    (AUDIO_SAMPLE_RATE as u64 * SCREEN_REFRESH_CYCLES as u64 / DMG_CLOCK_FREQ as u64) as u32;
pub const AUDIO_SAMPLES_TOTAL: u32 =
    AUDIO_SAMPLES.wrapping_mul(2);
pub const true_0: i32 = 1;
pub const false_0: i32 = 0;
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
pub const OAM_SIZE: i32 = 0xa0;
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
pub const DIV_CYCLES: i32 = 256;
pub const SERIAL_CYCLES: i32 = 4096;
pub const SERIAL_CYCLES_1KB: u32 =
    (SERIAL_CYCLES as u32).wrapping_div(1);
pub const SERIAL_CYCLES_32KB: u32 =
    (SERIAL_CYCLES as u32).wrapping_div(32);
pub const DMG_CLOCK_FREQ: u32 = 4194304;
pub const SCREEN_REFRESH_CYCLES: u32 = 70224;
pub const RTC_CYCLES: u32 = DMG_CLOCK_FREQ as u32;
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
pub const LCD_LINE_CYCLES: i32 = 456;
pub const LCD_MODE0_HBLANK_MAX_DRUATION: i32 = 204;
pub const LCD_MODE2_OAM_SCAN_DURATION: i32 = 80;
pub const LCD_MODE3_LCD_DRAW_MIN_DURATION: i32 = 172;
pub const LCD_FRAME_CYCLES: i32 = LCD_LINE_CYCLES * LCD_VERT_LINES as i32;
pub const LCD_MODE2_OAM_SCAN_END: i32 = 80;
pub const LCD_MODE3_LCD_DRAW_END: i32 =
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
pub(crate) unsafe fn bgr555_to_rgb565_accurate(mut c: u16) -> u16 {
    let mut r: u16 = (c as i32 & 0x1f) as u16;
    let mut g: u16 = (c as i32 >> 5
        & 0x1f) as u16;
    let mut b: u16 = (c as i32 >> 10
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
mod timer_tests {
    use super::*;

    // Blargg's start_timer loop observes TIMA across three M-cycles. With the
    // four possible machine-cycle phases it must find a zero within four loops.
    // Source: gb-test-roms c240dd7, instr_timing/source/common/timer.s.
    fn timer_sync_rom(_gb: &mut gb_s, address: u32) -> u8 {
        const PROGRAM: [u8; 8] = [0xaf, 0xe0, 0x05, 0xf0, 0x05, 0xb7, 0x20, 0xf8];
        if (0x100..0x108).contains(&address) {
            PROGRAM[(address - 0x100) as usize]
        } else {
            0
        }
    }

    fn check_timer_sync_phase(phase: u32) {
        let mut gb: std::boxed::Box<gb_s> = std::boxed::Box::new(unsafe { ::core::mem::zeroed() });
        gb.gb_rom_read = Some(timer_sync_rom);
        gb.cpu_reg.pc.reg = 0x100;
        gb.set_boot(1);
        gb.set_tac(0b101);
        gb.counter.div_count = phase;

        for _ in 0..20 {
            // SAFETY: the private machine and immutable callback cover this
            // bounded program; its only mapped accesses are timer registers.
            unsafe { __gb_step_cpu_x(&mut *gb) };
            if unsafe { gb.cpu_reg.pc.reg } == 0x108 {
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
        let mut gb: gb_s = unsafe { ::core::mem::zeroed() };
        gb.set_tac(0b101);
        gb.set_tima(0xff);
        gb.set_tma(0x5a);
        gb.counter.div_count = 15;

        unsafe { __gb_tick_timer(&mut gb, 1) };
        assert_eq!(gb.tima(), 0);
        assert_eq!(gb.interrupt_flag() & Interrupt::Timer.mask() as u8, 0);

        unsafe { __gb_tick_timer(&mut gb, 3) };
        assert_eq!(gb.tima(), 0);
        assert_eq!(gb.interrupt_flag() & Interrupt::Timer.mask() as u8, 0);

        unsafe { __gb_tick_timer(&mut gb, 1) };
        assert_eq!(gb.tima(), 0x5a);
        assert_ne!(gb.interrupt_flag() & Interrupt::Timer.mask() as u8, 0);
    }
}

#[cfg(test)]
mod lcd_timing_tests {
    use super::*;

    fn halt_rom(_gb: &mut gb_s, address: u32) -> u8 {
        if address == 0x100 { 0x76 } else { 0 }
    }

    fn nop_rom(_gb: &mut gb_s, _address: u32) -> u8 {
        0
    }

    fn machine(
        rom: fn(&mut gb_s, u32) -> u8,
        ly: u8,
        mode: u8,
        lcd_count: u32,
        speed: u8,
    ) -> std::boxed::Box<gb_s> {
        let mut gb: std::boxed::Box<gb_s> = std::boxed::Box::new(unsafe { ::core::mem::zeroed() });
        gb.gb_rom_read = Some(rom);
        gb.cpu_reg.pc.reg = 0x100;
        gb.set_boot(1);
        gb.set_lcdc(LCDC_ENABLE as u8);
        gb.set_stat(mode);
        gb.set_ly(ly);
        gb.set_interrupt_enable(Interrupt::VBlank.mask() as u8);
        gb.counter.lcd_count = lcd_count;
        gb.cgb.cgbMode = u8::from(speed != 0);
        gb.cgb.doubleSpeed = speed;
        gb.flags.lcd_blank = true;
        gb
    }

    fn check_halted_lines(speed: u8) {
        for ly in [0u8, 142, 143] {
            for (mode, start) in [(2u8, 0), (3, 80), (0, 252), (2, 79), (3, 251), (0, 452)] {
                let mut gb = machine(halt_rom, ly, mode, start, speed);
                // SAFETY: this private machine fetches one HALT from the
                // immutable ROM and waits for its enabled VBlank interrupt.
                unsafe { __gb_step_cpu_x(&mut *gb) };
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
                    let mut gb = machine(nop_rom, ly, mode, start, speed);
                    // SAFETY: one NOP on an exclusively owned mapped machine.
                    unsafe { __gb_step_cpu_x(&mut *gb) };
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
