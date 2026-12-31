// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation CD-ROM XA ADPCM audio sector decoder (`decode_xa.h`).
//!
//! Replaces `core/libpcsxcore/decode_xa.c` with matching C ABI symbol
//! (`xa_decode_sector`).

/// Per-channel ADPCM filter state (`ADPCM_Decode_t` in `psemu_plugin_defs.h`).
#[repr(C)]
pub struct AdpcmDecode {
    pub y0: i32,
    pub y1: i32,
}

/// Decoded XA sector buffer (`xa_decode_t` in `psemu_plugin_defs.h`).
#[repr(C)]
pub struct XaDecode {
    pub freq: i32,
    pub nbits: i32,
    pub stereo: i32,
    pub nsamples: i32,
    pub left: AdpcmDecode,
    pub right: AdpcmDecode,
    pub pcm: [i16; 16384],
}

const SOUND_GROUPS: usize = 18;
const GROUP_BYTES: usize = 128;
const SUBHEADER_BYTES: usize = 8;
const SECTOR_DATA_BYTES: usize = SOUND_GROUPS * GROUP_BYTES;
const HEAD_TABLE: [usize; 4] = [0, 2, 8, 10];
const FILTER: [[i32; 2]; 4] = [[0, 0], [60, 0], [115, -52], [98, -55]];

