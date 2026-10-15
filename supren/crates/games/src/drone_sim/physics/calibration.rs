/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Host-only calibration using the actual 120 Hz firmware integrator.
//! Reference: StickTime afe18820348bd1d4676244500baf5d796b758f40,
//! tools/tune_physics.py and src/sticktime.lua. Stock power, Medium Grip,
//! no wind, wash, battery, contacts or ground effect. These are simulation
//! reference results, not independent real-aircraft measurements.
//! Run the ignored report/fit with --nocapture; no upstream code is linked.
#![cfg(test)]
extern crate std;
use super::super::options::DroneOptions;
use super::{AIR_DENSITY, Drone, GRAVITY, STEP_S, Sticks, Tuning, World};
use std::println;

struct Target {
    aircraft: u8,
    name: &'static str,
    hover: f32,
    climb: f32,
    fall: f32,
    pitch: f32,
    forward: f32,
    vertical: f32,
    slide15: f32,
    slide6: f32,
    lift6: f32,
    lift15: f32,
    initial_acceleration: f32,
    roll_response: f32,
    yaw_response: f32,
    brake10: f32,
    brake30: f32,
    slide_full15: f32,
    half_acceleration: f32,
    half_climb: f32,
    three_quarter_climb: f32,
    motor_response: f32,
    sixty_climb: f32,
    sink2: f32,
    sink6: f32,
    flip_hover: f32,
    flip_full: f32,
    forward45: f32,
    vertical45: f32,
    cut_deceleration: f32,
    cut10: f32,
}
const TARGETS: [Target; 5] = [
    Target {
        aircraft: 1,
        name: "Racer 5",
        hover: 0.32799496,
        climb: 34.412354,
        fall: 17.585751,
        pitch: 72.5,
        forward: 39.118199,
        vertical: 0.036014567,
        slide15: 2.8703642,
        slide6: 4.5896397,
        lift6: 2.2780457,
        lift15: 4.8647659,
        initial_acceleration: 71.9026,
        roll_response: 0.014243947,
        yaw_response: 0.025168138,
        brake10: 2.3425187,
        brake30: 15.725503,
        slide_full15: 1.9474909,
        half_acceleration: 11.379797,
        half_climb: 11.962237,
        three_quarter_climb: 22.682923,
        motor_response: 0.010303811,
        sixty_climb: 16.616952,
        sink2: 2.8834736,
        sink6: 5.157177,
        flip_hover: -2.0638474,
        flip_full: -0.59575316,
        forward45: 26.081512,
        vertical45: 10.474156,
        cut_deceleration: 44.766829,
        cut10: 13.870289,
    },
    Target {
        aircraft: 2,
        name: "Freestyle 5",
        hover: 0.30551006,
        climb: 35.554505,
        fall: 22.700955,
        pitch: 65.0,
        forward: 40.65792,
        vertical: 1.5441991,
        slide15: 3.9675749,
        slide6: 6.3411799,
        lift6: 2.1844153,
        lift15: 4.5319516,
        initial_acceleration: 63.3864,
        roll_response: 0.013100883,
        yaw_response: 0.025168138,
        brake10: 1.6958122,
        brake30: 11.382003,
        slide_full15: 2.7660625,
        half_acceleration: 13.310653,
        half_climb: 14.912402,
        three_quarter_climb: 26.227871,
        motor_response: 0.010303811,
        sixty_climb: 19.850986,
        sink2: 2.2855007,
        sink6: 4.84604,
        flip_hover: -2.3481267,
        flip_full: -0.79168312,
        forward45: 31.280179,
        vertical45: 10.742509,
        cut_deceleration: 34.03986,
        cut10: 12.755449,
    },
    Target {
        aircraft: 3,
        name: "Toothpick 3",
        hover: 0.37037052,
        climb: 22.73274,
        fall: 15.381529,
        pitch: 70.0,
        forward: 26.269304,
        vertical: 0.31211168,
        slide15: 2.4075662,
        slide6: 3.731685,
        lift6: 2.8048581,
        lift15: 7.1469647,
        initial_acceleration: 46.893,
        roll_response: 0.014243947,
        yaw_response: 0.025168138,
        brake10: 2.8014655,
        brake30: 18.279952,
        slide_full15: 1.7829219,
        half_acceleration: 6.6203061,
        half_climb: 6.6597713,
        three_quarter_climb: 15.560654,
        motor_response: 0.010303811,
        sixty_climb: 10.510628,
        sink2: 3.5946668,
        sink6: 7.9930946,
        flip_hover: -2.1819833,
        flip_full: -0.69290089,
        forward45: 18.231641,
        vertical45: 6.1429844,
        cut_deceleration: 32.329621,
        cut10: 15.490556,
    },
    Target {
        aircraft: 4,
        name: "Whoop 65",
        hover: 0.42381867,
        climb: 11.602427,
        fall: 11.093617,
        pitch: 70.0,
        forward: 14.224712,
        vertical: -0.25226168,
        slide15: 0.63571437,
        slide6: 1.0722102,
        lift6: 3.2296165,
        lift15: 7.7911442,
        initial_acceleration: 17.0324,
        roll_response: 0.025168138,
        yaw_response: 0.025168138,
        brake10: 10.396547,
        brake30: 75.64964,
        slide_full15: 0.54824745,
        half_acceleration: 2.4153859,
        half_climb: 3.7850839,
        three_quarter_climb: 8.9194433,
        motor_response: 0.010303811,
        sixty_climb: 6.3932866,
        sink2: 2.6513805,
        sink6: 6.6584071,
        flip_hover: -2.4379433,
        flip_full: -2.0941301,
        forward45: 10.435756,
        vertical45: 3.766721,
        cut_deceleration: 22.558927,
        cut10: 19.53,
    },
    Target {
        aircraft: 5,
        name: "Whoop 75",
        hover: 0.29904816,
        climb: 21.300365,
        fall: 19.131395,
        pitch: 67.5,
        forward: 21.683531,
        vertical: 0.54626351,
        slide15: 0.43118788,
        slide6: 0.66388952,
        lift6: 3.0319675,
        lift15: 7.2523952,
        initial_acceleration: 27.3812,
        roll_response: 0.020742777,
        yaw_response: 0.025168138,
        brake10: 15.477133,
        brake30: 99.991285,
        slide_full15: 0.34896083,
        half_acceleration: 8.5526719,
        half_climb: 10.973128,
        three_quarter_climb: 17.504946,
        motor_response: 0.010303811,
        sixty_climb: 14.135178,
        sink2: 2.5184944,
        sink6: 4.3804541,
        flip_hover: -2.3203897,
        flip_full: -1.1798637,
        forward45: 16.048375,
        vertical45: 6.5701678,
        cut_deceleration: 23.84672,
        cut10: 14.075147,
    },
];

