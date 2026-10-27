/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::{nes_apu_irq_pending, nes_read_apu_register, nes_write_apu_register};

use crate::nes_default::nes_memcpy;

#[cfg(any(feature = "mapper-all", feature = "mapper1"))]
use crate::nes_mapper::nes_mapper1::nes_mapper1_wram_enabled;

use crate::nes_ppu::{nes_read_ppu_register, nes_write_ppu_register};

use crate::registers::CpuStatus;

pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_VERCTOR_NMI: i32 = 0xfffa_i32;
pub const NES_VERCTOR_RESET: i32 = 0xfffc_i32;
pub const NES_VERCTOR_IRQBRK: i32 = 0xfffe_i32;
pub const NES_PPU_OAM_SIZE: i32 = 0x100_i32;
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_joypad")
)]
unsafe fn nes_read_joypad(mut nes: *mut nes, mut address: u16) -> u8 {
    (*nes).nes_cpu.joypad.read(address)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_write_joypad")
)]
unsafe fn nes_write_joypad(mut nes: *mut nes, mut data: u8) {
    (*nes).nes_cpu.joypad.write(data);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_mapper_cpu_tick")
)]
unsafe fn nes_mapper_cpu_tick(mut nes: *mut nes, mut cycles: u16) {
    if cycles as i32 != 0 && (*nes).nes_mapper.mapper_cpu_clock.is_some() {
        (*nes)
            .nes_mapper
            .mapper_cpu_clock
            .expect("non-null function pointer")(nes, cycles);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_cpu")
)]
unsafe fn nes_read_cpu(mut nes: *mut nes, mut address: u16) -> u8 {
    nes_read_cpu_inner(nes, address)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_cpu_inner")
)]
unsafe fn nes_read_cpu_inner(mut nes: *mut nes, mut address: u16) -> u8 {
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read(address) {
        return value;
    }
    if address >= 0x8000 {
        #[cfg(feature = "mapper-all")]
        if let Some(read) = (*nes).nes_mapper.mapper_read_prg {
            return read(nes, address);
        }
        if (*nes).nes_cpu.fetch_base == address & 0xfff0 {
            return (*nes).nes_cpu.fetch_bytes[usize::from(address & 15)];
        }
        // PC advances before instruction/operand reads. Only code fetches
        // refill this line; unrelated ROM data cannot evict hot loop bytes.
        if (*nes).bus.prg_prefetch.is_some() && address.wrapping_add(1) == (*nes).nes_cpu.PC {
            return nes_read_prg_prefetch_miss(nes, address);
        }
        let bank = usize::from((address >> 13) & 3);
        if let Some(table) = (*nes).bus.table {
            let offset = (*nes).prg_offsets[bank] + u32::from(address & 0x1fff);
            return (table.prg_read)((*nes).bus.data, offset);
        }
        return *(*nes).nes_cpu.prg_banks[bank].add(usize::from(address & 0x1fff));
    }
    if address < 0x2000 {
        return (*nes).nes_cpu.cpu_ram[usize::from(address & 0x7ff)];
    }
    match address as i32 & 0xe000_i32 {
        8192 => return nes_read_ppu_register(nes, address),
        16384 => {
            if address as i32 == 0x4016_i32 || address as i32 == 0x4017_i32 {
                return nes_read_joypad(nes, address);
            } else if (address as i32) < 0x4016_i32 {
                return nes_read_apu_register(nes, address);
            } else if address as i32 >= 0x4020_i32 && (*nes).nes_mapper.mapper_read_apu.is_some() {
                return (*nes)
                    .nes_mapper
                    .mapper_read_apu
                    .expect("non-null function pointer")(nes, address);
            }
            return 0_u8;
        }
        24576 => {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            if (*nes).nes_rom.mapper_number == 1 && nes_mapper1_wram_enabled(nes) == 0 {
                return 0;
            }
            if (*nes).nes_mapper.mapper_read_sram.is_some() {
                return (*nes)
                    .nes_mapper
                    .mapper_read_sram
                    .expect("non-null function pointer")(nes, address);
            }
            if let Some(table) = (*nes).bus.table {
                return (table.ram_read)((*nes).bus.data, address & 0x1fff);
            }
            if !(*nes).nes_rom.sram.is_null() {
                return *(*nes)
                    .nes_rom
                    .sram
                    .offset((address as i32 & 0x1fff_i32) as isize);
            }
            return 0_u8;
        }
        _ => (address as i32 >> 8_i32) as u8,
    }
}
// Keep callback/refill register saves off the per-byte hit path.
#[inline(never)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_prg_prefetch_miss")
)]
unsafe fn nes_read_prg_prefetch_miss(nes: *mut nes, address: u16) -> u8 {
    let bank = usize::from((address >> 13) & 3);
    if let Some(table) = (*nes).bus.table {
        let base = address & 0xfff0;
        let offset = (*nes).prg_offsets[bank] + u32::from(base & 0x1fff);
        if let Some(prefetch) = (*nes).bus.prg_prefetch {
            // A provider may touch output before failing. Never leave the old
            // line's tag attached to bytes from an unsuccessful replacement.
            (*nes).nes_cpu.fetch_base = 0;
            if prefetch((*nes).bus.data, offset, &mut (*nes).nes_cpu.fetch_bytes) {
                (*nes).nes_cpu.fetch_base = base;
                return (*nes).nes_cpu.fetch_bytes[usize::from(address & 15)];
            }
        }
        // Failed prefetch performs no backing read. Preserve the original
        // single-byte read and its SD failure/retry behavior.
        return (table.prg_read)((*nes).bus.data, offset + u32::from(address & 15));
    }
    *(*nes).nes_cpu.prg_banks[bank].add(usize::from(address & 0x1fff))
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_dma_read")
)]
pub(crate) unsafe fn nes_cpu_dma_read(mut nes: *mut nes, mut address: u16) -> u8 {
    nes_read_cpu_inner(nes, address)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_readw_cpu")
)]
unsafe fn nes_readw_cpu(mut nes: *mut nes, mut address: u16) -> u16 {
    (nes_read_cpu(nes, address) as i32
        | (nes_read_cpu(nes, (address as i32 + 1_i32) as u16) as u16 as i32) << 8_i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_get_dma_address")
)]
unsafe fn nes_get_dma_address(mut nes: *mut nes, mut data: u8) -> *mut u8 {
    // Caller sends bus-backed pages through per-byte reads before this memcpy path.
    match data as i32 >> 5_i32 {
        0 => {
            return (&raw mut (*nes).nes_cpu.cpu_ram as *mut u8)
                .offset((((data as i32 & 0x7_i32) as u16 as i32) << 8_i32) as isize);
        }
        4..=7 => {
            return (*nes).nes_cpu.prg_banks[(data as i32 >> 4_i32 & 0x3_i32) as usize]
                .offset((((data as i32 & 0xf_i32) as u16 as i32) << 8_i32) as isize);
        }
        _ => ::core::ptr::null_mut::<u8>(),
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dma_needs_bus_read")
)]
unsafe fn nes_dma_needs_bus_read(mut nes: *const nes, mut data: u8) -> i32 {
    let page = data as i32 >> 5_i32;
    #[cfg(feature = "mapper-all")]
    if page >= 4 && (*nes).nes_mapper.mapper_read_prg.is_some() {
        return 1;
    }
    (page >= 3 && (*nes).bus.table.is_some()) as i32
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_write_cpu")
)]
unsafe fn nes_write_cpu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    (*nes).nes_cpu.write_burst = (*nes).nes_cpu.write_burst.wrapping_add(1);
    #[cfg(test)]
    if crate::cpu_test_bus::write(address, data) {
        return;
    }
    match address as i32 & 0xe000_i32 {
        0 => {
            (*nes).nes_cpu.cpu_ram[(address as i32 & 0x7ff_i32) as usize] = data;
            return;
        }
        8192 => {
            nes_write_ppu_register(nes, address, data);
            return;
        }
        16384 => {
            if (address as u32) < 0x4018_u32 && (*nes).nes_mapper.mapper_io_write.is_some() {
                (*nes)
                    .nes_mapper
                    .mapper_io_write
                    .expect("non-null function pointer")(nes, address, data);
            }
            if address as i32 == 0x4016_i32 {
                nes_write_joypad(nes, data);
            } else if address as i32 == 0x4014_i32 {
                let dma_odd_cycle: u8 = ((*nes).nes_cpu.cycles as u32 & 1_u32) as u8;
                let mut src: *const u8 = if nes_dma_needs_bus_read(nes, data) != 0 {
                    ::core::ptr::null_mut::<u8>()
                } else {
                    nes_get_dma_address(nes, data)
                };
                if !src.is_null() {
                    if (*nes).nes_ppu.oam_addr != 0 {
                        let mut dst: *mut u8 = (*nes).nes_ppu.oam.bytes_mut().as_mut_ptr();
                        let offset: u16 = (*nes).nes_ppu.oam_addr as u16;
                        nes_memcpy(
                            dst.offset(offset as i32 as isize) as *mut (),
                            src as *const (),
                            (NES_PPU_OAM_SIZE - offset as i32) as usize,
                        );
                        nes_memcpy(
                            dst as *mut (),
                            src.offset((NES_PPU_OAM_SIZE - offset as i32) as isize) as *const (),
                            offset as usize,
                        );
                    } else {
                        nes_memcpy(
                            (*nes).nes_ppu.oam.bytes_mut().as_mut_ptr() as *mut (),
                            src as *const (),
                            NES_PPU_OAM_SIZE as usize,
                        );
                    }
                } else {
                    let base: u16 = ((data as u16 as i32) << 8_i32) as u16;
                    let mut i: u16 = 0_u16;
                    while (i as i32) < NES_PPU_OAM_SIZE as u16 as i32 {
                        (*nes).nes_ppu.oam.write(
                            ((*nes).nes_ppu.oam_addr as i32 + i as i32) as u8,
                            nes_read_cpu(nes, (base as i32 + i as i32) as u16),
                        );
                        i = i.wrapping_add(1);
                    }
                }
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 513_i32) as u16;
                (*nes).nes_cpu.cycles =
                    ((*nes).nes_cpu.cycles as i32 + dma_odd_cycle as i32) as u16;
            } else if (address as i32) < 0x4016_i32 || address as i32 == 0x4017_i32 {
                nes_write_apu_register(nes, address, data);
            } else if address as i32 >= 0x4020_i32 && (*nes).nes_mapper.mapper_apu.is_some() {
                (*nes)
                    .nes_mapper
                    .mapper_apu
                    .expect("non-null function pointer")(nes, address, data);
            }
            return;
        }
        24576 => {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            if (*nes).nes_rom.mapper_number == 1 && nes_mapper1_wram_enabled(nes) == 0 {
                return;
            }
            if (*nes).nes_mapper.mapper_sram.is_some() {
                (*nes)
                    .nes_mapper
                    .mapper_sram
                    .expect("non-null function pointer")(nes, address, data);
            }
            if let Some(table) = (*nes).bus.table {
                (table.ram_write)((*nes).bus.data, address & 0x1fff, data);
                (*nes).nes_rom.sram_dirty = 1_u8;
                return;
            }
            if !(*nes).nes_rom.sram.is_null() {
                *(*nes)
                    .nes_rom
                    .sram
                    .offset((address as i32 & 0x1fff_i32) as isize) = data;
                (*nes).nes_rom.sram_dirty = 1_u8;
            }
            return;
        }
        32768 | 40960 | 49152 | 57344 => {
            (*nes)
                .nes_mapper
                .mapper_write
                .expect("non-null function pointer")(nes, address, data);
        }
        _ => return,
    }
}
pub const NES_FLAG_C: i32 = CpuStatus::CARRY as i32;
pub const NES_FLAG_Z: i32 = CpuStatus::ZERO as i32;
pub const NES_FLAG_I: i32 = CpuStatus::INTERRUPT_DISABLE as i32;
pub const NES_FLAG_D: i32 = CpuStatus::DECIMAL as i32;
pub const NES_FLAG_B: i32 = CpuStatus::BREAK as i32;
pub const NES_FLAG_U: i32 = CpuStatus::UNUSED as i32;
pub const NES_FLAG_V: i32 = CpuStatus::OVERFLOW as i32;
pub const NES_FLAG_N: i32 = CpuStatus::NEGATIVE as i32;
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dummy_read")
)]
unsafe fn nes_dummy_read(mut nes: *mut nes) {
    nes_read_cpu(nes, (*nes).nes_cpu.PC);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_imm")
)]
unsafe fn nes_imm(mut nes: *mut nes) -> u16 {
    let fresh11 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    fresh11
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rel")
)]
unsafe fn nes_rel(mut nes: *mut nes) -> u16 {
    let fresh10 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    let data: i8 = nes_read_cpu(nes, fresh10) as i8;
    ((*nes).nes_cpu.PC as i32 + data as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abs")
)]
unsafe fn nes_abs(mut nes: *mut nes) -> u16 {
    let fresh7 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    let low_byte: u8 = nes_read_cpu(nes, fresh7);
    let fresh8 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    let high_byte: u16 = ((nes_read_cpu(nes, fresh8) as i32) << 8_i32) as u16;
    (high_byte as i32 | low_byte as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abx")
)]
unsafe fn nes_abx(mut nes: *mut nes) -> u16 {
    let base_address: u16 = nes_abs(nes);
    let address: u16 = (base_address as i32 + (*nes).nes_cpu.X as i32) as u16;
    if address as i32 >> 8_i32 != base_address as i32 >> 8_i32 {
        (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    }
    address
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abx2")
)]
unsafe fn nes_abx2(mut nes: *mut nes) -> u16 {
    let base_address: u16 = nes_abs(nes);
    (base_address as i32 + (*nes).nes_cpu.X as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_aby")
)]
unsafe fn nes_aby(mut nes: *mut nes) -> u16 {
    let base_address: u16 = nes_abs(nes);
    let address: u16 = (base_address as i32 + (*nes).nes_cpu.Y as i32) as u16;
    if address as i32 >> 8_i32 != base_address as i32 >> 8_i32 {
        (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    }
    address
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_aby2")
)]
unsafe fn nes_aby2(mut nes: *mut nes) -> u16 {
    let base_address: u16 = nes_abs(nes);
    (base_address as i32 + (*nes).nes_cpu.Y as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_zp")
)]
unsafe fn nes_zp(mut nes: *mut nes) -> u16 {
    let fresh9 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    nes_read_cpu(nes, fresh9) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_zpx")
)]
unsafe fn nes_zpx(mut nes: *mut nes) -> u16 {
    (nes_zp(nes) as i32 + (*nes).nes_cpu.X as i32 & 0xff_i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_zpy")
)]
unsafe fn nes_zpy(mut nes: *mut nes) -> u16 {
    (nes_zp(nes) as i32 + (*nes).nes_cpu.Y as i32 & 0xff_i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izx")
)]
unsafe fn nes_izx(mut nes: *mut nes) -> u16 {
    let address: u8 = (nes_zp(nes) as u8 as i32 + (*nes).nes_cpu.X as i32) as u8;
    #[cfg(test)]
    if let Some(pointer) = crate::cpu_test_bus::read_zp_pointer(address) {
        return pointer;
    }
    ((*nes).nes_cpu.cpu_ram[address as usize] as i32
        | ((*nes).nes_cpu.cpu_ram[(address as i32 + 1_i32) as u8 as usize] as u16 as i32) << 8_i32)
        as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izy")
)]
unsafe fn nes_izy(mut nes: *mut nes) -> u16 {
    let value: u8 = nes_zp(nes) as u8;
    let address: u16 = ((*nes).nes_cpu.cpu_ram[value as usize] as i32
        | ((*nes).nes_cpu.cpu_ram[(value as i32 + 1_i32) as u8 as usize] as u16 as i32) << 8_i32)
        as u16;
    #[cfg(test)]
    let address = crate::cpu_test_bus::read_zp_pointer(value).unwrap_or(address);
    if address as i32 >> 8_i32 != (address as i32 + (*nes).nes_cpu.Y as i32) >> 8_i32 {
        (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    }
    (address as i32 + (*nes).nes_cpu.Y as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izy2")
)]
unsafe fn nes_izy2(mut nes: *mut nes) -> u16 {
    let value: u8 = nes_zp(nes) as u8;
    let address: u16 = ((*nes).nes_cpu.cpu_ram[value as usize] as i32
        | ((*nes).nes_cpu.cpu_ram[(value as i32 + 1_i32) as u8 as usize] as u16 as i32) << 8_i32)
        as u16;
    #[cfg(test)]
    let address = crate::cpu_test_bus::read_zp_pointer(value).unwrap_or(address);
    (address as i32 + (*nes).nes_cpu.Y as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ind")
)]
unsafe fn nes_ind(mut nes: *mut nes) -> u16 {
    let address: u16 = nes_abs(nes);
    (nes_read_cpu(nes, address) as i32
        | (nes_read_cpu(
            nes,
            (address as i32 & 0xff00_i32 | address as i32 + 1_i32 & 0xff_i32) as u16,
        ) as u16 as i32)
            << 8_i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ora")
)]
unsafe fn nes_ora(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as i32 | nes_read_cpu(nes, address) as i32) as u8;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
}

