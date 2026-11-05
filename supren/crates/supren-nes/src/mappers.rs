/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Every NES mapper, listed once. `nes_mapper` declares the modules and the
//! loader, `hooks` the hook enums and `mapper_state` the state enum, each by
//! passing its own macro to [`with_mappers`].
//!
//! An entry is a mapper number, its module and the `cfg` predicate that
//! gates it, then:
//!
//! - `load [f]`: the module's init function `nes_load_mapper` runs for that
//!   number (empty for a module that isn't loaded by number);
//! - `state [Variant(Type) accessor [accessor_ref]]`: its `MapperState`
//!   variant, state type in the module, and accessors (empty for none; the
//!   shared accessor is omitted for a mapper that never reads its state);
//! - `typed [Type]`: the mapper is a type (module `Type`) that owns its
//!   registers and implements its hooks as methods (`mapper_view`); it has
//!   its own `MapperState` variant and no `state` accessors or hook list
//!   (empty for a mapper not yet converted, see `docs/emulators/nes-mappers.md`);
//! - in braces, each hook a not yet converted mapper installs, as `slot: Variant = function`,
//!   with the function in the mapper's module. Slots appear in this order:
//!   `init, deinit, vsync, hsync, state_reapply, write, sram, apu, io_write,
//!   read_sram, read_apu, cpu_clock, ppu, render_screen`.
//!
//! Adding a mapper is one entry here.

