// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! R3000A operands and effects for the RV32 recompiler.

const LO: u64 = 1 << 32;
const HI: u64 = 1 << 33;
const GPRS: u64 = 0xffff_fffe;
const LOAD: u32 = 1 << 0;
const STORE: u32 = 1 << 1;
const DELAY: u32 = 1 << 2;
const BRANCH: u32 = 1 << 3;
const LINK: u32 = 1 << 4;
const TRAP: u32 = 1 << 5;
const EXC: u32 = 1 << 6;
const COP0: u32 = 1 << 7;
const COP2: u32 = 1 << 8;
const HLE: u32 = 1 << 9;
const PARTIAL: u32 = 1 << 10;
const CHECK: u32 = 1 << 11;
const RESERVED: u32 = 1 << 12;
const UNHANDLED: u32 = 1 << 13;
const DFLUSH: u32 = 1 << 14;
const CU: u32 = 1 << 15;
const MAYEXC: u32 = 1 << 16;
const PRECISE: u32 = 1 << 17;
const STEP: u32 = 1 << 18;
const MAP: u32 = 1 << 19;
const SETCU: u32 = 1 << 20;
const DEBUG: u32 = 1 << 21;
const MULDIV: u32 = 1 << 22;
const JTEST: u32 = 1 << 23;

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct Op {
    pub(crate) reads: u64,
    pub(crate) writes: u64,
    pub(crate) legacy_uses: u32,
    pub(crate) effect: u32,
    pub(crate) kind: u8,
    pub(crate) width: u8,
}

fn gpr(n: u32) -> u64 {
    if n == 0 { 0 } else { 1 << n }
}

// Generator decisions use every register field, even unused operands.
fn legacy_uses(code: u32, op: u32, rs: u32, rt: u32, rd: u32) -> u32 {
    let mask = 1 << rs | 1 << rt | 1 << rd;
    match op {
        0 if code & 0x3e == 0x0c => u32::MAX,
        1 if rt & 16 != 0 => mask | 1 << 31,
        3 => mask | 1 << 31,
        0x10 | 0x3b => u32::MAX,
        _ => mask,
    }
}

fn kind(op: u32, f: u32, rs: u32, rt: u32) -> u8 {
    const NATIVE: u8 = 0;
    const OTHER: u8 = 1;
    const LOAD: u8 = 2;
    const STORE: u8 = 3;
    const END: u8 = 4;
    match op {
        0 => match f {
            0 | 2..=4 | 6 | 7 | 0x20..=0x27 | 0x2a | 0x2b => NATIVE,
            0x10..=0x13 | 0x18..=0x1b => OTHER,
            _ => END,
        },
        8..=15 => NATIVE,
        0x12 if matches!(rs, 0 | 2) && rt != 0 => LOAD,
        0x20..=0x26 if rt != 0 => LOAD,
        0x12 | 0x20..=0x26 | 0x32 => OTHER,
        0x28..=0x2b | 0x2e | 0x3a => STORE,
        _ => END,
    }
}

fn special(f: u32, rs: u64, rt: u64, rd: u64) -> (u64, u64, u32) {
    match f {
        0 | 2 | 3 => (rt, rd, 0),
        4 | 6 | 7 | 0x21 | 0x23..=0x27 | 0x2a | 0x2b => (rs | rt, rd, 0),
        8 => (rs, 0, BRANCH | JTEST),
        9 => (rs, rd, BRANCH | DFLUSH | if rd != 0 { LINK } else { 0 }),
        12 | 13 => (0, 0, EXC),
        16 => (HI, rd, MULDIV),
        17 => (rs, HI, 0),
        18 => (LO, rd, MULDIV),
        19 => (rs, LO, 0),
        24..=27 => (rs | rt, HI | LO, MULDIV),
        32 | 34 => (rs | rt, rd, TRAP),
        _ => (0, 0, RESERVED),
    }
}

fn cop0(rs: u32, rt: u64, rd: u32, f: u32) -> (u64, u64, u32) {
    if rs & 16 != 0 {
        return (
            0,
            0,
            match f & 31 {
                16 => COP0 | MAYEXC,
                1 | 2 | 6 | 8 => RESERVED,
                _ => UNHANDLED,
            },
        );
    }
    match rs {
        0 => (
            0,
            rt,
            COP0 | DELAY | if 0x417 >> rd & 1 != 0 { RESERVED } else { 0 },
        ),
        4 => (
            rt,
            0,
            COP0 | match rd {
                12 => MAYEXC | STEP | MAP | SETCU,
                13 => MAYEXC,
                3 | 5 | 7 | 9 | 11 => DEBUG,
                _ => 0,
            },
        ),
        2 | 6 => (0, 0, RESERVED),
        _ => (0, 0, UNHANDLED),
    }
}

