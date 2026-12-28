/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Two machines linked in this process, with scripted buttons, a fixed
//! message delay, and screenshots: a repeatable link test.
//!
//!     cargo run --release --target x86_64-unknown-linux-gnu -p kameno-gb \
//!         --example link_pair -- <rom A> <rom B> <frames> <out dir> \
//!         <script A> <script B> [delay in scanlines, default 80 (9 ms)]
//!
//! A `.sav` beside a ROM is loaded, never written. A script has one command
//! per line (`#` starts a comment):
//!
//!     <frame> <button>[+<button>...] [frames held, default 6]
//!     shot <frame>
//!
//! Buttons: a b select start right left up down. Screenshots are written as
//! `<out dir>/<a|b>-<frame>.ppm`.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use kameno_gb::core::{CgbState, Gb, GbInitError, GbSerialRxRet, Host};
use kameno_gb::link::{Endpoint, Link};

const WIDTH: usize = 160;
const HEIGHT: usize = 144;

type Error = Box<dyn std::error::Error>;

struct Script {
    /// (first frame, last frame, joypad bits pressed)
    presses: Vec<(u32, u32, u8)>,
    shots: Vec<u32>,
}

fn button(name: &str) -> Result<u8, Error> {
    Ok(match name {
        "a" => 1,
        "b" => 2,
        "select" => 4,
        "start" => 8,
        "right" => 16,
        "left" => 32,
        "up" => 64,
        "down" => 128,
        _ => return Err(format!("unknown button {name}").into()),
    })
}

fn script(path: &OsString) -> Result<Script, Error> {
    let text = std::fs::read_to_string(path)?;
    let mut script = Script {
        presses: Vec::new(),
        shots: Vec::new(),
    };
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            [] => {}
            ["shot", frame] => script.shots.push(frame.parse()?),
            [frame, buttons] | [frame, buttons, _] => {
                let held: u32 = words.get(2).map_or(Ok(6), |h| h.parse())?;
                let first: u32 = frame.parse()?;
                let mut bits = 0;
                for name in buttons.split('+') {
                    bits |= button(name)?;
                }
                script.presses.push((first, first + held - 1, bits));
            }
            _ => return Err(format!("bad script line: {line}").into()),
        }
    }
    Ok(script)
}

impl Script {
    fn joypad(&self, frame: u32) -> u8 {
        let pressed = self
            .presses
            .iter()
            .filter(|(first, last, _)| (*first..=*last).contains(&frame))
            .fold(0, |acc, (_, _, bits)| acc | bits);
        !pressed
    }
}

fn shot(
    dir: &std::path::Path,
    name: &str,
    frame: u32,
    video: &[[u8; 3]],
) -> Result<(), Error> {
    let mut ppm = format!("P6 {WIDTH} {HEIGHT} 255\n").into_bytes();
    ppm.extend(video.iter().flatten());
    std::fs::write(dir.join(format!("{name}-{frame}.ppm")), ppm)?;
    Ok(())
}

/// Messages from one side to the other, each due a fixed number of
/// scanlines after it was sent.
struct Wire {
    queue: VecDeque<(u32, [u8; 2])>,
    sent: u32,
}

impl Wire {
    fn carry(&mut self, from: &Link, to: &Link, line: u32, latency: u32) {
        while let Some(message) = from.take_outgoing() {
            self.queue.push_back((line + latency, message));
            self.sent += 1;
        }
        while self.queue.front().is_some_and(|(due, _)| *due <= line) {
            if let Some((_, message)) = self.queue.pop_front() {
                to.receive(message);
            }
        }
    }
}


struct Side {
    rom: Vec<u8>,
    ram: Vec<u8>,
    video: Vec<[u8; 3]>,
    link: Endpoint,
}

