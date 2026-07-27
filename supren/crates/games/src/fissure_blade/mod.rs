/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fissure Blade — a 1:1 port of the PICO-8 game by Abhi Sundu: a
//! single-screen, room-based, top-down Zelda-like boss-rush action game.
//! 4-directional melee/ranged combat, checkpoints, three multi-attack
//! bosses (a mechanical ape, a teleporting wizard, and a sword-wielding
//! finale boss fought twice), light dialogue/cutscenes.
//!
//! Same fantasy console as Celeste/Celeste2/PicoZelda/Just One
//! Boss/Blood Moon (PICO-8), so this reuses `crate::pico8::Pico8` and
//! `crate::pico8::renderer` directly. See
//! `/home/quickflash/.claude/plans/greedy-meandering-snail.md` (at time
//! of writing) / the `project-fissure-blade-port` memory for the full
//! phased plan.
//!
//! See `data.rs`'s module doc for the cart-data provenance (extracted
//! from `fissure_blade.p8.png`, not the `.p8` text export, which is
//! missing two boss encounters).

pub mod bosses;
pub mod camera;
pub mod cutscenes;
pub mod data;
pub mod entity;
pub mod npcs;
pub mod particles;
pub mod player;
pub mod save;
pub mod world;

/// `main.lua`'s global `difficulty` ("normal"/"easy"), toggled via a
/// PICO-8 pause-menu `menuitem()` — per-run only, never persisted (the
/// source never saves it via `cartdata`, so neither does this port).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Difficulty {
    #[default]
    Normal,
    Easy,
}

use bosses::ape::ApeBoss;
use bosses::sword::SwordBoss;
use bosses::wizard::WizardBoss;
use camera::CameraFx;
use cutscenes::CutsceneState;
use entity::{Buttons, CollisionEvent, CollisionEventKind, CollisionState, EntityIdx, EntityKind,
             EntityPool, layer, update_colliders, update_physics};
use particles::{ParticlePool, TrailPool};
use player::{PlayerData, PlayerFrameEvents};
use save::FissureBladeSaveData;
use world::World;

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::pico8::Pico8;
use crate::pico8::math::Pico8Rng;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::plugin::GameControls;

// ── Active boss ──────────────────────────────────────────────────────

enum ActiveBoss {
    None,
    Ape(ApeBoss),
    Wizard(WizardBoss),
    Sword(SwordBoss),
}

impl ActiveBoss {
    fn boss_idx(&self) -> Option<EntityIdx> {
        match self {
            Self::None => None,
            Self::Ape(b) => Some(b.boss_idx),
            Self::Wizard(b) => Some(b.boss_idx),
            Self::Sword(b) => Some(b.boss_idx),
        }
    }
}

// ── Game state ───────────────────────────────────────────────────────

pub struct FissureBladeGame {
    pub save: FissureBladeSaveData,
    pub stamp: u32,
    difficulty: Difficulty,
    rng: Pico8Rng,

    world: World,
    pool: EntityPool,
    col_state: CollisionState,
    player_idx: Option<EntityIdx>,
    player_data: Option<PlayerData>,
    pub held_bits: u8,
    pub prev_held: u8,

    camera: CameraFx,
    particle_pool: ParticlePool,
    trail_pool: TrailPool,

    freeze_time: i32,
    game_time: i32,
    /// Lag HP for the boss healthbar green underlay: lerps toward current HP each frame.
    boss_lag_hp: f32,
    bg_color: i32,
    load_level: bool,
    next_room: Option<(i32, i32)>,

    boss: ActiveBoss,
    cutscene: Option<CutsceneState>,
}

impl FissureBladeGame {
    pub fn new(save: FissureBladeSaveData) -> Self {
        let mut world = World::new();
        let mut pool = EntityPool::new();
        let rx = save.checkpoint_map_x as i32;
        let ry = save.checkpoint_map_y as i32;
        let ex = if save.checkpoint_x == 0 && save.checkpoint_y == 0 {
            64.0
        } else {
            save.checkpoint_x as f32
        };
        let ey = if save.checkpoint_x == 0 && save.checkpoint_y == 0 {
            64.0
        } else {
            save.checkpoint_y as f32
        };
        let (player, room_events) = world.load_room(&mut pool, rx, ry, ex, ey);
        let player_idx = player.map(|(idx, _)| idx);
        let player_data = player.map(|(_, pd)| pd);

        let mut game = Self {
            save,
            stamp: 0,
            difficulty: Difficulty::Normal,
            rng: Pico8Rng { lo: 0x3141, hi: 0x5926 },
            world,
            pool,
            col_state: CollisionState::new(),
            player_idx,
            player_data,
            held_bits: 0,
            prev_held: 0,
            camera: CameraFx::new(),
            particle_pool: ParticlePool::new(),
            trail_pool: TrailPool::new(),
            freeze_time: 0,
            game_time: 0,
            boss_lag_hp: 0.0,
            bg_color: -1,
            load_level: false,
            next_room: None,
            boss: ActiveBoss::None,
            cutscene: None,
        };
        game.process_room_events(room_events);
        game
    }

