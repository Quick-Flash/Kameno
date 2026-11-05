/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes::nes_timing_set_pal;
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
pub const NES_PATH_MAX: i32 = 256_i32;
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const TRAINER_SIZE: i32 = 0x200_i32;
pub const PRG_ROM_UNIT_SIZE: i32 = 0x4000_i32;
pub const CHR_ROM_UNIT_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
pub const NES_ERROR: i32 = -(1_i32);
pub(crate) fn nes_crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for byte in data {
        crc ^= *byte as u32;
        let mut j: i32 = 0_i32;
        while j < 8_i32 {
            crc = crc >> 1_u32 ^ 0xedb88320_u32 & -((crc & 1_u32) as i32) as u32;
            j += 1;
        }
    }
    crc
}

/// Read one byte of PRG ROM through the host, or `None` past the end of the
/// PRG ROM or without a host.
#[cfg(feature = "mapper-all")]
pub(crate) fn nes_prg_rom_byte(nes: &crate::nes::nes, offset: usize) -> Option<u8> {
    let total_len = usize::from(nes.nes_rom.prg_rom_size) * 16 * 1024;
    if offset >= total_len {
        return None;
    }
    let host = nes.bus.host?;
    Some(host.prg_read(nes.bus.prg_base.wrapping_add(offset as u32)))
}

/// Borrow a checked range from the legacy loader's owned PRG image.
#[cfg(not(target_os = "none"))]
pub(crate) fn nes_prg_rom_slice_from<'a>(
    rom_image: &'a [u8],
    rom_info: &crate::nes::nes_rom_info,
    offset: usize,
    range_len: usize,
) -> Option<&'a [u8]> {
    let total_len = usize::from(rom_info.prg_rom_size).checked_mul(16 * 1024)?;
    if offset.checked_add(range_len)? > total_len {
        return None;
    }
    let start = usize::try_from(rom_info.prg_rom_offset)
        .ok()?
        .checked_add(offset)?;
    rom_image.get(start..start.checked_add(range_len)?)
}

/// Read both planes for one row from legacy ROM or inline RAM storage.
pub(crate) fn nes_chr_rom_row(nes: &crate::nes::nes, offset: usize) -> Option<(u8, u8)> {
    #[cfg(not(target_os = "none"))]
    {
        let rom_info = &nes.nes_rom;
        let pages = usize::from(rom_info.chr_rom_size).max(1);
        let total_len = pages.checked_mul(8 * 1024)?;
        let high_offset = offset.checked_add(8)?;
        if high_offset >= total_len {
            return None;
        }
        let chr = if rom_info.chr_rom_size == 0 {
            &rom_info.chr_ram[..]
        } else {
            let start = usize::try_from(rom_info.chr_rom_offset).ok()?;
            nes.rom_image
                .as_deref()?
                .get(start..start.checked_add(total_len)?)?
        };
        Some((*chr.get(offset)?, *chr.get(high_offset)?))
    }
    #[cfg(target_os = "none")]
    {
        if nes.nes_rom.chr_rom_size != 0 {
            return None;
        }
        let low = *nes.nes_rom.chr_ram.get(offset)?;
        let high = *nes.nes_rom.chr_ram.get(offset.checked_add(8)?)?;
        Some((low, high))
    }
}

/// Read one byte from legacy CHR ROM/RAM storage using explicit storage inputs.
pub(crate) fn nes_chr_storage_byte_from(
    rom_info: &crate::nes::nes_rom_info,
    rom_image: &[u8],
    offset: usize,
) -> Option<u8> {
    #[cfg(not(target_os = "none"))]
    {
        let total_len = usize::from(rom_info.chr_rom_size.max(1)).checked_mul(8 * 1024)?;
        let chr = if rom_info.chr_rom_size == 0 {
            &rom_info.chr_ram[..]
        } else {
            let start = usize::try_from(rom_info.chr_rom_offset).ok()?;
            rom_image.get(start..start.checked_add(total_len)?)?
        };
        chr.get(offset).copied()
    }
    #[cfg(target_os = "none")]
    {
        let _ = rom_image;
        if rom_info.chr_rom_size != 0 {
            return None;
        }
        rom_info.chr_ram.get(offset).copied()
    }
}

/// Write one byte in fixed CHR RAM storage.
pub(crate) fn nes_chr_storage_write(
    rom_info: &mut crate::nes::nes_rom_info,
    offset: usize,
    value: u8,
) -> bool {
    if rom_info.chr_rom_size != 0 {
        return false;
    }
    if let Some(byte) = rom_info.chr_ram.get_mut(offset) {
        *byte = value;
        true
    } else {
        false
    }
}

/// Read one byte from fixed cartridge SRAM.
pub(crate) fn nes_sram_read(rom_info: &crate::nes::nes_rom_info, offset: usize) -> Option<u8> {
    rom_info.sram.get(offset).copied()
}

/// Write one byte to fixed cartridge SRAM.
pub(crate) fn nes_sram_write(
    rom_info: &mut crate::nes::nes_rom_info,
    offset: usize,
    value: u8,
) -> bool {
    if let Some(byte) = rom_info.sram.get_mut(offset) {
        *byte = value;
        true
    } else {
        false
    }
}