impl Host for Side {
    fn rom_read(&mut self, addr: u32) -> u8 {
        self.rom.get(addr as usize).copied().unwrap_or(0xff)
    }
    fn rom_len(&self) -> u32 {
        self.rom.len() as u32
    }
    fn cart_ram_read(&mut self, addr: u32) -> u8 {
        self.ram.get(addr as usize).copied().unwrap_or(0xff)
    }
    fn cart_ram_write(&mut self, addr: u32, value: u8) {
        if let Some(byte) = self.ram.get_mut(addr as usize) {
            *byte = value;
        }
    }
    fn draws_lines(&self) -> bool {
        true
    }
    fn draw_line(&mut self, cgb: &CgbState, pixels: &[u8; 160], line: u8) {
        let row = &mut self.video[usize::from(line) * WIDTH..][..WIDTH];
        for (out, &pixel) in row.iter_mut().zip(pixels) {
            *out = if cgb.cgb_mode {
                let palette = if pixel < 32 { &cgb.bg_palette } else { &cgb.oam_palette };
                let i = usize::from(pixel & 31) * 2;
                let bgr = u16::from_le_bytes([palette[i], palette[i + 1]]);
                [0, 5, 10].map(|shift| ((bgr >> shift & 31) << 3) as u8)
            } else {
                [[224, 192, 144, 0][usize::from(pixel & 3)]; 3]
            };
        }
    }
    fn serial_tx(&mut self, byte: u8) {
        self.link.tx(byte);
    }
    fn serial_rx(&mut self, byte: &mut u8) -> GbSerialRxRet {
        self.link.rx(byte)
    }
    fn serial_regs(&mut self, sb: u8, sc: u8) {
        self.link.regs(sb, sc);
    }
}

fn machine(path: &Path, link: &'static Link) -> Result<Box<Gb<Side>>, Error> {
    let mut ram = std::fs::read(path.with_extension("sav")).unwrap_or_default();
    ram.resize(128 * 1024, 0);
    let side = Side { rom: std::fs::read(path)?, ram, video: vec![[0; 3]; WIDTH * HEIGHT], link: Endpoint::on(link) };
    let mut gb = Box::new(Gb::new(side));
    if gb.init() != GbInitError::NoError {
        return Err("cartridge rejected".into());
    }
    Ok(gb)
}

fn main() -> Result<(), Error> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let [rom_a, rom_b, frames, out, script_a, script_b, rest @ ..] = &args[..] else {
        return Err("usage: link_pair <rom A> <rom B> <frames> <out dir> <script A> <script B> [delay in scanlines]".into());
    };
    let frames: u32 = frames.to_string_lossy().parse()?;
    let latency: u32 = rest.first().map_or(Ok(80), |l| l.to_string_lossy().parse())?;
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out)?;
    let scripts = [script(script_a)?, script(script_b)?];
    let links: [&'static Link; 2] = [(); 2].map(|()| &*Box::leak(Box::new(Link::new(|| ()))));
    links[0].set_connected(Some(true));
    links[1].set_connected(Some(false));
    let mut machines = [machine(rom_a.as_ref(), links[0])?, machine(rom_b.as_ref(), links[1])?];
    let mut wires = [(); 2].map(|()| Wire { queue: VecDeque::new(), sent: 0 });
    let mut done = [0u32; 2];
    let mut line = 0u32;
    let mut ready = [true; 2];
    while done.iter().any(|&d| d < frames) {
        line += 1;
        for side in 0..2 {
            // Nine lines at a time, as the frame does.
            if line % 9 == 0 {
                ready[side] = links[side].ready();
            }
            if !ready[side] {
                continue;
            }
            let frame = done[side] + 1;
            let gb = &mut machines[side];
            gb.direct.joypad = scripts[side].joypad(frame);
            if !run_line(gb) {
                continue;
            }
            done[side] = frame;
            links[side].frame();
            if scripts[side].shots.contains(&frame) {
                shot(&out, ["a", "b"][side], frame, &gb.host.video)?;
            }
            if side == 0 && frame % 300 == 0 {
                println!("frame {frame}: sent {} {}; received, dropped, taken {:?} {:?}", wires[0].sent, wires[1].sent, links[0].counts(), links[1].counts());
            }
        }
        wires[0].carry(links[0], links[1], line, latency);
        wires[1].carry(links[1], links[0], line, latency);
    }
    Ok(())
}

/// Runs `gb` for about one scanline; true when a frame ended.
fn run_line(gb: &mut Gb<Side>) -> bool {
    let ly = gb.io.lcd.ly;
    gb.flags.gb_frame = false;
    // About one line of instructions when the LCD is off and LY stands still.
    for _ in 0..120 {
        gb.step();
        if gb.flags.gb_frame {
            return true;
        }
        if gb.io.lcd.ly != ly {
            return false;
        }
    }
    false
}
