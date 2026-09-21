/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Extract PICO-8 audio banks from PNG cartridges.

use png::{BitDepth, ColorType, Decoder};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use supren_build::DynError;

const MUSIC_START: usize = 0x3100;
const MUSIC_LEN: usize = 0x100;
const SFX_START: usize = 0x3200;
const SFX_LEN: usize = 0x1100;

pub fn extract(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/todo/cyromancer-master/cryomancer.p8.png",
        "supren/crates/games/src/cryomancer/data",
        "Cryomancer",
    )
}

pub fn extract_fissure_blade(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/Fissure Blade - Full Source Code/fissure_blade.p8.png",
        "supren/crates/games/src/fissure_blade/data",
        "Fissure Blade",
    )
}

pub fn extract_hot_wax(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/hot-wax-master/hot_wax.p8.png",
        "supren/crates/games/src/hot_wax/data",
        "Hot Wax",
    )
}

pub fn extract_just_one_boss(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/just-one-boss-master/just_one_boss.p8.png",
        "supren/crates/games/src/just_one_boss/data",
        "Just One Boss",
    )
}

pub fn extract_cursed_flail(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/todo/cursed-flail-master/cursed_flail.p8.png",
        "supren/crates/games/src/cursed_flail/data",
        "Cursed Flail",
    )
}

pub fn extract_picozelda(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/picozelda-master/picozelda.p8.png",
        "supren/crates/games/src/picozelda/data",
        "PicoZelda",
    )
}

pub fn extract_blood_moon(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/blood-moon-master/bloodmoon.p8.png",
        "supren/crates/games/src/blood_moon/data",
        "Blood Moon",
    )
}

fn extract_cart_audio(
    root: &Path,
    source_path: &str,
    destination_path: &str,
    name: &str,
) -> Result<(), DynError> {
    let source = root.join(source_path);
    let destination = root.join(destination_path);
    let cart = decode_cart(&source)?;
    let audio_end = SFX_START + SFX_LEN;
    if cart.len() < audio_end {
        return Err(format!(
            "{} decoded to {} bytes; need {audio_end}",
            source.display(),
            cart.len()
        )
        .into());
    }

    std::fs::write(destination.join("music.bin"), &cart[MUSIC_START..SFX_START])?;
    std::fs::write(destination.join("sfx.bin"), &cart[SFX_START..audio_end])?;
    println!("{name} audio extracted: music={MUSIC_LEN} bytes sfx={SFX_LEN} bytes");
    Ok(())
}

fn decode_cart(path: &Path) -> Result<Vec<u8>, DynError> {
    let mut decoder = Decoder::new(BufReader::new(File::open(path)?));
    decoder.set_transformations(png::Transformations::IDENTITY);
    let mut reader = decoder.read_info()?;
    let info = reader.info();
    if info.color_type != ColorType::Rgba || info.bit_depth != BitDepth::Eight {
        return Err(format!("{} must be an 8-bit RGBA PNG", path.display()).into());
    }
    let pixels_len = reader
        .output_buffer_size()
        .ok_or("PNG decoder did not report an output buffer size")?;
    let mut pixels = vec![0; pixels_len];
    let frame = reader.next_frame(&mut pixels)?;
    if frame.color_type != ColorType::Rgba || frame.bit_depth != BitDepth::Eight {
        return Err(format!("{} decoded to an unexpected pixel format", path.display()).into());
    }
    Ok(pixels[..frame.buffer_size()]
        .chunks_exact(4)
        .map(|rgba| {
            (rgba[2] & 3) | ((rgba[1] & 3) << 2) | ((rgba[0] & 3) << 4) | ((rgba[3] & 3) << 6)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cart_contains_complete_audio_banks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let source = root.join("FOSS-games-source/todo/cyromancer-master/cryomancer.p8.png");
        let cart = decode_cart(&source).unwrap();
        assert!(cart.len() >= SFX_START + SFX_LEN);
        assert_eq!(
            &cart[SFX_START..SFX_START + 8],
            &[0x6a, 0x0a, 0x6e, 0x0a, 0x71, 0x0a, 0x74, 0x0a]
        );
        assert!(cart[MUSIC_START..SFX_START].iter().any(|&byte| byte != 0));
    }
}
