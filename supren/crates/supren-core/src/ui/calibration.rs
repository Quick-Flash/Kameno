/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::{Active, EncoderConfig, InputConfig, UIButtonsConfig};

/// Settling frames before detection begins (~2s at 30 FPS).
/// During this time the wizard observes the resting pin state so it can
/// handle Active::High inputs (normally-LOW pins) correctly.
const SETTLE_FRAMES: u8 = 60;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CalibrationStep {
    ButtonLeft,
    ButtonUp,
    ButtonRight,
    ButtonDown,
    ButtonCenter,
    EncoderA,
    EncoderB,
    Done,
}

impl CalibrationStep {
    pub const TOTAL: u8 = 7;

    pub fn index(self) -> u8 {
        match self {
            Self::ButtonLeft => 0,
            Self::ButtonUp => 1,
            Self::ButtonRight => 2,
            Self::ButtonDown => 3,
            Self::ButtonCenter => 4,
            Self::EncoderA => 5,
            Self::EncoderB => 6,
            Self::Done => 7,
        }
    }

    fn next(self) -> Self {
        match self {
            Self::ButtonLeft => Self::ButtonUp,
            Self::ButtonUp => Self::ButtonRight,
            Self::ButtonRight => Self::ButtonDown,
            Self::ButtonDown => Self::ButtonCenter,
            Self::ButtonCenter => Self::EncoderA,
            Self::EncoderA => Self::EncoderB,
            Self::EncoderB => Self::Done,
            Self::Done => Self::Done,
        }
    }

