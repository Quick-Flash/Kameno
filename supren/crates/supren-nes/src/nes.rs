/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::bus::BusCallbacks;
use crate::nes_apu::nes_apu_frame;
#[cfg(not(target_os = "none"))]
use crate::nes_cpu::nes_cpu_reset;
use crate::nes_cpu::nes_opcode;
use crate::output::{LineJob, OutputCallbacks, TileRow};
#[cfg(not(target_os = "none"))]
use alloc::boxed::Box;
// Firmware always uses Host-backed cartridge RAM. Inline backing serves only
// host-side legacy ROM loading; retaining both steals ROM-cache capacity.
pub(crate) const INLINE_CARTRIDGE_RAM_BYTES: usize =
    if cfg!(target_os = "none") { 0 } else { 8192 };
pub(crate) const INLINE_PROTECTION_RAM_BYTES: usize =
    if cfg!(target_os = "none") { 0 } else { 2048 };

#[repr(C)]
pub struct nes<'a> {
    pub nes_quit: u8,
    pub scanline: u16,
    /// Owned image for the host-only legacy loader; firmware uses Host bus.
    #[cfg(not(target_os = "none"))]
    pub(crate) rom_image: Option<Box<[u8]>>,
    pub nes_cpu: nes_cpu,
    /// Internal CPU RAM exposed through the CPU bus, separate from registers.
    pub cpu_ram: [u8; 2048],
    pub nes_ppu: nes_ppu,
    pub timing: nes_timing_t,
    pub nes_apu: nes_apu,
    pub nes_mapper: nes_mapper_t,
    /// Native six-bit palette indices, borrowed directly by line output.
    pub nes_draw_data: [u8; 256],
    pub output: OutputCallbacks,
    pub bus: BusCallbacks<'a>,
    /// Mapped byte offsets, including the bus's PRG/CHR storage bases.
    pub prg_offsets: [u32; 4],
    pub chr_offsets: [u32; 8],
    pub(crate) line_job: LineJob,
    pub(crate) owned_storage: bool,
    pub(crate) protection_ram: [u8; INLINE_PROTECTION_RAM_BYTES],
    // Cold owned ROM/RAM buffers must not force wide offsets for CPU registers.
    pub nes_rom: nes_rom_info,
}
#[cfg(not(target_os = "none"))]
impl nes<'_> {
    pub fn loaded_rom(&self) -> &[u8] {
        self.rom_image.as_deref().unwrap_or(&[])
    }
}
#[derive(Copy, Clone)]
#[repr(C)]
pub enum MapperBatteryStorage {
    None = 0,
    Mapper168 = 1,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_mapper_t {
    pub mapper_init: Option<crate::hooks::InitHook>,
    pub mapper_deinit: Option<crate::hooks::DeinitHook>,
    pub mapper_write: Option<crate::hooks::WriteHook>,
    // Only mapper 235 installs a PRG read override. Selected firmware mappers
    // use banked storage directly, with no nullable hook on every byte read.
    #[cfg(feature = "mapper-all")]
    pub mapper_read_prg:
        Option<fn(&mut crate::nes_mapper::nes_mapper235::mapper235_t, u16) -> Option<u8>>,
    pub mapper_sram: Option<crate::hooks::SramHook>,
    pub mapper_read_sram: Option<crate::hooks::ReadSramHook>,
    pub mapper_apu: Option<crate::hooks::ApuHook>,
    pub mapper_read_apu: Option<crate::hooks::ReadApuHook>,
    pub mapper_io_write: Option<crate::hooks::IoWriteHook>,
    pub mapper_cpu_clock: Option<crate::hooks::CpuClockHook>,
    pub mapper_vsync: Option<crate::hooks::VsyncHook>,
    pub mapper_hsync: Option<crate::hooks::HsyncHook>,
    pub mapper_ppu: Option<crate::hooks::PpuHook>,
    pub mapper_ppu_tile_min: u8,
    pub mapper_ppu_tile_max: u8,
    pub mapper_render_screen: Option<crate::hooks::RenderScreenHook>,
    pub mapper_chr_hi: u8,
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    pub mapper4: crate::nes_mapper::nes_mapper4::mapper4_register_t,
    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    pub mapper1: crate::nes_mapper::nes_mapper1::mapper1_register_t,
    #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
    pub mapper9: crate::nes_mapper::nes_mapper9::mapper9_reg_t,
    #[cfg(feature = "mapper-all")]
    pub mapper10: crate::nes_mapper::nes_mapper10::nes_mapper10_t,
    #[cfg(feature = "mapper-all")]
    pub mapper235: crate::nes_mapper::nes_mapper235::mapper235_t,
    #[cfg(feature = "mapper-all")]
    pub mapper246: crate::nes_mapper::nes_mapper246::mapper246_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper52: crate::nes_mapper::nes_mapper52::mapper52_t,
    #[cfg(feature = "mapper-all")]
    pub mapper49: crate::nes_mapper::nes_mapper49::mapper49_t,
    #[cfg(feature = "mapper-all")]
    pub mapper205: crate::nes_mapper::nes_mapper205::mapper205_t,
    #[cfg(feature = "mapper-all")]
    pub mapper51: crate::nes_mapper::nes_mapper51::mapper51_t,
    #[cfg(feature = "mapper-all")]
    pub mapper75: crate::nes_mapper::nes_mapper75::mapper75_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper215: crate::nes_mapper::nes_mapper215::mapper215_t,
    #[cfg(feature = "mapper-all")]
    pub mapper105: crate::nes_mapper::nes_mapper105::mapper105_t,
    #[cfg(feature = "mapper-all")]
    pub mapper114: crate::nes_mapper::nes_mapper114::mapper114_t,
    #[cfg(feature = "mapper-all")]
    pub mapper115: crate::nes_mapper::nes_mapper115::nes_mapper115_t,
    #[cfg(feature = "mapper-all")]
    pub mapper144: crate::nes_mapper::nes_mapper144::mapper144_t,
    #[cfg(feature = "mapper-all")]
    pub mapper121: crate::nes_mapper::nes_mapper121::mapper121_t,
    #[cfg(feature = "mapper-all")]
    pub mapper159: crate::nes_mapper::nes_mapper159::mapper159_t,
    #[cfg(feature = "mapper-all")]
    pub mapper163: crate::nes_mapper::nes_mapper163::nes_mapper163_t,
    #[cfg(feature = "mapper-all")]
    pub mapper17: crate::nes_mapper::nes_mapper17::nes_mapper17_t,
    #[cfg(feature = "mapper-all")]
    pub mapper16: crate::nes_mapper::nes_mapper16::nes_mapper16_t,
    #[cfg(feature = "mapper-all")]
    pub mapper189: crate::nes_mapper::nes_mapper189::mapper189_t,
    #[cfg(feature = "mapper-all")]
    pub mapper178: crate::nes_mapper::nes_mapper178::mapper178_t,
    #[cfg(feature = "mapper-all")]
    pub mapper18: crate::nes_mapper::nes_mapper18::nes_mapper18_t,
    #[cfg(feature = "mapper-all")]
    pub mapper187: crate::nes_mapper::nes_mapper187::mapper187_t,
    #[cfg(feature = "mapper-all")]
    pub mapper191: crate::nes_mapper::nes_mapper191::mapper191_t,
    #[cfg(feature = "mapper-all")]
    pub mapper207: crate::nes_mapper::nes_mapper207::mapper207_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper119: crate::nes_mapper::nes_mapper119::mapper119_t,
    #[cfg(feature = "mapper-all")]
    pub mapper104: crate::nes_mapper::nes_mapper104::mapper104_t,
    #[cfg(feature = "mapper-all")]
    pub mapper111: crate::nes_mapper::nes_mapper111::mapper111_t,
    #[cfg(feature = "mapper-all")]
    pub mapper133: crate::nes_mapper::nes_mapper133::mapper133_t,
    #[cfg(feature = "mapper-all")]
    pub mapper132: crate::nes_mapper::nes_mapper132::mapper132_t,
    #[cfg(feature = "mapper-all")]
    pub mapper149: crate::nes_mapper::nes_mapper149::mapper149_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper136: crate::nes_mapper::nes_mapper136::mapper136_t,
    #[cfg(feature = "mapper-all")]
    pub mapper143: crate::nes_mapper::nes_mapper143::mapper143_t,
    #[cfg(feature = "mapper-all")]
    pub mapper147: crate::nes_mapper::nes_mapper147::mapper147_t,
    #[cfg(feature = "mapper-all")]
    pub mapper138: crate::nes_mapper::nes_mapper138::mapper138_t,
    #[cfg(feature = "mapper-all")]
    pub mapper154: crate::nes_mapper::nes_mapper154::mapper154_t,
    #[cfg(feature = "mapper-all")]
    pub mapper151: crate::nes_mapper::nes_mapper151::mapper151_t,
    #[cfg(feature = "mapper-all")]
    pub mapper153: crate::nes_mapper::nes_mapper153::mapper153_t,
    #[cfg(feature = "mapper-all")]
    pub mapper150: crate::nes_mapper::nes_mapper150::mapper150_t,
    #[cfg(feature = "mapper-all")]
    pub mapper155: crate::nes_mapper::nes_mapper155::mapper155_t,
    #[cfg(feature = "mapper-all")]
    pub mapper31: crate::nes_mapper::nes_mapper31::mapper31_state_t,
    #[cfg(feature = "mapper-all")]
    pub mapper139: crate::nes_mapper::nes_mapper139::mapper139_t,
    #[cfg(feature = "mapper-all")]
    pub mapper158: crate::nes_mapper::nes_mapper158::mapper158_t,
    #[cfg(feature = "mapper-all")]
    pub mapper137: crate::nes_mapper::nes_mapper137::mapper137_t,
    #[cfg(feature = "mapper-all")]
    pub mapper141: crate::nes_mapper::nes_mapper141::mapper141_t,
    #[cfg(feature = "mapper-all")]
    pub mapper142: crate::nes_mapper::nes_mapper142::mapper142_t,
    #[cfg(feature = "mapper-all")]
    pub mapper12: crate::nes_mapper::nes_mapper12::mapper12_t,
    #[cfg(feature = "mapper-all")]
    pub mapper117: crate::nes_mapper::nes_mapper117::mapper117_t,
    #[cfg(feature = "mapper-all")]
    pub mapper112: crate::nes_mapper::nes_mapper112::mapper112_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper80: crate::nes_mapper::nes_mapper80::mapper80_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper116: crate::nes_mapper::nes_mapper116::mapper116_t,
    #[cfg(feature = "mapper-all")]
    pub mapper162: crate::nes_mapper::nes_mapper162::mapper162_t,
    #[cfg(feature = "mapper-all")]
    pub mapper72: crate::nes_mapper::nes_mapper72::mapper72_reg_t,
    #[cfg(feature = "mapper-all")]
    pub mapper171: crate::nes_mapper::nes_mapper171::mapper171_t,
    #[cfg(feature = "mapper-all")]
    pub mapper232: crate::nes_mapper::nes_mapper232::mapper232_reg_t,
    #[cfg(feature = "mapper-all")]
    pub mapper244: crate::nes_mapper::nes_mapper244::mapper244_state_t,
    #[cfg(feature = "mapper-all")]
    pub mapper36: crate::nes_mapper::nes_mapper36::mapper36_t,
    #[cfg(feature = "mapper-all")]
    pub mapper46: crate::nes_mapper::nes_mapper46::mapper46_reg_t,
    #[cfg(feature = "mapper-all")]
    pub mapper50: crate::nes_mapper::nes_mapper50::mapper50_t,
    #[cfg(feature = "mapper-all")]
    pub mapper243: crate::nes_mapper::nes_mapper243::mapper243_t,
    #[cfg(feature = "mapper-all")]
    pub mapper247: crate::nes_mapper::nes_mapper247::mapper247_t,
    #[cfg(feature = "mapper-all")]
    pub mapper172: crate::nes_mapper::nes_mapper172::mapper172_t,
    #[cfg(feature = "mapper-all")]
    pub mapper70: crate::nes_mapper::nes_mapper70::nes_mapper70_t,
    #[cfg(feature = "mapper-all")]
    pub mapper173: crate::nes_mapper::nes_mapper173::mapper173_t,
    #[cfg(feature = "mapper-all")]
    pub mapper41: crate::nes_mapper::nes_mapper41::mapper41_t,
    #[cfg(feature = "mapper-all")]
    pub mapper231: crate::nes_mapper::nes_mapper231::mapper231_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper242: crate::nes_mapper::nes_mapper242::mapper242_t,
    #[cfg(feature = "mapper-all")]
    pub mapper164: crate::nes_mapper::nes_mapper164::nes_mapper164_t,
    #[cfg(feature = "mapper-all")]
    pub mapper230: crate::nes_mapper::nes_mapper230::mapper230_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper229: crate::nes_mapper::nes_mapper229::mapper229_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper62: crate::nes_mapper::nes_mapper62::mapper62_t,
    #[cfg(feature = "mapper-all")]
    pub mapper166: crate::nes_mapper::nes_mapper166::mapper166_t,
    #[cfg(feature = "mapper-all")]
    pub mapper40: crate::nes_mapper::nes_mapper40::mapper40_t,
    #[cfg(feature = "mapper-all")]
    pub mapper57: crate::nes_mapper::nes_mapper57::mapper57_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper76: crate::nes_mapper::nes_mapper76::mapper76_t,
    #[cfg(feature = "mapper-all")]
    pub mapper42: crate::nes_mapper::nes_mapper42::mapper42_t,
    #[cfg(feature = "mapper-all")]
    pub mapper167: crate::nes_mapper::nes_mapper167::mapper167_t,
    #[cfg(feature = "mapper-all")]
    pub mapper226: crate::nes_mapper::nes_mapper226::mapper226_reg_t,
    #[cfg(feature = "mapper-all")]
    pub mapper13: crate::nes_mapper::nes_mapper13::mapper13_state_t,
    #[cfg(feature = "mapper-all")]
    pub mapper96: crate::nes_mapper::nes_mapper96::mapper96_register,
    #[cfg(feature = "mapper-all")]
    pub mapper91: crate::nes_mapper::nes_mapper91::mapper91_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper73: crate::nes_mapper::nes_mapper73::mapper73_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper83: crate::nes_mapper::nes_mapper83::mapper83_t,
    #[cfg(feature = "mapper-all")]
    pub mapper95: crate::nes_mapper::nes_mapper95::mapper95_t,
    #[cfg(feature = "mapper-all")]
    pub mapper85: crate::nes_mapper::nes_mapper85::mapper85_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper90: crate::nes_mapper::nes_mapper90::mapper90_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper192: crate::nes_mapper::nes_mapper192::nes_mapper192_t,
    #[cfg(feature = "mapper-all")]
    pub mapper74: crate::nes_mapper::nes_mapper74::nes_mapper74_t,
    #[cfg(feature = "mapper-all")]
    pub mapper77: crate::nes_mapper::nes_mapper77::nes_mapper77_t,
    #[cfg(feature = "mapper-all")]
    pub mapper64: crate::nes_mapper::nes_mapper64::nes_mapper64_t,
    #[cfg(feature = "mapper-all")]
    pub mapper47: crate::nes_mapper::nes_mapper47::mapper47_t,
    #[cfg(feature = "mapper-all")]
    pub mapper254: crate::nes_mapper::nes_mapper254::mapper254_t,
    #[cfg(feature = "mapper-all")]
    pub mapper195: crate::nes_mapper::nes_mapper195::nes_mapper195_t,
    #[cfg(feature = "mapper-all")]
    pub mapper69: crate::nes_mapper::nes_mapper69::nes_mapper69_t,
    #[cfg(feature = "mapper-all")]
    pub mapper30: crate::nes_mapper::nes_mapper30::mapper30_t,
    #[cfg(feature = "mapper-all")]
    pub mapper168: crate::nes_mapper::nes_mapper168::mapper168_register,
    #[cfg(feature = "mapper-all")]
    pub mapper165: crate::nes_mapper::nes_mapper165::mapper165_t,
    #[cfg(feature = "mapper-all")]
    pub mapper176: crate::nes_mapper::nes_mapper176::mapper176_t,
    #[cfg(feature = "mapper-all")]
    pub mapper19: crate::nes_mapper::nes_mapper19::nes_mapper19_t,
    #[cfg(feature = "mapper-all")]
    pub mapper198: crate::nes_mapper::nes_mapper198::mapper198_t,
    #[cfg(feature = "mapper-all")]
    pub mapper209: crate::nes_mapper::nes_mapper209::mapper209_t,
    #[cfg(feature = "mapper-all")]
    pub mapper211: crate::nes_mapper::nes_mapper211::mapper211_t,
    #[cfg(feature = "mapper-all")]
    pub mapper245: crate::nes_mapper::nes_mapper245::mapper245_t,
    #[cfg(feature = "mapper-all")]
    pub mapper25: crate::nes_mapper::nes_mapper25::mapper25_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper21: crate::nes_mapper::nes_mapper21::mapper21_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper24: crate::nes_mapper::nes_mapper24::mapper24_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper23: crate::nes_mapper::nes_mapper23::mapper23_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper26: crate::nes_mapper::nes_mapper26::mapper26_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper32: crate::nes_mapper::nes_mapper32::mapper32_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper253: crate::nes_mapper::nes_mapper253::mapper253_t,
    #[cfg(feature = "mapper-all")]
    pub mapper45: crate::nes_mapper::nes_mapper45::mapper45_t,
    #[cfg(feature = "mapper-all")]
    pub mapper6: crate::nes_mapper::nes_mapper6::mapper6_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper68: crate::nes_mapper::nes_mapper68::nes_mapper68_t,
    #[cfg(feature = "mapper-all")]
    pub mapper5: crate::nes_mapper::nes_mapper5::mapper5_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper199: crate::nes_mapper::nes_mapper199::mapper199_t,
    #[cfg(feature = "mapper-all")]
    pub mapper22: crate::nes_mapper::nes_mapper22::mapper22_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper99: crate::nes_mapper::nes_mapper99::mapper99_t,
    #[cfg(feature = "mapper-all")]
    pub mapper33: crate::nes_mapper::nes_mapper33::mapper33_t,
    #[cfg(feature = "mapper-all")]
    pub mapper65: crate::nes_mapper::nes_mapper65::nes_mapper65_t,
    #[cfg(feature = "mapper-all")]
    pub mapper206: crate::nes_mapper::nes_mapper206::mapper206_t,
    #[cfg(feature = "mapper-all")]
    pub mapper67: crate::nes_mapper::nes_mapper67::nes_mapper67_t,
    #[cfg(feature = "mapper-all")]
    pub mapper88: crate::nes_mapper::nes_mapper88::mapper88_register_t,
    #[cfg(feature = "mapper-all")]
    pub mapper210: crate::nes_mapper::nes_mapper210::mapper210_t,
    #[cfg(feature = "mapper-all")]
    pub mapper28: crate::nes_mapper::nes_mapper28::mapper28_t,
    #[cfg(feature = "mapper-all")]
    pub mapper82: crate::nes_mapper::nes_mapper82::mapper82_register,
    #[cfg(feature = "mapper-all")]
    pub mapper118: crate::nes_mapper::nes_mapper118::mapper118_t,
    #[cfg(feature = "mapper-all")]
    pub mapper252: crate::nes_mapper::nes_mapper252::mapper252_t,
    #[cfg(feature = "mapper-all")]
    pub mapper196: crate::nes_mapper::nes_mapper196::mapper196_t,
    #[cfg(feature = "mapper-all")]
    pub mapper197: crate::nes_mapper::nes_mapper197::mapper197_t,
    #[cfg(feature = "mapper-all")]
    pub mapper249: crate::nes_mapper::nes_mapper249::mapper249_t,
    #[cfg(feature = "mapper-all")]
    pub mapper48: crate::nes_mapper::nes_mapper48::mapper48_t,
    #[cfg(feature = "mapper-all")]
    pub mapper251: crate::nes_mapper::nes_mapper251::mapper251_t,
    #[cfg(feature = "mapper-all")]
    pub mapper194: crate::nes_mapper::nes_mapper194::mapper194_t,
    #[cfg(feature = "mapper-all")]
    pub mapper250: crate::nes_mapper::nes_mapper250::mapper250_t,
    #[cfg(feature = "mapper-all")]
    pub mapper44: crate::nes_mapper::nes_mapper44::mapper44_t,
    #[cfg(feature = "mapper-all")]
    pub mapper37: crate::nes_mapper::nes_mapper37::mapper37_t,
    #[cfg(feature = "mapper-all")]
    pub mapper255: crate::nes_mapper::nes_mapper255::mapper255_t,
    #[cfg(feature = "mapper-all")]
    pub mapper208: crate::nes_mapper::nes_mapper208::mapper208_t,
    pub mapper_battery_storage: MapperBatteryStorage,
    pub mapper_state_reapply: Option<crate::hooks::StateReapplyHook>,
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
    /// Quarter of the frame's sample buffer the next APU step renders. Kept
    /// apart from `clock_count`, which a $4017 write resets: games that write
    /// $4017 every frame would otherwise restart mid-frame and skip handing
    /// the frame's samples to the host.
    pub segment: u8,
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
impl Default for nes_apu_exp_t {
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
            mmc5_square: [nes_apu_mmc5_square_t::default(); 2],
            mmc5_pcm_output: 0,
            mmc5_pcm_read_mode: 0,
            mmc5_pcm_irq_enabled: 0,
            vrc7: vrc7_t::default(),
        }
    }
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
impl Default for vrc7_t {
    fn default() -> Self {
        Self {
            reg: [0; 64],
            inst_dump: [0; 8],
            slot: [vrc7_slot_t::default(); 12],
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
#[derive(Copy, Clone, Default)]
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
pub struct nes_ppu {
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
#[repr(C)]
pub struct PpuBankMap {
    pub pattern: [PpuPatternBank; 8],
    pub nametable: [PpuNameBank; 4],
}
#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum PpuPatternBank {
    Storage = 0,
    Delegated = 1,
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
mod ppu_bank_map_tests {
    use super::{PpuBankMap, nes, nes_cpu, nes_ppu};
    use core::mem::{align_of, offset_of, size_of};

    #[test]
    fn named_bank_map_preserves_compact_layout() {
        assert_eq!(size_of::<PpuBankMap>(), 40);
        assert_eq!(align_of::<PpuBankMap>(), 4);
        assert_eq!(offset_of!(PpuBankMap, pattern), 0);
        assert_eq!(offset_of!(PpuBankMap, nametable), 8);
        assert_eq!(size_of::<nes_ppu>(), 6372);
        assert_eq!(align_of::<nes_ppu>(), 4);
        assert_eq!(offset_of!(nes_ppu, banks), 12);
    }

    #[test]
    fn cpu_ram_is_disjoint_and_adjacent_to_cpu_state() {
        assert_eq!(size_of::<nes_cpu>(), 76);
        assert!(offset_of!(nes, nes_cpu) < 32);
        assert_eq!(
            offset_of!(nes, cpu_ram),
            offset_of!(nes, nes_cpu) + size_of::<nes_cpu>()
        );
        assert_eq!(offset_of!(nes, nes_ppu), offset_of!(nes, cpu_ram) + 2048);
    }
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
    // Host capability is stable until reset; uses existing padding byte.
    pub(crate) prefetch_enabled: bool,
    pub cycles: u16,
    // Base zero is invalid: only immutable $8000..$ffff ROM is cached.
    pub(crate) fetch_base: u16,
    pub(crate) fetch_bytes: [u8; 16],
    pub prg_banks: [PrgBank; 4],
    pub joypad: nes_joypad,
}

#[derive(Copy, Clone)]
#[repr(u8)]
pub enum PrgBank {
    Unmapped = 0,
    Rom(u32),
    Mapper31(u8),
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
#[repr(C)]
pub struct nes_rom_info {
    pub prg_rom_size: u16,
    pub chr_rom_size: u16,
    pub prg_rom_offset: u32,
    pub chr_rom_offset: u32,
    pub chr_ram: [u8; INLINE_CARTRIDGE_RAM_BYTES],
    pub sram: [u8; INLINE_CARTRIDGE_RAM_BYTES],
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

#[derive(Copy, Clone, Default)]
// Sprite snapshots and enclosing line jobs cross cores as word-aligned copies.
#[repr(C, align(4))]
pub struct sprite_line_t {
    pub sprite_numbers: u8,
    pub sprite: [sprite_line_entry_t; 8],
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct sprite_line_entry_t {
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

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_timing_set_pal")
)]
pub(crate) fn nes_timing_set_pal(nes: &mut nes) {
    nes.timing.line_clocks = 106_u16;
    nes.timing.line_split = 80_u8;
    nes.timing.remainder_add = 9_u8;
    nes.timing.remainder_mod = 16_u8;
    nes.timing.vblank_lines = 70_u8;
    nes.timing.frame_rate = 50_u8;
    nes.timing.apu_frame_divisor = 78_u8;
    nes.timing.cpu_clock = 1662607_u32;
    nes.timing.samples_per_frame = 882;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_timing_set_ntsc")
)]
pub(crate) fn nes_timing_set_ntsc(nes: &mut nes) {
    nes.timing.line_clocks = 113_u16;
    nes.timing.line_split = 85_u8;
    nes.timing.remainder_add = 2_u8;
    nes.timing.remainder_mod = 3_u8;
    nes.timing.vblank_lines = 20_u8;
    nes.timing.frame_rate = 60_u8;
    nes.timing.apu_frame_divisor = 66_u8;
    nes.timing.cpu_clock = 1789773_u32;
    nes.timing.samples_per_frame = 735;
}
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.nes.nes_init"))]
#[cfg(not(target_os = "none"))]
pub fn nes_init() -> Box<nes<'static>> {
    let mut allocation = Box::<nes<'static>>::new_uninit();
    // SAFETY: allocation is fresh, aligned, and uninitialized. Initializer
    // writes every field in place before assuming the box initialized.
    unsafe { nes_init_in_place(allocation.as_mut_ptr()) };
    // SAFETY: `nes_init_in_place` initialized every field above.
    unsafe { allocation.assume_init() }
}

/// Initialize one complete context directly in its final storage.
///
/// # Safety
/// `destination` must be aligned, writable, and point to uninitialized storage
/// for one `nes` value. Caller must not overwrite a live context.
pub(crate) unsafe fn nes_init_in_place(destination: *mut nes<'_>) {
    // SAFETY: caller provides a valid writable allocation. This byte clear is
    // an initialization primitive, not a claim that arbitrary zeroed Rust
    // values are valid. Immediately afterward, write non-zero-safe state:
    // host owner, PRG/PPU bank enums, callbacks, and mapper enum. Remaining
    // fields are integers, fixed arrays, or integer-backed register wrappers;
    // mapper register structs contain only those same fields.
    unsafe { core::ptr::write_bytes(destination, 0, 1) };
    unsafe {
        core::ptr::addr_of_mut!((*destination).nes_cpu.prg_banks).write([PrgBank::Unmapped; 4]);
        core::ptr::addr_of_mut!((*destination).nes_ppu.banks).write(PpuBankMap {
            pattern: [PpuPatternBank::Storage; 8],
            nametable: [PpuNameBank::Vram(0); 4],
        });
        core::ptr::addr_of_mut!((*destination).bus).write(BusCallbacks::empty());
        core::ptr::addr_of_mut!((*destination).output).write(OutputCallbacks::empty());
        #[cfg(not(target_os = "none"))]
        core::ptr::addr_of_mut!((*destination).rom_image).write(None);
        crate::nes_mapper::nes_mapper_initialize_empty_in_place(core::ptr::addr_of_mut!(
            (*destination).nes_mapper
        ));
    }
    // SAFETY: all fields are valid after explicit writes above. Integer and
    // array fields received zero bytes; every enum, owner, and callback was set.
    nes_timing_set_ntsc(unsafe { &mut *destination });
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_deinit")
)]
#[cfg(not(target_os = "none"))]
pub fn nes_deinit(mut nes: Box<nes>) -> i32 {
    nes.nes_quit = 1_u8;
    drop(nes);
    NES_OK
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_palette_generate")
)]
pub(crate) fn nes_palette_generate_state(ppu: &mut nes_ppu) {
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
    for group in 0..4 {
        let base = group * 4;
        ppu.background_palette_keys[group] = u32::from_le_bytes([
            colors[base] as u8,
            colors[base + 1] as u8,
            colors[base + 2] as u8,
            colors[base + 3] as u8,
        ]);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_palette_generate")
)]
pub(crate) unsafe fn nes_palette_generate(nes: &mut nes) {
    nes_palette_generate_state(&mut nes.nes_ppu);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_mapper_ppu_tile_fetch")
)]
fn nes_mapper_ppu_tile_fetch(nes: &mut nes, tile: u8, address: u16) {
    if let Some(hook) = nes.nes_mapper.mapper_ppu
        && tile >= nes.nes_mapper.mapper_ppu_tile_min
        && tile <= nes.nes_mapper.mapper_ppu_tile_max
    {
        // Mapper callbacks are unsafe because they mutate core state recursively.
        unsafe { hook.call(nes, address) };
    }
}
#[inline]
fn nes_pattern_bank(nes: &nes, slot: usize) -> PpuPatternBank {
    nes.nes_ppu.banks.pattern[slot]
}
#[inline]
unsafe fn nes_storage_chr_row(nes: &nes, slot: usize, pattern: u8, row: u8) -> Option<(u8, u8)> {
    let offset = nes.chr_offsets[slot].wrapping_sub(nes.bus.chr_base) as usize
        + usize::from(pattern & 0x3f) * 16
        + usize::from(row);
    crate::nes_rom::nes_chr_rom_row(nes, offset)
}
#[inline]
fn inline_chr_row(nes: &nes, slot: usize, pattern: u8, row: u8) -> Option<(u8, u8)> {
    #[cfg(feature = "mapper-all")]
    match nes.nes_rom.mapper_number {
        6 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let ram = &nes.nes_mapper.mapper6.chr_ram;
            return Some((ram[offset], ram[offset + 8]));
        }
        1 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let ram = &nes.nes_mapper.mapper1.chr_ram;
            return Some((ram[offset], ram[offset + 8]));
        }
        19 => {
            let mapped = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let page = mapped / 1024;
            let offset = mapped % 1024;
            let vram = &nes.nes_ppu.ppu_vram[page];
            return Some((vram[offset], vram[offset + 8]));
        }
        4 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let ram = &nes.protection_ram;
            return Some((ram[offset], ram[offset + 8]));
        }
        245 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper245.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        13 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper13.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        74 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper74.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        30 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper30.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        253 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper253.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        168 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper168.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        165 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper165.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        192 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper192.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        195 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper195.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        199 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper199.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        96 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper96.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        119 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper119.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        176 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let wram = &nes.nes_mapper.mapper176.wram;
            return Some((wram[offset], wram[offset + 8]));
        }
        191 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper191.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        77 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper77.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        85 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper85.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        163 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper163.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        254 => {
            let offset = nes.chr_offsets[slot] as usize
                + usize::from(pattern & 0x3f) * 16
                + usize::from(row);
            let chr_ram = &nes.nes_mapper.mapper254.chr_ram;
            return Some((chr_ram[offset], chr_ram[offset + 8]));
        }
        _ => {}
    }
    let _ = (nes, slot, pattern, row);
    None
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_capture_host_chr_row")
)]
unsafe fn nes_capture_host_chr_row(
    nes: &mut nes,
    slot: u8,
    pattern: u8,
    row: u8,
) -> Option<(u8, u8)> {
    unsafe {
        let (host, offset, mapper_row) = {
            let core = &*nes;
            let slot = usize::from(slot);
            // SAFETY: callers derive slots from a 0/4 pattern-table base plus a
            // tile index in 0..4, so this fits both fixed eight-entry arrays.
            let pattern_bank = *core.nes_ppu.banks.pattern.get_unchecked(slot);
            if pattern_bank != PpuPatternBank::Delegated {
                return None;
            }
            if let Some(host) = core.bus.host {
                (
                    Some(host),
                    core.chr_offsets[slot] + u32::from(pattern & 0x3f) * 16,
                    None,
                )
            } else if let Some(row_offsets) = inline_chr_row(core, slot, pattern, row) {
                (None, 0, Some(row_offsets))
            } else {
                return None;
            }
        };
        match (host, mapper_row) {
            (Some(host), None) => {
                let bytes = host.chr_read_row(offset + u32::from(row));
                Some((bytes as u8, (bytes >> 8) as u8))
            }
            (None, Some(row)) => Some(row),
            _ => None,
        }
    }
}

