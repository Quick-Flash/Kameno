/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Drone City settings, persisted under the game's own options flash key.
//! Stored as small integers; `tuning` converts to physics units. Stick mode
//! is a global setting, not here.
use super::physics::{AIR_DENSITY, Dynamics, PITCH_SPEED, Rates, Tuning};
use crate::text_ext::PutField as _;
use heapless::String;
use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;

/// Aircraft selection, pilot settings, then Custom-only physics. Back is last.
pub const ITEM_AIRCRAFT: usize = 0;
pub const ITEM_HUD: usize = 1;
pub const ITEM_CAMERA_TILT: usize = 2;
pub const ITEM_FOV: usize = 3;
pub const ITEM_RATES: usize = 4;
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
pub const ITEM_FORWARD_DRAG: usize = ITEM_AIR_DENSITY + 1;
pub const ITEM_LIFT: usize = ITEM_FORWARD_DRAG + 1;
pub const ITEM_LIFT_SPEED: usize = ITEM_LIFT + 1;
pub const ITEM_PROP_SIDE: usize = ITEM_LIFT_SPEED + 1;
pub const ITEM_RATE_LAG: usize = ITEM_PROP_SIDE + 1;
pub const ITEM_YAW_LAG: usize = ITEM_RATE_LAG + 1;
pub const ITEM_BACK: usize = ITEM_YAW_LAG + 1;
pub const ITEM_COUNT: usize = ITEM_BACK + 1;

/// `(min, max, step)` per setting.
const TILT_DEGREES: (u8, u8, u8) = (0, 75, 1);
/// Horizontal field of view across the screen's width.
const FOV_DEGREES: (u8, u8, u8) = (60, 120, 1);
/// Thrust-to-weight in tenths: 1.5 g to 15.0 g.
const THRUST_TENTHS: (u8, u8, u8) = (15, 150, 1);
/// Thrust curve in hundredths: 0.0 to 1.0.
const CURVE: (u8, u8, u8) = (0, 100, 1);
/// Inflow curve in hundredths, offset by 100: -1.0 to 1.0.
const INFLOW_CURVE: (u8, u8, u8) = (0, 200, 1);
/// Motor rpm gain when unloaded, percent.
const UNLOAD_PERCENT: (u8, u8, u8) = (0, 100, 1);
/// Idle thrust in tenths of a percent: 0.0% to 10.0%.
const IDLE_PERMILLE: (u8, u8, u8) = (0, 100, 1);
const MOTOR_MS: (u8, u8, u8) = (5, 200, 1);
const PITCH_SPEED_MS: (u8, u8, u8) = (10, 150, 1);
/// Quadratic drags in thousandths: 0.0 to 0.2.
const DRAG_THOUSANDTHS: (u8, u8, u8) = (0, 200, 1);
/// Air density in hundredths of kg/m^3: 0.3 to 1.5.
const AIR_HUNDREDTHS: (u8, u8, u8) = (30, 150, 1);
/// Betaflight ranges and resolution, in hundredths.
const RC_RATE: (u8, u8, u8) = (1, 255, 1);
const SUPER_RATE: (u8, u8, u8) = (0, 100, 1);
const EXPO: (u8, u8, u8) = (0, 100, 1);

