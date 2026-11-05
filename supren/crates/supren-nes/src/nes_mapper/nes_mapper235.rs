/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper235_t {
    // SAFETY: see above.
    unsafe { s.mapper235() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper235_t {
    // SAFETY: see above.
    unsafe { s.mapper235_ref() }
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
pub struct mapper235_t {
    pub cmd: u16,
    pub unrom_data: u8,
    pub unrom: u8,
    pub open_bus: u8,
    pub last_data: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper235_sync(nes: &mut nes) {
    unsafe {
        let m = *state_ref(&nes.nes_mapper.state);
        let prg_16k_pages: u16 = nes.nes_rom.prg_rom_size;
        if m.unrom != 0 {
            nes_load_prgrom_16k(
                0_u8,
                ((prg_16k_pages as u32).wrapping_sub(1_u32) & 0xf8_u32
                    | m.unrom_data as u32 & 0x7_u32) as u16,
                nes,
            );
            nes_load_prgrom_16k(
                1_u8,
                ((prg_16k_pages as u32).wrapping_sub(1_u32) & 0xf8_u32 | 0x7_u32) as u16,
                nes,
            );
            if nes.nes_rom.four_screen as i32 == 0_i32 {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            state(&mut nes.nes_mapper.state).open_bus = 0_u8;
            return;
        }
        let bank: u16 = ((m.cmd as u32 & 0x300_u32) >> 3_i32 | m.cmd as u32 & 0x1f_u32) as u16;
        if bank as i32 >= (nes.nes_rom.prg_rom_size as i32 >> 1_i32) as u16 as i32 {
            state(&mut nes.nes_mapper.state).open_bus = 1_u8;
            return;
        }
        state(&mut nes.nes_mapper.state).open_bus = 0_u8;
        if m.cmd as u32 & 0x800_u32 != 0 {
            let page: u16 = (((bank as i32) << 1_i32) as u32
                | (m.cmd as i32 >> 12_i32) as u32 & 0x1_u32) as u16;
            nes_load_prgrom_16k(0_u8, page, nes);
            nes_load_prgrom_16k(1_u8, page, nes);
        } else {
            nes_load_prgrom_32k(0_u8, bank, nes);
        }
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            if m.cmd as u32 & 0x400_u32 != 0 {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            } else {
                nes_ppu_screen_mirrors(
                    nes,
                    (if (m.cmd as i32 >> 13_i32) as u32 & 0x1_u32 != 0 {
                        NES_MIRROR_HORIZONTAL as i32
                    } else {
                        NES_MIRROR_VERTICAL as i32
                    }) as u32,
                );
            }
        }
    }
}
/// PRG read override: open bus after a write. The CPU calls it while
/// mapper 235 is selected.
pub(crate) fn nes_mapper_read_prg(mapper: &mut mapper235_t, _address: u16) -> Option<u8> {
    if mapper.open_bus != 0 {
        mapper.open_bus = 0;
        return Some(mapper.last_data);
    }
    None
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper235_t {
            cmd: 0,
            unrom_data: 0,
            unrom: 0,
            open_bus: 0,
            last_data: 0,
        };
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        mapper235_sync(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        m.cmd = address;
        m.unrom_data = data;
        m.last_data = data;
        mapper235_sync(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper235_sync(nes);
    }
}
pub unsafe fn nes_mapper235_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M235Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M235Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M235StateReapply);
    NES_OK
}

#[cfg(test)]
mod tests {
    use super::{mapper235_t, nes_mapper_read_prg};

    #[test]
    fn prg_open_bus_consumes_last_data_once() {
        let mut mapper = mapper235_t {
            cmd: 0,
            unrom_data: 0,
            unrom: 0,
            open_bus: 1,
            last_data: 0xa6,
        };

        assert_eq!(nes_mapper_read_prg(&mut mapper, 0x8123), Some(0xa6));
        assert_eq!(mapper.open_bus, 0);
        assert_eq!(nes_mapper_read_prg(&mut mapper, 0x8123), None);
    }
}
