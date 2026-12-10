/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GBA legacy PSG (two square channels, wave channel, and noise channel).
//!
//! `sample` advances exactly 512 GBA master cycles, producing native 32768 Hz
//! output. Addresses accepted by `read`/`write` may be absolute IO addresses
//! or offsets from `0x0400_0000`.

const IO_BASE: u32 = 0x0400_0000;
const NR10: u32 = 0x60;
const NR11: u32 = 0x62;
const NR30: u32 = 0x70;
const SOUND1CNT_X: u32 = 0x64;
const SOUND2CNT_L: u32 = 0x68;
const SOUND2CNT_H: u32 = 0x6c;
const SOUND3CNT_H: u32 = 0x72;
const SOUND3CNT_X: u32 = 0x74;
const SOUND4CNT_L: u32 = 0x78;
const SOUND4CNT_H: u32 = 0x7c;
const SOUNDCNT_L: u32 = 0x80;
const SOUNDCNT_X: u32 = 0x84;
const WAVE_RAM: u32 = 0x90;
const SAMPLE_CYCLES: u32 = 512;
const FRAME_CYCLES: u32 = 32_768;
const DUTY: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];

#[derive(Clone, Copy)]
struct Envelope {
    initial: u8,
    volume: u8,
    period: u8,
    timer: u8,
    increase: bool,
    running: bool,
}

impl Envelope {
    const fn new() -> Self {
        Self {
            initial: 0,
            volume: 0,
            period: 0,
            timer: 0,
            increase: false,
            running: false,
        }
    }

    fn configure(&mut self, value: u8) {
        self.initial = value >> 4;
        self.increase = value & 8 != 0;
        self.period = value & 7;
    }

    fn trigger(&mut self) {
        self.volume = self.initial;
        self.timer = if self.period == 0 { 8 } else { self.period };
        self.running = self.period != 0;
    }

    fn clock(&mut self) {
        if !self.running {
            return;
        }
        if self.timer > 1 {
            self.timer -= 1;
            return;
        }
        self.timer = if self.period == 0 { 8 } else { self.period };
        if self.increase {
            if self.volume < 15 {
                self.volume += 1;
            } else {
                self.running = false;
            }
        } else if self.volume > 0 {
            self.volume -= 1;
        } else {
            self.running = false;
        }
    }
}

#[derive(Clone, Copy)]
struct Square {
    enabled: bool,
    duty: u8,
    phase: u8,
    frequency: u16,
    timer: u32,
    length: u16,
    length_enable: bool,
    envelope: Envelope,
}

impl Square {
    const fn new() -> Self {
        Self {
            enabled: false,
            duty: 0,
            phase: 0,
            frequency: 0,
            timer: 0,
            length: 0,
            length_enable: false,
            envelope: Envelope::new(),
        }
    }

    fn period(&self) -> u32 {
        16 * u32::from(2048 - self.frequency)
    }

    fn trigger(&mut self) {
        self.enabled = self.envelope.initial != 0 || self.envelope.increase;
        self.phase = 0;
        self.timer = self.period();
        if self.length == 0 {
            self.length = 64;
        }
        self.envelope.trigger();
    }

    fn advance(&mut self, cycles: u32) {
        if !self.enabled {
            return;
        }
        if self.timer <= cycles {
            let period = self.period();
            let elapsed = cycles - self.timer;
            let ticks = 1 + elapsed / period;
            self.phase = self.phase.wrapping_add(ticks as u8) & 7;
            self.timer = period - elapsed % period;
        } else {
            self.timer -= cycles;
        }
    }

    fn output(&self) -> i32 {
        if self.enabled && DUTY[self.duty as usize][self.phase as usize] != 0 {
            i32::from(self.envelope.volume)
        } else {
            0
        }
    }
}

#[derive(Clone, Copy)]
struct Wave {
    enabled: bool,
    dac: bool,
    bank_size_64: bool,
    bank: usize,
    volume: u8,
    frequency: u16,
    timer: u32,
    position: u8,
    length: u16,
    length_enable: bool,
}

impl Wave {
    const fn new() -> Self {
        Self {
            enabled: false,
            dac: false,
            bank_size_64: false,
            bank: 0,
            volume: 0,
            frequency: 0,
            timer: 0,
            position: 0,
            length: 0,
            length_enable: false,
        }
    }

    fn period(&self) -> u32 {
        8 * u32::from(2048 - self.frequency)
    }

