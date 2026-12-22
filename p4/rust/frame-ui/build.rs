/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Rasterizes the UI fonts (printable ASCII) into 8-bit coverage bitmaps
//! with their metrics, as Rust statics in `$OUT_DIR/fonts.rs`.

use std::fmt::Write;

/// The clock and temperature need only these characters.
const DIGITS: &str = "0123456789:-";

/// (name, file, pixel size)
const FACES: &[(&str, &str, f32)] = &[
    ("SMALL", "NotoSans-Regular.ttf", 20.0),
    ("BODY", "NotoSans-Regular.ttf", 26.0),
    ("LABEL", "NotoSans-Bold.ttf", 26.0),
    ("TITLE", "NotoSans-Bold.ttf", 38.0),
    ("HUGE", "NotoSans-Bold.ttf", 60.0),
    ("CLOCK", "Poppins-Medium.ttf", 76.0),
    ("DATE", "Poppins-Medium.ttf", 27.0),
];

fn main() {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let mut src = String::new();
    for (name, file, size) in FACES {
        println!("cargo:rerun-if-changed=fonts/{file}");
        let bytes = std::fs::read(format!("fonts/{file}")).unwrap();
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).unwrap();
        let line = font.horizontal_line_metrics(*size).unwrap();
        let mut bitmap = Vec::new();
        let mut glyphs = String::new();
        for c in 32u8..127 {
            let (m, coverage) = font.rasterize(c as char, *size);
            if *name == "CLOCK" && !DIGITS.contains(c as char) {
                glyphs.push_str("Glyph { offset: 0, w: 0, h: 0, x: 0, y: 0, advance: 0 },");
                continue;
            }
            write!(
                glyphs,
                "Glyph {{ offset: {}, w: {}, h: {}, x: {}, y: {}, advance: {} }},",
                bitmap.len(),
                m.width,
                m.height,
                m.xmin,
                // Top of the bitmap relative to the baseline, downwards.
                -(m.ymin + m.height as i32),
                m.advance_width.round() as i32
            )
            .unwrap();
            bitmap.extend_from_slice(&coverage);
        }
        let blob = out.join(format!("{name}.bin"));
        std::fs::write(&blob, &bitmap).unwrap();
        writeln!(
            src,
            "pub static {name}: Font = Font {{ ascent: {}, descent: {}, glyphs: &[{glyphs}], bitmap: include_bytes!(\"{}\") }};",
            line.ascent.round() as i32,
            (-line.descent).round() as i32,
            blob.display()
        )
        .unwrap();
    }
    std::fs::write(out.join("fonts.rs"), src).unwrap();
}
