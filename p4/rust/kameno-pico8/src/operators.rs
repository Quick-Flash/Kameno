/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Operators with Lua's coercions and metamethods: indexing, arithmetic,
//! comparison, concatenation and length.

use alloc::format;
use alloc::vec::Vec;

use crate::ast::UnOp;
use crate::compile::Site;
use crate::fix::Fix;
use crate::lexer::BinOp;
use crate::value::{Heap, NEWINDEX, TableId, Value};
use crate::vm::{Result, Vm};

/// What a table gives for a key.
pub(crate) enum Found {
    Value(Value),
    /// What its `__index` function gives, called with these.
    Call(Value, [Value; 2]),
}

impl Vm {
    pub fn metamethod(&self, value: &Value, name: &[u8]) -> Value {
        match value {
            Value::Table(t) => match self.heap.table(*t).meta {
                Some(meta) => match self.heap.find_string(name) {
                    Some(name) => self.heap.table(meta).get(&Value::Str(name)),
                    None => Value::Nil,
                },
                None => Value::Nil,
            },
            _ => Value::Nil,
        }
    }

    pub fn index(&mut self, object: &Value, key: &Value) -> Result<Value> {
        match self.find_index(object, key)? {
            Found::Value(value) => Ok(value),
            Found::Call(handler, args) => self.call_one(handler, &args),
        }
    }

    pub(crate) fn find_index(&mut self, object: &Value, key: &Value) -> Result<Found> {
        let mut current = object.clone();
        for _ in 0..64 {
            let Value::Table(t) = current else {
                return self.index_fallback(&current, key).map(Found::Value);
            };
            let table = self.heap.table(t);
            let value = table.get(key);
            if !matches!(value, Value::Nil) {
                return Ok(Found::Value(value));
            }
            let Some(meta) = table.meta else { return Ok(Found::Value(Value::Nil)) };
            match self.heap.table(meta).index_handler() {
                Value::Nil => return Ok(Found::Value(Value::Nil)),
                handler @ (Value::Function(_) | Value::Native(_)) => match self.delegated(handler, t) {
                    Some(next) => current = next,
                    None => return Ok(Found::Call(handler, [Value::Table(t), *key])),
                },
                next => current = next,
            }
        }
        Err(self.error("'__index' chain too long"))
    }

    /// Index by a name in code.
    pub fn index_site(&mut self, object: &Value, site: &Site) -> Result<Value> {
        match self.find_site(object, site)? {
            Found::Value(value) => Ok(value),
            Found::Call(handler, args) => self.call_one(handler, &args),
        }
    }

    pub(crate) fn find_site(&mut self, object: &Value, site: &Site) -> Result<Found> {
        let mut current = *object;
        let mut hint = &site.hint;
        for _ in 0..64 {
            let Value::Table(t) = current else {
                return self.index_fallback(&current, &Value::Str(site.key)).map(Found::Value);
            };
            let table = self.heap.table(t);
            let value = table.get_hinted(site.key, hint);
            // One hint cannot serve several levels of inheritance.
            #[cfg(feature = "jit")]
            if core::ptr::eq(hint, &site.inherited) {
                self.remember(current, Value::Str(site.key));
            }
            hint = &site.inherited;
            if !matches!(value, Value::Nil) {
                return Ok(Found::Value(value));
            }
            let Some(meta) = self.heap.table(t).meta else { return Ok(Found::Value(Value::Nil)) };
            match self.heap.table(meta).index_handler() {
                Value::Nil => return Ok(Found::Value(Value::Nil)),
                handler @ (Value::Function(_) | Value::Native(_)) => match self.delegated(handler, t) {
                    Some(next) => current = next,
                    None => return Ok(Found::Call(handler, [Value::Table(t), Value::Str(site.key)])),
                },
                next => current = next,
            }
        }
        Err(self.error("'__index' chain too long"))
    }

