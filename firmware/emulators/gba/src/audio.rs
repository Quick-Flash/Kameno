/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GBA sound: Direct Sound A/B FIFOs, the legacy PSG channels, and an
//! integer stereo mixer.
//!
//! The machine bus forwards halfword reads and writes of the sound registers
//! (0x060-0x0A6). Call [`Audio::timer_overflow`] after each timer overflow;
//! its result is a bit mask of FIFO DMA requests.

use crate::psg::Psg;

const SOUNDCNT_H: u32 = 0x0400_0082;
const SOUNDCNT_X: u32 = 0x0400_0084;
const SOUNDBIAS: u32 = 0x0400_0088;
const FIFO_A: u32 = 0x0400_00a0;
const FIFO_B: u32 = 0x0400_00a4;
const FIFO_A_HIGH: u32 = FIFO_A + 2;
const FIFO_B_HIGH: u32 = FIFO_B + 2;
const FIFO_CAPACITY: usize = 32;

#[derive(Clone)]
struct Fifo {
    data: [i8; FIFO_CAPACITY],
    read: usize,
    write: usize,
    len: usize,
}

impl Fifo {
    const fn new() -> Self {
        Self {
            data: [0; FIFO_CAPACITY],
            read: 0,
            write: 0,
            len: 0,
        }
    }

    fn push(&mut self, value: i8) {
        if self.len == FIFO_CAPACITY {
            return;
        }
        self.data[self.write] = value;
        self.write = (self.write + 1) & (FIFO_CAPACITY - 1);
        self.len += 1;
    }

    fn pop(&mut self) -> i8 {
        if self.len == 0 {
            return 0;
        }
        let value = self.data[self.read];
        self.read = (self.read + 1) & (FIFO_CAPACITY - 1);
        self.len -= 1;
        value
    }

    fn clear(&mut self) {
        *self = Self::new();
    }
}

#[derive(Clone)]
struct Channel {
    fifo: Fifo,
    sample: i8,
    timer: u8,
    left: bool,
    right: bool,
    full_volume: bool,
}

impl Channel {
    const fn new() -> Self {
        Self {
            fifo: Fifo::new(),
            sample: 0,
            timer: 0,
            left: false,
            right: false,
            full_volume: false,
        }
    }

    fn reset_fifo(&mut self) {
        self.fifo.clear();
        self.sample = 0;
    }
}

/// Direct Sound A/B state. Sampling is fixed at the GBA native 32768 Hz rate.
pub(crate) struct Audio {
    enabled: bool,
    channels: [Channel; 2],
    bias: u16,
    psg: Psg,
    /// SOUNDCNT_H bits 0-1: the PSG's share of the mix (25%, 50%, 100%).
    psg_volume: u8,
}

impl Audio {
    pub(crate) const fn new() -> Self {
        Self {
            enabled: false,
            channels: [Channel::new(), Channel::new()],
            bias: 0x0200,
            psg: Psg::new(),
            psg_volume: 0,
        }
    }

    /// Read implemented 16-bit sound registers. Unimplemented registers read zero.
    pub(crate) fn read(&self, address: u32) -> u16 {
        match address {
            // Master enable and the PSG channels' status bits.
            SOUNDCNT_X => self.psg.read(address),
            SOUNDCNT_H => {
                let a = &self.channels[0];
                let b = &self.channels[1];
                u16::from(self.psg_volume)
                    | (a.full_volume as u16) << 2
                    | (b.full_volume as u16) << 3
                    | (a.right as u16) << 8
                    | (a.left as u16) << 9
                    | (a.timer as u16) << 10
                    | (b.right as u16) << 12
                    | (b.left as u16) << 13
                    | (b.timer as u16) << 14
            }
            SOUNDBIAS => self.bias,
            0x0400_0060..=0x0400_0081 | 0x0400_0090..=0x0400_009f => self.psg.read(address),
            _ => 0,
        }
    }

    /// Write implemented 16-bit sound registers/FIFO ports.
    pub(crate) fn write(&mut self, address: u32, value: u16) {
        match address {
            SOUNDCNT_X => {
                let enabled = value & 0x80 != 0;
                if self.enabled && !enabled {
                    self.channels = [Channel::new(), Channel::new()];
                }
                self.enabled = enabled;
                self.psg.write(address, value);
            }
            SOUNDCNT_H => {
                self.psg_volume = (value & 3) as u8;
                for (index, channel) in self.channels.iter_mut().enumerate() {
                    let shift = if index == 0 { 0 } else { 4 };
                    channel.full_volume = value & (1 << (2 + index)) != 0;
                    channel.right = value & (1 << (shift + 8)) != 0;
                    channel.left = value & (1 << (shift + 9)) != 0;
                    channel.timer = ((value >> (shift + 10)) & 1) as u8;
                    if value & (1 << (shift + 11)) != 0 {
                        channel.reset_fifo();
                    }
                }
            }
            SOUNDBIAS => self.bias = value & 0xc3fe,
            FIFO_A | FIFO_A_HIGH => self.push_fifo(0, value),
            FIFO_B | FIFO_B_HIGH => self.push_fifo(1, value),
            0x0400_0060..=0x0400_0081 | 0x0400_0090..=0x0400_009f => self.psg.write(address, value),
            _ => {}
        }
    }

