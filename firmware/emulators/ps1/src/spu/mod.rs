// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation SPU (Sound Processing Unit) emulation (`plugins/dfsound/spu.h`).
//!
//! Replaces `plugins/dfsound/{spu,registers,dma,adsr,reverb,xa,freeze,out,nullsnd}.c`
//! with a heap-allocated (PSRAM on ESP32-P4) Rust implementation exporting all
//! matching C ABI symbols.

mod adpcm;
mod adsr;
mod reverb;
mod xa;

use alloc::boxed::Box;
use core::cell::UnsafeCell;
use core::ffi::{c_long, c_ulong, c_void};
use core::ptr;

use crate::decode_xa::XaDecode;
use adpcm::{
    SampleBuf, decode_block_data, do_lfsr_samples, do_samples_cubic, do_samples_fmod,
    do_samples_gauss, do_samples_nointerp, do_samples_simple, ssat16,
};
use adsr::{AdsrInfo, AdsrState, mix_adsr};
use reverb::ReverbInfo;
use xa::CdAudio;

const MAXCHAN: usize = 24;
const NSSIZE: usize = (44100 / 50 + 32) & !1;
const SPU_RAM_BYTES: usize = 512 * 1024;
const OUT_BUF_SAMPLES: usize = 16384; // 32 KiB of i16
const IRQ_NEAR_BLOCKS: usize = 32;

// SPU control / status bits
const CTRL_IRQ: u16 = 0x0040;
const CTRL_REVERB: u16 = 0x0080;
const CTRL_MUTE: u16 = 0x4000;
const CTRL_ON: u16 = 0x8000;
const STAT_IRQ: u16 = 0x0040;

// SPU register offsets (low 12 bits)
const H_SPU_MVOL_L: usize = 0x0d80;
const H_SPU_MVOL_R: usize = 0x0d82;
const H_SPU_RVOL_L: usize = 0x0d84;
const H_SPU_RVOL_R: usize = 0x0d86;
const H_SPU_ON1: usize = 0x0d88;
const H_SPU_ON2: usize = 0x0d8a;
const H_SPU_OFF1: usize = 0x0d8c;
const H_SPU_OFF2: usize = 0x0d8e;
const H_FMOD1: usize = 0x0d90;
const H_FMOD2: usize = 0x0d92;
const H_NOISE1: usize = 0x0d94;
const H_NOISE2: usize = 0x0d96;
const H_RVBON1: usize = 0x0d98;
const H_RVBON2: usize = 0x0d9a;
const H_SPU_REVERB_ADDR: usize = 0x0da2;
const H_SPU_IRQ_ADDR: usize = 0x0da4;
const H_SPU_ADDR: usize = 0x0da6;
const H_SPU_DATA: usize = 0x0da8;
const H_SPU_CTRL: usize = 0x0daa;
const H_SPU_STAT: usize = 0x0dae;
const H_CD_LEFT: usize = 0x0db0;
const H_CD_RIGHT: usize = 0x0db2;
const H_SPU_CMVOL_L: usize = 0x0db8;
const H_SPU_CMVOL_R: usize = 0x0dba;
const H_REVERB: usize = 0x0dc0;

#[repr(C)]
pub struct SpuConfig {
    pub i_volume: i32,
    pub i_xa_pitch: i32,
    pub i_use_reverb: i32,
    pub i_use_interpolation: i32,
    pub i_tempo: i32,
    pub i_use_thread: i32,
}

#[unsafe(no_mangle)]
pub static mut spu_config: SpuConfig = SpuConfig {
    i_volume: 768,
    i_xa_pitch: 0,
    i_use_reverb: 0,
    i_use_interpolation: 0,
    i_tempo: 0,
    i_use_thread: 0,
};

unsafe extern "C" {
    fn ps1_host_sound(samples: *const c_void, bytes: i32);
    #[cfg(target_os = "none")]
    fn kameno_cycles() -> u32;
    #[cfg(target_os = "none")]
    fn kameno_spu_end(start: u32);
}

#[derive(Clone, Copy)]
struct SpuChan {
    sb_pos: i32,
    spos: i32,
    sinc: i32,
    sinc_inv: u32,
    curr: usize,
    loop_addr: usize,
    reverb: bool,
    rvb_active: bool,
    noise: bool,
    fmod: u8,
    prev_flags: u8,
    ignore_loop: bool,
    starting: bool,
    vol_l: i32,
    vol_r: i32,
    adsr: AdsrInfo,
    raw_pitch: i32,
}

impl SpuChan {
    const fn new() -> Self {
        Self {
            sb_pos: 0,
            spos: 0,
            sinc: 0,
            sinc_inv: 0,
            curr: 0,
            loop_addr: 0,
            reverb: false,
            rvb_active: false,
            noise: false,
            fmod: 0,
            prev_flags: 0,
            ignore_loop: false,
            starting: false,
            vol_l: 0,
            vol_r: 0,
            adsr: AdsrInfo::new(),
            raw_pitch: 0,
        }
    }
}

struct Spu {
    spu_ctrl: u16,
    spu_stat: u16,
    spu_addr: u32,
    cycles_played: u32,
    cycles_dma_end: u32,
    decode_pos: usize,
    decode_dirty_ch: u32,
    is_open: bool,
    noise_val: u32,
    noise_count: u32,
    new_channel: u32,
    channels_audible: u32,
    channel_dead: u32,
    last_keyon_cycles: u32,
    irq_addr: usize,
    interpolation: i32,
    irq_cb: Option<unsafe extern "C" fn(i32)>,
    schedule_cb: Option<unsafe extern "C" fn(u32)>,
    ram: Box<[u8; SPU_RAM_BYTES + 16]>,
    chans: [SpuChan; MAXCHAN],
    sb: [SampleBuf; MAXCHAN],
    rvb: ReverbInfo,
    reg_area: [u16; 0x400],
    out_buf: Box<[i16; OUT_BUF_SAMPLES]>,
    out_pos: usize,
    ssum_lr: Box<[i32; NSSIZE * 2]>,
    rvb_buf: Box<[i32; NSSIZE * 2]>,
    chan_buf: Box<[i32; NSSIZE]>,
    fmod_buf: Box<[i32; NSSIZE]>,
    cd: CdAudio,
}

struct SyncSpu(UnsafeCell<Option<Box<Spu>>>);
// SAFETY: SPU is only accessed on the PS1 core thread.
unsafe impl Sync for SyncSpu {}

