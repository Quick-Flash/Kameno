/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Drone City settings, persisted under the game's own options flash key.
//! Stored as small integers; `tuning` converts to physics units. Stick mode
//! is a global setting, not here.
use super::physics::{AIR_DENSITY, PITCH_SPEED, Rates, Tuning};
use crate::text_ext::PutField as _;
use heapless::String;
use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;

/// Settings-page rows, in order: HUD, camera, then RC rate, super rate,
/// expo for roll, pitch and yaw, then the physics; Back is last.
pub const ITEM_HUD: usize = 0;
pub const ITEM_CAMERA_TILT: usize = 1;
pub const ITEM_FOV: usize = 2;
pub const ITEM_RATES: usize = 3;
pub const ITEM_THRUST: usize = ITEM_RATES + 9;
pub const ITEM_THRUST_CURVE: usize = ITEM_THRUST + 1;
pub const ITEM_IDLE: usize = ITEM_THRUST + 2;
pub const ITEM_MOTOR_TIME: usize = ITEM_THRUST + 3;
pub const ITEM_UNLOAD: usize = ITEM_THRUST + 4;
pub const ITEM_PITCH_SPEED: usize = ITEM_THRUST + 5;
pub const ITEM_INFLOW_CURVE: usize = ITEM_THRUST + 6;
pub const ITEM_DRAG_XY: usize = ITEM_THRUST + 7;
pub const ITEM_DRAG_Z: usize = ITEM_THRUST + 8;
pub const ITEM_PROP_BRAKE: usize = ITEM_THRUST + 9;
pub const ITEM_PROP_FALL: usize = ITEM_THRUST + 10;
pub const ITEM_AIR_DENSITY: usize = ITEM_THRUST + 11;
pub const ITEM_BACK: usize = ITEM_AIR_DENSITY + 1;
pub const ITEM_COUNT: usize = ITEM_BACK + 1;

/// `(min, max, step)` per setting.
const TILT_DEGREES: (u8, u8, u8) = (0, 75, 1);
/// Horizontal field of view across the screen's width.
const FOV_DEGREES: (u8, u8, u8) = (60, 120, 1);
/// Thrust-to-weight in tenths: 1.5 g to 15.0 g.
const THRUST_TENTHS: (u8, u8, u8) = (15, 150, 1);
/// Thrust curve in hundredths: 0.00 to 1.00.
const CURVE: (u8, u8, u8) = (0, 100, 1);
/// Inflow curve in hundredths, offset by 100: -1.00 to 1.00.
const INFLOW_CURVE: (u8, u8, u8) = (0, 200, 1);
/// Motor rpm gain when unloaded, percent.
const UNLOAD_PERCENT: (u8, u8, u8) = (0, 100, 1);
/// Idle thrust in tenths of a percent: 0.0% to 10.0%.
const IDLE_PERMILLE: (u8, u8, u8) = (0, 100, 1);
const MOTOR_MS: (u8, u8, u8) = (5, 200, 1);
const PITCH_SPEED_MS: (u8, u8, u8) = (10, 150, 1);
/// Quadratic drags in thousandths: 0.000 to 0.200.
const DRAG_THOUSANDTHS: (u8, u8, u8) = (0, 200, 1);
/// Air density in hundredths of kg/m^3: 0.30 to 1.50.
const AIR_HUNDREDTHS: (u8, u8, u8) = (30, 150, 1);
/// Betaflight ranges and resolution, in hundredths.
const RC_RATE: (u8, u8, u8) = (1, 255, 1);
const SUPER_RATE: (u8, u8, u8) = (0, 100, 1);
const EXPO: (u8, u8, u8) = (0, 100, 1);