/// Expands `$callback! { <every mapper entry> }`.
macro_rules! with_mappers {
    ($callback:ident) => {
        $callback! {
            0 => nes_mapper0 if (any(feature = "mapper-all", feature = "mapper0"))
                load [nes_mapper0_init]
                state []
                typed []
            {
                init: M0Init = nes_mapper_init,
                write: M0Write = nes_mapper_write,
            },
            1 => nes_mapper1 if (any(feature = "mapper-all", feature = "mapper1"))
                load [nes_mapper1_init]
                state []
                typed [Mapper1]
            {},
            2 => nes_mapper2 if (any(feature = "mapper-all", feature = "mapper2"))
                load [nes_mapper2_init]
                state []
                typed []
            {
                init: M2Init = nes_mapper_init,
                write: M2Write = nes_mapper_write,
            },
            3 => nes_mapper3 if (any(feature = "mapper-all", feature = "mapper3"))
                load [nes_mapper3_init]
                state []
                typed []
            {
                init: M3Init = nes_mapper_init,
                write: M3Write = nes_mapper_write,
            },
            4 => nes_mapper4 if (any(feature = "mapper-all", feature = "mapper4"))
                load [nes_mapper4_init]
                state []
                typed [Mapper4]
            {},
            5 => nes_mapper5 if (feature = "mapper-all")
                load [nes_mapper5_init]
                state []
                typed [Mapper5]
            {},
            6 => nes_mapper6 if (feature = "mapper-all")
                load [nes_mapper6_init]
                state [Mapper6(Mapper6Registers) mapper6 mapper6_ref]
                typed []
            {
                init: M6Init = nes_mapper_init,
                state_reapply: M6StateReapply = mapper6_state_reapply,
                write: M6Write = nes_mapper_write,
                apu: M6Apu = nes_mapper_apu,
                cpu_clock: M6CpuClock = nes_mapper_cpu_clock,
            },
            7 => nes_mapper7 if (any(feature = "mapper-all", feature = "mapper7"))
                load [nes_mapper7_init]
                state []
                typed []
            {
                init: M7Init = nes_mapper_init,
                write: M7Write = nes_mapper_write,
            },
            8 => nes_mapper8 if (feature = "mapper-all")
                load [nes_mapper8_init]
                state []
                typed []
            {
                init: M8Init = nes_mapper_init,
                write: M8Write = nes_mapper_write,
            },
            9 => nes_mapper9 if (any(feature = "mapper-all", feature = "mapper9"))
                load [nes_mapper9_init]
                state [Mapper9(Mapper9Registers) mapper9 mapper9_ref]
                typed []
            {
                init: M9Init = nes_mapper_init,
                write: M9Write = nes_mapper_write,
                ppu: M9Ppu = nes_mapper_ppu,
            },
            10 => nes_mapper10 if (feature = "mapper-all")
                load [nes_mapper10_init]
                state [Mapper10(Mapper10) mapper10 mapper10_ref]
                typed []
            {
                init: M10Init = nes_mapper_init,
                write: M10Write = nes_mapper_write,
                ppu: M10Ppu = nes_mapper_ppu,
            },
            11 => nes_mapper11 if (feature = "mapper-all")
                load [nes_mapper11_init]
                state []
                typed []
            {
                init: M11Init = nes_mapper_init,
                write: M11Write = nes_mapper_write,
            },
            12 => nes_mapper12 if (feature = "mapper-all")
                load [nes_mapper12_init]
                state [Mapper12(Mapper12) mapper12 mapper12_ref]
                typed []
            {
                init: M12Init = nes_mapper_init,
                hsync: M12Hsync = nes_mapper_hsync,
                write: M12Write = nes_mapper_write,
                apu: M12Apu = nes_mapper_apu,
            },
            13 => nes_mapper13 if (feature = "mapper-all")
                load [nes_mapper13_init]
                state [Mapper13(Mapper13State) mapper13 mapper13_ref]
                typed []
            {
                init: M13Init = nes_mapper_init,
                state_reapply: M13StateReapply = mapper13_state_reapply,
                write: M13Write = nes_mapper_write,
            },
            15 => nes_mapper15 if (feature = "mapper-all")
                load [nes_mapper15_init]
                state []
                typed []
            {
                init: M15Init = nes_mapper_init,
                write: M15Write = nes_mapper_write,
            },
            16 => nes_mapper16 if (feature = "mapper-all")
                load [nes_mapper16_init]
                state [Mapper16(Mapper16) mapper16 mapper16_ref]
                typed []
            {
                init: M16Init = nes_mapper_init,
                write: M16Write = nes_mapper_write,
                sram: M16Sram = nes_mapper_sram,
                read_sram: M16ReadSram = nes_mapper_read_sram,
                cpu_clock: M16CpuClock = nes_mapper_cpu_clock,
            },
            17 => nes_mapper17 if (feature = "mapper-all")
                load [nes_mapper17_init]
                state [Mapper17(Mapper17) mapper17 mapper17_ref]
                typed []
            {
                init: M17Init = nes_mapper_init,
                write: M17Write = nes_mapper_write,
                apu: M17Apu = nes_mapper_apu,
                read_apu: M17ReadApu = nes_mapper_read_apu,
                cpu_clock: M17CpuClock = nes_mapper_cpu_clock,
            },
            18 => nes_mapper18 if (feature = "mapper-all")
                load [nes_mapper18_init]
                state [Mapper18(Mapper18) mapper18 mapper18_ref]
                typed []
            {
                init: M18Init = nes_mapper_init,
                write: M18Write = nes_mapper_write,
                cpu_clock: M18CpuClock = nes_mapper_cpu_clock,
            },
            19 => nes_mapper19 if (feature = "mapper-all")
                load [nes_mapper19_init]
                state [Mapper19(Mapper19) mapper19 mapper19_ref]
                typed []
            {
                init: M19Init = nes_mapper_init,
                state_reapply: M19StateReapply = mapper19_state_reapply,
                write: M19Write = nes_mapper_write,
                apu: M19Apu = nes_mapper_apu,
                read_apu: M19ReadApu = nes_mapper_read_apu,
                cpu_clock: M19CpuClock = nes_mapper_cpu_clock,
            },
            21 => nes_mapper21 if (feature = "mapper-all")
                load [nes_mapper21_init]
                state [Mapper21(Mapper21Registers) mapper21 mapper21_ref]
                typed []
            {
                init: M21Init = nes_mapper_init,
                write: M21Write = nes_mapper_write,
                cpu_clock: M21CpuClock = nes_mapper_cpu_clock,
            },
            22 => nes_mapper22 if (feature = "mapper-all")
                load [nes_mapper22_init]
                state [Mapper22(Mapper22Registers) mapper22 mapper22_ref]
                typed []
            {
                init: M22Init = nes_mapper_init,
                write: M22Write = nes_mapper_write,
            },
            23 => nes_mapper23 if (feature = "mapper-all")
                load [nes_mapper23_init]
                state [Mapper23(Mapper23Registers) mapper23 mapper23_ref]
                typed []
            {
                init: M23Init = nes_mapper_init,
                write: M23Write = nes_mapper_write,
                cpu_clock: M23CpuClock = nes_mapper_cpu_clock,
            },
            24 => nes_mapper24 if (feature = "mapper-all")
                load [nes_mapper24_init]
                state [Mapper24(Mapper24Registers) mapper24 mapper24_ref]
                typed []
            {
                init: M24Init = nes_mapper_init,
                write: M24Write = nes_mapper_write,
                cpu_clock: M24CpuClock = nes_mapper_cpu_clock,
            },
            25 => nes_mapper25 if (feature = "mapper-all")
                load [nes_mapper25_init]
                state [Mapper25(Mapper25Registers) mapper25 mapper25_ref]
                typed []
            {
                init: M25Init = nes_mapper_init,
                write: M25Write = nes_mapper_write,
                cpu_clock: M25CpuClock = nes_mapper_cpu_clock,
            },
            26 => nes_mapper26 if (feature = "mapper-all")
                load [nes_mapper26_init]
                state [Mapper26(Mapper26Registers) mapper26 mapper26_ref]
                typed []
            {
                init: M26Init = nes_mapper_init,
                write: M26Write = nes_mapper_write,
                cpu_clock: M26CpuClock = nes_mapper_cpu_clock,
            },
            28 => nes_mapper28 if (feature = "mapper-all")
                load [nes_mapper28_init]
                state [Mapper28(Mapper28) mapper28 mapper28_ref]
                typed []
            {
                init: M28Init = nes_mapper_init,
                write: M28Write = nes_mapper_write,
                apu: M28Apu = nes_mapper_apu,
            },
            30 => nes_mapper30 if (feature = "mapper-all")
                load [nes_mapper30_init]
                state [Mapper30(Mapper30) mapper30 mapper30_ref]
                typed []
            {
                init: M30Init = nes_mapper_init,
                state_reapply: M30StateReapply = mapper30_state_reapply,
                write: M30Write = nes_mapper_write,
            },
            31 => nes_mapper31 if (feature = "mapper-all")
                load [nes_mapper31_init]
                state [Mapper31(Mapper31State) mapper31 mapper31_ref]
                typed []
            {
                init: M31Init = nes_mapper_init,
                state_reapply: M31StateReapply = mapper31_state_reapply,
                write: M31Write = nes_mapper_write,
                apu: M31ApuWrite = nes_mapper_apu_write,
            },
            32 => nes_mapper32 if (feature = "mapper-all")
                load [nes_mapper32_init]
                state [Mapper32(Mapper32Registers) mapper32 mapper32_ref]
                typed []
            {
                init: M32Init = nes_mapper_init,
                write: M32Write = nes_mapper_write,
            },
            33 => nes_mapper33 if (feature = "mapper-all")
                load [nes_mapper33_init]
                state [Mapper33(Mapper33) mapper33 mapper33_ref]
                typed []
            {
                init: M33Init = nes_mapper_init,
                write: M33Write = nes_mapper_write,
            },
            34 => nes_mapper34 if (feature = "mapper-all")
                load [nes_mapper34_init]
                state []
                typed []
            {
                init: M34Init = nes_mapper_init,
                write: M34Write = nes_mapper_write,
                sram: M34Sram = nes_mapper_sram,
            },
            36 => nes_mapper36 if (feature = "mapper-all")
                load [nes_mapper36_init]
                state [Mapper36(Mapper36) mapper36 mapper36_ref]
                typed []
            {
                init: M36Init = nes_mapper_init,
                write: M36Write = nes_mapper_write,
            },
            37 => nes_mapper37 if (feature = "mapper-all")
                load [nes_mapper37_init]
                state [Mapper37(Mapper37) mapper37 mapper37_ref]
                typed []
            {
                init: M37Init = nes_mapper_init,
                hsync: M37Hsync = nes_mapper_hsync,
                write: M37Write = nes_mapper_write,
                sram: M37Sram = nes_mapper_sram,
            },
            38 => nes_mapper38 if (feature = "mapper-all")
                load [nes_mapper38_init]
                state []
                typed []
            {
                init: M38Init = nes_mapper_init,
                sram: M38Sram = nes_mapper_sram,
            },
            40 => nes_mapper40 if (feature = "mapper-all")
                load [nes_mapper40_init]
                state [Mapper40(Mapper40) mapper40 mapper40_ref]
                typed []
            {
                init: M40Init = nes_mapper_init,
                write: M40Write = nes_mapper_write,
                cpu_clock: M40CpuClock = nes_mapper_cpu_clock,
            },
            41 => nes_mapper41 if (feature = "mapper-all")
                load [nes_mapper41_init]
                state [Mapper41(Mapper41) mapper41 mapper41_ref]
                typed []
            {
                init: M41Init = nes_mapper_init,
                write: M41Write = nes_mapper_write,
                sram: M41Sram = nes_mapper_sram,
            },
            42 => nes_mapper42 if (feature = "mapper-all")
                load [nes_mapper42_init]
                state [Mapper42(Mapper42) mapper42 mapper42_ref]
                typed []
            {
                init: M42Init = nes_mapper_init,
                write: M42Write = nes_mapper_write,
                cpu_clock: M42CpuClock = nes_mapper_cpu_clock,
            },
            44 => nes_mapper44 if (feature = "mapper-all")
                load [nes_mapper44_init]
                state [Mapper44(Mapper44) mapper44 mapper44_ref]
                typed []
            {
                init: M44Init = nes_mapper_init,
                hsync: M44Hsync = nes_mapper_hsync,
                write: M44Write = nes_mapper_write,
            },
            45 => nes_mapper45 if (feature = "mapper-all")
                load [nes_mapper45_init]
                state [Mapper45(Mapper45) mapper45 mapper45_ref]
                typed []
            {
                init: M45Init = nes_mapper_init,
                hsync: M45Hsync = nes_mapper_hsync,
                write: M45Write = nes_mapper_write,
                sram: M45Sram = nes_mapper_sram,
                read_apu: M45ReadApu = nes_mapper_read_apu,
            },
            46 => nes_mapper46 if (feature = "mapper-all")
                load [nes_mapper46_init]
                state [Mapper46(Mapper46Registers) mapper46 mapper46_ref]
                typed []
            {
                init: M46Init = nes_mapper_init,
                write: M46Write = nes_mapper_write,
                sram: M46Sram = nes_mapper_sram,
            },
            47 => nes_mapper47 if (feature = "mapper-all")
                load [nes_mapper47_init]
                state [Mapper47(Mapper47) mapper47 mapper47_ref]
                typed []
            {
                init: M47Init = nes_mapper_init,
                hsync: M47Hsync = nes_mapper_hsync,
                write: M47Write = nes_mapper_write,
                sram: M47Sram = nes_mapper_sram,
                read_sram: M47ReadSram = nes_mapper_read_sram,
            },
            48 => nes_mapper48 if (feature = "mapper-all")
                load [nes_mapper48_init]
                state [Mapper48(Mapper48) mapper48 mapper48_ref]
                typed []
            {
                init: M48Init = nes_mapper_init,
                hsync: M48Hsync = nes_mapper_hsync,
                write: M48Write = nes_mapper_write,
            },
            49 => nes_mapper49 if (feature = "mapper-all")
                load [nes_mapper49_init]
                state [Mapper49(Mapper49) mapper49 mapper49_ref]
                typed []
            {
                init: M49Init = nes_mapper_init,
                hsync: M49Hsync = nes_mapper_hsync,
                write: M49Write = nes_mapper_write,
                sram: M49Sram = nes_mapper_sram,
            },
            50 => nes_mapper50 if (feature = "mapper-all")
                load [nes_mapper50_init]
                state [Mapper50(Mapper50) mapper50 mapper50_ref]
                typed []
            {
                init: M50Init = nes_mapper_init,
                apu: M50Apu = nes_mapper_apu,
            },
            51 => nes_mapper51 if (feature = "mapper-all")
                load [nes_mapper51_init]
                state [Mapper51(Mapper51) mapper51 mapper51_ref]
                typed []
            {
                init: M51Init = nes_mapper_init,
                state_reapply: M51StateReapply = nes_mapper_state_reapply,
                write: M51Write = nes_mapper_write,
                sram: M51Sram = nes_mapper_sram,
                read_sram: M51ReadSram = nes_mapper_read_sram,
            },
            52 => nes_mapper52 if (feature = "mapper-all")
                load [nes_mapper52_init]
                state [Mapper52(Mapper52) mapper52 mapper52_ref]
                typed []
            {
                init: M52Init = nes_mapper_init,
                hsync: M52Hsync = nes_mapper_hsync,
                write: M52Write = nes_mapper_write,
                sram: M52Sram = nes_mapper_sram,
            },
            57 => nes_mapper57 if (feature = "mapper-all")
                load [nes_mapper57_init]
                state [Mapper57(Mapper57Registers) mapper57 mapper57_ref]
                typed []
            {
                init: M57Init = nes_mapper_init,
                state_reapply: M57StateReapply = nes_mapper_state_reapply,
                write: M57Write = nes_mapper_write,
            },
            58 => nes_mapper58 if (feature = "mapper-all")
                load [nes_mapper58_init]
                state []
                typed []
            {
                init: M58Init = nes_mapper_init,
                write: M58Write = nes_mapper_write,
                sram: M58Sram = nes_mapper_sram,
            },
            60 => nes_mapper60 if (feature = "mapper-all")
                load [nes_mapper60_init]
                state []
                typed []
            {
                init: M60Init = nes_mapper_init,
                write: M60Write = nes_mapper_write,
            },
            61 => nes_mapper61 if (feature = "mapper-all")
                load [nes_mapper61_init]
                state []
                typed []
            {
                init: M61Init = nes_mapper_init,
                write: M61Write = nes_mapper_write,
            },
            62 => nes_mapper62 if (feature = "mapper-all")
                load [nes_mapper62_init]
                state [Mapper62(Mapper62) mapper62 mapper62_ref]
                typed []
            {
                init: M62Init = nes_mapper_init,
                state_reapply: M62StateReapply = nes_mapper_state_reapply,
                write: M62Write = nes_mapper_write,
            },
            64 => nes_mapper64 if (feature = "mapper-all")
                load [nes_mapper64_init]
                state [Mapper64(Mapper64) mapper64 mapper64_ref]
                typed []
            {
                init: M64Init = nes_mapper_init,
                hsync: M64Hsync = nes_mapper_hsync,
                write: M64Write = nes_mapper_write,
                cpu_clock: M64CpuClock = nes_mapper_cpu_clock,
            },
            65 => nes_mapper65 if (feature = "mapper-all")
                load [nes_mapper65_init]
                state [Mapper65(Mapper65) mapper65 mapper65_ref]
                typed []
            {
                init: M65Init = nes_mapper_init,
                write: M65Write = nes_mapper_write,
                cpu_clock: M65CpuClock = nes_mapper_cpu_clock,
            },
            66 => nes_mapper66 if (feature = "mapper-all")
                load [nes_mapper66_init]
                state []
                typed []
            {
                init: M66Init = nes_mapper_init,
                write: M66Write = nes_mapper_write,
            },
            67 => nes_mapper67 if (feature = "mapper-all")
                load [nes_mapper67_init]
                state [Mapper67(Mapper67) mapper67 mapper67_ref]
                typed []
            {
                init: M67Init = nes_mapper_init,
                write: M67Write = nes_mapper_write,
                cpu_clock: M67CpuClock = nes_mapper_cpu_clock,
            },
            68 => nes_mapper68 if (feature = "mapper-all")
                load [nes_mapper68_init]
                state [Mapper68(Mapper68) mapper68 mapper68_ref]
                typed []
            {
                init: M68Init = nes_mapper_init,
                state_reapply: M68StateReapply = mapper68_state_reapply,
                write: M68Write = nes_mapper_write,
            },
            69 => nes_mapper69 if (feature = "mapper-all")
                load [nes_mapper69_init]
                state [Mapper69(Mapper69) mapper69 mapper69_ref]
                typed []
            {
                init: M69Init = nes_mapper_init,
                write: M69Write = nes_mapper_write,
                read_sram: M69ReadSram = nes_mapper_read_sram,
                cpu_clock: M69CpuClock = nes_mapper_cpu_clock,
            },
            70 => nes_mapper70 if (feature = "mapper-all")
                load [nes_mapper70_init]
                state [Mapper70(Mapper70) mapper70 mapper70_ref]
                typed []
            {
                init: M70Init = nes_mapper_init,
                write: M70Write = nes_mapper_write,
            },
            71 => nes_mapper71 if (feature = "mapper-all")
                load [nes_mapper71_init]
                state []
                typed []
            {
                init: M71Init = nes_mapper_init,
                write: M71Write = nes_mapper_write,
            },
            72 => nes_mapper72 if (feature = "mapper-all")
                load [nes_mapper72_init]
                state [Mapper72(Mapper72Registers) mapper72 mapper72_ref]
                typed []
            {
                init: M72Init = nes_mapper_init,
                write: M72Write = nes_mapper_write,
            },
            73 => nes_mapper73 if (feature = "mapper-all")
                load [nes_mapper73_init]
                state [Mapper73(Mapper73Registers) mapper73 mapper73_ref]
                typed []
            {
                init: M73Init = nes_mapper_init,
                write: M73Write = nes_mapper_write,
                cpu_clock: M73CpuClock = nes_mapper_cpu_clock,
            },
            74 => nes_mapper74 if (feature = "mapper-all")
                load [nes_mapper74_init]
                state [Mapper74(Mapper74) mapper74 mapper74_ref]
                typed []
            {
                init: M74Init = nes_mapper_init,
                hsync: M74Hsync = nes_mapper_hsync,
                state_reapply: M74StateReapply = mapper74_state_reapply,
                write: M74Write = nes_mapper_write,
            },
            75 => nes_mapper75 if (feature = "mapper-all")
                load [nes_mapper75_init]
                state [Mapper75(Mapper75Registers) mapper75 mapper75_ref]
                typed []
            {
                init: M75Init = nes_mapper_init,
                write: M75Write = nes_mapper_write,
            },
            76 => nes_mapper76 if (feature = "mapper-all")
                load [nes_mapper76_init]
                state [Mapper76(Mapper76) mapper76 mapper76_ref]
                typed []
            {
                init: M76Init = nes_mapper_init,
                write: M76Write = nes_mapper_write,
            },
            77 => nes_mapper77 if (feature = "mapper-all")
                load [nes_mapper77_init]
                state [Mapper77(Mapper77) mapper77 mapper77_ref]
                typed []
            {
                init: M77Init = nes_mapper_init,
                state_reapply: M77StateReapply = mapper77_state_reapply,
                write: M77Write = nes_mapper_write,
            },
            78 => nes_mapper78 if (feature = "mapper-all")
                load [nes_mapper78_init]
                state []
                typed []
            {
                init: M78Init = nes_mapper_init,
                write: M78Write = nes_mapper_write,
            },
            79 => nes_mapper79 if (feature = "mapper-all")
                load [nes_mapper79_init]
                state []
                typed []
            {
                init: M79Init = nes_mapper_init,
                write: M79Write = nes_mapper_write,
                apu: M79ApuWrite = nes_mapper_apu_write,
            },
            80 => nes_mapper80 if (feature = "mapper-all")
                load [nes_mapper80_init]
                state [Mapper80(Mapper80Registers) mapper80 mapper80_ref]
                typed []
            {
                init: M80Init = nes_mapper_init,
                sram: M80Sram = nes_mapper_sram,
            },
            81 => nes_mapper81 if (feature = "mapper-all")
                load []
                state []
                typed []
            {
                init: M81Init = nes_mapper_init,
                write: M81Write = nes_mapper_write,
            },
            82 => nes_mapper82 if (feature = "mapper-all")
                load [nes_mapper82_init]
                state [Mapper82(Mapper82Registers) mapper82 mapper82_ref]
                typed []
            {
                init: M82Init = nes_mapper_init,
                sram: M82Sram = nes_mapper_sram,
            },
            83 => nes_mapper83 if (feature = "mapper-all")
                load [nes_mapper83_init]
                state [Mapper83(Mapper83) mapper83 mapper83_ref]
                typed []
            {
                init: M83Init = nes_mapper_init,
                write: M83Write = nes_mapper_write,
                apu: M83Apu = nes_mapper_apu,
                read_apu: M83ReadApu = nes_mapper_read_apu,
                cpu_clock: M83CpuClock = nes_mapper_cpu_clock,
            },
            85 => nes_mapper85 if (feature = "mapper-all")
                load [nes_mapper85_init]
                state [Mapper85(Mapper85Registers) mapper85 mapper85_ref]
                typed []
            {
                init: M85Init = nes_mapper_init,
                write: M85Write = nes_mapper_write,
                cpu_clock: M85CpuClock = nes_mapper_cpu_clock,
            },
            86 => nes_mapper86 if (feature = "mapper-all")
                load [nes_mapper86_init]
                state []
                typed []
            {
                init: M86Init = nes_mapper_init,
                sram: M86Sram = nes_mapper_sram,
            },
            87 => nes_mapper87 if (feature = "mapper-all")
                load [nes_mapper87_init]
                state []
                typed []
            {
                init: M87Init = nes_mapper_init,
                sram: M87Sram = nes_mapper_sram,
            },
            88 => nes_mapper88 if (feature = "mapper-all")
                load [nes_mapper88_init]
                state [Mapper88(Mapper88Registers) mapper88 mapper88_ref]
                typed []
            {
                init: M88Init = nes_mapper_init,
                write: M88Write = nes_mapper_write,
            },
            89 => nes_mapper89 if (feature = "mapper-all")
                load [nes_mapper89_init]
                state []
                typed []
            {
                init: M89Init = nes_mapper_init,
                write: M89Write = nes_mapper_write,
            },
            90 => nes_mapper90 if (feature = "mapper-all")
                load [nes_mapper90_init]
                state [Mapper90(Mapper90Registers) mapper90 mapper90_ref]
                typed []
            {
                init: M90Init = nes_mapper_init,
                hsync: M90Hsync = nes_mapper_hsync,
                write: M90Write = nes_mapper_write,
                apu: M90Apu = nes_mapper_apu,
                read_apu: M90ReadApu = nes_mapper_read_apu,
                cpu_clock: M90CpuClock = nes_mapper_cpu_clock,
            },
            91 => nes_mapper91 if (feature = "mapper-all")
                load [nes_mapper91_init]
                state [Mapper91(Mapper91Registers) mapper91 mapper91_ref]
                typed []
            {
                init: M91Init = nes_mapper_init,
                hsync: M91Hsync = nes_mapper_hsync,
                sram: M91Sram = nes_mapper_sram,
            },
            92 => nes_mapper92 if (feature = "mapper-all")
                load [nes_mapper92_init]
                state []
                typed []
            {
                init: M92Init = nes_mapper_init,
                write: M92Write = nes_mapper_write,
            },
            93 => nes_mapper93 if (feature = "mapper-all")
                load [nes_mapper93_init]
                state []
                typed []
            {
                init: M93Init = nes_mapper_init,
                state_reapply: M93StateReapply = mapper93_state_reapply,
                write: M93Write = nes_mapper_write,
                sram: M93Sram = nes_mapper_sram,
            },
            94 => nes_mapper94 if (feature = "mapper-all")
                load [nes_mapper94_init]
                state []
                typed []
            {
                init: M94Init = nes_mapper_init,
                write: M94Write = nes_mapper_write,
            },
            95 => nes_mapper95 if (feature = "mapper-all")
                load [nes_mapper95_init]
                state [Mapper95(Mapper95) mapper95 mapper95_ref]
                typed []
            {
                init: M95Init = nes_mapper_init,
                state_reapply: M95StateReapply = mapper95_state_reapply,
                write: M95Write = nes_mapper_write,
                ppu: M95Ppu = nes_mapper_ppu,
                render_screen: M95RenderScreen = nes_mapper_render_screen,
            },
            96 => nes_mapper96 if (feature = "mapper-all")
                load [nes_mapper96_init]
                state [Mapper96(Mapper96Registers) mapper96 mapper96_ref]
                typed []
            {
                init: M96Init = nes_mapper_init,
                state_reapply: M96StateReapply = nes_mapper_state_reapply,
                write: M96Write = nes_mapper_write,
                render_screen: M96RenderScreen = nes_mapper_render_screen,
            },
            97 => nes_mapper97 if (feature = "mapper-all")
                load [nes_mapper97_init]
                state []
                typed []
            {
                init: M97Init = nes_mapper_init,
                write: M97Write = nes_mapper_write,
            },
            99 => nes_mapper99 if (feature = "mapper-all")
                load [nes_mapper99_init]
                state [Mapper99(Mapper99) mapper99 mapper99_ref]
                typed []
            {
                init: M99Init = nes_mapper_init,
                state_reapply: M99StateReapply = nes_mapper_state_reapply,
                io_write: M99IoWrite = nes_mapper_io_write,
            },
            101 => nes_mapper101 if (feature = "mapper-all")
                load [nes_mapper101_init]
                state []
                typed []
            {
                init: M101Init = nes_mapper_init,
                sram: M101Sram = nes_mapper_sram,
            },
            104 => nes_mapper104 if (feature = "mapper-all")
                load [nes_mapper104_init]
                state [Mapper104(Mapper104) mapper104 mapper104_ref]
                typed []
            {
                init: M104Init = nes_mapper_init,
                write: M104Write = nes_mapper_write,
                apu: M104Apu = nes_mapper_apu,
            },
            105 => nes_mapper105 if (feature = "mapper-all")
                load [nes_mapper105_init]
                state [Mapper105(Mapper105) mapper105 mapper105_ref]
                typed []
            {
                init: M105Init = nes_mapper_init,
                deinit: M105Deinit = nes_mapper_deinit,
                write: M105Write = nes_mapper_write,
                cpu_clock: M105CpuClock = nes_mapper_cpu_clock,
            },
            107 => nes_mapper107 if (feature = "mapper-all")
                load [nes_mapper107_init]
                state []
                typed []
            {
                init: M107Init = nes_mapper_init,
                write: M107Write = nes_mapper_write,
            },
            111 => nes_mapper111 if (feature = "mapper-all")
                load [nes_mapper111_init]
                state [Mapper111(Mapper111) mapper111 mapper111_ref]
                typed []
            {
                init: M111Init = nes_mapper_init,
                apu: M111Apu = nes_mapper_apu,
            },
            112 => nes_mapper112 if (feature = "mapper-all")
                load [nes_mapper112_init]
                state [Mapper112(Mapper112Registers) mapper112 mapper112_ref]
                typed []
            {
                init: M112Init = nes_mapper_init,
                write: M112Write = nes_mapper_write,
            },
            113 => nes_mapper113 if (feature = "mapper-all")
                load [nes_mapper113_init]
                state []
                typed []
            {
                init: M113Init = nes_mapper_init,
                apu: M113ApuWrite = nes_mapper_apu_write,
            },
            114 => nes_mapper114 if (feature = "mapper-all")
                load [nes_mapper114_init]
                state [Mapper114(Mapper114) mapper114 mapper114_ref]
                typed []
            {
                init: M114Init = nes_mapper_init,
                hsync: M114Hsync = nes_mapper_hsync,
                state_reapply: M114StateReapply = nes_mapper_state_reapply,
                write: M114Write = nes_mapper_write,
                sram: M114Sram = nes_mapper_sram,
                apu: M114Apu = nes_mapper_apu,
            },
            115 => nes_mapper115 if (feature = "mapper-all")
                load [nes_mapper115_init]
                state [Mapper115(Mapper115) mapper115 mapper115_ref]
                typed []
            {
                init: M115Init = nes_mapper_init,
                hsync: M115Hsync = nes_mapper_hsync,
                state_reapply: M115StateReapply = mapper115_state_reapply,
                write: M115Write = nes_mapper_write,
                sram: M115Sram = nes_mapper_sram,
                apu: M115Apu = nes_mapper_apu,
                read_sram: M115ReadSram = nes_mapper_read_sram,
                read_apu: M115ReadApu = nes_mapper_read_apu,
            },
            116 => nes_mapper116 if (feature = "mapper-all")
                load [nes_mapper116_init]
                state [Mapper116(Mapper116) mapper116 mapper116_ref]
                typed []
            {
                init: M116Init = nes_mapper_init,
                hsync: M116Hsync = nes_mapper_hsync,
                write: M116Write = nes_mapper_write,
            },
            117 => nes_mapper117 if (feature = "mapper-all")
                load [nes_mapper117_init]
                state [Mapper117(Mapper117) mapper117 mapper117_ref]
                typed []
            {
                init: M117Init = nes_mapper_init,
                hsync: M117Hsync = nes_mapper_hsync,
                state_reapply: M117StateReapply = nes_mapper_state_reapply,
                write: M117Write = nes_mapper_write,
            },
            118 => nes_mapper118 if (feature = "mapper-all")
                load [nes_mapper118_init]
                state [Mapper118(Mapper118) mapper118 mapper118_ref]
                typed []
            {
                init: M118Init = nes_mapper_init,
                hsync: M118Hsync = nes_mapper_hsync,
                write: M118Write = nes_mapper_write,
            },
            119 => nes_mapper119 if (feature = "mapper-all")
                load [nes_mapper119_init]
                state [Mapper119(Mapper119) mapper119 mapper119_ref]
                typed []
            {
                init: M119Init = nes_mapper_init,
                hsync: M119Hsync = nes_mapper_hsync,
                state_reapply: M119StateReapply = mapper119_state_reapply,
                write: M119Write = nes_mapper_write,
            },
            121 => nes_mapper121 if (feature = "mapper-all")
                load [nes_mapper121_init]
                state [Mapper121(Mapper121) mapper121 mapper121_ref]
                typed []
            {
                init: M121Init = nes_mapper_init,
                hsync: M121Hsync = nes_mapper_hsync,
                write: M121Write = nes_mapper_write,
                apu: M121Apu = nes_mapper_apu,
                read_apu: M121ReadApu = nes_mapper_read_apu,
            },
            132 => nes_mapper132 if (feature = "mapper-all")
                load [nes_mapper132_init]
                state [Mapper132(Mapper132) mapper132 mapper132_ref]
                typed []
            {
                init: M132Init = nes_mapper_init,
                state_reapply: M132StateReapply = nes_mapper_state_reapply,
                write: M132Write = nes_mapper_write,
                apu: M132Apu = nes_mapper_apu,
                read_apu: M132ReadApu = nes_mapper_read_apu,
            },
            133 => nes_mapper133 if (feature = "mapper-all")
                load [nes_mapper133_init]
                state [Mapper133(Mapper133) mapper133 mapper133_ref]
                typed []
            {
                init: M133Init = nes_mapper_init,
                write: M133Write = nes_mapper_write,
                apu: M133Apu = nes_mapper_apu,
            },
            136 => nes_mapper136 if (feature = "mapper-all")
                load [nes_mapper136_init]
                state [Mapper136(Mapper136) mapper136 mapper136_ref]
                typed []
            {
                init: M136Init = nes_mapper_init,
                sram: M136Sram = nes_mapper_sram,
                apu: M136Apu = nes_mapper_apu,
            },
            137 => nes_mapper137 if (feature = "mapper-all")
                load [nes_mapper137_init]
                state [Mapper137(Mapper137) mapper137 mapper137_ref]
                typed []
            {
                init: M137Init = nes_mapper_init,
                apu: M137Apu = nes_mapper_apu,
            },
            138 => nes_mapper138 if (feature = "mapper-all")
                load [nes_mapper138_init]
                state [Mapper138(Mapper138) mapper138 mapper138_ref]
                typed []
            {
                init: M138Init = nes_mapper_init,
                apu: M138Apu = nes_mapper_apu,
            },
            139 => nes_mapper139 if (feature = "mapper-all")
                load [nes_mapper139_init]
                state [Mapper139(Mapper139) mapper139 mapper139_ref]
                typed []
            {
                init: M139Init = nes_mapper_init,
                apu: M139Apu = nes_mapper_apu,
            },
            140 => nes_mapper140 if (feature = "mapper-all")
                load [nes_mapper140_init]
                state []
                typed []
            {
                init: M140Init = nes_mapper_init,
                sram: M140Sram = nes_mapper_sram,
            },
            141 => nes_mapper141 if (feature = "mapper-all")
                load [nes_mapper141_init]
                state [Mapper141(Mapper141) mapper141 mapper141_ref]
                typed []
            {
                init: M141Init = nes_mapper_init,
                apu: M141Apu = nes_mapper_apu,
            },
            142 => nes_mapper142 if (feature = "mapper-all")
                load [nes_mapper142_init]
                state [Mapper142(Mapper142) mapper142 mapper142_ref]
                typed []
            {
                init: M142Init = nes_mapper_init,
                state_reapply: M142StateReapply = nes_mapper_state_reapply,
                write: M142Write = nes_mapper_write,
                read_sram: M142ReadSram = nes_mapper_read_sram,
                cpu_clock: M142CpuClock = nes_mapper_cpu_clock,
            },
            143 => nes_mapper143 if (feature = "mapper-all")
                load [nes_mapper143_init]
                state [Mapper143(Mapper143) mapper143 mapper143_ref]
                typed []
            {
                init: M143Init = nes_mapper_init,
                apu: M143Apu = nes_mapper_apu,
                read_apu: M143ReadApu = nes_mapper_read_apu,
            },
            144 => nes_mapper144 if (feature = "mapper-all")
                load [nes_mapper144_init]
                state [Mapper144(Mapper144) mapper144 mapper144_ref]
                typed []
            {
                init: M144Init = nes_mapper_init,
                write: M144Write = nes_mapper_write,
            },
            145 => nes_mapper145 if (feature = "mapper-all")
                load [nes_mapper145_init]
                state []
                typed []
            {
                init: M145Init = nes_mapper_init,
                write: M145Write = nes_mapper_write,
            },
            146 => nes_mapper146 if (feature = "mapper-all")
                load [nes_mapper146_init]
                state []
                typed []
            {
                init: M146Init = nes_mapper_init,
                apu: M146Apu = nes_mapper_apu,
            },
            147 => nes_mapper147 if (feature = "mapper-all")
                load [nes_mapper147_init]
                state [Mapper147(Mapper147) mapper147 mapper147_ref]
                typed []
            {
                init: M147Init = nes_mapper_init,
                state_reapply: M147StateReapply = nes_mapper_state_reapply,
                write: M147Write = nes_mapper_write,
                apu: M147Apu = nes_mapper_apu,
                read_apu: M147ReadApu = nes_mapper_read_apu,
            },
            148 => nes_mapper148 if (feature = "mapper-all")
                load [nes_mapper148_init]
                state []
                typed []
            {
                init: M148Init = nes_mapper_init,
                write: M148Write = nes_mapper_write,
            },
            149 => nes_mapper149 if (feature = "mapper-all")
                load [nes_mapper149_init]
                state [Mapper149(Mapper149Registers) mapper149 mapper149_ref]
                typed []
            {
                init: M149Init = nes_mapper_init,
                state_reapply: M149StateReapply = nes_mapper_state_reapply,
                write: M149Write = nes_mapper_write,
            },
            150 => nes_mapper150 if (feature = "mapper-all")
                load [nes_mapper150_init]
                state [Mapper150(Mapper150) mapper150 mapper150_ref]
                typed []
            {
                init: M150Init = nes_mapper_init,
                state_reapply: M150StateReapply = nes_mapper_state_reapply,
                sram: M150Sram = nes_mapper_sram,
                apu: M150Apu = nes_mapper_apu,
                read_sram: M150ReadSram = nes_mapper_read_sram,
                read_apu: M150ReadApu = nes_mapper_read_apu,
            },
            151 => nes_mapper151 if (feature = "mapper-all")
                load [nes_mapper151_init]
                state [Mapper151(Mapper151) mapper151 mapper151_ref]
                typed []
            {
                init: M151Init = nes_mapper_init,
                write: M151Write = nes_mapper_write,
            },
            152 => nes_mapper152 if (feature = "mapper-all")
                load [nes_mapper152_init]
                state []
                typed []
            {
                init: M152Init = nes_mapper_init,
                write: M152Write = nes_mapper_write,
            },
            153 => nes_mapper153 if (feature = "mapper-all")
                load [nes_mapper153_init]
                state [Mapper153(Mapper153) mapper153 mapper153_ref]
                typed []
            {
                init: M153Init = nes_mapper_init,
                state_reapply: M153StateReapply = nes_mapper_state_reapply,
                write: M153Write = nes_mapper_write,
                cpu_clock: M153CpuClock = nes_mapper_cpu_clock,
            },
            154 => nes_mapper154 if (feature = "mapper-all")
                load [nes_mapper154_init]
                state [Mapper154(Mapper154) mapper154 mapper154_ref]
                typed []
            {
                init: M154Init = nes_mapper_init,
                write: M154Write = nes_mapper_write,
            },
            155 => nes_mapper155 if (feature = "mapper-all")
                load [nes_mapper155_init]
                state [Mapper155(Mapper155) mapper155 mapper155_ref]
                typed []
            {
                init: M155Init = nes_mapper_init,
                write: M155Write = nes_mapper_write,
            },
            158 => nes_mapper158 if (feature = "mapper-all")
                load [nes_mapper158_init]
                state [Mapper158(Mapper158) mapper158 mapper158_ref]
                typed []
            {
                init: M158Init = nes_mapper_init,
                hsync: M158Hsync = nes_mapper_hsync,
                write: M158Write = nes_mapper_write,
            },
            159 => nes_mapper159 if (feature = "mapper-all")
                load [nes_mapper159_init]
                state [Mapper159(Mapper159) mapper159 mapper159_ref]
                typed []
            {
                init: M159Init = nes_mapper_init,
                write: M159Write = nes_mapper_write,
                sram: M159WriteSram = nes_mapper_write_sram,
                read_sram: M159ReadSram = nes_mapper_read_sram,
                cpu_clock: M159CpuClock = nes_mapper_cpu_clock,
            },
            162 => nes_mapper162 if (feature = "mapper-all")
                load [nes_mapper162_init]
                state [Mapper162(Mapper162) mapper162 mapper162_ref]
                typed []
            {
                init: M162Init = nes_mapper_init,
                apu: M162Apu = nes_mapper_apu,
            },
            163 => nes_mapper163 if (feature = "mapper-all")
                load [nes_mapper163_init]
                state [Mapper163(Mapper163) mapper163 mapper163_ref]
                typed []
            {
                init: M163Init = nes_mapper_init,
                hsync: M163Hsync = nes_mapper_hsync,
                apu: M163Apu = nes_mapper_apu,
                read_apu: M163ReadApu = nes_mapper_read_apu,
            },
            164 => nes_mapper164 if (feature = "mapper-all")
                load [nes_mapper164_init]
                state [Mapper164(Mapper164) mapper164 mapper164_ref]
                typed []
            {
                init: M164Init = nes_mapper_init,
                apu: M164Apu = nes_mapper_apu,
            },
            165 => nes_mapper165 if (feature = "mapper-all")
                load [nes_mapper165_init]
                state [Mapper165(Mapper165) mapper165 mapper165_ref]
                typed []
            {
                init: M165Init = nes_mapper_init,
                hsync: M165Hsync = nes_mapper_hsync,
                state_reapply: M165StateReapply = nes_mapper_state_reapply,
                write: M165Write = nes_mapper_write,
                ppu: M165Ppu = nes_mapper_ppu,
            },
            166 => nes_mapper166 if (feature = "mapper-all")
                load [nes_mapper166_init]
                state [Mapper166(Mapper166) mapper166 mapper166_ref]
                typed []
            {
                init: M166Init = nes_mapper_init,
                write: M166Write = nes_mapper_write,
            },
            167 => nes_mapper167 if (feature = "mapper-all")
                load [nes_mapper167_init]
                state [Mapper167(Mapper167) mapper167 mapper167_ref]
                typed []
            {
                init: M167Init = nes_mapper_init,
                write: M167Write = nes_mapper_write,
            },
            171 => nes_mapper171 if (feature = "mapper-all")
                load [nes_mapper171_init]
                state [Mapper171(Mapper171) mapper171 mapper171_ref]
                typed []
            {
                init: M171Init = nes_mapper_init,
                state_reapply: M171StateReapply = nes_mapper_state_reapply,
                write: M171Write = nes_mapper_write,
            },
            172 => nes_mapper172 if (feature = "mapper-all")
                load [nes_mapper172_init]
                state [Mapper172(Mapper172) mapper172 mapper172_ref]
                typed []
            {
                init: M172Init = nes_mapper_init,
                apu: M172Apu = nes_mapper_apu,
                read_apu: M172ReadApu = nes_mapper_read_apu,
            },
            173 => nes_mapper173 if (feature = "mapper-all")
                load [nes_mapper173_init]
                state [Mapper173(Mapper173) mapper173 mapper173_ref]
                typed []
            {
                init: M173Init = nes_mapper_init,
                apu: M173Apu = nes_mapper_apu,
                read_apu: M173ReadApu = nes_mapper_read_apu,
            },
            175 => nes_mapper175 if (feature = "mapper-all")
                load [nes_mapper175_init]
                state []
                typed []
            {
                init: M175Init = nes_mapper_init,
                write: M175Write = nes_mapper_write,
            },
            176 => nes_mapper176 if (all(feature = "mapper-all", not(target_os = "none")))
                load [nes_mapper176_init]
                state [Mapper176(Mapper176) mapper176 mapper176_ref]
                typed []
            {
                init: M176Init = nes_mapper_init,
                hsync: M176Hsync = nes_mapper_hsync,
                state_reapply: M176StateReapply = nes_mapper_state_reapply,
                write: M176Write = nes_mapper_write,
                sram: M176Sram = nes_mapper_sram,
                apu: M176Apu = nes_mapper_apu,
                read_sram: M176ReadSram = nes_mapper_read_sram,
                read_apu: M176ReadApu = nes_mapper_read_apu,
                cpu_clock: M176CpuClock = nes_mapper_cpu_clock,
            },
            177 => nes_mapper177 if (feature = "mapper-all")
                load [nes_mapper177_init]
                state []
                typed []
            {
                init: M177Init = nes_mapper_init,
                write: M177Write = nes_mapper_write,
            },
            178 => nes_mapper178 if (feature = "mapper-all")
                load [nes_mapper178_init]
                state [Mapper178(Mapper178) mapper178 mapper178_ref]
                typed []
            {
                init: M178Init = nes_mapper_init,
                state_reapply: M178StateReapply = nes_mapper_state_reapply,
                sram: M178Sram = nes_mapper_sram,
                apu: M178Apu = nes_mapper_apu,
                read_sram: M178ReadSram = nes_mapper_read_sram,
            },
            179 => nes_mapper179 if (feature = "mapper-all")
                load [nes_mapper179_init]
                state []
                typed []
            {
                init: M179Init = nes_mapper_init,
                apu: M179Apu = nes_mapper_apu,
            },
            180 => nes_mapper180 if (feature = "mapper-all")
                load [nes_mapper180_init]
                state []
                typed []
            {
                init: M180Init = nes_mapper_init,
                write: M180Write = nes_mapper_write,
            },
            184 => nes_mapper184 if (feature = "mapper-all")
                load [nes_mapper184_init]
                state []
                typed []
            {
                init: M184Init = nes_mapper_init,
                sram: M184Sram = nes_mapper_sram,
            },
            185 => nes_mapper185 if (feature = "mapper-all")
                load [nes_mapper185_init]
                state []
                typed []
            {
                init: M185Init = nes_mapper_init,
                write: M185Write = nes_mapper_write,
            },
            187 => nes_mapper187 if (feature = "mapper-all")
                load [nes_mapper187_init]
                state [Mapper187(Mapper187) mapper187 mapper187_ref]
                typed []
            {
                init: M187Init = nes_mapper_init,
                hsync: M187Hsync = nes_mapper_hsync,
                state_reapply: M187StateReapply = mapper187_state_reapply,
                write: M187Write = nes_mapper_write,
                sram: M187Sram = nes_mapper_sram,
                apu: M187Apu = nes_mapper_apu,
                read_sram: M187ReadSram = nes_mapper_read_sram,
                read_apu: M187ReadApu = nes_mapper_read_apu,
            },
            188 => nes_mapper188 if (feature = "mapper-all")
                load [nes_mapper188_init]
                state []
                typed []
            {
                init: M188Init = nes_mapper_init,
                write: M188Write = nes_mapper_write,
            },
            189 => nes_mapper189 if (feature = "mapper-all")
                load [nes_mapper189_init]
                state [Mapper189(Mapper189) mapper189 mapper189_ref]
                typed []
            {
                init: M189Init = nes_mapper_init,
                hsync: M189Hsync = nes_mapper_hsync,
                write: M189Write = nes_mapper_write,
                sram: M189Sram = nes_mapper_sram,
                apu: M189Apu = nes_mapper_apu,
            },
            190 => nes_mapper190 if (feature = "mapper-all")
                load [nes_mapper190_init]
                state []
                typed []
            {
                init: M190Init = nes_mapper_init,
                write: M190Write = nes_mapper_write,
            },
            191 => nes_mapper191 if (feature = "mapper-all")
                load [nes_mapper191_init]
                state [Mapper191(Mapper191) mapper191 mapper191_ref]
                typed []
            {
                init: M191Init = nes_mapper_init,
                hsync: M191Hsync = nes_mapper_hsync,
                state_reapply: M191StateReapply = mapper191_state_reapply,
                write: M191Write = nes_mapper_write,
            },
            192 => nes_mapper192 if (feature = "mapper-all")
                load [nes_mapper192_init]
                state [Mapper192(Mapper192) mapper192 mapper192_ref]
                typed []
            {
                init: M192Init = nes_mapper_init,
                hsync: M192Hsync = nes_mapper_hsync,
                state_reapply: M192StateReapply = mapper192_state_reapply,
                write: M192Write = nes_mapper_write,
            },
            193 => nes_mapper193 if (feature = "mapper-all")
                load [nes_mapper193_init]
                state []
                typed []
            {
                init: M193Init = nes_mapper_init,
                write: M193Write = nes_mapper_write,
                sram: M193Sram = nes_mapper_sram,
            },
            194 => nes_mapper194 if (feature = "mapper-all")
                load [nes_mapper194_init]
                state [Mapper194(Mapper194) mapper194 mapper194_ref]
                typed []
            {
                init: M194Init = nes_mapper_init,
                hsync: M194Hsync = nes_mapper_hsync,
                write: M194Write = nes_mapper_write,
            },
            195 => nes_mapper195 if (feature = "mapper-all")
                load [nes_mapper195_init]
                state [Mapper195(Mapper195) mapper195 mapper195_ref]
                typed []
            {
                init: M195Init = nes_mapper_init,
                hsync: M195Hsync = nes_mapper_hsync,
                state_reapply: M195StateReapply = mapper195_state_reapply,
                write: M195Write = nes_mapper_write,
            },
            196 => nes_mapper196 if (feature = "mapper-all")
                load [nes_mapper196_init]
                state [Mapper196(Mapper196) mapper196 mapper196_ref]
                typed []
            {
                init: M196Init = nes_mapper_init,
                hsync: M196Hsync = nes_mapper_hsync,
                write: M196Write = nes_mapper_write,
            },
            197 => nes_mapper197 if (feature = "mapper-all")
                load [nes_mapper197_init]
                state [Mapper197(Mapper197) mapper197 mapper197_ref]
                typed []
            {
                init: M197Init = nes_mapper_init,
                hsync: M197Hsync = nes_mapper_hsync,
                write: M197Write = nes_mapper_write,
            },
            198 => nes_mapper198 if (feature = "mapper-all")
                load [nes_mapper198_init]
                state [Mapper198(Mapper198) mapper198 mapper198_ref]
                typed []
            {
                init: M198Init = nes_mapper_init,
                hsync: M198Hsync = nes_mapper_hsync,
                state_reapply: M198StateReapply = nes_mapper_state_reapply,
                write: M198Write = nes_mapper_write,
                sram: M198Sram = nes_mapper_sram,
                apu: M198Apu = nes_mapper_apu,
                read_sram: M198ReadSram = nes_mapper_read_sram,
                read_apu: M198ReadApu = nes_mapper_read_apu,
            },
            199 => nes_mapper199 if (feature = "mapper-all")
                load [nes_mapper199_init]
                state [Mapper199(Mapper199) mapper199 mapper199_ref]
                typed []
            {
                init: M199Init = nes_mapper_init,
                hsync: M199Hsync = nes_mapper_hsync,
                state_reapply: M199StateReapply = nes_mapper_state_reapply,
                write: M199Write = nes_mapper_write,
            },
            200 => nes_mapper200 if (feature = "mapper-all")
                load [nes_mapper200_init]
                state []
                typed []
            {
                init: M200Init = nes_mapper_init,
                write: M200Write = nes_mapper_write,
            },
            201 => nes_mapper201 if (feature = "mapper-all")
                load [nes_mapper201_init]
                state []
                typed []
            {
                init: M201Init = nes_mapper_init,
                write: M201Write = nes_mapper_write,
            },
            202 => nes_mapper202 if (feature = "mapper-all")
                load [nes_mapper202_init]
                state []
                typed []
            {
                init: M202Init = nes_mapper_init,
                write: M202Write = nes_mapper_write,
            },
            203 => nes_mapper203 if (feature = "mapper-all")
                load [nes_mapper203_init]
                state []
                typed []
            {
                init: M203Init = nes_mapper_init,
                write: M203Write = nes_mapper_write,
            },
            204 => nes_mapper204 if (feature = "mapper-all")
                load [nes_mapper204_init]
                state []
                typed []
            {
                init: M204Init = nes_mapper_init,
                write: M204Write = nes_mapper_write,
            },
            205 => nes_mapper205 if (feature = "mapper-all")
                load [nes_mapper205_init]
                state [Mapper205(Mapper205) mapper205 mapper205_ref]
                typed []
            {
                init: M205Init = nes_mapper_init,
                hsync: M205Hsync = nes_mapper_hsync,
                write: M205Write = nes_mapper_write,
                sram: M205Sram = nes_mapper_sram,
            },
            206 => nes_mapper206 if (feature = "mapper-all")
                load [nes_mapper206_init]
                state [Mapper206(Mapper206) mapper206]
                typed []
            {
                init: M206Init = nes_mapper_init,
                write: M206Write = nes_mapper_write,
            },
            207 => nes_mapper207 if (feature = "mapper-all")
                load [nes_mapper207_init]
                state [Mapper207(Mapper207Registers) mapper207 mapper207_ref]
                typed []
            {
                init: M207Init = nes_mapper_init,
                state_reapply: M207StateReapply = nes_mapper_state_reapply,
                sram: M207Sram = nes_mapper_sram,
                read_sram: M207ReadSram = nes_mapper_read_sram,
            },
            208 => nes_mapper208 if (feature = "mapper-all")
                load [nes_mapper208_init]
                state [Mapper208(Mapper208) mapper208 mapper208_ref]
                typed []
            {
                init: M208Init = nes_mapper_init,
                hsync: M208Hsync = nes_mapper_hsync,
                state_reapply: M208StateReapply = nes_mapper_state_reapply,
                write: M208Write = nes_mapper_write,
                sram: M208Sram = nes_mapper_sram,
                apu: M208Apu = nes_mapper_apu,
                read_apu: M208ReadApu = nes_mapper_read_apu,
            },
            209 => nes_mapper209 if (feature = "mapper-all")
                load [nes_mapper209_init]
                state [Mapper209(Mapper209) mapper209 mapper209_ref]
                typed []
            {
                init: M209Init = nes_mapper_init,
                hsync: M209Hsync = nes_mapper_hsync,
                write: M209Write = nes_mapper_write,
            },
            210 => nes_mapper210 if (feature = "mapper-all")
                load [nes_mapper210_init]
                state [Mapper210(Mapper210) mapper210 mapper210_ref]
                typed []
            {
                init: M210Init = nes_mapper_init,
                write: M210Write = nes_mapper_write,
                apu: M210Apu = nes_mapper_apu,
                read_apu: M210ReadApu = nes_mapper_read_apu,
            },
            211 => nes_mapper211 if (feature = "mapper-all")
                load [nes_mapper211_init]
                state [Mapper211(Mapper211) mapper211 mapper211_ref]
                typed []
            {
                init: M211Init = nes_mapper_init,
                hsync: M211Hsync = nes_mapper_hsync,
                write: M211Write = nes_mapper_write,
            },
            212 => nes_mapper212 if (feature = "mapper-all")
                load [nes_mapper212_init]
                state []
                typed []
            {
                init: M212Init = nes_mapper_init,
                write: M212Write = nes_mapper_write,
            },
            215 => nes_mapper215 if (feature = "mapper-all")
                load [nes_mapper215_init]
                state [Mapper215(Mapper215) mapper215 mapper215_ref]
                typed []
            {
                init: M215Init = nes_mapper_init,
                hsync: M215Hsync = nes_mapper_hsync,
                write: M215Write = nes_mapper_write,
                apu: M215Apu = nes_mapper_apu,
            },
            221 => nes_mapper221 if (feature = "mapper-all")
                load [nes_mapper221_init]
                state []
                typed []
            {
                init: M221Init = nes_mapper_init,
                write: M221Write = nes_mapper_write,
            },
            225 => nes_mapper225 if (feature = "mapper-all")
                load [nes_mapper225_init]
                state []
                typed []
            {
                init: M225Init = nes_mapper_init,
                write: M225Write = nes_mapper_write,
            },
            226 => nes_mapper226 if (feature = "mapper-all")
                load [nes_mapper226_init]
                state [Mapper226(Mapper226Registers) mapper226 mapper226_ref]
                typed []
            {
                init: M226Init = nes_mapper_init,
                write: M226Write = nes_mapper_write,
            },
            227 => nes_mapper227 if (feature = "mapper-all")
                load [nes_mapper227_init]
                state []
                typed []
            {
                init: M227Init = nes_mapper_init,
                write: M227Write = nes_mapper_write,
            },
            228 => nes_mapper228 if (feature = "mapper-all")
                load [nes_mapper228_init]
                state []
                typed []
            {
                init: M228Init = nes_mapper_init,
                write: M228Write = nes_mapper_write,
            },
            229 => nes_mapper229 if (feature = "mapper-all")
                load [nes_mapper229_init]
                state [Mapper229(Mapper229Registers) mapper229 mapper229_ref]
                typed []
            {
                init: M229Init = nes_mapper_init,
                state_reapply: M229StateReapply = nes_mapper_state_reapply,
                write: M229Write = nes_mapper_write,
            },
            230 => nes_mapper230 if (feature = "mapper-all")
                load [nes_mapper230_init]
                state [Mapper230(Mapper230Registers) mapper230 mapper230_ref]
                typed []
            {
                init: M230Init = nes_mapper_init,
                state_reapply: M230StateReapply = nes_mapper_state_reapply,
                write: M230Write = nes_mapper_write,
            },
            231 => nes_mapper231 if (feature = "mapper-all")
                load [nes_mapper231_init]
                state [Mapper231(Mapper231Registers) mapper231 mapper231_ref]
                typed []
            {
                init: M231Init = nes_mapper_init,
                state_reapply: M231StateReapply = nes_mapper_state_reapply,
                write: M231Write = nes_mapper_write,
            },
            232 => nes_mapper232 if (feature = "mapper-all")
                load [nes_mapper232_init]
                state [Mapper232(Mapper232Registers) mapper232 mapper232_ref]
                typed []
            {
                init: M232Init = nes_mapper_init,
                write: M232Write = nes_mapper_write,
            },
            233 => nes_mapper233 if (feature = "mapper-all")
                load [nes_mapper233_init]
                state []
                typed []
            {
                init: M233Init = nes_mapper_init,
                write: M233Write = nes_mapper_write,
            },
            234 => nes_mapper234 if (feature = "mapper-all")
                load [nes_mapper234_init]
                state []
                typed []
            {
                init: M234Init = nes_mapper_init,
            },
            235 => nes_mapper235 if (feature = "mapper-all")
                load [nes_mapper235_init]
                state [Mapper235(Mapper235) mapper235 mapper235_ref]
                typed []
            {
                init: M235Init = nes_mapper_init,
                state_reapply: M235StateReapply = nes_mapper_state_reapply,
                write: M235Write = nes_mapper_write,
            },
            240 => nes_mapper240 if (feature = "mapper-all")
                load [nes_mapper240_init]
                state []
                typed []
            {
                init: M240Init = nes_mapper_init,
                apu: M240ApuWrite = nes_mapper_apu_write,
            },
            241 => nes_mapper241 if (feature = "mapper-all")
                load [nes_mapper241_init]
                state []
                typed []
            {
                init: M241Init = nes_mapper_init,
                write: M241Write = nes_mapper_write,
            },
            242 => nes_mapper242 if (feature = "mapper-all")
                load [nes_mapper242_init]
                state [Mapper242(Mapper242) mapper242 mapper242_ref]
                typed []
            {
                init: M242Init = nes_mapper_init,
                state_reapply: M242StateReapply = nes_mapper_state_reapply,
                write: M242Write = nes_mapper_write,
            },
            243 => nes_mapper243 if (feature = "mapper-all")
                load [nes_mapper243_init]
                state [Mapper243(Mapper243) mapper243 mapper243_ref]
                typed []
            {
                init: M243Init = nes_mapper_init,
                apu: M243Apu = nes_mapper_apu,
            },
            244 => nes_mapper244 if (feature = "mapper-all")
                load [nes_mapper244_init]
                state [Mapper244(Mapper244State) mapper244 mapper244_ref]
                typed []
            {
                init: M244Init = nes_mapper_init,
                state_reapply: M244StateReapply = nes_mapper_state_reapply,
                write: M244Write = nes_mapper_write,
            },
            245 => nes_mapper245 if (feature = "mapper-all")
                load [nes_mapper245_init]
                state [Mapper245(Mapper245) mapper245 mapper245_ref]
                typed []
            {
                init: M245Init = nes_mapper_init,
                hsync: M245Hsync = nes_mapper_hsync,
                state_reapply: M245StateReapply = mapper245_state_reapply,
                write: M245Write = nes_mapper_write,
            },
            246 => nes_mapper246 if (feature = "mapper-all")
                load [nes_mapper246_init]
                state [Mapper246(Mapper246Registers) mapper246]
                typed []
            {
                init: M246Init = nes_mapper_init,
                write: M246Write = nes_mapper_write,
                sram: M246Sram = nes_mapper_sram,
            },
            247 => nes_mapper247 if (feature = "mapper-all")
                load [nes_mapper247_init]
                state [Mapper247(Mapper247) mapper247 mapper247_ref]
                typed []
            {
                init: M247Init = nes_mapper_init,
                write: M247Write = nes_mapper_write,
            },
            249 => nes_mapper249 if (feature = "mapper-all")
                load [nes_mapper249_init]
                state [Mapper249(Mapper249) mapper249 mapper249_ref]
                typed []
            {
                init: M249Init = nes_mapper_init,
                hsync: M249Hsync = nes_mapper_hsync,
                state_reapply: M249StateReapply = nes_mapper_state_reapply,
                write: M249Write = nes_mapper_write,
            },
            250 => nes_mapper250 if (feature = "mapper-all")
                load [nes_mapper250_init]
                state [Mapper250(Mapper250) mapper250 mapper250_ref]
                typed []
            {
                init: M250Init = nes_mapper_init,
                hsync: M250Hsync = nes_mapper_hsync,
                write: M250Write = nes_mapper_write,
            },
            251 => nes_mapper251 if (feature = "mapper-all")
                load [nes_mapper251_init]
                state [Mapper251(Mapper251) mapper251 mapper251_ref]
                typed []
            {
                init: M251Init = nes_mapper_init,
                hsync: M251Hsync = nes_mapper_hsync,
                write: M251Write = nes_mapper_write,
                sram: M251Sram = nes_mapper_sram,
            },
            252 => nes_mapper252 if (feature = "mapper-all")
                load [nes_mapper252_init]
                state [Mapper252(Mapper252) mapper252 mapper252_ref]
                typed []
            {
                init: M252Init = nes_mapper_init,
                write: M252Write = nes_mapper_write,
                cpu_clock: M252CpuClock = nes_mapper_cpu_clock,
            },
            253 => nes_mapper253 if (feature = "mapper-all")
                load [nes_mapper253_init]
                state [Mapper253(Mapper253) mapper253 mapper253_ref]
                typed []
            {
                init: M253Init = nes_mapper_init,
                write: M253Write = nes_mapper_write,
                cpu_clock: M253CpuClock = nes_mapper_cpu_clock,
            },
            254 => nes_mapper254 if (feature = "mapper-all")
                load [nes_mapper254_init]
                state [Mapper254(Mapper254) mapper254 mapper254_ref]
                typed []
            {
                init: M254Init = nes_mapper_init,
                hsync: M254Hsync = nes_mapper_hsync,
                state_reapply: M254StateReapply = mapper254_state_reapply,
                write: M254Write = nes_mapper_write,
                sram: M254Sram = nes_mapper_sram,
            },
            255 => nes_mapper255 if (feature = "mapper-all")
                load [nes_mapper255_init]
                state [Mapper255(Mapper255) mapper255 mapper255_ref]
                typed []
            {
                init: M255Init = nes_mapper_init,
                state_reapply: M255StateReapply = nes_mapper_state_reapply,
                write: M255Write = nes_mapper_write,
                apu: M255Apu = nes_mapper_apu,
                read_apu: M255ReadApu = nes_mapper_read_apu,
            },
        }
    };
}
pub(crate) use with_mappers;