static SPU: SyncSpu = SyncSpu(UnsafeCell::new(None));

#[inline(always)]
unsafe fn get_spu() -> Option<&'static mut Spu> {
    unsafe { (*SPU.0.get()).as_deref_mut() }
}

const IGNORE_DUPE: [u32; 16] = [
    0x7f7f_7f7f, 0x7f7f_7f7f, 0x7f7f_7f7f, 0x7f7f_7f7f,
    0x7f7f_7f7f, 0x7f7f_7f7f, 0xff05_ff0f, 0xffff_ffff,
    0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff,
    0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff,
];

impl Spu {
    fn new_boxed() -> Box<Self> {
        // SAFETY: zeroed primitive arrays are valid.
        let mut ram = unsafe { Box::<[u8; SPU_RAM_BYTES + 16]>::new_zeroed().assume_init() };
        // Guard block for runaway channels: End + Mute.
        ram[SPU_RAM_BYTES + 1] = 1;
        let out_buf = unsafe { Box::<[i16; OUT_BUF_SAMPLES]>::new_zeroed().assume_init() };
        let ssum_lr = unsafe { Box::<[i32; NSSIZE * 2]>::new_zeroed().assume_init() };
        let rvb_buf = unsafe { Box::<[i32; NSSIZE * 2]>::new_zeroed().assume_init() };
        let chan_buf = unsafe { Box::<[i32; NSSIZE]>::new_zeroed().assume_init() };
        let fmod_buf = unsafe { Box::<[i32; NSSIZE]>::new_zeroed().assume_init() };

        Box::new(Self {
            spu_ctrl: 0,
            spu_stat: 0,
            spu_addr: 0,
            cycles_played: 0,
            cycles_dma_end: 0,
            decode_pos: 0,
            decode_dirty_ch: 0,
            is_open: false,
            noise_val: 0,
            noise_count: 0,
            new_channel: 0,
            channels_audible: 0,
            channel_dead: 0,
            last_keyon_cycles: 0,
            irq_addr: 0,
            interpolation: 0,
            irq_cb: None,
            schedule_cb: None,
            ram,
            chans: [SpuChan::new(); MAXCHAN],
            sb: [SampleBuf::new(); MAXCHAN],
            rvb: ReverbInfo::new(),
            reg_area: [0; 0x400],
            out_buf,
            out_pos: 0,
            ssum_lr,
            rvb_buf,
            chan_buf,
            fmod_buf,
            cd: CdAudio::new(),
        })
    }

    #[inline(always)]
    fn reg_get(&self, offset: usize) -> u16 {
        self.reg_area[(offset - 0xc00) >> 1]
    }

    #[inline(always)]
    fn reg_get_ch(&self, ch: usize, offset: usize) -> u16 {
        self.reg_area[((ch << 4) | offset) >> 1]
    }

    fn do_irq(&mut self, cycles_after: i32) {
        if (self.spu_stat & STAT_IRQ) == 0 {
            self.spu_stat |= STAT_IRQ;
            if let Some(cb) = self.irq_cb {
                unsafe { cb(cycles_after) };
            }
        }
    }

    #[inline(always)]
    fn check_irq(&mut self, pos: usize) -> bool {
        if (self.spu_ctrl & (CTRL_ON | CTRL_IRQ)) == (CTRL_ON | CTRL_IRQ) && pos == self.irq_addr {
            self.do_irq(0);
            true
        } else {
            false
        }
    }

    fn check_irq_io(&mut self, addr: u32) {
        let irq_addr = u32::from(self.reg_get(H_SPU_IRQ_ADDR)) << 3;
        if (self.spu_ctrl & (CTRL_ON | CTRL_IRQ)) == (CTRL_ON | CTRL_IRQ) && addr == irq_addr {
            self.do_irq(0);
        }
    }

    fn do_irq_io(&mut self, cycles_after: i32) {
        if (self.spu_ctrl & (CTRL_ON | CTRL_IRQ)) == (CTRL_ON | CTRL_IRQ) {
            self.do_irq(cycles_after);
        }
    }

    fn start_sound(&mut self, ch: usize) {
        let start = (usize::from(self.reg_get_ch(ch, 6) & !1)) << 3;
        let use_rvb = unsafe { spu_config.i_use_reverb != 0 };
        let ctrl_rvb = (self.spu_ctrl & CTRL_REVERB) != 0;
        let c = &mut self.chans[ch];
        c.adsr.start();
        c.rvb_active = c.reverb && ctrl_rvb && use_rvb;
        c.prev_flags = 2;
        c.sb_pos = 27;
        c.spos = 0;
        c.starting = true;
        c.curr = start;
        self.new_channel &= !(1u32 << ch);
        self.channel_dead &= !(1u32 << ch);
        self.channels_audible |= 1u32 << ch;
        self.sb[ch].clear_tail();
    }

    fn decode_block_ch(
        ram: &[u8; SPU_RAM_BYTES + 16],
        chan: &mut SpuChan,
        sb: &mut SampleBuf,
        irq_enabled: bool,
        irq_addr: usize,
        irq_hit: &mut bool,
    ) -> bool {
        let mut start = chan.curr;
        let mut ret = start < 0x1000;
        if (chan.prev_flags & 1) != 0 {
            if (chan.prev_flags & 2) == 0 {
                ret = true;
            }
            start = chan.loop_addr;
        }
        if irq_enabled && start == irq_addr {
            *irq_hit = true;
        }
        let b0 = ram[start];
        let shift_factor = u32::from(b0 & 0x0f);
        let predict_nr = usize::from(b0 >> 4);
        let flags = ram[start + 1];

        sb.buf.copy_within(28..32, 0);
        let src: &[u8; 14] = (&ram[start + 2..start + 16]).try_into().unwrap();
        let dest: &mut [i16; 28] = (&mut sb.buf[4..32]).try_into().unwrap();
        decode_block_data(dest, src, predict_nr, shift_factor);

        if (flags & 4) != 0 && !chan.ignore_loop {
            chan.loop_addr = start;
        }
        chan.curr = (start + 16).min(SPU_RAM_BYTES);
        chan.prev_flags = flags;
        chan.starting = false;
        ret
    }

