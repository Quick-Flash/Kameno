/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Print a cartridge's Lua source: `p8dump CART`.

use std::{env, fs};
use supren_pico8::Cart;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args_os().nth(1).ok_or("usage: p8dump CART")?;
    let cart = Cart::load(&fs::read(path)?).map_err(|e| format!("{e:?}"))?;
    std::io::Write::write_all(&mut std::io::stdout(), &cart.code)?;
    Ok(())
}