/// One axis's Betaflight rates in hundredths, as the configurator shows them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct AxisRates {
    pub rc_rate: u8,
    pub super_rate: u8,
    pub expo: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct DroneOptions {
    /// Flight overlay: frame rate, altitude, speed.
    pub hud: bool,
    /// FPV camera tilt above the drone's forward axis.
    pub camera_tilt_degrees: u8,
    pub fov_degrees: u8,
    /// Roll, pitch, yaw.
    pub rates: [AxisRates; 3],
    pub thrust_tenths: u8,
    pub thrust_curve_hundredths: u8,
    pub idle_permille: u8,
    pub motor_ms: u8,
    pub unload_percent: u8,
    pub pitch_speed_ms: u8,
    /// Offset by 100: 100 is 0.00.
    pub inflow_curve_hundredths: u8,
    pub drag_xy_thousandths: u8,
    pub drag_z_thousandths: u8,
    pub prop_brake_thousandths: u8,
    pub prop_fall_thousandths: u8,
    pub air_hundredths: u8,
}
impl Default for DroneOptions {
    #[no_panic]
    fn default() -> Self {
        Self {
            hud: false,
            camera_tilt_degrees: 20,
            fov_degrees: 90,
            // Betaflight defaults: 1.00 / 0.70 / 0.00, 666 deg/s.
            rates: [AxisRates {
                rc_rate: 100,
                super_rate: 70,
                expo: 0,
            }; 3],
            // Thrust and drag below were tuned on the device against
            // Liftoff: throttle-up, the stop after a punch-out and the fall
            // all match.
            thrust_tenths: 75,
            thrust_curve_hundredths: 70,
            // About 5 g of a 2.6 kg full thrust: Betaflight's idle barely
            // pushes, but the props still spin and drag.
            idle_permille: 2,
            motor_ms: 30,
            // A loaded 5-inch prop holds its motor to roughly 80% of the
            // no-load rpm.
            unload_percent: 25,
            // The physics model's 5-inch quad, rounded.
            pitch_speed_ms: (PITCH_SPEED + 0.5) as u8,
            // -0.50: thrust holds, then drops near the pitch speed.
            inflow_curve_hundredths: 50,
            drag_xy_thousandths: 20,
            drag_z_thousandths: 22,
            prop_brake_thousandths: 22,
            prop_fall_thousandths: 70,
            air_hundredths: (AIR_DENSITY * 100.0 + 0.5) as u8,
        }
    }
}
impl DroneOptions {
    #[no_panic]
    pub fn tuning(&self) -> Tuning {
        Tuning {
            thrust_to_weight: f32::from(self.thrust_tenths) / 10.0,
            thrust_curve: f32::from(self.thrust_curve_hundredths) / 100.0,
            idle: f32::from(self.idle_permille) / 1000.0,
            motor_time: f32::from(self.motor_ms) / 1000.0,
            unload: f32::from(self.unload_percent) / 100.0,
            pitch_speed: f32::from(self.pitch_speed_ms),
            inflow_curve: (f32::from(self.inflow_curve_hundredths) - 100.0) / 100.0,
            drag_xy: f32::from(self.drag_xy_thousandths) / 1000.0,
            drag_z: f32::from(self.drag_z_thousandths) / 1000.0,
            prop_brake: f32::from(self.prop_brake_thousandths) / 1000.0,
            prop_fall: f32::from(self.prop_fall_thousandths) / 1000.0,
            air_density: f32::from(self.air_hundredths) / 100.0,
            rates: self.rates.map(|axis| Rates {
                rc_rate: f32::from(axis.rc_rate) / 100.0,
                super_rate: f32::from(axis.super_rate) / 100.0,
                expo: f32::from(axis.expo) / 100.0,
            }),
            camera_tilt: f32::from(self.camera_tilt_degrees) * (core::f32::consts::PI / 180.0),
            focal: focal(self.fov_degrees),
        }
    }

    /// One step at `item`, stopping at the limits.
    #[no_panic]
    pub fn adjust(&mut self, item: usize, increase: bool) {
        if item == ITEM_HUD {
            self.hud = !self.hud;
            return;
        }
        if let Some((value, range)) = self.field(item) {
            *value = if increase {
                value.saturating_add(range.2).min(range.1)
            } else {
                value.saturating_sub(range.2).max(range.0)
            };
        }
    }

