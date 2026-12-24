/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Translates bytecode to RISC-V (the `jit` feature), so that common
//! instructions run without being fetched and decoded.
//!
//! Generated code only does what needs no call and no allocation: numbers,
//! moves, jumps, and reads and writes of fields and items that are where
//! they were found last, and calls and returns between translated functions
//! that have room for their registers and frame. For anything else it returns the instruction's
//! index; the interpreter runs that one and enters generated code again
//! after it. Every instruction leaves its result in the frame's registers,
//! so either can go on where the other stopped, and errors, metamethods,
//! native functions and the collector exist only in the interpreter.
//!
//! Needs 32-bit pointers: the frame, or an i686 host, where the block
//! translator's RISC-V emulator runs the code.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::mem::offset_of;

use kameno_gba::jit::code::CodeMemory;
use kameno_gba::jit::rv::{self, A0, A1, A2, A3, Asm, Cond, Label, T0, T1, T2, T3, T4, T5, T6, ZERO};

use crate::ast::UnOp;
use crate::compile::{Function, MULTI, Op, Reg, Site};
use crate::fix::Fix;
use crate::lexer::BinOp;
use crate::machine::{CAMERA, CLIP, DRAW_PALETTE, FILL_PATTERN, PEN, REGISTERS, SCREEN, SPRITE_FLAGS, TRANSPARENT};
use crate::value::{ABSENT, CellId, FEW_KEYS, Heap, Layout, SPREAD, StrId, Table, TableId, Value, tag};
use crate::vm::Frame;

/// What generated code works with besides the frame's registers.
#[repr(C)]
pub(crate) struct View {
    pub tables: *const u8,
    pub cells: *const u8,
    pub closures: *const u8,
    pub strings: *const u8,
    /// The values of the table of globals (see `Table::places`).
    pub globals: *const Value,
    /// The state of `rnd`.
    pub rng: *mut u32,
    /// `Machine::plain`: 0 if the screen, sheet or map are not where
    /// translated code expects them.
    pub plain: *const u32,
    /// [`SITE`] while another one is looked up.
    pub site: u32,
    pub heap: *mut u8,
    /// Collect when more objects than this were made since the last time.
    pub allocated_max: usize,
    /// The running closure's cells.
    pub upvalues: *const CellId,
    /// The value stack, and where it ends.
    pub stack: *mut Value,
    pub stack_end: *mut Value,
    /// After the values of a call that gave all its results.
    pub top: *mut Value,
    /// The running frame; moves with calls and returns.
    pub frame: *mut Frame,
    /// The frame that only the interpreter returns from.
    pub floor: *mut Frame,
    /// No frame may be made from here on.
    pub frames_end: *mut Frame,
    pub call: NativeCall,
}

/// The call to make when generated code returns with [`CALLS_NATIVE`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct NativeCall {
    /// Where the function is on the stack, before its arguments.
    pub at: *mut Value,
    pub args: u32,
    pub results: u32,
    /// Where to go on after it.
    pub resume: u32,
}

/// Set in what [`Jit::run`] returns: call a native function (see
/// [`NativeCall`]), and go on with the instruction.
pub const CALLS_NATIVE: usize = 1 << 31;

impl Default for View {
    fn default() -> Self {
        use core::ptr::{null, null_mut};
        View {
            tables: null(),
            cells: null(),
            closures: null(),
            strings: null(),
            globals: null(),
            rng: null_mut(),
            plain: null(),
            site: 0,
            heap: null_mut(),
            allocated_max: 0,
            upvalues: null(),
            stack: null_mut(),
            stack_end: null_mut(),
            top: null_mut(),
            frame: null_mut(),
            floor: null_mut(),
            frames_end: null_mut(),
            call: NativeCall { at: null_mut(), args: 0, results: 0, resume: 0 },
        }
    }
}

/// The return address of the shared routines and of calls: x5, which the
/// processor predicts returns through as it does for `ra`.
const LINK: rv::Reg = 5;

const TABLES: i32 = offset_of!(View, tables) as i32;
const CELLS: i32 = offset_of!(View, cells) as i32;
const UPVALUES: i32 = offset_of!(View, upvalues) as i32;
const CLOSURES: i32 = offset_of!(View, closures) as i32;
const GLOBALS: i32 = offset_of!(View, globals) as i32;
const RNG: i32 = offset_of!(View, rng) as i32;
const KEPT_SITE: i32 = offset_of!(View, site) as i32;
const PLAIN: i32 = offset_of!(View, plain) as i32;
const STRINGS: i32 = offset_of!(View, strings) as i32;
const STACK: i32 = offset_of!(View, stack) as i32;
const STACK_END: i32 = offset_of!(View, stack_end) as i32;
const TOP: i32 = offset_of!(View, top) as i32;
const FRAME: i32 = offset_of!(View, frame) as i32;
const HEAP: i32 = offset_of!(View, heap) as i32;
const ALLOCATED_MAX: i32 = offset_of!(View, allocated_max) as i32;
const CALL: usize = offset_of!(View, call);
const FLOOR: i32 = offset_of!(View, floor) as i32;
const FRAMES_END: i32 = offset_of!(View, frames_end) as i32;

/// For the call and return routines: the instruction, how many arguments
/// or results there are, and how many results are wanted.
const PC: rv::Reg = 16;
const COUNT: rv::Reg = 17;
const WANTED: rv::Reg = T5;
/// For the routines that look up a name: address of its [`Site`].
const SITE: rv::Reg = T5;
const SPARE: rv::Reg = 6;

/// Where a key list has a name or number: those that sites have seen before
/// their hints changed, and those that are not in code.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Seen {
    keys: u32,
    key: u32,
    at: u32,
    tag: u32,
}
/// A power of two, at most 2048.
const SEEN: usize = 2048;

/// As many values as wanted.
const ANY: u16 = MULTI - 1;

/// Native functions that have generated code of their own, for this many
/// arguments, and how many values they give.
const QUICK: [(Quick, &str, u16, u16); 35] = [
    (Quick::Flr, "flr", 1, 1),
    (Quick::Ceil, "ceil", 1, 1),
    (Quick::Abs, "abs", 1, 1),
    (Quick::Sgn, "sgn", 1, 1),
    (Quick::Min, "min", 2, 1),
    (Quick::Max, "max", 2, 1),
    (Quick::Mid, "mid", 3, 1),
    (Quick::Band, "band", 2, 1),
    (Quick::Bor, "bor", 2, 1),
    (Quick::Bxor, "bxor", 2, 1),
    (Quick::Mget, "mget", 2, 1),
    (Quick::Fget, "fget", 1, 1),
    (Quick::FgetBit, "fget", 2, 1),
    (Quick::Sget, "sget", 2, 1),
    (Quick::Peek, "peek", 1, 1),
    (Quick::Poke, "poke", 2, 0),
    (Quick::Pal, "pal", 2, 0),
    (Quick::Fillp, "fillp", 1, 0),
    (Quick::FillpOff, "fillp", 0, 0),
    (Quick::Ord, "ord", 1, 1),
    (Quick::OrdAt, "ord", 2, 1),
    (Quick::SetMeta, "setmetatable", 2, 1),
    (Quick::Sub, "sub", 3, 1),
    (Quick::Shl, "shl", 2, 1),
    (Quick::Shr, "shr", 2, 1),
    (Quick::Lshr, "lshr", 2, 1),
    (Quick::Pget, "pget", 2, 1),
    (Quick::Pset, "pset", 3, 0),
    (Quick::Unpack, "unpack", 1, ANY),
    (Quick::Rnd, "rnd", 1, 1),
    (Quick::RndOne, "rnd", 0, 1),
    (Quick::Mset, "mset", 3, 0),
    (Quick::Add, "add", 2, 1),
    (Quick::Rectfill, "rectfill", 5, 0),
    (Quick::RectfillPen, "rectfill", 4, 0),
];

#[derive(Clone, Copy, PartialEq)]
enum Quick {
    Flr,
    Ceil,
    Abs,
    Sgn,
    Min,
    Max,
    Mid,
    Band,
    Bor,
    Bxor,
    Mget,
    Fget,
    FgetBit,
    Sget,
    Peek,
    Poke,
    Pal,
    Fillp,
    Ord,
    OrdAt,
    SetMeta,
    /// Of one character.
    Sub,
    Shl,
    Shr,
    Lshr,
    Pget,
    Pset,
    FillpOff,
    Unpack,
    Rnd,
    /// Below 1.
    RndOne,
    Mset,
    Add,
    Rectfill,
    /// In the color drawn with last.
    RectfillPen,
}

