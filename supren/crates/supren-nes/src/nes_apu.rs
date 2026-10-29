/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::dmc_t;
use crate::nes::nes;
use crate::nes::nes_apu;
use crate::nes::nes_apu_exp_t;
use crate::nes::noise_t;
use crate::nes::pulse_t;
use crate::nes::triangle_t;
use crate::nes::vrc7_slot_t;
use crate::nes::vrc7_t;
use crate::nes_cpu::nes_cpu_dma_read;

pub const NES_APU_SAMPLE_RATE: i32 = 44100_i32;
pub const VRC7_CHANNELS: i32 = 6_i32;
pub const NES_APU_EXP_NONE: i32 = 0_i32;
pub const NES_APU_EXP_VRC6: i32 = 1;
pub const NES_APU_EXP_S5B: i32 = 2;
pub const NES_APU_EXP_N163: i32 = 3;
pub const NES_APU_EXP_MMC5: i32 = 4;
pub const NES_APU_EXP_VRC7: i32 = 5;
const length_counter_table: [u8; 32] = [
    0xa_u8, 0xfe_u8, 0x14_u8, 0x2_u8, 0x28_u8, 0x4_u8, 0x50_u8, 0x6_u8, 0xa0_u8, 0x8_u8, 0x3c_u8,
    0xa_u8, 0xe_u8, 0xc_u8, 0x1a_u8, 0xe_u8, 0xc_u8, 0x10_u8, 0x18_u8, 0x12_u8, 0x30_u8, 0x14_u8,
    0x60_u8, 0x16_u8, 0xc0_u8, 0x18_u8, 0x48_u8, 0x1a_u8, 0x10_u8, 0x1c_u8, 0x20_u8, 0x1e_u8,
];
const apu_pulse_wave: [[u8; 8]; 4] = [
    [0_u8, 1_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8],
    [0_u8, 1_u8, 1_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8],
    [0_u8, 1_u8, 1_u8, 1_u8, 1_u8, 0_u8, 0_u8, 0_u8],
    [1_u8, 0_u8, 0_u8, 1_u8, 1_u8, 1_u8, 1_u8, 1_u8],
];
const apu_triangle_wave: [u8; 32] = [
    15_u8, 14_u8, 13_u8, 12_u8, 11_u8, 10_u8, 9_u8, 8_u8, 7_u8, 6_u8, 5_u8, 4_u8, 3_u8, 2_u8, 1_u8,
    0_u8, 0_u8, 1_u8, 2_u8, 3_u8, 4_u8, 5_u8, 6_u8, 7_u8, 8_u8, 9_u8, 10_u8, 11_u8, 12_u8, 13_u8,
    14_u8, 15_u8,
];
const noise_period_table: [u16; 16] = [
    4_u16, 8_u16, 16_u16, 32_u16, 64_u16, 96_u16, 128_u16, 160_u16, 202_u16, 254_u16, 380_u16,
    508_u16, 762_u16, 1016_u16, 2034_u16, 4068_u16,
];
const NOISE_PERIOD_PAL: [u16; 16] = [
    4, 8, 14, 30, 60, 88, 118, 148, 188, 236, 354, 472, 708, 944, 1890, 3778,
];

