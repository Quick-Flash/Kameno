/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Measures how accurate each `f32` function really is, against `libm`'s
//! `f64` functions as ground truth (an `f64` result rounded to `f32` is the
//! best an `f32` function can return).
//!
//! `cargo test -p kameno-math accuracy_report -- --nocapture` prints one table.
//! To compare a new implementation, add one `("name", &func)` entry to the
//! matching list in [`report`]; the plain tests below pin the numbers so a
//! regression fails.

use crate::{acos, asin, atan2, cos, cos_fast, exp, exp2, sin, sin_fast, sincos};
use std::boxed::Box;
use std::println;
use std::vec::Vec;

/// Position of an `f32` on one monotonic integer scale, so the distance
/// between two floats is their number of representable steps (ulps).
fn ordered(x: f32) -> i64 {
    let bits = x.to_bits() as i32;
    i64::from(if bits < 0 { i32::MIN - bits } else { bits })
}

fn ulps(a: f32, b: f32) -> u64 {
    ordered(a).abs_diff(ordered(b))
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub samples: u32,
    pub max_abs: f64,
    pub max_abs_at: f32,
    pub max_ulp: u64,
    pub max_ulp_at: f32,
    pub rms: f64,
}

/// Error of `f` against `truth` at each `x` the iterator yields. Points where
/// the truth is not finite (poles, domain errors) are skipped.
fn measure(
    xs: impl Iterator<Item = f32>,
    f: &dyn Fn(f32) -> f32,
    truth: &dyn Fn(f64) -> f64,
) -> Stats {
    let mut s = Stats::default();
    let mut sum_sq = 0.0f64;
    for x in xs {
        let want = truth(f64::from(x));
        if !want.is_finite() || want.abs() > 1e30 {
            continue;
        }
        let got = f(x);
        let abs = (f64::from(got) - want).abs();
        // Ulps only mean something away from zero crossings and for true
        // values; near zero a tiny absolute error is thousands of ulps.
        let ulp = if want.abs() >= 0.25 {
            ulps(got, want as f32)
        } else {
            0
        };
        s.samples += 1;
        sum_sq += abs * abs;
        if abs > s.max_abs {
            (s.max_abs, s.max_abs_at) = (abs, x);
        }
        if ulp > s.max_ulp {
            (s.max_ulp, s.max_ulp_at) = (ulp, x);
        }
    }
    s.rms = (sum_sq / f64::from(s.samples.max(1))).sqrt();
    s
}

fn linear(lo: f32, hi: f32, count: u32) -> impl Iterator<Item = f32> {
    (0..=count).map(move |n| lo + (hi - lo) * n as f32 / count as f32)
}

const N: u32 = 400_000;
const PI: f32 = core::f32::consts::PI;
const QUARTER_PI: f32 = core::f32::consts::FRAC_PI_4;

struct Row {
    group: &'static str,
    name: &'static str,
    range: &'static str,
    stats: Stats,
}

/// One implementation under test.
type Candidate<'a> = (&'static str, &'a dyn Fn(f32) -> f32);

type Points = Box<dyn Iterator<Item = f32>>;

/// Measures every candidate over `xs()` against `truth`.
fn group(
    rows: &mut Vec<Row>,
    group: &'static str,
    range: &'static str,
    xs: impl Fn() -> Points,
    truth: &dyn Fn(f64) -> f64,
    candidates: &[Candidate],
) {
    for &(name, f) in candidates {
        rows.push(Row {
            group,
            name,
            range,
            stats: measure(xs(), f, truth),
        });
    }
}

/// Relative error `f(x) / truth(x) - 1`, for functions whose output spans many
/// magnitudes. Wrapped as a candidate so it reports like the others.
fn relative(f: fn(f32) -> f32, truth: fn(f64) -> f64) -> impl Fn(f32) -> f32 {
    move |x| f(x) / (truth(f64::from(x)) as f32) - 1.0
}

fn report() -> Vec<Row> {
    let mut rows = Vec::new();
    let turn = || -> Points { Box::new(linear(-PI, PI, N)) };
    let wide = || -> Points { Box::new(linear(-100.0, 100.0, N)) };
    let near = || -> Points { Box::new(linear(-QUARTER_PI, QUARTER_PI, N)) };
    let unit = || -> Points { Box::new(linear(-1.0, 1.0, N)) };

    group(
        &mut rows,
        "sin",
        "[-pi, pi]",
        turn,
        &f64::sin,
        &[("libm::sinf", &libm::sinf), ("sin", &sin)],
    );
    group(
        &mut rows,
        "cos",
        "[-pi, pi]",
        turn,
        &f64::cos,
        &[("libm::cosf", &libm::cosf), ("cos", &cos)],
    );
    group(
        &mut rows,
        "sin",
        "[-100, 100]",
        wide,
        &f64::sin,
        &[("libm::sinf", &libm::sinf), ("sin", &sin)],
    );
    group(
        &mut rows,
        "cos",
        "[-100, 100]",
        wide,
        &f64::cos,
        &[("libm::cosf", &libm::cosf), ("cos", &cos)],
    );
    group(
        &mut rows,
        "sin",
        "[-pi/4, pi/4]",
        near,
        &f64::sin,
        &[("libm::sinf", &libm::sinf), ("sin_fast", &sin_fast)],
    );
    group(
        &mut rows,
        "cos",
        "[-pi/4, pi/4]",
        near,
        &f64::cos,
        &[("libm::cosf", &libm::cosf), ("cos_fast", &cos_fast)],
    );
    group(
        &mut rows,
        "asin",
        "[-1, 1]",
        unit,
        &f64::asin,
        &[("libm::asinf", &libm::asinf), ("asin", &asin)],
    );
    group(
        &mut rows,
        "acos",
        "[-1, 1]",
        unit,
        &f64::acos,
        &[("libm::acosf", &libm::acosf), ("acos", &acos)],
    );

    // atan2 is swept around the circle: the argument is the angle, and each
    // candidate is handed (sin, cos) of it.
    let atan2_of = |f: fn(f32, f32) -> f32| move |a: f32| f(libm::sinf(a), libm::cosf(a));
    let (libm_atan2, ours) = (atan2_of(libm::atan2f), atan2_of(atan2));
    group(
        &mut rows,
        "atan2",
        "angle in [-pi, pi]",
        turn,
        &|a: f64| f64::atan2(a.sin(), a.cos()),
        &[("libm::atan2f", &libm_atan2), ("atan2", &ours)],
    );

    // exp, exp2: relative error (the result spans many magnitudes).
    let exps = || -> Points { Box::new(linear(-20.0, 20.0, N)) };
    let (libm_exp, our_exp) = (relative(libm::expf, f64::exp), relative(exp, f64::exp));
    group(
        &mut rows,
        "exp",
        "[-20, 20] (rel)",
        exps,
        &|_| 0.0,
        &[("libm::expf", &libm_exp), ("exp", &our_exp)],
    );
    let (libm_exp2, our_exp2) = (relative(libm::exp2f, f64::exp2), relative(exp2, f64::exp2));
    group(
        &mut rows,
        "exp2",
        "[-20, 20] (rel)",
        exps,
        &|_| 0.0,
        &[("libm::exp2f", &libm_exp2), ("exp2", &our_exp2)],
    );
    rows
}

