/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cartridge: memory-bank controller state, register writes and bank mapping,
//! plus the header readers (title and external RAM size).

use crate::core::*;

/// Memory-bank controller state of the inserted cartridge. The ROM bytes and
/// cartridge RAM stay with the host.
///
/// `repr(C)` and all-zero valid (`Mbc::RomOnly` is zero), which
/// [`Gb::init_in_place`] relies on.
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct Cartridge {
    pub mbc: Mbc,
    /// The cartridge has battery or work RAM.
    pub has_ram: bool,
    /// Bank count minus one.
    pub rom_bank_mask: u16,
    pub ram_banks: u8,
    /// ROM bank register (upper window).
    pub rom_bank_reg: u16,
    /// RAM bank register; on MBC1 its low two bits are also the upper ROM bits.
    /// On MBC3 values 8 and above select an RTC register.
    pub ram_bank_reg: u8,
    pub ram_enabled: bool,
    /// MBC1 banking mode, or the MBC3 latch's previous write.
    pub mode_select: bool,
    /// MBC3 with more than the MBC30 ROM or RAM limits.
    pub is_mbc3: bool,
    pub rtc_latched: [u8; 5],
    pub rtc_real: [u8; 5],
}

impl Cartridge {
    /// Power-on mapping: ROM bank 1, RAM disabled.
    pub fn reset(&mut self) {
        self.rom_bank_reg = 1;
        self.ram_bank_reg = 0;
        self.ram_enabled = false;
        self.mode_select = false;
    }

    /// ROM bank mapped at `addr` (below `0x8000`).
    #[inline]
    pub fn rom_bank(&self, addr: u16) -> u16 {
        if addr < 0x4000 {
            if self.mbc == Mbc::Mbc1 && self.mode_select {
                (u16::from(self.ram_bank_reg) << 5) & self.rom_bank_mask
            } else {
                0
            }
        } else {
            self.rom_bank_reg
        }
    }

    /// The RTC register (`0..5`) selected by the RAM bank register, if the
    /// RAM window currently maps the clock. Banks 0x0D-0x0F map nothing.
    #[inline]
    pub fn rtc_selected(&self) -> Option<usize> {
        if self.mbc == Mbc::Mbc3 && self.ram_bank_reg >= 0x8 {
            Some(usize::from(self.ram_bank_reg) - 0x8)
        } else {
            None
        }
    }

    /// Latched value of the selected RTC register; open bus if none.
    #[inline]
    pub fn rtc_read(&self, reg: usize) -> u8 {
        self.rtc_latched.get(reg).copied().unwrap_or(0xff)
    }

    /// Writes the running RTC register `reg`, keeping only its valid bits.
    #[inline]
    pub fn rtc_write(&mut self, reg: usize, val: u8) {
        const MASK: [u8; 5] = [0x3f, 0x3f, 0x1f, 0xff, 0xc1];
        if let (Some(rtc), Some(mask)) = (self.rtc_real.get_mut(reg), MASK.get(reg)) {
            *rtc = val & mask;
        }
    }

    /// The clock counts unless its halt bit is set.
    #[inline]
    pub fn rtc_running(&self) -> bool {
        self.mbc == Mbc::Mbc3 && self.rtc_real[RTC_DAY_HIGH] & 0x40 == 0
    }

    /// Cartridge RAM offset for the bank register, without the mode checks.
    #[inline]
    pub fn ram_banked_offset(&self, addr: u32) -> u32 {
        addr.wrapping_sub(CART_RAM_ADDR as u32)
            .wrapping_add((i32::from(self.ram_bank_reg) * CRAM_BANK_SIZE) as u32)
    }

    /// Host RAM offset a read of `addr` (`0xA000..=0xBFFF`) maps to, or `None`
    /// when RAM is absent or disabled. Not for the RTC window.
    #[inline]
    pub fn ram_read_offset(&self, addr: u16) -> Option<u32> {
        if !(self.has_ram && self.ram_enabled) {
            return None;
        }
        Some(if self.mbc == Mbc::Mbc2 {
            u32::from(addr & 0x1ff)
        } else if (self.mode_select || self.mbc != Mbc::Mbc1) && self.ram_bank_reg < self.ram_banks
        {
            self.ram_banked_offset(u32::from(addr))
        } else {
            u32::from(addr).wrapping_sub(CART_RAM_ADDR as u32)
        })
    }

    /// Host RAM offset and stored value for a write of `val` to `addr`, or
    /// `None` when the write is lost. Not for the RTC window.
    #[inline]
    pub fn ram_write_target(&self, addr: u32, val: u8) -> Option<(u32, u8)> {
        if !(self.has_ram && self.ram_enabled) {
            return None;
        }
        if self.mbc == Mbc::Mbc2 {
            Some((addr & 0x1ff, val & 0xf | 0xf0))
        } else if (self.mode_select || self.mbc != Mbc::Mbc1) && self.ram_bank_reg < self.ram_banks
        {
            Some((self.ram_banked_offset(addr), val))
        } else if self.ram_banks != 0 {
            Some((addr.wrapping_sub(CART_RAM_ADDR as u32), val))
        } else {
            None
        }
    }