#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_update_irq_line")
)]
fn nes_apu_update_irq_line(apu: &mut nes_apu) {
    apu.irq_line = (if apu.status.frame_interrupt() as i32 != 0 || apu.dmc.irq_flag as i32 != 0 {
        1_u32
    } else {
        0_u32
    }) as u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_irq_pending")
)]
pub(crate) fn nes_apu_irq_pending(apu: &nes_apu) -> u8 {
    apu.irq_line
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_pulse_sweep")
)]
fn nes_apu_pulse_sweep(pulse: &mut pulse_t, period_one: u8) {
    if pulse.sweep_divider as i32 == 0_i32
        && pulse.control1.enabled() as i32 != 0
        && pulse.control1.shift() as i32 != 0
        && pulse.cur_period as i32 >= 8_i32
        && pulse.cur_period as i32 <= 0x7ff_i32
    {
        if pulse.control1.negate() != 0 {
            pulse.cur_period = (pulse.cur_period as i32
                - (pulse.cur_period as i32 >> pulse.control1.shift() as i32)
                - period_one as i32) as u16;
        } else {
            pulse.cur_period = (pulse.cur_period as i32
                + (pulse.cur_period as i32 >> pulse.control1.shift() as i32))
                as u16;
        }
    }
    if pulse.sweep_reload as i32 != 0 || pulse.sweep_divider as i32 == 0_i32 {
        pulse.sweep_reload = 0_u8;
        pulse.sweep_divider = pulse.control1.period();
    } else {
        pulse.sweep_divider = pulse.sweep_divider.wrapping_sub(1);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_length_counter_and_sweep")
)]
fn nes_apu_length_counter_and_sweep(apu: &mut nes_apu) {
    if apu.pulse1.control0.len_counter_halt() == 0 && apu.pulse1.length_counter as i32 != 0 {
        apu.pulse1.length_counter = apu.pulse1.length_counter.wrapping_sub(1);
    }
    if apu.pulse2.control0.len_counter_halt() == 0 && apu.pulse2.length_counter as i32 != 0 {
        apu.pulse2.length_counter = apu.pulse2.length_counter.wrapping_sub(1);
    }
    if apu.triangle.control0.len_counter_halt() == 0 && apu.triangle.length_counter as i32 != 0 {
        apu.triangle.length_counter = apu.triangle.length_counter.wrapping_sub(1);
    }
    if apu.noise.control0.len_counter_halt() == 0 && apu.noise.length_counter as i32 != 0 {
        apu.noise.length_counter = apu.noise.length_counter.wrapping_sub(1);
    }
    nes_apu_pulse_sweep(&mut apu.pulse1, 1_u8);
    nes_apu_pulse_sweep(&mut apu.pulse2, 0_u8);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_pulse_envelopes")
)]
fn nes_apu_pulse_envelopes(pulse: &mut pulse_t) {
    if pulse.envelope_restart != 0 {
        pulse.envelope_restart = 0_u8;
        pulse.envelope_divider = pulse.control0.envelope_lowers();
        pulse.envelope_volume = 15_u8;
    } else if pulse.envelope_divider != 0 {
        pulse.envelope_divider = pulse.envelope_divider.wrapping_sub(1);
    } else {
        pulse.envelope_divider = pulse.control0.envelope_lowers();
        if pulse.envelope_volume != 0 {
            pulse.envelope_volume = pulse.envelope_volume.wrapping_sub(1);
        } else if pulse.control0.len_counter_halt() != 0 {
            pulse.envelope_volume = 15_u8;
        }
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_noise_envelopes")
)]
fn nes_apu_noise_envelopes(noise: &mut noise_t) {
    if noise.envelope_restart != 0 {
        noise.envelope_restart = 0_u8;
        noise.envelope_divider = noise.control0.volume_envelope();
        noise.envelope_volume = 15_u8;
    } else if noise.envelope_divider != 0 {
        noise.envelope_divider = noise.envelope_divider.wrapping_sub(1);
    } else {
        noise.envelope_divider = noise.control0.volume_envelope();
        if noise.envelope_volume != 0 {
            noise.envelope_volume = noise.envelope_volume.wrapping_sub(1);
        } else if noise.control0.len_counter_halt() != 0 {
            noise.envelope_volume = 15_u8;
        }
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_triangle_linear_counter")
)]
fn nes_apu_triangle_linear_counter(triangle: &mut triangle_t) {
    if triangle.linear_restart != 0 {
        triangle.linear_counter = triangle.control0.linear_counter_load();
    } else if triangle.linear_counter != 0 {
        triangle.linear_counter = triangle.linear_counter.wrapping_sub(1);
    }
    if triangle.control0.len_counter_halt() == 0 {
        triangle.linear_restart = 0_u8;
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_envelopes_and_linear_counter")
)]
fn nes_apu_envelopes_and_linear_counter(apu: &mut nes_apu) {
    nes_apu_pulse_envelopes(&mut apu.pulse1);
    nes_apu_pulse_envelopes(&mut apu.pulse2);
    nes_apu_triangle_linear_counter(&mut apu.triangle);
    nes_apu_noise_envelopes(&mut apu.noise);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_play")
)]
unsafe fn nes_apu_play(nes: &mut nes) {
    let seg: u16 = u16::from(nes.nes_apu.segment & 3);
    let sample_start: u16 = (seg as i32 * nes.timing.samples_per_frame as i32 / 4_i32) as u16;
    let sample_end: u16 =
        ((seg as i32 + 1_i32) * nes.timing.samples_per_frame as i32 / 4_i32) as u16;
    let p1 = &nes.nes_apu.pulse1;
    let p1_active: u8 = (nes.nes_apu.status.pulse1() as i32 != 0
        && p1.length_counter as i32 > 0_i32
        && p1.cur_period as i32 >= 8_i32
        && (p1.cur_period as i32) < 0x800_i32) as u8;
    let p1_vol: u8 = (if p1_active as i32 != 0 {
        if p1.control0.constant_volume() as i32 != 0 {
            p1.control0.envelope_lowers() as i32
        } else {
            p1.envelope_volume as i32
        }
    } else {
        0_i32
    }) as u8;
    let p1_inc: u32 = if p1.cur_period as i32 >= 8_i32 {
        (nes.timing.cpu_clock as u64)
            .wrapping_mul(65536_u64)
            .wrapping_div(
                (NES_APU_SAMPLE_RATE as u64)
                    .wrapping_mul(16_u64)
                    .wrapping_mul((p1.cur_period as i32 + 1_i32) as u64),
            ) as u32
    } else {
        0_u32
    };
    let p1_duty = &apu_pulse_wave[p1.control0.duty() as usize];
    let p2 = &nes.nes_apu.pulse2;
    let p2_active: u8 = (nes.nes_apu.status.pulse2() as i32 != 0
        && p2.length_counter as i32 > 0_i32
        && p2.cur_period as i32 >= 8_i32
        && (p2.cur_period as i32) < 0x800_i32) as u8;
    let p2_vol: u8 = (if p2_active as i32 != 0 {
        if p2.control0.constant_volume() as i32 != 0 {
            p2.control0.envelope_lowers() as i32
        } else {
            p2.envelope_volume as i32
        }
    } else {
        0_i32
    }) as u8;
    let p2_inc: u32 = if p2.cur_period as i32 >= 8_i32 {
        (nes.timing.cpu_clock as u64)
            .wrapping_mul(65536_u64)
            .wrapping_div(
                (NES_APU_SAMPLE_RATE as u64)
                    .wrapping_mul(16_u64)
                    .wrapping_mul((p2.cur_period as i32 + 1_i32) as u64),
            ) as u32
    } else {
        0_u32
    };
    let p2_duty = &apu_pulse_wave[p2.control0.duty() as usize];
    let tri = &nes.nes_apu.triangle;
    let tri_active: u8 = (nes.nes_apu.status.triangle() as i32 != 0
        && tri.length_counter as i32 > 0_i32
        && tri.linear_counter as i32 > 0_i32
        && tri.cur_period as i32 >= 2_i32) as u8;
    let tri_inc: u32 = if tri_active as i32 != 0 {
        (nes.timing.cpu_clock as u64)
            .wrapping_mul(65536_u64)
            .wrapping_div(
                (NES_APU_SAMPLE_RATE as u64)
                    .wrapping_mul(32_u64)
                    .wrapping_mul((tri.cur_period as i32 + 1_i32) as u64),
            ) as u32
    } else {
        0_u32
    };
    let noi = &nes.nes_apu.noise;
    let noi_active: u8 =
        (nes.nes_apu.status.noise() as i32 != 0 && noi.length_counter as i32 > 0_i32) as u8;
    let noi_vol: u8 = (if noi_active as i32 != 0 {
        if noi.control0.constant_volume() as i32 != 0 {
            noi.control0.volume_envelope() as i32
        } else {
            noi.envelope_volume as i32
        }
    } else {
        0_i32
    }) as u8;
    let noise_rate = noi.control2.noise_period() as usize;
    let noi_period = if nes.timing.frame_rate == 50 {
        NOISE_PERIOD_PAL[noise_rate]
    } else {
        noise_period_table[noise_rate]
    };
    let noi_inc: u32 = if noi_active as i32 != 0 {
        (nes.timing.cpu_clock as u64)
            .wrapping_mul(65536_u64)
            .wrapping_div((NES_APU_SAMPLE_RATE as u64).wrapping_mul(noi_period as u64))
            as u32
    } else {
        0_u32
    };
    let noi_mode: u8 = noi.control2.loop_noise();
    let mut dmc_step_q8: u32 = 0;
    let seg_samples: u32 = (sample_end as i32 - sample_start as i32) as u32;
    let seg_cycles: u32 = nes
        .timing
        .cpu_clock
        .wrapping_div(4_u32.wrapping_mul(nes.timing.frame_rate as u32));
    dmc_step_q8 = if seg_samples != 0_u32 {
        ((seg_cycles as u64) << 8_i32).wrapping_div(seg_samples as u64) as u32
    } else {
        0_u32
    };
    let mut p1_phase: u32 = p1.phase_acc;
    let mut p2_phase: u32 = p2.phase_acc;
    let mut tri_phase: u32 = tri.phase_acc;
    let mut noi_acc: u32 = noi.lfsr_acc;
    let mut lfsr: u16 = noi.lfsr;
    let mut i: u16 = sample_start;
    while (i as i32) < sample_end as i32 {
        let p1_out: u8 =
            (p1_duty[(p1_phase >> 13_i32 & 7_u32) as usize] as i32 * p1_vol as i32) as u8;
        p1_phase = p1_phase.wrapping_add(p1_inc);
        let p2_out: u8 =
            (p2_duty[(p2_phase >> 13_i32 & 7_u32) as usize] as i32 * p2_vol as i32) as u8;
        p2_phase = p2_phase.wrapping_add(p2_inc);
        let tri_out: u8 = (if tri_active as i32 != 0 {
            apu_triangle_wave[(tri_phase >> 11_i32 & 31_u32) as usize] as i32
        } else {
            0_i32
        }) as u8;
        tri_phase = tri_phase.wrapping_add(tri_inc);
        let mut noi_out: u8 = 0_u8;
        if noi_active != 0 {
            noi_acc = noi_acc.wrapping_add(noi_inc);
            let mut steps: u32 = noi_acc >> 16_i32;
            noi_acc &= 0xffff_u32;
            let mut s: u32 = 0_u32;
            while s < steps {
                let mut fb: u16 = 0;
                if noi_mode != 0 {
                    fb = (((lfsr as i32 ^ lfsr as i32 >> 6_i32) & 1_i32) << 14_i32) as u16;
                } else {
                    fb = (((lfsr as i32 ^ lfsr as i32 >> 1_i32) & 1_i32) << 14_i32) as u16;
                }
                lfsr = (lfsr as i32 >> 1_i32 | fb as i32) as u16;
                s = s.wrapping_add(1);
            }
            noi_out = ((lfsr as i32 & 1_i32) * noi_vol as i32) as u8;
        }
        let dmc_out: u8 = nes.nes_apu.dmc.out_level;
        let mut mixed: u16 = ((247_i32 * (p1_out as u16 as i32 + p2_out as i32)
            + 279_i32 * tri_out as i32
            + 162_i32 * noi_out as i32
            + 110_i32 * dmc_out as i32)
            >> 7_i32) as u16;
        nes.nes_apu.sample_buffer[i as usize] = (if mixed as i32 > 255_i32 {
            255_i32
        } else {
            mixed as i32
        }) as u8;
        if nes.nes_apu.dmc.enabled != 0 {
            nes_apu_dmc_advance(nes, dmc_step_q8);
        }
        i = i.wrapping_add(1);
    }
    nes.nes_apu.pulse1.phase_acc = p1_phase;
    nes.nes_apu.pulse2.phase_acc = p2_phase;
    nes.nes_apu.triangle.phase_acc = tri_phase;
    nes.nes_apu.noise.lfsr_acc = noi_acc;
    nes.nes_apu.noise.lfsr = lfsr;
    if seg as i32 == 3_i32 {
        if nes.bus.host.is_some() || nes.output.audio.is_some() {
            let samples = &nes.nes_apu.sample_buffer[..nes.timing.samples_per_frame as usize];
            if let Some(host) = nes.bus.host {
                host.audio(samples);
            } else if let Some(callback) = nes.output.audio {
                callback(&mut (), samples);
            }
        }
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_render_expansion")
)]
fn nes_apu_render_expansion(nes: &mut nes) {
    let apu = &mut nes.nes_apu;
    let mapper_audio = nes.nes_mapper.mapper_audio;
    let seg: u16 = u16::from(apu.segment & 3);
    let sample_start: u16 = (seg as i32 * nes.timing.samples_per_frame as i32 / 4_i32) as u16;
    let sample_end: u16 =
        ((seg as i32 + 1_i32) * nes.timing.samples_per_frame as i32 / 4_i32) as u16;
    let seg_cycles: u32 = nes
        .timing
        .cpu_clock
        .wrapping_div(4_u32.wrapping_mul(nes.timing.frame_rate as u32));
    nes_apu_expansion_render(
        mapper_audio,
        &mut apu.exp_audio,
        &mut apu.sample_buffer,
        sample_start,
        (sample_end as i32 - sample_start as i32) as u16,
        seg_cycles,
    );
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_frame_irq")
)]
fn nes_apu_frame_irq(nes: &mut nes) {
    if nes.nes_apu.frame_counter.irq_inhibit() as i32 == 0_i32 {
        nes.nes_apu.status.set_frame_interrupt(1);
        nes_apu_update_irq_line(&mut nes.nes_apu);
    }
}
const dmc_rate_table: [u16; 16] = [
    428_u16, 380_u16, 340_u16, 320_u16, 286_u16, 254_u16, 226_u16, 214_u16, 190_u16, 160_u16,
    142_u16, 128_u16, 106_u16, 84_u16, 72_u16, 54_u16,
];
const DMC_RATE_PAL: [u16; 16] = [
    398, 354, 316, 298, 276, 236, 210, 198, 176, 148, 132, 118, 98, 78, 66, 50,
];
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.dmc_period")
)]
fn dmc_period(frame_rate: u8, rate: u8) -> u16 {
    if frame_rate == 50 {
        DMC_RATE_PAL[(rate & 15) as usize]
    } else {
        dmc_rate_table[(rate & 15) as usize]
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_dmc_stop")
)]
fn nes_apu_dmc_stop(d: &mut dmc_t) {
    d.bytes_remaining = 0_u16;
    d.silence = 1_u8;
    d.bits_remaining = 0_u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_dmc_restart")
)]
fn nes_apu_dmc_restart(d: &mut dmc_t) {
    d.cur_address =
        (0xc000_u32).wrapping_add(((d.sample_address as u16 as i32) << 6_i32) as u32) as u16;
    d.bytes_remaining =
        (((d.sample_length as u16 as i32) << 4_i32) as u32).wrapping_add(1_u32) as u16;
    d.silence = 0_u8;
    d.bits_remaining = 0_u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_dmc_tick")
)]
unsafe fn nes_apu_dmc_tick(nes: &mut nes) {
    if nes.nes_apu.dmc.enabled == 0 {
        return;
    }
    if nes.nes_apu.dmc.silence == 0 {
        if nes.nes_apu.dmc.bits_remaining as u32 == 0_u32 {
            nes.nes_apu.dmc.shift_reg = nes.nes_apu.dmc.sample_buffer;
            nes.nes_apu.dmc.bits_remaining = 8_u8;
        }
        if nes.nes_apu.dmc.shift_reg as u32 & 1_u32 != 0 {
            if nes.nes_apu.dmc.out_level as u32 <= 125_u32 {
                nes.nes_apu.dmc.out_level =
                    (nes.nes_apu.dmc.out_level as u32).wrapping_add(2_u32) as u8;
            }
        } else if nes.nes_apu.dmc.out_level as u32 >= 2_u32 {
            nes.nes_apu.dmc.out_level =
                (nes.nes_apu.dmc.out_level as u32).wrapping_sub(2_u32) as u8;
        }
        nes.nes_apu.dmc.shift_reg = (nes.nes_apu.dmc.shift_reg as i32 >> 1_i32) as u8;
        nes.nes_apu.dmc.bits_remaining = nes.nes_apu.dmc.bits_remaining.wrapping_sub(1);
    }
    if nes.nes_apu.dmc.bits_remaining as u32 == 0_u32
        && nes.nes_apu.dmc.bytes_remaining as u32 > 0_u32
    {
        let address = nes.nes_apu.dmc.cur_address;
        nes.nes_apu.dmc.sample_buffer = nes_cpu_dma_read(nes, address);
        nes.nes_apu.dmc.cur_address = (if nes.nes_apu.dmc.cur_address as u32 == 0xffff_u32 {
            0x8000_u32
        } else {
            (nes.nes_apu.dmc.cur_address as u32).wrapping_add(1_u32) as u16 as u32
        }) as u16;
        nes.nes_apu.dmc.bytes_remaining = nes.nes_apu.dmc.bytes_remaining.wrapping_sub(1);
        if nes.nes_apu.dmc.bytes_remaining as u32 == 0_u32 {
            if nes.nes_apu.dmc.control0.loop_sample() != 0 {
                nes_apu_dmc_restart(&mut nes.nes_apu.dmc);
            } else {
                nes.nes_apu.dmc.silence = 1_u8;
                if nes.nes_apu.dmc.control0.irq_enable() != 0 {
                    nes.nes_apu.dmc.irq_flag = 1_u8;
                    nes_apu_update_irq_line(&mut nes.nes_apu);
                }
            }
        }
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_dmc_advance")
)]
unsafe fn nes_apu_dmc_advance(nes: &mut nes, cycles_q8: u32) {
    let mut period: u32 = (nes.nes_apu.dmc.timer_period as u32) << 8_i32;
    if period == 0_u32 {
        period = 256_u32;
    }
    nes.nes_apu.dmc.timer_acc = nes.nes_apu.dmc.timer_acc.wrapping_add(cycles_q8);
    while nes.nes_apu.dmc.timer_acc >= period {
        nes.nes_apu.dmc.timer_acc = nes.nes_apu.dmc.timer_acc.wrapping_sub(period);
        nes_apu_dmc_tick(nes);
        if nes.nes_apu.dmc.enabled != 0 {
            continue;
        }
        nes.nes_apu.dmc.timer_acc = 0_u32;
        break;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_frame")
)]
pub(crate) unsafe fn nes_apu_frame(nes: &mut nes) {
    if nes.nes_apu.frame_counter.mode() != 0 {
        match nes.nes_apu.clock_count.wrapping_rem(5_u64) {
            0 => {
                nes_apu_envelopes_and_linear_counter(&mut nes.nes_apu);
            }
            1 => {
                nes_apu_length_counter_and_sweep(&mut nes.nes_apu);
                nes_apu_envelopes_and_linear_counter(&mut nes.nes_apu);
            }
            2 => {
                nes_apu_envelopes_and_linear_counter(&mut nes.nes_apu);
            }
            4 => {
                nes_apu_length_counter_and_sweep(&mut nes.nes_apu);
                nes_apu_envelopes_and_linear_counter(&mut nes.nes_apu);
            }
            _ => {}
        }
    } else {
        match nes.nes_apu.clock_count.wrapping_rem(4_u64) {
            0 => {
                nes_apu_envelopes_and_linear_counter(&mut nes.nes_apu);
            }
            1 => {
                nes_apu_length_counter_and_sweep(&mut nes.nes_apu);
                nes_apu_envelopes_and_linear_counter(&mut nes.nes_apu);
            }
            2 => {
                nes_apu_envelopes_and_linear_counter(&mut nes.nes_apu);
            }
            3 => {
                nes_apu_frame_irq(nes);
                nes_apu_length_counter_and_sweep(&mut nes.nes_apu);
                nes_apu_envelopes_and_linear_counter(&mut nes.nes_apu);
            }
            _ => {}
        }
    }
    nes_apu_play(nes);
    nes_apu_render_expansion(nes);
    nes.nes_apu.clock_count = nes.nes_apu.clock_count.wrapping_add(1);
    nes.nes_apu.segment = nes.nes_apu.segment.wrapping_add(1);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_init")
)]
pub(crate) fn nes_apu_init(nes: &mut nes) {
    nes.nes_apu.status.0 = 0;
    nes.nes_apu.noise.lfsr = 1_u16;
    nes.nes_apu.dmc.enabled = 0_u8;
    nes.nes_apu.dmc.silence = 1_u8;
    nes.nes_apu.dmc.timer_period = dmc_period(nes.timing.frame_rate, 0);
    nes.nes_apu.dmc.out_level = 0_u8;
    nes.nes_apu.dmc.bytes_remaining = 0_u16;
    nes.nes_apu.dmc.irq_flag = 0_u8;
    nes.nes_apu.dmc.timer_acc = 0_u32;
    nes.nes_apu.irq_line = 0_u8;
    nes_apu_expansion_init(nes);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_read_apu_register")
)]
pub(crate) fn nes_read_apu_register(apu: &mut nes_apu, address: u16) -> u8 {
    let mut data: u8 = 0_u8;
    if address == 0x4015 {
        data = ((if apu.status.frame_interrupt() as i32 != 0 {
            0x40_u32
        } else {
            0_u32
        }) | (if apu.dmc.irq_flag as i32 != 0 {
            0x80_u32
        } else {
            0_u32
        })) as u8;
        if apu.pulse1.length_counter != 0 {
            data = (data as i32 | 1_i32) as u8;
        }
        if apu.pulse2.length_counter != 0 {
            data = (data as i32 | (1_i32) << 1_i32) as u8;
        }
        if apu.triangle.length_counter != 0 {
            data = (data as i32 | (1_i32) << 2_i32) as u8;
        }
        if apu.noise.length_counter != 0 {
            data = (data as i32 | (1_i32) << 3_i32) as u8;
        }
        if apu.dmc.bytes_remaining != 0 {
            data = (data as i32 | (1_i32) << 4_i32) as u8;
        }
        apu.status.set_frame_interrupt(0);
        apu.dmc.irq_flag = 0_u8;
        nes_apu_update_irq_line(apu);
    }
    data
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_write_apu_register")
)]
pub(crate) fn nes_write_apu_register(apu: &mut nes_apu, frame_rate: u8, address: u16, data: u8) {
    match address as i32 {
        16384 => {
            apu.pulse1.control0.0 = data;
        }
        16385 => {
            apu.pulse1.control1.0 = data;
            apu.pulse1.sweep_reload = 1_u8;
        }
        16386 => {
            apu.pulse1.timer_low = data;
            apu.pulse1.cur_period = ((apu.pulse1.control3.timer_high() as i32) << 8_i32
                | apu.pulse1.timer_low as i32) as u16;
        }
        16387 => {
            apu.pulse1.control3.0 = data;
            if apu.status.pulse1() != 0 {
                apu.pulse1.length_counter =
                    length_counter_table[apu.pulse1.control3.len_counter_load() as usize];
            }
            apu.pulse1.cur_period = ((apu.pulse1.control3.timer_high() as i32) << 8_i32
                | apu.pulse1.timer_low as i32) as u16;
            apu.pulse1.envelope_restart = 1_u8;
            apu.pulse1.phase_acc = 0_u32;
        }
        16388 => {
            apu.pulse2.control0.0 = data;
        }
        16389 => {
            apu.pulse2.control1.0 = data;
            apu.pulse2.sweep_reload = 1_u8;
        }
        16390 => {
            apu.pulse2.timer_low = data;
            apu.pulse2.cur_period = ((apu.pulse2.control3.timer_high() as i32) << 8_i32
                | apu.pulse2.timer_low as i32) as u16;
        }
        16391 => {
            apu.pulse2.control3.0 = data;
            if apu.status.pulse2() != 0 {
                apu.pulse2.length_counter =
                    length_counter_table[apu.pulse2.control3.len_counter_load() as usize];
            }
            apu.pulse2.cur_period = ((apu.pulse2.control3.timer_high() as i32) << 8_i32
                | apu.pulse2.timer_low as i32) as u16;
            apu.pulse2.envelope_restart = 1_u8;
            apu.pulse2.phase_acc = 0_u32;
        }
        16392 => {
            apu.triangle.control0.0 = data;
        }
        16394 => {
            apu.triangle.timer_low = data;
            apu.triangle.cur_period = ((apu.triangle.control3.timer_high() as i32) << 8_i32
                | apu.triangle.timer_low as i32) as u16;
        }
        16395 => {
            apu.triangle.control3.0 = data;
            if apu.status.triangle() != 0 {
                apu.triangle.length_counter =
                    length_counter_table[apu.triangle.control3.len_counter_load() as usize];
            }
            apu.triangle.cur_period = ((apu.triangle.control3.timer_high() as i32) << 8_i32
                | apu.triangle.timer_low as i32) as u16;
            apu.triangle.linear_restart = 1_u8;
        }
        16396 => {
            apu.noise.control0.0 = data;
        }
        16398 => {
            apu.noise.control2.0 = data;
        }
        16399 => {
            apu.noise.control3.0 = data;
            if apu.status.noise() != 0 {
                apu.noise.length_counter =
                    length_counter_table[apu.noise.control3.len_counter_load() as usize];
            }
            apu.noise.envelope_restart = 1_u8;
        }
        16400 => {
            apu.dmc.control0.0 = data;
            apu.dmc.timer_period = dmc_period(frame_rate, apu.dmc.control0.frequency());
            if apu.dmc.control0.irq_enable() != 0 {
                apu.dmc.irq_flag = 0_u8;
                nes_apu_update_irq_line(apu);
            }
        }
        16401 => {
            apu.dmc.control1.0 = data;
            apu.dmc.out_level = (data as u32 & 0x7f_u32) as u8;
        }
        16402 => {
            apu.dmc.sample_address = data;
        }
        16403 => {
            apu.dmc.sample_length = data;
        }
        16405 => {
            apu.status.0 = data;
            if apu.status.pulse1() as i32 == 0_i32 {
                apu.pulse1.length_counter = 0_u8;
            }
            if apu.status.pulse2() as i32 == 0_i32 {
                apu.pulse2.length_counter = 0_u8;
            }
            if apu.status.triangle() as i32 == 0_i32 {
                apu.triangle.length_counter = 0_u8;
            }
            if apu.status.noise() as i32 == 0_i32 {
                apu.noise.length_counter = 0_u8;
            }
            if apu.status.dmc() != 0 {
                if apu.dmc.bytes_remaining as u32 == 0_u32 {
                    nes_apu_dmc_restart(&mut apu.dmc);
                }
            } else {
                nes_apu_dmc_stop(&mut apu.dmc);
                apu.dmc.irq_flag = 0_u8;
            }
            apu.dmc.enabled = apu.status.dmc();
            nes_apu_update_irq_line(apu);
        }
        16407 => {
            apu.frame_counter.0 = data;
            if apu.frame_counter.irq_inhibit() != 0 {
                apu.status.set_frame_interrupt(0);
                nes_apu_update_irq_line(apu);
            }
            apu.clock_count = 0_u64;
            if apu.frame_counter.mode() != 0 {
                nes_apu_length_counter_and_sweep(apu);
                nes_apu_envelopes_and_linear_counter(apu);
            }
        }
        _ => {}
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_frequency")
)]
fn n163_frequency(a: &nes_apu_exp_t, channel: u8) -> u32 {
    let base: u8 = (0x40_u32).wrapping_add((channel as u32).wrapping_mul(8_u32)) as u8;
    return (a.n163_ram[(base as i32 + 4_i32) as usize] as u32 & 0x3_u32) << 16_i32
        | (a.n163_ram[(base as i32 + 2_i32) as usize] as u32) << 8_i32
        | a.n163_ram[base as usize] as u32;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_set_phase")
)]
fn n163_set_phase(a: &mut nes_apu_exp_t, channel: u8, phase: u32) {
    let base: u8 = (0x40_u32).wrapping_add((channel as u32).wrapping_mul(8_u32)) as u8;
    a.n163_ram[(base as i32 + 5_i32) as usize] = (phase >> 16_i32 & 0xff_u32) as u8;
    a.n163_ram[(base as i32 + 3_i32) as usize] = (phase >> 8_i32 & 0xff_u32) as u8;
    a.n163_ram[(base as i32 + 1_i32) as usize] = (phase & 0xff_u32) as u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_channel_count")
)]
fn n163_channel_count(a: &nes_apu_exp_t) -> u8 {
    ((a.n163_ram[0x7f_usize] as i32 >> 4_i32) as u32 & 0x7_u32) as u8
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_output_level")
)]
fn n163_output_level(a: &nes_apu_exp_t) -> i16 {
    let count: u8 = n163_channel_count(a);
    let mut summed: i16 = 0_i16;
    let mut i: i32 = 7_i32;
    let mut min: i32 = 7_i32 - count as i32;
    while i >= min {
        summed = (summed as i32 + a.n163_channel_out[i as usize] as i32) as i16;
        i -= 1;
    }
    (summed as i32 / (count as u32).wrapping_add(1_u32) as i16 as i32) as i16
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_update_channel")
)]
fn n163_update_channel(a: &mut nes_apu_exp_t, channel: u8) {
    let base: u8 = (0x40_u32).wrapping_add((channel as u32).wrapping_mul(8_u32)) as u8;
    let freq: u32 = n163_frequency(a, channel);
    let length: u16 =
        (256_u32).wrapping_sub(a.n163_ram[(base as i32 + 4_i32) as usize] as u32 & 0xfc_u32) as u16;
    let offset: u8 = a.n163_ram[(base as i32 + 6_i32) as usize];
    let volume: u8 = (a.n163_ram[(base as i32 + 7_i32) as usize] as u32 & 0xf_u32) as u8;
    let mut phase: u32 = (a.n163_ram[(base as i32 + 5_i32) as usize] as u32) << 16_i32
        | (a.n163_ram[(base as i32 + 3_i32) as usize] as u32) << 8_i32
        | a.n163_ram[(base as i32 + 1_i32) as usize] as u32;
    let modulo: u32 = (length as u32) << 16_i32;
    phase = phase.wrapping_add(freq).wrapping_rem(modulo);
    let sample_position: u8 = ((phase >> 16_i32).wrapping_add(offset as u32) & 0xff_u32) as u8;
    let mut sample: i8 = 0;
    if sample_position as u32 & 0x1_u32 != 0 {
        sample = (a.n163_ram[(sample_position as i32 / 2_i32) as usize] as i32 >> 4_i32) as i8;
    } else {
        sample = (a.n163_ram[(sample_position as i32 / 2_i32) as usize] as u32 & 0xf_u32) as i8;
    }
    a.n163_channel_out[channel as usize] = ((sample as i32 - 8_i32) * volume as i8 as i32) as i16;
    a.n163_last_output = n163_output_level(a);
    n163_set_phase(a, channel, phase);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_advance")
)]
fn n163_advance(a: &mut nes_apu_exp_t, cycles_q8: u32) -> i16 {
    if a.n163_disable != 0 {
        return 0_i16;
    }
    a.n163_acc = a.n163_acc.wrapping_add(cycles_q8);
    while a.n163_acc >= (15_u32) << 8_i32 {
        a.n163_acc = a.n163_acc.wrapping_sub((15_u32) << 8_i32);
        n163_update_channel(a, a.n163_current_channel as u8);
        a.n163_current_channel -= 1;
        if (a.n163_current_channel as i32) < (7_i32 - n163_channel_count(a) as i32) as i8 as i32 {
            a.n163_current_channel = 7_i8;
        }
    }
    a.n163_last_output
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_pulse_write")
)]
fn vrc6_pulse_write(a: &mut nes_apu_exp_t, index: u8, address: u16, value: u8) {
    let pulse = &mut a.vrc6_pulse[usize::from(index)];
    match address as u32 & 0x3_u32 {
        0 => {
            pulse.volume = (value as u32 & 0xf_u32) as u8;
            pulse.duty = ((value as u32 & 0x70_u32) >> 4_i32) as u8;
            pulse.ignore_duty = (value as u32 & 0x80_u32 != 0_u32) as u8;
        }
        1 => {
            pulse.frequency = (pulse.frequency as u32 & 0xf00_u32 | value as u32) as u16;
        }
        _ => {
            pulse.frequency = (pulse.frequency as u32 & 0xff_u32
                | (((value as u32 & 0xf_u32) as u16 as i32) << 8_i32) as u32)
                as u16;
            pulse.enabled = (value as u32 & 0x80_u32 != 0_u32) as u8;
            if pulse.enabled == 0 {
                pulse.step = 0_u8;
            }
        }
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_saw_write")
)]
fn vrc6_saw_write(a: &mut nes_apu_exp_t, address: u16, value: u8) {
    match address as u32 & 0x3_u32 {
        0 => {
            a.vrc6_saw.acc_rate = (value as u32 & 0x3f_u32) as u8;
        }
        1 => {
            a.vrc6_saw.frequency = (a.vrc6_saw.frequency as u32 & 0xf00_u32 | value as u32) as u16;
        }
        _ => {
            a.vrc6_saw.frequency = (a.vrc6_saw.frequency as u32 & 0xff_u32
                | (((value as u32 & 0xf_u32) as u16 as i32) << 8_i32) as u32)
                as u16;
            a.vrc6_saw.enabled = (value as u32 & 0x80_u32 != 0_u32) as u8;
            if a.vrc6_saw.enabled == 0 {
                a.vrc6_saw.accumulator = 0_u8;
                a.vrc6_saw.step = 0_u8;
            }
        }
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_pulse_volume")
)]
fn vrc6_pulse_volume(a: &nes_apu_exp_t, index: u8) -> u8 {
    let pulse = &a.vrc6_pulse[usize::from(index)];
    let volume = pulse.volume;
    if pulse.enabled == 0 {
        return 0_u8;
    }
    if pulse.ignore_duty != 0 {
        return volume;
    }
    (if pulse.step as i32 <= pulse.duty as i32 {
        volume as u32
    } else {
        0_u32
    }) as u8
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_clock")
)]
fn vrc6_clock(a: &mut nes_apu_exp_t) {
    if a.vrc6_halt != 0 {
        return;
    }
    let mut i: u8 = 0_u8;
    while (i as u32) < 2_u32 {
        let pulse = &mut a.vrc6_pulse[usize::from(i)];
        if pulse.enabled != 0 {
            pulse.timer -= 1;
            if pulse.timer == 0_i32 {
                pulse.step = ((pulse.step as u32).wrapping_add(1_u32) & 0xf_u32) as u8;
                pulse.timer = (pulse.frequency as i32 >> a.vrc6_shift as i32) + 1_i32;
            }
        }
        i = i.wrapping_add(1);
    }
    if a.vrc6_saw.enabled != 0 {
        a.vrc6_saw.timer -= 1;
        if a.vrc6_saw.timer == 0_i32 {
            a.vrc6_saw.step = (a.vrc6_saw.step as u32)
                .wrapping_add(1_u32)
                .wrapping_rem(14_u32) as u8;
            a.vrc6_saw.timer = (a.vrc6_saw.frequency as i32 >> a.vrc6_shift as i32) + 1_i32;
            if a.vrc6_saw.step as u32 == 0_u32 {
                a.vrc6_saw.accumulator = 0_u8;
            } else if a.vrc6_saw.step as u32 & 0x1_u32 == 0_u32 {
                a.vrc6_saw.accumulator =
                    (a.vrc6_saw.accumulator as i32 + a.vrc6_saw.acc_rate as i32) as u8;
            }
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_level")
)]
fn vrc6_level(a: &nes_apu_exp_t) -> u8 {
    let pulses: u8 = (vrc6_pulse_volume(a, 0_u8) as i32 + vrc6_pulse_volume(a, 1_u8) as i32) as u8;
    let saw: u8 = (if a.vrc6_saw.enabled as i32 != 0 {
        (a.vrc6_saw.accumulator as i32 >> 3_i32) as u8 as u32
    } else {
        0_u32
    }) as u8;
    (pulses as i32 + saw as i32) as u8
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.s5b_build_volume_lut")
)]
fn s5b_build_volume_lut(a: &mut nes_apu_exp_t) {
    let mut output_q16: u32 = 65536_u32;
    a.s5b_volume_lut[0_usize] = 0_u8;
    let mut i: i32 = 1_i32;
    while i < 0x10_i32 {
        output_q16 = ((output_q16 as u64).wrapping_mul(92564_u64) >> 16_i32) as u32;
        a.s5b_volume_lut[i as usize] = (output_q16 >> 16_i32) as u8;
        i += 1;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.s5b_clock")
)]
fn s5b_clock(a: &mut nes_apu_exp_t) {
    let mut ch: i32 = 0_i32;
    while ch < 3_i32 {
        a.s5b_timer[ch as usize] -= 1;
        if a.s5b_timer[ch as usize] as i32 <= 0_i32 {
            let period: u16 = (a.s5b_regs[(ch * 2_i32) as usize] as i32
                | (a.s5b_regs[(ch * 2_i32 + 1_i32) as usize] as u16 as i32) << 8_i32)
                as u16;
            a.s5b_timer[ch as usize] = period as i16;
            a.s5b_step[ch as usize] =
                ((a.s5b_step[ch as usize] as u32).wrapping_add(1_u32) & 0xf_u32) as u8;
        }
        ch += 1;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.s5b_level")
)]
fn s5b_level(a: &nes_apu_exp_t) -> u16 {
    let mut summed: u16 = 0_u16;
    let mut ch: i32 = 0_i32;
    while ch < 3_i32 {
        let tone_enabled: u8 = ((a.s5b_regs[7_usize] as i32 >> ch) as u32 & 0x1_u32 == 0_u32) as u8;
        if tone_enabled as i32 != 0 && (a.s5b_step[ch as usize] as u32) < 0x8_u32 {
            summed = (summed as i32
                + a.s5b_volume_lut[(a.s5b_regs[(8_i32 + ch) as usize] as u32 & 0xf_u32) as usize]
                    as i32) as u16;
        }
        ch += 1;
    }
    summed
}
const mmc5_duty_table: [[u8; 8]; 4] = [
    [0_u8, 1_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8],
    [0_u8, 1_u8, 1_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8],
    [0_u8, 1_u8, 1_u8, 1_u8, 1_u8, 0_u8, 0_u8, 0_u8],
    [1_u8, 0_u8, 0_u8, 1_u8, 1_u8, 1_u8, 1_u8, 1_u8],
];
const mmc5_length_table: [u8; 32] = [
    10_u8, 254_u8, 20_u8, 2_u8, 40_u8, 4_u8, 80_u8, 6_u8, 160_u8, 8_u8, 60_u8, 10_u8, 14_u8, 12_u8,
    26_u8, 14_u8, 12_u8, 16_u8, 24_u8, 18_u8, 48_u8, 20_u8, 96_u8, 22_u8, 192_u8, 24_u8, 72_u8,
    26_u8, 16_u8, 28_u8, 32_u8, 30_u8,
];
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.mmc5_square_write")
)]
fn mmc5_square_write(a: &mut nes_apu_exp_t, index: u8, address: u16, value: u8) {
    let square = &mut a.mmc5_square[usize::from(index)];
    match address as u32 & 0x3_u32 {
        0 => {
            square.duty = ((value as i32 >> 6_i32) as u32 & 0x3_u32) as u8;
            square.halt = (value as u32 & 0x20_u32 != 0_u32) as u8;
            square.constant_volume = (value as u32 & 0x10_u32 != 0_u32) as u8;
            if square.constant_volume != 0 {
                square.volume = (value as u32 & 0xf_u32) as u8;
            }
        }
        1 => {}
        2 => {
            square.period = (square.period as u32 & 0x700_u32 | value as u32) as u16;
        }
        _ => {
            square.period = (square.period as u32 & 0xff_u32
                | (((value as u32 & 0x7_u32) as u16 as i32) << 8_i32) as u32)
                as u16;
            square.length_reload = (value as i32 >> 3_i32) as u8;
            square.env_start = 1_u8;
            if square.enabled != 0 {
                square.length_counter = mmc5_length_table[(value as i32 >> 3_i32) as usize];
            }
        }
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.mmc5_square_tick")
)]
fn mmc5_square_tick(a: &mut nes_apu_exp_t, index: u8) {
    let sq = &mut a.mmc5_square[usize::from(index)];
    if sq.env_start != 0 {
        sq.env_start = 0_u8;
        sq.env_decay = 0xf_u8;
        sq.env_divider = (sq.length_reload as u32).wrapping_add(1_u32) as u8;
    } else if sq.env_divider as u32 > 0_u32 {
        sq.env_divider = sq.env_divider.wrapping_sub(1);
    } else {
        sq.env_divider = (sq.length_reload as u32).wrapping_add(1_u32) as u8;
        if sq.env_decay as u32 > 0_u32 {
            sq.env_decay = sq.env_decay.wrapping_sub(1);
        } else if sq.halt != 0 {
            sq.env_decay = 0xf_u8;
        }
    }
    if sq.constant_volume == 0 {
        sq.volume = sq.env_decay;
    }
    if sq.halt == 0 && sq.length_counter as u32 > 0_u32 {
        sq.length_counter = sq.length_counter.wrapping_sub(1);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.mmc5_square_output")
)]
fn mmc5_square_output(a: &nes_apu_exp_t, index: u8) -> u8 {
    let sq = &a.mmc5_square[usize::from(index)];
    if sq.enabled == 0 || sq.length_counter as u32 == 0_u32 {
        return 0_u8;
    }
    mmc5_duty_table[sq.duty as usize][sq.duty_pos as usize]
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.mmc5_render")
)]
fn mmc5_render(
    a: &mut nes_apu_exp_t,
    buffer: &mut [u8],
    mut start: u16,
    mut count: u16,
    mut step_q8: u32,
) {
    let tick_q8: u32 = (7457_u32) << 8_i32;
    let mut i: u16 = 0_u16;
    while (i as i32) < count as i32 {
        let mut ch: u8 = 0_u8;
        while (ch as u32) < 2_u32 {
            {
                let sq = &mut a.mmc5_square[ch as usize];
                sq.timer -= step_q8 as i32;
                if sq.timer <= 0_i32 {
                    sq.duty_pos = ((sq.duty_pos as u32).wrapping_sub(1_u32) & 0x7_u32) as u8;
                    sq.timer += ((2_u32).wrapping_mul((sq.period as u32).wrapping_add(1_u32))
                        << 8_i32) as i32;
                }
                sq.tick_acc = sq.tick_acc.wrapping_add(step_q8);
            }
            loop {
                let tick = {
                    let sq = &mut a.mmc5_square[ch as usize];
                    if sq.tick_acc >= tick_q8 {
                        sq.tick_acc = sq.tick_acc.wrapping_sub(tick_q8);
                        true
                    } else {
                        false
                    }
                };
                if !tick {
                    break;
                }
                mmc5_square_tick(a, ch);
            }
            ch = ch.wrapping_add(1);
        }
        let sq1: i32 = mmc5_square_output(a, 0_u8) as i32 * a.mmc5_square[0_usize].volume as i32;
        let sq2: i32 = mmc5_square_output(a, 1_u8) as i32 * a.mmc5_square[1_usize].volume as i32;
        let squares: i32 = (sq1 + sq2) * 247_i32 / 128_i32;
        let pcm: i32 = a.mmc5_pcm_output as i32 / 2_i32;
        let level: i32 = -(squares + pcm);
        let index = usize::from(start.wrapping_add(i));
        let mixed: i32 = buffer[index] as i32 + level;
        buffer[index] = (if mixed < 0_i32 {
            0_i32
        } else if mixed > 255_i32 {
            255_i32
        } else {
            mixed
        }) as u8;
        i = i.wrapping_add(1);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_expansion_init")
)]
pub(crate) fn nes_apu_expansion_init(nes: &mut nes) {
    let a = &mut nes.nes_apu.exp_audio;
    *a = nes_apu_exp_t::default();
    a.vrc6_pulse[0_usize].frequency = 1_u16;
    a.vrc6_pulse[1_usize].frequency = 1_u16;
    a.vrc6_saw.frequency = 1_u16;
    a.vrc6_pulse[0_usize].timer = 1_i32;
    a.vrc6_pulse[1_usize].timer = 1_i32;
    a.vrc6_saw.timer = 1_i32;
    a.n163_current_channel = 7_i8;
    s5b_build_volume_lut(a);
}
static vrc7_sine: [i16; 256] = [
    101_i16, 302_i16, 503_i16, 704_i16, 905_i16, 1106_i16, 1307_i16, 1507_i16, 1708_i16, 1909_i16,
    2110_i16, 2310_i16, 2511_i16, 2711_i16, 2911_i16, 3112_i16, 3312_i16, 3512_i16, 3712_i16,
    3911_i16, 4111_i16, 4310_i16, 4509_i16, 4708_i16, 4907_i16, 5106_i16, 5305_i16, 5503_i16,
    5701_i16, 5899_i16, 6096_i16, 6294_i16, 6491_i16, 6688_i16, 6885_i16, 7081_i16, 7277_i16,
    7473_i16, 7669_i16, 7864_i16, 8059_i16, 8254_i16, 8448_i16, 8642_i16, 8836_i16, 9030_i16,
    9223_i16, 9416_i16, 9608_i16, 9800_i16, 9992_i16, 10183_i16, 10374_i16, 10564_i16, 10754_i16,
    10944_i16, 11133_i16, 11322_i16, 11511_i16, 11699_i16, 11886_i16, 12074_i16, 12260_i16,
    12446_i16, 12632_i16, 12817_i16, 13002_i16, 13187_i16, 13370_i16, 13554_i16, 13736_i16,
    13919_i16, 14101_i16, 14282_i16, 14462_i16, 14643_i16, 14822_i16, 15001_i16, 15180_i16,
    15358_i16, 15535_i16, 15712_i16, 15888_i16, 16063_i16, 16238_i16, 16413_i16, 16586_i16,
    16759_i16, 16932_i16, 17104_i16, 17275_i16, 17445_i16, 17615_i16, 17784_i16, 17953_i16,
    18121_i16, 18288_i16, 18454_i16, 18620_i16, 18785_i16, 18950_i16, 19113_i16, 19276_i16,
    19438_i16, 19600_i16, 19761_i16, 19921_i16, 20080_i16, 20238_i16, 20396_i16, 20553_i16,
    20709_i16, 20865_i16, 21019_i16, 21173_i16, 21326_i16, 21479_i16, 21630_i16, 21781_i16,
    21930_i16, 22079_i16, 22227_i16, 22375_i16, 22521_i16, 22667_i16, 22812_i16, 22956_i16,
    23099_i16, 23241_i16, 23382_i16, 23522_i16, 23662_i16, 23801_i16, 23938_i16, 24075_i16,
    24211_i16, 24346_i16, 24480_i16, 24613_i16, 24746_i16, 24877_i16, 25007_i16, 25137_i16,
    25265_i16, 25393_i16, 25519_i16, 25645_i16, 25770_i16, 25893_i16, 26016_i16, 26138_i16,
    26259_i16, 26378_i16, 26497_i16, 26615_i16, 26732_i16, 26848_i16, 26962_i16, 27076_i16,
    27189_i16, 27300_i16, 27411_i16, 27521_i16, 27629_i16, 27737_i16, 27843_i16, 27949_i16,
    28053_i16, 28157_i16, 28259_i16, 28360_i16, 28460_i16, 28560_i16, 28658_i16, 28755_i16,
    28850_i16, 28945_i16, 29039_i16, 29131_i16, 29223_i16, 29313_i16, 29403_i16, 29491_i16,
    29578_i16, 29664_i16, 29749_i16, 29832_i16, 29915_i16, 29997_i16, 30077_i16, 30156_i16,
    30234_i16, 30311_i16, 30387_i16, 30462_i16, 30535_i16, 30607_i16, 30679_i16, 30749_i16,
    30818_i16, 30885_i16, 30952_i16, 31017_i16, 31082_i16, 31145_i16, 31206_i16, 31267_i16,
    31327_i16, 31385_i16, 31442_i16, 31498_i16, 31553_i16, 31607_i16, 31659_i16, 31710_i16,
    31760_i16, 31809_i16, 31857_i16, 31903_i16, 31949_i16, 31993_i16, 32036_i16, 32077_i16,
    32118_i16, 32157_i16, 32195_i16, 32232_i16, 32267_i16, 32302_i16, 32335_i16, 32367_i16,
    32397_i16, 32427_i16, 32455_i16, 32482_i16, 32508_i16, 32533_i16, 32556_i16, 32578_i16,
    32599_i16, 32619_i16, 32637_i16, 32655_i16, 32671_i16, 32685_i16, 32699_i16, 32711_i16,
    32722_i16, 32732_i16, 32741_i16, 32748_i16, 32755_i16, 32759_i16, 32763_i16, 32766_i16,
    32767_i16,
];
static vrc7_patch_rom: [[u8; 8]; 15] = [
    [0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8],
    [
        0x3_u8, 0x21_u8, 0x5_u8, 0x6_u8, 0xe8_u8, 0x81_u8, 0x42_u8, 0x27_u8,
    ],
    [
        0x13_u8, 0x41_u8, 0x14_u8, 0xd_u8, 0xd8_u8, 0xf6_u8, 0x23_u8, 0x12_u8,
    ],
    [
        0x11_u8, 0x11_u8, 0x8_u8, 0x8_u8, 0xfa_u8, 0xb2_u8, 0x20_u8, 0x12_u8,
    ],
    [
        0x31_u8, 0x61_u8, 0xc_u8, 0x7_u8, 0xa8_u8, 0x64_u8, 0x61_u8, 0x27_u8,
    ],
    [
        0x32_u8, 0x21_u8, 0x1e_u8, 0x6_u8, 0xe1_u8, 0x76_u8, 0x1_u8, 0x28_u8,
    ],
    [
        0x2_u8, 0x1_u8, 0x6_u8, 0_u8, 0xa3_u8, 0xe2_u8, 0xf4_u8, 0xf4_u8,
    ],
    [
        0x21_u8, 0x61_u8, 0x1d_u8, 0x7_u8, 0x82_u8, 0x81_u8, 0x11_u8, 0x7_u8,
    ],
    [
        0x23_u8, 0x21_u8, 0x22_u8, 0x17_u8, 0xa2_u8, 0x72_u8, 0x1_u8, 0x17_u8,
    ],
    [
        0x35_u8, 0x11_u8, 0x25_u8, 0_u8, 0x40_u8, 0x73_u8, 0x72_u8, 0x1_u8,
    ],
    [
        0xb5_u8, 0x1_u8, 0xf_u8, 0xf_u8, 0xa8_u8, 0xa5_u8, 0x51_u8, 0x2_u8,
    ],
    [
        0x17_u8, 0xc1_u8, 0x24_u8, 0x7_u8, 0xf8_u8, 0xf8_u8, 0x22_u8, 0x12_u8,
    ],
    [
        0x71_u8, 0x23_u8, 0x11_u8, 0x6_u8, 0x65_u8, 0x74_u8, 0x18_u8, 0x16_u8,
    ],
    [
        0x1_u8, 0x2_u8, 0xd3_u8, 0x5_u8, 0xc9_u8, 0x95_u8, 0x3_u8, 0x2_u8,
    ],
    [
        0x61_u8, 0x63_u8, 0xc_u8, 0_u8, 0x94_u8, 0xc0_u8, 0x33_u8, 0xf6_u8,
    ],
];
pub const VRC7_EG_OFF: i32 = 0_i32;
pub const VRC7_EG_ATTACK: i32 = 1_i32;
pub const VRC7_EG_DECAY: i32 = 2;
pub const VRC7_EG_SUSTAIN: i32 = 3;
pub const VRC7_EG_RELEASE: i32 = 4_i32;
static vrc7_eg_shift: [u8; 16] = [
    14_u8, 13_u8, 12_u8, 11_u8, 10_u8, 9_u8, 9_u8, 8_u8, 8_u8, 7_u8, 6_u8, 5_u8, 4_u8, 3_u8, 2_u8,
    1_u8,
];
static vrc7_mul_x2: [u8; 16] = [
    1_u8, 2_u8, 4_u8, 6_u8, 8_u8, 10_u8, 12_u8, 14_u8, 16_u8, 18_u8, 20_u8, 20_u8, 24_u8, 24_u8,
    30_u8, 30_u8,
];
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_sine_at")
)]
fn vrc7_sine_at(index: u32) -> i16 {
    let quad: u8 = (index >> 8_i32 & 3_u32) as u8;
    let pos: u8 = (index & 0xff_u32) as u8;
    let s: i16 = vrc7_sine[(if quad as u32 & 1_u32 != 0 {
        (0xff_u32).wrapping_sub(pos as u32) as u8 as i32
    } else {
        pos as i32
    }) as usize];
    (if quad as u32 & 2_u32 != 0 {
        -(s as i32) as i16 as i32
    } else {
        s as i32
    }) as i16
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_decode")
)]
fn vrc7_decode(dump: [u8; 4], s: &mut vrc7_slot_t) {
    s.mul = dump[0] & 0xf;
    s.tl = dump[1] & 0x3f;
    s.ar = dump[2] >> 4;
    s.dr = dump[2] & 0xf;
    s.sl = dump[3] >> 4;
    s.rr = dump[3] & 0xf;
    s.am = u8::from(dump[0] & 0x80 != 0);
    s.vib = u8::from(dump[0] & 0x40 != 0);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_set_instrument")
)]
fn vrc7_set_instrument(v: &mut vrc7_t, ch: u8, inst: u8) {
    let dump = if inst == 0 {
        v.inst_dump
    } else {
        let Some(dump) = vrc7_patch_rom.get(usize::from(inst - 1)).copied() else {
            return;
        };
        dump
    };
    let first = usize::from(ch) * 2;
    let Some(pair) = v.slot.get_mut(first..first + 2) else {
        return;
    };
    let [modulator, carrier] = pair else {
        return;
    };
    let [d0, d1, d2, d3, d4, d5, d6, d7] = dump;
    vrc7_decode([d0, d1, d2, d3], modulator);
    vrc7_decode([d4, d5, d6, d7], carrier);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_update_inc")
)]
fn vrc7_update_inc(v: &mut vrc7_t, ch: u8) {
    let ctl: u8 = v.reg[(0x20_u32).wrapping_add(ch as u32) as usize];
    let fnum: u16 = (((ctl as u32 & 0x1_u32) as u16 as i32) << 8_i32
        | v.reg[(0x10_u32).wrapping_add(ch as u32) as usize] as i32) as u16;
    let blk: u8 = ((ctl as i32 >> 1_i32) as u32 & 0x7_u32) as u8;
    let steps: u32 = (((fnum as u64) << blk as i32).wrapping_mul(73871_u64) >> 10_i32) as u32;
    let first = usize::from(ch) * 2;
    if let Some(pair) = v.slot.get_mut(first..first + 2) {
        for slot in pair {
            slot.inc = steps;
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_key_on")
)]
fn vrc7_key_on(v: &mut vrc7_t, ch: u8, on: u8) {
    let first = usize::from(ch) * 2;
    let Some(pair) = v.slot.get_mut(first..first + 2) else {
        return;
    };
    let [m, c] = pair else {
        return;
    };
    if on != 0 {
        c.key = 1_u8;
        m.key = c.key;
        c.eg_state = VRC7_EG_ATTACK as u8;
        m.eg_state = c.eg_state;
        if m.eg as u32 == 0_u32 {
            m.eg = 1_u16;
        }
        if c.eg as u32 == 0_u32 {
            c.eg = 1_u16;
        }
        v.key_status = (v.key_status as i32 | ((1_u32) << ch as i32) as u8 as i32) as u8;
    } else {
        c.key = 0_u8;
        m.key = c.key;
        c.eg_state = VRC7_EG_RELEASE as u8;
        m.eg_state = c.eg_state;
        v.key_status = (v.key_status as i32 & !((1_u32) << ch as i32) as u8 as i32) as u8;
    }
    v.active = (v.key_status as u32 != 0_u32) as u8;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_sustain_level")
)]
fn vrc7_sustain_level(sl: u8) -> u16 {
    (0x3ff_u32).wrapping_sub(
        (sl as u32)
            .wrapping_mul(0x3ff_u32)
            .wrapping_div(15_u32)
            .wrapping_mul(3_u32)
            .wrapping_div(4_u32) as u16 as u32,
    ) as u16
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_eg_tick")
)]
fn vrc7_eg_tick(s: &mut vrc7_slot_t) {
    match s.eg_state as i32 {
        VRC7_EG_ATTACK => {
            if s.ar as u32 == 0_u32 {
                s.eg = 0x3ff_u16;
                s.eg_state = VRC7_EG_DECAY as u8;
            } else {
                s.eg = (s.eg as u32).wrapping_add(
                    ((0x3ff_u32).wrapping_sub(s.eg as u32) >> vrc7_eg_shift[s.ar as usize] as i32)
                        .wrapping_add(1_u32),
                ) as u16;
                if s.eg as u32 >= 0x3ff_u32 {
                    s.eg = 0x3ff_u16;
                    s.eg_state = VRC7_EG_DECAY as u8;
                }
            }
        }
        VRC7_EG_DECAY => {
            let target: u16 = vrc7_sustain_level(s.sl);
            if s.eg as i32 > target as i32 {
                s.eg = (s.eg as u32).wrapping_sub(
                    (((s.eg as i32 - target as i32) >> vrc7_eg_shift[s.dr as usize] as i32) as u32)
                        .wrapping_add(1_u32),
                ) as u16;
            }
            if s.eg as i32 <= target as i32 {
                s.eg = target;
                s.eg_state = VRC7_EG_SUSTAIN as u8;
            }
        }
        VRC7_EG_SUSTAIN => {
            if s.key == 0 {
                s.eg_state = VRC7_EG_RELEASE as u8;
            }
        }
        VRC7_EG_RELEASE | _ => {
            if s.eg as u32 > 1_u32 {
                s.eg = (s.eg as u32).wrapping_sub(
                    ((s.eg as i32 >> vrc7_eg_shift[s.rr as usize] as i32) as u32)
                        .wrapping_add(1_u32),
                ) as u16;
            } else {
                s.eg = 0_u16;
                s.eg_state = VRC7_EG_OFF as u8;
            }
        }
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_sample")
)]
fn vrc7_sample(v: &mut vrc7_t) -> i16 {
    let mut acc: i32 = 0_i32;
    let mut ch: u8 = 0_u8;
    while (ch as i32) < VRC7_CHANNELS {
        if v.key_status & (1 << ch) != 0 {
            let first = usize::from(ch) * 2;
            let Some(pair) = v.slot.get_mut(first..first + 2) else {
                ch = ch.wrapping_add(1);
                continue;
            };
            let [m, c] = pair else {
                ch = ch.wrapping_add(1);
                continue;
            };
            let mut mod_0: i32 = vrc7_sine_at(m.phase >> 16_i32 & 0x3ff_u32) as i32;
            let mut gain: i32 = m.eg as i32 >> 2_i32;
            gain = (gain * (64_u32).wrapping_sub(m.tl as u32) as i32) >> 6_i32;
            mod_0 = (mod_0 * gain) >> 8_i32;
            let mut idx: i32 = (c.phase >> 16_i32 & 0x3ff_u32) as i32 + (mod_0 >> 6_i32);
            let mut car: i32 = vrc7_sine_at(idx as u32 & 0x3ff_u32) as i32;
            gain = c.eg as i32 >> 2_i32;
            gain = (gain * (64_u32).wrapping_sub(c.tl as u32) as i32) >> 6_i32;
            car = (car * gain) >> 8_i32;
            acc += (car * (16_u32).wrapping_sub(v.volume[ch as usize] as u32) as i32) >> 4_i32;
            m.phase = m
                .phase
                .wrapping_add(m.inc.wrapping_mul(vrc7_mul_x2[m.mul as usize] as u32) >> 1_i32);
            c.phase = c
                .phase
                .wrapping_add(c.inc.wrapping_mul(vrc7_mul_x2[c.mul as usize] as u32) >> 1_i32);
        }
        ch = ch.wrapping_add(1);
    }
    (acc >> 6_i32) as i16
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_exp_vrc7_write")
)]
fn nes_exp_vrc7_write(v: &mut vrc7_t, address: u16, data: u8) {
    match address as u32 & 0xf030_u32 {
        36880 => {
            v.current_reg = data;
            return;
        }
        36912 => {}
        57344 => {
            v.muted = (data as u32 & 0x40_u32 != 0_u32) as u8;
            return;
        }
        _ => return,
    }
    if v.muted != 0 {
        return;
    }
    let reg: u8 = (v.current_reg as u32 & 0x3f_u32) as u8;
    v.reg[reg as usize] = data;
    if reg as u32 <= 0x7_u32 {
        v.inst_dump[reg as usize] = data;
        let mut ch: u8 = 0_u8;
        while (ch as i32) < VRC7_CHANNELS {
            if (v.reg[(0x30_u32).wrapping_add(ch as u32) as usize] as i32 >> 4_i32) as u32 & 0xf_u32
                == 0_u32
            {
                vrc7_set_instrument(v, ch, 0_u8);
            }
            ch = ch.wrapping_add(1);
        }
    } else if reg as u32 >= 0x30_u32 && reg as u32 <= 0x38_u32 {
        let ch_0: u8 = (reg as u32).wrapping_sub(0x30_u32) as u8;
        v.volume[ch_0 as usize] = (data as u32 & 0xf_u32) as u8;
        vrc7_set_instrument(v, ch_0, ((data as i32 >> 4_i32) as u32 & 0xf_u32) as u8);
    } else if reg as u32 >= 0x10_u32 && reg as u32 <= 0x18_u32 {
        vrc7_update_inc(v, (reg as u32).wrapping_sub(0x10_u32) as u8);
    } else if reg as u32 >= 0x20_u32 && reg as u32 <= 0x28_u32 {
        let ch_1: u8 = (reg as u32).wrapping_sub(0x20_u32) as u8;
        vrc7_update_inc(v, ch_1);
        vrc7_key_on(v, ch_1, (data as u32 & 0x10_u32 != 0_u32) as u8);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_exp_vrc7_render")
)]
fn nes_exp_vrc7_render(
    v: &mut vrc7_t,
    buffer: &mut [u8],
    mut start: u16,
    mut count: u16,
    mut step_q8: u32,
) {
    if v.active as u32 == 0_u32 {
        return;
    }
    let eg_need: u32 = (256_u32)
        .wrapping_mul(4_u32)
        .wrapping_mul(44100_u32)
        .wrapping_div(49716_u32);
    let mut i: u16 = 0_u16;
    while (i as i32) < count as i32 {
        let level: i16 = vrc7_sample(v);
        let index = usize::from(start.wrapping_add(i));
        let mut mixed: i32 = buffer[index] as i32 + (level as i32 >> 4_i32);
        if mixed > 255_i32 {
            mixed = 255_i32;
        } else if mixed < 0_i32 {
            mixed = 0_i32;
        }
        buffer[index] = mixed as u8;
        v.eg_acc = v.eg_acc.wrapping_add(256_u32);
        if v.eg_acc >= eg_need {
            v.eg_acc = v.eg_acc.wrapping_sub(eg_need);
            let mut ch: u8 = 0_u8;
            while (ch as i32) < VRC7_CHANNELS {
                if !((v.key_status as i32 & ((1_u32) << ch as i32) as u8 as i32) as u32 == 0_u32) {
                    let first = usize::from(ch) * 2;
                    vrc7_eg_tick(&mut v.slot[first]);
                    vrc7_eg_tick(&mut v.slot[first + 1]);
                }
                ch = ch.wrapping_add(1);
            }
        }
        i = i.wrapping_add(1);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_expansion_write")
)]
pub(crate) fn nes_apu_expansion_write(nes: &mut nes, address: u16, data: u8) {
    nes_apu_expansion_write_state(
        nes.nes_mapper.mapper_audio,
        &mut nes.nes_apu.exp_audio,
        address,
        data,
    );
}

