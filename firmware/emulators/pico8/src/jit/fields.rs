/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl Translator<'_> {
    /// The value at `SITE` for the table whose tag and id are T0 and T4:
    /// its own or an inherited one, in T0 and T1. Leaves at `PC` if that
    /// needs the interpreter.
    pub(super) fn named_routine(&mut self, seen: u32) {
        let (fail, inherit, none) = (self.asm.label(), self.asm.label(), self.asm.label());
        let (function, next) = (self.asm.label(), self.asm.label());
        let layout = self.layout;
        let (values, length, pointer) = (layout.table_values, layout.vec_len, layout.vec_ptr);
        self.asm.branch(Cond::Ne, T0, A3, fail);
        self.table_at(T4, T4);
        self.found(offset_of!(Site, hint), seen, inherit, fail);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(inherit);
        // Tables that inherit from each other could go on forever.
        self.asm.li(COUNT, 8);
        let up = self.asm.here();
        self.asm.emit(rv::lw(T0, T4, layout.table_has_meta));
        self.asm.emit(rv::lw(T2, T4, layout.table_meta));
        self.asm.branch(Cond::Eq, T0, ZERO, none);
        self.asm.emit(rv::addi(COUNT, COUNT, -1));
        self.asm.branch(Cond::Eq, COUNT, ZERO, fail);
        // The metatable's `__index`: a table, or a function that only looks
        // in another one (`Function::delegate`).
        self.asm.mv(SPARE, T4);
        self.table_at(T4, T2);
        self.asm.emit(rv::lw(T2, T4, layout.table_keys));
        self.asm.emit(rv::lw(T0, T4, values + length));
        self.asm.emit(rv::lw(T3, T4, values + pointer));
        self.asm.emit(rv::lw(T2, T2, layout.keys_index_at));
        self.asm.branch(Cond::Geu, T2, T0, fail);
        self.asm.emit(rv::slli(T2, T2, 3));
        self.asm.emit(rv::add(T2, T2, T3));
        self.asm.emit(rv::lw(T0, T2, 0));
        self.asm.emit(rv::lw(T2, T2, 4));
        self.asm.branch(Cond::Ne, T0, A3, function);
        self.asm.bind(next);
        self.table_at(T4, T2);
        self.found(offset_of!(Site, inherited), seen, up, fail);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(function);
        self.asm.li(T3, tag::FUNCTION);
        self.asm.branch(Cond::Ne, T0, T3, fail);
        self.asm.li(T0, layout.closure_size as u32);
        self.asm.emit(rv::mul(T2, T2, T0));
        self.asm.emit(rv::lw(T0, A1, CLOSURES));
        self.asm.emit(rv::add(T2, T2, T0));
        self.asm.emit(rv::lw(T2, T2, layout.closure_function));
        self.asm.emit(rv::lw(T2, T2, layout.rc_value + offset_of!(Function, delegate) as i32));
        self.asm.branch(Cond::Eq, T2, ZERO, fail);
        self.asm.mv(T4, SPARE);
        self.asm.emit(rv::sw(SITE, A1, KEPT_SITE));
        self.asm.mv(SITE, T2);
        self.found(offset_of!(Site, hint), seen, fail, fail);
        self.asm.emit(rv::lw(SITE, A1, KEPT_SITE));
        self.asm.branch(Cond::Ne, T0, A3, fail);
        self.asm.mv(T2, T1);
        self.asm.jump(next);
        self.asm.bind(none);
        self.asm.li(T0, 0);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(fail);
        self.fail(0);
    }

    /// Puts the value at address `COUNT` under the name at `SITE` in the
    /// table whose tag and id are T0 and T4, if it has that key.
    pub(super) fn put_routine(&mut self, seen: u32) {
        let (fail, grow) = (self.asm.label(), self.asm.label());
        let layout = self.layout;
        self.asm.branch(Cond::Ne, T0, A3, fail);
        self.table_at(T4, T4);
        self.asm.emit(rv::lw(T0, T4, layout.table_watched));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.find(offset_of!(Site, hint), seen, grow, fail);
        self.put_at(fail);
        // A new key, that led to another shared list before (see
        // `Table::set_field`).
        self.asm.bind(grow);
        let grown = offset_of!(Site, inherited) as i32;
        self.asm.emit(rv::lw(T0, T4, layout.table_keys_id));
        self.asm.emit(rv::lw(T2, SITE, grown + layout.hint_keys));
        self.asm.emit(rv::lw(T3, SITE, grown + layout.hint_at));
        self.asm.branch(Cond::Ne, T0, T2, fail);
        self.asm.emit(rv::lw(T0, T4, layout.table_has_meta));
        self.asm.emit(rv::lw(T2, T4, layout.table_dead));
        self.asm.emit(rv::lw(T6, COUNT, 0));
        self.asm.emit(rv::or(T0, T0, T2));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.branch(Cond::Eq, T6, ZERO, fail);
        self.asm.emit(rv::lw(T1, T4, layout.table_values + layout.vec_len));
        self.asm.emit(rv::lw(T0, T4, layout.table_values + layout.vec_capacity));
        self.asm.emit(rv::lw(T2, T4, layout.table_values + layout.vec_ptr));
        self.asm.branch(Cond::Geu, T1, T0, fail);
        self.asm.emit(rv::addi(T0, T1, 1));
        self.asm.emit(rv::sw(T0, T4, layout.table_values + layout.vec_len));
        self.address();
        self.asm.emit(rv::lw(T0, COUNT, 4));
        self.asm.emit(rv::sw(T6, T1, 0));
        self.asm.emit(rv::sw(T0, T1, 4));
        // One less has the old list (never the last), one more the new.
        self.asm.emit(rv::lw(T1, T4, layout.table_keys));
        for (list, change) in [(T1, -1), (T3, 1)] {
            self.asm.emit(rv::lw(T0, list, 0));
            self.asm.emit(rv::addi(T0, T0, change));
            self.asm.emit(rv::sw(T0, list, 0));
        }
        self.asm.emit(rv::sw(T3, T4, layout.table_keys));
        self.asm.emit(rv::lw(T0, T3, layout.keys_id));
        self.asm.emit(rv::sw(T0, T4, layout.table_keys_id));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(fail);
        self.fail(0);
    }

    /// Return with the value at `COUNT` put at address T1, among the values
    /// of the table at T4.
    fn put_at(&mut self, fail: Label) {
        let (nil, was_nil, store) = (self.asm.label(), self.asm.label(), self.asm.label());
        let layout = self.layout;
        self.asm.emit(rv::lw(T0, COUNT, 0));
        self.asm.emit(rv::lw(T3, COUNT, 4));
        self.asm.emit(rv::lw(T2, T1, 0));
        self.asm.branch(Cond::Eq, T0, ZERO, nil);
        self.asm.branch(Cond::Eq, T2, ZERO, was_nil);
        self.asm.bind(store);
        self.asm.emit(rv::sw(T0, T1, 0));
        self.asm.emit(rv::sw(T3, T1, 4));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        // The table counts its nils.
        self.asm.bind(nil);
        self.asm.branch(Cond::Eq, T2, ZERO, fail);
        self.asm.emit(rv::lw(T2, T4, layout.table_dead));
        self.asm.emit(rv::addi(T2, T2, 1));
        self.asm.emit(rv::sw(T2, T4, layout.table_dead));
        self.asm.jump(store);
        self.asm.bind(was_nil);
        self.asm.emit(rv::lw(T2, T4, layout.table_has_meta));
        self.asm.branch(Cond::Ne, T2, ZERO, fail);
        self.asm.emit(rv::lw(T2, T4, layout.table_dead));
        self.asm.emit(rv::addi(T2, T2, -1));
        self.asm.emit(rv::sw(T2, T4, layout.table_dead));
        self.asm.jump(store);
    }

    /// T0 and T1 = the item of the table whose tag and id are T0 and T4,
    /// under the key T2 and T3.
    pub(super) fn item_routine(&mut self, seen: u32) {
        let (fail, name, outside, missing) = (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        let layout = self.layout;
        let (array, values) = (layout.table_array, layout.table_values);
        self.asm.branch(Cond::Ne, T0, A3, fail);
        self.table_at(T4, T4);
        self.asm.branch(Cond::Ne, T2, A2, name);
        self.array_index(name);
        self.asm.emit(rv::lw(T0, T4, array + layout.vec_len));
        self.asm.branch(Cond::Geu, T1, T0, outside);
        self.asm.emit(rv::lw(T2, T4, array + layout.vec_ptr));
        self.load_at(missing);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(outside);
        // Not among the keys either, if there are none with a value,
        // or none that are such numbers.
        self.asm.emit(rv::lw(T0, T4, values + layout.vec_len));
        self.asm.emit(rv::lw(T1, T4, layout.table_dead));
        self.asm.branch(Cond::Eq, T0, T1, missing);
        self.asm.branch(Cond::Ge, ZERO, T3, name);
        self.asm.emit(rv::lw(T0, T4, layout.table_keys));
        self.asm.emit(rv::lw(T0, T0, layout.keys_numbered));
        self.asm.branch(Cond::Ne, T0, ZERO, name);
        self.asm.bind(missing);
        self.asm.emit(rv::lw(T0, T4, layout.table_has_meta));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(name);
        self.find_key(seen, T5, missing, missing, fail);
        self.load_at(missing);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(fail);
        self.fail(0);
    }

    /// As `item_routine`, but puts the value at address `COUNT` there.
    pub(super) fn put_item_routine(&mut self, seen: u32) {
        let (fail, name, outside, full) = (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        let layout = self.layout;
        let (array, values) = (layout.table_array, layout.table_values);
        self.asm.branch(Cond::Ne, T0, A3, fail);
        self.table_at(T4, T4);
        self.asm.emit(rv::lw(T0, T4, layout.table_watched));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.branch(Cond::Ne, T2, A2, name);
        self.array_index(name);
        self.asm.emit(rv::lw(T0, T4, array + layout.vec_len));
        self.asm.branch(Cond::Ltu, T0, T1, name);
        self.asm.emit(rv::lw(T2, T4, array + layout.vec_ptr));
        self.asm.emit(rv::lw(T3, COUNT, 0));
        self.asm.branch(Cond::Eq, T1, T0, outside);
        // Without its last item the array gets shorter.
        self.asm.emit(rv::addi(T0, T0, -1));
        self.asm.branch(Cond::Ne, T1, T0, full);
        self.asm.branch(Cond::Eq, T3, ZERO, fail);
        self.asm.bind(full);
        self.address();
        self.asm.emit(rv::lw(T0, T1, 0));
        let old = self.asm.label();
        self.asm.branch(Cond::Ne, T0, ZERO, old);
        self.asm.emit(rv::lw(T0, T4, layout.table_has_meta));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.bind(old);
        self.asm.emit(rv::lw(T2, COUNT, 4));
        self.asm.emit(rv::sw(T3, T1, 0));
        self.asm.emit(rv::sw(T2, T1, 4));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(outside);
        // One more, if the vector has room and none of the keys follow it
        // (tables that start at 0 have that one elsewhere).
        self.asm.branch(Cond::Eq, T3, ZERO, fail);
        self.asm.emit(rv::lw(T0, T4, array + layout.vec_capacity));
        self.asm.branch(Cond::Geu, T1, T0, fail);
        self.asm.emit(rv::lw(T0, T4, values + layout.vec_len));
        self.asm.emit(rv::lw(T6, T4, layout.table_dead));
        let alone = self.asm.label();
        self.asm.branch(Cond::Eq, T0, T6, alone);
        self.asm.emit(rv::lw(T0, T4, layout.table_keys));
        self.asm.emit(rv::lw(T0, T0, layout.keys_numbered));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.bind(alone);
        self.asm.emit(rv::lw(T0, T4, layout.table_has_meta));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.emit(rv::addi(T0, T1, 1));
        self.asm.emit(rv::sw(T0, T4, array + layout.vec_len));
        self.address();
        self.asm.jump(old);
        self.asm.bind(name);
        let append = self.asm.label();
        self.find_key(seen, T5, append, fail, fail);
        self.address();
        self.put_at(fail);
        self.asm.bind(append);
        self.append_key(T5, T1, fail);
        self.asm.bind(fail);
        self.fail(0);
    }

    /// Return with the value at address `COUNT` put into the table at T4
    /// under a new key, the number T3 (see [`Self::find_key`] for `index`
    /// and `place`), as `Table::set` does: if the table has a key list of
    /// its own with room, and the key stays out of the array part.
    fn append_key(&mut self, index: rv::Reg, place: rv::Reg, fail: Label) {
        let layout = self.layout;
        let (keys, count, values) = (T6, T2, layout.table_values);
        let (apart, few, listed) = (self.asm.label(), self.asm.label(), self.asm.label());
        self.asm.branch(Cond::Ge, ZERO, T3, fail);
        self.asm.emit(rv::slli(T0, T3, 16));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.emit(rv::lw(T0, COUNT, 0));
        self.asm.branch(Cond::Eq, T0, ZERO, fail);
        for part in [layout.table_has_meta, layout.table_dead] {
            self.asm.emit(rv::lw(T0, T4, part));
            self.asm.branch(Cond::Ne, T0, ZERO, fail);
        }
        // Lists that tables share have more than one user.
        self.asm.emit(rv::lw(keys, T4, layout.table_keys));
        self.asm.emit(rv::lw(T0, keys, 0));
        self.asm.emit(rv::lbu(SPARE, keys, layout.keys_missed));
        self.asm.emit(rv::addi(T0, T0, -1));
        self.asm.emit(rv::or(T0, T0, SPARE));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.emit(rv::lw(count, T4, values + layout.vec_len));
        for capacity in [(T4, values), (keys, layout.keys_list)] {
            self.asm.emit(rv::lw(T0, capacity.0, capacity.1 + layout.vec_capacity));
            self.asm.branch(Cond::Geu, count, T0, fail);
        }
        // `Table::fills_gap` says no for a count that is not a power of two,
        // and for a key of at least twice as many as there will be.
        self.asm.emit(rv::addi(T0, count, -1));
        self.asm.emit(rv::and(T0, T0, count));
        self.asm.branch(Cond::Ne, T0, ZERO, apart);
        self.asm.emit(rv::lw(T0, T4, layout.table_array + layout.vec_len));
        self.asm.emit(rv::add(T0, T0, count));
        self.asm.emit(rv::addi(T0, T0, 1));
        self.asm.emit(rv::slli(T0, T0, 1));
        self.asm.emit(rv::srai(SPARE, T3, 16));
        self.asm.branch(Cond::Ltu, SPARE, T0, fail);
        self.asm.bind(apart);
        self.asm.emit(rv::addi(SPARE, count, 1));
        self.asm.emit(rv::lw(T0, keys, layout.keys_index + layout.vec_len));
        self.asm.branch(Cond::Eq, T0, ZERO, few);
        self.asm.emit(rv::srli(T0, T0, 1));
        self.asm.branch(Cond::Ltu, T0, SPARE, fail);
        self.asm.emit(rv::slli(T0, place, 2));
        self.asm.emit(rv::add(T0, T0, index));
        self.asm.emit(rv::sw(SPARE, T0, 0));
        self.asm.jump(listed);
        self.asm.bind(few);
        self.asm.li(T0, FEW_KEYS as u32);
        self.asm.branch(Cond::Geu, count, T0, fail);
        self.asm.bind(listed);
        self.asm.emit(rv::sw(SPARE, T4, values + layout.vec_len));
        self.asm.emit(rv::sw(SPARE, keys, layout.keys_list + layout.vec_len));
        self.asm.li(T0, 1);
        self.asm.emit(rv::sw(T0, keys, layout.keys_numbered));
        self.asm.emit(rv::slli(count, count, 3));
        self.asm.emit(rv::lw(T0, keys, layout.keys_list + layout.vec_ptr));
        self.asm.emit(rv::add(T0, T0, count));
        self.asm.emit(rv::sw(A2, T0, 0));
        self.asm.emit(rv::sw(T3, T0, 4));
        self.asm.emit(rv::lw(T0, T4, values + layout.vec_ptr));
        self.asm.emit(rv::add(T0, T0, count));
        self.asm.emit(rv::lw(T1, COUNT, 0));
        self.asm.emit(rv::lw(T2, COUNT, 4));
        self.asm.emit(rv::sw(T1, T0, 0));
        self.asm.emit(rv::sw(T2, T0, 4));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
    }

    /// T1 = the place in the array of the number T3; `fail` if it is not
    /// whole.
    pub(super) fn array_index(&mut self, fail: Label) {
        self.asm.emit(rv::slli(T0, T3, 16));
        self.asm.emit(rv::srai(T1, T3, 16));
        self.asm.branch(Cond::Ne, T0, ZERO, fail);
        self.asm.emit(rv::addi(T1, T1, -1));
    }

    /// T1 = where the table at T4 has the key T2 and T3 among its values,
    /// and T2 = those. Numbers are looked for as `Keys::find` does: tables
    /// used as maps get new ones all the time. Others must have been seen.
    /// Changes `index`. At `absent` for a number, `index` is the address of
    /// the list's index and T1 the free place in it, if it has one.
    pub(super) fn find_key(&mut self, seen: u32, index: rv::Reg, absent: Label, absent_name: Label, unknown: Label) {
        let layout = self.layout;
        let (other, few, probe, next) = (self.asm.label(), self.asm.label(), self.asm.label(), self.asm.label());
        let (scan, found, end) = (self.asm.label(), self.asm.label(), self.asm.label());
        self.asm.branch(Cond::Ne, T2, A2, other);
        self.asm.emit(rv::lw(index, T4, layout.table_keys));
        self.asm.emit(rv::lw(T0, index, layout.keys_index + layout.vec_len));
        self.asm.emit(rv::lw(T2, index, layout.keys_list + layout.vec_ptr));
        self.asm.branch(Cond::Eq, T0, ZERO, few);
        self.asm.li(T6, SPREAD);
        self.asm.emit(rv::mul(T1, T3, T6));
        self.asm.emit(rv::mulhu(T6, T3, T6));
        self.asm.emit(rv::xor(T1, T1, T6));
        self.asm.emit(rv::lw(index, index, layout.keys_index + layout.vec_ptr));
        self.asm.emit(rv::addi(T0, T0, -1));
        // T6 = the address after the key's, in both searches.
        self.asm.bind(probe);
        self.asm.emit(rv::and(T1, T1, T0));
        self.asm.emit(rv::slli(T6, T1, 2));
        self.asm.emit(rv::add(T6, T6, index));
        self.asm.emit(rv::lw(T6, T6, 0));
        self.asm.branch(Cond::Eq, T6, ZERO, absent);
        self.asm.emit(rv::slli(T6, T6, 3));
        self.asm.emit(rv::add(T6, T6, T2));
        self.asm.emit(rv::lw(SPARE, T6, -4));
        self.asm.branch(Cond::Ne, SPARE, T3, next);
        self.asm.emit(rv::lw(SPARE, T6, -8));
        self.asm.branch(Cond::Eq, SPARE, A2, found);
        self.asm.bind(next);
        self.asm.emit(rv::addi(T1, T1, 1));
        self.asm.jump(probe);
        self.asm.bind(few);
        self.asm.emit(rv::lw(T0, index, layout.keys_list + layout.vec_len));
        self.asm.emit(rv::slli(T0, T0, 3));
        self.asm.emit(rv::add(T0, T0, T2));
        self.asm.emit(rv::addi(T6, T2, 0));
        self.asm.bind(scan);
        self.asm.branch(Cond::Eq, T6, T0, absent);
        self.asm.emit(rv::addi(T6, T6, 8));
        self.asm.emit(rv::lw(SPARE, T6, -4));
        self.asm.branch(Cond::Ne, SPARE, T3, scan);
        self.asm.emit(rv::lw(SPARE, T6, -8));
        self.asm.branch(Cond::Ne, SPARE, A2, scan);
        self.asm.bind(found);
        self.asm.emit(rv::sub(T1, T6, T2));
        self.asm.emit(rv::srai(T1, T1, 3));
        self.asm.emit(rv::addi(T1, T1, -1));
        self.asm.emit(rv::lw(T2, T4, layout.table_values + layout.vec_ptr));
        self.asm.jump(end);
        self.asm.bind(other);
        self.asm.emit(rv::lw(T0, T4, layout.table_keys_id));
        self.seen(T0, seen);
        for (part, wanted) in [(offset_of!(Seen, keys), T0), (offset_of!(Seen, key), T3), (offset_of!(Seen, tag), T2)] {
            self.asm.emit(rv::lw(T1, T6, part as i32));
            self.asm.branch(Cond::Ne, T1, wanted, unknown);
        }
        self.asm.emit(rv::lw(T1, T6, offset_of!(Seen, at) as i32));
        self.asm.emit(rv::lw(T0, T4, layout.table_values + layout.vec_len));
        self.asm.emit(rv::lw(T2, T4, layout.table_values + layout.vec_ptr));
        self.asm.branch(Cond::Geu, T1, T0, absent_name);
        self.asm.bind(end);
    }

    /// T1 = the address of item T1 of those at T2.
    fn address(&mut self) {
        self.asm.emit(rv::slli(T1, T1, 3));
        self.asm.emit(rv::add(T1, T1, T2));
    }

    /// T0 and T1 = item T1 of those at T2; goes to `nil` if it is that.
    fn load_at(&mut self, nil: Label) {
        self.address();
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.emit(rv::lw(T1, T1, 4));
        self.asm.branch(Cond::Eq, T0, ZERO, nil);
    }

    /// Return to the interpreter, at `PC` plus `offset`.
    pub(super) fn fail(&mut self, offset: i32) {
        self.asm.emit(rv::addi(A0, PC, offset));
        self.asm.emit(rv::jalr(ZERO, rv::RA, 0));
    }

    /// The global with the name at `SITE` = the value at address `COUNT`.
    pub(super) fn set_global_routine(&mut self, put: u32) {
        self.asm.li(T0, tag::TABLE);
        self.asm.li(T4, self.layout.globals / self.layout.table_size as u32);
        self.asm.near(ZERO, put);
    }

    /// T0 and T1 = the value of the name at `SITE` in the table at T4; goes
    /// to `absent` if it has none, `unknown` if that cannot be told here.
    fn found(&mut self, hint: usize, seen: u32, absent: Label, unknown: Label) {
        self.find(hint, seen, absent, unknown);
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.emit(rv::lw(T1, T1, 4));
        self.asm.branch(Cond::Eq, T0, ZERO, absent);
    }

    /// T1 = the address of that value.
    pub(super) fn find(&mut self, hint: usize, seen: u32, absent: Label, unknown: Label) {
        let layout = self.layout;
        let (keys, at) = (hint as i32 + layout.hint_keys, hint as i32 + layout.hint_at);
        let known = self.asm.label();
        self.asm.emit(rv::lw(T2, SITE, keys));
        self.asm.emit(rv::lw(T0, T4, layout.table_keys_id));
        self.asm.emit(rv::lw(T1, SITE, at));
        self.asm.branch(Cond::Eq, T0, T2, known);
        // Another kind of table than last time. Keep what the hint says
        // for later, and see what was kept for this one.
        self.asm.emit(rv::lw(T3, SITE, offset_of!(Site, key) as i32));
        self.seen(T2, seen);
        self.asm.emit(rv::sw(T2, T6, offset_of!(Seen, keys) as i32));
        self.asm.emit(rv::sw(T3, T6, offset_of!(Seen, key) as i32));
        self.asm.emit(rv::sw(T1, T6, offset_of!(Seen, at) as i32));
        self.asm.li(T1, tag::STR);
        self.asm.emit(rv::sw(T1, T6, offset_of!(Seen, tag) as i32));
        self.seen(T0, seen);
        self.asm.emit(rv::lw(T1, T6, offset_of!(Seen, keys) as i32));
        self.asm.emit(rv::lw(T2, T6, offset_of!(Seen, key) as i32));
        self.asm.branch(Cond::Ne, T1, T0, unknown);
        self.asm.branch(Cond::Ne, T2, T3, unknown);
        self.asm.emit(rv::lw(T2, T6, offset_of!(Seen, tag) as i32));
        self.asm.li(T1, tag::STR);
        self.asm.branch(Cond::Ne, T1, T2, unknown);
        self.asm.emit(rv::lw(T1, T6, offset_of!(Seen, at) as i32));
        self.asm.emit(rv::sw(T0, SITE, keys));
        self.asm.emit(rv::sw(T1, SITE, at));
        self.asm.bind(known);
        self.asm.emit(rv::lw(T0, T4, layout.table_values + layout.vec_len));
        self.asm.emit(rv::lw(T2, T4, layout.table_values + layout.vec_ptr));
        self.asm.branch(Cond::Geu, T1, T0, absent);
        self.asm.emit(rv::slli(T1, T1, 3));
        self.asm.emit(rv::add(T1, T1, T2));
    }

    /// T6 = address of the place among `Jit::seen` for the key list `keys`
    /// and the key T3.
    pub(super) fn seen(&mut self, keys: rv::Reg, seen: u32) {
        self.asm.emit(rv::slli(T6, keys, 3));
        self.asm.emit(rv::xor(T6, T6, T3));
        // Whole numbers differ in the upper half.
        self.asm.emit(rv::srli(SPARE, T3, 16));
        self.asm.emit(rv::xor(T6, T6, SPARE));
        self.asm.emit(rv::andi(T6, T6, SEEN as i32 - 1));
        self.asm.emit(rv::slli(T6, T6, size_of::<Seen>().trailing_zeros()));
        self.asm.li(SPARE, seen);
        self.asm.emit(rv::add(T6, T6, SPARE));
    }

}
