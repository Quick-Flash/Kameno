/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SM83 instruction execution: opcode dispatch and CB-prefixed operations.


use crate::core::*;

/// Machine cycles (T-cycles) for each opcode, before branch and interrupt adjustments.
const OP_CYCLES: [u8; 256] = [
        4,
        12,
        8,
        8,
        4,
        4,
        8,
        4,
        20,
        8,
        8,
        8,
        4,
        4,
        8,
        4,
        4,
        12,
        8,
        8,
        4,
        4,
        8,
        4,
        12,
        8,
        8,
        8,
        4,
        4,
        8,
        4,
        8,
        12,
        8,
        8,
        4,
        4,
        8,
        4,
        8,
        8,
        8,
        8,
        4,
        4,
        8,
        4,
        8,
        12,
        8,
        8,
        12,
        12,
        12,
        4,
        8,
        8,
        8,
        8,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        8,
        8,
        8,
        8,
        8,
        8,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        8,
        12,
        12,
        16,
        12,
        16,
        8,
        16,
        8,
        16,
        12,
        8,
        12,
        24,
        8,
        16,
        8,
        12,
        12,
        0,
        12,
        16,
        8,
        16,
        8,
        16,
        12,
        0,
        12,
        0,
        8,
        16,
        12,
        12,
        8,
        0,
        0,
        16,
        8,
        16,
        16,
        4,
        16,
        0,
        0,
        0,
        8,
        16,
        12,
        12,
        8,
        4,
        0,
        16,
        8,
        16,
        12,
        8,
        16,
        4,
        0,
        0,
        8,
        16,
    ];

/// CB-prefixed cycles: (HL) operands take 16 (BIT b,(HL) takes 12), register operands 8.
const fn cb_cycles(cbop: usize) -> u8 {
    if cbop & 0x7 != 6 {
        8
    } else if cbop >> 6 == 1 {
        12
    } else {
        16
    }
}

/// Extra T-cycles when a conditional branch is taken (JR/JP +4, CALL/RET +12).
const fn taken_extra(op: usize) -> u8 {
    match op {
        0x20 | 0x28 | 0x30 | 0x38 | 0xC2 | 0xCA | 0xD2 | 0xDA => 4,
        0xC0 | 0xC4 | 0xC8 | 0xCC | 0xD0 | 0xD4 | 0xD8 | 0xDC => 12,
        _ => 0,
    }
}

const fn build_cycles() -> [[u8; 2]; 512] {
    let mut table = [[0u8; 2]; 512];
    let mut op = 0;
    while op < 256 {
        table[op] = [OP_CYCLES[op], OP_CYCLES[op] + taken_extra(op)];
        table[256 + op] = [cb_cycles(op), cb_cycles(op)];
        op += 1;
    }
    table
}

/// Single cycle lookup: `[not taken, taken]` for base opcodes (0..256) and
/// CB-prefixed opcodes (256..512, never conditional).
const CYCLES: [[u8; 2]; 512] = build_cycles();

/// CB-prefixed operations. The operand is read once and written back once.


/// CB 0x00-0x3F: RLC, RRC, RL, RR, SLA, SRA, SWAP, SRL. `op` is opcode bits 3-5.


/// BIT b: Z from the bit, N clear, H set; C unchanged.


/// Clears HALT and, when IME allows, services the highest-priority pending interrupt.
/// Returns the extra cycles the service costs.


/// Reads an 8-bit operand in SM83 encoding order: B C D E H L (HL) A.


/// Writes an 8-bit operand in SM83 encoding order: B C D E H L (HL) A.


/// Condition code from opcode bits 3-4: NZ, Z, NC, C.


/// Reads a 16-bit immediate, low byte first.




/// Pushes high byte first, then low byte.


/// Pops low byte first, then high byte. Returns (lo, hi).


/// Register pair in PUSH/POP encoding: BC, DE, HL, AF. Returns (hi, lo).


/// Inverse of `r16_pair`. POP AF takes flags from the low byte's top nibble.


/// JR e: relative jump, always taken.


/// JR cc, e: operand is always read; taken adds 4 cycles.


/// JP cc, nn: address always read; taken adds 4 cycles.


/// CALL nn.


/// CALL cc, nn: address always read; taken pushes and adds 12 cycles.


/// RET.


/// RET cc: taken adds 12 cycles.


/// RST: push PC, jump to `target` (0x00-0x38).


/// 16-bit register by SM83 encoding: BC, DE, HL, SP.


/// LD rr, nn: BC, DE, HL or SP (index 3).






/// ADD HL, rr: N=0, H from bit 11 carry, C from bit 15 carry.


/// ADD HL, HL: H uses bit 12 of the shifted result, as the original arm did.


/// LD (BC|DE|HL+|HL-), A. Opcode bits 4-5 select the address register; 0x22/0x32 step HL.


/// LD A, (BC|DE|HL+|HL-). Opcode bits 4-5 select the address register; 0x2A/0x3A step HL.


/// RLCA: rotate A left, bit 7 into C and bit 0.


/// RRCA: rotate A right, bit 0 into C and bit 7.


/// RLA: rotate A left through C.


/// RRA: rotate A right through C.


/// DAA: decimal-adjust A after BCD add or subtract.


/// CPL: complement A; sets N and H.


/// SCF: set carry; clears N and H.


/// CCF: invert carry; clears N and H.


/// LD (nn), SP: low byte at nn, high byte at nn+1.


/// LDH (n), A.


/// LDH A, (n).


/// LD (C), A.


/// LD A, (C).


/// LD (nn), A.


/// LD A, (nn).


/// ADD SP, e: signed offset; H and C come from the low byte; Z and N clear.


/// LD HL, SP+e: same flag rule as ADD SP, e; SP unchanged.


/// INC r (op 4) and DEC r (op 5) on an 8-bit operand; C is unchanged.


/// LD dst, src for the 0x40-0x7F block (HALT is matched before this arm).


/// Sets Z/N/H/C for ADD, ADC, SUB, SBC and CP from the 9-bit-wide result `temp`.


/// ADD (carry 0) and ADC (carry from flags).


/// SUB/SBC store the result in A; CP only sets flags.


/// AND sets H; XOR and OR clear H.


/// ALU group 0x80-0xBF: op index is opcode bits 3-5, operand is already read.