// Empty open air. Recenter between steps to avoid map limits, preserving velocity,
// RPM and body-rate state. No borrowed authored geometry can contaminate a trial.
const AIR: World = World {
    name: "CALIBRATION",
    size: 128,
    chunks: &[],
    reach: 0,
    vertices: &[],
    polygons: &[],
    ground: 0,
    ceiling: 10000.0,
    far: 1000.0,
    spawn: [0.0; 3],
    spawn_forward: [0.0, 0.0, 1.0],
    orbit: [0.0; 4],
    view: [0.0; 4],
    tracks: &[],
    portals: &[],
    enclosed: false,
    movers: &[],
    fogs: &[],
    sky: 0,
    clouds: 0,
    sun: false,
};

fn preset(aircraft: u8) -> Tuning {
    let mut options = DroneOptions::default();
    options.flight.aircraft = aircraft;
    options.tuning()
}

fn stationary(tuning: &Tuning, throttle: f32, pitch: f32) -> Drone {
    let (sin, cos) = supren_math::sincos(pitch * core::f32::consts::PI / 180.0);
    let share = tuning.idle
        + (1.0 - tuning.idle)
            * (throttle * (1.0 - tuning.thrust_curve) + throttle * throttle * tuning.thrust_curve);
    Drone {
        position: [0.0, 100.0, 0.0],
        velocity: [0.0; 3],
        right: [-1.0, 0.0, 0.0],
        up: [0.0, cos, sin],
        forward: [0.0, -sin, cos],
        spin: supren_math::sqrt(share),
        angular_rates: [0.0; 3],
    }
}

