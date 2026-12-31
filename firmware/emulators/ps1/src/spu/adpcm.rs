// SPDX-License-Identifier: GPL-3.0-or-later

//! SPU ADPCM decoder, sample interpolators, LFSR noise generator, and Gaussian
//! interpolation table (replaces `gauss_i.h` and the ADPCM/noise helpers in
//! `plugins/dfsound/spu.c`).

/// 4 old samples + 28 decoded samples for one ADPCM block.
#[derive(Clone, Copy)]
pub struct SampleBuf {
    pub buf: [i16; 32],
}

impl SampleBuf {
    pub const fn new() -> Self {
        Self { buf: [0; 32] }
    }

    #[inline(always)]
    pub fn clear_tail(&mut self) {
        self.buf[4 + 23..4 + 28].fill(0);
    }
}

#[inline(always)]
pub fn ssat16(v: i32) -> i32 {
    v.clamp(-32768, 32767)
}

/// Half of Mednafen's 256×4 interleaved PSX Gaussian table (second half is the
/// exact reverse of every 4-element row).
const GAUSS_HALF: [[i16; 4]; 128] = [
    [0x12c7, 0x59b3, 0x1307, -1], [0x1288, 0x59b2, 0x1347, -1],
    [0x1249, 0x59b0, 0x1388, -1], [0x120b, 0x59ad, 0x13c9, -1],
    [0x11cd, 0x59a9, 0x140b, -1], [0x118f, 0x59a4, 0x144d, -1],
    [0x1153, 0x599e, 0x1490, -1], [0x1116, 0x5997, 0x14d4, -1],
    [0x10db, 0x598f, 0x1517, -1], [0x109f, 0x5986, 0x155c, -1],
    [0x1065, 0x597c, 0x15a0, -1], [0x102a, 0x5971, 0x15e6, -1],
    [0x0ff1, 0x5965, 0x162c, -1], [0x0fb7, 0x5958, 0x1672, -1],
    [0x0f7f, 0x5949, 0x16b9, -1], [0x0f46, 0x593a, 0x1700, -1],
    [0x0f0f, 0x592a, 0x1747, 0x0000], [0x0ed7, 0x5919, 0x1790, 0x0000],
    [0x0ea1, 0x5907, 0x17d8, 0x0000], [0x0e6b, 0x58f4, 0x1821, 0x0000],
    [0x0e35, 0x58e0, 0x186b, 0x0000], [0x0e00, 0x58cb, 0x18b5, 0x0000],
    [0x0dcb, 0x58b5, 0x1900, 0x0000], [0x0d97, 0x589e, 0x194b, 0x0001],
    [0x0d63, 0x5886, 0x1996, 0x0001], [0x0d30, 0x586d, 0x19e2, 0x0001],
    [0x0cfd, 0x5853, 0x1a2e, 0x0001], [0x0ccb, 0x5838, 0x1a7b, 0x0002],
    [0x0c99, 0x581c, 0x1ac8, 0x0002], [0x0c68, 0x57ff, 0x1b16, 0x0002],
    [0x0c38, 0x57e2, 0x1b64, 0x0003], [0x0c07, 0x57c3, 0x1bb3, 0x0003],
    [0x0bd8, 0x57a3, 0x1c02, 0x0003], [0x0ba9, 0x5782, 0x1c51, 0x0004],
    [0x0b7a, 0x5761, 0x1ca1, 0x0004], [0x0b4c, 0x573e, 0x1cf1, 0x0005],
    [0x0b1e, 0x571b, 0x1d42, 0x0005], [0x0af1, 0x56f6, 0x1d93, 0x0006],
    [0x0ac4, 0x56d1, 0x1de5, 0x0007], [0x0a98, 0x56ab, 0x1e37, 0x0007],
    [0x0a6c, 0x5684, 0x1e89, 0x0008], [0x0a40, 0x565b, 0x1edc, 0x0009],
    [0x0a16, 0x5632, 0x1f2f, 0x0009], [0x09eb, 0x5609, 0x1f82, 0x000a],
    [0x09c1, 0x55de, 0x1fd6, 0x000b], [0x0998, 0x55b2, 0x202a, 0x000c],
    [0x096f, 0x5585, 0x207f, 0x000d], [0x0946, 0x5558, 0x20d4, 0x000e],
    [0x091e, 0x5529, 0x2129, 0x000f], [0x08f7, 0x54fa, 0x217f, 0x0010],
    [0x08d0, 0x54ca, 0x21d5, 0x0011], [0x08a9, 0x5499, 0x222c, 0x0012],
    [0x0883, 0x5467, 0x2282, 0x0013], [0x085d, 0x5434, 0x22da, 0x0015],
    [0x0838, 0x5401, 0x2331, 0x0016], [0x0813, 0x53cc, 0x2389, 0x0018],
    [0x07ef, 0x5397, 0x23e1, 0x0019], [0x07cb, 0x5361, 0x2439, 0x001b],
    [0x07a7, 0x532a, 0x2492, 0x001c], [0x0784, 0x52f3, 0x24eb, 0x001e],
    [0x0762, 0x52ba, 0x2545, 0x0020], [0x0740, 0x5281, 0x259e, 0x0021],
    [0x071e, 0x5247, 0x25f8, 0x0023], [0x06fd, 0x520c, 0x2653, 0x0025],
    [0x06dc, 0x51d0, 0x26ad, 0x0027], [0x06bb, 0x5194, 0x2708, 0x0029],
    [0x069b, 0x5156, 0x2763, 0x002c], [0x067c, 0x5118, 0x27be, 0x002e],
    [0x065c, 0x50da, 0x281a, 0x0030], [0x063e, 0x509a, 0x2876, 0x0033],
    [0x061f, 0x505a, 0x28d2, 0x0035], [0x0601, 0x5019, 0x292e, 0x0038],
    [0x05e4, 0x4fd7, 0x298b, 0x003a], [0x05c7, 0x4f95, 0x29e7, 0x003d],
    [0x05aa, 0x4f52, 0x2a44, 0x0040], [0x058e, 0x4f0e, 0x2aa1, 0x0043],
    [0x0572, 0x4ec9, 0x2aff, 0x0046], [0x0556, 0x4e84, 0x2b5c, 0x0049],
    [0x053b, 0x4e3e, 0x2bba, 0x004d], [0x0520, 0x4df7, 0x2c18, 0x0050],
    [0x0506, 0x4db0, 0x2c76, 0x0054], [0x04ec, 0x4d68, 0x2cd4, 0x0057],
    [0x04d2, 0x4d20, 0x2d33, 0x005b], [0x04b9, 0x4cd7, 0x2d91, 0x005f],
    [0x04a0, 0x4c8d, 0x2df0, 0x0063], [0x0488, 0x4c42, 0x2e4f, 0x0067],
    [0x0470, 0x4bf7, 0x2eae, 0x006b], [0x0458, 0x4bac, 0x2f0d, 0x006f],
    [0x0441, 0x4b5f, 0x2f6c, 0x0074], [0x042a, 0x4b13, 0x2fcc, 0x0078],
    [0x0413, 0x4ac5, 0x302b, 0x007d], [0x03fc, 0x4a77, 0x308b, 0x0082],
    [0x03e7, 0x4a29, 0x30ea, 0x0087], [0x03d1, 0x49d9, 0x314a, 0x008c],
    [0x03bc, 0x498a, 0x31aa, 0x0091], [0x03a7, 0x493a, 0x3209, 0x0096],
    [0x0392, 0x48e9, 0x3269, 0x009c], [0x037e, 0x4898, 0x32c9, 0x00a1],
    [0x036a, 0x4846, 0x3329, 0x00a7], [0x0356, 0x47f4, 0x3389, 0x00ad],
    [0x0343, 0x47a1, 0x33e9, 0x00b3], [0x0330, 0x474e, 0x3449, 0x00ba],
    [0x031d, 0x46fa, 0x34a9, 0x00c0], [0x030b, 0x46a6, 0x3509, 0x00c7],
    [0x02f9, 0x4651, 0x3569, 0x00cd], [0x02e7, 0x45fc, 0x35c9, 0x00d4],
    [0x02d6, 0x45a6, 0x3629, 0x00db], [0x02c4, 0x4550, 0x3689, 0x00e3],
    [0x02b4, 0x44fa, 0x36e8, 0x00ea], [0x02a3, 0x44a3, 0x3748, 0x00f2],
    [0x0293, 0x444c, 0x37a8, 0x00fa], [0x0283, 0x43f4, 0x3807, 0x0101],
    [0x0273, 0x439c, 0x3867, 0x010a], [0x0264, 0x4344, 0x38c6, 0x0112],
    [0x0255, 0x42eb, 0x3926, 0x011b], [0x0246, 0x4292, 0x3985, 0x0123],
    [0x0237, 0x4239, 0x39e4, 0x012c], [0x0229, 0x41df, 0x3a43, 0x0135],
    [0x021b, 0x4185, 0x3aa2, 0x013f], [0x020d, 0x412a, 0x3b00, 0x0148],
    [0x0200, 0x40d0, 0x3b5f, 0x0152], [0x01f2, 0x4074, 0x3bbd, 0x015c],
    [0x01e5, 0x4019, 0x3c1b, 0x0166], [0x01d9, 0x3fbd, 0x3c79, 0x0171],
    [0x01cc, 0x3f62, 0x3cd7, 0x017b], [0x01c0, 0x3f05, 0x3d35, 0x0186],
    [0x01b4, 0x3ea9, 0x3d92, 0x0191], [0x01a8, 0x3e4c, 0x3def, 0x019c],
];

