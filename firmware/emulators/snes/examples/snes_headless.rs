/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs a game on the PC: `snes_headless ROM FRAMES [--exact] [--idle] [--shot OUT.ppm]`. Presses Start and A in turn
//! unless it is `--idle`, and prints the time of a frame and a hash of all pictures and sound, to compare builds.

use std::time::Instant;

use kameno_snes::{Console, Log, Painter, Screens, Shown, input::button};

fn put_wide(to: &mut [u16], from: &[u16]) {
    if from.len() == 512 { to.copy_from_slice(from) } else { to.chunks_mut(2).zip(from).for_each(|(to, &from)| to.fill(from)) }
}

fn hash(h: u64, values: impl Iterator<Item = u16>) -> u64 {
    values.fold(h, |h, v| (h ^ u64::from(v)).wrapping_mul(0x100_0000_01b3))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(rom), Some(frames)) = (args.first(), args.get(1)) else {
        return Err("usage: snes_headless ROM FRAMES [--exact] [--idle] [--shot OUT.ppm]".into());
    };
    let frames: u32 = frames.parse()?;
    let mut console = Console::load(&std::fs::read(rom)?)?;
    let mut painter = Painter::new(console.video());
    let mut quick = Painter::new(console.video());
    quick.leave_rows_out();
    let mut log = Log::new();
    let side = console.sound_side();
    let exact = args.iter().any(|arg| arg == "--exact");
    console.set_exact(exact);
    painter.set_exact(exact);
    let idle = args.iter().any(|arg| arg == "--idle");
    const SEED: u64 = 0xcbf2_9ce4_8422_2325;
    let (mut h, mut pictures, mut sounds, mut run, mut draw, mut noise) = (SEED, SEED, SEED, 0.0, 0.0, 0.0);
    let (mut wrong, mut whole, mut unseen) = (0, 0, 0);
    // What an app does that shows the pictures: it has four buffers.
    let mut shown = Painter::new(console.video());
    shown.leave_rows_out();
    let mut screens = Screens::<4>::new();
    let mut buffers = vec![vec![0u16; 512 * 224]; 4];
    let (mut latest, mut same, mut put, mut wrong_shown) = (0, 0u32, 0u32, 0u32);
    for frame in 0..frames {
        let pad = match frame % 60 {
            _ if idle => 0,
            0..6 => button::START,
            30..36 => button::A,
            _ => 0,
        };
        let start = Instant::now();
        console.run_frame([pad, 0], &mut log);
        run += start.elapsed().as_secs_f64();
        let start = Instant::now();
        painter.follow(&log, true, |_| ());
        draw += start.elapsed().as_secs_f64();
        // What is taken while it draws, four rows at a time.
        let mut taken: Vec<u16> = Vec::with_capacity(224 * 256);
        let mut take = |painter: &mut Painter| {
            let mut from = taken.len() / 256;
            while let Some(rows) = painter.finished_rows(from..from + 4).filter(|_| from < 224) {
                rows.chunks(rows.len() / 4).for_each(|row| taken.extend(kameno_pie::flat_slice(&row[..32])));
                from += 4;
            }
        };
        quick.follow(&log, true, &mut take);
        take(&mut quick);
        let picture = painter.picture();
        if quick.is_whole() {
            whole += 1;
            let rows = |picture: kameno_snes::Picture<'_>| {
                let rows = picture.pixels.chunks(picture.stride).map(|row| row[..picture.width].to_vec());
                (picture.width, picture.height, rows.collect::<Vec<_>>())
            };
            wrong += usize::from(rows(picture) != rows(quick.picture()));
        } else if (picture.width, picture.height) != (256, 224) {
            unseen += 1;
        }
        if picture.width == 256 && picture.height == 224 {
            wrong += 224 - taken.len() / 256;
            let rows = picture.pixels.chunks(picture.stride).zip(taken.chunks(256));
            wrong += rows.filter(|(row, taken)| row[..256] != **taken).count();
        }
        // Now and then a picture is left out.
        let left_out = frame % 7 == 3 || frame % 50 < 2;
        let screen = (latest + 1 + frame as usize % 3) % 4;
        let mut showing = screens.begin(screen);
        let mut row = 0;
        let mut show = |painter: &mut Painter| {
            let buffer = &mut buffers[screen];
            screens.work(&mut showing, painter, |rows| {
                if let Some(rows) = rows {
                    for (to, from) in buffer[row * 512..].chunks_mut(512).zip(rows.chunks(rows.len() / 4)) {
                        put_wide(to, kameno_pie::flat_slice(&from[..32]));
                    }
                    put += 4;
                }
                row += 4;
            });
        };
        if left_out {
            shown.follow(&log, false, |_| ());
        } else {
            shown.follow(&log, true, &mut show);
            show(&mut shown);
            let mut is_shown = true;
            match screens.end(showing, &shown) {
                Shown::Same => same += 1,
                Shown::New => latest = screen,
                Shown::Not => {
                    let picture = shown.picture();
                    let is_put = screens.whole(screen, &shown, |rows| {
                        for row in rows.into_iter().flatten() {
                            put_wide(&mut buffers[screen][row * 512..][..512], &picture.pixels[row * picture.stride..][..picture.width]);
                            put += 1;
                        }
                    });
                    match is_put {
                        Shown::Same => same += 1,
                        Shown::New => latest = screen,
                        // The first one of another width. An app shows the last one again.
                        Shown::Not if !shown.is_whole() => is_shown = false,
                        Shown::Not => {
                            screens.show_other(screen);
                            latest = screen;
                            for (row, from) in buffers[screen].chunks_mut(512).zip(picture.pixels.chunks(picture.stride)) {
                                put_wide(row, &from[..picture.width]);
                            }
                        }
                    }
                }
            }
            let rows = picture.pixels.chunks(picture.stride).zip(buffers[latest].chunks(512));
            wrong_shown += rows.filter(|_| is_shown).filter(|(row, shown)| { let mut whole = [0; 512]; put_wide(&mut whole, &row[..picture.width]); whole != **shown }).count() as u32;
        }
        let start = Instant::now();
        side.finish();
        noise += start.elapsed().as_secs_f64();
        let picture = painter.picture().pixels.iter().copied();
        h = hash(h, picture.clone());
        pictures = hash(pictures, picture);
        side.take(|samples| {
            let sound = samples.iter().map(|&sample| sample as u16);
            h = hash(h, sound.clone());
            sounds = hash(sounds, sound);
        });
    }
    let title = console.cartridge().title();
    let ms = 1000.0 / f64::from(frames);
    println!("{title}: {frames} frames, console {:.3} ms, painter {:.3} ms, sound {:.3} ms, hash {h:016x} (pictures {pictures:016x}, sound {sounds:016x}), {wrong} rows were wrong when taken, {whole} pictures whole, {unseen} not to be had", run * ms, draw * ms, noise * ms);
    println!("shown: {same} the same as before, {put} of {} rows put into buffers, {wrong_shown} wrong", frames * 224);
    if let Some(at) = args.iter().position(|arg| arg == "--shot") {
        let picture = painter.picture();
        let mut out = format!("P6 {} {} 255\n", picture.width, picture.height).into_bytes();
        for row in picture.pixels.chunks(picture.stride).take(picture.height) {
            for colour in &row[..picture.width] {
                out.extend([0, 5, 10].map(|shift| ((colour >> shift & 31) << 3) as u8));
            }
        }
        std::fs::write(args.get(at + 1).ok_or("--shot needs a file")?, out)?;
    }
    Ok(())
}