fn step(drone: &mut Drone, tuning: &Tuning, throttle: f32) {
    drone.position = [0.0, 100.0, 0.0];
    drone.step(
        Sticks {
            throttle,
            ..Sticks::default()
        },
        tuning,
        &AIR,
        0.0,
    );
}

fn acceleration(tuning: &Tuning, throttle: f32, velocity: [f32; 3]) -> [f32; 3] {
    let mut drone = stationary(tuning, throttle, 0.0);
    drone.velocity = velocity;
    step(&mut drone, tuning, throttle);
    core::array::from_fn(|axis| (drone.velocity[axis] - velocity[axis]) / STEP_S)
}

fn axial_sample(tuning: &Tuning, throttle: f32, speed: f32) -> f32 {
    let mut drone = stationary(tuning, throttle, 0.0);
    for _ in 0..120 {
        drone.velocity = [0.0, speed, 0.0];
        step(&mut drone, tuning, throttle);
    }
    (drone.velocity[1] - speed) / STEP_S
}

fn motor_response(tuning: &Tuning) -> f32 {
    let trim = hover(tuning);
    let mut drone = stationary(tuning, trim, 0.0);
    let original = drone.spin * drone.spin;
    let mut before = 0.0;
    for frame in 0..120 {
        drone.velocity = [0.0; 3];
        step(&mut drone, tuning, 1.0);
        let after = (drone.spin * drone.spin - original) / (1.0 - original);
        if after >= 0.63212056 {
            return (frame as f32 + (0.63212056 - before) / (after - before)) * STEP_S;
        }
        before = after;
    }
    1.0
}

fn flip(tuning: &Tuning, throttle: f32) -> f32 {
    let mut tuning = *tuning;
    // Match the reference helper's constant 667 deg/s roll demand, not a
    // particular stick-curve family. Other axes stay centered.
    tuning.rates[0] = super::Rates {
        rc_rate: 1.0005,
        super_rate: 0.7,
        expo: 0.0,
    };
    let mut drone = stationary(&tuning, throttle, 0.0);
    let mut angle = 0.0;
    let mut released = None;
    let mut height = 0.0;
    for frame in 0..1200 {
        let now = frame as f32 * STEP_S;
        let roll = if released.is_none() { 1.0 } else { 0.0 };
        drone.position = [0.0, 100.0, 0.0];
        drone.step(
            Sticks {
                throttle,
                roll,
                ..Sticks::default()
            },
            &tuning,
            &AIR,
            0.0,
        );
        height += drone.velocity[1] * STEP_S;
        angle += drone.angular_rates[0].abs() * STEP_S;
        if released.is_none() && angle >= core::f32::consts::TAU {
            released = Some(now);
        }
        if released.is_some_and(|at| now >= at + 0.3) {
            return height;
        }
    }
    height
}

fn hover(tuning: &Tuning) -> f32 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let middle = (low + high) * 0.5;
        if acceleration(tuning, middle, [0.0; 3])[1] > 0.0 {
            high = middle;
        } else {
            low = middle;
        }
    }
    (low + high) * 0.5
}

fn flight(
    tuning: &Tuning,
    throttle: f32,
    pitch: f32,
    seconds: u32,
    initial_forward: f32,
) -> [f32; 3] {
    let mut drone = stationary(tuning, throttle, pitch);
    drone.velocity[2] = initial_forward;
    for _ in 0..seconds * 120 {
        step(&mut drone, tuning, throttle);
    }
    drone.velocity
}

fn slide(tuning: &Tuning, throttle: f32, speed: f32) -> f32 {
    let mut drone = stationary(tuning, throttle, 0.0);
    drone.velocity[0] = speed;
    for frame in 0..3600 {
        let before = drone.velocity[0];
        drone.velocity[1] = 0.0; // altitude held, as in the upstream checker
        step(&mut drone, tuning, throttle);
        if drone.velocity[0] <= speed * 0.5 {
            return (frame as f32 + (before - speed * 0.5) / (before - drone.velocity[0])) * STEP_S;
        }
    }
    30.0
}

fn match_motor(tuning: &mut Tuning, target: &Target) {
    let (mut low, mut high) = (STEP_S, 0.05);
    for _ in 0..24 {
        tuning.motor_time = (low + high) * 0.5;
        if motor_response(tuning) > target.motor_response {
            high = tuning.motor_time;
        } else {
            low = tuning.motor_time;
        }
    }
    tuning.motor_time = (low + high) * 0.5;
}

