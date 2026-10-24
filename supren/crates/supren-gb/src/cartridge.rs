/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cartridge header readers: title and external RAM size.


use crate::core::*;

/// Copies the printable cartridge title (`0x134..=0x143`) into `title`, stopping
/// at the first non-printable byte, and NUL-terminates it when space allows.
/// Returns the number of title bytes written, excluding the terminator.







impl<H: Host> Gb<H> {
    pub fn get_rom_name(&mut self, title: &mut [u8]) -> usize {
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
    pub fn get_save_size_s(&mut self, ram_size: &mut usize) -> i32 {
        let ram_size_location: u32 = 0x149;
        let ram_sizes: [u32; 6] = [
            0,
            0x800,
            0x2000,
            0x8000,
            0x20000,
            0x10000,
        ];
        let ram_size_code: u8 = self.host.rom_read(ram_size_location,
        );
        if self.mbc == Mbc::Mbc2 {
            *ram_size = 0x200;
            return 0;
        }
        if usize::from(ram_size_code)
            >= (::core::mem::size_of::<[u32; 6]>() as usize)
                .wrapping_div(::core::mem::size_of::<u32>() as usize)
        {
            return -(1);
        }
        *ram_size = ram_sizes[usize::from(ram_size_code)] as usize;
        return 0;
    }
    pub fn get_save_size(&mut self) -> u32 {
        let ram_size_location: u32 = 0x149;
        let ram_sizes: [u32; 6] = [
            0,
            0x800,
            0x2000,
            0x8000,
            0x20000,
            0x10000,
        ];
        let ram_size_code: u8 = self.host.rom_read(ram_size_location,
        );
        if self.mbc == Mbc::Mbc2 {
            return 0x200;
        }
        if usize::from(ram_size_code)
            >= (::core::mem::size_of::<[u32; 6]>() as usize)
                .wrapping_div(::core::mem::size_of::<u32>() as usize)
        {
            return 0;
        }
        return ram_sizes[usize::from(ram_size_code)];
    }
}
