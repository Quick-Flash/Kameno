/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::{PpuNameBank, PpuPatternBank, nes};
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
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
const PPU_BANK_SIZE: usize = 0x400;
pub(crate) struct PpuMemoryBus<'a> {
    ppu: &'a mut crate::nes::nes_ppu,
    mapper: &'a mut crate::nes::nes_mapper_t,
    rom_info: &'a mut crate::nes::nes_rom_info,
    rom_image: &'a [u8],
    protection_ram: &'a mut [u8; crate::nes::INLINE_PROTECTION_RAM_BYTES],
    chr_offsets: &'a [u32; 8],
    chr_base: u32,
    host: Option<&'a dyn crate::bus::BusHost>,
}

impl<'a> PpuMemoryBus<'a> {
    #[inline(always)]
    pub(crate) fn new(
        ppu: &'a mut crate::nes::nes_ppu,
        mapper: &'a mut crate::nes::nes_mapper_t,
        rom_info: &'a mut crate::nes::nes_rom_info,
        rom_image: &'a [u8],
        protection_ram: &'a mut [u8; crate::nes::INLINE_PROTECTION_RAM_BYTES],
        chr_offsets: &'a [u32; 8],
        chr_base: u32,
        host: Option<&'a dyn crate::bus::BusHost>,
    ) -> Self {
        Self {
            ppu,
            mapper,
            rom_info,
            rom_image,
            protection_ram,
            chr_offsets,
            chr_base,
            host,
        }
    }