fn match_cut(tuning: &mut Tuning, target: &Target) {
    tuning.prop_brake = 0.0;
    let zero = axial_sample(tuning, 0.0, target.climb);
    tuning.prop_brake = 1.0;
    let unit = axial_sample(tuning, 0.0, target.climb);
    tuning.prop_brake = ((-target.cut_deceleration - zero) / (unit - zero)).clamp(0.0, 0.2);
}

fn rate_response(tuning: &Tuning, yaw: bool) -> f32 {
    let mut drone = stationary(tuning, 0.0, 0.0);
    let sticks = if yaw {
        Sticks {
            yaw: 1.0,
            ..Sticks::default()
        }
    } else {
        Sticks {
            roll: 1.0,
            ..Sticks::default()
        }
    };
    let axis = if yaw { 2 } else { 0 };
    let demanded = super::rate(1.0, &tuning.rates[axis]);
    let threshold = 0.63212056 * demanded;
    for frame in 0..120 {
        let before = drone.angular_rates[axis];
        drone.position = [0.0, 100.0, 0.0];
        drone.step(sticks, tuning, &AIR, 0.0);
        let after = drone.angular_rates[axis];
        if after >= threshold {
            return (frame as f32 + (threshold - before) / (after - before)) * STEP_S;
        }
    }
    1.0
}

fn report(label: &str, tuning: &Tuning, target: &Target) {
    let trim = hover(tuning);
    let v = flight(tuning, 1.0, target.pitch, 14, 25.0);
    println!(
        "{label}, {}, hover={:.6}, climb={:.6}, fall={:.6}, forward={:.6}, vertical={:.6}, slide15={:.6}, slide6={:.6}, lift6={:.6}, lift15={:.6}, roll_ms={:.6}, yaw_ms={:.6}, brake10={:.6}, brake30={:.6}",
        target.name,
        trim,
        flight(tuning, 1.0, 0.0, 8, 0.0)[1],
        -flight(tuning, 0.0, 0.0, 10, 0.0)[1],
        v[2],
        v[1],
        slide(tuning, trim, 15.0),
        slide(tuning, trim, 6.0),
        acceleration(tuning, trim, [6.0, 0.0, 0.0])[1],
        acceleration(tuning, trim, [15.0, 0.0, 0.0])[1],
        rate_response(tuning, false) * 1000.0,
        rate_response(tuning, true) * 1000.0,
        -acceleration(tuning, trim, [10.0, 0.0, 0.0])[0],
        -acceleration(tuning, trim, [30.0, 0.0, 0.0])[0]
    );
}

fn match_hover(tuning: &mut Tuning, target: &Target) -> bool {
    let share = 1.0 / (tuning.air_density / AIR_DENSITY * tuning.thrust_to_weight);
    let curved = (share - tuning.idle) / (1.0 - tuning.idle);
    tuning.thrust_curve = (target.hover - curved) / (target.hover - target.hover * target.hover);
    (0.0..=1.0).contains(&tuning.thrust_curve)
}

fn match_response(tuning: &mut Tuning, target: &Target, yaw: bool) {
    let wanted = if yaw {
        target.yaw_response
    } else {
        target.roll_response
    };
    let (mut low, mut high) = (0.0, 0.1);
    for _ in 0..24 {
        let middle = (low + high) * 0.5;
        if yaw {
            tuning.dynamics.yaw_time = middle;
        } else {
            tuning.dynamics.rate_time = middle;
        }
        if rate_response(tuning, yaw) > wanted {
            high = middle;
        } else {
            low = middle;
        }
    }
    if yaw {
        tuning.dynamics.yaw_time = (low + high) * 0.5;
    } else {
        tuning.dynamics.rate_time = (low + high) * 0.5;
    }
}

fn slide_loss(tuning: &Tuning, target: &Target) -> f32 {
    let a = slide(tuning, target.hover, 15.0) / target.slide15 - 1.0;
    let b = slide(tuning, target.hover, 6.0) / target.slide6 - 1.0;
    a * a + b * b
}

