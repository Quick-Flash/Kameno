// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! RV32C and Zcb instruction expansion for the PS1 recompiler.

fn bits(value: u32, hi: u32, lo: u32) -> u32 {
    (value >> lo) & ((1 << (hi - lo + 1)) - 1)
}

fn sign_extend(value: u32, width: u32) -> u32 {
    (((value << (32 - width)) as i32) >> (32 - width)) as u32
}

fn r_type(f7: u32, rs2: u32, rs1: u32, f3: u32, rd: u32, op: u32) -> u32 {
    f7 << 25 | rs2 << 20 | rs1 << 15 | f3 << 12 | rd << 7 | op
}

fn i_type(imm: u32, rs1: u32, f3: u32, rd: u32, op: u32) -> u32 {
    imm << 20 | rs1 << 15 | f3 << 12 | rd << 7 | op
}

fn store(imm: u32, rs2: u32, rs1: u32, f3: u32, op: u32) -> u32 {
    (imm >> 5) << 25 | rs2 << 20 | rs1 << 15 | f3 << 12 | (imm & 31) << 7 | op
}

/// Return zero for unsupported encodings, as expected by the generator.
#[unsafe(no_mangle)]
pub extern "C" fn rv32rec_rvc_expand(encoded: u16) -> u32 {
    let c = u32::from(encoded);
    let b = |hi, lo| bits(c, hi, lo);
    let bit = |n| bits(c, n, n);
    let f3 = b(15, 13);
    let rd = b(11, 7);
    let rs2 = b(6, 2);
    let rdp = 8 + b(4, 2);
    let rs1p = 8 + b(9, 7);
    let sign = bit(12);
    let imm6 = sign_extend(sign << 5 | rs2, 6);
    match (c & 3, f3) {
        (0, 0) => {
            // c.addi4spn
            let imm = b(10, 7) << 6 | b(12, 11) << 4 | bit(5) << 3 | bit(6) << 2;
            if imm == 0 {
                0
            } else {
                i_type(imm, 2, 0, rdp, 0x13)
            }
        }
        (0, 2 | 3 | 6 | 7) => {
            let imm = bit(5) << 6 | b(12, 10) << 3 | bit(6) << 2;
            let op = 0x03 | (f3 & 1) << 2;
            if f3 < 4 {
                i_type(imm, rs1p, 2, rdp, op)
            } else {
                store(imm, rdp, rs1p, 2, op | 0x20)
            }
        }
        (0, 4) => {
            let imm = bit(5) << 1 | bit(6);
            match b(12, 10) {
                0 => i_type(imm, rs1p, 4, rdp, 0x03),
                1 => i_type(imm & 2, rs1p, if bit(6) == 0 { 5 } else { 1 }, rdp, 0x03),
                2 => store(imm, rdp, rs1p, 0, 0x23),
                3 if bit(6) == 0 => store(imm, rdp, rs1p, 1, 0x23),
                _ => 0,
            }
        }
        (1, 0) => i_type(imm6, rd, 0, rd, 0x13),
        (1, 1 | 5) => {
            // c.jal / c.j
            let imm = sign << 11
                | bit(8) << 10
                | b(10, 9) << 8
                | bit(6) << 7
                | bit(7) << 6
                | bit(2) << 5
                | bit(11) << 4
                | b(5, 3) << 1;
            let i = sign_extend(imm, 12);
            (i >> 20 & 1) << 31
                | (i >> 1 & 0x3ff) << 21
                | (i >> 11 & 1) << 20
                | (i >> 12 & 0xff) << 12
                | u32::from(f3 == 1) << 7
                | 0x6f
        }
        (1, 2) => i_type(imm6, 0, 0, rd, 0x13),
        (1, 3) if rd == 2 => {
            let imm = sign << 9 | b(4, 3) << 7 | bit(5) << 6 | bit(2) << 5 | bit(6) << 4;
            if imm == 0 {
                0
            } else {
                i_type(sign_extend(imm, 10), 2, 0, 2, 0x13)
            }
        }
        (1, 3) if imm6 != 0 => imm6 << 12 | rd << 7 | 0x37,
        (1, 4) => match (b(11, 10), sign, b(6, 5)) {
            (0, 0, _) => i_type(rs2, rs1p, 5, rs1p, 0x13),
            (1, 0, _) => i_type(0x400 | rs2, rs1p, 5, rs1p, 0x13),
            (2, _, _) => i_type(imm6, rs1p, 7, rs1p, 0x13),
            (3, 0, 0) => r_type(0x20, rdp, rs1p, 0, rs1p, 0x33),
            (3, 0, 1) => r_type(0, rdp, rs1p, 4, rs1p, 0x33),
            (3, 0, 2) => r_type(0, rdp, rs1p, 6, rs1p, 0x33),
            (3, 0, 3) => r_type(0, rdp, rs1p, 7, rs1p, 0x33),
            (3, 1, 2) => r_type(1, rdp, rs1p, 0, rs1p, 0x33),
            (3, 1, 3) => match b(4, 2) {
                0 => i_type(255, rs1p, 7, rs1p, 0x13),
                1 => r_type(0x30, 4, rs1p, 1, rs1p, 0x13),
                2 => r_type(4, 0, rs1p, 4, rs1p, 0x33),
                3 => r_type(0x30, 5, rs1p, 1, rs1p, 0x13),
                5 => i_type(u32::MAX, rs1p, 4, rs1p, 0x13),
                _ => 0,
            },
            _ => 0,
        },
        (1, 6 | 7) => {
            // c.beqz / c.bnez
            let imm = sign << 8 | b(6, 5) << 6 | bit(2) << 5 | b(11, 10) << 3 | b(4, 3) << 1;
            let i = sign_extend(imm, 9);
            (i >> 12 & 1) << 31
                | (i >> 5 & 63) << 25
                | rs1p << 15
                | (f3 & 1) << 12
                | (i >> 1 & 15) << 8
                | (i >> 11 & 1) << 7
                | 0x63
        }
        (2, 0) if sign == 0 => i_type(rs2, rd, 1, rd, 0x13),
        (2, 2 | 3) if rd != 0 || f3 == 3 => {
            let imm = b(3, 2) << 6 | sign << 5 | b(6, 4) << 2;
            i_type(imm, 2, 2, rd, 0x03 | (f3 & 1) << 2)
        }
        (2, 4) => match (sign, rd, rs2) {
            (0, 0, 0) => 0,
            (1, 0, 0) => 0x00100073,
            (_, _, 0) => i_type(0, rd, 0, sign, 0x67),
            _ => r_type(0, rs2, rd * sign, 0, rd, 0x33),
        },
        (2, 6 | 7) => {
            let imm = b(8, 7) << 6 | b(12, 9) << 2;
            store(imm, rs2, 2, 2, 0x23 | (f3 & 1) << 2)
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::rv32rec_rvc_expand as expand;

    #[test]
    fn compressed_instructions_match_c() {
        // FNV-1a over every little-endian expansion from the original C decoder.
        let mut hash = 0xcbf29ce484222325u64;
        for encoded in 0..=u16::MAX {
            for byte in expand(encoded).to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
        }
        assert_eq!(hash, 0x768c8030c8ece9d3);
    }
}
