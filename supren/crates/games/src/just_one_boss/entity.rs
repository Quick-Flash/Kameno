/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Entity system — the backbone of Just One Boss.
//!
//! Each entity has a fixed set of base fields (position, velocity, lifecycle
//! counters, hit channels) plus a discriminated [`EntityKind`] that carries
//! per-type data. Entities live in a flat [`EntityPool`] and are referenced
//! by [`EntityIdx`].

use crate::just_one_boss::data;
use supren_no_panic::no_panic;

// ── Index type ──────────────────────────────────────────────────────────

/// Opaque index into the entity pool. `None` means "no entity".
pub type EntityIdx = Option<u8>;

// ── Easing ──────────────────────────────────────────────────────────────

/// Easing function selector for bezier movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseOutIn,
}

impl Easing {
    #[inline]
    #[no_panic]
    pub fn apply(self, t: f32) -> f32 {
        match self {
            Self::Linear => t,
            Self::EaseIn => super::ease_in(t),
            Self::EaseOut => super::ease_out(t),
            Self::EaseOutIn => super::ease_out_in(t),
        }
    }
}

// ── Movement ────────────────────────────────────────────────────────────

/// Active bezier-curve movement. Created by [`Entity::start_move`], consumed
/// each frame by [`Entity::apply_velocity`].
#[derive(Clone, Copy, Debug)]
pub struct Movement {
    pub frames: i32,
    pub duration: i32,
    pub final_x: f32,
    pub final_y: f32,
    pub easing: Easing,
    /// Cubic bezier control points: [p0x, p0y, p1x, p1y, p2x, p2y, p3x, p3y]
    pub bezier: [f32; 8],
}

// ── Entity kind ─────────────────────────────────────────────────────────

/// Class ID (1-indexed, matches PICO-8 `entity_classes` table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ClassId {
    TopHat = 1,
    SpinningTopHat = 2,
    Bunny = 3,
    Curtains = 4,
    Screen = 5,
    TitleScreen = 6,
    CreditScreen = 7,
    VictoryScreen = 8,
    GameOverScreen = 9,
    PlayerFigment = 10,
    Player = 11,
    PlayerHealth = 12,
    BossHealth = 13,
    MagicTileSpawn = 14,
    MagicTile = 15,
    PlayerReflection = 16,
    PlayingCard = 17,
    FlowerPatch = 18,
    Coin = 19,
    CoinSlam = 20,
    Particle = 21,
    MagicMirror = 22,
    MagicMirrorReflection = 23,
    MagicMirrorHand = 24,
    MirrorLaser = 25,
    Heart = 26,
    Poof = 27,
    Pain = 28,
    Points = 29,
}

/// Common screen data shared by Screen and its subclasses.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenData {
    pub is_active: bool,
    pub frames_until_active: i32,
}

/// Per-entity-type payload.
#[derive(Clone, Copy, Debug)]
pub enum EntityKind {
    TopHat {
        parent: EntityIdx,
    },
    SpinningTopHat {
        parent: EntityIdx,
    },
    Bunny,
    Curtains {
        amount_closed: f32,
        anim: CurtainAnim,
    },
    Screen(ScreenData),
    TitleScreen(ScreenData),
    CreditScreen(ScreenData),
    VictoryScreen(ScreenData),
    GameOverScreen(ScreenData),
    PlayerFigment {
        dir: i32,
        color: u8,
    },
    Player(PlayerData),
    PlayerHealth {
        hearts: i32,
        visible: bool,
        anim: PlayerHealthAnim,
    },
    BossHealth {
        health: i32,
        visible: bool,
        rainbow_frames: i32,
    },
    MagicTileSpawn,
    MagicTile {
        occupies_tile: bool,
    },
    PlayerReflection(PlayerData),
    PlayingCard {
        sprite: i32,
    },
    FlowerPatch {
        parent: EntityIdx,
    },
    Coin {
        health: i32,
        occupies_tile: bool,
        target_x: f32,
        target_y: f32,
    },
    CoinSlam {
        dir: i32,
    },
    Particle {
        color: u8,
        gravity: f32,
        friction: f32,
        prev_x: f32,
        prev_y: f32,
    },
    MagicMirror(BossData),
    MagicMirrorReflection(BossData),
    MagicMirrorHand {
        mirror: EntityIdx,
        is_right_hand: bool,
        dir: i32,
        pose: i32,
        visible: bool,
        is_holding_wand: bool,
        is_holding_bouquet: bool,
        is_reflection: bool,
        dark_color: u8,
        light_color: u8,
    },
    MirrorLaser {
        parent: EntityIdx,
        dir: i32,
    },
    Heart {
        occupies_tile: bool,
    },
    Poof,
    Pain {
        dir: i32,
    },
    Points {
        value: i32,
    },
}