/// Calibrated against pinned StickTime flight trials in calibration.rs.
/// Effective coefficients for our force law; gravity and the RPM model stay
/// Supren's. See docs/drone-sim-aircraft-calibration.md for errors and limits.
#[derive(Clone, Copy)]
struct Airframe {
    power: f32,
    curve: f32,
    idle: f32,
    pitch_speed: f32,
    motor_time: f32,
    inflow_curve: f32,
    unload: f32,
    prop_brake: f32,
    /// Sideways frame drag, axial frame drag, slowed-prop fall drag.
    drag: [f32; 3],
    dynamics: Dynamics,
}
impl Airframe {
    const RACER: Self = Self {
        power: 8.295661,
        curve: 0.9824077,
        idle: 0.009674994,
        pitch_speed: 44.770477,
        motor_time: 0.012389086,
        inflow_curve: -0.06463435,
        unload: 0.082963035,
        prop_brake: 0.018866718,
        drag: [0.016309328, 0.015399336, 0.0034994753],
        dynamics: Dynamics {
            forward_drag_ratio: 0.8924365,
            lift: 0.63275427,
            lift_speed: 7.8799996,
            prop_side_drag: 0.20592557,
            rate_time: 0.009934913,
            yaw_time: 0.021206599,
        },
    };
    const FREESTYLE: Self = Self {
        power: 7.431075,
        curve: 0.81443894,
        idle: 0.0015167282,
        pitch_speed: 39.30608,
        motor_time: 0.012457736,
        inflow_curve: -0.7527259,
        unload: 0.17472592,
        prop_brake: 0.0039788248,
        drag: [0.011586586, 0.015502888, 4.5904235e-06],
        dynamics: Dynamics {
            forward_drag_ratio: 0.8213279,
            lift: 0.5808784,
            lift_speed: 7.609999,
            prop_side_drag: 0.14444129,
            rate_time: 0.008702626,
            yaw_time: 0.021206599,
        },
    };
    const TOOTHPICK: Self = Self {
        power: 5.7566257,
        curve: 0.8813407,
        idle: 0.009772469,
        pitch_speed: 24.777447,
        motor_time: 0.01263148,
        inflow_curve: 0.0906868,
        unload: 0.25218448,
        prop_brake: 0.034204746,
        drag: [0.017892174, 0.017802274, 0.0062833787],
        dynamics: Dynamics {
            forward_drag_ratio: 1.5811166,
            lift: 1.0331974,
            lift_speed: 9.7,
            prop_side_drag: 0.23215492,
            rate_time: 0.009934913,
            yaw_time: 0.021206599,
        },
    };
    const WHOOP_65: Self = Self {
        power: 2.7251053,
        curve: 0.2435574,
        idle: 0.0017679468,
        pitch_speed: 15.000521,
        motor_time: 0.013273945,
        inflow_curve: -0.7894015,
        unload: 0.31594276,
        prop_brake: 0.033385421,
        drag: [0.068522215, 0.06554098, 0.00673207],
        dynamics: Dynamics {
            forward_drag_ratio: 1.0691203,
            lift: 1.0865068,
            lift_speed: 9.1,
            prop_side_drag: 0.56333965,
            rate_time: 0.021206599,
            yaw_time: 0.021206599,
        },
    };
    const WHOOP_75: Self = Self {
        power: 3.7757406,
        curve: 0.16883498,
        idle: 0.0001559687,
        pitch_speed: 23.33724,
        motor_time: 0.012967468,
        inflow_curve: -0.99999964,
        unload: 0.00010097772,
        prop_brake: 0.031570308,
        drag: [0.11013574, 0.00010000635, 0.025561215],
        dynamics: Dynamics {
            forward_drag_ratio: 0.05000202,
            lift: 1.0060207,
            lift_speed: 9.010001,
            prop_side_drag: 0.91297454,
            rate_time: 0.016437326,
            yaw_time: 0.021206599,
        },
    };

    /// Pilot rates/camera and environment density do not belong to the aircraft.
    #[no_panic]
    fn apply(self, mut tuning: Tuning) -> Tuning {
        tuning.thrust_to_weight = self.power;
        tuning.thrust_curve = self.curve;
        tuning.idle = self.idle;
        tuning.motor_time = self.motor_time;
        tuning.pitch_speed = self.pitch_speed;
        tuning.inflow_curve = self.inflow_curve;
        tuning.unload = self.unload;
        let [sideways, axial, fall] = self.drag;
        tuning.drag_xy = sideways;
        tuning.drag_z = axial;
        tuning.prop_brake = self.prop_brake;
        tuning.prop_fall = fall;
        tuning.dynamics = self.dynamics;
        tuning
    }
}

/// One axis's Betaflight rates in hundredths, as the configurator shows them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct AxisRates {
    pub rc_rate: u8,
    pub super_rate: u8,
    pub expo: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, MaxSize)]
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
    /// Offset by 100: 100 is 0.0.
    pub inflow_curve_hundredths: u8,
    pub drag_xy_thousandths: u8,
    pub drag_z_thousandths: u8,
    pub prop_brake_thousandths: u8,
    pub prop_fall_thousandths: u8,
    pub air_hundredths: u8,
    /// Extension marker separates complete legacy saves from truncated new saves.
    extension: u8,
    pub flight: FlightOptions,
}