    /// Timer callback: returns bit 0 for A and bit 1 for B when DMA refill is due.
    /// Refill requests are raised after consumption reaches 16 bytes or fewer.
    /// How many overflows of `timer` from now change nothing but the
    /// samples heard: they request no refill of a FIFO in `fed` (bit 0: A,
    /// 1: B), those a DMA channel refills.
    pub(crate) fn quiet_overflows(&self, timer: u8, fed: u8) -> u64 {
        if !self.enabled {
            return u64::MAX;
        }
        self.channels
            .iter()
            .enumerate()
            .filter(|(index, channel)| channel.timer == timer && fed & 1 << index != 0)
            .map(|(_, channel)| channel.fifo.len.saturating_sub(17) as u64)
            .min()
            .unwrap_or(u64::MAX)
    }

    pub(crate) fn timer_overflow(&mut self, timer: u8) -> u8 {
        if !self.enabled {
            return 0;
        }
        let mut requests = 0;
        for (index, channel) in self.channels.iter_mut().enumerate() {
            if channel.timer == timer {
                channel.sample = channel.fifo.pop();
                if channel.fifo.len <= 16 {
                    requests |= 1 << index;
                }
            }
        }
        requests
    }

    /// Produce one signed interleaved [left, right] sample at 32768 Hz.
    /// A and B are mixed independently per side with optional half-volume gain.
    pub(crate) fn sample(&mut self) -> [i16; 2] {
        // The PSG advances one sample period whether or not it is heard.
        let psg = self.psg.sample();
        if !self.enabled {
            return [0, 0];
        }
        // 25%, 50% or 100% (3 is unused and behaves as 100%).
        let psg_gain = [1, 2, 4, 4][usize::from(self.psg_volume & 3)];
        let mut left = i32::from(psg[0]) * psg_gain;
        let mut right = i32::from(psg[1]) * psg_gain;
        for channel in &self.channels {
            let gain = if channel.full_volume { 256 } else { 128 };
            let value = channel.sample as i32 * gain;
            if channel.left {
                left += value;
            }
            if channel.right {
                right += value;
            }
        }
        [
            left.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            right.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
        ]
    }

    fn push_fifo(&mut self, channel: usize, value: u16) {
        let fifo = &mut self.channels[channel].fifo;
        fifo.push(value as u8 as i8);
        fifo.push((value >> 8) as u8 as i8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_routes_and_requests_refill_at_half_fifo() {
        let mut audio = Audio::new();
        audio.write(SOUNDCNT_X, 0x80);
        audio.write(SOUNDCNT_H, (1 << 10) | (1 << 14));
        for _ in 0..9 {
            audio.write(FIFO_A, 0x2211);
            audio.write(FIFO_B, 0x4433);
        }
        assert_eq!(audio.timer_overflow(0), 0);
        assert_eq!(audio.timer_overflow(1), 0);
        assert_eq!(audio.timer_overflow(1), 3); // 16 bytes remain after second pop
    }

    #[test]
    fn mix_obeys_side_volume_and_saturates() {
        let mut audio = Audio::new();
        audio.write(SOUNDCNT_X, 0x80);
        audio.write(SOUNDCNT_H, (1 << 8) | (1 << 9));
        audio.write(FIFO_A, 0x7f7f);
        audio.timer_overflow(0);
        assert_eq!(audio.sample(), [16_256, 16_256]);
        audio.write(SOUNDCNT_H, (1 << 2) | (1 << 8) | (1 << 9));
        assert_eq!(audio.sample(), [32_512, 32_512]);
        audio.write(FIFO_B, 0x7f7f);
        audio.write(SOUNDCNT_H, 0x330c);
        assert_eq!(audio.read(SOUNDCNT_H), 0x330c);
        audio.timer_overflow(0);
        assert_eq!(audio.sample(), [i16::MAX, i16::MAX]);
        audio.write(SOUNDCNT_X, 0);
        assert_eq!(audio.sample(), [0, 0]);
    }
}
