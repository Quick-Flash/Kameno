/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The active mapper's state. Only one mapper runs at a time, so their
//! registers and on-cartridge memory share one enum: the context costs the
//! largest mapper, not the sum of all of them.
//!
//! Loading a mapper selects its variant (`MapperState::select`); its code
//! then reaches the state through its accessor. Calling an accessor while
//! another mapper is selected is undefined behavior, which debug builds
//! catch.

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

/// `MapperState`, `select`, the typed mappers' hook methods and the
/// accessors of the others, from the mapper table.
macro_rules! define_mapper_state {
    ($(
        $num:literal => $module:ident if ($cfg:meta)
            load [$($load:ident)?]
            state [$($variant:ident($state:ident) $accessor:ident $($accessor_ref:ident)?)?]
            typed [$($typed:ident)?]
        { $($hooks:tt)* }
    ),* $(,)?) => {
        /// One variant per mapper that keeps state, gated like its module.
        #[derive(Clone, Copy)]
        pub enum MapperState {
            /// No mapper selected, or one without state.
            None,
            $($( #[cfg($cfg)] $variant(crate::nes_mapper::$module::$state), )?)*
            $($( #[cfg($cfg)] $typed(crate::nes_mapper::$module::$typed), )?)*
        }

        impl MapperState {
            /// Selects mapper `number`'s state, all zero as on power-up, or `None`
            /// for a mapper without state. Each arm writes straight into `self`, so
            /// no state (up to 64 KiB) passes through a temporary.
            pub(crate) fn select(&mut self, number: u16) {
                match number {
                    $($( #[cfg($cfg)] $num => *self = Self::$variant(unsafe { Self::zeroed() }), )?)*
                    $($( #[cfg($cfg)] $num => *self = Self::$typed(unsafe { Self::zeroed() }), )?)*
                    _ => *self = Self::None,
                }
            }


            /// Runs the `init` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn init(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::init(mapper, view), )?)*
                    _ => {},
                }
            }

            /// Runs the `vsync` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn vsync(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::vsync(mapper, view), )?)*
                    _ => {},
                }
            }

            /// Runs the `hsync` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn hsync(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::hsync(mapper, view), )?)*
                    _ => {},
                }
            }

            /// Runs the `state_reapply` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn state_reapply(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::state_reapply(mapper, view), )?)*
                    _ => {},
                }
            }

            /// Runs the `write` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn write(&mut self, view: &mut MapperView<'_>, address: u16, data: u8) {
                let _ = (&view, address, data);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::write(mapper, view, address, data), )?)*
                    _ => {},
                }
            }

            /// Runs the `apu` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn apu(&mut self, view: &mut MapperView<'_>, address: u16, data: u8) {
                let _ = (&view, address, data);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::apu(mapper, view, address, data), )?)*
                    _ => {},
                }
            }

            /// Runs the `read_apu` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn read_apu(&mut self, view: &mut MapperView<'_>, address: u16) -> u8 {
                let _ = (&view, address);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::read_apu(mapper, view, address), )?)*
                    _ => 0,
                }
            }

            /// Runs the `cpu_clock` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn cpu_clock(&mut self, view: &mut MapperView<'_>, cycles: u16) {
                let _ = (&view, cycles);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::cpu_clock(mapper, view, cycles), )?)*
                    _ => {},
                }
            }

            /// Runs the `sram` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn sram(&mut self, view: &mut MapperView<'_>, address: u16, data: u8) {
                let _ = (&view, address, data);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::sram(mapper, view, address, data), )?)*
                    _ => {},
                }
            }

            /// Runs the `read_sram` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn read_sram(&mut self, view: &mut MapperView<'_>, address: u16) -> u8 {
                let _ = (&view, address);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::read_sram(mapper, view, address), )?)*
                    _ => 0,
                }
            }

            /// Runs the `ppu` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn ppu(&mut self, view: &mut MapperView<'_>, address: u16) {
                let _ = (&view, address);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::ppu(mapper, view, address), )?)*
                    _ => {},
                }
            }

            /// Runs the `deinit` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn deinit(&mut self, view: &mut MapperView<'_>) {
                let _ = (&view);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::deinit(mapper, view), )?)*
                    _ => {},
                }
            }

            /// Runs the `io_write` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            #[cfg(feature = "mapper-all")]
            pub(crate) fn io_write(&mut self, view: &mut MapperView<'_>, address: u16, data: u8) {
                let _ = (&view, address, data);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::io_write(mapper, view, address, data), )?)*
                    _ => {},
                }
            }

            /// Runs the `render_screen` hook of the active typed mapper; nothing for a
            /// legacy mapper (its hook enum runs instead).
            #[inline]
            pub(crate) fn render_screen(&mut self, view: &mut MapperView<'_>, mode: u8) {
                let _ = (&view, mode);
                match self {
                    $($( #[cfg($cfg)] Self::$typed(mapper) => MapperHooks::render_screen(mapper, view, mode), )?)*
                    _ => {},
                }
            }

            $($(
                #[cfg($cfg)]
                #[doc = concat!("Mapper ", stringify!($num), "'s state.")]
                ///
                /// # Safety
                #[doc = concat!("Mapper ", stringify!($num), " is selected.")]
                #[inline(always)]
                pub(crate) unsafe fn $accessor(&mut self) -> &mut crate::nes_mapper::$module::$state {
                    match self {
                        Self::$variant(state) => state,
                        // SAFETY: per the caller.
                        _ => unsafe { core::hint::unreachable_unchecked() },
                    }
                }

                $(
                    #[cfg($cfg)]
                    #[doc = concat!("Mapper ", stringify!($num), "'s state.")]
                    ///
                    /// # Safety
                    #[doc = concat!("Mapper ", stringify!($num), " is selected.")]
                    #[inline(always)]
                    pub(crate) unsafe fn $accessor_ref(&self) -> &crate::nes_mapper::$module::$state {
                        match self {
                            Self::$variant(state) => state,
                            // SAFETY: per the caller.
                            _ => unsafe { core::hint::unreachable_unchecked() },
                        }
                    }
                )?
            )?)*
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

    /// A mapper's state with every byte zero, as on power-up.
    ///
    /// # Safety
    /// `T` is a mapper state: integers and arrays of them only, for which
    /// zero bytes are a valid value.
    #[inline(always)]
    const unsafe fn zeroed<T: Copy>() -> T {
        unsafe { core::mem::zeroed() }
    }
}

// The bodies of the hook enums' `Typed` variants: split the machine, then run
// the hook method of the active typed mapper. The hook enum's out-of-line
// `call` is the dispatch point; these inline into it.

#[inline]
pub(crate) fn typed_init(nes: &mut Machine) {
    let (state, mut view) = nes.mapper_parts();
    state.init(&mut view);
}

#[inline]
pub(crate) fn typed_vsync(nes: &mut Machine) {
    let (state, mut view) = nes.mapper_parts();
    state.vsync(&mut view);
}

#[inline]
pub(crate) fn typed_hsync(nes: &mut Machine) {
    let (state, mut view) = nes.mapper_parts();
    state.hsync(&mut view);
}

#[inline]
pub(crate) fn typed_state_reapply(nes: &mut Machine) {
    let (state, mut view) = nes.mapper_parts();
    state.state_reapply(&mut view);
}

#[inline]
pub(crate) fn typed_write(nes: &mut Machine, address: u16, data: u8) {
    let (state, mut view) = nes.mapper_parts();
    state.write(&mut view, address, data);
}

#[inline]
pub(crate) fn typed_apu(nes: &mut Machine, address: u16, data: u8) {
    let (state, mut view) = nes.mapper_parts();
    state.apu(&mut view, address, data);
}

#[inline]
pub(crate) fn typed_read_apu(nes: &mut Machine, address: u16) -> u8 {
    let (state, mut view) = nes.mapper_parts();
    state.read_apu(&mut view, address)
}

#[inline]
pub(crate) fn typed_cpu_clock(nes: &mut Machine, cycles: u16) {
    let (state, mut view) = nes.mapper_parts();
    state.cpu_clock(&mut view, cycles);
}

#[inline]
pub(crate) fn typed_render_screen(nes: &mut Machine, mode: u8) {
    let (state, mut view) = nes.mapper_parts();
    state.render_screen(&mut view, mode);
}

#[inline]
#[cfg(feature = "mapper-all")]
pub(crate) fn typed_sram(nes: &mut Machine, address: u16, data: u8) {
    let (state, mut view) = nes.mapper_parts();
    state.sram(&mut view, address, data);
}

#[inline]
#[cfg(feature = "mapper-all")]
pub(crate) fn typed_read_sram(nes: &mut Machine, address: u16) -> u8 {
    let (state, mut view) = nes.mapper_parts();
    state.read_sram(&mut view, address)
}

#[inline]
pub(crate) fn typed_ppu(nes: &mut Machine, address: u16) {
    let (state, mut view) = nes.mapper_parts();
    state.ppu(&mut view, address);
}

#[inline]
#[cfg(feature = "mapper-all")]
pub(crate) fn typed_deinit(nes: &mut Machine) {
    let (state, mut view) = nes.mapper_parts();
    state.deinit(&mut view);
}

#[inline]
#[cfg(feature = "mapper-all")]
pub(crate) fn typed_io_write(nes: &mut Machine, address: u16, data: u8) {
    let (state, mut view) = nes.mapper_parts();
    state.io_write(&mut view, address, data);
}
