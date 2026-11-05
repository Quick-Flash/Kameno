/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::io::{self, Write};
use std::process;

use supren_gb::{apu, core, state};

const RAM_SIZE: usize = 131_072;
const WIDTH: usize = 160;
const HEIGHT: usize = 144;
const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;

/// Host state for one emulator instance: the ROM image, cartridge RAM and the
/// native frame. The core owns this value; nothing is global.
struct Runner {
    rom: Vec<u8>,
    cart_ram: Box<[u8; RAM_SIZE]>,
    video: Box<[[u16; WIDTH]; HEIGHT]>,
}

impl core::Host for Runner {
    fn rom_read(&mut self, addr: u32) -> u8 {
        match self.rom.get(addr as usize) {
            Some(&byte) => byte,
            None => {
                eprintln!("ROM address {addr}");
                process::exit(2);
            }
        }
    }

    fn rom_len(&self) -> u32 {
        self.rom.len() as u32
    }

    fn cart_ram_read(&mut self, addr: u32) -> u8 {
        self.cart_ram[addr as usize]
    }

    fn cart_ram_write(&mut self, addr: u32, value: u8) {
        self.cart_ram[addr as usize] = value;
    }

    fn error(&mut self, kind: core::GbError, addr: u16) {
        eprintln!("core error {kind:?} {addr:04x}");
        // An undefined opcode hangs the emulated CPU, which is hardware
        // behavior; any other error is an emulator fault.
        if kind != core::GbError::InvalidOpcode {
            process::exit(2);
        }
    }

    fn serial_tx(&mut self, byte: u8) {
        let _ = io::stderr().write_all(&[byte]);
    }

    fn draws_lines(&self) -> bool {
        true
    }

    fn draw_line(&mut self, cgb: &core::CgbState, pixels: &[u8; 160], line: u8) {
        let Some(row) = self.video.get_mut(usize::from(line)) else {
            process::abort();
        };
        for (out, &pixel) in row.iter_mut().zip(pixels) {
            *out = if cgb.cgb_mode {
                let palette = if pixel < 32 {
                    &cgb.bg_palette
                } else {
                    &cgb.oam_palette
                };
                let offset = usize::from(pixel & 31) * 2;
                u16::from(palette[offset]) | (u16::from(palette[offset + 1]) << 8)
            } else {
                u16::from(pixel & 3)
            };
        }
    }
}

/// Collects a save in memory.
struct VecSink(Vec<u8>);

impl state::StateSink for VecSink {
    fn write(&mut self, bytes: &[u8]) -> Result<(), state::SinkError> {
        self.0.extend_from_slice(bytes);
        Ok(())
    }
}

fn start(runner: Runner) -> io::Result<Box<core::Gb<Runner>>> {
    let mut gb = Box::new(core::Gb::new(runner));
    apu::minigb_apu_audio_init(&mut gb.apu);
    if gb.init() != core::GbInitError::NoError {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "GB core init failed",
        ));
    }
    gb.init_lcd();
    Ok(gb)
}

/// Saves `gb`, then continues on a fresh instance restored from those saves.
/// The frame buffer is host output, not machine state, so it carries over.
fn round_trip(gb: &mut Box<core::Gb<Runner>>) -> io::Result<()> {
    let fail = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_owned());
    let mut snapshot = VecSink(Vec::new());
    gb.save_state(&mut snapshot)
        .map_err(|_| fail("save_state failed"))?;
    let mut battery = VecSink(Vec::new());
    gb.save_battery(&mut battery)
        .map_err(|_| fail("save_battery failed"))?;

    let runner = Runner {
        rom: gb.host.rom.clone(),
        cart_ram: Box::new([0; RAM_SIZE]),
        video: gb.host.video.clone(),
    };
    let mut fresh = start(runner)?;
    fresh
        .load_battery(&battery.0)
        .map_err(|_| fail("load_battery failed"))?;
    let mut again = VecSink(Vec::new());
    fresh
        .save_battery(&mut again)
        .map_err(|_| fail("save_battery failed"))?;
    if again.0 != battery.0 {
        return Err(fail("battery round trip changed bytes"));
    }
    fresh
        .load_state(&snapshot.0)
        .map_err(|_| fail("load_state failed"))?;
    *gb = fresh;
    Ok(())
}

fn hash_byte(hash: u64, value: u8) -> u64 {
    (hash ^ u64::from(value)).wrapping_mul(FNV_PRIME)
}

fn hash_u16(hash: u64, value: u16) -> u64 {
    hash_byte(hash_byte(hash, value as u8), (value >> 8) as u8)
}

