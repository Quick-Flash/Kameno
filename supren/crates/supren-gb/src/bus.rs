/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Mapped SM83 bus: 8-, 16- and 32-bit reads and writes over the memory map.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::core::*;
use crate::timing::*;

pub(crate) unsafe fn read_high_io_byte(gb: &mut gb_s, addr: i32) -> u8 {
    if addr == 0xffff {
        __gb_read(gb, 0)
    } else {
        gb.hram_io[hram_io_index(addr + 1)].0
    }
}

/// Four bytes through the normal bus, least significant first.
pub(crate) unsafe fn read32_bus(gb: &mut gb_s, addr: u16) -> u32 {
    let mut bytes = [0u8; 4];
    for (k, byte) in bytes.iter_mut().enumerate() {
        *byte = __gb_read(gb, addr.wrapping_add(k as u16));
    }
    u32::from_le_bytes(bytes)
}

/// Four WRAM bytes at `off`, or the bus when the read crosses the WRAM/echo end.
pub(crate) unsafe fn read_wram32(gb: &mut gb_s, addr: u16, off: usize) -> u32 {
    if (addr as i32 + 3) < 0xe000 {
        let w = &gb.wram;
        u32::from_le_bytes([w[off], w[off + 1], w[off + 2], w[off + 3]])
    } else {
        read32_bus(gb, addr)
    }
}

/// Four bytes through the normal bus, least significant first.
pub(crate) unsafe fn write32_bus(gb: &mut gb_s, addr: u32, val: u32) {
    for (k, byte) in val.to_le_bytes().into_iter().enumerate() {
        __gb_write(gb, addr + k as u32, byte);
    }
}

