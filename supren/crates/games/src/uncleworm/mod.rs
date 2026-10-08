/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Uncle Worm — inspired by Julian Rachele's C++ remake of the TI-83+ ASM
//! game, adapted (not 1:1) for this display.
//!
//! Unlike [`crate::snake`] (four-direction, grid-locked), the worm moves
//! *continuously* forward and steers by rotating its heading, tracing smooth
//! curves. Heading is a real angle (`libm` sin/cos — accurate now, easy to
//! swap for a fast approximation later) and the body is a trail of
//! pixel-resolution points, so the path is smooth rather than snapped to a
//! coarse grid. Eat every apple on a level to open a gate at the top wall;
//! reach it to advance. Walls close in each level. Hitting a wall or yourself
//! ends the game.

use core::f32::consts::PI;
use supren_no_panic::no_panic;

pub mod options;
pub mod plugin;

pub mod menu;
pub mod options_page;
pub mod render;
pub mod session;
pub mod theme;

use self::options::WormSpeed;
use crate::plugin::IncrementalRedraw;
use crate::rng::XorShift64;
use crate::scores::ScoreEntry;
use crate::tetris::RandomGenerator;

/// Playfield size in pixels (matches the board region the page draws into).
pub const BOARD_W: i16 = 240;
pub const BOARD_H: i16 = 300;
/// Worm half-thickness in pixels (tube diameter ≈ `2*WORM_R + 1`).
pub const WORM_R: i16 = 4;

/// Forward distance per step (px). Small enough that the trail points overlap
/// into a smooth tube, large enough to move at a good clip.
const STEP_PX: f32 = 3.0;
/// Heading change per step while steering (radians). ~8° — controllable.
const TURN_RAD: f32 = 8.0 * PI / 180.0;

/// Trail points bound — the worm resets each level, so its length never
/// exceeds the initial length plus one level's apple growth.
const MAX_SEG: usize = 1024;
/// Most apples a single level can hold.
pub const MAX_APPLES: usize = 32;

/// Gaps larger than this are pauses — the step timer resyncs instead of
/// bursting a backlog of moves.
const PAUSE_GAP_MS: u64 = 1000;
/// Trail points the worm starts each level with (≈ `INIT_LEN * STEP_PX` px).
const INIT_LEN: usize = 22;
/// Gate opening half-width, in pixels (centered on the top wall).
const GATE_HALF: i16 = 18;

/// Self-collision: the head dies when its center comes within (roughly) a tube
/// width of an older body point — i.e. when the two tubes actually overlap
/// rather than only when their centers coincide. The nearest `SELF_SKIP`
/// points (the neck, legitimately close to the head) are skipped.
const COLL_R2: i32 = (2 * WORM_R as i32) * (2 * WORM_R as i32); // tubes touch
const SELF_SKIP: usize = 6;

/// Px per unit of apple `size` — a size-`n` apple has radius `n * APPLE_SCALE`.
const APPLE_SCALE: i16 = 2;

/// One collectible apple: a disc of radius `size * APPLE_SCALE` centered at
/// `(cx, cy)` (pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Apple {
    pub cx: i16,
    pub cy: i16,
    pub size: i16,
}

impl Apple {
    #[no_panic]
    pub fn radius(&self) -> i16 {
        self.size * APPLE_SCALE
    }
}

#[no_panic]
fn dist2(a: (i16, i16), b: (i16, i16)) -> i32 {
    let dx = (a.0 - b.0) as i32;
    let dy = (a.1 - b.1) as i32;
    dx * dx + dy * dy
}

pub struct UncleWorm {
    /// Body trail (pixel points), newest at `head`, trailing backward
    /// (wrapping), `len` total.
    body: heapless::Vec<(i16, i16), MAX_SEG>,
    head: usize,
    pub len: usize,
    /// Head position in pixels, kept as f32 so continuous heading accumulates
    /// smoothly; each trail point is this rounded to the nearest pixel.
    fx: f32,
    fy: f32,
    /// Heading in radians (0 = +x; the worm starts pointing up = -π/2).
    angle: f32,
    /// Latched steering: -1 = left, +1 = right, 0 = straight. Applied once per
    /// forward step, so holding a direction curves continuously.
    steer: i8,
    /// Remaining points to skip tail removal (i.e. grow) for.
    growing: usize,
    apples: [Apple; MAX_APPLES],
    apple_count: usize,
    apple_idx: usize,
    pub level: u16,
    pub score: u32,
    /// All apples eaten — the top gate is open.
    pub lvl_complete: bool,
    pub game_over: bool,
    step_ms: u64,
    last_step_ms: u64,
    score_reported: bool,
    stamp: u32,
    rng: XorShift64,
    /// Render-gating bookkeeping — framework concern, not game logic, but
    /// scoped to this session's lifetime like everything else here.
    pub redraw: IncrementalRedraw<(i16, i16)>,
    pub prev_level: u16,
    pub prev_apple: Option<Apple>,
    pub prev_complete: bool,
}