impl EntityKind {
    /// Get the class id for this entity kind.
    #[no_panic]
    pub fn class_id(&self) -> ClassId {
        match self {
            Self::TopHat { .. } => ClassId::TopHat,
            Self::SpinningTopHat { .. } => ClassId::SpinningTopHat,
            Self::Bunny => ClassId::Bunny,
            Self::Curtains { .. } => ClassId::Curtains,
            Self::Screen(_) => ClassId::Screen,
            Self::TitleScreen(_) => ClassId::TitleScreen,
            Self::CreditScreen(_) => ClassId::CreditScreen,
            Self::VictoryScreen(_) => ClassId::VictoryScreen,
            Self::GameOverScreen(_) => ClassId::GameOverScreen,
            Self::PlayerFigment { .. } => ClassId::PlayerFigment,
            Self::Player(_) => ClassId::Player,
            Self::PlayerHealth { .. } => ClassId::PlayerHealth,
            Self::BossHealth { .. } => ClassId::BossHealth,
            Self::MagicTileSpawn => ClassId::MagicTileSpawn,
            Self::MagicTile { .. } => ClassId::MagicTile,
            Self::PlayerReflection(_) => ClassId::PlayerReflection,
            Self::PlayingCard { .. } => ClassId::PlayingCard,
            Self::FlowerPatch { .. } => ClassId::FlowerPatch,
            Self::Coin { .. } => ClassId::Coin,
            Self::CoinSlam { .. } => ClassId::CoinSlam,
            Self::Particle { .. } => ClassId::Particle,
            Self::MagicMirror(_) => ClassId::MagicMirror,
            Self::MagicMirrorReflection(_) => ClassId::MagicMirrorReflection,
            Self::MagicMirrorHand { .. } => ClassId::MagicMirrorHand,
            Self::MirrorLaser { .. } => ClassId::MirrorLaser,
            Self::Heart { .. } => ClassId::Heart,
            Self::Poof => ClassId::Poof,
            Self::Pain { .. } => ClassId::Pain,
            Self::Points { .. } => ClassId::Points,
        }
    }
}

/// Player health bar animation state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerHealthAnim {
    None,
    Gain,
    Lose,
}

/// Curtain animation state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurtainAnim {
    None,
    Open,
    Close,
}

/// Player-specific data (shared between Player and PlayerReflection).
#[derive(Clone, Copy, Debug)]
pub struct PlayerData {
    pub facing: u8,
    pub step_dir: Option<u8>,
    pub next_step_dir: Option<u8>,
    pub step_frames: i32,
    pub teeter_frames: i32,
    pub stun_frames: i32,
    pub invincibility_frames_visual: i32,
    pub primary_color: u8,
    pub secondary_color: u8,
    pub tertiary_color: u8,
    pub prev_col: i32,
    pub prev_row: i32,
}

impl Default for PlayerData {
    #[no_panic]
    fn default() -> Self {
        Self {
            facing: 0,
            step_dir: None,
            next_step_dir: None,
            step_frames: 0,
            teeter_frames: 0,
            stun_frames: 0,
            invincibility_frames_visual: 0,
            primary_color: 12,
            secondary_color: 13,
            tertiary_color: 1,
            prev_col: 0,
            prev_row: 0,
        }
    }
}

/// Boss-specific data (shared between MagicMirror and MagicMirrorReflection).
#[derive(Clone, Copy, Debug)]
pub struct BossData {
    pub expression: i32,
    pub left_hand: EntityIdx,
    pub right_hand: EntityIdx,
    pub top_hat: EntityIdx,
    pub is_wearing_top_hat: bool,
    pub is_idle: bool,
    pub visible: bool,
    pub really_visible: bool,
    pub is_reflection: bool,
    pub is_cracked: bool,
    pub dark_color: u8,
    pub light_color: u8,
    pub home_x: f32,
    pub home_y: f32,
    /// Mutable local captured by source `shoot_lasers` promise callbacks.
    pub laser_column: i32,
    /// Fixed-capacity buffer of spawned coin entity indices.
    pub coins: [EntityIdx; 8],
    pub coin_count: u8,
}