fn match_slide(tuning: &mut Tuning, target: &Target) {
    let mut score = slide_loss(tuning, target);
    let mut steps = [0.01, 0.2];
    for _ in 0..100 {
        let mut improved = false;
        for parameter in 0..2 {
            for sign in [-1.0, 1.0] {
                let mut candidate = *tuning;
                if parameter == 0 {
                    candidate.drag_xy = (candidate.drag_xy + sign * steps[0]).clamp(0.0001, 0.2);
                } else {
                    candidate.dynamics.prop_side_drag =
                        (candidate.dynamics.prop_side_drag + sign * steps[1]).clamp(0.0, 2.55);
                }
                let next = slide_loss(&candidate, target);
                if next < score {
                    *tuning = candidate;
                    score = next;
                    improved = true;
                }
            }
        }
        if !improved {
            steps = steps.map(|step| step * 0.5);
        }
        if steps[0] < 1e-6 {
            break;
        }
    }
}

fn loss(tuning: &Tuning, target: &Target) -> f32 {
    let c = flight(tuning, 1.0, 0.0, 8, 0.0)[1] / target.climb - 1.0;
    let f = -flight(tuning, 0.0, 0.0, 10, 0.0)[1] / target.fall - 1.0;
    let v = flight(tuning, 1.0, target.pitch, 14, 25.0);
    let h = v[2] / target.forward - 1.0;
    let vertical = (v[1] - target.vertical) / 3.0;
    let s15 = slide(tuning, target.hover, 15.0) / target.slide15 - 1.0;
    let s6 = slide(tuning, target.hover, 6.0) / target.slide6 - 1.0;
    let full = slide(tuning, 1.0, 15.0) / target.slide_full15 - 1.0;
    let half = flight(tuning, 0.5, 0.0, 8, 0.0)[1] / target.half_climb - 1.0;
    let three_quarter = flight(tuning, 0.75, 0.0, 8, 0.0)[1] / target.three_quarter_climb - 1.0;
    let half_static = acceleration(tuning, 0.5, [0.0; 3])[1] / target.half_acceleration - 1.0;
    c * c
        + f * f
        + h * h
        + vertical * vertical
        + 0.5 * (s15 * s15 + s6 * s6 + full * full + half * half + three_quarter * three_quarter)
        + 0.1 * half_static * half_static
}

fn adjust(tuning: &mut Tuning, parameter: usize, change: f32) {
    match parameter {
        0 => tuning.idle = (tuning.idle + change).clamp(0.0001, 0.012),
        1 => tuning.pitch_speed = (tuning.pitch_speed + change).clamp(15.0, 150.0),
        2 => tuning.inflow_curve = (tuning.inflow_curve + change).clamp(-1.0, 1.0),
        3 => tuning.unload = (tuning.unload + change).clamp(0.0, 0.8),
        4 => tuning.drag_z = (tuning.drag_z + change).clamp(0.0001, 0.2),
        5 => tuning.prop_fall = (tuning.prop_fall + change).clamp(0.0, 0.2),
        6 => {
            tuning.dynamics.forward_drag_ratio =
                (tuning.dynamics.forward_drag_ratio + change).clamp(0.05, 2.0)
        }
        7 => tuning.drag_xy = (tuning.drag_xy + change).clamp(0.0001, 0.2),
        _ => {
            tuning.dynamics.prop_side_drag =
                (tuning.dynamics.prop_side_drag + change).clamp(0.0, 2.55)
        }
    }
}

