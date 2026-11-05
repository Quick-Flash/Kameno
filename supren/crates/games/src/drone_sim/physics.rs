/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Rate-mode (acro) quadcopter flight model. Fixed steps driven by frame
//! count; the game loop catches up against wall time with a bounded backlog.
//! World Y is up; body axes are kept as world-space unit vectors.
use super::world::{Portal, Track, World};
use crate::input::Sticks;
use supren_no_panic::no_panic;

pub const STEPS_PER_FRAME: u32 = 4;
const STEP_S: f32 = 1.0 / 120.0;
const GRAVITY: f32 = 9.81;
/// Center deadband for noisy analog sticks, applied before the rate curve.
const DEADBAND: f32 = 0.02;
/// Defaults for the tunable props, from a typical 5-inch freestyle quad:
/// 5x4.3 props, about 30,000 rpm at full throttle, 650 g. Their pitch speed
/// is how fast the air leaves them at full rpm; inflow that fast makes no
/// thrust.
const PROP_DIAMETER: f32 = 5.0 * 0.0254;
const PROP_PITCH: f32 = 4.3 * 0.0254;
const MAX_RPM: f32 = 30_000.0;
const MASS: f32 = 0.65;
pub const PITCH_SPEED: f32 = PROP_PITCH * MAX_RPM / 60.0;
/// Sea-level air; the drag settings are per this density.
pub const AIR_DENSITY: f32 = 1.225;
/// Quadratic drag of the four prop discs, 0.5 rho Cd A v^2 over the mass,
/// for drag coefficient `cd`.
#[no_panic]
const fn discs(cd: f32) -> f32 {
    0.5 * AIR_DENSITY
        * cd
        * 4.0
        * core::f32::consts::PI
        * (PROP_DIAMETER / 2.0)
        * (PROP_DIAMETER / 2.0)
        / MASS
}
/// Air from above outrunning slowed props: they windmill, Cd about 0.5.
pub const BRAKE: f32 = discs(0.5);
/// Air from below through slowed props in a fall: they stall and drag like
/// a flat plate or parachute, Cd about 1.2.
pub const FALL: f32 = discs(1.2);
/// Camera height when resting on the ground.
#[cfg(test)]
const GROUND_Y: f32 = super::collide::RADIUS;
/// Closest the drone's center gets to the map edge.
#[cfg(test)]
const EDGE_MARGIN: f32 = super::collide::RADIUS;
/// Horizontal velocity kept per step while touching the ground.
const GROUND_FRICTION: f32 = 0.9;
/// Betaflight `RC_RATE_INCREMENTAL`: RC rate above 2.0 grows faster.
const RC_RATE_INCREMENTAL: f32 = 14.54;
/// Betaflight default `rate_limit`, degrees per second.
const RATE_LIMIT: f32 = 1998.0;

/// Player-tunable flight feel, from `DroneOptions::tuning`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// Conservative spherical clearance envelope, metres; also the landed center height.
    pub collision_radius: f32,
    pub dynamics: Dynamics,
    /// Full-throttle thrust in g, in sea-level air.
    pub thrust_to_weight: f32,
    /// Throttle to thrust: 0 is linear, 1 is throttle squared (throttle
    /// sets rpm), in between a blend.
    pub thrust_curve: f32,
    /// Share of full thrust at zero throttle: the props keep spinning.
    pub idle: f32,
    /// Motor and prop spin-up/down time constant, seconds.
    pub motor_time: f32,
    /// Speed of the air leaving the props at full rpm, m/s; climbing that
    /// fast makes no thrust.
    pub pitch_speed: f32,
    /// How thrust fades as climb speed nears the props' pitch speed: 0 is
    /// a straight line, 1 falls off sooner, -1 holds on longer.
    pub inflow_curve: f32,
    /// How much faster the motors spin, at the same throttle, once air
    /// rushing through the props leaves them no load: 0.25 is 25% more
    /// rpm.
    pub unload: f32,
    /// Quadratic frame drag along the body's right and forward axes, and
    /// along its up axis, per (m/s) of speed, in sea-level air.
    pub drag_xy: f32,
    pub drag_z: f32,
    /// Quadratic drag of slowed props, per (m/s) of the air outrunning them
    /// from above (braking after a punch-out) and from below (falling),
    /// in sea-level air.
    pub prop_brake: f32,
    pub prop_fall: f32,
    /// Air density, kg/m^3: scales thrust and every drag.
    pub air_density: f32,
    /// Roll, pitch, yaw.
    pub rates: [Rates; 3],
    /// FPV camera tilt above the drone's forward axis, radians.
    pub camera_tilt: f32,
    /// Camera focal length in pixels, for the chosen field of view.
    pub focal: f32,
}

/// Optional extensions to our existing RPM/inflow model. Zero effects and
/// unit forward drag preserve the original custom aircraft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dynamics {
    pub forward_drag_ratio: f32,
    /// Maximum edgewise thrust gain; half reached at `lift_speed`.
    pub lift: f32,
    pub lift_speed: f32,
    /// Sideways prop drag using the existing collective RPM, 1/s at full RPM.
    pub prop_side_drag: f32,
    pub rate_time: f32,
    pub yaw_time: f32,
}
impl Dynamics {
    pub const LEGACY: Self = Self {
        forward_drag_ratio: 1.0,
        lift: 0.0,
        lift_speed: 8.0,
        prop_side_drag: 0.0,
        rate_time: 0.0,
        yaw_time: 0.0,
    };
}

