/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::{Active, EncoderConfig, InputConfig, StickCalibration, UIButtonsConfig};

/// Wall-clock settling duration before detection begins.
/// During this time the wizard observes the resting pin state so it can
/// handle Active::High inputs (normally-LOW pins) correctly. Time-based (not
/// frame-based) so it completes on schedule regardless of how often — or
/// whether — the wizard is fed samples while idle.
const SETTLE_MS: u64 = 2000;
const STICK_STABLE_MS: u64 = 1000;
const STICK_STABLE_COUNTS: u16 = 24;
const STICK_ENDPOINT_COUNTS: u16 = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CalibrationStep {
    ButtonLeft,
    ButtonUp,
    ButtonRight,
    ButtonDown,
    ButtonCenter,
    ButtonA,
    ButtonB,
    ButtonX,
    ButtonY,
    ButtonStart,
    ButtonBack,
    EncoderA,
    EncoderB,
    StickCenter,
    Stick0Min,
    Stick0Max,
    Stick1Min,
    Stick1Max,
    Stick2Min,
    Stick2Max,
    Stick3Min,
    Stick3Max,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CalibrationMode {
    Full,
    Buttons,
    Sticks,
}

impl CalibrationStep {
    pub const TOTAL: u8 = 22;

    pub fn index(self) -> u8 {
        match self {
            Self::ButtonLeft => 0,
            Self::ButtonUp => 1,
            Self::ButtonRight => 2,
            Self::ButtonDown => 3,
            Self::ButtonCenter => 4,
            Self::ButtonA => 5,
            Self::ButtonB => 6,
            Self::ButtonX => 7,
            Self::ButtonY => 8,
            Self::ButtonStart => 9,
            Self::ButtonBack => 10,
            Self::EncoderA => 11,
            Self::EncoderB => 12,
            Self::StickCenter => 13,
            Self::Stick0Min => 14,
            Self::Stick0Max => 15,
            Self::Stick1Min => 16,
            Self::Stick1Max => 17,
            Self::Stick2Min => 18,
            Self::Stick2Max => 19,
            Self::Stick3Min => 20,
            Self::Stick3Max => 21,
            Self::Done => 22,
        }
    }

    fn next(self, mode: CalibrationMode) -> Self {
        if matches!(mode, CalibrationMode::Buttons) && self == Self::EncoderB {
            return Self::Done;
        }
        if matches!(mode, CalibrationMode::Sticks) && self == Self::Stick3Max {
            return Self::Done;
        }
        match self {
            Self::ButtonLeft => Self::ButtonUp,
            Self::ButtonUp => Self::ButtonRight,
            Self::ButtonRight => Self::ButtonDown,
            Self::ButtonDown => Self::ButtonCenter,
            Self::ButtonCenter => Self::ButtonA,
            Self::ButtonA => Self::ButtonB,
            Self::ButtonB => Self::ButtonX,
            Self::ButtonX => Self::ButtonY,
            Self::ButtonY => Self::ButtonStart,
            Self::ButtonStart => Self::ButtonBack,
            Self::ButtonBack => Self::EncoderA,
            Self::EncoderA => Self::EncoderB,
            Self::EncoderB => Self::StickCenter,
            Self::StickCenter => Self::Stick0Min,
            Self::Stick0Min => Self::Stick0Max,
            Self::Stick0Max => Self::Stick1Min,
            Self::Stick1Min => Self::Stick1Max,
            Self::Stick1Max => Self::Stick2Min,
            Self::Stick2Min => Self::Stick2Max,
            Self::Stick2Max => Self::Stick3Min,
            Self::Stick3Min => Self::Stick3Max,
            Self::Stick3Max => Self::Done,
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
            Self::ButtonA => ("PRESS", "A"),
            Self::ButtonB => ("PRESS", "B"),
            Self::ButtonX => ("PRESS", "X"),
            Self::ButtonY => ("PRESS", "Y"),
            Self::ButtonStart => ("PRESS", "START"),
            Self::ButtonBack => ("PRESS", "BACK"),
            // Direction given so the user knows which way to turn for consistency.
            Self::EncoderA => ("TURN CW", "ENCODER"),
            Self::EncoderB => ("TURN CW", "ENCODER"),
            Self::StickCenter => ("CENTER STICKS", "PRESS CENTER BUTTON"),
            Self::Stick0Min => ("HOLD LEFT", "STICK 1 X"),
            Self::Stick0Max => ("HOLD RIGHT", "STICK 1 X"),
            Self::Stick1Min => ("HOLD DOWN", "STICK 1 Y"),
            Self::Stick1Max => ("HOLD UP", "STICK 1 Y"),
            Self::Stick2Min => ("HOLD LEFT", "STICK 2 X"),
            Self::Stick2Max => ("HOLD RIGHT", "STICK 2 X"),
            Self::Stick3Min => ("HOLD DOWN", "STICK 2 Y"),
            Self::Stick3Max => ("HOLD UP", "STICK 2 Y"),
            Self::Done => ("DONE", ""),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CalibrationResult {
    pub mode: CalibrationMode,
    pub ui: UIButtonsConfig,
    pub encoder: EncoderConfig,
    pub sticks: StickCalibration,
}

impl CalibrationResult {
    pub fn updates_buttons(self) -> bool {
        matches!(self.mode, CalibrationMode::Buttons | CalibrationMode::Full)
    }

    pub fn updates_sticks(self) -> bool {
        matches!(self.mode, CalibrationMode::Sticks | CalibrationMode::Full)
    }
}

/// Detects MCP23017 pin assignments for UI buttons and encoder via user interaction.
///
/// Settling period: the wizard first observes idle GPIO for `SETTLE_MS` to
/// learn the true resting state. This correctly handles Active::High inputs (normally-LOW
/// pins) without assuming pull-up 0xFFFF.
///
/// All detection is edge-based — a pin activates when it changes from `prev_io` AND ends
/// up different from `baseline`. Fires on press, not on hold or release.
///
/// RAW_IO must be a Channel (not Signal) so each transition arrives in temporal order.
/// This ensures the first encoder pin to fire CW is correctly identified as A.
pub struct CalibrationWizard {
    pub mode: CalibrationMode,
    pub step: CalibrationStep,
    /// True while the wizard is observing idle state (not yet accepting input).
    pub settling: bool,
    /// Wall-clock instant (ms) at which the settling phase ends.
    settle_deadline_ms: u64,
    /// At least one RAW_IO sample has set `baseline`. Settling never ends
    /// without this: a zero baseline would invert every pull-up pin's
    /// polarity and misassign the first step to a resting-high pin.
    baseline_valid: bool,
    /// Learned GPIO state with no buttons pressed (set continuously during settling).
    baseline: u32,
    /// Previous raw IO sample, for edge detection.
    prev_io: u32,
    /// Bitmask of pins already assigned; prevents the same pin mapping to two inputs.
    used_mask: u32,
    stick_values: [u16; 4],
    stick_center_values: [u16; 4],
    stick_candidate: [u16; 4],
    stick_stable_since_ms: Option<u64>,
    stick_center_ready: bool,
    stick_sum: [u32; 4],
    stick_sample_count: u16,
    stick_sources: [Option<usize>; 4],
    stick_source_candidate: Option<usize>,
    stick_endpoint_side: [i8; 4],
    pub result: CalibrationResult,
}

impl CalibrationWizard {
    pub fn new(now_ms: u64) -> Self {
        Self::new_with_mode(now_ms, CalibrationMode::Full)
    }

    pub fn new_buttons(now_ms: u64) -> Self {
        Self::new_with_mode(now_ms, CalibrationMode::Buttons)
    }

    pub fn new_sticks(now_ms: u64, center: InputConfig) -> Self {
        let mut wizard = Self::new_with_mode(now_ms, CalibrationMode::Sticks);
        wizard.result.ui.center = center;
        wizard
    }

    fn new_with_mode(now_ms: u64, mode: CalibrationMode) -> Self {
        Self {
            mode,
            step: if matches!(mode, CalibrationMode::Sticks) {
                CalibrationStep::StickCenter
            } else {
                CalibrationStep::ButtonLeft
            },
            settling: true,
            settle_deadline_ms: now_ms + SETTLE_MS,
            baseline_valid: false,
            baseline: 0,
            prev_io: 0,
            used_mask: 0,
            stick_values: [2048; 4],
            stick_center_values: [2048; 4],
            stick_candidate: [2048; 4],
            stick_stable_since_ms: None,
            stick_center_ready: false,
            stick_sum: [0; 4],
            stick_sample_count: 0,
            stick_sources: [None; 4],
            stick_source_candidate: None,
            stick_endpoint_side: [0; 4],
            result: CalibrationResult {
                mode,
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
                    a: InputConfig {
                        pin: 5,
                        active: Active::Low,
                    },
                    b: InputConfig {
                        pin: 6,
                        active: Active::Low,
                    },
                    x: InputConfig {
                        pin: 7,
                        active: Active::Low,
                    },
                    y: InputConfig {
                        pin: 8,
                        active: Active::Low,
                    },
                    start: InputConfig {
                        pin: 9,
                        active: Active::Low,
                    },
                    back: InputConfig {
                        pin: 10,
                        active: Active::Low,
                    },
                },
                encoder: EncoderConfig {
                    a: InputConfig {
                        pin: 11,
                        active: Active::Low,
                    },
                    b: InputConfig {
                        pin: 12,
                        active: Active::Low,
                    },
                },
                sticks: StickCalibration::default(),
            },
        }
    }

    pub fn progress(&self) -> (u8, u8) {
        match self.mode {
            CalibrationMode::Buttons => (self.step.index() + 1, 13),
            CalibrationMode::Sticks => (self.step.index() - 13 + 1, 9),
            CalibrationMode::Full => (self.step.index() + 1, CalibrationStep::TOTAL),
        }
    }

    /// Advances the settling timer without a sample. Called once per frame so
    /// the settling phase completes on its wall-clock schedule while the
    /// device is idle. Never ends settling before a baseline sample has been
    /// observed — detection against the zeroed default would misfire.
    pub fn tick(&mut self, now_ms: u64) {
        if self.settling && self.baseline_valid && now_ms >= self.settle_deadline_ms {
            self.settling = false;
        }
    }

    /// Feed a packed sample from RAW_IO. Returns true if the step advanced.
    ///
    /// `sample` encoding: high 32 bits = INTCAP, low 32 bits = current GPIO state.
    pub fn update(&mut self, sample: u64, now_ms: u64) -> bool {
        let gpio = (sample & 0xFFFF_FFFF) as u32;
        let intcap = (sample >> 32) as u32;

        // Settling phase: learn resting state from current GPIO, don't accept input.
        if self.settling {
            self.baseline = gpio;
            self.prev_io = gpio;
            self.baseline_valid = true;
            if now_ms >= self.settle_deadline_ms {
                self.settling = false;
            }
            return false;
        }

        if self.step == CalibrationStep::Done {
            return false;
        }

        // Stick steps are driven by ADC samples, not MCP GPIO edges.
        if self.step.is_stick() {
            let edges = gpio ^ self.prev_io;
            let newly_activated = edges & (gpio ^ self.baseline);
            self.prev_io = gpio;

            if self.step == CalibrationStep::StickCenter
                && self.stick_center_ready
                && newly_activated & (1u32 << self.result.ui.center.pin) != 0
            {
                let count = u32::from(self.stick_sample_count.max(1));
                self.stick_values = self.stick_sum.map(|sum| (sum / count) as u16);
                self.record_stick_position();
                self.step = self.step.next(self.mode);
                self.stick_stable_since_ms = None;
                self.stick_center_ready = false;
                return true;
            }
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
            CalibrationStep::ButtonA => self.result.ui.a = config,
            CalibrationStep::ButtonB => self.result.ui.b = config,
            CalibrationStep::ButtonX => self.result.ui.x = config,
            CalibrationStep::ButtonY => self.result.ui.y = config,
            CalibrationStep::ButtonStart => self.result.ui.start = config,
            CalibrationStep::ButtonBack => self.result.ui.back = config,
            CalibrationStep::EncoderA => self.result.encoder.a = config,
            CalibrationStep::EncoderB => self.result.encoder.b = config,
            CalibrationStep::StickCenter
            | CalibrationStep::Stick0Min
            | CalibrationStep::Stick0Max
            | CalibrationStep::Stick1Min
            | CalibrationStep::Stick1Max
            | CalibrationStep::Stick2Min
            | CalibrationStep::Stick2Max
            | CalibrationStep::Stick3Min
            | CalibrationStep::Stick3Max => {}
            CalibrationStep::Done => {}
        }
        self.used_mask |= 1u32 << pin;
        self.step = self.step.next(self.mode);
        true
    }

    pub fn update_sticks(&mut self, values: [u16; 4], now_ms: u64) -> bool {
        self.stick_values = values;
        if self.settling || !self.step.is_stick() {
            return false;
        }

        let stable = if self.step == CalibrationStep::StickCenter {
            values
                .iter()
                .zip(self.stick_candidate)
                .all(|(value, candidate)| value.abs_diff(candidate) <= STICK_STABLE_COUNTS)
        } else {
            let axis = self.step.stick_axis();
            let center = self.result.sticks.axes[axis].center;
            let source = self.stick_sources[axis].unwrap_or_else(|| {
                (0..4)
                    .filter(|source| !self.stick_sources.contains(&Some(*source)))
                    .max_by_key(|source| values[*source].abs_diff(center))
                    .unwrap_or(0)
            });
            let side = if values[source] < center { -1 } else { 1 };
            // Physical left/right/up/down can be wired with either ADC
            // polarity. Calibration records requested physical position, so
            // only require meaningful movement away from center here.
            let opposite_previous =
                self.stick_endpoint_side[axis] == 0 || self.stick_endpoint_side[axis] != side;
            let source_stable = self.stick_source_candidate == Some(source);
            let at_endpoint = values[source].abs_diff(center) >= STICK_ENDPOINT_COUNTS;
            source_stable
                && opposite_previous
                && at_endpoint
                && values[source].abs_diff(self.stick_candidate[source]) <= STICK_STABLE_COUNTS
        };

        if !stable {
            self.stick_candidate = values;
            self.stick_stable_since_ms = None;
            self.stick_sum = values.map(u32::from);
            self.stick_sample_count = 1;
            if self.step != CalibrationStep::StickCenter {
                let axis = self.step.stick_axis();
                self.stick_source_candidate = Some(self.stick_sources[axis].unwrap_or_else(|| {
                    (0..4)
                        .filter(|source| !self.stick_sources.contains(&Some(*source)))
                        .max_by_key(|source| {
                            values[*source].abs_diff(self.result.sticks.axes[axis].center)
                        })
                        .unwrap_or(0)
                }));
            }
            if self.step == CalibrationStep::StickCenter {
                self.stick_center_ready = false;
            }
            return false;
        }

        for (sum, value) in self.stick_sum.iter_mut().zip(values) {
            *sum += u32::from(value);
        }
        self.stick_sample_count = self.stick_sample_count.saturating_add(1);

        let stable_since = *self.stick_stable_since_ms.get_or_insert(now_ms);
        if now_ms.saturating_sub(stable_since) < STICK_STABLE_MS {
            return false;
        }

        if self.step == CalibrationStep::StickCenter {
            self.stick_center_ready = true;
            return false;
        }

        let count = u32::from(self.stick_sample_count.max(1));
        self.stick_values = self.stick_sum.map(|sum| (sum / count) as u16);
        self.record_stick_position();
        self.step = self.step.next(self.mode);
        self.stick_stable_since_ms = None;
        self.stick_sample_count = 0;
        self.stick_source_candidate = None;
        true
    }

    fn record_stick_position(&mut self) {
        match self.step {
            CalibrationStep::StickCenter => {
                for i in 0..4 {
                    self.stick_center_values[i] = self.stick_values[i];
                }
            }
            step if step.is_stick() => {
                let axis = step.stick_axis();
                let source = self.stick_sources[axis]
                    .or(self.stick_source_candidate)
                    .unwrap_or(0);
                self.result.sticks.axes[axis].source = source as u8;
                self.result.sticks.axes[axis].center = self.stick_center_values[source];
                self.stick_sources[axis] = Some(source);
                self.stick_endpoint_side[axis] =
                    if self.stick_values[source] < self.result.sticks.axes[axis].center {
                        -1
                    } else {
                        1
                    };
                if step.stick_min() {
                    self.result.sticks.axes[axis].min = self.stick_values[source];
                } else {
                    self.result.sticks.axes[axis].max = self.stick_values[source];
                }
            }
            _ => {}
        }
    }

    /// Returns the final result only when all steps are complete.
    pub fn final_result(&self) -> Option<CalibrationResult> {
        (self.step == CalibrationStep::Done).then_some(self.result)
    }
}

impl CalibrationStep {
    fn is_stick(self) -> bool {
        matches!(
            self,
            Self::StickCenter
                | Self::Stick0Min
                | Self::Stick0Max
                | Self::Stick1Min
                | Self::Stick1Max
                | Self::Stick2Min
                | Self::Stick2Max
                | Self::Stick3Min
                | Self::Stick3Max
        )
    }

    fn stick_axis(self) -> usize {
        match self {
            Self::Stick0Min | Self::Stick0Max => 0,
            Self::Stick1Min | Self::Stick1Max => 1,
            Self::Stick2Min | Self::Stick2Max => 2,
            Self::Stick3Min | Self::Stick3Max => 3,
            _ => 0,
        }
    }

    fn stick_min(self) -> bool {
        matches!(
            self,
            Self::Stick0Min | Self::Stick1Min | Self::Stick2Min | Self::Stick3Min
        )
    }
}

impl Default for CalibrationWizard {
    fn default() -> Self {
        Self::new(0)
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
    fn idle_sample(baseline: u16) -> u64 {
        (baseline as u64) | ((baseline as u64) << 32)
    }

    fn gpio_sample(gpio: u16) -> u64 {
        (gpio as u64) | ((gpio as u64) << 32)
    }

    /// Feeds one idle sample so the wizard learns `baseline`, then ticks past
    /// the settling deadline so it starts accepting input.
    fn settle(wizard: &mut CalibrationWizard, baseline: u16) {
        wizard.update(idle_sample(baseline), 0);
        wizard.tick(SETTLE_MS);
        assert!(!wizard.settling, "wizard should have exited settling");
    }

    /// Toggles `pin` away from `baseline` (a "press"), feeds it to the wizard,
    /// then returns the GPIO to `baseline` (a "release"). Returns whether the
    /// press edge advanced the current step.
    fn press_and_release(wizard: &mut CalibrationWizard, baseline: u16, pin: u8) -> bool {
        let pressed = baseline ^ (1u16 << pin);
        let advanced = wizard.update(gpio_sample(pressed), SETTLE_MS);
        wizard.update(gpio_sample(baseline), SETTLE_MS);
        advanced
    }

    #[test]
    fn test_settling_phase_learns_baseline_and_ignores_input() {
        let mut wizard = CalibrationWizard::new(0);
        assert!(wizard.settling);

        // Before the deadline, samples set the baseline but never advance.
        let advanced = wizard.update(idle_sample(0xFFFF), SETTLE_MS - 1);
        assert!(!advanced, "settling phase must not advance the step");
        assert!(wizard.settling, "still settling before the deadline");

        // A sample at/after the deadline flips settling off.
        let advanced = wizard.update(idle_sample(0xFFFF), SETTLE_MS);
        assert!(!advanced);
        assert!(!wizard.settling);
        assert_eq!(wizard.step, CalibrationStep::ButtonLeft);
    }

    #[test]
    fn test_settling_needs_time_and_a_baseline_sample() {
        // Ticks alone must never end settling: without a baseline sample the
        // wizard would detect against a zeroed baseline and misassign the
        // first step to whatever resting-high pin has the lowest number.
        let mut wizard = CalibrationWizard::new(0);
        wizard.tick(SETTLE_MS + 1000);
        assert!(wizard.settling, "no baseline sample yet — keep settling");

        // One idle sample validates the baseline; the next tick past the
        // deadline ends settling even with no further samples.
        wizard.update(idle_sample(0xFFFF), SETTLE_MS + 1001);
        wizard.tick(SETTLE_MS + 1002);
        assert!(!wizard.settling, "sample + elapsed deadline ends settling");
    }

    #[test]
    fn test_detects_active_low_when_baseline_is_high() {
        let mut wizard = CalibrationWizard::new(0);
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
        let mut wizard = CalibrationWizard::new(0);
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
        let mut wizard = CalibrationWizard::new(0);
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
        let mut wizard = CalibrationWizard::new(0);
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        for pin in 0..11 {
            assert!(press_and_release(&mut wizard, baseline, pin));
        }
        assert_eq!(wizard.step, CalibrationStep::EncoderA);

        // By the time of sampling, GPIO shows both pin 11 and 12 changed, but
        // INTCAP latched the instant only pin 11 had moved — that's the pin
        // that turned first and must be assigned to EncoderA ("A").
        let gpio = baseline ^ (1 << 11) ^ (1 << 12);
        let intcap = baseline ^ (1 << 11);
        let advanced = wizard.update((gpio as u64) | ((intcap as u64) << 32), SETTLE_MS);

        assert!(advanced);
        assert_eq!(wizard.result.encoder.a.pin, 11);
        assert_eq!(wizard.step, CalibrationStep::EncoderB);
    }

    #[test]
    fn test_encoder_a_falls_back_to_gpio_when_intcap_uninformative() {
        let mut wizard = CalibrationWizard::new(0);
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        for pin in 0..11 {
            assert!(press_and_release(&mut wizard, baseline, pin));
        }
        assert_eq!(wizard.step, CalibrationStep::EncoderA);

        // INTCAP captured nothing useful (it equals the baseline, e.g. the
        // interrupt fired before either pin moved) — fall back to whichever
        // pin the live GPIO shows as changed.
        let gpio = baseline ^ (1 << 12);
        let intcap = baseline;
        let advanced = wizard.update((gpio as u64) | ((intcap as u64) << 32), SETTLE_MS);

        assert!(advanced);
        assert_eq!(wizard.result.encoder.a.pin, 12);
    }

    #[test]
    fn test_final_result_is_none_until_done() {
        let wizard = CalibrationWizard::new(0);
        assert!(wizard.final_result().is_none());
    }

    #[test]
    fn test_full_calibration_sequence_produces_final_result() {
        let mut wizard = CalibrationWizard::new(0);
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        for pin in 0..13 {
            assert!(wizard.final_result().is_none());
            assert!(press_and_release(&mut wizard, baseline, pin));
        }
        for (stage, values) in [
            [2048, 2048, 2048, 2048],
            [100, 2048, 2048, 2048],
            [4095, 2048, 2048, 2048],
            [4095, 100, 2048, 2048],
            [4095, 4095, 2048, 2048],
            [4095, 4095, 100, 2048],
            [4095, 4095, 4095, 2048],
            [4095, 4095, 4095, 100],
            [4095, 4095, 4095, 4095],
        ]
        .into_iter()
        .enumerate()
        {
            let start = 1000 + stage as u64 * 1000;
            wizard.update_sticks(values, start);
            wizard.update_sticks(values, start + 100);
            wizard.update_sticks(values, start + 200);
            wizard.update_sticks(values, start + 250);
            if stage == 0 {
                assert!(!wizard.update_sticks(values, start + 1500));
                assert!(wizard.update(gpio_sample(baseline ^ (1 << 4)), start + 1500));
                wizard.update(gpio_sample(baseline), start + 1500);
            } else {
                assert!(wizard.update_sticks(values, start + 1500));
            }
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
        assert_eq!(result.ui.a.pin, 5);
        assert_eq!(result.ui.b.pin, 6);
        assert_eq!(result.ui.x.pin, 7);
        assert_eq!(result.ui.y.pin, 8);
        assert_eq!(result.ui.start.pin, 9);
        assert_eq!(result.ui.back.pin, 10);
        assert_eq!(result.encoder.a.pin, 11);
        assert_eq!(result.encoder.b.pin, 12);
        assert_eq!(result.sticks.axes[0].center, 2048);
        assert_eq!(result.sticks.axes[0].min, 100);
        assert_eq!(result.sticks.axes[0].max, 4095);
    }

    #[test]
    fn test_update_ignored_once_calibration_is_done() {
        let mut wizard = CalibrationWizard::new(0);
        let baseline: u16 = 0xFFFF;
        settle(&mut wizard, baseline);

        for pin in 0..13 {
            press_and_release(&mut wizard, baseline, pin);
        }
        for (stage, values) in [
            [2048, 2048, 2048, 2048],
            [100, 2048, 2048, 2048],
            [4095, 2048, 2048, 2048],
            [4095, 100, 2048, 2048],
            [4095, 4095, 2048, 2048],
            [4095, 4095, 100, 2048],
            [4095, 4095, 4095, 2048],
            [4095, 4095, 4095, 100],
            [4095, 4095, 4095, 4095],
        ]
        .into_iter()
        .enumerate()
        {
            let start = 1000 + stage as u64 * 1000;
            wizard.update_sticks(values, start);
            wizard.update_sticks(values, start + 100);
            wizard.update_sticks(values, start + 200);
            wizard.update_sticks(values, start + 250);
            if stage == 0 {
                assert!(!wizard.update_sticks(values, start + 1500));
                assert!(wizard.update(gpio_sample(baseline ^ (1 << 4)), start + 1500));
                wizard.update(gpio_sample(baseline), start + 1500);
            } else {
                assert!(wizard.update_sticks(values, start + 1500));
            }
        }
        assert_eq!(wizard.step, CalibrationStep::Done);
        let left_before = wizard.result.ui.left;

        let advanced = press_and_release(&mut wizard, baseline, 13);
        assert!(!advanced, "wizard must not react to input once Done");
        assert_eq!(wizard.result.ui.left, left_before);
    }
}
