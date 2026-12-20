/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Parse a cartridge's code and report errors: `p8parse CART`.

use std::{env, fs};
use kameno_pico8::Cart;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args_os().nth(1).ok_or("usage: p8parse CART")?;
    let cart = Cart::load(&fs::read(path)?).map_err(|e| format!("{e:?}"))?;
    match kameno_pico8::parser::parse(&cart.code) {
        Ok(main) => println!("ok: {} statements, {} slots", main.body.stmts.len(), main.slots),
        Err(e) => println!("line {}: {}", e.line, e.message),
    }
    Ok(())
}