    fn skip_block(&mut self, ch: usize) -> bool {
        let mut start = self.chans[ch].curr;
        let mut ret = false;
        if (self.chans[ch].prev_flags & 1) != 0 {
            if (self.chans[ch].prev_flags & 2) == 0 {
                ret = true;
            }
            start = self.chans[ch].loop_addr;
        }
        self.check_irq(start);
        let flags = self.ram[start + 1];
        if (flags & 4) != 0 && !self.chans[ch].ignore_loop {
            self.chans[ch].loop_addr = start;
        }
        self.chans[ch].curr = (start + 16).min(SPU_RAM_BYTES);
        self.chans[ch].prev_flags = flags;
        self.chans[ch].starting = false;
        ret
    }

    fn do_samples_skip(&mut self, ch: usize, ns_to: usize) -> usize {
        let mut spos = self.chans[ch].spos + (self.chans[ch].sb_pos << 16);
        let sinc = self.chans[ch].sinc;
        let mut ret = ns_to;
        for ns in 0..ns_to {
            spos += sinc;
            while spos >= 28 * 0x10000 {
                if self.skip_block(ch) && ns < ret {
                    ret = ns;
                }
                spos -= 28 * 0x10000;
            }
        }
        self.chans[ch].sb_pos = spos >> 16;
        self.chans[ch].spos = spos & 0xffff;
        ret
    }

    fn do_silent_chans(&mut self, ns_to: usize, silentch: u32) {
        let mut mask = silentch & 0x00ff_ffff;
        let mut ch = 0usize;
        while mask != 0 {
            if (mask & 1) != 0
                && (self.channel_dead & (1u32 << ch)) == 0
                && (self.chans[ch].curr <= self.irq_addr
                    || self.chans[ch].loop_addr <= self.irq_addr)
            {
                let mut spos = self.chans[ch].spos + (self.chans[ch].sb_pos << 16);
                self.chans[ch].sb_pos = 0;
                spos = spos.wrapping_add(self.chans[ch].sinc.wrapping_mul(ns_to as i32));
                while spos >= 28 * 0x10000 {
                    let start = self.chans[ch].curr;
                    self.skip_block(ch);
                    if start == self.chans[ch].curr || start < 0x1000 {
                        self.channel_dead |= 1u32 << ch;
                        spos = 0;
                        break;
                    }
                    spos -= 28 * 0x10000;
                }
                self.chans[ch].spos = spos;
            }
            ch += 1;
            mask >>= 1;
        }
    }