/// Betaflight-type rates for one axis, as configurator numbers
/// (RC rate 1.00, super rate 0.70, expo 0.00 = 666 deg/s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    pub rc_rate: f32,
    pub super_rate: f32,
    pub expo: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drone {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
    /// Prop speed, a share of full rpm; it lags the throttle.
    pub spin: f32,
    /// Actual body angular rates: roll, pitch, yaw, in radians/second.
    pub angular_rates: [f32; 3],
}
impl Drone {
    /// Moved through `portal` into its world, keeping speed and attitude
    /// relative to the shared surroundings.
    #[no_panic]
    pub fn carry(&mut self, portal: &Portal) {
        self.position = portal.carry_point(self.position);
        self.velocity = portal.carry_vector(self.velocity);
        self.right = portal.carry_vector(self.right);
        self.up = portal.carry_vector(self.up);
        self.forward = portal.carry_vector(self.forward);
    }

    /// Landed at the world's spawn point, level, facing its heading.
    #[no_panic]
    pub fn spawn(world: &World, radius: f32) -> Self {
        Self::landed(world.spawn, world.spawn_forward, radius)
    }

    /// Landed 10 m before `track`'s start gate, facing through it.
    #[no_panic]
    pub fn race_start(world: &World, track: &Track, radius: f32) -> Self {
        let Some(gate) = track.gates.first() else {
            return Self::spawn(world, radius);
        };
        let [x, _, z] = gate.through;
        let length = supren_math::sqrt(x * x + z * z);
        if length < 1e-6 {
            return Self::spawn(world, radius);
        }
        Self::landed(track.start, [x / length, 0.0, z / length], radius)
    }

    /// Resting on the ground at `at` (its height is the ground's), level,
    /// facing horizontal unit `forward`.
    #[no_panic]
    fn landed(at: [f32; 3], forward: [f32; 3], radius: f32) -> Self {
        let [x, y, z] = at;
        let up = [0.0, 1.0, 0.0];
        Self {
            position: [x, y + radius, z],
            velocity: [0.0; 3],
            right: cross(forward, up),
            up,
            forward,
            spin: 0.0,
            angular_rates: [0.0; 3],
        }
    }

    /// Advances one display frame at clock 0, for worlds without movers.
    #[cfg(test)]
    pub fn frame(&mut self, sticks: Sticks, tuning: &Tuning, world: &World) {
        self.frame_at(sticks, tuning, world, 0.0);
    }

    /// Advances one display frame starting `clock` seconds into the
    /// session, where the world's movers stand.
    #[no_panic]
    pub fn frame_at(&mut self, sticks: Sticks, tuning: &Tuning, world: &World, clock: f32) {
        for step in 0..STEPS_PER_FRAME {
            self.step(sticks, tuning, world, clock + step as f32 * STEP_S);
        }
    }