trait ZeroPageReadBus {
    fn read(&mut self, address: u8) -> u8;
}

struct CpuRamBus<'a> {
    ram: &'a [u8; 2048],
}

impl ZeroPageReadBus for CpuRamBus<'_> {
    #[inline]
    fn read(&mut self, address: u8) -> u8 {
        #[cfg(test)]
        if let Some(value) = crate::cpu_test_bus::read(u16::from(address)) {
            return value;
        }
        self.ram[usize::from(address)]
    }
}

#[derive(Copy, Clone)]
enum LogicOperation {
    Ora,
    And,
    Eor,
}

/// Zero-page logical operations use disjoint CPU register and RAM borrows.
#[inline]
fn nes_logic_zero_page<B: ZeroPageReadBus>(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
    operation: LogicOperation,
) {
    nes_logic_value(accumulator, status, bus.read(address), operation);
}

#[inline]
fn nes_logic_value(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    operand: u8,
    operation: LogicOperation,
) {
    *accumulator = match operation {
        LogicOperation::Ora => *accumulator | operand,
        LogicOperation::And => *accumulator & operand,
        LogicOperation::Eor => *accumulator ^ operand,
    };
    status.update_nz(*accumulator);
}

#[derive(Copy, Clone)]
enum ArithmeticOperation {
    Adc,
    Sbc,
}

/// Binary ADC/SBC updates only the accumulator and status after the bus read.
#[inline]
fn nes_arithmetic_value(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    operand: u8,
    operation: ArithmeticOperation,
) {
    let a = *accumulator;
    let carry = status.contains(CpuStatus::CARRY);
    let (result, carry_out, overflow) = match operation {
        ArithmeticOperation::Adc => {
            let sum = u16::from(a) + u16::from(operand) + u16::from(carry);
            let result = sum as u8;
            (
                result,
                sum > 0xff,
                (!(a ^ operand) & (a ^ result) & 0x80) != 0,
            )
        }
        ArithmeticOperation::Sbc => {
            let difference = i16::from(a) - i16::from(operand) - i16::from(!carry);
            let result = difference as u8;
            (
                result,
                difference >= 0,
                ((a ^ operand) & (a ^ result) & 0x80) != 0,
            )
        }
    };
    status.set(CpuStatus::CARRY, carry_out);
    status.set(CpuStatus::OVERFLOW, overflow);
    status.update_nz(result);
    *accumulator = result;
}

