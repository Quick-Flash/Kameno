/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The bytecode interpreter.
//!
//! Every value a running program holds is in a register of the value
//! stack, so the collector can run at any instruction. Calls from Lua to
//! Lua push a frame and stay in the same loop; only natives calling back
//! into Lua (`foreach`, metamethods) nest it. A coroutine is its own value
//! stack and frames, swapped in while it runs.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::{Capture, Proto, UnOp};
use crate::compile::{Function, MULTI, Op, compile};
use crate::fix::Fix;
use crate::lexer::BinOp;
use crate::machine::Machine;
use crate::operators::{Found, arith};
#[cfg(feature = "jit")]
use crate::value::tag;
use crate::value::{CellId, Closure, FuncId, Heap, StrId, TableId, ThreadId, Value, is_object};

pub use crate::operators::{
    append_string, logical_shift_right, shift_left, shift_right, to_number,
};

pub type Result<T> = core::result::Result<T, Error>;

/// A native function: reads `args` from the stack, pushes its results and
/// returns how many.
pub type NativeFn = fn(&mut Vm, Args) -> Result<usize>;

/// Where a native's arguments are on the stack.
#[derive(Clone, Copy, Debug)]
pub struct Args {
    pub base: usize,
    pub len: usize,
}

#[derive(Debug)]
pub struct Error {
    pub message: String,
    /// The message already says where it happened.
    located: bool,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Error {
            message: message.into(),
            located: false,
        }
    }
}

/// Deepest call nesting.
const MAX_DEPTH: usize = 400;
/// Deepest nesting of natives and metamethods that call back into Lua, each
/// of which takes stack of the host's (under 1 KB on the frame).
const MAX_NESTED: usize = 100;

/// A running function.
pub(crate) struct Frame {
    pub(crate) closure: FuncId,
    /// The closure's; the frame keeps it alive (see `collect_garbage`).
    pub(crate) function: *const Function,
    /// The closure's cells: its list never changes.
    pub(crate) upvalues: *const CellId,
    pub(crate) base: usize,
    pub(crate) pc: usize,
    /// While it calls: whether an operator met something else than numbers
    /// (see `jit::enters`).
    #[cfg(feature = "jit")]
    pub(crate) unsure: bool,
    /// While it calls: where generated code goes on after it, or 0 if the
    /// interpreter does.
    #[cfg(feature = "jit")]
    pub(crate) resume: u32,
    pub(crate) varargs: usize,
    pub(crate) vararg_count: usize,
    /// Where the results go, and how many the caller wants.
    pub(crate) result_at: usize,
    pub(crate) results: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Suspended,
    Running,
    /// Resumed another coroutine and waits for it.
    Normal,
    Dead,
}

/// A coroutine's own stack and frames, while it is not running.
pub struct Coroutine {
    pub(crate) stack: Vec<Value>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) function: Value,
    pub status: Status,
    /// Where the values passed to the next resume go: the yield call's
    /// result position and how many it wants.
    resume_at: Option<(usize, u16)>,
}

impl Coroutine {
    /// Values the collector must keep alive.
    pub(crate) fn roots(&self) -> impl Iterator<Item = Value> + '_ {
        self.stack
            .iter()
            .cloned()
            .chain(self.frames.iter().map(|f| Value::Function(f.closure)))
            .chain(core::iter::once(self.function.clone()))
    }
}

/// How `execute` stopped.
enum Exit {
    /// The entry frame returned this many values at its result position.
    Return(usize),
    /// The coroutine yielded; the values are in `transfer`.
    Yield,
}

/// The main program's or a coroutine's stack and frames, set aside while
/// a coroutine it resumed runs.
type Waiting = (Option<ThreadId>, Vec<Value>, Vec<Frame>);

/// Carts split the same constant texts every frame.
pub(crate) const SPLITS: usize = 64;

#[derive(Clone, Copy)]
pub(crate) struct Split {
    pub text: StrId,
    pub separator: Value,
    pub convert: bool,
    /// The result, once it was asked for twice; carts get copies.
    pub parts: Option<TableId>,
}

pub struct Vm {
    /// Translates programs, if the host gave it memory.
    #[cfg(feature = "jit")]
    pub(crate) jit: Option<crate::jit::Jit>,
    pub heap: Heap,
    pub globals: TableId,
    pub machine: Machine,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    /// Calls of `execute` that wait for an inner one.
    nested: usize,
    /// For natives to put a string together in.
    pub(crate) scratch: Vec<u8>,
    /// What `split` was asked last, by text.
    pub(crate) splits: [Option<Split>; SPLITS],
    waiting: Vec<Waiting>,
    running: Option<ThreadId>,
    /// Values passed out by `yield`.
    transfer: Vec<Value>,
    yield_request: bool,
    /// Defer soft-threshold collections to an embedding's safe boundary.
    defer_gc: bool,
    /// The cart called `run()`.
    pub(crate) restart: bool,
    /// What `run(text)` passed, for `stat(6)`.
    pub(crate) parameter: Vec<u8>,
    /// `load`: the cart asked for, and the one it can go back to.
    pub(crate) load: Option<(String, Option<String>)>,
    /// What `load` called this cart: empty for the one started first.
    pub(crate) cart_name: String,
    /// The cart that `extcmd("breadcrumb")` goes back to.
    pub(crate) came_from: Option<String>,
    /// The yield requested is `flip`'s.
    flipping: bool,
    /// Where the main program continues after a `flip`, like a
    /// coroutine's `resume_at`; its stack and frames stay in place.
    flipped_at: Option<(usize, u16)>,
}

impl Vm {
    pub fn new(machine: Machine) -> Self {
        let mut heap = Heap::default();
        let globals = heap.table_with_capacity(0, 0);
        Vm {
            #[cfg(feature = "jit")]
            jit: None,
            heap,
            globals,
            machine,
            stack: Vec::with_capacity(256),
            frames: Vec::new(),
            nested: 0,
            scratch: Vec::new(),
            splits: [None; SPLITS],
            waiting: Vec::new(),
            running: None,
            transfer: Vec::new(),
            yield_request: false,
            defer_gc: false,
            restart: false,
            parameter: Vec::new(),
            load: None,
            cart_name: String::new(),
            came_from: None,
            flipping: false,
            flipped_at: None,
        }
    }

    /// A new machine's `Vm` for the programs this one compiled.
    pub(crate) fn renew(&mut self, mut machine: Machine) -> Self {
        // Generated code has the address of the memory.
        core::mem::swap(&mut machine.mem, &mut self.machine.mem);
        machine.mem.copy_from_slice(&*self.machine.mem);
        let mut next = Vm::new(machine);
        next.heap.take_strings(&mut self.heap);
        #[cfg(feature = "jit")]
        {
            next.jit = self.jit.take();
        }
        debug_assert_eq!(next.globals, self.globals);
        next
    }

    pub(crate) fn compile(&mut self, main: &Proto) -> Result<Rc<Function>> {
        let function =
            compile(main, &mut self.heap).map_err(|e| Error::new(format!("line {}: {}", e.line, e.message)))?;
        #[cfg(feature = "jit")]
        self.keep_globals(&function);
        #[cfg(feature = "jit")]
        if let Some(jit) = &mut self.jit {
            jit.translate(&function, &mut self.heap, self.globals, self.machine.mem.as_ptr() as usize);
        }
        Ok(function)
    }