    fn do_channels(&mut self, ns_to: usize) {
        let do_rvb = self.rvb.start_addr != 0 && unsafe { spu_config.i_use_reverb != 0 };
        if do_rvb {
            self.rvb_buf[..ns_to * 2].fill(0);
        }

        let mut mask = self.new_channel & 0x00ff_ffff;
        let mut ch = 0usize;
        while mask != 0 {
            if (mask & 1) != 0 {
                self.start_sound(ch);
            }
            ch += 1;
            mask >>= 1;
        }

        let irq_enabled = (self.spu_ctrl & (CTRL_ON | CTRL_IRQ)) == (CTRL_ON | CTRL_IRQ);
        let irq_addr = self.irq_addr;
        let mut rvb_mixed = false;
        let mut mask = self.channels_audible & 0x00ff_ffff;
        let mut ch = 0usize;

        while mask != 0 {
            if (mask & 1) != 0 {
                let mut irq_hit = false;
                let adsr = self.chans[ch].adsr;
                let const_sustain = !self.chans[ch].starting
                    && !self.chans[ch].noise
                    && self.chans[ch].fmod == 0
                    && self.interpolation == 0
                    && ch != 1
                    && ch != 3
                    && adsr.state == AdsrState::Sustain
                    && (adsr.sustain_rate == 0x7f
                        || (adsr.sustain_increase && adsr.envelope_vol >= 0x7fff));
                if const_sustain {
                    let vol = adsr.envelope_vol;
                    let lv = if vol >= 0x7ff0 {
                        self.chans[ch].vol_l
                    } else {
                        (self.chans[ch].vol_l.wrapping_mul(vol)) >> 15
                    };
                    let rv = if vol >= 0x7ff0 {
                        self.chans[ch].vol_r
                    } else {
                        (self.chans[ch].vol_r.wrapping_mul(vol)) >> 15
                    };
                    let sinc = self.chans[ch].sinc;
                    let mut spos = self.chans[ch].spos;
                    let mut sbpos = (self.chans[ch].sb_pos + 4) as usize;
                    let ram = &*self.ram;
                    let chan = &mut self.chans[ch];
                    let sb = &mut self.sb[ch];
                    let muted = (self.spu_ctrl & CTRL_MUTE) == 0 || (lv | rv) == 0;
                    let mut stopped = false;
                    if muted {
                        for _ in 0..ns_to {
                            spos += sinc;
                            if spos < 0x10000 {
                                continue;
                            }
                            sbpos += (spos >> 16) as usize;
                            spos &= 0xffff;
                            if sbpos >= 32 {
                                sbpos -= 28;
                                if Self::decode_block_ch(ram, chan, sb, irq_enabled, irq_addr, &mut irq_hit) {
                                    stopped = true;
                                    break;
                                }
                            }
                        }
                    } else {
                        let dst_ptr = if chan.rvb_active && do_rvb {
                            rvb_mixed = true;
                            self.rvb_buf.as_mut_ptr()
                        } else {
                            self.ssum_lr.as_mut_ptr()
                        };
                        let mut fa = i32::from(unsafe { *sb.buf.as_ptr().add(sbpos & 31) });
                        let mut add_l = fa.wrapping_mul(lv) >> 14;
                        let mut add_r = fa.wrapping_mul(rv) >> 14;
                        let mut d = dst_ptr;
                        for _ in 0..ns_to {
                            unsafe {
                                *d += add_l;
                                *d.add(1) += add_r;
                                d = d.add(2);
                            }
                            spos += sinc;
                            if spos < 0x10000 {
                                continue;
                            }
                            sbpos += (spos >> 16) as usize;
                            spos &= 0xffff;
                            if sbpos >= 32 {
                                sbpos -= 28;
                                if Self::decode_block_ch(ram, chan, sb, irq_enabled, irq_addr, &mut irq_hit) {
                                    stopped = true;
                                    break;
                                }
                            }
                            fa = i32::from(unsafe { *sb.buf.as_ptr().add(sbpos & 31) });
                            add_l = fa.wrapping_mul(lv) >> 14;
                            add_r = fa.wrapping_mul(rv) >> 14;
                        }
                    }
                    self.chans[ch].spos = spos;
                    self.chans[ch].sb_pos = (sbpos - 4) as i32;
                    if stopped {
                        self.channels_audible &= !(1u32 << ch);
                        self.chans[ch].adsr.state = AdsrState::Release;
                        self.chans[ch].adsr.envelope_vol = 0;
                    }
                    if irq_hit {
                        self.do_irq(0);
                    }
                    ch += 1;
                    mask >>= 1;
                    continue;
                }
                let mut d = if self.chans[ch].noise {
                    let r = self.do_samples_skip(ch, ns_to);
                    do_lfsr_samples(
                        &mut *self.chan_buf,
                        ns_to,
                        self.spu_ctrl,
                        &mut self.noise_count,
                        &mut self.noise_val,
                    );
                    r
                } else {
                    let fmod = self.chans[ch].fmod;
                    let sinc = self.chans[ch].sinc;
                    let raw_pitch = self.chans[ch].raw_pitch;
                    let mut spos = self.chans[ch].spos;
                    let mut sbpos = self.chans[ch].sb_pos;
                    let ram = &*self.ram;
                    let chan = &mut self.chans[ch];
                    let sb = &mut self.sb[ch];
                    let decode = |s: &mut SampleBuf| {
                        Self::decode_block_ch(ram, chan, s, irq_enabled, irq_addr, &mut irq_hit)
                    };
                    let interp = if fmod > 1 { 2 } else { self.interpolation };
                    let r = if fmod == 1 {
                        do_samples_fmod(
                            &mut *self.chan_buf,
                            ns_to,
                            sb,
                            raw_pitch,
                            &mut *self.fmod_buf,
                            &mut spos,
                            &mut sbpos,
                            decode,
                        )
                    } else {
                        match interp {
                            0 => do_samples_nointerp(&mut *self.chan_buf, ns_to, sb, sinc, &mut spos, &mut sbpos, decode),
                            1 => do_samples_simple(&mut *self.chan_buf, ns_to, sb, sinc, &mut spos, &mut sbpos, decode),
                            3 => do_samples_cubic(&mut *self.chan_buf, ns_to, sb, sinc, &mut spos, &mut sbpos, decode),
                            _ => do_samples_gauss(&mut *self.chan_buf, ns_to, sb, sinc, &mut spos, &mut sbpos, decode),
                        }
                    };
                    self.chans[ch].spos = spos;
                    self.chans[ch].sb_pos = sbpos;
                    r
                };
                if irq_hit {
                    self.do_irq(0);
                }

                if !self.chans[ch].starting {
                    d = mix_adsr(&mut *self.chan_buf, &mut self.chans[ch].adsr, d);
                    if d < ns_to {
                        self.channels_audible &= !(1u32 << ch);
                        self.chans[ch].adsr.state = AdsrState::Release;
                        self.chans[ch].adsr.envelope_vol = 0;
                        self.chan_buf[d..ns_to].fill(0);
                    }
                }

                if ch == 1 || ch == 3 {
                    let base = 0x800 + (ch / 2) * 0x400;
                    for (cursor, &s) in (self.decode_pos..).zip(self.chan_buf[..ns_to].iter()) {
                        let off = base + (cursor & 0x1ff) * 2;
                        let b = (s as i16).to_le_bytes();
                        self.ram[off] = b[0];
                        self.ram[off + 1] = b[1];
                    }
                    self.decode_dirty_ch |= 1u32 << ch;
                }

                if self.chans[ch].fmod == 2 {
                    self.fmod_buf[..ns_to].copy_from_slice(&self.chan_buf[..ns_to]);
                }

                let lv = self.chans[ch].vol_l;
                let rv = self.chans[ch].vol_r;
                if (self.spu_ctrl & CTRL_MUTE) != 0 && (lv | rv) != 0 {
                    let dst_ptr = if self.chans[ch].rvb_active && do_rvb {
                        rvb_mixed = true;
                        self.rvb_buf.as_mut_ptr()
                    } else {
                        self.ssum_lr.as_mut_ptr()
                    };
                    let src_ptr = self.chan_buf.as_ptr();
                    // SAFETY: ns_to <= NSSIZE, dst has >= 2*NSSIZE elements, src has >= NSSIZE.
                    unsafe {
                        let mut i = 0usize;
                        let mut d = dst_ptr;
                        while i + 4 <= ns_to {
                            let s0 = *src_ptr.add(i);
                            let s1 = *src_ptr.add(i + 1);
                            let s2 = *src_ptr.add(i + 2);
                            let s3 = *src_ptr.add(i + 3);
                            *d += s0.wrapping_mul(lv) >> 14;
                            *d.add(1) += s0.wrapping_mul(rv) >> 14;
                            *d.add(2) += s1.wrapping_mul(lv) >> 14;
                            *d.add(3) += s1.wrapping_mul(rv) >> 14;
                            *d.add(4) += s2.wrapping_mul(lv) >> 14;
                            *d.add(5) += s2.wrapping_mul(rv) >> 14;
                            *d.add(6) += s3.wrapping_mul(lv) >> 14;
                            *d.add(7) += s3.wrapping_mul(rv) >> 14;
                            d = d.add(8);
                            i += 4;
                        }
                        while i < ns_to {
                            let s = *src_ptr.add(i);
                            *d += s.wrapping_mul(lv) >> 14;
                            *d.add(1) += s.wrapping_mul(rv) >> 14;
                            d = d.add(2);
                            i += 1;
                        }
                    }
                }
            }
            ch += 1;
            mask >>= 1;
        }

        if rvb_mixed {
            let count = ns_to * 2;
            let dst = self.ssum_lr.as_mut_ptr();
            let src = self.rvb_buf.as_ptr();
            // SAFETY: count <= 2*NSSIZE.
            unsafe {
                let mut i = 0usize;
                while i + 4 <= count {
                    *dst.add(i) += *src.add(i);
                    *dst.add(i + 1) += *src.add(i + 1);
                    *dst.add(i + 2) += *src.add(i + 2);
                    *dst.add(i + 3) += *src.add(i + 3);
                    i += 4;
                }
                while i < count {
                    *dst.add(i) += *src.add(i);
                    i += 1;
                }
            }
        }

        self.cd.mix_cd(
            &mut *self.ram,
            self.spu_ctrl,
            &mut *self.ssum_lr,
            &mut *self.rvb_buf,
            ns_to,
            self.decode_pos,
        );

        if self.rvb.start_addr != 0 {
            if do_rvb {
                self.rvb.run(
                    &mut *self.ram,
                    self.spu_ctrl,
                    &mut *self.ssum_lr,
                    &*self.rvb_buf,
                    ns_to,
                    self.rvb.curr_addr,
                );
            }
            self.rvb.curr_addr += (ns_to / 2) as i32;
            while self.rvb.curr_addr >= 0x40000 {
                self.rvb.curr_addr -= 0x40000 - self.rvb.start_addr;
            }
        }
    }

