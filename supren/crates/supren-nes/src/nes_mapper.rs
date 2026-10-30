/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes::{MapperBatteryStorage, nes_mapper_t};

#[cfg(any(feature = "mapper-all", feature = "mapper0"))]
use crate::nes_mapper::nes_mapper0::nes_mapper0_init;

#[cfg(any(feature = "mapper-all", feature = "mapper1"))]
use crate::nes_mapper::nes_mapper1::nes_mapper1_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper10::nes_mapper10_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper101::nes_mapper101_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper104::nes_mapper104_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper105::nes_mapper105_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper107::nes_mapper107_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper11::nes_mapper11_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper111::nes_mapper111_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper112::nes_mapper112_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper113::nes_mapper113_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper114::nes_mapper114_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper115::nes_mapper115_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper116::nes_mapper116_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper117::nes_mapper117_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper118::nes_mapper118_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper119::nes_mapper119_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper12::nes_mapper12_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper121::nes_mapper121_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper13::nes_mapper13_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper132::nes_mapper132_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper133::nes_mapper133_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper136::nes_mapper136_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper137::nes_mapper137_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper138::nes_mapper138_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper139::nes_mapper139_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper140::nes_mapper140_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper141::nes_mapper141_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper142::nes_mapper142_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper143::nes_mapper143_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper144::nes_mapper144_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper145::nes_mapper145_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper146::nes_mapper146_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper147::nes_mapper147_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper148::nes_mapper148_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper149::nes_mapper149_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper15::nes_mapper15_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper150::nes_mapper150_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper151::nes_mapper151_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper152::nes_mapper152_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper153::nes_mapper153_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper154::nes_mapper154_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper155::nes_mapper155_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper158::nes_mapper158_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper159::nes_mapper159_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper16::nes_mapper16_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper162::nes_mapper162_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper163::nes_mapper163_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper164::nes_mapper164_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper165::nes_mapper165_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper166::nes_mapper166_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper167::nes_mapper167_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper168::nes_mapper168_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper17::nes_mapper17_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper171::nes_mapper171_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper172::nes_mapper172_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper173::nes_mapper173_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper175::nes_mapper175_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper176::nes_mapper176_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper177::nes_mapper177_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper178::nes_mapper178_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper179::nes_mapper179_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper18::nes_mapper18_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper180::nes_mapper180_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper184::nes_mapper184_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper185::nes_mapper185_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper187::nes_mapper187_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper188::nes_mapper188_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper189::nes_mapper189_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper19::nes_mapper19_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper190::nes_mapper190_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper191::nes_mapper191_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper192::nes_mapper192_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper193::nes_mapper193_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper194::nes_mapper194_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper195::nes_mapper195_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper196::nes_mapper196_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper197::nes_mapper197_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper198::nes_mapper198_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper199::nes_mapper199_init;

#[cfg(any(feature = "mapper-all", feature = "mapper2"))]
use crate::nes_mapper::nes_mapper2::nes_mapper2_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper200::nes_mapper200_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper201::nes_mapper201_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper202::nes_mapper202_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper203::nes_mapper203_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper204::nes_mapper204_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper205::nes_mapper205_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper206::nes_mapper206_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper207::nes_mapper207_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper208::nes_mapper208_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper209::nes_mapper209_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper21::nes_mapper21_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper210::nes_mapper210_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper211::nes_mapper211_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper212::nes_mapper212_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper215::nes_mapper215_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper22::nes_mapper22_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper221::nes_mapper221_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper225::nes_mapper225_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper226::nes_mapper226_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper227::nes_mapper227_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper228::nes_mapper228_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper229::nes_mapper229_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper23::nes_mapper23_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper230::nes_mapper230_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper231::nes_mapper231_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper232::nes_mapper232_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper233::nes_mapper233_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper234::nes_mapper234_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper235::nes_mapper235_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper24::nes_mapper24_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper240::nes_mapper240_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper241::nes_mapper241_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper242::nes_mapper242_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper243::nes_mapper243_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper244::nes_mapper244_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper245::nes_mapper245_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper246::nes_mapper246_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper247::nes_mapper247_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper249::nes_mapper249_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper25::nes_mapper25_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper250::nes_mapper250_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper251::nes_mapper251_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper252::nes_mapper252_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper253::nes_mapper253_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper254::nes_mapper254_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper255::nes_mapper255_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper26::nes_mapper26_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper28::nes_mapper28_init;

