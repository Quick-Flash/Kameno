/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Computed cartridges (NROM, MMC1, MMC3) for repeatable host and target timing.

use crate::Host;

const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;
const PRG_LEN: u32 = 32 * 1024;
const CHR_LEN: u32 = 8 * 1024;
// The mapper cases bank-switch 64 KB of PRG and 32 KB of CHR ROM.
const MAPPER_PRG_LEN: u32 = 64 * 1024;
const MAPPER_CHR_LEN: u32 = 32 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BenchCase {
    BusyBg,
    BusySpr,
    BusyApu,
    BusyMmc1,
    BusyMmc3,
}

impl BenchCase {
    pub const ALL: [Self; 5] = [
        Self::BusyBg,
        Self::BusySpr,
        Self::BusyApu,
        Self::BusyMmc1,
        Self::BusyMmc3,
    ];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "nes-busy-bg" => Some(Self::BusyBg),
            "nes-busy-spr" => Some(Self::BusySpr),
            "nes-busy-apu" => Some(Self::BusyApu),
            "nes-busy-mmc1" => Some(Self::BusyMmc1),
            "nes-busy-mmc3" => Some(Self::BusyMmc3),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::BusyBg => "nes-busy-bg",
            Self::BusySpr => "nes-busy-spr",
            Self::BusyApu => "nes-busy-apu",
            Self::BusyMmc1 => "nes-busy-mmc1",
            Self::BusyMmc3 => "nes-busy-mmc3",
        }
    }

    /// iNES mapper number of the generated cartridge.
    pub const fn mapper(self) -> u8 {
        match self {
            Self::BusyMmc1 => 1,
            Self::BusyMmc3 => 4,
            _ => 0,
        }
    }

    const fn prg_len(self) -> u32 {
        if self.mapper() == 0 {
            PRG_LEN
        } else {
            MAPPER_PRG_LEN
        }
    }

    const fn chr_len(self) -> u32 {
        if self.mapper() == 0 {
            CHR_LEN
        } else {
            MAPPER_CHR_LEN
        }
    }
}

/// Per-instance backing store and rolling output hashes. No ROM or frame copy.
pub struct BenchHost {
    case: BenchCase,
    pub prg_ram: [u8; 8192],
    pub chr_ram: [u8; 8192],
    frame_hash: u32,
    last_frame_hash: u32,
    pub audio_hash: u32,
    pub lines: u32,
    pub frames: u32,
    pub audio_samples: u32,
}

impl BenchHost {
    pub const fn new(case: BenchCase) -> Self {
        Self {
            case,
            prg_ram: [0; 8192],
            chr_ram: [0; 8192],
            frame_hash: FNV_OFFSET,
            last_frame_hash: 0,
            audio_hash: FNV_OFFSET,
            lines: 0,
            frames: 0,
            audio_samples: 0,
        }
    }

    /// FNV-1a digest of indexed pixels, mask bytes and line numbers in last frame.
    pub const fn digest(&self) -> u32 {
        self.last_frame_hash
    }
}

impl Host for BenchHost {
    fn rom_len(&self) -> u32 {
        16 + self.case.prg_len() + self.case.chr_len()
    }

    fn rom_read(&mut self, offset: u32) -> u8 {
        if offset < 16 {
            return match offset {
                0..=3 => b"NES\x1a"[offset as usize],
                4 => (self.case.prg_len() / 0x4000) as u8,
                5 => (self.case.chr_len() / 0x2000) as u8,
                6 => self.case.mapper() << 4,
                _ => 0,
            };
        }
        let image_offset = offset - 16;
        let prg_len = self.case.prg_len();
        if image_offset < prg_len {
            return prg_byte(self.case, image_offset as usize);
        }
        if image_offset < prg_len + self.case.chr_len() {
            let address = (image_offset - prg_len) as usize;
            if self.case.mapper() == 0 {
                return chr_byte(address);
            }
            // Mix in the bank so switching CHR changes pixels.
            return chr_byte(address) ^ ((address >> 10) as u8).wrapping_mul(0x2b);
        }
        0
    }

