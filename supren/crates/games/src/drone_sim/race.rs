/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Timed laps through a world's gates, in order, for as long as the pilot
//! keeps flying. The clock starts when the drone crosses the start gate;
//! each later crossing after every other gate finishes a lap and starts
//! the next. Missing a gate just means flying back to it. Tracks the best
//! lap and the best three laps in a row, the way FPV leaderboards rank.
use super::collide::RADIUS;
use super::world::Gate;
use supren_no_panic::no_panic;

/// Laps in a row for the consecutive-laps time.
pub const STREAK: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Race {
    /// Gate to fly through next; 0 is the start line.
    pub next: usize,
    /// Seconds into the session when the current lap began.
    pub lap_start: Option<f32>,
    /// Laps finished since the start line was first crossed.
    pub laps: u32,
    /// The lap just finished, for the banner.
    pub last: Option<Lap>,
    /// Best lap and best `STREAK` laps in a row since picking the world.
    pub best: Option<f32>,
    pub best_streak: Option<f32>,
    /// Latest lap times, newest first; `laps` says how many are real.
    recent: [f32; STREAK],
}

/// A finished lap.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lap {
    pub time: f32,
    /// Seconds into the session when it finished.
    pub at: f32,
    /// Against the best lap before it; `None` on the first.
    pub delta: Option<f32>,
    /// The last `STREAK` laps together, once there are that many.
    pub streak: Option<f32>,
    /// Places on the world's records (0 is first), set by the caller.
    pub rank: Option<usize>,
    pub streak_rank: Option<usize>,
}

impl Race {
    /// Back to the start line, keeping the bests.
    #[no_panic]
    pub fn restart(&mut self) {
        *self = Self {
            best: self.best,
            best_streak: self.best_streak,
            ..Self::default()
        };
    }

    /// Current lap time so far.
    #[no_panic]
    pub fn elapsed(&self, now: f32) -> f32 {
        self.lap_start.map_or(0.0, |start| (now - start).max(0.0))
    }

    /// One frame of flight from `from` to `to`, between times `t0` and
    /// `t1` seconds. Crossing the next gate advances the race; finishing a
    /// lap returns it.
    #[no_panic]
    pub fn advance(
        &mut self,
        gates: &[Gate],
        from: [f32; 3],
        to: [f32; 3],
        t0: f32,
        t1: f32,
    ) -> Option<Lap> {
        let gate = gates.get(self.next)?;
        let fraction = crossing(gate, from, to)?;
        let time = t0 + (t1 - t0) * fraction;
        let crossed = self.next;
        // After the last gate, back to the start line.
        self.next = if crossed + 1 < gates.len() {
            crossed + 1
        } else {
            0
        };
        if crossed != 0 {
            return None;
        }
        let lap = time - self.lap_start.replace(time)?;
        self.recent.rotate_right(1);
        self.recent[0] = lap;
        self.laps += 1;
        let streak = (self.laps as usize >= STREAK).then(|| self.recent.iter().sum::<f32>());
        let finished = Lap {
            time: lap,
            at: time,
            delta: self.best.map(|best| lap - best),
            streak,
            rank: None,
            streak_rank: None,
        };
        self.best = Some(self.best.map_or(lap, |best| best.min(lap)));
        if let Some(streak) = streak {
            self.best_streak = Some(self.best_streak.map_or(streak, |best| best.min(streak)));
        }
        self.last = Some(finished);
        Some(finished)
    }
}

/// Where along `from -> to` the drone crosses `gate`'s opening forward, as
/// a fraction; `None` if it does not. The drone's radius counts as inside.
#[no_panic]
pub fn crossing(gate: &Gate, from: [f32; 3], to: [f32; 3]) -> Option<f32> {
    let before = dot(sub(from, gate.center), gate.through);
    let after = dot(sub(to, gate.center), gate.through);
    if !(before < 0.0 && after >= 0.0) {
        return None;
    }
    let fraction = before / (before - after);
    let hit = sub(
        [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * fraction),
        gate.center,
    );
    let within = |half: [f32; 3]| {
        let length = supren_math::sqrt(dot(half, half));
        length > 0.0 && dot(hit, half).abs() / length <= length + RADIUS
    };
    (within(gate.across) && within(gate.up)).then_some(fraction)
}

#[no_panic]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[no_panic]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[cfg(test)]
mod tests {
    use super::*;

    const GATES: [Gate; 3] = [
        gate([0.0, 2.0, 0.0]),
        gate([0.0, 2.0, -20.0]),
        gate([0.0, 2.0, -40.0]),
    ];

