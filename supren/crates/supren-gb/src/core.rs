/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// C2Rust output from Walnut-CGB; see retained upstream MIT license files.
unsafe extern "C" {
    fn audio_read(address: uint16_t) -> uint8_t;
    fn audio_write(address: uint16_t, value: uint8_t);
}

unsafe extern "C" {
    fn minigb_apu_audio_callback(ctx: *mut minigb_apu_ctx, stream: *mut audio_sample_t);
    fn minigb_apu_audio_read(ctx: *mut minigb_apu_ctx, addr: uint16_t) -> uint8_t;
    fn minigb_apu_audio_write(ctx: *mut minigb_apu_ctx, addr: uint16_t, val: uint8_t);
    fn minigb_apu_audio_init(ctx: *mut minigb_apu_ctx);
}
pub type __int8_t = i8;
pub type __uint8_t = u8;
pub type __int16_t = i16;
pub type __uint16_t = u16;
pub type __int32_t = i32;
pub type __uint32_t = u32;
pub type __uint64_t = u64;
pub type __off_t = ::core::ffi::c_long;
pub type __off64_t = ::core::ffi::c_long;
pub type int8_t = __int8_t;
pub type int16_t = __int16_t;
pub type int32_t = __int32_t;
pub type uint8_t = __uint8_t;
pub type uint16_t = __uint16_t;
pub type uint32_t = __uint32_t;
pub type uint64_t = __uint64_t;
pub type int_fast16_t = ::core::ffi::c_long;
pub type uint_fast8_t = ::core::ffi::c_uchar;
pub type uint_fast16_t = ::core::ffi::c_ulong;
pub type uint_fast32_t = ::core::ffi::c_ulong;
pub type uintptr_t = usize;
pub type size_t = usize;
pub type audio_sample_t = int16_t;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct chan_len_ctr {
    pub load: uint8_t,
    pub enabled: uint8_t,
    pub counter: uint32_t,
    pub inc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct chan_vol_env {
    pub step: uint8_t,
    pub up: uint8_t,
    pub counter: uint32_t,
    pub inc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct chan_freq_sweep {
    pub rate: uint8_t,
    pub shift: uint8_t,
    pub down: uint8_t,
    pub freq: uint16_t,
    pub counter: uint32_t,
    pub inc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct chan {
    pub enabled: uint8_t,
    pub powered: uint8_t,
    pub on_left: uint8_t,
    pub on_right: uint8_t,
    pub volume: uint8_t,
    pub volume_init: uint8_t,
    pub freq: uint16_t,
    pub freq_counter: uint32_t,
    pub freq_inc: uint32_t,
    pub val: int32_t,
    pub len: chan_len_ctr,
    pub env: chan_vol_env,
    pub sweep: chan_freq_sweep,
    pub c2rust_unnamed: C2RustUnnamed,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed {
    pub square: C2RustUnnamed_2,
    pub noise: C2RustUnnamed_1,
    pub wave: C2RustUnnamed_0,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_0 {
    pub sample: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_1 {
    pub lfsr_reg: uint16_t,
    pub lfsr_wide: uint8_t,
    pub lfsr_div: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_2 {
    pub duty: uint8_t,
    pub duty_counter: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct minigb_apu_ctx {
    pub chans: [chan; 4],
    pub vol_l: int32_t,
    pub vol_r: int32_t,
    pub audio_mem: [uint8_t; 48],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct gb_s {
    pub gb_rom_read: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t) -> uint8_t>,
    pub gb_rom_read_16bit: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t) -> uint16_t>,
    pub gb_rom_read_32bit: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t) -> uint32_t>,
    pub gb_cart_ram_read: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t) -> uint8_t>,
    pub gb_cart_ram_write: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t, uint8_t) -> ()>,
    pub gb_error: Option<unsafe extern "C" fn(*mut gb_s, gb_error_e, uint16_t) -> ()>,
    pub gb_serial_tx: Option<unsafe extern "C" fn(*mut gb_s, uint8_t) -> ()>,
    pub gb_serial_rx: Option<unsafe extern "C" fn(*mut gb_s, *mut uint8_t) -> gb_serial_rx_ret_e>,
    pub gb_bootrom_read: Option<unsafe extern "C" fn(*mut gb_s, uint_fast16_t) -> uint8_t>,
    pub c2rust_unnamed: C2RustUnnamed_21,
    pub mbc: int8_t,
    pub cart_ram: uint8_t,
    pub num_rom_banks_mask: uint16_t,
    pub num_ram_banks: uint8_t,
    pub selected_rom_bank: uint16_t,
    pub cart_ram_bank: uint8_t,
    pub enable_cart_ram: uint8_t,
    pub cart_mode_select: uint8_t,
    pub rtc_latched: cart_rtc,
    pub rtc_real: cart_rtc,
    pub cpu_reg: cpu_registers_s,
    pub counter: count_s,
    pub wram: [uint8_t; 32768],
    pub vram: [uint8_t; 16384],
    pub oam: [uint8_t; 160],
    pub hram_io: [uint8_t; 256],
    pub display: C2RustUnnamed_7,
    pub cgb: C2RustUnnamed_6,
    pub direct: C2RustUnnamed_3,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_3 {
    #[bitfield(name = "interlace", ty = "bool", bits = "0..=0")]
    #[bitfield(name = "frame_skip", ty = "bool", bits = "1..=1")]
    pub interlace_frame_skip: [u8; 1],
    pub c2rust_unnamed: C2RustUnnamed_4,
    pub priv_0: *mut ::core::ffi::c_void,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_4 {
    pub joypad_bits: C2RustUnnamed_5,
    pub joypad: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_5 {
    #[bitfield(name = "a", ty = "bool", bits = "0..=0")]
    #[bitfield(name = "b", ty = "bool", bits = "1..=1")]
    #[bitfield(name = "select", ty = "bool", bits = "2..=2")]
    #[bitfield(name = "start", ty = "bool", bits = "3..=3")]
    #[bitfield(name = "right", ty = "bool", bits = "4..=4")]
    #[bitfield(name = "left", ty = "bool", bits = "5..=5")]
    #[bitfield(name = "up", ty = "bool", bits = "6..=6")]
    #[bitfield(name = "down", ty = "bool", bits = "7..=7")]
    pub a_b_select_start_right_left_up_down: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_6 {
    pub cgbMode: uint8_t,
    pub doubleSpeed: uint8_t,
    pub doubleSpeedPrep: uint8_t,
    pub wramBank: uint8_t,
    pub wramBankOffset: uint16_t,
    pub vramBank: uint8_t,
    pub vramBankOffset: uint16_t,
    pub fixPalette: [uint16_t; 64],
    pub OAMPalette: [uint8_t; 64],
    pub BGPalette: [uint8_t; 64],
    pub OAMPaletteID: uint8_t,
    pub BGPaletteID: uint8_t,
    pub OAMPaletteInc: uint8_t,
    pub BGPaletteInc: uint8_t,
    pub dmaActive: uint8_t,
    pub dmaMode: uint8_t,
    pub dmaSize: uint8_t,
    pub dmaSource: uint16_t,
    pub dmaDest: uint16_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_7 {
    pub lcd_draw_line: Option<unsafe extern "C" fn(*mut gb_s, *const uint8_t, uint_fast8_t) -> ()>,
    pub bg_palette: [uint8_t; 4],
    pub sp_palette: [uint8_t; 8],
    pub window_clear: uint8_t,
    pub WY: uint8_t,
    #[bitfield(name = "frame_skip_count", ty = "bool", bits = "0..=0")]
    #[bitfield(name = "interlace_count", ty = "bool", bits = "1..=1")]
    pub frame_skip_count_interlace_count: [u8; 1],
    #[bitfield(padding)]
    pub c2rust_padding: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct count_s {
    pub lcd_count: uint_fast16_t,
    pub div_count: uint_fast16_t,
    pub tima_count: uint_fast16_t,
    pub tima_reload_delay: uint8_t,
    pub tima_reload_cycle: uint8_t,
    pub ime_enable_delay: uint8_t,
    pub cpu_bus_timing: uint8_t,
    pub cpu_bus_cycles: uint_fast16_t,
    pub cpu_timer_cycles: uint_fast16_t,
    pub oam_dma_active: uint8_t,
    pub oam_dma_source: uint8_t,
    pub oam_dma_pending_source: uint8_t,
    pub oam_dma_delay: uint8_t,
    pub oam_dma_restart_delay: uint8_t,
    pub oam_dma_cycle: uint8_t,
    pub oam_dma_bus_read: uint8_t,
    pub oam_dma_index: uint_fast16_t,
    pub serial_count: uint_fast16_t,
    pub rtc_count: uint_fast32_t,
    pub lcd_off_count: uint_fast32_t,
}

unsafe fn __gb_timer_signal(gb: *mut gb_s, tac: uint8_t) -> bool {
    if tac & IO_TAC_ENABLE_MASK as uint8_t == 0 {
        return false;
    }
    let divider =
        ((*gb).hram_io[IO_DIV as usize] as uint16_t) << 8 | (*gb).counter.div_count as uint16_t;
    let bit = match tac & IO_TAC_RATE_MASK as uint8_t {
        0 => 9,
        1 => 3,
        2 => 5,
        _ => 7,
    };
    divider & (1 << bit) != 0
}

unsafe fn __gb_timer_cycles_until_edge(gb: *mut gb_s) -> uint_fast16_t {
    let tac = (*gb).hram_io[IO_TAC as usize];
    let period = [1024, 16, 64, 256][(tac & IO_TAC_RATE_MASK as uint8_t) as usize];
    let divider = ((*gb).hram_io[IO_DIV as usize] as uint_fast16_t) * 256 + (*gb).counter.div_count;
    period - divider % period
}

unsafe fn __gb_increment_tima(gb: *mut gb_s) {
    if (*gb).counter.tima_reload_delay != 0 {
        return;
    }
    (*gb).hram_io[IO_TIMA as usize] = (*gb).hram_io[IO_TIMA as usize].wrapping_add(1);
    if (*gb).hram_io[IO_TIMA as usize] == 0 {
        (*gb).counter.tima_reload_delay = 4;
    }
}

unsafe fn __gb_tick_timer(gb: *mut gb_s, cycles: uint_fast16_t) {
    let tac = (*gb).hram_io[IO_TAC as usize];
    for _ in 0..cycles {
        (*gb).counter.tima_reload_cycle = 0;
        if (*gb).counter.tima_reload_delay != 0 {
            (*gb).counter.tima_reload_delay -= 1;
            if (*gb).counter.tima_reload_delay == 0 {
                (*gb).hram_io[IO_TIMA as usize] = (*gb).hram_io[IO_TMA as usize];
                (*gb).hram_io[IO_IF as usize] |= TIMER_INTR as uint8_t;
                (*gb).counter.tima_reload_cycle = 1;
            }
        }

        let old_signal = __gb_timer_signal(gb, tac);
        (*gb).counter.div_count += 1;
        if (*gb).counter.div_count == DIV_CYCLES as uint_fast16_t {
            (*gb).counter.div_count = 0;
            (*gb).hram_io[IO_DIV as usize] = (*gb).hram_io[IO_DIV as usize].wrapping_add(1);
        }
        if old_signal && !__gb_timer_signal(gb, tac) {
            __gb_increment_tima(gb);
        }
    }
}

unsafe fn __gb_oam_dma_byte(gb: *mut gb_s) {
    (*gb).counter.oam_dma_cycle += 1;
    if (*gb).counter.oam_dma_cycle == 4 {
        (*gb).counter.oam_dma_cycle = 0;
        (*gb).counter.oam_dma_bus_read = 1;
        let source = ((*gb).counter.oam_dma_source as uint16_t) << 8;
        let value = __gb_read(
            gb,
            source.wrapping_add((*gb).counter.oam_dma_index as uint16_t),
        );
        (*gb).counter.oam_dma_bus_read = 0;
        (*gb).oam[(*gb).counter.oam_dma_index as usize] = value;
        (*gb).counter.oam_dma_index += 1;
        if (*gb).counter.oam_dma_index == OAM_SIZE as uint_fast16_t {
            (*gb).counter.oam_dma_active = 0;
        }
    }
}

unsafe fn __gb_tick_oam_dma(gb: *mut gb_s, cycles: uint_fast16_t) {
    for _ in 0..cycles {
        if (*gb).counter.oam_dma_restart_delay != 0 {
            __gb_oam_dma_byte(gb);
            (*gb).counter.oam_dma_restart_delay -= 1;
            if (*gb).counter.oam_dma_restart_delay == 0 {
                (*gb).counter.oam_dma_source = (*gb).counter.oam_dma_pending_source;
                (*gb).counter.oam_dma_index = 0;
                (*gb).counter.oam_dma_cycle = 0;
            }
        } else if (*gb).counter.oam_dma_delay != 0 {
            (*gb).counter.oam_dma_delay -= 1;
            if (*gb).counter.oam_dma_delay == 0 {
                (*gb).counter.oam_dma_source = (*gb).counter.oam_dma_pending_source;
                (*gb).counter.oam_dma_index = 0;
                (*gb).counter.oam_dma_cycle = 0;
                (*gb).counter.oam_dma_active = 1;
            }
        } else if (*gb).counter.oam_dma_active != 0 {
            __gb_oam_dma_byte(gb);
        }
    }
}

unsafe fn __gb_tick_cpu_bus(gb: *mut gb_s, cycles: uint_fast16_t) {
    if (*gb).counter.cpu_bus_timing != 0 && (*gb).counter.oam_dma_bus_read == 0 {
        __gb_tick_oam_dma(gb, cycles);
        (*gb).counter.cpu_bus_cycles += cycles;
    }
}

unsafe fn __gb_catch_up_cpu_timer(gb: *mut gb_s, cycles: uint_fast16_t) {
    if (*gb).counter.cpu_bus_timing == 0 {
        return;
    }
    let remaining = cycles.saturating_sub((*gb).counter.cpu_timer_cycles);
    __gb_tick_timer(gb, remaining);
    (*gb).counter.cpu_timer_cycles += remaining;
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct cpu_registers_s {
    pub f: C2RustUnnamed_18,
    pub a: uint8_t,
    pub bc: C2RustUnnamed_16,
    pub de: C2RustUnnamed_14,
    pub hl: C2RustUnnamed_12,
    pub sp: C2RustUnnamed_10,
    pub pc: C2RustUnnamed_8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_8 {
    pub bytes: C2RustUnnamed_9,
    pub reg: uint16_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_9 {
    pub c: uint8_t,
    pub p: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_10 {
    pub bytes: C2RustUnnamed_11,
    pub reg: uint16_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_11 {
    pub p: uint8_t,
    pub s: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_12 {
    pub bytes: C2RustUnnamed_13,
    pub reg: uint16_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_13 {
    pub l: uint8_t,
    pub h: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_14 {
    pub bytes: C2RustUnnamed_15,
    pub reg: uint16_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_15 {
    pub e: uint8_t,
    pub d: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_16 {
    pub bytes: C2RustUnnamed_17,
    pub reg: uint16_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_17 {
    pub c: uint8_t,
    pub b: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_18 {
    pub f_bits: C2RustUnnamed_19,
    pub reg: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_19 {
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "c", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "h", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "n", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "z", ty = "uint8_t", bits = "7..=7")]
    pub c2rust_unnamed_c_h_n_z: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union cart_rtc {
    pub reg: C2RustUnnamed_20,
    pub bytes: [uint8_t; 5],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_20 {
    pub sec: uint8_t,
    pub min: uint8_t,
    pub hour: uint8_t,
    pub yday: uint8_t,
    pub high: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_21 {
    #[bitfield(name = "gb_halt", ty = "bool", bits = "0..=0")]
    #[bitfield(name = "gb_ime", ty = "bool", bits = "1..=1")]
    #[bitfield(name = "gb_frame", ty = "bool", bits = "2..=2")]
    #[bitfield(name = "lcd_blank", ty = "bool", bits = "3..=3")]
    #[bitfield(name = "cart_is_mbc3O", ty = "bool", bits = "4..=4")]
    pub gb_halt_gb_ime_gb_frame_lcd_blank_cart_is_mbc3O: [u8; 1],
}
pub type gb_serial_rx_ret_e = ::core::ffi::c_uint;
pub const GB_SERIAL_RX_NO_CONNECTION: gb_serial_rx_ret_e = 1;
pub const GB_SERIAL_RX_SUCCESS: gb_serial_rx_ret_e = 0;
pub type gb_error_e = ::core::ffi::c_uint;
pub const GB_INVALID_MAX: gb_error_e = 5;
pub const GB_HALT_FOREVER: gb_error_e = 4;
pub const GB_INVALID_WRITE: gb_error_e = 3;
pub const GB_INVALID_READ: gb_error_e = 2;
pub const GB_INVALID_OPCODE: gb_error_e = 1;
pub const GB_UNKNOWN_ERROR: gb_error_e = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct tm {
    pub tm_sec: ::core::ffi::c_int,
    pub tm_min: ::core::ffi::c_int,
    pub tm_hour: ::core::ffi::c_int,
    pub tm_mday: ::core::ffi::c_int,
    pub tm_mon: ::core::ffi::c_int,
    pub tm_year: ::core::ffi::c_int,
    pub tm_wday: ::core::ffi::c_int,
    pub tm_yday: ::core::ffi::c_int,
    pub tm_isdst: ::core::ffi::c_int,
    pub tm_gmtoff: ::core::ffi::c_long,
    pub tm_zone: *const ::core::ffi::c_char,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct sprite_data {
    pub sprite_number: uint8_t,
    pub x: uint8_t,
}
pub type gb_init_error_e = ::core::ffi::c_uint;
pub const GB_INIT_INVALID_MAX: gb_init_error_e = 3;
pub const GB_INIT_INVALID_CHECKSUM: gb_init_error_e = 2;
pub const GB_INIT_CARTRIDGE_UNSUPPORTED: gb_init_error_e = 1;
pub const GB_INIT_NO_ERROR: gb_init_error_e = 0;
pub const INT_FAST16_MAX: ::core::ffi::c_long = ::core::ffi::c_long::MAX;
pub const SEEK_SET: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const SEEK_END: ::core::ffi::c_int = 2 as ::core::ffi::c_int;
pub const AUDIO_SAMPLE_RATE: ::core::ffi::c_int = 32768 as ::core::ffi::c_int;
pub const AUDIO_SAMPLES: ::core::ffi::c_uint =
    (AUDIO_SAMPLE_RATE as ::core::ffi::c_double / VERTICAL_SYNC) as ::core::ffi::c_uint;
pub const AUDIO_SAMPLES_TOTAL: ::core::ffi::c_uint =
    AUDIO_SAMPLES.wrapping_mul(2 as ::core::ffi::c_uint);
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const true_0: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const false_0: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const VBLANK_INTR: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;
pub const LCDC_INTR: ::core::ffi::c_int = 0x2 as ::core::ffi::c_int;
pub const TIMER_INTR: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;
pub const SERIAL_INTR: ::core::ffi::c_int = 0x8 as ::core::ffi::c_int;
pub const CONTROL_INTR: ::core::ffi::c_int = 0x10 as ::core::ffi::c_int;
pub const ANY_INTR: ::core::ffi::c_int = 0x1f as ::core::ffi::c_int;
pub const VRAM_SIZE: ::core::ffi::c_int = 0x4000 as ::core::ffi::c_int;
pub const OAM_SIZE: ::core::ffi::c_int = 0xa0 as ::core::ffi::c_int;
pub const VRAM_ADDR: ::core::ffi::c_int = 0x8000 as ::core::ffi::c_int;
pub const CART_RAM_ADDR: ::core::ffi::c_int = 0xa000 as ::core::ffi::c_int;
pub const WRAM_0_ADDR: ::core::ffi::c_int = 0xc000 as ::core::ffi::c_int;
pub const WRAM_1_ADDR: ::core::ffi::c_int = 0xd000 as ::core::ffi::c_int;
pub const ECHO_ADDR: ::core::ffi::c_int = 0xe000 as ::core::ffi::c_int;
pub const OAM_ADDR: ::core::ffi::c_int = 0xfe00 as ::core::ffi::c_int;
pub const UNUSED_ADDR: ::core::ffi::c_int = 0xfea0 as ::core::ffi::c_int;
pub const IO_ADDR: ::core::ffi::c_int = 0xff00 as ::core::ffi::c_int;
pub const HRAM_ADDR: ::core::ffi::c_int = 0xff80 as ::core::ffi::c_int;
pub const INTR_EN_ADDR: ::core::ffi::c_int = 0xffff as ::core::ffi::c_int;
pub const ROM_BANK_SIZE: ::core::ffi::c_int = 0x4000 as ::core::ffi::c_int;
pub const CRAM_BANK_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const DIV_CYCLES: ::core::ffi::c_int = 256 as ::core::ffi::c_int;
pub const SERIAL_CYCLES: ::core::ffi::c_int = 4096 as ::core::ffi::c_int;
pub const SERIAL_CYCLES_1KB: ::core::ffi::c_ulong =
    (SERIAL_CYCLES as ::core::ffi::c_ulong).wrapping_div(1 as ::core::ffi::c_ulong);
pub const SERIAL_CYCLES_32KB: ::core::ffi::c_ulong =
    (SERIAL_CYCLES as ::core::ffi::c_ulong).wrapping_div(32 as ::core::ffi::c_ulong);
pub const DMG_CLOCK_FREQ: ::core::ffi::c_double = 4194304.0f64;
pub const SCREEN_REFRESH_CYCLES: ::core::ffi::c_double = 70224.0f64;
pub const VERTICAL_SYNC: ::core::ffi::c_double = DMG_CLOCK_FREQ / SCREEN_REFRESH_CYCLES;
pub const RTC_CYCLES: uint_fast32_t = DMG_CLOCK_FREQ as uint_fast32_t;
pub const SERIAL_SC_TX_START: ::core::ffi::c_int = 0x80 as ::core::ffi::c_int;
pub const SERIAL_SC_CLOCK_SRC: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;
pub const STAT_LYC_INTR: ::core::ffi::c_int = 0x40 as ::core::ffi::c_int;
pub const STAT_MODE_2_INTR: ::core::ffi::c_int = 0x20 as ::core::ffi::c_int;
pub const STAT_MODE_1_INTR: ::core::ffi::c_int = 0x10 as ::core::ffi::c_int;
pub const STAT_MODE_0_INTR: ::core::ffi::c_int = 0x8 as ::core::ffi::c_int;
pub const STAT_LYC_COINC: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;
pub const STAT_MODE: ::core::ffi::c_int = 0x3 as ::core::ffi::c_int;
pub const STAT_USER_BITS: ::core::ffi::c_int = 0xf8 as ::core::ffi::c_int;
pub const LCDC_ENABLE: ::core::ffi::c_int = 0x80 as ::core::ffi::c_int;
pub const LCDC_WINDOW_MAP: ::core::ffi::c_int = 0x40 as ::core::ffi::c_int;
pub const LCDC_WINDOW_ENABLE: ::core::ffi::c_int = 0x20 as ::core::ffi::c_int;
pub const LCDC_TILE_SELECT: ::core::ffi::c_int = 0x10 as ::core::ffi::c_int;
pub const LCDC_BG_MAP: ::core::ffi::c_int = 0x8 as ::core::ffi::c_int;
pub const LCDC_OBJ_SIZE: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;
pub const LCDC_OBJ_ENABLE: ::core::ffi::c_int = 0x2 as ::core::ffi::c_int;
pub const LCDC_BG_ENABLE: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;
pub const LCD_VERT_LINES: ::core::ffi::c_int = 154 as ::core::ffi::c_int;
pub const LCD_WIDTH: ::core::ffi::c_int = 160 as ::core::ffi::c_int;
pub const LCD_HEIGHT: ::core::ffi::c_int = 144 as ::core::ffi::c_int;
pub const LCD_LINE_CYCLES: ::core::ffi::c_int = 456 as ::core::ffi::c_int;
pub const LCD_MODE0_HBLANK_MAX_DRUATION: ::core::ffi::c_int = 204 as ::core::ffi::c_int;
pub const LCD_MODE2_OAM_SCAN_DURATION: ::core::ffi::c_int = 80 as ::core::ffi::c_int;
pub const LCD_MODE3_LCD_DRAW_MIN_DURATION: ::core::ffi::c_int = 172 as ::core::ffi::c_int;
pub const LCD_FRAME_CYCLES: ::core::ffi::c_int = LCD_LINE_CYCLES * LCD_VERT_LINES;
pub const LCD_MODE2_OAM_SCAN_END: ::core::ffi::c_int = 80 as ::core::ffi::c_int;
pub const LCD_MODE3_LCD_DRAW_END: ::core::ffi::c_int =
    LCD_MODE2_OAM_SCAN_END + LCD_MODE3_LCD_DRAW_MIN_DURATION;
pub const VRAM_TILES_1: ::core::ffi::c_int = 0x8000 as ::core::ffi::c_int - VRAM_ADDR;
pub const VRAM_TILES_2: ::core::ffi::c_int = 0x8800 as ::core::ffi::c_int - VRAM_ADDR;
pub const VRAM_BMAP_1: ::core::ffi::c_int = 0x9800 as ::core::ffi::c_int - VRAM_ADDR;
pub const VRAM_BMAP_2: ::core::ffi::c_int = 0x9c00 as ::core::ffi::c_int - VRAM_ADDR;
pub const VBLANK_INTR_ADDR: ::core::ffi::c_int = 0x40 as ::core::ffi::c_int;
pub const LCDC_INTR_ADDR: ::core::ffi::c_int = 0x48 as ::core::ffi::c_int;
pub const TIMER_INTR_ADDR: ::core::ffi::c_int = 0x50 as ::core::ffi::c_int;
pub const SERIAL_INTR_ADDR: ::core::ffi::c_int = 0x58 as ::core::ffi::c_int;
pub const CONTROL_INTR_ADDR: ::core::ffi::c_int = 0x60 as ::core::ffi::c_int;
pub const NUM_SPRITES: ::core::ffi::c_int = 0x28 as ::core::ffi::c_int;
pub const MAX_SPRITES_LINE: ::core::ffi::c_int = 0xa as ::core::ffi::c_int;
pub const OBJ_PRIORITY: ::core::ffi::c_int = 0x80 as ::core::ffi::c_int;
pub const OBJ_FLIP_Y: ::core::ffi::c_int = 0x40 as ::core::ffi::c_int;
pub const OBJ_FLIP_X: ::core::ffi::c_int = 0x20 as ::core::ffi::c_int;
pub const OBJ_PALETTE: ::core::ffi::c_int = 0x10 as ::core::ffi::c_int;
pub const OBJ_BANK: ::core::ffi::c_int = 0x8 as ::core::ffi::c_int;
pub const OBJ_CGB_PALETTE: ::core::ffi::c_int = 0x7 as ::core::ffi::c_int;
pub const ROM_HEADER_CHECKSUM_LOC: ::core::ffi::c_int = 0x14d as ::core::ffi::c_int;
#[inline]
unsafe extern "C" fn bgr555_to_rgb565_accurate(mut c: uint16_t) -> uint16_t {
    let mut r: uint16_t = (c as ::core::ffi::c_int & 0x1f as ::core::ffi::c_int) as uint16_t;
    let mut g: uint16_t = (c as ::core::ffi::c_int >> 5 as ::core::ffi::c_int
        & 0x1f as ::core::ffi::c_int) as uint16_t;
    let mut b: uint16_t = (c as ::core::ffi::c_int >> 10 as ::core::ffi::c_int
        & 0x1f as ::core::ffi::c_int) as uint16_t;
    g = ((g as ::core::ffi::c_int) << 1 as ::core::ffi::c_int
        | g as ::core::ffi::c_int >> 4 as ::core::ffi::c_int) as uint16_t;
    return ((r as ::core::ffi::c_int) << 11 as ::core::ffi::c_int
        | (g as ::core::ffi::c_int) << 5 as ::core::ffi::c_int
        | b as ::core::ffi::c_int) as uint16_t;
}
pub const LCD_PALETTE_BG: ::core::ffi::c_int = 0x20 as ::core::ffi::c_int;
pub const IO_JOYP: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const IO_SB: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;
pub const IO_SC: ::core::ffi::c_int = 0x2 as ::core::ffi::c_int;
pub const IO_DIV: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;
pub const IO_TIMA: ::core::ffi::c_int = 0x5 as ::core::ffi::c_int;
pub const IO_TMA: ::core::ffi::c_int = 0x6 as ::core::ffi::c_int;
pub const IO_TAC: ::core::ffi::c_int = 0x7 as ::core::ffi::c_int;
pub const IO_IF: ::core::ffi::c_int = 0xf as ::core::ffi::c_int;
pub const IO_LCDC: ::core::ffi::c_int = 0x40 as ::core::ffi::c_int;
pub const IO_STAT: ::core::ffi::c_int = 0x41 as ::core::ffi::c_int;
pub const IO_SCY: ::core::ffi::c_int = 0x42 as ::core::ffi::c_int;
pub const IO_SCX: ::core::ffi::c_int = 0x43 as ::core::ffi::c_int;
pub const IO_LY: ::core::ffi::c_int = 0x44 as ::core::ffi::c_int;
pub const IO_LYC: ::core::ffi::c_int = 0x45 as ::core::ffi::c_int;
pub const IO_DMA: ::core::ffi::c_int = 0x46 as ::core::ffi::c_int;
pub const IO_BGP: ::core::ffi::c_int = 0x47 as ::core::ffi::c_int;
pub const IO_OBP0: ::core::ffi::c_int = 0x48 as ::core::ffi::c_int;
pub const IO_OBP1: ::core::ffi::c_int = 0x49 as ::core::ffi::c_int;
pub const IO_WY: ::core::ffi::c_int = 0x4a as ::core::ffi::c_int;
pub const IO_WX: ::core::ffi::c_int = 0x4b as ::core::ffi::c_int;
pub const IO_BOOT: ::core::ffi::c_int = 0x50 as ::core::ffi::c_int;
pub const IO_IE: ::core::ffi::c_int = 0xff as ::core::ffi::c_int;
pub const IO_TAC_RATE_MASK: ::core::ffi::c_int = 0x3 as ::core::ffi::c_int;
pub const IO_TAC_ENABLE_MASK: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;
pub const IO_STAT_MODE_HBLANK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const IO_STAT_MODE_VBLANK: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const IO_STAT_MODE_OAM_SCAN: ::core::ffi::c_int = 2 as ::core::ffi::c_int;
pub const IO_STAT_MODE_LCD_DRAW: ::core::ffi::c_int = 3 as ::core::ffi::c_int;
#[no_mangle]
pub unsafe extern "C" fn __gb_read16(mut gb: *mut gb_s, mut addr: uint16_t) -> uint16_t {
    #[cfg(test)]
    if let Some(value) = crate::sm83_test_bus::read16(addr) {
        return value;
    }
    's_195: {
        match addr as ::core::ffi::c_int >> 12 as ::core::ffi::c_int {
            0 => {
                if (*gb).hram_io[IO_BOOT as usize] as ::core::ffi::c_int == 0 as ::core::ffi::c_int
                    && (addr as ::core::ffi::c_int) < 0x100 as ::core::ffi::c_int
                {
                    return ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                        gb,
                        addr as uint_fast16_t,
                    ) as uint16_t as ::core::ffi::c_int
                        | ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint_fast16_t,
                        ) as uint16_t as ::core::ffi::c_int)
                            << 8 as ::core::ffi::c_int) as uint16_t;
                } else if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                    && (*gb).hram_io[IO_BOOT as usize] as ::core::ffi::c_int
                        == 0 as ::core::ffi::c_int
                    && addr as ::core::ffi::c_int >= 0x200 as ::core::ffi::c_int
                    && (addr as ::core::ffi::c_int) < 0x900 as ::core::ffi::c_int
                {
                    return ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                        gb,
                        addr as uint_fast16_t,
                    ) as uint16_t as ::core::ffi::c_int
                        | ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint_fast16_t,
                        ) as uint16_t as ::core::ffi::c_int)
                            << 8 as ::core::ffi::c_int) as uint16_t;
                }
            }
            1 | 2 | 3 => {}
            4 | 5 | 6 | 7 => {
                let mut bank_offset: uint32_t = (((*gb).selected_rom_bank as ::core::ffi::c_int
                    - 1 as ::core::ffi::c_int)
                    * ROM_BANK_SIZE) as uint32_t;
                return (*gb).gb_rom_read_16bit.expect("non-null function pointer")(
                    gb,
                    (addr as uint32_t).wrapping_add(bank_offset) as uint_fast32_t,
                );
            }
            8 | 9 => {
                let mut vram_base: *mut uint8_t = (&raw mut (*gb).vram as *mut uint8_t).offset(
                    (addr as ::core::ffi::c_int - (*gb).cgb.vramBankOffset as ::core::ffi::c_int)
                        as isize,
                ) as *mut uint8_t;
                if (addr as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    < 0xa000 as ::core::ffi::c_int
                {
                    if vram_base as uintptr_t & 1 as ::core::ffi::c_int as uintptr_t
                        == 0 as uintptr_t
                    {
                        return *(vram_base as *mut uint16_t);
                    } else {
                        return (*vram_base.offset(0 as ::core::ffi::c_int as isize) as uint16_t
                            as ::core::ffi::c_int
                            | (*vram_base.offset(1 as ::core::ffi::c_int as isize) as uint16_t
                                as ::core::ffi::c_int)
                                << 8 as ::core::ffi::c_int)
                            as uint16_t;
                    }
                }
                return *vram_base.offset(0 as ::core::ffi::c_int as isize) as uint16_t;
            }
            10 | 11 => {
                if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
                    && (*gb).cart_ram_bank as ::core::ffi::c_int >= 0x8 as ::core::ffi::c_int
                {
                    return ((*gb).rtc_latched.bytes[((*gb).cart_ram_bank as ::core::ffi::c_int
                        - 0x8 as ::core::ffi::c_int)
                        as usize] as ::core::ffi::c_int
                        | ((*gb).rtc_latched.bytes[((*gb).cart_ram_bank as ::core::ffi::c_int
                            - 0x8 as ::core::ffi::c_int
                            + 1 as ::core::ffi::c_int)
                            as usize] as uint16_t as ::core::ffi::c_int)
                            << 8 as ::core::ffi::c_int) as uint16_t;
                } else if (*gb).cart_ram as ::core::ffi::c_int != 0
                    && (*gb).enable_cart_ram as ::core::ffi::c_int != 0
                {
                    let mut offset: uint16_t = 0;
                    if (*gb).mbc as ::core::ffi::c_int == 2 as ::core::ffi::c_int {
                        offset =
                            (addr as ::core::ffi::c_int & 0x1ff as ::core::ffi::c_int) as uint16_t;
                    } else if ((*gb).cart_mode_select as ::core::ffi::c_int != 0
                        || (*gb).mbc as ::core::ffi::c_int != 1 as ::core::ffi::c_int)
                        && ((*gb).cart_ram_bank as ::core::ffi::c_int)
                            < (*gb).num_ram_banks as ::core::ffi::c_int
                    {
                        offset = (addr as ::core::ffi::c_int - CART_RAM_ADDR
                            + (*gb).cart_ram_bank as ::core::ffi::c_int * CRAM_BANK_SIZE)
                            as uint16_t;
                    } else {
                        offset = (addr as ::core::ffi::c_int - CART_RAM_ADDR) as uint16_t;
                    }
                    return ((*gb).gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        offset as uint_fast32_t,
                    ) as ::core::ffi::c_int
                        | ((*gb).gb_cart_ram_read.expect("non-null function pointer")(
                            gb,
                            (offset as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                                as uint_fast32_t,
                        ) as uint16_t as ::core::ffi::c_int)
                            << 8 as ::core::ffi::c_int) as uint16_t;
                }
                return 0xffff as uint16_t;
            }
            12 | 13 => {
                let mut wram_ptr: *mut uint8_t = if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                    && addr as ::core::ffi::c_int >= WRAM_1_ADDR
                {
                    (&raw mut (*gb).wram as *mut uint8_t).offset(
                        (addr as ::core::ffi::c_int
                            - (*gb).cgb.wramBankOffset as ::core::ffi::c_int)
                            as isize,
                    ) as *mut uint8_t
                } else {
                    (&raw mut (*gb).wram as *mut uint8_t)
                        .offset((addr as ::core::ffi::c_int - WRAM_0_ADDR) as isize)
                        as *mut uint8_t
                };
                if wram_ptr as uintptr_t & 1 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t {
                    return *(wram_ptr as *mut uint16_t);
                } else {
                    return (*wram_ptr.offset(0 as ::core::ffi::c_int as isize) as uint16_t
                        as ::core::ffi::c_int
                        | (*wram_ptr.offset(1 as ::core::ffi::c_int as isize) as uint16_t
                            as ::core::ffi::c_int)
                            << 8 as ::core::ffi::c_int) as uint16_t;
                }
            }
            14 => {
                let mut echo_ptr: *mut uint8_t = (&raw mut (*gb).wram as *mut uint8_t)
                    .offset((addr as ::core::ffi::c_int - ECHO_ADDR) as isize)
                    as *mut uint8_t;
                if echo_ptr as uintptr_t & 1 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t {
                    return *(echo_ptr as *mut uint16_t);
                } else {
                    return (*echo_ptr.offset(0 as ::core::ffi::c_int as isize) as uint16_t
                        as ::core::ffi::c_int
                        | (*echo_ptr.offset(1 as ::core::ffi::c_int as isize) as uint16_t
                            as ::core::ffi::c_int)
                            << 8 as ::core::ffi::c_int) as uint16_t;
                }
            }
            15 => {
                if (addr as ::core::ffi::c_int) < 0xfea0 as ::core::ffi::c_int {
                    let mut oam_ptr: *mut uint8_t = (&raw mut (*gb).oam as *mut uint8_t)
                        .offset((addr as ::core::ffi::c_int - OAM_ADDR) as isize)
                        as *mut uint8_t;
                    if oam_ptr as uintptr_t & 1 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t
                    {
                        return *(oam_ptr as *mut uint16_t);
                    } else {
                        return (*oam_ptr.offset(0 as ::core::ffi::c_int as isize) as uint16_t
                            as ::core::ffi::c_int
                            | (*oam_ptr.offset(1 as ::core::ffi::c_int as isize) as uint16_t
                                as ::core::ffi::c_int)
                                << 8 as ::core::ffi::c_int)
                            as uint16_t;
                    }
                } else if addr as ::core::ffi::c_int >= IO_ADDR {
                    if addr as ::core::ffi::c_int >= 0xff10 as ::core::ffi::c_int
                        && addr as ::core::ffi::c_int <= 0xff3f as ::core::ffi::c_int
                    {
                        let mut lo: uint8_t = audio_read(addr);
                        let mut hi: uint8_t = audio_read(
                            (addr as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t,
                        );
                        return (lo as ::core::ffi::c_int
                            | (hi as uint16_t as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                            as uint16_t;
                    }
                    return ((*gb).hram_io[(addr as ::core::ffi::c_int - IO_ADDR) as usize]
                        as uint16_t as ::core::ffi::c_int
                        | ((*gb).hram_io[(addr as ::core::ffi::c_int + 1 as ::core::ffi::c_int
                            - IO_ADDR) as usize] as uint16_t
                            as ::core::ffi::c_int)
                            << 8 as ::core::ffi::c_int) as uint16_t;
                } else {
                    return 0xffff as uint16_t;
                }
            }
            _ => {
                break 's_195;
            }
        }
        return (*gb).gb_rom_read_16bit.expect("non-null function pointer")(
            gb,
            addr as uint_fast32_t,
        );
    }
    (*gb).gb_error.expect("non-null function pointer")(gb, GB_INVALID_READ, addr);
    unreachable!();
}
#[no_mangle]
pub unsafe extern "C" fn __gb_read32(mut gb: *mut gb_s, mut addr: uint16_t) -> uint32_t {
    #[cfg(test)]
    if let Some(value) = crate::sm83_test_bus::read32(addr) {
        return value;
    }
    's_246: {
        match addr as ::core::ffi::c_int >> 12 as ::core::ffi::c_int {
            0 => {
                if (*gb).hram_io[IO_BOOT as usize] as ::core::ffi::c_int == 0 as ::core::ffi::c_int
                    && (addr as ::core::ffi::c_int) < 0x100 as ::core::ffi::c_int
                {
                    return (*gb).gb_bootrom_read.expect("non-null function pointer")(
                        gb,
                        addr as uint_fast16_t,
                    ) as uint32_t
                        | ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint_fast16_t,
                        ) as uint32_t)
                            << 8 as ::core::ffi::c_int
                        | ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as ::core::ffi::c_int + 2 as ::core::ffi::c_int) as uint_fast16_t,
                        ) as uint32_t)
                            << 16 as ::core::ffi::c_int
                        | ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as ::core::ffi::c_int + 3 as ::core::ffi::c_int) as uint_fast16_t,
                        ) as uint32_t)
                            << 24 as ::core::ffi::c_int;
                } else if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                    && (*gb).hram_io[IO_BOOT as usize] as ::core::ffi::c_int
                        == 0 as ::core::ffi::c_int
                    && addr as ::core::ffi::c_int >= 0x200 as ::core::ffi::c_int
                    && (addr as ::core::ffi::c_int) < 0x900 as ::core::ffi::c_int
                {
                    return (*gb).gb_bootrom_read.expect("non-null function pointer")(
                        gb,
                        addr as uint_fast16_t,
                    ) as uint32_t
                        | ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint_fast16_t,
                        ) as uint32_t)
                            << 8 as ::core::ffi::c_int
                        | ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as ::core::ffi::c_int + 2 as ::core::ffi::c_int) as uint_fast16_t,
                        ) as uint32_t)
                            << 16 as ::core::ffi::c_int
                        | ((*gb).gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as ::core::ffi::c_int + 3 as ::core::ffi::c_int) as uint_fast16_t,
                        ) as uint32_t)
                            << 24 as ::core::ffi::c_int;
                }
            }
            1 | 2 | 3 => {}
            4 | 5 | 6 | 7 => {
                let mut bank_offset: uint32_t = (((*gb).selected_rom_bank as ::core::ffi::c_int
                    - 1 as ::core::ffi::c_int)
                    * ROM_BANK_SIZE) as uint32_t;
                return (*gb).gb_rom_read_32bit.expect("non-null function pointer")(
                    gb,
                    (addr as uint32_t).wrapping_add(bank_offset) as uint_fast32_t,
                );
            }
            8 | 9 => {
                let mut p: *mut uint8_t = (&raw mut (*gb).vram as *mut uint8_t).offset(
                    (addr as ::core::ffi::c_int - (*gb).cgb.vramBankOffset as ::core::ffi::c_int)
                        as isize,
                ) as *mut uint8_t;
                if (addr as ::core::ffi::c_int + 3 as ::core::ffi::c_int)
                    < 0xa000 as ::core::ffi::c_int
                    && p as uintptr_t & 3 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t
                {
                    return *(p as *mut uint32_t);
                }
                return *p.offset(0 as ::core::ffi::c_int as isize) as uint32_t
                    | (*p.offset(1 as ::core::ffi::c_int as isize) as uint32_t)
                        << 8 as ::core::ffi::c_int
                    | (*p.offset(2 as ::core::ffi::c_int as isize) as uint32_t)
                        << 16 as ::core::ffi::c_int
                    | (*p.offset(3 as ::core::ffi::c_int as isize) as uint32_t)
                        << 24 as ::core::ffi::c_int;
            }
            10 | 11 => {
                if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
                    && (*gb).cart_ram_bank as ::core::ffi::c_int >= 0x8 as ::core::ffi::c_int
                {
                    let mut p_0: *const uint8_t = (&raw mut (*gb).rtc_latched.bytes as *mut uint8_t)
                        .offset(
                            ((*gb).cart_ram_bank as ::core::ffi::c_int - 0x8 as ::core::ffi::c_int)
                                as isize,
                        ) as *mut uint8_t;
                    return *p_0.offset(0 as ::core::ffi::c_int as isize) as uint32_t
                        | (*p_0.offset(1 as ::core::ffi::c_int as isize) as uint32_t)
                            << 8 as ::core::ffi::c_int
                        | (*p_0.offset(2 as ::core::ffi::c_int as isize) as uint32_t)
                            << 16 as ::core::ffi::c_int
                        | (*p_0.offset(3 as ::core::ffi::c_int as isize) as uint32_t)
                            << 24 as ::core::ffi::c_int;
                } else if (*gb).cart_ram as ::core::ffi::c_int != 0
                    && (*gb).enable_cart_ram as ::core::ffi::c_int != 0
                {
                    let mut offset: uint16_t = 0;
                    if (*gb).mbc as ::core::ffi::c_int == 2 as ::core::ffi::c_int {
                        addr =
                            (addr as ::core::ffi::c_int & 0x1ff as ::core::ffi::c_int) as uint16_t;
                        offset = addr;
                    } else if ((*gb).cart_mode_select as ::core::ffi::c_int != 0
                        || (*gb).mbc as ::core::ffi::c_int != 1 as ::core::ffi::c_int)
                        && ((*gb).cart_ram_bank as ::core::ffi::c_int)
                            < (*gb).num_ram_banks as ::core::ffi::c_int
                    {
                        offset = (addr as ::core::ffi::c_int - CART_RAM_ADDR
                            + (*gb).cart_ram_bank as ::core::ffi::c_int * CRAM_BANK_SIZE)
                            as uint16_t;
                    } else {
                        offset = (addr as ::core::ffi::c_int - CART_RAM_ADDR) as uint16_t;
                    }
                    return (*gb).gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        offset as uint_fast32_t,
                    ) as uint32_t
                        | ((*gb).gb_cart_ram_read.expect("non-null function pointer")(
                            gb,
                            (offset as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                                as uint_fast32_t,
                        ) as uint32_t)
                            << 8 as ::core::ffi::c_int
                        | ((*gb).gb_cart_ram_read.expect("non-null function pointer")(
                            gb,
                            (offset as ::core::ffi::c_int + 2 as ::core::ffi::c_int)
                                as uint_fast32_t,
                        ) as uint32_t)
                            << 16 as ::core::ffi::c_int
                        | ((*gb).gb_cart_ram_read.expect("non-null function pointer")(
                            gb,
                            (offset as ::core::ffi::c_int + 3 as ::core::ffi::c_int)
                                as uint_fast32_t,
                        ) as uint32_t)
                            << 24 as ::core::ffi::c_int;
                }
                return 0xffffffff as uint32_t;
            }
            12 | 13 => {
                if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                    && addr as ::core::ffi::c_int >= WRAM_1_ADDR
                {
                    let mut p_1: *mut uint8_t = (&raw mut (*gb).wram as *mut uint8_t).offset(
                        (addr as ::core::ffi::c_int
                            - (*gb).cgb.wramBankOffset as ::core::ffi::c_int)
                            as isize,
                    ) as *mut uint8_t;
                    if p_1 as uintptr_t & 3 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t {
                        return *(p_1 as *mut uint32_t);
                    }
                    return *p_1.offset(0 as ::core::ffi::c_int as isize) as uint32_t
                        | (*p_1.offset(1 as ::core::ffi::c_int as isize) as uint32_t)
                            << 8 as ::core::ffi::c_int
                        | (*p_1.offset(2 as ::core::ffi::c_int as isize) as uint32_t)
                            << 16 as ::core::ffi::c_int
                        | (*p_1.offset(3 as ::core::ffi::c_int as isize) as uint32_t)
                            << 24 as ::core::ffi::c_int;
                }
                let mut p_2: *mut uint8_t = (&raw mut (*gb).wram as *mut uint8_t)
                    .offset((addr as ::core::ffi::c_int - WRAM_0_ADDR) as isize)
                    as *mut uint8_t;
                if p_2 as uintptr_t & 3 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t {
                    return *(p_2 as *mut uint32_t);
                }
                return *p_2.offset(0 as ::core::ffi::c_int as isize) as uint32_t
                    | (*p_2.offset(1 as ::core::ffi::c_int as isize) as uint32_t)
                        << 8 as ::core::ffi::c_int
                    | (*p_2.offset(2 as ::core::ffi::c_int as isize) as uint32_t)
                        << 16 as ::core::ffi::c_int
                    | (*p_2.offset(3 as ::core::ffi::c_int as isize) as uint32_t)
                        << 24 as ::core::ffi::c_int;
            }
            14 => {
                let mut p_3: *mut uint8_t = (&raw mut (*gb).wram as *mut uint8_t)
                    .offset((addr as ::core::ffi::c_int - ECHO_ADDR) as isize)
                    as *mut uint8_t;
                if p_3 as uintptr_t & 3 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t {
                    return *(p_3 as *mut uint32_t);
                }
                return *p_3.offset(0 as ::core::ffi::c_int as isize) as uint32_t
                    | (*p_3.offset(1 as ::core::ffi::c_int as isize) as uint32_t)
                        << 8 as ::core::ffi::c_int
                    | (*p_3.offset(2 as ::core::ffi::c_int as isize) as uint32_t)
                        << 16 as ::core::ffi::c_int
                    | (*p_3.offset(3 as ::core::ffi::c_int as isize) as uint32_t)
                        << 24 as ::core::ffi::c_int;
            }
            15 => {
                if (addr as ::core::ffi::c_int) < 0xfea0 as ::core::ffi::c_int {
                    let mut p_4: *mut uint8_t = (&raw mut (*gb).oam as *mut uint8_t)
                        .offset((addr as ::core::ffi::c_int - OAM_ADDR) as isize)
                        as *mut uint8_t;
                    if p_4 as uintptr_t & 3 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t {
                        return *(p_4 as *mut uint32_t);
                    }
                    return *p_4.offset(0 as ::core::ffi::c_int as isize) as uint32_t
                        | (*p_4.offset(1 as ::core::ffi::c_int as isize) as uint32_t)
                            << 8 as ::core::ffi::c_int
                        | (*p_4.offset(2 as ::core::ffi::c_int as isize) as uint32_t)
                            << 16 as ::core::ffi::c_int
                        | (*p_4.offset(3 as ::core::ffi::c_int as isize) as uint32_t)
                            << 24 as ::core::ffi::c_int;
                } else if addr as ::core::ffi::c_int >= IO_ADDR {
                    if addr as ::core::ffi::c_int >= 0xff10 as ::core::ffi::c_int
                        && addr as ::core::ffi::c_int <= 0xff3f as ::core::ffi::c_int
                    {
                        let mut v: uint32_t = 0 as uint32_t;
                        let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
                        while i < 4 as ::core::ffi::c_int {
                            v |= (audio_read((addr as ::core::ffi::c_int + i) as uint16_t)
                                as uint32_t)
                                << 8 as ::core::ffi::c_int * i;
                            i += 1;
                        }
                        return v;
                    }
                    let mut p_5: *mut uint8_t = (&raw mut (*gb).hram_io as *mut uint8_t)
                        .offset((addr as ::core::ffi::c_int - IO_ADDR) as isize)
                        as *mut uint8_t;
                    if p_5 as uintptr_t & 3 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t {
                        return *(p_5 as *mut uint32_t);
                    }
                    return *p_5.offset(0 as ::core::ffi::c_int as isize) as uint32_t
                        | (*p_5.offset(1 as ::core::ffi::c_int as isize) as uint32_t)
                            << 8 as ::core::ffi::c_int
                        | (*p_5.offset(2 as ::core::ffi::c_int as isize) as uint32_t)
                            << 16 as ::core::ffi::c_int
                        | (*p_5.offset(3 as ::core::ffi::c_int as isize) as uint32_t)
                            << 24 as ::core::ffi::c_int;
                }
                return 0xffffffff as uint32_t;
            }
            _ => {
                break 's_246;
            }
        }
        return (*gb).gb_rom_read_32bit.expect("non-null function pointer")(
            gb,
            addr as uint_fast32_t,
        );
    }
    (*gb).gb_error.expect("non-null function pointer")(gb, GB_INVALID_READ, addr);
    unreachable!();
}
#[no_mangle]
pub unsafe extern "C" fn __gb_read(mut gb: *mut gb_s, mut addr: uint16_t) -> uint8_t {
    #[cfg(test)]
    if let Some(value) = crate::sm83_test_bus::read8(addr) {
        return value;
    }
    __gb_tick_cpu_bus(gb, 4);
    if addr >= 0xff04 && addr <= 0xff07 {
        __gb_catch_up_cpu_timer(gb, (*gb).counter.cpu_bus_cycles);
    }
    if (*gb).counter.oam_dma_active != 0
        && (*gb).counter.oam_dma_bus_read == 0
        && !(addr >= 0xff80 && addr < 0xffff)
        && addr != 0xff46
    {
        return 0xff;
    }
    let mut current_block_53: u64;
    match addr as ::core::ffi::c_int >> 12 as ::core::ffi::c_int {
        0 => {
            if (*gb).hram_io[IO_BOOT as usize] as ::core::ffi::c_int == 0 as ::core::ffi::c_int
                && (addr as ::core::ffi::c_int) < 0x100 as ::core::ffi::c_int
            {
                return (*gb).gb_bootrom_read.expect("non-null function pointer")(
                    gb,
                    addr as uint_fast16_t,
                );
            } else if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                && (*gb).hram_io[IO_BOOT as usize] as ::core::ffi::c_int == 0 as ::core::ffi::c_int
                && (addr as ::core::ffi::c_int) < 0x900 as ::core::ffi::c_int
                && addr as ::core::ffi::c_int >= 0x200 as ::core::ffi::c_int
            {
                return (*gb).gb_bootrom_read.expect("non-null function pointer")(
                    gb,
                    addr as uint_fast16_t,
                );
            }
            current_block_53 = 10748402505934506251;
        }
        1 | 2 | 3 => {
            current_block_53 = 10748402505934506251;
        }
        4 | 5 | 6 | 7 => {
            if (*gb).mbc as ::core::ffi::c_int == 1 as ::core::ffi::c_int
                && (*gb).cart_mode_select as ::core::ffi::c_int != 0
            {
                return (*gb).gb_rom_read.expect("non-null function pointer")(
                    gb,
                    (addr as ::core::ffi::c_int
                        + (((*gb).selected_rom_bank as ::core::ffi::c_int
                            & 0x1f as ::core::ffi::c_int)
                            - 1 as ::core::ffi::c_int)
                            * ROM_BANK_SIZE) as uint_fast32_t,
                );
            } else {
                return (*gb).gb_rom_read.expect("non-null function pointer")(
                    gb,
                    (addr as ::core::ffi::c_int
                        + ((*gb).selected_rom_bank as ::core::ffi::c_int - 1 as ::core::ffi::c_int)
                            * ROM_BANK_SIZE) as uint_fast32_t,
                );
            }
        }
        8 | 9 => {
            return (*gb).vram[(addr as ::core::ffi::c_int
                - (*gb).cgb.vramBankOffset as ::core::ffi::c_int)
                as usize];
        }
        10 | 11 => {
            if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
                && (*gb).cart_ram_bank as ::core::ffi::c_int >= 0x8 as ::core::ffi::c_int
            {
                return (*gb).rtc_latched.bytes[((*gb).cart_ram_bank as ::core::ffi::c_int
                    - 0x8 as ::core::ffi::c_int)
                    as usize];
            } else if (*gb).cart_ram as ::core::ffi::c_int != 0
                && (*gb).enable_cart_ram as ::core::ffi::c_int != 0
            {
                if (*gb).mbc as ::core::ffi::c_int == 2 as ::core::ffi::c_int {
                    addr = (addr as ::core::ffi::c_int & 0x1ff as ::core::ffi::c_int) as uint16_t;
                    return (*gb).gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        addr as uint_fast32_t,
                    );
                } else if ((*gb).cart_mode_select as ::core::ffi::c_int != 0
                    || (*gb).mbc as ::core::ffi::c_int != 1 as ::core::ffi::c_int)
                    && ((*gb).cart_ram_bank as ::core::ffi::c_int)
                        < (*gb).num_ram_banks as ::core::ffi::c_int
                {
                    return (*gb).gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        (addr as ::core::ffi::c_int - CART_RAM_ADDR
                            + (*gb).cart_ram_bank as ::core::ffi::c_int * CRAM_BANK_SIZE)
                            as uint_fast32_t,
                    );
                } else {
                    return (*gb).gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        (addr as ::core::ffi::c_int - CART_RAM_ADDR) as uint_fast32_t,
                    );
                }
            }
            return 0xff as uint8_t;
        }
        12 | 13 => {
            if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                && addr as ::core::ffi::c_int >= WRAM_1_ADDR
            {
                return (*gb).wram[(addr as ::core::ffi::c_int
                    - (*gb).cgb.wramBankOffset as ::core::ffi::c_int)
                    as usize];
            }
            return (*gb).wram[(addr as ::core::ffi::c_int - WRAM_0_ADDR) as usize];
        }
        14 => return (*gb).wram[(addr as ::core::ffi::c_int - ECHO_ADDR) as usize],
        15 => {
            if (addr as ::core::ffi::c_int) < OAM_ADDR {
                return (*gb).wram[(addr as ::core::ffi::c_int
                    - 0x2000 as ::core::ffi::c_int
                    - (*gb).cgb.wramBankOffset as ::core::ffi::c_int)
                    as usize];
            }
            if (addr as ::core::ffi::c_int) < UNUSED_ADDR {
                return (*gb).oam[(addr as ::core::ffi::c_int - OAM_ADDR) as usize];
            }
            if (addr as ::core::ffi::c_int) < IO_ADDR {
                return 0xff as uint8_t;
            }
            if addr as ::core::ffi::c_int >= 0xff10 as ::core::ffi::c_int
                && addr as ::core::ffi::c_int <= 0xff3f as ::core::ffi::c_int
            {
                return audio_read(addr);
            }
            match addr as ::core::ffi::c_int & 0xff as ::core::ffi::c_int {
                77 => {
                    return ((((*gb).cgb.doubleSpeed as ::core::ffi::c_int)
                        << 7 as ::core::ffi::c_int)
                        + (*gb).cgb.doubleSpeedPrep as ::core::ffi::c_int)
                        as uint8_t;
                }
                79 => {
                    return ((*gb).cgb.vramBank as ::core::ffi::c_int | 0xfe as ::core::ffi::c_int)
                        as uint8_t;
                }
                81 => {
                    return ((*gb).cgb.dmaSource as ::core::ffi::c_int >> 8 as ::core::ffi::c_int)
                        as uint8_t;
                }
                82 => {
                    return ((*gb).cgb.dmaSource as ::core::ffi::c_int & 0xf0 as ::core::ffi::c_int)
                        as uint8_t;
                }
                83 => {
                    return ((*gb).cgb.dmaDest as ::core::ffi::c_int >> 8 as ::core::ffi::c_int)
                        as uint8_t;
                }
                84 => {
                    return ((*gb).cgb.dmaDest as ::core::ffi::c_int & 0xf0 as ::core::ffi::c_int)
                        as uint8_t;
                }
                85 => {
                    return (((*gb).cgb.dmaActive as ::core::ffi::c_int) << 7 as ::core::ffi::c_int
                        | (*gb).cgb.dmaSize as ::core::ffi::c_int - 1 as ::core::ffi::c_int)
                        as uint8_t;
                }
                86 => return (*gb).hram_io[0x56 as ::core::ffi::c_int as usize],
                104 => {
                    return (((*gb).cgb.BGPaletteID as ::core::ffi::c_int
                        & 0x3f as ::core::ffi::c_int)
                        + (((*gb).cgb.BGPaletteInc as ::core::ffi::c_int)
                            << 7 as ::core::ffi::c_int)) as uint8_t;
                }
                105 => {
                    return (*gb).cgb.BGPalette[((*gb).cgb.BGPaletteID as ::core::ffi::c_int
                        & 0x3f as ::core::ffi::c_int)
                        as usize];
                }
                106 => {
                    return (((*gb).cgb.OAMPaletteID as ::core::ffi::c_int
                        & 0x3f as ::core::ffi::c_int)
                        + (((*gb).cgb.OAMPaletteInc as ::core::ffi::c_int)
                            << 7 as ::core::ffi::c_int)) as uint8_t;
                }
                107 => {
                    return (*gb).cgb.OAMPalette[((*gb).cgb.OAMPaletteID as ::core::ffi::c_int
                        & 0x3f as ::core::ffi::c_int)
                        as usize];
                }
                112 => return (*gb).cgb.wramBank,
                _ => {
                    if addr as ::core::ffi::c_int >= IO_ADDR {
                        return (*gb).hram_io[(addr as ::core::ffi::c_int - IO_ADDR) as usize];
                    }
                }
            }
            current_block_53 = 15004371738079956865;
        }
        _ => {
            current_block_53 = 15004371738079956865;
        }
    }
    match current_block_53 {
        15004371738079956865 => {}
        _ => {
            return (*gb).gb_rom_read.expect("non-null function pointer")(
                gb,
                addr as uint_fast32_t,
            );
        }
    }
    (*gb).gb_error.expect("non-null function pointer")(gb, GB_INVALID_READ, addr);
    unreachable!();
}
#[no_mangle]
pub unsafe extern "C" fn __gb_write(mut gb: *mut gb_s, mut addr: uint_fast16_t, mut val: uint8_t) {
    #[cfg(test)]
    if crate::sm83_test_bus::write8(addr as uint16_t, val) {
        return;
    }
    let timer_register_write = (0xff04..=0xff07).contains(&(addr as uint16_t));
    let tac_write = addr == 0xff07;
    let timer_write_after = if tac_write { 2 } else { 1 };
    __gb_tick_cpu_bus(
        gb,
        if tac_write {
            2
        } else if timer_register_write {
            3
        } else {
            4
        },
    );
    if timer_register_write {
        __gb_catch_up_cpu_timer(gb, (*gb).counter.cpu_bus_cycles);
    }
    if (*gb).counter.oam_dma_active != 0 && !(addr >= 0xff80 && addr < 0xffff) && addr != 0xff46 {
        if timer_register_write {
            __gb_tick_cpu_bus(gb, timer_write_after);
            __gb_catch_up_cpu_timer(gb, (*gb).counter.cpu_bus_cycles);
        }
        return;
    }
    's_951: {
        let mut current_block_234: u64;
        match addr >> 12 as ::core::ffi::c_int {
            0 | 1 => {
                if (*gb).mbc as ::core::ffi::c_int > 0 as ::core::ffi::c_int
                    && (*gb).mbc as ::core::ffi::c_int != 2 as ::core::ffi::c_int
                {
                    if (*gb).cart_ram != 0 {
                        (*gb).enable_cart_ram =
                            (val as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                                == 0xa as ::core::ffi::c_int)
                                as ::core::ffi::c_int as uint8_t;
                    }
                    return;
                }
                current_block_234 = 556394485185154027;
            }
            2 => {
                current_block_234 = 556394485185154027;
            }
            3 => {
                current_block_234 = 11390520168748211733;
            }
            4 | 5 => {
                if (*gb).mbc as ::core::ffi::c_int == 1 as ::core::ffi::c_int {
                    (*gb).cart_ram_bank =
                        (val as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
                    (*gb).selected_rom_bank =
                        ((val as ::core::ffi::c_int & 3 as ::core::ffi::c_int)
                            << 5 as ::core::ffi::c_int
                            | (*gb).selected_rom_bank as ::core::ffi::c_int
                                & 0x1f as ::core::ffi::c_int) as uint16_t;
                    (*gb).selected_rom_bank = ((*gb).selected_rom_bank as ::core::ffi::c_int
                        & (*gb).num_rom_banks_mask as ::core::ffi::c_int)
                        as uint16_t;
                } else if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int {
                    (*gb).cart_ram_bank = val;
                    if !(*gb).c2rust_unnamed.cart_is_mbc3O()
                        && ((*gb).cart_ram_bank as ::core::ffi::c_int) < 0x8 as ::core::ffi::c_int
                    {
                        (*gb).cart_ram_bank = ((*gb).cart_ram_bank as ::core::ffi::c_int
                            & 0x3 as ::core::ffi::c_int)
                            as uint8_t;
                    }
                } else if (*gb).mbc as ::core::ffi::c_int == 5 as ::core::ffi::c_int {
                    (*gb).cart_ram_bank =
                        (val as ::core::ffi::c_int & 0xf as ::core::ffi::c_int) as uint8_t;
                }
                return;
            }
            6 | 7 => {
                val = (val as ::core::ffi::c_int & 1 as ::core::ffi::c_int) as uint8_t;
                if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
                    && val as ::core::ffi::c_int != 0
                    && (*gb).cart_mode_select as ::core::ffi::c_int == 0 as ::core::ffi::c_int
                {
                    ::core::ptr::copy_nonoverlapping(
                        &raw mut (*gb).rtc_real.bytes as *const uint8_t,
                        &raw mut (*gb).rtc_latched.bytes as *mut uint8_t,
                        ::core::mem::size_of::<[uint8_t; 5]>(),
                    );
                }
                (*gb).cart_mode_select = val;
                return;
            }
            8 | 9 => {
                (*gb).vram[addr.wrapping_sub((*gb).cgb.vramBankOffset as uint_fast16_t) as usize] =
                    val;
                return;
            }
            10 | 11 => {
                if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
                    && (*gb).cart_ram_bank as ::core::ffi::c_int >= 0x8 as ::core::ffi::c_int
                {
                    let rtc_reg_mask: [uint8_t; 5] = [
                        0x3f as ::core::ffi::c_int as uint8_t,
                        0x3f as ::core::ffi::c_int as uint8_t,
                        0x1f as ::core::ffi::c_int as uint8_t,
                        0xff as ::core::ffi::c_int as uint8_t,
                        0xc1 as ::core::ffi::c_int as uint8_t,
                    ];
                    let mut reg: uint8_t = ((*gb).cart_ram_bank as ::core::ffi::c_int
                        - 0x8 as ::core::ffi::c_int)
                        as uint8_t;
                    (*gb).rtc_real.bytes[reg as usize] = (val as ::core::ffi::c_int
                        & rtc_reg_mask[reg as usize] as ::core::ffi::c_int)
                        as uint8_t;
                } else if (*gb).cart_ram as ::core::ffi::c_int != 0
                    && (*gb).enable_cart_ram as ::core::ffi::c_int != 0
                {
                    if (*gb).mbc as ::core::ffi::c_int == 2 as ::core::ffi::c_int {
                        addr &= 0x1ff as uint_fast16_t;
                        val = (val as ::core::ffi::c_int & 0xf as ::core::ffi::c_int) as uint8_t;
                        val = (val as ::core::ffi::c_int | 0xf0 as ::core::ffi::c_int) as uint8_t;
                        (*gb).gb_cart_ram_write.expect("non-null function pointer")(
                            gb,
                            addr as uint_fast32_t,
                            val,
                        );
                    } else if ((*gb).mbc as ::core::ffi::c_int == 1 as ::core::ffi::c_int
                        && (*gb).cart_mode_select as ::core::ffi::c_int != 0
                        || (*gb).mbc as ::core::ffi::c_int != 1 as ::core::ffi::c_int)
                        && ((*gb).cart_ram_bank as ::core::ffi::c_int)
                            < (*gb).num_ram_banks as ::core::ffi::c_int
                    {
                        (*gb).gb_cart_ram_write.expect("non-null function pointer")(
                            gb,
                            (addr as uint_fast32_t)
                                .wrapping_sub(CART_RAM_ADDR as uint_fast32_t)
                                .wrapping_add(
                                    ((*gb).cart_ram_bank as ::core::ffi::c_int * CRAM_BANK_SIZE)
                                        as uint_fast32_t,
                                ),
                            val,
                        );
                    } else if (*gb).num_ram_banks != 0 {
                        (*gb).gb_cart_ram_write.expect("non-null function pointer")(
                            gb,
                            (addr as uint_fast32_t).wrapping_sub(CART_RAM_ADDR as uint_fast32_t),
                            val,
                        );
                    }
                }
                return;
            }
            12 => {
                (*gb).wram[addr.wrapping_sub(WRAM_0_ADDR as uint_fast16_t) as usize] = val;
                return;
            }
            13 => {
                (*gb).wram[addr.wrapping_sub((*gb).cgb.wramBankOffset as uint_fast16_t) as usize] =
                    val;
                return;
            }
            14 => {
                (*gb).wram[addr.wrapping_sub(ECHO_ADDR as uint_fast16_t) as usize] = val;
                return;
            }
            15 => {
                if addr < OAM_ADDR as uint_fast16_t {
                    (*gb).wram[addr
                        .wrapping_sub(0x2000 as uint_fast16_t)
                        .wrapping_sub((*gb).cgb.wramBankOffset as uint_fast16_t)
                        as usize] = val;
                    return;
                }
                if addr < UNUSED_ADDR as uint_fast16_t {
                    (*gb).oam[addr.wrapping_sub(OAM_ADDR as uint_fast16_t) as usize] = val;
                    return;
                }
                if addr < IO_ADDR as uint_fast16_t {
                    return;
                }
                if HRAM_ADDR as uint_fast16_t <= addr && addr < INTR_EN_ADDR as uint_fast16_t {
                    (*gb).hram_io[addr.wrapping_sub(IO_ADDR as uint_fast16_t) as usize] = val;
                    return;
                }
                if addr >= 0xff10 as uint_fast16_t && addr <= 0xff3f as uint_fast16_t {
                    audio_write(addr as uint16_t, val);
                    return;
                }
                match addr & 0xff as uint_fast16_t {
                    0 => {
                        (*gb).hram_io[IO_JOYP as usize] = val;
                        if (*gb).hram_io[IO_JOYP as usize] as ::core::ffi::c_int
                            & 0x10 as ::core::ffi::c_int
                            == 0 as ::core::ffi::c_int
                        {
                            (*gb).hram_io[IO_JOYP as usize] = ((*gb).hram_io[IO_JOYP as usize]
                                as ::core::ffi::c_int
                                | (*gb).direct.c2rust_unnamed.joypad as ::core::ffi::c_int
                                    >> 4 as ::core::ffi::c_int)
                                as uint8_t;
                        } else {
                            (*gb).hram_io[IO_JOYP as usize] = ((*gb).hram_io[IO_JOYP as usize]
                                as ::core::ffi::c_int
                                | (*gb).direct.c2rust_unnamed.joypad as ::core::ffi::c_int
                                    & 0xf as ::core::ffi::c_int)
                                as uint8_t;
                        }
                        return;
                    }
                    1 => {
                        (*gb).hram_io[IO_SB as usize] = val;
                        return;
                    }
                    2 => {
                        (*gb).hram_io[IO_SC as usize] = val;
                        return;
                    }
                    4 => {
                        let tac = (*gb).hram_io[IO_TAC as usize];
                        if __gb_timer_signal(gb, tac) {
                            __gb_increment_tima(gb);
                        }
                        (*gb).hram_io[IO_DIV as usize] = 0 as uint8_t;
                        (*gb).counter.div_count = 0 as uint_fast16_t;
                        (*gb).counter.tima_count = 0 as uint_fast16_t;
                        __gb_tick_cpu_bus(gb, timer_write_after);
                        __gb_catch_up_cpu_timer(gb, (*gb).counter.cpu_bus_cycles);
                        return;
                    }
                    5 => {
                        if (*gb).counter.tima_reload_delay == 1
                            || (*gb).counter.cpu_bus_timing != 0
                                && (*gb).counter.tima_reload_cycle != 0
                        {
                            __gb_tick_cpu_bus(gb, timer_write_after);
                            __gb_catch_up_cpu_timer(gb, (*gb).counter.cpu_bus_cycles);
                            return;
                        }
                        (*gb).counter.tima_reload_delay = 0;
                        (*gb).hram_io[IO_TIMA as usize] = val;
                        __gb_tick_cpu_bus(gb, timer_write_after);
                        __gb_catch_up_cpu_timer(gb, (*gb).counter.cpu_bus_cycles);
                        return;
                    }
                    6 => {
                        (*gb).hram_io[IO_TMA as usize] = val;
                        if (*gb).counter.tima_reload_delay == 1
                            || (*gb).counter.cpu_bus_timing != 0
                                && (*gb).counter.tima_reload_cycle != 0
                        {
                            (*gb).hram_io[IO_TIMA as usize] = val;
                        }
                        __gb_tick_cpu_bus(gb, timer_write_after);
                        __gb_catch_up_cpu_timer(gb, (*gb).counter.cpu_bus_cycles);
                        return;
                    }
                    7 => {
                        let old_tac = (*gb).hram_io[IO_TAC as usize];
                        if __gb_timer_signal(gb, old_tac) && !__gb_timer_signal(gb, val) {
                            __gb_increment_tima(gb);
                        }
                        (*gb).hram_io[IO_TAC as usize] = val;
                        __gb_tick_cpu_bus(gb, 1);
                        __gb_catch_up_cpu_timer(gb, (*gb).counter.cpu_bus_cycles);
                        return;
                    }
                    15 => {
                        (*gb).hram_io[IO_IF as usize] =
                            (val as ::core::ffi::c_int | 0xe0 as ::core::ffi::c_int) as uint8_t;
                        return;
                    }
                    64 => {
                        let mut lcd_enabled: uint8_t = 0;
                        lcd_enabled = ((*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int
                            & LCDC_ENABLE) as uint8_t;
                        (*gb).hram_io[IO_LCDC as usize] = val;
                        if lcd_enabled == 0 && val as ::core::ffi::c_int & LCDC_ENABLE != 0 {
                            (*gb).c2rust_unnamed.set_lcd_blank((true_0 != 0) as bool);
                        } else if lcd_enabled as ::core::ffi::c_int != 0
                            && val as ::core::ffi::c_int & LCDC_ENABLE == 0
                        {
                            (*gb).hram_io[IO_STAT as usize] =
                                ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                                    | IO_STAT_MODE_HBLANK)
                                    as uint8_t;
                            (*gb).hram_io[IO_LY as usize] = 0 as uint8_t;
                            (*gb).counter.lcd_off_count = ((*gb).counter.lcd_off_count
                                as ::core::ffi::c_ulong)
                                .wrapping_add((*gb).counter.lcd_count as ::core::ffi::c_ulong)
                                as uint_fast32_t
                                as uint_fast32_t;
                            (*gb).counter.lcd_count = 0 as uint_fast16_t;
                        }
                        return;
                    }
                    65 => {
                        (*gb).hram_io[IO_STAT as usize] = (val as ::core::ffi::c_int
                            & STAT_USER_BITS
                            | (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                            | 0x80 as ::core::ffi::c_int)
                            as uint8_t;
                        return;
                    }
                    66 => {
                        (*gb).hram_io[IO_SCY as usize] = val;
                        return;
                    }
                    67 => {
                        (*gb).hram_io[IO_SCX as usize] = val;
                        return;
                    }
                    69 => {
                        (*gb).hram_io[IO_LYC as usize] = val;
                        return;
                    }
                    70 => {
                        let mut dma_addr = (val as uint16_t) << 8;
                        if (*gb).cgb.cgbMode == 0 && val >= 0xe0 {
                            dma_addr &= 0xdfff;
                        }
                        (*gb).hram_io[IO_DMA as usize] = val;
                        (*gb).counter.oam_dma_pending_source = (dma_addr >> 8) as uint8_t;
                        if (*gb).counter.oam_dma_active != 0 {
                            (*gb).counter.oam_dma_restart_delay = 8;
                        } else {
                            (*gb).counter.oam_dma_delay = 8;
                        }
                        return;
                    }
                    71 => {
                        (*gb).hram_io[IO_BGP as usize] = val;
                        (*gb).display.bg_palette[0 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_BGP as usize] as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.bg_palette[1 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_BGP as usize] as ::core::ffi::c_int
                                >> 2 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.bg_palette[2 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_BGP as usize] as ::core::ffi::c_int
                                >> 4 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.bg_palette[3 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_BGP as usize] as ::core::ffi::c_int
                                >> 6 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        return;
                    }
                    72 => {
                        (*gb).hram_io[IO_OBP0 as usize] = val;
                        (*gb).display.sp_palette[0 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_OBP0 as usize] as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.sp_palette[1 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_OBP0 as usize] as ::core::ffi::c_int
                                >> 2 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.sp_palette[2 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_OBP0 as usize] as ::core::ffi::c_int
                                >> 4 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.sp_palette[3 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_OBP0 as usize] as ::core::ffi::c_int
                                >> 6 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        return;
                    }
                    73 => {
                        (*gb).hram_io[IO_OBP1 as usize] = val;
                        (*gb).display.sp_palette[4 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_OBP1 as usize] as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.sp_palette[5 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_OBP1 as usize] as ::core::ffi::c_int
                                >> 2 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.sp_palette[6 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_OBP1 as usize] as ::core::ffi::c_int
                                >> 4 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        (*gb).display.sp_palette[7 as ::core::ffi::c_int as usize] =
                            ((*gb).hram_io[IO_OBP1 as usize] as ::core::ffi::c_int
                                >> 6 as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int) as uint8_t;
                        return;
                    }
                    74 => {
                        (*gb).hram_io[IO_WY as usize] = val;
                        return;
                    }
                    75 => {
                        (*gb).hram_io[IO_WX as usize] = val;
                        return;
                    }
                    77 => {
                        (*gb).cgb.doubleSpeedPrep =
                            (val as ::core::ffi::c_int & 1 as ::core::ffi::c_int) as uint8_t;
                        return;
                    }
                    79 => {
                        (*gb).cgb.vramBank =
                            (val as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t;
                        if (*gb).cgb.cgbMode != 0 {
                            (*gb).cgb.vramBankOffset = (VRAM_ADDR
                                - (((*gb).cgb.vramBank as ::core::ffi::c_int)
                                    << 13 as ::core::ffi::c_int))
                                as uint16_t;
                        }
                        return;
                    }
                    80 => {
                        (*gb).hram_io[IO_BOOT as usize] = 0x1 as uint8_t;
                        return;
                    }
                    81 => {
                        (*gb).cgb.dmaSource = (((*gb).cgb.dmaSource as ::core::ffi::c_int
                            & 0xff as ::core::ffi::c_int)
                            + ((val as ::core::ffi::c_int) << 8 as ::core::ffi::c_int))
                            as uint16_t;
                        return;
                    }
                    82 => {
                        (*gb).cgb.dmaSource = (((*gb).cgb.dmaSource as ::core::ffi::c_int
                            & 0xff00 as ::core::ffi::c_int)
                            + val as ::core::ffi::c_int)
                            as uint16_t;
                        return;
                    }
                    83 => {
                        (*gb).cgb.dmaDest = (((*gb).cgb.dmaDest as ::core::ffi::c_int
                            & 0xff as ::core::ffi::c_int)
                            + ((val as ::core::ffi::c_int) << 8 as ::core::ffi::c_int))
                            as uint16_t;
                        return;
                    }
                    84 => {
                        (*gb).cgb.dmaDest = (((*gb).cgb.dmaDest as ::core::ffi::c_int
                            & 0xff00 as ::core::ffi::c_int)
                            + val as ::core::ffi::c_int)
                            as uint16_t;
                        return;
                    }
                    85 => {
                        (*gb).cgb.dmaSize =
                            ((val as ::core::ffi::c_int & 0x7f as ::core::ffi::c_int)
                                + 1 as ::core::ffi::c_int) as uint8_t;
                        (*gb).cgb.dmaMode =
                            (val as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t;
                        if (*gb).cgb.dmaActive != 0 {
                            if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                                && (*gb).cgb.dmaMode == 0
                            {
                                let mut src: uint16_t = ((*gb).cgb.dmaSource as ::core::ffi::c_int
                                    & 0xfff0 as ::core::ffi::c_int)
                                    as uint16_t;
                                let mut dst: uint16_t = ((*gb).cgb.dmaDest as ::core::ffi::c_int
                                    & 0x1ff0 as ::core::ffi::c_int
                                    | 0x8000 as ::core::ffi::c_int)
                                    as uint16_t;
                                let mut count: uint16_t = (((*gb).cgb.dmaSize
                                    as ::core::ffi::c_int)
                                    << 4 as ::core::ffi::c_int)
                                    as uint16_t;
                                let mut i_0: uint16_t = 0 as uint16_t;
                                while (i_0 as ::core::ffi::c_int) < count as ::core::ffi::c_int {
                                    let mut val32: uint32_t = __gb_read32(
                                        gb,
                                        (src as ::core::ffi::c_int + i_0 as ::core::ffi::c_int)
                                            as uint16_t,
                                    );
                                    __gb_write32(
                                        gb,
                                        (dst as ::core::ffi::c_int + i_0 as ::core::ffi::c_int)
                                            as uint16_t,
                                        val32,
                                    );
                                    i_0 = (i_0 as ::core::ffi::c_int + 4 as ::core::ffi::c_int)
                                        as uint16_t;
                                }
                                (*gb).cgb.dmaSource = ((*gb).cgb.dmaSource as ::core::ffi::c_int
                                    + count as ::core::ffi::c_int)
                                    as uint16_t;
                                (*gb).cgb.dmaDest = ((*gb).cgb.dmaDest as ::core::ffi::c_int
                                    + count as ::core::ffi::c_int)
                                    as uint16_t;
                                (*gb).cgb.dmaSize = 0 as uint8_t;
                            }
                        }
                        (*gb).cgb.dmaActive = ((*gb).cgb.dmaMode as ::core::ffi::c_int
                            ^ 1 as ::core::ffi::c_int)
                            as uint8_t;
                        return;
                    }
                    86 => {
                        (*gb).hram_io[0x56 as ::core::ffi::c_int as usize] = val;
                        return;
                    }
                    104 => {
                        (*gb).cgb.BGPaletteID =
                            (val as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int) as uint8_t;
                        (*gb).cgb.BGPaletteInc =
                            (val as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t;
                        return;
                    }
                    105 => {
                        (*gb).cgb.BGPalette[((*gb).cgb.BGPaletteID as ::core::ffi::c_int
                            & 0x3f as ::core::ffi::c_int)
                            as usize] = val;
                        (*gb).cgb.fixPalette[(((*gb).cgb.BGPaletteID as ::core::ffi::c_int
                            & 0x3e as ::core::ffi::c_int)
                            >> 1 as ::core::ffi::c_int)
                            as usize] = bgr555_to_rgb565_accurate(
                            (((*gb).cgb.BGPalette[(((*gb).cgb.BGPaletteID as ::core::ffi::c_int
                                & 0x3e as ::core::ffi::c_int)
                                + 1 as ::core::ffi::c_int)
                                as usize] as ::core::ffi::c_int)
                                << 8 as ::core::ffi::c_int
                                | (*gb).cgb.BGPalette[((*gb).cgb.BGPaletteID as ::core::ffi::c_int
                                    & 0x3e as ::core::ffi::c_int)
                                    as usize]
                                    as ::core::ffi::c_int) as uint16_t,
                        );
                        if (*gb).cgb.BGPaletteInc != 0 {
                            (*gb).cgb.BGPaletteID = (*gb).cgb.BGPaletteID.wrapping_add(1);
                            (*gb).cgb.BGPaletteID = ((*gb).cgb.BGPaletteID as ::core::ffi::c_int
                                & 0x3f as ::core::ffi::c_int)
                                as uint8_t;
                        }
                        return;
                    }
                    106 => {
                        (*gb).cgb.OAMPaletteID =
                            (val as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int) as uint8_t;
                        (*gb).cgb.OAMPaletteInc =
                            (val as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t;
                        return;
                    }
                    107 => {
                        (*gb).cgb.OAMPalette[((*gb).cgb.OAMPaletteID as ::core::ffi::c_int
                            & 0x3f as ::core::ffi::c_int)
                            as usize] = val;
                        (*gb).cgb.fixPalette[(0x20 as ::core::ffi::c_int
                            + (((*gb).cgb.OAMPaletteID as ::core::ffi::c_int
                                & 0x3e as ::core::ffi::c_int)
                                >> 1 as ::core::ffi::c_int))
                            as usize] = bgr555_to_rgb565_accurate(
                            ((((*gb).cgb.OAMPalette[(((*gb).cgb.OAMPaletteID as ::core::ffi::c_int
                                & 0x3e as ::core::ffi::c_int)
                                + 1 as ::core::ffi::c_int)
                                as usize] as ::core::ffi::c_int)
                                << 8 as ::core::ffi::c_int)
                                + (*gb).cgb.OAMPalette[((*gb).cgb.OAMPaletteID
                                    as ::core::ffi::c_int
                                    & 0x3e as ::core::ffi::c_int)
                                    as usize]
                                    as ::core::ffi::c_int) as uint16_t,
                        );
                        if (*gb).cgb.OAMPaletteInc != 0 {
                            (*gb).cgb.OAMPaletteID = (*gb).cgb.OAMPaletteID.wrapping_add(1);
                            (*gb).cgb.OAMPaletteID = ((*gb).cgb.OAMPaletteID as ::core::ffi::c_int
                                & 0x3f as ::core::ffi::c_int)
                                as uint8_t;
                        }
                        return;
                    }
                    112 => {
                        (*gb).cgb.wramBank = val;
                        (*gb).cgb.wramBankOffset = (WRAM_1_ADDR
                            - ((1 as ::core::ffi::c_int) << 12 as ::core::ffi::c_int))
                            as uint16_t;
                        if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                            && (*gb).cgb.wramBank as ::core::ffi::c_int & 7 as ::core::ffi::c_int
                                > 0 as ::core::ffi::c_int
                        {
                            (*gb).cgb.wramBankOffset = (WRAM_1_ADDR
                                - (((*gb).cgb.wramBank as ::core::ffi::c_int
                                    & 7 as ::core::ffi::c_int)
                                    << 12 as ::core::ffi::c_int))
                                as uint16_t;
                        }
                        return;
                    }
                    255 => {
                        (*gb).hram_io[IO_IE as usize] = val;
                        return;
                    }
                    _ => {}
                }
                current_block_234 = 7256998052328658819;
            }
            _ => {
                current_block_234 = 7256998052328658819;
            }
        }
        match current_block_234 {
            556394485185154027 => {
                if (*gb).mbc as ::core::ffi::c_int == 5 as ::core::ffi::c_int {
                    (*gb).selected_rom_bank = ((*gb).selected_rom_bank as ::core::ffi::c_int
                        & 0x100 as ::core::ffi::c_int
                        | val as ::core::ffi::c_int)
                        as uint16_t;
                    (*gb).selected_rom_bank = ((*gb).selected_rom_bank as ::core::ffi::c_int
                        & (*gb).num_rom_banks_mask as ::core::ffi::c_int)
                        as uint16_t;
                    return;
                }
            }
            7256998052328658819 => {
                break 's_951;
            }
            _ => {}
        }
        if (*gb).mbc as ::core::ffi::c_int == 1 as ::core::ffi::c_int {
            (*gb).selected_rom_bank = (val as ::core::ffi::c_int & 0x1f as ::core::ffi::c_int
                | (*gb).selected_rom_bank as ::core::ffi::c_int & 0x60 as ::core::ffi::c_int)
                as uint16_t;
            if (*gb).selected_rom_bank as ::core::ffi::c_int & 0x1f as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int
            {
                (*gb).selected_rom_bank = (*gb).selected_rom_bank.wrapping_add(1);
            }
        } else if (*gb).mbc as ::core::ffi::c_int == 2 as ::core::ffi::c_int {
            if addr & 0x100 as uint_fast16_t != 0 {
                (*gb).selected_rom_bank =
                    (val as ::core::ffi::c_int & 0xf as ::core::ffi::c_int) as uint16_t;
                if (*gb).selected_rom_bank == 0 {
                    (*gb).selected_rom_bank = (*gb).selected_rom_bank.wrapping_add(1);
                }
            } else {
                (*gb).enable_cart_ram = (val as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xa as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t;
                return;
            }
        } else if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int {
            (*gb).selected_rom_bank = val as uint16_t;
            if !(*gb).c2rust_unnamed.cart_is_mbc3O() {
                (*gb).selected_rom_bank =
                    (val as ::core::ffi::c_int & 0x7f as ::core::ffi::c_int) as uint16_t;
            }
            if (*gb).selected_rom_bank == 0 {
                (*gb).selected_rom_bank = (*gb).selected_rom_bank.wrapping_add(1);
            }
        } else if (*gb).mbc as ::core::ffi::c_int == 5 as ::core::ffi::c_int {
            (*gb).selected_rom_bank = ((val as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int)
                << 8 as ::core::ffi::c_int
                | (*gb).selected_rom_bank as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                as uint16_t;
        }
        (*gb).selected_rom_bank = ((*gb).selected_rom_bank as ::core::ffi::c_int
            & (*gb).num_rom_banks_mask as ::core::ffi::c_int)
            as uint16_t;
        return;
    };
}
#[no_mangle]
pub unsafe extern "C" fn __gb_write32(mut gb: *mut gb_s, mut addr: uint16_t, mut val: uint32_t) {
    #[cfg(test)]
    if crate::sm83_test_bus::write32(addr, val) {
        return;
    }
    let mut dst: *mut uint8_t = ::core::ptr::null_mut::<uint8_t>();
    match addr as ::core::ffi::c_int >> 12 as ::core::ffi::c_int {
        8 | 9 => {
            dst = (&raw mut (*gb).vram as *mut uint8_t).offset(
                (addr as ::core::ffi::c_int - (*gb).cgb.vramBankOffset as ::core::ffi::c_int)
                    as isize,
            ) as *mut uint8_t;
        }
        12 | 13 => {
            dst = (&raw mut (*gb).wram as *mut uint8_t).offset(
                (addr as ::core::ffi::c_int - (*gb).cgb.wramBankOffset as ::core::ffi::c_int)
                    as isize,
            ) as *mut uint8_t;
        }
        14 => {
            dst = (&raw mut (*gb).wram as *mut uint8_t)
                .offset((addr as ::core::ffi::c_int - ECHO_ADDR) as isize)
                as *mut uint8_t;
        }
        15 => {
            if (addr as ::core::ffi::c_int) < OAM_ADDR {
                dst = (&raw mut (*gb).wram as *mut uint8_t).offset(
                    (addr as ::core::ffi::c_int
                        - 0x2000 as ::core::ffi::c_int
                        - (*gb).cgb.wramBankOffset as ::core::ffi::c_int)
                        as isize,
                ) as *mut uint8_t;
            } else if (addr as ::core::ffi::c_int) < UNUSED_ADDR {
                dst = (&raw mut (*gb).oam as *mut uint8_t)
                    .offset((addr as ::core::ffi::c_int - OAM_ADDR) as isize)
                    as *mut uint8_t;
            }
        }
        _ => {}
    }
    if !dst.is_null() {
        if dst as uintptr_t & 3 as ::core::ffi::c_int as uintptr_t == 0 as uintptr_t {
            *(dst as *mut uint32_t) = val;
        } else {
            *dst.offset(0 as ::core::ffi::c_int as isize) = val as uint8_t;
            *dst.offset(1 as ::core::ffi::c_int as isize) =
                (val >> 8 as ::core::ffi::c_int) as uint8_t;
            *dst.offset(2 as ::core::ffi::c_int as isize) =
                (val >> 16 as ::core::ffi::c_int) as uint8_t;
            *dst.offset(3 as ::core::ffi::c_int as isize) =
                (val >> 24 as ::core::ffi::c_int) as uint8_t;
        }
        return;
    }
    __gb_write(
        gb,
        (addr as ::core::ffi::c_int + 0 as ::core::ffi::c_int) as uint_fast16_t,
        val as uint8_t,
    );
    __gb_write(
        gb,
        (addr as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint_fast16_t,
        (val >> 8 as ::core::ffi::c_int) as uint8_t,
    );
    __gb_write(
        gb,
        (addr as ::core::ffi::c_int + 2 as ::core::ffi::c_int) as uint_fast16_t,
        (val >> 16 as ::core::ffi::c_int) as uint8_t,
    );
    __gb_write(
        gb,
        (addr as ::core::ffi::c_int + 3 as ::core::ffi::c_int) as uint_fast16_t,
        (val >> 24 as ::core::ffi::c_int) as uint8_t,
    );
}
#[no_mangle]
pub unsafe extern "C" fn __gb_write16(
    mut gb: *mut gb_s,
    mut addr: uint_fast16_t,
    mut val: uint16_t,
) {
    #[cfg(test)]
    if crate::sm83_test_bus::write16(addr as uint16_t, val) {
        return;
    }
    match addr >> 12 as ::core::ffi::c_int {
        8 | 9 => {
            *((&raw mut (*gb).vram as *mut uint8_t)
                .offset(addr.wrapping_sub((*gb).cgb.vramBankOffset as uint_fast16_t) as isize)
                as *mut uint16_t) = val;
            return;
        }
        10 | 11 => {
            if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
                && (*gb).cart_ram_bank as ::core::ffi::c_int >= 0x8 as ::core::ffi::c_int
            {
                __gb_write(
                    gb,
                    addr,
                    (val as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t,
                );
                __gb_write(
                    gb,
                    addr.wrapping_add(1 as uint_fast16_t),
                    (val as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
                );
            } else if (*gb).cart_ram as ::core::ffi::c_int != 0
                && (*gb).enable_cart_ram as ::core::ffi::c_int != 0
            {
                (*gb).gb_cart_ram_write.expect("non-null function pointer")(
                    gb,
                    (addr as uint_fast32_t)
                        .wrapping_sub(CART_RAM_ADDR as uint_fast32_t)
                        .wrapping_add(
                            ((*gb).cart_ram_bank as ::core::ffi::c_int * CRAM_BANK_SIZE)
                                as uint_fast32_t,
                        ),
                    (val as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t,
                );
                (*gb).gb_cart_ram_write.expect("non-null function pointer")(
                    gb,
                    (addr as uint_fast32_t)
                        .wrapping_sub(CART_RAM_ADDR as uint_fast32_t)
                        .wrapping_add(1 as uint_fast32_t)
                        .wrapping_add(
                            ((*gb).cart_ram_bank as ::core::ffi::c_int * CRAM_BANK_SIZE)
                                as uint_fast32_t,
                        ),
                    (val as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
                );
            }
            return;
        }
        12 | 13 => {
            *((&raw mut (*gb).wram as *mut uint8_t)
                .offset(addr.wrapping_sub((*gb).cgb.wramBankOffset as uint_fast16_t) as isize)
                as *mut uint16_t) = val;
            return;
        }
        14 => {
            *((&raw mut (*gb).wram as *mut uint8_t)
                .offset(addr.wrapping_sub(ECHO_ADDR as uint_fast16_t) as isize)
                as *mut uint16_t) = val;
            return;
        }
        15 => {
            if addr < OAM_ADDR as uint_fast16_t {
                *((&raw mut (*gb).wram as *mut uint8_t).offset(
                    addr.wrapping_sub(0x2000 as uint_fast16_t)
                        .wrapping_sub((*gb).cgb.wramBankOffset as uint_fast16_t)
                        as isize,
                ) as *mut uint16_t) = val;
            } else if addr < UNUSED_ADDR as uint_fast16_t
                || addr >= HRAM_ADDR as uint_fast16_t && addr < INTR_EN_ADDR as uint_fast16_t
            {
                __gb_write(
                    gb,
                    addr,
                    (val as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t,
                );
                __gb_write(
                    gb,
                    addr.wrapping_add(1 as uint_fast16_t),
                    (val as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
                );
            } else {
                __gb_write(
                    gb,
                    addr,
                    (val as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t,
                );
                __gb_write(
                    gb,
                    addr.wrapping_add(1 as uint_fast16_t),
                    (val as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
                );
            }
            return;
        }
        _ => {
            __gb_write(
                gb,
                addr,
                (val as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t,
            );
            __gb_write(
                gb,
                addr.wrapping_add(1 as uint_fast16_t),
                (val as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
            );
            return;
        }
    };
}
#[no_mangle]
pub unsafe extern "C" fn __gb_execute_cb(mut gb: *mut gb_s) -> uint8_t {
    let mut inst_cycles: uint8_t = 0;
    let fresh83 = (*gb).cpu_reg.pc.reg;
    (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
    let mut cbop: uint8_t = __gb_read(gb, fresh83);
    let mut r: uint8_t = (cbop as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint8_t;
    let mut b: uint8_t = (cbop as ::core::ffi::c_int >> 3 as ::core::ffi::c_int
        & 0x7 as ::core::ffi::c_int) as uint8_t;
    let mut d: uint8_t = (cbop as ::core::ffi::c_int >> 3 as ::core::ffi::c_int
        & 0x1 as ::core::ffi::c_int) as uint8_t;
    let mut val: uint8_t = 0;
    let mut writeback: uint8_t = 1 as uint8_t;
    inst_cycles = 8 as uint8_t;
    match cbop as ::core::ffi::c_int & 0xc7 as ::core::ffi::c_int {
        6 | 134 | 198 => {
            inst_cycles = (inst_cycles as ::core::ffi::c_int + 8 as ::core::ffi::c_int) as uint8_t;
        }
        70 => {
            inst_cycles = (inst_cycles as ::core::ffi::c_int + 4 as ::core::ffi::c_int) as uint8_t;
        }
        _ => {}
    }
    match r as ::core::ffi::c_int {
        0 => {
            val = (*gb).cpu_reg.bc.bytes.b;
        }
        1 => {
            val = (*gb).cpu_reg.bc.bytes.c;
        }
        2 => {
            val = (*gb).cpu_reg.de.bytes.d;
        }
        3 => {
            val = (*gb).cpu_reg.de.bytes.e;
        }
        4 => {
            val = (*gb).cpu_reg.hl.bytes.h;
        }
        5 => {
            val = (*gb).cpu_reg.hl.bytes.l;
        }
        6 => {
            val = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        _ => {
            val = (*gb).cpu_reg.a;
        }
    }
    match cbop as ::core::ffi::c_int >> 6 as ::core::ffi::c_int {
        0 => {
            cbop = (cbop as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
                & 0x3 as ::core::ffi::c_int) as uint8_t;
            match cbop as ::core::ffi::c_int {
                0 | 1 => {
                    if d != 0 {
                        let mut temp: uint8_t = val;
                        val = (val as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
                        val = (val as ::core::ffi::c_int
                            | if cbop as ::core::ffi::c_int != 0 {
                                ((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                                    << 7 as ::core::ffi::c_int
                            } else {
                                (temp as ::core::ffi::c_int) << 7 as ::core::ffi::c_int
                            }) as uint8_t;
                        (*gb).cpu_reg.f.reg = 0 as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_z(
                            (val as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                                as ::core::ffi::c_int as uint8_t
                                as uint8_t,
                        );
                        (*gb).cpu_reg.f.f_bits.set_c(
                            (temp as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                                as uint8_t,
                        );
                    } else {
                        let mut temp_0: uint8_t = val;
                        val = ((val as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
                        val = (val as ::core::ffi::c_int
                            | if cbop as ::core::ffi::c_int != 0 {
                                (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int
                            } else {
                                temp_0 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int
                            }) as uint8_t;
                        (*gb).cpu_reg.f.reg = 0 as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_z(
                            (val as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                                as ::core::ffi::c_int as uint8_t
                                as uint8_t,
                        );
                        (*gb).cpu_reg.f.f_bits.set_c(
                            (temp_0 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t
                                as uint8_t,
                        );
                    }
                }
                2 => {
                    if d != 0 {
                        (*gb).cpu_reg.f.reg = 0 as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_c(
                            (val as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                                as uint8_t,
                        );
                        val = (val as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
                            | val as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int)
                            as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_z(
                            (val as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                                as ::core::ffi::c_int as uint8_t
                                as uint8_t,
                        );
                    } else {
                        (*gb).cpu_reg.f.reg = 0 as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_c(
                            (val as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t
                                as uint8_t,
                        );
                        val = ((val as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_z(
                            (val as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                                as ::core::ffi::c_int as uint8_t
                                as uint8_t,
                        );
                    }
                }
                3 => {
                    if d != 0 {
                        (*gb).cpu_reg.f.reg = 0 as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_c(
                            (val as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                                as uint8_t,
                        );
                        val = (val as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_z(
                            (val as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                                as ::core::ffi::c_int as uint8_t
                                as uint8_t,
                        );
                    } else {
                        let mut temp_1: uint8_t =
                            (val as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
                                & 0xf as ::core::ffi::c_int) as uint8_t;
                        temp_1 = (temp_1 as ::core::ffi::c_int
                            | (val as ::core::ffi::c_int) << 4 as ::core::ffi::c_int
                                & 0xf0 as ::core::ffi::c_int)
                            as uint8_t;
                        val = temp_1;
                        (*gb).cpu_reg.f.reg = 0 as uint8_t;
                        (*gb).cpu_reg.f.f_bits.set_z(
                            (val as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                                as ::core::ffi::c_int as uint8_t
                                as uint8_t,
                        );
                    }
                }
                _ => {}
            }
        }
        1 => {
            (*gb).cpu_reg.f.f_bits.set_z(
                (val as ::core::ffi::c_int >> b as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int
                    == 0) as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            writeback = 0 as uint8_t;
        }
        2 => {
            val = (val as ::core::ffi::c_int
                & ((0xfe as ::core::ffi::c_int) << b as ::core::ffi::c_int
                    | 0xff as ::core::ffi::c_int
                        >> 8 as ::core::ffi::c_int - b as ::core::ffi::c_int))
                as uint8_t;
        }
        3 => {
            val = (val as ::core::ffi::c_int
                | (0x1 as ::core::ffi::c_int) << b as ::core::ffi::c_int)
                as uint8_t;
        }
        _ => {}
    }
    if writeback != 0 {
        match r as ::core::ffi::c_int {
            0 => {
                (*gb).cpu_reg.bc.bytes.b = val;
            }
            1 => {
                (*gb).cpu_reg.bc.bytes.c = val;
            }
            2 => {
                (*gb).cpu_reg.de.bytes.d = val;
            }
            3 => {
                (*gb).cpu_reg.de.bytes.e = val;
            }
            4 => {
                (*gb).cpu_reg.hl.bytes.h = val;
            }
            5 => {
                (*gb).cpu_reg.hl.bytes.l = val;
            }
            6 => {
                __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, val);
            }
            7 => {
                (*gb).cpu_reg.a = val;
            }
            _ => {}
        }
    }
    return inst_cycles;
}
unsafe extern "C" fn compare_sprites(
    sd1: *const sprite_data,
    sd2: *const sprite_data,
) -> ::core::ffi::c_int {
    let mut x_res: ::core::ffi::c_int = 0;
    x_res = (*sd1).x as ::core::ffi::c_int - (*sd2).x as ::core::ffi::c_int;
    if x_res != 0 as ::core::ffi::c_int {
        return x_res;
    }
    return (*sd1).sprite_number as ::core::ffi::c_int - (*sd2).sprite_number as ::core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn __gb_draw_line(mut gb: *mut gb_s) {
    let mut pixels: [uint8_t; 160] = [
        0 as ::core::ffi::c_int as uint8_t,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    let hram_io_ly: uint8_t = (*gb).hram_io[IO_LY as usize];
    let cgbMode: uint8_t = (*gb).cgb.cgbMode;
    if (*gb).display.lcd_draw_line.is_none() {
        return;
    }
    if (*gb).direct.frame_skip() as ::core::ffi::c_int != 0 && !(*gb).display.frame_skip_count() {
        return;
    }
    let mut pixelsPrio: [uint8_t; 160] = [
        0 as ::core::ffi::c_int as uint8_t,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    if (*gb).direct.interlace() {
        if !(*gb).display.interlace_count()
            && hram_io_ly as ::core::ffi::c_int & 1 as ::core::ffi::c_int == 0 as ::core::ffi::c_int
            || (*gb).display.interlace_count() as ::core::ffi::c_int != 0
                && hram_io_ly as ::core::ffi::c_int & 1 as ::core::ffi::c_int
                    == 1 as ::core::ffi::c_int
        {
            if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_WINDOW_ENABLE != 0
                && hram_io_ly as ::core::ffi::c_int >= (*gb).display.WY as ::core::ffi::c_int
                && (*gb).hram_io[IO_WX as usize] as ::core::ffi::c_int <= 166 as ::core::ffi::c_int
            {
                (*gb).display.window_clear = (*gb).display.window_clear.wrapping_add(1);
            }
            return;
        }
    }
    if cgbMode as ::core::ffi::c_int != 0
        || (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_BG_ENABLE != 0
    {
        let mut bg_y: uint8_t = 0;
        let mut disp_x: uint8_t = 0;
        let mut bg_x: uint8_t = 0;
        let mut idx: uint8_t = 0;
        let mut py: uint8_t = 0;
        let mut px: uint8_t = 0;
        let mut t1: uint8_t = 0;
        let mut t2: uint8_t = 0;
        let mut bg_map: uint16_t = 0;
        let mut tile: uint16_t = 0;
        bg_y = (hram_io_ly as ::core::ffi::c_int
            + (*gb).hram_io[IO_SCY as usize] as ::core::ffi::c_int) as uint8_t;
        bg_map = ((if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_BG_MAP != 0 {
            VRAM_BMAP_2
        } else {
            VRAM_BMAP_1
        }) + (bg_y as ::core::ffi::c_int >> 3 as ::core::ffi::c_int)
            * 0x20 as ::core::ffi::c_int) as uint16_t;
        disp_x = (LCD_WIDTH - 1 as ::core::ffi::c_int) as uint8_t;
        bg_x = (disp_x as ::core::ffi::c_int + (*gb).hram_io[IO_SCX as usize] as ::core::ffi::c_int)
            as uint8_t;
        idx = (*gb).vram[(bg_map as ::core::ffi::c_int
            + (bg_x as ::core::ffi::c_int >> 3 as ::core::ffi::c_int))
            as usize];
        let mut idxAtt: uint8_t = (*gb).vram[(bg_map as ::core::ffi::c_int
            + (bg_x as ::core::ffi::c_int >> 3 as ::core::ffi::c_int)
            + 0x2000 as ::core::ffi::c_int) as usize];
        py = (bg_y as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint8_t;
        px = (7 as ::core::ffi::c_int - (bg_x as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int))
            as uint8_t;
        if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_TILE_SELECT != 0 {
            tile =
                (VRAM_TILES_1 + idx as ::core::ffi::c_int * 0x10 as ::core::ffi::c_int) as uint16_t;
        } else {
            tile = (VRAM_TILES_2
                + (idx as ::core::ffi::c_int + 0x80 as ::core::ffi::c_int)
                    % 0x100 as ::core::ffi::c_int
                    * 0x10 as ::core::ffi::c_int) as uint16_t;
        }
        if cgbMode != 0 {
            if idxAtt as ::core::ffi::c_int & 0x8 as ::core::ffi::c_int != 0 {
                tile = (tile as ::core::ffi::c_int + 0x2000 as ::core::ffi::c_int) as uint16_t;
            }
            if idxAtt as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int != 0 {
                tile = (tile as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int
                        * (7 as ::core::ffi::c_int - py as ::core::ffi::c_int))
                    as uint16_t;
            }
        }
        if idxAtt as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int == 0 {
            tile = (tile as ::core::ffi::c_int + 2 as ::core::ffi::c_int * py as ::core::ffi::c_int)
                as uint16_t;
        }
        if cgbMode as ::core::ffi::c_int != 0
            && idxAtt as ::core::ffi::c_int & 0x20 as ::core::ffi::c_int != 0
        {
            t1 = (((*gb).vram[tile as usize] as ::core::ffi::c_int) << px as ::core::ffi::c_int)
                as uint8_t;
            t2 = (((*gb).vram[(tile as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize]
                as ::core::ffi::c_int)
                << px as ::core::ffi::c_int) as uint8_t;
        } else {
            t1 = ((*gb).vram[tile as usize] as ::core::ffi::c_int >> px as ::core::ffi::c_int)
                as uint8_t;
            t2 = ((*gb).vram[(tile as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize]
                as ::core::ffi::c_int
                >> px as ::core::ffi::c_int) as uint8_t;
        }
        while disp_x as ::core::ffi::c_int != 0xff as ::core::ffi::c_int {
            let mut c: uint8_t = 0;
            if px as ::core::ffi::c_int == 8 as ::core::ffi::c_int {
                px = 0 as uint8_t;
                bg_x = (disp_x as ::core::ffi::c_int
                    + (*gb).hram_io[IO_SCX as usize] as ::core::ffi::c_int)
                    as uint8_t;
                idx = (*gb).vram[(bg_map as ::core::ffi::c_int
                    + (bg_x as ::core::ffi::c_int >> 3 as ::core::ffi::c_int))
                    as usize];
                idxAtt = (*gb).vram[(bg_map as ::core::ffi::c_int
                    + (bg_x as ::core::ffi::c_int >> 3 as ::core::ffi::c_int)
                    + 0x2000 as ::core::ffi::c_int) as usize];
                if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_TILE_SELECT != 0 {
                    tile = (VRAM_TILES_1 + idx as ::core::ffi::c_int * 0x10 as ::core::ffi::c_int)
                        as uint16_t;
                } else {
                    tile = (VRAM_TILES_2
                        + (idx as ::core::ffi::c_int + 0x80 as ::core::ffi::c_int)
                            % 0x100 as ::core::ffi::c_int
                            * 0x10 as ::core::ffi::c_int) as uint16_t;
                }
                if cgbMode != 0 {
                    if idxAtt as ::core::ffi::c_int & 0x8 as ::core::ffi::c_int != 0 {
                        tile =
                            (tile as ::core::ffi::c_int + 0x2000 as ::core::ffi::c_int) as uint16_t;
                    }
                    if idxAtt as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int != 0 {
                        tile = (tile as ::core::ffi::c_int
                            + 2 as ::core::ffi::c_int
                                * (7 as ::core::ffi::c_int - py as ::core::ffi::c_int))
                            as uint16_t;
                    }
                }
                if idxAtt as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int == 0 {
                    tile = (tile as ::core::ffi::c_int
                        + 2 as ::core::ffi::c_int * py as ::core::ffi::c_int)
                        as uint16_t;
                }
                t1 = (*gb).vram[tile as usize];
                t2 = (*gb).vram[(tile as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize];
            }
            if cgbMode as ::core::ffi::c_int != 0
                && idxAtt as ::core::ffi::c_int & 0x20 as ::core::ffi::c_int != 0
            {
                c = (((t1 as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int)
                    >> 1 as ::core::ffi::c_int
                    | t2 as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int)
                    >> 6 as ::core::ffi::c_int) as uint8_t;
                pixels[disp_x as usize] = (((idxAtt as ::core::ffi::c_int
                    & 0x7 as ::core::ffi::c_int)
                    << 2 as ::core::ffi::c_int)
                    + c as ::core::ffi::c_int) as uint8_t;
                pixelsPrio[disp_x as usize] =
                    (idxAtt as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t;
                t1 = ((t1 as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
                t2 = ((t2 as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
            } else {
                c = (t1 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int
                    | (t2 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int)
                        << 1 as ::core::ffi::c_int) as uint8_t;
                if cgbMode != 0 {
                    pixels[disp_x as usize] =
                        (((idxAtt as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int)
                            << 2 as ::core::ffi::c_int)
                            + c as ::core::ffi::c_int) as uint8_t;
                    pixelsPrio[disp_x as usize] =
                        (idxAtt as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t;
                } else {
                    pixels[disp_x as usize] = (*gb).display.bg_palette[c as usize];
                    pixels[disp_x as usize] =
                        (pixels[disp_x as usize] as ::core::ffi::c_int | LCD_PALETTE_BG) as uint8_t;
                }
                t1 = (t1 as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
                t2 = (t2 as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
            }
            px = px.wrapping_add(1);
            disp_x = disp_x.wrapping_sub(1);
        }
    }
    if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_WINDOW_ENABLE != 0
        && hram_io_ly as ::core::ffi::c_int >= (*gb).display.WY as ::core::ffi::c_int
        && (*gb).hram_io[IO_WX as usize] as ::core::ffi::c_int <= 166 as ::core::ffi::c_int
    {
        let mut win_line: uint16_t = 0;
        let mut tile_0: uint16_t = 0;
        let mut disp_x_0: uint8_t = 0;
        let mut win_x: uint8_t = 0;
        let mut py_0: uint8_t = 0;
        let mut px_0: uint8_t = 0;
        let mut idx_0: uint8_t = 0;
        let mut t1_0: uint8_t = 0;
        let mut t2_0: uint8_t = 0;
        let mut end: uint8_t = 0;
        win_line = (if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_WINDOW_MAP != 0
        {
            VRAM_BMAP_2
        } else {
            VRAM_BMAP_1
        }) as uint16_t;
        win_line = (win_line as ::core::ffi::c_int
            + ((*gb).display.window_clear as ::core::ffi::c_int >> 3 as ::core::ffi::c_int)
                * 0x20 as ::core::ffi::c_int) as uint16_t;
        disp_x_0 = (LCD_WIDTH - 1 as ::core::ffi::c_int) as uint8_t;
        win_x = (disp_x_0 as ::core::ffi::c_int
            - (*gb).hram_io[IO_WX as usize] as ::core::ffi::c_int
            + 7 as ::core::ffi::c_int) as uint8_t;
        py_0 = ((*gb).display.window_clear as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int)
            as uint8_t;
        px_0 = (7 as ::core::ffi::c_int - (win_x as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int))
            as uint8_t;
        idx_0 = (*gb).vram[(win_line as ::core::ffi::c_int
            + (win_x as ::core::ffi::c_int >> 3 as ::core::ffi::c_int))
            as usize];
        let mut idxAtt_0: uint8_t = (*gb).vram[(win_line as ::core::ffi::c_int
            + (win_x as ::core::ffi::c_int >> 3 as ::core::ffi::c_int)
            + 0x2000 as ::core::ffi::c_int)
            as usize];
        if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_TILE_SELECT != 0 {
            tile_0 = (VRAM_TILES_1 + idx_0 as ::core::ffi::c_int * 0x10 as ::core::ffi::c_int)
                as uint16_t;
        } else {
            tile_0 = (VRAM_TILES_2
                + (idx_0 as ::core::ffi::c_int + 0x80 as ::core::ffi::c_int)
                    % 0x100 as ::core::ffi::c_int
                    * 0x10 as ::core::ffi::c_int) as uint16_t;
        }
        if cgbMode != 0 {
            if idxAtt_0 as ::core::ffi::c_int & 0x8 as ::core::ffi::c_int != 0 {
                tile_0 = (tile_0 as ::core::ffi::c_int + 0x2000 as ::core::ffi::c_int) as uint16_t;
            }
            if idxAtt_0 as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int != 0 {
                tile_0 = (tile_0 as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int
                        * (7 as ::core::ffi::c_int - py_0 as ::core::ffi::c_int))
                    as uint16_t;
            }
        }
        if idxAtt_0 as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int == 0 {
            tile_0 = (tile_0 as ::core::ffi::c_int
                + 2 as ::core::ffi::c_int * py_0 as ::core::ffi::c_int)
                as uint16_t;
        }
        if cgbMode as ::core::ffi::c_int != 0
            && idxAtt_0 as ::core::ffi::c_int & 0x20 as ::core::ffi::c_int != 0
        {
            t1_0 = (((*gb).vram[tile_0 as usize] as ::core::ffi::c_int)
                << px_0 as ::core::ffi::c_int) as uint8_t;
            t2_0 = (((*gb).vram[(tile_0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize]
                as ::core::ffi::c_int)
                << px_0 as ::core::ffi::c_int) as uint8_t;
        } else {
            t1_0 = ((*gb).vram[tile_0 as usize] as ::core::ffi::c_int >> px_0 as ::core::ffi::c_int)
                as uint8_t;
            t2_0 = ((*gb).vram[(tile_0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize]
                as ::core::ffi::c_int
                >> px_0 as ::core::ffi::c_int) as uint8_t;
        }
        end = ((if ((*gb).hram_io[IO_WX as usize] as ::core::ffi::c_int) < 7 as ::core::ffi::c_int {
            0 as ::core::ffi::c_int
        } else {
            (*gb).hram_io[IO_WX as usize] as ::core::ffi::c_int - 7 as ::core::ffi::c_int
        }) - 1 as ::core::ffi::c_int) as uint8_t;
        while disp_x_0 as ::core::ffi::c_int != end as ::core::ffi::c_int {
            let mut c_0: uint8_t = 0;
            if px_0 as ::core::ffi::c_int == 8 as ::core::ffi::c_int {
                px_0 = 0 as uint8_t;
                win_x = (disp_x_0 as ::core::ffi::c_int
                    - (*gb).hram_io[IO_WX as usize] as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint8_t;
                idx_0 = (*gb).vram[(win_line as ::core::ffi::c_int
                    + (win_x as ::core::ffi::c_int >> 3 as ::core::ffi::c_int))
                    as usize];
                idxAtt_0 = (*gb).vram[(win_line as ::core::ffi::c_int
                    + (win_x as ::core::ffi::c_int >> 3 as ::core::ffi::c_int)
                    + 0x2000 as ::core::ffi::c_int) as usize];
                if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_TILE_SELECT != 0 {
                    tile_0 = (VRAM_TILES_1
                        + idx_0 as ::core::ffi::c_int * 0x10 as ::core::ffi::c_int)
                        as uint16_t;
                } else {
                    tile_0 = (VRAM_TILES_2
                        + (idx_0 as ::core::ffi::c_int + 0x80 as ::core::ffi::c_int)
                            % 0x100 as ::core::ffi::c_int
                            * 0x10 as ::core::ffi::c_int) as uint16_t;
                }
                if cgbMode != 0 {
                    if idxAtt_0 as ::core::ffi::c_int & 0x8 as ::core::ffi::c_int != 0 {
                        tile_0 = (tile_0 as ::core::ffi::c_int + 0x2000 as ::core::ffi::c_int)
                            as uint16_t;
                    }
                    if idxAtt_0 as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int != 0 {
                        tile_0 = (tile_0 as ::core::ffi::c_int
                            + 2 as ::core::ffi::c_int
                                * (7 as ::core::ffi::c_int - py_0 as ::core::ffi::c_int))
                            as uint16_t;
                    }
                }
                if idxAtt_0 as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int == 0 {
                    tile_0 = (tile_0 as ::core::ffi::c_int
                        + 2 as ::core::ffi::c_int * py_0 as ::core::ffi::c_int)
                        as uint16_t;
                }
                t1_0 = (*gb).vram[tile_0 as usize];
                t2_0 =
                    (*gb).vram[(tile_0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize];
            }
            if idxAtt_0 as ::core::ffi::c_int & 0x20 as ::core::ffi::c_int != 0 {
                c_0 = (((t1_0 as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int)
                    >> 1 as ::core::ffi::c_int
                    | t2_0 as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int)
                    >> 6 as ::core::ffi::c_int) as uint8_t;
                pixels[disp_x_0 as usize] =
                    (((idxAtt_0 as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int)
                        << 2 as ::core::ffi::c_int)
                        + c_0 as ::core::ffi::c_int) as uint8_t;
                pixelsPrio[disp_x_0 as usize] =
                    (idxAtt_0 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t;
                t1_0 = ((t1_0 as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
                t2_0 = ((t2_0 as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
            } else {
                c_0 = (t1_0 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int
                    | (t2_0 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int)
                        << 1 as ::core::ffi::c_int) as uint8_t;
                if cgbMode != 0 {
                    pixels[disp_x_0 as usize] =
                        (((idxAtt_0 as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int)
                            << 2 as ::core::ffi::c_int)
                            + c_0 as ::core::ffi::c_int) as uint8_t;
                    pixelsPrio[disp_x_0 as usize] =
                        (idxAtt_0 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t;
                } else {
                    pixels[disp_x_0 as usize] = (*gb).display.bg_palette[c_0 as usize];
                    pixels[disp_x_0 as usize] = (pixels[disp_x_0 as usize] as ::core::ffi::c_int
                        | LCD_PALETTE_BG)
                        as uint8_t;
                }
                t1_0 = (t1_0 as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
                t2_0 = (t2_0 as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
            }
            px_0 = px_0.wrapping_add(1);
            disp_x_0 = disp_x_0.wrapping_sub(1);
        }
        (*gb).display.window_clear = (*gb).display.window_clear.wrapping_add(1);
    }
    if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_OBJ_ENABLE != 0 {
        let mut sprite_number: uint8_t = 0;
        let mut number_of_sprites: uint8_t = 0 as uint8_t;
        let mut sprites_to_render: [sprite_data; 11] = [sprite_data {
            sprite_number: 0,
            x: 0,
        }; 11];
        sprite_number = 0 as uint8_t;
        while (sprite_number as ::core::ffi::c_int) < NUM_SPRITES {
            let mut OY: uint8_t = (*gb).oam[(4 as ::core::ffi::c_int
                * sprite_number as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as usize];
            let mut OX: uint8_t = (*gb).oam[(4 as ::core::ffi::c_int
                * sprite_number as ::core::ffi::c_int
                + 1 as ::core::ffi::c_int) as usize];
            if !(hram_io_ly as ::core::ffi::c_int
                + (if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_OBJ_SIZE != 0 {
                    0 as ::core::ffi::c_int
                } else {
                    8 as ::core::ffi::c_int
                })
                >= OY as ::core::ffi::c_int
                || (hram_io_ly as ::core::ffi::c_int + 16 as ::core::ffi::c_int)
                    < OY as ::core::ffi::c_int)
            {
                if cgbMode == 0 {
                    let mut current: sprite_data = sprite_data {
                        sprite_number: 0,
                        x: 0,
                    };
                    current.sprite_number = sprite_number;
                    current.x = OX;
                    let mut place: uint8_t = 0;
                    place = number_of_sprites;
                    while place as ::core::ffi::c_int != 0 as ::core::ffi::c_int {
                        if compare_sprites(
                            (&raw mut sprites_to_render as *mut sprite_data).offset(
                                (place as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as isize,
                            ) as *mut sprite_data,
                            &raw mut current,
                        ) < 0 as ::core::ffi::c_int
                        {
                            break;
                        }
                        place = place.wrapping_sub(1);
                    }
                    if !(place as ::core::ffi::c_int >= MAX_SPRITES_LINE) {
                        let mut i: uint8_t = number_of_sprites;
                        while i as ::core::ffi::c_int > place as ::core::ffi::c_int {
                            sprites_to_render[i as usize] = sprites_to_render
                                [(i as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as usize];
                            i = i.wrapping_sub(1);
                        }
                        if (number_of_sprites as ::core::ffi::c_int) < MAX_SPRITES_LINE {
                            number_of_sprites = number_of_sprites.wrapping_add(1);
                        }
                        sprites_to_render[place as usize] = current;
                    }
                } else if !(number_of_sprites as ::core::ffi::c_int >= MAX_SPRITES_LINE) {
                    sprites_to_render[number_of_sprites as usize].sprite_number = sprite_number;
                    sprites_to_render[number_of_sprites as usize].x = OX;
                    number_of_sprites = number_of_sprites.wrapping_add(1);
                }
            }
            sprite_number = sprite_number.wrapping_add(1);
        }
        sprite_number =
            (number_of_sprites as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint8_t;
        while sprite_number as ::core::ffi::c_int != 0xff as ::core::ffi::c_int {
            let mut s: uint8_t = sprites_to_render[sprite_number as usize].sprite_number;
            let mut py_1: uint8_t = 0;
            let mut t1_1: uint8_t = 0;
            let mut t2_1: uint8_t = 0;
            let mut dir: uint8_t = 0;
            let mut start: uint8_t = 0;
            let mut end_0: uint8_t = 0;
            let mut shift: uint8_t = 0;
            let mut disp_x_1: uint8_t = 0;
            let mut OY_0: uint8_t = (*gb).oam[(4 as ::core::ffi::c_int * s as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as usize];
            let mut OX_0: uint8_t = (*gb).oam[(4 as ::core::ffi::c_int * s as ::core::ffi::c_int
                + 1 as ::core::ffi::c_int) as usize];
            let mut OT: uint8_t = ((*gb).oam[(4 as ::core::ffi::c_int * s as ::core::ffi::c_int
                + 2 as ::core::ffi::c_int) as usize]
                as ::core::ffi::c_int
                & (if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_OBJ_SIZE != 0 {
                    0xfe as ::core::ffi::c_int
                } else {
                    0xff as ::core::ffi::c_int
                })) as uint8_t;
            let mut OF: uint8_t = (*gb).oam[(4 as ::core::ffi::c_int * s as ::core::ffi::c_int
                + 3 as ::core::ffi::c_int) as usize];
            if !(OX_0 as ::core::ffi::c_int == 0 as ::core::ffi::c_int
                || OX_0 as ::core::ffi::c_int >= 168 as ::core::ffi::c_int)
            {
                py_1 = (hram_io_ly as ::core::ffi::c_int - OY_0 as ::core::ffi::c_int
                    + 16 as ::core::ffi::c_int) as uint8_t;
                if OF as ::core::ffi::c_int & OBJ_FLIP_Y != 0 {
                    py_1 = ((if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int
                        & LCDC_OBJ_SIZE
                        != 0
                    {
                        15 as ::core::ffi::c_int
                    } else {
                        7 as ::core::ffi::c_int
                    }) - py_1 as ::core::ffi::c_int) as uint8_t;
                }
                if cgbMode != 0 {
                    t1_1 = (*gb).vram[(((OF as ::core::ffi::c_int & OBJ_BANK)
                        << 10 as ::core::ffi::c_int)
                        + VRAM_TILES_1
                        + OT as ::core::ffi::c_int * 0x10 as ::core::ffi::c_int
                        + 2 as ::core::ffi::c_int * py_1 as ::core::ffi::c_int)
                        as usize];
                    t2_1 = (*gb).vram[(((OF as ::core::ffi::c_int & OBJ_BANK)
                        << 10 as ::core::ffi::c_int)
                        + VRAM_TILES_1
                        + OT as ::core::ffi::c_int * 0x10 as ::core::ffi::c_int
                        + 2 as ::core::ffi::c_int * py_1 as ::core::ffi::c_int
                        + 1 as ::core::ffi::c_int) as usize];
                } else {
                    t1_1 = (*gb).vram[(VRAM_TILES_1
                        + OT as ::core::ffi::c_int * 0x10 as ::core::ffi::c_int
                        + 2 as ::core::ffi::c_int * py_1 as ::core::ffi::c_int)
                        as usize];
                    t2_1 = (*gb).vram[(VRAM_TILES_1
                        + OT as ::core::ffi::c_int * 0x10 as ::core::ffi::c_int
                        + 2 as ::core::ffi::c_int * py_1 as ::core::ffi::c_int
                        + 1 as ::core::ffi::c_int) as usize];
                }
                if OF as ::core::ffi::c_int & OBJ_FLIP_X != 0 {
                    dir = 1 as uint8_t;
                    start = (if (OX_0 as ::core::ffi::c_int) < 8 as ::core::ffi::c_int {
                        0 as ::core::ffi::c_int
                    } else {
                        OX_0 as ::core::ffi::c_int - 8 as ::core::ffi::c_int
                    }) as uint8_t;
                    end_0 = (if (OX_0 as ::core::ffi::c_int) < 160 as ::core::ffi::c_int {
                        OX_0 as ::core::ffi::c_int
                    } else {
                        160 as ::core::ffi::c_int
                    }) as uint8_t;
                    shift = (8 as ::core::ffi::c_int - OX_0 as ::core::ffi::c_int
                        + start as ::core::ffi::c_int) as uint8_t;
                } else {
                    dir = -(1 as ::core::ffi::c_int) as uint8_t;
                    start = ((if (OX_0 as ::core::ffi::c_int) < 160 as ::core::ffi::c_int {
                        OX_0 as ::core::ffi::c_int
                    } else {
                        160 as ::core::ffi::c_int
                    }) - 1 as ::core::ffi::c_int) as uint8_t;
                    end_0 = ((if (OX_0 as ::core::ffi::c_int) < 8 as ::core::ffi::c_int {
                        0 as ::core::ffi::c_int
                    } else {
                        OX_0 as ::core::ffi::c_int - 8 as ::core::ffi::c_int
                    }) - 1 as ::core::ffi::c_int) as uint8_t;
                    shift = (OX_0 as ::core::ffi::c_int
                        - (start as ::core::ffi::c_int + 1 as ::core::ffi::c_int))
                        as uint8_t;
                }
                t1_1 = (t1_1 as ::core::ffi::c_int >> shift as ::core::ffi::c_int) as uint8_t;
                t2_1 = (t2_1 as ::core::ffi::c_int >> shift as ::core::ffi::c_int) as uint8_t;
                disp_x_1 = start;
                while disp_x_1 as ::core::ffi::c_int != end_0 as ::core::ffi::c_int {
                    let mut c_1: uint8_t = (t1_1 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int
                        | (t2_1 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int)
                            << 1 as ::core::ffi::c_int)
                        as uint8_t;
                    if cgbMode != 0 {
                        let mut isBackgroundDisabled: uint8_t = (c_1 as ::core::ffi::c_int != 0
                            && (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int
                                & LCDC_BG_ENABLE
                                == 0)
                            as ::core::ffi::c_int
                            as uint8_t;
                        let mut isPixelPriorityNonConflicting: uint8_t =
                            (c_1 as ::core::ffi::c_int != 0
                                && !(pixelsPrio[disp_x_1 as usize] as ::core::ffi::c_int != 0
                                    && pixels[disp_x_1 as usize] as ::core::ffi::c_int
                                        & 0x3 as ::core::ffi::c_int
                                        != 0)
                                && !(OF as ::core::ffi::c_int & OBJ_PRIORITY != 0
                                    && pixels[disp_x_1 as usize] as ::core::ffi::c_int
                                        & 0x3 as ::core::ffi::c_int
                                        != 0)) as ::core::ffi::c_int
                                as uint8_t;
                        if isBackgroundDisabled as ::core::ffi::c_int != 0
                            || isPixelPriorityNonConflicting as ::core::ffi::c_int != 0
                        {
                            pixels[disp_x_1 as usize] = (((OF as ::core::ffi::c_int
                                & OBJ_CGB_PALETTE)
                                << 2 as ::core::ffi::c_int)
                                + c_1 as ::core::ffi::c_int
                                + 0x20 as ::core::ffi::c_int)
                                as uint8_t;
                        }
                    } else if c_1 as ::core::ffi::c_int != 0
                        && !(OF as ::core::ffi::c_int & OBJ_PRIORITY != 0
                            && !(pixels[disp_x_1 as usize] as ::core::ffi::c_int
                                & 0x3 as ::core::ffi::c_int
                                == (*gb).display.bg_palette[0 as ::core::ffi::c_int as usize]
                                    as ::core::ffi::c_int))
                    {
                        pixels[disp_x_1 as usize] = (if OF as ::core::ffi::c_int & OBJ_PALETTE != 0
                        {
                            (*gb).display.sp_palette
                                [(c_1 as ::core::ffi::c_int + 4 as ::core::ffi::c_int) as usize]
                                as ::core::ffi::c_int
                        } else {
                            (*gb).display.sp_palette[c_1 as usize] as ::core::ffi::c_int
                        }) as uint8_t;
                        pixels[disp_x_1 as usize] = (pixels[disp_x_1 as usize]
                            as ::core::ffi::c_int
                            | OF as ::core::ffi::c_int & OBJ_PALETTE)
                            as uint8_t;
                        pixels[disp_x_1 as usize] =
                            (pixels[disp_x_1 as usize] as ::core::ffi::c_int & !LCD_PALETTE_BG)
                                as uint8_t;
                    }
                    t1_1 = (t1_1 as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
                    t2_1 = (t2_1 as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
                    disp_x_1 =
                        (disp_x_1 as ::core::ffi::c_int + dir as ::core::ffi::c_int) as uint8_t;
                }
            }
            sprite_number = sprite_number.wrapping_sub(1);
        }
    }
    (*gb)
        .display
        .lcd_draw_line
        .expect("non-null function pointer")(
        gb,
        &raw mut pixels as *mut uint8_t,
        (*gb).hram_io[IO_LY as usize],
    );
}
#[inline]
unsafe extern "C" fn __gb_step_cpu(mut gb: *mut gb_s) {
    let mut oppair: uint16_t = 0;
    let mut opcode: uint8_t = 0;
    let mut inst_cycles: uint_fast16_t = 0;
    static mut op_cycles: [uint8_t; 256] = [
        4 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        20 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        24 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
    ];
    if (*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
        || (*gb).c2rust_unnamed.gb_ime() as ::core::ffi::c_int != 0
            && (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & ANY_INTR
                != 0
    {
        (*gb).c2rust_unnamed.set_gb_halt((false_0 != 0) as bool);
        if (*gb).c2rust_unnamed.gb_ime() {
            (*gb).c2rust_unnamed.set_gb_ime((false_0 != 0) as bool);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & VBLANK_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = VBLANK_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ VBLANK_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & LCDC_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = LCDC_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ LCDC_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & TIMER_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = TIMER_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ TIMER_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & SERIAL_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = SERIAL_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ SERIAL_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & CONTROL_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = CONTROL_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ CONTROL_INTR) as uint8_t;
            }
        }
    }
    let fresh84 = (*gb).cpu_reg.pc.reg;
    (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
    oppair = __gb_read16(gb, fresh84);
    opcode = oppair as uint8_t;
    inst_cycles = op_cycles[opcode as usize] as uint_fast16_t;
    match opcode as ::core::ffi::c_int {
        0 => {
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        1 => {
            (*gb).cpu_reg.bc.bytes.c =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh85 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, fresh85);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        2 => {
            __gb_write(gb, (*gb).cpu_reg.bc.reg as uint_fast16_t, (*gb).cpu_reg.a);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        3 => {
            (*gb).cpu_reg.bc.reg = (*gb).cpu_reg.bc.reg.wrapping_add(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        4 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.b.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        5 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.b.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        6 => {
            (*gb).cpu_reg.bc.bytes.b =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        7 => {
            (*gb).cpu_reg.a = (((*gb).cpu_reg.a as ::core::ffi::c_int) << 1 as ::core::ffi::c_int
                | (*gb).cpu_reg.a as ::core::ffi::c_int >> 7 as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        8 => {
            let mut l: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh86 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h: uint8_t = __gb_read(gb, fresh86);
            let mut temp: uint16_t = (l as ::core::ffi::c_int
                | (h as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            let fresh87 = temp;
            temp = temp.wrapping_add(1);
            __gb_write(gb, fresh87 as uint_fast16_t, (*gb).cpu_reg.sp.bytes.p);
            __gb_write(gb, temp as uint_fast16_t, (*gb).cpu_reg.sp.bytes.s);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        9 => {
            let mut temp_0: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if (temp_0
                    ^ (*gb).cpu_reg.hl.reg as uint_fast32_t
                    ^ (*gb).cpu_reg.bc.reg as uint_fast32_t)
                    & 0x1000 as uint_fast32_t
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_0 & 0xffff0000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (temp_0 & 0xffff as uint_fast32_t) as uint16_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        10 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.bc.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        11 => {
            (*gb).cpu_reg.bc.reg = (*gb).cpu_reg.bc.reg.wrapping_sub(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        12 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.c.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        13 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.c.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        14 => {
            (*gb).cpu_reg.bc.bytes.c =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        15 => {
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
                | ((*gb).cpu_reg.a as ::core::ffi::c_int) << 7 as ::core::ffi::c_int)
                as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        16 => {
            if (*gb).cgb.cgbMode as ::core::ffi::c_int
                & (*gb).cgb.doubleSpeedPrep as ::core::ffi::c_int
                != 0
            {
                (*gb).cgb.doubleSpeedPrep = 0 as uint8_t;
                (*gb).cgb.doubleSpeed = ((*gb).cgb.doubleSpeed as ::core::ffi::c_int
                    ^ 1 as ::core::ffi::c_int) as uint8_t;
            }
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        17 => {
            (*gb).cpu_reg.de.bytes.e =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh88 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, fresh88);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        18 => {
            __gb_write(gb, (*gb).cpu_reg.de.reg as uint_fast16_t, (*gb).cpu_reg.a);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        19 => {
            (*gb).cpu_reg.de.reg = (*gb).cpu_reg.de.reg.wrapping_add(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        20 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.d.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        21 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.d.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        22 => {
            (*gb).cpu_reg.de.bytes.d =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        23 => {
            let mut temp_1: uint8_t = (*gb).cpu_reg.a;
            (*gb).cpu_reg.a = (((*gb).cpu_reg.a as ::core::ffi::c_int) << 1 as ::core::ffi::c_int
                | (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_1 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int
                    & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        24 => {
            let mut temp_2: int8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t as int8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                + temp_2 as ::core::ffi::c_int) as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        25 => {
            let mut temp_3: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.de.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if (temp_3
                    ^ (*gb).cpu_reg.hl.reg as uint_fast32_t
                    ^ (*gb).cpu_reg.de.reg as uint_fast32_t)
                    & 0x1000 as uint_fast32_t
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_3 & 0xffff0000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (temp_3 & 0xffff as uint_fast32_t) as uint16_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        26 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.de.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        27 => {
            (*gb).cpu_reg.de.reg = (*gb).cpu_reg.de.reg.wrapping_sub(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        28 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.e.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        29 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.e.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        30 => {
            (*gb).cpu_reg.de.bytes.e =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        31 => {
            let mut temp_4: uint8_t = (*gb).cpu_reg.a;
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
                | ((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) << 7 as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_4 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        32 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let mut temp_5: int8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as int8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_5 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        33 => {
            (*gb).cpu_reg.hl.bytes.l =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh89 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, fresh89);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        34 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        35 => {
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        36 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.h.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        37 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.h.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        38 => {
            (*gb).cpu_reg.hl.bytes.h =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        39 => {
            let mut a: int16_t = (*gb).cpu_reg.a as int16_t;
            if (*gb).cpu_reg.f.f_bits.n() != 0 {
                if (*gb).cpu_reg.f.f_bits.h() != 0 {
                    a = (a as ::core::ffi::c_int - 0x6 as ::core::ffi::c_int
                        & 0xff as ::core::ffi::c_int) as int16_t;
                }
                if (*gb).cpu_reg.f.f_bits.c() != 0 {
                    a = (a as ::core::ffi::c_int - 0x60 as ::core::ffi::c_int) as int16_t;
                }
            } else {
                if (*gb).cpu_reg.f.f_bits.h() as ::core::ffi::c_int != 0
                    || a as ::core::ffi::c_int & 0xf as ::core::ffi::c_int > 9 as ::core::ffi::c_int
                {
                    a = (a as ::core::ffi::c_int + 0x6 as ::core::ffi::c_int) as int16_t;
                }
                if (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int != 0
                    || a as ::core::ffi::c_int > 0x9f as ::core::ffi::c_int
                {
                    a = (a as ::core::ffi::c_int + 0x60 as ::core::ffi::c_int) as int16_t;
                }
            }
            if a as ::core::ffi::c_int & 0x100 as ::core::ffi::c_int == 0x100 as ::core::ffi::c_int
            {
                (*gb).cpu_reg.f.f_bits.set_c(1 as uint8_t as uint8_t);
            }
            (*gb).cpu_reg.a = a as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        40 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let mut temp_6: int8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as int8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_6 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        41 => {
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0x8000 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (((*gb).cpu_reg.hl.reg as ::core::ffi::c_int)
                << 1 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0x1000 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        42 => {
            let fresh90 = (*gb).cpu_reg.hl.reg;
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh90);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        43 => {
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        44 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.l.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        45 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.l.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        46 => {
            (*gb).cpu_reg.hl.bytes.l =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        47 => {
            (*gb).cpu_reg.a = !((*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        48 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let mut temp_7: int8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as int8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_7 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        49 => {
            (*gb).cpu_reg.sp.bytes.p =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh91 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.sp.bytes.s = __gb_read(gb, fresh91);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        50 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        51 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        52 => {
            let mut temp_8: uint8_t = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            temp_8 = temp_8.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_8 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int
                    as uint8_t as uint8_t,
            );
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, temp_8);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        53 => {
            let mut temp_9: uint8_t = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            temp_9 = temp_9.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_9 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_9 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int
                    as uint8_t as uint8_t,
            );
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, temp_9);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        54 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
            );
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        55 => {
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_c(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        56 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let mut temp_10: int8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as int8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_10 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        57 => {
            let mut temp_11: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.sp.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0xfff as ::core::ffi::c_int)
                    + ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xfff as ::core::ffi::c_int)
                    & 0x1000 as ::core::ffi::c_int
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_11 & 0x10000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = temp_11 as uint16_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        58 => {
            let fresh92 = (*gb).cpu_reg.hl.reg;
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh92);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        59 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        60 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.a.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        61 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.a.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        62 => {
            (*gb).cpu_reg.a = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        63 => {
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_c(!((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        64 => {
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        65 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.c;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        66 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.de.bytes.d;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        67 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.de.bytes.e;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        68 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.hl.bytes.h;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        69 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.hl.bytes.l;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        70 => {
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        71 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.a;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        72 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.b;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        73 => {
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        74 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.de.bytes.d;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        75 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.de.bytes.e;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        76 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.hl.bytes.h;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        77 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.hl.bytes.l;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        78 => {
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        79 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.a;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        80 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.bc.bytes.b;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        81 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.bc.bytes.c;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        82 => {
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        83 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.e;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        84 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.hl.bytes.h;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        85 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.hl.bytes.l;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        86 => {
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        87 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.a;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        88 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.bc.bytes.b;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        89 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.bc.bytes.c;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        90 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.d;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        91 => {
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        92 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.hl.bytes.h;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        93 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.hl.bytes.l;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        94 => {
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        95 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.a;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        96 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.bc.bytes.b;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        97 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.bc.bytes.c;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        98 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.de.bytes.d;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        99 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.de.bytes.e;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        100 => {
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        101 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.l;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        102 => {
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        103 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.a;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        104 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.bc.bytes.b;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        105 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.bc.bytes.c;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        106 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.de.bytes.d;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        107 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.de.bytes.e;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        108 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.h;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        109 => {
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        110 => {
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        111 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.a;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        112 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.b,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        113 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.c,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        114 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.d,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        115 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.e,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        116 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.h,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        117 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.l,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        118 => {
            let mut halt_cycles: int_fast16_t = INT_FAST16_MAX;
            (*gb).c2rust_unnamed.set_gb_halt((true_0 != 0) as bool);
            if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_TX_START != 0 {
                let mut serial_cycles: ::core::ffi::c_int = (SERIAL_CYCLES as uint_fast16_t)
                    .wrapping_sub((*gb).counter.serial_count)
                    as ::core::ffi::c_int;
                if (serial_cycles as int_fast16_t) < halt_cycles {
                    halt_cycles = serial_cycles as int_fast16_t;
                }
            }
            if (*gb).hram_io[IO_TAC as usize] as ::core::ffi::c_int & IO_TAC_ENABLE_MASK != 0 {
                let mut tac_cycles: ::core::ffi::c_int =
                    __gb_timer_cycles_until_edge(gb) as ::core::ffi::c_int;
                if (tac_cycles as int_fast16_t) < halt_cycles {
                    halt_cycles = tac_cycles as int_fast16_t;
                }
            }
            if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_ENABLE != 0 {
                let mut lcd_cycles: ::core::ffi::c_int = 0;
                if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_HBLANK
                {
                    lcd_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_OAM_SCAN
                {
                    lcd_cycles = (LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_LCD_DRAW
                {
                    lcd_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else {
                    lcd_cycles = (LCD_LINE_CYCLES as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                }
                if (lcd_cycles as int_fast16_t) < halt_cycles {
                    halt_cycles = lcd_cycles as int_fast16_t;
                }
            }
            if halt_cycles <= 0 as int_fast16_t {
                halt_cycles = 4 as int_fast16_t;
            }
            inst_cycles = halt_cycles as uint_fast16_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        119 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        120 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.bc.bytes.b;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        121 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.bc.bytes.c;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        122 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.de.bytes.d;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        123 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.de.bytes.e;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        124 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.hl.bytes.h;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        125 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.hl.bytes.l;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        126 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        127 => {
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        128 => {
            let mut temp_12: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_12 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_12 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_12 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_12 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        129 => {
            let mut temp_13: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_13 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_13 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_13 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_13 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        130 => {
            let mut temp_14: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_14 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_14 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_14 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_14 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        131 => {
            let mut temp_15: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_15 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_15 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_15 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_15 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        132 => {
            let mut temp_16: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_16 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_16 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_16 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_16 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        133 => {
            let mut temp_17: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_17 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_17 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_17 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_17 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        134 => {
            let value_18 = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_18: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + value_18 as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_18 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ value_18 as ::core::ffi::c_int
                    ^ temp_18 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_18 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_18 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        135 => {
            let mut temp_19: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.a as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_19 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ temp_19 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_19 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_19 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        136 => {
            let mut temp_20: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_20 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_20 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_20 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_20 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        137 => {
            let mut temp_21: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_21 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_21 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_21 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_21 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        138 => {
            let mut temp_22: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_22 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_22 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_22 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_22 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        139 => {
            let mut temp_23: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_23 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_23 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_23 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_23 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        140 => {
            let mut temp_24: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_24 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_24 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_24 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_24 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        141 => {
            let mut temp_25: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_25 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_25 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_25 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_25 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        142 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_26: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + hl_operand as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_26 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_26 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_26 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_26 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        143 => {
            let mut temp_27: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_27 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ temp_27 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_27 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_27 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        144 => {
            let mut temp_28: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_28 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_28 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_28 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_28 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        145 => {
            let mut temp_29: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_29 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_29 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_29 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_29 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        146 => {
            let mut temp_30: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_30 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_30 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_30 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_30 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        147 => {
            let mut temp_31: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_31 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_31 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_31 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_31 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        148 => {
            let mut temp_32: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_32 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_32 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_32 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_32 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        149 => {
            let mut temp_33: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_33 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_33 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_33 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_33 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        150 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_34: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (hl_operand as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_34 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_34 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_34 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_34 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        151 => {
            (*gb).cpu_reg.a = 0 as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        152 => {
            let mut temp_35: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_35 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_35 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_35 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_35 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        153 => {
            let mut temp_36: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_36 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_36 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_36 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_36 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        154 => {
            let mut temp_37: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_37 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_37 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_37 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_37 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        155 => {
            let mut temp_38: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_38 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_38 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_38 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_38 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        156 => {
            let mut temp_39: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_39 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_39 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_39 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_39 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        157 => {
            let mut temp_40: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_40 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_40 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_40 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_40 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        158 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_41: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (hl_operand as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_41 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_41 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_41 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_41 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        159 => {
            (*gb).cpu_reg.a = (if (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int != 0 {
                0xff as ::core::ffi::c_int
            } else {
                0 as ::core::ffi::c_int
            }) as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.f.f_bits.c() == 0) as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_h((*gb).cpu_reg.f.f_bits.c() as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        160 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        161 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        162 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        163 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        164 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        165 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        166 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        167 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        168 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        169 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        170 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        171 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        172 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        173 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        174 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        175 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        176 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        177 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        178 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        179 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        180 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        181 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        182 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        183 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        184 => {
            let mut temp_42: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_42 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_42 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_42 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        185 => {
            let mut temp_43: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_43 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_43 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_43 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        186 => {
            let mut temp_44: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_44 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_44 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_44 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        187 => {
            let mut temp_45: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_45 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_45 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_45 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        188 => {
            let mut temp_46: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_46 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_46 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_46 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        189 => {
            let mut temp_47: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_47 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_47 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_47 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        190 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_48: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - hl_operand as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_48 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_48 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_48 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        191 => {
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        192 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let fresh93 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh93);
                let fresh94 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh94);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        193 => {
            let fresh95 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, fresh95);
            let fresh96 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, fresh96);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        194 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let mut c: uint8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let fresh97 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p: uint8_t = __gb_read(gb, fresh97);
                (*gb).cpu_reg.pc.bytes.c = c;
                (*gb).cpu_reg.pc.bytes.p = p;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        195 => {
            let mut c_0: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh98 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut p_0: uint8_t = __gb_read(gb, fresh98);
            (*gb).cpu_reg.pc.bytes.c = c_0;
            (*gb).cpu_reg.pc.bytes.p = p_0;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        196 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let mut c_1: uint8_t = 0;
                let mut p_1: uint8_t = 0;
                c_1 = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let fresh99 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                p_1 = __gb_read(gb, fresh99);
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = c_1;
                (*gb).cpu_reg.pc.bytes.p = p_1;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        197 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.b,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.c,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        198 => {
            let mut val: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_49: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + val as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_49 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val as ::core::ffi::c_int
                    ^ temp_49 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_49 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_49 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        199 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0 as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        200 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let fresh100 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh100);
                let fresh101 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh101);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
                opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
            } else {
                opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            }
        }
        201 => {
            let fresh102 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh102);
            let fresh103 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh103);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        202 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let mut c_2: uint8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let fresh104 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_2: uint8_t = __gb_read(gb, fresh104);
                (*gb).cpu_reg.pc.bytes.c = c_2;
                (*gb).cpu_reg.pc.bytes.p = p_2;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        203 => {
            inst_cycles = __gb_execute_cb(gb) as uint_fast16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        204 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let mut c_3: uint8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let fresh105 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_3: uint8_t = __gb_read(gb, fresh105);
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = c_3;
                (*gb).cpu_reg.pc.bytes.p = p_3;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        205 => {
            let mut c_4: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh106 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut p_4: uint8_t = __gb_read(gb, fresh106);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.bytes.c = c_4;
            (*gb).cpu_reg.pc.bytes.p = p_4;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        206 => {
            let mut val_0: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_50: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + val_0 as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_50 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_0 as ::core::ffi::c_int
                    ^ temp_50 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_50 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_50 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        207 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x8 as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        208 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let fresh107 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh107);
                let fresh108 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh108);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        209 => {
            let fresh109 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, fresh109);
            let fresh110 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, fresh110);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        210 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let fresh111 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut c_5: uint8_t = __gb_read(gb, fresh111);
                let fresh112 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_5: uint8_t = __gb_read(gb, fresh112);
                (*gb).cpu_reg.pc.bytes.c = c_5;
                (*gb).cpu_reg.pc.bytes.p = p_5;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        212 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let mut c_6: uint8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let fresh113 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_6: uint8_t = __gb_read(gb, fresh113);
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = c_6;
                (*gb).cpu_reg.pc.bytes.p = p_6;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        213 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.d,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.e,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        214 => {
            let mut val_1: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_51: uint16_t =
                ((*gb).cpu_reg.a as ::core::ffi::c_int - val_1 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_51 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_1 as ::core::ffi::c_int
                    ^ temp_51 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_51 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_51 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        215 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x10 as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        216 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let fresh114 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh114);
                let fresh115 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh115);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
                opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
            } else {
                opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            }
        }
        217 => {
            let fresh116 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh116);
            let fresh117 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh117);
            (*gb).c2rust_unnamed.set_gb_ime((true_0 != 0) as bool);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        218 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let mut c_7: uint8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let fresh118 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_7: uint8_t = __gb_read(gb, fresh118);
                (*gb).cpu_reg.pc.bytes.c = c_7;
                (*gb).cpu_reg.pc.bytes.p = p_7;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        220 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let mut c_8: uint8_t =
                    (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let fresh119 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_8: uint8_t = __gb_read(gb, fresh119);
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = c_8;
                (*gb).cpu_reg.pc.bytes.p = p_8;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        222 => {
            let mut val_2: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_52: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (val_2 as ::core::ffi::c_int + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_52 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_2 as ::core::ffi::c_int
                    ^ temp_52 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_52 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_52 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        223 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x18 as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        224 => {
            __gb_write(
                gb,
                (0xff00 as ::core::ffi::c_int
                    | (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t
                        as ::core::ffi::c_int) as uint_fast16_t,
                (*gb).cpu_reg.a,
            );
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        225 => {
            let fresh120 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, fresh120);
            let fresh121 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, fresh121);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        226 => {
            __gb_write(
                gb,
                (0xff00 as ::core::ffi::c_int | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                    as uint_fast16_t,
                (*gb).cpu_reg.a,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        229 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.h,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.l,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        230 => {
            let mut temp_53: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a =
                ((*gb).cpu_reg.a as ::core::ffi::c_int & temp_53 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        231 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x20 as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        232 => {
            let mut offset: int8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as int8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    + (offset as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    > 0xf as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    + (offset as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    > 0xff as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.sp.reg = ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int
                + offset as ::core::ffi::c_int) as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        233 => {
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.hl.reg;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        234 => {
            let mut l_0: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh122 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h_0: uint8_t = __gb_read(gb, fresh122);
            let mut addr: uint16_t = (l_0 as ::core::ffi::c_int
                | (h_0 as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            __gb_write(gb, addr as uint_fast16_t, (*gb).cpu_reg.a);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        238 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t
                    as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        239 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x28 as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        240 => {
            (*gb).cpu_reg.a = __gb_read(
                gb,
                (0xff00 as ::core::ffi::c_int
                    | (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t
                        as ::core::ffi::c_int) as uint16_t,
            );
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        241 => {
            let fresh123 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            let mut temp_8_0: uint8_t = __gb_read(gb, fresh123);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_8_0 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(
                (temp_8_0 as ::core::ffi::c_int >> 6 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_8_0 as ::core::ffi::c_int >> 5 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_8_0 as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            let fresh124 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh124);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        242 => {
            (*gb).cpu_reg.a = __gb_read(
                gb,
                (0xff00 as ::core::ffi::c_int | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                    as uint16_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        243 => {
            (*gb).c2rust_unnamed.set_gb_ime((false_0 != 0) as bool);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        245 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(gb, (*gb).cpu_reg.sp.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (((*gb).cpu_reg.f.f_bits.z() as ::core::ffi::c_int) << 7 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.n() as ::core::ffi::c_int) << 6 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.h() as ::core::ffi::c_int) << 5 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) << 4 as ::core::ffi::c_int)
                    as uint8_t,
            );
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        246 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t
                    as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        247 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x30 as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        248 => {
            let mut offset_0: int8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as int8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.reg = ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int
                + offset_0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    + (offset_0 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    > 0xf as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    + (offset_0 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    > 0xff as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        249 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.hl.reg;
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        250 => {
            let mut l_1: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let fresh125 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h_1: uint8_t = __gb_read(gb, fresh125);
            let mut addr_0: uint16_t = (l_1 as ::core::ffi::c_int
                | (h_1 as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.a = __gb_read(gb, addr_0);
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        251 => {
            (*gb).c2rust_unnamed.set_gb_ime((true_0 != 0) as bool);
            opcode = (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        254 => {
            let mut val_3: uint8_t =
                (oppair as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_54: uint16_t =
                ((*gb).cpu_reg.a as ::core::ffi::c_int - val_3 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_54 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_3 as ::core::ffi::c_int
                    ^ temp_54 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_54 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        255 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x38 as uint16_t;
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
        _ => {
            (*gb).gb_error.expect("non-null function pointer")(
                gb,
                GB_INVALID_OPCODE,
                ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint16_t,
            );
            unreachable!();
        }
    }
    loop {
        __gb_tick_timer(gb, inst_cycles);
        __gb_tick_oam_dma(gb, inst_cycles);
        if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
            && (*gb).rtc_real.reg.high as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int
        {
            (*gb).counter.rtc_count = ((*gb).counter.rtc_count as ::core::ffi::c_ulong)
                .wrapping_add(inst_cycles as ::core::ffi::c_ulong)
                as uint_fast32_t as uint_fast32_t;
            while ((*gb).counter.rtc_count >= 4194304.0f64 as uint_fast32_t) as ::core::ffi::c_int
                as ::core::ffi::c_long
                != 0
            {
                (*gb).counter.rtc_count = (*gb).counter.rtc_count.wrapping_sub(RTC_CYCLES);
                if ((*gb).rtc_real.reg.sec as ::core::ffi::c_int == 63 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as ::core::ffi::c_long
                    != 0
                {
                    (*gb).rtc_real.reg.sec = 0 as uint8_t;
                } else {
                    (*gb).rtc_real.reg.sec = (*gb).rtc_real.reg.sec.wrapping_add(1);
                    if (*gb).rtc_real.reg.sec as ::core::ffi::c_int != 60 as ::core::ffi::c_int {
                        continue;
                    }
                    (*gb).rtc_real.reg.sec = 0 as uint8_t;
                    if (*gb).rtc_real.reg.min as ::core::ffi::c_int == 63 as ::core::ffi::c_int {
                        (*gb).rtc_real.reg.min = 0 as uint8_t;
                    } else {
                        (*gb).rtc_real.reg.min = (*gb).rtc_real.reg.min.wrapping_add(1);
                        if (*gb).rtc_real.reg.min as ::core::ffi::c_int != 60 as ::core::ffi::c_int
                        {
                            continue;
                        }
                        (*gb).rtc_real.reg.min = 0 as uint8_t;
                        if (*gb).rtc_real.reg.hour as ::core::ffi::c_int == 31 as ::core::ffi::c_int
                        {
                            (*gb).rtc_real.reg.hour = 0 as uint8_t;
                        } else {
                            (*gb).rtc_real.reg.hour = (*gb).rtc_real.reg.hour.wrapping_add(1);
                            if (*gb).rtc_real.reg.hour as ::core::ffi::c_int
                                != 24 as ::core::ffi::c_int
                            {
                                continue;
                            }
                            (*gb).rtc_real.reg.hour = 0 as uint8_t;
                            (*gb).rtc_real.reg.yday = (*gb).rtc_real.reg.yday.wrapping_add(1);
                            if (*gb).rtc_real.reg.yday as ::core::ffi::c_int
                                != 0 as ::core::ffi::c_int
                            {
                                continue;
                            }
                            if (*gb).rtc_real.reg.high as ::core::ffi::c_int
                                & 1 as ::core::ffi::c_int
                                != 0
                            {
                                (*gb).rtc_real.reg.high = ((*gb).rtc_real.reg.high
                                    as ::core::ffi::c_int
                                    | 0x80 as ::core::ffi::c_int)
                                    as uint8_t;
                            }
                            (*gb).rtc_real.reg.high = ((*gb).rtc_real.reg.high
                                as ::core::ffi::c_int
                                ^ 1 as ::core::ffi::c_int)
                                as uint8_t;
                        }
                    }
                }
            }
        }
        if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_TX_START != 0 {
            let mut serial_cycles_0: ::core::ffi::c_uint = SERIAL_CYCLES_1KB as ::core::ffi::c_uint;
            if (*gb).counter.serial_count == 0 as uint_fast16_t && (*gb).gb_serial_tx.is_some() {
                (*gb).gb_serial_tx.expect("non-null function pointer")(
                    gb,
                    (*gb).hram_io[IO_SB as usize],
                );
            }
            if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & 0x3 as ::core::ffi::c_int != 0
            {
                serial_cycles_0 = SERIAL_CYCLES_32KB as ::core::ffi::c_uint;
            }
            (*gb).counter.serial_count = (*gb).counter.serial_count.wrapping_add(inst_cycles);
            if (*gb).counter.serial_count >= serial_cycles_0 as uint_fast16_t {
                let mut rx: uint8_t = 0;
                if (*gb).gb_serial_rx.is_some()
                    && (*gb).gb_serial_rx.expect("non-null function pointer")(gb, &raw mut rx)
                        as ::core::ffi::c_uint
                        == GB_SERIAL_RX_SUCCESS as ::core::ffi::c_int as ::core::ffi::c_uint
                {
                    (*gb).hram_io[IO_SB as usize] = rx;
                    (*gb).hram_io[IO_SC as usize] =
                        ((*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int
                            & 0x1 as ::core::ffi::c_int) as uint8_t;
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | SERIAL_INTR)
                            as uint8_t;
                } else if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_CLOCK_SRC
                    != 0
                {
                    (*gb).hram_io[IO_SB as usize] = 0xff as uint8_t;
                    (*gb).hram_io[IO_SC as usize] =
                        ((*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int
                            & 0x1 as ::core::ffi::c_int) as uint8_t;
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | SERIAL_INTR)
                            as uint8_t;
                }
                (*gb).counter.serial_count = 0 as uint_fast16_t;
            }
        }

        if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_ENABLE == 0 {
            (*gb).counter.lcd_off_count = ((*gb).counter.lcd_off_count as ::core::ffi::c_ulong)
                .wrapping_add(inst_cycles as ::core::ffi::c_ulong)
                as uint_fast32_t as uint_fast32_t;
            if (*gb).counter.lcd_off_count >= LCD_FRAME_CYCLES as uint_fast32_t {
                (*gb).counter.lcd_off_count = (*gb)
                    .counter
                    .lcd_off_count
                    .wrapping_sub(LCD_FRAME_CYCLES as uint_fast32_t);
                (*gb).c2rust_unnamed.set_gb_frame((true_0 != 0) as bool);
            }
        } else {
            if inst_cycles > 1 as uint_fast16_t {
                (*gb).counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_add(inst_cycles >> (*gb).cgb.doubleSpeed as ::core::ffi::c_int);
            } else {
                (*gb).counter.lcd_count = (*gb).counter.lcd_count.wrapping_add(inst_cycles);
            }
            if (*gb).counter.lcd_count >= LCD_LINE_CYCLES as uint_fast16_t {
                (*gb).counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_sub(LCD_LINE_CYCLES as uint_fast16_t);
                (*gb).hram_io[IO_LY as usize] =
                    ((*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                        as uint8_t;
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int == LCD_VERT_LINES {
                    (*gb).hram_io[IO_LY as usize] = 0 as uint8_t;
                }
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int
                    == (*gb).hram_io[IO_LYC as usize] as ::core::ffi::c_int
                {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int | STAT_LYC_COINC)
                            as uint8_t;
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_LYC_INTR != 0 {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                } else {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int
                            & 0xfb as ::core::ffi::c_int) as uint8_t;
                }
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int == LCD_HEIGHT {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                            | IO_STAT_MODE_VBLANK) as uint8_t;
                    (*gb).c2rust_unnamed.set_gb_frame((true_0 != 0) as bool);
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | VBLANK_INTR)
                            as uint8_t;
                    (*gb).c2rust_unnamed.set_lcd_blank((false_0 != 0) as bool);
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_1_INTR != 0
                    {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                    if (*gb).direct.frame_skip() {
                        (*gb)
                            .display
                            .set_frame_skip_count(!(*gb).display.frame_skip_count() as bool);
                    }
                    if (*gb).direct.interlace() as ::core::ffi::c_int != 0
                        && (!(*gb).direct.frame_skip()
                            || (*gb).display.frame_skip_count() as ::core::ffi::c_int != 0)
                    {
                        (*gb)
                            .display
                            .set_interlace_count(!(*gb).display.interlace_count() as bool);
                    }
                    if (*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
                        && (*gb).hram_io[IO_IE as usize] == 0
                    {
                        break;
                    }
                } else if ((*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int) < LCD_HEIGHT {
                    if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int
                        == 0 as ::core::ffi::c_int
                    {
                        (*gb).display.WY = (*gb).hram_io[IO_WY as usize];
                        (*gb).display.window_clear = 0 as uint8_t;
                    }
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                            | IO_STAT_MODE_OAM_SCAN) as uint8_t;
                    (*gb).counter.lcd_count = 0 as uint_fast16_t;
                    if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                        && (*gb).cgb.dmaActive == 0
                        && (*gb).cgb.dmaMode as ::core::ffi::c_int != 0
                    {
                        let mut i: uint8_t = 0 as uint8_t;
                        while (i as ::core::ffi::c_int) < 0x10 as ::core::ffi::c_int {
                            let mut val_4: uint32_t = __gb_read32(
                                gb,
                                (((*gb).cgb.dmaSource as ::core::ffi::c_int
                                    & 0xfff0 as ::core::ffi::c_int)
                                    + i as ::core::ffi::c_int)
                                    as uint16_t,
                            );
                            __gb_write32(
                                gb,
                                (((*gb).cgb.dmaDest as ::core::ffi::c_int
                                    & 0x1ff0 as ::core::ffi::c_int
                                    | 0x8000 as ::core::ffi::c_int)
                                    + i as ::core::ffi::c_int)
                                    as uint16_t,
                                val_4,
                            );
                            i = (i as ::core::ffi::c_int + 4 as ::core::ffi::c_int) as uint8_t;
                        }
                        (*gb).cgb.dmaSource = ((*gb).cgb.dmaSource as ::core::ffi::c_int
                            + 0x10 as ::core::ffi::c_int)
                            as uint16_t;
                        (*gb).cgb.dmaDest = ((*gb).cgb.dmaDest as ::core::ffi::c_int
                            + 0x10 as ::core::ffi::c_int)
                            as uint16_t;
                        (*gb).cgb.dmaSize = (*gb).cgb.dmaSize.wrapping_sub(1);
                        if (*gb).cgb.dmaSize == 0 {
                            (*gb).cgb.dmaActive = 1 as uint8_t;
                        }
                    }
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_2_INTR != 0
                    {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                    inst_cycles = LCD_MODE2_OAM_SCAN_DURATION as uint_fast16_t;
                }
            } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                == IO_STAT_MODE_LCD_DRAW
                && (*gb).counter.lcd_count >= LCD_MODE3_LCD_DRAW_END as uint_fast16_t
            {
                (*gb).hram_io[IO_STAT as usize] =
                    ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                        | IO_STAT_MODE_HBLANK) as uint8_t;
                if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_0_INTR != 0 {
                    (*gb).hram_io[IO_IF as usize] = ((*gb).hram_io[IO_IF as usize]
                        as ::core::ffi::c_int
                        | LCDC_INTR) as uint8_t;
                }
                if (*gb).counter.lcd_count < LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t {
                    inst_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count);
                }
            } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                == IO_STAT_MODE_OAM_SCAN
                && (*gb).counter.lcd_count >= LCD_MODE2_OAM_SCAN_END as uint_fast16_t
            {
                (*gb).hram_io[IO_STAT as usize] =
                    ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                        | IO_STAT_MODE_LCD_DRAW) as uint8_t;
                if !(*gb).c2rust_unnamed.lcd_blank() {
                    __gb_draw_line(gb);
                }
                if (*gb).counter.lcd_count < LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t {
                    inst_cycles = (LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count);
                }
            }
        }
        if !((*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
            && (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int)
        {
            break;
        }
    }
    if (*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
        || (*gb).c2rust_unnamed.gb_ime() as ::core::ffi::c_int != 0
            && (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & ANY_INTR
                != 0
    {
        (*gb).c2rust_unnamed.set_gb_halt((false_0 != 0) as bool);
        if (*gb).c2rust_unnamed.gb_ime() {
            (*gb).c2rust_unnamed.set_gb_ime((false_0 != 0) as bool);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & VBLANK_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = VBLANK_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ VBLANK_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & LCDC_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = LCDC_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ LCDC_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & TIMER_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = TIMER_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ TIMER_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & SERIAL_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = SERIAL_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ SERIAL_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & CONTROL_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = CONTROL_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ CONTROL_INTR) as uint8_t;
            }
            opcode = __gb_read(gb, (*gb).cpu_reg.pc.reg);
        }
    }
    (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
    inst_cycles = op_cycles[opcode as usize] as uint_fast16_t;
    match opcode as ::core::ffi::c_int {
        1 => {
            let fresh126 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, fresh126);
            let fresh127 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, fresh127);
        }
        2 => {
            __gb_write(gb, (*gb).cpu_reg.bc.reg as uint_fast16_t, (*gb).cpu_reg.a);
        }
        3 => {
            (*gb).cpu_reg.bc.reg = (*gb).cpu_reg.bc.reg.wrapping_add(1);
        }
        4 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.b.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        5 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.b.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        6 => {
            let fresh128 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, fresh128);
        }
        7 => {
            (*gb).cpu_reg.a = (((*gb).cpu_reg.a as ::core::ffi::c_int) << 1 as ::core::ffi::c_int
                | (*gb).cpu_reg.a as ::core::ffi::c_int >> 7 as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                    as uint8_t,
            );
        }
        8 => {
            let fresh129 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut l_2: uint8_t = __gb_read(gb, fresh129);
            let fresh130 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h_2: uint8_t = __gb_read(gb, fresh130);
            let mut addr_1: uint16_t = (l_2 as ::core::ffi::c_int
                | (h_2 as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            let fresh131 = addr_1;
            addr_1 = addr_1.wrapping_add(1);
            __gb_write(gb, fresh131 as uint_fast16_t, (*gb).cpu_reg.sp.bytes.p);
            __gb_write(gb, addr_1 as uint_fast16_t, (*gb).cpu_reg.sp.bytes.s);
        }
        9 => {
            let mut temp_55: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if (temp_55
                    ^ (*gb).cpu_reg.hl.reg as uint_fast32_t
                    ^ (*gb).cpu_reg.bc.reg as uint_fast32_t)
                    & 0x1000 as uint_fast32_t
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_55 & 0xffff0000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (temp_55 & 0xffff as uint_fast32_t) as uint16_t;
        }
        10 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.bc.reg);
        }
        11 => {
            (*gb).cpu_reg.bc.reg = (*gb).cpu_reg.bc.reg.wrapping_sub(1);
        }
        12 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.c.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        13 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.c.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        14 => {
            let fresh132 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, fresh132);
        }
        15 => {
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
                | ((*gb).cpu_reg.a as ::core::ffi::c_int) << 7 as ::core::ffi::c_int)
                as uint8_t;
        }
        16 => {
            if (*gb).cgb.cgbMode as ::core::ffi::c_int
                & (*gb).cgb.doubleSpeedPrep as ::core::ffi::c_int
                != 0
            {
                (*gb).cgb.doubleSpeedPrep = 0 as uint8_t;
                (*gb).cgb.doubleSpeed = ((*gb).cgb.doubleSpeed as ::core::ffi::c_int
                    ^ 1 as ::core::ffi::c_int) as uint8_t;
            }
        }
        17 => {
            let fresh133 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, fresh133);
            let fresh134 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, fresh134);
        }
        18 => {
            __gb_write(gb, (*gb).cpu_reg.de.reg as uint_fast16_t, (*gb).cpu_reg.a);
        }
        19 => {
            (*gb).cpu_reg.de.reg = (*gb).cpu_reg.de.reg.wrapping_add(1);
        }
        20 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.d.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        21 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.d.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        22 => {
            let fresh135 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, fresh135);
        }
        23 => {
            let mut temp_56: uint8_t = (*gb).cpu_reg.a;
            (*gb).cpu_reg.a = (((*gb).cpu_reg.a as ::core::ffi::c_int) << 1 as ::core::ffi::c_int
                | (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_56 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int
                    & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
        }
        24 => {
            let fresh136 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_57: int8_t = __gb_read(gb, fresh136) as int8_t;
            (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                + temp_57 as ::core::ffi::c_int) as uint16_t;
        }
        25 => {
            let mut temp_58: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.de.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if (temp_58
                    ^ (*gb).cpu_reg.hl.reg as uint_fast32_t
                    ^ (*gb).cpu_reg.de.reg as uint_fast32_t)
                    & 0x1000 as uint_fast32_t
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_58 & 0xffff0000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (temp_58 & 0xffff as uint_fast32_t) as uint16_t;
        }
        26 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.de.reg);
        }
        27 => {
            (*gb).cpu_reg.de.reg = (*gb).cpu_reg.de.reg.wrapping_sub(1);
        }
        28 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.e.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        29 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.e.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        30 => {
            let fresh137 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, fresh137);
        }
        31 => {
            let mut temp_59: uint8_t = (*gb).cpu_reg.a;
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
                | ((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) << 7 as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_59 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
        }
        32 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let fresh138 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut temp_60: int8_t = __gb_read(gb, fresh138) as int8_t;
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_60 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            }
        }
        33 => {
            let fresh139 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, fresh139);
            let fresh140 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, fresh140);
        }
        34 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
        }
        35 => {
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
        }
        36 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.h.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        37 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.h.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        38 => {
            let fresh141 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, fresh141);
        }
        39 => {
            let mut a_0: int16_t = (*gb).cpu_reg.a as int16_t;
            if (*gb).cpu_reg.f.f_bits.n() != 0 {
                if (*gb).cpu_reg.f.f_bits.h() != 0 {
                    a_0 = (a_0 as ::core::ffi::c_int - 0x6 as ::core::ffi::c_int
                        & 0xff as ::core::ffi::c_int) as int16_t;
                }
                if (*gb).cpu_reg.f.f_bits.c() != 0 {
                    a_0 = (a_0 as ::core::ffi::c_int - 0x60 as ::core::ffi::c_int) as int16_t;
                }
            } else {
                if (*gb).cpu_reg.f.f_bits.h() as ::core::ffi::c_int != 0
                    || a_0 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                        > 9 as ::core::ffi::c_int
                {
                    a_0 = (a_0 as ::core::ffi::c_int + 0x6 as ::core::ffi::c_int) as int16_t;
                }
                if (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int != 0
                    || a_0 as ::core::ffi::c_int > 0x9f as ::core::ffi::c_int
                {
                    a_0 = (a_0 as ::core::ffi::c_int + 0x60 as ::core::ffi::c_int) as int16_t;
                }
            }
            if a_0 as ::core::ffi::c_int & 0x100 as ::core::ffi::c_int
                == 0x100 as ::core::ffi::c_int
            {
                (*gb).cpu_reg.f.f_bits.set_c(1 as uint8_t as uint8_t);
            }
            (*gb).cpu_reg.a = a_0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
        }
        40 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let fresh142 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut temp_61: int8_t = __gb_read(gb, fresh142) as int8_t;
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_61 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            }
        }
        41 => {
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0x8000 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (((*gb).cpu_reg.hl.reg as ::core::ffi::c_int)
                << 1 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0x1000 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        42 => {
            let fresh143 = (*gb).cpu_reg.hl.reg;
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh143);
        }
        43 => {
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
        }
        44 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.l.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        45 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.l.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        46 => {
            let fresh144 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, fresh144);
        }
        47 => {
            (*gb).cpu_reg.a = !((*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        48 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let fresh145 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut temp_62: int8_t = __gb_read(gb, fresh145) as int8_t;
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_62 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            }
        }
        49 => {
            let fresh146 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.sp.bytes.p = __gb_read(gb, fresh146);
            let fresh147 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.sp.bytes.s = __gb_read(gb, fresh147);
        }
        50 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
        }
        51 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
        }
        52 => {
            let mut temp_63: uint8_t = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            temp_63 = temp_63.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_63 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_63 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int
                    as uint8_t as uint8_t,
            );
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, temp_63);
        }
        53 => {
            let mut temp_64: uint8_t = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            temp_64 = temp_64.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_64 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_64 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int
                    as uint8_t as uint8_t,
            );
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, temp_64);
        }
        54 => {
            let fresh148 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                __gb_read(gb, fresh148),
            );
        }
        55 => {
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_c(1 as uint8_t as uint8_t);
        }
        56 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let fresh149 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut temp_65: int8_t = __gb_read(gb, fresh149) as int8_t;
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_65 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            }
        }
        57 => {
            let mut temp_66: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.sp.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0xfff as ::core::ffi::c_int)
                    + ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xfff as ::core::ffi::c_int)
                    & 0x1000 as ::core::ffi::c_int
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_66 & 0x10000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = temp_66 as uint16_t;
        }
        58 => {
            let fresh150 = (*gb).cpu_reg.hl.reg;
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh150);
        }
        59 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
        }
        60 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.a.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        61 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.a.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        62 => {
            let fresh151 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh151);
        }
        63 => {
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_c(!((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) as uint8_t as uint8_t);
        }
        65 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.c;
        }
        66 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.de.bytes.d;
        }
        67 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.de.bytes.e;
        }
        68 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.hl.bytes.h;
        }
        69 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.hl.bytes.l;
        }
        70 => {
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        71 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.a;
        }
        72 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.b;
        }
        74 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.de.bytes.d;
        }
        75 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.de.bytes.e;
        }
        76 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.hl.bytes.h;
        }
        77 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.hl.bytes.l;
        }
        78 => {
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        79 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.a;
        }
        80 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.bc.bytes.b;
        }
        81 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.bc.bytes.c;
        }
        83 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.e;
        }
        84 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.hl.bytes.h;
        }
        85 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.hl.bytes.l;
        }
        86 => {
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        87 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.a;
        }
        88 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.bc.bytes.b;
        }
        89 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.bc.bytes.c;
        }
        90 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.d;
        }
        92 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.hl.bytes.h;
        }
        93 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.hl.bytes.l;
        }
        94 => {
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        95 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.a;
        }
        96 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.bc.bytes.b;
        }
        97 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.bc.bytes.c;
        }
        98 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.de.bytes.d;
        }
        99 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.de.bytes.e;
        }
        101 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.l;
        }
        102 => {
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        103 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.a;
        }
        104 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.bc.bytes.b;
        }
        105 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.bc.bytes.c;
        }
        106 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.de.bytes.d;
        }
        107 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.de.bytes.e;
        }
        108 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.h;
        }
        110 => {
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        111 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.a;
        }
        112 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.b,
            );
        }
        113 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.c,
            );
        }
        114 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.d,
            );
        }
        115 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.e,
            );
        }
        116 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.h,
            );
        }
        117 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.l,
            );
        }
        118 => {
            let mut halt_cycles_0: int_fast16_t = INT_FAST16_MAX;
            (*gb).c2rust_unnamed.set_gb_halt((true_0 != 0) as bool);
            if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_TX_START != 0 {
                let mut serial_cycles_1: ::core::ffi::c_int = (SERIAL_CYCLES as uint_fast16_t)
                    .wrapping_sub((*gb).counter.serial_count)
                    as ::core::ffi::c_int;
                if (serial_cycles_1 as int_fast16_t) < halt_cycles_0 {
                    halt_cycles_0 = serial_cycles_1 as int_fast16_t;
                }
            }
            if (*gb).hram_io[IO_TAC as usize] as ::core::ffi::c_int & IO_TAC_ENABLE_MASK != 0 {
                let mut tac_cycles_0: ::core::ffi::c_int =
                    __gb_timer_cycles_until_edge(gb) as ::core::ffi::c_int;
                if (tac_cycles_0 as int_fast16_t) < halt_cycles_0 {
                    halt_cycles_0 = tac_cycles_0 as int_fast16_t;
                }
            }
            if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_ENABLE != 0 {
                let mut lcd_cycles_0: ::core::ffi::c_int = 0;
                if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_HBLANK
                {
                    lcd_cycles_0 = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_OAM_SCAN
                {
                    lcd_cycles_0 = (LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_LCD_DRAW
                {
                    lcd_cycles_0 = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else {
                    lcd_cycles_0 = (LCD_LINE_CYCLES as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                }
                if (lcd_cycles_0 as int_fast16_t) < halt_cycles_0 {
                    halt_cycles_0 = lcd_cycles_0 as int_fast16_t;
                }
            }
            if halt_cycles_0 <= 0 as int_fast16_t {
                halt_cycles_0 = 4 as int_fast16_t;
            }
            inst_cycles = halt_cycles_0 as uint_fast16_t;
        }
        119 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
        }
        120 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.bc.bytes.b;
        }
        121 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.bc.bytes.c;
        }
        122 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.de.bytes.d;
        }
        123 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.de.bytes.e;
        }
        124 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.hl.bytes.h;
        }
        125 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.hl.bytes.l;
        }
        126 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        0 | 64 | 73 | 82 | 91 | 100 | 109 | 127 => {}
        128 => {
            let mut temp_67: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_67 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_67 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_67 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_67 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        129 => {
            let mut temp_68: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_68 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_68 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_68 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_68 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        130 => {
            let mut temp_69: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_69 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_69 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_69 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_69 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        131 => {
            let mut temp_70: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_70 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_70 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_70 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_70 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        132 => {
            let mut temp_71: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_71 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_71 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_71 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_71 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        133 => {
            let mut temp_72: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_72 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_72 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_72 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_72 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        134 => {
            let value_73 = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_73: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + value_73 as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_73 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ value_73 as ::core::ffi::c_int
                    ^ temp_73 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_73 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_73 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        135 => {
            let mut temp_74: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.a as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_74 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ temp_74 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_74 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_74 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        136 => {
            let mut temp_75: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_75 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_75 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_75 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_75 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        137 => {
            let mut temp_76: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_76 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_76 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_76 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_76 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        138 => {
            let mut temp_77: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_77 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_77 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_77 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_77 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        139 => {
            let mut temp_78: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_78 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_78 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_78 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_78 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        140 => {
            let mut temp_79: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_79 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_79 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_79 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_79 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        141 => {
            let mut temp_80: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_80 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_80 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_80 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_80 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        142 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_81: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + hl_operand as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_81 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_81 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_81 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_81 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        143 => {
            let mut temp_82: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_82 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ temp_82 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_82 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_82 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        144 => {
            let mut temp_83: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_83 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_83 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_83 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_83 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        145 => {
            let mut temp_84: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_84 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_84 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_84 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_84 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        146 => {
            let mut temp_85: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_85 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_85 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_85 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_85 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        147 => {
            let mut temp_86: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_86 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_86 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_86 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_86 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        148 => {
            let mut temp_87: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_87 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_87 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_87 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_87 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        149 => {
            let mut temp_88: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_88 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_88 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_88 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_88 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        150 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_89: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (hl_operand as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_89 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_89 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_89 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_89 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        151 => {
            (*gb).cpu_reg.a = 0 as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
        }
        152 => {
            let mut temp_90: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_90 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_90 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_90 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_90 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        153 => {
            let mut temp_91: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_91 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_91 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_91 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_91 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        154 => {
            let mut temp_92: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_92 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_92 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_92 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_92 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        155 => {
            let mut temp_93: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_93 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_93 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_93 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_93 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        156 => {
            let mut temp_94: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_94 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_94 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_94 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_94 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        157 => {
            let mut temp_95: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_95 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_95 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_95 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_95 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        158 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_96: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (hl_operand as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_96 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_96 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_96 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_96 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        159 => {
            (*gb).cpu_reg.a = (if (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int != 0 {
                0xff as ::core::ffi::c_int
            } else {
                0 as ::core::ffi::c_int
            }) as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.f.f_bits.c() == 0) as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_h((*gb).cpu_reg.f.f_bits.c() as uint8_t);
        }
        160 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        161 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        162 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        163 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        164 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        165 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        166 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        167 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        168 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        169 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        170 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        171 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        172 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        173 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        174 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        175 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        176 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        177 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        178 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        179 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        180 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        181 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        182 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        183 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        184 => {
            let mut temp_97: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_97 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_97 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_97 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        185 => {
            let mut temp_98: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_98 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_98 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_98 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        186 => {
            let mut temp_99: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_99 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_99 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_99 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        187 => {
            let mut temp_100: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_100 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_100 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_100 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        188 => {
            let mut temp_101: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_101 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_101 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_101 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        189 => {
            let mut temp_102: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_102 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_102 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_102 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        190 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_103: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - hl_operand as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_103 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_103 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_103 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        191 => {
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
        }
        192 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let fresh152 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh152);
                let fresh153 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh153);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        193 => {
            let fresh154 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, fresh154);
            let fresh155 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, fresh155);
        }
        194 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let fresh156 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut c_9: uint8_t = __gb_read(gb, fresh156);
                let fresh157 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_9: uint8_t = __gb_read(gb, fresh157);
                (*gb).cpu_reg.pc.bytes.c = c_9;
                (*gb).cpu_reg.pc.bytes.p = p_9;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
        }
        195 => {
            let fresh158 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut c_10: uint8_t = __gb_read(gb, fresh158);
            let fresh159 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut p_10: uint8_t = __gb_read(gb, fresh159);
            (*gb).cpu_reg.pc.bytes.c = c_10;
            (*gb).cpu_reg.pc.bytes.p = p_10;
        }
        196 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let mut c_11: uint8_t = 0;
                let mut p_11: uint8_t = 0;
                let fresh160 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                c_11 = __gb_read(gb, fresh160);
                let fresh161 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                p_11 = __gb_read(gb, fresh161);
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = c_11;
                (*gb).cpu_reg.pc.bytes.p = p_11;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
        }
        197 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.b,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.c,
            );
        }
        198 => {
            let fresh162 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_5: uint8_t = __gb_read(gb, fresh162);
            let mut temp_104: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + val_5 as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_104 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_5 as ::core::ffi::c_int
                    ^ temp_104 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_104 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_104 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        199 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0 as uint16_t;
        }
        200 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let fresh163 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh163);
                let fresh164 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh164);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        201 => {
            let fresh165 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh165);
            let fresh166 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh166);
        }
        202 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let fresh167 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut c_12: uint8_t = __gb_read(gb, fresh167);
                let fresh168 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_12: uint8_t = __gb_read(gb, fresh168);
                (*gb).cpu_reg.pc.bytes.c = c_12;
                (*gb).cpu_reg.pc.bytes.p = p_12;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
        }
        203 => {
            inst_cycles = __gb_execute_cb(gb) as uint_fast16_t;
        }
        204 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let fresh169 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut c_13: uint8_t = __gb_read(gb, fresh169);
                let fresh170 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_13: uint8_t = __gb_read(gb, fresh170);
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = c_13;
                (*gb).cpu_reg.pc.bytes.p = p_13;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
        }
        205 => {
            let fresh171 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut c_14: uint8_t = __gb_read(gb, fresh171);
            let fresh172 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut p_14: uint8_t = __gb_read(gb, fresh172);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.bytes.c = c_14;
            (*gb).cpu_reg.pc.bytes.p = p_14;
        }
        206 => {
            let fresh173 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_6: uint8_t = __gb_read(gb, fresh173);
            let mut temp_105: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + val_6 as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_105 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_6 as ::core::ffi::c_int
                    ^ temp_105 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_105 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_105 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        207 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x8 as uint16_t;
        }
        208 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let fresh174 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh174);
                let fresh175 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh175);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        209 => {
            let fresh176 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, fresh176);
            let fresh177 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, fresh177);
        }
        210 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let fresh178 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut c_15: uint8_t = __gb_read(gb, fresh178);
                let fresh179 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_15: uint8_t = __gb_read(gb, fresh179);
                (*gb).cpu_reg.pc.bytes.c = c_15;
                (*gb).cpu_reg.pc.bytes.p = p_15;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
        }
        212 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let fresh180 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut c_16: uint8_t = __gb_read(gb, fresh180);
                let fresh181 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_16: uint8_t = __gb_read(gb, fresh181);
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = c_16;
                (*gb).cpu_reg.pc.bytes.p = p_16;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
        }
        213 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.d,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.e,
            );
        }
        214 => {
            let fresh182 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_7: uint8_t = __gb_read(gb, fresh182);
            let mut temp_106: uint16_t =
                ((*gb).cpu_reg.a as ::core::ffi::c_int - val_7 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_106 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_7 as ::core::ffi::c_int
                    ^ temp_106 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_106 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_106 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        215 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x10 as uint16_t;
        }
        216 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let fresh183 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh183);
                let fresh184 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh184);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        217 => {
            let fresh185 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh185);
            let fresh186 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh186);
            (*gb).c2rust_unnamed.set_gb_ime((true_0 != 0) as bool);
            (*gb).counter.ime_enable_delay = 0;
        }
        218 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let fresh187 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut c_17: uint8_t = __gb_read(gb, fresh187);
                let fresh188 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_17: uint8_t = __gb_read(gb, fresh188);
                (*gb).cpu_reg.pc.bytes.c = c_17;
                (*gb).cpu_reg.pc.bytes.p = p_17;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
        }
        220 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let fresh189 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut c_18: uint8_t = __gb_read(gb, fresh189);
                let fresh190 = (*gb).cpu_reg.pc.reg;
                (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
                let mut p_18: uint8_t = __gb_read(gb, fresh190);
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = c_18;
                (*gb).cpu_reg.pc.bytes.p = p_18;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            } else {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
        }
        222 => {
            let fresh191 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_8: uint8_t = __gb_read(gb, fresh191);
            let mut temp_107: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (val_8 as ::core::ffi::c_int + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_107 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_8 as ::core::ffi::c_int
                    ^ temp_107 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_107 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_107 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        223 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x18 as uint16_t;
        }
        224 => {
            let fresh192 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            __gb_write(
                gb,
                (0xff00 as ::core::ffi::c_int | __gb_read(gb, fresh192) as ::core::ffi::c_int)
                    as uint_fast16_t,
                (*gb).cpu_reg.a,
            );
        }
        225 => {
            let fresh193 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, fresh193);
            let fresh194 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, fresh194);
        }
        226 => {
            __gb_write(
                gb,
                (0xff00 as ::core::ffi::c_int | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                    as uint_fast16_t,
                (*gb).cpu_reg.a,
            );
        }
        229 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.h,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.l,
            );
        }
        230 => {
            let fresh195 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_108: uint8_t = __gb_read(gb, fresh195);
            (*gb).cpu_reg.a =
                ((*gb).cpu_reg.a as ::core::ffi::c_int & temp_108 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        231 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x20 as uint16_t;
        }
        232 => {
            let fresh196 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut offset_1: int8_t = __gb_read(gb, fresh196) as int8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    + (offset_1 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    > 0xf as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    + (offset_1 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    > 0xff as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.sp.reg = ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int
                + offset_1 as ::core::ffi::c_int) as uint16_t;
        }
        233 => {
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.hl.reg;
        }
        234 => {
            let fresh197 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut l_3: uint8_t = __gb_read(gb, fresh197);
            let fresh198 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h_3: uint8_t = __gb_read(gb, fresh198);
            let mut addr_2: uint16_t = (l_3 as ::core::ffi::c_int
                | (h_3 as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            __gb_write(gb, addr_2 as uint_fast16_t, (*gb).cpu_reg.a);
        }
        238 => {
            let fresh199 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ __gb_read(gb, fresh199) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        239 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x28 as uint16_t;
        }
        240 => {
            let fresh200 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(
                gb,
                (0xff00 as ::core::ffi::c_int | __gb_read(gb, fresh200) as ::core::ffi::c_int)
                    as uint16_t,
            );
        }
        241 => {
            let fresh201 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            let mut temp_8_1: uint8_t = __gb_read(gb, fresh201);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_8_1 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(
                (temp_8_1 as ::core::ffi::c_int >> 6 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_8_1 as ::core::ffi::c_int >> 5 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_8_1 as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            let fresh202 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh202);
        }
        242 => {
            (*gb).cpu_reg.a = __gb_read(
                gb,
                (0xff00 as ::core::ffi::c_int | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                    as uint16_t,
            );
        }
        243 => {
            (*gb).c2rust_unnamed.set_gb_ime((false_0 != 0) as bool);
            (*gb).counter.ime_enable_delay = 0;
        }
        245 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(gb, (*gb).cpu_reg.sp.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (((*gb).cpu_reg.f.f_bits.z() as ::core::ffi::c_int) << 7 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.n() as ::core::ffi::c_int) << 6 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.h() as ::core::ffi::c_int) << 5 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) << 4 as ::core::ffi::c_int)
                    as uint8_t,
            );
        }
        246 => {
            let fresh203 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | __gb_read(gb, fresh203) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        247 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x30 as uint16_t;
        }
        248 => {
            let fresh204 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut offset_2: int8_t = __gb_read(gb, fresh204) as int8_t;
            (*gb).cpu_reg.hl.reg = ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int
                + offset_2 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    + (offset_2 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    > 0xf as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    + (offset_2 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    > 0xff as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
        }
        249 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.hl.reg;
        }
        250 => {
            let fresh205 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut l_4: uint8_t = __gb_read(gb, fresh205);
            let fresh206 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h_4: uint8_t = __gb_read(gb, fresh206);
            let mut addr_3: uint16_t = (l_4 as ::core::ffi::c_int
                | (h_4 as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.a = __gb_read(gb, addr_3);
        }
        251 => {
            (*gb).counter.ime_enable_delay = 2;
        }
        254 => {
            let fresh207 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_9: uint8_t = __gb_read(gb, fresh207);
            let mut temp_109: uint16_t =
                ((*gb).cpu_reg.a as ::core::ffi::c_int - val_9 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_109 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_9 as ::core::ffi::c_int
                    ^ temp_109 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_109 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        255 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x38 as uint16_t;
        }
        _ => {
            (*gb).gb_error.expect("non-null function pointer")(
                gb,
                GB_INVALID_OPCODE,
                ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint16_t,
            );
            unreachable!();
        }
    }
    if (*gb).counter.ime_enable_delay != 0 {
        (*gb).counter.ime_enable_delay -= 1;
        if (*gb).counter.ime_enable_delay == 0 {
            (*gb).c2rust_unnamed.set_gb_ime((true_0 != 0) as bool);
        }
    }
    loop {
        __gb_tick_timer(gb, inst_cycles);
        __gb_tick_oam_dma(gb, inst_cycles);
        if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
            && (*gb).rtc_real.reg.high as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int
        {
            (*gb).counter.rtc_count = ((*gb).counter.rtc_count as ::core::ffi::c_ulong)
                .wrapping_add(inst_cycles as ::core::ffi::c_ulong)
                as uint_fast32_t as uint_fast32_t;
            while ((*gb).counter.rtc_count >= 4194304.0f64 as uint_fast32_t) as ::core::ffi::c_int
                as ::core::ffi::c_long
                != 0
            {
                (*gb).counter.rtc_count = (*gb).counter.rtc_count.wrapping_sub(RTC_CYCLES);
                if ((*gb).rtc_real.reg.sec as ::core::ffi::c_int == 63 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as ::core::ffi::c_long
                    != 0
                {
                    (*gb).rtc_real.reg.sec = 0 as uint8_t;
                } else {
                    (*gb).rtc_real.reg.sec = (*gb).rtc_real.reg.sec.wrapping_add(1);
                    if (*gb).rtc_real.reg.sec as ::core::ffi::c_int != 60 as ::core::ffi::c_int {
                        continue;
                    }
                    (*gb).rtc_real.reg.sec = 0 as uint8_t;
                    if (*gb).rtc_real.reg.min as ::core::ffi::c_int == 63 as ::core::ffi::c_int {
                        (*gb).rtc_real.reg.min = 0 as uint8_t;
                    } else {
                        (*gb).rtc_real.reg.min = (*gb).rtc_real.reg.min.wrapping_add(1);
                        if (*gb).rtc_real.reg.min as ::core::ffi::c_int != 60 as ::core::ffi::c_int
                        {
                            continue;
                        }
                        (*gb).rtc_real.reg.min = 0 as uint8_t;
                        if (*gb).rtc_real.reg.hour as ::core::ffi::c_int == 31 as ::core::ffi::c_int
                        {
                            (*gb).rtc_real.reg.hour = 0 as uint8_t;
                        } else {
                            (*gb).rtc_real.reg.hour = (*gb).rtc_real.reg.hour.wrapping_add(1);
                            if (*gb).rtc_real.reg.hour as ::core::ffi::c_int
                                != 24 as ::core::ffi::c_int
                            {
                                continue;
                            }
                            (*gb).rtc_real.reg.hour = 0 as uint8_t;
                            (*gb).rtc_real.reg.yday = (*gb).rtc_real.reg.yday.wrapping_add(1);
                            if (*gb).rtc_real.reg.yday as ::core::ffi::c_int
                                != 0 as ::core::ffi::c_int
                            {
                                continue;
                            }
                            if (*gb).rtc_real.reg.high as ::core::ffi::c_int
                                & 1 as ::core::ffi::c_int
                                != 0
                            {
                                (*gb).rtc_real.reg.high = ((*gb).rtc_real.reg.high
                                    as ::core::ffi::c_int
                                    | 0x80 as ::core::ffi::c_int)
                                    as uint8_t;
                            }
                            (*gb).rtc_real.reg.high = ((*gb).rtc_real.reg.high
                                as ::core::ffi::c_int
                                ^ 1 as ::core::ffi::c_int)
                                as uint8_t;
                        }
                    }
                }
            }
        }
        if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_TX_START != 0 {
            let mut serial_cycles_2: ::core::ffi::c_uint = SERIAL_CYCLES_1KB as ::core::ffi::c_uint;
            if (*gb).counter.serial_count == 0 as uint_fast16_t && (*gb).gb_serial_tx.is_some() {
                (*gb).gb_serial_tx.expect("non-null function pointer")(
                    gb,
                    (*gb).hram_io[IO_SB as usize],
                );
            }
            if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & 0x3 as ::core::ffi::c_int != 0
            {
                serial_cycles_2 = SERIAL_CYCLES_32KB as ::core::ffi::c_uint;
            }
            (*gb).counter.serial_count = (*gb).counter.serial_count.wrapping_add(inst_cycles);
            if (*gb).counter.serial_count >= serial_cycles_2 as uint_fast16_t {
                let mut rx_0: uint8_t = 0;
                if (*gb).gb_serial_rx.is_some()
                    && (*gb).gb_serial_rx.expect("non-null function pointer")(gb, &raw mut rx_0)
                        as ::core::ffi::c_uint
                        == GB_SERIAL_RX_SUCCESS as ::core::ffi::c_int as ::core::ffi::c_uint
                {
                    (*gb).hram_io[IO_SB as usize] = rx_0;
                    (*gb).hram_io[IO_SC as usize] =
                        ((*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int
                            & 0x1 as ::core::ffi::c_int) as uint8_t;
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | SERIAL_INTR)
                            as uint8_t;
                } else if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_CLOCK_SRC
                    != 0
                {
                    (*gb).hram_io[IO_SB as usize] = 0xff as uint8_t;
                    (*gb).hram_io[IO_SC as usize] =
                        ((*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int
                            & 0x1 as ::core::ffi::c_int) as uint8_t;
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | SERIAL_INTR)
                            as uint8_t;
                }
                (*gb).counter.serial_count = 0 as uint_fast16_t;
            }
        }

        if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_ENABLE == 0 {
            (*gb).counter.lcd_off_count = ((*gb).counter.lcd_off_count as ::core::ffi::c_ulong)
                .wrapping_add(inst_cycles as ::core::ffi::c_ulong)
                as uint_fast32_t as uint_fast32_t;
            if (*gb).counter.lcd_off_count >= LCD_FRAME_CYCLES as uint_fast32_t {
                (*gb).counter.lcd_off_count = (*gb)
                    .counter
                    .lcd_off_count
                    .wrapping_sub(LCD_FRAME_CYCLES as uint_fast32_t);
                (*gb).c2rust_unnamed.set_gb_frame((true_0 != 0) as bool);
            }
        } else {
            if inst_cycles > 1 as uint_fast16_t {
                (*gb).counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_add(inst_cycles >> (*gb).cgb.doubleSpeed as ::core::ffi::c_int);
            } else {
                (*gb).counter.lcd_count = (*gb).counter.lcd_count.wrapping_add(inst_cycles);
            }
            if (*gb).counter.lcd_count >= LCD_LINE_CYCLES as uint_fast16_t {
                (*gb).counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_sub(LCD_LINE_CYCLES as uint_fast16_t);
                (*gb).hram_io[IO_LY as usize] =
                    ((*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                        as uint8_t;
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int == LCD_VERT_LINES {
                    (*gb).hram_io[IO_LY as usize] = 0 as uint8_t;
                }
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int
                    == (*gb).hram_io[IO_LYC as usize] as ::core::ffi::c_int
                {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int | STAT_LYC_COINC)
                            as uint8_t;
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_LYC_INTR != 0 {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                } else {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int
                            & 0xfb as ::core::ffi::c_int) as uint8_t;
                }
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int == LCD_HEIGHT {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                            | IO_STAT_MODE_VBLANK) as uint8_t;
                    (*gb).c2rust_unnamed.set_gb_frame((true_0 != 0) as bool);
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | VBLANK_INTR)
                            as uint8_t;
                    (*gb).c2rust_unnamed.set_lcd_blank((false_0 != 0) as bool);
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_1_INTR != 0
                    {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                    if (*gb).direct.frame_skip() {
                        (*gb)
                            .display
                            .set_frame_skip_count(!(*gb).display.frame_skip_count() as bool);
                    }
                    if (*gb).direct.interlace() as ::core::ffi::c_int != 0
                        && (!(*gb).direct.frame_skip()
                            || (*gb).display.frame_skip_count() as ::core::ffi::c_int != 0)
                    {
                        (*gb)
                            .display
                            .set_interlace_count(!(*gb).display.interlace_count() as bool);
                    }
                    if (*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
                        && (*gb).hram_io[IO_IE as usize] == 0
                    {
                        break;
                    }
                } else if ((*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int) < LCD_HEIGHT {
                    if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int
                        == 0 as ::core::ffi::c_int
                    {
                        (*gb).display.WY = (*gb).hram_io[IO_WY as usize];
                        (*gb).display.window_clear = 0 as uint8_t;
                    }
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                            | IO_STAT_MODE_OAM_SCAN) as uint8_t;
                    (*gb).counter.lcd_count = 0 as uint_fast16_t;
                    if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                        && (*gb).cgb.dmaActive == 0
                        && (*gb).cgb.dmaMode as ::core::ffi::c_int != 0
                    {
                        let mut i_0: uint8_t = 0 as uint8_t;
                        while (i_0 as ::core::ffi::c_int) < 0x10 as ::core::ffi::c_int {
                            let mut val_10: uint32_t = __gb_read32(
                                gb,
                                (((*gb).cgb.dmaSource as ::core::ffi::c_int
                                    & 0xfff0 as ::core::ffi::c_int)
                                    + i_0 as ::core::ffi::c_int)
                                    as uint16_t,
                            );
                            __gb_write32(
                                gb,
                                (((*gb).cgb.dmaDest as ::core::ffi::c_int
                                    & 0x1ff0 as ::core::ffi::c_int
                                    | 0x8000 as ::core::ffi::c_int)
                                    + i_0 as ::core::ffi::c_int)
                                    as uint16_t,
                                val_10,
                            );
                            i_0 = (i_0 as ::core::ffi::c_int + 4 as ::core::ffi::c_int) as uint8_t;
                        }
                        (*gb).cgb.dmaSource = ((*gb).cgb.dmaSource as ::core::ffi::c_int
                            + 0x10 as ::core::ffi::c_int)
                            as uint16_t;
                        (*gb).cgb.dmaDest = ((*gb).cgb.dmaDest as ::core::ffi::c_int
                            + 0x10 as ::core::ffi::c_int)
                            as uint16_t;
                        (*gb).cgb.dmaSize = (*gb).cgb.dmaSize.wrapping_sub(1);
                        if (*gb).cgb.dmaSize == 0 {
                            (*gb).cgb.dmaActive = 1 as uint8_t;
                        }
                    }
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_2_INTR != 0
                    {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                    inst_cycles = LCD_MODE2_OAM_SCAN_DURATION as uint_fast16_t;
                }
            } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                == IO_STAT_MODE_LCD_DRAW
                && (*gb).counter.lcd_count >= LCD_MODE3_LCD_DRAW_END as uint_fast16_t
            {
                (*gb).hram_io[IO_STAT as usize] =
                    ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                        | IO_STAT_MODE_HBLANK) as uint8_t;
                if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_0_INTR != 0 {
                    (*gb).hram_io[IO_IF as usize] = ((*gb).hram_io[IO_IF as usize]
                        as ::core::ffi::c_int
                        | LCDC_INTR) as uint8_t;
                }
                if (*gb).counter.lcd_count < LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t {
                    inst_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count);
                }
            } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                == IO_STAT_MODE_OAM_SCAN
                && (*gb).counter.lcd_count >= LCD_MODE2_OAM_SCAN_END as uint_fast16_t
            {
                (*gb).hram_io[IO_STAT as usize] =
                    ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                        | IO_STAT_MODE_LCD_DRAW) as uint8_t;
                if !(*gb).c2rust_unnamed.lcd_blank() {
                    __gb_draw_line(gb);
                }
                if (*gb).counter.lcd_count < LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t {
                    inst_cycles = (LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count);
                }
            }
        }
        if !((*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
            && (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int)
        {
            break;
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_run_frame(mut gb: *mut gb_s) {
    (*gb).c2rust_unnamed.set_gb_frame((false_0 != 0) as bool);
    while !(*gb).c2rust_unnamed.gb_frame() {
        __gb_step_cpu_x(gb);
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_run_frame_dualfetch(mut gb: *mut gb_s) {
    (*gb).c2rust_unnamed.set_gb_frame((false_0 != 0) as bool);
    while !(*gb).c2rust_unnamed.gb_frame() {
        __gb_step_cpu(gb);
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_get_save_size_s(
    mut gb: *mut gb_s,
    mut ram_size: *mut size_t,
) -> ::core::ffi::c_int {
    let ram_size_location: uint_fast16_t = 0x149 as uint_fast16_t;
    let ram_sizes: [uint_fast32_t; 6] = [
        0 as ::core::ffi::c_int as uint_fast32_t,
        0x800 as ::core::ffi::c_int as uint_fast32_t,
        0x2000 as ::core::ffi::c_int as uint_fast32_t,
        0x8000 as ::core::ffi::c_int as uint_fast32_t,
        0x20000 as ::core::ffi::c_int as uint_fast32_t,
        0x10000 as ::core::ffi::c_int as uint_fast32_t,
    ];
    let mut ram_size_code: uint8_t = (*gb).gb_rom_read.expect("non-null function pointer")(
        gb,
        ram_size_location as uint_fast32_t,
    );
    if (*gb).mbc as ::core::ffi::c_int == 2 as ::core::ffi::c_int {
        *ram_size = 0x200 as size_t;
        return 0 as ::core::ffi::c_int;
    }
    if ram_size_code as usize
        >= (::core::mem::size_of::<[uint_fast32_t; 6]>() as usize)
            .wrapping_div(::core::mem::size_of::<uint_fast32_t>() as usize)
    {
        return -(1 as ::core::ffi::c_int);
    }
    *ram_size = ram_sizes[ram_size_code as usize] as size_t;
    return 0 as ::core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn gb_get_save_size(mut gb: *mut gb_s) -> uint_fast32_t {
    let ram_size_location: uint_fast16_t = 0x149 as uint_fast16_t;
    let ram_sizes: [uint_fast32_t; 6] = [
        0 as ::core::ffi::c_int as uint_fast32_t,
        0x800 as ::core::ffi::c_int as uint_fast32_t,
        0x2000 as ::core::ffi::c_int as uint_fast32_t,
        0x8000 as ::core::ffi::c_int as uint_fast32_t,
        0x20000 as ::core::ffi::c_int as uint_fast32_t,
        0x10000 as ::core::ffi::c_int as uint_fast32_t,
    ];
    let mut ram_size_code: uint8_t = (*gb).gb_rom_read.expect("non-null function pointer")(
        gb,
        ram_size_location as uint_fast32_t,
    );
    if (*gb).mbc as ::core::ffi::c_int == 2 as ::core::ffi::c_int {
        return 0x200 as uint_fast32_t;
    }
    if ram_size_code as usize
        >= (::core::mem::size_of::<[uint_fast32_t; 6]>() as usize)
            .wrapping_div(::core::mem::size_of::<uint_fast32_t>() as usize)
    {
        return 0 as uint_fast32_t;
    }
    return ram_sizes[ram_size_code as usize];
}
#[no_mangle]
pub unsafe extern "C" fn gb_init_serial(
    mut gb: *mut gb_s,
    mut gb_serial_tx: Option<unsafe extern "C" fn(*mut gb_s, uint8_t) -> ()>,
    mut gb_serial_rx: Option<unsafe extern "C" fn(*mut gb_s, *mut uint8_t) -> gb_serial_rx_ret_e>,
) {
    (*gb).gb_serial_tx = gb_serial_tx;
    (*gb).gb_serial_rx = gb_serial_rx;
}
#[no_mangle]
pub unsafe extern "C" fn gb_colour_hash(mut gb: *mut gb_s) -> uint8_t {
    let mut x: uint8_t = 0 as uint8_t;
    let mut i: uint16_t = 0;
    i = ROM_TITLE_START_ADDR as uint16_t;
    while i as ::core::ffi::c_int <= ROM_TITLE_END_ADDR {
        x = (x as ::core::ffi::c_int
            + (*gb).gb_rom_read.expect("non-null function pointer")(gb, i as uint_fast32_t)
                as ::core::ffi::c_int) as uint8_t;
        i = i.wrapping_add(1);
    }
    return x;
}
pub const ROM_TITLE_START_ADDR: ::core::ffi::c_int = 0x134 as ::core::ffi::c_int;
pub const ROM_TITLE_END_ADDR: ::core::ffi::c_int = 0x143 as ::core::ffi::c_int;
#[no_mangle]
pub unsafe extern "C" fn gb_reset(mut gb: *mut gb_s) {
    (*gb).c2rust_unnamed.set_gb_halt((false_0 != 0) as bool);
    (*gb).c2rust_unnamed.set_gb_ime((true_0 != 0) as bool);
    (*gb).selected_rom_bank = 1 as uint16_t;
    (*gb).cart_ram_bank = 0 as uint8_t;
    (*gb).enable_cart_ram = 0 as uint8_t;
    (*gb).cart_mode_select = 0 as uint8_t;
    if (*gb).gb_bootrom_read.is_none() {
        let mut hdr_chk: uint8_t = 0;
        hdr_chk = ((*gb).gb_rom_read.expect("non-null function pointer")(
            gb,
            ROM_HEADER_CHECKSUM_LOC as uint_fast32_t,
        ) as ::core::ffi::c_int
            != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
        (*gb).cpu_reg.a = 0x1 as uint8_t;
        (*gb).cpu_reg.f.f_bits.set_z(1 as uint8_t as uint8_t);
        (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
        (*gb).cpu_reg.f.f_bits.set_h(hdr_chk as uint8_t);
        (*gb).cpu_reg.f.f_bits.set_c(hdr_chk as uint8_t);
        (*gb).cpu_reg.bc.reg = 0x13 as uint16_t;
        (*gb).cpu_reg.de.reg = 0xd8 as uint16_t;
        (*gb).cpu_reg.hl.reg = 0x14d as uint16_t;
        (*gb).cpu_reg.sp.reg = 0xfffe as uint16_t;
        (*gb).cpu_reg.pc.reg = 0x100 as uint16_t;
        (*gb).hram_io[IO_DIV as usize] = 0xab as uint8_t;
        (*gb).hram_io[IO_LCDC as usize] = 0x91 as uint8_t;
        (*gb).hram_io[IO_STAT as usize] = 0x85 as uint8_t;
        (*gb).hram_io[IO_BOOT as usize] = 0x1 as uint8_t;
        __gb_write(gb, 0xff26 as uint_fast16_t, 0xf1 as uint8_t);
        if (*gb).cgb.cgbMode != 0 {
            (*gb).cpu_reg.a = 0x11 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(hdr_chk as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_c(hdr_chk as uint8_t);
            (*gb).cpu_reg.bc.reg = 0 as uint16_t;
            (*gb).cpu_reg.de.reg = 0x8 as uint16_t;
            (*gb).cpu_reg.hl.reg = 0x7c as uint16_t;
            (*gb).hram_io[IO_DIV as usize] = 0xff as uint8_t;
        }
        ::core::ptr::write_bytes(&raw mut (*gb).vram as *mut uint8_t, 0, VRAM_SIZE as usize);
    } else {
        (*gb).cpu_reg.pc.reg = 0 as uint16_t;
        (*gb).hram_io[IO_DIV as usize] = 0 as uint8_t;
        (*gb).hram_io[IO_LCDC as usize] = 0 as uint8_t;
        (*gb).hram_io[IO_STAT as usize] = 0x84 as uint8_t;
        (*gb).hram_io[IO_BOOT as usize] = 0 as uint8_t;
    }
    (*gb).counter.lcd_count = 0 as uint_fast16_t;
    (*gb).counter.div_count = 0 as uint_fast16_t;
    (*gb).counter.tima_count = 0 as uint_fast16_t;
    (*gb).counter.tima_reload_delay = 0;
    (*gb).counter.tima_reload_cycle = 0;
    (*gb).counter.ime_enable_delay = 0;
    (*gb).counter.serial_count = 0 as uint_fast16_t;
    (*gb).counter.rtc_count = 0 as uint_fast32_t;
    (*gb).counter.lcd_off_count = 0 as uint_fast32_t;
    (*gb).direct.c2rust_unnamed.joypad = 0xff as uint8_t;
    (*gb).hram_io[IO_JOYP as usize] = 0xcf as uint8_t;
    (*gb).hram_io[IO_SB as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_SC as usize] = 0x7e as uint8_t;
    if (*gb).cgb.cgbMode != 0 {
        (*gb).hram_io[IO_SC as usize] = 0x7f as uint8_t;
    }
    (*gb).hram_io[IO_TIMA as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_TMA as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_TAC as usize] = 0xf8 as uint8_t;
    (*gb).hram_io[IO_IF as usize] = 0xe1 as uint8_t;
    (*gb).hram_io[IO_SCY as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_SCX as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_LY as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_LYC as usize] = 0 as uint8_t;
    __gb_write(gb, 0xff47 as uint_fast16_t, 0xfc as uint8_t);
    __gb_write(gb, 0xff48 as uint_fast16_t, 0xff as uint8_t);
    __gb_write(gb, 0xff49 as uint_fast16_t, 0xff as uint8_t);
    (*gb).hram_io[IO_WY as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_WX as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_IE as usize] = 0 as uint8_t;
    (*gb).hram_io[IO_IF as usize] = 0xe1 as uint8_t;
    (*gb).cgb.doubleSpeed = 0 as uint8_t;
    (*gb).cgb.doubleSpeedPrep = 0 as uint8_t;
    (*gb).cgb.wramBank = 1 as uint8_t;
    (*gb).cgb.wramBankOffset = WRAM_0_ADDR as uint16_t;
    (*gb).cgb.vramBank = 0 as uint8_t;
    (*gb).cgb.vramBankOffset = VRAM_ADDR as uint16_t;
    let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while i < 0x20 as ::core::ffi::c_int {
        (*gb).cgb.BGPalette[(i << 1 as ::core::ffi::c_int) as usize] = 0x7f as uint8_t;
        (*gb).cgb.OAMPalette[(i << 1 as ::core::ffi::c_int) as usize] =
            (*gb).cgb.BGPalette[(i << 1 as ::core::ffi::c_int) as usize];
        (*gb).cgb.BGPalette[((i << 1 as ::core::ffi::c_int) + 1 as ::core::ffi::c_int) as usize] =
            0xff as uint8_t;
        (*gb).cgb.OAMPalette[((i << 1 as ::core::ffi::c_int) + 1 as ::core::ffi::c_int) as usize] =
            (*gb).cgb.BGPalette[((i << 1 as ::core::ffi::c_int) + 1 as ::core::ffi::c_int) as usize];
        i += 1;
    }
    (*gb).cgb.OAMPaletteID = 0 as uint8_t;
    (*gb).cgb.BGPaletteID = 0 as uint8_t;
    (*gb).cgb.OAMPaletteInc = 0 as uint8_t;
    (*gb).cgb.BGPaletteInc = 0 as uint8_t;
    (*gb).cgb.dmaActive = 1 as uint8_t;
    (*gb).cgb.dmaMode = 0 as uint8_t;
    (*gb).cgb.dmaSize = 0 as uint8_t;
    (*gb).cgb.dmaSource = 0 as uint16_t;
    (*gb).cgb.dmaDest = 0 as uint16_t;
}
#[no_mangle]
pub unsafe extern "C" fn gb_init(
    mut gb: *mut gb_s,
    mut gb_rom_read: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t) -> uint8_t>,
    mut gb_rom_read16: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t) -> uint16_t>,
    mut gb_rom_read32: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t) -> uint32_t>,
    mut gb_cart_ram_read: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t) -> uint8_t>,
    mut gb_cart_ram_write: Option<unsafe extern "C" fn(*mut gb_s, uint_fast32_t, uint8_t) -> ()>,
    mut gb_error: Option<unsafe extern "C" fn(*mut gb_s, gb_error_e, uint16_t) -> ()>,
    mut priv_0: *mut ::core::ffi::c_void,
) -> gb_init_error_e {
    let cgb_flag: uint16_t = 0x143 as uint16_t;
    let mbc_location: uint16_t = 0x147 as uint16_t;
    let bank_count_location: uint16_t = 0x148 as uint16_t;
    let ram_size_location: uint16_t = 0x149 as uint16_t;
    let cart_mbc: [int8_t; 32] = [
        0 as ::core::ffi::c_int as int8_t,
        1 as ::core::ffi::c_int as int8_t,
        1 as ::core::ffi::c_int as int8_t,
        1 as ::core::ffi::c_int as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        2 as ::core::ffi::c_int as int8_t,
        2 as ::core::ffi::c_int as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        0 as ::core::ffi::c_int as int8_t,
        0 as ::core::ffi::c_int as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        0 as ::core::ffi::c_int as int8_t,
        0 as ::core::ffi::c_int as int8_t,
        0 as ::core::ffi::c_int as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        3 as ::core::ffi::c_int as int8_t,
        3 as ::core::ffi::c_int as int8_t,
        3 as ::core::ffi::c_int as int8_t,
        3 as ::core::ffi::c_int as int8_t,
        3 as ::core::ffi::c_int as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
        5 as ::core::ffi::c_int as int8_t,
        5 as ::core::ffi::c_int as int8_t,
        5 as ::core::ffi::c_int as int8_t,
        5 as ::core::ffi::c_int as int8_t,
        5 as ::core::ffi::c_int as int8_t,
        5 as ::core::ffi::c_int as int8_t,
        -(1 as ::core::ffi::c_int) as int8_t,
    ];
    let cart_ram: [uint8_t; 32] = [
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ];
    let num_rom_banks_mask: [uint16_t; 9] = [
        2 as ::core::ffi::c_int as uint16_t,
        4 as ::core::ffi::c_int as uint16_t,
        8 as ::core::ffi::c_int as uint16_t,
        16 as ::core::ffi::c_int as uint16_t,
        32 as ::core::ffi::c_int as uint16_t,
        64 as ::core::ffi::c_int as uint16_t,
        128 as ::core::ffi::c_int as uint16_t,
        256 as ::core::ffi::c_int as uint16_t,
        512 as ::core::ffi::c_int as uint16_t,
    ];
    let num_ram_banks: [uint8_t; 6] = [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
    ];
    (*gb).gb_rom_read = gb_rom_read;
    (*gb).gb_rom_read_16bit = gb_rom_read16;
    (*gb).gb_rom_read_32bit = gb_rom_read32;
    (*gb).gb_cart_ram_read = gb_cart_ram_read;
    (*gb).gb_cart_ram_write = gb_cart_ram_write;
    (*gb).gb_error = gb_error;
    (*gb).direct.priv_0 = priv_0;
    (*gb).gb_serial_tx = None;
    (*gb).gb_serial_rx = None;
    (*gb).gb_bootrom_read = None;
    let mut x: uint8_t = 0 as uint8_t;
    let mut i: uint16_t = 0;
    i = 0x134 as uint16_t;
    while i as ::core::ffi::c_int <= 0x14c as ::core::ffi::c_int {
        x = (x as ::core::ffi::c_int
            - (*gb).gb_rom_read.expect("non-null function pointer")(gb, i as uint_fast32_t)
                as ::core::ffi::c_int
            - 1 as ::core::ffi::c_int) as uint8_t;
        i = i.wrapping_add(1);
    }
    if x as ::core::ffi::c_int
        != (*gb).gb_rom_read.expect("non-null function pointer")(
            gb,
            ROM_HEADER_CHECKSUM_LOC as uint_fast32_t,
        ) as ::core::ffi::c_int
    {
        return GB_INIT_INVALID_CHECKSUM;
    }
    (*gb).cgb.cgbMode =
        ((gb_rom_read.expect("non-null function pointer")(gb, cgb_flag as uint_fast32_t)
            as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int)
            >> 7 as ::core::ffi::c_int) as uint8_t;
    let mbc_value: uint8_t =
        (*gb).gb_rom_read.expect("non-null function pointer")(gb, mbc_location as uint_fast32_t)
            as uint8_t;
    if mbc_value as usize
        > (::core::mem::size_of::<[int8_t; 32]>() as usize).wrapping_sub(1 as usize)
        || {
            (*gb).mbc = cart_mbc[mbc_value as usize];
            (*gb).mbc as ::core::ffi::c_int == -(1 as ::core::ffi::c_int)
        }
    {
        return GB_INIT_CARTRIDGE_UNSUPPORTED;
    }
    (*gb).num_rom_banks_mask = (num_rom_banks_mask[gb_rom_read.expect("non-null function pointer")(
        gb,
        bank_count_location as uint_fast32_t,
    ) as usize] as ::core::ffi::c_int
        - 1 as ::core::ffi::c_int) as uint16_t;
    (*gb).cart_ram =
        cart_ram[gb_rom_read.expect("non-null function pointer")(gb, mbc_location as uint_fast32_t)
            as usize];
    (*gb).num_ram_banks = num_ram_banks[gb_rom_read.expect("non-null function pointer")(
        gb,
        ram_size_location as uint_fast32_t,
    ) as usize];
    if (*gb).cart_ram as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        || (*gb).num_ram_banks as ::core::ffi::c_int == 0 as ::core::ffi::c_int
    {
        (*gb).cart_ram = 0 as uint8_t;
        (*gb).num_ram_banks = 0 as uint8_t;
    }
    if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int {
        (*gb).c2rust_unnamed.set_cart_is_mbc3O(
            ((*gb).num_rom_banks_mask as ::core::ffi::c_int > 128 as ::core::ffi::c_int
                || (*gb).num_ram_banks as ::core::ffi::c_int > 4 as ::core::ffi::c_int)
                as bool,
        );
    }
    (*gb).c2rust_unnamed.set_lcd_blank((false_0 != 0) as bool);
    (*gb).display.lcd_draw_line = None;
    gb_reset(gb);
    return GB_INIT_NO_ERROR;
}
#[no_mangle]
pub unsafe extern "C" fn gb_get_rom_name(
    mut gb: *mut gb_s,
    mut title_str: *mut ::core::ffi::c_char,
) -> *const ::core::ffi::c_char {
    let mut title_loc: uint_fast16_t = 0x134 as uint_fast16_t;
    let title_end: uint_fast16_t = 0x143 as uint_fast16_t;
    let mut title_start: *const ::core::ffi::c_char = title_str;
    while title_loc <= title_end {
        let title_char: ::core::ffi::c_char =
            (*gb).gb_rom_read.expect("non-null function pointer")(gb, title_loc as uint_fast32_t)
                as ::core::ffi::c_char;
        if !(title_char as ::core::ffi::c_int >= ' ' as i32
            && title_char as ::core::ffi::c_int <= '_' as i32)
        {
            break;
        }
        *title_str = title_char;
        title_str = title_str.offset(1);
        title_loc = title_loc.wrapping_add(1);
    }
    *title_str = '\0' as i32 as ::core::ffi::c_char;
    return title_start;
}
#[no_mangle]
pub unsafe extern "C" fn gb_init_lcd(
    mut gb: *mut gb_s,
    mut lcd_draw_line: Option<unsafe extern "C" fn(*mut gb_s, *const uint8_t, uint_fast8_t) -> ()>,
) {
    (*gb).display.lcd_draw_line = lcd_draw_line;
    (*gb).direct.set_interlace((false_0 != 0) as bool);
    (*gb).display.set_interlace_count((false_0 != 0) as bool);
    (*gb).direct.set_frame_skip((false_0 != 0) as bool);
    (*gb).display.set_frame_skip_count((false_0 != 0) as bool);
    (*gb).display.window_clear = 0 as uint8_t;
    (*gb).display.WY = 0 as uint8_t;
}
#[no_mangle]
pub unsafe extern "C" fn gb_set_bootrom(
    mut gb: *mut gb_s,
    mut gb_bootrom_read: Option<unsafe extern "C" fn(*mut gb_s, uint_fast16_t) -> uint8_t>,
) {
    (*gb).gb_bootrom_read = gb_bootrom_read;
}
#[no_mangle]
pub unsafe extern "C" fn gb_tick_rtc(mut gb: *mut gb_s) {}
#[no_mangle]
pub unsafe extern "C" fn gb_set_rtc(mut gb: *mut gb_s, time: *const tm) {
    (*gb).rtc_real.bytes[0 as ::core::ffi::c_int as usize] = (*time).tm_sec as uint8_t;
    (*gb).rtc_real.bytes[1 as ::core::ffi::c_int as usize] = (*time).tm_min as uint8_t;
    (*gb).rtc_real.bytes[2 as ::core::ffi::c_int as usize] = (*time).tm_hour as uint8_t;
    (*gb).rtc_real.bytes[3 as ::core::ffi::c_int as usize] =
        ((*time).tm_yday & 0xff as ::core::ffi::c_int) as uint8_t;
    (*gb).rtc_real.bytes[4 as ::core::ffi::c_int as usize] =
        ((*time).tm_yday >> 8 as ::core::ffi::c_int) as uint8_t;
}
#[no_mangle]
pub unsafe extern "C" fn __gb_step_cpu_x(mut gb: *mut gb_s) {
    let mut opcode: uint8_t = 0;
    let mut inst_cycles: uint_fast16_t = 0;
    let mut interrupt_cycles: uint_fast16_t = 0;
    (*gb).counter.cpu_bus_timing = 1;
    (*gb).counter.cpu_bus_cycles = 0;
    (*gb).counter.cpu_timer_cycles = 0;
    static mut op_cycles: [uint8_t; 256] = [
        4 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        20 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        24 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        12 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
        4 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        8 as ::core::ffi::c_int as uint8_t,
        16 as ::core::ffi::c_int as uint8_t,
    ];
    if (*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
        || (*gb).c2rust_unnamed.gb_ime() as ::core::ffi::c_int != 0
            && (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & ANY_INTR
                != 0
    {
        (*gb).c2rust_unnamed.set_gb_halt((false_0 != 0) as bool);
        if (*gb).c2rust_unnamed.gb_ime() {
            interrupt_cycles = 20;
            (*gb).c2rust_unnamed.set_gb_ime((false_0 != 0) as bool);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & VBLANK_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = VBLANK_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ VBLANK_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & LCDC_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = LCDC_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ LCDC_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & TIMER_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = TIMER_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ TIMER_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & SERIAL_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = SERIAL_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ SERIAL_INTR) as uint8_t;
            } else if (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                & CONTROL_INTR
                != 0
            {
                (*gb).cpu_reg.pc.reg = CONTROL_INTR_ADDR as uint16_t;
                (*gb).hram_io[IO_IF as usize] =
                    ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int ^ CONTROL_INTR) as uint8_t;
            }
        }
    }
    let fresh0 = (*gb).cpu_reg.pc.reg;
    (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
    opcode = __gb_read(gb, fresh0);
    inst_cycles = op_cycles[opcode as usize] as uint_fast16_t + interrupt_cycles;
    match opcode as ::core::ffi::c_int {
        1 => {
            let fresh1 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, fresh1);
            let fresh2 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, fresh2);
        }
        2 => {
            __gb_write(gb, (*gb).cpu_reg.bc.reg as uint_fast16_t, (*gb).cpu_reg.a);
        }
        3 => {
            (*gb).cpu_reg.bc.reg = (*gb).cpu_reg.bc.reg.wrapping_add(1);
        }
        4 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.b.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        5 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.b.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        6 => {
            let fresh3 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, fresh3);
        }
        7 => {
            (*gb).cpu_reg.a = (((*gb).cpu_reg.a as ::core::ffi::c_int) << 1 as ::core::ffi::c_int
                | (*gb).cpu_reg.a as ::core::ffi::c_int >> 7 as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                    as uint8_t,
            );
        }
        8 => {
            let fresh4 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut l: uint8_t = __gb_read(gb, fresh4);
            let fresh5 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h: uint8_t = __gb_read(gb, fresh5);
            let mut temp: uint16_t = (l as ::core::ffi::c_int
                | (h as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            let fresh6 = temp;
            temp = temp.wrapping_add(1);
            __gb_write(gb, fresh6 as uint_fast16_t, (*gb).cpu_reg.sp.bytes.p);
            __gb_write(gb, temp as uint_fast16_t, (*gb).cpu_reg.sp.bytes.s);
        }
        9 => {
            let mut temp_0: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if (temp_0
                    ^ (*gb).cpu_reg.hl.reg as uint_fast32_t
                    ^ (*gb).cpu_reg.bc.reg as uint_fast32_t)
                    & 0x1000 as uint_fast32_t
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_0 & 0xffff0000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (temp_0 & 0xffff as uint_fast32_t) as uint16_t;
        }
        10 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.bc.reg);
        }
        11 => {
            (*gb).cpu_reg.bc.reg = (*gb).cpu_reg.bc.reg.wrapping_sub(1);
        }
        12 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.c.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        13 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.c.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        14 => {
            let fresh7 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, fresh7);
        }
        15 => {
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
                | ((*gb).cpu_reg.a as ::core::ffi::c_int) << 7 as ::core::ffi::c_int)
                as uint8_t;
        }
        16 => {
            if (*gb).cgb.cgbMode as ::core::ffi::c_int
                & (*gb).cgb.doubleSpeedPrep as ::core::ffi::c_int
                != 0
            {
                (*gb).cgb.doubleSpeedPrep = 0 as uint8_t;
                (*gb).cgb.doubleSpeed = ((*gb).cgb.doubleSpeed as ::core::ffi::c_int
                    ^ 1 as ::core::ffi::c_int) as uint8_t;
            }
        }
        17 => {
            let fresh8 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, fresh8);
            let fresh9 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, fresh9);
        }
        18 => {
            __gb_write(gb, (*gb).cpu_reg.de.reg as uint_fast16_t, (*gb).cpu_reg.a);
        }
        19 => {
            (*gb).cpu_reg.de.reg = (*gb).cpu_reg.de.reg.wrapping_add(1);
        }
        20 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.d.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        21 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.d.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        22 => {
            let fresh10 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, fresh10);
        }
        23 => {
            let mut temp_1: uint8_t = (*gb).cpu_reg.a;
            (*gb).cpu_reg.a = (((*gb).cpu_reg.a as ::core::ffi::c_int) << 1 as ::core::ffi::c_int
                | (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_1 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int
                    & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
        }
        24 => {
            let fresh11 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_2: int8_t = __gb_read(gb, fresh11) as int8_t;
            (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                + temp_2 as ::core::ffi::c_int) as uint16_t;
        }
        25 => {
            let mut temp_3: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.de.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if (temp_3
                    ^ (*gb).cpu_reg.hl.reg as uint_fast32_t
                    ^ (*gb).cpu_reg.de.reg as uint_fast32_t)
                    & 0x1000 as uint_fast32_t
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_3 & 0xffff0000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (temp_3 & 0xffff as uint_fast32_t) as uint16_t;
        }
        26 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.de.reg);
        }
        27 => {
            (*gb).cpu_reg.de.reg = (*gb).cpu_reg.de.reg.wrapping_sub(1);
        }
        28 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.e.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        29 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.e.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        30 => {
            let fresh12 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, fresh12);
        }
        31 => {
            let mut temp_4: uint8_t = (*gb).cpu_reg.a;
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
                | ((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) << 7 as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_4 as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
        }
        32 => {
            let fresh13 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let temp_5 = __gb_read(gb, fresh13) as int8_t;
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_5 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            }
        }
        33 => {
            let fresh14 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, fresh14);
            let fresh15 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, fresh15);
        }
        34 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
        }
        35 => {
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
        }
        36 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.h.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        37 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.h.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        38 => {
            let fresh16 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, fresh16);
        }
        39 => {
            let mut a: int16_t = (*gb).cpu_reg.a as int16_t;
            if (*gb).cpu_reg.f.f_bits.n() != 0 {
                if (*gb).cpu_reg.f.f_bits.h() != 0 {
                    a = (a as ::core::ffi::c_int - 0x6 as ::core::ffi::c_int
                        & 0xff as ::core::ffi::c_int) as int16_t;
                }
                if (*gb).cpu_reg.f.f_bits.c() != 0 {
                    a = (a as ::core::ffi::c_int - 0x60 as ::core::ffi::c_int) as int16_t;
                }
            } else {
                if (*gb).cpu_reg.f.f_bits.h() as ::core::ffi::c_int != 0
                    || a as ::core::ffi::c_int & 0xf as ::core::ffi::c_int > 9 as ::core::ffi::c_int
                {
                    a = (a as ::core::ffi::c_int + 0x6 as ::core::ffi::c_int) as int16_t;
                }
                if (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int != 0
                    || a as ::core::ffi::c_int > 0x9f as ::core::ffi::c_int
                {
                    a = (a as ::core::ffi::c_int + 0x60 as ::core::ffi::c_int) as int16_t;
                }
            }
            if a as ::core::ffi::c_int & 0x100 as ::core::ffi::c_int == 0x100 as ::core::ffi::c_int
            {
                (*gb).cpu_reg.f.f_bits.set_c(1 as uint8_t as uint8_t);
            }
            (*gb).cpu_reg.a = a as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
        }
        40 => {
            let fresh17 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let temp_6 = __gb_read(gb, fresh17) as int8_t;
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_6 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            }
        }
        41 => {
            (*gb).cpu_reg.f.f_bits.set_c(
                ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0x8000 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = (((*gb).cpu_reg.hl.reg as ::core::ffi::c_int)
                << 1 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0x1000 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        42 => {
            let fresh18 = (*gb).cpu_reg.hl.reg;
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh18);
        }
        43 => {
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
        }
        44 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.l.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        45 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.l.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        46 => {
            let fresh19 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, fresh19);
        }
        47 => {
            (*gb).cpu_reg.a = !((*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        48 => {
            let fresh20 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let temp_7 = __gb_read(gb, fresh20) as int8_t;
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_7 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            }
        }
        49 => {
            let fresh21 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.sp.bytes.p = __gb_read(gb, fresh21);
            let fresh22 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.sp.bytes.s = __gb_read(gb, fresh22);
        }
        50 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
        }
        51 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
        }
        52 => {
            let mut temp_8: uint8_t = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            temp_8 = temp_8.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_8 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int
                    as uint8_t as uint8_t,
            );
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, temp_8);
        }
        53 => {
            let mut temp_9: uint8_t = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            temp_9 = temp_9.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_9 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_9 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int
                    as uint8_t as uint8_t,
            );
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, temp_9);
        }
        54 => {
            let fresh23 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                __gb_read(gb, fresh23),
            );
        }
        55 => {
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_c(1 as uint8_t as uint8_t);
        }
        56 => {
            let fresh24 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let temp_10 = __gb_read(gb, fresh24) as int8_t;
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                (*gb).cpu_reg.pc.reg = ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int
                    + temp_10 as ::core::ffi::c_int)
                    as uint16_t;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            }
        }
        57 => {
            let mut temp_11: uint_fast32_t = ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int
                + (*gb).cpu_reg.sp.reg as ::core::ffi::c_int)
                as uint_fast32_t;
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.hl.reg as ::core::ffi::c_int & 0xfff as ::core::ffi::c_int)
                    + ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xfff as ::core::ffi::c_int)
                    & 0x1000 as ::core::ffi::c_int
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_11 & 0x10000 as uint_fast32_t != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.hl.reg = temp_11 as uint16_t;
        }
        58 => {
            let fresh25 = (*gb).cpu_reg.hl.reg;
            (*gb).cpu_reg.hl.reg = (*gb).cpu_reg.hl.reg.wrapping_sub(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh25);
        }
        59 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
        }
        60 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.a.wrapping_add(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        61 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.a.wrapping_sub(1);
            (*gb).cpu_reg.f.f_bits.set_h(
                ((*gb).cpu_reg.a as ::core::ffi::c_int & 0xf as ::core::ffi::c_int
                    == 0xf as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        62 => {
            let fresh26 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh26);
        }
        63 => {
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(0 as uint8_t as uint8_t);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_c(!((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) as uint8_t as uint8_t);
        }
        65 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.bc.bytes.c;
        }
        66 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.de.bytes.d;
        }
        67 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.de.bytes.e;
        }
        68 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.hl.bytes.h;
        }
        69 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.hl.bytes.l;
        }
        70 => {
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        71 => {
            (*gb).cpu_reg.bc.bytes.b = (*gb).cpu_reg.a;
        }
        72 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.bc.bytes.b;
        }
        74 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.de.bytes.d;
        }
        75 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.de.bytes.e;
        }
        76 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.hl.bytes.h;
        }
        77 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.hl.bytes.l;
        }
        78 => {
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        79 => {
            (*gb).cpu_reg.bc.bytes.c = (*gb).cpu_reg.a;
        }
        80 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.bc.bytes.b;
        }
        81 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.bc.bytes.c;
        }
        83 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.de.bytes.e;
        }
        84 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.hl.bytes.h;
        }
        85 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.hl.bytes.l;
        }
        86 => {
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        87 => {
            (*gb).cpu_reg.de.bytes.d = (*gb).cpu_reg.a;
        }
        88 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.bc.bytes.b;
        }
        89 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.bc.bytes.c;
        }
        90 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.de.bytes.d;
        }
        92 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.hl.bytes.h;
        }
        93 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.hl.bytes.l;
        }
        94 => {
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        95 => {
            (*gb).cpu_reg.de.bytes.e = (*gb).cpu_reg.a;
        }
        96 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.bc.bytes.b;
        }
        97 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.bc.bytes.c;
        }
        98 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.de.bytes.d;
        }
        99 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.de.bytes.e;
        }
        101 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.hl.bytes.l;
        }
        102 => {
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        103 => {
            (*gb).cpu_reg.hl.bytes.h = (*gb).cpu_reg.a;
        }
        104 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.bc.bytes.b;
        }
        105 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.bc.bytes.c;
        }
        106 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.de.bytes.d;
        }
        107 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.de.bytes.e;
        }
        108 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.hl.bytes.h;
        }
        110 => {
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        111 => {
            (*gb).cpu_reg.hl.bytes.l = (*gb).cpu_reg.a;
        }
        112 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.b,
            );
        }
        113 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.c,
            );
        }
        114 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.d,
            );
        }
        115 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.e,
            );
        }
        116 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.h,
            );
        }
        117 => {
            __gb_write(
                gb,
                (*gb).cpu_reg.hl.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.l,
            );
        }
        118 => {
            let mut halt_cycles: int_fast16_t = INT_FAST16_MAX;
            (*gb).c2rust_unnamed.set_gb_halt((true_0 != 0) as bool);
            if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_TX_START != 0 {
                let mut serial_cycles: ::core::ffi::c_int = (SERIAL_CYCLES as uint_fast16_t)
                    .wrapping_sub((*gb).counter.serial_count)
                    as ::core::ffi::c_int;
                if (serial_cycles as int_fast16_t) < halt_cycles {
                    halt_cycles = serial_cycles as int_fast16_t;
                }
            }
            if (*gb).hram_io[IO_TAC as usize] as ::core::ffi::c_int & IO_TAC_ENABLE_MASK != 0 {
                let mut tac_cycles: ::core::ffi::c_int =
                    __gb_timer_cycles_until_edge(gb) as ::core::ffi::c_int;
                if (tac_cycles as int_fast16_t) < halt_cycles {
                    halt_cycles = tac_cycles as int_fast16_t;
                }
            }
            if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_ENABLE != 0 {
                let mut lcd_cycles: ::core::ffi::c_int = 0;
                if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_HBLANK
                {
                    lcd_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_OAM_SCAN
                {
                    lcd_cycles = (LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                    == IO_STAT_MODE_LCD_DRAW
                {
                    lcd_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                } else {
                    lcd_cycles = (LCD_LINE_CYCLES as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count)
                        as ::core::ffi::c_int;
                }
                if (lcd_cycles as int_fast16_t) < halt_cycles {
                    halt_cycles = lcd_cycles as int_fast16_t;
                }
            }
            if halt_cycles <= 0 as int_fast16_t {
                halt_cycles = 4 as int_fast16_t;
            }
            inst_cycles = halt_cycles as uint_fast16_t;
        }
        119 => {
            __gb_write(gb, (*gb).cpu_reg.hl.reg as uint_fast16_t, (*gb).cpu_reg.a);
        }
        120 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.bc.bytes.b;
        }
        121 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.bc.bytes.c;
        }
        122 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.de.bytes.d;
        }
        123 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.de.bytes.e;
        }
        124 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.hl.bytes.h;
        }
        125 => {
            (*gb).cpu_reg.a = (*gb).cpu_reg.hl.bytes.l;
        }
        126 => {
            (*gb).cpu_reg.a = __gb_read(gb, (*gb).cpu_reg.hl.reg);
        }
        0 | 64 | 73 | 82 | 91 | 100 | 109 | 127 => {}
        128 => {
            let mut temp_12: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_12 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_12 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_12 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_12 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        129 => {
            let mut temp_13: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_13 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_13 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_13 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_13 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        130 => {
            let mut temp_14: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_14 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_14 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_14 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_14 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        131 => {
            let mut temp_15: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_15 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_15 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_15 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_15 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        132 => {
            let mut temp_16: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_16 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_16 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_16 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_16 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        133 => {
            let mut temp_17: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_17 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_17 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_17 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_17 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        134 => {
            let value_18 = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_18: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + value_18 as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_18 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ value_18 as ::core::ffi::c_int
                    ^ temp_18 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_18 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_18 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        135 => {
            let mut temp_19: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.a as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_19 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ temp_19 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_19 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_19 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        136 => {
            let mut temp_20: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_20 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_20 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_20 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_20 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        137 => {
            let mut temp_21: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_21 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_21 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_21 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_21 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        138 => {
            let mut temp_22: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_22 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_22 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_22 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_22 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        139 => {
            let mut temp_23: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_23 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_23 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_23 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_23 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        140 => {
            let mut temp_24: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_24 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_24 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_24 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_24 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        141 => {
            let mut temp_25: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_25 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_25 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_25 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_25 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        142 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_26: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + hl_operand as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_26 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_26 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_26 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_26 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        143 => {
            let mut temp_27: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.a as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_27 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ temp_27 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_27 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_27 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        144 => {
            let mut temp_28: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_28 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_28 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_28 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_28 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        145 => {
            let mut temp_29: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_29 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_29 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_29 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_29 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        146 => {
            let mut temp_30: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_30 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_30 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_30 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_30 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        147 => {
            let mut temp_31: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_31 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_31 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_31 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_31 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        148 => {
            let mut temp_32: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_32 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_32 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_32 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_32 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        149 => {
            let mut temp_33: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_33 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_33 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_33 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_33 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        150 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_34: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (hl_operand as ::core::ffi::c_int + 0 as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_34 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_34 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_34 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_34 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        151 => {
            (*gb).cpu_reg.a = 0 as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
        }
        152 => {
            let mut temp_35: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_35 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_35 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_35 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_35 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        153 => {
            let mut temp_36: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_36 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_36 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_36 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_36 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        154 => {
            let mut temp_37: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_37 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_37 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_37 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_37 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        155 => {
            let mut temp_38: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_38 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_38 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_38 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_38 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        156 => {
            let mut temp_39: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_39 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_39 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_39 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_39 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        157 => {
            let mut temp_40: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - ((*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_40 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_40 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_40 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_40 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        158 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_41: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (hl_operand as ::core::ffi::c_int
                    + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_41 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_41 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_41 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_41 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        159 => {
            (*gb).cpu_reg.a = (if (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int != 0 {
                0xff as ::core::ffi::c_int
            } else {
                0 as ::core::ffi::c_int
            }) as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.f.f_bits.c() == 0) as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_h((*gb).cpu_reg.f.f_bits.c() as uint8_t);
        }
        160 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        161 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        162 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        163 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        164 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        165 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        166 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        167 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                & (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        168 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        169 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        170 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        171 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        172 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        173 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        174 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        175 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        176 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        177 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        178 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        179 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        180 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        181 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        182 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | __gb_read(gb, (*gb).cpu_reg.hl.reg) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        183 => {
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | (*gb).cpu_reg.a as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        184 => {
            let mut temp_42: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_42 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.b as ::core::ffi::c_int
                    ^ temp_42 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_42 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        185 => {
            let mut temp_43: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_43 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int
                    ^ temp_43 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_43 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        186 => {
            let mut temp_44: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_44 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.d as ::core::ffi::c_int
                    ^ temp_44 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_44 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        187 => {
            let mut temp_45: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_45 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.de.bytes.e as ::core::ffi::c_int
                    ^ temp_45 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_45 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        188 => {
            let mut temp_46: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_46 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.h as ::core::ffi::c_int
                    ^ temp_46 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_46 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        189 => {
            let mut temp_47: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_47 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ (*gb).cpu_reg.hl.bytes.l as ::core::ffi::c_int
                    ^ temp_47 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_47 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        190 => {
            let hl_operand = __gb_read(gb, (*gb).cpu_reg.hl.reg);
            let mut temp_48: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - hl_operand as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_48 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ hl_operand as ::core::ffi::c_int
                    ^ temp_48 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_48 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        191 => {
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
        }
        192 => {
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                let fresh27 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh27);
                let fresh28 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh28);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        193 => {
            let fresh29 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.c = __gb_read(gb, fresh29);
            let fresh30 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.bc.bytes.b = __gb_read(gb, fresh30);
        }
        194 => {
            let low_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                (*gb).cpu_reg.pc.bytes.c = low;
                (*gb).cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            }
        }
        195 => {
            let fresh33 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut c_0: uint8_t = __gb_read(gb, fresh33);
            let fresh34 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut p_0: uint8_t = __gb_read(gb, fresh34);
            (*gb).cpu_reg.pc.bytes.c = c_0;
            (*gb).cpu_reg.pc.bytes.p = p_0;
        }
        196 => {
            let low_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if (*gb).cpu_reg.f.f_bits.z() == 0 {
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = low;
                (*gb).cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        197 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.b,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.bc.bytes.c,
            );
        }
        198 => {
            let fresh37 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val: uint8_t = __gb_read(gb, fresh37);
            let mut temp_49: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + val as ::core::ffi::c_int
                + 0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_49 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val as ::core::ffi::c_int
                    ^ temp_49 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_49 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_49 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        199 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0 as uint16_t;
        }
        200 => {
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                let fresh38 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh38);
                let fresh39 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh39);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        201 => {
            let fresh40 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh40);
            let fresh41 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh41);
        }
        202 => {
            let low_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                (*gb).cpu_reg.pc.bytes.c = low;
                (*gb).cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            }
        }
        203 => {
            inst_cycles = __gb_execute_cb(gb) as uint_fast16_t;
        }
        204 => {
            let low_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if (*gb).cpu_reg.f.f_bits.z() != 0 {
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = low;
                (*gb).cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        205 => {
            let fresh46 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut c_4: uint8_t = __gb_read(gb, fresh46);
            let fresh47 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut p_4: uint8_t = __gb_read(gb, fresh47);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.bytes.c = c_4;
            (*gb).cpu_reg.pc.bytes.p = p_4;
        }
        206 => {
            let fresh48 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_0: uint8_t = __gb_read(gb, fresh48);
            let mut temp_50: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                + val_0 as ::core::ffi::c_int
                + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_50 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_0 as ::core::ffi::c_int
                    ^ temp_50 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(0 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_50 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_50 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        207 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x8 as uint16_t;
        }
        208 => {
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                let fresh49 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh49);
                let fresh50 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh50);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        209 => {
            let fresh51 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.e = __gb_read(gb, fresh51);
            let fresh52 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.de.bytes.d = __gb_read(gb, fresh52);
        }
        210 => {
            let low_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                (*gb).cpu_reg.pc.bytes.c = low;
                (*gb).cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            }
        }
        212 => {
            let low_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if (*gb).cpu_reg.f.f_bits.c() == 0 {
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = low;
                (*gb).cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        213 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.d,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.de.bytes.e,
            );
        }
        214 => {
            let fresh57 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_1: uint8_t = __gb_read(gb, fresh57);
            let mut temp_51: uint16_t =
                ((*gb).cpu_reg.a as ::core::ffi::c_int - val_1 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_51 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_1 as ::core::ffi::c_int
                    ^ temp_51 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    != 0
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_51 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_51 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        215 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x10 as uint16_t;
        }
        216 => {
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                let fresh58 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh58);
                let fresh59 = (*gb).cpu_reg.sp.reg;
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
                (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh59);
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        217 => {
            let fresh60 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.c = __gb_read(gb, fresh60);
            let fresh61 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.pc.bytes.p = __gb_read(gb, fresh61);
            (*gb).c2rust_unnamed.set_gb_ime((true_0 != 0) as bool);
            (*gb).counter.ime_enable_delay = 0;
        }
        218 => {
            let low_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                (*gb).cpu_reg.pc.bytes.c = low;
                (*gb).cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(4 as uint_fast16_t);
            }
        }
        220 => {
            let low_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if (*gb).cpu_reg.f.f_bits.c() != 0 {
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.p,
                );
                (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
                __gb_write(
                    gb,
                    (*gb).cpu_reg.sp.reg as uint_fast16_t,
                    (*gb).cpu_reg.pc.bytes.c,
                );
                (*gb).cpu_reg.pc.bytes.c = low;
                (*gb).cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(12 as uint_fast16_t);
            }
        }
        222 => {
            let fresh66 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_2: uint8_t = __gb_read(gb, fresh66);
            let mut temp_52: uint16_t = ((*gb).cpu_reg.a as ::core::ffi::c_int
                - (val_2 as ::core::ffi::c_int + (*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int))
                as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_52 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_2 as ::core::ffi::c_int
                    ^ temp_52 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_52 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.a =
                (temp_52 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        223 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x18 as uint16_t;
        }
        224 => {
            let fresh67 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let addr = 0xff00 | __gb_read(gb, fresh67) as uint16_t;
            __gb_write(gb, addr as uint_fast16_t, (*gb).cpu_reg.a);
        }
        225 => {
            let fresh68 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.l = __gb_read(gb, fresh68);
            let fresh69 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.hl.bytes.h = __gb_read(gb, fresh69);
        }
        226 => {
            __gb_write(
                gb,
                (0xff00 as ::core::ffi::c_int | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                    as uint_fast16_t,
                (*gb).cpu_reg.a,
            );
        }
        229 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.h,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.hl.bytes.l,
            );
        }
        230 => {
            let fresh70 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_53: uint8_t = __gb_read(gb, fresh70);
            (*gb).cpu_reg.a =
                ((*gb).cpu_reg.a as ::core::ffi::c_int & temp_53 as ::core::ffi::c_int) as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(1 as uint8_t as uint8_t);
        }
        231 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x20 as uint16_t;
        }
        232 => {
            let fresh71 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut offset: int8_t = __gb_read(gb, fresh71) as int8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    + (offset as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    > 0xf as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    + (offset as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    > 0xff as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.sp.reg = ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int
                + offset as ::core::ffi::c_int) as uint16_t;
        }
        233 => {
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.hl.reg;
        }
        234 => {
            let fresh72 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut l_0: uint8_t = __gb_read(gb, fresh72);
            let fresh73 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h_0: uint8_t = __gb_read(gb, fresh73);
            let mut addr: uint16_t = (l_0 as ::core::ffi::c_int
                | (h_0 as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            __gb_write(gb, addr as uint_fast16_t, (*gb).cpu_reg.a);
        }
        238 => {
            let fresh74 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                ^ __gb_read(gb, fresh74) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        239 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x28 as uint16_t;
        }
        240 => {
            let fresh75 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(
                gb,
                (0xff00 as ::core::ffi::c_int | __gb_read(gb, fresh75) as ::core::ffi::c_int)
                    as uint16_t,
            );
        }
        241 => {
            let fresh76 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            let mut temp_8_0: uint8_t = __gb_read(gb, fresh76);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_8_0 as ::core::ffi::c_int >> 7 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(
                (temp_8_0 as ::core::ffi::c_int >> 6 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (temp_8_0 as ::core::ffi::c_int >> 5 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (temp_8_0 as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
            );
            let fresh77 = (*gb).cpu_reg.sp.reg;
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_add(1);
            (*gb).cpu_reg.a = __gb_read(gb, fresh77);
        }
        242 => {
            (*gb).cpu_reg.a = __gb_read(
                gb,
                (0xff00 as ::core::ffi::c_int | (*gb).cpu_reg.bc.bytes.c as ::core::ffi::c_int)
                    as uint16_t,
            );
        }
        243 => {
            (*gb).c2rust_unnamed.set_gb_ime((false_0 != 0) as bool);
            (*gb).counter.ime_enable_delay = 0;
        }
        245 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(gb, (*gb).cpu_reg.sp.reg as uint_fast16_t, (*gb).cpu_reg.a);
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (((*gb).cpu_reg.f.f_bits.z() as ::core::ffi::c_int) << 7 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.n() as ::core::ffi::c_int) << 6 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.h() as ::core::ffi::c_int) << 5 as ::core::ffi::c_int
                    | ((*gb).cpu_reg.f.f_bits.c() as ::core::ffi::c_int) << 4 as ::core::ffi::c_int)
                    as uint8_t,
            );
        }
        246 => {
            let fresh78 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            (*gb).cpu_reg.a = ((*gb).cpu_reg.a as ::core::ffi::c_int
                | __gb_read(gb, fresh78) as ::core::ffi::c_int)
                as uint8_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_z(
                ((*gb).cpu_reg.a as ::core::ffi::c_int == 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t as uint8_t,
            );
        }
        247 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x30 as uint16_t;
        }
        248 => {
            let fresh79 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut offset_0: int8_t = __gb_read(gb, fresh79) as int8_t;
            (*gb).cpu_reg.hl.reg = ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int
                + offset_0 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.reg = 0 as uint8_t;
            (*gb).cpu_reg.f.f_bits.set_h(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    + (offset_0 as ::core::ffi::c_int & 0xf as ::core::ffi::c_int)
                    > 0xf as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_c(
                (if ((*gb).cpu_reg.sp.reg as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    + (offset_0 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                    > 0xff as ::core::ffi::c_int
                {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
        }
        249 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.hl.reg;
        }
        250 => {
            let fresh80 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut l_1: uint8_t = __gb_read(gb, fresh80);
            let fresh81 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut h_1: uint8_t = __gb_read(gb, fresh81);
            let mut addr_0: uint16_t = (l_1 as ::core::ffi::c_int
                | (h_1 as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
            (*gb).cpu_reg.a = __gb_read(gb, addr_0);
        }
        251 => {
            (*gb).counter.ime_enable_delay = 2;
        }
        254 => {
            let fresh82 = (*gb).cpu_reg.pc.reg;
            (*gb).cpu_reg.pc.reg = (*gb).cpu_reg.pc.reg.wrapping_add(1);
            let mut val_3: uint8_t = __gb_read(gb, fresh82);
            let mut temp_54: uint16_t =
                ((*gb).cpu_reg.a as ::core::ffi::c_int - val_3 as ::core::ffi::c_int) as uint16_t;
            (*gb).cpu_reg.f.f_bits.set_c(
                (if temp_54 as ::core::ffi::c_int & 0xff00 as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    0 as ::core::ffi::c_int
                }) as uint8_t as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_h(
                (((*gb).cpu_reg.a as ::core::ffi::c_int
                    ^ val_3 as ::core::ffi::c_int
                    ^ temp_54 as ::core::ffi::c_int)
                    & 0x10 as ::core::ffi::c_int
                    > 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
            (*gb).cpu_reg.f.f_bits.set_n(1 as uint8_t as uint8_t);
            (*gb).cpu_reg.f.f_bits.set_z(
                (temp_54 as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t
                    as uint8_t,
            );
        }
        255 => {
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.p,
            );
            (*gb).cpu_reg.sp.reg = (*gb).cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                (*gb).cpu_reg.sp.reg as uint_fast16_t,
                (*gb).cpu_reg.pc.bytes.c,
            );
            (*gb).cpu_reg.pc.reg = 0x38 as uint16_t;
        }
        _ => {
            (*gb).gb_error.expect("non-null function pointer")(
                gb,
                GB_INVALID_OPCODE,
                ((*gb).cpu_reg.pc.reg as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint16_t,
            );
            unreachable!();
        }
    }
    if (*gb).counter.ime_enable_delay != 0 {
        (*gb).counter.ime_enable_delay -= 1;
        if (*gb).counter.ime_enable_delay == 0 {
            (*gb).c2rust_unnamed.set_gb_ime((true_0 != 0) as bool);
        }
    }
    loop {
        (*gb).counter.cpu_bus_timing = 0;
        let timer_cycles = inst_cycles.saturating_sub((*gb).counter.cpu_timer_cycles);
        __gb_tick_timer(gb, timer_cycles);
        let dma_cycles = inst_cycles.saturating_sub((*gb).counter.cpu_bus_cycles);
        __gb_tick_oam_dma(gb, dma_cycles);
        if (*gb).mbc as ::core::ffi::c_int == 3 as ::core::ffi::c_int
            && (*gb).rtc_real.reg.high as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int
        {
            (*gb).counter.rtc_count = ((*gb).counter.rtc_count as ::core::ffi::c_ulong)
                .wrapping_add(inst_cycles as ::core::ffi::c_ulong)
                as uint_fast32_t as uint_fast32_t;
            while ((*gb).counter.rtc_count >= 4194304.0f64 as uint_fast32_t) as ::core::ffi::c_int
                as ::core::ffi::c_long
                != 0
            {
                (*gb).counter.rtc_count = (*gb).counter.rtc_count.wrapping_sub(RTC_CYCLES);
                if ((*gb).rtc_real.reg.sec as ::core::ffi::c_int == 63 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as ::core::ffi::c_long
                    != 0
                {
                    (*gb).rtc_real.reg.sec = 0 as uint8_t;
                } else {
                    (*gb).rtc_real.reg.sec = (*gb).rtc_real.reg.sec.wrapping_add(1);
                    if (*gb).rtc_real.reg.sec as ::core::ffi::c_int != 60 as ::core::ffi::c_int {
                        continue;
                    }
                    (*gb).rtc_real.reg.sec = 0 as uint8_t;
                    if (*gb).rtc_real.reg.min as ::core::ffi::c_int == 63 as ::core::ffi::c_int {
                        (*gb).rtc_real.reg.min = 0 as uint8_t;
                    } else {
                        (*gb).rtc_real.reg.min = (*gb).rtc_real.reg.min.wrapping_add(1);
                        if (*gb).rtc_real.reg.min as ::core::ffi::c_int != 60 as ::core::ffi::c_int
                        {
                            continue;
                        }
                        (*gb).rtc_real.reg.min = 0 as uint8_t;
                        if (*gb).rtc_real.reg.hour as ::core::ffi::c_int == 31 as ::core::ffi::c_int
                        {
                            (*gb).rtc_real.reg.hour = 0 as uint8_t;
                        } else {
                            (*gb).rtc_real.reg.hour = (*gb).rtc_real.reg.hour.wrapping_add(1);
                            if (*gb).rtc_real.reg.hour as ::core::ffi::c_int
                                != 24 as ::core::ffi::c_int
                            {
                                continue;
                            }
                            (*gb).rtc_real.reg.hour = 0 as uint8_t;
                            (*gb).rtc_real.reg.yday = (*gb).rtc_real.reg.yday.wrapping_add(1);
                            if (*gb).rtc_real.reg.yday as ::core::ffi::c_int
                                != 0 as ::core::ffi::c_int
                            {
                                continue;
                            }
                            if (*gb).rtc_real.reg.high as ::core::ffi::c_int
                                & 1 as ::core::ffi::c_int
                                != 0
                            {
                                (*gb).rtc_real.reg.high = ((*gb).rtc_real.reg.high
                                    as ::core::ffi::c_int
                                    | 0x80 as ::core::ffi::c_int)
                                    as uint8_t;
                            }
                            (*gb).rtc_real.reg.high = ((*gb).rtc_real.reg.high
                                as ::core::ffi::c_int
                                ^ 1 as ::core::ffi::c_int)
                                as uint8_t;
                        }
                    }
                }
            }
        }
        if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_TX_START != 0 {
            let mut serial_cycles_0: ::core::ffi::c_uint = SERIAL_CYCLES_1KB as ::core::ffi::c_uint;
            if (*gb).counter.serial_count == 0 as uint_fast16_t && (*gb).gb_serial_tx.is_some() {
                (*gb).gb_serial_tx.expect("non-null function pointer")(
                    gb,
                    (*gb).hram_io[IO_SB as usize],
                );
            }
            if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & 0x3 as ::core::ffi::c_int != 0
            {
                serial_cycles_0 = SERIAL_CYCLES_32KB as ::core::ffi::c_uint;
            }
            (*gb).counter.serial_count = (*gb).counter.serial_count.wrapping_add(inst_cycles);
            if (*gb).counter.serial_count >= serial_cycles_0 as uint_fast16_t {
                let mut rx: uint8_t = 0;
                if (*gb).gb_serial_rx.is_some()
                    && (*gb).gb_serial_rx.expect("non-null function pointer")(gb, &raw mut rx)
                        as ::core::ffi::c_uint
                        == GB_SERIAL_RX_SUCCESS as ::core::ffi::c_int as ::core::ffi::c_uint
                {
                    (*gb).hram_io[IO_SB as usize] = rx;
                    (*gb).hram_io[IO_SC as usize] =
                        ((*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int
                            & 0x1 as ::core::ffi::c_int) as uint8_t;
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | SERIAL_INTR)
                            as uint8_t;
                } else if (*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int & SERIAL_SC_CLOCK_SRC
                    != 0
                {
                    (*gb).hram_io[IO_SB as usize] = 0xff as uint8_t;
                    (*gb).hram_io[IO_SC as usize] =
                        ((*gb).hram_io[IO_SC as usize] as ::core::ffi::c_int
                            & 0x1 as ::core::ffi::c_int) as uint8_t;
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | SERIAL_INTR)
                            as uint8_t;
                }
                (*gb).counter.serial_count = 0 as uint_fast16_t;
            }
        }

        if (*gb).hram_io[IO_LCDC as usize] as ::core::ffi::c_int & LCDC_ENABLE == 0 {
            (*gb).counter.lcd_off_count = ((*gb).counter.lcd_off_count as ::core::ffi::c_ulong)
                .wrapping_add(inst_cycles as ::core::ffi::c_ulong)
                as uint_fast32_t as uint_fast32_t;
            if (*gb).counter.lcd_off_count >= LCD_FRAME_CYCLES as uint_fast32_t {
                (*gb).counter.lcd_off_count = (*gb)
                    .counter
                    .lcd_off_count
                    .wrapping_sub(LCD_FRAME_CYCLES as uint_fast32_t);
                (*gb).c2rust_unnamed.set_gb_frame((true_0 != 0) as bool);
            }
        } else {
            if inst_cycles > 1 as uint_fast16_t {
                (*gb).counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_add(inst_cycles >> (*gb).cgb.doubleSpeed as ::core::ffi::c_int);
            } else {
                (*gb).counter.lcd_count = (*gb).counter.lcd_count.wrapping_add(inst_cycles);
            }
            if (*gb).counter.lcd_count >= LCD_LINE_CYCLES as uint_fast16_t {
                (*gb).counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_sub(LCD_LINE_CYCLES as uint_fast16_t);
                (*gb).hram_io[IO_LY as usize] =
                    ((*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                        as uint8_t;
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int == LCD_VERT_LINES {
                    (*gb).hram_io[IO_LY as usize] = 0 as uint8_t;
                }
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int
                    == (*gb).hram_io[IO_LYC as usize] as ::core::ffi::c_int
                {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int | STAT_LYC_COINC)
                            as uint8_t;
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_LYC_INTR != 0 {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                } else {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int
                            & 0xfb as ::core::ffi::c_int) as uint8_t;
                }
                if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int == LCD_HEIGHT {
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                            | IO_STAT_MODE_VBLANK) as uint8_t;
                    (*gb).c2rust_unnamed.set_gb_frame((true_0 != 0) as bool);
                    (*gb).hram_io[IO_IF as usize] =
                        ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | VBLANK_INTR)
                            as uint8_t;
                    (*gb).c2rust_unnamed.set_lcd_blank((false_0 != 0) as bool);
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_1_INTR != 0
                    {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                    if (*gb).direct.frame_skip() {
                        (*gb)
                            .display
                            .set_frame_skip_count(!(*gb).display.frame_skip_count() as bool);
                    }
                    if (*gb).direct.interlace() as ::core::ffi::c_int != 0
                        && (!(*gb).direct.frame_skip()
                            || (*gb).display.frame_skip_count() as ::core::ffi::c_int != 0)
                    {
                        (*gb)
                            .display
                            .set_interlace_count(!(*gb).display.interlace_count() as bool);
                    }
                    if (*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
                        && (*gb).hram_io[IO_IE as usize] == 0
                    {
                        break;
                    }
                } else if ((*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int) < LCD_HEIGHT {
                    if (*gb).hram_io[IO_LY as usize] as ::core::ffi::c_int
                        == 0 as ::core::ffi::c_int
                    {
                        (*gb).display.WY = (*gb).hram_io[IO_WY as usize];
                        (*gb).display.window_clear = 0 as uint8_t;
                    }
                    (*gb).hram_io[IO_STAT as usize] =
                        ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                            | IO_STAT_MODE_OAM_SCAN) as uint8_t;
                    (*gb).counter.lcd_count = 0 as uint_fast16_t;
                    if (*gb).cgb.cgbMode as ::core::ffi::c_int != 0
                        && (*gb).cgb.dmaActive == 0
                        && (*gb).cgb.dmaMode as ::core::ffi::c_int != 0
                    {
                        let mut i: uint8_t = 0 as uint8_t;
                        while (i as ::core::ffi::c_int) < 0x10 as ::core::ffi::c_int {
                            let mut val_4: uint32_t = __gb_read32(
                                gb,
                                (((*gb).cgb.dmaSource as ::core::ffi::c_int
                                    & 0xfff0 as ::core::ffi::c_int)
                                    + i as ::core::ffi::c_int)
                                    as uint16_t,
                            );
                            __gb_write32(
                                gb,
                                (((*gb).cgb.dmaDest as ::core::ffi::c_int
                                    & 0x1ff0 as ::core::ffi::c_int
                                    | 0x8000 as ::core::ffi::c_int)
                                    + i as ::core::ffi::c_int)
                                    as uint16_t,
                                val_4,
                            );
                            i = (i as ::core::ffi::c_int + 4 as ::core::ffi::c_int) as uint8_t;
                        }
                        (*gb).cgb.dmaSource = ((*gb).cgb.dmaSource as ::core::ffi::c_int
                            + 0x10 as ::core::ffi::c_int)
                            as uint16_t;
                        (*gb).cgb.dmaDest = ((*gb).cgb.dmaDest as ::core::ffi::c_int
                            + 0x10 as ::core::ffi::c_int)
                            as uint16_t;
                        (*gb).cgb.dmaSize = (*gb).cgb.dmaSize.wrapping_sub(1);
                        if (*gb).cgb.dmaSize == 0 {
                            (*gb).cgb.dmaActive = 1 as uint8_t;
                        }
                    }
                    if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_2_INTR != 0
                    {
                        (*gb).hram_io[IO_IF as usize] =
                            ((*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int | LCDC_INTR)
                                as uint8_t;
                    }
                    inst_cycles = LCD_MODE2_OAM_SCAN_DURATION as uint_fast16_t;
                }
            } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                == IO_STAT_MODE_LCD_DRAW
                && (*gb).counter.lcd_count >= LCD_MODE3_LCD_DRAW_END as uint_fast16_t
            {
                (*gb).hram_io[IO_STAT as usize] =
                    ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                        | IO_STAT_MODE_HBLANK) as uint8_t;
                if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE_0_INTR != 0 {
                    (*gb).hram_io[IO_IF as usize] = ((*gb).hram_io[IO_IF as usize]
                        as ::core::ffi::c_int
                        | LCDC_INTR) as uint8_t;
                }
                if (*gb).counter.lcd_count < LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t {
                    inst_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count);
                }
            } else if (*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & STAT_MODE
                == IO_STAT_MODE_OAM_SCAN
                && (*gb).counter.lcd_count >= LCD_MODE2_OAM_SCAN_END as uint_fast16_t
            {
                (*gb).hram_io[IO_STAT as usize] =
                    ((*gb).hram_io[IO_STAT as usize] as ::core::ffi::c_int & !STAT_MODE
                        | IO_STAT_MODE_LCD_DRAW) as uint8_t;
                if !(*gb).c2rust_unnamed.lcd_blank() {
                    __gb_draw_line(gb);
                }
                if (*gb).counter.lcd_count < LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t {
                    inst_cycles = (LCD_MODE3_LCD_DRAW_MIN_DURATION as uint_fast16_t)
                        .wrapping_sub((*gb).counter.lcd_count);
                }
            }
        }
        #[cfg(test)]
        if crate::sm83_test_bus::active() {
            break;
        }
        if !((*gb).c2rust_unnamed.gb_halt() as ::core::ffi::c_int != 0
            && (*gb).hram_io[IO_IF as usize] as ::core::ffi::c_int
                & (*gb).hram_io[IO_IE as usize] as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int)
        {
            break;
        }
    }
}

#[cfg(test)]
mod timer_tests {
    use super::*;

    #[test]
    fn timer_overflow_reloads_after_four_t_cycles() {
        let mut gb: gb_s = unsafe { ::core::mem::zeroed() };
        gb.hram_io[IO_TAC as usize] = 0b101;
        gb.hram_io[IO_TIMA as usize] = 0xff;
        gb.hram_io[IO_TMA as usize] = 0x5a;
        gb.counter.div_count = 15;

        unsafe { __gb_tick_timer(&mut gb, 1) };
        assert_eq!(gb.hram_io[IO_TIMA as usize], 0);
        assert_eq!(gb.hram_io[IO_IF as usize] & TIMER_INTR as u8, 0);

        unsafe { __gb_tick_timer(&mut gb, 3) };
        assert_eq!(gb.hram_io[IO_TIMA as usize], 0);
        assert_eq!(gb.hram_io[IO_IF as usize] & TIMER_INTR as u8, 0);

        unsafe { __gb_tick_timer(&mut gb, 1) };
        assert_eq!(gb.hram_io[IO_TIMA as usize], 0x5a);
        assert_ne!(gb.hram_io[IO_IF as usize] & TIMER_INTR as u8, 0);
    }
}