    fn trigger(&mut self) {
        self.enabled = self.dac;
        self.position = 0;
        self.timer = self.period();
        if self.length == 0 {
            self.length = 256;
        }
    }

    fn advance(&mut self, cycles: u32) {
        if !self.enabled {
            return;
        }
        let period = self.period();
        if self.timer <= cycles {
            let elapsed = cycles - self.timer;
            self.position = self.position.wrapping_add(1 + (elapsed / period) as u8);
            self.timer = period - (elapsed % period);
        } else {
            self.timer -= cycles;
        }
    }

    fn sample(&self, ram: &[u8; 32]) -> i32 {
        if !self.enabled || self.volume == 0 {
            return 0;
        }
        let idx = if self.bank_size_64 {
            self.position & 63
        } else {
            self.position & 31
        };
        let bank = if self.bank_size_64 {
            usize::from(idx >> 5)
        } else {
            self.bank
        };
        let sample = ram[bank * 16 + usize::from((idx & 31) >> 1)];
        let nibble = if idx & 1 == 0 {
            sample >> 4
        } else {
            sample & 0x0f
        };
        let shift = match self.volume {
            0 => 4,
            1 => 0,
            2 => 1,
            _ => 2,
        };
        i32::from(nibble >> shift)
    }
}

#[derive(Clone, Copy)]
struct Noise {
    enabled: bool,
    length: u16,
    length_enable: bool,
    envelope: Envelope,
    divisor: u8,
    shift: u8,
    narrow: bool,
    timer: u32,
    lfsr: u16,
}

impl Noise {
    const fn new() -> Self {
        Self {
            enabled: false,
            length: 0,
            length_enable: false,
            envelope: Envelope::new(),
            divisor: 0,
            shift: 0,
            narrow: false,
            timer: 0,
            lfsr: 0x7fff,
        }
    }

    fn period(&self) -> u32 {
        let divisor = if self.divisor == 0 {
            1
        } else {
            u32::from(self.divisor) * 2
        };
        (divisor << self.shift) * 32
    }

    fn trigger(&mut self) {
        self.enabled = self.envelope.initial != 0 || self.envelope.increase;
        self.timer = self.period();
        self.lfsr = 0x7fff;
        if self.length == 0 {
            self.length = 64;
        }
        self.envelope.trigger();
    }

    fn advance(&mut self, cycles: u32) {
        if !self.enabled {
            return;
        }
        if self.timer <= cycles {
            let period = self.period();
            let elapsed = cycles - self.timer;
            let ticks = 1 + elapsed / period;
            for _ in 0..ticks {
                let bit = (self.lfsr ^ (self.lfsr >> 1)) & 1;
                self.lfsr = (self.lfsr >> 1) | (bit << 14);
                if self.narrow {
                    self.lfsr = (self.lfsr & !(1 << 6)) | (bit << 6);
                }
            }
            self.timer = period - elapsed % period;
        } else {
            self.timer -= cycles;
        }
    }

    fn output(&self) -> i32 {
        if self.enabled && self.lfsr & 1 == 0 {
            i32::from(self.envelope.volume)
        } else {
            0
        }
    }
}

/// GBA legacy sound channels and controls. Direct Sound is handled separately.
pub(crate) struct Psg {
    enabled: bool,
    registers: [u8; 0x25],
    wave_ram: [u8; 32],
    square1: Square,
    square2: Square,
    wave: Wave,
    noise: Noise,
    frame_cycles: u32,
    frame_step: u8,
    sweep_timer: u8,
    sweep_shadow: u16,
    sweep_enabled: bool,
}

impl Psg {
    pub(crate) const fn new() -> Self {
        Self {
            enabled: false,
            registers: [0; 0x25],
            wave_ram: [0; 32],
            square1: Square::new(),
            square2: Square::new(),
            wave: Wave::new(),
            noise: Noise::new(),
            frame_cycles: 0,
            frame_step: 0,
            sweep_timer: 0,
            sweep_shadow: 0,
            sweep_enabled: false,
        }
    }

