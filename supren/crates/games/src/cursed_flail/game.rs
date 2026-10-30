/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cursed Flail update-side state. Names and frame math follow the Lua cart.

use crate::input::GameControls;
use crate::input::RawButtons;
use crate::pico8::Pico8;
use crate::pico8::math::{p8_atan2, p8_mid, p8_rnd, p8_sqrt};
use supren_no_panic::no_panic;

use super::actors::{Actor, MAX_ACTORS, MAX_PARTICLES, Particle};
use super::data::MapRam;

const HALF_ROOT: f32 = 0.70710677;
const FLAIL_LAUNCH_DISTANCE: f32 = 48.0;
const FLAIL_CHAIN_DISTANCE: f32 = 40.0;

#[derive(Clone, Copy)]
pub struct Room {
    pub id: usize,
    pub mx: i32,
    pub my: i32,
    pub mw: i32,
    pub mh: i32,
    pub px: i32,
    pub py: i32,
    pub pdir: i32,
    pub fx: i32,
    pub fy: i32,
}

const ROOMS: [Room; 8] = [
    Room {
        id: 0,
        mx: 0,
        my: 32,
        mw: 16,
        mh: 16,
        px: 8,
        py: 14,
        pdir: 1,
        fx: 0,
        fy: 0,
    },
    Room {
        id: 1,
        mx: 0,
        my: 0,
        mw: 16,
        mh: 32,
        px: 9,
        py: 30,
        pdir: 1,
        fx: 7,
        fy: 30,
    },
    Room {
        id: 2,
        mx: 16,
        my: 0,
        mw: 16,
        mh: 16,
        px: 2,
        py: 6,
        pdir: 0,
        fx: 2,
        fy: 4,
    },
    Room {
        id: 3,
        mx: 16,
        my: 16,
        mw: 16,
        mh: 16,
        px: 5,
        py: 2,
        pdir: 3,
        fx: 3,
        fy: 2,
    },
    Room {
        id: 4,
        mx: 16,
        my: 32,
        mw: 32,
        mh: 16,
        px: 4,
        py: 2,
        pdir: 3,
        fx: 2,
        fy: 2,
    },
    Room {
        id: 5,
        mx: 32,
        my: 16,
        mw: 16,
        mh: 16,
        px: 4,
        py: 14,
        pdir: 1,
        fx: 2,
        fy: 14,
    },
    Room {
        id: 6,
        mx: 32,
        my: 0,
        mw: 16,
        mh: 16,
        px: 7,
        py: 14,
        pdir: 1,
        fx: 5,
        fy: 14,
    },
    Room {
        id: 7,
        mx: 104,
        my: 0,
        mw: 24,
        mh: 24,
        px: 13,
        py: 22,
        pdir: 1,
        fx: 11,
        fy: 22,
    },
];

#[derive(Clone, Copy)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub jump: f32,
    pub dj: f32,
    pub jump_wait: i32,
    pub dir: i32,
    pub moving: bool,
    pub sprite: i32,
    pub frame: f32,
}

#[derive(Clone, Copy)]
pub struct Flail {
    pub x: f32,
    pub y: f32,
    pub tx: f32,
    pub ty: f32,
    pub lx: f32,
    pub ly: f32,
    pub timer: i32,
    pub timer_max: i32,
    pub launch: i32,
    pub mood: i32,
    pub fall: i32,
    pub distance: f32,
}

pub struct CursedFlailGame {
    pub map: MapRam,
    pub room: Room,
    pub player: Player,
    pub flail: Flail,
    pub show_flail: bool,
    pub show_controls: bool,
    pub show_title: bool,
    pub ending: bool,
    pub idle: i32,
    pub transition: i32,
    pub transition_x: f32,
    pub transition_y: f32,
    pub respawning: bool,
    pub advancing: bool,
    pub player_death: bool,
    pub flail_death: bool,
    pub death_type: i32,
    pub shake: f32,
    pub camera_x: f32,
    pub camera_y: f32,
    pub title_wait: i32,
    pub intro_wait: i32,
    pub logo_wait: i32,
    pub tip1_wait: i32,
    pub tip2_wait: i32,
    pub tip3_wait: i32,
    pub switch_wait: i32,
    pub boss_start: bool,
    pub has_enemies: bool,
    pub actors: heapless::Vec<Actor, MAX_ACTORS>,
    pub parts: heapless::Vec<Particle, MAX_PARTICLES>,
    pub overparts: heapless::Vec<Particle, MAX_PARTICLES>,
    pub rng: crate::pico8::math::Pico8Rng,
    pub pending_sfx: Option<u8>,
    pub pending_music: Option<i16>,
}

