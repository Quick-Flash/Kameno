/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::MapperLinks;
#[cfg(any(test, feature = "mapper-all"))]
use crate::nes::PrgBank;
use crate::nes::{Apu, Cartridge, Cpu, Interrupts, Joypad, Machine, Ppu};
use crate::nes_apu::{nes_apu_irq_pending, nes_read_apu_register, nes_write_apu_register};

#[cfg(any(feature = "mapper-all", feature = "mapper1"))]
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

/// What the CPU reaches through its address bus: internal RAM, the PPU and
/// APU registers, the joypads and the cartridge, plus the interrupt lines the
/// devices raise. The CPU's own registers stay in [`Cpu`].
pub(crate) struct CpuBus<'a, 'h> {
    pub ram: &'a mut [u8; 2048],
    pub ppu: &'a mut Ppu,
    pub apu: &'a mut Apu,
    pub cart: &'a mut Cartridge<'h>,
    pub irq: &'a mut Interrupts,
    pub joypad: &'a mut Joypad,
    pub frame_rate: u8,
    /// The scanline being emulated (only mappers of the all-mapper build ask).
    #[cfg(feature = "mapper-all")]
    pub scanline: u16,
}

impl<'a> Machine<'a> {
    /// Splits the machine into the CPU and everything it reaches over its bus.
    #[inline(always)]
    pub(crate) fn cpu_bus(&mut self) -> (&mut Cpu, CpuBus<'_, 'a>) {
        let bus = CpuBus {
            ram: &mut self.cpu_ram,
            ppu: &mut self.ppu,
            apu: &mut self.apu,
            cart: &mut self.cart,
            irq: &mut self.irq,
            joypad: &mut self.joypad,
            frame_rate: self.timing.frame_rate,
            #[cfg(feature = "mapper-all")]
            scanline: self.scanline,
        };
        (&mut self.cpu, bus)
    }
}

impl Machine<'_> {
    /// Runs the CPU until it has used `ticks` cycles.
    #[inline(always)]
    pub(crate) fn run_cpu(&mut self, ticks: u16) {
        let (cpu, mut bus) = self.cpu_bus();
        nes_opcode(cpu, &mut bus, ticks);
    }

    /// Resets the CPU: reads the reset vector over the bus.
    pub(crate) fn reset_cpu(&mut self) {
        let (cpu, mut bus) = self.cpu_bus();
        nes_cpu_reset(cpu, &mut bus);
    }
}

impl<'h> CpuBus<'_, 'h> {
    /// The cartridge and what its mapper hooks reach.
    #[inline(always)]
    fn mapper(&mut self) -> (&mut Cartridge<'h>, MapperLinks<'_>) {
        (
            &mut *self.cart,
            MapperLinks {
                irq: &mut *self.irq,
                ppu: &mut *self.ppu,
                #[cfg(feature = "mapper-all")]
                exp_audio: &mut self.apu.exp_audio,
                #[cfg(feature = "mapper-all")]
                scanline: self.scanline,
            },
        )
    }

    #[inline(always)]
    fn mapper_write(&mut self, address: u16, data: u8) {
        let (cart, links) = self.mapper();
        cart.mapper_write(links, address, data)
    }

    #[inline(always)]
    fn mapper_apu(&mut self, address: u16, data: u8) {
        let (cart, links) = self.mapper();
        cart.mapper_apu(links, address, data)
    }

    #[inline(always)]
    fn mapper_cpu_clock(&mut self, cycles: u16) {
        let (cart, links) = self.mapper();
        cart.mapper_cpu_clock(links, cycles)
    }

    #[cfg(feature = "mapper-all")]
    #[inline(always)]
    fn mapper_io_write(&mut self, address: u16, data: u8) {
        let (cart, links) = self.mapper();
        cart.mapper_io_write(links, address, data)
    }

    #[cfg(feature = "mapper-all")]
    #[inline(always)]
    fn mapper_sram(&mut self, address: u16, data: u8) {
        let (cart, links) = self.mapper();
        cart.mapper_sram(links, address, data)
    }

    #[cfg(feature = "mapper-all")]
    #[inline(always)]
    fn mapper_read_apu(&mut self, address: u16) -> u8 {
        let (cart, links) = self.mapper();
        cart.mapper_read_apu(links, address)
    }

    #[cfg(feature = "mapper-all")]
    #[inline(always)]
    fn mapper_read_sram(&mut self, address: u16) -> Option<u8> {
        let (cart, links) = self.mapper();
        cart.mapper_read_sram(links, address)
    }
}

#[cfg(any(test, feature = "mapper-all"))]
pub(crate) fn nes_prg_bank_slice_parts<'a>(
    banks: &[PrgBank; 4],
    mapper31: &'a [u8],
    bank: usize,
) -> Option<&'a [u8]> {
    match *banks.get(bank)? {
        PrgBank::Unmapped => None,
        // ROM banks are read through the host, never borrowed.
        PrgBank::Rom(_) => None,
        PrgBank::Mapper31(bank) => {
            mapper31.get(usize::from(bank) * 0x2000..(usize::from(bank) + 1) * 0x2000)
        }
    }
}

#[cfg(test)]
pub(crate) fn nes_prg_bank_slice<'a>(nes: &'a Machine, bank: usize) -> Option<&'a [u8]> {
    #[cfg(feature = "mapper-all")]
    let mapper31 = nes.cart.mapper.state.mapper31_prg_buf();
    #[cfg(not(feature = "mapper-all"))]
    let mapper31: &[u8] = &[];
    nes_prg_bank_slice_parts(&nes.cart.prg_banks, mapper31, bank)
}

#[cfg(test)]
pub(crate) fn nes_prg_bank_byte(nes: &Machine, bank: usize, offset: usize) -> Option<u8> {
    nes_prg_bank_slice(nes, bank)?.get(offset).copied()
}

#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_read_joypad")
)]
fn nes_read_joypad(joypad: &mut Joypad, address: u16) -> u8 {
    joypad.read(address)
}

#[inline(always)]
fn nes_read_sram_bus(host: &dyn crate::bus::BusHost, address: u16) -> u8 {
    host.ram_read(address & 0x1fff)
}

#[inline(always)]
fn nes_write_sram_bus(
    rom_info: &mut crate::nes::RomInfo,
    host: &dyn crate::bus::BusHost,
    address: u16,
    data: u8,
) {
    host.ram_write(address & 0x1fff, data);
    rom_info.sram_dirty = 1;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_write_joypad")
)]
fn nes_write_joypad(joypad: &mut Joypad, data: u8) {
    joypad.write(data);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_mapper_cpu_tick")
)]
fn nes_mapper_cpu_tick(bus: &mut CpuBus, cycles: u16) {
    if cycles != 0 && bus.cart.mapper.cpu_clock_armed {
        bus.mapper_cpu_clock(cycles);
    }
}
#[inline(never)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_read_cpu")
)]
fn nes_read_cpu(cpu: &Cpu, bus: &mut CpuBus, address: u16) -> u8 {
    #[cfg(test)]
    if crate::cpu_test_bus::active() {
        return nes_read_cpu_inner(cpu, bus, address);
    }
    // Cache hits must precede mapped-bus register saves and device decoding.
    // Mapper 235 reads PRG through its own path, which never fills the cache.
    if address >= 0x8000 && bus.cart.fetch_base == address & 0xfff0 {
        return bus.cart.fetch_bytes[usize::from(address & 15)];
    }
    if address < 0x2000 {
        return bus.ram[usize::from(address & 0x07ff)];
    }
    nes_read_cpu_inner(cpu, bus, address)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_read_cpu_inner")
)]
fn nes_read_cpu_inner(cpu: &Cpu, bus: &mut CpuBus, address: u16) -> u8 {
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read(address) {
        return value;
    }
    if address >= 0x8000 {
        return nes_read_prg(cpu.pc, bus.cart, address);
    }
    if address < 0x2000 {
        return bus.ram[usize::from(address & 0x7ff)];
    }
    match address & 0xe000 {
        8192 => {
            return match address & 0x7 {
                2 => nes_read_ppu_status_state(&mut *bus.ppu),
                4 => nes_read_ppu_oam_state(&mut *bus.ppu),
                7 => {
                    let irq_pending = &mut bus.irq.pending;
                    let host = bus.cart.bus.host;
                    let chr_base = bus.cart.bus.chr_base;
                    let mut bus = PpuMemoryBus::new(
                        &mut *bus.ppu,
                        &mut bus.cart.mapper,
                        &mut bus.cart.rom,
                        &bus.cart.chr_offsets,
                        chr_base,
                        host,
                    );
                    bus.read_data_register(irq_pending)
                }
                _ => bus.ppu.oam_addr,
            };
        }
        16384 => {
            if address == 0x4016 || address == 0x4017 {
                return nes_read_joypad(bus.joypad, address);
            } else if address < 0x4016 {
                return nes_read_apu_register(&mut *bus.apu, address);
            }
            #[cfg(feature = "mapper-all")]
            if address >= 0x4020 {
                return bus.mapper_read_apu(address);
            }
            0
        }
        24576 => {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            if let crate::mapper_state::MapperState::Mapper1(mapper) = &bus.cart.mapper.state
                && !mapper.wram_enabled(&bus.cart.rom)
            {
                return 0;
            }
            #[cfg(feature = "mapper-all")]
            if let Some(value) = bus.mapper_read_sram(address) {
                return value;
            }
            nes_read_sram_bus(bus.cart.bus.host, address)
        }
        _ => (address >> 8) as u8,
    }
}

