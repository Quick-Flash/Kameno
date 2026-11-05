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

/// `MapperState`, `select` and the accessors, from the mapper table.
macro_rules! define_mapper_state {
    ($(
        $num:literal => $module:ident if ($cfg:meta)
            load [$($load:ident)?]
            state [$($variant:ident($state:ident) $accessor:ident $($accessor_ref:ident)?)?]
        { $($hooks:tt)* }
    ),* $(,)?) => {
        /// One variant per mapper that keeps state, gated like its module.
        #[derive(Clone, Copy)]
        pub enum MapperState {
            /// No mapper selected, or one without state.
            None,
            $($( #[cfg($cfg)] $variant(crate::nes_mapper::$module::$state), )?)*
        }

        impl MapperState {
            /// Selects mapper `number`'s state, all zero as on power-up, or `None`
            /// for a mapper without state. Each arm writes straight into `self`, so
            /// no state (up to 64 KiB) passes through a temporary.
            pub(crate) fn select(&mut self, number: u16) {
                match number {
                    $($( #[cfg($cfg)] $num => *self = Self::$variant(unsafe { Self::zeroed() }), )?)*
                    _ => *self = Self::None,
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
    #[cfg(all(feature = "mapper-all", not(target_os = "none")))]
    pub(crate) fn mapper31_prg_buf(&self) -> &[u8] {
        match self {
            Self::Mapper31(state) => &state.prg_buf,
            _ => &[],
        }
    }

    /// The active mapper's on-cartridge CHR RAM, if it has its own.
    #[cfg(feature = "mapper-all")]
    pub(crate) fn chr_ram(&self) -> Option<&[u8]> {
        match self {
            Self::Mapper6(state) => Some(&state.chr_ram),
            Self::Mapper1(state) => Some(&state.chr_ram),
            Self::Mapper245(state) => Some(&state.chr_ram),
            Self::Mapper13(state) => Some(&state.chr_ram),
            Self::Mapper74(state) => Some(&state.chr_ram),
            Self::Mapper30(state) => Some(&state.chr_ram),
            Self::Mapper253(state) => Some(&state.chr_ram),
            Self::Mapper165(state) => Some(&state.chr_ram),
            Self::Mapper192(state) => Some(&state.chr_ram),
            Self::Mapper195(state) => Some(&state.chr_ram),
            Self::Mapper199(state) => Some(&state.chr_ram),
            Self::Mapper96(state) => Some(&state.chr_ram),
            Self::Mapper119(state) => Some(&state.chr_ram),
            #[cfg(not(target_os = "none"))]
            Self::Mapper176(state) => Some(&state.wram),
            Self::Mapper191(state) => Some(&state.chr_ram),
            Self::Mapper77(state) => Some(&state.chr_ram),
            Self::Mapper85(state) => Some(&state.chr_ram),
            Self::Mapper163(state) => Some(&state.chr_ram),
            Self::Mapper254(state) => Some(&state.chr_ram),
            _ => None,
        }
    }

    /// [`MapperState::chr_ram`], writable.
    #[cfg(feature = "mapper-all")]
    pub(crate) fn chr_ram_mut(&mut self) -> Option<&mut [u8]> {
        match self {
            Self::Mapper6(state) => Some(&mut state.chr_ram),
            Self::Mapper1(state) => Some(&mut state.chr_ram),
            Self::Mapper245(state) => Some(&mut state.chr_ram),
            Self::Mapper13(state) => Some(&mut state.chr_ram),
            Self::Mapper74(state) => Some(&mut state.chr_ram),
            Self::Mapper30(state) => Some(&mut state.chr_ram),
            Self::Mapper253(state) => Some(&mut state.chr_ram),
            Self::Mapper165(state) => Some(&mut state.chr_ram),
            Self::Mapper192(state) => Some(&mut state.chr_ram),
            Self::Mapper195(state) => Some(&mut state.chr_ram),
            Self::Mapper199(state) => Some(&mut state.chr_ram),
            Self::Mapper96(state) => Some(&mut state.chr_ram),
            Self::Mapper119(state) => Some(&mut state.chr_ram),
            #[cfg(not(target_os = "none"))]
            Self::Mapper176(state) => Some(&mut state.wram),
            Self::Mapper191(state) => Some(&mut state.chr_ram),
            Self::Mapper77(state) => Some(&mut state.chr_ram),
            Self::Mapper85(state) => Some(&mut state.chr_ram),
            Self::Mapper163(state) => Some(&mut state.chr_ram),
            Self::Mapper254(state) => Some(&mut state.chr_ram),
            _ => None,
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
