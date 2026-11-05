/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Converts the UI's BDF fonts (`assets/fonts/`) into `multi_mono_font`'s
//! raw glyph-sheet format: 96 ASCII glyphs (space through DEL), 16 per
//! row, 1 bit per pixel, MSB first. Metrics come from the BDF itself, so
//! nothing about a font is written down by hand.

use std::fmt::Write as _;
use std::{env, fs, path::Path};

/// (BDF file under assets/fonts/, Rust const name)
const FONTS: &[(&str, &str)] = &[
    ("terminus/ter-u12n.bdf", "TER_6X12"),
    ("terminus/ter-u16n.bdf", "TER_8X16"),
    ("terminus/ter-u16b.bdf", "TER_8X16_BOLD"),
    ("terminus/ter-u20b.bdf", "TER_10X20_BOLD"),
];

const FIRST: u32 = 0x20;
const COUNT: usize = 96;
const PER_ROW: usize = 16;

struct Glyph {
    bbx: (i32, i32, i32, i32),
    rows: Vec<u32>,
    row_bits: u32,
}

fn main() {
    let fonts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/fonts");
    let out = env::var("OUT_DIR").unwrap();
    let mut rs = String::new();

    for (file, name) in FONTS {
        let path = fonts_dir.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

        let mut ascent = 0;
        let mut descent = 0;
        let mut cell_w = 0;
        let mut glyphs: Vec<Option<Glyph>> = (0..COUNT).map(|_| None).collect();
        let mut lines = text.lines();
        let mut code = None;
        let mut bbx = (0, 0, 0, 0);
        while let Some(line) = lines.next() {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("FONT_ASCENT") => ascent = parts.next().unwrap().parse().unwrap(),
                Some("FONT_DESCENT") => descent = parts.next().unwrap().parse().unwrap(),
                Some("ENCODING") => code = Some(parts.next().unwrap().parse::<u32>().unwrap()),
                Some("DWIDTH") => cell_w = cell_w.max(parts.next().unwrap().parse().unwrap()),
                Some("BBX") => {
                    let v: Vec<i32> = parts.map(|p| p.parse().unwrap()).collect();
                    bbx = (v[0], v[1], v[2], v[3]);
                }
                Some("BITMAP") => {
                    let mut rows = Vec::new();
                    let mut row_bits = 8;
                    for _ in 0..bbx.1 {
                        let hex = lines.next().unwrap().trim();
                        row_bits = hex.len() as u32 * 4;
                        rows.push(u32::from_str_radix(hex, 16).unwrap());
                    }
                    if let Some(c) = code.take()
                        && (FIRST..FIRST + COUNT as u32).contains(&c)
                    {
                        glyphs[(c - FIRST) as usize] = Some(Glyph {
                            bbx,
                            rows,
                            row_bits,
                        });
                    }
                }
                _ => {}
            }
        }

        let cell_h: i32 = ascent + descent;
        let img_w = cell_w as usize * PER_ROW;
        let stride = img_w.div_ceil(8);
        let mut raw = vec![0u8; stride * cell_h as usize * COUNT.div_ceil(PER_ROW)];
        for (i, glyph) in glyphs.iter().enumerate() {
            let Some(g) = glyph else { continue };
            let (w, h, xoff, yoff) = g.bbx;
            let cx = (i % PER_ROW) as i32 * cell_w;
            let cy = (i / PER_ROW) as i32 * cell_h;
            let top = ascent - h - yoff;
            for (r, bits) in g.rows.iter().enumerate() {
                for c in 0..w {
                    if bits >> (g.row_bits - 1 - c as u32) & 1 == 0 {
                        continue;
                    }
                    let (x, y) = (xoff + c, top + r as i32);
                    assert!(
                        (0..cell_w).contains(&x) && (0..cell_h).contains(&y),
                        "{file}: glyph {i} leaves its cell"
                    );
                    let px = (cx + x) as usize;
                    raw[(cy + y) as usize * stride + px / 8] |= 0x80 >> (px % 8);
                }
            }
        }

        let raw_name = format!("{name}.raw");
        fs::write(Path::new(&out).join(&raw_name), &raw).unwrap();
        writeln!(
            rs,
            "pub const {name}: MultiMonoFont<'static> = MultiMonoFont {{\n\
             \x20   glyph_data: GlyphData::ImgRaw(ImageRaw::new(include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{raw_name}\")), {img_w})),\n\
             \x20   glyph_mapping: &multi_mono_font::mapping::ASCII,\n\
             \x20   character_size: CharSize::new({cell_w}, {cell_h}),\n\
             \x20   character_spacing: 0,\n\
             \x20   baseline: {},\n\
             }};",
            ascent - 1
        )
        .unwrap();
    }
    fs::write(Path::new(&out).join("fonts.rs"), rs).unwrap();
}