#[inline]
fn nes_arithmetic_zero_page<B: ZeroPageReadBus>(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
    operation: ArithmeticOperation,
) {
    nes_arithmetic_value(accumulator, status, bus.read(address), operation);
}

/// Read through the existing CPU bus, then update only the disjoint CPU registers.
#[inline]
unsafe fn nes_arithmetic_bus(nes: *mut nes, address: u16, operation: ArithmeticOperation) {
    let operand = nes_read_cpu(nes, address);
    let cpu = &mut (*nes).nes_cpu;
    nes_arithmetic_value(&mut cpu.A, &mut cpu.status, operand, operation);
}

#[derive(Copy, Clone)]
enum CompareRegister {
    Accumulator,
    X,
    Y,
}

#[inline]
fn nes_compare_value(register: u8, status: &mut CpuStatus, operand: u8) {
    let result = register.wrapping_sub(operand);
    status.set(CpuStatus::CARRY, register >= operand);
    status.update_nz(result);
}

#[inline]
unsafe fn nes_compare_bus(nes: *mut nes, address: u16, register: CompareRegister) {
    let operand = nes_read_cpu(nes, address);
    let cpu = &mut (*nes).nes_cpu;
    let value = match register {
        CompareRegister::Accumulator => cpu.A,
        CompareRegister::X => cpu.X,
        CompareRegister::Y => cpu.Y,
    };
    nes_compare_value(value, &mut cpu.status, operand);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_and")
)]
unsafe fn nes_and(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as i32 & nes_read_cpu(nes, address) as i32) as u8;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_eor")
)]
unsafe fn nes_eor(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as i32 ^ nes_read_cpu(nes, address) as i32) as u8;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rmw_read")
)]
unsafe fn nes_rmw_read(mut nes: *mut nes, address: u16) -> u8 {
    let value: u8 = nes_read_cpu(nes, address);
    nes_write_cpu(nes, address, value);
    value
}

#[derive(Copy, Clone)]
enum ShiftOperation {
    Asl,
    Rol,
    Lsr,
    Ror,
}

#[inline]
fn nes_shift_value(value: u8, carry_in: bool, operation: ShiftOperation) -> (u8, bool) {
    match operation {
        ShiftOperation::Asl => (value.wrapping_shl(1), value & 0x80 != 0),
        ShiftOperation::Rol => (
            value.wrapping_shl(1) | u8::from(carry_in),
            value & 0x80 != 0,
        ),
        ShiftOperation::Lsr => (value >> 1, value & 1 != 0),
        ShiftOperation::Ror => ((value >> 1) | (u8::from(carry_in) << 7), value & 1 != 0),
    }
}

#[inline]
fn nes_shift_register(register: &mut u8, status: &mut CpuStatus, operation: ShiftOperation) {
    let (result, carry) = nes_shift_value(*register, status.contains(CpuStatus::CARRY), operation);
    status.set(CpuStatus::CARRY, carry);
    *register = result;
    status.update_nz(result);
}

#[inline]
unsafe fn nes_shift_memory(nes: *mut nes, address: u16, operation: ShiftOperation) {
    let value = nes_rmw_read(nes, address);
    let (result, carry) = nes_shift_value(
        value,
        (*nes).nes_cpu.status.contains(CpuStatus::CARRY),
        operation,
    );
    (*nes).nes_cpu.status.set(CpuStatus::CARRY, carry);
    nes_write_cpu(nes, address, result);
    (*nes).nes_cpu.status.update_nz(result);
}

#[inline]
unsafe fn nes_rmw_shift_logic(
    nes: *mut nes,
    address: u16,
    shift: ShiftOperation,
    logic: LogicOperation,
) {
    let value = nes_rmw_read(nes, address);
    let (result, carry) = nes_shift_value(
        value,
        (*nes).nes_cpu.status.contains(CpuStatus::CARRY),
        shift,
    );
    (*nes).nes_cpu.status.set(CpuStatus::CARRY, carry);
    nes_write_cpu(nes, address, result);
    let cpu = &mut (*nes).nes_cpu;
    nes_logic_value(&mut cpu.A, &mut cpu.status, result, logic);
}
#[derive(Copy, Clone)]
enum IncrementOperation {
    Increment,
    Decrement,
}

#[inline]
fn nes_increment_value(value: u8, operation: IncrementOperation) -> u8 {
    match operation {
        IncrementOperation::Increment => value.wrapping_add(1),
        IncrementOperation::Decrement => value.wrapping_sub(1),
    }
}

#[inline]
fn nes_increment_register(
    register: &mut u8,
    status: &mut CpuStatus,
    operation: IncrementOperation,
) {
    *register = nes_increment_value(*register, operation);
    status.update_nz(*register);
}

#[inline]
fn nes_transfer_register(
    destination: &mut u8,
    status: &mut CpuStatus,
    value: u8,
    update_flags: bool,
) {
    *destination = value;
    if update_flags {
        status.update_nz(value);
    }
}

#[derive(Copy, Clone)]
enum CpuRegister {
    Accumulator,
    X,
    Y,
}

#[inline]
unsafe fn nes_load_bus(nes: *mut nes, address: u16, register: CpuRegister) {
    let value = nes_read_cpu(nes, address);
    let cpu = &mut (*nes).nes_cpu;
    let destination = match register {
        CpuRegister::Accumulator => &mut cpu.A,
        CpuRegister::X => &mut cpu.X,
        CpuRegister::Y => &mut cpu.Y,
    };
    nes_transfer_register(destination, &mut cpu.status, value, true);
}

#[inline]
unsafe fn nes_store_bus(nes: *mut nes, address: u16, register: CpuRegister) {
    let cpu = &(*nes).nes_cpu;
    let value = match register {
        CpuRegister::Accumulator => cpu.A,
        CpuRegister::X => cpu.X,
        CpuRegister::Y => cpu.Y,
    };
    nes_write_cpu(nes, address, value);
}

#[inline]
fn nes_set_flag(status: &mut CpuStatus, flag: u8, value: bool) {
    status.set(flag, value);
}

#[inline]
unsafe fn nes_increment_memory(nes: *mut nes, address: u16, operation: IncrementOperation) {
    let value = nes_increment_value(nes_rmw_read(nes, address), operation);
    nes_write_cpu(nes, address, value);
    (*nes).nes_cpu.status.update_nz(value);
}

#[inline]
unsafe fn nes_rmw_rra(nes: *mut nes, address: u16) {
    let value = nes_rmw_read(nes, address);
    let (result, rotate_carry) = nes_shift_value(
        value,
        (*nes).nes_cpu.status.contains(CpuStatus::CARRY),
        ShiftOperation::Ror,
    );
    (*nes).nes_cpu.status.set(CpuStatus::CARRY, rotate_carry);
    nes_write_cpu(nes, address, result);
    let cpu = &mut (*nes).nes_cpu;
    nes_arithmetic_value(
        &mut cpu.A,
        &mut cpu.status,
        result,
        ArithmeticOperation::Adc,
    );
}

#[inline]
unsafe fn nes_rmw_dcp(nes: *mut nes, address: u16) {
    let result = nes_increment_value(nes_rmw_read(nes, address), IncrementOperation::Decrement);
    nes_write_cpu(nes, address, result);
    let cpu = &mut (*nes).nes_cpu;
    nes_compare_value(cpu.A, &mut cpu.status, result);
}