    /// Display value for a settings row.
    #[no_panic]
    pub fn value_label(&self, item: usize) -> String<12> {
        let mut out = String::new();
        if item == ITEM_HUD {
            out.put(if self.hud { "ON" } else { "OFF" });
            return out;
        }
        let mut copy = *self;
        let Some((&mut value, _)) = copy.field(item) else {
            return out;
        };
        match item {
            ITEM_CAMERA_TILT | ITEM_FOV => {
                out.field(value).put(" DEG");
            }
            ITEM_UNLOAD => {
                out.field(value).put(" %");
            }
            ITEM_INFLOW_CURVE => {
                if value < 100 {
                    out.put("-");
                }
                decimal(&mut out, value.abs_diff(100), 100);
            }
            ITEM_THRUST => {
                decimal(&mut out, value, 10);
                out.put(" G");
            }
            ITEM_IDLE => {
                decimal(&mut out, value, 10);
                out.put(" %");
            }
            ITEM_MOTOR_TIME => {
                out.field(value).put(" MS");
            }
            ITEM_PITCH_SPEED => {
                out.field(value).put(" M/S");
            }
            ITEM_DRAG_XY | ITEM_DRAG_Z | ITEM_PROP_BRAKE | ITEM_PROP_FALL => {
                decimal(&mut out, value, 1000)
            }
            ITEM_AIR_DENSITY => {
                decimal(&mut out, value, 100);
                out.put(" KG/M3");
            }
            _ => decimal(&mut out, value, 100),
        }
        out
    }

    #[no_panic]
    fn field(&mut self, item: usize) -> Option<(&mut u8, (u8, u8, u8))> {
        match item {
            ITEM_CAMERA_TILT => Some((&mut self.camera_tilt_degrees, TILT_DEGREES)),
            ITEM_FOV => Some((&mut self.fov_degrees, FOV_DEGREES)),
            ITEM_THRUST => Some((&mut self.thrust_tenths, THRUST_TENTHS)),
            ITEM_THRUST_CURVE => Some((&mut self.thrust_curve_hundredths, CURVE)),
            ITEM_IDLE => Some((&mut self.idle_permille, IDLE_PERMILLE)),
            ITEM_MOTOR_TIME => Some((&mut self.motor_ms, MOTOR_MS)),
            ITEM_UNLOAD => Some((&mut self.unload_percent, UNLOAD_PERCENT)),
            ITEM_PITCH_SPEED => Some((&mut self.pitch_speed_ms, PITCH_SPEED_MS)),
            ITEM_INFLOW_CURVE => Some((&mut self.inflow_curve_hundredths, INFLOW_CURVE)),
            ITEM_DRAG_XY => Some((&mut self.drag_xy_thousandths, DRAG_THOUSANDTHS)),
            ITEM_DRAG_Z => Some((&mut self.drag_z_thousandths, DRAG_THOUSANDTHS)),
            ITEM_PROP_BRAKE => Some((&mut self.prop_brake_thousandths, DRAG_THOUSANDTHS)),
            ITEM_PROP_FALL => Some((&mut self.prop_fall_thousandths, DRAG_THOUSANDTHS)),
            ITEM_AIR_DENSITY => Some((&mut self.air_hundredths, AIR_HUNDREDTHS)),
            _ => {
                let index = item.checked_sub(ITEM_RATES)?;
                if index >= 9 {
                    return None;
                }
                let axis = self.rates.get_mut(index / 3)?;
                match index % 3 {
                    0 => Some((&mut axis.rc_rate, RC_RATE)),
                    1 => Some((&mut axis.super_rate, SUPER_RATE)),
                    _ => Some((&mut axis.expo, EXPO)),
                }
            }
        }
    }
}

/// Focal length in pixels that spans `degrees` across the 240-pixel width.
#[no_panic]
fn focal(degrees: u8) -> f32 {
    let half = f32::from(degrees) * (core::f32::consts::PI / 360.0);
    let (sin, cos) = supren_math::sincos(half);
    120.0 * cos / sin.max(1e-3)
}

