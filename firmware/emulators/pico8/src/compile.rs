/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Compiles the resolved syntax tree into register bytecode.
//!
//! Each function's locals are registers numbered by the parser (a captured
//! local's register holds its cell); temporaries live above them. Calls
//! follow Lua's layout: the function in a register, its arguments in the
//! ones after, and the results replacing them. A count of [`MULTI`] means
//! "all of them": the values run up to the frame's dynamic top.

use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::{Binding, Block, Capture, Expr, Name, Proto, Stmt, TableItem, Target, UnOp};
use crate::fix::Fix;
use crate::lexer::BinOp;
use crate::value::{Heap, Hint, StrId, Value};

/// "As many as there are" for argument, result and value counts.
pub const MULTI: u16 = u16::MAX;

pub type Reg = u16;

/// One instruction. Registers are relative to the frame; jump targets are
/// instruction indices.
#[derive(Clone, Copy, Debug)]
pub enum Op {
    Move { dst: Reg, src: Reg },
    LoadNil { dst: Reg, count: u16 },
    LoadBool { dst: Reg, value: bool },
    LoadNumber { dst: Reg, value: Fix },
    LoadConst { dst: Reg, index: u16 },
    /// Wrap the register's value in a new cell (a captured local's
    /// declaration).
    NewCell { slot: Reg },
    GetCell { dst: Reg, slot: Reg },
    SetCell { slot: Reg, src: Reg },
    GetUpvalue { dst: Reg, index: u16 },
    SetUpvalue { index: u16, src: Reg },
    GetGlobal { dst: Reg, key: u16 },
    SetGlobal { key: u16, src: Reg },
    GetField { dst: Reg, object: Reg, key: u16 },
    SetField { object: Reg, key: u16, src: Reg },
    GetIndex { dst: Reg, object: Reg, index: Reg },
    SetIndex { object: Reg, index: Reg, src: Reg },
    Binary { op: BinOp, dst: Reg, left: Reg, right: Reg },
    /// A binary operator with a number constant on the right.
    BinaryNumber { op: BinOp, dst: Reg, left: Reg, right: Fix },
    /// The most common binary operators, without a second dispatch.
    Add { dst: Reg, left: Reg, right: Reg },
    Sub { dst: Reg, left: Reg, right: Reg },
    Mul { dst: Reg, left: Reg, right: Reg },
    AddNumber { dst: Reg, left: Reg, right: Fix },
    SubNumber { dst: Reg, left: Reg, right: Fix },
    MulNumber { dst: Reg, left: Reg, right: Fix },
    Unary { op: UnOp, dst: Reg, src: Reg },
    Jump { target: u32 },
    /// Compare two registers and jump if the result is `when`. For numbers
    /// `outcomes` says it all: see [`outcomes`].
    CompareJump { op: BinOp, left: Reg, right: Reg, when: bool, outcomes: u8, target: u32 },
    /// Compare a register with number `numbers[right]`, likewise.
    CompareNumberJump { op: BinOp, left: Reg, right: u16, when: bool, outcomes: u8, target: u32 },
    JumpIf { cond: Reg, target: u32 },
    JumpIfNot { cond: Reg, target: u32 },
    /// Call `base` with `args` arguments after it; `results` values replace
    /// them.
    Call { base: Reg, args: u16, results: u16 },
    /// `object:key(...)` set-up: `base` = the method, `base + 1` = object.
    Method { base: Reg, object: Reg, key: u16 },
    Return { base: Reg, count: u16 },
    Closure { dst: Reg, function: u16 },
    NewTable { dst: Reg, array: u16, hash: u16 },
    /// Store `count` values from `first` at array positions `index..`.
    SetList { table: Reg, first: Reg, count: u16, index: u32 },
    Vararg { dst: Reg, count: u16 },
    /// Numeric `for`: `base` index, `base + 1` limit, `base + 2` step.
    /// Checks the operands and skips the loop if it runs zero times.
    ForPrep { base: Reg, exit: u32 },
    /// Advance the index and jump back to `body` while in range.
    ForLoop { base: Reg, body: u32 },
    /// Generic `for`, after calling the iterator into `base + 3..`: exit if
    /// its first result is nil, otherwise that is the new control value.
    ForTest { base: Reg, exit: u32 },
}

/// Which orders of two numbers make a comparison's result `when`: bit 0
/// less, bit 1 equal, bit 2 greater.
fn outcomes(op: BinOp, when: bool) -> u8 {
    let holds = match op {
        BinOp::Lt => 0b001,
        BinOp::Le => 0b011,
        BinOp::Eq => 0b010,
        BinOp::Ne => 0b101,
        BinOp::Ge => 0b110,
        BinOp::Gt => 0b100,
        _ => unreachable!("a comparison"),
    };
    if when { holds } else { holds ^ 0b111 }
}

