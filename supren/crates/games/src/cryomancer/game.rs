/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cryomancer gameplay state. Coordinates and tile ids follow cart source.

use heapless::Vec;
use supren_no_panic::no_panic;

use super::{LEVEL_COUNT, LEVELS, LevelDescriptor, data};

pub const GRID_W: usize = 14;
pub const GRID_H: usize = 14;
pub const GRID_LEN: usize = GRID_W * GRID_H;
pub const MAX_UNDO: usize = 800;
/// Shared pool of pre-edit cell values backing every undo entry. Sized well
/// past the real average (a couple of cells per action) rather than the
/// per-action worst case, which is what a fixed inline array would cost.
pub const UNDO_CELL_LOG: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Title,
    Select,
    Playing,
    Event,
    Achievements,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerState {
    Start,
    Idle,
    Moving,
    Magic,
    Kick,
    Miss,
    Falling,
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyType {
    Bon,
    Eye,
    Bili,
    Boss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyState {
    Fixed,
    Moving,
    Turn,
    Dead,
}

#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub x: i8,
    pub y: i8,
    px: i16,
    py: i16,
    pub dx: i8,
    pub dy: i8,
    pub kind: EnemyType,
    pub state: EnemyState,
    pub wait: u8,
}

impl Enemy {
    const EMPTY: Self = Self {
        x: 0,
        y: 0,
        px: 0,
        py: 0,
        dx: 0,
        dy: 0,
        kind: EnemyType::Bon,
        state: EnemyState::Dead,
        wait: 0,
    };
}

#[derive(Clone, Copy)]
struct UndoCell {
    index: u8,
    tile: u8,
}

/// One undoable action. Map edits are not stored inline: each entry owns the
/// slice `undo_cells[cell_start..]` up to the next entry's start, which for
/// the newest entry means "to the end of the log". Deferred edits (a kicked
/// block landing several frames later) therefore append naturally.
#[derive(Clone, Copy)]
struct UndoEntry {
    cell_start: u16,
    player_x: i8,
    player_y: i8,
    facing: u8,
}

#[derive(Clone, Copy)]
struct Particle {
    x: i16,
    y: i16,
    dx: i16,
    dy: i16,
    radius: u8,
    life: u8,
    color: u8,
    active: bool,
}

impl Particle {
    const EMPTY: Self = Self {
        x: 0,
        y: 0,
        dx: 0,
        dy: 0,
        radius: 0,
        life: 0,
        color: 0,
        active: false,
    };
}

pub struct CryomancerGame {
    pub mode: GameMode,
    pub level: usize,
    pub level_max: usize,
    pub frame: u32,
    pub quake: u8,
    pub level_actions: u16,
    pub player_x: i8,
    pub player_y: i8,
    player_px: i16,
    player_py: i16,
    player_target_px: i16,
    player_target_py: i16,
    player_target_x: i8,
    player_target_y: i8,
    player_move_active: bool,
    player_move_sub: i16,
    player_frame: u8,
    pub facing: u8,
    pub player_state: PlayerState,
    pub player_wait: u8,
    pub player_down: bool,
    pub magic_ready: bool,
    pub level_undoable: bool,
    pub level_complete: bool,
    pub new_best: bool,
    level_saved: bool,
    pub game_pose: bool,
    pub map: [u8; GRID_LEN],
    initial_map: [u8; GRID_LEN],
    pub enemies: [Enemy; 8],
    pub enemy_count: usize,
    pub enemy_alive: usize,
    pub object_state: ObjectState,
    pub object_x: i8,
    pub object_y: i8,
    pub object_dx: i8,
    pub object_dy: i8,
    object_px: i16,
    object_py: i16,
    object_src_px: i16,
    object_src_py: i16,
    pub object_is_ice: bool,
    pub object_timer: u8,
    pub boss_life: u8,
    pub boss_wait: u8,
    pub boss_timer: u16,
    pub boss_attack_x: i8,
    pub boss_attack_y: i8,
    pub stamp: u32,
    animated_frame: u32,
    animate_this_draw: bool,
    buttons: u8,
    prev_buttons: u8,
    undo: Vec<UndoEntry, MAX_UNDO>,
    undo_cells: Vec<UndoCell, UNDO_CELL_LOG>,
    undo_recording: bool,
    undo_pending: bool,
    miss_particles: [Particle; 16],
    steam_particles: [Particle; 8],
    snow_particles: [Particle; 34],
    rng: u32,
    pending_sfx: Vec<u8, 8>,
    pending_music: Vec<(i16, i16, i16), 4>,
    long_shot: bool,
    ball_offscreen: bool,
    achievement_flags: [bool; 5],
    total_actions: u16,
    completed: [bool; LEVEL_COUNT],
    best_actions: [u16; LEVEL_COUNT],
    popup_id: u8,
    popup_timer: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectState {
    Hidden,
    Moving,
    Falling,
    Steam,
}

impl CryomancerGame {
    /// The current level's descriptor (level 1 if `level` is out of range).
    #[no_panic]
    fn descriptor(&self) -> LevelDescriptor {
        LEVELS
            .get(self.level.wrapping_sub(1))
            .copied()
            .unwrap_or(LEVELS[0])
    }

    /// Whether 1-based `level` has been completed.
    #[no_panic]
    fn level_completed(&self, level: usize) -> bool {
        self.completed
            .get(level.wrapping_sub(1))
            .is_some_and(|&done| done)
    }

    /// Best action count for 1-based `level` (0 when none recorded).
    #[no_panic]
    fn best(&self, level: usize) -> u16 {
        self.best_actions
            .get(level.wrapping_sub(1))
            .copied()
            .unwrap_or(0)
    }

    #[no_panic]
    fn live_enemies(&self) -> &[Enemy] {
        self.enemies.get(..self.enemy_count).unwrap_or_default()
    }

    #[no_panic]
    fn live_enemies_mut(&mut self) -> &mut [Enemy] {
        self.enemies.get_mut(..self.enemy_count).unwrap_or_default()
    }

    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[inline(never)]
    #[no_panic]
    pub unsafe fn init_in_place(destination: *mut Self, save: &super::CryomancerSaveData) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).mode).write(GameMode::Title);
            core::ptr::addr_of_mut!((*destination).level).write(1);
            core::ptr::addr_of_mut!((*destination).level_max).write(save.level_max());
            core::ptr::addr_of_mut!((*destination).frame).write(0);
            core::ptr::addr_of_mut!((*destination).quake).write(0);
            core::ptr::addr_of_mut!((*destination).level_actions).write(0);
            for field in [
                core::ptr::addr_of_mut!((*destination).player_x),
                core::ptr::addr_of_mut!((*destination).player_y),
                core::ptr::addr_of_mut!((*destination).player_target_x),
                core::ptr::addr_of_mut!((*destination).player_target_y),
            ] {
                field.write(0);
            }
            for field in [
                core::ptr::addr_of_mut!((*destination).player_px),
                core::ptr::addr_of_mut!((*destination).player_py),
                core::ptr::addr_of_mut!((*destination).player_target_px),
                core::ptr::addr_of_mut!((*destination).player_target_py),
                core::ptr::addr_of_mut!((*destination).player_move_sub),
            ] {
                field.write(0);
            }
            core::ptr::addr_of_mut!((*destination).player_move_active).write(false);
            core::ptr::addr_of_mut!((*destination).player_frame).write(0);
            core::ptr::addr_of_mut!((*destination).facing).write(2);
            core::ptr::addr_of_mut!((*destination).player_state).write(PlayerState::Start);
            core::ptr::addr_of_mut!((*destination).player_wait).write(0);
            core::ptr::addr_of_mut!((*destination).player_down).write(false);
            core::ptr::addr_of_mut!((*destination).magic_ready).write(false);
            core::ptr::addr_of_mut!((*destination).level_undoable).write(true);
            core::ptr::addr_of_mut!((*destination).level_complete).write(false);
            core::ptr::addr_of_mut!((*destination).new_best).write(false);
            core::ptr::addr_of_mut!((*destination).level_saved).write(false);
            core::ptr::addr_of_mut!((*destination).game_pose).write(false);
            for i in 0..GRID_LEN {
                core::ptr::addr_of_mut!((*destination).map[i]).write(0);
                core::ptr::addr_of_mut!((*destination).initial_map[i]).write(0);
            }
            for i in 0..8 {
                core::ptr::addr_of_mut!((*destination).enemies[i]).write(Enemy::EMPTY);
            }
            core::ptr::addr_of_mut!((*destination).enemy_count).write(0);
            core::ptr::addr_of_mut!((*destination).enemy_alive).write(0);
            core::ptr::addr_of_mut!((*destination).object_state).write(ObjectState::Hidden);
            core::ptr::addr_of_mut!((*destination).object_x).write(0);
            core::ptr::addr_of_mut!((*destination).object_y).write(0);
            core::ptr::addr_of_mut!((*destination).object_dx).write(0);
            core::ptr::addr_of_mut!((*destination).object_dy).write(0);
            for field in [
                core::ptr::addr_of_mut!((*destination).object_px),
                core::ptr::addr_of_mut!((*destination).object_py),
                core::ptr::addr_of_mut!((*destination).object_src_px),
                core::ptr::addr_of_mut!((*destination).object_src_py),
            ] {
                field.write(0);
            }
            core::ptr::addr_of_mut!((*destination).object_is_ice).write(true);
            core::ptr::addr_of_mut!((*destination).object_timer).write(0);
            core::ptr::addr_of_mut!((*destination).boss_life).write(3);
            core::ptr::addr_of_mut!((*destination).boss_wait).write(0);
            core::ptr::addr_of_mut!((*destination).boss_timer).write(180);
            core::ptr::addr_of_mut!((*destination).boss_attack_x).write(0);
            core::ptr::addr_of_mut!((*destination).boss_attack_y).write(0);
            core::ptr::addr_of_mut!((*destination).stamp).write(0);
            core::ptr::addr_of_mut!((*destination).animated_frame).write(u32::MAX);
            core::ptr::addr_of_mut!((*destination).animate_this_draw).write(true);
            core::ptr::addr_of_mut!((*destination).buttons).write(0);
            core::ptr::addr_of_mut!((*destination).prev_buttons).write(0);
            core::ptr::addr_of_mut!((*destination).undo).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).undo_cells).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).undo_recording).write(true);
            core::ptr::addr_of_mut!((*destination).undo_pending).write(false);
            for i in 0..16 {
                core::ptr::addr_of_mut!((*destination).miss_particles[i]).write(Particle::EMPTY);
            }
            for i in 0..8 {
                core::ptr::addr_of_mut!((*destination).steam_particles[i]).write(Particle::EMPTY);
            }
            for i in 0..34 {
                core::ptr::addr_of_mut!((*destination).snow_particles[i]).write(Particle::EMPTY);
            }
            core::ptr::addr_of_mut!((*destination).rng).write(0x1357_9bdf);
            core::ptr::addr_of_mut!((*destination).pending_sfx).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).pending_music).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).long_shot).write(false);
            core::ptr::addr_of_mut!((*destination).ball_offscreen).write(false);
            for i in 0..5 {
                core::ptr::addr_of_mut!((*destination).achievement_flags[i]).write(false);
            }
            core::ptr::addr_of_mut!((*destination).total_actions).write(0);
            for i in 0..LEVEL_COUNT {
                core::ptr::addr_of_mut!((*destination).completed[i]).write(false);
                core::ptr::addr_of_mut!((*destination).best_actions[i]).write(0);
            }
            core::ptr::addr_of_mut!((*destination).popup_id).write(0);
            core::ptr::addr_of_mut!((*destination).popup_timer).write(0);
            (*destination).init_snow(save.completed_levels());
        }
    }

    #[no_panic]
    pub fn new(save: &super::CryomancerSaveData) -> Self {
        let mut game = Self {
            mode: GameMode::Title,
            level: 1,
            level_max: save.level_max(),
            frame: 0,
            quake: 0,
            level_actions: 0,
            player_x: 0,
            player_y: 0,
            player_px: 0,
            player_py: 0,
            player_target_px: 0,
            player_target_py: 0,
            player_target_x: 0,
            player_target_y: 0,
            player_move_active: false,
            player_move_sub: 0,
            player_frame: 0,
            facing: 2,
            player_state: PlayerState::Start,
            player_wait: 0,
            player_down: false,
            magic_ready: false,
            level_undoable: true,
            level_complete: false,
            new_best: false,
            level_saved: false,
            game_pose: false,
            map: [0; GRID_LEN],
            initial_map: [0; GRID_LEN],
            enemies: [Enemy::EMPTY; 8],
            enemy_count: 0,
            enemy_alive: 0,
            object_state: ObjectState::Hidden,
            object_x: 0,
            object_y: 0,
            object_dx: 0,
            object_dy: 0,
            object_px: 0,
            object_py: 0,
            object_src_px: 0,
            object_src_py: 0,
            object_is_ice: true,
            object_timer: 0,
            boss_life: 3,
            boss_wait: 0,
            boss_timer: 180,
            boss_attack_x: 0,
            boss_attack_y: 0,
            stamp: 0,
            animated_frame: u32::MAX,
            animate_this_draw: true,
            buttons: 0,
            prev_buttons: 0,
            undo: Vec::new(),
            undo_cells: Vec::new(),
            undo_recording: true,
            undo_pending: false,
            miss_particles: [Particle::EMPTY; 16],
            steam_particles: [Particle::EMPTY; 8],
            snow_particles: [Particle::EMPTY; 34],
            rng: 0x1357_9bdf,
            pending_sfx: Vec::new(),
            pending_music: Vec::new(),
            long_shot: false,
            ball_offscreen: false,
            achievement_flags: [false; 5],
            total_actions: 0,
            completed: [false; LEVEL_COUNT],
            best_actions: [0; LEVEL_COUNT],
            popup_id: 0,
            popup_timer: 0,
        };
        game.mode = GameMode::Title;
        game.init_snow(save.completed_levels());
        game
    }

    #[no_panic]
    pub fn set_buttons(&mut self, buttons: u8) {
        self.buttons = buttons;
    }

    #[no_panic]
    pub fn button(&self, bit: u8) -> bool {
        self.buttons & (1 << bit) != 0
    }

    #[no_panic]
    pub fn button_pressed(&self, bit: u8) -> bool {
        self.button(bit) && self.prev_buttons & (1 << bit) == 0
    }

    #[no_panic]
    pub fn select_start(&mut self, save: &super::CryomancerSaveData) {
        if self.boss_life == 0 {
            self.mode = GameMode::Achievements;
            self.queue_music(8, 0, 0);
            return;
        }
        self.mode = GameMode::Select;
        self.level_max = save.level_max();
        self.sync_achievements(save);
        self.init_snow(save.completed_levels());
        self.queue_music(5, 0, 0);
    }

    #[no_panic]
    fn first_incomplete(&self, save: &super::CryomancerSaveData) -> usize {
        if save.completed_levels() == LEVEL_COUNT {
            return 1;
        }
        (1..=LEVEL_COUNT)
            .find(|&level| save.best_actions[level] == 0)
            .unwrap_or(1)
    }

    #[no_panic]
    pub fn level_start(&mut self, start_flag: bool) {
        if start_flag
            && is_boss(self.level)
            && self.level != 31
            && !self.level_completed(self.level)
        {
            self.mode = GameMode::Event;
            self.player_wait = 80;
            self.queue_music(-1, 0, 0);
            self.queue_sfx(53);
            return;
        }

        let descriptor = self.descriptor();
        self.map = [0; GRID_LEN];
        self.initial_map = [0; GRID_LEN];
        self.enemy_count = 0;
        self.enemy_alive = 0;
        self.long_shot = false;
        self.ball_offscreen = false;
        for y in 0..descriptor.height as usize {
            for x in 0..descriptor.width as usize {
                let tile = data::mget(
                    descriptor.map_x as i32 + x as i32,
                    descriptor.map_y as i32 + y as i32,
                );
                if let Some(initial) = self.initial_map.get_mut(y * GRID_W + x) {
                    *initial = tile;
                }
                self.add_enemy(x, y, tile);
                self.set_tile(x, y, if matches!(tile, 7..=10) { 2 } else { tile });
            }
        }
        self.repair_ice(descriptor.width as usize, descriptor.height as usize);
        self.player_x = 0;
        self.player_y = 0;
        for y in 0..descriptor.height as usize {
            for x in 0..descriptor.width as usize {
                if self.tile(x, y) == 1 {
                    self.player_x = x as i8;
                    self.player_y = y as i8;
                    self.set_tile(x, y, 2);
                }
            }
        }
        self.facing = 2;
        self.player_px = self.level_offset_x() as i16 + self.player_x as i16 * 8;
        self.player_py = self.level_offset_y() as i16 + self.player_y as i16 * 8;
        self.player_target_px = self.player_px;
        self.player_target_py = self.player_py;
        self.player_target_x = self.player_x;
        self.player_target_y = self.player_y;
        self.player_move_active = false;
        self.player_frame = 0;
        self.player_state = PlayerState::Start;
        self.player_wait = 24;
        self.player_down = false;
        self.magic_ready = false;
        self.level_actions = 0;
        self.popup_id = 0;
        self.popup_timer = 0;
        self.level_undoable = !is_boss(self.level);
        self.level_complete = false;
        self.new_best = false;
        self.level_saved = false;
        self.object_state = ObjectState::Hidden;
        self.object_timer = 0;
        self.init_snow(self.level);
        self.init_particles();
        self.queue_sfx(6);
        self.boss_life = 3;
        self.boss_wait = 0;
        self.boss_timer = 180;
        self.undo.clear();
        self.undo_cells.clear();
        self.undo_recording = true;
        self.undo_pending = false;
        self.mode = GameMode::Playing;
        let music = if is_boss(self.level) {
            2
        } else if self.level >= 21 {
            6
        } else if self.level >= 11 {
            12
        } else {
            0
        };
        self.queue_music(music, 0, 0);
        self.bump_stamp();
    }

    #[no_panic]
    fn add_enemy(&mut self, x: usize, y: usize, tile: u8) {
        let (kind, dx, dy) = match tile {
            3 => (EnemyType::Bon, 0, 0),
            7 => (EnemyType::Eye, 0, -1),
            8 => (EnemyType::Eye, 1, 0),
            9 => (EnemyType::Bili, 0, 1),
            10 => (EnemyType::Bili, -1, 0),
            14 => (EnemyType::Boss, 0, 0),
            _ => return,
        };
        if self.enemy_count >= self.enemies.len() {
            return;
        }
        self.enemies[self.enemy_count] = Enemy {
            x: x as i8,
            y: y as i8,
            px: x as i16 * 80,
            py: y as i16 * 80,
            dx,
            dy,
            kind,
            state: if matches!(kind, EnemyType::Eye | EnemyType::Bili) {
                EnemyState::Moving
            } else {
                EnemyState::Fixed
            },
            wait: 0,
        };
        self.enemy_count += 1;
        if !matches!(kind, EnemyType::Bili) {
            self.enemy_alive += 1;
        }
    }

    #[no_panic]
    pub fn tick(&mut self, save: &mut super::CryomancerSaveData) {
        self.frame = self.frame.wrapping_add(1);
        if self.frame > 32_000 {
            self.frame = 0;
        }
        self.quake = self.quake.saturating_sub(1);
        match self.mode {
            GameMode::Title if self.button_pressed(4) || self.button_pressed(5) => {
                self.select_start(save)
            }
            GameMode::Select => self.tick_select(save),
            GameMode::Playing => self.tick_playing(save),
            GameMode::Event => {
                self.player_wait = self.player_wait.saturating_sub(1);
                if self.player_wait == 40 {
                    self.queue_sfx(52);
                    self.init_steam_particles_screen(22, 30, 0, -1);
                }
                if self.player_wait == 0 {
                    self.level_start(false);
                }
            }
            GameMode::Achievements if self.button_pressed(4) || self.button_pressed(5) => {
                self.boss_life = 3;
                self.select_start(save)
            }
            GameMode::Title | GameMode::Achievements => {}
        }
        self.bump_stamp();
        self.prev_buttons = self.buttons;
    }

    #[no_panic]
    fn tick_select(&mut self, save: &mut super::CryomancerSaveData) {
        if self.button_pressed(5) {
            self.level_start(true);
        } else if self.button_pressed(4) {
            self.mode = GameMode::Achievements;
        } else if self.button_pressed(0) {
            if self.level != 31 {
                self.level = self.level.saturating_sub(10);
                if self.level == 0 {
                    self.level += 30;
                    while self.level > self.level_max {
                        self.level -= 10;
                    }
                    // Mirrors the page-forward branch's floor guard below:
                    // when level_max is itself below 10 (e.g. a fresh save,
                    // level_max == 9), the loop above can bottom out at
                    // exactly 0 instead of landing back in 1..=level_max.
                    // An unguarded self.level == 0 here indexes
                    // self.descriptor() / self.level_completed(self.level)
                    // with usize wraparound on the very next level_start(),
                    // panicking under panic = "immediate-abort".
                    while self.level < 1 {
                        self.level += 10;
                    }
                }
            }
        } else if self.button_pressed(1) {
            if self.level != 31 {
                self.level += 10;
                if self.level > self.level_max {
                    self.level = self.level.saturating_sub(30);
                    while self.level < 1 {
                        self.level += 10;
                    }
                }
            }
        } else if self.button_pressed(2) {
            self.level += 1;
            if self.level > self.level_max {
                self.level = 1;
            }
        } else if self.button_pressed(3) {
            if self.level == 1 {
                self.level = self.level_max;
            } else {
                self.level -= 1;
            }
        }
        self.level_max = save.level_max();
    }

    // Without this, the whole per-frame simulation (every method it calls,
    // transitively) gets inlined all the way up through CryomancerGame::tick
    // -> CryomancerLive::tick -> GamePlugin::tick -> GamesHost::tick_cryomancer
    // into one function, even though `tick`'s `match self.mode` means only
    // this one arm ever runs per call — the union of every mode's locals
    // then has to fit in one frame regardless. Blocked inlining here keeps
    // this on its own frame, freed on return, instead of permanently
    // provisioned for in the caller. See docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
    fn tick_playing(&mut self, save: &mut super::CryomancerSaveData) {
        let mut death_recovery = false;
        if self.player_wait > 0 {
            self.player_wait -= 1;
        }
        self.popup_timer = self.popup_timer.saturating_sub(1);
        if self.undo_pending {
            self.undo_pending = false;
            self.undo_pop();
        }
        if self.object_state != ObjectState::Moving {
            self.update_enemies();
        }
        self.update_player_visual();
        self.enemy_alive = self.enemies_remaining();
        if self.player_wait == 0 {
            // Cart order: finish an in-progress clear, then test for a fresh
            // clear, and only then handle death. Clear deliberately beats
            // miss/falling, so dying on the same frame the last enemy dies
            // completes the level instead of rewinding it.
            if self.player_state == PlayerState::Clear {
                if save.completed_levels() != LEVEL_COUNT {
                    self.level = self.first_incomplete(save);
                }
                self.select_start(save);
            } else if self.enemy_alive == 0 {
                self.enter_clear();
            } else if matches!(self.player_state, PlayerState::Falling | PlayerState::Miss) {
                self.player_state = PlayerState::Idle;
                if self.level_undoable {
                    self.undo_pending = true;
                    death_recovery = true;
                } else {
                    self.player_down = true;
                }
            } else if !(self.player_state == PlayerState::Moving && self.player_move_active) {
                self.player_state = PlayerState::Idle;
            }
        }
        if self.player_state == PlayerState::Kick && self.player_wait == 2 {
            self.start_kick_object();
        }
        if self.player_state == PlayerState::Magic && self.player_wait == 2 {
            self.use_magic(save);
        }
        if !death_recovery {
            self.check_player_hazards();
        }
        let descriptor = self.descriptor();
        self.repair_ice(descriptor.width as usize, descriptor.height as usize);
        if !death_recovery
            && self.player_state == PlayerState::Idle
            && self.player_wait == 0
            && !self.player_down
        {
            if self.button(5) && (self.level_actions as usize) < MAX_UNDO {
                self.magic_ready = true;
                if let Some(dir) = self.direction() {
                    self.facing = dir;
                }
            } else if self.button_pressed(4) && self.level_undoable {
                self.undo_pending = true;
            } else if self.magic_ready {
                // Cart checks the magic release *before* the direction
                // branches, so releasing X while still holding a direction
                // casts instead of stepping.
                self.magic_ready = false;
                self.player_state = PlayerState::Magic;
                self.player_wait = 12;
            } else if let Some(dir) = self.direction() {
                self.facing = dir;
                self.move_player(dir);
            }
        }
        if self.player_down {
            if self.button_pressed(5) {
                self.level_start(false);
            } else if self.button_pressed(4) {
                self.select_start(save);
            }
        }
        if self.object_state == ObjectState::Moving {
            self.update_object();
        } else if matches!(self.object_state, ObjectState::Steam | ObjectState::Falling) {
            self.object_timer = self.object_timer.saturating_sub(1);
            if self.object_timer == 0 {
                self.object_state = ObjectState::Hidden;
            }
        }
        self.update_stage_tiles();
        if self.player_state == PlayerState::Clear && !self.level_saved {
            save.record_level(self.level, self.level_actions);
            self.level_saved = true;
            let total: usize = save.best_actions[1..=LEVEL_COUNT]
                .iter()
                .map(|&actions| actions as usize)
                .sum();
            if save.completed_levels() == LEVEL_COUNT && total <= 1600 {
                save.best_actions[36] = 1;
            }
            self.sync_achievements(save);
        }
        self.update_achievements(save);
    }

    #[no_panic]
    fn update_enemies(&mut self) {
        let move_ok = !self.player_down
            && !matches!(
                self.player_state,
                PlayerState::Falling | PlayerState::Miss | PlayerState::Clear
            )
            && self.boss_life != 0;
        for index in 0..self.enemy_count.min(self.enemies.len()) {
            let enemy = self.enemies[index];
            if enemy.wait > 0 {
                self.enemies[index].wait = enemy.wait - 1;
                continue;
            }
            if enemy.state == EnemyState::Fixed {
                if self.tile(enemy.x as usize, enemy.y as usize) == 2 {
                    self.enemies[index].state = EnemyState::Dead;
                    self.enemy_alive = self.enemy_alive.saturating_sub(1);
                }
                continue;
            }
            if enemy.state == EnemyState::Dead {
                if self.tile(enemy.x as usize, enemy.y as usize) == 3 {
                    self.enemies[index].state = EnemyState::Fixed;
                    self.enemy_alive += 1;
                }
                continue;
            }
            if matches!(enemy.kind, EnemyType::Eye | EnemyType::Bili) {
                if enemy.kind == EnemyType::Bili {
                    let side_x = -enemy.dy;
                    let side_y = enemy.dx;
                    let front_x = enemy.x + enemy.dx;
                    let front_y = enemy.y + enemy.dy;
                    let side_open = !self.bili_blocked(enemy.x + side_x, enemy.y + side_y);
                    let front_blocked = self.bili_blocked(front_x, front_y);
                    if enemy.state == EnemyState::Turn {
                        if side_open {
                            self.enemies[index].state = EnemyState::Moving;
                        } else {
                            continue;
                        }
                    } else if side_open {
                        self.enemies[index].dx = side_x;
                        self.enemies[index].dy = side_y;
                        self.enemies[index].px = enemy.x as i16 * 80;
                        self.enemies[index].py = enemy.y as i16 * 80;
                        self.enemies[index].state = EnemyState::Turn;
                        self.enemies[index].wait = 1;
                        continue;
                    } else if front_blocked {
                        self.enemies[index].dx = enemy.dy;
                        self.enemies[index].dy = -enemy.dx;
                        self.enemies[index].px = enemy.x as i16 * 80;
                        self.enemies[index].py = enemy.y as i16 * 80;
                        self.enemies[index].state = EnemyState::Turn;
                        self.enemies[index].wait = 1;
                        continue;
                    }
                }
                // Cart moves at `ac` px/frame (0.6 eye, 0.9 bili). `px`/`py`
                // are already in tenths-of-a-pixel (80 units/cell), so
                // `speed` (tenths/frame) applies directly with no extra
                // accumulator division.
                let speed: i16 = if enemy.kind == EnemyType::Bili { 9 } else { 6 };
                if move_ok {
                    self.enemies[index].px += enemy.dx as i16 * speed;
                    self.enemies[index].py += enemy.dy as i16 * speed;
                }
                let nx = self.enemies[index].px.div_euclid(80) as i8;
                let ny = self.enemies[index].py.div_euclid(80) as i8;
                let screen_x = self.level_offset_x() as i16 + self.enemies[index].px / 10;
                if screen_x <= -9 || screen_x >= 137 {
                    self.ball_offscreen = true;
                }
                if nx != enemy.x || ny != enemy.y {
                    if self.enemy_blocked(nx, ny) {
                        self.enemies[index].px = enemy.x as i16 * 80;
                        self.enemies[index].py = enemy.y as i16 * 80;
                        if enemy.kind == EnemyType::Bili {
                            self.enemies[index].dx = -enemy.dy;
                            self.enemies[index].dy = enemy.dx;
                        } else {
                            self.enemies[index].dx = -enemy.dx;
                            self.enemies[index].dy = -enemy.dy;
                        }
                        self.enemies[index].state = EnemyState::Turn;
                        self.enemies[index].wait =
                            if enemy.kind == EnemyType::Bili { 1 } else { 20 };
                    } else {
                        self.enemies[index].x = nx;
                        self.enemies[index].y = ny;
                        self.enemies[index].state = EnemyState::Moving;
                    }
                }
            }
        }
        if self.level == 31
            && (move_ok || self.boss_timer < 8)
            && self
                .live_enemies()
                .iter()
                .any(|enemy| enemy.kind == EnemyType::Boss && enemy.state != EnemyState::Dead)
        {
            // Cart decrements first, then re-aims, so the aiming window ends
            // on the frame boss_timer reaches 70, not 69.
            if self.boss_timer > 0 {
                self.boss_timer -= 1;
            } else {
                self.boss_timer = 180;
            }
            if self.boss_timer >= 70 {
                self.boss_attack_x = self.player_x;
                self.boss_attack_y = self.player_y;
            }
            if self.boss_timer == 50 {
                self.queue_sfx(53);
            }
            if self.boss_timer == 9 {
                self.quake = 4;
                self.queue_sfx(52);
                // Cart: steam_particles_init(boss_atack_x+1, boss_atack_y+2, 0, -1)
                self.init_steam_particles_at(self.boss_attack_x, self.boss_attack_y, 0, -1);
                let x = self.boss_attack_x;
                let y = self.boss_attack_y;
                if !self.outside(x, y) && is_ice_tile(self.tile(x as usize, y as usize)) {
                    self.set_tile(x as usize, y as usize, self.ice_source_tile(x, y));
                    let descriptor = self.descriptor();
                    self.repair_ice(descriptor.width as usize, descriptor.height as usize);
                    self.queue_sfx(1);
                }
            }
        }
    }

    #[no_panic]
    fn update_achievements(&mut self, save: &mut super::CryomancerSaveData) {
        let previous = self.achievement_flags;
        let ice_count = self.map[..GRID_LEN]
            .iter()
            .filter(|&&tile| is_ice_tile(tile))
            .count();
        if ice_count >= 30 {
            save.best_actions[32] = 1;
        }
        if self.level_actions >= 400 {
            save.best_actions[34] = 1;
        }
        if self.long_shot {
            save.best_actions[33] = 1;
        }
        if self.ball_offscreen {
            save.best_actions[35] = 1;
        }
        if save.completed_levels() == LEVEL_COUNT {
            let total: usize = save.best_actions[1..=LEVEL_COUNT]
                .iter()
                .map(|&n| n as usize)
                .sum();
            if total <= 1600 {
                save.best_actions[36] = 1;
            }
        }
        self.sync_achievements(save);
        if self.popup_timer == 0 {
            for (index, (&current, &old)) in self
                .achievement_flags
                .iter()
                .zip(previous.iter())
                .enumerate()
            {
                if current && !old {
                    self.popup_id = index as u8 + 32;
                    self.popup_timer = 70;
                    self.queue_sfx(56);
                    break;
                }
            }
        }
    }

    #[no_panic]
    fn sync_achievements(&mut self, save: &super::CryomancerSaveData) {
        self.achievement_flags = core::array::from_fn(|index| save.best_actions[32 + index] > 0);
        self.total_actions = save.best_actions[1..=LEVEL_COUNT].iter().copied().sum();
        for index in 0..LEVEL_COUNT {
            self.best_actions[index] = save.best_actions[index + 1];
            self.completed[index] = save.best_actions[index + 1] > 0;
        }
    }

    #[no_panic]
    fn direction(&self) -> Option<u8> {
        if self.button(0) {
            Some(4)
        } else if self.button(1) {
            Some(2)
        } else if self.button(2) {
            Some(1)
        } else if self.button(3) {
            Some(3)
        } else {
            None
        }
    }

    #[no_panic]
    fn move_player(&mut self, direction: u8) {
        let (dx, dy) = dir_delta(direction);
        let nx = self.player_x + dx;
        let ny = self.player_y + dy;
        let target = if self.outside(nx, ny) {
            0
        } else {
            self.tile(nx as usize, ny as usize)
        };
        let can_kick_stone = target == 32 && self.stone_can_kick(nx, ny);
        if target == 48 || can_kick_stone {
            self.push_undo();
            self.player_state = PlayerState::Kick;
            self.player_wait = 8;
            self.level_actions = self.level_actions.saturating_add(1);
            return;
        }
        if self.is_wall(nx, ny) {
            return;
        }
        if self.is_hole(nx, ny) {
            self.push_undo();
            self.player_x = nx;
            self.player_y = ny;
            self.player_px = self.level_offset_x() as i16 + nx as i16 * 8;
            self.player_py = self.level_offset_y() as i16 + ny as i16 * 8;
            self.player_target_x = nx;
            self.player_target_y = ny;
            self.player_state = PlayerState::Falling;
            self.player_wait = 12;
            self.queue_sfx(9);
            self.level_actions = self.level_actions.saturating_add(1);
            return;
        }
        {
            let old_x = self.player_x;
            let old_y = self.player_y;
            self.push_undo();
            self.player_state = PlayerState::Moving;
            self.player_px = self.level_offset_x() as i16 + old_x as i16 * 8;
            self.player_py = self.level_offset_y() as i16 + old_y as i16 * 8;
            self.player_target_px = self.level_offset_x() as i16 + nx as i16 * 8;
            self.player_target_py = self.level_offset_y() as i16 + ny as i16 * 8;
            self.player_target_x = nx;
            self.player_target_y = ny;
            self.player_move_active = true;
            self.player_move_sub = 0;
            self.player_wait = 6;
        }
        self.level_actions = self.level_actions.saturating_add(1);
    }

    #[no_panic]
    fn update_player_visual(&mut self) {
        // Cart walks at 1.3 px/frame (`player_dx += 1.3`), crossing an 8px
        // cell in ~7 frames. Tracking the 0.3 in tenths keeps that pace; a
        // flat 1px step made every step ~30% slower than the cart.
        self.player_move_sub += 13;
        let step = self.player_move_sub / 10;
        self.player_move_sub %= 10;
        self.player_px = approach(self.player_px, self.player_target_px, step);
        self.player_py = approach(self.player_py, self.player_target_py, step);
        if self.player_move_active
            && self.player_px == self.player_target_px
            && self.player_py == self.player_target_py
        {
            self.player_x = self.player_target_x;
            self.player_y = self.player_target_y;
            self.player_move_active = false;
            self.player_frame = 0;
        } else if self.player_move_active {
            self.player_frame = self.player_frame.wrapping_add(1) & 1;
        }
    }

    #[no_panic]
    fn use_magic(&mut self, _save: &mut super::CryomancerSaveData) {
        let (dx, dy) = dir_delta(self.facing);
        let x = self.player_x + dx;
        let y = self.player_y + dy;
        let target = if self.outside(x, y) {
            0
        } else {
            self.tile(x as usize, y as usize)
        };
        if self.outside(x, y)
            || (!is_ice_tile(target) && data::fget(target, 7))
            || self.is_hole(x, y)
            || self.enemy_at(x, y).is_some()
            || matches!(target, 4 | 5 | 32)
        {
            self.queue_sfx(4);
            return;
        }
        let removing = is_ice_tile(target);
        if removing {
            self.push_undo();
            self.set_tile(x as usize, y as usize, self.ice_source_tile(x, y));
        } else {
            // Spirits block ice *generation* only; adjacent ice can still be removed.
            if self.enemy_kind_at(x - 1, y, EnemyType::Bon)
                || self.enemy_kind_at(x + 1, y, EnemyType::Bon)
                || self.enemy_kind_at(x, y - 1, EnemyType::Bon)
                || self.enemy_kind_at(x, y + 1, EnemyType::Bon)
            {
                self.queue_sfx(4);
                return;
            }
            self.push_undo();
            self.generate_ice(x, y);
        }
        self.repair_ice(
            self.descriptor().width as usize,
            self.descriptor().height as usize,
        );
        self.level_actions = self.level_actions.saturating_add(1);
        self.queue_sfx(if removing { 1 } else { 0 });
    }

    #[no_panic]
    fn check_player_hazards(&mut self) {
        if self.player_down
            || matches!(
                self.player_state,
                PlayerState::Start | PlayerState::Clear | PlayerState::Miss | PlayerState::Falling
            )
        {
            return;
        }
        let (x, y) = self.player_cell();
        if self.tile(x as usize, y as usize) == 6 {
            self.set_tile(x as usize, y as usize, 71);
            self.queue_sfx(11);
        }
        if self.enemy_at(x, y).is_some()
            || (self.level == 31
                && self.boss_timer < 8
                && self.boss_attack_x == x
                && self.boss_attack_y == y)
        {
            self.player_state = PlayerState::Miss;
            self.player_wait = 12;
            self.magic_ready = false;
            self.init_miss_particles();
            self.queue_sfx(5);
        } else if self.is_hole(x, y) {
            // Cart spawns the burst only in the "miss" branch, not on falls.
            self.player_state = PlayerState::Falling;
            self.player_wait = 12;
            self.queue_sfx(9);
        }
    }

    #[no_panic]
    fn update_stage_tiles(&mut self) {
        let descriptor = self.descriptor();
        for y in 0..descriptor.height as usize {
            for x in 0..descriptor.width as usize {
                let tile = self.tile(x, y);
                if tile == 71
                    && self.player_cell() != (x as i8, y as i8)
                    && self.player_state != PlayerState::Start
                {
                    // Cart: `local snum = mget(mx, my-1)==11 and 12 or 11`
                    // — only tile 11 above promotes this cell to 12.
                    let next = if y > 0 && self.tile(x, y - 1) == 11 {
                        12
                    } else {
                        11
                    };
                    self.set_tile(x, y, next);
                    self.queue_sfx(10);
                } else if tile == 11 && y > 0 && matches!(self.tile(x, y - 1), 11 | 12) {
                    self.set_tile(x, y, 12);
                }
            }
        }
    }

    // See `update_object`'s doc comment above.
    #[inline(never)]
    #[no_panic]
    fn stone_can_kick(&self, x: i8, y: i8) -> bool {
        let width = self.descriptor().width as i8;
        let height = self.descriptor().height as i8;
        (y <= 0 || !data::fget(self.tile_or_cart(x, y - 1), 3))
            && (x >= width || !data::fget(self.tile_or_cart(x + 1, y), 4))
            && (y >= height || !data::fget(self.tile_or_cart(x, y + 1), 1))
            && (x <= 0 || !data::fget(self.tile_or_cart(x - 1, y), 2))
    }

    #[no_panic]
    fn launch_object(&mut self, x: i8, y: i8, dx: i8, dy: i8, ice: bool) {
        self.set_tile(x as usize, y as usize, self.object_source_tile(x, y));
        self.object_x = x;
        self.object_y = y;
        self.object_dx = dx;
        self.object_dy = dy;
        self.object_is_ice = ice;
        self.object_state = ObjectState::Moving;
        self.object_px = self.level_offset_x() as i16 + x as i16 * 8;
        self.object_py = self.level_offset_y() as i16 + y as i16 * 8;
        self.object_src_px = self.object_px;
        self.object_src_py = self.object_py;
        self.object_timer = 0;
    }

    #[no_panic]
    fn object_source_tile(&self, x: i8, y: i8) -> u8 {
        let tile = self.initial_tile(x, y);
        if matches!(tile, 1 | 3 | 7 | 8 | 32) || data::fget(tile, 6) {
            2
        } else {
            tile
        }
    }

    #[no_panic]
    fn ice_source_tile(&self, x: i8, y: i8) -> u8 {
        let tile = self.initial_tile(x, y);
        if matches!(tile, 1 | 3 | 7 | 8 | 9 | 10 | 32) || data::fget(tile, 6) {
            2
        } else {
            tile
        }
    }

    #[no_panic]
    fn start_kick_object(&mut self) {
        let (dx, dy) = dir_delta(self.facing);
        let x = self.player_x + dx;
        let y = self.player_y + dy;
        if self.outside(x, y) {
            return;
        }
        let target = self.tile(x as usize, y as usize);
        let ice = target == 48;
        let stone = target == 32 && self.stone_can_kick(x, y);
        if !ice && !stone {
            return;
        }
        self.launch_object(x, y, dx, dy, ice);
        self.player_wait = 60;
        self.player_state = PlayerState::Idle;
        self.queue_sfx(2);
    }

    // Called from one conditional branch in `tick_playing`; without a real
    // call boundary it inlines into that function regardless. See
    // docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
    fn update_object(&mut self) {
        self.object_px += self.object_dx as i16 * 2;
        self.object_py += self.object_dy as i16 * 2;
        let local_x = self.object_px - self.level_offset_x() as i16;
        let local_y = self.object_py - self.level_offset_y() as i16;
        // Cart `px2int` ("kirisute") is the cell the block has settled into;
        // `px2intf` ("kiriage") is the cell its leading edge has reached. The
        // wall test uses the leading edge, everything else the settled cell.
        // There is deliberately no "still in the source cell" shortcut here:
        // the cart evaluates collisions from the very first 2px step, so a
        // block kicked straight at a wall stops immediately instead of
        // sliding a whole cell in and snapping back.
        let settled_x = settle_cell(local_x, self.object_dx);
        let settled_y = settle_cell(local_y, self.object_dy);
        if settled_x < 0
            || settled_y < 0
            || settled_x >= GRID_W as i16
            || settled_y >= GRID_H as i16
        {
            self.object_state = ObjectState::Falling;
            self.object_timer = 12;
            self.queue_sfx(9);
            return;
        }
        let (x, y) = (settled_x as i8, settled_y as i8);
        let lead_x = lead_cell(local_x, self.object_dx) as i8;
        let lead_y = lead_cell(local_y, self.object_dy) as i8;
        self.object_x = x;
        self.object_y = y;

        // Boss floor is tile 14, checked ahead of everything else.
        if self.tile(x as usize, y as usize) == 14 {
            self.queue_sfx(13);
            self.init_steam_particles();
            self.boss_life = self.boss_life.saturating_sub(1);
            self.boss_wait = 20;
            self.player_wait = if self.boss_life == 0 { 30 } else { 0 };
            self.object_state = ObjectState::Steam;
            self.object_timer = 0;
            return;
        }

        if let Some(index) = self.enemy_at(x, y) {
            if self
                .enemies
                .get(index)
                .is_some_and(|enemy| enemy.kind == EnemyType::Bili)
            {
                self.queue_sfx(12);
                self.init_steam_particles();
                self.player_wait = 0;
                self.object_state = ObjectState::Steam;
                self.object_timer = 0;
                return;
            }
            let Some(enemy) = self.enemies.get_mut(index) else {
                return;
            };
            let was_fixed = enemy.state == EnemyState::Fixed;
            enemy.state = EnemyState::Dead;
            self.enemy_alive = self.enemy_alive.saturating_sub(1);
            if (x - self.player_x).abs() >= 10 || (y - self.player_y).abs() >= 10 {
                self.long_shot = true;
            }
            self.queue_sfx(3);
            if !(self.object_is_ice && !was_fixed) {
                self.set_tile(
                    x as usize,
                    y as usize,
                    if self.object_is_ice { 2 } else { 32 },
                );
            }
            self.init_steam_particles();
            self.object_state = ObjectState::Steam;
            self.object_timer = 12;
            self.player_wait = 0;
        } else if self.is_hole(x, y) {
            self.object_state = ObjectState::Falling;
            self.object_timer = 12;
            self.player_wait = 0;
            self.queue_sfx(9);
        } else if local_x.rem_euclid(8) == 0
            && local_y.rem_euclid(8) == 0
            && self.tile(x as usize, y as usize) == 5
        {
            self.object_state = ObjectState::Hidden;
            self.set_tile(
                x as usize,
                y as usize,
                if self.object_is_ice { 48 } else { 32 },
            );
            self.player_wait = 0;
        } else if self.is_wall(lead_x, lead_y) || self.object_slid_a_full_cell() {
            self.finish_object(x, y);
        }
    }

    /// Cart stone rule: `(dlr*x - dlr*src_x) >= 8 or (dud*y - dud*src_y) >= 8`.
    /// Stones travel exactly one cell; ice keeps going until it hits something.
    #[no_panic]
    fn object_slid_a_full_cell(&self) -> bool {
        if self.object_is_ice {
            return false;
        }
        self.object_dx as i16 * (self.object_px - self.object_src_px) >= 8
            || self.object_dy as i16 * (self.object_py - self.object_src_py) >= 8
    }

    #[no_panic]
    fn finish_object(&mut self, x: i8, y: i8) {
        self.set_tile(
            x as usize,
            y as usize,
            if self.object_is_ice { 48 } else { 32 },
        );
        self.object_state = ObjectState::Hidden;
        self.object_timer = 0;
        self.player_wait = 0;
    }

    /// Cart `game_enemycount`, recounted in `devil_draw` every frame: living
    /// non-bili enemies, forced to zero once the level 31 boss is down.
    #[no_panic]
    fn enemies_remaining(&self) -> usize {
        if self.boss_life == 0 {
            return 0;
        }
        self.live_enemies()
            .iter()
            .filter(|e| e.state != EnemyState::Dead && e.kind != EnemyType::Bili)
            .count()
    }

    #[no_panic]
    fn enter_clear(&mut self) {
        let best = self.best(self.level);
        self.player_state = PlayerState::Clear;
        self.player_wait = 70;
        self.level_complete = best == 0;
        self.new_best = !(best > 1 && best <= self.level_actions);
        self.queue_music(-1, 0, 0);
        if self.level_complete || self.new_best {
            self.queue_sfx(56);
        }
    }

    /// Cart `undostack:push()`: snapshots the state *before* an action's map
    /// edits. Edits made from here until the next push belong to this entry,
    /// however many frames later they land.
    #[no_panic]
    fn push_undo(&mut self) {
        if !self.level_undoable || self.undo_cells.is_full() {
            return;
        }
        let _ = self.undo.push(UndoEntry {
            cell_start: self.undo_cells.len() as u16,
            player_x: self.player_x,
            player_y: self.player_y,
            facing: self.facing,
        });
    }

    #[no_panic]
    fn undo_pop(&mut self) {
        if let Some(entry) = self.undo.pop() {
            // Restore newest-first: a cell edited more than once inside this
            // action is only logged on its first change, but replaying in
            // reverse is still the safe order.
            let start = entry.cell_start as usize;
            while self.undo_cells.len() > start {
                if let Some(cell) = self.undo_cells.pop()
                    && let Some(tile) = self.map.get_mut(cell.index as usize)
                {
                    *tile = cell.tile;
                }
            }
            self.player_x = entry.player_x;
            self.player_y = entry.player_y;
            self.player_px = self.level_offset_x() as i16 + self.player_x as i16 * 8;
            self.player_py = self.level_offset_y() as i16 + self.player_y as i16 * 8;
            self.player_target_px = self.player_px;
            self.player_target_py = self.player_py;
            self.player_target_x = self.player_x;
            self.player_target_y = self.player_y;
            self.player_move_active = false;
            self.player_move_sub = 0;
            self.player_frame = 0;
            self.facing = entry.facing;
            self.level_actions = self.level_actions.saturating_sub(1);
            self.player_state = PlayerState::Idle;
            self.queue_sfx(7);
            self.bump_stamp();
        }
    }

    #[no_panic]
    fn repair_ice(&mut self, width: usize, height: usize) {
        self.without_undo_recording(|game| {
            game.repair_ice_edges(width, height);
            game.repair_ice_shadows(width, height);
        });
    }

    #[no_panic]
    fn repair_ice_edges(&mut self, width: usize, height: usize) {
        for y in 0..height {
            for x in 0..width {
                let current = self.tile(x, y);
                if is_ice_tile(current) {
                    let mut flags = 0;
                    if data::fget(current, 1)
                        && y > 0
                        && data::fget(self.tile_or_cart(x as i8, y as i8 - 1), 0)
                    {
                        flags |= 1;
                    }
                    if data::fget(current, 2)
                        && data::fget(self.tile_or_cart(x as i8 + 1, y as i8), 0)
                    {
                        flags |= 2;
                    }
                    if data::fget(current, 3)
                        && data::fget(self.tile_or_cart(x as i8, y as i8 + 1), 0)
                    {
                        flags |= 4;
                    }
                    if data::fget(current, 4)
                        && x > 0
                        && data::fget(self.tile_or_cart(x as i8 - 1, y as i8), 0)
                    {
                        flags |= 8;
                    }
                    self.set_tile(x, y, 48 | flags);
                }
            }
        }
    }

    #[no_panic]
    fn repair_ice_shadows(&mut self, width: usize, height: usize) {
        for y in 0..height {
            for x in 0..width {
                let current = self.tile(x, y);
                // Cart guards this whole pass with `is_iceblock(i, j)`. Without
                // it, walls get rewritten: 25 (solid) -> 12 (a hole) and
                // 39 (solid) -> 43, which breaks level geometry outright.
                if !is_ice_tile(current) {
                    continue;
                }
                let right = self.tile_or_cart(x as i8 + 1, y as i8);
                let right_matches = matches!(right, 10 | 25 | 42 | 56 | 57 | 58 | 59);
                if !right_matches {
                    continue;
                }
                // 8/25/39 are unreachable behind the ice guard, exactly as in
                // the cart; kept so the mapping stays a literal port.
                let replacement = match current {
                    8 => 11,
                    25 => 12,
                    39 => 43,
                    56 => 59,
                    50..=51 | 58..=59 => current - 16,
                    _ => continue,
                };
                self.set_tile(x, y, replacement);
            }
        }
    }

    #[no_panic]
    fn initial_tile(&self, x: i8, y: i8) -> u8 {
        self.initial_map
            .get(y as usize * GRID_W + x as usize)
            .copied()
            .unwrap_or(0)
    }

    #[no_panic]
    fn tile_or_cart(&self, x: i8, y: i8) -> u8 {
        let descriptor = self.descriptor();
        if x >= 0 && y >= 0 && x < descriptor.width as i8 && y < descriptor.height as i8 {
            self.tile(x as usize, y as usize)
        } else {
            data::mget(
                descriptor.map_x as i32 + x as i32,
                descriptor.map_y as i32 + y as i32,
            )
        }
    }
    #[no_panic]
    fn generate_ice(&mut self, x: i8, y: i8) {
        let above = self.tile_or_cart(x, y - 1);
        let right = self.tile_or_cart(x + 1, y);
        let below = self.tile_or_cart(x, y + 1);
        let left = self.tile_or_cart(x - 1, y);
        self.set_tile(
            x as usize,
            y as usize,
            flag_to_iceblock(
                data::fget(above, 0),
                data::fget(right, 0),
                data::fget(below, 0),
                data::fget(left, 0),
            ),
        );
        if y > 0 && data::fget(above, 6) {
            self.set_tile(
                x as usize,
                (y - 1) as usize,
                flag_to_iceblock(
                    data::fget(above, 1),
                    data::fget(above, 2),
                    true,
                    data::fget(above, 4),
                ),
            );
        }
        if x + 1 < self.descriptor().width as i8 && data::fget(right, 6) {
            self.set_tile(
                (x + 1) as usize,
                y as usize,
                flag_to_iceblock(
                    data::fget(right, 1),
                    data::fget(right, 2),
                    data::fget(right, 3),
                    true,
                ),
            );
        }
        if y + 1 < self.descriptor().height as i8 && data::fget(below, 6) {
            self.set_tile(
                x as usize,
                (y + 1) as usize,
                flag_to_iceblock(
                    true,
                    data::fget(below, 2),
                    data::fget(below, 3),
                    data::fget(below, 4),
                ),
            );
        }
        if x > 0 && data::fget(left, 6) {
            self.set_tile(
                (x - 1) as usize,
                y as usize,
                flag_to_iceblock(
                    data::fget(left, 1),
                    true,
                    data::fget(left, 3),
                    data::fget(left, 4),
                ),
            );
        }
    }
    #[no_panic]
    fn tile(&self, x: usize, y: usize) -> u8 {
        self.map.get(y * GRID_W + x).copied().unwrap_or(0)
    }
    #[no_panic]
    fn set_tile(&mut self, x: usize, y: usize, tile: u8) {
        let index = y * GRID_W + x;
        let Some(&previous) = self.map.get(index) else {
            return;
        };
        if previous != tile {
            self.log_undo_cell(index, previous);
        }
        self.map[index] = tile;
    }

    /// Log a cell's pre-edit value against the newest undo entry, unless it
    /// already has one (first value wins — that is the state at push time).
    // Called from `set_tile`, itself called from many places; without a
    // real call boundary this inlines into every one of them. See
    // docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
    fn log_undo_cell(&mut self, index: usize, previous: u8) {
        if !self.undo_recording {
            return;
        }
        let Some(entry) = self.undo.last() else {
            return;
        };
        let start = entry.cell_start as usize;
        if self
            .undo_cells
            .iter()
            .skip(start)
            .any(|cell| cell.index as usize == index)
        {
            return;
        }
        let _ = self.undo_cells.push(UndoCell {
            index: index as u8,
            tile: previous,
        });
    }

    /// `repair_ice_edges` / `repair_ice_shadows` rewrite every ice cell from
    /// its neighbours on every frame. Those writes are a pure function of the
    /// grid, so logging them would flood the undo log with cosmetic churn and
    /// crowd out the real edits; the passes re-derive the same values after a
    /// pop anyway.
    #[no_panic]
    fn without_undo_recording(&mut self, f: impl FnOnce(&mut Self)) {
        let previous = self.undo_recording;
        self.undo_recording = false;
        f(self);
        self.undo_recording = previous;
    }

    #[no_panic]
    fn outside(&self, x: i8, y: i8) -> bool {
        x < 0
            || y < 0
            || x as usize >= self.descriptor().width as usize
            || y as usize >= self.descriptor().height as usize
    }
    #[no_panic]
    fn is_wall(&self, x: i8, y: i8) -> bool {
        self.outside(x, y) || data::fget(self.tile(x as usize, y as usize), 0)
    }
    #[no_panic]
    fn is_hole(&self, x: i8, y: i8) -> bool {
        !self.outside(x, y) && matches!(self.tile(x as usize, y as usize), 11 | 12)
    }
    #[no_panic]
    fn enemy_blocked(&self, x: i8, y: i8) -> bool {
        let tile = self.tile_or_cart(x, y);
        data::fget(tile, 0)
    }
    /// Bili wall-following also treats the boss floor (tile 14) as solid:
    /// cart pairs every `collition0(..,0)` with `collition0_spr(..,14)`.
    #[no_panic]
    fn bili_blocked(&self, x: i8, y: i8) -> bool {
        let tile = self.tile_or_cart(x, y);
        data::fget(tile, 0) || tile == 14
    }
    #[no_panic]
    fn enemy_at(&self, x: i8, y: i8) -> Option<usize> {
        self.live_enemies()
            .iter()
            .position(|e| e.state != EnemyState::Dead && self.enemy_cell(e) == (x, y))
    }

    #[no_panic]
    fn player_cell(&self) -> (i8, i8) {
        if !self.player_move_active {
            return (self.player_x, self.player_y);
        }
        let offset_x = self.level_offset_x() as i16;
        let offset_y = self.level_offset_y() as i16;
        let local_x = self.player_px - offset_x;
        let local_y = self.player_py - offset_y;
        let dx = self.player_target_x - self.player_x;
        let dy = self.player_target_y - self.player_y;
        let x = if dx > 0 {
            local_x.div_euclid(8) as i8
        } else if dx < 0 {
            -((-local_x).div_euclid(8) as i8)
        } else {
            self.player_x
        };
        let y = if dy > 0 {
            local_y.div_euclid(8) as i8
        } else if dy < 0 {
            -((-local_y).div_euclid(8) as i8)
        } else {
            self.player_y
        };
        (x, y)
    }

    #[no_panic]
    fn enemy_kind_at(&self, x: i8, y: i8, kind: EnemyType) -> bool {
        self.live_enemies()
            .iter()
            .any(|e| e.state != EnemyState::Dead && e.kind == kind && self.enemy_cell(e) == (x, y))
    }

    #[no_panic]
    fn enemy_cell(&self, enemy: &Enemy) -> (i8, i8) {
        let pixel_x = enemy.px.div_euclid(10) as i8;
        let pixel_y = enemy.py.div_euclid(10) as i8;
        let x = if enemy.dx > 0 {
            (pixel_x + 4).div_euclid(8)
        } else if enemy.dx < 0 {
            (pixel_x - 4).div_euclid(8)
        } else {
            enemy.x
        };
        let y = if enemy.dy > 0 {
            (pixel_y + 4).div_euclid(8)
        } else if enemy.dy < 0 {
            (pixel_y - 4).div_euclid(8)
        } else {
            enemy.y
        };
        (x, y)
    }
    #[no_panic]
    fn bump_stamp(&mut self) {
        self.stamp = self.stamp.wrapping_add(1);
    }

    #[no_panic]
    pub fn draw<P: crate::pico8::Pico8>(&mut self, p: &mut P) {
        p.pal_reset();
        // Cart _init: pal(14, 131, 1). Renderer encodes secret palette
        // entries 128..143 as 16..31.
        p.pal(14, 19);
        let advance_animation = self.animated_frame != self.frame;
        self.animated_frame = self.frame;
        self.animate_this_draw = advance_animation;
        let shake = if self.frame.is_multiple_of(24) {
            self.quake as i32
        } else {
            -(self.quake as i32)
        };
        p.camera(0, shake);
        match self.mode {
            GameMode::Title => self.draw_title(p),
            GameMode::Select => self.draw_select(p),
            GameMode::Achievements => self.draw_achievements(p),
            GameMode::Event => self.draw_event(p),
            GameMode::Playing => self.draw_playing(p),
        }
        if matches!(self.mode, GameMode::Playing | GameMode::Event) {
            // The cutscene runs in the cart's doubled 64x64 screen mode, so
            // its steam is spawned in cart-space and must scale to match.
            let scale = if self.mode == GameMode::Event { 2 } else { 1 };
            self.draw_effect_particles(p, scale);
        }
    }

    #[no_panic]
    fn draw_title<P: crate::pico8::Pico8>(&mut self, p: &mut P) {
        p.rectfill(0, 0, 127, 127, 0);
        p.map(96, 48, 0, 0, 32, 32, 0);
        p.map(48, 56, 0, 68, 16, 8, 0);
        self.draw_snow(p);
        p.map(16, 48, 112, 64, 1, 8, 0);
        p.rectfill(12, 28, 116, 50, 14);
        p.rect(13, 29, 115, 49, 0);
        p.map(48, 48, 0, -8, 16, 8, 0);
        p.sspr(59, 75, 66, 10, 31, 34, 66, 10, false, false);
        let prompt_color = if self.frame % 24 > 12 { 3 } else { 11 };
        let prompt_x = 24;
        p.print_outlined("press ", prompt_x, 80, prompt_color, 0);
        draw_x_button(p, prompt_x + 24, 80, prompt_color);
        p.print_outlined("/", prompt_x + 32, 80, prompt_color, 0);
        draw_o_button(p, prompt_x + 36, 80, prompt_color);
        p.print_outlined(" to start", prompt_x + 44, 80, prompt_color, 0);
    }

    #[no_panic]
    fn draw_select<P: crate::pico8::Pico8>(&mut self, p: &mut P) {
        p.rectfill(0, 0, 127, 127, 0);
        p.map(96, 48, 0, 0, 32, 32, 0);
        p.map(48, 56, 0, 68, 16, 8, 0);
        self.draw_snow(p);
        p.map(16, 48, 112, 64, 1, 8, 0);
        p.rectfill(3, 0, 54, 11, 13);
        p.print("select level", 6, 3, 7);
        let mut button_x = -3;
        let mut button_y = 30;
        let (visible_y0, visible_y1) = p.visible_y_range();
        for level in 1..=LEVEL_COUNT {
            if level == 31 && self.level_max < 31 {
                break;
            }
            if level % 10 == 1 && level != 31 {
                button_x += 15;
                button_y += 87;
            } else {
                button_x += 2;
                button_y -= 10;
            }
            if button_y + 9 <= visible_y0 || button_y >= visible_y1 {
                continue;
            }
            let locked = level > self.level_max;
            let (background, text) = if level == self.level {
                (12, 7)
            } else if self.level_max == level && is_boss(level) && !self.completed[30] {
                (9, 1)
            } else if locked {
                (13, 13)
            } else {
                (6, 1)
            };
            p.rectfill(
                button_x - 4,
                button_y,
                button_x + 20,
                button_y + 8,
                background,
            );
            p.rectfill(
                button_x - 5,
                button_y + 1,
                button_x + 21,
                button_y + 7,
                background,
            );
            let number_x = button_x + 9 - 2 * digit_count(level);
            print_num(p, level, number_x, button_y + 2, text);
            p.spr(
                if self.level_completed(level) {
                    111
                } else {
                    110
                },
                button_x - 4,
                button_y,
                1,
                1,
                false,
                false,
            );
            if is_boss(level) {
                p.spr(126, button_x + 13, button_y, 1, 1, false, false);
            }
            if locked {
                p.spr(125, button_x + 4, button_y, 1, 1, false, false);
            }
        }
        self.draw_bestcount(p);
        p.spr(149, 68, 120, 1, 1, false, false);
        p.print("achievements", 76, 122, 6);
        let completed = self.completed.iter().filter(|&&done| done).count();
        let requirement = if self.level_max <= 9 {
            Some((28, 17, 8))
        } else if self.level_max <= 19 && self.completed[9] {
            Some((61, 14, 16))
        } else if self.level_max <= 29 && self.completed[19] {
            Some((94, 11, 24))
        } else {
            None
        };
        if let Some((x, y, required)) = requirement {
            p.sspr(0, 72, 32, 11, x - 5, y, 32, 11, false, false);
            print_num(p, completed, x + 12 - 4 * digit_count(completed), y + 2, 1);
            print_num(p, required, x + 16, y + 2, 1);
        }
        p.circfill(
            114 + self.level as i32 % 3,
            120 - self.level as i32 * 17 / 10,
            1 + (self.frame as i32 % 4) / 3,
            if self.frame % 8 > 3 { 7 } else { 12 },
        );
        let boss_level = if self.level_max <= 10 {
            10
        } else if self.level_max <= 20 {
            20
        } else if self.level_max <= 30 {
            30
        } else {
            31
        };
        let angle = (self.frame % 60) as f32 / 60.0 * core::f32::consts::TAU;
        p.circfill(
            117 + (supren_math::sin(angle) * 5.0) as i32,
            120 - boss_level * 17 / 10 + (supren_math::cos(angle) * 2.0) as i32,
            1 + (self.frame as i32 % 4) / 3 + boss_level % 10,
            if self.frame % 8 > 3 { 9 } else { 8 },
        );
    }

    #[no_panic]
    fn draw_achievements<P: crate::pico8::Pico8>(&mut self, p: &mut P) {
        p.rectfill(0, 0, 127, 127, 0);
        p.map(96, 48, 0, 0, 32, 32, 0);
        p.map(48, 56, 0, 68, 16, 8, 0);
        self.draw_snow(p);
        p.map(16, 48, 112, 64, 1, 8, 0);
        p.rectfill(12, 28, 116, 50, 14);
        p.rect(13, 29, 115, 49, 0);
        p.map(48, 48, 0, -8, 16, 8, 0);
        p.sspr(59, 75, 66, 10, 31, 34, 66, 10, false, false);
        p.rectfill(2, 5, 125, 124, 14);
        p.rect(2, 5, 125, 124, 0);
        print_centered_outlined(
            p,
            if self.boss_life == 0 {
                "thanks for playing!"
            } else {
                "achievements"
            },
            0,
            3,
            if self.boss_life == 0 { 10 } else { 12 },
            1,
            0,
        );
        // The cart's single string carries `\|p` P8SCII cursor-offset codes
        // that space these onto 15px rows so each line sits under its own
        // achievement title. A plain `\n` advances only 6px, which piles all
        // six lines on top of the titles, so the rows are placed explicitly.
        for (line, line_y) in [
            ("there are 30 ice blocks", 19),
            ("hit an enemy 10 tiles away", 34),
            ("400 actions (limit: 800)", 49),
            ("lead a ball off screen", 64),
            ("completed all levels,", 79),
            ("total acts less than 1600", 85),
        ] {
            p.print(line, 15, line_y, 6);
        }
        for (index, (label, y)) in [
            ("full of ice", 12),
            ("long shot", 27),
            ("half of action limit", 42),
            ("bye!", 57),
            ("the seeker", 72),
        ]
        .into_iter()
        .enumerate()
        {
            // Cart's `printc` call for these lines omits `align`, so unlike
            // the title/level-grid text above, these are left-anchored at
            // x=15, not screen-centered.
            p.print_outlined(
                label,
                15,
                y,
                if self.achievement_flags[index] { 7 } else { 5 },
                1,
            );
        }
        for (index, &achieved) in self.achievement_flags.iter().enumerate() {
            p.spr(
                if achieved { 149 } else { 148 },
                5,
                11 + index as i32 * 15,
                1,
                1,
                false,
                false,
            );
        }
        let total_x = 124 - (12 + digit_count(self.total_actions as usize)) * 4;
        p.print(
            "total acts:",
            total_x,
            117,
            if self.achievement_flags[4] { 9 } else { 1 },
        );
        print_num(
            p,
            self.total_actions as usize,
            total_x + 12 * 4,
            117,
            if self.achievement_flags[4] { 9 } else { 1 },
        );
        for row in 0..4 {
            for column in 0..10 {
                let index = row * 10 + column;
                if index == 30 && self.level_max < 31 {
                    break;
                }
                let best = self.best_actions.get(index).copied().unwrap_or(0);
                let done = best != 0;
                let x = 4 + column as i32 * 12;
                let y = 92 + row as i32 * 8;
                p.rectfill(x, y, x + 10, y + 6, if done { 4 } else { 5 });
                print_num(
                    p,
                    best as usize,
                    x + 6 - 2 * digit_count(best as usize),
                    y + 1,
                    if done { 9 } else { 5 },
                );
                if column == 9 || index == 30 {
                    p.rectfill(x + 11, y, x + 11, y + 6, if done { 8 } else { 2 });
                    break;
                }
            }
        }
    }

    #[no_panic]
    fn draw_event<P: crate::pico8::Pico8>(&self, p: &mut P) {
        p.rectfill(0, 0, 127, 127, 0);
        // Cart pokes 0x5f2c=3 on entering the event, which puts PICO-8 into
        // 64x64 screen mode (every pixel doubled), and back to 0 on exit.
        // We have no screen-mode support, so the same 64x64 layout is drawn
        // scaled 2x by hand. Every coordinate below is cart-space.
        let timer = self.player_wait as i32;
        for tile_y in 0..8 {
            for tile_x in 0..8 {
                let tile = data::mget(20 + tile_x, 56 + tile_y);
                if tile == 0 {
                    continue;
                }
                blit2x(p, tile as i32, tile_x * 16, tile_y * 16, false);
            }
        }
        // Negative radii draw nothing in PICO-8; clamping to 0 would leave a
        // stray dot on screen for the whole cutscene.
        let flash = (timer - 70) * 3;
        if flash >= 0 {
            p.circfill(68, 68, flash * 2, 9);
        }
        let ring = (timer - 50) * 2;
        if ring >= 0 {
            p.circ(68, 68, ring * 2, 8);
        }
        let head = if timer > 50 {
            112
        } else if timer > 42 {
            117
        } else {
            116
        };
        blit2x(p, head, 64, 60, false);
        match self.level {
            10 => self.draw_event_wave(p, 3, false),
            20 => self.draw_event_wave(p, 5, false),
            30 => {
                self.draw_event_wave(p, 3, false);
                self.draw_event_wave(p, 5, true);
            }
            _ => {}
        }
    }

    #[no_panic]
    fn draw_event_wave<P: crate::pico8::Pico8>(&self, p: &mut P, count: i32, bili: bool) {
        for index in 1..=count {
            let elapsed = 40 - self.player_wait as i32;
            if bili {
                // Cart draws the bili wave only once event_timer < 40, and
                // uses a /3 vertical divisor (the eye wave uses /3.5).
                if self.player_wait < 40 {
                    p.circfill(
                        (16 - elapsed * 3 / 2 + index * 4) * 2,
                        (32 - elapsed * index / 3) * 2,
                        (2 + self.frame as i32 % 7 / 3) * 2,
                        if self.frame % 8 > 3 { 9 } else { 10 },
                    );
                }
            } else {
                let sprite = if self.player_wait > 40 {
                    12
                } else {
                    96 + (self.frame as i32 % 12) / 3
                };
                blit2x(
                    p,
                    sprite,
                    (14 - elapsed + index * 4) * 2,
                    (32 - elapsed * index * 2 / 7) * 2,
                    true,
                );
            }
        }
    }

    #[no_panic]
    fn draw_playing<P: crate::pico8::Pico8>(&mut self, p: &mut P) {
        p.rectfill(
            0,
            0,
            127,
            127,
            if self.level >= 21 {
                1
            } else if self.level >= 11 {
                13
            } else {
                12
            },
        );
        let descriptor = self.descriptor();
        let scene_y = if self.level <= 3 {
            96
        } else if self.level <= 7 {
            104
        } else if self.level <= 14 {
            112
        } else if self.level <= 19 {
            120
        } else {
            128
        };
        p.map(112, 56, 0, scene_y, 16, 4, 0);
        self.draw_snow(p);
        p.map(
            112 + self.level_offset_x() / 8,
            60,
            self.level_offset_x(),
            self.level_offset_y() + descriptor.height as i32 * 8,
            descriptor.width as i32,
            16,
            0,
        );
        p.rectfill(
            self.level_offset_x() + 8,
            self.level_offset_y(),
            self.level_offset_x() + descriptor.width as i32 * 8 - 8,
            self.level_offset_y() + descriptor.height as i32 * 8 - 1,
            0,
        );
        let (visible_y0, visible_y1) = p.visible_y_range();
        let level_y0 = self.level_offset_y();
        let first_tile_y = ((visible_y0 - level_y0).div_euclid(8)).max(0) as usize;
        let last_tile_y =
            ((visible_y1 - level_y0 + 7).div_euclid(8)).clamp(0, descriptor.height as i32) as usize;
        for y in first_tile_y..last_tile_y {
            for x in 0..descriptor.width as usize {
                let tile = self.tile(x, y);
                // PICO-8 `map()` skips cell value 0; sprite 0 is a visible
                // glyph here, so drawing it would speckle the whole level.
                if tile == 0 {
                    continue;
                }
                p.spr(
                    tile as i32,
                    self.level_offset_x() + x as i32 * 8,
                    self.level_offset_y() + y as i32 * 8,
                    1,
                    1,
                    false,
                    false,
                );
            }
        }
        self.draw_tile_effects(
            p,
            descriptor.width as usize,
            descriptor.height as usize,
            first_tile_y,
            last_tile_y,
        );
        for enemy in self.live_enemies() {
            if enemy.state == EnemyState::Dead {
                continue;
            }
            if enemy.kind == EnemyType::Boss {
                if self.boss_life > 0 && self.player_state != PlayerState::Clear {
                    p.rectfill(
                        self.level_offset_x()
                            + enemy.px as i32 / 10
                            + (self.frame as i32 + 15) % 60 / 30,
                        self.level_offset_y() + enemy.py as i32 / 10 + 5,
                        self.level_offset_x() + enemy.px as i32 / 10 + 7
                            - (self.frame as i32 + 15) % 60 / 30,
                        self.level_offset_y() + enemy.py as i32 / 10 + 7,
                        1,
                    );
                }
                continue;
            }
            let enemy_x = self.level_offset_x() + enemy.px as i32 / 10;
            let enemy_y = self.level_offset_y() + enemy.py as i32 / 10;
            let sprite = match enemy.kind {
                EnemyType::Bon => 104,
                EnemyType::Eye => 96,
                EnemyType::Bili => 0,
                EnemyType::Boss => 112,
            };
            if enemy.kind == EnemyType::Bili {
                p.circfill(
                    enemy_x + 4,
                    enemy_y + 4,
                    2 + self.frame as i32 % 7 / 3,
                    if self.frame % 8 > 3 { 9 } else { 10 },
                );
            } else {
                let sprite = if enemy.kind == EnemyType::Eye && enemy.state == EnemyState::Turn {
                    if enemy.wait > 15 {
                        100
                    } else if enemy.wait > 10 {
                        101
                    } else if enemy.wait > 5 {
                        102
                    } else {
                        103
                    }
                } else {
                    sprite + (self.frame as i32 / 3) % 4
                };
                p.spr(sprite, enemy_x, enemy_y, 1, 1, enemy.dx < 0, false);
            }
        }
        if self.level == 31 {
            if self.animate_this_draw && self.boss_life == 0 {
                for enemy in self.live_enemies_mut() {
                    if enemy.kind == EnemyType::Boss {
                        enemy.px += 8;
                    }
                }
            }
            if let Some(boss) = self
                .live_enemies()
                .iter()
                .find(|enemy| enemy.kind == EnemyType::Boss && enemy.state != EnemyState::Dead)
            {
                let angle = (self.frame % 60) as f32 / 60.0 * core::f32::consts::TAU;
                let wobble_x = (supren_math::sin(angle) * 0.5) as i32;
                let wobble_y = (supren_math::cos(angle) * 2.0) as i32;
                let boss_x = self.level_offset_x() + boss.px as i32 / 10 + wobble_x;
                let boss_y = self.level_offset_y() + boss.py as i32 / 10 + wobble_y - 3;
                p.spr(
                    (if self.boss_wait > 0 { 114 } else { 112 }) + (self.frame as i32 % 8) / 4,
                    boss_x,
                    boss_y,
                    1,
                    1,
                    false,
                    false,
                );
                let ring = match self.boss_life {
                    3 => 7,
                    2 => 5,
                    _ => 0,
                };
                if ring > 0 {
                    p.circ(
                        boss_x + 4,
                        boss_y + 3,
                        ring,
                        if self.frame % 4 > 1 { 10 } else { 9 },
                    );
                }
            }
            if self.animate_this_draw {
                self.boss_wait = self.boss_wait.saturating_sub(1);
            }
            let attack_x = self.level_offset_x() + self.boss_attack_x as i32 * 8;
            let attack_y = self.level_offset_y() + self.boss_attack_y as i32 * 8;
            if self.boss_timer <= 70 && self.boss_timer > 10 {
                p.spr(
                    176 + ((self.boss_timer as i32 - 10) % 60) / 4,
                    attack_x,
                    attack_y,
                    1,
                    1,
                    false,
                    false,
                );
            } else if self.boss_timer <= 8 {
                let color = if self.boss_timer < 2 {
                    9
                } else if self.boss_timer < 5 {
                    10
                } else {
                    7
                };
                p.rectfill(
                    attack_x + 4 - self.boss_timer as i32 / 2,
                    0,
                    attack_x + 5 + self.boss_timer as i32 / 2,
                    attack_y + 7,
                    color,
                );
            }
        }
        if !self.player_down {
            let px = if self.player_state == PlayerState::Moving {
                self.player_px as i32
            } else {
                self.level_offset_x() + self.player_x as i32 * 8
            };
            let py = if self.player_state == PlayerState::Moving {
                self.player_py as i32
            } else {
                self.level_offset_y() + self.player_y as i32 * 8
            };
            let flip = self.facing == 4;
            match self.player_state {
                PlayerState::Start => {
                    p.circfill(px + 4, py + 4, self.player_wait as i32 / 3, 7);
                    p.circ(px + 4, py + 4, self.player_wait as i32 / 2, 12);
                    p.spr(
                        if self.player_wait >= 18 {
                            75
                        } else if self.player_wait > 6 {
                            74
                        } else {
                            84
                        },
                        px,
                        py,
                        1,
                        1,
                        false,
                        false,
                    );
                }
                PlayerState::Magic => p.spr(
                    if self.player_wait > 6 { 83 } else { 84 },
                    px,
                    py,
                    1,
                    1,
                    flip,
                    false,
                ),
                PlayerState::Falling => p.spr(
                    if self.player_wait > 6 { 89 } else { 90 },
                    px,
                    py,
                    1,
                    1,
                    false,
                    false,
                ),
                PlayerState::Miss => {}
                PlayerState::Kick => p.spr(
                    if self.player_wait > 4 { 85 } else { 86 },
                    px,
                    py,
                    1,
                    1,
                    flip,
                    false,
                ),
                PlayerState::Clear => {
                    // Cart: `if (game_fcount%18)/9 == 1 then sfx"8" end`,
                    // inside the draw. It re-triggers on every frame of the
                    // second half of the cycle; firing once per cycle at the
                    // flip gives the same audible sparkle without queueing
                    // nine copies of it.
                    if self.animate_this_draw && self.frame % 18 == 9 {
                        self.queue_sfx(8);
                    }
                    p.spr(87 + (self.frame as i32 % 18) / 9, px, py, 1, 1, flip, false)
                }
                _ if self.magic_ready => p.spr(83, px, py, 1, 1, flip, false),
                _ => p.spr(81 + self.player_frame as i32, px, py, 1, 1, flip, false),
            }
            if self.player_state == PlayerState::Magic {
                let (dx, dy) = dir_delta(self.facing);
                p.spr(
                    if self.player_wait > 6 { 72 } else { 73 },
                    px + dx as i32 * 8,
                    py + dy as i32 * 8,
                    1,
                    1,
                    false,
                    false,
                );
            } else if self.player_state != PlayerState::Miss {
                if self.magic_ready {
                    if self.facing != 1 {
                        p.sspr(0, 40, 4, 4, px + 3, py - 4, 4, 4, false, false);
                    }
                    if self.facing != 2 {
                        p.sspr(4, 40, 4, 4, px + 9, py + 2, 4, 4, false, false);
                    }
                    if self.facing != 3 {
                        p.sspr(4, 44, 4, 4, px + 3, py + 9, 4, 4, false, false);
                    }
                    if self.facing != 4 {
                        p.sspr(0, 44, 4, 4, px - 4, py + 2, 4, 4, false, false);
                    }
                }
                let (dx, dy) = dir_delta(self.facing);
                p.spr(
                    if self.magic_ready && self.frame % 4 <= 1 {
                        109
                    } else {
                        108
                    },
                    px + dx as i32 * 8,
                    py + dy as i32 * 8,
                    1,
                    1,
                    false,
                    false,
                );
            }
        }
        self.draw_object(p);
        let (visible_y0, visible_y1) = p.visible_y_range();
        if visible_y0 < 11 && visible_y1 > 0 {
            p.rectfill(
                3,
                0,
                39,
                10,
                if self.level >= 21 {
                    8
                } else if self.level >= 11 {
                    9
                } else {
                    13
                },
            );
            p.print("level", 6, 3, 7);
            print_num(p, self.level, 30, 3, 7);
            self.draw_bestcount(p);
        }
        if visible_y1 > 105 && !self.player_down && self.player_state != PlayerState::Clear {
            if self.magic_ready {
                p.print_outlined("hold X", 1, 105, 9, 0);
                p.print_outlined("+ turn", 4, 113, 6, 0);
                p.print_outlined("release X: ice", 4, 119, 6, 0);
            } else {
                p.print_outlined("hold X >", 1, 122, 6, 0);
            }
            if !is_boss(self.level) || self.level_completed(self.level) {
                let color = if self.level_actions == 0 || !self.level_undoable {
                    5
                } else if self.button(4) && !self.button(5) {
                    9
                } else {
                    6
                };
                if self.level_completed(self.level) {
                    let count = self.level_actions as usize;
                    let width = 10 + digit_count(count);
                    let x = 128 - (width + 1) * 4;
                    p.print_outlined("O undo(", x, 122, color, 0);
                    print_num_outlined(p, count, x + 28, 122, color, 0);
                    p.print_outlined(")", x + 28 + digit_count(count) * 4, 122, color, 0);
                } else {
                    p.print_outlined("O undo", 128 - 7 * 4, 122, color, 0);
                }
            }
        }
        if self.player_down && visible_y0 < 80 && visible_y1 > 48 {
            p.rectfill(0, 48, 127, 80, 8);
            print_centered_outlined(p, "X retry", 0, 58, 7, 0, 0);
            print_centered_outlined(p, "O select level", 0, 64, 7, 0, 0);
        }
        if self.level_complete {
            draw_banner(p, "level complete", self.player_wait as i32, 14, 3, 164);
        } else if self.new_best {
            draw_banner(p, "new record", self.player_wait as i32, 14, 3, 150);
        }
        if self.popup_timer > 0 {
            let text = match self.popup_id {
                32 => "full of ice",
                33 => "long shot",
                34 => "half of action limit",
                35 => "bye!",
                36 => "the seeker",
                _ => "",
            };
            draw_banner(p, text, self.popup_timer as i32, 26, 13, 149);
        }
    }

    /// Cart `bestcount_draw`: a `\^:` crown glyph at x=87 (8px advance), four
    /// spaces, then "ACTS" at x=111. Both strings pass `c2=0`, so they are
    /// black-outlined. The best count is right-aligned ending at x=103.
    #[no_panic]
    fn draw_bestcount<P: crate::pico8::Pico8>(&self, p: &mut P) {
        let (visible_y0, visible_y1) = p.visible_y_range();
        if visible_y0 >= 9 || visible_y1 <= 3 {
            return;
        }
        const CROWN: [u8; 5] = [0x49, 0x2a, 0x3e, 0x3e, 0x3e];
        for (row, bits) in CROWN.iter().enumerate() {
            for column in 0..8 {
                if bits & (1 << column) != 0 {
                    p.pset(87 + column, 3 + row as i32, 6);
                }
            }
        }
        p.print_outlined("ACTS", 111, 3, 6, 0);
        let best = self.best(self.level);
        if best <= 1 {
            print_centered_outlined(p, "---", 39, 3, 6, 0, 0);
        } else {
            let text_x = 103 - 2 * digit_count(best as usize);
            print_num_outlined(p, best as usize, text_x, 3, 6, 0);
        }
    }

    #[no_panic]
    fn draw_object<P: crate::pico8::Pico8>(&self, p: &mut P) {
        if self.object_state == ObjectState::Hidden {
            return;
        }

        let sprite = match self.object_state {
            ObjectState::Moving => {
                if self.object_is_ice {
                    65
                } else {
                    66
                }
            }
            ObjectState::Falling => {
                if self.object_is_ice {
                    if self.object_timer > 6 { 67 } else { 68 }
                } else if self.object_timer > 6 {
                    69
                } else {
                    70
                }
            }
            ObjectState::Steam | ObjectState::Hidden => 0,
        };
        if self.object_state == ObjectState::Steam {
            return;
        }

        let travel = if self.object_state == ObjectState::Falling {
            (12 - self.object_timer as i32) / 8
        } else {
            0
        };
        let (x, y) = if self.object_state == ObjectState::Moving {
            (self.object_px as i32, self.object_py as i32)
        } else {
            (
                self.level_offset_x() + self.object_x as i32 * 8 + self.object_dx as i32 * travel,
                self.level_offset_y() + self.object_y as i32 * 8 + self.object_dy as i32 * travel,
            )
        };
        p.spr(sprite, x, y, 1, 1, false, false);
    }

    #[no_panic]
    fn draw_tile_effects<P: crate::pico8::Pico8>(
        &self,
        p: &mut P,
        width: usize,
        height: usize,
        first_y: usize,
        last_y: usize,
    ) {
        for y in first_y..last_y.min(height) {
            for x in 0..width {
                let tile = self.tile(x, y);
                let sx = self.level_offset_x() + x as i32 * 8;
                let sy = self.level_offset_y() + y as i32 * 8;
                if data::fget(tile, 5)
                    && x < width
                    && data::fget(self.tile_or_cart(x as i8 + 1, y as i8), 7)
                {
                    p.spr(64, sx, sy, 1, 1, false, false);
                }
                if data::fget(tile, 7) {
                    if y > 0 && data::fget(self.tile(x, y - 1), 7) {
                        p.spr(92, sx, sy, 1, 1, false, false);
                    }
                    if x + 1 < width && data::fget(self.tile(x + 1, y), 7) {
                        p.spr(93, sx, sy, 1, 1, false, false);
                    }
                    if x > 0 && data::fget(self.tile(x - 1, y), 7) {
                        p.spr(95, sx, sy, 1, 1, false, false);
                    }
                    if y + 1 < height && data::fget(self.tile(x, y + 1), 7) {
                        p.spr(94, sx, sy, 1, 1, false, false);
                    }
                }
                if data::fget(tile, 7) || tile == 32 {
                    let mut flags = self.tile_effect_flags(x, y, width, height);
                    if flags & 8 != 0 {
                        p.spr(79, sx, sy, 1, 1, false, false);
                        flags &= !8;
                    }
                    if flags & 4 != 0 {
                        p.spr(78, sx, sy, 1, 1, false, false);
                        flags &= !4;
                    }
                    if flags & 1 != 0 {
                        p.spr(76, sx, sy, 1, 1, false, false);
                    }
                    if flags & 2 != 0 {
                        p.spr(77, sx, sy, 1, 1, false, false);
                    }
                }
            }
        }
    }

    #[no_panic]
    fn tile_effect_flags(&self, x: usize, y: usize, width: usize, height: usize) -> u8 {
        let mut flags = 0;
        if y > 0 && data::fget(self.tile_or_cart(x as i8, y as i8 - 1), 3) {
            flags |= 1;
        }
        if x < width && data::fget(self.tile_or_cart(x as i8 + 1, y as i8), 4) {
            flags |= 2;
        }
        if y < height && data::fget(self.tile_or_cart(x as i8, y as i8 + 1), 1) {
            flags |= 4;
        }
        if x > 0 && data::fget(self.tile_or_cart(x as i8 - 1, y as i8), 2) {
            flags |= 8;
        }
        flags
    }

    #[no_panic]
    pub fn take_sfx(&mut self) -> Option<u8> {
        if self.pending_sfx.is_empty() {
            None
        } else {
            Some(self.pending_sfx.remove(0))
        }
    }

    #[no_panic]
    pub fn take_music(&mut self) -> Option<(i16, i16, i16)> {
        if self.pending_music.is_empty() {
            None
        } else {
            Some(self.pending_music.remove(0))
        }
    }

    #[no_panic]
    fn queue_sfx(&mut self, id: u8) {
        let _ = self.pending_sfx.push(id);
    }

    #[no_panic]
    fn queue_music(&mut self, track: i16, fade: i16, mask: i16) {
        let _ = self.pending_music.push((track, fade, mask));
    }

    #[no_panic]
    fn rand(&mut self, max: i16) -> i16 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng % max as u32) as i16
    }

    #[no_panic]
    fn init_particles(&mut self) {
        self.miss_particles = [Particle::EMPTY; 16];
        self.steam_particles = [Particle::EMPTY; 8];
    }

    #[no_panic]
    fn init_snow(&mut self, level: usize) {
        // Cart: blizzard_scale = level == 0 ? .4 : .4 + level / 40.
        // Store positions in quarter-pixels.
        let scale = 400 + (level as i32 * 25);
        for index in 0..self.snow_particles.len() {
            let cloud = index < 17;
            let x = self.rand(512);
            let y = self.rand(if cloud { 256 } else { 512 });
            let dx = if cloud {
                // 0.6 + rnd(1) * scale pixels per cart draw.
                2 + self.rand(1000) as i32 * scale * 4 / 1_000_000
            } else {
                // 0.5 + rnd(4) * scale pixels per cart draw.
                2 + self.rand(1000) as i32 * scale * 16 / 1_000_000
            };
            let radius = if cloud { 32 + self.rand(32) as u8 } else { 1 };
            let particle = &mut self.snow_particles[index];
            particle.active = true;
            particle.x = x;
            particle.y = y;
            particle.dx = dx as i16;
            particle.dy = if cloud { 0 } else { 2 };
            particle.radius = radius;
            particle.life = 1;
            particle.color = if index < 17 { 6 } else { 7 };
        }
    }

    #[no_panic]
    fn init_miss_particles(&mut self) {
        let x = self.level_offset_x() as i16 + self.player_x as i16 * 8 + 4;
        let y = self.level_offset_y() as i16 + self.player_y as i16 * 8 + 4;
        let sin8 = [0, 3, 4, 3, 0, -3, -4, -3];
        let cos8 = [4, 3, 0, -3, -4, -3, 0, 3];
        for i in 1..=2 {
            for direction in 0..8 {
                let index = (i - 1) * 8 + direction;
                let particle = &mut self.miss_particles[index];
                particle.active = true;
                particle.x = x * 4;
                particle.y = y * 4;
                particle.dx = sin8[direction] * i as i16;
                particle.dy = cos8[direction] * i as i16;
                particle.radius = 0;
                particle.life = 15;
                particle.color = 12;
            }
        }
    }

    #[no_panic]
    fn init_steam_particles(&mut self) {
        self.init_steam_particles_at(self.object_x, self.object_y, self.object_dx, self.object_dy);
    }

    #[no_panic]
    fn init_steam_particles_at(&mut self, cell_x: i8, cell_y: i8, dx: i8, dy: i8) {
        let x = self.level_offset_x() as i16 + cell_x as i16 * 8 + 4;
        let y = self.level_offset_y() as i16 + cell_y as i16 * 8 + 4;
        self.init_steam_particles_screen(x, y, dx, dy);
    }

    #[no_panic]
    fn init_steam_particles_screen(&mut self, x: i16, y: i16, dx: i8, dy: i8) {
        for index in 0..self.steam_particles.len() {
            let spawn_x = x + 2 + self.rand(4);
            let spawn_y = y + 4 + self.rand(4);
            let drift_x = self.rand(3) * dx as i16 * 2;
            let drift_y = self.rand(3) * dy as i16 * 2;
            let particle = &mut self.steam_particles[index];
            particle.active = true;
            particle.x = spawn_x * 4;
            particle.y = spawn_y * 4;
            particle.dx = drift_x;
            particle.dy = drift_y;
            particle.radius = 10;
            particle.life = 15;
            particle.color = 9;
        }
    }

    #[no_panic]
    fn draw_snow<P: crate::pico8::Pico8>(&mut self, p: &mut P) {
        let advance = self.animate_this_draw;
        let (visible_y0, visible_y1) = p.visible_y_range();
        let cloud_color = if self.mode == GameMode::Playing {
            if self.level <= 20 { 6 } else { 13 }
        } else {
            1
        };
        p.rectfill(0, 0, 128, 16, cloud_color);
        for (index, particle) in self.snow_particles.iter_mut().enumerate() {
            if !particle.active {
                continue;
            }
            if self.mode == GameMode::Achievements && index >= 17 {
                continue;
            }
            particle.color = if index < 17 { cloud_color as u8 } else { 7 };
            if advance {
                particle.x += particle.dx;
                particle.y += particle.dy;
            }
            let x = particle.x as i32 / 4;
            let y = particle.y as i32 / 4;
            if index < 17 {
                if advance && particle.x > 512 {
                    particle.x = -(particle.radius as i16 * 4);
                    particle.y = ((index as i16 * 13) % 72 - 8) * 4;
                }
                if y + 16 <= visible_y0 || y >= visible_y1 {
                    continue;
                }
                p.rectfill(
                    x,
                    y,
                    x + particle.radius as i32,
                    y + 4 + (128 - particle.radius as i32) * 12 / 128,
                    particle.color as i32,
                );
            } else {
                if advance && particle.x > 528 {
                    particle.x = -16;
                    particle.y = ((index as i16 * 17) % 512) - 64;
                }
                if y + 2 <= visible_y0 || y >= visible_y1 {
                    continue;
                }
                p.rectfill(x, y, x + 1, y + 1, particle.color as i32);
            }
        }
    }

    #[no_panic]
    fn draw_effect_particles<P: crate::pico8::Pico8>(&mut self, p: &mut P, scale: i32) {
        let advance = self.animate_this_draw;
        for particle in &mut self.miss_particles {
            if !particle.active {
                continue;
            }
            if advance {
                particle.x += particle.dx;
                particle.y += particle.dy;
                particle.life = particle.life.saturating_sub(1);
            }
            if particle.life == 0 {
                particle.active = false;
            } else {
                p.circfill(
                    particle.x as i32 / 4 * scale,
                    particle.y as i32 / 4 * scale,
                    particle.life as i32 / 3 * scale,
                    12 + particle.life as i32 % 2,
                );
            }
        }
        for particle in &mut self.steam_particles {
            if !particle.active {
                continue;
            }
            if advance {
                particle.x += particle.dx;
                particle.y += particle.dy;
                particle.y -= 12 / particle.life.max(1) as i16;
                particle.radius = particle.radius.saturating_sub(1);
                particle.life = particle.life.saturating_sub(1);
                if particle.radius <= 6 {
                    particle.color = 7;
                }
            }
            if particle.life == 0 || particle.radius == 0 {
                particle.active = false;
            } else {
                p.circfill(
                    particle.x as i32 / 4 * scale,
                    particle.y as i32 / 4 * scale,
                    (particle.radius as i32 + 1) / 2 * scale,
                    particle.color as i32,
                );
            }
        }
        if scale == 1 && self.object_state == ObjectState::Steam && self.object_timer > 8 {
            p.circ(
                self.level_offset_x() + self.object_x as i32 * 8 + 4,
                self.level_offset_y() + self.object_y as i32 * 8 + 4,
                75 / self.object_timer as i32,
                8,
            );
        }
    }

    #[no_panic]
    fn level_offset_x(&self) -> i32 {
        64 - self.descriptor().width as i32 * 4 + (self.descriptor().width as i32 % 2) * 4
    }
    #[no_panic]
    fn level_offset_y(&self) -> i32 {
        64 - self.descriptor().height as i32 * 4 + (self.descriptor().height as i32 % 2) * 4
    }
}