    /// Give the globals in `function` places that its generated code can
    /// rely on. After a restart the same calls give the same places.
    #[cfg(feature = "jit")]
    pub(crate) fn keep_globals(&mut self, function: &Function) {
        for op in &function.code {
            if let Op::GetGlobal { key, .. } | Op::SetGlobal { key, .. } = *op {
                let name = Value::Str(function.sites[usize::from(key)].key);
                self.heap.table_mut(self.globals).keep(name);
            }
        }
        for inner in &function.functions {
            self.keep_globals(inner);
        }
    }

    /// Compile and run a parsed chunk.
    pub fn run_main(&mut self, main: Rc<Proto>) -> Result<()> {
        let function = self.compile(&main)?;
        self.run_compiled(function)
    }

    pub(crate) fn run_compiled(&mut self, function: Rc<Function>) -> Result<()> {
        let closure = self.heap.new_closure(Closure { function, upvalues: Vec::new() });
        self.call_global_value(Value::Function(closure))
    }

    /// Like `run_compiled`, but `flip` can suspend it. Returns whether it
    /// finished; if not, `continue_main` goes on.
    pub(crate) fn start_compiled(&mut self, function: Rc<Function>) -> Result<bool> {
        let closure = self.heap.new_closure(Closure { function, upvalues: Vec::new() });
        self.start_suspendable(Value::Function(closure))
    }

    /// Call a global function if it exists; `flip` can suspend it. Returns
    /// whether it finished.
    pub fn start_global(&mut self, name: &[u8]) -> Result<bool> {
        match self.global(name) {
            Value::Nil => Ok(true),
            function => self.start_suspendable(function),
        }
    }

    fn start_suspendable(&mut self, function: Value) -> Result<bool> {
        self.stack.clear();
        self.stack.push(function);
        let outcome = self.start_coroutine();
        self.suspended_or_done(outcome)
    }

    /// Go on after a `flip`, if there was one; returns whether the program
    /// finished.
    pub fn continue_main(&mut self) -> Result<bool> {
        let Some((at, wanted)) = self.flipped_at.take() else { return Ok(true) };
        let outcome = self.continue_at(at, wanted, Vec::new());
        self.suspended_or_done(outcome)
    }

    fn suspended_or_done(&mut self, outcome: Result<Exit>) -> Result<bool> {
        if matches!(outcome, Ok(Exit::Yield)) {
            return Ok(false);
        }
        self.frames.clear();
        self.stack.clear();
        outcome.map(|_| true)
    }

    /// `flip()`: suspend the main program until the next frame. Inside a
    /// coroutine or a native's callback it does nothing.
    pub(crate) fn request_flip(&mut self) {
        if self.running.is_none() {
            self.yield_request = true;
            self.flipping = true;
        }
    }

    /// Call a global function with no arguments if it exists; returns
    /// whether it did.
    pub fn call_global(&mut self, name: &[u8]) -> Result<bool> {
        let function = self.global(name);
        if matches!(function, Value::Nil) {
            return Ok(false);
        }
        self.call_global_value(function)?;
        Ok(true)
    }

    fn call_global_value(&mut self, function: Value) -> Result<()> {
        let base = self.stack.len();
        self.stack.push(function);
        let result = self.call(base);
        self.stack.truncate(base);
        result.map(drop)
    }

    pub fn global(&self, name: &[u8]) -> Value {
        match self.heap.find_string(name) {
            Some(name) => self.heap.table(self.globals).get(&Value::Str(name)),
            None => Value::Nil,
        }
    }

    pub fn set_global(&mut self, name: &[u8], value: Value) {
        let name = self.heap.text(name);
        self.heap.table_mut(self.globals).set(name, value);
    }

    pub fn register(&mut self, name: &str, function: NativeFn) {
        self.set_global(name.as_bytes(), Value::Native(function));
    }

    pub fn collect_garbage(&mut self) {
        // Nothing else keeps their strings and tables.
        self.splits.fill(None);
        let active = core::iter::once(Value::Table(self.globals))
            .chain(
                self.stack
                    .iter()
                    .chain(&self.transfer)
                    .filter(|value| is_object(value))
                    .cloned(),
            )
            .chain(
                self.frames
                    .iter()
                    .map(|frame| Value::Function(frame.closure)),
            )
            .chain(self.running.map(Value::Thread));
        let waiting = self.waiting.iter().flat_map(|(thread, stack, frames)| {
            thread
                .map(Value::Thread)
                .into_iter()
                .chain(stack.iter().filter(|value| is_object(value)).cloned())
                .chain(frames.iter().map(|frame| Value::Function(frame.closure)))
        });
        self.heap.collect(active.chain(waiting));
    }

    /// Defer ordinary threshold collections until the embedding reaches a
    /// safe boundary. The VM still collects during execution if allocation
    /// grows one extra minimum batch past the threshold.
    pub fn set_gc_deferred(&mut self, deferred: bool) {
        self.defer_gc = deferred;
    }

    pub(crate) fn gc_deferred(&self) -> bool {
        self.defer_gc
    }

    /// Whether the heap has crossed its ordinary collection threshold.
    pub fn gc_pending(&self) -> bool {
        self.heap.wants_collection()
    }

    /// Do a small part of the next collection, if it is near; true if there
    /// is nothing to do now but [`Self::collect_pending_garbage`].
    pub fn prepare_collection(&mut self) -> bool {
        self.heap.mark_some(Value::Table(self.globals), 32)
    }

    /// Collect pending garbage at a safe boundary. Returns whether a
    /// collection ran.
    pub fn collect_pending_garbage(&mut self) -> bool {
        if !self.heap.wants_collection() {
            return false;
        }
        self.collect_garbage();
        true
    }

    fn collect_if_needed(&mut self) {
        if self.heap.wants_collection() && (!self.defer_gc || self.heap.must_collect_urgently()) {
            self.collect_garbage();
        }
    }

    pub fn error(&self, message: impl core::fmt::Display) -> Error {
        Error::new(format!("{message}"))
    }

    /// Say where an error happened: the function and line of `pc`.
    fn locate(&self, mut error: Error, function: &Function, pc: usize) -> Error {
        if !error.located {
            let line = function
                .lines
                .get(pc.saturating_sub(1))
                .copied()
                .unwrap_or(0);
            error.message = format!("{}:{}: {}", function.name, line, error.message);
            error.located = true;
        }
        error
    }

    // ---- Arguments and results for natives --------------------------------

    pub fn arg(&self, args: Args, i: usize) -> Value {
        if i < args.len {
            self.stack[args.base + i].clone()
        } else {
            Value::Nil
        }
    }

    pub fn arg_ref(&self, args: Args, i: usize) -> Option<&Value> {
        (i < args.len).then(|| &self.stack[args.base + i])
    }

    /// A number argument; nil and non-numbers are zero.
    pub fn num(&self, args: Args, i: usize) -> Fix {
        self.opt_num(args, i).unwrap_or(Fix::ZERO)
    }