    /// Where the `__index` function `handler` of table `t` looks, if it does
    /// nothing else ([`Function::delegate`]).
    fn delegated(&mut self, handler: Value, t: TableId) -> Option<Value> {
        let Value::Function(id) = handler else { return None };
        // SAFETY: a site of the function, which the closure keeps.
        let site = unsafe { self.heap.closure(id).function.delegate.as_ref() }?;
        let next = self.heap.table(t).get_hinted(site.key, &site.hint);
        #[cfg(feature = "jit")]
        self.remember(Value::Table(t), Value::Str(site.key));
        (!matches!(next, Value::Nil)).then_some(next)
    }

    /// Indexing a non-table: a string gives the character at a position,
    /// as newer PICO-8 versions allow.
    fn index_fallback(&mut self, object: &Value, key: &Value) -> Result<Value> {
        match (object, key) {
            (Value::Str(s), Value::Num(n)) => {
                let i = n.floor();
                let byte = usize::try_from(i - 1).ok().and_then(|i| self.heap.string(*s).get(i).copied());
                Ok(byte.map_or(Value::Nil, |c| self.heap.text(&[c])))
            }
            (Value::Str(_), _) => Ok(Value::Nil),
            _ => Err(self.error(format!("attempt to index a {} value", object.type_name()))),
        }
    }

    pub fn set_index(&mut self, object: Value, key: Value, value: Value) -> Result<()> {
        let mut current = object;
        for _ in 0..64 {
            let Value::Table(t) = current else {
                return Err(self.error(format!("attempt to index a {} value", current.type_name())));
            };
            let table = self.heap.table(t);
            if let Some(meta) = table.meta
                && matches!(table.get(&key), Value::Nil)
            {
                match self.heap.table(meta).get(&Value::Str(NEWINDEX)) {
                    Value::Nil => {}
                    handler @ (Value::Function(_) | Value::Native(_)) => {
                        self.call_function(handler, &[Value::Table(t), key, value])?;
                        return Ok(());
                    }
                    next => {
                        current = next;
                        continue;
                    }
                }
            }
            if matches!(key, Value::Nil) {
                return Err(self.error("table index is nil"));
            }
            self.heap.table_mut(t).set(key, value);
            return Ok(());
        }
        Err(self.error("'__newindex' chain too long"))
    }

    pub fn binary(&mut self, op: BinOp, a: Value, b: Value) -> Result<Value> {
        if let (Value::Num(x), Value::Num(y)) = (&a, &b)
            && let Some(result) = arith(op, *x, *y)
        {
            return Ok(result);
        }
        match op {
            BinOp::Eq => return Ok(Value::Bool(self.equals(&a, &b)?)),
            BinOp::Ne => return Ok(Value::Bool(!self.equals(&a, &b)?)),
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => return self.compare(op, a, b),
            BinOp::Concat => return self.concat(a, b),
            BinOp::And | BinOp::Or => unreachable!("short-circuit operators are separate expressions"),
            _ => {}
        }
        // Strings that hold numbers take part in arithmetic.
        if let (Some(x), Some(y)) = (to_number(&self.heap, &a), to_number(&self.heap, &b))
            && let Some(result) = arith(op, x, y)
        {
            return Ok(result);
        }
        let handler = self.arithmetic_handler(op, &a, &b);
        if matches!(handler, Value::Nil) {
            let culprit = if to_number(&self.heap, &a).is_none() { &a } else { &b };
            return Err(self.error(format!("attempt to perform arithmetic on a {} value", culprit.type_name())));
        }
        self.call_one(handler, &[a, b])
    }

    /// The metamethod that does arithmetic on these, or nil.
    pub(crate) fn arithmetic_handler(&self, op: BinOp, a: &Value, b: &Value) -> Value {
        let event: &[u8] = match op {
            BinOp::Add => b"__add",
            BinOp::Sub => b"__sub",
            BinOp::Mul => b"__mul",
            BinOp::Div => b"__div",
            BinOp::IDiv => b"__idiv",
            BinOp::Mod => b"__mod",
            BinOp::Pow => b"__pow",
            BinOp::BAnd => b"__band",
            BinOp::BOr => b"__bor",
            BinOp::BXor => b"__bxor",
            BinOp::Shl => b"__shl",
            BinOp::Shr => b"__shr",
            BinOp::Lshr => b"__lshr",
            BinOp::Rotl => b"__rotl",
            BinOp::Rotr => b"__rotr",
            _ => return Value::Nil,
        };
        match self.metamethod(a, event) {
            Value::Nil => self.metamethod(b, event),
            handler => handler,
        }
    }

