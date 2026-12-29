// SPDX-License-Identifier: GPL-3.0-or-later

//! Run a disc image on a PC and write a picture of it as PPM:
//! `run <image.bin> <frames> <out.ppm>`. Start is tapped once a second.

use std::io::{Read, Seek, SeekFrom};

use kameno_ps1::{Machine, Step, pad};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(image), Some(frames), Some(out)) = (args.next(), args.next(), args.next()) else {
        eprintln!("run <image.bin> <frames> <out.ppm>");
        std::process::exit(2);
    };
    let mut image = std::fs::File::open(image).expect("cannot open the image");
    let length = image.metadata().expect("image size").len();
    let frames: u32 = frames.parse().expect("frames");
    kameno_ps1::set_reader(Box::new(move |offset, into| {
        image.seek(SeekFrom::Start(offset)).is_ok() && image.read_exact(into).is_ok()
    }));
    let mut machine = Machine::new(length, &[], &[]).expect("new");
    assert!(matches!(machine.step(0), Step::Started), "did not start");
    let mut pixels = vec![0u16; 1024 * 512];
    let mut sound = Vec::new();
    let mut samples = 0;
    let mut loud = 0;
    let start = std::time::Instant::now();
    for frame in 0..frames {
        let _ = machine.step(if frame % 60 < 5 { pad::START } else { 0 });
        machine.take_sound(&mut sound);
        samples += sound.len();
        loud += sound.iter().filter(|&&s| s != 0).count();
        sound.clear();
        if frame % 60 == 0 || frame + 1 == frames {
            let (w, h) = kameno_ps1::picture_size();
            kameno_ps1::draw(&mut pixels, 1024);
            let lit = pixels
                .chunks(1024)
                .take(h.into())
                .flat_map(|r| &r[..w.into()])
                .filter(|&&p| p != 0)
                .count();
            println!(
                "frame {frame}: {w}x{h}, {lit} pixels lit, pc {:#010x}",
                machine.pc()
            );
        }
    }
    println!(
        "{frames} frames in {:?}, {samples} samples, {loud} not silent",
        start.elapsed()
    );
    let (w, h) = kameno_ps1::picture_size();
    let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
    for row in pixels.chunks(1024).take(h.into()) {
        for &p in &row[..w.into()] {
            ppm.extend([
                (p >> 11) as u8 * 8,
                (p >> 5 & 63) as u8 * 4,
                (p & 31) as u8 * 8,
            ]);
        }
    }
    std::fs::write(out, ppm).expect("cannot write the picture");
}