    pub fn int(&self, args: Args, i: usize) -> i32 {
        self.num(args, i).floor()
    }

    pub fn opt_num(&self, args: Args, i: usize) -> Option<Fix> {
        match self.arg_ref(args, i)? {
            Value::Num(n) => Some(*n),
            Value::Str(_) => to_number(&self.heap, self.arg_ref(args, i)?),
            Value::Bool(b) => Some(if *b { Fix::ONE } else { Fix::ZERO }),
            _ => None,
        }
    }

    /// The first `N` arguments, if all are there and are numbers: cheaper
    /// than one at a time, for what games call thousands of times a frame.
    #[inline(always)]
    pub fn numbers<const N: usize>(&self, args: Args) -> Option<[Fix; N]> {
        if args.len < N {
            return None;
        }
        let mut numbers = [Fix::ZERO; N];
        for (number, value) in numbers.iter_mut().zip(self.stack.get(args.base..args.base + N)?) {
            let Value::Num(n) = value else { return None };
            *number = *n;
        }
        Some(numbers)
    }

    pub fn opt_int(&self, args: Args, i: usize) -> Option<i32> {
        self.opt_num(args, i).map(Fix::floor)
    }

    pub fn table_arg(&self, args: Args, i: usize) -> Option<TableId> {
        match self.arg_ref(args, i) {
            Some(Value::Table(t)) => Some(*t),
            _ => None,
        }
    }

    pub fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    pub fn ret(&mut self, value: Value) -> Result<usize> {
        self.stack.push(value);
        Ok(1)
    }

    pub fn ret_text(&mut self, bytes: &[u8]) -> Result<usize> {
        let text = self.heap.text(bytes);
        self.ret(text)
    }

    pub fn ret_num(&mut self, value: Fix) -> Result<usize> {
        self.ret(Value::Num(value))
    }

    /// Call `function` with `args` from a native; the results are pushed
    /// and their count returned.
    pub fn call_function(&mut self, function: Value, args: &[Value]) -> Result<usize> {
        let base = self.stack.len();
        self.stack.push(function);
        self.stack.extend_from_slice(args);
        self.call(base)
    }

    /// Call and keep only the first result.
    pub fn call_one(&mut self, function: Value, args: &[Value]) -> Result<Value> {
        let base = self.stack.len();
        let count = self.call_function(function, args)?;
        let value = if count > 0 {
            core::mem::take(&mut self.stack[base])
        } else {
            Value::Nil
        };
        self.stack.truncate(base);
        Ok(value)
    }

    pub fn stack_len(&self) -> usize {
        self.stack.len()
    }

    pub fn truncate(&mut self, len: usize) {
        self.stack.truncate(len);
    }

    pub fn stack_value(&self, i: usize) -> Value {
        self.stack.get(i).cloned().unwrap_or_default()
    }

    // ---- Calls ---------------------------------------------------------------

    /// Call `stack[at]` with the values above it as arguments; the results
    /// replace them, starting at `at`.
    pub fn call(&mut self, at: usize) -> Result<usize> {
        let args = self.stack.len() - at - 1;
        match self.stack[at].clone() {
            Value::Native(native) => {
                let count = native(
                    self,
                    Args {
                        base: at + 1,
                        len: args,
                    },
                )?;
                if core::mem::take(&mut self.yield_request)
                    && !core::mem::take(&mut self.flipping)
                {
                    return Err(Error::new("attempt to yield across a native call"));
                }
                Ok(self.move_results(at, self.stack.len() - count, count))
            }
            Value::Function(id) => {
                if self.nested >= MAX_NESTED {
                    return Err(Error::new("stack overflow"));
                }
                let entry = self.frames.len();
                self.push_frame(id, at, args, MULTI)?;
                self.nested += 1;
                let outcome = self.execute(entry, false, 0);
                self.nested -= 1;
                match outcome {
                    Ok(Exit::Return(count)) => Ok(count),
                    Ok(Exit::Yield) => unreachable!("only a coroutine's own loop yields"),
                    Err(error) => {
                        self.frames.truncate(entry);
                        self.stack.truncate(at);
                        Err(error)
                    }
                }
            }
            other => {
                let handler = self.metamethod(&other, b"__call");
                if matches!(handler, Value::Nil) {
                    return Err(Error::new(format!(
                        "attempt to call a {} value",
                        other.type_name()
                    )));
                }
                self.stack[at] = handler;
                self.stack.insert(at + 1, other);
                self.call(at)
            }
        }
    }

    /// Move `count` values at `from` down to `to` and drop everything above.
    fn move_results(&mut self, to: usize, from: usize, count: usize) -> usize {
        if from != to {
            for i in 0..count {
                self.stack[to + i] = core::mem::take(&mut self.stack[from + i]);
            }
        }
        self.stack.truncate(to + count);
        count
    }

    /// Start closure `id` called at `at` with `args` arguments above it.
    fn push_frame(&mut self, id: FuncId, at: usize, args: usize, results: u16) -> Result<()> {
        if self.frames.len() >= MAX_DEPTH {
            return Err(Error::new("stack overflow"));
        }
        let callee = self.heap.closure(id);
        let (function, upvalues) = (Rc::as_ptr(&callee.function), callee.upvalues.as_ptr());
        // SAFETY: the callee is on the stack at `at`, and nothing is
        // collected before its frame is there.
        let code = unsafe { &*function };
        let first_arg = at + 1;
        let params = usize::from(code.params);
        let (base, varargs, vararg_count) = if code.vararg && args > params {
            // The extra arguments stay where they are; the parameters are
            // copied above them, where the frame's registers start.
            self.stack.truncate(first_arg + args);
            let base = self.stack.len();
            for i in 0..params {
                let value = self.stack[first_arg + i].clone();
                self.stack.push(value);
            }
            (base, first_arg + params, args - params)
        } else {
            // Missing arguments are nil. Registers past the parameters may
            // hold the caller's old temporaries: the compiler writes every
            // local and temporary before reading it.
            let needed = first_arg + usize::from(code.registers);
            if self.stack.len() < needed {
                self.stack.resize(needed, Value::Nil);
            }
            for value in &mut self.stack[first_arg + args.min(params)..first_arg + params] {
                *value = Value::Nil;
            }
            (first_arg, 0, 0)
        };
        let needed = base + usize::from(code.registers);
        if self.stack.len() < needed {
            self.stack.resize(needed, Value::Nil);
        }
        for &slot in &code.param_cells {
            let slot = base + usize::from(slot);
            let value = core::mem::take(&mut self.stack[slot]);
            self.stack[slot] = Value::Cell(self.heap.new_cell(value));
        }
        self.frames.push(Frame {
            closure: id,
            function,
            upvalues,
            base,
            pc: 0,
            #[cfg(feature = "jit")]
            unsure: false,
            #[cfg(feature = "jit")]
            resume: 0,
            varargs,
            vararg_count,
            result_at: at,
            results,
        });
        Ok(())
    }