fn print_table(rows: &[Row]) {
    println!(
        "{:<6} {:<15} {:<20} {:>11} {:>11} {:>8} {:>13}",
        "func", "impl", "range", "max abs", "rms", "max ulp", "worst x"
    );
    for r in rows {
        println!(
            "{:<6} {:<15} {:<20} {:>11.3e} {:>11.3e} {:>8} {:>13.6}",
            r.group,
            r.name,
            r.range,
            r.stats.max_abs,
            r.stats.rms,
            r.stats.max_ulp,
            r.stats.max_abs_at
        );
    }
}

/// Run with `-- --nocapture` to see the table.
#[test]
fn accuracy_report() {
    print_table(&report());
}

fn find<'a>(rows: &'a [Row], name: &str, range: &str) -> &'a Stats {
    &rows
        .iter()
        .find(|r| r.name == name && r.range == range)
        .unwrap_or_else(|| panic!("no row {name} {range}"))
        .stats
}

#[test]
fn accuracy_is_within_the_documented_limits() {
    let rows = report();
    let max_abs = |name: &str, range: &str| find(&rows, name, range).max_abs;
    // libm itself is the yardstick: within 1 ulp of the rounded true value.
    assert!(find(&rows, "libm::sinf", "[-100, 100]").max_ulp <= 1);
    // sin/cos: >20 bits on one turn, but the argument reduction (`rad * 2/pi`
    // in f32) loses a bit per doubling of |rad|: 7e-6 at 100 rad.
    assert!(max_abs("sin", "[-pi, pi]") < 1e-6);
    assert!(max_abs("cos", "[-pi, pi]") < 1e-6);
    assert!(max_abs("sin", "[-100, 100]") < 1e-5);
    assert!(max_abs("cos", "[-100, 100]") < 1e-5);
    // *_fast: 24 bits on [-pi/4, pi/4].
    assert!(max_abs("sin_fast", "[-pi/4, pi/4]") < 1e-7);
    assert!(max_abs("cos_fast", "[-pi/4, pi/4]") < 1.5e-7);
    assert!(max_abs("asin", "[-1, 1]") < 1e-4);
    assert!(max_abs("acos", "[-1, 1]") < 1e-4);
    assert!(max_abs("atan2", "angle in [-pi, pi]") < 6e-7);
    assert!(max_abs("exp", "[-20, 20] (rel)") < 1.5e-5);
    assert!(max_abs("exp2", "[-20, 20] (rel)") < 1.5e-5);
}

#[test]
fn approximations_behave_at_the_edges() {
    assert_eq!(sin(0.0), 0.0);
    assert_eq!(cos(0.0), 1.0);
    // Not exactly 0: the rational function's constant term (3.1e-7) shows at r = 0.
    assert!(atan2(0.0, 0.0).abs() < 4e-7);
    assert!(atan2(0.0, 1.0).abs() < 4e-7);
    assert!((atan2(1.0, 0.0) - core::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert!((atan2(0.0, -1.0) - core::f32::consts::PI).abs() < 1e-6);
    // Like the C code, `y < 0` is false for -0.0, so the branch cut gives +pi (libm gives -pi).
    assert!((atan2(-0.0, -1.0) - core::f32::consts::PI).abs() < 1e-6);
    assert!(exp(-200.0) < 1e-30);
    assert!((exp2(0.0) - 1.0).abs() < 1e-5);
    assert!(exp2(-200.0) < 1e-30);
    // The clamp keeps a value that drifted just past 1 from becoming NaN.
    assert!(acos(1.000_001).abs() < 1e-3);
    // The quadrant logic: every octant boundary agrees with libm.
    for n in -64..=64 {
        let rad = n as f32 * core::f32::consts::FRAC_PI_4;
        let (s, c) = sincos(rad);
        assert!((s - libm::sinf(rad)).abs() < 1e-5, "sin {n}/4 pi");
        assert!((c - libm::cosf(rad)).abs() < 1e-5, "cos {n}/4 pi");
    }
}