#[inline]
unsafe fn nes_rmw_isc(nes: *mut nes, address: u16) {
    let result = nes_increment_value(nes_rmw_read(nes, address), IncrementOperation::Increment);
    nes_write_cpu(nes, address, result);
    let cpu = &mut (*nes).nes_cpu;
    nes_arithmetic_value(
        &mut cpu.A,
        &mut cpu.status,
        result,
        ArithmeticOperation::Sbc,
    );
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_pla")
)]
unsafe fn nes_pla(mut nes: *mut nes, address: u16) {
    nes_dummy_read(nes);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    (*nes).nes_cpu.A = (*nes).nes_cpu.cpu_ram[0x100 + usize::from((*nes).nes_cpu.SP)];
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP) {
        (*nes).nes_cpu.A = value;
    }
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_pha")
)]
unsafe fn nes_pha(mut nes: *mut nes, address: u16) {
    let fresh12 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh12, (*nes).nes_cpu.A);
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh12)] = (*nes).nes_cpu.A;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_plp")
)]
unsafe fn nes_plp(mut nes: *mut nes, address: u16) {
    nes_dummy_read(nes);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    (*nes).nes_cpu.status =
        CpuStatus::from_bits((*nes).nes_cpu.cpu_ram[0x100 + usize::from((*nes).nes_cpu.SP)]);
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP) {
        (*nes).nes_cpu.status = CpuStatus::from_bits(value);
    }
    (*nes).nes_cpu.status.set(CpuStatus::UNUSED, true);
    (*nes).nes_cpu.status.set(CpuStatus::BREAK, false);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_php")
)]
unsafe fn nes_php(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.status.set(CpuStatus::UNUSED, true);
    (*nes).nes_cpu.status.set(CpuStatus::BREAK, true);
    let fresh15 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh15, (*nes).nes_cpu.status.bits());
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh15)] = (*nes).nes_cpu.status.bits();
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_branch")
)]
unsafe fn nes_branch(mut nes: *mut nes, address: u16) {
    nes_dummy_read(nes);
    let pc_old: u16 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = address;
    (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    if ((*nes).nes_cpu.PC as i32 ^ pc_old as i32) >> 8_i32 != 0 {
        nes_dummy_read(nes);
        (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    }
}
#[inline]
unsafe fn nes_branch_if(nes: *mut nes, address: u16, condition: bool) {
    if condition {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_brk")
)]
unsafe fn nes_brk(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    let fresh16 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh16, ((*nes).nes_cpu.PC as i32 >> 8_i32) as u8);
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh16)] =
        ((*nes).nes_cpu.PC as i32 >> 8_i32) as u8;
    let fresh17 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh17, ((*nes).nes_cpu.PC as i32 & 0xff_i32) as u8);
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh17)] =
        ((*nes).nes_cpu.PC as i32 & 0xff_i32) as u8;
    (*nes).nes_cpu.status.set(CpuStatus::BREAK, true);
    let fresh18 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh18, (*nes).nes_cpu.status.bits());
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh18)] = (*nes).nes_cpu.status.bits();
    (*nes)
        .nes_cpu
        .status
        .set(CpuStatus::INTERRUPT_DISABLE, true);
    (*nes).nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_IRQBRK as u16);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rti")
)]
unsafe fn nes_rti(mut nes: *mut nes, address: u16) {
    nes_dummy_read(nes);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    (*nes).nes_cpu.status =
        CpuStatus::from_bits((*nes).nes_cpu.cpu_ram[0x100 + usize::from((*nes).nes_cpu.SP)]);
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP) {
        (*nes).nes_cpu.status = CpuStatus::from_bits(value);
    }
    (*nes).nes_cpu.status.set(CpuStatus::UNUSED, true);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    let low_byte: u8 = (*nes).nes_cpu.cpu_ram[0x100 + usize::from((*nes).nes_cpu.SP)];
    #[cfg(test)]
    let low_byte = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP).unwrap_or(low_byte);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    let high_byte: u8 = (*nes).nes_cpu.cpu_ram[0x100 + usize::from((*nes).nes_cpu.SP)];
    #[cfg(test)]
    let high_byte = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP).unwrap_or(high_byte);
    (*nes).nes_cpu.PC = ((high_byte as u16 as i32) << 8_i32 | low_byte as i32) as u16;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_jsr")
)]
unsafe fn nes_jsr(mut nes: *mut nes, address: u16) {
    nes_dummy_read(nes);
    let fresh13 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh13, ((*nes).nes_cpu.PC as i32 - 1_i32 >> 8_i32) as u8);
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh13)] =
        (((*nes).nes_cpu.PC as i32 - 1_i32) >> 8_i32) as u8;
    let fresh14 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh14, ((*nes).nes_cpu.PC as i32 - 1_i32 & 0xff_i32) as u8);
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh14)] =
        (((*nes).nes_cpu.PC as i32 - 1_i32) & 0xff_i32) as u8;
    (*nes).nes_cpu.PC = address;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rts")
)]
unsafe fn nes_rts(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    let low_byte: u8 = (*nes).nes_cpu.cpu_ram[0x100 + usize::from((*nes).nes_cpu.SP)];
    #[cfg(test)]
    let low_byte = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP).unwrap_or(low_byte);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    let high_byte: u8 = (*nes).nes_cpu.cpu_ram[0x100 + usize::from((*nes).nes_cpu.SP)];
    #[cfg(test)]
    let high_byte = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP).unwrap_or(high_byte);
    (*nes).nes_cpu.PC = ((high_byte as u16 as i32) << 8_i32 | low_byte as i32) as u16;
    nes_dummy_read(nes);
    nes_dummy_read(nes);
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_jmp")
)]
unsafe fn nes_jmp(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.PC = address;
}
#[inline]
fn nes_bit_value(accumulator: u8, status: &mut CpuStatus, operand: u8) {
    status.set(CpuStatus::NEGATIVE, operand & CpuStatus::NEGATIVE != 0);
    status.set(CpuStatus::OVERFLOW, operand & CpuStatus::OVERFLOW != 0);
    status.set(CpuStatus::ZERO, accumulator & operand == 0);
}

#[inline]
unsafe fn nes_bit_bus(nes: *mut nes, address: u16) {
    let operand = nes_read_cpu(nes, address);
    let cpu = &mut (*nes).nes_cpu;
    nes_bit_value(cpu.A, &mut cpu.status, operand);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_nop")
)]
unsafe fn nes_nop(mut nes: *mut nes, address: u16) {}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sax")
)]
unsafe fn nes_sax(mut nes: *mut nes, address: u16) {
    nes_write_cpu(
        nes,
        address,
        ((*nes).nes_cpu.A as i32 & (*nes).nes_cpu.X as i32) as u8,
    );
}
#[inline]
fn nes_lax_value(accumulator: &mut u8, x: &mut u8, status: &mut CpuStatus, operand: u8) {
    *accumulator = operand;
    *x = operand;
    status.update_nz(operand);
}

#[inline]
unsafe fn nes_lax_bus(nes: *mut nes, address: u16) {
    let operand = nes_read_cpu(nes, address);
    let cpu = &mut (*nes).nes_cpu;
    nes_lax_value(&mut cpu.A, &mut cpu.X, &mut cpu.status, operand);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_anc")
)]
unsafe fn nes_anc(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as i32 & nes_read_cpu(nes, address) as i32) as u8;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
    (*nes)
        .nes_cpu
        .status
        .set(CpuStatus::CARRY, (*nes).nes_cpu.A & 0x80 != 0);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_alr")
)]
unsafe fn nes_alr(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as i32 & nes_read_cpu(nes, address) as i32) as u8;
    (*nes)
        .nes_cpu
        .status
        .set(CpuStatus::CARRY, (*nes).nes_cpu.A & 1 != 0);
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as i32 >> 1_i32) as u8;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_arr")
)]
unsafe fn nes_arr(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as i32 & nes_read_cpu(nes, address) as i32) as u8;
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as i32 >> 1_i32
        | (((*nes).nes_cpu.status.contains(CpuStatus::CARRY) as u8) as i32) << 7_i32)
        as u8;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
    (*nes).nes_cpu.status.set(
        CpuStatus::CARRY,
        ((((*nes).nes_cpu.A as i32 >> 6_i32 & 1_i32) as u8) & 1) != 0,
    );
    if ((*nes).nes_cpu.A as i32 >> 5_i32 ^ (*nes).nes_cpu.A as i32 >> 6_i32) & 1_i32 != 0 {
        (*nes).nes_cpu.status.set(CpuStatus::OVERFLOW, true);
    } else {
        (*nes).nes_cpu.status.set(CpuStatus::OVERFLOW, false);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_xaa")
)]
unsafe fn nes_xaa(mut nes: *mut nes, address: u16) {
    (*nes).nes_cpu.A = (((*nes).nes_cpu.A as i32 | 0xff_i32)
        & (*nes).nes_cpu.X as i32
        & nes_read_cpu(nes, address) as i32) as u8;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_axs")
)]
unsafe fn nes_axs(mut nes: *mut nes, address: u16) {
    let data: u16 = (((*nes).nes_cpu.A as i32 & (*nes).nes_cpu.X as i32)
        - nes_read_cpu(nes, address) as i32) as u16;
    (*nes).nes_cpu.X = data as u8;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.X);
    (*nes).nes_cpu.status.set(
        CpuStatus::CARRY,
        (((data as i32 >> 15_i32 == 0) as u8) & 1) != 0,
    );
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ahx")
)]
unsafe fn nes_ahx(mut nes: *mut nes, address: u16) {
    let base_address: u16 = (address as i32 - (*nes).nes_cpu.Y as i32) as u16;
    let value: u8 = ((*nes).nes_cpu.A as i32
        & (*nes).nes_cpu.X as i32
        & ((base_address as i32 >> 8_i32) + 1_i32)) as u8;
    if address as i32 >> 8_i32 != base_address as i32 >> 8_i32 {
        nes_write_cpu(
            nes,
            (((value as i32) << 8_i32) as u16 as i32 | address as i32 & 0xff_i32) as u16,
            value,
        );
    } else {
        nes_write_cpu(nes, address, value);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_shy")
)]
unsafe fn nes_shy(mut nes: *mut nes, base_address: u16) {
    let address: u16 = (base_address as i32 + (*nes).nes_cpu.X as i32) as u16;
    let value: u8 = ((*nes).nes_cpu.Y as i32 & ((base_address as i32 >> 8_i32) + 1_i32)) as u8;
    if address as i32 >> 8_i32 != base_address as i32 >> 8_i32 {
        nes_write_cpu(
            nes,
            (((value as i32) << 8_i32) as u16 as i32 | address as i32 & 0xff_i32) as u16,
            value,
        );
    } else {
        nes_write_cpu(nes, address, value);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_shx")
)]
unsafe fn nes_shx(mut nes: *mut nes, base_address: u16) {
    let address: u16 = (base_address as i32 + (*nes).nes_cpu.Y as i32) as u16;
    let value: u8 = ((*nes).nes_cpu.X as i32 & ((base_address as i32 >> 8_i32) + 1_i32)) as u8;
    if address as i32 >> 8_i32 != base_address as i32 >> 8_i32 {
        nes_write_cpu(
            nes,
            (((value as i32) << 8_i32) as u16 as i32 | address as i32 & 0xff_i32) as u16,
            value,
        );
    } else {
        nes_write_cpu(nes, address, value);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nesas")
)]
unsafe fn nesas(mut nes: *mut nes, address: u16) {
    let base_address: u16 = (address as i32 - (*nes).nes_cpu.Y as i32) as u16;
    (*nes).nes_cpu.SP = ((*nes).nes_cpu.A as i32 & (*nes).nes_cpu.X as i32) as u8;
    let value: u8 = ((*nes).nes_cpu.SP as i32 & ((base_address as i32 >> 8_i32) + 1_i32)) as u8;
    if address as i32 >> 8_i32 != base_address as i32 >> 8_i32 {
        nes_write_cpu(
            nes,
            (((value as i32) << 8_i32) as u16 as i32 | address as i32 & 0xff_i32) as u16,
            value,
        );
    } else {
        nes_write_cpu(nes, address, value);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_las")
)]
unsafe fn nes_las(mut nes: *mut nes, address: u16) {
    let mut value: u8 = (nes_read_cpu(nes, address) as i32 & (*nes).nes_cpu.SP as i32) as u8;
    (*nes).nes_cpu.SP = value;
    (*nes).nes_cpu.X = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.A = (*nes).nes_cpu.X;
    (*nes).nes_cpu.status.update_nz((*nes).nes_cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_nmi")
)]
unsafe fn nes_nmi(mut nes: *mut nes) {
    let fresh4 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh4, ((*nes).nes_cpu.PC as i32 >> 8_i32) as u8);
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh4)] = ((*nes).nes_cpu.PC as i32 >> 8_i32) as u8;
    let fresh5 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh5, ((*nes).nes_cpu.PC as i32 & 0xff_i32) as u8);
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh5)] =
        ((*nes).nes_cpu.PC as i32 & 0xff_i32) as u8;
    (*nes).nes_cpu.status.set(CpuStatus::UNUSED, true);
    (*nes).nes_cpu.status.set(CpuStatus::BREAK, false);
    let fresh6 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh6, (*nes).nes_cpu.status.bits());
    (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh6)] = (*nes).nes_cpu.status.bits();
    (*nes)
        .nes_cpu
        .status
        .set(CpuStatus::INTERRUPT_DISABLE, true);
    (*nes).nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_NMI as u16);
    (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
    nes_mapper_cpu_tick(nes, 7_u16);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_irq")
)]
pub(crate) unsafe fn nes_cpu_irq(mut nes: *mut nes) {
    (*nes).nes_cpu.irq_pending = 1_u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_reset")
)]
pub(crate) unsafe fn nes_cpu_reset(mut nes: *mut nes) {
    (*nes)
        .nes_cpu
        .status
        .set(CpuStatus::INTERRUPT_DISABLE, true);
    (*nes).nes_cpu.SP = ((*nes).nes_cpu.SP as i32 - 3_i32) as u8;
    nes_write_cpu(nes, 0x4015_u16, 0_u8);
    (*nes).nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_RESET as u16);
    (*nes).nes_cpu.cycles = 7_u16;
}

