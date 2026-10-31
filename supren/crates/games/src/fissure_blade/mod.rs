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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PauseMenu {
    Closed,
    Resume,
    Difficulty,
}

use bosses::ape::ApeBoss;
use bosses::sword::SwordBoss;
use bosses::wizard::WizardBoss;
use camera::CameraFx;
use cutscenes::CutsceneState;
use entity::{
    Buttons, CollisionEvent, CollisionEventKind, CollisionState, EntityIdx, EntityKind, EntityPool,
    layer, update_colliders, update_physics,
};
use particles::{ParticlePool, TrailPool};
use player::{PlayerData, PlayerFrameEvents};
use save::FissureBladeSaveData;
use supren_no_panic::no_panic;
use world::World;

use crate::host::{HostRequest, UpdateOutput};
use crate::input::GameControls;
use crate::input::{ButtonAction, EncoderAction};
use crate::pico8::Pico8;
use crate::pico8::math::Pico8Rng;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::plugin::GameAudioEvent;

// ── Active boss ──────────────────────────────────────────────────────

enum ActiveBoss {
    None,
    Ape(ApeBoss),
    Wizard(WizardBoss),
    Sword(SwordBoss),
}

#[derive(Clone, Copy)]
struct EndingMontage {
    stage: usize,
    wait: i32,
}

impl ActiveBoss {
    #[no_panic]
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
    pause_menu: PauseMenu,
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
    /// Source `current_boss` remains pointed at last real boss after room
    /// reset; fake bosses do not replace it.
    current_boss_pos: (f32, f32),
    /// Same green-underlay lag, for the player's own healthbar --
    /// `healthbar()` is the exact same shared function for both (`plr.lua`'s
    /// `healthbar(plr_stats,4,4,2*plr_stats.max_hp,1)` inside `create_player`,
    /// vs. `bosses.lua`'s `healthbar(boss,4,120,120,4,name)` inside
    /// `create_boss`), so the player bar shows the same fading "recent
    /// damage" trail the boss bar does. Reset wherever the player entity is
    /// (re)created (matches `healthbar`'s own `local lag_hp = obj.current_hp`
    /// running again every time `create_player` runs, i.e. every room load).
    player_lag_hp: f32,
    bg_color: i32,
    load_level: bool,
    next_room: Option<(i32, i32)>,

    boss: ActiveBoss,
    cutscene: Option<CutsceneState>,
    cutscene_action: Option<CutsceneAction>,
    next_entry: Option<(f32, f32)>,
    ending_montage: Option<EndingMontage>,

    /// `title_screen` — the source *always* boots to this (`main.lua`'s
    /// `title_screen = true`, dismissed by pressing the "shoot/heal"
    /// button (`get_btn_pressed(5)`), showing "fissure blade / by abhi
    /// sundu / press x to begin" over the (0,48) room's background). This
    /// The source calls `reset_plr_stats()` on every launch and has no
    /// `cartdata`/`dget`/`dset` persistence. Launches always start from the
    /// source's real entry room and title screen.
    title_screen: bool,
    /// Last source `sfx()` call from simulation. Audio task owns playback.
    pending_sfx: Option<u8>,
    pending_music: Option<i16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CutsceneAction {
    LoadFinalBossPhase2,
    LoadFinalBossReentry,
    RestartGame,
}

const FINAL_BOSS_TRANSITION_LINES: [cutscenes::CutsceneLine; 11] = [
    cutscenes::CutsceneLine::new("      "),
    cutscenes::CutsceneLine::new("why bring the machines\nto the fissure?  "),
    cutscenes::CutsceneLine::new("this fissure is a stain\non this land.").with_speaker(2),
    cutscenes::CutsceneLine::new("brought about by a\ncataclysm, of my own\nweakness...     "),
    cutscenes::CutsceneLine::new("it is a symbol of\nfailure.     "),
    cutscenes::CutsceneLine::new("my machines work to\nseal this fissure.     "),
    cutscenes::CutsceneLine::new("but life has returned\nto this fissure!   ").with_speaker(1),
    cutscenes::CutsceneLine::new("impossible.       ").with_speaker(2),
    cutscenes::CutsceneLine::new("only two lives remain\nin this fissure."),
    cutscenes::CutsceneLine::new("and when i finish with\nyou... "),
    cutscenes::CutsceneLine::new("only one shall remain.         "),
];

const FINAL_BOSS_REENTRY_LINES: [cutscenes::CutsceneLine; 2] = [
    cutscenes::CutsceneLine::new("        "),
    cutscenes::CutsceneLine::new("let us finish this.         "),
];

const FINAL_BOSS_REENTRY_LINES_FULL: [cutscenes::CutsceneLine; 7] = [
    cutscenes::CutsceneLine::new("                         ").with_speaker(2),
    cutscenes::CutsceneLine::new("of course...     "),
    cutscenes::CutsceneLine::new(
        "you have come to\npunish me for my\nfailure...for\nthis fissure.",
    ),
    cutscenes::CutsceneLine::new("fine.       \nfinish me off.    "),
    cutscenes::CutsceneLine::new("no...       ").with_speaker(1),
    cutscenes::CutsceneLine::new("i'm here to show you...       "),
    cutscenes::CutsceneLine::new("that beauty has bloomed\nwithin this fissure.           "),
];

const ENDING_LINES: [cutscenes::CutsceneLine; 8] = [
    cutscenes::CutsceneLine::new(
        "you show vishwa the bold\nsapling...                               ",
    ),
    cutscenes::CutsceneLine::new(
        "you show him the noble \nmushroom and the frog....                 ",
    ),
    cutscenes::CutsceneLine::new(
        "you show him the resilience\nof this new life.                     ",
    ),
    cutscenes::CutsceneLine::new(
        "                                                                  ",
    ),
    cutscenes::CutsceneLine::new(
        "vishwa understands.                                              ",
    ),
    cutscenes::CutsceneLine::new(
        "he looks up, through the\ngreat ravine, at the sun.                ",
    ),
    cutscenes::CutsceneLine::new(
        "indeed, life has returned\nto the fissure.                         ",
    )
    .with_speaker(2),
    cutscenes::CutsceneLine::new("           the end                                           ")
        .with_speaker(1),
];

impl FissureBladeGame {
    /// Initialize directly in host-owned session storage. Keep large arrays
    /// out of the constructor stack; only this storage boundary is unsafe.
    ///
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[inline(never)]
    #[no_panic]
    pub unsafe fn init(destination: *mut Self, _save: FissureBladeSaveData) {
        let save = FissureBladeSaveData::new_game();
        unsafe {
            core::ptr::addr_of_mut!((*destination).save).write(save);
            core::ptr::addr_of_mut!((*destination).stamp).write(0);
            core::ptr::addr_of_mut!((*destination).difficulty).write(Difficulty::Normal);
            core::ptr::addr_of_mut!((*destination).pause_menu).write(PauseMenu::Closed);
            core::ptr::addr_of_mut!((*destination).rng).write(Pico8Rng {
                lo: 0x3141,
                hi: 0x5926,
            });
            World::init(core::ptr::addr_of_mut!((*destination).world));
            EntityPool::init(core::ptr::addr_of_mut!((*destination).pool));
            core::ptr::addr_of_mut!((*destination).col_state).write(CollisionState::new());
            core::ptr::addr_of_mut!((*destination).player_idx).write(None);
            core::ptr::addr_of_mut!((*destination).player_data).write(None);
            core::ptr::addr_of_mut!((*destination).held_bits).write(0);
            core::ptr::addr_of_mut!((*destination).prev_held).write(0);
            core::ptr::addr_of_mut!((*destination).camera).write(CameraFx::new());
            ParticlePool::init(core::ptr::addr_of_mut!((*destination).particle_pool));
            TrailPool::init(core::ptr::addr_of_mut!((*destination).trail_pool));
            core::ptr::addr_of_mut!((*destination).freeze_time).write(0);
            core::ptr::addr_of_mut!((*destination).game_time).write(0);
            core::ptr::addr_of_mut!((*destination).boss_lag_hp).write(0.0);
            core::ptr::addr_of_mut!((*destination).current_boss_pos).write((64.0, 0.0));
            core::ptr::addr_of_mut!((*destination).player_lag_hp).write(save.current_hp as f32);
            core::ptr::addr_of_mut!((*destination).bg_color).write(-1);
            core::ptr::addr_of_mut!((*destination).load_level).write(true);
            core::ptr::addr_of_mut!((*destination).next_room).write(None);
            core::ptr::addr_of_mut!((*destination).boss).write(ActiveBoss::None);
            core::ptr::addr_of_mut!((*destination).cutscene).write(None);
            core::ptr::addr_of_mut!((*destination).cutscene_action).write(None);
            core::ptr::addr_of_mut!((*destination).next_entry).write(None);
            core::ptr::addr_of_mut!((*destination).ending_montage).write(None);
            core::ptr::addr_of_mut!((*destination).title_screen).write(true);
            core::ptr::addr_of_mut!((*destination).pending_sfx).write(None);
            core::ptr::addr_of_mut!((*destination).pending_music).write(None);
        }
    }