    /// Place a call's `count` results (at `result_at`) as the caller wants
    /// them: exactly `wanted`, or all of them, returning the new top. The
    /// stack ends at `stack_end`, or where they do if that is later.
    #[inline(always)]
    fn adjust_results(
        &mut self,
        result_at: usize,
        count: usize,
        wanted: u16,
        stack_end: usize,
    ) -> usize {
        let wanted = if wanted == MULTI { count } else { usize::from(wanted) };
        let top = result_at + wanted;
        let end = top.max(stack_end);
        if self.stack.len() > end {
            self.stack.truncate(end);
        } else if self.stack.len() < end {
            self.stack.resize(end, Value::Nil);
        }
        for i in count..wanted {
            self.stack[result_at + i] = Value::Nil;
        }
        top
    }

    /// Tell generated code where a table has a key that is not in code.
    #[cfg(feature = "jit")]
    pub(crate) fn remember(&mut self, object: Value, index: Value) {
        // Generated code looks for numbers itself.
        if let Value::Str(name) = index
            && let Value::Table(t) = object
            && let Some(jit) = &mut self.jit
        {
            let (keys, at) = self.heap.table(t).place(index);
            jit.remember(keys, tag::STR, name.word(), at);
        }
    }

    fn cell_at(&mut self, index: usize) -> CellId {
        match &self.stack[index] {
            Value::Cell(cell) => *cell,
            // Reached by a jump past the declaration: make the cell now.
            other => {
                let cell = self.heap.new_cell(other.clone());
                self.stack[index] = Value::Cell(cell);
                cell
            }
        }
    }

