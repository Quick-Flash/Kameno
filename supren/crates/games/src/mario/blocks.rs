/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `fi`, `d3`, `t8`, and block-spawned actors in captured-count `tg` order.
//! Powerup collection, Goomba avoidance, and block/fireball defeat use `tn` order.

use super::{
    actors::ActorStore,
    data,
    level::{Level, Tile},
    player::{ONE, Player, decimal, multiply},
};
use supren_no_panic::no_panic;

// One upward block hit per frame: collision sets dy=0 before next probe.
// Lifetimes bound bumps (9), coins (24), and coin numbers (48). Each item
// block creates at most one persistent item/timer; verified maximum is eight.
// Collection may append eight score actors before consumed items are removed.
// Four debris per hit; slowest shard exits y<=255 within 138 active updates.
// Cached count lags birth; growth clears cache with projectiles still alive.
// Only mushroom/flower blocks permit return to fire form. Generated composed
// maps bound these separately from coins, stars, lives, and vines.
// Explosions survive five updates plus birth/removal. Across six active frames,
// at most six active-frame births plus MAX_GROWTH_ITEMS growth-entry births
// join pool.
// Bumps occupy distinct 8px grid cells: tile clears until bump expires.
// Their projected Y offsets stay in [-5,2]px during the nine-frame motion.
// A 4x4 fireball overlapping 8x8 bumps can reach at most two columns and
// three rows (12px collision span + 7px motion < 24px), hence six bumps.
// Each unique projectile can explode against three walls, six bumps, and
// at most MAX_FIREBALLS-1 other projectiles in its destruction frame. The
// six-frame birth total bounds surviving explosions, not simultaneous
// projectiles: cdt=0 targets remain until this update ends, then disappear.
// Goomba phase: reserve every map spawn attempt plus one score/explosion each.
// Other enemies and live spawn integration need new bounds.
const MAX_FIREBALLS: usize = 4 + data::MAX_GROWTH_ITEMS;
const MAX_BUMP_COLLISIONS: usize = 6;
const EXPLOSION_PROJECTILES: usize = MAX_FIREBALLS + 6 + data::MAX_GROWTH_ITEMS;
pub(super) const MAX_EXPLOSIONS: usize =
    EXPLOSION_PROJECTILES * (3 + MAX_BUMP_COLLISIONS + MAX_FIREBALLS - 1);