    #[no_panic]
    pub fn new(_save: FissureBladeSaveData) -> Self {
        // `main.lua` calls `reset_plr_stats()` from `_init()` every launch.
        // Ignore host persistence: this cart has no persistent save system.
        let save = FissureBladeSaveData::new_game();
        let world = World::new();
        let pool = EntityPool::new();
        let player_lag_hp = save.current_hp as f32;

        Self {
            save,
            stamp: 0,
            difficulty: Difficulty::Normal,
            pause_menu: PauseMenu::Closed,
            rng: Pico8Rng {
                lo: 0x3141,
                hi: 0x5926,
            },
            world,
            pool,
            col_state: CollisionState::new(),
            player_idx: None,
            player_data: None,
            held_bits: 0,
            prev_held: 0,
            camera: CameraFx::new(),
            particle_pool: ParticlePool::new(),
            trail_pool: TrailPool::new(),
            freeze_time: 0,
            game_time: 0,
            boss_lag_hp: 0.0,
            current_boss_pos: (64.0, 0.0),
            player_lag_hp,
            bg_color: -1,
            // `_init` leaves source `load_level = true`; first update loads
            // room before title branch runs.
            load_level: true,
            next_room: None,
            boss: ActiveBoss::None,
            cutscene: None,
            cutscene_action: None,
            next_entry: None,
            ending_montage: None,
            title_screen: true,
            pending_sfx: None,
            pending_music: None,
        }
    }

    #[no_panic]
    fn process_room_events(&mut self, events: world::RoomLoadEvents) {
        for trigger in events.triggers.iter() {
            self.spawn_boss_from_trigger(trigger.kind, trigger.x, trigger.y);
        }
        if let Some(track) = events.play_track {
            self.pending_music = Some(track as i16);
        }
        if events.stop_music {
            self.pending_music = Some(-1);
        }
    }

    #[no_panic]
    fn take_sfx(&mut self) -> Option<u8> {
        self.pending_sfx.take()
    }

    #[no_panic]
    fn take_music(&mut self) -> Option<i16> {
        self.pending_music.take()
    }

    #[no_panic]
    fn spawn_boss_from_trigger(&mut self, kind: world::TriggerKind, x: f32, y: f32) {
        use world::TriggerKind;
        match kind {
            TriggerKind::ApeBoss => {
                if let Some((boss, ev)) =
                    bosses::ape::create_ape_boss(&mut self.pool, &mut self.save, x, y)
                {
                    self.boss = ActiveBoss::Ape(boss);
                    self.current_boss_pos = (x, y);
                    self.reset_boss_lag_hp();
                    self.apply_boss_spawn_events(ev);
                }
            }
            TriggerKind::WizardBoss => {
                if let Some((boss, ev)) =
                    bosses::wizard::create_wizard_boss(&mut self.pool, &mut self.save, x, y)
                {
                    self.boss = ActiveBoss::Wizard(boss);
                    self.current_boss_pos = (x, y);
                    self.reset_boss_lag_hp();
                    self.apply_boss_spawn_events(ev);
                }
            }
            TriggerKind::SwordBossPhase1 => {
                let phase2 = false;
                if self.save.beat_boss_3 {
                    let (_, flashes) = bosses::create_fake_boss(&mut self.pool, x, y, false);
                    if flashes {
                        self.camera.flash(7, 5);
                    }
                    self.start_cutscene(
                        [(32.0, 36.0), (0.0, 0.0)],
                        [14, 0],
                        &FINAL_BOSS_REENTRY_LINES,
                        true,
                        Some(CutsceneAction::LoadFinalBossPhase2),
                    );
                } else if let Some((boss, ev)) =
                    bosses::sword::create_sword_boss(&mut self.pool, &mut self.save, x, y, phase2)
                {
                    self.boss = ActiveBoss::Sword(boss);
                    self.current_boss_pos = (x, y);
                    self.reset_boss_lag_hp();
                    self.apply_boss_spawn_events(ev);
                }
            }
            TriggerKind::SwordBossPhase2 => {
                let phase2 = true;
                if let Some((boss, ev)) =
                    bosses::sword::create_sword_boss(&mut self.pool, &mut self.save, x, y, phase2)
                {
                    self.boss = ActiveBoss::Sword(boss);
                    self.current_boss_pos = (x, y);
                    self.reset_boss_lag_hp();
                    self.apply_boss_spawn_events(ev);
                }
            }
            TriggerKind::FinalBossTransition => {
                if let Some(player_idx) = self.player_idx
                    && let Some(player) = self.pool.get_mut(player_idx)
                {
                    player.x = 24.0;
                    player.y = y;
                }
                let (_, flashes) = bosses::create_fake_boss(&mut self.pool, x, y, false);
                if flashes {
                    self.camera.flash(7, 5);
                }
                let (lines, action) = if self.save.beat_boss_3_phase2 {
                    (
                        &FINAL_BOSS_REENTRY_LINES_FULL[..],
                        CutsceneAction::LoadFinalBossReentry,
                    )
                } else {
                    (
                        &FINAL_BOSS_TRANSITION_LINES[..],
                        CutsceneAction::LoadFinalBossPhase2,
                    )
                };
                self.start_cutscene(
                    [(6.0, 40.0), (32.0, 40.0)],
                    [4, 14],
                    lines,
                    true,
                    Some(action),
                );
            }
            TriggerKind::EndingCutscene => {
                self.start_cutscene(
                    [(6.0, 40.0), (6.0, 40.0)],
                    [7, 14],
                    &ENDING_LINES,
                    true,
                    Some(CutsceneAction::RestartGame),
                );
                self.ending_montage = Some(EndingMontage { stage: 0, wait: 0 });
                self.tick_ending_montage();
            }
        }
    }

