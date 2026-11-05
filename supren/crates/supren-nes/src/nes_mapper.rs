/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::MapperLinks;
#[cfg(test)]
use crate::nes::Machine;
use crate::nes::{Cartridge, Mapper};

pub const NES_STREAM_ERR_READ: i32 = -3;
pub const NES_STREAM_ERR_SEEK: i32 = -2;
pub const NES_STREAM_ERR_NO_FILE: i32 = -1;
pub const NES_STREAM_OK: i32 = 0;
pub const NES_ERROR: i32 = -(1_i32);
pub const NES_OK: i32 = 0;
#[cfg(test)]
pub(crate) fn nes_load_prgrom_8k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_prgrom_8k(des, src)
}
#[cfg(test)]
pub(crate) fn nes_load_prgrom_16k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_prgrom_16k(des, src)
}
#[cfg(test)]
pub(crate) fn nes_load_prgrom_32k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_prgrom_32k(des, src)
}
#[cfg(test)]
pub(crate) fn nes_load_chrrom_1k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_chrrom_1k(des, src)
}
#[cfg(test)]
pub(crate) fn nes_load_chrrom_4k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_chrrom_4k(des, src)
}
#[cfg(test)]
pub(crate) fn nes_load_chrrom_8k(des: u8, src: u16, nes: &mut Machine) -> i32 {
    nes.mapper_parts().1.load_chrrom_8k(des, src)
}

/// Set the fields that aren't zero after a mapper's byte storage is cleared:
/// no mapper selected, and an empty PPU tile range so the PPU hook is never
/// called until a mapper sets one.
///
/// # Safety
/// `destination` must point to a valid, exclusively borrowed `Mapper`.
pub(crate) unsafe fn nes_mapper_initialize_empty_in_place(destination: *mut Mapper) {
    // SAFETY: required by caller; mapper storage is valid and exclusive.
    let mapper = unsafe { &mut *destination };
    mapper.mapper_ppu_tile_min = u8::MAX;
    mapper.mapper_ppu_tile_max = 0;
    mapper.state = crate::mapper_state::MapperState::None;
}

/// Clear mapper registers in place and restore the explicit non-zero fields.
/// Caller must run existing mapper teardown before resetting active state.
pub(crate) unsafe fn nes_mapper_reset_in_place(mapper: &mut Mapper) {
    // SAFETY: mapper register aggregates contain only integer fields and
    // arrays, and no mapper register type has Drop semantics; zero bytes are a
    // valid `Mapper`, and the helper sets the fields that must not be zero.
    unsafe { core::ptr::write_bytes(mapper, 0, 1) };
    // SAFETY: `mapper` is valid and exclusively borrowed.
    unsafe { nes_mapper_initialize_empty_in_place(mapper) };
}

pub(crate) fn nes_load_mapper(cart: &mut Cartridge, links: MapperLinks<'_>) -> i32 {
    #[cfg(any(feature = "mapper-all", test))]
    let links = {
        let mut links = links;
        cart.mapper_deinit(links.reborrow());
        links
    };
    // SAFETY: prior mapper teardown ran above; reset is in place and preserves
    // mapper state layout without constructing a large temporary.
    unsafe { nes_mapper_reset_in_place(&mut cart.mapper) };
    cart.mapper.state.select(cart.rom.mapper_number);
    cart.mapper_parts(links).1.load_chrrom_8k(0_u8, 0_u16);
    init_selected_mapper(cart.rom.mapper_number, &mut cart.mapper)
}

/// What `nes_load_mapper` does for a table entry's load clause.
macro_rules! load_mapper {
    ($mapper:ident, $module:ident, loads) => {
        NES_OK
    };
    ($mapper:ident, $module:ident, loads_with($setup:ident)) => {
        $module::$setup($mapper)
    };
    ($mapper:ident, $module:ident, unloadable) => {
        NES_ERROR
    };
}

/// The mapper modules, and `init_selected_mapper`, from the mapper table.
macro_rules! define_mapper_modules {
    ($(
        $num:literal => $module:ident :: $ty:ident if ($cfg:meta) $load:ident $(($setup:ident))?
    ),* $(,)?) => {
        $( #[cfg($cfg)] pub mod $module; )*

        /// Runs the setup of the ROM's mapper, or returns `NES_ERROR` for a
        /// mapper this build doesn't include.
        #[inline(always)]
        fn init_selected_mapper(mapper_number: u16, mapper: &mut Mapper) -> i32 {
            match mapper_number {
                $( #[cfg($cfg)] $num => load_mapper!(mapper, $module, $load $(($setup))?), )*
                _ => NES_ERROR,
            }
        }
    };
}

crate::mappers::with_mappers!(define_mapper_modules);