fn fit(target: &Target) -> Tuning {
    let mut tuning = preset(target.aircraft);
    let air = tuning.air_density / AIR_DENSITY;
    tuning.thrust_to_weight = (GRAVITY + target.initial_acceleration) / (air * GRAVITY);
    assert!(match_hover(&mut tuning, target));
    // Fit absolute upward acceleration at own hover trim, rather than copying
    // a percentage measured against the reference model's deliberately higher g.
    let g6 = target.lift6 / GRAVITY;
    let g15 = target.lift15 / GRAVITY;
    let speed2 = (g15 - g6) / (g6 / 36.0 - g15 / 225.0);
    tuning.dynamics.lift_speed = supren_math::sqrt(speed2);
    tuning.dynamics.lift = g6 * (36.0 + speed2) / 36.0;
    match_response(&mut tuning, target, false);
    match_response(&mut tuning, target, true);
    match_slide(&mut tuning, target);
    let mut score = loss(&tuning, target);
    let mut steps = [0.001, 5.0, 0.15, 0.05, 0.003, 0.003, 0.08, 0.005, 0.1];
    for _ in 0..200 {
        let mut improved = false;
        for parameter in 0..steps.len() {
            for sign in [-1.0, 1.0] {
                let mut candidate = tuning;
                adjust(&mut candidate, parameter, sign * steps[parameter]);
                if !match_hover(&mut candidate, target) {
                    continue;
                }
                let next = loss(&candidate, target);
                if next < score {
                    tuning = candidate;
                    score = next;
                    improved = true;
                }
            }
        }
        if !improved {
            steps = steps.map(|step| step * 0.5);
        }
        if steps[1] < 0.0005 {
            break;
        }
    }
    // Idle changes preserve hover RPM (via match_hover), so slide calibration
    // stays valid; no physics source is replaced in this optimizer.
    let mut refined = simplex(tuning, target);
    let mut alternate = tuning;
    alternate.dynamics.prop_side_drag *= 0.5;
    alternate.drag_xy *= 1.2;
    alternate.pitch_speed = preset(target.aircraft).pitch_speed;
    alternate.inflow_curve = -0.5;
    alternate.unload = 0.25;
    let other = simplex(alternate, target);
    if loss(&other, target) < loss(&refined, target) {
        refined = other;
    }
    match_motor(&mut refined, target);
    match_cut(&mut refined, target);
    println!("LOSS, {}, {:.9}", target.name, loss(&refined, target));
    refined
}

// Test-only Nelder-Mead refinement handles correlated coefficients. Firmware
// still uses one force law; this solver never runs on the radio.
const SCALES: [f32; 9] = [0.001, 5.0, 0.15, 0.05, 0.003, 0.003, 0.08, 0.005, 0.1];
fn parameters(t: &Tuning) -> [f32; 9] {
    [
        t.idle,
        t.pitch_speed,
        t.inflow_curve,
        t.unload,
        t.drag_z,
        t.prop_fall,
        t.dynamics.forward_drag_ratio,
        t.drag_xy,
        t.dynamics.prop_side_drag,
    ]
}
fn evaluate(base: &Tuning, target: &Target, point: &mut [f32; 9]) -> (f32, Tuning) {
    let mut tuning = *base;
    for (i, value) in point.iter().enumerate() {
        let change = value * SCALES[i] - parameters(&tuning)[i];
        adjust(&mut tuning, i, change);
    }
    let actual = parameters(&tuning);
    for i in 0..9 {
        point[i] = actual[i] / SCALES[i];
    }
    if !match_hover(&mut tuning, target) {
        return (1e12, tuning);
    }
    let score = loss(&tuning, target);
    (if score.is_finite() { score } else { 1e12 }, tuning)
}
fn simplex(base: Tuning, target: &Target) -> Tuning {
    let initial = parameters(&base);
    let point = core::array::from_fn(|i| initial[i] / SCALES[i]);
    let mut vertices = [point; 10];
    let mut scores = [0.0; 10];
    for i in 0..10 {
        if i > 0 {
            vertices[i][i - 1] += 1.0;
        }
        scores[i] = evaluate(&base, target, &mut vertices[i]).0;
    }
    for _ in 0..1500 {
        let mut order = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        order.sort_by(|&a, &b| scores[a].total_cmp(&scores[b]));
        let [best, ..] = order;
        let worst = order[9];
        if scores[worst] - scores[best] < 1e-10 {
            break;
        }
        let centroid: [f32; 9] = core::array::from_fn(|axis| {
            order[..9].iter().map(|&i| vertices[i][axis]).sum::<f32>() / 9.0
        });
        let mut reflected = core::array::from_fn(|i| 2.0 * centroid[i] - vertices[worst][i]);
        let reflection = evaluate(&base, target, &mut reflected).0;
        if reflection < scores[best] {
            let mut expanded =
                core::array::from_fn(|i| centroid[i] + 2.0 * (reflected[i] - centroid[i]));
            let expansion = evaluate(&base, target, &mut expanded).0;
            if expansion < reflection {
                vertices[worst] = expanded;
                scores[worst] = expansion;
            } else {
                vertices[worst] = reflected;
                scores[worst] = reflection;
            }
        } else if reflection < scores[order[8]] {
            vertices[worst] = reflected;
            scores[worst] = reflection;
        } else {
            let outside = reflection < scores[worst];
            let mut contracted = core::array::from_fn(|i| {
                centroid[i]
                    + 0.5
                        * (if outside {
                            reflected[i]
                        } else {
                            vertices[worst][i]
                        } - centroid[i])
            });
            let contraction = evaluate(&base, target, &mut contracted).0;
            if contraction < if outside { reflection } else { scores[worst] } {
                vertices[worst] = contracted;
                scores[worst] = contraction;
            } else {
                for &i in &order[1..] {
                    vertices[i] = core::array::from_fn(|axis| {
                        (vertices[i][axis] + vertices[best][axis]) * 0.5
                    });
                    scores[i] = evaluate(&base, target, &mut vertices[i]).0;
                }
            }
        }
    }
    let best = (0..10)
        .min_by(|&a, &b| scores[a].total_cmp(&scores[b]))
        .unwrap();
    evaluate(&base, target, &mut vertices[best]).1
}

