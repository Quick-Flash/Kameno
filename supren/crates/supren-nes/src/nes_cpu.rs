/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::{PrgBank, nes};
use crate::nes_apu::{nes_apu_irq_pending, nes_read_apu_register, nes_write_apu_register};

#[cfg(any(feature = "mapper-all", feature = "mapper1"))]
use crate::nes_mapper::nes_mapper1::nes_mapper1_wram_enabled;

use crate::nes_ppu::{
    PpuMemoryBus, nes_read_ppu_oam_state, nes_read_ppu_status_state, nes_write_ppu_control_state,
    nes_write_ppu_mask_state, nes_write_ppu_oam_address_state, nes_write_ppu_oam_data_state,
    nes_write_ppu_scroll_state,
};

use crate::registers::CpuStatus;

pub const NES_VERCTOR_NMI: i32 = 0xfffa_i32;
pub const NES_VERCTOR_RESET: i32 = 0xfffc_i32;
pub const NES_VERCTOR_IRQBRK: i32 = 0xfffe_i32;
pub const NES_PPU_OAM_SIZE: i32 = 0x100_i32;

fn nes_prg_bank_slice_parts<'a>(
    banks: &[PrgBank; 4],
    mapper31: &'a [u8],
    rom_image: &'a [u8],
    rom_info: &crate::nes::nes_rom_info,
    bank: usize,
) -> Option<&'a [u8]> {
    match *banks.get(bank)? {
        PrgBank::Unmapped => None,
        PrgBank::Rom(offset) => {
            #[cfg(not(target_os = "none"))]
            {
                crate::nes_rom::nes_prg_rom_slice_from(rom_image, rom_info, offset as usize, 0x2000)
            }
            #[cfg(target_os = "none")]
            {
                let _ = (offset, rom_image, rom_info);
                None
            }
        }
        PrgBank::Mapper31(bank) => {
            mapper31.get(usize::from(bank) * 0x2000..(usize::from(bank) + 1) * 0x2000)
        }
    }
}

pub(crate) fn nes_prg_bank_slice<'a>(nes: &'a nes, bank: usize) -> Option<&'a [u8]> {
    #[cfg(not(target_os = "none"))]
    let image = nes.loaded_rom();
    #[cfg(target_os = "none")]
    let image: &[u8] = &[];
    #[cfg(all(feature = "mapper-all", not(target_os = "none")))]
    let mapper31 = nes.nes_mapper.state.mapper31_prg_buf();
    #[cfg(not(all(feature = "mapper-all", not(target_os = "none"))))]
    let mapper31: &[u8] = &[];
    nes_prg_bank_slice_parts(&nes.nes_cpu.prg_banks, mapper31, image, &nes.nes_rom, bank)
}

pub(crate) fn nes_prg_bank_byte(nes: &nes, bank: usize, offset: usize) -> Option<u8> {
    nes_prg_bank_slice(nes, bank)?.get(offset).copied()
}

#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_joypad")
)]
fn nes_read_joypad(nes: &mut nes, address: u16) -> u8 {
    nes.nes_cpu.joypad.read(address)
}

#[inline(always)]
fn nes_read_sram_bus(
    rom_info: &crate::nes::nes_rom_info,
    host: Option<&dyn crate::bus::BusHost>,
    address: u16,
) -> u8 {
    if let Some(host) = host {
        host.ram_read(address & 0x1fff)
    } else {
        crate::nes_rom::nes_sram_read(rom_info, usize::from(address & 0x1fff)).unwrap_or(0)
    }
}

#[inline(always)]
fn nes_write_sram_bus(
    rom_info: &mut crate::nes::nes_rom_info,
    host: Option<&dyn crate::bus::BusHost>,
    address: u16,
    data: u8,
) {
    if let Some(host) = host {
        host.ram_write(address & 0x1fff, data);
    } else {
        crate::nes_rom::nes_sram_write(rom_info, usize::from(address & 0x1fff), data);
    }
    rom_info.sram_dirty = 1;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_write_joypad")
)]
fn nes_write_joypad(nes: &mut nes, data: u8) {
    nes.nes_cpu.joypad.write(data);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_mapper_cpu_tick")
)]
fn nes_mapper_cpu_tick(nes: &mut nes, cycles: u16) {
    if let (true, Some(hook)) = (cycles != 0, nes.nes_mapper.mapper_cpu_clock) {
        // SAFETY: mapper callback is installed by mapper initialization.
        unsafe { hook.call(nes, cycles) };
    }
}
#[inline(never)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_cpu")
)]
fn nes_read_cpu(nes: &mut nes, address: u16) -> u8 {
    #[cfg(test)]
    if crate::cpu_test_bus::active() {
        return nes_read_cpu_inner(nes, address);
    }
    // Cache hits must precede mapped-bus register saves and device decoding.
    // Mapper 235 reads PRG through its own path, which never fills the cache.
    if address >= 0x8000 && nes.nes_cpu.fetch_base == address & 0xfff0 {
        return nes.nes_cpu.fetch_bytes[usize::from(address & 15)];
    }
    if address < 0x2000 {
        return nes.cpu_ram[usize::from(address & 0x07ff)];
    }
    nes_read_cpu_inner(nes, address)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_cpu_inner")
)]
fn nes_read_cpu_inner(nes: &mut nes, address: u16) -> u8 {
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read(address) {
        return value;
    }
    if address >= 0x8000 {
        // Mappers 31 and 235 read PRG their own way; keep that, and the
        // arguments it needs, off every other cartridge's read path.
        #[cfg(all(feature = "mapper-all", not(target_os = "none")))]
        if matches!(
            nes.nes_mapper.state,
            crate::mapper_state::MapperState::Mapper31(_)
                | crate::mapper_state::MapperState::Mapper235(_)
        ) {
            return nes_read_prg_special(nes, address);
        }
        #[cfg(all(feature = "mapper-all", target_os = "none"))]
        if matches!(
            nes.nes_mapper.state,
            crate::mapper_state::MapperState::Mapper235(_)
        ) {
            return nes_read_prg_special(nes, address);
        }
        #[cfg(not(target_os = "none"))]
        let rom_image = nes.rom_image.as_deref().unwrap_or(&[]);
        #[cfg(target_os = "none")]
        let rom_image: &[u8] = &[];
        return nes_read_prg_cpu_parts(
            &mut nes.nes_cpu,
            &[],
            rom_image,
            &nes.nes_rom,
            nes.bus.host,
            &nes.prg_offsets,
            address,
        );
    }
    if address < 0x2000 {
        return nes.cpu_ram[usize::from(address & 0x7ff)];
    }
    match address as i32 & 0xe000_i32 {
        8192 => {
            return match address & 0x7 {
                2 => nes_read_ppu_status_state(&mut nes.nes_ppu),
                4 => nes_read_ppu_oam_state(&mut nes.nes_ppu),
                7 => {
                    let irq_pending = &mut nes.nes_cpu.irq_pending;
                    let host = nes.bus.host;
                    let chr_base = nes.bus.chr_base;
                    #[cfg(not(target_os = "none"))]
                    let rom_image = nes.rom_image.as_deref().unwrap_or(&[]);
                    #[cfg(target_os = "none")]
                    let rom_image: &[u8] = &[];
                    let mut bus = PpuMemoryBus::new(
                        &mut nes.nes_ppu,
                        &mut nes.nes_mapper,
                        &mut nes.nes_rom,
                        rom_image,
                        &mut nes.protection_ram,
                        &nes.chr_offsets,
                        chr_base,
                        host,
                    );
                    bus.read_data_register(irq_pending)
                }
                _ => nes.nes_ppu.oam_addr,
            };
        }
        16384 => {
            if address == 0x4016 || address == 0x4017 {
                return nes_read_joypad(nes, address);
            } else if address < 0x4016 {
                return nes_read_apu_register(&mut nes.nes_apu, address);
            } else if let (true, Some(hook)) = (address >= 0x4020, nes.nes_mapper.mapper_read_apu) {
                return unsafe { hook.call(nes, address) };
            }
            0
        }
        24576 => {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            if matches!(
                nes.nes_mapper.state,
                crate::mapper_state::MapperState::Mapper1(_)
            ) && unsafe { nes_mapper1_wram_enabled(nes) } == 0
            {
                return 0;
            }
            if let Some(read_sram) = nes.nes_mapper.mapper_read_sram {
                return unsafe { read_sram.call(nes, address) };
            }
            nes_read_sram_bus(&nes.nes_rom, nes.bus.host, address)
        }
        _ => (address as i32 >> 8_i32) as u8,
    }
}

/// PRG reads for mappers 31 (PRG from its own buffer) and 235 (open bus in
/// unmapped banks, no fetch cache).
#[cfg(feature = "mapper-all")]
#[cold]
#[inline(never)]
fn nes_read_prg_special(nes: &mut nes, address: u16) -> u8 {
    #[cfg(not(target_os = "none"))]
    let rom_image = nes.rom_image.as_deref().unwrap_or(&[]);
    #[cfg(target_os = "none")]
    let rom_image: &[u8] = &[];
    let (mapper31, mapper235): (&[u8], _) = match &mut nes.nes_mapper.state {
        #[cfg(not(target_os = "none"))]
        crate::mapper_state::MapperState::Mapper31(state) => (&state.prg_buf, None),
        crate::mapper_state::MapperState::Mapper235(state) => (&[], Some(state)),
        _ => (&[], None),
    };
    let Some(mapper235) = mapper235 else {
        return nes_read_prg_cpu_parts(
            &mut nes.nes_cpu,
            mapper31,
            rom_image,
            &nes.nes_rom,
            nes.bus.host,
            &nes.prg_offsets,
            address,
        );
    };
    if let Some(value) = crate::nes_mapper::nes_mapper235::nes_mapper_read_prg(mapper235, address) {
        return value;
    }
    let bank = usize::from((address >> 13) & 3);
    nes_prg_bank_slice_parts(
        &nes.nes_cpu.prg_banks,
        mapper31,
        rom_image,
        &nes.nes_rom,
        bank,
    )
    .and_then(|bytes| bytes.get(usize::from(address & 0x1fff)))
    .copied()
    .unwrap_or(0xff)
}

/// PRG reads use only CPU fetch state and cartridge/bank bus state.
#[inline(always)]
fn nes_read_prg_cpu_parts(
    cpu: &mut crate::nes::nes_cpu,
    mapper31: &[u8],
    rom_image: &[u8],
    rom_info: &crate::nes::nes_rom_info,
    host: Option<&dyn crate::bus::BusHost>,
    prg_offsets: &[u32; 4],
    address: u16,
) -> u8 {
    let bank = usize::from((address >> 13) & 3);
    if cpu.fetch_base == address & 0xfff0 {
        return cpu.fetch_bytes[usize::from(address & 15)];
    }
    let prefetch_needed = address.wrapping_add(1) == cpu.PC && cpu.prefetch_enabled;
    if prefetch_needed {
        let crate::nes::nes_cpu {
            fetch_base,
            fetch_bytes,
            prg_banks,
            ..
        } = cpu;
        return nes_read_prg_prefetch_miss_parts(
            fetch_base,
            fetch_bytes,
            prg_banks,
            mapper31,
            rom_image,
            rom_info,
            host,
            prg_offsets,
            address,
        );
    }
    if let Some(host) = host {
        return host.prg_read(prg_offsets[bank] + u32::from(address & 0x1fff));
    }
    nes_prg_bank_slice_parts(&cpu.prg_banks, mapper31, rom_image, rom_info, bank)
        .and_then(|bytes| bytes.get(usize::from(address & 0x1fff)))
        .copied()
        .unwrap_or(0xff)
}