    /// Run frames from the top one until frame `entry` returns (or the
    /// coroutine yields, when `resumable`). `top` is the dynamic top to
    /// start with, for resuming into a call that wants all its results.
    fn execute(&mut self, entry: usize, resumable: bool, top: usize) -> Result<Exit> {
        let mut top = top;
        #[cfg(feature = "jit")]
        let entry_frame = entry;
        let Some(frame) = self.frames.last() else {
            return Ok(Exit::Return(0));
        };
        // The host may have moved to another core since the last frame.
        #[cfg(feature = "jit")]
        if let Some(jit) = &mut self.jit {
            jit.prepare();
        }
        // SAFETY: here and in `enter_top_frame`, `Frame::function` is good
        // while the frame is there.
        let mut function: &Function = unsafe { &*frame.function };
        #[allow(unused_assignments)]
        let mut closure = frame.closure;
        let mut upvalues = frame.upvalues;
        let mut base = frame.base;
        let mut pc = frame.pc;
        #[cfg(feature = "jit")]
        let mut entries = entries_of(function);
        #[cfg(feature = "jit")]
        let mut unsure = frame.unsure;
        macro_rules! unsure {
            () => {
                #[cfg(feature = "jit")]
                {
                    unsure = true;
                }
            };
        }
        // SAFETY of both: the stack holds the running frame's registers
        // whole (`push_frame` and `adjust_results` see to it, and a native
        // leaves the stack no shorter), and `compile` counts every register
        // an instruction names here into `Function::registers`.
        macro_rules! reg {
            ($r:expr) => {{
                let at = base + usize::from($r);
                debug_assert!(at < self.stack.len());
                &*unsafe { self.stack.get_unchecked(at) }
            }};
        }
        macro_rules! set {
            ($r:expr) => {
                *{
                    let at = base + usize::from($r);
                    debug_assert!(at < self.stack.len());
                    unsafe { self.stack.get_unchecked_mut(at) }
                }
            };
        }
        macro_rules! upvalue {
            ($index:expr) => {{
                debug_assert!(usize::from($index) < self.heap.closure(closure).upvalues.len());
                // SAFETY: `Op::Closure` makes one cell for each capture, and
                // the compiler numbers upvalues by capture.
                unsafe { *upvalues.add(usize::from($index)) }
            }};
        }
        macro_rules! arithmetic {
            ($op:expr, $method:ident, $dst:expr, $left:expr, $right:expr) => {{
                if let (Value::Num(a), Value::Num(b)) = (reg!($left), $right) {
                    let number = a.$method(*b);
                    set!($dst).set_num(number);
                } else {
                    let (a, b) = (*reg!($left), $right.clone());
                    unsure!();
                    if matches!(a, Value::Table(_)) || matches!(b, Value::Table(_)) {
                        let handler = self.arithmetic_handler($op, &a, &b);
                        if let Value::Function(id) = handler {
                            enter_handler!(id, [a, b], $dst);
                            continue;
                        }
                    }
                    set!($dst) = check!(self.binary($op, a, b));
                }
            }};
        }
        macro_rules! fail {
            ($e:expr) => {{
                let error = $e;
                return Err(self.locate(error, function, pc));
            }};
        }
        macro_rules! check {
            ($e:expr) => {
                match $e {
                    Ok(value) => value,
                    Err(error) => fail!(error),
                }
            };
        }
        macro_rules! enter_top_frame {
            () => {{
                let Some(frame) = self.frames.last() else {
                    unreachable!("a frame runs")
                };
                function = unsafe { &*frame.function };
                closure = frame.closure;
                upvalues = frame.upvalues;
                base = frame.base;
                pc = frame.pc;
                #[cfg(feature = "jit")]
                {
                    entries = entries_of(function);
                    unsure = frame.unsure;
                }
            }};
        }
        // Before another frame runs. SAFETY: there is an entry for each
        // instruction, and none that calls is the last.
        macro_rules! leave_frame {
            () => {
                if let Some(frame) = self.frames.last_mut() {
                    frame.pc = pc;
                    #[cfg(feature = "jit")]
                    {
                        let next = if entries.is_null() { 0 } else { unsafe { *entries.add(pc) } };
                        let enters = crate::jit::enters(next, unsure);
                        frame.resume = if enters { crate::jit::address(next) } else { 0 };
                        frame.unsure = unsure && !enters;
                    }
                }
            };
        }
        // Call a metamethod above this frame's registers, for one result in
        // register `$dst`.
        macro_rules! enter_handler {
            ($id:expr, $args:expr, $dst:expr) => {{
                leave_frame!();
                let at = base + usize::from(function.registers);
                if self.stack.len() < at + 3 {
                    self.stack.resize(at + 3, Value::Nil);
                }
                self.stack[at] = Value::Function($id);
                self.stack[at + 1..at + 3].copy_from_slice(&$args);
                check!(self.push_frame($id, at, 2, 1));
                if let Some(frame) = self.frames.last_mut() {
                    frame.result_at = base + usize::from($dst);
                }
                self.collect_if_needed();
                enter_top_frame!();
            }};
        }
        // Call the native function at `$at` of the stack with the values
        // after it.
        macro_rules! call_native {
            ($native:expr, $at:expr, $args:expr, $results:expr, $frame_end:expr) => {{
                let (at, args, results, frame_end) = ($at, $args, $results, $frame_end);
                // The native pushes its results above all
                // that is there: this frame's registers, and
                // what calls before left above them.
                let stack_end = self.stack.len().max(frame_end);
                let count = check!($native(
                    self,
                    Args {
                        base: at + 1,
                        len: args
                    }
                ));
                let from = self.stack.len() - count;
                for i in 0..count {
                    self.stack[at + i] = core::mem::take(&mut self.stack[from + i]);
                }
                let flipping = core::mem::take(&mut self.flipping);
                if core::mem::take(&mut self.yield_request)
                    && (resumable || !flipping)
                {
                    if !resumable {
                        fail!(Error::new("attempt to yield across a native call"));
                    }
                    // The yielded values go to the resumer;
                    // the next resume's values become this
                    // call's results.
                    self.transfer.clear();
                    for i in 0..count {
                        let value = core::mem::take(&mut self.stack[at + i]);
                        self.transfer.push(value);
                    }
                    self.stack.truncate(frame_end);
                    match self.running {
                        Some(id) => {
                            self.heap.coroutine_mut(id).resume_at =
                                Some((at, results));
                        }
                        None => self.flipped_at = Some((at, results)),
                    }
                    return Ok(Exit::Yield);
                }
                top = self.adjust_results(at, count, results, stack_end);
                self.collect_if_needed();
            }};
        }
        #[cfg(feature = "jit")]
        let mut resume = 0;
        loop {
            #[cfg(feature = "jit")]
            if !entries.is_null() {
                let entry = match core::mem::take(&mut resume) {
                    // SAFETY: there is an entry for each instruction.
                    0 => unsafe { *entries.add(pc) },
                    resume => resume,
                };
                if crate::jit::enters(entry, unsure)
                    && let Some(jit) = &mut self.jit
                {
                    let frames = self.frames.as_mut_ptr();
                    let stack = self.stack.as_mut_ptr();
                    let call;
                    // SAFETY: the stack holds the frame's registers whole
                    // (see `reg`), generated code allocates nothing, and it
                    // makes and leaves frames only between `entry` and the
                    // vector's capacity.
                    unsafe {
                        let frame = frames.add(self.frames.len() - 1);
                        (*frame).unsure = false;
                        let mut view = crate::jit::View {
                            upvalues,
                            stack,
                            stack_end: stack.add(self.stack.len()),
                            frame,
                            top: stack.wrapping_add(top),
                            floor: frames.add(entry_frame),
                            frames_end: frames.add(self.frames.capacity().min(MAX_DEPTH)),
                            globals: self.heap.table(self.globals).places(),
                            rng: self.machine.rng.as_mut_ptr(),
                            plain: &self.machine.plain,
                            ..self.heap.view(self.defer_gc)
                        };
                        pc = jit.run(entry, stack.add(base), &mut view);
                        call = view.call;
                        top = (view.top as usize - stack as usize) / size_of::<Value>();
                        self.frames.set_len(view.frame.offset_from(frames) as usize + 1);
                        let frame = &*view.frame;
                        function = &*frame.function;
                        (closure, upvalues) = (frame.closure, frame.upvalues);
                        (base, unsure) = (frame.base, frame.unsure);
                    }
                    entries = entries_of(function);
                    if pc & crate::jit::CALLS_NATIVE != 0 {
                        // Neither the instruction nor where its successor
                        // starts need to be looked up.
                        pc &= !crate::jit::CALLS_NATIVE;
                        if let Some(frame) = self.frames.last_mut() {
                            frame.pc = pc;
                            frame.resume = call.resume;
                        }
                        let at = (call.at as usize - stack as usize) / size_of::<Value>();
                        let Value::Native(native) = self.stack[at] else {
                            unreachable!("generated code saw a native function")
                        };
                        let frame_end = base + usize::from(function.registers);
                        call_native!(native, at, call.args as usize, call.results as u16, frame_end);
                        resume = call.resume;
                        continue;
                    }
                }
            }
            debug_assert!(pc < function.code.len());
            // SAFETY: jumps land on instructions, and the last is a return.
            let op = unsafe { *function.code.get_unchecked(pc) };
            pc += 1;
            match op {
                Op::Move { dst, src } => set!(dst) = *reg!(src),
                Op::LoadNil { dst, count } => {
                    for i in 0..count {
                        set!(dst + i) = Value::Nil;
                    }
                }
                Op::LoadBool { dst, value } => set!(dst) = Value::Bool(value),
                Op::LoadNumber { dst, value } => set!(dst) = Value::Num(value),
                Op::LoadConst { dst, index } => {
                    set!(dst) = function.constants[usize::from(index)].clone()
                }
                Op::NewCell { slot } => {
                    let value = core::mem::take(&mut set!(slot));
                    set!(slot) = Value::Cell(self.heap.new_cell(value));
                    self.collect_if_needed();
                }
                Op::GetCell { dst, slot } => {
                    set!(dst) = match reg!(slot) {
                        Value::Cell(cell) => self.heap.cell(*cell).clone(),
                        other => other.clone(),
                    };
                }
                Op::SetCell { slot, src } => {
                    let value = *reg!(src);
                    let cell = self.cell_at(base + usize::from(slot));
                    *self.heap.cell_mut(cell) = value;
                }
                Op::GetUpvalue { dst, index } => {
                    let cell = upvalue!(index);
                    set!(dst) = self.heap.cell(cell).clone();
                }
                Op::SetUpvalue { index, src } => {
                    let cell = upvalue!(index);
                    *self.heap.cell_mut(cell) = *reg!(src);
                }
                Op::GetGlobal { dst, key } => {
                    let site = &function.sites[usize::from(key)];
                    let globals = self.heap.table(self.globals);
                    set!(dst) = globals.get_hinted(site.key, &site.hint);
                }
                Op::SetGlobal { key, src } => {
                    let value = *reg!(src);
                    let site = &function.sites[usize::from(key)];
                    let globals = self.heap.table_mut(self.globals);
                    globals.set_hinted(site.key, value, &site.hint);
                }
                Op::GetField { dst, object, key } => {
                    let site = &function.sites[usize::from(key)];
                    // A field of a table without a metatable needs no call.
                    let fast = match reg!(object) {
                        Value::Table(t) => {
                            let table = self.heap.table(*t);
                            let value = table.get_hinted(site.key, &site.hint);
                            (!matches!(value, Value::Nil) || table.meta.is_none()).then_some(value)
                        }
                        _ => None,
                    };
                    set!(dst) = match fast {
                        Some(value) => value,
                        None => {
                            let object = *reg!(object);
                            let found = self
                                .find_site(&object, site)
                                .map_err(|e| field_error(e, self.heap.string(site.key)));
                            match check!(found) {
                                Found::Value(value) => value,
                                Found::Call(Value::Function(id), args) => {
                                    enter_handler!(id, args, dst);
                                    continue;
                                }
                                Found::Call(handler, args) => check!(self.call_one(handler, &args)),
                            }
                        }
                    };
                }
                Op::SetField { object, key, src } => {
                    let site = &function.sites[usize::from(key)];
                    let value = *reg!(src);
                    let stored = match *reg!(object) {
                        Value::Table(t) => {
                            let table = self.heap.table_mut(t);
                            if table.meta.is_none() {
                                table.set_field(site, value);
                                true
                            } else {
                                // `__newindex` is for keys without a value.
                                table.replace_hinted(site.key, value, &site.hint)
                            }
                        }
                        _ => false,
                    };
                    if !stored {
                        check!(self.set_index(*reg!(object), Value::Str(site.key), value));
                    }
                }
                Op::GetIndex { dst, object, index } => {
                    // An array item of a table without a metatable.
                    let fast = match (reg!(object), reg!(index)) {
                        (Value::Table(t), Value::Num(n)) if n.0 & 0xffff == 0 && n.0 > 0 => {
                            let table = self.heap.table(*t);
                            match table.array.get((n.0 >> 16) as usize - 1) {
                                Some(value)
                                    if !matches!(value, Value::Nil) || table.meta.is_none() =>
                                {
                                    Some(value.clone())
                                }
                                _ => None,
                            }
                        }
                        _ => None,
                    };
                    set!(dst) = match fast {
                        Some(value) => value,
                        None => {
                            let (object, index) = (*reg!(object), *reg!(index));
                            #[cfg(feature = "jit")]
                            self.remember(object, index);
                            match check!(self.find_index(&object, &index)) {
                                Found::Value(value) => value,
                                Found::Call(Value::Function(id), args) => {
                                    enter_handler!(id, args, dst);
                                    continue;
                                }
                                Found::Call(handler, args) => check!(self.call_one(handler, &args)),
                            }
                        }
                    };
                }
                Op::SetIndex { object, index, src } => {
                    let value = *reg!(src);
                    let stored = match (reg!(object), reg!(index)) {
                        (Value::Table(t), Value::Num(n)) => {
                            let (t, n) = (*t, *n);
                            self.heap.table_mut(t).replace_item(n, value)
                        }
                        _ => false,
                    };
                    if !stored {
                        let (object, index) = (*reg!(object), *reg!(index));
                        check!(self.set_index(object, index, value));
                        #[cfg(feature = "jit")]
                        self.remember(object, index);
                    }
                }
                Op::Binary {
                    op,
                    dst,
                    left,
                    right,
                } => {
                    if let (Value::Num(a), Value::Num(b)) = (reg!(left), reg!(right))
                        && let Some(number) = quick_arith(op, *a, *b)
                    {
                        set!(dst).set_num(number);
                        continue;
                    }
                    if let (Value::Num(a), Value::Num(b)) = (reg!(left), reg!(right))
                        && let Some(truth) = quick_compare(op, *a, *b)
                    {
                        set!(dst) = Value::Bool(truth);
                        continue;
                    }
                    let fast = match (reg!(left), reg!(right)) {
                        (Value::Num(a), Value::Num(b)) => arith(op, *a, *b),
                        // Equality needs a metamethod only for two different tables.
                        (a, b)
                            if matches!(op, BinOp::Eq | BinOp::Ne)
                                && !(matches!((a, b), (Value::Table(_), Value::Table(_)))
                                    && !a.raw_eq(b)) =>
                        {
                            Some(Value::Bool(a.raw_eq(b) == (op == BinOp::Eq)))
                        }
                        _ => None,
                    };
                    set!(dst) = match fast {
                        Some(value) => value,
                        None => {
                            let (a, b) = (*reg!(left), *reg!(right));
                            if !matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Concat) {
                                unsure!();
                            }
                            check!(self.binary(op, a, b))
                        }
                    };
                    if op == BinOp::Concat {
                        self.collect_if_needed();
                    }
                }
                Op::BinaryNumber {
                    op,
                    dst,
                    left,
                    right,
                } => {
                    if let Value::Num(a) = reg!(left) {
                        let a = *a;
                        if let Some(number) = quick_arith(op, a, right) {
                            set!(dst).set_num(number);
                            continue;
                        }
                        if let Some(truth) = quick_compare(op, a, right) {
                            set!(dst) = Value::Bool(truth);
                            continue;
                        }
                    }
                    let fast = match reg!(left) {
                        Value::Num(a) => arith(op, *a, right),
                        _ => None,
                    };
                    set!(dst) = match fast {
                        Some(value) => value,
                        None => {
                            let a = *reg!(left);
                            if !matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Concat) {
                                unsure!();
                            }
                            check!(self.binary(op, a, Value::Num(right)))
                        }
                    };
                }
                Op::Add { dst, left, right } => {
                    arithmetic!(BinOp::Add, add, dst, left, reg!(right))
                }
                Op::Sub { dst, left, right } => {
                    arithmetic!(BinOp::Sub, sub, dst, left, reg!(right))
                }
                Op::Mul { dst, left, right } => {
                    arithmetic!(BinOp::Mul, mul, dst, left, reg!(right))
                }
                Op::AddNumber { dst, left, right } => {
                    arithmetic!(BinOp::Add, add, dst, left, &Value::Num(right))
                }
                Op::SubNumber { dst, left, right } => {
                    arithmetic!(BinOp::Sub, sub, dst, left, &Value::Num(right))
                }
                Op::MulNumber { dst, left, right } => {
                    arithmetic!(BinOp::Mul, mul, dst, left, &Value::Num(right))
                }
                Op::Unary { op, dst, src } => {
                    let value = *reg!(src);
                    if !matches!(value, Value::Num(_)) && !matches!(op, UnOp::Not) {
                        unsure!();
                    }
                    set!(dst) = check!(self.unary(op, value));
                }
                Op::Jump { target } => pc = target as usize,
                Op::CompareJump {
                    op,
                    left,
                    right,
                    when,
                    outcomes,
                    target,
                } => {
                    let truth = match (reg!(left), reg!(right)) {
                        (Value::Num(a), Value::Num(b)) => {
                            if outcomes >> order(*a, *b) & 1 != 0 {
                                pc = target as usize;
                            }
                            continue;
                        }
                        (a, b)
                            if matches!(op, BinOp::Eq | BinOp::Ne)
                                && !(matches!((a, b), (Value::Table(_), Value::Table(_)))
                                    && !a.raw_eq(b)) =>
                        {
                            Some(a.raw_eq(b) == (op == BinOp::Eq))
                        }
                        _ => None,
                    };
                    let truth = match truth {
                        Some(truth) => truth,
                        None => {
                            let (a, b) = (*reg!(left), *reg!(right));
                            if !matches!(op, BinOp::Eq | BinOp::Ne) {
                                unsure!();
                            }
                            check!(self.binary(op, a, b)).truthy()
                        }
                    };
                    if truth == when {
                        pc = target as usize;
                    }
                }
                Op::CompareNumberJump {
                    op,
                    left,
                    right,
                    when,
                    outcomes,
                    target,
                } => {
                    let right = function.numbers[usize::from(right)];
                    if let Value::Num(a) = reg!(left) {
                        if outcomes >> order(*a, right) & 1 != 0 {
                            pc = target as usize;
                        }
                        continue;
                    }
                    let a = *reg!(left);
                    if !matches!(op, BinOp::Eq | BinOp::Ne) {
                        unsure!();
                    }
                    if check!(self.binary(op, a, Value::Num(right))).truthy() == when {
                        pc = target as usize;
                    }
                }
                Op::JumpIf { cond, target } => {
                    if reg!(cond).truthy() {
                        pc = target as usize;
                    }
                }
                Op::JumpIfNot { cond, target } => {
                    if !reg!(cond).truthy() {
                        pc = target as usize;
                    }
                }
                Op::Method {
                    base: at,
                    object,
                    key,
                } => {
                    let object = *reg!(object);
                    let method = check!(self.index_site(&object, &function.sites[usize::from(key)]));
                    set!(at + 1) = object;
                    set!(at) = method;
                }
                Op::Call {
                    base: at,
                    args,
                    results,
                } => {
                    let register = usize::from(at);
                    let at = base + register;
                    let mut args = if args == MULTI {
                        top - at - 1
                    } else {
                        usize::from(args)
                    };
                    leave_frame!();
                    let frame_end = base + usize::from(function.registers);
                    loop {
                        match self.stack[at].clone() {
                            Value::Function(id) => {
                                let callee = self.heap.closure(id);
                                let code = Rc::as_ptr(&callee.function);
                                let cells = callee.upvalues.as_ptr();
                                // SAFETY: as in `push_frame`.
                                let called = unsafe { &*code };
                                let params = usize::from(called.params);
                                let first = at + 1;
                                if called.plain
                                    && self.frames.len() < MAX_DEPTH
                                    && self.stack.len() >= first + usize::from(called.registers).max(args)
                                {
                                    for i in args..params {
                                        self.stack[first + i] = Value::Nil;
                                    }
                                    self.frames.push(Frame {
                                        closure: id,
                                        function: code,
                                        upvalues: cells,
                                        base: first,
                                        pc: 0,
                                        #[cfg(feature = "jit")]
                                        unsure: false,
                                        #[cfg(feature = "jit")]
                                        resume: 0,
                                        varargs: 0,
                                        vararg_count: 0,
                                        result_at: at,
                                        results,
                                    });
                                    self.collect_if_needed();
                                    (function, closure, upvalues) = (called, id, cells);
                                    (base, pc) = (first, 0);
                                    #[cfg(feature = "jit")]
                                    {
                                        entries = entries_of(function);
                                        unsure = false;
                                    }
                                } else {
                                    check!(self.push_frame(id, at, args, results));
                                    self.collect_if_needed();
                                    enter_top_frame!();
                                }
                            }
                            Value::Native(native) => {
                                call_native!(native, at, args, results, frame_end);
                            }
                            other => {
                                let handler = self.metamethod(&other, b"__call");
                                if matches!(handler, Value::Nil) {
                                    fail!(call_error(&self.heap, &other, function, pc, register));
                                }
                                self.stack.truncate(at + 1 + args);
                                self.stack[at] = handler;
                                self.stack.insert(at + 1, other);
                                args += 1;
                                continue;
                            }
                        }
                        break;
                    }
                }
                Op::Return { base: from, count } => {
                    let from = base + usize::from(from);
                    let count = if count == MULTI {
                        top - from
                    } else {
                        usize::from(count)
                    };
                    let Some(frame) = self.frames.pop() else {
                        unreachable!("returning from a frame")
                    };
                    let (result_at, wanted) = (frame.result_at, frame.results);
                    if self.stack.len() < from + count {
                        self.stack.resize(from + count, Value::Nil);
                    }
                    // No more than wanted: a metamethod's result may go right
                    // before other registers.
                    for i in 0..count.min(usize::from(wanted)) {
                        self.stack[result_at + i] = self.stack[from + i];
                    }
                    if self.frames.len() == entry {
                        self.stack.truncate(result_at + count);
                        return Ok(Exit::Return(count));
                    }
                    enter_top_frame!();
                    // The callee's registers stay: the next call needs them.
                    let stack_end = self.stack.len().max(base + usize::from(function.registers));
                    top = self.adjust_results(result_at, count, wanted, stack_end);
                }
                Op::Closure {
                    dst,
                    function: index,
                } => {
                    let proto = function.functions[usize::from(index)].clone();
                    let mut list = self.heap.upvalue_list();
                    for capture in &proto.captures {
                        list.push(match *capture {
                            Capture::Local(slot) => self.cell_at(base + usize::from(slot)),
                            Capture::Upvalue(i) => {
                                upvalue!(i)
                            }
                        });
                    }
                    set!(dst) = Value::Function(self.heap.new_closure(Closure {
                        function: proto,
                        upvalues: list,
                    }));
                    self.collect_if_needed();
                }
                Op::NewTable { dst, array, hash } => {
                    set!(dst) = Value::Table(
                        self.heap
                            .table_with_capacity(usize::from(array), usize::from(hash)),
                    );
                    self.collect_if_needed();
                }
                Op::SetList {
                    table,
                    first,
                    count,
                    index,
                } => {
                    let first = base + usize::from(first);
                    let count = if count == MULTI {
                        top - first
                    } else {
                        usize::from(count)
                    };
                    let Value::Table(t) = *reg!(table) else {
                        unreachable!("SetList on a new table")
                    };
                    for i in 0..count {
                        let value = self.stack[first + i].clone();
                        self.heap
                            .table_mut(t)
                            .set(Value::num(index as i32 + i as i32), value);
                    }
                }
                Op::Vararg { dst, count } => {
                    let Some(frame) = self.frames.last() else {
                        unreachable!("a frame runs")
                    };
                    let (start, available) = (frame.varargs, frame.vararg_count);
                    let dst = base + usize::from(dst);
                    let count = if count == MULTI {
                        available
                    } else {
                        usize::from(count)
                    };
                    if self.stack.len() < dst + count {
                        self.stack.resize(dst + count, Value::Nil);
                    }
                    for i in 0..count {
                        self.stack[dst + i] = if i < available {
                            self.stack[start + i].clone()
                        } else {
                            Value::Nil
                        };
                    }
                    top = dst + count;
                }
                Op::ForPrep { base: at, exit } => {
                    let mut numbers = [Fix::ZERO; 3];
                    for (i, (number, what)) in numbers
                        .iter_mut()
                        .zip(["initial value", "limit", "step"])
                        .enumerate()
                    {
                        *number = match to_number(&self.heap, reg!(at + i as u16)) {
                            Some(n) => n,
                            None => fail!(Error::new(format!("'for' {what} must be a number"))),
                        };
                    }
                    let [start, limit, step] = numbers;
                    if step == Fix::ZERO {
                        fail!(Error::new("'for' step is zero"));
                    }
                    set!(at) = Value::Num(start);
                    set!(at + 1) = Value::Num(limit);
                    set!(at + 2) = Value::Num(step);
                    if if step.0 > 0 {
                        start > limit
                    } else {
                        start < limit
                    } {
                        pc = exit as usize;
                    }
                }
                Op::ForLoop { base: at, body } => {
                    let (Value::Num(index), Value::Num(limit), Value::Num(step)) =
                        (reg!(at), reg!(at + 1), reg!(at + 2))
                    else {
                        unreachable!("ForPrep checked the loop numbers")
                    };
                    // In 64 bits, so a limit near the largest number ends.
                    let next = i64::from(index.0) + i64::from(step.0);
                    let more = if step.0 > 0 {
                        next <= i64::from(limit.0)
                    } else {
                        next >= i64::from(limit.0)
                    };
                    if more {
                        set!(at).set_num(Fix(next as i32));
                        pc = body as usize;
                    }
                }
                Op::ForTest { base: at, exit } => {
                    let control = *reg!(at + 3);
                    if matches!(control, Value::Nil) {
                        pc = exit as usize;
                    } else {
                        set!(at + 2) = control;
                    }
                }
            }
        }
    }

    // ---- Coroutines ----------------------------------------------------------

    pub fn new_coroutine(&mut self, function: Value) -> Value {
        Value::Thread(self.heap.new_coroutine(Coroutine {
            stack: Vec::new(),
            frames: Vec::new(),
            function,
            status: Status::Suspended,
            resume_at: None,
        }))
    }

    /// Make the running coroutine yield the calling native's results once
    /// it returns.
    pub fn request_yield(&mut self) -> Result<()> {
        if self.running.is_none() {
            return Err(Error::new("attempt to yield from outside a coroutine"));
        }
        self.yield_request = true;
        Ok(())
    }

    /// Run coroutine `id` with `args` until it yields, returns or fails.
    /// The inner result holds the values it passed out, or its error.
    pub fn resume(
        &mut self,
        id: ThreadId,
        args: Vec<Value>,
    ) -> core::result::Result<Vec<Value>, String> {
        if self.nested >= MAX_NESTED {
            return Err("stack overflow".into());
        }
        let coroutine = self.heap.coroutine_mut(id);
        match coroutine.status {
            Status::Suspended => {}
            Status::Dead => return Err("cannot resume dead coroutine".into()),
            Status::Running | Status::Normal => {
                return Err("cannot resume non-suspended coroutine".into());
            }
        }
        coroutine.status = Status::Running;
        let stack = core::mem::take(&mut coroutine.stack);
        let frames = core::mem::take(&mut coroutine.frames);
        let resume_at = coroutine.resume_at.take();
        let function = coroutine.function.clone();
        if let Some(previous) = self.running {
            self.heap.coroutine_mut(previous).status = Status::Normal;
        }
        // The resumer's stack waits (as a root) while the coroutine runs.
        let resumer_stack = core::mem::replace(&mut self.stack, stack);
        let resumer_frames = core::mem::replace(&mut self.frames, frames);
        self.waiting
            .push((self.running, resumer_stack, resumer_frames));
        self.running = Some(id);

        self.nested += 1;
        let outcome = match resume_at {
            None => {
                // The first resume calls the function with the arguments.
                self.stack.clear();
                self.stack.push(function);
                self.stack.extend(args);
                self.start_coroutine()
            }
            Some((at, wanted)) => self.continue_at(at, wanted, args),
        };
        self.nested -= 1;
        let (result, suspended) = match outcome {
            Ok(Exit::Return(count)) => {
                let values = self.stack.drain(..).take(count).collect();
                (Ok(values), false)
            }
            Ok(Exit::Yield) => (Ok(core::mem::take(&mut self.transfer)), true),
            Err(error) => (Err(error.message), false),
        };
        if !suspended {
            self.frames.clear();
            self.stack.clear();
        }
        let Some((previous, stack, frames)) = self.waiting.pop() else {
            unreachable!("the resumer waits")
        };
        let coroutine_stack = core::mem::replace(&mut self.stack, stack);
        let coroutine_frames = core::mem::replace(&mut self.frames, frames);
        self.running = previous;
        if let Some(previous) = previous {
            self.heap.coroutine_mut(previous).status = Status::Running;
        }
        let coroutine = self.heap.coroutine_mut(id);
        coroutine.stack = coroutine_stack;
        coroutine.frames = coroutine_frames;
        coroutine.status = if suspended {
            Status::Suspended
        } else {
            Status::Dead
        };
        result
    }

    /// Go on after a yield: `values` become the results of the call at `at`.
    fn continue_at(&mut self, at: usize, wanted: u16, values: Vec<Value>) -> Result<Exit> {
        let count = values.len();
        self.stack.truncate(at);
        self.stack.extend(values);
        let frame_end = self
            .frames
            .last()
            // SAFETY: as in `execute`.
            .map_or(0, |f| f.base + usize::from(unsafe { &*f.function }.registers));
        let top = self.adjust_results(at, count, wanted, frame_end);
        self.execute(0, true, top)
    }

    /// Call the function at the bottom of a fresh coroutine stack.
    fn start_coroutine(&mut self) -> Result<Exit> {
        let args = self.stack.len() - 1;
        match self.stack[0].clone() {
            Value::Function(id) => {
                self.push_frame(id, 0, args, MULTI)?;
                self.execute(0, true, 0)
            }
            _ => self.call(0).map(Exit::Return),
        }
    }

    pub fn coroutine_status(&self, id: ThreadId) -> Status {
        self.heap.coroutine(id).status
    }

    pub fn running(&self) -> Option<ThreadId> {
        self.running
    }
}

