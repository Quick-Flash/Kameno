/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes::nes_timing_set_pal;
#[cfg(not(target_os = "none"))]
use crate::nes_apu::nes_apu_init;
#[cfg(not(target_os = "none"))]
use crate::nes_cpu::nes_cpu_init;
#[cfg(not(target_os = "none"))]
use crate::nes_default::{nes_free, nes_malloc, nes_memcmp, nes_memcpy, nes_memset};
#[cfg(not(target_os = "none"))]
use crate::nes_mapper::nes_load_mapper;
#[cfg(not(target_os = "none"))]
use crate::nes_ppu::nes_ppu_init;
use crate::nes_ppu::nes_ppu_screen_mirrors;
pub const NES_STREAM_ERR_READ: i32 = -3;
pub const NES_STREAM_ERR_SEEK: i32 = -2;
pub const NES_STREAM_ERR_NO_FILE: i32 = -1;
pub const NES_STREAM_OK: i32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_header_ines {
    pub identification: [u8; 4],
    pub prg_rom_size: u8,
    pub chr_rom_size: u8,
    pub c2rust_unnamed: C2RustUnnamed_55,
    pub c2rust_unnamed_0: C2RustUnnamed_54,
    pub prg_ram_size: u8,
    pub c2rust_unnamed_1: C2RustUnnamed_53,
    pub c2rust_unnamed_2: C2RustUnnamed_52,
    pub Reserved: [u8; 5],
}
macro_rules! byte_register {
    ($name:ident { $($getter:ident: $shift:literal, $mask:literal;)* }) => {
        #[derive(Copy, Clone, Default)]
        #[repr(transparent)]
        pub struct $name(pub u8);

        impl $name {
            $(
                #[inline(always)]
                pub const fn $getter(self) -> u8 {
                    (self.0 >> $shift) & $mask
                }
            )*
        }
    };
}