const fn build_gauss() -> [i16; 1024] {
    let mut out = [0i16; 1024];
    let mut i = 0;
    while i < 128 {
        let row = GAUSS_HALF[i];
        out[i * 4] = row[0];
        out[i * 4 + 1] = row[1];
        out[i * 4 + 2] = row[2];
        out[i * 4 + 3] = row[3];
        let j = 255 - i;
        out[j * 4] = row[3];
        out[j * 4 + 1] = row[2];
        out[j * 4 + 2] = row[1];
        out[j * 4 + 3] = row[0];
        i += 1;
    }
    out
}

pub static GAUSS: [i16; 1024] = build_gauss();

const ADPCM_FILTER: [[i32; 2]; 16] = [
    [0, 0], [60, 0], [115, -52], [98, -55], [122, -60],
    [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0],
];

/// Decode 14 bytes (28 4-bit ADPCM samples) into `dest[0..28]`.
pub fn decode_block_data(dest: &mut [i16; 28], src: &[u8; 14], predict_nr: usize, shift_factor: u32) {
    let f0 = ADPCM_FILTER[predict_nr & 15][0];
    let f1 = ADPCM_FILTER[predict_nr & 15][1];
    let mut s1 = i32::from(dest[27]);
    let mut s2 = i32::from(dest[26]);

    for (pair, &d) in dest.as_chunks_mut::<2>().0.iter_mut().zip(src) {
        let s_lo = i32::from(((u16::from(d) & 0x0f) << 12) as i16);
        let fa = ssat16((s_lo >> shift_factor) + ((s1 * f0) >> 6) + ((s2 * f1) >> 6));
        s2 = s1;
        s1 = fa;
        pair[0] = fa as i16;

        let s_hi = i32::from(((u16::from(d) & 0xf0) << 8) as i16);
        let fa = ssat16((s_hi >> shift_factor) + ((s1 * f0) >> 6) + ((s2 * f1) >> 6));
        s2 = s1;
        s1 = fa;
        pair[1] = fa as i16;
    }
}

