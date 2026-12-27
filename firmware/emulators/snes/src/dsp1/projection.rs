/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A camera above the ground, for the commands $02, $0A and $06.
//!
//! The camera looks at a **base point**, from a distance, along a line that has an azimuth (0 is
//! towards -y, and it grows clockwise on the map) and a zenith angle (0 is straight down). The
//! screen is at right angles to that line, at its own distance from the camera. A place on the
//! screen is `h` to the right and `v` down from where the line goes through it.
//!
//! The rest is geometry. With f = (sin a, -cos a) forward and r = (cos a, sin a) to the right on
//! the map, the zenith angle z, the screen's distance L, and the camera's height e:
//!
//! - The ray through (h, v) goes down by L cos z + v sin z, so it reaches the ground after
//!   t = e / (L cos z + v sin z) of itself. Where that is 0 is the horizon.
//! - It is then at c + h t r - v (t / cos z) f, where c is the point of the ground in the middle
//!   of the screen, e tan z in front of the camera.
//!
//! So the matrix of a line is (t r, -(t / cos z) f), around c. What the chip does when it looks
//! (nearly) at the horizon is not known: there the zenith angle's cosine is limited, and `Vof`, the
//! line that c is on, is always 0.

use crate::dsp1::math::{TRIG_BITS, round_shift, saturate, sin_cos};

/// Fraction bits of places and lengths.
const PLACE_BITS: u32 = 14;
/// Fraction bits of a ray's length `t`.
const RAY_BITS: u32 = 16;
/// Fraction bits of [`Projection::down`].
const DOWN_BITS: u32 = 20;
/// Fraction bits of the matrix and of an enlargement, as mode 7 has them.
const MATRIX_BITS: u32 = 8;
/// Longest ray: anything longer does not fit in the matrix.
const LONGEST: i64 = 1 << 31;
/// Farthest from the camera that the middle of the screen is.
const FARTHEST: i64 = 1 << (16 + PLACE_BITS);

/// `a * b`, where `b` is a sine or a cosine.
const fn times(a: i64, b: i64) -> i64 {
    round_shift(a * b, TRIG_BITS)
}

/// The camera, and what follows from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Projection {
    eye: [i64; 3],
    /// Sine and cosine of the azimuth, and of the zenith angle.
    azimuth: (i64, i64),
    zenith: (i64, i64),
    /// The screen's distance.
    screen: i64,
    /// -f / cos z.
    down: [i64; 2],
}

impl Projection {
    /// The base point, the camera's and the screen's distance, and the two angles.
    pub(crate) fn new(base: [i16; 3], camera: i16, screen: i16, azimuth: i16, zenith: i16) -> Self {
        let (sin_a, cos_a) = sin_cos(azimuth);
        let (sin_z, cos_z) = sin_cos(zenith);
        let cos_z = cos_z.max(1 << (TRIG_BITS - 8));
        let camera = i64::from(camera) << PLACE_BITS;
        let back = times(camera, sin_z);
        let [x, y, z] = base.map(|n| i64::from(n) << PLACE_BITS);
        Self {
            eye: [x - times(back, sin_a), y + times(back, cos_a), z + times(camera, cos_z)],
            azimuth: (sin_a, cos_a),
            zenith: (sin_z, cos_z),
            screen: screen.into(),
            down: [-(sin_a << DOWN_BITS) / cos_z, (cos_a << DOWN_BITS) / cos_z],
        }
    }

    /// What $02 gives: the line of the middle, the horizon's line, and the middle on the ground.
    pub(crate) fn outputs(&self) -> [i16; 4] {
        let ((sin_a, cos_a), (sin_z, cos_z)) = (self.azimuth, self.zenith);
        let horizon = if sin_z > 0 { saturate(-self.screen * cos_z / sin_z) } else { i16::MIN };
        let ahead = (self.eye[2] * sin_z / cos_z).clamp(-FARTHEST, FARTHEST);
        let place = |n| saturate(round_shift(n, PLACE_BITS));
        let x = place(self.eye[0] + times(ahead, sin_a));
        let y = place(self.eye[1] - times(ahead, cos_a));
        [0, horizon, x, y]
    }