    #[no_panic]
    fn step(&mut self, sticks: Sticks, tuning: &Tuning, world: &World, clock: f32) {
        let [roll, pitch, yaw] = tuning.rates;
        let target = [
            rate(sticks.roll, &roll),
            rate(sticks.pitch, &pitch),
            rate(sticks.yaw, &yaw),
        ];
        let times = [
            tuning.dynamics.rate_time,
            tuning.dynamics.rate_time,
            tuning.dynamics.yaw_time,
        ];
        for ((actual, target), time) in self.angular_rates.iter_mut().zip(target).zip(times) {
            *actual = response(*actual, target, time);
        }
        let [roll, pitch, yaw] = self.angular_rates.map(|rate| rate * STEP_S);
        // Stick forward tips the nose down; right roll dips the right side.
        rotate(&mut self.forward, &mut self.up, pitch);
        rotate(&mut self.right, &mut self.up, roll);
        rotate(&mut self.right, &mut self.forward, yaw);
        self.orthonormalize();

        // Throttle sets thrust in still air; thrust goes with rpm squared.
        let throttle = sticks.throttle.clamp(0.0, 1.0);
        let curved =
            throttle * (1.0 - tuning.thrust_curve) + throttle * throttle * tuning.thrust_curve;
        let share = tuning.idle + (1.0 - tuning.idle) * curved;
        let inflow = dot(self.velocity, self.up);
        // Props with air rushing through carry less load, so the motors
        // spin up past the throttle's static rpm.
        let load = fade(self.spin * tuning.pitch_speed, inflow, tuning.inflow_curve);
        let target =
            supren_math::sqrt(share.clamp(0.0, 1.0)) * (1.0 + tuning.unload * (1.0 - load));
        self.spin += (target - self.spin) * (STEP_S / tuning.motor_time.max(STEP_S)).min(1.0);
        let air = tuning.air_density / AIR_DENSITY;
        let still_air = air * tuning.thrust_to_weight * GRAVITY * self.spin * self.spin;
        let axial = prop_force(
            still_air,
            self.spin * tuning.pitch_speed,
            inflow,
            tuning.inflow_curve,
            air * tuning.prop_brake,
            air * tuning.prop_fall,
        );
        let sideways = sub(self.velocity, scale(self.up, inflow));
        let sideways_squared = dot(sideways, sideways);
        // Fresh edgewise air increases lift, saturating smoothly with speed.
        // Axial inflow reduces the gain. Never amplify windmilling braking.
        let lift = edgewise_lift(
            sideways_squared,
            inflow,
            tuning.pitch_speed,
            &tuning.dynamics,
        );
        let axial = axial + axial.max(0.0) * lift;
        let along_forward = dot(self.velocity, self.forward);
        let forward_drag = tuning.drag_xy * (tuning.dynamics.forward_drag_ratio - 1.0);
        // Extend the existing prop model across the prop plane. Reuse the same
        // RPM state as axial inflow, unloading, braking and fall cushioning.
        let prop_side_drag = air * tuning.dynamics.prop_side_drag * self.spin;
        // Frame drag grows with the square of airspeed, the same at any
        // throttle, with its own coefficient along the up axis.
        let speed = supren_math::sqrt(dot(self.velocity, self.velocity));
        let previous = self.position;
        for (axis, side) in sideways.into_iter().enumerate() {
            let gravity = if axis == 1 { GRAVITY } else { 0.0 };
            let along_up = self.up[axis] * inflow;
            let drag = air
                * speed
                * (tuning.drag_xy * (self.velocity[axis] - along_up)
                    + tuning.drag_z * along_up
                    + forward_drag * self.forward[axis] * along_forward)
                + prop_side_drag * side;
            let acceleration = self.up[axis] * axial - gravity - drag;
            // Semi-implicit Euler: new velocity moves the position.
            self.velocity[axis] += acceleration * STEP_S;
            self.position[axis] += self.velocity[axis] * STEP_S;
        }

        let on_floor = super::collide::resolve_with_radius(
            world,
            tuning.collision_radius,
            previous,
            &mut self.position,
            &mut self.velocity,
        );
        for mover in world.movers {
            mover.push(
                clock + STEP_S,
                STEP_S,
                tuning.collision_radius,
                &mut self.position,
                &mut self.velocity,
            );
        }
        if self.position[1] < tuning.collision_radius {
            self.position[1] = tuning.collision_radius;
            self.velocity[1] = self.velocity[1].max(0.0);
        }
        if on_floor || self.position[1] <= tuning.collision_radius {
            self.velocity[0] *= GROUND_FRICTION;
            self.velocity[2] *= GROUND_FRICTION;
        }
        // Invisible wall: stop at the map edge and the ceiling.
        let limit = world.half() - tuning.collision_radius;
        for (axis, low, high) in [
            (0, -limit, limit),
            (
                1,
                tuning.collision_radius,
                world.ceiling - tuning.collision_radius,
            ),
            (2, -limit, limit),
        ] {
            let position = self.position[axis];
            if position < low || position > high {
                self.position[axis] = position.max(low).min(high);
                self.velocity[axis] = 0.0;
            }
        }
    }

    /// Gram-Schmidt keeps the body axes orthonormal against rounding drift.
    #[no_panic]
    fn orthonormalize(&mut self) {
        self.forward = normalize(self.forward);
        let along = dot(self.right, self.forward);
        self.right = normalize(sub(self.right, scale(self.forward, along)));
        self.up = cross(self.right, self.forward);
    }

    /// FPV view basis rows (right, up, forward), tilted up from the body.
    #[no_panic]
    pub fn camera_basis(&self, tilt: f32) -> [[f32; 3]; 3] {
        let mut forward = self.forward;
        let mut up = self.up;
        // Opposite of a nose-down pitch: forward moves toward up.
        rotate(&mut forward, &mut up, -tilt);
        [self.right, up, forward]
    }
}

/// A zero lag preserves direct requested rates for legacy custom aircraft.
#[no_panic]
fn response(actual: f32, target: f32, time: f32) -> f32 {
    if time <= 0.0 {
        target
    } else {
        actual + (target - actual) * (STEP_S / (time + STEP_S))
    }
}

#[no_panic]
fn edgewise_lift(speed_squared: f32, inflow: f32, pitch_speed: f32, dynamics: &Dynamics) -> f32 {
    let speed = dynamics.lift_speed.max(1.0);
    dynamics.lift * speed_squared
        / (speed_squared + speed * speed)
        / (1.0 + inflow.max(0.0) / pitch_speed.max(1.0))
}

/// The props' push along the drone's up axis, m/s^2, for `still_air`
/// thrust, the props' current pitch speed, `inflow`, the airspeed along up
/// (climbing is positive: air comes in from above), the inflow curve and
/// the drag coefficients for air from above and below.
/// - Inflow below the pitch speed: thrust falls off as inflow nears it,
///   along `fade`.
/// - Inflow past it (a punch-out, then throttle cut): the air outruns the
///   slowed blades, which windmill and brake like discs, hardest right
///   after the cut and less as the drone slows.
/// - Falling (air from below): the blades meet the air at a steeper angle,
///   so thrust grows along the same line it fades along when climbing,
///   and the slowed discs drag like a parachute.
#[no_panic]
fn prop_force(
    still_air: f32,
    pitch_speed: f32,
    inflow: f32,
    curve: f32,
    brake: f32,
    fall: f32,
) -> f32 {
    if inflow > pitch_speed {
        let excess = inflow - pitch_speed;
        -brake * excess * excess
    } else if inflow >= 0.0 {
        still_air * fade(pitch_speed, inflow, curve)
    } else {
        still_air * (1.0 - inflow / pitch_speed.max(1e-3)) + fall * inflow * inflow
    }
}