impl Op {
    fn binary(op: BinOp, dst: Reg, left: Reg, right: Reg) -> Op {
        match op {
            BinOp::Add => Op::Add { dst, left, right },
            BinOp::Sub => Op::Sub { dst, left, right },
            BinOp::Mul => Op::Mul { dst, left, right },
            _ => Op::Binary { op, dst, left, right },
        }
    }

    fn binary_number(op: BinOp, dst: Reg, left: Reg, right: Fix) -> Op {
        match op {
            BinOp::Add => Op::AddNumber { dst, left, right },
            BinOp::Sub => Op::SubNumber { dst, left, right },
            BinOp::Mul => Op::MulNumber { dst, left, right },
            _ => Op::BinaryNumber { op, dst, left, right },
        }
    }

    /// The highest register the interpreter reaches without a bounds check
    /// for this instruction.
    pub(crate) fn highest(&self) -> Reg {
        match *self {
            Op::Jump { .. } | Op::Return { .. } | Op::Vararg { .. } | Op::Call { .. } => 0,
            Op::Move { dst, src } | Op::Unary { dst, src, .. } => dst.max(src),
            Op::LoadNil { dst, count } => dst + count,
            Op::LoadBool { dst, .. }
            | Op::LoadNumber { dst, .. }
            | Op::LoadConst { dst, .. }
            | Op::GetUpvalue { dst, .. }
            | Op::GetGlobal { dst, .. }
            | Op::Closure { dst, .. }
            | Op::NewTable { dst, .. } => dst,
            Op::NewCell { slot } => slot,
            Op::GetCell { dst, slot } => dst.max(slot),
            Op::SetCell { slot, src } => slot.max(src),
            Op::SetUpvalue { src, .. } | Op::SetGlobal { src, .. } => src,
            Op::GetField { dst, object, .. } => dst.max(object),
            Op::SetField { object, src, .. } => object.max(src),
            Op::GetIndex { dst, object, index } => dst.max(object).max(index),
            Op::SetIndex { object, index, src } => object.max(index).max(src),
            Op::Binary { dst, left, right, .. }
            | Op::Add { dst, left, right }
            | Op::Sub { dst, left, right }
            | Op::Mul { dst, left, right } => dst.max(left).max(right),
            Op::BinaryNumber { dst, left, .. }
            | Op::AddNumber { dst, left, .. }
            | Op::SubNumber { dst, left, .. }
            | Op::MulNumber { dst, left, .. } => dst.max(left),
            Op::CompareJump { left, right, .. } => left.max(right),
            Op::CompareNumberJump { left, .. } => left,
            Op::JumpIf { cond, .. } | Op::JumpIfNot { cond, .. } => cond,
            Op::Method { base, object, .. } => object.max(base + 1),
            Op::SetList { table, .. } => table,
            Op::ForPrep { base, .. } | Op::ForLoop { base, .. } | Op::ForTest { base, .. } => base + 3,
        }
    }
}

/// A compiled function.
#[derive(Debug)]
pub struct Function {
    pub name: Rc<str>,
    pub code: Vec<Op>,
    /// Source line of each instruction.
    pub lines: Vec<u32>,
    pub constants: Vec<Value>,
    /// Number constants of comparisons.
    pub numbers: Vec<Fix>,
    /// The names globals, fields and methods are accessed by.
    pub sites: Vec<Site>,
    pub functions: Vec<Rc<Function>>,
    pub captures: Vec<Capture>,
    /// Where generated code for each instruction starts (see `jit`).
    #[cfg(feature = "jit")]
    pub entries: core::cell::OnceCell<alloc::boxed::Box<[u32]>>,
    /// Address of the generated code for a call, or 0 if the interpreter
    /// makes the calls.
    #[cfg(feature = "jit")]
    pub start: core::cell::Cell<u32>,
    pub params: u16,
    pub vararg: bool,
    /// Neither `vararg` nor `param_cells`: a call only passes its arguments.
    pub plain: bool,
    /// The site of `NAME` if all this does is `return self.NAME[key]` with
    /// its two parameters, else null. As `__index` such a function is not
    /// called but followed.
    pub delegate: *const Site,
    /// Parameters that closures capture, made cells on entry.
    pub param_cells: Vec<Reg>,
    /// Registers a frame needs.
    pub registers: u16,
}

/// An access by name in code, and where it last found the name.
#[derive(Debug)]
pub struct Site {
    pub key: StrId,
    /// In the table itself.
    pub hint: Hint,
    /// In a table its metatable leads to.
    pub inherited: Hint,
}

#[derive(Debug)]
pub struct CompileError {
    pub line: u32,
    pub message: &'static str,
}

pub fn compile(proto: &Proto, heap: &mut Heap) -> Result<Rc<Function>, CompileError> {
    let mut compiler = Compiler::new(proto, heap);
    compiler.block(&proto.body)?;
    compiler.emit(Op::Return { base: 0, count: 0 });
    if let Some(pending) = compiler.gotos.first() {
        return Err(CompileError { line: compiler.lines.get(pending.at).copied().unwrap_or(0), message: "no visible label for goto" });
    }
    Ok(Rc::new(compiler.finish(proto)))
}