fn report_target(t: &Target) {
    println!(
        "TARGET-HOLDOUT, {}, motor_ms={:.6}, sixty_climb={:.6}, sink2={:.6}, sink6={:.6}, flip_hover={:.6}, flip_full={:.6}, forward45={:.6}, vertical45={:.6}, cut_deceleration={:.6}, cut10={:.6}",
        t.name,
        t.motor_response * 1000.0,
        t.sixty_climb,
        t.sink2,
        t.sink6,
        t.flip_hover,
        t.flip_full,
        t.forward45,
        t.vertical45,
        t.cut_deceleration,
        t.cut10
    );
    println!(
        "TARGET, {}, hover={:.6}, climb={:.6}, fall={:.6}, forward={:.6}, vertical={:.6}, slide15={:.6}, slide6={:.6}, lift6={:.6}, lift15={:.6}, roll_ms={:.6}, yaw_ms={:.6}, brake10={:.6}, brake30={:.6}, slide_full15={:.6}, half_acceleration={:.6}, half_climb={:.6}, three_quarter_climb={:.6}",
        t.name,
        t.hover,
        t.climb,
        t.fall,
        t.forward,
        t.vertical,
        t.slide15,
        t.slide6,
        t.lift6,
        t.lift15,
        t.roll_response * 1000.0,
        t.yaw_response * 1000.0,
        t.brake10,
        t.brake30,
        t.slide_full15,
        t.half_acceleration,
        t.half_climb,
        t.three_quarter_climb
    );
}
fn report_holdout(label: &str, tuning: &Tuning, target: &Target) {
    let trim = hover(tuning);
    let v = flight(tuning, 0.75, 45.0, 14, 25.0);
    println!(
        "{label}-EXTRA, {}, motor_ms={:.6}, sixty_climb={:.6}, sink2={:.6}, sink6={:.6}, flip_hover={:.6}, flip_full={:.6}, forward45={:.6}, vertical45={:.6}, cut_deceleration={:.6}, cut10={:.6}",
        target.name,
        motor_response(tuning) * 1000.0,
        flight(tuning, 0.6, 0.0, 8, 0.0)[1],
        axial_sample(tuning, trim, -2.0),
        axial_sample(tuning, trim, -6.0),
        flip(tuning, trim),
        flip(tuning, 1.0),
        v[2],
        v[1],
        -axial_sample(tuning, 0.0, target.climb),
        -axial_sample(tuning, 0.0, 10.0)
    );
    println!(
        "{label}, {}, slide_full15={:.6}, half_acceleration={:.6}, half_climb={:.6}, three_quarter_climb={:.6}",
        target.name,
        slide(tuning, 1.0, 15.0),
        acceleration(tuning, 0.5, [0.0; 3])[1],
        flight(tuning, 0.5, 0.0, 8, 0.0)[1],
        flight(tuning, 0.75, 0.0, 8, 0.0)[1]
    );
}

