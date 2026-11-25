/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The BLE beacon a Supren frame advertises (non-connectable, about every
//! 150 ms) so the companion app can find it without knowing its address:
//! manufacturer-specific data under [`COMPANY_ID`]:
//!
//! | Bytes | Field |
//! |---|---|
//! | 0..4 | `SPRN` |
//! | 4 | format version, 1 |
//! | 5 | flags: bit 0 = the frame runs its own hotspot ([`HOTSPOT_SSID`]) |
//! | 6..10 | IPv4 address of the upload page and protocol port (0 = none yet) |
//! | 10..12 | protocol TCP port, little endian |
//! | 12..14 | HTTP port, little endian |

#![no_std]

/// Bluetooth SIG company identifier reserved for testing; the magic below
/// tells Supren beacons from other users of it.
pub const COMPANY_ID: u16 = 0xffff;
pub const MAGIC: [u8; 4] = *b"SPRN";
pub const VERSION: u8 = 1;
pub const LEN: usize = 14;
/// The frame's own access point, when [`Beacon::hotspot`] is set.
pub const HOTSPOT_SSID: &str = "Supren-Frame";
pub const HOTSPOT_PASSWORD: &str = "supren-photos";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beacon {
    /// The frame runs its own hotspot; join it to reach [`Beacon::ip`].
    pub hotspot: bool,
    /// Where the upload page and protocol listen; `[0; 4]` while unknown.
    pub ip: [u8; 4],
    pub tcp_port: u16,
    pub http_port: u16,
}

impl Beacon {
    pub fn encode(&self) -> [u8; LEN] {
        let [m0, m1, m2, m3] = MAGIC;
        let [a, b, c, d] = self.ip;
        let [t0, t1] = self.tcp_port.to_le_bytes();
        let [h0, h1] = self.http_port.to_le_bytes();
        [m0, m1, m2, m3, VERSION, u8::from(self.hotspot), a, b, c, d, t0, t1, h0, h1]
    }

    /// The manufacturer data after the company id; `None` if not a Supren beacon.
    pub fn decode(data: &[u8]) -> Option<Self> {
        let [m0, m1, m2, m3, version, flags, a, b, c, d, t0, t1, h0, h1, ..] = *data else {
            return None;
        };
        if [m0, m1, m2, m3] != MAGIC || version != VERSION {
            return None;
        }
        Some(Beacon {
            hotspot: flags & 1 != 0,
            ip: [a, b, c, d],
            tcp_port: u16::from_le_bytes([t0, t1]),
            http_port: u16::from_le_bytes([h0, h1]),
        })
    }

    /// The frame announced where it can be reached.
    pub fn reachable(&self) -> bool {
        self.ip != [0; 4]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let b = Beacon { hotspot: true, ip: [10, 0, 0, 1], tcp_port: 5155, http_port: 80 };
        assert_eq!(Beacon::decode(&b.encode()), Some(b));
        let mut longer = b.encode().to_vec();
        longer.push(9);
        assert_eq!(Beacon::decode(&longer), Some(b));
    }

    #[test]
    fn rejects_others() {
        let mut data = Beacon { hotspot: false, ip: [0; 4], tcp_port: 1, http_port: 2 }.encode();
        assert!(!Beacon::decode(&data).unwrap().reachable());
        data[0] = b'X';
        assert_eq!(Beacon::decode(&data), None);
        assert_eq!(Beacon::decode(&data[..5]), None);
    }
}
