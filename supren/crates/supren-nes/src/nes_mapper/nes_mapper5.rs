/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::{nes_apu_expansion_read, nes_apu_expansion_write};

use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper5_register_t {
    pub prg_mode: u8,
    pub chr_mode: u8,
    pub prg_ram_protect1: u8,
    pub prg_ram_protect2: u8,
    pub exram_mode: u8,
    pub nametable_mapping: u8,
    pub fill_tile: u8,
    pub fill_attr: u8,
    pub prg_bank: [u8; 5],
    pub chr_bank_spr: [u8; 8],
    pub chr_bank_bg: [u8; 4],
    pub chr_hi: u8,
    pub irq_target: u8,
    pub irq_enabled: u8,
    pub irq_pending: u8,
    pub in_frame: u8,
    pub scanline_counter: u8,
    pub mul_a: u8,
    pub mul_b: u8,
    pub last_chr_write: u8,
    pub last_chr_render: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub exram: [u8; 1024],
    pub fill_nt: [u8; 1024],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_MMC5: i32 = 4_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
    (*nes).nes_mapper.mapper_exram = ::core::ptr::null_mut::<u8>();
    (*nes).nes_mapper.mapper_chr_hi = 0_u8;
}
unsafe fn mapper5_update_fill_nt(mut mapper_reg: *mut mapper5_register_t) {
    let fill_tile = (*mapper_reg).fill_tile;
    let attr = (*mapper_reg).fill_attr & 3;
    let attr = attr | (attr << 2) | (attr << 4) | (attr << 6);
    let fill_nt = &mut (*mapper_reg).fill_nt;
    fill_nt[..960].fill(fill_tile);
    fill_nt[960..].fill(attr);
}
unsafe fn mapper5_update_nametables(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut i = 0_usize;
    while i < 4 {
        let sel = ((*mapper_reg).nametable_mapping >> (i * 2)) & 3;
        match sel {
            0 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(0_isize)
                        as *mut u8;
            }
            1 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(1_isize)
                        as *mut u8;
            }
            2 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i] =
                    &raw mut (*mapper_reg).exram as *mut u8;
            }
            3 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i] =
                    &raw mut (*mapper_reg).fill_nt as *mut u8;
            }
            _ => {}
        }
        (*nes)
            .nes_ppu
            .c2rust_unnamed_7
            .c2rust_unnamed
            .name_table_mirrors[i] = (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i];
        i += 1;
    }
}
unsafe fn mapper5_update_prg(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let count = if (*mapper_reg).prg_bank_count == 0 {
        1_u16
    } else {
        u16::from((*mapper_reg).prg_bank_count)
    };
    match (*mapper_reg).prg_mode {
        0 => {
            let bank = u16::from((*mapper_reg).prg_bank[4] & 0x7c);
            nes_load_prgrom_8k(nes, 0, bank % count);
            nes_load_prgrom_8k(nes, 1, (bank + 1) % count);
            nes_load_prgrom_8k(nes, 2, (bank + 2) % count);
            nes_load_prgrom_8k(nes, 3, (bank + 3) % count);
        }
        1 => {
            if (*mapper_reg).prg_bank[2] & 0x80 != 0 {
                let bank = u16::from((*mapper_reg).prg_bank[2] & 0x7e);
                nes_load_prgrom_8k(nes, 0, bank % count);
                nes_load_prgrom_8k(nes, 1, (bank + 1) % count);
            }
            let bank = u16::from((*mapper_reg).prg_bank[4] & 0x7e);
            nes_load_prgrom_8k(nes, 2, bank % count);
            nes_load_prgrom_8k(nes, 3, (bank + 1) % count);
        }
        2 => {
            if (*mapper_reg).prg_bank[2] & 0x80 != 0 {
                let bank = u16::from((*mapper_reg).prg_bank[2] & 0x7e);
                nes_load_prgrom_8k(nes, 0, bank % count);
                nes_load_prgrom_8k(nes, 1, (bank + 1) % count);
            }
            if (*mapper_reg).prg_bank[3] & 0x80 != 0 {
                nes_load_prgrom_8k(nes, 2, u16::from((*mapper_reg).prg_bank[3] & 0x7f) % count);
            }
            nes_load_prgrom_8k(nes, 3, u16::from((*mapper_reg).prg_bank[4] & 0x7f) % count);
        }
        3 => {
            for i in 0_u8..4 {
                let reg = (*mapper_reg).prg_bank[usize::from(i) + 1];
                if i == 3 || reg & 0x80 != 0 {
                    nes_load_prgrom_8k(nes, i, u16::from(reg & 0x7f) % count);
                }
            }
        }
        _ => {}
    };
}
unsafe fn mapper5_apply_chr_sprite(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let count = u16::from((*mapper_reg).chr_bank_count);
    if count == 0 {
        return;
    }
    match (*mapper_reg).chr_mode {
        0 => {
            let base = (*mapper_reg).chr_bank_spr[7].wrapping_mul(8);
            for i in 0_u8..8 {
                let bank = (u16::from(base) + u16::from(i)) % count;
                nes_load_chrrom_1k(nes, i, bank);
            }
        }
        1 => {
            let base0 = (*mapper_reg).chr_bank_spr[3].wrapping_mul(4);
            let base1 = (*mapper_reg).chr_bank_spr[7].wrapping_mul(4);
            for i in 0_u8..4 {
                let offset = u16::from(i);
                nes_load_chrrom_1k(nes, i, (u16::from(base0) + offset) % count);
                nes_load_chrrom_1k(nes, i + 4, (u16::from(base1) + offset) % count);
            }
        }
        2 => {
            for pair in 0_u8..4 {
                let base = (*mapper_reg).chr_bank_spr[usize::from(pair) * 2 + 1].wrapping_mul(2);
                let first_slot = pair * 2;
                nes_load_chrrom_1k(nes, first_slot, u16::from(base) % count);
                nes_load_chrrom_1k(nes, first_slot + 1, (u16::from(base) + 1) % count);
            }
        }
        3 => {
            for i in 0_u8..8 {
                let bank = u16::from((*mapper_reg).chr_bank_spr[usize::from(i)]) % count;
                nes_load_chrrom_1k(nes, i, bank);
            }
        }
        _ => {}
    };
}
unsafe fn mapper5_apply_chr_bg(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let count = u16::from((*mapper_reg).chr_bank_count);
    if count == 0 {
        return;
    }
    match (*mapper_reg).chr_mode {
        0 => {
            let base = (*mapper_reg).chr_bank_bg[3].wrapping_mul(8);
            for i in 0_u8..8 {
                let bank = (u16::from(base) + u16::from(i)) % count;
                nes_load_chrrom_1k(nes, i, bank);
            }
        }
        1 => {
            let base = (*mapper_reg).chr_bank_bg[3].wrapping_mul(4);
            for i in 0_u8..4 {
                let bank = (u16::from(base) + u16::from(i)) % count;
                nes_load_chrrom_1k(nes, i, bank);
                nes_load_chrrom_1k(nes, i + 4, bank);
            }
        }
        2 => {
            let base0 = (*mapper_reg).chr_bank_bg[1].wrapping_mul(2);
            let base1 = (*mapper_reg).chr_bank_bg[3].wrapping_mul(2);
            nes_load_chrrom_1k(nes, 0, u16::from(base0) % count);
            nes_load_chrrom_1k(nes, 1, (u16::from(base0) + 1) % count);
            nes_load_chrrom_1k(nes, 2, u16::from(base1) % count);
            nes_load_chrrom_1k(nes, 3, (u16::from(base1) + 1) % count);
            nes_load_chrrom_1k(nes, 4, u16::from(base0) % count);
            nes_load_chrrom_1k(nes, 5, (u16::from(base0) + 1) % count);
            nes_load_chrrom_1k(nes, 6, u16::from(base1) % count);
            nes_load_chrrom_1k(nes, 7, (u16::from(base1) + 1) % count);
        }
        3 => {
            for i in 0_u8..4 {
                let bank = u16::from((*mapper_reg).chr_bank_bg[usize::from(i)]) % count;
                nes_load_chrrom_1k(nes, i, bank);
                nes_load_chrrom_1k(nes, i + 4, bank);
            }
        }
        _ => {}
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper5_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    nes_memset(
        mapper_reg as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper5_register_t>() as usize,
    );
    (*mapper_reg).prg_bank_count = (*nes).nes_rom.prg_rom_size.wrapping_mul(2) as u8;
    let chr_count = (*nes).nes_rom.chr_rom_size.wrapping_mul(8);
    (*mapper_reg).chr_bank_count = chr_count.min(u16::from(u8::MAX)) as u8;
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    (*mapper_reg).prg_mode = 3_u8;
    (*mapper_reg).prg_bank[4_usize] = 0xff_u8;
    (*mapper_reg).prg_bank[3_usize] = 0xff_u8;
    (*mapper_reg).prg_bank[2_usize] = 0xff_u8;
    (*mapper_reg).prg_bank[1_usize] = 0x80_u8;
    (*mapper_reg).chr_mode = 0_u8;
    (*mapper_reg).last_chr_render = 0xff_u8;
    if (*nes).nes_rom.mirroring_type != 0 {
        (*mapper_reg).nametable_mapping = 0x44_u8;
    } else {
        (*mapper_reg).nametable_mapping = 0x50_u8;
    }
    mapper5_update_fill_nt(mapper_reg);
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper5_update_prg(nes);
    mapper5_apply_chr_sprite(nes);
    mapper5_update_nametables(nes);
    (*nes).nes_mapper.mapper_exram = if (*mapper_reg).exram_mode == 1 {
        &raw mut (*mapper_reg).exram as *mut u8
    } else {
        ::core::ptr::null_mut::<u8>()
    };
    (*nes).nes_mapper.mapper_chr_hi = (*mapper_reg).chr_hi;
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if address <= 0x5015 {
        nes_apu_expansion_write(nes, address, data);
    }
    if (0x5c00..=0x5fff).contains(&address) {
        if (*mapper_reg).exram_mode <= 2 {
            (*mapper_reg).exram[usize::from(address & 0x03ff)] = data;
        }
        return;
    }
    match address {
        20736 => {
            (*mapper_reg).prg_mode = data & 3;
            mapper5_update_prg(nes);
        }
        20737 => {
            (*mapper_reg).chr_mode = data & 3;
            (*mapper_reg).last_chr_render = 0xff_u8;
            if (*mapper_reg).last_chr_write == 0 {
                mapper5_apply_chr_sprite(nes);
            } else {
                mapper5_apply_chr_bg(nes);
            }
        }
        20738 => {
            (*mapper_reg).prg_ram_protect1 = data & 3;
        }
        20739 => {
            (*mapper_reg).prg_ram_protect2 = data & 3;
        }
        20740 => {
            (*mapper_reg).exram_mode = data & 3;
            (*nes).nes_mapper.mapper_exram = if (*mapper_reg).exram_mode == 1 {
                &raw mut (*mapper_reg).exram as *mut u8
            } else {
                ::core::ptr::null_mut::<u8>()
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
            (*mapper_reg).fill_attr = data & 3;
            mapper5_update_fill_nt(mapper_reg);
        }
        20755 => {
            (*mapper_reg).prg_bank[0_usize] = data;
        }
        20756..=20759 => {
            (*mapper_reg).prg_bank[usize::from(address - 0x5113)] = data;
            mapper5_update_prg(nes);
        }
        20768..=20775 => {
            (*mapper_reg).chr_bank_spr[usize::from(address - 0x5120)] = data;
            (*mapper_reg).last_chr_write = 0_u8;
            (*mapper_reg).last_chr_render = 0xff_u8;
            mapper5_apply_chr_sprite(nes);
        }
        20776..=20779 => {
            (*mapper_reg).chr_bank_bg[usize::from(address - 0x5128)] = data;
            (*mapper_reg).last_chr_write = 1_u8;
            (*mapper_reg).last_chr_render = 0xff_u8;
            mapper5_apply_chr_bg(nes);
        }
        20784 => {
            (*mapper_reg).chr_hi = data & 3;
            (*nes).nes_mapper.mapper_chr_hi = data & 3;
        }
        20995 => {
            (*mapper_reg).irq_target = data;
        }
        20996 => {
            (*mapper_reg).irq_enabled = data & 0x80;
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
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if address as u32 == 0x5010_u32 || address as u32 == 0x5015_u32 {
        return nes_apu_expansion_read(nes, address);
    }
    if (0x5c00..=0x5fff).contains(&address) {
        return (*mapper_reg).exram[usize::from(address & 0x03ff)];
    }
    match address {
        20996 => {
            let mut result: u8 = 0_u8;
            if (*mapper_reg).irq_pending != 0 {
                result |= 0x80;
            }
            if (*mapper_reg).in_frame != 0 {
                result |= 0x40;
            }
            (*mapper_reg).irq_pending = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
            return result;
        }
        20997 => {
            let product = u16::from((*mapper_reg).mul_a) * u16::from((*mapper_reg).mul_b);
            return product.to_le_bytes()[0];
        }
        20998 => {
            let product = u16::from((*mapper_reg).mul_a) * u16::from((*mapper_reg).mul_b);
            return product.to_be_bytes()[0];
        }
        _ => {}
    }
    0_u8
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if !(*nes).nes_ppu.mask.show_background() && !(*nes).nes_ppu.mask.show_sprites() {
        (*mapper_reg).in_frame = 0_u8;
        (*mapper_reg).scanline_counter = 0_u8;
        return;
    }
    (*mapper_reg).in_frame = 1_u8;
    if (*mapper_reg).scanline_counter == (*mapper_reg).irq_target {
        (*mapper_reg).irq_pending = 1_u8;
        if (*mapper_reg).irq_enabled != 0 {
            nes_cpu_irq(nes);
        }
    }
    (*mapper_reg).scanline_counter = (*mapper_reg).scanline_counter.wrapping_add(1);
}
unsafe fn nes_mapper_vsync(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    (*mapper_reg).in_frame = 0_u8;
    (*mapper_reg).scanline_counter = 0_u8;
}
unsafe fn nes_mapper_render_screen(mut nes: *mut nes, mut mode: u8) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if (*mapper_reg).chr_bank_count == 0 {
        return;
    }
    if (*mapper_reg).last_chr_render == mode {
        return;
    }
    (*mapper_reg).last_chr_render = mode;
    if mode != 0 {
        mapper5_apply_chr_bg(nes);
    } else {
        mapper5_apply_chr_sprite(nes);
    };
}
unsafe fn mapper5_state_reapply(mut nes: *mut nes) {
    mapper5_update_nametables(nes);
    mapper5_update_prg(nes);
}
pub unsafe fn nes_mapper5_init(mut nes: *mut nes) -> i32 {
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
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_vsync =
        Some(nes_mapper_vsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_render_screen =
        Some(nes_mapper_render_screen as unsafe fn(*mut nes, u8) -> ())
            as Option<unsafe fn(*mut nes, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper5_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_MMC5 as u8;
    NES_OK
}
