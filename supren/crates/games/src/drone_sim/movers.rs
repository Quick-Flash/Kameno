/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Things that move on the world clock: trains, fans, doors. Each is a
//! small mesh posed every frame from its motion; box colliders make some
//! of them block the way, pushing the drone with their own velocity.
use super::renderer::IndexedPolygon;
use supren_no_panic::no_panic;

/// A moving mesh. Its vertices are meters from its origin: in its own
/// frame (forward -Z, up +Y) for a path, in world axes otherwise.
pub struct Mover {
    pub vertices: &'static [[f32; 3]],
    pub polygons: &'static [IndexedPolygon],
    /// Farthest any vertex or collider corner is from the origin, meters.
    pub radius: f32,
    pub motion: Motion,
    /// Seconds per loop, turn, swing, or there and back; negative runs it
    /// backwards.
    pub period: f32,
    /// Where in its period it is at clock 0, 0..1.
    pub phase: f32,
    pub colliders: &'static [Collider],
    /// Surface color for a moving water volume, otherwise ordinary scenery.
    pub water: Option<u16>,
}

pub enum Motion {
    /// Round a closed path at even speed, facing along it, upright.
    Path(&'static [[f32; 3]]),
    /// Along a railway, pitching each carriage to follow gradients.
    Rail(&'static [[f32; 3]]),
    /// From `from` to `to` and back, easing at each end.
    Slide { from: [f32; 3], to: [f32; 3] },
    /// Turning about the unit `axis` through `origin`.
    Spin { origin: [f32; 3], axis: [f32; 3] },
    /// Swinging `amplitude` radians either way about `axis` through `origin`.
    Swing {
        origin: [f32; 3],
        axis: [f32; 3],
        amplitude: f32,
    },
}

/// A box in the mover's frame: its center and half-size along each of
/// its three axes (the axes' lengths).
pub struct Collider {
    pub center: [f32; 3],
    pub axes: [[f32; 3]; 3],
}

/// Where a mover is: `point(local) = position + rotation * local`, the
/// rotation as rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: [f32; 3],
    pub rotation: [[f32; 3]; 3],
}

impl Pose {
    #[no_panic]
    pub fn point(&self, local: [f32; 3]) -> [f32; 3] {
        let turned = self.turn(local);
        [0, 1, 2].map(|k| self.position[k] + turned[k])
    }

    #[no_panic]
    pub fn turn(&self, local: [f32; 3]) -> [f32; 3] {
        self.rotation.map(|row| dot(row, local))
    }

    /// The inverse of `turn`.
    #[no_panic]
    fn unturn(&self, world: [f32; 3]) -> [f32; 3] {
        let r = &self.rotation;
        [0, 1, 2].map(|k| r[0][k] * world[0] + r[1][k] * world[1] + r[2][k] * world[2])
    }
}

impl Mover {
    /// Its pose `clock` seconds into the session.
    #[no_panic]
    pub fn pose(&self, clock: f32) -> Pose {
        // A negative period runs the motion backwards (turns the other way).
        let period = if self.period.abs() < 1e-3 {
            1e-3
        } else {
            self.period
        };
        let t = clock / period + self.phase;
        let t = t - supren_math::floor(t);
        match self.motion {
            Motion::Path(points) => along(points, t, false),
            Motion::Rail(points) => along(points, t, true),
            Motion::Slide { from, to } => {
                let s = 0.5 - 0.5 * supren_math::cos(t * core::f32::consts::TAU);
                Pose {
                    position: [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * s),
                    rotation: IDENTITY,
                }
            }
            Motion::Spin { origin, axis } => Pose {
                position: origin,
                rotation: about(axis, t * core::f32::consts::TAU),
            },
            Motion::Swing {
                origin,
                axis,
                amplitude,
            } => Pose {
                position: origin,
                rotation: about(
                    axis,
                    amplitude * supren_math::sin(t * core::f32::consts::TAU),
                ),
            },
        }
    }

    /// Signed depth under a water surface, within its horizontal bounds.
    #[no_panic]
    pub fn water_depth(&self, clock: f32, position: [f32; 3]) -> Option<f32> {
        self.water?;
        let collider = self.colliders.first()?;
        let pose = self.pose(clock);
        let local = pose.unturn(sub(position, pose.position));
        let offset = sub(local, collider.center);
        if ![0, 2].into_iter().all(|axis| {
            let half = collider.axes[axis];
            dot(offset, half).abs() <= dot(half, half)
        }) {
            return None;
        }
        let half = collider.axes[1];
        let length = supren_math::sqrt(dot(half, half)).max(1e-9);
        Some(length - dot(offset, half) / length)
    }

