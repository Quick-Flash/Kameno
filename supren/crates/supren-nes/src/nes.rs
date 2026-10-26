/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::bus::BusCallbacks;
use crate::output::OutputCallbacks;
use ::c2rust_bitfields;
extern "C" {
    fn nes_malloc(num: ::core::ffi::c_int) -> *mut ::core::ffi::c_void;
    fn nes_free(address: *mut ::core::ffi::c_void);
    fn nes_memset(
        str: *mut ::core::ffi::c_void,
        c: ::core::ffi::c_int,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_cpu_reset(nes: *mut nes_t);
    fn nes_opcode(nes: *mut nes_t, ticks: uint16_t);
    fn nes_apu_frame(nes: *mut nes_t);
    fn nes_initex(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_deinitex(nes: *mut nes_t) -> ::core::ffi::c_int;
}
pub type __int8_t = i8;
pub type __uint8_t = u8;
pub type __int16_t = i16;
pub type __uint16_t = u16;
pub type __int32_t = i32;
pub type __uint32_t = u32;
pub type __uint64_t = u64;
pub type int8_t = __int8_t;
pub type int16_t = __int16_t;
pub type int32_t = __int32_t;
pub type uint8_t = __uint8_t;
pub type uint16_t = __uint16_t;
pub type uint32_t = __uint32_t;
pub type uint64_t = __uint64_t;
pub type size_t = usize;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes {
    pub nes_quit: uint8_t,
    pub scanline: uint16_t,
    pub nes_rom: nes_rom_info_t,
    pub nes_cpu: nes_cpu_t,
    pub nes_ppu: nes_ppu_t,
    pub timing: nes_timing_t,
    pub nes_apu: nes_apu_t,
    pub nes_mapper: nes_mapper_t,
    pub nes_draw_data: [uint32_t; 256],
    pub output: OutputCallbacks,
    pub bus: BusCallbacks,
    pub prg_offsets: [u32; 4],
    pub chr_offsets: [u32; 8],
    pub(crate) owned_storage: bool,
    pub(crate) owned_protection_ram: *mut u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_mapper_t {
    pub mapper_init: Option<unsafe extern "C" fn(*mut nes_t) -> ()>,
    pub mapper_deinit: Option<unsafe extern "C" fn(*mut nes_t) -> ()>,
    pub mapper_write: Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>,
    pub mapper_read_prg: Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t>,
    pub mapper_sram: Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>,
    pub mapper_read_sram: Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t>,
    pub mapper_apu: Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>,
    pub mapper_read_apu: Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t>,
    pub mapper_io_write: Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>,
    pub mapper_cpu_clock: Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> ()>,
    pub mapper_vsync: Option<unsafe extern "C" fn(*mut nes_t) -> ()>,
    pub mapper_hsync: Option<unsafe extern "C" fn(*mut nes_t) -> ()>,
    pub mapper_ppu: Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> ()>,
    pub mapper_ppu_tile_min: uint8_t,
    pub mapper_ppu_tile_max: uint8_t,
    pub mapper_render_screen: Option<unsafe extern "C" fn(*mut nes_t, uint8_t) -> ()>,
    pub mapper_exram: *mut uint8_t,
    pub mapper_chr_hi: uint8_t,
    pub mapper_register: *mut ::core::ffi::c_void,
    pub mapper_battery: *mut uint8_t,
    pub mapper_battery_size: uint32_t,
    pub mapper_data: *mut ::core::ffi::c_void,
    pub mapper_state_size: uint16_t,
    pub mapper_state_save:
        Option<unsafe extern "C" fn(*mut nes_t, *mut nes_state_writer_t) -> ::core::ffi::c_int>,
    pub mapper_state_load:
        Option<unsafe extern "C" fn(*mut nes_t, *mut nes_state_reader_t) -> ::core::ffi::c_int>,
    pub mapper_state_reapply: Option<unsafe extern "C" fn(*mut nes_t) -> ()>,
    pub mapper_audio: uint8_t,
}
pub type nes_t = nes;
pub type nes_state_reader_t = nes_state_reader;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_state_reader {
    pub file: *mut ::core::ffi::c_void,
    pub crc: uint32_t,
    pub bytes: uint32_t,
    pub limit: uint32_t,
    pub error: ::core::ffi::c_int,
}
pub type nes_state_writer_t = nes_state_writer;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_state_writer {
    pub file: *mut ::core::ffi::c_void,
    pub crc: uint32_t,
    pub bytes: uint32_t,
    pub error: ::core::ffi::c_int,
}
pub type nes_apu_t = nes_apu;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_apu {
    pub pulse1: pulse_t,
    pub pulse2: pulse_t,
    pub triangle: triangle_t,
    pub noise: noise_t,
    pub dmc: dmc_t,
    pub c2rust_unnamed: C2RustUnnamed_3,
    pub c2rust_unnamed_0: C2RustUnnamed_1,
    pub clock_count: uint64_t,
    pub irq_line: uint8_t,
    pub exp_audio: nes_apu_exp_t,
    pub sample_buffer: [uint8_t; 882],
    pub sample_index: uint16_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_apu_exp_t {
    pub vrc6_pulse: [C2RustUnnamed_0; 2],
    pub vrc6_saw: C2RustUnnamed,
    pub vrc6_shift: uint8_t,
    pub vrc6_halt: uint8_t,
    pub n163_ram: [uint8_t; 128],
    pub n163_channel_out: [int16_t; 8],
    pub n163_ram_position: uint8_t,
    pub n163_auto_increment: uint8_t,
    pub n163_update_counter: uint8_t,
    pub n163_current_channel: int8_t,
    pub n163_last_output: int16_t,
    pub n163_disable: uint8_t,
    pub n163_acc: uint32_t,
    pub s5b_regs: [uint8_t; 16],
    pub s5b_current_register: uint8_t,
    pub s5b_volume_lut: [uint8_t; 16],
    pub s5b_timer: [int16_t; 3],
    pub s5b_step: [uint8_t; 3],
    pub s5b_acc: uint32_t,
    pub mmc5_square: [nes_apu_mmc5_square_t; 2],
    pub mmc5_pcm_output: uint8_t,
    pub mmc5_pcm_read_mode: uint8_t,
    pub mmc5_pcm_irq_enabled: uint8_t,
    pub vrc7: vrc7_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct vrc7_t {
    pub reg: [uint8_t; 64],
    pub inst_dump: [uint8_t; 8],
    pub slot: [vrc7_slot_t; 12],
    pub volume: [uint8_t; 6],
    pub key_status: uint8_t,
    pub active: uint8_t,
    pub muted: uint8_t,
    pub current_reg: uint8_t,
    pub eg_acc: uint32_t,
    pub out: int16_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct vrc7_slot_t {
    pub phase: uint32_t,
    pub inc: uint32_t,
    pub eg: uint16_t,
    pub eg_state: uint8_t,
    pub key: uint8_t,
    pub mul: uint8_t,
    pub tl: uint8_t,
    pub ar: uint8_t,
    pub dr: uint8_t,
    pub sl: uint8_t,
    pub rr: uint8_t,
    pub am: uint8_t,
    pub vib: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_apu_mmc5_square_t {
    pub duty: uint8_t,
    pub volume: uint8_t,
    pub constant_volume: uint8_t,
    pub halt: uint8_t,
    pub enabled: uint8_t,
    pub duty_pos: uint8_t,
    pub period: uint16_t,
    pub timer: int32_t,
    pub length_counter: uint8_t,
    pub length_reload: uint8_t,
    pub env_start: uint8_t,
    pub env_divider: uint8_t,
    pub env_decay: uint8_t,
    pub tick_acc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed {
    pub acc_rate: uint8_t,
    pub accumulator: uint8_t,
    pub frequency: uint16_t,
    pub enabled: uint8_t,
    pub timer: int32_t,
    pub step: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_0 {
    pub volume: uint8_t,
    pub duty: uint8_t,
    pub ignore_duty: uint8_t,
    pub frequency: uint16_t,
    pub enabled: uint8_t,
    pub timer: int32_t,
    pub step: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_1 {
    pub c2rust_unnamed: C2RustUnnamed_2,
    pub frame_counter: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_2 {
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "0..=5")]
    #[bitfield(name = "irq_inhibit_flag", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "mode", ty = "uint8_t", bits = "7..=7")]
    pub c2rust_unnamed_irq_inhibit_flag_mode: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_3 {
    pub c2rust_unnamed: C2RustUnnamed_4,
    pub status: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_4 {
    #[bitfield(name = "status_pulse1", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "status_pulse2", ty = "uint8_t", bits = "1..=1")]
    #[bitfield(name = "status_triangle", ty = "uint8_t", bits = "2..=2")]
    #[bitfield(name = "status_noise", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "status_dmc", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "frame_interrupt", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "dmc_interrupt", ty = "uint8_t", bits = "7..=7")]
    pub status_pulse1_status_pulse2_status_triangle_status_noise_status_dmc_c2rust_unnamed_frame_interrupt_dmc_interrupt:
        [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct dmc_t {
    pub c2rust_unnamed: C2RustUnnamed_7,
    pub c2rust_unnamed_0: C2RustUnnamed_5,
    pub sample_address: uint8_t,
    pub sample_length: uint8_t,
    pub enabled: uint8_t,
    pub irq_flag: uint8_t,
    pub cur_address: uint16_t,
    pub bytes_remaining: uint16_t,
    pub timer_period: uint16_t,
    pub sample_buffer: uint8_t,
    pub shift_reg: uint8_t,
    pub bits_remaining: uint8_t,
    pub silence: uint8_t,
    pub out_level: uint8_t,
    pub timer_acc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_5 {
    pub c2rust_unnamed: C2RustUnnamed_6,
    pub control1: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_6 {
    #[bitfield(name = "load_counter", ty = "uint8_t", bits = "0..=6")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "7..=7")]
    pub load_counter_c2rust_unnamed: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_7 {
    pub c2rust_unnamed: C2RustUnnamed_8,
    pub control0: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_8 {
    #[bitfield(name = "frequency", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "4..=5")]
    #[bitfield(name = "loop_0", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "irq_enable", ty = "uint8_t", bits = "7..=7")]
    pub frequency_c2rust_unnamed_loop_0_irq_enable: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct noise_t {
    pub c2rust_unnamed: C2RustUnnamed_15,
    pub c2rust_unnamed_0: C2RustUnnamed_13,
    pub c2rust_unnamed_1: C2RustUnnamed_11,
    pub c2rust_unnamed_2: C2RustUnnamed_9,
    pub length_counter: uint8_t,
    pub envelope_restart: uint8_t,
    pub envelope_divider: uint8_t,
    pub envelope_volume: uint8_t,
    pub lfsr_acc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_9 {
    pub c2rust_unnamed: C2RustUnnamed_10,
    pub lfsr: uint16_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_10 {
    #[bitfield(name = "lfsr_d0", ty = "uint16_t", bits = "0..=0")]
    #[bitfield(name = "lfsr_d1", ty = "uint16_t", bits = "1..=1")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint16_t", bits = "2..=5")]
    #[bitfield(name = "lfsr_d6", ty = "uint16_t", bits = "6..=6")]
    #[bitfield(name = "c2rust_unnamed_0", ty = "uint16_t", bits = "7..=15")]
    pub lfsr_d0_lfsr_d1_c2rust_unnamed_lfsr_d6_c2rust_unnamed_0: [u8; 2],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_11 {
    pub c2rust_unnamed: C2RustUnnamed_12,
    pub control3: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_12 {
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "0..=2")]
    #[bitfield(name = "len_counter_load", ty = "uint8_t", bits = "3..=7")]
    pub c2rust_unnamed_len_counter_load: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_13 {
    pub c2rust_unnamed: C2RustUnnamed_14,
    pub control2: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_14 {
    #[bitfield(name = "noise_period", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "4..=6")]
    #[bitfield(name = "loop_noise", ty = "uint8_t", bits = "7..=7")]
    pub noise_period_c2rust_unnamed_loop_noise: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_15 {
    pub c2rust_unnamed: C2RustUnnamed_16,
    pub control0: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_16 {
    #[bitfield(name = "volume_envelope", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "constant_volume", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "len_counter_halt", ty = "uint8_t", bits = "5..=5")]
    pub volume_envelope_constant_volume_len_counter_halt: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct triangle_t {
    pub c2rust_unnamed: C2RustUnnamed_19,
    pub timer_low: uint8_t,
    pub c2rust_unnamed_0: C2RustUnnamed_17,
    pub length_counter: uint8_t,
    pub linear_counter: uint8_t,
    pub linear_restart: uint8_t,
    pub cur_period: uint16_t,
    pub phase_acc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_17 {
    pub c2rust_unnamed: C2RustUnnamed_18,
    pub control3: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_18 {
    #[bitfield(name = "timer_high", ty = "uint8_t", bits = "0..=2")]
    #[bitfield(name = "len_counter_load", ty = "uint8_t", bits = "3..=7")]
    pub timer_high_len_counter_load: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_19 {
    pub c2rust_unnamed: C2RustUnnamed_20,
    pub control0: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_20 {
    #[bitfield(name = "linear_counter_load", ty = "uint8_t", bits = "0..=6")]
    #[bitfield(name = "len_counter_halt", ty = "uint8_t", bits = "7..=7")]
    pub linear_counter_load_len_counter_halt: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct pulse_t {
    pub c2rust_unnamed: C2RustUnnamed_25,
    pub c2rust_unnamed_0: C2RustUnnamed_23,
    pub timer_low: uint8_t,
    pub c2rust_unnamed_1: C2RustUnnamed_21,
    pub length_counter: uint8_t,
    pub sweep_reload: uint8_t,
    pub envelope_restart: uint8_t,
    pub cur_period: uint16_t,
    pub sweep_divider: uint8_t,
    pub envelope_divider: uint8_t,
    pub envelope_volume: uint8_t,
    pub phase_acc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_21 {
    pub c2rust_unnamed: C2RustUnnamed_22,
    pub control3: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_22 {
    #[bitfield(name = "timer_high", ty = "uint8_t", bits = "0..=2")]
    #[bitfield(name = "len_counter_load", ty = "uint8_t", bits = "3..=7")]
    pub timer_high_len_counter_load: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_23 {
    pub c2rust_unnamed: C2RustUnnamed_24,
    pub control1: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_24 {
    #[bitfield(name = "shift", ty = "uint8_t", bits = "0..=2")]
    #[bitfield(name = "negate", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "period", ty = "uint8_t", bits = "4..=6")]
    #[bitfield(name = "enabled", ty = "uint8_t", bits = "7..=7")]
    pub shift_negate_period_enabled: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_25 {
    pub c2rust_unnamed: C2RustUnnamed_26,
    pub control0: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_26 {
    #[bitfield(name = "envelope_lowers", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "constant_volume", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "len_counter_halt", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "duty", ty = "uint8_t", bits = "6..=7")]
    pub envelope_lowers_constant_volume_len_counter_halt_duty: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_timing_t {
    pub line_clocks: uint16_t,
    pub line_split: uint8_t,
    pub remainder_add: uint8_t,
    pub remainder_mod: uint8_t,
    pub vblank_lines: uint8_t,
    pub apu_frame_divisor: uint8_t,
    pub cpu_clock: uint32_t,
    pub samples_per_frame: uint16_t,
    pub frame_rate: uint8_t,
}
pub type nes_ppu_t = nes_ppu;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_ppu {
    pub c2rust_unnamed: C2RustUnnamed_45,
    pub c2rust_unnamed_0: C2RustUnnamed_43,
    pub c2rust_unnamed_1: C2RustUnnamed_41,
    pub c2rust_unnamed_2: C2RustUnnamed_40,
    pub oam_addr: uint8_t,
    pub buffer: uint8_t,
    pub c2rust_unnamed_3: C2RustUnnamed_38,
    pub c2rust_unnamed_4: C2RustUnnamed_36,
    pub ppu_vram: [[uint8_t; 1024]; 4],
    pub c2rust_unnamed_5: C2RustUnnamed_31,
    pub palette_indexes: [uint8_t; 32],
    pub bg_opaque: [uint8_t; 256],
    pub c2rust_unnamed_6: C2RustUnnamed_29,
    pub c2rust_unnamed_7: C2RustUnnamed_27,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_27 {
    pub c2rust_unnamed: C2RustUnnamed_28,
    pub chr_banks: [*mut uint8_t; 16],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_28 {
    pub pattern_table: [*mut uint8_t; 8],
    pub name_table: [*mut uint8_t; 4],
    pub name_table_mirrors: [*mut uint8_t; 4],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_29 {
    pub c2rust_unnamed: C2RustUnnamed_30,
    pub palette: [uint32_t; 32],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_30 {
    pub background_palette: [uint32_t; 16],
    pub sprite_palette: [uint32_t; 16],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_31 {
    pub sprite_info: [sprite_info_t; 64],
    pub oam_data: [uint8_t; 256],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct sprite_info_t {
    pub y: uint8_t,
    pub c2rust_unnamed: C2RustUnnamed_34,
    pub c2rust_unnamed_0: C2RustUnnamed_32,
    pub x: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_32 {
    pub c2rust_unnamed: C2RustUnnamed_33,
    pub attributes: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_33 {
    #[bitfield(name = "sprite_palette", ty = "uint8_t", bits = "0..=1")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "2..=4")]
    #[bitfield(name = "priority", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "flip_h", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "flip_v", ty = "uint8_t", bits = "7..=7")]
    pub sprite_palette_c2rust_unnamed_priority_flip_h_flip_v: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_34 {
    pub c2rust_unnamed: C2RustUnnamed_35,
    pub tile_index_number: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_35 {
    #[bitfield(name = "pattern_8x16", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "tile_index_8x16", ty = "uint8_t", bits = "1..=7")]
    pub pattern_8x16_tile_index_8x16: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_36 {
    pub t: C2RustUnnamed_37,
    pub t_reg: uint16_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_37 {
    #[bitfield(name = "coarse_x", ty = "uint16_t", bits = "0..=4")]
    #[bitfield(name = "coarse_y", ty = "uint16_t", bits = "5..=9")]
    #[bitfield(name = "nametable", ty = "uint16_t", bits = "10..=11")]
    #[bitfield(name = "fine_y", ty = "uint16_t", bits = "12..=14")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint16_t", bits = "15..=15")]
    pub coarse_x_coarse_y_nametable_fine_y_c2rust_unnamed: [u8; 2],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_38 {
    pub v: C2RustUnnamed_39,
    pub v_reg: uint16_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_39 {
    #[bitfield(name = "coarse_x", ty = "uint16_t", bits = "0..=4")]
    #[bitfield(name = "coarse_y", ty = "uint16_t", bits = "5..=9")]
    #[bitfield(name = "nametable", ty = "uint16_t", bits = "10..=11")]
    #[bitfield(name = "fine_y", ty = "uint16_t", bits = "12..=14")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint16_t", bits = "15..=15")]
    pub coarse_x_coarse_y_nametable_fine_y_c2rust_unnamed: [u8; 2],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_40 {
    #[bitfield(name = "x", ty = "uint8_t", bits = "0..=2")]
    #[bitfield(name = "w", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "4..=7")]
    pub x_w_c2rust_unnamed: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_41 {
    pub c2rust_unnamed: C2RustUnnamed_42,
    pub ppu_status: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_42 {
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "0..=4")]
    #[bitfield(name = "STATUS_O", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "STATUS_S", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "STATUS_V", ty = "uint8_t", bits = "7..=7")]
    pub c2rust_unnamed_STATUS_O_STATUS_S_STATUS_V: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_43 {
    pub c2rust_unnamed: C2RustUnnamed_44,
    pub ppu_mask: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_44 {
    #[bitfield(name = "MASK_Gr", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "MASK_m", ty = "uint8_t", bits = "1..=1")]
    #[bitfield(name = "MASK_M", ty = "uint8_t", bits = "2..=2")]
    #[bitfield(name = "MASK_b", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "MASK_s", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "MASK_R", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "MASK_G", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "MASK_B", ty = "uint8_t", bits = "7..=7")]
    pub MASK_Gr_MASK_m_MASK_M_MASK_b_MASK_s_MASK_R_MASK_G_MASK_B: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_45 {
    pub c2rust_unnamed: C2RustUnnamed_46,
    pub ppu_ctrl: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_46 {
    #[bitfield(name = "CTRL_N", ty = "uint8_t", bits = "0..=1")]
    #[bitfield(name = "CTRL_I", ty = "uint8_t", bits = "2..=2")]
    #[bitfield(name = "CTRL_S", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "CTRL_B", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "CTRL_H", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "CTRL_P", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "CTRL_V", ty = "uint8_t", bits = "7..=7")]
    pub CTRL_N_CTRL_I_CTRL_S_CTRL_B_CTRL_H_CTRL_P_CTRL_V: [u8; 1],
}
pub type nes_cpu_t = nes_cpu;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_cpu {
    pub A: uint8_t,
    pub X: uint8_t,
    pub Y: uint8_t,
    pub SP: uint8_t,
    pub PC: uint16_t,
    pub c2rust_unnamed: C2RustUnnamed_49,
    pub irq_counter: uint8_t,
    pub irq_nmi: uint8_t,
    pub irq_nmi_delay: uint8_t,
    pub irq_pending: uint8_t,
    pub opcode: uint8_t,
    pub write_burst: uint8_t,
    pub cycles: uint16_t,
    pub cpu_ram: [uint8_t; 2048],
    pub prg_banks: [*mut uint8_t; 4],
    pub joypad: nes_joypad_t,
}
pub type nes_joypad_t = nes_joypad;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_joypad {
    pub offset1: uint8_t,
    pub offset2: uint8_t,
    pub mask: uint8_t,
    pub exp_keyboard: uint8_t,
    pub c2rust_unnamed: C2RustUnnamed_47,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_47 {
    pub c2rust_unnamed: C2RustUnnamed_48,
    pub joypad: uint16_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_48 {
    #[bitfield(name = "R2", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "L2", ty = "uint8_t", bits = "1..=1")]
    #[bitfield(name = "D2", ty = "uint8_t", bits = "2..=2")]
    #[bitfield(name = "U2", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "ST2", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "SE2", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "B2", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "A2", ty = "uint8_t", bits = "7..=7")]
    #[bitfield(name = "R1", ty = "uint8_t", bits = "8..=8")]
    #[bitfield(name = "L1", ty = "uint8_t", bits = "9..=9")]
    #[bitfield(name = "D1", ty = "uint8_t", bits = "10..=10")]
    #[bitfield(name = "U1", ty = "uint8_t", bits = "11..=11")]
    #[bitfield(name = "ST1", ty = "uint8_t", bits = "12..=12")]
    #[bitfield(name = "SE1", ty = "uint8_t", bits = "13..=13")]
    #[bitfield(name = "B1", ty = "uint8_t", bits = "14..=14")]
    #[bitfield(name = "A1", ty = "uint8_t", bits = "15..=15")]
    pub R2_L2_D2_U2_ST2_SE2_B2_A2_R1_L1_D1_U1_ST1_SE1_B1_A1: [u8; 2],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_49 {
    pub c2rust_unnamed: C2RustUnnamed_50,
    pub P: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_50 {
    #[bitfield(name = "C", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "Z", ty = "uint8_t", bits = "1..=1")]
    #[bitfield(name = "I", ty = "uint8_t", bits = "2..=2")]
    #[bitfield(name = "D", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "B", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "U", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "V", ty = "uint8_t", bits = "6..=6")]
    #[bitfield(name = "N", ty = "uint8_t", bits = "7..=7")]
    pub C_Z_I_D_B_U_V_N: [u8; 1],
}
pub type nes_rom_info_t = nes_rom_info;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_rom_info {
    pub prg_rom_size: uint16_t,
    pub chr_rom_size: uint16_t,
    pub prg_rom: *mut uint8_t,
    pub chr_rom: *mut uint8_t,
    pub sram: *mut uint8_t,
    pub mapper_number: uint16_t,
    pub mirroring_type: uint8_t,
    pub four_screen: uint8_t,
    pub save_ram: uint8_t,
    pub rom_crc: uint32_t,
    pub vrc4d: uint8_t,
    pub mirror_override: uint8_t,
    pub mmc1_strict: uint8_t,
    pub prg_ram: uint8_t,
    pub sram_dirty: uint8_t,
    pub sram_persist: uint8_t,
    pub rom_path: [::core::ffi::c_char; 256],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct sprite_line_t {
    pub sprite_numbers: uint8_t,
    pub sprite: [sprite_line_entry_t; 8],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct sprite_line_entry_t {
    pub sprite_id: uint8_t,
    pub sprite_info: sprite_info_t,
    pub bit0: uint8_t,
    pub bit1: uint8_t,
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const NES_DRAW_SIZE: ::core::ffi::c_int = NES_WIDTH * NES_HEIGHT;
pub const NES_APU_SAMPLE_RATE: ::core::ffi::c_int = 44100 as ::core::ffi::c_int;
pub const NES_WIDTH: ::core::ffi::c_int = 256 as ::core::ffi::c_int;
pub const NES_HEIGHT: ::core::ffi::c_int = 240 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;

#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_timing_set_pal")
)]
pub unsafe extern "C" fn nes_timing_set_pal(mut nes: *mut nes_t) {
    (*nes).timing.line_clocks = 106 as uint16_t;
    (*nes).timing.line_split = 80 as uint8_t;
    (*nes).timing.remainder_add = 9 as uint8_t;
    (*nes).timing.remainder_mod = 16 as uint8_t;
    (*nes).timing.vblank_lines = 70 as uint8_t;
    (*nes).timing.frame_rate = 50 as uint8_t;
    (*nes).timing.apu_frame_divisor = 78 as uint8_t;
    (*nes).timing.cpu_clock = 1662607 as ::core::ffi::c_uint as uint32_t;
    (*nes).timing.samples_per_frame = (NES_APU_SAMPLE_RATE as ::core::ffi::c_uint)
        .wrapping_div(50 as ::core::ffi::c_uint) as uint16_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_timing_set_ntsc")
)]
pub(crate) unsafe fn nes_timing_set_ntsc(nes: *mut nes_t) {
    (*nes).timing.line_clocks = 113 as uint16_t;
    (*nes).timing.line_split = 85 as uint8_t;
    (*nes).timing.remainder_add = 2 as uint8_t;
    (*nes).timing.remainder_mod = 3 as uint8_t;
    (*nes).timing.vblank_lines = 20 as uint8_t;
    (*nes).timing.frame_rate = 60 as uint8_t;
    (*nes).timing.apu_frame_divisor = 66 as uint8_t;
    (*nes).timing.cpu_clock = 1789773 as ::core::ffi::c_uint as uint32_t;
    (*nes).timing.samples_per_frame = (NES_APU_SAMPLE_RATE as ::core::ffi::c_uint)
        .wrapping_div(60 as ::core::ffi::c_uint) as uint16_t;
}
#[no_mangle]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.nes.nes_init"))]
pub unsafe extern "C" fn nes_init() -> *mut nes_t {
    let mut nes: *mut nes_t =
        nes_malloc(::core::mem::size_of::<nes_t>() as ::core::ffi::c_int) as *mut nes_t;
    if nes.is_null() {
        return ::core::ptr::null_mut::<nes_t>();
    }
    nes_memset(
        nes as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<nes_t>() as size_t,
    );
    nes_timing_set_ntsc(nes);
    nes_initex(nes);
    return nes;
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_deinit")
)]
pub unsafe extern "C" fn nes_deinit(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_quit = 1 as uint8_t;
    nes_deinitex(nes);
    if !nes.is_null() {
        nes_free(nes as *mut ::core::ffi::c_void);
        nes = ::core::ptr::null_mut::<nes_t>();
    }
    return NES_OK;
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_palette_generate")
)]
pub unsafe extern "C" fn nes_palette_generate(mut nes: *mut nes_t) {
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_int) < 32 as ::core::ffi::c_int {
        let index: uint8_t = (*nes).nes_ppu.palette_indexes[i as usize] & 0x3f;
        (*nes).nes_ppu.c2rust_unnamed_6.palette[i as usize] = index as uint32_t;
        i = i.wrapping_add(1);
    }
    let mut i_0: uint8_t = 1 as uint8_t;
    while (i_0 as ::core::ffi::c_int) < 8 as ::core::ffi::c_int {
        (*nes).nes_ppu.c2rust_unnamed_6.palette
            [(4 as ::core::ffi::c_int * i_0 as ::core::ffi::c_int) as usize] =
            (*nes).nes_ppu.c2rust_unnamed_6.palette[0 as ::core::ffi::c_int as usize];
        i_0 = i_0.wrapping_add(1);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_mapper_ppu_tile_fetch")
)]
unsafe extern "C" fn nes_mapper_ppu_tile_fetch(
    mut nes: *mut nes_t,
    mut tile: uint8_t,
    mut address: uint16_t,
    mut pattern_table: *mut *mut *mut uint8_t,
) {
    if (*nes).nes_mapper.mapper_ppu.is_some()
        && tile as ::core::ffi::c_int >= (*nes).nes_mapper.mapper_ppu_tile_min as ::core::ffi::c_int
        && tile as ::core::ffi::c_int <= (*nes).nes_mapper.mapper_ppu_tile_max as ::core::ffi::c_int
    {
        (*nes)
            .nes_mapper
            .mapper_ppu
            .expect("non-null function pointer")(nes as *mut nes_t, address);
        *pattern_table = &raw mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            as *mut *mut uint8_t;
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_capture_host_chr_row")
)]
unsafe fn nes_capture_host_chr_row(
    nes: *mut nes_t,
    slot: uint8_t,
    pattern: uint8_t,
    row: uint8_t,
) -> Option<(uint8_t, uint8_t)> {
    let Some(table) = (*nes).bus.table else {
        return None;
    };
    if !(*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot as usize].is_null() {
        return None;
    }
    let offset = (*nes).chr_offsets[slot as usize] + ((pattern & 0x3f) as u32) * 16;
    Some((
        (table.chr_read)((*nes).bus.data, offset + row as u32),
        (table.chr_read)((*nes).bus.data, offset + row as u32 + 8),
    ))
}

#[cfg(all(test, any(feature = "mapper-all", feature = "mapper9")))]
mod host_mmc2_render_tests {
    use super::{nes_render_background_line, nes_t};
    use crate::{bus::BusVtable, nes, nes_mapper, nes_ppu};
    use core::ffi::c_void;

    struct MockChr {
        bytes: Vec<u8>,
        reads: Vec<u32>,
    }

    unsafe fn chr_read(data: *mut c_void, offset: u32) -> u8 {
        let chr = &mut *(data as *mut MockChr);
        chr.reads.push(offset);
        chr.bytes[offset as usize]
    }
    unsafe fn chr_write(_data: *mut c_void, _offset: u32, _value: u8) {
        panic!("unexpected CHR write")
    }
    unsafe fn unused_prg_read(_data: *mut c_void, _offset: u32) -> u8 {
        panic!("unexpected PRG read")
    }
    unsafe fn unused_ram_read(_data: *mut c_void, _offset: u16) -> u8 {
        panic!("unexpected RAM read")
    }
    unsafe fn unused_ram_write(_data: *mut c_void, _offset: u16, _value: u8) {
        panic!("unexpected RAM write")
    }
    static BUS: BusVtable = BusVtable {
        prg_read: unused_prg_read,
        ram_read: unused_ram_read,
        ram_write: unused_ram_write,
        chr_read,
        chr_write,
    };

    #[test]
    fn mmc2_reads_fd_from_old_bank_and_fe_from_latched_bank() {
        unsafe {
            let context = nes::nes_init();
            assert!(!context.is_null());
            let mut chr = Box::new(MockChr {
                bytes: (0..32768)
                    .map(|offset| 0x10 + (offset / 4096) as u8)
                    .collect(),
                reads: Vec::new(),
            });
            (*context).bus.data = &mut *chr as *mut MockChr as *mut c_void;
            (*context).bus.table = Some(&BUS);
            (*context).nes_rom.chr_rom_size = 4;
            nes_mapper::nes_load_chrrom_4k(context, 0, 1);
            nes_mapper::nes_load_chrrom_4k(context, 1, 2);
            for bank in &mut (*context)
                .nes_ppu
                .c2rust_unnamed_7
                .c2rust_unnamed
                .pattern_table
            {
                *bank = ::core::ptr::null_mut();
            }
            nes_ppu::nes_ppu_init(context);
            (*context)
                .nes_ppu
                .c2rust_unnamed_7
                .c2rust_unnamed
                .name_table[0]
                .write(0xfd);
            (*context)
                .nes_ppu
                .c2rust_unnamed_7
                .c2rust_unnamed
                .name_table[0]
                .add(1)
                .write(0xfe);

            (*context).nes_rom.mapper_number = 9;
            assert_eq!(crate::nes_mapper::nes_load_mapper(context), 0);
            nes_mapper::nes_load_chrrom_4k(context, 0, 1);
            nes_mapper::nes_load_chrrom_4k(context, 1, 2);
            let register = Box::new(crate::nes_mapper::nes_mapper9::mapper9_reg_t {
                prg: 0,
                creg: [0, 1, 2, 3],
                latch0: 1,
                latch1: 1,
            });
            (*context).nes_mapper.mapper_register = Box::into_raw(register) as *mut c_void;

            let mut line = [0u32; 256];
            nes_render_background_line(context as *mut nes_t, 0, line.as_mut_ptr());

            assert_eq!(&chr.reads[..4], &[8144, 8152, 4064, 4072]);
            assert_eq!(chr.bytes[8144], 0x11);
            assert_eq!(chr.bytes[4064], 0x10);

            drop(Box::from_raw(
                (*context).nes_mapper.mapper_register
                    as *mut crate::nes_mapper::nes_mapper9::mapper9_reg_t,
            ));
            (*context).nes_mapper.mapper_register = ::core::ptr::null_mut();
            nes::nes_deinit(context);
        }
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_draw_background_pixel")
)]
unsafe extern "C" fn nes_draw_background_pixel(
    mut nes: *mut nes_t,
    mut draw_data: *mut uint32_t,
    mut x: uint8_t,
    mut palette_index: uint8_t,
) {
    if (x as ::core::ffi::c_uint) < 8 as ::core::ffi::c_uint
        && (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_m() == 0
    {
        (*nes).nes_ppu.bg_opaque[x as usize] = 0 as uint8_t;
        *draw_data.offset(x as isize) = (*nes)
            .nes_ppu
            .c2rust_unnamed_6
            .c2rust_unnamed
            .background_palette[0 as ::core::ffi::c_int as usize];
    } else {
        (*nes).nes_ppu.bg_opaque[x as usize] =
            (palette_index as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint
                != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int as uint8_t;
        *draw_data.offset(x as isize) = (*nes)
            .nes_ppu
            .c2rust_unnamed_6
            .c2rust_unnamed
            .background_palette[palette_index as usize];
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_extended_bg_tile")
)]
unsafe extern "C" fn nes_extended_bg_tile(
    mut nes: *mut nes_t,
    mut ex_bank: uint16_t,
    mut pattern_id: uint8_t,
) -> *const uint8_t {
    let address: uint32_t = (ex_bank as uint32_t)
        .wrapping_mul(4096 as uint32_t)
        .wrapping_add(
            ((pattern_id as uint16_t as ::core::ffi::c_int) << 4 as ::core::ffi::c_uint)
                as uint32_t,
        );
    return (*nes).nes_rom.chr_rom.offset(address as isize);
}
#[inline(always)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_draw_background_tile")
)]
unsafe extern "C" fn nes_draw_background_tile(
    mut nes: *mut nes_t,
    mut out: *mut uint32_t,
    mut x: uint8_t,
    mut lo: uint8_t,
    mut hi: uint8_t,
    mut palette: uint8_t,
) {
    let mut colors: *const uint32_t = (&raw mut (*nes)
        .nes_ppu
        .c2rust_unnamed_6
        .c2rust_unnamed
        .background_palette as *mut uint32_t)
        .offset(palette as ::core::ffi::c_int as isize);
    let mut opaque: *mut uint8_t = (&raw mut (*nes).nes_ppu.bg_opaque as *mut uint8_t)
        .offset(x as ::core::ffi::c_int as isize);
    out = out.offset(x as ::core::ffi::c_int as isize);
    let value: uint8_t = ((lo as ::core::ffi::c_int >> 7 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 1 as ::core::ffi::c_uint
        | ((hi as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 1 as ::core::ffi::c_uint)
            << 1 as ::core::ffi::c_int) as uint8_t;
    *opaque.offset(0 as ::core::ffi::c_int as isize) =
        (value as ::core::ffi::c_int != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
    *out.offset(0 as ::core::ffi::c_int as isize) = *colors.offset(value as isize);
    let value_0: uint8_t = ((lo as ::core::ffi::c_int >> 6 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 1 as ::core::ffi::c_uint
        | ((hi as ::core::ffi::c_int >> 6 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 1 as ::core::ffi::c_uint)
            << 1 as ::core::ffi::c_int) as uint8_t;
    *opaque.offset(1 as ::core::ffi::c_int as isize) =
        (value_0 as ::core::ffi::c_int != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
    *out.offset(1 as ::core::ffi::c_int as isize) = *colors.offset(value_0 as isize);
    let value_1: uint8_t = ((lo as ::core::ffi::c_int >> 5 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 1 as ::core::ffi::c_uint
        | ((hi as ::core::ffi::c_int >> 5 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 1 as ::core::ffi::c_uint)
            << 1 as ::core::ffi::c_int) as uint8_t;
    *opaque.offset(2 as ::core::ffi::c_int as isize) =
        (value_1 as ::core::ffi::c_int != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
    *out.offset(2 as ::core::ffi::c_int as isize) = *colors.offset(value_1 as isize);
    let value_2: uint8_t = ((lo as ::core::ffi::c_int >> 4 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 1 as ::core::ffi::c_uint
        | ((hi as ::core::ffi::c_int >> 4 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 1 as ::core::ffi::c_uint)
            << 1 as ::core::ffi::c_int) as uint8_t;
    *opaque.offset(3 as ::core::ffi::c_int as isize) =
        (value_2 as ::core::ffi::c_int != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
    *out.offset(3 as ::core::ffi::c_int as isize) = *colors.offset(value_2 as isize);
    let value_3: uint8_t = ((lo as ::core::ffi::c_int >> 3 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 1 as ::core::ffi::c_uint
        | ((hi as ::core::ffi::c_int >> 3 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 1 as ::core::ffi::c_uint)
            << 1 as ::core::ffi::c_int) as uint8_t;
    *opaque.offset(4 as ::core::ffi::c_int as isize) =
        (value_3 as ::core::ffi::c_int != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
    *out.offset(4 as ::core::ffi::c_int as isize) = *colors.offset(value_3 as isize);
    let value_4: uint8_t = ((lo as ::core::ffi::c_int >> 2 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 1 as ::core::ffi::c_uint
        | ((hi as ::core::ffi::c_int >> 2 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 1 as ::core::ffi::c_uint)
            << 1 as ::core::ffi::c_int) as uint8_t;
    *opaque.offset(5 as ::core::ffi::c_int as isize) =
        (value_4 as ::core::ffi::c_int != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
    *out.offset(5 as ::core::ffi::c_int as isize) = *colors.offset(value_4 as isize);
    let value_5: uint8_t = ((lo as ::core::ffi::c_int >> 1 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 1 as ::core::ffi::c_uint
        | ((hi as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 1 as ::core::ffi::c_uint)
            << 1 as ::core::ffi::c_int) as uint8_t;
    *opaque.offset(6 as ::core::ffi::c_int as isize) =
        (value_5 as ::core::ffi::c_int != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
    *out.offset(6 as ::core::ffi::c_int as isize) = *colors.offset(value_5 as isize);
    let value_6: uint8_t = ((lo as ::core::ffi::c_int >> 0 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 1 as ::core::ffi::c_uint
        | ((hi as ::core::ffi::c_int >> 0 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 1 as ::core::ffi::c_uint)
            << 1 as ::core::ffi::c_int) as uint8_t;
    *opaque.offset(7 as ::core::ffi::c_int as isize) =
        (value_6 as ::core::ffi::c_int != 0 as ::core::ffi::c_int) as ::core::ffi::c_int as uint8_t;
    *out.offset(7 as ::core::ffi::c_int as isize) = *colors.offset(value_6 as isize);
    if (x as ::core::ffi::c_uint) < 8 as ::core::ffi::c_uint
        && (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_m() == 0
    {
        let mut i: uint8_t = 0 as uint8_t;
        while (i as ::core::ffi::c_uint)
            < (8 as ::core::ffi::c_uint).wrapping_sub(x as ::core::ffi::c_uint)
        {
            *opaque.offset(i as isize) = 0 as uint8_t;
            *out.offset(i as isize) = (*nes)
                .nes_ppu
                .c2rust_unnamed_6
                .c2rust_unnamed
                .background_palette[0 as ::core::ffi::c_int as usize];
            i = i.wrapping_add(1);
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_render_background_line")
)]
unsafe extern "C" fn nes_render_background_line(
    mut nes: *mut nes_t,
    mut scanline: uint16_t,
    mut draw_data: *mut uint32_t,
) {
    let mut p: uint8_t = 0 as uint8_t;
    let mut m: int8_t = (7 as ::core::ffi::c_int
        - (*nes).nes_ppu.c2rust_unnamed_2.x() as ::core::ffi::c_int)
        as int8_t;
    let dx: uint8_t = (*nes).nes_ppu.c2rust_unnamed_3.v.coarse_x() as uint8_t;
    let dy: uint8_t = (*nes).nes_ppu.c2rust_unnamed_3.v.fine_y() as uint8_t;
    let tile_y: uint8_t = (*nes).nes_ppu.c2rust_unnamed_3.v.coarse_y() as uint8_t;
    let mut nametable_id: uint8_t = (*nes).nes_ppu.c2rust_unnamed_3.v.nametable() as uint8_t;
    let bg_base: uint8_t =
        (if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_B() as ::core::ffi::c_int != 0 {
            4 as ::core::ffi::c_int
        } else {
            0 as ::core::ffi::c_int
        }) as uint8_t;
    let tile_y_offset: uint16_t =
        ((tile_y as ::core::ffi::c_int) << 5 as ::core::ffi::c_int) as uint16_t;
    let attr_y_offset: uint16_t = (960 as ::core::ffi::c_int
        + ((tile_y as ::core::ffi::c_int >> 2 as ::core::ffi::c_int) << 3 as ::core::ffi::c_int))
        as uint16_t;
    let attr_y_shift: uint8_t = ((tile_y as ::core::ffi::c_int & 2 as ::core::ffi::c_int)
        << 1 as ::core::ffi::c_int) as uint8_t;
    let mut pattern_table: *mut *mut uint8_t =
        &raw mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table as *mut *mut uint8_t;
    let mut name_table: *const uint8_t =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[nametable_id as usize];
    let mut exram: *const uint8_t = (*nes).nes_mapper.mapper_exram;
    let ex_4k_banks: uint16_t = (if !exram.is_null()
        && !(*nes).nes_rom.chr_rom.is_null()
        && (*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint
    {
        ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint)
            as uint16_t as ::core::ffi::c_uint
    } else {
        0 as ::core::ffi::c_uint
    }) as uint16_t;
    let mut tile_x: uint8_t = dx;
    while (tile_x as ::core::ffi::c_int) < 32 as ::core::ffi::c_int {
        let pattern_id: uint8_t = *name_table
            .offset((tile_x as ::core::ffi::c_int + tile_y_offset as ::core::ffi::c_int) as isize);
        let mut bit0_p: *const uint8_t = ::core::ptr::null::<uint8_t>();
        let mut host_row = None;
        let mut high_bit: uint8_t = 0;
        if ex_4k_banks as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint {
            let ex_byte: uint8_t = *exram.offset(
                (tile_y as uint16_t as ::core::ffi::c_uint)
                    .wrapping_mul(32 as ::core::ffi::c_uint)
                    .wrapping_add(tile_x as ::core::ffi::c_uint) as isize,
            );
            let ex_bank: uint16_t = ((ex_byte as ::core::ffi::c_uint & 0x3f as ::core::ffi::c_uint
                | (((*nes).nes_mapper.mapper_chr_hi as uint16_t as ::core::ffi::c_int)
                    << 6 as ::core::ffi::c_uint) as ::core::ffi::c_uint)
                as uint16_t as ::core::ffi::c_int
                % ex_4k_banks as ::core::ffi::c_int)
                as uint16_t;
            bit0_p = nes_extended_bg_tile(nes, ex_bank, pattern_id);
            high_bit = (((ex_byte as ::core::ffi::c_int >> 6 as ::core::ffi::c_uint)
                as ::core::ffi::c_uint
                & 0x3 as ::core::ffi::c_uint)
                << 2 as ::core::ffi::c_uint) as uint8_t;
        } else {
            let pattern_address: uint16_t = (bg_base as uint16_t as ::core::ffi::c_uint)
                .wrapping_mul(0x400 as ::core::ffi::c_uint)
                .wrapping_add(
                    (pattern_id as uint16_t as ::core::ffi::c_uint)
                        .wrapping_mul(16 as ::core::ffi::c_uint),
                )
                .wrapping_add(dy as ::core::ffi::c_uint)
                as uint16_t;
            let slot = (bg_base as uint8_t).wrapping_add(pattern_id >> 6);
            let bank = *pattern_table.offset(slot as isize);
            let tile_p = if bank.is_null() {
                ::core::ptr::null::<uint8_t>()
            } else {
                bank.add(((pattern_id & 0x3f) as usize) << 4)
            };
            host_row = nes_capture_host_chr_row(nes, slot, pattern_id, dy);
            let attribute: uint8_t = *name_table.offset(
                (attr_y_offset as ::core::ffi::c_int
                    + (tile_x as ::core::ffi::c_int >> 2 as ::core::ffi::c_int))
                    as isize,
            );
            nes_mapper_ppu_tile_fetch(
                nes,
                pattern_id,
                (pattern_address as ::core::ffi::c_uint).wrapping_add(8 as ::core::ffi::c_uint)
                    as uint16_t,
                &raw mut pattern_table,
            );
            if (*nes).nes_mapper.mapper_ppu.is_some() {
                name_table = (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table
                    [nametable_id as usize];
            }
            bit0_p = tile_p;
            high_bit = ((attribute as ::core::ffi::c_int
                >> (attr_y_shift as ::core::ffi::c_int
                    | tile_x as ::core::ffi::c_int & 2 as ::core::ffi::c_int)
                & 3 as ::core::ffi::c_int)
                << 2 as ::core::ffi::c_int) as uint8_t;
        }
        let (bit0, bit1) = match host_row {
            Some(row) => row,
            None => (
                *bit0_p.offset(dy as isize),
                *bit0_p.offset((dy as ::core::ffi::c_int + 8 as ::core::ffi::c_int) as isize),
            ),
        };
        if m as ::core::ffi::c_int == 7 as ::core::ffi::c_int {
            nes_draw_background_tile(nes, draw_data, p, bit0, bit1, high_bit);
            p = (p as ::core::ffi::c_int + 8 as ::core::ffi::c_int) as uint8_t;
        } else {
            while m as ::core::ffi::c_int >= 0 as ::core::ffi::c_int {
                let mut low_bit: uint8_t = (bit0 as ::core::ffi::c_int >> m as ::core::ffi::c_int
                    & 0x1 as ::core::ffi::c_int
                    | (bit1 as ::core::ffi::c_int >> m as ::core::ffi::c_int)
                        << 1 as ::core::ffi::c_int
                        & 0x2 as ::core::ffi::c_int)
                    as uint8_t;
                nes_draw_background_pixel(
                    nes,
                    draw_data,
                    p,
                    (high_bit as ::core::ffi::c_int | low_bit as ::core::ffi::c_int) as uint8_t,
                );
                p = p.wrapping_add(1);
                m -= 1;
            }
        }
        m = 7 as int8_t;
        tile_x = tile_x.wrapping_add(1);
    }
    nametable_id = (nametable_id as ::core::ffi::c_int ^ 1 as ::core::ffi::c_int) as uint8_t;
    name_table = (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[nametable_id as usize];
    let mut tile_x_0: uint8_t = 0 as uint8_t;
    while tile_x_0 as ::core::ffi::c_int <= dx as ::core::ffi::c_int {
        let pattern_id_0: uint8_t = *name_table.offset(
            (tile_x_0 as ::core::ffi::c_int + tile_y_offset as ::core::ffi::c_int) as isize,
        );
        let mut bit0_p_0: *const uint8_t = ::core::ptr::null::<uint8_t>();
        let mut host_row_0 = None;
        let mut high_bit_0: uint8_t = 0;
        if ex_4k_banks as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint {
            let ex_byte_0: uint8_t = *exram.offset(
                (tile_y as uint16_t as ::core::ffi::c_uint)
                    .wrapping_mul(32 as ::core::ffi::c_uint)
                    .wrapping_add(tile_x_0 as ::core::ffi::c_uint) as isize,
            );
            let ex_bank_0: uint16_t =
                ((ex_byte_0 as ::core::ffi::c_uint & 0x3f as ::core::ffi::c_uint
                    | (((*nes).nes_mapper.mapper_chr_hi as uint16_t as ::core::ffi::c_int)
                        << 6 as ::core::ffi::c_uint) as ::core::ffi::c_uint)
                    as uint16_t as ::core::ffi::c_int
                    % ex_4k_banks as ::core::ffi::c_int) as uint16_t;
            bit0_p_0 = nes_extended_bg_tile(nes, ex_bank_0, pattern_id_0);
            high_bit_0 = (((ex_byte_0 as ::core::ffi::c_int >> 6 as ::core::ffi::c_uint)
                as ::core::ffi::c_uint
                & 0x3 as ::core::ffi::c_uint)
                << 2 as ::core::ffi::c_uint) as uint8_t;
        } else {
            let pattern_address_0: uint16_t = (bg_base as uint16_t as ::core::ffi::c_uint)
                .wrapping_mul(0x400 as ::core::ffi::c_uint)
                .wrapping_add(
                    (pattern_id_0 as uint16_t as ::core::ffi::c_uint)
                        .wrapping_mul(16 as ::core::ffi::c_uint),
                )
                .wrapping_add(dy as ::core::ffi::c_uint)
                as uint16_t;
            let slot_0 = (bg_base as uint8_t).wrapping_add(pattern_id_0 >> 6);
            let bank_0 = *pattern_table.offset(slot_0 as isize);
            let tile_p_0 = if bank_0.is_null() {
                ::core::ptr::null::<uint8_t>()
            } else {
                bank_0.add(((pattern_id_0 & 0x3f) as usize) << 4)
            };
            host_row_0 = nes_capture_host_chr_row(nes, slot_0, pattern_id_0, dy);
            let attribute_0: uint8_t = *name_table.offset(
                (attr_y_offset as ::core::ffi::c_int
                    + (tile_x_0 as ::core::ffi::c_int >> 2 as ::core::ffi::c_int))
                    as isize,
            );
            nes_mapper_ppu_tile_fetch(
                nes,
                pattern_id_0,
                (pattern_address_0 as ::core::ffi::c_uint).wrapping_add(8 as ::core::ffi::c_uint)
                    as uint16_t,
                &raw mut pattern_table,
            );
            if (*nes).nes_mapper.mapper_ppu.is_some() {
                name_table = (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table
                    [nametable_id as usize];
            }
            bit0_p_0 = tile_p_0;
            high_bit_0 = ((attribute_0 as ::core::ffi::c_int
                >> (attr_y_shift as ::core::ffi::c_int
                    | tile_x_0 as ::core::ffi::c_int & 2 as ::core::ffi::c_int)
                & 3 as ::core::ffi::c_int)
                << 2 as ::core::ffi::c_int) as uint8_t;
        }
        let (bit0_0, bit1_0) = match host_row_0 {
            Some(row) => row,
            None => (
                *bit0_p_0.offset(dy as isize),
                *bit0_p_0.offset((dy as ::core::ffi::c_int + 8 as ::core::ffi::c_int) as isize),
            ),
        };
        let mut skew: uint8_t = 0 as uint8_t;
        if tile_x_0 as ::core::ffi::c_int == dx as ::core::ffi::c_int {
            if !((*nes).nes_ppu.c2rust_unnamed_2.x() != 0) {
                break;
            }
            skew = (8 as ::core::ffi::c_int
                - (*nes).nes_ppu.c2rust_unnamed_2.x() as ::core::ffi::c_int)
                as uint8_t;
        }
        if m as ::core::ffi::c_int == 7 as ::core::ffi::c_int
            && skew as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        {
            nes_draw_background_tile(nes, draw_data, p, bit0_0, bit1_0, high_bit_0);
            p = (p as ::core::ffi::c_int + 8 as ::core::ffi::c_int) as uint8_t;
        } else {
            while m as ::core::ffi::c_int >= skew as ::core::ffi::c_int {
                let low_bit_0: uint8_t = (bit0_0 as ::core::ffi::c_int >> m as ::core::ffi::c_int
                    & 0x1 as ::core::ffi::c_int
                    | (bit1_0 as ::core::ffi::c_int >> m as ::core::ffi::c_int)
                        << 1 as ::core::ffi::c_int
                        & 0x2 as ::core::ffi::c_int)
                    as uint8_t;
                nes_draw_background_pixel(
                    nes,
                    draw_data,
                    p,
                    (high_bit_0 as ::core::ffi::c_int | low_bit_0 as ::core::ffi::c_int) as uint8_t,
                );
                p = p.wrapping_add(1);
                m -= 1;
            }
        }
        m = 7 as int8_t;
        tile_x_0 = tile_x_0.wrapping_add(1);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_prepare_sprite_line")
)]
unsafe extern "C" fn nes_prepare_sprite_line(
    mut nes: *mut nes_t,
    mut scanline: uint16_t,
    mut sprite_line: *mut sprite_line_t,
) {
    let mut sprite_info_arr: *const sprite_info_t =
        &raw mut (*nes).nes_ppu.c2rust_unnamed_5.sprite_info as *mut sprite_info_t;
    let mut pattern_table: *mut *mut uint8_t =
        &raw mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table as *mut *mut uint8_t;
    let sprite_size: uint8_t =
        (if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_H() as ::core::ffi::c_int != 0 {
            16 as ::core::ffi::c_int
        } else {
            8 as ::core::ffi::c_int
        }) as uint8_t;
    (*sprite_line).sprite_numbers = 0 as uint8_t;
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_int) < 64 as ::core::ffi::c_int {
        if !((*sprite_info_arr.offset(i as isize)).y as ::core::ffi::c_int
            >= 0xef as ::core::ffi::c_int)
        {
            let sprite_info: sprite_info_t = *sprite_info_arr.offset(i as isize);
            let sprite_y: uint8_t =
                (sprite_info.y as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t;
            if !((scanline as ::core::ffi::c_int) < sprite_y as ::core::ffi::c_int
                || scanline as ::core::ffi::c_int
                    >= sprite_y as ::core::ffi::c_int + sprite_size as ::core::ffi::c_int)
            {
                if (*sprite_line).sprite_numbers as ::core::ffi::c_int == 8 as ::core::ffi::c_int {
                    (*nes)
                        .nes_ppu
                        .c2rust_unnamed_1
                        .c2rust_unnamed
                        .set_STATUS_O(1 as uint8_t as uint8_t);
                    break;
                } else {
                    let spr_base: uint8_t =
                        (if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_H()
                            as ::core::ffi::c_int
                            != 0
                        {
                            if sprite_info.c2rust_unnamed.c2rust_unnamed.pattern_8x16()
                                as ::core::ffi::c_int
                                != 0
                            {
                                4 as ::core::ffi::c_int
                            } else {
                                0 as ::core::ffi::c_int
                            }
                        } else if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_S()
                            as ::core::ffi::c_int
                            != 0
                        {
                            4 as ::core::ffi::c_int
                        } else {
                            0 as ::core::ffi::c_int
                        }) as uint8_t;
                    let spr_tile: uint8_t =
                        (if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_H()
                            as ::core::ffi::c_int
                            != 0
                        {
                            ((sprite_info.c2rust_unnamed.c2rust_unnamed.tile_index_8x16()
                                as ::core::ffi::c_int)
                                << 1 as ::core::ffi::c_int) as uint8_t
                                as ::core::ffi::c_int
                        } else {
                            sprite_info.c2rust_unnamed.tile_index_number as ::core::ffi::c_int
                        }) as uint8_t;
                    let mut spr_pattern: uint8_t = spr_tile;
                    let mut dy: uint8_t = (scanline as ::core::ffi::c_int
                        - sprite_y as ::core::ffi::c_int)
                        as uint8_t;
                    if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_H() != 0 {
                        if sprite_info.c2rust_unnamed_0.c2rust_unnamed.flip_v() != 0 {
                            if (dy as ::core::ffi::c_int) < 8 as ::core::ffi::c_int {
                                spr_pattern = spr_pattern.wrapping_add(1);
                                dy = (sprite_size as ::core::ffi::c_int
                                    - dy as ::core::ffi::c_int
                                    - 1 as ::core::ffi::c_int
                                    - 8 as ::core::ffi::c_int)
                                    as uint8_t;
                            } else {
                                dy = (sprite_size as ::core::ffi::c_int
                                    - dy as ::core::ffi::c_int
                                    - 1 as ::core::ffi::c_int)
                                    as uint8_t;
                            }
                        } else if dy as ::core::ffi::c_int > 7 as ::core::ffi::c_int {
                            spr_pattern = spr_pattern.wrapping_add(1);
                            dy = (dy as ::core::ffi::c_int - 8 as ::core::ffi::c_int) as uint8_t;
                        }
                    } else if sprite_info.c2rust_unnamed_0.c2rust_unnamed.flip_v() != 0 {
                        dy = (sprite_size as ::core::ffi::c_int
                            - dy as ::core::ffi::c_int
                            - 1 as ::core::ffi::c_int) as uint8_t;
                    }
                    let pattern_address: uint16_t = (spr_base as uint16_t as ::core::ffi::c_uint)
                        .wrapping_mul(0x400 as ::core::ffi::c_uint)
                        .wrapping_add(
                            (spr_pattern as uint16_t as ::core::ffi::c_uint)
                                .wrapping_mul(16 as ::core::ffi::c_uint),
                        )
                        .wrapping_add(dy as ::core::ffi::c_uint)
                        as uint16_t;
                    let sprite_slot = (spr_base as uint8_t).wrapping_add(spr_pattern >> 6);
                    let sprite_bank = *pattern_table.offset(sprite_slot as isize);
                    let sprite_bit0_p = if sprite_bank.is_null() {
                        ::core::ptr::null::<uint8_t>()
                    } else {
                        sprite_bank.add(((spr_pattern & 0x3f) as usize) << 4)
                    };
                    let host_sprite_row =
                        nes_capture_host_chr_row(nes, sprite_slot, spr_pattern, dy);
                    let fresh0 = (*sprite_line).sprite_numbers;
                    (*sprite_line).sprite_numbers = (*sprite_line).sprite_numbers.wrapping_add(1);
                    let mut entry: *mut sprite_line_entry_t = (&raw mut (*sprite_line).sprite
                        as *mut sprite_line_entry_t)
                        .offset(fresh0 as isize)
                        as *mut sprite_line_entry_t;
                    (*entry).sprite_id = i;
                    (*entry).sprite_info = sprite_info;
                    let (sprite_bit0, sprite_bit1) = match host_sprite_row {
                        Some(row) => row,
                        None => (
                            *sprite_bit0_p.offset(dy as isize),
                            *sprite_bit0_p.offset(
                                (dy as ::core::ffi::c_int + 8 as ::core::ffi::c_int) as isize,
                            ),
                        ),
                    };
                    (*entry).bit0 = sprite_bit0;
                    (*entry).bit1 = sprite_bit1;
                    nes_mapper_ppu_tile_fetch(
                        nes,
                        spr_pattern,
                        (pattern_address as ::core::ffi::c_uint)
                            .wrapping_add(8 as ::core::ffi::c_uint)
                            as uint16_t,
                        &raw mut pattern_table,
                    );
                }
            }
        }
        i = i.wrapping_add(1);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_render_sprite_line")
)]
unsafe extern "C" fn nes_render_sprite_line(
    mut nes: *mut nes_t,
    mut sprite_line: *const sprite_line_t,
    mut draw_data: *mut uint32_t,
) {
    let mut spr_pal: *const uint32_t = &raw mut (*nes)
        .nes_ppu
        .c2rust_unnamed_6
        .c2rust_unnamed
        .sprite_palette as *mut uint32_t;
    let mut sprite_info_arr: *const sprite_info_t =
        &raw mut (*nes).nes_ppu.c2rust_unnamed_5.sprite_info as *mut sprite_info_t;
    let mut sprite_number: uint8_t = (*sprite_line).sprite_numbers;
    while sprite_number as ::core::ffi::c_int > 0 as ::core::ffi::c_int {
        let mut entry: *const sprite_line_entry_t = (&raw const (*sprite_line).sprite
            as *const sprite_line_entry_t)
            .offset((sprite_number as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as isize)
            as *const sprite_line_entry_t;
        let sprite_id: uint8_t = (*entry).sprite_id;
        let sprite_info: sprite_info_t = (*entry).sprite_info;
        let sprite_bit0: uint8_t = (*entry).bit0;
        let sprite_bit1: uint8_t = (*entry).bit1;
        let sprite_date: uint8_t =
            (sprite_bit0 as ::core::ffi::c_int | sprite_bit1 as ::core::ffi::c_int) as uint8_t;
        if !(sprite_date as ::core::ffi::c_int == 0 as ::core::ffi::c_int) {
            let mut p: uint8_t = sprite_info.x;
            let spr_pal_base: uint8_t =
                ((sprite_info.c2rust_unnamed_0.c2rust_unnamed.sprite_palette()
                    as ::core::ffi::c_int)
                    << 2 as ::core::ffi::c_int) as uint8_t;
            if sprite_info.c2rust_unnamed_0.c2rust_unnamed.flip_h() != 0 {
                let mut m: int8_t = 0 as int8_t;
                while m as ::core::ffi::c_int <= 7 as ::core::ffi::c_int {
                    let low_bit: uint8_t =
                        (sprite_bit0 as ::core::ffi::c_int >> m as ::core::ffi::c_int
                            & 0x1 as ::core::ffi::c_int
                            | (sprite_bit1 as ::core::ffi::c_int >> m as ::core::ffi::c_int)
                                << 1 as ::core::ffi::c_int
                                & 0x2 as ::core::ffi::c_int) as uint8_t;
                    if low_bit as ::core::ffi::c_int != 0
                        && (p as ::core::ffi::c_uint >= 8 as ::core::ffi::c_uint
                            || (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_M()
                                as ::core::ffi::c_int
                                != 0)
                    {
                        let palette_index: uint8_t = (spr_pal_base as ::core::ffi::c_int
                            | low_bit as ::core::ffi::c_int)
                            as uint8_t;
                        if sprite_info.c2rust_unnamed_0.c2rust_unnamed.priority() != 0 {
                            if (*nes).nes_ppu.bg_opaque[p as usize] == 0 {
                                *draw_data.offset(p as isize) =
                                    *spr_pal.offset(palette_index as isize);
                            }
                        } else {
                            *draw_data.offset(p as isize) = *spr_pal.offset(palette_index as isize);
                        }
                    }
                    if p as ::core::ffi::c_int == 255 as ::core::ffi::c_int {
                        break;
                    }
                    p = p.wrapping_add(1);
                    m += 1;
                }
            } else {
                let mut m_0: int8_t = 7 as int8_t;
                while m_0 as ::core::ffi::c_int >= 0 as ::core::ffi::c_int {
                    let low_bit_0: uint8_t =
                        (sprite_bit0 as ::core::ffi::c_int >> m_0 as ::core::ffi::c_int
                            & 0x1 as ::core::ffi::c_int
                            | (sprite_bit1 as ::core::ffi::c_int >> m_0 as ::core::ffi::c_int)
                                << 1 as ::core::ffi::c_int
                                & 0x2 as ::core::ffi::c_int) as uint8_t;
                    if low_bit_0 as ::core::ffi::c_int != 0
                        && (p as ::core::ffi::c_uint >= 8 as ::core::ffi::c_uint
                            || (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_M()
                                as ::core::ffi::c_int
                                != 0)
                    {
                        let palette_index_0: uint8_t = (spr_pal_base as ::core::ffi::c_int
                            | low_bit_0 as ::core::ffi::c_int)
                            as uint8_t;
                        if sprite_info.c2rust_unnamed_0.c2rust_unnamed.priority() != 0 {
                            if (*nes).nes_ppu.bg_opaque[p as usize] == 0 {
                                *draw_data.offset(p as isize) =
                                    *spr_pal.offset(palette_index_0 as isize);
                            }
                        } else {
                            *draw_data.offset(p as isize) =
                                *spr_pal.offset(palette_index_0 as isize);
                        }
                    }
                    if p as ::core::ffi::c_int == 255 as ::core::ffi::c_int {
                        break;
                    }
                    p = p.wrapping_add(1);
                    m_0 -= 1;
                }
            }
            if sprite_id as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
                if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_b() as ::core::ffi::c_int
                    != 0
                    && (*nes).nes_ppu.c2rust_unnamed_1.c2rust_unnamed.STATUS_S()
                        as ::core::ffi::c_int
                        == 0 as ::core::ffi::c_int
                {
                    let mut px: uint8_t =
                        (*sprite_info_arr.offset(0 as ::core::ffi::c_int as isize)).x;
                    if sprite_info.c2rust_unnamed_0.c2rust_unnamed.flip_h() != 0 {
                        let mut m_1: int8_t = 0 as int8_t;
                        while m_1 as ::core::ffi::c_int <= 7 as ::core::ffi::c_int {
                            if px as ::core::ffi::c_int == 255 as ::core::ffi::c_int {
                                break;
                            }
                            if sprite_date as ::core::ffi::c_int >> m_1 as ::core::ffi::c_int
                                & 1 as ::core::ffi::c_int
                                != 0
                            {
                                if (px as ::core::ffi::c_uint >= 8 as ::core::ffi::c_uint
                                    || (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_m()
                                        as ::core::ffi::c_int
                                        != 0
                                        && (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_M()
                                            as ::core::ffi::c_int
                                            != 0)
                                    && (*nes).nes_ppu.bg_opaque[px as usize] as ::core::ffi::c_int
                                        != 0
                                {
                                    (*nes)
                                        .nes_ppu
                                        .c2rust_unnamed_1
                                        .c2rust_unnamed
                                        .set_STATUS_S(1 as uint8_t as uint8_t);
                                    break;
                                }
                            }
                            px = px.wrapping_add(1);
                            m_1 += 1;
                        }
                    } else {
                        let mut m_2: int8_t = 7 as int8_t;
                        while m_2 as ::core::ffi::c_int >= 0 as ::core::ffi::c_int {
                            if px as ::core::ffi::c_int == 255 as ::core::ffi::c_int {
                                break;
                            }
                            if sprite_date as ::core::ffi::c_int >> m_2 as ::core::ffi::c_int
                                & 1 as ::core::ffi::c_int
                                != 0
                            {
                                if (px as ::core::ffi::c_uint >= 8 as ::core::ffi::c_uint
                                    || (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_m()
                                        as ::core::ffi::c_int
                                        != 0
                                        && (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_M()
                                            as ::core::ffi::c_int
                                            != 0)
                                    && (*nes).nes_ppu.bg_opaque[px as usize] as ::core::ffi::c_int
                                        != 0
                                {
                                    (*nes)
                                        .nes_ppu
                                        .c2rust_unnamed_1
                                        .c2rust_unnamed
                                        .set_STATUS_S(1 as uint8_t as uint8_t);
                                    break;
                                }
                            }
                            px = px.wrapping_add(1);
                            m_2 -= 1;
                        }
                    }
                }
            }
        }
        sprite_number = sprite_number.wrapping_sub(1);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.begin_frame")
)]
unsafe fn begin_frame(nes: *mut nes_t) {
    nes_palette_generate(nes);
    nes_apu_frame(nes as *mut nes_t);
    (*nes)
        .nes_ppu
        .c2rust_unnamed_1
        .c2rust_unnamed
        .set_STATUS_S(0 as uint8_t as uint8_t);
    (*nes)
        .nes_ppu
        .c2rust_unnamed_1
        .c2rust_unnamed
        .set_STATUS_O(0 as uint8_t as uint8_t);
    (*nes).scanline = 0 as uint16_t;
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.step_visible_line")
)]
unsafe fn step_visible_line(nes: *mut nes_t, mut dot_remainder: u8) -> u8 {
    let mut scanline_ticks: uint16_t = (*nes).timing.line_clocks;
    let mut sprite_line: sprite_line_t = sprite_line_t {
        sprite_numbers: 0 as uint8_t,
        sprite: [sprite_line_entry_t {
            sprite_id: 0,
            sprite_info: sprite_info_t {
                y: 0,
                c2rust_unnamed: C2RustUnnamed_34 {
                    c2rust_unnamed: C2RustUnnamed_35 {
                        pattern_8x16_tile_index_8x16: [0; 1],
                    },
                },
                c2rust_unnamed_0: C2RustUnnamed_32 {
                    c2rust_unnamed: C2RustUnnamed_33 {
                        sprite_palette_c2rust_unnamed_priority_flip_h_flip_v: [0; 1],
                    },
                },
                x: 0,
            },
            bit0: 0,
            bit1: 0,
        }; 8],
    };
    let line_mask = (*nes).nes_ppu.c2rust_unnamed_0.ppu_mask;
    dot_remainder = (dot_remainder as ::core::ffi::c_int
        + (*nes).timing.remainder_add as ::core::ffi::c_int) as uint8_t;
    if dot_remainder as ::core::ffi::c_int >= (*nes).timing.remainder_mod as ::core::ffi::c_int {
        dot_remainder = (dot_remainder as ::core::ffi::c_int
            - (*nes).timing.remainder_mod as ::core::ffi::c_int) as uint8_t;
        scanline_ticks = scanline_ticks.wrapping_add(1);
    }
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_s() != 0 {
        nes_prepare_sprite_line(nes, (*nes).scanline, &raw mut sprite_line);
    }
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_b() != 0 {
        if (*nes).nes_mapper.mapper_render_screen.is_some() {
            (*nes)
                .nes_mapper
                .mapper_render_screen
                .expect("non-null function pointer")(nes as *mut nes_t, 1 as uint8_t);
        }
        nes_render_background_line(
            nes,
            (*nes).scanline,
            &raw mut (*nes).nes_draw_data as *mut uint32_t,
        );
    } else {
        let mut line_data: *mut uint32_t = &raw mut (*nes).nes_draw_data as *mut uint32_t;
        let mut x: uint16_t = 0 as uint16_t;
        while (x as ::core::ffi::c_int) < NES_WIDTH {
            *line_data.offset(x as isize) = (*nes)
                .nes_ppu
                .c2rust_unnamed_6
                .c2rust_unnamed
                .background_palette[0 as ::core::ffi::c_int as usize];
            x = x.wrapping_add(1);
        }
        nes_memset(
            &raw mut (*nes).nes_ppu.bg_opaque as *mut uint8_t as *mut ::core::ffi::c_void,
            0 as ::core::ffi::c_int,
            ::core::mem::size_of::<[uint8_t; 256]>() as size_t,
        );
    }
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_s() != 0 {
        if (*nes).nes_mapper.mapper_render_screen.is_some() {
            (*nes)
                .nes_mapper
                .mapper_render_screen
                .expect("non-null function pointer")(nes as *mut nes_t, 0 as uint8_t);
        }
        nes_render_sprite_line(
            nes,
            &raw mut sprite_line,
            &raw mut (*nes).nes_draw_data as *mut uint32_t,
        );
    }
    if let Some(callback) = (*nes).output.line {
        let mut indices = [0u8; 256];
        let mut x = 0usize;
        while x < 256 {
            indices[x] = (*nes).nes_draw_data[x] as u8;
            x += 1;
        }
        callback((*nes).output.data, (*nes).scanline, &indices, line_mask);
    }
    nes_opcode(nes as *mut nes_t, (*nes).timing.line_split as uint16_t);
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_b() as ::core::ffi::c_int != 0
        || (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_s() as ::core::ffi::c_int != 0
    {
        (*nes).nes_ppu.oam_addr = 0 as uint8_t;
        if ((*nes).nes_ppu.c2rust_unnamed_3.v.fine_y() as ::core::ffi::c_int)
            < 7 as ::core::ffi::c_int
        {
            (*nes)
                .nes_ppu
                .c2rust_unnamed_3
                .v
                .set_fine_y((*nes).nes_ppu.c2rust_unnamed_3.v.fine_y() + 1 as uint16_t);
        } else {
            (*nes)
                .nes_ppu
                .c2rust_unnamed_3
                .v
                .set_fine_y(0 as uint16_t as uint16_t);
            let mut y: uint8_t = (*nes).nes_ppu.c2rust_unnamed_3.v.coarse_y() as uint8_t;
            if y as ::core::ffi::c_int == 29 as ::core::ffi::c_int {
                y = 0 as uint8_t;
                (*nes).nes_ppu.c2rust_unnamed_3.v_reg =
                    ((*nes).nes_ppu.c2rust_unnamed_3.v_reg as ::core::ffi::c_int
                        ^ 0x800 as ::core::ffi::c_int) as uint16_t;
            } else if y as ::core::ffi::c_int == 31 as ::core::ffi::c_int {
                y = 0 as uint8_t;
            } else {
                y = y.wrapping_add(1);
            }
            (*nes)
                .nes_ppu
                .c2rust_unnamed_3
                .v
                .set_coarse_y(y as uint16_t as uint16_t);
        }
        (*nes).nes_ppu.c2rust_unnamed_3.v_reg = ((*nes).nes_ppu.c2rust_unnamed_3.v_reg
            as ::core::ffi::c_int
            & 0xfbe0 as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int
            | (*nes).nes_ppu.c2rust_unnamed_4.t_reg as ::core::ffi::c_int
                & 0x41f as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
            as uint16_t;
    }
    if (*nes).nes_mapper.mapper_hsync.is_some() {
        (*nes)
            .nes_mapper
            .mapper_hsync
            .expect("non-null function pointer")(nes as *mut nes_t);
    }
    nes_opcode(
        nes as *mut nes_t,
        (scanline_ticks as ::core::ffi::c_int - (*nes).timing.line_split as ::core::ffi::c_int)
            as uint16_t,
    );
    if (*nes).scanline as ::core::ffi::c_int % (*nes).timing.apu_frame_divisor as ::core::ffi::c_int
        == ((*nes).timing.apu_frame_divisor as ::core::ffi::c_uint)
            .wrapping_sub(1 as ::core::ffi::c_uint) as uint16_t as ::core::ffi::c_int
    {
        nes_apu_frame(nes as *mut nes_t);
    }
    (*nes).scanline = (*nes).scanline.wrapping_add(1);
    dot_remainder
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.finish_frame")
)]
unsafe fn finish_frame(nes: *mut nes_t, mut dot_remainder: u8) -> u8 {
    let mut scanline_ticks_0: uint16_t = (*nes).timing.line_clocks;
    dot_remainder = (dot_remainder as ::core::ffi::c_int
        + (*nes).timing.remainder_add as ::core::ffi::c_int) as uint8_t;
    if dot_remainder as ::core::ffi::c_int >= (*nes).timing.remainder_mod as ::core::ffi::c_int {
        dot_remainder = (dot_remainder as ::core::ffi::c_int
            - (*nes).timing.remainder_mod as ::core::ffi::c_int) as uint8_t;
        scanline_ticks_0 = scanline_ticks_0.wrapping_add(1);
    }
    nes_opcode(nes as *mut nes_t, scanline_ticks_0);
    (*nes)
        .nes_ppu
        .c2rust_unnamed_1
        .c2rust_unnamed
        .set_STATUS_V(1 as uint8_t as uint8_t);
    if (*nes).nes_mapper.mapper_vsync.is_some() {
        (*nes)
            .nes_mapper
            .mapper_vsync
            .expect("non-null function pointer")(nes as *mut nes_t);
    }
    if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_V() != 0 {
        (*nes).nes_cpu.irq_nmi = 1 as uint8_t;
    }
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_int) < (*nes).timing.vblank_lines as ::core::ffi::c_int {
        let mut scanline_ticks_1: uint16_t = (*nes).timing.line_clocks;
        dot_remainder = (dot_remainder as ::core::ffi::c_int
            + (*nes).timing.remainder_add as ::core::ffi::c_int) as uint8_t;
        if dot_remainder as ::core::ffi::c_int >= (*nes).timing.remainder_mod as ::core::ffi::c_int
        {
            dot_remainder = (dot_remainder as ::core::ffi::c_int
                - (*nes).timing.remainder_mod as ::core::ffi::c_int)
                as uint8_t;
            scanline_ticks_1 = scanline_ticks_1.wrapping_add(1);
        }
        nes_opcode(nes as *mut nes_t, scanline_ticks_1);
        i = i.wrapping_add(1);
    }
    (*nes).nes_ppu.c2rust_unnamed_1.ppu_status = 0 as uint8_t;
    let mut scanline_ticks_2: uint16_t = (*nes).timing.line_clocks;
    dot_remainder = (dot_remainder as ::core::ffi::c_int
        + (*nes).timing.remainder_add as ::core::ffi::c_int) as uint8_t;
    if dot_remainder as ::core::ffi::c_int >= (*nes).timing.remainder_mod as ::core::ffi::c_int {
        dot_remainder = (dot_remainder as ::core::ffi::c_int
            - (*nes).timing.remainder_mod as ::core::ffi::c_int) as uint8_t;
        scanline_ticks_2 = scanline_ticks_2.wrapping_add(1);
    }
    if (*nes).nes_rom.mapper_number == 4 {
        // MMC3 approximation includes pre-render A12 rise at scanline split.
        nes_opcode(nes as *mut nes_t, (*nes).timing.line_split as uint16_t);
        if (*nes).nes_mapper.mapper_hsync.is_some() {
            (*nes)
                .nes_mapper
                .mapper_hsync
                .expect("non-null function pointer")(nes as *mut nes_t);
        }
        nes_opcode(
            nes as *mut nes_t,
            (scanline_ticks_2 as ::core::ffi::c_int
                - (*nes).timing.line_split as ::core::ffi::c_int) as uint16_t,
        );
    } else {
        nes_opcode(nes as *mut nes_t, scanline_ticks_2);
    }
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_b() as ::core::ffi::c_int != 0
        || (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_s() as ::core::ffi::c_int != 0
    {
        (*nes).nes_ppu.c2rust_unnamed_3.v_reg = (*nes).nes_ppu.c2rust_unnamed_4.t_reg;
    }
    if let Some(callback) = (*nes).output.frame {
        callback((*nes).output.data, nes as *mut nes_t);
    }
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

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.step_scanline")
)]
pub(crate) unsafe fn step_scanline(nes: *mut nes_t, stepper: &mut FrameStepper) -> bool {
    if !stepper.in_frame {
        begin_frame(nes);
        stepper.in_frame = true;
    }
    stepper.dot_remainder = step_visible_line(nes, stepper.dot_remainder);
    if (*nes).scanline as ::core::ffi::c_int == NES_HEIGHT {
        stepper.dot_remainder = finish_frame(nes, stepper.dot_remainder);
        stepper.in_frame = false;
        true
    } else {
        false
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.run_frame")
)]
pub(crate) unsafe fn run_frame(nes: *mut nes_t, dot_remainder: u8) -> u8 {
    let mut stepper = FrameStepper::new(dot_remainder);
    while !step_scanline(nes, &mut stepper) {}
    stepper.dot_remainder
}

#[no_mangle]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.nes.nes_run"))]
pub unsafe extern "C" fn nes_run(mut nes: *mut nes_t) {
    nes_cpu_reset(nes as *mut nes_t);
    let mut dot_remainder: uint8_t = 0 as uint8_t;
    while (*nes).nes_quit == 0 {
        dot_remainder = run_frame(nes as *mut nes_t, dot_remainder);
    }
}