impl UncleWorm {
    #[no_panic]
    pub fn new(now_ms: u64) -> Self {
        Self::with_speed(now_ms, WormSpeed::default())
    }

    /// A game at the chosen speed.
    #[no_panic]
    pub fn with_speed(now_ms: u64, speed: WormSpeed) -> Self {
        let mut g = Self {
            body: heapless::Vec::new(),
            head: 0,
            len: 0,
            fx: 0.0,
            fy: 0.0,
            angle: -PI / 2.0,
            steer: 0,
            growing: 0,
            apples: [Apple {
                cx: 0,
                cy: 0,
                size: 0,
            }; MAX_APPLES],
            apple_count: 0,
            apple_idx: 0,
            level: 1,
            score: 0,
            lvl_complete: false,
            game_over: false,
            step_ms: speed.step_ms(),
            last_step_ms: now_ms,
            score_reported: false,
            stamp: 0,
            rng: XorShift64::new(now_ms),
            redraw: IncrementalRedraw::default(),
            prev_level: 0,
            prev_apple: None,
            prev_complete: false,
        };
        g.reset_worm();
        g.regen_apples();
        g
    }

    /// Wall thickness (px) for the current level — the play area closes in each
    /// level but never shrinks below a usable interior.
    #[no_panic]
    pub fn wall_px(&self) -> i16 {
        let base = 6 + self.level as i16 * 6;
        base.clamp(6, BOARD_W / 2 - 40)
    }

    /// Gate opening column range `[lo, hi)` (px) on the top wall.
    #[no_panic]
    pub fn gate(&self) -> (i16, i16) {
        (BOARD_W / 2 - GATE_HALF, BOARD_W / 2 + GATE_HALF)
    }

    /// Places the worm at the bottom-center of the interior, heading up, at
    /// the initial length. Called at start and on every level change.
    #[no_panic]
    fn reset_worm(&mut self) {
        let w = self.wall_px();
        self.fx = (BOARD_W / 2) as f32;
        self.fy = (BOARD_H - w - 8) as f32;
        self.angle = -PI / 2.0;
        self.head = 0;
        self.body.clear();
        assert!(self.body.push((self.fx as i16, self.fy as i16)).is_ok());
        self.len = 1;
        self.steer = 0;
        self.growing = INIT_LEN;
    }

    /// Scatters this level's apples across the interior (more each level),
    /// rejecting overlaps. If none fit, the level is immediately complete.
    #[no_panic]
    fn regen_apples(&mut self) {
        let n = (4 + self.level as usize).min(MAX_APPLES);
        let w = self.wall_px();
        let mut count = 0;
        let mut attempts = 0;
        while count < n && attempts < n * 20 {
            attempts += 1;
            let size = 3 + self.rng.bounded(5) as i16; // 3..=7
            let r = size * APPLE_SCALE;
            // Extra top margin: the apple has a stem/leaf above it and the
            // renderer's erase box reaches further up still, so keep all of
            // that clear of the walls (a hole punched in a wall isn't
            // repainted).
            let lo_x = w + r + 6;
            let hi_x = BOARD_W - w - r - 6;
            let lo_y = w + r + 16;
            let hi_y = BOARD_H - w - r - 10;
            if hi_x <= lo_x || hi_y <= lo_y {
                continue;
            }
            let cx = lo_x + self.rng.bounded((hi_x - lo_x) as usize) as i16;
            let cy = lo_y + self.rng.bounded((hi_y - lo_y) as usize) as i16;
            let a = Apple { cx, cy, size };
            // Reject if it crowds an already-placed apple.
            let bad = self.apples[..count].iter().any(|o| {
                let gap = (a.radius() + o.radius() + 6) as i32;
                dist2((a.cx, a.cy), (o.cx, o.cy)) < gap * gap
            });
            if bad {
                continue;
            }
            self.apples[count] = a;
            count += 1;
        }
        self.apple_count = count;
        self.apple_idx = 0;
        self.lvl_complete = count == 0;
    }

    #[no_panic]
    fn next_level(&mut self) {
        self.level += 1;
        self.reset_worm();
        self.regen_apples();
    }

    /// Trail point by age: 0 = head, `len - 1` = tail.
    #[no_panic]
    pub fn segment(&self, i: usize) -> (i16, i16) {
        self.body
            .get((self.head + MAX_SEG - i) % MAX_SEG)
            .copied()
            .unwrap_or_default()
    }