    fn prg_ram_len(&self) -> u32 {
        self.prg_ram.len() as u32
    }
    fn prg_ram_read(&mut self, offset: u16) -> u8 {
        self.prg_ram[offset as usize]
    }
    fn prg_ram_write(&mut self, offset: u16, value: u8) {
        self.prg_ram[offset as usize] = value;
    }
    fn chr_ram_len(&self) -> u32 {
        self.chr_ram.len() as u32
    }
    fn chr_ram_read(&mut self, offset: u32) -> u8 {
        self.chr_ram[offset as usize]
    }
    fn chr_ram_write(&mut self, offset: u32, value: u8) {
        self.chr_ram[offset as usize] = value;
    }
    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        if y == 0 {
            self.frame_hash = FNV_OFFSET;
        }
        self.frame_hash = fnv_byte(self.frame_hash, y as u8);
        self.frame_hash = fnv_byte(self.frame_hash, (y >> 8) as u8);
        self.frame_hash = fnv_byte(self.frame_hash, mask);
        for &index in indices {
            self.frame_hash = fnv_byte(self.frame_hash, index);
        }
        self.lines = self.lines.wrapping_add(1);
        if y == 239 {
            self.last_frame_hash = self.frame_hash;
            self.frames = self.frames.wrapping_add(1);
        }
    }
    fn audio(&mut self, samples: &[u8]) {
        for &sample in samples {
            self.audio_hash = fnv_byte(self.audio_hash, sample);
            self.audio_samples = self.audio_samples.wrapping_add(1);
        }
    }
}

/// Work identity beyond pixels: audio, completion counts and CPU state.
/// Computed cartridges intentionally share pixels; target checks need both.
pub fn state_digest(vm: &crate::Nes<'_, BenchHost>) -> u32 {
    let host = vm.host();
    let context = vm.context();
    let cpu = &context.cpu;
    let mut hash = host.digest();
    for value in [
        host.audio_hash,
        host.audio_samples,
        host.frames,
        host.lines,
        u32::from(cpu.pc),
        u32::from(cpu.cycles),
    ] {
        for byte in value.to_le_bytes() {
            hash = fnv_byte(hash, byte);
        }
    }
    for byte in [cpu.a, cpu.x, cpu.y, cpu.sp, cpu.status.bits()] {
        hash = fnv_byte(hash, byte);
    }
    for &byte in &context.cpu_ram[..256] {
        hash = fnv_byte(hash, byte);
    }
    hash
}

fn fnv_byte(hash: u32, byte: u8) -> u32 {
    (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME)
}

// $8000: reset setup. Palette loop branch is -6; nametable loop branches are -6/-11.
const BOOT_PREFIX: &[u8] = &[
    0x78, 0xd8, 0xa2, 0xff, 0x9a, 0xa9, 0x00, 0x8d, 0x00, 0x20, 0x8d, 0x01, 0x20, 0xa9, 0x3f, 0x8d,
    0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, 0xa2, 0x20, 0xa9, 0x21, 0x8d, 0x07, 0x20, 0xca, 0xd0,
    0xfa, 0xa9, 0x20, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, 0xa9, 0x01, 0xa0, 0x04, 0xa2,
    0x00, 0x8d, 0x07, 0x20, 0xe8, 0xd0, 0xfa, 0x88, 0xd0, 0xf5,
];

// $803A: copy computed sprite table from $8200-$82FF to CPU RAM page $02.
const OAM_INIT: &[u8] = &[
    0xa2, 0x00, 0xbd, 0x00, 0x82, 0x9d, 0x00, 0x02, 0xe8, 0xd0, 0xf7,
];

// Pulse 1/2, triangle, noise, DMC loop; DMC sample is computed at $C000.
const APU_INIT: &[u8] = &[
    0xa9, 0xbf, 0x8d, 0x00, 0x40, 0xa9, 0x08, 0x8d, 0x01, 0x40, 0xa9, 0x40, 0x8d, 0x02, 0x40, 0xa9,
    0x0f, 0x8d, 0x15, 0x40, 0xa9, 0x08, 0x8d, 0x03, 0x40, 0xa9, 0x7a, 0x8d, 0x04, 0x40, 0xa9, 0x08,
    0x8d, 0x05, 0x40, 0xa9, 0x90, 0x8d, 0x06, 0x40, 0xa9, 0x08, 0x8d, 0x07, 0x40, 0xa9, 0xff, 0x8d,
    0x08, 0x40, 0xa9, 0x30, 0x8d, 0x0a, 0x40, 0xa9, 0x08, 0x8d, 0x0b, 0x40, 0xa9, 0x3f, 0x8d, 0x0c,
    0x40, 0xa9, 0x00, 0x8d, 0x0e, 0x40, 0xa9, 0x08, 0x8d, 0x0f, 0x40, 0xa9, 0x4f, 0x8d, 0x10, 0x40,
    0xa9, 0x40, 0x8d, 0x11, 0x40, 0xa9, 0x00, 0x8d, 0x12, 0x40, 0xa9, 0xff, 0x8d, 0x13, 0x40, 0xa9,
    0x1f, 0x8d, 0x15, 0x40,
];