#[inline(never)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_prg_prefetch_miss")
)]
fn nes_read_prg_prefetch_miss_parts(
    fetch_base: &mut u16,
    fetch_bytes: &mut [u8; 16],
    banks: &[PrgBank; 4],
    mapper31: &[u8],
    rom_image: &[u8],
    rom_info: &crate::nes::nes_rom_info,
    host: Option<&dyn crate::bus::BusHost>,
    prg_offsets: &[u32; 4],
    address: u16,
) -> u8 {
    let bank = usize::from((address >> 13) & 3);
    if let Some(host) = host {
        let base = address & 0xfff0;
        let offset = prg_offsets[bank] + u32::from(base & 0x1fff);
        *fetch_base = 0;
        if host.prg_prefetch(offset, fetch_bytes) {
            *fetch_base = base;
            return fetch_bytes[usize::from(address & 15)];
        }
        return host.prg_read(offset + u32::from(address & 15));
    }
    nes_prg_bank_slice_parts(banks, mapper31, rom_image, rom_info, bank)
        .and_then(|bytes| bytes.get(usize::from(address & 0x1fff)))
        .copied()
        .unwrap_or(0xff)
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_dma_read")
)]
pub(crate) fn nes_cpu_dma_read(nes: &mut nes, address: u16) -> u8 {
    nes_read_cpu_inner(nes, address)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_readw_cpu")
)]
fn nes_readw_cpu(nes: &mut nes, address: u16) -> u16 {
    (nes_read_cpu(nes, address) as i32
        | (nes_read_cpu(nes, (address as i32 + 1_i32) as u16) as u16 as i32) << 8_i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_copy_dma_page")
)]
fn nes_copy_dma_page_parts(
    cpu_ram: &[u8; 2048],
    oam: &mut crate::registers::Oam,
    oam_address: u8,
    prg_banks: &[PrgBank; 4],
    mapper31: &[u8],
    rom_image: &[u8],
    rom_info: &crate::nes::nes_rom_info,
    data: u8,
) -> bool {
    let source = match data >> 5 {
        0 => {
            let start = usize::from(data & 7) << 8;
            let Some(source) = cpu_ram.get(start..start + 256) else {
                return false;
            };
            let mut page = [0; 256];
            page.copy_from_slice(source);
            page
        }
        4..=7 => {
            let bank = usize::from((data >> 4) & 3);
            let offset = usize::from(data & 0x0f) << 8;
            let Some(bank) =
                nes_prg_bank_slice_parts(prg_banks, mapper31, rom_image, rom_info, bank)
            else {
                return false;
            };
            let Some(source) = bank.get(offset..offset + 256) else {
                return false;
            };
            let mut page = [0; 256];
            page.copy_from_slice(source);
            page
        }
        _ => return false,
    };

    let offset = usize::from(oam_address);
    let destination = oam.bytes_mut();
    let first_len = 256 - offset;
    destination[offset..].copy_from_slice(&source[..first_len]);
    destination[..offset].copy_from_slice(&source[first_len..]);
    true
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dma_needs_bus_read")
)]
fn nes_dma_needs_bus_read(
    mapper_prg_read: bool,
    host: Option<&dyn crate::bus::BusHost>,
    data: u8,
) -> bool {
    let page = data as i32 >> 5_i32;
    if page >= 4 && mapper_prg_read {
        return true;
    }
    page >= 3 && host.is_some()
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_write_cpu")
)]
fn nes_write_cpu(nes: &mut nes, mut address: u16, mut data: u8) {
    {
        let cpu = &mut nes.nes_cpu;
        cpu.write_burst = cpu.write_burst.wrapping_add(1);
    }
    #[cfg(test)]
    if crate::cpu_test_bus::write(address, data) {
        return;
    }
    match address as i32 & 0xe000_i32 {
        0 => {
            nes.cpu_ram[usize::from(address & 0x7ff)] = data;
            return;
        }
        8192 => {
            match address & 0x7 {
                0 => nes_write_ppu_control_state(
                    &mut nes.nes_ppu,
                    &mut nes.nes_cpu.irq_nmi_delay,
                    data,
                ),
                1 => nes_write_ppu_mask_state(&mut nes.nes_ppu, data),
                3 => nes_write_ppu_oam_address_state(&mut nes.nes_ppu, data),
                4 => nes_write_ppu_oam_data_state(&mut nes.nes_ppu, data),
                5 => nes_write_ppu_scroll_state(&mut nes.nes_ppu, data),
                6 | 7 => {
                    let irq_pending = &mut nes.nes_cpu.irq_pending;
                    let host = nes.bus.host;
                    let chr_base = nes.bus.chr_base;
                    #[cfg(not(target_os = "none"))]
                    let rom_image = nes.rom_image.as_deref().unwrap_or(&[]);
                    #[cfg(target_os = "none")]
                    let rom_image: &[u8] = &[];
                    let mut bus = PpuMemoryBus::new(
                        &mut nes.nes_ppu,
                        &mut nes.nes_mapper,
                        &mut nes.nes_rom,
                        rom_image,
                        &mut nes.protection_ram,
                        &nes.chr_offsets,
                        chr_base,
                        host,
                    );
                    if address & 7 == 6 {
                        bus.write_address_register(irq_pending, data);
                    } else {
                        bus.write_data_register(irq_pending, data);
                    }
                }
                _ => {}
            }
            return;
        }
        16384 => {
            if let (true, Some(hook)) = (
                (address as u32) < 0x4018_u32,
                nes.nes_mapper.mapper_io_write,
            ) {
                // SAFETY: mapper setup installs this callback before emulation.
                unsafe { hook.call(nes, address, data) };
            }
            if address as i32 == 0x4016_i32 {
                nes_write_joypad(nes, data);
            } else if address as i32 == 0x4014_i32 {
                let dma_odd_cycle: u8 = (nes.nes_cpu.cycles as u32 & 1_u32) as u8;
                #[cfg(feature = "mapper-all")]
                let mapper_prg_read = matches!(
                    nes.nes_mapper.state,
                    crate::mapper_state::MapperState::Mapper235(_)
                );
                #[cfg(not(feature = "mapper-all"))]
                let mapper_prg_read = false;
                let copied_page = if nes_dma_needs_bus_read(mapper_prg_read, nes.bus.host, data) {
                    false
                } else {
                    #[cfg(all(feature = "mapper-all", not(target_os = "none")))]
                    let mapper31 = nes.nes_mapper.state.mapper31_prg_buf();
                    #[cfg(not(all(feature = "mapper-all", not(target_os = "none"))))]
                    let mapper31: &[u8] = &[];
                    #[cfg(not(target_os = "none"))]
                    let rom_image = nes.rom_image.as_deref().unwrap_or(&[]);
                    #[cfg(target_os = "none")]
                    let rom_image: &[u8] = &[];
                    nes_copy_dma_page_parts(
                        &nes.cpu_ram,
                        &mut nes.nes_ppu.oam,
                        nes.nes_ppu.oam_addr,
                        &nes.nes_cpu.prg_banks,
                        mapper31,
                        rom_image,
                        &nes.nes_rom,
                        data,
                    )
                };
                if !copied_page {
                    let base: u16 = ((data as u16 as i32) << 8_i32) as u16;
                    let mut i: u16 = 0_u16;
                    while (i as i32) < NES_PPU_OAM_SIZE as u16 as i32 {
                        let value = nes_read_cpu(nes, (base as i32 + i as i32) as u16);
                        let oam_address = (nes.nes_ppu.oam_addr as i32 + i as i32) as u8;
                        nes.nes_ppu.oam.write(oam_address, value);
                        i = i.wrapping_add(1);
                    }
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 513_i32) as u16;
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + dma_odd_cycle as i32) as u16;
            } else if (address as i32) < 0x4016_i32 || address as i32 == 0x4017_i32 {
                let frame_rate = nes.timing.frame_rate;
                nes_write_apu_register(&mut nes.nes_apu, frame_rate, address, data);
            } else if let (true, Some(hook)) =
                (address as i32 >= 0x4020_i32, nes.nes_mapper.mapper_apu)
            {
                // SAFETY: mapper setup installs this callback before emulation.
                unsafe { hook.call(nes, address, data) };
            }
            return;
        }
        24576 => {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            // SAFETY: mapper 1 state exists when mapper number is 1.
            if matches!(
                nes.nes_mapper.state,
                crate::mapper_state::MapperState::Mapper1(_)
            ) && unsafe { nes_mapper1_wram_enabled(nes) } == 0
            {
                return;
            }
            let mapper_sram = (nes).nes_mapper.mapper_sram;
            if let Some(write_sram) = mapper_sram {
                // SAFETY: mapper setup installs callbacks with valid NES state.
                unsafe { write_sram.call(nes, address, data) };
            }
            nes_write_sram_bus(&mut nes.nes_rom, nes.bus.host, address, data);
            return;
        }
        32768 | 40960 | 49152 | 57344 => {
            if let Some(hook) = nes.nes_mapper.mapper_write {
                // SAFETY: mapper setup installs this callback before emulation.
                unsafe { hook.call(nes, address, data) };
            }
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
fn nes_dummy_read(nes: &mut nes) {
    let pc = nes.nes_cpu.PC;
    nes_read_cpu(nes, pc);
}
#[inline(always)]
fn nes_imm(program_counter: &mut u16) -> u16 {
    let address = *program_counter;
    *program_counter = program_counter.wrapping_add(1);
    address
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rel")
)]
fn nes_rel(nes: &mut nes) -> u16 {
    let fresh10 = nes.nes_cpu.PC;
    nes.nes_cpu.PC = nes.nes_cpu.PC.wrapping_add(1);
    let data: i8 = nes_read_cpu(nes, fresh10) as i8;
    (nes.nes_cpu.PC as i32 + data as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abs")
)]
fn nes_abs(nes: &mut nes) -> u16 {
    let fresh7 = nes.nes_cpu.PC;
    nes.nes_cpu.PC = nes.nes_cpu.PC.wrapping_add(1);
    let low_byte: u8 = nes_read_cpu(nes, fresh7);
    let fresh8 = nes.nes_cpu.PC;
    nes.nes_cpu.PC = nes.nes_cpu.PC.wrapping_add(1);
    let high_byte: u16 = ((nes_read_cpu(nes, fresh8) as i32) << 8_i32) as u16;
    (high_byte as i32 | low_byte as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abx")
)]
fn nes_abx(nes: &mut nes) -> u16 {
    let base_address: u16 = nes_abs(nes);
    let address: u16 = (base_address as i32 + nes.nes_cpu.X as i32) as u16;
    if address as i32 >> 8_i32 != base_address as i32 >> 8_i32 {
        nes.nes_cpu.cycles = nes.nes_cpu.cycles.wrapping_add(1);
    }
    address
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abx2")
)]
fn nes_abx2(nes: &mut nes) -> u16 {
    let base_address: u16 = nes_abs(nes);
    (base_address as i32 + nes.nes_cpu.X as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_aby")
)]
fn nes_aby(nes: &mut nes) -> u16 {
    let base_address: u16 = nes_abs(nes);
    let address: u16 = (base_address as i32 + nes.nes_cpu.Y as i32) as u16;
    if address as i32 >> 8_i32 != base_address as i32 >> 8_i32 {
        nes.nes_cpu.cycles = nes.nes_cpu.cycles.wrapping_add(1);
    }
    address
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_aby2")
)]
fn nes_aby2(nes: &mut nes) -> u16 {
    let base_address: u16 = nes_abs(nes);
    (base_address as i32 + nes.nes_cpu.Y as i32) as u16
}
#[inline]
fn nes_zp(nes: &mut nes) -> u16 {
    let address = nes_imm(&mut nes.nes_cpu.PC);
    nes_read_cpu(nes, address) as u16
}
#[inline]
fn nes_zpx(nes: &mut nes) -> u16 {
    (nes_zp(nes) as i32 + nes.nes_cpu.X as i32 & 0xff_i32) as u16
}
#[inline]
fn nes_zpy(nes: &mut nes) -> u16 {
    (nes_zp(nes) as i32 + nes.nes_cpu.Y as i32 & 0xff_i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izx")
)]
fn nes_izx(nes: &mut nes) -> u16 {
    let address = (nes_zp(nes) as u8).wrapping_add(nes.nes_cpu.X);
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    nes_read_zero_page_pointer(&mut bus, address)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izy")
)]
fn nes_izy(nes: &mut nes) -> u16 {
    let pointer = nes_zp(nes) as u8;
    let cpu = &mut nes.nes_cpu;
    let y = cpu.Y;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    let address = nes_read_zero_page_pointer(&mut bus, pointer);
    drop(bus);
    if address as i32 >> 8_i32 != (address as i32 + y as i32) >> 8_i32 {
        cpu.cycles = cpu.cycles.wrapping_add(1);
    }
    (address as i32 + y as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izy2")
)]
fn nes_izy2(nes: &mut nes) -> u16 {
    let pointer = nes_zp(nes) as u8;
    let cpu = &mut nes.nes_cpu;
    let y = cpu.Y;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    let address = nes_read_zero_page_pointer(&mut bus, pointer);
    (address as i32 + y as i32) as u16
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ind")
)]
fn nes_ind(nes: &mut nes) -> u16 {
    let address: u16 = nes_abs(nes);
    (nes_read_cpu(nes, address) as i32
        | (nes_read_cpu(
            nes,
            (address as i32 & 0xff00_i32 | address as i32 + 1_i32 & 0xff_i32) as u16,
        ) as u16 as i32)
            << 8_i32) as u16
}
trait CpuBus {
    fn read(&mut self, address: u16) -> u8;
    fn write(&mut self, address: u16, value: u8);
}

