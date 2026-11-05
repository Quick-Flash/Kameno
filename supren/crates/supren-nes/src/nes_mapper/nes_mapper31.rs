/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::PrgBank;
use crate::nes::nes;

use crate::nes_mapper::nes_load_chrrom_8k;
#[cfg(not(target_os = "none"))]
use crate::nes_rom::nes_prg_rom_slice_from;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper31_state_t {
    // SAFETY: see above.
    unsafe { s.mapper31() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper31_state_t {
    // SAFETY: see above.
    unsafe { s.mapper31_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper31_state_t {
    pub regs: [u8; 8],
    pub prg_buf: [u8; 32768],
}
unsafe fn mapper31_load_4k(nes: &mut nes, slot: u8, page: u8) {
    {
        #[cfg(not(target_os = "none"))]
        {
            let prg_4k_count = u32::from(nes.nes_rom.prg_rom_size).wrapping_mul(4);
            let idx = u32::from(page) % prg_4k_count;
            let start = usize::from(slot) * 4096;
            let Some(source) = nes_prg_rom_slice_from(
                nes.rom_image.as_deref().unwrap_or(&[]),
                &nes.nes_rom,
                idx.wrapping_mul(4096) as usize,
                4096,
            ) else {
                return;
            };
            let m = state(&mut nes.nes_mapper.state);
            m.regs[usize::from(slot)] = page;
            m.prg_buf[start..start + 4096].copy_from_slice(source);
        }
        #[cfg(target_os = "none")]
        let _ = (nes, slot, page);
    }
}
unsafe fn mapper31_sync_banks(nes: &mut nes) {
    for (bank, source) in nes.nes_cpu.prg_banks.iter_mut().enumerate() {
        *source = PrgBank::Mapper31(bank as u8);
    }
}
pub(crate) unsafe fn mapper31_state_reapply(nes: &mut nes) {
    unsafe {
        let regs = state_ref(&nes.nes_mapper.state).regs;
        for i in 0..8_u8 {
            mapper31_load_4k(nes, i, regs[usize::from(i)]);
        }
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        m.regs = [0; 8];
        m.prg_buf.fill(0);
        let prg_4k_count = u32::from(nes.nes_rom.prg_rom_size).wrapping_mul(4);
        for i in 0..8_u32 {
            let page = prg_4k_count.wrapping_sub(8).wrapping_add(i) % prg_4k_count;
            mapper31_load_4k(nes, i as u8, page as u8);
        }
        mapper31_sync_banks(nes);
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if (0x5000..=0x5fff).contains(&address) {
            let slot = (address & 0x7) as u8;
            mapper31_load_4k(nes, slot, data);
            mapper31_sync_banks(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(_nes: &mut nes, _address: u16, _data: u8) {}
pub unsafe fn nes_mapper31_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M31Init);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M31StateReapply);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M31Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M31ApuWrite);
    0_i32
}