#[cfg(test)]
mod bus_callback_tests {
    use super::{nes_cpu_dma_read, nes_read_cpu_inner, nes_write_cpu};
    use crate::{bus::BusVtable, nes, nes_mapper};
    use std::vec::Vec;

    struct MockBus {
        prg: Vec<u8>,
        ram: [u8; 8192],
        prg_reads: Vec<u32>,
        prg_prefetches: Vec<u32>,
        allow_prefetch: bool,
        clobber_failed_prefetch: bool,
        ram_reads: Vec<u16>,
        ram_writes: Vec<(u16, u8)>,
    }

    unsafe fn prg_read(data: *mut (), offset: u32) -> u8 {
        let bus = &mut *(data as *mut MockBus);
        bus.prg_reads.push(offset);
        bus.prg[offset as usize]
    }

    unsafe fn prg_prefetch(data: *mut (), offset: u32, out: &mut [u8; 16]) -> bool {
        let bus = &mut *(data as *mut MockBus);
        bus.prg_prefetches.push(offset);
        let start = offset as usize;
        let len = out.len();
        if !bus.allow_prefetch || start + len > bus.prg.len() {
            if bus.clobber_failed_prefetch {
                out[0] = 0xee;
            }
            return false;
        }
        out.copy_from_slice(&bus.prg[start..start + len]);
        true
    }

    unsafe fn ram_read(data: *mut (), offset: u16) -> u8 {
        let bus = &mut *(data as *mut MockBus);
        bus.ram_reads.push(offset);
        bus.ram[offset as usize]
    }

    unsafe fn ram_write(data: *mut (), offset: u16, value: u8) {
        let bus = &mut *(data as *mut MockBus);
        bus.ram_writes.push((offset, value));
        bus.ram[offset as usize] = value;
    }

    unsafe fn chr_read(_data: *mut (), _offset: u32) -> u8 {
        panic!("CPU bus test unexpectedly read CHR")
    }

    unsafe fn chr_write(_data: *mut (), _offset: u32, _value: u8) {
        panic!("CPU bus test unexpectedly wrote CHR")
    }

    unsafe fn read_chr_row(data: *mut (), offset: u32) -> u16 {
        u16::from(chr_read(data, offset)) | (u16::from(chr_read(data, offset + 8)) << 8)
    }
    static BUS: BusVtable = BusVtable {
        prg_read,
        ram_read,
        ram_write,
        chr_read,
        chr_read_row: read_chr_row,
        chr_write,
    };

    unsafe fn install_bus(nes: *mut nes::nes, bus: &mut MockBus, prefetch: bool) {
        (*nes).bus = crate::bus::BusCallbacks {
            prg_prefetch: prefetch.then_some(prg_prefetch),
            data: bus as *mut MockBus as *mut (),
            table: Some(&BUS),
            prg_base: 0,
            chr_base: 0,
        };
    }

    unsafe fn new_context() -> *mut nes::nes {
        let nes = nes::nes_init();
        assert!(!nes.is_null());
        nes
    }

    fn prefetch_bus(allow_prefetch: bool) -> MockBus {
        MockBus {
            prg: (0..8 * 8192)
                .map(|offset| (offset / 8192 + 0x10) as u8)
                .collect(),
            ram: [0; 8192],
            prg_reads: Vec::new(),
            prg_prefetches: Vec::new(),
            allow_prefetch,
            clobber_failed_prefetch: false,
            ram_reads: Vec::new(),
            ram_writes: Vec::new(),
        }
    }

    #[test]
    fn host_prg_banking_and_dma_use_normalized_offsets() {
        let mut bus = MockBus {
            prg: (0..8 * 8192)
                .map(|offset| (offset / 8192 + 0x10) as u8)
                .collect(),
            ram: [0; 8192],
            prg_reads: Vec::new(),
            prg_prefetches: Vec::new(),
            allow_prefetch: true,
            clobber_failed_prefetch: false,
            ram_reads: Vec::new(),
            ram_writes: Vec::new(),
        };
        let nes = unsafe { new_context() };
        unsafe {
            (*nes).nes_rom.prg_rom_size = 4;
            (*nes).nes_rom.prg_rom = bus.prg.as_mut_ptr();
            install_bus(nes, &mut bus, false);

            nes_mapper::nes_load_prgrom_8k(nes, 0, 1);
            assert!((*nes).nes_cpu.prg_banks[0].is_null());
            assert_eq!((*nes).prg_offsets[0], 8192);
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x11);

            nes_mapper::nes_load_prgrom_8k(nes, 0, 2);
            assert_eq!((*nes).prg_offsets[0], 16384);
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x12);
            assert_eq!(bus.prg_reads, [8192, 16384]);

            assert_eq!(nes_cpu_dma_read(nes, 0x8005), 0x12);
            assert_eq!(nes_cpu_dma_read(nes, 0x6005), 0);
            assert_eq!(*bus.prg_reads.last().unwrap(), 16389);
            assert_eq!(*bus.ram_reads.last().unwrap(), 5);

            (*nes).nes_cpu.cycles = 0;
            nes_write_cpu(nes, 0x4014, 0x80);
            assert_eq!((*nes).nes_cpu.cycles, 513);
            for index in 0..256 {
                assert_eq!((*nes).nes_ppu.oam.read(index as u8), 0x12);
            }