// $80??: select $2000, enable NMI/rendering, jump to main at $80C0.
const BOOT_TAIL: &[u8] = &[
    0xa9, 0x00, 0x8d, 0x05, 0x20, 0x8d, 0x05, 0x20, 0xa9, 0x80, 0x8d, 0x00, 0x20, 0xa9, 0x1e, 0x8d,
    0x01, 0x20, 0x4c, 0xc0, 0x80,
];

// $80C0: BG/APU increment a zero-page counter; sprite case polls sprite-zero hit.
const BUSY_BG: &[u8] = &[0xe6, 0x00, 0x4c, 0xc0, 0x80];
const BUSY_SPR: &[u8] = &[0x2c, 0x02, 0x20, 0x50, 0xfb, 0xe6, 0x00, 0x4c, 0xc0, 0x80];

// $8100: NMI writes 128 nametable bytes; sprite case adds OAM DMA first.
const NMI_RENDER: &[u8] = &[
    0x48, 0x8a, 0x48, 0x98, 0x48, 0xa9, 0x20, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, 0xa9,
    0x01, 0xa2, 0x80, 0x8d, 0x07, 0x20, 0xca, 0xd0, 0xfa, 0xad, 0x02, 0x20, 0xa9, 0x00, 0x8d, 0x05,
    0x20, 0x8d, 0x05, 0x20, 0x68, 0xa8, 0x68, 0xaa, 0x68, 0x40,
];
const NMI_SPR: &[u8] = &[
    0x48, 0x8a, 0x48, 0x98, 0x48, 0xa9, 0x02, 0x8d, 0x14, 0x40, 0xa9, 0x20, 0x8d, 0x06, 0x20, 0xa9,
    0x00, 0x8d, 0x06, 0x20, 0xa9, 0x01, 0xa2, 0x80, 0x8d, 0x07, 0x20, 0xca, 0xd0, 0xfa, 0xad, 0x02,
    0x20, 0xa9, 0x00, 0x8d, 0x05, 0x20, 0x8d, 0x05, 0x20, 0x68, 0xa8, 0x68, 0xaa, 0x68, 0x40,
];

// Distinct background colors so switching CHR banks changes the indexed output
// (the shared boot code paints every palette entry the same color).
const PALETTE: &[u8] = &[
    0xa9, 0x3f, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, // $3F00
    0xa9, 0x0f, 0x8d, 0x07, 0x20, 0xa9, 0x16, 0x8d, 0x07, 0x20, //
    0xa9, 0x2a, 0x8d, 0x07, 0x20, 0xa9, 0x30, 0x8d, 0x07, 0x20,
];

// MMC1 fixes the last 16 KB bank at $C000. The program lives there and
// serially writes every register ($8000 control, $A000/$C000 CHR, $E000 PRG)
// from a busy loop; CHR bank 0 feeds the background, so pixels change too.
// Code offsets within the bank: boot 0x00, palette 0x3A, mapper setup 0x58,
// tail 0x62, subroutines 0x80/0x8A/0x94/0x9E (control, CHR0, CHR1, PRG),
// main 0xC0, NMI 0x100.
const MMC1_SETUP: &[u8] = &[
    0xa9, 0x80, 0x8d, 0x00, 0x80, // reset the shift register and fix the last bank
    0xa9, 0x1e, 0x20, 0x80, 0xc0, // control = vertical, fixed last bank, 4 KB CHR
];
const MMC1_TAIL: &[u8] = &[
    0xa9, 0x00, 0x8d, 0x05, 0x20, 0x8d, 0x05, 0x20, 0xa9, 0x80, 0x8d, 0x00, 0x20, 0xa9, 0x1e, 0x8d,
    0x01, 0x20, 0x4c, 0xc0, 0xc0,
];
// LDX #5; STA register (bit 0); LSR A; DEX; BNE; RTS.
const fn mmc1_write(register: u16) -> [u8; 10] {
    [
        0xa2,
        0x05,
        0x8d,
        register as u8,
        (register >> 8) as u8,
        0x4a,
        0xca,
        0xd0,
        0xf9,
        0x60,
    ]
}
const MMC1_MAIN: &[u8] = &[
    0xe6, 0x00, 0xa5, 0x00, 0x29, 0x07, 0x20, 0x8a, 0xc0, 0xa5, 0x00, 0x4a, 0x29, 0x07, 0x20, 0x94,
    0xc0, 0xa5, 0x00, 0x29, 0x03, 0x20, 0x9e, 0xc0, 0x4c, 0xc0, 0xc0,
];

