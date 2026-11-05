/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut nes_mapper68_t {
    // SAFETY: see above.
    unsafe { s.mapper68() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &nes_mapper68_t {
    // SAFETY: see above.
    unsafe { s.mapper68_ref() }
}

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
pub struct nes_mapper68_t {
    pub chr: [u8; 4],
    pub nt_bank: [u8; 2],
    pub prg: u8,
    pub nt_from_rom: u8,
    pub mirror_mode: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
#[inline]
unsafe fn mapper68_load_chr2k(nes: &mut nes, slot: u8, bank: u8) {
    let num_1k: u16 = (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    if num_1k as u32 == 0_u32 {
        return;
    }
    nes_load_chrrom_1k(
        slot.wrapping_mul(2),
        (bank as u32)
            .wrapping_mul(2_u32)
            .wrapping_rem(num_1k as u32) as u16,
        nes,
    );
    nes_load_chrrom_1k(
        slot.wrapping_mul(2).wrapping_add(1),
        (bank as u32)
            .wrapping_mul(2_u32)
            .wrapping_add(1_u32)
            .wrapping_rem(num_1k as u32) as u16,
        nes,
    );
}
unsafe fn mapper68_update_nt(nes: &mut nes) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).nt_from_rom == 0 {
            match state_ref(&nes.nes_mapper.state).mirror_mode {
                0 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
                }
                1 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
                }
                2 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
                }
                3 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
                }
                _ => {}
            }
            return;
        }
        let num_1k: u16 = u16::from(nes.nes_rom.chr_rom_size).wrapping_mul(8);
        if num_1k as u32 == 0_u32 {
            return;
        }
        let m = state_ref(&nes.nes_mapper.state);
        let p0 = u32::from(u16::from(m.nt_bank[0] & 0x7f) % num_1k) * 0x400;
        let p1 = u32::from(u16::from(m.nt_bank[1] & 0x7f) % num_1k) * 0x400;
        match state_ref(&nes.nes_mapper.state).mirror_mode {
            0 => {
                nes.nes_ppu.banks.nametable[1] = crate::nes::PpuNameBank::ChrRom(p0);
                nes.nes_ppu.banks.nametable[0] = crate::nes::PpuNameBank::ChrRom(p0);
                nes.nes_ppu.banks.nametable[3] = crate::nes::PpuNameBank::ChrRom(p1);
                nes.nes_ppu.banks.nametable[2] = crate::nes::PpuNameBank::ChrRom(p1);
            }
            1 => {
                nes.nes_ppu.banks.nametable[2] = crate::nes::PpuNameBank::ChrRom(p0);
                nes.nes_ppu.banks.nametable[0] = crate::nes::PpuNameBank::ChrRom(p0);
                nes.nes_ppu.banks.nametable[3] = crate::nes::PpuNameBank::ChrRom(p1);
                nes.nes_ppu.banks.nametable[1] = crate::nes::PpuNameBank::ChrRom(p1);
            }
            2 => {
                nes.nes_ppu
                    .banks
                    .nametable
                    .fill(crate::nes::PpuNameBank::ChrRom(p0));
            }
            3 => {
                nes.nes_ppu
                    .banks
                    .nametable
                    .fill(crate::nes::PpuNameBank::ChrRom(p1));
            }
            _ => {}
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = nes_mapper68_t {
            chr: [0; 4],
            nt_bank: [0; 2],
            prg: 0,
            nt_from_rom: 0,
            mirror_mode: 0,
        };
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(
            1_u8,
            u16::from(nes.nes_rom.prg_rom_size).wrapping_sub(1),
            nes,
        );
        let mut i: u8 = 0_u8;
        while i < 4 {
            state(&mut nes.nes_mapper.state).chr[i as usize] = i;
            mapper68_load_chr2k(nes, i, i);
            i = i.wrapping_add(1);
        }
        let mirror_type = if nes.nes_rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        };
        nes_ppu_screen_mirrors(nes, mirror_type);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0xf000 {
            32768 => {
                state(&mut nes.nes_mapper.state).chr[0_usize] = data;
                mapper68_load_chr2k(nes, 0_u8, data);
            }
            36864 => {
                state(&mut nes.nes_mapper.state).chr[1_usize] = data;
                mapper68_load_chr2k(nes, 1_u8, data);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).chr[2_usize] = data;
                mapper68_load_chr2k(nes, 2_u8, data);
            }
            45056 => {
                state(&mut nes.nes_mapper.state).chr[3_usize] = data;
                mapper68_load_chr2k(nes, 3_u8, data);
            }
            49152 => {
                state(&mut nes.nes_mapper.state).nt_bank[0] = data | 0x80;
                if state_ref(&nes.nes_mapper.state).nt_from_rom != 0 {
                    mapper68_update_nt(nes);
                }
            }
            53248 => {
                state(&mut nes.nes_mapper.state).nt_bank[1] = data | 0x80;
                if state_ref(&nes.nes_mapper.state).nt_from_rom != 0 {
                    mapper68_update_nt(nes);
                }
            }
            57344 => {
                let m = state(&mut nes.nes_mapper.state);
                m.mirror_mode = data & 0x3;
                m.nt_from_rom = (data >> 4) & 1;
                mapper68_update_nt(nes);
            }
            61440 => {
                state(&mut nes.nes_mapper.state).prg = data & 0xf;
                nes_load_prgrom_16k(
                    0_u8,
                    (u16::from(state_ref(&nes.nes_mapper.state).prg) % nes.nes_rom.prg_rom_size)
                        as u16,
                    nes,
                );
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn mapper68_state_reapply(nes: &mut nes) {
    unsafe {
        mapper68_update_nt(nes);
    }
}
pub unsafe fn nes_mapper68_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M68Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M68Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M68StateReapply);
    NES_OK
}