impl Default for BossData {
    #[no_panic]
    fn default() -> Self {
        Self {
            expression: 4,
            left_hand: None,
            right_hand: None,
            top_hat: None,
            is_wearing_top_hat: false,
            is_idle: false,
            visible: false,
            really_visible: true,
            is_reflection: false,
            is_cracked: false,
            dark_color: 14,
            light_color: 15,
            home_x: 40.0,
            home_y: -28.0,
            laser_column: 0,
            coins: [None; 8],
            coin_count: 0,
        }
    }
}

// ── Entity ──────────────────────────────────────────────────────────────

/// A single game entity.
#[derive(Clone, Copy, Debug)]
pub struct Entity {
    // ── Position / velocity ─────────────────────────────────────────
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub draw_offset_x: f32,
    pub draw_offset_y: f32,

    // ── Lifecycle counters ──────────────────────────────────────────
    pub default_counter: i32,
    pub frames_alive: i32,
    pub frames_to_death: i32,
    pub invincibility_frames: i32,

    // ── Hit channels (bitfields) ────────────────────────────────────
    pub hitbox_channel: u8,
    pub hurtbox_channel: u8,

    // ── Rendering ───────────────────────────────────────────────────
    pub render_layer: u8,

    // ── Flags ───────────────────────────────────────────────────────
    pub is_boss_generated: bool,
    pub is_pause_immune: bool,
    pub finished: bool,
    pub death_handled: bool,
    pub occupies_tile: bool,

    // ── Idle bobbing ─────────────────────────────────────────────────
    pub is_idle: bool,
    pub idle_mult: f32,

    // ── Movement ────────────────────────────────────────────────────
    pub movement: Option<Movement>,

    // ── Kind-specific data ──────────────────────────────────────────
    pub kind: EntityKind,
}