// MMC3 fixes the last 8 KB bank at $E000. The program lives there: NMI writes
// bank select/data pairs for CHR R0 and PRG R6 each frame, and an IRQ every
// eighth scanline (sprites use pattern table 1, so A12 rises each line) counts
// itself in $01 and re-arms the counter. Offsets: boot 0x00, OAM copy 0x3A,
// palette 0x45, setup 0x63, main 0xC0, NMI 0x100, IRQ 0x180, sprites 0x200.
const MMC3_OAM_INIT: &[u8] = &[
    0xa2, 0x00, 0xbd, 0x00, 0xe2, 0x9d, 0x00, 0x02, 0xe8, 0xd0, 0xf7,
];
const MMC3_SETUP: &[u8] = &[
    0xa9, 0x00, 0x8d, 0x00, 0xa0, // vertical mirroring
    0xa9, 0x07, 0x8d, 0x00, 0xc0, // IRQ latch: every 8th scanline
    0x8d, 0x01, 0xc0, // reload
    0x8d, 0x01, 0xe0, // enable
    0xa9, 0x00, 0x8d, 0x05, 0x20, 0x8d, 0x05, 0x20, // scroll
    0xa9, 0x88, 0x8d, 0x00, 0x20, // NMI on, sprites from pattern table 1
    0xa9, 0x1e, 0x8d, 0x01, 0x20, // background and sprites on
    0x58, // CLI
    0x4c, 0xc0, 0xe0,
];
const MMC3_MAIN: &[u8] = &[0xe6, 0x00, 0x4c, 0xc0, 0xe0];
// After OAM DMA and the nametable writes, before the register pops.
const MMC3_NMI_BANKS: &[u8] = &[
    0xe6, 0x02, // frame counter
    0xa9, 0x00, 0x8d, 0x00, 0x80, 0xa5, 0x02, 0x0a, 0x29, 0x1e, 0x8d, 0x01,
    0x80, // R0 = counter * 2 & 0x1e
    0xa9, 0x06, 0x8d, 0x00, 0x80, 0xa5, 0x02, 0x29, 0x07, 0x8d, 0x01,
    0x80, // R6 = counter & 7
];
const MMC3_IRQ: &[u8] = &[
    0x48, 0xe6, 0x01, 0x8d, 0x00, 0xe0, 0x8d, 0x01, 0xe0, 0x68, 0x40,
];

fn mmc1_prg_byte(offset: usize) -> u8 {
    let Some(code) = offset.checked_sub(0xc000) else {
        return 0xea;
    };
    let pieces: [(usize, &[u8]); 5] = [
        (0x00, BOOT_PREFIX),
        (0x3a, PALETTE),
        (0x58, MMC1_SETUP),
        (0x62, MMC1_TAIL),
        (0xc0, MMC1_MAIN),
    ];
    for (start, bytes) in pieces {
        if (start..start + bytes.len()).contains(&code) {
            return bytes[code - start];
        }
    }
    for (index, register) in [0x8000_u16, 0xa000, 0xc000, 0xe000].into_iter().enumerate() {
        let start = 0x80 + index * 10;
        if (start..start + 10).contains(&code) {
            return mmc1_write(register)[code - start];
        }
    }
    if (0x100..0x100 + NMI_RENDER.len()).contains(&code) {
        return NMI_RENDER[code - 0x100];
    }
    match offset {
        0xfffa | 0xfffc | 0xfffe => 0x00,
        0xfffb => 0xc1,
        0xfffd | 0xffff => 0xc0,
        _ => 0xea,
    }
}