/// Custom tuning is retained when selecting an aircraft preset.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct FlightOptions {
    /// 0 Custom, 1 Racer 5, 2 Freestyle 5, 3 Toothpick 3, 4 Whoop 65, 5 Whoop 75.
    pub aircraft: u8,
    /// Forward drag as a percent of sideways frame drag.
    pub forward_drag_percent: u8,
    pub lift_percent: u8,
    pub lift_speed_ms: u8,
    /// Sideways prop drag at full static RPM, 1/s in hundredths.
    pub prop_side_hundredths: u8,
    pub rate_lag_ms: u8,
    pub yaw_lag_ms: u8,
}
impl Default for FlightOptions {
    #[no_panic]
    fn default() -> Self {
        Self {
            aircraft: 0,
            forward_drag_percent: 100,
            lift_percent: 0,
            lift_speed_ms: 8,
            prop_side_hundredths: 0,
            rate_lag_ms: 0,
            yaw_lag_ms: 0,
        }
    }
}
impl Default for DroneOptions {
    #[no_panic]
    fn default() -> Self {
        Self {
            hud: false,
            camera_tilt_degrees: 20,
            fov_degrees: 90,
            // Betaflight defaults: 1.0 / 0.7 / 0.0, 666 deg/s.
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
            // -0.5: thrust holds, then drops near the pitch speed.
            inflow_curve_hundredths: 50,
            drag_xy_thousandths: 20,
            drag_z_thousandths: 22,
            prop_brake_thousandths: 22,
            prop_fall_thousandths: 70,
            air_hundredths: (AIR_DENSITY * 100.0 + 0.5) as u8,
            extension: 1,
            flight: FlightOptions::default(),
        }
    }
}
impl DroneOptions {
    #[no_panic]
    pub fn tuning(&self) -> Tuning {
        let custom = Tuning {
            // Representative motor diagonal / 2 plus prop radius, rounded up
            // for guards/frame clearance. These are envelopes, not measured CAD.
            collision_radius: match self.flight.aircraft {
                1 => 0.17, // 210 mm diagonal, 5-inch props
                2 => 0.18, // 225 mm diagonal, 5-inch props
                3 => 0.10, // 120 mm diagonal, 3-inch props
                4 => 0.05, // 65 mm diagonal, 31 mm props/guards
                5 => 0.06, // 75 mm diagonal, 40 mm props/guards
                _ => super::collide::RADIUS,
            },
            dynamics: self.dynamics(),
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
        };
        let preset = match self.flight.aircraft {
            1 => Some(Airframe::RACER),
            2 => Some(Airframe::FREESTYLE),
            3 => Some(Airframe::TOOTHPICK),
            4 => Some(Airframe::WHOOP_65),
            5 => Some(Airframe::WHOOP_75),
            _ => None,
        };
        preset.map_or(custom, |preset| preset.apply(custom))
    }

    #[no_panic]
    fn dynamics(&self) -> Dynamics {
        Dynamics {
            forward_drag_ratio: f32::from(self.flight.forward_drag_percent) / 100.0,
            lift: f32::from(self.flight.lift_percent) / 100.0,
            lift_speed: f32::from(self.flight.lift_speed_ms),
            prop_side_drag: f32::from(self.flight.prop_side_hundredths) / 100.0,
            rate_time: f32::from(self.flight.rate_lag_ms) / 1000.0,
            yaw_time: f32::from(self.flight.yaw_lag_ms) / 1000.0,
        }
    }

    #[no_panic]
    pub fn item_count(&self) -> usize {
        if self.flight.aircraft == 0 {
            ITEM_COUNT
        } else {
            ITEM_THRUST + 1
        }
    }

    /// Preset pages retain pilot settings and hide custom-only coefficients.
    #[no_panic]
    pub fn item(&self, row: usize) -> usize {
        if self.flight.aircraft != 0 && row == ITEM_THRUST {
            ITEM_BACK
        } else {
            row
        }
    }