/// `match $opcode { N => $gb.execute::<N>(..), .. }` for all 256 opcodes.
macro_rules! dispatch_opcodes {
    ($gb:ident, $opcode:expr, $interrupt:expr) => {
        match $opcode {
            0 => $gb.execute::<0>($interrupt),
            1 => $gb.execute::<1>($interrupt),
            2 => $gb.execute::<2>($interrupt),
            3 => $gb.execute::<3>($interrupt),
            4 => $gb.execute::<4>($interrupt),
            5 => $gb.execute::<5>($interrupt),
            6 => $gb.execute::<6>($interrupt),
            7 => $gb.execute::<7>($interrupt),
            8 => $gb.execute::<8>($interrupt),
            9 => $gb.execute::<9>($interrupt),
            10 => $gb.execute::<10>($interrupt),
            11 => $gb.execute::<11>($interrupt),
            12 => $gb.execute::<12>($interrupt),
            13 => $gb.execute::<13>($interrupt),
            14 => $gb.execute::<14>($interrupt),
            15 => $gb.execute::<15>($interrupt),
            16 => $gb.execute::<16>($interrupt),
            17 => $gb.execute::<17>($interrupt),
            18 => $gb.execute::<18>($interrupt),
            19 => $gb.execute::<19>($interrupt),
            20 => $gb.execute::<20>($interrupt),
            21 => $gb.execute::<21>($interrupt),
            22 => $gb.execute::<22>($interrupt),
            23 => $gb.execute::<23>($interrupt),
            24 => $gb.execute::<24>($interrupt),
            25 => $gb.execute::<25>($interrupt),
            26 => $gb.execute::<26>($interrupt),
            27 => $gb.execute::<27>($interrupt),
            28 => $gb.execute::<28>($interrupt),
            29 => $gb.execute::<29>($interrupt),
            30 => $gb.execute::<30>($interrupt),
            31 => $gb.execute::<31>($interrupt),
            32 => $gb.execute::<32>($interrupt),
            33 => $gb.execute::<33>($interrupt),
            34 => $gb.execute::<34>($interrupt),
            35 => $gb.execute::<35>($interrupt),
            36 => $gb.execute::<36>($interrupt),
            37 => $gb.execute::<37>($interrupt),
            38 => $gb.execute::<38>($interrupt),
            39 => $gb.execute::<39>($interrupt),
            40 => $gb.execute::<40>($interrupt),
            41 => $gb.execute::<41>($interrupt),
            42 => $gb.execute::<42>($interrupt),
            43 => $gb.execute::<43>($interrupt),
            44 => $gb.execute::<44>($interrupt),
            45 => $gb.execute::<45>($interrupt),
            46 => $gb.execute::<46>($interrupt),
            47 => $gb.execute::<47>($interrupt),
            48 => $gb.execute::<48>($interrupt),
            49 => $gb.execute::<49>($interrupt),
            50 => $gb.execute::<50>($interrupt),
            51 => $gb.execute::<51>($interrupt),
            52 => $gb.execute::<52>($interrupt),
            53 => $gb.execute::<53>($interrupt),
            54 => $gb.execute::<54>($interrupt),
            55 => $gb.execute::<55>($interrupt),
            56 => $gb.execute::<56>($interrupt),
            57 => $gb.execute::<57>($interrupt),
            58 => $gb.execute::<58>($interrupt),
            59 => $gb.execute::<59>($interrupt),
            60 => $gb.execute::<60>($interrupt),
            61 => $gb.execute::<61>($interrupt),
            62 => $gb.execute::<62>($interrupt),
            63 => $gb.execute::<63>($interrupt),
            64 => $gb.execute::<64>($interrupt),
            65 => $gb.execute::<65>($interrupt),
            66 => $gb.execute::<66>($interrupt),
            67 => $gb.execute::<67>($interrupt),
            68 => $gb.execute::<68>($interrupt),
            69 => $gb.execute::<69>($interrupt),
            70 => $gb.execute::<70>($interrupt),
            71 => $gb.execute::<71>($interrupt),
            72 => $gb.execute::<72>($interrupt),
            73 => $gb.execute::<73>($interrupt),
            74 => $gb.execute::<74>($interrupt),
            75 => $gb.execute::<75>($interrupt),
            76 => $gb.execute::<76>($interrupt),
            77 => $gb.execute::<77>($interrupt),
            78 => $gb.execute::<78>($interrupt),
            79 => $gb.execute::<79>($interrupt),
            80 => $gb.execute::<80>($interrupt),
            81 => $gb.execute::<81>($interrupt),
            82 => $gb.execute::<82>($interrupt),
            83 => $gb.execute::<83>($interrupt),
            84 => $gb.execute::<84>($interrupt),
            85 => $gb.execute::<85>($interrupt),
            86 => $gb.execute::<86>($interrupt),
            87 => $gb.execute::<87>($interrupt),
            88 => $gb.execute::<88>($interrupt),
            89 => $gb.execute::<89>($interrupt),
            90 => $gb.execute::<90>($interrupt),
            91 => $gb.execute::<91>($interrupt),
            92 => $gb.execute::<92>($interrupt),
            93 => $gb.execute::<93>($interrupt),
            94 => $gb.execute::<94>($interrupt),
            95 => $gb.execute::<95>($interrupt),
            96 => $gb.execute::<96>($interrupt),
            97 => $gb.execute::<97>($interrupt),
            98 => $gb.execute::<98>($interrupt),
            99 => $gb.execute::<99>($interrupt),
            100 => $gb.execute::<100>($interrupt),
            101 => $gb.execute::<101>($interrupt),
            102 => $gb.execute::<102>($interrupt),
            103 => $gb.execute::<103>($interrupt),
            104 => $gb.execute::<104>($interrupt),
            105 => $gb.execute::<105>($interrupt),
            106 => $gb.execute::<106>($interrupt),
            107 => $gb.execute::<107>($interrupt),
            108 => $gb.execute::<108>($interrupt),
            109 => $gb.execute::<109>($interrupt),
            110 => $gb.execute::<110>($interrupt),
            111 => $gb.execute::<111>($interrupt),
            112 => $gb.execute::<112>($interrupt),
            113 => $gb.execute::<113>($interrupt),
            114 => $gb.execute::<114>($interrupt),
            115 => $gb.execute::<115>($interrupt),
            116 => $gb.execute::<116>($interrupt),
            117 => $gb.execute::<117>($interrupt),
            118 => $gb.execute::<118>($interrupt),
            119 => $gb.execute::<119>($interrupt),
            120 => $gb.execute::<120>($interrupt),
            121 => $gb.execute::<121>($interrupt),
            122 => $gb.execute::<122>($interrupt),
            123 => $gb.execute::<123>($interrupt),
            124 => $gb.execute::<124>($interrupt),
            125 => $gb.execute::<125>($interrupt),
            126 => $gb.execute::<126>($interrupt),
            127 => $gb.execute::<127>($interrupt),
            128 => $gb.execute::<128>($interrupt),
            129 => $gb.execute::<129>($interrupt),
            130 => $gb.execute::<130>($interrupt),
            131 => $gb.execute::<131>($interrupt),
            132 => $gb.execute::<132>($interrupt),
            133 => $gb.execute::<133>($interrupt),
            134 => $gb.execute::<134>($interrupt),
            135 => $gb.execute::<135>($interrupt),
            136 => $gb.execute::<136>($interrupt),
            137 => $gb.execute::<137>($interrupt),
            138 => $gb.execute::<138>($interrupt),
            139 => $gb.execute::<139>($interrupt),
            140 => $gb.execute::<140>($interrupt),
            141 => $gb.execute::<141>($interrupt),
            142 => $gb.execute::<142>($interrupt),
            143 => $gb.execute::<143>($interrupt),
            144 => $gb.execute::<144>($interrupt),
            145 => $gb.execute::<145>($interrupt),
            146 => $gb.execute::<146>($interrupt),
            147 => $gb.execute::<147>($interrupt),
            148 => $gb.execute::<148>($interrupt),
            149 => $gb.execute::<149>($interrupt),
            150 => $gb.execute::<150>($interrupt),
            151 => $gb.execute::<151>($interrupt),
            152 => $gb.execute::<152>($interrupt),
            153 => $gb.execute::<153>($interrupt),
            154 => $gb.execute::<154>($interrupt),
            155 => $gb.execute::<155>($interrupt),
            156 => $gb.execute::<156>($interrupt),
            157 => $gb.execute::<157>($interrupt),
            158 => $gb.execute::<158>($interrupt),
            159 => $gb.execute::<159>($interrupt),
            160 => $gb.execute::<160>($interrupt),
            161 => $gb.execute::<161>($interrupt),
            162 => $gb.execute::<162>($interrupt),
            163 => $gb.execute::<163>($interrupt),
            164 => $gb.execute::<164>($interrupt),
            165 => $gb.execute::<165>($interrupt),
            166 => $gb.execute::<166>($interrupt),
            167 => $gb.execute::<167>($interrupt),
            168 => $gb.execute::<168>($interrupt),
            169 => $gb.execute::<169>($interrupt),
            170 => $gb.execute::<170>($interrupt),
            171 => $gb.execute::<171>($interrupt),
            172 => $gb.execute::<172>($interrupt),
            173 => $gb.execute::<173>($interrupt),
            174 => $gb.execute::<174>($interrupt),
            175 => $gb.execute::<175>($interrupt),
            176 => $gb.execute::<176>($interrupt),
            177 => $gb.execute::<177>($interrupt),
            178 => $gb.execute::<178>($interrupt),
            179 => $gb.execute::<179>($interrupt),
            180 => $gb.execute::<180>($interrupt),
            181 => $gb.execute::<181>($interrupt),
            182 => $gb.execute::<182>($interrupt),
            183 => $gb.execute::<183>($interrupt),
            184 => $gb.execute::<184>($interrupt),
            185 => $gb.execute::<185>($interrupt),
            186 => $gb.execute::<186>($interrupt),
            187 => $gb.execute::<187>($interrupt),
            188 => $gb.execute::<188>($interrupt),
            189 => $gb.execute::<189>($interrupt),
            190 => $gb.execute::<190>($interrupt),
            191 => $gb.execute::<191>($interrupt),
            192 => $gb.execute::<192>($interrupt),
            193 => $gb.execute::<193>($interrupt),
            194 => $gb.execute::<194>($interrupt),
            195 => $gb.execute::<195>($interrupt),
            196 => $gb.execute::<196>($interrupt),
            197 => $gb.execute::<197>($interrupt),
            198 => $gb.execute::<198>($interrupt),
            199 => $gb.execute::<199>($interrupt),
            200 => $gb.execute::<200>($interrupt),
            201 => $gb.execute::<201>($interrupt),
            202 => $gb.execute::<202>($interrupt),
            203 => $gb.execute::<203>($interrupt),
            204 => $gb.execute::<204>($interrupt),
            205 => $gb.execute::<205>($interrupt),
            206 => $gb.execute::<206>($interrupt),
            207 => $gb.execute::<207>($interrupt),
            208 => $gb.execute::<208>($interrupt),
            209 => $gb.execute::<209>($interrupt),
            210 => $gb.execute::<210>($interrupt),
            211 => $gb.execute::<211>($interrupt),
            212 => $gb.execute::<212>($interrupt),
            213 => $gb.execute::<213>($interrupt),
            214 => $gb.execute::<214>($interrupt),
            215 => $gb.execute::<215>($interrupt),
            216 => $gb.execute::<216>($interrupt),
            217 => $gb.execute::<217>($interrupt),
            218 => $gb.execute::<218>($interrupt),
            219 => $gb.execute::<219>($interrupt),
            220 => $gb.execute::<220>($interrupt),
            221 => $gb.execute::<221>($interrupt),
            222 => $gb.execute::<222>($interrupt),
            223 => $gb.execute::<223>($interrupt),
            224 => $gb.execute::<224>($interrupt),
            225 => $gb.execute::<225>($interrupt),
            226 => $gb.execute::<226>($interrupt),
            227 => $gb.execute::<227>($interrupt),
            228 => $gb.execute::<228>($interrupt),
            229 => $gb.execute::<229>($interrupt),
            230 => $gb.execute::<230>($interrupt),
            231 => $gb.execute::<231>($interrupt),
            232 => $gb.execute::<232>($interrupt),
            233 => $gb.execute::<233>($interrupt),
            234 => $gb.execute::<234>($interrupt),
            235 => $gb.execute::<235>($interrupt),
            236 => $gb.execute::<236>($interrupt),
            237 => $gb.execute::<237>($interrupt),
            238 => $gb.execute::<238>($interrupt),
            239 => $gb.execute::<239>($interrupt),
            240 => $gb.execute::<240>($interrupt),
            241 => $gb.execute::<241>($interrupt),
            242 => $gb.execute::<242>($interrupt),
            243 => $gb.execute::<243>($interrupt),
            244 => $gb.execute::<244>($interrupt),
            245 => $gb.execute::<245>($interrupt),
            246 => $gb.execute::<246>($interrupt),
            247 => $gb.execute::<247>($interrupt),
            248 => $gb.execute::<248>($interrupt),
            249 => $gb.execute::<249>($interrupt),
            250 => $gb.execute::<250>($interrupt),
            251 => $gb.execute::<251>($interrupt),
            252 => $gb.execute::<252>($interrupt),
            253 => $gb.execute::<253>($interrupt),
            254 => $gb.execute::<254>($interrupt),
            255 => $gb.execute::<255>($interrupt),
        }
    };
}