/// `value / scale` with every fractional digit, e.g. 7 / 100 is "0.07".
#[no_panic]
fn decimal(out: &mut String<12>, value: u8, scale: u16) {
    let value = u16::from(value);
    out.field(value / scale.max(1)).put(".");
    let mut digit = scale / 10;
    while digit > 0 {
        out.field(value / digit % 10);
        digit /= 10;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_betaflight_rates() {
        let tuning = DroneOptions::default().tuning();
        assert_eq!(tuning.thrust_to_weight, 7.5);
        assert!((tuning.drag_xy - 0.020).abs() < 1e-6);
        assert!((tuning.inflow_curve + 0.5).abs() < 1e-6);
        assert_eq!(tuning.pitch_speed, 55.0);
        assert!((tuning.prop_brake - 0.022).abs() < 1e-6);
        assert!((tuning.prop_fall - 0.070).abs() < 1e-6);
        assert!((tuning.air_density - 1.23).abs() < 1e-6);
        assert!((tuning.camera_tilt - 20.0_f32.to_radians()).abs() < 1e-6);
        for rates in tuning.rates {
            assert_eq!(rates.rc_rate, 1.0);
            assert!((rates.super_rate - 0.7).abs() < 1e-6);
            assert_eq!(rates.expo, 0.0);
        }
    }

    #[test]
    fn adjust_steps_and_clamps() {
        let mut options = DroneOptions::default();
        options.adjust(ITEM_CAMERA_TILT, true);
        assert_eq!(options.camera_tilt_degrees, 21);
        // Pitch super rate moves by 0.01.
        options.adjust(ITEM_RATES + 4, false);
        assert_eq!(options.rates[1].super_rate, 69);
        for _ in 0..300 {
            options.adjust(ITEM_THRUST, true);
            options.adjust(ITEM_RATES, true);
            options.adjust(ITEM_RATES + 8, false);
            options.adjust(ITEM_DRAG_XY, false);
        }
        assert_eq!(options.thrust_tenths, 150);
        assert_eq!(options.rates[0].rc_rate, 255);
        assert_eq!(options.rates[2].expo, 0);
        assert_eq!(options.drag_xy_thousandths, 0);
        options.adjust(ITEM_BACK, true);
        assert_eq!(options.value_label(ITEM_BACK).as_str(), "");
        assert_eq!(options.value_label(ITEM_HUD).as_str(), "OFF");
        options.adjust(ITEM_HUD, false);
        assert_eq!(options.value_label(ITEM_HUD).as_str(), "ON");
    }

    #[test]
    fn labels_keep_full_resolution() {
        let mut options = DroneOptions::default();
        options.rates[0].rc_rate = 7;
        options.rates[2].rc_rate = 255;
        assert_eq!(options.value_label(ITEM_RATES).as_str(), "0.07");
        assert_eq!(options.value_label(ITEM_RATES + 1).as_str(), "0.70");
        assert_eq!(options.value_label(ITEM_RATES + 6).as_str(), "2.55");
        assert_eq!(options.value_label(ITEM_DRAG_XY).as_str(), "0.020");
        assert_eq!(options.value_label(ITEM_IDLE).as_str(), "0.2 %");
        assert_eq!(options.value_label(ITEM_MOTOR_TIME).as_str(), "30 MS");
        assert_eq!(options.value_label(ITEM_PITCH_SPEED).as_str(), "55 M/S");
        assert_eq!(options.value_label(ITEM_AIR_DENSITY).as_str(), "1.23 KG/M3");
        assert_eq!(options.value_label(ITEM_THRUST_CURVE).as_str(), "0.70");
        assert_eq!(options.value_label(ITEM_INFLOW_CURVE).as_str(), "-0.50");
        options.inflow_curve_hundredths = 55;
        assert_eq!(options.value_label(ITEM_INFLOW_CURVE).as_str(), "-0.45");
        assert!((options.tuning().inflow_curve + 0.45).abs() < 1e-6);
        assert_eq!(options.value_label(ITEM_FOV).as_str(), "90 DEG");
        assert_eq!(options.value_label(ITEM_UNLOAD).as_str(), "25 %");
        // 90 degrees across 240 pixels: 120 pixels from center at 45.
        assert!((options.tuning().focal - 120.0).abs() < 0.1);
        assert_eq!(options.value_label(ITEM_THRUST).as_str(), "7.5 G");
        assert_eq!(options.value_label(ITEM_CAMERA_TILT).as_str(), "20 DEG");
    }
}