    fn process_room_events(&mut self, events: world::RoomLoadEvents) {
        for trigger in events.triggers {
            self.spawn_boss_from_trigger(trigger.kind, trigger.x, trigger.y);
        }
        if events.stop_music {
        }
    }

    fn spawn_boss_from_trigger(&mut self, kind: world::TriggerKind, x: f32, y: f32) {
        use world::TriggerKind;
        match kind {
            TriggerKind::ApeBoss => {
                if let Some((boss, ev)) =
                    bosses::ape::create_ape_boss(&mut self.pool, &mut self.save, x, y)
                {
                    self.boss = ActiveBoss::Ape(boss);
                    self.apply_boss_spawn_events(ev);
                }
            }
            TriggerKind::WizardBoss => {
                if let Some((boss, ev)) =
                    bosses::wizard::create_wizard_boss(&mut self.pool, &mut self.save, x, y)
                {
                    self.boss = ActiveBoss::Wizard(boss);
                    self.apply_boss_spawn_events(ev);
                }
            }
            TriggerKind::SwordBossPhase1 => {
                let phase2 = false;
                if let Some((boss, ev)) =
                    bosses::sword::create_sword_boss(&mut self.pool, &mut self.save, x, y, phase2)
                {
                    self.boss = ActiveBoss::Sword(boss);
                    self.apply_boss_spawn_events(ev);
                }
            }
            TriggerKind::SwordBossPhase2 => {
                let phase2 = true;
                if let Some((boss, ev)) =
                    bosses::sword::create_sword_boss(&mut self.pool, &mut self.save, x, y, phase2)
                {
                    self.boss = ActiveBoss::Sword(boss);
                    self.apply_boss_spawn_events(ev);
                }
            }
            TriggerKind::FinalBossTransition | TriggerKind::EndingCutscene => {}
        }
    }

    fn apply_boss_spawn_events(&mut self, ev: bosses::BossSpawnEvents) {
        if let Some((color, time)) = ev.camera_flash {
            self.camera.flash(color as i32, time);
        }
    }

    // ── Per-frame tick ──────────────────────────────────────────────

    pub fn tick_frame(&mut self) {
        if self.freeze_time > 0 {
            self.freeze_time -= 1;
            self.stamp = self.stamp.wrapping_add(1);
            return;
        }
        self.game_time = self.game_time.wrapping_add(1);
        // Lerp lag HP toward current boss HP (matches source `lag_hp = lerp(lag_hp, hp, 0.2)`).
        if let Some((hp, max_hp, _)) = self.boss_hp_fraction() {
            if self.boss_lag_hp > max_hp || self.boss_lag_hp < 0.0 {
                self.boss_lag_hp = hp;
            }
            self.boss_lag_hp += (hp - self.boss_lag_hp) * 0.2;
        }

        if self.load_level {
            self.load_level = false;
            let (rx, ry) = self.next_room.take().unwrap_or((
                self.world.room_tile_x,
                self.world.room_tile_y,
            ));
            let ex = self.save.checkpoint_x as f32;
            let ey = self.save.checkpoint_y as f32;
            self.bg_color = -1;
            self.boss = ActiveBoss::None;
            self.cutscene = None;
            self.col_state = CollisionState::new();
            self.particle_pool = ParticlePool::new();
            self.trail_pool = TrailPool::new();
            let (player, room_events) = self.world.load_room(&mut self.pool, rx, ry, ex, ey);
            self.player_idx = player.map(|(idx, _)| idx);
            self.player_data = player.map(|(_, pd)| pd);
            self.process_room_events(room_events);
            self.stamp = self.stamp.wrapping_add(1);
            return;
        }

        // Cutscene tick
        if let Some(ref mut cs) = self.cutscene {
            let ev = cs.tick();
            if ev.finished {
                self.cutscene = None;
            }
        }

        let buttons = Buttons { held: self.held_bits, prev: self.prev_held };

        // Player update
        let cutscene_freezes = self.cutscene.as_ref().map_or(false, |cs| cs.freezes_player);
        if !cutscene_freezes {
            let player_ev = self.tick_player(buttons);
            self.apply_player_events(player_ev);
        }

        // Boss tick (takes boss out temporarily to avoid borrow conflict)
        self.tick_boss();

        // Body blocks track their parent
        self.tick_body_blocks();

        // Physics
        self.tick_physics();

        // Entity lifetimes
        self.pool.tick_lifetimes();

        // Collisions
        let col_events = update_colliders(&self.pool, &mut self.col_state);
        self.process_collisions(&col_events);

        // Particles & trails
        self.particle_pool.update();
        self.trail_pool.update();

        // Camera
        let mut rng = self.rng;
        self.camera.tick_shake(&mut rng);
        self.camera.tick_flash();
        self.rng = rng;

        // Consume input edges — same pattern as Blood Moon: set prev = held
        // after the frame, so catchup frames don't re-see the same edge.
        self.prev_held = self.held_bits;

        self.stamp = self.stamp.wrapping_add(1);
    }