    /// The matrix for line `v`. Above the horizon, it is as large as it can be.
    pub(crate) fn line(&self, v: i16) -> [i16; 4] {
        let ((sin_a, cos_a), (sin_z, cos_z)) = (self.azimuth, self.zenith);
        let falls = self.screen * cos_z + i64::from(v) * sin_z;
        let ray = if falls > 0 {
            ((self.eye[2] << (TRIG_BITS + RAY_BITS - PLACE_BITS)) / falls).clamp(-LONGEST, LONGEST)
        } else {
            LONGEST
        };
        let right = |n| saturate(round_shift(ray * n, RAY_BITS + TRIG_BITS - MATRIX_BITS));
        let down = |n| saturate(round_shift(ray * n, RAY_BITS + DOWN_BITS - MATRIX_BITS));
        [right(cos_a), down(self.down[0]), right(sin_a), down(self.down[1])]
    }

    /// Where a point is on the screen, and how much it is enlarged there. What is not in front of
    /// the camera is put below the screen, without a size.
    pub(crate) fn project(&self, point: [i16; 3]) -> [i16; 3] {
        let ((sin_a, cos_a), (sin_z, cos_z)) = (self.azimuth, self.zenith);
        let [x, y, z] = [0, 1, 2].map(|i| (i64::from(point[i]) << PLACE_BITS) - self.eye[i]);
        let right = times(x, cos_a) + times(y, sin_a);
        let forward = times(x, sin_a) - times(y, cos_a);
        let depth = times(forward, sin_z) - times(z, cos_z);
        if depth <= 0 {
            return [0, i16::MAX, 0];
        }
        let below = -times(forward, cos_z) - times(z, sin_z);
        let size = saturate((self.screen << (PLACE_BITS + MATRIX_BITS)) / depth);
        [saturate(self.screen * right / depth), saturate(self.screen * below / depth), size]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As in Super Mario Kart: 256 away, 73 degrees from straight down.
    fn kart(azimuth: i16) -> Projection {
        Projection::new([3808, 3024, 0], 256, 256, azimuth, 0x3400)
    }

    #[test]
    fn base_point_is_in_the_middle_at_its_own_size() {
        for azimuth in [0, 192, 0x4000, -0x3000, i16::MIN] {
            assert_eq!(kart(azimuth).project([3808, 3024, 0]), [0, 0, 256]);
            let [_, horizon, x, y] = kart(azimuth).outputs();
            assert!((x - 3808).abs() <= 1 && (y - 3024).abs() <= 1 && horizon == -77);
        }
    }

    #[test]
    fn a_line_shows_the_ground_that_projects_onto_it() {
        for azimuth in [0, 192, 0x1555, 0x4000, -0x3000, i16::MIN] {
            let camera = kart(azimuth);
            let [_, _, cx, cy] = camera.outputs();
            for (h, v) in [(-100, -40), (0, -20), (90, 10), (128, 40)] {
                let [a, b, c, d] = camera.line(v).map(i32::from);
                let at = |m: i32, n: i32| ((m * i32::from(h) + n * i32::from(v)) >> 8) as i16;
                let [sh, sv, _] = camera.project([cx + at(a, b), cy + at(c, d), 0]);
                // Places are whole numbers and their errors are enlarged.
                assert!((sh - h).abs() <= 3 && (sv - v).abs() <= 3, "{azimuth} {h} {v}: {sh} {sv}");
            }
        }
    }

    #[test]
    fn nothing_overflows() {
        let ends = [i16::MIN, -1, 0, 1, i16::MAX];
        for a in ends {
            for b in ends {
                for c in ends {
                    let camera = Projection::new([a, b, c], a, b, c, a);
                    camera.outputs();
                    camera.line(b);
                    camera.project([b, c, a]);
                    let camera = Projection::new([a, b, c], b, c, a, 0x3FFF);
                    camera.outputs();
                    camera.line(a);
                    camera.project([c, a, b]);
                }
            }
        }
    }
}
