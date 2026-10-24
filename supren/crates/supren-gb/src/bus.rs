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
        let bank = if addr < 0x4000 {
            if self.mbc == Mbc::Mbc1 && self.cart_mode_select != 0 {
                (u16::from(self.cart_ram_bank) << 5) & self.num_rom_banks_mask
            } else {
                0
            }
        } else {
            self.selected_rom_bank
        };
        (u32::from(bank) << 14) | u32::from(addr & 0x3fff)
    }

    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn read_high_io_byte(&mut self, addr: i32) -> u8 {
        if addr == 0xffff {
            self.read(0)
        } else {
            self.hram_io[hram_io_index(addr + 1)].0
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
            match i32::from(addr) >> 12 {
                0 => {
                    if self.boot() == 0
                        && i32::from(addr) < 0x100
                    {
                        return (self.host.bootrom_read(u32::from(addr),
                        ) as u16 as i32
                            | (self.host.bootrom_read((i32::from(addr) + 1) as u32,
                            ) as u16 as i32)
                                << 8) as u16;
                    } else if self.cgb.cgb_mode != 0
                        && self.boot()
                            == 0
                        && i32::from(addr) >= 0x200
                        && i32::from(addr) < 0x900
                    {
                        return (self.host.bootrom_read(u32::from(addr),
                        ) as u16 as i32
                            | (self.host.bootrom_read((i32::from(addr) + 1) as u32,
                            ) as u16 as i32)
                                << 8) as u16;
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
                    if self.mbc == Mbc::Mbc3
                        && i32::from(self.cart_ram_bank) >= 0x8
                    {
                        // Every address in the window maps the same RTC register.
                        return u16::from_le_bytes([self.read(addr), self.read(addr.wrapping_add(1))]);
                    } else if self.cart_ram != 0
                        && self.enable_cart_ram != 0
                    {
                        let offset: u16;
                        if self.mbc == Mbc::Mbc2 {
                            offset =
                                addr & 0x1ff;
                        } else if (self.cart_mode_select != 0
                            || self.mbc != Mbc::Mbc1)
                            && i32::from(self.cart_ram_bank)
                                < i32::from(self.num_ram_banks)
                        {
                            offset = (i32::from(addr) - CART_RAM_ADDR
                                + i32::from(self.cart_ram_bank) * CRAM_BANK_SIZE)
                                as u16;
                        } else {
                            offset = (i32::from(addr) - CART_RAM_ADDR) as u16;
                        }
                        return (self.host.cart_ram_read(u32::from(offset),
                        ) as i32
                            | (self.host.cart_ram_read((i32::from(offset) + 1)
                                    as u32,
                            ) as u16 as i32)
                                << 8) as u16;
                    }
                    return 0xffff;
                }
                12 | 13 => {
                    let off = if self.cgb.cgb_mode != 0 && i32::from(addr) >= WRAM_1_ADDR {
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
                    if i32::from(addr) < 0xfea0 {
                        let off = (i32::from(addr) - OAM_ADDR) as usize;
                        let lo = self.oam[off];
                        let hi = if off + 1 < self.oam.len() {
                            self.oam[off + 1]
                        } else {
                            self.read(addr.wrapping_add(1))
                        };
                        return u16::from_le_bytes([lo, hi]);
                    } else if i32::from(addr) >= i32::from(IO_ADDR) {
                        if i32::from(addr) >= 0xff10
                            && i32::from(addr) <= 0xff3f
                        {
                            let lo: u8 = self.audio_read(addr);
                            let hi: u8 = self.audio_read((i32::from(addr) + 1) as u16);
                            return (i32::from(lo)
                                | (u16::from(hi) as i32) << 8)
                                as u16;
                        }
                        return (self.hram_io[hram_io_index(i32::from(addr))].0
                            as u16 as i32
                            | (self.read_high_io_byte(i32::from(addr)) as u16
                                as i32)
                                << 8) as u16;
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
            match i32::from(addr) >> 12 {
                0 => {
                    if self.boot() == 0
                        && i32::from(addr) < 0x100
                    {
                        return self.host.bootrom_read(u32::from(addr),
                        ) as u32
                            | (self.host.bootrom_read((i32::from(addr) + 1) as u32,
                            ) as u32)
                                << 8
                            | (self.host.bootrom_read((i32::from(addr) + 2) as u32,
                            ) as u32)
                                << 16
                            | (self.host.bootrom_read((i32::from(addr) + 3) as u32,
                            ) as u32)
                                << 24;
                    } else if self.cgb.cgb_mode != 0
                        && self.boot()
                            == 0
                        && i32::from(addr) >= 0x200
                        && i32::from(addr) < 0x900
                    {
                        return self.host.bootrom_read(u32::from(addr),
                        ) as u32
                            | (self.host.bootrom_read((i32::from(addr) + 1) as u32,
                            ) as u32)
                                << 8
                            | (self.host.bootrom_read((i32::from(addr) + 2) as u32,
                            ) as u32)
                                << 16
                            | (self.host.bootrom_read((i32::from(addr) + 3) as u32,
                            ) as u32)
                                << 24;
                    }
                }
                1 | 2 | 3 => {}
                4 | 5 | 6 | 7 => {
                    let address = self.rom_address(addr);
                    return self.host.rom_read32(address);
                }
                8 | 9 => {
                    let off = (i32::from(addr) - i32::from(self.cgb.vram_bank_offset)) as usize;
                    return u32::from_le_bytes([self.vram[off], self.vram[off + 1], self.vram[off + 2], self.vram[off + 3]]);
                }
                10 | 11 => {
                    if self.mbc == Mbc::Mbc3
                        && i32::from(self.cart_ram_bank) >= 0x8
                    {
                        // An RTC register is one byte; each lane of a wider read is a bus read of
                        // the same mapped register.
                        return self.read32_bus(addr);
                    }
                    return 0xffffffff;
                }
                12 | 13 => {
                    if self.cgb.cgb_mode != 0
                        && i32::from(addr) >= WRAM_1_ADDR
                    {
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
                    if i32::from(addr) < 0xfea0 {
                        let off = (i32::from(addr) - OAM_ADDR) as usize;
                        if (i32::from(addr) + 3) < 0xfea0 {
                            return u32::from_le_bytes([self.oam[off], self.oam[off + 1], self.oam[off + 2], self.oam[off + 3]]);
                        }
                        return self.read32_bus(addr);
                    } else if i32::from(addr) >= i32::from(IO_ADDR) {
                        if i32::from(addr) >= 0xff10
                            && i32::from(addr) <= 0xff3f
                        {
                            let mut v: u32 = 0;
                            let mut i: i32 = 0;
                            while i < 4 {
                                v |= (self.audio_read((i32::from(addr) + i) as u16)
                                    as u32)
                                    << 8 * i;
                                i += 1;
                            }
                            return v;
                        }
                        let off = hram_io_index(i32::from(addr));
                        if (i32::from(addr) + 3) <= 0xffff {
                            let h = &self.hram_io;
                            return u32::from_le_bytes([h[off].0, h[off + 1].0, h[off + 2].0, h[off + 3].0]);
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
        if self.counter.quiet_cycles != 0 && pc < 0x8000 && (pc >= 0x4000 || self.boot() != 0) {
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
            0..=7 if addr >= 0x4000 || self.boot() != 0 => {
                let address = self.rom_address(addr);
                Some(self.host.rom_read(address))
            }
            12 | 13 => {
                let offset = if self.cgb.cgb_mode != 0 && i32::from(addr) >= WRAM_1_ADDR {
                    i32::from(self.cgb.wram_bank_offset)
                } else {
                    WRAM_0_ADDR
                };
                self.wram.get((i32::from(addr) - offset) as usize).copied()
            }
            _ if addr >= HRAM_ADDR as u16 && addr < INTR_EN_ADDR as u16 => {
                Some(self.hram_io[hram_io_index(i32::from(addr))].0)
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
            gb.counter.quiet_cycles == 0 && gb.counter.oam_dma_active != 0 && gb.counter.oam_dma_bus_read == 0
        };
        match addr >> 12 {
            0..=7 if addr >= 0x4000 || self.boot() != 0 => {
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
                let offset = if self.cgb.cgb_mode != 0 && i32::from(addr) >= WRAM_1_ADDR {
                    i32::from(self.cgb.wram_bank_offset)
                } else {
                    WRAM_0_ADDR
                };
                self.wram[(i32::from(addr) - offset) as usize]
            }
            // OAM DMA leaves HRAM accessible.
            _ if addr >= HRAM_ADDR as u16 && addr < INTR_EN_ADDR as u16 => {
                self.tick_cpu_bus(4);
                self.hram_io[hram_io_index(i32::from(addr))].0
            }
            _ => self.read_mapped(addr),
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn read_mapped(&mut self, mut addr: u16) -> u8 {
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
        if self.counter.oam_dma_active != 0
            && self.counter.oam_dma_bus_read == 0
            && !(addr >= 0xff80 && addr < 0xffff)
            && addr != 0xff46
        {
            return 0xff;
        }
        let current_block_53: u64;
        match i32::from(addr) >> 12 {
            0 => {
                if self.boot() == 0
                    && i32::from(addr) < 0x100
                {
                    return self.host.bootrom_read(u32::from(addr),
                    );
                } else if self.cgb.cgb_mode != 0
                    && self.boot() == 0
                    && i32::from(addr) < 0x900
                    && i32::from(addr) >= 0x200
                {
                    return self.host.bootrom_read(u32::from(addr),
                    );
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
                return self.vram[(i32::from(addr)
                    - i32::from(self.cgb.vram_bank_offset))
                    as usize];
            }
            10 | 11 => {
                if self.mbc == Mbc::Mbc3
                    && i32::from(self.cart_ram_bank) >= 0x8
                {
                    // Banks 0x0D-0x0F select nothing and read open bus.
                    return self.rtc_latched
                        .get(usize::from(self.cart_ram_bank) - 0x8)
                        .copied()
                        .unwrap_or(0xff);
                } else if self.cart_ram != 0
                    && self.enable_cart_ram != 0
                {
                    if self.mbc == Mbc::Mbc2 {
                        addr = addr & 0x1ff;
                        return self.host.cart_ram_read(u32::from(addr),
                        );
                    } else if (self.cart_mode_select != 0
                        || self.mbc != Mbc::Mbc1)
                        && i32::from(self.cart_ram_bank)
                            < i32::from(self.num_ram_banks)
                    {
                        return self.host.cart_ram_read((i32::from(addr) - CART_RAM_ADDR
                                + i32::from(self.cart_ram_bank) * CRAM_BANK_SIZE)
                                as u32,
                        );
                    } else {
                        return self.host.cart_ram_read((i32::from(addr) - CART_RAM_ADDR) as u32,
                        );
                    }
                }
                return 0xff;
            }
            12 | 13 => {
                if self.cgb.cgb_mode != 0
                    && i32::from(addr) >= WRAM_1_ADDR
                {
                    return self.wram[(i32::from(addr)
                        - i32::from(self.cgb.wram_bank_offset))
                        as usize];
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
                if i32::from(addr) >= 0xff10
                    && i32::from(addr) <= 0xff3f
                {
                    return self.audio_read(addr);
                }
                match i32::from(addr) & 0xff {
                    77 => {
                        return if self.cgb.cgb_mode != 0 {
                            0x7e | (self.cgb.double_speed << 7) | self.cgb.double_speed_prep
                        } else {
                            0xff
                        };
                    }
                    79 => {
                        return self.cgb.vram_bank | 0xfe;
                    }
                    81..=84 => return 0xff,
                    85 => {
                        return (i32::from(self.cgb.dma_active) << 7
                            | i32::from(self.cgb.dma_size) - 1)
                            as u8;
                    }
                    86 => return self.hram_io[IO_RP].0,
                    104 => {
                        return ((i32::from(self.cgb.bg_palette_id)
                            & 0x3f)
                            + (i32::from(self.cgb.bg_palette_inc)
                                << 7)) as u8;
                    }
                    105 => {
                        return self.cgb.bg_palette[(i32::from(self.cgb.bg_palette_id)
                            & 0x3f)
                            as usize];
                    }
                    106 => {
                        return ((i32::from(self.cgb.oam_palette_id)
                            & 0x3f)
                            + (i32::from(self.cgb.oam_palette_inc)
                                << 7)) as u8;
                    }
                    107 => {
                        return self.cgb.oam_palette[(i32::from(self.cgb.oam_palette_id)
                            & 0x3f)
                            as usize];
                    }
                    112 => return self.cgb.wram_bank,
                    _ => {
                        if i32::from(addr) >= i32::from(IO_ADDR) {
                            return self.hram_io[hram_io_index(i32::from(addr))].0;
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
                if self.counter.quiet_cycles == 0 && self.counter.oam_dma_active != 0 {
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
                self.hram_io[addr.wrapping_sub(u32::from(IO_ADDR)) as usize] = IoReg(val);
            }
            _ => self.write_mapped(addr, val),
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn write_mapped(&mut self, mut addr: u32, mut val: u8) {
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
        if self.counter.oam_dma_active != 0 && !(addr >= 0xff80 && addr < 0xffff) && addr != 0xff46 {
            if timer_register_write {
                self.tick_cpu_bus(timer_write_after);
                self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
            }
            return;
        }
        's_951: {
            let current_block_234: u64;
            match addr >> 12 {
                0 | 1 => {
                    if self.mbc != Mbc::RomOnly
                        && self.mbc != Mbc::Mbc2
                    {
                        if self.cart_ram != 0 {
                            self.enable_cart_ram =
                                (i32::from(val) & 0xf
                                    == 0xa)
                                    as i32 as u8;
                        }
                        return;
                    }
                    current_block_234 = 556394485185154027;
                }
                2 => {
                    current_block_234 = 556394485185154027;
                }
                3 => {
                    current_block_234 = 11390520168748211733;
                }
                4 | 5 => {
                    if self.mbc == Mbc::Mbc1 {
                        self.cart_ram_bank =
                            val & 3;
                        self.selected_rom_bank =
                            ((i32::from(val) & 3)
                                << 5
                                | i32::from(self.selected_rom_bank)
                                    & 0x1f) as u16;
                        self.selected_rom_bank = (i32::from(self.selected_rom_bank)
                            & i32::from(self.num_rom_banks_mask))
                            as u16;
                    } else if self.mbc == Mbc::Mbc3 {
                        self.cart_ram_bank = val;
                        if !self.flags.cart_is_mbc3
                            && i32::from(self.cart_ram_bank) < 0x8
                        {
                            self.cart_ram_bank = self.cart_ram_bank & 0x3;
                        }
                    } else if self.mbc == Mbc::Mbc5 {
                        self.cart_ram_bank =
                            val & 0xf;
                    }
                    return;
                }
                6 | 7 => {
                    val = val & 1;
                    if self.mbc == Mbc::Mbc3
                        && val != 0
                        && self.cart_mode_select == 0
                    {
                        self.rtc_latched = self.rtc_real;
                    }
                    self.cart_mode_select = val;
                    return;
                }
                8 | 9 => {
                    self.vram[addr.wrapping_sub(u32::from(self.cgb.vram_bank_offset)) as usize] =
                        val;
                    return;
                }
                10 | 11 => {
                    if self.mbc == Mbc::Mbc3
                        && i32::from(self.cart_ram_bank) >= 0x8
                    {
                        let rtc_reg_mask: [u8; 5] = [
                            0x3f,
                            0x3f,
                            0x1f,
                            0xff,
                            0xc1,
                        ];
                        let reg = usize::from(self.cart_ram_bank) - 0x8;
                        self.counter.quiet_cycles = 0;
                        // Banks 0x0D-0x0F select nothing; the write is lost.
                        if let (Some(rtc), Some(mask)) = (self.rtc_real.get_mut(reg), rtc_reg_mask.get(reg)) {
                            *rtc = val & mask;
                        }
                    } else if self.cart_ram != 0
                        && self.enable_cart_ram != 0
                    {
                        if self.mbc == Mbc::Mbc2 {
                            addr &= 0x1ff;
                            val = val & 0xf;
                            val = val | 0xf0;
                            self.host.cart_ram_write(addr,
                                val,
                            );
                        } else if (self.mbc == Mbc::Mbc1
                            && self.cart_mode_select != 0
                            || self.mbc != Mbc::Mbc1)
                            && i32::from(self.cart_ram_bank)
                                < i32::from(self.num_ram_banks)
                        {
                            self.host.cart_ram_write(addr
                                    .wrapping_sub(CART_RAM_ADDR as u32)
                                    .wrapping_add(
                                        (i32::from(self.cart_ram_bank) * CRAM_BANK_SIZE)
                                            as u32,
                                    ),
                                val,
                            );
                        } else if self.num_ram_banks != 0 {
                            self.host.cart_ram_write(addr.wrapping_sub(CART_RAM_ADDR as u32),
                                val,
                            );
                        }
                    }
                    return;
                }
                12 => {
                    self.wram[addr.wrapping_sub(WRAM_0_ADDR as u32) as usize] = val;
                    return;
                }
                13 => {
                    self.wram[addr.wrapping_sub(u32::from(self.cgb.wram_bank_offset)) as usize] =
                        val;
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
                        self.hram_io[addr.wrapping_sub(u32::from(IO_ADDR)) as usize] = IoReg(val);
                        return;
                    }
                    if addr >= 0xff10 && addr <= 0xff3f {
                        self.audio_write(addr as u16, val);
                        return;
                    }
                    match addr & 0xff {
                        0 => {
                            self.set_joyp(val);
                            if self.joyp()
                                & 0x10
                                == 0
                            {
                                self.set_joyp(self.joyp()
                                    | (self.direct.joypad >> 4));
                            } else {
                                self.set_joyp(self.joyp()
                                    | (self.direct.joypad & 0xf));
                            }
                            return;
                        }
                        1 => {
                            self.set_sb(val);
                            return;
                        }
                        2 => {
                            self.set_sc(val);
                            return;
                        }
                        4 => {
                            let tac = self.tac();
                            if self.timer_signal(tac) {
                                self.increment_tima();
                            }
                            if self.div() & (0x10 << self.cgb.double_speed) != 0 {
                                crate::apu::clock_frame_sequencer(&mut self.apu);
                            }
                            self.set_div(0);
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
                            self.set_tima(val);
                            self.tick_cpu_bus(timer_write_after);
                            self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
                            return;
                        }
                        6 => {
                            self.set_tma(val);
                            if self.counter.tima_reload_delay == 1
                                || self.counter.cpu_bus_timing != 0
                                    && self.counter.tima_reload_cycle != 0
                            {
                                self.set_tima(val);
                            }
                            self.tick_cpu_bus(timer_write_after);
                            self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
                            return;
                        }
                        7 => {
                            let old_tac = self.tac();
                            if self.timer_signal(old_tac) && !self.timer_signal(val) {
                                self.increment_tima();
                            }
                            self.set_tac(val);
                            self.tick_cpu_bus(1);
                            self.catch_up_cpu_timer(self.counter.cpu_bus_cycles);
                            return;
                        }
                        15 => {
                            self.set_interrupt_flag(val | 0xe0);
                            return;
                        }
                        64 => {
                            let lcd_enabled: u8;
                            lcd_enabled = self.lcdc()
                                & LCDC_ENABLE;
                            self.set_lcdc(val);
                            if lcd_enabled == 0 && val & LCDC_ENABLE != 0 {
                                self.flags.lcd_blank = true;
                            } else if lcd_enabled != 0
                                && val & LCDC_ENABLE == 0
                            {
                                self.set_stat(self.stat() & !STAT_MODE
                                        | IO_STAT_MODE_HBLANK);
                                self.set_ly(0);
                                self.counter.lcd_off_count = self.counter.lcd_off_count
                                    .wrapping_add(self.counter.lcd_count);
                                self.counter.lcd_count = 0;
                            }
                            return;
                        }
                        65 => {
                            self.set_stat(val & STAT_USER_BITS | self.stat() & STAT_MODE | 0x80);
                            return;
                        }
                        66 => {
                            self.set_scy(val);
                            return;
                        }
                        67 => {
                            self.set_scx(val);
                            return;
                        }
                        69 => {
                            self.set_lyc(val);
                            return;
                        }
                        70 => {
                            let mut dma_addr = u16::from(val) << 8;
                            if self.cgb.cgb_mode == 0 && val >= 0xe0 {
                                dma_addr &= 0xdfff;
                            }
                            self.set_dma(val);
                            self.counter.oam_dma_pending_source = (dma_addr >> 8) as u8;
                            if self.counter.oam_dma_active != 0 {
                                self.counter.oam_dma_restart_delay = 8;
                            } else {
                                self.counter.oam_dma_delay = 8;
                            }
                            return;
                        }
                        71 => {
                            self.set_bgp(val);
                            self.display.bg_palette[0] =
                                self.bgp()
                                    & 0x3;
                            self.display.bg_palette[1] =
                                self.bgp()
                                    >> 2
                                    & 0x3;
                            self.display.bg_palette[2] =
                                self.bgp()
                                    >> 4
                                    & 0x3;
                            self.display.bg_palette[3] =
                                self.bgp()
                                    >> 6
                                    & 0x3;
                            return;
                        }
                        72 => {
                            self.set_obp0(val);
                            self.display.sp_palette[0] =
                                self.obp0()
                                    & 0x3;
                            self.display.sp_palette[1] =
                                self.obp0()
                                    >> 2
                                    & 0x3;
                            self.display.sp_palette[2] =
                                self.obp0()
                                    >> 4
                                    & 0x3;
                            self.display.sp_palette[3] =
                                self.obp0()
                                    >> 6
                                    & 0x3;
                            return;
                        }
                        73 => {
                            self.set_obp1(val);
                            self.display.sp_palette[4] =
                                self.obp1()
                                    & 0x3;
                            self.display.sp_palette[5] =
                                self.obp1()
                                    >> 2
                                    & 0x3;
                            self.display.sp_palette[6] =
                                self.obp1()
                                    >> 4
                                    & 0x3;
                            self.display.sp_palette[7] =
                                self.obp1()
                                    >> 6
                                    & 0x3;
                            return;
                        }
                        74 => {
                            self.set_wy(val);
                            return;
                        }
                        75 => {
                            self.set_wx(val);
                            return;
                        }
                        77 => {
                            self.cgb.double_speed_prep =
                                val & 1;
                            return;
                        }
                        79 => {
                            self.cgb.vram_bank =
                                val & 0x1;
                            if self.cgb.cgb_mode != 0 {
                                self.cgb.vram_bank_offset = (VRAM_ADDR
                                    - (i32::from(self.cgb.vram_bank)
                                        << 13))
                                    as u16;
                            }
                            return;
                        }
                        80 => {
                            self.set_boot(0x1);
                            return;
                        }
                        81 => {
                            self.cgb.dma_source = (self.cgb.dma_source & 0x00f0) | (u16::from(val) << 8);
                            return;
                        }
                        82 => {
                            self.cgb.dma_source = (self.cgb.dma_source & 0xff00) | u16::from(val & 0xf0);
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
                            if self.cgb.cgb_mode == 0 { return; }
                            let was_active = self.cgb.dma_active == 0;
                            self.cgb.dma_size = (val & 0x7f) + 1;
                            self.cgb.dma_mode = val >> 7;
                            if was_active {
                                // FF55 writes replace length; clearing bit 7 cancels.
                                self.cgb.dma_active = self.cgb.dma_mode ^ 1;
                            } else if self.cgb.dma_mode == 0 {
                                while self.cgb.dma_size != 0 { self.copy_cgb_dma_block(); }
                            } else {
                                self.cgb.dma_active = 0;
                                if self.lcdc() & LCDC_ENABLE == 0
                                    || self.stat() & STAT_MODE == IO_STAT_MODE_HBLANK {
                                    self.copy_cgb_dma_block();
                                }
                            }
                            return;
                        }
                        86 => {
                            self.hram_io[IO_RP] = IoReg(val);
                            return;
                        }
                        104 => {
                            self.cgb.bg_palette_id =
                                val & 0x3f;
                            self.cgb.bg_palette_inc =
                                (i32::from(val) >> 7) as u8;
                            return;
                        }
                        105 => {
                            self.cgb.bg_palette[(i32::from(self.cgb.bg_palette_id)
                                & 0x3f)
                                as usize] = val;
                            self.cgb.fix_palette[((i32::from(self.cgb.bg_palette_id)
                                & 0x3e)
                                >> 1)
                                as usize] = bgr555_to_rgb565_accurate(
                                ((self.cgb.bg_palette[((i32::from(self.cgb.bg_palette_id)
                                    & 0x3e)
                                    + 1)
                                    as usize] as i32)
                                    << 8
                                    | self.cgb.bg_palette[(i32::from(self.cgb.bg_palette_id)
                                        & 0x3e)
                                        as usize]
                                        as i32) as u16,
                            );
                            if self.cgb.bg_palette_inc != 0 {
                                self.cgb.bg_palette_id = self.cgb.bg_palette_id.wrapping_add(1);
                                self.cgb.bg_palette_id = self.cgb.bg_palette_id & 0x3f;
                            }
                            return;
                        }
                        106 => {
                            self.cgb.oam_palette_id =
                                val & 0x3f;
                            self.cgb.oam_palette_inc =
                                (i32::from(val) >> 7) as u8;
                            return;
                        }
                        107 => {
                            self.cgb.oam_palette[(i32::from(self.cgb.oam_palette_id)
                                & 0x3f)
                                as usize] = val;
                            self.cgb.fix_palette[(0x20
                                + ((i32::from(self.cgb.oam_palette_id)
                                    & 0x3e)
                                    >> 1))
                                as usize] = bgr555_to_rgb565_accurate(
                                (((self.cgb.oam_palette[((i32::from(self.cgb.oam_palette_id)
                                    & 0x3e)
                                    + 1)
                                    as usize] as i32)
                                    << 8)
                                    + self.cgb.oam_palette[(self.cgb.oam_palette_id
                                        as i32
                                        & 0x3e)
                                        as usize]
                                        as i32) as u16,
                            );
                            if self.cgb.oam_palette_inc != 0 {
                                self.cgb.oam_palette_id = self.cgb.oam_palette_id.wrapping_add(1);
                                self.cgb.oam_palette_id = self.cgb.oam_palette_id & 0x3f;
                            }
                            return;
                        }
                        112 => {
                            self.cgb.wram_bank = val;
                            self.cgb.wram_bank_offset = (WRAM_1_ADDR
                                - ((1) << 12))
                                as u16;
                            if self.cgb.cgb_mode != 0
                                && i32::from(self.cgb.wram_bank) & 7
                                    > 0
                            {
                                self.cgb.wram_bank_offset = (WRAM_1_ADDR
                                    - ((i32::from(self.cgb.wram_bank)
                                        & 7)
                                        << 12))
                                    as u16;
                            }
                            return;
                        }
                        255 => {
                            self.set_interrupt_enable(val);
                            return;
                        }
                        _ => {}
                    }
                    current_block_234 = 7256998052328658819;
                }
                _ => {
                    current_block_234 = 7256998052328658819;
                }
            }
            match current_block_234 {
                556394485185154027 => {
                    if self.mbc == Mbc::Mbc5 {
                        self.selected_rom_bank = (i32::from(self.selected_rom_bank)
                            & 0x100
                            | i32::from(val))
                            as u16;
                        self.selected_rom_bank = (i32::from(self.selected_rom_bank)
                            & i32::from(self.num_rom_banks_mask))
                            as u16;
                        return;
                    }
                }
                7256998052328658819 => {
                    break 's_951;
                }
                _ => {}
            }
            if self.mbc == Mbc::Mbc1 {
                self.selected_rom_bank = (i32::from(val) & 0x1f
                    | i32::from(self.selected_rom_bank) & 0x60)
                    as u16;
                if i32::from(self.selected_rom_bank) & 0x1f
                    == 0
                {
                    self.selected_rom_bank = self.selected_rom_bank.wrapping_add(1);
                }
            } else if self.mbc == Mbc::Mbc2 {
                if addr & 0x100 != 0 {
                    self.selected_rom_bank =
                        (val & 0xf) as u16;
                    if self.selected_rom_bank == 0 {
                        self.selected_rom_bank = self.selected_rom_bank.wrapping_add(1);
                    }
                } else {
                    self.enable_cart_ram = (i32::from(val) & 0xf
                        == 0xa)
                        as i32 as u8;
                    return;
                }
            } else if self.mbc == Mbc::Mbc3 {
                self.selected_rom_bank = u16::from(val);
                if !self.flags.cart_is_mbc3 {
                    self.selected_rom_bank =
                        (val & 0x7f) as u16;
                }
                if self.selected_rom_bank == 0 {
                    self.selected_rom_bank = self.selected_rom_bank.wrapping_add(1);
                }
            } else if self.mbc == Mbc::Mbc5 {
                self.selected_rom_bank = ((i32::from(val) & 0x1)
                    << 8
                    | i32::from(self.selected_rom_bank) & 0xff)
                    as u16;
            }
            self.selected_rom_bank = (i32::from(self.selected_rom_bank)
                & i32::from(self.num_rom_banks_mask))
                as u16;
            return;
        };
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub fn write16(&mut self, addr: u32,
        val: u16) {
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
                if self.mbc == Mbc::Mbc3
                    && i32::from(self.cart_ram_bank) >= 0x8
                {
                    self.write(addr, (val & 0xff) as u8);
                    self.write(addr.wrapping_add(1), (i32::from(val) >> 8) as u8);
                } else if self.cart_ram != 0
                    && self.enable_cart_ram != 0
                {
                    self.host.cart_ram_write(addr
                            .wrapping_sub(CART_RAM_ADDR as u32)
                            .wrapping_add(
                                (i32::from(self.cart_ram_bank) * CRAM_BANK_SIZE)
                                    as u32,
                            ),
                        (val & 0xff) as u8,
                    );
                    self.host.cart_ram_write(addr
                            .wrapping_sub(CART_RAM_ADDR as u32)
                            .wrapping_add(1)
                            .wrapping_add(
                                (i32::from(self.cart_ram_bank) * CRAM_BANK_SIZE)
                                    as u32,
                            ),
                        (i32::from(val) >> 8) as u8,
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
                    let off = addr.wrapping_sub(0x2000).wrapping_sub(u32::from(self.cgb.wram_bank_offset)) as usize;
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
                    self.write(addr, (val & 0xff) as u8);
                    self.write(addr.wrapping_add(1), (i32::from(val) >> 8) as u8);
                } else {
                    self.write(addr, (val & 0xff) as u8);
                    self.write(addr.wrapping_add(1), (i32::from(val) >> 8) as u8);
                }
                return;
            }
            _ => {
                self.write(addr, (val & 0xff) as u8);
                self.write(addr.wrapping_add(1), (i32::from(val) >> 8) as u8);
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
        match i32::from(addr) >> 12 {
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
                    let off = (i32::from(addr) - 0x2000 - i32::from(self.cgb.wram_bank_offset)) as usize;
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
        self.write((i32::from(addr) + 0) as u32, val as u8);
        self.write((i32::from(addr) + 1) as u32, (val >> 8) as u8);
        self.write((i32::from(addr) + 2) as u32, (val >> 16) as u8);
        self.write((i32::from(addr) + 3) as u32, (val >> 24) as u8);
    }
}