    fn tick_player(&mut self, buttons: Buttons) -> PlayerFrameEvents {
        let Some(player_idx) = self.player_idx else {
            return PlayerFrameEvents::default();
        };
        let boss_target = self.boss_pos();
        let rtx = self.world.room_tile_x;
        let rty = self.world.room_tile_y;
        let live_map = self.world.live_map();
        let Some(pd) = self.player_data.as_mut() else {
            return PlayerFrameEvents::default();
        };
        player::update_player(
            &mut self.pool,
            player_idx,
            pd,
            &mut self.save,
            buttons,
            live_map,
            rtx,
            rty,
            boss_target,
            &mut self.camera,
        )
    }

    fn apply_player_events(&mut self, ev: PlayerFrameEvents) {
        if let Some(ft) = ev.freeze_time {
            self.freeze_time = self.freeze_time.max(ft);
        }
        if let Some(bg) = ev.bg_color {
            self.bg_color = bg;
        }
        if let Some((x, y, c)) = ev.particle_burst {
            let mut rng = self.rng;
            self.particle_pool.burst(&mut rng, x, y, c);
            self.rng = rng;
        }
        if let Some((x, y, c)) = ev.particle_charge {
            let mut rng = self.rng;
            self.particle_pool.charge(&mut rng, x, y, c);
            self.rng = rng;
        }
        if let Some((x, y)) = ev.trail_spawn_at {
            if let Some(player_idx) = self.player_idx {
                if let Some(e) = self.pool.get(player_idx) {
                    self.trail_pool.from_to(e.spr, e.flip, x, y, x, y, 1, 3);
                }
            }
        }
        if let Some((fx, fy, tx, ty)) = ev.shot_fired {
            if let Some(pools) = self.world.attack_pools {
                bosses::shoot_projectile(
                    &mut self.pool,
                    &pools,
                    fx,
                    fy,
                    tx,
                    ty,
                    4.0,
                    3.0,
                    true,
                );
            }
        }
        if let Some((color, time)) = ev.camera_flash {
            self.camera.flash(color as i32, time);
        }
        if ev.load_level {
            self.load_level = true;
        }
        if let Some(transition) = ev.room_transition {
            let (player, room_events) = world::apply_room_transition(
                &mut self.world,
                &mut self.pool,
                transition,
            );
            self.player_idx = player.map(|(idx, _)| idx);
            self.player_data = player.map(|(_, pd)| pd);
            self.col_state = CollisionState::new();
            self.boss = ActiveBoss::None;
            self.particle_pool = ParticlePool::new();
            self.trail_pool = TrailPool::new();
            self.process_room_events(room_events);
        }
        if let Some(respawn) = ev.respawn {
            let (player, room_events) = world::apply_respawn(
                &mut self.world,
                &mut self.pool,
                respawn,
            );
            self.player_idx = player.map(|(idx, _)| idx);
            self.player_data = player.map(|(_, pd)| pd);
            self.col_state = CollisionState::new();
            self.boss = ActiveBoss::None;
            self.particle_pool = ParticlePool::new();
            self.trail_pool = TrailPool::new();
            self.process_room_events(room_events);
        }
    }

    fn tick_boss(&mut self) {
        let player_pos = self.player_pos().unwrap_or((64.0, 64.0));
        let Some(pools) = self.world.attack_pools else {
            return;
        };

        // Temporarily take boss out to avoid borrow conflicts with pool/save/rng
        let mut boss = core::mem::replace(&mut self.boss, ActiveBoss::None);

        match &mut boss {
            ActiveBoss::None => {}
            ActiveBoss::Ape(ape) => {
                // Per-frame position lerp + finish check
                let finish_ev = bosses::ape::tick_ape_position(
                    &mut self.pool,
                    ape,
                    self.freeze_time,
                );
                if let Some(fev) = finish_ev {
                    self.apply_boss_finish_events(fev);
                }
                // Attack step machine
                let ev = bosses::ape::tick_ape_boss(
                    &mut self.pool,
                    &pools,
                    ape,
                    player_pos,
                );
                self.apply_ape_events(ev);
            }
            ActiveBoss::Wizard(wiz) => {
                let finish_ev =
                    bosses::wizard::wizard_finish(&mut self.pool, wiz, self.freeze_time);
                if let Some(fev) = finish_ev {
                    self.apply_boss_finish_events(fev);
                }
                let mut rng = self.rng;
                let ev = bosses::wizard::tick_wizard_boss(
                    &mut self.pool,
                    &pools,
                    wiz,
                    player_pos,
                    &mut rng,
                );
                self.rng = rng;
                self.apply_wizard_events(ev);
            }
            ActiveBoss::Sword(sb) => {
                let finish_ev =
                    bosses::sword::sword_finish(&mut self.pool, sb, self.freeze_time);
                if let Some(fev) = finish_ev {
                    self.apply_boss_finish_events(fev);
                }
                let mut rng = self.rng;
                let ev = bosses::sword::tick_sword_boss(
                    &mut self.pool,
                    &pools,
                    sb,
                    player_pos,
                    &mut rng,
                );
                self.rng = rng;
                // Sword trail
                if let Some(positions) = ev.sword_trail {
                    self.trail_pool.sword_trail(60, false, positions, 8);
                }
                if ev.load_next_level {
                    self.load_level = true;
                    self.next_room = Some((112, 48));
                }
                self.apply_sword_events(ev);
            }
        }

        self.boss = boss;
    }

