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

/// What a cart leaves to the one it loads.
pub struct Handover {
    /// The cart asked for, as in `load`; empty for the one started first.
    pub name: String,
    came_from: Option<String>,
    parameter: alloc::vec::Vec<u8>,
    memory: alloc::boxed::Box<[u8; 0x10000]>,
}

impl Handover {
    /// For the first cart: its saved numbers, which it may read right away.
    pub fn saved(data: &[u8; 256]) -> Self {
        let mut memory = alloc::boxed::Box::new([0; 0x10000]);
        memory[machine::CART_DATA..machine::CART_DATA + 256].copy_from_slice(data);
        Handover { name: String::new(), came_from: None, parameter: alloc::vec::Vec::new(), memory }
    }

    /// The files that can have the cart, the likeliest first.
    pub fn files(&self) -> [String; 2] {
        let name = self.name.trim_start_matches('#');
        let name = name.rsplit_once('/').map_or(name, |(_, file)| file);
        let name = name.strip_suffix(".png").unwrap_or(name);
        let name = name.strip_suffix(".p8").unwrap_or(name);
        [format!("{name}.p8.png"), format!("{name}.p8")]
    }

    fn give(self, vm: &mut Vm) {
        vm.machine.inherit(&self.memory);
        vm.parameter = self.parameter;
        vm.cart_name = self.name;
        vm.came_from = self.came_from;
    }
}

impl Player {
    /// Load, compile and start a cartridge (runs its top level and `_init`,
    /// up to the first `flip`).
    pub fn new(cart: Cart) -> Result<Self, String> {
        Self::after(cart, None)
    }

    /// As `new`, for a cart that another one loaded.
    pub fn after(cart: Cart, last: Option<Handover>) -> Result<Self, String> {
        let mut vm = Vm::new(Machine::new(&cart));
        if let Some(last) = last {
            last.give(&mut vm);
        }
        Self::start(vm, cart)
    }

    /// As `after`, translating the cart's code to `code` (see `jit`).
    #[cfg(feature = "jit")]
    pub fn with_jit(cart: Cart, last: Option<Handover>, code: alloc::boxed::Box<dyn kameno_gba::jit::code::CodeMemory>) -> Result<Self, String> {
        let mut vm = Vm::new(Machine::new(&cart));
        if let Some(last) = last {
            last.give(&mut vm);
        }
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
        let done = vm.start_compiled(main);
        let mut player = Player { vm, cart, programs, sixty: false, stage: Stage::Main };
        let started = match done {
            Ok(true) => player.finish_main(),
            done => done.map_err(|e| e.message),
        };
        match started {
            Ok(true) => player.stage = Stage::Update,
            // The next frame does what it asked for.
            Err(_) if player.leaves() => {}
            started => _ = started?,
        }
        Ok(player)
    }

    /// The cart asked for a restart or for another cart.
    fn leaves(&self) -> bool {
        self.vm.restart || self.vm.load.is_some()
    }

    pub fn asks_for_cart(&self) -> bool {
        self.vm.load.is_some()
    }

    /// The other cart that this one asked for. With one, this player is
    /// done: start the next with [`after`](Self::after).
    pub fn take_handover(&mut self) -> Option<Handover> {
        let (name, came_from) = self.vm.load.take()?;
        Some(Handover {
            name,
            came_from,
            parameter: core::mem::take(&mut self.vm.parameter),
            memory: core::mem::replace(&mut self.vm.machine.mem, alloc::boxed::Box::new([0; 0x10000])),
        })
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
    /// O, X). Then see [`take_handover`](Self::take_handover).
    pub fn frame(&mut self, buttons: u8) -> Result<(), String> {
        self.vm.machine.set_buttons(0, buttons);
        let result = if self.leaves() { Ok(()) } else { self.step() };
        if self.vm.restart {
            return self.restart();
        }
        if self.vm.load.is_some() { Ok(()) } else { result }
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
        vm.parameter = core::mem::take(&mut self.vm.parameter);
        vm.cart_name = core::mem::take(&mut self.vm.cart_name);
        vm.came_from = self.vm.came_from.take();
        api::register(&mut vm);
        #[cfg(feature = "jit")]
        for program in &self.programs {
            vm.keep_globals(program);
        }
        let mut next = Self::begin(vm, cart, self.programs.clone())?;
        let new = &mut next.vm.machine;
        new.cart_data_bytes().copy_from_slice(&data);
        next.vm.set_gc_deferred(self.vm.gc_deferred());
        *self = next;
        Ok(())
    }
}
