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
const SFX_RECORD_BYTES: usize = 68;

/// Extracts every game's audio, stopping at the first failure.
pub fn extract_all(root: &Path) -> Result<(), DynError> {
    for extract in [
        extract_cryomancer,
        extract_fissure_blade,
        extract_hot_wax,
        extract_just_one_boss,
        extract_cursed_flail,
        extract_picozelda,
        extract_blood_moon,
        extract_pico2048,
        extract_pico_checkmate,
        extract_celeste2,
        extract_celeste,
        extract_arduventure,
    ] {
        extract(root)?;
    }
    Ok(())
}

fn extract_cryomancer(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/todo/cyromancer-master/cryomancer.p8.png",
        "supren/crates/games/src/cryomancer/data",
        "Cryomancer",
    )
}

fn extract_fissure_blade(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/Fissure Blade - Full Source Code/fissure_blade.p8.png",
        "supren/crates/games/src/fissure_blade/data",
        "Fissure Blade",
    )
}

fn extract_hot_wax(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/hot-wax-master/hot_wax.p8.png",
        "supren/crates/games/src/hot_wax/data",
        "Hot Wax",
    )
}

fn extract_just_one_boss(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/just-one-boss-master/just_one_boss.p8.png",
        "supren/crates/games/src/just_one_boss/data",
        "Just One Boss",
    )
}

fn extract_cursed_flail(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/todo/cursed-flail-master/cursed_flail.p8.png",
        "supren/crates/games/src/cursed_flail/data",
        "Cursed Flail",
    )
}

fn extract_picozelda(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/picozelda-master/picozelda.p8.png",
        "supren/crates/games/src/picozelda/data",
        "PicoZelda",
    )
}

fn extract_blood_moon(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/blood-moon-master/bloodmoon.p8.png",
        "supren/crates/games/src/blood_moon/data",
        "Blood Moon",
    )
}

fn extract_pico2048(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/in-progress/2048-master/2048.p8.png",
        "supren/crates/games/src/pico2048/data",
        "2048",
    )
}

fn extract_pico_checkmate(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/todo/pico-checkmate-master/pico_checkmate.p8.png",
        "supren/crates/games/src/pico_checkmate/data",
        "Pico Checkmate",
    )
}

fn extract_celeste2(root: &Path) -> Result<(), DynError> {
    const CARTS: [&str; 9] = ["core", "1", "2", "3", "4", "5", "6", "7", "8"];
    let base = root.join("FOSS-games-source/mostly-done/Celeste2-main/Celeste2-main");
    let destination = root.join("supren/crates/games/src/celeste2/data");
    for (bank, cart) in CARTS.iter().enumerate() {
        let source = base.join(format!("{cart}.p8"));
        let (music, sfx) = decode_text_cart_audio(&source)?;
        std::fs::write(destination.join(format!("music{bank}.bin")), music)?;
        std::fs::write(destination.join(format!("sfx{bank}.bin")), sfx)?;
    }
    println!("Celeste 2 audio extracted: 9 music and SFX banks");
    Ok(())
}

fn extract_celeste(root: &Path) -> Result<(), DynError> {
    extract_cart_audio(
        root,
        "FOSS-games-source/mostly-done/ccleste-master/celeste.p8.png",
        "supren/crates/games/src/celeste/data",
        "Celeste",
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
        .as_chunks::<4>()
        .0
        .iter()
        .map(|rgba| {
            (rgba[2] & 3) | ((rgba[1] & 3) << 2) | ((rgba[0] & 3) << 4) | ((rgba[3] & 3) << 6)
        })
        .collect())
}