/// Share of still-air thrust (and load) left at `inflow`:
/// `(1 - r)(1 - curve r)` for `r` inflow over pitch speed, between 1 with
/// no inflow and 0 at the pitch speed.
#[no_panic]
fn fade(pitch_speed: f32, inflow: f32, curve: f32) -> f32 {
    let r = (inflow / pitch_speed.max(1e-3)).clamp(0.0, 1.0);
    (1.0 - r) * (1.0 - curve * r)
}

/// Betaflight `applyBetaflightRates`, radians per second, after a small
/// center deadband. Super rate uses the pre-expo stick, as Betaflight does.
#[no_panic]
fn rate(stick: f32, rates: &Rates) -> f32 {
    let stick = stick.clamp(-1.0, 1.0);
    let magnitude = ((stick.abs() - DEADBAND) / (1.0 - DEADBAND)).max(0.0);
    let expo = rates.expo.clamp(0.0, 1.0);
    let curved = magnitude * magnitude * magnitude * magnitude * expo + magnitude * (1.0 - expo);
    let mut rc_rate = rates.rc_rate;
    if rc_rate > 2.0 {
        rc_rate += RC_RATE_INCREMENTAL * (rc_rate - 2.0);
    }
    let super_factor = 1.0 / (1.0 - magnitude * rates.super_rate).clamp(0.01, 1.0);
    let degrees = (200.0 * rc_rate * curved * super_factor).min(RATE_LIMIT);
    let radians = degrees * (core::f32::consts::PI / 180.0);
    if stick < 0.0 { -radians } else { radians }
}

/// Rotates `a` toward `-b` by `angle`: a' = a cos - b sin, b' = b cos + a sin.
#[no_panic]
fn rotate(a: &mut [f32; 3], b: &mut [f32; 3], angle: f32) {
    let (sin, cos) = supren_math::sincos(angle);
    let (old_a, old_b) = (*a, *b);
    for axis in 0..3 {
        a[axis] = old_a[axis] * cos - old_b[axis] * sin;
        b[axis] = old_b[axis] * cos + old_a[axis] * sin;
    }
}

#[no_panic]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// World is left-handed in this sense: right x forward = up.
#[no_panic]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[no_panic]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[no_panic]
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    a.map(|value| value * s)
}

#[no_panic]
fn normalize(a: [f32; 3]) -> [f32; 3] {
    // Axes stay near unit length; the floor only guards against NaN.
    scale(a, 1.0 / supren_math::sqrt(dot(a, a)).max(1e-6))
}