#[inline(always)]
pub fn fmod_change_frequency(pitch: i32, ns: usize, fmod_buf: &mut [i32]) -> i32 {
    let p = i32::from(pitch as i16);
    let p = (((32768 + fmod_buf[ns]).wrapping_mul(p)) >> 15) & 0xffff;
    fmod_buf[ns] = 0;
    p.min(0x3fff) << 4
}

#[inline(always)]
fn interp_gauss(buf: &[i16; 32], sbpos: usize, spos: i32) -> i32 {
    let vl = ((spos >> 6) & 0x3fc) as usize;
    let vr = i32::from(GAUSS[vl]) * i32::from(buf[sbpos.wrapping_sub(4) & 31])
        + i32::from(GAUSS[vl + 1]) * i32::from(buf[sbpos.wrapping_sub(3) & 31])
        + i32::from(GAUSS[vl + 2]) * i32::from(buf[sbpos.wrapping_sub(2) & 31])
        + i32::from(GAUSS[vl + 3]) * i32::from(buf[sbpos.wrapping_sub(1) & 31]);
    vr >> 15
}

#[inline(always)]
fn interp_cubic(buf: &[i16; 32], sbpos: usize, spos: i32) -> i32 {
    let xd = (spos >> 1) + 1;
    let g0 = i32::from(buf[sbpos - 4]);
    let g1 = i32::from(buf[sbpos - 3]);
    let g2 = i32::from(buf[sbpos - 2]);
    let g3 = i32::from(buf[sbpos - 1]);
    let mut fa = g3 - 3 * g2 + 3 * g1 - g0;
    fa = (fa.wrapping_mul((xd - (2 << 15)) / 6)) >> 15;
    fa += g2 - g1 - g1 + g0;
    fa = (fa.wrapping_mul((xd - (1 << 15)) >> 1)) >> 15;
    fa += g1 - g0;
    fa = (fa.wrapping_mul(xd)) >> 15;
    fa + g0
}