    /// Source `ending_cutscene`'s independent `cool_cutscene` coroutine.
    #[inline(never)]
    #[no_panic]
    fn tick_ending_montage(&mut self) {
        let Some(mut montage) = self.ending_montage else {
            return;
        };
        if montage.wait > 0 {
            montage.wait -= 1;
            self.ending_montage = Some(montage);
            return;
        }
        const ROOMS: [(i32, i32); 7] = [
            (0, 32),
            (64, 16),
            (16, 16),
            (16, 0),
            (16, 32),
            (80, 48),
            (96, 0),
        ];
        if montage.stage >= ROOMS.len() {
            self.ending_montage = None;
            return;
        }
        let (player, events) = self.world.load_room(
            &mut self.pool,
            ROOMS[montage.stage].0,
            ROOMS[montage.stage].1,
            52.0,
            96.0,
        );
        self.player_idx = player.map(|(idx, _)| idx);
        self.player_data = player.map(|(_, pd)| pd);
        if let Some(pd) = self.player_data.as_mut() {
            pd.dying = true;
        }
        bosses::create_fake_boss(&mut self.pool, 76.0, 96.0, true);
        self.boss = ActiveBoss::None;
        self.process_room_events(events);
        montage.stage += 1;
        montage.wait = if montage.stage <= 3 { 144 } else { 142 };
        self.ending_montage = Some(montage);
    }

    #[no_panic]
    fn start_cutscene(
        &mut self,
        locations: [(f32, f32); cutscenes::MAX_SPEAKERS],
        colors: [u8; cutscenes::MAX_SPEAKERS],
        lines: &[cutscenes::CutsceneLine],
        freezes_player: bool,
        action: Option<CutsceneAction>,
    ) {
        self.cutscene = Some(CutsceneState::new(locations, colors, lines, freezes_player));
        self.cutscene_action = action;
    }

    #[no_panic]
    fn apply_boss_spawn_events(&mut self, ev: bosses::BossSpawnEvents) {
        if let Some(track) = ev.play_track {
            self.pending_music = Some(track as i16);
        }
        if let Some(sfx) = ev.sfx {
            self.pending_sfx = Some(sfx);
        }
        if let Some((color, time)) = ev.camera_flash {
            self.camera.flash(color as i32, time);
        }
    }

    // ── Per-frame tick ──────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    pub fn tick_frame(&mut self) {
        if self.pause_menu != PauseMenu::Closed {
            return;
        }
        if self.freeze_time > 0 {
            self.freeze_time -= 1;
            self.stamp = self.stamp.wrapping_add(1);
            return;
        }
        self.game_time = self.game_time.wrapping_add(1);

        if self.load_level {
            self.load_level = false;
            self.game_time = 0;
            let (rx, ry) = self
                .next_room
                .take()
                .unwrap_or((self.world.room_tile_x, self.world.room_tile_y));
            let (ex, ey) = self.next_entry.take().unwrap_or((64.0, 64.0));
            self.bg_color = -1;
            self.boss = ActiveBoss::None;
            self.cutscene = None;
            self.col_state = CollisionState::new();
            self.particle_pool.reset();
            self.trail_pool.reset();
            let (player, room_events) = self.world.load_room(&mut self.pool, rx, ry, ex, ey);
            self.player_idx = player.map(|(idx, _)| idx);
            self.player_data = player.map(|(_, pd)| pd);
            self.player_lag_hp = self.save.current_hp as f32;
            self.process_room_events(room_events);
            // Source increments game_time after load branch completes.
            self.game_time = 1;
            self.stamp = self.stamp.wrapping_add(1);
            return;
        }

        if self.title_screen {
            // `if title_screen then if get_btn_pressed(5) then title_screen
            // = false end end` — button 5 is this port's own "shoot/heal"
            // button (`FissureBladeLive::controls_to_bits`'s own mapping).
            let pressed5 = self.held_bits & (1 << 5) != 0 && self.prev_held & (1 << 5) == 0;
            if pressed5 {
                self.title_screen = false;
                self.load_level = true;
                self.next_room = Some((0, 48));
                self.next_entry = Some((64.0, 64.0));
            }
            self.prev_held = self.held_bits;
            self.stamp = self.stamp.wrapping_add(1);
            return;
        }

        // Cutscene tick
        if let Some(ref mut cs) = self.cutscene {
            let ev = cs.tick();
            if ev.finished {
                self.cutscene = None;
                if let Some(action) = self.cutscene_action.take() {
                    match action {
                        CutsceneAction::LoadFinalBossPhase2 => {
                            self.save.current_hp = self.save.max_hp;
                            self.save.num_heals = self.save.max_num_heals;
                            self.load_level = true;
                            self.next_room = Some((96, 48));
                            self.next_entry = Some((64.0, 64.0));
                        }
                        CutsceneAction::LoadFinalBossReentry => {
                            self.load_level = true;
                            self.next_room = Some((112, 0));
                            self.next_entry = Some((64.0, 64.0));
                        }
                        CutsceneAction::RestartGame => {
                            // Reinitialize final storage directly. A value
                            // assignment would create another full game
                            // temporary on this frame's stack.
                            unsafe {
                                Self::init(self as *mut Self, FissureBladeSaveData::new_game())
                            };
                        }
                    }
                }
            }
        }

        self.tick_ending_montage();

        // Trail objects belong to source gameobject pool, which is updated
        // before player/boss code can spawn new trails.
        self.trail_pool.update();

        // Attack-pool entities are created before player/boss objects in
        // source pool order, so existing warnings/projectiles update before
        // this frame's boss logic. Newly spawned attacks wait until next
        // frame, matching `update_all_gameobjects()`.
        self.tick_attack_entities();
        self.tick_dynamic_attack_entities();

        let buttons = Buttons {
            held: self.held_bits,
            prev: self.prev_held,
        };

        // Player update
        let cutscene_freezes = self.cutscene.as_ref().is_some_and(|cs| cs.freezes_player);
        if !cutscene_freezes {
            let player_ev = self.tick_player(buttons);
            self.apply_player_events(player_ev);
        }

        // Boss gameobject update runs before collisions/physics. Boss attack
        // coroutines run later, after physics, like source `update_coroutines`.
        self.tick_boss_update();

        // Healthbar objects are created after player/boss objects in source
        // pool order, so their lag lerps run after those updates.
        if let Some((hp, _, _)) = self.boss_hp_fraction() {
            self.boss_lag_hp += (hp - self.boss_lag_hp) * 0.2;
        }
        if self.player_idx.is_some() {
            self.player_lag_hp += (self.save.current_hp as f32 - self.player_lag_hp) * 0.2;
        }

        // Body blocks track their parent before collision scan.
        self.tick_body_blocks();

        // `update_lt` runs immediately after each gameobject update, before
        // collision scanning. A single pass is equivalent for these inert
        // lifetime-bearing entities.
        self.pool.tick_lifetimes();

        // Collisions
        let col_events = update_colliders(&self.pool, &mut self.col_state);
        self.process_collisions(&col_events);

        // Source resolves map physics after collision callbacks.
        self.tick_physics();

        // Boss attack coroutines and animation run after physics.
        self.tick_boss_attacks();
        player::animate_player_objects(&mut self.pool, self.player_idx, &mut self.player_data);

        // Particles & trails
        self.particle_pool.update();

        // Consume input edges — same pattern as Blood Moon: set prev = held
        // after the frame, so catchup frames don't re-see the same edge.
        self.prev_held = self.held_bits;

        self.stamp = self.stamp.wrapping_add(1);
    }

    /// Source `_draw()` calls `camera_fx()` after all visible content.
    #[no_panic]
    fn tick_camera_fx_after_draw(&mut self) {
        let mut rng = self.rng;
        self.camera.tick_frame_end(&mut rng);
        self.rng = rng;
    }