    pub(crate) fn from_nes<'b, 'rom>(nes: &'b mut nes<'rom>) -> PpuMemoryBus<'b>
    where
        'rom: 'b,
    {
        let host = nes.bus.host;
        let chr_base = nes.bus.chr_base;
        #[cfg(not(target_os = "none"))]
        let rom_image = nes.rom_image.as_deref().unwrap_or(&[]);
        #[cfg(target_os = "none")]
        let rom_image: &[u8] = &[];
        PpuMemoryBus::<'b>::new(
            &mut nes.nes_ppu,
            &mut nes.nes_mapper,
            &mut nes.nes_rom,
            rom_image,
            &mut nes.protection_ram,
            &nes.chr_offsets,
            chr_base,
            host,
        )
    }

    #[inline]
    fn inline_chr_ram_read(&self, slot: usize, offset: usize) -> Option<u8> {
        let index = self.chr_offsets[slot] as usize + offset;
        #[cfg(feature = "mapper-all")]
        match self.rom_info.mapper_number {
            4 => return Some(self.protection_ram[index]),
            6 => return Some(self.mapper.mapper6.chr_ram[index]),
            1 => return Some(self.mapper.mapper1.chr_ram[index]),
            19 => return Some(self.ppu.ppu_vram[index / PPU_BANK_SIZE][index % PPU_BANK_SIZE]),
            245 => return Some(self.mapper.mapper245.chr_ram[index]),
            13 => return Some(self.mapper.mapper13.chr_ram[index]),
            74 => return Some(self.mapper.mapper74.chr_ram[index]),
            30 => return Some(self.mapper.mapper30.chr_ram[index]),
            253 => return Some(self.mapper.mapper253.chr_ram[index]),
            168 => return Some(self.mapper.mapper168.chr_ram[index]),
            165 => return Some(self.mapper.mapper165.chr_ram[index]),
            192 => return Some(self.mapper.mapper192.chr_ram[index]),
            195 => return Some(self.mapper.mapper195.chr_ram[index]),
            199 => return Some(self.mapper.mapper199.chr_ram[index]),
            96 => return Some(self.mapper.mapper96.chr_ram[index]),
            119 => return Some(self.mapper.mapper119.chr_ram[index]),
            176 => return Some(self.mapper.mapper176.wram[index]),
            191 => return Some(self.mapper.mapper191.chr_ram[index]),
            77 => return Some(self.mapper.mapper77.chr_ram[index]),
            85 => return Some(self.mapper.mapper85.chr_ram[index]),
            163 => return Some(self.mapper.mapper163.chr_ram[index]),
            254 => return Some(self.mapper.mapper254.chr_ram[index]),
            _ => {}
        }
        None
    }

    #[inline]
    fn inline_chr_ram_write(&mut self, slot: usize, offset: usize, value: u8) -> bool {
        let index = self.chr_offsets[slot] as usize + offset;
        #[cfg(feature = "mapper-all")]
        match self.rom_info.mapper_number {
            4 => {
                self.protection_ram[index] = value;
                return true;
            }
            6 => {
                self.mapper.mapper6.chr_ram[index] = value;
                return true;
            }
            1 => {
                self.mapper.mapper1.chr_ram[index] = value;
                return true;
            }
            19 => {
                self.ppu.ppu_vram[index / PPU_BANK_SIZE][index % PPU_BANK_SIZE] = value;
                return true;
            }
            245 => {
                self.mapper.mapper245.chr_ram[index] = value;
                return true;
            }
            13 => {
                self.mapper.mapper13.chr_ram[index] = value;
                return true;
            }
            74 => {
                self.mapper.mapper74.chr_ram[index] = value;
                return true;
            }
            30 => {
                self.mapper.mapper30.chr_ram[index] = value;
                return true;
            }
            253 => {
                self.mapper.mapper253.chr_ram[index] = value;
                return true;
            }
            168 => {
                self.mapper.mapper168.chr_ram[index] = value;
                return true;
            }
            165 => {
                self.mapper.mapper165.chr_ram[index] = value;
                return true;
            }
            192 => {
                self.mapper.mapper192.chr_ram[index] = value;
                return true;
            }
            195 => {
                self.mapper.mapper195.chr_ram[index] = value;
                return true;
            }
            199 => {
                self.mapper.mapper199.chr_ram[index] = value;
                return true;
            }
            96 => {
                self.mapper.mapper96.chr_ram[index] = value;
                return true;
            }
            119 => {
                self.mapper.mapper119.chr_ram[index] = value;
                return true;
            }
            176 => {
                self.mapper.mapper176.wram[index] = value;
                return true;
            }
            191 => {
                self.mapper.mapper191.chr_ram[index] = value;
                return true;
            }
            77 => {
                self.mapper.mapper77.chr_ram[index] = value;
                return true;
            }
            85 => {
                self.mapper.mapper85.chr_ram[index] = value;
                return true;
            }
            163 => {
                self.mapper.mapper163.chr_ram[index] = value;
                return true;
            }
            254 => {
                self.mapper.mapper254.chr_ram[index] = value;
                return true;
            }
            _ => {}
        }
        false
    }

    #[inline]
    fn name_bank_read(&self, slot: usize, offset: usize) -> u8 {
        match self.ppu.banks.nametable[slot] {
            PpuNameBank::Vram(page) => self.ppu.ppu_vram[usize::from(page)][offset],
            PpuNameBank::ChrRom(offset_base) => crate::nes_rom::nes_chr_storage_byte_from(
                self.rom_info,
                self.rom_image,
                offset_base as usize + offset,
            )
            .unwrap_or(0),
            PpuNameBank::Mapper5Exram => {
                #[cfg(feature = "mapper-all")]
                {
                    self.mapper.mapper5.exram[offset]
                }
                #[cfg(not(feature = "mapper-all"))]
                {
                    0
                }
            }
            PpuNameBank::Mapper5Fill => {
                #[cfg(feature = "mapper-all")]
                {
                    self.mapper.mapper5.fill_nt[offset]
                }
                #[cfg(not(feature = "mapper-all"))]
                {
                    0
                }
            }
        }
    }

    #[inline]
    fn name_bank_write(&mut self, slot: usize, offset: usize, value: u8) {
        match self.ppu.banks.nametable[slot] {
            PpuNameBank::Vram(page) => self.ppu.ppu_vram[usize::from(page)][offset] = value,
            PpuNameBank::ChrRom(_) => {}
            PpuNameBank::Mapper5Exram => {
                #[cfg(feature = "mapper-all")]
                {
                    self.mapper.mapper5.exram[offset] = value;
                }
            }
            PpuNameBank::Mapper5Fill => {
                #[cfg(feature = "mapper-all")]
                {
                    self.mapper.mapper5.fill_nt[offset] = value;
                }
            }
        }
    }

    #[inline]
    fn chr_bank_is_rom(&self, index: usize) -> bool {
        self.rom_info.chr_rom_size != 0 && self.ppu.banks.pattern[index] == PpuPatternBank::Storage
    }

    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_read_ppu_memory")
    )]
    pub(crate) fn read_memory(&mut self) -> u8 {
        let address = self.ppu.v.bits() & 0x3fff;
        let previous_buffer = self.ppu.buffer;
        let offset = usize::from(address & 0x3ff);
        if address < 0x3f00 {
            let next_buffer = if address < 0x2000 {
                let index = usize::from(address >> 10);
                let bank = self.ppu.banks.pattern[index];
                if bank == PpuPatternBank::Delegated {
                    if let Some(host) = self.host {
                        host.chr_read(self.chr_offsets[index] + offset as u32)
                    } else {
                        self.inline_chr_ram_read(index, offset).unwrap_or(0)
                    }
                } else {
                    let storage_offset =
                        self.chr_offsets[index].wrapping_sub(self.chr_base) as usize;
                    crate::nes_rom::nes_chr_storage_byte_from(
                        self.rom_info,
                        self.rom_image,
                        storage_offset + offset,
                    )
                    .unwrap_or(0)
                }
            } else {
                let mirror = if address < 0x3000 {
                    address
                } else {
                    address - 0x1000
                };
                let slot = usize::from((mirror >> 10) - 8);
                self.name_bank_read(slot, offset)
            };
            self.ppu.buffer = next_buffer;
            previous_buffer
        } else {
            let mirror = address.wrapping_sub(0x1000);
            let slot = usize::from((mirror >> 10) - 8);
            let next_buffer = self.name_bank_read(slot, usize::from(mirror & 0x3ff));
            let mut raw = address as usize & 0x1f;
            if raw & 0x3 == 0 {
                raw &= 0xf;
            }
            self.ppu.buffer = next_buffer;
            self.ppu.palette_indexes[raw]
        }
    }

    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_write_ppu_memory")
    )]
    pub(crate) fn write_memory(&mut self, data: u8) {
        let address = self.ppu.v.bits() & 0x3fff;
        if address < 0x2000 {
            let index = usize::from(address >> 10);
            let offset = usize::from(address & 0x3ff);
            let bank = self.ppu.banks.pattern[index];
            if bank == PpuPatternBank::Delegated {
                if index < 8 && self.rom_info.chr_rom_size == 0 {
                    if let Some(host) = self.host {
                        host.chr_write(self.chr_offsets[index] + offset as u32, data);
                    } else {
                        self.inline_chr_ram_write(index, offset, data);
                    }
                }
            } else if !self.chr_bank_is_rom(index) {
                let storage_offset = self.chr_offsets[index].wrapping_sub(self.chr_base) as usize;
                crate::nes_rom::nes_chr_storage_write(self.rom_info, storage_offset + offset, data);
            }
        } else if address < 0x3f00 {
            let mirror = if address < 0x3000 {
                address
            } else {
                address - 0x1000
            };
            let slot = usize::from((mirror >> 10) - 8);
            self.name_bank_write(slot, usize::from(mirror & 0x3ff), data);
        } else {
            let raw = usize::from(address as u8 & 0x1f);
            if raw & 0x3 == 0 {
                let offset = raw & 0xf;
                self.ppu.palette_indexes[offset | 0x10] = data & 0x3f;
                self.ppu.palette_indexes[offset] = self.ppu.palette_indexes[offset | 0x10];
            } else {
                self.ppu.palette_indexes[raw] = data & 0x3f;
            }
            crate::nes::nes_palette_generate_state(self.ppu);
        }
    }

    #[inline(always)]
    fn notify_mapper4_address(&mut self, irq_pending: &mut u8, address: u16) {
        #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
        if self.rom_info.mapper_number == 4 {
            crate::nes_mapper::nes_mapper4::nes_mapper4_ppu_address_state(
                &mut self.mapper.mapper4,
                irq_pending,
                &mut self.mapper.mapper_cpu_clock,
                address,
            );
        }
    }

    #[inline(always)]
    pub(crate) fn read_data_register(&mut self, irq_pending: &mut u8) -> u8 {
        let data = self.read_memory();
        self.ppu.v = crate::registers::PpuAddress::from_bits(
            self.ppu
                .v
                .bits()
                .wrapping_add(self.ppu.control.address_increment()),
        );
        self.notify_mapper4_address(irq_pending, self.ppu.v.bits());
        data
    }

    #[inline(always)]
    pub(crate) fn write_address_register(&mut self, irq_pending: &mut u8, data: u8) {
        let mapper_update = if self.ppu.scroll_latch.second_write() {
            self.ppu.t = crate::registers::PpuAddress::from_bits(
                (self.ppu.t.bits() & 0xff00) | u16::from(data),
            );
            self.ppu.v = crate::registers::PpuAddress::from_bits(self.ppu.t.bits());
            true
        } else {
            self.ppu.t = crate::registers::PpuAddress::from_bits(
                (self.ppu.t.bits() & 0xff) | (u16::from(data & 0x3f) << 8),
            );
            self.ppu.scroll_latch.set_second_write(true);
            false
        };
        if mapper_update {
            let mapper_address = self.ppu.v.bits();
            self.notify_mapper4_address(irq_pending, mapper_address);
            self.ppu.scroll_latch.set_second_write(false);
        }
    }

    #[inline(always)]
    pub(crate) fn write_data_register(&mut self, irq_pending: &mut u8, data: u8) {
        self.write_memory(data);
        self.ppu.v = crate::registers::PpuAddress::from_bits(
            self.ppu
                .v
                .bits()
                .wrapping_add(self.ppu.control.address_increment()),
        );
        self.notify_mapper4_address(irq_pending, self.ppu.v.bits());
    }
}

