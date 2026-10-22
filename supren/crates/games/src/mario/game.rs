/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Title selection, level introduction, and repeatable scene rendering.
//! Source: `tu`, title portion of `t_`, `ts`, `ty`, `d9`, `e_`, and `tj`.
//! Land simulation, block actors, powerups, and Goomba combat implemented.
//! Checkpoint/game-over/flag reloads, pipes, and world 1-1/1-2 live spawning implemented.
//! Moving platform carry implemented. Water/castle paths, title demo, and session integration remain pending.

use super::{
    blocks::{BlockError, Blocks, NO_BOUNCE},
    data,
    level::{DecodeError, Level},
    player::{ONE, Player},
    save::MarioCheckpoint,
    spawn::SpawnState,
};
use crate::pico8::Pico8;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
pub enum Character {
    Mario,
    Luigi,
}

impl Character {
    #[no_panic]
    fn name(self) -> &'static str {
        match self {
            Self::Mario => "mario",
            Self::Luigi => "luigi",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Title,
    Intro { remaining: u16 },
    Level,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameError {
    Level(DecodeError),
    Blocks(BlockError),
    MissingPipeDestination,
}
impl From<DecodeError> for GameError {
    #[no_panic]
    fn from(error: DecodeError) -> Self {
        Self::Level(error)
    }
}
impl From<BlockError> for GameError {
    #[no_panic]
    fn from(error: BlockError) -> Self {
        Self::Blocks(error)
    }
}

// Source restarts after drawing ending. Retain visible viewport/player for
// that one frame, while logical state already returns to title.
struct DrawFrame {
    tiles: [[u8; 17]; 14],
    actors: heapless::Vec<
        super::blocks::DrawActor,
        { data::MAX_SPAWN_ATTEMPTS + 4 * data::MAX_BLOCK_ITEMS + 9 },
    >,
    hit_axe: bool,
    warp_zone: Option<u8>,
    player: Player,
    camera: i32,
    background: u8,
    kind: u8,
    map_number: u8,
    level_frame: u32,
    elapsed: u16,
    score: u32,
    coins: u8,
    timer: u32,
}

pub struct MarioGame {
    pub level: Level,
    pub player: Player,
    pub blocks: Blocks,
    spawns: SpawnState,
    draw_frame: Option<DrawFrame>,
    level_entry: Option<MarioCheckpoint>,
    camera: i32,
    x_scroll: i32,
    map_number: u8,
    pipe_timer: u16,
    vine_timer: u16,
    vine_x: i32,
    return_map: u8,
    sky_fall: bool,
    pipe_destination: Option<[u16; 5]>,
    pipe_x_limit: Option<i32>,
    pipe_y_limit: Option<i32>,
    minus: bool,
    scene: Scene,
    visible_scene: Scene,
    selected_level: u8,
    visible_level: u8,
    selected_character: Character,
    character: Character,
    visible_character: Character,
    visible_powerup_timer: u8,
    visible_star_timer: u16,
    top_score: u32,
    /// Timer in 1/256 units; source decrements exactly 10 units per frame.
    timer: u32,
    frame: u32,
    level_frame: u32,
    held: u8,
    pressed: u8,
    last_ms: u64,
    frame_remainder: u16,
}

impl MarioGame {
    /// Construct large pools directly in host-owned storage.
    /// Every field is initialized even when bundled map decoding returns an error.
    ///
    /// # Safety
    /// Destination must be aligned, writable, and exclusively owned.
    #[no_panic]
    pub unsafe fn init_in_place(
        destination: *mut Self,
        now_ms: u64,
        top_score: u32,
    ) -> Result<(), GameError> {
        unsafe {
            Level::init_in_place(core::ptr::addr_of_mut!((*destination).level));
            let loaded = (*destination).level.load(1);
            Blocks::init_in_place(core::ptr::addr_of_mut!((*destination).blocks));
            core::ptr::addr_of_mut!((*destination).player).write(Player::new(
                data::INITIAL_X[0],
                crate::vec_ext::entry(&data::INITIAL_Y, usize::from((*destination).level.kind - 1)),
            ));
            core::ptr::addr_of_mut!((*destination).spawns).write(SpawnState::new());
            core::ptr::addr_of_mut!((*destination).draw_frame).write(None);
            core::ptr::addr_of_mut!((*destination).level_entry).write(None);
            core::ptr::addr_of_mut!((*destination).camera).write(0);
            core::ptr::addr_of_mut!((*destination).x_scroll).write(60 * ONE);
            core::ptr::addr_of_mut!((*destination).map_number).write(1);
            core::ptr::addr_of_mut!((*destination).pipe_timer).write(0);
            core::ptr::addr_of_mut!((*destination).vine_timer).write(0);
            core::ptr::addr_of_mut!((*destination).vine_x).write(0);
            core::ptr::addr_of_mut!((*destination).return_map).write(0);
            core::ptr::addr_of_mut!((*destination).sky_fall).write(false);
            core::ptr::addr_of_mut!((*destination).pipe_destination).write(None);
            core::ptr::addr_of_mut!((*destination).pipe_x_limit).write(None);
            core::ptr::addr_of_mut!((*destination).pipe_y_limit).write(None);
            core::ptr::addr_of_mut!((*destination).minus).write(false);
            core::ptr::addr_of_mut!((*destination).scene).write(Scene::Title);
            core::ptr::addr_of_mut!((*destination).visible_scene).write(Scene::Title);
            core::ptr::addr_of_mut!((*destination).selected_level).write(1);
            core::ptr::addr_of_mut!((*destination).visible_level).write(1);
            core::ptr::addr_of_mut!((*destination).selected_character).write(Character::Mario);
            core::ptr::addr_of_mut!((*destination).character).write(Character::Mario);
            core::ptr::addr_of_mut!((*destination).visible_character).write(Character::Mario);
            core::ptr::addr_of_mut!((*destination).visible_powerup_timer).write(0);
            core::ptr::addr_of_mut!((*destination).visible_star_timer).write(0);
            core::ptr::addr_of_mut!((*destination).top_score).write(top_score);
            core::ptr::addr_of_mut!((*destination).timer)
                .write(u32::from(data::INITIAL_TIMES[0]) * 256);
            core::ptr::addr_of_mut!((*destination).frame).write(0);
            core::ptr::addr_of_mut!((*destination).level_frame).write(0);
            core::ptr::addr_of_mut!((*destination).held).write(0);
            core::ptr::addr_of_mut!((*destination).pressed).write(0);
            core::ptr::addr_of_mut!((*destination).last_ms).write(now_ms);
            core::ptr::addr_of_mut!((*destination).frame_remainder).write(0);
            loaded?;
        }
        Ok(())
    }

    #[no_panic]
    pub fn new(now_ms: u64, top_score: u32) -> Result<Self, GameError> {
        let mut level = Level::new();
        level.load(1)?;
        Ok(Self {
            player: Player::new(
                data::INITIAL_X[0],
                crate::vec_ext::entry(&data::INITIAL_Y, usize::from(level.kind - 1)),
            ),
            level,
            blocks: Blocks::new(),
            spawns: SpawnState::new(),
            draw_frame: None,
            level_entry: None,
            camera: 0,
            x_scroll: 60 * ONE,
            map_number: 1,
            pipe_timer: 0,
            vine_timer: 0,
            vine_x: 0,
            return_map: 0,
            sky_fall: false,
            pipe_destination: None,
            pipe_x_limit: None,
            pipe_y_limit: None,
            minus: false,
            scene: Scene::Title,
            visible_scene: Scene::Title,
            selected_level: 1,
            visible_level: 1,
            selected_character: Character::Mario,
            character: Character::Mario,
            visible_character: Character::Mario,
            visible_powerup_timer: 0,
            visible_star_timer: 0,
            top_score,
            timer: u32::from(data::INITIAL_TIMES[0]) * 256,
            frame: 0,
            level_frame: 0,
            held: 0,
            pressed: 0,
            last_ms: now_ms,
            frame_remainder: 0,
        })
    }

    /// Keep press edges until simulation consumes them, even after release.
    #[no_panic]
    pub fn set_buttons(&mut self, buttons: u8) {
        let buttons = buttons & 63;
        self.pressed |= buttons & !self.held;
        self.held = buttons;
    }

    #[no_panic]
    pub fn scene(&self) -> Scene {
        self.scene
    }
    #[no_panic]
    pub fn selected_level(&self) -> u8 {
        self.selected_level
    }
    #[no_panic]
    pub fn selected_character(&self) -> Character {
        self.selected_character
    }
    #[no_panic]
    pub(super) fn start_title_game(&mut self, character: Character) {
        self.selected_level = 1;
        self.selected_character = character;
        self.set_buttons(16);
    }
    #[no_panic]
    pub fn frame(&self) -> u32 {
        self.frame
    }

    #[no_panic]
    pub(super) fn checkpoint(&self) -> Option<MarioCheckpoint> {
        if self.scene == Scene::Title {
            return None;
        }
        self.level_entry
    }

    #[no_panic]
    pub(super) fn load_checkpoint(&mut self, checkpoint: MarioCheckpoint, now_ms: u64) -> bool {
        if !checkpoint.is_valid() {
            return false;
        }
        self.selected_level = checkpoint.level;
        self.selected_character = checkpoint.character;
        self.character = checkpoint.character;
        self.minus = checkpoint.minus;
        self.scene = Scene::Level;
        self.player = Player::new(24, 92);
        self.player.hp = checkpoint.power;
        self.blocks.lives = checkpoint.lives;
        self.blocks.coins = checkpoint.coins;
        self.blocks.score = checkpoint.score;
        self.blocks.quest = checkpoint.quest;
        self.blocks.title = false;
        self.blocks.dead = false;
        self.blocks.hit_pole = false;
        self.blocks.hit_axe = false;
        self.blocks.transition_timer = 0;
        self.blocks.jump_held = false;
        self.blocks.on_vine = false;
        self.blocks.spiny_count = 0;
        self.blocks.fireball_count = 0;
        self.blocks.flag_score = 0;
        self.blocks.stomp_chain = 0;
        self.blocks.level_time_zero = false;
        self.blocks.audio_commands.clear();
        self.pipe_timer = 0;
        self.vine_timer = 0;
        self.vine_x = 0;
        self.return_map = 0;
        self.sky_fall = false;
        self.pipe_destination = None;
        self.draw_frame = None;
        self.held = 0;
        self.pressed = 0;
        self.frame_remainder = 0;
        let reloaded = self.reload_level(true);
        debug_assert!(reloaded.is_ok(), "validated Mario save level");
        self.visible_scene = self.scene;
        self.visible_level = self.selected_level;
        self.visible_character = self.character;
        self.visible_powerup_timer = 0;
        self.visible_star_timer = 0;
        self.synchronize_clock(now_ms);
        true
    }

    /// Millisecond input, exact 60 Hz phase; limit catchup to four frames.
    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> Result<bool, GameError> {
        self.tick_with_audio(now_ms, |_| {})
    }

    #[no_panic]
    pub fn synchronize_clock(&mut self, now_ms: u64) {
        self.last_ms = now_ms;
    }

    /// Deliver each simulated frame's commands before next frame clears them.
    #[no_panic]
    pub fn tick_with_audio(
        &mut self,
        now_ms: u64,
        mut audio: impl FnMut(super::audio::Command),
    ) -> Result<bool, GameError> {
        let elapsed = now_ms.saturating_sub(self.last_ms);
        self.last_ms = now_ms;
        let units = elapsed
            .saturating_mul(60)
            .saturating_add(u64::from(self.frame_remainder));
        self.frame_remainder = (units % 1000) as u16;
        let frames = (units / 1000).min(4);
        for _ in 0..frames {
            self.step()?;
            for &command in &self.blocks.audio_commands {
                audio(command);
            }
        }
        Ok(frames != 0)
    }

    #[no_panic]
    fn step(&mut self) -> Result<(), GameError> {
        self.draw_frame = None;
        self.blocks.title = self.scene == Scene::Title;
        self.blocks.begin_frame();
        self.blocks.time = self.timer;
        // By reference: a heapless `IntoIter`'s drop has a bounds check.
        for &attempt in self.spawns.step(&self.level, self.camera).iter() {
            self.blocks.spawn_live(attempt, self.selected_level)?;
        }
        let mut count = self.blocks.actors.len();
        self.frame = self.frame.wrapping_add(1);
        // Source simulates entities under both title and info screens.
        {
            if self.blocks.powerup_timer == 0 {
                let big_sprite = self.player.hp >= 2;
                self.player.carry = 0;
                if self.pipe_timer == 0 && self.vine_timer == 0 {
                    let automatic = self.map_number == 28;
                    self.blocks.map_number = self.map_number;
                    self.blocks.selected_level = self.selected_level;
                    let held = if self.blocks.title {
                        demo_value(data::TITLE_HELD, self.level_frame)
                    } else if automatic {
                        0
                    } else {
                        self.held
                    };
                    let pressed = if self.blocks.title {
                        if demo_value(data::TITLE_PRESSED, self.level_frame) == 16 {
                            48
                        } else {
                            0
                        }
                    } else if automatic {
                        0
                    } else {
                        self.pressed
                    };
                    self.player.prepare_step(
                        &mut self.level,
                        &mut self.blocks,
                        held,
                        pressed,
                        self.timer,
                        self.level_frame,
                    )?;
                }
                self.camera += self.blocks.camera_shift;
                if self.use_pipes()? {
                    count = 0;
                }
                if self.use_vines()? {
                    count = 0;
                }
                if self.map_number == 28 {
                    self.player.dx = 3 * ONE / 8;
                }
                if self.player.hp > 0 {
                    self.player.flag_transition(
                        &mut self.level,
                        &mut self.blocks,
                        self.timer,
                        self.camera,
                        big_sprite,
                    )?;
                }
                self.player.move_and_tick();
            } else {
                self.player.pause();
            }
            if (self.blocks.hit_pole || self.blocks.hit_axe) && self.blocks.transition_timer == 150
            {
                self.selected_level += 1;
            }
            if self.blocks.transition_timer == 1 {
                self.reload_level(!self.blocks.dead)?;
                self.blocks.hit_pole = false;
                self.blocks.hit_axe = false;
                if matches!(self.scene, Scene::Intro { .. }) {
                    self.scene = Scene::Level;
                }
                count = 0;
            }
            self.blocks.level_time_zero = self.timer == 0;
            self.blocks.update(
                &mut self.level,
                count,
                self.level_frame,
                self.camera,
                &mut self.player,
                self.selected_level,
            )?;
            if self.blocks.powerup_timer == 0 {
                self.level_frame = self.level_frame.wrapping_add(1);
            } else if self.player.hp < 3 {
                self.player.growth_sprite(self.blocks.powerup_timer);
            }
            if self.scene != Scene::Title && self.blocks.powerup_timer == 0 {
                if self.blocks.transition_timer == 0
                    && self.pipe_timer == 0
                    && self.vine_timer == 0
                    && self.map_number != 28
                {
                    self.timer = self.timer.saturating_sub(10);
                } else if self.blocks.hit_pole && self.blocks.transition_elapsed > 200 {
                    if self.timer > 0 {
                        self.blocks.time_bonus()?;
                        self.blocks.sound(12, 2)?;
                    }
                    self.timer = self.timer.saturating_sub(256);
                }
            }
            self.blocks.time = self.timer;
            if self.blocks.transition_timer == 0 && self.timer == 100 * 256 {
                self.blocks.track(8)?;
            }
            if self.blocks.transition_timer == 0 && self.timer == 93 * 256 + 192 {
                self.blocks.track(if self.blocks.star_timer <= 1 {
                    crate::vec_ext::entry(&data::LEVEL_TRACKS, usize::from(self.level.kind - 1))
                } else {
                    5
                })?;
            }
            if self.blocks.transition_timer == 0 && self.blocks.star_timer == 1 {
                self.blocks.track(crate::vec_ext::entry(
                    &data::LEVEL_TRACKS,
                    usize::from(self.level.kind - 1),
                ))?;
            }
            if self.blocks.transition_timer == 0 && self.blocks.sound_timer % 16 == 15 {
                self.blocks.sound(4, 0)?;
            }
            if self.blocks.lives == 0 && self.blocks.transition_timer == 350 {
                self.blocks.track(7)?;
            }
            if self.level.kind == 4 {
                let mut screen_limit = 128 * ONE;
                if self
                    .level
                    .tile((self.camera + 116 * ONE).div_euclid(8 * ONE), 7)
                    .sprite()
                    == 31
                {
                    self.player.x = self.player.x.min(self.camera + 120 * ONE);
                    // Source lvlwidth is tile count; preserve its mixed units.
                    screen_limit = i32::from(self.level.width_tiles) * ONE - self.camera;
                    self.x_scroll = 120 * ONE;
                }
                if self.blocks.hit_axe && self.blocks.transition_timer < 750 {
                    if self.blocks.transition_elapsed == 0 {
                        self.x_scroll = 120 * ONE;
                    }
                    if self.x_scroll > 60 * ONE {
                        self.x_scroll -= ONE / 3;
                    }
                }
                if self.player.y < 120 * ONE {
                    let offset = (self.player.x - self.camera)
                        .max(48 * ONE)
                        .min(self.x_scroll);
                    let right = (i32::from(self.level.width_tiles) * 8 * ONE - screen_limit).max(0);
                    self.camera = self.camera.max((self.player.x - offset).max(0).min(right));
                    let left = self.camera + 4 * ONE;
                    let right = (i32::from(self.level.width_tiles) * 8 - 4) * ONE;
                    // PICO-8 mid accepts bounds in either order.
                    self.player.x = self.player.x.clamp(left.min(right), left.max(right));
                }
            } else {
                self.player
                    .scroll(&self.level, &mut self.camera, self.blocks.hit_pole);
            }
            if self.player.y < 120 * ONE {
                if let Some(limit) = self.pipe_x_limit {
                    self.player.x = self.player.x.min(limit);
                }
                self.player.y = self.player.y.min(self.pipe_y_limit.unwrap_or(999 * ONE));
            }
            self.top_score = self.top_score.max(self.blocks.score);
        }
        // Source draw_entities changes defeated Bowser's width/colors/sprites.
        // Apply once in frame update so strip rendering remains repeatable.
        if self.scene == Scene::Level && self.selected_level < 32 {
            for actor in self.blocks.actors.regular_iter_mut() {
                if actor.id == 40 && actor.hp() == 0 {
                    let (sprite, second) = [
                        (107, None),
                        (93, None),
                        (95, None),
                        (125, None),
                        (124, Some(108)),
                        (148, Some(132)),
                        (145, Some(130)),
                    ]
                    .get(usize::from((self.selected_level / 4).wrapping_sub(1)))
                    .copied()
                    .unwrap_or((107, None));
                    actor.set_width(8);
                    actor.sprite = sprite;
                    actor.set_second_sprite(second);
                    actor.set_upper_sprites(None);
                }
            }
        }
        let ending = self.scene == Scene::Level && self.blocks.hit_axe && self.selected_level == 32;
        if ending {
            self.blocks.transition_timer = self.blocks.transition_timer.max(200);
            if self.blocks.transition_elapsed == 450 {
                self.blocks.track(11)?;
            }
        }
        // Source chooses draw phase before title's start action, then runs timers.
        self.visible_scene = if self.scene != Scene::Title
            && self.blocks.transition_timer > 0
            && self.blocks.transition_timer <= self.blocks.info_timer
        {
            Scene::Intro {
                remaining: self.blocks.transition_timer,
            }
        } else {
            self.scene
        };
        self.visible_level = self.selected_level;
        self.visible_character = self.character;
        self.visible_powerup_timer = self.blocks.powerup_timer;
        self.visible_star_timer = self.blocks.star_timer;
        if ending && self.blocks.transition_elapsed >= 450 && self.pressed & 16 != 0 {
            // Map 27 has no persistent finish actors except Bowser. Bridge
            // sequence removes him long before ending accepts jump.
            debug_assert!(self.blocks.actors.is_empty());
            self.capture_draw_frame()?;
            self.blocks.quest = true;
            self.blocks.lives = 0;
            self.reload_level(true)?;
        }
        let pressed = self.pressed;
        self.pressed = 0;
        if self.scene == Scene::Title && self.visible_scene == Scene::Title {
            let direction = i16::from(pressed & 2 != 0) - i16::from(pressed & 1 != 0);
            self.selected_level =
                (i16::from(self.selected_level) + direction * 4).clamp(1, 29) as u8;
            if pressed & 12 != 0 {
                self.selected_character = match self.selected_character {
                    Character::Mario => Character::Luigi,
                    Character::Luigi => Character::Mario,
                };
            }
            if pressed & 16 != 0 {
                self.character = self.selected_character;
                self.scene = Scene::Intro { remaining: 150 };
                self.blocks.transition_timer = 150;
                self.blocks.info_timer = 150;
            }
            if self.level_frame / 480 * u32::from(self.held) > 0 || self.level_frame == 1400 {
                self.capture_draw_frame()?;
                self.blocks.lives = 0;
                self.reload_level(true)?;
            }
        }
        self.blocks.powerup_timer = self.blocks.powerup_timer.saturating_sub(1);
        self.blocks.star_timer = self.blocks.star_timer.saturating_sub(1);
        self.blocks.fire_timer = self.blocks.fire_timer.saturating_sub(1);
        self.blocks.transition_timer = self.blocks.transition_timer.saturating_sub(1);
        self.blocks.sound_timer = self.blocks.sound_timer.saturating_sub(1);
        self.pipe_timer = self.pipe_timer.saturating_sub(1);
        self.vine_timer = self.vine_timer.saturating_sub(1);
        self.player.wall_timer = self.player.wall_timer.saturating_sub(1);
        if self.blocks.transition_timer > 0 || self.pipe_timer > 0 || self.vine_timer > 0 {
            self.blocks.transition_elapsed = self.blocks.transition_elapsed.wrapping_add(1);
        }
        if let Scene::Intro { remaining } = &mut self.scene {
            *remaining = self.blocks.transition_timer;
        }
        Ok(())
    }

    #[no_panic]
    fn capture_draw_frame(&mut self) -> Result<(), GameError> {
        let first = self.camera.div_euclid(8 * ONE);
        let mut tiles = [[0; 17]; 14];
        for (row, strip) in tiles.iter_mut().enumerate() {
            for (column, tile) in strip.iter_mut().enumerate() {
                *tile = self.level.tile(first + column as i32, row as i32).sprite();
            }
        }
        // Title stays in map 1: map spawn attempts, brick debris, and temporary
        // score/item actors fit this bound. Final castle has no remaining actors.
        let mut actors = heapless::Vec::new();
        for actor in self.blocks.actors.iter() {
            actors
                .push(actor.draw_snapshot())
                .map_err(|_| BlockError::TooManyActors)?;
        }
        self.draw_frame = Some(DrawFrame {
            tiles,
            actors,
            hit_axe: self.blocks.hit_axe,
            warp_zone: self.blocks.warp_zone,
            player: self.player,
            camera: self.camera,
            background: self.level.background,
            kind: self.level.kind,
            map_number: self.map_number,
            level_frame: self.level_frame,
            elapsed: self.blocks.transition_elapsed,
            score: self.blocks.score,
            coins: self.blocks.coins,
            timer: self.timer,
        });
        Ok(())
    }

    #[no_panic]
    fn pipe_tile(&self, x_offset: i32, height_factor: i32, sprite: u8) -> bool {
        let x = self.player.x + x_offset;
        let y = self.player.y
            + super::player::multiply(i32::from(self.player.height) * ONE, height_factor);
        self.level
            .tile(x.div_euclid(8 * ONE), y.div_euclid(8 * ONE))
            == super::level::Tile::new(sprite, 0)
    }

    #[no_panic]
    fn use_pipes(&mut self) -> Result<bool, GameError> {
        let mut reloaded = false;
        let automatic = self.map_number == 28;
        let control = self.blocks.transition_timer == 0 && !automatic;
        for &route in
            crate::vec_ext::entry(&data::PIPE_ROUTES, usize::from(self.selected_level - 1))
        {
            if u16::from(self.map_number) != route[0] || !self.player.grounded {
                continue;
            }
            let entered = if (self.player.x - 6 * ONE).div_euclid(4 * ONE)
                == i32::from(route[1]) * 2
                && self.pipe_tile(-6 * ONE, ONE / 2, 19)
                && control
                && self.held & 8 != 0
            {
                self.player.dx = 0;
                self.player.dy = ONE / 2;
                self.pipe_y_limit = Some(self.player.y + 16 * ONE);
                true
            } else if self.player.x.div_euclid(8 * ONE) == i32::from(route[1])
                && self.pipe_tile(4 * ONE, 0, 61)
                && (control && self.held & 2 != 0 || automatic)
            {
                self.player.dx = ONE / 4;
                self.player.dy = 0;
                self.pipe_x_limit = Some(self.player.x.div_euclid(8 * ONE) * 8 * ONE + 12 * ONE);
                true
            } else {
                false
            };
            if entered {
                self.player.layer = 0;
                self.pipe_destination = Some(
                    if self.selected_level == 2
                        && (self.player.x - 6 * ONE).div_euclid(4 * ONE) == 356
                        && self.blocks.warp_zone.is_none()
                    {
                        self.minus = true;
                        [2, 178, 106, 1, 0]
                    } else if self.selected_level == 6 && self.minus {
                        [6, 188, 6, 1, 0]
                    } else {
                        route
                    },
                );
                self.pipe_timer = if automatic { 224 } else { 180 };
                self.blocks.sound_timer = 48;
                self.blocks.stop_music()?;
            }
        }
        if self.pipe_timer == 80 {
            self.player.dx = 0;
            self.player.dy = 0;
            self.blocks.warp_zone = None;
            let route = self
                .pipe_destination
                .ok_or(GameError::MissingPipeDestination)?;
            if route[2] > 100 {
                self.selected_level = (route[2] % 100) as u8;
                self.blocks.transition_timer = 150;
                self.blocks.info_timer = 150;
            } else {
                self.map_number = route[2] as u8;
                self.reload_level(false)?;
                reloaded = true;
            }
            self.player.x = (i32::from(route[3]) * 8 + 8) * ONE;
            self.camera = self.player.x - 32 * ONE;
            self.player.y =
                (i32::from(route[4]) * 8 + if self.player.height < 9 { 4 } else { 0 }) * ONE;
            if !self.pipe_tile(2 * ONE, 0, 36) {
                self.pipe_timer = 0;
                self.player.leave_pipe(); // Third target receives nil from two source values.
            }
        } else if self.pipe_timer == 32 {
            self.player.dy = -ONE / 2;
            (self.player.sprite, self.player.top_sprite) = if self.player.hp >= 2 {
                (80, Some(64))
            } else {
                (96, None)
            };
        } else if self.pipe_timer == 1 {
            self.player.dy = 0;
            self.blocks.transition_elapsed = 0;
            // Source's `dest` here is global nil; local dest exists only at 80.
        }
        if self.pipe_timer > 0 && self.player.dx != 0 {
            let animation = (self.level_frame / 6 % 3) as u8;
            self.player.sprite = if self.player.hp >= 2 { 81 } else { 97 } + animation;
            self.player.top_sprite = (self.player.hp >= 2).then_some(65 + animation);
        }
        Ok(reloaded)
    }

    #[no_panic]
    fn use_vines(&mut self) -> Result<bool, GameError> {
        use super::level::Tile;
        let mut reloaded = false;
        if self.level.tile(
            self.player.x.div_euclid(8 * ONE),
            self.player.y.div_euclid(8 * ONE),
        ) == Tile::new(175, 0)
        {
            self.blocks.on_vine = true;
            self.vine_x = self.player.x.div_euclid(8 * ONE) * 8 * ONE + 7 * ONE / 2;
        }
        if self.blocks.on_vine {
            let direction = i32::from(self.pressed & 2 != 0) - i32::from(self.pressed & 1 != 0);
            let side = if self.player.x < self.vine_x { -1 } else { 1 };
            let alternate = self.player.y.div_euclid(4 * ONE) % 2 != 0;
            if self.player.hp >= 2 {
                self.player.sprite = if alternate { 74 } else { 73 };
                self.player.top_sprite = Some(if alternate { 66 } else { 70 });
            } else {
                self.player.sprite = if alternate { 118 } else { 102 };
                self.player.top_sprite = None;
            }
            if self.vine_timer == 0 {
                self.player.x = self.vine_x + side * 9 * ONE / 2;
                self.player.flip_x = side > 0;
                self.player.grounded = false;
                self.player.dx = 0;
                self.player.dy = 0;
                if direction == side {
                    self.blocks.on_vine = false;
                } else if direction == -side {
                    self.player.x -= side * 10 * ONE;
                }
                if self.player.y < 64 * ONE && self.pressed & 4 != 0 {
                    self.vine_timer = 440;
                    self.return_map = self.map_number;
                    self.player.gravity = 0;
                    self.player.dy = -ONE / 2;
                    self.player.layer = 0;
                }
            } else if self.vine_timer == 320 {
                self.map_number = 34
                    + b"0000000010000200000001"
                        .get(usize::from(self.selected_level - 1))
                        .copied()
                        .unwrap_or(b'0')
                    - b'0';
                self.reload_level(false)?;
                self.blocks.spawn(22, 36 * ONE, 120 * ONE)?;
                self.player.dy = -ONE / 2;
                reloaded = true;
            } else if self.vine_timer == 24 {
                self.player.dy = 0;
                self.player.x = 81 * ONE / 2;
                self.player.flip_x = true;
            } else if self.vine_timer == 1 {
                self.blocks.transition_elapsed = 0;
                // One source value clears second target: trt=0, onvine=nil.
                self.blocks.on_vine = false;
                self.player.gravity = ONE;
                self.player.dx = ONE / 2;
                self.player.layer = 1;
                self.player.flip_x = false;
            }
        }
        if self.timer > 0 && self.player.y > 500 * ONE && self.level.kind == 9 {
            self.sky_fall = true;
            self.map_number = self.return_map;
            self.reload_level(false)?;
            reloaded = true;
        }
        Ok(reloaded)
    }

    #[no_panic]
    fn reload_level(&mut self, new_level: bool) -> Result<(), GameError> {
        let capture_entry = new_level || self.blocks.dead;
        let restart = self.blocks.lives <= 0;
        let death_exit =
            !restart && self.player.hp == 0 && self.selected_level > 1 && self.map_number == 1;
        if restart {
            self.player.hp = 1;
            self.blocks.lives = 3;
            self.blocks.coins = 0;
            self.blocks.score = 0;
            self.scene = Scene::Title;
            self.blocks.title = true;
            self.selected_level = 1;
            self.blocks.transition_timer = 0;
            self.map_number = data::LEVEL_MAPS[0];
            self.player.x = 0;
        } else if new_level {
            self.map_number = if self.selected_level == 6 && self.minus {
                6
            } else {
                crate::vec_ext::entry(&data::LEVEL_MAPS, usize::from(self.selected_level - 1))
            };
            self.player.x = 0;
        } else if death_exit {
            self.map_number = *data::DEATH_EXIT_MAPS
                .get(usize::from(self.selected_level - 1))
                .ok_or(DecodeError::InvalidMap)?;
            self.player.x = 0;
        }
        self.level.load(self.map_number)?;
        if new_level || restart || self.blocks.dead {
            self.timer = u32::from(crate::vec_ext::entry(
                &data::INITIAL_TIMES,
                usize::from(self.selected_level - 1),
            )) * 256;
        }
        let checkpoint = i32::from(crate::vec_ext::entry(
            &data::CHECKPOINTS,
            usize::from(self.map_number - 1),
        )) * ONE;
        let (x, y) = if death_exit
            || self.player.x >= checkpoint && self.pipe_timer == 0 && self.vine_timer == 0
        {
            self.camera = checkpoint;
            (checkpoint + 24 * ONE, 88 * ONE)
        } else if self.sky_fall {
            self.camera = [10, 10, 0, 8, 10]
                .get(usize::from(self.map_number / 4 - 1))
                .copied()
                .unwrap_or(0)
                * 128
                * ONE;
            (self.camera + 24 * ONE, 0)
        } else {
            self.camera = 0;
            (
                i32::from(crate::vec_ext::entry(
                    &data::INITIAL_X,
                    usize::from(self.map_number - 1),
                )) * ONE,
                i32::from(crate::vec_ext::entry(
                    &data::INITIAL_Y,
                    usize::from(self.level.kind - 1),
                )) * ONE,
            )
        };
        self.player.reload(x, y);
        self.sky_fall = false;
        self.blocks.actors.clear();
        self.spawns = SpawnState::new();
        self.blocks.frobs = 0;
        self.blocks.boss_dead = false;
        self.blocks.frenzy = true;
        self.x_scroll = 60 * ONE;
        self.blocks.powerup_timer = 0;
        self.blocks.star_timer = 0;
        self.blocks.fire_timer = 0;
        self.blocks.info_timer = 0;
        self.blocks.transition_elapsed = 0;
        self.blocks.fireworks_time = 0;
        self.blocks.dead = false;
        self.blocks.pit = false;
        self.pipe_x_limit = None;
        self.pipe_y_limit = None;
        self.blocks.warp_zone = None;
        self.level_frame = 0;
        self.blocks.time = self.timer;
        if restart {
            self.blocks.stop_music()?;
        } else {
            self.blocks.track(crate::vec_ext::entry(
                &data::LEVEL_TRACKS,
                usize::from(self.level.kind - 1),
            ))?;
            if self.level.kind == 9 {
                self.blocks.sound(14, 3)?;
            }
        }
        if self.scene == Scene::Title {
            self.level_entry = None;
        } else if capture_entry {
            self.level_entry = Some(MarioCheckpoint {
                level: self.selected_level,
                character: self.character,
                power: self.player.hp,
                lives: self.blocks.lives,
                coins: self.blocks.coins,
                score: self.blocks.score,
                quest: self.blocks.quest,
                minus: self.minus,
            });
        }
        Ok(())
    }

    /// Every draw uses fresh renderer state; gameplay and input stay untouched.
    #[no_panic]
    pub fn draw(&self, target: ScreenTarget<'_>) {
        self.draw_with_title_menu(target, None);
    }

    #[no_panic]
    pub(super) fn draw_with_title_menu(&self, target: ScreenTarget<'_>, selection: Option<usize>) {
        let mut state = Pico8State::new();
        let mut screen = Pico8Screen::with_target(&mut state, target)
            .with_gfx(data::GFX)
            .with_map(data::LOOKUP_TILES, data::SPRITE_FLAGS, 109, 14);
        let camera = self
            .draw_frame
            .as_ref()
            .map_or(self.camera, |frame| frame.camera);
        let player = self
            .draw_frame
            .as_ref()
            .map_or(&self.player, |frame| &frame.player);
        let intro = matches!(self.visible_scene, Scene::Intro { .. });
        self.palette(&mut screen, identity_palette());
        screen.rectfill(
            0,
            0,
            127,
            127,
            if intro {
                0
            } else {
                i32::from(
                    self.draw_frame
                        .as_ref()
                        .map_or(self.level.background, |frame| frame.background),
                )
            },
        );
        self.hud(&mut screen);
        if intro {
            if self.blocks.lives <= 0 {
                text(&mut screen, "game over", 46, 64, 7);
                return;
            }
            let mut palette = identity_palette();
            let colors = if self.visible_character == Character::Mario {
                [4, 8, 9, 10]
            } else {
                [1, 7, 9, 10]
            };
            palette[1..5].copy_from_slice(&colors);
            self.palette(&mut screen, palette);
            screen.spr(96, 50, 60, 1, 1, false, false);
            self.palette(&mut screen, identity_palette());
            let mut label = heapless::String::<16>::new();
            label
                .put("world ")
                .put_u32(u32::from((self.visible_level + 3) / 4))
                .put("-")
                .put_u32(u32::from((self.visible_level - 1) % 4 + 1));
            text(&mut screen, &label, 46, 44, 7);
            let mut lives = heapless::String::<8>::new();
            lives.put(":  ").put_i32(i32::from(self.blocks.lives));
            text(&mut screen, &lives, 62, 62, 7);
            return;
        }
        if self
            .draw_frame
            .as_ref()
            .map_or(self.level.kind, |frame| frame.kind)
            >= 10
        {
            screen.rectfill(0, 24, 127, 124, 2);
        }
        self.draw_actors(&mut screen, 0);
        if player.layer == 0 {
            self.draw_player(&mut screen);
        }
        self.palette(&mut screen, self.terrain_palette());
        let first_column = camera.div_euclid(8 * ONE);
        for row in 0..14 {
            for column in first_column..=first_column + 16 {
                let tile = self.draw_frame.as_ref().map_or_else(
                    || self.level.tile(column, row).sprite(),
                    |frame| {
                        frame
                            .tiles
                            .get(row as usize)
                            .and_then(|tiles| tiles.get((column - first_column) as usize))
                            .copied()
                            .unwrap_or(0)
                    },
                );
                if tile != 0 {
                    screen.spr(
                        i32::from(tile),
                        (column * 8 * ONE - camera).div_euclid(ONE),
                        row * 8 + 12,
                        1,
                        1,
                        false,
                        false,
                    );
                }
            }
        }
        if self
            .draw_frame
            .as_ref()
            .map_or(self.map_number, |frame| frame.map_number)
            == 2
        {
            screen.map(4, 3, 1344 - camera.div_euclid(ONE), 28, 9, 1, 0);
        }
        self.draw_messages(&mut screen);
        self.draw_actors(&mut screen, 1);
        if player.layer == 1 {
            self.draw_player(&mut screen);
        }
        self.palette(&mut screen, identity_palette());
        if self.visible_scene == Scene::Title {
            let offset = camera.div_euclid(ONE);
            screen.map(40, 4, 20 - offset, 21, 11, 6, 0);
            text(&mut screen, "pico-8 2024", 63 - offset, 64, 15);
            let (menu_y, row_height) = if selection.is_some() {
                (72, 8)
            } else {
                (74, 10)
            };
            text(&mut screen, "mario game", 47 - offset, menu_y, 7);
            text(
                &mut screen,
                "luigi game",
                47 - offset,
                menu_y + row_height,
                7,
            );
            if selection.is_some() {
                text(
                    &mut screen,
                    "load progress",
                    47 - offset,
                    menu_y + row_height * 2,
                    7,
                );
                text(&mut screen, "quit", 47 - offset, menu_y + row_height * 3, 7);
            }
            let mut score = heapless::String::<16>::new();
            score
                .put("top-")
                .put_u32_zero_padded(self.top_score % 1_000_000, 6);
            text(
                &mut screen,
                &score,
                47 - offset,
                if selection.is_some() { 114 } else { 94 },
                7,
            );
            let selected =
                selection.unwrap_or(usize::from(self.selected_character == Character::Luigi));
            let y = menu_y + selected as i32 * row_height;
            text(&mut screen, "c", 39 - offset, y, 15);
            // Source inline glyph rows after \^. are 0,24,60,60,0,0,0,0.
            for (row, bits) in [0u8, 24, 60, 60, 0, 0, 0, 0].iter().enumerate() {
                for column in 0..8 {
                    if bits & (1 << column) != 0 {
                        screen.pset(38 + column - offset, y + row as i32, 4);
                    }
                }
            }
        }
        // Source clears first/last 256 screen bytes after draw_game: four rows.
        self.palette(&mut screen, identity_palette());
        screen.rectfill(0, 0, 127, 3, 0);
        screen.rectfill(0, 124, 127, 127, 0);
    }

    #[no_panic]
    fn draw_messages(&self, screen: &mut impl Pico8) {
        if self
            .draw_frame
            .as_ref()
            .map_or(self.blocks.hit_axe, |frame| frame.hit_axe)
        {
            let elapsed = self
                .draw_frame
                .as_ref()
                .map_or(self.blocks.transition_elapsed, |frame| frame.elapsed);
            if elapsed > 210 {
                let mut label = heapless::String::<32>::new();
                label
                    .put("thank you ")
                    .put(self.visible_character.name())
                    .put("!");
                text(screen, &label, 32, 44, 7);
            }
            if elapsed > 320 {
                if self.visible_level < 32 {
                    text(screen, "  but our princess is in", 12, 56, 7);
                    text(screen, "  another castle!", 12, 64, 7);
                } else {
                    text(screen, "    your quest is over.", 12, 56, 7);
                    text(screen, "we present you a new quest.", 12, 64, 7);
                }
            }
            if self.visible_level == 32 && elapsed >= 450 {
                text(screen, "press lr buttons", 32, 74, 7);
                text(screen, "to select a world", 30, 82, 7);
            }
        } else if let Some(zone @ 1..=3) = self
            .draw_frame
            .as_ref()
            .map_or(self.blocks.warp_zone, |frame| frame.warp_zone)
        {
            text(screen, "welcome to warp zone!", 16, 52, 7);
            if zone == 2 {
                text(screen, "5", 56, 72, 7);
            } else {
                let digits = if zone == 1 {
                    ["4", "3", "2"]
                } else {
                    ["8", "7", "6"]
                };
                for (index, digit) in digits.iter().enumerate() {
                    text(screen, digit, 24 + index as i32 * 32, 72, 7);
                }
            }
        }
    }

    #[no_panic]
    fn draw_player(&self, screen: &mut impl Pico8) {
        let player = self
            .draw_frame
            .as_ref()
            .map_or(&self.player, |frame| &frame.player);
        let camera = self
            .draw_frame
            .as_ref()
            .map_or(self.camera, |frame| frame.camera);
        self.player_palette(screen, self.visible_character);
        let player_x = (player.x - camera).div_euclid(ONE) - 4;
        let player_y = player.y.div_euclid(ONE) + i32::from(player.height / 15) * 8
            - i32::from(player.height.div_ceil(8)) * 4
            + 12;
        screen.spr(
            i32::from(player.sprite),
            player_x,
            player_y,
            1,
            1,
            player.flip_x,
            false,
        );
        if let Some(top) = player.top_sprite {
            screen.spr(
                i32::from(top),
                player_x,
                player_y - 8,
                1,
                1,
                player.flip_x,
                false,
            );
        }
        self.palette(screen, identity_palette());
    }

    #[no_panic]
    fn hud(&self, screen: &mut impl Pico8) {
        self.palette(screen, identity_palette());
        text(screen, self.visible_character.name(), 12, 8, 7);
        text(screen, "world", 72, 8, 7);
        text(screen, "time", 100, 8, 7);
        let mut score = heapless::String::<16>::new();
        score.put_u32_zero_padded(
            self.draw_frame
                .as_ref()
                .map_or(self.blocks.score, |frame| frame.score)
                % 1_000_000,
            6,
        );
        text(screen, &score, 12, 13, 7);
        let mut coins = heapless::String::<4>::new();
        coins.put_u32_zero_padded(
            u32::from(
                self.draw_frame
                    .as_ref()
                    .map_or(self.blocks.coins, |frame| frame.coins),
            ),
            2,
        );
        text(screen, &coins, 52, 13, 7);
        let mut world = heapless::String::<8>::new();
        if self.visible_level == 6 && self.minus {
            world.put(" -1");
        } else {
            world
                .put_u32(u32::from((self.visible_level + 3) / 4))
                .put("-")
                .put_u32(u32::from((self.visible_level - 1) % 4 + 1));
        }
        text(screen, &world, 76, 13, 7);
        if self.visible_scene == Scene::Level && self.map_number != 28 {
            let mut time = heapless::String::<8>::new();
            time.put_u32(
                self.draw_frame
                    .as_ref()
                    .map_or(self.timer, |frame| frame.timer)
                    .div_ceil(256),
            );
            text(screen, &time, 104, 13, 7);
        }
        self.palette(screen, self.terrain_palette());
        screen.spr(254, 44, 12, 1, 1, false, false);
        self.palette(screen, identity_palette());
    }

    #[no_panic]
    fn draw_actors(&self, screen: &mut impl Pico8, layer: i8) {
        let camera = self
            .draw_frame
            .as_ref()
            .map_or(self.camera, |frame| frame.camera);
        let kind = self
            .draw_frame
            .as_ref()
            .map_or(self.level.kind, |frame| frame.kind);
        if let Some(frame) = &self.draw_frame {
            for actor in frame.actors.iter().rev() {
                self.draw_actor(screen, &actor.expand(), layer, camera, kind);
            }
        } else {
            for actor in self.blocks.actors.iter().rev() {
                self.draw_actor(screen, &actor, layer, camera, kind);
            }
        }
        self.palette(screen, identity_palette());
    }

    #[no_panic]
    fn draw_actor(
        &self,
        screen: &mut impl Pico8,
        actor: &super::blocks::Actor,
        layer: i8,
        camera: i32,
        kind: u8,
    ) {
        if actor.layer() != layer {
            return;
        }
        if actor.sprite == 0 && actor.second_sprite().is_none() && actor.upper_sprites().is_none() {
            return;
        }
        let mut palette = identity_palette();
        for (index, color) in actor.colors(kind).bytes().enumerate() {
            if let Some(entry) = palette.get_mut(index + 1) {
                *entry = color & 15;
            }
        }
        self.palette(screen, palette);
        if actor.id == 28 {
            let x = (actor.x - camera).div_euclid(ONE);
            screen.line(
                x,
                actor.origin_y().div_euclid(ONE) + 12,
                x,
                actor.rope_y().div_euclid(ONE) + 10,
                7,
            );
        }
        let definition = actor.definition();
        let x = (actor.x - camera).div_euclid(ONE) - i32::from(actor.width().div_ceil(8)) * 4;
        let mut y = actor.y.div_euclid(ONE) + 12 + i32::from(definition.height / 15) * 8
            - i32::from(definition.height.div_ceil(8)) * 4;
        if actor.flip_y() && actor.width() <= 8 && actor.second_sprite().is_some() {
            y -= 8;
        }
        if let Some([left, right]) = actor.upper_sprites() {
            let sprites = [
                actor.sprite,
                actor.second_sprite().unwrap_or(actor.sprite),
                left,
                right,
            ];
            let base_y = y - if actor.flip_y() { 8 } else { 0 };
            for (index, sprite) in sprites.into_iter().enumerate() {
                let column = index % 2;
                let row = index / 2;
                screen.spr(
                    i32::from(sprite),
                    x + if actor.flip_x() {
                        (1 - column) as i32 * 8
                    } else {
                        column as i32 * 8
                    },
                    base_y
                        + if actor.flip_y() {
                            row as i32 * 8
                        } else {
                            -(row as i32) * 8
                        },
                    1,
                    1,
                    actor.flip_x(),
                    actor.flip_y(),
                );
            }
            if self.selected_level > 20 && actor.timer2() < 30 {
                screen.spr(
                    151,
                    (actor.x - camera).div_euclid(ONE) - 7,
                    actor.y.div_euclid(ONE) - 1,
                    1,
                    1,
                    actor.flip_x(),
                    false,
                );
            }
            return;
        }
        if matches!(actor.id, 23..=29) {
            for column in 0..actor.width().div_ceil(8) {
                screen.spr(
                    i32::from(actor.sprite),
                    x + i32::from(column) * 8,
                    y,
                    1,
                    1,
                    actor.flip_x(),
                    actor.flip_y(),
                );
            }
            return;
        }
        for row in 0..=actor.segments() {
            let sprite = if row == actor.segments() {
                actor.sprite
            } else {
                159
            };
            screen.spr(
                i32::from(sprite),
                x + if actor.width() > 8 && actor.flip_x() {
                    8
                } else {
                    0
                },
                y - i32::from(row) * 8,
                1,
                1,
                actor.flip_x(),
                actor.flip_y(),
            );
        }
        if let Some(second) = actor.second_sprite() {
            screen.spr(
                i32::from(second),
                x + if actor.width() > 8 && !actor.flip_x() {
                    8
                } else {
                    0
                },
                y + if actor.width() > 8 {
                    0
                } else if actor.flip_y() {
                    8
                } else {
                    -8
                },
                1,
                1,
                actor.flip_x(),
                actor.flip_y(),
            );
        }
        if actor.id == 11 && actor.timer2() < 30 {
            self.palette(screen, identity_palette());
            screen.spr(
                151,
                (actor.x - camera).div_euclid(ONE) - 4,
                actor.y.div_euclid(ONE) + 2,
                1,
                1,
                actor.flip_x(),
                false,
            );
        }
        if actor.bounce() != NO_BOUNCE {
            if let Some(wings) = actor.wings() {
                self.palette(screen, identity_palette());
                screen.spr(
                    i32::from(wings),
                    (actor.x - camera).div_euclid(ONE) - 4,
                    actor.y.div_euclid(ONE) + 4,
                    1,
                    1,
                    actor.flip_x(),
                    false,
                );
            }
        }
    }

    #[no_panic]
    fn terrain_palette(&self) -> [u8; 16] {
        const COLORS: [&str; 12] = [
            "142?8<",
            "12209<<0?6",
            "148<",
            "162036;7?7",
            "142?3=8<;7",
            "14388<;9",
            "14388<;9",
            "05163=97;7?7",
            "00",
            "4882",
            "1302325>82;8?;",
            "134;;89;",
        ];
        let mut palette = identity_palette();
        for pair in COLORS
            .get(usize::from(
                self.draw_frame
                    .as_ref()
                    .map_or(self.level.kind, |frame| frame.kind)
                    .wrapping_sub(1),
            ))
            .copied()
            .unwrap_or("")
            .as_bytes()
            .chunks_exact(2)
        {
            palette[usize::from(pair[0] & 15)] = pair[1] & 15;
        }
        let frame = if self.visible_scene == Scene::Level {
            self.draw_frame
                .as_ref()
                .map_or(self.level_frame, |frame| frame.level_frame)
        } else {
            self.frame
        };
        palette[10] = [9, 10, 4, 10, 9][(frame / 10 % 5) as usize];
        palette
    }

    #[no_panic]
    fn player_palette(&self, screen: &mut impl Pico8, character: Character) {
        let player = self
            .draw_frame
            .as_ref()
            .map_or(&self.player, |frame| &frame.player);
        let mut colors = match character {
            Character::Mario => "dhije",
            Character::Luigi => "agije",
        };
        if self.visible_scene == Scene::Level {
            if player.hp == 3 {
                colors = "hoijd";
            }
            if (player.hp == 3 && self.visible_powerup_timer > 0) || self.visible_star_timer > 0 {
                let period = if self.visible_star_timer > 0 && self.visible_star_timer < 100 {
                    6
                } else {
                    3
                };
                let timer = if self.visible_powerup_timer > 0 {
                    u16::from(self.visible_powerup_timer)
                } else {
                    self.visible_star_timer
                };
                // Source resets palette 1..5 after each actor; short flash
                // strings leave fifth color at identity, even for fire Mario.
                colors = ["icgi", "idgi", "daii"][usize::from(timer / period % 3)];
            }
        }
        let mut palette = identity_palette();
        for (index, color) in colors.bytes().enumerate() {
            if let Some(entry) = palette.get_mut(index + 1) {
                *entry = color & 15;
            }
        }
        self.palette(screen, palette);
    }

    #[no_panic]
    fn palette(&self, screen: &mut impl Pico8, palette: [u8; 16]) {
        const NORMAL: [u8; 16] = [0, 3, 28, 27, 4, 5, 6, 7, 8, 9, 25, 26, 12, 22, 14, 15];
        const UNDERGROUND: [u8; 16] = [0, 3, 19, 27, 4, 5, 6, 7, 8, 9, 25, 11, 12, 22, 1, 15];
        let display = if self.level.kind == 2 {
            UNDERGROUND
        } else {
            NORMAL
        };
        for (index, color) in palette.iter().enumerate() {
            screen.pal(index as i32, i32::from(display[usize::from(*color & 15)]));
        }
        screen.palt(0, false);
        screen.palt(12, true);
    }
}

#[no_panic]
fn identity_palette() -> [u8; 16] {
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
}

#[no_panic]
fn demo_value(table: &[u8], frame: u32) -> u8 {
    let mut start = 0;
    let mut value = 0;
    for pair in table.chunks(2) {
        let duration = pair.get(1).copied().map_or(20_000, u32::from);
        if frame >= start && frame <= start + duration {
            value = pair[0];
        }
        start += duration;
    }
    value
}

#[no_panic]
fn text(screen: &mut impl Pico8, label: &str, x: i32, y: i32, color: i32) {
    for (index, character) in label.bytes().enumerate() {
        if character < 32 {
            continue;
        }
        let start = usize::from(character - 32) * 8;
        for row in 0..5 {
            let bits = data::FONT.get(start + row).copied().unwrap_or(0);
            for column in 0..4 {
                if bits & (1 << column) != 0 {
                    screen.pset(x + index as i32 * 4 + column, y + row as i32, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use core::fmt::Write;
    extern crate std;
    use super::*;
    use crate::mario::level::Tile;

    fn press(game: &mut MarioGame, button: u8) {
        game.set_buttons(button);
        game.step().unwrap();
        game.set_buttons(0);
    }

    fn render(game: &MarioGame) -> std::vec::Vec<supren_render::PixelRow> {
        let mut pixels = std::vec![[[0u8; 3]; (240) / 2]; 128];
        game.draw(ScreenTarget {
            buf: &mut pixels,
            origin_x: 0,
            origin_y: 0,
            scale: 1,
            crop_x: 0,
            native_h: 128,
        });
        pixels
    }

    #[test]
    fn warp_zone_deletes_actors_before_captured_count_update() {
        for keep_enemy in [false, true] {
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.selected_level = 2;
            game.map_number = 2;
            game.reload_level(false).unwrap();
            game.level.spawn_points.clear();
            game.player.x = (i32::from(game.level.width_tiles) * 8 - 60) * ONE;
            game.player.y = 60 * ONE;
            game.camera = game.player.x - 60 * ONE;
            for (id, offset) in [(14, 32), (41, 48), (45, 64)] {
                game.blocks
                    .spawn(id, game.player.x - offset * ONE, 88 * ONE)
                    .unwrap();
            }
            assert_eq!(game.blocks.actors.len(), 3);
            assert!(
                game.blocks
                    .actors
                    .iter()
                    .all(|actor| actor.flags() & (128 << 3) == 0)
            );
            assert_eq!(game.blocks.warp_zone, None);
            if keep_enemy {
                game.blocks
                    .spawn(2, game.player.x - 80 * ONE, 88 * ONE)
                    .unwrap();
            }

            game.step().unwrap();

            assert_eq!(game.blocks.warp_zone, Some(1));
            assert_eq!(game.blocks.actors.len(), usize::from(keep_enemy));
            if keep_enemy {
                let enemy = game.blocks.actors.at(0);
                assert_eq!(enemy.id, 2);
                assert_eq!(enemy.age, 1);
            }
            game.step().unwrap();
        }
    }

    #[test]
    fn save_uses_level_entry_progress_and_load_resets_transient_state() {
        let mut game = MarioGame::new(0, 0).unwrap();
        game.scene = Scene::Level;
        game.selected_level = 2;
        game.character = Character::Luigi;
        game.player.hp = 3;
        game.blocks.quest = true;
        game.blocks.lives = 7;
        game.blocks.coins = 63;
        game.blocks.score = 123456;
        game.reload_level(true).unwrap();
        let entry = game.checkpoint().unwrap();
        game.blocks.lives = 4;
        game.blocks.coins = 91;
        game.blocks.score = 777777;
        game.player.hp = 1;
        game.map_number = 30; // Pipe/subarea reload does not change level entry.
        game.reload_level(false).unwrap();
        assert_eq!(game.checkpoint(), Some(entry));
        game.blocks.hit_pole = true;
        game.blocks.hit_axe = true;
        game.blocks.transition_timer = 350;
        game.blocks.star_timer = 99;
        game.pipe_timer = 120;
        game.vine_timer = 24;
        game.sky_fall = true;
        game.frame_remainder = 999;

        assert!(game.load_checkpoint(entry, 9000));

        assert_eq!(game.map_number, data::LEVEL_MAPS[1]);
        assert_eq!(game.scene, Scene::Level);
        assert_eq!(game.visible_scene, Scene::Level);
        assert_eq!(game.player.hp, 3);
        assert_eq!(game.character, Character::Luigi);
        assert_eq!(game.blocks.lives, 7);
        assert_eq!(game.blocks.coins, 63);
        assert_eq!(game.blocks.score, 123456);
        assert!(game.blocks.quest);
        assert!(game.blocks.actors.is_empty());
        assert!(!game.blocks.hit_pole && !game.blocks.hit_axe && !game.sky_fall);
        assert_eq!(
            (
                game.pipe_timer,
                game.vine_timer,
                game.blocks.transition_timer,
                game.blocks.star_timer,
                game.frame_remainder
            ),
            (0, 0, 0, 0, 0)
        );
        assert_eq!(game.timer, u32::from(data::INITIAL_TIMES[1]) * 256);
        assert_eq!(game.checkpoint(), Some(entry));
        assert!(!game.tick(9000).unwrap());

        for invalid in [
            MarioCheckpoint { level: 0, ..entry },
            MarioCheckpoint { level: 33, ..entry },
            MarioCheckpoint { power: 0, ..entry },
            MarioCheckpoint {
                coins: 100,
                ..entry
            },
            MarioCheckpoint { lives: 0, ..entry },
        ] {
            assert!(!game.load_checkpoint(invalid, 10000));
            assert_eq!(game.checkpoint(), Some(entry));
        }
    }

    #[test]
    fn compact_draw_snapshot_matches_live_actor_pixels_for_all_definitions() {
        let mut game = MarioGame::new(0, 0).unwrap();
        game.scene = Scene::Level;
        game.visible_scene = Scene::Level;
        game.selected_level = 25; // Include Bowser's second-quest overlay.
        game.camera = ONE / 3;
        for definition in data::BLOCK_ACTORS.iter() {
            for kind in 1..=12 {
                for age in [0, 1] {
                    game.draw_frame = None;
                    game.level.kind = kind;
                    game.blocks.actors.clear();
                    let mut actor = super::super::blocks::Actor::from_definition(
                        definition,
                        56 * ONE + ONE / 5,
                        64 * ONE + ONE / 7,
                        false,
                    );
                    actor.dx = ONE / 2;
                    actor.dy = -ONE / 3;
                    actor.age = age;
                    if actor.id != 45 {
                        actor.set_flip_x(age != 0);
                        actor.set_flip_y(age != 0);
                    }
                    game.blocks.actors.push(actor).unwrap();
                    let expected = render(&game);
                    game.capture_draw_frame().unwrap();
                    assert_eq!(
                        render(&game),
                        expected,
                        "actor={}, kind={kind}, age={age}",
                        definition.id
                    );
                }
            }
        }
    }

    fn render_strips(game: &MarioGame) -> std::vec::Vec<supren_render::PixelRow> {
        let mut strips = std::vec::Vec::new();
        for start in (0..128).step_by(16) {
            let mut pixels = std::vec![[[0u8; 3]; (240) / 2]; 16];
            game.draw(ScreenTarget {
                buf: &mut pixels,
                origin_x: 0,
                origin_y: -start,
                scale: 1,
                crop_x: 0,
                native_h: 128,
            });
            strips.extend(pixels);
        }
        strips
    }

    #[test]
    fn title_restart_preserves_last_demo_draw() {
        fn demo() -> MarioGame {
            let mut game = MarioGame::new(0, 0).unwrap();
            for _ in 0..1459 {
                game.step().unwrap();
            }
            assert_eq!(game.level_frame, 1399);
            game
        }
        let mut waiting = demo();
        let mut restart = demo();
        waiting.level_frame -= 1;
        waiting.step().unwrap();
        waiting.level_frame = 1400;
        restart.step().unwrap();
        assert_eq!(restart.scene, Scene::Title);
        assert_eq!(restart.level_frame, 0);
        assert_eq!(restart.player.hp, 1);
        assert!(restart.blocks.actors.is_empty());
        assert_eq!(render(&waiting), render(&restart));
        assert_eq!(render(&restart), render_strips(&restart));
        restart.step().unwrap();
        assert!(restart.draw_frame.is_none());
        assert_eq!(restart.player.sprite, 96);
    }

    #[test]
    fn title_demo_selection_start_and_restarts_match_original_lua() {
        let mut reference = include_str!("data/title_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..8u8 {
            let mut game = MarioGame::new(0, 0).unwrap();
            for frame in 0..1700u16 {
                let held = if case == 1 && frame == 0 {
                    16
                } else if case == 2 && frame == 0 {
                    2
                } else if case == 2 && frame == 2 {
                    4
                } else if case == 2 && frame == 4 || case == 3 && frame == 500 {
                    16
                } else if case == 4 && frame == 500 {
                    2
                } else if case == 5 && (480..490).contains(&frame) {
                    32
                } else if case == 6 && frame == 600 {
                    2
                } else if case == 7 && frame == 600 {
                    16
                } else {
                    0
                };
                game.set_buttons(held);
                let pressed = game.pressed;
                game.step().unwrap();
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("F"));
                macro_rules! check {
                    ($fields:ident, $value:expr) => {
                        assert_eq!(
                            f64::from($value),
                            $fields.next().unwrap().parse::<f64>().unwrap(),
                            "case {case}, frame {frame}, {}",
                            stringify!($value)
                        );
                    };
                }
                macro_rules! fixed {
                    ($fields:ident, $value:expr) => {
                        let expected =
                            $fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                        assert!(
                            (f64::from($value) - expected).abs() <= f64::from(ONE) / 16.0,
                            "case {case}, frame {frame}, {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(fields, case);
                check!(fields, frame);
                check!(fields, held);
                check!(fields, pressed);
                check!(fields, game.map_number);
                check!(fields, game.selected_level);
                check!(fields, game.player.hp);
                fixed!(fields, game.player.x);
                fixed!(fields, game.player.y);
                fixed!(fields, game.player.dx);
                fixed!(fields, game.player.dy);
                let mut sprite = heapless::String::<16>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "case {case}, frame {frame}"
                );
                check!(fields, game.player.height);
                check!(fields, u8::from(game.player.grounded));
                check!(fields, u8::from(game.player.flip_x));
                fixed!(fields, game.camera);
                check!(fields, game.timer);
                check!(fields, game.level_frame);
                let transition = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_timer,
                    transition.saturating_sub(1),
                    "case {case}, frame {frame}"
                );
                let elapsed = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_elapsed,
                    elapsed + u16::from(game.blocks.transition_timer > 0)
                );
                check!(fields, game.blocks.info_timer);
                let power = fields.next().unwrap().parse::<u8>().unwrap();
                assert_eq!(game.blocks.powerup_timer, power.saturating_sub(1));
                let star = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(game.blocks.star_timer, star.saturating_sub(1));
                let fire = fields.next().unwrap().parse::<u8>().unwrap();
                assert_eq!(game.blocks.fire_timer, fire.saturating_sub(1));
                let hurt = fields.next().unwrap().parse::<u8>().unwrap();
                assert_eq!(game.blocks.sound_timer, hurt.saturating_sub(1));
                check!(fields, game.blocks.score);
                check!(fields, game.blocks.coins);
                check!(fields, game.blocks.lives);
                check!(fields, game.blocks.actors.len() as u32);
                check!(fields, u8::from(game.scene == Scene::Title));
                check!(fields, u8::from(game.visible_scene == Scene::Title));
                check!(
                    fields,
                    u8::from(game.selected_character == Character::Luigi)
                );
                check!(fields, u8::from(game.blocks.music_stop));
                check!(
                    fields,
                    game.draw_frame
                        .as_ref()
                        .map_or(game.blocks.actors.len(), |draw| draw.actors.len())
                        as u32
                );
                assert!(fields.next().is_none());
                for actor in game.blocks.actors.iter() {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("A"));
                    check!(fields, actor.id);
                    fixed!(fields, actor.x);
                    fixed!(fields, actor.y);
                    fixed!(fields, actor.dx);
                    fixed!(fields, actor.dy);
                    let mut sprite = heapless::String::<16>::new();
                    write!(sprite, "{}", actor.sprite).unwrap();
                    if let Some(second) = actor.second_sprite() {
                        write!(sprite, ":{second}").unwrap();
                    }
                    assert_eq!(
                        sprite.as_str(),
                        fields.next().unwrap(),
                        "case {case}, frame {frame}, actor {}",
                        actor.id
                    );
                    check!(fields, actor.countdown());
                    check!(fields, actor.age);
                    assert_eq!(
                        f64::from(actor.flags()) / 8.0,
                        fields.next().unwrap().parse::<f64>().unwrap()
                    );
                    assert!(fields.next().is_none());
                }
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    check!(fields, sound.id);
                    check!(fields, sound.channel);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                for track in &game.blocks.tracks {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("M"));
                    check!(fields, *track);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("M,")));
                if frame % 200 == 0 || game.draw_frame.is_some() {
                    assert_eq!(render(&game), render_strips(&game));
                }
                checkpoints += 1;
            }
        }
        assert_eq!(checkpoints, 13600);
        assert!(reference.next().is_none());
    }

    #[test]
    fn maze_warp_detection_and_minus_wall_match_original_lua() {
        let mut reference = include_str!("data/travel_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut cases = 0;
        let mut checkpoints = 0;
        while let Some(line) = reference.next() {
            let header: heapless::Vec<i32, 8> = line
                .split(',')
                .skip(1)
                .map(|v| v.parse().unwrap())
                .collect();
            assert_eq!(header[0], cases);
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.selected_level = header[1] as u8;
            game.map_number = header[2] as u8;
            game.player.hp = header[3] as u8;
            game.reload_level(false).unwrap();
            game.timer = 643 * 128;
            for row in 0..14 {
                for column in 0..i32::from(game.level.width_tiles) {
                    game.level.set_tile(column, row, Tile::new(0, 0));
                }
            }
            let marker = header[5];
            game.player.x = (header[4] * 128 + 4) * ONE;
            game.player.y = if marker == 255 {
                41 * ONE / 2
            } else {
                60 * ONE
            };
            game.player.grounded = false;
            game.camera = game.player.x - 60 * ONE;
            if marker == 0 {
                game.player.x = (i32::from(game.level.width_tiles) * 8 - 60) * ONE;
                game.camera = game.player.x - 60 * ONE;
            } else {
                game.level.set_tile(
                    (game.player.x + if marker == 255 { 5 * ONE / 2 } else { 0 })
                        .div_euclid(8 * ONE),
                    game.player.y.div_euclid(8 * ONE),
                    Tile::new(marker as u8, 0),
                );
            }
            for frame in 0..header[6] {
                game.level.spawn_points.clear();
                game.step().unwrap();
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("F"));
                macro_rules! check {
                    ($fields:ident, $value:expr) => {
                        assert_eq!(
                            f64::from($value),
                            $fields.next().unwrap().parse::<f64>().unwrap(),
                            "case {cases}, frame {frame}, {}",
                            stringify!($value)
                        );
                    };
                }
                macro_rules! fixed {
                    ($fields:ident, $value:expr) => {
                        let expected =
                            $fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                        assert!(
                            (f64::from($value) - expected).abs() <= f64::from(ONE) / 16.0,
                            "case {cases}, frame {frame}, {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(fields, frame);
                check!(fields, game.map_number);
                check!(fields, game.player.hp);
                fixed!(fields, game.player.x);
                fixed!(fields, game.player.y);
                fixed!(fields, game.player.dx);
                fixed!(fields, game.player.dy);
                let mut sprite = heapless::String::<16>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "case {cases}, frame {frame}"
                );
                check!(fields, game.player.height);
                check!(fields, u8::from(game.player.grounded));
                check!(fields, u8::from(game.player.flip_x));
                fixed!(fields, game.camera);
                check!(fields, game.timer);
                check!(fields, game.level_frame);
                let wall = fields.next().unwrap().parse::<u8>().unwrap();
                assert_eq!(game.player.wall_timer, wall.saturating_sub(1));
                check!(fields, game.blocks.warp_zone.map_or(-1, i32::from));
                let transition = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(game.blocks.transition_timer, transition.saturating_sub(1));
                let elapsed = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_elapsed,
                    elapsed + u16::from(game.blocks.transition_timer > 0)
                );
                check!(fields, game.blocks.info_timer);
                check!(fields, u8::from(game.blocks.dead));
                check!(fields, u8::from(game.blocks.pit));
                check!(fields, game.blocks.lives);
                check!(fields, u8::from(game.blocks.frenzy));
                assert!(fields.next().is_none());
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    check!(fields, sound.id);
                    check!(fields, sound.channel);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                for track in &game.blocks.tracks {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("M"));
                    check!(fields, *track);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("M,")));
                if frame == 0 {
                    assert_eq!(render(&game), render_strips(&game));
                }
                checkpoints += 1;
            }
            cases += 1;
        }
        assert_eq!(cases, 105);
        assert_eq!(checkpoints, 642);
    }

    #[test]
    fn vine_attachment_sky_travel_and_return_match_original_lua() {
        let mut reference = include_str!("data/vine_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..12u8 {
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.selected_level = [9, 9, 9, 9, 13, 21][usize::from(case / 2)];
            game.map_number = [9, 9, 9, 9, 13, 17][usize::from(case / 2)];
            game.player.hp = if case % 2 == 0 { 1 } else { 3 };
            game.reload_level(false).unwrap();
            game.timer = 643 * 128;
            game.player.x = 72 * ONE;
            game.player.y = 52 * ONE;
            game.player.grounded = false;
            game.camera = 12 * ONE;
            game.level.set_tile(9, 6, Tile::new(175, 0));
            for frame in 0..600u16 {
                let mut held = 0;
                if case < 2 && frame == 1 {
                    held = 2;
                } else if (2..4).contains(&case) && frame == 1 {
                    held = 1;
                } else if case >= 6 && frame == 1 {
                    held = 4;
                }
                if case >= 6 && frame == 442 {
                    held = 1;
                }
                if case >= 6 && frame == 470 {
                    game.player.y = 501 * ONE;
                    game.player.dy = 0;
                    game.blocks.on_vine = false;
                }
                game.level.spawn_points.clear();
                game.set_buttons(held);
                game.step().unwrap();
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("F"));
                macro_rules! check {
                    ($fields:ident, $value:expr) => {
                        assert_eq!(
                            f64::from($value),
                            $fields.next().unwrap().parse::<f64>().unwrap(),
                            "case {case}, frame {frame}, {}",
                            stringify!($value)
                        );
                    };
                }
                macro_rules! fixed {
                    ($fields:ident, $value:expr) => {
                        let expected =
                            $fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                        assert!(
                            (f64::from($value) - expected).abs() <= f64::from(ONE) / 16.0,
                            "case {case}, frame {frame}, {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(fields, case);
                check!(fields, frame);
                check!(fields, game.map_number);
                check!(fields, game.selected_level);
                check!(fields, game.player.hp);
                fixed!(fields, game.player.x);
                fixed!(fields, game.player.y);
                fixed!(fields, game.player.dx);
                fixed!(fields, game.player.dy);
                let mut sprite = heapless::String::<16>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "case {case}, frame {frame}"
                );
                check!(fields, game.player.height);
                check!(fields, game.player.layer);
                check!(fields, u8::from(game.player.grounded));
                check!(fields, u8::from(game.player.flip_x));
                fixed!(fields, game.camera);
                check!(fields, game.timer);
                check!(fields, game.level_frame);
                let vine = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(game.vine_timer, vine.saturating_sub(1));
                let transition = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(game.blocks.transition_timer, transition.saturating_sub(1));
                let elapsed = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_elapsed,
                    elapsed + u16::from(game.vine_timer > 0 || game.blocks.transition_timer > 0)
                );
                check!(fields, game.blocks.info_timer);
                check!(fields, u8::from(game.blocks.on_vine));
                fixed!(fields, game.vine_x);
                check!(fields, game.return_map);
                check!(fields, game.blocks.actors.len() as u32);
                assert!(fields.next().is_none());
                for actor in game.blocks.actors.iter() {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("A"));
                    check!(fields, actor.id);
                    fixed!(fields, actor.x);
                    fixed!(fields, actor.y);
                    let mut sprite = heapless::String::<64>::new();
                    for _ in 0..actor.segments() {
                        write!(sprite, "159:").unwrap();
                    }
                    write!(sprite, "{}", actor.sprite).unwrap();
                    assert_eq!(sprite.as_str(), fields.next().unwrap());
                    check!(fields, actor.age);
                    assert!(fields.next().is_none());
                }
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    check!(fields, sound.id);
                    check!(fields, sound.channel);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                for track in &game.blocks.tracks {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("M"));
                    check!(fields, *track);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("M,")));
                if frame % 100 == 0 {
                    assert_eq!(render(&game), render_strips(&game));
                }
                checkpoints += 1;
                if case < 6 && frame == 30 {
                    break;
                }
            }
        }
        assert_eq!(checkpoints, 3786);
        assert!(reference.next().is_none());
    }

    #[test]
    fn second_quest_restart_preserves_final_castle_frame() {
        fn ending() -> MarioGame {
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.selected_level = 32;
            game.reload_level(true).unwrap();
            game.level.spawn_points.clear();
            game.camera = (480 * 8 - 128) * ONE;
            game.player.x = game.camera + 80 * ONE;
            game.player.y = 88 * ONE;
            game.player.hp = 3;
            game.blocks.hit_axe = true;
            game.blocks.transition_timer = 200;
            game.blocks.transition_elapsed = 500;
            game.blocks.score = 1234;
            game.blocks.coins = 42;
            game
        }
        let mut waiting = ending();
        let mut restart = ending();
        waiting.step().unwrap();
        restart.set_buttons(16);
        restart.step().unwrap();
        assert_eq!(restart.scene, Scene::Title);
        assert_eq!(restart.selected_level, 1);
        assert_eq!(restart.map_number, 1);
        assert!(restart.blocks.quest);
        assert!(restart.blocks.hit_axe); // Source restart retains hitaxe.
        assert_eq!(restart.blocks.lives, 3);
        assert_eq!(restart.blocks.score, 0);
        assert_eq!(restart.blocks.coins, 0);
        assert_eq!(render(&waiting), render(&restart));
        assert_eq!(render(&restart), render_strips(&restart));
        restart.set_buttons(0);
        restart.step().unwrap();
        assert!(restart.draw_frame.is_none());
        assert_eq!(restart.visible_scene, Scene::Title);
    }

    #[test]
    fn title_selection_uses_edges_and_world_bounds() {
        let mut game = MarioGame::new(0, 0).unwrap();
        game.set_buttons(2);
        game.step().unwrap();
        game.step().unwrap();
        assert_eq!(game.selected_level(), 5);
        game.set_buttons(0);
        for _ in 0..10 {
            press(&mut game, 2);
        }
        assert_eq!(game.selected_level(), 29);
        for _ in 0..10 {
            press(&mut game, 1);
        }
        assert_eq!(game.selected_level(), 1);
        press(&mut game, 12);
        assert_eq!(game.selected_character(), Character::Luigi);
    }

    #[test]
    fn start_and_intro_keep_source_phase_order() {
        let mut game = MarioGame::new(0, 0).unwrap();
        press(&mut game, 2);
        press(&mut game, 4);
        press(&mut game, 16);
        assert_eq!(game.scene(), Scene::Intro { remaining: 149 });
        assert_eq!(game.visible_scene, Scene::Title);
        for _ in 0..148 {
            game.step().unwrap();
        }
        assert_eq!(game.scene(), Scene::Intro { remaining: 1 });
        game.step().unwrap();
        assert_eq!(game.scene(), Scene::Level);
        assert_eq!(game.character, Character::Luigi);
        assert_eq!(game.level.kind, 1);
        let mut expected = Level::new();
        expected.load(data::LEVEL_MAPS[4]).unwrap();
        assert_eq!(game.level.width_tiles, expected.width_tiles);
        assert_eq!(game.level.spawn_points, expected.spawn_points);
    }

    #[test]
    fn sixty_frames_per_second_and_short_presses_survive() {
        let mut game = MarioGame::new(0, 0).unwrap();
        game.set_buttons(4);
        game.set_buttons(0);
        assert!(!game.tick(16).unwrap());
        assert_eq!(game.selected_character(), Character::Mario);
        assert!(game.tick(17).unwrap());
        assert_eq!(game.selected_character(), Character::Luigi);
        for now in 18..=1000 {
            game.tick(now).unwrap();
        }
        assert_eq!(game.frame(), 60);
        game.tick(10_000).unwrap();
        assert_eq!(game.frame(), 64);
    }

    #[test]
    fn redraw_is_repeatable_and_does_not_consume_pending_input() {
        let mut game = MarioGame::new(0, 12345).unwrap();
        game.set_buttons(16);
        let first = render(&game);
        assert_eq!(first, render(&game));
        assert_eq!(game.scene(), Scene::Title);
        assert_eq!(game.frame(), 0);
        game.step().unwrap();
        assert_eq!(game.scene(), Scene::Intro { remaining: 149 });
        game.step().unwrap();
        assert_ne!(first, render(&game));
    }

    #[test]
    fn strip_redraw_matches_title_intro_big_crouch_growth_and_star() {
        let mut game = MarioGame::new(0, 0).unwrap();
        for state in 0..6 {
            if state == 2 {
                for _ in 0..148 {
                    game.step().unwrap();
                }
                game.player.hp = 2;
                game.player.y = 177 * ONE / 2;
                game.step().unwrap();
                assert_eq!(game.player.top_sprite, Some(64));
                assert_eq!(game.player.height, 15);
            } else if state == 3 {
                game.set_buttons(8);
                game.step().unwrap();
                assert_eq!(game.player.top_sprite, Some(71));
                assert!(game.player.crouch);
            } else if state == 4 {
                game.blocks.spawn(19, game.player.x, game.player.y).unwrap();
                game.set_buttons(0);
                game.step().unwrap();
                assert_eq!(game.player.hp, 3);
                assert_eq!(game.blocks.powerup_timer, 59);
                assert!(
                    game.blocks
                        .actors
                        .iter()
                        .any(|actor| actor.second_sprite() == Some(201))
                );
            } else if state == 5 {
                for _ in 0..59 {
                    game.step().unwrap();
                }
                game.blocks.spawn(20, game.player.x, game.player.y).unwrap();
                game.step().unwrap();
                assert_eq!(game.blocks.star_timer, 719);
            }
            let complete = render(&game);
            assert_eq!(complete, render_strips(&game));
            if state == 0 {
                press(&mut game, 16);
                game.step().unwrap();
            }
        }
    }

    #[test]
    fn timer_starts_after_intro_and_keeps_fixed_fraction() {
        let mut game = MarioGame::new(0, 0).unwrap();
        press(&mut game, 16);
        for _ in 0..149 {
            game.step().unwrap();
        }
        assert_eq!(game.timer, 400 * 256);
        for _ in 0..60 {
            game.step().unwrap();
        }
        assert_eq!(game.timer, 400 * 256 - 600);
        let before = game.timer;
        render(&game);
        render(&game);
        assert_eq!(game.timer, before);
    }

    #[test]
    fn powerup_collection_and_freeze_match_original_lua() {
        let mut reference = include_str!("data/powerup_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..14 {
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.timer = 400 * 256;
            game.player.hp = [1, 1, 2, 3, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1][case];
            if game.player.hp > 1 {
                game.player.y = 88 * ONE;
            }
            if case == 8 {
                game.player.dy = 2 * ONE;
            }
            game.blocks.spawn(49, 20 * ONE, 80 * ONE).unwrap();
            game.blocks.spawn(43, 36 * ONE, 80 * ONE).unwrap();
            let item = [18, 19, 19, 19, 18, 20, 21, 18, 18, 18, 19, 18, 18, 18][case];
            let x = match case {
                7 => 30 * ONE,
                11 => 30 * ONE - 1,
                12 | 13 => 32 * ONE,
                _ => 24 * ONE,
            };
            let y = if case == 8 { 101 * ONE } else { game.player.y };
            game.blocks.spawn(item, x, y).unwrap();
            if case == 8 {
                game.blocks.actors.newest_mut().unwrap().dy = -ONE;
            }
            if case == 13 {
                game.blocks.actors.newest_mut().unwrap().dx = ONE / 2;
            }
            if case == 9 || case == 10 {
                game.blocks
                    .spawn(if case == 9 { 19 } else { 18 }, 24 * ONE, 92 * ONE)
                    .unwrap();
            }
            if case >= 12 {
                game.level
                    .set_tile(4, 12, super::super::level::Tile::new(6, 0));
                game.blocks
                    .hit(&mut game.level, 36 * ONE, 100 * ONE, 1)
                    .unwrap();
            }
            for frame in 0..=720 {
                game.set_buttons(if (10..70).contains(&frame) { 2 } else { 0 });
                game.step().unwrap();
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
                assert_eq!(
                    game.player.hp,
                    fields.next().unwrap().parse::<u8>().unwrap()
                );
                for actual in [game.player.x, game.player.y, game.player.dx, game.player.dy] {
                    let expected =
                        (fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE)) as i32;
                    assert!(
                        (actual - expected).abs() <= ONE / 16,
                        "case {case}, frame {frame}: {actual} vs {expected}"
                    );
                }
                assert_eq!(
                    game.player.height,
                    fields.next().unwrap().parse::<u8>().unwrap()
                );
                assert_eq!(game.player.crouch, fields.next() == Some("1"));
                let mut sprite = heapless::String::<32>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "case {case}, frame {frame}"
                );
                assert_eq!(
                    game.visible_powerup_timer,
                    fields.next().unwrap().parse::<u8>().unwrap()
                );
                assert_eq!(
                    game.visible_star_timer,
                    fields.next().unwrap().parse::<u16>().unwrap()
                );
                assert_eq!(game.timer, fields.next().unwrap().parse::<u32>().unwrap());
                assert_eq!(
                    game.level_frame,
                    fields.next().unwrap().parse::<u32>().unwrap()
                );
                assert_eq!(
                    game.blocks.score,
                    fields.next().unwrap().parse::<u32>().unwrap()
                );
                assert_eq!(
                    game.blocks.lives,
                    fields.next().unwrap().parse::<i16>().unwrap()
                );
                assert_eq!(
                    game.blocks.actors.len(),
                    fields.next().unwrap().parse::<usize>().unwrap()
                );
                reference.next();
                let colors = reference.next().unwrap().strip_prefix("P,").unwrap();
                let mut expected_palette = identity_palette();
                for (index, color) in colors.bytes().enumerate() {
                    expected_palette[index + 1] = color & 15;
                }
                let mut actual_pixels = [[[0u8; 3]; (240) / 2]; 1];
                let mut expected_pixels = [[[0u8; 3]; (240) / 2]; 1];
                for (pixels, actual) in [(&mut actual_pixels, true), (&mut expected_pixels, false)]
                {
                    let mut state = Pico8State::new();
                    let mut screen = Pico8Screen::with_target(
                        &mut state,
                        ScreenTarget {
                            buf: pixels,
                            origin_x: 0,
                            origin_y: 0,
                            scale: 1,
                            crop_x: 0,
                            native_h: 1,
                        },
                    );
                    if actual {
                        game.player_palette(&mut screen, Character::Mario);
                    } else {
                        game.palette(&mut screen, expected_palette);
                    }
                    for color in 1..=5 {
                        screen.pset(color - 1, 0, color);
                    }
                }
                assert_eq!(
                    actual_pixels, expected_pixels,
                    "case {case}, frame {frame}: {colors}"
                );
                for actor in game.blocks.actors.iter() {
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
                    let mut sprite = heapless::String::<32>::new();
                    write!(sprite, "{}", actor.sprite).unwrap();
                    if let Some(second) = actor.second_sprite() {
                        write!(sprite, ":{second}").unwrap();
                    }
                    assert_eq!(sprite.as_str(), fields.next().unwrap());
                    assert_eq!(
                        actor.countdown(),
                        fields.next().unwrap().parse::<i16>().unwrap()
                    );
                    assert_eq!(actor.layer(), fields.next().unwrap().parse::<i8>().unwrap());
                    assert_eq!(actor.age, fields.next().unwrap().parse::<u16>().unwrap());
                }
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    assert_eq!(sound.id, fields.next().unwrap().parse::<u8>().unwrap());
                    assert_eq!(sound.channel, fields.next().unwrap().parse::<u8>().unwrap());
                }
                for track in &game.blocks.tracks {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("M"));
                    assert_eq!(*track, fields.next().unwrap().parse::<u8>().unwrap());
                }
                assert!(
                    !reference
                        .peek()
                        .is_some_and(|line| line.starts_with("S,") || line.starts_with("M,"))
                );
                checkpoints += 1;
            }
        }
        assert_eq!(checkpoints, 266);
        assert!(reference.next().is_none());
    }

    #[test]
    fn fireball_controls_and_lifecycles_match_original_lua() {
        let mut reference = include_str!("data/fireball_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..13 {
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.timer = 400 * 256;
            game.player.hp = if case == 2 || case == 7 { 2 } else { 3 };
            game.player.y = 88 * ONE;
            if case == 5 {
                for x in [72, 112, 152] {
                    game.blocks.spawn(33, x * ONE, 30 * ONE).unwrap();
                    let actor = game.blocks.actors.newest_mut().unwrap();
                    actor.dx = 0;
                    actor.dy = 0;
                }
                game.blocks.actors.regular_mut(0).unwrap().set_countdown(1);
                game.blocks.fireball_count = 3;
            } else if case == 7 {
                game.blocks.spawn(19, 24 * ONE, 88 * ONE).unwrap();
            } else if case == 8 || case == 9 {
                for row in 8..=12 {
                    game.level
                        .set_tile(10, row, super::super::level::Tile::new(2, 0));
                }
                game.blocks
                    .spawn(33, if case == 8 { 77 * ONE } else { 85 * ONE }, 90 * ONE)
                    .unwrap();
                let actor = game.blocks.actors.newest_mut().unwrap();
                actor.dx = if case == 8 { 2 * ONE } else { -2 * ONE };
                actor.dy = 0;
            } else if case == 10 {
                game.blocks.spawn(33, 72 * ONE, 30 * ONE).unwrap();
                let actor = game.blocks.actors.newest_mut().unwrap();
                actor.dx = 0;
                actor.dy = 0;
                actor.set_countdown(1);
            } else if case == 11 {
                game.blocks.spawn(33, 250 * ONE, 40 * ONE).unwrap();
                let actor = game.blocks.actors.newest_mut().unwrap();
                actor.dx = 2 * ONE;
                actor.dy = 0;
            }
            for frame in 0..=257 {
                let (held, pressed) = match case {
                    0..=2 if frame == 0 => (if case == 1 { 33 } else { 32 }, 32),
                    3 if frame < 10 => (40, if frame == 0 { 32 } else { 0 }),
                    4 if frame < 10 && frame % 2 == 0 => (32, 32),
                    5 if frame < 6 => (32, 32),
                    6 if frame == 0 => (48, 48),
                    7 if frame == 1 || frame == 60 => (32, 32),
                    12 if frame < 100 => (
                        if frame < 60 { 34 } else { 33 },
                        if frame % 10 == 0 { 32 } else { 0 },
                    ),
                    _ => (0, 0),
                };
                // Oracle supplies scripted edges independently of held state.
                game.held = held;
                game.pressed = pressed;
                game.step().unwrap();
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
                for actual in [game.player.x, game.player.y, game.player.dx, game.player.dy] {
                    let expected =
                        (fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE)) as i32;
                    assert!(
                        (actual - expected).abs() <= ONE / 16,
                        "case {case}, frame {frame}: {actual} vs {expected}"
                    );
                }
                let mut sprite = heapless::String::<32>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "case {case}, frame {frame}"
                );
                assert_eq!(
                    game.player.height,
                    fields.next().unwrap().parse::<u8>().unwrap()
                );
                assert_eq!(game.player.crouch, fields.next() == Some("1"));
                let fire_timer = fields.next().unwrap().parse::<u8>().unwrap();
                assert_eq!(game.blocks.fire_timer, fire_timer.saturating_sub(1));
                assert_eq!(
                    game.blocks.fireball_count,
                    fields.next().unwrap().parse::<u8>().unwrap()
                );
                assert_eq!(
                    game.visible_powerup_timer,
                    fields.next().unwrap().parse::<u8>().unwrap()
                );
                assert_eq!(
                    game.level_frame,
                    fields.next().unwrap().parse::<u32>().unwrap()
                );
                assert_eq!(game.timer, fields.next().unwrap().parse::<u32>().unwrap());
                assert_eq!(
                    game.blocks.actors.len(),
                    fields.next().unwrap().parse::<usize>().unwrap(),
                    "case {case}, frame {frame}"
                );
                reference.next();
                for actor in game.blocks.actors.iter() {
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
                    let mut sprite = heapless::String::<32>::new();
                    write!(sprite, "{}", actor.sprite).unwrap();
                    if let Some(second) = actor.second_sprite() {
                        write!(sprite, ":{second}").unwrap();
                    }
                    assert_eq!(
                        sprite.as_str(),
                        fields.next().unwrap(),
                        "case {case}, frame {frame}"
                    );
                    assert_eq!(
                        actor.countdown(),
                        fields.next().unwrap().parse::<i16>().unwrap()
                    );
                    assert_eq!(actor.layer(), fields.next().unwrap().parse::<i8>().unwrap());
                    assert_eq!(actor.age, fields.next().unwrap().parse::<u16>().unwrap());
                }
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    assert_eq!(sound.id, fields.next().unwrap().parse::<u8>().unwrap());
                    assert_eq!(sound.channel, fields.next().unwrap().parse::<u8>().unwrap());
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                checkpoints += 1;
            }
        }
        assert_eq!(checkpoints, 312);
        assert!(reference.next().is_none());
    }

    #[test]
    fn level_controls_move_player_and_redraw_preserves_simulation() {
        let mut game = MarioGame::new(0, 0).unwrap();
        press(&mut game, 16);
        for _ in 0..149 {
            game.step().unwrap();
        }
        let initial_x = game.player.x;
        game.set_buttons(34);
        for _ in 0..100 {
            game.step().unwrap();
        }
        assert!(game.player.x > initial_x + 60 * ONE);
        assert!(game.camera > 0);
        game.player = Player::new(132, 92);
        game.set_buttons(16);
        for _ in 0..20 {
            game.step().unwrap();
        }
        assert_eq!(game.blocks.coins, 1);
        assert_eq!(game.blocks.score, 200);
        assert!(!game.blocks.actors.is_empty());
        let player = game.player;
        let camera = game.camera;
        let actors: std::vec::Vec<_> = game.blocks.actors.iter().collect();
        let complete = render(&game);
        assert_eq!(complete, render(&game));
        assert_eq!(game.player, player);
        assert_eq!(game.camera, camera);
        assert!(game.blocks.actors.iter().eq(actors));
        assert_eq!(complete, render_strips(&game));
    }

    #[test]
    fn powered_brick_debris_and_fire_redraw_match_strips() {
        let mut game = MarioGame::new(0, 0).unwrap();
        game.scene = Scene::Level;
        game.player = Player::new(132, 88);
        game.player.hp = 2;
        game.level
            .set_tile(16, 8, super::super::level::Tile::new(6, 0));
        game.set_buttons(16);
        for _ in 0..20 {
            game.step().unwrap();
        }
        assert_eq!(game.blocks.score, 50);
        assert_eq!(game.level.tile(16, 8).sprite(), 0);
        assert!(game.blocks.actors.iter().any(|actor| actor.id == 45));
        assert_eq!(render(&game), render_strips(&game));
        game.player = Player::new(24, 88);
        game.player.hp = 3;
        game.set_buttons(32);
        game.step().unwrap();
        assert!(game.blocks.actors.iter().any(|actor| actor.id == 33));
        assert_eq!(game.player.top_sprite, Some(70));
        assert_eq!(render(&game), render_strips(&game));
    }

    #[test]
    fn goomba_animation_and_upside_down_defeat_redraw_match_strips() {
        let mut game = MarioGame::new(0, 0).unwrap();
        game.scene = Scene::Level;
        game.blocks.spawn(2, 72 * ONE, 60 * ONE).unwrap();
        for frame in 0..=8 {
            let count = game.blocks.begin_frame();
            game.blocks
                .update(&mut game.level, count, frame, 0, &mut game.player, 1)
                .unwrap();
        }
        assert!(game.blocks.actors.at(0).flip_x());
        let walking = render(&game);
        assert_eq!(walking, render_strips(&game));
        let enemy = game.blocks.actors.at(0);
        game.blocks.spawn(33, enemy.x, enemy.y).unwrap();
        let fireball = game.blocks.actors.newest_mut().unwrap();
        fireball.dx = 0;
        fireball.dy = 0;
        let count = game.blocks.begin_frame();
        game.blocks
            .update(&mut game.level, count, 9, 0, &mut game.player, 1)
            .unwrap();
        let enemy = game
            .blocks
            .actors
            .iter()
            .find(|actor| actor.id == 2)
            .unwrap();
        assert!(enemy.flip_y());
        assert_eq!(game.blocks.score, 100);
        let defeated = render(&game);
        assert_ne!(walking, defeated);
        assert_eq!(defeated, render_strips(&game));
    }

    #[test]
    fn player_goomba_combat_and_death_timing_match_original_lua() {
        check_player_combat(include_str!("data/combat_reference.csv"), 2, 24);
    }

    #[test]
    fn player_shell_and_plant_combat_match_original_lua() {
        check_player_combat(include_str!("data/shell_combat_reference.csv"), 3, 30);
    }

    #[test]
    fn culled_scale_half_at_list_front_reads_player_as_partner() {
        // Source g[1] is player. Lone group-1 scale at index 0 pairs with it.
        let mut game = MarioGame::new(0, 0).unwrap();
        game.scene = Scene::Level;
        game.level = Level::new();
        game.level.kind = 1;
        game.level.width_tiles = 480;
        game.camera = 12 * ONE;
        game.player = Player::new(72, 72);
        game.player.y = 130 * ONE;
        game.blocks.spawn(28, 120 * ONE, 104 * ONE).unwrap();
        let scale = game.blocks.actors.regular_mut(0).unwrap();
        scale.set_center_x(72 * ONE);
        scale.set_origin_y(56 * ONE);
        scale.set_xv(6);
        scale.set_group_index(1);
        game.step().unwrap();
        // Player below origin + 68 drops scale, as partner below would.
        assert_eq!(game.blocks.actors.at(0).gravity(), ONE);
    }

    #[test]
    fn platform_carry_jumps_and_departures_match_original_lua() {
        let mut reference = include_str!("data/platform_carry_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut cases = 0;
        let mut checkpoints = 0;
        while let Some(header) = reference.next() {
            let mut fields = header.split(',');
            assert_eq!(fields.next(), Some("C"));
            let id = fields.next().unwrap().parse::<u8>().unwrap();
            let hp = fields.next().unwrap().parse::<u8>().unwrap();
            let case = fields.next().unwrap().parse::<u8>().unwrap();
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.level = Level::new();
            game.level.kind = 1;
            game.level.width_tiles = 480;
            game.camera = 12 * ONE;
            game.player = Player::new(72, 72);
            game.player.hp = hp;
            game.player.y = if hp == 1 {
                145 * ONE / 2
            } else {
                137 * ONE / 2
            };
            game.blocks.quest = case == 3;
            game.blocks.spawn(id, 72 * ONE, 80 * ONE).unwrap();
            if id == 28 {
                let first = game.blocks.actors.regular_mut(0).unwrap();
                first.set_center_x(72 * ONE);
                first.set_origin_y(56 * ONE);
                first.set_xv(6);
                game.blocks.spawn(28, 120 * ONE, 104 * ONE).unwrap();
                let second = game.blocks.actors.regular_mut(1).unwrap();
                second.set_center_x(72 * ONE);
                second.set_origin_y(56 * ONE);
                second.set_xv(6);
                second.set_group_index(1);
            }
            for frame in 0..160 {
                let mut held = 0;
                if game.player.hp > 0 {
                    if case == 1 && ((if id == 30 { 0 } else { 12 })..24).contains(&frame) {
                        held = 16;
                    }
                    if case == 2 && (20..44).contains(&frame) {
                        held = 34;
                    }
                }
                game.set_buttons(held);
                let pressed = game.pressed;
                game.step().unwrap();
                let Some(line) = reference.peek() else { break };
                if !line.starts_with("F,") {
                    break;
                }
                let expected_frame = line.split(',').nth(1).unwrap().parse::<u32>().unwrap();
                if expected_frame != frame {
                    continue;
                }
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("F"));
                macro_rules! check {
                    ($fields:ident,$value:expr) => {
                        assert_eq!(
                            f64::from($value),
                            $fields.next().unwrap().parse::<f64>().unwrap(),
                            "id {id}, hp {hp}, case {case}, frame {frame}, {}",
                            stringify!($value)
                        );
                    };
                }
                macro_rules! fixed {
                    ($fields:ident,$value:expr) => {
                        let expected =
                            $fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                        assert!(
                            (f64::from($value) - expected).abs() <= f64::from(ONE) / 16.0,
                            "id {id}, hp {hp}, case {case}, frame {frame}, {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(fields, frame);
                check!(fields, held);
                check!(fields, pressed);
                check!(fields, game.player.hp);
                fixed!(fields, game.player.x);
                fixed!(fields, game.player.y);
                fixed!(fields, game.player.dx);
                fixed!(fields, game.player.dy);
                let mut sprite = heapless::String::<16>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "id {id}, hp {hp}, case {case}, frame {frame}"
                );
                check!(fields, game.player.height);
                check!(fields, u8::from(game.player.grounded));
                fixed!(fields, game.camera);
                check!(fields, game.timer);
                check!(fields, game.level_frame);
                let timer = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(game.blocks.transition_timer, timer.saturating_sub(1));
                let elapsed = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_elapsed,
                    elapsed + u16::from(timer > 1)
                );
                check!(fields, game.blocks.lives);
                check!(fields, u8::from(game.blocks.dead));
                check!(fields, u8::from(game.blocks.pit));
                check!(fields, game.blocks.actors.len() as u32);
                for actor in game.blocks.actors.iter() {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("A"));
                    check!(fields, actor.id);
                    fixed!(fields, actor.x);
                    fixed!(fields, actor.y);
                    fixed!(fields, actor.dx);
                    fixed!(fields, actor.dy);
                    let mut sprite = heapless::String::<16>::new();
                    for column in 0..if matches!(actor.id, 23..=29) {
                        actor.width().div_ceil(8)
                    } else {
                        1
                    } {
                        if column > 0 {
                            sprite.push(':').unwrap();
                        }
                        write!(sprite, "{}", actor.sprite).unwrap();
                    }
                    if let Some(second) = actor.second_sprite() {
                        write!(sprite, ":{second}").unwrap();
                    }
                    assert_eq!(sprite.as_str(), fields.next().unwrap());
                    check!(fields, actor.age);
                    check!(fields, actor.width());
                    assert!(fields.next().is_none());
                    if actor.id == 28 {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("R"));
                        fixed!(fields, actor.origin_y());
                        fixed!(fields, actor.rope_y());
                        check!(fields, actor.xv());
                        check!(fields, actor.group_index());
                        fixed!(fields, actor.gravity());
                        check!(fields, game.blocks.score);
                    }
                }
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    check!(fields, sound.id);
                    check!(fields, sound.channel);
                }
                for track in &game.blocks.tracks {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("M"));
                    check!(fields, *track);
                }
                if frame % 40 == 0 {
                    assert_eq!(render(&game), render_strips(&game));
                }
                checkpoints += 1;
            }
            cases += 1;
        }
        assert_eq!(cases, 64);
        assert_eq!(checkpoints, 1965);
    }

    #[test]
    fn swimming_bubbles_surface_and_whirlpools_match_original_lua() {
        let mut reference = include_str!("data/water_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut cases = 0;
        let mut checkpoints = 0;
        while let Some(header) = reference.next() {
            let mut fields = header.split(',');
            assert_eq!(fields.next(), Some("C"));
            let id = fields.next().unwrap().parse::<u8>().unwrap();
            let hp = fields.next().unwrap().parse::<u8>().unwrap();
            let case = fields.next().unwrap().parse::<u8>().unwrap();
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.level = Level::new();
            game.level.kind = id;
            game.map_number = id + 20;
            game.level.width_tiles = 480;
            game.camera = 12 * ONE;
            game.player = Player::new(72, 72);
            game.player.hp = hp;
            game.player.y = if case == 2 {
                8
            } else if case == 3 {
                72
            } else {
                40
            } * ONE;
            for column in 0..480 {
                game.level.set_tile(column, 12, Tile::new(2, 0));
            }
            if case == 3 {
                for column in 6..=20 {
                    game.level
                        .set_tile(column, 9, Tile::new(190 + (column % 6) as u8, 0));
                }
            }
            for frame in 0..240 {
                let mut held = 0;
                if case == 1 || case == 2 {
                    held = if frame < 120 { 2 } else { 1 };
                    if frame % 20 < 10 {
                        held |= 16;
                    }
                    if frame % 16 < 8 {
                        held |= 32;
                    }
                    if frame > 180 && frame < 210 {
                        held |= 8;
                    }
                }
                game.set_buttons(held);
                let pressed = game.pressed;
                game.step().unwrap();
                let Some(line) = reference.peek() else { break };
                if !line.starts_with("F,") {
                    break;
                }
                let expected_frame = line.split(',').nth(1).unwrap().parse::<u32>().unwrap();
                if expected_frame != frame {
                    continue;
                }
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("F"));
                macro_rules! check {
                    ($fields:ident,$value:expr) => {
                        assert_eq!(
                            f64::from($value),
                            $fields.next().unwrap().parse::<f64>().unwrap(),
                            "id {id}, hp {hp}, case {case}, frame {frame}, {}",
                            stringify!($value)
                        );
                    };
                }
                macro_rules! fixed {
                    ($fields:ident,$value:expr) => {
                        let expected =
                            $fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                        assert!(
                            (f64::from($value) - expected).abs() <= f64::from(ONE) / 16.0,
                            "id {id}, hp {hp}, case {case}, frame {frame}, {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(fields, frame);
                check!(fields, held);
                check!(fields, pressed);
                check!(fields, game.player.hp);
                fixed!(fields, game.player.x);
                fixed!(fields, game.player.y);
                fixed!(fields, game.player.dx);
                fixed!(fields, game.player.dy);
                let mut sprite = heapless::String::<16>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "id {id}, hp {hp}, case {case}, frame {frame}"
                );
                check!(fields, game.player.height);
                check!(fields, u8::from(game.player.grounded));
                fixed!(fields, game.camera);
                check!(fields, game.timer);
                check!(fields, game.level_frame);
                let timer = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(game.blocks.transition_timer, timer.saturating_sub(1));
                let elapsed = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_elapsed,
                    elapsed + u16::from(timer > 1)
                );
                check!(fields, game.blocks.lives);
                check!(fields, u8::from(game.blocks.dead));
                check!(fields, u8::from(game.blocks.pit));
                check!(fields, game.blocks.actors.len() as u32);
                let mut extra = reference.next().unwrap().split(',');
                assert_eq!(extra.next(), Some("R"));
                assert_eq!(
                    i32::from(game.player.age),
                    extra.next().unwrap().parse::<i32>().unwrap(),
                    "kind {id} hp {hp} case {case} frame {frame} age"
                );
                assert_eq!(
                    game.blocks.rng.lo,
                    extra.next().unwrap().parse::<u32>().unwrap()
                );
                assert_eq!(
                    game.blocks.rng.hi,
                    extra.next().unwrap().parse::<u32>().unwrap()
                );
                for actor in game.blocks.actors.iter() {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("A"));
                    check!(fields, actor.id);
                    fixed!(fields, actor.x);
                    fixed!(fields, actor.y);
                    fixed!(fields, actor.dx);
                    fixed!(fields, actor.dy);
                    let mut sprite = heapless::String::<16>::new();
                    for column in 0..if matches!(actor.id, 23..=29) {
                        actor.width().div_ceil(8)
                    } else {
                        1
                    } {
                        if column > 0 {
                            sprite.push(':').unwrap();
                        }
                        write!(sprite, "{}", actor.sprite).unwrap();
                    }
                    if let Some(second) = actor.second_sprite() {
                        write!(sprite, ":{second}").unwrap();
                    }
                    assert_eq!(sprite.as_str(), fields.next().unwrap());
                    check!(fields, actor.age);
                    check!(fields, actor.width());
                    assert!(fields.next().is_none());
                    if actor.id == 28 {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("R"));
                        fixed!(fields, actor.origin_y());
                        fixed!(fields, actor.rope_y());
                        check!(fields, actor.xv());
                        check!(fields, actor.group_index());
                        fixed!(fields, actor.gravity());
                        check!(fields, game.blocks.score);
                    }
                }
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    check!(fields, sound.id);
                    check!(fields, sound.channel);
                }
                for track in &game.blocks.tracks {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("M"));
                    check!(fields, *track);
                }
                if frame % 40 == 0 {
                    assert_eq!(render(&game), render_strips(&game));
                }
                checkpoints += 1;
            }
            cases += 1;
        }
        assert_eq!(cases, 36);
        assert_eq!(checkpoints, 8640);
    }

    #[test]
    fn pipe_destinations_and_entries_match_original_lua() {
        let mut reference = include_str!("data/pipe_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut cases = 0;
        let mut checkpoints = 0;
        while let Some(header) = reference.next() {
            let values: heapless::Vec<&str, 10> = header.split(',').collect();
            assert_eq!(values[0], "C");
            let case = values[1].parse::<u8>().unwrap();
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.selected_level = values[2].parse().unwrap();
            let route: [u16; 5] = core::array::from_fn(|index| values[index + 3].parse().unwrap());
            game.map_number = route[0] as u8;
            game.player.hp = values[8].parse().unwrap();
            game.player.height = if game.player.hp > 1 { 15 } else { 7 };
            game.player.sprite = if game.player.hp > 1 { 80 } else { 96 };
            game.player.top_sprite = (game.player.hp > 1).then_some(64);
            game.reload_level(false).unwrap();
            game.timer = 321 * 256 + 128;
            let entry = values[9].parse::<u8>().unwrap();
            match entry {
                0 | 5 => {
                    game.minus = entry == 5;
                    game.pipe_destination = Some(route);
                    game.pipe_timer = 81;
                    game.player.layer = 0;
                }
                1 => {
                    game.player.x = (i32::from(route[1]) * 8 + 6) * ONE;
                    game.player.y = if game.player.hp > 1 { 113 } else { 121 } * ONE / 2;
                    game.camera = game.player.x - 60 * ONE;
                }
                2 => {
                    game.player.x = (i32::from(route[1]) * 8 + 4) * ONE;
                    game.player.y = if game.player.hp > 1 { 177 } else { 185 } * ONE / 2;
                    game.camera = game.player.x - 60 * ONE;
                }
                3 => {
                    game.player.x = 24 * ONE;
                    game.player.y = 92 * ONE;
                    game.camera = 0;
                }
                4 => {
                    game.player.x = 1430 * ONE;
                    game.player.y = 137 * ONE / 2;
                    game.camera = game.player.x - 60 * ONE;
                }
                _ => panic!("Unexpected pipe case"),
            }
            for frame in 0..600 {
                let Some(line) = reference.peek() else { break };
                if !line.starts_with("F,") {
                    break;
                }
                game.level.spawn_points.clear();
                game.set_buttons(if entry == 1 || entry == 4 {
                    8
                } else if entry == 2 {
                    2
                } else {
                    0
                });
                game.step().unwrap();
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("F"));
                macro_rules! check {
                    ($value:expr) => {
                        assert_eq!(
                            f64::from($value),
                            fields.next().unwrap().parse::<f64>().unwrap(),
                            "case {case}, frame {frame}, {}",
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
                            "case {case}, frame {frame}, {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(frame);
                check!(game.map_number);
                check!(game.selected_level);
                check!(game.player.hp);
                fixed!(game.player.x);
                fixed!(game.player.y);
                fixed!(game.player.dx);
                fixed!(game.player.dy);
                let mut sprite = heapless::String::<16>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "case {case}, frame {frame}"
                );
                check!(game.player.height);
                check!(game.player.layer);
                check!(u8::from(game.player.grounded));
                fixed!(game.camera);
                check!(game.timer);
                check!(game.level_frame);
                let pipe_timer = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.pipe_timer,
                    pipe_timer.saturating_sub(1),
                    "case {case}, frame {frame}"
                );
                let transition = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_timer,
                    transition.saturating_sub(1),
                    "case {case}, frame {frame}"
                );
                let elapsed = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_elapsed,
                    elapsed + u16::from(pipe_timer > 1 || transition > 1),
                    "case {case}, frame {frame}"
                );
                check!(game.blocks.info_timer);
                let sound_timer = fields.next().unwrap().parse::<u8>().unwrap();
                assert_eq!(
                    game.blocks.sound_timer,
                    sound_timer.saturating_sub(1),
                    "case {case}, frame {frame}"
                );
                check!(u8::from(game.blocks.music_stop));
                check!(u8::from(game.minus));
                check!(u8::from(game.blocks.dead));
                check!(game.blocks.actors.len() as u32);
                assert!(fields.next().is_none());
                for sound in &game.blocks.sounds {
                    let expected = reference.next().unwrap();
                    let mut actual = heapless::String::<16>::new();
                    write!(actual, "S,{},{}", sound.id, sound.channel).unwrap();
                    assert_eq!(actual.as_str(), expected, "case {case}, frame {frame}");
                }
                for track in &game.blocks.tracks {
                    let expected = reference.next().unwrap();
                    let mut actual = heapless::String::<16>::new();
                    write!(actual, "M,{track}").unwrap();
                    assert_eq!(actual.as_str(), expected, "case {case}, frame {frame}");
                }
                checkpoints += 1;
            }
            cases += 1;
        }
        assert_eq!(cases, 108);
        assert_eq!(checkpoints, 5151);
    }

    #[test]
    fn live_world_spawns_updates_deaths_and_finish_match_original_lua() {
        let mut reference = include_str!("data/world_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..25 {
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            if case == 2 || case == 5 || case >= 8 {
                game.player.hp = 3;
                game.player.y = 91 * ONE;
            }
            if case >= 7 {
                game.selected_level = if case >= 15 {
                    4
                } else if case >= 11 {
                    3
                } else {
                    2
                };
                game.map_number = if case >= 15 {
                    4
                } else if case >= 11 {
                    3
                } else if case == 7 {
                    28
                } else {
                    2
                };
                game.reload_level(false).unwrap();
                game.timer = if case >= 15 { 400 } else { 300 } * 256;
            }

            if case >= 18 {
                game.selected_level = [6, 7, 17, 21, 24, 32, 32][usize::from(case - 18)];
                game.reload_level(true).unwrap();
                if case == 18 {
                    game.map_number = 6;
                    game.reload_level(false).unwrap();
                }
            }
            let starting_map = game.map_number;
            match case {
                3 => {
                    game.player.x = 1508 * ONE;
                    game.player.y = 24 * ONE;
                    game.camera = 1448 * ONE;
                }
                4 => {
                    game.player.x = 788 * ONE;
                    game.player.y = 60 * ONE;
                    game.camera = 728 * ONE;
                }
                5 => {
                    game.player.x = 1396 * ONE;
                    game.player.y = 60 * ONE;
                    game.camera = 1336 * ONE;
                }
                6 => {
                    game.player.x = 462 * ONE;
                    game.player.y = 121 * ONE / 2;
                    game.camera = 402 * ONE;
                }
                8 => {
                    game.player.x = 720 * ONE;
                    game.player.y = 80 * ONE;
                    game.camera = 660 * ONE;
                }
                9 => {
                    game.player.x = 1048 * ONE;
                    game.player.y = 32 * ONE;
                    game.camera = 988 * ONE;
                }
                10 => {
                    game.player.x = 1168 * ONE;
                    game.player.y = 32 * ONE;
                    game.camera = 1108 * ONE;
                }
                12 => {
                    game.player.x = 520 * ONE;
                    game.player.y = 16 * ONE;
                    game.camera = 460 * ONE;
                }
                13 => {
                    game.player.x = 368 * ONE;
                    game.player.y = 32 * ONE;
                    game.camera = 308 * ONE;
                }
                14 => {
                    game.player.x = 1120 * ONE;
                    game.player.y = 40 * ONE;
                    game.camera = 1060 * ONE;
                }
                16 | 17 | 23 | 24 => {
                    game.level.spawn_points.clear();
                    game.blocks.boss_dead = case == 17 || case == 24;
                    for column in 0..i32::from(game.level.width_tiles) {
                        if game.level.tile(column, 7).sprite() == 31 {
                            game.player.x = column * 8 * ONE - ONE;
                            game.player.y = 57 * ONE;
                            game.camera = (column * 8 - 112) * ONE;
                        }
                    }
                }
                _ => {}
            }
            let mut seen_room = false;
            for frame in 0..2800 {
                let mut held = 0;
                if game.player.hp > 0 {
                    held = if case == 0 || case == 16 || case == 17 || case >= 23 {
                        2
                    } else {
                        34
                    };
                    if ([1, 2, 4, 5].contains(&case)
                        || (7..16).contains(&case)
                        || (18..23).contains(&case))
                        && frame % 90 < 24
                    {
                        held |= 16;
                    }
                    if case == 3 && (110..136).contains(&frame) {
                        held |= 16;
                    }
                }
                if case == 6 {
                    if game.map_number == 29 {
                        seen_room = true;
                        held = 2;
                    } else {
                        held = 8;
                    }
                }
                if case == 7 && game.map_number == 28 {
                    held = 0;
                }
                if case >= 23 && frame == 1000 {
                    held |= 16;
                }
                game.set_buttons(held);
                let pressed = game.pressed;
                game.step().unwrap();
                let Some(line) = reference.peek() else {
                    break;
                };
                let header: heapless::Vec<&str, 40> = line.split(',').collect();
                if header[1].parse::<u8>().unwrap() != case
                    || header[2].parse::<u32>().unwrap() != frame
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
                            "case {case}, frame {frame}, {}",
                            stringify!($value)
                        );
                    };
                }
                macro_rules! fixed {
                    ($fields:ident, $value:expr) => {
                        let expected =
                            $fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                        assert!(
                            (f64::from($value) - expected).abs() <= f64::from(ONE) / 16.0,
                            "case {case}, frame {frame}, {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(fields, case);
                check!(fields, frame);
                check!(fields, held);
                check!(fields, pressed);
                check!(fields, game.map_number);
                check!(fields, game.selected_level);
                check!(fields, game.player.hp);
                fixed!(fields, game.player.x);
                fixed!(fields, game.player.y);
                fixed!(fields, game.player.dx);
                fixed!(fields, game.player.dy);
                let mut sprite = heapless::String::<16>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "case {case}, frame {frame}"
                );
                check!(fields, game.player.height);
                check!(fields, u8::from(game.player.grounded));
                check!(fields, u8::from(game.player.flip_x));
                fixed!(fields, game.camera);
                check!(fields, game.timer);
                check!(fields, game.level_frame);
                let transition = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_timer,
                    transition.saturating_sub(1),
                    "case {case}, frame {frame}"
                );
                let elapsed = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_elapsed,
                    elapsed + u16::from(transition > 1 || game.pipe_timer > 0)
                );
                check!(fields, game.blocks.info_timer);
                check!(fields, game.visible_powerup_timer);
                check!(fields, game.visible_star_timer);
                let fire = fields.next().unwrap().parse::<u8>().unwrap();
                assert_eq!(game.blocks.fire_timer, fire.saturating_sub(1));
                let hurt = fields.next().unwrap().parse::<u8>().unwrap();
                assert_eq!(game.blocks.sound_timer, hurt.saturating_sub(1));
                check!(fields, game.blocks.fireworks_time);
                check!(fields, game.blocks.flag_score);
                check!(fields, game.blocks.score);
                check!(fields, game.blocks.coins);
                check!(fields, game.blocks.lives);
                check!(fields, game.blocks.actors.len() as u32);
                check!(fields, u8::from(game.blocks.hit_pole));
                check!(fields, u8::from(game.blocks.dead));
                check!(fields, u8::from(game.blocks.pit));
                check!(fields, u8::from(game.scene == Scene::Title));
                check!(fields, u8::from(game.blocks.music_stop));
                check!(fields, game.blocks.stomp_chain);
                assert!(fields.next().is_none());
                if case == 16 || case == 17 || case >= 23 {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("B"));
                    check!(fields, u8::from(game.blocks.hit_axe));
                    let mut hash = 0u32;
                    for row in 7..=9 {
                        for column in 0..i32::from(game.level.width_tiles) {
                            hash = hash
                                .wrapping_mul(31)
                                .wrapping_add(u32::from(game.level.tile(column, row).sprite()));
                        }
                    }
                    check!(fields, hash);
                }
                for actor in game.blocks.actors.iter() {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("A"));
                    check!(fields, actor.id);
                    fixed!(fields, actor.x);
                    fixed!(fields, actor.y);
                    fixed!(fields, actor.dx);
                    fixed!(fields, actor.dy);
                    let mut sprite = heapless::String::<16>::new();
                    write!(sprite, "{}", actor.sprite).unwrap();
                    if matches!(actor.id, 23..=29) {
                        for _ in 1..actor.width().div_ceil(8) {
                            write!(sprite, ":{}", actor.sprite).unwrap();
                        }
                    } else if let Some(second) = actor.second_sprite() {
                        write!(sprite, ":{second}").unwrap();
                    }
                    if let Some([left, right]) = actor.upper_sprites() {
                        write!(sprite, ":{left}:{right}").unwrap();
                    }
                    assert_eq!(
                        sprite.as_str(),
                        fields.next().unwrap(),
                        "case {case}, frame {frame}, actor {}",
                        actor.id
                    );
                    check!(fields, actor.countdown());
                    check!(fields, actor.age);
                    assert_eq!(
                        f64::from(actor.flags()) / 8.0,
                        fields.next().unwrap().parse::<f64>().unwrap()
                    );
                    assert!(fields.next().is_none());
                }
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    check!(fields, sound.id);
                    check!(fields, sound.channel);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                for track in &game.blocks.tracks {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("M"));
                    check!(fields, *track);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("M,")));
                for command in &game.blocks.audio_commands {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("E"));
                    match *command {
                        super::super::audio::Command::Track { id, hurried } => {
                            assert_eq!(fields.next(), Some("T"));
                            check!(fields, id);
                            check!(fields, u8::from(hurried));
                        }
                        super::super::audio::Command::Sound { id, slot } => {
                            assert_eq!(fields.next(), Some("S"));
                            check!(fields, id);
                            check!(fields, slot);
                        }
                        super::super::audio::Command::StopMusic => {
                            assert_eq!(fields.next(), Some("X"));
                        }
                    }
                    assert!(fields.next().is_none());
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("E,")));
                if frame % 400 == 0 || game.scene == Scene::Title {
                    assert_eq!(render(&game), render_strips(&game));
                }
                checkpoints += 1;
                if game.scene == Scene::Title
                    || (case < 6 && game.map_number != 1)
                    || (case == 6 && seen_room && game.map_number == 1)
                    || ((7..10).contains(&case) && game.map_number == 1)
                    || (case == 10 && game.map_number == 3)
                    || ((11..15).contains(&case) && game.map_number != 3)
                    || ((15..=17).contains(&case) && game.map_number != 4)
                    || (case >= 18 && game.map_number != starting_map)
                {
                    break;
                }
            }
        }
        assert_eq!(checkpoints, 31415);
        assert!(reference.next().is_none());
    }

    #[test]
    fn flagpole_bonus_fireworks_and_next_world_match_original_lua() {
        let mut reference = include_str!("data/finish_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..12 {
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.camera = 1524 * ONE;
            game.player.x = 1584 * ONE;
            game.player.y = [
                16 * ONE,
                24 * ONE,
                32 * ONE,
                48 * ONE,
                60 * ONE,
                74 * ONE,
                82 * ONE,
                49 * ONE / 2,
                49 * ONE / 2 - 1,
                49 * ONE / 2 + 1,
                60 * ONE,
                60 * ONE,
            ][case];
            game.player.hp = if case == 10 {
                2
            } else if case == 11 {
                3
            } else {
                1
            };
            game.timer = [
                400 * 256,
                401 * 256,
                403 * 256,
                406 * 256,
                400 * 256 + 128,
                403 * 256 + 128,
                406 * 256 + 128,
                100 * 256,
                93 * 256 + 192,
                384,
                406 * 256,
                406 * 256,
            ][case];
            game.blocks.spawn(46, 1586 * ONE, 8 * ONE).unwrap();
            game.blocks.spawn(47, 1636 * ONE, 56 * ONE).unwrap();
            game.blocks.spawn(43, 1600 * ONE, 80 * ONE).unwrap();
            for frame in 0..2000 {
                game.step().unwrap();
                let Some(line) = reference.peek() else {
                    break;
                };
                let header: heapless::Vec<&str, 26> = line.split(',').collect();
                if header[1].parse::<usize>().unwrap() != case
                    || header[2].parse::<u32>().unwrap() != frame
                {
                    continue;
                }
                let line = reference.next().unwrap();
                let mut fields = line.split(',');
                assert_eq!(fields.next(), Some("F"));
                assert_eq!(case, fields.next().unwrap().parse::<usize>().unwrap());
                assert_eq!(frame, fields.next().unwrap().parse::<u32>().unwrap());
                macro_rules! check {
                    ($value:expr, $fields:ident) => {
                        assert_eq!(
                            f64::from($value),
                            $fields.next().unwrap().parse::<f64>().unwrap(),
                            "case {case}, frame {frame}, {}",
                            stringify!($value)
                        );
                    };
                }
                macro_rules! fixed {
                    ($value:expr, $fields:ident) => {
                        let expected =
                            $fields.next().unwrap().parse::<f64>().unwrap() * f64::from(ONE);
                        assert!(
                            (f64::from($value) - expected).abs() <= f64::from(ONE) / 16.0,
                            "case {case}, frame {frame}, {}: {} vs {expected}",
                            stringify!($value),
                            $value
                        );
                    };
                }
                check!(game.map_number, fields);
                check!(game.selected_level, fields);
                check!(game.player.hp, fields);
                fixed!(game.player.x, fields);
                fixed!(game.player.y, fields);
                fixed!(game.player.dx, fields);
                fixed!(game.player.dy, fields);
                let mut sprite = heapless::String::<16>::new();
                write!(sprite, "{}", game.player.sprite).unwrap();
                if let Some(top) = game.player.top_sprite {
                    write!(sprite, ":{top}").unwrap();
                }
                assert_eq!(
                    sprite.as_str(),
                    fields.next().unwrap(),
                    "case {case}, frame {frame}"
                );
                check!(game.player.height, fields);
                check!(u8::from(game.player.grounded), fields);
                check!(u8::from(game.player.flip_x), fields);
                fixed!(game.camera, fields);
                check!(game.timer, fields);
                check!(game.level_frame, fields);
                let transition = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(game.blocks.transition_timer, transition.saturating_sub(1));
                let elapsed = fields.next().unwrap().parse::<u16>().unwrap();
                assert_eq!(
                    game.blocks.transition_elapsed,
                    elapsed + u16::from(transition > 1)
                );
                check!(game.blocks.info_timer, fields);
                check!(game.blocks.fireworks_time, fields);
                check!(game.blocks.flag_score, fields);
                check!(game.blocks.score, fields);
                check!(game.blocks.actors.len() as u32, fields);
                check!(u8::from(game.blocks.hit_pole), fields);
                check!(u8::from(game.blocks.music_stop), fields);
                assert!(fields.next().is_none());
                for actor in game.blocks.actors.iter() {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("A"));
                    check!(actor.id, fields);
                    fixed!(actor.x, fields);
                    fixed!(actor.y, fields);
                    fixed!(actor.dx, fields);
                    fixed!(actor.dy, fields);
                    let mut sprite = heapless::String::<16>::new();
                    write!(sprite, "{}", actor.sprite).unwrap();
                    if let Some(second) = actor.second_sprite() {
                        write!(sprite, ":{second}").unwrap();
                    }
                    assert_eq!(
                        sprite.as_str(),
                        fields.next().unwrap(),
                        "case {case}, frame {frame}, actor {}",
                        actor.id
                    );
                    check!(actor.countdown(), fields);
                    check!(actor.age, fields);
                    assert_eq!(
                        f64::from(actor.flags()) / 8.0,
                        fields.next().unwrap().parse::<f64>().unwrap()
                    );
                    assert!(fields.next().is_none());
                }
                for sound in &game.blocks.sounds {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("S"));
                    check!(sound.id, fields);
                    check!(sound.channel, fields);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                for track in &game.blocks.tracks {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("M"));
                    check!(*track, fields);
                }
                assert!(!reference.peek().is_some_and(|line| line.starts_with("M,")));
                if [0, 80, 110, 400].contains(&frame) || game.map_number == 28 {
                    assert_eq!(render(&game), render_strips(&game));
                }
                checkpoints += 1;
                if frame > 0 && !game.blocks.hit_pole {
                    break;
                }
            }
            assert_eq!(game.map_number, 28);
            assert_eq!(game.selected_level, 2);
        }
        assert_eq!(checkpoints, 4151);
        assert!(reference.next().is_none());
    }

    #[test]
    fn firebar_damage_and_star_protection_match_original_lua() {
        check_player_combat(include_str!("data/firebar_combat_reference.csv"), 35, 30);
    }

    #[test]
    fn koopa_variant_combat_matches_original_lua() {
        for (id, source) in [
            (4, include_str!("data/koopa_combat_4_reference.csv")),
            (5, include_str!("data/koopa_combat_5_reference.csv")),
            (6, include_str!("data/koopa_combat_6_reference.csv")),
            (7, include_str!("data/koopa_combat_7_reference.csv")),
            (8, include_str!("data/koopa_combat_8_reference.csv")),
        ] {
            check_player_combat(source, id, 30);
        }
    }

    fn check_player_combat(source: &str, enemy_id: u8, cases: u8) {
        let mut reference = source
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..cases {
            let mut game = MarioGame::new(0, 0).unwrap();
            game.scene = Scene::Level;
            game.camera = 12 * ONE;
            game.level = Level::new();
            game.level.kind = 1;
            game.level.width_tiles = 480;
            if case != 12 && case != 13 {
                for column in 0..480 {
                    game.level
                        .set_tile(column, 12, super::super::level::Tile::new(2, 0));
                }
            }
            let hp = if [3, 15, 16, 19].contains(&case) {
                2
            } else if case == 4 || case == 9 {
                3
            } else {
                1
            };
            game.player = Player::new(72, 92);
            game.player.hp = hp;
            game.player.y = if hp > 1 { 88 * ONE } else { 185 * ONE / 2 };
            game.blocks.lives = if case == 11 { 1 } else { 3 };
            game.blocks.star_timer = if case == 6 { 20 } else { 0 };
            game.blocks.stomp_chain = if case == 7 { 10 } else { 0 };
            game.timer = if case == 13 { 0 } else { 400 * 256 };
            if case == 12 {
                game.player.y = 151 * ONE;
            } else if case == 13 {
                game.player.y = 80 * ONE;
            } else {
                game.blocks
                    .spawn(enemy_id, 72 * ONE, 185 * ONE / 2)
                    .unwrap();
                game.blocks.actors.regular_mut(0).unwrap().age = if case == 5 { 0 } else { 3 };
                match case {
                    0 | 7 => {
                        game.player.y = 87 * ONE;
                        game.player.dy = ONE;
                    }
                    1 => {
                        game.player.y = 87 * ONE;
                        game.player.dy = -ONE;
                    }
                    2 => {
                        game.player.y = 175 * ONE / 2;
                        game.player.dy = ONE;
                    }
                    8 => {
                        game.blocks.actors.regular_mut(0).unwrap().x = 291 * ONE / 4;
                        game.player.y = 87 * ONE;
                        game.player.dy = ONE;
                    }
                    9 => {
                        game.blocks.spawn(19, 72 * ONE, 88 * ONE).unwrap();
                        let a = game.blocks.actors.newest_mut().unwrap();
                        a.set_flags(128 << 3);
                        a.set_countdown(-1);
                        a.set_gravity(0);
                        a.dy = 0;
                    }
                    10 => {
                        game.blocks.actors.clear();
                        game.blocks.spawn(20, 72 * ONE, 185 * ONE / 2).unwrap();
                        let a = game.blocks.actors.newest_mut().unwrap();
                        a.set_flags(128 << 3);
                        a.set_countdown(-1);
                        a.set_gravity(0);
                        a.dy = 0;
                        game.blocks
                            .spawn(enemy_id, 72 * ONE, 185 * ONE / 2)
                            .unwrap();
                        game.blocks.actors.newest_mut().unwrap().age = 3;
                    }
                    14 => {
                        game.player.hit_timer = 1;
                    }
                    15 | 16 => {
                        game.player.crouch = true;
                        game.player.y = 185 * ONE / 2;
                        if case == 16 {
                            game.player.hit_timer = 1;
                        }
                    }
                    17 => {
                        game.blocks.actors.regular_mut(0).unwrap().x = 157 * ONE / 2;
                    }
                    18 => {
                        game.blocks.actors.regular_mut(0).unwrap().x = 157 * ONE / 2 - 1;
                    }
                    19 => {
                        game.blocks.actors.regular_mut(0).unwrap().age = 2;
                    }
                    20 | 22 => {
                        if case == 22 {
                            game.player.y = 87 * ONE;
                            game.player.dy = ONE;
                        }
                        game.blocks
                            .spawn(enemy_id, 72 * ONE, 185 * ONE / 2)
                            .unwrap();
                        game.blocks.actors.newest_mut().unwrap().age = 3;
                    }
                    21 => {
                        game.blocks.actors.clear();
                        game.blocks.spawn(19, 72 * ONE, 185 * ONE / 2).unwrap();
                        let a = game.blocks.actors.newest_mut().unwrap();
                        a.set_flags(128 << 3);
                        a.set_countdown(-1);
                        a.set_gravity(0);
                        a.dy = 0;
                        game.blocks
                            .spawn(enemy_id, 72 * ONE, 185 * ONE / 2)
                            .unwrap();
                        game.blocks.actors.newest_mut().unwrap().age = 3;
                    }
                    23 => {
                        game.player.dy = -ONE;
                    }
                    24..=27 => {
                        game.blocks.actors.regular_mut(0).unwrap().dx =
                            if case < 26 { 0 } else { 2 * ONE };
                        if case % 2 == 1 {
                            game.player.y = 87 * ONE;
                            game.player.dy = ONE;
                        }
                    }
                    28 | 29 => {
                        game.blocks.actors.clear();
                        game.blocks.spawn(12, 72 * ONE, 185 * ONE / 2).unwrap();
                        game.blocks.actors.regular_mut(0).unwrap().age = 3;
                        game.selected_level = 2;
                        if case == 29 {
                            game.blocks.star_timer = 20;
                        }
                    }
                    _ => {}
                }
            }
            if !(24..=27).contains(&case) {
                for actor in game.blocks.actors.regular_iter_mut() {
                    if actor.id == enemy_id {
                        actor.dx = -ONE / 4;
                    }
                }
            }
            for frame in 0..350 {
                game.held = if case == 15 || case == 16 {
                    8
                } else if case == 9 || case == 23 {
                    32
                } else {
                    0
                };
                game.pressed = if frame == 0 { game.held } else { 0 };
                if [3, 4, 15, 19].contains(&case) && frame >= 60 {
                    for a in game.blocks.actors.regular_iter_mut() {
                        if a.id == enemy_id {
                            a.x = game.player.x;
                            a.y = 185 * ONE / 2;
                        }
                    }
                }
                game.step().unwrap();
                if frame < 12
                    || [
                        17, 33, 47, 48, 59, 60, 61, 62, 63, 90, 118, 119, 120, 121, 150, 248, 249,
                        250, 251, 349,
                    ]
                    .contains(&frame)
                {
                    let line = reference.next().unwrap();
                    let mut fields = line.split(',');
                    assert_eq!(fields.next(), Some("F"));
                    assert_eq!(case, fields.next().unwrap().parse::<u8>().unwrap());
                    assert_eq!(frame, fields.next().unwrap().parse::<u32>().unwrap());
                    assert_eq!(
                        game.player.hp,
                        fields.next().unwrap().parse::<u8>().unwrap(),
                        "case {case}, frame {frame}"
                    );
                    for actual in [game.player.x, game.player.y, game.player.dx, game.player.dy] {
                        let expected = (fields.next().unwrap().parse::<f64>().unwrap()
                            * f64::from(ONE)) as i32;
                        assert!(
                            (actual - expected).abs() <= ONE / 16,
                            "case {case}, frame {frame}: {actual} vs {expected}"
                        );
                    }
                    assert_eq!(
                        game.player.height,
                        fields.next().unwrap().parse::<u8>().unwrap()
                    );
                    assert_eq!(game.player.crouch, fields.next() == Some("1"));
                    let mut sprite = heapless::String::<16>::new();
                    write!(sprite, "{}", game.player.sprite).unwrap();
                    if let Some(top) = game.player.top_sprite {
                        write!(sprite, ":{top}").unwrap();
                    }
                    assert_eq!(
                        sprite.as_str(),
                        fields.next().unwrap(),
                        "case {case}, frame {frame}"
                    );
                    assert_eq!(
                        game.player.hit_timer,
                        fields.next().unwrap().parse::<u8>().unwrap()
                    );
                    assert_eq!(
                        game.blocks.stomp_chain,
                        fields.next().unwrap().parse::<u16>().unwrap()
                    );
                    assert_eq!(
                        game.visible_powerup_timer,
                        fields.next().unwrap().parse::<u8>().unwrap()
                    );
                    assert_eq!(
                        game.visible_star_timer,
                        fields.next().unwrap().parse::<u16>().unwrap()
                    );
                    let transition = fields.next().unwrap().parse::<u16>().unwrap();
                    assert_eq!(game.blocks.transition_timer, transition.saturating_sub(1));
                    assert_eq!(
                        game.blocks.info_timer,
                        fields.next().unwrap().parse::<u16>().unwrap()
                    );
                    assert_eq!(
                        game.blocks.sound_timer,
                        fields
                            .next()
                            .unwrap()
                            .parse::<u8>()
                            .unwrap()
                            .saturating_sub(1)
                    );
                    assert_eq!(game.blocks.dead, fields.next() == Some("1"));
                    assert_eq!(game.blocks.pit, fields.next() == Some("1"));
                    assert_eq!(
                        f64::from(game.timer),
                        fields.next().unwrap().parse::<f64>().unwrap()
                    );
                    assert_eq!(
                        game.level_frame,
                        fields.next().unwrap().parse::<u32>().unwrap()
                    );
                    assert_eq!(
                        game.blocks.score,
                        fields.next().unwrap().parse::<u32>().unwrap()
                    );
                    assert_eq!(
                        game.blocks.lives,
                        fields.next().unwrap().parse::<i16>().unwrap()
                    );
                    assert_eq!(
                        game.blocks.actors.len(),
                        fields.next().unwrap().parse::<usize>().unwrap(),
                        "case {case}, frame {frame}"
                    );
                    if transition > 0 && transition <= game.blocks.info_timer {
                        assert_eq!(
                            game.visible_scene,
                            Scene::Intro {
                                remaining: transition
                            }
                        );
                    }
                    for a in game.blocks.actors.iter() {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("A"));
                        assert_eq!(a.id, fields.next().unwrap().parse::<u8>().unwrap());
                        for actual in [a.x, a.y, a.dx, a.dy] {
                            let expected = (fields.next().unwrap().parse::<f64>().unwrap()
                                * f64::from(ONE)) as i32;
                            assert!(
                                (actual - expected).abs() <= ONE / 16,
                                "case {case}, frame {frame}, actor {}: {actual} vs {expected}",
                                a.id
                            );
                        }
                        let mut sprite = heapless::String::<16>::new();
                        write!(sprite, "{}", a.sprite).unwrap();
                        if let Some(second) = a.second_sprite() {
                            write!(sprite, ":{second}").unwrap();
                        }
                        assert_eq!(sprite.as_str(), fields.next().unwrap());
                        assert_eq!(
                            a.countdown(),
                            fields.next().unwrap().parse::<i16>().unwrap()
                        );
                        assert_eq!(
                            f64::from(a.age),
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                        assert_eq!(
                            f64::from(a.flags()) / 8.0,
                            fields.next().unwrap().parse::<f64>().unwrap()
                        );
                    }
                    for s in &game.blocks.sounds {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("S"));
                        assert_eq!(s.id, fields.next().unwrap().parse::<u8>().unwrap());
                        assert_eq!(s.channel, fields.next().unwrap().parse::<u8>().unwrap());
                    }
                    assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                    for track in &game.blocks.tracks {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("M"));
                        assert_eq!(*track, fields.next().unwrap().parse::<u8>().unwrap());
                    }
                    assert!(!reference.peek().is_some_and(|line| line.starts_with("M,")));
                    if case == 3 && [0, 60, 61].contains(&frame)
                        || case == 11 && [0, 249, 250].contains(&frame)
                    {
                        assert_eq!(render(&game), render_strips(&game));
                    }
                    checkpoints += 1;
                }
            }
        }
        assert_eq!(checkpoints, usize::from(cases) * 32);
        assert!(reference.next().is_none());
    }

    #[test]
    fn death_reload_positions_and_resets_match_original_lua() {
        let mut reference = include_str!("data/reload_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        for case in 0..140 {
            let mut game = MarioGame::new(0, 50000).unwrap();
            game.scene = Scene::Level;
            game.map_number = if case < 114 {
                case / 3 + 1
            } else if case == 139 {
                5
            } else {
                1
            };
            game.selected_level = if case < 114 {
                1
            } else if case < 139 {
                case - 112
            } else {
                5
            };
            let x = if case < 114 {
                i32::from(data::CHECKPOINTS[usize::from(game.map_number - 1)]) * ONE
                    + i32::from(case % 3)
                    - 1
            } else if case < 139 {
                24 * ONE
            } else {
                900 * ONE
            };
            game.player.kill(&mut game.blocks).unwrap();
            game.player.x = x;
            game.player.y = 500 * ONE;
            game.player.sprite = 117;
            game.player.grounded = false;
            game.player.hit_timer = 7;
            game.player.flip_x = true;
            game.player.crouch = true;
            game.blocks.lives = if case == 139 { 0 } else { 2 };
            game.blocks.transition_timer = 1;
            game.blocks.coins = 99;
            game.blocks.score = 12345;
            game.blocks.powerup_timer = 20;
            game.blocks.star_timer = 30;
            game.blocks.fire_timer = 8;
            game.blocks.sound_timer = 19;
            game.blocks.stomp_chain = 7;
            game.level_frame = 99;
            game.blocks.spawn(2, 72 * ONE, 92 * ONE).unwrap();
            game.blocks.spawn(43, 72 * ONE, 92 * ONE).unwrap();
            game.blocks.begin_frame();
            game.reload_level(false).unwrap();
            let mut fields = reference.next().unwrap().split(',');
            assert_eq!(fields.next(), Some("F"));
            macro_rules! check {
                ($actual:expr) => {
                    assert_eq!(
                        f64::from($actual),
                        fields.next().unwrap().parse::<f64>().unwrap(),
                        "case {case}"
                    )
                };
            }
            macro_rules! fixed {
                ($actual:expr) => {
                    check!($actual / ONE)
                };
            }
            check!(case);
            let original = fields.next().unwrap().parse::<f64>().unwrap();
            assert_eq!(f64::from(x) / f64::from(ONE), original);
            check!(game.map_number);
            check!(game.selected_level);
            fixed!(game.player.x);
            fixed!(game.player.y);
            check!(game.player.hp);
            fixed!(game.player.dx);
            fixed!(game.player.dy);
            check!(game.player.sprite);
            check!(game.player.height);
            check!(u8::from(game.player.grounded));
            check!(game.player.hit_timer);
            check!(u8::from(game.player.crouch));
            check!(u8::from(game.player.flip_x));
            fixed!(game.camera);
            check!(game.timer);
            check!(game.level_frame);
            check!(game.blocks.powerup_timer);
            check!(game.blocks.star_timer);
            check!(game.blocks.fire_timer);
            check!(0u8); // Source global falltimer resets; exercised on next movement frame.
            check!(game.blocks.info_timer);
            check!(game.blocks.sound_timer);
            check!(u8::from(game.blocks.dead));
            check!(u8::from(game.blocks.pit));
            check!(game.blocks.lives);
            check!(game.blocks.coins);
            check!(game.blocks.score);
            check!(game.blocks.stomp_chain);
            check!(game.blocks.actors.len() as u32);
            check!(u8::from(game.blocks.music_stop));
            assert!(fields.next().is_none());
            assert_eq!(game.top_score, 50000);
            assert_eq!(
                game.scene,
                if case == 139 {
                    Scene::Title
                } else {
                    Scene::Level
                }
            );
            assert_eq!(
                game.blocks.transition_timer,
                if case == 139 { 0 } else { 1 }
            );
            for s in &game.blocks.sounds {
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("S"));
                assert_eq!(s.id, fields.next().unwrap().parse::<u8>().unwrap());
                assert_eq!(s.channel, fields.next().unwrap().parse::<u8>().unwrap());
            }
            assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
            for t in &game.blocks.tracks {
                let mut fields = reference.next().unwrap().split(',');
                assert_eq!(fields.next(), Some("M"));
                assert_eq!(*t, fields.next().unwrap().parse::<u8>().unwrap());
            }
            assert!(!reference.peek().is_some_and(|line| line.starts_with("M,")));
        }
        assert!(reference.next().is_none());
    }

    #[test]
    fn full_death_reload_and_restart_cycles_match_original_lua() {
        let mut reference = include_str!("data/death_cycle_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .peekable();
        let mut checkpoints = 0;
        for case in 0..5 {
            let mut game = MarioGame::new(0, 50000).unwrap();
            game.scene = Scene::Level;
            game.map_number = if case == 2 {
                5
            } else if case == 4 {
                27
            } else {
                1
            };
            game.selected_level = if case == 2 { 5 } else { 1 };
            game.level.load(game.map_number).unwrap();
            // Oracle scripts actors and omits spawn_entities.
            game.level.spawn_points.clear();
            game.level
                .set_tile(16, 8, super::super::level::Tile::default());
            game.player = Player::new(24, 92);
            if case == 1 {
                game.player.x = 664 * ONE;
                game.camera = 604 * ONE;
            }
            game.player.grounded = false;
            game.blocks.lives = if case == 2 {
                1
            } else if case == 3 {
                0
            } else {
                3
            };
            game.blocks.score = 12345;
            game.blocks.coins = 99;
            game.player.kill(&mut game.blocks).unwrap();
            game.blocks
                .spawn(43, game.player.x + 3 * ONE, 85 * ONE)
                .unwrap();
            let last = if case == 2 || case == 3 {
                599
            } else if case == 4 {
                399
            } else {
                419
            };
            for frame in 0..=last {
                game.held = if case < 2 && frame >= 400 { 18 } else { 0 };
                game.pressed = if case < 2 && frame == 400 { 16 } else { 0 };
                game.step().unwrap();
                if frame < 2
                    || [
                        248, 249, 250, 251, 348, 349, 398, 399, 400, 401, 405, 419, 598, 599,
                    ]
                    .contains(&frame)
                {
                    let mut fields = reference.next().unwrap().split(',');
                    assert_eq!(fields.next(), Some("F"));
                    macro_rules! check {
                        ($actual:expr) => {
                            assert_eq!(
                                f64::from($actual),
                                fields.next().unwrap().parse::<f64>().unwrap(),
                                "case {case}, frame {frame}"
                            )
                        };
                    }
                    check!(case);
                    check!(frame);
                    check!(game.map_number);
                    check!(game.selected_level);
                    check!(game.player.hp);
                    for actual in [game.player.x, game.player.y, game.player.dx, game.player.dy] {
                        let expected = (fields.next().unwrap().parse::<f64>().unwrap()
                            * f64::from(ONE)) as i32;
                        assert!(
                            (actual - expected).abs() <= ONE / 16,
                            "case {case}, frame {frame}: {actual} vs {expected}"
                        );
                    }
                    check!(game.player.sprite);
                    check!(game.player.height);
                    check!(u8::from(game.player.grounded));
                    check!(game.player.hit_timer);
                    check!(game.camera / ONE);
                    check!(game.timer);
                    check!(game.level_frame);
                    let transition = fields.next().unwrap().parse::<u16>().unwrap();
                    assert_eq!(game.blocks.transition_timer, transition.saturating_sub(1));
                    check!(game.blocks.info_timer);
                    check!(game.blocks.lives);
                    check!(game.blocks.coins);
                    check!(game.blocks.score);
                    check!(u8::from(game.blocks.dead));
                    check!(u8::from(game.blocks.pit));
                    check!(game.blocks.actors.len() as u32);
                    check!(match game.visible_scene {
                        Scene::Level => 0u8,
                        Scene::Intro { .. } => 1,
                        Scene::Title => 2,
                    });
                    check!(u8::from(game.blocks.music_stop));
                    let tile = game.level.tile(16, 8);
                    assert_eq!(
                        f64::from(tile.sprite()) + f64::from(tile.block_kind()) / 16.0,
                        fields.next().unwrap().parse::<f64>().unwrap()
                    );
                    assert!(fields.next().is_none());
                    for s in &game.blocks.sounds {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("S"));
                        assert_eq!(s.id, fields.next().unwrap().parse::<u8>().unwrap());
                        assert_eq!(s.channel, fields.next().unwrap().parse::<u8>().unwrap());
                    }
                    assert!(!reference.peek().is_some_and(|line| line.starts_with("S,")));
                    for t in &game.blocks.tracks {
                        let mut fields = reference.next().unwrap().split(',');
                        assert_eq!(fields.next(), Some("M"));
                        assert_eq!(*t, fields.next().unwrap().parse::<u8>().unwrap());
                    }
                    assert!(!reference.peek().is_some_and(|line| line.starts_with("M,")));
                    if [398, 399, 599].contains(&frame) {
                        assert_eq!(render(&game), render_strips(&game));
                    }
                    assert_eq!(game.top_score, 50000);
                    checkpoints += 1;
                }
            }
            if case == 2 || case == 3 {
                assert!(game.blocks.music_stop);
                game.step().unwrap();
                assert!(!game.blocks.music_stop);
            }
        }
        assert_eq!(checkpoints, 70);
        assert!(reference.next().is_none());
    }
}
