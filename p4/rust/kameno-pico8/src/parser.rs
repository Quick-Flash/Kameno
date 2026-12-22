/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Parser for PICO-8's Lua dialect, resolving names while it parses.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use hashbrown::HashTable;

use crate::ast::{Binding, Block, Capture, Expr, Name, Proto, Slot, Stmt, TableItem, Target, UnOp};
use crate::lexer::{BinOp, LexError, Spanned, Token, tokenize};

#[derive(Debug)]
pub struct ParseError {
    pub line: u32,
    pub message: String,
}

impl From<LexError> for ParseError {
    fn from(error: LexError) -> Self {
        ParseError { line: error.line, message: error.message.into() }
    }
}

/// Parse a cartridge's code into its main function.
pub fn parse(source: &[u8]) -> Result<Rc<Proto>, ParseError> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, position: 0, functions: vec![FunctionState::new(true)], names: HashTable::new() };
    let body = parser.block()?;
    if parser.peek() != &Token::Eof {
        return Err(parser.error("'<eof>' expected"));
    }
    let state = parser.functions.pop().unwrap_or_else(|| FunctionState::new(true));
    Ok(Rc::new(state.finish("main".into(), Vec::new(), body)))
}

/// Scopes and captures of the function being parsed.
struct FunctionState {
    scopes: Vec<Vec<(Rc<str>, Slot)>>,
    slots: usize,
    captured: Vec<bool>,
    captures: Vec<Capture>,
    vararg: bool,
}

impl FunctionState {
    fn new(vararg: bool) -> Self {
        Self { scopes: vec![Vec::new()], slots: 0, captured: Vec::new(), captures: Vec::new(), vararg }
    }

    fn find_local(&self, name: &str) -> Option<Slot> {
        self.scopes.iter().rev().flat_map(|scope| scope.iter().rev()).find(|(n, _)| &**n == name).map(|&(_, slot)| slot)
    }

    fn declare(&mut self, name: Rc<str>) -> Slot {
        let slot = self.slots as Slot;
        self.slots += 1;
        self.captured.push(false);
        if let Some(scope) = self.scopes.last_mut() {
            scope.push((name, slot));
        }
        slot
    }

    /// Mark captured locals as cells throughout the body, then build the
    /// prototype.
    fn finish(self, name: Rc<str>, params: Vec<Binding>, mut body: Block) -> Proto {
        let captured = &self.captured;
        let params = params.into_iter().map(|b| Binding { slot: b.slot, captured: captured[usize::from(b.slot)] }).collect();
        mark_block(&mut body, captured);
        Proto { name, params, vararg: self.vararg, body, slots: self.slots, captures: self.captures }
    }
}

fn mark_binding(binding: &mut Binding, captured: &[bool]) {
    binding.captured = captured.get(usize::from(binding.slot)).copied().unwrap_or(false);
}

fn mark_block(block: &mut Block, captured: &[bool]) {
    for stmt in &mut block.stmts {
        mark_stmt(stmt, captured);
    }
}

fn mark_stmt(stmt: &mut Stmt, captured: &[bool]) {
    match stmt {
        Stmt::Expr(e) => mark_expr(e, captured),
        Stmt::Local(bindings, values) => {
            bindings.iter_mut().for_each(|b| mark_binding(b, captured));
            values.iter_mut().for_each(|e| mark_expr(e, captured));
        }
        Stmt::LocalFunction(binding, _) => mark_binding(binding, captured),
        Stmt::Assign(targets, values) => {
            targets.iter_mut().for_each(|t| mark_target(t, captured));
            values.iter_mut().for_each(|e| mark_expr(e, captured));
        }
        Stmt::Compound(target, _, value) => {
            mark_target(target, captured);
            mark_expr(value, captured);
        }
        Stmt::If(branches, otherwise) => {
            for (cond, body) in branches {
                mark_expr(cond, captured);
                mark_block(body, captured);
            }
            if let Some(body) = otherwise {
                mark_block(body, captured);
            }
        }
        Stmt::While(cond, body) | Stmt::Repeat(body, cond) => {
            mark_expr(cond, captured);
            mark_block(body, captured);
        }
        Stmt::NumericFor { var, start, limit, step, body } => {
            mark_binding(var, captured);
            mark_expr(start, captured);
            mark_expr(limit, captured);
            if let Some(step) = step {
                mark_expr(step, captured);
            }
            mark_block(body, captured);
        }
        Stmt::GenericFor { vars, exprs, body } => {
            vars.iter_mut().for_each(|b| mark_binding(b, captured));
            exprs.iter_mut().for_each(|e| mark_expr(e, captured));
            mark_block(body, captured);
        }
        Stmt::Do(body) => mark_block(body, captured),
        Stmt::Return(values) => values.iter_mut().for_each(|e| mark_expr(e, captured)),
        Stmt::Break | Stmt::Goto(_) | Stmt::Label(_) => {}
    }
}

