// SPDX-License-Identifier: GPL-3.0-or-later

//! SPU XA-ADPCM and CDDA audio ring buffers and mixer (replaces
//! `plugins/dfsound/xa.c`).

use crate::decode_xa::XaDecode;
use crate::spu::adpcm::{GAUSS, ssat16};

pub const XA_BUF_LEN: usize = 44100;
pub const CDDA_BUF_LEN: usize = 16384;

pub const CTRL_CD: u16 = 0x0001;
pub const CTRL_CDREVERB: u16 = 0x0004;

pub struct CdAudio {
    pub xa_buf: alloc::boxed::Box<[u32; XA_BUF_LEN]>,
    pub xa_play: usize,
    pub xa_feed: usize,
    pub xa_repeat: u32,
    pub xa_last_val: u32,
    pub cdda_buf: alloc::boxed::Box<[u32; CDDA_BUF_LEN]>,
    pub cdda_play: usize,
    pub cdda_feed: usize,
    pub cd_clear_samples: i32,
    pub left_xa_vol: i32,
    pub right_xa_vol: i32,
    pub cdv_ll: u8,
    pub cdv_lr: u8,
    pub cdv_rl: u8,
    pub cdv_rr: u8,
    gauss_ptr: usize,
    gauss_window: [i32; 8],
}

impl CdAudio {
    pub fn new() -> Self {
        // SAFETY: zeroed u32 arrays are valid.
        let xa_buf = unsafe { alloc::boxed::Box::<[u32; XA_BUF_LEN]>::new_zeroed().assume_init() };
        let cdda_buf = unsafe { alloc::boxed::Box::<[u32; CDDA_BUF_LEN]>::new_zeroed().assume_init() };
        Self {
            xa_buf,
            xa_play: 0,
            xa_feed: 0,
            xa_repeat: 0,
            xa_last_val: 0,
            cdda_buf,
            cdda_play: 0,
            cdda_feed: 0,
            cd_clear_samples: 0,
            left_xa_vol: 0,
            right_xa_vol: 0,
            cdv_ll: 0,
            cdv_lr: 0,
            cdv_rl: 0,
            cdv_rr: 0,
            gauss_ptr: 0,
            gauss_window: [0; 8],
        }
    }