#[cfg(test)]
mod calibration;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aircraft_clearance_controls_spawn_floor_edges_and_ceiling() {
        for aircraft in 0..=5 {
            let mut options = super::super::options::DroneOptions::default();
            options.flight.aircraft = aircraft;
            let tuning = options.tuning();
            let radius = tuning.collision_radius;
            let world = &super::super::race_field::WORLD;
            let mut drone = Drone::spawn(world, radius);
            assert_eq!(drone.position[1], radius);
            drone.frame(Sticks::default(), &tuning, world);
            assert_eq!(drone.position[1], radius);
            let start = Drone::race_start(world, &world.tracks[0], radius);
            assert_eq!(start.position[1], radius);
            drone.position = [world.half() + 1.0, world.ceiling + 1.0, -world.half() - 1.0];
            drone.frame(Sticks::default(), &tuning, world);
            assert_eq!(drone.position[0], world.half() - radius);
            assert_eq!(drone.position[2], -world.half() + radius);
            assert!(drone.position[1] <= world.ceiling - radius);
        }
    }

    /// RC rate 1.50 with super rate 0.50: 600 deg/s at full stick.
    const RATES: Rates = Rates {
        rc_rate: 1.5,
        super_rate: 0.5,
        expo: 0.4,
    };
    const TUNING: Tuning = Tuning {
        collision_radius: super::super::collide::RADIUS,
        dynamics: Dynamics::LEGACY,
        thrust_to_weight: 4.0,
        thrust_curve: 0.0,
        idle: 0.0,
        motor_time: 0.03,
        pitch_speed: PITCH_SPEED,
        inflow_curve: 0.0,
        unload: 0.0,
        drag_xy: 0.02,
        drag_z: 0.02,
        prop_brake: BRAKE,
        prop_fall: FALL,
        air_density: AIR_DENSITY,
        rates: [RATES; 3],
        camera_tilt: 20.0 * core::f32::consts::PI / 180.0,
        focal: 160.0,
    };

    const HOVER: Sticks = Sticks {
        throttle: 0.25,
        yaw: 0.0,
        pitch: 0.0,
        roll: 0.0,
    };

    /// Level at 30 m over the open park: right +X, forward -Z.
    fn city() -> &'static World {
        super::super::worlds::find("CITY").unwrap()
    }

    fn airborne() -> Drone {
        Drone {
            position: [30.0, 30.0, 0.0],
            velocity: [0.0; 3],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, -1.0],
            // Props at hover speed for `HOVER` with `TUNING`.
            spin: 0.5,
            angular_rates: [0.0; 3],
        }
    }

    fn close(a: f32, b: f32, tolerance: f32) -> bool {
        (a - b).abs() <= tolerance
    }

    #[test]
    fn optional_side_lift_increases_hover_thrust_without_changing_stationary_hover() {
        let tuning = Tuning {
            dynamics: Dynamics {
                lift: 0.5,
                ..Dynamics::LEGACY
            },
            ..TUNING
        };
        let mut stationary = airborne();
        stationary.frame(HOVER, &tuning, city());
        assert!(stationary.velocity[1].abs() < 1e-5);
        let mut original = Drone {
            velocity: [6.0, 0.0, 0.0],
            ..airborne()
        };
        let mut lifted = original;
        original.frame(HOVER, &TUNING, city());
        lifted.frame(HOVER, &tuning, city());
        assert!(lifted.velocity[1] > original.velocity[1] + 0.04);
        let dynamics = tuning.dynamics;
        assert!(edgewise_lift(1e6, 0.0, 55.0, &dynamics) < dynamics.lift);
        assert!(
            edgewise_lift(36.0, 20.0, 55.0, &dynamics) < edgewise_lift(36.0, 0.0, 55.0, &dynamics)
        );
    }

    #[test]
    fn directional_drag_and_existing_rpm_state_control_sideways_prop_braking() {
        let tuning = Tuning {
            dynamics: Dynamics {
                forward_drag_ratio: 0.5,
                ..Dynamics::LEGACY
            },
            ..TUNING
        };
        let mut side = Drone {
            velocity: [15.0, 0.0, 0.0],
            ..airborne()
        };
        let mut forward = Drone {
            velocity: [0.0, 0.0, -15.0],
            ..airborne()
        };
        let mut rotor = side;
        side.frame(HOVER, &tuning, city());
        forward.frame(HOVER, &tuning, city());
        assert!(-forward.velocity[2] > side.velocity[0]);
        rotor.frame(
            HOVER,
            &Tuning {
                dynamics: Dynamics {
                    prop_side_drag: 0.4,
                    ..Dynamics::LEGACY
                },
                ..TUNING
            },
            city(),
        );
        assert!(rotor.velocity[0] < side.velocity[0]);
    }

    #[test]
    fn angular_response_delays_both_roll_and_yaw_then_decays_after_stick_release() {
        let tuning = Tuning {
            dynamics: Dynamics {
                rate_time: 0.03,
                yaw_time: 0.06,
                ..Dynamics::LEGACY
            },
            ..TUNING
        };
        let mut drone = airborne();
        let sticks = Sticks {
            roll: 1.0,
            yaw: 1.0,
            ..HOVER
        };
        drone.frame(sticks, &tuning, city());
        let [roll, _, yaw] = drone.angular_rates;
        assert!(yaw > 0.0 && yaw < roll && roll < rate(1.0, &RATES));
        drone.frame(HOVER, &tuning, city());
        assert!(drone.angular_rates[0] > 0.0 && drone.angular_rates[0] < roll);
        assert!(drone.angular_rates[2] > 0.0 && drone.angular_rates[2] < yaw);
        assert_eq!(response(0.0, 3.0, 0.0), 3.0);
    }

    #[test]
    fn every_aircraft_preset_stays_finite_and_replays_deterministically() {
        for aircraft in 1..=5 {
            let mut options = super::super::options::DroneOptions::default();
            options.flight.aircraft = aircraft;
            let tuning = options.tuning();
            let fly = || {
                let mut drone = airborne();
                for frame in 0..900 {
                    let t = frame as f32 / 30.0;
                    drone.frame(
                        Sticks {
                            throttle: 0.4 + 0.3 * supren_math::sin(t),
                            roll: 0.5 * supren_math::sin(t * 0.7),
                            pitch: 0.4 * supren_math::cos(t * 1.1),
                            yaw: 0.6 * supren_math::sin(t * 0.3),
                        },
                        &tuning,
                        city(),
                    );
                }
                drone
            };
            let drone = fly();
            assert_eq!(drone, fly(), "aircraft {aircraft}");
            assert!(
                drone
                    .position
                    .iter()
                    .chain(drone.velocity.iter())
                    .chain(drone.angular_rates.iter())
                    .all(|v| v.is_finite())
            );
            for axis in [drone.right, drone.up, drone.forward] {
                assert!(close(dot(axis, axis), 1.0, 1e-5));
            }
        }
    }

    #[test]
    fn hover_throttle_holds_altitude() {
        let mut drone = airborne();
        for _ in 0..300 {
            drone.frame(HOVER, &TUNING, city());
        }
        assert!(close(drone.position[1], 30.0, 1e-3), "{drone:?}");
        assert!(dot(drone.velocity, drone.velocity) < 1e-6, "{drone:?}");
    }

    #[test]
    fn full_stick_rotates_at_max_rate() {
        // 3 frames = 0.1 s at 600 deg/s = 60 degrees.
        let (sin, cos) = (0.866_025_4, 0.5);
        let mut roll = airborne();
        let mut yaw = airborne();
        let mut pitch = airborne();
        for _ in 0..3 {
            roll.frame(Sticks { roll: 1.0, ..HOVER }, &TUNING, city());
            yaw.frame(Sticks { yaw: 1.0, ..HOVER }, &TUNING, city());
            pitch.frame(
                Sticks {
                    pitch: 1.0,
                    ..HOVER
                },
                &TUNING,
                city(),
            );
        }
        // Right roll tips up toward +X (world right).
        assert!(
            close(roll.up[0], sin, 1e-4) && close(roll.up[1], cos, 1e-4),
            "{roll:?}"
        );
        // Right yaw swings forward (-Z) toward +X.
        assert!(
            close(yaw.forward[0], sin, 1e-4) && close(yaw.forward[2], -cos, 1e-4),
            "{yaw:?}"
        );
        // Stick forward points the nose down.
        assert!(close(pitch.forward[1], -sin, 1e-4), "{pitch:?}");
    }

    #[test]
    fn tuning_sets_hover_throttle_and_rate() {
        let linear = Rates {
            rc_rate: 1.5,
            super_rate: 0.0,
            expo: 0.0,
        };
        let tuning = Tuning {
            thrust_to_weight: 2.0,
            rates: [linear; 3],
            ..TUNING
        };
        // Props already at this tuning's hover speed.
        let spun = Drone {
            spin: supren_math::sqrt(0.5),
            ..airborne()
        };
        let mut hover = spun;
        let mut roll = spun;
        for _ in 0..3 {
            hover.frame(
                Sticks {
                    throttle: 0.5,
                    ..HOVER
                },
                &tuning,
                city(),
            );
            roll.frame(
                Sticks {
                    roll: 1.0,
                    throttle: 0.5,
                    ..HOVER
                },
                &tuning,
                city(),
            );
        }
        assert!(close(hover.position[1], 30.0, 1e-4), "{hover:?}");
        // 0.1 s at 300 deg/s = 30 degrees.
        assert!(close(roll.up[0], 0.5, 1e-4), "{roll:?}");
        // No super rate or expo is linear past the deadband.
        let half = rate(0.51, &linear) / rate(1.0, &linear);
        assert!(close(half, 0.5, 1e-6), "{half}");
    }

    #[test]
    fn rates_match_betaflight_configurator() {
        let degrees = |stick: f32, rc_rate, super_rate, expo| {
            let rates = Rates {
                rc_rate,
                super_rate,
                expo,
            };
            rate(stick, &rates) * (180.0 / core::f32::consts::PI)
        };
        // Betaflight defaults: 666 deg/s max.
        assert!(close(degrees(1.0, 1.0, 0.7, 0.0), 666.667, 0.01));
        assert!(close(degrees(-1.0, 1.0, 0.7, 0.0), -666.667, 0.01));
        // Half stick (past deadband): 200 * 0.5 / (1 - 0.35).
        let half = DEADBAND + 0.5 * (1.0 - DEADBAND);
        assert!(close(degrees(half, 1.0, 0.7, 0.0), 153.846, 0.01));
        // Expo only bends the curve: x*|x|^3*e + x*(1-e).
        assert!(close(degrees(half, 1.0, 0.0, 0.5), 56.25, 0.01));
        assert!(close(degrees(1.0, 1.0, 0.0, 0.5), 200.0, 0.01));
        // RC rate above 2.0 is incremental, then the rate limit applies.
        assert!(close(degrees(1.0, 2.1, 0.0, 0.0), 710.8, 0.01));
        assert!(close(degrees(1.0, 2.55, 1.0, 0.0), 1998.0, 0.01));
    }

    #[test]
    fn center_stick_inside_deadband_does_not_rotate() {
        let mut drone = airborne();
        for _ in 0..30 {
            drone.frame(
                Sticks {
                    roll: 0.01,
                    yaw: -0.01,
                    pitch: 0.015,
                    ..HOVER
                },
                &TUNING,
                city(),
            );
        }
        assert_eq!(drone.up, airborne().up);
        assert_eq!(drone.forward, airborne().forward);
    }

    #[test]
    fn pitched_forward_thrust_flies_forward() {
        let mut drone = airborne();
        for _ in 0..3 {
            drone.frame(
                Sticks {
                    pitch: 0.5,
                    ..HOVER
                },
                &TUNING,
                city(),
            );
        }
        for _ in 0..30 {
            drone.frame(
                Sticks {
                    throttle: 0.4,
                    ..HOVER
                },
                &TUNING,
                city(),
            );
        }
        // Forward is -Z.
        assert!(drone.velocity[2] < -1.0, "{drone:?}");
    }

    #[test]
    fn ground_stops_a_fall() {
        let mut drone = airborne();
        for _ in 0..120 {
            drone.frame(Sticks::default(), &TUNING, city());
            assert!(drone.position[1] >= GROUND_Y);
        }
        assert_eq!(drone.position[1], GROUND_Y);
        assert_eq!(drone.velocity[1], 0.0);
    }

    #[test]
    fn map_edge_and_ceiling_stop_the_drone() {
        let mut drone = airborne();
        drone.position = [55.0, city().ceiling - 5.0, -55.0];
        drone.velocity = [20.0, 20.0, -20.0];
        for _ in 0..60 {
            drone.frame(
                Sticks {
                    throttle: 0.5,
                    ..HOVER
                },
                &TUNING,
                city(),
            );
        }
        let limit = city().half() - EDGE_MARGIN;
        assert_eq!(
            drone.position,
            [limit, city().ceiling - TUNING.collision_radius, -limit],
            "{drone:?}"
        );
        // Thrust and gravity reload velocity each step; it stays small.
        assert!(drone.velocity.iter().all(|v| v.abs() < 1.0), "{drone:?}");
    }

    #[test]
    fn lands_on_a_roof() {
        // The converter roofs this 15 m building (x and z -10..0).
        let mut drone = airborne();
        drone.position = [-5.0, 25.0, -5.0];
        for _ in 0..150 {
            drone.frame(Sticks::default(), &TUNING, city());
        }
        assert!(
            close(
                drone.position[1],
                15.0 + super::super::collide::RADIUS,
                0.01
            ),
            "{drone:?}"
        );
        assert!(dot(drone.velocity, drone.velocity) < 1e-6, "{drone:?}");
    }

    #[test]
    fn fast_flight_stops_at_a_wall() {
        // The roofed 15 m building's solid z = 0 wall (x -10..-6.9, up to
        // 10 m): fly at it level at 8 m, at every speed.
        for speed in [5.0, 20.0, 60.0] {
            let mut drone = airborne();
            drone.position = [-8.5, 8.0, 6.0];
            drone.velocity = [0.0, 0.0, -speed];
            for _ in 0..90 {
                drone.frame(HOVER, &TUNING, city());
            }
            assert!(
                drone.position[2] > 0.0 && drone.position[2] < 1.0,
                "{speed}: {drone:?}"
            );
            assert!(drone.velocity[2].abs() < 0.1, "{speed}: {drone:?}");
        }
    }

    #[test]
    fn drag_bounds_full_throttle_speed() {
        let mut drone = airborne();
        for _ in 0..30 * 30 {
            // Hold position so the ceiling never stops the climb.
            drone.position = airborne().position;
            drone.frame(
                Sticks {
                    throttle: 1.0,
                    ..HOVER
                },
                &TUNING,
                city(),
            );
        }
        let speed = supren_math::sqrt(dot(drone.velocity, drone.velocity));
        assert!(speed > 20.0 && speed < 60.0, "speed={speed}");
    }

    /// Climbing fast at full throttle, then throttle cut: the slowed props
    /// windmill and brake hard at first, and less as the climb slows.
    #[test]
    fn throttle_cut_after_a_punch_out_brakes_hardest_at_first() {
        let mut drone = airborne();
        for _ in 0..60 {
            drone.position = airborne().position;
            drone.frame(
                Sticks {
                    throttle: 1.0,
                    ..HOVER
                },
                &TUNING,
                city(),
            );
        }
        let climb = drone.velocity[1];
        assert!(climb > 20.0, "{drone:?}");
        let mut climbs = [0.0; 30];
        for frame in 0..30 {
            drone.position = airborne().position;
            drone.frame(
                Sticks {
                    throttle: 0.0,
                    ..HOVER
                },
                &TUNING,
                city(),
            );
            climbs[frame] = drone.velocity[1];
        }
        // The props spin down within a few frames.
        assert!(drone.spin < 0.01, "{drone:?}");
        // Deceleration in g over the first and last tenth of a second.
        let slowing = |a: f32, b: f32| (a - b) / 0.1 / GRAVITY;
        let early = slowing(climbs[0], climbs[3]);
        let late = slowing(climbs[26], climbs[29]);
        assert!(early > 1.8, "early {early} g");
        assert!(late < early * 0.7, "early {early} g, late {late} g");
        // Gravity alone would take three seconds to stop this climb; the
        // props stop it within one.
        assert!(climbs[29] < climb - 1.5 * GRAVITY, "{climbs:?}");
    }

    /// Twice the airspeed, four times the drag.
    #[test]
    fn drag_grows_with_the_square_of_speed() {
        let slowing = |speed: f32| {
            let mut drone = Drone {
                velocity: [speed, 0.0, 0.0],
                ..airborne()
            };
            drone.frame(HOVER, &TUNING, city());
            speed - drone.velocity[0]
        };
        let ratio = slowing(20.0) / slowing(10.0);
        assert!(close(ratio, 4.0, 0.05), "{ratio}");
    }

    /// Sideways drag slows a slide the same at any throttle.
    #[test]
    fn sideways_drag_ignores_throttle() {
        let slide = |throttle: f32| {
            let mut drone = Drone {
                velocity: [10.0, 0.0, 0.0],
                spin: supren_math::sqrt(throttle),
                ..airborne()
            };
            for _ in 0..15 {
                // Level and holding height, so only the slide differs.
                drone.position = airborne().position;
                drone.velocity[1] = 0.0;
                drone.frame(Sticks { throttle, ..HOVER }, &TUNING, city());
            }
            drone.velocity[0]
        };
        assert!(
            close(slide(0.8), slide(0.25), 1e-2),
            "{} {}",
            slide(0.8),
            slide(0.25)
        );
        assert!(slide(0.25) < 10.0);
    }

    /// Thrust curve 1: half throttle makes a quarter of full thrust. Idle
    /// thrust adds on top of the curve.
    #[test]
    fn thrust_curve_and_idle_shape_throttle() {
        let climb = |throttle: f32, tuning: &Tuning| {
            let mut drone = Drone {
                spin: 0.0,
                ..airborne()
            };
            // Long enough for the props to settle, too short to move much.
            for _ in 0..6 {
                drone.frame(Sticks { throttle, ..HOVER }, tuning, city());
            }
            drone.spin * drone.spin
        };
        let squared = Tuning {
            thrust_curve: 1.0,
            ..TUNING
        };
        assert!(close(climb(0.5, &squared), 0.25, 1e-3));
        assert!(close(climb(0.5, &TUNING), 0.5, 1e-3));
        let idle = Tuning {
            idle: 0.1,
            ..squared
        };
        assert!(close(climb(0.0, &idle), 0.1, 1e-3));
        assert!(close(climb(1.0, &idle), 1.0, 1e-3));
    }

    /// Up-axis drag has its own coefficient; thin air halves both drag and
    /// thrust.
    #[test]
    fn z_drag_and_air_density() {
        let slowing = |velocity: [f32; 3], tuning: &Tuning| {
            let mut drone = Drone {
                velocity,
                spin: 0.0,
                ..airborne()
            };
            // One step: drag from exactly this velocity.
            let no_gravity = drone.velocity[1] - GRAVITY * STEP_S;
            drone.step(Sticks::default(), tuning, city(), 0.0);
            let gained = [
                drone.velocity[0] - velocity[0],
                drone.velocity[1] - no_gravity,
                drone.velocity[2] - velocity[2],
            ];
            supren_math::sqrt(dot(gained, gained))
        };
        // Falling props hold the drone up; turn them off for the frame.
        let frame_only = Tuning {
            prop_fall: 0.0,
            drag_z: 0.06,
            ..TUNING
        };
        let sideways = slowing([10.0, 0.0, 0.0], &frame_only);
        let falling = slowing([0.0, -10.0, 0.0], &frame_only);
        assert!(close(falling / sideways, 3.0, 1e-3), "{sideways} {falling}");
        let thin = Tuning {
            air_density: AIR_DENSITY / 2.0,
            ..frame_only
        };
        let thin_sideways = slowing([10.0, 0.0, 0.0], &thin);
        assert!(
            close(thin_sideways / sideways, 0.5, 1e-3),
            "{thin_sideways}"
        );
    }

    /// Inflow curve 1 halves the thrust left at half the pitch speed; -1
    /// holds half again as much.
    #[test]
    fn inflow_curve_bends_the_thrust_fade() {
        assert!(close(
            prop_force(1.0, 10.0, 5.0, 0.0, BRAKE, FALL),
            0.5,
            1e-6
        ));
        assert!(close(
            prop_force(1.0, 10.0, 5.0, 1.0, BRAKE, FALL),
            0.25,
            1e-6
        ));
        assert!(close(
            prop_force(1.0, 10.0, 5.0, -1.0, BRAKE, FALL),
            0.75,
            1e-6
        ));
        assert_eq!(prop_force(1.0, 10.0, 10.0, -1.0, BRAKE, FALL), 0.0);
    }

    /// Falling into the props: thrust grows along the climb's line, and
    /// slowed props drag harder than when braking against air from above.
    #[test]
    fn falling_props_cushion() {
        assert!(close(
            prop_force(1.0, 10.0, -5.0, 0.0, 0.0, FALL),
            1.5 + 25.0 * FALL,
            1e-6
        ));
        assert!(close(prop_force(1.0, 10.0, -5.0, 0.8, 0.0, 0.0), 1.5, 1e-6));
        assert!(FALL > 2.0 * BRAKE);
    }

    /// Unloaded props spin faster at the same throttle: climbing fast at
    /// full throttle keeps more thrust, while a hover is unchanged.
    #[test]
    fn unloaded_motors_spin_up() {
        let unloading = Tuning {
            unload: 0.3,
            ..TUNING
        };
        let climb = |tuning: &Tuning| {
            let mut drone = airborne();
            for _ in 0..60 {
                drone.position = airborne().position;
                drone.frame(
                    Sticks {
                        throttle: 1.0,
                        ..HOVER
                    },
                    tuning,
                    city(),
                );
            }
            drone
        };
        let (fixed, unloaded) = (climb(&TUNING), climb(&unloading));
        assert!(unloaded.spin > fixed.spin * 1.05, "{fixed:?} {unloaded:?}");
        assert!(unloaded.velocity[1] > fixed.velocity[1] + 2.0);
        let mut hover = airborne();
        for _ in 0..30 {
            hover.frame(HOVER, &unloading, city());
        }
        assert!(close(hover.spin, 0.5, 1e-4), "{hover:?}");
    }

    #[test]
    fn replay_is_deterministic_and_axes_stay_orthonormal() {
        let script = |frame: u32| {
            let t = frame as f32 * 0.05;
            Sticks {
                throttle: 0.3 + 0.2 * supren_math::sincos(t).0,
                yaw: supren_math::sincos(t * 0.7).0,
                pitch: supren_math::sincos(t * 1.3).1,
                roll: supren_math::sincos(t * 0.9).0,
            }
        };
        let fly = || {
            let mut drone = airborne();
            for frame in 0..30 * 60 {
                drone.frame(script(frame), &TUNING, city());
            }
            drone
        };
        let drone = fly();
        assert_eq!(drone, fly());
        for axis in [drone.right, drone.up, drone.forward] {
            assert!(close(dot(axis, axis), 1.0, 1e-5), "{drone:?}");
        }
        assert!(dot(drone.right, drone.up).abs() < 1e-5);
        assert!(dot(drone.right, drone.forward).abs() < 1e-5);
        assert!(dot(drone.up, drone.forward).abs() < 1e-5);
        assert_eq!(cross(drone.right, drone.forward), drone.up);
    }

    #[test]
    fn camera_tilts_up_from_body() {
        let [right, up, forward] = airborne().camera_basis(TUNING.camera_tilt);
        assert_eq!(right, airborne().right);
        let (sin, cos) = supren_math::sincos(TUNING.camera_tilt);
        assert!(close(forward[1], sin, 1e-6) && close(forward[2], -cos, 1e-6));
        assert!(close(up[1], cos, 1e-6) && close(up[2], sin, 1e-6));
    }
}