fn mmc3_prg_byte(offset: usize) -> u8 {
    let Some(code) = offset.checked_sub(0xe000) else {
        return 0xea;
    };
    let pieces: [(usize, &[u8]); 6] = [
        (0x00, BOOT_PREFIX),
        (0x3a, MMC3_OAM_INIT),
        (0x45, PALETTE),
        (0x63, MMC3_SETUP),
        (0xc0, MMC3_MAIN),
        (0x180, MMC3_IRQ),
    ];
    for (start, bytes) in pieces {
        if (start..start + bytes.len()).contains(&code) {
            return bytes[code - start];
        }
    }
    // The sprite NMI with the bank writes spliced in before its pops.
    let split = NMI_SPR.len() - 6;
    if (0x100..0x100 + split).contains(&code) {
        return NMI_SPR[code - 0x100];
    }
    let banks = 0x100 + split;
    if (banks..banks + MMC3_NMI_BANKS.len()).contains(&code) {
        return MMC3_NMI_BANKS[code - banks];
    }
    let pops = banks + MMC3_NMI_BANKS.len();
    if (pops..pops + 6).contains(&code) {
        return NMI_SPR[split + code - pops];
    }
    if (0x200..0x300).contains(&code) {
        return sprite_byte(code - 0x200);
    }
    match offset {
        0xfffa => 0x00,
        0xfffb => 0xe1,
        0xfffc => 0x00,
        0xfffd => 0xe0,
        0xfffe => 0x80,
        0xffff => 0xe1,
        _ => 0xea,
    }
}

fn sprite_byte(byte: usize) -> u8 {
    let sprite = byte / 4;
    match byte & 3 {
        0 => 16 + (sprite / 8) as u8 * 24,
        1 => 1,
        2 => 0,
        _ => 8 + (sprite % 8) as u8 * 30,
    }
}

fn prg_byte(case: BenchCase, offset: usize) -> u8 {
    match case {
        BenchCase::BusyMmc1 => return mmc1_prg_byte(offset),
        BenchCase::BusyMmc3 => return mmc3_prg_byte(offset),
        _ => {}
    }
    if offset < BOOT_PREFIX.len() {
        return BOOT_PREFIX[offset];
    }
    let mut cursor = BOOT_PREFIX.len();
    if case == BenchCase::BusySpr {
        if offset < cursor + OAM_INIT.len() {
            return OAM_INIT[offset - cursor];
        }
        cursor += OAM_INIT.len();
    }
    if case == BenchCase::BusyApu {
        if offset < cursor + APU_INIT.len() {
            return APU_INIT[offset - cursor];
        }
        cursor += APU_INIT.len();
    }
    if offset < cursor + BOOT_TAIL.len() {
        return BOOT_TAIL[offset - cursor];
    }
    if case != BenchCase::BusySpr && (0xc0..0xc0 + BUSY_BG.len()).contains(&offset) {
        return BUSY_BG[offset - 0xc0];
    }
    if case == BenchCase::BusySpr && (0xc0..0xc0 + BUSY_SPR.len()).contains(&offset) {
        return BUSY_SPR[offset - 0xc0];
    }
    if case == BenchCase::BusySpr && (0x100..0x100 + NMI_SPR.len()).contains(&offset) {
        return NMI_SPR[offset - 0x100];
    }
    if case == BenchCase::BusyApu && offset == 0x100 {
        return 0x40; // RTI; main never waits for NMI.
    }
    if (0x100..0x100 + NMI_RENDER.len()).contains(&offset) {
        return NMI_RENDER[offset - 0x100];
    }
    if case == BenchCase::BusySpr && (0x200..0x300).contains(&offset) {
        return sprite_byte(offset - 0x200);
    }
    if (0x7ffa..=0x7fff).contains(&offset) {
        return match offset {
            0x7ffa | 0x7ffc | 0x7ffe => 0x00,
            0x7ffb | 0x7fff => 0x81,
            0x7ffd => 0x80,
            _ => 0,
        };
    }
    if case == BenchCase::BusyApu && offset >= 0x4000 {
        return if offset & 1 == 0 { 0xaa } else { 0x55 };
    }
    0xea
}