fn ppu_memory_bus<'b>(nes: &'b mut nes<'_>) -> PpuMemoryBus<'b> {
    PpuMemoryBus::from_nes(nes)
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_read_ppu_memory")
)]
fn nes_read_ppu_memory(nes: &mut nes) -> u8 {
    ppu_memory_bus(nes).read_memory()
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_write_ppu_memory")
)]
fn nes_write_ppu_memory(nes: &mut nes, data: u8) {
    ppu_memory_bus(nes).write_memory(data);
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_read_ppu_register")
)]
pub(crate) unsafe fn nes_read_ppu_register(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if address & 0x7 != 7 {
            return nes_read_ppu_register_state(&mut nes.nes_ppu, address);
        }
        let data = nes_read_ppu_memory(nes);
        let mapper_address = {
            let ppu = &mut nes.nes_ppu;
            ppu.v = crate::registers::PpuAddress::from_bits(
                ppu.v.bits().wrapping_add(ppu.control.address_increment()),
            );
            ppu.v.bits()
        };
        #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
        if nes.nes_rom.mapper_number == 4 {
            nes_mapper4_ppu_address(nes, mapper_address);
        }
        data
    }
}

#[inline(always)]
pub(crate) fn nes_read_ppu_status_state(ppu: &mut crate::nes::nes_ppu) -> u8 {
    let result = ppu.status.bits();
    ppu.status.set(crate::registers::PpuStatus::VBLANK, false);
    ppu.scroll_latch.set_second_write(false);
    result
}