byte_register!(C2RustUnnamed_52 {
    tv_system_ex: 0, 0x03;
    prg_rom: 4, 0x01;
    board_conflicts: 5, 0x01;
});
byte_register!(C2RustUnnamed_53 { tv_system: 0, 0x01; });
byte_register!(C2RustUnnamed_54 {
    unisystem: 0, 0x01;
    playchoice_10: 1, 0x01;
    identifier: 2, 0x03;
    mapper_number_h: 4, 0x0f;
});
byte_register!(C2RustUnnamed_55 {
    mirroring: 0, 0x01;
    save: 1, 0x01;
    trainer: 2, 0x01;
    four_screen: 3, 0x01;
    mapper_number_l: 4, 0x0f;
});
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_header_nes2_t {
    pub identification: [u8; 4],
    pub prg_rom_size_l: u8,
    pub chr_rom_size_l: u8,
    pub c2rust_unnamed: C2RustUnnamed_65,
    pub c2rust_unnamed_0: C2RustUnnamed_64,
    pub c2rust_unnamed_1: C2RustUnnamed_63,
    pub c2rust_unnamed_2: C2RustUnnamed_62,
    pub c2rust_unnamed_3: C2RustUnnamed_61,
    pub c2rust_unnamed_4: C2RustUnnamed_60,
    pub c2rust_unnamed_5: C2RustUnnamed_59,
    pub c2rust_unnamed_6: C2RustUnnamed_58,
    pub c2rust_unnamed_7: C2RustUnnamed_57,
    pub c2rust_unnamed_8: C2RustUnnamed_56,
}
byte_register!(C2RustUnnamed_56 { expansion_device: 0, 0x3f; });
byte_register!(C2RustUnnamed_57 { miscellaneous_number: 0, 0x03; });
byte_register!(C2RustUnnamed_58 {
    ppu_type: 0, 0x0f;
    hardware_type: 4, 0x0f;
});
byte_register!(C2RustUnnamed_59 { timing_mode: 0, 0x03; });
byte_register!(C2RustUnnamed_60 {
    chr_ram_size_m: 0, 0x0f;
    chr_nvram_size_m: 4, 0x0f;
});
byte_register!(C2RustUnnamed_61 {
    prg_ram_size_m: 0, 0x0f;
    eeprom_size_m: 4, 0x0f;
});
byte_register!(C2RustUnnamed_62 {
    prg_rom_size_m: 0, 0x0f;
    chr_rom_size_m: 4, 0x0f;
});
byte_register!(C2RustUnnamed_63 {
    mapper_number_h: 0, 0x0f;
    submapper: 4, 0x0f;
});
byte_register!(C2RustUnnamed_64 {
    console_type: 0, 0x03;
    identifier: 2, 0x03;
    mapper_number_m: 4, 0x0f;
});
byte_register!(C2RustUnnamed_65 {
    mirroring: 0, 0x01;
    save: 1, 0x01;
    trainer: 2, 0x01;
    four_screen: 3, 0x01;
    mapper_number_l: 4, 0x0f;
});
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
pub struct nes_romdb_entry_t {
    pub crc32: u32,
    pub mapper: u16,
    pub vrc4d: u8,
    pub pal: u8,
    pub mirror: u8,
    pub mmc1_strict: u8,
    pub prg_ram: u8,
}
pub const SEEK_SET: i32 = 0_i32;
pub const SEEK_CUR: i32 = 1_i32;
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_PATH_MAX: i32 = 256_i32;
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const TRAINER_SIZE: i32 = 0x200_i32;
pub const PRG_ROM_UNIT_SIZE: i32 = 0x4000_i32;
pub const CHR_ROM_UNIT_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
pub const NES_ERROR: i32 = -(1_i32);
pub(crate) unsafe fn nes_rom_stream_error(mut nes: *const nes) -> i32 {
    return NES_STREAM_OK;
}
pub(crate) unsafe fn nes_crc32_update(mut crc: u32, mut data: *const u8, mut len: usize) -> u32 {
    let mut i: usize = 0_usize;
    while i < len {
        crc ^= *data.add(i) as u32;
        let mut j: i32 = 0_i32;
        while j < 8_i32 {
            crc = crc >> 1_u32 ^ 0xedb88320_u32 & -((crc & 1_u32) as i32) as u32;
            j += 1;
        }
        i = i.wrapping_add(1);
    }
    crc
}
pub(crate) unsafe fn nes_rom_apply_mirror_override(mut nes: *mut nes) {
    match (*nes).nes_rom.mirror_override as i32 {
        1 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
        2 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
        }
        3 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
        }
        4 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
        }
        _ => {}
    };
}
static mut romdb: [nes_romdb_entry_t; 37] = [
    nes_romdb_entry_t {
        crc32: 0x3f15d20d_u32,
        mapper: 153_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xf141525_u32,
        mapper: 33_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xba481dd8_u32,
        mapper: 0_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x4a9b9dc0_u32,
        mapper: 0_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x73298c87_u32,
        mapper: 37_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x5caa3e61_u32,
        mapper: 144_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xc247cc80_u32,
        mapper: 210_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x62dde924_u32,
        mapper: 199_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x9247c38d_u32,
        mapper: 119_u16,
        vrc4d: 0_u8,
        pal: 1_u8,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x91b4b1d7_u32,
        mapper: 66_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 1_u8,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xa713dd30_u32,
        mapper: 69_u16,
        vrc4d: 0_u8,
        pal: 1_u8,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x2c33161d_u32,
        mapper: 1_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 1_u8,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x69759626_u32,
        mapper: 0_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 1_u8,
    },
    nes_romdb_entry_t {
        crc32: 0xdbdd55d_u32,
        mapper: 25_u16,
        vrc4d: 1_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xddcfb058_u32,
        mapper: 121_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xb1d03104_u32,
        mapper: 11_u16,
        vrc4d: 0_u8,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x1357944_u32,
        mapper: 99_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x2019fe65_u32,
        mapper: 67_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x9ae2baa0_u32,
        mapper: 99_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x52c501d0_u32,
        mapper: 206_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x12012cd9_u32,
        mapper: 206_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0xc9ee15a7_u32,
        mapper: 3_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x283ad224_u32,
        mapper: 32_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x6175b9a0_u32,
        mapper: 235_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x4962c024_u32,
        mapper: 242_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0xc5e5c5b2_u32,
        mapper: 115_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x6e149729_u32,
        mapper: 189_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x54d98b79_u32,
        mapper: 241_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x6bc65d7e_u32,
        mapper: 140_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x44c20420_u32,
        mapper: 176_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x2c41438_u32,
        mapper: 176_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0xd98db53_u32,
        mapper: 114_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0xfb2b6b10_u32,
        mapper: 241_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0xb5e83c9a_u32,
        mapper: 177_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x7eb2c12_u32,
        mapper: 208_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x48239b42_u32,
        mapper: 4_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
    nes_romdb_entry_t {
        crc32: 0x8599d7a1_u32,
        mapper: 198_u16,
        vrc4d: 0_u8,
        pal: 0_u8,
        mirror: 0_u8,
        mmc1_strict: 0_u8,
        prg_ram: 0_u8,
    },
];
unsafe fn nes_romdb_lookup(mut nes: *mut nes) {
    if (*nes).nes_rom.prg_rom.is_null() {
        return;
    }
    let mut prg_len: usize =
        (PRG_ROM_UNIT_SIZE as usize).wrapping_mul((*nes).nes_rom.prg_rom_size as usize);
    let mut chr_len: usize =
        (CHR_ROM_UNIT_SIZE as usize).wrapping_mul((*nes).nes_rom.chr_rom_size as usize);
    let mut c: u32 = 0xffffffff_u32;
    c = nes_crc32_update(c, (*nes).nes_rom.prg_rom, prg_len);
    if chr_len > 0_usize && !(*nes).nes_rom.chr_rom.is_null() {
        c = nes_crc32_update(c, (*nes).nes_rom.chr_rom, chr_len);
    }
    let mut crc: u32 = c ^ 0xffffffff_u32;
    nes_romdb_apply(nes, crc);
}
pub(crate) unsafe fn nes_romdb_apply(nes: *mut nes, crc: u32) {
    (*nes).nes_rom.rom_crc = crc;
    let mut i: usize = 0_usize;
    while i
        < (::core::mem::size_of::<[nes_romdb_entry_t; 37]>() as usize)
            .wrapping_div(::core::mem::size_of::<nes_romdb_entry_t>() as usize)
    {
        if romdb[i].crc32 == crc {
            if romdb[i].pal != 0 {
                nes_timing_set_pal(nes);
            }
            (*nes).nes_rom.mapper_number = romdb[i].mapper;
            (*nes).nes_rom.vrc4d = romdb[i].vrc4d;
            (*nes).nes_rom.mirror_override = romdb[i].mirror;
            (*nes).nes_rom.mmc1_strict = romdb[i].mmc1_strict;
            (*nes).nes_rom.prg_ram = romdb[i].prg_ram;
            return;
        }
        i = i.wrapping_add(1);
    }
}
unsafe fn nes_rom_header_timing(nes: *mut nes, header: *const u8) -> i32 {
    // Legacy unsafe loaders already require a complete 16-byte header.
    let region = if *header.add(7) & 12 == 8 {
        *header.add(12) & 3
    } else {
        *header.add(9) & 1
    };
    if region == 3 {
        return NES_ERROR;
    }
    crate::nes::nes_timing_set_ntsc(nes);
    if region == 1 {
        crate::nes::nes_timing_set_pal(nes);
    }
    NES_OK
}
#[cfg(not(target_os = "none"))]
pub unsafe fn nes_load_rom(mut nes: *mut nes, mut nes_rom: *const u8) -> i32 {
    let mut nes_bin: *mut u8 = ::core::ptr::null_mut::<u8>();
    let mut current_block: u64;
    let mut nes_header_info: *mut nes_header_ines = nes_rom as *mut nes_header_ines;
    (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
    if !(*nes).nes_rom.sram.is_null() {
        nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        if !(nes_memcmp(
            &raw mut (*nes_header_info).identification as *mut u8 as *const (),
            b"NES\x1A\0" as *const u8 as *const (),
            4_usize,
        ) != 0)
            && nes_rom_header_timing(nes, nes_rom) == NES_OK
        {
            nes_bin = (nes_rom as *mut u8).add(::core::mem::size_of::<nes_header_ines>() as usize);
            if (*nes_header_info).c2rust_unnamed.trainer() != 0 {
                nes_bin = nes_bin.offset(TRAINER_SIZE as isize);
            }
            if (*nes_header_info).c2rust_unnamed_0.identifier() as i32 == 2_i32 {
                let mut nes2_header_info: *mut nes_header_nes2_t =
                    nes_header_info as *mut nes_header_nes2_t;
                (*nes).nes_rom.prg_rom_size =
                    (((*nes2_header_info).c2rust_unnamed_2.prg_rom_size_m() as i32) << 8_i32
                        & 0xf00_i32
                        | (*nes2_header_info).prg_rom_size_l as i32) as u16;
                (*nes).nes_rom.chr_rom_size =
                    (((*nes2_header_info).c2rust_unnamed_2.chr_rom_size_m() as i32) << 8_i32
                        & 0xf00_i32
                        | (*nes2_header_info).chr_rom_size_l as i32) as u16;
                (*nes).nes_rom.mapper_number =
                    (((*nes2_header_info).c2rust_unnamed_1.mapper_number_h() as i32) << 8_i32
                        & 0xf00_i32
                        | ((*nes2_header_info).c2rust_unnamed_0.mapper_number_m() as i32) << 4_i32
                            & 0xf0_i32
                        | (*nes2_header_info).c2rust_unnamed.mapper_number_l() as i32 & 0xf_i32)
                        as u16;
            } else {
                let mut ines_header_info: *mut nes_header_ines = nes_header_info;
                (*nes).nes_rom.prg_rom_size = (*ines_header_info).prg_rom_size as u16;
                (*nes).nes_rom.chr_rom_size = (*ines_header_info).chr_rom_size as u16;
                if (*ines_header_info).Reserved[1_usize] as i32
                    | (*ines_header_info).Reserved[2_usize] as i32
                    | (*ines_header_info).Reserved[3_usize] as i32
                    | (*ines_header_info).Reserved[4_usize] as i32
                    != 0
                {
                    (*nes).nes_rom.mapper_number =
                        (*ines_header_info).c2rust_unnamed.mapper_number_l() as u16;
                } else {
                    (*nes).nes_rom.mapper_number =
                        ((*ines_header_info).c2rust_unnamed.mapper_number_l() as i32
                            | ((*ines_header_info).c2rust_unnamed_0.mapper_number_h() as i32)
                                << 4_i32) as u16;
                }
            }
            (*nes).nes_rom.mirroring_type = (*nes_header_info).c2rust_unnamed.mirroring();
            (*nes).nes_rom.four_screen = (*nes_header_info).c2rust_unnamed.four_screen();
            (*nes).nes_rom.save_ram = (*nes_header_info).c2rust_unnamed.save();
            (*nes).nes_rom.prg_rom = nes_bin;
            nes_bin =
                nes_bin.offset((PRG_ROM_UNIT_SIZE * (*nes).nes_rom.prg_rom_size as i32) as isize);
            if (*nes).nes_rom.chr_rom_size != 0 {
                (*nes).nes_rom.chr_rom = nes_bin;
                current_block = 2232869372362427478;
            } else {
                (*nes).nes_rom.chr_rom = nes_malloc(CHR_ROM_UNIT_SIZE) as *mut u8;
                if (*nes).nes_rom.chr_rom.is_null() {
                    current_block = 15854362023722020321;
                } else {
                    nes_memset(
                        (*nes).nes_rom.chr_rom as *mut (),
                        0_i32,
                        CHR_ROM_UNIT_SIZE as usize,
                    );
                    current_block = 2232869372362427478;
                }
            }
            match current_block {
                15854362023722020321 => {}
                _ => {
                    nes_cpu_init(nes);
                    nes_romdb_lookup(nes);
                    nes_apu_init(nes);
                    nes_ppu_init(nes);
                    if nes_load_mapper(nes) != 0 {
                        return NES_ERROR;
                    }
                    (*nes)
                        .nes_mapper
                        .mapper_init
                        .expect("non-null function pointer")(nes);
                    nes_rom_apply_mirror_override(nes);
                    if (*nes_header_info).c2rust_unnamed.trainer() as i32 != 0
                        && !(*nes).nes_rom.sram.is_null()
                    {
                        nes_memcpy(
                            (*nes).nes_rom.sram.offset(0x1000_isize) as *mut (),
                            nes_rom.add(::core::mem::size_of::<nes_header_ines>() as usize)
                                as *const (),
                            TRAINER_SIZE as usize,
                        );
                    }
                    return NES_OK;
                }
            }
        }
    }
    if !nes.is_null() {
        nes_unload_rom(nes);
    }
    NES_ERROR
}
#[cfg(not(target_os = "none"))]
pub unsafe fn nes_unload_rom(mut nes: *mut nes) -> i32 {
    if (*nes).nes_mapper.mapper_deinit.is_some() {
        (*nes)
            .nes_mapper
            .mapper_deinit
            .expect("non-null function pointer")(nes);
    }
    if !(*nes).nes_rom.sram.is_null() {
        nes_free((*nes).nes_rom.sram as *mut ());
        (*nes).nes_rom.sram = ::core::ptr::null_mut::<u8>();
    }
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 && !(*nes).nes_rom.chr_rom.is_null() {
        nes_free((*nes).nes_rom.chr_rom as *mut ());
        (*nes).nes_rom.chr_rom = ::core::ptr::null_mut::<u8>();
    }
    NES_OK
}

#[cfg(test)]
mod region_tests {
    use super::*;
    use crate::nes;

    #[test]
    fn header_region_resets_context_and_rejects_dendy() {
        unsafe {
            let core = nes::nes_init();
            assert!(!core.is_null());
            let mut header = [0u8; 16];
            header[..4].copy_from_slice(b"NES\x1a");
            for (nes2, mode, expected_rate) in [
                (false, 1, 50),
                (true, 1, 50),
                (false, 0, 60),
                (true, 2, 60),
                (true, 0, 60),
            ] {
                header[7] = if nes2 { 8 } else { 0 };
                header[9] = if nes2 { 0 } else { mode };
                header[12] = if nes2 { mode } else { 0 };
                assert_eq!(nes_rom_header_timing(core, header.as_ptr()), NES_OK);
                assert_eq!((*core).timing.frame_rate, expected_rate);
                assert_eq!(
                    (*core).timing.samples_per_frame,
                    if expected_rate == 50 { 882 } else { 735 }
                );
            }
            header[7] = 8;
            header[12] = 3;
            assert_eq!(nes_rom_header_timing(core, header.as_ptr()), NES_ERROR);
            nes::nes_deinit(core);
        }
    }
}