    fn do_samples_finish(&mut self, ns_to: usize, silentch: u32) {
        if (silentch & self.decode_dirty_ch & (1 << 1)) != 0 {
            self.ram[0x800..0xc00].fill(0);
            self.decode_dirty_ch &= !(1 << 1);
        }
        if (silentch & self.decode_dirty_ch & (1 << 3)) != 0 {
            self.ram[0xc00..0x1000].fill(0);
            self.decode_dirty_ch &= !(1 << 3);
        }

        let ivol = unsafe { spu_config.i_volume };
        let vol_l = (((i32::from(self.reg_get(H_SPU_CMVOL_L)) << 16) >> 17) * ivol) >> 10;
        let vol_r = (((i32::from(self.reg_get(H_SPU_CMVOL_R)) << 16) >> 17) * ivol) >> 10;

        let count = ns_to * 2;
        if self.out_pos + count > OUT_BUF_SAMPLES {
            self.flush_audio();
        }
        let out = &mut self.out_buf[self.out_pos..self.out_pos + count];
        if (vol_l | vol_r) == 0 {
            out.fill(0);
            self.ssum_lr[..count].fill(0);
        } else {
            let out_ptr = out.as_mut_ptr();
            let sum_ptr = self.ssum_lr.as_mut_ptr();
            // SAFETY: count == ns_to * 2 <= out.len() and <= ssum_lr.len().
            unsafe {
                let mut i = 0usize;
                while i + 4 <= count {
                    *out_ptr.add(i) = ssat16((*sum_ptr.add(i)).wrapping_mul(vol_l) >> 14) as i16;
                    *out_ptr.add(i + 1) =
                        ssat16((*sum_ptr.add(i + 1)).wrapping_mul(vol_r) >> 14) as i16;
                    *out_ptr.add(i + 2) =
                        ssat16((*sum_ptr.add(i + 2)).wrapping_mul(vol_l) >> 14) as i16;
                    *out_ptr.add(i + 3) =
                        ssat16((*sum_ptr.add(i + 3)).wrapping_mul(vol_r) >> 14) as i16;
                    *sum_ptr.add(i) = 0;
                    *sum_ptr.add(i + 1) = 0;
                    *sum_ptr.add(i + 2) = 0;
                    *sum_ptr.add(i + 3) = 0;
                    i += 4;
                }
                while i + 2 <= count {
                    *out_ptr.add(i) = ssat16((*sum_ptr.add(i)).wrapping_mul(vol_l) >> 14) as i16;
                    *out_ptr.add(i + 1) =
                        ssat16((*sum_ptr.add(i + 1)).wrapping_mul(vol_r) >> 14) as i16;
                    *sum_ptr.add(i) = 0;
                    *sum_ptr.add(i + 1) = 0;
                    i += 2;
                }
            }
        }
        self.out_pos += count;
    }

    fn flush_audio(&mut self) {
        if self.out_pos > 0 {
            let bytes = (self.out_pos * 2) as i32;
            unsafe { ps1_host_sound(self.out_buf.as_ptr().cast(), bytes) };
            self.out_pos = 0;
        }
    }

    fn do_samples(&mut self, cycles_to: u32) {
        let cycle_diff = cycles_to.wrapping_sub(self.cycles_played) as i32;
        if !(-2 * 1_048_576..=2 * 1_048_576).contains(&cycle_diff) {
            self.cycles_played = cycles_to;
            return;
        }
        let silentch = !(self.channels_audible | self.new_channel) & 0x00ff_ffff;
        if cycle_diff < 2 * 768 {
            return;
        }
        let ns_to = (((cycle_diff / 768 + 1) & !1) as usize).min(NSSIZE);

        if (self.spu_ctrl & CTRL_IRQ) != 0 && self.irq_addr < 0x1000 {
            let irq_pos = (self.irq_addr / 2) & 0x1ff;
            let left = irq_pos.wrapping_sub(self.decode_pos) & 0x1ff;
            if left > 0 && left <= ns_to {
                self.do_irq(0);
            }
        }
        if self.cycles_dma_end == 0 || (self.cycles_dma_end.wrapping_sub(cycles_to) as i32) < 0 {
            self.cycles_dma_end = 0;
            self.check_irq_io(self.spu_addr);
        }

        if self.rvb.dirty {
            self.rvb.prep(&self.reg_area);
        }
        self.interpolation = unsafe { spu_config.i_use_interpolation };

        #[cfg(target_os = "none")]
        let start = unsafe { kameno_cycles() };
        self.do_channels(ns_to);
        self.do_samples_finish(ns_to, silentch);
        #[cfg(target_os = "none")]
        unsafe {
            kameno_spu_end(start);
        }

        if (self.spu_ctrl & CTRL_IRQ) != 0 {
            self.do_silent_chans(ns_to, silentch);
        }

        self.cycles_played = self.cycles_played.wrapping_add((ns_to as u32) * 768);
        self.decode_pos = (self.decode_pos + ns_to) & 0x1ff;
        self.spu_stat = (self.spu_stat & !0x800) | (((self.decode_pos as u16) << 3) & 0x800);
    }

    #[inline(always)]
    fn do_samples_if_needed(&mut self, cycles: u32, force: bool, min_samples: i32) {
        if force || (cycles.wrapping_sub(self.cycles_played) as i32) >= min_samples * 768 {
            self.do_samples(cycles);
        }
    }

