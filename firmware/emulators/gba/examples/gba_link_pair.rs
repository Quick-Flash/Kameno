/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Two GBAs on a link cable, on the PC.
//!
//! `gba_link_pair ROM ROM FRAMES OUTPUT [--keys SCRIPT] [--keys2 SCRIPT] [--every N] [--connect FRAME] [--saves FILE FILE]`
//!
//! `SCRIPT` is as in `headless`. The second machine has the keys of the
//! first unless `--keys2` is given. Every N frames (default 300) both
//! pictures go side by side to `OUTPUT-FRAME.ppm`.

use std::{env, fs};
use kameno_gba::{AUDIO_FRAME_SAMPLES, Boot, GameBoyAdvance, RunResult, rom_words};

type Error = Box<dyn std::error::Error>;
type Machine = GameBoyAdvance<Vec<u32>>;
/// What a frame does on its own before the other machine has a turn.
const SLICE: u32 = 280_896 / 16;

fn keys_at(script: &str, frame: usize) -> Result<u16, Error> {
    const NAMES: [&str; 10] = ["A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L"];
    let mut held = 0;
    for entry in script.split(';').filter(|entry| !entry.trim().is_empty()) {
        let (frames, keys) = entry.split_once(':').ok_or("expected FIRST-LAST:KEYS")?;
        let (first, last) = frames.split_once('-').unwrap_or((frames, frames));
        if (first.trim().parse()?..=last.trim().parse()?).contains(&frame) {
            for key in keys.split('+') {
                held |= 1 << NAMES.iter().position(|name| *name == key.trim()).ok_or("unknown key")?;
            }
        }
    }
    Ok(held)
}

fn picture(machines: &[Machine; 2]) -> Vec<u8> {
    let mut out = b"P6 480 160 255\n".to_vec();
    for y in 0..160 {
        for machine in machines {
            for pixel in &machine.frame()[y * 240..][..240] {
                out.extend([0, 5, 10].map(|shift| ((pixel >> shift & 31) << 3) as u8));
            }
        }
    }
    out
}

fn main() -> Result<(), Error> {
    let mut positional = Vec::new();
    let (mut keys, mut keys2, mut every, mut connect, mut saves) = (String::new(), None, 300, 0, Vec::new());
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or("missing value");
        match arg.as_str() {
            "--keys" => keys = value()?,
            "--keys2" => keys2 = Some(value()?),
            "--every" => every = value()?.parse()?,
            "--connect" => connect = value()?.parse()?,
            "--saves" => saves = vec![value()?, value()?],
            _ => positional.push(arg),
        }
    }
    let [rom1, rom2, frames, output] = positional.as_slice() else { return Err("usage: gba_link_pair ROM ROM FRAMES OUTPUT".into()) };
    let new = |rom: &str| -> Result<Machine, Error> {
        let mut machine = GameBoyAdvance::new(rom_words(&fs::read(rom)?), Boot::Cartridge).map_err(|e| format!("{e:?}"))?;
        #[cfg(feature = "jit")]
        machine.enable_jit(Box::new(kameno_gba::jit::code::HeapCode::new(4 << 20, kameno_gba::jit::emu::CODE_BASE)));
        machine.set_rtc_time(1_095_422_400);
        Ok(machine)
    };
    let mut machines = [new(rom1)?, new(rom2)?];
    for (machine, save) in machines.iter_mut().zip(&saves) {
        machine.load_save(&fs::read(save)?);
    }
    let scripts = [keys.clone(), keys2.unwrap_or(keys)];
    let mut pcm = [0; AUDIO_FRAME_SAMPLES];
    let mut messages = 0u32;
    let mut waits = 0u32;
    for frame in 0..frames.parse()? {
        if frame == connect {
            machines[0].connect_link(Some(true));
            machines[1].connect_link(Some(false));
        }
        for (machine, script) in machines.iter_mut().zip(&scripts) {
            machine.set_keys(keys_at(script, frame)?);
        }
        let mut done = [false; 2];
        let mut turns = 0;
        while done != [true; 2] {
            turns += 1;
            if turns > 100_000 {
                return Err(format!("frame {frame}: both wait").into());
            }
            for unit in 0..2 {
                // One with its frame done goes on: the other may need it.
                let result = machines[unit].run(SLICE);
                done[unit] |= result == RunResult::FrameReady;
                let mut sent = false;
                while let Some(message) = machines[unit].take_link_message() {
                    machines[1 - unit].receive_link_message(message);
                    (messages, sent) = (messages + 1, true);
                }
                waits += u32::from(result == RunResult::Link && !sent);
            }
        }
        for machine in &mut machines {
            machine.copy_audio(&mut pcm);
        }
        if frame % every == every - 1 {
            fs::write(format!("{output}-{frame:05}.ppm"), picture(&machines))?;
            println!("frame {frame}: {messages} messages, {waits} waits");
        }
    }
    Ok(())
}
