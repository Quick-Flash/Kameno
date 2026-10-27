/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes::nes_palette_generate;
#[cfg(any(feature = "mapper-all", feature = "mapper4"))]
use crate::nes_mapper::nes_mapper4::nes_mapper4_ppu_address;
pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_ppu_chr_bank_is_rom")
)]
unsafe fn nes_ppu_chr_bank_is_rom(nes: *mut nes, index: usize) -> bool {
    if (*nes).nes_rom.chr_rom_size == 0 || (*nes).nes_rom.chr_rom.is_null() {
        return false;
    }
    let bank = (*nes).nes_ppu.c2rust_unnamed_7.chr_banks[index] as usize;
    let chr_rom: usize = (*nes).nes_rom.chr_rom as usize;
    let chr_rom_end: usize = chr_rom
        .wrapping_add(((*nes).nes_rom.chr_rom_size as usize).wrapping_mul(CHR_ROM_UNIT_SIZE));
    bank >= chr_rom && bank < chr_rom_end
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_read_ppu_memory")
)]
unsafe fn nes_read_ppu_memory(mut nes: *mut nes) -> u8 {
    let address = (*nes).nes_ppu.v.bits() & 0x3fff;
    let index = usize::from(address >> 10);
    let offset = usize::from(address & 0x3ff);
    if address < 0x3f00 {
        let mut data: u8 = (*nes).nes_ppu.buffer;
        let bank = (*nes).nes_ppu.c2rust_unnamed_7.chr_banks[index];
        (*nes).nes_ppu.buffer = if index < 8 && bank.is_null() {
            if let Some(table) = (*nes).bus.table {
                (table.chr_read)((*nes).bus.data, (*nes).chr_offsets[index] + offset as u32)
            } else {
                0
            }
        } else {
            *bank.add(offset)
        };
        return data;
    } else {
        let mirror = address.wrapping_sub(0x1000);
        (*nes).nes_ppu.buffer = *(*nes).nes_ppu.c2rust_unnamed_7.chr_banks
            [usize::from(mirror >> 10)]
        .add(usize::from(mirror & 0x3ff));
        let mut raw = address as u8 & 0x1f;
        if raw & 0x3 == 0 {
            raw &= 0xf;
        }
        (*nes).nes_ppu.palette_indexes[raw as usize]
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_write_ppu_memory")
)]
unsafe fn nes_write_ppu_memory(mut nes: *mut nes, mut data: u8) {
    let address = (*nes).nes_ppu.v.bits() & 0x3fff;
    if address < 0x3f00 {
        let index = usize::from(address >> 10);
        let offset = usize::from(address & 0x3ff);
        let bank = (*nes).nes_ppu.c2rust_unnamed_7.chr_banks[index];
        if bank.is_null() {
            if index < 8 && (*nes).nes_rom.chr_rom_size == 0 {
                if let Some(table) = (*nes).bus.table {
                    (table.chr_write)(
                        (*nes).bus.data,
                        (*nes).chr_offsets[index] + offset as u32,
                        data,
                    );
                }
            }
        } else if !nes_ppu_chr_bank_is_rom(nes, index) {
            *bank.add(offset) = data;
        }
    } else {
        let raw = address as u8 & 0x1f;
        if raw & 0x3 == 0 {
            let offset = usize::from(raw & 0xf);
            (*nes).nes_ppu.palette_indexes[offset | 0x10] = data & 0x3f;
            (*nes).nes_ppu.palette_indexes[offset] = (*nes).nes_ppu.palette_indexes[offset | 0x10];
        } else {
            (*nes).nes_ppu.palette_indexes[usize::from(raw)] = data & 0x3f;
        }
        nes_palette_generate(nes);
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_read_ppu_register")
)]
pub(crate) unsafe fn nes_read_ppu_register(nes: *mut nes, address: u16) -> u8 {
    let data: u8;
    match address & 0x7 {
        2 => {
            data = (*nes).nes_ppu.status.bits();
            (*nes)
                .nes_ppu
                .status
                .set(crate::registers::PpuStatus::VBLANK, false);
            (*nes).nes_ppu.scroll_latch.set_second_write(false);
        }
        4 => {
            data = (*nes).nes_ppu.oam.read((*nes).nes_ppu.oam_addr);
        }
        7 => {
            data = nes_read_ppu_memory(nes);
            (*nes).nes_ppu.v = crate::registers::PpuAddress::from_bits(
                (*nes)
                    .nes_ppu
                    .v
                    .bits()
                    .wrapping_add((*nes).nes_ppu.control.address_increment()),
            );
            #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
            if (*nes).nes_rom.mapper_number == 4 {
                nes_mapper4_ppu_address(nes, (*nes).nes_ppu.v.bits());
            }
        }
        _ => return (*nes).nes_ppu.oam_addr,
    }
    data
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_write_ppu_register")
)]
pub(crate) unsafe fn nes_write_ppu_register(nes: *mut nes, address: u16, data: u8) {
    match address & 0x7 {
        0 => {
            let old_nmi = (*nes).nes_ppu.control.nmi_enabled();
            (*nes).nes_ppu.control = crate::registers::PpuControl::from_bits(data);
            (*nes)
                .nes_ppu
                .t
                .set_nametable((*nes).nes_ppu.control.nametable());
            if !old_nmi
                && (*nes).nes_ppu.control.nmi_enabled()
                && (*nes)
                    .nes_ppu
                    .status
                    .contains(crate::registers::PpuStatus::VBLANK)
            {
                (*nes).nes_cpu.irq_nmi_delay = 1_u8;
            }
        }
        1 => {
            (*nes).nes_ppu.mask = crate::registers::PpuMask::from_bits(data);
        }
        3 => {
            (*nes).nes_ppu.oam_addr = data;
        }
        4 => {
            let fresh0 = (*nes).nes_ppu.oam_addr;
            (*nes).nes_ppu.oam_addr = (*nes).nes_ppu.oam_addr.wrapping_add(1);
            (*nes).nes_ppu.oam.write(fresh0, data);
        }
        5 => {
            if (*nes).nes_ppu.scroll_latch.second_write() {
                (*nes).nes_ppu.t.set_fine_y(data & 0x7);
                (*nes).nes_ppu.t.set_coarse_y(data >> 3);
                (*nes).nes_ppu.scroll_latch.set_second_write(false);
            } else {
                (*nes).nes_ppu.t.set_coarse_x(data >> 3);
                (*nes).nes_ppu.scroll_latch.set_fine_x(data & 0x7);
                (*nes).nes_ppu.scroll_latch.set_second_write(true);
            }
        }
        6 => {
            if (*nes).nes_ppu.scroll_latch.second_write() {
                (*nes).nes_ppu.t = crate::registers::PpuAddress::from_bits(
                    ((*nes).nes_ppu.t.bits() & 0xff00) | u16::from(data),
                );
                (*nes).nes_ppu.v = crate::registers::PpuAddress::from_bits((*nes).nes_ppu.t.bits());
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                if (*nes).nes_rom.mapper_number == 4 {
                    nes_mapper4_ppu_address(nes, (*nes).nes_ppu.v.bits());
                }
                (*nes).nes_ppu.scroll_latch.set_second_write(false);
            } else {
                (*nes).nes_ppu.t = crate::registers::PpuAddress::from_bits(
                    ((*nes).nes_ppu.t.bits() & 0xff) | (u16::from(data & 0x3f) << 8),
                );
                (*nes).nes_ppu.scroll_latch.set_second_write(true);
            }
        }
        7 => {
            nes_write_ppu_memory(nes, data);
            (*nes).nes_ppu.v = crate::registers::PpuAddress::from_bits(
                (*nes)
                    .nes_ppu
                    .v
                    .bits()
                    .wrapping_add((*nes).nes_ppu.control.address_increment()),
            );
            #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
            if (*nes).nes_rom.mapper_number == 4 {
                nes_mapper4_ppu_address(nes, (*nes).nes_ppu.v.bits());
            }
        }
        _ => {}
    };
}
static mut nes_mirror_table: [[u8; 4]; 6] = [
    [0_u8, 1_u8, 2_u8, 3_u8],
    [0_u8, 0_u8, 1_u8, 1_u8],
    [0_u8, 1_u8, 0_u8, 1_u8],
    [0_u8, 0_u8, 0_u8, 0_u8],
    [1_u8, 1_u8, 1_u8, 1_u8],
    [0_u8, 0_u8, 0_u8, 1_u8],
];
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_ppu_screen_mirrors")
)]
pub(crate) unsafe fn nes_ppu_screen_mirrors(mut nes: *mut nes, mut mirror_type: u32) {
    if mirror_type == NES_MIRROR_AUTO {
        if (*nes).nes_rom.four_screen != 0 {
            mirror_type = NES_MIRROR_FOUR_SCREEN;
        } else if (*nes).nes_rom.mirroring_type != 0 {
            mirror_type = NES_MIRROR_VERTICAL;
        } else {
            mirror_type = NES_MIRROR_HORIZONTAL;
        }
    }
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[0_usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(
            *(&raw const *(&raw const nes_mirror_table as *const [u8; 4])
                .offset(mirror_type as isize) as *const u8)
                .offset(0_isize) as isize,
        ) as *mut u8;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[1_usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(
            *(&raw const *(&raw const nes_mirror_table as *const [u8; 4])
                .offset(mirror_type as isize) as *const u8)
                .offset(1_isize) as isize,
        ) as *mut u8;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[2_usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(
            *(&raw const *(&raw const nes_mirror_table as *const [u8; 4])
                .offset(mirror_type as isize) as *const u8)
                .offset(2_isize) as isize,
        ) as *mut u8;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[3_usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(
            *(&raw const *(&raw const nes_mirror_table as *const [u8; 4])
                .offset(mirror_type as isize) as *const u8)
                .offset(3_isize) as isize,
        ) as *mut u8;
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[0_usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[0_usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[1_usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[1_usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[2_usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[2_usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[3_usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[3_usize];
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_ppu_init")
)]
pub(crate) unsafe fn nes_ppu_init(mut nes: *mut nes) {
    nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
}

#[cfg(test)]
mod host_chr_tests {
    use super::{
        nes_ppu_init, nes_read_ppu_memory, nes_read_ppu_register, nes_write_ppu_memory,
        nes_write_ppu_register,
    };
    use crate::{bus::BusVtable, nes};

    struct MockChr {
        bytes: [u8; 8192],
        writes: usize,
    }

    unsafe fn chr_read(data: *mut (), offset: u32) -> u8 {
        (*(data as *mut MockChr)).bytes[offset as usize]
    }

    unsafe fn chr_write(data: *mut (), offset: u32, value: u8) {
        let chr = &mut *(data as *mut MockChr);
        chr.writes += 1;
        chr.bytes[offset as usize] = value;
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

    unsafe fn read_chr_row(data: *mut (), offset: u32) -> u16 {
        u16::from(chr_read(data, offset)) | (u16::from(chr_read(data, offset + 8)) << 8)
    }
    static BUS: BusVtable = BusVtable {
        prg_read: unused_prg_read,
        ram_read: unused_ram_read,
        ram_write: unused_ram_write,
        chr_read,
        chr_read_row: read_chr_row,
        chr_write,
    };

    #[test]
    fn ppudata_buffers_chr_reads_blocks_rom_writes_and_keeps_nametable_io() {
        unsafe {
            let context = nes::nes_init();
            assert!(!context.is_null());
            let mut chr = Box::new(MockChr {
                bytes: [0; 8192],
                writes: 0,
            });
            chr.bytes[0x123] = 0x9a;
            (*context).bus.data = &mut *chr as *mut MockChr as *mut ();
            (*context).bus.table = Some(&BUS);
            (*context).chr_offsets[0] = 0;
            (*context).nes_ppu.buffer = 0x45;
            (*context).nes_ppu.v = crate::registers::PpuAddress::from_bits(0x0123);
            (*context).nes_rom.chr_rom_size = 1;

            assert_eq!(nes_read_ppu_memory(context), 0x45);
            assert_eq!((*context).nes_ppu.buffer, 0x9a);
            nes_write_ppu_memory(context, 0x31);
            assert_eq!(chr.writes, 0);

            (*context).nes_rom.chr_rom_size = 0;
            nes_write_ppu_memory(context, 0x31);
            assert_eq!(chr.writes, 1);
            assert_eq!(chr.bytes[0x123], 0x31);

            nes_ppu_init(context);
            (*context).nes_ppu.v = crate::registers::PpuAddress::from_bits(0x2000);
            nes_write_ppu_memory(context, 0xa7);
            assert_eq!((*context).nes_ppu.ppu_vram[0][0], 0xa7);
            (*context).nes_ppu.buffer = 0x22;
            assert_eq!(nes_read_ppu_memory(context), 0x22);
            assert_eq!((*context).nes_ppu.buffer, 0xa7);

            nes::nes_deinit(context);
        }
    }

    #[test]
    fn ppu_register_scroll_status_nmi_and_data_increment_semantics() {
        unsafe {
            let context = nes::nes_init();
            assert!(!context.is_null());

            nes_write_ppu_register(context, 0x2005, 0x2d);
            assert_eq!((*context).nes_ppu.t.coarse_x(), 5);
            assert_eq!((*context).nes_ppu.scroll_latch.fine_x(), 5);
            assert!((*context).nes_ppu.scroll_latch.second_write());
            nes_write_ppu_register(context, 0x2005, 0x6f);
            assert_eq!((*context).nes_ppu.t.fine_y(), 7);
            assert_eq!((*context).nes_ppu.t.coarse_y(), 13);
            assert!(!(*context).nes_ppu.scroll_latch.second_write());

            nes_write_ppu_register(context, 0x2006, 0x3f);
            assert_eq!((*context).nes_ppu.t.bits(), 0x3fa5);
            assert!((*context).nes_ppu.scroll_latch.second_write());
            nes_write_ppu_register(context, 0x2006, 0xff);
            assert_eq!((*context).nes_ppu.t.bits(), 0x3fff);
            assert_eq!((*context).nes_ppu.v.bits(), 0x3fff);
            assert!(!(*context).nes_ppu.scroll_latch.second_write());

            (*context).nes_ppu.status = crate::registers::PpuStatus::from_bits(0xff);
            (*context).nes_ppu.scroll_latch.set_second_write(true);
            assert_eq!(nes_read_ppu_register(context, 0x2002), 0xff);
            assert_eq!((*context).nes_ppu.status.bits(), 0x7f);
            assert!(!(*context).nes_ppu.scroll_latch.second_write());

            (*context).nes_ppu.status = crate::registers::PpuStatus::from_bits(0x80);
            (*context).nes_cpu.irq_nmi_delay = 0;
            nes_write_ppu_register(context, 0x2000, 0x80);
            assert_eq!((*context).nes_cpu.irq_nmi_delay, 1);
            (*context).nes_cpu.irq_nmi_delay = 0;
            nes_write_ppu_register(context, 0x2000, 0x80);
            assert_eq!((*context).nes_cpu.irq_nmi_delay, 0);
            nes_write_ppu_register(context, 0x2000, 0);
            nes_write_ppu_register(context, 0x2000, 0x80);
            assert_eq!((*context).nes_cpu.irq_nmi_delay, 1);

            (*context).nes_ppu.control = crate::registers::PpuControl::from_bits(0);
            (*context).nes_ppu.v = crate::registers::PpuAddress::from_bits(0xffff);
            nes_write_ppu_register(context, 0x2007, 0x12);
            assert_eq!((*context).nes_ppu.v.bits(), 0);
            (*context).nes_ppu.control = crate::registers::PpuControl::from_bits(4);
            (*context).nes_ppu.v = crate::registers::PpuAddress::from_bits(0xfff0);
            nes_write_ppu_register(context, 0x2007, 0x34);
            assert_eq!((*context).nes_ppu.v.bits(), 0x0010);

            nes::nes_deinit(context);
        }
    }
}
