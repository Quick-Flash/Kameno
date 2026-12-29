/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A firmware file is checked here with the frame's own code (`app-image`)
//! before it is sent, so a wrong or damaged file fails on the phone with a
//! clear message. The frame checks again, including its chip revision.

use app_image::{Header, UPDATE_KEY, Verifier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    /// Chip revisions the image boots on, major * 100 + minor.
    pub min_rev: u16,
    pub max_rev: u16,
    pub image_len: u32,
    /// Firmware for the frame's Wi-Fi radio, not Kameno itself.
    pub radio: bool,
}

impl Info {
    /// The name the frame expects the file under.
    pub fn send_as(&self) -> &'static str {
        if self.radio { app_image::RADIO_FILE } else { "kameno-update.bin" }
    }
}

impl Info {
    /// "v1.x" or "v3.x" build.
    pub fn family(&self) -> String {
        format!("v{}.x", self.min_rev / 100)
    }
}

pub fn check(bytes: &[u8]) -> Result<Info, String> {
    let header = bytes
        .first_chunk()
        .ok_or("not a Kameno firmware file")
        .and_then(|h| Header::parse(h).map_err(|_| "not a Kameno firmware file"))?;
    let mut verifier = Verifier::new(u32::MAX);
    verifier.update(bytes);
    let radio = header.chip_id == app_image::CHIP_ID_ESP32C6;
    let checked = if radio {
        verifier.finish_radio(&UPDATE_KEY)
    } else {
        verifier.finish(header.min_rev, &UPDATE_KEY)
    }
    .map_err(|e| match e {
        app_image::Error::Unsigned => "this image is not signed: send kameno-update.bin".to_string(),
        app_image::Error::BadSignature => "signed with another key than this app's frames use".to_string(),
        app_image::Error::Digest => "the file is damaged (checksum mismatch)".to_string(),
        other => format!("not a Kameno firmware file ({other:?})"),
    })?;
    Ok(Info { min_rev: checked.header.min_rev, max_rev: checked.header.max_rev, image_len: checked.image_len, radio })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_signed_build_if_present() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../firmware/build-crowpanel7-rev1");
        if let Ok(file) = std::fs::read(format!("{dir}/kameno-update.bin")) {
            assert_eq!(check(&file).map(|i| i.family()), Ok("v1.x".into()));
        }
        if let Ok(file) = std::fs::read(format!("{dir}/kameno_app.bin")) {
            assert!(check(&file).unwrap_err().contains("not signed"));
        }
    }

    #[test]
    fn junk() {
        assert!(check(b"hello").is_err());
    }
}
