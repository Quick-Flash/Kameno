/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes::nes_mapper_t;

pub const NES_STREAM_ERR_READ: i32 = -3;
pub const NES_STREAM_ERR_SEEK: i32 = -2;
pub const NES_STREAM_ERR_NO_FILE: i32 = -1;
pub const NES_STREAM_OK: i32 = 0;
pub const NES_ERROR: i32 = -(1_i32);
#[inline]
fn nes_prgrom_8k_wrap(nes: &mut nes, mut src: u16) -> u16 {
    let total_8k = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    if total_8k == 0 {
        return 0_u16;
    }
    src %= total_8k;
    src
}
pub(crate) fn nes_load_prgrom_8k(des: u8, mut src: u16, nes: &mut nes) -> i32 {
    src = nes_prgrom_8k_wrap(nes, src);
    let offset = 8192_u32 * u32::from(src);
    let mapped = nes.bus.prg_base + offset;
    if nes.prg_offsets[usize::from(des)] != mapped {
        nes.nes_cpu.fetch_base = 0;
    }
    nes.prg_offsets[usize::from(des)] = mapped;
    if nes.bus.host.is_some() {
        nes.nes_cpu.prg_banks[usize::from(des)] = crate::nes::PrgBank::Unmapped;
    } else {
        nes.nes_cpu.prg_banks[usize::from(des)] = crate::nes::PrgBank::Rom(offset);
    }
    NES_STREAM_OK
}
pub(crate) fn nes_load_prgrom_16k(des: u8, src: u16, nes: &mut nes) -> i32 {
    nes_load_prgrom_8k(des.wrapping_mul(2), src.wrapping_mul(2), nes);
    nes_load_prgrom_8k(
        des.wrapping_mul(2).wrapping_add(1),
        src.wrapping_mul(2).wrapping_add(1),
        nes,
    );
    NES_STREAM_OK
}
pub(crate) fn nes_load_prgrom_32k(_des: u8, src: u16, nes: &mut nes) -> i32 {
    let mut i: u8 = 0_u8;
    while i < 4 {
        nes_load_prgrom_8k(i, src.wrapping_mul(4).wrapping_add(u16::from(i)), nes);
        i = i.wrapping_add(1);
    }
    NES_STREAM_OK
}
pub(crate) fn nes_load_chrrom_1k(des: u8, mut src: u16, nes: &mut nes) -> i32 {
    if nes.nes_rom.chr_rom_size != 0 {
        let total_1k = nes.nes_rom.chr_rom_size.wrapping_mul(8);
        if src >= total_1k {
            src %= total_1k;
        }
    } else {
        src = u16::from(des);
    }
    let offset = 1024_u32 * u32::from(src);
    nes.chr_offsets[usize::from(des)] = nes.bus.chr_base + offset;
    nes.nes_ppu.banks.pattern[usize::from(des)] = if nes.bus.host.is_some() {
        crate::nes::PpuPatternBank::Delegated
    } else {
        crate::nes::PpuPatternBank::Storage
    };
    NES_STREAM_OK
}
pub(crate) fn nes_load_chrrom_4k(des: u8, mut src: u16, nes: &mut nes) -> i32 {
    if des >= 2 {
        return NES_STREAM_ERR_READ;
    }
    if nes.nes_rom.chr_rom_size != 0 {
        let total_4k = nes.nes_rom.chr_rom_size.wrapping_mul(2);
        if total_4k == 0 {
            return NES_STREAM_ERR_READ;
        }
        if src >= total_4k {
            src %= total_4k;
        }
    } else {
        src = u16::from(des);
    }
    let mut i: usize = 0_usize;
    while i < 4_usize {
        let slot = usize::from(des) * 4 + i;
        let offset = (u32::from(src) * 4 + i as u32) * 1024;
        // SAFETY: `des < 2` and `i < 4`, so `slot` is in both eight-entry
        // arrays. Keep guard behavior for invalid mapper requests without
        // adding bounds checks to this hot mapping loop.
        unsafe {
            *nes.chr_offsets.get_unchecked_mut(slot) = nes.bus.chr_base + offset;
            *nes.nes_ppu.banks.pattern.get_unchecked_mut(slot) = if nes.bus.host.is_some() {
                crate::nes::PpuPatternBank::Delegated
            } else {
                crate::nes::PpuPatternBank::Storage
            };
        }
        i = i.wrapping_add(1);
    }
    NES_STREAM_OK
}
pub(crate) fn nes_load_chrrom_8k(des: u8, mut src: u16, nes: &mut nes) -> i32 {
    if nes.nes_rom.chr_rom_size != 0 {
        if src >= nes.nes_rom.chr_rom_size {
            src %= nes.nes_rom.chr_rom_size;
        }
    } else {
        src = u16::from(des);
    }
    let mut i: usize = 0_usize;
    while i < 8_usize {
        let slot = usize::from(des) + i;
        let offset = (u32::from(src) * 8 + i as u32) * 1024;
        nes.chr_offsets[slot] = nes.bus.chr_base + offset;
        nes.nes_ppu.banks.pattern[slot] = if nes.bus.host.is_some() {
            crate::nes::PpuPatternBank::Delegated
        } else {
            crate::nes::PpuPatternBank::Storage
        };
        i = i.wrapping_add(1);
    }
    NES_STREAM_OK
}
pub(crate) unsafe fn nes_mapper_write_ignore(_nes: &mut nes, _write_addr: u16, _data: u8) {}