struct PendingGoto {
    label: Rc<str>,
    at: usize,
    /// Block depth of the goto.
    depth: usize,
}

struct Loop {
    breaks: Vec<usize>,
}

struct Compiler<'a> {
    heap: &'a mut Heap,
    code: Vec<Op>,
    lines: Vec<u32>,
    line: u32,
    constants: Vec<Value>,
    numbers: Vec<Fix>,
    sites: Vec<Site>,
    functions: Vec<Rc<Function>>,
    /// First free temporary register, and the most used.
    top: Reg,
    max: Reg,
    loops: Vec<Loop>,
    gotos: Vec<PendingGoto>,
    depth: usize,
}

impl<'a> Compiler<'a> {
    fn new(proto: &Proto, heap: &'a mut Heap) -> Self {
        let top = proto.slots as Reg;
        Compiler {
            heap,
            code: Vec::new(),
            lines: Vec::new(),
            line: 0,
            constants: Vec::new(),
            numbers: Vec::new(),
            sites: Vec::new(),
            functions: Vec::new(),
            top,
            max: top,
            loops: Vec::new(),
            gotos: Vec::new(),
            depth: 0,
        }
    }

    fn finish(self, proto: &Proto) -> Function {
        let plain = !proto.vararg && proto.params.iter().all(|b| !b.captured);
        let delegate = match self.code[..] {
            [Op::GetField { dst, object: 0, key }, Op::GetIndex { dst: found, object, index: 1 }, Op::Return { base, count: 1 }, ..]
                if plain && proto.params.len() == 2 && dst == object && found == base =>
            {
                // The vector does not change any more.
                &raw const self.sites[usize::from(key)]
            }
            _ => core::ptr::null(),
        };
        Function {
            name: proto.name.clone(),
            lines: self.lines,
            constants: self.constants,
            numbers: self.numbers,
            sites: self.sites,
            functions: self.functions,
            captures: proto.captures.clone(),
            #[cfg(feature = "jit")]
            entries: core::cell::OnceCell::new(),
            #[cfg(feature = "jit")]
            start: core::cell::Cell::new(0),
            params: proto.params.len() as u16,
            vararg: proto.vararg,
            plain,
            delegate,
            param_cells: proto.params.iter().filter(|b| b.captured).map(|b| b.slot).collect(),
            // The interpreter relies on this to skip bounds checks.
            registers: self.code.iter().map(Op::highest).fold(self.max, Reg::max) + 1,
            code: self.code,
        }
    }

    fn emit(&mut self, op: Op) -> usize {
        self.code.push(op);
        self.lines.push(self.line);
        self.code.len() - 1
    }

    fn here(&self) -> u32 {
        self.code.len() as u32
    }

    /// Point the jump at `at` to `target`.
    fn patch(&mut self, at: usize, target: u32) {
        match &mut self.code[at] {
            Op::Jump { target: t }
            | Op::JumpIf { target: t, .. }
            | Op::JumpIfNot { target: t, .. }
            | Op::CompareJump { target: t, .. }
            | Op::CompareNumberJump { target: t, .. } => *t = target,
            Op::ForPrep { exit, .. } | Op::ForTest { exit, .. } => *exit = target,
            _ => unreachable!("patching a non-jump"),
        }
    }

    fn temp(&mut self) -> Reg {
        self.temps(1)
    }

    /// `count` consecutive temporaries.
    fn temps(&mut self, count: u16) -> Reg {
        let first = self.top;
        self.top += count;
        self.max = self.max.max(self.top);
        first
    }

    fn constant(&mut self, value: Value) -> u16 {
        if let Some(i) = self.constants.iter().position(|c| c.raw_eq(&value)) {
            return i as u16;
        }
        self.constants.push(value);
        (self.constants.len() - 1) as u16
    }

    fn text(&mut self, bytes: &[u8]) -> u16 {
        let text = Value::Str(self.heap.pin(bytes));
        self.constant(text)
    }

    fn key(&mut self, name: &Name) -> u16 {
        let name = self.heap.pin(name);
        self.sites.push(Site { key: name, hint: Hint::default(), inherited: Hint::default() });
        (self.sites.len() - 1) as u16
    }

    // ---- Statements ------------------------------------------------------------

