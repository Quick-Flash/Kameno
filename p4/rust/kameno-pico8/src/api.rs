/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The PICO-8 API, as natives on the interpreter.

use alloc::string::String;
use alloc::vec::Vec;

use crate::fix::Fix;
use crate::value::Value;
use crate::vm::{Args, Result, Status, Vm, append_string, logical_shift_right, shift_left, shift_right, to_number};

/// Library functions that are simplest in the cart's own language.
pub const PRELUDE: &str = "
function all(c)
 if (c == nil) return function() end
 local i, last = 1, nil
 return function()
  -- Removing the current item while iterating must not skip the next.
  if (c[i] == last) i += 1
  while c[i] == nil and i <= #c do i += 1 end
  last = c[i]
  return last
 end
end
";

const NATIVES: &[(&str, crate::vm::NativeFn)] = &[
    // Tables.
    ("add", add),
    ("del", del),
    ("deli", deli),
    ("count", count),
    ("foreach", foreach),
    ("pairs", pairs),
    ("ipairs", ipairs),
    ("next", next),
    ("inext", inext),
    ("select", select),
    ("unpack", unpack),
    ("pack", pack),
    ("setmetatable", setmetatable),
    ("getmetatable", getmetatable),
    ("rawget", rawget),
    ("rawset", rawset),
    ("rawequal", rawequal),
    ("rawlen", rawlen),
    ("type", type_of),
    ("assert", assert),
    // Coroutines.
    ("cocreate", cocreate),
    ("coresume", coresume),
    ("costatus", costatus),
    ("yield", yield_),
    // Strings.
    ("tostr", tostr),
    ("tostring", tostr),
    ("tonum", tonum),
    ("tonumber", tonum),
    ("sub", sub),
    ("chr", chr),
    ("ord", ord),
    ("split", split),
    // Math.
    ("flr", flr),
    ("ceil", ceil),
    ("abs", abs),
    ("sgn", sgn),
    ("min", min),
    ("max", max),
    ("mid", mid),
    ("sqrt", sqrt),
    ("sin", sin),
    ("cos", cos),
    ("atan2", atan2),
    ("rnd", rnd),
    ("srand", srand),
    ("band", band),
    ("bor", bor),
    ("bxor", bxor),
    ("bnot", bnot),
    ("shl", shl),
    ("shr", shr),
    ("lshr", lshr),
    ("rotl", rotl),
    ("rotr", rotr),
    // Graphics.
    ("cls", cls),
    ("pset", pset),
    ("pget", pget),
    ("sget", sget),
    ("sset", sset),
    ("fget", fget),
    ("fset", fset),
    ("mget", mget),
    ("mset", mset),
    ("line", line),
    ("rect", rect),
    ("rectfill", rectfill),
    ("circ", circ),
    ("circfill", circfill),
    ("oval", oval),
    ("ovalfill", ovalfill),
    ("spr", spr),
    ("sspr", sspr),
    ("map", map),
    ("mapdraw", map),
    ("print", print),
    ("cursor", cursor),
    ("color", color),
    ("camera", camera),
    ("clip", clip),
    ("pal", pal),
    ("palt", palt),
    ("fillp", fillp),
    ("flip", flip),
    // Every frame does this.
    ("_update_buttons", nothing),
    ("rrect", rrect),
    ("rrectfill", rrectfill),
    ("tline", tline),
    // Memory.
    ("peek", peek),
    ("peek2", peek2),
    ("peek4", peek4),
    ("poke", poke),
    ("poke2", poke2),
    ("poke4", poke4),
    ("memcpy", memcpy),
    ("memset", memset),
    ("reload", reload),
    ("cstore", nothing),
    ("cartdata", cartdata),
    ("dget", dget),
    ("dset", dset),
    // Input, time and system.
    ("btn", btn),
    ("btnp", btnp),
    ("time", time),
    ("t", time),
    ("stat", stat),
    ("printh", nothing),
    ("menuitem", nothing),
    ("extcmd", extcmd),
    // Other cartridges are not there to load: the call fails.
    ("load", nothing),
    ("reset", reset),
    ("stop", nothing),
    ("run", run),
    // Sound is played by the host's synthesizer.
    ("sfx", sfx),
    ("music", music),
];

/// Whether PICO-8 itself has a function called `name`.
pub(crate) fn is_native(name: &str) -> bool {
    name == "all" || NATIVES.iter().any(|&(native, _)| native == name)
}

pub fn register(vm: &mut Vm) {
    for &(name, function) in NATIVES {
        vm.register(name, function);
    }
    // Glyphs are variables: the buttons, and fill patterns.
    let glyphs = [
        (0x8b, Fix::from_int(0)),
        (0x91, Fix::from_int(1)),
        (0x94, Fix::from_int(2)),
        (0x83, Fix::from_int(3)),
        (0x8e, Fix::from_int(4)),
        (0x97, Fix::from_int(5)),
        (0x81, Fix(0x5a5a_8000)),
        (0x84, Fix(0x7d7d_8000)),
    ];
    for (glyph, value) in glyphs {
        vm.set_global(&[glyph], Value::Num(value));
    }
}

/// `run([text])`: start the cart again, with `text` in `stat(6)`. The error
/// unwinds to `Player::frame`.
fn run(vm: &mut Vm, args: Args) -> Result<usize> {
    let mut parameter = Vec::new();
    append_string(&mut parameter, &vm.heap, &vm.arg(args, 0));
    vm.parameter = parameter;
    vm.restart = true;
    Err(vm.error("run"))
}

fn extcmd(vm: &mut Vm, args: Args) -> Result<usize> {
    if matches!(vm.arg_ref(args, 0), Some(Value::Str(s)) if vm.heap.string(*s) == b"reset") {
        return run(vm, Args { base: args.base, len: 0 });
    }
    Ok(0)
}

