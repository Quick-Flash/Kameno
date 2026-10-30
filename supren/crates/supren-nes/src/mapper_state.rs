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

/// One variant per mapper that keeps state, gated like its module.
#[derive(Clone, Copy)]
pub enum MapperState {
    /// No mapper selected, or one without state.
    None,
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    Mapper4(crate::nes_mapper::nes_mapper4::mapper4_register_t),
    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    Mapper1(crate::nes_mapper::nes_mapper1::mapper1_register_t),
    #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
    Mapper9(crate::nes_mapper::nes_mapper9::mapper9_reg_t),
    #[cfg(feature = "mapper-all")]
    Mapper10(crate::nes_mapper::nes_mapper10::nes_mapper10_t),
    #[cfg(feature = "mapper-all")]
    Mapper235(crate::nes_mapper::nes_mapper235::mapper235_t),
    #[cfg(feature = "mapper-all")]
    Mapper246(crate::nes_mapper::nes_mapper246::mapper246_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper52(crate::nes_mapper::nes_mapper52::mapper52_t),
    #[cfg(feature = "mapper-all")]
    Mapper49(crate::nes_mapper::nes_mapper49::mapper49_t),
    #[cfg(feature = "mapper-all")]
    Mapper205(crate::nes_mapper::nes_mapper205::mapper205_t),
    #[cfg(feature = "mapper-all")]
    Mapper51(crate::nes_mapper::nes_mapper51::mapper51_t),
    #[cfg(feature = "mapper-all")]
    Mapper75(crate::nes_mapper::nes_mapper75::mapper75_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper215(crate::nes_mapper::nes_mapper215::mapper215_t),
    #[cfg(feature = "mapper-all")]
    Mapper105(crate::nes_mapper::nes_mapper105::mapper105_t),
    #[cfg(feature = "mapper-all")]
    Mapper114(crate::nes_mapper::nes_mapper114::mapper114_t),
    #[cfg(feature = "mapper-all")]
    Mapper115(crate::nes_mapper::nes_mapper115::nes_mapper115_t),
    #[cfg(feature = "mapper-all")]
    Mapper144(crate::nes_mapper::nes_mapper144::mapper144_t),
    #[cfg(feature = "mapper-all")]
    Mapper121(crate::nes_mapper::nes_mapper121::mapper121_t),
    #[cfg(feature = "mapper-all")]
    Mapper159(crate::nes_mapper::nes_mapper159::mapper159_t),
    #[cfg(feature = "mapper-all")]
    Mapper163(crate::nes_mapper::nes_mapper163::nes_mapper163_t),
    #[cfg(feature = "mapper-all")]
    Mapper17(crate::nes_mapper::nes_mapper17::nes_mapper17_t),
    #[cfg(feature = "mapper-all")]
    Mapper16(crate::nes_mapper::nes_mapper16::nes_mapper16_t),
    #[cfg(feature = "mapper-all")]
    Mapper189(crate::nes_mapper::nes_mapper189::mapper189_t),
    #[cfg(feature = "mapper-all")]
    Mapper178(crate::nes_mapper::nes_mapper178::mapper178_t),
    #[cfg(feature = "mapper-all")]
    Mapper18(crate::nes_mapper::nes_mapper18::nes_mapper18_t),
    #[cfg(feature = "mapper-all")]
    Mapper187(crate::nes_mapper::nes_mapper187::mapper187_t),
    #[cfg(feature = "mapper-all")]
    Mapper191(crate::nes_mapper::nes_mapper191::mapper191_t),
    #[cfg(feature = "mapper-all")]
    Mapper207(crate::nes_mapper::nes_mapper207::mapper207_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper119(crate::nes_mapper::nes_mapper119::mapper119_t),
    #[cfg(feature = "mapper-all")]
    Mapper104(crate::nes_mapper::nes_mapper104::mapper104_t),
    #[cfg(feature = "mapper-all")]
    Mapper111(crate::nes_mapper::nes_mapper111::mapper111_t),
    #[cfg(feature = "mapper-all")]
    Mapper133(crate::nes_mapper::nes_mapper133::mapper133_t),
    #[cfg(feature = "mapper-all")]
    Mapper132(crate::nes_mapper::nes_mapper132::mapper132_t),
    #[cfg(feature = "mapper-all")]
    Mapper149(crate::nes_mapper::nes_mapper149::mapper149_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper136(crate::nes_mapper::nes_mapper136::mapper136_t),
    #[cfg(feature = "mapper-all")]
    Mapper143(crate::nes_mapper::nes_mapper143::mapper143_t),
    #[cfg(feature = "mapper-all")]
    Mapper147(crate::nes_mapper::nes_mapper147::mapper147_t),
    #[cfg(feature = "mapper-all")]
    Mapper138(crate::nes_mapper::nes_mapper138::mapper138_t),
    #[cfg(feature = "mapper-all")]
    Mapper154(crate::nes_mapper::nes_mapper154::mapper154_t),
    #[cfg(feature = "mapper-all")]
    Mapper151(crate::nes_mapper::nes_mapper151::mapper151_t),
    #[cfg(feature = "mapper-all")]
    Mapper153(crate::nes_mapper::nes_mapper153::mapper153_t),
    #[cfg(feature = "mapper-all")]
    Mapper150(crate::nes_mapper::nes_mapper150::mapper150_t),
    #[cfg(feature = "mapper-all")]
    Mapper155(crate::nes_mapper::nes_mapper155::mapper155_t),
    #[cfg(feature = "mapper-all")]
    Mapper31(crate::nes_mapper::nes_mapper31::mapper31_state_t),
    #[cfg(feature = "mapper-all")]
    Mapper139(crate::nes_mapper::nes_mapper139::mapper139_t),
    #[cfg(feature = "mapper-all")]
    Mapper158(crate::nes_mapper::nes_mapper158::mapper158_t),
    #[cfg(feature = "mapper-all")]
    Mapper137(crate::nes_mapper::nes_mapper137::mapper137_t),
    #[cfg(feature = "mapper-all")]
    Mapper141(crate::nes_mapper::nes_mapper141::mapper141_t),
    #[cfg(feature = "mapper-all")]
    Mapper142(crate::nes_mapper::nes_mapper142::mapper142_t),
    #[cfg(feature = "mapper-all")]
    Mapper12(crate::nes_mapper::nes_mapper12::mapper12_t),
    #[cfg(feature = "mapper-all")]
    Mapper117(crate::nes_mapper::nes_mapper117::mapper117_t),
    #[cfg(feature = "mapper-all")]
    Mapper112(crate::nes_mapper::nes_mapper112::mapper112_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper80(crate::nes_mapper::nes_mapper80::mapper80_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper116(crate::nes_mapper::nes_mapper116::mapper116_t),
    #[cfg(feature = "mapper-all")]
    Mapper162(crate::nes_mapper::nes_mapper162::mapper162_t),
    #[cfg(feature = "mapper-all")]
    Mapper72(crate::nes_mapper::nes_mapper72::mapper72_reg_t),
    #[cfg(feature = "mapper-all")]
    Mapper171(crate::nes_mapper::nes_mapper171::mapper171_t),
    #[cfg(feature = "mapper-all")]
    Mapper232(crate::nes_mapper::nes_mapper232::mapper232_reg_t),
    #[cfg(feature = "mapper-all")]
    Mapper244(crate::nes_mapper::nes_mapper244::mapper244_state_t),
    #[cfg(feature = "mapper-all")]
    Mapper36(crate::nes_mapper::nes_mapper36::mapper36_t),
    #[cfg(feature = "mapper-all")]
    Mapper46(crate::nes_mapper::nes_mapper46::mapper46_reg_t),
    #[cfg(feature = "mapper-all")]
    Mapper50(crate::nes_mapper::nes_mapper50::mapper50_t),
    #[cfg(feature = "mapper-all")]
    Mapper243(crate::nes_mapper::nes_mapper243::mapper243_t),
    #[cfg(feature = "mapper-all")]
    Mapper247(crate::nes_mapper::nes_mapper247::mapper247_t),
    #[cfg(feature = "mapper-all")]
    Mapper172(crate::nes_mapper::nes_mapper172::mapper172_t),
    #[cfg(feature = "mapper-all")]
    Mapper70(crate::nes_mapper::nes_mapper70::nes_mapper70_t),
    #[cfg(feature = "mapper-all")]
    Mapper173(crate::nes_mapper::nes_mapper173::mapper173_t),
    #[cfg(feature = "mapper-all")]
    Mapper41(crate::nes_mapper::nes_mapper41::mapper41_t),
    #[cfg(feature = "mapper-all")]
    Mapper231(crate::nes_mapper::nes_mapper231::mapper231_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper242(crate::nes_mapper::nes_mapper242::mapper242_t),
    #[cfg(feature = "mapper-all")]
    Mapper164(crate::nes_mapper::nes_mapper164::nes_mapper164_t),
    #[cfg(feature = "mapper-all")]
    Mapper230(crate::nes_mapper::nes_mapper230::mapper230_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper229(crate::nes_mapper::nes_mapper229::mapper229_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper62(crate::nes_mapper::nes_mapper62::mapper62_t),
    #[cfg(feature = "mapper-all")]
    Mapper166(crate::nes_mapper::nes_mapper166::mapper166_t),
    #[cfg(feature = "mapper-all")]
    Mapper40(crate::nes_mapper::nes_mapper40::mapper40_t),
    #[cfg(feature = "mapper-all")]
    Mapper57(crate::nes_mapper::nes_mapper57::mapper57_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper76(crate::nes_mapper::nes_mapper76::mapper76_t),
    #[cfg(feature = "mapper-all")]
    Mapper42(crate::nes_mapper::nes_mapper42::mapper42_t),
    #[cfg(feature = "mapper-all")]
    Mapper167(crate::nes_mapper::nes_mapper167::mapper167_t),
    #[cfg(feature = "mapper-all")]
    Mapper226(crate::nes_mapper::nes_mapper226::mapper226_reg_t),
    #[cfg(feature = "mapper-all")]
    Mapper13(crate::nes_mapper::nes_mapper13::mapper13_state_t),
    #[cfg(feature = "mapper-all")]
    Mapper96(crate::nes_mapper::nes_mapper96::mapper96_register),
    #[cfg(feature = "mapper-all")]
    Mapper91(crate::nes_mapper::nes_mapper91::mapper91_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper73(crate::nes_mapper::nes_mapper73::mapper73_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper83(crate::nes_mapper::nes_mapper83::mapper83_t),
    #[cfg(feature = "mapper-all")]
    Mapper95(crate::nes_mapper::nes_mapper95::mapper95_t),
    #[cfg(feature = "mapper-all")]
    Mapper85(crate::nes_mapper::nes_mapper85::mapper85_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper90(crate::nes_mapper::nes_mapper90::mapper90_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper192(crate::nes_mapper::nes_mapper192::nes_mapper192_t),
    #[cfg(feature = "mapper-all")]
    Mapper74(crate::nes_mapper::nes_mapper74::nes_mapper74_t),
    #[cfg(feature = "mapper-all")]
    Mapper77(crate::nes_mapper::nes_mapper77::nes_mapper77_t),
    #[cfg(feature = "mapper-all")]
    Mapper64(crate::nes_mapper::nes_mapper64::nes_mapper64_t),
    #[cfg(feature = "mapper-all")]
    Mapper47(crate::nes_mapper::nes_mapper47::mapper47_t),
    #[cfg(feature = "mapper-all")]
    Mapper254(crate::nes_mapper::nes_mapper254::mapper254_t),
    #[cfg(feature = "mapper-all")]
    Mapper195(crate::nes_mapper::nes_mapper195::nes_mapper195_t),
    #[cfg(feature = "mapper-all")]
    Mapper69(crate::nes_mapper::nes_mapper69::nes_mapper69_t),
    #[cfg(feature = "mapper-all")]
    Mapper30(crate::nes_mapper::nes_mapper30::mapper30_t),
    #[cfg(feature = "mapper-all")]
    Mapper168(crate::nes_mapper::nes_mapper168::mapper168_register),
    #[cfg(feature = "mapper-all")]
    Mapper165(crate::nes_mapper::nes_mapper165::mapper165_t),
    #[cfg(feature = "mapper-all")]
    Mapper176(crate::nes_mapper::nes_mapper176::mapper176_t),
    #[cfg(feature = "mapper-all")]
    Mapper19(crate::nes_mapper::nes_mapper19::nes_mapper19_t),
    #[cfg(feature = "mapper-all")]
    Mapper198(crate::nes_mapper::nes_mapper198::mapper198_t),
    #[cfg(feature = "mapper-all")]
    Mapper209(crate::nes_mapper::nes_mapper209::mapper209_t),
    #[cfg(feature = "mapper-all")]
    Mapper211(crate::nes_mapper::nes_mapper211::mapper211_t),
    #[cfg(feature = "mapper-all")]
    Mapper245(crate::nes_mapper::nes_mapper245::mapper245_t),
    #[cfg(feature = "mapper-all")]
    Mapper25(crate::nes_mapper::nes_mapper25::mapper25_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper21(crate::nes_mapper::nes_mapper21::mapper21_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper24(crate::nes_mapper::nes_mapper24::mapper24_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper23(crate::nes_mapper::nes_mapper23::mapper23_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper26(crate::nes_mapper::nes_mapper26::mapper26_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper32(crate::nes_mapper::nes_mapper32::mapper32_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper253(crate::nes_mapper::nes_mapper253::mapper253_t),
    #[cfg(feature = "mapper-all")]
    Mapper45(crate::nes_mapper::nes_mapper45::mapper45_t),
    #[cfg(feature = "mapper-all")]
    Mapper6(crate::nes_mapper::nes_mapper6::mapper6_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper68(crate::nes_mapper::nes_mapper68::nes_mapper68_t),
    #[cfg(feature = "mapper-all")]
    Mapper5(crate::nes_mapper::nes_mapper5::mapper5_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper199(crate::nes_mapper::nes_mapper199::mapper199_t),
    #[cfg(feature = "mapper-all")]
    Mapper22(crate::nes_mapper::nes_mapper22::mapper22_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper99(crate::nes_mapper::nes_mapper99::mapper99_t),
    #[cfg(feature = "mapper-all")]
    Mapper33(crate::nes_mapper::nes_mapper33::mapper33_t),
    #[cfg(feature = "mapper-all")]
    Mapper65(crate::nes_mapper::nes_mapper65::nes_mapper65_t),
    #[cfg(feature = "mapper-all")]
    Mapper206(crate::nes_mapper::nes_mapper206::mapper206_t),
    #[cfg(feature = "mapper-all")]
    Mapper67(crate::nes_mapper::nes_mapper67::nes_mapper67_t),
    #[cfg(feature = "mapper-all")]
    Mapper88(crate::nes_mapper::nes_mapper88::mapper88_register_t),
    #[cfg(feature = "mapper-all")]
    Mapper210(crate::nes_mapper::nes_mapper210::mapper210_t),
    #[cfg(feature = "mapper-all")]
    Mapper28(crate::nes_mapper::nes_mapper28::mapper28_t),
    #[cfg(feature = "mapper-all")]
    Mapper82(crate::nes_mapper::nes_mapper82::mapper82_register),
    #[cfg(feature = "mapper-all")]
    Mapper118(crate::nes_mapper::nes_mapper118::mapper118_t),
    #[cfg(feature = "mapper-all")]
    Mapper252(crate::nes_mapper::nes_mapper252::mapper252_t),
    #[cfg(feature = "mapper-all")]
    Mapper196(crate::nes_mapper::nes_mapper196::mapper196_t),
    #[cfg(feature = "mapper-all")]
    Mapper197(crate::nes_mapper::nes_mapper197::mapper197_t),
    #[cfg(feature = "mapper-all")]
    Mapper249(crate::nes_mapper::nes_mapper249::mapper249_t),
    #[cfg(feature = "mapper-all")]
    Mapper48(crate::nes_mapper::nes_mapper48::mapper48_t),
    #[cfg(feature = "mapper-all")]
    Mapper251(crate::nes_mapper::nes_mapper251::mapper251_t),
    #[cfg(feature = "mapper-all")]
    Mapper194(crate::nes_mapper::nes_mapper194::mapper194_t),
    #[cfg(feature = "mapper-all")]
    Mapper250(crate::nes_mapper::nes_mapper250::mapper250_t),
    #[cfg(feature = "mapper-all")]
    Mapper44(crate::nes_mapper::nes_mapper44::mapper44_t),
    #[cfg(feature = "mapper-all")]
    Mapper37(crate::nes_mapper::nes_mapper37::mapper37_t),
    #[cfg(feature = "mapper-all")]
    Mapper255(crate::nes_mapper::nes_mapper255::mapper255_t),
    #[cfg(feature = "mapper-all")]
    Mapper208(crate::nes_mapper::nes_mapper208::mapper208_t),
}

impl MapperState {
    /// Mapper 31's PRG buffer; empty while another mapper is selected.
    #[cfg(feature = "mapper-all")]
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
            Self::Mapper168(state) => Some(&state.chr_ram),
            Self::Mapper165(state) => Some(&state.chr_ram),
            Self::Mapper192(state) => Some(&state.chr_ram),
            Self::Mapper195(state) => Some(&state.chr_ram),
            Self::Mapper199(state) => Some(&state.chr_ram),
            Self::Mapper96(state) => Some(&state.chr_ram),
            Self::Mapper119(state) => Some(&state.chr_ram),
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
            Self::Mapper168(state) => Some(&mut state.chr_ram),
            Self::Mapper165(state) => Some(&mut state.chr_ram),
            Self::Mapper192(state) => Some(&mut state.chr_ram),
            Self::Mapper195(state) => Some(&mut state.chr_ram),
            Self::Mapper199(state) => Some(&mut state.chr_ram),
            Self::Mapper96(state) => Some(&mut state.chr_ram),
            Self::Mapper119(state) => Some(&mut state.chr_ram),
            Self::Mapper176(state) => Some(&mut state.wram),
            Self::Mapper191(state) => Some(&mut state.chr_ram),
            Self::Mapper77(state) => Some(&mut state.chr_ram),
            Self::Mapper85(state) => Some(&mut state.chr_ram),
            Self::Mapper163(state) => Some(&mut state.chr_ram),
            Self::Mapper254(state) => Some(&mut state.chr_ram),
            _ => None,
        }
    }
    /// Selects mapper `number`'s state, all zero as on power-up, or `None`
    /// for a mapper without state. Each arm writes straight into `self`, so
    /// no state (up to 64 KiB) passes through a temporary.
    pub(crate) fn select(&mut self, number: u16) {
        // SAFETY: every variant's state is integers and arrays of them.
        match number {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            1 => *self = Self::Mapper1(unsafe { Self::zeroed() }),
            #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
            4 => *self = Self::Mapper4(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            5 => *self = Self::Mapper5(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            6 => *self = Self::Mapper6(unsafe { Self::zeroed() }),
            #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
            9 => *self = Self::Mapper9(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            10 => *self = Self::Mapper10(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            12 => *self = Self::Mapper12(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            13 => *self = Self::Mapper13(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            16 => *self = Self::Mapper16(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            17 => *self = Self::Mapper17(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            18 => *self = Self::Mapper18(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            19 => *self = Self::Mapper19(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            21 => *self = Self::Mapper21(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            22 => *self = Self::Mapper22(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            23 => *self = Self::Mapper23(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            24 => *self = Self::Mapper24(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            25 => *self = Self::Mapper25(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            26 => *self = Self::Mapper26(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            28 => *self = Self::Mapper28(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            30 => *self = Self::Mapper30(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            31 => *self = Self::Mapper31(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            32 => *self = Self::Mapper32(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            33 => *self = Self::Mapper33(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            36 => *self = Self::Mapper36(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            37 => *self = Self::Mapper37(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            40 => *self = Self::Mapper40(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            41 => *self = Self::Mapper41(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            42 => *self = Self::Mapper42(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            44 => *self = Self::Mapper44(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            45 => *self = Self::Mapper45(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            46 => *self = Self::Mapper46(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            47 => *self = Self::Mapper47(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            48 => *self = Self::Mapper48(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            49 => *self = Self::Mapper49(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            50 => *self = Self::Mapper50(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            51 => *self = Self::Mapper51(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            52 => *self = Self::Mapper52(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            57 => *self = Self::Mapper57(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            62 => *self = Self::Mapper62(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            64 => *self = Self::Mapper64(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            65 => *self = Self::Mapper65(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            67 => *self = Self::Mapper67(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            68 => *self = Self::Mapper68(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            69 => *self = Self::Mapper69(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            70 => *self = Self::Mapper70(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            72 => *self = Self::Mapper72(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            73 => *self = Self::Mapper73(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            74 => *self = Self::Mapper74(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            75 => *self = Self::Mapper75(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            76 => *self = Self::Mapper76(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            77 => *self = Self::Mapper77(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            80 => *self = Self::Mapper80(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            82 => *self = Self::Mapper82(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            83 => *self = Self::Mapper83(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            85 => *self = Self::Mapper85(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            88 => *self = Self::Mapper88(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            90 => *self = Self::Mapper90(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            91 => *self = Self::Mapper91(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            95 => *self = Self::Mapper95(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            96 => *self = Self::Mapper96(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            99 => *self = Self::Mapper99(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            104 => *self = Self::Mapper104(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            105 => *self = Self::Mapper105(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            111 => *self = Self::Mapper111(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            112 => *self = Self::Mapper112(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            114 => *self = Self::Mapper114(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            115 => *self = Self::Mapper115(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            116 => *self = Self::Mapper116(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            117 => *self = Self::Mapper117(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            118 => *self = Self::Mapper118(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            119 => *self = Self::Mapper119(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            121 => *self = Self::Mapper121(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            132 => *self = Self::Mapper132(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            133 => *self = Self::Mapper133(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            136 => *self = Self::Mapper136(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            137 => *self = Self::Mapper137(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            138 => *self = Self::Mapper138(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            139 => *self = Self::Mapper139(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            141 => *self = Self::Mapper141(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            142 => *self = Self::Mapper142(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            143 => *self = Self::Mapper143(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            144 => *self = Self::Mapper144(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            147 => *self = Self::Mapper147(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            149 => *self = Self::Mapper149(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            150 => *self = Self::Mapper150(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            151 => *self = Self::Mapper151(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            153 => *self = Self::Mapper153(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            154 => *self = Self::Mapper154(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            155 => *self = Self::Mapper155(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            158 => *self = Self::Mapper158(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            159 => *self = Self::Mapper159(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            162 => *self = Self::Mapper162(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            163 => *self = Self::Mapper163(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            164 => *self = Self::Mapper164(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            165 => *self = Self::Mapper165(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            166 => *self = Self::Mapper166(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            167 => *self = Self::Mapper167(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            168 => *self = Self::Mapper168(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            171 => *self = Self::Mapper171(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            172 => *self = Self::Mapper172(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            173 => *self = Self::Mapper173(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            176 => *self = Self::Mapper176(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            178 => *self = Self::Mapper178(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            187 => *self = Self::Mapper187(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            189 => *self = Self::Mapper189(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            191 => *self = Self::Mapper191(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            192 => *self = Self::Mapper192(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            194 => *self = Self::Mapper194(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            195 => *self = Self::Mapper195(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            196 => *self = Self::Mapper196(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            197 => *self = Self::Mapper197(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            198 => *self = Self::Mapper198(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            199 => *self = Self::Mapper199(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            205 => *self = Self::Mapper205(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            206 => *self = Self::Mapper206(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            207 => *self = Self::Mapper207(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            208 => *self = Self::Mapper208(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            209 => *self = Self::Mapper209(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            210 => *self = Self::Mapper210(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            211 => *self = Self::Mapper211(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            215 => *self = Self::Mapper215(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            226 => *self = Self::Mapper226(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            229 => *self = Self::Mapper229(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            230 => *self = Self::Mapper230(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            231 => *self = Self::Mapper231(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            232 => *self = Self::Mapper232(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            235 => *self = Self::Mapper235(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            242 => *self = Self::Mapper242(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            243 => *self = Self::Mapper243(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            244 => *self = Self::Mapper244(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            245 => *self = Self::Mapper245(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            246 => *self = Self::Mapper246(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            247 => *self = Self::Mapper247(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            249 => *self = Self::Mapper249(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            250 => *self = Self::Mapper250(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            251 => *self = Self::Mapper251(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            252 => *self = Self::Mapper252(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            253 => *self = Self::Mapper253(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            254 => *self = Self::Mapper254(unsafe { Self::zeroed() }),
            #[cfg(feature = "mapper-all")]
            255 => *self = Self::Mapper255(unsafe { Self::zeroed() }),
            _ => *self = Self::None,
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

    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    /// Mapper 4's state.
    ///
    /// # Safety
    /// Mapper 4 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper4(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper4::mapper4_register_t {
        match self {
            Self::Mapper4(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    /// Mapper 4's state.
    ///
    /// # Safety
    /// Mapper 4 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper4_ref(&self) -> &crate::nes_mapper::nes_mapper4::mapper4_register_t {
        match self {
            Self::Mapper4(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    /// Mapper 1's state.
    ///
    /// # Safety
    /// Mapper 1 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper1(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper1::mapper1_register_t {
        match self {
            Self::Mapper1(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    /// Mapper 1's state.
    ///
    /// # Safety
    /// Mapper 1 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper1_ref(&self) -> &crate::nes_mapper::nes_mapper1::mapper1_register_t {
        match self {
            Self::Mapper1(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
    /// Mapper 9's state.
    ///
    /// # Safety
    /// Mapper 9 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper9(&mut self) -> &mut crate::nes_mapper::nes_mapper9::mapper9_reg_t {
        match self {
            Self::Mapper9(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
    /// Mapper 9's state.
    ///
    /// # Safety
    /// Mapper 9 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper9_ref(&self) -> &crate::nes_mapper::nes_mapper9::mapper9_reg_t {
        match self {
            Self::Mapper9(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 10's state.
    ///
    /// # Safety
    /// Mapper 10 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper10(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper10::nes_mapper10_t {
        match self {
            Self::Mapper10(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 10's state.
    ///
    /// # Safety
    /// Mapper 10 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper10_ref(&self) -> &crate::nes_mapper::nes_mapper10::nes_mapper10_t {
        match self {
            Self::Mapper10(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 235's state.
    ///
    /// # Safety
    /// Mapper 235 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper235(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper235::mapper235_t {
        match self {
            Self::Mapper235(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 235's state.
    ///
    /// # Safety
    /// Mapper 235 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper235_ref(&self) -> &crate::nes_mapper::nes_mapper235::mapper235_t {
        match self {
            Self::Mapper235(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 246's state.
    ///
    /// # Safety
    /// Mapper 246 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper246(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper246::mapper246_register_t {
        match self {
            Self::Mapper246(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 246's state.
    ///
    /// # Safety
    /// Mapper 246 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper246_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper246::mapper246_register_t {
        match self {
            Self::Mapper246(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 52's state.
    ///
    /// # Safety
    /// Mapper 52 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper52(&mut self) -> &mut crate::nes_mapper::nes_mapper52::mapper52_t {
        match self {
            Self::Mapper52(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 52's state.
    ///
    /// # Safety
    /// Mapper 52 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper52_ref(&self) -> &crate::nes_mapper::nes_mapper52::mapper52_t {
        match self {
            Self::Mapper52(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 49's state.
    ///
    /// # Safety
    /// Mapper 49 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper49(&mut self) -> &mut crate::nes_mapper::nes_mapper49::mapper49_t {
        match self {
            Self::Mapper49(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 49's state.
    ///
    /// # Safety
    /// Mapper 49 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper49_ref(&self) -> &crate::nes_mapper::nes_mapper49::mapper49_t {
        match self {
            Self::Mapper49(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 205's state.
    ///
    /// # Safety
    /// Mapper 205 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper205(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper205::mapper205_t {
        match self {
            Self::Mapper205(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 205's state.
    ///
    /// # Safety
    /// Mapper 205 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper205_ref(&self) -> &crate::nes_mapper::nes_mapper205::mapper205_t {
        match self {
            Self::Mapper205(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 51's state.
    ///
    /// # Safety
    /// Mapper 51 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper51(&mut self) -> &mut crate::nes_mapper::nes_mapper51::mapper51_t {
        match self {
            Self::Mapper51(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 51's state.
    ///
    /// # Safety
    /// Mapper 51 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper51_ref(&self) -> &crate::nes_mapper::nes_mapper51::mapper51_t {
        match self {
            Self::Mapper51(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 75's state.
    ///
    /// # Safety
    /// Mapper 75 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper75(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper75::mapper75_register_t {
        match self {
            Self::Mapper75(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 75's state.
    ///
    /// # Safety
    /// Mapper 75 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper75_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper75::mapper75_register_t {
        match self {
            Self::Mapper75(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 215's state.
    ///
    /// # Safety
    /// Mapper 215 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper215(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper215::mapper215_t {
        match self {
            Self::Mapper215(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 215's state.
    ///
    /// # Safety
    /// Mapper 215 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper215_ref(&self) -> &crate::nes_mapper::nes_mapper215::mapper215_t {
        match self {
            Self::Mapper215(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 105's state.
    ///
    /// # Safety
    /// Mapper 105 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper105(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper105::mapper105_t {
        match self {
            Self::Mapper105(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 105's state.
    ///
    /// # Safety
    /// Mapper 105 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper105_ref(&self) -> &crate::nes_mapper::nes_mapper105::mapper105_t {
        match self {
            Self::Mapper105(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 114's state.
    ///
    /// # Safety
    /// Mapper 114 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper114(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper114::mapper114_t {
        match self {
            Self::Mapper114(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 114's state.
    ///
    /// # Safety
    /// Mapper 114 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper114_ref(&self) -> &crate::nes_mapper::nes_mapper114::mapper114_t {
        match self {
            Self::Mapper114(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 115's state.
    ///
    /// # Safety
    /// Mapper 115 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper115(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper115::nes_mapper115_t {
        match self {
            Self::Mapper115(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 115's state.
    ///
    /// # Safety
    /// Mapper 115 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper115_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper115::nes_mapper115_t {
        match self {
            Self::Mapper115(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 144's state.
    ///
    /// # Safety
    /// Mapper 144 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper144(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper144::mapper144_t {
        match self {
            Self::Mapper144(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 144's state.
    ///
    /// # Safety
    /// Mapper 144 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper144_ref(&self) -> &crate::nes_mapper::nes_mapper144::mapper144_t {
        match self {
            Self::Mapper144(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 121's state.
    ///
    /// # Safety
    /// Mapper 121 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper121(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper121::mapper121_t {
        match self {
            Self::Mapper121(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 121's state.
    ///
    /// # Safety
    /// Mapper 121 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper121_ref(&self) -> &crate::nes_mapper::nes_mapper121::mapper121_t {
        match self {
            Self::Mapper121(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 159's state.
    ///
    /// # Safety
    /// Mapper 159 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper159(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper159::mapper159_t {
        match self {
            Self::Mapper159(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 159's state.
    ///
    /// # Safety
    /// Mapper 159 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper159_ref(&self) -> &crate::nes_mapper::nes_mapper159::mapper159_t {
        match self {
            Self::Mapper159(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 163's state.
    ///
    /// # Safety
    /// Mapper 163 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper163(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper163::nes_mapper163_t {
        match self {
            Self::Mapper163(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 163's state.
    ///
    /// # Safety
    /// Mapper 163 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper163_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper163::nes_mapper163_t {
        match self {
            Self::Mapper163(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 17's state.
    ///
    /// # Safety
    /// Mapper 17 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper17(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper17::nes_mapper17_t {
        match self {
            Self::Mapper17(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 17's state.
    ///
    /// # Safety
    /// Mapper 17 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper17_ref(&self) -> &crate::nes_mapper::nes_mapper17::nes_mapper17_t {
        match self {
            Self::Mapper17(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 16's state.
    ///
    /// # Safety
    /// Mapper 16 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper16(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper16::nes_mapper16_t {
        match self {
            Self::Mapper16(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 16's state.
    ///
    /// # Safety
    /// Mapper 16 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper16_ref(&self) -> &crate::nes_mapper::nes_mapper16::nes_mapper16_t {
        match self {
            Self::Mapper16(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 189's state.
    ///
    /// # Safety
    /// Mapper 189 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper189(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper189::mapper189_t {
        match self {
            Self::Mapper189(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 189's state.
    ///
    /// # Safety
    /// Mapper 189 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper189_ref(&self) -> &crate::nes_mapper::nes_mapper189::mapper189_t {
        match self {
            Self::Mapper189(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 178's state.
    ///
    /// # Safety
    /// Mapper 178 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper178(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper178::mapper178_t {
        match self {
            Self::Mapper178(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 178's state.
    ///
    /// # Safety
    /// Mapper 178 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper178_ref(&self) -> &crate::nes_mapper::nes_mapper178::mapper178_t {
        match self {
            Self::Mapper178(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 18's state.
    ///
    /// # Safety
    /// Mapper 18 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper18(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper18::nes_mapper18_t {
        match self {
            Self::Mapper18(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 18's state.
    ///
    /// # Safety
    /// Mapper 18 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper18_ref(&self) -> &crate::nes_mapper::nes_mapper18::nes_mapper18_t {
        match self {
            Self::Mapper18(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 187's state.
    ///
    /// # Safety
    /// Mapper 187 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper187(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper187::mapper187_t {
        match self {
            Self::Mapper187(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 187's state.
    ///
    /// # Safety
    /// Mapper 187 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper187_ref(&self) -> &crate::nes_mapper::nes_mapper187::mapper187_t {
        match self {
            Self::Mapper187(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 191's state.
    ///
    /// # Safety
    /// Mapper 191 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper191(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper191::mapper191_t {
        match self {
            Self::Mapper191(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 191's state.
    ///
    /// # Safety
    /// Mapper 191 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper191_ref(&self) -> &crate::nes_mapper::nes_mapper191::mapper191_t {
        match self {
            Self::Mapper191(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 207's state.
    ///
    /// # Safety
    /// Mapper 207 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper207(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper207::mapper207_register_t {
        match self {
            Self::Mapper207(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 207's state.
    ///
    /// # Safety
    /// Mapper 207 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper207_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper207::mapper207_register_t {
        match self {
            Self::Mapper207(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 119's state.
    ///
    /// # Safety
    /// Mapper 119 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper119(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper119::mapper119_t {
        match self {
            Self::Mapper119(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 119's state.
    ///
    /// # Safety
    /// Mapper 119 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper119_ref(&self) -> &crate::nes_mapper::nes_mapper119::mapper119_t {
        match self {
            Self::Mapper119(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 104's state.
    ///
    /// # Safety
    /// Mapper 104 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper104(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper104::mapper104_t {
        match self {
            Self::Mapper104(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 104's state.
    ///
    /// # Safety
    /// Mapper 104 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper104_ref(&self) -> &crate::nes_mapper::nes_mapper104::mapper104_t {
        match self {
            Self::Mapper104(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 111's state.
    ///
    /// # Safety
    /// Mapper 111 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper111(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper111::mapper111_t {
        match self {
            Self::Mapper111(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 111's state.
    ///
    /// # Safety
    /// Mapper 111 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper111_ref(&self) -> &crate::nes_mapper::nes_mapper111::mapper111_t {
        match self {
            Self::Mapper111(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 133's state.
    ///
    /// # Safety
    /// Mapper 133 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper133(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper133::mapper133_t {
        match self {
            Self::Mapper133(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 133's state.
    ///
    /// # Safety
    /// Mapper 133 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper133_ref(&self) -> &crate::nes_mapper::nes_mapper133::mapper133_t {
        match self {
            Self::Mapper133(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 132's state.
    ///
    /// # Safety
    /// Mapper 132 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper132(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper132::mapper132_t {
        match self {
            Self::Mapper132(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 132's state.
    ///
    /// # Safety
    /// Mapper 132 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper132_ref(&self) -> &crate::nes_mapper::nes_mapper132::mapper132_t {
        match self {
            Self::Mapper132(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 149's state.
    ///
    /// # Safety
    /// Mapper 149 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper149(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper149::mapper149_register_t {
        match self {
            Self::Mapper149(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 149's state.
    ///
    /// # Safety
    /// Mapper 149 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper149_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper149::mapper149_register_t {
        match self {
            Self::Mapper149(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 136's state.
    ///
    /// # Safety
    /// Mapper 136 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper136(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper136::mapper136_t {
        match self {
            Self::Mapper136(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 136's state.
    ///
    /// # Safety
    /// Mapper 136 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper136_ref(&self) -> &crate::nes_mapper::nes_mapper136::mapper136_t {
        match self {
            Self::Mapper136(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 143's state.
    ///
    /// # Safety
    /// Mapper 143 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper143(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper143::mapper143_t {
        match self {
            Self::Mapper143(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 143's state.
    ///
    /// # Safety
    /// Mapper 143 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper143_ref(&self) -> &crate::nes_mapper::nes_mapper143::mapper143_t {
        match self {
            Self::Mapper143(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 147's state.
    ///
    /// # Safety
    /// Mapper 147 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper147(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper147::mapper147_t {
        match self {
            Self::Mapper147(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 147's state.
    ///
    /// # Safety
    /// Mapper 147 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper147_ref(&self) -> &crate::nes_mapper::nes_mapper147::mapper147_t {
        match self {
            Self::Mapper147(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 138's state.
    ///
    /// # Safety
    /// Mapper 138 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper138(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper138::mapper138_t {
        match self {
            Self::Mapper138(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 138's state.
    ///
    /// # Safety
    /// Mapper 138 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper138_ref(&self) -> &crate::nes_mapper::nes_mapper138::mapper138_t {
        match self {
            Self::Mapper138(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 154's state.
    ///
    /// # Safety
    /// Mapper 154 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper154(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper154::mapper154_t {
        match self {
            Self::Mapper154(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 154's state.
    ///
    /// # Safety
    /// Mapper 154 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper154_ref(&self) -> &crate::nes_mapper::nes_mapper154::mapper154_t {
        match self {
            Self::Mapper154(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 151's state.
    ///
    /// # Safety
    /// Mapper 151 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper151(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper151::mapper151_t {
        match self {
            Self::Mapper151(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 151's state.
    ///
    /// # Safety
    /// Mapper 151 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper151_ref(&self) -> &crate::nes_mapper::nes_mapper151::mapper151_t {
        match self {
            Self::Mapper151(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 153's state.
    ///
    /// # Safety
    /// Mapper 153 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper153(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper153::mapper153_t {
        match self {
            Self::Mapper153(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 153's state.
    ///
    /// # Safety
    /// Mapper 153 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper153_ref(&self) -> &crate::nes_mapper::nes_mapper153::mapper153_t {
        match self {
            Self::Mapper153(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 150's state.
    ///
    /// # Safety
    /// Mapper 150 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper150(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper150::mapper150_t {
        match self {
            Self::Mapper150(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 150's state.
    ///
    /// # Safety
    /// Mapper 150 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper150_ref(&self) -> &crate::nes_mapper::nes_mapper150::mapper150_t {
        match self {
            Self::Mapper150(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 155's state.
    ///
    /// # Safety
    /// Mapper 155 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper155(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper155::mapper155_t {
        match self {
            Self::Mapper155(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 155's state.
    ///
    /// # Safety
    /// Mapper 155 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper155_ref(&self) -> &crate::nes_mapper::nes_mapper155::mapper155_t {
        match self {
            Self::Mapper155(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 31's state.
    ///
    /// # Safety
    /// Mapper 31 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper31(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper31::mapper31_state_t {
        match self {
            Self::Mapper31(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 31's state.
    ///
    /// # Safety
    /// Mapper 31 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper31_ref(&self) -> &crate::nes_mapper::nes_mapper31::mapper31_state_t {
        match self {
            Self::Mapper31(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 139's state.
    ///
    /// # Safety
    /// Mapper 139 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper139(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper139::mapper139_t {
        match self {
            Self::Mapper139(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 139's state.
    ///
    /// # Safety
    /// Mapper 139 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper139_ref(&self) -> &crate::nes_mapper::nes_mapper139::mapper139_t {
        match self {
            Self::Mapper139(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 158's state.
    ///
    /// # Safety
    /// Mapper 158 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper158(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper158::mapper158_t {
        match self {
            Self::Mapper158(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 158's state.
    ///
    /// # Safety
    /// Mapper 158 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper158_ref(&self) -> &crate::nes_mapper::nes_mapper158::mapper158_t {
        match self {
            Self::Mapper158(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 137's state.
    ///
    /// # Safety
    /// Mapper 137 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper137(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper137::mapper137_t {
        match self {
            Self::Mapper137(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 137's state.
    ///
    /// # Safety
    /// Mapper 137 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper137_ref(&self) -> &crate::nes_mapper::nes_mapper137::mapper137_t {
        match self {
            Self::Mapper137(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 141's state.
    ///
    /// # Safety
    /// Mapper 141 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper141(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper141::mapper141_t {
        match self {
            Self::Mapper141(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 141's state.
    ///
    /// # Safety
    /// Mapper 141 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper141_ref(&self) -> &crate::nes_mapper::nes_mapper141::mapper141_t {
        match self {
            Self::Mapper141(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 142's state.
    ///
    /// # Safety
    /// Mapper 142 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper142(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper142::mapper142_t {
        match self {
            Self::Mapper142(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 142's state.
    ///
    /// # Safety
    /// Mapper 142 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper142_ref(&self) -> &crate::nes_mapper::nes_mapper142::mapper142_t {
        match self {
            Self::Mapper142(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 12's state.
    ///
    /// # Safety
    /// Mapper 12 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper12(&mut self) -> &mut crate::nes_mapper::nes_mapper12::mapper12_t {
        match self {
            Self::Mapper12(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 12's state.
    ///
    /// # Safety
    /// Mapper 12 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper12_ref(&self) -> &crate::nes_mapper::nes_mapper12::mapper12_t {
        match self {
            Self::Mapper12(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 117's state.
    ///
    /// # Safety
    /// Mapper 117 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper117(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper117::mapper117_t {
        match self {
            Self::Mapper117(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 117's state.
    ///
    /// # Safety
    /// Mapper 117 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper117_ref(&self) -> &crate::nes_mapper::nes_mapper117::mapper117_t {
        match self {
            Self::Mapper117(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 112's state.
    ///
    /// # Safety
    /// Mapper 112 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper112(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper112::mapper112_register_t {
        match self {
            Self::Mapper112(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 112's state.
    ///
    /// # Safety
    /// Mapper 112 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper112_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper112::mapper112_register_t {
        match self {
            Self::Mapper112(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 80's state.
    ///
    /// # Safety
    /// Mapper 80 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper80(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper80::mapper80_register_t {
        match self {
            Self::Mapper80(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 80's state.
    ///
    /// # Safety
    /// Mapper 80 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper80_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper80::mapper80_register_t {
        match self {
            Self::Mapper80(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 116's state.
    ///
    /// # Safety
    /// Mapper 116 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper116(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper116::mapper116_t {
        match self {
            Self::Mapper116(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 116's state.
    ///
    /// # Safety
    /// Mapper 116 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper116_ref(&self) -> &crate::nes_mapper::nes_mapper116::mapper116_t {
        match self {
            Self::Mapper116(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 162's state.
    ///
    /// # Safety
    /// Mapper 162 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper162(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper162::mapper162_t {
        match self {
            Self::Mapper162(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 162's state.
    ///
    /// # Safety
    /// Mapper 162 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper162_ref(&self) -> &crate::nes_mapper::nes_mapper162::mapper162_t {
        match self {
            Self::Mapper162(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 72's state.
    ///
    /// # Safety
    /// Mapper 72 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper72(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper72::mapper72_reg_t {
        match self {
            Self::Mapper72(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 72's state.
    ///
    /// # Safety
    /// Mapper 72 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper72_ref(&self) -> &crate::nes_mapper::nes_mapper72::mapper72_reg_t {
        match self {
            Self::Mapper72(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 171's state.
    ///
    /// # Safety
    /// Mapper 171 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper171(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper171::mapper171_t {
        match self {
            Self::Mapper171(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 171's state.
    ///
    /// # Safety
    /// Mapper 171 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper171_ref(&self) -> &crate::nes_mapper::nes_mapper171::mapper171_t {
        match self {
            Self::Mapper171(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 232's state.
    ///
    /// # Safety
    /// Mapper 232 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper232(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper232::mapper232_reg_t {
        match self {
            Self::Mapper232(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 232's state.
    ///
    /// # Safety
    /// Mapper 232 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper232_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper232::mapper232_reg_t {
        match self {
            Self::Mapper232(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 244's state.
    ///
    /// # Safety
    /// Mapper 244 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper244(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper244::mapper244_state_t {
        match self {
            Self::Mapper244(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 244's state.
    ///
    /// # Safety
    /// Mapper 244 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper244_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper244::mapper244_state_t {
        match self {
            Self::Mapper244(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 36's state.
    ///
    /// # Safety
    /// Mapper 36 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper36(&mut self) -> &mut crate::nes_mapper::nes_mapper36::mapper36_t {
        match self {
            Self::Mapper36(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 36's state.
    ///
    /// # Safety
    /// Mapper 36 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper36_ref(&self) -> &crate::nes_mapper::nes_mapper36::mapper36_t {
        match self {
            Self::Mapper36(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 46's state.
    ///
    /// # Safety
    /// Mapper 46 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper46(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper46::mapper46_reg_t {
        match self {
            Self::Mapper46(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 46's state.
    ///
    /// # Safety
    /// Mapper 46 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper46_ref(&self) -> &crate::nes_mapper::nes_mapper46::mapper46_reg_t {
        match self {
            Self::Mapper46(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 50's state.
    ///
    /// # Safety
    /// Mapper 50 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper50(&mut self) -> &mut crate::nes_mapper::nes_mapper50::mapper50_t {
        match self {
            Self::Mapper50(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 50's state.
    ///
    /// # Safety
    /// Mapper 50 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper50_ref(&self) -> &crate::nes_mapper::nes_mapper50::mapper50_t {
        match self {
            Self::Mapper50(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 243's state.
    ///
    /// # Safety
    /// Mapper 243 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper243(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper243::mapper243_t {
        match self {
            Self::Mapper243(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 243's state.
    ///
    /// # Safety
    /// Mapper 243 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper243_ref(&self) -> &crate::nes_mapper::nes_mapper243::mapper243_t {
        match self {
            Self::Mapper243(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 247's state.
    ///
    /// # Safety
    /// Mapper 247 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper247(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper247::mapper247_t {
        match self {
            Self::Mapper247(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 247's state.
    ///
    /// # Safety
    /// Mapper 247 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper247_ref(&self) -> &crate::nes_mapper::nes_mapper247::mapper247_t {
        match self {
            Self::Mapper247(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 172's state.
    ///
    /// # Safety
    /// Mapper 172 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper172(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper172::mapper172_t {
        match self {
            Self::Mapper172(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 172's state.
    ///
    /// # Safety
    /// Mapper 172 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper172_ref(&self) -> &crate::nes_mapper::nes_mapper172::mapper172_t {
        match self {
            Self::Mapper172(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 70's state.
    ///
    /// # Safety
    /// Mapper 70 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper70(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper70::nes_mapper70_t {
        match self {
            Self::Mapper70(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 70's state.
    ///
    /// # Safety
    /// Mapper 70 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper70_ref(&self) -> &crate::nes_mapper::nes_mapper70::nes_mapper70_t {
        match self {
            Self::Mapper70(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 173's state.
    ///
    /// # Safety
    /// Mapper 173 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper173(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper173::mapper173_t {
        match self {
            Self::Mapper173(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 173's state.
    ///
    /// # Safety
    /// Mapper 173 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper173_ref(&self) -> &crate::nes_mapper::nes_mapper173::mapper173_t {
        match self {
            Self::Mapper173(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 41's state.
    ///
    /// # Safety
    /// Mapper 41 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper41(&mut self) -> &mut crate::nes_mapper::nes_mapper41::mapper41_t {
        match self {
            Self::Mapper41(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 41's state.
    ///
    /// # Safety
    /// Mapper 41 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper41_ref(&self) -> &crate::nes_mapper::nes_mapper41::mapper41_t {
        match self {
            Self::Mapper41(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 231's state.
    ///
    /// # Safety
    /// Mapper 231 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper231(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper231::mapper231_register_t {
        match self {
            Self::Mapper231(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 231's state.
    ///
    /// # Safety
    /// Mapper 231 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper231_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper231::mapper231_register_t {
        match self {
            Self::Mapper231(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 242's state.
    ///
    /// # Safety
    /// Mapper 242 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper242(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper242::mapper242_t {
        match self {
            Self::Mapper242(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 242's state.
    ///
    /// # Safety
    /// Mapper 242 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper242_ref(&self) -> &crate::nes_mapper::nes_mapper242::mapper242_t {
        match self {
            Self::Mapper242(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 164's state.
    ///
    /// # Safety
    /// Mapper 164 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper164(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper164::nes_mapper164_t {
        match self {
            Self::Mapper164(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 164's state.
    ///
    /// # Safety
    /// Mapper 164 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper164_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper164::nes_mapper164_t {
        match self {
            Self::Mapper164(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 230's state.
    ///
    /// # Safety
    /// Mapper 230 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper230(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper230::mapper230_register_t {
        match self {
            Self::Mapper230(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 230's state.
    ///
    /// # Safety
    /// Mapper 230 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper230_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper230::mapper230_register_t {
        match self {
            Self::Mapper230(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 229's state.
    ///
    /// # Safety
    /// Mapper 229 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper229(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper229::mapper229_register_t {
        match self {
            Self::Mapper229(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 229's state.
    ///
    /// # Safety
    /// Mapper 229 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper229_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper229::mapper229_register_t {
        match self {
            Self::Mapper229(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 62's state.
    ///
    /// # Safety
    /// Mapper 62 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper62(&mut self) -> &mut crate::nes_mapper::nes_mapper62::mapper62_t {
        match self {
            Self::Mapper62(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 62's state.
    ///
    /// # Safety
    /// Mapper 62 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper62_ref(&self) -> &crate::nes_mapper::nes_mapper62::mapper62_t {
        match self {
            Self::Mapper62(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 166's state.
    ///
    /// # Safety
    /// Mapper 166 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper166(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper166::mapper166_t {
        match self {
            Self::Mapper166(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 166's state.
    ///
    /// # Safety
    /// Mapper 166 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper166_ref(&self) -> &crate::nes_mapper::nes_mapper166::mapper166_t {
        match self {
            Self::Mapper166(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 40's state.
    ///
    /// # Safety
    /// Mapper 40 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper40(&mut self) -> &mut crate::nes_mapper::nes_mapper40::mapper40_t {
        match self {
            Self::Mapper40(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 40's state.
    ///
    /// # Safety
    /// Mapper 40 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper40_ref(&self) -> &crate::nes_mapper::nes_mapper40::mapper40_t {
        match self {
            Self::Mapper40(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 57's state.
    ///
    /// # Safety
    /// Mapper 57 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper57(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper57::mapper57_register_t {
        match self {
            Self::Mapper57(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 57's state.
    ///
    /// # Safety
    /// Mapper 57 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper57_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper57::mapper57_register_t {
        match self {
            Self::Mapper57(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 76's state.
    ///
    /// # Safety
    /// Mapper 76 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper76(&mut self) -> &mut crate::nes_mapper::nes_mapper76::mapper76_t {
        match self {
            Self::Mapper76(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 76's state.
    ///
    /// # Safety
    /// Mapper 76 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper76_ref(&self) -> &crate::nes_mapper::nes_mapper76::mapper76_t {
        match self {
            Self::Mapper76(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 42's state.
    ///
    /// # Safety
    /// Mapper 42 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper42(&mut self) -> &mut crate::nes_mapper::nes_mapper42::mapper42_t {
        match self {
            Self::Mapper42(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 42's state.
    ///
    /// # Safety
    /// Mapper 42 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper42_ref(&self) -> &crate::nes_mapper::nes_mapper42::mapper42_t {
        match self {
            Self::Mapper42(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 167's state.
    ///
    /// # Safety
    /// Mapper 167 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper167(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper167::mapper167_t {
        match self {
            Self::Mapper167(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 167's state.
    ///
    /// # Safety
    /// Mapper 167 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper167_ref(&self) -> &crate::nes_mapper::nes_mapper167::mapper167_t {
        match self {
            Self::Mapper167(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 226's state.
    ///
    /// # Safety
    /// Mapper 226 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper226(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper226::mapper226_reg_t {
        match self {
            Self::Mapper226(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 226's state.
    ///
    /// # Safety
    /// Mapper 226 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper226_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper226::mapper226_reg_t {
        match self {
            Self::Mapper226(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 13's state.
    ///
    /// # Safety
    /// Mapper 13 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper13(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper13::mapper13_state_t {
        match self {
            Self::Mapper13(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 13's state.
    ///
    /// # Safety
    /// Mapper 13 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper13_ref(&self) -> &crate::nes_mapper::nes_mapper13::mapper13_state_t {
        match self {
            Self::Mapper13(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 96's state.
    ///
    /// # Safety
    /// Mapper 96 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper96(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper96::mapper96_register {
        match self {
            Self::Mapper96(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 96's state.
    ///
    /// # Safety
    /// Mapper 96 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper96_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper96::mapper96_register {
        match self {
            Self::Mapper96(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 91's state.
    ///
    /// # Safety
    /// Mapper 91 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper91(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper91::mapper91_register_t {
        match self {
            Self::Mapper91(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 91's state.
    ///
    /// # Safety
    /// Mapper 91 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper91_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper91::mapper91_register_t {
        match self {
            Self::Mapper91(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 73's state.
    ///
    /// # Safety
    /// Mapper 73 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper73(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper73::mapper73_register_t {
        match self {
            Self::Mapper73(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 73's state.
    ///
    /// # Safety
    /// Mapper 73 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper73_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper73::mapper73_register_t {
        match self {
            Self::Mapper73(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 83's state.
    ///
    /// # Safety
    /// Mapper 83 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper83(&mut self) -> &mut crate::nes_mapper::nes_mapper83::mapper83_t {
        match self {
            Self::Mapper83(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 83's state.
    ///
    /// # Safety
    /// Mapper 83 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper83_ref(&self) -> &crate::nes_mapper::nes_mapper83::mapper83_t {
        match self {
            Self::Mapper83(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 95's state.
    ///
    /// # Safety
    /// Mapper 95 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper95(&mut self) -> &mut crate::nes_mapper::nes_mapper95::mapper95_t {
        match self {
            Self::Mapper95(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 95's state.
    ///
    /// # Safety
    /// Mapper 95 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper95_ref(&self) -> &crate::nes_mapper::nes_mapper95::mapper95_t {
        match self {
            Self::Mapper95(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 85's state.
    ///
    /// # Safety
    /// Mapper 85 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper85(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper85::mapper85_register_t {
        match self {
            Self::Mapper85(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 85's state.
    ///
    /// # Safety
    /// Mapper 85 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper85_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper85::mapper85_register_t {
        match self {
            Self::Mapper85(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 90's state.
    ///
    /// # Safety
    /// Mapper 90 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper90(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper90::mapper90_register_t {
        match self {
            Self::Mapper90(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 90's state.
    ///
    /// # Safety
    /// Mapper 90 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper90_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper90::mapper90_register_t {
        match self {
            Self::Mapper90(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 192's state.
    ///
    /// # Safety
    /// Mapper 192 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper192(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper192::nes_mapper192_t {
        match self {
            Self::Mapper192(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 192's state.
    ///
    /// # Safety
    /// Mapper 192 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper192_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper192::nes_mapper192_t {
        match self {
            Self::Mapper192(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 74's state.
    ///
    /// # Safety
    /// Mapper 74 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper74(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper74::nes_mapper74_t {
        match self {
            Self::Mapper74(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 74's state.
    ///
    /// # Safety
    /// Mapper 74 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper74_ref(&self) -> &crate::nes_mapper::nes_mapper74::nes_mapper74_t {
        match self {
            Self::Mapper74(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 77's state.
    ///
    /// # Safety
    /// Mapper 77 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper77(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper77::nes_mapper77_t {
        match self {
            Self::Mapper77(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 77's state.
    ///
    /// # Safety
    /// Mapper 77 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper77_ref(&self) -> &crate::nes_mapper::nes_mapper77::nes_mapper77_t {
        match self {
            Self::Mapper77(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 64's state.
    ///
    /// # Safety
    /// Mapper 64 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper64(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper64::nes_mapper64_t {
        match self {
            Self::Mapper64(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 64's state.
    ///
    /// # Safety
    /// Mapper 64 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper64_ref(&self) -> &crate::nes_mapper::nes_mapper64::nes_mapper64_t {
        match self {
            Self::Mapper64(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 47's state.
    ///
    /// # Safety
    /// Mapper 47 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper47(&mut self) -> &mut crate::nes_mapper::nes_mapper47::mapper47_t {
        match self {
            Self::Mapper47(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 47's state.
    ///
    /// # Safety
    /// Mapper 47 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper47_ref(&self) -> &crate::nes_mapper::nes_mapper47::mapper47_t {
        match self {
            Self::Mapper47(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 254's state.
    ///
    /// # Safety
    /// Mapper 254 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper254(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper254::mapper254_t {
        match self {
            Self::Mapper254(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 254's state.
    ///
    /// # Safety
    /// Mapper 254 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper254_ref(&self) -> &crate::nes_mapper::nes_mapper254::mapper254_t {
        match self {
            Self::Mapper254(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 195's state.
    ///
    /// # Safety
    /// Mapper 195 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper195(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper195::nes_mapper195_t {
        match self {
            Self::Mapper195(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 195's state.
    ///
    /// # Safety
    /// Mapper 195 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper195_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper195::nes_mapper195_t {
        match self {
            Self::Mapper195(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 69's state.
    ///
    /// # Safety
    /// Mapper 69 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper69(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper69::nes_mapper69_t {
        match self {
            Self::Mapper69(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 69's state.
    ///
    /// # Safety
    /// Mapper 69 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper69_ref(&self) -> &crate::nes_mapper::nes_mapper69::nes_mapper69_t {
        match self {
            Self::Mapper69(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 30's state.
    ///
    /// # Safety
    /// Mapper 30 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper30(&mut self) -> &mut crate::nes_mapper::nes_mapper30::mapper30_t {
        match self {
            Self::Mapper30(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 30's state.
    ///
    /// # Safety
    /// Mapper 30 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper30_ref(&self) -> &crate::nes_mapper::nes_mapper30::mapper30_t {
        match self {
            Self::Mapper30(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 168's state.
    ///
    /// # Safety
    /// Mapper 168 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper168(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper168::mapper168_register {
        match self {
            Self::Mapper168(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 168's state.
    ///
    /// # Safety
    /// Mapper 168 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper168_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper168::mapper168_register {
        match self {
            Self::Mapper168(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 165's state.
    ///
    /// # Safety
    /// Mapper 165 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper165(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper165::mapper165_t {
        match self {
            Self::Mapper165(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 165's state.
    ///
    /// # Safety
    /// Mapper 165 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper165_ref(&self) -> &crate::nes_mapper::nes_mapper165::mapper165_t {
        match self {
            Self::Mapper165(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 176's state.
    ///
    /// # Safety
    /// Mapper 176 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper176(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper176::mapper176_t {
        match self {
            Self::Mapper176(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 176's state.
    ///
    /// # Safety
    /// Mapper 176 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper176_ref(&self) -> &crate::nes_mapper::nes_mapper176::mapper176_t {
        match self {
            Self::Mapper176(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 19's state.
    ///
    /// # Safety
    /// Mapper 19 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper19(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper19::nes_mapper19_t {
        match self {
            Self::Mapper19(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 19's state.
    ///
    /// # Safety
    /// Mapper 19 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper19_ref(&self) -> &crate::nes_mapper::nes_mapper19::nes_mapper19_t {
        match self {
            Self::Mapper19(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 198's state.
    ///
    /// # Safety
    /// Mapper 198 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper198(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper198::mapper198_t {
        match self {
            Self::Mapper198(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 198's state.
    ///
    /// # Safety
    /// Mapper 198 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper198_ref(&self) -> &crate::nes_mapper::nes_mapper198::mapper198_t {
        match self {
            Self::Mapper198(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 209's state.
    ///
    /// # Safety
    /// Mapper 209 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper209(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper209::mapper209_t {
        match self {
            Self::Mapper209(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 209's state.
    ///
    /// # Safety
    /// Mapper 209 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper209_ref(&self) -> &crate::nes_mapper::nes_mapper209::mapper209_t {
        match self {
            Self::Mapper209(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 211's state.
    ///
    /// # Safety
    /// Mapper 211 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper211(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper211::mapper211_t {
        match self {
            Self::Mapper211(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 211's state.
    ///
    /// # Safety
    /// Mapper 211 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper211_ref(&self) -> &crate::nes_mapper::nes_mapper211::mapper211_t {
        match self {
            Self::Mapper211(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 245's state.
    ///
    /// # Safety
    /// Mapper 245 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper245(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper245::mapper245_t {
        match self {
            Self::Mapper245(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 245's state.
    ///
    /// # Safety
    /// Mapper 245 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper245_ref(&self) -> &crate::nes_mapper::nes_mapper245::mapper245_t {
        match self {
            Self::Mapper245(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 25's state.
    ///
    /// # Safety
    /// Mapper 25 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper25(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper25::mapper25_register_t {
        match self {
            Self::Mapper25(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 25's state.
    ///
    /// # Safety
    /// Mapper 25 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper25_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper25::mapper25_register_t {
        match self {
            Self::Mapper25(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 21's state.
    ///
    /// # Safety
    /// Mapper 21 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper21(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper21::mapper21_register_t {
        match self {
            Self::Mapper21(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 21's state.
    ///
    /// # Safety
    /// Mapper 21 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper21_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper21::mapper21_register_t {
        match self {
            Self::Mapper21(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 24's state.
    ///
    /// # Safety
    /// Mapper 24 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper24(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper24::mapper24_register_t {
        match self {
            Self::Mapper24(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 24's state.
    ///
    /// # Safety
    /// Mapper 24 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper24_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper24::mapper24_register_t {
        match self {
            Self::Mapper24(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 23's state.
    ///
    /// # Safety
    /// Mapper 23 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper23(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper23::mapper23_register_t {
        match self {
            Self::Mapper23(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 23's state.
    ///
    /// # Safety
    /// Mapper 23 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper23_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper23::mapper23_register_t {
        match self {
            Self::Mapper23(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 26's state.
    ///
    /// # Safety
    /// Mapper 26 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper26(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper26::mapper26_register_t {
        match self {
            Self::Mapper26(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 26's state.
    ///
    /// # Safety
    /// Mapper 26 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper26_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper26::mapper26_register_t {
        match self {
            Self::Mapper26(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 32's state.
    ///
    /// # Safety
    /// Mapper 32 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper32(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper32::mapper32_register_t {
        match self {
            Self::Mapper32(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 32's state.
    ///
    /// # Safety
    /// Mapper 32 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper32_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper32::mapper32_register_t {
        match self {
            Self::Mapper32(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 253's state.
    ///
    /// # Safety
    /// Mapper 253 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper253(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper253::mapper253_t {
        match self {
            Self::Mapper253(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 253's state.
    ///
    /// # Safety
    /// Mapper 253 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper253_ref(&self) -> &crate::nes_mapper::nes_mapper253::mapper253_t {
        match self {
            Self::Mapper253(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 45's state.
    ///
    /// # Safety
    /// Mapper 45 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper45(&mut self) -> &mut crate::nes_mapper::nes_mapper45::mapper45_t {
        match self {
            Self::Mapper45(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 45's state.
    ///
    /// # Safety
    /// Mapper 45 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper45_ref(&self) -> &crate::nes_mapper::nes_mapper45::mapper45_t {
        match self {
            Self::Mapper45(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 6's state.
    ///
    /// # Safety
    /// Mapper 6 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper6(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper6::mapper6_register_t {
        match self {
            Self::Mapper6(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 6's state.
    ///
    /// # Safety
    /// Mapper 6 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper6_ref(&self) -> &crate::nes_mapper::nes_mapper6::mapper6_register_t {
        match self {
            Self::Mapper6(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 68's state.
    ///
    /// # Safety
    /// Mapper 68 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper68(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper68::nes_mapper68_t {
        match self {
            Self::Mapper68(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 68's state.
    ///
    /// # Safety
    /// Mapper 68 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper68_ref(&self) -> &crate::nes_mapper::nes_mapper68::nes_mapper68_t {
        match self {
            Self::Mapper68(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 5's state.
    ///
    /// # Safety
    /// Mapper 5 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper5(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper5::mapper5_register_t {
        match self {
            Self::Mapper5(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 5's state.
    ///
    /// # Safety
    /// Mapper 5 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper5_ref(&self) -> &crate::nes_mapper::nes_mapper5::mapper5_register_t {
        match self {
            Self::Mapper5(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 199's state.
    ///
    /// # Safety
    /// Mapper 199 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper199(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper199::mapper199_t {
        match self {
            Self::Mapper199(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 199's state.
    ///
    /// # Safety
    /// Mapper 199 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper199_ref(&self) -> &crate::nes_mapper::nes_mapper199::mapper199_t {
        match self {
            Self::Mapper199(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 22's state.
    ///
    /// # Safety
    /// Mapper 22 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper22(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper22::mapper22_register_t {
        match self {
            Self::Mapper22(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 22's state.
    ///
    /// # Safety
    /// Mapper 22 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper22_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper22::mapper22_register_t {
        match self {
            Self::Mapper22(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 99's state.
    ///
    /// # Safety
    /// Mapper 99 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper99(&mut self) -> &mut crate::nes_mapper::nes_mapper99::mapper99_t {
        match self {
            Self::Mapper99(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 99's state.
    ///
    /// # Safety
    /// Mapper 99 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper99_ref(&self) -> &crate::nes_mapper::nes_mapper99::mapper99_t {
        match self {
            Self::Mapper99(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 33's state.
    ///
    /// # Safety
    /// Mapper 33 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper33(&mut self) -> &mut crate::nes_mapper::nes_mapper33::mapper33_t {
        match self {
            Self::Mapper33(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 33's state.
    ///
    /// # Safety
    /// Mapper 33 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper33_ref(&self) -> &crate::nes_mapper::nes_mapper33::mapper33_t {
        match self {
            Self::Mapper33(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 65's state.
    ///
    /// # Safety
    /// Mapper 65 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper65(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper65::nes_mapper65_t {
        match self {
            Self::Mapper65(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 65's state.
    ///
    /// # Safety
    /// Mapper 65 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper65_ref(&self) -> &crate::nes_mapper::nes_mapper65::nes_mapper65_t {
        match self {
            Self::Mapper65(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 206's state.
    ///
    /// # Safety
    /// Mapper 206 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper206(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper206::mapper206_t {
        match self {
            Self::Mapper206(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 206's state.
    ///
    /// # Safety
    /// Mapper 206 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper206_ref(&self) -> &crate::nes_mapper::nes_mapper206::mapper206_t {
        match self {
            Self::Mapper206(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 67's state.
    ///
    /// # Safety
    /// Mapper 67 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper67(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper67::nes_mapper67_t {
        match self {
            Self::Mapper67(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 67's state.
    ///
    /// # Safety
    /// Mapper 67 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper67_ref(&self) -> &crate::nes_mapper::nes_mapper67::nes_mapper67_t {
        match self {
            Self::Mapper67(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 88's state.
    ///
    /// # Safety
    /// Mapper 88 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper88(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper88::mapper88_register_t {
        match self {
            Self::Mapper88(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 88's state.
    ///
    /// # Safety
    /// Mapper 88 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper88_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper88::mapper88_register_t {
        match self {
            Self::Mapper88(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 210's state.
    ///
    /// # Safety
    /// Mapper 210 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper210(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper210::mapper210_t {
        match self {
            Self::Mapper210(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 210's state.
    ///
    /// # Safety
    /// Mapper 210 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper210_ref(&self) -> &crate::nes_mapper::nes_mapper210::mapper210_t {
        match self {
            Self::Mapper210(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 28's state.
    ///
    /// # Safety
    /// Mapper 28 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper28(&mut self) -> &mut crate::nes_mapper::nes_mapper28::mapper28_t {
        match self {
            Self::Mapper28(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 28's state.
    ///
    /// # Safety
    /// Mapper 28 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper28_ref(&self) -> &crate::nes_mapper::nes_mapper28::mapper28_t {
        match self {
            Self::Mapper28(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 82's state.
    ///
    /// # Safety
    /// Mapper 82 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper82(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper82::mapper82_register {
        match self {
            Self::Mapper82(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 82's state.
    ///
    /// # Safety
    /// Mapper 82 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper82_ref(
        &self,
    ) -> &crate::nes_mapper::nes_mapper82::mapper82_register {
        match self {
            Self::Mapper82(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 118's state.
    ///
    /// # Safety
    /// Mapper 118 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper118(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper118::mapper118_t {
        match self {
            Self::Mapper118(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 118's state.
    ///
    /// # Safety
    /// Mapper 118 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper118_ref(&self) -> &crate::nes_mapper::nes_mapper118::mapper118_t {
        match self {
            Self::Mapper118(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 252's state.
    ///
    /// # Safety
    /// Mapper 252 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper252(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper252::mapper252_t {
        match self {
            Self::Mapper252(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 252's state.
    ///
    /// # Safety
    /// Mapper 252 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper252_ref(&self) -> &crate::nes_mapper::nes_mapper252::mapper252_t {
        match self {
            Self::Mapper252(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 196's state.
    ///
    /// # Safety
    /// Mapper 196 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper196(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper196::mapper196_t {
        match self {
            Self::Mapper196(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 196's state.
    ///
    /// # Safety
    /// Mapper 196 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper196_ref(&self) -> &crate::nes_mapper::nes_mapper196::mapper196_t {
        match self {
            Self::Mapper196(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 197's state.
    ///
    /// # Safety
    /// Mapper 197 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper197(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper197::mapper197_t {
        match self {
            Self::Mapper197(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 197's state.
    ///
    /// # Safety
    /// Mapper 197 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper197_ref(&self) -> &crate::nes_mapper::nes_mapper197::mapper197_t {
        match self {
            Self::Mapper197(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 249's state.
    ///
    /// # Safety
    /// Mapper 249 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper249(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper249::mapper249_t {
        match self {
            Self::Mapper249(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 249's state.
    ///
    /// # Safety
    /// Mapper 249 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper249_ref(&self) -> &crate::nes_mapper::nes_mapper249::mapper249_t {
        match self {
            Self::Mapper249(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 48's state.
    ///
    /// # Safety
    /// Mapper 48 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper48(&mut self) -> &mut crate::nes_mapper::nes_mapper48::mapper48_t {
        match self {
            Self::Mapper48(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 48's state.
    ///
    /// # Safety
    /// Mapper 48 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper48_ref(&self) -> &crate::nes_mapper::nes_mapper48::mapper48_t {
        match self {
            Self::Mapper48(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 251's state.
    ///
    /// # Safety
    /// Mapper 251 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper251(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper251::mapper251_t {
        match self {
            Self::Mapper251(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 251's state.
    ///
    /// # Safety
    /// Mapper 251 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper251_ref(&self) -> &crate::nes_mapper::nes_mapper251::mapper251_t {
        match self {
            Self::Mapper251(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 194's state.
    ///
    /// # Safety
    /// Mapper 194 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper194(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper194::mapper194_t {
        match self {
            Self::Mapper194(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 194's state.
    ///
    /// # Safety
    /// Mapper 194 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper194_ref(&self) -> &crate::nes_mapper::nes_mapper194::mapper194_t {
        match self {
            Self::Mapper194(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 250's state.
    ///
    /// # Safety
    /// Mapper 250 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper250(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper250::mapper250_t {
        match self {
            Self::Mapper250(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 250's state.
    ///
    /// # Safety
    /// Mapper 250 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper250_ref(&self) -> &crate::nes_mapper::nes_mapper250::mapper250_t {
        match self {
            Self::Mapper250(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 44's state.
    ///
    /// # Safety
    /// Mapper 44 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper44(&mut self) -> &mut crate::nes_mapper::nes_mapper44::mapper44_t {
        match self {
            Self::Mapper44(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 44's state.
    ///
    /// # Safety
    /// Mapper 44 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper44_ref(&self) -> &crate::nes_mapper::nes_mapper44::mapper44_t {
        match self {
            Self::Mapper44(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 37's state.
    ///
    /// # Safety
    /// Mapper 37 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper37(&mut self) -> &mut crate::nes_mapper::nes_mapper37::mapper37_t {
        match self {
            Self::Mapper37(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 37's state.
    ///
    /// # Safety
    /// Mapper 37 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper37_ref(&self) -> &crate::nes_mapper::nes_mapper37::mapper37_t {
        match self {
            Self::Mapper37(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 255's state.
    ///
    /// # Safety
    /// Mapper 255 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper255(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper255::mapper255_t {
        match self {
            Self::Mapper255(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 255's state.
    ///
    /// # Safety
    /// Mapper 255 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper255_ref(&self) -> &crate::nes_mapper::nes_mapper255::mapper255_t {
        match self {
            Self::Mapper255(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 208's state.
    ///
    /// # Safety
    /// Mapper 208 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper208(
        &mut self,
    ) -> &mut crate::nes_mapper::nes_mapper208::mapper208_t {
        match self {
            Self::Mapper208(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
    #[cfg(feature = "mapper-all")]
    /// Mapper 208's state.
    ///
    /// # Safety
    /// Mapper 208 is selected.
    #[inline(always)]
    pub(crate) unsafe fn mapper208_ref(&self) -> &crate::nes_mapper::nes_mapper208::mapper208_t {
        match self {
            Self::Mapper208(state) => state,
            // SAFETY: per the caller.
            _ => unsafe { core::hint::unreachable_unchecked() },
        }
    }
}
