/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern crate std;

use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use super::*;

/// zune-jpeg's RGB for `data`, and its size.
fn reference(data: &[u8]) -> (Vec<u8>, usize, usize) {
    let mut d = zune_jpeg::JpegDecoder::new(zune_jpeg::zune_core::bytestream::ZCursor::new(data));
    let rgb = d.decode().unwrap();
    let info = d.info().unwrap();
    (rgb, usize::from(info.width), usize::from(info.height))
}

fn ours(data: &[u8], scale: u32) -> (Vec<u16>, usize, usize) {
    let info = info(data).unwrap();
    let (w, h) = info.scaled(scale);
    let mut out = vec![0u16; (w * h) as usize];
    let mut decoder = Box::new(Decoder::new());
    assert_eq!(decoder.decode(data, scale, &mut out, w as usize), Ok(info));
    (out, w as usize, h as usize)
}

fn channels(p: u16) -> [i32; 3] {
    [i32::from(p >> 11) << 3, i32::from(p >> 5 & 63) << 2, i32::from(p & 31) << 3]
}

/// Mean and worst channel difference between our output at 1/`scale` and
/// zune's full picture averaged over `scale x scale` squares.
fn compare(data: &[u8], scale: u32) -> (f64, i32) {
    let (rgb, w, h) = reference(data);
    let (out, ow, oh) = ours(data, scale);
    let s = scale as usize;
    let (mut total, mut worst, mut count) = (0i64, 0, 0i64);
    // Whole squares only.
    for y in 0..h / s {
        for x in 0..w / s {
            let mut sum = [0i32; 3];
            for dy in 0..s {
                for dx in 0..s {
                    let i = ((y * s + dy) * w + x * s + dx) * 3;
                    for c in 0..3 {
                        sum[c] += i32::from(rgb[i + c]);
                    }
                }
            }
            let got = channels(out[y * ow + x]);
            for c in 0..3 {
                let want = sum[c] / (s * s) as i32;
                // RGB565 drops 3 (or 2) bits.
                let d = ((want & !7) - (got[c] & !7)).abs();
                total += i64::from(d);
                worst = worst.max(d);
                count += 1;
            }
        }
    }
    assert!(ow >= w / s && oh >= h / s);
    (total as f64 / count as f64, worst)
}

fn encode(w: u32, h: u32, quality: u8, pixel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut img = image::RgbImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels_mut() {
        *p = image::Rgb(pixel(x, y));
    }
    let mut data = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, quality).encode_image(&img).unwrap();
    data
}

const TESTCARD: &[u8] = include_bytes!("../../kameno-app/src/testcard.jpg");
const TESTCARD2: &[u8] = include_bytes!("../../kameno-app/src/testcard2.jpg");

#[test]
fn full_size_matches_the_reference() {
    for data in [TESTCARD, TESTCARD2] {
        let (mean, _) = compare(data, 1);
        assert!(mean < 3.0, "mean difference {mean}");
    }
}

#[test]
fn smaller_sizes_match_an_averaged_reference() {
    for data in [TESTCARD, TESTCARD2] {
        for scale in [2, 4, 8] {
            let (mean, worst) = compare(data, scale);
            std::println!("scale {scale}: mean {mean:.2}, worst {worst}");
            // Hard test-card edges differ most; on average it is close.
            assert!(mean < 5.0, "scale {scale}: mean difference {mean}");
        }
    }
}

#[test]
fn odd_sizes_and_gray() {
    // Not a whole number of MCUs, and smooth colour.
    let data = encode(203, 117, 90, |x, y| [(x * 255 / 203) as u8, (y * 255 / 117) as u8, 128]);
    let (_, w, h) = ours(&data, 4);
    assert_eq!((w, h), (51, 30));
    for scale in [1, 2, 4, 8] {
        let (mean, _) = compare(&data, scale);
        assert!(mean < 3.0, "scale {scale}: {mean}");
    }
    let gray = {
        let mut img = image::GrayImage::new(64, 40);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Luma([((x + y) * 2) as u8]);
        }
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 90).encode_image(&img).unwrap();
        data
    };
    let (out, _, _) = ours(&gray, 2);
    let [r, g, b] = channels(out[5 * 32 + 10]);
    assert!(r == b && (g - r).abs() <= 4, "gray stays gray");
}

#[test]
fn refuses_what_it_cannot_do() {
    let mut decoder = Box::new(Decoder::new());
    let mut out = [0u16; 16];
    assert_eq!(decoder.decode(b"not a jpeg", 2, &mut out, 4), Err(Error::Corrupt("not a JPEG")));
    assert_eq!(decoder.decode(TESTCARD, 3, &mut out, 4), Err(Error::Unsupported("scale")));
    assert_eq!(decoder.decode(TESTCARD, 8, &mut out, 4), Err(Error::Output));
    // Cut short: decodes what is there, without panicking.
    let half = &TESTCARD[..TESTCARD.len() / 2];
    let (w, h) = info(half).unwrap().scaled(8);
    let mut out = vec![0u16; (w * h) as usize];
    let _ = decoder.decode(half, 8, &mut out, w as usize);
}

#[test]
#[ignore = "timing"]
fn time_a_big_photo() {
    // Photo-like detail: noise over gradients, 20 MP, 4:2:0.
    let data = encode(5152, 3864, 90, |x, y| {
        let n = ((x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) >> 27) as u8;
        [(x / 21) as u8 ^ n, (y / 16) as u8 ^ n, ((x + y) / 36) as u8]
    });
    std::println!("{} bytes", data.len());
    for scale in [2, 4] {
        let t = std::time::Instant::now();
        let _ = ours(&data, scale);
        std::println!("scale {scale}: {:?}", t.elapsed());
    }
}