/// Where generated code for each of the function's instructions starts, or
/// null if there is none.
#[cfg(feature = "jit")]
fn entries_of(function: &Function) -> *const u32 {
    function.entries.get().map_or(core::ptr::null(), |entries| entries.as_ptr())
}

/// The arithmetic and bitwise operators cheap enough to do in line.
#[inline(always)]
fn quick_arith(op: BinOp, a: Fix, b: Fix) -> Option<Fix> {
    Some(match op {
        BinOp::BAnd => Fix(a.0 & b.0),
        BinOp::BOr => Fix(a.0 | b.0),
        BinOp::BXor => Fix(a.0 ^ b.0),
        _ => return None,
    })
}

/// 0 if `a` is less than `b`, 1 if equal, 2 if greater.
#[inline(always)]
fn order(a: Fix, b: Fix) -> u8 {
    u8::from(a.0 >= b.0) + u8::from(a.0 > b.0)
}

#[inline(always)]
fn quick_compare(op: BinOp, a: Fix, b: Fix) -> Option<bool> {
    Some(match op {
        BinOp::Eq => a == b,
        BinOp::Ne => a != b,
        BinOp::Lt => a < b,
        BinOp::Le => a <= b,
        BinOp::Gt => a > b,
        BinOp::Ge => a >= b,
        _ => return None,
    })
}

/// "attempt to call a nil value (global 'f')": name what the call's
/// function register was loaded from.
fn call_error(heap: &Heap, callee: &Value, function: &Function, pc: usize, register: usize) -> Error {
    let mut message = format!("attempt to call a {} value", callee.type_name());
    let loaded = function.code[..pc.saturating_sub(1)]
        .iter()
        .rev()
        .find_map(|op| match *op {
            Op::GetGlobal { dst, key } if usize::from(dst) == register => Some(("global", key)),
            Op::GetField { dst, key, .. } if usize::from(dst) == register => Some(("field", key)),
            Op::Method { base, key, .. } if usize::from(base) == register => Some(("method", key)),
            _ => None,
        });
    if let Some((kind, key)) = loaded {
        message.push_str(&format!(
            " ({kind} '{}')",
            String::from_utf8_lossy(heap.string(function.sites[usize::from(key)].key))
        ));
    }
    Error::new(message)
}

fn field_error(error: Error, name: &[u8]) -> Error {
    if error.message.contains("attempt to index") && !error.message.contains("field '") {
        Error::new(format!(
            "{} (reading field '{}')",
            error.message,
            String::from_utf8_lossy(name)
        ))
    } else {
        error
    }
}