    /// Read one 16-bit sound register. Unimplemented registers read zero.
    pub(crate) fn read(&self, address: u32) -> u16 {
        let offset = normalize(address);
        if (WAVE_RAM..WAVE_RAM + 0x20).contains(&offset) {
            let i = (offset - WAVE_RAM) as usize & !1;
            return u16::from(self.wave_ram[i]) | (u16::from(self.wave_ram[i + 1]) << 8);
        }
        match offset {
            SOUNDCNT_X => (if self.enabled { 0x80 } else { 0 }) | 0x70 | self.status() as u16,
            SOUNDCNT_L => {
                self.registers[(SOUNDCNT_L - NR10) as usize] as u16
                    | (u16::from(self.registers[(SOUNDCNT_L - NR10 + 1) as usize]) << 8)
            }
            0x60..=0x7f => {
                let i = (offset - NR10) as usize & !1;
                let low = self.registers[i];
                let high = self.registers[i + 1];
                u16::from(low) | (u16::from(high) << 8)
            }
            _ => 0,
        }
    }

    /// Write one 16-bit sound register or Wave RAM word.
    pub(crate) fn write(&mut self, address: u32, value: u16) {
        let offset = normalize(address);
        if (WAVE_RAM..WAVE_RAM + 0x20).contains(&offset) {
            let i = (offset - WAVE_RAM) as usize & !1;
            self.wave_ram[i] = value as u8;
            self.wave_ram[i + 1] = (value >> 8) as u8;
            return;
        }
        if offset == SOUNDCNT_X {
            if value & 0x80 == 0 {
                if self.enabled {
                    self.power_off();
                }
            } else if !self.enabled {
                self.enabled = true;
                self.registers = [0; 0x25];
                self.frame_cycles = 0;
                self.frame_step = 0;
            }
            return;
        }
        if !(NR10..=SOUNDCNT_L + 1).contains(&offset) {
            return;
        }
        if !self.enabled && offset != SOUNDCNT_L && offset != SOUNDCNT_L + 1 {
            return;
        }
        let aligned = offset & !1;
        if (NR10..SOUNDCNT_L).contains(&aligned) {
            let i = (aligned - NR10) as usize;
            self.registers[i] = value as u8;
            self.registers[i + 1] = (value >> 8) as u8;
            self.apply_write(aligned, value as u8, (value >> 8) as u8);
        } else {
            let i = (SOUNDCNT_L - NR10) as usize;
            self.registers[i] = value as u8;
            self.registers[i + 1] = (value >> 8) as u8;
        }
    }

    /// Advance the PSG by 512 master cycles and return a signed stereo sample.
    pub(crate) fn sample(&mut self) -> [i16; 2] {
        self.advance(SAMPLE_CYCLES);
        if !self.enabled {
            return [0, 0];
        }
        let samples = [
            self.square1.output(),
            self.square2.output(),
            self.wave.sample(&self.wave_ram),
            self.noise.output(),
        ];
        let route = u16::from(self.registers[(SOUNDCNT_L - NR10) as usize])
            | (u16::from(self.registers[(SOUNDCNT_L - NR10 + 1) as usize]) << 8);
        let right_vol = i32::from(route & 7) + 1;
        let left_vol = i32::from((route >> 4) & 7) + 1;
        let mut left = 0i32;
        let mut right = 0i32;
        for (index, sample) in samples.into_iter().enumerate() {
            if route & (1 << (12 + index)) != 0 {
                left += sample;
            }
            if route & (1 << (8 + index)) != 0 {
                right += sample;
            }
        }
        // Match mGBA's pre-SOUNDCNT_H PSG mix: four 0..15 channel values,
        // shifted by three, then multiplied by SOUNDCNT_L's 1..8 volume.
        left *= left_vol * 8;
        right *= right_vol * 8;
        [
            left.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            right.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
        ]
    }

    fn status(&self) -> u8 {
        (self.square1.enabled as u8)
            | ((self.square2.enabled as u8) << 1)
            | ((self.wave.enabled as u8) << 2)
            | ((self.noise.enabled as u8) << 3)
    }

    fn power_off(&mut self) {
        self.enabled = false;
        self.square1 = Square::new();
        self.square2 = Square::new();
        self.wave = Wave::new();
        self.noise = Noise::new();
        self.registers = [0; 0x25];
        self.frame_cycles = 0;
        self.frame_step = 0;
    }

