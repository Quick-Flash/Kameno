/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::nes_memset;
#[cfg(not(target_os = "none"))]
use crate::nes_default::{nes_free, nes_malloc};

#[cfg(not(target_os = "none"))]
use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper4_register_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub a12_high: u8,
    pub a12_low_cycles: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub prot_ram: *mut u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER4_PROTECT_RAM_SIZE: u32 = 2048_u32;
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_deinit")
)]
#[cfg(not(target_os = "none"))]
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    if !(*nes).owned_storage {
        let mapper_reg: *mut mapper4_register_t =
            (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
        if !mapper_reg.is_null() && !(*mapper_reg).prot_ram.is_null() {
            nes_free((*mapper_reg).prot_ram as *mut ());
            (*mapper_reg).prot_ram = ::core::ptr::null_mut::<u8>();
        }
        nes_free((*nes).nes_mapper.mapper_register);
        (*nes).nes_mapper.mapper_register = NULL;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_update_banks")
)]
unsafe fn mapper4_update_banks(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    let prg_mode = (*mapper_reg).bank_select & 0x40 != 0;
    let chr_mode = (*mapper_reg).bank_select & 0x80 != 0;
    let last_bank = (*mapper_reg).prg_bank_count.wrapping_sub(1);
    let second_last = (*mapper_reg).prg_bank_count.wrapping_sub(2);
    if !prg_mode {
        nes_load_prgrom_8k(
            nes,
            0_u8,
            u16::from((*mapper_reg).bank_values[6]) % (*mapper_reg).prg_bank_count,
        );
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from((*mapper_reg).bank_values[7]) % (*mapper_reg).prg_bank_count,
        );
        nes_load_prgrom_8k(nes, 2_u8, second_last);
        nes_load_prgrom_8k(nes, 3_u8, last_bank);
    } else {
        nes_load_prgrom_8k(nes, 0_u8, second_last);
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from((*mapper_reg).bank_values[7]) % (*mapper_reg).prg_bank_count,
        );
        nes_load_prgrom_8k(
            nes,
            2_u8,
            u16::from((*mapper_reg).bank_values[6]) % (*mapper_reg).prg_bank_count,
        );
        nes_load_prgrom_8k(nes, 3_u8, last_bank);
    }
    if (*nes).nes_rom.chr_rom_size == 0 {
        return;
    }
    let chr_bank_count = (*mapper_reg).chr_bank_count;
    if !chr_mode {
        nes_load_chrrom_1k(
            nes,
            0_u8,
            u16::from((*mapper_reg).bank_values[0] & 0xfe) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            1_u8,
            u16::from((*mapper_reg).bank_values[0] | 1) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            2_u8,
            u16::from((*mapper_reg).bank_values[1] & 0xfe) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            3_u8,
            u16::from((*mapper_reg).bank_values[1] | 1) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            4_u8,
            u16::from((*mapper_reg).bank_values[2]) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            5_u8,
            u16::from((*mapper_reg).bank_values[3]) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            6_u8,
            u16::from((*mapper_reg).bank_values[4]) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            7_u8,
            u16::from((*mapper_reg).bank_values[5]) % chr_bank_count,
        );
    } else {
        nes_load_chrrom_1k(
            nes,
            0_u8,
            u16::from((*mapper_reg).bank_values[2]) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            1_u8,
            u16::from((*mapper_reg).bank_values[3]) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            2_u8,
            u16::from((*mapper_reg).bank_values[4]) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            3_u8,
            u16::from((*mapper_reg).bank_values[5]) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            4_u8,
            u16::from((*mapper_reg).bank_values[0] & 0xfe) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            5_u8,
            u16::from((*mapper_reg).bank_values[0] | 1) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            6_u8,
            u16::from((*mapper_reg).bank_values[1] & 0xfe) % chr_bank_count,
        );
        nes_load_chrrom_1k(
            nes,
            7_u8,
            u16::from((*mapper_reg).bank_values[1] | 1) % chr_bank_count,
        );
    }
    if !(*mapper_reg).prot_ram.is_null() && (*mapper_reg).bank_values[1] == 0 && !chr_mode {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[2_usize] =
            (*mapper_reg).prot_ram;
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[3_usize] =
            (*mapper_reg).prot_ram.offset(1024_isize);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_init")
)]
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        #[cfg(not(target_os = "none"))]
        {
            (*nes).nes_mapper.mapper_register =
                nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper4_register_t>() as u16);
        }
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    (*mapper_reg).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    (*mapper_reg).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    (*mapper_reg).bank_select = 0_u8;
    (*mapper_reg).mirroring = 0_u8;
    (*mapper_reg).prg_ram_protect = 0_u8;
    (*mapper_reg).irq_latch = 0_u8;
    (*mapper_reg).irq_counter = 0_u8;
    (*mapper_reg).irq_reload = 0_u8;
    (*mapper_reg).irq_enabled = 0_u8;
    (*mapper_reg).a12_high = 0_u8;
    (*mapper_reg).a12_low_cycles = 3_u8;
    (*mapper_reg).prot_ram = ::core::ptr::null_mut::<u8>();
    let mut i: i32 = 0_i32;
    while i < 8_i32 {
        (*mapper_reg).bank_values[i as usize] = 0_u8;
        i += 1;
    }
    (*mapper_reg).bank_values[6_usize] = 0_u8;
    (*mapper_reg).bank_values[7_usize] = 1_u8;
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    #[cfg(not(target_os = "none"))]
    if !(*nes).owned_storage && (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    mapper4_update_banks(nes);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_apu_write")
)]
unsafe fn nes_mapper_apu_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    if address != 0x5010 {
        return;
    }
    if data == 0x8c && (*mapper_reg).prot_ram.is_null() {
        (*mapper_reg).prot_ram = if (*nes).owned_storage {
            (*nes).owned_protection_ram
        } else {
            #[cfg(not(target_os = "none"))]
            {
                nes_malloc(MAPPER4_PROTECT_RAM_SIZE as i32).cast::<u8>()
            }
            #[cfg(target_os = "none")]
            {
                return;
            }
        };
        if !(*mapper_reg).prot_ram.is_null() {
            nes_memset(
                (*mapper_reg).prot_ram as *mut (),
                0_i32,
                MAPPER4_PROTECT_RAM_SIZE as usize,
            );
            mapper4_update_banks(nes);
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_write")
)]
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    match address & 0xe001 {
        32768 => {
            (*mapper_reg).bank_select = data;
            mapper4_update_banks(nes);
        }
        32769 => {
            let reg = (*mapper_reg).bank_select & 0x07;
            (*mapper_reg).bank_values[usize::from(reg)] = data;
            mapper4_update_banks(nes);
        }
        40960 => {
            (*mapper_reg).mirroring = data & 1;
            if (*nes).nes_rom.four_screen == 0 {
                nes_ppu_screen_mirrors(
                    nes,
                    if (*mapper_reg).mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
            }
        }
        40961 => {
            (*mapper_reg).prg_ram_protect = data;
        }
        49152 => {
            (*mapper_reg).irq_latch = data;
        }
        49153 => {
            (*mapper_reg).irq_reload = 1_u8;
        }
        57344 => {
            (*mapper_reg).irq_enabled = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        57345 => {
            (*mapper_reg).irq_enabled = 1_u8;
        }
        _ => {}
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_clock_irq")
)]
unsafe fn mapper4_clock_irq(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    if (*mapper_reg).irq_counter == 0 || (*mapper_reg).irq_reload != 0 {
        (*mapper_reg).irq_counter = (*mapper_reg).irq_latch;
        (*mapper_reg).irq_reload = 0_u8;
    } else {
        (*mapper_reg).irq_counter = (*mapper_reg).irq_counter.wrapping_sub(1);
    }
    if (*mapper_reg).irq_counter == 0 && (*mapper_reg).irq_enabled != 0 {
        nes_cpu_irq(nes);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_hsync")
)]
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    if !(*nes).nes_ppu.mask.show_background() && !(*nes).nes_ppu.mask.show_sprites() {
        return;
    }
    mapper4_clock_irq(nes);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_cpu_clock")
)]
unsafe fn nes_mapper4_cpu_clock(mut nes: *mut nes, cycles: u16) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    if (*mapper_reg).a12_high == 0 {
        // Instruction-level cycle callback approximates the MMC3 eight-dot low filter.
        let low = (*mapper_reg).a12_low_cycles as u32 + cycles as u32;
        (*mapper_reg).a12_low_cycles = if low > 3 { 3 } else { low as u8 };
        if low >= 3 {
            // No further CPU clocks can change the saturated low filter.
            // The next A12 falling edge rearms this callback.
            (*nes).nes_mapper.mapper_cpu_clock = None;
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_ppu_address")
)]
pub(crate) unsafe fn nes_mapper4_ppu_address(mut nes: *mut nes, address: u16) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    let high = ((address & 0x1000) != 0) as u8;
    if high != 0 && (*mapper_reg).a12_high == 0 && (*mapper_reg).a12_low_cycles >= 3 {
        mapper4_clock_irq(nes);
    }
    if high == 0 && (*mapper_reg).a12_high != 0 {
        (*mapper_reg).a12_low_cycles = 0;
        (*nes).nes_mapper.mapper_cpu_clock = Some(nes_mapper4_cpu_clock);
    } else if high != 0 {
        // While A12 is high the CPU clock callback has no work.
        (*nes).nes_mapper.mapper_cpu_clock = None;
    }
    (*mapper_reg).a12_high = high;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_state_reapply")
)]
unsafe fn mapper4_state_reapply(mut nes: *mut nes) {
    mapper4_update_banks(nes);
    let state = &*(*nes)
        .nes_mapper
        .mapper_register
        .cast::<mapper4_register_t>();
    (*nes).nes_mapper.mapper_cpu_clock = if state.a12_high == 0 && state.a12_low_cycles < 3 {
        Some(nes_mapper4_cpu_clock)
    } else {
        None
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_init")
)]
pub unsafe fn nes_mapper4_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    #[cfg(not(target_os = "none"))]
    {
        (*nes).nes_mapper.mapper_deinit = Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    }
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper4_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper4_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