/// Set callback and enum fields after a mapper state's byte storage is cleared.
///
/// # Safety
/// `destination` must point to a valid, exclusively borrowed `nes_mapper_t`.
pub(crate) unsafe fn nes_mapper_initialize_empty_in_place(destination: *mut nes_mapper_t) {
    // SAFETY: required by caller; mapper storage is valid and exclusive.
    let mapper = unsafe { &mut *destination };
    mapper.mapper_init = None;
    mapper.mapper_deinit = None;
    mapper.mapper_write = None;
    mapper.mapper_sram = None;
    mapper.mapper_read_sram = None;
    mapper.mapper_apu = None;
    mapper.mapper_read_apu = None;
    mapper.mapper_io_write = None;
    mapper.mapper_cpu_clock = None;
    mapper.mapper_vsync = None;
    mapper.mapper_hsync = None;
    mapper.mapper_ppu = None;
    mapper.mapper_render_screen = None;
    mapper.mapper_state_reapply = None;
    mapper.state = crate::mapper_state::MapperState::None;
}

/// Clear mapper registers in place and restore explicit absent callback values.
/// Caller must run existing mapper teardown before resetting active state.
pub(crate) unsafe fn nes_mapper_reset_in_place(mapper: &mut nes_mapper_t) {
    // SAFETY: mapper register aggregates contain only integer fields and arrays;
    // callback options and battery enum are immediately assigned intentional
    // valid values by the helper. No mapper register type has Drop semantics.
    unsafe { core::ptr::write_bytes(mapper, 0, 1) };
    // SAFETY: cleared mapper fields have valid zero representations according
    // to the mapper-state inventory above; callback and enum fields are explicit.
    unsafe { nes_mapper_initialize_empty_in_place(mapper) };
}

pub(crate) unsafe fn nes_load_mapper(nes: &mut nes) -> i32 {
    unsafe {
        if let Some(deinit) = nes.nes_mapper.mapper_deinit.take() {
            // SAFETY: active mapper callback belongs to this initialized context.
            deinit.call(nes);
        }
        // SAFETY: prior mapper teardown ran above; reset is in place and preserves
        // mapper state layout without constructing a large temporary.
        nes_mapper_reset_in_place(&mut nes.nes_mapper);
        nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::Ignore);
        nes.nes_mapper.state.select(nes.nes_rom.mapper_number);
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        init_selected_mapper(nes)
    }
}

/// The mapper modules, and `init_selected_mapper`, from the mapper table.
macro_rules! define_mapper_modules {
    ($(
        $num:literal => $module:ident if ($cfg:meta)
            load [$($load:ident)?]
            state [$($state:tt)*]
        { $($hooks:tt)* }
    ),* $(,)?) => {
        $( #[cfg($cfg)] pub mod $module; )*

        /// Runs the init function of the ROM's mapper, or returns `NES_ERROR`
        /// for a mapper this build doesn't include.
        ///
        /// # Safety
        /// As for `nes_load_mapper`.
        #[inline(always)]
        unsafe fn init_selected_mapper(nes: &mut nes) -> i32 {
            unsafe {
                match nes.nes_rom.mapper_number {
                    $($( #[cfg($cfg)] $num => $module::$load(nes), )?)*
                    _ => NES_ERROR,
                }
            }
        }
    };
}

crate::mappers::with_mappers!(define_mapper_modules);