#[no_panic]
fn digit_count(value: usize) -> i32 {
    if value < 10 {
        1
    } else if value < 100 {
        2
    } else if value < 1_000 {
        3
    } else if value < 10_000 {
        4
    } else {
        5
    }
}

#[no_panic]
fn draw_x_button<P: crate::pico8::Pico8>(p: &mut P, x: i32, y: i32, color: i32) {
    p.rectfill(x, y + 1, x + 7, y + 6, 0);
    p.rectfill(x + 1, y, x + 6, y + 7, 0);
    p.rectfill(x + 1, y + 1, x + 6, y + 6, color);
    p.line(x + 2, y + 2, x + 5, y + 5, 0);
    p.line(x + 5, y + 2, x + 2, y + 5, 0);
}

#[no_panic]
fn draw_o_button<P: crate::pico8::Pico8>(p: &mut P, x: i32, y: i32, color: i32) {
    p.circfill(x + 4, y + 4, 4, 0);
    p.circfill(x + 4, y + 4, 3, color);
    p.circfill(x + 4, y + 4, 1, 0);
}

/// Cart `printc` with `align == 1`: centre on `x + 64`, minus half the string
/// width. `outline` is the cart's `c2` argument, which is not always 1.
#[no_panic]
fn print_centered_outlined<P: crate::pico8::Pico8>(
    p: &mut P,
    text: &str,
    x: i32,
    y: i32,
    color: i32,
    outline: i32,
    wide_chars: i32,
) {
    let x = x + 64 - (text.len() as i32 + wide_chars) * 2;
    p.print_outlined(text, x, y, color, outline);
}

