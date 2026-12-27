/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tokens of PICO-8's Lua dialect: Lua 5.2 plus `!=`, compound assignment,
//! `\` integer division, `^^` and the rotate and logical shift operators,
//! the `@ % $` peek prefixes, `?` print shorthand, `//` comments, and
//! binary and fractional hex numbers.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fix::Fix;

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Name(Rc<str>),
    Number(Fix),
    Str(Rc<[u8]>),
    // Keywords.
    And,
    Break,
    Do,
    Else,
    Elseif,
    End,
    False,
    For,
    Function,
    Goto,
    If,
    In,
    Local,
    Nil,
    Not,
    Or,
    Repeat,
    Return,
    Then,
    True,
    Until,
    While,
    // Symbols.
    Plus,
    Minus,
    Star,
    Slash,
    Backslash,
    Percent,
    Caret,
    Hash,
    Amp,
    Pipe,
    CaretCaret,
    Tilde,
    Shl,
    Shr,
    Lshr,
    Rotl,
    Rotr,
    At,
    Dollar,
    Eq,
    Ne,
    Le,
    Ge,
    Lt,
    Gt,
    Assign,
    /// `op=` compound assignment, carrying the operator.
    AssignOp(BinOp),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    DoubleColon,
    Semicolon,
    Colon,
    Comma,
    Dot,
    Concat,
    Ellipsis,
    /// `?` at the start of a statement: shorthand for `print`.
    Question,
    Eof,
}

/// Binary operators, shared by the lexer (compound assignment) and parser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    IDiv,
    Mod,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    BAnd,
    BOr,
    BXor,
    Shl,
    Shr,
    Lshr,
    Rotl,
    Rotr,
}

#[derive(Clone, Debug)]
pub struct Spanned {
    pub token: Token,
    pub line: u32,
}

#[derive(Debug)]
pub struct LexError {
    pub line: u32,
    pub message: &'static str,
}

pub fn tokenize(source: &[u8]) -> Result<Vec<Spanned>, LexError> {
    let mut lexer = Lexer { chars: source, position: 0, line: 1 };
    let mut tokens = Vec::new();
    loop {
        let (token, line) = lexer.next()?;
        let done = token == Token::Eof;
        tokens.push(Spanned { token, line });
        if done {
            return Ok(tokens);
        }
    }
}

struct Lexer<'a> {
    chars: &'a [u8],
    position: usize,
    line: u32,
}

