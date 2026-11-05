/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Mapped SM83 bus: 8-, 16- and 32-bit reads and writes over the memory map.

use crate::core::*;

/// Four bytes through the normal bus, least significant first.

/// Four WRAM bytes at `off`, or the bus when the read crosses the WRAM/echo end.

/// Four bytes through the normal bus, least significant first.

impl<H: Host> Gb<H> {
    /// ROM wiring shared by byte, word and DMA reads.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn rom_address(&self, addr: u16) -> u32 {
        let bank = self.cart.rom_bank(addr);
        (u32::from(bank) << 14) | u32::from(addr & 0x3fff)
    }

    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn read_high_io_byte(&mut self, addr: i32) -> u8 {
        if addr == 0xffff {
            self.read(0)
        } else {
            self.io.reg((addr + 1 - i32::from(IO_ADDR)) as u8)
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn read32_bus(&mut self, addr: u16) -> u32 {
        let mut bytes = [0u8; 4];
        for (k, byte) in bytes.iter_mut().enumerate() {
            *byte = self.read(addr.wrapping_add(k as u16));
        }
        u32::from_le_bytes(bytes)
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn read_wram32(&mut self, addr: u16, off: usize) -> u32 {
        if (i32::from(addr) + 3) < 0xe000 {
            let w = &self.wram;
            u32::from_le_bytes([w[off], w[off + 1], w[off + 2], w[off + 3]])
        } else {
            self.read32_bus(addr)
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn write32_bus(&mut self, addr: u32, val: u32) {
        for (k, byte) in val.to_le_bytes().into_iter().enumerate() {
            self.write(addr + k as u32, byte);
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub fn read16(&mut self, addr: u16) -> u16 {
        #[cfg(test)]
        if let Some(value) = crate::sm83_test_bus::read16(addr) {
            return value;
        }
        if addr < 0x8000 && addr & 0x3fff == 0x3fff {
            let lo = self.read(addr);
            let hi = self.read(addr.wrapping_add(1));
            return u16::from_le_bytes([lo, hi]);
        }
        's_195: {
            match addr >> 12 {
                0 => {
                    if self.io.boot == 0 && addr < 0x100 {
                        return u16::from(self.host.bootrom_read(u32::from(addr)))
                            | u16::from(self.host.bootrom_read(u32::from(addr) + 1)) << 8;
                    } else if self.cgb.cgb_mode
                        && self.io.boot == 0
                        && addr >= 0x200
                        && addr < 0x900
                    {
                        return u16::from(self.host.bootrom_read(u32::from(addr)))
                            | u16::from(self.host.bootrom_read(u32::from(addr) + 1)) << 8;
                    }
                }
                1 | 2 | 3 => {}
                4 | 5 | 6 | 7 => {
                    let address = self.rom_address(addr);
                    return self.host.rom_read16(address);
                }
                8 | 9 => {
                    let off = (i32::from(addr) - i32::from(self.cgb.vram_bank_offset)) as usize;
                    if (i32::from(addr) + 1) < 0xa000 {
                        return u16::from_le_bytes([self.vram[off], self.vram[off + 1]]);
                    }
                    return u16::from(self.vram[off]);
                }
                10 | 11 => {
                    if self.cart.rtc_selected().is_some() {
                        // Every address in the window maps the same RTC register.
                        return u16::from_le_bytes([
                            self.read(addr),
                            self.read(addr.wrapping_add(1)),
                        ]);
                    } else if let Some(offset) = self.cart.ram_read_offset(addr) {
                        // The 16-bit read truncates the offset.
                        let offset = offset as u16;
                        return u16::from(self.host.cart_ram_read(u32::from(offset)))
                            | u16::from(self.host.cart_ram_read(u32::from(offset) + 1)) << 8;
                    }
                    return 0xffff;
                }
                12 | 13 => {
                    let off = if self.cgb.cgb_mode && i32::from(addr) >= WRAM_1_ADDR {
                        (i32::from(addr) - i32::from(self.cgb.wram_bank_offset)) as usize
                    } else {
                        (i32::from(addr) - WRAM_0_ADDR) as usize
                    };
                    let lo = self.wram[off];
                    let hi = if i32::from(addr) + 1 < ECHO_ADDR {
                        self.wram[off + 1]
                    } else {
                        self.read(addr.wrapping_add(1))
                    };
                    return u16::from_le_bytes([lo, hi]);
                }
                14 => {
                    let off = (i32::from(addr) - ECHO_ADDR) as usize;
                    let lo = self.wram[off];
                    let hi = if i32::from(addr) + 1 < OAM_ADDR {
                        self.wram[off + 1]
                    } else {
                        self.read(addr.wrapping_add(1))
                    };
                    return u16::from_le_bytes([lo, hi]);
                }
                15 => {
                    if addr < 0xfea0 {
                        let off = (i32::from(addr) - OAM_ADDR) as usize;
                        let lo = self.oam[off];
                        let hi = if off + 1 < self.oam.len() {
                            self.oam[off + 1]
                        } else {
                            self.read(addr.wrapping_add(1))
                        };
                        return u16::from_le_bytes([lo, hi]);
                    } else if addr >= IO_ADDR {
                        if addr >= 0xff10 && addr <= 0xff3f {
                            let lo: u8 = self.audio_read(addr);
                            let hi: u8 = self.audio_read(addr.wrapping_add(1));
                            return u16::from(hi) << 8 | u16::from(lo);
                        }
                        return u16::from(self.io.reg(addr as u8))
                            | u16::from(self.read_high_io_byte(i32::from(addr))) << 8;
                    } else {
                        return 0xffff;
                    }
                }
                _ => {
                    break 's_195;
                }
            }
            let address = self.rom_address(addr);
            return self.host.rom_read16(address);
        }
        self.host.error(GbError::InvalidRead, addr);
        unreachable!();
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub fn read32(&mut self, addr: u16) -> u32 {
        #[cfg(test)]
        if let Some(value) = crate::sm83_test_bus::read32(addr) {
            return value;
        }
        if addr < 0x8000 && addr & 0x3fff > 0x3ffc {
            return self.read32_bus(addr);
        }
        's_246: {
            match addr >> 12 {
                0 => {
                    if self.io.boot == 0 && addr < 0x100 {
                        return u32::from(self.host.bootrom_read(u32::from(addr)))
                            | u32::from(self.host.bootrom_read(u32::from(addr) + 1)) << 8
                            | u32::from(self.host.bootrom_read(u32::from(addr) + 2)) << 16
                            | u32::from(self.host.bootrom_read(u32::from(addr) + 3)) << 24;
                    } else if self.cgb.cgb_mode
                        && self.io.boot == 0
                        && addr >= 0x200
                        && addr < 0x900
                    {
                        return u32::from(self.host.bootrom_read(u32::from(addr)))
                            | u32::from(self.host.bootrom_read(u32::from(addr) + 1)) << 8
                            | u32::from(self.host.bootrom_read(u32::from(addr) + 2)) << 16
                            | u32::from(self.host.bootrom_read(u32::from(addr) + 3)) << 24;
                    }
                }
                1 | 2 | 3 => {}
                4 | 5 | 6 | 7 => {
                    let address = self.rom_address(addr);
                    return self.host.rom_read32(address);
                }
                8 | 9 => {
                    let off = (i32::from(addr) - i32::from(self.cgb.vram_bank_offset)) as usize;
                    return u32::from_le_bytes([
                        self.vram[off],
                        self.vram[off + 1],
                        self.vram[off + 2],
                        self.vram[off + 3],
                    ]);
                }
                10 | 11 => {
                    if self.cart.rtc_selected().is_some() {
                        // An RTC register is one byte; each lane of a wider read is a bus read of
                        // the same mapped register.
                        return self.read32_bus(addr);
                    }
                    return 0xffffffff;
                }
                12 | 13 => {
                    if self.cgb.cgb_mode && i32::from(addr) >= WRAM_1_ADDR {
                        let off = (i32::from(addr) - i32::from(self.cgb.wram_bank_offset)) as usize;
                        return self.read_wram32(addr, off);
                    }
                    let off = (i32::from(addr) - WRAM_0_ADDR) as usize;
                    return self.read_wram32(addr, off);
                }
                14 => {
                    let off = (i32::from(addr) - ECHO_ADDR) as usize;
                    return self.read_wram32(addr, off);
                }
                15 => {
                    if addr < 0xfea0 {
                        let off = (i32::from(addr) - OAM_ADDR) as usize;
                        if (i32::from(addr) + 3) < 0xfea0 {
                            return u32::from_le_bytes([
                                self.oam[off],
                                self.oam[off + 1],
                                self.oam[off + 2],
                                self.oam[off + 3],
                            ]);
                        }
                        return self.read32_bus(addr);
                    } else if addr >= IO_ADDR {
                        if addr >= 0xff10 && addr <= 0xff3f {
                            let mut v: u32 = 0;
                            let mut i: i32 = 0;
                            while i < 4 {
                                v |=
                                    (self.audio_read((i32::from(addr) + i) as u16) as u32) << 8 * i;
                                i += 1;
                            }
                            return v;
                        }
                        let off = addr as u8;
                        if (i32::from(addr) + 3) <= 0xffff {
                            return u32::from_le_bytes([
                                self.io.reg(off),
                                self.io.reg(off + 1),
                                self.io.reg(off + 2),
                                self.io.reg(off + 3),
                            ]);
                        }
                        return self.read32_bus(addr);
                    }
                    return 0xffffffff;
                }
                _ => {
                    break 's_246;
                }
            }
            let address = self.rom_address(addr);
            return self.host.rom_read32(address);
        }
        self.host.error(GbError::InvalidRead, addr);
        unreachable!();
    }
    /// `read(pc)` for opcode and operand fetches inside an instruction, with
    /// the ROM case inlined. A positive quiet budget means OAM DMA is idle, so
    /// the bus tick is just the cycle count (see `tick_cpu_bus`); inside an
    /// instruction `cpu_bus_timing` is always set, so the count always moves.
    #[inline(always)]
    pub(crate) fn fetch_pc(&mut self) -> u8 {
        let pc = self.cpu_reg.pc;
        #[cfg(test)]
        if crate::sm83_test_bus::active() {
            return self.read(pc);
        }
        if self.counter.quiet_cycles != 0 && pc < 0x8000 && (pc >= 0x4000 || self.io.boot != 0) {
            debug_assert!(self.counter.cpu_bus_timing != 0);
            self.counter.cpu_bus_cycles += 4;
            let address = self.rom_address(pc);
            return self.host.rom_read(address);
        }
        self.read(pc)
    }
    /// ROM, WRAM and HRAM reads, most CPU accesses, skip the full decode.
    /// The code byte at `addr` without bus timing, for recognising loops:
    /// cartridge ROM (boot ROM unmapped), WRAM or HRAM; `None` elsewhere.
    #[inline(always)]
    pub(crate) fn peek_code(&mut self, addr: u16) -> Option<u8> {
        match addr >> 12 {
            0..=7 if addr >= 0x4000 || self.io.boot != 0 => {
                let address = self.rom_address(addr);
                Some(self.host.rom_read(address))
            }
            12 | 13 => {
                let offset = if self.cgb.cgb_mode && i32::from(addr) >= WRAM_1_ADDR {
                    i32::from(self.cgb.wram_bank_offset)
                } else {
                    WRAM_0_ADDR
                };
                self.wram.get((i32::from(addr) - offset) as usize).copied()
            }
            _ if addr >= HRAM_ADDR as u16 && addr < INTR_EN_ADDR as u16 => {
                Some(self.io.hram[usize::from(addr - HRAM_ADDR as u16)])
            }
            _ => None,
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub fn read(&mut self, addr: u16) -> u8 {
        #[cfg(test)]
        if let Some(value) = crate::sm83_test_bus::read8(addr) {
            return value;
        }
        // DMA is idle while the quiet budget is positive (see `tick_cpu_bus`).
        let dma_blocks = |gb: &Self| {
            gb.counter.quiet_cycles == 0
                && gb.counter.oam_dma_active
                && gb.counter.oam_dma_bus_read == 0
        };
        match addr >> 12 {
            0..=7 if addr >= 0x4000 || self.io.boot != 0 => {
                self.tick_cpu_bus(4);
                if dma_blocks(self) {
                    return 0xff;
                }
                let address = self.rom_address(addr);
                self.host.rom_read(address)
            }
            12 | 13 => {
                self.tick_cpu_bus(4);
                if dma_blocks(self) {
                    return 0xff;
                }
                let offset = if self.cgb.cgb_mode && i32::from(addr) >= WRAM_1_ADDR {
                    i32::from(self.cgb.wram_bank_offset)
                } else {
                    WRAM_0_ADDR
                };
                self.wram[(i32::from(addr) - offset) as usize]
            }
            // OAM DMA leaves HRAM accessible.
            _ if addr >= HRAM_ADDR as u16 && addr < INTR_EN_ADDR as u16 => {
                self.tick_cpu_bus(4);
                self.io.hram[usize::from(addr - HRAM_ADDR as u16)]
            }
            _ => self.read_mapped(addr),
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn read_mapped(&mut self, addr: u16) -> u8 {
        self.flush_quiet();
        self.tick_cpu_bus(4);
        if addr >= 0xff04 && addr <= 0xff07 {
            // Match the TIMA write strobe in the third T-cycle. Sampling
            // at the end of this M-cycle creates a 13-T-cycle write/read interval
            // for consecutive LDH instructions, breaking Blargg's timer sync loop.
            // The bus still consumes four cycles; instruction completion clocks
            // the timer's remaining cycle after the sampled value has been read.
            self.catch_up_cpu_timer(self.counter.cpu_bus_cycles.saturating_sub(1));
        }
        if self.counter.oam_dma_active
            && self.counter.oam_dma_bus_read == 0
            && !(addr >= 0xff80 && addr < 0xffff)
            && addr != 0xff46
        {
            return 0xff;
        }
        let current_block_53: u64;
        match addr >> 12 {
            0 => {
                if self.io.boot == 0 && addr < 0x100 {
                    return self.host.bootrom_read(u32::from(addr));
                } else if self.cgb.cgb_mode && self.io.boot == 0 && addr < 0x900 && addr >= 0x200 {
                    return self.host.bootrom_read(u32::from(addr));
                }
                current_block_53 = 10748402505934506251;
            }
            1 | 2 | 3 => {
                current_block_53 = 10748402505934506251;
            }
            4 | 5 | 6 | 7 => {
                let address = self.rom_address(addr);
                return self.host.rom_read(address);
            }
            8 | 9 => {
                return self.vram
                    [(i32::from(addr) - i32::from(self.cgb.vram_bank_offset)) as usize];
            }
            10 | 11 => {
                if let Some(reg) = self.cart.rtc_selected() {
                    // Banks 0x0D-0x0F select nothing and read open bus.
                    return self.cart.rtc_read(reg);
                } else if let Some(offset) = self.cart.ram_read_offset(addr) {
                    return self.host.cart_ram_read(offset);
                }
                return 0xff;
            }
            12 | 13 => {
                if self.cgb.cgb_mode && i32::from(addr) >= WRAM_1_ADDR {
                    return self.wram
                        [(i32::from(addr) - i32::from(self.cgb.wram_bank_offset)) as usize];
                }
                return self.wram[(i32::from(addr) - WRAM_0_ADDR) as usize];
            }
            14 => return self.wram[(i32::from(addr) - ECHO_ADDR) as usize],
            15 => {
                if i32::from(addr) < OAM_ADDR {
                    return self.wram[(i32::from(addr)
                        - 0x2000
                        - i32::from(self.cgb.wram_bank_offset))
                        as usize];
                }
                if i32::from(addr) < UNUSED_ADDR {
                    return self.oam[(i32::from(addr) - OAM_ADDR) as usize];
                }
                if i32::from(addr) < i32::from(IO_ADDR) {
                    return 0xff;
                }
                if addr >= 0xff10 && addr <= 0xff3f {
                    return self.audio_read(addr);
                }
                match i32::from(addr) & 0xff {
                    77 => {
                        return if self.cgb.cgb_mode {
                            0x7e | (self.cgb.double_speed << 7)
                                | u8::from(self.cgb.double_speed_prep)
                        } else {
                            0xff
                        };
                    }
                    79 => {
                        return self.cgb.vram_bank | 0xfe;
                    }
                    81..=84 => return 0xff,
                    85 => {
                        return u8::from(self.cgb.dma_active) << 7
                            | self.cgb.dma_size.wrapping_sub(1);
                    }
                    86 => return self.io.rp,
                    104 => {
                        return (self.cgb.bg_palette_id & 0x3f)
                            + (u8::from(self.cgb.bg_palette_inc) << 7);
                    }
                    105 => {
                        return self.cgb.bg_palette[usize::from(self.cgb.bg_palette_id & 0x3f)];
                    }
                    106 => {
                        return (self.cgb.oam_palette_id & 0x3f)
                            + (u8::from(self.cgb.oam_palette_inc) << 7);
                    }
                    107 => {
                        return self.cgb.oam_palette[usize::from(self.cgb.oam_palette_id & 0x3f)];
                    }
                    112 => return self.cgb.wram_bank,
                    _ => {
                        if addr >= IO_ADDR {
                            return self.io.reg(addr as u8);
                        }
                    }
                }
                current_block_53 = 15004371738079956865;
            }
            _ => {
                current_block_53 = 15004371738079956865;
            }
        }
        match current_block_53 {
            15004371738079956865 => {}
            _ => {
                let address = self.rom_address(addr);
                return self.host.rom_read(address);
            }
        }
        self.host.error(GbError::InvalidRead, addr);
        unreachable!();
    }
    /// VRAM, WRAM and HRAM writes skip the full decode.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub fn write(&mut self, addr: u32, val: u8) {
        #[cfg(test)]
        if crate::sm83_test_bus::write8(addr as u16, val) {
            return;
        }
        match addr >> 12 {
            8 | 9 | 12 | 13 => {
                self.tick_cpu_bus(4);
                if self.counter.quiet_cycles == 0 && self.counter.oam_dma_active {
                    return;
                }
                let offset = match addr >> 12 {
                    8 | 9 => u32::from(self.cgb.vram_bank_offset),
                    12 => WRAM_0_ADDR as u32,
                    _ => u32::from(self.cgb.wram_bank_offset),
                };
                if addr < 0xa000 {
                    self.vram[addr.wrapping_sub(offset) as usize] = val;
                } else {
                    self.wram[addr.wrapping_sub(offset) as usize] = val;
                }
            }
            // OAM DMA leaves HRAM accessible.
            _ if (HRAM_ADDR as u32..INTR_EN_ADDR as u32).contains(&addr) => {
                self.tick_cpu_bus(4);
                self.io.hram[addr.wrapping_sub(HRAM_ADDR as u32) as usize] = val;
            }
            _ => self.write_mapped(addr, val),
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn write_mapped(&mut self, addr: u32, val: u8) {
        // Scroll, window, palette and bank registers neither read the
        // deferred counters nor move an event, so the budget stands (raster
        // effects write them every line).
        if !matches!(addr, 0xff42 | 0xff43 | 0xff47..=0xff4b | 0xff4f | 0xff68..=0xff6b | 0xff70) {
            self.flush_quiet();
            if (0xff00..0xff80).contains(&addr) {
                self.counter.quiet_cycles = 0;
            }
        }
        let timer_register_write = (0xff04..=0xff07).contains(&(addr as u16));
        let tac_write = addr == 0xff07;
        let timer_write_after = if tac_write { 2 } else { 1 };
        self.tick_cpu_bus(if tac_write {
            2
        } else if timer_register_write {
            3
        } else {
            4
        });
        if timer_register_write {
            self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
        }
        if self.counter.oam_dma_active && !(addr >= 0xff80 && addr < 0xffff) && addr != 0xff46 {
            if timer_register_write {
                self.tick_cpu_bus(timer_write_after);
                self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
            }
            return;
        }
        match addr >> 12 {
            0..=7 => {
                self.cart.write(addr as u16, val);
                return;
            }
            8 | 9 => {
                self.vram[addr.wrapping_sub(u32::from(self.cgb.vram_bank_offset)) as usize] = val;
                return;
            }
            10 | 11 => {
                if let Some(reg) = self.cart.rtc_selected() {
                    self.counter.quiet_cycles = 0;
                    // Banks 0x0D-0x0F select nothing; the write is lost.
                    self.cart.rtc_write(reg, val);
                } else if let Some((offset, stored)) = self.cart.ram_write_target(addr, val) {
                    self.host.cart_ram_write(offset, stored);
                }
                return;
            }
            12 => {
                self.wram[addr.wrapping_sub(WRAM_0_ADDR as u32) as usize] = val;
                return;
            }
            13 => {
                self.wram[addr.wrapping_sub(u32::from(self.cgb.wram_bank_offset)) as usize] = val;
                return;
            }
            14 => {
                self.wram[addr.wrapping_sub(ECHO_ADDR as u32) as usize] = val;
                return;
            }
            15 => {
                if addr < OAM_ADDR as u32 {
                    self.wram[addr
                        .wrapping_sub(0x2000)
                        .wrapping_sub(u32::from(self.cgb.wram_bank_offset))
                        as usize] = val;
                    return;
                }
                if addr < UNUSED_ADDR as u32 {
                    self.oam[addr.wrapping_sub(OAM_ADDR as u32) as usize] = val;
                    return;
                }
                if addr < u32::from(IO_ADDR) {
                    return;
                }
                if HRAM_ADDR as u32 <= addr && addr < INTR_EN_ADDR as u32 {
                    self.io.hram[addr.wrapping_sub(HRAM_ADDR as u32) as usize] = val;
                    return;
                }
                if addr >= 0xff10 && addr <= 0xff3f {
                    self.audio_write(addr as u16, val);
                    return;
                }
                match addr & 0xff {
                    0 => {
                        self.io.joyp = val;
                        if self.io.joyp & 0x10 == 0 {
                            self.io.joyp = self.io.joyp | (self.direct.joypad >> 4);
                        } else {
                            self.io.joyp = self.io.joyp | (self.direct.joypad & 0xf);
                        }
                        return;
                    }
                    1 => {
                        self.io.serial.sb = val;
                        return;
                    }
                    2 => {
                        self.io.serial.sc = val;
                        return;
                    }
                    4 => {
                        let tac = self.io.timer.tac;
                        if self.timer_signal(tac) {
                            self.increment_tima();
                        }
                        if self.io.timer.div & (0x10 << self.cgb.double_speed) != 0 {
                            crate::apu::clock_frame_sequencer(&mut self.apu);
                        }
                        self.io.timer.div = 0;
                        self.counter.div_count = 0;
                        self.counter.tima_count = 0;
                        self.tick_cpu_bus(timer_write_after);
                        self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
                        return;
                    }
                    5 => {
                        if self.counter.tima_reload_delay == 1
                            || self.counter.cpu_bus_timing != 0
                                && self.counter.tima_reload_cycle != 0
                        {
                            self.tick_cpu_bus(timer_write_after);
                            self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
                            return;
                        }
                        self.counter.tima_reload_delay = 0;
                        self.io.timer.tima = val;
                        self.tick_cpu_bus(timer_write_after);
                        self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
                        return;
                    }
                    6 => {
                        self.io.timer.tma = val;
                        if self.counter.tima_reload_delay == 1
                            || self.counter.cpu_bus_timing != 0
                                && self.counter.tima_reload_cycle != 0
                        {
                            self.io.timer.tima = val;
                        }
                        self.tick_cpu_bus(timer_write_after);
                        self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
                        return;
                    }
                    7 => {
                        let old_tac = self.io.timer.tac;
                        if self.timer_signal(old_tac) && !self.timer_signal(val) {
                            self.increment_tima();
                        }
                        self.io.timer.tac = val;
                        self.tick_cpu_bus(1);
                        self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
                        return;
                    }
                    15 => {
                        self.io.interrupt.flag = val | 0xe0;
                        return;
                    }
                    64 => {
                        let lcd_enabled: u8;
                        lcd_enabled = self.io.lcd.lcdc & LCDC_ENABLE;
                        self.io.lcd.lcdc = val;
                        if lcd_enabled == 0 && val & LCDC_ENABLE != 0 {
                            self.flags.lcd_blank = true;
                        } else if lcd_enabled != 0 && val & LCDC_ENABLE == 0 {
                            self.io.lcd.stat = self.io.lcd.stat & !STAT_MODE | IO_STAT_MODE_HBLANK;
                            self.io.lcd.ly = 0;
                            self.counter.lcd_off_count = self
                                .counter
                                .lcd_off_count
                                .wrapping_add(self.counter.lcd_count);
                            self.counter.lcd_count = 0;
                        }
                        return;
                    }
                    65 => {
                        self.io.lcd.stat =
                            val & STAT_USER_BITS | self.io.lcd.stat & STAT_MODE | 0x80;
                        return;
                    }
                    66 => {
                        self.io.lcd.scy = val;
                        return;
                    }
                    67 => {
                        self.io.lcd.scx = val;
                        return;
                    }
                    69 => {
                        self.io.lcd.lyc = val;
                        return;
                    }
                    70 => {
                        let mut dma_addr = u16::from(val) << 8;
                        if !self.cgb.cgb_mode && val >= 0xe0 {
                            dma_addr &= 0xdfff;
                        }
                        self.io.lcd.dma = val;
                        self.counter.oam_dma_pending_source = (dma_addr >> 8) as u8;
                        if self.counter.oam_dma_active {
                            self.counter.oam_dma_restart_delay = 8;
                        } else {
                            self.counter.oam_dma_delay = 8;
                        }
                        return;
                    }
                    71 => {
                        self.io.lcd.bgp = val;
                        self.display.bg_palette[0] = self.io.lcd.bgp & 0x3;
                        self.display.bg_palette[1] = self.io.lcd.bgp >> 2 & 0x3;
                        self.display.bg_palette[2] = self.io.lcd.bgp >> 4 & 0x3;
                        self.display.bg_palette[3] = self.io.lcd.bgp >> 6 & 0x3;
                        return;
                    }
                    72 => {
                        self.io.lcd.obp0 = val;
                        self.display.sp_palette[0] = self.io.lcd.obp0 & 0x3;
                        self.display.sp_palette[1] = self.io.lcd.obp0 >> 2 & 0x3;
                        self.display.sp_palette[2] = self.io.lcd.obp0 >> 4 & 0x3;
                        self.display.sp_palette[3] = self.io.lcd.obp0 >> 6 & 0x3;
                        return;
                    }
                    73 => {
                        self.io.lcd.obp1 = val;
                        self.display.sp_palette[4] = self.io.lcd.obp1 & 0x3;
                        self.display.sp_palette[5] = self.io.lcd.obp1 >> 2 & 0x3;
                        self.display.sp_palette[6] = self.io.lcd.obp1 >> 4 & 0x3;
                        self.display.sp_palette[7] = self.io.lcd.obp1 >> 6 & 0x3;
                        return;
                    }
                    74 => {
                        self.io.lcd.wy = val;
                        return;
                    }
                    75 => {
                        self.io.lcd.wx = val;
                        return;
                    }
                    77 => {
                        self.cgb.double_speed_prep = val & 1 != 0;
                        return;
                    }
                    79 => {
                        self.cgb.vram_bank = val & 0x1;
                        if self.cgb.cgb_mode {
                            self.cgb.vram_bank_offset =
                                (VRAM_ADDR - (i32::from(self.cgb.vram_bank) << 13)) as u16;
                        }
                        return;
                    }
                    80 => {
                        self.io.boot = 0x1;
                        return;
                    }
                    81 => {
                        self.cgb.dma_source =
                            (self.cgb.dma_source & 0x00f0) | (u16::from(val) << 8);
                        return;
                    }
                    82 => {
                        self.cgb.dma_source =
                            (self.cgb.dma_source & 0xff00) | u16::from(val & 0xf0);
                        return;
                    }
                    83 => {
                        // Preserve upper bits internally: physical VRAM wraps at
                        // 0x2000, but the transfer counter stops at 0x10000.
                        self.cgb.dma_dest = (self.cgb.dma_dest & 0x00f0) | (u16::from(val) << 8);
                        return;
                    }
                    84 => {
                        self.cgb.dma_dest = (self.cgb.dma_dest & 0xff00) | u16::from(val & 0xf0);
                        return;
                    }
                    85 => {
                        if !self.cgb.cgb_mode {
                            return;
                        }
                        let was_active = !self.cgb.dma_active;
                        self.cgb.dma_size = (val & 0x7f) + 1;
                        self.cgb.dma_mode = val & 0x80 != 0;
                        if was_active {
                            // FF55 writes replace length; clearing bit 7 cancels.
                            self.cgb.dma_active = !self.cgb.dma_mode;
                        } else if !self.cgb.dma_mode {
                            while self.cgb.dma_size != 0 {
                                self.copy_cgb_dma_block();
                            }
                        } else {
                            self.cgb.dma_active = false;
                            if self.io.lcd.lcdc & LCDC_ENABLE == 0
                                || self.io.lcd.stat & STAT_MODE == IO_STAT_MODE_HBLANK
                            {
                                self.copy_cgb_dma_block();
                            }
                        }
                        return;
                    }
                    86 => {
                        self.io.rp = val;
                        return;
                    }
                    104 => {
                        self.cgb.bg_palette_id = val & 0x3f;
                        self.cgb.bg_palette_inc = val & 0x80 != 0;
                        return;
                    }
                    105 => {
                        self.cgb.bg_palette[usize::from(self.cgb.bg_palette_id & 0x3f)] = val;
                        self.cgb.fix_palette[usize::from((self.cgb.bg_palette_id & 0x3e) >> 1)] =
                            bgr555_to_rgb565_accurate(
                                u16::from(
                                    self.cgb.bg_palette
                                        [usize::from((self.cgb.bg_palette_id & 0x3e) + 1)],
                                ) << 8
                                    | u16::from(
                                        self.cgb.bg_palette
                                            [usize::from(self.cgb.bg_palette_id & 0x3e)],
                                    ),
                            );
                        if self.cgb.bg_palette_inc {
                            self.cgb.bg_palette_id = self.cgb.bg_palette_id.wrapping_add(1);
                            self.cgb.bg_palette_id = self.cgb.bg_palette_id & 0x3f;
                        }
                        return;
                    }
                    106 => {
                        self.cgb.oam_palette_id = val & 0x3f;
                        self.cgb.oam_palette_inc = val & 0x80 != 0;
                        return;
                    }
                    107 => {
                        self.cgb.oam_palette[usize::from(self.cgb.oam_palette_id & 0x3f)] = val;
                        self.cgb.fix_palette
                            [0x20 + usize::from((self.cgb.oam_palette_id & 0x3e) >> 1)] =
                            bgr555_to_rgb565_accurate(
                                u16::from(
                                    self.cgb.oam_palette
                                        [usize::from((self.cgb.oam_palette_id & 0x3e) + 1)],
                                ) << 8
                                    | u16::from(
                                        self.cgb.oam_palette
                                            [usize::from(self.cgb.oam_palette_id & 0x3e)],
                                    ),
                            );
                        if self.cgb.oam_palette_inc {
                            self.cgb.oam_palette_id = self.cgb.oam_palette_id.wrapping_add(1);
                            self.cgb.oam_palette_id = self.cgb.oam_palette_id & 0x3f;
                        }
                        return;
                    }
                    112 => {
                        self.cgb.wram_bank = val;
                        self.cgb.wram_bank_offset = (WRAM_1_ADDR - ((1) << 12)) as u16;
                        if self.cgb.cgb_mode && self.cgb.wram_bank & 7 > 0 {
                            self.cgb.wram_bank_offset =
                                (WRAM_1_ADDR - ((i32::from(self.cgb.wram_bank) & 7) << 12)) as u16;
                        }
                        return;
                    }
                    255 => {
                        self.io.interrupt.enable = val;
                        return;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub fn write16(&mut self, addr: u32, val: u16) {
        #[cfg(test)]
        if crate::sm83_test_bus::write16(addr as u16, val) {
            return;
        }
        match addr >> 12 {
            8 | 9 => {
                let off = addr.wrapping_sub(u32::from(self.cgb.vram_bank_offset)) as usize;
                let [lo, hi] = val.to_le_bytes();
                self.vram[off] = lo;
                if addr + 1 < 0xa000 {
                    self.vram[off + 1] = hi;
                } else {
                    self.write(addr + 1, hi);
                }
                return;
            }
            10 | 11 => {
                if self.cart.rtc_selected().is_some() {
                    self.write(addr, val as u8);
                    self.write(addr.wrapping_add(1), (val >> 8) as u8);
                } else if self.cart.has_ram && self.cart.ram_enabled {
                    self.host
                        .cart_ram_write(self.cart.ram_banked_offset(addr), val as u8);
                    self.host.cart_ram_write(
                        self.cart.ram_banked_offset(addr).wrapping_add(1),
                        (val >> 8) as u8,
                    );
                }
                return;
            }
            12 | 13 => {
                let off = addr.wrapping_sub(u32::from(self.cgb.wram_bank_offset)) as usize;
                let [lo, hi] = val.to_le_bytes();
                self.wram[off] = lo;
                if addr + 1 < 0xe000 {
                    self.wram[off + 1] = hi;
                } else {
                    self.write(addr + 1, hi);
                }
                return;
            }
            14 => {
                let off = addr.wrapping_sub(ECHO_ADDR as u32) as usize;
                let [lo, hi] = val.to_le_bytes();
                self.wram[off] = lo;
                if addr + 1 < 0xfe00 {
                    self.wram[off + 1] = hi;
                } else {
                    self.write(addr + 1, hi);
                }
                return;
            }
            15 => {
                if addr < OAM_ADDR as u32 {
                    let off = addr
                        .wrapping_sub(0x2000)
                        .wrapping_sub(u32::from(self.cgb.wram_bank_offset))
                        as usize;
                    let [lo, hi] = val.to_le_bytes();
                    self.wram[off] = lo;
                    if addr + 1 < 0xfe00 {
                        self.wram[off + 1] = hi;
                    } else {
                        self.write(addr + 1, hi);
                    }
                } else if addr < UNUSED_ADDR as u32
                    || addr >= HRAM_ADDR as u32 && addr < INTR_EN_ADDR as u32
                {
                    self.write(addr, val as u8);
                    self.write(addr.wrapping_add(1), (val >> 8) as u8);
                } else {
                    self.write(addr, val as u8);
                    self.write(addr.wrapping_add(1), (val >> 8) as u8);
                }
                return;
            }
            _ => {
                self.write(addr, val as u8);
                self.write(addr.wrapping_add(1), (val >> 8) as u8);
                return;
            }
        };
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub fn write32(&mut self, addr: u16, val: u32) {
        #[cfg(test)]
        if crate::sm83_test_bus::write32(addr, val) {
            return;
        }
        let bytes = val.to_le_bytes();
        let a = u32::from(addr);
        match addr >> 12 {
            8 | 9 => {
                let off = (i32::from(addr) - i32::from(self.cgb.vram_bank_offset)) as usize;
                if a + 3 < 0xa000 {
                    self.vram[off..off + 4].copy_from_slice(&bytes);
                } else {
                    self.write32_bus(a, val);
                }
                return;
            }
            12 | 13 => {
                let off = (i32::from(addr) - i32::from(self.cgb.wram_bank_offset)) as usize;
                if a + 3 < 0xe000 {
                    self.wram[off..off + 4].copy_from_slice(&bytes);
                } else {
                    self.write32_bus(a, val);
                }
                return;
            }
            14 => {
                let off = (i32::from(addr) - ECHO_ADDR) as usize;
                if a + 3 < 0xfe00 {
                    self.wram[off..off + 4].copy_from_slice(&bytes);
                } else {
                    self.write32_bus(a, val);
                }
                return;
            }
            15 => {
                if i32::from(addr) < OAM_ADDR {
                    let off =
                        (i32::from(addr) - 0x2000 - i32::from(self.cgb.wram_bank_offset)) as usize;
                    if a + 3 < 0xfe00 {
                        self.wram[off..off + 4].copy_from_slice(&bytes);
                    } else {
                        self.write32_bus(a, val);
                    }
                    return;
                } else if i32::from(addr) < UNUSED_ADDR {
                    let off = (i32::from(addr) - OAM_ADDR) as usize;
                    if a + 3 < 0xfea0 {
                        self.oam[off..off + 4].copy_from_slice(&bytes);
                    } else {
                        self.write32_bus(a, val);
                    }
                    return;
                }
            }
            _ => {}
        }
        self.write(u32::from(addr), val as u8);
        self.write(u32::from(addr) + 1, (val >> 8) as u8);
        self.write(u32::from(addr) + 2, (val >> 16) as u8);
        self.write(u32::from(addr) + 3, (val >> 24) as u8);
    }
}

impl Io {
    /// Mutable access to the register stored at `0xFF00 + offset`, or `None`
    /// where the core stores nothing (APU, CGB and unused addresses).
    pub fn reg_mut(&mut self, offset: u8) -> Option<&mut u8> {
        Some(match offset {
            0x00 => &mut self.joyp,
            0x01 => &mut self.serial.sb,
            0x02 => &mut self.serial.sc,
            0x04 => &mut self.timer.div,
            0x05 => &mut self.timer.tima,
            0x06 => &mut self.timer.tma,
            0x07 => &mut self.timer.tac,
            0x0f => &mut self.interrupt.flag,
            0x40 => &mut self.lcd.lcdc,
            0x41 => &mut self.lcd.stat,
            0x42 => &mut self.lcd.scy,
            0x43 => &mut self.lcd.scx,
            0x44 => &mut self.lcd.ly,
            0x45 => &mut self.lcd.lyc,
            0x46 => &mut self.lcd.dma,
            0x47 => &mut self.lcd.bgp,
            0x48 => &mut self.lcd.obp0,
            0x49 => &mut self.lcd.obp1,
            0x4a => &mut self.lcd.wy,
            0x4b => &mut self.lcd.wx,
            0x50 => &mut self.boot,
            0x56 => &mut self.rp,
            0x80..=0xfe => self.hram.get_mut(usize::from(offset - 0x80))?,
            0xff => &mut self.interrupt.enable,
            _ => return None,
        })
    }

    /// The stored byte at `0xFF00 + offset`; zero where nothing is stored.
    pub fn reg(&mut self, offset: u8) -> u8 {
        self.reg_mut(offset).map_or(0, |reg| *reg)
    }
}