fn nes_apu_expansion_write_state(mapper_audio: u8, a: &mut nes_apu_exp_t, address: u16, data: u8) {
    match mapper_audio as i32 {
        NES_APU_EXP_VRC6 => match address as u32 & 0xf003_u32 {
            36864..=36866 => {
                vrc6_pulse_write(a, 0_u8, address, data);
            }
            36867 => {
                a.vrc6_halt = (data as u32 & 0x1_u32 != 0_u32) as u8;
                a.vrc6_shift = (if data as u32 & 0x4_u32 != 0_u32 {
                    8_u32
                } else if data as u32 & 0x2_u32 != 0_u32 {
                    4_u32
                } else {
                    0_u32
                }) as u8;
            }
            40960..=40962 => {
                vrc6_pulse_write(a, 1_u8, address, data);
            }
            45056..=45058 => {
                vrc6_saw_write(a, address, data);
            }
            _ => {}
        },
        NES_APU_EXP_N163 => match address as u32 & 0xf800_u32 {
            18432 => {
                a.n163_ram[(a.n163_ram_position as u32 & 0x7f_u32) as usize] = data;
                if a.n163_auto_increment != 0 {
                    a.n163_ram_position =
                        ((a.n163_ram_position as u32).wrapping_add(1_u32) & 0x7f_u32) as u8;
                }
            }
            57344 => {
                a.n163_disable = (data as u32 & 0x40_u32 != 0_u32) as u8;
            }
            63488 => {
                a.n163_ram_position = (data as u32 & 0x7f_u32) as u8;
                a.n163_auto_increment = (data as u32 & 0x80_u32 != 0_u32) as u8;
            }
            _ => {}
        },
        NES_APU_EXP_S5B => match address as u32 & 0xe000_u32 {
            49152 => {
                a.s5b_current_register = data;
            }
            57344 if a.s5b_current_register as u32 <= 0xf_u32 => {
                a.s5b_regs[a.s5b_current_register as usize] = data;
            }
            _ => {}
        },
        NES_APU_EXP_VRC7 => nes_exp_vrc7_write(&mut a.vrc7, address, data),
        NES_APU_EXP_MMC5 => match address as i32 {
            20480..=20483 => {
                mmc5_square_write(a, 0_u8, address, data);
            }
            20484..=20487 => {
                mmc5_square_write(a, 1_u8, address, data);
            }
            20496 => {
                a.mmc5_pcm_read_mode = (data as u32 & 0x1_u32 != 0_u32) as u8;
                a.mmc5_pcm_irq_enabled = (data as u32 & 0x80_u32 != 0_u32) as u8;
            }
            20497 => {
                if a.mmc5_pcm_read_mode == 0 && data as u32 != 0_u32 {
                    a.mmc5_pcm_output = data;
                }
            }
            20501 => {
                a.mmc5_square[0_usize].enabled = (data as u32 & 0x1_u32 != 0_u32) as u8;
                a.mmc5_square[1_usize].enabled = (data as u32 & 0x2_u32 != 0_u32) as u8;
                if a.mmc5_square[0_usize].enabled == 0 {
                    a.mmc5_square[0_usize].length_counter = 0_u8;
                }
                if a.mmc5_square[1_usize].enabled == 0 {
                    a.mmc5_square[1_usize].length_counter = 0_u8;
                }
            }
            _ => {}
        },
        _ => {}
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_expansion_read")
)]
pub(crate) fn nes_apu_expansion_read(nes: &mut nes, address: u16) -> u8 {
    nes_apu_expansion_read_state(
        nes.nes_mapper.mapper_audio,
        &mut nes.nes_apu.exp_audio,
        address,
    )
}