    fn block(&mut self, block: &Block) -> Result<(), CompileError> {
        self.depth += 1;
        let mut labels: Vec<(Rc<str>, u32)> = Vec::new();
        for (stmt, &line) in block.stmts.iter().zip(&block.lines) {
            self.line = line;
            let top = self.top;
            if let Stmt::Label(name) = stmt {
                labels.push((name.clone(), self.here()));
            } else {
                self.statement(stmt)?;
            }
            self.top = top;
        }
        // Gotos from this block or inside it may jump to its labels.
        let depth = self.depth;
        let mut i = 0;
        while i < self.gotos.len() {
            let pending = &self.gotos[i];
            if pending.depth >= depth
                && let Some(&(_, target)) = labels.iter().find(|(name, _)| *name == pending.label)
            {
                let at = pending.at;
                self.gotos.swap_remove(i);
                self.patch(at, target);
                continue;
            }
            if self.gotos[i].depth > depth - 1 {
                self.gotos[i].depth = depth - 1;
            }
            i += 1;
        }
        self.depth -= 1;
        Ok(())
    }

    fn statement(&mut self, stmt: &Stmt) -> Result<(), CompileError> {
        match stmt {
            Stmt::Expr(expr) => match expr {
                Expr::Call(..) | Expr::Method(..) => {
                    let base = self.top;
                    self.call(expr, 0)?;
                    self.top = base;
                }
                _ => {
                    self.any(expr)?;
                }
            },
            Stmt::Local(bindings, values) => self.local(bindings, values)?,
            Stmt::LocalFunction(binding, proto) => {
                if binding.captured {
                    // The cell exists first so the function can see itself.
                    self.emit(Op::LoadNil { dst: binding.slot, count: 1 });
                    self.emit(Op::NewCell { slot: binding.slot });
                    let value = self.temp();
                    self.closure(proto, value)?;
                    self.emit(Op::SetCell { slot: binding.slot, src: value });
                } else {
                    self.closure(proto, binding.slot)?;
                }
            }
            Stmt::Assign(targets, values) => self.assign(targets, values)?,
            Stmt::Compound(target, op, value) => self.compound(target, *op, value)?,
            Stmt::If(branches, otherwise) => {
                let mut ends = Vec::new();
                for (cond, body) in branches {
                    let skips = self.jump_unless(cond)?;
                    self.block(body)?;
                    ends.push(self.emit(Op::Jump { target: 0 }));
                    let next = self.here();
                    self.patch_all(&skips, next);
                }
                if let Some(body) = otherwise {
                    self.block(body)?;
                }
                let end = self.here();
                for at in ends {
                    self.patch(at, end);
                }
            }
            Stmt::While(cond, body) => {
                let start = self.here();
                let exits = self.jump_unless(cond)?;
                self.loops.push(Loop { breaks: exits });
                self.block(body)?;
                self.emit(Op::Jump { target: start });
                self.end_loop();
            }
            Stmt::Repeat(body, cond) => {
                let start = self.here();
                self.loops.push(Loop { breaks: Vec::new() });
                // The parser resolved the condition inside the body's scope.
                self.block(body)?;
                let again = self.jump_unless(cond)?;
                self.patch_all(&again, start);
                self.end_loop();
            }
            Stmt::NumericFor { var, start, limit, step, body } => {
                let base = self.temps(3);
                self.to(start, base)?;
                self.to(limit, base + 1)?;
                match step {
                    Some(step) => self.to(step, base + 2)?,
                    None => {
                        self.emit(Op::LoadNumber { dst: base + 2, value: Fix::ONE });
                    }
                }
                let prep = self.emit(Op::ForPrep { base, exit: 0 });
                let body_start = self.here();
                self.declare(*var, base);
                self.loops.push(Loop { breaks: Vec::new() });
                self.block(body)?;
                self.emit(Op::ForLoop { base, body: body_start });
                let exit = self.here();
                self.patch(prep, exit);
                self.end_loop();
            }
            Stmt::GenericFor { vars, exprs, body } if is_all(exprs) => {
                // The control variable is the position, and the last item goes
                // to the iterator too.
                let last = self.temps(1);
                self.emit(Op::LoadNil { dst: last, count: 1 });
                let base = self.temps(3);
                self.list_to(exprs, base, 3)?;
                self.temps(4);
                let start = self.here();
                for i in 0..3 {
                    self.emit(Op::Move { dst: base + 3 + i, src: base + i });
                }
                self.emit(Op::Move { dst: base + 6, src: last });
                self.emit(Op::Call { base: base + 3, args: 3, results: 2 });
                let test = self.emit(Op::ForTest { base, exit: 0 });
                self.emit(Op::Move { dst: last, src: base + 4 });
                for var in vars {
                    self.declare(*var, base + 4);
                }
                self.loops.push(Loop { breaks: vec![test] });
                self.block(body)?;
                self.emit(Op::Jump { target: start });
                self.end_loop();
            }
            Stmt::GenericFor { vars, exprs, body } => {
                let base = self.temps(3);
                self.list_to(exprs, base, 3)?;
                let count = vars.len() as u16;
                // The call (iterator, state, control) and its results.
                self.temps(count.max(3));
                let start = self.here();
                for i in 0..3 {
                    self.emit(Op::Move { dst: base + 3 + i, src: base + i });
                }
                self.emit(Op::Call { base: base + 3, args: 2, results: count });
                let test = self.emit(Op::ForTest { base, exit: 0 });
                for (i, var) in vars.iter().enumerate() {
                    self.declare(*var, base + 3 + i as u16);
                }
                self.loops.push(Loop { breaks: vec![test] });
                self.block(body)?;
                self.emit(Op::Jump { target: start });
                self.end_loop();
            }
            Stmt::Do(body) => self.block(body)?,
            Stmt::Return(values) => {
                if let [single @ (Expr::Call(..) | Expr::Method(..))] = values.as_slice() {
                    let base = self.top;
                    self.call(single, MULTI)?;
                    self.emit(Op::Return { base, count: MULTI });
                } else {
                    let base = self.top;
                    let count = self.push_list(values)?;
                    self.emit(Op::Return { base, count });
                }
            }
            Stmt::Break => {
                let at = self.emit(Op::Jump { target: 0 });
                match self.loops.last_mut() {
                    Some(l) => l.breaks.push(at),
                    None => return Err(CompileError { line: self.line, message: "break outside a loop" }),
                }
            }
            Stmt::Goto(label) => {
                let at = self.emit(Op::Jump { target: 0 });
                self.gotos.push(PendingGoto { label: label.clone(), at, depth: self.depth });
            }
            Stmt::Label(_) => {}
        }
        Ok(())
    }