impl Entity {
    /// Create a new entity with properties loaded from sprite flag data.
    /// `class_id` is 1-indexed. `kind` is the pre-built EntityKind variant.
    #[no_panic]
    pub fn new(class_id: u8, x: f32, y: f32, kind: EntityKind) -> Self {
        let props = data::entity_class_props(class_id);
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            draw_offset_x: 0.0,
            draw_offset_y: 0.0,
            default_counter: 0,
            frames_alive: 0,
            frames_to_death: props.frames_to_death as i32,
            invincibility_frames: 0,
            hitbox_channel: props.hitbox_channel,
            hurtbox_channel: 0,
            render_layer: props.render_layer,
            is_boss_generated: props.is_boss_generated,
            is_pause_immune: props.is_pause_immune,
            finished: false,
            death_handled: false,
            occupies_tile: false,
            is_idle: false,
            idle_mult: 0.0,
            movement: None,
            kind,
        }
    }

    // ── Grid position ───────────────────────────────────────────────

    /// Column on the play grid (1-indexed, matching PICO-8's `self:col()`).
    #[inline]
    #[no_panic]
    pub fn col(&self) -> i32 {
        1 + supren_math::floor(self.x / 10.0) as i32
    }

    /// Row on the play grid (1-indexed, matching PICO-8's `self:row()`).
    #[inline]
    #[no_panic]
    pub fn row(&self) -> i32 {
        1 + supren_math::floor(self.y / 8.0) as i32
    }

    // ── Hit detection ───────────────────────────────────────────────

    /// Whether this entity is "hitting" another.
    /// Most entities check same grid cell (col + row).
    /// MirrorLaser is column-only (vertical beam spans all rows).
    #[inline]
    #[no_panic]
    pub fn is_hitting(&self, other: &Entity) -> bool {
        if matches!(self.kind, EntityKind::MirrorLaser { .. }) {
            self.col() == other.col()
        } else {
            self.col() == other.col() && self.row() == other.row()
        }
    }

    // ── Movement ────────────────────────────────────────────────────

    /// Start a bezier movement towards `(end_x, end_y)` over `dur` frames.
    /// Returns `dur - 1` (the number of frames until arrival), matching PICO-8.
    #[no_panic]
    pub fn start_move(
        &mut self,
        end_x: f32,
        end_y: f32,
        dur: i32,
        easing: Easing,
        anchors: Option<[f32; 4]>,
    ) -> i32 {
        let dx = end_x - self.x;
        let dy = end_y - self.y;
        let a = anchors.unwrap_or([dx / 4.0, dy / 4.0, -dx / 4.0, -dy / 4.0]);
        self.movement = Some(Movement {
            frames: 0,
            duration: dur,
            final_x: end_x,
            final_y: end_y,
            easing,
            bezier: [
                self.x,
                self.y,
                self.x + a[0],
                self.y + a[1],
                end_x + a[2],
                end_y + a[3],
                end_x,
                end_y,
            ],
        });
        dur - 1
    }

    /// Start a relative bezier movement. Destination = current pos + (dx, dy).
    #[no_panic]
    pub fn start_move_relative(
        &mut self,
        dx: f32,
        dy: f32,
        dur: i32,
        easing: Easing,
        anchors: Option<[f32; 4]>,
    ) -> i32 {
        self.start_move(self.x + dx, self.y + dy, dur, easing, anchors)
    }

    /// Apply velocity (with optional bezier interpolation) for one frame.
    /// This is the core of PICO-8's `apply_velocity`.
    #[no_panic]
    pub fn apply_velocity(&mut self) {
        if let Some(ref mut mv) = self.movement {
            mv.frames += 1;
            let t = mv.easing.apply(mv.frames as f32 / mv.duration as f32);

            // Cubic bezier: B(t) = Σ_{i=0}^{3} C(3,i) * t^i * (1-t)^(3-i) * P_i
            // PICO-8 inlines the binomial coefficients as: 1, 3, 3, 1
            // via `ternary(i%3>0, 3, 1) * t^i * (1-t)^(3-i)`
            let mut new_x = 0.0f32;
            let mut new_y = 0.0f32;
            let t1 = 1.0 - t;
            let coeffs = [t1 * t1 * t1, 3.0 * t * t1 * t1, 3.0 * t * t * t1, t * t * t];
            for (i, coeff) in coeffs.iter().enumerate() {
                new_x += coeff * mv.bezier[2 * i];
                new_y += coeff * mv.bezier[2 * i + 1];
            }

            self.vx = new_x - self.x;
            self.vy = new_y - self.y;

            if mv.frames >= mv.duration {
                self.x = mv.final_x;
                self.y = mv.final_y;
                self.vx = 0.0;
                self.vy = 0.0;
                self.movement = None;
                return; // position already set to final
            }
        }
        self.x += self.vx;
        self.y += self.vy;
    }

    /// Cancel any in-progress bezier movement.
    #[no_panic]
    pub fn cancel_move(&mut self) {
        self.vx = 0.0;
        self.vy = 0.0;
        self.movement = None;
    }

    // ── Lifecycle ───────────────────────────────────────────────────

    /// Mark this entity as finished (triggers `on_death` in the game loop).
    #[no_panic]
    pub fn die(&mut self) {
        if !self.finished {
            self.finished = true;
        }
    }
}

// ── Entity pool ─────────────────────────────────────────────────────────

/// Fixed-capacity pool of entities.
pub struct EntityPool {
    slots: [Option<Entity>; super::MAX_ENTITIES],
    /// Render-order indices (sorted each frame by render_layer then y).
    order: [u8; super::MAX_ENTITIES],
    /// Number of live entities.
    count: usize,
}

impl Default for EntityPool {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl EntityPool {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init(destination: *mut Self) {
        unsafe {
            for i in 0..super::MAX_ENTITIES {
                core::ptr::addr_of_mut!((*destination).slots[i]).write(None);
                core::ptr::addr_of_mut!((*destination).order[i]).write(0);
            }
            core::ptr::addr_of_mut!((*destination).count).write(0);
        }
    }

    #[no_panic]
    pub const fn new() -> Self {
        Self {
            slots: [None; super::MAX_ENTITIES],
            order: [0; super::MAX_ENTITIES],
            count: 0,
        }
    }

    /// Number of live entities.
    #[inline]
    #[no_panic]
    pub fn count(&self) -> usize {
        self.count
    }

