/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::io::{self, Write};
use std::process;

use supren_gb::{apu, core};

const RAM_SIZE: usize = 131_072;
const WIDTH: usize = 160;
const HEIGHT: usize = 144;
const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;

static mut ROM_PTR: *const u8 = std::ptr::null();
static mut ROM_LEN: usize = 0;
static mut CART_RAM: [u8; RAM_SIZE] = [0; RAM_SIZE];
static mut VIDEO: [[u16; WIDTH]; HEIGHT] = [[0; WIDTH]; HEIGHT];
static mut APU_PTR: *mut apu::minigb_apu_ctx = std::ptr::null_mut();

fn hash_byte(hash: u64, value: u8) -> u64 {
    (hash ^ u64::from(value)).wrapping_mul(FNV_PRIME)
}

fn hash_u16(hash: u64, value: u16) -> u64 {
    hash_byte(hash_byte(hash, value as u8), (value >> 8) as u8)
}

#[no_mangle]
unsafe extern "C" fn audio_read(address: u16) -> u8 {
    apu::minigb_apu_audio_read(APU_PTR, address)
}

#[no_mangle]
unsafe extern "C" fn audio_write(address: u16, value: u8) {
    apu::minigb_apu_audio_write(APU_PTR, address, value)
}

unsafe extern "C" fn read_rom(_gb: *mut core::gb_s, address: core::uint_fast32_t) -> u8 {
    let address = address as usize;
    if address >= ROM_LEN {
        eprintln!("ROM address {address}");
        process::exit(2);
    }
    *ROM_PTR.add(address)
}

unsafe extern "C" fn read_rom16(gb: *mut core::gb_s, address: core::uint_fast32_t) -> u16 {
    u16::from(read_rom(gb, address)) | (u16::from(read_rom(gb, address + 1)) << 8)
}

unsafe extern "C" fn read_rom32(gb: *mut core::gb_s, address: core::uint_fast32_t) -> u32 {
    u32::from(read_rom16(gb, address)) | (u32::from(read_rom16(gb, address + 2)) << 16)
}

unsafe extern "C" fn read_ram(_gb: *mut core::gb_s, address: core::uint_fast32_t) -> u8 {
    CART_RAM[address as usize]
}

unsafe extern "C" fn write_ram(_gb: *mut core::gb_s, address: core::uint_fast32_t, value: u8) {
    CART_RAM[address as usize] = value;
}

unsafe extern "C" fn core_error(_gb: *mut core::gb_s, kind: core::gb_error_e, value: u16) {
    eprintln!("core error {kind:?} {value:04x}");
    process::exit(2);
}

unsafe extern "C" fn serial(_gb: *mut core::gb_s, value: u8) {
    let _ = io::stderr().write_all(&[value]);
}

unsafe extern "C" fn draw_line(gb: *mut core::gb_s, pixels: *const u8, y: core::uint_fast8_t) {
    let y = y as usize;
    if y >= HEIGHT {
        process::abort();
    }
    for x in 0..WIDTH {
        let pixel = *pixels.add(x);
        if (*gb).cgb.cgbMode != 0 {
            let palette = if pixel < 32 {
                &(*gb).cgb.BGPalette
            } else {
                &(*gb).cgb.OAMPalette
            };
            let offset = usize::from(pixel & 31) * 2;
            VIDEO[y][x] = u16::from(palette[offset]) | (u16::from(palette[offset + 1]) << 8);
        } else {
            VIDEO[y][x] = u16::from(pixel & 3);
        }
    }
}

fn sizes() {
    println!(
        "gb_s={} apu={} framebuffer={} cart_ram={} uint_fast16_t={} uint_fast32_t={}",
        std::mem::size_of::<core::gb_s>(),
        std::mem::size_of::<apu::minigb_apu_ctx>(),
        std::mem::size_of::<[[u16; WIDTH]; HEIGHT]>(),
        RAM_SIZE,
        std::mem::size_of::<core::uint_fast16_t>(),
        std::mem::size_of::<core::uint_fast32_t>(),
    );
}