#[cfg(all(test, any(feature = "mapper-all", feature = "mapper9")))]
mod host_mmc2_render_tests {
    use super::{nes_background_line, nes_deinit, nes_init};
    use crate::{bus::BusHost, nes_mapper, nes_ppu};
    use core::cell::RefCell;
    use std::rc::Rc;

    struct MockChr {
        bytes: Vec<u8>,
        reads: Vec<u32>,
    }

    std::thread_local! {
        static ACTIVE_CHR: RefCell<Option<Rc<RefCell<MockChr>>>> = const { RefCell::new(None) };
    }

    fn chr_read(_data: &mut (), offset: u32) -> u8 {
        let chr = ACTIVE_CHR
            .with(|active| Rc::clone(active.borrow().as_ref().expect("CHR bus installed")));
        let mut chr = chr.borrow_mut();
        chr.reads.push(offset);
        chr.bytes[offset as usize]
    }
    fn chr_write(_data: &mut (), _offset: u32, _value: u8) {
        panic!("unexpected CHR write")
    }
    fn unused_prg_read(_data: &mut (), _offset: u32) -> u8 {
        panic!("unexpected PRG read")
    }
    fn unused_ram_read(_data: &mut (), _offset: u16) -> u8 {
        panic!("unexpected RAM read")
    }
    fn unused_ram_write(_data: &mut (), _offset: u16, _value: u8) {
        panic!("unexpected RAM write")
    }
    struct Mmc2BusHost;
    impl BusHost for Mmc2BusHost {
        fn prg_read(&self, offset: u32) -> u8 {
            unused_prg_read(&mut (), offset)
        }
        fn ram_read(&self, offset: u16) -> u8 {
            unused_ram_read(&mut (), offset)
        }
        fn ram_write(&self, offset: u16, value: u8) {
            unused_ram_write(&mut (), offset, value)
        }
        fn chr_read(&self, offset: u32) -> u8 {
            chr_read(&mut (), offset)
        }
        fn chr_write(&self, offset: u32, value: u8) {
            chr_write(&mut (), offset, value)
        }
    }
    static BUS: Mmc2BusHost = Mmc2BusHost;