    /// Allocate a new entity, returning its pool index. Returns `None` if full.
    #[no_panic]
    pub fn spawn(&mut self, entity: Entity) -> EntityIdx {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(entity);
                self.count += 1;
                // Append to the render order
                if let Some(order) = self.order.get_mut(self.count - 1) {
                    *order = i as u8;
                }
                return Some(i as u8);
            }
        }
        None
    }

    /// Get an entity by index.
    #[inline]
    #[no_panic]
    pub fn get(&self, idx: u8) -> Option<&Entity> {
        self.slots.get(idx as usize).and_then(|s| s.as_ref())
    }

    /// Get a mutable entity by index.
    #[inline]
    #[no_panic]
    pub fn get_mut(&mut self, idx: u8) -> Option<&mut Entity> {
        self.slots.get_mut(idx as usize).and_then(|s| s.as_mut())
    }

    /// Remove finished entities from the pool.
    #[no_panic]
    pub fn filter_finished(&mut self) {
        for slot in self.slots.iter_mut() {
            if let Some(e) = slot
                && e.finished
            {
                *slot = None;
                self.count -= 1;
            }
        }
        self.rebuild_order();
    }

    /// Rebuild the render-order array from live slots.
    #[no_panic]
    fn rebuild_order(&mut self) {
        let mut n = 0;
        for (i, slot) in self.slots.iter().enumerate() {
            if slot.is_some()
                && let Some(order) = self.order.get_mut(n)
            {
                *order = i as u8;
                n += 1;
            }
        }
    }

    /// Sort entities by render_layer (ascending), breaking ties by y (ascending).
    /// Uses insertion sort matching the PICO-8 `is_rendered_on_top_of` ordering.
    #[no_panic]
    pub fn sort_for_render(&mut self) {
        let n = self.count.min(self.order.len());
        if n <= 1 {
            return;
        }
        // Insertion sort on order[0..n]
        for i in 1..n {
            let mut j = i;
            while j > 0 {
                // is_rendered_on_top_of(a, b): a goes after b if
                //   same layer → a.y > b.y, else a.layer > b.layer
                let (Some(ea), Some(eb)) = (self.get(self.order[j - 1]), self.get(self.order[j]))
                else {
                    break;
                };
                let swap = if ea.render_layer == eb.render_layer {
                    ea.y > eb.y
                } else {
                    ea.render_layer > eb.render_layer
                };
                if swap {
                    self.order.swap(j - 1, j);
                    j -= 1;
                } else {
                    break;
                }
            }
        }
    }

    /// Iterate over live entities in render order.
    #[no_panic]
    pub fn iter_render_order(&self) -> impl Iterator<Item = (u8, &Entity)> {
        self.order
            .iter()
            .take(self.count)
            .filter_map(move |&idx| self.get(idx).map(|e| (idx, e)))
    }

    /// Run hit detection: for every pair (i, j), if i's hitbox overlaps j's
    /// hurtbox (bitwise AND) and they occupy the same grid cell, return the
    /// pair. Caller handles `on_hurt`.
    ///
    /// Returns a fixed-size buffer of hit pairs (attacker_idx, victim_idx).
    #[no_panic]
    pub fn detect_hits(&self) -> HitBuffer {
        self.detect_hits_in(&[true; super::MAX_ENTITIES])
    }

    #[no_panic]
    pub fn detect_hits_in(&self, frame_entities: &[bool; super::MAX_ENTITIES]) -> HitBuffer {
        let mut buf = HitBuffer::new();
        let n = self.count.min(self.order.len());
        for ii in 0..n {
            for jj in 0..n {
                if ii == jj {
                    continue;
                }
                let ai = self.order[ii] as usize;
                let bi = self.order[jj] as usize;
                let in_frame = |i: usize| frame_entities.get(i).is_some_and(|&live| live);
                if !in_frame(ai) || !in_frame(bi) {
                    continue;
                }
                let (Some(a), Some(b)) = (self.get(ai as u8), self.get(bi as u8)) else {
                    continue;
                };
                if (a.hitbox_channel & b.hurtbox_channel) != 0
                    && a.is_hitting(b)
                    && b.invincibility_frames <= 0
                {
                    buf.push(ai as u8, bi as u8);
                }
            }
        }
        buf
    }

    /// Remove all entities, optionally only boss-generated ones.
    #[no_panic]
    pub fn clear(&mut self, boss_generated_only: bool) {
        for slot in self.slots.iter_mut() {
            if let Some(e) = slot
                && (!boss_generated_only || e.is_boss_generated)
            {
                *slot = None;
                self.count -= 1;
            }
        }
        self.rebuild_order();
    }

    /// Remove every entity except two persistent scene entities.
    #[no_panic]
    pub fn retain_two(&mut self, first: u8, second: u8) {
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if idx as u8 != first && idx as u8 != second && slot.take().is_some() {
                self.count -= 1;
            }
        }
        self.rebuild_order();
    }
}

