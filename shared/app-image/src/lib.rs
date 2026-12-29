/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Checks on an ESP-IDF application image before it is trusted: the header
//! names this chip and a revision range that includes the running chip, and
//! the SHA-256 appended by the build matches the contents.
//!
//! Kameno runs these on an uploaded update before staging it; the rescue app
//! runs them again on the staged file before writing the Kameno slot, and
//! ESP-IDF's `esp_ota_end` verifies the written image a third time.
//!
//! An update file is the image followed by a signature trailer
//! ([`SIGNATURE_MAGIC`] and an Ed25519 signature over
//! [`SIGNATURE_DOMAIN`] + the image's SHA-256), made by `update-sign` with a
//! key kept outside the repository. Only [`UPDATE_KEY`] is accepted. This is
//! an app-level check: Secure Boot V2 would burn eFuses, which this v1.3
//! development board should not.

#![no_std]

use sha2::{Digest, Sha256};

mod update_key;
pub use update_key::UPDATE_KEY;

/// Marks the signature trailer after the image.
pub const SIGNATURE_MAGIC: [u8; 8] = *b"SPRNSIG1";
/// Ed25519 signature length.
pub const SIGNATURE_LEN: usize = 64;
/// Bytes after the image in an update file.
pub const TRAILER_LEN: usize = SIGNATURE_MAGIC.len() + SIGNATURE_LEN;
/// Prefix of the signed message, so the key signs nothing else by accident.
pub const SIGNATURE_DOMAIN: &[u8] = b"supren-p4 update v1\0";
/// Bytes held back at the end of a stream: the image digest and the trailer.
const HELD: usize = DIGEST_LEN + TRAILER_LEN;

/// The message an update signature covers.
pub fn signed_message(digest: &[u8; DIGEST_LEN]) -> [u8; SIGNATURE_DOMAIN.len() + DIGEST_LEN] {
    let mut out = [0u8; SIGNATURE_DOMAIN.len() + DIGEST_LEN];
    let (domain, rest) = out.split_at_mut(SIGNATURE_DOMAIN.len());
    domain.copy_from_slice(SIGNATURE_DOMAIN);
    rest.copy_from_slice(digest);
    out
}

/// `esp_image_header_t`.
pub const HEADER_LEN: usize = 24;
/// The SHA-256 the build appends after the checksum (`hash_appended`).
pub const DIGEST_LEN: usize = 32;
/// `ESP_IMAGE_HEADER_MAGIC`.
pub const MAGIC: u8 = 0xE9;
/// `ESP_CHIP_ID_ESP32P4`.
pub const CHIP_ID_ESP32P4: u16 = 18;
/// `ESP_CHIP_ID_ESP32C6`: the radio, updated by Kameno from a signed file.
pub const CHIP_ID_ESP32C6: u16 = 13;
/// The name a signed radio firmware file is sent as.
pub const RADIO_FILE: &str = "kameno-radio.bin";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Shorter than a header and its digest.
    TooShort,
    /// Larger than the partition it is meant for.
    TooLarge,
    /// Not an ESP-IDF app image.
    Magic,
    /// Built for another chip (`chip_id`).
    Chip(u16),
    /// Built for chip revisions `min..=max` (major * 100 + minor); this chip
    /// is `chip`. A v1.x image does not boot on v3.x and the reverse.
    Revision { min: u16, max: u16, chip: u16 },
    /// Built without an appended SHA-256, so it cannot be checked.
    NoDigest,
    /// The contents do not match the appended SHA-256 (truncated or corrupt).
    Digest,
    /// No signature trailer: an unsigned build (sign it with `update-sign`).
    Unsigned,
    /// The signature does not verify against [`UPDATE_KEY`].
    BadSignature,
}

/// The fields of `esp_image_header_t` these checks use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub chip_id: u16,
    /// `min_chip_rev_full`: major * 100 + minor.
    pub min_rev: u16,
    /// `max_chip_rev_full`; 0 or 0xFFFF means no limit.
    pub max_rev: u16,
    pub hash_appended: bool,
}

impl Header {
    pub fn parse(bytes: &[u8; HEADER_LEN]) -> Result<Self, Error> {
        let [magic, _segments, _mode, _speed_size, _e0, _e1, _e2, _e3, _wp, _d0, _d1, _d2, c0, c1, _min_old, n0, n1, x0, x1, _r0, _r1, _r2, _r3, hash] =
            *bytes;
        if magic != MAGIC {
            return Err(Error::Magic);
        }
        Ok(Header {
            chip_id: u16::from_le_bytes([c0, c1]),
            min_rev: u16::from_le_bytes([n0, n1]),
            max_rev: u16::from_le_bytes([x0, x1]),
            hash_appended: hash == 1,
        })
    }