    pub fn equals(&mut self, a: &Value, b: &Value) -> Result<bool> {
        if a.raw_eq(b) {
            return Ok(true);
        }
        if let (Value::Table(t), Value::Table(_)) = (a, b)
            && let Some(meta) = self.heap.table(*t).meta
        {
            let handler = self.heap.table(meta).eq_handler();
            if !matches!(handler, Value::Nil) {
                return Ok(self.call_one(handler, &[a.clone(), b.clone()])?.truthy());
            }
        }
        Ok(false)
    }

    fn compare(&mut self, op: BinOp, a: Value, b: Value) -> Result<Value> {
        // a > b is b < a, a >= b is b <= a.
        let (a, b, strict) = match op {
            BinOp::Lt => (a, b, true),
            BinOp::Le => (a, b, false),
            BinOp::Gt => (b, a, true),
            _ => (b, a, false),
        };
        let result = match (&a, &b) {
            (Value::Num(x), Value::Num(y)) => {
                if strict {
                    x < y
                } else {
                    x <= y
                }
            }
            (Value::Str(x), Value::Str(y)) => {
                let (x, y) = (self.heap.string(*x), self.heap.string(*y));
                if strict {
                    x < y
                } else {
                    x <= y
                }
            }
            _ => {
                let event: &[u8] = if strict { b"__lt" } else { b"__le" };
                let mut handler = self.metamethod(&a, event);
                if matches!(handler, Value::Nil) {
                    handler = self.metamethod(&b, event);
                }
                if matches!(handler, Value::Nil) {
                    return Err(self.error(format!("attempt to compare {} with {}", a.type_name(), b.type_name())));
                }
                self.call_one(handler, &[a, b])?.truthy()
            }
        };
        Ok(Value::Bool(result))
    }

    fn concat(&mut self, a: Value, b: Value) -> Result<Value> {
        let mut text = core::mem::take(&mut self.scratch);
        text.clear();
        let joined = append_string(&mut text, &self.heap, &a) && append_string(&mut text, &self.heap, &b);
        let value = joined.then(|| self.heap.text(&text));
        self.scratch = text;
        if let Some(value) = value {
            return Ok(value);
        }
        let mut handler = self.metamethod(&a, b"__concat");
        if matches!(handler, Value::Nil) {
            handler = self.metamethod(&b, b"__concat");
        }
        if matches!(handler, Value::Nil) {
            let culprit = if matches!(a, Value::Str(_) | Value::Num(_)) { &b } else { &a };
            return Err(self.error(format!("attempt to concatenate a {} value", culprit.type_name())));
        }
        self.call_one(handler, &[a, b])
    }

    pub(crate) fn unary(&mut self, op: UnOp, value: Value) -> Result<Value> {
        Ok(match (op, &value) {
            (UnOp::Not, _) => Value::Bool(!value.truthy()),
            (UnOp::Neg, Value::Num(n)) => Value::Num(n.neg()),
            (UnOp::BNot, Value::Num(n)) => Value::Num(Fix(!n.0)),
            (UnOp::Len, Value::Str(s)) => Value::num(self.heap.string(*s).len() as i32),
            (UnOp::Len, Value::Table(t)) => {
                let handler = self.metamethod(&value, b"__len");
                if matches!(handler, Value::Nil) {
                    Value::num(self.heap.table(*t).len() as i32)
                } else {
                    self.call_one(handler, &[value.clone()])?
                }
            }
            (UnOp::Peek, _) => Value::num(i32::from(self.machine.peek(self.address(&value)))),
            (UnOp::Peek2, _) => Value::num(i32::from(self.machine.peek2(self.address(&value)) as i16)),
            (UnOp::Peek4, _) => Value::Num(Fix(self.machine.peek4(self.address(&value)) as i32)),
            (UnOp::Neg, _) => match to_number(&self.heap, &value) {
                Some(n) => Value::Num(n.neg()),
                None => match self.metamethod(&value, b"__unm") {
                    Value::Nil => {
                        return Err(self.error(format!("attempt to perform arithmetic on a {} value", value.type_name())));
                    }
                    handler => self.call_one(handler, &[value, value])?,
                },
            },
            (UnOp::BNot, _) => match to_number(&self.heap, &value) {
                Some(n) => Value::Num(Fix(!n.0)),
                None => return Err(self.error(format!("attempt to perform bitwise operation on a {} value", value.type_name()))),
            },
            (UnOp::Len, _) => return Err(self.error(format!("attempt to get length of a {} value", value.type_name()))),
        })
    }

