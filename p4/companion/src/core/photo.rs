/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Photos go to the frame as baseline JPEGs no larger than 2048 px, as the
//! upload page prepares them: the frame's hardware decoder takes baseline
//! JPEG only, and smaller files send faster.

use image::ImageReader;
use image::codecs::jpeg::JpegEncoder;

pub const MAX_SIDE: u32 = 2048;
const QUALITY: u8 = 90;

/// `bytes` (any format `image` reads here) as a JPEG, and the name to send it as.
pub fn prepare(name: &str, bytes: &[u8]) -> Result<(String, Vec<u8>), String> {
    let decoded = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| format!("cannot open {name}: {e}"))?;
    let (w, h) = (decoded.width(), decoded.height());
    let fitted = if w.max(h) > MAX_SIDE {
        decoded.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle)
    } else {
        decoded
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, QUALITY)
        .encode_image(&fitted.to_rgb8())
        .map_err(|e| format!("cannot encode {name}: {e}"))?;
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let stem = if stem.is_empty() { "Photo" } else { stem };
    Ok((format!("{stem}.jpg"), out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_png_becomes_fitted_jpeg() {
        let img = image::RgbImage::from_fn(3000, 1000, |x, y| image::Rgb([(x % 255) as u8, (y % 255) as u8, 90]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let (name, jpeg) = prepare("beach.png", &png).unwrap();
        assert_eq!(name, "beach.jpg");
        let back = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((back.width(), back.height()), (2048, 683));
        // SOF0: baseline.
        assert!(jpeg.windows(2).any(|w| w == [0xff, 0xc0]));
    }

    #[test]
    fn rejects_non_images() {
        assert!(prepare("x.jpg", b"not an image").is_err());
    }
}