    /// One step at `item`, stopping at the limits.
    #[no_panic]
    pub fn adjust(&mut self, item: usize, increase: bool) {
        if item == ITEM_AIRCRAFT {
            self.flight.aircraft = if increase {
                self.flight.aircraft.saturating_add(1).min(5)
            } else {
                self.flight.aircraft.saturating_sub(1)
            };
            return;
        }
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
        if item == ITEM_AIRCRAFT {
            out.put(match self.flight.aircraft {
                1 => "RACER 5",
                2 => "FREESTYLE 5",
                3 => "TOOTHPICK 3",
                4 => "WHOOP 65",
                5 => "WHOOP 75",
                _ => "CUSTOM",
            });
            return out;
        }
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
            ITEM_UNLOAD | ITEM_FORWARD_DRAG | ITEM_LIFT => {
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
            ITEM_MOTOR_TIME | ITEM_RATE_LAG | ITEM_YAW_LAG => {
                out.field(value).put(" MS");
            }
            ITEM_PITCH_SPEED | ITEM_LIFT_SPEED => {
                out.field(value).put(" M/S");
            }
            ITEM_DRAG_XY | ITEM_DRAG_Z | ITEM_PROP_BRAKE | ITEM_PROP_FALL => {
                decimal(&mut out, value, 1000)
            }
            ITEM_PROP_SIDE => {
                decimal(&mut out, value, 100);
                out.put(" /S");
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
            ITEM_FORWARD_DRAG => Some((&mut self.flight.forward_drag_percent, (0, 200, 1))),
            ITEM_LIFT => Some((&mut self.flight.lift_percent, (0, 150, 1))),
            ITEM_LIFT_SPEED => Some((&mut self.flight.lift_speed_ms, (1, 30, 1))),
            ITEM_PROP_SIDE => Some((&mut self.flight.prop_side_hundredths, (0, 255, 1))),
            ITEM_RATE_LAG => Some((&mut self.flight.rate_lag_ms, (0, 100, 1))),
            ITEM_YAW_LAG => Some((&mut self.flight.yaw_lag_ms, (0, 100, 1))),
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

impl<'de> Deserialize<'de> for DroneOptions {
    #[no_panic]
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = DroneOptions;
            #[no_panic]
            fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("legacy drone options or version 1 aircraft options")
            }
            #[no_panic]
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                macro_rules! read {
                    () => {
                        seq.next_element()?
                            .ok_or_else(|| serde::de::Error::custom("incomplete drone options"))?
                    };
                }
                let mut options = DroneOptions {
                    hud: read!(),
                    camera_tilt_degrees: read!(),
                    fov_degrees: read!(),
                    rates: read!(),
                    thrust_tenths: read!(),
                    thrust_curve_hundredths: read!(),
                    idle_permille: read!(),
                    motor_ms: read!(),
                    unload_percent: read!(),
                    pitch_speed_ms: read!(),
                    inflow_curve_hundredths: read!(),
                    drag_xy_thousandths: read!(),
                    drag_z_thousandths: read!(),
                    prop_brake_thousandths: read!(),
                    prop_fall_thousandths: read!(),
                    air_hundredths: read!(),
                    extension: 1,
                    flight: FlightOptions::default(),
                };
                // A byte marker cannot be partially read. EOF here is the complete legacy layout.
                match seq.next_element::<u8>() {
                    Ok(Some(1)) => {
                        options.flight = read!();
                        if options.flight.aircraft > 5 {
                            return Err(serde::de::Error::custom("unknown aircraft"));
                        }
                    }
                    Ok(None) | Err(_) => {}
                    _ => return Err(serde::de::Error::custom("unknown drone options version")),
                }
                Ok(options)
            }
        }
        deserializer.deserialize_tuple(18, Visitor)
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
    fn preset_clearance_matches_aircraft_and_keeps_custom_save_unchanged() {
        let mut options = DroneOptions::default();
        for (aircraft, expected) in [0.30, 0.17, 0.18, 0.10, 0.05, 0.06].into_iter().enumerate() {
            options.flight.aircraft = aircraft as u8;
            assert_eq!(options.tuning().collision_radius, expected);
            let mut bytes = [0u8; DroneOptions::POSTCARD_MAX_SIZE];
            let encoded = postcard::to_slice(&options, &mut bytes).unwrap();
            let decoded: DroneOptions = postcard::from_bytes(encoded).unwrap();
            assert_eq!(decoded.tuning().collision_radius, expected);
        }
    }

    #[test]
    fn aircraft_presets_leave_custom_and_pilot_preferences_intact() {
        let mut options = DroneOptions::default();
        options.thrust_tenths = 43;
        options.flight.lift_percent = 29;
        options.camera_tilt_degrees = 33;
        options.rates[2].expo = 12;
        let custom = options.tuning();
        for aircraft in 1..=5 {
            options.flight.aircraft = aircraft;
            let preset = options.tuning();
            assert_ne!(preset.thrust_to_weight, custom.thrust_to_weight);
            assert_eq!(preset.rates, custom.rates);
            assert_eq!(preset.camera_tilt, custom.camera_tilt);
            assert_eq!(preset.air_density, custom.air_density);
            assert!(preset.dynamics.lift > 0.0);
            assert!(preset.dynamics.rate_time > 0.0);
            assert_eq!(options.item_count(), ITEM_THRUST + 1);
            assert_eq!(options.item(ITEM_THRUST), ITEM_BACK);
        }
        options.flight.aircraft = 0;
        assert_eq!(options.tuning(), custom);
        assert_eq!(options.item_count(), ITEM_COUNT);
        assert_eq!(options.item(ITEM_THRUST), ITEM_THRUST);
    }

    #[test]
    fn presets_override_all_custom_airframe_coefficients() {
        let mut options = DroneOptions::default();
        options.flight.aircraft = 2;
        let preset = options.tuning();
        options.thrust_tenths = 150;
        options.motor_ms = 200;
        options.drag_xy_thousandths = 200;
        options.flight.lift_percent = 150;
        options.flight.yaw_lag_ms = 100;
        assert_eq!(options.tuning(), preset);
    }

    #[test]
    fn old_saves_keep_custom_tuning_and_partial_extensions_are_rejected() {
        let mut options = DroneOptions::default();
        options.thrust_tenths = 43;
        options.rates[1].expo = 19;
        // Exact original postcard field order, before the extension marker.
        let legacy = postcard::to_allocvec(&(
            options.hud,
            options.camera_tilt_degrees,
            options.fov_degrees,
            options.rates,
            options.thrust_tenths,
            options.thrust_curve_hundredths,
            options.idle_permille,
            options.motor_ms,
            options.unload_percent,
            options.pitch_speed_ms,
            options.inflow_curve_hundredths,
            options.drag_xy_thousandths,
            options.drag_z_thousandths,
            options.prop_brake_thousandths,
            options.prop_fall_thousandths,
            options.air_hundredths,
        ))
        .unwrap();
        assert_eq!(
            postcard::from_bytes::<DroneOptions>(&legacy).unwrap(),
            options
        );
        for length in 0..legacy.len() {
            assert!(postcard::from_bytes::<DroneOptions>(&legacy[..length]).is_err());
        }
        options.flight.aircraft = 4;
        options.flight.lift_percent = 37;
        options.flight.yaw_lag_ms = 24;
        let bytes = postcard::to_allocvec(&options).unwrap();
        assert!(bytes.len() <= DroneOptions::POSTCARD_MAX_SIZE);
        assert_eq!(
            postcard::from_bytes::<DroneOptions>(&bytes).unwrap(),
            options
        );
        for length in legacy.len() + 1..bytes.len() {
            assert!(
                postcard::from_bytes::<DroneOptions>(&bytes[..length]).is_err(),
                "length {length}"
            );
        }
        let mut unknown = bytes.clone();
        unknown[legacy.len()] = 2;
        assert!(postcard::from_bytes::<DroneOptions>(&unknown).is_err());
        unknown = bytes;
        unknown[legacy.len() + 1] = 6;
        assert!(postcard::from_bytes::<DroneOptions>(&unknown).is_err());
    }

    #[test]
    fn cancel_aircraft_selection_restores_custom_and_list_layout() {
        use crate::host::Persisted;
        use crate::input::{ButtonAction, GameControls};
        let mut saved = Persisted::<DroneOptions>::new();
        let mut selected = ITEM_AIRCRAFT;
        let mut editing = false;
        for controls in [
            GameControls {
                b: ButtonAction::Pressed,
                ..GameControls::default()
            },
            GameControls {
                up: ButtonAction::Pressed,
                ..GameControls::default()
            },
            GameControls {
                back: ButtonAction::Pressed,
                ..GameControls::default()
            },
        ] {
            let count = saved.val.item_count();
            assert!(!crate::ui::controls::edit_options(
                &controls,
                &mut selected,
                &mut editing,
                count,
                &mut saved,
                |options, row, increase| options.adjust(options.item(row), increase),
            ));
        }
        assert_eq!(saved.val.flight.aircraft, 0);
        assert_eq!(saved.val.item_count(), ITEM_COUNT);
        assert!(!editing);
        assert!(saved.take_pending().is_none());
    }

    #[test]
    fn defaults_are_betaflight_rates() {
        let tuning = DroneOptions::default().tuning();
        assert_eq!(tuning.thrust_to_weight, 7.5);
        assert!((tuning.drag_xy - 0.02).abs() < 1e-6);
        assert!((tuning.inflow_curve + 0.5).abs() < 1e-6);
        assert_eq!(tuning.pitch_speed, 55.0);
        assert!((tuning.prop_brake - 0.022).abs() < 1e-6);
        assert!((tuning.prop_fall - 0.07).abs() < 1e-6);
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
