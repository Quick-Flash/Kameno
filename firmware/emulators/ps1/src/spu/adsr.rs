// SPDX-License-Identifier: GPL-3.0-or-later

//! SPU ADSR envelope generator (replaces `plugins/dfsound/adsr.c`).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AdsrState {
    Attack = 0,
    Decay = 1,
    Sustain = 2,
    Release = 3,
}

#[derive(Clone, Copy)]
pub struct AdsrInfo {
    pub state: AdsrState,
    pub attack_mode_exp: bool,
    pub sustain_mode_exp: bool,
    pub sustain_increase: bool,
    pub release_mode_exp: bool,
    pub attack_rate: u8,
    pub decay_rate: u8,
    pub sustain_level: u8,
    pub sustain_rate: u8,
    pub release_rate: u8,
    pub envelope_vol: i32,
    pub step_counter: i32,
}

impl AdsrInfo {
    pub const fn new() -> Self {
        Self {
            state: AdsrState::Attack,
            attack_mode_exp: false,
            sustain_mode_exp: false,
            sustain_increase: true,
            release_mode_exp: false,
            attack_rate: 0,
            decay_rate: 0,
            sustain_level: 0x0f,
            sustain_rate: 0,
            release_rate: 0,
            envelope_vol: 0,
            step_counter: 0,
        }
    }

    #[inline(always)]
    pub fn start(&mut self) {
        self.state = AdsrState::Attack;
        self.envelope_vol = 0;
        self.step_counter = 0;
    }
}