/// Cart `printc(s, 126+max((timer-50)*4, 0), y, 7, 1, 2, 0, bgc, icon)`:
/// right-aligned, slides in from the right edge, with a bordered background
/// box and a leading icon sprite.
#[no_panic]
fn draw_banner<P: crate::pico8::Pico8>(
    p: &mut P,
    text: &str,
    timer: i32,
    y: i32,
    background: i32,
    icon: i32,
) {
    if text.is_empty() {
        return;
    }
    let width = text.len() as i32 * 4;
    let x = 126 + (timer - 50).max(0) * 4 - width;
    p.rectfill(x - 14, y - 3, x + width + 4, y + 7, background);
    p.rect(x - 14, y - 3, x + width + 4, y + 7, 1);
    p.spr(icon, x - 11, y - 2, 1, 1, false, false);
    p.print_outlined(text, x, y, 7, 1);
}

#[no_panic]
fn print_num_outlined<P: crate::pico8::Pico8>(
    p: &mut P,
    value: usize,
    x: i32,
    y: i32,
    color: i32,
    outline: i32,
) {
    with_num_str(value, |text| p.print_outlined(text, x, y, color, outline));
}

#[no_panic]
fn with_num_str(value: usize, mut f: impl FnMut(&str)) {
    let mut buf = [0u8; 10];
    let mut n = value;
    let mut len = 0;
    loop {
        buf[buf.len() - 1 - len] = b'0' + (n % 10) as u8;
        len += 1;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if let Ok(text) = core::str::from_utf8(&buf[buf.len() - len..]) {
        f(text);
    }
}

#[no_panic]
fn print_num<P: crate::pico8::Pico8>(p: &mut P, value: usize, x: i32, y: i32, color: i32) {
    let mut buf = [0u8; 10];
    let mut n = value;
    let mut len = 0;
    loop {
        buf[buf.len() - 1 - len] = b'0' + (n % 10) as u8;
        len += 1;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if let Ok(text) = core::str::from_utf8(&buf[buf.len() - len..]) {
        p.print(text, x, y, color);
    }
}

/// Draw sprite `n` at double size, emulating PICO-8's 64x64 screen mode for
/// the pre-boss cutscene. `dx`/`dy` are already in doubled screen space.
#[no_panic]
fn blit2x<P: crate::pico8::Pico8>(p: &mut P, n: i32, dx: i32, dy: i32, flip_x: bool) {
    p.sspr(
        (n % 16) * 8,
        (n / 16) * 8,
        8,
        8,
        dx,
        dy,
        16,
        16,
        flip_x,
        false,
    );
}

/// Cart `px2int` ("kirisute"): the cell the object has settled into. PICO-8's
/// `sgn(0)` is 1, so a zero component rounds the same way as a positive one.
#[no_panic]
fn settle_cell(local: i16, d: i8) -> i16 {
    if d < 0 {
        ceil_div8(local)
    } else {
        local.div_euclid(8)
    }
}

/// Cart `px2intf` ("kiriage"): the cell the object's leading edge has reached.
#[no_panic]
fn lead_cell(local: i16, d: i8) -> i16 {
    if d < 0 {
        local.div_euclid(8)
    } else {
        ceil_div8(local)
    }
}

#[no_panic]
fn ceil_div8(value: i16) -> i16 {
    -((-value).div_euclid(8))
}

#[no_panic]
fn dir_delta(direction: u8) -> (i8, i8) {
    match direction {
        1 => (0, -1),
        2 => (1, 0),
        3 => (0, 1),
        4 => (-1, 0),
        _ => (0, 0),
    }
}

#[no_panic]
fn approach(value: i16, target: i16, step: i16) -> i16 {
    if value < target {
        (value + step).min(target)
    } else {
        (value - step).max(target)
    }
}

#[no_panic]
pub fn is_boss(level: usize) -> bool {
    level.is_multiple_of(10) || level == 31
}

/// Cart `is_iceblock` is `fget(spr, 6)`, which covers 34/35/42/43 as well as
/// 48..=63. The first four are produced by the shadow pass in `iceblock_reset`
/// (50->34, 51->35, 58->42, 59->43); treating them as non-ice makes those
/// blocks permanently unmeltable.
#[no_panic]
fn is_ice_tile(tile: u8) -> bool {
    data::fget(tile, 6)
}

#[no_panic]
fn flag_to_iceblock(up: bool, right: bool, down: bool, left: bool) -> u8 {
    48 | u8::from(up) | (u8::from(right) << 1) | (u8::from(down) << 2) | (u8::from(left) << 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CryomancerSaveData;

    #[test]
    fn level_one_loads_player_and_enemies() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        game.player_state = PlayerState::Idle;
        assert_eq!(data::mget(1, 0), 33);
        assert_eq!(game.initial_map[1], 33);
        assert_eq!(game.mode, GameMode::Playing);
        assert_eq!(game.player_x, 1, "map {:?}", &game.map[..8]);
        assert_eq!(game.player_y, 3);
        assert_eq!(game.enemy_count, 3);
    }

    #[test]
    fn undo_restores_player_and_map() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        game.player_state = PlayerState::Idle;
        game.player_wait = 0;
        game.set_buttons(1 << 1);
        game.tick(&mut CryomancerSaveData::new_game());
        game.set_buttons(0);
        for _ in 0..8 {
            game.tick(&mut CryomancerSaveData::new_game());
        }
        assert_ne!((game.player_x, game.player_y), (1, 3));
        game.player_state = PlayerState::Idle;
        game.set_buttons(1 << 4);
        game.tick(&mut CryomancerSaveData::new_game());
        game.set_buttons(0);
        game.tick(&mut CryomancerSaveData::new_game());
        assert_eq!((game.player_x, game.player_y), (1, 3));
    }

    #[test]
    fn kick_starts_after_cart_windup() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        game.player_state = PlayerState::Idle;
        game.player_wait = 0;
        game.set_tile(2, 3, 48);
        game.set_tile(3, 3, 2);
        game.set_buttons(1 << 1);
        game.tick(&mut CryomancerSaveData::new_game());
        assert_eq!(game.player_state, PlayerState::Kick);
        assert_eq!(game.object_state, ObjectState::Hidden);
        game.set_buttons(0);
        for _ in 0..6 {
            game.tick(&mut CryomancerSaveData::new_game());
        }
        assert_eq!(game.object_state, ObjectState::Moving);
    }

    #[test]
    fn cart_enemy_tiles_keep_bili_types() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.add_enemy(1, 1, 9);
        game.add_enemy(2, 1, 10);
        assert_eq!(game.enemies[0].kind, EnemyType::Bili);
        assert_eq!(game.enemies[1].kind, EnemyType::Bili);
        assert_eq!(game.enemy_alive, 0);
    }

    #[test]
    fn fixed_enemy_only_dies_on_restored_floor() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        let bon = game.enemies[..game.enemy_count]
            .iter()
            .position(|enemy| enemy.kind == EnemyType::Bon)
            .expect("level one has Bon");
        let (x, y) = (game.enemies[bon].x, game.enemies[bon].y);
        game.set_tile(x as usize, y as usize, 48);
        game.update_enemies();
        assert_eq!(game.enemies[bon].state, EnemyState::Fixed);
        game.set_tile(x as usize, y as usize, 2);
        game.update_enemies();
        assert_eq!(game.enemies[bon].state, EnemyState::Dead);
        game.set_tile(x as usize, y as usize, 3);
        game.update_enemies();
        assert_eq!(game.enemies[bon].state, EnemyState::Fixed);
    }

    #[test]
    fn new_title_has_cart_snow_particles() {
        let game = CryomancerGame::new(&CryomancerSaveData::new_game());
        assert!(game.snow_particles.iter().all(|particle| particle.active));
    }

    #[test]
    fn ice_keeps_only_source_edge_flags() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.map[0] = 48;
        game.map[1] = 7;
        game.repair_ice_edges(2, 1);
        assert_eq!(game.map[0], 48);
    }

    #[test]
    fn boss_timer_emits_warning_at_cart_frame() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level = 31;
        game.level_start(false);
        game.boss_timer = 51;
        game.update_enemies();
        assert_eq!(game.boss_timer, 50);
        assert!(game.pending_sfx.iter().any(|&id| id == 53));
    }

    #[test]
    fn hazard_tile_becomes_stage_tile_when_player_leaves() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        game.player_state = PlayerState::Idle;
        let x = game.player_x as usize;
        let y = game.player_y as usize;
        game.set_tile(x, y, 6);
        game.check_player_hazards();
        assert_eq!(game.tile(x, y), 71);
        game.player_x = (x as i8 + 1).min(13);
        game.update_stage_tiles();
        assert!(matches!(game.tile(x, y), 11 | 12));
    }

    #[test]
    fn completed_boss_achievements_can_return_to_select() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.mode = GameMode::Achievements;
        game.boss_life = 0;
        game.set_buttons(1 << 5);
        game.tick(&mut CryomancerSaveData::new_game());
        assert_eq!(game.mode, GameMode::Select);
        assert_eq!(game.boss_life, 3);
    }

    #[test]
    fn boss_level_start_enters_timed_event() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level = 10;
        game.level_start(true);
        assert_eq!(game.mode, GameMode::Event);
        assert_eq!(game.player_wait, 80);
        assert!(game.pending_music.iter().any(|&(track, _, _)| track == -1));
    }

    #[test]
    fn select_vertical_controls_match_cart_direction() {
        let save = CryomancerSaveData::new_game();
        let mut game = CryomancerGame::new(&save);
        game.select_start(&save);
        game.level = 1;
        game.level_max = 9;
        game.prev_buttons = 0;
        game.buttons = 1 << 2;
        game.tick_select(&mut CryomancerSaveData::new_game());
        assert_eq!(game.level, 2);
        game.prev_buttons = 0;
        game.buttons = 1 << 3;
        game.tick_select(&mut CryomancerSaveData::new_game());
        assert_eq!(game.level, 1);
        game.prev_buttons = 0;
        game.buttons = 1 << 3;
        game.tick_select(&mut CryomancerSaveData::new_game());
        assert_eq!(game.level, 9);
    }

    #[test]
    fn select_start_preserves_current_level_until_clear() {
        let save = CryomancerSaveData::new_game();
        let mut game = CryomancerGame::new(&save);
        game.level = 7;
        game.select_start(&save);
        assert_eq!(game.level, 7);
    }

    #[test]
    fn releasing_magic_while_holding_direction_casts_instead_of_stepping() {
        let mut save = CryomancerSaveData::new_game();
        let mut game = CryomancerGame::new(&save);
        game.level_start(false);
        game.player_state = PlayerState::Idle;
        game.player_wait = 0;
        // Hold X + right: arms the cast and turns to face right.
        game.set_buttons((1 << 5) | (1 << 1));
        game.tick(&mut save);
        assert!(game.magic_ready);
        assert_eq!(game.facing, 2);
        // Release X but keep holding right. Cart casts; it must not step.
        game.player_state = PlayerState::Idle;
        game.player_wait = 0;
        game.set_buttons(1 << 1);
        game.tick(&mut save);
        assert_eq!(game.player_state, PlayerState::Magic);
        assert!(!game.magic_ready);
    }

    #[test]
    fn spirit_adjacency_blocks_ice_generation_but_not_removal() {
        let mut save = CryomancerSaveData::new_game();
        let mut game = CryomancerGame::new(&save);
        game.level_start(false);
        let bon = game.enemies[..game.enemy_count]
            .iter()
            .position(|enemy| enemy.kind == EnemyType::Bon)
            .expect("level one has Bon");
        let (bx, by) = (game.enemies[bon].x, game.enemies[bon].y);
        // Target the free floor tile directly above the spirit.
        let (tx, ty) = (bx, by - 1);
        assert!(!game.outside(tx, ty));
        game.player_x = tx;
        game.player_y = ty - 1;
        game.facing = 3;
        // Generation into a spirit-adjacent cell fails.
        game.set_tile(tx as usize, ty as usize, 2);
        game.initial_map[ty as usize * GRID_W + tx as usize] = 2;
        game.use_magic(&mut save);
        assert_eq!(
            game.tile(tx as usize, ty as usize),
            2,
            "gen must be blocked"
        );
        // Removing ice from that same cell must still work.
        game.set_tile(tx as usize, ty as usize, 48);
        game.use_magic(&mut save);
        assert_eq!(game.tile(tx as usize, ty as usize), 2, "melt must succeed");
    }

    #[test]
    fn level_clears_when_the_last_enemy_dies_outside_an_action() {
        // A fixed spirit dies in update_enemies once its tile becomes 2. No
        // move/magic/object runs on that frame, so a clear test hung off
        // those actions alone would never fire.
        let mut save = CryomancerSaveData::new_game();
        let mut game = CryomancerGame::new(&save);
        game.level_start(false);
        game.player_state = PlayerState::Idle;
        game.player_wait = 0;
        for index in 0..game.enemy_count {
            let (x, y) = (game.enemies[index].x, game.enemies[index].y);
            game.enemies[index].state = EnemyState::Fixed;
            game.set_tile(x as usize, y as usize, 2);
        }
        game.set_buttons(0);
        game.tick(&mut save);
        assert_eq!(game.enemy_alive, 0);
        game.tick(&mut save);
        assert_eq!(game.player_state, PlayerState::Clear);
    }

    #[test]
    fn clear_takes_priority_over_a_death_on_the_same_frame() {
        // Cart tests game_enemycount before the miss/falling branch.
        let mut save = CryomancerSaveData::new_game();
        let mut game = CryomancerGame::new(&save);
        game.level_start(false);
        for index in 0..game.enemy_count {
            // Clear the spawn tile too, or update_enemies revives a Dead
            // spirit still sitting on tile 3, exactly as the cart does.
            let (x, y) = (game.enemies[index].x, game.enemies[index].y);
            game.enemies[index].state = EnemyState::Dead;
            game.set_tile(x as usize, y as usize, 2);
        }
        game.player_state = PlayerState::Falling;
        game.player_wait = 0;
        game.tick(&mut save);
        assert_eq!(game.player_state, PlayerState::Clear);
        assert!(!game.player_down);
        assert!(
            !game.undo_pending,
            "death must not rewind on a clearing frame"
        );
    }

    #[test]
    fn undo_captures_edits_made_frames_after_the_push() {
        // A kicked block lands several frames after the kick's push. The cart
        // snapshots the whole map at push time, so the landing must belong to
        // that entry and be reverted with it.
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        let descriptor = LEVELS[game.level - 1];
        let (w, h) = (descriptor.width as usize, descriptor.height as usize);
        // Ice generation plus the edge-flag rewrites around it easily touch
        // more cells than the old inline snapshot held, so by the time the
        // block landed there was no room left to record it.
        let touched = [
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 0),
            (4, 0),
            (5, 0),
            (6, 0),
            (7, 0),
            (0, 1),
            (1, 1),
        ];
        for &(x, y) in &touched {
            game.set_tile(x, y, 2);
        }
        game.set_tile(5, 5, 2);
        game.push_undo();
        for &(x, y) in &touched {
            game.set_tile(x, y, 48);
        }
        // Frames pass while the block is in flight, then it lands.
        for _ in 0..60 {
            game.repair_ice(w, h);
        }
        game.set_tile(5, 5, 48);
        game.undo_pop();
        assert_eq!(game.tile(5, 5), 2, "deferred landing must be undone too");
    }

    #[test]
    fn undo_handles_actions_touching_more_than_eight_cells() {
        // Ice generation alone touches five cells; the old fixed 8-cell
        // snapshot silently dropped anything past the eighth.
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        let cells = [
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 0),
            (4, 0),
            (5, 0),
            (6, 0),
            (7, 0),
            (0, 1),
            (1, 1),
            (2, 1),
            (3, 1),
        ];
        for &(x, y) in &cells {
            game.set_tile(x, y, 2);
        }
        game.push_undo();
        for &(x, y) in &cells {
            game.set_tile(x, y, 48);
        }
        game.undo_pop();
        for &(x, y) in &cells {
            assert_eq!(game.tile(x, y), 2, "cell ({x},{y}) was not restored");
        }
    }

    #[test]
    fn repair_passes_do_not_consume_the_undo_log() {
        // repair_ice runs every frame and rewrites every ice cell. Logging
        // that churn used to fill the entry and crowd out the real edits.
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        let descriptor = LEVELS[game.level - 1];
        game.set_tile(1, 1, 55);
        game.push_undo();
        let logged = game.undo_cells.len();
        let before = game.map;
        game.repair_ice(descriptor.width as usize, descriptor.height as usize);
        assert_ne!(game.map, before, "repair should have rewritten something");
        assert_eq!(
            game.undo_cells.len(),
            logged,
            "repair churn must not enter the undo log"
        );
    }

    #[test]
    fn cart_rounding_picks_settled_and_leading_cells() {
        // Moving right from x=16: settles in cell 2 until fully past it,
        // while the leading edge is already in cell 3 after one 2px step.
        assert_eq!(settle_cell(16, 1), 2);
        assert_eq!(lead_cell(16, 1), 2);
        assert_eq!(settle_cell(18, 1), 2);
        assert_eq!(lead_cell(18, 1), 3);
        // Moving left the roles swap (cart's sgn-based px2int / px2intf).
        assert_eq!(settle_cell(14, -1), 2);
        assert_eq!(lead_cell(14, -1), 1);
    }

    #[test]
    fn ice_kicked_into_adjacent_wall_stops_without_overshooting() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        let (x, y) = (game.player_x, game.player_y);
        // Ice directly right of the player, solid wall immediately beyond it.
        game.set_tile((x + 1) as usize, y as usize, 48);
        game.set_tile((x + 2) as usize, y as usize, 32);
        game.launch_object(x + 1, y, 1, 0, true);
        let start_px = game.object_px;
        game.update_object();
        // Cart settles it back into its own cell on the very first step; it
        // must never be left sitting a whole cell further right.
        assert_eq!(game.object_state, ObjectState::Hidden);
        assert_eq!(game.object_x, x + 1);
        assert!(game.object_px - start_px < 8);
        assert!(is_ice_tile(game.tile((x + 1) as usize, y as usize)));
    }

    #[test]
    fn shadow_converted_ice_is_still_meltable() {
        // 50..51 / 58..59 become 34/35/42/43 in the shadow pass. Those keep
        // sprite flag 6, so the cart still treats them as ice blocks.
        for tile in [34u8, 35, 42, 43] {
            assert!(is_ice_tile(tile), "tile {tile} must count as ice");
        }
        let mut save = CryomancerSaveData::new_game();
        let mut game = CryomancerGame::new(&save);
        game.level_start(false);
        game.player_x = 1;
        game.player_y = 3;
        game.facing = 2;
        game.set_tile(2, 3, 42);
        game.initial_map[3 * GRID_W + 2] = 2;
        game.use_magic(&mut save);
        assert_eq!(game.tile(2, 3), 2);
    }

    #[test]
    fn shadow_pass_leaves_solid_walls_alone() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        // 25 and 39 are solid walls; a matching right neighbour must not
        // rewrite them into a hole / ice tile.
        game.map[0] = 25;
        game.map[1] = 10;
        game.map[GRID_W] = 39;
        game.map[GRID_W + 1] = 10;
        game.repair_ice_shadows(2, 2);
        assert_eq!(game.map[0], 25);
        assert_eq!(game.map[GRID_W], 39);
    }

    #[test]
    fn magic_removes_edge_ice_even_when_flagged_solid() {
        let mut game = CryomancerGame::new(&CryomancerSaveData::new_game());
        game.level_start(false);
        game.player_x = 1;
        game.player_y = 3;
        game.facing = 2;
        game.set_tile(2, 3, 49);
        game.initial_map[3 * GRID_W + 2] = 2;
        game.use_magic(&mut CryomancerSaveData::new_game());
        assert_eq!(game.tile(2, 3), 2);
    }
}