    pub fn feed_xa(&mut self, xap: &XaDecode, interp: i32) {
        self.xa_repeat = 3;
        if xap.freq <= 0 || xap.nsamples <= 0 {
            return;
        }
        let i_size = ((44100i64 * i64::from(xap.nsamples)) / i64::from(xap.freq)) as usize;
        if i_size == 0 {
            return;
        }
        let i_place = if self.xa_feed < self.xa_play {
            self.xa_play - self.xa_feed
        } else {
            (XA_BUF_LEN - self.xa_feed) + self.xa_play
        };
        if i_place == 0 {
            return;
        }

        let mut spos: i32 = 0x10000;
        let sinc: i32 = ((xap.nsamples as i64) << 16) as i32 / i_size as i32;
        let mut src_idx = 0usize;

        if xap.stereo != 0 {
            let mut l: u32 = 0;
            for _ in 0..i_size {
                if interp == 2 {
                    while spos >= 0x10000 {
                        let s0 = xap.pcm.get(src_idx * 2).copied().unwrap_or(0);
                        let s1 = xap.pcm.get(src_idx * 2 + 1).copied().unwrap_or(0);
                        src_idx += 1;
                        self.gauss_window[self.gauss_ptr] = i32::from(s0);
                        self.gauss_window[4 + self.gauss_ptr] = i32::from(s1);
                        self.gauss_ptr = (self.gauss_ptr + 1) & 3;
                        spos -= 0x10000;
                    }
                    let vl = ((spos >> 6) & !3) as usize;
                    let gp = self.gauss_ptr;
                    let wl = (i32::from(GAUSS[vl]) * self.gauss_window[gp]
                        + i32::from(GAUSS[vl + 1]) * self.gauss_window[(gp + 1) & 3]
                        + i32::from(GAUSS[vl + 2]) * self.gauss_window[(gp + 2) & 3]
                        + i32::from(GAUSS[vl + 3]) * self.gauss_window[(gp + 3) & 3])
                        >> 15;
                    let wr = (i32::from(GAUSS[vl]) * self.gauss_window[4 + gp]
                        + i32::from(GAUSS[vl + 1]) * self.gauss_window[4 + ((gp + 1) & 3)]
                        + i32::from(GAUSS[vl + 2]) * self.gauss_window[4 + ((gp + 2) & 3)]
                        + i32::from(GAUSS[vl + 3]) * self.gauss_window[4 + ((gp + 3) & 3)])
                        >> 15;
                    l = (wl as u16 as u32) | ((wr as u16 as u32) << 16);
                } else {
                    while spos >= 0x10000 {
                        let s0 = xap.pcm.get(src_idx * 2).copied().unwrap_or(0);
                        let s1 = xap.pcm.get(src_idx * 2 + 1).copied().unwrap_or(0);
                        src_idx += 1;
                        l = u32::from(s0 as u16) | (u32::from(s1 as u16) << 16);
                        spos -= 0x10000;
                    }
                }
                self.xa_buf[self.xa_feed] = l;
                self.xa_feed += 1;
                if self.xa_feed == XA_BUF_LEN {
                    self.xa_feed = 0;
                }
                if self.xa_feed == self.xa_play {
                    if self.xa_play != 0 {
                        self.xa_feed = self.xa_play - 1;
                    }
                    break;
                }
                spos += sinc;
            }
        } else {
            let mut s: i16 = 0;
            for _ in 0..i_size {
                let sample: u32 = if interp == 2 {
                    while spos >= 0x10000 {
                        s = xap.pcm.get(src_idx).copied().unwrap_or(0);
                        src_idx += 1;
                        self.gauss_window[self.gauss_ptr] = i32::from(s);
                        self.gauss_ptr = (self.gauss_ptr + 1) & 3;
                        spos -= 0x10000;
                    }
                    let vl = ((spos >> 6) & !3) as usize;
                    let gp = self.gauss_ptr;
                    let vr = (i32::from(GAUSS[vl]) * self.gauss_window[gp]
                        + i32::from(GAUSS[vl + 1]) * self.gauss_window[(gp + 1) & 3]
                        + i32::from(GAUSS[vl + 2]) * self.gauss_window[(gp + 2) & 3]
                        + i32::from(GAUSS[vl + 3]) * self.gauss_window[(gp + 3) & 3])
                        >> 15;
                    vr as u16 as u32
                } else {
                    while spos >= 0x10000 {
                        s = xap.pcm.get(src_idx).copied().unwrap_or(0);
                        src_idx += 1;
                        spos -= 0x10000;
                    }
                    u32::from(s as u16)
                };
                self.xa_buf[self.xa_feed] = sample | (sample << 16);
                self.xa_feed += 1;
                if self.xa_feed == XA_BUF_LEN {
                    self.xa_feed = 0;
                }
                if self.xa_feed == self.xa_play {
                    if self.xa_play != 0 {
                        self.xa_feed = self.xa_play - 1;
                    }
                    break;
                }
                spos += sinc;
            }
        }
    }

    pub fn feed_cdda(&mut self, pcm: &[u8]) {
        let words = pcm.len() / 4;
        let space = self.cdda_play.wrapping_sub(self.cdda_feed).wrapping_sub(1) & (CDDA_BUF_LEN - 1);
        if space < words {
            return;
        }
        for &chunk in pcm.as_chunks::<4>().0 {
            let w = u32::from_le_bytes(chunk);
            self.cdda_buf[self.cdda_feed] = w;
            self.cdda_feed = (self.cdda_feed + 1) & (CDDA_BUF_LEN - 1);
        }
    }

    fn skip_cd(&mut self, spu_mem: &mut [u8], ns_to: usize, decode_pos: usize) {
        let mut cursor = decode_pos;
        if self.xa_play != self.xa_feed {
            for _ in 0..ns_to {
                if self.xa_play != self.xa_feed {
                    self.xa_play += 1;
                    if self.xa_play == XA_BUF_LEN {
                        self.xa_play = 0;
                    }
                }
                let off = cursor * 2;
                spu_mem[off] = 0;
                spu_mem[off + 1] = 0;
                spu_mem[off + 0x400] = 0;
                spu_mem[off + 0x401] = 0;
                cursor = (cursor + 1) & 0x1ff;
            }
        } else if self.cdda_play != self.cdda_feed {
            for _ in 0..ns_to {
                if self.cdda_play != self.cdda_feed {
                    self.cdda_play = (self.cdda_play + 1) & (CDDA_BUF_LEN - 1);
                }
                let off = cursor * 2;
                spu_mem[off] = 0;
                spu_mem[off + 1] = 0;
                spu_mem[off + 0x400] = 0;
                spu_mem[off + 0x401] = 0;
                cursor = (cursor + 1) & 0x1ff;
            }
        }
        self.xa_last_val = 0;
    }