fn reset(vm: &mut Vm, _: Args) -> Result<usize> {
    vm.machine.reset_draw_state();
    Ok(0)
}

fn flip(vm: &mut Vm, _: Args) -> Result<usize> {
    vm.request_flip();
    Ok(0)
}

fn nothing(_: &mut Vm, _: Args) -> Result<usize> {
    Ok(0)
}

fn bool_arg(vm: &Vm, args: Args, i: usize) -> bool {
    vm.arg(args, i).truthy()
}

// ---- Tables -------------------------------------------------------------------

/// `add(t, v, [i])`: append or insert; returns `v`.
fn add(vm: &mut Vm, args: Args) -> Result<usize> {
    let Some(t) = vm.table_arg(args, 0) else { return Ok(0) };
    let value = vm.arg(args, 1);
    match vm.opt_int(args, 2) {
        Some(index) => vm.heap.table_mut(t).insert(index.max(1) as usize, value.clone()),
        None => {
            let table = vm.heap.table_mut(t);
            let next = table.len() as i32 + 1;
            table.set(Value::num(next), value.clone());
        }
    }
    vm.ret(value)
}

/// `del(t, v)`: remove the first item equal to `v`; returns it.
fn del(vm: &mut Vm, args: Args) -> Result<usize> {
    let Some(t) = vm.table_arg(args, 0) else { return Ok(0) };
    let value = vm.arg(args, 1);
    let table = vm.heap.table_mut(t);
    match table.array.iter().position(|v| v.raw_eq(&value)) {
        Some(i) => {
            let removed = table.remove(i + 1);
            vm.ret(removed)
        }
        None => Ok(0),
    }
}

fn deli(vm: &mut Vm, args: Args) -> Result<usize> {
    let Some(t) = vm.table_arg(args, 0) else { return Ok(0) };
    let index = vm.opt_int(args, 1).map_or(vm.heap.table(t).len(), |i| i.max(0) as usize);
    let removed = vm.heap.table_mut(t).remove(index);
    vm.ret(removed)
}

fn count(vm: &mut Vm, args: Args) -> Result<usize> {
    let Some(t) = vm.table_arg(args, 0) else { return vm.ret(Value::num(0)) };
    let table = vm.heap.table(t);
    let n = match vm.arg_ref(args, 1) {
        Some(value) if !matches!(value, Value::Nil) => table.array.iter().filter(|v| v.raw_eq(value)).count(),
        _ => table.array.iter().filter(|v| !matches!(v, Value::Nil)).count(),
    };
    vm.ret(Value::num(n as i32))
}

/// `foreach(t, f)`: like `for v in all(t) do f(v) end`.
fn foreach(vm: &mut Vm, args: Args) -> Result<usize> {
    let Some(t) = vm.table_arg(args, 0) else { return Ok(0) };
    let function = vm.arg(args, 1);
    let (mut i, mut last) = (1usize, Value::Nil);
    loop {
        let table = vm.heap.table(t);
        if table.get_int(i as i32).raw_eq(&last) {
            i += 1;
        }
        while matches!(table.get_int(i as i32), Value::Nil) && i <= table.len() {
            i += 1;
        }
        let item = table.get_int(i as i32);
        if matches!(item, Value::Nil) {
            return Ok(0);
        }
        last = item.clone();
        let base = vm.stack_len();
        vm.call_function(function.clone(), &[item])?;
        vm.truncate(base);
    }
}

fn pairs(vm: &mut Vm, args: Args) -> Result<usize> {
    let t = vm.arg(args, 0);
    let handler = vm.metamethod(&t, b"__pairs");
    if !matches!(handler, Value::Nil) {
        let base = vm.stack_len();
        let count = vm.call_function(handler, &[t])?;
        let results: Vec<Value> = (0..3.min(count)).map(|i| vm.stack_value(base + i)).collect();
        vm.truncate(base);
        for value in results {
            vm.push(value);
        }
        return Ok(3.min(count));
    }
    vm.push(Value::Native(next));
    vm.push(t);
    vm.push(Value::Nil);
    Ok(3)
}

fn next(vm: &mut Vm, args: Args) -> Result<usize> {
    let Some(t) = vm.table_arg(args, 0) else { return Err(vm.error("bad argument #1 to 'next' (table expected)")) };
    let key = vm.arg(args, 1);
    match vm.heap.table(t).next(&key) {
        Some((Value::Nil, _)) => vm.ret(Value::Nil),
        Some((key, value)) => {
            vm.push(key);
            vm.push(value);
            Ok(2)
        }
        None => Err(vm.error("invalid key to 'next'")),
    }
}

fn ipairs(vm: &mut Vm, args: Args) -> Result<usize> {
    let t = vm.arg(args, 0);
    vm.push(Value::Native(inext));
    vm.push(t);
    vm.push(Value::num(0));
    Ok(3)
}

fn inext(vm: &mut Vm, args: Args) -> Result<usize> {
    let t = vm.arg(args, 0);
    let i = vm.int(args, 1) + 1;
    let value = vm.index(&t, &Value::num(i))?;
    if matches!(value, Value::Nil) {
        return vm.ret(Value::Nil);
    }
    vm.push(Value::num(i));
    vm.push(value);
    Ok(2)
}

fn select(vm: &mut Vm, args: Args) -> Result<usize> {
    let rest = args.len.saturating_sub(1);
    if matches!(vm.arg_ref(args, 0), Some(Value::Str(s)) if vm.heap.string(*s) == b"#") {
        return vm.ret(Value::num(rest as i32));
    }
    let n = vm.int(args, 0);
    let start = if n < 0 { (rest as i32 + n).max(0) as usize } else { (n.max(1) - 1) as usize };
    for i in start..rest {
        let value = vm.arg(args, i + 1);
        vm.push(value);
    }
    Ok(rest.saturating_sub(start))
}

