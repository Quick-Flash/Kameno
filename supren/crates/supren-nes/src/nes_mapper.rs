/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern "C" {
    fn nes_malloc(num: ::core::ffi::c_int) -> *mut ::core::ffi::c_void;
    fn nes_memset(
        str: *mut ::core::ffi::c_void,
        c: ::core::ffi::c_int,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_mapper0_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper1_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper2_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper3_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper4_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper5_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper6_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper7_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper8_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper9_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper10_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper11_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper12_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper13_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper15_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper16_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper17_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper18_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper19_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper21_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper22_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper23_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper24_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper25_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper26_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper28_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper30_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper31_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper32_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper33_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper34_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper36_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper37_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper38_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper40_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper41_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper42_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper44_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper45_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper46_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper47_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper48_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper49_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper50_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper51_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper52_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper57_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper58_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper60_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper61_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper62_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper64_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper65_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper66_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper67_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper68_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper69_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper70_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper71_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper72_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper73_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper74_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper75_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper76_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper77_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper78_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper79_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper80_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper82_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper83_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper85_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper86_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper87_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper88_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper89_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper90_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper91_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper92_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper93_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper94_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper95_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper96_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper97_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper99_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper101_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper104_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper105_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper107_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper111_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper112_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper113_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper114_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper115_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper116_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper117_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper118_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper119_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper121_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper132_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper133_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper136_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper137_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper138_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper139_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper140_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper141_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper142_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper143_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper144_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper145_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper146_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper147_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper148_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper149_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper150_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper151_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper152_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper153_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper154_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper155_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper158_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper159_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper162_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper163_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper164_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper165_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper166_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper167_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper168_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper171_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper172_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper173_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper175_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper176_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper177_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper178_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper179_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper180_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper184_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper185_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper187_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper188_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper189_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper190_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper191_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper192_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper193_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper194_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper195_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper196_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper197_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper198_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper199_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper200_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper201_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper202_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper203_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper204_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper205_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper206_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper207_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper208_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper209_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper210_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper211_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper212_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper215_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper221_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper225_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper226_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper227_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper228_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper229_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper230_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper231_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper232_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper233_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper234_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper235_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper240_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper241_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper242_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper243_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper244_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper245_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper246_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper247_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper249_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper250_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper251_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper252_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper253_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper254_init(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_mapper255_init(nes: *mut nes_t) -> ::core::ffi::c_int;
}
pub type __int8_t = i8;
pub type __uint8_t = u8;
pub type __int16_t = i16;
pub type __uint16_t = u16;
pub type __int32_t = i32;
pub type __uint32_t = u32;
pub type __uint64_t = u64;
pub type int8_t = __int8_t;
pub type int16_t = __int16_t;
pub type int32_t = __int32_t;
pub type uint8_t = __uint8_t;
pub type uint16_t = __uint16_t;
pub type uint32_t = __uint32_t;
pub type uint64_t = __uint64_t;
pub type size_t = usize;
pub type nes = crate::nes::nes;
pub type nes_mapper_t = crate::nes::nes_mapper_t;
pub type nes_t = nes;
pub type nes_state_reader_t = nes_state_reader;
pub type nes_state_reader = crate::nes::nes_state_reader;
pub type nes_state_writer_t = nes_state_writer;
pub type nes_state_writer = crate::nes::nes_state_writer;
pub type nes_apu_t = nes_apu;
pub type nes_apu = crate::nes::nes_apu;
pub type nes_apu_exp_t = crate::nes::nes_apu_exp_t;
pub type vrc7_t = crate::nes::vrc7_t;
pub type vrc7_slot_t = crate::nes::vrc7_slot_t;
pub type nes_apu_mmc5_square_t = crate::nes::nes_apu_mmc5_square_t;
pub type C2RustUnnamed = crate::nes::C2RustUnnamed;
pub type C2RustUnnamed_0 = crate::nes::C2RustUnnamed_0;
pub type C2RustUnnamed_1 = crate::nes::C2RustUnnamed_1;
pub type C2RustUnnamed_2 = crate::nes::C2RustUnnamed_2;
pub type C2RustUnnamed_3 = crate::nes::C2RustUnnamed_3;
pub type C2RustUnnamed_4 = crate::nes::C2RustUnnamed_4;
pub type dmc_t = crate::nes::dmc_t;
pub type C2RustUnnamed_5 = crate::nes::C2RustUnnamed_5;
pub type C2RustUnnamed_6 = crate::nes::C2RustUnnamed_6;
pub type C2RustUnnamed_7 = crate::nes::C2RustUnnamed_7;
pub type C2RustUnnamed_8 = crate::nes::C2RustUnnamed_8;
pub type noise_t = crate::nes::noise_t;
pub type C2RustUnnamed_9 = crate::nes::C2RustUnnamed_9;
pub type C2RustUnnamed_10 = crate::nes::C2RustUnnamed_10;
pub type C2RustUnnamed_11 = crate::nes::C2RustUnnamed_11;
pub type C2RustUnnamed_12 = crate::nes::C2RustUnnamed_12;
pub type C2RustUnnamed_13 = crate::nes::C2RustUnnamed_13;
pub type C2RustUnnamed_14 = crate::nes::C2RustUnnamed_14;
pub type C2RustUnnamed_15 = crate::nes::C2RustUnnamed_15;
pub type C2RustUnnamed_16 = crate::nes::C2RustUnnamed_16;
pub type triangle_t = crate::nes::triangle_t;
pub type C2RustUnnamed_17 = crate::nes::C2RustUnnamed_17;
pub type C2RustUnnamed_18 = crate::nes::C2RustUnnamed_18;
pub type C2RustUnnamed_19 = crate::nes::C2RustUnnamed_19;
pub type C2RustUnnamed_20 = crate::nes::C2RustUnnamed_20;
pub type pulse_t = crate::nes::pulse_t;
pub type C2RustUnnamed_21 = crate::nes::C2RustUnnamed_21;
pub type C2RustUnnamed_22 = crate::nes::C2RustUnnamed_22;
pub type C2RustUnnamed_23 = crate::nes::C2RustUnnamed_23;
pub type C2RustUnnamed_24 = crate::nes::C2RustUnnamed_24;
pub type C2RustUnnamed_25 = crate::nes::C2RustUnnamed_25;
pub type C2RustUnnamed_26 = crate::nes::C2RustUnnamed_26;
pub type nes_timing_t = crate::nes::nes_timing_t;
pub type nes_ppu_t = nes_ppu;
pub type nes_ppu = crate::nes::nes_ppu;
pub type C2RustUnnamed_27 = crate::nes::C2RustUnnamed_27;
pub type C2RustUnnamed_28 = crate::nes::C2RustUnnamed_28;
pub type C2RustUnnamed_29 = crate::nes::C2RustUnnamed_29;
pub type C2RustUnnamed_30 = crate::nes::C2RustUnnamed_30;
pub type C2RustUnnamed_31 = crate::nes::C2RustUnnamed_31;
pub type sprite_info_t = crate::nes::sprite_info_t;
pub type C2RustUnnamed_32 = crate::nes::C2RustUnnamed_32;
pub type C2RustUnnamed_33 = crate::nes::C2RustUnnamed_33;
pub type C2RustUnnamed_34 = crate::nes::C2RustUnnamed_34;
pub type C2RustUnnamed_35 = crate::nes::C2RustUnnamed_35;
pub type C2RustUnnamed_36 = crate::nes::C2RustUnnamed_36;
pub type C2RustUnnamed_37 = crate::nes::C2RustUnnamed_37;
pub type C2RustUnnamed_38 = crate::nes::C2RustUnnamed_38;
pub type C2RustUnnamed_39 = crate::nes::C2RustUnnamed_39;
pub type C2RustUnnamed_40 = crate::nes::C2RustUnnamed_40;
pub type C2RustUnnamed_41 = crate::nes::C2RustUnnamed_41;
pub type C2RustUnnamed_42 = crate::nes::C2RustUnnamed_42;
pub type C2RustUnnamed_43 = crate::nes::C2RustUnnamed_43;
pub type C2RustUnnamed_44 = crate::nes::C2RustUnnamed_44;
pub type C2RustUnnamed_45 = crate::nes::C2RustUnnamed_45;
pub type C2RustUnnamed_46 = crate::nes::C2RustUnnamed_46;
pub type nes_cpu_t = nes_cpu;
pub type nes_cpu = crate::nes::nes_cpu;
pub type nes_joypad_t = nes_joypad;
pub type nes_joypad = crate::nes::nes_joypad;
pub type C2RustUnnamed_47 = crate::nes::C2RustUnnamed_47;
pub type C2RustUnnamed_48 = crate::nes::C2RustUnnamed_48;
pub type C2RustUnnamed_49 = crate::nes::C2RustUnnamed_49;
pub type C2RustUnnamed_50 = crate::nes::C2RustUnnamed_50;
pub type nes_rom_info_t = nes_rom_info;
pub type nes_rom_info = crate::nes::nes_rom_info;
pub type C2RustUnnamed_51 = ::core::ffi::c_int;
pub const NES_STREAM_ERR_READ: C2RustUnnamed_51 = -3;
pub const NES_STREAM_ERR_SEEK: C2RustUnnamed_51 = -2;
pub const NES_STREAM_ERR_NO_FILE: C2RustUnnamed_51 = -1;
pub const NES_STREAM_OK: C2RustUnnamed_51 = 0;
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const NES_ERROR: ::core::ffi::c_int = -(1 as ::core::ffi::c_int);
#[no_mangle]
pub unsafe extern "C" fn nes_mapper_register_alloc(
    mut nes: *mut nes_t,
    mut size: uint16_t,
) -> *mut ::core::ffi::c_void {
    let mut block: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    if nes.is_null() || size as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        return NULL;
    }
    block = nes_malloc(size as ::core::ffi::c_int);
    if !block.is_null() {
        nes_memset(block, 0 as ::core::ffi::c_int, size as size_t);
        (*nes).nes_mapper.mapper_state_size = size;
    }
    return block;
}
#[inline]
unsafe extern "C" fn nes_prgrom_8k_wrap(mut nes: *mut nes_t, mut src: uint16_t) -> uint16_t {
    let total_8k: uint16_t = ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_uint)
        .wrapping_mul(2 as ::core::ffi::c_uint) as uint16_t;
    if total_8k as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        return 0 as uint16_t;
    }
    return (if (src as ::core::ffi::c_int) < total_8k as ::core::ffi::c_int {
        src as ::core::ffi::c_int
    } else {
        (src as ::core::ffi::c_int % total_8k as ::core::ffi::c_int) as uint16_t
            as ::core::ffi::c_int
    }) as uint16_t;
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_prgrom_8k(
    mut nes: *mut nes_t,
    mut des: uint8_t,
    mut src: uint16_t,
) -> ::core::ffi::c_int {
    src = nes_prgrom_8k_wrap(nes, src);
    (*nes).nes_cpu.prg_banks[des as usize] = (*nes).nes_rom.prg_rom.offset(
        (8 as ::core::ffi::c_int * 1024 as ::core::ffi::c_int * src as ::core::ffi::c_int) as isize,
    );
    return NES_STREAM_OK as ::core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_prgrom_16k(
    mut nes: *mut nes_t,
    mut des: uint8_t,
    mut src: uint16_t,
) -> ::core::ffi::c_int {
    nes_load_prgrom_8k(
        nes,
        (des as ::core::ffi::c_int * 2 as ::core::ffi::c_int) as uint8_t,
        (src as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint) as uint16_t,
    );
    nes_load_prgrom_8k(
        nes,
        (des as ::core::ffi::c_int * 2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t,
        (src as ::core::ffi::c_uint)
            .wrapping_mul(2 as ::core::ffi::c_uint)
            .wrapping_add(1 as ::core::ffi::c_uint) as uint16_t,
    );
    return NES_STREAM_OK as ::core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_prgrom_32k(
    mut nes: *mut nes_t,
    mut des: uint8_t,
    mut src: uint16_t,
) -> ::core::ffi::c_int {
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_int) < 4 as ::core::ffi::c_int {
        nes_load_prgrom_8k(
            nes,
            i,
            (src as ::core::ffi::c_uint)
                .wrapping_mul(4 as ::core::ffi::c_uint)
                .wrapping_add(i as ::core::ffi::c_uint) as uint16_t,
        );
        i = i.wrapping_add(1);
    }
    return NES_STREAM_OK as ::core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_chrrom_1k(
    mut nes: *mut nes_t,
    mut des: uint8_t,
    mut src: uint16_t,
) -> ::core::ffi::c_int {
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int > 0 as ::core::ffi::c_int {
        let mut total_1k: uint16_t = ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_int
            * 8 as ::core::ffi::c_int) as uint16_t;
        if src as ::core::ffi::c_int >= total_1k as ::core::ffi::c_int {
            src = (src as ::core::ffi::c_int % total_1k as ::core::ffi::c_int) as uint16_t;
        }
    } else {
        src = des as uint16_t;
    }
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[des as usize] = (*nes)
        .nes_rom
        .chr_rom
        .offset((1024 as ::core::ffi::c_int as uint32_t).wrapping_mul(src as uint32_t) as isize);
    return NES_STREAM_OK as ::core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_chrrom_4k(
    mut nes: *mut nes_t,
    mut des: uint8_t,
    mut src: uint16_t,
) -> ::core::ffi::c_int {
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int > 0 as ::core::ffi::c_int {
        let mut total_4k: uint16_t = ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_int
            * 2 as ::core::ffi::c_int) as uint16_t;
        if src as ::core::ffi::c_int >= total_4k as ::core::ffi::c_int {
            src = (src as ::core::ffi::c_int % total_4k as ::core::ffi::c_int) as uint16_t;
        }
    } else {
        src = des as uint16_t;
    }
    let mut i: size_t = 0 as size_t;
    while i < 4 as size_t {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[((des as ::core::ffi::c_int
            * 4 as ::core::ffi::c_int)
            as size_t)
            .wrapping_add(i)
            as usize] = (*nes).nes_rom.chr_rom.offset(
            (1024 as ::core::ffi::c_int as uint32_t as size_t).wrapping_mul(
                ((src as ::core::ffi::c_int * 4 as ::core::ffi::c_int) as size_t).wrapping_add(i),
            ) as isize,
        );
        i = i.wrapping_add(1);
    }
    return NES_STREAM_OK as ::core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_chrrom_8k(
    mut nes: *mut nes_t,
    mut des: uint8_t,
    mut src: uint16_t,
) -> ::core::ffi::c_int {
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int > 0 as ::core::ffi::c_int {
        if src as ::core::ffi::c_int >= (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int {
            src = (src as ::core::ffi::c_int % (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int)
                as uint16_t;
        }
    } else {
        src = des as uint16_t;
    }
    let mut i: size_t = 0 as size_t;
    while i < 8 as size_t {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [(des as size_t).wrapping_add(i) as usize] = (*nes).nes_rom.chr_rom.offset(
            (1024 as ::core::ffi::c_int as uint32_t as size_t).wrapping_mul(
                ((src as ::core::ffi::c_int * 8 as ::core::ffi::c_int) as size_t).wrapping_add(i),
            ) as isize,
        );
        i = i.wrapping_add(1);
    }
    return NES_STREAM_OK as ::core::ffi::c_int;
}
unsafe extern "C" fn nes_mapper_write_ignore(
    mut nes: *mut nes_t,
    mut write_addr: uint16_t,
    mut data: uint8_t,
) {
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_mapper(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    nes_memset(
        &raw mut (*nes).nes_mapper as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<nes_mapper_t>() as size_t,
    );
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write_ignore as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    nes_load_chrrom_8k(nes, 0 as uint8_t, 0 as uint16_t);
    match (*nes).nes_rom.mapper_number as ::core::ffi::c_int {
        0 => return nes_mapper0_init(nes),
        1 => return nes_mapper1_init(nes),
        2 => return nes_mapper2_init(nes),
        3 => return nes_mapper3_init(nes),
        4 => return nes_mapper4_init(nes),
        5 => return nes_mapper5_init(nes),
        6 => return nes_mapper6_init(nes),
        7 => return nes_mapper7_init(nes),
        8 => return nes_mapper8_init(nes),
        9 => return nes_mapper9_init(nes),
        10 => return nes_mapper10_init(nes),
        11 => return nes_mapper11_init(nes),
        12 => return nes_mapper12_init(nes),
        13 => return nes_mapper13_init(nes),
        15 => return nes_mapper15_init(nes),
        16 => return nes_mapper16_init(nes),
        17 => return nes_mapper17_init(nes),
        18 => return nes_mapper18_init(nes),
        19 => return nes_mapper19_init(nes),
        21 => return nes_mapper21_init(nes),
        22 => return nes_mapper22_init(nes),
        23 => return nes_mapper23_init(nes),
        24 => return nes_mapper24_init(nes),
        25 => return nes_mapper25_init(nes),
        26 => return nes_mapper26_init(nes),
        28 => return nes_mapper28_init(nes),
        30 => return nes_mapper30_init(nes),
        31 => return nes_mapper31_init(nes),
        32 => return nes_mapper32_init(nes),
        33 => return nes_mapper33_init(nes),
        34 => return nes_mapper34_init(nes),
        36 => return nes_mapper36_init(nes),
        37 => return nes_mapper37_init(nes),
        38 => return nes_mapper38_init(nes),
        40 => return nes_mapper40_init(nes),
        41 => return nes_mapper41_init(nes),
        42 => return nes_mapper42_init(nes),
        44 => return nes_mapper44_init(nes),
        45 => return nes_mapper45_init(nes),
        46 => return nes_mapper46_init(nes),
        47 => return nes_mapper47_init(nes),
        48 => return nes_mapper48_init(nes),
        49 => return nes_mapper49_init(nes),
        50 => return nes_mapper50_init(nes),
        51 => return nes_mapper51_init(nes),
        52 => return nes_mapper52_init(nes),
        57 => return nes_mapper57_init(nes),
        58 => return nes_mapper58_init(nes),
        60 => return nes_mapper60_init(nes),
        61 => return nes_mapper61_init(nes),
        62 => return nes_mapper62_init(nes),
        64 => return nes_mapper64_init(nes),
        65 => return nes_mapper65_init(nes),
        66 => return nes_mapper66_init(nes),
        67 => return nes_mapper67_init(nes),
        68 => return nes_mapper68_init(nes),
        69 => return nes_mapper69_init(nes),
        70 => return nes_mapper70_init(nes),
        71 => return nes_mapper71_init(nes),
        72 => return nes_mapper72_init(nes),
        73 => return nes_mapper73_init(nes),
        74 => return nes_mapper74_init(nes),
        75 => return nes_mapper75_init(nes),
        76 => return nes_mapper76_init(nes),
        77 => return nes_mapper77_init(nes),
        78 => return nes_mapper78_init(nes),
        79 => return nes_mapper79_init(nes),
        80 => return nes_mapper80_init(nes),
        82 => return nes_mapper82_init(nes),
        83 => return nes_mapper83_init(nes),
        85 => return nes_mapper85_init(nes),
        86 => return nes_mapper86_init(nes),
        87 => return nes_mapper87_init(nes),
        88 => return nes_mapper88_init(nes),
        89 => return nes_mapper89_init(nes),
        90 => return nes_mapper90_init(nes),
        91 => return nes_mapper91_init(nes),
        92 => return nes_mapper92_init(nes),
        93 => return nes_mapper93_init(nes),
        94 => return nes_mapper94_init(nes),
        95 => return nes_mapper95_init(nes),
        96 => return nes_mapper96_init(nes),
        97 => return nes_mapper97_init(nes),
        99 => return nes_mapper99_init(nes),
        101 => return nes_mapper101_init(nes),
        104 => return nes_mapper104_init(nes),
        105 => return nes_mapper105_init(nes),
        107 => return nes_mapper107_init(nes),
        111 => return nes_mapper111_init(nes),
        112 => return nes_mapper112_init(nes),
        113 => return nes_mapper113_init(nes),
        114 => return nes_mapper114_init(nes),
        115 => return nes_mapper115_init(nes),
        116 => return nes_mapper116_init(nes),
        117 => return nes_mapper117_init(nes),
        118 => return nes_mapper118_init(nes),
        119 => return nes_mapper119_init(nes),
        121 => return nes_mapper121_init(nes),
        132 => return nes_mapper132_init(nes),
        133 => return nes_mapper133_init(nes),
        136 => return nes_mapper136_init(nes),
        137 => return nes_mapper137_init(nes),
        138 => return nes_mapper138_init(nes),
        139 => return nes_mapper139_init(nes),
        140 => return nes_mapper140_init(nes),
        141 => return nes_mapper141_init(nes),
        142 => return nes_mapper142_init(nes),
        143 => return nes_mapper143_init(nes),
        144 => return nes_mapper144_init(nes),
        145 => return nes_mapper145_init(nes),
        146 => return nes_mapper146_init(nes),
        147 => return nes_mapper147_init(nes),
        148 => return nes_mapper148_init(nes),
        149 => return nes_mapper149_init(nes),
        150 => return nes_mapper150_init(nes),
        151 => return nes_mapper151_init(nes),
        152 => return nes_mapper152_init(nes),
        153 => return nes_mapper153_init(nes),
        154 => return nes_mapper154_init(nes),
        155 => return nes_mapper155_init(nes),
        158 => return nes_mapper158_init(nes),
        159 => return nes_mapper159_init(nes),
        162 => return nes_mapper162_init(nes),
        163 => return nes_mapper163_init(nes),
        164 => return nes_mapper164_init(nes),
        165 => return nes_mapper165_init(nes),
        166 => return nes_mapper166_init(nes),
        167 => return nes_mapper167_init(nes),
        168 => return nes_mapper168_init(nes),
        171 => return nes_mapper171_init(nes),
        172 => return nes_mapper172_init(nes),
        173 => return nes_mapper173_init(nes),
        175 => return nes_mapper175_init(nes),
        176 => return nes_mapper176_init(nes),
        177 => return nes_mapper177_init(nes),
        178 => return nes_mapper178_init(nes),
        179 => return nes_mapper179_init(nes),
        180 => return nes_mapper180_init(nes),
        184 => return nes_mapper184_init(nes),
        185 => return nes_mapper185_init(nes),
        187 => return nes_mapper187_init(nes),
        188 => return nes_mapper188_init(nes),
        189 => return nes_mapper189_init(nes),
        190 => return nes_mapper190_init(nes),
        191 => return nes_mapper191_init(nes),
        192 => return nes_mapper192_init(nes),
        193 => return nes_mapper193_init(nes),
        194 => return nes_mapper194_init(nes),
        195 => return nes_mapper195_init(nes),
        196 => return nes_mapper196_init(nes),
        197 => return nes_mapper197_init(nes),
        198 => return nes_mapper198_init(nes),
        199 => return nes_mapper199_init(nes),
        200 => return nes_mapper200_init(nes),
        201 => return nes_mapper201_init(nes),
        202 => return nes_mapper202_init(nes),
        203 => return nes_mapper203_init(nes),
        204 => return nes_mapper204_init(nes),
        205 => return nes_mapper205_init(nes),
        206 => return nes_mapper206_init(nes),
        207 => return nes_mapper207_init(nes),
        208 => return nes_mapper208_init(nes),
        209 => return nes_mapper209_init(nes),
        210 => return nes_mapper210_init(nes),
        211 => return nes_mapper211_init(nes),
        212 => return nes_mapper212_init(nes),
        215 => return nes_mapper215_init(nes),
        221 => return nes_mapper221_init(nes),
        225 => return nes_mapper225_init(nes),
        226 => return nes_mapper226_init(nes),
        227 => return nes_mapper227_init(nes),
        228 => return nes_mapper228_init(nes),
        229 => return nes_mapper229_init(nes),
        230 => return nes_mapper230_init(nes),
        231 => return nes_mapper231_init(nes),
        232 => return nes_mapper232_init(nes),
        233 => return nes_mapper233_init(nes),
        234 => return nes_mapper234_init(nes),
        235 => return nes_mapper235_init(nes),
        240 => return nes_mapper240_init(nes),
        241 => return nes_mapper241_init(nes),
        242 => return nes_mapper242_init(nes),
        243 => return nes_mapper243_init(nes),
        244 => return nes_mapper244_init(nes),
        245 => return nes_mapper245_init(nes),
        246 => return nes_mapper246_init(nes),
        247 => return nes_mapper247_init(nes),
        249 => return nes_mapper249_init(nes),
        250 => return nes_mapper250_init(nes),
        251 => return nes_mapper251_init(nes),
        252 => return nes_mapper252_init(nes),
        253 => return nes_mapper253_init(nes),
        254 => return nes_mapper254_init(nes),
        255 => return nes_mapper255_init(nes),
        _ => return NES_ERROR,
    };
}
pub mod nes_mapper0;
pub mod nes_mapper1;
pub mod nes_mapper10;
pub mod nes_mapper101;
pub mod nes_mapper104;
pub mod nes_mapper105;
pub mod nes_mapper107;
pub mod nes_mapper11;
pub mod nes_mapper111;
pub mod nes_mapper112;
pub mod nes_mapper113;
pub mod nes_mapper114;
pub mod nes_mapper115;
pub mod nes_mapper116;
pub mod nes_mapper117;
pub mod nes_mapper118;
pub mod nes_mapper119;
pub mod nes_mapper12;
pub mod nes_mapper121;
pub mod nes_mapper13;
pub mod nes_mapper132;
pub mod nes_mapper133;
pub mod nes_mapper136;
pub mod nes_mapper137;
pub mod nes_mapper138;
pub mod nes_mapper139;
pub mod nes_mapper140;
pub mod nes_mapper141;
pub mod nes_mapper142;
pub mod nes_mapper143;
pub mod nes_mapper144;
pub mod nes_mapper145;
pub mod nes_mapper146;
pub mod nes_mapper147;
pub mod nes_mapper148;
pub mod nes_mapper149;
pub mod nes_mapper15;
pub mod nes_mapper150;
pub mod nes_mapper151;
pub mod nes_mapper152;
pub mod nes_mapper153;
pub mod nes_mapper154;
pub mod nes_mapper155;
pub mod nes_mapper158;
pub mod nes_mapper159;
pub mod nes_mapper16;
pub mod nes_mapper162;
pub mod nes_mapper163;
pub mod nes_mapper164;
pub mod nes_mapper165;
pub mod nes_mapper166;
pub mod nes_mapper167;
pub mod nes_mapper168;
pub mod nes_mapper17;
pub mod nes_mapper171;
pub mod nes_mapper172;
pub mod nes_mapper173;
pub mod nes_mapper175;
pub mod nes_mapper176;
pub mod nes_mapper177;
pub mod nes_mapper178;
pub mod nes_mapper179;
pub mod nes_mapper18;
pub mod nes_mapper180;
pub mod nes_mapper184;
pub mod nes_mapper185;
pub mod nes_mapper187;
pub mod nes_mapper188;
pub mod nes_mapper189;
pub mod nes_mapper19;
pub mod nes_mapper190;
pub mod nes_mapper191;
pub mod nes_mapper192;
pub mod nes_mapper193;
pub mod nes_mapper194;
pub mod nes_mapper195;
pub mod nes_mapper196;
pub mod nes_mapper197;
pub mod nes_mapper198;
pub mod nes_mapper199;
pub mod nes_mapper2;
pub mod nes_mapper200;
pub mod nes_mapper201;
pub mod nes_mapper202;
pub mod nes_mapper203;
pub mod nes_mapper204;
pub mod nes_mapper205;
pub mod nes_mapper206;
pub mod nes_mapper207;
pub mod nes_mapper208;
pub mod nes_mapper209;
pub mod nes_mapper21;
pub mod nes_mapper210;
pub mod nes_mapper211;
pub mod nes_mapper212;
pub mod nes_mapper215;
pub mod nes_mapper22;
pub mod nes_mapper221;
pub mod nes_mapper225;
pub mod nes_mapper226;
pub mod nes_mapper227;
pub mod nes_mapper228;
pub mod nes_mapper229;
pub mod nes_mapper23;
pub mod nes_mapper230;
pub mod nes_mapper231;
pub mod nes_mapper232;
pub mod nes_mapper233;
pub mod nes_mapper234;
pub mod nes_mapper235;
pub mod nes_mapper24;
pub mod nes_mapper240;
pub mod nes_mapper241;
pub mod nes_mapper242;
pub mod nes_mapper243;
pub mod nes_mapper244;
pub mod nes_mapper245;
pub mod nes_mapper246;
pub mod nes_mapper247;
pub mod nes_mapper249;
pub mod nes_mapper25;
pub mod nes_mapper250;
pub mod nes_mapper251;
pub mod nes_mapper252;
pub mod nes_mapper253;
pub mod nes_mapper254;
pub mod nes_mapper255;
pub mod nes_mapper26;
pub mod nes_mapper28;
pub mod nes_mapper3;
pub mod nes_mapper30;
pub mod nes_mapper31;
pub mod nes_mapper32;
pub mod nes_mapper33;
pub mod nes_mapper34;
pub mod nes_mapper36;
pub mod nes_mapper37;
pub mod nes_mapper38;
pub mod nes_mapper4;
pub mod nes_mapper40;
pub mod nes_mapper41;
pub mod nes_mapper42;
pub mod nes_mapper44;
pub mod nes_mapper45;
pub mod nes_mapper46;
pub mod nes_mapper47;
pub mod nes_mapper48;
pub mod nes_mapper49;
pub mod nes_mapper5;
pub mod nes_mapper50;
pub mod nes_mapper51;
pub mod nes_mapper52;
pub mod nes_mapper57;
pub mod nes_mapper58;
pub mod nes_mapper6;
pub mod nes_mapper60;
pub mod nes_mapper61;
pub mod nes_mapper62;
pub mod nes_mapper64;
pub mod nes_mapper65;
pub mod nes_mapper66;
pub mod nes_mapper67;
pub mod nes_mapper68;
pub mod nes_mapper69;
pub mod nes_mapper7;
pub mod nes_mapper70;
pub mod nes_mapper71;
pub mod nes_mapper72;
pub mod nes_mapper73;
pub mod nes_mapper74;
pub mod nes_mapper75;
pub mod nes_mapper76;
pub mod nes_mapper77;
pub mod nes_mapper78;
pub mod nes_mapper79;
pub mod nes_mapper8;
pub mod nes_mapper80;
pub mod nes_mapper81;
pub mod nes_mapper82;
pub mod nes_mapper83;
pub mod nes_mapper85;
pub mod nes_mapper86;
pub mod nes_mapper87;
pub mod nes_mapper88;
pub mod nes_mapper89;
pub mod nes_mapper9;
pub mod nes_mapper90;
pub mod nes_mapper91;
pub mod nes_mapper92;
pub mod nes_mapper93;
pub mod nes_mapper94;
pub mod nes_mapper95;
pub mod nes_mapper96;
pub mod nes_mapper97;
pub mod nes_mapper99;