            for (index, byte) in bus.ram.iter_mut().enumerate() {
                *byte = index as u8;
            }
            nes_write_cpu(nes, 0x4014, 0x60);
            assert_eq!((*nes).nes_cpu.cycles, 1027);
            for index in 0..256 {
                assert_eq!((*nes).nes_ppu.oam.read(index as u8), index as u8);
            }
            assert_eq!(bus.prg_reads.len(), 2 + 1 + 256);
            assert_eq!(bus.ram_reads.len(), 1 + 256);
            nes::nes_deinit(nes);
        }
    }

    #[test]
    fn prg_prefetch_hit_skips_callback_and_rom_data_read_keeps_line() {
        let mut bus = prefetch_bus(true);
        let nes = unsafe { new_context() };
        unsafe {
            (*nes).nes_rom.prg_rom_size = 4;
            (*nes).nes_rom.prg_rom = bus.prg.as_mut_ptr();
            install_bus(nes, &mut bus, true);
            nes_mapper::nes_load_prgrom_8k(nes, 0, 1);

            (*nes).nes_cpu.PC = 0x8001;
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x11);
            assert_eq!((*nes).nes_cpu.fetch_base, 0x8000);
            assert_eq!(bus.prg_prefetches, [8192]);
            assert!(bus.prg_reads.is_empty());

            (*nes).nes_cpu.PC = 0x8002;
            assert_eq!(nes_read_cpu_inner(nes, 0x8001), 0x11);
            assert_eq!(bus.prg_prefetches, [8192]);
            assert!(bus.prg_reads.is_empty());

            (*nes).nes_cpu.PC = 0x9000;
            assert_eq!(nes_read_cpu_inner(nes, 0x9000), 0x11);
            assert_eq!(bus.prg_reads, [12288]);
            assert_eq!(bus.prg_prefetches, [8192]);
            assert_eq!((*nes).nes_cpu.fetch_base, 0x8000);

            (*nes).nes_cpu.PC = 0x8003;
            assert_eq!(nes_read_cpu_inner(nes, 0x8002), 0x11);
            assert_eq!(bus.prg_prefetches, [8192]);
            assert!(bus.prg_reads.len() == 1);
            nes::nes_deinit(nes);
        }
    }

    #[test]
    fn prg_prefetch_fallback_retries_and_bank_remap_invalidates() {
        let mut bus = prefetch_bus(false);
        let nes = unsafe { new_context() };
        unsafe {
            (*nes).nes_rom.prg_rom_size = 4;
            (*nes).nes_rom.prg_rom = bus.prg.as_mut_ptr();
            install_bus(nes, &mut bus, true);
            nes_mapper::nes_load_prgrom_8k(nes, 0, 1);

            (*nes).nes_cpu.PC = 0x8001;
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x11);
            assert_eq!((*nes).nes_cpu.fetch_base, 0);
            assert_eq!(bus.prg_prefetches, [8192]);
            assert_eq!(bus.prg_reads, [8192]);

            bus.allow_prefetch = true;
            (*nes).nes_cpu.PC = 0x8001;
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x11);
            assert_eq!((*nes).nes_cpu.fetch_base, 0x8000);
            assert_eq!(bus.prg_prefetches, [8192, 8192]);
            assert_eq!(bus.prg_reads, [8192]);

            nes_mapper::nes_load_prgrom_8k(nes, 0, 1);
            assert_eq!((*nes).nes_cpu.fetch_base, 0x8000);
            (*nes).nes_cpu.PC = 0x8002;
            assert_eq!(nes_read_cpu_inner(nes, 0x8001), 0x11);
            assert_eq!(bus.prg_prefetches, [8192, 8192]);

            nes_mapper::nes_load_prgrom_8k(nes, 0, 2);
            assert_eq!((*nes).nes_cpu.fetch_base, 0);
            (*nes).nes_cpu.PC = 0x8001;
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x12);
            assert_eq!(bus.prg_prefetches, [8192, 8192, 16384]);
            nes::nes_deinit(nes);
        }
    }

    #[test]
    fn failed_prefetch_cannot_keep_stale_valid_tag_after_partial_copy() {
        let mut bus = prefetch_bus(true);
        let nes = unsafe { new_context() };
        unsafe {
            (*nes).nes_rom.prg_rom_size = 4;
            (*nes).nes_rom.prg_rom = bus.prg.as_mut_ptr();
            install_bus(nes, &mut bus, true);
            nes_mapper::nes_load_prgrom_8k(nes, 0, 1);

            (*nes).nes_cpu.PC = 0x8001;
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x11);
            assert_eq!((*nes).nes_cpu.fetch_base, 0x8000);

            bus.allow_prefetch = false;
            bus.clobber_failed_prefetch = true;
            (*nes).nes_cpu.PC = 0x8011;
            assert_eq!(nes_read_cpu_inner(nes, 0x8010), 0x11);
            assert_eq!((*nes).nes_cpu.fetch_base, 0);
            assert_eq!(bus.prg_reads, [8192 + 0x10]);

            (*nes).nes_cpu.PC = 0x9000;
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x11);
            assert_eq!(bus.prg_reads, [8192 + 0x10, 8192]);
            nes::nes_deinit(nes);
        }
    }

    #[test]
    fn prg_prefetch_handles_sector_edge_and_writable_ram_without_cache() {
        let mut bus = prefetch_bus(true);
        let nes = unsafe { new_context() };
        unsafe {
            (*nes).nes_rom.prg_rom_size = 4;
            (*nes).nes_rom.prg_rom = bus.prg.as_mut_ptr();
            install_bus(nes, &mut bus, true);
            nes_mapper::nes_load_prgrom_8k(nes, 0, 1);

            (*nes).nes_cpu.PC = 0x81f1;
            assert_eq!(nes_read_cpu_inner(nes, 0x81f0), 0x11);
            assert_eq!(bus.prg_prefetches, [8192 + 0x1f0]);
            (*nes).nes_cpu.PC = 0x8200;
            assert_eq!(nes_read_cpu_inner(nes, 0x81ff), 0x11);
            assert_eq!(bus.prg_prefetches.len(), 1);
            (*nes).nes_cpu.PC = 0x8201;
            assert_eq!(nes_read_cpu_inner(nes, 0x8200), 0x11);
            assert_eq!(bus.prg_prefetches, [8192 + 0x1f0, 8192 + 0x200]);

            nes_write_cpu(nes, 0x6000, 0xa6);
            assert_eq!(nes_read_cpu_inner(nes, 0x6000), 0xa6);
            assert_eq!(bus.ram_reads, [0]);
            assert_eq!(bus.ram_writes, [(0, 0xa6)]);
            assert_eq!(bus.prg_prefetches.len(), 2);
            assert!(bus.prg_reads.is_empty());
            nes::nes_deinit(nes);
        }
    }

    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    #[test]
    fn host_sram_callbacks_follow_mmc1_write_protection() {
        use crate::nes_mapper::nes_mapper1::mapper1_register_t;

        let mut bus = MockBus {
            prg: vec![0; 8 * 8192],
            ram: [0x5a; 8192],
            prg_reads: Vec::new(),
            prg_prefetches: Vec::new(),
            allow_prefetch: true,
            clobber_failed_prefetch: false,
            ram_reads: Vec::new(),
            ram_writes: Vec::new(),
        };
        let nes = unsafe { new_context() };
        let mut registers = Box::new(unsafe { core::mem::zeroed::<mapper1_register_t>() });
        registers.prg_bank = 0x10;
        unsafe {
            (*nes).nes_rom.mapper_number = 1;
            (*nes).nes_mapper.mapper_register = &mut *registers as *mut _ as *mut ();
            install_bus(nes, &mut bus, false);

            assert_eq!(nes_read_cpu_inner(nes, 0x6000), 0);
            nes_write_cpu(nes, 0x6000, 0x33);
            assert!(bus.ram_reads.is_empty());
            assert!(bus.ram_writes.is_empty());

            registers.prg_bank = 0;
            assert_eq!(nes_read_cpu_inner(nes, 0x6000), 0x5a);
            nes_write_cpu(nes, 0x6001, 0x33);
            assert_eq!(bus.ram_writes, [(1, 0x33)]);
            assert_eq!(bus.ram[1], 0x33);
            assert_eq!((*nes).nes_rom.sram_dirty, 1);
            (*nes).nes_mapper.mapper_register = core::ptr::null_mut();
            nes::nes_deinit(nes);
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_init")
)]
pub(crate) unsafe fn nes_cpu_init(mut nes: *mut nes) {
    (*nes).nes_cpu.status = CpuStatus::from_bits(0_u8);
    (*nes).nes_cpu.Y = (*nes).nes_cpu.status.bits();
    (*nes).nes_cpu.X = (*nes).nes_cpu.Y;
    (*nes).nes_cpu.A = (*nes).nes_cpu.X;
    (*nes).nes_cpu.status = CpuStatus::from_bits(0_u8);
    (*nes).nes_cpu.status.set(CpuStatus::UNUSED, true);
    (*nes)
        .nes_cpu
        .status
        .set(CpuStatus::INTERRUPT_DISABLE, true);
    (*nes).nes_cpu.SP = 0_u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_opcode")
)]
pub(crate) unsafe fn nes_opcode(mut nes: *mut nes, mut ticks: u16) {
    while ticks as i32 > (*nes).nes_cpu.cycles as i32 {
        let mut cpu_cycles_before: u16 = (*nes).nes_cpu.cycles;
        let mut prev_I = (*nes).nes_cpu.status.contains(CpuStatus::INTERRUPT_DISABLE);
        let fresh0 = (*nes).nes_cpu.PC;
        (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
        (*nes).nes_cpu.opcode = nes_read_cpu(nes, fresh0);
        (*nes).nes_cpu.write_burst = 0_u8;
        match (*nes).nes_cpu.opcode as i32 {
            0 => {
                nes_brk(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            1 => {
                let address = nes_izx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            3 => {
                nes_rmw_shift_logic(nes, nes_izx(nes), ShiftOperation::Asl, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            4 => {
                nes_nop(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            5 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut (*nes).nes_cpu;
                let mut bus = CpuRamBus { ram: &cpu.cpu_ram };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::Ora,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            6 => {
                nes_shift_memory(nes, nes_zp(nes), ShiftOperation::Asl);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            7 => {
                nes_rmw_shift_logic(nes, nes_zp(nes), ShiftOperation::Asl, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            8 => {
                nes_php(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            9 => {
                let address = nes_imm(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            10 => {
                nes_shift_register(
                    &mut (*nes).nes_cpu.A,
                    &mut (*nes).nes_cpu.status,
                    ShiftOperation::Asl,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            11 => {
                nes_anc(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            12 => {
                nes_nop(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            13 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            14 => {
                nes_shift_memory(nes, nes_abs(nes), ShiftOperation::Asl);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            15 => {
                nes_rmw_shift_logic(nes, nes_abs(nes), ShiftOperation::Asl, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            16 => {
                nes_branch_if(
                    nes,
                    nes_rel(nes),
                    !(*nes).nes_cpu.status.contains(CpuStatus::NEGATIVE),
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            17 => {
                let address = nes_izy(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            19 => {
                nes_rmw_shift_logic(nes, nes_izy2(nes), ShiftOperation::Asl, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            20 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            21 => {
                let address = nes_zpx(nes) as u8;
                let cpu = &mut (*nes).nes_cpu;
                let mut bus = CpuRamBus { ram: &cpu.cpu_ram };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::Ora,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            22 => {
                nes_shift_memory(nes, nes_zpx(nes), ShiftOperation::Asl);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            23 => {
                nes_rmw_shift_logic(nes, nes_zpx(nes), ShiftOperation::Asl, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            24 => {
                nes_set_flag(&mut (*nes).nes_cpu.status, CpuStatus::CARRY, false);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            25 => {
                let address = nes_aby(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            26 => {
                nes_nop(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            27 => {
                nes_rmw_shift_logic(nes, nes_aby2(nes), ShiftOperation::Asl, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            28 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            29 => {
                let address = nes_abx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            30 => {
                nes_shift_memory(nes, nes_abx2(nes), ShiftOperation::Asl);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            31 => {
                nes_rmw_shift_logic(nes, nes_abx2(nes), ShiftOperation::Asl, LogicOperation::Ora);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            32 => {
                nes_jsr(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            33 => {
                let address = nes_izx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            35 => {
                nes_rmw_shift_logic(nes, nes_izx(nes), ShiftOperation::Rol, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            36 => {
                nes_bit_bus(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            37 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut (*nes).nes_cpu;
                let mut bus = CpuRamBus { ram: &cpu.cpu_ram };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::And,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            38 => {
                nes_shift_memory(nes, nes_zp(nes), ShiftOperation::Rol);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            39 => {
                nes_rmw_shift_logic(nes, nes_zp(nes), ShiftOperation::Rol, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            40 => {
                nes_plp(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            41 => {
                let address = nes_imm(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            42 => {
                nes_shift_register(
                    &mut (*nes).nes_cpu.A,
                    &mut (*nes).nes_cpu.status,
                    ShiftOperation::Rol,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            43 => {
                nes_anc(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            44 => {
                nes_bit_bus(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            45 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            46 => {
                nes_shift_memory(nes, nes_abs(nes), ShiftOperation::Rol);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            47 => {
                nes_rmw_shift_logic(nes, nes_abs(nes), ShiftOperation::Rol, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            48 => {
                nes_branch_if(
                    nes,
                    nes_rel(nes),
                    (*nes).nes_cpu.status.contains(CpuStatus::NEGATIVE),
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            49 => {
                let address = nes_izy(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            51 => {
                nes_rmw_shift_logic(nes, nes_izy2(nes), ShiftOperation::Rol, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            52 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            53 => {
                let address = nes_zpx(nes) as u8;
                let cpu = &mut (*nes).nes_cpu;
                let mut bus = CpuRamBus { ram: &cpu.cpu_ram };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::And,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            54 => {
                nes_shift_memory(nes, nes_zpx(nes), ShiftOperation::Rol);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            55 => {
                nes_rmw_shift_logic(nes, nes_zpx(nes), ShiftOperation::Rol, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            56 => {
                nes_set_flag(&mut (*nes).nes_cpu.status, CpuStatus::CARRY, true);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            57 => {
                let address = nes_aby(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            58 => {
                nes_nop(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            59 => {
                nes_rmw_shift_logic(nes, nes_aby2(nes), ShiftOperation::Rol, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            60 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            61 => {
                let address = nes_abx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            62 => {
                nes_shift_memory(nes, nes_abx2(nes), ShiftOperation::Rol);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            63 => {
                nes_rmw_shift_logic(nes, nes_abx2(nes), ShiftOperation::Rol, LogicOperation::And);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            64 => {
                nes_rti(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            65 => {
                let address = nes_izx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            67 => {
                nes_rmw_shift_logic(nes, nes_izx(nes), ShiftOperation::Lsr, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            68 => {
                nes_nop(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            69 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut (*nes).nes_cpu;
                let mut bus = CpuRamBus { ram: &cpu.cpu_ram };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::Eor,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            70 => {
                nes_shift_memory(nes, nes_zp(nes), ShiftOperation::Lsr);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            71 => {
                nes_rmw_shift_logic(nes, nes_zp(nes), ShiftOperation::Lsr, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            72 => {
                nes_pha(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            73 => {
                let address = nes_imm(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            74 => {
                nes_shift_register(
                    &mut (*nes).nes_cpu.A,
                    &mut (*nes).nes_cpu.status,
                    ShiftOperation::Lsr,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            75 => {
                nes_alr(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            76 => {
                nes_jmp(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            77 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            78 => {
                nes_shift_memory(nes, nes_abs(nes), ShiftOperation::Lsr);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            79 => {
                nes_rmw_shift_logic(nes, nes_abs(nes), ShiftOperation::Lsr, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            80 => {
                nes_branch_if(
                    nes,
                    nes_rel(nes),
                    !(*nes).nes_cpu.status.contains(CpuStatus::OVERFLOW),
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            81 => {
                let address = nes_izy(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            83 => {
                nes_rmw_shift_logic(nes, nes_izy2(nes), ShiftOperation::Lsr, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            84 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            85 => {
                let address = nes_zpx(nes) as u8;
                let cpu = &mut (*nes).nes_cpu;
                let mut bus = CpuRamBus { ram: &cpu.cpu_ram };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::Eor,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            86 => {
                nes_shift_memory(nes, nes_zpx(nes), ShiftOperation::Lsr);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            87 => {
                nes_rmw_shift_logic(nes, nes_zpx(nes), ShiftOperation::Lsr, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            88 => {
                nes_set_flag(
                    &mut (*nes).nes_cpu.status,
                    CpuStatus::INTERRUPT_DISABLE,
                    false,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            89 => {
                let address = nes_aby(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            90 => {
                nes_nop(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            91 => {
                nes_rmw_shift_logic(nes, nes_aby2(nes), ShiftOperation::Lsr, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            92 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            93 => {
                let address = nes_abx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            94 => {
                nes_shift_memory(nes, nes_abx2(nes), ShiftOperation::Lsr);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            95 => {
                nes_rmw_shift_logic(nes, nes_abx2(nes), ShiftOperation::Lsr, LogicOperation::Eor);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            96 => {
                nes_rts(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            97 => {
                nes_arithmetic_bus(nes, nes_izx(nes), ArithmeticOperation::Adc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            99 => {
                nes_rmw_rra(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            100 => {
                nes_nop(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            101 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut (*nes).nes_cpu;
                let mut bus = CpuRamBus { ram: &cpu.cpu_ram };
                nes_arithmetic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    ArithmeticOperation::Adc,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            102 => {
                nes_shift_memory(nes, nes_zp(nes), ShiftOperation::Ror);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            103 => {
                nes_rmw_rra(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            104 => {
                nes_pla(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            105 => {
                let address = nes_imm(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Adc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            106 => {
                nes_shift_register(
                    &mut (*nes).nes_cpu.A,
                    &mut (*nes).nes_cpu.status,
                    ShiftOperation::Ror,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            107 => {
                nes_arr(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            108 => {
                nes_jmp(nes, nes_ind(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            109 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Adc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            110 => {
                nes_shift_memory(nes, nes_abs(nes), ShiftOperation::Ror);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            111 => {
                nes_rmw_rra(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            112 => {
                nes_branch_if(
                    nes,
                    nes_rel(nes),
                    (*nes).nes_cpu.status.contains(CpuStatus::OVERFLOW),
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            113 => {
                nes_arithmetic_bus(nes, nes_izy(nes), ArithmeticOperation::Adc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            115 => {
                nes_rmw_rra(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            116 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            117 => {
                nes_arithmetic_bus(nes, nes_zpx(nes), ArithmeticOperation::Adc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            118 => {
                nes_shift_memory(nes, nes_zpx(nes), ShiftOperation::Ror);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            119 => {
                nes_rmw_rra(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            120 => {
                nes_set_flag(
                    &mut (*nes).nes_cpu.status,
                    CpuStatus::INTERRUPT_DISABLE,
                    true,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            121 => {
                nes_arithmetic_bus(nes, nes_aby(nes), ArithmeticOperation::Adc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            122 => {
                nes_nop(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            123 => {
                nes_rmw_rra(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            124 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            125 => {
                nes_arithmetic_bus(nes, nes_abx(nes), ArithmeticOperation::Adc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            126 => {
                nes_shift_memory(nes, nes_abx2(nes), ShiftOperation::Ror);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            127 => {
                nes_rmw_rra(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            128 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            129 => {
                nes_store_bus(nes, nes_izx(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            130 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            131 => {
                nes_sax(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            132 => {
                nes_store_bus(nes, nes_zp(nes), CpuRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            133 => {
                nes_store_bus(nes, nes_zp(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            134 => {
                nes_store_bus(nes, nes_zp(nes), CpuRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            135 => {
                nes_sax(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            136 => {
                nes_increment_register(
                    &mut (*nes).nes_cpu.Y,
                    &mut (*nes).nes_cpu.status,
                    IncrementOperation::Decrement,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            137 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            138 => {
                let cpu = &mut (*nes).nes_cpu;
                nes_transfer_register(&mut cpu.A, &mut cpu.status, cpu.X, true);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            139 => {
                nes_xaa(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            140 => {
                nes_store_bus(nes, nes_abs(nes), CpuRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            141 => {
                nes_store_bus(nes, nes_abs(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            142 => {
                nes_store_bus(nes, nes_abs(nes), CpuRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            143 => {
                nes_sax(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            144 => {
                nes_branch_if(
                    nes,
                    nes_rel(nes),
                    !(*nes).nes_cpu.status.contains(CpuStatus::CARRY),
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            145 => {
                nes_store_bus(nes, nes_izy2(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            147 => {
                nes_ahx(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            148 => {
                nes_store_bus(nes, nes_zpx(nes), CpuRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            149 => {
                nes_store_bus(nes, nes_zpx(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            150 => {
                nes_store_bus(nes, nes_zpy(nes), CpuRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            151 => {
                nes_sax(nes, nes_zpy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            152 => {
                let cpu = &mut (*nes).nes_cpu;
                nes_transfer_register(&mut cpu.A, &mut cpu.status, cpu.Y, true);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            153 => {
                nes_store_bus(nes, nes_aby2(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            154 => {
                let cpu = &mut (*nes).nes_cpu;
                nes_transfer_register(&mut cpu.SP, &mut cpu.status, cpu.X, false);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            155 => {
                nesas(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            156 => {
                nes_shy(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            157 => {
                nes_store_bus(nes, nes_abx2(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            158 => {
                nes_shx(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            159 => {
                nes_ahx(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            160 => {
                nes_load_bus(nes, nes_imm(nes), CpuRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            161 => {
                nes_load_bus(nes, nes_izx(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            162 => {
                nes_load_bus(nes, nes_imm(nes), CpuRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            163 => {
                nes_lax_bus(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            164 => {
                nes_load_bus(nes, nes_zp(nes), CpuRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            165 => {
                nes_load_bus(nes, nes_zp(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            166 => {
                nes_load_bus(nes, nes_zp(nes), CpuRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            167 => {
                nes_lax_bus(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            168 => {
                let cpu = &mut (*nes).nes_cpu;
                nes_transfer_register(&mut cpu.Y, &mut cpu.status, cpu.A, true);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            169 => {
                nes_load_bus(nes, nes_imm(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            170 => {
                let cpu = &mut (*nes).nes_cpu;
                nes_transfer_register(&mut cpu.X, &mut cpu.status, cpu.A, true);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            171 => {
                nes_lax_bus(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            172 => {
                nes_load_bus(nes, nes_abs(nes), CpuRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            173 => {
                nes_load_bus(nes, nes_abs(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            174 => {
                nes_load_bus(nes, nes_abs(nes), CpuRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            175 => {
                nes_lax_bus(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            176 => {
                nes_branch_if(
                    nes,
                    nes_rel(nes),
                    (*nes).nes_cpu.status.contains(CpuStatus::CARRY),
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            177 => {
                nes_load_bus(nes, nes_izy(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            179 => {
                nes_lax_bus(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            180 => {
                nes_load_bus(nes, nes_zpx(nes), CpuRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            181 => {
                nes_load_bus(nes, nes_zpx(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            182 => {
                nes_load_bus(nes, nes_zpy(nes), CpuRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            183 => {
                nes_lax_bus(nes, nes_zpy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            184 => {
                nes_set_flag(&mut (*nes).nes_cpu.status, CpuStatus::OVERFLOW, false);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            185 => {
                nes_load_bus(nes, nes_aby(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            186 => {
                let cpu = &mut (*nes).nes_cpu;
                nes_transfer_register(&mut cpu.X, &mut cpu.status, cpu.SP, true);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            187 => {
                nes_las(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            188 => {
                nes_load_bus(nes, nes_abx(nes), CpuRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            189 => {
                nes_load_bus(nes, nes_abx(nes), CpuRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            190 => {
                nes_load_bus(nes, nes_aby(nes), CpuRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            191 => {
                nes_lax_bus(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            192 => {
                nes_compare_bus(nes, nes_imm(nes), CompareRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            193 => {
                nes_compare_bus(nes, nes_izx(nes), CompareRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            194 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            195 => {
                nes_rmw_dcp(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            196 => {
                nes_compare_bus(nes, nes_zp(nes), CompareRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            197 => {
                nes_compare_bus(nes, nes_zp(nes), CompareRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            198 => {
                nes_increment_memory(nes, nes_zp(nes), IncrementOperation::Decrement);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            199 => {
                nes_rmw_dcp(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            200 => {
                nes_increment_register(
                    &mut (*nes).nes_cpu.Y,
                    &mut (*nes).nes_cpu.status,
                    IncrementOperation::Increment,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            201 => {
                nes_compare_bus(nes, nes_imm(nes), CompareRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            202 => {
                nes_increment_register(
                    &mut (*nes).nes_cpu.X,
                    &mut (*nes).nes_cpu.status,
                    IncrementOperation::Decrement,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            203 => {
                nes_axs(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            204 => {
                nes_compare_bus(nes, nes_abs(nes), CompareRegister::Y);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            205 => {
                nes_compare_bus(nes, nes_abs(nes), CompareRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            206 => {
                nes_increment_memory(nes, nes_abs(nes), IncrementOperation::Decrement);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            207 => {
                nes_rmw_dcp(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            208 => {
                nes_branch_if(
                    nes,
                    nes_rel(nes),
                    !(*nes).nes_cpu.status.contains(CpuStatus::ZERO),
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            209 => {
                nes_compare_bus(nes, nes_izy(nes), CompareRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            211 => {
                nes_rmw_dcp(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            212 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            213 => {
                nes_compare_bus(nes, nes_zpx(nes), CompareRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            214 => {
                nes_increment_memory(nes, nes_zpx(nes), IncrementOperation::Decrement);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            215 => {
                nes_rmw_dcp(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            216 => {
                nes_set_flag(&mut (*nes).nes_cpu.status, CpuStatus::DECIMAL, false);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            217 => {
                nes_compare_bus(nes, nes_aby(nes), CompareRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            218 => {
                nes_nop(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            219 => {
                nes_rmw_dcp(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            220 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            221 => {
                nes_compare_bus(nes, nes_abx(nes), CompareRegister::Accumulator);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            222 => {
                nes_increment_memory(nes, nes_abx2(nes), IncrementOperation::Decrement);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            223 => {
                nes_rmw_dcp(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            224 => {
                nes_compare_bus(nes, nes_imm(nes), CompareRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            225 => {
                nes_arithmetic_bus(nes, nes_izx(nes), ArithmeticOperation::Sbc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            226 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            227 => {
                nes_rmw_isc(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            228 => {
                nes_compare_bus(nes, nes_zp(nes), CompareRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            229 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut (*nes).nes_cpu;
                let mut bus = CpuRamBus { ram: &cpu.cpu_ram };
                nes_arithmetic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    ArithmeticOperation::Sbc,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            230 => {
                nes_increment_memory(nes, nes_zp(nes), IncrementOperation::Increment);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            231 => {
                nes_rmw_isc(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            232 => {
                nes_increment_register(
                    &mut (*nes).nes_cpu.X,
                    &mut (*nes).nes_cpu.status,
                    IncrementOperation::Increment,
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            233 => {
                let address = nes_imm(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Sbc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            234 => {
                nes_nop(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            235 => {
                let address = nes_imm(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Sbc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            236 => {
                nes_compare_bus(nes, nes_abs(nes), CompareRegister::X);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            237 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut (*nes).nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Sbc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            238 => {
                nes_increment_memory(nes, nes_abs(nes), IncrementOperation::Increment);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            239 => {
                nes_rmw_isc(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            240 => {
                nes_branch_if(
                    nes,
                    nes_rel(nes),
                    (*nes).nes_cpu.status.contains(CpuStatus::ZERO),
                );
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            241 => {
                nes_arithmetic_bus(nes, nes_izy(nes), ArithmeticOperation::Sbc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            243 => {
                nes_rmw_isc(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            244 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            245 => {
                nes_arithmetic_bus(nes, nes_zpx(nes), ArithmeticOperation::Sbc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            246 => {
                nes_increment_memory(nes, nes_zpx(nes), IncrementOperation::Increment);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            247 => {
                nes_rmw_isc(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            248 => {
                nes_set_flag(&mut (*nes).nes_cpu.status, CpuStatus::DECIMAL, true);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            249 => {
                nes_arithmetic_bus(nes, nes_aby(nes), ArithmeticOperation::Sbc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            250 => {
                nes_nop(nes, 0_u16);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            251 => {
                nes_rmw_isc(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            252 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            253 => {
                nes_arithmetic_bus(nes, nes_abx(nes), ArithmeticOperation::Sbc);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            254 => {
                nes_increment_memory(nes, nes_abx2(nes), IncrementOperation::Increment);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            255 => {
                nes_rmw_isc(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            2 | 18 | 34 | 50 | 66 | 82 | 98 | 114 | 146 | 178 | 210 | 242 | _ => {}
        }
        if (*nes).nes_cpu.opcode as i32 == 0x40_i32 {
            prev_I = (*nes).nes_cpu.status.contains(CpuStatus::INTERRUPT_DISABLE);
        }
        nes_mapper_cpu_tick(
            nes,
            ((*nes).nes_cpu.cycles as i32 - cpu_cycles_before as i32) as u16,
        );
        if (*nes).nes_cpu.irq_nmi != 0 {
            nes_nmi(nes);
            (*nes).nes_cpu.irq_nmi = 0_u8;
        }
        if (*nes).nes_cpu.irq_nmi_delay as i32 != 0 && {
            (*nes).nes_cpu.irq_nmi_delay = (*nes).nes_cpu.irq_nmi_delay.wrapping_sub(1);
            (*nes).nes_cpu.irq_nmi_delay as i32 == 0_i32
        } {
            (*nes).nes_cpu.irq_nmi = 1_u8;
        }
        if !prev_I
            && ((*nes).nes_cpu.irq_pending as i32 != 0 || nes_apu_irq_pending(nes) as i32 != 0)
        {
            let fresh1 = (*nes).nes_cpu.SP;
            (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
            #[cfg(test)]
            crate::cpu_test_bus::write_stack(fresh1, ((*nes).nes_cpu.PC as i32 >> 8_i32) as u8);
            (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh1)] =
                ((*nes).nes_cpu.PC as i32 >> 8_i32) as u8;
            let fresh2 = (*nes).nes_cpu.SP;
            (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
            #[cfg(test)]
            crate::cpu_test_bus::write_stack(fresh2, ((*nes).nes_cpu.PC as i32 & 0xff_i32) as u8);
            (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh2)] =
                ((*nes).nes_cpu.PC as i32 & 0xff_i32) as u8;
            (*nes).nes_cpu.status.set(CpuStatus::UNUSED, true);
            (*nes).nes_cpu.status.set(CpuStatus::BREAK, false);
            let fresh3 = (*nes).nes_cpu.SP;
            (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
            #[cfg(test)]
            crate::cpu_test_bus::write_stack(fresh3, (*nes).nes_cpu.status.bits());
            (*nes).nes_cpu.cpu_ram[0x100 + usize::from(fresh3)] = (*nes).nes_cpu.status.bits();
            (*nes)
                .nes_cpu
                .status
                .set(CpuStatus::INTERRUPT_DISABLE, true);
            (*nes).nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_IRQBRK as u16);
            (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 + 7_i32) as u16;
            nes_mapper_cpu_tick(nes, 7_u16);
        }
    }
    (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as i32 - ticks as i32) as u16;
}