#[cfg(any(feature = "mapper-all", feature = "mapper3"))]
use crate::nes_mapper::nes_mapper3::nes_mapper3_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper30::nes_mapper30_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper31::nes_mapper31_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper32::nes_mapper32_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper33::nes_mapper33_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper34::nes_mapper34_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper36::nes_mapper36_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper37::nes_mapper37_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper38::nes_mapper38_init;

#[cfg(any(feature = "mapper-all", feature = "mapper4"))]
use crate::nes_mapper::nes_mapper4::nes_mapper4_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper40::nes_mapper40_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper41::nes_mapper41_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper42::nes_mapper42_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper44::nes_mapper44_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper45::nes_mapper45_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper46::nes_mapper46_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper47::nes_mapper47_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper48::nes_mapper48_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper49::nes_mapper49_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper5::nes_mapper5_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper50::nes_mapper50_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper51::nes_mapper51_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper52::nes_mapper52_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper57::nes_mapper57_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper58::nes_mapper58_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper6::nes_mapper6_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper60::nes_mapper60_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper61::nes_mapper61_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper62::nes_mapper62_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper64::nes_mapper64_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper65::nes_mapper65_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper66::nes_mapper66_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper67::nes_mapper67_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper68::nes_mapper68_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper69::nes_mapper69_init;

#[cfg(any(feature = "mapper-all", feature = "mapper7"))]
use crate::nes_mapper::nes_mapper7::nes_mapper7_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper70::nes_mapper70_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper71::nes_mapper71_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper72::nes_mapper72_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper73::nes_mapper73_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper74::nes_mapper74_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper75::nes_mapper75_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper76::nes_mapper76_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper77::nes_mapper77_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper78::nes_mapper78_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper79::nes_mapper79_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper8::nes_mapper8_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper80::nes_mapper80_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper82::nes_mapper82_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper83::nes_mapper83_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper85::nes_mapper85_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper86::nes_mapper86_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper87::nes_mapper87_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper88::nes_mapper88_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper89::nes_mapper89_init;

#[cfg(any(feature = "mapper-all", feature = "mapper9"))]
use crate::nes_mapper::nes_mapper9::nes_mapper9_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper90::nes_mapper90_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper91::nes_mapper91_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper92::nes_mapper92_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper93::nes_mapper93_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper94::nes_mapper94_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper95::nes_mapper95_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper96::nes_mapper96_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper97::nes_mapper97_init;

#[cfg(feature = "mapper-all")]
use crate::nes_mapper::nes_mapper99::nes_mapper99_init;