pub(super) const MAX_DEBRIS: usize = 4 * 138;
pub const MAX_ACTORS: usize = 9
    + 24
    + 48
    + 2 * data::MAX_BLOCK_ITEMS
    + MAX_DEBRIS
    + MAX_FIREBALLS
    + MAX_EXPLOSIONS
    + 3 * data::MAX_SPAWN_ATTEMPTS
    + 8; // Flag score, six fireworks, and post-clear time-bonus floaty.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockError {
    TooManyActors,
    TooManySounds,
    TooManyTracks,
    TooManyAudioCommands,
    InvalidFlagScore,
    MissingScoreTarget,
    MissingActor,
    MissingScalePartner,
    InvalidHammerJump,
    UnsupportedActor(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct Sound {
    pub id: u8,
    pub channel: u8,
}

pub(super) const NO_BOUNCE: i32 = i32::MIN;
const GRAVITIES: [i32; 8] = [
    0,
    decimal(2, 10),
    ONE / 4,
    decimal(3, 10),
    decimal(35, 100),
    ONE / 2,
    decimal(7, 10),
    ONE,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor {
    pub id: u8,
    // Sparse source attributes share three words by actor type. Bowser uses
    // center/drift/timers; scales use center/origin/rope; shells use bounce/
    // chain/wings. Keeping separate fields left only 240 bytes of core-0 stack.
    aux: [i32; 3],
    second: u8,
    pub x: i32,
    // Source spawn xv/yv/group and NPC HP each fit one nibble. Asset builder
    // and setters reject overflow instead of silently truncating values.
    attributes: u16,
    pub y: i32,
    pub dx: i32,
    pub dy: i32,
    pub sprite: u8,
    state: u8,
    pub age: u16,
    // 11 source flag bits, 10 countdown bits (value + 2), 5 width bits,
    // 2 layer bits (value + 1), and 2 Bowser upper-sprite states.
    metadata: u32,
}

impl Actor {
    /// All-zero actor: what a stale pool index reads as.
    pub(super) const BLANK: Self = Self {
        id: 0,
        aux: [0; 3],
        second: 0,
        x: 0,
        attributes: 0,
        y: 0,
        dx: 0,
        dy: 0,
        sprite: 0,
        state: 0,
        age: 0,
        metadata: 0,
    };
}

/// Draw-only snapshot retains every attribute except movement velocity.
/// Source snapshot is rendered once after logical state resets; never updated.
#[derive(Clone, Copy)]
pub(super) struct DrawActor {
    x: i32,
    y: i32,
    aux: [i32; 3],
    metadata: u32,
    attributes: u16,
    age: u16,
    id: u8,
    second: u8,
    sprite: u8,
    state: u8,
}

impl DrawActor {
    #[no_panic]
    pub(super) fn expand(self) -> Actor {
        Actor {
            x: self.x,
            y: self.y,
            aux: self.aux,
            metadata: self.metadata,
            attributes: self.attributes,
            age: self.age,
            id: self.id,
            second: self.second,
            sprite: self.sprite,
            state: self.state,
            dx: 0,
            dy: 0,
        }
    }
}

impl Actor {
    #[no_panic]
    pub(super) fn draw_snapshot(self) -> DrawActor {
        DrawActor {
            x: self.x,
            y: self.y,
            aux: self.aux,
            metadata: self.metadata,
            attributes: self.attributes,
            age: self.age,
            id: self.id,
            second: self.second,
            sprite: self.sprite,
            state: self.state,
        }
    }

    #[no_panic]
    pub(super) fn from_definition(
        definition: &data::BlockActorDefinition,
        x: i32,
        y: i32,
        quest: bool,
    ) -> Self {
        let id = definition.id;
        Actor {
            id,
            aux: Actor::initial_aux(definition, x, y),
            second: if id == 39 { 150 } else { 255 },
            x,
            attributes: u16::from(definition.hp) << 12,
            y,
            dx: if definition.flags & (32 << 16) != 0 {
                multiply(definition.dx, if quest { decimal(4, 10) } else { ONE / 4 })
            } else {
                definition.dx
            },
            dy: definition.dy,
            sprite: definition.sprite,
            state: 8
                | if matches!(id, 11 | 40) { 16 } else { 0 }
                | Actor::gravity_bits(definition.gravity),
            age: 0,
            metadata: Actor::initial_metadata(definition),
        }
    }
    #[no_panic]
    fn initial_metadata(definition: &data::BlockActorDefinition) -> u32 {
        let flags = definition.flags >> 13;
        debug_assert!(flags <= 0x7ff && (-2..=1021).contains(&definition.countdown));
        debug_assert!(definition.width <= 31 && (-1..=1).contains(&definition.layer));
        // Masks keep an out-of-range field (a debug assert above) out of
        // its neighbours.
        (flags & 0x7ff)
            | ((((definition.countdown + 2) as u32) & 0x3ff) << 11)
            | ((u32::from(definition.width) & 31) << 21)
            | ((((definition.layer + 1) as u32) & 3) << 26)
    }
    #[no_panic]
    pub(super) fn flags(&self) -> u16 {
        (self.metadata & 0x7ff) as u16
    }
    #[no_panic]
    pub(super) fn set_flags(&mut self, value: u16) {
        debug_assert!(value <= 0x7ff);
        self.metadata = (self.metadata & !0x7ff) | u32::from(value & 0x7ff);
    }
    #[no_panic]
    pub(super) fn countdown(&self) -> i16 {
        ((self.metadata >> 11) & 0x3ff) as i16 - 2
    }
    #[no_panic]
    pub(super) fn set_countdown(&mut self, value: i16) {
        debug_assert!((-2..=1021).contains(&value));
        self.metadata = (self.metadata & !(0x3ff << 11)) | ((((value + 2) as u32) & 0x3ff) << 11);
    }
    #[no_panic]
    pub(super) fn width(&self) -> u8 {
        ((self.metadata >> 21) & 31) as u8
    }
    #[no_panic]
    pub(super) fn set_width(&mut self, value: u8) {
        debug_assert!(value <= 31);
        self.metadata = (self.metadata & !(31 << 21)) | (u32::from(value & 31) << 21);
    }
    #[no_panic]
    pub(super) fn layer(&self) -> i8 {
        ((self.metadata >> 26) & 3) as i8 - 1
    }
    #[no_panic]
    pub(super) fn set_layer(&mut self, value: i8) {
        debug_assert!((-1..=1).contains(&value));
        self.metadata = (self.metadata & !(3 << 26)) | ((((value + 1) as u32) & 3) << 26);
    }
    #[no_panic]
    pub(super) fn xv(&self) -> u16 {
        self.attributes & 15
    }
    #[no_panic]
    pub(super) fn yv(&self) -> u16 {
        (self.attributes >> 4) & 15
    }
    #[no_panic]
    pub(super) fn group_index(&self) -> u8 {
        ((self.attributes >> 8) & 15) as u8
    }
    #[no_panic]
    pub(super) fn hp(&self) -> u8 {
        (self.attributes >> 12) as u8
    }
    #[no_panic]
    fn set_spawn_params(&mut self, group_index: u8, xv: u16, yv: u16) {
        debug_assert!(group_index <= 15 && xv <= 15 && yv <= 15);
        self.attributes = (self.attributes & 0xf000)
            | (u16::from(group_index & 15) << 8)
            | ((yv & 15) << 4)
            | (xv & 15);
    }
    #[no_panic]
    pub(super) fn set_hp(&mut self, value: u8) {
        debug_assert!(value <= 15);
        self.attributes = (self.attributes & 0x0fff) | (u16::from(value & 15) << 12);
    }
    #[cfg(test)]
    pub(super) fn set_xv(&mut self, value: u16) {
        self.set_spawn_params(self.group_index(), value, self.yv());
    }
    #[cfg(test)]
    fn set_yv(&mut self, value: u16) {
        self.set_spawn_params(self.group_index(), self.xv(), value);
    }
    #[cfg(test)]
    pub(super) fn set_group_index(&mut self, value: u8) {
        self.set_spawn_params(value, self.xv(), self.yv());
    }
    #[no_panic]
    fn gravity_bits(value: i32) -> u8 {
        let index = GRAVITIES.iter().position(|&gravity| gravity == value);
        debug_assert!(
            index.is_some(),
            "Mario gravity missing from exact value table"
        );
        (index.unwrap_or(0) as u8) << 5
    }
    #[no_panic]
    fn initial_aux(definition: &data::BlockActorDefinition, x: i32, y: i32) -> [i32; 3] {
        let mut aux = [0; 3];
        match definition.id {
            3..=8 | 20 | 33 => aux[0] = definition.bounce.unwrap_or(NO_BOUNCE),
            28 | 34..=38 | 40 => aux[0] = x,
            _ => {}
        }
        aux[1] = match definition.id {
            12 | 22 | 28 | 34..=38 => y,
            10 => -ONE,
            40 => decimal(5, 100),
            50 | 51 => -decimal(6, 10),
            _ => 0,
        };
        aux[2] = match definition.id {
            11 | 40 => 999 | (999 << 16),
            28 => y,
            _ => 0,
        };
        aux
    }

    #[no_panic]
    pub(super) fn center_x(&self) -> i32 {
        self.aux[0]
    }
    #[no_panic]
    pub(super) fn set_center_x(&mut self, value: i32) {
        if matches!(self.id, 28 | 34..=38 | 40) {
            self.aux[0] = value;
        }
    }
    #[no_panic]
    pub(super) fn origin_y(&self) -> i32 {
        self.aux[1]
    }
    #[no_panic]
    pub(super) fn set_origin_y(&mut self, value: i32) {
        if matches!(self.id, 12 | 22 | 28 | 34..=38) {
            self.aux[1] = value;
        }
    }
    #[no_panic]
    pub(super) fn rope_y(&self) -> i32 {
        self.aux[2]
    }
    #[no_panic]
    fn set_rope_y(&mut self, value: i32) {
        debug_assert_eq!(self.id, 28);
        self.aux[2] = value;
    }
    #[no_panic]
    fn drift(&self) -> i32 {
        self.aux[1]
    }
    #[no_panic]
    fn set_drift(&mut self, value: i32) {
        debug_assert!(matches!(self.id, 10 | 40 | 50 | 51));
        self.aux[1] = value;
    }
    #[no_panic]
    pub(super) fn bounce(&self) -> i32 {
        match self.id {
            3..=8 | 20 | 33 => self.aux[0],
            11 | 40 if self.state & 16 != 0 => 0,
            _ => NO_BOUNCE,
        }
    }
    #[no_panic]
    pub(super) fn set_bounce(&mut self, value: i32) {
        match self.id {
            3..=8 | 20 | 33 => self.aux[0] = value,
            11 | 40 => {
                debug_assert!(value == 0 || value == NO_BOUNCE);
                self.set_state(16, value == 0);
            }
            _ => debug_assert_eq!(value, NO_BOUNCE),
        }
    }
    #[no_panic]
    pub(super) fn timer2(&self) -> i16 {
        self.aux[2] as i16
    }
    #[no_panic]
    fn set_timer2(&mut self, value: i16) {
        debug_assert!(matches!(self.id, 11 | 40));
        self.aux[2] = ((self.aux[2] as u32 & 0xffff0000) | u32::from(value as u16)) as i32;
    }
    #[no_panic]
    pub(super) fn timer3(&self) -> i16 {
        (self.aux[2] >> 16) as i16
    }
    #[no_panic]
    fn set_timer3(&mut self, value: i16) {
        debug_assert!(matches!(self.id, 11 | 40));
        self.aux[2] = ((self.aux[2] as u32 & 0xffff) | (u32::from(value as u16) << 16)) as i32;
    }
    #[no_panic]
    pub fn chain(&self) -> u16 {
        if matches!(self.id, 3..=8) {
            self.aux[2] as u16
        } else {
            0
        }
    }
    #[no_panic]
    fn set_chain(&mut self, value: u16) {
        debug_assert!(matches!(self.id, 3..=8));
        self.aux[2] = ((self.aux[2] as u32 & 0xffff0000) | u32::from(value)) as i32;
    }
    #[no_panic]
    pub fn wings(&self) -> Option<u8> {
        let value = (self.aux[2] >> 16) as u8;
        (matches!(self.id, 3..=8) && value != 0).then_some(value)
    }
    #[no_panic]
    fn set_wings(&mut self, value: Option<u8>) {
        debug_assert!(matches!(self.id, 3..=8));
        self.aux[2] =
            ((self.aux[2] as u32 & 0xffff) | (u32::from(value.unwrap_or(0)) << 16)) as i32;
    }
    #[no_panic]
    fn bump_sprite(&self) -> u8 {
        self.aux[2] as u8
    }
    #[no_panic]
    fn set_bump_sprite(&mut self, value: u8) {
        debug_assert_eq!(self.id, 16);
        self.aux[2] = (self.aux[2] & !255) | i32::from(value);
    }
    #[no_panic]
    fn restore(&self) -> u8 {
        (self.aux[2] >> 8) as u8
    }
    #[no_panic]
    fn set_restore(&mut self, value: u8) {
        debug_assert_eq!(self.id, 16);
        self.aux[2] = (self.aux[2] & !0xff00) | (i32::from(value) << 8);
    }
    #[no_panic]
    fn palette_index(&self) -> u8 {
        self.aux[2] as u8
    }
    #[no_panic]
    fn set_palette_index(&mut self, value: u8) {
        debug_assert!(matches!(self.id, 12 | 19 | 20));
        self.aux[2] = i32::from(value);
    }
    #[no_panic]
    pub fn segments(&self) -> u8 {
        if self.id == 22 { self.aux[2] as u8 } else { 0 }
    }
    #[no_panic]
    fn set_segments(&mut self, value: u8) {
        debug_assert_eq!(self.id, 22);
        self.aux[2] = i32::from(value);
    }
    #[no_panic]
    pub fn second_sprite(&self) -> Option<u8> {
        (self.second != 255).then_some(self.second)
    }
    #[no_panic]
    pub(super) fn set_second_sprite(&mut self, value: Option<u8>) {
        debug_assert_ne!(value, Some(255));
        self.second = value.unwrap_or(255);
    }
    #[no_panic]
    pub fn upper_sprites(&self) -> Option<[u8; 2]> {
        match (self.metadata >> 28) & 3 {
            0 => None,
            1 => Some([160, 161]),
            2 => Some([162, 161]),
            _ => None,
        }
    }
    #[no_panic]
    pub(super) fn set_upper_sprites(&mut self, value: Option<[u8; 2]>) {
        let code = match value {
            None => 0,
            Some([160, 161]) => 1,
            Some([162, 161]) => 2,
            _ => panic!("Mario upper sprites missing from exact value table"),
        };
        self.metadata = (self.metadata & !(3 << 28)) | (code << 28);
    }
    #[no_panic]
    fn set_state(&mut self, bit: u8, value: bool) {
        if value {
            self.state |= bit;
        } else {
            self.state &= !bit;
        }
    }
    #[no_panic]
    pub fn loaded(&self) -> bool {
        self.state & 1 != 0
    }
    #[no_panic]
    pub(super) fn set_loaded(&mut self, value: bool) {
        self.set_state(1, value);
    }
    #[no_panic]
    pub fn flip_x(&self) -> bool {
        self.state & 2 != 0
    }
    #[no_panic]
    pub(super) fn set_flip_x(&mut self, value: bool) {
        self.set_state(2, value);
    }
    #[no_panic]
    pub fn flip_y(&self) -> bool {
        self.state & 4 != 0
    }
    #[no_panic]
    pub(super) fn set_flip_y(&mut self, value: bool) {
        self.set_state(4, value);
    }
    #[no_panic]
    pub fn grounded(&self) -> bool {
        self.state & 8 != 0
    }
    #[no_panic]
    pub(super) fn set_grounded(&mut self, value: bool) {
        self.set_state(8, value);
    }
    #[no_panic]
    pub(super) fn gravity(&self) -> i32 {
        GRAVITIES[usize::from(self.state >> 5)]
    }

    #[no_panic]
    pub(super) fn set_gravity(&mut self, value: i32) {
        self.state = (self.state & 31) | Self::gravity_bits(value);
    }

    #[no_panic]
    pub fn definition(&self) -> &'static data::BlockActorDefinition {
        data::BLOCK_ACTORS
            .iter()
            .find(|definition| definition.id == self.id)
            .unwrap_or(&data::BLOCK_ACTORS[0])
    }

    #[no_panic]
    pub fn colors(&self, kind: u8) -> &'static str {
        if self.id == 40 && self.hp() == 0 && self.width() == 8 {
            "e677"
        } else if self.id == 2 && self.age != 0 {
            ["04?9", ">26=", "@doi", "efgg", "@doi"]
                .get(usize::from(kind - 1))
                .copied()
                .unwrap_or(self.definition().colors)
        } else if matches!(self.id, 3 | 6..=8) && self.age != 0 {
            ["ai", "bd", "ai", "ai", "ai", "ai"]
                .get(usize::from(kind - 1))
                .copied()
                .unwrap_or(self.definition().colors)
        } else if self.id == 12 && self.palette_index() == 1 {
            ["ai", "bd", "ai", "ad", "ai", "ai", "ai"]
                .get(usize::from(kind - 1))
                .copied()
                .unwrap_or(self.definition().colors)
        } else if self.id == 13 && self.age != 0 {
            ["@e", "", "@e", "", "@e", "@e", "", "em"]
                .get(usize::from(kind - 1))
                .copied()
                .unwrap_or(self.definition().colors)
        } else if self.id == 30 {
            ["d", "b", "d", "f", "d", "d", "d", "f"]
                .get(usize::from(kind - 1))
                .copied()
                .unwrap_or("a")
        } else if self.id == 16 {
            [
                "do", "b@", "do", "f@", "do", "do", "do", "do", "do", "do", "do",
            ]
            .get(usize::from(kind - 1))
            .copied()
            .unwrap_or("a")
        } else if self.id == 45 {
            ["d", "b", "d", "f", "d"]
                .get(usize::from(kind - 1))
                .copied()
                .unwrap_or("a")
        } else if (self.id == 19 || self.id == 20) && self.age != 0 {
            ["ica", "ida", "daa"]
                .get(usize::from(self.palette_index()))
                .copied()
                .unwrap_or("ica")
        } else {
            self.definition().colors
        }
    }

    #[no_panic]
    fn collide(&mut self, level: &Level, player_x: i32) -> (heapless::Vec<(i32, i32), 3>, u8) {
        let mut explosions = heapless::Vec::new();
        let mut shell_bumps = 0;
        let definition = self.definition();
        let half_width = i32::from(self.width()) * ONE / 2;
        let half_height = i32::from(definition.height) * ONE / 2;
        let edge_x = half_width - decimal(1, 100);
        let edge_y = half_height - decimal(1, 100);
        let was_grounded = self.grounded();
        self.set_grounded(false);
        self.set_loaded(false);
        for offset in [0, -1, 1] {
            let sign_y = if self.dy < 0 { -1 } else { 1 };
            let flags = tile_flags(
                level,
                self.x + edge_x * offset,
                self.y + sign_y * edge_y + self.dy,
            );
            if flags & 3 != 0 && (flags & 1 != 0 || self.dy < 0) {
                let down = self.dy > 0;
                self.set_grounded(down);
                self.y = (self.y + self.dy).div_euclid(8 * ONE) * (8 * ONE)
                    + if down {
                        8 * ONE - half_height
                    } else {
                        half_height
                    };
                if self.id == 9 && self.dx == 0 {
                    self.dx = if player_x < self.x { -ONE / 4 } else { ONE / 4 };
                }
                if down && !was_grounded {
                    self.set_loaded(true);
                }
                self.dy = if down && was_grounded {
                    if self.bounce() == NO_BOUNCE {
                        0
                    } else {
                        self.bounce()
                    }
                } else {
                    0
                };
            }
            let sign_x = if self.dx < 0 { -1 } else { 1 };
            if tile_flags(
                level,
                self.x + sign_x * edge_x + self.dx,
                self.y + edge_y * offset,
            ) & 1
                != 0
            {
                self.x = (self.x + edge_x + self.dx).div_euclid(8 * ONE) * (8 * ONE)
                    - sign_x * half_width;
                if self.id == 33 {
                    self.dx = 0;
                    self.set_countdown(0);
                    // At most one event per probe; preserve positions/order.
                    let _ = explosions.push((self.x, self.y));
                } else {
                    self.dx = -self.dx;
                    if (3..=8).contains(&self.id) && self.dx.abs() == 2 * ONE {
                        shell_bumps += 1;
                    }
                }
            }
        }
        (explosions, shell_bumps)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Debris {
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
    age: u16,
    attributes: u16,
}

impl Debris {
    #[no_panic]
    pub(super) fn pack(actor: Actor) -> Self {
        let mut expected = Actor::from_definition(&data::BLOCK_ACTORS[43], actor.x, actor.y, false);
        expected.dx = actor.dx;
        expected.dy = actor.dy;
        expected.age = actor.age;
        expected.attributes = actor.attributes;
        debug_assert!(actor == expected, "unsupported mutable debris state");
        Self {
            x: actor.x,
            y: actor.y,
            dx: actor.dx,
            dy: actor.dy,
            age: actor.age,
            attributes: actor.attributes,
        }
    }

    #[no_panic]
    pub(super) fn expand(self) -> Actor {
        let mut actor = Actor::from_definition(&data::BLOCK_ACTORS[43], self.x, self.y, false);
        actor.dx = self.dx;
        actor.dy = self.dy;
        actor.age = self.age;
        actor.attributes = self.attributes;
        actor
    }
}

/// Explosion motion remains exact, including source's scale partner writes.
#[derive(Clone, Copy)]
pub(super) struct Explosion {
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
    age: u16,
    attributes: u16,
    countdown: i16,
    sprite: u8,
    state: u8,
}

impl Explosion {
    #[no_panic]
    pub(super) fn pack(actor: Actor) -> Self {
        let value = Self {
            x: actor.x,
            y: actor.y,
            dx: actor.dx,
            dy: actor.dy,
            age: actor.age,
            attributes: actor.attributes,
            countdown: actor.countdown(),
            sprite: actor.sprite,
            state: actor.state,
        };
        debug_assert!(
            actor == value.expand(),
            "unsupported mutable explosion state"
        );
        value
    }

    #[no_panic]
    pub(super) fn expand(self) -> Actor {
        let mut actor = Actor::from_definition(&data::BLOCK_ACTORS[39], self.x, self.y, false);
        actor.dx = self.dx;
        actor.dy = self.dy;
        actor.age = self.age;
        actor.attributes = self.attributes;
        actor.set_countdown(self.countdown);
        actor.sprite = self.sprite;
        actor.state = self.state;
        actor
    }
}

#[no_panic]
fn tile_flags(level: &Level, x: i32, y: i32) -> u8 {
    crate::vec_ext::entry(
        data::SPRITE_FLAGS,
        usize::from(
            level
                .tile(x.div_euclid(8 * ONE), y.div_euclid(8 * ONE))
                .sprite(),
        ),
    )
}

pub const MAX_AUDIO_COMMANDS: usize = 16
    + data::MAX_BLOCK_ITEMS
    + MAX_FIREBALLS * (3 + MAX_BUMP_COLLISIONS + MAX_FIREBALLS - 1)
    + 3 * data::MAX_SPAWN_ATTEMPTS
    + data::MAX_BLOCK_ITEMS
    + 4;

pub struct Blocks {
    pub audio_commands: heapless::Vec<super::audio::Command, MAX_AUDIO_COMMANDS>,
    pub(super) time: u32,
    pub actors: ActorStore,
    /// Separate source traces belong only to oracle tests. Firmware plays
    /// ordered audio_commands directly, without duplicate sound/track queues.
    #[cfg(test)]
    pub sounds: heapless::Vec<
        Sound,
        {
            16 + data::MAX_BLOCK_ITEMS
                + MAX_FIREBALLS * (3 + MAX_BUMP_COLLISIONS + MAX_FIREBALLS - 1)
                + 2 * data::MAX_SPAWN_ATTEMPTS
        },
    >,
    /// Source logical track IDs. Packed audio playback remains separate.
    #[cfg(test)]
    pub tracks: heapless::Vec<u8, { data::MAX_SPAWN_ATTEMPTS + data::MAX_BLOCK_ITEMS + 2 }>,
    /// Source `music(-1)` command, emitted by game-over restart.
    #[cfg(test)]
    pub music_stop: bool,
    pub quest: bool,
    pub(super) frenzy: bool,
    pub(super) spiny_count: u16,
    pub(super) map_number: u8,
    pub frobs: u32,
    pub(super) rng: crate::pico8::math::Pico8Rng,
    pub(super) jump_held: bool,
    pub(super) on_vine: bool,
    pub(super) title: bool,
    pub(super) selected_level: u8,
    pub(super) camera_shift: i32,
    pub(super) warp_zone: Option<u8>,
    pub hit_pole: bool,
    pub hit_axe: bool,
    pub boss_dead: bool,
    pub transition_elapsed: u16,
    pub fireworks_time: u16,
    pub flag_score: u8,
    pub level_time_zero: bool,
    time_bonus_target: Option<Actor>,
    pub powerup_timer: u8,
    pub star_timer: u16,
    pub fire_timer: u8,
    /// Prior captured-count update, including fireballs removed that frame.
    pub fireball_count: u8,
    pub coins: u8,
    pub lives: i16,
    /// Raw bits of source's packed score. HUD displays unsigned 32-bit bits.
    pub score: u32,
    pub stomp_chain: u16,
    pub transition_timer: u16,
    pub info_timer: u16,
    pub sound_timer: u8,
    pub dead: bool,
    pub pit: bool,
}

impl Default for Blocks {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl Blocks {
    /// Initialize fixed pools directly in final storage.
    ///
    /// # Safety
    /// Destination must be aligned, writable, and exclusively owned.
    #[no_panic]
    pub(super) unsafe fn init_in_place(destination: *mut Self) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).audio_commands).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).time).write(400 * 256);
            ActorStore::init_in_place(core::ptr::addr_of_mut!((*destination).actors));
            #[cfg(test)]
            {
                core::ptr::addr_of_mut!((*destination).sounds).write(heapless::Vec::new());
                core::ptr::addr_of_mut!((*destination).tracks).write(heapless::Vec::new());
                core::ptr::addr_of_mut!((*destination).music_stop).write(false);
            }
            core::ptr::addr_of_mut!((*destination).quest).write(false);
            core::ptr::addr_of_mut!((*destination).frenzy).write(true);
            core::ptr::addr_of_mut!((*destination).spiny_count).write(0);
            core::ptr::addr_of_mut!((*destination).map_number).write(1);
            core::ptr::addr_of_mut!((*destination).frobs).write(0);
            core::ptr::addr_of_mut!((*destination).rng).write(crate::pico8::math::Pico8Rng::new());
            core::ptr::addr_of_mut!((*destination).jump_held).write(false);
            core::ptr::addr_of_mut!((*destination).on_vine).write(false);
            core::ptr::addr_of_mut!((*destination).title).write(false);
            core::ptr::addr_of_mut!((*destination).selected_level).write(1);
            core::ptr::addr_of_mut!((*destination).camera_shift).write(0);
            core::ptr::addr_of_mut!((*destination).warp_zone).write(None);
            core::ptr::addr_of_mut!((*destination).hit_pole).write(false);
            core::ptr::addr_of_mut!((*destination).hit_axe).write(false);
            core::ptr::addr_of_mut!((*destination).boss_dead).write(false);
            core::ptr::addr_of_mut!((*destination).transition_elapsed).write(0);
            core::ptr::addr_of_mut!((*destination).fireworks_time).write(0);
            core::ptr::addr_of_mut!((*destination).flag_score).write(0);
            core::ptr::addr_of_mut!((*destination).level_time_zero).write(false);
            core::ptr::addr_of_mut!((*destination).time_bonus_target).write(None);
            core::ptr::addr_of_mut!((*destination).powerup_timer).write(0);
            core::ptr::addr_of_mut!((*destination).star_timer).write(0);
            core::ptr::addr_of_mut!((*destination).fire_timer).write(0);
            core::ptr::addr_of_mut!((*destination).fireball_count).write(0);
            core::ptr::addr_of_mut!((*destination).coins).write(0);
            core::ptr::addr_of_mut!((*destination).lives).write(3);
            core::ptr::addr_of_mut!((*destination).score).write(0);
            core::ptr::addr_of_mut!((*destination).stomp_chain).write(0);
            core::ptr::addr_of_mut!((*destination).transition_timer).write(0);
            core::ptr::addr_of_mut!((*destination).info_timer).write(0);
            core::ptr::addr_of_mut!((*destination).sound_timer).write(0);
            core::ptr::addr_of_mut!((*destination).dead).write(false);
            core::ptr::addr_of_mut!((*destination).pit).write(false);
        }
    }

    #[no_panic]
    pub const fn new() -> Self {
        Self {
            audio_commands: heapless::Vec::new(),
            time: 400 * 256,
            actors: ActorStore::new(),
            #[cfg(test)]
            sounds: heapless::Vec::new(),
            #[cfg(test)]
            tracks: heapless::Vec::new(),
            #[cfg(test)]
            music_stop: false,
            quest: false,
            frenzy: true,
            spiny_count: 0,
            map_number: 1,
            frobs: 0,
            rng: crate::pico8::math::Pico8Rng::new(),
            jump_held: false,
            on_vine: false,
            title: false,
            selected_level: 1,
            camera_shift: 0,
            warp_zone: None,
            hit_pole: false,
            hit_axe: false,
            boss_dead: false,
            transition_elapsed: 0,
            fireworks_time: 0,
            flag_score: 0,
            level_time_zero: false,
            time_bonus_target: None,
            powerup_timer: 0,
            star_timer: 0,
            fire_timer: 0,
            fireball_count: 0,
            coins: 0,
            lives: 3,
            score: 0,
            stomp_chain: 0,
            transition_timer: 0,
            info_timer: 0,
            sound_timer: 0,
            dead: false,
            pit: false,
        }
    }

    #[no_panic]
    pub fn begin_frame(&mut self) -> usize {
        self.audio_commands.clear();
        #[cfg(test)]
        {
            self.sounds.clear();
            self.tracks.clear();
            self.music_stop = false;
        }
        self.camera_shift = 0;
        self.actors.len()
    }

    #[no_panic]
    pub(super) fn sound(&mut self, id: u8, channel: u8) -> Result<(), BlockError> {
        if self.title {
            return Ok(());
        }
        #[cfg(test)]
        self.sounds
            .push(Sound { id, channel })
            .map_err(|_| BlockError::TooManySounds)?;
        self.audio_commands
            .push(super::audio::Command::Sound { id, slot: channel })
            .map_err(|_| BlockError::TooManyAudioCommands)
    }

    #[no_panic]
    pub(super) fn track(&mut self, id: u8) -> Result<(), BlockError> {
        if self.title {
            return Ok(());
        }
        #[cfg(test)]
        self.tracks
            .push(id)
            .map_err(|_| BlockError::TooManyTracks)?;
        self.audio_commands
            .push(super::audio::Command::Track {
                id,
                hurried: id < 6 && self.time <= 24000,
            })
            .map_err(|_| BlockError::TooManyAudioCommands)
    }

    #[no_panic]
    pub(super) fn stop_music(&mut self) -> Result<(), BlockError> {
        #[cfg(test)]
        {
            self.music_stop = true;
        }
        self.audio_commands
            .push(super::audio::Command::StopMusic)
            .map_err(|_| BlockError::TooManyAudioCommands)
    }

    #[no_panic]
    pub(super) fn spawn(&mut self, id: u8, x: i32, y: i32) -> Result<(), BlockError> {
        let definition = data::BLOCK_ACTORS
            .iter()
            .find(|definition| definition.id == id)
            .ok_or(BlockError::UnsupportedActor(id))?;
        self.actors
            .push(Actor::from_definition(definition, x, y, self.quest))
            .map_err(|_| BlockError::TooManyActors)
    }

    #[no_panic]
    pub(super) fn spawn_live(
        &mut self,
        attempt: super::spawn::SpawnAttempt,
        level_number: u8,
    ) -> Result<(), BlockError> {
        let flags = attempt
            .entity
            .checked_sub(1)
            .and_then(|index| data::ACTOR_FLAGS.get(usize::from(index)))
            .copied()
            .ok_or(BlockError::UnsupportedActor(attempt.entity))?;
        let frob = flags & (ONE as u32 / 8);
        if flags & (ONE as u32 / 2) != 0 && level_number < 19 && !self.quest
            || (3..=8).contains(&attempt.entity) && level_number == 7
            || frob != 0 && frob <= self.frobs
        {
            return Ok(());
        }
        self.spawn(attempt.entity, attempt.x, attempt.y)?;
        self.frobs += frob;
        let index = self.actors.len() - 1;
        let mut actor = self.actors.at(index);
        actor.set_origin_y(attempt.center_y);
        actor.set_center_x(attempt.center_x);
        actor.set_spawn_params(attempt.group_index, attempt.xv, attempt.yv);
        self.actors.set(index, actor);
        Ok(())
    }

    #[no_panic]
    pub(super) fn fire(&mut self, x: i32, y: i32, flip_x: bool) -> Result<(), BlockError> {
        let direction = if flip_x { -2 } else { 2 };
        self.spawn(33, x + direction * 2 * ONE, y - 3 * ONE)?;
        let actor = self.actors.newest_mut().ok_or(BlockError::MissingActor)?;
        actor.dx = direction * ONE;
        actor.dy = 2 * ONE;
        self.sound(3, 0)?;
        self.fire_timer = 8;
        Ok(())
    }

    /// `p`: default points from collided actor, then floaty, life, score.
    #[no_panic]
    fn add_score(&mut self, actor: Actor) -> Result<(), BlockError> {
        let points = actor.definition().points;
        self.add_score_points(actor, points)
    }

    #[no_panic]
    fn add_score_points(&mut self, actor: Actor, points: u8) -> Result<(), BlockError> {
        self.spawn(
            43,
            actor.x + 3 * ONE,
            actor.y - i32::from(actor.definition().height) * ONE,
        )?;
        let floaty = self.actors.newest_mut().ok_or(BlockError::MissingActor)?;
        let (sprite, second) =
            crate::vec_ext::entry(&data::NUMBER_SPRITES, usize::from(points - 1));
        floaty.sprite = sprite;
        floaty.set_second_sprite(second);
        self.score_points(points)
    }

    #[no_panic]
    pub(super) fn score_points(&mut self, points: u8) -> Result<(), BlockError> {
        if points == 12 {
            self.lives = self.lives.wrapping_add(1);
            self.sound(10, 0)?;
        }
        self.score = self.score.wrapping_add(crate::vec_ext::entry(
            &data::SCORE_VALUES,
            usize::from(points - 1),
        ));
        Ok(())
    }

    #[no_panic]
    pub(super) fn time_bonus(&mut self) -> Result<(), BlockError> {
        let actor = self
            .time_bonus_target
            .ok_or(BlockError::MissingScoreTarget)?;
        self.add_score_points(actor, 1)
    }

    /// `_defeat_enemy`: collision flags clear immediately, function
    /// keeps running (palette and X flip) while falling upside down.
    #[no_panic]
    fn defeat_enemy(&mut self, index: usize, kind: u8, attacker_id: u8) {
        let Some(actor) = self.actors.regular_mut(index) else {
            return;
        };
        actor.dx = 0;
        actor.dy = if kind >= 10 { -ONE / 4 } else { -ONE };
        actor.set_gravity(if kind >= 10 { decimal(2, 10) } else { ONE });
        actor.set_flip_y(true);
        actor.set_flags(0);
        actor.set_bounce(NO_BOUNCE);
        if actor.id == 10 {
            self.frenzy = false;
        }
        actor.set_countdown(if kind >= 10 {
            500
        } else if actor.id == 12 {
            0
        } else {
            99
        });
        if actor.id == 10 {
            actor.set_countdown(899);
        }
        if (3..=8).contains(&actor.id) {
            actor.sprite = if attacker_id == 8 { 95 } else { 93 };
            actor.set_second_sprite(None);
        }
    }

    #[no_panic]
    pub(super) fn collide_player(
        &mut self,
        player: &mut Player,
        kind: u8,
    ) -> Result<(), BlockError> {
        // Capture count: newly appended scores do not participate in overlap.
        for index in 0..self.actors.len() {
            let actor = self.actors.at(index);
            if !matches!(actor.id, 2..=13 | 18..=21 | 23..=40 | 50..=54) {
                continue;
            }
            let definition = actor.definition();
            if (player.x - actor.x).abs() * 2 >= (6 + i32::from(actor.width())) * ONE
                || (player.y + player.dy - actor.y - actor.dy).abs() * 2
                    >= (i32::from(player.height) + i32::from(definition.height)) * ONE
            {
                continue;
            }
            if matches!(actor.id, 23..=29)
                && player.dy >= actor.dy
                && player.y <= actor.y - i32::from(player.height) * ONE / 2 - 2 * ONE
            {
                player.dy = if actor.id == 27 { ONE } else { actor.dy };
                player.grounded = true;
                self.actors
                    .regular_mut(index)
                    .ok_or(BlockError::MissingActor)?
                    .set_loaded(true);
                player.y = actor.y
                    - i32::from(definition.height) * ONE / 2
                    - i32::from(player.height) * ONE / 2;
                if actor.id == 28 {
                    player.dy += decimal(1, 100);
                    self.actors
                        .regular_mut(index)
                        .ok_or(BlockError::MissingActor)?
                        .dy += decimal(1, 100);
                }
                if actor.id == 29 {
                    self.actors
                        .regular_mut(index)
                        .ok_or(BlockError::MissingActor)?
                        .dx = ONE / 2;
                }
                player.carry = self.actors.at(index).dx;
            }
            if actor.id == 30 {
                self.actors
                    .regular_mut(index)
                    .ok_or(BlockError::MissingActor)?
                    .set_loaded(true);
                continue;
            }
            if matches!(actor.id, 23..=29) {
                continue;
            }
            if matches!(actor.id, 2..=13 | 31..=40 | 50..=54) {
                if self.star_timer > 0 && actor.flags() & (2 << 3) != 0 {
                    self.defeat_enemy(index, kind, 1);
                    self.add_score(self.actors.at(index))?;
                    self.sound(5, 0)?;
                }
                // Read flags again: star defeat suppresses damage/stomp in
                // same collision. Other overlaps still run after player dies.
                if self.actors.at(index).flags() & (16 << 3) != 0 {
                    if actor.flags() & (8 << 3) != 0
                        && player.y + i32::from(player.height) * ONE / 2
                            < actor.y - i32::from(definition.height) * ONE / 2 + 2 * ONE
                        && player.dy > 0
                    {
                        player.dy = -3 * ONE / 2;
                        if actor.id == 2 {
                            let enemy = self
                                .actors
                                .regular_mut(index)
                                .ok_or(BlockError::MissingActor)?;
                            enemy.set_gravity(ONE);
                            enemy.set_flags(128 << 3);
                            enemy.set_countdown(48);
                            enemy.dx = 0;
                            enemy.sprite = 123;
                            enemy.x = enemy.x.div_euclid(ONE) * ONE;
                            let enemy = *enemy;
                            self.add_score_points(enemy, (self.stomp_chain + 2).min(12) as u8)?;
                            self.stomp_chain += 1;
                        } else if (3..=8).contains(&actor.id) {
                            self.actors
                                .regular_mut(index)
                                .ok_or(BlockError::MissingActor)?
                                .set_gravity(ONE);
                            if actor.bounce() != NO_BOUNCE || actor.dx != 0 && actor.dx.abs() < ONE
                            {
                                self.add_score_points(actor, (self.stomp_chain + 2).min(12) as u8)?;
                            }
                            if actor.bounce() != NO_BOUNCE {
                                let enemy = self
                                    .actors
                                    .regular_mut(index)
                                    .ok_or(BlockError::MissingActor)?;
                                enemy.dy = 0;
                                enemy.set_bounce(NO_BOUNCE);
                                enemy.dx = if actor.dx < decimal(1, 10) {
                                    -ONE / 4
                                } else {
                                    ONE / 4
                                };
                            } else if actor.dx != 0 && actor.dx.abs() < ONE {
                                let enemy = self
                                    .actors
                                    .regular_mut(index)
                                    .ok_or(BlockError::MissingActor)?;
                                enemy.dx = 0;
                                enemy.age = 0;
                                enemy.x = enemy.x.div_euclid(ONE) * ONE;
                            } else {
                                self.add_score_points(actor, 5)?;
                                self.actors
                                    .regular_mut(index)
                                    .ok_or(BlockError::MissingActor)?
                                    .dx = if actor.x < player.x {
                                    -2 * ONE
                                } else {
                                    2 * ONE
                                };
                                self.sound(5, 0)?;
                            }
                        }
                        if !matches!(actor.id, 2..=8) {
                            self.defeat_enemy(index, kind, 1);
                            self.add_score(self.actors.at(index))?;
                        }
                        self.sound(6, 0)?;
                    } else if (3..=8).contains(&actor.id)
                        && actor.dx == 0
                        && actor.bounce() == NO_BOUNCE
                    {
                        self.add_score_points(actor, 4)?;
                        let enemy = self
                            .actors
                            .regular_mut(index)
                            .ok_or(BlockError::MissingActor)?;
                        enemy.dx = if actor.x < player.x {
                            -2 * ONE
                        } else {
                            2 * ONE
                        };
                        enemy.age = 0;
                        self.sound(5, 0)?;
                    } else if player.hit_timer == 0 && self.star_timer == 0 && actor.age > 2 {
                        player.hp = player.hp.saturating_sub(if player.hp == 3 { 2 } else { 1 });
                        if player.hp == 0 {
                            player.kill(self)?;
                        } else {
                            if !player.crouch {
                                player.y += 4 * ONE;
                            }
                            player.height = 8;
                            player.hit_timer = 60;
                            self.powerup_timer = 60;
                            self.sound_timer = 48;
                        }
                    }
                }
                continue;
            }
            if actor.id == 18 || actor.id == 19 {
                self.sound(11, 3)?;
                if player.hp == 1 {
                    player.y -= 4 * ONE;
                    player.hp = 2;
                    player.height = 16;
                    self.powerup_timer = 60;
                } else if player.hp == 2 && actor.id == 19 {
                    player.hp = 3;
                    self.powerup_timer = 60;
                }
            } else if actor.id == 20 {
                self.star_timer = 720;
                self.track(5)?;
            }
            self.add_score(actor)?;
            self.actors
                .regular_mut(index)
                .ok_or(BlockError::MissingActor)?
                .set_countdown(0);
        }
        Ok(())
    }

    #[no_panic]
    pub fn get_coin(&mut self) -> Result<(), BlockError> {
        self.coins += 1;
        self.score = self.score.wrapping_add(200);
        self.sound(16, 2)?;
        if self.coins == 100 {
            self.coins = 0;
            self.lives = self.lives.wrapping_add(1);
            self.sound(10, 1)?;
        }
        Ok(())
    }

    #[no_panic]
    pub fn collect_at(&mut self, level: &mut Level, x: i32, y: i32) -> Result<(), BlockError> {
        let column = x.div_euclid(8 * ONE);
        let row = y.div_euclid(8 * ONE);
        if level.tile(column, row) == Tile::new(142, 0) {
            self.get_coin()?;
            level.set_tile(column, row, Tile::default());
        }
        Ok(())
    }

    #[no_panic]
    pub fn hit(
        &mut self,
        level: &mut Level,
        x: i32,
        y: i32,
        player_hp: u8,
    ) -> Result<(), BlockError> {
        let column = x.div_euclid(8 * ONE);
        let row = y.div_euclid(8 * ONE);
        let tile = level.tile(column, row);
        self.sound(7, 0)?;
        if crate::vec_ext::entry(data::SPRITE_FLAGS, usize::from(tile.sprite())) & 2 == 0 {
            return Ok(());
        }
        let kind = tile.block_kind();
        let above = level.tile(column, row - 1) == Tile::new(142, 0);
        if above || matches!(kind, 1 | 2 | 4 | 9 | 11) {
            self.get_coin()?;
            self.spawn(17, (column * 8 + 4) * ONE, (row * 8 - 4) * ONE)?;
            if above {
                level.set_tile(column, row - 1, Tile::default());
            }
        }
        self.spawn(16, (column * 8 + 4) * ONE, (row * 8 + 4) * ONE)?;
        if kind != 0 {
            let block = self.actors.newest_mut().ok_or(BlockError::MissingActor)?;
            block.set_bump_sprite(if kind == 4 || kind == 11 { 6 } else { 3 });
            block.set_restore(3);
            level.set_tile(column, row, Tile::new(0, kind));
            if kind > 2 && kind != 4 && kind != 9 && kind != 11 {
                self.sound(15, 1)?;
            }
        } else {
            level.set_tile(column, row, Tile::default());
            if player_hp > 1 {
                // Bump remains invisible and restores zero; debris waits for
                // next captured-count update. p(1,0) suppresses score popup.
                for index in 0..4 {
                    self.spawn(
                        45,
                        (column * 8 + index % 2 * 4 + 4) * ONE,
                        (row * 8 + index / 2 * 4 + 2) * ONE,
                    )?;
                    let slot = self.actors.len() - 1;
                    let mut debris = self.actors.at(slot);
                    debris.dx = if index % 2 == 0 { -ONE / 2 } else { ONE / 2 };
                    debris.dy = -decimal(24, 10) + index / 2 * ONE;
                    self.actors.set(slot, debris);
                }
                self.score = self.score.wrapping_add(data::SCORE_VALUES[0]);
                self.sound(7, 1)?;
                self.sound(18, 0)?;
            } else {
                let block = self.actors.newest_mut().ok_or(BlockError::MissingActor)?;
                block.set_bump_sprite(6);
                block.set_restore(6);
                self.sound(7, 0)?;
            }
        }
        Ok(())
    }

    /// `tg` captures entity count before player runs. New actors wait one frame.
    #[no_panic]
    pub fn update(
        &mut self,
        level: &mut Level,
        count: usize,
        frame: u32,
        camera: i32,
        player: &mut Player,
        level_number: u8,
    ) -> Result<(), BlockError> {
        let player_hp = player.hp;
        self.fireball_count = 0;
        let previous_spinies = self.spiny_count;
        self.spiny_count = 0;
        for index in 0..count {
            // Player can delete actors on entering a warp zone. Source tg
            // captures #g before player runs, then checks `o=g[n]` / `if o`.
            // Look up each entry separately: earlier actors can append new ones.
            let Some(mut actor) = self.actors.get(index) else {
                continue;
            };
            if player_hp == 0 && !self.pit {
                continue;
            }
            if self.powerup_timer != 0 && actor.id != 43 {
                continue;
            }
            if actor.gravity() != 0 {
                let limit = if actor.id == 33 {
                    decimal(16, 10)
                } else {
                    9 * ONE / 4
                };
                actor.dy = (actor.dy + multiply(decimal(2, 10), actor.gravity())).min(limit);
            }
            if actor.flags() & (128 << 3) != 0 {
                let (explosions, shell_bumps) = actor.collide(level, player.x);
                for _ in 0..shell_bumps {
                    self.sound(7, 0)?;
                }
                for &(x, y) in explosions.iter() {
                    self.spawn(41, x, y)?;
                    self.sound(7, 0)?;
                }
            }
            if actor.id == 16 {
                // tn precedes block function. Earlier actors have moved;
                // later actors still use preceding frame's position/velocity.
                for other_index in 0..self.actors.len() {
                    let other = self.actors.at(other_index);
                    if !matches!(other.id, 2..=13 | 18..=21 | 40 | 50..=54) {
                        continue;
                    }
                    let definition = other.definition();
                    if (actor.x - other.x).abs() * 2 < (8 + i32::from(other.width())) * ONE
                        && (actor.y + actor.dy - other.y - other.dy).abs() * 2
                            < (8 + i32::from(definition.height)) * ONE
                    {
                        if matches!(other.id, 2..=13 | 40 | 50..=54) {
                            if other.id == 9 {
                                self.actors
                                    .regular_mut(other_index)
                                    .ok_or(BlockError::MissingActor)?
                                    .dy = -2 * ONE;
                            } else if other.flags() & (64 << 3) != 0 {
                                self.defeat_enemy(other_index, level.kind, actor.id);
                                self.add_score(self.actors.at(other_index))?;
                            }
                        } else {
                            self.actors
                                .regular_mut(other_index)
                                .ok_or(BlockError::MissingActor)?
                                .dy = -2 * ONE;
                            if (actor.x - other.x < 0) == (other.dx < 0) {
                                self.actors
                                    .regular_mut(other_index)
                                    .ok_or(BlockError::MissingActor)?
                                    .dx = -other.dx;
                            }
                        }
                    }
                }
            }
            if actor.id == 33 {
                // tn examines even actors already marked cdt=0 this frame.
                // Existing flag-64 actors are bumps and other fireballs.
                for other_index in 0..self.actors.len() {
                    let other = self.actors.at(other_index);
                    if other_index == index || other.flags() & (64 << 3) == 0 {
                        continue;
                    }
                    let definition = other.definition();
                    if (actor.x - other.x).abs() * 2 < (4 + i32::from(other.width())) * ONE
                        && (actor.y + actor.dy - other.y - other.dy).abs() * 2
                            < (4 + i32::from(definition.height)) * ONE
                    {
                        self.spawn(41, actor.x, actor.y)?;
                        self.sound(7, 0)?;
                        actor.set_countdown(0);
                        if other.id == 40 && other.flags() & (4 << 3) != 0 {
                            let hp = self.actors.at(other_index).hp() - 1;
                            self.actors
                                .regular_mut(other_index)
                                .ok_or(BlockError::MissingActor)?
                                .set_hp(hp);
                            if self.actors.at(other_index).hp() == 0 {
                                self.actors
                                    .regular_mut(other_index)
                                    .ok_or(BlockError::MissingActor)?
                                    .x += 4 * ONE;
                                self.defeat_enemy(other_index, level.kind, actor.id);
                                self.add_score(self.actors.at(other_index))?;
                                self.boss_dead = true;
                                self.sound(9, 0)?;
                            }
                        } else if matches!(other.id, 2..=13 | 50..=54)
                            && other.flags() & (4 << 3) != 0
                        {
                            self.defeat_enemy(other_index, level.kind, actor.id);
                            self.add_score(self.actors.at(other_index))?;
                            self.sound(5, 0)?;
                        }
                    }
                }
            }
            if matches!(actor.id, 2..=9) && actor.flags() & (64 << 3) != 0 {
                for other_index in 0..self.actors.len() {
                    let other = self.actors.at(other_index);
                    if other_index == index
                        || (other.flags() & (32 << 3) == 0
                            && !((3..=8).contains(&actor.id)
                                && actor.dx.abs() == 2 * ONE
                                && other.flags() & (2 << 3) != 0))
                    {
                        continue;
                    }
                    let definition = other.definition();
                    if (actor.x - other.x).abs() * 2
                        < (i32::from(actor.width()) + i32::from(other.width())) * ONE
                        && (actor.y + actor.dy - other.y - other.dy).abs() * 2
                            < (i32::from(actor.definition().height) + i32::from(definition.height))
                                * ONE
                    {
                        if (3..=8).contains(&actor.id)
                            && actor.dx.abs() == 2 * ONE
                            && other.flags() & (2 << 3) != 0
                        {
                            self.add_score_points(other, (actor.chain() + 5).min(12) as u8)?;
                            self.defeat_enemy(other_index, level.kind, actor.id);
                            actor.set_chain(actor.chain().wrapping_add(1));
                            self.sound(5, 0)?;
                        } else if actor.flags() & (32 << 3) != 0
                            && other.flags() & (32 << 3) != 0
                            && (actor.x + actor.dx - other.x - other.dx).abs()
                                <= (actor.x - other.x).abs()
                        {
                            actor.dx = -actor.dx;
                        }
                    }
                }
            }
            match actor.id {
                2 => {
                    actor.set_flip_x(!(frame / 8).is_multiple_of(2) && actor.dx != 0);
                }
                3..=8 => {
                    let buzzy = actor.id == 8;
                    if actor.bounce() != NO_BOUNCE || actor.dx != 0 && actor.dx.abs() < 2 * ONE {
                        let alternate = !(frame / 8).is_multiple_of(2);
                        actor.sprite = if buzzy {
                            if alternate { 94 } else { 78 }
                        } else if alternate {
                            92
                        } else {
                            91
                        };
                        actor.set_second_sprite(if buzzy {
                            None
                        } else {
                            Some(if alternate { 76 } else { 75 })
                        });
                        if actor.bounce() != NO_BOUNCE {
                            actor.set_wings(Some(if alternate { 166 } else { 165 }));
                            if actor.id == 5 || actor.id == 6 {
                                let turns = (i32::from(actor.age) * ONE / 400) as f32 / ONE as f32;
                                let velocity =
                                    (crate::pico8::math::p8_cos(turns) * ONE as f32) as i32 / 2;
                                if actor.id == 5 {
                                    actor.dy = velocity;
                                } else {
                                    actor.dx = -velocity;
                                }
                            }
                        } else if actor.id == 4
                            && actor.grounded()
                            && tile_flags(level, actor.x + actor.dx, actor.y + 8 * ONE) & 1 == 0
                        {
                            actor.dx = -actor.dx;
                        }
                    } else {
                        actor.sprite = if buzzy { 95 } else { 93 };
                        actor.set_second_sprite(None);
                        if actor.dx == 0 {
                            if actor.age >= 360 {
                                actor.sprite = if buzzy {
                                    if (frame / 4).is_multiple_of(2) {
                                        79
                                    } else {
                                        95
                                    }
                                } else if (frame / 4).is_multiple_of(2) {
                                    77
                                } else {
                                    93
                                };
                            }
                            if actor.age == 420 {
                                actor.dx = if player.x < actor.x { -1 } else { 1 }
                                    * if self.quest { decimal(4, 10) } else { ONE / 4 };
                            }
                        }
                    }
                }
                9 => {
                    if actor.countdown() < 0 {
                        actor.sprite = if actor.dx == 0 {
                            if (frame / 8).is_multiple_of(2) {
                                109
                            } else {
                                110
                            }
                        } else if (frame / 8).is_multiple_of(2) {
                            125
                        } else {
                            126
                        };
                    }
                    if actor.loaded() {
                        actor.dx = if player.x < actor.x { -1 } else { 1 }
                            * if self.quest { decimal(4, 10) } else { ONE / 4 };
                    }
                    self.spiny_count += 1;
                }
                10 => {
                    if self.frenzy {
                        actor.sprite = 124;
                        actor.set_second_sprite(if actor.age < 30 || previous_spinies == 4 {
                            None
                        } else {
                            Some(108)
                        });
                        let offset = actor.x - player.x;
                        if offset < -32 * ONE {
                            actor.set_drift(ONE);
                        } else if offset > 56 * ONE {
                            actor.set_drift(-ONE);
                        }
                        if player.x - camera > 60 * ONE && offset <= 32 * ONE {
                            actor.dx = (actor.dx + ONE / 16).min(if offset > 30 * ONE {
                                ONE
                            } else {
                                2 * ONE
                            });
                        } else {
                            actor.dx = (actor.dx + multiply(actor.drift(), decimal(2, 100)))
                                .clamp(-ONE / 4, ONE / 4);
                        }
                        if actor.age > 90 && self.rng.random(ONE as u32) < ONE as u32 / 60 {
                            actor.age = 0;
                        }
                        if actor.age == 30 && previous_spinies < 4 {
                            self.spawn(9, actor.x, actor.y - 4 * ONE)?;
                            self.spiny_count += 1;
                        }
                    } else if actor.countdown() < 0 {
                        actor.dx = -ONE / 2;
                    } else if actor.countdown() == 1 {
                        self.frobs = 0;
                        self.frenzy = true;
                        self.spawn(10, camera + 144 * ONE, 20 * ONE)?;
                        self.frobs = ONE as u32 / 8;
                    }
                    actor.y = actor.y.min(192 * ONE);
                }
                11 => {
                    if actor.countdown() < 0 {
                        let turns = (i32::from(actor.age) * ONE / 240) as f32 / ONE as f32;
                        actor.dx = (crate::pico8::math::p8_sin(turns) * ONE as f32) as i32 / 6;
                        actor.sprite = if (frame / 8).is_multiple_of(2) {
                            145
                        } else {
                            146
                        };
                        actor.set_second_sprite(Some(130));
                        actor.set_flip_x(player.x >= actor.x);
                        if actor.timer2() > 45 && self.rng.random(ONE as u32) < ONE as u32 / 90 {
                            actor.set_timer2(0);
                        }
                        if actor.timer2() < 30 {
                            actor.sprite = if (frame / 8).is_multiple_of(2) {
                                129
                            } else {
                                147
                            };
                            actor.set_second_sprite(Some(131));
                        } else if actor.timer2() == 30 {
                            self.spawn(31, actor.x, actor.y - 10 * ONE)?;
                            self.actors.newest_mut().ok_or(BlockError::MissingActor)?.dx =
                                if player.x < actor.x {
                                    -decimal(6, 10)
                                } else {
                                    decimal(6, 10)
                                };
                        }
                        if actor.grounded()
                            && actor.timer3() > 200
                            && self.rng.random(ONE as u32) < ONE as u32 / 80
                        {
                            let choice = self
                                .rng
                                .random(3 * ONE as u32)
                                .div_ceil(ONE as u32)
                                .checked_sub(1)
                                .ok_or(BlockError::InvalidHammerJump)?
                                as usize;
                            let jumps = if actor.y == 49 * ONE / 2 {
                                [(0, 0), (-1, -30), (-1, -44)]
                            } else if actor.y == 113 * ONE / 2 {
                                [(-3, -22), (0, 0), (-1, -30)]
                            } else if actor.y > 60 * ONE {
                                [(-3, -22), (-3, -22), (0, 0)]
                            } else {
                                return Err(BlockError::InvalidHammerJump);
                            };
                            actor.dy = jumps[choice].0 * ONE;
                            actor.set_timer3(jumps[choice].1);
                        }
                    }
                    actor.set_timer2(actor.timer2().wrapping_add(1));
                    actor.set_timer3(actor.timer3().wrapping_add(1));
                }
                13 => {
                    if actor.age == 1 {
                        self.sound(13, 3)?;
                    }
                }
                14 if (camera + 64 * ONE - actor.x).abs() < 68 * ONE
                    && (actor.x - player.x).abs() > 12 * ONE =>
                {
                    if actor.age > 150 && self.rng.random(ONE as u32) < ONE as u32 / 100 {
                        actor.age = 0;
                        self.spawn(13, actor.x, actor.y + ONE)?;
                        self.actors.newest_mut().ok_or(BlockError::MissingActor)?.dx =
                            if player.x < actor.x {
                                -decimal(8, 10)
                            } else {
                                decimal(8, 10)
                            };
                    }
                }
                15 if self.frenzy => {
                    actor.x = player.x;
                    let height =
                        self.rng.random(11 * ONE as u32).div_ceil(ONE as u32) as i32 * 8 + 12;
                    if actor.age > 150 && self.rng.random(ONE as u32) < ONE as u32 / 100 {
                        actor.age = 0;
                        self.spawn(13, camera + 144 * ONE, height * ONE)?;
                        self.actors.newest_mut().ok_or(BlockError::MissingActor)?.dx =
                            -decimal(8, 10);
                    }
                }
                32 => {
                    actor.y = actor.y.min(150 * ONE);
                    if actor.age > 120 && self.rng.random(ONE as u32) < ONE as u32 / 100 {
                        actor.age = 0;
                        actor.dy = -4 * ONE;
                    }
                    actor.set_flip_y(actor.dy > 0);
                }
                55 if self.frenzy => {
                    actor.x = player.x;
                    let xp = self.rng.random(100 * ONE as u32) as i32;
                    let x = player.x - 60 * ONE + xp + if xp > 52 * ONE { 32 * ONE } else { 0 };
                    if actor.age > 30 && self.rng.random(ONE as u32) < ONE as u32 / 60 {
                        actor.age = 0;
                        let dx =
                            if player.x < x { -1 } else { 1 } * self.rng.random(ONE as u32) as i32;
                        self.spawn(54, x, 100 * ONE)?;
                        self.actors.newest_mut().ok_or(BlockError::MissingActor)?.dx = dx;
                    }
                }
                12 if level_number > 1 => {
                    actor.set_palette_index(1);
                    let bottom = actor.origin_y() + 16 * ONE;
                    actor.sprite = 144;
                    actor.set_second_sprite(Some(if (frame / 12).is_multiple_of(2) {
                        128
                    } else {
                        206
                    }));
                    actor.y = actor.y.max(actor.origin_y()).min(bottom);
                    actor.age = actor.age.saturating_sub(
                        (actor.y.checked_div_euclid(bottom).unwrap_or(0) * 2) as u16,
                    );
                    if actor.age == 0 && (actor.x - player.x).abs() > 13 * ONE {
                        actor.dy = -ONE / 2;
                    } else if actor.age == 120 {
                        actor.dy = ONE / 2;
                    }
                }
                30 => {
                    let gap = actor.y - player.y - i32::from(player.height) * ONE / 2;
                    if actor.loaded() {
                        player.dy = player.dy.min(decimal(8, 10));
                        player.dx = multiply(player.dx, ONE / 2);
                        if gap >= 0 {
                            let (sprite, second) = [
                                (171, None),
                                (170, Some(168)),
                                (169, Some(167)),
                                (169, Some(167)),
                                (169, Some(167)),
                            ]
                            .get((gap / (5 * ONE / 2)) as usize)
                            .copied()
                            .unwrap_or((0, None));
                            actor.sprite = sprite;
                            actor.set_second_sprite(second);
                            if gap <= ONE {
                                player.dy = if self.jump_held {
                                    -6 * ONE
                                } else {
                                    -decimal(36, 10)
                                };
                            }
                        }
                    } else {
                        actor.sprite = 169;
                        actor.set_second_sprite(Some(167));
                    }
                    actor.set_loaded(false);
                }
                50 | 51 if actor.countdown() < 0 => {
                    actor.dx = 0;
                    actor.dy = decimal(4, 10);
                    actor.sprite = if actor.age > 24 && actor.age < 48 {
                        0
                    } else {
                        148
                    };
                    actor.set_second_sprite(Some(if actor.age > 24 && actor.age < 48 {
                        133
                    } else {
                        132
                    }));
                    if actor.y > player.y - if player.height > 7 { 12 * ONE } else { 8 * ONE }
                        && actor.age > 40
                    {
                        actor.age = 0;
                        if (player.x - actor.x).abs() > 24 * ONE {
                            actor.set_drift(if player.x < actor.x {
                                -decimal(6, 10)
                            } else {
                                decimal(6, 10)
                            });
                        }
                    }
                    if actor.age <= 24 {
                        actor.dy = -ONE;
                        if actor.x >= camera - 12 * ONE {
                            actor.dx = actor.drift();
                        }
                    }
                    actor.y = actor.y.clamp(16 * ONE, 108 * ONE);
                }
                52..=54 if actor.countdown() < 0 => {
                    actor.sprite = if (frame / 8).is_multiple_of(2) {
                        111
                    } else {
                        127
                    };
                    if actor.id != 54 {
                        let turns = (i32::from(actor.age) * ONE / 240) as f32 / ONE as f32;
                        actor.dy = (crate::pico8::math::p8_cos(turns) * ONE as f32) as i32 / 6
                            * i32::from(actor.yv());
                    }
                }
                44 => {
                    if actor.y < 14 * ONE {
                        actor.set_countdown(0);
                    }
                }
                31 => actor.sprite = 151 + (frame / 4 % 4) as u8,
                39 => {
                    actor.set_flip_y(frame % 8 < 4);
                    if (player.y - actor.y).abs() < ONE
                        || (actor.y - 55 * ONE).abs() > 14 * ONE
                        || actor.age == 60
                    {
                        actor.dy = 0;
                    }
                }
                40 => {
                    if actor.hp() > 0 && !self.hit_axe {
                        actor.sprite = 176;
                        actor.set_second_sprite(Some(if (frame / 8).is_multiple_of(2) {
                            177
                        } else {
                            178
                        }));
                        actor.set_upper_sprites(Some([160, 161]));
                        actor.set_flags(if actor.y > 54 * ONE {
                            214 * 8 + 2
                        } else {
                            86 * 8 + 2
                        });
                        actor.set_flip_x(actor.x < player.x);
                        if actor.x < player.x {
                            actor.dx = ONE / 4;
                        } else {
                            if actor.age > 240 && self.rng.random(ONE as u32) < ONE as u32 / 80 {
                                actor.age = 0;
                                actor.set_drift(-actor.drift());
                            }
                            let displacement = actor.x - actor.center_x();
                            if displacement.abs() > 30 * ONE {
                                actor.set_drift(displacement.signum() * decimal(5, 100));
                            }
                            actor.dx =
                                (actor.dx - actor.drift()).clamp(-decimal(2, 10), decimal(2, 10));
                            if actor.grounded()
                                && actor.timer2() > 180
                                && self.rng.random(ONE as u32) < ONE as u32 / 60
                            {
                                actor.set_timer2(0);
                                actor.dy = -2 * ONE;
                            }
                            if level_number > 20
                                && actor.timer2() > 15
                                && actor.timer2() < 37
                                && actor.timer3() % 5 == 0
                            {
                                self.spawn(31, actor.x, actor.y - 4 * ONE)?;
                                self.actors.newest_mut().ok_or(BlockError::MissingActor)?.dx =
                                    -3 * ONE / 4;
                            }
                            if actor.timer3() > 90 && self.rng.random(ONE as u32) < ONE as u32 / 120
                            {
                                actor.set_timer3(0);
                            }
                            if actor.timer3() < 30 {
                                actor.set_upper_sprites(Some([162, 161]));
                            } else if actor.timer3() == 30 {
                                self.spawn(
                                    39,
                                    actor.x
                                        + if player.x < actor.x {
                                            -8 * ONE
                                        } else {
                                            8 * ONE
                                        },
                                    actor.y - 2 * ONE,
                                )?;
                                let fire =
                                    self.actors.newest_mut().ok_or(BlockError::MissingActor)?;
                                fire.dx = -3 * ONE / 4;
                                fire.dy = (player.y - actor.y).signum() * ONE / 2;
                                self.sound(17, 0)?;
                            }
                        }
                    } else if self.transition_timer == 900 {
                        actor.dx = 0;
                        actor.dy = 0;
                        actor.set_gravity(0);
                    } else if self.transition_timer == 800 {
                        actor.set_flags(2);
                        actor.set_gravity(decimal(3, 10));
                        self.sound(9, 0)?;
                    }
                    actor.set_timer2(actor.timer2().wrapping_add(1));
                    actor.set_timer3(actor.timer3().wrapping_add(1));
                }
                16 => {
                    actor.sprite = actor.bump_sprite();
                    if actor.countdown() == 5 {
                        actor.dy = ONE;
                    }
                    if actor.countdown() == 1 {
                        let column = actor.x.div_euclid(8 * ONE);
                        let row = actor.y.div_euclid(8 * ONE);
                        let kind = level.tile(column, row).block_kind();
                        let item = match kind {
                            3 | 5 => Some(18 + player_hp / 2),
                            6 => Some(20),
                            7 | 10 => Some(21),
                            8 => Some(22),
                            _ => None,
                        };
                        if kind == 4 {
                            self.spawn(49, actor.x, actor.y)?;
                        }
                        if let Some(id) = item {
                            self.spawn(id, actor.x, actor.y)?;
                        }
                        level.set_tile(column, row, Tile::new(actor.restore(), 0));
                    }
                }
                17 => {
                    actor.sprite = [192, 193, 194, 195][(frame / 3 % 4) as usize];
                    if actor.countdown() == 1 {
                        self.spawn(43, actor.x + 3 * ONE, actor.y - ONE)?;
                    }
                }
                19 | 20 => {
                    actor.set_palette_index((frame / 3 % 3) as u8);
                }
                23..=29 => {
                    actor.set_width(if level.kind == 4 || level_number > 18 || self.quest {
                        16
                    } else {
                        24
                    });
                    actor.sprite = if actor.id == 29 { 173 } else { 189 };
                    actor.set_second_sprite(None);
                    if actor.id == 23 {
                        let turns = (i32::from(actor.age) * ONE / 300) as f32 / ONE as f32;
                        let cosine = (crate::pico8::math::p8_cos(turns) * ONE as f32) as i32;
                        actor.dx = ((-i64::from(cosine) * i64::from(ONE))
                            / i64::from(decimal(32, 10))) as i32;
                    } else if actor.id == 24 {
                        let turns = (i32::from(actor.age) * ONE / 400) as f32 / ONE as f32;
                        actor.dy = (crate::pico8::math::p8_cos(turns) * ONE as f32) as i32 / 2;
                    } else if actor.id == 25 || actor.id == 26 {
                        actor.y = (actor.y + 8 * ONE).rem_euclid(128 * ONE) - 8 * ONE;
                    } else if actor.id == 27 {
                        actor.dy = if actor.loaded() { ONE } else { 0 };
                    }
                    if actor.id == 28 {
                        actor.x = actor.center_x()
                            + i32::from(actor.group_index()) * i32::from(actor.xv()) * 8 * ONE;
                        // Source keeps player at g[1], ahead of every actor. When
                        // culling removes group 0, group 1 at index 0 reads
                        // player as its partner (port index -1).
                        let partner_index =
                            index.checked_add_signed(1 - 2 * isize::from(actor.group_index()));
                        let (partner_y, partner_gravity, partner_loaded) = match partner_index {
                            Some(partner_index) => {
                                let partner = self
                                    .actors
                                    .get(partner_index)
                                    .ok_or(BlockError::MissingScalePartner)?;
                                (partner.y, partner.gravity(), partner.loaded())
                            }
                            None => (player.y, player.gravity, false),
                        };
                        if actor.y > actor.origin_y() + 68 * ONE
                            || partner_y > actor.origin_y() + 68 * ONE
                        {
                            if actor.gravity() + partner_gravity == 0 {
                                self.score_points(7)?;
                                self.spawn(
                                    43,
                                    player.x + 3 * ONE,
                                    player.y - i32::from(player.height) * ONE,
                                )?;
                                let floaty =
                                    self.actors.newest_mut().ok_or(BlockError::MissingActor)?;
                                floaty.sprite = 196;
                                floaty.set_second_sprite(Some(201));
                            }
                            actor.set_gravity(ONE);
                            actor.dy = actor.dy.abs();
                        } else {
                            if actor.loaded() {
                                let dy = -actor.dy;
                                let y = (actor.origin_y() + 36 * ONE) * 2 - actor.y;
                                if let Some(partner_index) = partner_index {
                                    let mut partner = self.actors.at(partner_index);
                                    partner.dy = dy;
                                    partner.y = y;
                                    self.actors.set(partner_index, partner);
                                } else {
                                    player.dy = dy;
                                    player.y = y;
                                }
                            } else if !partner_loaded {
                                actor.dy = multiply(actor.dy, decimal(9, 10));
                            }
                            actor.set_rope_y(actor.y);
                        }
                    }
                    actor.y = actor.y.min(192 * ONE);
                    actor.set_loaded(false);
                }
                33..=38 => {
                    actor.sprite = [155, 156, 157, 158][(frame / 4 % 4) as usize];
                    if actor.id == 33 {
                        self.fireball_count += 1;
                    } else {
                        let angle =
                            (i64::from(actor.yv()) * 2 - 1) * i64::from(actor.age) * i64::from(ONE)
                                / 240;
                        let turns = angle.rem_euclid(i64::from(ONE)) as f32 / ONE as f32;
                        let radius = i32::from(actor.group_index()) * 4;
                        actor.x = actor.center_x()
                            + radius * (crate::pico8::math::p8_cos(turns) * ONE as f32) as i32;
                        actor.y = actor.origin_y()
                            + radius * (crate::pico8::math::p8_sin(turns) * ONE as f32) as i32;
                    }
                }
                41 | 42 => {
                    actor.sprite = [138, 137, 136]
                        [usize::from(actor.age / if actor.id == 42 { 8 } else { 2 } % 3)];
                }
                22 => {
                    if actor.age < 192 {
                        if actor.age % 32 == 31 {
                            let y = (actor.origin_y() - i32::from(actor.age) * ONE / 4)
                                .clamp(0, 104 * ONE);
                            level.set_tile(
                                actor.x.div_euclid(8 * ONE),
                                y.div_euclid(8 * ONE),
                                Tile::new(175, 0),
                            );
                            actor.set_segments(actor.segments() + 1);
                            actor.y += 8 * ONE;
                        }
                    } else {
                        actor.dy = 0;
                    }
                }
                43 => {
                    actor.dy = -i32::from(actor.countdown()) * ONE / 100;
                }
                46 => {
                    actor.dy = if self.hit_pole { ONE } else { 0 };
                }
                47 if self.transition_timer > 0 && self.level_time_zero => {
                    actor.y = (actor.y - ONE / 2).max(52 * ONE);
                }
                48 => {
                    let (sprite, second) = crate::vec_ext::entry(
                        &data::NUMBER_SPRITES,
                        usize::from(self.flag_score - 1),
                    );
                    actor.sprite = sprite;
                    actor.set_second_sprite(second);
                    actor.y = (actor.y - ONE).max(21 * ONE);
                }
                49 => {
                    let column = actor.x.div_euclid(8 * ONE);
                    let row = actor.y.div_euclid(8 * ONE);
                    if level.tile(column, row) == Tile::new(3, 0) {
                        level.set_tile(column, row, Tile::new(6, 11));
                    }
                }
                _ => {}
            }
            if actor.y < 128 * ONE {
                actor.x += actor.dx;
            }
            actor.y += actor.dy;
            if actor.countdown() > 0 {
                actor.set_countdown(actor.countdown() - 1);
                if actor.countdown() == 900 {
                    actor.set_layer(1);
                    actor.set_countdown(-1);
                    if matches!(actor.id, 18..=21) {
                        actor.set_flags(128 << 3);
                        actor.dx = ONE / 2;
                        actor.dy = 0;
                        actor.set_gravity(ONE);
                        if actor.id == 20 {
                            actor.set_gravity(ONE / 2);
                            actor.set_bounce(-3 * ONE / 2);
                        }
                        if actor.id == 19 {
                            actor.dx = 0;
                        }
                    }
                }
            }
            actor.age = actor.age.wrapping_add(1);
            if actor.flags() & (1 << 3) != 0 {
                actor.set_flip_x(actor.dx > 0);
            }
            self.actors.set(index, actor);
        }
        if self.hit_pole || self.hit_axe {
            // Player tn assigns global o to final captured target. Finish
            // actors do not run tn; retain moved target before clear_entities.
            // Source lvltime calls addscore(1,x) with undefined x, so each
            // time bonus creates invisible floaty from this surviving reference.
            self.time_bonus_target = count
                .checked_sub(1)
                .and_then(|index| self.actors.get(index));
            self.actors.retain(|actor| actor.flags() & (2) != 0);
        }
        let range = if level.kind == 4 { 384 } else { 136 };
        self.actors.retain(|actor| {
            actor.countdown() != 0
                && actor.y <= 255 * ONE
                && (matches!(level_number, 16 | 28 | 32)
                    || (actor.x - (camera + 64 * ONE)).abs() <= (range + 32) * ONE)
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write;

    #[test]
    fn draw_snapshot_preserves_all_nonvelocity_bits() {
        assert_eq!(core::mem::size_of::<DrawActor>(), 32);
        for definition in data::BLOCK_ACTORS.iter() {
            for bits in [0_i32, -1, i32::MIN, i32::MAX, 0x12345678] {
                let mut actor = Actor::from_definition(definition, bits, !bits, false);
                actor.aux = [bits, !bits, bits.rotate_left(7)];
                actor.metadata = bits as u32;
                actor.attributes = bits as u16;
                actor.age = !bits as u16;
                actor.second = bits as u8;
                actor.sprite = !bits as u8;
                actor.state = bits as u8;
                actor.dx = bits;
                actor.dy = !bits;
                let snapshot = actor.draw_snapshot().expand();
                actor.dx = 0;
                actor.dy = 0;
                assert_eq!(snapshot, actor);
            }
        }
    }

    #[test]
    fn packed_metadata_preserves_countdown_range_and_neighbors() {
        assert!(core::mem::size_of::<Actor>() <= 40);
        let mut blocks = Blocks::new();
        blocks.spawn(40, 40 * ONE, 64 * ONE).unwrap();
        let actor = blocks.actors.regular_mut(0).unwrap();
        let gravity = actor.gravity();
        for countdown in -2_i16..=1021 {
            let flags = countdown.rem_euclid(2048) as u16;
            let width = countdown.rem_euclid(32) as u8;
            let layer = countdown.rem_euclid(3) as i8 - 1;
            let upper = match countdown.rem_euclid(3) {
                0 => None,
                1 => Some([160, 161]),
                _ => Some([162, 161]),
            };
            actor.set_countdown(countdown);
            actor.set_width(width);
            actor.set_layer(layer);
            actor.set_upper_sprites(upper);
            actor.set_flags(flags);
            assert_eq!(actor.countdown(), countdown);
            assert_eq!(actor.width(), width);
            assert_eq!(actor.layer(), layer);
            assert_eq!(actor.upper_sprites(), upper);
            assert_eq!(actor.flags(), flags);
            assert_eq!(actor.hp(), 5);
            assert_eq!(actor.gravity(), gravity);
            actor.set_countdown(0);
            actor.set_flags(0);
            assert_eq!(actor.upper_sprites(), upper);
            assert_eq!(actor.width(), width);
            assert_eq!(actor.layer(), layer);
        }
    }

    #[test]
    fn packed_actor_attributes_preserve_neighbors_and_exact_gravity() {
        let mut blocks = Blocks::new();
        blocks.spawn(40, 40 * ONE, 64 * ONE).unwrap();
        let actor = blocks.actors.regular_mut(0).unwrap();
        for value in 0..=15 {
            actor.set_spawn_params(value, 15 - u16::from(value), u16::from(value));
            actor.set_hp(15 - value);
            for gravity in GRAVITIES {
                actor.set_gravity(gravity);
                actor.set_flip_x(value & 1 != 0);
                actor.set_flip_y(value & 2 != 0);
                actor.set_grounded(value & 4 != 0);
                actor.set_loaded(value & 8 != 0);
                actor.set_bounce(if value & 1 == 0 { 0 } else { NO_BOUNCE });
                assert_eq!(actor.gravity(), gravity);
                assert_eq!(actor.hp(), 15 - value);
                assert_eq!(actor.group_index(), value);
                assert_eq!(actor.xv(), 15 - u16::from(value));
                assert_eq!(actor.yv(), u16::from(value));
                assert_eq!(actor.flip_x(), value & 1 != 0);
                assert_eq!(actor.flip_y(), value & 2 != 0);
                assert_eq!(actor.grounded(), value & 4 != 0);
                assert_eq!(actor.loaded(), value & 8 != 0);
                assert_eq!(actor.bounce() == 0, value & 1 == 0);
            }
        }
    }

    #[test]
    fn bump_motion_and_tile_lock_cover_fireball_collision_bound() {
        let mut level = Level::new();
        level.set_tile(16, 8, Tile::new(6, 0));
        let mut blocks = Blocks::new();
        blocks.hit(&mut level, 132 * ONE, 68 * ONE, 1).unwrap();
        for frame in 0..9 {
            let count = blocks.begin_frame();
            // Removed tile cannot create a second bump in same cell.
            blocks.hit(&mut level, 132 * ONE, 68 * ONE, 1).unwrap();
            assert_eq!(
                blocks.actors.iter().filter(|actor| actor.id == 16).count(),
                1
            );
            let bump = blocks.actors.iter().find(|actor| actor.id == 16).unwrap();
            assert_eq!(bump.x, 132 * ONE);
            assert!((-5 * ONE..=2 * ONE).contains(&(bump.y + bump.dy - 68 * ONE)));
            blocks
                .update(&mut level, count, frame, 0, &mut Player::new(24, 92), 1)
                .unwrap();
        }
        assert!(blocks.actors.iter().all(|actor| actor.id != 16));
        assert_eq!(level.tile(16, 8), Tile::new(6, 0));
        // Test every quarter-pixel projectile position against every bump
        // cell whose allowed motion could overlap it. Includes phase skew
        // between earlier and later actors in captured-count update.
        for fire_x in 0_i32..32 * 4 {
            for fire_y in 0_i32..32 * 4 {
                let mut candidates = 0;
                for column in 0..5 {
                    for row in 0..5 {
                        let x = (column * 8 + 4) * 4;
                        let low_y = (row * 8 + 4 - 5) * 4;
                        let high_y = (row * 8 + 4 + 2) * 4;
                        if (fire_x - x).abs() < 6 * 4
                            && fire_y > low_y - 6 * 4
                            && fire_y < high_y + 6 * 4
                        {
                            candidates += 1;
                        }
                    }
                }
                assert!(candidates <= MAX_BUMP_COLLISIONS);
            }
        }
    }

    fn tick(blocks: &mut Blocks, level: &mut Level, frame: u32) {
        let count = blocks.begin_frame();
        blocks
            .update(level, count, frame, 0, &mut Player::new(24, 92), 1)
            .unwrap();
    }

    #[test]
    fn bowser_and_projectiles_match_original_lua() {
        let mut reference = include_str!("data/bowser_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'));
        for case in 0..9 {
            let mut label = heapless::String::<8>::new();
            write!(label, "C,{case}").unwrap();
            assert_eq!(reference.next().unwrap(), label.as_str());
            let mut level = Level::new();
            level.load(4).unwrap();
            for row in 0..14 {
                for column in 0..i32::from(level.width_tiles) {
                    level.set_tile(column, row, Tile::default());
                }
            }
            for column in 0..=100 {
                level.set_tile(column, 8, Tile::new(1, 0));
            }
            let mut blocks = Blocks::new();
            let mut player = Player::new(24, 55);
            if case == 1 {
                player.x = 90 * ONE;
            }
            if case == 2 {
                player.y = 44 * ONE;
            }
            blocks
                .spawn(
                    if case == 6 {
                        39
                    } else if case == 7 {
                        31
                    } else {
                        40
                    },
                    70 * ONE,
                    if case == 6 || case == 7 {
                        55 * ONE
                    } else {
                        113 * ONE / 2
                    },
                )
                .unwrap();
            if case == 6 || case == 7 {
                blocks.actors.regular_mut(0).unwrap().dx = -3 * ONE / 4;
            }
            if case == 6 {
                blocks.actors.regular_mut(0).unwrap().dy = ONE / 2;
            }
            for frame in 0..900 {
                if case == 4 && frame == 20 {
                    blocks.hit_axe = true;
                    blocks.transition_timer = 900;
                }
                if case == 5 && frame == 20 {
                    blocks.actors.regular_mut(0).unwrap().set_hp(0);
                }
                if case == 8 && (10..=50).contains(&frame) && frame % 10 == 0 {
                    let boss = blocks.actors.at(0);
                    blocks.spawn(33, boss.x, boss.y).unwrap();
                    let fire = blocks.actors.newest_mut().unwrap();
                    fire.dx = 0;
                    fire.dy = 0;
                    fire.set_gravity(0);
                }
                let count = blocks.begin_frame();
                blocks
                    .update(
                        &mut level,
                        count,
                        frame,
                        0,
                        &mut player,
                        if case >= 3 { 24 } else { 4 },
                    )
                    .unwrap();
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("F"));
                macro_rules! check {
                    ($value:expr) => {
                        assert_eq!(
                            f64::from($value),
                            fields.next().unwrap().parse::<f64>().unwrap(),
                            "case {case} frame {frame} {}",
                            stringify!($value)
                        );
                    };
                }
                macro_rules! fixed {
                    ($value:expr) => {
                        let expected =
                            fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                        assert!(
                            (f64::from($value) - expected).abs() <= f64::from(ONE) / 16.0,
                            "case {case} frame {frame} {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(frame);
                check!(blocks.actors.len() as u32);
                check!(blocks.score);
                check!(blocks.rng.lo);
                check!(blocks.rng.hi);
                for actor in blocks.actors.iter() {
                    fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("A"));
                    check!(actor.id);
                    fixed!(actor.x);
                    fixed!(actor.y);
                    fixed!(actor.dx);
                    fixed!(actor.dy);
                    let mut sprite = heapless::String::<32>::new();
                    write!(sprite, "{}", actor.sprite).unwrap();
                    if let Some(second) = actor.second_sprite() {
                        write!(sprite, ":{second}").unwrap();
                    }
                    if let Some([left, right]) = actor.upper_sprites() {
                        write!(sprite, ":{left}:{right}").unwrap();
                    }
                    assert_eq!(
                        sprite.as_str(),
                        fields.next().unwrap(),
                        "case {case} frame {frame}"
                    );
                    check!(actor.countdown());
                    check!(actor.age);
                    assert_eq!(
                        f64::from(actor.flags()) / 8.0,
                        fields.next().unwrap().parse::<f64>().unwrap()
                    );
                    check!(actor.hp());
                    check!(actor.timer2());
                    check!(actor.timer3());
                    check!(u8::from(actor.flip_x()));
                    check!(u8::from(actor.flip_y()));
                }
                for sound in &blocks.sounds {
                    fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    check!(sound.id);
                    check!(sound.channel);
                }
                blocks.transition_timer = blocks.transition_timer.saturating_sub(1);
            }
        }
        assert!(reference.next().is_none());
    }

    #[test]
    fn rotating_firebars_match_original_lua() {
        let mut reference = include_str!("data/firebar_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut cases = 0;
        let mut checkpoints = 0;
        while let Some(header) = reference.next() {
            let mut fields = header.split(',');
            assert_eq!(fields.next(), Some("C"));
            let id = fields.next().unwrap().parse::<u8>().unwrap();
            let radius = fields.next().unwrap().parse::<u8>().unwrap();
            let direction = fields.next().unwrap().parse::<u16>().unwrap();
            let mut level = Level::new();
            level.kind = 4;
            let mut blocks = Blocks::new();
            blocks.spawn(id, 40 * ONE, 64 * ONE).unwrap();
            blocks
                .actors
                .regular_mut(0)
                .unwrap()
                .set_group_index(radius);
            blocks.actors.regular_mut(0).unwrap().set_yv(direction);
            for frame in 0..450 {
                let count = blocks.begin_frame();
                blocks
                    .update(&mut level, count, frame, 0, &mut Player::new(24, 92), 4)
                    .unwrap();
                let Some(line) = reference.peek() else { break };
                if !line.starts_with("F,") {
                    break;
                }
                if line.split(',').nth(1).unwrap().parse::<u32>().unwrap() != frame {
                    continue;
                }
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("F"));
                assert_eq!(frame, fields.next().unwrap().parse::<u32>().unwrap());
                let actor = blocks.actors.at(0);
                for actual in [actor.x, actor.y] {
                    let expected = fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                    assert!(
                        (f64::from(actual) - expected).abs() <= f64::from(ONE) / 16.0,
                        "id {id}, radius {radius}, direction {direction}, frame {frame}: {actual} vs {expected}"
                    );
                }
                assert_eq!(actor.sprite, fields.next().unwrap().parse::<u8>().unwrap());
                assert_eq!(actor.age, fields.next().unwrap().parse::<u16>().unwrap());
                assert_eq!(
                    f64::from(actor.flags()) / 8.0,
                    fields.next().unwrap().parse::<f64>().unwrap()
                );
                assert!(fields.next().is_none());
                checkpoints += 1;
            }
            cases += 1;
        }
        assert_eq!(cases, 50);
        assert_eq!(checkpoints, 3450);
    }

    #[test]
    fn platform_motion_and_width_match_original_lua() {
        let mut reference = include_str!("data/platform_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'));
        let mut checkpoints = 0;
        for id in [23, 24, 25, 26, 27, 29] {
            for case in 0..6 {
                let mut level = Level::new();
                level.kind = if case == 1 { 4 } else { 1 };
                let mut blocks = Blocks::new();
                blocks.quest = case == 2;
                blocks
                    .spawn(id, 72 * ONE, if case == 5 { 190 * ONE } else { 60 * ONE })
                    .unwrap();
                for frame in 0..450 {
                    let count = blocks.begin_frame();
                    if case == 4 {
                        for actor in blocks.actors.regular_iter_mut() {
                            actor.set_loaded(frame < 20);
                        }
                    }
                    blocks
                        .update(
                            &mut level,
                            count,
                            frame,
                            0,
                            &mut Player::new(24, 92),
                            if case == 3 { 19 } else { 1 },
                        )
                        .unwrap();
                    if frame >= 12 && frame % 16 != 0 && ![19, 20, 449].contains(&frame) {
                        continue;
                    }
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("F"));
                    macro_rules! check {
                        ($fields:ident,$value:expr) => {
                            assert_eq!(
                                f64::from($value),
                                $fields.next().unwrap().parse::<f64>().unwrap(),
                                "id {id}, case {case}, frame {frame}, {}",
                                stringify!($value)
                            );
                        };
                    }
                    check!(fields, id);
                    check!(fields, case);
                    check!(fields, frame);
                    check!(fields, blocks.score);
                    check!(fields, blocks.lives);
                    check!(fields, blocks.actors.len() as u32);
                    for actor in blocks.actors.iter() {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("A"));
                        check!(fields, actor.id);
                        for actual in [actor.x, actor.y, actor.dx, actor.dy] {
                            let expected =
                                fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                            assert!(
                                (f64::from(actual) - expected).abs() <= f64::from(ONE) / 16.0,
                                "id {id}, case {case}, frame {frame}: {actual} vs {expected}"
                            );
                        }
                        let mut sprite = heapless::String::<16>::new();
                        for column in 0..actor.width().div_ceil(8) {
                            if column > 0 {
                                sprite.push(':').unwrap();
                            }
                            write!(sprite, "{}", actor.sprite).unwrap();
                        }
                        assert_eq!(sprite.as_str(), fields.next().unwrap());
                        check!(fields, actor.countdown());
                        check!(fields, actor.age);
                        check!(fields, actor.width());
                        check!(fields, actor.definition().height);
                        assert!(fields.next().is_none());
                    }
                    checkpoints += 1;
                }
            }
        }
        assert_eq!(checkpoints, 1548);
        assert!(reference.next().is_none());
    }

    #[test]
    fn koopa_variant_motion_matches_original_lua() {
        let mut reference = include_str!("data/koopa_variants_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'));
        let mut checkpoints = 0;
        for id in 4..=8 {
            for case in 0..8 {
                let mut level = Level::new();
                level.kind = if case == 1 { 2 } else { 1 };
                for column in 0..480 {
                    if case != 2 || column < 9 {
                        level.set_tile(column, 12, Tile::new(2, 0));
                    }
                }
                if case == 3 || case == 4 {
                    for row in 0..12 {
                        level.set_tile(if case == 3 { 10 } else { 8 }, row, Tile::new(2, 0));
                    }
                }
                let mut blocks = Blocks::new();
                blocks.quest = case == 7;
                blocks
                    .spawn(
                        id,
                        72 * ONE,
                        if case == 0 { 60 * ONE } else { 185 * ONE / 2 },
                    )
                    .unwrap();
                if case == 3 || case == 4 {
                    let actor = blocks.actors.newest_mut().unwrap();
                    actor.x = 76 * ONE;
                    actor.y = 80 * ONE;
                    actor.dx = if case == 3 { 2 * ONE } else { -2 * ONE };
                } else if case == 5 || case == 7 {
                    let actor = blocks.actors.newest_mut().unwrap();
                    actor.dx = 0;
                    actor.set_bounce(NO_BOUNCE);
                } else if case == 6 {
                    blocks.actors.newest_mut().unwrap().dx = ONE / 4;
                    blocks.spawn(2, 78 * ONE, 185 * ONE / 2).unwrap();
                }
                for frame in 0..450 {
                    let count = blocks.begin_frame();
                    blocks
                        .update(&mut level, count, frame, 0, &mut Player::new(24, 92), 1)
                        .unwrap();
                    if frame >= 12
                        && frame % 16 != 0
                        && ![359, 360, 419, 420, 421, 449].contains(&frame)
                    {
                        continue;
                    }
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("F"));
                    macro_rules! check {
                        ($fields:ident, $value:expr) => {
                            assert_eq!(
                                f64::from($value),
                                $fields.next().unwrap().parse::<f64>().unwrap(),
                                "id {id}, case {case}, frame {frame}, {}",
                                stringify!($value)
                            );
                        };
                    }
                    check!(fields, id);
                    check!(fields, case);
                    check!(fields, frame);
                    check!(fields, blocks.score);
                    check!(fields, blocks.lives);
                    check!(fields, blocks.actors.len() as u32);
                    assert!(fields.next().is_none());
                    for actor in blocks.actors.iter() {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("A"));
                        check!(fields, actor.id);
                        for actual in [actor.x, actor.y, actor.dx, actor.dy] {
                            let expected =
                                fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                            assert!(
                                (f64::from(actual) - expected).abs() <= f64::from(ONE) / 16.0,
                                "id {id}, case {case}, frame {frame}, actor {}: {actual} vs {expected}",
                                actor.id
                            );
                        }
                        let mut sprite = heapless::String::<16>::new();
                        write!(sprite, "{}", actor.sprite).unwrap();
                        if let Some(second) = actor.second_sprite() {
                            write!(sprite, ":{second}").unwrap();
                        }
                        assert_eq!(
                            sprite.as_str(),
                            fields.next().unwrap(),
                            "id {id}, case {case}, frame {frame}"
                        );
                        check!(fields, actor.countdown());
                        check!(fields, actor.age);
                        assert_eq!(
                            f64::from(actor.flags()) / 8.0,
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                        check!(fields, u8::from(actor.flip_x()));
                        check!(fields, u8::from(actor.flip_y()));
                        assert_eq!(
                            actor.colors(level.kind),
                            fields.next().unwrap(),
                            "id {id}, case {case}, frame {frame}"
                        );
                        check!(fields, actor.chain());
                        check!(fields, actor.layer());
                        check!(fields, actor.definition().width);
                        check!(fields, actor.definition().height);
                        check!(fields, actor.wings().unwrap_or(0));
                        assert!(fields.next().is_none());
                    }
                    for sound in &blocks.sounds {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("S"));
                        check!(fields, sound.id);
                        check!(fields, sound.channel);
                    }
                    checkpoints += 1;
                }
            }
        }
        assert_eq!(checkpoints, 1840);
        assert!(reference.next().is_none());
    }

    #[test]
    fn water_enemy_motion_and_fireball_defeat_match_original_lua() {
        let mut reference = include_str!("data/water_enemies_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'));
        let mut checkpoints = 0;
        for id in 50..=54 {
            for case in 0..8 {
                let mut level = Level::new();
                level.kind = 10 + case % 3;
                let mut blocks = Blocks::new();
                let mut player = Player::new(
                    if case == 1 { 120 } else { 24 },
                    if case == 2 { 20 } else { 80 },
                );
                player.height = if case == 3 { 15 } else { 7 };
                blocks.spawn(id, 72 * ONE, 60 * ONE).unwrap();
                blocks
                    .actors
                    .regular_mut(0)
                    .unwrap()
                    .set_yv(u16::from(case % 4));
                if case == 4 {
                    blocks.actors.regular_mut(0).unwrap().dx = decimal(4, 10);
                }
                for frame in 0..450 {
                    if case == 5 {
                        player.x = if frame < 150 { 120 } else { 24 } * ONE;
                        player.y = if frame < 200 { 20 } else { 92 } * ONE;
                    }
                    if case == 6 && frame == 90 && !blocks.actors.is_empty() {
                        blocks.defeat_enemy(0, level.kind, 33);
                    }
                    if case == 7 && frame == 90 && !blocks.actors.is_empty() {
                        let target = blocks.actors.at(0);
                        blocks.spawn(33, target.x, target.y).unwrap();
                        let fire = blocks.actors.newest_mut().unwrap();
                        fire.dx = 0;
                        fire.dy = 0;
                        fire.set_gravity(0);
                    }
                    let count = blocks.begin_frame();
                    blocks
                        .update(&mut level, count, frame, 0, &mut player, 20)
                        .unwrap();
                    if frame >= 12
                        && frame % 16 != 0
                        && ![90, 359, 360, 419, 420, 421, 449].contains(&frame)
                    {
                        continue;
                    }
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("F"));
                    macro_rules! check {
                        ($fields:ident, $value:expr) => {
                            assert_eq!(
                                f64::from($value),
                                $fields.next().unwrap().parse::<f64>().unwrap(),
                                "id {id}, case {case}, frame {frame}, {}",
                                stringify!($value)
                            );
                        };
                    }
                    check!(fields, id);
                    check!(fields, case);
                    check!(fields, frame);
                    check!(fields, blocks.score);
                    check!(fields, blocks.lives);
                    check!(fields, blocks.actors.len() as u32);
                    assert!(fields.next().is_none());
                    for actor in blocks.actors.iter() {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("A"));
                        check!(fields, actor.id);
                        for actual in [actor.x, actor.y, actor.dx, actor.dy] {
                            let expected =
                                fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                            assert!(
                                (f64::from(actual) - expected).abs() <= f64::from(ONE) / 16.0,
                                "id {id}, case {case}, frame {frame}, actor {}: {actual} vs {expected}",
                                actor.id
                            );
                        }
                        let mut sprite = heapless::String::<16>::new();
                        write!(sprite, "{}", actor.sprite).unwrap();
                        if let Some(second) = actor.second_sprite() {
                            write!(sprite, ":{second}").unwrap();
                        }
                        assert_eq!(
                            sprite.as_str(),
                            fields.next().unwrap(),
                            "id {id}, case {case}, frame {frame}"
                        );
                        check!(fields, actor.countdown());
                        check!(fields, actor.age);
                        assert_eq!(
                            f64::from(actor.flags()) / 8.0,
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                        check!(fields, u8::from(actor.flip_x()));
                        check!(fields, u8::from(actor.flip_y()));
                        assert_eq!(
                            actor.colors(level.kind),
                            fields.next().unwrap(),
                            "id {id}, case {case}, frame {frame}"
                        );
                        check!(fields, actor.chain());
                        check!(fields, actor.layer());
                        check!(fields, actor.definition().width);
                        check!(fields, actor.definition().height);
                        check!(fields, actor.wings().unwrap_or(0));
                        assert!(fields.next().is_none());
                    }
                    for sound in &blocks.sounds {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("S"));
                        check!(fields, sound.id);
                        check!(fields, sound.channel);
                    }
                    checkpoints += 1;
                }
            }
        }
        assert_eq!(checkpoints, 1880);
        assert!(reference.next().is_none());
    }

    #[test]
    fn remaining_enemy_spawning_motion_and_defeat_match_original_lua() {
        let mut reference = include_str!("data/enemy_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for id in [9, 10, 11, 13, 14, 15, 32, 55] {
            for case in 0..6 {
                let mut level = Level::new();
                level.kind = if case == 2 { 4 } else { 1 };
                let floor = if case == 1 {
                    4
                } else if case == 2 {
                    8
                } else {
                    12
                };
                for column in 0..480 {
                    level.set_tile(column, floor, Tile::new(1, 0));
                }
                let mut blocks = Blocks::new();
                blocks.quest = case == 3;
                let mut player = Player::new(24, 80);
                let y = if id == 11 {
                    floor * 8 * ONE - 15 * ONE / 2
                } else if id == 10 {
                    20 * ONE
                } else {
                    60 * ONE
                };
                blocks.spawn(id, 72 * ONE, y).unwrap();
                blocks.frobs = u32::from(blocks.actors.at(0).flags() & 1) << 13;
                for frame in 0..1500 {
                    if case == 4 {
                        player.x = if frame % 400 < 200 { 120 } else { 24 } * ONE;
                        player.y = if frame % 500 < 250 { 20 } else { 92 } * ONE;
                    }
                    if case == 5 && frame == 40 && !blocks.actors.is_empty() {
                        blocks.defeat_enemy(0, level.kind, 33);
                    }
                    let count = blocks.begin_frame();
                    blocks
                        .update(&mut level, count, frame, 0, &mut player, 20)
                        .unwrap();
                    let Some(line) = reference.peek() else { break };
                    let header: heapless::Vec<&str, 16> = line.split(',').collect();
                    if header[1].parse::<u8>().unwrap() != id
                        || header[2].parse::<u8>().unwrap() != case
                        || header[3].parse::<u32>().unwrap() != frame
                    {
                        continue;
                    }
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("F"));
                    macro_rules! check {
                        ($fields:ident, $value:expr) => {
                            assert_eq!(
                                f64::from($value),
                                $fields.next().unwrap().parse::<f64>().unwrap(),
                                "id {id}, case {case}, frame {frame}, {}",
                                stringify!($value)
                            );
                        };
                    }
                    check!(fields, id);
                    check!(fields, case);
                    check!(fields, frame);
                    check!(fields, blocks.score);
                    check!(fields, blocks.lives);
                    check!(fields, blocks.actors.len() as u32);
                    check!(fields, blocks.rng.lo);
                    check!(fields, blocks.rng.hi);
                    check!(fields, u8::from(blocks.frenzy));
                    check!(fields, blocks.spiny_count);
                    assert_eq!(
                        f64::from(blocks.frobs) / f64::from(ONE),
                        fields.next().unwrap().parse::<f64>().unwrap(),
                        "id {id} case {case} frame {frame} frobs"
                    );
                    assert!(fields.next().is_none());
                    for actor in blocks.actors.iter() {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("A"));
                        check!(fields, actor.id);
                        for actual in [actor.x, actor.y, actor.dx, actor.dy] {
                            let expected =
                                fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                            assert!(
                                (f64::from(actual) - expected).abs() <= f64::from(ONE) / 16.0,
                                "id {id}, case {case}, frame {frame}, actor {}: {actual} vs {expected}",
                                actor.id
                            );
                        }
                        let mut sprite = heapless::String::<16>::new();
                        write!(sprite, "{}", actor.sprite).unwrap();
                        if let Some(second) = actor.second_sprite() {
                            write!(sprite, ":{second}").unwrap();
                        }
                        assert_eq!(
                            sprite.as_str(),
                            fields.next().unwrap(),
                            "id {id}, case {case}, frame {frame}"
                        );
                        check!(fields, actor.countdown());
                        check!(fields, actor.age);
                        assert_eq!(
                            f64::from(actor.flags()) / 8.0,
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                        check!(fields, u8::from(actor.flip_x()));
                        check!(fields, u8::from(actor.flip_y()));
                        assert_eq!(
                            actor.colors(level.kind),
                            fields.next().unwrap(),
                            "id {id}, case {case}, frame {frame}"
                        );
                        check!(fields, actor.chain());
                        check!(fields, actor.layer());
                        check!(fields, actor.definition().width);
                        check!(fields, actor.definition().height);
                        check!(fields, actor.wings().unwrap_or(0));
                        check!(fields, actor.hp());
                        check!(fields, actor.timer2());
                        check!(fields, actor.timer3());
                        assert!(fields.next().is_none());
                    }
                    for sound in &blocks.sounds {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("S"));
                        check!(fields, sound.id);
                        check!(fields, sound.channel);
                    }
                    checkpoints += 1;
                }
            }
        }
        assert_eq!(checkpoints, 5244);
        assert!(reference.next().is_none());
    }

    #[test]
    fn live_spawn_gates_match_original_factory_for_all_actors() {
        let mut blocks = Blocks::new();
        let mut count = 0;
        for line in include_str!("data/factory_reference.csv").lines() {
            if line.starts_with('#') {
                continue;
            }
            let values: heapless::Vec<u32, 7> = line
                .split(',')
                .map(|value| value.parse::<f64>().unwrap() as u32)
                .collect();
            let id = values[0] as u8;
            blocks.actors.clear();
            blocks.quest = values[1] != 0;
            blocks.frobs = values[3];
            let result = blocks.spawn_live(
                super::super::spawn::SpawnAttempt {
                    entity: id,
                    x: 36 * ONE,
                    y: 44 * ONE,
                    center_x: 40 * ONE,
                    center_y: 48 * ONE,
                    xv: 3,
                    yv: 4,
                    group_index: 2,
                },
                values[2] as u8,
            );
            let supported = data::BLOCK_ACTORS
                .iter()
                .any(|definition| definition.id == id);
            if values[4] == 0 || supported {
                assert_eq!(result, Ok(()), "{line}");
                assert_eq!(blocks.actors.len(), values[4] as usize, "{line}");
                assert_eq!(blocks.frobs, values[5], "{line}");
                if let Some(actor) = blocks.actors.last() {
                    assert_eq!(u32::from(actor.flags()) << 13, values[6], "{line}");
                    if matches!(id, 12 | 22 | 28 | 34..=38) {
                        // Only these source functions consume spawn origin.
                        assert_eq!(actor.origin_y(), 48 * ONE, "{line}");
                    }
                }
            } else {
                assert_eq!(result, Err(BlockError::UnsupportedActor(id)), "{line}");
                assert_eq!(blocks.frobs, values[3], "{line}");
                assert!(blocks.actors.is_empty(), "{line}");
            }
            count += 1;
        }
        assert_eq!(count, 880);
    }

    #[test]
    fn coin_block_keeps_hit_frame_invisible_then_restores_on_ninth_update() {
        let mut level = Level::new();
        level.load(1).unwrap();
        let mut blocks = Blocks::new();
        assert_eq!(level.tile(16, 8).block_kind(), 1);
        let count = blocks.begin_frame();
        blocks.hit(&mut level, 132 * ONE, 68 * ONE, 1).unwrap();
        blocks
            .update(&mut level, count, 0, 0, &mut Player::new(24, 92), 1)
            .unwrap();
        assert_eq!(blocks.coins, 1);
        assert_eq!(blocks.score, 200);
        assert_eq!(
            blocks
                .actors
                .iter()
                .map(|a| a.id)
                .collect::<heapless::Vec<_, 4>>()
                .as_slice(),
            &[17, 16]
        );
        assert_eq!(blocks.actors.at(1).sprite, 0);
        assert_eq!(blocks.actors.at(1).countdown(), 9);
        assert_eq!(level.tile(16, 8), Tile::new(0, 1));
        assert_eq!(
            blocks.sounds.as_slice(),
            &[Sound { id: 7, channel: 0 }, Sound { id: 16, channel: 2 }]
        );
        for frame in 1..=8 {
            tick(&mut blocks, &mut level, frame);
        }
        assert_eq!(level.tile(16, 8), Tile::new(0, 1));
        assert_eq!(blocks.actors.at(1).y, 68 * ONE);
        tick(&mut blocks, &mut level, 9);
        assert_eq!(level.tile(16, 8), Tile::new(3, 0));
        assert!(!blocks.actors.iter().any(|actor| actor.id == 16));
        for frame in 10..=24 {
            tick(&mut blocks, &mut level, frame);
        }
        assert_eq!(blocks.actors.len(), 1);
        assert_eq!(blocks.actors.at(0).id, 43);
        assert_eq!(blocks.actors.at(0).countdown(), 48);
        assert_eq!(blocks.actors.at(0).age, 0);
    }

    #[test]
    fn multi_coin_timer_rewrites_used_block_and_stops_after_expiry() {
        let mut level = Level::new();
        let mut blocks = Blocks::new();
        level.set_tile(16, 8, Tile::new(6, 4));
        blocks.hit(&mut level, 132 * ONE, 68 * ONE, 1).unwrap();
        for frame in 1..=9 {
            tick(&mut blocks, &mut level, frame);
        }
        assert_eq!(level.tile(16, 8), Tile::new(3, 0));
        assert_eq!(blocks.actors.last().unwrap().id, 49);
        assert_eq!(blocks.actors.last().unwrap().age, 0);
        tick(&mut blocks, &mut level, 10);
        assert_eq!(level.tile(16, 8), Tile::new(6, 11));
        blocks.hit(&mut level, 132 * ONE, 68 * ONE, 1).unwrap();
        assert_eq!(blocks.coins, 2);
        for frame in 11..=19 {
            tick(&mut blocks, &mut level, frame);
        }
        assert_eq!(level.tile(16, 8), Tile::new(3, 0));
        tick(&mut blocks, &mut level, 20);
        assert_eq!(level.tile(16, 8), Tile::new(6, 11));
        for frame in 21..=249 {
            tick(&mut blocks, &mut level, frame);
        }
        assert!(!blocks.actors.iter().any(|actor| actor.id == 49));
        blocks.hit(&mut level, 132 * ONE, 68 * ONE, 1).unwrap();
        for frame in 250..=258 {
            tick(&mut blocks, &mut level, frame);
        }
        assert_eq!(level.tile(16, 8), Tile::new(3, 0));
    }

    #[test]
    fn item_emerges_after_spawn_delay_and_star_bounces_after_landing() {
        let mut level = Level::new();
        level.load(1).unwrap();
        let mut blocks = Blocks::new();
        level.set_tile(16, 8, Tile::new(6, 6));
        blocks.hit(&mut level, 132 * ONE, 68 * ONE, 1).unwrap();
        for frame in 1..=9 {
            tick(&mut blocks, &mut level, frame);
        }
        let star = blocks.actors.iter().find(|actor| actor.id == 20).unwrap();
        assert_eq!(star.countdown(), 935);
        assert_eq!(star.layer(), 0);
        for frame in 10..=44 {
            tick(&mut blocks, &mut level, frame);
        }
        let star = blocks.actors.iter().find(|actor| actor.id == 20).unwrap();
        assert_eq!(star.countdown(), -1);
        assert_eq!(star.layer(), 1);
        assert_eq!(star.dy, 0);
        assert_eq!(star.dx, ONE / 2);
        assert_eq!(star.gravity(), ONE / 2);
        let mut bounced = false;
        for frame in 45..=120 {
            tick(&mut blocks, &mut level, frame);
            bounced |= blocks
                .actors
                .iter()
                .any(|actor| actor.id == 20 && actor.dy == -3 * ONE / 2);
        }
        assert!(bounced);
    }

    #[test]
    fn coin_removal_is_once_and_hundredth_coin_adds_life_without_floaty_score() {
        let mut level = Level::new();
        let mut blocks = Blocks::new();
        blocks.coins = 99;
        blocks.score = u32::MAX - 100;
        level.set_tile(3, 11, Tile::new(142, 0));
        for _ in 0..3 {
            blocks.collect_at(&mut level, 24 * ONE, 92 * ONE).unwrap();
        }
        assert_eq!(blocks.coins, 0);
        assert_eq!(blocks.score, 99);
        assert_eq!(blocks.lives, 4);
        assert_eq!(
            blocks.sounds.as_slice(),
            &[Sound { id: 16, channel: 2 }, Sound { id: 10, channel: 1 }]
        );
        assert!(blocks.actors.is_empty());
    }

    #[test]
    fn actor_capacity_failure_is_reported() {
        let mut blocks = Blocks::new();
        for _ in 0..super::super::actors::MAX_REGULAR {
            blocks.spawn(49, 0, 0).unwrap();
        }
        for _ in 0..MAX_DEBRIS {
            blocks.spawn(45, 0, 0).unwrap();
        }
        assert_eq!(blocks.spawn(49, 0, 0), Err(BlockError::TooManyActors));
    }

    #[test]
    fn fireball_can_defeat_every_map_spawn_in_one_captured_update() {
        let mut level = Level::new();
        level.kind = 1;
        let mut blocks = Blocks::new();
        blocks.spawn(33, 72 * ONE, 88 * ONE).unwrap();
        blocks.actors.regular_mut(0).unwrap().dx = 0;
        blocks.actors.regular_mut(0).unwrap().dy = 0;
        for _ in 0..data::MAX_SPAWN_ATTEMPTS {
            blocks.spawn(2, 72 * ONE, 185 * ONE / 2).unwrap();
        }
        let count = blocks.begin_frame();
        blocks
            .update(&mut level, count, 0, 0, &mut Player::new(24, 92), 1)
            .unwrap();
        assert_eq!(blocks.score, 100 * data::MAX_SPAWN_ATTEMPTS as u32);
        assert_eq!(blocks.actors.len(), 3 * data::MAX_SPAWN_ATTEMPTS);
        assert_eq!(blocks.sounds.len(), 2 * data::MAX_SPAWN_ATTEMPTS);
        assert!(
            blocks
                .actors
                .iter()
                .filter(|actor| actor.id == 2)
                .all(|actor| actor.flags() == 0 && actor.flip_y())
        );
    }

    #[test]
    fn overlapping_enemy_deaths_keep_source_order_and_fit_track_queue() {
        let mut level = Level::new();
        level.kind = 1;
        let mut blocks = Blocks::new();
        let mut player = Player::new(72, 92);
        player.y = 185 * ONE / 2;
        for _ in 0..data::MAX_SPAWN_ATTEMPTS {
            blocks.spawn(2, player.x, player.y).unwrap();
            blocks.actors.newest_mut().unwrap().age = 3;
        }
        let count = blocks.begin_frame();
        player
            .step(&mut level, &mut blocks, 0, 0, 400 * 256, 0)
            .unwrap();
        // Source does not stop its collision loop after first death. Each
        // overlap repeats kill/track command; preserve behavior, even below 0.
        assert_eq!(blocks.lives, 3 - data::MAX_SPAWN_ATTEMPTS as i16);
        assert_eq!(blocks.tracks.len(), data::MAX_SPAWN_ATTEMPTS);
        assert!(blocks.tracks.iter().all(|track| *track == 6));
        assert_eq!(blocks.transition_timer, 600);
        assert_eq!(blocks.info_timer, 350);
        assert!(!blocks.pit);
        blocks
            .update(&mut level, count, 0, 0, &mut player, 1)
            .unwrap();
        assert!(blocks.actors.iter().all(|actor| actor.age == 3));
    }

    #[test]
    fn debris_pool_covers_one_break_per_active_frame_including_growth_pause() {
        let mut player = Player::new(24, 92);
        player.hp = 2;
        let mut level = Level::new();
        let mut blocks = Blocks::new();
        let mut peak = 0;
        for frame in 0..500 {
            let count = blocks.begin_frame();
            if frame == 70 {
                blocks.powerup_timer = 60;
            }
            if blocks.powerup_timer == 0 {
                // Lowest legal source Y gives longest fall lifetime. Reset
                // brick to stress maximum creation rate, above player cadence.
                level.set_tile(16, 0, Tile::new(6, 0));
                blocks.hit(&mut level, 132 * ONE, 2 * ONE, 2).unwrap();
            }
            blocks
                .update(&mut level, count, frame, 0, &mut player, 1)
                .unwrap();
            let shards = blocks.actors.iter().filter(|actor| actor.id == 45).count();
            peak = peak.max(shards);
            assert!(shards <= 4 * 138);
            assert!(
                blocks
                    .actors
                    .iter()
                    .filter(|actor| actor.id == 45)
                    .all(|actor| actor.age <= 138)
            );
            blocks.powerup_timer = blocks.powerup_timer.saturating_sub(1);
        }
        assert!(peak > 4 * 100);
        for frame in 500..640 {
            tick(&mut blocks, &mut level, frame);
        }
        assert!(blocks.actors.is_empty());
    }

    #[test]
    fn block_lifecycles_match_original_lua_update_loop() {
        let mut reference = include_str!("data/block_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for (case, kind) in [0, 1, 3, 4, 6, 7, 8, 0, 3, 5, 3, 0, 0, 0]
            .into_iter()
            .enumerate()
        {
            let mut level = Level::new();
            level.load(1).unwrap();
            level.set_tile(
                16,
                7,
                Tile::new(if case == 7 || case == 13 { 142 } else { 0 }, 0),
            );
            level.set_tile(16, 8, Tile::new(6, kind));
            let mut blocks = Blocks::new();
            for frame in 0..=258 {
                let hp = match case {
                    8 | 11 | 13 => 2,
                    9 | 12 => 3,
                    10 if frame >= 9 => 2,
                    _ => 1,
                };
                let mut player = Player::new(24, 92);
                player.hp = hp;
                let count = blocks.begin_frame();
                if frame == 0 || (case == 3 && frame == 20) {
                    blocks.hit(&mut level, 132 * ONE, 68 * ONE, hp).unwrap();
                }
                blocks
                    .update(&mut level, count, frame, 0, &mut player, 1)
                    .unwrap();
                let Some(line) = reference.peek() else {
                    continue;
                };
                let mut fields = line.split(',');
                assert_eq!(fields.next(), Some("F"));
                let expected_case = fields.next().unwrap().parse::<usize>().unwrap();
                let expected_frame = fields.next().unwrap().parse::<u32>().unwrap();
                if (case, frame) != (expected_case, expected_frame) {
                    continue;
                }
                let tile = level.tile(16, 8);
                assert_eq!(
                    u16::from(tile.sprite()) * 16 + u16::from(tile.block_kind()),
                    fields.next().unwrap().parse::<u16>().unwrap(),
                    "case {case}, frame {frame}"
                );
                assert_eq!(blocks.coins, fields.next().unwrap().parse::<u8>().unwrap());
                assert_eq!(blocks.lives, fields.next().unwrap().parse::<i16>().unwrap());
                assert_eq!(blocks.score, fields.next().unwrap().parse::<u32>().unwrap());
                assert_eq!(
                    blocks.actors.len(),
                    fields.next().unwrap().parse::<usize>().unwrap(),
                    "case {case}, frame {frame}"
                );
                reference.next();
                for actor in blocks.actors.iter() {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("A"));
                    assert_eq!(actor.id, fields.next().unwrap().parse::<u8>().unwrap());
                    for actual in [actor.x, actor.y, actor.dx, actor.dy] {
                        let expected = (fields.next().unwrap().parse::<f64>().unwrap()
                            * f64::from(ONE)) as i32;
                        assert!(
                            (actual - expected).abs() <= ONE / 16,
                            "case {case}, frame {frame}, actor {}: {actual} vs {expected}",
                            actor.id
                        );
                    }
                    let mut sprite = heapless::String::<64>::new();
                    for _ in 0..actor.segments() {
                        sprite.push_str("159:").unwrap();
                    }
                    write!(sprite, "{}", actor.sprite).unwrap();
                    assert_eq!(sprite.as_str(), fields.next().unwrap());
                    assert_eq!(
                        actor.countdown(),
                        fields.next().unwrap().parse::<i16>().unwrap()
                    );
                    assert_eq!(actor.layer(), fields.next().unwrap().parse::<i8>().unwrap());
                    assert_eq!(actor.age, fields.next().unwrap().parse::<u16>().unwrap());
                }
                for sound in &blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    assert_eq!(sound.id, fields.next().unwrap().parse::<u8>().unwrap());
                    assert_eq!(sound.channel, fields.next().unwrap().parse::<u8>().unwrap());
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                checkpoints += 1;
            }
        }
        assert_eq!(checkpoints, 224);
        assert!(reference.next().is_none());
    }

    #[test]
    fn goomba_motion_avoidance_and_defeat_match_original_lua() {
        let mut reference = include_str!("data/goomba_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..26 {
            let mut level = Level::new();
            level.kind = if case < 12 {
                case + 1
            } else if case == 22 {
                10
            } else {
                1
            };
            if case != 14 {
                for column in 0..480 {
                    level.set_tile(column, 12, Tile::new(2, 0));
                }
            }
            let mut blocks = Blocks::new();
            if case == 20 {
                blocks.spawn(33, 72 * ONE, 88 * ONE).unwrap();
                let actor = blocks.actors.newest_mut().unwrap();
                actor.dx = 0;
                actor.dy = 0;
            }
            if case == 21 || case == 22 {
                blocks.spawn(16, 72 * ONE, 100 * ONE).unwrap();
                let actor = blocks.actors.newest_mut().unwrap();
                actor.set_bump_sprite(6);
                actor.set_restore(6);
            }
            blocks
                .spawn(
                    2,
                    72 * ONE,
                    if case < 12 { 60 * ONE } else { 185 * ONE / 2 },
                )
                .unwrap();
            if case == 12 || case == 13 {
                for row in 0..12 {
                    level.set_tile(if case == 12 { 10 } else { 8 }, row, Tile::new(2, 0));
                }
                let actor = blocks.actors.newest_mut().unwrap();
                actor.x = 76 * ONE;
                actor.y = 80 * ONE;
                actor.dx = if case == 12 { ONE / 4 } else { -ONE / 4 };
            } else if (15..=18).contains(&case) {
                blocks.actors.newest_mut().unwrap().dx =
                    if case == 16 { -ONE / 4 } else { ONE / 4 };
                blocks
                    .spawn(
                        2,
                        if case >= 17 {
                            79 * ONE - i32::from(case == 18)
                        } else {
                            78 * ONE
                        },
                        185 * ONE / 2,
                    )
                    .unwrap();
                blocks.actors.newest_mut().unwrap().dx =
                    if case == 16 { ONE / 4 } else { -ONE / 4 };
            } else if case == 23 {
                blocks.actors.newest_mut().unwrap().dx = -decimal(4, 10);
            } else if case == 24 {
                let actor = blocks.actors.newest_mut().unwrap();
                actor.x = 224 * ONE;
                actor.y = 40 * ONE;
            } else if case == 25 {
                blocks.spawn(33, 72 * ONE, 88 * ONE).unwrap();
                let actor = blocks.actors.newest_mut().unwrap();
                actor.dx = 0;
                actor.dy = 0;
            }
            for frame in 0..160 {
                let count = blocks.begin_frame();
                if case == 19 && frame == 4 {
                    blocks.powerup_timer = 60;
                }
                if case == 21 || case == 22 {
                    level.set_tile(9, 12, Tile::default());
                }
                blocks
                    .update(&mut level, count, frame, 0, &mut Player::new(24, 92), 1)
                    .unwrap();
                if frame < 12 || [15, 24, 47, 48, 63, 64, 98, 99, 119, 159].contains(&frame) {
                    let line = reference.next().unwrap();
                    let mut fields = line.split(',');
                    assert_eq!(fields.next(), Some("F"));
                    assert_eq!(case, fields.next().unwrap().parse::<u8>().unwrap());
                    assert_eq!(frame, fields.next().unwrap().parse::<u32>().unwrap());
                    assert_eq!(blocks.score, fields.next().unwrap().parse::<u32>().unwrap());
                    assert_eq!(
                        blocks.actors.len(),
                        fields.next().unwrap().parse::<usize>().unwrap(),
                        "case {case}, frame {frame}"
                    );
                    for actor in blocks.actors.iter() {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("A"));
                        assert_eq!(actor.id, fields.next().unwrap().parse::<u8>().unwrap());
                        for actual in [actor.x, actor.y, actor.dx, actor.dy] {
                            let expected = (fields.next().unwrap().parse::<f64>().unwrap()
                                * f64::from(ONE)) as i32;
                            assert!(
                                (actual - expected).abs() <= ONE / 16,
                                "case {case}, frame {frame}, actor {}: {actual} vs {expected}",
                                actor.id
                            );
                        }
                        let mut sprite = heapless::String::<16>::new();
                        write!(sprite, "{}", actor.sprite).unwrap();
                        if let Some(second) = actor.second_sprite() {
                            write!(sprite, ":{second}").unwrap();
                        }
                        assert_eq!(sprite.as_str(), fields.next().unwrap());
                        assert_eq!(
                            actor.countdown(),
                            fields.next().unwrap().parse::<i16>().unwrap()
                        );
                        assert_eq!(actor.age, fields.next().unwrap().parse::<u16>().unwrap());
                        assert_eq!(
                            f64::from(actor.flags()) / 8.0,
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                        assert_eq!(
                            u8::from(actor.flip_x()),
                            fields.next().unwrap().parse::<u8>().unwrap()
                        );
                        assert_eq!(
                            u8::from(actor.flip_y()),
                            fields.next().unwrap().parse::<u8>().unwrap()
                        );
                        assert_eq!(actor.colors(level.kind), fields.next().unwrap());
                        assert!(fields.next().is_none());
                    }
                    for sound in &blocks.sounds {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("S"));
                        assert_eq!(sound.id, fields.next().unwrap().parse::<u8>().unwrap());
                        assert_eq!(sound.channel, fields.next().unwrap().parse::<u8>().unwrap());
                    }
                    assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                    checkpoints += 1;
                }
                blocks.powerup_timer = blocks.powerup_timer.saturating_sub(1);
            }
        }
        assert_eq!(checkpoints, 572);
        assert!(reference.next().is_none());
    }
    #[test]
    fn piranha_cycles_proximity_pause_and_defeat_match_original_lua() {
        let mut reference = include_str!("data/piranha_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..=20 {
            let mut level = Level::new();
            level.kind = if (1..=12).contains(&case) {
                case
            } else if case == 19 {
                10
            } else {
                1
            };
            let mut player = Player::new(24, 92);
            if case == 13 {
                player.x = 59 * ONE;
            }
            if case == 14 {
                player.x = 59 * ONE - 1;
            }
            let mut blocks = Blocks::new();
            if case == 18 || case == 19 {
                blocks.spawn(33, 72 * ONE, 80 * ONE).unwrap();
                let actor = blocks.actors.newest_mut().unwrap();
                actor.dx = 0;
                actor.dy = 0;
            }
            if case == 20 {
                blocks.spawn(16, 72 * ONE, 84 * ONE).unwrap();
            }
            blocks.spawn(12, 72 * ONE, 80 * ONE).unwrap();
            if case == 15 {
                blocks.actors.newest_mut().unwrap().y = 110 * ONE;
            }
            if case == 16 {
                blocks.actors.newest_mut().unwrap().y = 70 * ONE;
            }
            for frame in 0..500 {
                let count = blocks.begin_frame();
                if case == 17 && frame == 4 {
                    blocks.powerup_timer = 60;
                }
                blocks
                    .update(
                        &mut level,
                        count,
                        frame,
                        0,
                        &mut player,
                        if case == 0 { 1 } else { 2 },
                    )
                    .unwrap();
                if frame < 12
                    || [
                        15, 24, 31, 32, 47, 63, 64, 119, 120, 121, 151, 152, 153, 248, 249, 250,
                        350, 498, 499,
                    ]
                    .contains(&frame)
                {
                    let line = reference.next().unwrap();
                    let mut fields = line.split(',');
                    assert_eq!(fields.next(), Some("F"));
                    assert_eq!(case, fields.next().unwrap().parse::<u8>().unwrap());
                    assert_eq!(frame, fields.next().unwrap().parse::<u32>().unwrap());
                    assert_eq!(blocks.score, fields.next().unwrap().parse::<u32>().unwrap());
                    assert_eq!(
                        blocks.actors.len(),
                        fields.next().unwrap().parse::<usize>().unwrap(),
                        "case {case}, frame {frame}"
                    );
                    for actor in blocks.actors.iter() {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("A"));
                        assert_eq!(actor.id, fields.next().unwrap().parse::<u8>().unwrap());
                        for actual in [actor.x, actor.y, actor.dx, actor.dy] {
                            let expected = (fields.next().unwrap().parse::<f64>().unwrap()
                                * f64::from(ONE)) as i32;
                            assert!(
                                (actual - expected).abs() <= ONE / 16,
                                "case {case}, frame {frame}, actor {}: {actual} vs {expected}",
                                actor.id
                            );
                        }
                        let mut sprite = heapless::String::<16>::new();
                        write!(sprite, "{}", actor.sprite).unwrap();
                        if let Some(second) = actor.second_sprite() {
                            write!(sprite, ":{second}").unwrap();
                        }
                        assert_eq!(sprite.as_str(), fields.next().unwrap());
                        assert_eq!(
                            actor.countdown(),
                            fields.next().unwrap().parse::<i16>().unwrap()
                        );
                        assert_eq!(
                            f64::from(actor.age),
                            fields.next().unwrap().parse::<f64>().unwrap(),
                            "case {case}, frame {frame}, actor {} y {}",
                            actor.id,
                            actor.y
                        );
                        assert_eq!(
                            f64::from(actor.flags()) / 8.0,
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                        assert_eq!(
                            u8::from(actor.flip_x()),
                            fields.next().unwrap().parse::<u8>().unwrap()
                        );
                        assert_eq!(
                            u8::from(actor.flip_y()),
                            fields.next().unwrap().parse::<u8>().unwrap()
                        );
                        assert_eq!(actor.colors(level.kind), fields.next().unwrap());
                        assert!(fields.next().is_none());
                    }
                    for sound in &blocks.sounds {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("S"));
                        assert_eq!(sound.id, fields.next().unwrap().parse::<u8>().unwrap());
                        assert_eq!(sound.channel, fields.next().unwrap().parse::<u8>().unwrap());
                    }
                    assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                    checkpoints += 1;
                }
                blocks.powerup_timer = blocks.powerup_timer.saturating_sub(1);
            }
        }
        assert_eq!(checkpoints, 651);
        assert!(reference.next().is_none());
    }
    #[test]
    fn koopa_motion_shells_defeat_and_revival_match_original_lua() {
        let mut reference = include_str!("data/koopa_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..28 {
            let mut level = Level::new();
            level.kind = if case < 12 {
                case + 1
            } else if case == 24 {
                10
            } else {
                1
            };
            if case != 14 {
                for column in 0..480 {
                    level.set_tile(column, 12, Tile::new(2, 0));
                }
            }
            let mut player = Player::new(if case == 16 { 120 } else { 24 }, 92);
            let mut blocks = Blocks::new();
            blocks.quest = case == 17;
            if case == 22 {
                blocks.spawn(33, 72 * ONE, 88 * ONE).unwrap();
                let actor = blocks.actors.newest_mut().unwrap();
                actor.dx = 0;
                actor.dy = 0;
            }
            if case == 23 || case == 24 {
                blocks.spawn(16, 72 * ONE, 100 * ONE).unwrap();
                let actor = blocks.actors.newest_mut().unwrap();
                actor.set_bump_sprite(6);
                actor.set_restore(6);
            }
            blocks
                .spawn(
                    3,
                    72 * ONE,
                    if case < 12 { 60 * ONE } else { 185 * ONE / 2 },
                )
                .unwrap();
            if [12, 13, 26, 27].contains(&case) {
                for row in 0..12 {
                    level.set_tile(
                        if case == 12 || case == 26 { 10 } else { 8 },
                        row,
                        Tile::new(2, 0),
                    );
                }
                let actor = blocks.actors.newest_mut().unwrap();
                actor.x = 76 * ONE;
                actor.y = 80 * ONE;
                actor.dx = match case {
                    12 => ONE / 4,
                    13 => -ONE / 4,
                    26 => 2 * ONE,
                    _ => -2 * ONE,
                };
            } else if (15..=17).contains(&case) {
                blocks.actors.newest_mut().unwrap().dx = 0;
            } else if case == 18 || case == 19 {
                blocks.actors.newest_mut().unwrap().dx = 2 * ONE;
                blocks
                    .spawn(if case == 18 { 2 } else { 3 }, 80 * ONE, 185 * ONE / 2)
                    .unwrap();
            } else if case == 20 {
                blocks.actors.newest_mut().unwrap().dx = ONE / 4;
                blocks.spawn(2, 78 * ONE, 185 * ONE / 2).unwrap();
            } else if case == 21 {
                let actor = blocks.actors.newest_mut().unwrap();
                actor.x = 224 * ONE;
                actor.y = 40 * ONE;
            } else if case == 25 {
                blocks.spawn(33, 72 * ONE, 88 * ONE).unwrap();
                let actor = blocks.actors.newest_mut().unwrap();
                actor.dx = 0;
                actor.dy = 0;
            }
            for frame in 0..450 {
                let count = blocks.begin_frame();
                if case == 23 || case == 24 {
                    level.set_tile(9, 12, Tile::default());
                }
                blocks
                    .update(&mut level, count, frame, 0, &mut player, 1)
                    .unwrap();
                if frame < 12
                    || [
                        15, 24, 47, 48, 63, 64, 98, 99, 119, 159, 359, 360, 419, 420, 421, 449,
                    ]
                    .contains(&frame)
                {
                    let line = reference.next().unwrap();
                    let mut fields = line.split(',');
                    assert_eq!(fields.next(), Some("F"));
                    assert_eq!(case, fields.next().unwrap().parse::<u8>().unwrap());
                    assert_eq!(frame, fields.next().unwrap().parse::<u32>().unwrap());
                    assert_eq!(blocks.score, fields.next().unwrap().parse::<u32>().unwrap());
                    assert_eq!(blocks.lives, fields.next().unwrap().parse::<i16>().unwrap());
                    assert_eq!(
                        blocks.actors.len(),
                        fields.next().unwrap().parse::<usize>().unwrap(),
                        "case {case}, frame {frame}"
                    );
                    for actor in blocks.actors.iter() {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("A"));
                        assert_eq!(actor.id, fields.next().unwrap().parse::<u8>().unwrap());
                        for actual in [actor.x, actor.y, actor.dx, actor.dy] {
                            let expected = (fields.next().unwrap().parse::<f64>().unwrap()
                                * f64::from(ONE)) as i32;
                            assert!(
                                (actual - expected).abs() <= ONE / 16,
                                "case {case}, frame {frame}, actor {}: {actual} vs {expected}",
                                actor.id
                            );
                        }
                        let mut sprite = heapless::String::<16>::new();
                        write!(sprite, "{}", actor.sprite).unwrap();
                        if let Some(second) = actor.second_sprite() {
                            write!(sprite, ":{second}").unwrap();
                        }
                        assert_eq!(sprite.as_str(), fields.next().unwrap());
                        assert_eq!(
                            actor.countdown(),
                            fields.next().unwrap().parse::<i16>().unwrap()
                        );
                        assert_eq!(
                            f64::from(actor.age),
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                        assert_eq!(
                            f64::from(actor.flags()) / 8.0,
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                        assert_eq!(
                            u8::from(actor.flip_x()),
                            fields.next().unwrap().parse::<u8>().unwrap()
                        );
                        assert_eq!(
                            u8::from(actor.flip_y()),
                            fields.next().unwrap().parse::<u8>().unwrap()
                        );
                        assert_eq!(actor.colors(level.kind), fields.next().unwrap());
                        assert_eq!(
                            actor.chain(),
                            fields.next().unwrap().parse::<u16>().unwrap()
                        );
                        assert!(fields.next().is_none());
                    }
                    for sound in &blocks.sounds {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("S"));
                        assert_eq!(sound.id, fields.next().unwrap().parse::<u8>().unwrap());
                        assert_eq!(sound.channel, fields.next().unwrap().parse::<u8>().unwrap());
                    }
                    assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                    checkpoints += 1;
                }
            }
        }
        assert_eq!(checkpoints, 784);
        assert!(reference.next().is_none());
    }
}
