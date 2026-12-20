/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::cartridge::Region;

/// One fetched background row. Fetches and mapper hooks remain on the caller;
/// the worker consumes only these copied bitplanes and palette selections.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub(crate) struct TileRow {
    pub lo: u8,
    pub hi: u8,
    pub palette: u8,
}

/// Immutable input to pixel generation for one scanline. No live core, host,
/// mapper or cartridge references may escape to the pixel worker.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct LineJob {
    // Keep palette snapshot aligned instead of placing it after 101 tile bytes.
    pub(crate) palette_indexes: [u8; 32],
    pub(crate) background: [TileRow; 33],
    pub(crate) fine_x: u8,
    pub mask: u8,
    pub(crate) sprites: crate::nes::SpriteLine,
}

impl LineJob {
    /// A line of backdrop only (background and sprites off), in palette
    /// entry 0 = `index`.
    pub fn backdrop(index: u8, mask: u8) -> Self {
        let mut job = Self::default();
        job.palette_indexes[0] = index;
        job.mask = mask & !0x18;
        job
    }
}

impl Default for LineJob {
    fn default() -> Self {
        Self {
            background: [TileRow::default(); 33],
            fine_x: 0,
            mask: 0,
            palette_indexes: [0; 32],
            sprites: crate::nes::SpriteLine::default(),
        }
    }
}

pub const BASELINE_PALETTE: [u32; 64] = [
    0xff757575_u32,
    0xff271b8f_u32,
    0xff0000ab_u32,
    0xff47009f_u32,
    0xff8f0077_u32,
    0xffab0013_u32,
    0xffa70000_u32,
    0xff7f0b00_u32,
    0xff432f00_u32,
    0xff004700_u32,
    0xff005100_u32,
    0xff003f17_u32,
    0xff1b3f5f_u32,
    0xff000000_u32,
    0xff000000_u32,
    0xff000000_u32,
    0xffbcbcbc_u32,
    0xff0073ef_u32,
    0xff233bef_u32,
    0xff8300f3_u32,
    0xffbf00bf_u32,
    0xffe7005b_u32,
    0xffdb2b00_u32,
    0xffcb4f0f_u32,
    0xff8b7300_u32,
    0xff009700_u32,
    0xff00ab00_u32,
    0xff00933b_u32,
    0xff00838b_u32,
    0xff000000_u32,
    0xff000000_u32,
    0xff000000_u32,
    0xffffffff_u32,
    0xff3fbfff_u32,
    0xff5f97ff_u32,
    0xffa78bfd_u32,
    0xfff77bff_u32,
    0xffff77b7_u32,
    0xffff7763_u32,
    0xffff9b3b_u32,
    0xfff3bf3f_u32,
    0xff83d313_u32,
    0xff4fdf4b_u32,
    0xff58f898_u32,
    0xff00ebdb_u32,
    0xff000000_u32,
    0xff000000_u32,
    0xff000000_u32,
    0xffffffff_u32,
    0xffabe7ff_u32,
    0xffc7d7ff_u32,
    0xffd7cbff_u32,
    0xffffc7ff_u32,
    0xffffc7db_u32,
    0xffffbfb3_u32,
    0xffffdbab_u32,
    0xffffe7a3_u32,
    0xffe3ffa3_u32,
    0xffabf3bf_u32,
    0xffb3ffcf_u32,
    0xff9ffff3_u32,
    0xff000000_u32,
    0xff000000_u32,
    0xff000000_u32,
];

/// Return existing upstream ARGB color for native six-bit palette index.
pub const fn baseline_rgb(index: u8) -> u32 {
    BASELINE_PALETTE[(index & 0x3f) as usize]
}

/// Convert six-bit PPU color and PPUMASK to deterministic ARGB output.
///
/// Emphasis attenuation is an RGB approximation over the existing palette,
/// not a claim of analog NES color accuracy. Each other emphasized channel
/// scales this channel by 3/4; two scale by 9/16.
pub const fn rgb(index: u8, mask: u8, region: Region) -> u32 {
    let palette_index = if mask & 1 != 0 {
        index & 0x30
    } else {
        index & 0x3f
    };
    let color = baseline_rgb(palette_index);
    let mut tint = (mask >> 5) & 7;
    if let Region::Pal = region {
        tint = (tint & 4) | ((tint & 1) << 1) | ((tint & 2) >> 1);
    }

    let red = (color >> 16) & 0xff;
    let green = (color >> 8) & 0xff;
    let blue = color & 0xff;
    let other_red = ((tint >> 1) & 1) + ((tint >> 2) & 1);
    let other_green = (tint & 1) + ((tint >> 2) & 1);
    let other_blue = (tint & 1) + ((tint >> 1) & 1);
    let red = attenuate(red, other_red);
    let green = attenuate(green, other_green);
    let blue = attenuate(blue, other_blue);

    0xff00_0000 | (red << 16) | (green << 8) | blue
}