impl<H: Host> Gb<H> {
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn execute_cb(&mut self) -> u8 {
        let cbop = self.fetch_pc();
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        let r = cbop & 0x7;
        let b = (cbop >> 3) & 0x7;
        let val = self.r8_read(r);
        match cbop >> 6 {
            0 => {
                let result = self.rot_shift(b, val);
                self.r8_write(r, result);
            }
            1 => self.cb_bit(b, val),
            2 => self.r8_write(r, val & !(1u8 << b)),
            _ => self.r8_write(r, val | (1u8 << b)),
        }
        CYCLES[256 + usize::from(cbop)][0]
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn rot_shift(&mut self, op: u8, val: u8) -> u8 {
        let carry_in = self.cpu_reg.flag(FLAG_C);
        let (result, carry) = match op {
            0 => (val.rotate_left(1), val >> 7),
            1 => (val.rotate_right(1), val & 1),
            2 => ((val << 1) | carry_in, val >> 7),
            3 => ((val >> 1) | (carry_in << 7), val & 1),
            4 => (val << 1, val >> 7),
            5 => ((val >> 1) | (val & 0x80), val & 1),
            6 => (val.rotate_left(4), 0),
            _ => (val >> 1, val & 1),
        };
        self.cpu_reg.f = 0;
        self.cpu_reg.set_flag(FLAG_C, carry);
        self.cpu_reg.set_flag(FLAG_Z, (result == 0) as u8);
        result
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn cb_bit(&mut self, b: u8, val: u8) {
        self.cpu_reg.set_flag(FLAG_Z, ((val >> b) & 1 == 0) as u8);
        self.cpu_reg.set_flag(FLAG_N, 0);
        self.cpu_reg.set_flag(FLAG_H, 1);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn service_interrupt(&mut self) -> u32 {
        self.flags.gb_halt = false;
        if !self.flags.gb_ime
            || self.interrupt_flag() & self.interrupt_enable() & Interrupt::ALL_MASK == 0
        {
            return 0;
        }
        self.flags.gb_ime = false;
        self.cpu_reg.sp = self.cpu_reg.sp.wrapping_sub(1);
        self.write(u32::from(self.cpu_reg.sp), self.cpu_reg.pc_p());
        // The interrupt is chosen after the upper PC byte is pushed, so a push
        // that overwrites IE can retarget or cancel the dispatch; a cancelled
        // dispatch jumps to 0x0000 and leaves IF alone. Source: Mooneye
        // acceptance/interrupts/ie_push (verified on DMG, MGB, SGB, SGB2, CGB,
        // AGB, AGS).
        let pending = self.interrupt_flag() & self.interrupt_enable() & Interrupt::ALL_MASK;
        self.cpu_reg.sp = self.cpu_reg.sp.wrapping_sub(1);
        self.write(u32::from(self.cpu_reg.sp), self.cpu_reg.pc_c());
        if pending == 0 {
            self.cpu_reg.pc = 0x0000;
        } else {
            let bit = pending.trailing_zeros();
            self.cpu_reg.pc = 0x40 + 8 * bit as u16;
            self.set_interrupt_flag(self.interrupt_flag() & !(1 << bit));
        }
        20
    }
    #[inline(always)]
    fn r8_read(&mut self, index: u8) -> u8 {
        match index & 7 {
            0 => self.cpu_reg.b(),
            1 => self.cpu_reg.c(),
            2 => self.cpu_reg.d(),
            3 => self.cpu_reg.e(),
            4 => self.cpu_reg.h(),
            5 => self.cpu_reg.l(),
            6 => self.read(self.cpu_reg.hl),
            _ => self.cpu_reg.a,
        }
    }
    #[inline(always)]
    fn r8_write(&mut self, index: u8, value: u8) {
        match index & 7 {
            0 => self.cpu_reg.set_b(value),
            1 => self.cpu_reg.set_c(value),
            2 => self.cpu_reg.set_d(value),
            3 => self.cpu_reg.set_e(value),
            4 => self.cpu_reg.set_h(value),
            5 => self.cpu_reg.set_l(value),
            6 => self.write(u32::from(self.cpu_reg.hl), value),
            _ => self.cpu_reg.a = value,
        }
    }
    #[inline(always)]
    fn cond_met(&mut self, opcode: u8) -> bool {
        match (opcode >> 3) & 3 {
            0 => self.cpu_reg.flag(FLAG_Z) == 0,
            1 => self.cpu_reg.flag(FLAG_Z) != 0,
            2 => self.cpu_reg.flag(FLAG_C) == 0,
            _ => self.cpu_reg.flag(FLAG_C) != 0,
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn read_imm16(&mut self) -> (u8, u8) {
        let lo = self.fetch_pc();
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        let hi = self.fetch_pc();
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        (lo, hi)
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn set_pc(&mut self, lo: u8, hi: u8) {
        self.cpu_reg.set_pc_c(lo);
        self.cpu_reg.set_pc_p(hi);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn push16(&mut self, hi: u8, lo: u8) {
        self.cpu_reg.sp = self.cpu_reg.sp.wrapping_sub(1);
        self.write(u32::from(self.cpu_reg.sp), hi);
        self.cpu_reg.sp = self.cpu_reg.sp.wrapping_sub(1);
        self.write(u32::from(self.cpu_reg.sp), lo);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn pop16(&mut self) -> (u8, u8) {
        let lo = self.read(self.cpu_reg.sp);
        self.cpu_reg.sp = self.cpu_reg.sp.wrapping_add(1);
        let hi = self.read(self.cpu_reg.sp);
        self.cpu_reg.sp = self.cpu_reg.sp.wrapping_add(1);
        (lo, hi)
    }
    #[inline(always)]
    fn r16_pair(&mut self, index: u8) -> (u8, u8) {
        match index & 3 {
            0 => (self.cpu_reg.b(), self.cpu_reg.c()),
            1 => (self.cpu_reg.d(), self.cpu_reg.e()),
            2 => (self.cpu_reg.h(), self.cpu_reg.l()),
            _ => {
                let f = (self.cpu_reg.flag(FLAG_Z) << 7)
                    | (self.cpu_reg.flag(FLAG_N) << 6)
                    | (self.cpu_reg.flag(FLAG_H) << 5)
                    | (self.cpu_reg.flag(FLAG_C) << 4);
                (self.cpu_reg.a, f)
            }
        }
    }
    #[inline(always)]
    fn set_r16_pair(&mut self, index: u8, hi: u8, lo: u8) {
        match index & 3 {
            0 => {
                self.cpu_reg.set_b(hi);
                self.cpu_reg.set_c(lo);
            }
            1 => {
                self.cpu_reg.set_d(hi);
                self.cpu_reg.set_e(lo);
            }
            2 => {
                self.cpu_reg.set_h(hi);
                self.cpu_reg.set_l(lo);
            }
            _ => {
                self.cpu_reg.set_flag(FLAG_Z, (lo >> 7) & 1);
                self.cpu_reg.set_flag(FLAG_N, (lo >> 6) & 1);
                self.cpu_reg.set_flag(FLAG_H, (lo >> 5) & 1);
                self.cpu_reg.set_flag(FLAG_C, (lo >> 4) & 1);
                self.cpu_reg.a = hi;
            }
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn jr(&mut self) {
        let offset = self.fetch_pc() as i8;
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        self.cpu_reg.pc = (i32::from(self.cpu_reg.pc) + i32::from(offset)) as u16;
    }
    #[inline(always)]
    fn jr_cc(&mut self, opcode: u8) -> bool {
        let offset = self.fetch_pc() as i8;
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        if self.cond_met(opcode) {
            self.cpu_reg.pc = (i32::from(self.cpu_reg.pc) + i32::from(offset)) as u16;
            true
        } else {
            false
        }
    }
    #[inline(always)]
    fn jp_cc(&mut self, opcode: u8) -> bool {
        let (lo, hi) = self.read_imm16();
        if self.cond_met(opcode) {
            self.set_pc(lo, hi);
            true
        } else {
            false
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn call_nn(&mut self) {
        let (lo, hi) = self.read_imm16();
        self.push16(self.cpu_reg.pc_p(), self.cpu_reg.pc_c());
        self.set_pc(lo, hi);
    }
    #[inline(always)]
    fn call_cc(&mut self, opcode: u8) -> bool {
        let (lo, hi) = self.read_imm16();
        if self.cond_met(opcode) {
            self.push16(self.cpu_reg.pc_p(), self.cpu_reg.pc_c());
            self.set_pc(lo, hi);
            true
        } else {
            false
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ret(&mut self) {
        let (lo, hi) = self.pop16();
        self.set_pc(lo, hi);
    }
    #[inline(always)]
    fn ret_cc(&mut self, opcode: u8) -> bool {
        if self.cond_met(opcode) {
            self.ret();
            true
        } else {
            false
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn rst(&mut self, target: u8) {
        self.push16(self.cpu_reg.pc_p(), self.cpu_reg.pc_c());
        self.cpu_reg.pc = u16::from(target);
    }
    #[inline(always)]
    fn r16_value(&mut self, index: u8) -> u16 {
        match index & 3 {
            0 => self.cpu_reg.bc,
            1 => self.cpu_reg.de,
            2 => self.cpu_reg.hl,
            _ => self.cpu_reg.sp,
        }
    }
    #[inline(always)]
    fn ld_rr_nn(&mut self, index: u8) {
        let (lo, hi) = self.read_imm16();
        if index & 3 == 3 {
            self.cpu_reg.set_p(lo);
            self.cpu_reg.set_s(hi);
        } else {
            self.set_r16_pair(index, hi, lo);
        }
    }
    #[inline(always)]
    fn inc_rr(&mut self, index: u8) {
        match index & 3 {
            0 => self.cpu_reg.bc = self.cpu_reg.bc.wrapping_add(1),
            1 => self.cpu_reg.de = self.cpu_reg.de.wrapping_add(1),
            2 => self.cpu_reg.hl = self.cpu_reg.hl.wrapping_add(1),
            _ => self.cpu_reg.sp = self.cpu_reg.sp.wrapping_add(1),
        }
    }
    #[inline(always)]
    fn dec_rr(&mut self, index: u8) {
        match index & 3 {
            0 => self.cpu_reg.bc = self.cpu_reg.bc.wrapping_sub(1),
            1 => self.cpu_reg.de = self.cpu_reg.de.wrapping_sub(1),
            2 => self.cpu_reg.hl = self.cpu_reg.hl.wrapping_sub(1),
            _ => self.cpu_reg.sp = self.cpu_reg.sp.wrapping_sub(1),
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn add_hl(&mut self, value: u16) {
        let hl = self.cpu_reg.hl;
        let temp = u32::from(hl) + u32::from(value);
        self.cpu_reg.set_flag(FLAG_N, 0);
        self.cpu_reg.set_flag(FLAG_H, ((u32::from(hl) ^ u32::from(value) ^ temp) & 0x1000 != 0) as u8);
        self.cpu_reg.set_flag(FLAG_C, (temp & 0xffff0000 != 0) as u8);
        self.cpu_reg.hl = (temp & 0xffff) as u16;
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn add_hl_hl(&mut self) {
        self.cpu_reg.set_flag(FLAG_C, (i32::from(self.cpu_reg.hl) & 0x8000 > 0) as u8);
        self.cpu_reg.hl = (i32::from(self.cpu_reg.hl) << 1) as u16;
        self.cpu_reg.set_flag(FLAG_N, 0);
        self.cpu_reg.set_flag(FLAG_H, (i32::from(self.cpu_reg.hl) & 0x1000 > 0) as u8);
    }
    #[inline(always)]
    fn ld_rr_ind_a(&mut self, opcode: u8) {
        let address = if opcode >> 4 & 3 == 0 { self.cpu_reg.bc } else if opcode >> 4 & 3 == 1 { self.cpu_reg.de } else { self.cpu_reg.hl };
        self.write(u32::from(address), self.cpu_reg.a);
        match opcode {
            0x22 => self.cpu_reg.hl = self.cpu_reg.hl.wrapping_add(1),
            0x32 => self.cpu_reg.hl = self.cpu_reg.hl.wrapping_sub(1),
            _ => {}
        }
    }
    #[inline(always)]
    fn ld_a_rr_ind(&mut self, opcode: u8) {
        let address = if opcode >> 4 & 3 == 0 { self.cpu_reg.bc } else if opcode >> 4 & 3 == 1 { self.cpu_reg.de } else { self.cpu_reg.hl };
        self.cpu_reg.a = self.read(address);
        match opcode {
            0x2A => self.cpu_reg.hl = self.cpu_reg.hl.wrapping_add(1),
            0x3A => self.cpu_reg.hl = self.cpu_reg.hl.wrapping_sub(1),
            _ => {}
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn rlca(&mut self) {
        self.cpu_reg.a = (i32::from(self.cpu_reg.a) << 1 | i32::from(self.cpu_reg.a) >> 7) as u8;
        self.cpu_reg.f = 0;
        self.cpu_reg.set_flag(FLAG_C, self.cpu_reg.a & 0x1);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn rrca(&mut self) {
        self.cpu_reg.f = 0;
        self.cpu_reg.set_flag(FLAG_C, self.cpu_reg.a & 0x1);
        self.cpu_reg.a = (i32::from(self.cpu_reg.a) >> 1 | i32::from(self.cpu_reg.a) << 7) as u8;
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn rla(&mut self) {
        let old = self.cpu_reg.a;
        self.cpu_reg.a = (i32::from(self.cpu_reg.a) << 1 | self.cpu_reg.flag(FLAG_C) as i32) as u8;
        self.cpu_reg.f = 0;
        self.cpu_reg.set_flag(FLAG_C, (i32::from(old) >> 7 & 0x1) as u8);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn rra(&mut self) {
        let old = self.cpu_reg.a;
        self.cpu_reg.a = (i32::from(self.cpu_reg.a) >> 1 | (self.cpu_reg.flag(FLAG_C) as i32) << 7) as u8;
        self.cpu_reg.f = 0;
        self.cpu_reg.set_flag(FLAG_C, old & 0x1);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn daa(&mut self) {
        let mut a: i16 = i16::from(self.cpu_reg.a);
        if self.cpu_reg.flag(FLAG_N) != 0 {
            if self.cpu_reg.flag(FLAG_H) != 0 {
                a = (i32::from(a) - 0x6 & 0xff) as i16;
            }
            if self.cpu_reg.flag(FLAG_C) != 0 {
                a = (i32::from(a) - 0x60) as i16;
            }
        } else {
            if self.cpu_reg.flag(FLAG_H) != 0 || i32::from(a) & 0xf > 9 {
                a = (i32::from(a) + 0x6) as i16;
            }
            if self.cpu_reg.flag(FLAG_C) != 0 || i32::from(a) > 0x9f {
                a = (i32::from(a) + 0x60) as i16;
            }
        }
        if i32::from(a) & 0x100 == 0x100 {
            self.cpu_reg.set_flag(FLAG_C, 1);
        }
        self.cpu_reg.a = a as u8;
        self.cpu_reg.set_flag(FLAG_Z, (self.cpu_reg.a == 0) as u8);
        self.cpu_reg.set_flag(FLAG_H, 0);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn cpl(&mut self) {
        self.cpu_reg.a = !i32::from(self.cpu_reg.a) as u8;
        self.cpu_reg.set_flag(FLAG_N, 1);
        self.cpu_reg.set_flag(FLAG_H, 1);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn scf(&mut self) {
        self.cpu_reg.set_flag(FLAG_N, 0);
        self.cpu_reg.set_flag(FLAG_H, 0);
        self.cpu_reg.set_flag(FLAG_C, 1);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ccf(&mut self) {
        self.cpu_reg.set_flag(FLAG_N, 0);
        self.cpu_reg.set_flag(FLAG_H, 0);
        self.cpu_reg.set_flag(FLAG_C, !(self.cpu_reg.flag(FLAG_C) as i32) as u8);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ld_nn_sp(&mut self) {
        let (lo, hi) = self.read_imm16();
        let address = i32::from(lo) | i32::from(hi) << 8;
        let address = address as u16;
        self.write(u32::from(address), self.cpu_reg.p());
        self.write(address.wrapping_add(1) as u32, self.cpu_reg.s());
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ldh_n_a(&mut self) {
        let addr = 0xff00 | self.fetch_pc() as u16;
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        self.write(u32::from(addr), self.cpu_reg.a);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ldh_a_n(&mut self) {
        let v = self.fetch_pc();
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        self.cpu_reg.a = self.read((0xff00 | i32::from(v)) as u16);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ld_c_a(&mut self) {
        self.write((0xff00 | i32::from(self.cpu_reg.c())) as u32, self.cpu_reg.a);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ld_a_c(&mut self) {
        self.cpu_reg.a = self.read((0xff00 | i32::from(self.cpu_reg.c())) as u16);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ld_nn_a(&mut self) {
        let (lo, hi) = self.read_imm16();
        self.write((i32::from(lo) | i32::from(hi) << 8) as u32, self.cpu_reg.a);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ld_a_nn(&mut self) {
        let (lo, hi) = self.read_imm16();
        self.cpu_reg.a = self.read((i32::from(lo) | i32::from(hi) << 8) as u16);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn add_sp_e(&mut self) {
        let offset = self.fetch_pc() as i8;
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        self.cpu_reg.f = 0;
        self.cpu_reg.set_flag(FLAG_H, ((i32::from(self.cpu_reg.sp) & 0xf) + (i32::from(offset) & 0xf) > 0xf) as u8);
        self.cpu_reg.set_flag(FLAG_C, ((i32::from(self.cpu_reg.sp) & 0xff) + (i32::from(offset) & 0xff) > 0xff) as u8);
        self.cpu_reg.sp = (i32::from(self.cpu_reg.sp) + i32::from(offset)) as u16;
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn ld_hl_sp_e(&mut self) {
        let offset = self.fetch_pc() as i8;
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        self.cpu_reg.hl = (i32::from(self.cpu_reg.sp) + i32::from(offset)) as u16;
        self.cpu_reg.f = 0;
        self.cpu_reg.set_flag(FLAG_H, ((i32::from(self.cpu_reg.sp) & 0xf) + (i32::from(offset) & 0xf) > 0xf) as u8);
        self.cpu_reg.set_flag(FLAG_C, ((i32::from(self.cpu_reg.sp) & 0xff) + (i32::from(offset) & 0xff) > 0xff) as u8);
    }
    #[inline(always)]
    fn inc_dec_r8(&mut self, index: u8, decrement: bool) {
        let old = self.r8_read(index);
        let value = if decrement { old.wrapping_sub(1) } else { old.wrapping_add(1) };
        self.cpu_reg.set_flag(FLAG_H, ((value & 0xf) == if decrement { 0xf } else { 0 }) as u8);
        self.cpu_reg.set_flag(FLAG_N, u8::from(decrement));
        self.cpu_reg.set_flag(FLAG_Z, (value == 0) as u8);
        self.r8_write(index, value);
    }
    #[inline(always)]
    fn ld_r8(&mut self, dst: u8, src: u8) {
        let value = self.r8_read(src);
        self.r8_write(dst, value);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn set_arith_flags(&mut self, a: u8, value: u8, temp: u16, subtract: u8) {
        self.cpu_reg.set_flag(FLAG_C, (i32::from(temp) & 0xff00 != 0) as u8);
        self.cpu_reg.set_flag(FLAG_H, ((i32::from(a) ^ i32::from(value) ^ i32::from(temp)) & 0x10 > 0) as u8);
        self.cpu_reg.set_flag(FLAG_N, subtract);
        self.cpu_reg.set_flag(FLAG_Z, (i32::from(temp) & 0xff == 0) as u8);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn alu_add(&mut self, value: u8, carry: u8) {
        let a = self.cpu_reg.a;
        let temp = (i32::from(a) + i32::from(value) + i32::from(carry)) as u16;
        self.set_arith_flags(a, value, temp, 0);
        self.cpu_reg.a = (temp & 0xff) as u8;
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn alu_sub(&mut self, value: u8, carry: u8, store: bool) {
        let a = self.cpu_reg.a;
        let temp = (i32::from(a) - (i32::from(value) + i32::from(carry))) as u16;
        self.set_arith_flags(a, value, temp, 1);
        if store {
            self.cpu_reg.a = (temp & 0xff) as u8;
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn alu_logic(&mut self, result: u8, half: u8) {
        self.cpu_reg.a = result;
        self.cpu_reg.f = 0;
        self.cpu_reg.set_flag(FLAG_Z, (result == 0) as u8);
        self.cpu_reg.set_flag(FLAG_H, half);
    }
    #[inline(always)]
    fn alu_op(&mut self, op: u8, value: u8) {
        let carry = self.cpu_reg.flag(FLAG_C);
        match op {
            0 => self.alu_add(value, 0),
            1 => self.alu_add(value, carry),
            2 => self.alu_sub(value, 0, true),
            3 => self.alu_sub(value, carry, true),
            4 => self.alu_logic(self.cpu_reg.a & value, 1),
            5 => self.alu_logic(self.cpu_reg.a ^ value, 0),
            6 => self.alu_logic(self.cpu_reg.a | value, 0),
            _ => self.alu_sub(value, 0, false),
        }
    }
    /// Executes opcode `OP` (already fetched); returns the instruction's
    /// cycles. `step_cpu` dispatches to one copy per opcode, so the operand
    /// fields of `OP` fold at compile time.
    #[inline(always)]
    fn execute<const OP: u8>(&mut self, interrupt_cycles: u32) -> u32 {
        let opcode = OP;
        let mut inst_cycles = CYCLES[usize::from(OP)][0] as u32 + interrupt_cycles;
        match i32::from(opcode) {
            1 | 17 | 33 | 49 => self.ld_rr_nn((opcode >> 4) & 3),
            2 | 18 | 34 | 50 => self.ld_rr_ind_a(opcode),
            3 | 19 | 35 | 51 => self.inc_rr((opcode >> 4) & 3),
            4 | 5 | 12 | 13 | 20 | 21 | 28 | 29 | 36 | 37 | 44 | 45 | 52 | 53 | 60 | 61 => {
                let op = opcode & 7;
                let index = (opcode >> 3) & 7;
                self.inc_dec_r8(index, op == 5);
            }
            6 | 14 | 22 | 30 | 38 | 46 | 54 | 62 => {
                let value = self.fetch_pc();
                self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
                self.r8_write((opcode >> 3) & 7, value);
            }
            7 => self.rlca(),
            8 => self.ld_nn_sp(),
            9 | 25 | 57 => {
                let value = self.r16_value((opcode >> 4) & 3);
                self.add_hl(value)
            }
            10 | 26 | 42 | 58 => self.ld_a_rr_ind(opcode),
            11 | 27 | 43 | 59 => self.dec_rr((opcode >> 4) & 3),
            15 => self.rrca(),
            16 => {
                // The CPU requests STOP; the device boundary resolves joypad,
                // KEY1 and interrupt-dependent padding/clock behavior.
                self.counter.stop_requested = true;
            }
            23 => self.rla(),
            24 => self.jr(),
            31 => self.rra(),
            32 | 40 | 48 | 56 => if self.jr_cc(opcode) {
                inst_cycles = CYCLES[usize::from(opcode)][1] as u32 + interrupt_cycles;
            }
            39 => self.daa(),
            41 => self.add_hl_hl(),
            47 => self.cpl(),
            55 => self.scf(),
            63 => self.ccf(),
            118 => {
                self.flags.gb_halt = true;
                self.counter.quiet_cycles = 0;
                inst_cycles = self.halt_cycles_until_event();
            }
            64..=127 => self.ld_r8((opcode >> 3) & 7, opcode & 7),
            0 => {}
            128..=191 => {
                let value = self.r8_read(opcode & 7);
                self.alu_op((opcode >> 3) & 7, value);
            }
            192 | 200 | 208 | 216 => if self.ret_cc(opcode) {
                inst_cycles = CYCLES[usize::from(opcode)][1] as u32 + interrupt_cycles;
            }
            193 | 209 | 225 | 241 => {
                let (lo, hi) = self.pop16();
                self.set_r16_pair((opcode >> 4) & 3, hi, lo);
            }
            194 | 202 | 210 | 218 => if self.jp_cc(opcode) {
                inst_cycles = CYCLES[usize::from(opcode)][1] as u32 + interrupt_cycles;
            }
            195 => {
                let (lo, hi) = self.read_imm16();
                self.set_pc(lo, hi);
            }
            196 | 204 | 212 | 220 => if self.call_cc(opcode) {
                inst_cycles = CYCLES[usize::from(opcode)][1] as u32 + interrupt_cycles;
            }
            197 | 213 | 229 | 245 => {
                let (hi, lo) = self.r16_pair((opcode >> 4) & 3);
                self.push16(hi, lo);
            }
            198 | 206 | 214 | 222 | 230 | 238 | 246 | 254 => {
                let value = self.fetch_pc();
                self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
                self.alu_op((opcode >> 3) & 7, value);
            }
            199 | 207 | 215 | 223 | 231 | 239 | 247 | 255 => self.rst(opcode & 0x38),
            201 => self.ret(),
            203 => {
                inst_cycles = self.execute_cb() as u32;
            }
            205 => self.call_nn(),
            217 => {
                self.ret();
                self.flags.gb_ime = true;
                self.counter.ime_enable_delay = 0;
            }
            224 => self.ldh_n_a(),
            226 => self.ld_c_a(),
            232 => self.add_sp_e(),
            233 => self.cpu_reg.pc = self.cpu_reg.hl,
            234 => self.ld_nn_a(),
            240 => self.ldh_a_n(),
            242 => self.ld_a_c(),
            243 => {
                self.flags.gb_ime = false;
                self.counter.ime_enable_delay = 0;
            }
            248 => self.ld_hl_sp_e(),
            249 => self.cpu_reg.sp = self.cpu_reg.hl,
            250 => self.ld_a_nn(),
            251 => {
            // EI enables IME after the next instruction. A further EI does not
            // restart that delay. Source: Mooneye acceptance/ei_sequence
            // (verified on DMG0, DMG, MGB, SGB, SGB2, CGB, AGB, AGS).
            if self.counter.ime_enable_delay == 0 {
                self.counter.ime_enable_delay = 2;
            }
        }
            _ => {
                // Undefined opcodes hang the CPU; the LCD and other devices
                // keep running and interrupts are never serviced. The PC stays
                // on the opcode and each step idles one M-cycle. Source:
                // Gambatte hwtests/undef_ops (DMG-08 and CGB-C results).
                let addr = self.cpu_reg.pc.wrapping_sub(1);
                if !self.flags.cpu_locked {
                    self.host.error(GbError::InvalidOpcode, addr);
                    self.flags.cpu_locked = true;
                }
                self.cpu_reg.pc = addr;
                inst_cycles = 4;
            }
        }
        inst_cycles
    }
    #[inline(always)]
    pub fn step_cpu_x(&mut self) {
        self.step_cpu::<false>();
    }
    #[inline(always)]
    pub(crate) fn step_cpu<const BATCH: bool>(&mut self) {
        self.counter.stop_requested = false;
        self.counter.cpu_bus_timing = 1;
        self.counter.cpu_bus_cycles = 0;
        self.counter.cpu_timer_cycles = 0;
        let interrupt_cycles = if self.flags.cpu_locked {
            0
        } else if self.flags.gb_halt
            || self.flags.gb_ime
                && self.interrupt_flag()
                    & self.interrupt_enable()
                    & Interrupt::ALL_MASK
                    != 0 {
            if self.flags.gb_halt
                && self.interrupt_flag() & self.interrupt_enable() & Interrupt::ALL_MASK == 0
            {
                // Still halted: nothing is pending, so keep waiting.
                let cycles = self.halt_cycles_until_event();
                if BATCH {
                    self.advance_batched(cycles);
                } else {
                    self.advance_peripherals(cycles);
                }
                return;
            }
            self.service_interrupt()
        } else {
            0
        };
        let start = self.cpu_reg.pc;
        let opcode = self.fetch_pc();
        self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        #[cfg_attr(not(test), allow(unused_mut))]
        let mut inst_cycles = dispatch_opcodes!(self, opcode, interrupt_cycles);
        if self.counter.ime_enable_delay != 0 {
            self.counter.ime_enable_delay -= 1;
            if self.counter.ime_enable_delay == 0 {
                self.flags.gb_ime = true;
            }
        }
        #[cfg(test)]
        if opcode == 0x76 && crate::sm83_test_bus::active() {
            // The flat-memory instruction oracle leaves HALT elapsed time undefined.
            // Keep its register/memory/bus effects, but stop at the instruction
            // boundary instead of clocking INT_FAST16_MAX peripheral wait cycles.
            // Mapped-bus tests and production execution retain the normal scheduler.
            inst_cycles = 4;
        }
        if BATCH {
            self.advance_batched(inst_cycles);
            // A taken JR NZ/Z back over a polling loop: see `skip_idle_loop`.
            // The recognised loops jump back 1, 3 or 4 bytes before the JR.
            if (opcode == 0x20 || opcode == 0x28)
                && inst_cycles == 12
                && matches!(start.wrapping_sub(self.cpu_reg.pc), 1 | 3 | 4)
            {
                self.skip_idle_loop();
            }
        } else {
            self.advance_peripherals(inst_cycles);
        }
    }

    /// Runs a polling loop's further iterations at once. Within the quiet
    /// budget no event, interrupt or IO change happens, so a loop that only
    /// reads WRAM, HRAM, STAT or LY and sets the same flags each time ends every
    /// iteration in the same state: k more iterations equal k times its
    /// cycles. k keeps each of its instructions inside the budget, as the
    /// batched path requires, so the result equals stepping them.
    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn skip_idle_loop(&mut self) {
        let pc = self.cpu_reg.pc;
        if self.counter.ime_enable_delay != 0
            || self.flags.gb_ime
                && self.interrupt_flag() & self.interrupt_enable() & Interrupt::ALL_MASK != 0
        {
            return;
        }
        let byte = |gb: &mut Self, offset: u16| gb.peek_code(pc.wrapping_add(offset));
        // WRAM and HRAM change only by writes; STAT and LY only at events,
        // which end the budget.
        let memory = |address: u16| {
            (0xc000..0xe000).contains(&address) || (0xff80..0xffff).contains(&address) || matches!(address, 0xff41 | 0xff44)
        };
        // (loop length in bytes, cycles per iteration, polled address, whether
        // it is compared with A rather than loaded into A) for the recognised
        // loops, each ending in JR NZ/Z back to `pc`.
        let hl = self.cpu_reg.hl;
        let (len, cycles, address, compare): (u16, u32, u16, bool) = match byte(self, 0) {
            // CP (HL); JR cc,-3
            Some(0xbe) if memory(hl) => (3, 8 + 12, hl, true),
            // LDH A,(n); AND A; JR cc,-5  /  LDH A,(n); CP d8; JR cc,-6
            Some(0xf0) => match (byte(self, 1), byte(self, 2)) {
                (Some(n), Some(0xa7)) if memory(0xff00 | u16::from(n)) => {
                    (5, 12 + 4 + 12, 0xff00 | u16::from(n), false)
                }
                (Some(n), Some(0xfe)) if memory(0xff00 | u16::from(n)) => {
                    (6, 12 + 8 + 12, 0xff00 | u16::from(n), false)
                }
                _ => return,
            },
            // LD A,(nn); AND A; JR cc,-6
            Some(0xfa) => match (byte(self, 1), byte(self, 2), byte(self, 3)) {
                (Some(lo), Some(hi), Some(0xa7)) if memory(u16::from_le_bytes([lo, hi])) => {
                    (6, 16 + 4 + 12, u16::from_le_bytes([lo, hi]), false)
                }
                _ => return,
            },
            _ => return,
        };
        let back = (0u8).wrapping_sub(len as u8);
        if !matches!(byte(self, len - 2), Some(0x20 | 0x28)) || byte(self, len - 1) != Some(back) {
            return;
        }
        // An event inside the last iteration may have changed STAT or LY
        // after the loop read it: skip only if reading it again leaves A and
        // F as they are.
        if matches!(address, 0xff41 | 0xff44) {
            let value = if address == 0xff44 {
                self.ly()
            } else {
                self.stat()
            };
            let a = self.cpu_reg.a;
            let same = if compare {
                let flag = |set: bool, mask: u8| if set { mask } else { 0 };
                let flags = FLAG_N
                    | flag(a == value, FLAG_Z)
                    | flag(a & 0xf < value & 0xf, FLAG_H)
                    | flag(a < value, FLAG_C);
                flags == self.cpu_reg.f & 0xf0
            } else {
                a == value
            };
            if !same {
                return;
            }
        }
        let iterations = self.counter.quiet_cycles.saturating_sub(1) / cycles;
        let skipped = iterations * cycles;
        self.counter.quiet_cycles -= skipped;
        self.counter.quiet_pending += skipped;
    }
}