#[test]
#[ignore = "reports/fits presets against pinned StickTime targets; run with --nocapture"]
fn drone_calibration_fit() {
    for target in &TARGETS {
        report_target(target);
        report("BEFORE", &preset(target.aircraft), target);
        let tuning = fit(target);
        report("AFTER", &tuning, target);
        report_holdout("HOLDOUT", &tuning, target);
        println!("TUNING, {}, {:?}", target.name, tuning);
    }
}

#[test]
#[ignore = "prints the actual preset measurements; run with --nocapture"]
fn drone_calibration_report() {
    for target in &TARGETS {
        report_target(target);
        let tuning = preset(target.aircraft);
        report("MEASURED", &tuning, target);
        report_holdout("MEASURED", &tuning, target);
    }
}

// Bounds are on observable reference behavior, not private coefficients. The
// 75 mm class cannot match climb and forward flow simultaneously with our
// current monotone axial force law; its wider bounds are documented explicitly.
fn relative(actual: f32, wanted: f32, tolerance: f32, name: &str, case: &str) {
    assert!(
        (actual / wanted - 1.0).abs() <= tolerance,
        "{name} {case}: actual {actual}, reference {wanted}, tolerance {tolerance}"
    );
}

#[test]
fn calibrated_presets_track_reference_flight_envelope() {
    for target in &TARGETS {
        let tuning = preset(target.aircraft);
        let trim = hover(&tuning);
        assert!((trim - target.hover).abs() < 0.001, "{} hover", target.name);
        let speed_tolerance = if target.aircraft == 5 { 0.12 } else { 0.05 };
        relative(
            flight(&tuning, 1.0, 0.0, 8, 0.0)[1],
            target.climb,
            speed_tolerance,
            target.name,
            "climb",
        );
        relative(
            -flight(&tuning, 0.0, 0.0, 10, 0.0)[1],
            target.fall,
            0.02,
            target.name,
            "idle fall",
        );
        let v = flight(&tuning, 1.0, target.pitch, 14, 25.0);
        relative(
            v[2],
            target.forward,
            speed_tolerance,
            target.name,
            "forward",
        );
        assert!(
            (v[1] - target.vertical).abs() < 0.15,
            "{} forward vertical drift",
            target.name
        );
        relative(
            slide(&tuning, trim, 15.0),
            target.slide15,
            0.05,
            target.name,
            "slide15",
        );
        relative(
            slide(&tuning, trim, 6.0),
            target.slide6,
            0.12,
            target.name,
            "slide6",
        );
        relative(
            slide(&tuning, 1.0, 15.0),
            target.slide_full15,
            0.1,
            target.name,
            "full-throttle slide",
        );
        relative(
            flight(&tuning, 0.5, 0.0, 8, 0.0)[1],
            target.half_climb,
            0.1,
            target.name,
            "half climb",
        );
        relative(
            flight(&tuning, 0.75, 0.0, 8, 0.0)[1],
            target.three_quarter_climb,
            0.12,
            target.name,
            "three-quarter climb",
        );
        relative(
            acceleration(&tuning, trim, [6.0, 0.0, 0.0])[1],
            target.lift6,
            0.005,
            target.name,
            "lift6",
        );
        relative(
            acceleration(&tuning, trim, [15.0, 0.0, 0.0])[1],
            target.lift15,
            0.005,
            target.name,
            "lift15",
        );
        assert!(
            (motor_response(&tuning) - target.motor_response).abs() < 0.0002,
            "{} motor response",
            target.name
        );
        assert!(
            (rate_response(&tuning, false) - target.roll_response).abs() < 0.0002,
            "{} roll response",
            target.name
        );
        assert!(
            (rate_response(&tuning, true) - target.yaw_response).abs() < 0.0002,
            "{} yaw response",
            target.name
        );
        relative(
            -axial_sample(&tuning, 0.0, target.climb),
            target.cut_deceleration,
            0.005,
            target.name,
            "punch-out cut",
        );
        // Untuned speed samples detect a broken drag curve away from the fit.
        relative(
            -acceleration(&tuning, trim, [10.0, 0.0, 0.0])[0],
            target.brake10,
            0.05,
            target.name,
            "brake10 holdout",
        );
        relative(
            -acceleration(&tuning, trim, [30.0, 0.0, 0.0])[0],
            target.brake30,
            0.15,
            target.name,
            "brake30 holdout",
        );
    }
}
