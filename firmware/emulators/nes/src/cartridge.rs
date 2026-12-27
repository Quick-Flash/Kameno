/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Checked iNES and NES 2.0 cartridge header parsing.
//!
//! iNES reserved bytes 12–15 are ignored. Mapper bits in flags 6 and 7 remain
//! authoritative, even when those reserved bytes are dirty. NES 2.0 dual-region
//! timing selects NTSC by default; callers can expose a region choice later.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Region {
    Ntsc,
    Pal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mirroring {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CartridgeInfo {
    pub mapper: u16,
    pub submapper: u8,
    pub region: Region,
    pub prg_rom_offset: usize,
    pub prg_rom_bytes: usize,
    pub chr_rom_offset: usize,
    pub chr_rom_bytes: usize,
    pub trainer_offset: Option<usize>,
    /// Volatile PRG RAM bytes.
    pub prg_ram_bytes: usize,
    /// Battery-backed PRG RAM bytes.
    pub prg_nvram_bytes: usize,
    /// Volatile CHR RAM bytes.
    pub chr_ram_bytes: usize,
    /// Battery-backed CHR RAM bytes.
    pub chr_nvram_bytes: usize,
    pub mirroring: Mirroring,
    pub four_screen: bool,
    pub battery: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderError {
    HeaderTooShort,
    InvalidMagic,
    InvalidFormat,
    UnsupportedConsole,
    UnsupportedTiming,
    ZeroPrgRom,
    SizeOverflow,
    RomTruncated,
}

const HEADER_BYTES: usize = 16;
const TRAINER_BYTES: usize = 512;
const PRG_UNIT: usize = 16 * 1024;
const CHR_UNIT: usize = 8 * 1024;
/// Most CHR RAM a host is asked for (mappers 6, 30 and 96).
pub const CHR_RAM_MAX: usize = 32 * 1024;

/// CHR RAM a board carries when an iNES 1 header cannot say: 8 KiB, except
/// boards known to carry more.
pub const fn board_chr_ram_bytes(mapper: u16) -> usize {
    match mapper {
        6 | 30 | 96 => CHR_RAM_MAX,
        13 => 16 * 1024,
        _ => CHR_UNIT,
    }
}

/// Parse a 16-byte iNES/NES 2.0 header against total image length.
///
/// Header parsing returns mapper metadata without deciding which mapper
/// features are enabled by the caller. It validates all encoded lengths before
/// returning offsets, including trainer displacement and NES 2.0 exponents.
pub fn parse(header: &[u8], file_len: usize) -> Result<CartridgeInfo, HeaderError> {
    let Some(header) = header.first_chunk::<HEADER_BYTES>() else {
        return Err(HeaderError::HeaderTooShort);
    };
    if !header.starts_with(b"NES\x1a") {
        return Err(HeaderError::InvalidMagic);
    }

    let flags6 = header[6];
    let flags7 = header[7];
    let format = flags7 & 0x0c;
    let nes2 = match format {
        0x00 => false,
        0x08 => true,
        _ => return Err(HeaderError::InvalidFormat),
    };
    if flags7 & 0x03 != 0 {
        return Err(HeaderError::UnsupportedConsole);
    }

    let battery = flags6 & 0x02 != 0;
    let trainer_offset = if flags6 & 0x04 != 0 {
        Some(HEADER_BYTES)
    } else {
        None
    };
    let prg_rom_offset = checked_add(
        HEADER_BYTES,
        if trainer_offset.is_some() {
            TRAINER_BYTES
        } else {
            0
        },
    )?;

    let (mapper, submapper, prg_rom_bytes, chr_rom_bytes, ram, region) = if nes2 {
        let byte8 = header[8];
        let byte9 = header[9];
        let byte10 = header[10];
        let byte11 = header[11];
        let byte12 = header[12];
        let mapper =
            ((flags6 >> 4) as u16) | ((flags7 & 0xf0) as u16) | (((byte8 & 0x0f) as u16) << 8);
        let submapper = byte8 >> 4;
        let prg_rom_bytes = nes2_rom_size(header[4], byte9 & 0x0f, PRG_UNIT)?;
        let chr_rom_bytes = nes2_rom_size(header[5], byte9 >> 4, CHR_UNIT)?;
        let ram = RamSizes {
            prg_ram: ram_size(byte10 & 0x0f)?,
            prg_nvram: ram_size(byte10 >> 4)?,
            chr_ram: ram_size(byte11 & 0x0f)?,
            chr_nvram: ram_size(byte11 >> 4)?,
        };
        let region = match byte12 & 0x03 {
            0 => Region::Ntsc,
            1 => Region::Pal,
            2 => Region::Ntsc,
            _ => return Err(HeaderError::UnsupportedTiming),
        };
        (mapper, submapper, prg_rom_bytes, chr_rom_bytes, ram, region)
    } else {
        let prg_rom_bytes = (header[4] as usize)
            .checked_mul(PRG_UNIT)
            .ok_or(HeaderError::SizeOverflow)?;
        let chr_rom_bytes = (header[5] as usize)
            .checked_mul(CHR_UNIT)
            .ok_or(HeaderError::SizeOverflow)?;
        let prg_ram = match header[8] {
            0 => 8 * 1024,
            units => (units as usize)
                .checked_mul(8 * 1024)
                .ok_or(HeaderError::SizeOverflow)?,
        };
        let ram = RamSizes {
            prg_ram: if battery { 0 } else { prg_ram },
            prg_nvram: if battery { prg_ram } else { 0 },
            chr_ram: 0,
            chr_nvram: 0,
        };
        let mapper = ((flags6 >> 4) | (flags7 & 0xf0)) as u16;
        let ram = RamSizes {
            chr_ram: if chr_rom_bytes == 0 {
                board_chr_ram_bytes(mapper)
            } else {
                0
            },
            ..ram
        };
        let region = if header[9] & 1 != 0 {
            Region::Pal
        } else {
            Region::Ntsc
        };
        (mapper, 0, prg_rom_bytes, chr_rom_bytes, ram, region)
    };

    if prg_rom_bytes == 0 {
        return Err(HeaderError::ZeroPrgRom);
    }
    let chr_rom_offset = checked_add(prg_rom_offset, prg_rom_bytes)?;
    let image_end = checked_add(chr_rom_offset, chr_rom_bytes)?;
    if image_end > file_len {
        return Err(HeaderError::RomTruncated);
    }

    Ok(CartridgeInfo {
        mapper,
        submapper,
        region,
        prg_rom_offset,
        prg_rom_bytes,
        chr_rom_offset,
        chr_rom_bytes,
        trainer_offset,
        prg_ram_bytes: ram.prg_ram,
        prg_nvram_bytes: ram.prg_nvram,
        chr_ram_bytes: ram.chr_ram,
        chr_nvram_bytes: ram.chr_nvram,
        mirroring: if flags6 & 1 == 0 {
            Mirroring::Horizontal
        } else {
            Mirroring::Vertical
        },
        four_screen: flags6 & 0x08 != 0,
        battery,
    })
}

#[derive(Clone, Copy)]
struct RamSizes {
    prg_ram: usize,
    prg_nvram: usize,
    chr_ram: usize,
    chr_nvram: usize,
}

fn checked_add(left: usize, right: usize) -> Result<usize, HeaderError> {
    left.checked_add(right).ok_or(HeaderError::SizeOverflow)
}

fn nes2_rom_size(lsb: u8, msb: u8, unit: usize) -> Result<usize, HeaderError> {
    if msb == 0x0f {
        let exponent = lsb >> 2;
        let multiplier = ((lsb & 0x03) as usize) * 2 + 1;
        1usize
            .checked_shl(exponent.into())
            .and_then(|base| base.checked_mul(multiplier))
            .ok_or(HeaderError::SizeOverflow)
    } else {
        let count = ((msb as usize) << 8) | (lsb as usize);
        count.checked_mul(unit).ok_or(HeaderError::SizeOverflow)
    }
}

fn ram_size(shift: u8) -> Result<usize, HeaderError> {
    if shift == 0 {
        return Ok(0);
    }
    64usize
        .checked_shl(shift.into())
        .ok_or(HeaderError::SizeOverflow)
}

#[cfg(test)]
mod tests {
    use super::{CartridgeInfo, HeaderError, Mirroring, Region, parse};

    fn ines() -> [u8; 16] {
        let mut h = [0; 16];
        h[..4].copy_from_slice(b"NES\x1a");
        h[4] = 1;
        h
    }

    fn nes2() -> [u8; 16] {
        let mut h = ines();
        h[7] = 0x08;
        h
    }

    #[test]
    fn ines_trainer_mirroring_ram_and_dirty_reserved_bytes() {
        let mut h = ines();
        h[6] = 0x27; // mapper 2, trainer, battery, vertical
        h[5] = 1;
        h[8] = 2; // 16 KiB battery RAM
        h[12..].copy_from_slice(&[1, 2, 3, 4]); // ignored legacy reserved bytes
        let parsed = parse(&h, 16 + 512 + 16 * 1024 + 8 * 1024).unwrap();
        assert_eq!(parsed.mapper, 2);
        assert_eq!(parsed.submapper, 0);
        assert_eq!(parsed.trainer_offset, Some(16));
        assert_eq!(parsed.prg_rom_offset, 528);
        assert_eq!(parsed.chr_rom_offset, 528 + 16 * 1024);
        assert_eq!(parsed.prg_ram_bytes, 0);
        assert_eq!(parsed.prg_nvram_bytes, 16 * 1024);
        assert_eq!(parsed.chr_rom_bytes, 8 * 1024);
        assert_eq!(parsed.mirroring, Mirroring::Vertical);
        assert!(!parsed.four_screen);
        assert!(parsed.battery);
    }

    #[test]
    fn ines_defaults_chr_ram_and_reports_pal_region() {
        let mut h = ines();
        h[6] = 0x08; // four-screen, horizontal mirroring bit retained
        h[9] = 1;
        let parsed = parse(&h, 16 + 16 * 1024).unwrap();
        assert_eq!(parsed.region, Region::Pal);
        assert_eq!(parsed.chr_ram_bytes, 8 * 1024);
        assert_eq!(parsed.chr_nvram_bytes, 0);
        assert!(parsed.four_screen);
    }

    #[test]
    fn nes2_accepts_selected_mapper_submappers_and_ram_kinds() {
        for (mapper, submapper) in [(2u16, 2u8), (1, 5), (9, 0)] {
            let mut h = nes2();
            h[6] = ((mapper as u8) & 0x0f) << 4;
            h[7] |= (mapper as u8) & 0xf0;
            h[8] = (submapper << 4) | ((mapper >> 8) as u8);
            h[10] = 0x77; // 8 KiB volatile and nonvolatile PRG RAM
            h[11] = 0x77; // 8 KiB volatile and nonvolatile CHR RAM
            let parsed = parse(&h, 16 + 16 * 1024).unwrap();
            assert_eq!(parsed.mapper, mapper);
            assert_eq!(parsed.submapper, submapper);
            assert_eq!(parsed.prg_ram_bytes, 8 * 1024);
            assert_eq!(parsed.prg_nvram_bytes, 8 * 1024);
            assert_eq!(parsed.chr_ram_bytes, 8 * 1024);
            assert_eq!(parsed.chr_nvram_bytes, 8 * 1024);
        }

        let mut h = nes2();
        h[10] = 0x07;
        h[11] = 0x07;
        let volatile = parse(&h, 16 + 16 * 1024).unwrap();
        assert_eq!(volatile.prg_ram_bytes, 8 * 1024);
        assert_eq!(volatile.prg_nvram_bytes, 0);
        assert_eq!(volatile.chr_ram_bytes, 8 * 1024);
        assert_eq!(volatile.chr_nvram_bytes, 0);
        assert!(!volatile.battery);
    }

    #[test]
    fn nes2_regions_and_exponent_sizes_are_checked() {
        let mut h = nes2();
        h[4] = (14 << 2) | 1; // 2^14 * 3 bytes
        h[9] = 0x0f;
        h[12] = 1;
        let parsed = parse(&h, 16 + 3 * 16_384).unwrap();
        assert_eq!(parsed.prg_rom_bytes, 3 * 16_384);
        assert_eq!(parsed.region, Region::Pal);
        h[12] = 2;
        assert_eq!(parse(&h, 16 + 3 * 16_384).unwrap().region, Region::Ntsc);

        h[4] = (63 << 2) | 3;
        assert_eq!(parse(&h, usize::MAX), Err(HeaderError::SizeOverflow));
    }

    #[test]
    fn selected_pal_nes2_headers_keep_mapper_and_rom_sizes() {
        let cases: [(&[u8; 16], u16, usize, usize, usize); 3] = [
            (
                b"NES\x1a\x02\x01\x01\x08\x00\x00\x00\x00\x01\x00\x00\x01",
                0,
                32 * 1024,
                8 * 1024,
                0,
            ),
            (
                b"NES\x1a\x10\x10\x40\x08\x00\x00\x07\x00\x01\x00\x00\x01",
                4,
                256 * 1024,
                128 * 1024,
                0,
            ),
            (
                b"NES\x1a\x10\x00\x10\x08\x00\x00\x00\x07\x01\x00\x00\x01",
                1,
                256 * 1024,
                0,
                8 * 1024,
            ),
        ];

        for (header, mapper, prg_bytes, chr_bytes, chr_ram_bytes) in cases {
            let parsed = parse(header, 16 + prg_bytes + chr_bytes).unwrap();
            assert_eq!(parsed.region, Region::Pal);
            assert_eq!(parsed.mapper, mapper);
            assert_eq!(parsed.prg_rom_bytes, prg_bytes);
            assert_eq!(parsed.chr_rom_bytes, chr_bytes);
            assert_eq!(parsed.chr_ram_bytes, chr_ram_bytes);
        }
    }

    #[test]
    fn malformed_and_truncated_headers_return_errors() {
        let h = ines();
        assert_eq!(parse(&h[..15], 16), Err(HeaderError::HeaderTooShort));
        let mut bad = h;
        bad[0] = 0;
        assert_eq!(parse(&bad, 16 + 16 * 1024), Err(HeaderError::InvalidMagic));
        let mut bad = h;
        bad[7] = 0x04;
        assert_eq!(parse(&bad, 16 + 16 * 1024), Err(HeaderError::InvalidFormat));
        let mut bad = nes2();
        bad[7] |= 1;
        assert_eq!(
            parse(&bad, 16 + 16 * 1024),
            Err(HeaderError::UnsupportedConsole)
        );
        let mut bad = nes2();
        bad[12] = 3;
        assert_eq!(
            parse(&bad, 16 + 16 * 1024),
            Err(HeaderError::UnsupportedTiming)
        );
        let mut bad = ines();
        bad[4] = 0;
        assert_eq!(parse(&bad, 16), Err(HeaderError::ZeroPrgRom));
        assert_eq!(
            parse(&h, 16 + 16 * 1024 - 1),
            Err(HeaderError::RomTruncated)
        );
        let mut chr_truncated = ines();
        chr_truncated[5] = 1;
        assert_eq!(
            parse(&chr_truncated, 16 + 16 * 1024 + 8 * 1024 - 1),
            Err(HeaderError::RomTruncated)
        );
        let mut bad = ines();
        bad[6] = 4; // trainer extends minimum image
        assert_eq!(parse(&bad, 16 + 16 * 1024), Err(HeaderError::RomTruncated));
    }

    #[test]
    fn arbitrary_mapper_metadata_is_preserved_for_api_validation() {
        let mut h = nes2();
        h[6] = 0x30;
        h[7] |= 0x50;
        h[8] = 0x0f;
        let parsed: CartridgeInfo = parse(&h, 16 + 16 * 1024).unwrap();
        assert_eq!(parsed.mapper, 0xf53);
        assert_eq!(parsed.submapper, 0);
    }
}
