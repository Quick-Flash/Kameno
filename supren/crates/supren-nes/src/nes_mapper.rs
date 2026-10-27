/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes::nes_mapper_t;
use crate::nes_default::{nes_malloc, nes_memset};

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
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_ERROR: i32 = -(1_i32);
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_mapper_register_alloc")
)]
pub(crate) unsafe fn nes_mapper_register_alloc(mut nes: *mut nes, mut size: u16) -> *mut () {
    let mut block: *mut () = ::core::ptr::null_mut::<()>();
    if nes.is_null() || size == 0 {
        return NULL;
    }
    block = nes_malloc(size as i32);
    if !block.is_null() {
        nes_memset(block, 0_i32, size as usize);
        (*nes).nes_mapper.mapper_register_size = size;
    }
    block
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_prgrom_8k_wrap")
)]
unsafe fn nes_prgrom_8k_wrap(mut nes: *mut nes, mut src: u16) -> u16 {
    let total_8k = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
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
pub(crate) unsafe fn nes_load_prgrom_8k(mut nes: *mut nes, mut des: u8, mut src: u16) -> i32 {
    src = nes_prgrom_8k_wrap(nes, src);
    let offset = 8192_u32 * u32::from(src);
    let mapped = (*nes).bus.prg_base + offset;
    if (*nes).prg_offsets[usize::from(des)] != mapped {
        (*nes).nes_cpu.fetch_base = 0;
    }
    (*nes).prg_offsets[usize::from(des)] = mapped;
    if (*nes).bus.table.is_some() {
        (*nes).nes_cpu.prg_banks[usize::from(des)] = ::core::ptr::null_mut();
    } else {
        (*nes).nes_cpu.prg_banks[usize::from(des)] = (*nes).nes_rom.prg_rom.offset(offset as isize);
    }
    return NES_STREAM_OK;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_prgrom_16k")
)]
pub(crate) unsafe fn nes_load_prgrom_16k(mut nes: *mut nes, mut des: u8, mut src: u16) -> i32 {
    nes_load_prgrom_8k(nes, des.wrapping_mul(2), src.wrapping_mul(2));
    nes_load_prgrom_8k(
        nes,
        des.wrapping_mul(2).wrapping_add(1),
        src.wrapping_mul(2).wrapping_add(1),
    );
    return NES_STREAM_OK;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_prgrom_32k")
)]
pub(crate) unsafe fn nes_load_prgrom_32k(mut nes: *mut nes, mut des: u8, mut src: u16) -> i32 {
    let mut i: u8 = 0_u8;
    while i < 4 {
        nes_load_prgrom_8k(nes, i, src.wrapping_mul(4).wrapping_add(u16::from(i)));
        i = i.wrapping_add(1);
    }
    return NES_STREAM_OK;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_chrrom_1k")
)]
pub(crate) unsafe fn nes_load_chrrom_1k(mut nes: *mut nes, mut des: u8, mut src: u16) -> i32 {
    if (*nes).nes_rom.chr_rom_size != 0 {
        let total_1k = (*nes).nes_rom.chr_rom_size.wrapping_mul(8);
        if src >= total_1k {
            src %= total_1k;
        }
    } else {
        src = u16::from(des);
    }
    let offset = 1024_u32 * u32::from(src);
    (*nes).chr_offsets[usize::from(des)] = (*nes).bus.chr_base + offset;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[usize::from(des)] =
        if (*nes).bus.table.is_some() {
            ::core::ptr::null_mut()
        } else {
            (*nes).nes_rom.chr_rom.add(offset as usize)
        };
    return NES_STREAM_OK;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_chrrom_4k")
)]
pub(crate) unsafe fn nes_load_chrrom_4k(mut nes: *mut nes, mut des: u8, mut src: u16) -> i32 {
    if des >= 2 {
        return NES_STREAM_ERR_READ;
    }
    if (*nes).nes_rom.chr_rom_size != 0 {
        let total_4k = (*nes).nes_rom.chr_rom_size.wrapping_mul(2);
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
        // SAFETY: `des < 2` and `i < 4`, so `slot` stays in both eight-entry
        // mapper arrays. The guard also makes invalid mapper calls harmless.
        *(*nes).chr_offsets.get_unchecked_mut(slot) = (*nes).bus.chr_base + offset;
        *(*nes)
            .nes_ppu
            .c2rust_unnamed_7
            .c2rust_unnamed
            .pattern_table
            .get_unchecked_mut(slot) = if (*nes).bus.table.is_some() {
            ::core::ptr::null_mut()
        } else {
            (*nes).nes_rom.chr_rom.add(offset as usize)
        };
        i = i.wrapping_add(1);
    }
    return NES_STREAM_OK;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_chrrom_8k")
)]
pub(crate) unsafe fn nes_load_chrrom_8k(mut nes: *mut nes, mut des: u8, mut src: u16) -> i32 {
    if (*nes).nes_rom.chr_rom_size != 0 {
        if src >= (*nes).nes_rom.chr_rom_size {
            src %= (*nes).nes_rom.chr_rom_size;
        }
    } else {
        src = u16::from(des);
    }
    let mut i: usize = 0_usize;
    while i < 8_usize {
        let slot = usize::from(des) + i;
        let offset = (u32::from(src) * 8 + i as u32) * 1024;
        (*nes).chr_offsets[slot] = (*nes).bus.chr_base + offset;
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot] =
            if (*nes).bus.table.is_some() {
                ::core::ptr::null_mut()
            } else {
                (*nes).nes_rom.chr_rom.add(offset as usize)
            };
        i = i.wrapping_add(1);
    }
    return NES_STREAM_OK;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_mapper_write_ignore")
)]
unsafe fn nes_mapper_write_ignore(mut nes: *mut nes, mut write_addr: u16, mut data: u8) {}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper.nes_load_mapper")
)]
pub(crate) unsafe fn nes_load_mapper(mut nes: *mut nes) -> i32 {
    nes_memset(
        &raw mut (*nes).nes_mapper as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper_t>() as usize,
    );
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write_ignore as unsafe fn(*mut nes, u16, u8) -> ())
            as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    match (*nes).nes_rom.mapper_number {
        #[cfg(any(feature = "mapper-all", feature = "mapper0"))]
        0 => return nes_mapper0_init(nes),
        #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
        1 => return nes_mapper1_init(nes),
        #[cfg(any(feature = "mapper-all", feature = "mapper2"))]
        2 => return nes_mapper2_init(nes),
        #[cfg(any(feature = "mapper-all", feature = "mapper3"))]
        3 => return nes_mapper3_init(nes),
        #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
        4 => return nes_mapper4_init(nes),
        #[cfg(feature = "mapper-all")]
        5 => return nes_mapper5_init(nes),
        #[cfg(feature = "mapper-all")]
        6 => return nes_mapper6_init(nes),
        #[cfg(any(feature = "mapper-all", feature = "mapper7"))]
        7 => return nes_mapper7_init(nes),
        #[cfg(feature = "mapper-all")]
        8 => return nes_mapper8_init(nes),
        #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
        9 => return nes_mapper9_init(nes),
        #[cfg(feature = "mapper-all")]
        10 => return nes_mapper10_init(nes),
        #[cfg(feature = "mapper-all")]
        11 => return nes_mapper11_init(nes),
        #[cfg(feature = "mapper-all")]
        12 => return nes_mapper12_init(nes),
        #[cfg(feature = "mapper-all")]
        13 => return nes_mapper13_init(nes),
        #[cfg(feature = "mapper-all")]
        15 => return nes_mapper15_init(nes),
        #[cfg(feature = "mapper-all")]
        16 => return nes_mapper16_init(nes),
        #[cfg(feature = "mapper-all")]
        17 => return nes_mapper17_init(nes),
        #[cfg(feature = "mapper-all")]
        18 => return nes_mapper18_init(nes),
        #[cfg(feature = "mapper-all")]
        19 => return nes_mapper19_init(nes),
        #[cfg(feature = "mapper-all")]
        21 => return nes_mapper21_init(nes),
        #[cfg(feature = "mapper-all")]
        22 => return nes_mapper22_init(nes),
        #[cfg(feature = "mapper-all")]
        23 => return nes_mapper23_init(nes),
        #[cfg(feature = "mapper-all")]
        24 => return nes_mapper24_init(nes),
        #[cfg(feature = "mapper-all")]
        25 => return nes_mapper25_init(nes),
        #[cfg(feature = "mapper-all")]
        26 => return nes_mapper26_init(nes),
        #[cfg(feature = "mapper-all")]
        28 => return nes_mapper28_init(nes),
        #[cfg(feature = "mapper-all")]
        30 => return nes_mapper30_init(nes),
        #[cfg(feature = "mapper-all")]
        31 => return nes_mapper31_init(nes),
        #[cfg(feature = "mapper-all")]
        32 => return nes_mapper32_init(nes),
        #[cfg(feature = "mapper-all")]
        33 => return nes_mapper33_init(nes),
        #[cfg(feature = "mapper-all")]
        34 => return nes_mapper34_init(nes),
        #[cfg(feature = "mapper-all")]
        36 => return nes_mapper36_init(nes),
        #[cfg(feature = "mapper-all")]
        37 => return nes_mapper37_init(nes),
        #[cfg(feature = "mapper-all")]
        38 => return nes_mapper38_init(nes),
        #[cfg(feature = "mapper-all")]
        40 => return nes_mapper40_init(nes),
        #[cfg(feature = "mapper-all")]
        41 => return nes_mapper41_init(nes),
        #[cfg(feature = "mapper-all")]
        42 => return nes_mapper42_init(nes),
        #[cfg(feature = "mapper-all")]
        44 => return nes_mapper44_init(nes),
        #[cfg(feature = "mapper-all")]
        45 => return nes_mapper45_init(nes),
        #[cfg(feature = "mapper-all")]
        46 => return nes_mapper46_init(nes),
        #[cfg(feature = "mapper-all")]
        47 => return nes_mapper47_init(nes),
        #[cfg(feature = "mapper-all")]
        48 => return nes_mapper48_init(nes),
        #[cfg(feature = "mapper-all")]
        49 => return nes_mapper49_init(nes),
        #[cfg(feature = "mapper-all")]
        50 => return nes_mapper50_init(nes),
        #[cfg(feature = "mapper-all")]
        51 => return nes_mapper51_init(nes),
        #[cfg(feature = "mapper-all")]
        52 => return nes_mapper52_init(nes),
        #[cfg(feature = "mapper-all")]
        57 => return nes_mapper57_init(nes),
        #[cfg(feature = "mapper-all")]
        58 => return nes_mapper58_init(nes),
        #[cfg(feature = "mapper-all")]
        60 => return nes_mapper60_init(nes),
        #[cfg(feature = "mapper-all")]
        61 => return nes_mapper61_init(nes),
        #[cfg(feature = "mapper-all")]
        62 => return nes_mapper62_init(nes),
        #[cfg(feature = "mapper-all")]
        64 => return nes_mapper64_init(nes),
        #[cfg(feature = "mapper-all")]
        65 => return nes_mapper65_init(nes),
        #[cfg(feature = "mapper-all")]
        66 => return nes_mapper66_init(nes),
        #[cfg(feature = "mapper-all")]
        67 => return nes_mapper67_init(nes),
        #[cfg(feature = "mapper-all")]
        68 => return nes_mapper68_init(nes),
        #[cfg(feature = "mapper-all")]
        69 => return nes_mapper69_init(nes),
        #[cfg(feature = "mapper-all")]
        70 => return nes_mapper70_init(nes),
        #[cfg(feature = "mapper-all")]
        71 => return nes_mapper71_init(nes),
        #[cfg(feature = "mapper-all")]
        72 => return nes_mapper72_init(nes),
        #[cfg(feature = "mapper-all")]
        73 => return nes_mapper73_init(nes),
        #[cfg(feature = "mapper-all")]
        74 => return nes_mapper74_init(nes),
        #[cfg(feature = "mapper-all")]
        75 => return nes_mapper75_init(nes),
        #[cfg(feature = "mapper-all")]
        76 => return nes_mapper76_init(nes),
        #[cfg(feature = "mapper-all")]
        77 => return nes_mapper77_init(nes),
        #[cfg(feature = "mapper-all")]
        78 => return nes_mapper78_init(nes),
        #[cfg(feature = "mapper-all")]
        79 => return nes_mapper79_init(nes),
        #[cfg(feature = "mapper-all")]
        80 => return nes_mapper80_init(nes),
        #[cfg(feature = "mapper-all")]
        82 => return nes_mapper82_init(nes),
        #[cfg(feature = "mapper-all")]
        83 => return nes_mapper83_init(nes),
        #[cfg(feature = "mapper-all")]
        85 => return nes_mapper85_init(nes),
        #[cfg(feature = "mapper-all")]
        86 => return nes_mapper86_init(nes),
        #[cfg(feature = "mapper-all")]
        87 => return nes_mapper87_init(nes),
        #[cfg(feature = "mapper-all")]
        88 => return nes_mapper88_init(nes),
        #[cfg(feature = "mapper-all")]
        89 => return nes_mapper89_init(nes),
        #[cfg(feature = "mapper-all")]
        90 => return nes_mapper90_init(nes),
        #[cfg(feature = "mapper-all")]
        91 => return nes_mapper91_init(nes),
        #[cfg(feature = "mapper-all")]
        92 => return nes_mapper92_init(nes),
        #[cfg(feature = "mapper-all")]
        93 => return nes_mapper93_init(nes),
        #[cfg(feature = "mapper-all")]
        94 => return nes_mapper94_init(nes),
        #[cfg(feature = "mapper-all")]
        95 => return nes_mapper95_init(nes),
        #[cfg(feature = "mapper-all")]
        96 => return nes_mapper96_init(nes),
        #[cfg(feature = "mapper-all")]
        97 => return nes_mapper97_init(nes),
        #[cfg(feature = "mapper-all")]
        99 => return nes_mapper99_init(nes),
        #[cfg(feature = "mapper-all")]
        101 => return nes_mapper101_init(nes),
        #[cfg(feature = "mapper-all")]
        104 => return nes_mapper104_init(nes),
        #[cfg(feature = "mapper-all")]
        105 => return nes_mapper105_init(nes),
        #[cfg(feature = "mapper-all")]
        107 => return nes_mapper107_init(nes),
        #[cfg(feature = "mapper-all")]
        111 => return nes_mapper111_init(nes),
        #[cfg(feature = "mapper-all")]
        112 => return nes_mapper112_init(nes),
        #[cfg(feature = "mapper-all")]
        113 => return nes_mapper113_init(nes),
        #[cfg(feature = "mapper-all")]
        114 => return nes_mapper114_init(nes),
        #[cfg(feature = "mapper-all")]
        115 => return nes_mapper115_init(nes),
        #[cfg(feature = "mapper-all")]
        116 => return nes_mapper116_init(nes),
        #[cfg(feature = "mapper-all")]
        117 => return nes_mapper117_init(nes),
        #[cfg(feature = "mapper-all")]
        118 => return nes_mapper118_init(nes),
        #[cfg(feature = "mapper-all")]
        119 => return nes_mapper119_init(nes),
        #[cfg(feature = "mapper-all")]
        121 => return nes_mapper121_init(nes),
        #[cfg(feature = "mapper-all")]
        132 => return nes_mapper132_init(nes),
        #[cfg(feature = "mapper-all")]
        133 => return nes_mapper133_init(nes),
        #[cfg(feature = "mapper-all")]
        136 => return nes_mapper136_init(nes),
        #[cfg(feature = "mapper-all")]
        137 => return nes_mapper137_init(nes),
        #[cfg(feature = "mapper-all")]
        138 => return nes_mapper138_init(nes),
        #[cfg(feature = "mapper-all")]
        139 => return nes_mapper139_init(nes),
        #[cfg(feature = "mapper-all")]
        140 => return nes_mapper140_init(nes),
        #[cfg(feature = "mapper-all")]
        141 => return nes_mapper141_init(nes),
        #[cfg(feature = "mapper-all")]
        142 => return nes_mapper142_init(nes),
        #[cfg(feature = "mapper-all")]
        143 => return nes_mapper143_init(nes),
        #[cfg(feature = "mapper-all")]
        144 => return nes_mapper144_init(nes),
        #[cfg(feature = "mapper-all")]
        145 => return nes_mapper145_init(nes),
        #[cfg(feature = "mapper-all")]
        146 => return nes_mapper146_init(nes),
        #[cfg(feature = "mapper-all")]
        147 => return nes_mapper147_init(nes),
        #[cfg(feature = "mapper-all")]
        148 => return nes_mapper148_init(nes),
        #[cfg(feature = "mapper-all")]
        149 => return nes_mapper149_init(nes),
        #[cfg(feature = "mapper-all")]
        150 => return nes_mapper150_init(nes),
        #[cfg(feature = "mapper-all")]
        151 => return nes_mapper151_init(nes),
        #[cfg(feature = "mapper-all")]
        152 => return nes_mapper152_init(nes),
        #[cfg(feature = "mapper-all")]
        153 => return nes_mapper153_init(nes),
        #[cfg(feature = "mapper-all")]
        154 => return nes_mapper154_init(nes),
        #[cfg(feature = "mapper-all")]
        155 => return nes_mapper155_init(nes),
        #[cfg(feature = "mapper-all")]
        158 => return nes_mapper158_init(nes),
        #[cfg(feature = "mapper-all")]
        159 => return nes_mapper159_init(nes),
        #[cfg(feature = "mapper-all")]
        162 => return nes_mapper162_init(nes),
        #[cfg(feature = "mapper-all")]
        163 => return nes_mapper163_init(nes),
        #[cfg(feature = "mapper-all")]
        164 => return nes_mapper164_init(nes),
        #[cfg(feature = "mapper-all")]
        165 => return nes_mapper165_init(nes),
        #[cfg(feature = "mapper-all")]
        166 => return nes_mapper166_init(nes),
        #[cfg(feature = "mapper-all")]
        167 => return nes_mapper167_init(nes),
        #[cfg(feature = "mapper-all")]
        168 => return nes_mapper168_init(nes),
        #[cfg(feature = "mapper-all")]
        171 => return nes_mapper171_init(nes),
        #[cfg(feature = "mapper-all")]
        172 => return nes_mapper172_init(nes),
        #[cfg(feature = "mapper-all")]
        173 => return nes_mapper173_init(nes),
        #[cfg(feature = "mapper-all")]
        175 => return nes_mapper175_init(nes),
        #[cfg(feature = "mapper-all")]
        176 => return nes_mapper176_init(nes),
        #[cfg(feature = "mapper-all")]
        177 => return nes_mapper177_init(nes),
        #[cfg(feature = "mapper-all")]
        178 => return nes_mapper178_init(nes),
        #[cfg(feature = "mapper-all")]
        179 => return nes_mapper179_init(nes),
        #[cfg(feature = "mapper-all")]
        180 => return nes_mapper180_init(nes),
        #[cfg(feature = "mapper-all")]
        184 => return nes_mapper184_init(nes),
        #[cfg(feature = "mapper-all")]
        185 => return nes_mapper185_init(nes),
        #[cfg(feature = "mapper-all")]
        187 => return nes_mapper187_init(nes),
        #[cfg(feature = "mapper-all")]
        188 => return nes_mapper188_init(nes),
        #[cfg(feature = "mapper-all")]
        189 => return nes_mapper189_init(nes),
        #[cfg(feature = "mapper-all")]
        190 => return nes_mapper190_init(nes),
        #[cfg(feature = "mapper-all")]
        191 => return nes_mapper191_init(nes),
        #[cfg(feature = "mapper-all")]
        192 => return nes_mapper192_init(nes),
        #[cfg(feature = "mapper-all")]
        193 => return nes_mapper193_init(nes),
        #[cfg(feature = "mapper-all")]
        194 => return nes_mapper194_init(nes),
        #[cfg(feature = "mapper-all")]
        195 => return nes_mapper195_init(nes),
        #[cfg(feature = "mapper-all")]
        196 => return nes_mapper196_init(nes),
        #[cfg(feature = "mapper-all")]
        197 => return nes_mapper197_init(nes),
        #[cfg(feature = "mapper-all")]
        198 => return nes_mapper198_init(nes),
        #[cfg(feature = "mapper-all")]
        199 => return nes_mapper199_init(nes),
        #[cfg(feature = "mapper-all")]
        200 => return nes_mapper200_init(nes),
        #[cfg(feature = "mapper-all")]
        201 => return nes_mapper201_init(nes),
        #[cfg(feature = "mapper-all")]
        202 => return nes_mapper202_init(nes),
        #[cfg(feature = "mapper-all")]
        203 => return nes_mapper203_init(nes),
        #[cfg(feature = "mapper-all")]
        204 => return nes_mapper204_init(nes),
        #[cfg(feature = "mapper-all")]
        205 => return nes_mapper205_init(nes),
        #[cfg(feature = "mapper-all")]
        206 => return nes_mapper206_init(nes),
        #[cfg(feature = "mapper-all")]
        207 => return nes_mapper207_init(nes),
        #[cfg(feature = "mapper-all")]
        208 => return nes_mapper208_init(nes),
        #[cfg(feature = "mapper-all")]
        209 => return nes_mapper209_init(nes),
        #[cfg(feature = "mapper-all")]
        210 => return nes_mapper210_init(nes),
        #[cfg(feature = "mapper-all")]
        211 => return nes_mapper211_init(nes),
        #[cfg(feature = "mapper-all")]
        212 => return nes_mapper212_init(nes),
        #[cfg(feature = "mapper-all")]
        215 => return nes_mapper215_init(nes),
        #[cfg(feature = "mapper-all")]
        221 => return nes_mapper221_init(nes),
        #[cfg(feature = "mapper-all")]
        225 => return nes_mapper225_init(nes),
        #[cfg(feature = "mapper-all")]
        226 => return nes_mapper226_init(nes),
        #[cfg(feature = "mapper-all")]
        227 => return nes_mapper227_init(nes),
        #[cfg(feature = "mapper-all")]
        228 => return nes_mapper228_init(nes),
        #[cfg(feature = "mapper-all")]
        229 => return nes_mapper229_init(nes),
        #[cfg(feature = "mapper-all")]
        230 => return nes_mapper230_init(nes),
        #[cfg(feature = "mapper-all")]
        231 => return nes_mapper231_init(nes),
        #[cfg(feature = "mapper-all")]
        232 => return nes_mapper232_init(nes),
        #[cfg(feature = "mapper-all")]
        233 => return nes_mapper233_init(nes),
        #[cfg(feature = "mapper-all")]
        234 => return nes_mapper234_init(nes),
        #[cfg(feature = "mapper-all")]
        235 => return nes_mapper235_init(nes),
        #[cfg(feature = "mapper-all")]
        240 => return nes_mapper240_init(nes),
        #[cfg(feature = "mapper-all")]
        241 => return nes_mapper241_init(nes),
        #[cfg(feature = "mapper-all")]
        242 => return nes_mapper242_init(nes),
        #[cfg(feature = "mapper-all")]
        243 => return nes_mapper243_init(nes),
        #[cfg(feature = "mapper-all")]
        244 => return nes_mapper244_init(nes),
        #[cfg(feature = "mapper-all")]
        245 => return nes_mapper245_init(nes),
        #[cfg(feature = "mapper-all")]
        246 => return nes_mapper246_init(nes),
        #[cfg(feature = "mapper-all")]
        247 => return nes_mapper247_init(nes),
        #[cfg(feature = "mapper-all")]
        249 => return nes_mapper249_init(nes),
        #[cfg(feature = "mapper-all")]
        250 => return nes_mapper250_init(nes),
        #[cfg(feature = "mapper-all")]
        251 => return nes_mapper251_init(nes),
        #[cfg(feature = "mapper-all")]
        252 => return nes_mapper252_init(nes),
        #[cfg(feature = "mapper-all")]
        253 => return nes_mapper253_init(nes),
        #[cfg(feature = "mapper-all")]
        254 => return nes_mapper254_init(nes),
        #[cfg(feature = "mapper-all")]
        255 => return nes_mapper255_init(nes),
        _ => NES_ERROR,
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
