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
#[cfg(feature = "jit")]
pub mod jit;
pub mod lexer;
pub mod machine;
mod operators;
pub mod parser;
mod text;
pub mod value;
pub mod vm;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;

pub use cart::{Cart, CartError};
pub use fix::Fix;
pub use machine::Machine;
pub use vm::Vm;

/// A running cartridge.
pub struct Player {
    pub vm: Vm,
    /// For `run()`.
    cart: Cart,
    /// The prelude and the cart's code.
    programs: [Rc<compile::Function>; 2],
    /// `_update60` instead of `_update`.
    sixty: bool,
    stage: Stage,
}

/// What of the cart runs, or runs next. `flip` ends a frame anywhere.
#[derive(Clone, Copy)]
enum Stage {
    Main,
    Init,
    Update,
    Draw,
}

impl Player {
    /// Load, compile and start a cartridge (runs its top level and `_init`,
    /// up to the first `flip`).
    pub fn new(cart: Cart) -> Result<Self, String> {
        let vm = Vm::new(Machine::new(&cart));
        Self::start(vm, cart)
    }

    /// As `new`, translating the cart's code to `code` (see `jit`).
    #[cfg(feature = "jit")]
    pub fn with_jit(cart: Cart, code: alloc::boxed::Box<dyn kameno_gba::jit::code::CodeMemory>) -> Result<Self, String> {
        let mut vm = Vm::new(Machine::new(&cart));
        vm.jit = jit::Jit::new(code);
        Self::start(vm, cart)
    }

    fn start(mut vm: Vm, cart: Cart) -> Result<Self, String> {
        api::register(&mut vm);
        let prelude = parser::parse(api::PRELUDE.as_bytes()).map_err(|e| format!("prelude {}: {}", e.line, e.message))?;
        let prelude = vm.compile(&prelude).map_err(|e| e.message)?;
        let main = parser::parse(&cart.code).map_err(|e| format!("syntax error line {}: {}", e.line, e.message))?;
        let main = vm.compile(&main).map_err(|e| e.message)?;
        Self::begin(vm, cart, [prelude, main])
    }

    fn begin(mut vm: Vm, cart: Cart, programs: [Rc<compile::Function>; 2]) -> Result<Self, String> {
        let [prelude, main] = programs.clone();
        vm.run_compiled(prelude).map_err(|e| e.message)?;
        vm.set_global(b"_ENV", value::Value::Table(vm.globals));
        let done = vm.start_compiled(main).map_err(|e| e.message)?;
        let mut player = Player { vm, cart, programs, sixty: false, stage: Stage::Main };
        if done && player.finish_main()? {
            player.stage = Stage::Update;
        }
        Ok(player)
    }

    /// The top level is done: start `_init`. Returns whether that finished.
    fn finish_main(&mut self) -> Result<bool, String> {
        self.sixty = !matches!(self.vm.global(b"_update60"), value::Value::Nil);
        self.vm.machine.fps = self.fps();
        self.stage = Stage::Init;
        self.vm.start_global(b"_init").map_err(|e| e.message)
    }

    /// Frames per second the cart wants: 30 or 60. Known once its top level
    /// has run, so it can change after a `flip` there.
    pub fn fps(&self) -> u32 {
        if self.sixty { 60 } else { 30 }
    }

    /// Run one frame with these buttons held (bits: left, right, up, down,
    /// O, X).
    pub fn frame(&mut self, buttons: u8) -> Result<(), String> {
        self.vm.machine.set_buttons(0, buttons);
        let result = self.step();
        if self.vm.restart {
            return self.restart();
        }
        result
    }

    fn step(&mut self) -> Result<(), String> {
        self.vm.machine.frames += 1;
        let mut done = self.vm.continue_main().map_err(|e| e.message)?;
        while done {
            done = match self.stage {
                Stage::Main => self.finish_main()?,
                Stage::Init => {
                    self.stage = Stage::Update;
                    true
                }
                Stage::Update => {
                    let update: &[u8] = if self.sixty { b"_update60" } else { b"_update" };
                    let done = self.vm.start_global(update).map_err(|e| e.message)?;
                    self.stage = Stage::Draw;
                    done
                }
                Stage::Draw => {
                    let done = self.vm.start_global(b"_draw").map_err(|e| e.message)?;
                    self.stage = Stage::Update;
                    if done {
                        return Ok(());
                    }
                    done
                }
            };
        }
        Ok(())
    }

    /// Start the cart again; its saved numbers stay, and so does its
    /// compiled code.
    #[inline(never)]
    fn restart(&mut self) -> Result<(), String> {
        let cart = core::mem::replace(&mut self.cart, Cart::empty());
        let mut data = [0; 256];
        data.copy_from_slice(self.vm.machine.cart_data_bytes());
        let mut vm = self.vm.renew(Machine::new(&cart));
        api::register(&mut vm);
        #[cfg(feature = "jit")]
        for program in &self.programs {
            vm.keep_globals(program);
        }
        let mut next = Self::begin(vm, cart, self.programs.clone())?;
        let new = &mut next.vm.machine;
        new.cart_data_bytes().copy_from_slice(&data);
        new.cart_data_dirty |= self.vm.machine.cart_data_dirty;
        next.vm.parameter = core::mem::take(&mut self.vm.parameter);
        next.vm.set_gc_deferred(self.vm.gc_deferred());
        *self = next;
        Ok(())
    }
}
