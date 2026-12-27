/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl Translator<'_> {
    /// T1 = the number T1 / T2 (not 0), as `Fix::div` has it.
    pub(super) fn divide_routine(&mut self) {
        let (small, signs, fix, exact) = (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        let (a, b, whole, rest, sign) = (T1, T2, T3, T4, PC);
        let (more, scaled, top) = (T6, T5, COUNT);
        self.asm.emit(rv::xor(sign, a, b));
        for number in [a, b] {
            let positive = self.asm.label();
            self.asm.branch(Cond::Ge, number, ZERO, positive);
            self.asm.emit(rv::sub(number, ZERO, number));
            self.asm.bind(positive);
        }
        self.asm.emit(rv::divu(whole, a, b));
        self.asm.emit(rv::remu(rest, a, b));
        self.asm.emit(rv::slli(whole, whole, 16));
        self.asm.emit(rv::srli(T0, b, 16));
        self.asm.branch(Cond::Eq, T0, ZERO, small);
        // Estimate from the top of the divisor.
        self.asm.mv(top, b);
        self.asm.mv(scaled, rest);
        for shift in [8, 4, 2, 1] {
            let high = self.asm.label();
            self.asm.emit(rv::srli(T0, top, 32 - shift));
            self.asm.branch(Cond::Ne, T0, ZERO, high);
            self.asm.emit(rv::slli(top, top, shift));
            self.asm.emit(rv::slli(scaled, scaled, shift));
            self.asm.bind(high);
        }
        self.asm.emit(rv::srli(top, top, 16));
        self.asm.emit(rv::divu(more, scaled, top));
        // What is left, in 64 bits (T0 high, `rest` low): if negative, the
        // estimate was too high, by at most two.
        self.asm.emit(rv::srli(T0, rest, 16));
        self.asm.emit(rv::slli(rest, rest, 16));
        self.asm.emit(rv::mulhu(top, more, b));
        self.asm.emit(rv::mul(scaled, more, b));
        self.asm.emit(rv::sub(T0, T0, top));
        self.asm.emit(rv::sltu(top, rest, scaled));
        self.asm.emit(rv::sub(rest, rest, scaled));
        self.asm.emit(rv::sub(T0, T0, top));
        self.asm.bind(fix);
        self.asm.branch(Cond::Ge, T0, ZERO, exact);
        self.asm.emit(rv::addi(more, more, -1));
        self.asm.emit(rv::add(rest, rest, b));
        self.asm.emit(rv::sltu(top, rest, b));
        self.asm.emit(rv::add(T0, T0, top));
        self.asm.jump(fix);
        self.asm.bind(small);
        self.asm.emit(rv::slli(rest, rest, 16));
        self.asm.emit(rv::divu(more, rest, b));
        self.asm.bind(exact);
        self.asm.emit(rv::add(T1, whole, more));
        self.asm.branch(Cond::Ge, sign, ZERO, signs);
        self.asm.emit(rv::sub(T1, ZERO, T1));
        self.asm.bind(signs);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
    }

    /// As `call_routine`, for a call that is probably of `function`; does
    /// the same as that for numbers.
    pub(super) fn quick_routine(&mut self, which: Quick, function: u32, gives_count: i32, characters: u32, call: u32) {
        let (fail, other) = (self.asm.label(), self.asm.label());
        let memory = self.layout.memory;
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.emit(rv::lw(T2, T1, 4));
        self.asm.li(T3, tag::NATIVE);
        self.asm.li(T4, function);
        self.asm.branch(Cond::Ne, T0, T3, other);
        self.asm.branch(Cond::Ne, T2, T4, other);
        // The arguments, in T2, T3 and T4.
        let count = match which {
            Quick::Mid | Quick::Sub | Quick::Pset | Quick::Mset => 3,
            Quick::Flr | Quick::Ceil | Quick::Abs | Quick::Sgn | Quick::Fget | Quick::Peek | Quick::Fillp | Quick::Ord | Quick::Unpack | Quick::Rnd => 1,
            // The second argument of `add` can be anything.
            Quick::FillpOff | Quick::RndOne | Quick::Add | Quick::Rectfill | Quick::RectfillPen => 0,
            _ => 2,
        };
        for (i, to) in (1..=count).zip([T2, T3, T4]) {
            let wanted = if matches!(which, Quick::SetMeta | Quick::Unpack) {
                A3
            } else if i == 1 && matches!(which, Quick::Ord | Quick::OrdAt | Quick::Sub) {
                self.asm.li(T4, tag::STR);
                T4
            } else {
                A2
            };
            self.asm.emit(rv::lw(T0, T1, 8 * i));
            self.asm.emit(rv::lw(to, T1, 8 * i + 4));
            self.asm.branch(Cond::Ne, T0, wanted, fail);
        }
        if matches!(which, Quick::Mget | Quick::Sget | Quick::Pget | Quick::Pset | Quick::Mset | Quick::Rectfill | Quick::RectfillPen) {
            self.asm.emit(rv::lw(T0, A1, PLAIN));
            self.asm.emit(rv::lw(T0, T0, 0));
            self.asm.branch(Cond::Eq, T0, ZERO, fail);
        }
        let least = |this: &mut Self, to: rv::Reg, other: rv::Reg, most: bool| {
            let keep = this.asm.label();
            let (a, b) = if most { (other, to) } else { (to, other) };
            this.asm.branch(Cond::Ge, b, a, keep);
            this.asm.mv(to, other);
            this.asm.bind(keep);
        };
        // T2 = the result, a whole number if `whole`.
        let (mut whole, mut gives) = (false, true);
        match which {
            Quick::Flr => {
                self.asm.emit(rv::srli(T2, T2, 16));
                whole = true;
            }
            Quick::Ceil => {
                self.asm.li(T0, 0xffff);
                self.asm.emit(rv::add(T2, T2, T0));
                self.asm.emit(rv::srli(T2, T2, 16));
                whole = true;
            }
            Quick::Abs => {
                self.asm.emit(rv::srai(T0, T2, 31));
                self.asm.emit(rv::xor(T2, T2, T0));
                self.asm.emit(rv::sub(T2, T2, T0));
            }
            Quick::Sgn => {
                self.asm.emit(rv::srai(T2, T2, 31));
                self.asm.emit(rv::ori(T2, T2, 1));
                whole = true;
            }
            Quick::Min => least(self, T2, T3, false),
            Quick::Max => least(self, T2, T3, true),
            Quick::Mid => {
                // The least of the greater of the first two, and the
                // greatest of the lesser of them and the third.
                self.asm.mv(T6, T2);
                least(self, T6, T3, false);
                least(self, T2, T3, true);
                least(self, T6, T4, true);
                least(self, T2, T6, false);
            }
            Quick::Band => self.asm.emit(rv::and(T2, T2, T3)),
            Quick::Bor => self.asm.emit(rv::or(T2, T2, T3)),
            Quick::Bxor => self.asm.emit(rv::xor(T2, T2, T3)),
            Quick::Mget | Quick::Sget => {
                let (nothing, low) = (self.asm.label(), self.asm.label());
                self.asm.emit(rv::srai(T4, T2, 16));
                self.asm.emit(rv::srai(T3, T3, 16));
                self.asm.li(T2, 0);
                self.asm.li(T0, 128);
                self.asm.branch(Cond::Geu, T4, T0, nothing);
                if which == Quick::Mget {
                    self.asm.li(T0, 64);
                    self.asm.branch(Cond::Geu, T3, T0, nothing);
                    self.asm.emit(rv::slli(T6, T3, 7));
                    self.asm.emit(rv::add(T6, T6, T4));
                    self.asm.li(T0, 32);
                    self.asm.branch(Cond::Geu, T3, T0, low);
                    self.asm.li(T0, 0x2000);
                    self.asm.emit(rv::add(T6, T6, T0));
                    self.asm.bind(low);
                    self.asm.li(T0, memory);
                    self.asm.emit(rv::add(T6, T6, T0));
                    self.asm.emit(rv::lbu(T2, T6, 0));
                } else {
                    self.asm.branch(Cond::Geu, T3, T0, nothing);
                    self.asm.emit(rv::slli(T6, T3, 6));
                    self.asm.emit(rv::srli(T0, T4, 1));
                    self.asm.emit(rv::add(T6, T6, T0));
                    self.asm.li(T0, memory);
                    self.asm.emit(rv::add(T6, T6, T0));
                    self.asm.emit(rv::lbu(T2, T6, 0));
                    self.asm.emit(rv::andi(T4, T4, 1));
                    self.asm.emit(rv::slli(T4, T4, 2));
                    self.asm.emit(rv::srl(T2, T2, T4));
                    self.asm.emit(rv::andi(T2, T2, 15));
                }
                self.asm.bind(nothing);
                whole = true;
            }
            Quick::Fget | Quick::FgetBit => {
                self.asm.emit(rv::srli(T2, T2, 16));
                self.asm.emit(rv::andi(T2, T2, 255));
                self.asm.li(T0, memory + SPRITE_FLAGS as u32);
                self.asm.emit(rv::add(T2, T2, T0));
                self.asm.emit(rv::lbu(T2, T2, 0));
                whole = true;
                if which == Quick::FgetBit {
                    self.asm.emit(rv::srli(T3, T3, 16));
                    self.asm.emit(rv::andi(T3, T3, 7));
                    self.asm.emit(rv::srl(T2, T2, T3));
                    self.asm.emit(rv::andi(T2, T2, 1));
                    self.asm.li(T0, tag::BOOL);
                    self.asm.emit(rv::sw(T0, T1, 0));
                    self.asm.emit(rv::sw(T2, T1, 4));
                    gives = false;
                }
            }
            Quick::Peek | Quick::Poke => {
                self.asm.emit(rv::srli(T2, T2, 16));
                if which == Quick::Poke {
                    self.asm.li(T0, REGISTERS.start as u32);
                    self.asm.emit(rv::sub(T0, T2, T0));
                    self.asm.li(T4, REGISTERS.len() as u32);
                    self.asm.branch(Cond::Ltu, T0, T4, fail);
                }
                self.asm.li(T0, memory);
                self.asm.emit(rv::add(T2, T2, T0));
                if which == Quick::Peek {
                    self.asm.emit(rv::lbu(T2, T2, 0));
                    whole = true;
                } else {
                    self.asm.emit(rv::srli(T3, T3, 16));
                    self.asm.emit(rv::sb(T3, T2, 0));
                    gives = false;
                }
            }
            Quick::Pal => {
                self.asm.emit(rv::srli(T2, T2, 16));
                self.asm.emit(rv::andi(T2, T2, 15));
                self.asm.li(T0, memory + DRAW_PALETTE as u32);
                self.asm.emit(rv::add(T2, T2, T0));
                self.asm.emit(rv::lbu(T0, T2, 0));
                self.asm.emit(rv::srli(T3, T3, 16));
                self.asm.emit(rv::andi(T3, T3, 15));
                self.asm.emit(rv::andi(T0, T0, i32::from(TRANSPARENT)));
                self.asm.emit(rv::or(T0, T0, T3));
                self.asm.emit(rv::sb(T0, T2, 0));
                gives = false;
            }
            Quick::Fillp => {
                self.asm.li(T0, memory + FILL_PATTERN as u32);
                self.asm.emit(rv::srli(T3, T2, 16));
                self.asm.emit(rv::sb(T3, T0, 0));
                self.asm.emit(rv::srli(T3, T2, 24));
                self.asm.emit(rv::sb(T3, T0, 1));
                // As `Machine::set_fill_flags`.
                self.asm.emit(rv::srli(T3, T2, 15));
                self.asm.emit(rv::andi(T3, T3, 1));
                self.asm.emit(rv::srli(T4, T2, 13));
                self.asm.emit(rv::andi(T4, T4, 2));
                self.asm.emit(rv::or(T3, T3, T4));
                self.asm.emit(rv::srli(T4, T2, 11));
                self.asm.emit(rv::andi(T4, T4, 4));
                self.asm.emit(rv::or(T3, T3, T4));
                self.asm.emit(rv::sb(T3, T0, 2));
                gives = false;
            }
            Quick::FillpOff => {
                self.asm.li(T0, memory + FILL_PATTERN as u32);
                for i in 0..3 {
                    self.asm.emit(rv::sb(ZERO, T0, i));
                }
                gives = false;
            }
            Quick::Unpack => {
                self.unpack(fail);
                gives = false;
            }
            Quick::Rnd | Quick::RndOne => {
                // As `Machine::rnd`.
                if which == Quick::RndOne {
                    self.asm.li(T2, Fix::ONE.0 as u32);
                }
                let positive = self.asm.label();
                self.asm.emit(rv::lw(T6, A1, RNG));
                self.asm.emit(rv::lw(T0, T6, 0));
                self.asm.emit(rv::lw(T3, T6, 4));
                self.asm.emit(rv::srli(T4, T0, 16));
                self.asm.emit(rv::slli(T0, T0, 16));
                self.asm.emit(rv::or(T0, T0, T4));
                self.asm.emit(rv::add(T0, T0, T3));
                self.asm.emit(rv::add(T3, T3, T0));
                self.asm.emit(rv::sw(T0, T6, 0));
                self.asm.emit(rv::sw(T3, T6, 4));
                self.asm.branch(Cond::Lt, ZERO, T2, positive);
                self.asm.li(T2, 1);
                self.asm.bind(positive);
                self.asm.emit(rv::remu(T2, T0, T2));
            }
            Quick::Mset => {
                let (low, nothing) = (self.asm.label(), self.asm.label());
                self.asm.emit(rv::srai(T2, T2, 16));
                self.asm.emit(rv::srai(T3, T3, 16));
                self.asm.emit(rv::srai(T4, T4, 16));
                self.asm.li(T0, 128);
                self.asm.branch(Cond::Geu, T2, T0, nothing);
                self.asm.li(T0, 64);
                self.asm.branch(Cond::Geu, T3, T0, nothing);
                self.asm.emit(rv::slli(T6, T3, 7));
                self.asm.emit(rv::add(T6, T6, T2));
                self.asm.li(T0, 32);
                self.asm.branch(Cond::Geu, T3, T0, low);
                self.asm.li(T0, 0x2000);
                self.asm.emit(rv::add(T6, T6, T0));
                self.asm.bind(low);
                self.asm.li(T0, memory);
                self.asm.emit(rv::add(T6, T6, T0));
                self.asm.emit(rv::sb(T4, T6, 0));
                self.asm.bind(nothing);
                gives = false;
            }
            Quick::Add => {
                self.add(fail);
                gives = false;
            }
            Quick::SetMeta => {
                self.table_at(T4, T2);
                self.asm.emit(rv::lw(T0, T4, self.layout.table_watched));
                self.asm.branch(Cond::Ne, T0, ZERO, fail);
                self.asm.li(T0, 1);
                self.asm.emit(rv::sw(T0, T4, self.layout.table_has_meta));
                self.asm.emit(rv::sw(T3, T4, self.layout.table_meta));
                self.asm.emit(rv::sw(A3, T1, 0));
                self.asm.emit(rv::sw(T2, T1, 4));
                gives = false;
            }
            Quick::Pget => {
                let (outside, done) = (self.asm.label(), self.asm.label());
                self.on_screen(T4);
                self.asm.li(T0, 128);
                self.asm.branch(Cond::Geu, T2, T0, outside);
                self.asm.branch(Cond::Geu, T3, T0, outside);
                self.screen_byte(T4);
                self.asm.emit(rv::slli(T2, T2, 2));
                self.asm.emit(rv::srl(T2, T0, T2));
                self.asm.emit(rv::andi(T2, T2, 15));
                self.asm.jump(done);
                self.asm.bind(outside);
                self.asm.li(T2, 0);
                self.asm.bind(done);
                whole = true;
            }
            Quick::Pset => {
                // As `Machine::pset` without a fill pattern.
                let (state, done, right, store) = (T6, self.asm.label(), self.asm.label(), self.asm.label());
                let at = |address: usize| (address - DRAW_PALETTE) as i32;
                self.asm.li(state, memory + DRAW_PALETTE as u32);
                self.asm.emit(rv::lbu(T0, state, at(FILL_PATTERN)));
                self.asm.emit(rv::lbu(SPARE, state, at(FILL_PATTERN + 1)));
                self.asm.emit(rv::or(T0, T0, SPARE));
                self.asm.emit(rv::lbu(SPARE, state, at(FILL_PATTERN + 2)));
                self.asm.emit(rv::or(T0, T0, SPARE));
                self.asm.branch(Cond::Ne, T0, ZERO, fail);
                self.asm.emit(rv::srai(T4, T4, 16));
                self.asm.emit(rv::sb(T4, state, at(PEN)));
                self.on_screen(state);
                for (i, place) in [T2, T3].into_iter().enumerate() {
                    self.asm.emit(rv::lbu(T0, state, at(CLIP + i)));
                    self.asm.branch(Cond::Lt, place, T0, done);
                    self.asm.emit(rv::lbu(T0, state, at(CLIP + 2 + i)));
                    self.asm.branch(Cond::Ge, place, T0, done);
                }
                self.asm.emit(rv::andi(T4, T4, 15));
                self.asm.emit(rv::add(T4, T4, state));
                self.asm.emit(rv::lbu(T4, T4, 0));
                self.asm.emit(rv::andi(T4, T4, 15));
                self.screen_byte(state);
                self.asm.branch(Cond::Ne, T2, ZERO, right);
                self.asm.emit(rv::andi(T0, T0, 0xf0));
                self.asm.jump(store);
                self.asm.bind(right);
                self.asm.emit(rv::andi(T0, T0, 15));
                self.asm.emit(rv::slli(T4, T4, 4));
                self.asm.bind(store);
                self.asm.emit(rv::or(T0, T0, T4));
                self.asm.emit(rv::sb(T0, T3, at(SCREEN)));
                self.asm.bind(done);
                gives = false;
            }
            Quick::Rectfill | Quick::RectfillPen => return self.rectfill(which == Quick::Rectfill, fail, other, call),
            Quick::Shl | Quick::Shr | Quick::Lshr => {
                self.asm.emit(rv::srai(T3, T3, 16));
                self.asm.li(T0, 32);
                self.asm.branch(Cond::Geu, T3, T0, fail);
                self.asm.emit(match which {
                    Quick::Shl => rv::sll(T2, T2, T3),
                    Quick::Shr => rv::sra(T2, T2, T3),
                    _ => rv::srl(T2, T2, T3),
                });
            }
            Quick::Ord | Quick::OrdAt | Quick::Sub => {
                if which == Quick::Sub {
                    self.asm.emit(rv::srai(T4, T4, 16));
                    self.asm.emit(rv::srai(T0, T3, 16));
                    self.asm.branch(Cond::Ne, T4, T0, fail);
                }
                // T2 = the string, T3 = the place in it.
                self.asm.li(T0, self.layout.text_size as u32);
                self.asm.emit(rv::mul(T2, T2, T0));
                self.asm.emit(rv::lw(T0, A1, STRINGS));
                self.asm.emit(rv::add(T2, T2, T0));
                self.asm.emit(rv::lw(T4, T2, self.layout.text_ptr));
                self.asm.emit(rv::lw(T0, T2, self.layout.text_len));
                if which == Quick::Ord {
                    self.asm.li(T3, 0);
                } else {
                    self.asm.emit(rv::srai(T3, T3, 16));
                    self.asm.emit(rv::addi(T3, T3, -1));
                }
                self.asm.branch(Cond::Geu, T3, T0, fail);
                self.asm.emit(rv::add(T4, T4, T3));
                self.asm.emit(rv::lbu(T2, T4, 0));
                whole = true;
                if which == Quick::Sub {
                    self.asm.li(T0, characters);
                    self.asm.emit(rv::slli(T2, T2, 2));
                    self.asm.emit(rv::add(T2, T2, T0));
                    self.asm.emit(rv::lw(T2, T2, 0));
                    self.asm.li(T0, tag::STR);
                    self.asm.emit(rv::sw(T0, T1, 0));
                    self.asm.emit(rv::sw(T2, T1, 4));
                    gives = false;
                }
            }
        }
        if gives {
            if whole {
                self.asm.emit(rv::slli(T2, T2, 16));
            }
            self.asm.emit(rv::sw(A2, T1, 0));
            self.asm.emit(rv::sw(T2, T1, 4));
        }
        self.asm.emit(rv::addi(T0, T1, 8 * gives_count));
        self.asm.emit(rv::sw(T0, A1, TOP));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(fail);
        self.asm.bind(other);
        self.asm.near(ZERO, call);
    }

    /// The rest of the routine for `rectfill` without a fill pattern, as
    /// `Machine::rectfill`; its arguments are after address T1, the last a
    /// color if `colored`.
    fn rectfill(&mut self, colored: bool, fail: Label, other: Label, call: u32) {
        let done = self.asm.label();
        let at = |address: usize| (address - DRAW_PALETTE) as i32;
        let screen = at(SCREEN);
        for i in 1..=if colored { 5 } else { 4 } {
            self.asm.emit(rv::lw(T0, T1, 8 * i));
            self.asm.branch(Cond::Ne, T0, A2, fail);
        }
        let (state, color) = (T6, SPARE);
        self.asm.li(state, self.layout.memory + DRAW_PALETTE as u32);
        self.asm.emit(rv::lbu(T0, state, at(FILL_PATTERN)));
        for i in 1..3 {
            self.asm.emit(rv::lbu(T2, state, at(FILL_PATTERN + i)));
            self.asm.emit(rv::or(T0, T0, T2));
        }
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        // From here on nothing fails: the call's registers are free.
        self.asm.emit(rv::sw(T1, A1, TOP));
        if colored {
            self.asm.emit(rv::lw(color, T1, 44));
            self.asm.emit(rv::srai(color, color, 16));
            self.asm.emit(rv::sb(color, state, at(PEN)));
        } else {
            self.asm.emit(rv::lbu(color, state, at(PEN)));
        }
        self.asm.emit(rv::andi(color, color, 15));
        self.asm.emit(rv::add(color, color, state));
        self.asm.emit(rv::lbu(color, color, 0));
        self.asm.emit(rv::andi(color, color, 15));
        self.asm.li(T0, 0x1111_1111);
        self.asm.emit(rv::mul(color, color, T0));
        // The first and last of columns and rows, on the screen; then where
        // they end.
        let (left, right, top, bottom) = (T2, T4, T3, T5);
        for (i, (from, to)) in [(left, right), (top, bottom)].into_iter().enumerate() {
            let offset = 8 * i as i32;
            let (ordered, inside, ends) = (self.asm.label(), self.asm.label(), self.asm.label());
            self.asm.emit(rv::lw(from, T1, 12 + offset));
            self.asm.emit(rv::lw(to, T1, 28 + offset));
            self.asm.emit(rv::srai(from, from, 16));
            self.asm.emit(rv::srai(to, to, 16));
            self.asm.branch(Cond::Ge, to, from, ordered);
            self.asm.mv(T0, from);
            self.asm.mv(from, to);
            self.asm.mv(to, T0);
            self.asm.bind(ordered);
            self.asm.emit(rv::lh(T0, state, at(CAMERA + 2 * i)));
            self.asm.emit(rv::sub(from, from, T0));
            self.asm.emit(rv::sub(to, to, T0));
            self.asm.emit(rv::addi(to, to, 1));
            self.asm.emit(rv::lbu(T0, state, at(CLIP + i)));
            self.asm.branch(Cond::Ge, from, T0, inside);
            self.asm.mv(from, T0);
            self.asm.bind(inside);
            self.asm.emit(rv::lbu(T0, state, at(CLIP + 2 + i)));
            self.asm.branch(Cond::Ge, T0, to, ends);
            self.asm.mv(to, T0);
            self.asm.bind(ends);
            self.asm.branch(Cond::Ge, from, to, done);
        }
        let (rows, line) = (COUNT, T3);
        self.asm.emit(rv::sub(rows, bottom, top));
        self.asm.emit(rv::slli(line, top, 6));
        self.asm.emit(rv::add(line, line, state));
        let (byte, end, old, new) = (T0, T1, PC, T5);
        let row = self.asm.here();
        let (whole, single, last, next) = (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        self.asm.emit(rv::srli(byte, left, 1));
        self.asm.emit(rv::srli(end, right, 1));
        self.asm.emit(rv::add(byte, byte, line));
        self.asm.emit(rv::add(end, end, line));
        self.asm.emit(rv::andi(old, left, 1));
        self.asm.branch(Cond::Eq, old, ZERO, whole);
        self.asm.emit(rv::lbu(old, byte, screen));
        self.asm.emit(rv::andi(old, old, 15));
        self.asm.emit(rv::andi(new, color, 0xf0));
        self.asm.emit(rv::or(old, old, new));
        self.asm.emit(rv::sb(old, byte, screen));
        self.asm.emit(rv::addi(byte, byte, 1));
        // Two pixels a time, or eight.
        self.asm.bind(whole);
        self.asm.branch(Cond::Geu, byte, end, last);
        self.asm.emit(rv::andi(old, byte, 3));
        self.asm.emit(rv::sub(new, end, byte));
        self.asm.branch(Cond::Ne, old, ZERO, single);
        self.asm.emit(rv::sltiu(new, new, 4));
        self.asm.branch(Cond::Ne, new, ZERO, single);
        self.asm.emit(rv::sw(color, byte, screen));
        self.asm.emit(rv::addi(byte, byte, 4));
        self.asm.jump(whole);
        self.asm.bind(single);
        self.asm.emit(rv::sb(color, byte, screen));
        self.asm.emit(rv::addi(byte, byte, 1));
        self.asm.jump(whole);
        self.asm.bind(last);
        self.asm.emit(rv::andi(old, right, 1));
        self.asm.branch(Cond::Eq, old, ZERO, next);
        self.asm.emit(rv::lbu(old, end, screen));
        self.asm.emit(rv::andi(old, old, 0xf0));
        self.asm.emit(rv::andi(new, color, 15));
        self.asm.emit(rv::or(old, old, new));
        self.asm.emit(rv::sb(old, end, screen));
        self.asm.bind(next);
        self.asm.emit(rv::addi(line, line, 64));
        self.asm.emit(rv::addi(rows, rows, -1));
        self.asm.branch(Cond::Ne, rows, ZERO, row);
        self.asm.bind(done);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(fail);
        self.asm.bind(other);
        self.asm.near(ZERO, call);
    }

    /// Append the value at address T1 plus 16 to the table in the register
    /// before it, if its array has room and no key belongs after the new
    /// item; the value is the result.
    pub(super) fn add(&mut self, fail: Label) {
        let layout = self.layout;
        let (array, values) = (layout.table_array, layout.table_values);
        let alone = self.asm.label();
        self.asm.emit(rv::lw(T0, T1, 8));
        self.asm.emit(rv::lw(T4, T1, 12));
        self.asm.branch(Cond::Ne, T0, A3, fail);
        self.table_at(T4, T4);
        self.asm.emit(rv::lw(T3, T1, 16));
        self.asm.emit(rv::lw(T0, T4, layout.table_watched));
        self.asm.branch(Cond::Eq, T3, ZERO, fail);
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.emit(rv::lw(T2, T4, array + layout.vec_len));
        self.asm.emit(rv::lw(T0, T4, array + layout.vec_capacity));
        self.asm.branch(Cond::Geu, T2, T0, fail);
        self.asm.emit(rv::lw(T0, T4, values + layout.vec_len));
        self.asm.emit(rv::lw(T6, T4, layout.table_dead));
        self.asm.branch(Cond::Eq, T0, T6, alone);
        self.asm.emit(rv::lw(T0, T4, layout.table_keys));
        self.asm.emit(rv::lw(T0, T0, layout.keys_numbered));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.bind(alone);
        self.asm.emit(rv::addi(T0, T2, 1));
        self.asm.emit(rv::sw(T0, T4, array + layout.vec_len));
        self.asm.emit(rv::lw(T0, T4, array + layout.vec_ptr));
        self.asm.emit(rv::slli(T2, T2, 3));
        self.asm.emit(rv::add(T2, T2, T0));
        self.asm.emit(rv::lw(T0, T1, 20));
        for to in [T2, T1] {
            self.asm.emit(rv::sw(T3, to, 0));
            self.asm.emit(rv::sw(T0, to, 4));
        }
    }

    /// Return the items of table T2 at address T1, as many as `WANTED`.
    fn unpack(&mut self, fail: Label) {
        let array = self.layout.table_array;
        let (some, each, nil, next, done) =
            (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        self.table_at(T4, T2);
        self.asm.emit(rv::lw(T2, T4, array + self.layout.vec_len));
        self.asm.emit(rv::lw(T3, T4, array + self.layout.vec_ptr));
        self.asm.li(T0, u32::from(MULTI));
        self.asm.branch(Cond::Ne, WANTED, T0, some);
        // All of them, if the stack is long enough.
        self.asm.emit(rv::slli(T0, T2, 3));
        self.asm.emit(rv::add(T0, T0, T1));
        self.asm.emit(rv::lw(T6, A1, STACK_END));
        self.asm.branch(Cond::Ltu, T6, T0, fail);
        self.asm.mv(WANTED, T2);
        self.asm.bind(some);
        self.asm.mv(T4, T1);
        self.asm.bind(each);
        self.asm.branch(Cond::Eq, WANTED, ZERO, done);
        self.asm.emit(rv::addi(WANTED, WANTED, -1));
        self.asm.branch(Cond::Eq, T2, ZERO, nil);
        self.asm.emit(rv::addi(T2, T2, -1));
        self.asm.emit(rv::lw(T0, T3, 0));
        self.asm.emit(rv::lw(T6, T3, 4));
        self.asm.emit(rv::addi(T3, T3, 8));
        self.asm.emit(rv::sw(T0, T4, 0));
        self.asm.emit(rv::sw(T6, T4, 4));
        self.asm.jump(next);
        self.asm.bind(nil);
        self.asm.emit(rv::sw(ZERO, T4, 0));
        self.asm.bind(next);
        self.asm.emit(rv::addi(T4, T4, 8));
        self.asm.jump(each);
        self.asm.bind(done);
        self.asm.emit(rv::sw(T4, A1, TOP));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
    }
}