pub unsafe fn __gb_read16(gb: &mut gb_s, mut addr: u16) -> u16 {
    #[cfg(test)]
    if let Some(value) = crate::sm83_test_bus::read16(addr) {
        return value;
    }
    's_195: {
        match addr as i32 >> 12 {
            0 => {
                if gb.boot() == 0
                    && (addr as i32) < 0x100
                {
                    return (gb.gb_bootrom_read.expect("non-null function pointer")(
                        gb,
                        addr as u32,
                    ) as u16 as i32
                        | (gb.gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as i32 + 1) as u32,
                        ) as u16 as i32)
                            << 8) as u16;
                } else if gb.cgb.cgbMode != 0
                    && gb.boot()
                        == 0
                    && addr as i32 >= 0x200
                    && (addr as i32) < 0x900
                {
                    return (gb.gb_bootrom_read.expect("non-null function pointer")(
                        gb,
                        addr as u32,
                    ) as u16 as i32
                        | (gb.gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as i32 + 1) as u32,
                        ) as u16 as i32)
                            << 8) as u16;
                }
            }
            1 | 2 | 3 => {}
            4 | 5 | 6 | 7 => {
                let mut bank_offset: u32 = ((gb.selected_rom_bank as i32
                    - 1)
                    * ROM_BANK_SIZE) as u32;
                return gb.gb_rom_read_16bit.expect("non-null function pointer")(
                    gb,
                    (addr as u32).wrapping_add(bank_offset) as u32,
                );
            }
            8 | 9 => {
                let off = (addr as i32 - gb.cgb.vramBankOffset as i32) as usize;
                if (addr as i32 + 1) < 0xa000 {
                    return u16::from_le_bytes([gb.vram[off], gb.vram[off + 1]]);
                }
                return u16::from(gb.vram[off]);
            }
            10 | 11 => {
                if gb.mbc == Mbc::Mbc3
                    && gb.cart_ram_bank as i32 >= 0x8
                {
                    return (gb.rtc_latched.bytes[(gb.cart_ram_bank as i32
                        - 0x8)
                        as usize] as i32
                        | (gb.rtc_latched.bytes[(gb.cart_ram_bank as i32
                            - 0x8
                            + 1)
                            as usize] as u16 as i32)
                            << 8) as u16;
                } else if gb.cart_ram != 0
                    && gb.enable_cart_ram != 0
                {
                    let mut offset: u16 = 0;
                    if gb.mbc == Mbc::Mbc2 {
                        offset =
                            (addr as i32 & 0x1ff) as u16;
                    } else if (gb.cart_mode_select != 0
                        || gb.mbc != Mbc::Mbc1)
                        && (gb.cart_ram_bank as i32)
                            < gb.num_ram_banks as i32
                    {
                        offset = (addr as i32 - CART_RAM_ADDR
                            + gb.cart_ram_bank as i32 * CRAM_BANK_SIZE)
                            as u16;
                    } else {
                        offset = (addr as i32 - CART_RAM_ADDR) as u16;
                    }
                    return (gb.gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        offset as u32,
                    ) as i32
                        | (gb.gb_cart_ram_read.expect("non-null function pointer")(
                            gb,
                            (offset as i32 + 1)
                                as u32,
                        ) as u16 as i32)
                            << 8) as u16;
                }
                return 0xffff;
            }
            12 | 13 => {
                let off = if gb.cgb.cgbMode != 0 && addr as i32 >= WRAM_1_ADDR {
                    (addr as i32 - gb.cgb.wramBankOffset as i32) as usize
                } else {
                    (addr as i32 - WRAM_0_ADDR) as usize
                };
                let lo = gb.wram[off];
                let hi = if addr as i32 + 1 < ECHO_ADDR {
                    gb.wram[off + 1]
                } else {
                    __gb_read(gb, addr.wrapping_add(1))
                };
                return u16::from_le_bytes([lo, hi]);
            }
            14 => {
                let off = (addr as i32 - ECHO_ADDR) as usize;
                let lo = gb.wram[off];
                let hi = if addr as i32 + 1 < OAM_ADDR {
                    gb.wram[off + 1]
                } else {
                    __gb_read(gb, addr.wrapping_add(1))
                };
                return u16::from_le_bytes([lo, hi]);
            }
            15 => {
                if (addr as i32) < 0xfea0 {
                    let off = (addr as i32 - OAM_ADDR) as usize;
                    let lo = gb.oam[off];
                    let hi = if off + 1 < gb.oam.len() {
                        gb.oam[off + 1]
                    } else {
                        __gb_read(gb, addr.wrapping_add(1))
                    };
                    return u16::from_le_bytes([lo, hi]);
                } else if addr as i32 >= (IO_ADDR as i32) {
                    if addr as i32 >= 0xff10
                        && addr as i32 <= 0xff3f
                    {
                        let mut lo: u8 = audio_read(gb, addr);
                        let mut hi: u8 = audio_read(gb, 
                            (addr as i32 + 1) as u16,
                        );
                        return (lo as i32
                            | (hi as u16 as i32) << 8)
                            as u16;
                    }
                    return (gb.hram_io[hram_io_index(addr as i32)].0
                        as u16 as i32
                        | (read_high_io_byte(gb, addr as i32) as u16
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
        return gb.gb_rom_read_16bit.expect("non-null function pointer")(
            gb,
            addr as u32,
        );
    }
    gb.gb_error.expect("non-null function pointer")(gb, GB_INVALID_READ, addr);
    unreachable!();
}

pub unsafe fn __gb_read32(gb: &mut gb_s, mut addr: u16) -> u32 {
    #[cfg(test)]
    if let Some(value) = crate::sm83_test_bus::read32(addr) {
        return value;
    }
    's_246: {
        match addr as i32 >> 12 {
            0 => {
                if gb.boot() == 0
                    && (addr as i32) < 0x100
                {
                    return gb.gb_bootrom_read.expect("non-null function pointer")(
                        gb,
                        addr as u32,
                    ) as u32
                        | (gb.gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as i32 + 1) as u32,
                        ) as u32)
                            << 8
                        | (gb.gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as i32 + 2) as u32,
                        ) as u32)
                            << 16
                        | (gb.gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as i32 + 3) as u32,
                        ) as u32)
                            << 24;
                } else if gb.cgb.cgbMode != 0
                    && gb.boot()
                        == 0
                    && addr as i32 >= 0x200
                    && (addr as i32) < 0x900
                {
                    return gb.gb_bootrom_read.expect("non-null function pointer")(
                        gb,
                        addr as u32,
                    ) as u32
                        | (gb.gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as i32 + 1) as u32,
                        ) as u32)
                            << 8
                        | (gb.gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as i32 + 2) as u32,
                        ) as u32)
                            << 16
                        | (gb.gb_bootrom_read.expect("non-null function pointer")(
                            gb,
                            (addr as i32 + 3) as u32,
                        ) as u32)
                            << 24;
                }
            }
            1 | 2 | 3 => {}
            4 | 5 | 6 | 7 => {
                let mut bank_offset: u32 = ((gb.selected_rom_bank as i32
                    - 1)
                    * ROM_BANK_SIZE) as u32;
                return gb.gb_rom_read_32bit.expect("non-null function pointer")(
                    gb,
                    (addr as u32).wrapping_add(bank_offset) as u32,
                );
            }
            8 | 9 => {
                let off = (addr as i32 - gb.cgb.vramBankOffset as i32) as usize;
                return u32::from_le_bytes([gb.vram[off], gb.vram[off + 1], gb.vram[off + 2], gb.vram[off + 3]]);
            }
            10 | 11 => {
                if gb.mbc == Mbc::Mbc3
                    && gb.cart_ram_bank as i32 >= 0x8
                {
                    // An RTC register is one byte; each lane of a wider read is a bus read of
                    // the same mapped register.
                    return read32_bus(gb, addr);
                }
                return 0xffffffff;
            }
            12 | 13 => {
                if gb.cgb.cgbMode != 0
                    && addr as i32 >= WRAM_1_ADDR
                {
                    let off = (addr as i32 - gb.cgb.wramBankOffset as i32) as usize;
                    return read_wram32(gb, addr, off);
                }
                let off = (addr as i32 - WRAM_0_ADDR) as usize;
                return read_wram32(gb, addr, off);
            }
            14 => {
                let off = (addr as i32 - ECHO_ADDR) as usize;
                return read_wram32(gb, addr, off);
            }
            15 => {
                if (addr as i32) < 0xfea0 {
                    let off = (addr as i32 - OAM_ADDR) as usize;
                    if (addr as i32 + 3) < 0xfea0 {
                        return u32::from_le_bytes([gb.oam[off], gb.oam[off + 1], gb.oam[off + 2], gb.oam[off + 3]]);
                    }
                    return read32_bus(gb, addr);
                } else if addr as i32 >= (IO_ADDR as i32) {
                    if addr as i32 >= 0xff10
                        && addr as i32 <= 0xff3f
                    {
                        let mut v: u32 = 0;
                        let mut i: i32 = 0;
                        while i < 4 {
                            v |= (audio_read(gb, (addr as i32 + i) as u16)
                                as u32)
                                << 8 * i;
                            i += 1;
                        }
                        return v;
                    }
                    let off = hram_io_index(addr as i32);
                    if (addr as i32 + 3) <= 0xffff {
                        let h = &gb.hram_io;
                        return u32::from_le_bytes([h[off].0, h[off + 1].0, h[off + 2].0, h[off + 3].0]);
                    }
                    return read32_bus(gb, addr);
                }
                return 0xffffffff;
            }
            _ => {
                break 's_246;
            }
        }
        return gb.gb_rom_read_32bit.expect("non-null function pointer")(
            gb,
            addr as u32,
        );
    }
    gb.gb_error.expect("non-null function pointer")(gb, GB_INVALID_READ, addr);
    unreachable!();
}