/// A PRG read ($8000-$ffff): the cartridge's PRG window, or the board's own
/// way for mappers 31 and 235. `pc` only steers instruction prefetch.
#[inline(always)]
fn nes_read_prg(pc: u16, cart: &mut Cartridge, address: u16) -> u8 {
    // Mappers 31 and 235 read PRG their own way; keep that, and the
    // arguments it needs, off every other cartridge's read path.
    #[cfg(feature = "mapper-all")]
    if matches!(
        cart.mapper.state,
        crate::mapper_state::MapperState::Mapper31(_)
            | crate::mapper_state::MapperState::Mapper235(_)
    ) {
        return nes_read_prg_special(pc, cart, address);
    }
    nes_read_prg_cpu_parts(cart, pc, address)
}

/// PRG reads for mappers 31 (PRG from its own buffer) and 235 (open bus in
/// unmapped banks, no fetch cache).
#[cfg(feature = "mapper-all")]
#[cold]
#[inline(never)]
fn nes_read_prg_special(pc: u16, cart: &mut Cartridge, address: u16) -> u8 {
    let mapper235 = match &mut cart.mapper.state {
        crate::mapper_state::MapperState::Mapper31(state) => {
            return state
                .prg_buf
                .get(usize::from(address & 0x7fff))
                .copied()
                .unwrap_or(0xff);
        }
        crate::mapper_state::MapperState::Mapper235(state) => state,
        _ => {
            return nes_read_prg_cpu_parts(cart, pc, address);
        }
    };
    if let Some(value) = crate::nes_mapper::nes_mapper235::nes_mapper_read_prg(mapper235, address) {
        return value;
    }
    let bank = usize::from((address >> 13) & 3);
    match cart.prg_banks.get(bank) {
        Some(PrgBank::Rom(_)) => cart
            .bus
            .host
            .prg_read(cart.prg_offsets[bank] + u32::from(address & 0x1fff)),
        _ => 0xff,
    }
}

/// PRG reads use only the cartridge's PRG window and the program counter.
#[inline(always)]
fn nes_read_prg_cpu_parts(cart: &mut crate::nes::Cartridge, pc: u16, address: u16) -> u8 {
    let bank = usize::from((address >> 13) & 3);
    if cart.fetch_base == address & 0xfff0 {
        return cart.fetch_bytes[usize::from(address & 15)];
    }
    let prefetch_needed = address.wrapping_add(1) == pc && cart.prefetch_enabled;
    let host = cart.bus.host;
    if prefetch_needed {
        let crate::nes::Cartridge {
            fetch_base,
            fetch_bytes,
            prg_offsets,
            ..
        } = cart;
        return nes_read_prg_prefetch_miss_parts(
            fetch_base,
            fetch_bytes,
            host,
            prg_offsets,
            address,
        );
    }
    host.prg_read(cart.prg_offsets[bank] + u32::from(address & 0x1fff))
}