    #[test]
    fn mmc2_reads_fd_from_old_bank_and_fe_from_latched_bank() {
        unsafe {
            let mut context = nes_init();
            let chr = Rc::new(RefCell::new(MockChr {
                bytes: (0..32768)
                    .map(|offset| 0x10 + (offset / 4096) as u8)
                    .collect(),
                reads: Vec::new(),
            }));
            ACTIVE_CHR.with(|active| active.replace(Some(Rc::clone(&chr))));
            context.bus.host = Some(&BUS);
            context.nes_rom.chr_rom_size = 4;
            nes_mapper::nes_load_chrrom_4k(0, 1, &mut context);
            nes_mapper::nes_load_chrrom_4k(1, 2, &mut context);
            for bank in &mut (*context).nes_ppu.banks.pattern {
                *bank = crate::nes::PpuPatternBank::Delegated;
            }
            nes_ppu::nes_ppu_init(&mut context);
            context.nes_ppu.ppu_vram[0][0] = 0xfd;
            context.nes_ppu.ppu_vram[0][1] = 0xfe;

            context.nes_rom.mapper_number = 9;
            assert_eq!(crate::nes_mapper::nes_load_mapper(&mut context), 0);
            nes_mapper::nes_load_chrrom_4k(0, 1, &mut context);
            nes_mapper::nes_load_chrrom_4k(1, 2, &mut context);
            context.nes_mapper.mapper9 = crate::nes_mapper::nes_mapper9::mapper9_reg_t {
                prg: 0,
                creg: [0, 1, 2, 3],
                latch0: 1,
                latch1: 1,
            };

            let mut line = [0u8; 256];
            nes_background_line::<true>(&mut context, 0, &mut line);

            assert_eq!(&chr.borrow().reads[..4], &[8144, 8152, 4064, 4072]);
            assert_eq!(chr.borrow().bytes[8144], 0x11);
            assert_eq!(chr.borrow().bytes[4064], 0x10);
            assert_eq!(context.line_job.background[0].lo, 0x11);
            assert_eq!(context.line_job.background[0].hi, 0x11);
            assert_eq!(context.line_job.background[1].lo, 0x10);
            assert_eq!(context.line_job.background[1].hi, 0x10);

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
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_extended_bg_row")
)]
unsafe fn nes_extended_bg_row(
    nes: &nes,
    ex_bank: u16,
    pattern_id: u8,
    fine_y: u8,
) -> Option<(u8, u8)> {
    let address = u32::from(ex_bank)
        .wrapping_mul(4096_u32)
        .wrapping_add(u32::from(pattern_id) << 4)
        .wrapping_add(u32::from(fine_y));
    crate::nes_rom::nes_chr_rom_row(nes, address as usize)
}
// Each nibble becomes four byte masks, MSB pixel first. Keep hot lookup data
// with the copied NES code rather than paying XIP reads for every tile.
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.tile_masks")
)]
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_draw_background_tile")
)]
/// # Safety
/// `x <= 248` and `palette` is one of 0, 4, 8, 12. Callers emit only
/// complete eight-pixel tiles; partial first/last tiles use the pixel path.
unsafe fn nes_draw_background_tile(
    background_palette: &[u32; 16],
    show_background_left: bool,
    bg_opaque: &mut [u8; 256],
    out: &mut [u8; 256],
    x: u8,
    lo: u8,
    hi: u8,
    palette: u8,
) {
    let x = usize::from(x);
    let palette = usize::from(palette);
    let backdrop = background_palette[0] as u8;
    let colors = &background_palette[palette..palette + 4];
    let bg_opaque = &mut bg_opaque[x..x + 8];
    let out = &mut out[x..x + 8];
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
    if x < 8 && !show_background_left {
        bg_opaque[..8 - x].fill(0);
        out[..8 - x].fill(backdrop);
    }
}