    /// A write to a register in `0x0000..=0x7FFF`.
    #[inline]
    pub fn write(&mut self, addr: u16, val: u8) {
        match addr >> 12 {
            0 | 1 => {
                if self.mbc != Mbc::RomOnly && self.mbc != Mbc::Mbc2 {
                    if self.has_ram {
                        self.ram_enabled = val & 0xf == 0xa;
                    }
                } else {
                    self.write_rom_bank(addr, val, false);
                }
            }
            2 => self.write_rom_bank(addr, val, true),
            3 => self.write_rom_bank(addr, val, false),
            4 | 5 => {
                if self.mbc == Mbc::Mbc1 {
                    self.ram_bank_reg = val & 3;
                    self.rom_bank_reg = u16::from(val & 3) << 5 | self.rom_bank_reg & 0x1f;
                    self.rom_bank_reg &= self.rom_bank_mask;
                } else if self.mbc == Mbc::Mbc3 {
                    self.ram_bank_reg = val;
                    if !self.is_mbc3 && self.ram_bank_reg < 0x8 {
                        self.ram_bank_reg &= 0x3;
                    }
                } else if self.mbc == Mbc::Mbc5 {
                    self.ram_bank_reg = val & 0xf;
                }
            }
            _ => {
                let val = val & 1;
                if self.mbc == Mbc::Mbc3 && val != 0 && !self.mode_select {
                    self.rtc_latched = self.rtc_real;
                }
                self.mode_select = val != 0;
            }
        }
    }

    /// ROM bank register writes. `low` is the `0x2000..=0x2FFF` window, where
    /// MBC5 takes the low byte.
    fn write_rom_bank(&mut self, addr: u16, val: u8, low: bool) {
        if low && self.mbc == Mbc::Mbc5 {
            self.rom_bank_reg = self.rom_bank_reg & 0x100 | u16::from(val);
            self.rom_bank_reg &= self.rom_bank_mask;
            return;
        }
        if self.mbc == Mbc::Mbc1 {
            self.rom_bank_reg = u16::from(val & 0x1f) | self.rom_bank_reg & 0x60;
            if self.rom_bank_reg & 0x1f == 0 {
                self.rom_bank_reg = self.rom_bank_reg.wrapping_add(1);
            }
        } else if self.mbc == Mbc::Mbc2 {
            if addr & 0x100 != 0 {
                self.rom_bank_reg = u16::from(val & 0xf);
                if self.rom_bank_reg == 0 {
                    self.rom_bank_reg = self.rom_bank_reg.wrapping_add(1);
                }
            } else {
                self.ram_enabled = val & 0xf == 0xa;
                return;
            }
        } else if self.mbc == Mbc::Mbc3 {
            self.rom_bank_reg = u16::from(val);
            if !self.is_mbc3 {
                self.rom_bank_reg = u16::from(val & 0x7f);
            }
            if self.rom_bank_reg == 0 {
                self.rom_bank_reg = self.rom_bank_reg.wrapping_add(1);
            }
        } else if self.mbc == Mbc::Mbc5 {
            self.rom_bank_reg = u16::from(val & 0x1) << 8 | self.rom_bank_reg & 0xff;
        }
        self.rom_bank_reg &= self.rom_bank_mask;
    }
}

/// Copies the printable cartridge title (`0x134..=0x143`) into `title`, stopping
/// at the first non-printable byte, and NUL-terminates it when space allows.
/// Returns the number of title bytes written, excluding the terminator.

impl<H: Host> Gb<H> {
    pub fn rom_name(&mut self, title: &mut [u8]) -> usize {
        let mut written = 0usize;
        for title_loc in 0x134u32..=0x143 {
            let title_char = self.host.rom_read(title_loc);
            if !(b' '..=b'_').contains(&title_char) {
                break;
            }
            match title.get_mut(written) {
                Some(slot) => *slot = title_char,
                None => break,
            }
            written += 1;
        }
        if let Some(slot) = title.get_mut(written) {
            *slot = 0;
        }
        written
    }
    pub fn save_size(&mut self) -> u32 {
        let ram_size_location: u32 = 0x149;
        let ram_sizes: [u32; 6] = [0, 0x800, 0x2000, 0x8000, 0x20000, 0x10000];
        let ram_size_code: u8 = self.host.rom_read(ram_size_location);
        if self.cart.mbc == Mbc::Mbc2 {
            return 0x200;
        }
        if usize::from(ram_size_code)
            >= ::core::mem::size_of::<[u32; 6]>().wrapping_div(::core::mem::size_of::<u32>())
        {
            return 0;
        }
        return ram_sizes[usize::from(ram_size_code)];
    }
}