#[inline]
fn nes_read_zero_page_pointer(bus: &mut impl CpuBus, address: u8) -> u16 {
    let low = u16::from(bus.read(u16::from(address)));
    let high = u16::from(bus.read(u16::from(address.wrapping_add(1))));
    low | high << 8
}

#[inline]
fn nes_stack_read(bus: &mut impl CpuBus, stack_pointer: u8) -> u8 {
    bus.read(0x100 | u16::from(stack_pointer))
}

#[inline]
fn nes_stack_write(bus: &mut impl CpuBus, stack_pointer: u8, value: u8) {
    bus.write(0x100 | u16::from(stack_pointer), value);
}

/// Internal-RAM bus used by the disjoint zero-page instruction slice.
struct CpuRamBus<'a> {
    ram: &'a mut [u8; 2048],
}

impl CpuBus for CpuRamBus<'_> {
    #[inline]
    fn read(&mut self, address: u16) -> u8 {
        let offset = usize::from(address & 0x07ff);
        #[cfg(test)]
        if let Some(value) = crate::cpu_test_bus::read(u16::from(address)) {
            return value;
        }
        self.ram[offset]
    }

    #[inline]
    fn write(&mut self, address: u16, value: u8) {
        let offset = usize::from(address & 0x07ff);
        #[cfg(test)]
        if crate::cpu_test_bus::write(address, value) {
            return;
        }
        self.ram[offset] = value;
    }
}

#[inline]
fn nes_load_zero_page(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    bus: &mut impl CpuBus,
    address: u8,
) {
    nes_load_value_parts(accumulator, status, bus.read(u16::from(address)));
}

#[inline]
fn nes_load_value_parts(accumulator: &mut u8, status: &mut CpuStatus, value: u8) {
    nes_transfer_register(accumulator, status, value, true);
}

#[inline]
fn nes_store_zero_page(value: u8, bus: &mut impl CpuBus, address: u8) {
    bus.write(u16::from(address), value);
}

#[derive(Copy, Clone)]
enum LogicOperation {
    Ora,
    And,
    Eor,
}

/// Zero-page logical operations use disjoint CPU register and RAM borrows.
#[inline]
fn nes_logic_zero_page<B: CpuBus>(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
    operation: LogicOperation,
) {
    nes_logic_value(accumulator, status, bus.read(u16::from(address)), operation);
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
fn nes_arithmetic_zero_page<B: CpuBus>(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
    operation: ArithmeticOperation,
) {
    nes_arithmetic_value(accumulator, status, bus.read(u16::from(address)), operation);
}

/// RMW operations preserve the 6502's read, old-value write, final write order.
#[inline]
fn nes_shift_zero_page<B: CpuBus>(
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
    operation: ShiftOperation,
) {
    let address = u16::from(address);
    let value = bus.read(address);
    bus.write(address, value);
    let (result, carry) = nes_shift_value(value, status.contains(CpuStatus::CARRY), operation);
    status.set(CpuStatus::CARRY, carry);
    bus.write(address, result);
    status.update_nz(result);
}

#[inline]
fn nes_rmw_shift_logic_zero_page<B: CpuBus>(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
    shift: ShiftOperation,
    logic: LogicOperation,
) {
    let address = u16::from(address);
    let value = bus.read(address);
    bus.write(address, value);
    let (result, carry) = nes_shift_value(value, status.contains(CpuStatus::CARRY), shift);
    status.set(CpuStatus::CARRY, carry);
    bus.write(address, result);
    nes_logic_value(accumulator, status, result, logic);
}

#[inline]
fn nes_rmw_rra_zero_page<B: CpuBus>(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
) {
    let address = u16::from(address);
    let value = bus.read(address);
    bus.write(address, value);
    let (result, carry) = nes_shift_value(
        value,
        status.contains(CpuStatus::CARRY),
        ShiftOperation::Ror,
    );
    status.set(CpuStatus::CARRY, carry);
    bus.write(address, result);
    nes_arithmetic_value(accumulator, status, result, ArithmeticOperation::Adc);
}

#[inline]
fn nes_rmw_dcp_zero_page<B: CpuBus>(
    accumulator: u8,
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
) {
    let address = u16::from(address);
    let value = bus.read(address);
    bus.write(address, value);
    let result = nes_increment_value(value, IncrementOperation::Decrement);
    bus.write(address, result);
    nes_compare_value(accumulator, status, result);
}

#[inline]
fn nes_rmw_isc_zero_page<B: CpuBus>(
    accumulator: &mut u8,
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
) {
    let address = u16::from(address);
    let value = bus.read(address);
    bus.write(address, value);
    let result = nes_increment_value(value, IncrementOperation::Increment);
    bus.write(address, result);
    nes_arithmetic_value(accumulator, status, result, ArithmeticOperation::Sbc);
}

#[inline]
fn nes_increment_zero_page<B: CpuBus>(
    status: &mut CpuStatus,
    bus: &mut B,
    address: u8,
    operation: IncrementOperation,
) {
    let address = u16::from(address);
    let value = bus.read(address);
    bus.write(address, value);
    let result = nes_increment_value(value, operation);
    bus.write(address, result);
    status.update_nz(result);
}

#[inline]
fn nes_push_nmi_state(sp: &mut u8, pc: u16, status: &mut CpuStatus, bus: &mut impl CpuBus) {
    let high_sp = *sp;
    *sp = sp.wrapping_sub(1);
    bus.write(0x100 | u16::from(high_sp), (pc >> 8) as u8);
    let low_sp = *sp;
    *sp = sp.wrapping_sub(1);
    bus.write(0x100 | u16::from(low_sp), pc as u8);
    status.set(CpuStatus::UNUSED, true);
    status.set(CpuStatus::BREAK, false);
    let status_sp = *sp;
    *sp = sp.wrapping_sub(1);
    bus.write(0x100 | u16::from(status_sp), status.bits());
    status.set(CpuStatus::INTERRUPT_DISABLE, true);
}

#[inline(always)]
fn nes_push_irq_state(cpu: &mut crate::nes::nes_cpu, ram: &mut [u8; 2048]) {
    let high_sp = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(high_sp, (cpu.PC >> 8) as u8);
    ram[0x100 + usize::from(high_sp)] = (cpu.PC >> 8) as u8;

    let low_sp = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(low_sp, cpu.PC as u8);
    ram[0x100 + usize::from(low_sp)] = cpu.PC as u8;

    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.status.set(CpuStatus::BREAK, false);
    let status_sp = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(status_sp, cpu.status.bits());
    ram[0x100 + usize::from(status_sp)] = cpu.status.bits();
    cpu.status.set(CpuStatus::INTERRUPT_DISABLE, true);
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rmw_read")
)]
fn nes_rmw_read(nes: &mut nes, address: u16) -> u8 {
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
fn nes_shift_memory(nes: &mut nes, address: u16, operation: ShiftOperation) {
    let value = nes_rmw_read(nes, address);
    let (result, carry) = nes_shift_value(
        value,
        nes.nes_cpu.status.contains(CpuStatus::CARRY),
        operation,
    );
    nes.nes_cpu.status.set(CpuStatus::CARRY, carry);
    nes_write_cpu(nes, address, result);
    nes.nes_cpu.status.update_nz(result);
}

#[inline]
fn nes_rmw_shift_logic(nes: &mut nes, address: u16, shift: ShiftOperation, logic: LogicOperation) {
    let value = nes_rmw_read(nes, address);
    let (result, carry) =
        nes_shift_value(value, nes.nes_cpu.status.contains(CpuStatus::CARRY), shift);
    nes.nes_cpu.status.set(CpuStatus::CARRY, carry);
    nes_write_cpu(nes, address, result);
    let cpu = &mut nes.nes_cpu;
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
fn nes_load_value(cpu: &mut crate::nes::nes_cpu, value: u8, register: CpuRegister) {
    let destination = match register {
        CpuRegister::Accumulator => &mut cpu.A,
        CpuRegister::X => &mut cpu.X,
        CpuRegister::Y => &mut cpu.Y,
    };
    nes_transfer_register(destination, &mut cpu.status, value, true);
}

#[inline]
fn nes_store_value(cpu: &crate::nes::nes_cpu, register: CpuRegister) -> u8 {
    let value = match register {
        CpuRegister::Accumulator => cpu.A,
        CpuRegister::X => cpu.X,
        CpuRegister::Y => cpu.Y,
    };
    value
}

#[inline]
fn nes_set_flag(status: &mut CpuStatus, flag: u8, value: bool) {
    status.set(flag, value);
}

#[inline]
fn nes_increment_memory(nes: &mut nes, address: u16, operation: IncrementOperation) {
    let value = nes_increment_value(nes_rmw_read(nes, address), operation);
    nes_write_cpu(nes, address, value);
    nes.nes_cpu.status.update_nz(value);
}

#[inline]
fn nes_rmw_rra(nes: &mut nes, address: u16) {
    let value = nes_rmw_read(nes, address);
    let (result, rotate_carry) = nes_shift_value(
        value,
        nes.nes_cpu.status.contains(CpuStatus::CARRY),
        ShiftOperation::Ror,
    );
    nes.nes_cpu.status.set(CpuStatus::CARRY, rotate_carry);
    nes_write_cpu(nes, address, result);
    let cpu = &mut nes.nes_cpu;
    nes_arithmetic_value(
        &mut cpu.A,
        &mut cpu.status,
        result,
        ArithmeticOperation::Adc,
    );
}

#[inline]
fn nes_rmw_dcp(nes: &mut nes, address: u16) {
    let result = nes_increment_value(nes_rmw_read(nes, address), IncrementOperation::Decrement);
    nes_write_cpu(nes, address, result);
    let cpu = &mut nes.nes_cpu;
    nes_compare_value(cpu.A, &mut cpu.status, result);
}

#[inline]
fn nes_rmw_isc(nes: &mut nes, address: u16) {
    let result = nes_increment_value(nes_rmw_read(nes, address), IncrementOperation::Increment);
    nes_write_cpu(nes, address, result);
    let cpu = &mut nes.nes_cpu;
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
fn nes_pla(nes: &mut nes, address: u16) {
    nes_dummy_read(nes);
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    nes_pla_parts(cpu, &mut bus);
}

#[inline]
fn nes_pla_parts(cpu: &mut crate::nes::nes_cpu, bus: &mut impl CpuBus) {
    cpu.SP = cpu.SP.wrapping_add(1);
    cpu.A = nes_stack_read(bus, cpu.SP);
    cpu.status.update_nz(cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_pha")
)]
fn nes_pha(nes: &mut nes, address: u16) {
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    nes_pha_parts(cpu, &mut bus);
}

#[inline]
fn nes_pha_parts(cpu: &mut crate::nes::nes_cpu, bus: &mut impl CpuBus) {
    let stack_pointer = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    nes_stack_write(bus, stack_pointer, cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_plp")
)]
fn nes_plp(nes: &mut nes, address: u16) {
    nes_dummy_read(nes);
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    nes_plp_parts(cpu, &mut bus);
}

#[inline]
fn nes_plp_parts(cpu: &mut crate::nes::nes_cpu, bus: &mut impl CpuBus) {
    cpu.SP = cpu.SP.wrapping_add(1);
    cpu.status = CpuStatus::from_bits(nes_stack_read(bus, cpu.SP));
    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.status.set(CpuStatus::BREAK, false);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_php")
)]
fn nes_php(nes: &mut nes, address: u16) {
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    nes_php_parts(cpu, &mut bus);
}

#[inline]
fn nes_php_parts(cpu: &mut crate::nes::nes_cpu, bus: &mut impl CpuBus) {
    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.status.set(CpuStatus::BREAK, true);
    let stack_pointer = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    nes_stack_write(bus, stack_pointer, cpu.status.bits());
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_branch")
)]
fn nes_branch(nes: &mut nes, address: u16) {
    nes_dummy_read(nes);
    let pc_old: u16 = nes.nes_cpu.PC;
    nes.nes_cpu.PC = address;
    nes.nes_cpu.cycles = nes.nes_cpu.cycles.wrapping_add(1);
    if (nes.nes_cpu.PC as i32 ^ pc_old as i32) >> 8_i32 != 0 {
        nes_dummy_read(nes);
        nes.nes_cpu.cycles = nes.nes_cpu.cycles.wrapping_add(1);
    }
}
#[inline]
fn nes_branch_if(nes: &mut nes, address: u16, condition: bool) {
    if condition {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_brk")
)]
fn nes_brk(nes: &mut nes, address: u16) {
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    nes_brk_parts(cpu, &mut bus);
    drop(bus);
    nes.nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_IRQBRK as u16);
}