fn unpack(vm: &mut Vm, args: Args) -> Result<usize> {
    let Some(t) = vm.table_arg(args, 0) else { return Ok(0) };
    let first = vm.opt_int(args, 1).unwrap_or(1);
    let last = vm.opt_int(args, 2).unwrap_or(vm.heap.table(t).len() as i32);
    let mut count = 0;
    for i in first..=last.min(first + 4096) {
        let value = vm.heap.table(t).get_int(i);
        vm.push(value);
        count += 1;
    }
    Ok(count)
}

fn pack(vm: &mut Vm, args: Args) -> Result<usize> {
    let id = vm.heap.table_with_capacity(args.len, 1);
    for i in 0..args.len {
        let value = vm.arg(args, i);
        vm.heap.table_mut(id).set(Value::num(i as i32 + 1), value);
    }
    let n = vm.heap.text(b"n");
    vm.heap.table_mut(id).set(n, Value::num(args.len as i32));
    vm.ret(Value::Table(id))
}

fn setmetatable(vm: &mut Vm, args: Args) -> Result<usize> {
    let Some(t) = vm.table_arg(args, 0) else { return Err(vm.error("bad argument #1 to 'setmetatable' (table expected)")) };
    vm.heap.table_mut(t).meta = vm.table_arg(args, 1);
    vm.ret(Value::Table(t))
}

fn getmetatable(vm: &mut Vm, args: Args) -> Result<usize> {
    let meta = vm.table_arg(args, 0).and_then(|t| vm.heap.table(t).meta);
    vm.ret(meta.map_or(Value::Nil, Value::Table))
}

fn rawget(vm: &mut Vm, args: Args) -> Result<usize> {
    let value = vm.table_arg(args, 0).map_or(Value::Nil, |t| vm.heap.table(t).get(&vm.arg(args, 1)));
    vm.ret(value)
}

fn rawset(vm: &mut Vm, args: Args) -> Result<usize> {
    if let Some(t) = vm.table_arg(args, 0) {
        let (key, value) = (vm.arg(args, 1), vm.arg(args, 2));
        if !matches!(key, Value::Nil) {
            vm.heap.table_mut(t).set(key, value);
        }
        return vm.ret(Value::Table(t));
    }
    Ok(0)
}

fn rawequal(vm: &mut Vm, args: Args) -> Result<usize> {
    let equal = vm.arg(args, 0).raw_eq(&vm.arg(args, 1));
    vm.ret(Value::Bool(equal))
}

fn rawlen(vm: &mut Vm, args: Args) -> Result<usize> {
    let len = match vm.arg(args, 0) {
        Value::Table(t) => vm.heap.table(t).len(),
        Value::Str(s) => vm.heap.string(s).len(),
        _ => 0,
    };
    vm.ret(Value::num(len as i32))
}

fn type_of(vm: &mut Vm, args: Args) -> Result<usize> {
    let name = vm.arg(args, 0).type_name();
    vm.ret_text(name.as_bytes())
}

fn assert(vm: &mut Vm, args: Args) -> Result<usize> {
    if !vm.arg(args, 0).truthy() {
        let mut message = Vec::new();
        if !append_string(&mut message, &vm.heap, &vm.arg(args, 1)) {
            message.extend_from_slice(b"assertion failed!");
        }
        return Err(vm.error(String::from_utf8_lossy(&message)));
    }
    for i in 0..args.len {
        let value = vm.arg(args, i);
        vm.push(value);
    }
    Ok(args.len)
}

// ---- Coroutines -------------------------------------------------------------

fn cocreate(vm: &mut Vm, args: Args) -> Result<usize> {
    let function = vm.arg(args, 0);
    if !matches!(function, Value::Function(_) | Value::Native(_)) {
        return Err(vm.error("bad argument #1 to 'cocreate' (function expected)"));
    }
    let coroutine = vm.new_coroutine(function);
    vm.ret(coroutine)
}

/// `coresume(co, ...)`: true and what it yielded or returned, or false
/// and its error.
fn coresume(vm: &mut Vm, args: Args) -> Result<usize> {
    let Value::Thread(id) = vm.arg(args, 0) else {
        return Err(vm.error("bad argument #1 to 'coresume' (coroutine expected)"));
    };
    let values: Vec<Value> = (1..args.len).map(|i| vm.arg(args, i)).collect();
    match vm.resume(id, values) {
        Ok(values) => {
            let count = values.len();
            vm.push(Value::Bool(true));
            for value in values {
                vm.push(value);
            }
            Ok(count + 1)
        }
        Err(message) => {
            vm.push(Value::Bool(false));
            let message = vm.heap.text(message.as_bytes());
            vm.push(message);
            Ok(2)
        }
    }
}

fn costatus(vm: &mut Vm, args: Args) -> Result<usize> {
    let Value::Thread(id) = vm.arg(args, 0) else { return Ok(0) };
    let name: &[u8] = match vm.coroutine_status(id) {
        Status::Suspended => b"suspended",
        Status::Running => b"running",
        Status::Normal => b"normal",
        Status::Dead => b"dead",
    };
    vm.ret_text(name)
}

/// `yield(...)`: its arguments go to the resumer once this returns to the
/// coroutine's loop.
fn yield_(vm: &mut Vm, args: Args) -> Result<usize> {
    vm.request_yield()?;
    for i in 0..args.len {
        let value = vm.arg(args, i);
        vm.push(value);
    }
    Ok(args.len)
}

// ---- Strings --------------------------------------------------------------------