fn nes_apu_expansion_read_state(mapper_audio: u8, a: &mut nes_apu_exp_t, address: u16) -> u8 {
    if mapper_audio as i32 == NES_APU_EXP_N163 && address as u32 & 0xf800_u32 == 0x4800_u32 {
        let value: u8 = a.n163_ram[(a.n163_ram_position as u32 & 0x7f_u32) as usize];
        if a.n163_auto_increment != 0 {
            a.n163_ram_position =
                ((a.n163_ram_position as u32).wrapping_add(1_u32) & 0x7f_u32) as u8;
        }
        return value;
    }
    if mapper_audio as i32 == NES_APU_EXP_MMC5 {
        match address {
            20496 => return 0_u8,
            20501 => {
                let mut status: u8 = 0_u8;
                if a.mmc5_square[0_usize].length_counter as u32 > 0_u32 {
                    status = (status as u32 | 0x1_u32) as u8;
                }
                if a.mmc5_square[1_usize].length_counter as u32 > 0_u32 {
                    status = (status as u32 | 0x2_u32) as u8;
                }
                return status;
            }
            _ => {}
        }
    }
    0_u8
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_expansion_render")
)]
pub(crate) fn nes_apu_expansion_render(
    mapper_audio: u8,
    a: &mut nes_apu_exp_t,
    buffer: &mut [u8],
    mut start: u16,
    mut count: u16,
    mut cycles: u32,
) {
    if count as u32 == 0_u32 || mapper_audio as i32 == NES_APU_EXP_NONE {
        return;
    }
    let step_q8: u32 = ((cycles as u64) << 8_i32).wrapping_div(count as u64) as u32;
    match mapper_audio as i32 {
        NES_APU_EXP_N163 => {
            let mut i: u16 = 0_u16;
            while (i as i32) < count as i32 {
                let level: i16 = n163_advance(a, step_q8);
                let index = usize::from(start.wrapping_add(i));
                let mixed: i32 = buffer[index] as i32 + level as i32 / 3_i32;
                buffer[index] = (if mixed < 0_i32 {
                    0_i32
                } else if mixed > 255_i32 {
                    255_i32
                } else {
                    mixed
                }) as u8;
                i = i.wrapping_add(1);
            }
        }
        NES_APU_EXP_VRC6 => {
            let mut acc_q8: u32 = a.n163_acc;
            let mut i_0: u16 = 0_u16;
            while (i_0 as i32) < count as i32 {
                acc_q8 = acc_q8.wrapping_add(step_q8);
                while acc_q8 >= 256_u32 {
                    acc_q8 = acc_q8.wrapping_sub(256_u32);
                    vrc6_clock(a);
                }
                let index = usize::from(start.wrapping_add(i_0));
                let mixed_0: i32 = buffer[index] as i32 + vrc6_level(a) as i32 / 2_i32;
                buffer[index] = (if mixed_0 < 0_i32 {
                    0_i32
                } else if mixed_0 > 255_i32 {
                    255_i32
                } else {
                    mixed_0
                }) as u8;
                i_0 = i_0.wrapping_add(1);
            }
            a.n163_acc = acc_q8;
        }
        NES_APU_EXP_S5B => {
            let mut acc_q8_0: u32 = a.s5b_acc;
            let mut i_1: u16 = 0_u16;
            while (i_1 as i32) < count as i32 {
                acc_q8_0 = acc_q8_0.wrapping_add(step_q8);
                while acc_q8_0 >= 512_u32 {
                    acc_q8_0 = acc_q8_0.wrapping_sub(512_u32);
                    s5b_clock(a);
                }
                let index = usize::from(start.wrapping_add(i_1));
                let mixed_1: i32 = buffer[index] as i32 + s5b_level(a) as i32 / 3_i32;
                buffer[index] = (if mixed_1 < 0_i32 {
                    0_i32
                } else if mixed_1 > 255_i32 {
                    255_i32
                } else {
                    mixed_1
                }) as u8;
                i_1 = i_1.wrapping_add(1);
            }
            a.s5b_acc = acc_q8_0;
        }
        NES_APU_EXP_MMC5 => {
            mmc5_render(a, buffer, start, count, step_q8);
        }
        NES_APU_EXP_VRC7 => {
            nes_exp_vrc7_render(&mut a.vrc7, buffer, start, count, step_q8);
        }
        _ => {}
    };
}