/// Same bounds contract as nes_draw_background_tile. palette_key packs the
/// current selected palette's four indices, refreshed by nes_palette_generate.
/// Mapper fetches already happened; a hit skips only pixel expansion.
#[inline(always)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_draw_background_tile_cached")
)]
unsafe fn nes_draw_background_tile_cached(
    cache: &mut [BackgroundTileCacheEntry; 64],
    background_palette: &[u32; 16],
    show_background_left: bool,
    bg_opaque: &mut [u8; 256],
    out: &mut [u8; 256],
    x: u8,
    lo: u8,
    hi: u8,
    palette: u8,
    palette_key: u32,
) {
    unsafe {
        let pattern = u32::from(lo) | (u32::from(hi) << 8);
        // Mix all pattern bits before choosing a slot; high-plane high bits must
        // not collide systematically with blank rows. Palette group spreads rows
        // shared by different palettes without changing their full content key.
        let hash_key = pattern | (u32::from(palette) << 14);
        let slot = (hash_key.wrapping_mul(0x9e37_79b1) >> 26) as usize;
        let entry = &mut cache[slot];
        if entry.pattern == pattern && entry.palette == palette_key {
            // SAFETY: the caller guarantees x <= 248, so complete windows fit.
            out[usize::from(x)..usize::from(x) + 8].copy_from_slice(&entry.pixels);
            bg_opaque[usize::from(x)..usize::from(x) + 8].copy_from_slice(&entry.opaque);
        } else {
            // Render the unmasked tile into its destination before remembering it.
            // Clipping below uses the current backdrop even when the entry hits.
            nes_draw_background_tile(background_palette, true, bg_opaque, out, x, lo, hi, palette);
            entry.pattern = pattern;
            entry.palette = palette_key;
            entry
                .pixels
                .copy_from_slice(&out[usize::from(x)..usize::from(x) + 8]);
            entry
                .opaque
                .copy_from_slice(&bg_opaque[usize::from(x)..usize::from(x) + 8]);
        }
        if x < 8 && !show_background_left {
            let pixels = &mut out[usize::from(x)..usize::from(x) + 8];
            let opaque = &mut bg_opaque[usize::from(x)..usize::from(x) + 8];
            opaque[..usize::from(8 - x)].fill(0);
            pixels[..usize::from(8 - x)].fill(background_palette[0] as u8);
        }
    }
}

#[cfg(test)]
mod background_tile_tests {
    use super::{
        BackgroundTileCacheEntry, nes_draw_background_tile, nes_draw_background_tile_cached,
    };

    fn slot(lo: u8, hi: u8, palette: u8) -> usize {
        let pattern = u32::from(lo) | (u32::from(hi) << 8);
        let key = (pattern | (u32::from(palette) << 14)).wrapping_mul(0x9e37_79b1);
        (key >> 26) as usize
    }

    fn palette_key(palette: &[u32; 16], palette_index: u8) -> u32 {
        let base = usize::from(palette_index);
        u32::from_le_bytes([
            palette[base] as u8,
            palette[base + 1] as u8,
            palette[base + 2] as u8,
            palette[base + 3] as u8,
        ])
    }

    unsafe fn render_reference(
        palette: &[u32; 16],
        show_left: bool,
        opacity: &mut [u8; 256],
        output: &mut [u8; 256],
        x: u8,
        lo: u8,
        hi: u8,
        palette_index: u8,
    ) {
        unsafe {
            nes_draw_background_tile(
                palette,
                show_left,
                opacity,
                output,
                x,
                lo,
                hi,
                palette_index,
            );
        }
    }

