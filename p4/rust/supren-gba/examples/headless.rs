/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Headless runner for host validation.
//!
//! `headless ROM FRAMES OUTPUT [BIOS] [--keys SCRIPT] [--dump N,N,...] [--save FILE] [--audio FILE]`
//!
//! `SCRIPT` is a `;`-separated list of `FIRST-LAST:KEY+KEY` entries, where
//! frames are inclusive and keys are `A B SELECT START RIGHT LEFT UP DOWN R L`.
//! `--dump` writes extra frames as `OUTPUT.N`. `--save` loads the file as the
//! battery save when it exists and writes the final save back to it.
//! `--audio` writes the interleaved stereo PCM as signed 16-bit little endian.
//! `--deferred` draws each frame afterwards with a `FrameRenderer`, as the
//! two-core firmware does, instead of at each scanline. `--deferred-pair`
//! does the same with two renderers taking frames in an irregular pattern,
//! as the firmware's two renderers do; the frames must come out the same.
//! `--time` sets the cartridge clock in Unix seconds (default 2004-09-17 12:00 UTC);
//! it advances with emulated frames so runs stay deterministic.

use std::{env, ffi::OsString, fs, path::PathBuf, time::Instant};
use supren_gba::{AUDIO_FRAME_SAMPLES, Boot, FrameRenderer, GameBoyAdvance, RenderMode, RunResult, rom_words};

type Error = Box<dyn std::error::Error>;

struct Press {
    first: usize,
    last: usize,
    keys: u16,
}

fn key_bit(name: &str) -> Result<u16, Error> {
    const NAMES: [&str; 10] = ["A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L"];
    NAMES
        .iter()
        .position(|&key| key.eq_ignore_ascii_case(name))
        .map(|bit| 1 << bit)
        .ok_or_else(|| format!("unknown key {name}").into())
}

fn parse_script(script: &str) -> Result<Vec<Press>, Error> {
    script
        .split(';')
        .filter(|entry| !entry.trim().is_empty())
        .map(|entry| {
            let (frames, keys) = entry.split_once(':').ok_or("expected FIRST-LAST:KEYS")?;
            let (first, last) = frames.split_once('-').unwrap_or((frames, frames));
            let keys = keys.split('+').map(|key| key_bit(key.trim())).sum::<Result<u16, _>>()?;
            Ok(Press { first: first.trim().parse()?, last: last.trim().parse()?, keys })
        })
        .collect()
}

/// The P4 benchmark input (`supren-p4/src/gba.rs` with `SUPREN_BENCH_PLAY`).
/// The board's scripted input (`supren-p4` `benchmark_buttons`); `play`
/// as with `SUPREN_BENCH_PLAY`: through the introduction, then walking.
fn bench_buttons(frame: u32, play: bool) -> u16 {
    if (240..650).contains(&frame) && frame % 90 < 4 {
        1 << 3
    } else if play {
        match frame {
            650..6400 if frame % 24 < 4 => 1,
            6400..6600 if frame % 24 < 4 => 1 << 1,
            6600.. if frame % 120 < 24 => {
                if frame % 240 < 120 { 1 << 4 } else { 1 << 5 }
            }
            _ => 0,
        }
    } else if (650..1250).contains(&frame) && frame % 90 < 4 {
        1
    } else if frame >= 1500 && frame % 120 < 24 {
        if frame % 240 < 120 { 1 << 4 } else { 1 << 5 }
    } else {
        0
    }
}

fn write_frame(path: &PathBuf, frame: &[u16]) -> Result<(), Error> {
    let bytes: Vec<_> = frame.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
    Ok(fs::write(path, bytes)?)
}