impl Lexer<'_> {
    fn peek(&self) -> u8 {
        self.chars.get(self.position).copied().unwrap_or(0)
    }

    fn peek_at(&self, offset: usize) -> u8 {
        self.chars.get(self.position + offset).copied().unwrap_or(0)
    }

    fn bump(&mut self) -> u8 {
        let c = self.peek();
        self.position += 1;
        if c == b'\n' {
            self.line += 1;
        }
        c
    }

    fn error(&self, message: &'static str) -> LexError {
        LexError { line: self.line, message }
    }

    /// Skip whitespace and comments.
    fn skip_trivia(&mut self) -> Result<(), LexError> {
        loop {
            match self.peek() {
                b' ' | b'\t' | b'\r' | b'\n' => {
                    self.bump();
                }
                b'-' if self.peek_at(1) == b'-' => {
                    self.position += 2;
                    if self.peek() == b'[' && let Some(level) = self.long_bracket_level() {
                        self.long_string(level)?;
                    } else {
                        while self.peek() != b'\n' && self.position < self.chars.len() {
                            self.bump();
                        }
                    }
                }
                b'/' if self.peek_at(1) == b'/' => {
                    while self.peek() != b'\n' && self.position < self.chars.len() {
                        self.bump();
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    /// At `[`, the level of a long bracket `[==[` (the number of `=`).
    fn long_bracket_level(&self) -> Option<usize> {
        let mut offset = 1;
        while self.peek_at(offset) == b'=' {
            offset += 1;
        }
        (self.peek_at(offset) == b'[').then_some(offset - 1)
    }

    /// Read a long bracket string or comment body at `[`.
    fn long_string(&mut self, level: usize) -> Result<Vec<u8>, LexError> {
        self.position += level + 2;
        // A newline right after the opening bracket is skipped.
        if self.peek() == b'\r' {
            self.bump();
        }
        if self.peek() == b'\n' {
            self.bump();
        }
        let start = self.position;
        loop {
            if self.position >= self.chars.len() {
                return Err(self.error("unfinished long string"));
            }
            if self.peek() == b']' {
                let mut offset = 1;
                while self.peek_at(offset) == b'=' {
                    offset += 1;
                }
                if offset - 1 == level && self.peek_at(offset) == b']' {
                    let text = self.chars[start..self.position].to_vec();
                    self.position += level + 2;
                    return Ok(text);
                }
            }
            self.bump();
        }
    }

    fn next(&mut self) -> Result<(Token, u32), LexError> {
        self.skip_trivia()?;
        let line = self.line;
        let Some(&c) = self.chars.get(self.position) else { return Ok((Token::Eof, line)) };
        let token = match c {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | 0x80.. => self.name(),
            b'0'..=b'9' => self.number()?,
            b'.' if self.peek_at(1).is_ascii_digit() => self.number()?,
            b'"' | b'\'' => {
                self.bump();
                Token::Str(self.quoted(c)?.into())
            }
            b'[' if self.long_bracket_level().is_some() => {
                let level = self.long_bracket_level().unwrap_or(0);
                Token::Str(self.long_string(level)?.into())
            }
            _ => self.symbol()?,
        };
        Ok((token, line))
    }

    fn name(&mut self) -> Token {
        let start = self.position;
        while matches!(self.peek(), b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | 0x80..) {
            self.position += 1;
        }
        // Glyphs (0x80 up) are letters too; the parser's `intern` turns
        // these characters back into P8SCII bytes.
        let word: String = self.chars[start..self.position].iter().map(|&c| c as char).collect();
        match word.as_str() {
            "and" => Token::And,
            "break" => Token::Break,
            "do" => Token::Do,
            "else" => Token::Else,
            "elseif" => Token::Elseif,
            "end" => Token::End,
            "false" => Token::False,
            "for" => Token::For,
            "function" => Token::Function,
            "goto" => Token::Goto,
            "if" => Token::If,
            "in" => Token::In,
            "local" => Token::Local,
            "nil" => Token::Nil,
            "not" => Token::Not,
            "or" => Token::Or,
            "repeat" => Token::Repeat,
            "return" => Token::Return,
            "then" => Token::Then,
            "true" => Token::True,
            "until" => Token::Until,
            "while" => Token::While,
            word => Token::Name(word.into()),
        }
    }

    fn number(&mut self) -> Result<Token, LexError> {
        let start = self.position;
        let radix_prefix = self.peek() == b'0' && matches!(self.peek_at(1), b'x' | b'X' | b'b' | b'B');
        if radix_prefix {
            self.position += 2;
            while self.peek().is_ascii_hexdigit() || self.peek() == b'.' {
                self.position += 1;
            }
        } else {
            while self.peek().is_ascii_digit() || self.peek() == b'.' {
                // `1..2` is a concatenation, not a number. There are no
                // exponents: `0e0` is a number and a name, like `1else`.
                if self.peek() == b'.' && self.peek_at(1) == b'.' {
                    break;
                }
                self.position += 1;
            }
        }
        let text = core::str::from_utf8(&self.chars[start..self.position]).unwrap_or("");
        Fix::parse(text).map(Token::Number).ok_or_else(|| self.error("malformed number"))
    }

    fn quoted(&mut self, quote: u8) -> Result<Vec<u8>, LexError> {
        let mut text = Vec::new();
        loop {
            let c = self.bump();
            match c {
                0 if self.position > self.chars.len() => return Err(self.error("unfinished string")),
                b'\n' => return Err(self.error("unfinished string")),
                c if c == quote => break,
                b'\\' => {
                    let escape = self.bump();
                    match escape {
                        b'n' => text.push(b'\n'),
                        b't' => text.push(b'\t'),
                        b'r' => text.push(b'\r'),
                        b'a' => text.push(7),
                        b'b' => text.push(8),
                        b'f' => text.push(12),
                        b'v' => text.push(11),
                        b'\\' | b'"' | b'\'' => text.push(escape),
                        b'\n' => text.push(b'\n'),
                        b'x' => {
                            let high = hex_value(self.bump()).ok_or_else(|| self.error("bad \\x escape"))?;
                            let low = hex_value(self.bump()).ok_or_else(|| self.error("bad \\x escape"))?;
                            text.push(high << 4 | low);
                        }
                        b'z' => {
                            while matches!(self.peek(), b' ' | b'\t' | b'\r' | b'\n') {
                                self.bump();
                            }
                        }
                        b'0'..=b'9' => {
                            let mut value = u32::from(escape - b'0');
                            for _ in 0..2 {
                                if self.peek().is_ascii_digit() {
                                    value = value * 10 + u32::from(self.bump() - b'0');
                                }
                            }
                            text.push(value as u8);
                        }
                        // P8SCII control codes.
                        b'*' => text.push(1),
                        b'#' => text.push(2),
                        b'-' => text.push(3),
                        b'|' => text.push(4),
                        b'+' => text.push(5),
                        b'^' => text.push(6),
                        other => {
                            text.push(b'\\');
                            text.push(other);
                        }
                    }
                }
                c => text.push(c),
            }
        }
        Ok(text)
    }

    fn symbol(&mut self) -> Result<Token, LexError> {
        // Longest operators first.
        const SYMBOLS: &[(&[u8], Token)] = &[
            (b">>>=", Token::AssignOp(BinOp::Lshr)),
            (b"<<>=", Token::AssignOp(BinOp::Rotl)),
            (b">><=", Token::AssignOp(BinOp::Rotr)),
            (b"...", Token::Ellipsis),
            (b">>>", Token::Lshr),
            (b"<<>", Token::Rotl),
            (b">><", Token::Rotr),
            (b"^^=", Token::AssignOp(BinOp::BXor)),
            (b"<<=", Token::AssignOp(BinOp::Shl)),
            (b">>=", Token::AssignOp(BinOp::Shr)),
            (b"..=", Token::AssignOp(BinOp::Concat)),
            (b"+=", Token::AssignOp(BinOp::Add)),
            (b"-=", Token::AssignOp(BinOp::Sub)),
            (b"*=", Token::AssignOp(BinOp::Mul)),
            (b"/=", Token::AssignOp(BinOp::Div)),
            (b"\\=", Token::AssignOp(BinOp::IDiv)),
            (b"%=", Token::AssignOp(BinOp::Mod)),
            (b"^=", Token::AssignOp(BinOp::Pow)),
            (b"&=", Token::AssignOp(BinOp::BAnd)),
            (b"|=", Token::AssignOp(BinOp::BOr)),
            (b"^^", Token::CaretCaret),
            (b"<<", Token::Shl),
            (b">>", Token::Shr),
            (b"==", Token::Eq),
            (b"~=", Token::Ne),
            (b"!=", Token::Ne),
            (b"<=", Token::Le),
            (b">=", Token::Ge),
            (b"::", Token::DoubleColon),
            (b"..", Token::Concat),
            (b"+", Token::Plus),
            (b"-", Token::Minus),
            (b"*", Token::Star),
            (b"/", Token::Slash),
            (b"\\", Token::Backslash),
            (b"%", Token::Percent),
            (b"^", Token::Caret),
            (b"#", Token::Hash),
            (b"&", Token::Amp),
            (b"|", Token::Pipe),
            (b"~", Token::Tilde),
            (b"@", Token::At),
            (b"$", Token::Dollar),
            (b"<", Token::Lt),
            (b">", Token::Gt),
            (b"=", Token::Assign),
            (b"(", Token::LParen),
            (b")", Token::RParen),
            (b"{", Token::LBrace),
            (b"}", Token::RBrace),
            (b"[", Token::LBracket),
            (b"]", Token::RBracket),
            (b";", Token::Semicolon),
            (b":", Token::Colon),
            (b",", Token::Comma),
            (b".", Token::Dot),
            (b"?", Token::Question),
        ];
        let rest = &self.chars[self.position..];
        for (text, token) in SYMBOLS {
            if rest.starts_with(text) {
                self.position += text.len();
                return Ok(token.clone());
            }
        }
        Err(self.error("unexpected character"))
    }
}

fn hex_value(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}


#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<Token> {
        tokenize(source.as_bytes()).unwrap().into_iter().map(|t| t.token).collect()
    }

    #[test]
    fn pico8_operators_and_comments() {
        assert_eq!(
            kinds("x += 1 // c\ny != 2 -- c\nz \\= 3"),
            [
                Token::Name("x".into()),
                Token::AssignOp(BinOp::Add),
                Token::Number(Fix::ONE),
                Token::Name("y".into()),
                Token::Ne,
                Token::Number(Fix::from_int(2)),
                Token::Name("z".into()),
                Token::AssignOp(BinOp::IDiv),
                Token::Number(Fix::from_int(3)),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn strings_numbers_and_long_brackets() {
        assert_eq!(
            kinds("'a\\nb' [[x]] 0x1.8 1..2"),
            [
                Token::Str(b"a\nb"[..].into()),
                Token::Str(b"x"[..].into()),
                Token::Number(Fix(0x1_8000)),
                Token::Number(Fix::ONE),
                Token::Concat,
                Token::Number(Fix::from_int(2)),
                Token::Eof,
            ]
        );
    }
}