    /// 4 m wide, 3 m tall, flown through toward -Z.
    const fn gate(center: [f32; 3]) -> Gate {
        Gate {
            center,
            across: [2.0, 0.0, 0.0],
            up: [0.0, 1.5, 0.0],
            through: [0.0, 0.0, -1.0],
            point: 0,
        }
    }

    #[test]
    fn crossing_needs_the_opening_and_the_forward_direction() {
        let g = &GATES[0];
        let hit = crossing(g, [1.0, 2.0, 1.0], [1.0, 2.0, -3.0]).unwrap();
        assert!((hit - 0.25).abs() < 1e-6);
        // Backward, beside the frame, or above it: no.
        assert_eq!(crossing(g, [0.0, 2.0, -1.0], [0.0, 2.0, 1.0]), None);
        assert_eq!(crossing(g, [3.0, 2.0, 1.0], [3.0, 2.0, -1.0]), None);
        assert_eq!(crossing(g, [0.0, 4.0, 1.0], [0.0, 4.0, -1.0]), None);
        // The drone's radius past the edge still counts.
        assert!(crossing(g, [2.2, 2.0, 1.0], [2.2, 2.0, -1.0]).is_some());
    }

    #[test]
    fn laps_run_from_start_through_every_gate_and_keep_going() {
        let mut race = Race::default();
        let fly = |race: &mut Race, z0: f32, z1: f32, t0: f32| {
            race.advance(&GATES, [0.0, 2.0, z0], [0.0, 2.0, z1], t0, t0 + 1.0)
        };
        let lap = |race: &mut Race, t: f32| {
            assert_eq!(fly(race, -19.0, -21.0, t + 2.0), None);
            assert_eq!(fly(race, -39.0, -41.0, t + 4.0), None);
            fly(race, 1.0, -1.0, t + 10.0)
        };
        // Skipping ahead to gate 2 first does nothing.
        assert_eq!(fly(&mut race, -39.0, -41.0, 0.0), None);
        assert_eq!((race.next, race.lap_start), (0, None));
        assert_eq!(fly(&mut race, 1.0, -1.0, 10.0), None);
        assert_eq!((race.next, race.lap_start), (1, Some(10.5)));
        assert!((race.elapsed(16.0) - 5.5).abs() < 1e-6);
        let first = lap(&mut race, 10.0).unwrap();
        assert_eq!((first.time, first.delta, first.streak), (10.0, None, None));
        // The next lap starts where the last ended.
        assert_eq!(race.lap_start, Some(20.5));
        let second = lap(&mut race, 18.0).unwrap();
        assert_eq!((second.time, second.delta), (8.0, Some(-2.0)));
        let third = lap(&mut race, 30.0).unwrap();
        assert_eq!((third.time, third.streak), (12.0, Some(30.0)));
        assert_eq!(
            (race.laps, race.best, race.best_streak),
            (3, Some(8.0), Some(30.0))
        );
        let fourth = lap(&mut race, 40.0).unwrap();
        // 8 + 12 + 10.
        assert_eq!(fourth.streak, Some(30.0));
        race.restart();
        assert_eq!(
            (race.next, race.lap_start, race.laps, race.best),
            (0, None, 0, Some(8.0))
        );
        // A restart breaks the streak.
        assert_eq!(race.last, None);
        assert_eq!(lap(&mut race, 100.0), None);
        assert_eq!(lap(&mut race, 110.0).unwrap().streak, None);
    }

    #[test]
    fn every_course_completes_when_flown_through_each_gate() {
        let mut raced = 0;
        let tracks = super::super::worlds::ALL
            .iter()
            .flat_map(|world| world.tracks.iter().map(move |track| (world.name, track)));
        for (world, track) in tracks {
            raced += 1;
            let mut race = Race::default();
            let order = (0..track.gates.len()).chain([0]);
            let mut finished = None;
            for (step, k) in order.enumerate() {
                let gate = &track.gates[k];
                let at = |d: f32| [0, 1, 2].map(|axis| gate.center[axis] + gate.through[axis] * d);
                let t = step as f32;
                finished = race.advance(track.gates, at(-1.0), at(1.0), t, t + 1.0);
            }
            let lap = finished.map(|lap| lap.time);
            assert_eq!(
                lap,
                Some(track.gates.len() as f32),
                "{world} {}",
                track.name
            );
            // Openings are sized like the generated ones: frames 3-5 m
            // wide and tall; flags (the side to pass, 20 m up) and natural
            // openings up to 30 m wide, all of them counting.
            for gate in track.gates {
                let half = |v: [f32; 3]| supren_math::sqrt(dot(v, v));
                assert!((1.5..=15.0).contains(&half(gate.across)), "{world}");
                assert!((1.0..=10.0).contains(&half(gate.up)), "{world}");
            }
        }
        assert!(raced >= 2);
    }
}
