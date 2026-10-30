/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Small/big-player land movement: `ia`, `d1`, `t0`, then position phase of `tg`.
//! Block hits and coins mutate terrain during collision probes.
//! Powerup/enemy overlap precedes terrain probes. Pipes/flags and platform carry
//! implemented; swimming and castle/vine paths remain pending.

use super::{
    blocks::{BlockError, Blocks},
    data,
    level::Level,
};
use supren_no_panic::no_panic;

pub(super) const ONE: i32 = 1 << 16;
// Decimal literals rounded to nearest 16.16 value, as PICO-8 parses them.
const ACCEL: i32 = decimal(4, 100);
const GRAVITY: i32 = decimal(2, 10);
const WALK_SPEED: i32 = decimal(8, 10);
const RUN_SPEED: i32 = ONE + 0x5000;
const EDGE: i32 = decimal(1, 100);
const HALF_WIDTH: i32 = 3 * ONE;

#[no_panic]
pub(super) const fn decimal(numerator: i32, denominator: i32) -> i32 {
    (numerator * ONE + denominator / 2) / denominator
}

#[no_panic]
pub(super) fn multiply(left: i32, right: i32) -> i32 {
    ((i64::from(left) * i64::from(right)) >> 16) as i32
}

// PICO-8's zero sign is positive, including stationary collision probes.
#[no_panic]
fn sign(value: i32) -> i32 {
    if value < 0 { -1 } else { 1 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Player {
    /// Signed 16.16 world coordinates and velocity.
    pub x: i32,
    pub y: i32,
    pub dx: i32,
    pub dy: i32,
    pub grounded: bool,
    pub flip_x: bool,
    pub sprite: u8,
    pub top_sprite: Option<u8>,
    pub hp: u8,
    pub height: u8,
    pub crouch: bool,
    pub hit_timer: u8,
    pub layer: u8,
    pub(super) carry: i32,
    pub(super) age: i16,
    pub(super) gravity: i32,
    max_speed: i32,
    jump_timer: u8,
    walk_frame: u8,
    walk_timer: u8,
    animation: u8,
    fall_timer: u8,
    pub(super) wall_timer: u8,
}

impl Player {
    #[no_panic]
    pub const fn new(x: u8, y: u8) -> Self {
        Self {
            x: x as i32 * ONE,
            y: y as i32 * ONE,
            dx: 0,
            dy: 0,
            // Source spawn writes grnd=0. Lua zero is truthy.
            grounded: true,
            flip_x: false,
            sprite: 96,
            top_sprite: None,
            hp: 1,
            height: 7,
            crouch: false,
            hit_timer: 0,
            layer: 1,
            carry: 0,
            age: 0,
            gravity: ONE,
            max_speed: WALK_SPEED,
            jump_timer: 0,
            walk_frame: 0,
            walk_timer: 0,
            animation: 1,
            fall_timer: 0,
            wall_timer: 0,
        }
    }

    #[cfg(test)]
    pub(super) fn step(
        &mut self,
        level: &mut Level,
        blocks: &mut Blocks,
        held: u8,
        pressed: u8,
        time: u32,
        camera: i32,
    ) -> Result<(), BlockError> {
        let big_sprite = self.hp >= 2;
        self.prepare_step(level, blocks, held, pressed, time, 0)?;
        if self.hp > 0 {
            self.flag_transition(level, blocks, time, camera, big_sprite)?;
        }
        self.move_and_tick();
        Ok(())
    }

    #[no_panic]
    pub(super) fn prepare_step(
        &mut self,
        level: &mut Level,
        blocks: &mut Blocks,
        held: u8,
        pressed: u8,
        time: u32,
        frame: u32,
    ) -> Result<(), BlockError> {
        self.layer = 1;
        self.carry = 0;
        // ia selects animation table before tn can change hp. Two pickups
        // in same frame can reach fire form while retaining small sprite.
        let big_sprite = self.hp >= 2;
        if self.hp >= 2 {
            self.height = if self.crouch { 7 } else { 15 };
        } else {
            self.height = 7;
            self.crouch = false;
        }
        if self.hp == 0 {
            self.sprite = 117;
            self.top_sprite = None;
            self.dy = (self.dy + multiply(GRAVITY, self.gravity)).min(9 * ONE / 4);
            self.hit_timer = self.hit_timer.saturating_sub(1);
            return Ok(());
        }
        let held = if blocks.transition_timer == 0 || blocks.title {
            held
        } else {
            0
        };
        let pressed = if blocks.transition_timer == 0 || blocks.title {
            pressed
        } else {
            0
        };
        blocks.jump_held = held & 16 != 0;
        let mut direction = i32::from(held & 2 != 0) - i32::from(held & 1 != 0);
        // Source samples direction before changing crouch state. Releasing down
        // therefore resumes acceleration on following frame.
        if self.grounded && self.crouch {
            direction = 0;
        }
        if direction != 0 {
            self.flip_x = direction < 0;
        }
        if self.hp > 1 && self.grounded {
            if held & 8 != 0 && !self.crouch {
                self.y += 4 * ONE;
                self.height = 7;
                self.crouch = true;
            } else if held & 8 == 0 && self.crouch {
                self.y -= 4 * ONE;
                self.height = 15;
                self.crouch = false;
            }
        }
        if self.hp == 3
            && !blocks.on_vine
            && pressed & 32 != 0
            && blocks.fireball_count < 3
            && !self.crouch
        {
            blocks.fire(self.x, self.y, self.flip_x)?;
        }
        let water = level.kind >= 10;
        let acceleration = if water { decimal(2, 100) } else { ACCEL };
        let fire_animation = blocks.fire_timer > 0 && (self.grounded || !water) && !blocks.hit_pole;
        let mut gravity = if water { ONE / 8 } else { ONE };
        if self.grounded {
            self.max_speed = if held & 32 != 0 {
                RUN_SPEED
            } else {
                WALK_SPEED
            };
        }
        if held & 32 != 0 && self.fall_timer > 0 && self.dy > 0 {
            self.y = self.y.div_euclid(4 * ONE) * (4 * ONE);
        }
        if pressed & 16 != 0 && water {
            self.dy = -decimal(8, 10);
            self.jump_timer = 6;
            blocks.sound(8, 1)?;
        } else if pressed & 16 != 0 && self.grounded {
            let bonus = self.dx.abs() / decimal(12, 10);
            self.dy = -2 * ONE - bonus * ONE / 3;
            self.jump_timer = 6;
            blocks.sound(1, 1)?;
        }
        if water {
            self.max_speed = if self.grounded {
                decimal(6, 10)
            } else {
                3 * ONE / 4
            };
            if self.age > 50 && blocks.rng.random(ONE as u32) < ONE as u32 / 70 {
                self.age = 0;
                blocks.spawn(44, self.x, self.y)?;
            }
            self.dy = self.dy.max(-ONE);
            if self.y < 9 * ONE {
                gravity = ONE;
            }
            if self.grounded {
                if pressed & 16 != 0 && self.crouch {
                    self.y -= 4 * ONE;
                    self.height = 15;
                    self.crouch = false;
                }
            } else {
                self.animation = 10 + self.jump_timer / 6 % 3 * 2 + (frame / 6 % 2) as u8;
            }
        } else if self.dy < 0 && self.jump_timer < 25 {
            if held & 16 != 0 {
                gravity = GRAVITY;
            }
            if self.jump_timer == 7 {
                self.animation = 5;
            }
        }
        // `max`/`min`: `clamp` would panic on a negative `max_speed`.
        self.dx = (self.dx + direction * acceleration)
            .max(-self.max_speed)
            .min(self.max_speed);
        self.jump_timer = (self.jump_timer + 1).min(36);
        if self.grounded {
            if self.dx != 0 && self.wall_timer < 20 {
                self.animation = self.walk_frame + 2;
                self.walk_timer += 1;
                // wtimer > 3 / max(.5, abs(dx)), with fixed-point division.
                let threshold = ((3_i64 * i64::from(ONE) * i64::from(ONE))
                    / i64::from(self.dx.abs().max(ONE / 2))) as i32;
                if i32::from(self.walk_timer) * ONE > threshold {
                    self.walk_frame = (self.walk_frame + 1) % 3;
                    self.walk_timer = 0;
                }
            } else {
                self.animation = 1;
            }
            if direction == 0 {
                self.dx = multiply(self.dx, decimal(92, 100));
            }
            if direction * self.dx < 0 {
                self.animation = 6;
                self.dx = multiply(self.dx, decimal(98, 100));
            }
            if self.dx.abs() < acceleration {
                self.dx = 0;
            }
        }
        for tile in 190..=195 {
            for row in 0..=1 {
                let x = self.x + (4 - i32::from(blocks.map_number / 8)) * ONE;
                if level.tile(
                    x.div_euclid(8 * ONE),
                    (self.y - row * 8 * ONE).div_euclid(8 * ONE),
                ) == super::level::Tile::new(tile, 0)
                {
                    self.carry = (191 * ONE - i32::from(tile) * ONE) / 2 - ONE / 4;
                    gravity = 5 * ONE / 16;
                }
            }
        }
        if level.tile(self.x.div_euclid(8 * ONE), self.y.div_euclid(8 * ONE))
            == super::level::Tile::new(207, 0)
        {
            let maze = crate::vec_ext::entry(
                &data::CASTLE_MAZES,
                usize::from(blocks.selected_level / 10 - 1),
            );
            let room = self.x.div_euclid(128 * ONE) as usize;
            let shift = i32::from(maze.get(room).copied().unwrap_or(0)) * 128 * ONE;
            self.x += shift;
            blocks.camera_shift += shift;
        }
        if self.x > (i32::from(level.width_tiles) * 8 - 64) * ONE && blocks.warp_zone.is_none() {
            let zone = b"01000000000002000000000000000000000300"
                .get(usize::from(blocks.map_number - 1))
                .copied()
                .unwrap_or(b'0')
                - b'0';
            blocks.warp_zone = Some(zone); // Lua zero is truthy.
            if zone > 0 {
                blocks
                    .actors
                    .retain(|actor| actor.flags() & (128 << 3) != 0);
            }
        }
        if blocks.map_number == 2
            && self.wall_timer == 0
            && level.tile(
                (self.x + 5 * ONE / 2).div_euclid(8 * ONE),
                self.y.div_euclid(8 * ONE),
            ) == super::level::Tile::new(255, 0)
        {
            self.wall_timer = 170;
        }
        if self.wall_timer > 0 {
            self.height = 7;
        }
        if self.wall_timer > 20 {
            self.dx = ONE / 2;
            self.dy = 0;
            self.y = 41 * ONE / 2;
            self.crouch = false;
        }
        self.grounded = false;
        self.gravity = gravity;
        self.dy = (self.dy + multiply(GRAVITY, gravity)).min(9 * ONE / 4);
        blocks.collide_player(self, level.kind)?;
        self.collide(level, blocks)?;
        self.top_sprite = None;
        if big_sprite || fire_animation {
            let sprites: &[(u8, u8)] = if fire_animation {
                &[
                    (86, 70),
                    (72, 70),
                    (86, 70),
                    (88, 70),
                    (104, 70),
                    (120, 70),
                    (87, 71),
                ]
            } else {
                &[
                    (80, 64),
                    (81, 65),
                    (82, 66),
                    (83, 67),
                    (84, 68),
                    (85, 69),
                    (87, 71),
                    (73, 70),
                    (74, 66),
                    (89, 70),
                    (90, 70),
                    (105, 66),
                    (106, 66),
                    (121, 66),
                    (122, 66),
                ]
            };
            let (bottom, top) = sprites
                .get(usize::from(if self.crouch {
                    6
                } else {
                    self.animation - 1
                }))
                .copied()
                .unwrap_or(sprites[0]);
            self.sprite = bottom;
            self.top_sprite = Some(top);
        } else {
            self.sprite = [
                96, 97, 98, 99, 100, 101, 96, 102, 118, 112, 113, 114, 115, 116, 116,
            ]
            .get(usize::from(self.animation - 1))
            .copied()
            .unwrap_or(96);
        }
        if (blocks.transition_timer == 0 && time == 0) || (self.y > 150 * ONE && level.kind != 9) {
            blocks.pit = true;
            self.kill(blocks)?;
        }
        if !self.hit_timer.is_multiple_of(2) && !self.crouch {
            self.sprite = 0;
            self.top_sprite = None;
        }
        self.hit_timer = self.hit_timer.saturating_sub(1);
        if level.tile(self.x.div_euclid(8 * ONE), self.y.div_euclid(8 * ONE))
            == super::level::Tile::new(255, 0)
        {
            blocks.frenzy = false;
        }
        Ok(())
    }

    #[no_panic]
    pub(super) fn flag_transition(
        &mut self,
        level: &mut Level,
        blocks: &mut Blocks,
        time: u32,
        camera: i32,
        big_sprite: bool,
    ) -> Result<(), BlockError> {
        use super::level::Tile;
        if blocks.transition_timer == 0 {
            let y = self.y + multiply(i32::from(self.height) * ONE, decimal(4, 10));
            if level.tile(self.x.div_euclid(8 * ONE), y.div_euclid(8 * ONE)) != Tile::new(25, 0) {
                if level.tile(
                    (self.x + 2 * ONE).div_euclid(8 * ONE),
                    y.div_euclid(8 * ONE),
                ) == Tile::new(31, 0)
                {
                    blocks.transition_timer = if blocks.boss_dead { 750 } else { 900 };
                    blocks.hit_axe = true;
                    blocks.info_timer = 150;
                    level.set_tile((camera + 116 * ONE).div_euclid(8 * ONE), 7, Tile::new(0, 0));
                    self.dx = 0;
                    self.dy = 0;
                    self.flip_x = false;
                    if !blocks.boss_dead {
                        level.set_tile(
                            (camera + 108 * ONE).div_euclid(8 * ONE),
                            8,
                            Tile::new(0, 0),
                        );
                    }
                }
                return Ok(());
            }
            blocks.fireworks_time =
                [0, 40, 0, 120, 0, 0, 240, 0, 0, 0][(time.div_ceil(256) % 10) as usize];
            self.x = self.x.div_euclid(8 * ONE) * 8 * ONE;
            let height = (self.y + i32::from(self.height) * ONE / 2).div_euclid(ONE);
            let bounds = [16, 28, 38, 56, 65, 81, 88];
            for index in 0..6 {
                if height >= bounds[index] && height <= bounds[index + 1] {
                    blocks.flag_score = [10, 9, 8, 6, 4, 2][index];
                }
            }
            if blocks.flag_score == 0 {
                return Err(BlockError::InvalidFlagScore);
            }
            blocks.hit_pole = true;
            blocks.transition_timer = 2000;
            blocks.info_timer = 150;
            self.dx = 0;
            blocks.stop_music()?;
            blocks.sound(2, 0)?;
            blocks.spawn(48, self.x + 12 * ONE, 86 * ONE)?;
            blocks.score_points(blocks.flag_score)?;
        } else if blocks.hit_pole {
            let elapsed = blocks.transition_elapsed;
            if elapsed < 110 {
                self.dy = if self.grounded { 0 } else { ONE };
                let alternate = self.y.div_euclid(4 * ONE) % 2 != 0;
                if big_sprite {
                    self.sprite = if alternate { 74 } else { 73 };
                    self.top_sprite = Some(if alternate { 66 } else { 70 });
                } else {
                    self.sprite = if alternate { 118 } else { 102 };
                    self.top_sprite = None;
                }
            }
            if elapsed == 110 {
                blocks.track(9)?;
            }
            self.dx = if elapsed == 80 {
                8 * ONE
            } else if elapsed >= 110 {
                ONE / 2
            } else {
                0
            };
            self.flip_x = (80..110).contains(&elapsed);
            if level.tile(
                (self.x - 4 * ONE).div_euclid(8 * ONE),
                self.y.div_euclid(8 * ONE),
            ) == Tile::new(187, 0)
            {
                self.dx = 0;
                self.sprite = 0;
                self.top_sprite = None;
            }
            let remaining = blocks.transition_timer;
            if remaining < 270 + blocks.fireworks_time
                && remaining >= 270
                && remaining.is_multiple_of(40)
            {
                let positions = [(64, 18), (48, 42), (96, 34), (96, 58), (72, 26), (48, 42)];
                let index = usize::from((270 + blocks.fireworks_time - remaining) / 40);
                let (x, y) = positions.get(index).copied().unwrap_or(positions[0]);
                blocks.spawn(42, camera + x * ONE, y * ONE)?;
                blocks.sound(13, 0)?;
                blocks.score_points(5)?;
            }
        } else if blocks.hit_axe {
            let remaining = blocks.transition_timer;
            if (800..=848).contains(&remaining) && remaining.is_multiple_of(4) {
                level.set_tile(
                    (camera + (112 - i32::from(848 - remaining) * 2) * ONE).div_euclid(8 * ONE),
                    9,
                    Tile::new(0, 0),
                );
                blocks.sound(7, 0)?;
            }
            if remaining == 749 {
                blocks.track(10)?;
                blocks.transition_elapsed = 0;
            } else if remaining < 750 {
                self.dx = if level.tile(
                    (self.x + 13 * ONE).div_euclid(8 * ONE),
                    self.y.div_euclid(8 * ONE),
                ) == Tile::new(1, 0)
                {
                    0
                } else {
                    ONE / 2
                };
            }
        }
        if time / 256 <= 1
            && blocks.transition_elapsed >= 400
            && blocks.transition_timer > 270 + blocks.fireworks_time
        {
            blocks.transition_timer = 270 + blocks.fireworks_time;
        }
        Ok(())
    }

    #[no_panic]
    pub(super) fn leave_pipe(&mut self) {
        self.animation = 2;
        self.grounded = false;
    }

    #[no_panic]
    pub(super) fn move_and_tick(&mut self) {
        self.age = self.age.wrapping_add(1);
        if self.y < 128 * ONE {
            self.x += self.dx + self.carry;
        }
        self.y += self.dy;
        // Source runs countdown timers after drawing, including newly set ones.
        self.fall_timer = self.fall_timer.saturating_sub(1);
    }

    #[no_panic]
    pub(super) fn kill(&mut self, blocks: &mut Blocks) -> Result<(), BlockError> {
        self.hp = 0;
        self.dx = 0;
        self.dy = -2 * ONE;
        self.gravity = decimal(6, 10);
        blocks.lives -= 1;
        blocks.dead = true;
        (blocks.transition_timer, blocks.info_timer) = if blocks.lives > 0 {
            (400, 150)
        } else {
            (600, 350)
        };
        blocks.track(6)?;
        Ok(())
    }

    /// `nl` resets movement timers, but retains ground, hit timer, gravity,
    /// animation, and sprite. Death sprite remains on reload frame.
    #[no_panic]
    pub(super) fn reload(&mut self, x: i32, y: i32) {
        self.hp = self.hp.max(1);
        self.x = x;
        self.y = y - i32::from(self.hp / 2) * ONE;
        self.dx = 0;
        self.dy = 0;
        self.walk_frame = 0;
        self.walk_timer = 0;
        self.jump_timer = 0;
        self.fall_timer = 0;
        self.wall_timer = 0;
        self.flip_x = false;
        self.crouch = false;
    }

    #[no_panic]
    fn collide(&mut self, level: &mut Level, blocks: &mut Blocks) -> Result<(), BlockError> {
        let edge_x = HALF_WIDTH - EDGE;
        let half_height = i32::from(self.height) * ONE / 2;
        let edge_y = half_height - EDGE;
        for offset in [0, -1, 1] {
            let x = self.x + edge_x * offset;
            let y = self.y + sign(self.dy) * edge_y + self.dy;
            let flags = flags_at(level, x, y);
            if flags & 3 != 0 && self.dy < 0 {
                blocks.hit(level, x, y, self.hp)?;
            }
            if flags & 3 != 0 && (flags & 1 != 0 || self.dy < 0) {
                let down = self.dy > 0;
                self.grounded = down;
                self.y = (self.y + self.dy).div_euclid(8 * ONE) * (8 * ONE)
                    + if down {
                        8 * ONE - half_height
                    } else {
                        half_height
                    };
                self.dy = 0;
                if down {
                    self.fall_timer = 4;
                    blocks.stomp_chain = 0;
                }
            }
            blocks.collect_at(level, x, y)?;
            let x = self.x + sign(self.dx) * edge_x + self.dx;
            let y = self.y + edge_y * offset;
            if self.grounded && flags_at(level, self.x - 3 * ONE, self.y - ONE) & 1 != 0 {
                self.dx = 0;
                self.x += GRAVITY;
            } else if flags_at(level, x, y) & 1 != 0 {
                self.x = (self.x + edge_x + self.dx).div_euclid(8 * ONE) * (8 * ONE)
                    - sign(self.dx) * HALF_WIDTH;
                self.dx = 0;
            }
            blocks.collect_at(level, x, y)?;
        }
        Ok(())
    }

    #[no_panic]
    pub(super) fn pause(&mut self) {
        // Global ty countdown runs even when tg skips player during growth.
        self.fall_timer = self.fall_timer.saturating_sub(1);
    }

    #[no_panic]
    pub(super) fn growth_sprite(&mut self, timer: u8) {
        let elapsed = if self.hp > 1 { 60 - timer } else { timer };
        (self.sprite, self.top_sprite) = [
            (96, None),
            (119, Some(103)),
            (96, None),
            (119, Some(103)),
            (80, Some(64)),
            (119, Some(103)),
            (80, Some(64)),
        ][usize::from(elapsed / 9 % 7)];
    }

    #[no_panic]
    pub(super) fn scroll(&mut self, level: &Level, camera: &mut i32, hit_pole: bool) {
        if self.y < 120 * ONE {
            let offset =
                (self.x - *camera).clamp(48 * ONE, if hit_pole { 73 * ONE } else { 60 * ONE });
            let right = (i32::from(level.width_tiles) * 8 - 128).max(0) * ONE;
            *camera = (*camera).max((self.x - offset).max(0).min(right));
            self.x = self
                .x
                .max(*camera + 4 * ONE)
                .min((i32::from(level.width_tiles) * 8 - 4) * ONE);
        }
    }
}

#[no_panic]
fn flags_at(level: &Level, x: i32, y: i32) -> u8 {
    let tile = level.tile(x.div_euclid(8 * ONE), y.div_euclid(8 * ONE));
    crate::vec_ext::entry(data::SPRITE_FLAGS, usize::from(tile.sprite()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing() -> (Level, Player, Blocks) {
        let mut level = Level::new();
        level.load(1).unwrap();
        let mut player = Player::new(24, 92);
        let mut blocks = Blocks::new();
        for _ in 0..30 {
            player
                .step(&mut level, &mut blocks, 0, 0, 400 * 256, 0)
                .unwrap();
        }
        assert!(player.grounded);
        assert_eq!(player.y, 92 * ONE + ONE / 2);
        (level, player, blocks)
    }

    #[test]
    fn floor_stops_fall_and_preserves_half_pixel_center() {
        let (mut level, mut player, mut blocks) = standing();
        for _ in 0..60 {
            player
                .step(&mut level, &mut blocks, 0, 0, 400 * 256, 0)
                .unwrap();
            assert_eq!(player.y, 92 * ONE + ONE / 2);
            assert_eq!(player.dy, 0);
            assert!(player.grounded);
        }
    }

    #[test]
    fn held_jump_goes_higher_and_airborne_edges_do_not_restart_jump() {
        let (mut level, start, mut blocks) = standing();
        let mut short = start;
        let mut long = start;
        let mut short_top = start.y;
        let mut long_top = start.y;
        for frame in 0..100 {
            short
                .step(
                    &mut level,
                    &mut blocks,
                    if frame == 0 { 16 } else { 0 },
                    if frame == 0 { 16 } else { 0 },
                    400 * 256,
                    0,
                )
                .unwrap();
            long.step(
                &mut level,
                &mut blocks,
                if frame < 25 { 16 } else { 0 },
                if frame == 0 { 16 } else { 0 },
                400 * 256,
                0,
            )
            .unwrap();
            if frame == 8 {
                let mut again = long;
                again
                    .step(&mut level, &mut blocks, 16, 16, 400 * 256, 0)
                    .unwrap();
                let mut no_edge = long;
                no_edge
                    .step(&mut level, &mut blocks, 16, 0, 400 * 256, 0)
                    .unwrap();
                assert_eq!(again, no_edge);
            }
            short_top = short_top.min(short.y);
            long_top = long_top.min(long.y);
        }
        assert!(long_top < short_top - 15 * ONE);
        assert!(short.grounded && long.grounded);
    }

    #[test]
    fn run_cap_survives_airborne_release_and_ground_friction_stops() {
        let (mut level, mut player, mut blocks) = standing();
        // Ground controls only: keep position away from blocks and pipes.
        for _ in 0..40 {
            player.x = 24 * ONE;
            player
                .step(&mut level, &mut blocks, 34, 0, 400 * 256, 0)
                .unwrap();
        }
        assert_eq!(player.dx, RUN_SPEED);
        player
            .step(&mut level, &mut blocks, 50, 16, 400 * 256, 0)
            .unwrap();
        player
            .step(&mut level, &mut blocks, 2, 0, 400 * 256, 0)
            .unwrap();
        assert_eq!(player.dx, RUN_SPEED);
        for _ in 0..120 {
            player.x = 24 * ONE;
            player
                .step(&mut level, &mut blocks, 0, 0, 400 * 256, 0)
                .unwrap();
        }
        assert!(player.grounded);
        assert_eq!(player.dx, 0);
        assert_eq!(player.sprite, 96);
    }

    #[test]
    fn pipe_wall_blocks_walk_and_camera_never_scrolls_back() {
        let (mut level, mut player, mut blocks) = standing();
        player.x = 210 * ONE;
        for _ in 0..80 {
            player
                .step(&mut level, &mut blocks, 2, 0, 400 * 256, 0)
                .unwrap();
        }
        assert_eq!(player.x, 221 * ONE);
        assert_eq!(player.dx, 0);
        let mut camera = 0;
        player.scroll(&level, &mut camera, false);
        assert_eq!(camera, 161 * ONE);
        player.x = 150 * ONE;
        player.scroll(&level, &mut camera, false);
        assert_eq!(camera, 161 * ONE);
        assert_eq!(player.x, 165 * ONE);
    }

    #[test]
    fn block_underside_stops_jump_and_gap_allows_fall() {
        let (mut level, mut player, mut blocks) = standing();
        // First question block occupies column 16, row 8.
        player.x = 132 * ONE;
        let mut hit = false;
        for frame in 0..30 {
            let count = blocks.begin_frame();
            player
                .step(
                    &mut level,
                    &mut blocks,
                    16,
                    if frame == 0 { 16 } else { 0 },
                    400 * 256,
                    0,
                )
                .unwrap();
            blocks
                .update(&mut level, count, frame, 0, &mut player, 1)
                .unwrap();
            if !player.grounded && player.dy == 0 {
                assert_eq!(player.y, 75 * ONE + ONE / 2);
                hit = true;
            }
        }
        assert!(hit);
        // First pit removes ground at columns 69..70.
        player = Player::new(24, 92);
        player.x = 560 * ONE;
        for _ in 0..40 {
            player
                .step(&mut level, &mut blocks, 0, 0, 400 * 256, 0)
                .unwrap();
        }
        assert!(!player.grounded);
        assert_eq!(player.hp, 0);
        assert_eq!(player.sprite, 117);
        assert!(blocks.dead && blocks.pit);
        assert_eq!(blocks.lives, 2);
    }

    #[test]
    fn fixed_literals_products_and_zero_sign_match_required_semantics() {
        assert_eq!(ACCEL, 2621);
        assert_eq!(GRAVITY, 13107);
        assert_eq!(multiply(GRAVITY, GRAVITY), 2621);
        assert_eq!(multiply(-ONE, EDGE), -655);
        assert_eq!(sign(0), 1);
        assert_eq!((-1_i32).div_euclid(8 * ONE), -1);
    }

    #[test]
    fn land_checkpoints_match_independently_executed_lua() {
        let mut level = Level::new();
        level.load(1).unwrap();
        let mut lines = include_str!("data/player_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'));
        let mut expected = lines.next();
        let mut checkpoints = 0;
        for case in 0..9 {
            let mut player = Player::new(24, 92);
            if case >= 5 {
                player.hp = 2;
                player.y = 88 * ONE;
            }
            let mut blocks = Blocks::new();
            for frame in 0..120 {
                let held = match case {
                    0 => 2,
                    1 => 34,
                    2 if frame == 0 => 16,
                    3 if frame < 25 => 16,
                    4 if frame < 40 => 34,
                    4 if frame < 80 => 33,
                    5 => 2,
                    6 if frame < 25 => 16,
                    7 if frame < 40 => 10,
                    7 if frame < 80 => 9,
                    7 => 2,
                    8 if frame < 25 => 24,
                    8 => 8,
                    _ => 0,
                };
                let pressed = if matches!(case, 2 | 3 | 6 | 8) && frame == 0 {
                    16
                } else {
                    0
                };
                player
                    .step(&mut level, &mut blocks, held, pressed, 400 * 256, 0)
                    .unwrap();
                let Some(line) = expected else { continue };
                let mut values = line.split(',');
                let expected_case: i32 = values.next().unwrap().parse().unwrap();
                let expected_frame: i32 = values.next().unwrap().parse().unwrap();
                if (case, frame) != (expected_case, expected_frame) {
                    continue;
                }
                // Host Lua uses doubles. Limit drift to 1/16 pixel while checking
                // source's control/animation/collision branches exactly.
                for actual in [player.x, player.y, player.dx, player.dy] {
                    let value: f64 = values.next().unwrap().parse().unwrap();
                    let reference = (value * f64::from(ONE)) as i32;
                    assert!(
                        (actual - reference).abs() <= ONE / 16,
                        "case {case}, frame {frame}: {actual} vs {reference}"
                    );
                }
                assert_eq!(
                    player.grounded,
                    values.next() == Some("1"),
                    "case {case}, frame {frame}"
                );
                assert_eq!(
                    player.flip_x,
                    values.next() == Some("1"),
                    "case {case}, frame {frame}"
                );
                assert_eq!(
                    player.sprite,
                    values.next().unwrap().parse::<u8>().unwrap(),
                    "case {case}, frame {frame}"
                );
                let top: i16 = values.next().unwrap().parse().unwrap();
                assert_eq!(player.top_sprite.map(i16::from).unwrap_or(-1), top);
                assert_eq!(player.height, values.next().unwrap().parse::<u8>().unwrap());
                assert_eq!(player.crouch, values.next() == Some("1"));
                expected = lines.next();
                checkpoints += 1;
            }
        }
        assert!(expected.is_none(), "Not all Lua checkpoints consumed");
        assert_eq!(checkpoints, 81);
    }
}