    fn apply_write(&mut self, address: u32, lo: u8, hi: u8) {
        match address {
            NR10 => {
                // Sweep: time=0 means eight sequencer clocks.
                self.sweep_timer = if lo & 0x70 == 0 { 8 } else { (lo >> 4) & 7 };
                if lo & 7 == 0 {
                    self.sweep_timer = 8;
                }
            }
            NR11 => {
                self.square1.duty = lo >> 6;
                self.square1.length = 64 - u16::from(lo & 0x3f);
                self.square1.envelope.configure(hi);
            }
            SOUND1CNT_X => {
                self.square1.frequency = (self.square1.frequency & 0x700) | u16::from(lo);
                self.square1.frequency = (self.square1.frequency & 0xff) | (u16::from(hi & 7) << 8);
                self.square1.length_enable = hi & 0x40 != 0;
                if hi & 0x80 != 0 {
                    self.square1.trigger();
                    self.sweep_shadow = self.square1.frequency;
                    self.sweep_timer = if self.registers[0] & 0x70 == 0 {
                        8
                    } else {
                        (self.registers[0] >> 4) & 7
                    };
                    self.sweep_enabled =
                        self.registers[0] & 0x70 != 0 || self.registers[0] & 7 != 0;
                    if self.registers[0] & 7 != 0 {
                        self.sweep_calculate(true);
                    }
                }
            }
            SOUND2CNT_L => {
                self.square2.duty = lo >> 6;
                self.square2.length = 64 - u16::from(lo & 0x3f);
                self.square2.envelope.configure(hi);
            }
            SOUND2CNT_H => {
                self.square2.frequency = (self.square2.frequency & 0x700) | u16::from(lo);
                self.square2.frequency = (self.square2.frequency & 0xff) | (u16::from(hi & 7) << 8);
                self.square2.length_enable = hi & 0x40 != 0;
                if hi & 0x80 != 0 {
                    self.square2.trigger();
                }
            }
            NR30 => {
                self.wave.dac = lo & 0x80 != 0;
                self.wave.bank_size_64 = lo & 0x20 != 0;
                self.wave.bank = usize::from((lo >> 6) & 1);
                if !self.wave.dac {
                    self.wave.enabled = false;
                }
            }
            SOUND3CNT_H => {
                self.wave.length = 256 - u16::from(lo);
                self.wave.volume = (hi >> 5) & 3;
            }
            SOUND3CNT_X => {
                self.wave.frequency = (self.wave.frequency & 0x700) | u16::from(lo);
                self.wave.frequency = (self.wave.frequency & 0xff) | (u16::from(hi & 7) << 8);
                self.wave.length_enable = hi & 0x40 != 0;
                if hi & 0x80 != 0 {
                    self.wave.trigger();
                }
            }
            SOUND4CNT_L => {
                self.noise.length = 64 - u16::from(lo & 0x3f);
                self.noise.envelope.configure(hi);
            }
            SOUND4CNT_H => {
                self.noise.shift = hi >> 4;
                self.noise.narrow = hi & 8 != 0;
                self.noise.divisor = hi & 7;
                self.noise.length_enable = hi & 0x40 != 0;
                if hi & 0x80 != 0 {
                    self.noise.trigger();
                }
            }
            _ => {}
        }
    }

    fn advance(&mut self, cycles: u32) {
        if !self.enabled {
            return;
        }
        self.square1.advance(cycles);
        self.square2.advance(cycles);
        self.wave.advance(cycles);
        self.noise.advance(cycles);
        self.frame_cycles += cycles;
        while self.frame_cycles >= FRAME_CYCLES {
            self.frame_cycles -= FRAME_CYCLES;
            self.clock_frame();
        }
    }

    fn clock_frame(&mut self) {
        let step = self.frame_step;
        if step & 1 == 0 {
            Self::clock_length(
                &mut self.square1.enabled,
                &mut self.square1.length,
                self.square1.length_enable,
            );
            Self::clock_length(
                &mut self.square2.enabled,
                &mut self.square2.length,
                self.square2.length_enable,
            );
            Self::clock_length(
                &mut self.wave.enabled,
                &mut self.wave.length,
                self.wave.length_enable,
            );
            Self::clock_length(
                &mut self.noise.enabled,
                &mut self.noise.length,
                self.noise.length_enable,
            );
        }
        if step == 2 || step == 6 {
            self.clock_sweep();
        }
        if step == 7 {
            self.square1.envelope.clock();
            self.square2.envelope.clock();
            self.noise.envelope.clock();
        }
        self.frame_step = (step + 1) & 7;
    }

    fn clock_length(enabled: &mut bool, length: &mut u16, on: bool) {
        if on && *length != 0 {
            *length -= 1;
            if *length == 0 {
                *enabled = false;
            }
        }
    }

