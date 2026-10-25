/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use ::c2rust_bitfields;
extern "C" {
    fn nes_malloc(num: ::core::ffi::c_int) -> *mut ::core::ffi::c_void;
    fn nes_free(address: *mut ::core::ffi::c_void);
    fn nes_memset(
        str: *mut ::core::ffi::c_void,
        c: ::core::ffi::c_int,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_cpu_irq(nes: *mut nes_t);
    fn nes_apu_expansion_write(nes: *mut nes_t, address: uint16_t, data: uint8_t);
    fn nes_apu_expansion_read(nes: *mut nes_t, address: uint16_t) -> uint8_t;
    fn nes_mapper_register_alloc(nes: *mut nes_t, size: uint16_t) -> *mut ::core::ffi::c_void;
    fn nes_load_prgrom_8k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_chrrom_1k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_chrrom_8k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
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
    pub nes_draw_data: [uint32_t; 61440],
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
pub struct mapper5_register_t {
    pub prg_mode: uint8_t,
    pub chr_mode: uint8_t,
    pub prg_ram_protect1: uint8_t,
    pub prg_ram_protect2: uint8_t,
    pub exram_mode: uint8_t,
    pub nametable_mapping: uint8_t,
    pub fill_tile: uint8_t,
    pub fill_attr: uint8_t,
    pub prg_bank: [uint8_t; 5],
    pub chr_bank_spr: [uint8_t; 8],
    pub chr_bank_bg: [uint8_t; 4],
    pub chr_hi: uint8_t,
    pub irq_target: uint8_t,
    pub irq_enabled: uint8_t,
    pub irq_pending: uint8_t,
    pub in_frame: uint8_t,
    pub scanline_counter: uint8_t,
    pub mul_a: uint8_t,
    pub mul_b: uint8_t,
    pub last_chr_write: uint8_t,
    pub last_chr_render: uint8_t,
    pub prg_bank_count: uint8_t,
    pub chr_bank_count: uint8_t,
    pub exram: [uint8_t; 1024],
    pub fill_nt: [uint8_t; 1024],
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_APU_EXP_MMC5: ::core::ffi::c_int = 4 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
    (*nes).nes_mapper.mapper_exram = ::core::ptr::null_mut::<uint8_t>();
    (*nes).nes_mapper.mapper_chr_hi = 0 as uint8_t;
}
unsafe extern "C" fn mapper5_update_fill_nt(mut mapper_reg: *mut mapper5_register_t) {
    nes_memset(
        &raw mut (*mapper_reg).fill_nt as *mut uint8_t as *mut ::core::ffi::c_void,
        (*mapper_reg).fill_tile as ::core::ffi::c_int,
        960 as size_t,
    );
    let mut attr: uint8_t =
        ((*mapper_reg).fill_attr as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
    attr = (attr as ::core::ffi::c_int
        | (attr as ::core::ffi::c_int) << 2 as ::core::ffi::c_int
        | (attr as ::core::ffi::c_int) << 4 as ::core::ffi::c_int
        | (attr as ::core::ffi::c_int) << 6 as ::core::ffi::c_int) as uint8_t;
    nes_memset(
        (&raw mut (*mapper_reg).fill_nt as *mut uint8_t).offset(960 as ::core::ffi::c_int as isize)
            as *mut ::core::ffi::c_void,
        attr as ::core::ffi::c_int,
        64 as size_t,
    );
}
unsafe extern "C" fn mapper5_update_nametables(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while i < 4 as ::core::ffi::c_int {
        let mut sel: uint8_t = ((*mapper_reg).nametable_mapping as ::core::ffi::c_int
            >> i * 2 as ::core::ffi::c_int
            & 3 as ::core::ffi::c_int) as uint8_t;
        match sel as ::core::ffi::c_int {
            0 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024])
                        .offset(0 as ::core::ffi::c_int as isize)
                        as *mut uint8_t;
            }
            1 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024])
                        .offset(1 as ::core::ffi::c_int as isize)
                        as *mut uint8_t;
            }
            2 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
                    &raw mut (*mapper_reg).exram as *mut uint8_t;
            }
            3 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
                    &raw mut (*mapper_reg).fill_nt as *mut uint8_t;
            }
            _ => {}
        }
        (*nes)
            .nes_ppu
            .c2rust_unnamed_7
            .c2rust_unnamed
            .name_table_mirrors[i as usize] =
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize];
        i += 1;
    }
}
unsafe extern "C" fn mapper5_update_prg(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut count: uint8_t = (*mapper_reg).prg_bank_count;
    if count as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        count = 1 as uint8_t;
    }
    match (*mapper_reg).prg_mode as ::core::ffi::c_int {
        0 => {
            let mut bank: uint8_t = ((*mapper_reg).prg_bank[4 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                & 0x7c as ::core::ffi::c_int) as uint8_t;
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                0 as uint8_t,
                (bank as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                1 as uint8_t,
                ((bank as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int
                    % count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                2 as uint8_t,
                ((bank as ::core::ffi::c_int + 2 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int
                    % count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                3 as uint8_t,
                ((bank as ::core::ffi::c_int + 3 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int
                    % count as ::core::ffi::c_int) as uint16_t,
            );
        }
        1 => {
            if (*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0x80 as ::core::ffi::c_int
                != 0
            {
                let mut bank_0: uint8_t =
                    ((*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                        & 0x7e as ::core::ffi::c_int) as uint8_t;
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    0 as uint8_t,
                    (bank_0 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint16_t,
                );
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    1 as uint8_t,
                    ((bank_0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t
                        as ::core::ffi::c_int
                        % count as ::core::ffi::c_int) as uint16_t,
                );
            }
            let mut bank_1: uint8_t = ((*mapper_reg).prg_bank[4 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                & 0x7e as ::core::ffi::c_int) as uint8_t;
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                2 as uint8_t,
                (bank_1 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                3 as uint8_t,
                ((bank_1 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int
                    % count as ::core::ffi::c_int) as uint16_t,
            );
        }
        2 => {
            if (*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0x80 as ::core::ffi::c_int
                != 0
            {
                let mut bank_2: uint8_t =
                    ((*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                        & 0x7e as ::core::ffi::c_int) as uint8_t;
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    0 as uint8_t,
                    (bank_2 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint16_t,
                );
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    1 as uint8_t,
                    ((bank_2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t
                        as ::core::ffi::c_int
                        % count as ::core::ffi::c_int) as uint16_t,
                );
            }
            if (*mapper_reg).prg_bank[3 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0x80 as ::core::ffi::c_int
                != 0
            {
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    2 as uint8_t,
                    (((*mapper_reg).prg_bank[3 as ::core::ffi::c_int as usize]
                        as ::core::ffi::c_int
                        & 0x7f as ::core::ffi::c_int)
                        % count as ::core::ffi::c_int) as uint16_t,
                );
            }
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                3 as uint8_t,
                (((*mapper_reg).prg_bank[4 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    & 0x7f as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint16_t,
            );
        }
        3 => {
            let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i < 4 as ::core::ffi::c_int {
                let mut reg: uint8_t =
                    (*mapper_reg).prg_bank[(i + 1 as ::core::ffi::c_int) as usize];
                if i == 3 as ::core::ffi::c_int
                    || reg as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int != 0
                {
                    nes_load_prgrom_8k(
                        nes as *mut nes_t,
                        i as uint8_t,
                        ((reg as ::core::ffi::c_int & 0x7f as ::core::ffi::c_int)
                            % count as ::core::ffi::c_int) as uint16_t,
                    );
                }
                i += 1;
            }
        }
        _ => {}
    };
}
unsafe extern "C" fn mapper5_apply_chr_sprite(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut count: uint8_t = (*mapper_reg).chr_bank_count;
    if count as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        return;
    }
    match (*mapper_reg).chr_mode as ::core::ffi::c_int {
        0 => {
            let mut base: uint8_t = ((*mapper_reg).chr_bank_spr[7 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 8 as ::core::ffi::c_int) as uint8_t;
            let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i < 8 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i as uint8_t,
                    ((base as ::core::ffi::c_int + i) % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i += 1;
            }
        }
        1 => {
            let mut base0: uint8_t = ((*mapper_reg).chr_bank_spr[3 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 4 as ::core::ffi::c_int) as uint8_t;
            let mut base1: uint8_t = ((*mapper_reg).chr_bank_spr[7 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 4 as ::core::ffi::c_int) as uint8_t;
            let mut i_0: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_0 < 4 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i_0 as uint8_t,
                    ((base0 as ::core::ffi::c_int + i_0) % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i_0 += 1;
            }
            let mut i_1: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_1 < 4 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (4 as ::core::ffi::c_int + i_1) as uint8_t,
                    ((base1 as ::core::ffi::c_int + i_1) % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i_1 += 1;
            }
        }
        2 => {
            let mut j: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while j < 4 as ::core::ffi::c_int {
                let mut base_0: uint8_t = ((*mapper_reg).chr_bank_spr
                    [(j * 2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize]
                    as ::core::ffi::c_int
                    * 2 as ::core::ffi::c_int) as uint8_t;
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (j * 2 as ::core::ffi::c_int) as uint8_t,
                    (base_0 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (j * 2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t,
                    ((base_0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                        % count as ::core::ffi::c_int) as uint8_t as uint16_t,
                );
                j += 1;
            }
        }
        3 => {
            let mut i_2: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_2 < 8 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i_2 as uint8_t,
                    ((*mapper_reg).chr_bank_spr[i_2 as usize] as ::core::ffi::c_int
                        % count as ::core::ffi::c_int) as uint8_t as uint16_t,
                );
                i_2 += 1;
            }
        }
        _ => {}
    };
}
unsafe extern "C" fn mapper5_apply_chr_bg(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut count: uint8_t = (*mapper_reg).chr_bank_count;
    if count as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        return;
    }
    match (*mapper_reg).chr_mode as ::core::ffi::c_int {
        0 => {
            let mut base: uint8_t = ((*mapper_reg).chr_bank_bg[3 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 8 as ::core::ffi::c_int) as uint8_t;
            let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i < 8 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i as uint8_t,
                    ((base as ::core::ffi::c_int + i) % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i += 1;
            }
        }
        1 => {
            let mut base_0: uint8_t = ((*mapper_reg).chr_bank_bg[3 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 4 as ::core::ffi::c_int) as uint8_t;
            let mut i_0: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_0 < 4 as ::core::ffi::c_int {
                let mut bank: uint8_t =
                    ((base_0 as ::core::ffi::c_int + i_0) % count as ::core::ffi::c_int) as uint8_t;
                nes_load_chrrom_1k(nes as *mut nes_t, i_0 as uint8_t, bank as uint16_t);
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (4 as ::core::ffi::c_int + i_0) as uint8_t,
                    bank as uint16_t,
                );
                i_0 += 1;
            }
        }
        2 => {
            let mut base0: uint8_t = ((*mapper_reg).chr_bank_bg[1 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 2 as ::core::ffi::c_int) as uint8_t;
            let mut base1: uint8_t = ((*mapper_reg).chr_bank_bg[3 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 2 as ::core::ffi::c_int) as uint8_t;
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                0 as uint8_t,
                (base0 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                1 as uint8_t,
                ((base0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                2 as uint8_t,
                (base1 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                3 as uint8_t,
                ((base1 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                4 as uint8_t,
                (base0 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                5 as uint8_t,
                ((base0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                6 as uint8_t,
                (base1 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                7 as uint8_t,
                ((base1 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
        }
        3 => {
            let mut i_1: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_1 < 4 as ::core::ffi::c_int {
                let mut bank_0: uint8_t =
                    ((*mapper_reg).chr_bank_bg[i_1 as usize] as ::core::ffi::c_int
                        % count as ::core::ffi::c_int) as uint8_t;
                nes_load_chrrom_1k(nes as *mut nes_t, i_1 as uint8_t, bank_0 as uint16_t);
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (4 as ::core::ffi::c_int + i_1) as uint8_t,
                    bank_0 as uint16_t,
                );
                i_1 += 1;
            }
        }
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
            nes as *mut nes_t,
            ::core::mem::size_of::<mapper5_register_t>() as uint16_t,
        );
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    nes_memset(
        mapper_reg as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<mapper5_register_t>() as size_t,
    );
    (*mapper_reg).prg_bank_count =
        ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_int * 2 as ::core::ffi::c_int) as uint8_t;
    let mut chr_count: uint16_t =
        ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_int * 8 as ::core::ffi::c_int) as uint16_t;
    (*mapper_reg).chr_bank_count = (if chr_count as ::core::ffi::c_int > 255 as ::core::ffi::c_int {
        255 as ::core::ffi::c_int
    } else {
        chr_count as uint8_t as ::core::ffi::c_int
    }) as uint8_t;
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut uint8_t;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset(
                (*nes).nes_rom.sram as *mut ::core::ffi::c_void,
                0 as ::core::ffi::c_int,
                SRAM_SIZE as size_t,
            );
        }
    }
    (*mapper_reg).prg_mode = 3 as uint8_t;
    (*mapper_reg).prg_bank[4 as ::core::ffi::c_int as usize] = 0xff as uint8_t;
    (*mapper_reg).prg_bank[3 as ::core::ffi::c_int as usize] = 0xff as uint8_t;
    (*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] = 0xff as uint8_t;
    (*mapper_reg).prg_bank[1 as ::core::ffi::c_int as usize] = 0x80 as uint8_t;
    (*mapper_reg).chr_mode = 0 as uint8_t;
    (*mapper_reg).last_chr_render = 0xff as uint8_t;
    if (*nes).nes_rom.mirroring_type != 0 {
        (*mapper_reg).nametable_mapping = 0x44 as uint8_t;
    } else {
        (*mapper_reg).nametable_mapping = 0x50 as uint8_t;
    }
    mapper5_update_fill_nt(mapper_reg);
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        nes_load_chrrom_8k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    }
    mapper5_update_prg(nes);
    mapper5_apply_chr_sprite(nes);
    mapper5_update_nametables(nes);
    (*nes).nes_mapper.mapper_exram =
        if (*mapper_reg).exram_mode as ::core::ffi::c_int == 1 as ::core::ffi::c_int {
            &raw mut (*mapper_reg).exram as *mut uint8_t
        } else {
            ::core::ptr::null_mut::<uint8_t>()
        };
    (*nes).nes_mapper.mapper_chr_hi = (*mapper_reg).chr_hi;
}
unsafe extern "C" fn nes_mapper_apu(mut nes: *mut nes_t, mut address: uint16_t, mut data: uint8_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if address as ::core::ffi::c_uint <= 0x5015 as ::core::ffi::c_uint {
        nes_apu_expansion_write(nes as *mut nes_t, address, data);
    }
    if address as ::core::ffi::c_int >= 0x5c00 as ::core::ffi::c_int
        && address as ::core::ffi::c_int <= 0x5fff as ::core::ffi::c_int
    {
        if (*mapper_reg).exram_mode as ::core::ffi::c_int <= 2 as ::core::ffi::c_int {
            (*mapper_reg).exram
                [(address as ::core::ffi::c_int & 0x3ff as ::core::ffi::c_int) as usize] = data;
        }
        return;
    }
    match address as ::core::ffi::c_int {
        20736 => {
            (*mapper_reg).prg_mode =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            mapper5_update_prg(nes);
        }
        20737 => {
            (*mapper_reg).chr_mode =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            (*mapper_reg).last_chr_render = 0xff as uint8_t;
            if (*mapper_reg).last_chr_write as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
                mapper5_apply_chr_sprite(nes);
            } else {
                mapper5_apply_chr_bg(nes);
            }
        }
        20738 => {
            (*mapper_reg).prg_ram_protect1 =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
        }
        20739 => {
            (*mapper_reg).prg_ram_protect2 =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
        }
        20740 => {
            (*mapper_reg).exram_mode =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_mapper.mapper_exram =
                if (*mapper_reg).exram_mode as ::core::ffi::c_int == 1 as ::core::ffi::c_int {
                    &raw mut (*mapper_reg).exram as *mut uint8_t
                } else {
                    ::core::ptr::null_mut::<uint8_t>()
                };
        }
        20741 => {
            (*mapper_reg).nametable_mapping = data;
            mapper5_update_nametables(nes);
        }
        20742 => {
            (*mapper_reg).fill_tile = data;
            mapper5_update_fill_nt(mapper_reg);
        }
        20743 => {
            (*mapper_reg).fill_attr =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            mapper5_update_fill_nt(mapper_reg);
        }
        20755 => {
            (*mapper_reg).prg_bank[0 as ::core::ffi::c_int as usize] = data;
        }
        20756 | 20757 | 20758 | 20759 => {
            (*mapper_reg).prg_bank
                [(address as ::core::ffi::c_int - 0x5113 as ::core::ffi::c_int) as usize] = data;
            mapper5_update_prg(nes);
        }
        20768 | 20769 | 20770 | 20771 | 20772 | 20773 | 20774 | 20775 => {
            (*mapper_reg).chr_bank_spr
                [(address as ::core::ffi::c_int - 0x5120 as ::core::ffi::c_int) as usize] = data;
            (*mapper_reg).last_chr_write = 0 as uint8_t;
            (*mapper_reg).last_chr_render = 0xff as uint8_t;
            mapper5_apply_chr_sprite(nes);
        }
        20776 | 20777 | 20778 | 20779 => {
            (*mapper_reg).chr_bank_bg
                [(address as ::core::ffi::c_int - 0x5128 as ::core::ffi::c_int) as usize] = data;
            (*mapper_reg).last_chr_write = 1 as uint8_t;
            (*mapper_reg).last_chr_render = 0xff as uint8_t;
            mapper5_apply_chr_bg(nes);
        }
        20784 => {
            (*mapper_reg).chr_hi =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_mapper.mapper_chr_hi =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
        }
        20995 => {
            (*mapper_reg).irq_target = data;
        }
        20996 => {
            (*mapper_reg).irq_enabled =
                (data as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int) as uint8_t;
        }
        20997 => {
            (*mapper_reg).mul_a = data;
        }
        20998 => {
            (*mapper_reg).mul_b = data;
        }
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_read_apu(mut nes: *mut nes_t, mut address: uint16_t) -> uint8_t {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if address as ::core::ffi::c_uint == 0x5010 as ::core::ffi::c_uint
        || address as ::core::ffi::c_uint == 0x5015 as ::core::ffi::c_uint
    {
        return nes_apu_expansion_read(nes as *mut nes_t, address);
    }
    if address as ::core::ffi::c_int >= 0x5c00 as ::core::ffi::c_int
        && address as ::core::ffi::c_int <= 0x5fff as ::core::ffi::c_int
    {
        return (*mapper_reg).exram
            [(address as ::core::ffi::c_int & 0x3ff as ::core::ffi::c_int) as usize];
    }
    match address as ::core::ffi::c_int {
        20996 => {
            let mut result: uint8_t = 0 as uint8_t;
            if (*mapper_reg).irq_pending != 0 {
                result = (result as ::core::ffi::c_int | 0x80 as ::core::ffi::c_int) as uint8_t;
            }
            if (*mapper_reg).in_frame != 0 {
                result = (result as ::core::ffi::c_int | 0x40 as ::core::ffi::c_int) as uint8_t;
            }
            (*mapper_reg).irq_pending = 0 as uint8_t;
            (*nes).nes_cpu.irq_pending = 0 as uint8_t;
            return result;
        }
        20997 => {
            let mut product: uint16_t = ((*mapper_reg).mul_a as uint16_t as ::core::ffi::c_int
                * (*mapper_reg).mul_b as ::core::ffi::c_int)
                as uint16_t;
            return (product as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        20998 => {
            let mut product_0: uint16_t = ((*mapper_reg).mul_a as uint16_t as ::core::ffi::c_int
                * (*mapper_reg).mul_b as ::core::ffi::c_int)
                as uint16_t;
            return (product_0 as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        _ => {}
    }
    return 0 as uint8_t;
}
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
}
unsafe extern "C" fn nes_mapper_hsync(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_b() as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
        && (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_s() as ::core::ffi::c_int
            == 0 as ::core::ffi::c_int
    {
        (*mapper_reg).in_frame = 0 as uint8_t;
        (*mapper_reg).scanline_counter = 0 as uint8_t;
        return;
    }
    (*mapper_reg).in_frame = 1 as uint8_t;
    if (*mapper_reg).scanline_counter as ::core::ffi::c_int
        == (*mapper_reg).irq_target as ::core::ffi::c_int
    {
        (*mapper_reg).irq_pending = 1 as uint8_t;
        if (*mapper_reg).irq_enabled != 0 {
            nes_cpu_irq(nes as *mut nes_t);
        }
    }
    (*mapper_reg).scanline_counter = (*mapper_reg).scanline_counter.wrapping_add(1);
}
unsafe extern "C" fn nes_mapper_vsync(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    (*mapper_reg).in_frame = 0 as uint8_t;
    (*mapper_reg).scanline_counter = 0 as uint8_t;
}
unsafe extern "C" fn nes_mapper_render_screen(mut nes: *mut nes_t, mut mode: uint8_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if (*mapper_reg).chr_bank_count as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        return;
    }
    if (*mapper_reg).last_chr_render as ::core::ffi::c_int == mode as ::core::ffi::c_int {
        return;
    }
    (*mapper_reg).last_chr_render = mode;
    if mode != 0 {
        mapper5_apply_chr_bg(nes);
    } else {
        mapper5_apply_chr_sprite(nes);
    };
}
unsafe extern "C" fn mapper5_state_reapply(mut nes: *mut nes_t) {
    mapper5_update_nametables(nes);
    mapper5_update_prg(nes);
}
#[no_mangle]
pub unsafe extern "C" fn nes_mapper5_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_mapper.mapper_init = Some(nes_mapper_init as unsafe extern "C" fn(*mut nes_t) -> ())
        as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_apu =
        Some(nes_mapper_apu as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_read_apu =
        Some(nes_mapper_read_apu as unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t)
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_vsync =
        Some(nes_mapper_vsync as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_render_screen =
        Some(nes_mapper_render_screen as unsafe extern "C" fn(*mut nes_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper5_state_reapply as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_MMC5 as uint8_t;
    return NES_OK;
}
