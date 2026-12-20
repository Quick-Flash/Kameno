/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A PICO-8 cartridge player: cart loading, an interpreter for PICO-8's
//! Lua dialect with 16.16 fixed-point numbers, and the PICO-8 API.

#![no_std]

extern crate alloc;

pub mod api;
pub mod ast;
pub mod audio;
pub mod autoplay;
pub mod cart;
pub mod compile;
pub mod fix;
pub mod lexer;
pub mod machine;
mod operators;
pub mod parser;
pub mod value;
pub mod vm;

use alloc::format;
use alloc::string::String;

pub use cart::{Cart, CartError};
pub use fix::Fix;
pub use machine::Machine;
pub use vm::Vm;

/// A running cartridge.
pub struct Player {
    pub vm: Vm,
    /// `_update60` instead of `_update`.
    sixty: bool,
}

impl Player {
    /// Load, compile and start a cartridge (runs its top level and `_init`).
    pub fn new(cart: &Cart) -> Result<Self, String> {
        let mut vm = Vm::new(Machine::new(cart));
        api::register(&mut vm);
        let prelude = parser::parse(api::PRELUDE.as_bytes()).map_err(|e| format!("prelude {}: {}", e.line, e.message))?;
        vm.run_main(prelude).map_err(|e| e.message)?;
        let main = parser::parse(&cart.code).map_err(|e| format!("syntax error line {}: {}", e.line, e.message))?;
        vm.run_main(main).map_err(|e| e.message)?;
        let sixty = !matches!(vm.global(b"_update60"), value::Value::Nil);
        vm.machine.fps = if sixty { 60 } else { 30 };
        vm.call_global(b"_init").map_err(|e| e.message)?;
        Ok(Player { vm, sixty })
    }

    /// Frames per second the cart wants: 30 or 60.
    pub fn fps(&self) -> u32 {
        if self.sixty { 60 } else { 30 }
    }

    /// Run one frame with these buttons held (bits: left, right, up, down,
    /// O, X).
    pub fn frame(&mut self, buttons: u8) -> Result<(), String> {
        self.vm.machine.set_buttons(0, buttons);
        let update: &[u8] = if self.sixty { b"_update60" } else { b"_update" };
        self.vm.call_global(update).map_err(|e| e.message)?;
        self.vm.call_global(b"_draw").map_err(|e| e.message)?;
        self.vm.machine.frames += 1;
        Ok(())
    }
}
