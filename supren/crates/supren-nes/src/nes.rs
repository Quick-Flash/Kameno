/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::bus::BusCallbacks;
use crate::nes_apu::nes_apu_frame;
#[cfg(not(target_os = "none"))]
use crate::nes_cpu::nes_cpu_reset;
use crate::nes_cpu::nes_opcode;
use crate::nes_default::nes_memset;
#[cfg(not(target_os = "none"))]
use crate::nes_default::{nes_free, nes_malloc};
use crate::output::OutputCallbacks;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes {
    pub nes_quit: u8,
    pub scanline: u16,
    pub nes_rom: nes_rom_info,
    pub nes_cpu: nes_cpu,
    pub nes_ppu: nes_ppu,
    pub timing: nes_timing_t,
    pub nes_apu: nes_apu,
    pub nes_mapper: nes_mapper_t,
    pub nes_draw_data: [u32; 256],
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
    pub mapper_init: Option<unsafe fn(*mut nes) -> ()>,
    pub mapper_deinit: Option<unsafe fn(*mut nes) -> ()>,
    pub mapper_write: Option<unsafe fn(*mut nes, u16, u8) -> ()>,
    pub mapper_read_prg: Option<unsafe fn(*mut nes, u16) -> u8>,
    pub mapper_sram: Option<unsafe fn(*mut nes, u16, u8) -> ()>,
    pub mapper_read_sram: Option<unsafe fn(*mut nes, u16) -> u8>,
    pub mapper_apu: Option<unsafe fn(*mut nes, u16, u8) -> ()>,
    pub mapper_read_apu: Option<unsafe fn(*mut nes, u16) -> u8>,
    pub mapper_io_write: Option<unsafe fn(*mut nes, u16, u8) -> ()>,
    pub mapper_cpu_clock: Option<unsafe fn(*mut nes, u16) -> ()>,
    pub mapper_vsync: Option<unsafe fn(*mut nes) -> ()>,
    pub mapper_hsync: Option<unsafe fn(*mut nes) -> ()>,
    pub mapper_ppu: Option<unsafe fn(*mut nes, u16) -> ()>,
    pub mapper_ppu_tile_min: u8,
    pub mapper_ppu_tile_max: u8,
    pub mapper_render_screen: Option<unsafe fn(*mut nes, u8) -> ()>,
    pub mapper_exram: *mut u8,
    pub mapper_chr_hi: u8,
    pub mapper_register: *mut (),
    pub mapper_battery: *mut u8,
    pub mapper_battery_size: u32,
    pub mapper_data: *mut (),
    pub mapper_register_size: u16,
    pub mapper_state_reapply: Option<unsafe fn(*mut nes) -> ()>,
    pub mapper_audio: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_apu {
    pub pulse1: pulse_t,
    pub pulse2: pulse_t,
    pub triangle: triangle_t,
    pub noise: noise_t,
    pub dmc: dmc_t,
    pub status: ApuStatus,
    pub frame_counter: ApuFrameCounter,
    pub clock_count: u64,
    pub irq_line: u8,
    pub exp_audio: nes_apu_exp_t,
    pub sample_buffer: [u8; 882],
    pub sample_index: u16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_apu_exp_t {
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
    pub mmc5_square: [nes_apu_mmc5_square_t; 2],
    pub mmc5_pcm_output: u8,
    pub mmc5_pcm_read_mode: u8,
    pub mmc5_pcm_irq_enabled: u8,
    pub vrc7: vrc7_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct vrc7_t {
    pub reg: [u8; 64],
    pub inst_dump: [u8; 8],
    pub slot: [vrc7_slot_t; 12],
    pub volume: [u8; 6],
    pub key_status: u8,
    pub active: u8,
    pub muted: u8,
    pub current_reg: u8,
    pub eg_acc: u32,
    pub out: i16,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct vrc7_slot_t {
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
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_apu_mmc5_square_t {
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
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Vrc6SawChannel {
    pub acc_rate: u8,
    pub accumulator: u8,
    pub frequency: u16,
    pub enabled: u8,
    pub timer: i32,
    pub step: u8,
}
#[derive(Copy, Clone)]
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
#[derive(Copy, Clone)]
#[repr(C)]
pub struct dmc_t {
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

impl DmcControl1 {
    #[inline]
    pub const fn load_counter(self) -> u8 {
        self.0 & 0x7f
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct noise_t {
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

#[derive(Copy, Clone)]
#[repr(C)]
pub struct triangle_t {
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

#[derive(Copy, Clone)]
#[repr(C)]
pub struct pulse_t {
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
pub struct nes_timing_t {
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
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_ppu {
    pub control: crate::registers::PpuControl,
    pub mask: crate::registers::PpuMask,
    pub status: crate::registers::PpuStatus,
    pub scroll_latch: crate::registers::ScrollLatch,
    pub oam_addr: u8,
    pub buffer: u8,
    pub v: crate::registers::PpuAddress,
    pub t: crate::registers::PpuAddress,
    pub ppu_vram: [[u8; 1024]; 4],
    pub oam: crate::registers::Oam,
    pub palette_indexes: [u8; 32],
    pub bg_opaque: [u8; 256],
    pub c2rust_unnamed_6: C2RustUnnamed_29,
    pub c2rust_unnamed_7: C2RustUnnamed_27,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_27 {
    pub c2rust_unnamed: C2RustUnnamed_28,
    pub chr_banks: [*mut u8; 16],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_28 {
    pub pattern_table: [*mut u8; 8],
    pub name_table: [*mut u8; 4],
    pub name_table_mirrors: [*mut u8; 4],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_29 {
    pub c2rust_unnamed: C2RustUnnamed_30,
    pub palette: [u32; 32],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_30 {
    pub background_palette: [u32; 16],
    pub sprite_palette: [u32; 16],
}
pub use crate::registers::{ControllerButtons, CpuStatus};
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_cpu {
    pub A: u8,
    pub X: u8,
    pub Y: u8,
    pub SP: u8,
    pub PC: u16,
    pub status: CpuStatus,
    pub irq_counter: u8,
    pub irq_nmi: u8,
    pub irq_nmi_delay: u8,
    pub irq_pending: u8,
    pub opcode: u8,
    pub write_burst: u8,
    pub cycles: u16,
    pub cpu_ram: [u8; 2048],
    pub prg_banks: [*mut u8; 4],
    pub joypad: nes_joypad,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_joypad {
    pub offset1: u8,
    pub offset2: u8,
    pub mask: u8,
    pub exp_keyboard: u8,
    pub buttons: ControllerButtons,
}
impl nes_joypad {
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
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_rom_info {
    pub prg_rom_size: u16,
    pub chr_rom_size: u16,
    pub prg_rom: *mut u8,
    pub chr_rom: *mut u8,
    pub sram: *mut u8,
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

#[derive(Copy, Clone)]
#[repr(C)]
pub struct sprite_line_t {
    pub sprite_numbers: u8,
    pub sprite: [sprite_line_entry_t; 8],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct sprite_line_entry_t {
    pub sprite_id: u8,
    pub sprite_info: crate::registers::Sprite,
    pub bit0: u8,
    pub bit1: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_DRAW_SIZE: i32 = NES_WIDTH * NES_HEIGHT;
pub const NES_APU_SAMPLE_RATE: i32 = 44100_i32;
pub const NES_WIDTH: i32 = 256_i32;
pub const NES_HEIGHT: i32 = 240_i32;
pub const NES_OK: i32 = 0_i32;

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_timing_set_pal")
)]
pub(crate) unsafe fn nes_timing_set_pal(mut nes: *mut nes) {
    (*nes).timing.line_clocks = 106_u16;
    (*nes).timing.line_split = 80_u8;
    (*nes).timing.remainder_add = 9_u8;
    (*nes).timing.remainder_mod = 16_u8;
    (*nes).timing.vblank_lines = 70_u8;
    (*nes).timing.frame_rate = 50_u8;
    (*nes).timing.apu_frame_divisor = 78_u8;
    (*nes).timing.cpu_clock = 1662607_u32;
    (*nes).timing.samples_per_frame = 882;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_timing_set_ntsc")
)]
pub(crate) unsafe fn nes_timing_set_ntsc(nes: *mut nes) {
    (*nes).timing.line_clocks = 113_u16;
    (*nes).timing.line_split = 85_u8;
    (*nes).timing.remainder_add = 2_u8;
    (*nes).timing.remainder_mod = 3_u8;
    (*nes).timing.vblank_lines = 20_u8;
    (*nes).timing.frame_rate = 60_u8;
    (*nes).timing.apu_frame_divisor = 66_u8;
    (*nes).timing.cpu_clock = 1789773_u32;
    (*nes).timing.samples_per_frame = 735;
}
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.nes.nes_init"))]
#[cfg(not(target_os = "none"))]
pub unsafe fn nes_init() -> *mut nes {
    let mut nes: *mut nes = nes_malloc(::core::mem::size_of::<nes>() as i32) as *mut nes;
    if nes.is_null() {
        return ::core::ptr::null_mut::<nes>();
    }
    nes_memset(
        nes as *mut (),
        0_i32,
        ::core::mem::size_of::<nes>() as usize,
    );
    nes_timing_set_ntsc(nes);
    nes
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_deinit")
)]
#[cfg(not(target_os = "none"))]
pub unsafe fn nes_deinit(mut nes: *mut nes) -> i32 {
    (*nes).nes_quit = 1_u8;
    if !nes.is_null() {
        nes_free(nes as *mut ());
        nes = ::core::ptr::null_mut::<nes>();
    }
    NES_OK
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_palette_generate")
)]
pub(crate) unsafe fn nes_palette_generate(mut nes: *mut nes) {
    let palette_indexes = (*nes).nes_ppu.palette_indexes;
    for (index, palette_index) in palette_indexes.into_iter().enumerate() {
        (*nes).nes_ppu.c2rust_unnamed_6.palette[index] = u32::from(palette_index & 0x3f);
    }
    for palette_index in 1..8 {
        (*nes).nes_ppu.c2rust_unnamed_6.palette[4 * palette_index] =
            (*nes).nes_ppu.c2rust_unnamed_6.palette[0];
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_mapper_ppu_tile_fetch")
)]
unsafe fn nes_mapper_ppu_tile_fetch(
    mut nes: *mut nes,
    mut tile: u8,
    mut address: u16,
    mut pattern_table: *mut *mut *mut u8,
) {
    if (*nes).nes_mapper.mapper_ppu.is_some()
        && tile >= (*nes).nes_mapper.mapper_ppu_tile_min
        && tile <= (*nes).nes_mapper.mapper_ppu_tile_max
    {
        (*nes)
            .nes_mapper
            .mapper_ppu
            .expect("non-null function pointer")(nes, address);
        *pattern_table =
            &raw mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table as *mut *mut u8;
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_capture_host_chr_row")
)]
unsafe fn nes_capture_host_chr_row(
    nes: *mut nes,
    slot: u8,
    pattern: u8,
    row: u8,
) -> Option<(u8, u8)> {
    let Some(table) = (*nes).bus.table else {
        return None;
    };
    if !(*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[usize::from(slot)].is_null() {
        return None;
    }
    let offset = (*nes).chr_offsets[usize::from(slot)] + u32::from(pattern & 0x3f) * 16;
    Some((
        (table.chr_read)((*nes).bus.data, offset + u32::from(row)),
        (table.chr_read)((*nes).bus.data, offset + u32::from(row) + 8),
    ))
}

#[cfg(all(test, any(feature = "mapper-all", feature = "mapper9")))]
mod host_mmc2_render_tests {
    use super::{nes, nes_deinit, nes_init, nes_render_background_line};
    use crate::{bus::BusVtable, nes_mapper, nes_ppu};

    struct MockChr {
        bytes: Vec<u8>,
        reads: Vec<u32>,
    }

    unsafe fn chr_read(data: *mut (), offset: u32) -> u8 {
        let chr = &mut *(data as *mut MockChr);
        chr.reads.push(offset);
        chr.bytes[offset as usize]
    }
    unsafe fn chr_write(_data: *mut (), _offset: u32, _value: u8) {
        panic!("unexpected CHR write")
    }
    unsafe fn unused_prg_read(_data: *mut (), _offset: u32) -> u8 {
        panic!("unexpected PRG read")
    }
    unsafe fn unused_ram_read(_data: *mut (), _offset: u16) -> u8 {
        panic!("unexpected RAM read")
    }
    unsafe fn unused_ram_write(_data: *mut (), _offset: u16, _value: u8) {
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
            let context = nes_init();
            assert!(!context.is_null());
            let mut chr = Box::new(MockChr {
                bytes: (0..32768)
                    .map(|offset| 0x10 + (offset / 4096) as u8)
                    .collect(),
                reads: Vec::new(),
            });
            (*context).bus.data = &mut *chr as *mut MockChr as *mut ();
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
            (*context).nes_mapper.mapper_register = Box::into_raw(register) as *mut ();

            let mut line = [0u32; 256];
            nes_render_background_line(context as *mut nes, 0, &mut line);

            assert_eq!(&chr.reads[..4], &[8144, 8152, 4064, 4072]);
            assert_eq!(chr.bytes[8144], 0x11);
            assert_eq!(chr.bytes[4064], 0x10);

            drop(Box::from_raw(
                (*context).nes_mapper.mapper_register
                    as *mut crate::nes_mapper::nes_mapper9::mapper9_reg_t,
            ));
            (*context).nes_mapper.mapper_register = ::core::ptr::null_mut();
            nes_deinit(context);
        }
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_draw_background_pixel")
)]
fn nes_draw_background_pixel(
    background_palette: &[u32; 16],
    show_background_left: bool,
    bg_opaque: &mut [u8; 256],
    draw_data: &mut [u32; 256],
    x: u8,
    palette_index: u8,
) {
    let x = usize::from(x);
    let palette_index = usize::from(palette_index);
    if x < 8 && !show_background_left {
        bg_opaque[x] = 0;
        draw_data[x] = background_palette[0];
    } else {
        bg_opaque[x] = u8::from(palette_index & 0x3 != 0);
        draw_data[x] = background_palette[palette_index];
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_extended_bg_tile")
)]
unsafe fn nes_extended_bg_tile(
    mut nes: *mut nes,
    mut ex_bank: u16,
    mut pattern_id: u8,
) -> *const u8 {
    let address = u32::from(ex_bank)
        .wrapping_mul(4096_u32)
        .wrapping_add(u32::from(pattern_id) << 4);
    (*nes).nes_rom.chr_rom.add(address as usize)
}
#[inline(always)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_draw_background_tile")
)]
fn nes_draw_background_tile(
    background_palette: &[u32; 16],
    show_background_left: bool,
    bg_opaque: &mut [u8; 256],
    out: &mut [u32; 256],
    x: u8,
    lo: u8,
    hi: u8,
    palette: u8,
) {
    let x = usize::from(x);
    let palette = usize::from(palette);
    for pixel in 0..8 {
        let shift = 7 - pixel;
        let value = ((lo >> shift) & 1) | (((hi >> shift) & 1) << 1);
        let index = x + pixel;
        if index < 8 && !show_background_left {
            bg_opaque[index] = 0;
            out[index] = background_palette[0];
        } else {
            bg_opaque[index] = u8::from(value != 0);
            out[index] = background_palette[palette + usize::from(value)];
        }
    }
}

#[cfg(test)]
mod background_tile_tests {
    use super::nes_draw_background_tile;

    #[test]
    fn background_tile_decodes_all_bitplanes_and_left_edge_clipping() {
        let palette = core::array::from_fn(|index| 0x100 + index as u32);
        for lo in 0_u16..=u8::MAX.into() {
            for hi in 0_u16..=u8::MAX.into() {
                for show_background_left in [false, true] {
                    let mut bg_opaque = [0xa5; 256];
                    let mut output = [u32::MAX; 256];
                    nes_draw_background_tile(
                        &palette,
                        show_background_left,
                        &mut bg_opaque,
                        &mut output,
                        3,
                        lo as u8,
                        hi as u8,
                        8,
                    );

                    for pixel in 0..8 {
                        let shift = 7 - pixel;
                        let value = ((lo as u8 >> shift) & 1) | (((hi as u8 >> shift) & 1) << 1);
                        let index = 3 + pixel;
                        if index < 8 && !show_background_left {
                            assert_eq!(bg_opaque[index], 0);
                            assert_eq!(output[index], palette[0]);
                        } else {
                            assert_eq!(bg_opaque[index], u8::from(value != 0));
                            assert_eq!(output[index], palette[8 + usize::from(value)]);
                        }
                    }
                }
            }
        }
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_render_background_line")
)]
unsafe fn nes_render_background_line(
    mut nes: *mut nes,
    mut scanline: u16,
    draw_data: &mut [u32; 256],
) {
    let mut p: u8 = 0_u8;
    let mut m = 7 - (*nes).nes_ppu.scroll_latch.fine_x();
    let dx = (*nes).nes_ppu.v.coarse_x();
    let dy = (*nes).nes_ppu.v.fine_y();
    let tile_y = (*nes).nes_ppu.v.coarse_y();
    let mut nametable_id = (*nes).nes_ppu.v.nametable();
    let bg_base = if (*nes).nes_ppu.control.background_pattern_high() {
        4_u8
    } else {
        0_u8
    };
    let tile_y_offset = usize::from(tile_y) * 32;
    let attr_y_offset = 960 + usize::from(tile_y >> 2) * 8;
    let attr_y_shift = (tile_y & 2) << 1;
    let mut pattern_table: *mut *mut u8 =
        &raw mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table as *mut *mut u8;
    let mut name_table: *const u8 =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[usize::from(nametable_id)];
    let mut exram: *const u8 = (*nes).nes_mapper.mapper_exram;
    let ex_4k_banks = if !exram.is_null()
        && !(*nes).nes_rom.chr_rom.is_null()
        && (*nes).nes_rom.chr_rom_size != 0
    {
        (*nes).nes_rom.chr_rom_size.wrapping_mul(2)
    } else {
        0_u16
    };
    let mut tile_x: u8 = dx;
    while tile_x < 32 {
        let name_offset = usize::from(tile_x) + tile_y_offset;
        let pattern_id = *name_table.add(name_offset);
        let mut bit0_p: *const u8 = ::core::ptr::null::<u8>();
        let mut host_row = None;
        let mut high_bit: u8 = 0;
        if ex_4k_banks != 0 {
            let ex_offset = usize::from(tile_y) * 32 + usize::from(tile_x);
            let ex_byte = *exram.add(ex_offset);
            let ex_bank = (u16::from(ex_byte & 0x3f)
                | (u16::from((*nes).nes_mapper.mapper_chr_hi) << 6))
                % ex_4k_banks;
            bit0_p = nes_extended_bg_tile(nes, ex_bank, pattern_id);
            high_bit = ((ex_byte >> 6) & 0x3) << 2;
        } else {
            let pattern_address = u16::from(bg_base)
                .wrapping_mul(0x400)
                .wrapping_add(u16::from(pattern_id).wrapping_mul(16))
                .wrapping_add(u16::from(dy));
            let slot = bg_base.wrapping_add(pattern_id >> 6);
            let bank = *pattern_table.add(usize::from(slot));
            let tile_p = if bank.is_null() {
                ::core::ptr::null::<u8>()
            } else {
                bank.add(usize::from(pattern_id & 0x3f) << 4)
            };
            host_row = nes_capture_host_chr_row(nes, slot, pattern_id, dy);
            let attribute = *name_table.add(attr_y_offset + usize::from(tile_x >> 2));
            nes_mapper_ppu_tile_fetch(
                nes,
                pattern_id,
                pattern_address.wrapping_add(8),
                &raw mut pattern_table,
            );
            if (*nes).nes_mapper.mapper_ppu.is_some() {
                name_table = (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table
                    [usize::from(nametable_id)];
            }
            bit0_p = tile_p;
            high_bit = ((attribute >> (attr_y_shift | (tile_x & 2))) & 3) << 2;
        }
        let (bit0, bit1) = match host_row {
            Some(row) => row,
            None => (
                *bit0_p.add(usize::from(dy)),
                *bit0_p.add(usize::from(dy) + 8),
            ),
        };
        if m == 7 {
            let ppu = &mut (*nes).nes_ppu;
            let background_palette = &ppu.c2rust_unnamed_6.c2rust_unnamed.background_palette;
            let show_background_left = ppu.mask.show_background_left();
            nes_draw_background_tile(
                background_palette,
                show_background_left,
                &mut ppu.bg_opaque,
                draw_data,
                p,
                bit0,
                bit1,
                high_bit,
            );
            p = p.wrapping_add(8);
        } else {
            loop {
                let low_bit = ((bit0 >> m) & 1) | (((bit1 >> m) & 1) << 1);
                let ppu = &mut (*nes).nes_ppu;
                let background_palette = &ppu.c2rust_unnamed_6.c2rust_unnamed.background_palette;
                let show_background_left = ppu.mask.show_background_left();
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
    name_table =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[usize::from(nametable_id)];
    let mut tile_x_0: u8 = 0_u8;
    while tile_x_0 <= dx {
        let name_offset_0 = usize::from(tile_x_0) + tile_y_offset;
        let pattern_id_0 = *name_table.add(name_offset_0);
        let mut bit0_p_0: *const u8 = ::core::ptr::null::<u8>();
        let mut host_row_0 = None;
        let mut high_bit_0: u8 = 0;
        if ex_4k_banks != 0 {
            let ex_offset_0 = usize::from(tile_y) * 32 + usize::from(tile_x_0);
            let ex_byte_0 = *exram.add(ex_offset_0);
            let ex_bank_0 = (u16::from(ex_byte_0 & 0x3f)
                | (u16::from((*nes).nes_mapper.mapper_chr_hi) << 6))
                % ex_4k_banks;
            bit0_p_0 = nes_extended_bg_tile(nes, ex_bank_0, pattern_id_0);
            high_bit_0 = ((ex_byte_0 >> 6) & 0x3) << 2;
        } else {
            let pattern_address_0 = u16::from(bg_base)
                .wrapping_mul(0x400)
                .wrapping_add(u16::from(pattern_id_0).wrapping_mul(16))
                .wrapping_add(u16::from(dy));
            let slot_0 = bg_base.wrapping_add(pattern_id_0 >> 6);
            let bank_0 = *pattern_table.add(usize::from(slot_0));
            let tile_p_0 = if bank_0.is_null() {
                ::core::ptr::null::<u8>()
            } else {
                bank_0.add(usize::from(pattern_id_0 & 0x3f) << 4)
            };
            host_row_0 = nes_capture_host_chr_row(nes, slot_0, pattern_id_0, dy);
            let attribute_0 = *name_table.add(attr_y_offset + usize::from(tile_x_0 >> 2));
            nes_mapper_ppu_tile_fetch(
                nes,
                pattern_id_0,
                pattern_address_0.wrapping_add(8),
                &raw mut pattern_table,
            );
            if (*nes).nes_mapper.mapper_ppu.is_some() {
                name_table = (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table
                    [usize::from(nametable_id)];
            }
            bit0_p_0 = tile_p_0;
            high_bit_0 = ((attribute_0 >> (attr_y_shift | (tile_x_0 & 2))) & 3) << 2;
        }
        let (bit0_0, bit1_0) = match host_row_0 {
            Some(row) => row,
            None => (
                *bit0_p_0.add(usize::from(dy)),
                *bit0_p_0.add(usize::from(dy) + 8),
            ),
        };
        let mut skew: u8 = 0_u8;
        if tile_x_0 == dx {
            if (*nes).nes_ppu.scroll_latch.fine_x() == 0 {
                break;
            }
            skew = 8 - (*nes).nes_ppu.scroll_latch.fine_x();
        }
        if m == 7 && skew == 0 {
            let ppu = &mut (*nes).nes_ppu;
            let background_palette = &ppu.c2rust_unnamed_6.c2rust_unnamed.background_palette;
            let show_background_left = ppu.mask.show_background_left();
            nes_draw_background_tile(
                background_palette,
                show_background_left,
                &mut ppu.bg_opaque,
                draw_data,
                p,
                bit0_0,
                bit1_0,
                high_bit_0,
            );
            p = p.wrapping_add(8);
        } else {
            loop {
                let low_bit_0 = ((bit0_0 >> m) & 1) | (((bit1_0 >> m) & 1) << 1);
                let ppu = &mut (*nes).nes_ppu;
                let background_palette = &ppu.c2rust_unnamed_6.c2rust_unnamed.background_palette;
                let show_background_left = ppu.mask.show_background_left();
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_prepare_sprite_line")
)]
unsafe fn nes_prepare_sprite_line(
    mut nes: *mut nes,
    mut scanline: u16,
    sprite_line: &mut sprite_line_t,
) {
    let mut pattern_table: *mut *mut u8 =
        &raw mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table as *mut *mut u8;
    let sprite_size = if (*nes).nes_ppu.control.large_sprites() {
        16_u8
    } else {
        8_u8
    };
    sprite_line.sprite_numbers = 0;
    let mut i: u8 = 0_u8;
    while i < 64 {
        let sprite_info = (*nes).nes_ppu.oam.sprite(i);
        if sprite_info.y < 0xef {
            let sprite_y = sprite_info.y + 1;
            let sprite_top = u16::from(sprite_y);
            let sprite_bottom = sprite_top + u16::from(sprite_size);
            if scanline >= sprite_top && scanline < sprite_bottom {
                if sprite_line.sprite_numbers == 8 {
                    (*nes)
                        .nes_ppu
                        .status
                        .set(crate::registers::PpuStatus::SPRITE_OVERFLOW, true);
                    break;
                } else {
                    let large_sprites = (*nes).nes_ppu.control.large_sprites();
                    let spr_base = if large_sprites {
                        if sprite_info.tile.pattern_8x16() {
                            4_u8
                        } else {
                            0_u8
                        }
                    } else if (*nes).nes_ppu.control.sprite_pattern_high() {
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
                    let sprite_bank = *pattern_table.add(usize::from(sprite_slot));
                    let sprite_bit0_p = if sprite_bank.is_null() {
                        ::core::ptr::null::<u8>()
                    } else {
                        sprite_bank.add(usize::from(spr_pattern & 0x3f) << 4)
                    };
                    let host_sprite_row =
                        nes_capture_host_chr_row(nes, sprite_slot, spr_pattern, dy);
                    let index = usize::from(sprite_line.sprite_numbers);
                    let entry = &mut sprite_line.sprite[index];
                    entry.sprite_id = i;
                    entry.sprite_info = sprite_info;
                    let (sprite_bit0, sprite_bit1) = match host_sprite_row {
                        Some(row) => row,
                        None => (
                            *sprite_bit0_p.add(usize::from(dy)),
                            *sprite_bit0_p.add(usize::from(dy) + 8),
                        ),
                    };
                    entry.bit0 = sprite_bit0;
                    entry.bit1 = sprite_bit1;
                    sprite_line.sprite_numbers = sprite_line.sprite_numbers.wrapping_add(1);
                    nes_mapper_ppu_tile_fetch(
                        nes,
                        spr_pattern,
                        pattern_address.wrapping_add(8),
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
fn nes_render_sprite_line(
    sprite_line: &sprite_line_t,
    sprite_palette: &[u32; 16],
    bg_opaque: &[u8; 256],
    show_sprites_left: bool,
    show_background_left: bool,
    show_background: bool,
    status: &mut crate::registers::PpuStatus,
    draw_data: &mut [u32; 256],
) {
    let mut sprite_number = sprite_line.sprite_numbers;
    while sprite_number > 0 {
        let entry = sprite_line.sprite[usize::from(sprite_number - 1)];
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
                if low != 0 && (x >= 8 || show_sprites_left) {
                    let palette_index = usize::from(palette_base | low);
                    if !sprite_info.attributes.behind_background() || bg_opaque[usize::from(x)] == 0
                    {
                        draw_data[usize::from(x)] = sprite_palette[palette_index];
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
        sprite_number -= 1;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.begin_frame")
)]
unsafe fn begin_frame(nes: *mut nes) {
    nes_palette_generate(nes);
    nes_apu_frame(nes);
    (*nes)
        .nes_ppu
        .status
        .set(crate::registers::PpuStatus::SPRITE_ZERO_HIT, false);
    (*nes)
        .nes_ppu
        .status
        .set(crate::registers::PpuStatus::SPRITE_OVERFLOW, false);
    (*nes).scanline = 0_u16;
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.step_visible_line")
)]
unsafe fn step_visible_line(nes: *mut nes, mut dot_remainder: u8) -> u8 {
    let mut scanline_ticks: u16 = (*nes).timing.line_clocks;
    let mut sprite_line: sprite_line_t = sprite_line_t {
        sprite_numbers: 0_u8,
        sprite: [sprite_line_entry_t {
            sprite_id: 0,
            sprite_info: crate::registers::Sprite::default(),
            bit0: 0,
            bit1: 0,
        }; 8],
    };
    let line_mask = (*nes).nes_ppu.mask.bits();
    dot_remainder = dot_remainder.wrapping_add((*nes).timing.remainder_add);
    if dot_remainder >= (*nes).timing.remainder_mod {
        dot_remainder = dot_remainder.wrapping_sub((*nes).timing.remainder_mod);
        scanline_ticks = scanline_ticks.wrapping_add(1);
    }
    if (*nes).nes_ppu.mask.show_sprites() {
        nes_prepare_sprite_line(nes, (*nes).scanline, &mut sprite_line);
    }
    if (*nes).nes_ppu.mask.show_background() {
        if (*nes).nes_mapper.mapper_render_screen.is_some() {
            (*nes)
                .nes_mapper
                .mapper_render_screen
                .expect("non-null function pointer")(nes, 1_u8);
        }
        nes_render_background_line(nes, (*nes).scanline, &mut (*nes).nes_draw_data);
    } else {
        (*nes).nes_draw_data.fill(
            (*nes)
                .nes_ppu
                .c2rust_unnamed_6
                .c2rust_unnamed
                .background_palette[0_usize],
        );
        (*nes).nes_ppu.bg_opaque.fill(0);
    }
    if (*nes).nes_ppu.mask.show_sprites() {
        if (*nes).nes_mapper.mapper_render_screen.is_some() {
            (*nes)
                .nes_mapper
                .mapper_render_screen
                .expect("non-null function pointer")(nes, 0_u8);
        }
        let ppu = &mut (*nes).nes_ppu;
        nes_render_sprite_line(
            &sprite_line,
            &ppu.c2rust_unnamed_6.c2rust_unnamed.sprite_palette,
            &ppu.bg_opaque,
            ppu.mask.show_sprites_left(),
            ppu.mask.show_background_left(),
            ppu.mask.show_background(),
            &mut ppu.status,
            &mut (*nes).nes_draw_data,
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
    nes_opcode(nes, (*nes).timing.line_split as u16);
    if (*nes).nes_ppu.mask.show_background() || (*nes).nes_ppu.mask.show_sprites() {
        (*nes).nes_ppu.oam_addr = 0_u8;
        if (*nes).nes_ppu.v.fine_y() < 7 {
            (*nes).nes_ppu.v.set_fine_y((*nes).nes_ppu.v.fine_y() + 1);
        } else {
            (*nes).nes_ppu.v.set_fine_y(0);
            let mut y = (*nes).nes_ppu.v.coarse_y();
            if y == 29 {
                y = 0_u8;
                (*nes).nes_ppu.v =
                    crate::registers::PpuAddress::from_bits((*nes).nes_ppu.v.bits() ^ 0x800);
            } else if y == 31 {
                y = 0_u8;
            } else {
                y = y.wrapping_add(1);
            }
            (*nes).nes_ppu.v.set_coarse_y(y);
        }
        (*nes).nes_ppu.v = crate::registers::PpuAddress::from_bits(
            ((*nes).nes_ppu.v.bits() & 0xfbe0) | ((*nes).nes_ppu.t.bits() & 0x41f),
        );
    }
    if (*nes).nes_mapper.mapper_hsync.is_some() {
        (*nes)
            .nes_mapper
            .mapper_hsync
            .expect("non-null function pointer")(nes);
    }
    nes_opcode(
        nes,
        scanline_ticks.wrapping_sub(u16::from((*nes).timing.line_split)),
    );
    if (*nes).scanline % u16::from((*nes).timing.apu_frame_divisor)
        == u16::from((*nes).timing.apu_frame_divisor.wrapping_sub(1))
    {
        nes_apu_frame(nes);
    }
    (*nes).scanline = (*nes).scanline.wrapping_add(1);
    dot_remainder
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.finish_frame")
)]
unsafe fn finish_frame(nes: *mut nes, mut dot_remainder: u8) -> u8 {
    let mut scanline_ticks_0: u16 = (*nes).timing.line_clocks;
    dot_remainder = dot_remainder.wrapping_add((*nes).timing.remainder_add);
    if dot_remainder >= (*nes).timing.remainder_mod {
        dot_remainder = dot_remainder.wrapping_sub((*nes).timing.remainder_mod);
        scanline_ticks_0 = scanline_ticks_0.wrapping_add(1);
    }
    nes_opcode(nes, scanline_ticks_0);
    (*nes)
        .nes_ppu
        .status
        .set(crate::registers::PpuStatus::VBLANK, true);
    if (*nes).nes_mapper.mapper_vsync.is_some() {
        (*nes)
            .nes_mapper
            .mapper_vsync
            .expect("non-null function pointer")(nes);
    }
    if (*nes).nes_ppu.control.nmi_enabled() {
        (*nes).nes_cpu.irq_nmi = 1_u8;
    }
    let mut i: u8 = 0_u8;
    while i < (*nes).timing.vblank_lines {
        let mut scanline_ticks_1: u16 = (*nes).timing.line_clocks;
        dot_remainder = dot_remainder.wrapping_add((*nes).timing.remainder_add);
        if dot_remainder >= (*nes).timing.remainder_mod {
            dot_remainder = dot_remainder.wrapping_sub((*nes).timing.remainder_mod);
            scanline_ticks_1 = scanline_ticks_1.wrapping_add(1);
        }
        nes_opcode(nes, scanline_ticks_1);
        i = i.wrapping_add(1);
    }
    (*nes).nes_ppu.status = crate::registers::PpuStatus::from_bits(0_u8);
    let mut scanline_ticks_2: u16 = (*nes).timing.line_clocks;
    dot_remainder = dot_remainder.wrapping_add((*nes).timing.remainder_add);
    if dot_remainder >= (*nes).timing.remainder_mod {
        dot_remainder = dot_remainder.wrapping_sub((*nes).timing.remainder_mod);
        scanline_ticks_2 = scanline_ticks_2.wrapping_add(1);
    }
    if (*nes).nes_rom.mapper_number == 4 {
        // MMC3 approximation includes pre-render A12 rise at scanline split.
        nes_opcode(nes, (*nes).timing.line_split as u16);
        if (*nes).nes_mapper.mapper_hsync.is_some() {
            (*nes)
                .nes_mapper
                .mapper_hsync
                .expect("non-null function pointer")(nes);
        }
        nes_opcode(
            nes,
            scanline_ticks_2.wrapping_sub(u16::from((*nes).timing.line_split)),
        );
    } else {
        nes_opcode(nes, scanline_ticks_2);
    }
    if (*nes).nes_ppu.mask.show_background() || (*nes).nes_ppu.mask.show_sprites() {
        (*nes).nes_ppu.v = crate::registers::PpuAddress::from_bits((*nes).nes_ppu.t.bits());
    }
    if let Some(callback) = (*nes).output.frame {
        callback((*nes).output.data, nes);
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

#[cfg(test)]
mod sprite_line_tests {
    use super::{nes_render_sprite_line, sprite_line_entry_t, sprite_line_t};
    use crate::registers::{PpuStatus, SpriteAttributes, SpriteTile};

    fn sprite_entry(
        sprite_id: u8,
        x: u8,
        attributes: u8,
        bit0: u8,
        bit1: u8,
    ) -> sprite_line_entry_t {
        sprite_line_entry_t {
            sprite_id,
            sprite_info: crate::registers::Sprite {
                y: 0,
                tile: SpriteTile::from_bits(0),
                attributes: SpriteAttributes::from_bits(attributes),
                x,
            },
            bit0,
            bit1,
        }
    }

    #[test]
    fn sprite_pixel_order_and_behind_background_are_preserved() {
        let blank = sprite_entry(1, 0, 0, 0, 0);
        let mut line = sprite_line_t {
            sprite_numbers: 1,
            sprite: [blank; 8],
        };
        line.sprite[0] = sprite_entry(0, 10, 0x20, 0x80, 0);
        let palette = core::array::from_fn(|index| 0x100 + index as u32);
        let mut bg_opaque = [0; 256];
        bg_opaque[10] = 1;
        let mut output = [u32::MAX; 256];
        let mut status = PpuStatus::default();

        nes_render_sprite_line(
            &line,
            &palette,
            &bg_opaque,
            true,
            true,
            true,
            &mut status,
            &mut output,
        );

        assert_eq!(output[10], u32::MAX);
        assert!(status.contains(PpuStatus::SPRITE_ZERO_HIT));

        line.sprite[0] = sprite_entry(1, 10, 0x40, 0x80, 0);
        bg_opaque[10] = 0;
        output.fill(u32::MAX);
        status = PpuStatus::default();
        nes_render_sprite_line(
            &line,
            &palette,
            &bg_opaque,
            true,
            true,
            false,
            &mut status,
            &mut output,
        );

        assert_eq!(output[10], u32::MAX);
        assert_eq!(output[17], palette[1]);
        assert!(!status.contains(PpuStatus::SPRITE_ZERO_HIT));
    }

    #[test]
    fn sprite_zero_hit_respects_left_edge_masks() {
        let blank = sprite_entry(0, 0, 0, 0, 0);
        let mut line = sprite_line_t {
            sprite_numbers: 1,
            sprite: [blank; 8],
        };
        line.sprite[0] = sprite_entry(0, 4, 0, 0x80, 0);
        let palette = [0; 16];
        let mut bg_opaque = [0; 256];
        bg_opaque[4] = 1;
        let mut output = [0; 256];
        let mut status = PpuStatus::default();

        nes_render_sprite_line(
            &line,
            &palette,
            &bg_opaque,
            true,
            false,
            true,
            &mut status,
            &mut output,
        );
        assert!(!status.contains(PpuStatus::SPRITE_ZERO_HIT));

        nes_render_sprite_line(
            &line,
            &palette,
            &bg_opaque,
            true,
            true,
            true,
            &mut status,
            &mut output,
        );
        assert!(status.contains(PpuStatus::SPRITE_ZERO_HIT));
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.step_scanline")
)]
pub(crate) unsafe fn step_scanline(nes: *mut nes, stepper: &mut FrameStepper) -> bool {
    if !stepper.in_frame {
        begin_frame(nes);
        stepper.in_frame = true;
    }
    stepper.dot_remainder = step_visible_line(nes, stepper.dot_remainder);
    if (*nes).scanline as i32 == NES_HEIGHT {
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
pub(crate) unsafe fn run_frame(nes: *mut nes, dot_remainder: u8) -> u8 {
    let mut stepper = FrameStepper::new(dot_remainder);
    while !step_scanline(nes, &mut stepper) {}
    stepper.dot_remainder
}

#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.nes.nes_run"))]
#[cfg(not(target_os = "none"))]
pub unsafe fn nes_run(mut nes: *mut nes) {
    nes_cpu_reset(nes);
    let mut dot_remainder: u8 = 0_u8;
    while (*nes).nes_quit == 0 {
        dot_remainder = run_frame(nes, dot_remainder);
    }
}