/// Set in an entry whose code relies on what the instructions before it
/// left in the registers (see `Translator::numbers`).
const RELIES: u32 = 1;

/// Generated code: all of it leaf functions of this type, which use only
/// registers the caller does not expect to keep.
#[cfg(target_arch = "riscv32")]
type Entry = unsafe extern "C" fn(*mut Value, *mut View, u32, u32) -> u32;

pub struct Jit {
    code: Box<dyn CodeMemory>,
    used: usize,
    layout: Layout,
    seen: Box<[Seen]>,
    /// The names of [`QUICK`].
    quick: Vec<Option<StrId>>,
    /// Where the shared routines are, once there.
    /// The ids of the strings of one character, never collected.
    characters: Box<[u32]>,
    routines: Option<Routines>,
    #[cfg(target_arch = "x86")]
    emulator: kameno_gba::jit::emu::Emu,
}

impl Jit {
    /// `None` where generated code cannot run.
    pub fn new(code: Box<dyn CodeMemory>) -> Option<Self> {
        if !cfg!(any(target_arch = "riscv32", target_arch = "x86")) {
            return None;
        }
        Some(Jit {
            code,
            used: 0,
            seen: vec![Seen::default(); SEEN].into(),
            quick: Vec::new(),
            characters: vec![0; 256].into(),
            routines: None,
            layout: Layout::find()?,
            #[cfg(target_arch = "x86")]
            emulator: {
                let mut emulator = kameno_gba::jit::emu::Emu::new();
                emulator.map(0, core::ptr::null_mut(), u32::MAX as usize);
                emulator
            },
        })
    }

    /// Translate `function` and those inside it, while there is room.
    pub fn translate(&mut self, function: &Function, heap: &mut Heap, globals: TableId, memory: usize) {
        let start = self.used;
        self.layout.memory = memory as u32;
        self.layout.globals = globals.word() * self.layout.table_size as u32;
        self.quick = QUICK.iter().map(|native| heap.find_string(native.1.as_bytes())).collect();
        if self.routines.is_none() {
            for (byte, id) in (0..=255).zip(self.characters.iter_mut()) {
                *id = heap.pin(&[byte]).word();
            }
            self.routines = self.place_routines(function, heap.table(globals));
        }
        if let Some(routines) = self.routines {
            self.translate_all(function, routines, heap.table(globals));
        }
        if self.used > start {
            self.code.publish(start, self.used - start);
        }
    }

    fn place_routines(&mut self, function: &Function, globals: &Table) -> Option<Routines> {
        let seen = self.seen.as_ptr() as usize as u32;
        let characters = self.characters.as_ptr() as usize as u32;
        let mut place = |emit: &dyn Fn(&mut Translator)| {
            let mut translator = Translator::new(function, &self.layout, Routines::NONE, &[], globals, 0);
            emit(&mut translator);
            let mut words = Vec::new();
            translator.asm.finish(0, &mut words)?;
            let calls: Vec<_> = translator.asm.call_sites().collect();
            let at = Self::place(&mut *self.code, &mut self.used, &words)?;
            let base = self.code.exec_address(at);
            if !rv::relocate(&mut words, &calls, base) {
                return None;
            }
            self.code.write(at, &words);
            Some(base)
        };
        let next = crate::api::native("next")? as usize as u32;
        let next_at = place(&|t| t.next_routine(seen))?;
        let call = place(&|t| t.call_routine(next, next_at))?;
        let mut quick = [0; QUICK.len()];
        for (address, (which, name, _, gives)) in quick.iter_mut().zip(QUICK) {
            let function = crate::api::native(name)? as usize as u32;
            *address = place(&|t| t.quick_routine(which, function, if gives == ANY { 0 } else { i32::from(gives) }, characters, call))?;
        }
        let put = place(&|t| t.put_routine(seen))?;
        Some(Routines {
            named: place(&|t| t.named_routine(seen))?,
            put,
            set_global: place(&|t| t.set_global_routine(put))?,
            equal: place(&|t| t.equal_routine())?,
            table: place(&|t| t.table_routine())?,
            list: place(&|t| t.list_routine())?,
            item: place(&|t| t.item_routine(seen))?,
            put_item: place(&|t| t.put_item_routine(seen))?,
            divide: place(&|t| t.divide_routine())?,
            call,
            give: place(&|t| t.return_routine())?,
            quick,
        })
    }

    fn translate_all(&mut self, function: &Function, routines: Routines, globals: &Table) {
        for inner in &function.functions {
            self.translate_all(inner, routines, globals);
        }
        // Short jumps first; a long function may need the long form.
        let run = |near| Translator::new(function, &self.layout, routines, &self.quick, globals, near).run();
        let Some((mut words, calls, entries)) = run(NEAR).or_else(|| run(0)) else {
            return;
        };
        let Some(at) = Self::place(&mut *self.code, &mut self.used, &words) else {
            return;
        };
        let base = self.code.exec_address(at);
        if !rv::relocate(&mut words, &calls, base) {
            return;
        }
        self.code.write(at, &words);
        let entries = entries.into_iter().map(|entry| if entry == 0 { 0 } else { base + (entry - ENTRY_BIAS) });
        let _ = function.entries.set(entries.collect());
        if function.plain {
            function.start.set(base);
        }
    }

    /// Write `words` after the code there is; returns the offset, or `None`
    /// if there is no room.
    fn place(code: &mut dyn CodeMemory, used: &mut usize, words: &[u32]) -> Option<usize> {
        let (bytes, run) = (words.len() * 4, code.contiguous());
        let mut at = *used;
        if at / run != (at + bytes - 1) / run {
            at = at.next_multiple_of(run);
        }
        if bytes > run || at + bytes > code.capacity() {
            return None;
        }
        code.write(at, words);
        *used = at + bytes;
        Some(at)
    }

    /// Note where the key list `keys` has `name`.
    pub fn remember(&mut self, keys: u32, tag: u32, key: u32, at: u32) {
        self.seen[(keys << 3 ^ key ^ key >> 16) as usize % SEEN] = Seen { keys, key, at, tag };
    }

    /// Called before running programs, on the core that will.
    pub fn prepare(&mut self) {
        self.code.prepare_execute();
    }

    /// Run generated code from `entry` until an instruction the interpreter
    /// must run; returns its index in the function of `view.frame`.
    ///
    /// # Safety
    /// `entry` is one of the running function's, `registers` its frame, and
    /// `view` matches the heap.
    #[inline(always)]
    pub(crate) unsafe fn run(&mut self, entry: u32, registers: *mut Value, view: &mut View) -> usize {
        #[cfg(target_arch = "riscv32")]
        {
            // SAFETY: `translate` wrote a function of this type there.
            let entry: Entry = unsafe { core::mem::transmute(entry as usize & !(RELIES as usize)) };
            unsafe { entry(registers, view, tag::NUM, tag::TABLE) as usize }
        }
        #[cfg(target_arch = "x86")]
        {
            let args = [registers as u32, core::ptr::from_mut(view) as u32, tag::NUM, tag::TABLE];
            unsafe { self.emulator.call(entry & !RELIES, &args, core::ptr::null_mut(), &[]) as usize }
        }
        #[cfg(not(any(target_arch = "riscv32", target_arch = "x86")))]
        {
            let _ = (entry, registers, view);
            unreachable!("no generated code")
        }
    }
}

/// Whether generated code may be entered at `entry`. `unsure`: since the
/// last time it was, the interpreter ran an operator that [`takes_numbers`]
/// on something else.
#[inline(always)]
pub fn enters(entry: u32, unsure: bool) -> bool {
    entry != 0 && !(unsure && entry & RELIES != 0)
}

/// Where the code of `entry` is.
pub fn address(entry: u32) -> u32 {
    entry & !RELIES
}

/// Jumps over fewer instructions than this take the short form, which
/// reaches 4 KiB; if that fails the function is translated without.
const NEAR: usize = 40;
/// Offsets of entries count from here: 0 is "none".
const ENTRY_BIAS: u32 = 4;
/// Asides wait at most this many bytes to be placed.
const POOL_REACH: usize = 2500;
/// At most how long the code for a [`SetAside`] is.
const SET_ASIDE_BYTES: usize = 40;
/// Registers past this are out of reach of a load's offset.
const REGISTERS_MAX: Reg = 250;