    fn schedule_next_irq(&mut self) {
        let Some(sched_cb) = self.schedule_cb else {
            return;
        };
        let mut upd_samples: u32 = 44100 / 50;
        for ch in 0..MAXCHAN {
            if (self.channel_dead & (1u32 << ch)) != 0 {
                continue;
            }
            let c = &mut self.chans[ch];
            if self.irq_addr.wrapping_sub(c.curr) > IRQ_NEAR_BLOCKS * 16
                && self.irq_addr.wrapping_sub(c.loop_addr) > IRQ_NEAR_BLOCKS * 16
            {
                continue;
            }
            if c.sinc == 0 {
                continue;
            }
            let mut block = if (c.prev_flags & 1) != 0 { c.loop_addr } else { c.curr };
            let mut pos = c.spos + ((28 - c.sb_pos) << 16);
            let end = c.spos + (upd_samples as i32).wrapping_mul(c.sinc);
            while pos < end {
                if block == self.irq_addr {
                    break;
                }
                let flags = self.ram[block + 1];
                block = (block + 16).min(SPU_RAM_BYTES);
                if (flags & 1) != 0 {
                    block = c.loop_addr;
                }
                pos += 28 << 16;
            }
            if pos < end {
                if c.sinc_inv == 0 {
                    c.sinc_inv = (0x8000_0000u32 / (c.sinc as u32)) << 1;
                }
                let rel = (pos - c.spos) as u64;
                upd_samples = ((rel * u64::from(c.sinc_inv)) >> 32) as u32 + 1;
            }
        }
        if self.irq_addr < 0x1000 {
            let irq_pos = (self.irq_addr / 2) & 0x1ff;
            let left = (irq_pos.wrapping_sub(self.decode_pos) & 0x1ff) as u32;
            if left > 0 && left < upd_samples {
                upd_samples = left;
            }
        }
        if upd_samples < 44100 / 50 {
            unsafe { sched_cb(upd_samples * 768) };
        }
    }

    fn set_volume(vol_raw: u16) -> i32 {
        let mut vol = i32::from(vol_raw as i16);
        if (vol & 0x8000) != 0 {
            let s_inc = if (vol & 0x2000) != 0 { -1 } else { 1 };
            if (vol & 0x1000) != 0 {
                vol ^= 0xffff;
            }
            vol = ((vol & 0x7f) + 1) / 2;
            vol += vol / (2 * s_inc);
            vol *= 128;
        } else if (vol & 0x4000) != 0 {
            vol = 0x3fff - (vol & 0x3fff);
        }
        vol & 0x3fff
    }
}

