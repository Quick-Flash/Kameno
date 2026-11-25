/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Photos are made for the frame's screen before they are sent: the
//! camera's EXIF orientation applied, then cropped and scaled to exactly
//! 1024x600 and encoded as a baseline JPEG (the frame's hardware decoder
//! takes baseline only, and a screen-sized file loads and slides fastest).
//!
//! A [`Crop`] says how: *fill* covers the screen (zoom and position choose
//! what is cut), *fit* shows the whole photo over a blurred, darkened copy
//! of itself instead of black bars. [`Crop::auto`] picks fill when little
//! would be cut.

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage};

/// The frame's screen.
pub const SCREEN_W: u32 = 1024;
pub const SCREEN_H: u32 = 600;
const QUALITY: u8 = 90;

/// How a photo is placed on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    /// Show the whole photo (blurred surround) instead of covering the screen.
    pub fit: bool,
    /// Fill only: 1.0 covers the screen exactly; larger zooms in.
    pub zoom: f32,
    /// Fill only: the point of the photo at the screen's centre, as a
    /// fraction of its width and height (after rotation).
    pub center: (f32, f32),
    /// Extra quarter turns clockwise, after EXIF orientation.
    pub turns: u8,
}

impl Default for Crop {
    fn default() -> Self {
        Crop { fit: false, zoom: 1.0, center: (0.5, 0.5), turns: 0 }
    }
}

impl Crop {
    /// Fill when covering the screen keeps at least 70 % of the photo (4:3
    /// and 3:2 landscape do),
    /// otherwise fit (a portrait photo, a panorama).
    pub fn auto(width: u32, height: u32) -> Self {
        Crop { fit: kept_fraction(width, height) < 0.7, ..Crop::default() }
    }

    /// The part of a `w`x`h` photo shown, as (x, y, width, height) in its
    /// pixels, for fill.
    pub fn window(&self, w: u32, h: u32) -> (u32, u32, u32, u32) {
        let (w, h) = (w as f32, h as f32);
        let cover = (SCREEN_W as f32 / w).max(SCREEN_H as f32 / h);
        let scale = cover * self.zoom.max(1.0);
        let (ww, wh) = ((SCREEN_W as f32 / scale).min(w), (SCREEN_H as f32 / scale).min(h));
        let x = (self.center.0 * w - ww / 2.0).clamp(0.0, w - ww);
        let y = (self.center.1 * h - wh / 2.0).clamp(0.0, h - wh);
        (x.round() as u32, y.round() as u32, (ww.round() as u32).max(1), (wh.round() as u32).max(1))
    }
}

/// The share of a `w`x`h` photo still shown when it covers the screen.
pub fn kept_fraction(w: u32, h: u32) -> f32 {
    let photo = w as f32 / h.max(1) as f32;
    let screen = SCREEN_W as f32 / SCREEN_H as f32;
    (photo / screen).min(screen / photo)
}

/// Decode `bytes` and turn it upright (EXIF orientation).
pub fn open(name: &str, bytes: &[u8]) -> Result<DynamicImage, String> {
    let reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|e| format!("cannot open {name}: {e}"))?;
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| format!("cannot open {name}: {e}"))?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// The screen picture for `image` placed by `crop`.
pub fn render(image: &DynamicImage, crop: &Crop) -> RgbImage {
    let image = match crop.turns % 4 {
        1 => image.rotate90(),
        2 => image.rotate180(),
        3 => image.rotate270(),
        _ => image.clone(),
    };
    let (w, h) = (image.width(), image.height());
    if !crop.fit {
        let (x, y, cw, ch) = crop.window(w, h);
        return image.crop_imm(x, y, cw, ch).resize_exact(SCREEN_W, SCREEN_H, FilterType::Triangle).to_rgb8();
    }
    // Fit: the whole photo, centred, over a blurred and darkened cover of it.
    let mut out = image
        .resize_to_fill(SCREEN_W / 8, SCREEN_H / 8, FilterType::Triangle)
        .blur(6.0)
        .resize_exact(SCREEN_W, SCREEN_H, FilterType::Triangle)
        .to_rgb8();
    for p in out.pixels_mut() {
        p.0 = p.0.map(|c| (u16::from(c) * 2 / 5) as u8);
    }
    let fitted = image.resize(SCREEN_W, SCREEN_H, FilterType::Lanczos3).to_rgb8();
    let (x, y) = ((SCREEN_W - fitted.width()) / 2, (SCREEN_H - fitted.height()) / 2);
    image::imageops::overlay(&mut out, &fitted, i64::from(x), i64::from(y));
    out
}

/// The JPEG to send, and the name to send it as.
pub fn encode(name: &str, picture: &RgbImage) -> Result<(String, Vec<u8>), String> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, QUALITY).encode_image(picture).map_err(|e| format!("cannot encode {name}: {e}"))?;
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let stem = if stem.is_empty() { "Photo" } else { stem };
    Ok((format!("{stem}.jpg"), out))
}

/// `bytes` made for the screen with the automatic placement.
pub fn prepare(name: &str, bytes: &[u8]) -> Result<(String, Vec<u8>), String> {
    let image = open(name, bytes)?;
    let crop = Crop::auto(image.width(), image.height());
    encode(name, &render(&image, &crop))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 255) as u8, (y % 255) as u8, 90]));
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn every_photo_becomes_a_screen_sized_baseline_jpeg() {
        for (w, h) in [(3000, 1000), (1000, 3000), (4032, 3024), (800, 480)] {
            let (name, jpeg) = prepare("beach.png", &png(w, h)).unwrap();
            assert_eq!(name, "beach.jpg");
            let back = image::load_from_memory(&jpeg).unwrap();
            assert_eq!((back.width(), back.height()), (SCREEN_W, SCREEN_H), "{w}x{h}");
            assert!(jpeg.windows(2).any(|w| w == [0xff, 0xc0]), "baseline SOF0");
        }
    }

    #[test]
    fn auto_fills_landscape_and_fits_portrait() {
        assert!(!Crop::auto(4032, 3024).fit);
        assert!(!Crop::auto(1920, 1080).fit);
        assert!(Crop::auto(3024, 4032).fit);
        assert!(Crop::auto(6000, 1000).fit);
    }

    #[test]
    fn fill_window_covers_the_screen_and_stays_inside() {
        let c = Crop::default();
        assert_eq!(c.window(2048, 1200), (0, 0, 2048, 1200));
        // 4:3 photo: full width, a band of the height.
        let (x, y, w, h) = c.window(4000, 3000);
        assert_eq!((x, w), (0, 4000));
        assert!((h as f32 - 4000.0 * 600.0 / 1024.0).abs() < 2.0 && y > 0);
        // Zoomed to a corner: clamped to the photo.
        let corner = Crop { zoom: 2.0, center: (0.0, 1.0), ..c }.window(4000, 3000);
        assert_eq!((corner.0, corner.1 + corner.3), (0, 3000));
    }

    #[test]
    fn rejects_non_images() {
        assert!(prepare("x.jpg", b"not an image").is_err());
    }
}
