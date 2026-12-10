/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use rustboyadvance_core::prelude::*;
use std::{env, fs, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (rom, frames, output, bios) = match args.as_slice() {
        [rom, frames, output] => (rom, frames, output, None),
        [rom, frames, output, bios] => (rom, frames, output, Some(fs::read(bios)?)),
        _ => return Err("usage: rustboyadvance-reference ROM FRAMES RGB555_OUTPUT [BIOS]".into()),
    };
    let frames = frames.to_str().ok_or("invalid frame count")?.parse::<usize>()?;
    let cart = GamepakBuilder::new()
        .take_buffer(fs::read(rom)?.into_boxed_slice())
        .with_sram()
        .without_backup_to_file()
        .build()?;
    let skip_bios = bios.is_none();
    let bios = bios.unwrap_or_else(|| vec![0; 0x4000]).into_boxed_slice();
    let mut machine = GameBoyAdvance::new(bios, cart, NullAudio::new());
    if skip_bios {
        machine.skip_bios();
    }

    let start = Instant::now();
    for _ in 0..frames {
        machine.frame();
    }
    eprintln!("{frames} frames in {:?}", start.elapsed());

    let pixels: Vec<_> = machine
        .get_frame_buffer()
        .iter()
        .flat_map(|&pixel| {
            let red = (pixel >> 19) & 31;
            let green = (pixel >> 11) & 31;
            let blue = (pixel >> 3) & 31;
            ((red | green << 5 | blue << 10) as u16).to_le_bytes()
        })
        .collect();
    fs::write(output, pixels)?;
    Ok(())
}