fn mark_target(target: &mut Target, captured: &[bool]) {
    match target {
        Target::Local(slot) if captured.get(usize::from(*slot)).copied().unwrap_or(false) => *target = Target::Cell(*slot),
        Target::Index(a, b) => {
            mark_expr(a, captured);
            mark_expr(b, captured);
        }
        Target::Field(a, _) => mark_expr(a, captured),
        _ => {}
    }
}

fn mark_expr(expr: &mut Expr, captured: &[bool]) {
    match expr {
        Expr::Local(slot) if captured.get(usize::from(*slot)).copied().unwrap_or(false) => *expr = Expr::Cell(*slot),
        Expr::Index(a, b) | Expr::Binary(_, a, b) | Expr::And(a, b) | Expr::Or(a, b) => {
            mark_expr(a, captured);
            mark_expr(b, captured);
        }
        Expr::Field(a, _) | Expr::Unary(_, a) | Expr::Paren(a) => mark_expr(a, captured),
        Expr::Call(f, args) => {
            mark_expr(f, captured);
            args.iter_mut().for_each(|e| mark_expr(e, captured));
        }
        Expr::Method(object, _, args) => {
            mark_expr(object, captured);
            args.iter_mut().for_each(|e| mark_expr(e, captured));
        }
        Expr::Table(items) => {
            for item in items {
                match item {
                    TableItem::Positional(e) | TableItem::Named(_, e) => mark_expr(e, captured),
                    TableItem::Keyed(k, v) => {
                        mark_expr(k, captured);
                        mark_expr(v, captured);
                    }
                }
            }
        }
        _ => {}
    }
}



/// How a name resolves.
enum Variable {
    Local(Slot),
    Upvalue(u16),
    Global(Rc<str>),
}

struct Parser {
    tokens: Vec<Spanned>,
    position: usize,
    functions: Vec<FunctionState>,
    /// One shared string per distinct name, so table keys from the code
    /// compare by pointer.
    names: HashTable<Name>,
}

/// Binary operator precedences (left, right), as in Lua 5.3 with PICO-8's
/// additions.
fn binary_op(token: &Token) -> Option<(BinOp, u8, u8)> {
    Some(match token {
        Token::Or => (BinOp::Or, 1, 1),
        Token::And => (BinOp::And, 2, 2),
        Token::Lt => (BinOp::Lt, 3, 3),
        Token::Gt => (BinOp::Gt, 3, 3),
        Token::Le => (BinOp::Le, 3, 3),
        Token::Ge => (BinOp::Ge, 3, 3),
        Token::Ne => (BinOp::Ne, 3, 3),
        Token::Eq => (BinOp::Eq, 3, 3),
        Token::Pipe => (BinOp::BOr, 4, 4),
        Token::CaretCaret | Token::Tilde => (BinOp::BXor, 5, 5),
        Token::Amp => (BinOp::BAnd, 6, 6),
        Token::Shl => (BinOp::Shl, 7, 7),
        Token::Shr => (BinOp::Shr, 7, 7),
        Token::Lshr => (BinOp::Lshr, 7, 7),
        Token::Rotl => (BinOp::Rotl, 7, 7),
        Token::Rotr => (BinOp::Rotr, 7, 7),
        Token::Concat => (BinOp::Concat, 9, 8),
        Token::Plus => (BinOp::Add, 10, 10),
        Token::Minus => (BinOp::Sub, 10, 10),
        Token::Star => (BinOp::Mul, 11, 11),
        Token::Slash => (BinOp::Div, 11, 11),
        Token::Backslash => (BinOp::IDiv, 11, 11),
        Token::Percent => (BinOp::Mod, 11, 11),
        Token::Caret => (BinOp::Pow, 14, 13),
        _ => return None,
    })
}