pub const NES_STREAM_ERR_READ: i32 = -3;
pub const NES_STREAM_ERR_SEEK: i32 = -2;
pub const NES_STREAM_ERR_NO_FILE: i32 = -1;
pub const NES_STREAM_OK: i32 = 0;
pub const NES_ERROR: i32 = -(1_i32);
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_prgrom_8k_wrap")
)]
fn nes_prgrom_8k_wrap(nes: &mut nes, mut src: u16) -> u16 {
    let total_8k = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    if total_8k == 0 {
        return 0_u16;
    }
    src %= total_8k;
    src
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_prgrom_8k")
)]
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_prgrom_16k")
)]
pub(crate) fn nes_load_prgrom_16k(des: u8, src: u16, nes: &mut nes) -> i32 {
    nes_load_prgrom_8k(des.wrapping_mul(2), src.wrapping_mul(2), nes);
    nes_load_prgrom_8k(
        des.wrapping_mul(2).wrapping_add(1),
        src.wrapping_mul(2).wrapping_add(1),
        nes,
    );
    NES_STREAM_OK
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_prgrom_32k")
)]
pub(crate) fn nes_load_prgrom_32k(_des: u8, src: u16, nes: &mut nes) -> i32 {
    let mut i: u8 = 0_u8;
    while i < 4 {
        nes_load_prgrom_8k(i, src.wrapping_mul(4).wrapping_add(u16::from(i)), nes);
        i = i.wrapping_add(1);
    }
    NES_STREAM_OK
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_chrrom_1k")
)]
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_chrrom_4k")
)]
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_chrrom_8k")
)]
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_mapper_write_ignore")
)]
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
    mapper.mapper_battery_storage = MapperBatteryStorage::None;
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

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_mapper")
)]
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
        match nes.nes_rom.mapper_number {
            #[cfg(any(feature = "mapper-all", feature = "mapper0"))]
            0 => nes_mapper0_init(nes),
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            1 => nes_mapper1_init(nes),
            #[cfg(any(feature = "mapper-all", feature = "mapper2"))]
            2 => nes_mapper2_init(nes),
            #[cfg(any(feature = "mapper-all", feature = "mapper3"))]
            3 => nes_mapper3_init(nes),
            #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
            4 => nes_mapper4_init(nes),
            #[cfg(feature = "mapper-all")]
            5 => nes_mapper5_init(nes),
            #[cfg(feature = "mapper-all")]
            6 => nes_mapper6_init(nes),
            #[cfg(any(feature = "mapper-all", feature = "mapper7"))]
            7 => nes_mapper7_init(nes),
            #[cfg(feature = "mapper-all")]
            8 => nes_mapper8_init(nes),
            #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
            9 => nes_mapper9_init(nes),
            #[cfg(feature = "mapper-all")]
            10 => nes_mapper10_init(nes),
            #[cfg(feature = "mapper-all")]
            11 => nes_mapper11_init(nes),
            #[cfg(feature = "mapper-all")]
            12 => nes_mapper12_init(nes),
            #[cfg(feature = "mapper-all")]
            13 => nes_mapper13_init(nes),
            #[cfg(feature = "mapper-all")]
            15 => nes_mapper15_init(nes),
            #[cfg(feature = "mapper-all")]
            16 => nes_mapper16_init(nes),
            #[cfg(feature = "mapper-all")]
            17 => nes_mapper17_init(nes),
            #[cfg(feature = "mapper-all")]
            18 => nes_mapper18_init(nes),
            #[cfg(feature = "mapper-all")]
            19 => nes_mapper19_init(nes),
            #[cfg(feature = "mapper-all")]
            21 => nes_mapper21_init(nes),
            #[cfg(feature = "mapper-all")]
            22 => nes_mapper22_init(nes),
            #[cfg(feature = "mapper-all")]
            23 => nes_mapper23_init(nes),
            #[cfg(feature = "mapper-all")]
            24 => nes_mapper24_init(nes),
            #[cfg(feature = "mapper-all")]
            25 => nes_mapper25_init(nes),
            #[cfg(feature = "mapper-all")]
            26 => nes_mapper26_init(nes),
            #[cfg(feature = "mapper-all")]
            28 => nes_mapper28_init(nes),
            #[cfg(feature = "mapper-all")]
            30 => nes_mapper30_init(nes),
            #[cfg(feature = "mapper-all")]
            31 => nes_mapper31_init(nes),
            #[cfg(feature = "mapper-all")]
            32 => nes_mapper32_init(nes),
            #[cfg(feature = "mapper-all")]
            33 => nes_mapper33_init(nes),
            #[cfg(feature = "mapper-all")]
            34 => nes_mapper34_init(nes),
            #[cfg(feature = "mapper-all")]
            36 => nes_mapper36_init(nes),
            #[cfg(feature = "mapper-all")]
            37 => nes_mapper37_init(nes),
            #[cfg(feature = "mapper-all")]
            38 => nes_mapper38_init(nes),
            #[cfg(feature = "mapper-all")]
            40 => nes_mapper40_init(nes),
            #[cfg(feature = "mapper-all")]
            41 => nes_mapper41_init(nes),
            #[cfg(feature = "mapper-all")]
            42 => nes_mapper42_init(nes),
            #[cfg(feature = "mapper-all")]
            44 => nes_mapper44_init(nes),
            #[cfg(feature = "mapper-all")]
            45 => nes_mapper45_init(nes),
            #[cfg(feature = "mapper-all")]
            46 => nes_mapper46_init(nes),
            #[cfg(feature = "mapper-all")]
            47 => nes_mapper47_init(nes),
            #[cfg(feature = "mapper-all")]
            48 => nes_mapper48_init(nes),
            #[cfg(feature = "mapper-all")]
            49 => nes_mapper49_init(nes),
            #[cfg(feature = "mapper-all")]
            50 => nes_mapper50_init(nes),
            #[cfg(feature = "mapper-all")]
            51 => nes_mapper51_init(nes),
            #[cfg(feature = "mapper-all")]
            52 => nes_mapper52_init(nes),
            #[cfg(feature = "mapper-all")]
            57 => nes_mapper57_init(nes),
            #[cfg(feature = "mapper-all")]
            58 => nes_mapper58_init(nes),
            #[cfg(feature = "mapper-all")]
            60 => nes_mapper60_init(nes),
            #[cfg(feature = "mapper-all")]
            61 => nes_mapper61_init(nes),
            #[cfg(feature = "mapper-all")]
            62 => nes_mapper62_init(nes),
            #[cfg(feature = "mapper-all")]
            64 => nes_mapper64_init(nes),
            #[cfg(feature = "mapper-all")]
            65 => nes_mapper65_init(nes),
            #[cfg(feature = "mapper-all")]
            66 => nes_mapper66_init(nes),
            #[cfg(feature = "mapper-all")]
            67 => nes_mapper67_init(nes),
            #[cfg(feature = "mapper-all")]
            68 => nes_mapper68_init(nes),
            #[cfg(feature = "mapper-all")]
            69 => nes_mapper69_init(nes),
            #[cfg(feature = "mapper-all")]
            70 => nes_mapper70_init(nes),
            #[cfg(feature = "mapper-all")]
            71 => nes_mapper71_init(nes),
            #[cfg(feature = "mapper-all")]
            72 => nes_mapper72_init(nes),
            #[cfg(feature = "mapper-all")]
            73 => nes_mapper73_init(nes),
            #[cfg(feature = "mapper-all")]
            74 => nes_mapper74_init(nes),
            #[cfg(feature = "mapper-all")]
            75 => nes_mapper75_init(nes),
            #[cfg(feature = "mapper-all")]
            76 => nes_mapper76_init(nes),
            #[cfg(feature = "mapper-all")]
            77 => nes_mapper77_init(nes),
            #[cfg(feature = "mapper-all")]
            78 => nes_mapper78_init(nes),
            #[cfg(feature = "mapper-all")]
            79 => nes_mapper79_init(nes),
            #[cfg(feature = "mapper-all")]
            80 => nes_mapper80_init(nes),
            #[cfg(feature = "mapper-all")]
            82 => nes_mapper82_init(nes),
            #[cfg(feature = "mapper-all")]
            83 => nes_mapper83_init(nes),
            #[cfg(feature = "mapper-all")]
            85 => nes_mapper85_init(nes),
            #[cfg(feature = "mapper-all")]
            86 => nes_mapper86_init(nes),
            #[cfg(feature = "mapper-all")]
            87 => nes_mapper87_init(nes),
            #[cfg(feature = "mapper-all")]
            88 => nes_mapper88_init(nes),
            #[cfg(feature = "mapper-all")]
            89 => nes_mapper89_init(nes),
            #[cfg(feature = "mapper-all")]
            90 => nes_mapper90_init(nes),
            #[cfg(feature = "mapper-all")]
            91 => nes_mapper91_init(nes),
            #[cfg(feature = "mapper-all")]
            92 => nes_mapper92_init(nes),
            #[cfg(feature = "mapper-all")]
            93 => nes_mapper93_init(nes),
            #[cfg(feature = "mapper-all")]
            94 => nes_mapper94_init(nes),
            #[cfg(feature = "mapper-all")]
            95 => nes_mapper95_init(nes),
            #[cfg(feature = "mapper-all")]
            96 => nes_mapper96_init(nes),
            #[cfg(feature = "mapper-all")]
            97 => nes_mapper97_init(nes),
            #[cfg(feature = "mapper-all")]
            99 => nes_mapper99_init(nes),
            #[cfg(feature = "mapper-all")]
            101 => nes_mapper101_init(nes),
            #[cfg(feature = "mapper-all")]
            104 => nes_mapper104_init(nes),
            #[cfg(feature = "mapper-all")]
            105 => nes_mapper105_init(nes),
            #[cfg(feature = "mapper-all")]
            107 => nes_mapper107_init(nes),
            #[cfg(feature = "mapper-all")]
            111 => nes_mapper111_init(nes),
            #[cfg(feature = "mapper-all")]
            112 => nes_mapper112_init(nes),
            #[cfg(feature = "mapper-all")]
            113 => nes_mapper113_init(nes),
            #[cfg(feature = "mapper-all")]
            114 => nes_mapper114_init(nes),
            #[cfg(feature = "mapper-all")]
            115 => nes_mapper115_init(nes),
            #[cfg(feature = "mapper-all")]
            116 => nes_mapper116_init(nes),
            #[cfg(feature = "mapper-all")]
            117 => nes_mapper117_init(nes),
            #[cfg(feature = "mapper-all")]
            118 => nes_mapper118_init(nes),
            #[cfg(feature = "mapper-all")]
            119 => nes_mapper119_init(nes),
            #[cfg(feature = "mapper-all")]
            121 => nes_mapper121_init(nes),
            #[cfg(feature = "mapper-all")]
            132 => nes_mapper132_init(nes),
            #[cfg(feature = "mapper-all")]
            133 => nes_mapper133_init(nes),
            #[cfg(feature = "mapper-all")]
            136 => nes_mapper136_init(nes),
            #[cfg(feature = "mapper-all")]
            137 => nes_mapper137_init(nes),
            #[cfg(feature = "mapper-all")]
            138 => nes_mapper138_init(nes),
            #[cfg(feature = "mapper-all")]
            139 => nes_mapper139_init(nes),
            #[cfg(feature = "mapper-all")]
            140 => nes_mapper140_init(nes),
            #[cfg(feature = "mapper-all")]
            141 => nes_mapper141_init(nes),
            #[cfg(feature = "mapper-all")]
            142 => nes_mapper142_init(nes),
            #[cfg(feature = "mapper-all")]
            143 => nes_mapper143_init(nes),
            #[cfg(feature = "mapper-all")]
            144 => nes_mapper144_init(nes),
            #[cfg(feature = "mapper-all")]
            145 => nes_mapper145_init(nes),
            #[cfg(feature = "mapper-all")]
            146 => nes_mapper146_init(nes),
            #[cfg(feature = "mapper-all")]
            147 => nes_mapper147_init(nes),
            #[cfg(feature = "mapper-all")]
            148 => nes_mapper148_init(nes),
            #[cfg(feature = "mapper-all")]
            149 => nes_mapper149_init(nes),
            #[cfg(feature = "mapper-all")]
            150 => nes_mapper150_init(nes),
            #[cfg(feature = "mapper-all")]
            151 => nes_mapper151_init(nes),
            #[cfg(feature = "mapper-all")]
            152 => nes_mapper152_init(nes),
            #[cfg(feature = "mapper-all")]
            153 => nes_mapper153_init(nes),
            #[cfg(feature = "mapper-all")]
            154 => nes_mapper154_init(nes),
            #[cfg(feature = "mapper-all")]
            155 => nes_mapper155_init(nes),
            #[cfg(feature = "mapper-all")]
            158 => nes_mapper158_init(nes),
            #[cfg(feature = "mapper-all")]
            159 => nes_mapper159_init(nes),
            #[cfg(feature = "mapper-all")]
            162 => nes_mapper162_init(nes),
            #[cfg(feature = "mapper-all")]
            163 => nes_mapper163_init(nes),
            #[cfg(feature = "mapper-all")]
            164 => nes_mapper164_init(nes),
            #[cfg(feature = "mapper-all")]
            165 => nes_mapper165_init(nes),
            #[cfg(feature = "mapper-all")]
            166 => nes_mapper166_init(nes),
            #[cfg(feature = "mapper-all")]
            167 => nes_mapper167_init(nes),
            #[cfg(feature = "mapper-all")]
            168 => nes_mapper168_init(nes),
            #[cfg(feature = "mapper-all")]
            171 => nes_mapper171_init(nes),
            #[cfg(feature = "mapper-all")]
            172 => nes_mapper172_init(nes),
            #[cfg(feature = "mapper-all")]
            173 => nes_mapper173_init(nes),
            #[cfg(feature = "mapper-all")]
            175 => nes_mapper175_init(nes),
            #[cfg(feature = "mapper-all")]
            176 => nes_mapper176_init(nes),
            #[cfg(feature = "mapper-all")]
            177 => nes_mapper177_init(nes),
            #[cfg(feature = "mapper-all")]
            178 => nes_mapper178_init(nes),
            #[cfg(feature = "mapper-all")]
            179 => nes_mapper179_init(nes),
            #[cfg(feature = "mapper-all")]
            180 => nes_mapper180_init(nes),
            #[cfg(feature = "mapper-all")]
            184 => nes_mapper184_init(nes),
            #[cfg(feature = "mapper-all")]
            185 => nes_mapper185_init(nes),
            #[cfg(feature = "mapper-all")]
            187 => nes_mapper187_init(nes),
            #[cfg(feature = "mapper-all")]
            188 => nes_mapper188_init(nes),
            #[cfg(feature = "mapper-all")]
            189 => nes_mapper189_init(nes),
            #[cfg(feature = "mapper-all")]
            190 => nes_mapper190_init(nes),
            #[cfg(feature = "mapper-all")]
            191 => nes_mapper191_init(nes),
            #[cfg(feature = "mapper-all")]
            192 => nes_mapper192_init(nes),
            #[cfg(feature = "mapper-all")]
            193 => nes_mapper193_init(nes),
            #[cfg(feature = "mapper-all")]
            194 => nes_mapper194_init(nes),
            #[cfg(feature = "mapper-all")]
            195 => nes_mapper195_init(nes),
            #[cfg(feature = "mapper-all")]
            196 => nes_mapper196_init(nes),
            #[cfg(feature = "mapper-all")]
            197 => nes_mapper197_init(nes),
            #[cfg(feature = "mapper-all")]
            198 => nes_mapper198_init(nes),
            #[cfg(feature = "mapper-all")]
            199 => nes_mapper199_init(nes),
            #[cfg(feature = "mapper-all")]
            200 => nes_mapper200_init(nes),
            #[cfg(feature = "mapper-all")]
            201 => nes_mapper201_init(nes),
            #[cfg(feature = "mapper-all")]
            202 => nes_mapper202_init(nes),
            #[cfg(feature = "mapper-all")]
            203 => nes_mapper203_init(nes),
            #[cfg(feature = "mapper-all")]
            204 => nes_mapper204_init(nes),
            #[cfg(feature = "mapper-all")]
            205 => nes_mapper205_init(nes),
            #[cfg(feature = "mapper-all")]
            206 => nes_mapper206_init(nes),
            #[cfg(feature = "mapper-all")]
            207 => nes_mapper207_init(nes),
            #[cfg(feature = "mapper-all")]
            208 => nes_mapper208_init(nes),
            #[cfg(feature = "mapper-all")]
            209 => nes_mapper209_init(nes),
            #[cfg(feature = "mapper-all")]
            210 => nes_mapper210_init(nes),
            #[cfg(feature = "mapper-all")]
            211 => nes_mapper211_init(nes),
            #[cfg(feature = "mapper-all")]
            212 => nes_mapper212_init(nes),
            #[cfg(feature = "mapper-all")]
            215 => nes_mapper215_init(nes),
            #[cfg(feature = "mapper-all")]
            221 => nes_mapper221_init(nes),
            #[cfg(feature = "mapper-all")]
            225 => nes_mapper225_init(nes),
            #[cfg(feature = "mapper-all")]
            226 => nes_mapper226_init(nes),
            #[cfg(feature = "mapper-all")]
            227 => nes_mapper227_init(nes),
            #[cfg(feature = "mapper-all")]
            228 => nes_mapper228_init(nes),
            #[cfg(feature = "mapper-all")]
            229 => nes_mapper229_init(nes),
            #[cfg(feature = "mapper-all")]
            230 => nes_mapper230_init(nes),
            #[cfg(feature = "mapper-all")]
            231 => nes_mapper231_init(nes),
            #[cfg(feature = "mapper-all")]
            232 => nes_mapper232_init(nes),
            #[cfg(feature = "mapper-all")]
            233 => nes_mapper233_init(nes),
            #[cfg(feature = "mapper-all")]
            234 => nes_mapper234_init(nes),
            #[cfg(feature = "mapper-all")]
            235 => nes_mapper235_init(nes),
            #[cfg(feature = "mapper-all")]
            240 => nes_mapper240_init(nes),
            #[cfg(feature = "mapper-all")]
            241 => nes_mapper241_init(nes),
            #[cfg(feature = "mapper-all")]
            242 => nes_mapper242_init(nes),
            #[cfg(feature = "mapper-all")]
            243 => nes_mapper243_init(nes),
            #[cfg(feature = "mapper-all")]
            244 => nes_mapper244_init(nes),
            #[cfg(feature = "mapper-all")]
            245 => nes_mapper245_init(nes),
            #[cfg(feature = "mapper-all")]
            246 => nes_mapper246_init(nes),
            #[cfg(feature = "mapper-all")]
            247 => nes_mapper247_init(nes),
            #[cfg(feature = "mapper-all")]
            249 => nes_mapper249_init(nes),
            #[cfg(feature = "mapper-all")]
            250 => nes_mapper250_init(nes),
            #[cfg(feature = "mapper-all")]
            251 => nes_mapper251_init(nes),
            #[cfg(feature = "mapper-all")]
            252 => nes_mapper252_init(nes),
            #[cfg(feature = "mapper-all")]
            253 => nes_mapper253_init(nes),
            #[cfg(feature = "mapper-all")]
            254 => nes_mapper254_init(nes),
            #[cfg(feature = "mapper-all")]
            255 => nes_mapper255_init(nes),
            _ => NES_ERROR,
        }
    }
}
#[cfg(any(feature = "mapper-all", feature = "mapper0"))]
pub mod nes_mapper0;
#[cfg(any(feature = "mapper-all", feature = "mapper1"))]
pub mod nes_mapper1;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper10;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper101;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper104;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper105;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper107;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper11;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper111;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper112;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper113;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper114;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper115;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper116;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper117;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper118;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper119;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper12;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper121;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper13;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper132;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper133;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper136;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper137;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper138;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper139;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper140;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper141;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper142;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper143;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper144;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper145;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper146;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper147;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper148;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper149;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper15;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper150;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper151;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper152;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper153;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper154;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper155;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper158;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper159;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper16;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper162;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper163;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper164;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper165;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper166;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper167;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper168;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper17;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper171;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper172;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper173;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper175;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper176;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper177;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper178;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper179;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper18;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper180;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper184;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper185;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper187;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper188;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper189;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper19;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper190;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper191;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper192;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper193;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper194;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper195;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper196;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper197;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper198;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper199;
#[cfg(any(feature = "mapper-all", feature = "mapper2"))]
pub mod nes_mapper2;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper200;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper201;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper202;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper203;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper204;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper205;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper206;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper207;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper208;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper209;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper21;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper210;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper211;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper212;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper215;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper22;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper221;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper225;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper226;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper227;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper228;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper229;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper23;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper230;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper231;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper232;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper233;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper234;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper235;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper24;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper240;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper241;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper242;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper243;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper244;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper245;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper246;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper247;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper249;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper25;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper250;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper251;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper252;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper253;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper254;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper255;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper26;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper28;
#[cfg(any(feature = "mapper-all", feature = "mapper3"))]
pub mod nes_mapper3;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper30;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper31;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper32;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper33;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper34;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper36;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper37;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper38;
#[cfg(any(feature = "mapper-all", feature = "mapper4"))]
pub mod nes_mapper4;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper40;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper41;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper42;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper44;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper45;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper46;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper47;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper48;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper49;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper5;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper50;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper51;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper52;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper57;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper58;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper6;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper60;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper61;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper62;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper64;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper65;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper66;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper67;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper68;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper69;
#[cfg(any(feature = "mapper-all", feature = "mapper7"))]
pub mod nes_mapper7;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper70;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper71;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper72;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper73;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper74;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper75;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper76;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper77;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper78;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper79;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper8;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper80;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper81;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper82;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper83;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper85;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper86;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper87;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper88;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper89;
#[cfg(any(feature = "mapper-all", feature = "mapper9"))]
pub mod nes_mapper9;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper90;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper91;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper92;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper93;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper94;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper95;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper96;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper97;
#[cfg(feature = "mapper-all")]
pub mod nes_mapper99;