    #[inline(never)]
    #[no_panic]
    fn tick_player(&mut self, buttons: Buttons) -> PlayerFrameEvents {
        let Some(player_idx) = self.player_idx else {
            return PlayerFrameEvents::default();
        };
        // Source `current_boss` starts at (64,0) and remains valid even in
        // rooms without a boss. Charged shots always use that target.
        let boss_target = Some(self.current_boss_pos);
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

    #[inline(never)]
    #[no_panic]
    fn apply_player_events(&mut self, ev: PlayerFrameEvents) {
        if let Some(sfx) = ev.sfx {
            self.pending_sfx = Some(sfx);
        }
        if ev.stop_music {
            self.pending_music = Some(-1);
        }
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
        if let Some((x, y)) = ev.trail_spawn_at
            && let Some(player_idx) = self.player_idx
            && let Some(e) = self.pool.get(player_idx)
        {
            self.trail_pool.from_to(e.spr, e.flip, x, y, x, y, 1, 3);
        }
        if let Some((fx, fy, tx, ty)) = ev.shot_fired
            && let Some(pools) = self.world.attack_pools
        {
            // `shoot_projectile(plr.x, plr.y, tx, ty, 8, 2, true)` --
            // speed 8, radius 2 (was hardcoded 4.0/3.0, matching neither).
            bosses::shoot_projectile(&mut self.pool, &pools, fx, fy, tx, ty, 8.0, 2.0, true);
            // `shoot_projectile` also emits its own five-particle launch
            // burst, overriding the helper's default color with 11.
            let mut rng = self.rng;
            self.particle_pool
                .burst_ex(&mut rng, fx, fy, 5, 7.0, 12.0, 0.6, 3.0, 0.9, 11, 25);
            self.rng = rng;
        }
        if let Some((color, time)) = ev.camera_flash {
            self.camera.flash(color as i32, time);
        }
        if ev.load_level {
            self.load_level = true;
        }
        if let Some(transition) = ev.room_transition {
            self.next_room = Some((
                self.world.room_tile_x + transition.dx,
                self.world.room_tile_y + transition.dy,
            ));
            self.next_entry = Some((transition.entry_x, transition.entry_y));
            self.load_level = true;
        }
        if let Some(respawn) = ev.respawn {
            self.next_room = Some((respawn.map_x as i32, respawn.map_y as i32));
            self.next_entry = Some((respawn.entry_x, respawn.entry_y));
            self.load_level = true;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn tick_attack_entities(&mut self) {
        let count = self.pool.next_index();
        for idx in 0..count {
            let kind = self.pool.get(idx).filter(|e| e.active).map(|e| e.kind);
            match kind {
                Some(EntityKind::CircleWarning { .. }) => {
                    bosses::tick_circle_warning(&mut self.pool, idx);
                }
                Some(EntityKind::FakeBoss { .. }) => {
                    if let Some(e) = self.pool.get_mut(idx) {
                        entity::tick_fake_boss(e);
                    }
                }
                _ => {}
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn tick_dynamic_attack_entities(&mut self) {
        let count = self.pool.next_index();
        for idx in 0..count {
            let kind = self.pool.get(idx).filter(|e| e.active).map(|e| e.kind);
            match kind {
                Some(EntityKind::Projectile(_)) => {
                    if let Some((x, y)) =
                        bosses::tick_projectile(&mut self.pool, idx, self.game_time as f32)
                    {
                        // Non-radial `projectile:die()` calls
                        // `standard_particle_burst` on screen exit.
                        let mut rng = self.rng;
                        self.particle_pool.burst(&mut rng, x, y, 8);
                        self.rng = rng;
                    }
                }
                Some(EntityKind::ArenaLaser(_)) => {
                    bosses::tick_arena_laser(&mut self.pool, idx);
                }
                Some(EntityKind::Sword(_)) => {
                    if let Some(positions) = bosses::tick_sword(&mut self.pool, idx) {
                        let mut rng = self.rng;
                        for (x, y) in positions {
                            self.particle_pool
                                .burst_ex(&mut rng, x, y, 1, 5.0, 7.0, 0.5, 2.0, 0.9, 8, 5);
                        }
                        self.rng = rng;
                    }
                }
                _ => {}
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn tick_boss_update(&mut self) {
        let mut boss = core::mem::replace(&mut self.boss, ActiveBoss::None);
        match &mut boss {
            ActiveBoss::Ape(ape) => {
                if let Some(ev) =
                    bosses::ape::tick_ape_position(&mut self.pool, ape, self.freeze_time)
                {
                    self.apply_boss_finish_events(ev);
                }
            }
            ActiveBoss::Wizard(wiz) => {
                if let Some(ev) =
                    bosses::wizard::wizard_finish(&mut self.pool, wiz, self.freeze_time)
                {
                    self.apply_boss_finish_events(ev);
                }
            }
            ActiveBoss::Sword(sb) => {
                if self.freeze_time <= 0
                    && self
                        .pool
                        .get(sb.boss_idx)
                        .is_some_and(|e| matches!(e.kind, EntityKind::Boss(bd) if bd.dying))
                {
                    self.load_level = true;
                    self.next_room = Some((112, 48));
                }
            }
            ActiveBoss::None => {}
        }
        self.boss = boss;
        self.sync_current_boss_pos();
    }

    #[inline(never)]
    #[no_panic]
    fn tick_boss_attacks(&mut self) {
        let player_pos = self.player_pos().unwrap_or((64.0, 64.0));
        let Some(pools) = self.world.attack_pools else {
            return;
        };

        // Temporarily take boss out to avoid borrow conflicts with pool/save/rng
        let mut boss = core::mem::replace(&mut self.boss, ActiveBoss::None);

        match &mut boss {
            ActiveBoss::None => {}
            ActiveBoss::Ape(ape) => {
                let ev = bosses::ape::tick_ape_boss(&mut self.pool, &pools, ape, player_pos);
                self.apply_ape_events(ev);
            }
            ActiveBoss::Wizard(wiz) => {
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
                // Unlike ape/wizard, the source's sword_boss never calls
                // `show_boss_finish_on_death` -- it transitions via a map
                // load instead, gated on `freeze_time` inside
                // `tick_sword_boss` itself.
                let mut rng = self.rng;
                let ev = bosses::sword::tick_sword_boss(
                    &mut self.pool,
                    &pools,
                    sb,
                    player_pos,
                    &mut rng,
                    self.freeze_time,
                );
                self.rng = rng;
                if ev.load_next_level {
                    self.load_level = true;
                    self.next_room = Some((112, 48));
                }
                self.apply_sword_events(ev);
            }
        }

        self.boss = boss;
        self.sync_current_boss_pos();
    }

    #[no_panic]
    fn sync_current_boss_pos(&mut self) {
        if let Some(idx) = self.boss.boss_idx()
            && let Some(e) = self.pool.get(idx)
        {
            self.current_boss_pos = (e.x, e.y);
        }
    }

    #[no_panic]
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

    #[no_panic]
    fn apply_wizard_events(&mut self, ev: bosses::wizard::WizardBossEvents) {
        if let Some(spec) = ev.particle_burst_ex {
            self.emit_particle_burst(spec);
        }
        self.apply_common_boss_events(
            ev.particle_burst,
            ev.particle_charge,
            ev.sfx,
            ev.camera_shake,
            ev.explosions,
        );
    }

    #[no_panic]
    fn apply_sword_events(&mut self, ev: bosses::sword::SwordBossEvents) {
        if let Some(spec) = ev.particle_burst_ex {
            self.emit_particle_burst(spec);
        }
        if let Some((bx, by, tx, ty, num)) = ev.trail
            && let ActiveBoss::Sword(sb) = &self.boss
        {
            let spr = self.pool.get(sb.boss_idx).map(|e| e.spr).unwrap_or(60);
            let flip = self.pool.get(sb.boss_idx).map(|e| e.flip).unwrap_or(false);
            self.trail_pool.from_to(spr, flip, bx, by, tx, ty, num, 10);
        }
        if !ev.particle_charges.is_empty() {
            let mut rng = self.rng;
            for (x, y, c) in ev.particle_charges {
                self.particle_pool.charge(&mut rng, x, y, c);
            }
            self.rng = rng;
        }
        self.apply_common_boss_events(
            ev.particle_burst,
            ev.particle_charge,
            ev.sfx,
            ev.camera_shake,
            ev.explosions,
        );
    }

    #[no_panic]
    fn emit_particle_burst(&mut self, spec: bosses::ParticleBurstSpec) {
        let mut rng = self.rng;
        self.particle_pool.burst_ex(
            &mut rng,
            spec.x,
            spec.y,
            spec.num,
            spec.min_speed,
            spec.max_speed,
            spec.drag,
            spec.radius,
            spec.radius_fade,
            spec.color,
            spec.lifetime,
        );
        self.rng = rng;
    }

    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    fn apply_common_boss_events(
        &mut self,
        particle_burst: Option<(f32, f32, u8)>,
        particle_charge: Option<(f32, f32, u8)>,
        sfx: Option<u8>,
        camera_shake: Option<(f32, bool)>,
        explosions: heapless::Vec<bosses::ExplosionEvents, { bosses::MAX_PENDING_EXPLOSIONS }>,
    ) {
        if let Some(sfx) = sfx {
            self.pending_sfx = Some(sfx);
        }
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
            let _ = c;
            self.particle_pool
                .burst_ex(&mut rng, x, y, 10, 15.0, 20.0, 0.6, 3.0, 0.9, 8, 20);
            self.camera.shake(exp_ev.camera_shake, false, false);
        }
        self.rng = rng;
    }

    #[no_panic]
    fn apply_boss_finish_events(&mut self, ev: bosses::BossFinishEvents) {
        if ev.stop_music {
            self.pending_music = Some(-1);
        }
        if let Some((color, time)) = ev.camera_flash {
            self.camera.flash(color as i32, time);
        }
        if let Some(mag) = ev.camera_shake {
            self.camera.shake(mag, false, false);
        }
        if let Some(bg_color) = ev.bg_color {
            self.bg_color = bg_color;
        }
    }

    #[no_panic]
    fn apply_boss_hit_and_death(
        &mut self,
        hit_ev: bosses::BossHitEvents,
        death_ev: Option<bosses::BossDeathEvents>,
    ) {
        let mut rng = self.rng;
        if let Some((x, y, c)) = hit_ev.particle_burst {
            let _ = c;
            self.particle_pool
                .burst_ex(&mut rng, x, y, 5, 8.0, 10.0, 0.6, 3.0, 0.9, 11, 10);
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
        if hit_ev.died
            && let Some(ref mut pd) = self.player_data
        {
            pd.iframes = 120;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn tick_body_blocks(&mut self) {
        let count = self.pool.next_index();
        for idx in 0..count {
            let is_bb = self
                .pool
                .get(idx)
                .is_some_and(|e| e.active && matches!(e.kind, EntityKind::BodyBlock { .. }));
            if is_bb {
                entity::update_body_block(&mut self.pool, idx);
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn tick_physics(&mut self) {
        let live_map = self.world.live_map();
        let rtx = self.world.room_tile_x;
        let rty = self.world.room_tile_y;
        let count = self.pool.next_index();
        for idx in 0..count {
            if let Some(e) = self.pool.get_mut(idx)
                && e.active
            {
                update_physics(live_map, rtx, rty, e);
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn process_collisions(
        &mut self,
        events: &heapless::Vec<CollisionEvent, { entity::MAX_COLLISION_EVENTS }>,
    ) {
        for &ev in events {
            // Only react on Enter or Overlapping (not Exit)
            if ev.kind == CollisionEventKind::Exit {
                continue;
            }
            let tester_layer = self
                .pool
                .get(ev.tester)
                .and_then(|e| e.collider)
                .map(|c| c.layer);
            let other_layer = self
                .pool
                .get(ev.other)
                .and_then(|e| e.collider)
                .map(|c| c.layer);

            match (tester_layer, other_layer) {
                // Boss hit by slash/projectile
                (Some(layer::BOSS), Some(layer::SLASH)) if ev.kind == CollisionEventKind::Enter => {
                    self.handle_boss_hit(ev.tester, ev.other);
                }
                // Player hit by enemy attack (Enter only: one damage event per touch)
                (Some(layer::PLAYER), Some(layer::ENEMY_ATTACK))
                    if ev.kind == CollisionEventKind::Enter =>
                {
                    self.handle_player_hit(ev.tester, ev.other);
                }
                // Player pushed by body block (every overlapping frame)
                (Some(layer::PLAYER), Some(layer::BODY_BLOCK)) => {
                    self.handle_body_block_push(ev.tester, ev.other);
                }
                // Checkpoint or NPC touched by player (Enter only)
                (Some(layer::SLASH), Some(layer::PLAYER))
                    if ev.kind == CollisionEventKind::Enter =>
                {
                    self.handle_slash_layer_enter(ev.tester, ev.other);
                }
                _ => {}
            }
        }
    }

    #[no_panic]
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

    #[no_panic]
    fn handle_player_hit(&mut self, _player_idx: EntityIdx, _other_idx: EntityIdx) {
        let ev = {
            let Some(ref mut pd) = self.player_data else {
                return;
            };
            if pd.dying || pd.dash_time > 0 || pd.iframes > 0 {
                return;
            }
            player::player_hit(pd, &mut self.save, self.difficulty)
        };
        self.apply_player_events(ev);
    }

    #[no_panic]
    fn handle_body_block_push(&mut self, player_idx: EntityIdx, block_idx: EntityIdx) {
        let block_info = self.pool.get(block_idx).map(|e| {
            let r = e.collider.map(|c| c.radius).unwrap_or(4.0);
            (e.x, e.y, r)
        });
        let Some((block_x, block_y, block_r)) = block_info else {
            return;
        };
        let dash_time = self.player_data.as_ref().map_or(0, |pd| pd.dash_time);
        let player_r = self
            .pool
            .get(player_idx)
            .and_then(|e| e.collider.map(|c| c.radius))
            .unwrap_or(3.0);
        if let Some(e) = self.pool.get_mut(player_idx) {
            player::resolve_body_block_push(e, dash_time, block_x, block_y, block_r, player_r);
        }
    }

    #[no_panic]
    fn handle_slash_layer_enter(&mut self, tester_idx: EntityIdx, _player_idx: EntityIdx) {
        let kind = self.pool.get(tester_idx).map(|e| e.kind);
        match kind {
            Some(EntityKind::Checkpoint) => {
                let (x, y) = self
                    .pool
                    .get(tester_idx)
                    .map(|e| (e.x, e.y))
                    .unwrap_or((64.0, 64.0));
                let rtx = self.world.room_tile_x as i16;
                let rty = self.world.room_tile_y as i16;
                let ev =
                    player::checkpoint_touched(&mut self.save, &mut self.camera, rtx, rty, x, y);
                self.apply_player_events(ev);
            }
            Some(EntityKind::Npc { saw_text: false }) => {
                let (x, y) = self
                    .pool
                    .get(tester_idx)
                    .map(|e| (e.x, e.y))
                    .unwrap_or((0.0, 0.0));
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

    #[no_panic]
    fn player_pos(&self) -> Option<(f32, f32)> {
        let idx = self.player_idx?;
        self.pool.get(idx).map(|e| (e.x, e.y))
    }

    /// `local lag_hp = obj.current_hp` — `healthbar()`'s own local, set
    /// once at creation time (`create_boss` calls `healthbar(boss, ...)`
    /// right after setting `boss.current_hp`), so the green underlay
    /// always starts exactly at the boss's current HP with no fill-up
    /// animation. Must be called right after `self.boss` is assigned a
    /// freshly spawned boss.
    #[no_panic]
    fn reset_boss_lag_hp(&mut self) {
        if let Some((hp, _, _)) = self.boss_hp_fraction() {
            self.boss_lag_hp = hp;
        }
    }

    #[no_panic]
    fn boss_hp_fraction(&self) -> Option<(f32, f32, &'static str)> {
        let idx = self.boss.boss_idx()?;
        let e = self.pool.get(idx)?;
        let EntityKind::Boss(bd) = e.kind else {
            return None;
        };
        Some((bd.current_hp, bd.max_hp, bd.name))
    }

    // ── Draw ────────────────────────────────────────────────────────

    #[no_panic]
    pub fn draw_game(&self, screen: &mut impl Pico8) {
        // `main.lua`'s top-level `palt(15, true); palt(0, false)` --
        // color 15 (the tan/peach every sprite in this cart is drawn
        // against) is the *real* transparent color here, not PICO-8's
        // default color 0 -- and color 0 (black, used for outlines/
        // details) is explicitly made opaque, overriding that default.
        // Never wired in before; every sprite drew its color-15
        // background solid and dropped its black outline pixels as a
        // result. Set every frame (matching this platform's own
        // `blood_moon`/`just_one_boss` precedent for `palt()`) rather
        // than assuming it "sticks" from a one-time init call.
        screen.palt(15, true);
        screen.palt(0, false);

        let cx = self.camera.shake_x as i32;
        let cy = self.camera.shake_y as i32;
        let sx = self.camera.shake_x;
        let sy = self.camera.shake_y;

        // Clear to black
        screen.rectfill(0, 0, 127, 127, 0);

        // Draw mutated live map. Source removes trigger/decor tiles during
        // room setup; raw cart map would leave those pixels behind.
        screen.camera(cx, cy);
        let map_x = self.world.room_tile_x;
        let map_y = self.world.room_tile_y;
        let (visible_y0, visible_y1) = screen.visible_y_range();
        for y in 0..16 {
            let tile_y = y * 8 - cy;
            if tile_y + 8 <= visible_y0 || tile_y >= visible_y1 {
                continue;
            }
            for x in 0..16 {
                let tile = self.world.mget(map_x + x, map_y + y);
                if tile != 0 {
                    screen.spr(tile as i32, x * 8, y * 8, 1, 1, false, false);
                }
            }
        }
        screen.camera(0, 0);

        // Solid bg override (boss death fade)
        if self.bg_color >= 0 {
            screen.rectfill(0, 0, 127, 127, self.bg_color);
        }

        // Shadows (drawn before entities so they appear underneath)
        self.draw_all_shadows(screen, sx, sy);

        // Trail objects are created before room gameobjects in the source,
        // so they render behind entities.
        self.trail_pool.draw(screen, sx, sy);

        // Entities
        self.pool.draw_all(screen, sx, sy, self.game_time as f32);
        self.pool
            .draw_slashes(screen, sx, sy, self.game_time as f32);

        // Particles
        self.particle_pool.draw(screen, sx, sy);

        // Boss/player healthbars -- `healthbar()`'s own draw condition
        // includes `not title_screen`, so both are suppressed here too.
        if !self.title_screen {
            let player_dying = self.player_data.as_ref().is_some_and(|pd| pd.dying)
                || self.cutscene.as_ref().is_some_and(|cs| cs.freezes_player);
            if !player_dying
                && self.bg_color == -1
                && let Some((hp, max_hp, name)) = self.boss_hp_fraction()
                && hp > 0.0
            {
                self.draw_boss_healthbar(screen, hp, max_hp, name);
            }
            self.draw_player_healthbar(screen);
        }

        // Tutorial instructions in the starting room (map_x==0, map_y==48,
        // and not title_screen -- matches `_draw()`'s own condition).
        // Source prefixes with `\^o0ff` (outlined) same as every other text
        // draw here -- see `cutscenes::print_outlined`'s own doc comment.
        if self.world.room_tile_x == 0 && self.world.room_tile_y == 48 && !self.title_screen {
            cutscenes::print_outlined(
                screen,
                "                  tap x-slash\n                  hold x-shoot\n                  requires ammo\ntap z-dash\nhold z-heal",
                4,
                24,
                7,
                0,
            );
        }

        // Title screen text ("fissure blade / by abhi sundu / press x to
        // begin"), drawn over the (0,48) room's background -- matches
        // `main_draw()`'s own `if title_screen then print(...) end`
        // (also `\^o0ff`-outlined in source).
        if self.title_screen {
            cutscenes::print_outlined(
                screen,
                " \n\n         fissure blade         \n\n\n\n\n\n\n         by abhi sundu         \n        press x to begin        ",
                0,
                34,
                7,
                0,
            );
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

        self.draw_pause_menu(screen);
    }

    #[no_panic]
    fn draw_pause_menu(&self, screen: &mut impl Pico8) {
        if self.pause_menu == PauseMenu::Closed {
            return;
        }

        screen.rectfill(12, 22, 115, 105, 0);
        screen.rect(12, 22, 115, 105, 7);
        cutscenes::print_outlined(screen, "paused", 48, 30, 7, 0);

        let resume_col = if self.pause_menu == PauseMenu::Resume {
            10
        } else {
            7
        };
        let difficulty_col = if self.pause_menu == PauseMenu::Difficulty {
            10
        } else {
            7
        };
        cutscenes::print_outlined(screen, "resume", 36, 54, resume_col, 0);
        let difficulty = match self.difficulty {
            Difficulty::Normal => "difficulty: normal",
            Difficulty::Easy => "difficulty: easy",
        };
        cutscenes::print_outlined(screen, difficulty, 24, 70, difficulty_col, 0);
        cutscenes::print_outlined(screen, "start/back: close", 24, 92, 6, 0);
    }

    #[no_panic]
    fn draw_boss_healthbar(&self, screen: &mut impl Pico8, hp: f32, max_hp: f32, name: &str) {
        // `healthbar(boss, 4, 120, 120, 4, name)` — matches source exactly.
        const X: i32 = 4; // left edge of bar (source x=4)
        const Y: i32 = 120; // vertical centre of bar (source y=120)
        const W: i32 = 120; // bar width
        const H: i32 = 4; // bar height (±2 from centre)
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
        // Boss name: `print("\^o0ff "..name, -4, -9)` → screen (0, 111),
        // outlined same as every other text draw here.
        if !name.is_empty() {
            cutscenes::print_outlined(screen, name, 4, 111, 7, 0);
        }
    }

    #[no_panic]
    fn draw_all_shadows(&self, screen: &mut impl Pico8, cam_shake_x: f32, cam_shake_y: f32) {
        use crate::pico8::math::p8_flr_i;
        // Player shadow: `create_shadow(plr, 5, 2, 0, 4)` →
        // `ovalfill(x-2.5, y+3, x+2.5, y+5, 0)`.
        if let Some(idx) = self.player_idx
            && let Some(e) = self.pool.get(idx)
            && e.active
        {
            let x = e.x - cam_shake_x;
            let y = e.y - cam_shake_y;
            screen.ovalfill(
                p8_flr_i(x - 2.5),
                p8_flr_i(y + 3.0),
                p8_flr_i(x + 2.5),
                p8_flr_i(y + 5.0),
                0,
            );
        }
        // Boss shadows. Mechanist uses same shadow in both sword-boss forms.
        if let Some(idx) = self.boss.boss_idx()
            && let Some(e) = self.pool.get(idx)
            && e.active
        {
            let bx = e.x - cam_shake_x;
            let by = e.y - cam_shake_y;
            match &self.boss {
                // `create_shadow(boss, 14, 5, 0, 6)` →
                // `ovalfill(bx-7, by+3, bx+7, by+8, 0)`
                ActiveBoss::Ape(_) => {
                    screen.ovalfill(
                        p8_flr_i(bx - 7.0),
                        p8_flr_i(by + 3.5),
                        p8_flr_i(bx + 7.0),
                        p8_flr_i(by + 8.5),
                        0,
                    );
                }
                // `create_shadow(boss, 13, 4, 0, 7)` →
                // `ovalfill(bx-6, by+5, bx+6, by+9, 0)`
                ActiveBoss::Wizard(_) => {
                    screen.ovalfill(
                        p8_flr_i(bx - 6.5),
                        p8_flr_i(by + 5.0),
                        p8_flr_i(bx + 6.5),
                        p8_flr_i(by + 9.0),
                        0,
                    );
                }
                // `create_shadow(boss, 6, 3, 0, 4)` — both final forms.
                ActiveBoss::Sword(_) => {
                    screen.ovalfill(
                        p8_flr_i(bx - 3.0),
                        p8_flr_i(by + 2.5),
                        p8_flr_i(bx + 3.0),
                        p8_flr_i(by + 5.5),
                        0,
                    );
                }
                ActiveBoss::None => {}
            }
        }
        for (_, e) in self.pool.iter_active() {
            if matches!(e.kind, EntityKind::FakeBoss { .. }) {
                let bx = e.x - cam_shake_x;
                let by = e.y - cam_shake_y;
                screen.ovalfill(
                    p8_flr_i(bx - 3.0),
                    p8_flr_i(by + 2.5),
                    p8_flr_i(bx + 3.0),
                    p8_flr_i(by + 5.5),
                    0,
                );
            }
        }
    }

    #[no_panic]
    fn draw_player_healthbar(&self, screen: &mut impl Pico8) {
        let Some(player_idx) = self.player_idx else {
            return;
        };
        let Some(ref pd) = self.player_data else {
            return;
        };
        let Some(_e) = self.pool.get(player_idx) else {
            return;
        };
        // `healthbar(plr_stats, 4, 4, 2*max_hp, 1)` — not drawn while dying
        // or during a bg_color override (death fade / boss death).
        if pd.dying
            || self.bg_color >= 0
            || self.cutscene.as_ref().is_some_and(|cs| cs.freezes_player)
        {
            return;
        }
        let hp = self.save.current_hp.max(0) as i32;
        let max_hp = self.save.max_hp as i32;
        const X: i32 = 4;
        const Y: i32 = 4;
        let width = 2 * max_hp;
        // Black border, then the green lag underlay
        // (`rectfill(0,-h/2,w*(lag_hp/max),h/2,10)`), then the red hp fill
        // on top (`rectfill(0,-h/2,w*(hp/max),h/2,8)`) — same shared
        // `healthbar()` the boss bar uses, see `player_lag_hp`'s own doc
        // comment.
        screen.rectfill(X - 1, Y - 1, X + width + 1, Y + 1, 0);
        let lag_w =
            ((self.player_lag_hp / max_hp as f32 * width as f32).max(0.0) as i32).min(width);
        if lag_w > 0 {
            screen.rectfill(X, Y, X + lag_w, Y, 10);
        }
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
            let spr = if (k as u8) < self.save.num_heals {
                42
            } else {
                43
            };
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
    /// Initialize in host-owned storage, avoiding a full game temporary.
    ///
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init_session(destination: *mut Self, save: &FissureBladeSaveData) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).pico8).write(Pico8State::new());
            FissureBladeGame::init(core::ptr::addr_of_mut!((*destination).game), *save);
            let game_save = (*destination).game.save;
            core::ptr::addr_of_mut!((*destination).last_saved).write(game_save);
            core::ptr::addr_of_mut!((*destination).next_tick_ms).write(None);
        }
    }

    #[no_panic]
    pub fn new(save: &FissureBladeSaveData) -> Self {
        let game = FissureBladeGame::new(*save);
        Self {
            pico8: Pico8State::new(),
            // Source has no cartdata/dget/dset persistence. Start dirty
            // tracking from fresh runtime state so launch does not write
            // reset defaults back into host storage.
            last_saved: game.save,
            game,
            next_tick_ms: None,
        }
    }

    /// Drains the save if it's changed since the last drain.
    #[no_panic]
    pub fn take_pending_save(&mut self) -> Option<FissureBladeSaveData> {
        if self.game.save != self.last_saved {
            self.last_saved = self.game.save;
            Some(self.game.save)
        } else {
            None
        }
    }

    #[no_panic]
    pub fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        // Title screen has no animation. Keep render gate closed while it
        // waits for input; input handler still forces repaint on dismissal.
        if self.game.title_screen {
            0
        } else {
            let menu = match self.game.pause_menu {
                PauseMenu::Closed => 0,
                PauseMenu::Resume => 1,
                PauseMenu::Difficulty => 2,
            };
            (self.game.stamp as u64) << 2 | menu
        }
    }

    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.game.stamp
    }

    /// PICO-8 layout: 0=left, 1=right, 2=up, 3=down, 4=❎/"Z" (dash/heal),
    /// 5=🅾️/"X" (slash/shoot) — matches the in-game tutorial text
    /// ("tap x-slash", "tap z-dash") and `player.lua`'s own
    /// `get_btn_pressed(4)`/`get_btn_pressed(5)` usage exactly.
    #[no_panic]
    fn controls_to_bits(c: &GameControls) -> u8 {
        c.raw.pico8_bits()
    }

    #[no_panic]
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        let mut mapped = *c;
        mapped.raw = c.raw_for_menu(self.game.title_screen);
        let bits = Self::controls_to_bits(&mapped);

        if self.game.pause_menu != PauseMenu::Closed {
            self.game.prev_held = self.game.held_bits;
            self.game.held_bits = bits;

            if c.pause_pressed() || c.cancel_pressed() {
                self.game.pause_menu = PauseMenu::Closed;
                return UpdateOutput {
                    redraw: true,
                    request: HostRequest::None,
                };
            }
            if c.up == ButtonAction::Pressed
                || c.down == ButtonAction::Pressed
                || c.encoder == EncoderAction::CounterClockwiseDetent
                || c.encoder == EncoderAction::ClockwiseDetent
            {
                self.game.pause_menu = match self.game.pause_menu {
                    PauseMenu::Resume => PauseMenu::Difficulty,
                    PauseMenu::Difficulty => PauseMenu::Resume,
                    PauseMenu::Closed => PauseMenu::Closed,
                };
            } else if c.confirm_pressed() {
                match self.game.pause_menu {
                    PauseMenu::Resume => self.game.pause_menu = PauseMenu::Closed,
                    PauseMenu::Difficulty => {
                        self.game.difficulty = match self.game.difficulty {
                            Difficulty::Normal => Difficulty::Easy,
                            Difficulty::Easy => Difficulty::Normal,
                        };
                    }
                    PauseMenu::Closed => {}
                }
            }
            return UpdateOutput {
                redraw: true,
                request: HostRequest::None,
            };
        }

        if c.cancel_pressed() {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        self.game.prev_held = self.game.held_bits;
        self.game.held_bits = bits;
        if c.pause_pressed() && !self.game.title_screen {
            self.game.pause_menu = PauseMenu::Resume;
            return UpdateOutput {
                redraw: true,
                request: HostRequest::None,
            };
        }
        UpdateOutput {
            redraw: false,
            request: HostRequest::None,
        }
    }

    /// `main.lua` defines plain `_update()`, not `_update60()`, so this
    /// runs at PICO-8's default 30 Hz — matches Celeste/PicoZelda's own
    /// `FRAME_MS`, not Blood Moon's 60 Hz (that cart explicitly overrides
    /// the rate; this one doesn't).
    #[inline(never)]
    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 33;

        let (frames, deadline) =
            crate::frame_clock::due_frames(self.next_tick_ms, now_ms, FRAME_MS);
        for _ in 0..frames {
            self.game.tick_frame();
        }
        self.next_tick_ms = Some(deadline);
        HostRequest::None
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        self.game
            .take_music()
            .map(GameAudioEvent::FissureBladeMusic)
            .or_else(|| self.game.take_sfx().map(GameAudioEvent::FissureBladeSfx))
    }

    #[no_panic]
    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        {
            let mut screen = Pico8Screen::with_target(&mut self.pico8, target)
                .with_gfx(data::GFX_DATA)
                .with_raw_cart_gfx()
                .with_map(
                    data::TILEMAP_DATA,
                    data::TILE_FLAGS,
                    data::MAP_W as i32,
                    data::MAP_H as i32,
                );
            self.game.draw_game(&mut screen);
        }
        self.game.tick_camera_fx_after_draw();
    }
}

impl Default for FissureBladeLive {
    #[no_panic]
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
    fn start_opens_pause_and_paused_game_does_not_tick() {
        let mut live = FissureBladeLive::default();
        live.game.tick_frame();
        live.game.title_screen = false;

        let mut c = GameControls::default();
        c.start = ButtonAction::Pressed;
        assert!(live.handle_input(&c).redraw);
        assert_eq!(live.game.pause_menu, PauseMenu::Resume);

        let stamp = live.game.stamp;
        live.game.tick_frame();
        assert_eq!(live.game.stamp, stamp);

        c = GameControls::default();
        c.start = ButtonAction::Pressed;
        assert!(live.handle_input(&c).redraw);
        assert_eq!(live.game.pause_menu, PauseMenu::Closed);
    }

    #[test]
    fn pause_menu_toggles_difficulty_without_persisting_it() {
        let mut live = FissureBladeLive::default();
        live.game.title_screen = false;

        let mut c = GameControls::default();
        c.start = ButtonAction::Pressed;
        live.handle_input(&c);
        c = GameControls::default();
        c.down = ButtonAction::Pressed;
        live.handle_input(&c);
        c = GameControls::default();
        c.center = ButtonAction::Pressed;
        live.handle_input(&c);

        assert_eq!(live.game.difficulty, Difficulty::Easy);
        assert_eq!(live.game.pause_menu, PauseMenu::Difficulty);
        assert!(live.take_pending_save().is_none());
    }

    #[test]
    fn ending_cutscene_restarts_cart_after_final_line() {
        let mut game = FissureBladeGame::new(FissureBladeSaveData::new_game());
        game.title_screen = false;
        game.load_level = false;
        game.start_cutscene(
            [(6.0, 40.0), (6.0, 40.0)],
            [7, 14],
            &ENDING_LINES,
            true,
            Some(CutsceneAction::RestartGame),
        );

        for _ in 0..5_000 {
            game.tick_frame();
            if game.title_screen {
                break;
            }
        }

        assert!(
            game.title_screen,
            "ending must perform source run() restart: cutscene={}, stamp={}",
            game.cutscene.is_some(),
            game.stamp
        );
        assert!(game.cutscene.is_none());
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

    #[test]
    fn fresh_save_starts_on_title_screen_in_the_real_starting_room() {
        // `checkpoint_map_x/y` defaulting to (0, 0) is a "never
        // checkpointed" sentinel, not a real room -- room (0,0) has no
        // checkpoint tile in it at all. The source's own `maps.lua`
        // unconditionally sets `map_x, map_y = 0, 48`; that's the real
        // starting room, independent of any checkpoint state.
        let game = FissureBladeGame::new(FissureBladeSaveData::new_game());
        assert!(game.title_screen);
        assert_eq!((game.world.room_tile_x, game.world.room_tile_y), (0, 48));
    }

    #[test]
    fn persisted_save_still_starts_a_new_source_run() {
        let mut save = FissureBladeSaveData::new_game();
        save.checkpoint_x = 40;
        save.checkpoint_y = 40;
        save.checkpoint_map_x = 32;
        save.checkpoint_map_y = 16;
        let game = FissureBladeGame::new(save);
        assert!(game.title_screen);
        assert_eq!((game.world.room_tile_x, game.world.room_tile_y), (0, 48));
    }

    #[test]
    fn title_screen_blocks_gameplay_ticking_until_dismissed() {
        let mut live = FissureBladeLive::default();
        assert!(live.game.title_screen);
        live.game.tick_frame(); // initial source load_level branch
        let before = live.game.player_pos();

        // Hold "left" -- must not move the player while still on the title screen.
        live.game.held_bits = 1 << 0;
        for _ in 0..9 {
            live.game.tick_frame();
        }
        assert!(live.game.title_screen, "must still be on the title screen");
        assert_eq!(
            live.game.player_pos(),
            before,
            "player must not move pre-dismiss"
        );

        // Press "b" (bit 5, shoot/heal) -- dismisses the title screen,
        // matching the source's `get_btn_pressed(5)`.
        live.game.held_bits = 1 << 5;
        live.game.tick_frame();
        assert!(!live.game.title_screen, "must dismiss on button 5");
    }

    #[test]
    fn active_warning_entities_grow_during_game_tick() {
        let mut game = FissureBladeGame::new(FissureBladeSaveData::new_game());
        game.tick_frame(); // source's initial load_level branch
        let pools = game.world.attack_pools.unwrap();
        let idx = bosses::activate_circle_warning(&mut game.pool, &pools, 40.0, 40.0, 32.0, 30);
        game.tick_attack_entities();
        let EntityKind::CircleWarning { r, .. } = game.pool.get(idx).unwrap().kind else {
            panic!("warning pool slot changed kind");
        };
        assert_eq!(r, 5.0);
    }
}

impl crate::plugin::GamePlugin for FissureBladeLive {
    // In-place entry chain uses 156 B in audited release graph.
    // Resident pools never become constructor temporaries.
    const SESSION_ENTRY_STACK_BYTES: usize = 8 * 1024;
    const DISPLAY_NAME: &'static str = "Fissure Blade";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"FISSURE BLADE",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = ();
    type Save = FissureBladeSaveData;

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let _ = ctx;
        FissureBladeLive::new(&data.save)
    }

    #[no_panic]
    unsafe fn init_session(
        destination: *mut Self,
        _ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) {
        unsafe { FissureBladeLive::init_session(destination, &data.save) };
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = FissureBladeLive::handle_input(self, c);
        if let Some(save) = FissureBladeLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        let req = match out.request {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let req = FissureBladeLive::tick(self, now_ms);
        if let Some(save) = FissureBladeLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        match req {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        FissureBladeLive::take_audio_event(self)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        FissureBladeLive::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        FissureBladeLive::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        FissureBladeLive::stamp(self)
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    #[no_panic]
    fn draw_raw(
        &mut self,
        buf: crate::plugin::StripBuf<'_>,
        _data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let target = crate::pico8::renderer::strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        );
        self.draw(target);
        true
    }
}