/// The text `tostr` gives for any value.
pub fn to_text(vm: &Vm, value: &Value, hex: bool) -> Vec<u8> {
    let mut text = Vec::new();
    match value {
        Value::Num(n) if hex => {
            let raw = n.0 as u32;
            text.extend_from_slice(alloc::format!("0x{:04x}.{:04x}", raw >> 16, raw & 0xffff).as_bytes());
        }
        Value::Nil => text.extend_from_slice(b"[nil]"),
        Value::Bool(b) => text.extend_from_slice(if *b { b"true" } else { b"false" }),
        Value::Table(t) => text.extend_from_slice(alloc::format!("[table {:?}]", t).as_bytes()),
        Value::Function(_) | Value::Native(_) => text.extend_from_slice(b"[function]"),
        other => {
            append_string(&mut text, &vm.heap, other);
        }
    }
    text
}

fn tostr(vm: &mut Vm, args: Args) -> Result<usize> {
    let value = vm.arg(args, 0);
    let handler = vm.metamethod(&value, b"__tostring");
    if !matches!(handler, Value::Nil) {
        let text = vm.call_one(handler, &[value])?;
        return vm.ret(text);
    }
    if args.len == 0 {
        return vm.ret_text(b"");
    }
    let text = to_text(vm, &value, bool_arg(vm, args, 1));
    vm.ret_text(&text)
}

fn tonum(vm: &mut Vm, args: Args) -> Result<usize> {
    let value = match vm.arg(args, 0) {
        Value::Bool(b) => Value::num(i32::from(b)),
        other => to_number(&vm.heap, &other).map_or(Value::Nil, Value::Num),
    };
    if matches!(value, Value::Nil) {
        return Ok(0);
    }
    vm.ret(value)
}

/// `sub(s, i, j)`: 1-based, inclusive, negative counting from the end.
fn sub(vm: &mut Vm, args: Args) -> Result<usize> {
    let mut digits = Vec::new();
    let text = match vm.arg(args, 0) {
        Value::Str(s) => vm.heap.string(s),
        number @ Value::Num(_) => {
            append_string(&mut digits, &vm.heap, &number);
            &digits
        }
        _ => return Ok(0),
    };
    let len = text.len() as i32;
    let position = |i: i32| if i < 0 { (len + i + 1).max(1) } else { i.max(1) };
    let start = position(vm.opt_int(args, 1).unwrap_or(1));
    let end = match vm.arg_ref(args, 2) {
        Some(Value::Num(n)) => position(n.floor()).min(len),
        // A non-number end (as in `sub(s, i, true)`) is the start.
        Some(Value::Bool(_)) => start,
        _ => len,
    };
    let slice = if start > end { &[][..] } else { &text[(start - 1) as usize..end as usize] };
    let slice = slice.to_vec();
    vm.ret_text(&slice)
}

fn chr(vm: &mut Vm, args: Args) -> Result<usize> {
    let bytes: Vec<u8> = (0..args.len.max(1)).map(|i| vm.int(args, i) as u8).collect();
    vm.ret_text(&bytes)
}

fn ord(vm: &mut Vm, args: Args) -> Result<usize> {
    let Value::Str(id) = vm.arg(args, 0) else { return Ok(0) };
    let start = vm.opt_int(args, 1).unwrap_or(1);
    let count = vm.opt_int(args, 2).unwrap_or(1).max(0);
    let mut pushed = 0;
    for i in start..start + count {
        let value = usize::try_from(i - 1).ok().and_then(|i| vm.heap.string(id).get(i)).map_or(Value::Nil, |&c| Value::num(i32::from(c)));
        vm.push(value);
        pushed += 1;
    }
    Ok(pushed)
}

/// `split(s, [sep], [convert])`: a separator string or a field width.
fn split(vm: &mut Vm, args: Args) -> Result<usize> {
    let Value::Str(text) = vm.arg(args, 0) else { return Ok(0) };
    let text = vm.heap.string(text).to_vec();
    let convert = !matches!(vm.arg_ref(args, 2), Some(Value::Bool(false)));
    let parts: Vec<&[u8]> = match vm.arg(args, 1) {
        Value::Num(n) => text.chunks(n.floor().max(1) as usize).collect(),
        Value::Str(sep) if vm.heap.string(sep).is_empty() => text.chunks(1).collect(),
        Value::Str(sep) => split_on(&text, vm.heap.string(sep)),
        _ => split_on(&text, b","),
    };
    let id = vm.heap.table_with_capacity(parts.len(), 0);
    for (i, part) in parts.iter().enumerate() {
        let number = if convert { core::str::from_utf8(part).ok().and_then(Fix::parse) } else { None };
        let value = number.map_or_else(|| vm.heap.text(part), Value::Num);
        vm.heap.table_mut(id).set(Value::num(i as i32 + 1), value);
    }
    vm.ret(Value::Table(id))
}

fn split_on<'a>(text: &'a [u8], separator: &[u8]) -> Vec<&'a [u8]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i + separator.len() <= text.len() {
        if text[i..].starts_with(separator) {
            parts.push(&text[start..i]);
            i += separator.len();
            start = i;
        } else {
            i += 1;
        }
    }
    parts.push(&text[start..]);
    parts
}

// ---- Math -------------------------------------------------------------------------

fn flr(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.num(args, 0);
    vm.ret(Value::num(n.floor()))
}

fn ceil(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.num(args, 0);
    vm.ret(Value::num(n.ceil()))
}

fn abs(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.num(args, 0);
    vm.ret_num(Fix(n.0.wrapping_abs()))
}

fn sgn(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.num(args, 0);
    vm.ret(Value::num(if n.0 < 0 { -1 } else { 1 }))
}

fn min(vm: &mut Vm, args: Args) -> Result<usize> {
    let (a, b) = (vm.num(args, 0), vm.num(args, 1));
    vm.ret_num(a.min(b))
}

fn max(vm: &mut Vm, args: Args) -> Result<usize> {
    let (a, b) = (vm.num(args, 0), vm.num(args, 1));
    vm.ret_num(a.max(b))
}