/// Code, its calls (see `rv::relocate`), and an entry for each instruction.
type Translated = (Vec<u32>, Vec<(usize, u32)>, Vec<u32>);

/// Addresses of the code that all functions share.
#[derive(Clone, Copy)]
struct Routines {
    /// [`Translator::named_routine`]
    named: u32,
    /// [`Translator::put_routine`]
    put: u32,
    /// [`Translator::item_routine`]
    item: u32,
    /// [`Translator::put_item_routine`]
    put_item: u32,
    /// [`Translator::divide_routine`]
    divide: u32,
    /// [`Translator::call_routine`]
    call: u32,
    /// [`Translator::return_routine`]
    give: u32,
    /// [`Translator::set_global_routine`]
    set_global: u32,
    /// [`Translator::equal_routine`]
    equal: u32,
    /// [`Translator::table_routine`]
    table: u32,
    /// [`Translator::list_routine`]
    list: u32,
    /// [`Translator::quick_routine`] for each of [`QUICK`].
    quick: [u32; QUICK.len()],
}

impl Routines {
    /// For the code of the routines themselves.
    const NONE: Self = Routines {
        named: 0,
        put: 0,
        item: 0,
        put_item: 0,
        divide: 0,
        call: 0,
        give: 0,
        set_global: 0,
        equal: 0,
        table: 0,
        list: 0,
        quick: [0; QUICK.len()],
    };
}

/// Out of the way: set a global that is nil, becomes nil or is watched.
struct SetAside {
    label: Label,
    back: Label,
    at: usize,
    key: u16,
    src: Reg,
}

struct Translator<'a> {
    function: &'a Function,
    layout: &'a Layout,
    routines: Routines,
    /// The names of [`QUICK`], and which of them each register got last.
    quick: &'a [Option<StrId>],
    called: Vec<Option<StrId>>,
    globals: &'a Table,
    near: usize,
    asm: Asm,
    /// Where each instruction's code starts.
    starts: Vec<Label>,
    /// Instructions some jump leads to.
    targets: Vec<bool>,
    /// Registers that hold a number here, whichever way the code before
    /// ran: its own check or the interpreter (see `enters`).
    numbers: Vec<bool>,
    /// Returns to the interpreter not placed yet: label and instruction.
    asides: Vec<(Label, usize)>,
    /// Globals set the long way, not placed yet either.
    set_asides: Vec<SetAside>,
    oldest_aside: usize,
    at: usize,
}

impl<'a> Translator<'a> {
    fn new(function: &'a Function, layout: &'a Layout, routines: Routines, quick: &'a [Option<StrId>], globals: &'a Table, near: usize) -> Self {
        let mut targets = vec![false; function.code.len() + 1];
        for op in &function.code {
            if let Some(target) = target(op) {
                targets[target] = true;
            }
        }
        let mut asm = Asm::new();
        let starts = function.code.iter().map(|_| asm.label()).collect();
        Translator {
            function,
            layout,
            routines,
            quick,
            called: vec![None; usize::from(function.registers) + 4],
            globals,
            near,
            asm,
            starts,
            targets,
            numbers: vec![false; usize::from(function.registers) + 4],
            asides: Vec::new(),
            set_asides: Vec::new(),
            oldest_aside: 0,
            at: 0,
        }
    }

    /// The code, and for each instruction its entry: offset plus
    /// [`ENTRY_BIAS`] and [`RELIES`], or 0 if the interpreter runs it.
    fn run(mut self) -> Option<Translated> {
        let mut entries = Vec::with_capacity(self.function.code.len());
        // Whether the code before never runs on into this.
        let mut ended = false;
        for (at, op) in self.function.code.iter().enumerate() {
            self.place_asides(ended);
            self.at = at;
            if self.targets[at] {
                self.numbers.fill(false);
            }
            self.asm.bind(self.starts[at]);
            let relies = if self.numbers.contains(&true) { RELIES } else { 0 };
            let offset = self.position() as u32 + ENTRY_BIAS;
            let translated = op.highest() <= REGISTERS_MAX && self.op(op);
            entries.push(if translated { offset | relies } else { 0 });
            if !translated {
                self.asm.li(A0, at as u32);
                self.asm.emit(rv::jalr(ZERO, rv::RA, 0));
            }
            ended = !translated || matches!(op, Op::Jump { .. } | Op::Return { .. });
            self.forget(op);
        }
        self.place_asides(true);
        let mut words = Vec::new();
        self.asm.finish(0, &mut words)?;
        Some((words, self.asm.call_sites().collect(), entries))
    }