    /// Returns (action_verb, input_label) for the display prompt.
    pub fn prompt(self) -> (&'static str, &'static str) {
        match self {
            Self::ButtonLeft => ("PRESS", "LEFT"),
            Self::ButtonUp => ("PRESS", "UP"),
            Self::ButtonRight => ("PRESS", "RIGHT"),
            Self::ButtonDown => ("PRESS", "DOWN"),
            Self::ButtonCenter => ("PRESS", "CENTER"),
            // Direction given so the user knows which way to turn for consistency.
            Self::EncoderA => ("TURN CW", "ENCODER"),
            Self::EncoderB => ("TURN CW", "ENCODER"),
            Self::Done => ("DONE", ""),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CalibrationResult {
    pub ui: UIButtonsConfig,
    pub encoder: EncoderConfig,
}

/// Detects MCP23017 pin assignments for UI buttons and encoder via user interaction.
///
/// Settling period: the wizard first observes `SETTLE_FRAMES` frames of idle GPIO to
/// learn the true resting state. This correctly handles Active::High inputs (normally-LOW
/// pins) without assuming pull-up 0xFFFF.
///
/// All detection is edge-based — a pin activates when it changes from `prev_io` AND ends
/// up different from `baseline`. Fires on press, not on hold or release.
///
/// RAW_IO must be a Channel (not Signal) so each transition arrives in temporal order.
/// This ensures the first encoder pin to fire CW is correctly identified as A.
pub struct CalibrationWizard {
    pub step: CalibrationStep,
    /// True while the wizard is observing idle state (not yet accepting input).
    pub settling: bool,
    /// Counts down from SETTLE_FRAMES to 0. Exposed so the renderer can show progress.
    pub settle_frames_remaining: u8,
    /// Learned GPIO state with no buttons pressed (set continuously during settling).
    baseline: u32,
    /// Previous raw IO sample, for edge detection.
    prev_io: u32,
    /// Bitmask of pins already assigned; prevents the same pin mapping to two inputs.
    used_mask: u32,
    pub result: CalibrationResult,
}

impl CalibrationWizard {
    pub fn new() -> Self {
        Self {
            step: CalibrationStep::ButtonLeft,
            settling: true,
            settle_frames_remaining: SETTLE_FRAMES,
            baseline: 0,
            prev_io: 0,
            used_mask: 0,
            result: CalibrationResult {
                ui: UIButtonsConfig {
                    left: InputConfig {
                        pin: 0,
                        active: Active::Low,
                    },
                    up: InputConfig {
                        pin: 1,
                        active: Active::Low,
                    },
                    right: InputConfig {
                        pin: 2,
                        active: Active::Low,
                    },
                    down: InputConfig {
                        pin: 3,
                        active: Active::Low,
                    },
                    center: InputConfig {
                        pin: 4,
                        active: Active::Low,
                    },
                },
                encoder: EncoderConfig {
                    a: InputConfig {
                        pin: 5,
                        active: Active::Low,
                    },
                    b: InputConfig {
                        pin: 6,
                        active: Active::Low,
                    },
                },
            },
        }
    }

    /// Feed a packed sample from RAW_IO. Returns true if the step advanced.
    ///
    /// `sample` encoding: high 16 bits = INTCAP (GPIO state at interrupt time),
    /// low 16 bits = current GPIO state.
    pub fn update(&mut self, sample: u32) -> bool {
        let gpio = sample & 0xFFFF;
        let intcap = (sample >> 16) & 0xFFFF;

        // Settling phase: learn resting state from current GPIO, don't accept input.
        if self.settling {
            self.baseline = gpio;
            self.prev_io = gpio;
            if self.settle_frames_remaining > 0 {
                self.settle_frames_remaining -= 1;
            } else {
                self.settling = false;
            }
            return false;
        }

        if self.step == CalibrationStep::Done {
            return false;
        }

        let pin = if self.step == CalibrationStep::EncoderA {
            // INTCAP captures the GPIO state at the instant the interrupt fired — before
            // the second encoder pin could have changed. Using it we can identify which
            // pin was FIRST to go active on a CW turn, giving correct A/B assignment.
            // If both pins somehow changed before the interrupt latched (physically rare
            // for a mechanical encoder), fall back to lowest-bit selection.
            let first_changed = (intcap ^ self.baseline) & !self.used_mask;
            let all_changed = (gpio ^ self.baseline) & !self.used_mask;
            let candidates = if first_changed != 0 {
                first_changed
            } else {
                all_changed
            };
            self.prev_io = gpio;
            if candidates == 0 {
                return false;
            }
            candidates.trailing_zeros() as u8
        } else {
            // Edge detection for buttons and EncoderB: fires when a pin changes AND
            // its new state differs from baseline (press, not release).
            let edges = gpio ^ self.prev_io;
            self.prev_io = gpio;
            let newly_activated = edges & (gpio ^ self.baseline) & !self.used_mask;
            if newly_activated == 0 {
                return false;
            }
            newly_activated.trailing_zeros() as u8
        };

        let active = polarity(self.baseline, pin);
        let config = InputConfig { pin, active };
        match self.step {
            CalibrationStep::ButtonLeft => self.result.ui.left = config,
            CalibrationStep::ButtonUp => self.result.ui.up = config,
            CalibrationStep::ButtonRight => self.result.ui.right = config,
            CalibrationStep::ButtonDown => self.result.ui.down = config,
            CalibrationStep::ButtonCenter => self.result.ui.center = config,
            CalibrationStep::EncoderA => self.result.encoder.a = config,
            CalibrationStep::EncoderB => self.result.encoder.b = config,
            CalibrationStep::Done => {}
        }
        self.used_mask |= 1u32 << pin;
        self.step = self.step.next();
        true
    }

    /// Returns the final result only when all steps are complete.
    pub fn final_result(&self) -> Option<CalibrationResult> {
        (self.step == CalibrationStep::Done).then_some(self.result)
    }
}

impl Default for CalibrationWizard {
    fn default() -> Self {
        Self::new()
    }
}

/// Polarity of a pin relative to its learned baseline.
/// Baseline HIGH (1) → pin goes LOW on activation → Active::Low.
/// Baseline LOW  (0) → pin goes HIGH on activation → Active::High.
#[inline]
fn polarity(baseline: u32, pin: u8) -> Active {
    if (baseline >> pin) & 1 == 1 {
        Active::Low
    } else {
        Active::High
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Packs a sample where INTCAP mirrors the live GPIO state (the common case
    /// outside of the EncoderA-specific tests below).
    fn idle_sample(baseline: u16) -> u32 {
        (baseline as u32) | ((baseline as u32) << 16)
    }

    fn gpio_sample(gpio: u16) -> u32 {
        (gpio as u32) | ((gpio as u32) << 16)
    }

    /// Drives the wizard through `SETTLE_FRAMES + 1` idle frames so it learns
    /// `baseline` and exits the settling phase.
    fn settle(wizard: &mut CalibrationWizard, baseline: u16) {
        for _ in 0..=SETTLE_FRAMES {
            wizard.update(idle_sample(baseline));
        }
        assert!(!wizard.settling, "wizard should have exited settling");
    }

    /// Toggles `pin` away from `baseline` (a "press"), feeds it to the wizard,
    /// then returns the GPIO to `baseline` (a "release"). Returns whether the
    /// press edge advanced the current step.
    fn press_and_release(wizard: &mut CalibrationWizard, baseline: u16, pin: u8) -> bool {
        let pressed = baseline ^ (1u16 << pin);
        let advanced = wizard.update(gpio_sample(pressed));
        wizard.update(gpio_sample(baseline));
        advanced
    }

    #[test]
    fn test_settling_phase_learns_baseline_and_ignores_input() {
        let mut wizard = CalibrationWizard::new();
        assert!(wizard.settling);
        assert_eq!(wizard.settle_frames_remaining, SETTLE_FRAMES);

        for i in 0..SETTLE_FRAMES {
            let advanced = wizard.update(idle_sample(0xFFFF));
            assert!(!advanced, "settling phase must not advance the step");
            assert_eq!(wizard.settle_frames_remaining, SETTLE_FRAMES - 1 - i);
        }
        assert!(wizard.settling, "still settling on the last counted frame");

        // The next frame is the one that flips settling off.
        let advanced = wizard.update(idle_sample(0xFFFF));
        assert!(!advanced);
        assert!(!wizard.settling);
        assert_eq!(wizard.step, CalibrationStep::ButtonLeft);
    }

    #[test]
    fn test_detects_active_low_when_baseline_is_high() {
        let mut wizard = CalibrationWizard::new();
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        assert!(press_and_release(&mut wizard, baseline, 0));
        assert_eq!(
            wizard.result.ui.left,
            InputConfig {
                pin: 0,
                active: Active::Low
            }
        );
        assert_eq!(wizard.step, CalibrationStep::ButtonUp);
    }

    #[test]
    fn test_detects_active_high_when_baseline_is_low() {
        let mut wizard = CalibrationWizard::new();
        let baseline: u16 = 0x0000;
        settle(&mut wizard, baseline);

        assert!(press_and_release(&mut wizard, baseline, 0));
        assert_eq!(
            wizard.result.ui.left,
            InputConfig {
                pin: 0,
                active: Active::High
            }
        );
    }

    #[test]
    fn test_used_pin_cannot_be_reassigned() {
        let mut wizard = CalibrationWizard::new();
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        assert!(press_and_release(&mut wizard, baseline, 0));
        assert_eq!(wizard.step, CalibrationStep::ButtonUp);

        // Re-pressing the pin already claimed by ButtonLeft must be ignored —
        // the wizard should keep waiting for a fresh, unused pin.
        let advanced = press_and_release(&mut wizard, baseline, 0);
        assert!(!advanced);
        assert_eq!(wizard.step, CalibrationStep::ButtonUp);
    }

    #[test]
    fn test_encoder_a_prefers_intcap_first_changed_pin() {
        let mut wizard = CalibrationWizard::new();
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        for pin in 0..5 {
            assert!(press_and_release(&mut wizard, baseline, pin));
        }
        assert_eq!(wizard.step, CalibrationStep::EncoderA);

        // By the time of sampling, GPIO shows both pin 5 and 6 changed, but
        // INTCAP latched the instant only pin 5 had moved — that's the pin
        // that turned first and must be assigned to EncoderA ("A").
        let gpio = baseline ^ (1 << 5) ^ (1 << 6);
        let intcap = baseline ^ (1 << 5);
        let advanced = wizard.update((gpio as u32) | ((intcap as u32) << 16));

        assert!(advanced);
        assert_eq!(wizard.result.encoder.a.pin, 5);
        assert_eq!(wizard.step, CalibrationStep::EncoderB);
    }

    #[test]
    fn test_encoder_a_falls_back_to_gpio_when_intcap_uninformative() {
        let mut wizard = CalibrationWizard::new();
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        for pin in 0..5 {
            assert!(press_and_release(&mut wizard, baseline, pin));
        }
        assert_eq!(wizard.step, CalibrationStep::EncoderA);

        // INTCAP captured nothing useful (it equals the baseline, e.g. the
        // interrupt fired before either pin moved) — fall back to whichever
        // pin the live GPIO shows as changed.
        let gpio = baseline ^ (1 << 6);
        let intcap = baseline;
        let advanced = wizard.update((gpio as u32) | ((intcap as u32) << 16));

        assert!(advanced);
        assert_eq!(wizard.result.encoder.a.pin, 6);
    }

    #[test]
    fn test_final_result_is_none_until_done() {
        let wizard = CalibrationWizard::new();
        assert!(wizard.final_result().is_none());
    }

    #[test]
    fn test_full_calibration_sequence_produces_final_result() {
        let mut wizard = CalibrationWizard::new();
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        for pin in 0..CalibrationStep::TOTAL {
            assert!(wizard.final_result().is_none());
            assert!(press_and_release(&mut wizard, baseline, pin));
        }

        assert_eq!(wizard.step, CalibrationStep::Done);
        let result = wizard
            .final_result()
            .expect("calibration should be complete");
        assert_eq!(result.ui.left.pin, 0);
        assert_eq!(result.ui.up.pin, 1);
        assert_eq!(result.ui.right.pin, 2);
        assert_eq!(result.ui.down.pin, 3);
        assert_eq!(result.ui.center.pin, 4);
        assert_eq!(result.encoder.a.pin, 5);
        assert_eq!(result.encoder.b.pin, 6);
    }

    #[test]
    fn test_update_ignored_once_calibration_is_done() {
        let mut wizard = CalibrationWizard::new();
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        for pin in 0..CalibrationStep::TOTAL {
            press_and_release(&mut wizard, baseline, pin);
        }
        assert_eq!(wizard.step, CalibrationStep::Done);
        let left_before = wizard.result.ui.left;

        let advanced = press_and_release(&mut wizard, baseline, 7);
        assert!(!advanced, "wizard must not react to input once Done");
        assert_eq!(wizard.result.ui.left, left_before);
    }
}