fn mid(vm: &mut Vm, args: Args) -> Result<usize> {
    let (a, b, c) = (vm.num(args, 0), vm.num(args, 1), vm.num(args, 2));
    vm.ret_num(a.max(b).min(a.min(b).max(c)))
}

/// Square root of a 16.16 number: the integer root of `raw << 16`.
fn sqrt(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.num(args, 0);
    if n.0 <= 0 {
        return vm.ret_num(Fix::ZERO);
    }
    vm.ret_num(Fix(((n.0 as u64) << 16).isqrt() as i32))
}

/// PICO-8 angles are turns, and `sin` is inverted for screen space.
fn turn_sin(turns: Fix) -> Fix {
    // Fraction of a turn as 0..1, then a polynomial for sin(2πx).
    let x = (turns.0 & 0xffff) as f32 / 65536.0;
    let value = sin_turns(x);
    Fix((value * 65536.0) as i32)
}

/// sin(2πx) for x in [0, 1).
fn sin_turns(x: f32) -> f32 {
    // Reduce to [-0.25, 0.25] around 0 or 0.5, then an odd polynomial.
    let x = if x < 0.25 {
        x
    } else if x < 0.75 {
        0.5 - x
    } else {
        x - 1.0
    };
    let t = x * core::f32::consts::TAU;
    let t2 = t * t;
    t * (1.0 - t2 / 6.0 * (1.0 - t2 / 20.0 * (1.0 - t2 / 42.0 * (1.0 - t2 / 72.0))))
}

fn sin(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.num(args, 0);
    vm.ret_num(turn_sin(n).neg())
}

fn cos(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.num(args, 0);
    vm.ret_num(turn_sin(n.add(Fix(0x4000))))
}

/// `atan2(dx, dy)`: turns in [0, 1), with y pointing down.
fn atan2(vm: &mut Vm, args: Args) -> Result<usize> {
    let (dx, dy) = (vm.num(args, 0).to_f64() as f32, vm.num(args, 1).to_f64() as f32);
    if dx == 0.0 && dy == 0.0 {
        return vm.ret_num(Fix(0x4000));
    }
    let angle = atan2_f32(-dy, dx) / core::f32::consts::TAU;
    let turns = if angle < 0.0 { angle + 1.0 } else { angle };
    vm.ret_num(Fix((turns * 65536.0) as i32 & 0xffff))
}

fn atan2_f32(y: f32, x: f32) -> f32 {
    use core::f32::consts::{FRAC_PI_2, PI};
    let (ax, ay) = (x.abs(), y.abs());
    let (small, large) = if ax > ay { (ay, ax) } else { (ax, ay) };
    let a = small / large;
    let s = a * a;
    // atan on [0, 1], max error about 1e-5 rad.
    let mut r = ((-0.046_496_47 * s + 0.159_314_22) * s - 0.327_622_76) * s * a + a;
    if ay > ax {
        r = FRAC_PI_2 - r;
    }
    if x < 0.0 {
        r = PI - r;
    }
    if y < 0.0 { -r } else { r }
}

/// `rnd(x)`: a number in [0, x), or a random item of a table.
fn rnd(vm: &mut Vm, args: Args) -> Result<usize> {
    if let Some(t) = vm.table_arg(args, 0) {
        let len = vm.heap.table(t).len() as i32;
        if len == 0 {
            return Ok(0);
        }
        let index = vm.machine.rnd(Fix::from_int(len)).floor() + 1;
        let value = vm.heap.table(t).get_int(index);
        return vm.ret(value);
    }
    let limit = vm.opt_num(args, 0).unwrap_or(Fix::ONE);
    let n = vm.machine.rnd(limit);
    vm.ret_num(n)
}

fn srand(vm: &mut Vm, args: Args) -> Result<usize> {
    let seed = vm.num(args, 0);
    vm.machine.srand(seed);
    Ok(0)
}

fn bitwise(vm: &mut Vm, args: Args, op: fn(i32, i32) -> i32) -> Result<usize> {
    let (a, b) = (vm.num(args, 0), vm.num(args, 1));
    vm.ret_num(Fix(op(a.0, b.0)))
}

fn band(vm: &mut Vm, args: Args) -> Result<usize> {
    bitwise(vm, args, |a, b| a & b)
}

fn bor(vm: &mut Vm, args: Args) -> Result<usize> {
    bitwise(vm, args, |a, b| a | b)
}

fn bxor(vm: &mut Vm, args: Args) -> Result<usize> {
    bitwise(vm, args, |a, b| a ^ b)
}

fn bnot(vm: &mut Vm, args: Args) -> Result<usize> {
    let a = vm.num(args, 0);
    vm.ret_num(Fix(!a.0))
}

fn shift(vm: &mut Vm, args: Args, op: fn(i32, i32) -> i32) -> Result<usize> {
    let (a, n) = (vm.num(args, 0), vm.int(args, 1));
    vm.ret_num(Fix(op(a.0, n)))
}

fn shl(vm: &mut Vm, args: Args) -> Result<usize> {
    shift(vm, args, shift_left)
}

fn shr(vm: &mut Vm, args: Args) -> Result<usize> {
    shift(vm, args, shift_right)
}

fn lshr(vm: &mut Vm, args: Args) -> Result<usize> {
    shift(vm, args, logical_shift_right)
}

fn rotl(vm: &mut Vm, args: Args) -> Result<usize> {
    shift(vm, args, |a, n| a.rotate_left(n as u32 & 31))
}

fn rotr(vm: &mut Vm, args: Args) -> Result<usize> {
    shift(vm, args, |a, n| a.rotate_right(n as u32 & 31))
}

// ---- Graphics -----------------------------------------------------------------------

fn cls(vm: &mut Vm, args: Args) -> Result<usize> {
    let color = vm.int(args, 0) as u8;
    vm.machine.cls(color);
    Ok(0)
}