// --- Public C ABI (`plugins/dfsound/spu.h`) ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUinit() -> c_long {
    let mut spu = Spu::new_boxed();
    if unsafe { spu_config.i_volume } == 0 {
        unsafe { spu_config.i_volume = 768 };
    }
    spu.out_pos = 0;
    unsafe { *SPU.0.get() = Some(spu) };
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUopen() -> c_long {
    if let Some(spu) = unsafe { get_spu() } {
        spu.is_open = true;
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUclose() -> c_long {
    if let Some(spu) = unsafe { get_spu() } {
        spu.is_open = false;
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUshutdown() -> c_long {
    unsafe { *SPU.0.get() = None };
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn SPUconfigure() {}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUregisterCallback(cb: Option<unsafe extern "C" fn(i32)>) {
    if let Some(spu) = unsafe { get_spu() } {
        spu.irq_cb = cb;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUregisterScheduleCb(cb: Option<unsafe extern "C" fn(u32)>) {
    if let Some(spu) = unsafe { get_spu() } {
        spu.schedule_cb = cb;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUreadDMAMem(pus_psx_mem: *mut u16, i_size: i32, cycles: u32) {
    let Some(spu) = (unsafe { get_spu() }) else { return };
    let mut addr = spu.spu_addr;
    let irq_addr = u32::from(spu.reg_get(H_SPU_IRQ_ADDR)) << 3;
    spu.do_samples_if_needed(cycles, true, 2);
    let irq_after = irq_addr.wrapping_sub(addr) & 0x7_ffff;
    let count = i_size.max(0) as usize;
    for i in 0..count {
        let lo = spu.ram[addr as usize];
        let hi = spu.ram[addr as usize + 1];
        unsafe { *pus_psx_mem.add(i) = u16::from_le_bytes([lo, hi]) };
        addr = (addr + 2) & 0x7_fffe;
    }
    if (spu.spu_ctrl & CTRL_IRQ) != 0 && irq_after < (count as u32) * 2 {
        spu.do_irq_io(irq_after as i32);
    }
    spu.spu_addr = addr;
    spu.cycles_dma_end = cycles.wrapping_add((i_size as u32).wrapping_mul(20)) | 1;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUwriteDMAMem(pus_psx_mem: *mut u16, i_size: i32, cycles: u32) {
    let Some(spu) = (unsafe { get_spu() }) else { return };
    let mut addr = spu.spu_addr;
    let irq_addr = u32::from(spu.reg_get(H_SPU_IRQ_ADDR)) << 3;
    let count = i_size.max(0) as usize;
    spu.do_samples_if_needed(cycles.wrapping_add((count as u32) * 8), true, 2);
    let irq_after = irq_addr.wrapping_sub(addr) & 0x7_ffff;

    if (addr as usize) + count * 2 < SPU_RAM_BYTES {
        unsafe {
            ptr::copy_nonoverlapping(
                pus_psx_mem.cast::<u8>(),
                spu.ram.as_mut_ptr().add(addr as usize),
                count * 2,
            );
        }
        addr += (count * 2) as u32;
    } else {
        for i in 0..count {
            let b = unsafe { *pus_psx_mem.add(i) }.to_le_bytes();
            spu.ram[addr as usize] = b[0];
            spu.ram[addr as usize + 1] = b[1];
            addr = (addr + 2) & 0x7_fffe;
        }
    }

    if (spu.spu_ctrl & CTRL_IRQ) != 0 && irq_after < (count as u32) * 2 {
        spu.do_irq_io((irq_after * 4) as i32);
    }

    for c in &mut spu.chans {
        if c.adsr.state == AdsrState::Release && c.adsr.envelope_vol == 0 {
            continue;
        }
        let ediff = (addr as usize).wrapping_sub(c.curr);
        if ediff <= 0x20 {
            c.curr = (c.curr + ediff).min(SPU_RAM_BYTES);
            break;
        }
    }
    spu.spu_addr = addr;
    spu.cycles_dma_end = cycles.wrapping_add((i_size as u32).wrapping_mul(20)) | 1;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUwriteRegister(reg: c_ulong, mut val: u16, cycles: u32) {
    let Some(spu) = (unsafe { get_spu() }) else { return };
    let r = (reg as usize) & 0xffe;
    let rofs = (r - 0xc00) >> 1;
    let changed = spu.reg_area[rofs] != val;
    spu.reg_area[rofs] = val;

    if !changed && (IGNORE_DUPE[rofs >> 5] & (1u32 << (rofs & 0x1f))) != 0 {
        return;
    }
    if val == 0 && (r & 0xff8) == 0xd88 {
        return;
    }

    spu.do_samples_if_needed(cycles, false, 16);

    if (0x0c00..0x0d80).contains(&r) {
        let ch = (r >> 4) - 0xc0;
        match r & 0x0f {
            0 => spu.chans[ch].vol_l = Spu::set_volume(val),
            2 => spu.chans[ch].vol_r = Spu::set_volume(val),
            4 => {
                let np = i32::from(val.min(0x3fff));
                spu.chans[ch].raw_pitch = np;
                spu.chans[ch].sinc = np << 4;
                spu.chans[ch].sinc_inv = 0;
                if (spu.spu_ctrl & CTRL_IRQ) != 0 {
                    spu.schedule_next_irq();
                }
            }
            8 => {
                let a = &mut spu.chans[ch].adsr;
                a.attack_mode_exp = (val & 0x8000) != 0;
                a.attack_rate = ((val >> 8) & 0x7f) as u8;
                a.decay_rate = ((val >> 4) & 0x0f) as u8;
                a.sustain_level = (val & 0x0f) as u8;
            }
            10 => {
                let a = &mut spu.chans[ch].adsr;
                a.sustain_mode_exp = (val & 0x8000) != 0;
                a.sustain_increase = (val & 0x4000) == 0;
                a.sustain_rate = ((val >> 6) & 0x7f) as u8;
                a.release_mode_exp = (val & 0x0020) != 0;
                a.release_rate = (val & 0x1f) as u8;
            }
            14 => {
                spu.chans[ch].loop_addr = usize::from(val & !1) << 3;
                spu.chans[ch].ignore_loop = true;
                if (spu.spu_ctrl & CTRL_IRQ) != 0 {
                    spu.schedule_next_irq();
                }
            }
            _ => {}
        }
        return;
    } else if (0x0e00..0x0e60).contains(&r) {
        let ch = (r >> 2) & 0x1f;
        if ch < MAXCHAN {
            let v = i32::from(val as i16) >> 1;
            if (r & 2) == 0 {
                spu.chans[ch].vol_l = v;
            } else {
                spu.chans[ch].vol_r = v;
            }
        }
    }

    match r {
        H_SPU_ADDR => spu.spu_addr = u32::from(val) << 3,
        H_SPU_DATA => {
            let b = val.to_le_bytes();
            spu.ram[spu.spu_addr as usize] = b[0];
            spu.ram[spu.spu_addr as usize + 1] = b[1];
            spu.spu_addr = (spu.spu_addr + 2) & 0x7_fffe;
            spu.check_irq_io(spu.spu_addr);
        }
        H_SPU_CTRL => {
            spu.spu_stat = (spu.spu_stat & !0xbf) | (val & 0x3f) | ((val << 2) & 0x80);
            spu.spu_stat &= !STAT_IRQ | val;
            let was_irq = (spu.spu_ctrl & CTRL_IRQ) != 0;
            spu.spu_ctrl = val;
            if !was_irq && (val & CTRL_IRQ) != 0 {
                spu.schedule_next_irq();
            }
        }
        H_SPU_REVERB_ADDR => spu.rvb.dirty = true,
        H_SPU_IRQ_ADDR => {
            spu.irq_addr = (usize::from(val) << 3) & !0xf;
            if (spu.spu_ctrl & CTRL_IRQ) != 0 {
                spu.schedule_next_irq();
            }
        }
        H_SPU_RVOL_L => spu.rvb.vol_left = i32::from(val as i16),
        H_SPU_RVOL_R => spu.rvb.vol_right = i32::from(val as i16),
        H_SPU_MVOL_L | H_SPU_MVOL_R => {
            let ofs = (r + (H_SPU_CMVOL_L - H_SPU_MVOL_L) - 0xc00) >> 1;
            if (val & 0x8000) != 0 {
                let was_neg = (spu.reg_area[ofs] >> 14) & 1;
                let dec = (val >> 13) & 1;
                let inv = (val >> 12) & 1;
                spu.reg_area[ofs] = if (was_neg ^ dec ^ inv) != 0 { 0x7fff } else { 0 };
            } else {
                spu.reg_area[ofs] = val << 1;
            }
        }
        H_SPU_ON1 => {
            spu.last_keyon_cycles = cycles;
            spu.do_samples_if_needed(cycles, false, 2);
            for ch in 0..16 {
                if ((val >> ch) & 1) != 0 && spu.reg_get_ch(ch, 6) != 0 {
                    spu.chans[ch].ignore_loop = false;
                    spu.chans[ch].starting = true;
                    spu.new_channel |= 1u32 << ch;
                }
            }
        }
        H_SPU_ON2 => {
            spu.last_keyon_cycles = cycles;
            spu.do_samples_if_needed(cycles, false, 2);
            for ch in 16..24 {
                if ((val >> (ch - 16)) & 1) != 0 && spu.reg_get_ch(ch, 6) != 0 {
                    spu.chans[ch].ignore_loop = false;
                    spu.chans[ch].starting = true;
                    spu.new_channel |= 1u32 << ch;
                }
            }
        }
        H_SPU_OFF1 => {
            if cycles.wrapping_sub(spu.last_keyon_cycles) < 786 {
                val &= !spu.reg_get(H_SPU_ON1);
            }
            spu.do_samples_if_needed(cycles, false, 2);
            for ch in 0..16 {
                if ((val >> ch) & 1) != 0 {
                    spu.chans[ch].adsr.state = AdsrState::Release;
                    spu.chans[ch].adsr.step_counter = 0;
                    spu.new_channel &= !(1u32 << ch);
                }
            }
        }
        H_SPU_OFF2 => {
            if cycles.wrapping_sub(spu.last_keyon_cycles) < 786 {
                val &= !spu.reg_get(H_SPU_ON2);
            }
            spu.do_samples_if_needed(cycles, false, 2);
            for ch in 16..24 {
                if ((val >> (ch - 16)) & 1) != 0 {
                    spu.chans[ch].adsr.state = AdsrState::Release;
                    spu.chans[ch].adsr.step_counter = 0;
                    spu.new_channel &= !(1u32 << ch);
                }
            }
        }
        H_CD_LEFT => spu.cd.left_xa_vol = i32::from(val as i16),
        H_CD_RIGHT => spu.cd.right_xa_vol = i32::from(val as i16),
        H_FMOD1 | H_FMOD2 => {
            let (start, end) = if r == H_FMOD1 { (0, 16) } else { (16, 24) };
            for ch in start..end {
                if ((val >> (ch - start)) & 1) != 0 {
                    if ch > 0 {
                        spu.chans[ch].fmod = 1;
                        spu.chans[ch - 1].fmod = 2;
                    }
                } else {
                    spu.chans[ch].fmod = 0;
                    if ch > 0 && spu.chans[ch - 1].fmod == 2 {
                        spu.chans[ch - 1].fmod = 0;
                    }
                }
            }
        }
        H_NOISE1 | H_NOISE2 => {
            let (start, end) = if r == H_NOISE1 { (0, 16) } else { (16, 24) };
            for (bit, ch) in spu.chans[start..end].iter_mut().enumerate() {
                ch.noise = ((val >> bit) & 1) != 0;
            }
        }
        H_RVBON1 | H_RVBON2 => {
            let (start, end) = if r == H_RVBON1 { (0, 16) } else { (16, 24) };
            for (bit, ch) in spu.chans[start..end].iter_mut().enumerate() {
                ch.reverb = ((val >> bit) & 1) != 0;
            }
        }
        0x0dc4 => spu.rvb.v_iir = i32::from(val as i16),
        0x0dc6 => spu.rvb.v_comb1 = i32::from(val as i16),
        0x0dc8 => spu.rvb.v_comb2 = i32::from(val as i16),
        0x0dca => spu.rvb.v_comb3 = i32::from(val as i16),
        0x0dcc => spu.rvb.v_comb4 = i32::from(val as i16),
        0x0dce => spu.rvb.v_wall = i32::from(val as i16),
        0x0dd0 => spu.rvb.v_apf1 = i32::from(val as i16),
        0x0dd2 => spu.rvb.v_apf2 = i32::from(val as i16),
        0x0dfc => spu.rvb.v_lin = i32::from(val as i16),
        0x0dfe => spu.rvb.v_rin = i32::from(val as i16),
        H_REVERB | 0x0dc2 | 0x0dd4..=0x0dfa => spu.rvb.dirty = true,
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUreadRegister(reg: c_ulong, cycles: u32) -> u16 {
    let Some(spu) = (unsafe { get_spu() }) else { return 0 };
    let r = (reg as usize) & 0xffe;
    if (0x0c00..0x0d80).contains(&r) {
        let ch = (r >> 4) - 0xc0;
        match r & 0x0f {
            12 => {
                if spu.chans[ch].starting {
                    spu.do_samples_if_needed(cycles, false, 2);
                }
                return spu.chans[ch].adsr.envelope_vol as u16;
            }
            14 => return (spu.chans[ch].loop_addr >> 3) as u16,
            _ => {}
        }
    } else if (0x0e00..0x0e60).contains(&r) {
        let ch = (r >> 2) & 0x1f;
        if ch < MAXCHAN {
            let v = if (r & 2) == 0 { spu.chans[ch].vol_l } else { spu.chans[ch].vol_r };
            return (v << 1) as u16;
        }
    }
    match r {
        H_SPU_CTRL => spu.spu_ctrl,
        H_SPU_STAT => spu.spu_stat,
        H_SPU_ADDR => (spu.spu_addr >> 3) as u16,
        H_SPU_DATA => {
            let lo = spu.ram[spu.spu_addr as usize];
            let hi = spu.ram[spu.spu_addr as usize + 1];
            spu.spu_addr = (spu.spu_addr + 2) & 0x7_fffe;
            u16::from_le_bytes([lo, hi])
        }
        _ => spu.reg_area[(r - 0xc00) >> 1],
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUasync(cycle: u32, flags: u32) {
    let Some(spu) = (unsafe { get_spu() }) else { return };
    spu.do_samples(cycle);
    if (spu.spu_ctrl & CTRL_IRQ) != 0 {
        spu.schedule_next_irq();
    }
    if (flags & 1) != 0 {
        spu.flush_audio();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUplayADPCMchannel(xap: *const XaDecode, cycle: u32, is_start: i32) {
    if xap.is_null() {
        return;
    }
    let xap = unsafe { &*xap };
    if xap.freq == 0 {
        return;
    }
    let Some(spu) = (unsafe { get_spu() }) else { return };
    if is_start != 0 {
        spu.cd.xa_play = 0;
        spu.cd.xa_feed = 0;
    }
    if spu.cd.xa_play == spu.cd.xa_feed {
        spu.do_samples(cycle);
    }
    if spu.is_open {
        spu.cd.feed_xa(xap, unsafe { spu_config.i_use_interpolation });
    }
    spu.cd.cd_clear_samples = 512;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUplayCDDAchannel(
    pcm: *const i16,
    nbytes: i32,
    cycle: u32,
    _unused: i32,
) -> i32 {
    if pcm.is_null() || nbytes <= 0 {
        return -1;
    }
    let Some(spu) = (unsafe { get_spu() }) else { return -1 };
    if spu.cd.cdda_play == spu.cd.cdda_feed {
        spu.do_samples(cycle);
    }
    let slice = unsafe { core::slice::from_raw_parts(pcm.cast::<u8>(), nbytes as usize) };
    spu.cd.feed_cdda(slice);
    spu.cd.cd_clear_samples = 512;
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUsetCDvol(ll: u8, lr: u8, rl: u8, rr: u8, cycle: u32) {
    let Some(spu) = (unsafe { get_spu() }) else { return };
    if spu.cd.xa_play != spu.cd.xa_feed || spu.cd.cdda_play != spu.cd.cdda_feed {
        spu.do_samples(cycle);
    }
    spu.cd.cdv_ll = ll;
    spu.cd.cdv_lr = lr;
    spu.cd.cdv_rl = rl;
    spu.cd.cdv_rr = rr;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUfreeze(
    _mode: i32,
    _pf: *mut c_void,
    _ram: *mut *mut u16,
    _pf2: *mut c_void,
    _cycles: u32,
) -> c_long {
    1
}