#[inline(always)]
pub(crate) fn nes_read_ppu_oam_state(ppu: &mut crate::nes::nes_ppu) -> u8 {
    ppu.oam.read(ppu.oam_addr)
}

#[inline(always)]
pub(crate) fn nes_read_ppu_register_state(ppu: &mut crate::nes::nes_ppu, address: u16) -> u8 {
    match address & 7 {
        2 => nes_read_ppu_status_state(ppu),
        4 => nes_read_ppu_oam_state(ppu),
        _ => ppu.oam_addr,
    }
}

#[inline]
pub(crate) fn name_bank_read(nes: &mut nes<'_>, slot: usize, offset: usize) -> u8 {
    ppu_memory_bus(nes).name_bank_read(slot, offset)
}

#[inline(always)]
pub(crate) fn nes_write_ppu_control_state(
    ppu: &mut crate::nes::nes_ppu,
    irq_nmi_delay: &mut u8,
    data: u8,
) {
    let old_nmi = ppu.control.nmi_enabled();
    ppu.control = crate::registers::PpuControl::from_bits(data);
    ppu.t.set_nametable(ppu.control.nametable());
    if !old_nmi
        && ppu.control.nmi_enabled()
        && ppu.status.contains(crate::registers::PpuStatus::VBLANK)
    {
        *irq_nmi_delay = 1;
    }
}