    /// Pushes a sphere of `radius` at `position` out of this mover's
    /// colliders as they stand at `clock`. A collider moving into the
    /// sphere takes it along: `velocity` loses any part toward the box
    /// faster than the box moves. Returns whether it touched.
    #[no_panic]
    pub fn push(
        &self,
        clock: f32,
        dt: f32,
        radius: f32,
        position: &mut [f32; 3],
        velocity: &mut [f32; 3],
    ) -> bool {
        if self.colliders.is_empty() {
            return false;
        }
        let now = self.pose(clock);
        let reach = self.radius + radius;
        let offset = sub(*position, now.position);
        if dot(offset, offset) > reach * reach {
            return false;
        }
        let before = self.pose(clock - dt);
        let mut touched = false;
        for collider in self.colliders {
            let local = now.unturn(sub(*position, now.position));
            let Some(closest) = closest_in_box(collider, local) else {
                // Center inside the box: out through the nearest face.
                if let Some((normal, depth)) = nearest_face(collider, local) {
                    let push = now.turn(normal);
                    *position = [0, 1, 2].map(|k| position[k] + push[k] * (depth + radius));
                    carry(velocity, push, &now, &before, dt, local);
                    touched = true;
                }
                continue;
            };
            let gap = sub(local, closest);
            let distance = supren_math::sqrt(dot(gap, gap));
            if distance >= radius || distance < 1e-6 {
                continue;
            }
            let normal = now.turn(gap.map(|v| v / distance));
            *position = [0, 1, 2].map(|k| position[k] + normal[k] * (radius - distance));
            carry(velocity, normal, &now, &before, dt, closest);
            touched = true;
        }
        touched
    }
}

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Removes the part of `velocity` into the surface (along `-normal`)
/// beyond the surface's own speed there, so a box moving into the drone
/// shoves it.
#[no_panic]
fn carry(
    velocity: &mut [f32; 3],
    normal: [f32; 3],
    now: &Pose,
    before: &Pose,
    dt: f32,
    local: [f32; 3],
) {
    let (a, b) = (before.point(local), now.point(local));
    let surface = [0, 1, 2].map(|k| (b[k] - a[k]) / dt.max(1e-6));
    let into = dot(sub(*velocity, surface), normal);
    if into < 0.0 {
        *velocity = [0, 1, 2].map(|k| velocity[k] - normal[k] * into);
    }
}

/// The point of `collider` nearest `local`, or `None` when `local` is
/// inside it.
#[no_panic]
fn closest_in_box(collider: &Collider, local: [f32; 3]) -> Option<[f32; 3]> {
    let offset = sub(local, collider.center);
    let mut closest = collider.center;
    let mut inside = true;
    for axis in collider.axes {
        let length2 = dot(axis, axis).max(1e-9);
        let u = dot(offset, axis) / length2;
        let clamped = u.clamp(-1.0, 1.0);
        inside &= u == clamped;
        closest = [0, 1, 2].map(|k| closest[k] + axis[k] * clamped);
    }
    (!inside).then_some(closest)
}

/// For `local` inside `collider`: the unit way out through the nearest
/// face and how far that face is.
#[no_panic]
fn nearest_face(collider: &Collider, local: [f32; 3]) -> Option<([f32; 3], f32)> {
    let offset = sub(local, collider.center);
    let mut best: Option<([f32; 3], f32)> = None;
    for axis in collider.axes {
        let length = supren_math::sqrt(dot(axis, axis));
        if length < 1e-6 {
            continue;
        }
        let unit = axis.map(|v| v / length);
        let u = dot(offset, unit);
        let (normal, depth) = if u >= 0.0 {
            (unit, length - u)
        } else {
            (unit.map(|v| -v), length + u)
        };
        if best.is_none_or(|(_, d)| depth < d) {
            best = Some((normal, depth));
        }
    }
    best
}

/// Pose `t` (0..1) of the way round a closed path, by distance, facing
/// along it (local -Z forward), upright.
#[no_panic]
fn along(points: &'static [[f32; 3]], t: f32, pitch: bool) -> Pose {
    let segment = |k: usize| {
        let a = points.get(k).copied().unwrap_or_default();
        let b = points
            .get((k + 1) % points.len().max(1))
            .copied()
            .unwrap_or_default();
        (a, b, length(sub(b, a)))
    };
    let total: f32 = (0..points.len()).map(|k| segment(k).2).sum();
    let mut left = t * total;
    for k in 0..points.len() {
        let (a, b, length) = segment(k);
        if left <= length || k + 1 == points.len() {
            let u = (left / length.max(1e-6)).clamp(0.0, 1.0);
            let position = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * u);
            return Pose {
                position,
                rotation: facing(sub(b, a), pitch),
            };
        }
        left -= length;
    }
    Pose {
        position: points.first().copied().unwrap_or_default(),
        rotation: IDENTITY,
    }
}

/// Rotation turning local -Z toward the path; columns right, up, back.
/// Ordinary paths stay upright; rail cars follow the track's gradient.
#[no_panic]
fn facing(direction: [f32; 3], pitch: bool) -> [[f32; 3]; 3] {
    let flat = supren_math::sqrt(direction[0] * direction[0] + direction[2] * direction[2]);
    if flat < 1e-6 {
        return IDENTITY;
    }
    let (hx, hz) = (direction[0] / flat, direction[2] / flat);
    let (fy, horizontal) = if pitch {
        let length = supren_math::sqrt(flat * flat + direction[1] * direction[1]);
        (direction[1] / length, flat / length)
    } else {
        (0.0, 1.0)
    };
    [
        [-hz, -hx * fy, -hx * horizontal],
        [0.0, horizontal, -fy],
        [hx, -hz * fy, -hz * horizontal],
    ]
}