    fn end_loop(&mut self) {
        let exit = self.here();
        if let Some(l) = self.loops.pop() {
            for at in l.breaks {
                self.patch(at, exit);
            }
        }
    }

    /// Give a new local the value in `src` (a cell if captured).
    fn declare(&mut self, binding: Binding, src: Reg) {
        if src != binding.slot {
            self.emit(Op::Move { dst: binding.slot, src });
        }
        if binding.captured {
            self.emit(Op::NewCell { slot: binding.slot });
        }
    }

    fn local(&mut self, bindings: &[Binding], values: &[Expr]) -> Result<(), CompileError> {
        // New locals are fresh registers, so values can go straight in,
        // except a multi-valued last expression, which goes through temps.
        let simple = values.len() >= bindings.len() || !values.last().is_some_and(is_multi);
        if simple {
            for (i, binding) in bindings.iter().enumerate() {
                match values.get(i) {
                    Some(value) => self.to(value, binding.slot)?,
                    None => {
                        self.emit(Op::LoadNil { dst: binding.slot, count: 1 });
                    }
                }
            }
            for extra in values.iter().skip(bindings.len()) {
                let top = self.top;
                match extra {
                    Expr::Call(..) | Expr::Method(..) => self.call(extra, 0)?,
                    _ => {
                        self.any(extra)?;
                    }
                }
                self.top = top;
            }
        } else {
            let base = self.top;
            self.list_to(values, base, bindings.len() as u16)?;
            for (i, binding) in bindings.iter().enumerate() {
                self.emit(Op::Move { dst: binding.slot, src: base + i as u16 });
            }
        }
        for binding in bindings.iter().filter(|b| b.captured) {
            self.emit(Op::NewCell { slot: binding.slot });
        }
        Ok(())
    }

    fn assign(&mut self, targets: &[Target], values: &[Expr]) -> Result<(), CompileError> {
        if let ([target], [value]) = (targets, values) {
            return self.assign_one(target, value);
        }
        let base = self.top;
        self.list_to(values, base, targets.len() as u16)?;
        for (i, target) in targets.iter().enumerate() {
            self.store(target, base + i as u16)?;
        }
        Ok(())
    }

    fn assign_one(&mut self, target: &Target, value: &Expr) -> Result<(), CompileError> {
        match target {
            // Straight into the local when the value is computed before the
            // register is written.
            Target::Local(slot) if writes_last(value) => self.to(value, *slot),
            _ => {
                let src = self.any(value)?;
                self.store(target, src)
            }
        }
    }

    /// Store register `src` into `target`.
    fn store(&mut self, target: &Target, src: Reg) -> Result<(), CompileError> {
        match target {
            Target::Local(slot) => {
                if *slot != src {
                    self.emit(Op::Move { dst: *slot, src });
                }
            }
            Target::Cell(slot) => {
                self.emit(Op::SetCell { slot: *slot, src });
            }
            Target::Upvalue(index) => {
                self.emit(Op::SetUpvalue { index: *index, src });
            }
            Target::Global(name) => {
                let key = self.key(name);
                self.emit(Op::SetGlobal { key, src });
            }
            Target::Field(object, name) => {
                let object = self.any(object)?;
                let key = self.key(name);
                self.emit(Op::SetField { object, key, src });
            }
            Target::Index(object, index) => {
                let object = self.any(object)?;
                let index = self.any(index)?;
                self.emit(Op::SetIndex { object, index, src });
            }
        }
        Ok(())
    }