#[inline(always)]
fn clamp_i16(v: i32) -> i16 {
    v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

#[inline]
fn decode_block_16(
    decp: &mut AdpcmDecode,
    filter_range: u8,
    block: &[u16; 7],
    dest: &mut [i16],
    inc: usize,
) {
    let filter_id = usize::from((filter_range >> 4) & 0x03);
    let range = u32::from(filter_range & 0x0f);
    let f0 = FILTER[filter_id][0];
    let f1 = FILTER[filter_id][1];
    let mut fy0 = decp.y0;
    let mut fy1 = decp.y1;
    let mut pos = 0usize;

    for &word in block {
        let y = u32::from(word);
        let mut x3 = i32::from((y & 0xf000) as i16) >> range;
        let mut x2 = i32::from(((y << 4) & 0xf000) as i16) >> range;
        let mut x1 = i32::from(((y << 8) & 0xf000) as i16) >> range;
        let mut x0 = i32::from(((y << 12) & 0xf000) as i16) >> range;

        x0 = x0.wrapping_add(f0.wrapping_mul(fy0).wrapping_add(f1.wrapping_mul(fy1)) >> 6);
        fy1 = fy0;
        fy0 = x0;
        x1 = x1.wrapping_add(f0.wrapping_mul(fy0).wrapping_add(f1.wrapping_mul(fy1)) >> 6);
        fy1 = fy0;
        fy0 = x1;
        x2 = x2.wrapping_add(f0.wrapping_mul(fy0).wrapping_add(f1.wrapping_mul(fy1)) >> 6);
        fy1 = fy0;
        fy0 = x2;
        x3 = x3.wrapping_add(f0.wrapping_mul(fy0).wrapping_add(f1.wrapping_mul(fy1)) >> 6);
        fy1 = fy0;
        fy0 = x3;

        for sample in [x0, x1, x2, x3] {
            if let Some(slot) = dest.get_mut(pos) {
                *slot = clamp_i16(sample);
            }
            pos += inc;
        }
    }

    decp.y0 = fy0;
    decp.y1 = fy1;
}

#[inline]
fn pack_level_a(sound_data: &[u8], unit: usize) -> [u16; 7] {
    let mut out = [0u16; 7];
    for (k, slot) in out.iter_mut().enumerate() {
        let base = unit + k * 8;
        let lo = u16::from(sound_data.get(base).copied().unwrap_or(0));
        let hi = u16::from(sound_data.get(base + 4).copied().unwrap_or(0));
        *slot = lo | (hi << 8);
    }
    out
}

#[inline]
fn pack_nibbles_lo(sound_data: &[u8], unit: usize) -> [u16; 7] {
    let mut out = [0u16; 7];
    for (k, slot) in out.iter_mut().enumerate() {
        let base = unit + k * 16;
        let b0 = u16::from(sound_data.get(base).copied().unwrap_or(0) & 0x0f);
        let b1 = u16::from(sound_data.get(base + 4).copied().unwrap_or(0) & 0x0f);
        let b2 = u16::from(sound_data.get(base + 8).copied().unwrap_or(0) & 0x0f);
        let b3 = u16::from(sound_data.get(base + 12).copied().unwrap_or(0) & 0x0f);
        *slot = b0 | (b1 << 4) | (b2 << 8) | (b3 << 12);
    }
    out
}

#[inline]
fn pack_nibbles_hi(sound_data: &[u8], unit: usize) -> [u16; 7] {
    let mut out = [0u16; 7];
    for (k, slot) in out.iter_mut().enumerate() {
        let base = unit + k * 16;
        let b0 = u16::from(sound_data.get(base).copied().unwrap_or(0) >> 4);
        let b1 = u16::from(sound_data.get(base + 4).copied().unwrap_or(0) >> 4);
        let b2 = u16::from(sound_data.get(base + 8).copied().unwrap_or(0) >> 4);
        let b3 = u16::from(sound_data.get(base + 12).copied().unwrap_or(0) >> 4);
        *slot = b0 | (b1 << 4) | (b2 << 8) | (b3 << 12);
    }
    out
}

fn decode_data(xdp: &mut XaDecode, src: &[u8; SECTOR_DATA_BYTES]) {
    let nbits = if xdp.nbits == 4 { 4 } else { 2 };
    let level_a = xdp.nbits == 8 && xdp.freq == 37800;
    let mut dest_pos = 0usize;

    for group in src.as_chunks::<GROUP_BYTES>().0 {
        let sound_data = &group[16..];
        for (i, &hdr_idx) in HEAD_TABLE.iter().take(nbits).enumerate() {
            let hdr0 = group[hdr_idx];
            let hdr1 = group[hdr_idx + 1];
            let (blk0, blk1) = if level_a {
                let b = pack_level_a(sound_data, i);
                (b, b)
            } else {
                (pack_nibbles_lo(sound_data, i), pack_nibbles_hi(sound_data, i))
            };

            if xdp.stereo != 0 {
                if let Some(dst) = xdp.pcm.get_mut(dest_pos..) {
                    decode_block_16(&mut xdp.left, hdr0, &blk0, dst, 2);
                }
                if let Some(dst) = xdp.pcm.get_mut(dest_pos + 1..) {
                    decode_block_16(&mut xdp.right, hdr1, &blk1, dst, 2);
                }
                dest_pos += 28 * 2;
            } else {
                if let Some(dst) = xdp.pcm.get_mut(dest_pos..) {
                    decode_block_16(&mut xdp.left, hdr0, &blk0, dst, 1);
                }
                dest_pos += 28;
                if let Some(dst) = xdp.pcm.get_mut(dest_pos..) {
                    decode_block_16(&mut xdp.left, hdr1, &blk1, dst, 1);
                }
                dest_pos += 28;
            }
        }
    }
}

/// Decode one Mode 2 Form 2 XA audio sector into `xdp.pcm`.
///
/// # Safety
/// `xdp` must point to a valid `XaDecode` and `sectorp` must point to at least
/// `8 + 18 * 128` (`2312`) readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xa_decode_sector(
    xdp: *mut XaDecode,
    sectorp: *const u8,
    is_first_sector: i32,
) -> i32 {
    if xdp.is_null() || sectorp.is_null() {
        return -1;
    }
    // SAFETY: Caller guarantees valid pointers to `XaDecode` and a 2312-byte XA sector.
    let xdp = unsafe { &mut *xdp };
    let sector = unsafe { core::slice::from_raw_parts(sectorp, SUBHEADER_BYTES + SECTOR_DATA_BYTES) };

    if is_first_sector != 0 {
        let coding = sector[3];
        xdp.freq = match (coding >> 2) & 3 {
            0 => 37800,
            1 => 18900,
            _ => 0,
        };
        xdp.nbits = match (coding >> 4) & 3 {
            0 => 4,
            1 => 8,
            _ => 0,
        };
        xdp.stereo = i32::from((coding & 3) == 1);

        if xdp.freq == 0 {
            return -1;
        }

        xdp.left = AdpcmDecode { y0: 0, y1: 0 };
        xdp.right = AdpcmDecode { y0: 0, y1: 0 };
        xdp.nsamples = if xdp.stereo == 1 {
            (SOUND_GROUPS * 28 * 4) as i32
        } else {
            (SOUND_GROUPS * 28 * 8) as i32
        };
    }

    let Ok(data): Result<&[u8; SECTOR_DATA_BYTES], _> = sector[SUBHEADER_BYTES..].try_into() else {
        return -1;
    };
    decode_data(xdp, data);
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::boxed::Box;

    fn zero_xa() -> Box<XaDecode> {
        Box::new(XaDecode {
            freq: 0,
            nbits: 0,
            stereo: 0,
            nsamples: 0,
            left: AdpcmDecode { y0: 0, y1: 0 },
            right: AdpcmDecode { y0: 0, y1: 0 },
            pcm: [0; 16384],
        })
    }

    #[test]
    fn rejects_invalid_frequency() {
        let mut xa = zero_xa();
        let mut sector = [0u8; SUBHEADER_BYTES + SECTOR_DATA_BYTES];
        sector[3] = 0b0000_1100; // freq code 3 -> invalid
        let rc = unsafe { xa_decode_sector(&mut *xa, sector.as_ptr(), 1) };
        assert_eq!(rc, -1);
    }

    #[test]
    fn decodes_stereo_4bit_sector() {
        let mut xa = zero_xa();
        let mut sector = [0u8; SUBHEADER_BYTES + SECTOR_DATA_BYTES];
        // stereo=1, freq=37800 (0), nbits=4 (0)
        sector[3] = 0x01;
        // Group 0: filter 0, range 0 on left (hdr 0) and right (hdr 1); first sample byte = 0x21
        // low nibble = 1 -> 0x1000 = 4096; high nibble = 2 -> 0x2000 = 8192
        sector[SUBHEADER_BYTES + 16] = 0x21;
        let rc = unsafe { xa_decode_sector(&mut *xa, sector.as_ptr(), 1) };
        assert_eq!(rc, 0);
        assert_eq!(xa.freq, 37800);
        assert_eq!(xa.nbits, 4);
        assert_eq!(xa.stereo, 1);
        assert_eq!(xa.nsamples, 18 * 28 * 4);
        assert_eq!(xa.pcm[0], 4096);
        assert_eq!(xa.pcm[1], 8192);
    }

    #[test]
    fn decodes_mono_with_iir_filter_and_saturation() {
        let mut xa = zero_xa();
        let mut sector = [0u8; SUBHEADER_BYTES + SECTOR_DATA_BYTES];
        // mono=0, freq=18900 (1 << 2), nbits=4 (0)
        sector[3] = 0x04;
        // Group 0, hdr 0: filter 1 (f0=60, f1=0), range 0 -> 0x10
        sector[SUBHEADER_BYTES] = 0x10;
        // Fill first 4 sample slots with +7 (0x7000 = 28672) to trigger positive saturation
        for k in 0..4 {
            sector[SUBHEADER_BYTES + 16 + k * 4] = 0x07;
        }
        let rc = unsafe { xa_decode_sector(&mut *xa, sector.as_ptr(), 1) };
        assert_eq!(rc, 0);
        assert_eq!(xa.freq, 18900);
        assert_eq!(xa.nsamples, 18 * 28 * 8);
        assert_eq!(xa.pcm[0], 28672);
        assert_eq!(xa.pcm[1], i16::MAX);
    }
}