    /// Whether this image boots on an ESP32-P4 of revision `chip_rev`
    /// (`efuse_hal_chip_revision()`), as the bootloader decides it.
    pub fn check(&self, chip_rev: u16) -> Result<(), Error> {
        if self.chip_id != CHIP_ID_ESP32P4 {
            return Err(Error::Chip(self.chip_id));
        }
        let max_set = self.max_rev != 0 && self.max_rev != u16::MAX;
        if chip_rev < self.min_rev || (max_set && chip_rev > self.max_rev) {
            return Err(Error::Revision { min: self.min_rev, max: self.max_rev, chip: chip_rev });
        }
        if !self.hash_appended {
            return Err(Error::NoDigest);
        }
        Ok(())
    }
}

/// Checks a signed update file read front to back in chunks of any size,
/// without knowing its length in advance (an upload being written): the
/// last [`DIGEST_LEN`] + [`TRAILER_LEN`] bytes seen so far are held back.
pub struct Verifier {
    capacity: u32,
    seen: u32,
    header: [u8; HEADER_LEN],
    tail: [u8; HELD],
    tail_len: usize,
    sha: Sha256,
}

/// What [`Verifier::finish`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checked {
    pub header: Header,
    pub digest: [u8; DIGEST_LEN],
    /// The image alone, without the signature trailer: what goes to flash.
    pub image_len: u32,
}

impl Verifier {
    /// `capacity`: the partition the image must fit.
    pub fn new(capacity: u32) -> Self {
        Verifier { capacity, seen: 0, header: [0; HEADER_LEN], tail: [0; HELD], tail_len: 0, sha: Sha256::new() }
    }

    /// Bytes fed so far.
    pub fn len(&self) -> u32 {
        self.seen
    }

    pub fn is_empty(&self) -> bool {
        self.seen == 0
    }

    /// Feed the next bytes of the file.
    pub fn update(&mut self, bytes: &[u8]) {
        if let Some(dst) = self.header.get_mut(self.seen as usize..) {
            let n = dst.len().min(bytes.len());
            dst[..n].copy_from_slice(&bytes[..n]);
        }
        self.seen = self.seen.saturating_add(bytes.len() as u32);
        if bytes.len() >= HELD {
            // Everything held back so far is body; the new tail is the end of `bytes`.
            self.sha.update(&self.tail[..self.tail_len]);
            let (body, tail) = bytes.split_at(bytes.len() - HELD);
            self.sha.update(body);
            self.tail.copy_from_slice(tail);
            self.tail_len = HELD;
        } else {
            // Push the oldest held-back bytes into the hash to make room.
            let overflow = (self.tail_len + bytes.len()).saturating_sub(HELD);
            self.sha.update(&self.tail[..overflow]);
            self.tail.copy_within(overflow..self.tail_len, 0);
            self.tail_len -= overflow;
            self.tail[self.tail_len..self.tail_len + bytes.len()].copy_from_slice(bytes);
            self.tail_len += bytes.len();
        }
    }

    /// After the whole file: check it against this chip (`chip_rev`) and
    /// `key` (normally [`UPDATE_KEY`]).
    pub fn finish(self, chip_rev: u16, key: &[u8; 32]) -> Result<Checked, Error> {
        self.finish_with(|header| header.check(chip_rev), key)
    }

    /// [`Verifier::finish`] for a radio firmware file (ESP32-C6).
    pub fn finish_radio(self, key: &[u8; 32]) -> Result<Checked, Error> {
        self.finish_with(
            |header| match header {
                Header { chip_id, .. } if *chip_id != CHIP_ID_ESP32C6 => Err(Error::Chip(*chip_id)),
                Header { hash_appended: false, .. } => Err(Error::NoDigest),
                _ => Ok(()),
            },
            key,
        )
    }

    fn finish_with(self, check: impl FnOnce(&Header) -> Result<(), Error>, key: &[u8; 32]) -> Result<Checked, Error> {
        if (self.seen as usize) < HEADER_LEN + HELD {
            return Err(Error::TooShort);
        }
        let image_len = self.seen - TRAILER_LEN as u32;
        if image_len > self.capacity {
            return Err(Error::TooLarge);
        }
        let header = Header::parse(&self.header)?;
        check(&header)?;
        let (digest, trailer) = self.tail.split_at(DIGEST_LEN);
        let (magic, signature) = trailer.split_at(SIGNATURE_MAGIC.len());
        if magic != SIGNATURE_MAGIC {
            return Err(Error::Unsigned);
        }
        let computed: [u8; DIGEST_LEN] = self.sha.finalize().into();
        if computed != digest {
            return Err(Error::Digest);
        }
        let key = ed25519_dalek::VerifyingKey::from_bytes(key).map_err(|_| Error::BadSignature)?;
        let signature: &[u8; SIGNATURE_LEN] = signature.try_into().map_err(|_| Error::BadSignature)?;
        let signature = ed25519_dalek::Signature::from_bytes(signature);
        key.verify_strict(&signed_message(&computed), &signature).map_err(|_| Error::BadSignature)?;
        Ok(Checked { header, digest: computed, image_len })
    }
}

