/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Everything the app does that is not UI, testable on the host: sending
//! files to the frame's upload page, the Kameno protocol over TCP, photo
//! preparation, the same update checks the frame runs, and fetching the
//! newest published build.

pub mod ai;
pub mod draft;
pub mod find;
pub mod firmware;
pub mod http;
pub mod link;
pub mod list;
pub mod pending;
pub mod photo;
pub mod recipe;
pub mod rom;
pub mod scan;
pub mod sort;
pub mod update;
pub mod video;
pub mod web;

use std::net::{Ipv4Addr, SocketAddr};

/// A frame the app can talk to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub ip: Ipv4Addr,
    pub tcp_port: u16,
    pub http_port: u16,
    /// Reached through the frame's own hotspot.
    pub hotspot: bool,
}

impl Frame {
    /// The frame's address on its own hotspot.
    pub fn hotspot() -> Self {
        Frame { ip: Ipv4Addr::new(192, 168, 4, 1), tcp_port: 5155, http_port: 80, hotspot: true }
    }

    /// A frame on the LAN at `ip`, default ports.
    pub fn at(ip: Ipv4Addr) -> Self {
        Frame { ip, tcp_port: 5155, http_port: 80, hotspot: false }
    }

    pub fn http(&self) -> SocketAddr {
        SocketAddr::from((self.ip, self.http_port))
    }

    pub fn protocol(&self) -> SocketAddr {
        SocketAddr::from((self.ip, self.tcp_port))
    }
}

/// What a picked file is, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// Any image the app can decode; sent as a JPEG.
    Photo,
    /// Game Boy, NES, GBA or SNES ROM, or PICO-8 cart, sent as is.
    Rom,
    /// A signed Kameno update (`kameno-update.bin`).
    Firmware,
    /// An MP3 for the frame's music player.
    Music,
    /// A plain-text recipe.
    Recipe,
    /// A video, converted for the frame.
    Video,
}

impl FileKind {
    pub fn of(name: &str) -> Option<Self> {
        // A PICO-8 cart is a picture too.
        if name.to_ascii_lowercase().ends_with(".p8.png") {
            return Some(FileKind::Rom);
        }
        let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "gif" => Some(FileKind::Photo),
            "gb" | "gbc" | "nes" | "gba" | "sfc" | "smc" | "cue" | "p8" => Some(FileKind::Rom),
            "bin" => Some(FileKind::Firmware),
            "mp3" => Some(FileKind::Music),
            "txt" => Some(FileKind::Recipe),
            "avi" | "mp4" | "m4v" | "mov" | "mkv" | "webm" | "3gp" => Some(FileKind::Video),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        assert_eq!(FileKind::of("IMG_1.JPG"), Some(FileKind::Photo));
        assert_eq!(FileKind::of("smb3.nes"), Some(FileKind::Rom));
        assert_eq!(FileKind::of("pokemon.gba"), Some(FileKind::Rom));
        assert_eq!(FileKind::of("Celeste.P8.png"), Some(FileKind::Rom));
        assert_eq!(FileKind::of("kameno-update.bin"), Some(FileKind::Firmware));
        assert_eq!(FileKind::of("Song.MP3"), Some(FileKind::Music));
        assert_eq!(FileKind::of("Pancakes.TXT"), Some(FileKind::Recipe));
        assert_eq!(FileKind::of("Holiday.MP4"), Some(FileKind::Video));
        assert_eq!(FileKind::of("notes.doc"), None);
        assert_eq!(FileKind::of("noext"), None);
    }
}