fn pset(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x, y) = (vm.int(args, 0), vm.int(args, 1));
    let color = vm.machine.shape_color(vm.opt_int(args, 2));
    vm.machine.pset(x, y, color);
    Ok(0)
}

fn pget(vm: &mut Vm, args: Args) -> Result<usize> {
    let color = vm.machine.pget(vm.int(args, 0), vm.int(args, 1));
    vm.ret(Value::num(i32::from(color)))
}

fn sget(vm: &mut Vm, args: Args) -> Result<usize> {
    let color = vm.machine.sget(vm.int(args, 0), vm.int(args, 1));
    vm.ret(Value::num(i32::from(color)))
}

fn sset(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x, y) = (vm.int(args, 0), vm.int(args, 1));
    let color = vm.machine.shape_color(vm.opt_int(args, 2));
    vm.machine.sset(x, y, color);
    Ok(0)
}

fn fget(vm: &mut Vm, args: Args) -> Result<usize> {
    let flags = vm.machine.fget(vm.int(args, 0));
    match vm.opt_int(args, 1) {
        Some(bit) => vm.ret(Value::Bool(flags >> (bit & 7) & 1 != 0)),
        None => vm.ret(Value::num(i32::from(flags))),
    }
}

fn fset(vm: &mut Vm, args: Args) -> Result<usize> {
    let sprite = vm.int(args, 0);
    if args.len >= 3 {
        let (bit, value) = (vm.int(args, 1), bool_arg(vm, args, 2));
        vm.machine.fset(sprite, Some(bit), value);
    } else {
        let flags = vm.int(args, 1) as u8;
        vm.machine.mem[0x3000 + (sprite as usize & 255)] = flags;
    }
    Ok(0)
}

fn mget(vm: &mut Vm, args: Args) -> Result<usize> {
    let tile = vm.machine.mget(vm.int(args, 0), vm.int(args, 1));
    vm.ret(Value::num(i32::from(tile)))
}

fn mset(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x, y, tile) = (vm.int(args, 0), vm.int(args, 1), vm.int(args, 2));
    vm.machine.mset(x, y, tile as u8);
    Ok(0)
}

fn line(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x0, y0, x1, y1) = (vm.int(args, 0), vm.int(args, 1), vm.int(args, 2), vm.int(args, 3));
    let color = vm.machine.shape_color(vm.opt_int(args, 4));
    vm.machine.line(x0, y0, x1, y1, color);
    Ok(0)
}

fn rect_args(vm: &mut Vm, args: Args) -> (i32, i32, i32, i32, u8) {
    let (x0, y0, x1, y1) = (vm.int(args, 0), vm.int(args, 1), vm.int(args, 2), vm.int(args, 3));
    let color = vm.machine.shape_color(vm.opt_int(args, 4));
    (x0, y0, x1, y1, color)
}

fn rect(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x0, y0, x1, y1, color) = rect_args(vm, args);
    vm.machine.rect(x0, y0, x1, y1, color);
    Ok(0)
}

fn rectfill(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x0, y0, x1, y1, color) = rect_args(vm, args);
    vm.machine.rectfill(x0, y0, x1, y1, color);
    Ok(0)
}

/// `rrect(x, y, w, h, [r], [color])`
fn rounded(vm: &mut Vm, args: Args, fill: bool) -> Result<usize> {
    let (x, y, w, h) = (vm.int(args, 0), vm.int(args, 1), vm.int(args, 2), vm.int(args, 3));
    let radius = vm.int(args, 4);
    let color = vm.machine.shape_color(vm.opt_int(args, 5));
    vm.machine.rrect(x, y, w, h, radius, color, fill);
    Ok(0)
}

fn rrect(vm: &mut Vm, args: Args) -> Result<usize> {
    rounded(vm, args, false)
}

fn rrectfill(vm: &mut Vm, args: Args) -> Result<usize> {
    rounded(vm, args, true)
}

/// `tline(x0, y0, x1, y1, mx, my, [mdx, mdy], [layers])`
fn tline(vm: &mut Vm, args: Args) -> Result<usize> {
    let line = (vm.int(args, 0), vm.int(args, 1), vm.int(args, 2), vm.int(args, 3));
    let start = (vm.num(args, 4), vm.num(args, 5));
    let step = (vm.opt_num(args, 6).unwrap_or(Fix(0x2000)), vm.num(args, 7));
    let layers = vm.int(args, 8) as u8;
    vm.machine.tline(line, start, step, layers);
    Ok(0)
}

fn oval(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x0, y0, x1, y1, color) = rect_args(vm, args);
    vm.machine.oval(x0, y0, x1, y1, color, false);
    Ok(0)
}

fn ovalfill(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x0, y0, x1, y1, color) = rect_args(vm, args);
    vm.machine.oval(x0, y0, x1, y1, color, true);
    Ok(0)
}

fn circle(vm: &mut Vm, args: Args, fill: bool) -> Result<usize> {
    let (x, y) = (vm.int(args, 0), vm.int(args, 1));
    let r = vm.opt_int(args, 2).unwrap_or(4);
    let color = vm.machine.shape_color(vm.opt_int(args, 3));
    vm.machine.circ(x, y, r, color, fill);
    Ok(0)
}

fn circ(vm: &mut Vm, args: Args) -> Result<usize> {
    circle(vm, args, false)
}

fn circfill(vm: &mut Vm, args: Args) -> Result<usize> {
    circle(vm, args, true)
}

fn spr(vm: &mut Vm, args: Args) -> Result<usize> {
    let (n, x, y) = (vm.int(args, 0), vm.int(args, 1), vm.int(args, 2));
    let w = vm.opt_num(args, 3).unwrap_or(Fix::ONE);
    let h = vm.opt_num(args, 4).unwrap_or(Fix::ONE);
    let (flip_x, flip_y) = (bool_arg(vm, args, 5), bool_arg(vm, args, 6));
    vm.machine.spr(n, x, y, w, h, flip_x, flip_y);
    Ok(0)
}