    unsafe fn render_cached(
        cache: &mut [BackgroundTileCacheEntry; 64],
        palette: &[u32; 16],
        show_left: bool,
        opacity: &mut [u8; 256],
        output: &mut [u8; 256],
        x: u8,
        lo: u8,
        hi: u8,
        palette_index: u8,
    ) {
        unsafe {
            nes_draw_background_tile_cached(
                cache,
                palette,
                show_left,
                opacity,
                output,
                x,
                lo,
                hi,
                palette_index,
                palette_key(palette, palette_index),
            );
        }
    }

    #[test]
    fn complete_edge_tiles_preserve_neighboring_pixels() {
        let palette = core::array::from_fn(|index| index as u32 * 0x0101_0101);
        let mut opacity = [0xa5; 256];
        let mut output = [u8::MAX; 256];
        // SAFETY: last complete tile and last four-color palette.
        unsafe {
            nes_draw_background_tile(
                &palette,
                false,
                &mut opacity,
                &mut output,
                248,
                0x81,
                0x42,
                12,
            );
        }
        assert_eq!(&output[248..], &[13, 14, 12, 12, 12, 12, 14, 13]);
        assert_eq!(&opacity[248..], &[1, 1, 0, 0, 0, 0, 1, 1]);
        assert!(output[..248].iter().all(|&pixel| pixel == u8::MAX));
        assert!(opacity[..248].iter().all(|&pixel| pixel == 0xa5));
        // SAFETY: first complete tile and a valid four-color palette.
        unsafe {
            nes_draw_background_tile(
                &palette,
                false,
                &mut opacity,
                &mut output,
                0,
                0xff,
                0xff,
                12,
            );
        }
        assert_eq!(&output[..8], &[0; 8]);
        assert_eq!(&opacity[..8], &[0; 8]);
        assert!(output[8..248].iter().all(|&pixel| pixel == u8::MAX));
    }

