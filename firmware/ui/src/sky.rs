/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Pictures of the weather, about 100 x 90 pixels. They have no
//! edge of their own: the stamp puts a soft shadow under them (`clock`).

use kameno_math::sqrt;

use crate::weather::Sky;
use crate::{Canvas, Color, rgb};

/// The colour at the top of a shape, and at its bottom.
type Shade = (Color, Color);

const SUN: Shade = (rgb(255, 222, 84), rgb(255, 158, 28));
const MOON: Shade = (rgb(255, 244, 206), rgb(236, 204, 124));
const WHITE: Shade = (rgb(255, 255, 255), rgb(206, 219, 236));
const GREY: Shade = (rgb(196, 205, 219), rgb(134, 147, 170));
const BACK: Shade = (rgb(168, 180, 200), rgb(140, 154, 178));
const DROP: Shade = (rgb(130, 208, 255), rgb(48, 142, 240));
const BOLT: Shade = (rgb(255, 226, 92), rgb(255, 172, 32));
const FLAKE: Shade = (rgb(255, 255, 255), rgb(226, 240, 255));

type Point = (f32, f32);

/// Distance from `p` to the line from `a` to `b`.
fn line(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (px, py) = (p.0 - a.0, p.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { ((px * dx + py * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    let (x, y) = (px - t * dx, py - t * dy);
    sqrt(x * x + y * y)
}

/// Fill the shape around (cx, cy) whose edge is `distance` away from a
/// point (less than 0 inside), shaded between `top` and `bottom` of it.
fn shape(c: &mut Canvas<'_>, cx: i32, cy: i32, shade: Shade, (top, bottom): (f32, f32), distance: impl Fn(Point) -> f32) {
    let (xs, ys) = c.bounds(cx - 56, cx + 56, cy - 56, cy + 56);
    for y in ys {
        let down = (((y - cy) as f32 - top) / (bottom - top)).clamp(0.0, 1.0);
        let color = crate::mix(shade.0, shade.1, (down * 255.0) as u32);
        for x in xs.clone() {
            let d = distance(((x - cx) as f32, (y - cy) as f32));
            let cover = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u32;
            if cover > 0 {
                c.put(x, y, color, cover);
            }
        }
    }
}

/// The sun at `at`, its disc `r` wide.
fn sun(c: &mut Canvas<'_>, cx: i32, cy: i32, at: Point, r: f32) {
    /// Directions of the rays.
    const RAYS: [Point; 8] = [(1.0, 0.0), (0.707, 0.707), (0.0, 1.0), (-0.707, 0.707), (-1.0, 0.0), (-0.707, -0.707), (0.0, -1.0), (0.707, -0.707)];
    shape(c, cx, cy, SUN, (at.1 - r * 1.2, at.1 + r * 1.2), |p| {
        let p = (p.0 - at.0, p.1 - at.1);
        let disc = line(p, (0.0, 0.0), (0.0, 0.0)) - r;
        let (from, to) = (r * 1.45, r * 1.85);
        RAYS.iter().fold(disc, |d, ray| d.min(line(p, (ray.0 * from, ray.1 * from), (ray.0 * to, ray.1 * to)) - r * 0.14))
    });
}

/// A crescent.
fn moon(c: &mut Canvas<'_>, cx: i32, cy: i32, at: Point, r: f32) {
    shape(c, cx, cy, MOON, (at.1 - r, at.1 + r), |p| {
        let full = line(p, at, at) - r;
        let shade = (at.0 + r * 0.5, at.1 - r * 0.35);
        full.max(r * 0.85 - line(p, shade, shade))
    });
}

/// A cloud 84 wide and 52 high, its middle `dx`, `dy` from the centre.
fn cloud(c: &mut Canvas<'_>, cx: i32, cy: i32, (dx, dy): Point, shade: Shade) {
    shape(c, cx, cy, shade, (dy - 24.0, dy + 26.0), |p| {
        let p = (p.0 - dx, p.1 - dy);
        let base = line(p, (-27.0, 11.0), (27.0, 11.0)) - 15.0;
        let left = line(p, (-15.0, -1.0), (-15.0, -1.0)) - 16.0;
        let top = line(p, (7.0, -6.0), (7.0, -6.0)) - 21.0;
        base.min(left).min(top)
    });
}

/// Slanting drops `length` long under the cloud.
fn drops(c: &mut Canvas<'_>, cx: i32, cy: i32, xs: &[f32], length: f32) {
    shape(c, cx, cy, DROP, (24.0, 26.0 + length), |p| xs.iter().fold(f32::MAX, |d, &x| d.min(line(p, (x, 25.0), (x - length * 0.4, 25.0 + length)) - 2.6)));
}

/// Six-pointed snowflakes.
fn flakes(c: &mut Canvas<'_>, cx: i32, cy: i32, at: &[Point]) {
    const ARMS: [Point; 3] = [(0.0, 7.5), (6.5, 3.75), (6.5, -3.75)];
    shape(c, cx, cy, FLAKE, (20.0, 50.0), |p| {
        at.iter().fold(f32::MAX, |d, a| {
            let p = (p.0 - a.0, p.1 - a.1);
            ARMS.iter().fold(d, |d, arm| d.min(line(p, (-arm.0, -arm.1), *arm) - 1.3))
        })
    });
}

/// Draw the sky centred on (cx, cy).
pub fn draw(c: &mut Canvas<'_>, cx: i32, cy: i32, sky: Sky) {
    const HIGH: Point = (0.0, -12.0);
    match sky {
        Sky::Sunny => sun(c, cx, cy, (0.0, 0.0), 23.0),
        Sky::ClearNight => moon(c, cx, cy, (0.0, 0.0), 34.0),
        Sky::PartlyCloudy => {
            sun(c, cx, cy, (17.0, -14.0), 17.0);
            cloud(c, cx, cy, (-6.0, 12.0), WHITE);
        }
        Sky::PartlyCloudyNight => {
            moon(c, cx, cy, (20.0, -16.0), 23.0);
            cloud(c, cx, cy, (-6.0, 12.0), WHITE);
        }
        Sky::Cloudy => {
            cloud(c, cx, cy, (12.0, -13.0), BACK);
            cloud(c, cx, cy, (-7.0, 8.0), WHITE);
        }
        Sky::Fog => {
            cloud(c, cx, cy, HIGH, GREY);
            shape(c, cx, cy, FLAKE, (24.0, 40.0), |p| line(p, (-34.0, 25.0), (22.0, 25.0)).min(line(p, (-20.0, 37.0), (36.0, 37.0))) - 2.8);
        }
        Sky::Drizzle => {
            cloud(c, cx, cy, HIGH, WHITE);
            drops(c, cx, cy, &[-16.0, 4.0, 24.0], 7.0);
        }
        Sky::Rain => {
            cloud(c, cx, cy, HIGH, GREY);
            drops(c, cx, cy, &[-20.0, -4.0, 12.0, 28.0], 16.0);
        }
        Sky::FreezingRain => {
            cloud(c, cx, cy, HIGH, GREY);
            drops(c, cx, cy, &[-18.0, 14.0], 16.0);
            flakes(c, cx, cy, &[(-4.0, 36.0), (28.0, 36.0)]);
        }
        Sky::Snow => {
            cloud(c, cx, cy, HIGH, WHITE);
            flakes(c, cx, cy, &[(-24.0, 30.0), (0.0, 38.0), (24.0, 30.0)]);
        }
        Sky::Thunderstorm => {
            cloud(c, cx, cy, HIGH, GREY);
            // Two strokes and the step between them.
            shape(c, cx, cy, BOLT, (6.0, 44.0), |p| {
                line(p, (6.0, 8.0), (-5.0, 25.0)).min(line(p, (-5.0, 25.0), (7.0, 25.0))).min(line(p, (7.0, 25.0), (-4.0, 42.0))) - 3.2
            });
        }
    }
}