    pub fn mix_cd(
        &mut self,
        spu_mem: &mut [u8],
        spu_ctrl: u16,
        ssum_lr: &mut [i32],
        rvb: &mut [i32],
        ns_to: usize,
        decode_pos: usize,
    ) {
        if (self.cdv_ll | self.cdv_lr | self.cdv_rl | self.cdv_rr) == 0 {
            self.skip_cd(spu_mem, ns_to, decode_pos);
            return;
        }
        let vll = (self.left_xa_vol * i32::from(self.cdv_ll)) >> 7;
        let vrl = (self.left_xa_vol * i32::from(self.cdv_rl)) >> 7;
        let vlr = (self.right_xa_vol * i32::from(self.cdv_lr)) >> 7;
        let vrr = (self.right_xa_vol * i32::from(self.cdv_rr)) >> 7;
        let mut cursor = decode_pos & 0x1ff;
        let mut v = self.xa_last_val;
        let do_cd = (spu_ctrl & CTRL_CD) != 0;
        let do_rvb = (spu_ctrl & CTRL_CDREVERB) != 0;
        let cd_mem = &mut spu_mem[..0x800];

        if self.xa_play != self.xa_feed || self.xa_repeat > 0 {
            if self.xa_play == self.xa_feed {
                self.xa_repeat -= 1;
            }
            for ns in (0..ns_to * 2).step_by(2) {
                if self.xa_play != self.xa_feed {
                    v = self.xa_buf[self.xa_play];
                    self.xa_play += 1;
                    if self.xa_play == XA_BUF_LEN {
                        self.xa_play = 0;
                    }
                }
                let l1 = i32::from(v as i16);
                let r1 = i32::from((v >> 16) as i16);
                let l = ssat16((l1 * vll + r1 * vrl) >> 15);
                let r = ssat16((r1 * vrr + l1 * vlr) >> 15);
                if do_cd {
                    ssum_lr[ns] += l;
                    ssum_lr[ns + 1] += r;
                }
                if do_rvb {
                    rvb[ns] += l;
                    rvb[ns + 1] += r;
                }
                let off = cursor * 2;
                let lo = (v as u16).to_le_bytes();
                let hi = ((v >> 16) as u16).to_le_bytes();
                cd_mem[off] = lo[0];
                cd_mem[off + 1] = lo[1];
                cd_mem[off + 0x400] = hi[0];
                cd_mem[off + 0x401] = hi[1];
                cursor = (cursor + 1) & 0x1ff;
            }
            self.xa_last_val = v;
        } else if self.cdda_play != self.cdda_feed || ns_to < 8 {
            for ns in (0..ns_to * 2).step_by(2) {
                if self.cdda_play != self.cdda_feed {
                    v = self.cdda_buf[self.cdda_play];
                    self.cdda_play = (self.cdda_play + 1) & (CDDA_BUF_LEN - 1);
                }
                let l1 = i32::from(v as i16);
                let r1 = i32::from((v >> 16) as i16);
                let l = ssat16((l1 * vll + r1 * vrl) >> 15);
                let r = ssat16((r1 * vrr + l1 * vlr) >> 15);
                if do_cd {
                    ssum_lr[ns] += l;
                    ssum_lr[ns + 1] += r;
                }
                if do_rvb {
                    rvb[ns] += l;
                    rvb[ns + 1] += r;
                }
                let off = cursor * 2;
                let lo = (v as u16).to_le_bytes();
                let hi = ((v >> 16) as u16).to_le_bytes();
                cd_mem[off] = lo[0];
                cd_mem[off + 1] = lo[1];
                cd_mem[off + 0x400] = hi[0];
                cd_mem[off + 0x401] = hi[1];
                cursor = (cursor + 1) & 0x1ff;
            }
            self.xa_last_val = v;
        } else if self.cd_clear_samples > 0 {
            for _ in 0..ns_to {
                let off = cursor * 2;
                cd_mem[off] = 0;
                cd_mem[off + 1] = 0;
                cd_mem[off + 0x400] = 0;
                cd_mem[off + 0x401] = 0;
                cursor = (cursor + 1) & 0x1ff;
            }
            self.cd_clear_samples -= ns_to as i32;
            self.xa_last_val = 0;
        }
    }
}