fn decode_text_cart_audio(path: &Path) -> Result<(Vec<u8>, Vec<u8>), DynError> {
    let text = std::fs::read_to_string(path)?;
    let mut section = "";
    let mut sfx = Vec::with_capacity(SFX_LEN);
    let mut music = Vec::with_capacity(MUSIC_LEN);
    for line in text.lines() {
        if line.starts_with("__") {
            section = line;
            continue;
        }
        match section {
            "__sfx__" if !line.is_empty() => {
                if line.len() != 168 {
                    return Err(format!("{} has malformed SFX row", path.display()).into());
                }
                let header = hex_bytes(&line[..8])?;
                let mut row = [0u8; SFX_RECORD_BYTES];
                for note in 0..32 {
                    let fields = &line[8 + note * 5..13 + note * 5];
                    let pitch = u16::from_str_radix(&fields[..2], 16)?;
                    let wave = u16::from_str_radix(&fields[2..3], 16)?;
                    let volume = u16::from_str_radix(&fields[3..4], 16)?;
                    let effect = u16::from_str_radix(&fields[4..5], 16)?;
                    let packed = pitch | (wave << 6) | (volume << 9) | (effect << 12);
                    row[note * 2..note * 2 + 2].copy_from_slice(&packed.to_le_bytes());
                }
                row[64..68].copy_from_slice(&header);
                sfx.extend_from_slice(&row);
            }
            "__music__" if !line.is_empty() => {
                let fields: Vec<_> = line.split_whitespace().collect();
                if fields.len() != 2 || fields[0].len() != 2 || fields[1].len() != 8 {
                    return Err(format!("{} has malformed music row", path.display()).into());
                }
                let flags = u8::from_str_radix(fields[0], 16)?;
                let mut channels = hex_bytes(fields[1])?;
                if flags & 1 != 0 {
                    channels[0] |= 0x80;
                }
                if flags & 2 != 0 {
                    channels[2] |= 0x80;
                }
                music.extend_from_slice(&channels);
            }
            _ => {}
        }
    }
    sfx.resize(SFX_LEN, 0);
    music.resize(MUSIC_LEN, 0);
    Ok((music, sfx))
}

fn hex_bytes(text: &str) -> Result<Vec<u8>, DynError> {
    if !text.len().is_multiple_of(2) {
        return Err("hex input has odd length".into());
    }
    (0..text.len())
        .step_by(2)
        .map(|index| Ok(u8::from_str_radix(&text[index..index + 2], 16)?))
        .collect()
}

/// Extract the original C score expressions without a C compiler or Python.
fn extract_arduventure(root: &Path) -> Result<(), DynError> {
    let source = std::fs::read_to_string(
        root.join("FOSS-games-source/in-progress/ID-46-Arduventure-master/ARDU_AB/songs.h"),
    )?;
    let source = source
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut output = String::from(
        "/* This Source Code Form is subject to the terms of the Mozilla Public\n * License, v. 2.0. If a copy of the MPL was not distributed with this\n * file, You can obtain one at https://mozilla.org/MPL/2.0/. */\n\n// Generated by cargo xtask extract-game-audio from ARDU_AB/songs.h.\npub static SONGS: [&[u8]; 10] = [\n    &[],\n",
    );
    for name in [
        "fieldSong",
        "swampSong",
        "darkForest",
        "canyonSong",
        "badNews",
        "nameSong",
        "titleSong",
        "battleSong",
        "youDied",
    ] {
        let marker = format!("Song {name}[]");
        let body = source
            .split_once(&marker)
            .ok_or("missing song")?
            .1
            .split_once('{')
            .ok_or("missing song body")?
            .1
            .split_once('}')
            .ok_or("unterminated song")?
            .0;
        let mut bytes = Vec::new();
        for token in body.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let token = token.replace("(uint8_t)", "");
            let mut value = 0i32;
            for term in token.split('+').map(str::trim) {
                value += if let Some(hex) = term.strip_prefix("0x") {
                    i32::from_str_radix(hex, 16)?
                } else {
                    term.parse::<i32>()?
                };
            }
            if !(-128..=255).contains(&value) {
                return Err("score expression out of range".into());
            }
            bytes.push(value as u8);
        }
        let tracks = usize::from(*bytes.first().ok_or("empty score")?);
        let base = 1 + tracks * 2 + 4;
        if base >= bytes.len() {
            return Err("invalid score header".into());
        }
        output.push_str(&format!("    // {name}: {} bytes\n    &[", bytes.len()));
        for byte in &bytes {
            output.push_str(&format!("{byte},"));
        }
        output.push_str("],\n");
    }
    output.push_str("];\n");
    std::fs::write(
        root.join("supren/crates/games/src/arduventure/audio_data.rs"),
        output,
    )?;
    println!("Extracted nine Arduventure ATMlib scores");
    Ok(())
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

    #[test]
    fn text_cart_audio_converts_pico8_sfx_layout() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let source = root.join("FOSS-games-source/mostly-done/Celeste2-main/Celeste2-main/core.p8");
        let (music, sfx) = decode_text_cart_audio(&source).unwrap();
        assert_eq!(music.len(), MUSIC_LEN);
        assert_eq!(sfx.len(), SFX_LEN);
        assert_eq!(&sfx[..2], &[0x64, 0x47]);
        assert_eq!(&sfx[64..68], &[1, 3, 3, 6]);
        assert_eq!(&music[..4], &[9, 0x1d, 0x43, 0x44]);
    }
}
