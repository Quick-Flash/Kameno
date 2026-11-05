/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Mapper hooks as enums instead of function pointers: each slot of
//! `Mapper` names the function a mapper's `init` installed, and
//! `call` dispatches to it directly, so the panic prover can follow the
//! call. Variants are gated like their mapper modules.
//!
//! The variants come from the mapper table in `mappers`: a mapper that
//! installs a new function needs a hook there.

use crate::nes::Machine;

/// One hook enum and its `call`, which matches each variant to its function.
macro_rules! hook_enum {
    // Reads every argument, so a build whose enum is empty has no unused
    // parameters.
    (@read ($($arg:ident),*)) => {
        let _ = ($(&$arg,)*);
    };
    (
        $(#[$doc:meta])*
        enum $name:ident;
        $(#[$fattr:meta])*
        fn ($($param:tt)*) $(-> $ret:ty)? => $args:tt;
        $( $(#[$vattr:meta])* $variant:ident => $f:path, )*
    ) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum $name {
            $( $(#[$vattr])* $variant, )*
        }

        impl $name {
            /// Kept out of line: inlined, each hook site carries a `match`
            /// over every mapper (`docs/ram-code.md`).
            #[inline(never)]
            $(#[$fattr])*
            pub fn call(self, $($param)*) $(-> $ret)? {
                hook_enum!(@read $args);
                match self {
                    $( $(#[$vattr])* Self::$variant => $f $args, )*
                }
            }
        }
    };
}

/// The hook enums, from the mapper table.
macro_rules! define_hooks {
    ($(
        $num:literal => $module:ident if ($cfg:meta)
            load [$($load:ident)?]
            state [$($state:tt)*]
            typed [$($typed:tt)*]
        {
            $( init: $init_v:ident = $init_f:ident, )?
            $( deinit: $deinit_v:ident = $deinit_f:ident, )?
            $( vsync: $vsync_v:ident = $vsync_f:ident, )?
            $( hsync: $hsync_v:ident = $hsync_f:ident, )?
            $( state_reapply: $state_reapply_v:ident = $state_reapply_f:ident, )?
            $( write: $write_v:ident = $write_f:ident, )?
            $( sram: $sram_v:ident = $sram_f:ident, )?
            $( apu: $apu_v:ident = $apu_f:ident, )?
            $( io_write: $io_write_v:ident = $io_write_f:ident, )?
            $( read_sram: $read_sram_v:ident = $read_sram_f:ident, )?
            $( read_apu: $read_apu_v:ident = $read_apu_f:ident, )?
            $( cpu_clock: $cpu_clock_v:ident = $cpu_clock_f:ident, )?
            $( ppu: $ppu_v:ident = $ppu_f:ident, )?
            $( render_screen: $render_screen_v:ident = $render_screen_f:ident, )?
        }
    ),* $(,)?) => {
        hook_enum! {
            /// What `Mapper::mapper_init` runs.
            enum InitHook;
            fn (nes: &mut Machine) => (nes);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_init,
            $($( #[cfg($cfg)] $init_v => crate::nes_mapper::$module::$init_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_deinit` runs.
            enum DeinitHook;
            fn (nes: &mut Machine) => (nes);
            // Counts teardown calls in `instance` tests.
            #[cfg(test)]
            TestCount => crate::instance::tests::count_mapper_deinit,
            // A typed mapper (`typed` in the table): its hook method runs.
            #[cfg(feature = "mapper-all")]
            Typed => crate::mapper_state::typed_deinit,
            $($( #[cfg($cfg)] $deinit_v => crate::nes_mapper::$module::$deinit_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_vsync` runs.
            enum VsyncHook;
            fn (nes: &mut Machine) => (nes);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_vsync,
            $($( #[cfg($cfg)] $vsync_v => crate::nes_mapper::$module::$vsync_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_hsync` runs.
            enum HsyncHook;
            fn (nes: &mut Machine) => (nes);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_hsync,
            $($( #[cfg($cfg)] $hsync_v => crate::nes_mapper::$module::$hsync_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_state_reapply` runs.
            enum StateReapplyHook;
            fn (nes: &mut Machine) => (nes);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_state_reapply,
            $($( #[cfg($cfg)] $state_reapply_v => crate::nes_mapper::$module::$state_reapply_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_write` runs.
            enum WriteHook;
            fn (nes: &mut Machine, address: u16, data: u8) => (nes, address, data);
            Ignore => crate::nes_mapper::nes_mapper_write_ignore,
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_write,
            $($( #[cfg($cfg)] $write_v => crate::nes_mapper::$module::$write_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_sram` runs.
            enum SramHook;
            fn (nes: &mut Machine, address: u16, data: u8) => (nes, address, data);
            // A typed mapper (`typed` in the table): its hook method runs.
            #[cfg(feature = "mapper-all")]
            Typed => crate::mapper_state::typed_sram,
            $($( #[cfg($cfg)] $sram_v => crate::nes_mapper::$module::$sram_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_apu` runs.
            enum ApuHook;
            fn (nes: &mut Machine, address: u16, data: u8) => (nes, address, data);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_apu,
            $($( #[cfg($cfg)] $apu_v => crate::nes_mapper::$module::$apu_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_io_write` runs.
            enum IoWriteHook;
            fn (nes: &mut Machine, address: u16, data: u8) => (nes, address, data);
            // A typed mapper (`typed` in the table): its hook method runs.
            #[cfg(feature = "mapper-all")]
            Typed => crate::mapper_state::typed_io_write,
            $($( #[cfg($cfg)] $io_write_v => crate::nes_mapper::$module::$io_write_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_read_sram` runs.
            enum ReadSramHook;
            fn (nes: &mut Machine, address: u16) -> u8 => (nes, address);
            // A typed mapper (`typed` in the table): its hook method runs.
            #[cfg(feature = "mapper-all")]
            Typed => crate::mapper_state::typed_read_sram,
            $($( #[cfg($cfg)] $read_sram_v => crate::nes_mapper::$module::$read_sram_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_read_apu` runs.
            enum ReadApuHook;
            fn (nes: &mut Machine, address: u16) -> u8 => (nes, address);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_read_apu,
            $($( #[cfg($cfg)] $read_apu_v => crate::nes_mapper::$module::$read_apu_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_cpu_clock` runs.
            enum CpuClockHook;
            fn (nes: &mut Machine, address: u16) => (nes, address);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_cpu_clock,
            $($( #[cfg($cfg)] $cpu_clock_v => crate::nes_mapper::$module::$cpu_clock_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_ppu` runs.
            enum PpuHook;
            // Runs on every tile fetch for boards that watch the PPU bus (MMC2/MMC4,
            // MMC3's A12); small enough for the NES RAM image.
            #[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.hooks.ppu"))]
            fn (nes: &mut Machine, address: u16) => (nes, address);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_ppu,
            $($( #[cfg($cfg)] $ppu_v => crate::nes_mapper::$module::$ppu_f, )?)*
        }
        hook_enum! {
            /// What `Mapper::mapper_render_screen` runs.
            enum RenderScreenHook;
            fn (nes: &mut Machine, line: u8) => (nes, line);
            // A typed mapper (`typed` in the table): its hook method runs.
            Typed => crate::mapper_state::typed_render_screen,
            $($( #[cfg($cfg)] $render_screen_v => crate::nes_mapper::$module::$render_screen_f, )?)*
        }
    };
}

crate::mappers::with_mappers!(define_hooks);