    fn clock_sweep(&mut self) {
        if !self.sweep_enabled {
            return;
        }
        if self.sweep_timer > 1 {
            self.sweep_timer -= 1;
            return;
        }
        let reg = self.registers[0];
        self.sweep_timer = if reg & 0x70 == 0 { 8 } else { (reg >> 4) & 7 };
        if reg & 7 != 0 && !self.sweep_calculate(false) {
            self.square1.enabled = false;
        }
    }

    fn sweep_calculate(&mut self, initial: bool) -> bool {
        let reg = self.registers[0];
        let delta = self.sweep_shadow >> (reg & 7);
        let next = if reg & 8 != 0 {
            self.sweep_shadow.saturating_sub(delta)
        } else {
            self.sweep_shadow.saturating_add(delta)
        };
        if next > 2047 {
            return false;
        }
        if !initial && reg & 7 != 0 {
            self.sweep_shadow = next;
            self.square1.frequency = next;
            return self
                .sweep_shadow
                .saturating_add(self.sweep_shadow >> (reg & 7))
                <= 2047;
        }
        true
    }
}

fn normalize(address: u32) -> u32 {
    if address >= IO_BASE {
        address - IO_BASE
    } else {
        address
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn powered() -> Psg {
        let mut p = Psg::new();
        p.write(SOUNDCNT_X, 0x80);
        p
    }

    #[test]
    fn power_reset_and_square_routing() {
        let mut p = powered();
        p.write(NR11, 0x0080); // duty 2
        p.write(NR11, 0xf380); // duty 2; envelope volume 15, increase, period 3
        p.write(SOUND1CNT_X, 0x8000); // restart channel 1
        p.write(SOUNDCNT_L, 0x1100); // route square 1 to both, max-ish volume
        assert_ne!(p.read(SOUNDCNT_X) & 1, 0);
        let sample = p.sample();
        assert_eq!(sample[0], sample[1]);
        p.write(SOUNDCNT_X, 0);
        assert_eq!(p.sample(), [0, 0]);
        assert_eq!(p.read(SOUNDCNT_X) & 0x80, 0);
    }

    #[test]
    fn wave_ram_and_32_64_sample_selection() {
        let mut p = powered();
        p.write(WAVE_RAM, 0x1234);
        p.write(WAVE_RAM + 16, 0x5678);
        assert_eq!(p.read(WAVE_RAM), 0x1234);
        p.write(NR30, 0x80); // DAC on, bank 0, 32 samples
        p.write(SOUND3CNT_H, 0x2000); // full volume
        p.write(SOUND3CNT_X, 0x8000);
        p.write(SOUNDCNT_L, 0x4400); // wave channel routed to both sides
        let first = p.sample();
        assert_ne!(first, [0, 0]);
        p.write(NR30, 0xa0); // 64-sample mode, both physical banks
        assert!(p.wave.bank_size_64);
    }

    #[test]
    fn noise_and_length_sequencer() {
        let mut p = powered();
        p.write(SOUND4CNT_L, 0xf000);
        p.write(SOUND4CNT_H, 0xc000); // trigger, length enabled
        assert_ne!(p.read(SOUNDCNT_X) & 8, 0);
        for _ in 0..(128 * 64) {
            p.sample();
        }
        assert_eq!(p.read(SOUNDCNT_X) & 8, 0);
    }

    #[test]
    fn frame_sequencer_clocks_envelope_and_sweep() {
        let mut p = powered();
        p.write(NR11, 0x1960); // duty 2; volume 1, increase every envelope clock
        p.write(SOUND1CNT_X, 0x87fc); // near-fast phase, frequency 2044
        p.write(SOUNDCNT_L, 0x1100);
        let initial = p.sample()[0];
        for _ in 0..511 {
            p.sample();
        }
        let advanced = p.sample()[0];
        assert!(
            advanced > initial,
            "initial={initial}, advanced={advanced}, volume={}",
            p.square1.envelope.volume
        );

        let mut sweep = powered();
        sweep.write(0x60, 0x0011); // period 1, increase, shift 1
        sweep.write(0x62, 0xf080); // DAC enabled, duty 2
        sweep.write(SOUND1CNT_X, 0x8200); // frequency 512, trigger
        for _ in 0..192 {
            sweep.sample();
        }
        assert_eq!(sweep.square1.frequency, 768);
    }
}