fn chr_byte(address: usize) -> u8 {
    let tile = address / 16;
    let row = address & 7;
    let plane = (address >> 3) & 1;
    if tile == 1 && plane == 0 && row < 8 {
        0xff
    } else if tile > 1 {
        (address as u8).rotate_left((tile & 7) as u32) ^ 0x5a
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::Nes;
    use std::boxed::Box;

    #[derive(Default)]
    struct CoreSnapshot {
        boot_progressed: bool,
        sprite_poll_progressed: bool,
        sprite_oam_initialized: bool,
        apu_channels_progressed: bool,
        mapper_number: u16,
        zero_page: [u8; 3],
    }

    fn run(case: BenchCase, frames: u32) -> (u32, u32, u32, u32, u32, CoreSnapshot) {
        let context = crate::instance::HostContext::new(BenchHost::new(case));
        let mut slot = Box::<Nes<'_, BenchHost>>::new_uninit();
        let vm =
            unsafe { Nes::init_in_place(&mut slot, &context) }.expect("bench NROM initializes");
        for _ in 0..frames {
            vm.run_frame();
        }
        let digest = vm.host().digest();
        let lines = vm.host().lines;
        let completed_frames = vm.host().frames;
        let audio_hash = vm.host().audio_hash;
        let audio_samples = vm.host().audio_samples;
        let core = vm.context();
        let snapshot = CoreSnapshot {
            boot_progressed: core.ppu.mask.bits() & 0x18 == 0x18
                && match case.mapper() {
                    0 => (0x80c0..=0x80c8).contains(&core.cpu.pc),
                    1 => (0xc000..0xc200).contains(&core.cpu.pc),
                    _ => (0xe000..0xe200).contains(&core.cpu.pc),
                },
            mapper_number: core.cart.rom.mapper_number,
            zero_page: [core.cpu_ram[0], core.cpu_ram[1], core.cpu_ram[2]],
            sprite_poll_progressed: core.cpu_ram[0] != 0,
            sprite_oam_initialized: core.cpu_ram[0x200..0x204] == [16, 1, 0, 8]
                && core.cpu_ram[0x220..0x224] == [40, 1, 0, 8]
                && core.ppu.oam.bytes()[..4] == [16, 1, 0, 8]
                && core.ppu.oam.bytes()[28..32] == [16, 1, 0, 218]
                && core.ppu.oam.bytes()[32..36] == [40, 1, 0, 8]
                && core.ppu.oam.bytes()[252..256] == [184, 1, 0, 218],
            apu_channels_progressed: core.apu.status.0 & 0x1f == 0x1f
                && core.apu.pulse1.length_counter > 0
                && core.apu.pulse2.length_counter > 0
                && core.apu.triangle.length_counter > 0
                && core.apu.noise.length_counter > 0
                && core.apu.triangle.linear_counter > 0
                && core.apu.pulse1.phase_acc != 0
                && core.apu.pulse2.phase_acc != 0
                && core.apu.triangle.phase_acc != 0
                && core.apu.noise.lfsr != 1
                && core.apu.dmc.control0.0 & 0x40 == 0x40
                && core.apu.dmc.cur_address > 0xc000
                && core.apu.dmc.bytes_remaining > 0,
        };
        let _ = vm;
        unsafe { slot.assume_init_drop() };
        (
            digest,
            lines,
            completed_frames,
            audio_hash,
            audio_samples,
            snapshot,
        )
    }

    #[test]
    fn cases_render_240_lines_and_digest_repeatably() {
        for case in BenchCase::ALL {
            let (digest_a, lines, frames, _, _, core) = run(case, 3);
            assert!(
                core.boot_progressed,
                "main loop must execute with rendering on"
            );
            let (digest_b, _, _, _, _, _) = run(case, 3);
            assert_eq!(lines, 720, "{} lines", case.name());
            assert_eq!(frames, 3, "{} frames", case.name());
            assert_ne!(digest_a, 0, "{} output digest", case.name());
            assert_eq!(digest_a, digest_b, "{} is deterministic", case.name());
            std::println!("bench {} digest={digest_a:08x}", case.name());
        }
    }

    #[test]
    fn sprite_case_populates_oam_and_poll_loop_progresses() {
        let (_, lines, _, _, _, core) = run(BenchCase::BusySpr, 3);
        assert!(
            core.sprite_poll_progressed,
            "sprite-zero poll loop progressed"
        );
        assert!(
            core.sprite_oam_initialized,
            "sprite data and OAM initialized"
        );
        assert_eq!(lines, 720);
    }

    #[test]
    fn apu_case_runs_all_channels_and_looping_dmc() {
        let (_, _, _, audio_hash, audio_samples, core) = run(BenchCase::BusyApu, 80);
        assert!(core.apu_channels_progressed, "all APU channels progressed");
        assert_ne!(audio_samples, 0);
        assert_ne!(audio_hash, FNV_OFFSET);
    }

    #[test]
    fn mapper_cases_use_their_mapper_and_exercise_it() {
        for (case, mapper) in [(BenchCase::BusyMmc1, 1), (BenchCase::BusyMmc3, 4)] {
            let mut host = BenchHost::new(case);
            assert_eq!(case.mapper(), mapper);
            assert_eq!(host.rom_read(6) >> 4, mapper);
            let (digest_a, _, _, _, _, core) = run(case, 3);
            let (digest_b, _, _, _, _, _) = run(case, 4);
            assert_eq!(u16::from(mapper), core.mapper_number, "{}", case.name());
            assert_ne!(core.zero_page[0], 0, "{} main loop runs", case.name());
            assert_ne!(digest_a, digest_b, "{} banks change pixels", case.name());
        }
        // Mapper-0 headers are unchanged.
        assert_eq!(BenchHost::new(BenchCase::BusyBg).rom_read(6), 0);
    }

    #[test]
    fn mmc3_case_takes_scanline_irqs_and_frame_bank_writes() {
        let (_, _, _, _, _, core) = run(BenchCase::BusyMmc3, 3);
        // About 30 IRQs per frame, one NMI bank update per frame.
        assert!(core.zero_page[1] >= 60, "irq count {}", core.zero_page[1]);
        assert_eq!(core.zero_page[2], 3);
    }

    #[test]
    fn bytecode_branches_and_startup_fit_before_main() {
        assert_eq!(BOOT_PREFIX.len(), 58);
        assert_eq!(&BOOT_PREFIX[31..33], &[0xd0, 0xfa]);
        assert_eq!(&BOOT_PREFIX[56..58], &[0xd0, 0xf5]);
        assert_eq!(OAM_INIT.len(), 11);
        assert_eq!(&OAM_INIT[9..11], &[0xd0, 0xf7]);
        assert_eq!(&BUSY_SPR[3..5], &[0x50, 0xfb]);
        for (i, &byte) in BUSY_SPR.iter().enumerate() {
            assert_eq!(
                prg_byte(BenchCase::BusySpr, 0xc0 + i),
                byte,
                "sprite main dispatch"
            );
        }
        assert_eq!(prg_byte(BenchCase::BusyBg, 0xc0), 0xe6);
        assert_eq!(prg_byte(BenchCase::BusyApu, 0xc0), 0xe6);
        assert_eq!(&NMI_RENDER[23..25], &[0xd0, 0xfa]);
        assert_eq!(&NMI_SPR[28..30], &[0xd0, 0xfa]);
        assert_eq!(prg_byte(BenchCase::BusySpr, 0x105), 0xa9);
        assert_eq!(prg_byte(BenchCase::BusySpr, 0x106), 0x02);
        assert_eq!(prg_byte(BenchCase::BusyApu, 0x100), 0x40);
        assert_eq!(MMC1_SETUP.len(), 10);
        assert_eq!(MMC1_TAIL.len(), 21);
        assert_eq!(PALETTE.len(), 30);
        assert_eq!(0x3a + PALETTE.len(), 0x58);
        assert_eq!(0x58 + MMC1_SETUP.len(), 0x62);
        assert!(0x62 + MMC1_TAIL.len() <= 0x80);
        assert!(0x9e + mmc1_write(0xe000).len() <= 0xc0);
        assert_eq!(&mmc1_write(0xa000)[7..9], &[0xd0, 0xf9]);
        assert_eq!(&MMC3_OAM_INIT[9..11], &[0xd0, 0xf7]);
        assert_eq!(0x45 + PALETTE.len(), 0x63);
        assert!(0x63 + MMC3_SETUP.len() <= 0xc0);
        assert_eq!(MMC3_NMI_BANKS.len(), 27);
        assert!(0x100 + NMI_SPR.len() + MMC3_NMI_BANKS.len() <= 0x180);
        assert!(0x180 + MMC3_IRQ.len() <= 0x200);
        for case in BenchCase::ALL {
            if case.mapper() != 0 {
                continue;
            }
            let mut startup_end = BOOT_PREFIX.len();
            if case == BenchCase::BusySpr {
                startup_end += OAM_INIT.len();
            }
            if case == BenchCase::BusyApu {
                startup_end += APU_INIT.len();
            }
            startup_end += BOOT_TAIL.len();
            assert!(startup_end <= 0xc0, "{} overlaps main", case.name());
        }
    }
}