#[inline]
fn nes_brk_parts(cpu: &mut crate::nes::nes_cpu, bus: &mut impl CpuBus) {
    cpu.PC = cpu.PC.wrapping_add(1);
    let high_sp = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    nes_stack_write(bus, high_sp, (cpu.PC >> 8) as u8);
    let low_sp = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    nes_stack_write(bus, low_sp, cpu.PC as u8);
    cpu.status.set(CpuStatus::BREAK, true);
    let status_sp = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    nes_stack_write(bus, status_sp, cpu.status.bits());
    cpu.status.set(CpuStatus::INTERRUPT_DISABLE, true);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rti")
)]
fn nes_rti(nes: &mut nes, address: u16) {
    nes_dummy_read(nes);
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    cpu.PC = nes_rti_parts(cpu, &mut bus);
}

#[inline]
fn nes_rti_parts(cpu: &mut crate::nes::nes_cpu, bus: &mut impl CpuBus) -> u16 {
    cpu.SP = cpu.SP.wrapping_add(1);
    cpu.status = CpuStatus::from_bits(nes_stack_read(bus, cpu.SP));
    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.SP = cpu.SP.wrapping_add(1);
    let low = nes_stack_read(bus, cpu.SP);
    cpu.SP = cpu.SP.wrapping_add(1);
    let high = nes_stack_read(bus, cpu.SP);
    (u16::from(high) << 8) | u16::from(low)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_jsr")
)]
fn nes_jsr(nes: &mut nes, address: u16) {
    nes_dummy_read(nes);
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    nes_jsr_parts(cpu, &mut bus, address);
}

#[inline]
fn nes_jsr_parts(cpu: &mut crate::nes::nes_cpu, bus: &mut impl CpuBus, address: u16) {
    let return_address = cpu.PC.wrapping_sub(1);
    let high_sp = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    nes_stack_write(bus, high_sp, (return_address >> 8) as u8);
    let low_sp = cpu.SP;
    cpu.SP = cpu.SP.wrapping_sub(1);
    nes_stack_write(bus, low_sp, return_address as u8);
    cpu.PC = address;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rts")
)]
fn nes_rts(nes: &mut nes, address: u16) {
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    cpu.PC = nes_rts_parts(cpu, &mut bus);
    drop(bus);
    nes_dummy_read(nes);
    nes_dummy_read(nes);
    nes.nes_cpu.PC = nes.nes_cpu.PC.wrapping_add(1);
}

#[inline]
fn nes_rts_parts(cpu: &mut crate::nes::nes_cpu, bus: &mut impl CpuBus) -> u16 {
    cpu.SP = cpu.SP.wrapping_add(1);
    let low = nes_stack_read(bus, cpu.SP);
    cpu.SP = cpu.SP.wrapping_add(1);
    let high = nes_stack_read(bus, cpu.SP);
    (u16::from(high) << 8) | u16::from(low)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_jmp")
)]
fn nes_jmp(nes: &mut nes, address: u16) {
    nes.nes_cpu.PC = address;
}
#[inline]
fn nes_bit_value(accumulator: u8, status: &mut CpuStatus, operand: u8) {
    status.set(CpuStatus::NEGATIVE, operand & CpuStatus::NEGATIVE != 0);
    status.set(CpuStatus::OVERFLOW, operand & CpuStatus::OVERFLOW != 0);
    status.set(CpuStatus::ZERO, accumulator & operand == 0);
}

#[inline]
fn nes_bit_cpu(cpu: &mut crate::nes::nes_cpu, operand: u8) {
    nes_bit_value(cpu.A, &mut cpu.status, operand);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_nop")
)]
fn nes_nop(_address: u16) {}
#[inline]
fn nes_sax_value(cpu: &crate::nes::nes_cpu) -> u8 {
    cpu.A & cpu.X
}
#[inline]
fn nes_lax_value(accumulator: &mut u8, x: &mut u8, status: &mut CpuStatus, operand: u8) {
    *accumulator = operand;
    *x = operand;
    status.update_nz(operand);
}