fn sspr(vm: &mut Vm, args: Args) -> Result<usize> {
    let (sx, sy, sw, sh) = (vm.int(args, 0), vm.int(args, 1), vm.int(args, 2), vm.int(args, 3));
    let (dx, dy) = (vm.int(args, 4), vm.int(args, 5));
    let dw = vm.opt_int(args, 6).unwrap_or(sw);
    let dh = vm.opt_int(args, 7).unwrap_or(sh);
    let (flip_x, flip_y) = (bool_arg(vm, args, 8), bool_arg(vm, args, 9));
    vm.machine.sspr(sx, sy, sw, sh, dx, dy, dw, dh, flip_x, flip_y);
    Ok(0)
}

fn map(vm: &mut Vm, args: Args) -> Result<usize> {
    let (cx, cy) = (vm.int(args, 0), vm.int(args, 1));
    let (sx, sy) = (vm.int(args, 2), vm.int(args, 3));
    let w = vm.opt_int(args, 4).unwrap_or(128);
    let h = vm.opt_int(args, 5).unwrap_or(32);
    let layers = vm.int(args, 6) as u8;
    vm.machine.map(cx, cy, sx, sy, w, h, layers);
    Ok(0)
}

/// `print(text, [x, y], [color])` or `print(text, [color])`.
fn print(vm: &mut Vm, args: Args) -> Result<usize> {
    let value = vm.arg(args, 0);
    let text = match &value {
        Value::Str(s) => vm.heap.string(*s).to_vec(),
        other => to_text(vm, other, false),
    };
    if args.len >= 3 && !matches!(vm.arg(args, 1), Value::Nil) {
        let (x, y) = (vm.int(args, 1), vm.int(args, 2));
        let color = vm.machine.shape_color(vm.opt_int(args, 3));
        let printed = vm.machine.print(&text, x, y, color);
        let (cx, cy) = vm.machine.camera();
        vm.machine.set_cursor(printed.cursor.0 - cx, printed.cursor.1 - cy);
        return vm.ret(Value::num(printed.right));
    }
    let color = vm.machine.shape_color(if args.len == 2 { vm.opt_int(args, 1) } else { None });
    let right = vm.machine.print_cursor(&text, color);
    vm.ret(Value::num(right))
}

fn cursor(vm: &mut Vm, args: Args) -> Result<usize> {
    let (x, y) = (vm.int(args, 0), vm.int(args, 1));
    vm.machine.set_cursor(x, y);
    if let Some(color) = vm.opt_int(args, 2) {
        vm.machine.set_pen(color as u8);
    }
    Ok(0)
}

fn color(vm: &mut Vm, args: Args) -> Result<usize> {
    let previous = vm.machine.pen();
    vm.machine.set_pen(vm.opt_int(args, 0).unwrap_or(6) as u8);
    vm.ret(Value::num(i32::from(previous)))
}

fn camera(vm: &mut Vm, args: Args) -> Result<usize> {
    let (px, py) = vm.machine.camera();
    vm.machine.set_camera(vm.int(args, 0), vm.int(args, 1));
    vm.push(Value::num(px));
    vm.push(Value::num(py));
    Ok(2)
}

fn clip(vm: &mut Vm, args: Args) -> Result<usize> {
    let rect = (args.len >= 4).then(|| (vm.int(args, 0), vm.int(args, 1), vm.int(args, 2), vm.int(args, 3)));
    vm.machine.clip(rect);
    Ok(0)
}

/// `pal()`, `pal(c0, c1, [p])` or `pal(table, [p])`.
fn pal(vm: &mut Vm, args: Args) -> Result<usize> {
    if args.len == 0 {
        vm.machine.pal_reset();
        return Ok(0);
    }
    if let Some(t) = vm.table_arg(args, 0) {
        let screen = vm.int(args, 1) == 1;
        let mut key = Value::Nil;
        while let Some((k, v)) = vm.heap.table(t).next(&key) {
            if matches!(k, Value::Nil) {
                break;
            }
            if let (Some(from), Some(to)) = (to_number(&vm.heap, &k), to_number(&vm.heap, &v)) {
                vm.machine.pal(from.floor() as usize, to.floor() as u8, screen);
            }
            key = k;
        }
        return Ok(0);
    }
    let (from, to) = (vm.int(args, 0), vm.int(args, 1));
    vm.machine.pal(from as usize, to as u8, vm.int(args, 2) == 1);
    Ok(0)
}

/// `palt()`, `palt(c, t)`, or `palt(bits)` for all sixteen at once.
fn palt(vm: &mut Vm, args: Args) -> Result<usize> {
    match args.len {
        0 => vm.machine.palt_reset(),
        1 => {
            let bits = vm.int(args, 0);
            for c in 0..16 {
                vm.machine.palt(c, bits >> (15 - c) & 1 != 0);
            }
        }
        _ => {
            let color = vm.int(args, 0) as usize;
            let transparent = bool_arg(vm, args, 1);
            vm.machine.palt(color, transparent);
        }
    }
    Ok(0)
}

fn fillp(vm: &mut Vm, args: Args) -> Result<usize> {
    let pattern = vm.num(args, 0);
    vm.machine.fillp(pattern);
    Ok(0)
}

// ---- Memory -----------------------------------------------------------------------

fn address(vm: &Vm, args: Args, i: usize) -> u32 {
    vm.int(args, i) as u32
}

fn peek(vm: &mut Vm, args: Args) -> Result<usize> {
    let (start, count) = (address(vm, args, 0), vm.opt_int(args, 1).unwrap_or(1).clamp(0, 8192));
    for i in 0..count as u32 {
        let byte = vm.machine.peek(start.wrapping_add(i));
        vm.push(Value::num(i32::from(byte)));
    }
    Ok(count as usize)
}