fn sizes() {
    println!(
        "Gb={} apu={} framebuffer={} cart_ram={} u32={} u32={}",
        std::mem::size_of::<core::Gb<Runner>>(),
        std::mem::size_of::<apu::ApuCtx>(),
        std::mem::size_of::<[[u16; WIDTH]; HEIGHT]>(),
        RAM_SIZE,
        std::mem::size_of::<u32>(),
        std::mem::size_of::<u32>(),
    );
}

fn run_rom(
    path: &std::ffi::OsStr,
    frames: u32,
    raw_path: Option<&std::ffi::OsStr>,
    round_trip_at: Option<u32>,
) -> io::Result<()> {
    let rom = fs::read(path)?;
    if rom.len() < 0x150 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ROM shorter than header",
        ));
    }
    let runner = Runner {
        rom,
        cart_ram: Box::new([0; RAM_SIZE]),
        video: Box::new([[0; WIDTH]; HEIGHT]),
    };
    let mut gb = start(runner)?;

    let mut pcm_hash = FNV_OFFSET;
    for frame in 1..=frames {
        gb.run_frame();
        let mut samples = [0i16; apu::AUDIO_SAMPLES_TOTAL as usize];
        apu::minigb_apu_audio_callback(&mut gb.apu, &mut samples);
        for sample in samples {
            pcm_hash = hash_u16(pcm_hash, sample as u16);
        }

        let mut frame_hash = FNV_OFFSET;
        for row in gb.host.video.iter() {
            for &pixel in row {
                frame_hash = hash_u16(frame_hash, pixel);
            }
        }
        let mut memory_hash = FNV_OFFSET;
        for byte in &gb.wram {
            memory_hash = hash_byte(memory_hash, *byte);
        }
        for byte in &gb.vram {
            memory_hash = hash_byte(memory_hash, *byte);
        }
        for byte in &gb.hram_io {
            memory_hash = hash_byte(memory_hash, byte.0);
        }
        for byte in &gb.oam {
            memory_hash = hash_byte(memory_hash, *byte);
        }
        for byte in gb.host.cart_ram.iter() {
            memory_hash = hash_byte(memory_hash, *byte);
        }
        println!(
            "{frame} {:04x} {:02x}{:02x} {:04x} {:04x} {:04x} {:04x} {} {} {} {} {:016x} {:016x} {:016x}",
            gb.cpu_reg.pc,
            gb.cpu_reg.a,
            gb.cpu_reg.f,
            gb.cpu_reg.bc,
            gb.cpu_reg.de,
            gb.cpu_reg.hl,
            gb.cpu_reg.sp,
            u8::from(gb.cgb.cgb_mode),
            gb.cgb.double_speed,
            gb.counter.lcd_count,
            gb.counter.div_count,
            memory_hash,
            frame_hash,
            pcm_hash,
        );
        if round_trip_at == Some(frame) {
            round_trip(&mut gb)?;
        }
    }
    let ram = &gb.host.cart_ram;
    if ram[1..4] == [0xde, 0xb0, 0x61] {
        eprint!("\nstatus={} ", ram[0]);
        for &byte in &ram[4..] {
            if byte == 0 {
                break;
            }
            let _ = io::stderr().write_all(&[byte]);
        }
        eprintln!();
    }
    if let Some(raw_path) = raw_path {
        let mut raw = Vec::with_capacity(WIDTH * HEIGHT * 2);
        for row in gb.host.video.iter() {
            for &pixel in row {
                raw.extend_from_slice(&pixel.to_le_bytes());
            }
        }
        fs::write(raw_path, raw)?;
    }
    Ok(())
}

fn main() {
    let mut args: Vec<_> = std::env::args_os().collect();
    // `--roundtrip-at N` saves after frame N and continues on a restored
    // instance; the trace must match an uninterrupted run.
    let mut round_trip_at = None;
    if args.get(1).is_some_and(|arg| arg == "--roundtrip-at") {
        round_trip_at = match args.get(2).and_then(|n| n.to_str()?.parse::<u32>().ok()) {
            Some(frame) => Some(frame),
            None => process::exit(2),
        };
        args.drain(1..3);
    }
    if args.len() == 2 && args[1] == "--sizes" {
        sizes();
        return;
    }
    if !(args.len() == 3 || args.len() == 4) {
        process::exit(2);
    }
    let frames = match args[2].to_str().and_then(|s| s.parse::<u32>().ok()) {
        Some(frames) => frames,
        None => process::exit(2),
    };
    if let Err(error) = run_rom(
        &args[1],
        frames,
        args.get(3).map(|arg| arg.as_os_str()),
        round_trip_at,
    ) {
        eprintln!("{error}");
        process::exit(2);
    }
}