const fn attenuate(channel: u32, emphasized_others: u8) -> u32 {
    let factor = if emphasized_others == 0 {
        16
    } else if emphasized_others == 1 {
        12
    } else {
        9
    };
    channel * factor / 16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::{Host, HostContext, Nes, NesStorage};
    use crate::nes;
    use core::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn mask_zero_preserves_baseline_palette() {
        for index in 0..64 {
            assert_eq!(rgb(index, 0, Region::Ntsc), baseline_rgb(index));
        }
    }

    #[test]
    fn grayscale_masks_all_palette_indexes() {
        for index in 0..64 {
            assert_eq!(rgb(index, 1, Region::Ntsc), baseline_rgb(index & 0x30));
        }
    }

    #[test]
    fn white_emphasis_tables_are_literal() {
        const NTSC: [u32; 8] = [
            0xffff_ffff,
            0xffff_bfbf,
            0xffbf_ffbf,
            0xffbf_bf8f,
            0xffbf_bfff,
            0xffbf_8fbf,
            0xff8f_bfbf,
            0xff8f_8f8f,
        ];
        const PAL: [u32; 8] = [
            0xffff_ffff,
            0xffbf_ffbf,
            0xffff_bfbf,
            0xffbf_bf8f,
            0xffbf_bfff,
            0xff8f_bfbf,
            0xffbf_8fbf,
            0xff8f_8f8f,
        ];
        for tint in 0..8 {
            assert_eq!(rgb(0x30, tint << 5, Region::Ntsc), NTSC[tint as usize]);
            assert_eq!(rgb(0x30, tint << 5, Region::Pal), PAL[tint as usize]);
        }
    }

    #[test]
    fn grayscale_and_emphasis_compose() {
        assert_eq!(rgb(0x3f, 0x21, Region::Ntsc), 0xffff_bfbf);
    }
    #[derive(Default)]
    struct Probe {
        expected_index: u8,
        expected_mask: u8,
        lines: usize,
        frames: usize,
        lineshis_frame: usize,
        frame_line_counts: Vec<usize>,
        audio_events: usize,
        audio_samples: usize,
        line_hashes: Vec<u64>,
        audio_hash: u64,
        bad_line: bool,
    }

    /// Records output into its probe. The test ROM never touches RAM.
    struct ProbeHost {
        rom: Vec<u8>,
        probe: Rc<RefCell<Probe>>,
    }

    impl Host for ProbeHost {
        fn rom_len(&self) -> u32 {
            self.rom.len() as u32
        }
        fn rom_read(&mut self, offset: u32) -> u8 {
            self.rom[offset as usize]
        }
        fn prg_ram_len(&self) -> u32 {
            8192
        }
        fn prg_ram_read(&mut self, _offset: u16) -> u8 {
            0
        }
        fn prg_ram_write(&mut self, _offset: u16, _value: u8) {}
        fn chr_ram_len(&self) -> u32 {
            8192
        }
        fn chr_ram_read(&mut self, _offset: u32) -> u8 {
            0
        }
        fn chr_ram_write(&mut self, _offset: u32, _value: u8) {}
        fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
            let mut probe = self.probe.borrow_mut();
            probe.lines += 1;
            probe.bad_line |= y as usize != probe.lineshis_frame;
            probe.lineshis_frame += 1;
            probe.bad_line |= mask != probe.expected_mask;
            probe.bad_line |= indices.iter().any(|index| *index != probe.expected_index);
            let mut hash = 0xcbf29ce484222325u64;
            for byte in [y as u8, (y >> 8) as u8, mask]
                .into_iter()
                .chain(indices.iter().copied())
            {
                hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
            }
            probe.line_hashes.push(hash);
            if y == 239 {
                let frame_lines = probe.lineshis_frame;
                probe.bad_line |= frame_lines != 240;
                probe.frame_line_counts.push(frame_lines);
                probe.lineshis_frame = 0;
                probe.frames += 1;
            }
        }
        fn audio(&mut self, samples: &[u8]) {
            let mut probe = self.probe.borrow_mut();
            probe.audio_events += 1;
            probe.audio_samples += samples.len();
            for sample in samples {
                probe.audio_hash = (probe.audio_hash ^ *sample as u64).wrapping_mul(0x100000001b3);
            }
        }
    }

    fn probe_context(rom: &[u8], probe: &Rc<RefCell<Probe>>) -> HostContext<ProbeHost> {
        HostContext::new(ProbeHost {
            rom: rom.to_vec(),
            probe: Rc::clone(probe),
        })
    }

    fn prime(instance: &mut Nes<'_, ProbeHost>, probe: &Rc<RefCell<Probe>>) {
        let (core, _) = instance.core_and_stepper_mut();
        core.ppu.palette_indexes[0] = probe.borrow().expected_index;
        core.ppu.mask = crate::registers::PpuMask::from_bits(probe.borrow().expected_mask);
    }

    fn synthetic_nrom() -> Vec<u8> {
        let mut rom = vec![0; 16 + 16_384 + 8_192];
        rom[..4].copy_from_slice(b"NES\x1a");
        rom[4] = 1;
        rom[5] = 1;
        let prg = &mut rom[16..16 + 16_384];
        prg[..3].copy_from_slice(&[0x4c, 0x00, 0x80]); // JMP $8000
        for vector in [0x3ffa, 0x3ffc, 0x3ffe] {
            prg[vector] = 0x00;
            prg[vector + 1] = 0x80;
        }
        rom
    }

    #[test]
    fn frame_output_is_per_context_and_preserves_native_line_data() {
        let rom = synthetic_nrom();
        let first = Rc::new(RefCell::new(Probe {
            expected_index: 0x15,
            expected_mask: 0xe1,
            ..Probe::default()
        }));
        let second = Rc::new(RefCell::new(Probe {
            expected_index: 0x2a,
            expected_mask: 0x20,
            ..Probe::default()
        }));
        let first_host = probe_context(&rom, &first);
        let second_host = probe_context(&rom, &second);
        let (mut first_storage, mut second_storage) = (NesStorage::new(), NesStorage::new());
        let first_nes = first_storage.initialize(&first_host).unwrap();
        let second_nes = second_storage.initialize(&second_host).unwrap();
        prime(first_nes, &first);
        prime(second_nes, &second);

        for _ in 0..3 {
            first_nes.run_frame();
            second_nes.run_frame();
        }

        for probe in [&first, &second] {
            let probe = probe.borrow();
            assert_eq!(probe.lines, 3 * 240);
            assert_eq!(probe.frames, 3);
            assert_eq!(probe.frame_line_counts, [240, 240, 240]);
            assert_eq!(probe.audio_events, 3);
            assert_eq!(probe.audio_samples, 3 * 735);
            assert!(!probe.bad_line);
        }
        assert_eq!(first.borrow().expected_index, 0x15);
        assert_eq!(second.borrow().expected_index, 0x2a);
    }

    #[test]
    fn resumable_scanlines_match_frame_execution_for_ntsc_and_pal() {
        fn compare_region(region: Region) {
            let rom = synthetic_nrom();
            let stepped_probe = Rc::new(RefCell::new(Probe::default()));
            let frame_probe = Rc::new(RefCell::new(Probe::default()));
            let stepped_host = probe_context(&rom, &stepped_probe);
            let frame_host = probe_context(&rom, &frame_probe);
            let (mut stepped_storage, mut frame_storage) = (NesStorage::new(), NesStorage::new());
            let stepped_nes = stepped_storage.initialize(&stepped_host).unwrap();
            let frame_nes = frame_storage.initialize(&frame_host).unwrap();
            prime(stepped_nes, &stepped_probe);
            prime(frame_nes, &frame_probe);
            if region == Region::Pal {
                nes::nes_timing_set_pal(&mut stepped_nes.core_and_stepper_mut().0.timing);
                nes::nes_timing_set_pal(&mut frame_nes.core_and_stepper_mut().0.timing);
            }

            let mut frame_remainder = 0;
            for frame_index in 0..3 {
                for line in 0..240 {
                    let complete = stepped_nes.step_scanline();
                    assert_eq!(complete, line == 239);
                    assert_eq!(stepped_nes.context().scanline, (line + 1) as u16);
                    std::thread::yield_now();
                }

                frame_remainder =
                    nes::run_frame(frame_nes.core_and_stepper_mut().0, frame_remainder);
                let stepper_remainder = stepped_nes.core_and_stepper_mut().1.dot_remainder;
                assert_eq!(stepper_remainder, frame_remainder);
                let expected_remainders = match region {
                    Region::Ntsc => [2, 1, 0],
                    Region::Pal => [8, 0, 8],
                };
                assert_eq!(stepper_remainder, expected_remainders[frame_index]);
                let stepped_cpu = &stepped_nes.context().cpu;
                let frame_cpu = &frame_nes.context().cpu;
                assert_eq!(stepped_cpu.pc, frame_cpu.pc);
                assert_eq!(stepped_cpu.cycles, frame_cpu.cycles);
                assert_eq!(stepped_nes.context().cpu_ram, frame_nes.context().cpu_ram);
                assert!(!stepped_nes.core_and_stepper_mut().1.in_frame);
                assert_eq!(stepped_probe.borrow().frames, frame_index + 1);
                assert_eq!(frame_probe.borrow().frames, frame_index + 1);
                assert_eq!(
                    &stepped_probe.borrow().line_hashes[frame_index * 240..(frame_index + 1) * 240],
                    &frame_probe.borrow().line_hashes[frame_index * 240..(frame_index + 1) * 240]
                );
                assert_eq!(
                    stepped_probe.borrow().audio_hash,
                    frame_probe.borrow().audio_hash
                );
            }

            for probe in [&stepped_probe, &frame_probe] {
                let probe = probe.borrow();
                assert_eq!(probe.lines, 3 * 240);
                assert_eq!(probe.frame_line_counts, [240, 240, 240]);
                assert_eq!(probe.audio_events, 3);
                let samples_per_frame = stepped_nes.context().timing.samples_per_frame as usize;
                assert_eq!(probe.audio_samples, 3 * samples_per_frame);
                assert!(!probe.bad_line);
            }
        }

        compare_region(Region::Ntsc);
        compare_region(Region::Pal);
    }
}