// ── Hit buffer ──────────────────────────────────────────────────────────

/// Small fixed-capacity buffer of hit pairs from one frame's detection pass.
pub struct HitBuffer {
    pairs: [(u8, u8); 64],
    len: usize,
}

impl HitBuffer {
    #[no_panic]
    const fn new() -> Self {
        Self {
            pairs: [(0, 0); 64],
            len: 0,
        }
    }

    #[no_panic]
    fn push(&mut self, attacker: u8, victim: u8) {
        if self.len < self.pairs.len() {
            self.pairs[self.len] = (attacker, victim);
            self.len += 1;
        }
    }

    /// Iterate over (attacker_idx, victim_idx) pairs.
    #[no_panic]
    pub fn iter(&self) -> impl Iterator<Item = &(u8, u8)> {
        self.pairs.iter().take(self.len)
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_entity(kind: EntityKind) -> Entity {
        Entity::new(27, 0.0, 0.0, kind) // class 27 = poof
    }

    #[test]
    fn col_row_grid_position() {
        let mut e = dummy_entity(EntityKind::Poof);
        e.x = 15.0;
        e.y = 12.0;
        assert_eq!(e.col(), 2); // 1 + floor(15/10) = 2
        assert_eq!(e.row(), 2); // 1 + floor(12/8) = 2

        e.x = 5.0;
        e.y = 0.0;
        assert_eq!(e.col(), 1);
        assert_eq!(e.row(), 1);
    }

    #[test]
    fn is_hitting_same_cell() {
        let mut a = dummy_entity(EntityKind::Poof);
        let mut b = dummy_entity(EntityKind::Poof);
        a.x = 5.0;
        a.y = 4.0;
        b.x = 9.0;
        b.y = 7.0;
        assert!(a.is_hitting(&b), "same grid cell");

        b.x = 15.0; // different column
        assert!(!a.is_hitting(&b));
    }

    #[test]
    fn entity_pool_spawn_and_get() {
        let mut pool = EntityPool::new();
        let e = dummy_entity(EntityKind::Poof);
        let idx = pool.spawn(e);
        assert!(idx.is_some());
        assert_eq!(pool.count(), 1);

        let retrieved = pool.get(idx.unwrap());
        assert!(retrieved.is_some());
    }

    #[test]
    fn entity_pool_filter_finished() {
        let mut pool = EntityPool::new();
        let idx1 = pool.spawn(dummy_entity(EntityKind::Poof)).unwrap();
        let idx2 = pool.spawn(dummy_entity(EntityKind::Poof)).unwrap();

        pool.get_mut(idx1).unwrap().die();
        pool.filter_finished();
        assert_eq!(pool.count(), 1);
        assert!(pool.get(idx1).is_none());
        assert!(pool.get(idx2).is_some());
    }

    #[test]
    fn sort_by_render_layer() {
        let mut pool = EntityPool::new();

        let mut e1 = dummy_entity(EntityKind::Poof);
        e1.render_layer = 10;
        let mut e2 = dummy_entity(EntityKind::Poof);
        e2.render_layer = 5;
        let mut e3 = dummy_entity(EntityKind::Poof);
        e3.render_layer = 15;

        pool.spawn(e1);
        pool.spawn(e2);
        pool.spawn(e3);
        pool.sort_for_render();

        let mut layers = [0u8; 3];
        for (i, (_, e)) in pool.iter_render_order().enumerate() {
            layers[i] = e.render_layer;
        }
        assert_eq!(layers, [5, 10, 15]);
    }

    #[test]
    fn sort_same_layer_by_y() {
        let mut pool = EntityPool::new();

        let mut e1 = dummy_entity(EntityKind::Poof);
        e1.render_layer = 5;
        e1.y = 20.0;
        let mut e2 = dummy_entity(EntityKind::Poof);
        e2.render_layer = 5;
        e2.y = 10.0;

        pool.spawn(e1);
        pool.spawn(e2);
        pool.sort_for_render();

        let mut ys = [0.0f32; 2];
        for (i, (_, e)) in pool.iter_render_order().enumerate() {
            ys[i] = e.y;
        }
        assert_eq!(ys, [10.0, 20.0]);
    }

    #[test]
    fn hit_detection_basic() {
        let mut pool = EntityPool::new();

        // Attacker with hitbox_channel=1
        let mut attacker = dummy_entity(EntityKind::Poof);
        attacker.hitbox_channel = 1;
        attacker.x = 5.0;
        attacker.y = 4.0;

        // Victim with hurtbox_channel=1 at same cell
        let mut victim = dummy_entity(EntityKind::Poof);
        victim.hurtbox_channel = 1;
        victim.x = 5.0;
        victim.y = 4.0;

        pool.spawn(attacker);
        pool.spawn(victim);

        let hits = pool.detect_hits();
        assert!(hits.iter().count() > 0);
    }

    #[test]
    fn hit_detection_no_overlap() {
        let mut pool = EntityPool::new();

        let mut a = dummy_entity(EntityKind::Poof);
        a.hitbox_channel = 1;
        a.x = 5.0;
        a.y = 4.0;

        let mut b = dummy_entity(EntityKind::Poof);
        b.hurtbox_channel = 2; // different channel bit
        b.x = 5.0;
        b.y = 4.0;

        pool.spawn(a);
        pool.spawn(b);

        let hits = pool.detect_hits();
        assert_eq!(hits.iter().count(), 0);
    }

    #[test]
    fn hit_detection_invincible_skipped() {
        let mut pool = EntityPool::new();

        let mut a = dummy_entity(EntityKind::Poof);
        a.hitbox_channel = 1;
        a.x = 5.0;
        a.y = 4.0;

        let mut b = dummy_entity(EntityKind::Poof);
        b.hurtbox_channel = 1;
        b.x = 5.0;
        b.y = 4.0;
        b.invincibility_frames = 10;

        pool.spawn(a);
        pool.spawn(b);

        let hits = pool.detect_hits();
        assert_eq!(hits.iter().count(), 0);
    }

    #[test]
    fn bezier_move_endpoints() {
        let mut e = dummy_entity(EntityKind::Poof);
        e.x = 10.0;
        e.y = 20.0;
        let dur = e.start_move(50.0, 60.0, 10, Easing::Linear, None);
        assert_eq!(dur, 9);

        // Run for `duration` frames
        for _ in 0..10 {
            e.apply_velocity();
        }
        assert!((e.x - 50.0).abs() < 0.01, "x={}", e.x);
        assert!((e.y - 60.0).abs() < 0.01, "y={}", e.y);
        assert!(e.movement.is_none());
    }

    #[test]
    fn cancel_move_stops() {
        let mut e = dummy_entity(EntityKind::Poof);
        e.x = 0.0;
        e.y = 0.0;
        e.start_move(100.0, 100.0, 20, Easing::Linear, None);
        e.apply_velocity();
        e.apply_velocity();
        let x_after_2 = e.x;
        e.cancel_move();
        e.apply_velocity();
        assert_eq!(e.x, x_after_2, "position should not change after cancel");
    }

    #[test]
    fn entity_kind_class_id_roundtrip() {
        let kind = EntityKind::Player(PlayerData::default());
        assert_eq!(kind.class_id(), ClassId::Player);

        let kind = EntityKind::MagicMirror(BossData::default());
        assert_eq!(kind.class_id(), ClassId::MagicMirror);
    }

    #[test]
    fn pool_clear_boss_generated_only() {
        let mut pool = EntityPool::new();

        let mut e1 = dummy_entity(EntityKind::Poof);
        e1.is_boss_generated = true;
        let mut e2 = dummy_entity(EntityKind::Poof);
        e2.is_boss_generated = false;

        let _idx1 = pool.spawn(e1);
        let idx2 = pool.spawn(e2).unwrap();

        pool.clear(true);
        assert_eq!(pool.count(), 1);
        assert!(pool.get(idx2).is_some());
    }
}