    fn compound(&mut self, target: &Target, op: BinOp, value: &Expr) -> Result<(), CompileError> {
        let combine = |c: &mut Self, dst: Reg, current: Reg| -> Result<(), CompileError> {
            match value {
                Expr::Number(n) => {
                    c.emit(Op::binary_number(op, dst, current, *n));
                }
                _ => {
                    let right = c.any(value)?;
                    c.emit(Op::binary(op, dst, current, right));
                }
            }
            Ok(())
        };
        match target {
            Target::Local(slot) => combine(self, *slot, *slot)?,
            Target::Field(object, name) => {
                let object = self.any(object)?;
                let key = self.key(name);
                let current = self.temp();
                self.emit(Op::GetField { dst: current, object, key });
                combine(self, current, current)?;
                self.emit(Op::SetField { object, key, src: current });
            }
            Target::Index(object, index) => {
                let object = self.any(object)?;
                let index = self.any(index)?;
                let current = self.temp();
                self.emit(Op::GetIndex { dst: current, object, index });
                combine(self, current, current)?;
                self.emit(Op::SetIndex { object, index, src: current });
            }
            Target::Cell(slot) => {
                let current = self.temp();
                self.emit(Op::GetCell { dst: current, slot: *slot });
                combine(self, current, current)?;
                self.emit(Op::SetCell { slot: *slot, src: current });
            }
            Target::Upvalue(index) => {
                let current = self.temp();
                self.emit(Op::GetUpvalue { dst: current, index: *index });
                combine(self, current, current)?;
                self.emit(Op::SetUpvalue { index: *index, src: current });
            }
            Target::Global(name) => {
                let key = self.key(name);
                let current = self.temp();
                self.emit(Op::GetGlobal { dst: current, key });
                combine(self, current, current)?;
                self.emit(Op::SetGlobal { key, src: current });
            }
        }
        Ok(())
    }

    fn patch_all(&mut self, jumps: &[usize], target: u32) {
        for &at in jumps {
            self.patch(at, target);
        }
    }

    /// Emit jumps taken when `cond` is false, falling through when it is
    /// true; returns them for patching. Comparisons jump directly, and
    /// `and`, `or` and `not` become jumps instead of values.
    fn jump_unless(&mut self, cond: &Expr) -> Result<Vec<usize>, CompileError> {
        match cond {
            Expr::And(a, b) => {
                let mut exits = self.jump_unless(a)?;
                exits.extend(self.jump_unless(b)?);
                Ok(exits)
            }
            Expr::Or(a, b) => {
                let taken = self.jump_if(a)?;
                let exits = self.jump_unless(b)?;
                let here = self.here();
                self.patch_all(&taken, here);
                Ok(exits)
            }
            Expr::Unary(UnOp::Not, inner) => self.jump_if(inner),
            Expr::Paren(inner) => self.jump_unless(inner),
            Expr::Binary(op, a, b) if is_comparison(*op) => Ok(vec![self.compare_jump(*op, a, b, false)?]),
            _ => {
                let top = self.top;
                let reg = self.any(cond)?;
                self.top = top;
                Ok(vec![self.emit(Op::JumpIfNot { cond: reg, target: 0 })])
            }
        }
    }

    /// Emit jumps taken when `cond` is true, falling through when false.
    fn jump_if(&mut self, cond: &Expr) -> Result<Vec<usize>, CompileError> {
        match cond {
            Expr::And(a, b) => {
                let fails = self.jump_unless(a)?;
                let taken = self.jump_if(b)?;
                let here = self.here();
                self.patch_all(&fails, here);
                Ok(taken)
            }
            Expr::Or(a, b) => {
                let mut taken = self.jump_if(a)?;
                taken.extend(self.jump_if(b)?);
                Ok(taken)
            }
            Expr::Unary(UnOp::Not, inner) => self.jump_unless(inner),
            Expr::Paren(inner) => self.jump_if(inner),
            Expr::Binary(op, a, b) if is_comparison(*op) => Ok(vec![self.compare_jump(*op, a, b, true)?]),
            _ => {
                let top = self.top;
                let reg = self.any(cond)?;
                self.top = top;
                Ok(vec![self.emit(Op::JumpIf { cond: reg, target: 0 })])
            }
        }
    }

    /// A comparison that jumps when its result is `when`.
    fn compare_jump(&mut self, op: BinOp, a: &Expr, b: &Expr, when: bool) -> Result<usize, CompileError> {
        let top = self.top;
        let left = self.any(a)?;
        let at = match b {
            Expr::Number(n) => {
                let right = match self.numbers.iter().position(|m| m == n) {
                    Some(i) => i as u16,
                    None => {
                        self.numbers.push(*n);
                        (self.numbers.len() - 1) as u16
                    }
                };
                self.emit(Op::CompareNumberJump { op, left, right, when, outcomes: outcomes(op, when), target: 0 })
            }
            b => {
                let right = self.any(b)?;
                self.emit(Op::CompareJump { op, left, right, when, outcomes: outcomes(op, when), target: 0 })
            }
        };
        self.top = top;
        Ok(at)
    }