pub unsafe fn __gb_read(gb: &mut gb_s, mut addr: u16) -> u8 {
    #[cfg(test)]
    if let Some(value) = crate::sm83_test_bus::read8(addr) {
        return value;
    }
    __gb_tick_cpu_bus(gb, 4);
    if addr >= 0xff04 && addr <= 0xff07 {
        // Match the TIMA write strobe in the third T-cycle. Sampling
        // at the end of this M-cycle creates a 13-T-cycle write/read interval
        // for consecutive LDH instructions, breaking Blargg's timer sync loop.
        // The bus still consumes four cycles; instruction completion clocks
        // the timer's remaining cycle after the sampled value has been read.
        __gb_catch_up_cpu_timer(gb, gb.counter.cpu_bus_cycles.saturating_sub(1));
    }
    if gb.counter.oam_dma_active != 0
        && gb.counter.oam_dma_bus_read == 0
        && !(addr >= 0xff80 && addr < 0xffff)
        && addr != 0xff46
    {
        return 0xff;
    }
    let mut current_block_53: u64;
    match addr as i32 >> 12 {
        0 => {
            if gb.boot() == 0
                && (addr as i32) < 0x100
            {
                return gb.gb_bootrom_read.expect("non-null function pointer")(
                    gb,
                    addr as u32,
                );
            } else if gb.cgb.cgbMode != 0
                && gb.boot() == 0
                && (addr as i32) < 0x900
                && addr as i32 >= 0x200
            {
                return gb.gb_bootrom_read.expect("non-null function pointer")(
                    gb,
                    addr as u32,
                );
            }
            current_block_53 = 10748402505934506251;
        }
        1 | 2 | 3 => {
            current_block_53 = 10748402505934506251;
        }
        4 | 5 | 6 | 7 => {
            if gb.mbc == Mbc::Mbc1
                && gb.cart_mode_select != 0
            {
                return gb.gb_rom_read.expect("non-null function pointer")(
                    gb,
                    (addr as i32
                        + ((gb.selected_rom_bank as i32
                            & 0x1f)
                            - 1)
                            * ROM_BANK_SIZE) as u32,
                );
            } else {
                return gb.gb_rom_read.expect("non-null function pointer")(
                    gb,
                    (addr as i32
                        + (gb.selected_rom_bank as i32 - 1)
                            * ROM_BANK_SIZE) as u32,
                );
            }
        }
        8 | 9 => {
            return gb.vram[(addr as i32
                - gb.cgb.vramBankOffset as i32)
                as usize];
        }
        10 | 11 => {
            if gb.mbc == Mbc::Mbc3
                && gb.cart_ram_bank as i32 >= 0x8
            {
                return gb.rtc_latched.bytes[(gb.cart_ram_bank as i32
                    - 0x8)
                    as usize];
            } else if gb.cart_ram != 0
                && gb.enable_cart_ram != 0
            {
                if gb.mbc == Mbc::Mbc2 {
                    addr = (addr as i32 & 0x1ff) as u16;
                    return gb.gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        addr as u32,
                    );
                } else if (gb.cart_mode_select != 0
                    || gb.mbc != Mbc::Mbc1)
                    && (gb.cart_ram_bank as i32)
                        < gb.num_ram_banks as i32
                {
                    return gb.gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        (addr as i32 - CART_RAM_ADDR
                            + gb.cart_ram_bank as i32 * CRAM_BANK_SIZE)
                            as u32,
                    );
                } else {
                    return gb.gb_cart_ram_read.expect("non-null function pointer")(
                        gb,
                        (addr as i32 - CART_RAM_ADDR) as u32,
                    );
                }
            }
            return 0xff;
        }
        12 | 13 => {
            if gb.cgb.cgbMode != 0
                && addr as i32 >= WRAM_1_ADDR
            {
                return gb.wram[(addr as i32
                    - gb.cgb.wramBankOffset as i32)
                    as usize];
            }
            return gb.wram[(addr as i32 - WRAM_0_ADDR) as usize];
        }
        14 => return gb.wram[(addr as i32 - ECHO_ADDR) as usize],
        15 => {
            if (addr as i32) < OAM_ADDR {
                return gb.wram[(addr as i32
                    - 0x2000
                    - gb.cgb.wramBankOffset as i32)
                    as usize];
            }
            if (addr as i32) < UNUSED_ADDR {
                return gb.oam[(addr as i32 - OAM_ADDR) as usize];
            }
            if (addr as i32) < (IO_ADDR as i32) {
                return 0xff;
            }
            if addr as i32 >= 0xff10
                && addr as i32 <= 0xff3f
            {
                return audio_read(gb, addr);
            }
            match addr as i32 & 0xff {
                77 => {
                    return if gb.cgb.cgbMode != 0 {
                        0x7e | (gb.cgb.doubleSpeed << 7) | gb.cgb.doubleSpeedPrep
                    } else {
                        0xff
                    };
                }
                79 => {
                    return (gb.cgb.vramBank as i32 | 0xfe)
                        as u8;
                }
                81 => {
                    return (gb.cgb.dmaSource as i32 >> 8)
                        as u8;
                }
                82 => {
                    return (gb.cgb.dmaSource as i32 & 0xf0)
                        as u8;
                }
                83 => {
                    return (gb.cgb.dmaDest as i32 >> 8)
                        as u8;
                }
                84 => {
                    return (gb.cgb.dmaDest as i32 & 0xf0)
                        as u8;
                }
                85 => {
                    return ((gb.cgb.dmaActive as i32) << 7
                        | gb.cgb.dmaSize as i32 - 1)
                        as u8;
                }
                86 => return gb.hram_io[IO_RP].0,
                104 => {
                    return ((gb.cgb.BGPaletteID as i32
                        & 0x3f)
                        + ((gb.cgb.BGPaletteInc as i32)
                            << 7)) as u8;
                }
                105 => {
                    return gb.cgb.BGPalette[(gb.cgb.BGPaletteID as i32
                        & 0x3f)
                        as usize];
                }
                106 => {
                    return ((gb.cgb.OAMPaletteID as i32
                        & 0x3f)
                        + ((gb.cgb.OAMPaletteInc as i32)
                            << 7)) as u8;
                }
                107 => {
                    return gb.cgb.OAMPalette[(gb.cgb.OAMPaletteID as i32
                        & 0x3f)
                        as usize];
                }
                112 => return gb.cgb.wramBank,
                _ => {
                    if addr as i32 >= (IO_ADDR as i32) {
                        return gb.hram_io[hram_io_index(addr as i32)].0;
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
            return gb.gb_rom_read.expect("non-null function pointer")(
                gb,
                addr as u32,
            );
        }
    }
    gb.gb_error.expect("non-null function pointer")(gb, GB_INVALID_READ, addr);
    unreachable!();
}

pub unsafe fn __gb_write(gb: &mut gb_s, mut addr: u32, mut val: u8) {
    #[cfg(test)]
    if crate::sm83_test_bus::write8(addr as u16, val) {
        return;
    }
    let timer_register_write = (0xff04..=0xff07).contains(&(addr as u16));
    let tac_write = addr == 0xff07;
    let timer_write_after = if tac_write { 2 } else { 1 };
    __gb_tick_cpu_bus(
        gb,
        if tac_write {
            2
        } else if timer_register_write {
            3
        } else {
            4
        },
    );
    if timer_register_write {
        __gb_catch_up_cpu_timer(gb, gb.counter.cpu_bus_cycles);
    }
    if gb.counter.oam_dma_active != 0 && !(addr >= 0xff80 && addr < 0xffff) && addr != 0xff46 {
        if timer_register_write {
            __gb_tick_cpu_bus(gb, timer_write_after);
            __gb_catch_up_cpu_timer(gb, gb.counter.cpu_bus_cycles);
        }
        return;
    }
    's_951: {
        let mut current_block_234: u64;
        match addr >> 12 {
            0 | 1 => {
                if gb.mbc != Mbc::RomOnly
                    && gb.mbc != Mbc::Mbc2
                {
                    if gb.cart_ram != 0 {
                        gb.enable_cart_ram =
                            (val as i32 & 0xf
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
                if gb.mbc == Mbc::Mbc1 {
                    gb.cart_ram_bank =
                        (val as i32 & 3) as u8;
                    gb.selected_rom_bank =
                        ((val as i32 & 3)
                            << 5
                            | gb.selected_rom_bank as i32
                                & 0x1f) as u16;
                    gb.selected_rom_bank = (gb.selected_rom_bank as i32
                        & gb.num_rom_banks_mask as i32)
                        as u16;
                } else if gb.mbc == Mbc::Mbc3 {
                    gb.cart_ram_bank = val;
                    if !gb.flags.cart_is_mbc3
                        && (gb.cart_ram_bank as i32) < 0x8
                    {
                        gb.cart_ram_bank = (gb.cart_ram_bank as i32
                            & 0x3)
                            as u8;
                    }
                } else if gb.mbc == Mbc::Mbc5 {
                    gb.cart_ram_bank =
                        (val as i32 & 0xf) as u8;
                }
                return;
            }
            6 | 7 => {
                val = (val as i32 & 1) as u8;
                if gb.mbc == Mbc::Mbc3
                    && val != 0
                    && gb.cart_mode_select == 0
                {
                    gb.rtc_latched.bytes = gb.rtc_real.bytes;
                }
                gb.cart_mode_select = val;
                return;
            }
            8 | 9 => {
                gb.vram[addr.wrapping_sub(gb.cgb.vramBankOffset as u32) as usize] =
                    val;
                return;
            }
            10 | 11 => {
                if gb.mbc == Mbc::Mbc3
                    && gb.cart_ram_bank as i32 >= 0x8
                {
                    let rtc_reg_mask: [u8; 5] = [
                        0x3f,
                        0x3f,
                        0x1f,
                        0xff,
                        0xc1,
                    ];
                    let mut reg: u8 = (gb.cart_ram_bank as i32
                        - 0x8)
                        as u8;
                    gb.rtc_real.bytes[reg as usize] = (val as i32
                        & rtc_reg_mask[reg as usize] as i32)
                        as u8;
                } else if gb.cart_ram != 0
                    && gb.enable_cart_ram != 0
                {
                    if gb.mbc == Mbc::Mbc2 {
                        addr &= 0x1ff;
                        val = (val as i32 & 0xf) as u8;
                        val = (val as i32 | 0xf0) as u8;
                        gb.gb_cart_ram_write.expect("non-null function pointer")(
                            gb,
                            addr as u32,
                            val,
                        );
                    } else if (gb.mbc == Mbc::Mbc1
                        && gb.cart_mode_select != 0
                        || gb.mbc != Mbc::Mbc1)
                        && (gb.cart_ram_bank as i32)
                            < gb.num_ram_banks as i32
                    {
                        gb.gb_cart_ram_write.expect("non-null function pointer")(
                            gb,
                            (addr as u32)
                                .wrapping_sub(CART_RAM_ADDR as u32)
                                .wrapping_add(
                                    (gb.cart_ram_bank as i32 * CRAM_BANK_SIZE)
                                        as u32,
                                ),
                            val,
                        );
                    } else if gb.num_ram_banks != 0 {
                        gb.gb_cart_ram_write.expect("non-null function pointer")(
                            gb,
                            (addr as u32).wrapping_sub(CART_RAM_ADDR as u32),
                            val,
                        );
                    }
                }
                return;
            }
            12 => {
                gb.wram[addr.wrapping_sub(WRAM_0_ADDR as u32) as usize] = val;
                return;
            }
            13 => {
                gb.wram[addr.wrapping_sub(gb.cgb.wramBankOffset as u32) as usize] =
                    val;
                return;
            }
            14 => {
                gb.wram[addr.wrapping_sub(ECHO_ADDR as u32) as usize] = val;
                return;
            }
            15 => {
                if addr < OAM_ADDR as u32 {
                    gb.wram[addr
                        .wrapping_sub(0x2000)
                        .wrapping_sub(gb.cgb.wramBankOffset as u32)
                        as usize] = val;
                    return;
                }
                if addr < UNUSED_ADDR as u32 {
                    gb.oam[addr.wrapping_sub(OAM_ADDR as u32) as usize] = val;
                    return;
                }
                if addr < IO_ADDR as u32 {
                    return;
                }
                if HRAM_ADDR as u32 <= addr && addr < INTR_EN_ADDR as u32 {
                    gb.hram_io[addr.wrapping_sub(IO_ADDR as u32) as usize] = IoReg(val);
                    return;
                }
                if addr >= 0xff10 && addr <= 0xff3f {
                    audio_write(gb, addr as u16, val);
                    return;
                }
                match addr & 0xff {
                    0 => {
                        gb.set_joyp(val);
                        if gb.joyp()
                            & 0x10
                            == 0
                        {
                            gb.set_joyp((gb.joyp()
                                | (gb.direct.joypad >> 4)));
                        } else {
                            gb.set_joyp((gb.joyp()
                                | (gb.direct.joypad & 0xf)));
                        }
                        return;
                    }
                    1 => {
                        gb.set_sb(val);
                        return;
                    }
                    2 => {
                        gb.set_sc(val);
                        return;
                    }
                    4 => {
                        let tac = gb.tac();
                        if __gb_timer_signal(gb, tac) {
                            __gb_increment_tima(gb);
                        }
                        gb.set_div(0);
                        gb.counter.div_count = 0;
                        gb.counter.tima_count = 0;
                        __gb_tick_cpu_bus(gb, timer_write_after);
                        __gb_catch_up_cpu_timer(gb, gb.counter.cpu_bus_cycles);
                        return;
                    }
                    5 => {
                        if gb.counter.tima_reload_delay == 1
                            || gb.counter.cpu_bus_timing != 0
                                && gb.counter.tima_reload_cycle != 0
                        {
                            __gb_tick_cpu_bus(gb, timer_write_after);
                            __gb_catch_up_cpu_timer(gb, gb.counter.cpu_bus_cycles);
                            return;
                        }
                        gb.counter.tima_reload_delay = 0;
                        gb.set_tima(val);
                        __gb_tick_cpu_bus(gb, timer_write_after);
                        __gb_catch_up_cpu_timer(gb, gb.counter.cpu_bus_cycles);
                        return;
                    }
                    6 => {
                        gb.set_tma(val);
                        if gb.counter.tima_reload_delay == 1
                            || gb.counter.cpu_bus_timing != 0
                                && gb.counter.tima_reload_cycle != 0
                        {
                            gb.set_tima(val);
                        }
                        __gb_tick_cpu_bus(gb, timer_write_after);
                        __gb_catch_up_cpu_timer(gb, gb.counter.cpu_bus_cycles);
                        return;
                    }
                    7 => {
                        let old_tac = gb.tac();
                        if __gb_timer_signal(gb, old_tac) && !__gb_timer_signal(gb, val) {
                            __gb_increment_tima(gb);
                        }
                        gb.set_tac(val);
                        __gb_tick_cpu_bus(gb, 1);
                        __gb_catch_up_cpu_timer(gb, gb.counter.cpu_bus_cycles);
                        return;
                    }
                    15 => {
                        gb.set_interrupt_flag((val as i32 | 0xe0) as u8);
                        return;
                    }
                    64 => {
                        let mut lcd_enabled: u8 = 0;
                        lcd_enabled = (gb.lcdc()
                            & LCDC_ENABLE) as u8;
                        gb.set_lcdc(val);
                        if lcd_enabled == 0 && val & LCDC_ENABLE != 0 {
                            gb.flags.lcd_blank = (true_0 != 0) as bool;
                        } else if lcd_enabled != 0
                            && val & LCDC_ENABLE == 0
                        {
                            gb.set_stat((gb.stat() & !STAT_MODE
                                    | IO_STAT_MODE_HBLANK));
                            gb.set_ly(0);
                            gb.counter.lcd_off_count = (gb.counter.lcd_off_count
                                as u32)
                                .wrapping_add(gb.counter.lcd_count as u32)
                                as u32
                                as u32;
                            gb.counter.lcd_count = 0;
                        }
                        return;
                    }
                    65 => {
                        gb.set_stat((val & STAT_USER_BITS | gb.stat() & STAT_MODE | 0x80));
                        return;
                    }
                    66 => {
                        gb.set_scy(val);
                        return;
                    }
                    67 => {
                        gb.set_scx(val);
                        return;
                    }
                    69 => {
                        gb.set_lyc(val);
                        return;
                    }
                    70 => {
                        let mut dma_addr = (val as u16) << 8;
                        if gb.cgb.cgbMode == 0 && val >= 0xe0 {
                            dma_addr &= 0xdfff;
                        }
                        gb.set_dma(val);
                        gb.counter.oam_dma_pending_source = (dma_addr >> 8) as u8;
                        if gb.counter.oam_dma_active != 0 {
                            gb.counter.oam_dma_restart_delay = 8;
                        } else {
                            gb.counter.oam_dma_delay = 8;
                        }
                        return;
                    }
                    71 => {
                        gb.set_bgp(val);
                        gb.display.bg_palette[0] =
                            (gb.bgp()
                                & 0x3) as u8;
                        gb.display.bg_palette[1] =
                            (gb.bgp()
                                >> 2
                                & 0x3) as u8;
                        gb.display.bg_palette[2] =
                            (gb.bgp()
                                >> 4
                                & 0x3) as u8;
                        gb.display.bg_palette[3] =
                            (gb.bgp()
                                >> 6
                                & 0x3) as u8;
                        return;
                    }
                    72 => {
                        gb.set_obp0(val);
                        gb.display.sp_palette[0] =
                            (gb.obp0()
                                & 0x3) as u8;
                        gb.display.sp_palette[1] =
                            (gb.obp0()
                                >> 2
                                & 0x3) as u8;
                        gb.display.sp_palette[2] =
                            (gb.obp0()
                                >> 4
                                & 0x3) as u8;
                        gb.display.sp_palette[3] =
                            (gb.obp0()
                                >> 6
                                & 0x3) as u8;
                        return;
                    }
                    73 => {
                        gb.set_obp1(val);
                        gb.display.sp_palette[4] =
                            (gb.obp1()
                                & 0x3) as u8;
                        gb.display.sp_palette[5] =
                            (gb.obp1()
                                >> 2
                                & 0x3) as u8;
                        gb.display.sp_palette[6] =
                            (gb.obp1()
                                >> 4
                                & 0x3) as u8;
                        gb.display.sp_palette[7] =
                            (gb.obp1()
                                >> 6
                                & 0x3) as u8;
                        return;
                    }
                    74 => {
                        gb.set_wy(val);
                        return;
                    }
                    75 => {
                        gb.set_wx(val);
                        return;
                    }
                    77 => {
                        gb.cgb.doubleSpeedPrep =
                            (val as i32 & 1) as u8;
                        return;
                    }
                    79 => {
                        gb.cgb.vramBank =
                            (val as i32 & 0x1) as u8;
                        if gb.cgb.cgbMode != 0 {
                            gb.cgb.vramBankOffset = (VRAM_ADDR
                                - ((gb.cgb.vramBank as i32)
                                    << 13))
                                as u16;
                        }
                        return;
                    }
                    80 => {
                        gb.set_boot(0x1);
                        return;
                    }
                    81 => {
                        gb.cgb.dmaSource = ((gb.cgb.dmaSource as i32
                            & 0xff)
                            + ((val as i32) << 8))
                            as u16;
                        return;
                    }
                    82 => {
                        gb.cgb.dmaSource = ((gb.cgb.dmaSource as i32
                            & 0xff00)
                            + val as i32)
                            as u16;
                        return;
                    }
                    83 => {
                        gb.cgb.dmaDest = ((gb.cgb.dmaDest as i32
                            & 0xff)
                            + ((val as i32) << 8))
                            as u16;
                        return;
                    }
                    84 => {
                        gb.cgb.dmaDest = ((gb.cgb.dmaDest as i32
                            & 0xff00)
                            + val as i32)
                            as u16;
                        return;
                    }
                    85 => {
                        gb.cgb.dmaSize =
                            ((val as i32 & 0x7f)
                                + 1) as u8;
                        gb.cgb.dmaMode =
                            (val as i32 >> 7) as u8;
                        if gb.cgb.dmaActive != 0 {
                            if gb.cgb.cgbMode != 0
                                && gb.cgb.dmaMode == 0
                            {
                                let mut src: u16 = (gb.cgb.dmaSource as i32
                                    & 0xfff0)
                                    as u16;
                                let mut dst: u16 = (gb.cgb.dmaDest as i32
                                    & 0x1ff0
                                    | 0x8000)
                                    as u16;
                                let mut count: u16 = ((gb.cgb.dmaSize
                                    as i32)
                                    << 4)
                                    as u16;
                                let mut i_0: u16 = 0;
                                while (i_0 as i32) < count as i32 {
                                    let mut val32: u32 = __gb_read32(
                                        gb,
                                        (src as i32 + i_0 as i32)
                                            as u16,
                                    );
                                    __gb_write32(
                                        gb,
                                        (dst as i32 + i_0 as i32)
                                            as u16,
                                        val32,
                                    );
                                    i_0 = (i_0 as i32 + 4)
                                        as u16;
                                }
                                gb.cgb.dmaSource = (gb.cgb.dmaSource as i32
                                    + count as i32)
                                    as u16;
                                gb.cgb.dmaDest = (gb.cgb.dmaDest as i32
                                    + count as i32)
                                    as u16;
                                gb.cgb.dmaSize = 0;
                            }
                        }
                        gb.cgb.dmaActive = (gb.cgb.dmaMode as i32
                            ^ 1)
                            as u8;
                        return;
                    }
                    86 => {
                        gb.hram_io[IO_RP] = IoReg(val);
                        return;
                    }
                    104 => {
                        gb.cgb.BGPaletteID =
                            (val as i32 & 0x3f) as u8;
                        gb.cgb.BGPaletteInc =
                            (val as i32 >> 7) as u8;
                        return;
                    }
                    105 => {
                        gb.cgb.BGPalette[(gb.cgb.BGPaletteID as i32
                            & 0x3f)
                            as usize] = val;
                        gb.cgb.fixPalette[((gb.cgb.BGPaletteID as i32
                            & 0x3e)
                            >> 1)
                            as usize] = bgr555_to_rgb565_accurate(
                            ((gb.cgb.BGPalette[((gb.cgb.BGPaletteID as i32
                                & 0x3e)
                                + 1)
                                as usize] as i32)
                                << 8
                                | gb.cgb.BGPalette[(gb.cgb.BGPaletteID as i32
                                    & 0x3e)
                                    as usize]
                                    as i32) as u16,
                        );
                        if gb.cgb.BGPaletteInc != 0 {
                            gb.cgb.BGPaletteID = gb.cgb.BGPaletteID.wrapping_add(1);
                            gb.cgb.BGPaletteID = (gb.cgb.BGPaletteID as i32
                                & 0x3f)
                                as u8;
                        }
                        return;
                    }
                    106 => {
                        gb.cgb.OAMPaletteID =
                            (val as i32 & 0x3f) as u8;
                        gb.cgb.OAMPaletteInc =
                            (val as i32 >> 7) as u8;
                        return;
                    }
                    107 => {
                        gb.cgb.OAMPalette[(gb.cgb.OAMPaletteID as i32
                            & 0x3f)
                            as usize] = val;
                        gb.cgb.fixPalette[(0x20
                            + ((gb.cgb.OAMPaletteID as i32
                                & 0x3e)
                                >> 1))
                            as usize] = bgr555_to_rgb565_accurate(
                            (((gb.cgb.OAMPalette[((gb.cgb.OAMPaletteID as i32
                                & 0x3e)
                                + 1)
                                as usize] as i32)
                                << 8)
                                + gb.cgb.OAMPalette[(gb.cgb.OAMPaletteID
                                    as i32
                                    & 0x3e)
                                    as usize]
                                    as i32) as u16,
                        );
                        if gb.cgb.OAMPaletteInc != 0 {
                            gb.cgb.OAMPaletteID = gb.cgb.OAMPaletteID.wrapping_add(1);
                            gb.cgb.OAMPaletteID = (gb.cgb.OAMPaletteID as i32
                                & 0x3f)
                                as u8;
                        }
                        return;
                    }
                    112 => {
                        gb.cgb.wramBank = val;
                        gb.cgb.wramBankOffset = (WRAM_1_ADDR
                            - ((1) << 12))
                            as u16;
                        if gb.cgb.cgbMode != 0
                            && gb.cgb.wramBank as i32 & 7
                                > 0
                        {
                            gb.cgb.wramBankOffset = (WRAM_1_ADDR
                                - ((gb.cgb.wramBank as i32
                                    & 7)
                                    << 12))
                                as u16;
                        }
                        return;
                    }
                    255 => {
                        gb.set_interrupt_enable(val);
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
                if gb.mbc == Mbc::Mbc5 {
                    gb.selected_rom_bank = (gb.selected_rom_bank as i32
                        & 0x100
                        | val as i32)
                        as u16;
                    gb.selected_rom_bank = (gb.selected_rom_bank as i32
                        & gb.num_rom_banks_mask as i32)
                        as u16;
                    return;
                }
            }
            7256998052328658819 => {
                break 's_951;
            }
            _ => {}
        }
        if gb.mbc == Mbc::Mbc1 {
            gb.selected_rom_bank = (val as i32 & 0x1f
                | gb.selected_rom_bank as i32 & 0x60)
                as u16;
            if gb.selected_rom_bank as i32 & 0x1f
                == 0
            {
                gb.selected_rom_bank = gb.selected_rom_bank.wrapping_add(1);
            }
        } else if gb.mbc == Mbc::Mbc2 {
            if addr & 0x100 != 0 {
                gb.selected_rom_bank =
                    (val as i32 & 0xf) as u16;
                if gb.selected_rom_bank == 0 {
                    gb.selected_rom_bank = gb.selected_rom_bank.wrapping_add(1);
                }
            } else {
                gb.enable_cart_ram = (val as i32 & 0xf
                    == 0xa)
                    as i32 as u8;
                return;
            }
        } else if gb.mbc == Mbc::Mbc3 {
            gb.selected_rom_bank = val as u16;
            if !gb.flags.cart_is_mbc3 {
                gb.selected_rom_bank =
                    (val as i32 & 0x7f) as u16;
            }
            if gb.selected_rom_bank == 0 {
                gb.selected_rom_bank = gb.selected_rom_bank.wrapping_add(1);
            }
        } else if gb.mbc == Mbc::Mbc5 {
            gb.selected_rom_bank = ((val as i32 & 0x1)
                << 8
                | gb.selected_rom_bank as i32 & 0xff)
                as u16;
        }
        gb.selected_rom_bank = (gb.selected_rom_bank as i32
            & gb.num_rom_banks_mask as i32)
            as u16;
        return;
    };
}

pub unsafe fn __gb_write16(
    gb: &mut gb_s,
    mut addr: u32,
    mut val: u16,
) {
    #[cfg(test)]
    if crate::sm83_test_bus::write16(addr as u16, val) {
        return;
    }
    match addr >> 12 {
        8 | 9 => {
            let off = addr.wrapping_sub(gb.cgb.vramBankOffset as u32) as usize;
            let [lo, hi] = val.to_le_bytes();
            gb.vram[off] = lo;
            if addr + 1 < 0xa000 {
                gb.vram[off + 1] = hi;
            } else {
                __gb_write(gb, addr + 1, hi);
            }
            return;
        }
        10 | 11 => {
            if gb.mbc == Mbc::Mbc3
                && gb.cart_ram_bank as i32 >= 0x8
            {
                __gb_write(
                    gb,
                    addr,
                    (val as i32 & 0xff) as u8,
                );
                __gb_write(
                    gb,
                    addr.wrapping_add(1),
                    (val as i32 >> 8) as u8,
                );
            } else if gb.cart_ram != 0
                && gb.enable_cart_ram != 0
            {
                gb.gb_cart_ram_write.expect("non-null function pointer")(
                    gb,
                    (addr as u32)
                        .wrapping_sub(CART_RAM_ADDR as u32)
                        .wrapping_add(
                            (gb.cart_ram_bank as i32 * CRAM_BANK_SIZE)
                                as u32,
                        ),
                    (val as i32 & 0xff) as u8,
                );
                gb.gb_cart_ram_write.expect("non-null function pointer")(
                    gb,
                    (addr as u32)
                        .wrapping_sub(CART_RAM_ADDR as u32)
                        .wrapping_add(1)
                        .wrapping_add(
                            (gb.cart_ram_bank as i32 * CRAM_BANK_SIZE)
                                as u32,
                        ),
                    (val as i32 >> 8) as u8,
                );
            }
            return;
        }
        12 | 13 => {
            let off = addr.wrapping_sub(gb.cgb.wramBankOffset as u32) as usize;
            let [lo, hi] = val.to_le_bytes();
            gb.wram[off] = lo;
            if addr + 1 < 0xe000 {
                gb.wram[off + 1] = hi;
            } else {
                __gb_write(gb, addr + 1, hi);
            }
            return;
        }
        14 => {
            let off = addr.wrapping_sub(ECHO_ADDR as u32) as usize;
            let [lo, hi] = val.to_le_bytes();
            gb.wram[off] = lo;
            if addr + 1 < 0xfe00 {
                gb.wram[off + 1] = hi;
            } else {
                __gb_write(gb, addr + 1, hi);
            }
            return;
        }
        15 => {
            if addr < OAM_ADDR as u32 {
                let off = addr.wrapping_sub(0x2000).wrapping_sub(gb.cgb.wramBankOffset as u32) as usize;
                let [lo, hi] = val.to_le_bytes();
                gb.wram[off] = lo;
                if addr + 1 < 0xfe00 {
                    gb.wram[off + 1] = hi;
                } else {
                    __gb_write(gb, addr + 1, hi);
                }
            } else if addr < UNUSED_ADDR as u32
                || addr >= HRAM_ADDR as u32 && addr < INTR_EN_ADDR as u32
            {
                __gb_write(
                    gb,
                    addr,
                    (val as i32 & 0xff) as u8,
                );
                __gb_write(
                    gb,
                    addr.wrapping_add(1),
                    (val as i32 >> 8) as u8,
                );
            } else {
                __gb_write(
                    gb,
                    addr,
                    (val as i32 & 0xff) as u8,
                );
                __gb_write(
                    gb,
                    addr.wrapping_add(1),
                    (val as i32 >> 8) as u8,
                );
            }
            return;
        }
        _ => {
            __gb_write(
                gb,
                addr,
                (val as i32 & 0xff) as u8,
            );
            __gb_write(
                gb,
                addr.wrapping_add(1),
                (val as i32 >> 8) as u8,
            );
            return;
        }
    };
}

pub unsafe fn __gb_write32(gb: &mut gb_s, mut addr: u16, mut val: u32) {
    #[cfg(test)]
    if crate::sm83_test_bus::write32(addr, val) {
        return;
    }
    let bytes = val.to_le_bytes();
    let a = u32::from(addr);
    match addr as i32 >> 12 {
        8 | 9 => {
            let off = (addr as i32 - gb.cgb.vramBankOffset as i32) as usize;
            if a + 3 < 0xa000 {
                gb.vram[off..off + 4].copy_from_slice(&bytes);
            } else {
                write32_bus(gb, a, val);
            }
            return;
        }
        12 | 13 => {
            let off = (addr as i32 - gb.cgb.wramBankOffset as i32) as usize;
            if a + 3 < 0xe000 {
                gb.wram[off..off + 4].copy_from_slice(&bytes);
            } else {
                write32_bus(gb, a, val);
            }
            return;
        }
        14 => {
            let off = (addr as i32 - ECHO_ADDR) as usize;
            if a + 3 < 0xfe00 {
                gb.wram[off..off + 4].copy_from_slice(&bytes);
            } else {
                write32_bus(gb, a, val);
            }
            return;
        }
        15 => {
            if (addr as i32) < OAM_ADDR {
                let off = (addr as i32 - 0x2000 - gb.cgb.wramBankOffset as i32) as usize;
                if a + 3 < 0xfe00 {
                    gb.wram[off..off + 4].copy_from_slice(&bytes);
                } else {
                    write32_bus(gb, a, val);
                }
                return;
            } else if (addr as i32) < UNUSED_ADDR {
                let off = (addr as i32 - OAM_ADDR) as usize;
                if a + 3 < 0xfea0 {
                    gb.oam[off..off + 4].copy_from_slice(&bytes);
                } else {
                    write32_bus(gb, a, val);
                }
                return;
            }
        }
        _ => {}
    }
    __gb_write(
        gb,
        (addr as i32 + 0) as u32,
        val as u8,
    );
    __gb_write(
        gb,
        (addr as i32 + 1) as u32,
        (val >> 8) as u8,
    );
    __gb_write(
        gb,
        (addr as i32 + 2) as u32,
        (val >> 16) as u8,
    );
    __gb_write(
        gb,
        (addr as i32 + 3) as u32,
        (val >> 24) as u8,
    );
}
