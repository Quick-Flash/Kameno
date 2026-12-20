/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The resolved syntax tree the interpreter runs. Names are already bound:
//! locals are frame slots (shared cells when a closure captures them),
//! outer locals are upvalues, and everything else is a global.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::fix::Fix;
use crate::lexer::BinOp;

pub type Slot = u16;

/// A name or constant key (P8SCII bytes) with its hash.
pub type Name = crate::value::Key;

#[derive(Debug)]
pub enum Expr {
    Nil,
    True,
    False,
    Number(Fix),
    Str(Rc<[u8]>),
    Vararg,
    /// A local in this function's frame.
    Local(Slot),
    /// A local that a closure captured, held in a shared cell.
    Cell(Slot),
    Upvalue(u16),
    Global(Name),
    Index(Box<Expr>, Box<Expr>),
    /// `a.name`: an index by a constant string.
    Field(Box<Expr>, Name),
    Call(Box<Expr>, Vec<Expr>),
    Method(Box<Expr>, Name, Vec<Expr>),
    Function(Rc<Proto>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Unary(UnOp, Box<Expr>),
    Table(Vec<TableItem>),
    /// A parenthesized call or `...`: exactly one value.
    Paren(Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    Len,
    BNot,
    /// `@a`, `%a`, `$a`: peek, peek2, peek4.
    Peek,
    Peek2,
    Peek4,
}

#[derive(Debug)]
pub enum TableItem {
    Positional(Expr),
    Named(Name, Expr),
    Keyed(Expr, Expr),
}

/// Where an assignment stores.
#[derive(Debug)]
pub enum Target {
    Local(Slot),
    Cell(Slot),
    Upvalue(u16),
    Global(Name),
    Index(Expr, Expr),
    Field(Expr, Name),
}

/// A local being declared, and whether closures capture it.
#[derive(Clone, Copy, Debug)]
pub struct Binding {
    pub slot: Slot,
    pub captured: bool,
}

#[derive(Debug)]
pub enum Stmt {
    Expr(Expr),
    Local(Vec<Binding>, Vec<Expr>),
    /// `local function f`: the local exists before the closure so it can
    /// call itself.
    LocalFunction(Binding, Rc<Proto>),
    Assign(Vec<Target>, Vec<Expr>),
    Compound(Target, BinOp, Expr),
    If(Vec<(Expr, Block)>, Option<Block>),
    While(Expr, Block),
    Repeat(Block, Expr),
    NumericFor { var: Binding, start: Expr, limit: Expr, step: Option<Expr>, body: Block },
    GenericFor { vars: Vec<Binding>, exprs: Vec<Expr>, body: Block },
    Do(Block),
    Return(Vec<Expr>),
    Break,
    Goto(Rc<str>),
    Label(Rc<str>),
}

/// Statements with the source line each starts on, for error messages.
#[derive(Debug, Default)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub lines: Vec<u32>,
}

impl Block {
    pub fn push(&mut self, line: u32, stmt: Stmt) {
        self.stmts.push(stmt);
        self.lines.push(line);
    }
}

/// Where a closure finds each upvalue when it is created.
#[derive(Clone, Copy, Debug)]
pub enum Capture {
    /// A captured local of the creating function.
    Local(Slot),
    /// An upvalue of the creating function.
    Upvalue(u16),
}

/// A compiled function.
#[derive(Debug)]
pub struct Proto {
    pub name: Rc<str>,
    pub params: Vec<Binding>,
    pub vararg: bool,
    pub body: Block,
    pub slots: usize,
    pub captures: Vec<Capture>,
}