    // ---- Expressions -------------------------------------------------------------

    /// A register holding the value of `expr`: a local's own register, or a
    /// new temporary.
    fn any(&mut self, expr: &Expr) -> Result<Reg, CompileError> {
        if let Expr::Local(slot) = expr {
            return Ok(*slot);
        }
        let dst = self.temp();
        self.to(expr, dst)?;
        Ok(dst)
    }

    /// Put the value of `expr` in `dst`.
    fn to(&mut self, expr: &Expr, dst: Reg) -> Result<(), CompileError> {
        let top = self.top;
        match expr {
            Expr::Nil => {
                self.emit(Op::LoadNil { dst, count: 1 });
            }
            Expr::True => {
                self.emit(Op::LoadBool { dst, value: true });
            }
            Expr::False => {
                self.emit(Op::LoadBool { dst, value: false });
            }
            Expr::Number(n) => {
                self.emit(Op::LoadNumber { dst, value: *n });
            }
            Expr::Str(s) => {
                let index = self.text(s);
                self.emit(Op::LoadConst { dst, index });
            }
            Expr::Vararg => {
                self.emit(Op::Vararg { dst, count: 1 });
            }
            Expr::Local(slot) => {
                if *slot != dst {
                    self.emit(Op::Move { dst, src: *slot });
                }
            }
            Expr::Cell(slot) => {
                self.emit(Op::GetCell { dst, slot: *slot });
            }
            Expr::Upvalue(index) => {
                self.emit(Op::GetUpvalue { dst, index: *index });
            }
            Expr::Global(name) => {
                let key = self.key(name);
                self.emit(Op::GetGlobal { dst, key });
            }
            Expr::Field(object, name) => {
                let object = self.any(object)?;
                let key = self.key(name);
                self.emit(Op::GetField { dst, object, key });
            }
            Expr::Index(object, index) => {
                let object = self.any(object)?;
                let index = self.any(index)?;
                self.emit(Op::GetIndex { dst, object, index });
            }
            Expr::Call(..) | Expr::Method(..) => {
                let base = self.top;
                self.call(expr, 1)?;
                if base != dst {
                    self.emit(Op::Move { dst, src: base });
                }
            }
            Expr::Paren(inner) => self.to(inner, dst)?,
            Expr::Function(proto) => self.closure(proto, dst)?,
            Expr::And(a, b) => {
                self.to(a, dst)?;
                let skip = self.emit(Op::JumpIfNot { cond: dst, target: 0 });
                self.to(b, dst)?;
                let end = self.here();
                self.patch(skip, end);
            }
            Expr::Or(a, b) => {
                self.to(a, dst)?;
                let skip = self.emit(Op::JumpIf { cond: dst, target: 0 });
                self.to(b, dst)?;
                let end = self.here();
                self.patch(skip, end);
            }
            Expr::Binary(op, a, b) => {
                let left = self.any(a)?;
                match &**b {
                    Expr::Number(n) => {
                        self.emit(Op::binary_number(*op, dst, left, *n));
                    }
                    b => {
                        let right = self.any(b)?;
                        self.emit(Op::binary(*op, dst, left, right));
                    }
                }
            }
            Expr::Unary(op, operand) => {
                let src = self.any(operand)?;
                self.emit(Op::Unary { op: *op, dst, src });
            }
            Expr::Table(items) => self.table(items, dst)?,
        }
        self.top = top;
        Ok(())
    }

    /// Compile a call at the current top with `results` wanted; the results
    /// start at the register that was the top.
    fn call(&mut self, expr: &Expr, results: u16) -> Result<(), CompileError> {
        let base = self.top;
        let (args, receiver) = match expr {
            Expr::Call(function, args) => {
                let f = self.temp();
                self.to(function, f)?;
                (args, 0)
            }
            Expr::Method(object, name, args) => {
                self.temps(2);
                let object_reg = self.any(object)?;
                let key = self.key(name);
                self.emit(Op::Method { base, object: object_reg, key });
                // The arguments follow the object, over its temporary.
                self.top = base + 2;
                (args, 1)
            }
            _ => unreachable!("not a call"),
        };
        let count = match self.push_list(args)? {
            MULTI => MULTI,
            count => count + receiver,
        };
        self.emit(Op::Call { base, args: count, results });
        self.top = base + if results == MULTI { 0 } else { results };
        self.max = self.max.max(self.top);
        Ok(())
    }