#[cfg(test)]
mod frame_counter_audio_tests {
    use super::*;
    use crate::nes;
    use core::sync::atomic::{AtomicUsize, Ordering};

    static EMITTED: AtomicUsize = AtomicUsize::new(0);
    static LAST_LEN: AtomicUsize = AtomicUsize::new(0);

    unsafe fn count_audio(_data: &mut (), samples: &[u8]) {
        EMITTED.fetch_add(1, Ordering::Relaxed);
        LAST_LEN.store(samples.len(), Ordering::Relaxed);
    }

    #[test]
    fn mid_frame_4017_writes_still_emit_one_full_frame_of_samples() {
        unsafe {
            let mut core = nes::nes_init();
            nes::nes_timing_set_ntsc(&mut core);
            nes_apu_init(&mut *core);
            core.output.audio = Some(count_audio);
            // An NTSC frame runs four APU steps. Rewriting $4017 between the
            // second and third used to restart the sample quarters, so the
            // frame never reached the step that hands samples to the host.
            for _ in 0..10 {
                nes_apu_frame(&mut core);
                nes_apu_frame(&mut core);
                nes_write_apu_register(&mut core.nes_apu, core.timing.frame_rate, 0x4017, 0x40);
                nes_apu_frame(&mut core);
                nes_apu_frame(&mut core);
            }
        }
        assert_eq!(EMITTED.load(Ordering::Relaxed), 10);
        assert_eq!(LAST_LEN.load(Ordering::Relaxed), 735);
    }
}

