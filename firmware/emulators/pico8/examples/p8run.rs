/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Run a cartridge headless: `p8run CART FRAMES [--dump DIR EVERY]
//! [--keys FRAME:BITS,...] [--autoplay] [--jit] [--audio FILE]`. Frames are written as PPM;
//! `--keys` holds the button bits from each listed frame on (`--keys2` the
//! second player's), `--autoplay`
//! plays (runs, jumps, dashes), `--jit` runs translated code (a 32-bit build
//! with that feature), `--exec FRAME:CODE` runs Lua in the cart
//! before that frame, `--carts DIR` has the carts that this one loads;
//! audio is raw
//! 16-bit mono at 22050 Hz.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Counts heap calls, to keep the interpreter's allocator traffic low (on
/// the frame each call takes a lock shared by both cores).
struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

// SAFETY: forwards to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;
use std::{env, fs};
use kameno_pico8::{Cart, Handover, Player};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    let usage = "usage: p8run CART FRAMES [--dump DIR EVERY] [--keys FRAME:BITS,...] [--keys2 FRAME:BITS,...] [--autoplay] [--jit] [--audio FILE]";
    let path = args.get(1).ok_or(usage)?;
    let cart = Cart::load(&fs::read(path)?).map_err(|e| format!("{e:?}"))?;
    let frames: u32 = args.get(2).ok_or(usage)?.parse()?;
    let mut dump = None;
    let mut keys: [Vec<(u32, u8)>; 2] = Default::default();
    let mut audio_path = None;
    let mut autoplay = false;
    let mut jit = false;
    let mut carts = None;
    let mut exec: Vec<(u32, String)> = Vec::new();
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--dump" => {
                dump = Some((args[i + 1].clone(), args[i + 2].parse::<u32>()?));
                i += 3;
            }
            option @ ("--keys" | "--keys2") => {
                let keys = &mut keys[usize::from(option == "--keys2")];
                for item in args[i + 1].split(',') {
                    let (frame, bits) = item.split_once(':').ok_or("--keys FRAME:BITS")?;
                    keys.push((frame.parse()?, bits.parse()?));
                }
                i += 2;
            }
            "--exec" => {
                let (frame, code) = args[i + 1].split_once(':').ok_or("--exec FRAME:CODE")?;
                exec.push((frame.parse::<u32>()?, code.to_string()));
                i += 2;
            }
            "--carts" => {
                carts = Some(args[i + 1].clone());
                i += 2;
            }
            "--jit" => {
                jit = true;
                i += 1;
            }
            "--autoplay" => {
                autoplay = true;
                i += 1;
            }
            "--audio" => {
                audio_path = Some(args[i + 1].clone());
                i += 2;
            }
            _ => return Err(usage.into()),
        }
    }
    let start = Instant::now();
    let play = |cart: Cart, last: Option<Handover>| match jit {
        #[cfg(feature = "jit")]
        true => {
            // The emulator sees this process's own addresses.
            let code = kameno_gba::jit::code::HeapCode::at_host_address(4 << 20);
            Player::with_jit(cart, last, Box::new(code))
        }
        #[cfg(not(feature = "jit"))]
        true => Err("built without the jit feature".into()),
        false => Player::after(cart, last),
    };
    let mut player = play(cart, None)?;
    let allocations_before = ALLOCATIONS.load(Ordering::Relaxed);
    let mut times = Vec::new();
    let (mut collections, mut collected) = (0, Vec::new());
    let mut audio = Vec::new();
    let samples_per_frame = 22050 / player.fps() as usize;
    let mut buttons = 0;
    for frame in 0..frames {
        let held = |player: usize| keys[player].iter().rev().find(|(f, _)| *f <= frame).map(|&(_, bits)| bits);
        if let Some(bits) = held(0) {
            buttons = bits;
        }
        player.vm.machine.set_buttons(1, held(1).unwrap_or(0));
        if autoplay {
            buttons = kameno_pico8::autoplay::buttons(frame);
        }
        for (_, code) in exec.iter().filter(|(f, _)| *f == frame) {
            let chunk = kameno_pico8::parser::parse(code.as_bytes()).map_err(|e| e.message)?;
            let start = Instant::now();
            player.vm.run_main(chunk).map_err(|e| e.message)?;
            eprintln!("exec at frame {frame}: {:.0} us", start.elapsed().as_secs_f64() * 1e6);
        }
        let frame_start = Instant::now();
        player.frame(buttons).map_err(|error| format!("frame {frame}: {error}"))?;
        if let Some(last) = player.take_handover() {
            eprintln!("frame {frame}: load {:?}", last.name);
            let files = last.files().map(|file| format!("{}/{file}", carts.as_deref().unwrap_or(".")));
            let file = if last.name.is_empty() { path } else { files.iter().find(|file| fs::exists(file).unwrap_or(false)).ok_or(format!("no cart {}", last.name))? };
            drop(player);
            player = play(Cart::load(&fs::read(file)?).map_err(|e| format!("{e:?}"))?, Some(last)).map_err(|error| format!("frame {frame}: {error}"))?;
        }
        times.push(frame_start.elapsed().as_secs_f64() * 1e6);
        player.vm.prepare_collection();
        if player.vm.heap.collections != collections {
            collections = player.vm.heap.collections;
            collected.push(frame);
        }
        let mut chunk = vec![0i16; samples_per_frame];
        player.vm.machine.render_audio(&mut chunk);
        audio.extend(chunk);
        if let Some((dir, every)) = &dump
            && frame % every == 0
        {
            let mut ppm = "P6\n128 128\n255\n".to_string().into_bytes();
            ppm.extend(player.vm.machine.screen_rgb888().flatten());
            fs::write(format!("{dir}/frame{frame:05}.ppm"), ppm)?;
        }
    }
    let elapsed = start.elapsed();
    eprintln!("{frames} frames in {:.2?} ({:.3} ms/frame)", elapsed, elapsed.as_secs_f64() * 1000.0 / frames as f64);
    eprintln!("heap calls per frame: {:.1}", (ALLOCATIONS.load(Ordering::Relaxed) - allocations_before) as f64 / frames as f64);
    let mut sorted = times.clone();
    sorted.sort_by(f64::total_cmp);
    if let (Some(median), Some(p99), Some(worst)) = (sorted.get(sorted.len() / 2), sorted.get(sorted.len() * 99 / 100), sorted.last()) {
        let slow: Vec<String> = times.iter().enumerate().filter(|(_, t)| **t > median * 4.0).take(12).map(|(f, t)| format!("{f}:{t:.0}")).collect();
        eprintln!("made (tables, closures, cells) {:?} over {frames} frames; slots {:?}; live {}", player.vm.heap.made, player.vm.heap.slots(), player.vm.heap.live());
        eprintln!("collections at frames {:?}", &collected[..collected.len().min(20)]);
        eprintln!("frame us: median {median:.0}, p99 {p99:.0}, worst {worst:.0}; slow frames {slow:?}");
    }
    let gc_start = Instant::now();
    for _ in 0..100 {
        player.vm.collect_garbage();
    }
    eprintln!("collection: {:.0} us", gc_start.elapsed().as_secs_f64() * 1e4);
    if let Some(path) = audio_path {
        fs::write(path, audio.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>())?;
    }
    Ok(())
}