fn run_rom(
    path: &std::ffi::OsStr,
    frames: u32,
    raw_path: Option<&std::ffi::OsStr>,
) -> io::Result<()> {
    let rom = fs::read(path)?;
    if rom.len() < 0x150 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ROM shorter than header",
        ));
    }
    let mut apu_state: Box<apu::minigb_apu_ctx> = Box::new(unsafe { std::mem::zeroed() });
    unsafe {
        ROM_PTR = rom.as_ptr();
        ROM_LEN = rom.len();
        CART_RAM = [0; RAM_SIZE];
        VIDEO = [[0; WIDTH]; HEIGHT];
        APU_PTR = &mut *apu_state;
        apu::minigb_apu_audio_init(APU_PTR);

        let mut gb: Box<core::gb_s> = Box::new(std::mem::zeroed());
        let gb_ptr = &mut *gb;
        if core::gb_init(
            gb_ptr,
            Some(read_rom),
            Some(read_rom16),
            Some(read_rom32),
            Some(read_ram),
            Some(write_ram),
            Some(core_error),
            std::ptr::null_mut(),
        ) != core::GB_INIT_NO_ERROR
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "GB core init failed",
            ));
        }
        core::gb_init_lcd(gb_ptr, Some(draw_line));
        core::gb_init_serial(gb_ptr, Some(serial), None);

        let mut pcm_hash = FNV_OFFSET;
        for frame in 1..=frames {
            core::gb_run_frame(gb_ptr);
            let mut samples = [0i16; apu::AUDIO_SAMPLES_TOTAL as usize];
            apu::minigb_apu_audio_callback(APU_PTR, samples.as_mut_ptr());
            for sample in samples {
                pcm_hash = hash_u16(pcm_hash, sample as u16);
            }

            let mut frame_hash = FNV_OFFSET;
            for row in &VIDEO {
                for &pixel in row {
                    frame_hash = hash_u16(frame_hash, pixel);
                }
            }
            let mut memory_hash = FNV_OFFSET;
            for byte in &gb_ptr.wram {
                memory_hash = hash_byte(memory_hash, *byte);
            }
            for byte in &gb_ptr.vram {
                memory_hash = hash_byte(memory_hash, *byte);
            }
            for byte in &gb_ptr.hram_io {
                memory_hash = hash_byte(memory_hash, *byte);
            }
            for byte in &gb_ptr.oam {
                memory_hash = hash_byte(memory_hash, *byte);
            }
            for byte in &CART_RAM {
                memory_hash = hash_byte(memory_hash, *byte);
            }
            println!(
                "{frame} {:04x} {:02x}{:02x} {:04x} {:04x} {:04x} {:04x} {} {} {} {} {:016x} {:016x} {:016x}",
                gb_ptr.cpu_reg.pc.reg,
                gb_ptr.cpu_reg.a,
                gb_ptr.cpu_reg.f.reg,
                gb_ptr.cpu_reg.bc.reg,
                gb_ptr.cpu_reg.de.reg,
                gb_ptr.cpu_reg.hl.reg,
                gb_ptr.cpu_reg.sp.reg,
                gb_ptr.cgb.cgbMode,
                gb_ptr.cgb.doubleSpeed,
                gb_ptr.counter.lcd_count,
                gb_ptr.counter.div_count,
                memory_hash,
                frame_hash,
                pcm_hash,
            );
        }
        if CART_RAM[1..4] == [0xde, 0xb0, 0x61] {
            eprint!("\nstatus={} ", CART_RAM[0]);
            for &byte in &CART_RAM[4..] {
                if byte == 0 {
                    break;
                }
                let _ = io::stderr().write_all(&[byte]);
            }
            eprintln!();
        }
        if let Some(raw_path) = raw_path {
            let mut raw = Vec::with_capacity(WIDTH * HEIGHT * 2);
            for row in &VIDEO {
                for &pixel in row {
                    raw.extend_from_slice(&pixel.to_le_bytes());
                }
            }
            fs::write(raw_path, raw)?;
        }
        APU_PTR = std::ptr::null_mut();
        ROM_PTR = std::ptr::null();
        ROM_LEN = 0;
    }
    Ok(())
}

fn main() {
    let args: Vec<_> = std::env::args_os().collect();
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
    if let Err(error) = run_rom(&args[1], frames, args.get(3).map(|arg| arg.as_os_str())) {
        eprintln!("{error}");
        process::exit(2);
    }
}