#[inline]
fn nes_lax_cpu(cpu: &mut crate::nes::nes_cpu, operand: u8) {
    nes_lax_value(&mut cpu.A, &mut cpu.X, &mut cpu.status, operand);
}
#[inline]
fn nes_anc_cpu(cpu: &mut crate::nes::nes_cpu, operand: u8) {
    cpu.A &= operand;
    cpu.status.update_nz(cpu.A);
    cpu.status.set(CpuStatus::CARRY, cpu.A & 0x80 != 0);
}
#[inline]
fn nes_alr_cpu(cpu: &mut crate::nes::nes_cpu, operand: u8) {
    cpu.A &= operand;
    cpu.status.set(CpuStatus::CARRY, cpu.A & 1 != 0);
    cpu.A >>= 1;
    cpu.status.update_nz(cpu.A);
}
#[inline]
fn nes_arr_cpu(cpu: &mut crate::nes::nes_cpu, operand: u8) {
    cpu.A &= operand;
    cpu.A = (cpu.A >> 1) | (u8::from(cpu.status.contains(CpuStatus::CARRY)) << 7);
    cpu.status.update_nz(cpu.A);
    cpu.status.set(CpuStatus::CARRY, cpu.A & 0x40 != 0);
    cpu.status
        .set(CpuStatus::OVERFLOW, ((cpu.A >> 5) ^ (cpu.A >> 6)) & 1 != 0);
}
#[inline]
fn nes_xaa_cpu(cpu: &mut crate::nes::nes_cpu, operand: u8) {
    cpu.A &= cpu.X & operand;
    cpu.status.update_nz(cpu.A);
}
#[inline]
fn nes_axs_cpu(cpu: &mut crate::nes::nes_cpu, operand: u8) {
    let data = u16::from(cpu.A & cpu.X).wrapping_sub(u16::from(operand));
    cpu.X = data as u8;
    cpu.status.update_nz(cpu.X);
    cpu.status.set(CpuStatus::CARRY, data & 0x8000 == 0);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ahx")
)]
fn nes_ahx(nes: &mut nes, address: u16) {
    let base_address: u16 = (address as i32 - nes.nes_cpu.Y as i32) as u16;
    let value: u8 = (nes.nes_cpu.A as i32
        & nes.nes_cpu.X as i32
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
fn nes_shy(nes: &mut nes, base_address: u16) {
    let address: u16 = (base_address as i32 + nes.nes_cpu.X as i32) as u16;
    let value: u8 = (nes.nes_cpu.Y as i32 & ((base_address as i32 >> 8_i32) + 1_i32)) as u8;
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
fn nes_shx(nes: &mut nes, base_address: u16) {
    let address: u16 = (base_address as i32 + nes.nes_cpu.Y as i32) as u16;
    let value: u8 = (nes.nes_cpu.X as i32 & ((base_address as i32 >> 8_i32) + 1_i32)) as u8;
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
fn nesas(nes: &mut nes, address: u16) {
    let base_address: u16 = (address as i32 - nes.nes_cpu.Y as i32) as u16;
    nes.nes_cpu.SP = (nes.nes_cpu.A as i32 & nes.nes_cpu.X as i32) as u8;
    let value: u8 = (nes.nes_cpu.SP as i32 & ((base_address as i32 >> 8_i32) + 1_i32)) as u8;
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
fn nes_las_cpu(cpu: &mut crate::nes::nes_cpu, operand: u8) {
    cpu.SP = operand & cpu.SP;
    cpu.X = cpu.SP;
    cpu.A = cpu.X;
    cpu.status.update_nz(cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_nmi")
)]
fn nes_nmi(nes: &mut nes) {
    let cpu = &mut nes.nes_cpu;
    let mut bus = CpuRamBus {
        ram: &mut nes.cpu_ram,
    };
    nes_push_nmi_state(&mut cpu.SP, cpu.PC, &mut cpu.status, &mut bus);
    drop(bus);
    nes.nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_NMI as u16);
    nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
    nes_mapper_cpu_tick(nes, 7_u16);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_irq")
)]
pub(crate) fn nes_cpu_irq(nes: &mut nes) {
    nes_cpu_irq_state(&mut nes.nes_cpu);
}

#[inline]
fn nes_cpu_irq_state(cpu: &mut crate::nes::nes_cpu) {
    cpu.irq_pending = 1_u8;
}
pub(crate) fn nes_cpu_reset(nes: &mut nes) {
    nes.nes_cpu.prefetch_enabled = nes.bus.host.is_some_and(|host| host.supports_prefetch());
    nes.nes_cpu.status.set(CpuStatus::INTERRUPT_DISABLE, true);
    nes.nes_cpu.SP = (nes.nes_cpu.SP as i32 - 3_i32) as u8;
    nes_write_cpu(nes, 0x4015_u16, 0_u8);
    nes.nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_RESET as u16);
    nes.nes_cpu.cycles = 7_u16;
}

#[cfg(test)]
mod bus_callback_tests {
    use super::{
        CpuRamBus, CpuRegister, nes_copy_dma_page_parts, nes_cpu_dma_read, nes_prg_bank_byte,
        nes_prg_bank_slice, nes_read_cpu, nes_read_cpu_inner, nes_write_cpu,
    };
    use crate::{bus::BusHost, nes, nes_mapper, registers::CpuStatus};
    use core::cell::RefCell;
    use std::rc::Rc;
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

    std::thread_local! {
        static ACTIVE_BUS: RefCell<Option<Rc<RefCell<MockBus>>>> = const { RefCell::new(None) };
    }

    fn active_bus() -> Rc<RefCell<MockBus>> {
        ACTIVE_BUS.with(|slot| Rc::clone(slot.borrow().as_ref().expect("CPU test bus installed")))
    }

    fn prg_read(_data: &mut (), offset: u32) -> u8 {
        let bus = active_bus();
        let mut bus = bus.borrow_mut();
        bus.prg_reads.push(offset);
        bus.prg[offset as usize]
    }

    fn prg_prefetch(_data: &mut (), offset: u32, out: &mut [u8; 16]) -> bool {
        let bus = active_bus();
        let mut bus = bus.borrow_mut();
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

    fn ram_read(_data: &mut (), offset: u16) -> u8 {
        let bus = active_bus();
        let mut bus = bus.borrow_mut();
        bus.ram_reads.push(offset);
        bus.ram[offset as usize]
    }

    fn ram_write(_data: &mut (), offset: u16, value: u8) {
        let bus = active_bus();
        let mut bus = bus.borrow_mut();
        bus.ram_writes.push((offset, value));
        bus.ram[offset as usize] = value;
    }

    struct MockBusHost {
        prefetch: bool,
    }
    impl BusHost for MockBusHost {
        fn supports_prefetch(&self) -> bool {
            self.prefetch
        }
        fn prg_read(&self, offset: u32) -> u8 {
            prg_read(&mut (), offset)
        }
        fn ram_read(&self, offset: u16) -> u8 {
            ram_read(&mut (), offset)
        }
        fn ram_write(&self, offset: u16, value: u8) {
            ram_write(&mut (), offset, value)
        }
        fn prg_prefetch(&self, offset: u32, out: &mut [u8; 16]) -> bool {
            if self.prefetch {
                prg_prefetch(&mut (), offset, out)
            } else {
                false
            }
        }
        fn chr_read(&self, _: u32) -> u8 {
            panic!("CPU bus test unexpectedly read CHR")
        }
        fn chr_write(&self, _: u32, _: u8) {
            panic!("CPU bus test unexpectedly wrote CHR")
        }
    }
    static BUS_NO_PREFETCH: MockBusHost = MockBusHost { prefetch: false };
    static BUS_PREFETCH: MockBusHost = MockBusHost { prefetch: true };

    fn install_bus(nes: &mut nes::nes<'_>, bus: &Rc<RefCell<MockBus>>, prefetch: bool) {
        ACTIVE_BUS.with(|slot| slot.replace(Some(Rc::clone(bus))));
        nes.nes_cpu.prefetch_enabled = prefetch;
        nes.bus = crate::bus::BusCallbacks {
            host: Some(if prefetch {
                &BUS_PREFETCH
            } else {
                &BUS_NO_PREFETCH
            }),
            prg_base: 0,
            chr_base: 0,
        };
    }

    fn new_context() -> alloc::boxed::Box<nes::nes<'static>> {
        nes::nes_init()
    }

    #[test]
    fn zero_page_asl_keeps_disjoint_bus_order() {
        let mut nes = new_context();
        let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
        {
            let mut memory = bus.borrow_mut();
            memory.initialize(0x8000, 0x06); // ASL $zp
            memory.initialize(0x8001, 0x42);
            memory.initialize(0x0042, 0x81);
        }
        nes.nes_cpu.PC = 0x8000;
        nes.nes_cpu.cycles = 0;
        let _active = crate::cpu_test_bus::activate(&bus);
        // SAFETY: active flat bus handles every CPU-visible access.
        super::nes_opcode(&mut nes, 1);
        drop(_active);

        let memory = bus.borrow();
        assert_eq!(
            memory.accesses,
            [
                crate::cpu_test_bus::BusAccess {
                    address: 0x8000,
                    data: 0x06,
                    write: false,
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x8001,
                    data: 0x42,
                    write: false,
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x0042,
                    data: 0x81,
                    write: false,
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x0042,
                    data: 0x81,
                    write: true,
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x0042,
                    data: 0x02,
                    write: true,
                },
            ]
        );
        assert_eq!(memory.memory[0x42], 0x02);
        assert!(nes.nes_cpu.status.contains(CpuStatus::CARRY));
        assert!(!nes.nes_cpu.status.contains(CpuStatus::NEGATIVE));
        assert!(!nes.nes_cpu.status.contains(CpuStatus::ZERO));
        drop(memory);
        nes::nes_deinit(nes);
    }

    #[test]
    fn zero_page_undocumented_rmw_helpers_keep_bus_order() {
        for (opcode, initial, expected) in [
            (0xc7, 0x05, 0x04), // DCP $zp
            (0x67, 0x03, 0x81), // RRA $zp, carry set
            (0xe7, 0xff, 0x00), // ISC $zp
            (0xe6, 0x7f, 0x80), // INC $zp
        ] {
            let mut nes = new_context();
            let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
            {
                let mut memory = bus.borrow_mut();
                memory.initialize(0x8000, opcode);
                memory.initialize(0x8001, 0x42);
                memory.initialize(0x0042, initial);
            }
            nes.nes_cpu.PC = 0x8000;
            nes.nes_cpu.cycles = 0;
            nes.nes_cpu.A = if opcode == 0xc7 { 0x04 } else { 0x01 };
            nes.nes_cpu.status = CpuStatus::from_bits(if opcode == 0x67 {
                CpuStatus::CARRY
            } else {
                CpuStatus::UNUSED
            });
            let _active = crate::cpu_test_bus::activate(&bus);
            // SAFETY: active flat bus handles every CPU-visible access.
            super::nes_opcode(&mut nes, 1);
            drop(_active);

            let memory = bus.borrow();
            assert_eq!(memory.memory[0x42], expected, "opcode {opcode:#04x}");
            assert_eq!(
                memory.accesses,
                [
                    crate::cpu_test_bus::BusAccess {
                        address: 0x8000,
                        data: opcode,
                        write: false
                    },
                    crate::cpu_test_bus::BusAccess {
                        address: 0x8001,
                        data: 0x42,
                        write: false
                    },
                    crate::cpu_test_bus::BusAccess {
                        address: 0x0042,
                        data: initial,
                        write: false
                    },
                    crate::cpu_test_bus::BusAccess {
                        address: 0x0042,
                        data: initial,
                        write: true
                    },
                    crate::cpu_test_bus::BusAccess {
                        address: 0x0042,
                        data: expected,
                        write: true
                    },
                ],
                "opcode {opcode:#04x}"
            );
            drop(memory);
            nes::nes_deinit(nes);
        }
    }

    #[test]
    fn zero_page_indexed_loads_and_stores_wrap_through_disjoint_ram_bus() {
        for (opcode, index_register, index, value, expected_write) in [
            (0xb5, CpuRegister::X, 3, 0x80, false), // LDA $fe,X -> $01
            (0xb6, CpuRegister::Y, 2, 0x44, false), // LDX $ff,Y -> $01
            (0x96, CpuRegister::Y, 2, 0x55, true),  // STX $ff,Y -> $01
        ] {
            let mut nes = new_context();
            let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
            {
                let mut memory = bus.borrow_mut();
                memory.initialize(0x8000, opcode);
                memory.initialize(0x8001, if opcode == 0xb5 { 0xfe } else { 0xff });
                memory.initialize(0x0001, value);
            }
            nes.nes_cpu.PC = 0x8000;
            nes.nes_cpu.cycles = 0;
            nes.nes_cpu.A = if expected_write { 0 } else { 0x11 };
            nes.nes_cpu.X = if opcode == 0x96 { value } else { 0 };
            nes.nes_cpu.Y = 0;
            match index_register {
                CpuRegister::X => nes.nes_cpu.X = index,
                CpuRegister::Y => nes.nes_cpu.Y = index,
                CpuRegister::Accumulator => unreachable!(),
            }
            // STX source differs from its Y index.
            if expected_write {
                nes.nes_cpu.X = value;
            }
            let _active = crate::cpu_test_bus::activate(&bus);
            // SAFETY: active flat bus handles every CPU-visible access.
            super::nes_opcode(&mut nes, 1);
            drop(_active);

            let mut expected = alloc::vec![
                crate::cpu_test_bus::BusAccess {
                    address: 0x8000,
                    data: opcode,
                    write: false
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x8001,
                    data: if opcode == 0xb5 { 0xfe } else { 0xff },
                    write: false
                },
            ];
            expected.push(crate::cpu_test_bus::BusAccess {
                address: 0x0001,
                data: value,
                write: expected_write,
            });
            assert_eq!(bus.borrow().accesses, expected, "opcode {opcode:#04x}");
            if opcode == 0xb5 {
                assert_eq!(nes.nes_cpu.A, value);
                assert!(nes.nes_cpu.status.contains(CpuStatus::NEGATIVE));
            } else if opcode == 0xb6 {
                assert_eq!(nes.nes_cpu.X, value);
            }
            nes::nes_deinit(nes);
        }
    }

    #[test]
    fn nmi_state_push_uses_disjoint_order_and_wrapping_stack() {
        let mut cpu = crate::nes::nes_init();
        cpu.nes_cpu.SP = 0;
        cpu.nes_cpu.PC = 0x8123;
        cpu.nes_cpu.status = CpuStatus::from_bits(CpuStatus::BREAK | CpuStatus::CARRY);
        let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
        let _active = crate::cpu_test_bus::activate(&bus);
        let state = &mut cpu.nes_cpu;
        let mut memory = CpuRamBus {
            ram: &mut cpu.cpu_ram,
        };
        super::nes_push_nmi_state(&mut state.SP, state.PC, &mut state.status, &mut memory);
        drop(memory);
        drop(_active);

        let memory = bus.borrow();
        assert_eq!(
            memory.accesses,
            [
                crate::cpu_test_bus::BusAccess {
                    address: 0x0100,
                    data: 0x81,
                    write: true,
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x01ff,
                    data: 0x23,
                    write: true,
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x01fe,
                    data: 0x21,
                    write: true,
                },
            ]
        );
        assert_eq!(cpu.nes_cpu.SP, 0xfd);
        assert!(cpu.nes_cpu.status.contains(CpuStatus::UNUSED));
        assert!(!cpu.nes_cpu.status.contains(CpuStatus::BREAK));
        assert!(cpu.nes_cpu.status.contains(CpuStatus::INTERRUPT_DISABLE));
        assert!(cpu.nes_cpu.status.contains(CpuStatus::CARRY));
        drop(memory);
        nes::nes_deinit(cpu);
    }

    #[test]
    fn prg_bank_accessors_validate_bank_and_page_ranges() {
        let mut nes = new_context();
        assert!(nes_prg_bank_slice(&nes, 0).is_none());
        assert!(nes_prg_bank_slice(&nes, 4).is_none());
        assert_eq!(nes_prg_bank_byte(&nes, 0, 0), None);

        #[cfg(not(target_os = "none"))]
        {
            nes.nes_rom.prg_rom_size = 1;
            nes.rom_image = Some(vec![0x31; 0x4000].into_boxed_slice());
            nes.nes_cpu.prg_banks[0] = crate::nes::PrgBank::Rom(0);
            assert_eq!(nes_prg_bank_slice(&nes, 0).unwrap().len(), 0x2000);
            assert_eq!(nes_prg_bank_byte(&nes, 0, 0x1fff), Some(0x31));
            assert_eq!(nes_prg_bank_byte(&nes, 0, 0x2000), None);

            nes.nes_cpu.prg_banks[0] = crate::nes::PrgBank::Rom(0x2000);
            assert_eq!(nes_prg_bank_byte(&nes, 0, 0x1fff), Some(0x31));
            nes.nes_cpu.prg_banks[0] = crate::nes::PrgBank::Rom(0x4000);
            assert!(nes_prg_bank_slice(&nes, 0).is_none());
        }

        #[cfg(feature = "mapper-all")]
        {
            nes.nes_mapper.state.select(31);
            // SAFETY: mapper 31 was just selected.
            let last_bank = unsafe { &mut nes.nes_mapper.state.mapper31().prg_buf[3 * 0x2000..] };
            last_bank.fill(0x5a);
            nes.nes_cpu.prg_banks[3] = crate::nes::PrgBank::Mapper31(3);
            let bank = nes_prg_bank_slice(&nes, 3).expect("last Mapper 31 bank");
            assert_eq!(bank.len(), 0x2000);
            assert_eq!(bank[0], 0x5a);
            assert_eq!(nes_prg_bank_byte(&nes, 3, 0x1fff), Some(0x5a));
            assert_eq!(nes_prg_bank_byte(&nes, 3, 0x2000), None);

            nes.nes_cpu.prg_banks[3] = crate::nes::PrgBank::Mapper31(4);
            assert!(nes_prg_bank_slice(&nes, 3).is_none());
        }

        nes::nes_deinit(nes);
    }

    fn prefetch_bus(allow_prefetch: bool) -> Rc<RefCell<MockBus>> {
        Rc::new(RefCell::new(MockBus {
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
        }))
    }

    #[test]
    fn host_prg_banking_and_dma_use_normalized_offsets() {
        let bus = Rc::new(RefCell::new(MockBus {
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
        }));
        let mut nes = new_context();
        nes.nes_rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, false);

        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);
        assert!(matches!(
            nes.nes_cpu.prg_banks[0],
            crate::nes::PrgBank::Unmapped
        ));
        assert_eq!(nes.prg_offsets[0], 8192);
        assert_eq!(nes_read_cpu_inner(&mut *nes, 0x8000), 0x11);

        nes_mapper::nes_load_prgrom_8k(0, 2, &mut *nes);
        assert_eq!(nes.prg_offsets[0], 16384);
        assert_eq!(nes_read_cpu_inner(&mut *nes, 0x8000), 0x12);
        assert_eq!(bus.borrow().prg_reads, [8192, 16384]);

        assert_eq!(nes_cpu_dma_read(&mut *nes, 0x8005), 0x12);
        assert_eq!(nes_cpu_dma_read(&mut *nes, 0x6005), 0);
        assert_eq!(*bus.borrow().prg_reads.last().unwrap(), 16389);
        assert_eq!(*bus.borrow().ram_reads.last().unwrap(), 5);

        nes.nes_cpu.cycles = 0;
        nes_write_cpu(&mut *nes, 0x4014, 0x80);
        assert_eq!(nes.nes_cpu.cycles, 513);
        for index in 0..256 {
            assert_eq!(nes.nes_ppu.oam.read(index as u8), 0x12);
        }

        for (index, byte) in bus.borrow_mut().ram.iter_mut().enumerate() {
            *byte = index as u8;
        }
        nes_write_cpu(&mut *nes, 0x4014, 0x60);
        assert_eq!(nes.nes_cpu.cycles, 1027);
        for index in 0..256 {
            assert_eq!(nes.nes_ppu.oam.read(index as u8), index as u8);
        }
        assert_eq!(bus.borrow().prg_reads.len(), 2 + 1 + 256);
        assert_eq!(bus.borrow().ram_reads.len(), 1 + 256);
        nes::nes_deinit(nes);
    }

    #[test]
    fn direct_ram_dma_copy_wraps_at_oam_address() {
        let mut context = new_context();
        let mut cpu_ram = [0; 2048];
        for (index, byte) in cpu_ram[0x300..0x400].iter_mut().enumerate() {
            *byte = index as u8;
        }
        let mut oam = crate::registers::Oam::default();
        assert!(nes_copy_dma_page_parts(
            &cpu_ram,
            &mut oam,
            0xfe,
            &[crate::nes::PrgBank::Unmapped; 4],
            &[],
            &[],
            &context.nes_rom,
            3,
        ));
        for index in 0_usize..256 {
            assert_eq!(oam.read(index as u8), (index.wrapping_add(2)) as u8);
        }
        nes::nes_deinit(context);
    }

    #[test]
    fn reset_refreshes_cached_host_prefetch_capability() {
        let bus = prefetch_bus(true);
        let mut nes = new_context();
        install_bus(&mut nes, &bus, true);
        nes.nes_cpu.prefetch_enabled = false;
        super::nes_cpu_reset(&mut nes);
        assert!(nes.nes_cpu.prefetch_enabled);
        install_bus(&mut nes, &bus, false);
        nes.nes_cpu.prefetch_enabled = true;
        super::nes_cpu_reset(&mut nes);
        assert!(!nes.nes_cpu.prefetch_enabled);
        nes::nes_deinit(nes);
    }

    #[test]
    fn inline_ram_reads_keep_mirrors_and_vector_bus_override() {
        let mut nes = new_context();
        nes.cpu_ram[7] = 0x42;
        nes.nes_cpu.fetch_bytes[7] = 0xff;
        for address in [7, 0x807, 0x1007, 0x1807] {
            assert_eq!(nes_read_cpu(&mut nes, address), 0x42);
        }
        let flat = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
        flat.borrow_mut().initialize(7, 0x93);
        {
            let _guard = crate::cpu_test_bus::activate(&flat);
            assert_eq!(nes_read_cpu(&mut nes, 7), 0x93);
            assert_eq!(flat.borrow().accesses.len(), 1);
        }
        nes::nes_deinit(nes);
    }

    #[test]
    fn prg_prefetch_hit_skips_callback_and_rom_data_read_keeps_line() {
        let bus = prefetch_bus(true);
        let mut nes = new_context();
        nes.nes_rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, true);
        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);

        nes.nes_cpu.PC = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(nes.nes_cpu.fetch_base, 0x8000);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert!(bus.borrow().prg_reads.is_empty());

        nes.nes_cpu.PC = 0x8002;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8001), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert!(bus.borrow().prg_reads.is_empty());

        nes.nes_cpu.PC = 0x9000;
        assert_eq!(nes_read_cpu(&mut *nes, 0x9000), 0x11);
        assert_eq!(bus.borrow().prg_reads, [12288]);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert_eq!(nes.nes_cpu.fetch_base, 0x8000);

        nes.nes_cpu.PC = 0x8003;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8002), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert!(bus.borrow().prg_reads.len() == 1);
        nes::nes_deinit(nes);
    }

    #[test]
    fn prg_prefetch_fallback_retries_and_bank_remap_invalidates() {
        let bus = prefetch_bus(false);
        let mut nes = new_context();
        nes.nes_rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, true);
        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);

        nes.nes_cpu.PC = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(nes.nes_cpu.fetch_base, 0);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert_eq!(bus.borrow().prg_reads, [8192]);

        bus.borrow_mut().allow_prefetch = true;
        nes.nes_cpu.PC = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(nes.nes_cpu.fetch_base, 0x8000);
        assert_eq!(bus.borrow().prg_prefetches, [8192, 8192]);
        assert_eq!(bus.borrow().prg_reads, [8192]);

        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);
        assert_eq!(nes.nes_cpu.fetch_base, 0x8000);
        nes.nes_cpu.PC = 0x8002;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8001), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192, 8192]);

        nes_mapper::nes_load_prgrom_8k(0, 2, &mut *nes);
        assert_eq!(nes.nes_cpu.fetch_base, 0);
        nes.nes_cpu.PC = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x12);
        assert_eq!(bus.borrow().prg_prefetches, [8192, 8192, 16384]);
        nes::nes_deinit(nes);
    }

    #[test]
    fn failed_prefetch_cannot_keep_stale_valid_tag_after_partial_copy() {
        let bus = prefetch_bus(true);
        let mut nes = new_context();
        nes.nes_rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, true);
        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);

        nes.nes_cpu.PC = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(nes.nes_cpu.fetch_base, 0x8000);

        bus.borrow_mut().allow_prefetch = false;
        bus.borrow_mut().clobber_failed_prefetch = true;
        nes.nes_cpu.PC = 0x8011;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8010), 0x11);
        assert_eq!(nes.nes_cpu.fetch_base, 0);
        assert_eq!(bus.borrow().prg_reads, [8192 + 0x10]);

        nes.nes_cpu.PC = 0x9000;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(bus.borrow().prg_reads, [8192 + 0x10, 8192]);
        nes::nes_deinit(nes);
    }

    #[test]
    fn prg_prefetch_handles_sector_edge_and_writable_ram_without_cache() {
        let bus = prefetch_bus(true);
        let mut nes = new_context();
        nes.nes_rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, true);
        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);

        nes.nes_cpu.PC = 0x81f1;
        assert_eq!(nes_read_cpu(&mut *nes, 0x81f0), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192 + 0x1f0]);
        nes.nes_cpu.PC = 0x8200;
        assert_eq!(nes_read_cpu(&mut *nes, 0x81ff), 0x11);
        assert_eq!(bus.borrow().prg_prefetches.len(), 1);
        nes.nes_cpu.PC = 0x8201;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8200), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192 + 0x1f0, 8192 + 0x200]);

        nes_write_cpu(&mut *nes, 0x6000, 0xa6);
        assert_eq!(nes_read_cpu(&mut *nes, 0x6000), 0xa6);
        assert_eq!(bus.borrow().ram_reads, [0]);
        assert_eq!(bus.borrow().ram_writes, [(0, 0xa6)]);
        assert_eq!(bus.borrow().prg_prefetches.len(), 2);
        assert!(bus.borrow().prg_reads.is_empty());
        nes::nes_deinit(nes);
    }

    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    #[test]
    fn host_sram_callbacks_follow_mmc1_write_protection() {
        let bus = Rc::new(RefCell::new(MockBus {
            prg: vec![0; 8 * 8192],
            ram: [0x5a; 8192],
            prg_reads: Vec::new(),
            prg_prefetches: Vec::new(),
            allow_prefetch: true,
            clobber_failed_prefetch: false,
            ram_reads: Vec::new(),
            ram_writes: Vec::new(),
        }));
        let mut nes = new_context();
        nes.nes_rom.mapper_number = 1;
        nes.nes_mapper.state.select(1);
        // SAFETY: mapper 1 was just selected.
        unsafe { nes.nes_mapper.state.mapper1().prg_bank = 0x10 };
        install_bus(&mut *nes, &bus, false);

        assert_eq!(nes_read_cpu(&mut *nes, 0x6000), 0);
        nes_write_cpu(&mut *nes, 0x6000, 0x33);
        assert!(bus.borrow().ram_reads.is_empty());
        assert!(bus.borrow().ram_writes.is_empty());

        // SAFETY: mapper 1 is selected.
        unsafe { nes.nes_mapper.state.mapper1().prg_bank = 0 };
        assert_eq!(nes_read_cpu(&mut *nes, 0x6000), 0x5a);
        nes_write_cpu(&mut *nes, 0x6001, 0x33);
        assert_eq!(bus.borrow().ram_writes, [(1, 0x33)]);
        assert_eq!(bus.borrow().ram[1], 0x33);
        assert_eq!(nes.nes_rom.sram_dirty, 1);
        nes::nes_deinit(nes);
    }
}
pub(crate) fn nes_cpu_init(nes: &mut nes) {
    nes.nes_cpu.status = CpuStatus::from_bits(0_u8);
    nes.nes_cpu.Y = nes.nes_cpu.status.bits();
    nes.nes_cpu.X = nes.nes_cpu.Y;
    nes.nes_cpu.A = nes.nes_cpu.X;
    nes.nes_cpu.status = CpuStatus::from_bits(0_u8);
    nes.nes_cpu.status.set(CpuStatus::UNUSED, true);
    nes.nes_cpu.status.set(CpuStatus::INTERRUPT_DISABLE, true);
    nes.nes_cpu.SP = 0_u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_opcode")
)]
pub(crate) fn nes_opcode(nes: &mut nes, mut ticks: u16) {
    while ticks as i32 > nes.nes_cpu.cycles as i32 {
        let mut cpu_cycles_before: u16 = nes.nes_cpu.cycles;
        let mut prev_I = nes.nes_cpu.status.contains(CpuStatus::INTERRUPT_DISABLE);
        let fresh0 = nes.nes_cpu.PC;
        nes.nes_cpu.PC = nes.nes_cpu.PC.wrapping_add(1);
        nes.nes_cpu.opcode = nes_read_cpu(nes, fresh0);
        nes.nes_cpu.write_burst = 0_u8;
        match nes.nes_cpu.opcode as i32 {
            0 => {
                nes_brk(nes, 0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            1 => {
                let address = nes_izx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            3 => {
                {
                    let arg0 = nes_izx(nes);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            4 => {
                nes_nop(nes_zp(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            5 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::Ora,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            6 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_shift_zero_page(&mut cpu.status, &mut bus, address, ShiftOperation::Asl);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            7 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.A,
                        &mut cpu.status,
                        &mut bus,
                        address,
                        ShiftOperation::Asl,
                        LogicOperation::Ora,
                    )
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            8 => {
                nes_php(nes, 0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            9 => {
                let address = nes_imm(&mut nes.nes_cpu.PC);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            10 => {
                nes_shift_register(
                    &mut nes.nes_cpu.A,
                    &mut nes.nes_cpu.status,
                    ShiftOperation::Asl,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            11 => {
                {
                    let arg0 = nes_imm(&mut nes.nes_cpu.PC);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_anc_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            12 => {
                nes_nop(nes_abs(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            13 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            14 => {
                {
                    let address = nes_abs(nes);
                    nes_shift_memory(nes, address, ShiftOperation::Asl);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            15 => {
                {
                    let arg0 = nes_abs(nes);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            16 => {
                {
                    let arg0 = nes_rel(nes);
                    let arg1 = !nes.nes_cpu.status.contains(CpuStatus::NEGATIVE);
                    nes_branch_if(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            17 => {
                let address = nes_izy(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            19 => {
                {
                    let arg0 = nes_izy2(nes);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            20 => {
                nes_nop(nes_zpx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            21 => {
                let address = nes_zpx(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::Ora,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            22 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_shift_zero_page(&mut cpu.status, &mut bus, address, ShiftOperation::Asl);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            23 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.A,
                        &mut cpu.status,
                        &mut bus,
                        address,
                        ShiftOperation::Asl,
                        LogicOperation::Ora,
                    )
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            24 => {
                nes_set_flag(&mut nes.nes_cpu.status, CpuStatus::CARRY, false);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            25 => {
                let address = nes_aby(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            26 => {
                nes_nop(0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            27 => {
                {
                    let arg0 = nes_aby2(nes);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            28 => {
                nes_nop(nes_abx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            29 => {
                let address = nes_abx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Ora);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            30 => {
                {
                    let address = nes_abx2(nes);
                    nes_shift_memory(nes, address, ShiftOperation::Asl);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            31 => {
                {
                    let arg0 = nes_abx2(nes);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            32 => {
                {
                    let arg0 = nes_abs(nes);
                    nes_jsr(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            33 => {
                let address = nes_izx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            35 => {
                {
                    let arg0 = nes_izx(nes);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            36 => {
                {
                    let arg0 = nes_zp(nes);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_bit_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            37 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::And,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            38 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_shift_zero_page(&mut cpu.status, &mut bus, address, ShiftOperation::Rol);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            39 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.A,
                        &mut cpu.status,
                        &mut bus,
                        address,
                        ShiftOperation::Rol,
                        LogicOperation::And,
                    )
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            40 => {
                nes_plp(nes, 0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            41 => {
                let address = nes_imm(&mut nes.nes_cpu.PC);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            42 => {
                nes_shift_register(
                    &mut nes.nes_cpu.A,
                    &mut nes.nes_cpu.status,
                    ShiftOperation::Rol,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            43 => {
                {
                    let arg0 = nes_imm(&mut nes.nes_cpu.PC);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_anc_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            44 => {
                {
                    let arg0 = nes_abs(nes);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_bit_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            45 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            46 => {
                {
                    let address = nes_abs(nes);
                    nes_shift_memory(nes, address, ShiftOperation::Rol);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            47 => {
                {
                    let arg0 = nes_abs(nes);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            48 => {
                {
                    let arg0 = nes_rel(nes);
                    let arg1 = nes.nes_cpu.status.contains(CpuStatus::NEGATIVE);
                    nes_branch_if(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            49 => {
                let address = nes_izy(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            51 => {
                {
                    let arg0 = nes_izy2(nes);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            52 => {
                nes_nop(nes_zpx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            53 => {
                let address = nes_zpx(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::And,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            54 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_shift_zero_page(&mut cpu.status, &mut bus, address, ShiftOperation::Rol);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            55 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.A,
                        &mut cpu.status,
                        &mut bus,
                        address,
                        ShiftOperation::Rol,
                        LogicOperation::And,
                    )
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            56 => {
                nes_set_flag(&mut nes.nes_cpu.status, CpuStatus::CARRY, true);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            57 => {
                let address = nes_aby(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            58 => {
                nes_nop(0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            59 => {
                {
                    let arg0 = nes_aby2(nes);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            60 => {
                nes_nop(nes_abx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            61 => {
                let address = nes_abx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::And);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            62 => {
                {
                    let address = nes_abx2(nes);
                    nes_shift_memory(nes, address, ShiftOperation::Rol);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            63 => {
                {
                    let arg0 = nes_abx2(nes);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            64 => {
                nes_rti(nes, 0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            65 => {
                let address = nes_izx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            67 => {
                {
                    let arg0 = nes_izx(nes);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            68 => {
                nes_nop(nes_zp(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            69 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::Eor,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            70 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_shift_zero_page(&mut cpu.status, &mut bus, address, ShiftOperation::Lsr);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            71 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.A,
                        &mut cpu.status,
                        &mut bus,
                        address,
                        ShiftOperation::Lsr,
                        LogicOperation::Eor,
                    )
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            72 => {
                nes_pha(nes, 0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            73 => {
                let address = nes_imm(&mut nes.nes_cpu.PC);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            74 => {
                nes_shift_register(
                    &mut nes.nes_cpu.A,
                    &mut nes.nes_cpu.status,
                    ShiftOperation::Lsr,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            75 => {
                {
                    let arg0 = nes_imm(&mut nes.nes_cpu.PC);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_alr_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            76 => {
                {
                    let arg0 = nes_abs(nes);
                    nes_jmp(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            77 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            78 => {
                {
                    let address = nes_abs(nes);
                    nes_shift_memory(nes, address, ShiftOperation::Lsr);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            79 => {
                {
                    let arg0 = nes_abs(nes);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            80 => {
                {
                    let arg0 = nes_rel(nes);
                    let arg1 = !nes.nes_cpu.status.contains(CpuStatus::OVERFLOW);
                    nes_branch_if(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            81 => {
                let address = nes_izy(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            83 => {
                {
                    let arg0 = nes_izy2(nes);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            84 => {
                nes_nop(nes_zpx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            85 => {
                let address = nes_zpx(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_logic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    LogicOperation::Eor,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            86 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_shift_zero_page(&mut cpu.status, &mut bus, address, ShiftOperation::Lsr);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            87 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.A,
                        &mut cpu.status,
                        &mut bus,
                        address,
                        ShiftOperation::Lsr,
                        LogicOperation::Eor,
                    )
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            88 => {
                nes_set_flag(&mut nes.nes_cpu.status, CpuStatus::INTERRUPT_DISABLE, false);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            89 => {
                let address = nes_aby(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            90 => {
                nes_nop(0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            91 => {
                {
                    let arg0 = nes_aby2(nes);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            92 => {
                nes_nop(nes_abx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            93 => {
                let address = nes_abx(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_logic_value(&mut cpu.A, &mut cpu.status, value, LogicOperation::Eor);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            94 => {
                {
                    let address = nes_abx2(nes);
                    nes_shift_memory(nes, address, ShiftOperation::Lsr);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            95 => {
                {
                    let arg0 = nes_abx2(nes);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(nes, arg0, arg1, arg2)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            96 => {
                nes_rts(nes, 0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            97 => {
                {
                    let address = nes_izx(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            99 => {
                {
                    let arg0 = nes_izx(nes);
                    nes_rmw_rra(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            100 => {
                nes_nop(nes_zp(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            101 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_arithmetic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    ArithmeticOperation::Adc,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            102 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_shift_zero_page(&mut cpu.status, &mut bus, address, ShiftOperation::Ror);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            103 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_rra_zero_page(&mut cpu.A, &mut cpu.status, &mut bus, address)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            104 => {
                nes_pla(nes, 0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            105 => {
                let address = nes_imm(&mut nes.nes_cpu.PC);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Adc);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            106 => {
                nes_shift_register(
                    &mut nes.nes_cpu.A,
                    &mut nes.nes_cpu.status,
                    ShiftOperation::Ror,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            107 => {
                {
                    let arg0 = nes_imm(&mut nes.nes_cpu.PC);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_arr_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            108 => {
                {
                    let arg0 = nes_ind(nes);
                    nes_jmp(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            109 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Adc);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            110 => {
                {
                    let address = nes_abs(nes);
                    nes_shift_memory(nes, address, ShiftOperation::Ror);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            111 => {
                {
                    let arg0 = nes_abs(nes);
                    nes_rmw_rra(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            112 => {
                {
                    let arg0 = nes_rel(nes);
                    let arg1 = nes.nes_cpu.status.contains(CpuStatus::OVERFLOW);
                    nes_branch_if(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            113 => {
                {
                    let address = nes_izy(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            115 => {
                {
                    let arg0 = nes_izy2(nes);
                    nes_rmw_rra(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            116 => {
                nes_nop(nes_zpx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            117 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            118 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_shift_zero_page(&mut cpu.status, &mut bus, address, ShiftOperation::Ror);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            119 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_rra_zero_page(&mut cpu.A, &mut cpu.status, &mut bus, address)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            120 => {
                nes_set_flag(&mut nes.nes_cpu.status, CpuStatus::INTERRUPT_DISABLE, true);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            121 => {
                {
                    let address = nes_aby(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            122 => {
                nes_nop(0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            123 => {
                {
                    let arg0 = nes_aby2(nes);
                    nes_rmw_rra(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            124 => {
                nes_nop(nes_abx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            125 => {
                {
                    let address = nes_abx(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            126 => {
                {
                    let address = nes_abx2(nes);
                    nes_shift_memory(nes, address, ShiftOperation::Ror);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            127 => {
                {
                    let arg0 = nes_abx2(nes);
                    nes_rmw_rra(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            128 => {
                nes_nop(nes_imm(&mut nes.nes_cpu.PC));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            129 => {
                {
                    let address = nes_izx(nes);
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Accumulator);
                    nes_write_cpu(nes, address, value);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            130 => {
                nes_nop(nes_imm(&mut nes.nes_cpu.PC));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            131 => {
                {
                    let arg0 = nes_izx(nes);
                    {
                        {
                            let value = nes_sax_value(&nes.nes_cpu);
                            nes_write_cpu(nes, arg0, value)
                        }
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            132 => {
                {
                    let address = nes_zp(nes) as u8;
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Y);
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_store_zero_page(value, &mut bus, address);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            133 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_store_zero_page(cpu.A, &mut bus, address);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            134 => {
                {
                    let address = nes_zp(nes) as u8;
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::X);
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_store_zero_page(value, &mut bus, address);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            135 => {
                {
                    let address = nes_zp(nes) as u8;
                    let value = nes_sax_value(&nes.nes_cpu);
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_store_zero_page(value, &mut bus, address);
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            136 => {
                nes_increment_register(
                    &mut nes.nes_cpu.Y,
                    &mut nes.nes_cpu.status,
                    IncrementOperation::Decrement,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            137 => {
                nes_nop(nes_imm(&mut nes.nes_cpu.PC));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            138 => {
                let cpu = &mut nes.nes_cpu;
                nes_transfer_register(&mut cpu.A, &mut cpu.status, cpu.X, true);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            139 => {
                {
                    let arg0 = nes_imm(&mut nes.nes_cpu.PC);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_xaa_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            140 => {
                {
                    let address = nes_abs(nes);
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Y);
                    nes_write_cpu(nes, address, value);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            141 => {
                {
                    let address = nes_abs(nes);
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Accumulator);
                    nes_write_cpu(nes, address, value);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            142 => {
                {
                    let address = nes_abs(nes);
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::X);
                    nes_write_cpu(nes, address, value);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            143 => {
                {
                    let arg0 = nes_abs(nes);
                    {
                        {
                            let value = nes_sax_value(&nes.nes_cpu);
                            nes_write_cpu(nes, arg0, value)
                        }
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            144 => {
                {
                    let arg0 = nes_rel(nes);
                    let arg1 = !nes.nes_cpu.status.contains(CpuStatus::CARRY);
                    nes_branch_if(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            145 => {
                {
                    let address = nes_izy2(nes);
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Accumulator);
                    nes_write_cpu(nes, address, value);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            147 => {
                {
                    let arg0 = nes_izy2(nes);
                    nes_ahx(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            148 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Y);
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_store_zero_page(value, &mut bus, address);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            149 => {
                {
                    let address = nes_zpx(nes);
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Accumulator);
                    nes_write_cpu(nes, address, value);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            150 => {
                {
                    let address = nes_zpy(nes) as u8;
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::X);
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_store_zero_page(value, &mut bus, address);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            151 => {
                {
                    let address = nes_zpy(nes) as u8;
                    let value = nes_sax_value(&nes.nes_cpu);
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_store_zero_page(value, &mut bus, address);
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            152 => {
                let cpu = &mut nes.nes_cpu;
                nes_transfer_register(&mut cpu.A, &mut cpu.status, cpu.Y, true);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            153 => {
                {
                    let address = nes_aby2(nes);
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Accumulator);
                    nes_write_cpu(nes, address, value);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            154 => {
                let cpu = &mut nes.nes_cpu;
                nes_transfer_register(&mut cpu.SP, &mut cpu.status, cpu.X, false);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            155 => {
                let address = nes_aby2(nes);
                nesas(nes, address);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            156 => {
                {
                    let arg0 = nes_abs(nes);
                    nes_shy(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            157 => {
                {
                    let address = nes_abx2(nes);
                    let value = nes_store_value(&nes.nes_cpu, CpuRegister::Accumulator);
                    nes_write_cpu(nes, address, value);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            158 => {
                {
                    let arg0 = nes_abs(nes);
                    nes_shx(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            159 => {
                {
                    let arg0 = nes_aby2(nes);
                    nes_ahx(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            160 => {
                {
                    let address = nes_imm(&mut nes.nes_cpu.PC);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Y);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            161 => {
                {
                    let address = nes_izx(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Accumulator);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            162 => {
                {
                    let address = nes_imm(&mut nes.nes_cpu.PC);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::X);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            163 => {
                {
                    let arg0 = nes_izx(nes);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_lax_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            164 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            165 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let accumulator = &mut cpu.A;
                let status = &mut cpu.status;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                let operand = bus.read(u16::from(address));
                nes_load_value_parts(accumulator, status, operand);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            166 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            167 => {
                {
                    let address = nes_zp(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    nes_lax_cpu(&mut nes.nes_cpu, operand)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            168 => {
                let cpu = &mut nes.nes_cpu;
                nes_transfer_register(&mut cpu.Y, &mut cpu.status, cpu.A, true);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            169 => {
                {
                    let address = nes_imm(&mut nes.nes_cpu.PC);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Accumulator);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            170 => {
                let cpu = &mut nes.nes_cpu;
                nes_transfer_register(&mut cpu.X, &mut cpu.status, cpu.A, true);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            171 => {
                {
                    let arg0 = nes_imm(&mut nes.nes_cpu.PC);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_lax_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            172 => {
                {
                    let address = nes_abs(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Y);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            173 => {
                {
                    let address = nes_abs(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Accumulator);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            174 => {
                {
                    let address = nes_abs(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::X);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            175 => {
                {
                    let arg0 = nes_abs(nes);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_lax_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            176 => {
                {
                    let arg0 = nes_rel(nes);
                    let arg1 = nes.nes_cpu.status.contains(CpuStatus::CARRY);
                    nes_branch_if(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            177 => {
                {
                    let address = nes_izy(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Accumulator);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            179 => {
                {
                    let arg0 = nes_izy(nes);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_lax_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            180 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Y);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            181 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Accumulator);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            182 => {
                {
                    let address = nes_zpy(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::X);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            183 => {
                {
                    let address = nes_zpy(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    nes_lax_cpu(&mut nes.nes_cpu, operand)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            184 => {
                nes_set_flag(&mut nes.nes_cpu.status, CpuStatus::OVERFLOW, false);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            185 => {
                {
                    let address = nes_aby(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Accumulator);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            186 => {
                let cpu = &mut nes.nes_cpu;
                nes_transfer_register(&mut cpu.X, &mut cpu.status, cpu.SP, true);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            187 => {
                {
                    let arg0 = nes_aby(nes);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_las_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            188 => {
                {
                    let address = nes_abx(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Y);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            189 => {
                {
                    let address = nes_abx(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::Accumulator);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            190 => {
                {
                    let address = nes_aby(nes);
                    let operand = nes_read_cpu(nes, address);
                    nes_load_value(&mut nes.nes_cpu, operand, CpuRegister::X);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            191 => {
                {
                    let arg0 = nes_aby(nes);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_lax_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            192 => {
                {
                    let address = nes_imm(&mut nes.nes_cpu.PC);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            193 => {
                {
                    let address = nes_izx(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            194 => {
                nes_nop(nes_imm(&mut nes.nes_cpu.PC));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            195 => {
                {
                    let arg0 = nes_izx(nes);
                    nes_rmw_dcp(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            196 => {
                {
                    let address = nes_zp(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            197 => {
                {
                    let address = nes_zp(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            198 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut bus,
                        address,
                        IncrementOperation::Decrement,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            199 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_dcp_zero_page(cpu.A, &mut cpu.status, &mut bus, address)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            200 => {
                nes_increment_register(
                    &mut nes.nes_cpu.Y,
                    &mut nes.nes_cpu.status,
                    IncrementOperation::Increment,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            201 => {
                {
                    let address = nes_imm(&mut nes.nes_cpu.PC);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            202 => {
                nes_increment_register(
                    &mut nes.nes_cpu.X,
                    &mut nes.nes_cpu.status,
                    IncrementOperation::Decrement,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            203 => {
                {
                    let arg0 = nes_imm(&mut nes.nes_cpu.PC);
                    {
                        let operand = nes_read_cpu(nes, arg0);
                        nes_axs_cpu(&mut nes.nes_cpu, operand)
                    }
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            204 => {
                {
                    let address = nes_abs(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            205 => {
                {
                    let address = nes_abs(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            206 => {
                {
                    let address = nes_abs(nes);
                    nes_increment_memory(nes, address, IncrementOperation::Decrement);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            207 => {
                {
                    let arg0 = nes_abs(nes);
                    nes_rmw_dcp(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            208 => {
                {
                    let arg0 = nes_rel(nes);
                    let arg1 = !nes.nes_cpu.status.contains(CpuStatus::ZERO);
                    nes_branch_if(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            209 => {
                {
                    let address = nes_izy(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            211 => {
                {
                    let arg0 = nes_izy2(nes);
                    nes_rmw_dcp(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            212 => {
                nes_nop(nes_zpx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            213 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            214 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut bus,
                        address,
                        IncrementOperation::Decrement,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            215 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_dcp_zero_page(cpu.A, &mut cpu.status, &mut bus, address)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            216 => {
                nes_set_flag(&mut nes.nes_cpu.status, CpuStatus::DECIMAL, false);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            217 => {
                {
                    let address = nes_aby(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            218 => {
                nes_nop(0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            219 => {
                {
                    let arg0 = nes_aby2(nes);
                    nes_rmw_dcp(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            220 => {
                nes_nop(nes_abx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            221 => {
                {
                    let address = nes_abx(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            222 => {
                {
                    let arg0 = nes_abx2(nes);
                    let arg1 = IncrementOperation::Decrement;
                    nes_increment_memory(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            223 => {
                {
                    let arg0 = nes_abx2(nes);
                    nes_rmw_dcp(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            224 => {
                {
                    let address = nes_imm(&mut nes.nes_cpu.PC);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            225 => {
                {
                    let address = nes_izx(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            226 => {
                nes_nop(nes_imm(&mut nes.nes_cpu.PC));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            227 => {
                {
                    let arg0 = nes_izx(nes);
                    nes_rmw_isc(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            228 => {
                {
                    let address = nes_zp(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            229 => {
                let address = nes_zp(nes) as u8;
                let cpu = &mut nes.nes_cpu;
                let mut bus = CpuRamBus {
                    ram: &mut nes.cpu_ram,
                };
                nes_arithmetic_zero_page(
                    &mut cpu.A,
                    &mut cpu.status,
                    &mut bus,
                    address,
                    ArithmeticOperation::Sbc,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 3_i32) as u16;
            }
            230 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut bus,
                        address,
                        IncrementOperation::Increment,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            231 => {
                {
                    let address = nes_zp(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_isc_zero_page(&mut cpu.A, &mut cpu.status, &mut bus, address)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            232 => {
                nes_increment_register(
                    &mut nes.nes_cpu.X,
                    &mut nes.nes_cpu.status,
                    IncrementOperation::Increment,
                );
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            233 => {
                let address = nes_imm(&mut nes.nes_cpu.PC);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Sbc);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            234 => {
                nes_nop(0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            235 => {
                let address = nes_imm(&mut nes.nes_cpu.PC);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Sbc);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            236 => {
                {
                    let address = nes_abs(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.A,
                        CompareRegister::X => cpu.X,
                        CompareRegister::Y => cpu.Y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            237 => {
                let address = nes_abs(nes);
                let value = nes_read_cpu(nes, address);
                let cpu = &mut nes.nes_cpu;
                nes_arithmetic_value(&mut cpu.A, &mut cpu.status, value, ArithmeticOperation::Sbc);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            238 => {
                {
                    let address = nes_abs(nes);
                    nes_increment_memory(nes, address, IncrementOperation::Increment);
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            239 => {
                {
                    let arg0 = nes_abs(nes);
                    nes_rmw_isc(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            240 => {
                {
                    let arg0 = nes_rel(nes);
                    let arg1 = nes.nes_cpu.status.contains(CpuStatus::ZERO);
                    nes_branch_if(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            241 => {
                {
                    let address = nes_izy(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 5_i32) as u16;
            }
            243 => {
                {
                    let arg0 = nes_izy2(nes);
                    nes_rmw_isc(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 8_i32) as u16;
            }
            244 => {
                nes_nop(nes_zpx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            245 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    let operand = bus.read(u16::from(address));
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            246 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut bus,
                        address,
                        IncrementOperation::Increment,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            247 => {
                {
                    let address = nes_zpx(nes) as u8;
                    let cpu = &mut nes.nes_cpu;
                    let mut bus = CpuRamBus {
                        ram: &mut nes.cpu_ram,
                    };
                    nes_rmw_isc_zero_page(&mut cpu.A, &mut cpu.status, &mut bus, address)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 6_i32) as u16;
            }
            248 => {
                nes_set_flag(&mut nes.nes_cpu.status, CpuStatus::DECIMAL, true);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            249 => {
                {
                    let address = nes_aby(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            250 => {
                nes_nop(0_u16);
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 2_i32) as u16;
            }
            251 => {
                {
                    let arg0 = nes_aby2(nes);
                    nes_rmw_isc(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            252 => {
                nes_nop(nes_abx(nes));
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            253 => {
                {
                    let address = nes_abx(nes);
                    let operand = nes_read_cpu(nes, address);
                    let cpu = &mut nes.nes_cpu;
                    nes_arithmetic_value(
                        &mut cpu.A,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 4_i32) as u16;
            }
            254 => {
                {
                    let arg0 = nes_abx2(nes);
                    let arg1 = IncrementOperation::Increment;
                    nes_increment_memory(nes, arg0, arg1)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            255 => {
                {
                    let arg0 = nes_abx2(nes);
                    nes_rmw_isc(nes, arg0)
                };
                nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            }
            2 | 18 | 34 | 50 | 66 | 82 | 98 | 114 | 146 | 178 | 210 | 242 | _ => {}
        }
        if nes.nes_cpu.opcode as i32 == 0x40_i32 {
            prev_I = nes.nes_cpu.status.contains(CpuStatus::INTERRUPT_DISABLE);
        }
        {
            let arg0 = (nes.nes_cpu.cycles as i32 - cpu_cycles_before as i32) as u16;
            nes_mapper_cpu_tick(nes, arg0)
        };
        if nes.nes_cpu.irq_nmi != 0 {
            nes_nmi(nes);
            nes.nes_cpu.irq_nmi = 0_u8;
        }
        if nes.nes_cpu.irq_nmi_delay as i32 != 0 && {
            nes.nes_cpu.irq_nmi_delay = nes.nes_cpu.irq_nmi_delay.wrapping_sub(1);
            nes.nes_cpu.irq_nmi_delay as i32 == 0_i32
        } {
            nes.nes_cpu.irq_nmi = 1_u8;
        }
        if !prev_I
            && (nes.nes_cpu.irq_pending as i32 != 0
                || nes_apu_irq_pending(&nes.nes_apu) as i32 != 0)
        {
            nes_push_irq_state(&mut nes.nes_cpu, &mut nes.cpu_ram);
            nes.nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_IRQBRK as u16);
            nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 + 7_i32) as u16;
            nes_mapper_cpu_tick(nes, 7_u16);
        }
    }
    nes.nes_cpu.cycles = (nes.nes_cpu.cycles as i32 - ticks as i32) as u16;
}