#[inline(always)]
pub(crate) fn nes_write_ppu_mask_state(ppu: &mut crate::nes::nes_ppu, data: u8) {
    ppu.mask = crate::registers::PpuMask::from_bits(data);
}

#[inline(always)]
pub(crate) fn nes_write_ppu_oam_address_state(ppu: &mut crate::nes::nes_ppu, data: u8) {
    ppu.oam_addr = data;
}

#[inline(always)]
pub(crate) fn nes_write_ppu_oam_data_state(ppu: &mut crate::nes::nes_ppu, data: u8) {
    let address = ppu.oam_addr;
    ppu.oam_addr = ppu.oam_addr.wrapping_add(1);
    ppu.oam.write(address, data);
}

#[inline(always)]
pub(crate) fn nes_write_ppu_scroll_state(ppu: &mut crate::nes::nes_ppu, data: u8) {
    if ppu.scroll_latch.second_write() {
        ppu.t.set_fine_y(data & 0x7);
        ppu.t.set_coarse_y(data >> 3);
        ppu.scroll_latch.set_second_write(false);
    } else {
        ppu.t.set_coarse_x(data >> 3);
        ppu.scroll_latch.set_fine_x(data & 0x7);
        ppu.scroll_latch.set_second_write(true);
    }
}

/// Handle CPU-visible PPU register writes that need only PPU and CPU interrupt state.
#[inline]
pub(crate) fn nes_write_ppu_register_state(
    ppu: &mut crate::nes::nes_ppu,
    irq_nmi_delay: &mut u8,
    address: u16,
    data: u8,
) -> bool {
    match address & 0x7 {
        0 => nes_write_ppu_control_state(ppu, irq_nmi_delay, data),
        1 => nes_write_ppu_mask_state(ppu, data),
        3 => nes_write_ppu_oam_address_state(ppu, data),
        4 => nes_write_ppu_oam_data_state(ppu, data),
        5 => nes_write_ppu_scroll_state(ppu, data),
        _ => return false,
    }
    true
}

pub(crate) unsafe fn nes_write_ppu_register(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if nes_write_ppu_register_state(
            &mut nes.nes_ppu,
            &mut nes.nes_cpu.irq_nmi_delay,
            address,
            data,
        ) {
            return;
        }
        nes_write_ppu_register_mapped(nes, address, data);
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_write_ppu_register")
)]
pub(crate) unsafe fn nes_write_ppu_register_mapped(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0x7 {
            6 => {
                let (mapper_update, mapper_address) = {
                    let ppu = &mut nes.nes_ppu;
                    if ppu.scroll_latch.second_write() {
                        ppu.t = crate::registers::PpuAddress::from_bits(
                            (ppu.t.bits() & 0xff00) | u16::from(data),
                        );
                        ppu.v = crate::registers::PpuAddress::from_bits(ppu.t.bits());
                        (true, ppu.v.bits())
                    } else {
                        ppu.t = crate::registers::PpuAddress::from_bits(
                            (ppu.t.bits() & 0xff) | (u16::from(data & 0x3f) << 8),
                        );
                        ppu.scroll_latch.set_second_write(true);
                        (false, 0)
                    }
                };
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                if mapper_update && nes.nes_rom.mapper_number == 4 {
                    nes_mapper4_ppu_address(nes, mapper_address);
                }
                if mapper_update {
                    nes.nes_ppu.scroll_latch.set_second_write(false);
                }
            }
            7 => {
                nes_write_ppu_memory(nes, data);
                let ppu = &mut nes.nes_ppu;
                ppu.v = crate::registers::PpuAddress::from_bits(
                    ppu.v.bits().wrapping_add(ppu.control.address_increment()),
                );
                let mapper_address = ppu.v.bits();
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                if nes.nes_rom.mapper_number == 4 {
                    nes_mapper4_ppu_address(nes, mapper_address);
                }
            }
            _ => {}
        }
    }
}

