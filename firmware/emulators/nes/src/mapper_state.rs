/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The active mapper. Only one mapper runs at a time, so the mapper types
//! share one enum: the context costs the largest mapper, not the sum of all
//! of them. Loading a mapper selects its variant (`MapperState::select`), zero
//! as on power-up, in place (the variants are up to 32 KB); `Machine::mapper_*` dispatch a hook to the active type.
//! Design: `docs/emulators/nes-mappers.md`.

use crate::mapper_view::{MapperHooks, MapperView};

/// A mapper type whose all-zero bytes are its power-on value.
///
/// # Safety
/// Only integers and arrays of them, no references, enums or `Drop`.
unsafe trait ZeroValid: Copy {}

/// A mapper's state with every byte zero, as on power-up. The one place the
/// mapper types are built: they are too large for field-by-field constructors
/// to be worth 200 of them, and `MapperState::select` writes the result
/// straight into its variant.
#[inline(always)]
fn zeroed<T: ZeroValid>() -> T {
    // SAFETY: `ZeroValid` promises zero bytes are a valid `T`.
    unsafe { core::mem::zeroed() }
}

/// `MapperState`, `select` and one dispatch method per hook, from the mapper
/// table.
macro_rules! define_mapper_state {
    ($(
        $num:literal => $module:ident :: $ty:ident if ($cfg:meta) $load:ident $(($setup:ident))?
    ),* $(,)?) => {
        /// One variant per mapper, gated like its module.
        #[derive(Clone, Copy)]
        pub enum MapperState {
            /// No mapper selected.
            None,
            $( #[cfg($cfg)] $ty(crate::nes_mapper::$module::$ty), )*
        }

        // SAFETY: every mapper type is `Copy` and holds only integers and
        // arrays of them, so zero bytes are a valid power-on value.
        $( #[cfg($cfg)] unsafe impl ZeroValid for crate::nes_mapper::$module::$ty {} )*

        impl MapperState {
            /// Selects mapper `number`, all zero as on power-up, or `None` for
            /// a number this build doesn't include. One assignment lets all
            /// arms share a destination instead of reserving a 32 KB
            /// temporary per mapper.
            pub(crate) fn select(&mut self, number: u16) {
                *self = match number {
                    $( #[cfg($cfg)] $num => Self::$ty(zeroed()), )*
                    _ => Self::None,
                };
            }

            /// Runs the `init` hook of the active mapper.
            #[inline]
            pub(crate) fn init(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::init(mapper, view), )*
                    _ => {},
                }
            }

            /// Runs the `vsync` hook of the active mapper.
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn vsync(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::vsync(mapper, view), )*
                    _ => {},
                }
            }

            /// Runs the `hsync` hook of the active mapper.
            #[inline]
            pub(crate) fn hsync(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::hsync(mapper, view), )*
                    _ => {},
                }
            }

            /// Runs the `state_reapply` hook of the active mapper.
            #[inline]
            #[cfg(test)]
            pub(crate) fn state_reapply(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::state_reapply(mapper, view), )*
                    _ => {},
                }
            }

            /// Runs the `write` hook of the active mapper.
            #[inline]
            pub(crate) fn write(&mut self, view: &mut MapperView<'_>, address: u16, data: u8) {
                let _ = (&view, address, data);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::write(mapper, view, address, data), )*
                    _ => {},
                }
            }

            /// Runs the `apu` hook of the active mapper.
            #[inline]
            pub(crate) fn apu(&mut self, view: &mut MapperView<'_>, address: u16, data: u8) {
                let _ = (&view, address, data);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::apu(mapper, view, address, data), )*
                    _ => {},
                }
            }

            /// Runs the `read_apu` hook of the active mapper.
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn read_apu(&mut self, view: &mut MapperView<'_>, address: u16) -> u8 {
                let _ = (&view, address);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::read_apu(mapper, view, address), )*
                    _ => 0,
                }
            }

            /// Runs the `cpu_clock` hook of the active mapper.
            #[inline]
            pub(crate) fn cpu_clock(&mut self, view: &mut MapperView<'_>, cycles: u16) {
                let _ = (&view, cycles);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::cpu_clock(mapper, view, cycles), )*
                    _ => {},
                }
            }

            /// Runs the `render_screen` hook of the active mapper.
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn render_screen(&mut self, view: &mut MapperView<'_>, mode: u8) {
                let _ = (&view, mode);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::render_screen(mapper, view, mode), )*
                    _ => {},
                }
            }

            /// Runs the `deinit` hook of the active mapper.
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn deinit(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::deinit(mapper, view), )*
                    _ => {},
                }
            }

            /// Runs the `io_write` hook of the active mapper.
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn io_write(&mut self, view: &mut MapperView<'_>, address: u16, data: u8) {
                let _ = (&view, address, data);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::io_write(mapper, view, address, data), )*
                    _ => {},
                }
            }

            /// Runs the `sram` hook of the active mapper.
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn sram(&mut self, view: &mut MapperView<'_>, address: u16, data: u8) {
                let _ = (&view, address, data);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::sram(mapper, view, address, data), )*
                    _ => {},
                }
            }

            /// Runs the `read_sram` hook of the active mapper.
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn read_sram(&mut self, view: &mut MapperView<'_>, address: u16) -> Option<u8> {
                let _ = (&view, address);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => if <crate::nes_mapper::$module::$ty as MapperHooks>::READS_SRAM { Some(MapperHooks::read_sram(mapper, view, address)) } else { None }, )*
                    _ => None,
                }
            }

            /// Runs the `ppu` hook of the active mapper.
            #[inline]
            pub(crate) fn ppu(&mut self, view: &mut MapperView<'_>, address: u16) {
                let _ = (&view, address);
                match self {
                    $( #[cfg($cfg)] Self::$ty(mapper) => MapperHooks::ppu(mapper, view, address), )*
                    _ => {},
                }
            }

        }
    };
}

crate::mappers::with_mappers!(define_mapper_state);

impl MapperState {
    /// Mapper 31's PRG buffer; empty while another mapper is selected.
    #[cfg(all(test, feature = "mapper-all"))]
    pub(crate) fn mapper31_prg_buf(&self) -> &[u8] {
        match self {
            Self::Mapper31(state) => &state.prg_buf,
            _ => &[],
        }
    }
}