#[derive(Clone, Copy)]
enum AdsrKind {
    NoExp,
    ExpInc,
    ExpDec,
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn adsr_inner(
    samples: &mut [i32],
    mut ns: usize,
    ns_to: usize,
    vol: &mut i32,
    env_step: i32,
    cycles: &mut i32,
    cycles_step: i32,
    kind: AdsrKind,
) -> usize {
    let mut v = *vol;
    let mut c = *cycles;
    match kind {
        AdsrKind::NoExp => {
            if cycles_step == 0x8000 {
                for sample in &mut samples[ns..ns_to] {
                    if v & 0x8000 != 0 {
                        break;
                    }
                    *sample = sample.wrapping_mul(v) >> 15;
                    ns += 1;
                    v = v.wrapping_add(env_step);
                }
            } else {
                for sample in &mut samples[ns..ns_to] {
                    *sample = sample.wrapping_mul(v) >> 15;
                    ns += 1;
                    c = c.wrapping_add(cycles_step);
                    if (c & 0x8000) != 0 {
                        c = 0;
                        v = v.wrapping_add(env_step);
                        if (v & 0x8000) != 0 {
                            break;
                        }
                    }
                }
            }
        }
        AdsrKind::ExpInc => {
            let mut step_exp = if v >= 0x6000 { (cycles_step >> 2).max(1) } else { cycles_step };
            for sample in &mut samples[ns..ns_to] {
                *sample = sample.wrapping_mul(v) >> 15;
                ns += 1;
                c = c.wrapping_add(step_exp);
                if (c & 0x8000) != 0 {
                    c = 0;
                    step_exp = if v >= 0x6000 { (cycles_step >> 2).max(1) } else { cycles_step };
                    v = v.wrapping_add(env_step);
                    if v >= 0x8000 {
                        break;
                    }
                }
            }
        }
        AdsrKind::ExpDec => {
            for sample in &mut samples[ns..ns_to] {
                *sample = sample.wrapping_mul(v) >> 15;
                ns += 1;
                c = c.wrapping_add(cycles_step);
                if (c & 0x8000) != 0 {
                    c = 0;
                    v = v.wrapping_add(env_step.wrapping_mul(v) >> 15);
                    if v <= 0 {
                        break;
                    }
                }
            }
        }
    }
    *vol = v;
    *cycles = c;
    ns
}

/// Apply ADSR envelope to `samples[..ns_to]`. Returns the number of non-silent
/// samples produced (if `< ns_to`, the channel has finished releasing).
pub fn mix_adsr(samples: &mut [i32], adsr: &mut AdsrInfo, ns_to: usize) -> usize {
    let mut vol = adsr.envelope_vol;
    let mut cycles = adsr.step_counter;
    let mut ns = 0usize;

    let mut frozen = false;
    let mut state = adsr.state;

    if state == AdsrState::Attack {
        if adsr.attack_rate == 0x7f {
            frozen = true;
        } else {
            let rate = i32::from(adsr.attack_rate >> 2);
            let cycles_step = (0x8000 >> (rate - 11).max(0)).max(1);
            let env_step = (7 - i32::from(adsr.attack_rate & 3)) << (11 - rate).max(0);
            let kind = if adsr.attack_mode_exp { AdsrKind::ExpInc } else { AdsrKind::NoExp };
            ns = adsr_inner(samples, ns, ns_to, &mut vol, env_step, &mut cycles, cycles_step, kind);
            if vol >= 0x7fff {
                vol = 0x7fff;
                state = AdsrState::Decay;
            }
        }
    }

    if !frozen && state == AdsrState::Decay {
        let level = (i32::from(adsr.sustain_level) + 1) << 11;
        let dr = i32::from(adsr.decay_rate);
        let cycles_step = 0x8000 >> (dr - 11).max(0);
        let env_step = ((-8i32) as u32).wrapping_shl((11 - dr).max(0) as u32) as i32;
        while ns < ns_to {
            samples[ns] = (samples[ns].wrapping_mul(vol)) >> 15;
            ns += 1;
            cycles = cycles.wrapping_add(cycles_step);
            if (cycles & 0x8000) != 0 {
                cycles = 0;
                vol = vol.wrapping_add(env_step.wrapping_mul(vol) >> 15);
                if vol < level {
                    break;
                }
            }
        }
        if vol < level {
            state = AdsrState::Sustain;
            adsr.envelope_vol = vol;
        }
    }

    if !frozen && state == AdsrState::Sustain {
        if adsr.sustain_increase && vol >= 0x7fff {
            vol = 0x7fff;
            ns = ns_to;
        } else if adsr.sustain_rate == 0x7f {
            frozen = true;
        } else {
            let rate = i32::from(adsr.sustain_rate >> 2);
            let cycles_step = (0x8000 >> (rate - 11).max(0)).max(1);
            let mut env_step = (7 - i32::from(adsr.sustain_rate & 3)) << (11 - rate).max(0);
            if adsr.sustain_increase {
                let kind = if adsr.sustain_mode_exp { AdsrKind::ExpInc } else { AdsrKind::NoExp };
                ns = adsr_inner(samples, ns, ns_to, &mut vol, env_step, &mut cycles, cycles_step, kind);
                if vol >= 0x7fff {
                    vol = 0x7fff;
                    ns = ns_to;
                }
            } else {
                env_step = !env_step;
                let kind = if adsr.sustain_mode_exp { AdsrKind::ExpDec } else { AdsrKind::NoExp };
                ns = adsr_inner(samples, ns, ns_to, &mut vol, env_step, &mut cycles, cycles_step, kind);
                if vol <= 0 {
                    vol = 0;
                    for s in &mut samples[ns..ns_to] {
                        *s = 0;
                    }
                    ns = ns_to;
                }
            }
        }
    }

    if !frozen && state == AdsrState::Release {
        if adsr.release_rate == 0x1f {
            frozen = true;
        } else {
            let rr = i32::from(adsr.release_rate);
            let cycles_step = (0x8000 >> (rr - 11).max(0)).max(1);
            let env_step = ((-8i32) as u32).wrapping_shl((11 - rr).max(0) as u32) as i32;
            let kind = if adsr.release_mode_exp { AdsrKind::ExpDec } else { AdsrKind::NoExp };
            ns = adsr_inner(samples, ns, ns_to, &mut vol, env_step, &mut cycles, cycles_step, kind);
            vol = vol.max(0);
        }
    }

    adsr.state = state;
    if frozen {
        if vol < 0x7ff0 {
            for s in &mut samples[ns..ns_to] {
                *s = s.wrapping_mul(vol) >> 15;
            }
        }
        return ns_to;
    }

    adsr.envelope_vol = vol;
    adsr.step_counter = cycles;
    ns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_attack_reaches_peak_and_transitions_to_decay() {
        let mut adsr = AdsrInfo::new();
        adsr.start();
        adsr.attack_rate = 0; // fastest attack
        adsr.decay_rate = 0x0f;
        adsr.sustain_level = 0x08;
        let mut buf = [0x4000i32; 64];
        let n = mix_adsr(&mut buf, &mut adsr, 64);
        assert_eq!(n, 64);
        assert_eq!(adsr.state, AdsrState::Decay);
        assert!(adsr.envelope_vol > 0x7000);
    }

    #[test]
    fn release_silences_channel() {
        let mut adsr = AdsrInfo::new();
        adsr.state = AdsrState::Release;
        adsr.envelope_vol = 0x4000;
        adsr.release_rate = 0; // fastest linear release
        let mut buf = [0x4000i32; 64];
        let n = mix_adsr(&mut buf, &mut adsr, 64);
        assert!(n < 64);
        assert_eq!(adsr.envelope_vol, 0);
    }
}