const UNARY_PRECEDENCE: u8 = 12;

impl Parser {
    fn intern(&mut self, name: &str) -> Name {
        self.intern_bytes(name.chars().map(|c| c as u8).collect::<Vec<u8>>().into())
    }

    fn intern_bytes(&mut self, bytes: Name) -> Name {
        let hash = crate::value::hash_bytes(&bytes);
        if let Some(name) = self.names.find(hash, |n| **n == *bytes) {
            return name.clone();
        }
        self.names.insert_unique(hash, bytes.clone(), |n| crate::value::hash_bytes(n));
        bytes
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.position).map_or(&Token::Eof, |t| &t.token)
    }

    fn peek_at(&self, offset: usize) -> &Token {
        self.tokens.get(self.position + offset).map_or(&Token::Eof, |t| &t.token)
    }

    fn line(&self) -> u32 {
        self.tokens.get(self.position).map_or(0, |t| t.line)
    }

    /// The line of the token before the current one.
    fn previous_line(&self) -> u32 {
        self.position.checked_sub(1).and_then(|i| self.tokens.get(i)).map_or(0, |t| t.line)
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        self.position += 1;
        token
    }

    fn check(&mut self, token: &Token) -> bool {
        if self.peek() == token {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: Token, what: &str) -> Result<(), ParseError> {
        if self.check(&token) { Ok(()) } else { Err(self.error(&format!("'{what}' expected"))) }
    }

    fn error(&self, message: &str) -> ParseError {
        ParseError { line: self.line(), message: format!("{message} near {:?}", self.peek()) }
    }

    fn name(&mut self) -> Result<Rc<str>, ParseError> {
        match self.advance() {
            Token::Name(name) => Ok(name),
            _ => {
                self.position -= 1;
                Err(self.error("<name> expected"))
            }
        }
    }

    fn function(&mut self) -> &mut FunctionState {
        let last = self.functions.len() - 1;
        &mut self.functions[last]
    }

    fn begin_scope(&mut self) {
        self.function().scopes.push(Vec::new());
    }

    fn end_scope(&mut self) {
        self.function().scopes.pop();
    }

    fn declare(&mut self, name: Rc<str>) -> Binding {
        Binding { slot: self.function().declare(name), captured: false }
    }

    fn resolve(&mut self, name: Rc<str>) -> Variable {
        let depth = self.functions.len() - 1;
        if let Some(slot) = self.functions[depth].find_local(&name) {
            return Variable::Local(slot);
        }
        match self.resolve_upvalue(depth, &name) {
            Some(index) => Variable::Upvalue(index),
            None => Variable::Global(name),
        }
    }

    /// The upvalue index for `name` in function `depth`, adding captures
    /// through the enclosing functions as needed.
    fn resolve_upvalue(&mut self, depth: usize, name: &str) -> Option<u16> {
        let parent = depth.checked_sub(1)?;
        let capture = if let Some(slot) = self.functions[parent].find_local(name) {
            self.functions[parent].captured[usize::from(slot)] = true;
            Capture::Local(slot)
        } else {
            Capture::Upvalue(self.resolve_upvalue(parent, name)?)
        };
        let captures = &mut self.functions[depth].captures;
        let same = |c: &Capture| match (c, &capture) {
            (Capture::Local(a), Capture::Local(b)) | (Capture::Upvalue(a), Capture::Upvalue(b)) => a == b,
            _ => false,
        };
        if let Some(index) = captures.iter().position(same) {
            return Some(index as u16);
        }
        captures.push(capture);
        Some((captures.len() - 1) as u16)
    }

    fn block_ends(&self) -> bool {
        matches!(self.peek(), Token::End | Token::Else | Token::Elseif | Token::Until | Token::Eof)
    }

    fn block(&mut self) -> Result<Block, ParseError> {
        let mut block = Block::default();
        while !self.block_ends() {
            let line = self.line();
            if self.peek() == &Token::Return {
                block.push(line, self.return_statement(false)?);
                break;
            }
            if let Some(stmt) = self.statement()? {
                block.push(line, stmt);
            }
        }
        Ok(block)
    }

    /// Statements that start on `line`: the body of a one-line `if (c) ...`.
    fn line_block(&mut self, line: u32) -> Result<Block, ParseError> {
        let mut block = Block::default();
        while !self.block_ends() && self.line() == line {
            if self.peek() == &Token::Return {
                block.push(line, self.return_statement(true)?);
                break;
            }
            if let Some(stmt) = self.statement()? {
                block.push(line, stmt);
            }
        }
        Ok(block)
    }

    /// `one_line`: the values must be on the same line as `return`.
    fn return_statement(&mut self, one_line: bool) -> Result<Stmt, ParseError> {
        let line = self.line();
        self.advance();
        let next_line = self.line() != line;
        let values = if self.block_ends() || self.peek() == &Token::Semicolon || next_line && (one_line || self.starts_statement()) {
            Vec::new()
        } else {
            self.expression_list()?
        };
        self.check(&Token::Semicolon);
        Ok(Stmt::Return(values))
    }

    /// Whether the current token can only start a statement, not continue
    /// an expression (for a bare `return` before a new line).
    fn starts_statement(&self) -> bool {
        matches!(self.peek(), Token::Local | Token::If | Token::For | Token::While | Token::Repeat | Token::Do | Token::Return | Token::Break)
    }

    fn statement(&mut self) -> Result<Option<Stmt>, ParseError> {
        let line = self.line();
        let stmt = match self.peek() {
            Token::Semicolon => {
                self.advance();
                return Ok(None);
            }
            Token::If => self.if_statement()?,
            Token::While => {
                self.advance();
                let cond = self.expression()?;
                if self.check(&Token::Do) {
                    self.begin_scope();
                    let body = self.block()?;
                    self.end_scope();
                    self.expect(Token::End, "end")?;
                    Stmt::While(cond, body)
                } else {
                    // PICO-8's one-line `while (c) stmt`.
                    self.begin_scope();
                    let body = self.line_block(line)?;
                    self.end_scope();
                    Stmt::While(cond, body)
                }
            }
            Token::Do => {
                self.advance();
                self.begin_scope();
                let body = self.block()?;
                self.end_scope();
                self.expect(Token::End, "end")?;
                Stmt::Do(body)
            }
            Token::For => self.for_statement()?,
            Token::Repeat => {
                self.advance();
                self.begin_scope();
                let body = self.block()?;
                self.expect(Token::Until, "until")?;
                // The condition sees the body's locals.
                let cond = self.expression()?;
                self.end_scope();
                Stmt::Repeat(body, cond)
            }
            Token::Function => self.function_statement()?,
            Token::Local => {
                self.advance();
                if self.check(&Token::Function) {
                    let name = self.name()?;
                    let binding = self.declare(name.clone());
                    let proto = self.function_body(name, false)?;
                    Stmt::LocalFunction(binding, proto)
                } else {
                    let mut names = vec![self.name()?];
                    while self.check(&Token::Comma) {
                        names.push(self.name()?);
                    }
                    let values = if self.check(&Token::Assign) { self.expression_list()? } else { Vec::new() };
                    // The new locals are visible only after the statement.
                    let bindings = names.into_iter().map(|name| self.declare(name)).collect();
                    Stmt::Local(bindings, values)
                }
            }
            Token::Break => {
                self.advance();
                Stmt::Break
            }
            Token::Goto => {
                self.advance();
                Stmt::Goto(self.name()?)
            }
            Token::DoubleColon => {
                self.advance();
                let name = self.name()?;
                self.expect(Token::DoubleColon, "::")?;
                Stmt::Label(name)
            }
            Token::Question => {
                Stmt::Expr(self.print_shorthand()?)
            }
            _ => self.expression_statement()?,
        };
        Ok(Some(stmt))
    }

    fn if_statement(&mut self) -> Result<Stmt, ParseError> {
        let line = self.line();
        self.advance();
        let cond = self.expression()?;
        // PICO-8 takes `do` for `then` too.
        if !self.check(&Token::Then) && !self.check(&Token::Do) {
            // PICO-8's one-line `if (c) stmt [else stmt]`.
            self.begin_scope();
            let body = self.line_block(line)?;
            self.end_scope();
            let otherwise = if self.peek() == &Token::Else && self.line() == line {
                self.advance();
                self.begin_scope();
                let block = self.line_block(line)?;
                self.end_scope();
                Some(block)
            } else {
                None
            };
            return Ok(Stmt::If(vec![(cond, body)], otherwise));
        }
        let mut branches = Vec::new();
        self.begin_scope();
        let body = self.block()?;
        self.end_scope();
        branches.push((cond, body));
        let mut otherwise = None;
        loop {
            match self.advance() {
                Token::Elseif => {
                    let cond = self.expression()?;
                    if !self.check(&Token::Do) {
                        self.expect(Token::Then, "then")?;
                    }
                    self.begin_scope();
                    let body = self.block()?;
                    self.end_scope();
                    branches.push((cond, body));
                }
                Token::Else => {
                    self.begin_scope();
                    otherwise = Some(self.block()?);
                    self.end_scope();
                    self.expect(Token::End, "end")?;
                    break;
                }
                Token::End => break,
                _ => {
                    self.position -= 1;
                    return Err(self.error("'end' expected"));
                }
            }
        }
        Ok(Stmt::If(branches, otherwise))
    }

    fn for_statement(&mut self) -> Result<Stmt, ParseError> {
        self.advance();
        let first = self.name()?;
        if self.check(&Token::Assign) {
            let start = self.expression()?;
            self.expect(Token::Comma, ",")?;
            let limit = self.expression()?;
            let step = if self.check(&Token::Comma) { Some(self.expression()?) } else { None };
            self.expect(Token::Do, "do")?;
            self.begin_scope();
            let var = self.declare(first);
            let body = self.block()?;
            self.end_scope();
            self.expect(Token::End, "end")?;
            return Ok(Stmt::NumericFor { var, start, limit, step, body });
        }
        let mut names = vec![first];
        while self.check(&Token::Comma) {
            names.push(self.name()?);
        }
        self.expect(Token::In, "in")?;
        let mut exprs = self.expression_list()?;
        // `all(c)` makes a closure and its variables. A loop can do without.
        if names.len() == 1
            && let [Expr::Call(function, args)] = exprs.as_mut_slice()
            && matches!(&**function, Expr::Global(name) if **name == *b"all")
            && args.len() == 1
        {
            args.insert(0, core::mem::replace(&mut **function, Expr::Global(self.intern("__all"))));
        }
        self.expect(Token::Do, "do")?;
        self.begin_scope();
        let vars = names.into_iter().map(|name| self.declare(name)).collect();
        let body = self.block()?;
        self.end_scope();
        self.expect(Token::End, "end")?;
        Ok(Stmt::GenericFor { vars, exprs, body })
    }

    /// `function a.b.c:m(...) ... end`
    fn function_statement(&mut self) -> Result<Stmt, ParseError> {
        self.advance();
        let first = self.name()?;
        let mut full_name = String::from(&*first);
        let mut target_expr = self.variable_expr(first.clone());
        let mut fields = Vec::new();
        while self.check(&Token::Dot) {
            let field = self.name()?;
            full_name.push('.');
            full_name.push_str(&field);
            fields.push(field);
        }
        let method = if self.check(&Token::Colon) {
            let name = self.name()?;
            full_name.push(':');
            full_name.push_str(&name);
            Some(name)
        } else {
            None
        };
        let function = Expr::Function(self.function_body(full_name.into(), method.is_some())?);
        let target = match (fields.pop(), method) {
            (None, None) => self.variable_target(first),
            (last, method) => {
                for field in fields {
                    target_expr = Expr::Field(Box::new(target_expr), self.intern(&field));
                }
                match (last, method) {
                    (Some(last), Some(method)) => Target::Field(Expr::Field(Box::new(target_expr), self.intern(&last)), self.intern(&method)),
                    (Some(last), None) => Target::Field(target_expr, self.intern(&last)),
                    (None, Some(method)) => Target::Field(target_expr, self.intern(&method)),
                    (None, None) => unreachable!(),
                }
            }
        };
        Ok(Stmt::Assign(vec![target], vec![function]))
    }

    /// The local or parameter called `_ENV` in scope, which holds the
    /// globals (`name` is one) in place of the global table.
    fn local_env(&mut self, name: &str) -> Option<Expr> {
        if name == "_ENV" {
            return None;
        }
        match self.resolve("_ENV".into()) {
            Variable::Local(slot) => Some(Expr::Local(slot)),
            Variable::Upvalue(index) => Some(Expr::Upvalue(index)),
            Variable::Global(_) => None,
        }
    }

    fn variable_expr(&mut self, name: Rc<str>) -> Expr {
        match self.resolve(name) {
            Variable::Local(slot) => Expr::Local(slot),
            Variable::Upvalue(index) => Expr::Upvalue(index),
            Variable::Global(name) => match self.local_env(&name) {
                Some(env) => Expr::Field(Box::new(env), self.intern(&name)),
                None => Expr::Global(self.intern(&name)),
            },
        }
    }

    fn variable_target(&mut self, name: Rc<str>) -> Target {
        match self.resolve(name) {
            Variable::Local(slot) => Target::Local(slot),
            Variable::Upvalue(index) => Target::Upvalue(index),
            Variable::Global(name) => match self.local_env(&name) {
                Some(env) => Target::Field(env, self.intern(&name)),
                None => Target::Global(self.intern(&name)),
            },
        }
    }

    /// Parameters and body after the name; `method` adds `self`.
    fn function_body(&mut self, name: Rc<str>, method: bool) -> Result<Rc<Proto>, ParseError> {
        self.expect(Token::LParen, "(")?;
        self.functions.push(FunctionState::new(false));
        let mut params = Vec::new();
        if method {
            params.push(self.declare("self".into()));
        }
        if !self.check(&Token::RParen) {
            loop {
                if self.check(&Token::Ellipsis) {
                    self.function().vararg = true;
                    break;
                }
                let name = self.name()?;
                params.push(self.declare(name));
                if !self.check(&Token::Comma) {
                    break;
                }
            }
            self.expect(Token::RParen, ")")?;
        }
        let body = self.block()?;
        self.expect(Token::End, "end")?;
        let state = self.functions.pop().unwrap_or_else(|| FunctionState::new(false));
        Ok(Rc::new(state.finish(name, params, body)))
    }

    fn expression_statement(&mut self) -> Result<Stmt, ParseError> {
        let first = self.suffixed_expression()?;
        match self.peek() {
            Token::Assign | Token::Comma => {
                let mut targets = vec![self.to_target(first)?];
                while self.check(&Token::Comma) {
                    let next = self.suffixed_expression()?;
                    targets.push(self.to_target(next)?);
                }
                self.expect(Token::Assign, "=")?;
                let values = self.expression_list()?;
                Ok(Stmt::Assign(targets, values))
            }
            Token::AssignOp(op) => {
                let op = *op;
                self.advance();
                let target = self.to_target(first)?;
                let value = self.expression()?;
                Ok(Stmt::Compound(target, op, value))
            }
            _ => match first {
                call @ (Expr::Call(..) | Expr::Method(..)) => Ok(Stmt::Expr(call)),
                _ => Err(self.error("syntax error")),
            },
        }
    }

    fn to_target(&self, expr: Expr) -> Result<Target, ParseError> {
        Ok(match expr {
            Expr::Local(slot) => Target::Local(slot),
            Expr::Upvalue(index) => Target::Upvalue(index),
            Expr::Global(name) => Target::Global(name),
            Expr::Index(object, key) => Target::Index(*object, *key),
            Expr::Field(object, name) => Target::Field(*object, name),
            _ => return Err(self.error("cannot assign")),
        })
    }

    fn expression_list(&mut self) -> Result<Vec<Expr>, ParseError> {
        let mut list = vec![self.expression()?];
        while self.check(&Token::Comma) {
            list.push(self.expression()?);
        }
        Ok(list)
    }

    fn expression(&mut self) -> Result<Expr, ParseError> {
        self.binary_expression(0)
    }

    fn binary_expression(&mut self, min_precedence: u8) -> Result<Expr, ParseError> {
        let unary = match self.peek() {
            Token::Not => Some(UnOp::Not),
            Token::Minus => Some(UnOp::Neg),
            Token::Hash => Some(UnOp::Len),
            Token::Tilde => Some(UnOp::BNot),
            Token::At => Some(UnOp::Peek),
            Token::Percent => Some(UnOp::Peek2),
            Token::Dollar => Some(UnOp::Peek4),
            _ => None,
        };
        let mut left = if let Some(op) = unary {
            self.advance();
            let operand = self.binary_expression(UNARY_PRECEDENCE)?;
            match (op, operand) {
                (UnOp::Neg, Expr::Number(n)) => Expr::Number(n.neg()),
                (op, operand) => Expr::Unary(op, Box::new(operand)),
            }
        } else {
            self.simple_expression()?
        };
        while let Some((op, left_precedence, right_precedence)) = binary_op(self.peek()) {
            if left_precedence <= min_precedence {
                break;
            }
            self.advance();
            let right = self.binary_expression(right_precedence)?;
            left = match op {
                BinOp::And => Expr::And(Box::new(left), Box::new(right)),
                BinOp::Or => Expr::Or(Box::new(left), Box::new(right)),
                op => Expr::Binary(op, Box::new(left), Box::new(right)),
            };
        }
        Ok(left)
    }

    fn simple_expression(&mut self) -> Result<Expr, ParseError> {
        let expr = match self.peek().clone() {
            Token::Nil => Expr::Nil,
            Token::True => Expr::True,
            Token::False => Expr::False,
            Token::Number(n) => Expr::Number(n),
            Token::Str(s) => Expr::Str(s),
            Token::Ellipsis => {
                if !self.function().vararg {
                    return Err(self.error("cannot use '...' outside a vararg function"));
                }
                Expr::Vararg
            }
            Token::Function => {
                self.advance();
                return Ok(Expr::Function(self.function_body("anonymous".into(), false)?));
            }
            Token::LBrace => return self.table(),
            Token::Question => return self.print_shorthand(),
            _ => return self.suffixed_expression(),
        };
        self.advance();
        Ok(expr)
    }

    /// `?a, b` prints the rest of the line (also in `return ?a, b`).
    fn print_shorthand(&mut self) -> Result<Expr, ParseError> {
        self.advance();
        let args = self.expression_list()?;
        Ok(Expr::Call(Box::new(Expr::Global(self.intern("print"))), args))
    }

    fn primary_expression(&mut self) -> Result<Expr, ParseError> {
        match self.advance() {
            Token::Name(name) => {
                let expr = self.variable_expr(name.clone());
                // PICO-8's own functions can be called with any `_ENV`.
                let called = matches!(self.peek(), Token::LParen | Token::Str(_) | Token::LBrace);
                if called && matches!(expr, Expr::Field(..)) && crate::api::is_native(&name) {
                    let native = Expr::Global(self.intern(&name));
                    return Ok(Expr::Or(Box::new(expr), Box::new(native)));
                }
                Ok(expr)
            }
            Token::LParen => {
                let inner = self.expression()?;
                self.expect(Token::RParen, ")")?;
                Ok(match inner {
                    e @ (Expr::Call(..) | Expr::Method(..) | Expr::Vararg) => Expr::Paren(Box::new(e)),
                    e => e,
                })
            }
            _ => {
                self.position -= 1;
                Err(self.error("unexpected symbol"))
            }
        }
    }

    fn suffixed_expression(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.primary_expression()?;
        loop {
            match self.peek() {
                Token::Dot => {
                    self.advance();
                    let name = self.name()?;
                    expr = Expr::Field(Box::new(expr), self.intern(&name));
                }
                Token::LBracket => {
                    self.advance();
                    let key = self.expression()?;
                    self.expect(Token::RBracket, "]")?;
                    expr = match key {
                        Expr::Str(name) => Expr::Field(Box::new(expr), self.intern_bytes(name)),
                        key => Expr::Index(Box::new(expr), Box::new(key)),
                    };
                }
                Token::Colon => {
                    self.advance();
                    let name = self.name()?;
                    let args = self.call_arguments()?;
                    expr = Expr::Method(Box::new(expr), self.intern(&name), args);
                }
                // Arguments on a later line would be ambiguous; Lua reads
                // them as a call too, but PICO-8 code relies on new lines.
                Token::LParen if self.line() == self.previous_line() => {
                    let args = self.call_arguments()?;
                    expr = Expr::Call(Box::new(expr), args);
                }
                Token::LBrace | Token::Str(_) => {
                    let args = self.call_arguments()?;
                    expr = Expr::Call(Box::new(expr), args);
                }
                _ => return Ok(expr),
            }
        }
    }

    fn call_arguments(&mut self) -> Result<Vec<Expr>, ParseError> {
        match self.peek().clone() {
            Token::Str(s) => {
                self.advance();
                Ok(vec![Expr::Str(s)])
            }
            Token::LBrace => Ok(vec![self.table()?]),
            Token::LParen => {
                self.advance();
                if self.check(&Token::RParen) {
                    return Ok(Vec::new());
                }
                let args = self.expression_list()?;
                self.expect(Token::RParen, ")")?;
                Ok(args)
            }
            _ => Err(self.error("function arguments expected")),
        }
    }

    fn table(&mut self) -> Result<Expr, ParseError> {
        self.expect(Token::LBrace, "{")?;
        let mut items = Vec::new();
        while !self.check(&Token::RBrace) {
            let item = match (self.peek(), self.peek_at(1)) {
                (Token::LBracket, _) => {
                    self.advance();
                    let key = self.expression()?;
                    self.expect(Token::RBracket, "]")?;
                    self.expect(Token::Assign, "=")?;
                    TableItem::Keyed(key, self.expression()?)
                }
                (Token::Name(name), Token::Assign) => {
                    let name = name.clone();
                    self.position += 2;
                    TableItem::Named(self.intern(&name), self.expression()?)
                }
                _ => TableItem::Positional(self.expression()?),
            };
            items.push(item);
            if !self.check(&Token::Comma) && !self.check(&Token::Semicolon) {
                self.expect(Token::RBrace, "}")?;
                break;
            }
        }
        Ok(Expr::Table(items))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pico8_forms() {
        let source = "local a = 1\nfunction f(x) return function() return x + a end end\nif (a != 2) a += 1\n?a\nfor i=1,3 do a -= i end\nt = {1, b=2, [3]=4}\nt.b, a = a, t:m()\n";
        let main = parse(source.as_bytes()).unwrap();
        assert_eq!(main.body.stmts.len(), 7);
        // `a` is captured by the inner closure: a cell in main.
        assert!(matches!(&main.body.stmts[0], Stmt::Local(b, _) if b[0].captured));
    }

    #[test]
    fn reports_errors_with_lines() {
        let error = parse(b"x = 1\ny = = 2\n").unwrap_err();
        assert_eq!(error.line, 2);
    }
}