#[inline(never)]
pub fn do_samples_nointerp<F: FnMut(&mut SampleBuf) -> bool>(
    dst: &mut [i32],
    ns_to: usize,
    sb: &mut SampleBuf,
    sinc: i32,
    spos_p: &mut i32,
    sbpos_p: &mut i32,
    mut decode_f: F,
) -> usize {
    let mut sbpos = (*sbpos_p + 4) as usize;
    let mut spos = *spos_p;
    let mut ret = ns_to;
    let mut fa = i32::from(unsafe { *sb.buf.as_ptr().add(sbpos & 31) });
    let dst_ptr = dst.as_mut_ptr();

    for ns in 0..ns_to {
        unsafe { *dst_ptr.add(ns) = fa };
        spos += sinc;
        if spos < 0x10000 {
            continue;
        }
        sbpos += (spos >> 16) as usize;
        spos &= 0xffff;
        if sbpos >= 32 {
            sbpos -= 28;
            if decode_f(sb) && ns < ret {
                ret = ns;
            }
        }
        fa = i32::from(unsafe { *sb.buf.as_ptr().add(sbpos & 31) });
    }
    *spos_p = spos;
    *sbpos_p = (sbpos - 4) as i32;
    ret
}

#[inline(never)]
pub fn do_samples_simple<F: FnMut(&mut SampleBuf) -> bool>(
    dst: &mut [i32],
    ns_to: usize,
    sb: &mut SampleBuf,
    sinc: i32,
    spos_p: &mut i32,
    sbpos_p: &mut i32,
    mut decode_f: F,
) -> usize {
    let mut sbpos = (*sbpos_p + 4) as usize;
    let mut spos = *spos_p;
    let mut ret = ns_to;
    let mut sa = (i32::from(sb.buf[sbpos - 2]) as u32) << 16;
    let mut sd = (i32::from(sb.buf[sbpos - 1]) - i32::from(sb.buf[sbpos - 2])) as u32;
    let mut acc = sa.wrapping_add(sd.wrapping_mul(spos as u32));
    let mut step = sd.wrapping_mul(sinc as u32);

    for (ns, slot) in dst[..ns_to].iter_mut().enumerate() {
        *slot = (acc as i32) >> 16;
        spos += sinc;
        acc = acc.wrapping_add(step);
        if spos < 0x10000 {
            continue;
        }
        sbpos += (spos >> 16) as usize;
        spos &= 0xffff;
        if sbpos >= 32 {
            sbpos -= 28;
            if decode_f(sb) && ns < ret {
                ret = ns;
            }
        }
        sa = (i32::from(sb.buf[sbpos - 2]) as u32) << 16;
        sd = (i32::from(sb.buf[sbpos - 1]) - i32::from(sb.buf[sbpos - 2])) as u32;
        acc = sa.wrapping_add(sd.wrapping_mul(spos as u32));
        step = sd.wrapping_mul(sinc as u32);
    }
    *spos_p = spos;
    *sbpos_p = (sbpos - 4) as i32;
    ret
}

