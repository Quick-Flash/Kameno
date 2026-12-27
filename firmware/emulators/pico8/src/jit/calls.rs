/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl Translator<'_> {
    /// Calls the function in the register at address T1, from the
    /// instruction before `PC` with `COUNT` arguments, for `WANTED`
    /// results. `Vm::execute` has the same for `Op::Call`.
    pub(super) fn call_routine(&mut self, next: u32, next_at: u32) {
        let (other, fail, fill, filled) = (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        let layout = self.layout;
        // T2 = the closure, T3 = its function, T6 = where that starts.
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.li(T2, tag::FUNCTION);
        self.asm.branch(Cond::Ne, T0, T2, other);
        self.asm.emit(rv::lw(T2, T1, 4));
        self.asm.li(T0, layout.closure_size as u32);
        self.asm.emit(rv::mul(T2, T2, T0));
        self.asm.emit(rv::lw(T0, A1, CLOSURES));
        self.asm.emit(rv::add(T2, T2, T0));
        self.asm.emit(rv::lw(T3, T2, layout.closure_function));
        self.asm.emit(rv::lw(T6, T3, layout.rc_value + offset_of!(Function, start) as i32));
        self.asm.branch(Cond::Eq, T6, ZERO, fail);
        // T4 = the new frame, if there is room for it and its registers.
        self.asm.emit(rv::lw(T4, A1, FRAME));
        self.asm.emit(rv::lw(T0, A1, FRAMES_END));
        self.asm.emit(rv::addi(T4, T4, size_of::<Frame>() as i32));
        self.asm.branch(Cond::Geu, T4, T0, fail);
        self.asm.emit(rv::addi(T1, T1, 8));
        self.asm.emit(rv::lhu(T0, T3, layout.rc_value + offset_of!(Function, registers) as i32));
        self.asm.emit(rv::slli(T0, T0, 3));
        self.asm.emit(rv::add(T0, T0, T1));
        self.asm.emit(rv::lw(A0, A1, STACK_END));
        self.asm.branch(Cond::Ltu, A0, T0, fail);
        // The caller goes on after the call.
        let caller = -(size_of::<Frame>() as i32);
        self.asm.emit(rv::sw(PC, T4, caller + offset_of!(Frame, pc) as i32));
        self.asm.emit(rv::sw(LINK, T4, caller + offset_of!(Frame, resume) as i32));
        self.asm.emit(rv::sb(ZERO, T4, caller + offset_of!(Frame, unsure) as i32));
        // Missing arguments are nil.
        self.asm.emit(rv::lhu(T0, T3, layout.rc_value + offset_of!(Function, params) as i32));
        self.asm.emit(rv::slli(A0, COUNT, 3));
        self.asm.emit(rv::add(A0, A0, T1));
        self.asm.bind(fill);
        self.asm.branch(Cond::Geu, COUNT, T0, filled);
        self.asm.emit(rv::sw(ZERO, A0, 0));
        self.asm.emit(rv::addi(A0, A0, 8));
        self.asm.emit(rv::addi(COUNT, COUNT, 1));
        self.asm.jump(fill);
        self.asm.bind(filled);
        // The frame.
        self.asm.emit(rv::lw(A0, T1, -4));
        self.asm.emit(rv::sw(A0, T4, offset_of!(Frame, closure) as i32));
        self.asm.emit(rv::addi(T3, T3, layout.rc_value));
        self.asm.emit(rv::sw(T3, T4, offset_of!(Frame, function) as i32));
        self.asm.emit(rv::lw(T3, T2, layout.closure_upvalues + layout.vec_ptr));
        self.asm.emit(rv::sw(T3, T4, offset_of!(Frame, upvalues) as i32));
        self.asm.emit(rv::sw(T3, A1, UPVALUES));
        self.asm.emit(rv::lw(T0, A1, STACK));
        self.asm.emit(rv::sub(T0, T1, T0));
        self.asm.emit(rv::srli(T0, T0, 3));
        self.asm.emit(rv::sw(T0, T4, offset_of!(Frame, base) as i32));
        self.asm.emit(rv::addi(T0, T0, -1));
        self.asm.emit(rv::sw(T0, T4, offset_of!(Frame, result_at) as i32));
        self.asm.emit(rv::sw(ZERO, T4, offset_of!(Frame, varargs) as i32));
        self.asm.emit(rv::sw(ZERO, T4, offset_of!(Frame, vararg_count) as i32));
        self.asm.emit(rv::sh(WANTED, T4, offset_of!(Frame, results) as i32));
        self.asm.emit(rv::sb(ZERO, T4, offset_of!(Frame, unsure) as i32));
        self.asm.emit(rv::sw(T4, A1, FRAME));
        self.asm.mv(A0, T1);
        self.asm.emit(rv::jalr(ZERO, T6, 0));
        self.asm.bind(other);
        // `next` for a loop is the one native worth looking for here.
        let native = self.asm.label();
        self.asm.emit(rv::lw(T2, T1, 4));
        self.asm.li(T3, tag::NATIVE);
        self.asm.li(T4, next);
        self.asm.branch(Cond::Ne, T0, T3, fail);
        self.asm.branch(Cond::Ne, T2, T4, native);
        self.asm.li(T0, 2);
        self.asm.branch(Cond::Ne, COUNT, T0, native);
        self.asm.branch(Cond::Ltu, T0, WANTED, native);
        self.asm.near(ZERO, next_at);
        self.asm.bind(native);
        for (part, value) in [
            (offset_of!(NativeCall, at), T1),
            (offset_of!(NativeCall, args), COUNT),
            (offset_of!(NativeCall, results), WANTED),
            (offset_of!(NativeCall, resume), LINK),
        ] {
            self.asm.emit(rv::sw(value, A1, (CALL + part) as i32));
        }
        self.asm.li(T0, CALLS_NATIVE as u32);
        self.asm.emit(rv::or(A0, PC, T0));
        self.asm.emit(rv::jalr(ZERO, rv::RA, 0));
        self.asm.bind(fail);
        self.fail(-1);
    }

    /// `next(table, key)`, called as `call_routine` with two arguments, for
    /// up to two results.
    pub(super) fn next_routine(&mut self, seen: u32) {
        let layout = self.layout;
        let (fail, number, items, keys) = (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        let (each_item, each_key, item, key, end) =
            (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        let (slot, length) = (T5, COUNT);
        self.asm.mv(slot, T1);
        self.asm.emit(rv::lw(T0, slot, 8));
        self.asm.emit(rv::lw(T4, slot, 12));
        self.asm.branch(Cond::Ne, T0, A3, fail);
        self.table_at(T4, T4);
        self.asm.emit(rv::lw(T2, slot, 16));
        self.asm.emit(rv::lw(T3, slot, 20));
        self.asm.emit(rv::lw(length, T4, layout.table_array + layout.vec_len));
        // T3 = where to go on, from 0.
        self.asm.branch(Cond::Eq, T2, A2, number);
        self.asm.branch(Cond::Ne, T2, ZERO, keys);
        self.asm.li(T3, 0);
        self.asm.jump(items);
        self.asm.bind(number);
        self.array_index(keys);
        self.asm.branch(Cond::Geu, T1, length, keys);
        self.asm.emit(rv::addi(T3, T1, 1));
        self.asm.bind(items);
        self.asm.emit(rv::lw(T2, T4, layout.table_array + layout.vec_ptr));
        self.asm.emit(rv::slli(T1, T3, 3));
        self.asm.emit(rv::add(T2, T2, T1));
        self.asm.bind(each_item);
        let first_key = self.asm.label();
        self.asm.branch(Cond::Geu, T3, length, first_key);
        self.asm.emit(rv::lw(T0, T2, 0));
        self.asm.emit(rv::addi(T3, T3, 1));
        self.asm.branch(Cond::Ne, T0, ZERO, item);
        self.asm.emit(rv::addi(T2, T2, 8));
        self.asm.jump(each_item);
        self.asm.bind(item);
        self.asm.emit(rv::lw(T1, T2, 4));
        self.asm.emit(rv::slli(T3, T3, 16));
        self.asm.emit(rv::sw(A2, slot, 0));
        self.asm.emit(rv::sw(T3, slot, 4));
        self.asm.emit(rv::sw(T0, slot, 8));
        self.asm.emit(rv::sw(T1, slot, 12));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        // The key is not in the array, or the items are done.
        self.asm.bind(keys);
        self.find_key(seen, length, fail, fail, fail);
        self.asm.emit(rv::addi(T3, T1, 1));
        let go = self.asm.label();
        self.asm.jump(go);
        self.asm.bind(first_key);
        self.asm.li(T3, 0);
        self.asm.bind(go);
        self.asm.emit(rv::lw(length, T4, layout.table_values + layout.vec_len));
        self.asm.emit(rv::lw(T2, T4, layout.table_values + layout.vec_ptr));
        self.asm.emit(rv::slli(T3, T3, 3));
        self.asm.emit(rv::slli(length, length, 3));
        self.asm.bind(each_key);
        self.asm.branch(Cond::Geu, T3, length, end);
        self.asm.emit(rv::add(T1, T2, T3));
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.branch(Cond::Ne, T0, ZERO, key);
        self.asm.emit(rv::addi(T3, T3, 8));
        self.asm.jump(each_key);
        self.asm.bind(key);
        self.asm.emit(rv::lw(T1, T1, 4));
        self.asm.emit(rv::lw(T6, T4, layout.table_keys));
        self.asm.emit(rv::lw(T6, T6, layout.keys_list + layout.vec_ptr));
        self.asm.emit(rv::add(T6, T6, T3));
        self.asm.emit(rv::lw(T2, T6, 0));
        self.asm.emit(rv::lw(T3, T6, 4));
        self.asm.emit(rv::sw(T2, slot, 0));
        self.asm.emit(rv::sw(T3, slot, 4));
        self.asm.emit(rv::sw(T0, slot, 8));
        self.asm.emit(rv::sw(T1, slot, 12));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(end);
        self.asm.emit(rv::sw(ZERO, slot, 0));
        self.asm.emit(rv::sw(ZERO, slot, 8));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(fail);
        self.fail(-1);
    }

    /// Returns the `COUNT` values at address T1, from the instruction `PC`.
    /// `Vm::execute` has the same for `Op::Return`.
    pub(super) fn return_routine(&mut self) {
        let (fail, stop) = (self.asm.label(), self.asm.label());
        let (each, nil, next, done) = (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        self.asm.emit(rv::lw(T4, A1, FRAME));
        self.asm.emit(rv::lw(T0, A1, FLOOR));
        self.asm.branch(Cond::Eq, T4, T0, fail);
        // Right before the registers, but for metamethods.
        self.asm.emit(rv::lw(A0, T4, offset_of!(Frame, result_at) as i32));
        self.asm.emit(rv::lw(T0, A1, STACK));
        self.asm.emit(rv::slli(A0, A0, 3));
        self.asm.emit(rv::add(A0, A0, T0));
        self.asm.emit(rv::lhu(WANTED, T4, offset_of!(Frame, results) as i32));
        let (some, several) = (self.asm.label(), self.asm.label());
        // Mostly one value.
        self.asm.li(T2, 1);
        self.asm.branch(Cond::Ne, COUNT, T2, several);
        self.asm.branch(Cond::Ne, WANTED, T2, several);
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.emit(rv::lw(T2, T1, 4));
        self.asm.emit(rv::sw(T0, A0, 0));
        self.asm.emit(rv::sw(T2, A0, 4));
        self.asm.emit(rv::addi(A0, A0, 8));
        self.asm.jump(done);
        self.asm.bind(several);
        self.asm.li(T0, u32::from(MULTI));
        self.asm.branch(Cond::Ne, WANTED, T0, some);
        self.asm.mv(WANTED, COUNT);
        self.asm.bind(some);
        self.asm.bind(each);
        self.asm.branch(Cond::Eq, WANTED, ZERO, done);
        self.asm.emit(rv::addi(WANTED, WANTED, -1));
        self.asm.branch(Cond::Eq, COUNT, ZERO, nil);
        self.asm.emit(rv::addi(COUNT, COUNT, -1));
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.emit(rv::lw(T2, T1, 4));
        self.asm.emit(rv::addi(T1, T1, 8));
        self.asm.emit(rv::sw(T0, A0, 0));
        self.asm.emit(rv::sw(T2, A0, 4));
        self.asm.jump(next);
        self.asm.bind(nil);
        self.asm.emit(rv::sw(ZERO, A0, 0));
        self.asm.bind(next);
        self.asm.emit(rv::addi(A0, A0, 8));
        self.asm.jump(each);
        self.asm.bind(done);
        self.asm.emit(rv::sw(A0, A1, TOP));
        self.asm.emit(rv::addi(T4, T4, -(size_of::<Frame>() as i32)));
        self.asm.emit(rv::sw(T4, A1, FRAME));
        self.asm.emit(rv::lw(T0, T4, offset_of!(Frame, base) as i32));
        self.asm.emit(rv::lw(T1, A1, STACK));
        self.asm.emit(rv::slli(T0, T0, 3));
        self.asm.emit(rv::add(A0, T0, T1));
        self.asm.emit(rv::lw(T0, T4, offset_of!(Frame, upvalues) as i32));
        self.asm.emit(rv::sw(T0, A1, UPVALUES));
        self.asm.emit(rv::lw(LINK, T4, offset_of!(Frame, resume) as i32));
        self.asm.branch(Cond::Eq, LINK, ZERO, stop);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(stop);
        self.asm.emit(rv::lw(A0, T4, offset_of!(Frame, pc) as i32));
        self.asm.emit(rv::jalr(ZERO, rv::RA, 0));
        self.asm.bind(fail);
        self.asm.mv(A0, PC);
        self.asm.emit(rv::jalr(ZERO, rv::RA, 0));
    }

}
