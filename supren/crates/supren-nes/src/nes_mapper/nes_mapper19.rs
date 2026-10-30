/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::nes_apu_expansion_write;

use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_mapper19_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub nta: [u8; 4],
    pub chr_ram_enable: u8,
    pub sound_addr: u8,
    pub iram: [u8; 128],
    pub irq_enable: u8,
    pub irq_counter: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_N163: i32 = 3_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper19_update_prg(nes: &mut nes) {
    unsafe {
        let prg_count = nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8;
        nes_load_prgrom_8k(
            0_u8,
            u16::from(nes.nes_mapper.state.mapper19_ref().prg[0] % prg_count),
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            u16::from(nes.nes_mapper.state.mapper19_ref().prg[1] % prg_count),
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            u16::from(nes.nes_mapper.state.mapper19_ref().prg[2] % prg_count),
            nes,
        );
        nes_load_prgrom_8k(3_u8, u16::from(prg_count.wrapping_sub(1)), nes);
    }
}
unsafe fn mapper19_load_chr_bank(nes: &mut nes, slot: u8, bank: u8) {
    unsafe {
        let chr_count: u16 = (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        if bank >= 0xe0
            && (nes.nes_mapper.state.mapper19_ref().chr_ram_enable >> (slot >> 2)) & 1 == 0
            && (chr_count == 0 || u16::from(bank) >= chr_count)
        {
            nes.chr_offsets[slot as usize] = u32::from(bank & 1) * 1024;
            nes.nes_ppu.banks.pattern[slot as usize] = crate::nes::PpuPatternBank::Delegated;
        } else if chr_count > 0 {
            nes_load_chrrom_1k(slot, u16::from(bank) % chr_count, nes);
        }
    }
}
unsafe fn mapper19_update_chr(nes: &mut nes) {
    unsafe {
        let mut i: u8 = 0_u8;
        while i < 8 {
            mapper19_load_chr_bank(nes, i, nes.nes_mapper.state.mapper19_ref().chr[i as usize]);
            i = i.wrapping_add(1);
        }
    }
}
unsafe fn mapper19_load_nt_bank(nes: &mut nes, slot: u8, bank: u8) {
    if bank >= 0xe0 || nes.nes_rom.chr_rom_size == 0 {
        nes.nes_ppu.banks.nametable[slot as usize] = crate::nes::PpuNameBank::Vram(bank & 1);
    } else {
        let chr_count: u16 = (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        let offset = u32::from(u16::from(bank) % chr_count) * 1024;
        nes.nes_ppu.banks.nametable[slot as usize] = crate::nes::PpuNameBank::ChrRom(offset);
    }
}
unsafe fn mapper19_update_nt(nes: &mut nes) {
    unsafe {
        let mut i: u8 = 0_u8;
        while i < 4 {
            mapper19_load_nt_bank(nes, i, nes.nes_mapper.state.mapper19_ref().nta[i as usize]);
            i = i.wrapping_add(1);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper19() = nes_mapper19_t {
            prg: [0; 3],
            chr: [0; 8],
            nta: [0; 4],
            chr_ram_enable: 0,
            sound_addr: 0,
            iram: [0; 128],
            irq_enable: 0,
            irq_counter: 0,
        };
        nes.nes_mapper.state.mapper19().prg[0_usize] = 0_u8;
        nes.nes_mapper.state.mapper19().prg[1_usize] = 1_u8;
        nes.nes_mapper.state.mapper19().prg[2_usize] = 2_u8;
        let mut i = 0_u8;
        while i < 8 {
            nes.nes_mapper.state.mapper19().chr[usize::from(i)] = i;
            i += 1;
        }
        if nes.nes_rom.mirroring_type != 0 {
            nes.nes_mapper.state.mapper19().nta[0_usize] = 0xe0_u8;
            nes.nes_mapper.state.mapper19().nta[1_usize] = 0xe1_u8;
            nes.nes_mapper.state.mapper19().nta[2_usize] = 0xe0_u8;
            nes.nes_mapper.state.mapper19().nta[3_usize] = 0xe1_u8;
        } else {
            nes.nes_mapper.state.mapper19().nta[0_usize] = 0xe0_u8;
            nes.nes_mapper.state.mapper19().nta[1_usize] = 0xe0_u8;
            nes.nes_mapper.state.mapper19().nta[2_usize] = 0xe1_u8;
            nes.nes_mapper.state.mapper19().nta[3_usize] = 0xe1_u8;
        }
        mapper19_update_prg(nes);
        mapper19_update_chr(nes);
        mapper19_update_nt(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let reg = address & 0xf800;
        nes_apu_expansion_write(nes, address, data);
        if (0x8000..=0xb800).contains(&reg) {
            let slot = ((reg - 0x8000) >> 11) as u8;
            nes.nes_mapper.state.mapper19().chr[slot as usize] = data;
            mapper19_load_chr_bank(nes, slot, data);
            return;
        }
        match reg {
            49152 | 51200 | 53248 | 55296 => {
                let slot_0 = ((reg - 0xc000) >> 11) as u8;
                nes.nes_mapper.state.mapper19().nta[slot_0 as usize] = data;
                mapper19_load_nt_bank(nes, slot_0, data);
            }
            57344 => {
                nes.nes_mapper.state.mapper19().prg[0_usize] = (data as u32 & 0x3f_u32) as u8;
                mapper19_update_prg(nes);
            }
            59392 => {
                nes.nes_mapper.state.mapper19().prg[1_usize] = (data as u32 & 0x3f_u32) as u8;
                nes.nes_mapper.state.mapper19().chr_ram_enable = data >> 6;
                mapper19_update_prg(nes);
                mapper19_update_chr(nes);
            }
            61440 => {
                nes.nes_mapper.state.mapper19().prg[2_usize] = (data as u32 & 0x3f_u32) as u8;
                mapper19_update_prg(nes);
            }
            63488 => {
                nes.nes_mapper.state.mapper19().sound_addr = data;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        nes_apu_expansion_write(nes, address, data);
        match address as u32 & 0xf800_u32 {
            18432 => {
                {
                    let m = nes.nes_mapper.state.mapper19();
                    m.iram[(m.sound_addr as u32 & 0x7f_u32) as usize] = data;
                }
                if nes.nes_mapper.state.mapper19_ref().sound_addr as u32 & 0x80_u32 != 0 {
                    nes.nes_mapper.state.mapper19().sound_addr =
                        (nes.nes_mapper.state.mapper19().sound_addr as u32 & 0x80_u32
                            | (nes.nes_mapper.state.mapper19().sound_addr as u32)
                                .wrapping_add(1_u32)
                                & 0x7f_u32) as u8;
                }
            }
            20480 => {
                nes.nes_mapper.state.mapper19().irq_counter =
                    (nes.nes_mapper.state.mapper19().irq_counter & 0x7f00) | u16::from(data);
                nes.nes_cpu.irq_pending = 0_u8;
            }
            22528 => {
                nes.nes_mapper.state.mapper19().irq_counter =
                    (nes.nes_mapper.state.mapper19().irq_counter & 0x00ff)
                        | (u16::from(data & 0x7f) << 8);
                nes.nes_mapper.state.mapper19().irq_enable = (data as u32 & 0x80_u32) as u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        match address as u32 & 0xf800_u32 {
            18432 => {
                let data: u8 = nes.nes_mapper.state.mapper19_ref().iram
                    [(nes.nes_mapper.state.mapper19_ref().sound_addr as u32 & 0x7f_u32) as usize];
                if nes.nes_mapper.state.mapper19_ref().sound_addr as u32 & 0x80_u32 != 0 {
                    nes.nes_mapper.state.mapper19().sound_addr =
                        (nes.nes_mapper.state.mapper19().sound_addr as u32 & 0x80_u32
                            | (nes.nes_mapper.state.mapper19().sound_addr as u32)
                                .wrapping_add(1_u32)
                                & 0x7f_u32) as u8;
                }
                data
            }
            20480 => nes.nes_mapper.state.mapper19_ref().irq_counter as u8,
            22528 => {
                (nes.nes_mapper.state.mapper19_ref().irq_counter >> 8) as u8
                    | nes.nes_mapper.state.mapper19_ref().irq_enable
            }
            _ => 0_u8,
        }
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper19_ref().irq_enable == 0 {
            return;
        }
        if 0x7fff_u16 - (nes.nes_mapper.state.mapper19_ref().irq_counter & 0x7fff) <= cycles {
            nes.nes_mapper.state.mapper19().irq_counter = 0x7fff_u16;
            nes.nes_mapper.state.mapper19().irq_enable = 0_u8;
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper19().irq_counter = nes
                .nes_mapper
                .state
                .mapper19()
                .irq_counter
                .wrapping_add(cycles)
                & 0x7fff;
        };
    }
}
pub(crate) unsafe fn mapper19_state_reapply(nes: &mut nes) {
    unsafe {
        mapper19_update_prg(nes);
        mapper19_update_chr(nes);
        mapper19_update_nt(nes);
    }
}
pub unsafe fn nes_mapper19_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M19Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M19Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M19Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M19ReadApu);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M19CpuClock);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M19StateReapply);
    nes.nes_mapper.mapper_audio = NES_APU_EXP_N163 as u8;
    NES_OK
}