fn peek2(vm: &mut Vm, args: Args) -> Result<usize> {
    let value = vm.machine.peek2(address(vm, args, 0)) as i16;
    vm.ret(Value::num(i32::from(value)))
}

fn peek4(vm: &mut Vm, args: Args) -> Result<usize> {
    let value = vm.machine.peek4(address(vm, args, 0));
    vm.ret_num(Fix(value as i32))
}

fn poke(vm: &mut Vm, args: Args) -> Result<usize> {
    let start = address(vm, args, 0);
    for i in 1..args.len.max(2) {
        let value = vm.int(args, i) as u8;
        vm.machine.poke(start.wrapping_add(i as u32 - 1), value);
    }
    Ok(0)
}

fn poke2(vm: &mut Vm, args: Args) -> Result<usize> {
    let start = address(vm, args, 0);
    for i in 1..args.len.max(2) {
        let value = vm.int(args, i) as u16;
        vm.machine.poke2(start.wrapping_add(2 * (i as u32 - 1)), value);
    }
    Ok(0)
}

fn poke4(vm: &mut Vm, args: Args) -> Result<usize> {
    let start = address(vm, args, 0);
    for i in 1..args.len.max(2) {
        let value = vm.num(args, i).0 as u32;
        vm.machine.poke4(start.wrapping_add(4 * (i as u32 - 1)), value);
    }
    Ok(0)
}

fn memcpy(vm: &mut Vm, args: Args) -> Result<usize> {
    let (to, from, len) = (address(vm, args, 0), address(vm, args, 1), vm.int(args, 2).max(0) as u32);
    vm.machine.memcpy(to, from, len);
    Ok(0)
}

fn memset(vm: &mut Vm, args: Args) -> Result<usize> {
    let (to, value, len) = (address(vm, args, 0), vm.int(args, 1) as u8, vm.int(args, 2).max(0) as u32);
    vm.machine.memset(to, value, len);
    Ok(0)
}

fn reload(vm: &mut Vm, args: Args) -> Result<usize> {
    let (to, from) = (address(vm, args, 0), address(vm, args, 1));
    let len = vm.opt_int(args, 2).unwrap_or(0x4300).max(0) as u32;
    vm.machine.reload(to, from, len);
    Ok(0)
}

fn cartdata(vm: &mut Vm, args: Args) -> Result<usize> {
    let id = match vm.arg(args, 0) {
        Value::Str(s) => String::from_utf8_lossy(vm.heap.string(s)).into_owned(),
        _ => String::new(),
    };
    let already = vm.machine.cart_data_id.is_some();
    vm.machine.cart_data_id = Some(id);
    vm.ret(Value::Bool(already))
}

fn dget(vm: &mut Vm, args: Args) -> Result<usize> {
    let index = vm.int(args, 0);
    let value = if (0..64).contains(&index) { vm.machine.cart_data(index as usize) } else { Fix::ZERO };
    vm.ret_num(value)
}

fn dset(vm: &mut Vm, args: Args) -> Result<usize> {
    let (index, value) = (vm.int(args, 0), vm.num(args, 1));
    if (0..64).contains(&index) {
        vm.machine.set_cart_data(index as usize, value);
    }
    Ok(0)
}

// ---- Input, time, system ----------------------------------------------------------

fn btn(vm: &mut Vm, args: Args) -> Result<usize> {
    if args.len == 0 {
        let bits = vm.machine.btn_bits(false);
        return vm.ret(Value::num(bits));
    }
    let held = vm.machine.btn(vm.opt_int(args, 0), vm.int(args, 1)).unwrap_or(false);
    vm.ret(Value::Bool(held))
}

fn btnp(vm: &mut Vm, args: Args) -> Result<usize> {
    if args.len == 0 {
        let bits = vm.machine.btn_bits(true);
        return vm.ret(Value::num(bits));
    }
    let pressed = vm.machine.btnp(vm.int(args, 0), vm.int(args, 1));
    vm.ret(Value::Bool(pressed))
}

fn time(vm: &mut Vm, _: Args) -> Result<usize> {
    let seconds = Fix::from_int(vm.machine.frames as i32).div(Fix::from_int(vm.machine.fps as i32));
    vm.ret_num(seconds)
}

fn stat(vm: &mut Vm, args: Args) -> Result<usize> {
    let value = match vm.int(args, 0) {
        // Memory in use (KB) and CPU: report modest numbers.
        0 => Fix::from_int(vm.heap.live() as i32 / 16),
        1 | 2 => Fix(0x4000),
        7 | 8 => Fix::from_int(vm.machine.fps as i32),
        16..=19 => vm.machine.audio.channel_sfx(vm.int(args, 0) as usize - 16),
        20..=23 => vm.machine.audio.channel_note(vm.int(args, 0) as usize - 20),
        24 => vm.machine.audio.music_pattern(),
        6 => {
            let parameter = core::mem::take(&mut vm.parameter);
            let text = vm.heap.text(&parameter);
            vm.parameter = parameter;
            return vm.ret(text);
        }
        _ => Fix::ZERO,
    };
    vm.ret_num(value)
}

// ---- Sound ------------------------------------------------------------------------

fn sfx(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.int(args, 0);
    let channel = vm.opt_int(args, 1).unwrap_or(-1);
    let offset = vm.int(args, 2);
    let length = vm.opt_int(args, 3).unwrap_or(32);
    vm.machine.audio.sfx(n, channel, offset, length);
    Ok(0)
}

fn music(vm: &mut Vm, args: Args) -> Result<usize> {
    let n = vm.opt_int(args, 0).unwrap_or(0);
    let fade = vm.int(args, 1);
    let mask = vm.opt_int(args, 2).unwrap_or(0);
    let machine = &mut vm.machine;
    machine.audio.music(&machine.mem[..], n, fade, mask);
    Ok(0)
}