fn decode(code: u32) -> Op {
    let op = code >> 26;
    let f = code & 63;
    let rsn = code >> 21 & 31;
    let rtn = code >> 16 & 31;
    let rdn = code >> 11 & 31;
    let rs = gpr(rsn);
    let rt = gpr(rtn);
    let rd = gpr(rdn);
    let mut result = Op {
        kind: kind(op, f, rsn, rtn),
        legacy_uses: legacy_uses(code, op, rsn, rtn, rdn),
        ..Op::default()
    };
    let (reads, writes, effect) = match op {
        0 => special(f, rs, rt, rd),
        1 if matches!(rtn, 16 | 17) => (rs, gpr(31), BRANCH | LINK | DFLUSH),
        1 | 6 | 7 => (rs, 0, BRANCH),
        2 => (0, 0, BRANCH),
        3 => (0, gpr(31), BRANCH | LINK | DFLUSH),
        4 | 5 => (rs | rt, 0, BRANCH),
        8 => (rs, rt, TRAP),
        9..=14 => (rs, rt, 0),
        15 => (0, rt, 0),
        16 => cop0(rsn, rt, rdn, f),
        17 | 19 => (0, 0, CU | UNHANDLED),
        18 => match rsn {
            16..=31 => (0, 0, CU | COP2),
            0 | 2 => (0, rt, CU | COP2 | DELAY),
            4 | 6 => (rt, 0, CU | COP2),
            _ => (0, 0, CU | COP2 | UNHANDLED),
        },
        0x20..=0x26 => {
            let partial = matches!(op, 0x22 | 0x26);
            result.width = match op {
                0x20 | 0x24 => 1,
                0x21 | 0x25 => 2,
                _ => 4,
            };
            if partial {
                (rs | rt, rt, LOAD | DELAY | PARTIAL | PRECISE)
            } else {
                (rs, rt, LOAD | DELAY | PRECISE)
            }
        }
        0x28..=0x2b | 0x2e => {
            result.width = match op {
                0x28 => 1,
                0x29 => 2,
                _ => 4,
            };
            let partial = if matches!(op, 0x2a | 0x2e) {
                PARTIAL
            } else {
                0
            };
            (rs | rt, 0, STORE | PRECISE | partial)
        }
        0x32 | 0x3a => {
            result.width = 4;
            let access = if op == 0x32 { LOAD } else { STORE };
            (rs, 0, access | COP2 | PRECISE)
        }
        0x3b if code & 0x03ff_ffff < 27 => (GPRS | HI | LO, GPRS | HI | LO, HLE | DFLUSH),
        0x30 | 0x31 | 0x33 | 0x38 | 0x39 | 0x3b => {
            result.width = 4;
            (rs, 0, CHECK | MAYEXC)
        }
        _ => (0, 0, RESERVED),
    };
    result.reads = reads;
    result.writes = writes;
    result.effect = effect;
    result
}

/// Caller supplies writable storage for one C-compatible instruction descriptor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_decode(code: u32, out: *mut Op) {
    unsafe { out.write(decode(code)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delayed_load_and_link_effects() {
        let lwl = decode(0x22 << 26 | 4 << 21 | 5 << 16);
        assert_eq!(lwl.reads, gpr(4) | gpr(5));
        assert_eq!(lwl.writes, gpr(5));
        assert_eq!(lwl.effect, LOAD | DELAY | PARTIAL | PRECISE);
        assert_eq!(lwl.width, 4);
        let jalr = decode(4 << 21 | 9);
        assert_eq!(jalr.writes, 0);
        assert_eq!(jalr.effect, BRANCH | DFLUSH);
        let jal = decode(3 << 26);
        assert_eq!(jal.writes, gpr(31));
        assert_eq!(jal.effect, BRANCH | LINK | DFLUSH);
    }

    #[test]
    fn hle_boundary_and_cop0_status() {
        let hle = decode(0x3b << 26 | 26);
        assert_eq!(hle.effect, HLE | DFLUSH);
        assert_eq!(hle.writes, GPRS | HI | LO);
        let swc3 = decode(0x3b << 26 | 27);
        assert_eq!(swc3.effect, CHECK | MAYEXC);
        assert_eq!(swc3.width, 4);
        let status = decode(0x10 << 26 | 4 << 21 | 5 << 16 | 12 << 11);
        assert_eq!(status.effect, COP0 | MAYEXC | STEP | MAP | SETCU);
        assert_eq!(status.reads, gpr(5));
    }
}