static nes_mirror_table: [[u8; 4]; 6] = [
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
pub(crate) unsafe fn nes_ppu_screen_mirrors(nes: &mut nes, mut mirror_type: u32) {
    if mirror_type == NES_MIRROR_AUTO {
        if nes.nes_rom.four_screen != 0 {
            mirror_type = NES_MIRROR_FOUR_SCREEN;
        } else if nes.nes_rom.mirroring_type != 0 {
            mirror_type = NES_MIRROR_VERTICAL;
        } else {
            mirror_type = NES_MIRROR_HORIZONTAL;
        }
    }
    let Some(mirrors) = nes_mirror_table.get(mirror_type as usize) else {
        return;
    };
    let nametables = &mut nes.nes_ppu.banks.nametable;
    for (index, mirror) in mirrors.iter().copied().enumerate() {
        nametables[index] = PpuNameBank::Vram(mirror);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_ppu_init")
)]
pub(crate) unsafe fn nes_ppu_init(nes: &mut nes) {
    unsafe {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
    }
}

#[cfg(test)]
mod host_chr_tests {
    use super::{
        nes_ppu_init, nes_read_ppu_memory, nes_read_ppu_register, nes_write_ppu_memory,
        nes_write_ppu_register,
    };
    use crate::{bus::BusHost, nes};
    use core::cell::RefCell;
    use std::rc::Rc;

    struct MockChr {
        bytes: [u8; 8192],
        writes: usize,
    }

    std::thread_local! {
        static ACTIVE_CHR: RefCell<Option<Rc<RefCell<MockChr>>>> = const { RefCell::new(None) };
    }

    fn active_chr() -> Rc<RefCell<MockChr>> {
        ACTIVE_CHR.with(|active| Rc::clone(active.borrow().as_ref().expect("CHR bus installed")))
    }

    fn chr_read(_data: &mut (), offset: u32) -> u8 {
        active_chr().borrow().bytes[offset as usize]
    }

    fn chr_write(_data: &mut (), offset: u32, value: u8) {
        let chr = active_chr();
        let mut chr = chr.borrow_mut();
        chr.writes += 1;
        chr.bytes[offset as usize] = value;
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

    struct PpuBusHost;
    impl BusHost for PpuBusHost {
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
    static BUS: PpuBusHost = PpuBusHost;

    #[test]
    fn ppudata_buffers_chr_reads_blocks_rom_writes_and_keeps_nametable_io() {
        unsafe {
            let mut context = nes::nes_init();
            let chr = Rc::new(RefCell::new(MockChr {
                bytes: [0; 8192],
                writes: 0,
            }));
            chr.borrow_mut().bytes[0x123] = 0x9a;
            ACTIVE_CHR.with(|active| active.replace(Some(Rc::clone(&chr))));
            context.bus.host = Some(&BUS);
            context.nes_ppu.buffer = 0x45;
            context.nes_ppu.v = crate::registers::PpuAddress::from_bits(0x0123);
            context.nes_rom.chr_rom_size = 1;
            // Install delegated CHR banks through the same loader as mapper setup.
            assert_eq!(
                crate::nes_mapper::nes_load_chrrom_8k(0, 0, &mut context),
                crate::nes_mapper::NES_STREAM_OK
            );

            assert_eq!(nes_read_ppu_memory(&mut context), 0x45);
            assert_eq!(context.nes_ppu.buffer, 0x9a);
            nes_write_ppu_memory(&mut context, 0x31);
            assert_eq!(chr.borrow().writes, 0);

            context.nes_rom.chr_rom_size = 0;
            nes_write_ppu_memory(&mut context, 0x31);
            assert_eq!(chr.borrow().writes, 1);
            assert_eq!(chr.borrow().bytes[0x123], 0x31);

            nes_ppu_init(&mut context);
            context.nes_ppu.v = crate::registers::PpuAddress::from_bits(0x2000);
            nes_write_ppu_memory(&mut context, 0xa7);
            assert_eq!(context.nes_ppu.ppu_vram[0][0], 0xa7);
            context.nes_ppu.buffer = 0x22;
            assert_eq!(nes_read_ppu_memory(&mut context), 0x22);
            assert_eq!(context.nes_ppu.buffer, 0xa7);

            nes::nes_deinit(context);
        }
    }

    #[test]
    fn ppu_register_scroll_status_nmi_and_data_increment_semantics() {
        unsafe {
            let mut context = nes::nes_init();

            nes_write_ppu_register(&mut context, 0x2005, 0x2d);
            assert_eq!(context.nes_ppu.t.coarse_x(), 5);
            assert_eq!(context.nes_ppu.scroll_latch.fine_x(), 5);
            assert!(context.nes_ppu.scroll_latch.second_write());
            nes_write_ppu_register(&mut context, 0x2005, 0x6f);
            assert_eq!(context.nes_ppu.t.fine_y(), 7);
            assert_eq!(context.nes_ppu.t.coarse_y(), 13);
            assert!(!context.nes_ppu.scroll_latch.second_write());

            nes_write_ppu_register(&mut context, 0x2006, 0x3f);
            assert_eq!(context.nes_ppu.t.bits(), 0x3fa5);
            assert!(context.nes_ppu.scroll_latch.second_write());
            nes_write_ppu_register(&mut context, 0x2006, 0xff);
            assert_eq!(context.nes_ppu.t.bits(), 0x3fff);
            assert_eq!(context.nes_ppu.v.bits(), 0x3fff);
            assert!(!context.nes_ppu.scroll_latch.second_write());

            context.nes_ppu.status = crate::registers::PpuStatus::from_bits(0xff);
            context.nes_ppu.scroll_latch.set_second_write(true);
            assert_eq!(nes_read_ppu_register(&mut context, 0x2002), 0xff);
            assert_eq!(context.nes_ppu.status.bits(), 0x7f);
            assert!(!context.nes_ppu.scroll_latch.second_write());

            context.nes_ppu.status = crate::registers::PpuStatus::from_bits(0x80);
            context.nes_cpu.irq_nmi_delay = 0;
            nes_write_ppu_register(&mut context, 0x2000, 0x80);
            assert_eq!(context.nes_cpu.irq_nmi_delay, 1);
            context.nes_cpu.irq_nmi_delay = 0;
            nes_write_ppu_register(&mut context, 0x2000, 0x80);
            assert_eq!(context.nes_cpu.irq_nmi_delay, 0);
            nes_write_ppu_register(&mut context, 0x2000, 0);
            nes_write_ppu_register(&mut context, 0x2000, 0x80);
            assert_eq!(context.nes_cpu.irq_nmi_delay, 1);

            context.nes_ppu.control = crate::registers::PpuControl::from_bits(0);
            context.nes_ppu.v = crate::registers::PpuAddress::from_bits(0xffff);
            nes_write_ppu_register(&mut context, 0x2007, 0x12);
            assert_eq!(context.nes_ppu.v.bits(), 0);
            context.nes_ppu.control = crate::registers::PpuControl::from_bits(4);
            context.nes_ppu.v = crate::registers::PpuAddress::from_bits(0xfff0);
            nes_write_ppu_register(&mut context, 0x2007, 0x34);
            assert_eq!(context.nes_ppu.v.bits(), 0x0010);

            nes::nes_deinit(context);
        }
    }
}
