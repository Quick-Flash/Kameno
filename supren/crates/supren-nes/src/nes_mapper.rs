/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes::Mapper;

pub const NES_STREAM_ERR_READ: i32 = -3;
pub const NES_STREAM_ERR_SEEK: i32 = -2;
pub const NES_STREAM_ERR_NO_FILE: i32 = -1;
pub const NES_STREAM_OK: i32 = 0;
pub const NES_ERROR: i32 = -(1_i32);
#[cfg(any(feature = "mapper-all", test))]
pub(crate) fn nes_load_prgrom_8k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_prgrom_8k(des, src)
}
#[cfg(any(feature = "mapper-all", test))]
pub(crate) fn nes_load_prgrom_16k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_prgrom_16k(des, src)
}
#[cfg(any(feature = "mapper-all", test))]
pub(crate) fn nes_load_prgrom_32k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_prgrom_32k(des, src)
}
#[cfg(any(feature = "mapper-all", test))]
pub(crate) fn nes_load_chrrom_1k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_chrrom_1k(des, src)
}
#[cfg(any(feature = "mapper-all", test))]
pub(crate) fn nes_load_chrrom_4k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_chrrom_4k(des, src)
}
pub(crate) fn nes_load_chrrom_8k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_chrrom_8k(des, src)
}
pub(crate) fn nes_mapper_write_ignore(_nes: &mut Machine, _write_addr: u16, _data: u8) {}

/// Set callback and enum fields after a mapper state's byte storage is cleared.
///
/// # Safety
/// `destination` must point to a valid, exclusively borrowed `Mapper`.
pub(crate) unsafe fn nes_mapper_initialize_empty_in_place(destination: *mut Mapper) {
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
pub(crate) unsafe fn nes_mapper_reset_in_place(mapper: &mut Mapper) {
    // SAFETY: mapper register aggregates contain only integer fields and arrays;
    // callback options and battery enum are immediately assigned intentional
    // valid values by the helper. No mapper register type has Drop semantics.
    unsafe { core::ptr::write_bytes(mapper, 0, 1) };
    // SAFETY: cleared mapper fields have valid zero representations according
    // to the mapper-state inventory above; callback and enum fields are explicit.
    unsafe { nes_mapper_initialize_empty_in_place(mapper) };
}

pub(crate) fn nes_load_mapper(nes: &mut Machine) -> i32 {
    if let Some(deinit) = nes.mapper.mapper_deinit.take() {
        deinit.call(nes);
    }
    // SAFETY: prior mapper teardown ran above; reset is in place and preserves
    // mapper state layout without constructing a large temporary.
    unsafe { nes_mapper_reset_in_place(&mut nes.mapper) };
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Ignore);
    nes.mapper.state.select(nes.rom.mapper_number);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
    init_selected_mapper(nes)
}

/// The mapper modules, and `init_selected_mapper`, from the mapper table.
macro_rules! define_mapper_modules {
    ($(
        $num:literal => $module:ident if ($cfg:meta)
            load [$($load:ident)?]
            state [$($state:tt)*]
            typed [$($typed:tt)*]
        { $($hooks:tt)* }
    ),* $(,)?) => {
        $( #[cfg($cfg)] pub mod $module; )*

        /// Runs the init function of the ROM's mapper, or returns `NES_ERROR`
        /// for a mapper this build doesn't include.
        #[inline(always)]
        fn init_selected_mapper(nes: &mut Machine) -> i32 {
            match nes.rom.mapper_number {
                $($( #[cfg($cfg)] $num => $module::$load(nes), )?)*
                _ => NES_ERROR,
            }
        }
    };
}

crate::mappers::with_mappers!(define_mapper_modules);
