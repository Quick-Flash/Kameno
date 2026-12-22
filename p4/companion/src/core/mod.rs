/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Everything the app does that is not UI, testable on the host: sending
//! files to the frame's upload page, the Kameno protocol over TCP, photo
//! preparation, the same update checks the frame runs, and fetching the
//! newest published build.

pub mod firmware;
pub mod http;
pub mod link;
pub mod list;
pub mod photo;
pub mod recipe;
pub mod update;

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
    pub fn from_beacon(b: frame_beacon::Beacon) -> Option<Self> {
        b.reachable().then(|| Frame {
            ip: Ipv4Addr::from(b.ip),
            tcp_port: b.tcp_port,
            http_port: b.http_port,
            hotspot: b.hotspot,
        })
    }

    /// The frame's hotspot address, for when no beacon was seen.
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
    /// Game Boy, NES, or GBA ROM, sent as is.
    Rom,
    /// A signed Kameno update (`kameno-update.bin`).
    Firmware,
    /// An MP3 for the frame's music player.
    Music,
    /// A plain-text recipe.
    Recipe,
}

impl FileKind {
    pub fn of(name: &str) -> Option<Self> {
        let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "gif" => Some(FileKind::Photo),
            "gb" | "gbc" | "nes" | "gba" => Some(FileKind::Rom),
            "bin" => Some(FileKind::Firmware),
            "mp3" => Some(FileKind::Music),
            "txt" => Some(FileKind::Recipe),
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
        assert_eq!(FileKind::of("kameno-update.bin"), Some(FileKind::Firmware));
        assert_eq!(FileKind::of("Song.MP3"), Some(FileKind::Music));
        assert_eq!(FileKind::of("Pancakes.TXT"), Some(FileKind::Recipe));
        assert_eq!(FileKind::of("notes.doc"), None);
        assert_eq!(FileKind::of("noext"), None);
    }

    #[test]
    fn beacon_to_frame() {
        let b = frame_beacon::Beacon { hotspot: false, ip: [192, 168, 1, 9], tcp_port: 5155, http_port: 80 };
        assert_eq!(Frame::from_beacon(b), Some(Frame::at(Ipv4Addr::new(192, 168, 1, 9))));
        assert_eq!(Frame::from_beacon(frame_beacon::Beacon { ip: [0; 4], ..b }), None);
    }
}