    /// Push each value at the top (the last one expanded); returns the
    /// count, or [`MULTI`] if the last was expanded.
    fn push_list(&mut self, exprs: &[Expr]) -> Result<u16, CompileError> {
        let Some((last, rest)) = exprs.split_last() else { return Ok(0) };
        for expr in rest {
            let reg = self.temp();
            self.to(expr, reg)?;
        }
        if is_multi(last) {
            self.multi(last)?;
            Ok(MULTI)
        } else {
            let reg = self.temp();
            self.to(last, reg)?;
            Ok(exprs.len() as u16)
        }
    }

    /// All values of a call or `...`, at the top.
    fn multi(&mut self, expr: &Expr) -> Result<(), CompileError> {
        match expr {
            Expr::Vararg => {
                let dst = self.top;
                self.emit(Op::Vararg { dst, count: MULTI });
                Ok(())
            }
            _ => self.call(expr, MULTI),
        }
    }

    /// Exactly `count` values from `exprs` into `base..`, padding with nil.
    fn list_to(&mut self, exprs: &[Expr], base: Reg, count: u16) -> Result<(), CompileError> {
        self.top = self.top.max(base);
        for (i, expr) in exprs.iter().enumerate() {
            let dst = base + i as u16;
            let last = i + 1 == exprs.len();
            if last && is_multi(expr) && (i as u16) < count {
                self.top = self.top.max(dst);
                let wanted = count - i as u16;
                match expr {
                    Expr::Vararg => {
                        self.emit(Op::Vararg { dst, count: wanted });
                    }
                    _ => {
                        self.top = dst;
                        self.call(expr, wanted)?;
                    }
                }
                self.top = self.top.max(base + count);
                self.max = self.max.max(self.top);
                return Ok(());
            }
            if (i as u16) < count {
                self.top = self.top.max(dst + 1);
                self.max = self.max.max(self.top);
                self.to(expr, dst)?;
            } else {
                // Extra values are still evaluated.
                let top = self.top;
                match expr {
                    Expr::Call(..) | Expr::Method(..) => self.call(expr, 0)?,
                    _ => {
                        self.any(expr)?;
                    }
                }
                self.top = top;
            }
        }
        if (exprs.len() as u16) < count {
            let first = base + exprs.len() as u16;
            self.emit(Op::LoadNil { dst: first, count: count - exprs.len() as u16 });
        }
        self.top = self.top.max(base + count);
        self.max = self.max.max(self.top);
        Ok(())
    }

    fn closure(&mut self, proto: &Rc<Proto>, dst: Reg) -> Result<(), CompileError> {
        let function = compile(proto, self.heap)?;
        self.functions.push(function);
        let index = (self.functions.len() - 1) as u16;
        self.emit(Op::Closure { dst, function: index });
        Ok(())
    }

    fn table(&mut self, items: &[TableItem], dst: Reg) -> Result<(), CompileError> {
        let positional = items.iter().filter(|i| matches!(i, TableItem::Positional(_))).count();
        let array = positional.min(usize::from(u16::MAX)) as u16;
        let hash = (items.len() - positional).min(usize::from(u16::MAX)) as u16;
        // Built in a temporary: `dst` may be a register an item reads.
        let table = self.temp();
        self.emit(Op::NewTable { dst: table, array, hash });
        let mut index = 1u32;
        for (i, item) in items.iter().enumerate() {
            let top = self.top;
            match item {
                TableItem::Positional(expr) if i + 1 == items.len() && is_multi(expr) => {
                    let first = self.top;
                    self.multi(expr)?;
                    self.emit(Op::SetList { table, first, count: MULTI, index });
                }
                TableItem::Positional(expr) => {
                    let src = self.any(expr)?;
                    self.emit(Op::SetList { table, first: src, count: 1, index });
                    index += 1;
                }
                TableItem::Named(name, expr) => {
                    let src = self.any(expr)?;
                    let key = self.key(name);
                    self.emit(Op::SetField { object: table, key, src });
                }
                TableItem::Keyed(key, expr) => {
                    let key = self.any(key)?;
                    let src = self.any(expr)?;
                    self.emit(Op::SetIndex { object: table, index: key, src });
                }
            }
            self.top = top;
        }
        self.emit(Op::Move { dst, src: table });
        Ok(())
    }
}

fn is_comparison(op: BinOp) -> bool {
    matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
}

fn is_multi(expr: &Expr) -> bool {
    matches!(expr, Expr::Call(..) | Expr::Method(..) | Expr::Vararg)
}

/// Whether compiling `expr` into a register writes that register only
/// after reading everything else (so assigning a local can target it).
fn writes_last(expr: &Expr) -> bool {
    !matches!(expr, Expr::And(..) | Expr::Or(..) | Expr::Paren(_))
}

/// Whether a loop goes over `__all(all, c)`, as the parser has `all(c)`.
fn is_all(exprs: &[Expr]) -> bool {
    matches!(exprs, [Expr::Call(function, _)] if matches!(&**function, Expr::Global(name) if **name == *b"__all"))
}
