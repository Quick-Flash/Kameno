/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::nes_apu_expansion_write;

use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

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
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_N163: i32 = 3_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper19_update_prg(mut nes: *mut nes) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let prg_count = (*nes).nes_rom.prg_rom_size.wrapping_mul(2) as u8;
    nes_load_prgrom_8k(nes, 0_u8, u16::from((*m).prg[0] % prg_count));
    nes_load_prgrom_8k(nes, 1_u8, u16::from((*m).prg[1] % prg_count));
    nes_load_prgrom_8k(nes, 2_u8, u16::from((*m).prg[2] % prg_count));
    nes_load_prgrom_8k(nes, 3_u8, u16::from(prg_count.wrapping_sub(1)));
}
unsafe fn mapper19_load_chr_bank(mut nes: *mut nes, mut slot: u8, mut bank: u8) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let mut chr_count: u16 = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    if bank >= 0xe0
        && ((*m).chr_ram_enable >> (slot >> 2)) & 1 == 0
        && (chr_count == 0 || u16::from(bank) >= chr_count)
    {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot as usize] =
            &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024])
                .offset((bank as u32 & 0x1_u32) as isize) as *mut u8;
    } else if chr_count > 0 {
        nes_load_chrrom_1k(nes, slot, u16::from(bank) % chr_count);
    }
}
unsafe fn mapper19_update_chr(mut nes: *mut nes) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let mut i: u8 = 0_u8;
    while i < 8 {
        mapper19_load_chr_bank(nes, i, (*m).chr[i as usize]);
        i = i.wrapping_add(1);
    }
}
unsafe fn mapper19_load_nt_bank(mut nes: *mut nes, mut slot: u8, mut bank: u8) {
    if bank >= 0xe0 || (*nes).nes_rom.chr_rom_size == 0 {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[slot as usize] =
            &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024])
                .offset((bank as u32 & 0x1_u32) as isize) as *mut u8;
    } else {
        let mut chr_count: u16 = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[slot as usize] = (*nes)
            .nes_rom
            .chr_rom
            .offset(usize::from(u16::from(bank) % chr_count).wrapping_mul(1024) as isize);
    }
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[slot as usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[slot as usize];
}
unsafe fn mapper19_update_nt(mut nes: *mut nes) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let mut i: u8 = 0_u8;
    while i < 4 {
        mapper19_load_nt_bank(nes, i, (*m).nta[i as usize]);
        i = i.wrapping_add(1);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper19_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper19_t>() as usize,
    );
    (*m).prg[0_usize] = 0_u8;
    (*m).prg[1_usize] = 1_u8;
    (*m).prg[2_usize] = 2_u8;
    let mut i = 0_u8;
    while i < 8 {
        (*m).chr[usize::from(i)] = i;
        i += 1;
    }
    if (*nes).nes_rom.mirroring_type != 0 {
        (*m).nta[0_usize] = 0xe0_u8;
        (*m).nta[1_usize] = 0xe1_u8;
        (*m).nta[2_usize] = 0xe0_u8;
        (*m).nta[3_usize] = 0xe1_u8;
    } else {
        (*m).nta[0_usize] = 0xe0_u8;
        (*m).nta[1_usize] = 0xe0_u8;
        (*m).nta[2_usize] = 0xe1_u8;
        (*m).nta[3_usize] = 0xe1_u8;
    }
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    mapper19_update_prg(nes);
    mapper19_update_chr(nes);
    mapper19_update_nt(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let reg = address & 0xf800;
    nes_apu_expansion_write(nes, address, data);
    if (0x8000..=0xb800).contains(&reg) {
        let slot = ((reg - 0x8000) >> 11) as u8;
        (*m).chr[slot as usize] = data;
        mapper19_load_chr_bank(nes, slot, data);
        return;
    }
    match reg {
        49152 | 51200 | 53248 | 55296 => {
            let slot_0 = ((reg - 0xc000) >> 11) as u8;
            (*m).nta[slot_0 as usize] = data;
            mapper19_load_nt_bank(nes, slot_0, data);
        }
        57344 => {
            (*m).prg[0_usize] = (data as u32 & 0x3f_u32) as u8;
            mapper19_update_prg(nes);
        }
        59392 => {
            (*m).prg[1_usize] = (data as u32 & 0x3f_u32) as u8;
            (*m).chr_ram_enable = data >> 6;
            mapper19_update_prg(nes);
            mapper19_update_chr(nes);
        }
        61440 => {
            (*m).prg[2_usize] = (data as u32 & 0x3f_u32) as u8;
            mapper19_update_prg(nes);
        }
        63488 => {
            (*m).sound_addr = data;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    nes_apu_expansion_write(nes, address, data);
    match address as u32 & 0xf800_u32 {
        18432 => {
            (*m).iram[((*m).sound_addr as u32 & 0x7f_u32) as usize] = data;
            if (*m).sound_addr as u32 & 0x80_u32 != 0 {
                (*m).sound_addr = ((*m).sound_addr as u32 & 0x80_u32
                    | ((*m).sound_addr as u32).wrapping_add(1_u32) & 0x7f_u32)
                    as u8;
            }
        }
        20480 => {
            (*m).irq_counter = ((*m).irq_counter & 0x7f00) | u16::from(data);
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        22528 => {
            (*m).irq_counter = ((*m).irq_counter & 0x00ff) | (u16::from(data & 0x7f) << 8);
            (*m).irq_enable = (data as u32 & 0x80_u32) as u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    match address as u32 & 0xf800_u32 {
        18432 => {
            let mut data: u8 = (*m).iram[((*m).sound_addr as u32 & 0x7f_u32) as usize];
            if (*m).sound_addr as u32 & 0x80_u32 != 0 {
                (*m).sound_addr = ((*m).sound_addr as u32 & 0x80_u32
                    | ((*m).sound_addr as u32).wrapping_add(1_u32) & 0x7f_u32)
                    as u8;
            }
            return data;
        }
        20480 => return (*m).irq_counter as u8,
        22528 => {
            return ((*m).irq_counter >> 8) as u8 | (*m).irq_enable;
        }
        _ => 0_u8,
    }
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    if (*m).irq_enable == 0 {
        return;
    }
    if 0x7fff_u16 - ((*m).irq_counter & 0x7fff) <= cycles {
        (*m).irq_counter = 0x7fff_u16;
        (*m).irq_enable = 0_u8;
        nes_cpu_irq(nes);
    } else {
        (*m).irq_counter = (*m).irq_counter.wrapping_add(cycles) & 0x7fff;
    };
}
unsafe fn mapper19_state_reapply(mut nes: *mut nes) {
    mapper19_update_prg(nes);
    mapper19_update_chr(nes);
    mapper19_update_nt(nes);
}
pub unsafe fn nes_mapper19_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_apu = Some(nes_mapper_read_apu as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper19_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_N163 as u8;
    NES_OK
}