    #[test]
    fn background_tile_decodes_all_bitplanes_and_left_edge_clipping() {
        let palette = core::array::from_fn(|index| (0x20 + index as u32) * 0x0101_0101);
        for lo in 0_u16..=u8::MAX.into() {
            for hi in 0_u16..=u8::MAX.into() {
                for show_background_left in [false, true] {
                    let mut bg_opaque = [0xa5; 256];
                    let mut output = [u8::MAX; 256];
                    unsafe {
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
                    }

                    for pixel in 0..8 {
                        let shift = 7 - pixel;
                        let value = ((lo as u8 >> shift) & 1) | (((hi as u8 >> shift) & 1) << 1);
                        let index = 3 + pixel;
                        if index < 8 && !show_background_left {
                            assert_eq!(bg_opaque[index], 0);
                            assert_eq!(output[index], palette[0] as u8);
                        } else {
                            assert_eq!(bg_opaque[index], u8::from(value != 0));
                            assert_eq!(output[index], palette[8 + usize::from(value)] as u8);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn zeroed_cache_entry_matches_zero_pattern_and_palette() {
        let palette = [0; 16];
        let mut cache = [BackgroundTileCacheEntry::default(); 64];
        let mut expected_opacity = [0x5a; 256];
        let mut expected_output = [0xa5; 256];
        let mut actual_opacity = expected_opacity;
        let mut actual_output = expected_output;
        unsafe {
            render_reference(
                &palette,
                true,
                &mut expected_opacity,
                &mut expected_output,
                16,
                0,
                0,
                0,
            );
            render_cached(
                &mut cache,
                &palette,
                true,
                &mut actual_opacity,
                &mut actual_output,
                16,
                0,
                0,
                0,
            );
        }
        assert_eq!(actual_opacity, expected_opacity);
        assert_eq!(actual_output, expected_output);
        assert_eq!(cache[0].pattern, 0);
        assert_eq!(cache[0].palette, 0);
        assert_eq!(cache[0].pixels, [0; 8]);
        assert_eq!(cache[0].opaque, [0; 8]);
    }

    #[test]
    fn cache_miss_matches_reference_and_exact_key_hit_copies_entry() {
        let palette = core::array::from_fn(|index| (0x20 + index as u32) * 0x0101_0101);
        let lo = 0x96;
        let hi = 0x69;
        let palette_index = 4;
        let mut cache = [BackgroundTileCacheEntry::default(); 64];
        let mut expected_opacity = [0x5a; 256];
        let mut expected_output = [0xa5; 256];
        let mut actual_opacity = expected_opacity;
        let mut actual_output = expected_output;
        unsafe {
            render_reference(
                &palette,
                true,
                &mut expected_opacity,
                &mut expected_output,
                24,
                lo,
                hi,
                palette_index,
            );
            render_cached(
                &mut cache,
                &palette,
                true,
                &mut actual_opacity,
                &mut actual_output,
                24,
                lo,
                hi,
                palette_index,
            );
        }
        assert_eq!(actual_opacity, expected_opacity);
        assert_eq!(actual_output, expected_output);

        let entry = &mut cache[slot(lo, hi, palette_index)];
        assert_eq!(entry.pattern, u32::from(lo) | (u32::from(hi) << 8));
        entry.pixels = [0x9b; 8];
        entry.opaque = [0x7c; 8];
        actual_opacity.fill(0x5a);
        actual_output.fill(0xa5);
        unsafe {
            render_cached(
                &mut cache,
                &palette,
                true,
                &mut actual_opacity,
                &mut actual_output,
                24,
                lo,
                hi,
                palette_index,
            );
        }
        assert_eq!(&actual_output[24..32], &[0x9b; 8]);
        assert_eq!(&actual_opacity[24..32], &[0x7c; 8]);
        assert_eq!(&actual_output[..24], &[0xa5; 24]);
        assert_eq!(&actual_opacity[..24], &[0x5a; 24]);
    }

    #[test]
    fn hash_collision_with_changed_pattern_forces_miss() {
        let palette = core::array::from_fn(|index| (index as u32 + 1) * 0x0101_0101);
        let first = (0, 1);
        let collision = (0, 61);
        let palette_index = 8;
        let mut cache = [BackgroundTileCacheEntry::default(); 64];
        assert_eq!(
            slot(first.0, first.1, palette_index),
            slot(collision.0, collision.1, palette_index)
        );

        for (lo, hi) in [first, collision, first] {
            let mut expected_opacity = [0x5a; 256];
            let mut expected_output = [0xa5; 256];
            let mut actual_opacity = expected_opacity;
            let mut actual_output = expected_output;
            unsafe {
                render_reference(
                    &palette,
                    true,
                    &mut expected_opacity,
                    &mut expected_output,
                    40,
                    lo,
                    hi,
                    palette_index,
                );
                render_cached(
                    &mut cache,
                    &palette,
                    true,
                    &mut actual_opacity,
                    &mut actual_output,
                    40,
                    lo,
                    hi,
                    palette_index,
                );
            }
            assert_eq!(actual_opacity, expected_opacity);
            assert_eq!(actual_output, expected_output);
            assert_eq!(
                cache[slot(lo, hi, palette_index)].pattern,
                u32::from(lo) | (u32::from(hi) << 8)
            );
        }
    }

    #[test]
    fn palette_change_invalidates_same_pattern_entry() {
        let mut palette = core::array::from_fn(|index| (index as u32 + 1) * 0x0101_0101);
        let mut cache = [BackgroundTileCacheEntry::default(); 64];
        let (lo, hi, palette_index) = (0x5a, 0xa5, 12);
        let slot = slot(lo, hi, palette_index);
        let mut first = [0; 256];
        let mut opacity = [0; 256];
        unsafe {
            render_cached(
                &mut cache,
                &palette,
                true,
                &mut opacity,
                &mut first,
                32,
                lo,
                hi,
                palette_index,
            );
        }
        let old_key = cache[slot].palette;
        palette[14] ^= 0x0101_0101;
        let mut expected = [0; 256];
        let mut actual = [0; 256];
        let mut expected_opacity = [0; 256];
        let mut actual_opacity = [0; 256];
        unsafe {
            render_reference(
                &palette,
                true,
                &mut expected_opacity,
                &mut expected,
                32,
                lo,
                hi,
                palette_index,
            );
            render_cached(
                &mut cache,
                &palette,
                true,
                &mut actual_opacity,
                &mut actual,
                32,
                lo,
                hi,
                palette_index,
            );
        }
        assert_ne!(cache[slot].palette, old_key);
        assert_eq!(actual_opacity, expected_opacity);
        assert_eq!(actual, expected);
        assert_ne!(&actual[32..40], &first[32..40]);
    }

    #[test]
    fn palette_generation_refreshes_masked_mirrored_palette_keys() {
        let mut instance = super::nes_init();
        for (index, value) in instance.nes_ppu.palette_indexes.iter_mut().enumerate() {
            *value = 0x80 | index as u8;
        }

        unsafe { super::nes_palette_generate(&mut instance) };
        let ppu = &instance.nes_ppu;
        let colors = &ppu.background_palette;
        for group in 0..4 {
            let base = group * 4;
            assert_eq!(
                ppu.background_palette_keys[group],
                u32::from_le_bytes([
                    colors[base] as u8,
                    colors[base + 1] as u8,
                    colors[base + 2] as u8,
                    colors[base + 3] as u8,
                ])
            );
        }
        assert_eq!(colors[0], colors[4]);
        assert_eq!(colors[0], colors[8]);
        assert_eq!(colors[0], colors[12]);

        let old_key = ppu.background_palette_keys[1];
        instance.nes_ppu.palette_indexes[6] ^= 1;
        unsafe { super::nes_palette_generate(&mut instance) };
        assert_ne!(instance.nes_ppu.background_palette_keys[1], old_key);
    }

    #[test]
    fn left_clip_uses_current_backdrop_after_raw_cache_hit() {
        let mut palette = core::array::from_fn(|index| (index as u32 + 0x20) * 0x0101_0101);
        let mut cache = [BackgroundTileCacheEntry::default(); 64];
        let (lo, hi, palette_index) = (0x81, 0x42, 4);
        let mut warm_output = [0; 256];
        let mut warm_opacity = [0; 256];
        unsafe {
            render_cached(
                &mut cache,
                &palette,
                true,
                &mut warm_opacity,
                &mut warm_output,
                0,
                lo,
                hi,
                palette_index,
            );
        }
        palette[0] = 0x77_77_77_77;
        let mut expected = [0xa5; 256];
        let mut actual = expected;
        let mut expected_opacity = [0x5a; 256];
        let mut actual_opacity = expected_opacity;
        unsafe {
            render_reference(
                &palette,
                false,
                &mut expected_opacity,
                &mut expected,
                3,
                lo,
                hi,
                palette_index,
            );
            render_cached(
                &mut cache,
                &palette,
                false,
                &mut actual_opacity,
                &mut actual,
                3,
                lo,
                hi,
                palette_index,
            );
        }
        assert_eq!(actual_opacity, expected_opacity);
        assert_eq!(actual, expected);
        assert_eq!(&actual[3..8], &[0x77; 5]);
        assert_eq!(&actual_opacity[3..8], &[0; 5]);
        assert_eq!(&actual[..3], &[0xa5; 3]);
    }
}

#[cfg(test)]
mod initialization_tests {
    use super::{MapperBatteryStorage, PpuNameBank, PpuPatternBank, PrgBank, nes_init};

    #[test]
    fn context_starts_with_explicit_empty_hooks_and_bank_maps() {
        let core = nes_init();
        assert!(core.bus.host.is_none());
        assert_eq!(core.bus.prg_base, 0);
        assert_eq!(core.bus.chr_base, 0);
        assert!(core.output.line.is_none());
        assert!(core.output.line_job.is_none());
        assert!(core.output.audio.is_none());
        assert!(core.output.frame.is_none());
        assert!(core.nes_mapper.mapper_init.is_none());
        assert!(core.nes_mapper.mapper_deinit.is_none());
        assert!(core.nes_mapper.mapper_write.is_none());
        assert!(core.nes_mapper.mapper_sram.is_none());
        assert!(core.nes_mapper.mapper_read_sram.is_none());
        assert!(core.nes_mapper.mapper_apu.is_none());
        assert!(core.nes_mapper.mapper_read_apu.is_none());
        assert!(core.nes_mapper.mapper_io_write.is_none());
        assert!(core.nes_mapper.mapper_cpu_clock.is_none());
        assert!(core.nes_mapper.mapper_vsync.is_none());
        assert!(core.nes_mapper.mapper_hsync.is_none());
        assert!(core.nes_mapper.mapper_ppu.is_none());
        assert!(core.nes_mapper.mapper_render_screen.is_none());
        assert!(core.nes_mapper.mapper_state_reapply.is_none());
        assert!(matches!(
            core.nes_mapper.mapper_battery_storage,
            MapperBatteryStorage::None
        ));
        assert!(
            core.nes_cpu
                .prg_banks
                .iter()
                .all(|bank| matches!(bank, PrgBank::Unmapped))
        );
        assert!(
            core.nes_ppu
                .banks
                .pattern
                .iter()
                .all(|bank| matches!(bank, PpuPatternBank::Storage))
        );
        assert!(
            core.nes_ppu
                .banks
                .nametable
                .iter()
                .all(|bank| matches!(bank, PpuNameBank::Vram(0)))
        );
        assert_eq!(core.timing.frame_rate, 60);
        #[cfg(not(target_os = "none"))]
        assert!(core.rom_image.is_none());
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_render_background_line")
)]
#[inline(always)]
unsafe fn nes_render_background_line(nes: &mut nes, scanline: u16, draw_data: &mut [u8; 256]) {
    unsafe {
        nes_background_line::<false>(nes, scanline, draw_data);
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_background_line")
)]
unsafe fn nes_background_line<const CAPTURE: bool>(
    nes: &mut nes,
    mut scanline: u16,
    draw_data: &mut [u8; 256],
) {
    unsafe {
        let mut captured = 0_usize;
        if CAPTURE {
            nes.line_job.fine_x = nes.nes_ppu.scroll_latch.fine_x();
        }
        let mut p: u8 = 0_u8;
        let mut m = 7 - nes.nes_ppu.scroll_latch.fine_x();
        let dx = nes.nes_ppu.v.coarse_x();
        let dy = nes.nes_ppu.v.fine_y();
        let tile_y = nes.nes_ppu.v.coarse_y();
        let mut nametable_id = nes.nes_ppu.v.nametable();
        let bg_base = if nes.nes_ppu.control.background_pattern_high() {
            4_u8
        } else {
            0_u8
        };
        let tile_y_offset = usize::from(tile_y) * 32;
        let attr_y_offset = 960 + usize::from(tile_y >> 2) * 8;
        let attr_y_shift = (tile_y & 2) << 1;
        #[cfg(feature = "mapper-all")]
        let exram_enabled = nes.nes_mapper.mapper5.exram_mode == 1;
        #[cfg(not(feature = "mapper-all"))]
        let exram_enabled = false;
        let ex_4k_banks = if exram_enabled && nes.nes_rom.chr_rom_size != 0 {
            nes.nes_rom.chr_rom_size.wrapping_mul(2)
        } else {
            0_u16
        };
        let mut tile_x: u8 = dx;
        while tile_x < 32 {
            let name_offset = usize::from(tile_x) + tile_y_offset;
            let pattern_id =
                crate::nes_ppu::name_bank_read(nes, usize::from(nametable_id), name_offset);
            let mut pattern_row = None;
            let mut high_bit: u8 = 0;
            if ex_4k_banks != 0 {
                let ex_offset = usize::from(tile_y) * 32 + usize::from(tile_x);
                #[cfg(feature = "mapper-all")]
                let ex_byte = nes.nes_mapper.mapper5.exram[ex_offset];
                #[cfg(not(feature = "mapper-all"))]
                let ex_byte = 0;
                let ex_bank = (u16::from(ex_byte & 0x3f)
                    | (u16::from(nes.nes_mapper.mapper_chr_hi) << 6))
                    % ex_4k_banks;
                pattern_row = nes_extended_bg_row(nes, ex_bank, pattern_id, dy);
                high_bit = ((ex_byte >> 6) & 0x3) << 2;
            } else {
                let pattern_address = u16::from(bg_base)
                    .wrapping_mul(0x400)
                    .wrapping_add(u16::from(pattern_id).wrapping_mul(16))
                    .wrapping_add(u16::from(dy));
                let slot = bg_base.wrapping_add(pattern_id >> 6);
                let bank = nes_pattern_bank(nes, usize::from(slot));
                if bank == PpuPatternBank::Delegated {
                    pattern_row = nes_capture_host_chr_row(nes, slot, pattern_id, dy);
                } else {
                    pattern_row = nes_storage_chr_row(nes, usize::from(slot), pattern_id, dy);
                }
                let attribute = crate::nes_ppu::name_bank_read(
                    nes,
                    usize::from(nametable_id),
                    attr_y_offset + usize::from(tile_x >> 2),
                );
                nes_mapper_ppu_tile_fetch(nes, pattern_id, pattern_address.wrapping_add(8));
                if nes.nes_mapper.mapper_ppu.is_some() {}
                high_bit = ((attribute >> (attr_y_shift | (tile_x & 2))) & 3) << 2;
            }
            let (bit0, bit1) = pattern_row.unwrap_or((0, 0));
            if CAPTURE {
                // Coarse X is 0..31: both nametable loops fetch exactly 33 rows.
                nes.line_job.background[captured] = TileRow {
                    lo: bit0,
                    hi: bit1,
                    palette: high_bit,
                };
                captured += 1;
            } else if m == 7 {
                let ppu = &mut nes.nes_ppu;
                let background_palette = &ppu.background_palette;
                let show_background_left = ppu.mask.show_background_left();
                // SAFETY: full tiles end before the final partial tile (p <= 248).
                // Attribute decoding limits high_bit to 0, 4, 8 or 12.
                nes_draw_background_tile_cached(
                    &mut ppu.background_tiles,
                    background_palette,
                    show_background_left,
                    &mut ppu.bg_opaque,
                    draw_data,
                    p,
                    bit0,
                    bit1,
                    high_bit,
                    ppu.background_palette_keys[usize::from(high_bit >> 2) & 3],
                );
                p = p.wrapping_add(8);
            } else {
                loop {
                    let low_bit = ((bit0 >> m) & 1) | (((bit1 >> m) & 1) << 1);
                    let ppu = &mut nes.nes_ppu;
                    let background_palette = &ppu.background_palette;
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
        let mut tile_x_0: u8 = 0_u8;
        while tile_x_0 <= dx {
            let name_offset_0 = usize::from(tile_x_0) + tile_y_offset;
            let pattern_id_0 =
                crate::nes_ppu::name_bank_read(nes, usize::from(nametable_id), name_offset_0);
            let mut pattern_row_0 = None;
            let mut high_bit_0: u8 = 0;
            if ex_4k_banks != 0 {
                let ex_offset_0 = usize::from(tile_y) * 32 + usize::from(tile_x_0);
                #[cfg(feature = "mapper-all")]
                let ex_byte_0 = nes.nes_mapper.mapper5.exram[ex_offset_0];
                #[cfg(not(feature = "mapper-all"))]
                let ex_byte_0 = 0;
                let ex_bank_0 = (u16::from(ex_byte_0 & 0x3f)
                    | (u16::from(nes.nes_mapper.mapper_chr_hi) << 6))
                    % ex_4k_banks;
                pattern_row_0 = nes_extended_bg_row(nes, ex_bank_0, pattern_id_0, dy);
                high_bit_0 = ((ex_byte_0 >> 6) & 0x3) << 2;
            } else {
                let pattern_address_0 = u16::from(bg_base)
                    .wrapping_mul(0x400)
                    .wrapping_add(u16::from(pattern_id_0).wrapping_mul(16))
                    .wrapping_add(u16::from(dy));
                let slot_0 = bg_base.wrapping_add(pattern_id_0 >> 6);
                let bank_0 = nes_pattern_bank(nes, usize::from(slot_0));
                if bank_0 == PpuPatternBank::Delegated {
                    pattern_row_0 = nes_capture_host_chr_row(nes, slot_0, pattern_id_0, dy);
                } else {
                    pattern_row_0 = nes_storage_chr_row(nes, usize::from(slot_0), pattern_id_0, dy);
                }
                let attribute_0 = crate::nes_ppu::name_bank_read(
                    nes,
                    usize::from(nametable_id),
                    attr_y_offset + usize::from(tile_x_0 >> 2),
                );
                nes_mapper_ppu_tile_fetch(nes, pattern_id_0, pattern_address_0.wrapping_add(8));
                if nes.nes_mapper.mapper_ppu.is_some() {}
                high_bit_0 = ((attribute_0 >> (attr_y_shift | (tile_x_0 & 2))) & 3) << 2;
            }
            let (bit0_0, bit1_0) = pattern_row_0.unwrap_or((0, 0));
            if CAPTURE {
                nes.line_job.background[captured] = TileRow {
                    lo: bit0_0,
                    hi: bit1_0,
                    palette: high_bit_0,
                };
                captured += 1;
            }
            let mut skew: u8 = 0_u8;
            if tile_x_0 == dx {
                if nes.nes_ppu.scroll_latch.fine_x() == 0 {
                    break;
                }
                skew = 8 - nes.nes_ppu.scroll_latch.fine_x();
            }
            if CAPTURE {
                // Pixel generation is deferred; keep the fetch and latch sequence.
            } else if m == 7 && skew == 0 {
                let ppu = &mut nes.nes_ppu;
                let background_palette = &ppu.background_palette;
                let show_background_left = ppu.mask.show_background_left();
                // SAFETY: skew == 0 selects a complete tile before the final
                // partial tile; p <= 248 and high_bit_0 is a two-bit palette << 2.
                nes_draw_background_tile_cached(
                    &mut ppu.background_tiles,
                    background_palette,
                    show_background_left,
                    &mut ppu.bg_opaque,
                    draw_data,
                    p,
                    bit0_0,
                    bit1_0,
                    high_bit_0,
                    ppu.background_palette_keys[usize::from(high_bit_0 >> 2) & 3],
                );
                p = p.wrapping_add(8);
            } else {
                loop {
                    let low_bit_0 = ((bit0_0 >> m) & 1) | (((bit1_0 >> m) & 1) << 1);
                    let ppu = &mut nes.nes_ppu;
                    let background_palette = &ppu.background_palette;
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
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.nes_prepare_sprite_line")
)]
unsafe fn nes_prepare_sprite_line(
    nes: &mut nes,
    mut scanline: u16,
    sprite_line: &mut sprite_line_t,
) {
    unsafe {
        let sprite_size = if nes.nes_ppu.control.large_sprites() {
            16_u8
        } else {
            8_u8
        };
        sprite_line.sprite_numbers = 0;
        let mut i: u8 = 0_u8;
        while i < 64 {
            let sprite_info = nes.nes_ppu.oam.sprite(i);
            if sprite_info.y < 0xef {
                let sprite_y = sprite_info.y + 1;
                let sprite_top = u16::from(sprite_y);
                let sprite_bottom = sprite_top + u16::from(sprite_size);
                if scanline >= sprite_top && scanline < sprite_bottom {
                    if sprite_line.sprite_numbers == 8 {
                        nes.nes_ppu
                            .status
                            .set(crate::registers::PpuStatus::SPRITE_OVERFLOW, true);
                        break;
                    } else {
                        let large_sprites = nes.nes_ppu.control.large_sprites();
                        let spr_base = if large_sprites {
                            if sprite_info.tile.pattern_8x16() {
                                4_u8
                            } else {
                                0_u8
                            }
                        } else if nes.nes_ppu.control.sprite_pattern_high() {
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
                        let sprite_bank = nes_pattern_bank(nes, usize::from(sprite_slot));
                        let (sprite_bit0, sprite_bit1) = if sprite_bank == PpuPatternBank::Delegated
                        {
                            nes_capture_host_chr_row(nes, sprite_slot, spr_pattern, dy)
                                .unwrap_or((0, 0))
                        } else {
                            nes_storage_chr_row(nes, usize::from(sprite_slot), spr_pattern, dy)
                                .unwrap_or((0, 0))
                        };
                        let index = usize::from(sprite_line.sprite_numbers);
                        let entry = &mut sprite_line.sprite[index];
                        entry.sprite_id = i;
                        entry.sprite_info = sprite_info;
                        entry.bit0 = sprite_bit0;
                        entry.bit1 = sprite_bit1;
                        sprite_line.sprite_numbers = sprite_line.sprite_numbers.wrapping_add(1);
                        nes_mapper_ppu_tile_fetch(
                            nes,
                            spr_pattern,
                            pattern_address.wrapping_add(8),
                        );
                    }
                }
            }
            i = i.wrapping_add(1);
        }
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
    draw_data: &mut [u8; 256],
) {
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
unsafe fn begin_frame(nes: &mut nes) {
    unsafe {
        nes_palette_generate(nes);
        nes_apu_frame(nes);
        nes.nes_ppu
            .status
            .set(crate::registers::PpuStatus::SPRITE_ZERO_HIT, false);
        nes.nes_ppu
            .status
            .set(crate::registers::PpuStatus::SPRITE_OVERFLOW, false);
        nes.scanline = 0_u16;
    }
}

/// Generate pixels from copied input only. Safe to run on a second core;
/// no emulated state, mapper callback or cartridge access occurs here.
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.render_line_job")
)]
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
                // SAFETY: complete output window and two-bit palette group.
                unsafe {
                    nes_draw_background_tile(
                        background_palette,
                        mask.show_background_left(),
                        &mut opaque,
                        out,
                        x as u8,
                        tile.lo,
                        tile.hi,
                        tile.palette & 12,
                    );
                }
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
            mask.show_sprites_left(),
            mask.show_background_left(),
            mask.show_background(),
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
mod line_job_tests {
    use super::{
        LineJob, TileRow, line_job_zero_hit, nes_draw_background_pixel, nes_render_sprite_line,
        render_line_job, sprite_line_entry_t, sprite_line_t,
    };
    use crate::registers::{PpuMask, PpuStatus, Sprite, SpriteAttributes, SpriteTile};

    fn entry(sprite_id: u8, x: u8, attributes: u8, bit0: u8, bit1: u8) -> sprite_line_entry_t {
        sprite_line_entry_t {
            sprite_id,
            sprite_info: Sprite {
                y: 0,
                tile: SpriteTile::from_bits(0),
                attributes: SpriteAttributes::from_bits(attributes),
                x,
            },
            bit0,
            bit1,
        }
    }

    fn job(fine_x: u8, mask: u8) -> LineJob {
        let blank = entry(1, 0, 0, 0, 0);
        let mut sprites = sprite_line_t {
            sprite_numbers: 4,
            sprite: [blank; 8],
        };
        sprites.sprite[0] = entry(0, 7, 0x40, 0xa5, 0x5a);
        sprites.sprite[1] = entry(1, 7, 0x20, 0xf0, 0x0f);
        sprites.sprite[2] = entry(2, 250, 0, 0x81, 0x42);
        sprites.sprite[3] = entry(3, 255, 0x40, 0xff, 0xff);
        LineJob {
            background: core::array::from_fn(|index| TileRow {
                lo: (index as u8).wrapping_mul(31).wrapping_add(0x5a),
                hi: (index as u8).wrapping_mul(53).wrapping_add(0xa5),
                palette: ((index as u8) & 3) << 2,
            }),
            fine_x,
            mask,
            palette_indexes: core::array::from_fn(|index| {
                ((index as u8).wrapping_mul(7).wrapping_add(0x2d)) & 63
            }),
            sprites,
        }
    }

    fn palettes(job: &LineJob) -> ([u32; 16], [u32; 16]) {
        let mut all = [0_u32; 32];
        for (color, &index) in all.iter_mut().zip(job.palette_indexes.iter()) {
            *color = u32::from(index & 63) * 0x0101_0101;
        }
        for group in 1..8 {
            all[group * 4] = all[0];
        }
        let background = core::array::from_fn(|index| all[index]);
        let sprites = core::array::from_fn(|index| all[index + 16]);
        (background, sprites)
    }

    fn indexed_reference(job: &LineJob) -> ([u8; 256], [u8; 256], PpuStatus) {
        let mask = PpuMask::from_bits(job.mask);
        let (background, sprites) = palettes(job);
        let mut opaque = [0_u8; 256];
        let mut output = [0xacu8; 256];
        if mask.show_background() {
            for x in 0..256 {
                let source = x + usize::from(job.fine_x & 7);
                let tile = job.background[source >> 3];
                let bit = 7 - (source & 7);
                let value = ((tile.lo >> bit) & 1) | (((tile.hi >> bit) & 1) << 1);
                nes_draw_background_pixel(
                    &background,
                    mask.show_background_left(),
                    &mut opaque,
                    &mut output,
                    x as u8,
                    (tile.palette & 12) | value,
                );
            }
        } else {
            output.fill(background[0] as u8);
        }
        let mut status = PpuStatus::default();
        if mask.show_sprites() {
            nes_render_sprite_line(
                &job.sprites,
                &sprites,
                &opaque,
                mask.show_sprites_left(),
                mask.show_background_left(),
                mask.show_background(),
                &mut status,
                &mut output,
            );
        }
        (output, opaque, status)
    }

    #[test]
    fn job_pixels_match_indexed_path_for_fine_scroll_masks_clipping_and_sprites() {
        for fine_x in 0..8 {
            for mask in [0x00, 0x08, 0x0a, 0x10, 0x14, 0x1e] {
                let job = job(fine_x, mask);
                let (expected, _, _) = indexed_reference(&job);
                let mut actual = [0xacu8; 256];
                render_line_job(&job, &mut actual);
                assert_eq!(actual, expected, "fine_x={fine_x}, mask={mask:#04x}");
            }
        }
    }

    #[test]
    fn zero_hit_matches_indexed_path_for_scroll_and_left_edge_masks() {
        for fine_x in 0..8 {
            for mask in [0x18, 0x1a, 0x1c, 0x1e] {
                let mut job = job(fine_x, mask);
                job.sprites.sprite_numbers = 1;
                job.sprites.sprite[0] = entry(0, 7, 0x40, 0xa5, 0x5a);
                let (_, _, indexed_status) = indexed_reference(&job);
                let mut job_status = PpuStatus::default();
                line_job_zero_hit(&job, &mut job_status);
                assert_eq!(
                    job_status.contains(PpuStatus::SPRITE_ZERO_HIT),
                    indexed_status.contains(PpuStatus::SPRITE_ZERO_HIT),
                    "fine_x={fine_x}, mask={mask:#04x}"
                );
            }
        }
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.step_visible_line")
)]
unsafe fn step_visible_line(nes: &mut nes, mut dot_remainder: u8) -> u8 {
    unsafe {
        // Every indexed path fills whole row. Accepted jobs need no prior pixels.
        let mut draw_target = [0_u8; 256];
        let mut scanline_ticks: u16 = nes.timing.line_clocks;
        let mut sprite_line: sprite_line_t = sprite_line_t {
            sprite_numbers: 0_u8,
            sprite: [sprite_line_entry_t {
                sprite_id: 0,
                sprite_info: crate::registers::Sprite::default(),
                bit0: 0,
                bit1: 0,
            }; 8],
        };
        let line_mask = nes.nes_ppu.mask.bits();
        let line_job = nes.output.line_job;
        let use_line_job =
            line_job.is_some() || nes.bus.host.is_some_and(|host| host.supports_line_jobs());
        dot_remainder = dot_remainder.wrapping_add(nes.timing.remainder_add);
        if dot_remainder >= nes.timing.remainder_mod {
            dot_remainder = dot_remainder.wrapping_sub(nes.timing.remainder_mod);
            scanline_ticks = scanline_ticks.wrapping_add(1);
        }
        if nes.nes_ppu.mask.show_sprites() {
            nes_prepare_sprite_line(nes, nes.scanline, &mut sprite_line);
        }
        if nes.nes_ppu.mask.show_background() {
            if let Some(hook) = nes.nes_mapper.mapper_render_screen {
                hook.call(nes, 1_u8);
            }
            if use_line_job {
                nes_background_line::<true>(nes, nes.scanline, &mut draw_target);
            } else {
                nes_render_background_line(nes, nes.scanline, &mut draw_target);
            }
        } else if !use_line_job {
            draw_target.fill(nes.nes_ppu.background_palette[0_usize] as u8);
            nes.nes_ppu.bg_opaque.fill(0);
        }
        if nes.nes_ppu.mask.show_sprites() {
            if let Some(hook) = nes.nes_mapper.mapper_render_screen {
                hook.call(nes, 0_u8);
            }
            if !use_line_job {
                let ppu = &mut nes.nes_ppu;
                nes_render_sprite_line(
                    &sprite_line,
                    &ppu.sprite_palette,
                    &ppu.bg_opaque,
                    ppu.mask.show_sprites_left(),
                    ppu.mask.show_background_left(),
                    ppu.mask.show_background(),
                    &mut ppu.status,
                    &mut draw_target,
                );
            }
        }
        let deferred = if use_line_job {
            nes.line_job.mask = line_mask;
            nes.line_job.palette_indexes = nes.nes_ppu.palette_indexes;
            nes.line_job.sprites = sprite_line;
            line_job_zero_hit(&nes.line_job, &mut nes.nes_ppu.status);
            let scanline = nes.scanline;
            let accepted = if let Some(host) = nes.bus.host {
                host.draw_line_job(scanline, &nes.line_job)
            } else {
                line_job.is_some_and(|callback| callback(&mut (), scanline, &nes.line_job))
            };
            if !accepted {
                render_line_job(&nes.line_job, &mut draw_target);
            }
            accepted
        } else {
            false
        };
        if !deferred {
            let scanline = nes.scanline;
            if let Some(host) = nes.bus.host {
                host.draw_line(nes, scanline, &draw_target, line_mask);
            } else if let Some(callback) = nes.output.line {
                callback(&mut (), scanline, &draw_target, line_mask);
            }
            nes.nes_draw_data = draw_target;
        }
        nes_opcode(nes, nes.timing.line_split as u16);
        if nes.nes_ppu.mask.show_background() || nes.nes_ppu.mask.show_sprites() {
            nes.nes_ppu.oam_addr = 0_u8;
            if nes.nes_ppu.v.fine_y() < 7 {
                nes.nes_ppu.v.set_fine_y(nes.nes_ppu.v.fine_y() + 1);
            } else {
                nes.nes_ppu.v.set_fine_y(0);
                let mut y = nes.nes_ppu.v.coarse_y();
                if y == 29 {
                    y = 0_u8;
                    nes.nes_ppu.v =
                        crate::registers::PpuAddress::from_bits(nes.nes_ppu.v.bits() ^ 0x800);
                } else if y == 31 {
                    y = 0_u8;
                } else {
                    y = y.wrapping_add(1);
                }
                nes.nes_ppu.v.set_coarse_y(y);
            }
            nes.nes_ppu.v = crate::registers::PpuAddress::from_bits(
                (nes.nes_ppu.v.bits() & 0xfbe0) | (nes.nes_ppu.t.bits() & 0x41f),
            );
        }
        if let Some(hook) = nes.nes_mapper.mapper_hsync {
            hook.call(nes);
        }
        nes_opcode(
            nes,
            scanline_ticks.wrapping_sub(u16::from(nes.timing.line_split)),
        );
        if nes.scanline % u16::from(nes.timing.apu_frame_divisor)
            == u16::from(nes.timing.apu_frame_divisor.wrapping_sub(1))
        {
            nes_apu_frame(nes);
        }
        nes.scanline = nes.scanline.wrapping_add(1);
        dot_remainder
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.finish_frame")
)]
unsafe fn finish_frame(nes: &mut nes, mut dot_remainder: u8) -> u8 {
    unsafe {
        let mut scanline_ticks_0: u16 = nes.timing.line_clocks;
        dot_remainder = dot_remainder.wrapping_add(nes.timing.remainder_add);
        if dot_remainder >= nes.timing.remainder_mod {
            dot_remainder = dot_remainder.wrapping_sub(nes.timing.remainder_mod);
            scanline_ticks_0 = scanline_ticks_0.wrapping_add(1);
        }
        nes_opcode(nes, scanline_ticks_0);
        nes.nes_ppu
            .status
            .set(crate::registers::PpuStatus::VBLANK, true);
        if let Some(hook) = nes.nes_mapper.mapper_vsync {
            hook.call(nes);
        }
        if nes.nes_ppu.control.nmi_enabled() {
            nes.nes_cpu.irq_nmi = 1_u8;
        }
        let mut i: u8 = 0_u8;
        while i < nes.timing.vblank_lines {
            let mut scanline_ticks_1: u16 = nes.timing.line_clocks;
            dot_remainder = dot_remainder.wrapping_add(nes.timing.remainder_add);
            if dot_remainder >= nes.timing.remainder_mod {
                dot_remainder = dot_remainder.wrapping_sub(nes.timing.remainder_mod);
                scanline_ticks_1 = scanline_ticks_1.wrapping_add(1);
            }
            nes_opcode(nes, scanline_ticks_1);
            i = i.wrapping_add(1);
        }
        nes.nes_ppu.status = crate::registers::PpuStatus::from_bits(0_u8);
        let mut scanline_ticks_2: u16 = nes.timing.line_clocks;
        dot_remainder = dot_remainder.wrapping_add(nes.timing.remainder_add);
        if dot_remainder >= nes.timing.remainder_mod {
            dot_remainder = dot_remainder.wrapping_sub(nes.timing.remainder_mod);
            scanline_ticks_2 = scanline_ticks_2.wrapping_add(1);
        }
        if nes.nes_rom.mapper_number == 4 {
            // MMC3 approximation includes pre-render A12 rise at scanline split.
            nes_opcode(nes, nes.timing.line_split as u16);
            if let Some(hook) = nes.nes_mapper.mapper_hsync {
                hook.call(nes);
            }
            nes_opcode(
                nes,
                scanline_ticks_2.wrapping_sub(u16::from(nes.timing.line_split)),
            );
        } else {
            nes_opcode(nes, scanline_ticks_2);
        }
        if nes.nes_ppu.mask.show_background() || nes.nes_ppu.mask.show_sprites() {
            nes.nes_ppu.v = crate::registers::PpuAddress::from_bits(nes.nes_ppu.t.bits());
        }
        if let Some(callback) = nes.output.frame {
            callback(&mut (), nes);
        }
        dot_remainder
    }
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
    fn lower_behind_background_sprite_masks_higher_sprite() {
        let blank = sprite_entry(2, 0, 0, 0, 0);
        let mut line = sprite_line_t {
            sprite_numbers: 2,
            sprite: [blank; 8],
        };
        // Slot 0 is the lower-numbered sprite, behind the background. Slot 1
        // is a front sprite on the same pixels, as SMB3 stacks a mask over an
        // item rising out of a block.
        line.sprite[0] = sprite_entry(1, 10, 0x20, 0x80, 0);
        line.sprite[1] = sprite_entry(2, 10, 0x00, 0xc0, 0);
        let palette = core::array::from_fn(|index| (0x20 + index as u32) * 0x0101_0101);
        let mut bg_opaque = [0; 256];
        bg_opaque[10] = 1;
        let mut output = [u8::MAX; 256];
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

        // Mask wins x=10 and loses to opaque background: background shows.
        assert_eq!(output[10], u8::MAX);
        // At x=11 only the front sprite has a pixel, so it draws.
        assert_eq!(output[11], palette[1] as u8);

        // Over transparent background the mask sprite itself draws.
        bg_opaque[10] = 0;
        output.fill(u8::MAX);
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
        assert_eq!(output[10], palette[1] as u8);
    }

    #[test]
    fn sprite_pixel_order_and_behind_background_are_preserved() {
        let blank = sprite_entry(1, 0, 0, 0, 0);
        let mut line = sprite_line_t {
            sprite_numbers: 1,
            sprite: [blank; 8],
        };
        line.sprite[0] = sprite_entry(0, 10, 0x20, 0x80, 0);
        let palette = core::array::from_fn(|index| (0x20 + index as u32) * 0x0101_0101);
        let mut bg_opaque = [0; 256];
        bg_opaque[10] = 1;
        let mut output = [u8::MAX; 256];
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

        assert_eq!(output[10], u8::MAX);
        assert!(status.contains(PpuStatus::SPRITE_ZERO_HIT));

        line.sprite[0] = sprite_entry(1, 10, 0x40, 0x80, 0);
        bg_opaque[10] = 0;
        output.fill(u8::MAX);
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

        assert_eq!(output[10], u8::MAX);
        assert_eq!(output[17], palette[1] as u8);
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
pub(crate) unsafe fn step_scanline(nes: &mut nes, stepper: &mut FrameStepper) -> bool {
    unsafe {
        if !stepper.in_frame {
            begin_frame(nes);
            stepper.in_frame = true;
        }
        stepper.dot_remainder = step_visible_line(nes, stepper.dot_remainder);
        if nes.scanline as i32 == NES_HEIGHT {
            stepper.dot_remainder = finish_frame(nes, stepper.dot_remainder);
            stepper.in_frame = false;
            true
        } else {
            false
        }
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes.run_frame")
)]
pub(crate) unsafe fn run_frame(nes: &mut nes, dot_remainder: u8) -> u8 {
    unsafe {
        let mut stepper = FrameStepper::new(dot_remainder);
        while !step_scanline(nes, &mut stepper) {}
        stepper.dot_remainder
    }
}

#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.nes.nes_run"))]
#[cfg(not(target_os = "none"))]
pub unsafe fn nes_run(nes: &mut nes) {
    unsafe {
        nes_cpu_reset(nes);
        let mut dot_remainder: u8 = 0_u8;
        while nes.nes_quit == 0 {
            dot_remainder = run_frame(nes, dot_remainder);
        }
    }
}