    /// The value at `SITE` for the table whose tag and id are T0 and T4:
    /// its own or an inherited one, in T0 and T1. Leaves at `PC` if that
    /// needs the interpreter.
    fn named_routine(&mut self, seen: u32) {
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
    fn put_routine(&mut self, seen: u32) {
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
    fn item_routine(&mut self, seen: u32) {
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
    fn put_item_routine(&mut self, seen: u32) {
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
    fn array_index(&mut self, fail: Label) {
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
    fn find_key(&mut self, seen: u32, index: rv::Reg, absent: Label, absent_name: Label, unknown: Label) {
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
    fn fail(&mut self, offset: i32) {
        self.asm.emit(rv::addi(A0, PC, offset));
        self.asm.emit(rv::jalr(ZERO, rv::RA, 0));
    }

    /// The global with the name at `SITE` = the value at address `COUNT`.
    fn set_global_routine(&mut self, put: u32) {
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
    fn find(&mut self, hint: usize, seen: u32, absent: Label, unknown: Label) {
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
    fn seen(&mut self, keys: rv::Reg, seen: u32) {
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

    /// T1 = the number T1 / T2 (not 0), as `Fix::div` has it.
    fn divide_routine(&mut self) {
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
    fn quick_routine(&mut self, which: Quick, function: u32, gives_count: i32, characters: u32, call: u32) {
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
    fn add(&mut self, fail: Label) {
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

    /// T1 = whether the values with tags T0 and T1 and payloads T2 and T3
    /// are equal.
    fn equal_routine(&mut self) {
        let (same, different, fail) = (self.asm.label(), self.asm.label(), self.asm.label());
        self.asm.branch(Cond::Ne, T0, T1, different);
        self.asm.branch(Cond::Eq, T2, T3, same);
        self.asm.branch(Cond::Eq, T0, ZERO, same);
        // As in `jump_if_equal`.
        self.asm.emit(rv::addi(T1, T0, -(tag::NUM as i32)));
        self.asm.emit(rv::sltiu(T1, T1, (tag::STR - tag::NUM + 1) as i32));
        self.asm.branch(Cond::Ne, T1, ZERO, different);
        // Tables without `__eq` are different too.
        let layout = self.layout;
        self.asm.branch(Cond::Ne, T0, A3, fail);
        self.table_at(T4, T2);
        self.asm.emit(rv::lw(T0, T4, layout.table_has_meta));
        self.asm.emit(rv::lw(T2, T4, layout.table_meta));
        self.asm.branch(Cond::Eq, T0, ZERO, different);
        self.table_at(T4, T2);
        self.asm.emit(rv::lw(T2, T4, layout.table_keys));
        self.asm.emit(rv::lw(T2, T2, layout.keys_eq_at));
        self.asm.li(T0, ABSENT);
        self.asm.branch(Cond::Eq, T2, T0, different);
        self.asm.bind(fail);
        self.fail(0);
        self.asm.bind(same);
        self.asm.li(T1, 1);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(different);
        self.asm.li(T1, 0);
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
    }

    /// T2 and T3 = the pixel that the numbers there name, less the camera;
    /// `state` = address of [`DRAW_PALETTE`].
    fn on_screen(&mut self, state: rv::Reg) {
        self.asm.li(state, self.layout.memory + DRAW_PALETTE as u32);
        for (i, place) in [T2, T3].into_iter().enumerate() {
            self.asm.emit(rv::lh(T0, state, (CAMERA + 2 * i - DRAW_PALETTE) as i32));
            self.asm.emit(rv::srai(place, place, 16));
            self.asm.emit(rv::sub(place, place, T0));
        }
    }

    /// T0 = the byte of the screen with pixel T2, T3; T2 = whether it is the
    /// right one of the two there; the byte is `SCREEN - DRAW_PALETTE` from
    /// T3.
    fn screen_byte(&mut self, state: rv::Reg) {
        self.asm.emit(rv::slli(T3, T3, 6));
        self.asm.emit(rv::srli(T0, T2, 1));
        self.asm.emit(rv::add(T3, T3, T0));
        self.asm.emit(rv::add(T3, T3, state));
        self.asm.emit(rv::lbu(T0, T3, (SCREEN - DRAW_PALETTE) as i32));
        self.asm.emit(rv::andi(T2, T2, 1));
    }

    /// Puts a new table at address T1, with room for `COUNT` items and
    /// `WANTED` fields: [`crate::value::Heap::table_with_capacity`] for when
    /// there is a collected one with that room.
    fn table_routine(&mut self) {
        let layout = self.layout;
        let (fail, same) = (self.asm.label(), self.asm.label());
        let heap = T6;
        self.asm.emit(rv::lw(heap, A1, HEAP));
        self.asm.emit(rv::lw(T0, heap, layout.heap_allocated));
        self.asm.emit(rv::lw(T2, A1, ALLOCATED_MAX));
        self.asm.branch(Cond::Geu, T0, T2, fail);
        // T2 = how many stay free, T3 = the id, T4 = the table.
        self.asm.emit(rv::lw(T2, heap, layout.heap_free + layout.vec_len));
        self.asm.branch(Cond::Eq, T2, ZERO, fail);
        self.asm.emit(rv::addi(T2, T2, -1));
        self.asm.emit(rv::lw(T3, heap, layout.heap_free + layout.vec_ptr));
        self.asm.emit(rv::slli(T0, T2, 2));
        self.asm.emit(rv::add(T3, T3, T0));
        self.asm.emit(rv::lw(T3, T3, 0));
        self.table_at(T4, T3);
        self.asm.emit(rv::lw(T0, T4, layout.table_array + layout.vec_capacity));
        self.asm.branch(Cond::Ltu, T0, COUNT, fail);
        self.asm.emit(rv::lw(T0, T4, layout.table_values + layout.vec_capacity));
        self.asm.branch(Cond::Ltu, T0, WANTED, fail);
        // From its list of keys (never the last to use it) to the empty one.
        let (old, root) = (COUNT, WANTED);
        self.asm.emit(rv::lw(old, T4, layout.table_keys));
        self.asm.emit(rv::lw(root, heap, layout.heap_root));
        self.asm.branch(Cond::Eq, old, root, same);
        self.asm.emit(rv::lw(T0, old, 0));
        self.asm.emit(rv::addi(T0, T0, -1));
        self.asm.branch(Cond::Eq, T0, ZERO, fail);
        self.asm.emit(rv::sw(T0, old, 0));
        self.asm.emit(rv::lw(T0, root, 0));
        self.asm.emit(rv::addi(T0, T0, 1));
        self.asm.emit(rv::sw(T0, root, 0));
        self.asm.emit(rv::sw(root, T4, layout.table_keys));
        self.asm.emit(rv::lw(T0, root, layout.keys_id));
        self.asm.emit(rv::sw(T0, T4, layout.table_keys_id));
        self.asm.bind(same);
        for part in [
            layout.table_array + layout.vec_len,
            layout.table_values + layout.vec_len,
            layout.table_dead,
            layout.table_watched,
            layout.table_has_meta,
        ] {
            self.asm.emit(rv::sw(ZERO, T4, part));
        }
        self.asm.emit(rv::sw(T2, heap, layout.heap_free + layout.vec_len));
        self.asm.emit(rv::lw(T0, heap, layout.heap_marks + layout.vec_ptr));
        self.asm.emit(rv::add(T0, T0, T3));
        self.asm.emit(rv::sb(ZERO, T0, 0));
        for count in [layout.heap_allocated, layout.heap_made] {
            self.asm.emit(rv::lw(T0, heap, count));
            self.asm.emit(rv::addi(T0, T0, 1));
            self.asm.emit(rv::sw(T0, heap, count));
        }
        self.asm.emit(rv::sw(A3, T1, 0));
        self.asm.emit(rv::sw(T3, T1, 4));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(fail);
        self.asm.mv(A0, PC);
        self.asm.emit(rv::jalr(ZERO, rv::RA, 0));
    }

    /// Puts the `COUNT` values at address T1 into the new table T4, after
    /// the `WANTED` items it has, if there is room and none is nil.
    fn list_routine(&mut self) {
        let layout = self.layout;
        let (array, fail) = (layout.table_array, self.asm.label());
        self.table_at(T4, T4);
        for part in [layout.table_watched, layout.table_values + layout.vec_len] {
            self.asm.emit(rv::lw(T0, T4, part));
            self.asm.branch(Cond::Ne, T0, ZERO, fail);
        }
        self.asm.emit(rv::lw(T0, T4, array + layout.vec_len));
        self.asm.emit(rv::lw(T2, T4, array + layout.vec_capacity));
        self.asm.emit(rv::add(T6, WANTED, COUNT));
        self.asm.branch(Cond::Ne, T0, WANTED, fail);
        self.asm.branch(Cond::Ltu, T2, T6, fail);
        self.asm.emit(rv::lw(T2, T4, array + layout.vec_ptr));
        self.asm.emit(rv::slli(T0, WANTED, 3));
        self.asm.emit(rv::add(T2, T2, T0));
        let each = self.asm.here();
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.emit(rv::lw(T3, T1, 4));
        self.asm.branch(Cond::Eq, T0, ZERO, fail);
        self.asm.emit(rv::sw(T0, T2, 0));
        self.asm.emit(rv::sw(T3, T2, 4));
        self.asm.emit(rv::addi(T1, T1, 8));
        self.asm.emit(rv::addi(T2, T2, 8));
        self.asm.emit(rv::addi(COUNT, COUNT, -1));
        self.asm.branch(Cond::Ne, COUNT, ZERO, each);
        self.asm.emit(rv::sw(T6, T4, array + layout.vec_len));
        self.asm.emit(rv::jalr(ZERO, LINK, 0));
        self.asm.bind(fail);
        self.fail(0);
    }

    /// Calls the function in the register at address T1, from the
    /// instruction before `PC` with `COUNT` arguments, for `WANTED`
    /// results. `Vm::execute` has the same for `Op::Call`.
    fn call_routine(&mut self, next: u32, next_at: u32) {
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
    fn next_routine(&mut self, seen: u32) {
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
    fn return_routine(&mut self) {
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


    /// `to` = address of the table with the id in `id`.
    fn table_at(&mut self, to: rv::Reg, id: rv::Reg) {
        self.asm.li(T0, self.layout.table_size as u32);
        self.asm.emit(rv::mul(to, id, T0));
        self.asm.emit(rv::lw(T0, A1, TABLES));
        self.asm.emit(rv::add(to, to, T0));
    }

    fn position(&self) -> usize {
        self.asm.pos().1 * 2
    }

    /// Where the running instruction goes when it is not a simple case.
    fn leave(&mut self) -> Label {
        if let Some(&(label, at)) = self.asides.last()
            && at == self.at
        {
            return label;
        }
        self.note_aside();
        let label = self.asm.label();
        self.asides.push((label, self.at));
        label
    }

    /// Called before one more is added.
    fn note_aside(&mut self) {
        if self.asides.is_empty() && self.set_asides.is_empty() {
            self.oldest_aside = self.position();
        }
    }

    fn place_asides(&mut self, ended: bool) {
        let waiting = self.set_asides.len() * SET_ASIDE_BYTES;
        if self.asides.is_empty() && self.set_asides.is_empty()
            || !ended && self.position() + waiting - self.oldest_aside < POOL_REACH
        {
            return;
        }
        let over = self.asm.label();
        if !ended {
            self.asm.jump(over);
        }
        for (label, at) in core::mem::take(&mut self.asides) {
            self.asm.bind(label);
            self.asm.li(A0, at as u32);
            self.asm.emit(rv::jalr(ZERO, rv::RA, 0));
        }
        for SetAside { label, back, at, key, src } in core::mem::take(&mut self.set_asides) {
            self.asm.bind(label);
            self.asm.li(PC, at as u32);
            self.asm.li(SITE, self.site_address(key));
            self.asm.addi_any(COUNT, A0, i32::from(src) * 8, T0);
            self.asm.near(LINK, self.routines.set_global);
            self.asm.jump(back);
        }
        self.asm.bind(over);
    }

    fn jump_if(&mut self, cond: Cond, a: rv::Reg, b: rv::Reg, target: u32) {
        let label = self.starts[target as usize];
        if (target as usize).abs_diff(self.at) < self.near {
            self.asm.branch(cond, a, b, label);
        } else {
            let skip = self.asm.label();
            self.asm.branch(cond.invert(), a, b, skip);
            self.asm.jump(label);
            self.asm.bind(skip);
        }
    }

    /// Jump if the order of `a` and `b` is one of `outcomes` (see
    /// `compile::outcomes`).
    fn jump_on_order(&mut self, outcomes: u8, a: rv::Reg, b: rv::Reg, target: u32) {
        let (cond, a, b) = match outcomes {
            0b001 => (Cond::Lt, a, b),
            0b010 => (Cond::Eq, a, b),
            0b011 => (Cond::Ge, b, a),
            0b100 => (Cond::Lt, b, a),
            0b101 => (Cond::Ne, a, b),
            _ => (Cond::Ge, a, b),
        };
        self.jump_if(cond, a, b, target);
    }

    fn load_tag(&mut self, to: rv::Reg, register: Reg) {
        self.asm.emit(rv::lw(to, A0, i32::from(register) * 8));
    }

    fn load(&mut self, to: rv::Reg, register: Reg) {
        self.asm.emit(rv::lw(to, A0, i32::from(register) * 8 + 4));
    }

    fn store(&mut self, register: Reg, tag: rv::Reg, payload: rv::Reg) {
        self.asm.emit(rv::sw(tag, A0, i32::from(register) * 8));
        self.asm.emit(rv::sw(payload, A0, i32::from(register) * 8 + 4));
    }

    /// Leave unless the register holds a number.
    fn need_number(&mut self, register: Reg) {
        if !self.numbers[usize::from(register)] {
            let leave = self.leave();
            self.load_tag(T0, register);
            self.asm.branch(Cond::Ne, T0, A2, leave);
        }
    }

    fn store_number(&mut self, register: Reg, payload: rv::Reg) {
        if !self.numbers[usize::from(register)] {
            self.asm.emit(rv::sw(A2, A0, i32::from(register) * 8));
        }
        self.asm.emit(rv::sw(payload, A0, i32::from(register) * 8 + 4));
    }

    /// `to` = address of the table in `register`; leaves if it holds none.
    fn table(&mut self, to: rv::Reg, register: Reg) {
        let leave = self.leave();
        self.load_tag(T0, register);
        self.asm.branch(Cond::Ne, T0, A3, leave);
        self.load(to, register);
        self.table_at(to, to);
    }

    /// T0 and T1 = the value of name `key` in the table in register
    /// `object`, its own or inherited.
    fn named(&mut self, object: Reg, key: u16) {
        self.look_up(object, key, self.routines.named);
    }

    fn look_up(&mut self, object: Reg, key: u16, routine: u32) {
        self.site(key);
        self.load_tag(T0, object);
        self.load(T4, object);
        self.asm.near(LINK, routine);
    }

    /// `PC` and `SITE` for name `key`.
    fn site(&mut self, key: u16) {
        self.asm.li(PC, self.at as u32);
        self.asm.li(SITE, self.site_address(key));
    }

    fn site_address(&self, key: u16) -> u32 {
        core::ptr::from_ref(&self.function.sites[usize::from(key)]) as usize as u32
    }

    /// T4 = an address, and the offset from there of the global with name
    /// `key`, which `Vm::keep_globals` gave its place.
    fn global(&mut self, key: u16) -> Option<i32> {
        let (_, at) = self.globals.place(Value::Str(self.function.sites[usize::from(key)].key));
        let offset = i32::try_from(at).ok()?.checked_mul(8)?;
        self.asm.emit(rv::lw(T4, A1, GLOBALS));
        if offset < 2040 {
            return Some(offset);
        }
        self.asm.addi_any(T4, T4, offset, T0);
        Some(0)
    }

    /// What the item routines take: `PC`, the table and the key.
    fn load_item(&mut self, object: Reg, index: Reg) {
        self.asm.li(PC, self.at as u32);
        self.load_tag(T0, object);
        self.load(T4, object);
        self.load_tag(T2, index);
        self.load(T3, index);
    }

    /// `COUNT` = `count`, or how many values there are from address T1 plus
    /// `offset` to the top.
    fn count(&mut self, count: u16, offset: i32) {
        if count == MULTI {
            self.asm.emit(rv::lw(COUNT, A1, TOP));
            self.asm.emit(rv::sub(COUNT, COUNT, T1));
            self.asm.emit(rv::addi(COUNT, COUNT, -offset));
            self.asm.emit(rv::srli(COUNT, COUNT, 3));
        } else {
            self.asm.li(COUNT, u32::from(count));
        }
    }

    /// Copy the value at address T1 to `register`.
    fn fetch(&mut self, register: Reg) {
        self.asm.emit(rv::lw(T0, T1, 0));
        self.asm.emit(rv::lw(T1, T1, 4));
        self.store(register, T0, T1);
    }

    /// T1 = address of the cell of upvalue `index`.
    fn upvalue(&mut self, index: u16) -> bool {
        if index > 500 {
            return false;
        }
        self.asm.emit(rv::lw(T1, A1, UPVALUES));
        self.asm.emit(rv::lw(T0, A1, CELLS));
        self.asm.emit(rv::lw(T1, T1, i32::from(index) * 4));
        self.asm.emit(rv::slli(T1, T1, 3));
        self.asm.emit(rv::add(T1, T1, T0));
        true
    }

    /// T1 = address of the cell in register `slot`; leaves if it holds none.
    fn cell(&mut self, slot: Reg) {
        let leave = self.leave();
        self.load_tag(T0, slot);
        self.asm.li(T1, tag::CELL);
        self.asm.branch(Cond::Ne, T0, T1, leave);
        self.load(T1, slot);
        self.asm.emit(rv::lw(T0, A1, CELLS));
        self.asm.emit(rv::slli(T1, T1, 3));
        self.asm.emit(rv::add(T1, T1, T0));
    }

    /// Copy `register` to address T1.
    fn put(&mut self, register: Reg) {
        self.load_tag(T0, register);
        self.load(T2, register);
        self.asm.emit(rv::sw(T0, T1, 0));
        self.asm.emit(rv::sw(T2, T1, 4));
    }

    /// `dst` = T1 `op` T2, both numbers.
    fn arithmetic(&mut self, op: BinOp, dst: Reg) -> bool {
        match op {
            BinOp::Add => self.asm.emit(rv::add(T1, T1, T2)),
            BinOp::Sub => self.asm.emit(rv::sub(T1, T1, T2)),
            BinOp::Mul => {
                self.asm.emit(rv::mulh(T0, T1, T2));
                self.asm.emit(rv::mul(T1, T1, T2));
                self.asm.emit(rv::slli(T0, T0, 16));
                self.asm.emit(rv::srli(T1, T1, 16));
                self.asm.emit(rv::or(T1, T1, T0));
            }
            BinOp::BAnd => self.asm.emit(rv::and(T1, T1, T2)),
            BinOp::BOr => self.asm.emit(rv::or(T1, T1, T2)),
            BinOp::BXor => self.asm.emit(rv::xor(T1, T1, T2)),
            _ => return self.compare(op, dst),
        }
        self.store_number(dst, T1);
        true
    }

    /// `dst` = whether the comparison of numbers T1 and T2 holds.
    fn compare(&mut self, op: BinOp, dst: Reg) -> bool {
        let (a, b, invert) = match op {
            BinOp::Lt => (T1, T2, false),
            BinOp::Ge => (T1, T2, true),
            BinOp::Gt => (T2, T1, false),
            BinOp::Le => (T2, T1, true),
            BinOp::Eq | BinOp::Ne => {
                self.asm.emit(rv::xor(T1, T1, T2));
                self.asm.emit(match op {
                    BinOp::Eq => rv::sltiu(T1, T1, 1),
                    _ => rv::sltu(T1, ZERO, T1),
                });
                self.store_truth(dst);
                return true;
            }
            _ => return false,
        };
        self.asm.emit(rv::slt(T1, a, b));
        if invert {
            self.asm.emit(rv::xori(T1, T1, 1));
        }
        self.store_truth(dst);
        true
    }

    /// `dst` = the boolean T1.
    fn store_truth(&mut self, dst: Reg) {
        self.asm.li(T0, tag::BOOL);
        self.store(dst, T0, T1);
    }

    /// `dst` = number T1 `op` the constant `right`, for the operators that
    /// are shifts and masks then. False if this is not one.
    fn arithmetic_by_shift(&mut self, op: BinOp, dst: Reg, right: Fix) -> bool {
        let power = u32::try_from(right.0).ok().filter(|n| n.is_power_of_two()).map(u32::trailing_zeros);
        let shift = u32::try_from(right.floor()).ok().filter(|n| (1..32).contains(n));
        match (op, power, shift) {
            (BinOp::Div, Some(16), _) => {}
            (BinOp::Div, Some(power @ 0..16), _) => self.asm.emit(rv::slli(T1, T1, 16 - power)),
            (BinOp::Div, Some(power), _) => {
                // Round toward zero.
                self.asm.emit(rv::srai(T0, T1, 31));
                self.asm.emit(rv::srli(T0, T0, 32 - (power - 16)));
                self.asm.emit(rv::add(T1, T1, T0));
                self.asm.emit(rv::srai(T1, T1, power - 16));
            }
            (BinOp::IDiv, Some(power), _) => {
                self.asm.emit(rv::srai(T1, T1, power));
                self.asm.emit(rv::slli(T1, T1, 16));
            }
            (BinOp::Mod, Some(power), _) => {
                self.asm.li(T0, (1 << power) - 1);
                self.asm.emit(rv::and(T1, T1, T0));
            }
            (BinOp::Shl, _, Some(shift)) => self.asm.emit(rv::slli(T1, T1, shift)),
            (BinOp::Shr, _, Some(shift)) => self.asm.emit(rv::srai(T1, T1, shift)),
            (BinOp::Lshr, _, Some(shift)) => self.asm.emit(rv::srli(T1, T1, shift)),
            _ => return false,
        }
        self.store_number(dst, T1);
        true
    }

    fn binary(&mut self, op: BinOp, dst: Reg, left: Reg, right: Reg) -> bool {
        let numbers = self.numbers[usize::from(left)] && self.numbers[usize::from(right)];
        if matches!(op, BinOp::Eq | BinOp::Ne) && !numbers {
            self.asm.li(PC, self.at as u32);
            self.load_tag(T0, left);
            self.load_tag(T1, right);
            self.load(T2, left);
            self.load(T3, right);
            self.asm.near(LINK, self.routines.equal);
            if op == BinOp::Ne {
                self.asm.emit(rv::xori(T1, T1, 1));
            }
            self.store_truth(dst);
            return true;
        }
        let divides = matches!(op, BinOp::Div | BinOp::IDiv | BinOp::Mod);
        let shifts = matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Lshr);
        if !is_quick(op) && !divides && !shifts {
            return false;
        }
        self.need_number(left);
        self.need_number(right);
        self.load(T1, left);
        self.load(T2, right);
        if divides {
            let leave = self.leave();
            self.asm.branch(Cond::Eq, T2, ZERO, leave);
            self.divide(op, dst);
            return true;
        }
        if shifts {
            let leave = self.leave();
            self.asm.emit(rv::srai(T2, T2, 16));
            self.asm.li(T0, 32);
            self.asm.branch(Cond::Geu, T2, T0, leave);
            self.asm.emit(match op {
                BinOp::Shl => rv::sll(T1, T1, T2),
                BinOp::Shr => rv::sra(T1, T1, T2),
                _ => rv::srl(T1, T1, T2),
            });
            self.store_number(dst, T1);
            return true;
        }
        self.arithmetic(op, dst)
    }

    /// `dst` = T1 divided by T2 (not 0).
    fn divide(&mut self, op: BinOp, dst: Reg) {
        let done = self.asm.label();
        match op {
            BinOp::Div => self.asm.near(LINK, self.routines.divide),
            BinOp::IDiv => {
                self.asm.emit(rv::div(T3, T1, T2));
                self.asm.emit(rv::rem(T0, T1, T2));
                self.asm.emit(rv::xor(T1, T1, T2));
                self.asm.emit(rv::slli(T3, T3, 16));
                // Round down.
                let down = self.asm.label();
                self.asm.branch(Cond::Eq, T0, ZERO, down);
                self.asm.branch(Cond::Ge, T1, ZERO, down);
                self.asm.li(T0, 0x1_0000);
                self.asm.emit(rv::sub(T3, T3, T0));
                self.asm.bind(down);
                self.asm.mv(T1, T3);
            }
            _ => {
                let positive = self.asm.label();
                self.asm.emit(rv::rem(T1, T1, T2));
                self.asm.branch(Cond::Ge, T1, ZERO, done);
                self.asm.branch(Cond::Ge, T2, ZERO, positive);
                self.asm.emit(rv::sub(T2, ZERO, T2));
                self.asm.bind(positive);
                self.asm.emit(rv::add(T1, T1, T2));
            }
        }
        self.asm.bind(done);
        self.store_number(dst, T1);
    }

    fn binary_number(&mut self, op: BinOp, dst: Reg, left: Reg, right: Fix) -> bool {
        if is_quick(op) {
            self.need_number(left);
            self.load(T1, left);
            let small = match op {
                BinOp::Add => Some(right.0),
                BinOp::Sub => right.0.checked_neg(),
                _ => None,
            };
            if let Some(small) = small.filter(|n| (-2048..2048).contains(n)) {
                self.asm.emit(rv::addi(T1, T1, small));
                self.store_number(dst, T1);
                return true;
            }
            self.asm.li(T2, right.0 as u32);
            return self.arithmetic(op, dst);
        }
        if !matches!(op, BinOp::Div | BinOp::IDiv | BinOp::Mod | BinOp::Shl | BinOp::Shr | BinOp::Lshr) {
            return false;
        }
        self.need_number(left);
        self.load(T1, left);
        if self.arithmetic_by_shift(op, dst, right) {
            return true;
        }
        if right == Fix::ZERO || !matches!(op, BinOp::Div | BinOp::IDiv | BinOp::Mod) {
            return false;
        }
        self.asm.li(T2, right.0 as u32);
        self.divide(op, dst);
        true
    }

    /// Jump if the values are equal (or if not), as `Vm::equals` has it;
    /// leaves for two different tables if they have `__eq`.
    fn jump_if_equal(&mut self, left: Reg, right: Reg, when: bool, target: u32) {
        let next = self.asm.label();
        self.load_tag(T0, left);
        self.load_tag(T1, right);
        self.load(T2, left);
        self.load(T3, right);
        if when {
            self.asm.branch(Cond::Ne, T0, T1, next);
            self.jump_if(Cond::Eq, T2, T3, target);
        } else {
            self.jump_if(Cond::Ne, T0, T1, target);
            self.asm.branch(Cond::Eq, T2, T3, next);
        }
        // Different payloads: numbers and strings differ then, the rest is
        // for `equal_routine`.
        self.asm.emit(rv::addi(T1, T0, -(tag::NUM as i32)));
        self.asm.emit(rv::sltiu(T1, T1, (tag::STR - tag::NUM + 1) as i32));
        if when {
            self.asm.branch(Cond::Ne, T1, ZERO, next);
        } else {
            self.jump_if(Cond::Ne, T1, ZERO, target);
        }
        self.asm.mv(T1, T0);
        self.asm.li(PC, self.at as u32);
        self.asm.near(LINK, self.routines.equal);
        self.jump_if(if when { Cond::Ne } else { Cond::Eq }, T1, ZERO, target);
        self.asm.bind(next);
    }

    /// Jump if the register's truth is `when`.
    fn jump_if_truth(&mut self, register: Reg, when: bool, target: u32) {
        if self.numbers[usize::from(register)] {
            if when {
                self.asm.jump(self.starts[target as usize]);
            }
            return;
        }
        let next = self.asm.label();
        self.load_tag(T0, register);
        if when {
            self.asm.branch(Cond::Eq, T0, ZERO, next);
        } else {
            self.jump_if(Cond::Eq, T0, ZERO, target);
        }
        self.asm.li(T1, tag::BOOL);
        if when {
            self.jump_if(Cond::Ne, T0, T1, target);
        } else {
            self.asm.branch(Cond::Ne, T0, T1, next);
        }
        self.asm.emit(rv::lbu(T1, A0, i32::from(register) * 8 + 4));
        self.jump_if(if when { Cond::Ne } else { Cond::Eq }, T1, ZERO, target);
        self.asm.bind(next);
    }

    /// Emit one instruction; false (having emitted nothing that matters) if
    /// the interpreter must run it.
    fn op(&mut self, op: &Op) -> bool {
        match *op {
            Op::Move { dst, src } => {
                if self.numbers[usize::from(src)] {
                    self.load(T1, src);
                    self.store_number(dst, T1);
                } else {
                    self.load_tag(T0, src);
                    self.load(T1, src);
                    self.store(dst, T0, T1);
                }
            }
            Op::LoadNil { dst, count } => {
                for register in dst..dst + count {
                    self.asm.emit(rv::sw(ZERO, A0, i32::from(register) * 8));
                }
            }
            Op::LoadBool { dst, value } => {
                self.asm.li(T1, u32::from(value));
                self.store_truth(dst);
            }
            Op::LoadNumber { dst, value } => {
                self.asm.li(T1, value.0 as u32);
                self.store_number(dst, T1);
            }
            Op::LoadConst { dst, index } => match self.function.constants[usize::from(index)].string_word() {
                Some(word) => {
                    self.asm.li(T0, tag::STR);
                    self.asm.li(T1, word);
                    self.store(dst, T0, T1);
                }
                None => return false,
            },
            Op::GetCell { dst, slot } => {
                self.cell(slot);
                self.fetch(dst);
            }
            Op::SetCell { slot, src } => {
                self.cell(slot);
                self.put(src);
            }
            Op::GetUpvalue { dst, index } => {
                if !self.upvalue(index) {
                    return false;
                }
                self.fetch(dst);
            }
            Op::SetUpvalue { index, src } => {
                if !self.upvalue(index) {
                    return false;
                }
                self.put(src);
            }
            Op::GetGlobal { dst, key } => {
                let Some(offset) = self.global(key) else { return false };
                self.asm.emit(rv::lw(T0, T4, offset));
                self.asm.emit(rv::lw(T1, T4, offset + 4));
                self.store(dst, T0, T1);
            }
            Op::SetGlobal { key, src } => {
                let Some(offset) = self.global(key) else { return false };
                self.note_aside();
                let (label, back) = (self.asm.label(), self.asm.label());
                self.set_asides.push(SetAside { label, back, at: self.at, key, src });
                self.asm.emit(rv::lw(T2, T4, offset));
                // The collector does not care about numbers.
                let tag = if self.numbers[usize::from(src)] {
                    A2
                } else {
                    let layout = self.layout;
                    self.asm.emit(rv::lw(T3, A1, TABLES));
                    self.asm.addi_any(T3, T3, layout.globals as i32 + layout.table_watched, T0);
                    self.load_tag(T0, src);
                    self.asm.emit(rv::lw(T3, T3, 0));
                    self.asm.branch(Cond::Eq, T0, ZERO, label);
                    self.asm.branch(Cond::Ne, T3, ZERO, label);
                    T0
                };
                self.load(T1, src);
                self.asm.branch(Cond::Eq, T2, ZERO, label);
                self.asm.emit(rv::sw(tag, T4, offset));
                self.asm.emit(rv::sw(T1, T4, offset + 4));
                self.asm.bind(back);
            }
            Op::GetField { dst, object, key } => {
                self.named(object, key);
                self.store(dst, T0, T1);
            }
            Op::SetField { object, key, src } => {
                self.asm.addi_any(COUNT, A0, i32::from(src) * 8, T0);
                self.look_up(object, key, self.routines.put);
            }
            Op::GetIndex { dst, object, index } => {
                self.load_item(object, index);
                self.asm.near(LINK, self.routines.item);
                self.store(dst, T0, T1);
            }
            Op::SetIndex { object, index, src } => {
                self.load_item(object, index);
                self.asm.addi_any(COUNT, A0, i32::from(src) * 8, T6);
                self.asm.near(LINK, self.routines.put_item);
            }
            Op::Binary { op, dst, left, right } => return self.binary(op, dst, left, right),
            Op::Add { dst, left, right } => return self.binary(BinOp::Add, dst, left, right),
            Op::Sub { dst, left, right } => return self.binary(BinOp::Sub, dst, left, right),
            Op::Mul { dst, left, right } => return self.binary(BinOp::Mul, dst, left, right),
            Op::BinaryNumber { op, dst, left, right } => return self.binary_number(op, dst, left, right),
            Op::AddNumber { dst, left, right } => return self.binary_number(BinOp::Add, dst, left, right),
            Op::SubNumber { dst, left, right } => return self.binary_number(BinOp::Sub, dst, left, right),
            Op::MulNumber { dst, left, right } => return self.binary_number(BinOp::Mul, dst, left, right),
            Op::Unary { op: UnOp::Neg, dst, src } => {
                self.need_number(src);
                self.load(T1, src);
                self.asm.emit(rv::sub(T1, ZERO, T1));
                self.store_number(dst, T1);
            }
            Op::Unary { op: UnOp::Not, dst, src } => {
                let done = self.asm.label();
                self.load_tag(T0, src);
                self.asm.emit(rv::sltiu(T1, T0, 1));
                self.asm.li(T2, tag::BOOL);
                self.asm.branch(Cond::Ne, T0, T2, done);
                self.asm.emit(rv::lbu(T1, A0, i32::from(src) * 8 + 4));
                self.asm.emit(rv::xori(T1, T1, 1));
                self.asm.bind(done);
                self.store_truth(dst);
            }
            Op::Unary { op: UnOp::Len, dst, src } => {
                let leave = self.leave();
                self.table(T4, src);
                self.asm.emit(rv::lw(T0, T4, self.layout.table_has_meta));
                self.asm.emit(rv::lw(T1, T4, self.layout.table_array + self.layout.vec_len));
                self.asm.branch(Cond::Ne, T0, ZERO, leave);
                self.asm.emit(rv::slli(T1, T1, 16));
                self.store_number(dst, T1);
            }
            Op::Unary { op: UnOp::Peek, dst, src } => {
                self.need_number(src);
                self.load(T1, src);
                self.asm.li(T0, self.layout.memory);
                self.asm.emit(rv::srli(T1, T1, 16));
                self.asm.emit(rv::add(T1, T1, T0));
                self.asm.emit(rv::lbu(T1, T1, 0));
                self.asm.emit(rv::slli(T1, T1, 16));
                self.store_number(dst, T1);
            }
            Op::Method { base, object, key } => {
                self.named(object, key);
                self.load_tag(T2, object);
                self.load(T3, object);
                self.store(base + 1, T2, T3);
                self.store(base, T0, T1);
            }
            Op::Jump { target } => self.asm.jump(self.starts[target as usize]),
            Op::CompareJump { op, left, right, when, outcomes, target } => {
                let numbers = self.numbers[usize::from(left)] && self.numbers[usize::from(right)];
                if matches!(op, BinOp::Eq | BinOp::Ne) && !numbers {
                    self.jump_if_equal(left, right, when == (op == BinOp::Eq), target);
                } else {
                    self.need_number(left);
                    self.need_number(right);
                    self.load(T1, left);
                    self.load(T2, right);
                    self.jump_on_order(outcomes, T1, T2, target);
                }
            }
            Op::CompareNumberJump { op, left, right, when, outcomes, target } => {
                let number = self.function.numbers[usize::from(right)];
                let next = self.asm.label();
                if matches!(op, BinOp::Eq | BinOp::Ne) && !self.numbers[usize::from(left)] {
                    // Not a number: not equal.
                    self.load_tag(T0, left);
                    if when == (op == BinOp::Eq) {
                        self.asm.branch(Cond::Ne, T0, A2, next);
                    } else {
                        self.jump_if(Cond::Ne, T0, A2, target);
                    }
                } else {
                    self.need_number(left);
                }
                self.load(T1, left);
                let right = if number == Fix::ZERO {
                    ZERO
                } else {
                    self.asm.li(T2, number.0 as u32);
                    T2
                };
                self.jump_on_order(outcomes, T1, right, target);
                self.asm.bind(next);
            }
            Op::JumpIf { cond, target } => self.jump_if_truth(cond, true, target),
            Op::JumpIfNot { cond, target } => self.jump_if_truth(cond, false, target),
            Op::ForPrep { base, exit } => {
                let leave = self.leave();
                for register in base..base + 3 {
                    self.need_number(register);
                }
                self.load(T2, base + 2);
                self.asm.branch(Cond::Eq, T2, ZERO, leave);
                self.load(T0, base);
                self.load(T1, base + 1);
                let (down, next) = (self.asm.label(), self.asm.label());
                self.asm.branch(Cond::Lt, T2, ZERO, down);
                self.jump_if(Cond::Lt, T1, T0, exit);
                self.asm.jump(next);
                self.asm.bind(down);
                self.jump_if(Cond::Lt, T0, T1, exit);
                self.asm.bind(next);
            }
            Op::ForLoop { base, body } => {
                let (down, step, next) = (self.asm.label(), self.asm.label(), self.asm.label());
                self.load(T0, base);
                self.load(T1, base + 2);
                self.load(T2, base + 1);
                self.asm.emit(rv::add(T3, T0, T1));
                self.asm.branch(Cond::Lt, T1, ZERO, down);
                // Past the largest number, or past the limit.
                self.asm.branch(Cond::Lt, T3, T0, next);
                self.asm.branch(Cond::Lt, T2, T3, next);
                self.asm.bind(step);
                self.asm.emit(rv::sw(T3, A0, i32::from(base) * 8 + 4));
                self.asm.jump(self.starts[body as usize]);
                self.asm.bind(down);
                self.asm.branch(Cond::Lt, T0, T3, next);
                self.asm.branch(Cond::Ge, T3, T2, step);
                self.asm.bind(next);
            }
            Op::ForTest { base, exit } => {
                self.load_tag(T0, base + 3);
                self.jump_if(Cond::Eq, T0, ZERO, exit);
                self.load(T1, base + 3);
                self.store(base + 2, T0, T1);
            }
            Op::NewTable { dst, array, hash } => {
                self.asm.addi_any(T1, A0, i32::from(dst) * 8, T0);
                self.asm.li(PC, self.at as u32);
                self.asm.li(COUNT, u32::from(array));
                self.asm.li(WANTED, u32::from(hash));
                self.asm.near(LINK, self.routines.table);
            }
            Op::SetList { table, first, count, index } if count != 0 && count != MULTI => {
                self.asm.addi_any(T1, A0, i32::from(first) * 8, T0);
                self.asm.emit(rv::lw(T4, A0, i32::from(table) * 8 + 4));
                self.asm.li(PC, self.at as u32);
                self.asm.li(COUNT, u32::from(count));
                self.asm.li(WANTED, index - 1);
                self.asm.near(LINK, self.routines.list);
            }
            Op::Call { base, args, results } => {
                self.asm.addi_any(T1, A0, i32::from(base) * 8, T0);
                self.asm.li(PC, self.at as u32 + 1);
                self.count(args, 8);
                self.asm.li(WANTED, u32::from(results));
                let name = self.called[usize::from(base)];
                // The last argument is a call's results: probably one.
                let expected = match self.at.checked_sub(1).map(|before| &self.function.code[before]) {
                    Some(Op::Call { base: last, .. }) if args == MULTI => last - base,
                    _ => args,
                };
                let quick = |&((_, _, count, gives), id): &(&(Quick, &str, u16, u16), &Option<StrId>)| {
                    name.is_some() && *id == name && *count == expected && (results <= *gives || results == MULTI)
                };
                let quick = QUICK.iter().zip(self.quick).position(|native| quick(&native));
                let (other, done) = (self.asm.label(), self.asm.label());
                if let Some(i) = quick {
                    if args == MULTI {
                        self.asm.li(T0, u32::from(expected));
                        self.asm.branch(Cond::Ne, COUNT, T0, other);
                    }
                    self.asm.near(LINK, self.routines.quick[i]);
                    if args == MULTI {
                        self.asm.jump(done);
                    }
                }
                self.asm.bind(other);
                if quick.is_none() || args == MULTI {
                    self.asm.near(LINK, self.routines.call);
                }
                self.asm.bind(done);
            }
            // `push_frame` shortened the stack for extra arguments: the
            // interpreter's return makes it whole again.
            Op::Return { base, count } if !self.function.vararg => {
                self.asm.addi_any(T1, A0, i32::from(base) * 8, T0);
                self.asm.li(PC, self.at as u32);
                self.count(count, 0);
                self.asm.near(ZERO, self.routines.give);
            }
            Op::NewCell { .. }
            | Op::Unary { .. }
            | Op::Return { .. }
            | Op::Closure { .. }
            | Op::SetList { .. }
            | Op::Vararg { .. } => return false,
        }
        true
    }

    /// Update `numbers` for what `op` wrote.
    fn forget(&mut self, op: &Op) {
        if let Op::GetGlobal { dst, key } = *op {
            self.called[usize::from(dst)] = Some(self.function.sites[usize::from(key)].key);
        }
        let mut operands = |left: Reg, right: Reg| {
            self.numbers[usize::from(left)] = true;
            self.numbers[usize::from(right)] = true;
        };
        match *op {
            Op::Add { left, right, .. } | Op::Sub { left, right, .. } | Op::Mul { left, right, .. } => operands(left, right),
            Op::Binary { op, left, right, .. } | Op::CompareJump { op, left, right, .. } if takes_numbers(op) => {
                operands(left, right);
            }
            Op::AddNumber { left, .. } | Op::SubNumber { left, .. } | Op::MulNumber { left, .. } => operands(left, left),
            Op::BinaryNumber { op, left, .. } | Op::CompareNumberJump { op, left, .. } if takes_numbers(op) => {
                operands(left, left);
            }
            _ => {}
        }
        let (from, count, number) = match *op {
            Op::Move { dst, src } => (dst, 1, self.numbers[usize::from(src)]),
            Op::LoadNumber { dst, .. }
            | Op::Add { dst, .. }
            | Op::Sub { dst, .. }
            | Op::Mul { dst, .. }
            | Op::AddNumber { dst, .. }
            | Op::SubNumber { dst, .. }
            | Op::MulNumber { dst, .. } => (dst, 1, true),
            Op::Binary { op, dst, .. } | Op::BinaryNumber { op, dst, .. } => (dst, 1, gives_number(op)),
            Op::Unary { op, dst, .. } => (dst, 1, !matches!(op, UnOp::Not)),
            Op::LoadNil { dst, count } => (dst, usize::from(count), false),
            Op::LoadBool { dst, .. }
            | Op::LoadConst { dst, .. }
            | Op::GetCell { dst, .. }
            | Op::GetUpvalue { dst, .. }
            | Op::GetGlobal { dst, .. }
            | Op::GetField { dst, .. }
            | Op::GetIndex { dst, .. }
            | Op::NewTable { dst, .. } => (dst, 1, false),
            Op::NewCell { slot } | Op::SetCell { slot, .. } => (slot, 1, false),
            Op::Method { base, .. } => (base, 2, false),
            Op::ForPrep { base, .. } => (base, 3, true),
            Op::ForTest { base, .. } => (base + 2, 1, false),
            // Everything from there on, or cells anywhere.
            Op::Call { base, .. } | Op::Vararg { dst: base, .. } => (base, usize::MAX, false),
            Op::Closure { .. } | Op::Return { .. } => (0, usize::MAX, false),
            Op::SetUpvalue { .. }
            | Op::SetGlobal { .. }
            | Op::SetField { .. }
            | Op::SetIndex { .. }
            | Op::SetList { .. }
            | Op::Jump { .. }
            | Op::CompareJump { .. }
            | Op::CompareNumberJump { .. }
            | Op::JumpIf { .. }
            | Op::JumpIfNot { .. }
            | Op::ForLoop { .. } => return,
        };
        for known in self.numbers.iter_mut().skip(usize::from(from)).take(count) {
            *known = number;
        }
    }
}

/// Operators on two numbers that take a few instructions.
fn is_quick(op: BinOp) -> bool {
    use BinOp::{Add, BAnd, BOr, BXor, Eq, Ge, Gt, Le, Lt, Mul, Ne, Sub};
    matches!(op, Add | Sub | Mul | BAnd | BOr | BXor | Eq | Ne | Lt | Le | Gt | Ge)
}

/// Operators that only numbers have without metamethods or conversion.
pub fn takes_numbers(op: BinOp) -> bool {
    !matches!(op, BinOp::Concat | BinOp::Eq | BinOp::Ne | BinOp::And | BinOp::Or)
}

/// Whether the operator gives a number, for operands without metamethods.
fn gives_number(op: BinOp) -> bool {
    use BinOp::{And, Concat, Eq, Ge, Gt, Le, Lt, Ne, Or};
    !matches!(op, Concat | Eq | Ne | Lt | Le | Gt | Ge | And | Or)
}

fn target(op: &Op) -> Option<usize> {
    match *op {
        Op::Jump { target }
        | Op::CompareJump { target, .. }
        | Op::CompareNumberJump { target, .. }
        | Op::JumpIf { target, .. }
        | Op::JumpIfNot { target, .. }
        | Op::ForPrep { exit: target, .. }
        | Op::ForLoop { body: target, .. }
        | Op::ForTest { exit: target, .. } => Some(target as usize),
        _ => None,
    }
}