#[inline(never)]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_read_prg_prefetch_miss")
)]
fn nes_read_prg_prefetch_miss_parts(
    fetch_base: &mut u16,
    fetch_bytes: &mut [u8; 16],
    host: &dyn crate::bus::BusHost,
    prg_offsets: &[u32; 4],
    address: u16,
) -> u8 {
    let bank = usize::from((address >> 13) & 3);
    let base = address & 0xfff0;
    let offset = prg_offsets[bank] + u32::from(base & 0x1fff);
    *fetch_base = 0;
    if host.prg_prefetch(offset, fetch_bytes) {
        *fetch_base = base;
        return fetch_bytes[usize::from(address & 15)];
    }
    host.prg_read(offset + u32::from(address & 15))
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_cpu_dma_read")
)]
pub(crate) fn nes_cpu_dma_read(cart: &mut Cartridge, pc: u16, address: u16) -> u8 {
    // The DMC only fetches from $8000-$ffff.
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read(address) {
        return value;
    }
    nes_read_prg(pc, cart, address)
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_readw_cpu")
)]
fn nes_readw_cpu(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) -> u16 {
    u16::from(nes_read_cpu(cpu, bus, address))
        | (nes_read_cpu(cpu, bus, address.wrapping_add(1)) as u16) << 8
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_copy_dma_page")
)]
fn nes_copy_dma_page_parts(
    cpu_ram: &[u8; 2048],
    oam: &mut crate::registers::Oam,
    oam_address: u8,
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
    unsafe(link_section = ".nes_ramfunc.cpu.nes_dma_needs_bus_read")
)]
fn nes_dma_needs_bus_read(data: u8) -> bool {
    data >> 5 >= 3
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_write_cpu")
)]
fn nes_write_cpu(cpu: &mut Cpu, bus: &mut CpuBus, address: u16, data: u8) {
    bus.cart.write_burst = bus.cart.write_burst.wrapping_add(1);
    #[cfg(test)]
    if crate::cpu_test_bus::write(address, data) {
        return;
    }
    match address & 0xe000 {
        0 => {
            bus.ram[usize::from(address & 0x7ff)] = data;
            return;
        }
        8192 => {
            match address & 0x7 {
                0 => nes_write_ppu_control_state(&mut *bus.ppu, &mut bus.irq.nmi_delay, data),
                1 => nes_write_ppu_mask_state(&mut *bus.ppu, data),
                3 => nes_write_ppu_oam_address_state(&mut *bus.ppu, data),
                4 => nes_write_ppu_oam_data_state(&mut *bus.ppu, data),
                5 => nes_write_ppu_scroll_state(&mut *bus.ppu, data),
                6 | 7 => {
                    let irq_pending = &mut bus.irq.pending;
                    let host = bus.cart.bus.host;
                    let chr_base = bus.cart.bus.chr_base;
                    let mut bus = PpuMemoryBus::new(
                        &mut *bus.ppu,
                        &mut bus.cart.mapper,
                        &mut bus.cart.rom,
                        &bus.cart.chr_offsets,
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
            #[cfg(feature = "mapper-all")]
            if address < 0x4018 {
                bus.mapper_io_write(address, data);
            }
            if address == 0x4016 {
                nes_write_joypad(bus.joypad, data);
            } else if address == 0x4014 {
                let dma_odd_cycle: u8 = (cpu.cycles & 1) as u8;
                let copied_page = if nes_dma_needs_bus_read(data) {
                    false
                } else {
                    nes_copy_dma_page_parts(&*bus.ram, &mut bus.ppu.oam, bus.ppu.oam_addr, data)
                };
                if !copied_page {
                    let base: u16 = (data as u16) << 8;
                    let mut i: u16 = 0_u16;
                    while i < NES_PPU_OAM_SIZE as u16 {
                        let value = nes_read_cpu(cpu, bus, base.wrapping_add(i));
                        let oam_address = u16::from(bus.ppu.oam_addr).wrapping_add(i) as u8;
                        bus.ppu.oam.write(oam_address, value);
                        i = i.wrapping_add(1);
                    }
                }
                cpu.cycles = cpu.cycles.wrapping_add(513);
                cpu.cycles = cpu.cycles.wrapping_add(u16::from(dma_odd_cycle));
            } else if address < 0x4016 || address == 0x4017 {
                let frame_rate = bus.frame_rate;
                nes_write_apu_register(&mut *bus.apu, frame_rate, address, data);
            } else if address >= 0x4020 {
                bus.mapper_apu(address, data);
            }
            return;
        }
        24576 => {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            if let crate::mapper_state::MapperState::Mapper1(mapper) = &bus.cart.mapper.state
                && !mapper.wram_enabled(&bus.cart.rom)
            {
                return;
            }
            #[cfg(feature = "mapper-all")]
            bus.mapper_sram(address, data);
            nes_write_sram_bus(&mut bus.cart.rom, bus.cart.bus.host, address, data);
            return;
        }
        32768 | 40960 | 49152 | 57344 => {
            bus.mapper_write(address, data);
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
    unsafe(link_section = ".nes_ramfunc.cpu.nes_dummy_read")
)]
fn nes_dummy_read(cpu: &mut Cpu, bus: &mut CpuBus) {
    let pc = cpu.pc;
    nes_read_cpu(cpu, bus, pc);
}
#[inline(always)]
fn nes_imm(program_counter: &mut u16) -> u16 {
    let address = *program_counter;
    *program_counter = program_counter.wrapping_add(1);
    address
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_rel"))]
fn nes_rel(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let fresh10 = cpu.pc;
    cpu.pc = cpu.pc.wrapping_add(1);
    let data: i8 = nes_read_cpu(cpu, bus, fresh10) as i8;
    (cpu.pc as i32 + data as i32) as u16
}
#[inline(never)]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_abs"))]
fn nes_abs(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let fresh7 = cpu.pc;
    cpu.pc = cpu.pc.wrapping_add(1);
    let low_byte: u8 = nes_read_cpu(cpu, bus, fresh7);
    let fresh8 = cpu.pc;
    cpu.pc = cpu.pc.wrapping_add(1);
    let high_byte: u16 = u16::from(nes_read_cpu(cpu, bus, fresh8)) << 8;
    high_byte | u16::from(low_byte)
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_abx"))]
fn nes_abx(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let base_address: u16 = nes_abs(cpu, bus);
    let address: u16 = base_address.wrapping_add(u16::from(cpu.x));
    if address >> 8 != base_address >> 8 {
        cpu.cycles = cpu.cycles.wrapping_add(1);
    }
    address
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_abx2"))]
fn nes_abx2(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let base_address: u16 = nes_abs(cpu, bus);
    base_address.wrapping_add(u16::from(cpu.x))
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_aby"))]
fn nes_aby(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let base_address: u16 = nes_abs(cpu, bus);
    let address: u16 = base_address.wrapping_add(u16::from(cpu.y));
    if address >> 8 != base_address >> 8 {
        cpu.cycles = cpu.cycles.wrapping_add(1);
    }
    address
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_aby2"))]
fn nes_aby2(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let base_address: u16 = nes_abs(cpu, bus);
    base_address.wrapping_add(u16::from(cpu.y))
}
#[inline]
fn nes_zp(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let address = nes_imm(&mut cpu.pc);
    nes_read_cpu(cpu, bus, address) as u16
}
#[inline]
fn nes_zpx(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    nes_zp(cpu, bus).wrapping_add(u16::from(cpu.x)) & 0xff
}
#[inline]
fn nes_zpy(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    nes_zp(cpu, bus).wrapping_add(u16::from(cpu.y)) & 0xff
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_izx"))]
fn nes_izx(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let address = (nes_zp(cpu, bus) as u8).wrapping_add(cpu.x);
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    nes_read_zero_page_pointer(&mut ram_bus, address)
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_izy"))]
fn nes_izy(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let pointer = nes_zp(cpu, bus) as u8;
    let y = cpu.y;
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    let address = nes_read_zero_page_pointer(&mut ram_bus, pointer);
    if address as i32 >> 8_i32 != (address as i32 + y as i32) >> 8_i32 {
        cpu.cycles = cpu.cycles.wrapping_add(1);
    }
    address.wrapping_add(u16::from(y))
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_izy2"))]
fn nes_izy2(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let pointer = nes_zp(cpu, bus) as u8;
    let y = cpu.y;
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    let address = nes_read_zero_page_pointer(&mut ram_bus, pointer);
    address.wrapping_add(u16::from(y))
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_ind"))]
fn nes_ind(cpu: &mut Cpu, bus: &mut CpuBus) -> u16 {
    let address: u16 = nes_abs(cpu, bus);
    u16::from(nes_read_cpu(cpu, bus, address))
        | (nes_read_cpu(cpu, bus, address & 0xff00 | address.wrapping_add(1) & 0xff) as u16) << 8
}
trait Memory {
    fn read(&mut self, address: u16) -> u8;
    fn write(&mut self, address: u16, value: u8);
}

#[inline]
fn nes_read_zero_page_pointer(bus: &mut impl Memory, address: u8) -> u16 {
    let low = u16::from(bus.read(u16::from(address)));
    let high = u16::from(bus.read(u16::from(address.wrapping_add(1))));
    low | high << 8
}

#[inline]
fn nes_stack_read(bus: &mut impl Memory, stack_pointer: u8) -> u8 {
    bus.read(0x100 | u16::from(stack_pointer))
}

#[inline]
fn nes_stack_write(bus: &mut impl Memory, stack_pointer: u8, value: u8) {
    bus.write(0x100 | u16::from(stack_pointer), value);
}

/// Internal-RAM bus used by the disjoint zero-page instruction slice.
struct CpuRamBus<'a> {
    ram: &'a mut [u8; 2048],
}

impl Memory for CpuRamBus<'_> {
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
fn nes_load_value_parts(accumulator: &mut u8, status: &mut CpuStatus, value: u8) {
    nes_transfer_register(accumulator, status, value, true);
}

#[inline]
fn nes_store_zero_page(value: u8, bus: &mut impl Memory, address: u8) {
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
fn nes_logic_zero_page<B: Memory>(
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
fn nes_arithmetic_zero_page<B: Memory>(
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
fn nes_shift_zero_page<B: Memory>(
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
fn nes_rmw_shift_logic_zero_page<B: Memory>(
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
fn nes_rmw_rra_zero_page<B: Memory>(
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
fn nes_rmw_dcp_zero_page<B: Memory>(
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
fn nes_rmw_isc_zero_page<B: Memory>(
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
fn nes_increment_zero_page<B: Memory>(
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
fn nes_push_nmi_state(sp: &mut u8, pc: u16, status: &mut CpuStatus, bus: &mut impl Memory) {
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
fn nes_push_irq_state(cpu: &mut crate::nes::Cpu, ram: &mut [u8; 2048]) {
    let high_sp = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(high_sp, (cpu.pc >> 8) as u8);
    ram[0x100 + usize::from(high_sp)] = (cpu.pc >> 8) as u8;

    let low_sp = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(low_sp, cpu.pc as u8);
    ram[0x100 + usize::from(low_sp)] = cpu.pc as u8;

    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.status.set(CpuStatus::BREAK, false);
    let status_sp = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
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
    unsafe(link_section = ".nes_ramfunc.cpu.nes_rmw_read")
)]
fn nes_rmw_read(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) -> u8 {
    let value: u8 = nes_read_cpu(cpu, bus, address);
    nes_write_cpu(cpu, bus, address, value);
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
fn nes_shift_memory(cpu: &mut Cpu, bus: &mut CpuBus, address: u16, operation: ShiftOperation) {
    let value = nes_rmw_read(cpu, bus, address);
    let (result, carry) = nes_shift_value(value, cpu.status.contains(CpuStatus::CARRY), operation);
    cpu.status.set(CpuStatus::CARRY, carry);
    nes_write_cpu(cpu, bus, address, result);
    cpu.status.update_nz(result);
}

#[inline]
fn nes_rmw_shift_logic(
    cpu: &mut Cpu,
    bus: &mut CpuBus,
    address: u16,
    shift: ShiftOperation,
    logic: LogicOperation,
) {
    let value = nes_rmw_read(cpu, bus, address);
    let (result, carry) = nes_shift_value(value, cpu.status.contains(CpuStatus::CARRY), shift);
    cpu.status.set(CpuStatus::CARRY, carry);
    nes_write_cpu(cpu, bus, address, result);
    nes_logic_value(&mut cpu.a, &mut cpu.status, result, logic);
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
fn nes_load_value(cpu: &mut crate::nes::Cpu, value: u8, register: CpuRegister) {
    let destination = match register {
        CpuRegister::Accumulator => &mut cpu.a,
        CpuRegister::X => &mut cpu.x,
        CpuRegister::Y => &mut cpu.y,
    };
    nes_transfer_register(destination, &mut cpu.status, value, true);
}

#[inline]
fn nes_store_value(cpu: &crate::nes::Cpu, register: CpuRegister) -> u8 {
    let value = match register {
        CpuRegister::Accumulator => cpu.a,
        CpuRegister::X => cpu.x,
        CpuRegister::Y => cpu.y,
    };
    value
}

#[inline]
fn nes_set_flag(status: &mut CpuStatus, flag: u8, value: bool) {
    status.set(flag, value);
}

#[inline]
fn nes_increment_memory(
    cpu: &mut Cpu,
    bus: &mut CpuBus,
    address: u16,
    operation: IncrementOperation,
) {
    let value = nes_increment_value(nes_rmw_read(cpu, bus, address), operation);
    nes_write_cpu(cpu, bus, address, value);
    cpu.status.update_nz(value);
}

#[inline]
fn nes_rmw_rra(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) {
    let value = nes_rmw_read(cpu, bus, address);
    let (result, rotate_carry) = nes_shift_value(
        value,
        cpu.status.contains(CpuStatus::CARRY),
        ShiftOperation::Ror,
    );
    cpu.status.set(CpuStatus::CARRY, rotate_carry);
    nes_write_cpu(cpu, bus, address, result);
    nes_arithmetic_value(
        &mut cpu.a,
        &mut cpu.status,
        result,
        ArithmeticOperation::Adc,
    );
}

#[inline]
fn nes_rmw_dcp(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) {
    let result = nes_increment_value(
        nes_rmw_read(cpu, bus, address),
        IncrementOperation::Decrement,
    );
    nes_write_cpu(cpu, bus, address, result);
    nes_compare_value(cpu.a, &mut cpu.status, result);
}

#[inline]
fn nes_rmw_isc(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) {
    let result = nes_increment_value(
        nes_rmw_read(cpu, bus, address),
        IncrementOperation::Increment,
    );
    nes_write_cpu(cpu, bus, address, result);
    nes_arithmetic_value(
        &mut cpu.a,
        &mut cpu.status,
        result,
        ArithmeticOperation::Sbc,
    );
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_pla"))]
fn nes_pla(cpu: &mut Cpu, bus: &mut CpuBus, _address: u16) {
    nes_dummy_read(cpu, bus);
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    nes_pla_parts(cpu, &mut ram_bus);
}

#[inline]
fn nes_pla_parts(cpu: &mut crate::nes::Cpu, bus: &mut impl Memory) {
    cpu.sp = cpu.sp.wrapping_add(1);
    cpu.a = nes_stack_read(bus, cpu.sp);
    cpu.status.update_nz(cpu.a);
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_pha"))]
fn nes_pha(cpu: &mut Cpu, bus: &mut CpuBus, _address: u16) {
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    nes_pha_parts(cpu, &mut ram_bus);
}

#[inline]
fn nes_pha_parts(cpu: &mut crate::nes::Cpu, bus: &mut impl Memory) {
    let stack_pointer = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    nes_stack_write(bus, stack_pointer, cpu.a);
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_plp"))]
fn nes_plp(cpu: &mut Cpu, bus: &mut CpuBus, _address: u16) {
    nes_dummy_read(cpu, bus);
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    nes_plp_parts(cpu, &mut ram_bus);
}

#[inline]
fn nes_plp_parts(cpu: &mut crate::nes::Cpu, bus: &mut impl Memory) {
    cpu.sp = cpu.sp.wrapping_add(1);
    cpu.status = CpuStatus::from_bits(nes_stack_read(bus, cpu.sp));
    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.status.set(CpuStatus::BREAK, false);
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_php"))]
fn nes_php(cpu: &mut Cpu, bus: &mut CpuBus, _address: u16) {
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    nes_php_parts(cpu, &mut ram_bus);
}

#[inline]
fn nes_php_parts(cpu: &mut crate::nes::Cpu, bus: &mut impl Memory) {
    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.status.set(CpuStatus::BREAK, true);
    let stack_pointer = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    nes_stack_write(bus, stack_pointer, cpu.status.bits());
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_branch")
)]
fn nes_branch(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) {
    nes_dummy_read(cpu, bus);
    let pc_old: u16 = cpu.pc;
    cpu.pc = address;
    cpu.cycles = cpu.cycles.wrapping_add(1);
    if (cpu.pc ^ pc_old) >> 8 != 0 {
        nes_dummy_read(cpu, bus);
        cpu.cycles = cpu.cycles.wrapping_add(1);
    }
}
#[inline]
fn nes_branch_if(cpu: &mut Cpu, bus: &mut CpuBus, address: u16, condition: bool) {
    if condition {
        nes_branch(cpu, bus, address);
    }
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_brk"))]
fn nes_brk(cpu: &mut Cpu, bus: &mut CpuBus, _address: u16) {
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    nes_brk_parts(cpu, &mut ram_bus);
    cpu.pc = nes_readw_cpu(cpu, bus, NES_VERCTOR_IRQBRK as u16);
}

#[inline]
fn nes_brk_parts(cpu: &mut crate::nes::Cpu, bus: &mut impl Memory) {
    cpu.pc = cpu.pc.wrapping_add(1);
    let high_sp = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    nes_stack_write(bus, high_sp, (cpu.pc >> 8) as u8);
    let low_sp = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    nes_stack_write(bus, low_sp, cpu.pc as u8);
    cpu.status.set(CpuStatus::BREAK, true);
    let status_sp = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    nes_stack_write(bus, status_sp, cpu.status.bits());
    cpu.status.set(CpuStatus::INTERRUPT_DISABLE, true);
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_rti"))]
fn nes_rti(cpu: &mut Cpu, bus: &mut CpuBus, _address: u16) {
    nes_dummy_read(cpu, bus);
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    cpu.pc = nes_rti_parts(cpu, &mut ram_bus);
}

#[inline]
fn nes_rti_parts(cpu: &mut crate::nes::Cpu, bus: &mut impl Memory) -> u16 {
    cpu.sp = cpu.sp.wrapping_add(1);
    cpu.status = CpuStatus::from_bits(nes_stack_read(bus, cpu.sp));
    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.sp = cpu.sp.wrapping_add(1);
    let low = nes_stack_read(bus, cpu.sp);
    cpu.sp = cpu.sp.wrapping_add(1);
    let high = nes_stack_read(bus, cpu.sp);
    (u16::from(high) << 8) | u16::from(low)
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_jsr"))]
fn nes_jsr(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) {
    nes_dummy_read(cpu, bus);
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    nes_jsr_parts(cpu, &mut ram_bus, address);
}

#[inline]
fn nes_jsr_parts(cpu: &mut crate::nes::Cpu, bus: &mut impl Memory, address: u16) {
    let return_address = cpu.pc.wrapping_sub(1);
    let high_sp = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    nes_stack_write(bus, high_sp, (return_address >> 8) as u8);
    let low_sp = cpu.sp;
    cpu.sp = cpu.sp.wrapping_sub(1);
    nes_stack_write(bus, low_sp, return_address as u8);
    cpu.pc = address;
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_rts"))]
fn nes_rts(cpu: &mut Cpu, bus: &mut CpuBus, _address: u16) {
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    cpu.pc = nes_rts_parts(cpu, &mut ram_bus);
    nes_dummy_read(cpu, bus);
    nes_dummy_read(cpu, bus);
    cpu.pc = cpu.pc.wrapping_add(1);
}

#[inline]
fn nes_rts_parts(cpu: &mut crate::nes::Cpu, bus: &mut impl Memory) -> u16 {
    cpu.sp = cpu.sp.wrapping_add(1);
    let low = nes_stack_read(bus, cpu.sp);
    cpu.sp = cpu.sp.wrapping_add(1);
    let high = nes_stack_read(bus, cpu.sp);
    (u16::from(high) << 8) | u16::from(low)
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_jmp"))]
fn nes_jmp(cpu: &mut Cpu, address: u16) {
    cpu.pc = address;
}
#[inline]
fn nes_bit_value(accumulator: u8, status: &mut CpuStatus, operand: u8) {
    status.set(CpuStatus::NEGATIVE, operand & CpuStatus::NEGATIVE != 0);
    status.set(CpuStatus::OVERFLOW, operand & CpuStatus::OVERFLOW != 0);
    status.set(CpuStatus::ZERO, accumulator & operand == 0);
}

#[inline]
fn nes_bit_cpu(cpu: &mut crate::nes::Cpu, operand: u8) {
    nes_bit_value(cpu.a, &mut cpu.status, operand);
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_nop"))]
fn nes_nop(_address: u16) {}
#[inline]
fn nes_sax_value(cpu: &crate::nes::Cpu) -> u8 {
    cpu.a & cpu.x
}
#[inline]
fn nes_lax_value(accumulator: &mut u8, x: &mut u8, status: &mut CpuStatus, operand: u8) {
    *accumulator = operand;
    *x = operand;
    status.update_nz(operand);
}

#[inline]
fn nes_lax_cpu(cpu: &mut crate::nes::Cpu, operand: u8) {
    nes_lax_value(&mut cpu.a, &mut cpu.x, &mut cpu.status, operand);
}
#[inline]
fn nes_anc_cpu(cpu: &mut crate::nes::Cpu, operand: u8) {
    cpu.a &= operand;
    cpu.status.update_nz(cpu.a);
    cpu.status.set(CpuStatus::CARRY, cpu.a & 0x80 != 0);
}
#[inline]
fn nes_alr_cpu(cpu: &mut crate::nes::Cpu, operand: u8) {
    cpu.a &= operand;
    cpu.status.set(CpuStatus::CARRY, cpu.a & 1 != 0);
    cpu.a >>= 1;
    cpu.status.update_nz(cpu.a);
}
#[inline]
fn nes_arr_cpu(cpu: &mut crate::nes::Cpu, operand: u8) {
    cpu.a &= operand;
    cpu.a = (cpu.a >> 1) | (u8::from(cpu.status.contains(CpuStatus::CARRY)) << 7);
    cpu.status.update_nz(cpu.a);
    cpu.status.set(CpuStatus::CARRY, cpu.a & 0x40 != 0);
    cpu.status
        .set(CpuStatus::OVERFLOW, ((cpu.a >> 5) ^ (cpu.a >> 6)) & 1 != 0);
}
#[inline]
fn nes_xaa_cpu(cpu: &mut crate::nes::Cpu, operand: u8) {
    cpu.a &= cpu.x & operand;
    cpu.status.update_nz(cpu.a);
}
#[inline]
fn nes_axs_cpu(cpu: &mut crate::nes::Cpu, operand: u8) {
    let data = u16::from(cpu.a & cpu.x).wrapping_sub(u16::from(operand));
    cpu.x = data as u8;
    cpu.status.update_nz(cpu.x);
    cpu.status.set(CpuStatus::CARRY, data & 0x8000 == 0);
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_ahx"))]
fn nes_ahx(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) {
    let base_address: u16 = address.wrapping_sub(u16::from(cpu.y));
    let value: u8 =
        (u16::from(cpu.a) & u16::from(cpu.x) & (base_address >> 8).wrapping_add(1)) as u8;
    if address >> 8 != base_address >> 8 {
        nes_write_cpu(cpu, bus, (u16::from(value) << 8) | (address & 0xff), value);
    } else {
        nes_write_cpu(cpu, bus, address, value);
    };
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_shy"))]
fn nes_shy(cpu: &mut Cpu, bus: &mut CpuBus, base_address: u16) {
    let address: u16 = base_address.wrapping_add(u16::from(cpu.x));
    let value: u8 = (u16::from(cpu.y) & (base_address >> 8).wrapping_add(1)) as u8;
    if address >> 8 != base_address >> 8 {
        nes_write_cpu(cpu, bus, (u16::from(value) << 8) | (address & 0xff), value);
    } else {
        nes_write_cpu(cpu, bus, address, value);
    };
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_shx"))]
fn nes_shx(cpu: &mut Cpu, bus: &mut CpuBus, base_address: u16) {
    let address: u16 = base_address.wrapping_add(u16::from(cpu.y));
    let value: u8 = (u16::from(cpu.x) & (base_address >> 8).wrapping_add(1)) as u8;
    if address >> 8 != base_address >> 8 {
        nes_write_cpu(cpu, bus, (u16::from(value) << 8) | (address & 0xff), value);
    } else {
        nes_write_cpu(cpu, bus, address, value);
    };
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nesas"))]
fn nesas(cpu: &mut Cpu, bus: &mut CpuBus, address: u16) {
    let base_address: u16 = address.wrapping_sub(u16::from(cpu.y));
    cpu.sp = cpu.a & cpu.x;
    let value: u8 = (u16::from(cpu.sp) & (base_address >> 8).wrapping_add(1)) as u8;
    if address >> 8 != base_address >> 8 {
        nes_write_cpu(cpu, bus, (u16::from(value) << 8) | (address & 0xff), value);
    } else {
        nes_write_cpu(cpu, bus, address, value);
    };
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_las"))]
fn nes_las_cpu(cpu: &mut crate::nes::Cpu, operand: u8) {
    cpu.sp = operand & cpu.sp;
    cpu.x = cpu.sp;
    cpu.a = cpu.x;
    cpu.status.update_nz(cpu.a);
}
#[inline]
#[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.cpu.nes_nmi"))]
fn nes_nmi(cpu: &mut Cpu, bus: &mut CpuBus) {
    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
    nes_push_nmi_state(&mut cpu.sp, cpu.pc, &mut cpu.status, &mut ram_bus);
    cpu.pc = nes_readw_cpu(cpu, bus, NES_VERCTOR_NMI as u16);
    cpu.cycles = cpu.cycles.wrapping_add(7);
    nes_mapper_cpu_tick(bus, 7_u16);
}
pub(crate) fn nes_cpu_reset(cpu: &mut Cpu, bus: &mut CpuBus) {
    bus.cart.prefetch_enabled = bus.cart.bus.host.supports_prefetch();
    cpu.status.set(CpuStatus::INTERRUPT_DISABLE, true);
    cpu.sp = cpu.sp.wrapping_sub(3);
    nes_write_cpu(cpu, bus, 0x4015_u16, 0_u8);
    cpu.pc = nes_readw_cpu(cpu, bus, NES_VERCTOR_RESET as u16);
    cpu.cycles = 7_u16;
}

#[cfg(test)]
mod bus_callback_tests {
    use super::{
        CpuRamBus, CpuRegister, nes_copy_dma_page_parts, nes_prg_bank_byte, nes_prg_bank_slice,
    };
    use crate::nes::Machine;

    fn nes_read_cpu(nes: &mut Machine, address: u16) -> u8 {
        let (cpu, mut bus) = nes.cpu_bus();
        super::nes_read_cpu(cpu, &mut bus, address)
    }

    fn nes_read_cpu_inner(nes: &mut Machine, address: u16) -> u8 {
        let (cpu, mut bus) = nes.cpu_bus();
        super::nes_read_cpu_inner(cpu, &mut bus, address)
    }

    fn nes_cpu_dma_read(nes: &mut Machine, address: u16) -> u8 {
        let pc = nes.cpu.pc;
        super::nes_cpu_dma_read(&mut nes.cart, pc, address)
    }

    fn nes_write_cpu(nes: &mut Machine, address: u16, data: u8) {
        let (cpu, mut bus) = nes.cpu_bus();
        super::nes_write_cpu(cpu, &mut bus, address, data)
    }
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

    fn install_bus(nes: &mut nes::Machine<'_>, bus: &Rc<RefCell<MockBus>>, prefetch: bool) {
        ACTIVE_BUS.with(|slot| slot.replace(Some(Rc::clone(bus))));
        nes.cart.prefetch_enabled = prefetch;
        nes.cart.bus = crate::bus::BusCallbacks {
            host: if prefetch {
                &BUS_PREFETCH
            } else {
                &BUS_NO_PREFETCH
            },
            prg_base: 0,
            chr_base: 0,
        };
    }

    fn new_context() -> alloc::boxed::Box<nes::Machine<'static>> {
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
        nes.cpu.pc = 0x8000;
        nes.cpu.cycles = 0;
        let _active = crate::cpu_test_bus::activate(&bus);
        // SAFETY: active flat bus handles every CPU-visible access.
        nes.run_cpu(1);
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
        assert!(nes.cpu.status.contains(CpuStatus::CARRY));
        assert!(!nes.cpu.status.contains(CpuStatus::NEGATIVE));
        assert!(!nes.cpu.status.contains(CpuStatus::ZERO));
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
            nes.cpu.pc = 0x8000;
            nes.cpu.cycles = 0;
            nes.cpu.a = if opcode == 0xc7 { 0x04 } else { 0x01 };
            nes.cpu.status = CpuStatus::from_bits(if opcode == 0x67 {
                CpuStatus::CARRY
            } else {
                CpuStatus::UNUSED
            });
            let _active = crate::cpu_test_bus::activate(&bus);
            // SAFETY: active flat bus handles every CPU-visible access.
            nes.run_cpu(1);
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
            nes.cpu.pc = 0x8000;
            nes.cpu.cycles = 0;
            nes.cpu.a = if expected_write { 0 } else { 0x11 };
            nes.cpu.x = if opcode == 0x96 { value } else { 0 };
            nes.cpu.y = 0;
            match index_register {
                CpuRegister::X => nes.cpu.x = index,
                CpuRegister::Y => nes.cpu.y = index,
                CpuRegister::Accumulator => unreachable!(),
            }
            // STX source differs from its Y index.
            if expected_write {
                nes.cpu.x = value;
            }
            let _active = crate::cpu_test_bus::activate(&bus);
            // SAFETY: active flat bus handles every CPU-visible access.
            nes.run_cpu(1);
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
                assert_eq!(nes.cpu.a, value);
                assert!(nes.cpu.status.contains(CpuStatus::NEGATIVE));
            } else if opcode == 0xb6 {
                assert_eq!(nes.cpu.x, value);
            }
            nes::nes_deinit(nes);
        }
    }

    #[test]
    fn nmi_state_push_uses_disjoint_order_and_wrapping_stack() {
        let mut cpu = crate::nes::nes_init();
        cpu.cpu.sp = 0;
        cpu.cpu.pc = 0x8123;
        cpu.cpu.status = CpuStatus::from_bits(CpuStatus::BREAK | CpuStatus::CARRY);
        let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
        let _active = crate::cpu_test_bus::activate(&bus);
        let state = &mut cpu.cpu;
        let mut memory = CpuRamBus {
            ram: &mut cpu.cpu_ram,
        };
        super::nes_push_nmi_state(&mut state.sp, state.pc, &mut state.status, &mut memory);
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
        assert_eq!(cpu.cpu.sp, 0xfd);
        assert!(cpu.cpu.status.contains(CpuStatus::UNUSED));
        assert!(!cpu.cpu.status.contains(CpuStatus::BREAK));
        assert!(cpu.cpu.status.contains(CpuStatus::INTERRUPT_DISABLE));
        assert!(cpu.cpu.status.contains(CpuStatus::CARRY));
        drop(memory);
        nes::nes_deinit(cpu);
    }

    #[test]
    fn prg_bank_accessors_validate_bank_and_page_ranges() {
        let mut nes = new_context();
        assert!(nes_prg_bank_slice(&nes, 0).is_none());
        assert!(nes_prg_bank_slice(&nes, 4).is_none());
        assert_eq!(nes_prg_bank_byte(&nes, 0, 0), None);

        nes.cart.prg_banks[0] = crate::nes::PrgBank::Rom(0);
        assert!(nes_prg_bank_slice(&nes, 0).is_none());

        #[cfg(feature = "mapper-all")]
        {
            nes.cart.mapper.state.select(31);
            if let crate::mapper_state::MapperState::Mapper31(mapper) = &mut nes.cart.mapper.state {
                mapper.prg_buf[3 * 0x2000..].fill(0x5a);
            }
            nes.cart.prg_banks[3] = crate::nes::PrgBank::Mapper31(3);
            let bank = nes_prg_bank_slice(&nes, 3).expect("last Mapper 31 bank");
            assert_eq!(bank.len(), 0x2000);
            assert_eq!(bank[0], 0x5a);
            assert_eq!(nes_prg_bank_byte(&nes, 3, 0x1fff), Some(0x5a));
            assert_eq!(nes_prg_bank_byte(&nes, 3, 0x2000), None);

            nes.cart.prg_banks[3] = crate::nes::PrgBank::Mapper31(4);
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
        nes.cart.rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, false);

        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);
        assert!(matches!(
            nes.cart.prg_banks[0],
            crate::nes::PrgBank::Unmapped
        ));
        assert_eq!(nes.cart.prg_offsets[0], 8192);
        assert_eq!(nes_read_cpu_inner(&mut *nes, 0x8000), 0x11);

        nes_mapper::nes_load_prgrom_8k(0, 2, &mut *nes);
        assert_eq!(nes.cart.prg_offsets[0], 16384);
        assert_eq!(nes_read_cpu_inner(&mut *nes, 0x8000), 0x12);
        assert_eq!(bus.borrow().prg_reads, [8192, 16384]);

        assert_eq!(nes_cpu_dma_read(&mut *nes, 0x8005), 0x12);
        assert_eq!(*bus.borrow().prg_reads.last().unwrap(), 16389);

        nes.cpu.cycles = 0;
        nes_write_cpu(&mut *nes, 0x4014, 0x80);
        assert_eq!(nes.cpu.cycles, 513);
        for index in 0..256 {
            assert_eq!(nes.ppu.oam.read(index as u8), 0x12);
        }

        for (index, byte) in bus.borrow_mut().ram.iter_mut().enumerate() {
            *byte = index as u8;
        }
        nes_write_cpu(&mut *nes, 0x4014, 0x60);
        assert_eq!(nes.cpu.cycles, 1027);
        for index in 0..256 {
            assert_eq!(nes.ppu.oam.read(index as u8), index as u8);
        }
        assert_eq!(bus.borrow().prg_reads.len(), 2 + 1 + 256);
        assert_eq!(bus.borrow().ram_reads.len(), 256);
        nes::nes_deinit(nes);
    }

    #[test]
    fn direct_ram_dma_copy_wraps_at_oam_address() {
        let context = new_context();
        let mut cpu_ram = [0; 2048];
        for (index, byte) in cpu_ram[0x300..0x400].iter_mut().enumerate() {
            *byte = index as u8;
        }
        let mut oam = crate::registers::Oam::default();
        assert!(nes_copy_dma_page_parts(&cpu_ram, &mut oam, 0xfe, 3,));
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
        nes.cart.prefetch_enabled = false;
        nes.reset_cpu();
        assert!(nes.cart.prefetch_enabled);
        install_bus(&mut nes, &bus, false);
        nes.cart.prefetch_enabled = true;
        nes.reset_cpu();
        assert!(!nes.cart.prefetch_enabled);
        nes::nes_deinit(nes);
    }

    #[test]
    fn inline_ram_reads_keep_mirrors_and_vector_bus_override() {
        let mut nes = new_context();
        nes.cpu_ram[7] = 0x42;
        nes.cart.fetch_bytes[7] = 0xff;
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
        nes.cart.rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, true);
        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);

        nes.cpu.pc = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(nes.cart.fetch_base, 0x8000);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert!(bus.borrow().prg_reads.is_empty());

        nes.cpu.pc = 0x8002;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8001), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert!(bus.borrow().prg_reads.is_empty());

        nes.cpu.pc = 0x9000;
        assert_eq!(nes_read_cpu(&mut *nes, 0x9000), 0x11);
        assert_eq!(bus.borrow().prg_reads, [12288]);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert_eq!(nes.cart.fetch_base, 0x8000);

        nes.cpu.pc = 0x8003;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8002), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert!(bus.borrow().prg_reads.len() == 1);
        nes::nes_deinit(nes);
    }

    #[test]
    fn prg_prefetch_fallback_retries_and_bank_remap_invalidates() {
        let bus = prefetch_bus(false);
        let mut nes = new_context();
        nes.cart.rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, true);
        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);

        nes.cpu.pc = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(nes.cart.fetch_base, 0);
        assert_eq!(bus.borrow().prg_prefetches, [8192]);
        assert_eq!(bus.borrow().prg_reads, [8192]);

        bus.borrow_mut().allow_prefetch = true;
        nes.cpu.pc = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(nes.cart.fetch_base, 0x8000);
        assert_eq!(bus.borrow().prg_prefetches, [8192, 8192]);
        assert_eq!(bus.borrow().prg_reads, [8192]);

        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);
        assert_eq!(nes.cart.fetch_base, 0x8000);
        nes.cpu.pc = 0x8002;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8001), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192, 8192]);

        nes_mapper::nes_load_prgrom_8k(0, 2, &mut *nes);
        assert_eq!(nes.cart.fetch_base, 0);
        nes.cpu.pc = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x12);
        assert_eq!(bus.borrow().prg_prefetches, [8192, 8192, 16384]);
        nes::nes_deinit(nes);
    }

    #[test]
    fn failed_prefetch_cannot_keep_stale_valid_tag_after_partial_copy() {
        let bus = prefetch_bus(true);
        let mut nes = new_context();
        nes.cart.rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, true);
        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);

        nes.cpu.pc = 0x8001;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(nes.cart.fetch_base, 0x8000);

        bus.borrow_mut().allow_prefetch = false;
        bus.borrow_mut().clobber_failed_prefetch = true;
        nes.cpu.pc = 0x8011;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8010), 0x11);
        assert_eq!(nes.cart.fetch_base, 0);
        assert_eq!(bus.borrow().prg_reads, [8192 + 0x10]);

        nes.cpu.pc = 0x9000;
        assert_eq!(nes_read_cpu(&mut *nes, 0x8000), 0x11);
        assert_eq!(bus.borrow().prg_reads, [8192 + 0x10, 8192]);
        nes::nes_deinit(nes);
    }

    #[test]
    fn prg_prefetch_handles_sector_edge_and_writable_ram_without_cache() {
        let bus = prefetch_bus(true);
        let mut nes = new_context();
        nes.cart.rom.prg_rom_size = 4;
        install_bus(&mut *nes, &bus, true);
        nes_mapper::nes_load_prgrom_8k(0, 1, &mut *nes);

        nes.cpu.pc = 0x81f1;
        assert_eq!(nes_read_cpu(&mut *nes, 0x81f0), 0x11);
        assert_eq!(bus.borrow().prg_prefetches, [8192 + 0x1f0]);
        nes.cpu.pc = 0x8200;
        assert_eq!(nes_read_cpu(&mut *nes, 0x81ff), 0x11);
        assert_eq!(bus.borrow().prg_prefetches.len(), 1);
        nes.cpu.pc = 0x8201;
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
        nes.cart.rom.mapper_number = 1;
        nes.cart.mapper.state.select(1);
        if let crate::mapper_state::MapperState::Mapper1(mapper) = &mut nes.cart.mapper.state {
            mapper.prg_bank = 0x10;
        }
        install_bus(&mut *nes, &bus, false);

        assert_eq!(nes_read_cpu(&mut *nes, 0x6000), 0);
        nes_write_cpu(&mut *nes, 0x6000, 0x33);
        assert!(bus.borrow().ram_reads.is_empty());
        assert!(bus.borrow().ram_writes.is_empty());

        if let crate::mapper_state::MapperState::Mapper1(mapper) = &mut nes.cart.mapper.state {
            mapper.prg_bank = 0;
        }
        assert_eq!(nes_read_cpu(&mut *nes, 0x6000), 0x5a);
        nes_write_cpu(&mut *nes, 0x6001, 0x33);
        assert_eq!(bus.borrow().ram_writes, [(1, 0x33)]);
        assert_eq!(bus.borrow().ram[1], 0x33);
        assert_eq!(nes.cart.rom.sram_dirty, 1);
        nes::nes_deinit(nes);
    }
}
pub(crate) fn nes_cpu_init(cpu: &mut Cpu) {
    cpu.status = CpuStatus::from_bits(0_u8);
    cpu.y = cpu.status.bits();
    cpu.x = cpu.y;
    cpu.a = cpu.x;
    cpu.status = CpuStatus::from_bits(0_u8);
    cpu.status.set(CpuStatus::UNUSED, true);
    cpu.status.set(CpuStatus::INTERRUPT_DISABLE, true);
    cpu.sp = 0_u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_opcode")
)]
pub(crate) fn nes_opcode(cpu: &mut Cpu, bus: &mut CpuBus, ticks: u16) {
    while ticks > cpu.cycles {
        let cpu_cycles_before: u16 = cpu.cycles;
        let mut prev_i = cpu.status.contains(CpuStatus::INTERRUPT_DISABLE);
        let fresh0 = cpu.pc;
        cpu.pc = cpu.pc.wrapping_add(1);
        cpu.opcode = nes_read_cpu(cpu, bus, fresh0);
        bus.cart.write_burst = 0_u8;
        match cpu.opcode {
            0 => {
                nes_brk(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            1 => {
                let address = nes_izx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            3 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            4 => {
                nes_nop(nes_zp(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            5 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::Ora,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            6 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Asl,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            7 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Asl,
                        LogicOperation::Ora,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            8 => {
                nes_php(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            9 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            10 => {
                nes_shift_register(&mut cpu.a, &mut cpu.status, ShiftOperation::Asl);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            11 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_anc_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            12 => {
                nes_nop(nes_abs(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            13 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            14 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Asl);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            15 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            16 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = !cpu.status.contains(CpuStatus::NEGATIVE);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            17 => {
                let address = nes_izy(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            19 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            20 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            21 => {
                let address = nes_zpx(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::Ora,
                );
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            22 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Asl,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            23 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Asl,
                        LogicOperation::Ora,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            24 => {
                nes_set_flag(&mut cpu.status, CpuStatus::CARRY, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            25 => {
                let address = nes_aby(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            26 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            27 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            28 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            29 => {
                let address = nes_abx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            30 => {
                {
                    let address = nes_abx2(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Asl);
                }
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            31 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            32 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_jsr(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            33 => {
                let address = nes_izx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            35 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            36 => {
                {
                    let arg0 = nes_zp(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_bit_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            37 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::And,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            38 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Rol,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            39 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Rol,
                        LogicOperation::And,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            40 => {
                nes_plp(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            41 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            42 => {
                nes_shift_register(&mut cpu.a, &mut cpu.status, ShiftOperation::Rol);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            43 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_anc_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            44 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_bit_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            45 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            46 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Rol);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            47 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            48 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = cpu.status.contains(CpuStatus::NEGATIVE);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            49 => {
                let address = nes_izy(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            51 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            52 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            53 => {
                let address = nes_zpx(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::And,
                );
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            54 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Rol,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            55 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Rol,
                        LogicOperation::And,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            56 => {
                nes_set_flag(&mut cpu.status, CpuStatus::CARRY, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            57 => {
                let address = nes_aby(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            58 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            59 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            60 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            61 => {
                let address = nes_abx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            62 => {
                {
                    let address = nes_abx2(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Rol);
                }
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            63 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            64 => {
                nes_rti(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            65 => {
                let address = nes_izx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            67 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            68 => {
                nes_nop(nes_zp(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            69 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::Eor,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            70 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Lsr,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            71 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Lsr,
                        LogicOperation::Eor,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            72 => {
                nes_pha(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            73 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            74 => {
                nes_shift_register(&mut cpu.a, &mut cpu.status, ShiftOperation::Lsr);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            75 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_alr_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            76 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_jmp(cpu, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            77 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            78 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Lsr);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            79 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            80 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = !cpu.status.contains(CpuStatus::OVERFLOW);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            81 => {
                let address = nes_izy(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            83 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            84 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            85 => {
                let address = nes_zpx(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::Eor,
                );
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            86 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Lsr,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            87 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Lsr,
                        LogicOperation::Eor,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            88 => {
                nes_set_flag(&mut cpu.status, CpuStatus::INTERRUPT_DISABLE, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            89 => {
                let address = nes_aby(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            90 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            91 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            92 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            93 => {
                let address = nes_abx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            94 => {
                {
                    let address = nes_abx2(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Lsr);
                }
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            95 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            96 => {
                nes_rts(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            97 => {
                {
                    let address = nes_izx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            99 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            100 => {
                nes_nop(nes_zp(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            101 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_arithmetic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    ArithmeticOperation::Adc,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            102 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Ror,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            103 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_rra_zero_page(&mut cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            104 => {
                nes_pla(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            105 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Adc);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            106 => {
                nes_shift_register(&mut cpu.a, &mut cpu.status, ShiftOperation::Ror);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            107 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_arr_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            108 => {
                {
                    let arg0 = nes_ind(cpu, bus);
                    nes_jmp(cpu, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            109 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Adc);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            110 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Ror);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            111 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            112 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = cpu.status.contains(CpuStatus::OVERFLOW);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            113 => {
                {
                    let address = nes_izy(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            115 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            116 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            117 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            118 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Ror,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            119 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_rra_zero_page(&mut cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            120 => {
                nes_set_flag(&mut cpu.status, CpuStatus::INTERRUPT_DISABLE, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            121 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            122 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            123 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            124 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            125 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            126 => {
                {
                    let address = nes_abx2(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Ror);
                }
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            127 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            128 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            129 => {
                {
                    let address = nes_izx(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            130 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            131 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    {
                        {
                            let value = nes_sax_value(cpu);
                            nes_write_cpu(cpu, bus, arg0, value)
                        }
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            132 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let value = nes_store_value(cpu, CpuRegister::Y);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            133 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_store_zero_page(cpu.a, &mut ram_bus, address);
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            134 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let value = nes_store_value(cpu, CpuRegister::X);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            135 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let value = nes_sax_value(cpu);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                };
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            136 => {
                nes_increment_register(&mut cpu.y, &mut cpu.status, IncrementOperation::Decrement);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            137 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            138 => {
                nes_transfer_register(&mut cpu.a, &mut cpu.status, cpu.x, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            139 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_xaa_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            140 => {
                {
                    let address = nes_abs(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Y);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            141 => {
                {
                    let address = nes_abs(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            142 => {
                {
                    let address = nes_abs(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::X);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            143 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    {
                        {
                            let value = nes_sax_value(cpu);
                            nes_write_cpu(cpu, bus, arg0, value)
                        }
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            144 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = !cpu.status.contains(CpuStatus::CARRY);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            145 => {
                {
                    let address = nes_izy2(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            147 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    nes_ahx(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            148 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let value = nes_store_value(cpu, CpuRegister::Y);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            149 => {
                {
                    let address = nes_zpx(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            150 => {
                {
                    let address = nes_zpy(cpu, bus) as u8;
                    let value = nes_store_value(cpu, CpuRegister::X);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            151 => {
                {
                    let address = nes_zpy(cpu, bus) as u8;
                    let value = nes_sax_value(cpu);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            152 => {
                nes_transfer_register(&mut cpu.a, &mut cpu.status, cpu.y, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            153 => {
                {
                    let address = nes_aby2(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            154 => {
                nes_transfer_register(&mut cpu.sp, &mut cpu.status, cpu.x, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            155 => {
                let address = nes_aby2(cpu, bus);
                nesas(cpu, bus, address);
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            156 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_shy(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            157 => {
                {
                    let address = nes_abx2(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            158 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_shx(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            159 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    nes_ahx(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            160 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            161 => {
                {
                    let address = nes_izx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            162 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            163 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            164 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            165 => {
                let address = nes_zp(cpu, bus) as u8;
                let accumulator = &mut cpu.a;
                let status = &mut cpu.status;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                let operand = ram_bus.read(u16::from(address));
                nes_load_value_parts(accumulator, status, operand);
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            166 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            167 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_lax_cpu(cpu, operand)
                };
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            168 => {
                nes_transfer_register(&mut cpu.y, &mut cpu.status, cpu.a, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            169 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            170 => {
                nes_transfer_register(&mut cpu.x, &mut cpu.status, cpu.a, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            171 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            172 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            173 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            174 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            175 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            176 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = cpu.status.contains(CpuStatus::CARRY);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            177 => {
                {
                    let address = nes_izy(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            179 => {
                {
                    let arg0 = nes_izy(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            180 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            181 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            182 => {
                {
                    let address = nes_zpy(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            183 => {
                {
                    let address = nes_zpy(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_lax_cpu(cpu, operand)
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            184 => {
                nes_set_flag(&mut cpu.status, CpuStatus::OVERFLOW, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            185 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            186 => {
                nes_transfer_register(&mut cpu.x, &mut cpu.status, cpu.sp, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            187 => {
                {
                    let arg0 = nes_aby(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_las_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            188 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            189 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            190 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            191 => {
                {
                    let arg0 = nes_aby(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            192 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            193 => {
                {
                    let address = nes_izx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            194 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            195 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            196 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            197 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            198 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        IncrementOperation::Decrement,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            199 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_dcp_zero_page(cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            200 => {
                nes_increment_register(&mut cpu.y, &mut cpu.status, IncrementOperation::Increment);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            201 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            202 => {
                nes_increment_register(&mut cpu.x, &mut cpu.status, IncrementOperation::Decrement);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            203 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_axs_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            204 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            205 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            206 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_increment_memory(cpu, bus, address, IncrementOperation::Decrement);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            207 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            208 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = !cpu.status.contains(CpuStatus::ZERO);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            209 => {
                {
                    let address = nes_izy(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            211 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            212 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            213 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            214 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        IncrementOperation::Decrement,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            215 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_dcp_zero_page(cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            216 => {
                nes_set_flag(&mut cpu.status, CpuStatus::DECIMAL, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            217 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            218 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            219 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            220 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            221 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            222 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = IncrementOperation::Decrement;
                    nes_increment_memory(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            223 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            224 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            225 => {
                {
                    let address = nes_izx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            226 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            227 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            228 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            229 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_arithmetic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    ArithmeticOperation::Sbc,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            230 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        IncrementOperation::Increment,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            231 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_isc_zero_page(&mut cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            232 => {
                nes_increment_register(&mut cpu.x, &mut cpu.status, IncrementOperation::Increment);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            233 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Sbc);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            234 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            235 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Sbc);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            236 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            237 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Sbc);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            238 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_increment_memory(cpu, bus, address, IncrementOperation::Increment);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            239 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            240 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = cpu.status.contains(CpuStatus::ZERO);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            241 => {
                {
                    let address = nes_izy(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            243 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            244 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            245 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            246 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        IncrementOperation::Increment,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            247 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_isc_zero_page(&mut cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            248 => {
                nes_set_flag(&mut cpu.status, CpuStatus::DECIMAL, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            249 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            250 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            251 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            252 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            253 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            254 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = IncrementOperation::Increment;
                    nes_increment_memory(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            255 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            2 | 18 | 34 | 50 | 66 | 82 | 98 | 114 | 146 | 178 | 210 | 242 => {}
        }
        if cpu.opcode == 0x40 {
            prev_i = cpu.status.contains(CpuStatus::INTERRUPT_DISABLE);
        }
        {
            let arg0 = cpu.cycles.wrapping_sub(cpu_cycles_before);
            nes_mapper_cpu_tick(bus, arg0)
        };
        if bus.irq.nmi != 0 {
            nes_nmi(cpu, bus);
            bus.irq.nmi = 0_u8;
        }
        if bus.irq.nmi_delay != 0 && {
            bus.irq.nmi_delay = bus.irq.nmi_delay.wrapping_sub(1);
            bus.irq.nmi_delay == 0
        } {
            bus.irq.nmi = 1_u8;
        }
        if !prev_i && (bus.irq.pending != 0 || nes_apu_irq_pending(&*bus.apu) as i32 != 0) {
            nes_push_irq_state(cpu, &mut *bus.ram);
            cpu.pc = nes_readw_cpu(cpu, bus, NES_VERCTOR_IRQBRK as u16);
            cpu.cycles = cpu.cycles.wrapping_add(7);
            nes_mapper_cpu_tick(bus, 7_u16);
        }
    }
    cpu.cycles = cpu.cycles.wrapping_sub(ticks);
}