#[inline(never)]
pub fn do_samples_gauss<F: FnMut(&mut SampleBuf) -> bool>(
    dst: &mut [i32],
    ns_to: usize,
    sb: &mut SampleBuf,
    sinc: i32,
    spos_p: &mut i32,
    sbpos_p: &mut i32,
    mut decode_f: F,
) -> usize {
    let mut sbpos = (*sbpos_p + 4) as usize;
    let mut spos = *spos_p;
    let mut ret = ns_to;
    for (ns, slot) in dst[..ns_to].iter_mut().enumerate() {
        *slot = interp_gauss(&sb.buf, sbpos, spos);
        spos += sinc;
        if spos < 0x10000 {
            continue;
        }
        sbpos += (spos >> 16) as usize;
        spos &= 0xffff;
        if sbpos >= 32 {
            sbpos -= 28;
            if decode_f(sb) && ns < ret {
                ret = ns;
            }
        }
    }
    *spos_p = spos;
    *sbpos_p = (sbpos - 4) as i32;
    ret
}

#[inline(never)]
pub fn do_samples_cubic<F: FnMut(&mut SampleBuf) -> bool>(
    dst: &mut [i32],
    ns_to: usize,
    sb: &mut SampleBuf,
    sinc: i32,
    spos_p: &mut i32,
    sbpos_p: &mut i32,
    mut decode_f: F,
) -> usize {
    let mut sbpos = (*sbpos_p + 4) as usize;
    let mut spos = *spos_p;
    let mut ret = ns_to;
    for (ns, slot) in dst[..ns_to].iter_mut().enumerate() {
        *slot = interp_cubic(&sb.buf, sbpos, spos);
        spos += sinc;
        if spos < 0x10000 {
            continue;
        }
        sbpos += (spos >> 16) as usize;
        spos &= 0xffff;
        if sbpos >= 32 {
            sbpos -= 28;
            if decode_f(sb) && ns < ret {
                ret = ns;
            }
        }
    }
    *spos_p = spos;
    *sbpos_p = (sbpos - 4) as i32;
    ret
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn do_samples_fmod<F: FnMut(&mut SampleBuf) -> bool>(
    dst: &mut [i32],
    ns_to: usize,
    sb: &mut SampleBuf,
    raw_pitch: i32,
    fmod_buf: &mut [i32],
    spos_p: &mut i32,
    sbpos_p: &mut i32,
    mut decode_f: F,
) -> usize {
    let mut sbpos = (*sbpos_p + 4) as usize;
    let mut spos = *spos_p;
    let mut ret = ns_to;
    for (ns, slot) in dst[..ns_to].iter_mut().enumerate() {
        *slot = interp_gauss(&sb.buf, sbpos, spos);
        let sinc = fmod_change_frequency(raw_pitch, ns, fmod_buf);
        spos += sinc;
        if spos < 0x10000 {
            continue;
        }
        sbpos += (spos >> 16) as usize;
        spos &= 0xffff;
        if sbpos >= 32 {
            sbpos -= 28;
            if decode_f(sb) && ns < ret {
                ret = ns;
            }
        }
    }
    *spos_p = spos;
    *sbpos_p = (sbpos - 4) as i32;
    ret
}

pub fn do_lfsr_samples(
    dst: &mut [i32],
    ns_to: usize,
    ctrl: u16,
    noise_count: &mut u32,
    noise_val: &mut u32,
) {
    let mut counter = *noise_count;
    let mut val = *noise_val;
    let level = 0x8000u32 >> ((ctrl >> 10) & 0x0f);

    for slot in &mut dst[..ns_to] {
        counter = counter.wrapping_add(2);
        if counter >= level {
            counter -= level;
            let shift = (val >> 10) & 0x1f;
            let bit = ((0x6969_6969u32 >> shift) & 1) ^ ((val >> 15) & 1);
            val = (val << 1) | bit;
        }
        *slot = i32::from(val as i16);
    }
    *noise_count = counter;
    *noise_val = val;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauss_table_symmetry() {
        assert_eq!(GAUSS[0], 0x12c7);
        assert_eq!(GAUSS[1020], -1);
        assert_eq!(GAUSS[1021], 0x1307);
        assert_eq!(GAUSS[1023], 0x12c7);
    }

    #[test]
    fn adpcm_decode_silence_and_impulse() {
        let mut dest = [0i16; 28];
        let mut src = [0u8; 14];
        src[0] = 0x21; // lo=1 -> 0x1000 >> 0 = 4096, hi=2 -> 0x2000 >> 0 = 8192
        decode_block_data(&mut dest, &src, 0, 0);
        assert_eq!(dest[0], 4096);
        assert_eq!(dest[1], 8192);
        assert_eq!(dest[2], 0);
    }
}