pub(crate) fn nes_rom_apply_mirror_override(nes: &mut nes) {
    match nes.nes_rom.mirror_override as i32 {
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
pub(crate) fn nes_romdb_apply(nes: &mut nes, crc: u32) {
    unsafe {
        nes.nes_rom.rom_crc = crc;
        let mut i: usize = 0_usize;
        while i
            < (::core::mem::size_of::<[nes_romdb_entry_t; 37]>() as usize)
                .wrapping_div(::core::mem::size_of::<nes_romdb_entry_t>() as usize)
        {
            if romdb[i].crc32 == crc {
                if romdb[i].pal != 0 {
                    nes_timing_set_pal(nes);
                }
                nes.nes_rom.mapper_number = romdb[i].mapper;
                nes.nes_rom.vrc4d = romdb[i].vrc4d;
                nes.nes_rom.mirror_override = romdb[i].mirror;
                nes.nes_rom.mmc1_strict = romdb[i].mmc1_strict;
                nes.nes_rom.prg_ram = romdb[i].prg_ram;
                return;
            }
            i = i.wrapping_add(1);
        }
    }
}

#[cfg(all(test, feature = "mapper-all"))]
mod mapper_prg_rom_tests {
    use crate::bus::BusHost;
    use crate::nes::{nes, nes_init};
    use crate::nes_mapper::nes_load_mapper;

    /// Host whose PRG ROM byte at offset `o` is `(o >> 12) + 1`.
    struct RomHost;

    fn rom_pattern(prg_offset: usize) -> u8 {
        ((prg_offset >> 12) as u8).wrapping_add(1)
    }

    impl BusHost for RomHost {
        fn prg_read(&self, offset: u32) -> u8 {
            rom_pattern(offset as usize)
        }
        fn ram_read(&self, _offset: u16) -> u8 {
            0xff
        }
        fn ram_write(&self, _offset: u16, _value: u8) {}
        fn chr_read(&self, _offset: u32) -> u8 {
            0
        }
        fn chr_write(&self, _offset: u32, _value: u8) {}
    }
    static HOST: RomHost = RomHost;

    /// A 256 KiB-PRG core with `mapper` loaded and initialised.
    fn core(mapper: u16) -> alloc::boxed::Box<nes<'static>> {
        let mut core = nes_init();
        core.bus.host = Some(&HOST);
        core.nes_rom.prg_rom_size = 16;
        core.nes_rom.mapper_number = mapper;
        assert_eq!(nes_load_mapper(&mut core), 0);
        let init = core.nes_mapper.mapper_init.expect("init hook");
        init.call(&mut core);
        core
    }

    fn mapper_write(core: &mut nes<'_>, address: u16, value: u8) {
        let write = core.nes_mapper.mapper_write.expect("write hook");
        write.call(core, address, value);
    }

    fn read_sram(core: &mut nes<'_>, address: u16) -> u8 {
        let read = core.nes_mapper.mapper_read_sram.expect("read_sram hook");
        read.call(core, address)
    }

    #[test]
    fn mapper31_fills_prg_buffer_from_the_host_rom() {
        let mut core = core(31);
        // Power-on: the last eight 4 KiB pages (56..64) fill the window.
        assert_eq!(
            crate::nes_cpu::nes_prg_bank_byte(&core, 0, 5),
            Some(rom_pattern(56 * 4096 + 5))
        );
        assert_eq!(
            crate::nes_cpu::nes_prg_bank_byte(&core, 3, 0x1000 + 7),
            Some(rom_pattern(63 * 4096 + 7))
        );
        // $5003 selects the page in 4 KiB slot 3 (second half of bank 1).
        let apu = core.nes_mapper.mapper_apu.expect("apu hook");
        apu.call(&mut core, 0x5003, 9);
        assert_eq!(
            crate::nes_cpu::nes_prg_bank_byte(&core, 1, 0x1000 + 5),
            Some(rom_pattern(9 * 4096 + 5))
        );
    }

    #[test]
    fn mapper51_maps_prg_rom_at_6000() {
        let mut core = core(51);
        // Power-on: 32 KiB mode, window page 0x23 of 32 (wraps to 3).
        assert_eq!(read_sram(&mut core, 0x6003), rom_pattern(3 * 8192 + 3));
        mapper_write(&mut core, 0xc000, 1);
        assert_eq!(read_sram(&mut core, 0x6003), rom_pattern(7 * 8192 + 3));
    }

    #[test]
    fn mapper69_maps_prg_rom_at_6000() {
        let mut core = core(69);
        mapper_write(&mut core, 0x8000, 8);
        mapper_write(&mut core, 0xa000, 5);
        assert_eq!(read_sram(&mut core, 0x6003), rom_pattern(5 * 8192 + 3));
    }

    #[test]
    fn mapper142_maps_prg_rom_at_6000() {
        let mut core = core(142);
        mapper_write(&mut core, 0xe000, 4);
        mapper_write(&mut core, 0xf000, 6);
        mapper_write(&mut core, 0xe000, 5);
        mapper_write(&mut core, 0xf000, 4);
        assert_eq!(read_sram(&mut core, 0x6005), rom_pattern(6 * 8192 + 5));
    }
}