fn main() -> Result<(), Error> {
    let mut positional = Vec::new();
    let mut script = Vec::new();
    let mut dumps = Vec::new();
    let mut save_path = None;
    let mut audio_path = None;
    let mut deferred = None;
    let mut second = None;
    let mut clock: i64 = 1_095_422_400;
    let mut jit = false;
    let mut jit_worker = false;
    let mut bench_input = false;
    let mut frame_log = false;
    let mut render_times = false;
    let mut bench_play = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{} needs a value", arg.display()));
        match arg.to_str() {
            Some("--keys") => script = parse_script(value()?.to_str().ok_or("invalid script")?)?,
            Some("--dump") => {
                dumps = value()?
                    .to_str()
                    .ok_or("invalid dump list")?
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>()?
            }
            Some("--save") => save_path = Some(PathBuf::from(value()?)),
            Some("--audio") => audio_path = Some(PathBuf::from(value()?)),
            Some("--deferred") => deferred = Some(FrameRenderer::new()),
            Some("--deferred-pair") => {
                deferred = Some(FrameRenderer::new());
                second = Some(FrameRenderer::second());
            }
            Some("--time") => clock = value()?.to_str().ok_or("invalid time")?.parse()?,
            Some("--jit") => jit = true,
            // Translate deferred ROM code in a worker (run between slices
            // here), with a budget of 4 blocks a frame to defer some.
            Some("--jit-worker") => (jit, jit_worker) = (true, true),
            Some("--bench-input") => bench_input = true,
            Some("--bench-play") => (bench_input, bench_play) = (true, true),
            Some("--frame-log") => frame_log = true,
            Some("--render-times") => render_times = true,
            _ => positional.push(arg),
        }
    }
    let usage = "usage: headless ROM FRAMES OUTPUT [BIOS] [--keys SCRIPT] [--dump N,..] [--save FILE] [--audio FILE] [--time UNIX] [--render-times] [--bench-input] [--bench-play]";
    let (rom, frames, output, boot) = match positional.as_slice() {
        [rom, frames, output] => (rom, frames, output, Boot::Cartridge),
        [rom, frames, output, bios] => {
            let bytes = fs::read(bios)?.into_boxed_slice();
            let bios = bytes.try_into().map_err(|_| "BIOS must be exactly 16 KiB")?;
            (rom, frames, output, Boot::Bios(bios))
        }
        _ => return Err(usage.into()),
    };
    let frames = frames.to_str().ok_or("invalid frame count")?.parse::<usize>()?;
    let output = PathBuf::from(output);
    let mut machine = GameBoyAdvance::new(rom_words(&fs::read(rom)?), boot)
        .map_err(|error| format!("invalid cartridge: {error:?}"))?;
    if let Some(bytes) = save_path.as_ref().and_then(|path| fs::read(path).ok())
        && !machine.load_save(&bytes)
    {
        eprintln!("save file ignored: size {} does not match {:?}", bytes.len(), machine.save_type());
    }

    if deferred.is_some() {
        machine.set_render_mode(RenderMode::Deferred);
    }
    if jit {
        #[cfg(feature = "jit")]
        {
            machine.enable_jit(Box::new(supren_gba::jit::code::HeapCode::new(4 << 20, supren_gba::jit::emu::CODE_BASE)));
            // Translation time in the stats, counted in nanoseconds here.
            fn host_ns() -> u64 {
                static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
                START.get_or_init(Instant::now).elapsed().as_nanos() as u64
            }
            if env::var_os("JIT_NS").is_some() {
                machine.set_jit_clock(host_ns);
            }
            if env::var_os("JIT_DUMP").is_some() {
                machine.set_jit_dump(|key, base, words| {
                    let dir = env::var("JIT_DUMP").unwrap_or_default();
                    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
                    fs::write(format!("{dir}/{key:08x}-{base:08x}.bin"), bytes).ok();
                });
            }
        }
        #[cfg(not(feature = "jit"))]
        return Err("built without the jit feature".into());
    }
    #[cfg(feature = "jit")]
    let mut worker = if jit_worker {
        machine.set_jit_frame_budget(4);
        // SAFETY: `machine` stays in place until the end of `main`.
        unsafe { machine.jit_worker() }
    } else {
        None
    };
    #[cfg(not(feature = "jit"))]
    let _ = jit_worker;
    let mut pcm = Vec::new();
    let mut chunk = [0i16; AUDIO_FRAME_SAMPLES];
    let start = Instant::now();
    // The picture on screen: in deferred modes, as in the firmware, a frame
    // that cannot look different from the last one drawn is not drawn.
    let mut shown = vec![0u16; 240 * 160];
    for frame in 0..frames {
        let keys = script
            .iter()
            .filter(|press| (press.first..=press.last).contains(&frame))
            .fold(0, |keys, press| keys | press.keys);
        machine.set_keys(keys | if bench_input { bench_buttons(frame as u32, bench_play) } else { 0 });
        // About 59.73 frames per emulated second.
        machine.set_rtc_time(clock + (frame as i64 * 280_896 / 16_777_216));
        let mut slices = 0;
        while machine.run(2048) != RunResult::FrameReady {
            #[cfg(feature = "jit")]
            if let Some(worker) = &mut worker {
                while worker.run() {}
            }
            slices += 1;
            if slices > 140 {
                return Err(format!("frame {frame} did not complete within one refresh interval").into());
            }
        }
        if let (Some(first), Some(second)) = (&mut deferred, &mut second)
            && frame % 5 < 2
        {
            core::mem::swap(first, second);
        }
        if let Some(renderer) = &mut deferred
            && machine.picture_changed()
        {
            machine.hand_off_frame(renderer);
            let start = std::time::Instant::now();
            renderer.render();
            if render_times {
                println!("render {frame} {} us", start.elapsed().as_micros());
            }
            shown.copy_from_slice(renderer.frame());
        }
        if frame_log {
            let pixels = if deferred.is_some() { &shown[..] } else { machine.frame() };
            let hash = pixels.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &p| (h ^ u64::from(p)).wrapping_mul(0x100_0000_01b3));
            println!("frame {frame} cycles {} hash {hash:016x} {:x?}", machine.cycles(), machine.cpu_status().pc);
        }
        let samples = machine.copy_audio(&mut chunk);
        if audio_path.is_some() {
            pcm.extend_from_slice(&chunk[..samples]);
        }
        if dumps.contains(&frame) {
            let mut name: OsString = output.clone().into();
            name.push(format!(".{frame}"));
            write_frame(&name.into(), if deferred.is_some() { &shown } else { machine.frame() })?;
        }
    }
    #[cfg(feature = "render-profile")]
    eprintln!("render stages (objects, text backgrounds, affine backgrounds, composition, bitmaps): {:?}", supren_gba::video::STAGE_CYCLES);
    eprintln!("{frames} frames in {:?}, {} guest cycles", start.elapsed(), machine.cycles());
    eprintln!("{:#x?}", machine.cpu_status());
    #[cfg(feature = "jit")]
    if let Some(stats) = machine.jit_stats() {
        eprintln!("jit: {stats:?}, {} emulated RV32 instructions", machine.jit_emulated_steps());
    }

    if let Some(number) = machine.unhandled_bios_call() {
        eprintln!("unhandled BIOS SWI {number:#04x}");
    }
    if let Some(path) = save_path
        && !machine.save_data().is_empty()
    {
        fs::write(path, machine.save_data())?;
    }
    if let Some(path) = audio_path {
        fs::write(path, pcm.iter().flat_map(|sample| sample.to_le_bytes()).collect::<Vec<_>>())?;
    }
    write_frame(&output, if deferred.is_some() { &shown } else { machine.frame() })
}