#[cfg(test)]
mod pal_period_tests {
    use super::*;
    use crate::nes;

    #[test]
    fn region_selects_literal_dmc_periods_and_noise_shift_states() {
        // NESdev APU_DMC/APU_Noise hardware tables. Noise states result from
        // 183 NTSC / 220 PAL samples, floor(N * CPU / (44100 * period))
        // 15-bit shifts from 1 with bit0 XOR bit1 feedback into bit14.
        const DMC: [[u16; 16]; 2] = [
            [
                428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
            ],
            [
                398, 354, 316, 298, 276, 236, 210, 198, 176, 148, 132, 118, 98, 78, 66, 50,
            ],
        ];
        const NOISE: [[u16; 16]; 2] = [
            [
                13093, 32083, 8189, 383, 2079, 13056, 8199, 30720, 640, 16387, 3072, 2, 64, 256,
                4096, 16384,
            ],
            [
                21519, 24582, 10654, 864, 6168, 2720, 34, 30, 24578, 1280, 192, 12288, 16, 128,
                2048, 8192,
            ],
        ];
        unsafe {
            for region in 0..2 {
                for rate in 0..16 {
                    let mut core = nes::nes_init();
                    if region == 0 {
                        nes::nes_timing_set_ntsc(&mut core);
                    } else {
                        nes::nes_timing_set_pal(&mut core);
                    }
                    nes_apu_init(&mut *core);
                    assert_eq!((*core).nes_apu.dmc.timer_period, DMC[region][0]);
                    nes_write_apu_register(
                        &mut core.nes_apu,
                        core.timing.frame_rate,
                        0x4010,
                        rate as u8,
                    );
                    assert_eq!((*core).nes_apu.dmc.timer_period, DMC[region][rate]);
                    nes_write_apu_register(&mut core.nes_apu, core.timing.frame_rate, 0x4015, 8);
                    nes_write_apu_register(&mut core.nes_apu, core.timing.frame_rate, 0x400c, 0x1f);
                    nes_write_apu_register(
                        &mut core.nes_apu,
                        core.timing.frame_rate,
                        0x400e,
                        rate as u8,
                    );
                    nes_write_apu_register(&mut core.nes_apu, core.timing.frame_rate, 0x400f, 0);
                    nes_apu_frame(&mut *core);
                    assert_eq!(
                        (*core).nes_apu.noise.lfsr,
                        NOISE[region][rate],
                        "region{region} rate{rate}"
                    );
                    nes::nes_deinit(core);
                }
            }
        }
    }
}