/// Rotation by `angle` radians about the unit `axis` (Rodrigues), as rows.
#[no_panic]
fn about(axis: [f32; 3], angle: f32) -> [[f32; 3]; 3] {
    let (s, c) = supren_math::sincos(angle);
    let [x, y, z] = axis;
    let t = 1.0 - c;
    [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
    ]
}

#[no_panic]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[no_panic]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[no_panic]
fn length(a: [f32; 3]) -> f32 {
    supren_math::sqrt(dot(a, a))
}

#[cfg(test)]
mod tests {
    use super::*;

    static DOOR_BOX: [Collider; 1] = [Collider {
        center: [0.0, 2.0, 0.0],
        axes: [[2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 0.25]],
    }];
    /// A door sliding 6 m along +X and back every 4 s.
    static DOOR: Mover = Mover {
        vertices: &[],
        polygons: &[],
        radius: 3.0,
        motion: Motion::Slide {
            from: [0.0, 0.0, 0.0],
            to: [6.0, 0.0, 0.0],
        },
        period: 4.0,
        phase: 0.0,
        colliders: &DOOR_BOX,
        water: None,
    };

    #[test]
    fn motions_pose_on_the_clock() {
        assert_eq!(DOOR.pose(0.0).position, [0.0, 0.0, 0.0]);
        let half = DOOR.pose(2.0).position;
        assert!((half[0] - 6.0).abs() < 1e-4, "{half:?}");
        static LOOP: [[f32; 3]; 4] = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 0.0, -10.0],
            [0.0, 0.0, -10.0],
        ];
        let train = Mover {
            motion: Motion::Path(&LOOP),
            period: 4.0,
            ..DOOR
        };
        // A quarter of the way round: the second corner, heading -Z.
        let pose = train.pose(1.0);
        assert!((pose.position[0] - 10.0).abs() < 1e-4 && pose.position[2].abs() < 1e-4);
        let forward = pose.turn([0.0, 0.0, -1.0]);
        assert!((forward[0] - 1.0).abs() < 1e-4, "{forward:?}");
        let mid = train.pose(1.5);
        let forward = mid.turn([0.0, 0.0, -1.0]);
        assert!((forward[2] + 1.0).abs() < 1e-4, "{forward:?}");
        let fan = Mover {
            motion: Motion::Spin {
                origin: [0.0, 5.0, 0.0],
                axis: [0.0, 0.0, 1.0],
            },
            ..DOOR
        };
        let quarter = fan.pose(1.0).turn([1.0, 0.0, 0.0]);
        assert!((quarter[1] - 1.0).abs() < 1e-4, "{quarter:?}");
    }

    #[test]
    fn rail_cars_follow_slopes_without_tilting_ordinary_paths() {
        static GRADE: [[f32; 3]; 3] = [[0., 0., 0.], [0., 6., -8.], [10., 6., -8.]];
        let rail = Mover {
            motion: Motion::Rail(&GRADE),
            ..DOOR
        };
        let pose = rail.pose(0.);
        let forward = pose.turn([0., 0., -1.]);
        assert!((forward[1] - 0.6).abs() < 1e-5 && (forward[2] + 0.8).abs() < 1e-5);
        let up = pose.turn([0., 1., 0.]);
        assert!((dot(up, forward)).abs() < 1e-5);
        assert!((length(up) - 1.).abs() < 1e-5);
        let ordinary = Mover {
            motion: Motion::Path(&GRADE),
            ..DOOR
        };
        assert_eq!(ordinary.pose(0.).turn([0., 1., 0.]), [0., 1., 0.]);
    }

    #[test]
    fn colliders_block_and_shove() {
        // Hovering still in the door's way as it slides past: shoved out
        // in front of its face, no faster than it pushes.
        let mut position = [1.0, 2.0, 0.4];
        let mut velocity = [0.0, 0.0, -3.0];
        assert!(DOOR.push(0.5, 1.0 / 120.0, 0.3, &mut position, &mut velocity));
        assert!((position[2] - 0.55).abs() < 1e-4, "{position:?}");
        assert!(velocity[2].abs() < 1e-4, "{velocity:?}");
        // Far beside it: untouched.
        let mut away = [20.0, 2.0, 0.0];
        assert!(!DOOR.push(0.5, 1.0 / 120.0, 0.3, &mut away, &mut [0.0; 3]));
        // Inside it: out through the nearest face.
        let mut inside = [0.0, 2.0, 0.1];
        DOOR.push(0.0, 1.0 / 120.0, 0.3, &mut inside, &mut [0.0; 3]);
        assert!((inside[2] - 0.55).abs() < 1e-4, "{inside:?}");
    }
}