/// `esp_image_segment_header_t`.
const SEGMENT_HEADER_LEN: u32 = 8;
/// Most segments an image header may declare (`ESP_IMAGE_MAX_SEGMENTS`).
const MAX_SEGMENTS: u8 = 16;

/// Length of the image at the start of a partition, walking its segment
/// headers: header, segments, checksum padded to 16 bytes, then the digest.
/// `read(offset, buf)` fills `buf` from the partition. `None` if it is not
/// an image with an appended digest.
pub fn image_len(mut read: impl FnMut(u32, &mut [u8]) -> bool) -> Option<u32> {
    let mut header = [0u8; HEADER_LEN];
    if !read(0, &mut header) {
        return None;
    }
    let parsed = Header::parse(&header).ok()?;
    let [_, segments, ..] = header;
    if !parsed.hash_appended || segments > MAX_SEGMENTS {
        return None;
    }
    let mut at = HEADER_LEN as u32;
    for _ in 0..segments {
        let mut segment = [0u8; SEGMENT_HEADER_LEN as usize];
        if !read(at, &mut segment) {
            return None;
        }
        let [_, _, _, _, l0, l1, l2, l3] = segment;
        at = at.checked_add(SEGMENT_HEADER_LEN)?.checked_add(u32::from_le_bytes([l0, l1, l2, l3]))?;
    }
    // One checksum byte, the whole padded to a 16-byte boundary.
    let padded = (at + 1).checked_add(15)? & !15;
    padded.checked_add(DIGEST_LEN as u32)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    use ed25519_dalek::{Signer, SigningKey};

    fn test_key() -> SigningKey {
        SigningKey::from_bytes(&[7; 32])
    }

    /// `img` with a signature trailer from `key`.
    fn signed(img: &[u8], key: &SigningKey) -> Vec<u8> {
        let digest: [u8; 32] = img[img.len() - 32..].try_into().unwrap();
        let mut out = img.to_vec();
        out.extend_from_slice(&SIGNATURE_MAGIC);
        out.extend_from_slice(&key.sign(&signed_message(&digest)).to_bytes());
        out
    }

    /// A minimal image: header for `min..=max`, `body` bytes, then the digest.
    fn image(min: u16, max: u16, body: usize) -> Vec<u8> {
        let mut out = std::vec![0u8; HEADER_LEN];
        out[0] = MAGIC;
        out[12..14].copy_from_slice(&CHIP_ID_ESP32P4.to_le_bytes());
        out[15..17].copy_from_slice(&min.to_le_bytes());
        out[17..19].copy_from_slice(&max.to_le_bytes());
        out[23] = 1;
        out.extend((0..body).map(|i| i as u8));
        let digest: [u8; 32] = Sha256::digest(&out).into();
        out.extend_from_slice(&digest);
        out
    }

    /// Sign `img` with the test key and verify it in `chunk`-byte pieces.
    fn verify(img: &[u8], chunk: usize, chip: u16) -> Result<Header, Error> {
        verify_file(&signed(img, &test_key()), chunk, chip)
    }

    fn verify_file(file: &[u8], chunk: usize, chip: u16) -> Result<Header, Error> {
        let mut v = Verifier::new(1 << 24);
        for c in file.chunks(chunk) {
            v.update(c);
        }
        v.finish(chip, test_key().verifying_key().as_bytes()).map(|c| c.header)
    }

    #[test]
    fn accepts_matching_image_in_any_chunking() {
        let img = image(100, 199, 5000);
        for chunk in [1, 7, 24, 25, 31, 32, 33, 56, 4096, img.len()] {
            assert_eq!(verify(&img, chunk, 103).map(|h| h.min_rev), Ok(100), "chunk {chunk}");
        }
        // Uneven chunk sizes, small after large and the reverse.
        let img = signed(&img, &test_key());
        let mut v = Verifier::new(1 << 24);
        let mut at = 0;
        for (i, n) in [3usize, 100, 1, 40, 31, 2000, 5, 64].iter().cycle().enumerate() {
            if at >= img.len() || i > 10_000 {
                break;
            }
            let end = (at + n).min(img.len());
            v.update(&img[at..end]);
            at = end;
        }
        assert_eq!(v.len() as usize, img.len());
        assert_eq!(v.finish(103, test_key().verifying_key().as_bytes()).map(|c| c.image_len as usize), Ok(img.len() - TRAILER_LEN));
    }

    #[test]
    fn rejects_other_revision() {
        assert_eq!(verify(&image(301, 399, 100), 64, 103), Err(Error::Revision { min: 301, max: 399, chip: 103 }));
        assert_eq!(verify(&image(100, 199, 100), 64, 301), Err(Error::Revision { min: 100, max: 199, chip: 301 }));
        assert!(verify(&image(0, u16::MAX, 100), 64, 301).is_ok());
    }

    #[test]
    fn rejects_corruption_truncation_and_size() {
        let mut img = image(100, 199, 1000);
        img[500] ^= 1;
        assert_eq!(verify(&img, 100, 103), Err(Error::Digest));
        let img = signed(&image(100, 199, 1000), &test_key());
        let mut v = Verifier::new(1 << 24);
        v.update(&img[..img.len() - 1]);
        assert_eq!(v.finish(103, test_key().verifying_key().as_bytes()).err(), Some(Error::Unsigned));
        let mut v = Verifier::new(100);
        v.update(&img);
        assert_eq!(v.finish(103, test_key().verifying_key().as_bytes()).err(), Some(Error::TooLarge));
        let mut v = Verifier::new(100);
        v.update(&img[..40]);
        assert_eq!(v.finish(103, test_key().verifying_key().as_bytes()).err(), Some(Error::TooShort));
    }

    #[test]
    fn rejects_unsigned_and_foreign_signatures() {
        let img = image(100, 199, 1000);
        assert_eq!(verify_file(&img, 4096, 103), Err(Error::Unsigned));
        let other = SigningKey::from_bytes(&[9; 32]);
        assert_eq!(verify_file(&signed(&img, &other), 4096, 103), Err(Error::BadSignature));
        // A valid signature does not cover a modified image.
        let mut file = signed(&img, &test_key());
        file[300] ^= 1;
        assert_eq!(verify_file(&file, 4096, 103), Err(Error::Digest));
    }

    #[test]
    fn rejects_other_chip_and_non_images() {
        let mut img = image(100, 199, 100);
        img[12] = 13; // ESP32-C6
        let digest: [u8; 32] = Sha256::digest(&img[..img.len() - 32]).into();
        let n = img.len();
        img[n - 32..].copy_from_slice(&digest);
        assert_eq!(verify(&img, 64, 103), Err(Error::Chip(13)));
        let mut img = image(100, 199, 100);
        img[0] = 0;
        assert_eq!(verify(&img, 64, 103), Err(Error::Magic));
    }

    #[test]
    fn radio_and_frame_files_are_not_mixed_up() {
        let mut img = image(0, 99, 100);
        img[12] = CHIP_ID_ESP32C6 as u8;
        let digest: [u8; 32] = Sha256::digest(&img[..img.len() - 32]).into();
        let n = img.len();
        img[n - 32..].copy_from_slice(&digest);
        let key = test_key().verifying_key();
        let check = |file: &[u8]| {
            let mut v = Verifier::new(1 << 24);
            v.update(file);
            v.finish_radio(key.as_bytes()).map(|c| c.image_len as usize)
        };
        assert_eq!(check(&signed(&img, &test_key())), Ok(img.len()));
        assert_eq!(check(&signed(&image(100, 199, 100), &test_key())), Err(Error::Chip(CHIP_ID_ESP32P4)));
        assert_eq!(check(&img), Err(Error::Unsigned));
    }

    #[test]
    fn image_len_walks_segments() {
        // Two segments of 5 and 3 bytes: 24 + 8+5 + 8+3 = 48, +1 = 49 -> 64, +32.
        let mut img = image(100, 199, 0);
        img.truncate(HEADER_LEN);
        img[1] = 2;
        img.extend_from_slice(&[0, 0, 0, 0, 5, 0, 0, 0, 1, 2, 3, 4, 5]);
        img.extend_from_slice(&[0, 0, 0, 0, 3, 0, 0, 0, 6, 7, 8]);
        let read = |at: u32, buf: &mut [u8]| match img.get(at as usize..at as usize + buf.len()) {
            Some(src) => {
                buf.copy_from_slice(src);
                true
            }
            None => false,
        };
        assert_eq!(image_len(read), Some(96));
    }
}