impl CursedFlailGame {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[inline(never)]
    #[no_panic]
    pub unsafe fn init_in_place(destination: *mut Self, seed: u64) {
        let mut rng = crate::pico8::math::Pico8Rng::new();
        rng.srand(seed as u32);
        unsafe {
            core::ptr::addr_of_mut!((*destination).map).write(MapRam::from_rom());
            core::ptr::addr_of_mut!((*destination).room).write(ROOMS[0]);
            core::ptr::addr_of_mut!((*destination).player).write(Player {
                x: 0.0,
                y: 0.0,
                speed: 1.25,
                jump: 0.0,
                dj: 0.0,
                jump_wait: 0,
                dir: 1,
                moving: false,
                sprite: 34,
                frame: 0.0,
            });
            core::ptr::addr_of_mut!((*destination).flail).write(Flail {
                x: 0.0,
                y: 0.0,
                tx: 0.0,
                ty: 0.0,
                lx: 0.0,
                ly: 0.0,
                timer: 0,
                timer_max: 25,
                launch: 0,
                mood: 0,
                fall: 0,
                distance: 0.0,
            });
            core::ptr::addr_of_mut!((*destination).show_flail).write(false);
            core::ptr::addr_of_mut!((*destination).show_controls).write(true);
            core::ptr::addr_of_mut!((*destination).show_title).write(false);
            core::ptr::addr_of_mut!((*destination).ending).write(false);
            core::ptr::addr_of_mut!((*destination).idle).write(0);
            core::ptr::addr_of_mut!((*destination).transition).write(30);
            core::ptr::addr_of_mut!((*destination).transition_x).write(64.0);
            core::ptr::addr_of_mut!((*destination).transition_y).write(52.0);
            core::ptr::addr_of_mut!((*destination).respawning).write(false);
            core::ptr::addr_of_mut!((*destination).advancing).write(false);
            core::ptr::addr_of_mut!((*destination).player_death).write(false);
            core::ptr::addr_of_mut!((*destination).flail_death).write(false);
            core::ptr::addr_of_mut!((*destination).death_type).write(0);
            core::ptr::addr_of_mut!((*destination).shake).write(0.0);
            core::ptr::addr_of_mut!((*destination).camera_x).write(0.0);
            core::ptr::addr_of_mut!((*destination).camera_y).write(0.0);
            core::ptr::addr_of_mut!((*destination).title_wait).write(0);
            core::ptr::addr_of_mut!((*destination).intro_wait).write(0);
            core::ptr::addr_of_mut!((*destination).logo_wait).write(80);
            core::ptr::addr_of_mut!((*destination).tip1_wait).write(0);
            core::ptr::addr_of_mut!((*destination).tip2_wait).write(0);
            core::ptr::addr_of_mut!((*destination).tip3_wait).write(0);
            core::ptr::addr_of_mut!((*destination).switch_wait).write(0);
            core::ptr::addr_of_mut!((*destination).boss_start).write(false);
            core::ptr::addr_of_mut!((*destination).has_enemies).write(false);
            core::ptr::addr_of_mut!((*destination).actors).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).parts).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).overparts).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).rng).write(rng);
            core::ptr::addr_of_mut!((*destination).pending_sfx).write(None);
            core::ptr::addr_of_mut!((*destination).pending_music).write(Some(6));
            (*destination).load_room(false);
        }
    }

    #[no_panic]
    pub fn new(seed: u64) -> Self {
        let mut rng = crate::pico8::math::Pico8Rng::new();
        rng.srand(seed as u32);
        let mut game = Self {
            map: MapRam::from_rom(),
            room: ROOMS[0],
            player: Player {
                x: 0.0,
                y: 0.0,
                speed: 1.25,
                jump: 0.0,
                dj: 0.0,
                jump_wait: 0,
                dir: 1,
                moving: false,
                sprite: 34,
                frame: 0.0,
            },
            flail: Flail {
                x: 0.0,
                y: 0.0,
                tx: 0.0,
                ty: 0.0,
                lx: 0.0,
                ly: 0.0,
                timer: 0,
                timer_max: 25,
                launch: 0,
                mood: 0,
                fall: 0,
                distance: 0.0,
            },
            show_flail: false,
            show_controls: true,
            show_title: false,
            ending: false,
            idle: 0,
            transition: 30,
            transition_x: 64.0,
            transition_y: 52.0,
            respawning: false,
            advancing: false,
            player_death: false,
            flail_death: false,
            death_type: 0,
            shake: 0.0,
            camera_x: 0.0,
            camera_y: 0.0,
            title_wait: 0,
            intro_wait: 0,
            logo_wait: 80,
            tip1_wait: 0,
            tip2_wait: 0,
            tip3_wait: 0,
            switch_wait: 0,
            boss_start: false,
            has_enemies: false,
            actors: heapless::Vec::new(),
            parts: heapless::Vec::new(),
            overparts: heapless::Vec::new(),
            rng,
            pending_sfx: None,
            pending_music: Some(6),
        };
        game.load_room(false);
        game
    }

    /// Restart without constructing a full game temporary on task stack.
    #[no_panic]
    fn restart_preserving_rng(&mut self) {
        let rng = self.rng;
        let destination = self as *mut Self;
        unsafe {
            // SAFETY: all fields are initialized; game owns only heapless
            // vectors, which are safely dropped before in-place rebuild.
            core::ptr::drop_in_place(destination);
            Self::init_in_place(destination, 0);
        }
        self.rng = rng;
    }

    #[no_panic]
    pub fn load_room(&mut self, next: bool) {
        if next {
            if self.room.id + 1 >= ROOMS.len() {
                self.pending_music = Some(-1);
                self.ending = true;
                self.logo_wait = 0;
                return;
            }
            self.room = ROOMS[self.room.id + 1];
        } else {
            self.map.reset();
        }
        let r = self.room;
        self.player.x = r.px as f32 * 8.0;
        self.player.y = r.py as f32 * 8.0 + 3.0;
        self.player.dir = r.pdir;
        self.player.sprite = match r.pdir {
            1 => 34,
            3 => 32,
            _ => 36,
        };
        self.player.jump = 0.0;
        self.flail.x = r.fx as f32 * 8.0;
        self.flail.y = r.fy as f32 * 8.0;
        self.flail.tx = self.flail.x;
        self.flail.ty = self.flail.y;
        self.flail.lx = self.flail.x;
        self.flail.ly = self.flail.y;
        self.flail.distance = 0.0;
        self.flail.mood = 1;
        self.flail.fall = 0;
        self.idle = 0;
        self.tip1_wait = 0;
        self.tip2_wait = 0;
        self.player_death = false;
        self.flail_death = false;
        self.death_type = 0;
        self.has_enemies = self.room.id != 0;
        if self.room.id == 0 {
            self.show_flail = false;
        } else {
            self.flail.timer = -30;
            self.flail.launch = 0;
        }
        if self.room.id == 7 && !self.boss_start {
            self.boss_start = true;
            self.pending_music = Some(0);
        }
        super::actors::spawn_room_actors(self);
    }

    #[no_panic]
    pub fn distance(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
        p8_sqrt((x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1))
    }

    #[no_panic]
    fn any_button(raw: RawButtons) -> bool {
        raw.left
            || raw.right
            || raw.up
            || raw.down
            || raw.center
            || raw.a
            || raw.b
            || raw.x
            || raw.y
            || raw.start
    }

    #[no_panic]
    fn flag(&self, rx: f32, ry: f32, flag: u8) -> bool {
        let tile = self.map.get(
            self.room.mx + (rx as i32).div_euclid(8),
            self.room.my + (ry as i32).div_euclid(8),
        );
        MapRam::flags(tile) & (1 << flag) != 0
    }

    #[no_panic]
    fn collide(&self, x: f32, y: f32, w: f32, h: f32, flag: u8, every: bool) -> bool {
        let ww = w / 2.0;
        let hh = h / 2.0;
        let points = [
            (x, y - hh),
            (x - ww, y),
            (x + ww - 1.0, y),
            (x, y + hh - 1.0),
            (x - ww, y - hh),
            (x + ww - 1.0, y - hh),
            (x - ww, y + hh - 1.0),
            (x + ww - 1.0, y + hh - 1.0),
        ];
        let mut result = every;
        for &(px, py) in &points {
            let hit = self.flag(px, py, flag);
            if every {
                result &= hit;
            } else {
                result |= hit;
            }
        }
        result
    }

    #[no_panic]
    fn check_move(&self, x: f32, y: f32, dx: f32, dy: f32, w: f32, h: f32) -> (f32, f32, bool) {
        let mut enddx = dx;
        let mut enddy = dy;
        let mut hit = false;
        if self.collide(x + dx, y + dy, w, h, 0, false) {
            if self.collide(x + dx, y, w, h, 0, false) {
                enddx = 0.0;
                hit = true;
            }
            if self.collide(x, y + dy, w, h, 0, false) {
                enddy = 0.0;
                hit = true;
            }
        }
        (enddx, enddy, hit)
    }

    #[no_panic]
    pub fn respawn(&mut self, player: bool, death_type: i32) {
        if self.player_death || self.flail_death {
            return;
        }
        if player {
            self.player_death = true;
            self.transition_x = self.player.x;
            self.transition_y = self.player.y - 4.0;
        } else {
            self.flail_death = true;
            self.transition_x = self.flail.x;
            self.transition_y = self.flail.y;
        }
        self.respawning = true;
        self.death_type = death_type;
        self.transition = 60;
        self.flail.mood = 0;
        self.flail.launch = 0;
        self.flail.timer = 0;
        self.player.frame = 0.0;
    }

    #[no_panic]
    pub fn next_room(&mut self) {
        self.advancing = true;
        self.transition = 60;
        self.transition_x = self.player.x;
        self.transition_y = self.player.y - 4.0;
    }

    #[inline(never)]
    #[no_panic]
    fn update_transition(&mut self) {
        if self.death_type == 1 {
            let distance =
                Self::distance(self.player.x, self.player.y, self.flail.x, self.flail.y).max(1.0);
            let xstep = 2.0 * (self.flail.x - self.player.x) / distance;
            let ystep = 2.0 * (self.flail.y - self.player.y) / distance;
            if self.player_death {
                self.player.sprite = if self.transition < 50 {
                    27
                } else if self.transition < 55 {
                    23
                } else {
                    22
                };
                let px = self.player.x - 1.0;
                let py = self.player.y - 1.0;
                let target_x = (px as i32).div_euclid(8) * 8 + 4;
                let target_y = (py as i32).div_euclid(8) * 8 + 6;
                self.player.x -= (px - target_x as f32) / 2.0;
                self.player.y -= (py - target_y as f32) / 2.0;
                let (dx, dy, _) =
                    self.check_move(self.flail.x, self.flail.y, -xstep, -ystep, 7.5, 7.5);
                self.flail.x += dx;
                self.flail.y += dy;
            }
            if self.flail_death {
                self.flail.fall = if self.transition < 50 {
                    3
                } else if self.transition < 55 {
                    2
                } else {
                    1
                };
                let fx = self.flail.x - 1.0;
                let fy = self.flail.y - 1.0;
                let target_x = (fx as i32).div_euclid(8) * 8 + 4;
                let target_y = (fy as i32).div_euclid(8) * 8 + 5;
                self.flail.x -= (fx - target_x as f32) / 2.0;
                self.flail.y -= (fy - target_y as f32) / 2.0;
                let (dx, dy, _) =
                    self.check_move(self.player.x, self.player.y - 1.0, xstep, ystep, 6.0, 4.0);
                self.player.x += dx;
                self.player.y += dy;
            }
        }
        self.transition -= 1;
        if self.transition == 30 {
            self.load_room(!self.respawning);
            self.transition_x = self.player.x;
            self.transition_y = self.player.y - 4.0;
        } else if self.transition <= 0 {
            self.respawning = false;
            self.advancing = false;
        }
    }

    #[inline(never)]
    #[no_panic]
    pub fn update(&mut self, c: &GameControls) {
        if self.ending {
            if self.logo_wait < 120 {
                self.logo_wait += 1;
            } else if (c.raw.a || c.a.pressed_or_repeated())
                || (c.raw.b || c.b.pressed_or_repeated())
            {
                self.restart_preserving_rng();
            }
            return;
        }

        if self.logo_wait > 0 {
            self.logo_wait -= 1;
            if self.logo_wait > 5 {
                return;
            }
        }
        self.idle = (self.idle + 1) % 60;
        if self.shake > 0.0 {
            self.shake -= 1.0;
            if self.shake > 12.0 {
                self.shake = 12.0;
            }
        }
        self.tip1_wait = (self.tip1_wait - 1).max(0);
        self.tip2_wait = (self.tip2_wait - 1).max(0);
        self.tip3_wait = (self.tip3_wait - 1).max(0);
        self.switch_wait = (self.switch_wait - 1).max(0);

        if self.idle % 5 == 0 {
            for mx in self.room.mx..=self.room.mx + self.room.mw {
                for my in self.room.my..=self.room.my + self.room.mh {
                    let tile = self.map.get(mx, my);
                    if MapRam::flags(tile) & (1 << 6) != 0 {
                        let next = if tile % 2 == 1 { tile - 2 } else { tile + 1 };
                        self.map.set(mx, my, next);
                    }
                }
            }
        }

        super::actors::update_particles(self);

        if self.transition > 0 {
            self.update_transition();
            return;
        }

        if self.has_enemies && self.actors.is_empty() {
            self.has_enemies = false;
            super::actors::unlock_blocks(self);
        }

        if self.player.jump_wait > 0 {
            self.player.jump_wait -= 1;
        }
        if self.player.jump > 0.0 {
            self.player.jump += self.player.dj;
            self.player.dj -= 0.5;
            if self.player.jump <= 0.0 {
                self.player.jump = 0.0;
                self.player.jump_wait = 3;
            }
        }

        if self.intro_wait > 0 {
            self.intro_wait -= 1;
            self.player.y += 1.5;
            self.flail.y += 1.0;
            self.flail.mood = match self.intro_wait {
                18 | 10 => 1,
                16 => 0,
                8 => 2,
                _ => self.flail.mood,
            };
            if self.intro_wait <= 0 {
                self.tip1_wait = 90;
            }
            return;
        }

        if self.show_title {
            self.player.x = 64.0;
            self.player.sprite = 40;
            self.title_wait += 1;
            if self.title_wait >= 90 && Self::any_button(c.raw) {
                self.show_title = false;
                self.shake = 8.0;
                self.intro_wait = 20;
                self.flail.x = 64.0;
                self.flail.y = 32.0;
                self.flail.tx = 64.0;
                self.flail.ty = 96.0;
                self.flail.lx = 64.0;
                self.flail.ly = 32.0;
                self.flail.mood = 2;
                self.show_flail = true;
                self.player.dir = 1;
                self.player.sprite = 34;
                self.player.jump = 4.0;
                self.player.dj = 3.0;
                self.pending_sfx = Some(10);
            }
            if self.title_wait > 35 {
                let angle_offset = self.idle as f32 / 30.0;
                for i in 0..4 {
                    super::actors::spawn_curse(self, 64.0, 31.0, i as f32 / 4.0 + angle_offset);
                }
            }
            return;
        }

        let raw = c.raw;
        let mut dx = 0.0;
        let mut dy = 0.0;
        if raw.left {
            dx -= 1.0;
        }
        if raw.right {
            dx += 1.0;
        }
        if raw.up {
            dy -= 1.0;
        }
        if raw.down {
            dy += 1.0;
        }
        if dx != 0.0 && dy != 0.0 {
            dx *= HALF_ROOT;
            dy *= HALF_ROOT;
        }
        let (dx, dy, _) = self.check_move(
            self.player.x,
            self.player.y - 1.0,
            dx * self.player.speed,
            dy * self.player.speed,
            6.0,
            4.0,
        );
        let flail_distance = Self::distance(
            self.player.x,
            self.player.y - 2.0,
            self.flail.x,
            self.flail.y,
        );
        self.flail.distance = flail_distance;
        if !self.show_flail || flail_distance < FLAIL_CHAIN_DISTANCE {
            self.player.x += dx;
            self.player.y += dy;
        } else {
            let (nudge_x, nudge_y, _) = self.check_move(
                self.flail.x,
                self.flail.y,
                (self.player.x - self.flail.x) / flail_distance,
                (self.player.y - self.flail.y - 2.0) / flail_distance,
                7.5,
                7.5,
            );
            self.flail.x += nudge_x;
            self.flail.y += nudge_y;
            let new_distance = Self::distance(
                self.player.x,
                self.player.y - 2.0,
                self.flail.x,
                self.flail.y,
            );
            self.flail.distance = new_distance;
            if new_distance >= FLAIL_CHAIN_DISTANCE {
                let (nudge_x, nudge_y, _) = self.check_move(
                    self.player.x,
                    self.player.y - 1.0,
                    (self.flail.x - self.player.x) / new_distance,
                    (self.flail.y - self.player.y - 2.0) / new_distance,
                    6.0,
                    4.0,
                );
                self.player.x += nudge_x;
                self.player.y += nudge_y;
            }
        }
        if self.player.x <= 4.0
            || self.player.x >= self.room.mw as f32 * 8.0 - 4.0
            || self.player.y <= 6.0
            || self.player.y >= self.room.mh as f32 * 8.0 - 1.0
        {
            self.next_room();
        }
        if ((raw.a || c.a.pressed_or_repeated()) || (raw.b || c.b.pressed_or_repeated()))
            && self.player.jump_wait <= 0
            && self.player.jump <= 0.0
        {
            self.player.jump = 3.0;
            self.player.dj = 2.5;
            self.pending_sfx = Some(10);
        }

        if self.player.jump <= 0.0 {
            if self.show_flail {
                for i in 0..4 {
                    let f = i as f32 / 4.0;
                    let fx = self.flail.lx + f * (self.flail.x - self.flail.lx);
                    let fy = self.flail.ly + f * (self.flail.y - self.flail.ly);
                    if self.player.x.max(fx - 6.0) == self.player.x.min(fx + 5.0)
                        && self.player.y.max(fy - 4.0) == self.player.y.min(fy + 8.0)
                    {
                        self.respawn(true, 2);
                        self.shake += 12.0;
                        return;
                    }
                }
            }
            if self.collide(self.player.x, self.player.y - 1.0, 4.0, 5.0, 7, true) {
                self.respawn(true, 1);
                return;
            }
        }
        self.player.moving = dx != 0.0 || dy != 0.0;
        if self.player.moving {
            self.player.dir = ((p8_atan2(dx, dy) * 4.0 + 0.125) as i32).rem_euclid(4);
            self.player.sprite = match self.player.dir {
                1 => 34,
                3 => 32,
                _ => 36,
            };
            self.player.frame = (self.player.frame + 0.25) % 4.0;
        } else {
            self.player.frame = 0.0;
        }

        self.update_flail();
        super::actors::update_actors(self);
        self.update_room_intro();
    }

    #[no_panic]
    fn update_room_intro(&mut self) {
        if self.room.id == 0 && self.player.y < 88.0 {
            self.show_controls = false;
        }
        if self.show_flail && self.room.id == 0 && self.player.y < 32.0 {
            self.tip2_wait = 10;
        }
        if self.room.id == 7
            && self.player.y < 12.0
            && self.player.x >= 96.0
            && self.player.x <= 112.0
        {
            self.next_room();
        }
    }

    #[no_panic]
    fn update_flail(&mut self) {
        if !self.show_flail {
            self.flail.x = self.player.x;
            self.flail.y = self.player.y;
            if self.room.id == 0
                && !self.show_title
                && self.player.x >= 57.0
                && self.player.x <= 69.0
                && self.player.y >= 44.0
                && self.player.y <= 54.0
            {
                self.show_title = true;
                self.title_wait = 0;
                self.pending_sfx = Some(3);
            }
            if self.show_title {
                self.title_wait += 1;
                if self.title_wait >= 90 && self.rng.random(1) == 0 {
                    // Source emits four curse particles here. Particle state
                    // is added in actors.rs; keep timing in this branch.
                }
            }
            return;
        }

        let pfd =
            Self::distance(self.player.x, self.player.y, self.flail.x, self.flail.y).max(0.001);
        if self.flail.launch > 0 {
            let (dx, dy, hit) = self.check_move(
                self.flail.x,
                self.flail.y,
                (self.flail.tx - self.flail.x) / 8.0,
                (self.flail.ty - self.flail.y) / 8.0,
                7.5,
                7.5,
            );
            self.flail.lx = self.flail.x;
            self.flail.ly = self.flail.y;
            self.flail.x = p8_mid(0.0, self.flail.x + dx, self.room.mw as f32 * 8.0);
            self.flail.y = p8_mid(0.0, self.flail.y + dy, self.room.mh as f32 * 8.0);
            if hit {
                if self.flail.mood > 0 {
                    self.flail.mood = 0;
                    self.shake += 4.0;
                    self.pending_sfx = Some(4 + self.rng.random(3) as u8);
                }
                super::actors::break_blocks(self);
                self.flail.launch -= 7;
                self.flail.timer -= 7;
            }
            self.flail.launch -= 1;
            if self.flail.launch <= 0 {
                self.flail.mood = 1;
            }
        } else {
            if self.collide(self.flail.x, self.flail.y, 4.0, 4.0, 7, true) {
                self.respawn(false, 1);
                return;
            }
            self.flail.timer += 1;
            if self.flail.timer == self.flail.timer_max - 10 {
                self.pending_sfx = Some(12);
            }
            if self.flail.timer == self.flail.timer_max - 15 {
                self.flail.mood = 2;
            }
            if self.flail.timer > self.flail.timer_max {
                self.flail.tx =
                    self.flail.x + FLAIL_LAUNCH_DISTANCE * (self.player.x - self.flail.x) / pfd;
                self.flail.ty =
                    self.flail.y + FLAIL_LAUNCH_DISTANCE * (self.player.y - self.flail.y) / pfd;
                self.flail.timer = 0;
                self.flail.launch = 40;
                self.pending_sfx = Some(16);
            }
        }
    }

    #[no_panic]
    pub fn draw_room<S: Pico8>(&self, screen: &mut S) {
        for y in 0..self.room.mh {
            for x in 0..self.room.mw {
                let tile = self.map.get(self.room.mx + x, self.room.my + y);
                if tile != 0 {
                    screen.spr(tile as i32, x * 8, y * 8, 1, 1, false, false);
                }
            }
        }
    }

    #[no_panic]
    pub fn prepare_camera(&mut self) {
        let pfdx = self.flail.x - self.player.x;
        let pfdy = self.flail.y - self.player.y;
        let target_x = p8_mid(
            0.0,
            self.player.x - 63.0 + pfdx / 4.0,
            self.room.mw as f32 * 8.0 - 128.0,
        );
        let target_y = p8_mid(
            0.0,
            self.player.y - 67.0 + pfdy / 4.0,
            self.room.mh as f32 * 8.0 - 128.0,
        );
        self.camera_x += (target_x - self.camera_x) / 2.0;
        self.camera_y += (target_y - self.camera_y) / 2.0;
    }

    #[no_panic]
    pub fn random_shake(&mut self) -> (i32, i32) {
        (
            p8_rnd(&mut self.rng, self.shake) as i32 - (self.shake / 2.0) as i32,
            p8_rnd(&mut self.rng, self.shake) as i32 - (self.shake / 2.0) as i32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::ButtonAction;

    #[test]
    fn fresh_game_matches_cart_start_room() {
        let game = CursedFlailGame::new(1);
        assert_eq!(game.room.id, 0);
        assert_eq!(game.player.x, 64.0);
        assert_eq!(game.player.y, 115.0);
        assert!(!game.show_flail);
        assert_eq!(game.flail.mood, 1);
    }

    #[test]
    fn current_room_reload_restores_mutated_map() {
        let mut game = CursedFlailGame::new(1);
        let tile = game.map.get(game.room.mx, game.room.my);
        game.map
            .set(game.room.mx, game.room.my, tile.wrapping_add(1));
        game.load_room(false);
        assert_eq!(game.map.get(game.room.mx, game.room.my), tile);
    }

    #[test]
    fn room_advance_loads_next_room_after_transition() {
        let mut game = CursedFlailGame::new(1);
        game.logo_wait = 0;
        game.next_room();
        for _ in 0..30 {
            game.update(&GameControls::default());
        }
        assert_eq!(game.room.id, 1);
        assert_eq!(game.player.x, 72.0);
    }

    #[test]
    fn cart_rooms_spawn_expected_actor_markers() {
        let mut game = CursedFlailGame::new(1);
        for expected_room in 1..=7 {
            game.load_room(true);
            assert_eq!(game.room.id, expected_room);
            let enemies = game
                .actors
                .iter()
                .filter(|actor| actor.kind == super::super::actors::ActorKind::Enemy)
                .count();
            let bosses = game
                .actors
                .iter()
                .filter(|actor| actor.kind == super::super::actors::ActorKind::Boss)
                .count();
            assert_eq!(
                enemies,
                if expected_room == 5 || expected_room == 6 {
                    2
                } else {
                    0
                }
            );
            assert_eq!(bosses, usize::from(expected_room == 7));
        }
    }

    #[test]
    fn ending_restart_returns_to_room_zero() {
        let mut game = CursedFlailGame::new(1);
        game.room = ROOMS[7];
        game.ending = true;
        game.logo_wait = 120;
        let controls = GameControls {
            a: ButtonAction::Pressed,
            raw: RawButtons {
                a: true,
                ..RawButtons::default()
            },
            ..GameControls::default()
        };
        game.update(&controls);
        assert_eq!(game.room.id, 0);
        assert!(!game.ending);
    }

    #[test]
    fn flail_intro_replays_source_mood_beats() {
        let mut game = CursedFlailGame::new(1);
        game.logo_wait = 0;
        game.transition = 0;
        game.show_flail = true;
        game.intro_wait = 20;
        game.flail.mood = 2;
        let controls = GameControls::default();
        for _ in 0..2 {
            game.update(&controls);
        }
        assert_eq!(game.intro_wait, 18);
        assert_eq!(game.flail.mood, 1);
        game.update(&controls);
        assert_eq!(game.intro_wait, 17);
        game.update(&controls);
        assert_eq!(game.intro_wait, 16);
        assert_eq!(game.flail.mood, 0);
    }

    #[test]
    fn flail_breaks_blocks_and_switches_debounce() {
        let mut game = CursedFlailGame::new(1);
        let mx = game.room.mx;
        let my = game.room.my;
        game.map.set(mx, my, 57);
        game.flail.x = 4.0;
        game.flail.y = 4.0;
        crate::cursed_flail::actors::break_blocks(&mut game);
        assert_eq!(game.map.get(mx, my), 43);

        game.map.set(mx, my, 196);
        game.switch_wait = 0;
        crate::cursed_flail::actors::toggle_switch(&mut game);
        assert_eq!(game.map.get(mx, my), 197);
        crate::cursed_flail::actors::toggle_switch(&mut game);
        assert_eq!(game.map.get(mx, my), 197);
    }

    #[test]
    fn enemy_clear_unlocks_on_following_tick() {
        let mut game = CursedFlailGame::new(1);
        game.room = ROOMS[5];
        game.load_room(false);
        game.has_enemies = true;
        game.actors.clear();
        game.map.set(game.room.mx, game.room.my, 211);
        game.logo_wait = 0;
        game.transition = 0;
        game.update(&GameControls::default());
        assert_eq!(game.map.get(game.room.mx, game.room.my), 43);
        assert!(!game.has_enemies);
    }

    #[test]
    fn boss_dies_on_four_flail_hits() {
        let mut game = CursedFlailGame::new(1);
        game.room = ROOMS[7];
        game.load_room(false);
        game.player.x = -20.0;
        game.player.y = -20.0;
        game.flail.x = 96.0;
        game.flail.y = 144.0;
        for hit in 1..=4 {
            game.actors[0].inv = false;
            game.flail.x = game.actors[0].x;
            game.flail.y = game.actors[0].y - 6.0;
            crate::cursed_flail::actors::update_actors(&mut game);
            if hit < 4 {
                assert_eq!(game.actors.len(), 1);
                assert_eq!(game.actors[0].hits, hit);
            }
        }
        assert!(game.actors.is_empty());
        assert_eq!(game.overparts.len(), 16);
    }

    #[test]
    fn hazard_respawn_starts_pull_transition() {
        let mut game = CursedFlailGame::new(1);
        game.player.frame = 3.0;
        game.respawn(true, 1);
        assert!(game.respawning);
        assert!(game.player_death);
        assert_eq!(game.death_type, 1);
        assert_eq!(game.transition, 60);
        assert_eq!(game.player.frame, 0.0);
    }

    #[test]
    fn chest_title_requires_wait_then_any_button() {
        let mut game = CursedFlailGame::new(1);
        game.logo_wait = 0;
        game.transition = 0;
        game.player.x = 64.0;
        game.player.y = 49.0;
        game.update(&GameControls::default());
        assert!(game.show_title);
        for _ in 0..90 {
            game.update(&GameControls::default());
        }
        let mut controls = GameControls::default();
        controls.raw.a = true;
        game.update(&controls);
        assert!(game.show_flail);
        assert_eq!(game.intro_wait, 20);
    }
}