    fn address(&self, value: &Value) -> u32 {
        to_number(&self.heap, value).map_or(0, |n| n.floor() as u32 & 0xffff)
    }
}

/// Number operators; `None` for operators that are not arithmetic.
pub(crate) fn arith(op: BinOp, x: Fix, y: Fix) -> Option<Value> {
    let shift = |y: Fix| y.floor().clamp(-32, 32);
    let number = match op {
        BinOp::Add => x.add(y),
        BinOp::Sub => x.sub(y),
        BinOp::Mul => x.mul(y),
        BinOp::Div => x.div(y),
        BinOp::IDiv => x.idiv(y),
        BinOp::Mod => x.rem(y),
        BinOp::Pow => x.pow(y),
        BinOp::BAnd => Fix(x.0 & y.0),
        BinOp::BOr => Fix(x.0 | y.0),
        BinOp::BXor => Fix(x.0 ^ y.0),
        BinOp::Shl => Fix(shift_left(x.0, shift(y))),
        BinOp::Shr => Fix(shift_right(x.0, shift(y))),
        BinOp::Lshr => Fix(logical_shift_right(x.0, shift(y))),
        BinOp::Rotl => Fix(x.0.rotate_left(y.floor() as u32 & 31)),
        BinOp::Rotr => Fix(x.0.rotate_right(y.floor() as u32 & 31)),
        BinOp::Eq => return Some(Value::Bool(x == y)),
        BinOp::Ne => return Some(Value::Bool(x != y)),
        BinOp::Lt => return Some(Value::Bool(x < y)),
        BinOp::Le => return Some(Value::Bool(x <= y)),
        BinOp::Gt => return Some(Value::Bool(x > y)),
        BinOp::Ge => return Some(Value::Bool(x >= y)),
        BinOp::Concat | BinOp::And | BinOp::Or => return None,
    };
    Some(Value::Num(number))
}

pub fn shift_left(x: i32, n: i32) -> i32 {
    match n {
        n if n >= 32 => 0,
        n if n < 0 => shift_right(x, -n),
        n => x << n,
    }
}

pub fn shift_right(x: i32, n: i32) -> i32 {
    match n {
        n if n >= 32 => x >> 31,
        n if n < 0 => shift_left(x, -n),
        n => x >> n,
    }
}

pub fn logical_shift_right(x: i32, n: i32) -> i32 {
    match n {
        n if n >= 32 => 0,
        n if n < 0 => shift_left(x, -n),
        n => ((x as u32) >> n) as i32,
    }
}

pub fn to_number(heap: &Heap, value: &Value) -> Option<Fix> {
    match value {
        Value::Num(n) => Some(*n),
        Value::Str(s) => core::str::from_utf8(heap.string(*s)).ok().and_then(Fix::parse),
        _ => None,
    }
}

/// Append a string or number's text; false for other values.
pub fn append_string(out: &mut Vec<u8>, heap: &Heap, value: &Value) -> bool {
    match value {
        Value::Str(s) => out.extend_from_slice(heap.string(*s)),
        Value::Num(n) => {
            out.extend_from_slice(n.digits(&mut [0; 12]));
        }
        _ => return false,
    }
    true
}
