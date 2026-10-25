/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::ffi::c_void;

use crate::cartridge::Region;
use crate::nes::nes_t;

/// Synchronous outputs owned by one NES context.
///
/// `data` must stay valid while context can call callbacks. Callbacks execute
/// serially on emulation caller and may borrow provided slices only until return.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct OutputCallbacks {
    pub data: *mut c_void,
    pub line: Option<unsafe fn(*mut c_void, u16, &[u8; 256], u8)>,
    pub audio: Option<unsafe fn(*mut c_void, &[u8])>,
    pub frame: Option<unsafe fn(*mut c_void, *mut nes_t)>,
}

pub const BASELINE_PALETTE: [u32; 64] = [
    0xff757575 as ::core::ffi::c_uint,
    0xff271b8f as ::core::ffi::c_uint,
    0xff0000ab as ::core::ffi::c_uint,
    0xff47009f as ::core::ffi::c_uint,
    0xff8f0077 as ::core::ffi::c_uint,
    0xffab0013 as ::core::ffi::c_uint,
    0xffa70000 as ::core::ffi::c_uint,
    0xff7f0b00 as ::core::ffi::c_uint,
    0xff432f00 as ::core::ffi::c_uint,
    0xff004700 as ::core::ffi::c_uint,
    0xff005100 as ::core::ffi::c_uint,
    0xff003f17 as ::core::ffi::c_uint,
    0xff1b3f5f as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xffbcbcbc as ::core::ffi::c_uint,
    0xff0073ef as ::core::ffi::c_uint,
    0xff233bef as ::core::ffi::c_uint,
    0xff8300f3 as ::core::ffi::c_uint,
    0xffbf00bf as ::core::ffi::c_uint,
    0xffe7005b as ::core::ffi::c_uint,
    0xffdb2b00 as ::core::ffi::c_uint,
    0xffcb4f0f as ::core::ffi::c_uint,
    0xff8b7300 as ::core::ffi::c_uint,
    0xff009700 as ::core::ffi::c_uint,
    0xff00ab00 as ::core::ffi::c_uint,
    0xff00933b as ::core::ffi::c_uint,
    0xff00838b as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xffffffff as ::core::ffi::c_uint,
    0xff3fbfff as ::core::ffi::c_uint,
    0xff5f97ff as ::core::ffi::c_uint,
    0xffa78bfd as ::core::ffi::c_uint,
    0xfff77bff as ::core::ffi::c_uint,
    0xffff77b7 as ::core::ffi::c_uint,
    0xffff7763 as ::core::ffi::c_uint,
    0xffff9b3b as ::core::ffi::c_uint,
    0xfff3bf3f as ::core::ffi::c_uint,
    0xff83d313 as ::core::ffi::c_uint,
    0xff4fdf4b as ::core::ffi::c_uint,
    0xff58f898 as ::core::ffi::c_uint,
    0xff00ebdb as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xffffffff as ::core::ffi::c_uint,
    0xffabe7ff as ::core::ffi::c_uint,
    0xffc7d7ff as ::core::ffi::c_uint,
    0xffd7cbff as ::core::ffi::c_uint,
    0xffffc7ff as ::core::ffi::c_uint,
    0xffffc7db as ::core::ffi::c_uint,
    0xffffbfb3 as ::core::ffi::c_uint,
    0xffffdbab as ::core::ffi::c_uint,
    0xffffe7a3 as ::core::ffi::c_uint,
    0xffe3ffa3 as ::core::ffi::c_uint,
    0xffabf3bf as ::core::ffi::c_uint,
    0xffb3ffcf as ::core::ffi::c_uint,
    0xff9ffff3 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
    0xff000000 as ::core::ffi::c_uint,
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
    use crate::{nes, nes_cpu, nes_rom};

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
        lines_this_frame: usize,
        frame_line_counts: Vec<usize>,
        audio_events: usize,
        audio_samples: usize,
        line_hashes: Vec<u64>,
        audio_hash: u64,
        bad_line: bool,
    }

    unsafe fn line(data: *mut c_void, y: u16, indices: &[u8; 256], mask: u8) {
        let probe = &mut *(data as *mut Probe);
        probe.lines += 1;
        probe.bad_line |= y as usize != probe.lines_this_frame;
        probe.lines_this_frame += 1;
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
    }

    unsafe fn audio(data: *mut c_void, samples: &[u8]) {
        let probe = &mut *(data as *mut Probe);
        probe.audio_events += 1;
        probe.audio_samples += samples.len();
        for sample in samples {
            probe.audio_hash = (probe.audio_hash ^ *sample as u64).wrapping_mul(0x100000001b3);
        }
    }

    unsafe fn frame(data: *mut c_void, _nes: *mut nes::nes_t) {
        let probe = &mut *(data as *mut Probe);
        probe.bad_line |= probe.lines_this_frame != 240;
        probe.frame_line_counts.push(probe.lines_this_frame);
        probe.lines_this_frame = 0;
        probe.frames += 1;
    }

    unsafe fn make_context(rom: &[u8], probe: &mut Probe) -> *mut nes::nes_t {
        let context = nes::nes_init();
        assert!(!context.is_null());
        assert_eq!(nes_rom::nes_load_rom(context, rom.as_ptr()), nes::NES_OK);
        nes_cpu::nes_cpu_reset(context);
        (*context).nes_ppu.palette_indexes[0] = probe.expected_index;
        (*context).nes_ppu.c2rust_unnamed_0.ppu_mask = probe.expected_mask;
        (*context).output = OutputCallbacks {
            data: probe as *mut Probe as *mut c_void,
            line: Some(line),
            audio: Some(audio),
            frame: Some(frame),
        };
        context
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
        let mut first = Probe {
            expected_index: 0x15,
            expected_mask: 0xe1,
            ..Probe::default()
        };
        let mut second = Probe {
            expected_index: 0x2a,
            expected_mask: 0x20,
            ..Probe::default()
        };
        let (first_nes, second_nes) = unsafe {
            (
                make_context(&rom, &mut first),
                make_context(&rom, &mut second),
            )
        };
        assert_ne!(unsafe { (*first_nes).output.data }, unsafe {
            (*second_nes).output.data
        });

        let (mut first_remainder, mut second_remainder) = (0, 0);
        for _ in 0..3 {
            unsafe {
                first_remainder = nes::run_frame(first_nes, first_remainder);
                second_remainder = nes::run_frame(second_nes, second_remainder);
            }
        }

        for probe in [&first, &second] {
            assert_eq!(probe.lines, 3 * 240);
            assert_eq!(probe.frames, 3);
            assert_eq!(probe.frame_line_counts, [240, 240, 240]);
            assert_eq!(probe.audio_events, 3);
            assert_eq!(probe.audio_samples, 3 * 735);
            assert!(!probe.bad_line);
        }
        assert_eq!(first.expected_index, 0x15);
        assert_eq!(second.expected_index, 0x2a);

        unsafe {
            nes_rom::nes_unload_rom(first_nes);
            nes_rom::nes_unload_rom(second_nes);
            nes::nes_deinit(first_nes);
            nes::nes_deinit(second_nes);
        }
    }

    #[test]
    fn resumable_scanlines_match_frame_execution_for_ntsc_and_pal() {
        fn compare_region(region: Region) {
            let rom = synthetic_nrom();
            let mut stepped_probe = Probe::default();
            let mut frame_probe = Probe::default();
            let (stepped_nes, frame_nes) = unsafe {
                (
                    make_context(&rom, &mut stepped_probe),
                    make_context(&rom, &mut frame_probe),
                )
            };
            if region == Region::Pal {
                unsafe {
                    nes::nes_timing_set_pal(stepped_nes);
                    nes::nes_timing_set_pal(frame_nes);
                }
            }

            let mut stepper = nes::FrameStepper::new(0);
            let mut frame_remainder = 0;
            for frame_index in 0..3 {
                for line in 0..240 {
                    let complete = unsafe { nes::step_scanline(stepped_nes, &mut stepper) };
                    assert_eq!(complete, line == 239);
                    assert_eq!(unsafe { (*stepped_nes).scanline }, (line + 1) as u16);
                    std::thread::yield_now();
                }

                frame_remainder = unsafe { nes::run_frame(frame_nes, frame_remainder) };
                assert_eq!(stepper.dot_remainder, frame_remainder);
                let expected_remainders = match region {
                    Region::Ntsc => [2, 1, 0],
                    Region::Pal => [8, 0, 8],
                };
                assert_eq!(stepper.dot_remainder, expected_remainders[frame_index]);
                unsafe {
                    let stepped_cpu = &(*stepped_nes).nes_cpu;
                    let frame_cpu = &(*frame_nes).nes_cpu;
                    assert_eq!(stepped_cpu.PC, frame_cpu.PC);
                    assert_eq!(stepped_cpu.cycles, frame_cpu.cycles);
                    assert_eq!(stepped_cpu.cpu_ram, frame_cpu.cpu_ram);
                }
                assert!(!stepper.in_frame);
                assert_eq!(stepped_probe.frames, frame_index + 1);
                assert_eq!(frame_probe.frames, frame_index + 1);
                assert_eq!(
                    &stepped_probe.line_hashes[frame_index * 240..(frame_index + 1) * 240],
                    &frame_probe.line_hashes[frame_index * 240..(frame_index + 1) * 240]
                );
                assert_eq!(stepped_probe.audio_hash, frame_probe.audio_hash);
            }

            for probe in [&stepped_probe, &frame_probe] {
                assert_eq!(probe.lines, 3 * 240);
                assert_eq!(probe.frame_line_counts, [240, 240, 240]);
                assert_eq!(probe.audio_events, 3);
                let samples_per_frame = unsafe { (*stepped_nes).timing.samples_per_frame as usize };
                assert_eq!(probe.audio_samples, 3 * samples_per_frame);
                assert!(!probe.bad_line);
            }

            unsafe {
                nes_rom::nes_unload_rom(stepped_nes);
                nes_rom::nes_unload_rom(frame_nes);
                nes::nes_deinit(stepped_nes);
                nes::nes_deinit(frame_nes);
            }
        }

        compare_region(Region::Ntsc);
        compare_region(Region::Pal);
    }

    #[no_mangle]
    unsafe extern "C" fn nes_initex(_nes: *mut nes::nes_t) -> i32 {
        0
    }

    #[no_mangle]
    unsafe extern "C" fn nes_deinitex(_nes: *mut nes::nes_t) -> i32 {
        0
    }
}