    /// Whether `p` coincides with any body point (used by the renderer to skip
    /// erasing a vacated tail a curve still covers).
    #[no_panic]
    pub fn occupied(&self, p: (i16, i16)) -> bool {
        (0..self.len).any(|i| self.segment(i) == p)
    }

    /// The apple currently in play, if any (only one is active at a time).
    #[no_panic]
    pub fn apple(&self) -> Option<Apple> {
        self.apples
            .get(self.apple_idx)
            .copied()
            .filter(|_| self.apple_idx < self.apple_count)
    }

    /// Latches steering for subsequent steps: -1 left, +1 right, 0 straight.
    #[no_panic]
    pub fn set_steer(&mut self, dir: i8) {
        self.steer = dir.clamp(-1, 1);
    }

    /// Current heading as a (dx, dy) vector scaled by 256 — for orienting the
    /// head's eyes when drawing.
    #[no_panic]
    pub fn heading(&self) -> (i32, i32) {
        (
            (supren_math::cos(self.angle) * 256.0) as i32,
            (supren_math::sin(self.angle) * 256.0) as i32,
        )
    }

    /// Monotonic change counter for render gating.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.stamp
    }

    #[no_panic]
    fn try_eat(&mut self, p: (i16, i16)) {
        if let Some(a) = self.apple() {
            let reach = (a.radius() + WORM_R) as i32;
            if dist2(p, (a.cx, a.cy)) <= reach * reach {
                self.growing += (a.size * a.size) as usize;
                self.score += a.size as u32;
                self.apple_idx += 1;
                if self.apple_idx >= self.apple_count {
                    self.lvl_complete = true;
                }
            }
        }
    }

    /// Advances the worm one step forward along its (possibly steered) heading.
    #[no_panic]
    fn step(&mut self) {
        self.angle += self.steer as f32 * TURN_RAD;
        self.fx += supren_math::cos(self.angle) * STEP_PX;
        self.fy += supren_math::sin(self.angle) * STEP_PX;
        let p = (
            supren_math::round(self.fx) as i16,
            supren_math::round(self.fy) as i16,
        );
        if p == self.segment(0) {
            self.try_eat(p);
            return;
        }

        // Keep the whole tube (radius WORM_R) off the wall, not just the center.
        let m = self.wall_px() + WORM_R;
        let (glo, ghi) = self.gate();
        let inside = p.0 >= m && p.0 < BOARD_W - m && p.1 >= m && p.1 < BOARD_H - m;
        let in_gate = self.lvl_complete && p.0 >= glo && p.0 < ghi && p.1 < m;
        if !inside && !in_gate {
            self.game_over = true;
            // Bump the stamp even on death so the game-over frame's `delta`
            // is nonzero — the renderer's dirty-tracking (`delta == 1` vs
            // `delta == 0`) otherwise never sees this frame as changed and
            // skips drawing the "GAME OVER" overlay entirely.
            self.stamp += 1;
            return;
        }
        if in_gate && p.1 < 0 {
            self.next_level();
            self.stamp += 1;
            return;
        }

        // Self-collision: skip the neck (nearest points), then look for a real
        // overlap with an older part of the body.
        let popping = self.growing == 0 || self.len >= MAX_SEG;
        let solid = self.len.saturating_sub(popping as usize);
        if (SELF_SKIP..solid).any(|i| dist2(p, self.segment(i)) < COLL_R2) {
            self.game_over = true;
            // See the wall-collision branch above for why this is needed.
            self.stamp += 1;
            return;
        }

        self.head = (self.head + 1) % MAX_SEG;
        // First circuit initializes successive slots; later circuits overwrite
        // existing slots. Ring indexing and 1,024-point capacity stay unchanged.
        if let Some(point) = self.body.get_mut(self.head) {
            *point = p;
        } else {
            debug_assert_eq!(self.head, self.body.len());
            assert!(self.body.push(p).is_ok());
        }
        if self.growing > 0 {
            self.growing -= 1;
            if self.len < MAX_SEG {
                self.len += 1; // grow: keep the tail
            }
        }
        // else: one in, one out — the ring window slides, dropping the tail.

        self.try_eat(p);
        self.stamp += 1;
    }

    /// Advances wall-clock time: one forward step per the speed interval; long
    /// gaps (pause menus) resync rather than bursting. Returns whether the
    /// drawable state changed.
    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> bool {
        if self.game_over {
            return false;
        }
        let since = now_ms.saturating_sub(self.last_step_ms);
        if since < self.step_ms {
            return false;
        }
        if since > PAUSE_GAP_MS {
            self.last_step_ms = now_ms;
            return false;
        }
        let stamp_before = self.stamp;
        self.step();
        self.last_step_ms = now_ms;
        stamp_before != self.stamp
    }

    /// The final result, returned exactly once after the game ends.
    #[no_panic]
    pub fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        if !self.game_over || self.score_reported {
            return None;
        }
        self.score_reported = true;
        Some(ScoreEntry {
            score: self.score,
            level: self.level.min(u8::MAX as u16) as u8,
            lines: self.level,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drives one guaranteed forward step at cadence and returns the new time.
    fn tick_once(g: &mut UncleWorm, t: u64) -> u64 {
        let t = t + g.step_ms;
        g.tick(t);
        t
    }

    #[test]
    fn trail_initialization_ring_wrap_and_restart_preserve_point_order() {
        let mut game = UncleWorm::new(1);
        let point = |index: usize| ((60 + index % 80) as i16, (100 + index / 80 % 80) as i16);
        let steps = MAX_SEG * 2 + 17;
        for index in 0..steps {
            let target = point(index);
            // Short trail avoids self-collision while exercising actual forward
            // step path through initial capacity fill and two complete wraps.
            game.len = 1;
            game.growing = 0;
            game.apple_count = 0;
            game.angle = 0.0;
            game.fx = f32::from(target.0) - STEP_PX;
            game.fy = f32::from(target.1);
            game.step();
            assert!(!game.game_over);
            assert_eq!(game.segment(0), target);
            assert_eq!(game.head, (index + 1) % MAX_SEG);
        }
        game.len = MAX_SEG;
        for age in 0..MAX_SEG {
            assert_eq!(game.segment(age), point(steps - 1 - age));
        }
        game.reset_worm();
        assert_eq!(game.len, 1);
        assert_eq!(game.head, 0);
        assert_eq!(game.body.len(), 1);
        assert_eq!(game.segment(0), (game.fx as i16, game.fy as i16));
        game.step();
        assert_eq!(game.head, 1);
        assert_eq!(game.body.len(), 2);
    }

    #[test]
    fn new_worm_starts_alive_heading_up() {
        let g = UncleWorm::new(1);
        assert!(!g.game_over);
        assert_eq!(g.level, 1);
        assert_eq!(g.score, 0);
        // Head starts at the horizontal center, near the bottom.
        assert_eq!(g.segment(0).0, BOARD_W / 2);
        assert!(g.segment(0).1 > BOARD_H / 2);
        assert!(g.apple().is_some());
    }

    #[test]
    fn moving_up_shortens_y() {
        let mut g = UncleWorm::new(1);
        let y0 = g.segment(0).1;
        let mut t = 1;
        for _ in 0..5 {
            t = tick_once(&mut g, t);
        }
        assert!(!g.game_over);
        assert!(g.segment(0).1 < y0); // travelled upward
    }

    #[test]
    fn latched_steer_curves_the_heading() {
        let mut g = UncleWorm::new(1);
        let a0 = g.angle;
        g.set_steer(1);
        let mut t = 1;
        for _ in 0..3 {
            t = tick_once(&mut g, t);
        }
        assert!((g.angle - (a0 + 3.0 * TURN_RAD)).abs() < 1e-4);
        g.set_steer(0);
        let a = g.angle;
        tick_once(&mut g, t);
        assert!((g.angle - a).abs() < 1e-4); // straight once released
    }

    #[test]
    fn hitting_the_wall_ends_the_game() {
        let mut g = UncleWorm::new(1);
        let mut t = 1;
        for _ in 0..BOARD_H as u64 {
            t = tick_once(&mut g, t);
            if g.game_over {
                break;
            }
        }
        assert!(g.game_over);
        assert!(g.take_game_over_score().is_some());
        assert!(g.take_game_over_score().is_none());
    }

    #[test]
    fn eating_the_only_apple_opens_the_gate() {
        let mut g = UncleWorm::new(1);
        let head = g.segment(0);
        g.apple_count = 1;
        g.apple_idx = 0;
        g.apples[0] = Apple {
            cx: head.0,
            cy: head.1 - 20,
            size: 4,
        };
        g.lvl_complete = false;
        let before = g.score;
        let mut t = 1;
        for _ in 0..12 {
            t = tick_once(&mut g, t);
            if g.lvl_complete {
                break;
            }
        }
        assert!(g.lvl_complete);
        assert!(g.score > before);
    }

    #[test]
    fn speed_presets_change_cadence() {
        assert!(WormSpeed::Fast.step_ms() < WormSpeed::Medium.step_ms());
        assert!(WormSpeed::Medium.step_ms() < WormSpeed::Slow.step_ms());
        let g = UncleWorm::with_speed(0, WormSpeed::Fast);
        assert_eq!(g.step_ms, WormSpeed::Fast.step_ms());
    }
}