    fn apply_ape_events(&mut self, ev: bosses::ape::ApeBossEvents) {
        if let Some((mag, zx, zy)) = ev.camera_shake {
            self.camera.shake(mag, zx, zy);
        }
        self.apply_common_boss_events(
            ev.particle_burst,
            ev.particle_charge,
            ev.sfx,
            None,
            ev.explosions,
        );
    }

    fn apply_wizard_events(&mut self, ev: bosses::wizard::WizardBossEvents) {
        self.apply_common_boss_events(
            ev.particle_burst,
            ev.particle_charge,
            ev.sfx,
            ev.camera_shake,
            ev.explosions,
        );
    }

    fn apply_sword_events(&mut self, ev: bosses::sword::SwordBossEvents) {
        if let Some((bx, by, tx, ty, num)) = ev.trail {
            if let ActiveBoss::Sword(sb) = &self.boss {
                let spr = self.pool.get(sb.boss_idx).map(|e| e.spr).unwrap_or(60);
                let flip = self.pool.get(sb.boss_idx).map(|e| e.flip).unwrap_or(false);
                self.trail_pool.from_to(spr, flip, bx, by, tx, ty, num, 10);
            }
        }
        self.apply_common_boss_events(
            ev.particle_burst,
            ev.particle_charge,
            ev.sfx,
            ev.camera_shake,
            ev.explosions,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_common_boss_events(
        &mut self,
        particle_burst: Option<(f32, f32, u8)>,
        particle_charge: Option<(f32, f32, u8)>,
        _sfx: Option<u8>,
        camera_shake: Option<(f32, bool)>,
        explosions: heapless::Vec<bosses::ExplosionEvents, { bosses::MAX_PENDING_EXPLOSIONS }>,
    ) {
        let mut rng = self.rng;
        if let Some((x, y, c)) = particle_burst {
            self.particle_pool.burst(&mut rng, x, y, c);
        }
        if let Some((x, y, c)) = particle_charge {
            self.particle_pool.charge(&mut rng, x, y, c);
        }
        self.rng = rng;
        if let Some((mag, zx)) = camera_shake {
            self.camera.shake(mag, zx, false);
        }
        let mut rng = self.rng;
        for exp_ev in explosions {
            let (x, y, c) = exp_ev.particle_burst;
            self.particle_pool.burst(&mut rng, x, y, c);
            self.camera.shake(exp_ev.camera_shake, false, false);
        }
        self.rng = rng;
    }

    fn apply_boss_finish_events(&mut self, ev: bosses::BossFinishEvents) {
        if let Some((color, time)) = ev.camera_flash {
            self.camera.flash(color as i32, time);
        }
        if let Some(mag) = ev.camera_shake {
            self.camera.shake(mag, false, false);
        }
    }

    fn apply_boss_hit_and_death(
        &mut self,
        hit_ev: bosses::BossHitEvents,
        death_ev: Option<bosses::BossDeathEvents>,
    ) {
        let mut rng = self.rng;
        if let Some((x, y, c)) = hit_ev.particle_burst {
            self.particle_pool.burst(&mut rng, x, y, c);
        }
        self.rng = rng;
        if let Some((mag, zx)) = hit_ev.camera_shake {
            self.camera.shake(mag, zx, false);
        }
        if let Some(ft) = hit_ev.freeze_time {
            self.freeze_time = self.freeze_time.max(ft);
        }
        if let Some((x, y, lt)) = hit_ev.phase2_finish_flash {
            bosses::spawn_boss_finish_obj(&mut self.pool, x, y, lt);
        }
        if let Some(death) = death_ev {
            if let Some(ft) = death.freeze_time {
                self.freeze_time = self.freeze_time.max(ft);
            }
            if let Some(bg) = death.bg_color {
                self.bg_color = bg;
            }
            if let Some((x, y)) = death.finish_obj_at {
                bosses::spawn_boss_finish_obj(&mut self.pool, x, y, 10);
            }
        }
        // Grant player i-frames on boss death
        if hit_ev.died {
            if let Some(ref mut pd) = self.player_data {
                pd.iframes = 120;
            }
        }
    }

    fn tick_body_blocks(&mut self) {
        let count = self.pool.next_index();
        for idx in 0..count {
            let is_bb = self
                .pool
                .get(idx)
                .map_or(false, |e| e.active && matches!(e.kind, EntityKind::BodyBlock { .. }));
            if is_bb {
                entity::update_body_block(&mut self.pool, idx);
            }
        }
    }

    fn tick_physics(&mut self) {
        let live_map = *self.world.live_map();
        let rtx = self.world.room_tile_x;
        let rty = self.world.room_tile_y;
        let count = self.pool.next_index();
        for idx in 0..count {
            if let Some(e) = self.pool.get_mut(idx) {
                if e.active {
                    update_physics(&live_map, rtx, rty, e);
                }
            }
        }
    }

    fn process_collisions(&mut self, events: &heapless::Vec<CollisionEvent, { entity::MAX_COLLISION_EVENTS }>) {
        for &ev in events {
            // Only react on Enter or Overlapping (not Exit)
            if ev.kind == CollisionEventKind::Exit {
                continue;
            }
            let tester_layer = self.pool.get(ev.tester).and_then(|e| e.collider).map(|c| c.layer);
            let other_layer = self.pool.get(ev.other).and_then(|e| e.collider).map(|c| c.layer);

            match (tester_layer, other_layer) {
                // Boss hit by slash/projectile
                (Some(layer::BOSS), Some(layer::SLASH)) => {
                    if ev.kind == CollisionEventKind::Enter {
                        self.handle_boss_hit(ev.tester, ev.other);
                    }
                }
                // Player hit by enemy attack (Enter only: one damage event per touch)
                (Some(layer::PLAYER), Some(layer::ENEMY_ATTACK)) => {
                    if ev.kind == CollisionEventKind::Enter {
                        self.handle_player_hit(ev.tester, ev.other);
                    }
                }
                // Player pushed by body block (every overlapping frame)
                (Some(layer::PLAYER), Some(layer::BODY_BLOCK)) => {
                    self.handle_body_block_push(ev.tester, ev.other);
                }
                // Checkpoint or NPC touched by player (Enter only)
                (Some(layer::SLASH), Some(layer::PLAYER)) => {
                    if ev.kind == CollisionEventKind::Enter {
                        self.handle_slash_layer_enter(ev.tester, ev.other);
                    }
                }
                _ => {}
            }
        }
    }

    fn handle_boss_hit(&mut self, boss_pool_idx: EntityIdx, other_idx: EntityIdx) {
        // Copy the "other" entity to avoid holding pool borrow during hit fn
        let mut other = match self.pool.get(other_idx).copied() {
            Some(e) => e,
            None => return,
        };

        let mut boss = core::mem::replace(&mut self.boss, ActiveBoss::None);
        let result = match &mut boss {
            ActiveBoss::Ape(ape) if ape.boss_idx == boss_pool_idx => {
                let r = bosses::ape::ape_hit(
                    &mut self.pool,
                    ape,
                    &mut other,
                    self.difficulty,
                    &mut self.save,
                );
                Some(r)
            }
            ActiveBoss::Wizard(wiz) if wiz.boss_idx == boss_pool_idx => {
                let r = bosses::wizard::wizard_hit(
                    &mut self.pool,
                    wiz,
                    &mut other,
                    self.difficulty,
                    &mut self.save,
                );
                Some(r)
            }
            ActiveBoss::Sword(sb) if sb.boss_idx == boss_pool_idx => {
                let r = bosses::sword::sword_hit(
                    &mut self.pool,
                    sb,
                    &mut other,
                    self.difficulty,
                    &mut self.save,
                );
                Some(r)
            }
            _ => None,
        };
        self.boss = boss;

        // Write back the (possibly deactivated) other entity
        if let Some(slot) = self.pool.get_mut(other_idx) {
            *slot = other;
        }

        if let Some((hit_ev, death_ev)) = result {
            self.apply_boss_hit_and_death(hit_ev, death_ev);
        }
    }

    fn handle_player_hit(&mut self, _player_idx: EntityIdx, _other_idx: EntityIdx) {
        let ev = {
            let Some(ref mut pd) = self.player_data else { return };
            if pd.dying || pd.dash_time > 0 || pd.iframes > 0 { return }
            player::player_hit(pd, &mut self.save, self.difficulty)
        };
        self.apply_player_events(ev);
    }

    fn handle_body_block_push(&mut self, player_idx: EntityIdx, block_idx: EntityIdx) {
        let block_info = self.pool.get(block_idx).map(|e| {
            let r = e.collider.map(|c| c.radius).unwrap_or(4.0);
            (e.x, e.y, r)
        });
        let Some((block_x, block_y, block_r)) = block_info else { return };
        let dash_time = self.player_data.as_ref().map_or(0, |pd| pd.dash_time);
        let player_r = self.pool.get(player_idx)
            .and_then(|e| e.collider.map(|c| c.radius))
            .unwrap_or(3.0);
        if let Some(e) = self.pool.get_mut(player_idx) {
            player::resolve_body_block_push(e, dash_time, block_x, block_y, block_r, player_r);
        }
    }

    fn handle_slash_layer_enter(&mut self, tester_idx: EntityIdx, _player_idx: EntityIdx) {
        let kind = self.pool.get(tester_idx).map(|e| e.kind);
        match kind {
            Some(EntityKind::Checkpoint) => {
                let (x, y) = self.pool.get(tester_idx).map(|e| (e.x, e.y)).unwrap_or((64.0, 64.0));
                let rtx = self.world.room_tile_x as i16;
                let rty = self.world.room_tile_y as i16;
                let ev = player::checkpoint_touched(
                    &mut self.save,
                    &mut self.camera,
                    rtx,
                    rty,
                    x,
                    y,
                );
                self.apply_player_events(ev);
            }
            Some(EntityKind::Npc { saw_text: false }) => {
                let (x, y) = self.pool.get(tester_idx).map(|e| (e.x, e.y)).unwrap_or((0.0, 0.0));
                if let Some(cs) = npcs::touch_npc(x, y) {
                    self.cutscene = Some(cs);
                }
                if let Some(e) = self.pool.get_mut(tester_idx) {
                    e.kind = EntityKind::Npc { saw_text: true };
                }
            }
            _ => {}
        }
    }

    // ── Helpers ─────────────────────────────────────────────────────

    fn boss_pos(&self) -> Option<(f32, f32)> {
        let idx = self.boss.boss_idx()?;
        self.pool.get(idx).map(|e| (e.x, e.y))
    }

    fn player_pos(&self) -> Option<(f32, f32)> {
        let idx = self.player_idx?;
        self.pool.get(idx).map(|e| (e.x, e.y))
    }

    fn boss_hp_fraction(&self) -> Option<(f32, f32, &'static str)> {
        let idx = self.boss.boss_idx()?;
        let e = self.pool.get(idx)?;
        let EntityKind::Boss(bd) = e.kind else { return None; };
        Some((bd.current_hp, bd.max_hp, bd.name))
    }

    // ── Draw ────────────────────────────────────────────────────────

    pub fn draw_game(&self, screen: &mut impl Pico8) {
        let cx = self.camera.shake_x as i32;
        let cy = self.camera.shake_y as i32;
        let sx = self.camera.shake_x;
        let sy = self.camera.shake_y;

        // Clear to black
        screen.rectfill(0, 0, 127, 127, 0);

        // Draw map with camera shake applied via camera()
        screen.camera(cx, cy);
        screen.map(self.world.room_tile_x, self.world.room_tile_y, 0, 0, 16, 16, 0);
        screen.camera(0, 0);

        // Solid bg override (boss death fade)
        if self.bg_color >= 0 {
            screen.rectfill(0, 0, 127, 127, self.bg_color);
        }

        // Shadows (drawn before entities so they appear underneath)
        self.draw_all_shadows(screen, sx, sy);

        // Entities
        self.pool.draw_all(screen, sx, sy, self.game_time as f32);

        // Trails (behind particles)
        self.trail_pool.draw(screen, sx, sy);

        // Particles
        self.particle_pool.draw(screen, sx, sy);

        // Boss healthbar (camera-independent UI)
        if let Some((hp, max_hp, name)) = self.boss_hp_fraction() {
            self.draw_boss_healthbar(screen, hp, max_hp, name);
        }

        // Player healthbar
        self.draw_player_healthbar(screen);

        // Tutorial instructions in the starting room (map_x==0, map_y==48).
        if self.world.room_tile_x == 0 && self.world.room_tile_y == 48 {
            screen.print("                 tap x-slash\n                 hold x-shoot\n                 requires ammo\ntap z-dash\nhold z-heal", 4, 24, 7);
        }

        // Cutscene text
        if let Some(ref cs) = self.cutscene {
            cutscenes::print_outlined(
                screen,
                cs.current_text(),
                cs.x as i32,
                cs.y as i32,
                cs.color as i32,
                0,
            );
        }

        // Flash overlay
        if self.camera.is_flashing() {
            screen.rectfill(0, 0, 127, 127, self.camera.flash_color());
        }
    }

    fn draw_boss_healthbar(&self, screen: &mut impl Pico8, hp: f32, max_hp: f32, name: &str) {
        // `healthbar(boss, 4, 120, 120, 4, name)` — matches source exactly.
        const X: i32 = 4;   // left edge of bar (source x=4)
        const Y: i32 = 120; // vertical centre of bar (source y=120)
        const W: i32 = 120; // bar width
        const H: i32 = 4;   // bar height (±2 from centre)
        // Black border
        screen.rectfill(X - 1, Y - H / 2 - 1, X + W + 1, Y + H / 2 + 1, 0);
        // Green lag underlay: `rectfill(0,-H/2, W*(lag_hp/max),H/2, 10)`
        let lag_w = ((self.boss_lag_hp / max_hp * W as f32).max(0.0) as i32).min(W);
        if lag_w > 0 {
            screen.rectfill(X, Y - H / 2, X + lag_w, Y + H / 2, 10);
        }
        // Red current HP: `rectfill(0,-H/2, W*(hp/max),H/2, 8)`
        let hw = ((hp / max_hp * W as f32).max(0.0) as i32).min(W);
        if hw > 0 {
            screen.rectfill(X, Y - H / 2, X + hw, Y + H / 2, 8);
        }
        // Boss name: `print("\^o0ff "..name, -4, -9)` → screen (0, 111).
        if !name.is_empty() {
            screen.print(name, 0, 111, 7);
        }
    }

    fn draw_all_shadows(&self, screen: &mut impl Pico8, cam_shake_x: f32, cam_shake_y: f32) {
        use crate::pico8::math::p8_flr_i;
        // Player shadow: `create_shadow(plr, 5, 2, 0, 4)` →
        // `ovalfill(x-2.5, y+3, x+2.5, y+5, 0)`.
        if let Some(idx) = self.player_idx {
            if let Some(e) = self.pool.get(idx) {
                if e.active {
                    let px = p8_flr_i(e.x - cam_shake_x);
                    let py = p8_flr_i(e.y - cam_shake_y);
                    screen.ovalfill(px - 2, py + 3, px + 2, py + 5, 0);
                }
            }
        }
        // Boss shadows (ape and wizard only — sword boss has no shadow in source).
        if let Some(idx) = self.boss.boss_idx() {
            if let Some(e) = self.pool.get(idx) {
                if e.active {
                    let bx = p8_flr_i(e.x - cam_shake_x);
                    let by = p8_flr_i(e.y - cam_shake_y);
                    match &self.boss {
                        // `create_shadow(boss, 14, 5, 0, 6)` →
                        // `ovalfill(bx-7, by+3, bx+7, by+8, 0)`
                        ActiveBoss::Ape(_) => {
                            screen.ovalfill(bx - 7, by + 3, bx + 7, by + 8, 0);
                        }
                        // `create_shadow(boss, 13, 4, 0, 7)` →
                        // `ovalfill(bx-6, by+5, bx+6, by+9, 0)`
                        ActiveBoss::Wizard(_) => {
                            screen.ovalfill(bx - 6, by + 5, bx + 6, by + 9, 0);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn draw_player_healthbar(&self, screen: &mut impl Pico8) {
        let Some(player_idx) = self.player_idx else { return };
        let Some(ref pd) = self.player_data else { return };
        let Some(_e) = self.pool.get(player_idx) else { return };
        // `healthbar(plr_stats, 4, 4, 2*max_hp, 1)` — not drawn while dying
        // or during a bg_color override (death fade / boss death).
        if pd.dying || self.bg_color >= 0 { return; }
        let hp = self.save.current_hp.max(0) as i32;
        let max_hp = self.save.max_hp as i32;
        const X: i32 = 4;
        const Y: i32 = 4;
        let width = 2 * max_hp;
        // Black border, then hp fill (`rectfill(0,-h/2,w*(hp/max),h/2,8)`).
        screen.rectfill(X - 1, Y - 1, X + width + 1, Y + 1, 0);
        let hw = ((hp as f32 / max_hp as f32 * width as f32).max(0.0) as i32).min(width);
        if hw > 0 {
            screen.rectfill(X, Y, X + hw, Y, 8);
        }
        // Ammo icons: `spr(k<=ammo and 83 or 84, (k-1)*8, 0)` for k=1..4.
        for k in 0..4i32 {
            let spr = if (k as u8) < self.save.ammo { 83 } else { 84 };
            screen.spr(spr, X + k * 8, Y, 1, 1, false, false);
        }
        // Heal icons: `spr(k<=num_heals and 42 or 43, (k-1)*8, 6)` for k=1..max.
        for k in 0..self.save.max_num_heals as i32 {
            let spr = if (k as u8) < self.save.num_heals { 42 } else { 43 };
            screen.spr(spr, X + k * 8, Y + 6, 1, 1, false, false);
        }
    }
}

// ── Live session ─────────────────────────────────────────────────────

/// Only resident while Fissure Blade is the active game.
pub struct FissureBladeLive {
    pico8: Pico8State,
    game: FissureBladeGame,
    /// Snapshot of `game.save` as of the last `take_pending_save` drain —
    /// compared against the live value to decide whether a write is due
    /// (same pattern as `balmung::BalmungLive::last_saved`), rather than
    /// threading a manual dirty flag through every save-mutating call site.
    last_saved: FissureBladeSaveData,
    next_tick_ms: Option<u64>,
}

impl FissureBladeLive {
    pub fn new(save: &FissureBladeSaveData) -> Self {
        Self {
            pico8: Pico8State::new(),
            game: FissureBladeGame::new(*save),
            last_saved: *save,
            next_tick_ms: None,
        }
    }

    /// Drains the save if it's changed since the last drain.
    pub fn take_pending_save(&mut self) -> Option<FissureBladeSaveData> {
        if self.game.save != self.last_saved {
            self.last_saved = self.game.save;
            Some(self.game.save)
        } else {
            None
        }
    }

    pub fn is_frozen(&self) -> bool {
        false
    }

    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.game.stamp as u64
    }

    pub fn stamp(&self) -> u32 {
        self.game.stamp
    }

    /// PICO-8 layout: 0=left, 1=right, 2=up, 3=down, 4=❎(slash/dash), 5=🅾️(shoot/heal).
    fn controls_to_bits(c: &GameControls) -> u8 {
        let mut b = 0u8;
        if c.raw.left  { b |= 1 << 0; }
        if c.raw.right { b |= 1 << 1; }
        if c.raw.up    { b |= 1 << 2; }
        if c.raw.down  { b |= 1 << 3; }
        if c.raw.a     { b |= 1 << 4; }
        if c.raw.b     { b |= 1 << 5; }
        b
    }

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.back == ButtonAction::Pressed {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        let bits = Self::controls_to_bits(c);
        self.game.prev_held = self.game.held_bits;
        self.game.held_bits = bits;
        UpdateOutput {
            redraw: false,
            request: HostRequest::None,
        }
    }

    /// `main.lua` defines plain `_update()`, not `_update60()`, so this
    /// runs at PICO-8's default 30 Hz — matches Celeste/PicoZelda's own
    /// `FRAME_MS`, not Blood Moon's 60 Hz (that cart explicitly overrides
    /// the rate; this one doesn't).
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 33;
        const MAX_CATCHUP_FRAMES: u8 = 4;

        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut caught_up = 0;
        while now_ms >= deadline && caught_up < MAX_CATCHUP_FRAMES {
            self.game.tick_frame();
            deadline += FRAME_MS;
            caught_up += 1;
        }
        if now_ms >= deadline {
            deadline = now_ms + FRAME_MS;
        }
        self.next_tick_ms = Some(deadline);
        HostRequest::None
    }

    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target)
            .with_gfx(data::GFX_DATA)
            .with_map(
                data::TILEMAP_DATA,
                data::TILE_FLAGS,
                data::MAP_W as i32,
                data::MAP_H as i32,
            );
        self.game.draw_game(&mut screen);
    }
}

impl Default for FissureBladeLive {
    fn default() -> Self {
        Self::new(&FissureBladeSaveData::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_input_back_requests_quit() {
        let mut live = FissureBladeLive::default();
        let mut c = GameControls::default();
        c.back = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(matches!(out.request, HostRequest::Quit));
    }

    #[test]
    fn tick_advances_stamp_at_fixed_30hz_rate_independent_of_poll_rate() {
        let mut live = FissureBladeLive::default();
        assert_eq!(live.game.stamp, 0);
        live.tick(0);
        assert_eq!(live.game.stamp, 0, "first call only arms the deadline");
        live.tick(1);
        live.tick(10);
        assert_eq!(
            live.game.stamp, 0,
            "polling faster than 30hz must not advance"
        );
        live.tick(33);
        assert_eq!(live.game.stamp, 1);
    }

    #[test]
    fn tick_catches_up_after_a_stall_but_caps() {
        let mut live = FissureBladeLive::default();
        live.tick(0);
        live.tick(10_000);
        assert_eq!(live.game.stamp, 4, "must cap at MAX_CATCHUP_FRAMES");
    }

    #[test]
    fn no_pending_save_initially() {
        let mut live = FissureBladeLive::default();
        assert!(live.take_pending_save().is_none());
    }

    #[test]
    fn pending_save_drains_once_after_a_mutation() {
        let mut live = FissureBladeLive::default();
        live.game.save.current_hp -= 5;
        assert!(live.take_pending_save().is_some());
        assert!(live.take_pending_save().is_none());
    }
}
