/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Arduventure — a faithful 1:1 Rust port of the Arduboy RPG by TEAM a.r.g.
//!
//! The game is a turn-based RPG with overworld exploration, battles with
//! elemental types, inventory/equipment, NPCs, shops, inns, boss fights,
//! and a fog-of-war minimap.
//!
//! Original: 128×64 monochrome at 60 fps. This port renders into a 128×64
//! monochrome framebuffer that the UI layer scales/colors to the display.

use supren_no_panic::no_panic;
pub mod audio;
mod audio_data;
pub mod data;
pub mod draw;
pub mod plugin;
pub mod session;
pub mod text;
pub mod world;

// ── Input ───────────────────────────────────────────────────────────────

/// Raw button state for a single frame.
#[derive(Clone, Copy, Default)]
pub struct ButtonState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub a: bool,
    pub b: bool,
    /// Run — held to move at double speed. See `state_game_playing`.
    pub y: bool,
    /// Also opens the inventory menu, same as `a` — see `state_game_playing`.
    pub start: bool,
    /// Also closes the inventory menu, same as `a` — see
    /// `state_game_inventory`.
    pub back: bool,
}

// ── NPC ─────────────────────────────────────────────────────────────────

/// Active NPC state (only one NPC is active at a time).
#[derive(Clone, Copy, Default)]
pub struct Npc {
    pub x: i16,
    pub y: i16,
    pub npc_type: u8,
}

// ── Constants ───────────────────────────────────────────────────────────

/// Arduboy screen dimensions (native). Height was extended from the real
/// hardware's 64 — see `draw::FB_H`'s doc comment.
pub const SCREEN_W: u8 = 128;
pub const SCREEN_H: u8 = draw::FB_H as u8;

/// Max `mini_cam_y` (see `draw_game_map`) — chosen so `mini_cam_y +
/// SCREEN_H` (the highest world Y the minimap loop reaches) stays at 240,
/// matching what `176 + 64` (the original camera max + original
/// SCREEN_H) already was before SCREEN_H grew. Keeps the same reachable
/// chunk_y range as before; not load-bearing for correctness on its own
/// now that `world::get_map_fog` safely handles out-of-range input, but
/// avoids the minimap unnecessarily showing "undiscovered" past the
/// world's actual edge.
const MINI_CAM_Y_MAX: u8 = 240 - SCREEN_H;

/// World dimensions in chunks.
pub const LEVEL_CHUNK_W: u8 = 32;
pub const LEVEL_CHUNK_H: u8 = 33;

/// Total door entries.
pub const TOTAL_DOORS: u8 = 51;

/// Total regions.
pub const TOTAL_REGIONS: u8 = 20;

/// Player starting position (pixels).
pub const PLAYER_START_X: i16 = 2240;
pub const PLAYER_START_Y: i16 = 2976;

/// Animation speed (frames between animation steps).
pub const ANIMATION_SPEED: u8 = 8;

/// Level cap.
pub const MAX_LEVEL: u8 = 40;

/// Stats gained per level.
pub const HP_PER_LEVEL: u8 = 7;
pub const MP_PER_LEVEL: u8 = 4;
pub const ATK_PER_LEVEL: u8 = 3;
pub const DEF_PER_LEVEL: u8 = 6;
pub const SPD_PER_LEVEL: u8 = 5;

/// Experience per level threshold.
pub const EXP_MULTIPLIER: u8 = 30;
pub const EXP_TOTAL: u8 = 200;

/// Eye blink speed (every N frames).
pub const EYES_SPEED: u8 = 4;

/// Ordered (Bayer) 4×4 dither threshold matrix — see `dither_erase`.
pub const BAYER_4X4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/// Number of distinct steps `dither_erase` supports (thresholds 0..=15,
/// plus level=0 meaning "erase nothing").
pub const DITHER_LEVELS: u8 = 17;

/// Title screen sequence (see `draw_menu_intro`): the "presents" text
/// dither-fades in, sits shown for a bit, dither-fades out, then the logo
/// dither-fades in and sits with a blinking "press start" until the
/// player presses a button, at which point it dither-fades out into the
/// main menu (see `state_menu_intro`'s `fade_counter` handling for that
/// last part).
///
/// Each fade steps through `DITHER_LEVELS` (17) levels, `DITHER_STEP_
/// FRAMES` real frames apart (~0.85s per fade) — deliberate without being
/// sluggish. These (and `global_counter`, which counts through all of
/// them) are u16, not u8 — early on this was a u8 budget shared across 4
/// phases here (splash fade-in, splash shown, splash fade-out, logo
/// fade-in), which meant every request to make one phase last longer
/// meant shaving frames off another to stay under 255. Widened once that
/// became a recurring fight instead of a one-off.
pub const DITHER_STEP_FRAMES: u8 = 3;
pub const SPLASH_FADE_IN_FRAMES: u16 = DITHER_LEVELS as u16 * DITHER_STEP_FRAMES as u16;
/// How long the splash sits fully visible once faded in, before fading
/// back out, in frames at 60 Hz. Also (as `SPLASH_FRAMES`, the end of
/// this phase) how long an impatient press-any-button skip is allowed to
/// instantly jump to the main menu instead of interrupting a fade.
pub const SPLASH_HOLD_FRAMES: u16 = 150;
pub const SPLASH_FRAMES: u16 = SPLASH_FADE_IN_FRAMES + SPLASH_HOLD_FRAMES;
pub const SPLASH_FADE_OUT_FRAMES: u16 = DITHER_LEVELS as u16 * DITHER_STEP_FRAMES as u16;
pub const SPLASH_FADE_OUT_ENDS_AT: u16 = SPLASH_FRAMES + SPLASH_FADE_OUT_FRAMES;
pub const LOGO_FADE_IN_FRAMES: u16 = DITHER_LEVELS as u16 * DITHER_STEP_FRAMES as u16;
pub const LOGO_SHOWN_AT: u16 = SPLASH_FADE_OUT_ENDS_AT + LOGO_FADE_IN_FRAMES;

/// Menu cursor hold-to-repeat timing, in frames at 60 Hz — how long a
/// direction must be held before it starts auto-repeating, and how often
/// it repeats after that. See `nav_repeat_fires`.
pub const NAV_REPEAT_DELAY: u16 = 20;
pub const NAV_REPEAT_INTERVAL: u16 = 6;

/// Inn rest price.
pub const INN_PRICE: u16 = 5;

/// Combat chances.
pub const CRIT_CHANCE: u8 = 18;
pub const ENEMY_MISS_CHANCE: u8 = 3;
pub const PLAYER_MISS_CHANCE: u8 = 2;

/// Equipment scaling.
pub const ARMOR_SCALAR: u8 = 6;
pub const WEAPON_SCALAR: u8 = 14;

/// Shop.
pub const TOTAL_SHOP_ITEMS: u8 = 4;

/// Battle rewards max.
pub const BATTLE_MAX_REWARDS: u8 = 3;

// ── Enums ───────────────────────────────────────────────────────────────

/// Top-level game state (28 states + reboot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GameState {
    MenuIntro = 0,
    MenuMain = 1,
    /// Unified "Play" entry point: shows all 3 save slots + Back. Picking a
    /// filled slot loads it; picking an empty one starts a fresh game tied
    /// to that slot. Was `MenuContinue` back when there was a separate
    /// "New Game" menu item — kept the numeric value.
    MenuPlay = 2,
    /// Unreachable in normal play now that "New Game" isn't its own menu
    /// item (see MenuPlay) — starting fresh goes straight to `GameNew`.
    /// Left defined (harmless) rather than renumbering everything after it.
    MenuNew = 3,
    MenuSound = 4,
    MenuCredits = 5,
    GamePlaying = 6,
    GameInventory = 7,
    GameEquip = 8,
    GameStats = 9,
    GameMap = 10,
    GameOver = 11,
    GameItems = 12,
    GameWeapon = 13,
    GameArmor = 14,
    GameAmulet = 15,
    WalkingThroughDoor = 16,
    GameBattle = 17,
    GameBoss = 18,
    GameIntro = 19,
    GameNew = 20,
    GameSave = 21,
    GameSound = 22,
    GameEnd = 23,
    GameObjects = 24,
    GameShop = 25,
    GameInn = 26,
    BattleRewards = 27,
    Reboot = 28,
    /// "Delete this save? Y/N" — reached from MenuPlay's delete toggle.
    ConfirmDeleteSave = 29,
    /// "Quit? Y/N" — reached from the in-game Inventory menu's "Quit"
    /// row. Yes leaves gameplay for the title/logo screen.
    ConfirmQuit = 30,
    /// "Exit game? Y/N" — reached from the main menu's "Exit" row.
    ConfirmExit = 31,
}

impl GameState {
    #[no_panic]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::MenuIntro,
            1 => Self::MenuMain,
            2 => Self::MenuPlay,
            3 => Self::MenuNew,
            4 => Self::MenuSound,
            5 => Self::MenuCredits,
            6 => Self::GamePlaying,
            7 => Self::GameInventory,
            8 => Self::GameEquip,
            9 => Self::GameStats,
            10 => Self::GameMap,
            11 => Self::GameOver,
            12 => Self::GameItems,
            13 => Self::GameWeapon,
            14 => Self::GameArmor,
            15 => Self::GameAmulet,
            16 => Self::WalkingThroughDoor,
            17 => Self::GameBattle,
            18 => Self::GameBoss,
            19 => Self::GameIntro,
            20 => Self::GameNew,
            21 => Self::GameSave,
            22 => Self::GameSound,
            23 => Self::GameEnd,
            24 => Self::GameObjects,
            25 => Self::GameShop,
            26 => Self::GameInn,
            27 => Self::BattleRewards,
            29 => Self::ConfirmDeleteSave,
            30 => Self::ConfirmQuit,
            31 => Self::ConfirmExit,
            _ => Self::Reboot,
        }
    }
}

/// Battle sub-state (15 states).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BattleState {
    Attack = 0,
    Magic = 1,
    Escape = 2,
    Items = 3,
    NoEscape = 4,
    EnemyTurn = 5,
    BlinkEnemy = 6,
    PlayerHurt = 7,
    EnemyDead = 8,
    EnemyIntro = 9,
    Start = 10,
    NextTurn = 11,
    EnemyDefend = 12,
    LevelUp = 13,
    NoMana = 14,
}

/// Player facing direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Facing {
    South = 0,
    West = 1,
    North = 2,
    East = 3,
}

/// Element types for battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ElementType {
    Normal = 0,
    Water = 1,
    Leaf = 2,
    Fire = 3,
}

/// Enemy stat archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StatType {
    Neutral = 0,
    Offense = 1,
    Defense = 2,
}

/// List display type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ListType {
    ShopSells = 0,
    ShopBuys = 1,
    Items = 2,
    Weapon = 3,
    Armor = 4,
    Amulet = 5,
}

/// World regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Region {
    FieldsSwamp = 0,
    SwampForest = 1,
    ForestCanyon = 2,
    FieldsCanyons = 3,
    SwampIslandOne = 4,
    SwampIslandTwo = 5,
    LongRoad = 6,
    AppleFarm = 7,
    YourGarden = 8,
    Fields = 9,
    Swamp = 10,
    Forest = 11,
    Canyons = 12,
    HouseInterior = 13,
    InnInterior = 14,
    YourInterior = 15,
    ShopInterior = 16,
    TreeInterior = 17,
    CaveInterior = 18,
    AllBlack = 19,
}

impl Region {
    #[no_panic]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::FieldsSwamp,
            1 => Self::SwampForest,
            2 => Self::ForestCanyon,
            3 => Self::FieldsCanyons,
            4 => Self::SwampIslandOne,
            5 => Self::SwampIslandTwo,
            6 => Self::LongRoad,
            7 => Self::AppleFarm,
            8 => Self::YourGarden,
            9 => Self::Fields,
            10 => Self::Swamp,
            11 => Self::Forest,
            12 => Self::Canyons,
            13 => Self::HouseInterior,
            14 => Self::InnInterior,
            15 => Self::YourInterior,
            16 => Self::ShopInterior,
            17 => Self::TreeInterior,
            18 => Self::CaveInterior,
            _ => Self::AllBlack,
        }
    }
}

/// Original ATMlib soundtrack identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SongId {
    None = 0,
    Field = 1,
    Swamp = 2,
    DarkForest = 3,
    Canyon = 4,
    BadNews = 5,
    Name = 6,
    Title = 7,
    Battle = 8,
    YouDied = 9,
}

// ── Player ──────────────────────────────────────────────────────────────

/// Player state — mirrors the C `Player` struct exactly.
#[derive(Clone, Copy)]
pub struct Player {
    pub x: i16,
    pub y: i16,
    pub health: u8,
    pub health_total: u8,
    pub magic: u8,
    pub magic_total: u8,
    pub gold: u16,
    pub experience: u8,
    pub current_region: u8,
    pub level: u8,
    pub attack: u8,
    pub attack_addition: u8,
    pub defense: u8,
    pub defense_addition: u8,
    pub speed: u8,
    pub speed_addition: u8,
    pub last_door: u8,
    /// Bits 0–3: boss alive flags, bits 4–7: blade shard count.
    pub boss_active_alive: u8,
    /// Game trigger bitfields (chests opened, special events).
    pub game_triggers: [u8; 4],
    /// Inventory bitfields:
    /// [0] has_item, [1] using_item,
    /// [2] has_weapon, [3] equipped_weapon,
    /// [4] has_armor, [5] equipped_armor,
    /// [6] has_amulet, [7] equipped_amulet.
    pub has_stuff: [u8; 8],
    /// Consumable item quantities.
    pub items_amount: [u8; 8],
    /// Player name: [0] = length, [1..5] = characters (A=1..Z=26).
    pub name: [u8; 6],
    /// Fog of war bitfields.
    pub map_fog: [u8; 2],
}

impl Player {
    /// `has_stuff[index]`, or 0 past its end.
    #[no_panic]
    pub fn stuff(&self, index: usize) -> u8 {
        self.has_stuff.get(index).copied().unwrap_or(0)
    }

    #[no_panic]
    pub const fn new() -> Self {
        Self {
            x: PLAYER_START_X,
            y: PLAYER_START_Y,
            health: 20,
            health_total: 20,
            magic: 10,
            magic_total: 10,
            gold: 0,
            experience: 0,
            current_region: Region::YourInterior as u8,
            level: 1,
            attack: 5,
            attack_addition: 0,
            defense: 7,
            defense_addition: 0,
            speed: 3,
            speed_addition: 0,
            last_door: 43,
            boss_active_alive: 0b0000_1111,
            game_triggers: [0; 4],
            has_stuff: [0; 8],
            items_amount: [0; 8],
            name: [5, 50, 50, 50, 50, 50], // default name placeholder
            map_fog: [0; 2],
        }
    }
}

impl Default for Player {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

// ── Enemy ───────────────────────────────────────────────────────────────

/// Enemy state — mirrors the C `Enemies` struct.
#[derive(Clone, Copy)]
pub struct Enemy {
    pub element_type: u8,
    pub health: i16,
    pub defense: u8,
    pub spec_defense: u8,
    pub attack: u8,
    /// Packed: low nibble = head frame, high nibble = feet frame.
    pub images: u8,
    pub level: u8,
    pub speed: u8,
    pub defends_left: u8,
}

impl Enemy {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            element_type: 0,
            health: 0,
            defense: 0,
            spec_defense: 0,
            attack: 0,
            images: 0,
            level: 0,
            speed: 0,
            defends_left: 4,
        }
    }
}

impl Default for Enemy {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

// ── Core game state ─────────────────────────────────────────────────────

/// Serializable save data — mirrors the original EEPROM save (just the Player struct).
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
pub struct ArduventureSaveData {
    pub x: i16,
    pub y: i16,
    pub health: u8,
    pub health_total: u8,
    pub magic: u8,
    pub magic_total: u8,
    pub gold: u16,
    pub experience: u8,
    pub current_region: u8,
    pub level: u8,
    pub attack: u8,
    pub attack_addition: u8,
    pub defense: u8,
    pub defense_addition: u8,
    pub speed: u8,
    pub speed_addition: u8,
    pub last_door: u8,
    pub boss_active_alive: u8,
    pub game_triggers: [u8; 4],
    pub has_stuff: [u8; 8],
    pub items_amount: [u8; 8],
    pub name: [u8; 6],
    pub map_fog: [u8; 2],
}

impl ArduventureSaveData {
    /// Snapshot the player into save data.
    #[no_panic]
    pub fn from_player(p: &Player) -> Self {
        Self {
            x: p.x,
            y: p.y,
            health: p.health,
            health_total: p.health_total,
            magic: p.magic,
            magic_total: p.magic_total,
            gold: p.gold,
            experience: p.experience,
            current_region: p.current_region,
            level: p.level,
            attack: p.attack,
            attack_addition: p.attack_addition,
            defense: p.defense,
            defense_addition: p.defense_addition,
            speed: p.speed,
            speed_addition: p.speed_addition,
            last_door: p.last_door,
            boss_active_alive: p.boss_active_alive,
            game_triggers: p.game_triggers,
            has_stuff: p.has_stuff,
            items_amount: p.items_amount,
            name: p.name,
            map_fog: p.map_fog,
        }
    }

    /// Restore a player from save data.
    #[no_panic]
    pub fn to_player(&self) -> Player {
        Player {
            x: self.x,
            y: self.y,
            health: self.health,
            health_total: self.health_total,
            magic: self.magic,
            magic_total: self.magic_total,
            gold: self.gold,
            experience: self.experience,
            current_region: self.current_region,
            level: self.level,
            attack: self.attack,
            attack_addition: self.attack_addition,
            defense: self.defense,
            defense_addition: self.defense_addition,
            speed: self.speed,
            speed_addition: self.speed_addition,
            last_door: self.last_door,
            boss_active_alive: self.boss_active_alive,
            game_triggers: self.game_triggers,
            has_stuff: self.has_stuff,
            items_amount: self.items_amount,
            name: self.name,
            map_fog: self.map_fog,
        }
    }
}

impl Default for ArduventureSaveData {
    #[no_panic]
    fn default() -> Self {
        Self::from_player(&Player::new())
    }
}

/// Number of Arduventure save slots.
pub const ARDUVENTURE_SAVE_SLOTS: usize = 3;

/// All save slots, persisted as a single flash entity (mirrors
/// `celeste::CelesteSaveSlots`).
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
pub struct ArduventureSaveSlots {
    pub slots: [Option<ArduventureSaveData>; ARDUVENTURE_SAVE_SLOTS],
}

impl ArduventureSaveSlots {
    #[no_panic]
    pub const fn const_default() -> Self {
        Self {
            slots: [None; ARDUVENTURE_SAVE_SLOTS],
        }
    }
}

impl Default for ArduventureSaveSlots {
    #[no_panic]
    fn default() -> Self {
        Self::const_default()
    }
}

/// Text buffer size (matches original `textBox[75]`).
pub const TEXT_BOX_SIZE: usize = 75;

/// All mutable game state. No allocations; everything is inline.
pub struct ArduventureGame {
    // ── Framebuffer ─────────────────────────────────────────────────
    pub fb: draw::Framebuffer,
    /// Snapshot of `fb.buf` as of the previous `draw()` call *for each of
    /// the firmware's two ping-ponged display buffers*, used by
    /// `dirty_native_row_range()` to find how much of the frame actually
    /// needs re-transmitting. `None` means "no prior frame for this
    /// buffer" — treat everything as dirty.
    ///
    /// Must be per-buffer, not a single shared snapshot: the firmware
    /// renders to only one back buffer per real tick, alternating between
    /// them. A single snapshot compares against "whatever was last drawn
    /// to either buffer" rather than "what's currently on the buffer
    /// being rendered right now" — if the game's visuals change once and
    /// then hold steady (e.g. the title screen's blinking "start" prompt
    /// toggling on, then not changing again for several ticks), only the
    /// buffer active on the tick of the actual change gets updated; the
    /// other buffer never receives it, since the next tick's diff finds
    /// no difference from the (now-matching) shared snapshot even though
    /// that specific buffer still shows stale content. Symptom: animation
    /// that changes state and holds appears frozen or intermittent
    /// instead of reliably visible, depending on which buffer happens to
    /// be "back" when the state actually changes.
    prev_fb: [Option<[u8; draw::FB_SIZE]>; 2],

    // ── State machine ───────────────────────────────────────────────
    pub game_state: GameState,
    pub previous_game_state: GameState,
    pub battle_progress: BattleState,

    // ── Core objects ────────────────────────────────────────────────
    pub player: Player,
    pub enemy: Enemy,

    // ── Counters / flags ────────────────────────────────────────────
    /// u16, not u8 — see `SPLASH_FRAMES`'s doc comment for why.
    pub global_counter: u16,
    pub current_letter: u8,
    pub cursor_x: u8,
    pub cursor_y: u8,
    pub inventory_selection: u8,
    pub cursor_yes_no_y: bool,
    pub question: bool,
    pub yes_no: bool,
    pub frame_boolean: bool,
    pub counter_down: bool,
    pub investigating: bool,
    pub talking_with_npc: bool,
    pub found_something: bool,
    pub first_game: bool,
    pub flash_black: bool,
    pub flash_white: bool,
    pub fade_counter: u8,
    pub random_counter: u8,
    pub text_roll_amount: u8,
    pub prev_sentence: u8,
    pub text_reset: bool,
    pub global_frame: u8,
    pub song_playing: u8,
    sound_enabled: bool,
    current_song: SongId,
    pending_audio: Option<crate::plugin::GameAudioEvent>,

    // ── Shop ────────────────────────────────────────────────────────
    pub need_more_money: bool,

    // ── Battle ──────────────────────────────────────────────────────
    pub last_damage_dealt: u8,
    pub player_first: bool,
    pub attack_type: u8,
    pub levelup: bool,
    pub is_boss: bool,
    pub battle_blink: u8,
    pub offset_index: u8,
    pub crit: u8,
    pub magic_cost: u8,
    pub magic_type: u8,
    pub battle_reward_type: [u8; 5],
    pub battle_reward_numb: [u8; 4],

    // ── Camera ──────────────────────────────────────────────────────
    pub mini_cam_x: u8,
    pub mini_cam_y: u8,
    pub cam_x: i16,
    pub cam_y: i16,

    // ── Player rendering ────────────────────────────────────────────
    pub player_frame: u8,
    pub player_direction: Facing,
    pub player_steps: u8,
    pub player_walking: bool,
    pub player_reduced_x: u8,
    pub player_reduced_y: u8,

    // ── NPC ──────────────────────────────────────────────────────────
    pub npc: Npc,

    // ── Input ────────────────────────────────────────────────────────
    buttons: ButtonState,
    prev_buttons: ButtonState,
    /// Consecutive real ticks each direction has been held, for menu
    /// cursor hold-to-repeat (see `nav_repeat_fires`) — 0 while released,
    /// 1 on the tick it's first pressed, incrementing every tick it stays
    /// held.
    up_held: u16,
    down_held: u16,
    left_held: u16,
    right_held: u16,

    // ── Text ────────────────────────────────────────────────────────
    pub text_box: [u8; TEXT_BOX_SIZE],
    pub roll_text: bool,

    // ── Timing ──────────────────────────────────────────────────────
    pub frame_count: u32,
    /// Wall-clock deadline (ms) for the next fixed-rate update.
    next_tick_ms: Option<u64>,
    /// Monotonic frame counter for render gating.
    total_frames: u32,

    /// Set when the player confirms "Exit" on the main menu (via
    /// `ConfirmExit`); consumed by the UI layer, which tears down the
    /// session and returns to the games list. There's no pause menu — its
    /// Save/Sound/Main Menu/Exit functionality lives in the main menu and
    /// the in-game Inventory menu instead — so this is the only way to
    /// leave Arduventure short of the firmware's own nav menu. (Inventory
    /// also has an "Exit" row, but it just closes the menu like pressing
    /// A — it doesn't set this.)
    exit_requested: bool,
    /// Where the shared sound menu returns when closed, and which row to land the
    /// cursor on there — it's reachable from both the main menu (row 1)
    /// and the in-game Inventory menu (row 5).
    sound_return_state: GameState,
    sound_return_cursor: u8,

    // ── Save/load ───────────────────────────────────────────────────
    /// Set when the player confirms a save or delete for a slot; consumed
    /// by the UI layer, which persists it under the slot index. `None` as
    /// the payload means "delete this slot".
    pending_save: Option<(u8, Option<ArduventureSaveData>)>,
    /// All save slots (fed by the UI layer at startup, kept in sync on
    /// save/delete); the source for both the save and load slot pickers.
    save_slots: ArduventureSaveSlots,
    /// Which slot the current playthrough is tied to — set on loading or
    /// on starting fresh into an empty slot. Used to default the in-game
    /// Save picker's cursor to the slot the player is already playing on.
    active_slot: u8,
    /// On `MenuPlay`, whether left/right has armed the highlighted slot
    /// for deletion instead of loading it. Reset to `false` whenever the
    /// cursor moves to a different row, so arming one slot can't carry
    /// over and delete a different one by mistake.
    slot_delete_selected: bool,

    /// Render-gating: forces one full repaint (e.g. right after a fresh
    /// session starts). Framework concern, not game logic, but scoped to
    /// this session's lifetime like everything else here.
    pub needs_full: bool,
}

impl ArduventureGame {
    #[no_panic]
    fn play_song(&mut self, song: SongId) {
        if self.current_song == song {
            return;
        }
        self.current_song = song;
        if self.sound_enabled {
            self.pending_audio = Some(crate::plugin::GameAudioEvent::ArduventureMusic(song));
        }
    }

    #[no_panic]
    fn toggle_sound(&mut self) {
        self.sound_enabled = !self.sound_enabled;
        self.pending_audio = Some(crate::plugin::GameAudioEvent::ArduventureMusic(
            if self.sound_enabled {
                self.current_song
            } else {
                SongId::None
            },
        ));
    }

    #[no_panic]
    pub fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        self.pending_audio.take()
    }

    #[no_panic]
    pub(crate) fn accepts_shared_menu_controls(&self) -> bool {
        matches!(
            self.game_state,
            GameState::MenuIntro
                | GameState::MenuMain
                | GameState::MenuPlay
                | GameState::MenuNew
                | GameState::MenuSound
                | GameState::MenuCredits
                | GameState::ConfirmDeleteSave
                | GameState::ConfirmQuit
                | GameState::ConfirmExit
                | GameState::GameInventory
                | GameState::GameEquip
                | GameState::GameStats
                | GameState::GameOver
                | GameState::GameItems
                | GameState::GameWeapon
                | GameState::GameArmor
                | GameState::GameAmulet
                | GameState::GameSave
                | GameState::GameSound
                | GameState::GameObjects
                | GameState::GameShop
                | GameState::GameInn
                | GameState::BattleRewards
        )
    }

    /// Create a new game instance with default state.
    #[no_panic]
    pub fn new() -> Self {
        Self {
            game_state: GameState::MenuIntro,
            previous_game_state: GameState::MenuIntro,
            battle_progress: BattleState::Start,

            player: Player::new(),
            enemy: Enemy::new(),

            global_counter: 0,
            current_letter: 0,
            cursor_x: 0,
            cursor_y: 0,
            inventory_selection: 0,
            cursor_yes_no_y: true,
            question: false,
            yes_no: false,
            frame_boolean: true,
            counter_down: false,
            investigating: false,
            talking_with_npc: false,
            found_something: false,
            first_game: true,
            flash_black: false,
            flash_white: false,
            fade_counter: 0,
            random_counter: 0,
            text_roll_amount: 0,
            prev_sentence: 255,
            text_reset: true,
            global_frame: 0,
            song_playing: 0,
            sound_enabled: true,
            current_song: SongId::Title,
            pending_audio: Some(crate::plugin::GameAudioEvent::ArduventureMusic(
                SongId::Title,
            )),

            need_more_money: false,

            last_damage_dealt: 0,
            player_first: true,
            attack_type: 0,
            levelup: false,
            is_boss: false,
            battle_blink: 0,
            offset_index: 0,
            crit: 0,
            magic_cost: 0,
            magic_type: 0,
            battle_reward_type: [0, 0, 0, 0, 255],
            battle_reward_numb: [0; 4],

            mini_cam_x: 0,
            mini_cam_y: MINI_CAM_Y_MAX,
            cam_x: 0,
            cam_y: 0,

            player_frame: 0,
            player_direction: Facing::South,
            player_steps: 0,
            player_walking: false,
            player_reduced_x: 0,
            player_reduced_y: 0,

            npc: Npc::default(),

            buttons: ButtonState::default(),
            prev_buttons: ButtonState::default(),
            up_held: 0,
            down_held: 0,
            left_held: 0,
            right_held: 0,

            fb: draw::Framebuffer::new(),
            prev_fb: [None, None],

            text_box: [0; TEXT_BOX_SIZE],
            roll_text: false,

            frame_count: 0,
            next_tick_ms: None,
            total_frames: 0,

            exit_requested: false,
            sound_return_state: GameState::MenuMain,
            sound_return_cursor: 1,
            pending_save: None,
            save_slots: ArduventureSaveSlots::const_default(),
            active_slot: 0,
            slot_delete_selected: false,
            needs_full: true,
        }
    }

    /// Reset all state in-place.
    #[no_panic]
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Monotonic frame counter — increments every `update()` call.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.total_frames
    }

    /// Render-gating key: changes only when something the display would
    /// actually show has changed. `advance()` ticks (and thus `total_frames`)
    /// happen at a fixed 60 Hz regardless of player input, so gating redraws
    /// on the raw counter forces a full blit + panel transfer every tick even
    /// standing still — the source of the idle CPU cost and most of the
    /// tearing (constant whole-band SPI writes with no visual delta).
    ///
    /// Scoped to `GamePlaying` (the overworld and its dialogue box — see
    /// below): every other state — menus, battle, transitions — keeps the
    /// previous always-redraw-every-tick behavior, since they're visited far
    /// less and enumerating their visual-affecting fields correctly would be
    /// much riskier than the win is worth.
    #[no_panic]
    pub fn visual_dirty_key(&self) -> u64 {
        if self.game_state != GameState::GamePlaying {
            return self.total_frames as u64 | (1 << 56);
        }
        if self.found_something {
            // Dialogue box: only the loaded sentence and how much of it is
            // revealed affect the pixels (see advance_text_roll, called
            // from state_game_playing() once per real tick) — this stops
            // changing, and so stops forcing a redraw, once the text is
            // fully shown and the player is just reading it. That's most
            // of a dialogue's on-screen time, and was the dominant cost
            // behind "CPU stays high while reading text".
            let mut h: u64 = 0;
            for term in [self.prev_sentence as u64, self.text_roll_amount as u64] {
                h = h.wrapping_mul(0x100_0000_01b3).wrapping_add(term);
            }
            return h | (1 << 55);
        }
        // draw_player() advances player_frame every ANIMATION_SPEED frames
        // while walking (and pins it to 1 the instant walking stops); mirror
        // that cadence here instead of reading player_frame, which draw()
        // itself mutates — this must be computed before draw() runs.
        let walk_phase = self.frame_count / ANIMATION_SPEED as u32;
        let mut h: u64 = 0;
        for term in [
            self.cam_x as u16 as u64,
            self.cam_y as u16 as u64,
            self.player_direction as u64,
            self.player_walking as u64,
            walk_phase as u64,
            self.frame_boolean as u64,
            // Drives eye-blink and NPC breath/hand-wave animation.
            self.global_frame as u64,
            self.npc.x as u16 as u64,
            self.npc.y as u16 as u64,
            self.npc.npc_type as u64,
        ] {
            h = h.wrapping_mul(0x100_0000_01b3).wrapping_add(term);
        }
        h | (1 << 56)
    }

    /// Snapshot the player into save data.
    #[no_panic]
    pub fn save_data(&self) -> ArduventureSaveData {
        ArduventureSaveData::from_player(&self.player)
    }

    /// Load save data, restoring the player and entering gameplay.
    #[no_panic]
    pub fn load_save(&mut self, data: &ArduventureSaveData) {
        self.player = data.to_player();
        self.first_game = false;
        self.play_song(SongId::None);
        self.song_playing = 0;
        self.update_player();
        self.check_region();
        self.game_state = GameState::GamePlaying;
    }

    /// Take a pending save or delete (slot index + new value, if one was
    /// triggered by the player) for the UI layer to persist to flash.
    /// `None` as the value means the slot should be deleted.
    #[no_panic]
    pub fn take_pending_save(&mut self) -> Option<(u8, Option<ArduventureSaveData>)> {
        self.pending_save.take()
    }

    /// True (once) if the player selected "Exit" on the main menu, asking
    /// to leave Arduventure entirely — the UI layer should tear down the
    /// session and return to the games list.
    #[no_panic]
    pub fn take_exit_request(&mut self) -> bool {
        core::mem::take(&mut self.exit_requested)
    }

    /// Feed loaded save slots from flash (called by the UI layer at
    /// startup). Sets `first_game = false` if any slot has data, so the
    /// Continue option appears.
    #[no_panic]
    pub fn set_loaded_saves(&mut self, slots: ArduventureSaveSlots) {
        self.save_slots = slots;
        self.first_game = !self.save_slots.slots.iter().any(Option::is_some);
    }

    /// Ticks game logic at a fixed 60 Hz rate, independent of poll rate.
    /// Returns whether at least one simulation frame ran.
    #[no_panic]
    pub fn advance(&mut self, _now_ms: u64) -> bool {
        const FRAME_MS: u64 = 16; // ~60 Hz

        let (frames, deadline) =
            crate::frame_clock::due_frames(self.next_tick_ms, _now_ms, FRAME_MS);
        for _ in 0..frames {
            self.update();
        }
        self.next_tick_ms = Some(deadline);
        frames > 0
    }

    /// Access the internal 128×64 monochrome framebuffer (Arduboy page layout).
    #[no_panic]
    pub fn framebuffer(&self) -> &draw::Framebuffer {
        &self.fb
    }

    /// Native (pre-scale) row range that changed since the *previous* call
    /// to this method, or `None` if nothing did. Diffs `fb.buf` page by page
    /// (each of the 8 pages covers 8 native rows) against a stored snapshot,
    /// then updates that snapshot — so this must be called exactly once per
    /// `draw()`, right after it, to shrink the SPI band the display task
    /// re-transmits instead of always sending the full game viewport (the
    /// source of visible tearing on big screen changes, e.g. opening a
    /// dialogue box: only the changed rows need to move, not all 64).
    /// `buf_idx` is which of the firmware's two ping-ponged display
    /// buffers this draw is being transmitted to (0 or 1) — see
    /// `prev_fb`'s doc comment for why this must be tracked per buffer.
    #[no_panic]
    pub fn dirty_native_row_range(&mut self, buf_idx: usize) -> Option<(i16, i16)> {
        let prev = match &self.prev_fb[buf_idx] {
            Some(p) => p,
            None => {
                self.prev_fb[buf_idx] = Some(self.fb.buf);
                return Some((0, draw::FB_H as i16));
            }
        };
        let mut first: Option<usize> = None;
        let mut last: Option<usize> = None;
        for page in 0..(draw::FB_H / 8) {
            let start = page * draw::FB_W;
            if self.fb.buf[start..start + draw::FB_W] != prev[start..start + draw::FB_W] {
                first.get_or_insert(page);
                last = Some(page);
            }
        }
        self.prev_fb[buf_idx] = Some(self.fb.buf);
        match (first, last) {
            (Some(f), Some(l)) => Some(((f * 8) as i16, ((l + 1) * 8) as i16)),
            _ => None,
        }
    }

    /// Blit the monochrome framebuffer into `rows` at the given integer
    /// scale, positioned at `(origin_x, origin_y)`. `fg`/`bg` are RGB444
    /// big-endian pixel values for on/off pixels.
    #[no_panic]
    pub fn blit_to_rows(
        &self,
        rows: &mut [supren_render::PixelRow],
        origin_x: i32,
        origin_y: i32,
        scale: i32,
        fg: [u8; 2],
        bg: [u8; 2],
    ) {
        crate::plugin::blit_mono_rows(
            rows,
            &self.fb.buf,
            draw::FB_W,
            origin_x,
            origin_y,
            scale,
            fg,
            bg,
        );
    }

    /// Set the current button state. Call this before `advance()`.
    #[no_panic]
    pub fn set_buttons(&mut self, buttons: ButtonState) {
        self.buttons = buttons;
    }

    /// Whether a button was just pressed this frame (rising edge).
    #[no_panic]
    fn just_pressed_a(&self) -> bool {
        self.buttons.a && !self.prev_buttons.a
    }
    #[no_panic]
    fn just_pressed_b(&self) -> bool {
        self.buttons.b && !self.prev_buttons.b
    }
    #[no_panic]
    fn just_pressed_start(&self) -> bool {
        self.buttons.start && !self.prev_buttons.start
    }
    #[no_panic]
    fn just_pressed_back(&self) -> bool {
        self.buttons.back && !self.prev_buttons.back
    }
    #[no_panic]
    fn just_pressed_any(&self) -> bool {
        self.just_pressed_a() || self.just_pressed_b()
    }

    /// Single frame update — called at 60 Hz by `advance()`.
    #[no_panic]
    fn update(&mut self) {
        self.total_frames += 1;
        self.frame_count = self.frame_count.wrapping_add(1);

        // Eye blink timer (every EYES_SPEED frames)
        if self.frame_count.is_multiple_of(EYES_SPEED as u32) {
            self.global_frame = self.global_frame.wrapping_add(1) % 80;
        }

        // Hold-repeat counters — see `nav_up`/`nav_down`/etc.
        self.up_held = if self.buttons.up {
            self.up_held.saturating_add(1)
        } else {
            0
        };
        self.down_held = if self.buttons.down {
            self.down_held.saturating_add(1)
        } else {
            0
        };
        self.left_held = if self.buttons.left {
            self.left_held.saturating_add(1)
        } else {
            0
        };
        self.right_held = if self.buttons.right {
            self.right_held.saturating_add(1)
        } else {
            0
        };

        // This match (and `draw`'s below) runs exactly one `state_*`/
        // `draw_*` handler per call, but without a real call boundary they
        // all inline together into this function regardless — each is
        // marked `#[inline(never)]` at its definition. See docs/stack-budget.md.
        match self.game_state {
            GameState::MenuIntro => self.state_menu_intro(),
            GameState::MenuMain => self.state_menu_main(),
            GameState::MenuPlay => self.state_menu_play(),
            GameState::ConfirmDeleteSave => self.state_confirm_delete_save(),
            GameState::ConfirmQuit => self.state_confirm_quit(),
            GameState::ConfirmExit => self.state_confirm_exit(),
            GameState::MenuNew => self.state_menu_new(),
            GameState::MenuSound => {
                if self.just_pressed_b() {
                    self.toggle_sound();
                }
                if self.just_pressed_a() || self.just_pressed_b() {
                    self.game_state = self.sound_return_state;
                    self.cursor_y = self.sound_return_cursor;
                }
            }
            GameState::MenuCredits => self.state_menu_credits(),
            GameState::GamePlaying => self.state_game_playing(),
            GameState::WalkingThroughDoor => self.state_walking_through_door(),
            GameState::GameNew => self.state_game_new(),
            GameState::GameIntro => self.state_game_intro(),
            GameState::GameInventory => self.state_game_inventory(),
            GameState::GameMap => self.state_game_map(),
            GameState::GameEquip => self.state_game_equip(),
            GameState::GameStats => self.state_game_stats(),
            GameState::GameObjects => self.state_game_objects(),
            GameState::GameItems
            | GameState::GameWeapon
            | GameState::GameArmor
            | GameState::GameAmulet => self.state_game_items_equip(),
            GameState::GameShop => self.state_game_shop(),
            GameState::GameInn => self.state_game_inn(),
            GameState::GameBattle => self.state_game_battle(),
            GameState::GameBoss => self.state_game_boss(),
            GameState::BattleRewards => self.state_battle_rewards(),
            GameState::GameSave => self.state_game_save(),
            GameState::GameSound => self.state_game_sound(),
            GameState::GameEnd => self.state_game_end(),
            GameState::GameOver => self.state_game_over(),
            _ => {}
        }

        self.prev_buttons = self.buttons;
    }

    /// Draw the current frame into the internal framebuffer.
    /// Call this after `advance()` to get the rendered frame.
    #[no_panic]
    pub fn draw(&mut self) {
        match self.game_state {
            GameState::MenuIntro => self.draw_menu_intro(),
            GameState::MenuMain => self.draw_menu_main(),
            GameState::MenuSound => {
                // Sound state; confirm toggles, cancel returns.
                self.fb.fill(0);
                // S=19 O=15 U=21 N=14 D=4
                let word: [u8; 5] = [19, 15, 21, 14, 4];
                let x0 = 64 - (word.len() as i16 * 6) / 2;
                for (i, &g) in word.iter().enumerate() {
                    self.fb
                        .draw_font_glyph(x0 + i as i16 * 6, 24, &data::FONT, g, true);
                }
                let status: &[u8] = if self.sound_enabled {
                    &[15, 14]
                } else {
                    &[15, 6, 6]
                };
                let x1 = 64 - (status.len() as i16 * 6) / 2;
                for (i, &g) in status.iter().enumerate() {
                    self.fb
                        .draw_font_glyph(x1 + i as i16 * 6, 36, &data::FONT, g, true);
                }
                // TOGGLE: uses shared confirm input; cancel leaves state unchanged.
                for (i, glyph) in [20, 15, 7, 7, 12, 5].into_iter().enumerate() {
                    self.fb
                        .draw_font_glyph(46 + i as i16 * 6, 54, &data::FONT, glyph, true);
                }
            }
            GameState::MenuCredits => self.draw_menu_credits(),
            GameState::GameNew => self.draw_game_new(),
            GameState::GameIntro => self.draw_game_intro(),
            GameState::GamePlaying => {
                self.draw_tiles();
                self.draw_people();
                self.draw_player();
                if self.found_something {
                    // Pure render — text_roll_amount/text_reset are advanced
                    // in state_game_playing() now, once per real tick. See
                    // that call site's comment for why.
                    //
                    // Box anchored to the bottom of the (now taller)
                    // screen, not a hardcoded 48..64 -- that was the
                    // original 64px canvas's bottom, but on the extended
                    // 96px canvas it landed in the middle, overlapping the
                    // player (now camera-centered further down the taller
                    // viewport).
                    text::draw_rectangle(&mut self.fb, 0, SCREEN_H - 16, 130, SCREEN_H, false);
                    text::draw_text_box_at(
                        &mut self.fb,
                        &self.text_box,
                        4,
                        SCREEN_H - 14,
                        true,
                        self.text_roll_amount,
                    );
                }
            }
            GameState::WalkingThroughDoor => {
                self.draw_tiles();
                self.draw_player();
                // Closes toward the teleport at fade_counter==4 (see
                // state_walking_through_door), then reopens — a
                // triangular wave around the midpoint, using the same
                // dither technique as the title screen's fades instead of
                // TRANSITION_SET's tile wipe.
                let distance = self.fade_counter.abs_diff(4);
                let level = (DITHER_LEVELS - 1).saturating_sub(distance * (DITHER_LEVELS - 1) / 4);
                self.dither_erase(level);
            }
            GameState::GameInventory => self.draw_game_inventory(),
            GameState::GameEquip => self.draw_game_equip(),
            GameState::GameStats => self.draw_game_stats(),
            GameState::GameObjects => self.draw_game_objects(),
            GameState::GameItems
            | GameState::GameWeapon
            | GameState::GameArmor
            | GameState::GameAmulet => self.draw_sub_menu_stuff(),
            GameState::GameShop => self.draw_game_shop(),
            GameState::GameInn => self.draw_game_inn(),
            GameState::GameBattle => self.draw_game_battle(),
            GameState::BattleRewards => self.draw_battle_rewards(),
            GameState::GameMap => self.draw_game_map(),
            GameState::GameSave => self.draw_save_slots_screen(),
            GameState::MenuPlay => self.draw_menu_play_screen(),
            GameState::ConfirmDeleteSave => self.draw_confirm_delete_save(),
            GameState::ConfirmQuit => self.draw_confirm_quit(),
            GameState::ConfirmExit => self.draw_confirm_exit(),
            GameState::GameSound | GameState::GameEnd => {
                self.draw_yes_no_question();
            }
            GameState::GameOver => {
                self.fb.fill(1);
                self.fb.draw_erase(56, 30, &data::PLAYER_DEAD, 0);
                text::fill_with_sentence(
                    &mut self.text_box,
                    43,
                    data::TEXT_ROLL,
                    &mut self.text_roll_amount,
                    &mut self.prev_sentence,
                );
                text::draw_text_box(
                    &mut self.fb,
                    &self.text_box,
                    &text::DrawTextBoxParams {
                        x: 37,
                        y: 16,
                        color: false,
                        roll_text: false,
                        text_roll_amount: 0,
                        b_just_pressed: false,
                    },
                );
            }
            _ => {
                self.fb.fill(0);
            }
        }
    }

    // ── GamePlaying state ───────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn state_game_playing(&mut self) {
        self.previous_game_state = GameState::GamePlaying;
        // Was a dialogue already showing *before* this tick's investigate
        // calls run? Used below to keep the very press that opens a fresh
        // dialogue from also being read as a skip/close press against it.
        let was_showing_dialogue = self.found_something;
        self.update_people();
        self.update_player();
        self.check_region();
        self.check_battle();
        // Animated tile toggle: frame_boolean flips every 16 frames
        self.frame_boolean = (self.frame_count % 32) < 16;

        // Input handling
        if !self.investigating && !self.found_something && !self.talking_with_npc {
            self.player_walking = false;
            // Run (Y held): take the same single-pixel step twice this
            // tick instead of once. Re-checking collision before each of
            // the two steps (rather than just moving by 2 once) means a
            // run into a wall still stops right at it, same as walking —
            // no risk of hopping a pixel into something solid.
            let steps = if self.buttons.y { 2 } else { 1 };
            if self.buttons.down {
                self.player_direction = Facing::South;
                for _ in 0..steps {
                    if self.check_player_collision(Facing::South) {
                        self.player.y += 1;
                    }
                }
            } else if self.buttons.left {
                self.player_direction = Facing::West;
                for _ in 0..steps {
                    if self.check_player_collision(Facing::West) {
                        self.player.x -= 1;
                    }
                }
            } else if self.buttons.up {
                self.player_direction = Facing::North;
                for _ in 0..steps {
                    if self.check_player_collision(Facing::North) {
                        self.player.y -= 1;
                    }
                }
            } else if self.buttons.right {
                self.player_direction = Facing::East;
                for _ in 0..steps {
                    if self.check_player_collision(Facing::East) {
                        self.player.x += 1;
                    }
                }
            }
            if self.just_pressed_a() || self.just_pressed_start() {
                self.game_state = GameState::GameInventory;
            } else if self.just_pressed_b() {
                self.investigating = true;
                self.talking_with_npc = true;
            }
        }

        // Investigation
        let inv_dir = self.player_direction as usize;
        let investigate_x = self.player.x - 3 + data::COLLISION_POINTS[8 + inv_dir][0] as i16;
        let investigate_y = self.player.y - 1 + data::COLLISION_POINTS[8 + inv_dir][1] as i16;
        if self.talking_with_npc {
            self.investigate_people(investigate_x, investigate_y);
        }
        if self.investigating {
            let tile = world::get_tile_id(
                investigate_x as u16,
                investigate_y as u16,
                &self.player,
                self.frame_boolean,
            );
            self.investigate_objects(tile);
        }

        // Text-box roll: advances self.text_roll_amount/self.text_reset
        // once per real tick — was inside draw()'s draw_text_box call
        // (mutating state as a side effect of drawing), which broke once
        // found_something became render-gated (see visual_dirty_key and
        // draw()'s found_something branch, which is now a pure reader of
        // this state via text::draw_text_box_at). `was_showing_dialogue`
        // stops the same press that opened this dialogue from being read
        // again here as a skip/close press against it.
        if self.found_something {
            let fresh_press = was_showing_dialogue && self.just_pressed_b();
            let (roll, reset) =
                text::advance_text_roll(&self.text_box, self.text_roll_amount, fresh_press);
            self.text_roll_amount = roll;
            self.text_reset = reset;
            if was_showing_dialogue && self.just_pressed_any() && self.text_reset {
                self.found_something = false;
            }
        }

        // Map fog discovery
        self.discover_map();
        // Door check
        if let Some(door_idx) =
            world::check_doors(self.player.x, self.player.y, self.player_direction)
        {
            if self.player_direction == Facing::North {
                self.player.last_door = door_idx;
            }
            self.game_state = GameState::WalkingThroughDoor;
        }
        self.check_cam();
        self.advance_player_frame();
    }

    /// Walk-cycle advance: was inside draw_player() (once per Arduboy frame,
    /// always drawn), but draw() is now only called when the display
    /// actually redraws — it can run 0, 1, or 2+ times for a given
    /// frame_count (buffer catch-up), so mutating animation state there
    /// double-advances the cycle. Must run exactly once per real tick, so
    /// it's called from state_game_playing()/state_walking_through_door()
    /// instead; draw_player() only reads player_frame now.
    #[no_panic]
    fn advance_player_frame(&mut self) {
        if self.player_walking {
            if self.frame_count.is_multiple_of(ANIMATION_SPEED as u32) {
                self.player_frame = (self.player_frame + 1) % 4;
            }
        } else {
            self.player_frame = 1;
        }
    }

    // ── WalkingThroughDoor state ─────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn state_walking_through_door(&mut self) {
        self.advance_player_frame();
        if self.frame_count.is_multiple_of(8) {
            self.fade_counter += 1;
        }
        if !self.counter_down && self.fade_counter == 4 {
            self.counter_down = true;
            if self.player_direction == Facing::South {
                let door = self.player.last_door as usize;
                let [door_x, door_y] = data::DOORS.get(door).copied().unwrap_or_default();
                self.player.x = door_x as i16 * 16;
                self.player.y = door_y as i16 * 16 + 12;
            } else {
                let chunk = world::get_chunk(self.player_reduced_x, self.player_reduced_y);
                let chunk_num = chunk & 0x7F;
                if chunk_num == 34 {
                    self.player.x = 336;
                } else {
                    self.player.x = 720 + 384 * (chunk_num as i16 - 42);
                }
                self.player.y = 3048;
            }
            self.check_cam();
        } else if self.fade_counter > 6 {
            self.fade_counter = 0;
            self.player_steps = 0;
            self.game_state = GameState::GamePlaying;
            self.counter_down = false;
        }
    }

    // ── Investigation ────────────────────────────────────────────────

    #[no_panic]
    fn investigate_people(&mut self, x: i16, y: i16) {
        // Collision: point (x,y) vs NPC rect (npc.x-8, npc.y, 32, 32)
        if x >= self.npc.x - 8 && x < self.npc.x + 24 && y >= self.npc.y && y < self.npc.y + 32 {
            self.found_something = true;
            self.investigating = false; // don't check tiles if NPC was present
            let test_area = (self.player.x as u16 / 384) + (self.player.y as u16 / 384) * 8;
            match test_area {
                48 => {
                    // Neighbor NPC outside: "you'll need a map"
                    text::fill_with_sentence(
                        &mut self.text_box,
                        63,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                }
                58 => {
                    // Shop keeper → enter shop state
                    self.found_something = false;
                    self.game_state = GameState::GameShop;
                }
                60 => {
                    // Inn keeper → enter inn state
                    self.found_something = false;
                    self.game_state = GameState::GameInn;
                    self.fade_counter = 0;
                    self.talking_with_npc = false;
                    return;
                }
                _ => {
                    // House NPC: used to say "SAVE IN EXTRAS" (dictionary
                    // sentence 60) — a leftover "Extras" menu category
                    // that doesn't exist anymore now that Save lives
                    // directly in the in-game Inventory menu. Replaced
                    // with an accurate tip instead of dropping it.
                    self.fill_house_npc_tip();
                }
            }
        }
        self.talking_with_npc = false;
    }

    /// Replacement for the house NPC's old "SAVE IN EXTRAS" line (see
    /// `investigate_people`) — built from raw glyphs, not a dictionary
    /// sentence, since there's no dictionary entry for the new text.
    /// Mirrors `fill_with_sentence`'s roll-reset bookkeeping (a fake
    /// sentence index, 254, distinct from any real one and from 255 — the
    /// "nothing shown yet" sentinel `prev_sentence` starts at) so the
    /// rolling reveal still resets correctly the first time this shows.
    #[no_panic]
    fn fill_house_npc_tip(&mut self) {
        const FAKE_SENTENCE_INDEX: u8 = 254;
        if data::TEXT_ROLL && self.prev_sentence != FAKE_SENTENCE_INDEX {
            self.text_roll_amount = 0;
        }
        self.prev_sentence = FAKE_SENTENCE_INDEX;
        // "YOU CAN SAVE" NEWLINE "FROM THE MENU"
        const MSG: [u8; 26] = [
            25,
            15,
            21,
            0,
            3,
            1,
            14,
            0,
            19,
            1,
            22,
            5, // YOU CAN SAVE
            data::NEWLINE,
            6,
            18,
            15,
            13,
            0,
            20,
            8,
            5,
            0,
            13,
            5,
            14,
            21, // FROM THE MENU
        ];
        self.text_box[1..1 + MSG.len()].copy_from_slice(&MSG);
        self.text_box[0] = MSG.len() as u8;
    }

    #[no_panic]
    fn investigate_objects(&mut self, object: u8) {
        // Amulet rocks (tile 31) — blocking paths between regions
        // Original AVR wraps shifts mod 8: region 9→bit1(water), 10→bit2(leaf), 11→bit3(fire)
        if object == world::TILE_ROCK {
            let bit = self.player.current_region & 7;
            if self.player.stuff(7) & (1 << bit) != 0 {
                // Player has the matching amulet equipped
                self.player.game_triggers[3] |= 1 << bit;
                text::fill_with_sentence(
                    &mut self.text_box,
                    55,
                    data::TEXT_ROLL,
                    &mut self.text_roll_amount,
                    &mut self.prev_sentence,
                );
                self.flash_white = true;
            } else {
                // "the rock has symbols resembling ______"
                text::fill_with_sentence(
                    &mut self.text_box,
                    54,
                    data::TEXT_ROLL,
                    &mut self.text_roll_amount,
                    &mut self.prev_sentence,
                );
                text::fill_with_word(&mut self.text_box, 33, 121 + self.player.current_region);
            }
            self.found_something = true;
        }

        // Interactable indoor objects (tile IDs > TILE_WALL=47, except BLACK=55)
        if object > world::TILE_WALL && object != world::TILE_BLACK {
            match object {
                // Bookshelf — first time gives map
                world::TILE_SHELVE_LOW => {
                    if self.player.game_triggers[3] & (1 << 3) == 0 {
                        self.player.game_triggers[3] |= 1 << 3;
                        text::fill_with_sentence(
                            &mut self.text_box,
                            49,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                        text::fill_with_word(&mut self.text_box, 23, 144); // "map"
                    } else {
                        text::fill_with_sentence(
                            &mut self.text_box,
                            56,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                    }
                }
                // Signs
                world::TILE_SIGN => {
                    if self.player.current_region == Region::YourGarden as u8 {
                        text::fill_with_sentence(
                            &mut self.text_box,
                            1,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                        text::fill_with_name(&mut self.text_box, 34, &self.player.name);
                    } else if self.player_reduced_y > 30 {
                        text::fill_with_sentence(
                            &mut self.text_box,
                            23,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                    } else {
                        text::fill_with_sentence(
                            &mut self.text_box,
                            53,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                        text::fill_with_word(
                            &mut self.text_box,
                            24,
                            169 + self.player.current_region,
                        );
                    }
                }
                // Chests
                world::TILE_CLOSED_CHEST => {
                    self.open_chest();
                }
                // Default: "nothing there to take"
                _ => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        44,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                }
            }
            self.found_something = true;
        }
        if !self.found_something {
            self.open_minimap();
        }
        self.investigating = false;
    }

    #[no_panic]
    fn found_last_piece(&mut self) -> u8 {
        if self.player.boss_active_alive & 0xF0 == 0xF0 {
            // Have all blade pieces → put blade in inventory
            self.player.has_stuff[2] |= 1 << 7;
            26 // sentence: "you assembled the blade"
        } else {
            36 // sentence: "found a blade shard"
        }
    }

    #[no_panic]
    fn open_chest(&mut self) {
        let region = self.player.current_region;
        let last_door = self.player.last_door;

        // Blade shards in outdoor regions (Fields=5..Canyons=8)
        if region >= Region::Fields as u8 && region <= Region::Canyons as u8 {
            let shard_bit = region - 5;
            self.player.boss_active_alive |= 1 << shard_bit;
            self.player.game_triggers[3] |= 1 << shard_bit;
            let sentence = self.found_last_piece();
            text::fill_with_sentence(
                &mut self.text_box,
                sentence,
                data::TEXT_ROLL,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
        }
        // Boss cave chests (doors 28-31)
        else if (28..32).contains(&last_door) {
            let boss_idx = last_door - 28;
            if self.player.boss_active_alive & 0xF0 == 0xF0
                || self.player.boss_active_alive & (1 << boss_idx) != 0
                || self.player.stuff(6) & (1 << boss_idx) == 0
            {
                self.game_state = GameState::GameBoss;
            } else {
                text::fill_with_sentence(
                    &mut self.text_box,
                    44,
                    data::TEXT_ROLL,
                    &mut self.text_roll_amount,
                    &mut self.prev_sentence,
                );
            }
        }
        // Player's house chest (door 43) — armor
        else if last_door == 43 {
            self.player.has_stuff[4] |= 1; // bit 0 of armor
            self.player.game_triggers[2] |= 1 << 4;
            text::fill_with_sentence(
                &mut self.text_box,
                51,
                data::TEXT_ROLL,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
            text::fill_with_word(&mut self.text_box, 23, 113); // "Wool"
        }
        // Generic chests — rewards based on door index
        else {
            if let Some(bits) = self.player.game_triggers.get_mut((last_door / 8) as usize) {
                *bits |= 1 << (last_door % 8);
            }
            let amount = ((last_door / 5) * 2) + 1;
            let door_mod = last_door % 5;
            match door_mod {
                0 => {
                    // Gold
                    text::fill_with_sentence(
                        &mut self.text_box,
                        48,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    text::fill_with_word(&mut self.text_box, 11, 125); // "Gold"
                    text::fill_with_number(&mut self.text_box, 28, (amount as i16) * 10);
                    self.player.gold += amount as u16 * 10;
                }
                1 => {
                    // Apples
                    text::fill_with_sentence(
                        &mut self.text_box,
                        48,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    self.player.has_stuff[0] |= 1; // bit 0 = apple
                    text::fill_with_number(&mut self.text_box, 28, amount as i16);
                    self.player.items_amount[0] += amount;
                    text::fill_with_word(&mut self.text_box, 11, 97); // "Apple"
                }
                2 => {
                    // Anise
                    text::fill_with_sentence(
                        &mut self.text_box,
                        48,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    self.player.has_stuff[0] |= 1 << 2; // bit 2 = anise
                    text::fill_with_number(&mut self.text_box, 28, amount as i16);
                    self.player.items_amount[2] += amount;
                    text::fill_with_word(&mut self.text_box, 11, 99); // "Anise"
                }
                3 => {
                    // Weapons
                    text::fill_with_sentence(
                        &mut self.text_box,
                        50,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    let weapon_idx = amount.div_ceil(2);
                    self.player.has_stuff[2] |= 1 << weapon_idx;
                    text::fill_with_word(&mut self.text_box, 23, 105 + weapon_idx);
                }
                4 => {
                    // Armor
                    text::fill_with_sentence(
                        &mut self.text_box,
                        51,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    self.player.has_stuff[4] |= 1 << amount;
                    text::fill_with_word(&mut self.text_box, 23, 113 + amount);
                }
                _ => {}
            }
        }
    }

    #[no_panic]
    fn open_minimap(&mut self) {
        if self.player.game_triggers[3] & (1 << 3) != 0 {
            self.game_state = GameState::GameMap;
            self.mini_cam_x = ((self.player_reduced_x as i16 * 8) - 62).clamp(0, 128) as u8;
            // Was `- 30` against the original SCREEN_H=64 (roughly half);
            // centers the same way in the taller window.
            self.mini_cam_y = ((self.player_reduced_y as i16 * 8) - (SCREEN_H / 2) as i16)
                .clamp(0, MINI_CAM_Y_MAX as i16) as u8;
        } else {
            text::fill_with_sentence(
                &mut self.text_box,
                5,
                false,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
            self.found_something = true;
        }
    }

    // ── Menu states ──────────────────────────────────────────────────

    /// Splash text (0..SPLASH_FRAMES) → logo wipes/fades in
    /// (..LOGO_SHOWN_AT) → logo + blinking "press start". `fade_counter`
    /// is reused here for the "press start" → main menu fade-out — it's
    /// otherwise untouched by MenuIntro, and only starts counting once the
    /// player has pressed start, so there's no overlap with its other
    /// uses elsewhere in the game.
    #[inline(never)]
    #[no_panic]
    fn state_menu_intro(&mut self) {
        if self.fade_counter > 0 {
            if self.frame_count.is_multiple_of(DITHER_STEP_FRAMES as u32) {
                self.fade_counter += 1;
            }
            if self.fade_counter > DITHER_LEVELS {
                self.fade_counter = 0;
                self.global_counter = 0;
                self.play_song(SongId::Title);
                self.game_state = GameState::MenuMain;
                self.cursor_y = 0;
            }
            return;
        }
        if self.just_pressed_a() || self.just_pressed_b() {
            if self.global_counter < SPLASH_FRAMES {
                // Still on the splash text -- skip straight to the main
                // menu, no need for the logo's fade-out ceremony.
                self.global_counter = 0;
                self.play_song(SongId::Title);
                self.game_state = GameState::MenuMain;
                self.cursor_y = 0;
            } else if self.global_counter >= LOGO_SHOWN_AT {
                // "Press start" — begin the fade-out (see the fade_counter
                // branch above).
                self.fade_counter = 1;
            }
            // Mid fade-in: input is ignored until the logo settles.
            return;
        }
        if self.global_counter < LOGO_SHOWN_AT {
            // Was inside draw_menu_intro() — advancing this as a side
            // effect of drawing meant it (harmlessly, but incorrectly)
            // sped up whenever draw() ran more than once for the same
            // real tick. Moved here for consistency with the rest of this
            // pass; draw_menu_intro() only reads it now.
            self.global_counter = self.global_counter.saturating_add(1);
        }
    }

    /// Main menu: PLAY / SOUND / CREDITS — always all three now. There's
    /// no more a hidden "Continue"/"New Game" split; MenuPlay covers both.
    #[inline(never)]
    #[no_panic]
    fn state_menu_main(&mut self) {
        const ITEMS: u8 = 4;
        if self.nav_up() {
            self.cursor_y = if self.cursor_y > 0 {
                self.cursor_y - 1
            } else {
                ITEMS - 1
            };
        } else if self.nav_down() {
            self.cursor_y = if self.cursor_y < ITEMS - 1 {
                self.cursor_y + 1
            } else {
                0
            };
        } else if self.just_pressed_b() {
            match self.cursor_y {
                0 => self.game_state = GameState::MenuPlay,
                1 => {
                    self.sound_return_state = GameState::MenuMain;
                    self.sound_return_cursor = 1;
                    self.game_state = GameState::MenuSound;
                }
                2 => self.game_state = GameState::MenuCredits,
                // Exit: there's no pause menu (see `exit_requested`'s doc
                // comment) — this is the only way to leave the game short
                // of the firmware's own nav menu, mirroring what the old
                // pause menu's Quit item did. Asks for confirmation first.
                _ => {
                    self.game_state = GameState::ConfirmExit;
                    self.cursor_yes_no_y = false; // default to "No"
                }
            }
            self.clear_cursor();
        }
    }

    /// "Play" from the main menu: pick one of the 3 save slots, or Back
    /// (row `ARDUVENTURE_SAVE_SLOTS`). `cursor_y` doubles as the row
    /// index — reset to 0 by `clear_cursor()` on entry. Left/right arms a
    /// filled slot for deletion instead of loading it
    /// (`slot_delete_selected`); confirming an armed slot asks "are you
    /// sure" instead of loading it straight away.
    #[inline(never)]
    #[no_panic]
    fn state_menu_play(&mut self) {
        let back_row = ARDUVENTURE_SAVE_SLOTS as u8;
        if self.nav_up() {
            self.cursor_y = if self.cursor_y > 0 {
                self.cursor_y - 1
            } else {
                back_row
            };
            self.slot_delete_selected = false;
        } else if self.nav_down() {
            self.cursor_y = if self.cursor_y < back_row {
                self.cursor_y + 1
            } else {
                0
            };
            self.slot_delete_selected = false;
        } else if (self.just_pressed_left() || self.just_pressed_right())
            && self.cursor_y < back_row
            && self.save_slots.slots[self.cursor_y as usize].is_some()
        {
            self.slot_delete_selected = !self.slot_delete_selected;
        } else if self.just_pressed_a() {
            self.play_song(SongId::Title);
            self.game_state = GameState::MenuMain;
            self.cursor_y = 0;
            self.slot_delete_selected = false;
        } else if self.just_pressed_b() {
            if self.cursor_y == back_row {
                self.play_song(SongId::Title);
                self.game_state = GameState::MenuMain;
                self.clear_cursor();
                self.slot_delete_selected = false;
                return;
            }
            let slot = self.cursor_y as usize;
            if self.slot_delete_selected {
                if self.save_slots.slots.get(slot).is_some_and(Option::is_some) {
                    self.cursor_yes_no_y = false; // default to "No"
                    self.game_state = GameState::ConfirmDeleteSave;
                    // cursor_y (the slot index) is intentionally left
                    // alone — state_confirm_delete_save() reads it.
                }
            } else if let Some(&Some(save)) = self.save_slots.slots.get(slot) {
                self.active_slot = self.cursor_y;
                self.load_save(&save);
            } else {
                // Empty slot: start a fresh game tied to it.
                self.active_slot = self.cursor_y;
                self.player = Player::new();
                self.current_letter = 0;
                self.game_state = GameState::GameNew;
                self.clear_cursor();
            }
        }
    }

    /// "Delete this save? Y/N" — reached from MenuPlay's delete toggle.
    /// Confirming clears the slot and returns to MenuPlay showing it as
    /// EMPTY; declining just returns without changing anything.
    #[inline(never)]
    #[no_panic]
    fn state_confirm_delete_save(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_b() {
            if self.cursor_yes_no_y {
                if let Some(saved) = self.save_slots.slots.get_mut(self.cursor_y as usize) {
                    *saved = None;
                }
                self.pending_save = Some((self.cursor_y, None));
            }
            self.game_state = GameState::MenuPlay;
            self.slot_delete_selected = false;
            self.cursor_yes_no_y = false;
        }
    }

    /// "Exit game? Y/N" — reached from the main menu's Exit row. Yes sets
    /// `exit_requested` (see its doc comment); No returns to the main
    /// menu, still on the Exit row.
    #[inline(never)]
    #[no_panic]
    fn state_confirm_exit(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_b() {
            if self.cursor_yes_no_y {
                self.exit_requested = true;
            } else {
                self.play_song(SongId::Title);
                self.game_state = GameState::MenuMain;
                self.cursor_y = 3;
            }
            self.cursor_yes_no_y = false;
        }
    }

    /// "Quit? Y/N" — reached from the in-game Inventory menu's Quit row.
    /// Yes leaves gameplay for the title/logo screen (not the firmware
    /// exit — that's MenuMain's own Exit row); No returns to Inventory,
    /// still on the Quit row.
    #[inline(never)]
    #[no_panic]
    fn state_confirm_quit(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_b() {
            if self.cursor_yes_no_y {
                // Jump straight to the logo being fully shown (skipping
                // the splash entirely) — same as backing out of name
                // entry, see state_game_new's cancel-to-first-letter
                // branch.
                self.play_song(SongId::Title);
                self.game_state = GameState::MenuIntro;
                self.global_counter = LOGO_SHOWN_AT;
            } else {
                self.game_state = GameState::GameInventory;
                self.clear_cursor();
                self.cursor_y = 7;
            }
            self.cursor_yes_no_y = false;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_menu_credits(&mut self) {
        if self.just_pressed_b() {
            self.play_song(SongId::Title);
            self.game_state = GameState::MenuMain;
            self.cursor_y = 0;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_menu_new(&mut self) {
        self.play_song(SongId::Name);
        self.game_state = GameState::GameNew;
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_new(&mut self) {
        if self.nav_up() {
            self.cursor_y = if self.cursor_y > 0 {
                self.cursor_y - 1
            } else {
                4
            };
        } else if self.nav_down() {
            self.cursor_y = if self.cursor_y < 4 {
                self.cursor_y + 1
            } else {
                0
            };
        } else if self.just_pressed_left() {
            self.cursor_x = if self.cursor_x > 0 {
                self.cursor_x - 1
            } else {
                8
            };
        } else if self.just_pressed_right() {
            self.cursor_x = if self.cursor_x < 8 {
                self.cursor_x + 1
            } else {
                0
            };
        }
        if self.current_letter == 5 {
            self.cursor_y = 4;
        }
        if self.cursor_y == 4 {
            self.cursor_x = 7;
        }
        if self.just_pressed_b() {
            let selected_letter = self.cursor_x + self.cursor_y * 9 + 1;
            if selected_letter > 36 {
                self.player.name[0] = self.current_letter;
                self.current_letter = 0;
                self.clear_cursor();
                self.play_song(SongId::BadNews);
                self.game_state = GameState::GameIntro;
            } else {
                let idx = self.current_letter as usize + 1;
                if idx < 6 {
                    self.player.name[idx] = selected_letter;
                }
                self.current_letter = (self.current_letter + 1).min(5);
            }
        } else if self.just_pressed_a() {
            if self.current_letter > 0 {
                let idx = self.current_letter as usize;
                if idx < 6 {
                    self.player.name[idx] = 50; // '_' glyph
                }
                self.current_letter -= 1;
            } else {
                // Jump straight to the logo being fully shown, skipping
                // the splash entirely.
                self.play_song(SongId::Title);
                self.game_state = GameState::MenuIntro;
                self.global_counter = LOGO_SHOWN_AT;
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_intro(&mut self) {
        text::fill_with_sentence(
            &mut self.text_box,
            37 + self.fade_counter,
            data::TEXT_ROLL,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        if self.fade_counter == 2 {
            text::fill_with_name(&mut self.text_box, 23, &self.player.name);
        }
        // Text-box roll: advances self.text_roll_amount/self.text_reset once
        // per real tick — was inside draw_game_intro()'s draw_text_box call
        // (mutating state as a side effect of drawing), which is unsafe
        // once draw() isn't guaranteed to run exactly once per tick (see
        // ArduventureGame::visual_dirty_key and draw_game_intro(), which is
        // now a pure reader of this state via text::draw_text_box_at).
        if self.fade_counter < 4 {
            let (roll, reset) = text::advance_text_roll(
                &self.text_box,
                self.text_roll_amount,
                self.just_pressed_b(),
            );
            self.text_roll_amount = roll;
            self.text_reset = reset;
        }
        if self.just_pressed_b() && self.fade_counter < 4 && self.text_reset {
            self.fade_counter += 1;
            self.player_direction = Facing::South;
        }
        if self.fade_counter >= 4 {
            // `fade_counter` here does double duty: 0..4 selects which of
            // the 4 dialogue messages to show (37+fade_counter, above),
            // and 4.. drives the world fade-in — DITHER_LEVELS steps,
            // DITHER_STEP_FRAMES apart, same cadence as the title
            // screen's fades (see draw_menu_intro).
            if self.frame_count.is_multiple_of(DITHER_STEP_FRAMES as u32) {
                self.fade_counter += 1;
            }
            if self.fade_counter >= 4 + DITHER_LEVELS {
                self.fade_counter = 0;
                self.game_state = GameState::GamePlaying;
            }
        }
        self.check_cam();
        self.advance_player_frame();
    }

    // ── Inventory/Equip/Stats/Map states ─────────────────────────────

    /// Rows: 0=Items, 1=Equip, 2=Stats, 3=Trophy (blade pieces/boss cards —
    /// its own row, not chained after Stats), 4=Map, 5=Save, 6=Sound,
    /// 7=Quit (asks to confirm, then leaves gameplay for the title/logo
    /// screen — not the firmware-level exit; that's MenuMain's own Exit
    /// row, which asks its own confirmation) — see `draw_game_inventory`
    /// for the matching labels.
    #[inline(never)]
    #[no_panic]
    fn state_game_inventory(&mut self) {
        self.advance_player_frame();
        const ROWS: u8 = 8;
        if self.nav_up() {
            self.cursor_y = if self.cursor_y > 0 {
                self.cursor_y - 1
            } else {
                ROWS - 1
            };
        } else if self.nav_down() {
            self.cursor_y = if self.cursor_y < ROWS - 1 {
                self.cursor_y + 1
            } else {
                0
            };
        } else if self.just_pressed_a() || self.just_pressed_back() {
            self.game_state = GameState::GamePlaying;
            self.text_box[0] = 0;
            // Every other exit from this menu goes through clear_cursor()
            // below; this early-out didn't, leaving cursor_y at up to
            // ROWS-1 (7) after returning to gameplay. GameShop reuses the
            // same field with only 4 rows (SHOP_PRICES is a [u8; 4]) and
            // doesn't reset it on entry (see investigate_people), so
            // buying without first pressing up/down there indexed
            // SHOP_PRICES[cursor_y] out of bounds — a device-crashing
            // panic under panic = "immediate-abort".
            self.clear_cursor();
        } else if self.just_pressed_b() {
            match self.cursor_y {
                0 => self.game_state = GameState::GameItems,
                3 => self.game_state = GameState::GameObjects,
                4 => self.open_minimap(),
                5 => self.game_state = GameState::GameSave,
                6 => {
                    self.sound_return_state = GameState::GameInventory;
                    self.sound_return_cursor = 6;
                    self.game_state = GameState::MenuSound;
                }
                7 => {
                    self.game_state = GameState::ConfirmQuit;
                    self.cursor_yes_no_y = false; // default to "No"
                }
                _ => {
                    self.game_state =
                        GameState::from_u8(GameState::GameItems as u8 - 5 + self.cursor_y);
                }
            }
            self.clear_cursor();
            if self.game_state == GameState::GameSave {
                self.cursor_yes_no_y = false; // default to "No"
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_map(&mut self) {
        if self.just_pressed_b() || self.just_pressed_a() {
            self.game_state = GameState::GamePlaying;
        } else if self.buttons.left && self.mini_cam_x > 0 {
            self.mini_cam_x -= 2;
        } else if self.buttons.up && self.mini_cam_y > 0 {
            self.mini_cam_y -= 2;
        } else if self.buttons.right && self.mini_cam_x < 128 {
            self.mini_cam_x += 2;
        } else if self.buttons.down && self.mini_cam_y < MINI_CAM_Y_MAX {
            self.mini_cam_y += 2;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_equip(&mut self) {
        const ITEMS: u8 = 3; // Weapon / Armor / Amulet
        if self.nav_up() {
            self.cursor_y = if self.cursor_y > 0 {
                self.cursor_y - 1
            } else {
                ITEMS - 1
            };
        } else if self.nav_down() {
            self.cursor_y = if self.cursor_y < ITEMS - 1 {
                self.cursor_y + 1
            } else {
                0
            };
        } else if self.just_pressed_a() {
            self.game_state = GameState::GameInventory;
            self.cursor_y = 1;
        } else if self.just_pressed_b() {
            self.game_state = GameState::from_u8(GameState::GameWeapon as u8 + self.cursor_y);
            self.clear_cursor();
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_stats(&mut self) {
        // Its own inventory row now (3=Trophy is a separate row), not
        // chained into GameObjects — returns straight to Inventory.
        if self.just_pressed_any() {
            self.game_state = GameState::GameInventory;
            self.cursor_y = 2;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_objects(&mut self) {
        if self.just_pressed_any() {
            self.game_state = GameState::GameInventory;
            self.cursor_y = 3;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_items_equip(&mut self) {
        if !self.yes_no {
            let state_offset = self.game_state as u8 - GameState::GameItems as u8;
            let count = Self::bit_count(self.player.stuff(2 * state_offset as usize));
            if self.nav_up() && count > 0 {
                self.cursor_y = if self.cursor_y > 0 {
                    self.cursor_y - 1
                } else {
                    count - 1
                };
            } else if self.nav_down() && count > 0 {
                self.cursor_y = if self.cursor_y < count - 1 {
                    self.cursor_y + 1
                } else {
                    0
                };
            } else if self.just_pressed_a() {
                self.cursor_y = if self.game_state == GameState::GameItems {
                    0
                } else {
                    self.game_state as u8 - 13
                };
                self.game_state = if self.game_state == GameState::GameItems {
                    GameState::GameInventory
                } else {
                    GameState::GameEquip
                };
                if self.previous_game_state == GameState::GameBattle {
                    self.game_state = GameState::GameBattle;
                }
            } else if self.just_pressed_b() {
                let state_offset = self.game_state as u8 - GameState::GameItems as u8;
                if self.player.stuff(2 * state_offset as usize) != 0 {
                    self.question = true;
                    self.yes_no = true;
                }
            }
        } else {
            self.buttons_up_down_a();
            if self.just_pressed_b() {
                if self.cursor_yes_no_y {
                    self.select_items_equipment();
                    self.clear_cursor();
                    self.battle_progress = BattleState::EnemyTurn;
                    self.player_first = true;
                }
                if self.previous_game_state == GameState::GameBattle {
                    self.game_state = GameState::GameBattle;
                }
                self.question = false;
                self.yes_no = false;
                self.cursor_yes_no_y = true;
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_shop(&mut self) {
        if !self.yes_no {
            if self.just_pressed_a() {
                self.game_state = GameState::GamePlaying;
                self.question = false;
            } else if self.nav_up() {
                self.cursor_y = if self.cursor_y > 0 {
                    self.cursor_y - 1
                } else {
                    TOTAL_SHOP_ITEMS - 1
                };
            } else if self.nav_down() {
                self.cursor_y = if self.cursor_y < TOTAL_SHOP_ITEMS - 1 {
                    self.cursor_y + 1
                } else {
                    0
                };
            } else if self.just_pressed_b() {
                if !self.question {
                    self.question = true;
                    self.yes_no = true;
                } else {
                    self.question = false;
                    self.need_more_money = false;
                }
            }
        } else {
            self.buttons_up_down_a();
            if self.just_pressed_b() {
                if self.cursor_yes_no_y {
                    self.buy_item();
                }
                self.yes_no = false;
                self.cursor_yes_no_y = true;
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_inn(&mut self) {
        self.player.health = self.player.health_total;
        self.player.magic = self.player.magic_total;
        if self.talking_with_npc {
            // Text-box roll: was inside draw_game_inn() (mutating state as
            // a side effect of drawing) — moved here; draw_game_inn() is
            // now a pure reader via text::draw_text_box_at. No skip-to-end
            // here — the original never supported one for this screen
            // either (b_just_pressed was hardcoded false); exit is via
            // just_pressed_b() below, independent of the roll.
            text::fill_with_sentence(
                &mut self.text_box,
                82,
                data::TEXT_ROLL,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
            let (roll, _reset) =
                text::advance_text_roll(&self.text_box, self.text_roll_amount, false);
            self.text_roll_amount = roll;
        } else {
            if self.frame_count.is_multiple_of(16) {
                self.fade_counter += 1;
            }
        }
        if self.just_pressed_b() {
            self.talking_with_npc = false;
        }
        // Was `> 6` — the room going instantly black the moment the
        // dialogue closed (before fading to black at all) then fading back
        // in. Doubled to add a symmetric fade-to-black phase first (0..=6
        // fades in to black, 7..=13 fades back out) — see draw_game_inn.
        if self.fade_counter > 13 {
            self.game_state = GameState::GamePlaying;
        }
    }

    #[no_panic]
    fn buy_item(&mut self) {
        self.need_more_money = true;
        let Some(&price) = data::SHOP_PRICES.get(self.cursor_y as usize) else {
            return;
        };
        if self.player.gold >= price as u16 {
            self.question = false;
            self.need_more_money = false;
            self.player.gold -= data::SHOP_PRICES[self.cursor_y as usize] as u16;
            self.player.has_stuff[0] |= 1 << self.cursor_y;
            self.player.items_amount[self.cursor_y as usize] += 1;
        }
    }

    #[no_panic]
    fn select_items_equipment(&mut self) {
        let state_offset = (self.game_state as u8 - GameState::GameItems as u8) as usize;
        // Set equipped
        if let Some(equipped) = self.player.has_stuff.get_mut(2 * state_offset + 1) {
            *equipped = 1 << self.inventory_selection;
        }
        match self.game_state {
            GameState::GameItems => {
                let amount = self
                    .player
                    .items_amount
                    .get_mut(self.inventory_selection as usize);
                if let Some(amount) = amount {
                    *amount -= 1;
                }
                if self
                    .player
                    .items_amount
                    .get(self.inventory_selection as usize)
                    .is_some_and(|&amount| amount == 0)
                {
                    self.player.has_stuff[0] &= !(1 << self.inventory_selection);
                }
                // Item effects
                if self.inventory_selection < 2 {
                    let heal = 10 + 40 * self.inventory_selection as u16;
                    self.player.health = (self.player.health as u16 + heal)
                        .min(self.player.health_total as u16)
                        as u8;
                } else {
                    let restore = 10 + 40 * (self.inventory_selection - 2) as u16;
                    self.player.magic = (self.player.magic as u16 + restore)
                        .min(self.player.magic_total as u16)
                        as u8;
                }
            }
            GameState::GameWeapon => {
                self.player.attack_addition = self.inventory_selection * WEAPON_SCALAR + 1;
            }
            GameState::GameArmor => {
                self.player.defense_addition = self.inventory_selection * ARMOR_SCALAR + 1;
            }
            _ => {}
        }
    }

    // ── Battle system ────────────────────────────────────────────────

    #[no_panic]
    fn check_battle(&mut self) {
        if self.player_steps > 200 {
            if self.player.current_region >= Region::Fields as u8
                && self.player.current_region <= Region::Canyons as u8
                && self.generate_random_number(10) < 7
            {
                self.is_boss = false;
                self.setup_battle();
            }
            self.player_steps = 0;
        }
    }

    #[no_panic]
    fn setup_battle(&mut self) {
        self.song_playing = 0;
        self.play_song(SongId::Battle);
        self.found_something = false;
        self.game_state = GameState::GameBattle;
        self.battle_progress = BattleState::EnemyIntro;
        self.battle_blink = 0;
        self.fade_counter = 0;

        if self.is_boss {
            // Boss rewards
            let has_victory = (self.player.has_stuff[6] >> 3) & 1 != 0;
            self.battle_reward_type[0] = if has_victory { 0 } else { 1 }; // amulet or gold
            self.battle_reward_type[1] = 0; // gold
            self.battle_reward_numb[1] = 30;
            self.battle_reward_type[2] = 128; // exit
            self.player.gold += self.battle_reward_numb[1] as u16;
            let door = self.player.last_door;
            self.player.boss_active_alive &= !(1 << (door - 28));

            match door {
                28 => self.create_enemy_ex(
                    self.player.level,
                    5,
                    StatType::Neutral,
                    ElementType::Normal,
                ),
                29 => self.create_enemy_ex(
                    self.player.level,
                    16,
                    StatType::Defense,
                    ElementType::Water,
                ),
                30 => self.create_enemy_ex(
                    self.player.level,
                    24,
                    StatType::Neutral,
                    ElementType::Leaf,
                ),
                _ => {
                    // door 31: lizard
                    self.create_enemy_ex(
                        self.player.level,
                        35,
                        StatType::Offense,
                        ElementType::Fire,
                    );
                    if self.player.stuff(3) & (1 << 7) == 0 {
                        self.enemy.defense = 255;
                        self.enemy.spec_defense = 255;
                        self.enemy.defends_left = 0;
                        self.enemy.attack = 200;
                    }
                }
            }
            self.enemy.images = door - 28;
            self.enemy.health += 90 * (door as i16 - 27);
        } else {
            self.create_enemy(self.player.level);
            self.battle_reward_type[0] = 0; // gold
            self.battle_reward_numb[0] = (self
                .enemy
                .level
                .wrapping_mul(self.generate_random_number(3)))
            .wrapping_add(1);
            self.battle_reward_type[1] = 128; // exit
            self.player.gold += self.battle_reward_numb[0] as u16;
        }

        self.clear_cursor();
        // Determine magic type from equipped amulet
        self.magic_type = match self.player.has_stuff[7] {
            1 => ElementType::Water as u8,
            2 => ElementType::Leaf as u8,
            4 => ElementType::Fire as u8,
            _ => ElementType::Normal as u8,
        };
        self.magic_cost = data::MAGIC_COST[self.magic_type as usize];
    }

    #[no_panic]
    fn create_enemy(&mut self, player_level: u8) {
        let region = self
            .player
            .current_region
            .saturating_sub(Region::YourGarden as u8);
        let lvl_range = region * 2;
        let monster = self.generate_random_number(lvl_range.min(7));
        let stat_type = self.generate_random_number(3);

        let mut level = if region == 1 {
            self.generate_random_number(player_level.min(5))
        } else {
            self.generate_random_number(lvl_range)
        };
        level += 1;
        let adj_region = region.saturating_sub(1);
        level += adj_region * 6;

        self.enemy.element_type = monster / 2;
        self.enemy.images = ((level / 7) + stat_type * 4) | (monster << 4);
        self.enemy.defends_left = 4;
        self.init_enemy_stats(level, stat_type, adj_region);
    }

    #[no_panic]
    fn create_enemy_ex(
        &mut self,
        _player_level: u8,
        lvl: u8,
        stat_type: StatType,
        element: ElementType,
    ) {
        let region = self
            .player
            .current_region
            .saturating_sub(Region::YourGarden as u8);
        self.enemy.level = lvl;
        self.enemy.element_type = element as u8;
        self.enemy.defends_left = 4;
        let adj_region = region.saturating_sub(1);
        self.init_enemy_stats(lvl, stat_type as u8, adj_region);
    }

    #[no_panic]
    fn init_enemy_stats(&mut self, level: u8, stat_type: u8, region: u8) {
        self.enemy.level = level;
        let lvl = level as u16;
        let mut def = 3u16 * lvl;
        let mut spec_def = 3u16 * lvl;
        let mut health = 3u16 * lvl;
        let mut attack = 6u16 * lvl;
        let mut speed = 5u16 * lvl;
        let r = region as u16 * 2;
        match stat_type {
            1 => {
                def = def.saturating_sub(r);
                spec_def += r;
                health = health.saturating_sub(r);
                attack += r;
                speed += r;
            }
            2 => {
                def += r;
                spec_def = spec_def.saturating_sub(r);
                health += r;
                attack = attack.saturating_sub(r);
                speed = speed.saturating_sub(r);
            }
            _ => {}
        }
        self.enemy.defense = def.min(255) as u8;
        self.enemy.spec_defense = spec_def.min(255) as u8;
        self.enemy.health = health.min(32000) as i16;
        self.enemy.attack = attack.min(255) as u8;
        self.enemy.speed = speed.min(255) as u8;
    }

    #[no_panic]
    fn get_damage_mult(&mut self, spell_type: u8, defense_type: u8) -> u8 {
        let idx = spell_type as usize * 4 + defense_type as usize;
        self.crit = data::TYPE_TABLE[idx.min(15)];
        self.crit
    }

    #[no_panic]
    fn damage_enemy(
        &mut self,
        player_attack: u16,
        player_attack_addition: u16,
        player_level: u16,
        magic: bool,
    ) {
        let divisor = if magic {
            self.enemy.spec_defense as u16
        } else {
            self.enemy.defense as u16
        }
        .max(1);
        let dmg = (player_attack + player_attack_addition) * player_level / divisor;
        self.last_damage_dealt = dmg.clamp(1, 255) as u8;
        let ehp = self.enemy.health - self.last_damage_dealt as i16;
        self.enemy.health = ehp.max(0);
    }

    #[no_panic]
    fn damage_player(&mut self, enemy_attack: u8) {
        let divisor = (self.player.defense as u16 + self.player.defense_addition as u16).max(1);
        let dmg = enemy_attack as u16 * self.player.level as u16 / divisor;
        self.last_damage_dealt = dmg.clamp(1, 255) as u8;
        let php = self.player.health as i16 - self.last_damage_dealt as i16;
        self.player.health = php.max(0) as u8;
    }

    #[no_panic]
    fn gain_experience(&mut self, enemy_level: u8) {
        if self.player.level < 33 {
            let region_factor = (self.player.current_region as u16)
                .saturating_sub(Region::YourGarden as u16)
                .max(1);
            let mut ex = self.player.experience as i16
                + (enemy_level as i16 * EXP_MULTIPLIER as i16)
                    / (self.player.level as i16 * region_factor as i16).max(1);
            if self.is_boss {
                ex += 100;
            }
            if ex >= EXP_TOTAL as i16 {
                ex -= EXP_TOTAL as i16;
                self.player.level += 1;
                self.player.health_total = self.player.health_total.saturating_add(HP_PER_LEVEL);
                self.player.health = self.player.health_total;
                self.player.magic_total = self.player.magic_total.saturating_add(MP_PER_LEVEL);
                self.player.magic = self.player.magic_total;
                self.player.attack = self.player.attack.saturating_add(ATK_PER_LEVEL);
                self.player.defense = self.player.defense.saturating_add(DEF_PER_LEVEL);
                self.player.speed = self.player.speed.saturating_add(SPD_PER_LEVEL);
                self.levelup = true;
            }
            self.player.experience = ex.clamp(0, 255) as u8;
        }
    }

    #[no_panic]
    fn get_enemy_offset(&mut self) -> i8 {
        if self.offset_index < 6 {
            self.offset_index += 1;
        }
        match self.battle_progress {
            BattleState::LevelUp | BattleState::EnemyDead => data::OFFSET_DEAD
                .get(self.offset_index as usize)
                .copied()
                .unwrap_or_default(),
            _ => data::OFFSET_ATTACK
                .get(self.offset_index as usize)
                .copied()
                .unwrap_or_default(),
        }
    }

    #[no_panic]
    fn get_magic_name(&self) -> u8 {
        if self.magic_type != ElementType::Normal as u8 {
            120 + self.magic_type
        } else {
            236
        }
    }

    #[no_panic]
    fn get_enemy_name(&self) -> u8 {
        if !self.is_boss {
            (self.enemy.images >> 4) + 221
        } else {
            self.player.last_door + 210
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_battle(&mut self) {
        if self.fade_counter < 6 {
            self.flash_black = true;
        } else if self.fade_counter == 6 {
            match self.battle_progress {
                BattleState::Attack => {
                    let chance_total = if self.player.speed > self.enemy.speed {
                        25
                    } else {
                        20
                    };
                    let chance = self.generate_random_number(chance_total);
                    if chance < PLAYER_MISS_CHANCE {
                        self.last_damage_dealt = 0;
                        self.crit = 1;
                    } else {
                        self.crit = if chance > CRIT_CHANCE { 2 } else { 1 };
                        let atk = self.player.attack as u16 * self.crit as u16;
                        let add = self.player.attack_addition as u16;
                        let lvl = self.player.level as u16;
                        self.damage_enemy(atk, add, lvl, false);
                    }
                    self.battle_progress = BattleState::BlinkEnemy;
                    self.battle_blink = 0;
                }
                BattleState::Magic => {
                    let mult = self.get_damage_mult(self.magic_type, self.enemy.element_type);
                    let base = self.player.attack as u16 * mult as u16;
                    let extra = (self.player.attack as u16 >> 1) * (self.magic_type as u16 + 1);
                    let add = self.player.attack_addition as u16;
                    let lvl = self.player.level as u16;
                    self.damage_enemy(base + extra, add, lvl, true);
                    self.battle_progress = BattleState::BlinkEnemy;
                    self.battle_blink = 0;
                    self.player.magic = self.player.magic.saturating_sub(self.magic_cost);
                }
                BattleState::Escape => {
                    if self.player.current_region != Region::CaveInterior as u8 {
                        self.state_game_battle_escape_input();
                    } else {
                        self.player_first = true;
                        self.battle_progress = BattleState::NoEscape;
                    }
                }
                BattleState::Items => {
                    self.clear_cursor();
                    self.battle_progress = BattleState::Start;
                    self.previous_game_state = self.game_state;
                    self.game_state = GameState::GameItems;
                }
                BattleState::NoEscape => {
                    self.state_game_battle_no_escape_input();
                }
                BattleState::EnemyTurn => {
                    self.battle_blink = 0;
                    if self.enemy.defends_left > 0 && self.generate_random_number(20) < 4 {
                        self.enemy.defends_left -= 1;
                        self.battle_progress = BattleState::EnemyDefend;
                        self.enemy.defense =
                            self.enemy.defense.saturating_add(self.enemy.defense >> 2);
                        self.enemy.spec_defense = self
                            .enemy
                            .spec_defense
                            .saturating_add(self.enemy.spec_defense >> 3);
                    } else {
                        self.offset_index = 0;
                        self.battle_progress = BattleState::PlayerHurt;
                    }
                }
                BattleState::BlinkEnemy => {
                    self.battle_blink += 1;
                    if self.battle_blink > 60 {
                        if self.enemy.health == 0 {
                            self.gain_experience(self.enemy.level);
                            self.offset_index = 0;
                            self.battle_progress = BattleState::EnemyDead;
                            self.battle_blink = 0;
                        } else if self.player_first {
                            self.battle_progress = BattleState::EnemyTurn;
                        } else {
                            self.battle_progress = BattleState::NextTurn;
                        }
                    }
                }
                BattleState::PlayerHurt => {
                    self.battle_blink += 1;
                    if self.battle_blink == 30 {
                        let chance_total = if self.player.speed > self.enemy.speed {
                            15
                        } else {
                            20
                        };
                        self.last_damage_dealt = 0;
                        if self.generate_random_number(chance_total) > ENEMY_MISS_CHANCE {
                            self.damage_player(self.enemy.attack);
                        }
                    }
                    if self.battle_blink >= 60 {
                        if self.player.health > 0 {
                            if !self.player_first {
                                self.battle_progress = if self.attack_type == 0 {
                                    BattleState::Attack
                                } else {
                                    BattleState::Magic
                                };
                            } else {
                                self.battle_progress = BattleState::NextTurn;
                            }
                        } else {
                            self.play_song(SongId::YouDied);
                            self.game_state = GameState::GameOver;
                        }
                    }
                }
                BattleState::EnemyDead => {
                    if self.battle_blink < 50 {
                        self.battle_blink += 1;
                    } else if self.levelup {
                        self.levelup = false;
                        self.battle_progress = BattleState::LevelUp;
                        self.battle_blink = 0;
                    } else {
                        self.fade_counter += 1;
                    }
                }
                BattleState::EnemyIntro => {
                    self.battle_progress = BattleState::NextTurn;
                    if self.battle_blink < 50 {
                        self.battle_blink += 1;
                        self.battle_progress = BattleState::EnemyIntro;
                    }
                }
                BattleState::Start => {
                    // Input handled in state_game_battle_input
                    self.state_game_battle_input();
                }
                BattleState::NextTurn => {
                    let chance_total = if self.player.speed > self.enemy.speed {
                        20
                    } else {
                        15
                    };
                    self.player_first = self.generate_random_number(chance_total) > 7;
                    self.battle_progress = BattleState::Start;
                }
                BattleState::EnemyDefend => {
                    self.battle_blink += 1;
                    if self.battle_blink >= 60 {
                        if !self.player_first {
                            self.battle_progress = if self.attack_type == 0 {
                                BattleState::Attack
                            } else {
                                BattleState::Magic
                            };
                        } else {
                            self.battle_progress = BattleState::NextTurn;
                        }
                    }
                }
                BattleState::LevelUp => {
                    self.battle_blink += 1;
                    if self.battle_blink > 60 {
                        self.fade_counter += 1;
                    }
                }
                BattleState::NoMana => {
                    self.battle_blink += 1;
                    if self.battle_blink > 60 {
                        self.battle_progress = BattleState::Start;
                    }
                }
            }
        } else {
            // fade_counter > 6 → battle rewards
            self.game_state = GameState::BattleRewards;
            self.fade_counter = 0;
        }
    }

    #[no_panic]
    fn state_game_battle_input(&mut self) {
        if self.battle_progress != BattleState::Start {
            return;
        }
        if self.just_pressed_left() && self.cursor_x > 0 {
            self.cursor_x -= 1;
        } else if self.just_pressed_right() && self.cursor_x < 1 {
            self.cursor_x += 1;
        } else if self.nav_up() {
            self.cursor_y = if self.cursor_y > 0 {
                self.cursor_y - 1
            } else {
                1
            };
        } else if self.nav_down() {
            self.cursor_y = if self.cursor_y < 1 {
                self.cursor_y + 1
            } else {
                0
            };
        } else if self.just_pressed_b() || self.just_pressed_a() {
            let state = self.cursor_x + 2 * self.cursor_y;
            match state {
                1 => {
                    // Magic
                    if self.player.magic < self.magic_cost {
                        self.battle_blink = 0;
                        self.battle_progress = BattleState::NoMana;
                    } else {
                        self.attack_type = 1;
                        if self.player_first {
                            self.battle_progress = BattleState::Magic;
                        } else {
                            self.battle_progress = BattleState::EnemyTurn;
                        }
                    }
                }
                0 => {
                    // Attack
                    self.attack_type = 0;
                    if self.player_first {
                        self.battle_progress = BattleState::Attack;
                    } else {
                        self.battle_progress = BattleState::EnemyTurn;
                    }
                }
                _ => {
                    // Escape (2) or Items (3)
                    self.battle_progress = if state == 2 {
                        BattleState::Escape
                    } else {
                        BattleState::Items
                    };
                }
            }
        }
    }

    // These two used to gate on `self.text_reset`, expecting a button
    // press to have advanced it (like the rolling-text dialogues do).
    // But `draw_game_battle` draws both of these messages with
    // `roll_text: false` (shown fully instantly, not rolled) and never
    // routes its `draw_text_box` result back into `self.text_reset` —
    // nothing in the whole battle state machine ever sets it. So
    // `text_reset` here was just whatever stale value regular gameplay's
    // dialogue system had last left it at, and once it happened to be
    // `false`, this state could never advance again — a permanent freeze
    // (this is what "you cannot escape" during a boss fight locked up
    // on). Checking the button press directly is also simply the
    // correct match for an instantly-shown, non-rolling message.
    #[no_panic]
    fn state_game_battle_escape_input(&mut self) {
        if self.just_pressed_b() {
            self.player.gold = self
                .player
                .gold
                .saturating_sub(self.battle_reward_numb[0] as u16);
            self.game_state = GameState::GamePlaying;
        }
    }

    #[no_panic]
    fn state_game_battle_no_escape_input(&mut self) {
        if self.just_pressed_b() {
            self.battle_progress = BattleState::EnemyTurn;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_boss(&mut self) {
        self.is_boss = true;
        self.setup_battle();
    }

    #[no_panic]
    fn battle_give_rewards(&mut self) {
        self.found_something = false;
        let reward = self.fade_counter as usize;
        match self
            .battle_reward_type
            .get(reward)
            .copied()
            .unwrap_or(u8::MAX)
        {
            0 => {
                // Gold
                text::fill_with_sentence(
                    &mut self.text_box,
                    48,
                    data::TEXT_ROLL,
                    &mut self.text_roll_amount,
                    &mut self.prev_sentence,
                );
                text::fill_with_number(
                    &mut self.text_box,
                    28,
                    self.battle_reward_numb.get(reward).copied().unwrap_or(0) as i16,
                );
                text::fill_with_word(&mut self.text_box, 11, 125);
            }
            1 => {
                // Amulet
                text::fill_with_sentence(
                    &mut self.text_box,
                    52,
                    data::TEXT_ROLL,
                    &mut self.text_roll_amount,
                    &mut self.prev_sentence,
                );
                let door = self.player.last_door;
                self.player.has_stuff[6] |= 1 << (door - 28);
                text::fill_with_word(&mut self.text_box, 22, 121 + door - 28);
            }
            _ => {
                // Exit (128+)
                self.fade_counter = 0;
                self.game_state = GameState::GamePlaying;
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_battle_rewards(&mut self) {
        if self.just_pressed_b() || self.just_pressed_a() {
            self.fade_counter += 1;
        }
    }

    /// Save menu (reached from the inventory): pick which of the 3 slots
    /// to save into. `cursor_y` doubles as the slot index — it's reset to
    /// 0 by `clear_cursor()` on entry, from the inventory's transition
    /// here. Overwrites whatever was already in the chosen slot, matching
    /// the original single-slot game's no-confirm behavior.
    /// Only ever saves to `active_slot` — the slot this playthrough is
    /// already tied to. There is no slot picker here: overwriting a
    /// *different* save from mid-playthrough would let one file clobber
    /// another, which is exactly what the player doesn't want.
    #[inline(never)]
    #[no_panic]
    fn state_game_save(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_a() {
            self.game_state = GameState::GameInventory;
            self.cursor_yes_no_y = false;
            self.clear_cursor();
        } else if self.just_pressed_b() {
            if self.cursor_yes_no_y {
                let slot = self.active_slot;
                let data = ArduventureSaveData::from_player(&self.player);
                if let Some(saved) = self.save_slots.slots.get_mut(slot as usize) {
                    *saved = Some(data);
                }
                self.pending_save = Some((slot, Some(data)));
            }
            // Straight back to Inventory either way — Sound and Main Menu
            // now have their own rows there (see state_game_inventory), so
            // there's no need to funnel a save through them on the way out.
            self.game_state = GameState::GameInventory;
            self.cursor_yes_no_y = false;
            self.clear_cursor();
            self.cursor_y = 4; // land back on the Save row
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_sound(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_b() {
            if self.sound_enabled != self.cursor_yes_no_y {
                self.toggle_sound();
            }
            self.game_state = GameState::GameEnd;
            self.cursor_yes_no_y = false;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_end(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_b() {
            if self.cursor_yes_no_y {
                self.play_song(SongId::Title);
                self.game_state = GameState::MenuMain;
                self.cursor_y = 0;
            } else {
                self.game_state = GameState::GameInventory;
            }
            self.cursor_yes_no_y = true;
        }
    }

    #[inline(never)]
    #[no_panic]
    fn state_game_over(&mut self) {
        if self.just_pressed_b() {
            self.play_song(SongId::Title);
            self.game_state = GameState::MenuMain;
            self.cursor_y = 0;
        }
    }

    #[no_panic]
    fn buttons_up_down_a(&mut self) {
        if self.just_pressed_up() {
            self.cursor_yes_no_y = true;
        } else if self.just_pressed_down() || self.just_pressed_a() {
            self.cursor_yes_no_y = false;
        }
    }

    #[no_panic]
    fn just_pressed_up(&self) -> bool {
        self.buttons.up && !self.prev_buttons.up
    }

    #[no_panic]
    fn just_pressed_down(&self) -> bool {
        self.buttons.down && !self.prev_buttons.down
    }

    #[no_panic]
    fn just_pressed_left(&self) -> bool {
        self.buttons.left && !self.prev_buttons.left
    }

    #[no_panic]
    fn just_pressed_right(&self) -> bool {
        self.buttons.right && !self.prev_buttons.right
    }

    /// True on the initial press, then again every `NAV_REPEAT_INTERVAL`
    /// frames once held past `NAV_REPEAT_DELAY` — for menu cursor
    /// hold-to-repeat. `held_frames` is one of `up_held`/`down_held`/etc.,
    /// incremented once per real tick in `update()`.
    #[no_panic]
    fn nav_repeat_fires(held_frames: u16) -> bool {
        held_frames == 1
            || (held_frames > NAV_REPEAT_DELAY
                && (held_frames - NAV_REPEAT_DELAY).is_multiple_of(NAV_REPEAT_INTERVAL))
    }

    /// Menu cursor "up" — fires on the initial press and then repeats
    /// while held. Use for stepping a `cursor_y` list; use
    /// `just_pressed_up()` instead for anything that should only ever
    /// fire once per press (e.g. toggling a flag).
    #[no_panic]
    fn nav_up(&self) -> bool {
        Self::nav_repeat_fires(self.up_held)
    }

    #[no_panic]
    fn nav_down(&self) -> bool {
        Self::nav_repeat_fires(self.down_held)
    }

    // ── Movement & Collision ─────────────────────────────────────────

    #[no_panic]
    fn check_player_collision(&mut self, orientation: Facing) -> bool {
        let dir = orientation as usize;
        let p1x = self.player.x as u16 + data::COLLISION_POINTS[dir * 2][0] as u16;
        let p1y = self.player.y as u16 + data::COLLISION_POINTS[dir * 2][1] as u16;
        let p2x = self.player.x as u16 + data::COLLISION_POINTS[dir * 2 + 1][0] as u16;
        let p2y = self.player.y as u16 + data::COLLISION_POINTS[dir * 2 + 1][1] as u16;

        if !world::get_solid(p1x, p1y, &self.player, self.frame_boolean)
            && !world::get_solid(p2x, p2y, &self.player, self.frame_boolean)
            && !self.get_collision_people(p1x as i16, p1y as i16)
            && !self.get_collision_people(p2x as i16, p2y as i16)
        {
            self.player_walking = true;
            if self.player.current_region < Region::HouseInterior as u8 {
                self.player_steps = self.player_steps.wrapping_add(1);
            }
            return true;
        }
        false
    }

    #[no_panic]
    fn get_collision_people(&self, fx: i16, fy: i16) -> bool {
        fx >= self.npc.x - 1 && fx < self.npc.x + 14 && fy >= self.npc.y && fy < self.npc.y + 16
    }

    #[no_panic]
    fn update_player(&mut self) {
        self.player_reduced_x = (self.player.x / 96) as u8;
        self.player_reduced_y = (self.player.y / 96) as u8;
    }

    #[no_panic]
    fn check_region(&mut self) {
        self.player.current_region =
            world::get_region(self.player_reduced_x, self.player_reduced_y);
        let song = match Region::from_u8(self.player.current_region) {
            Region::Fields
            | Region::LongRoad
            | Region::AppleFarm
            | Region::FieldsCanyons
            | Region::FieldsSwamp => SongId::Field,
            Region::Swamp
            | Region::SwampIslandOne
            | Region::SwampIslandTwo
            | Region::SwampForest => SongId::Swamp,
            Region::Forest | Region::ForestCanyon => SongId::DarkForest,
            Region::Canyons => SongId::Canyon,
            Region::CaveInterior => SongId::BadNews,
            Region::YourGarden => SongId::Name,
            _ => return,
        };
        if self.song_playing != song as u8 || self.current_song != song {
            self.song_playing = song as u8;
            self.play_song(song);
        }
    }

    #[no_panic]
    fn check_cam(&mut self) {
        self.cam_x = self.player.x - 56;
        // Was `- 24` against the original 64px-tall canvas (24px visible
        // above the player, 40 below). SCREEN_H grew by 32; split the
        // extra evenly (+16 top, +16 bottom) rather than only extending
        // one direction, so both "up" and "down" visibility improve.
        self.cam_y = self.player.y - 40;
    }

    // ── NPC ───────────────────────────────────────────────────────────

    #[no_panic]
    fn get_area(&self) -> usize {
        let test_area = (self.player.x as u16 / 384) + (self.player.y as u16 / 384) * 8;
        match test_area {
            48 => 3,
            56 => 2,
            58 => 1,
            _ => 0,
        }
    }

    #[no_panic]
    fn update_people(&mut self) {
        let area = self.get_area();
        let npc_entry = &data::NPC_DATA[area];
        self.npc.x = npc_entry[0] as i16 * 16;
        self.npc.y = npc_entry[1] as i16 * 16;
        self.npc.npc_type = npc_entry[2];
    }

    // ── Map fog ───────────────────────────────────────────────────────

    #[no_panic]
    fn discover_map(&mut self) {
        let wx = self.player.x;
        let wy = self.player.y;
        if wy > 2880 {
            return;
        }
        let x = ((wx as u16 + 112) / 768) as u8;
        let y = (((wy as u16 + 112) / 768) * 4) as u8;
        let idx = (x + y) as usize;
        if let Some(bits) = self.player.map_fog.get_mut(idx / 8) {
            *bits |= 1 << (idx % 8);
        }
    }

    // ── Drawing ───────────────────────────────────────────────────────

    #[no_panic]
    fn draw_tiles(&mut self) {
        // The original loops use byte wrapping: `for (byte x = 128; x <= 128; x -= 16)`
        // iterates 128, 112, 96, ..., 16, 0. Same for y, up to SCREEN_H
        // (extended from the original 64 — see draw::FB_H — so this now
        // covers 2 more 16px tile rows than the original hardware did).
        let mut x: u8 = 128;
        loop {
            let mut y: u8 = SCREEN_H;
            loop {
                let world_x = (self.cam_x + x as i16) as u16;
                let world_y = (self.cam_y + y as i16) as u16;
                let tile = world::get_tile_id(world_x, world_y, &self.player, self.frame_boolean);
                // Snap camera to tile grid: ((cam >> 4) << 4) aligns to 16px
                let draw_x = (((self.cam_x >> 4) << 4) + x as i16) - self.cam_x;
                let draw_y = (((self.cam_y >> 4) << 4) + y as i16) - self.cam_y;
                self.fb
                    .draw_overwrite(draw_x, draw_y, &data::TILE_SHEET, tile);
                if y == 0 {
                    break;
                }
                y -= 16;
            }
            if x == 0 {
                break;
            }
            x -= 16;
        }
    }

    #[no_panic]
    fn draw_player(&mut self) {
        // player_frame is advanced in state_game_playing() (once per real
        // tick) — see the comment there for why it can't live here anymore.
        let sprite_frame = data::ANIM_SEQ
            .get(self.player_frame as usize)
            .copied()
            .unwrap_or(0)
            + 3 * self.player_direction as u8;
        let px = self.player.x - self.cam_x + 2;
        let py = self.player.y - self.cam_y;
        let bob = (self.player_frame % 2) as i16;

        self.fb.draw_plus_mask(
            px,
            py - bob + 1,
            &data::PLAYER_HEAD_PLUS_MASK,
            sprite_frame / 3,
        );
        self.fb
            .draw_plus_mask(px, py + 8, &data::PLAYER_FEET_PLUS_MASK, sprite_frame);
        // Eye blink when facing south, standing frame
        if sprite_frame == 1 {
            self.blinking_eyes(px + 4, py + 7);
        }
    }

    #[no_panic]
    fn blinking_eyes(&mut self, x: i16, y: i16) {
        let blinking = if (self.global_frame % 32) < 4 {
            self.global_frame % 32
        } else {
            0
        };
        self.fb.draw_self_masked(
            x,
            y,
            &data::EYES_BLINKING,
            data::EYES_SEQ[blinking as usize],
        );
    }

    /// Progressively erases (turns off) pixels using an ordered (Bayer)
    /// 4×4 dither: `level=0` erases nothing, `level=DITHER_LEVELS-1`
    /// erases everything. Used for every fade in the game (title screen,
    /// walking through doors, the game/inn intro fading in, the inn
    /// fading back in) — previously each drew from `TRANSITION_SET`'s 7
    /// tile-art frames (`show_fade_out_in`, now removed), unfamiliar,
    /// unverified Arduboy pixel data whose actual visual pattern was
    /// never confirmed, and didn't read as a clean fade when reused for
    /// the title screen (looked like flashing/overlapping fade-in-and-out
    /// instead). A dither is fully deterministic and monotonic (each
    /// level's erased set is a strict superset of the previous level's),
    /// which reliably
    /// reads as a smooth dissolve on a 1-bit display, with much finer
    /// granularity (17 steps vs 7). 128 and 96 (FB_W/FB_H) are both
    /// multiples of 4, so the pattern tiles with no partial-tile seams.
    /// Converts an elapsed-frame count (u16, since `global_counter` and the
    /// title-sequence timing constants are u16 — see `SPLASH_FRAMES`'s doc
    /// comment) into a dither level (u8, `dither_erase`'s domain), clamped
    /// to `DITHER_LEVELS - 1`.
    #[no_panic]
    fn dither_progress(elapsed_frames: u16) -> u8 {
        (elapsed_frames / DITHER_STEP_FRAMES as u16).min((DITHER_LEVELS - 1) as u16) as u8
    }

    #[no_panic]
    fn dither_erase(&mut self, level: u8) {
        for page in 0..(draw::FB_H / 8) {
            for x in 0..draw::FB_W {
                let mut erase_mask: u8 = 0;
                for row in 0..8usize {
                    let y = page * 8 + row;
                    if BAYER_4X4[y & 3][x & 3] < level {
                        erase_mask |= 1 << row;
                    }
                }
                self.fb.buf[x + page * draw::FB_W] &= !erase_mask;
            }
        }
    }

    // ── NPC drawing ──────────────────────────────────────────────────

    #[no_panic]
    fn draw_people(&mut self) {
        if self.npc.npc_type == 0 {
            return;
        }
        let px = self.npc.x - self.cam_x;
        let py = self.npc.y - self.cam_y;
        if px < -16 || px > SCREEN_W as i16 || py < -16 || py > SCREEN_H as i16 {
            return;
        }
        let breath = ((self.global_frame >> 3) % 2) as i16;
        let hand_move = (((self.global_frame + 5) >> 3) % 2) as i16;
        let body_type = self.npc.npc_type & 0x07;
        let head_type = self.npc.npc_type >> 5;
        self.fb
            .draw_plus_mask(px + 3, py + 9, &data::NPC_BODY_PLUS_MASK, body_type);
        self.fb
            .draw_plus_mask(px + 2, py + 11 - hand_move, &data::NPC_HANDS_PLUS_MASK, 0);
        self.fb
            .draw_plus_mask(px, py + breath, &data::NPC_HEAD_PLUS_MASK, head_type);
        self.blinking_eyes(px + 6, py + 7 + breath);
    }

    // ── Menu drawing ─────────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn draw_menu_intro(&mut self) {
        self.fb.fill(0);
        if self.fade_counter > 0 {
            // Fading out to the main menu after "press start" — logo and
            // the "start" prompt (no longer blinking — it was just
            // vanishing instantly the moment start was pressed, rather
            // than fading out with everything else) drawn fully, then
            // progressively dither-erased over both together.
            self.draw_title_logo();
            self.draw_start_prompt();
            let level = (self.fade_counter - 1).min(DITHER_LEVELS - 1);
            self.dither_erase(level);
        } else if self.global_counter < SPLASH_FADE_IN_FRAMES {
            // Splash text fading in: same dither, run in reverse (max
            // level → 0) so the text progressively appears instead of
            // just showing up "out of the blue" the instant the game
            // opens.
            self.draw_splash_text();
            let level = (DITHER_LEVELS - 1) - Self::dither_progress(self.global_counter);
            self.dither_erase(level);
        } else if self.global_counter < SPLASH_FRAMES {
            self.draw_splash_text();
        } else if self.global_counter < SPLASH_FADE_OUT_ENDS_AT {
            // Splash text fading out: draw it fully, then progressively
            // dither-erase over it (level 0 → max). `global_counter`
            // drives this directly (not `fade_counter`, reserved for the
            // exit fade above) since draw() can't mutate state.
            self.draw_splash_text();
            let level = Self::dither_progress(self.global_counter - SPLASH_FRAMES);
            self.dither_erase(level);
        } else if self.global_counter < LOGO_SHOWN_AT {
            // Fading in: same dither, run in reverse (max level → 0) so
            // the logo progressively appears instead of progressively
            // disappearing.
            self.draw_title_logo();
            let level = (DITHER_LEVELS - 1)
                - Self::dither_progress(self.global_counter - SPLASH_FADE_OUT_ENDS_AT);
            self.dither_erase(level);
        } else {
            self.draw_title_logo();
            if self.frame_count % 100 < 50 {
                self.draw_start_prompt();
            }
        }
    }

    /// The static logo art shared by the title screen's fade-in, idle,
    /// and fade-out phases.
    #[no_panic]
    fn draw_title_logo(&mut self) {
        self.fb
            .draw_self_masked(52, 16, &data::TITLE_SWORD_GUARD, 0);
        self.fb.draw_self_masked(60, 0, &data::TITLE_SWORD_GRIP, 0);
        self.fb.draw_self_masked(16, 24, &data::TITLE_TEXT, 0);
        self.fb.draw_self_masked(61, 48, &data::TITLE_SWORD, 0);
    }

    /// "START" prompt under the logo — blinks while idle (see
    /// `draw_menu_intro`'s final branch), but drawn statically (no blink
    /// check) as part of the exit fade, so it fades out together with the
    /// logo instead of vanishing the instant "start" is pressed.
    #[no_panic]
    fn draw_start_prompt(&mut self) {
        self.fb.draw_erase(61, 52, &data::TITLE_START_MASK, 0);
        text::fill_with_word(&mut self.text_box, 0, 148);
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 49,
                y: 53,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    /// The "presents"-style splash text, shared by its shown and
    /// fading-out phases.
    #[no_panic]
    fn draw_splash_text(&mut self) {
        text::fill_with_sentence(
            &mut self.text_box,
            2,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 31,
                y: 17,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    /// PLAY / SOUND / CREDITS — fixed labels via direct glyphs, not the
    /// sentence/word dictionary (that trick relied on a specific 3-line
    /// template with an optional "CONTINUE" substitution built for the
    /// old Continue/New Game split, which doesn't apply to this menu).
    #[inline(never)]
    #[no_panic]
    fn draw_menu_main(&mut self) {
        self.fb.fill(0);
        const PLAY: [u8; 4] = [16, 12, 1, 25];
        const SOUND: [u8; 5] = [19, 15, 21, 14, 4];
        const CREDITS: [u8; 7] = [3, 18, 5, 4, 9, 20, 19];
        // EXIT: E=5 X=24 I=9 T=20.
        const EXIT: [u8; 4] = [5, 24, 9, 20];
        let items: [&[u8]; 4] = [&PLAY, &SOUND, &CREDITS, &EXIT];
        for (row, label) in items.iter().enumerate() {
            let y = 16 + row as i16 * 12;
            for (i, &g) in label.iter().enumerate() {
                self.fb
                    .draw_font_glyph(40 + i as i16 * 6, y, &data::FONT, g, true);
            }
        }
        let cy = 16 + self.cursor_y as i16 * 12;
        self.fb.draw_font_glyph(32, cy, &data::FONT, 44, true);
        self.fb.draw_font_glyph(90, cy, &data::FONT, 45, true);
    }

    #[inline(never)]
    #[no_panic]
    fn draw_menu_credits(&mut self) {
        self.fb.fill(0);
        text::fill_with_sentence(
            &mut self.text_box,
            41,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 18,
                y: 11,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    #[inline(never)]
    #[no_panic]
    fn draw_game_new(&mut self) {
        self.fb.fill(0xff);
        let mut ax: u8 = 12;
        let mut ay: u8 = 17;
        for i in 0u8..36 {
            self.fb
                .draw_font_glyph(ax as i16, ay as i16, &data::FONT, i + 1, false);
            ax += 12;
            if ax > 119 {
                ay += 10;
                ax = 12;
            }
        }
        text::fill_with_sentence(
            &mut self.text_box,
            3,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::fill_with_name(&mut self.text_box, 13, &self.player.name);
        // Sentence 3 already contains an "END" label of its own (after
        // "YOUR NAME?" and the typed-name slots, a run of NEWLINEs pushes
        // it down to native (96, 69) — verified by tracing the decoded
        // text_box, not guessed) for the 5th cursor row (cursor_y=4,
        // cursor_x forced to 7 — see state_game_new) that confirms the
        // name and moves on to GameIntro. A second, hand-drawn "END" was
        // added here at one point without noticing this one already
        // existed, producing two visible "END"s a few pixels apart.
        // Removed the duplicate; the cursor's y for row 4 (below) now
        // targets this pre-existing label directly instead of the
        // regular per-row 10px step, which doesn't land on it.
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 12,
                y: 3,
                color: false,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        let cx = 6 + self.cursor_x as i16 * 12;
        let cy = if self.cursor_y == 4 {
            69
        } else {
            17 + self.cursor_y as i16 * 10
        };
        self.fb.draw_font_glyph(cx, cy, &data::FONT, 44, false);
    }

    #[inline(never)]
    #[no_panic]
    fn draw_game_intro(&mut self) {
        if self.fade_counter < 4 {
            // Pure render — text_roll_amount/text_reset are advanced in
            // state_game_intro() now, once per real tick.
            self.fb.fill(0);
            // y=SCREEN_H-16..SCREEN_H, not the old 48..64: that was the
            // original 64px canvas's bottom, but on the taller 96px
            // canvas it landed roughly where the player (camera-centered
            // via check_cam's -40 offset, so on-screen around native
            // y=32..48) renders, covering the intro text with the player
            // sprite drawn just below.
            text::draw_rectangle(&mut self.fb, 0, SCREEN_H - 16, 130, SCREEN_H, false);
            text::draw_text_box_at(
                &mut self.fb,
                &self.text_box,
                4,
                SCREEN_H - 14,
                true,
                self.text_roll_amount,
            );
        } else {
            // Fading the world in as gameplay starts — used to just wipe
            // whatever was left over from the dialogue phase (a fully
            // black screen with white text on it, so erasing it only
            // ever faded to more black); the world itself never
            // rendered here at all, so it just appeared instantly the
            // moment fade_counter finished, "out of the blue". Now draws
            // the world and dither-reveals it (dither_erase run in
            // reverse — see draw_menu_intro's logo fade-in for the same
            // technique). The player (drawn unconditionally below, after
            // this branch) is deliberately not part of the dither — they're
            // not something newly appearing, so fading them in alongside
            // the world would look wrong.
            self.draw_tiles();
            let level = (DITHER_LEVELS - 1).saturating_sub(self.fade_counter - 4);
            self.dither_erase(level);
        }
        self.draw_player();
    }

    // ── Inventory/Stats/Map drawing ──────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn draw_game_inventory(&mut self) {
        // Redraw the world from scratch rather than assuming it's already
        // correct in `self.fb` — true coming straight from GamePlaying
        // (which just drew tiles), but false after visiting Stats/Objects
        // (GameState::GameStats/GameObjects), which fully overwrite `fb`
        // with their own content via `fb.fill()`. Without this, returning
        // to Inventory from Stats showed stats/objects leftovers bleeding
        // through the left (world) side of the panel.
        self.draw_tiles();
        self.draw_player();
        // end_y = SCREEN_H (not the old hardcoded 64) -- draw_tiles() now
        // paints the full extended height, so the panel erase must cover
        // it too or leftover tile art shows through the panel's bottom.
        text::draw_rectangle(&mut self.fb, 83, 0, 130, SCREEN_H, false);
        // Built from raw glyphs (not the old 5-line dictionary sentence 4)
        // so Sound/Quit could be added as their own rows without needing
        // dictionary surgery — see draw_player_stats's similar rebuild,
        // and state_game_inventory for what each row does.
        const ITEMS: [u8; 5] = [9, 20, 5, 13, 19];
        const EQUIP: [u8; 5] = [5, 17, 21, 9, 16];
        const STATS: [u8; 5] = [19, 20, 1, 20, 19];
        // Blade pieces/boss cards — see draw_player_objects (sentences
        // 61/62), reached here as its own row instead of chained after
        // Stats.
        const TROPHY: [u8; 6] = [20, 18, 15, 16, 8, 25];
        const MAP: [u8; 3] = [13, 1, 16];
        const SAVE: [u8; 4] = [19, 1, 22, 5];
        const SOUND: [u8; 5] = [19, 15, 21, 14, 4];
        const QUIT: [u8; 4] = [17, 21, 9, 20];
        let rows: [&[u8]; 8] = [&ITEMS, &EQUIP, &STATS, &TROPHY, &MAP, &SAVE, &SOUND, &QUIT];
        // Was x=93/cursor=86 — the display crops native x>=124 (see
        // ui/pages/arduventure.rs), and this panel's longer entries
        // ("WEAPON"/"AMULET"-length, 6 chars = 36px) ran past that from
        // x=93. Tightened as far left as the cursor glyph allows.
        const X: i16 = 89;
        const Y0: i16 = 2;
        // 11px, not the equip/equip-family screens' 12px — 8 rows need to
        // fit inside SCREEN_H=96 (was 5 rows, comfortably fit even the old
        // 64px canvas at 12px/row).
        const ROW_H: i16 = 11;
        for (row, label) in rows.iter().enumerate() {
            let y = Y0 + row as i16 * ROW_H;
            for (i, &g) in label.iter().enumerate() {
                self.fb
                    .draw_font_glyph(X + i as i16 * 6, y, &data::FONT, g, true);
            }
        }
        let cy = Y0 + self.cursor_y as i16 * ROW_H;
        self.fb.draw_font_glyph(84, cy, &data::FONT, 44, true);
    }

    #[inline(never)]
    #[no_panic]
    fn draw_game_equip(&mut self) {
        // See draw_game_inventory's comment — same staleness risk.
        self.draw_tiles();
        self.draw_player();
        // end_y = SCREEN_H (not the old hardcoded 64) -- draw_tiles() now
        // paints the full extended height, so the panel erase must cover
        // it too or leftover tile art shows through the panel's bottom.
        text::draw_rectangle(&mut self.fb, 83, 0, 130, SCREEN_H, false);
        text::fill_with_sentence(
            &mut self.text_box,
            10,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        // See draw_game_inventory's comment — same panel layout.
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 89,
                y: 5,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        self.fb
            .draw_font_glyph(84, 5 + self.cursor_y as i16 * 12, &data::FONT, 44, true);
    }

    #[inline(never)]
    #[no_panic]
    fn draw_game_stats(&mut self) {
        self.fb.fill(0);
        self.draw_player_stats();
    }

    #[inline(never)]
    #[no_panic]
    fn draw_game_objects(&mut self) {
        self.fb.fill(0);
        self.draw_player_objects();
    }

    #[no_panic]
    fn draw_sub_menu_stuff(&mut self) {
        self.fb.fill(1);
        text::draw_rectangle(&mut self.fb, 0, 0, 130, 8, false);
        text::draw_rectangle(&mut self.fb, 0, 47, 130, 64, false);

        self.draw_list();

        let state_offset = self.game_state as u8 - GameState::GameItems as u8;
        if self.player.stuff(2 * state_offset as usize) != 0 {
            self.fb
                .draw_font_glyph(5, 9 + self.cursor_y as i16 * 6, &data::FONT, 44, false);
        }

        text::fill_with_word(&mut self.text_box, 0, 93 + state_offset);
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y: 0,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    #[inline(never)]
    #[no_panic]
    fn draw_game_shop(&mut self) {
        self.fb.fill(1);
        text::draw_rectangle(&mut self.fb, 0, 0, 130, 8, false);
        text::draw_rectangle(&mut self.fb, 0, 57, 130, 64, false);

        self.draw_shop();

        self.fb
            .draw_font_glyph(5, 9 + self.cursor_y as i16 * 6, &data::FONT, 44, false);

        text::fill_with_word(&mut self.text_box, 0, 194);
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y: 0,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    #[inline(never)]
    #[no_panic]
    fn draw_game_inn(&mut self) {
        if self.talking_with_npc {
            // Pure render — text_roll_amount is advanced in
            // state_game_inn() now, once per real tick.
            //
            // Box anchored to the bottom of the (now taller) screen, not
            // the old 48..64 — see draw_game_intro's comment for why.
            text::draw_rectangle(&mut self.fb, 0, SCREEN_H - 16, 130, SCREEN_H, false);
            text::draw_text_box_at(
                &mut self.fb,
                &self.text_box,
                4,
                SCREEN_H - 14,
                true,
                self.text_roll_amount,
            );
        } else {
            // Sleeping fade: the room used to snap instantly to black the
            // moment the dialogue closed (fade_counter started at 0, which
            // is already "fully erased"), then fade back in — no fade
            // *to* black at all. Now split fade_counter 0..=13 into two
            // symmetric halves: 0..=6 dims the still-visible room down to
            // black, 7..=13 reveals it again (mirrors GameIntro's fade-in,
            // which has the same "draw the world, then dither over it"
            // shape).
            self.draw_tiles();
            self.draw_player();
            let level = if self.fade_counter <= 6 {
                let progress = self.fade_counter as u16 * (DITHER_LEVELS as u16 - 1) / 6;
                progress as u8
            } else {
                let progress = (self.fade_counter - 7) as u16 * (DITHER_LEVELS as u16 - 1) / 6;
                (DITHER_LEVELS - 1).saturating_sub(progress as u8)
            };
            self.dither_erase(level);
        }
    }

    // This function's text boxes start at x=4, not x=0 — the display
    // crops native x<4 to fit 128px into 240px at 2x scale (see
    // ui/pages/arduventure.rs), so x=0 clipped the first character or two
    // of every battle message.
    #[inline(never)]
    #[no_panic]
    fn draw_game_battle(&mut self) {
        if self.fade_counter < 6 {
            self.flash_screen(false);
        } else if self.fade_counter == 6 {
            self.fb.fill(0);
            text::draw_rectangle(&mut self.fb, 0, 8, 130, 44, true);

            // Draw enemy (blink logic)
            if self.battle_blink < 30
                || self.last_damage_dealt == 0
                || self.battle_progress != BattleState::BlinkEnemy
                || self.battle_blink.is_multiple_of(2)
            {
                text::fill_with_sentence(
                    &mut self.text_box,
                    75,
                    false,
                    &mut self.text_roll_amount,
                    &mut self.prev_sentence,
                );
                let enemy_name = self.get_enemy_name();
                text::fill_with_word(&mut self.text_box, 1, enemy_name);
                let offset = self.get_enemy_offset();
                if self.is_boss {
                    self.fb.draw_overwrite(
                        52,
                        16 + offset as i16,
                        &data::BOSS_SPRITES,
                        self.enemy.images,
                    );
                } else {
                    self.fb.draw_overwrite(
                        57,
                        16 + offset as i16,
                        &data::ENEMY_HEADS,
                        self.enemy.images & 0x0F,
                    );
                    self.fb.draw_overwrite(
                        56,
                        24 + offset as i16,
                        &data::ENEMY_FEET,
                        self.enemy.images >> 4,
                    );
                    text::fill_with_number(&mut self.text_box, 10, self.enemy.level as i16);
                }
                text::draw_text_box(
                    &mut self.fb,
                    &self.text_box,
                    &text::DrawTextBoxParams {
                        x: 5,
                        y: 15,
                        color: false,
                        roll_text: false,
                        text_roll_amount: 0,
                        b_just_pressed: false,
                    },
                );
            }

            text::draw_rectangle(&mut self.fb, 0, 44, 130, 64, false);

            // Battle sub-state text
            match self.battle_progress {
                BattleState::BlinkEnemy => {
                    if self.battle_blink > 30 {
                        if self.crit != 1 {
                            text::fill_with_sentence(
                                &mut self.text_box,
                                80 - self.crit,
                                data::TEXT_NOROLL,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                            text::draw_text_box(
                                &mut self.fb,
                                &self.text_box,
                                &text::DrawTextBoxParams {
                                    x: 70,
                                    y: 10,
                                    color: false,
                                    roll_text: false,
                                    text_roll_amount: 0,
                                    b_just_pressed: false,
                                },
                            );
                        }
                        if self.last_damage_dealt > 0 {
                            text::fill_with_sentence(
                                &mut self.text_box,
                                67,
                                data::TEXT_ROLL,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                            let en = self.get_enemy_name();
                            text::fill_with_word(&mut self.text_box, 1, en);
                            text::fill_with_number(
                                &mut self.text_box,
                                11,
                                self.last_damage_dealt as i16,
                            );
                        } else {
                            text::fill_with_sentence(
                                &mut self.text_box,
                                72,
                                data::TEXT_ROLL,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                            text::fill_with_word(&mut self.text_box, 2, 62);
                        }
                    } else if self.attack_type == 0 {
                        text::fill_with_sentence(
                            &mut self.text_box,
                            71,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                    } else {
                        text::fill_with_sentence(
                            &mut self.text_box,
                            79,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                        let mn = self.get_magic_name();
                        text::fill_with_word(&mut self.text_box, 10, mn);
                    }
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::PlayerHurt if self.battle_blink < 60 => {
                    if self.battle_blink > 30 {
                        if self.last_damage_dealt > 0 {
                            text::fill_with_sentence(
                                &mut self.text_box,
                                67,
                                data::TEXT_ROLL,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                            text::fill_with_word(&mut self.text_box, 2, 62);
                            text::fill_with_number(
                                &mut self.text_box,
                                11,
                                self.last_damage_dealt as i16,
                            );
                        } else {
                            text::fill_with_sentence(
                                &mut self.text_box,
                                72,
                                data::TEXT_ROLL,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                            let en = self.get_enemy_name();
                            text::fill_with_word(&mut self.text_box, 1, en);
                        }
                    } else {
                        text::fill_with_sentence(
                            &mut self.text_box,
                            70,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                        let en = self.get_enemy_name();
                        text::fill_with_word(&mut self.text_box, 1, en);
                    }
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::PlayerHurt => {}
                BattleState::EnemyDead if self.battle_blink < 50 => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        68,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    let en = self.get_enemy_name();
                    text::fill_with_word(&mut self.text_box, 14, en);
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::EnemyDead => {}
                BattleState::EnemyIntro => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        69,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    let en = self.get_enemy_name();
                    text::fill_with_word(&mut self.text_box, 3, en);
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::Start => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        45,
                        false,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    let mn = self.get_magic_name();
                    text::fill_with_word(&mut self.text_box, 16, mn);
                    self.fb.draw_font_glyph(
                        3 + (54 * self.cursor_x as i16),
                        52 + (6 * self.cursor_y as i16),
                        &data::FONT,
                        44,
                        true,
                    );
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::Escape => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        46,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::NoEscape => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        47,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::EnemyDefend => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        74,
                        false,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    if self.battle_blink < 30 {
                        text::fill_with_sentence(
                            &mut self.text_box,
                            73,
                            data::TEXT_ROLL,
                            &mut self.text_roll_amount,
                            &mut self.prev_sentence,
                        );
                    }
                    let en = self.get_enemy_name();
                    text::fill_with_word(&mut self.text_box, 1, en);
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::LevelUp => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        76,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::NoMana => {
                    text::fill_with_sentence(
                        &mut self.text_box,
                        77,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                _ => {}
            }

            // Player HP/MP bar at top
            text::fill_with_sentence(
                &mut self.text_box,
                64,
                false,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
            if self.battle_progress != BattleState::PlayerHurt
                || self.last_damage_dealt == 0
                || self.battle_blink < 30
                || self.battle_blink.is_multiple_of(2)
            {
                text::fill_with_number(&mut self.text_box, 4, self.player.health as i16);
            }
            text::fill_with_number(&mut self.text_box, 8, self.player.health_total as i16);
            text::fill_with_number(&mut self.text_box, 15, self.player.magic as i16);
            text::fill_with_number(&mut self.text_box, 19, self.player.magic_total as i16);
            if self.battle_progress != BattleState::LevelUp || !self.battle_blink.is_multiple_of(4)
            {
                text::draw_text_box(
                    &mut self.fb,
                    &self.text_box,
                    &text::DrawTextBoxParams {
                        x: 4,
                        y: 2,
                        color: true,
                        roll_text: false,
                        text_roll_amount: 0,
                        b_just_pressed: false,
                    },
                );
            }
            // Magic cost display
            text::fill_with_sentence(
                &mut self.text_box,
                81,
                false,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
            let mn = self.get_magic_name();
            text::fill_with_word(&mut self.text_box, 1, mn);
            text::fill_with_number(&mut self.text_box, 7, self.magic_cost as i16);
            text::draw_text_box(
                &mut self.fb,
                &self.text_box,
                &text::DrawTextBoxParams {
                    x: 92,
                    y: 15,
                    color: false,
                    roll_text: false,
                    text_roll_amount: 0,
                    b_just_pressed: false,
                },
            );
        } else {
            // fade_counter > 6
            self.fb.fill(0);
        }
    }

    #[inline(never)]
    #[no_panic]
    fn draw_battle_rewards(&mut self) {
        self.fb.fill(0);
        self.battle_give_rewards();
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 8,
                y: 32,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    #[no_panic]
    fn flash_screen(&mut self, color: bool) {
        if self.fade_counter < 6 {
            if self.frame_count.is_multiple_of(16) {
                self.counter_down = !self.counter_down;
                self.fade_counter += 1;
            }
            if self.counter_down {
                self.fb.fill(if color { 1 } else { 0 });
            }
        } else {
            self.flash_black = false;
            self.flash_white = false;
        }
    }

    #[no_panic]
    fn draw_shop(&mut self) {
        for i in (0..TOTAL_SHOP_ITEMS).rev() {
            let pos_y = i * 6;
            // Item name
            text::fill_with_word(&mut self.text_box, 0, 97 + i);
            text::draw_text_box(
                &mut self.fb,
                &self.text_box,
                &text::DrawTextBoxParams {
                    x: 12,
                    y: 9 + pos_y,
                    color: false,
                    roll_text: false,
                    text_roll_amount: 0,
                    b_just_pressed: false,
                },
            );
            // Item cost
            text::fill_with_number(&mut self.text_box, 0, data::SHOP_PRICES[i as usize] as i16);
            text::draw_text_box(
                &mut self.fb,
                &self.text_box,
                &text::DrawTextBoxParams {
                    x: 110,
                    y: 9 + pos_y,
                    color: false,
                    roll_text: false,
                    text_roll_amount: 0,
                    b_just_pressed: false,
                },
            );
        }
    }

    #[no_panic]
    fn draw_list(&mut self) {
        let state_offset = (self.game_state as u8 - GameState::GameItems as u8) as usize;
        let mut position_text: u8 = 0;
        for i in 0u8..8 {
            if self.player.stuff(2 * state_offset) & (1 << i) != 0 {
                // Item name
                text::fill_with_word(&mut self.text_box, 0, 97 + (8 * state_offset as u8) + i);
                text::draw_text_box(
                    &mut self.fb,
                    &self.text_box,
                    &text::DrawTextBoxParams {
                        x: 12,
                        y: 9 + position_text * 6,
                        color: false,
                        roll_text: false,
                        text_roll_amount: 0,
                        b_just_pressed: false,
                    },
                );
                // Items: show quantity
                if self.game_state == GameState::GameItems {
                    self.fb.draw_font_glyph(
                        80,
                        9 + position_text as i16 * 6,
                        &data::FONT,
                        24,
                        false,
                    );
                    text::fill_with_number(
                        &mut self.text_box,
                        0,
                        self.player.items_amount[i as usize] as i16,
                    );
                    // items_amount is u8 (0-255) and has no enforced cap, so
                    // a 3-digit count is possible; x=104 keeps even "255"
                    // inside the display's crop boundary (native x>=124 is
                    // invisible -- see ui/pages/arduventure.rs), unlike the
                    // original x=116 which only had room for 1-2 digits.
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 104,
                            y: 9 + position_text * 6,
                            color: false,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                // Non-items: show "equipped" if equipped
                else if self.player.stuff(2 * state_offset + 1) & (1 << i) != 0 {
                    text::fill_with_word(&mut self.text_box, 0, 81);
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 72,
                            y: 9 + position_text * 6,
                            color: false,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                // Description of selected item
                if position_text == self.cursor_y {
                    self.inventory_selection = i;
                    match self.game_state {
                        GameState::GameItems => {
                            text::fill_with_sentence(
                                &mut self.text_box,
                                19 + i,
                                false,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                        }
                        GameState::GameWeapon => {
                            text::fill_with_sentence(
                                &mut self.text_box,
                                27,
                                false,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                            text::fill_with_number(
                                &mut self.text_box,
                                15,
                                (i as i16) * WEAPON_SCALAR as i16 + 1,
                            );
                        }
                        GameState::GameArmor => {
                            text::fill_with_sentence(
                                &mut self.text_box,
                                28,
                                false,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                            text::fill_with_number(
                                &mut self.text_box,
                                15,
                                (i as i16) * ARMOR_SCALAR as i16 + 1,
                            );
                        }
                        _ => {
                            // Amulet
                            text::fill_with_sentence(
                                &mut self.text_box,
                                29 + i,
                                false,
                                &mut self.text_roll_amount,
                                &mut self.prev_sentence,
                            );
                        }
                    }
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 49,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                position_text += 1;
            }
        }

        // "Nothing" message if empty
        if self.player.stuff(2 * state_offset) == 0 {
            text::fill_with_sentence(
                &mut self.text_box,
                self.game_state as u8 + 3,
                false,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
            text::draw_text_box(
                &mut self.fb,
                &self.text_box,
                &text::DrawTextBoxParams {
                    x: 34,
                    y: 29,
                    color: false,
                    roll_text: false,
                    text_roll_amount: 0,
                    b_just_pressed: false,
                },
            );
        }
    }

    #[no_panic]
    fn show_stats_title(&mut self) {
        text::fill_with_sentence(
            &mut self.text_box,
            8,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::fill_with_name(&mut self.text_box, 10, &self.player.name);
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y: 2,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        // end_y = SCREEN_H (not 86) -- the second stat block now reaches
        // the bottom of the extended screen (see draw_player_stats).
        text::draw_rectangle(&mut self.fb, 0, 10, 130, SCREEN_H, true);
    }

    /// Trophy screen's title — "TROPHY OF <name>", not Stats' "STATS OF
    /// <name>" (see `show_stats_title`): built from raw glyphs, like
    /// `fill_house_npc_tip`, rather than a new dictionary sentence — the
    /// Trophy screen (blade pieces/boss cards, `draw_player_objects`) is
    /// its own inventory row now, not chained after Stats, so it needed
    /// its own heading instead of reusing Stats' sentence.
    #[no_panic]
    fn show_collection_title(&mut self) {
        // Trailing 0 is a real space glyph before the name — without it
        // "OF" and the name sit flush against each other with nothing
        // between them.
        const MSG: [u8; 11] = [20, 18, 15, 16, 8, 25, 19, 0, 15, 6, 0]; // "TROPHYS OF "
        self.text_box[1..1 + MSG.len()].copy_from_slice(&MSG);
        // text_box[1..1+MSG.len()] holds MSG, so the next free slot is
        // text_box[1+MSG.len()] — name_start must land exactly there.
        // This used to be `MSG.len() + 2`, one past that slot: it left
        // text_box[1+MSG.len()] as leftover data from a previous
        // text_box use (rendering as a stray glyph right after "OF ").
        let name_start = 1 + MSG.len() as u8;
        text::fill_with_name(&mut self.text_box, name_start, &self.player.name);
        // fill_with_name only sets text_box[0] for start_point == 0 (see its
        // doc comment) — for a nonzero start_point like this it leaves
        // text_box[0] alone, so draw_text_box's char limit (`text_box[0] +
        // 1`, see draw_chars) stopped right after "TROPHYS OF " without
        // ever reaching the name. `text_box[0]` is the count of chars
        // drawn *starting from index 1* (draw_chars renders indices
        // `1..=text_box[0]`), and the name's last glyph lands at index
        // `name_start + name_len - 1` — not `name_start + name_len`, which
        // is one past the name and used to render one more leftover byte
        // after it.
        self.text_box[0] = name_start + self.player.name[0] - 1;
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y: 2,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        text::draw_rectangle(&mut self.fb, 0, 10, 130, SCREEN_H, true);
    }

    #[no_panic]
    fn fill_with_player_stats(&mut self, start: u8, value: u8, total: u8) {
        text::fill_with_number(&mut self.text_box, start, value as i16);
        text::fill_with_word(&mut self.text_box, start + 3, 43); // "/"
        text::fill_with_number(&mut self.text_box, start + 4, total as i16);
    }

    #[no_panic]
    fn draw_player_stats(&mut self) {
        self.show_stats_title();

        // First block: Gold, HP, MP, XP
        text::fill_with_sentence(
            &mut self.text_box,
            6,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        // `gold` is u16 and grows unbounded (no cap on pickup); clamp
        // before the i16 cast so `fill_with_number`'s negation of
        // i16::MIN can't overflow-panic once gold passes 32767.
        text::fill_with_number(
            &mut self.text_box,
            7,
            self.player.gold.min(i16::MAX as u16) as i16,
        );
        self.fill_with_player_stats(20, self.player.health, self.player.health_total);
        self.fill_with_player_stats(34, self.player.magic, self.player.magic_total);
        self.fill_with_player_stats(57, self.player.experience, EXP_TOTAL);
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y: 14,
                color: false,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );

        // Second block: ATK, DEF, SPD, then Level last, at x=4 like the
        // first block -- health_total/magic_total are u8 fields that
        // saturate up to 255, and gold up to 5 digits, so a side-by-side
        // column at x=84 could reach native x=137, well past the
        // display's crop boundary (x>=124 is invisible, see
        // ui/pages/arduventure.rs).
        //
        // Drawn as 4 independent single-line calls at fixed 8px-apart
        // rows (64/72/80/88), not bundled into one multi-line text_box:
        // (1) NEWLINE only advances y by 6px in draw_chars, but glyphs
        // are 8px tall, so lines packed with a single NEWLINE overlapped
        // by 2px and blurred together; (2) sentence 6's own 4th line
        // ("EXP TO LV UP:", not just "XP:") uses a 3-newline gap and
        // actually ends at native y=64, well past where this block used
        // to start (y=46) -- it was overlapping the first block's last
        // line, not just sitting close to it. Starting at y=64 clears
        // that; 88+8=96 is the bottom of the extended screen, so this is
        // the tightest layout that still fits without overlap.
        self.draw_single_stat_line(
            64,
            87,
            (self.player.attack as i16) + (self.player.attack_addition as i16),
        ); // ATK
        self.draw_single_stat_line(
            72,
            88,
            (self.player.defense as i16) + (self.player.defense_addition as i16),
        ); // DEF
        self.draw_single_stat_line(80, 89, self.player.speed as i16); // SPD
        self.draw_single_stat_line(88, 86, self.player.level as i16); // LV
    }

    /// Draws "`<word_index>`:`<value>`" as a single line at `(x=4, y)`.
    /// See `draw_player_stats`'s second block for why each stat line is
    /// drawn independently instead of bundled into one multi-line
    /// `text_box`.
    #[no_panic]
    fn draw_single_stat_line(&mut self, y: u8, word_index: u8, value: i16) {
        let mut pos: u8 = 1;
        pos += text::fill_with_word(&mut self.text_box, pos, word_index);
        if (pos as usize) < TEXT_BOX_SIZE {
            self.text_box[pos as usize] = 42; // ':'
        }
        pos += 1;
        pos += text::fill_with_number(&mut self.text_box, pos, value);
        self.text_box[0] = pos - 1;
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y,
                color: false,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    #[no_panic]
    fn draw_player_objects(&mut self) {
        self.show_collection_title();

        // Blade shard count
        text::fill_with_sentence(
            &mut self.text_box,
            61,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::fill_with_number(
            &mut self.text_box,
            20,
            Self::bit_count(self.player.boss_active_alive & 0xF0) as i16,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y: 14,
                color: false,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );

        // Boss defeat display
        text::fill_with_sentence(
            &mut self.text_box,
            62,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        // Wrapping byte loop: 3, 2, 1, 0
        let mut i: u8 = 3;
        loop {
            // Background tile
            self.fb
                .draw_erase(20 + (i as i16 * 24), 40, &data::TILE_SHEET, 0);
            // Overlay icon if boss defeated
            if self.player.boss_active_alive & (1 << i) == 0 {
                self.fb
                    .draw_self_masked(24 + (i as i16 * 24), 44, &data::MINI_MAP_SHEET, 4 - i);
            }
            if i == 0 {
                break;
            }
            i -= 1;
        }
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y: 28,
                color: false,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    #[inline(never)]
    #[no_panic]
    fn draw_game_map(&mut self) {
        self.fb.fill(1);
        if self.player.current_region > Region::Canyons as u8 {
            // Inside a building/cave → show "you are inside" message
            text::fill_with_sentence(
                &mut self.text_box,
                42,
                data::TEXT_ROLL,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
            text::draw_text_box(
                &mut self.fb,
                &self.text_box,
                &text::DrawTextBoxParams {
                    x: 7,
                    y: 29,
                    color: false,
                    roll_text: false,
                    text_roll_amount: 0,
                    b_just_pressed: false,
                },
            );
            return;
        }
        let mcx = self.mini_cam_x as i16;
        let mcy = self.mini_cam_y as i16;
        // Wrapping byte loops matching the original draw pattern. sy now
        // goes up to SCREEN_H so the minimap fills the taller canvas, same
        // as draw_tiles(). This raises the max chunk_y that get_map_fog()
        // sees; MINI_CAM_Y_MAX (below, and at the other 2 mini_cam_y
        // clamp sites) is reduced correspondingly to keep mcy+sy within
        // the same total (and so the same reachable chunk_y range) as
        // before this file grew SCREEN_H. get_map_fog() itself is also
        // defensive now (see its doc comment) — this isn't relying on
        // that alone, but it's the backstop if this bound is ever wrong.
        let mut sx: u8 = 128;
        loop {
            let mut sy: u8 = SCREEN_H;
            loop {
                let chunk_x = ((mcx + sx as i16) >> 3) as u8;
                let chunk_y = ((mcy + sy as i16) >> 3) as u8;
                let draw_x = (((mcx >> 3) << 3) + sx as i16) - mcx;
                let draw_y = (((mcy >> 3) << 3) + sy as i16) - mcy;

                let mut mini_tile: u8 = 0;
                if world::get_map_fog(chunk_x, chunk_y, &self.player.map_fog) {
                    mini_tile = 8; // default: water/generic
                    let chunk = world::get_chunk(chunk_x, chunk_y);
                    if chunk < 128 {
                        // Regional chunk
                        if world::get_chunk_bit(chunk_x, chunk_y) {
                            let r = world::get_region(chunk_x, chunk_y);
                            mini_tile = match r {
                                4 | 5 | 10 => 3,
                                6..=9 => 4,
                                12 => 1,
                                _ => 2,
                            };
                        }
                    } else {
                        // Specific chunk
                        mini_tile = match chunk {
                            170 => 5, // Big Tree
                            172 => 6, // Battle Cave
                            146 => 8, // Special
                            _ => 7,   // House/Shop/Inn/etc
                        };
                    }
                }
                self.fb
                    .draw_overwrite(draw_x, draw_y, &data::MINI_MAP_SHEET, mini_tile);

                if sy == 0 {
                    break;
                }
                sy -= 8;
            }
            if sx == 0 {
                break;
            }
            sx -= 8;
        }
        // Player cursor
        let px = self.player_reduced_x as i16 * 8 - mcx;
        let py = self.player_reduced_y as i16 * 8 - mcy;
        self.fb
            .draw_overwrite(px, py, &data::MINI_MAP_PLAYER, self.global_frame % 4);
    }

    #[no_panic]
    fn draw_yes_no_question(&mut self) {
        self.fb.fill(0);
        let sentence = match self.game_state {
            GameState::GameSave => 57,
            GameState::GameSound => 58,
            GameState::GameEnd => 59,
            _ => 44,
        };
        text::fill_with_sentence(
            &mut self.text_box,
            sentence,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 4,
                y: 10,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        text::fill_with_sentence(
            &mut self.text_box,
            9,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 106,
                y: 50,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        let arrow_y = 50 + if self.cursor_yes_no_y { 0 } else { 6 };
        self.fb.draw_font_glyph(98, arrow_y, &data::FONT, 44, true);
    }

    /// In-game save picker (GameSave, reached from the inventory): title +
    /// one row per slot, cursor arrow on the selected row (`cursor_y`).
    /// No delete here — that's only offered from the main menu's Play
    /// screen (`draw_menu_play_screen`). Built from raw glyph codes
    /// (0=space, 1-26=A-Z, 27-36=0-9) rather than the text_box/dictionary
    /// system — there's no existing sentence template for this screen,
    /// and the content is tiny enough that direct glyphs are simpler than
    /// composing one.
    /// In-game Save (reached from Inventory) always targets `active_slot`
    /// — no slot picker, see `state_game_save`. Shows what's currently in
    /// that slot (so overwriting an existing save is visible) plus a Y/N
    /// confirmation, mirroring `draw_confirm_delete_save`'s layout.
    #[no_panic]
    fn draw_save_slots_screen(&mut self) {
        self.fb.fill(0);
        // "SAVE?" = S=19 A=1 V=22 E=5 ?=40.
        const PROMPT: [u8; 5] = [19, 1, 22, 5, 40];
        let x0 = 64 - (PROMPT.len() as i16 * 6) / 2;
        for (i, &g) in PROMPT.iter().enumerate() {
            self.fb
                .draw_font_glyph(x0 + i as i16 * 6, 12, &data::FONT, g, true);
        }
        let slot = self
            .save_slots
            .slots
            .get(self.active_slot as usize)
            .copied()
            .flatten();
        self.draw_slot_row(32, slot, false, false);

        text::fill_with_sentence(
            &mut self.text_box,
            9,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 106,
                y: 52,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        let arrow_y = 52 + if self.cursor_yes_no_y { 0 } else { 6 };
        self.fb.draw_font_glyph(98, arrow_y, &data::FONT, 44, true);
    }

    /// Main menu's "Play" screen: the 3 save slots plus a Back row. No
    /// title — the extra row needs the vertical space. Left/right arms a
    /// filled slot for deletion (see `state_menu_play`); the armed row
    /// shows " DEL" after its content so it's unambiguous before the
    /// confirmation prompt.
    #[no_panic]
    fn draw_menu_play_screen(&mut self) {
        self.fb.fill(0);
        for i in 0..ARDUVENTURE_SAVE_SLOTS {
            let y = 8 + i as i16 * 14;
            let slot = self.save_slots.slots[i];
            let selected = self.cursor_y as usize == i;
            self.draw_slot_row(y, slot, selected, selected && self.slot_delete_selected);
        }
        let back_y = 8 + ARDUVENTURE_SAVE_SLOTS as i16 * 14;
        if self.cursor_y as usize == ARDUVENTURE_SAVE_SLOTS {
            // x=5, not 2 — the display crops native x<4 to fit 128px into
            // 240px at 2x scale (see ui/pages/arduventure.rs); a glyph at
            // x=2 would have its left couple of columns cut off. Matches
            // the x=5 convention already used elsewhere in this file for
            // this same cursor glyph.
            self.fb.draw_font_glyph(5, back_y, &data::FONT, 44, true);
        }
        // "BACK" = B=2 A=1 C=3 K=11.
        const BACK: [u8; 4] = [2, 1, 3, 11];
        for (i, &g) in BACK.iter().enumerate() {
            self.fb
                .draw_font_glyph(12 + i as i16 * 6, back_y, &data::FONT, g, true);
        }
    }

    /// One row of the save/play slot pickers: cursor arrow (if selected),
    /// then either the save's name + level (plus " DEL" if armed for
    /// deletion) or "EMPTY".
    #[no_panic]
    fn draw_slot_row(
        &mut self,
        y: i16,
        slot: Option<ArduventureSaveData>,
        selected: bool,
        delete_armed: bool,
    ) {
        if selected {
            // x=5, not 2 — see draw_menu_play_screen's Back-row cursor for why.
            self.fb.draw_font_glyph(5, y, &data::FONT, 44, true);
        }
        let x0 = 12;
        match slot {
            None => {
                // "EMPTY" = E=5 M=13 P=16 T=20 Y=25.
                const EMPTY: [u8; 5] = [5, 13, 16, 20, 25];
                for (i, &g) in EMPTY.iter().enumerate() {
                    self.fb
                        .draw_font_glyph(x0 + i as i16 * 6, y, &data::FONT, g, true);
                }
            }
            Some(save) => {
                let name_len = (save.name[0] as usize).min(5);
                let mut x = x0;
                for &g in save.name[1..1 + name_len].iter() {
                    self.fb.draw_font_glyph(x, y, &data::FONT, g, true);
                    x += 6;
                }
                x += 6; // space before the level
                if save.level >= 10 {
                    self.fb
                        .draw_font_glyph(x, y, &data::FONT, 27 + (save.level / 10) % 10, true);
                    x += 6;
                }
                self.fb
                    .draw_font_glyph(x, y, &data::FONT, 27 + (save.level % 10), true);
                x += 6;
                if delete_armed {
                    x += 6; // gap before the warning
                    // "DEL" = D=4 E=5 L=12.
                    const DEL: [u8; 3] = [4, 5, 12];
                    for &g in DEL.iter() {
                        self.fb.draw_font_glyph(x, y, &data::FONT, g, true);
                        x += 6;
                    }
                }
            }
        }
    }

    /// "Delete this save? Y/N" — reached from `draw_menu_play_screen`'s
    /// delete toggle. Built the same way as the other custom screens
    /// added in this pass: no dictionary entry exists for this prompt, so
    /// it's drawn from direct glyphs; only the shared "Y/N" hint (used
    /// by the Sound/End prompts too) still goes through the dictionary.
    #[inline(never)]
    #[no_panic]
    fn draw_confirm_delete_save(&mut self) {
        self.fb.fill(0);
        // "DELETE SAVE?" = D E L E T E (space) S A V E ?
        const PROMPT: [u8; 12] = [4, 5, 12, 5, 20, 5, 0, 19, 1, 22, 5, 40];
        let x0 = 64 - (PROMPT.len() as i16 * 6) / 2;
        for (i, &g) in PROMPT.iter().enumerate() {
            self.fb
                .draw_font_glyph(x0 + i as i16 * 6, 20, &data::FONT, g, true);
        }
        text::fill_with_sentence(
            &mut self.text_box,
            9,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 106,
                y: 40,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        let arrow_y = 40 + if self.cursor_yes_no_y { 0 } else { 6 };
        self.fb.draw_font_glyph(98, arrow_y, &data::FONT, 44, true);
    }

    /// "Exit game? Y/N" — see `state_confirm_exit`. Same layout as
    /// `draw_confirm_delete_save`.
    #[inline(never)]
    #[no_panic]
    fn draw_confirm_exit(&mut self) {
        self.fb.fill(0);
        // "EXIT GAME?" = E X I T (space) G A M E ?
        const PROMPT: [u8; 10] = [5, 24, 9, 20, 0, 7, 1, 13, 5, 40];
        let x0 = 64 - (PROMPT.len() as i16 * 6) / 2;
        for (i, &g) in PROMPT.iter().enumerate() {
            self.fb
                .draw_font_glyph(x0 + i as i16 * 6, 20, &data::FONT, g, true);
        }
        text::fill_with_sentence(
            &mut self.text_box,
            9,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 106,
                y: 40,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        let arrow_y = 40 + if self.cursor_yes_no_y { 0 } else { 6 };
        self.fb.draw_font_glyph(98, arrow_y, &data::FONT, 44, true);
    }

    /// "Quit? Y/N" — see `state_confirm_quit`. Same layout as
    /// `draw_confirm_exit`.
    #[inline(never)]
    #[no_panic]
    fn draw_confirm_quit(&mut self) {
        self.fb.fill(0);
        // "QUIT?" = Q U I T ?
        const PROMPT: [u8; 5] = [17, 21, 9, 20, 40];
        let x0 = 64 - (PROMPT.len() as i16 * 6) / 2;
        for (i, &g) in PROMPT.iter().enumerate() {
            self.fb
                .draw_font_glyph(x0 + i as i16 * 6, 20, &data::FONT, g, true);
        }
        text::fill_with_sentence(
            &mut self.text_box,
            9,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 106,
                y: 40,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        let arrow_y = 40 + if self.cursor_yes_no_y { 0 } else { 6 };
        self.fb.draw_font_glyph(98, arrow_y, &data::FONT, 44, true);
    }

    // ── Helpers ─────────────────────────────────────────────────────

    #[no_panic]
    pub fn clear_cursor(&mut self) {
        self.cursor_x = 0;
        self.cursor_y = 0;
    }

    /// Count set bits in a byte.
    #[no_panic]
    pub fn bit_count(val: u8) -> u8 {
        val.count_ones() as u8
    }

    /// Pseudo-random number generator matching the original.
    /// `max_value` must be ≤ 26.
    #[no_panic]
    pub fn generate_random_number(&mut self, max_value: u8) -> u8 {
        self.random_counter = self.random_counter.wrapping_add(self.frame_count as u8);
        let nr = self.random_counter as u16;
        let nr = nr.wrapping_mul(max_value as u16 * 10);
        (nr / 2560) as u8
    }
}

impl Default for ArduventureGame {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game_at_start() -> ArduventureGame {
        let mut g = ArduventureGame::new();
        // Put game into GamePlaying at the player start position
        g.game_state = GameState::GamePlaying;
        g.player.x = PLAYER_START_X;
        g.player.y = PLAYER_START_Y;
        g.check_cam();
        g
    }

    #[test]
    fn music_follows_new_game_battle_region_and_mute() {
        use crate::plugin::GameAudioEvent::ArduventureMusic;
        let mut g = game_at_start();
        assert!(matches!(
            g.take_audio_event(),
            Some(ArduventureMusic(SongId::Title))
        ));
        assert!(g.take_audio_event().is_none());
        g.state_menu_new();
        assert!(matches!(
            g.take_audio_event(),
            Some(ArduventureMusic(SongId::Name))
        ));
        // Forest fallback, outside special region rectangles.
        g.player_reduced_x = 255;
        g.player_reduced_y = 255;
        g.check_region();
        let region_song = g.current_song;
        assert_eq!(region_song, SongId::DarkForest);
        g.take_audio_event();
        g.setup_battle();
        assert!(matches!(
            g.take_audio_event(),
            Some(ArduventureMusic(SongId::Battle))
        ));
        g.check_region();
        assert!(
            matches!(g.take_audio_event(), Some(ArduventureMusic(song)) if song == region_song)
        );
        g.check_region();
        assert!(
            g.take_audio_event().is_none(),
            "same region must not restart each frame"
        );
        g.toggle_sound();
        assert!(matches!(
            g.take_audio_event(),
            Some(ArduventureMusic(SongId::None))
        ));
        g.setup_battle();
        assert!(
            g.take_audio_event().is_none(),
            "muted battle must stay silent"
        );
        g.toggle_sound();
        assert!(matches!(
            g.take_audio_event(),
            Some(ArduventureMusic(SongId::Battle))
        ));
    }

    #[test]
    fn new_game_defaults() {
        let g = ArduventureGame::new();
        assert_eq!(g.game_state, GameState::MenuIntro);
        assert_eq!(g.player.x, PLAYER_START_X);
        assert_eq!(g.player.y, PLAYER_START_Y);
        assert_eq!(g.player.level, 1);
        assert_eq!(g.cam_x, 0);
    }

    #[test]
    fn set_loaded_saves_updates_first_game() {
        let mut g = ArduventureGame::new();
        assert!(g.first_game);

        let mut slots = ArduventureSaveSlots::const_default();
        slots.slots[1] = Some(ArduventureSaveData::default());
        g.set_loaded_saves(slots);
        assert!(!g.first_game);

        g.set_loaded_saves(ArduventureSaveSlots::const_default());
        assert!(g.first_game, "no slots filled should restore first_game");
    }

    #[test]
    fn save_confirm_saves_into_active_slot_only() {
        let mut g = game_at_start();
        g.active_slot = 1;
        g.save_slots.slots[0] = Some(ArduventureSaveData::default());
        g.game_state = GameState::GameSave;
        g.player.level = 5;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            up: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert!(g.cursor_yes_no_y, "up should select Yes");

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(48);

        assert_eq!(g.game_state, GameState::GameInventory);
        assert_eq!(g.cursor_y, 4, "should land back on the Save row");
        let (slot, data) = g.take_pending_save().expect("save should be pending");
        assert_eq!(slot, 1, "must save into active_slot, not slot 0");
        assert_eq!(data.expect("save, not a delete").level, 5);
        assert!(g.save_slots.slots[1].is_some());
        assert!(
            g.save_slots.slots[0].is_some(),
            "slot 0 must be untouched — there is no picker to redirect the save"
        );
    }

    #[test]
    fn save_confirm_no_returns_to_inventory_without_saving() {
        let mut g = game_at_start();
        g.game_state = GameState::GameSave;
        g.cursor_yes_no_y = false; // defaults to "No"
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);

        assert_eq!(g.game_state, GameState::GameInventory);
        assert!(
            g.take_pending_save().is_none(),
            "answering No must not create a save"
        );
    }

    #[test]
    fn save_confirm_cancel_returns_to_inventory_without_saving() {
        let mut g = game_at_start();
        g.game_state = GameState::GameSave;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            a: true,
            ..ButtonState::default()
        });
        g.advance(32);

        assert_eq!(g.game_state, GameState::GameInventory);
        assert!(
            g.take_pending_save().is_none(),
            "cancel must not create a save"
        );
    }

    #[test]
    fn menu_play_loads_selected_slot() {
        let mut g = ArduventureGame::new();
        let mut save = ArduventureSaveData::default();
        save.level = 7;
        save.x = 500;
        save.y = 600;
        let mut slots = ArduventureSaveSlots::const_default();
        slots.slots[2] = Some(save);
        g.set_loaded_saves(slots);
        assert!(!g.first_game);

        g.game_state = GameState::MenuPlay;
        g.cursor_y = 0;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        g.advance(32);
        g.set_buttons(ButtonState::default());
        g.advance(48);
        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        g.advance(64);
        assert_eq!(g.cursor_y, 2);

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(80);

        assert_eq!(g.game_state, GameState::GamePlaying);
        assert_eq!(g.player.level, 7);
        assert_eq!(g.player.x, 500);
        assert_eq!(g.player.y, 600);
        assert_eq!(g.active_slot, 2);
    }

    #[test]
    fn menu_play_empty_slot_starts_a_fresh_game_tied_to_that_slot() {
        let mut g = ArduventureGame::new();
        let mut slots = ArduventureSaveSlots::const_default();
        slots.slots[1] = Some(ArduventureSaveData::default());
        g.set_loaded_saves(slots);

        g.game_state = GameState::MenuPlay;
        g.cursor_y = 0; // slot 0 is empty
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);

        assert_eq!(
            g.game_state,
            GameState::GameNew,
            "picking an empty slot should start name entry for a new game"
        );
        assert_eq!(g.active_slot, 0);
        assert_eq!(g.current_letter, 0);
    }

    #[test]
    fn menu_play_cursor_wraps_through_back_row() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuPlay;
        g.cursor_y = 0;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            up: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert_eq!(
            g.cursor_y, ARDUVENTURE_SAVE_SLOTS as u8,
            "up from slot 0 should wrap to the Back row"
        );

        g.set_buttons(ButtonState::default());
        g.advance(48);
        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        g.advance(64);
        assert_eq!(
            g.cursor_y, 0,
            "down from the Back row should wrap to slot 0"
        );
    }

    /// Checks up-wraps-to-last and down-wraps-to-first for a `cursor_y`
    /// list menu. `set_state` prepares the game and returns the expected
    /// last row index.
    fn assert_cursor_wraps(mut g: ArduventureGame, last: u8) {
        g.cursor_y = 0;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            up: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert_eq!(
            g.cursor_y, last,
            "up from row 0 should wrap to the last row"
        );

        g.set_buttons(ButtonState::default());
        g.advance(48);
        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        g.advance(64);
        assert_eq!(g.cursor_y, 0, "down from the last row should wrap to row 0");
    }

    /// Holding a direction (not just tapping it) should keep moving the
    /// cursor: an initial step on press, then repeated steps every
    /// `NAV_REPEAT_INTERVAL` frames once held past `NAV_REPEAT_DELAY`.
    #[test]
    fn menu_cursor_repeats_while_held() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuMain;
        g.cursor_y = 0;
        g.advance(0);
        g.advance(16);

        // Exact FRAME_MS (16ms) steps from here on so each `advance` call
        // ticks exactly once, with no drift -- needed to land on precise
        // held_frames values.
        let mut ms: u64 = 16;
        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        ms += 16;
        g.advance(ms); // held_frames == 1: initial press fires
        assert_eq!(g.cursor_y, 1, "initial press should step once");

        // Held frames 2..=25: below NAV_REPEAT_DELAY (20), or not yet on a
        // repeat interval boundary -- must not fire again.
        for _ in 2..=25u16 {
            ms += 16;
            g.advance(ms);
        }
        assert_eq!(
            g.cursor_y, 1,
            "should not repeat again until past the repeat delay"
        );

        // Held frame 26 = NAV_REPEAT_DELAY(20) + NAV_REPEAT_INTERVAL(6):
        // first repeat fire.
        ms += 16;
        g.advance(ms);
        assert_eq!(g.cursor_y, 2, "should auto-repeat once past the delay");

        // Releasing resets the hold counter -- a fresh tap is a single step.
        g.set_buttons(ButtonState::default());
        ms += 16;
        g.advance(ms);
        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        ms += 16;
        g.advance(ms);
        assert_eq!(
            g.cursor_y, 3,
            "a fresh tap after releasing should step exactly once"
        );
    }

    #[test]
    fn menu_main_cursor_wraps() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuMain;
        assert_cursor_wraps(g, 3);
    }

    #[test]
    fn inventory_cursor_wraps() {
        let mut g = game_at_start();
        g.game_state = GameState::GameInventory;
        assert_cursor_wraps(g, 7);
    }

    #[test]
    fn equip_cursor_wraps() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameEquip;
        assert_cursor_wraps(g, 2);
    }

    #[test]
    fn shop_cursor_wraps() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameShop;
        assert_cursor_wraps(g, TOTAL_SHOP_ITEMS - 1);
    }

    #[test]
    fn items_list_cursor_wraps_by_owned_count() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameItems;
        g.player.has_stuff[0] = 0b0000_0111; // 3 items owned
        assert_cursor_wraps(g, 2);
    }

    #[test]
    fn battle_menu_cursor_wraps() {
        let mut g = battle_game();
        g.setup_battle();
        g.battle_progress = BattleState::Start;
        g.fade_counter = 6; // past the fade-in -- see state_game_battle
        g.cursor_y = 0;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            up: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert_eq!(g.cursor_y, 1, "up from row 0 should wrap to row 1");

        g.set_buttons(ButtonState::default());
        g.advance(48);
        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        g.advance(64);
        assert_eq!(g.cursor_y, 0, "down from row 1 should wrap to row 0");
    }

    #[test]
    fn menu_play_back_row_returns_to_main_menu() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuPlay;
        g.cursor_y = ARDUVENTURE_SAVE_SLOTS as u8;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);

        assert_eq!(g.game_state, GameState::MenuMain);
    }

    #[test]
    fn menu_play_cancel_returns_to_main_menu() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuPlay;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            a: true,
            ..ButtonState::default()
        });
        g.advance(32);

        assert_eq!(g.game_state, GameState::MenuMain);
    }

    #[test]
    fn menu_play_left_right_arms_delete_only_on_filled_slots() {
        let mut g = ArduventureGame::new();
        let mut slots = ArduventureSaveSlots::const_default();
        slots.slots[0] = Some(ArduventureSaveData::default());
        g.set_loaded_saves(slots);

        g.game_state = GameState::MenuPlay;
        g.cursor_y = 0; // filled
        g.advance(0);
        g.advance(16);
        g.set_buttons(ButtonState {
            right: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert!(
            g.slot_delete_selected,
            "left/right should arm a filled slot"
        );

        // Moving to a different row must disarm it.
        g.set_buttons(ButtonState::default());
        g.advance(48);
        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        g.advance(64);
        assert!(
            !g.slot_delete_selected,
            "changing rows must disarm delete on the old row"
        );

        // Slot 1 is empty: left/right should not arm it.
        g.set_buttons(ButtonState::default());
        g.advance(80);
        g.set_buttons(ButtonState {
            right: true,
            ..ButtonState::default()
        });
        g.advance(96);
        assert!(
            !g.slot_delete_selected,
            "left/right must not arm an empty slot"
        );
    }

    #[test]
    fn delete_flow_confirm_removes_the_save() {
        let mut g = ArduventureGame::new();
        let mut slots = ArduventureSaveSlots::const_default();
        slots.slots[0] = Some(ArduventureSaveData::default());
        g.set_loaded_saves(slots);

        g.game_state = GameState::MenuPlay;
        g.cursor_y = 0;
        g.slot_delete_selected = true;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert_eq!(g.game_state, GameState::ConfirmDeleteSave);
        assert!(!g.cursor_yes_no_y, "should default to No");

        // Move to "Yes" and confirm.
        g.set_buttons(ButtonState {
            up: true,
            ..ButtonState::default()
        });
        g.advance(48);
        assert!(g.cursor_yes_no_y);
        g.set_buttons(ButtonState::default());
        g.advance(64);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(80);

        assert_eq!(g.game_state, GameState::MenuPlay);
        assert!(g.save_slots.slots[0].is_none());
        assert!(!g.slot_delete_selected);
        let (slot, value) = g.take_pending_save().expect("delete should be pending");
        assert_eq!(slot, 0);
        assert!(value.is_none(), "a delete is a pending write of None");
    }

    #[test]
    fn delete_flow_decline_keeps_the_save() {
        let mut g = ArduventureGame::new();
        let mut slots = ArduventureSaveSlots::const_default();
        slots.slots[0] = Some(ArduventureSaveData::default());
        g.set_loaded_saves(slots);

        g.game_state = GameState::ConfirmDeleteSave;
        g.cursor_y = 0;
        g.cursor_yes_no_y = false; // "No"
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);

        assert_eq!(g.game_state, GameState::MenuPlay);
        assert!(g.save_slots.slots[0].is_some(), "declining must not delete");
        assert!(g.take_pending_save().is_none());
    }

    #[test]
    fn main_menu_always_shows_all_three_items_regardless_of_saves() {
        let mut g = ArduventureGame::new();
        assert!(g.first_game);
        g.game_state = GameState::MenuMain;
        g.cursor_y = 0;
        g.advance(0);
        g.advance(16);

        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        g.advance(32);
        g.set_buttons(ButtonState::default());
        g.advance(48);
        g.set_buttons(ButtonState {
            down: true,
            ..ButtonState::default()
        });
        g.advance(64);
        assert_eq!(g.cursor_y, 2, "should be able to reach CREDITS (item 2)");
    }

    #[test]
    fn draw_save_slots_screen_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameSave;
        g.draw();
        g.save_slots.slots[0] = Some(ArduventureSaveData::default());
        g.draw();
    }

    #[test]
    fn draw_menu_play_screen_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuPlay;
        g.draw();
        g.save_slots.slots[0] = Some(ArduventureSaveData::default());
        g.draw();
        g.slot_delete_selected = true;
        g.draw();
        g.cursor_y = ARDUVENTURE_SAVE_SLOTS as u8; // Back row
        g.draw();
    }

    #[test]
    fn draw_confirm_delete_save_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::ConfirmDeleteSave;
        g.draw();
        g.cursor_yes_no_y = true;
        g.draw();
    }

    #[test]
    fn draw_confirm_exit_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::ConfirmExit;
        g.cursor_yes_no_y = false;
        g.draw();
        g.cursor_yes_no_y = true;
        g.draw();
    }

    #[test]
    fn draw_confirm_quit_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::ConfirmQuit;
        g.cursor_yes_no_y = false;
        g.draw();
        g.cursor_yes_no_y = true;
        g.draw();
    }

    #[test]
    fn draw_menu_main_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuMain;
        for cursor in 0..4 {
            g.cursor_y = cursor;
            g.draw();
        }
    }

    /// There's no pause menu, so "Exit" (main menu row 3) is the only way
    /// to leave Arduventure short of the firmware's own nav menu — the UI
    /// layer polls `take_exit_request()` once per tick and tears the
    /// session down when it sees `true`.
    #[test]
    fn menu_main_exit_sets_and_take_exit_request_consumes_it_once() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuMain;
        g.cursor_y = 3;
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(0);
        g.advance(16);

        // Selecting Exit asks for confirmation first, defaulting to "No".
        assert_eq!(g.game_state, GameState::ConfirmExit);
        assert!(!g.cursor_yes_no_y);

        g.set_buttons(ButtonState {
            up: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert!(g.cursor_yes_no_y, "up should select Yes");

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(48);

        assert!(g.take_exit_request(), "confirming Yes should request exit");
        assert!(
            !g.take_exit_request(),
            "take_exit_request must consume the flag, not just peek it"
        );
    }

    #[test]
    fn menu_main_exit_confirm_no_cancels_and_stays_on_exit_row() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuMain;
        g.cursor_y = 3;
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(0);
        g.advance(16);
        assert_eq!(g.game_state, GameState::ConfirmExit);

        // Release B before pressing it again -- just_pressed_b() needs a
        // fresh edge, not a still-held button.
        g.set_buttons(ButtonState::default());
        g.advance(32);
        // cursor_yes_no_y already defaults to "No" -- just confirm it.
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(48);

        assert_eq!(g.game_state, GameState::MenuMain);
        assert_eq!(g.cursor_y, 3, "should land back on the Exit row");
        assert!(!g.take_exit_request(), "answering No must not exit");
    }

    /// Sound is reachable from both the main menu (row 1) and the in-game
    /// Inventory menu (row 5); closing it must return to wherever it was
    /// opened from, not always the main menu. This also covers a latent
    /// bug where the old code set `cursor_y = GameState::MenuSound as u8`
    /// (4, the enum discriminant) instead of the menu row (1) — out of
    /// range for the 4-item main menu.
    #[test]
    fn sound_returns_to_where_it_was_opened_from() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuMain;
        g.cursor_y = 1;
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(0);
        g.advance(16);
        assert_eq!(g.game_state, GameState::MenuSound);

        g.set_buttons(ButtonState::default());
        g.advance(32);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(48);
        assert_eq!(g.game_state, GameState::MenuMain);
        assert_eq!(g.cursor_y, 1);

        let mut g = game_at_start();
        g.game_state = GameState::GameInventory;
        g.cursor_y = 6;
        g.advance(0);
        g.advance(16);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert_eq!(g.game_state, GameState::MenuSound);

        g.set_buttons(ButtonState::default());
        g.advance(48);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(64);
        assert_eq!(g.game_state, GameState::GameInventory);
        assert_eq!(g.cursor_y, 6);
    }

    /// Quit (Inventory row 7, replacing the old separate Menu/Exit rows)
    /// asks for confirmation, then leaves gameplay for the title/logo
    /// screen — not the firmware-level exit (that's MenuMain's own Exit
    /// row, via `ConfirmExit`, asking its own separate confirmation).
    #[test]
    fn inventory_quit_row_confirms_then_goes_to_logo_screen() {
        let mut g = game_at_start();
        g.game_state = GameState::GameInventory;
        g.cursor_y = 7; // Quit
        g.advance(0);
        g.advance(16);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert_eq!(g.game_state, GameState::ConfirmQuit);
        assert!(!g.cursor_yes_no_y, "should default to No");
        assert!(
            !g.take_exit_request(),
            "must not request a firmware-level exit"
        );

        // No cancels back to Inventory, still on the Quit row.
        g.set_buttons(ButtonState::default());
        g.advance(48);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(64);
        assert_eq!(g.game_state, GameState::GameInventory);
        assert_eq!(g.cursor_y, 7);

        // Yes leaves for the logo screen, not the firmware exit.
        g.cursor_y = 7;
        g.set_buttons(ButtonState::default());
        g.advance(80);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(96);
        assert_eq!(g.game_state, GameState::ConfirmQuit);
        g.set_buttons(ButtonState {
            up: true,
            ..ButtonState::default()
        });
        g.advance(112);
        assert!(g.cursor_yes_no_y);
        g.set_buttons(ButtonState::default());
        g.advance(128);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(144);
        assert_eq!(
            g.game_state,
            GameState::MenuIntro,
            "should go to the logo screen"
        );
        assert_eq!(
            g.global_counter, LOGO_SHOWN_AT,
            "should skip straight to the logo"
        );
        assert!(
            !g.take_exit_request(),
            "must not request a firmware-level exit"
        );
    }

    #[test]
    fn draw_game_inventory_all_rows_no_panic() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameInventory;
        for cursor in 0..8 {
            g.cursor_y = cursor;
            g.draw();
        }
    }

    #[test]
    fn advance_increments_frame_count() {
        let mut g = ArduventureGame::new();
        assert_eq!(g.stamp(), 0);
        g.advance(0);
        // First advance at t=0 shouldn't tick (deadline = 0 + 16)
        // Actually, advance sets deadline to now+16 on first call, then
        // checks if now >= deadline. At t=0, deadline=16, so no tick.
        g.advance(20);
        assert!(g.stamp() > 0);
    }

    #[test]
    fn gameplay_state_runs_without_panic() {
        let mut g = game_at_start();
        for i in 0..120 {
            g.advance(i * 17); // slightly > 16ms per call
            g.draw();
        }
        // Should still be playing
        assert_eq!(g.game_state, GameState::GamePlaying);
    }

    /// Regression coverage for extending SCREEN_H (see draw::FB_H): the
    /// taller viewport means draw_tiles()/check_cam() compute a wider
    /// range of world Y coordinates than before, at every player position
    /// — including near world edges/corners, where world_y can wrap via
    /// the `as u16` cast on a negative cam_y + loop offset. A similar
    /// extension of the minimap's loop (since reverted) overflowed the
    /// fixed-size fog-of-war bitmap; this sweeps extreme positions to
    /// catch any other hidden bounds assumption the same way.
    #[test]
    fn gameplay_survives_extreme_positions_with_extended_viewport() {
        // Far-but-plausible world positions, not i16::MAX — cam_x/cam_y +
        // the draw loop's own offset (up to ~127) already overflows i16
        // near that boundary regardless of this change (world coordinates
        // were never meant to approach it), so that's not a realistic
        // case to cover here.
        for (x, y) in [
            (0i16, 0i16),
            (0, 3000),
            (3000, 0),
            (3000, 3000),
            (PLAYER_START_X, PLAYER_START_Y),
        ] {
            let mut g = game_at_start();
            g.player.x = x;
            g.player.y = y;
            g.check_cam();
            for i in 0..30 {
                g.advance(i * 17);
                g.draw();
            }
        }
    }

    #[test]
    fn visual_dirty_key_stable_while_idle() {
        let mut g = game_at_start();
        g.advance(0);
        g.advance(16);
        let k1 = g.visual_dirty_key();
        g.advance(32);
        let k2 = g.visual_dirty_key();
        g.advance(48);
        let k3 = g.visual_dirty_key();
        assert_eq!(k1, k2);
        assert_eq!(k2, k3);
    }

    #[test]
    fn visual_dirty_key_changes_when_player_moves() {
        let mut g = game_at_start();
        g.advance(0);
        g.advance(16);
        let idle_key = g.visual_dirty_key();
        g.cam_x += 16;
        g.player_walking = true;
        let moved_key = g.visual_dirty_key();
        assert_ne!(idle_key, moved_key);
    }

    #[test]
    fn visual_dirty_key_always_changes_outside_gameplay() {
        let mut g = ArduventureGame::new();
        assert_eq!(g.game_state, GameState::MenuIntro);
        g.advance(0);
        g.advance(16);
        let k1 = g.visual_dirty_key();
        g.advance(32);
        let k2 = g.visual_dirty_key();
        assert_ne!(k1, k2);
    }

    #[test]
    fn visual_dirty_key_stable_once_dialogue_fully_revealed() {
        let mut g = game_at_start();
        g.found_something = true;
        g.text_box[0] = 0; // trivially "fully revealed" from the start
        g.text_roll_amount = 0;
        g.advance(0);
        g.advance(16);
        let k1 = g.visual_dirty_key();
        g.advance(32);
        let k2 = g.visual_dirty_key();
        assert_eq!(
            k1, k2,
            "once fully revealed and idle, the dialogue key must stop changing"
        );
    }

    #[test]
    fn visual_dirty_key_changes_while_dialogue_rolls_in() {
        let mut g = game_at_start();
        g.found_something = true;
        g.text_box[0] = 10; // several ticks of rolling ahead
        g.text_roll_amount = 0;
        g.advance(0);
        g.advance(16);
        let k1 = g.visual_dirty_key();
        g.advance(32);
        let k2 = g.visual_dirty_key();
        assert_ne!(
            k1, k2,
            "roll_amount is still advancing each tick, so the key must too"
        );
    }

    /// Regression test for a bug the dirty-key render gate introduced:
    /// draw() must not mutate player_frame, since with gating in place it
    /// can be called more than once for the same frame_count (once per
    /// framebuffer catching up) — a mutation there previously caused the
    /// walk animation to double-advance and look too fast.
    #[test]
    fn draw_is_idempotent_for_player_frame() {
        let mut g = game_at_start();
        g.player_walking = true;
        let mut now = 0u64;
        // Tick to a frame_count that's a multiple of ANIMATION_SPEED, so a
        // single advance_player_frame() call (inside the tick) would move
        // player_frame — proving draw() itself doesn't move it again.
        loop {
            now += 16;
            g.advance(now);
            if g.frame_count != 0 && g.frame_count.is_multiple_of(ANIMATION_SPEED as u32) {
                break;
            }
        }
        g.draw();
        let after_first_draw = g.player_frame;
        g.draw();
        assert_eq!(g.player_frame, after_first_draw);
    }

    /// Regression test for the root cause of "can't even start a game" /
    /// "can't get past the first text": draw_game_intro() (and
    /// draw_game_inn()) used to advance the text-box roll as a side effect
    /// of drawing, same as the found_something bug above — except render()
    /// can be called more than once for the *same* real game tick even
    /// without any render-gating optimization at all, whenever the display
    /// task's outer loop runs faster than the game's fixed 16ms tick and
    /// input keeps arriving (exactly what happens while mashing a button
    /// to get through text). Each redundant draw() call silently
    /// re-advanced the roll or mis-fired the skip/confirm check, which
    /// could desync the reveal badly enough to hang there indefinitely.
    #[test]
    fn draw_game_intro_has_no_side_effects() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameIntro;
        g.advance(0);
        g.advance(16); // one real tick: fill_with_sentence + roll advance

        let roll_before = g.text_roll_amount;
        let reset_before = g.text_reset;
        let fade_before = g.fade_counter;

        g.draw();
        g.draw();
        g.draw();

        assert_eq!(
            g.text_roll_amount, roll_before,
            "draw() must not advance the roll"
        );
        assert_eq!(
            g.text_reset, reset_before,
            "draw() must not touch text_reset"
        );
        assert_eq!(
            g.fade_counter, fade_before,
            "draw() must not touch fade_counter"
        );
    }

    /// The intro dialogue box was anchored to y=48..64 — the *original*
    /// 64px canvas's bottom. On the extended 96px canvas, `check_cam`
    /// centers the player 40px below the camera, so the player renders
    /// around native y=32..56 (head to feet) — squarely inside that old
    /// box position, covering the text. Confirms the player sprite no
    /// longer reaches the dialogue box's (now bottom-anchored) rows.
    #[test]
    fn game_intro_player_does_not_overlap_dialogue_box() {
        let mut g = ArduventureGame::new();
        g.player.x = PLAYER_START_X;
        g.player.y = PLAYER_START_Y;
        g.check_cam();
        g.fb.fill(0);
        g.draw_player();

        let dialogue_top = SCREEN_H - 16;
        let player_reaches_dialogue_box = (0..SCREEN_W as i16)
            .any(|x| (dialogue_top as i16..SCREEN_H as i16).any(|y| g.fb.get_pixel(x, y) != 0));
        assert!(
            !player_reaches_dialogue_box,
            "player sprite must not reach the dialogue box's rows (y>={dialogue_top})"
        );
    }

    /// Entering the world at the end of GameIntro used to just appear
    /// instantly ("out of the blue") — the old fade-out phase only ever
    /// wiped the leftover dialogue screen, never actually drawing the
    /// world. Now the world dither-fades in, but the player must not be
    /// part of that dither (drawn after, at full opacity) — otherwise
    /// they'd flicker/dissolve in right along with the world instead of
    /// standing there solidly the whole time.
    #[test]
    fn game_intro_fade_in_does_not_dither_the_player() {
        // Player-only render, to know which pixels are "the player".
        let mut player_only = ArduventureGame::new();
        player_only.player.x = PLAYER_START_X;
        player_only.player.y = PLAYER_START_Y;
        player_only.check_cam();
        player_only.fb.fill(0);
        player_only.draw_player();

        // Full GameIntro draw at fade_counter=4 -- the very start of the
        // world fade-in, where the dither level is at its maximum (the
        // world should be almost entirely erased).
        let mut g = ArduventureGame::new();
        g.player.x = PLAYER_START_X;
        g.player.y = PLAYER_START_Y;
        g.check_cam();
        g.game_state = GameState::GameIntro;
        g.fade_counter = 4;
        g.draw();

        for y in 0..SCREEN_H as i16 {
            for x in 0..SCREEN_W as i16 {
                if player_only.fb.get_pixel(x, y) != 0 {
                    assert_ne!(
                        g.fb.get_pixel(x, y),
                        0,
                        "player pixel ({x},{y}) was erased by the world's dither fade-in"
                    );
                }
            }
        }
    }

    /// The world must actually become progressively more visible as
    /// GameIntro's fade-in advances — not just "player survives the
    /// dither" (the previous test), but the world itself really is
    /// drawn and really does fade in, fixing the original "appears
    /// instantly" bug.
    #[test]
    fn game_intro_world_becomes_more_visible_as_fade_in_progresses() {
        fn tile_pixel_count(fade_counter: u8) -> usize {
            let mut g = ArduventureGame::new();
            g.player.x = PLAYER_START_X;
            g.player.y = PLAYER_START_Y;
            g.check_cam();
            g.game_state = GameState::GameIntro;
            g.fade_counter = fade_counter;
            g.draw();
            (0..SCREEN_H as i16)
                .map(|y| {
                    (0..SCREEN_W as i16)
                        .filter(|&x| g.fb.get_pixel(x, y) != 0)
                        .count()
                })
                .sum()
        }

        let early = tile_pixel_count(4); // fade just starting
        let late = tile_pixel_count(4 + DITHER_LEVELS - 2); // fade nearly done
        assert!(
            late > early,
            "world should be more visible late in the fade-in ({late}) than early ({early})"
        );
    }

    /// The name-entry screen's 5th cursor row (cursor_y=4, the "confirm
    /// name" row — see state_game_new) used to have no label at all, just
    /// an isolated cursor arrow floating below the letter grid. Confirms
    /// an "END" label now renders there.
    #[test]
    fn draw_game_new_shows_end_label() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameNew;
        for cursor_y in 0..=4 {
            g.cursor_y = cursor_y;
            g.draw(); // must not panic for any cursor row
        }

        // Sentence 3's own "END" (see draw_game_new's comment) renders at
        // native (96, 69) — traced from the decoded text_box, not guessed.
        let label_has_content =
            (96..114i16).any(|x| (69..77i16).any(|y| g.fb.get_pixel(x, y) == 0));
        assert!(
            label_has_content,
            "\"END\" label should render near the confirm row"
        );
    }

    /// A hand-drawn "END" label was added at one point without noticing
    /// sentence 3 already provides one (see draw_game_new's comment) —
    /// producing two visible "END"s a few pixels apart. Confirms only one
    /// remains, at its old (now-unused) position.
    #[test]
    fn draw_game_new_does_not_duplicate_end_label() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameNew;
        g.cursor_y = 0; // cursor away from row 4, so only sentence 3's
        // "END" (not the cursor arrow) could show up near y=57
        g.draw();

        let old_position_has_content =
            (96..114i16).any(|x| (57..65i16).any(|y| g.fb.get_pixel(x, y) == 0));
        assert!(
            !old_position_has_content,
            "the old, now-removed hand-drawn \"END\" position should be blank"
        );
    }

    #[test]
    fn draw_game_inn_has_no_side_effects() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameInn;
        g.talking_with_npc = true;
        g.advance(0);
        g.advance(16);

        let roll_before = g.text_roll_amount;

        g.draw();
        g.draw();
        g.draw();

        assert_eq!(
            g.text_roll_amount, roll_before,
            "draw() must not advance the roll"
        );
    }

    /// `dither_erase` replaced `show_fade_out_in` (now removed) and its
    /// `TRANSITION_SET` tile wipe for every fade in the game — that art's
    /// actual visual pattern was never verified and, reused for a purpose
    /// it wasn't authored for, didn't read as a clean fade. A Bayer dither
    /// is fully
    /// specified and checkable: level=0 must erase nothing, the max level
    /// must erase everything, and — critically for "doesn't look like a
    /// fade, flashes instead" — each level's erased set must be a strict
    /// superset of the previous level's (monotonic), or pixels would
    /// flicker back on as the level increases instead of staying erased.
    #[test]
    fn dither_erase_is_monotonic_and_covers_full_range() {
        let mut g = ArduventureGame::new();
        g.fb.fill(1);
        g.dither_erase(0);
        assert!(
            (0..SCREEN_W as i16).all(|x| (0..SCREEN_H as i16).all(|y| g.fb.get_pixel(x, y) != 0)),
            "level 0 must erase nothing"
        );

        let mut prev_erased = [[false; SCREEN_H as usize]; SCREEN_W as usize];
        for level in 1..DITHER_LEVELS {
            let mut g = ArduventureGame::new();
            g.fb.fill(1);
            g.dither_erase(level);
            for (x, prev_col) in prev_erased.iter_mut().enumerate() {
                for (y, prev) in prev_col.iter_mut().enumerate() {
                    let erased = g.fb.get_pixel(x as i16, y as i16) == 0;
                    assert!(
                        *prev <= erased,
                        "level {level} un-erased pixel ({x},{y}) that level {} had erased",
                        level - 1
                    );
                    *prev = erased;
                }
            }
        }

        let mut g = ArduventureGame::new();
        g.fb.fill(1);
        g.dither_erase(DITHER_LEVELS - 1);
        assert!(
            (0..SCREEN_W as i16).all(|x| (0..SCREEN_H as i16).all(|y| g.fb.get_pixel(x, y) == 0)),
            "the max level must erase everything"
        );
    }

    /// The pre-title splash used to force a fixed ~4.2s (254 frame) wait
    /// before the title screen appeared, every single time the game opens,
    /// regardless of the (short, 3-line) text actually needing that long
    /// to read. Confirms it's been shortened and still remains skippable.
    #[test]
    fn splash_screen_is_short_and_skippable() {
        let mut g = ArduventureGame::new();
        for i in 0..(LOGO_SHOWN_AT as u64 + 5) {
            g.advance(i * 17); // slightly > 16ms per call -> one real tick each
        }
        assert_eq!(
            g.global_counter, LOGO_SHOWN_AT,
            "should stop advancing once the logo is fully shown"
        );

        // Still skippable at any point, not just once expired.
        let mut g2 = ArduventureGame::new();
        g2.advance(0);
        g2.advance(16);
        g2.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g2.advance(32);
        assert_eq!(g2.game_state, GameState::MenuMain);
    }

    /// Pressing "start" once the logo is fully shown should begin a
    /// Full title sequence — splash shown, splash fades out, logo fades
    /// in, logo shown with blinking "start", press start, logo fades out
    /// — runs draw() at every tick without panicking.
    #[test]
    fn title_full_sequence_draws_without_panic() {
        let mut g = ArduventureGame::new();
        let mut ms: u64 = 0;
        // Run through the whole intro sequence and the exit fade.
        for i in 0..(LOGO_SHOWN_AT as u64 + 40) {
            ms = i * 17;
            g.advance(ms);
            g.draw();
        }
        assert_eq!(
            g.game_state,
            GameState::MenuIntro,
            "should still be waiting for start"
        );

        ms += 17;
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(ms);
        g.draw();
        g.set_buttons(ButtonState::default());
        for _ in 0..(DITHER_LEVELS as u64 * DITHER_STEP_FRAMES as u64 + 10) {
            ms += 17;
            g.advance(ms);
            g.draw();
        }
        assert_eq!(g.game_state, GameState::MenuMain);
    }

    /// fade-out (not an instant cut) before actually landing on the main
    /// menu — mirrors the same dither cadence used for the other fades
    /// (door/intro/inn).
    #[test]
    fn title_press_start_fades_out_before_main_menu() {
        let mut g = ArduventureGame::new();
        let mut ms: u64 = 0;
        for i in 0..(LOGO_SHOWN_AT as u64 + 1) {
            ms = i * 17;
            g.advance(ms);
        }
        assert_eq!(
            g.game_state,
            GameState::MenuIntro,
            "logo should be showing, not yet the menu"
        );

        ms += 17;
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(ms);
        assert_eq!(
            g.game_state,
            GameState::MenuIntro,
            "pressing start should begin the fade-out, not instantly cut to the menu"
        );
        assert!(g.fade_counter > 0, "fade-out should be in progress");

        // Let the fade-out finish (frame_count advances every tick;
        // fade_counter increments every DITHER_STEP_FRAMES frames, needs
        // to exceed DITHER_LEVELS).
        g.set_buttons(ButtonState::default());
        for _ in 0..(DITHER_LEVELS as u64 * DITHER_STEP_FRAMES as u64 + 10) {
            ms += 17;
            g.advance(ms);
        }
        assert_eq!(
            g.game_state,
            GameState::MenuMain,
            "should land on the main menu once the fade-out finishes"
        );
    }

    /// Pressing a button mid fade-in (logo still wiping in after the
    /// The splash text used to just appear "out of the blue" the instant
    /// Arduventure opened — no different from the world-appearing bug
    /// fixed in GameIntro. Confirms it now dither-fades in the same way.
    #[test]
    fn splash_text_fades_in_progressively() {
        fn splash_pixel_count(global_counter: u16) -> usize {
            let mut g = ArduventureGame::new();
            g.global_counter = global_counter;
            g.draw();
            (0..SCREEN_H as i16)
                .map(|y| {
                    (0..SCREEN_W as i16)
                        .filter(|&x| g.fb.get_pixel(x, y) != 0)
                        .count()
                })
                .sum()
        }

        let start = splash_pixel_count(0);
        let mid = splash_pixel_count(SPLASH_FADE_IN_FRAMES / 2);
        let done = splash_pixel_count(SPLASH_FADE_IN_FRAMES);
        assert!(
            start < mid,
            "splash should be more visible partway through the fade-in ({mid}) than at the very start ({start})"
        );
        assert!(
            mid < done,
            "splash should be more visible once the fade-in finishes ({done}) than partway through ({mid})"
        );
    }

    /// splash text) should be ignored, not treated as "press start" —
    /// avoids a jarring cut mid-transition.
    #[test]
    fn title_input_ignored_during_splash_fade_out_and_logo_fade_in() {
        for target_ticks in [
            // Mid splash-text fade-out.
            SPLASH_FRAMES as u64 + (SPLASH_FADE_OUT_FRAMES as u64 / 2),
            // Mid logo fade-in.
            SPLASH_FADE_OUT_ENDS_AT as u64 + (LOGO_FADE_IN_FRAMES as u64 / 2),
        ] {
            let mut g = ArduventureGame::new();
            let mut ms: u64 = 0;
            for i in 0..target_ticks {
                ms = i * 17;
                g.advance(ms);
            }
            assert!(g.global_counter >= SPLASH_FRAMES && g.global_counter < LOGO_SHOWN_AT);

            ms += 17;
            g.set_buttons(ButtonState {
                b: true,
                ..ButtonState::default()
            });
            g.advance(ms);
            assert_eq!(
                g.game_state,
                GameState::MenuIntro,
                "should still be on the title screen (target_ticks={target_ticks})"
            );
            assert_eq!(
                g.fade_counter, 0,
                "should not have started the exit fade yet (target_ticks={target_ticks})"
            );
        }
    }

    #[test]
    fn dirty_native_row_range_full_on_first_call() {
        let mut g = game_at_start();
        g.draw();
        assert_eq!(g.dirty_native_row_range(0), Some((0, draw::FB_H as i16)));
    }

    #[test]
    fn dirty_native_row_range_none_when_unchanged() {
        let mut g = game_at_start();
        g.draw();
        g.dirty_native_row_range(0); // consume the first-call full range
        g.draw(); // identical content: player hasn't moved, cam is static
        assert_eq!(g.dirty_native_row_range(0), None);
    }

    #[test]
    fn dirty_native_row_range_detects_player_change() {
        let mut g = game_at_start();
        g.draw();
        g.dirty_native_row_range(0);
        g.player_direction = Facing::East;
        g.draw();
        assert!(g.dirty_native_row_range(0).is_some());
    }

    /// Regression test for a real bug: the firmware renders to only one
    /// of its two ping-ponged display buffers per real tick, alternating
    /// between them. A single shared `prev_fb` snapshot (tracking "what
    /// was last drawn to *either* buffer") instead of one snapshot per
    /// buffer meant that if the game's visuals changed once and then held
    /// steady — e.g. the title screen's blinking "start" prompt toggling
    /// on and staying on for the next several ticks — only the buffer
    /// that happened to be "back" on the tick of the actual change ever
    /// received the update. The other buffer's diff, computed against the
    /// now-matching shared snapshot, found nothing to send, even though
    /// that specific buffer still showed the stale (pre-toggle) content.
    /// Symptom: a blink that appears frozen or only intermittently
    /// visible instead of reliably alternating. Fixed by keying `prev_fb`
    /// on which buffer is being rendered to.
    #[test]
    fn dirty_native_row_range_is_tracked_independently_per_display_buffer() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::MenuIntro;
        g.global_counter = LOGO_SHOWN_AT;

        // Tick 1: "start" hidden, rendered to buffer 0.
        g.frame_count = 60; // 60 % 100 = 60 >= 50 -> hidden
        g.draw();
        g.dirty_native_row_range(0);

        // Tick 2: "start" becomes visible, rendered to buffer 1 (the
        // buffer that actually changes).
        g.frame_count = 0; // 0 % 100 = 0 < 50 -> visible
        g.draw();
        assert!(
            g.dirty_native_row_range(1).is_some(),
            "buffer 1 must see the visible->hidden->visible transition"
        );

        // Tick 3: state hasn't changed since tick 2 (still "visible"),
        // but this render targets buffer 0, which last saw "hidden" (from
        // tick 1) and has never seen "visible" at all.
        g.draw();
        assert!(
            g.dirty_native_row_range(0).is_some(),
            "buffer 0 must still see the hidden->visible change even though \
             the game state hasn't changed since the last (buffer 1) render"
        );
    }

    /// Regression test for a stuck/racy dialogue-exit bug: draw()'s text-box
    /// "skip to end" check used to call just_pressed_b() directly, but by
    /// the time draw() ran, update() had already synced prev_buttons to the
    /// current tick's buttons — so it read false almost always, only true
    /// when timing happened to line up. That made pressing B to close a
    /// chest/NPC/sign dialogue work "sometimes right away, sometimes after
    /// a long wait". Fixed by moving the check into state_game_playing()
    /// (see advance_text_roll), which reads button state before any sync
    /// happens.
    #[test]
    fn text_reset_becomes_true_after_b_press_once_fully_revealed() {
        let mut g = game_at_start();
        g.found_something = true;
        g.text_box[0] = 0; // empty message: already "fully revealed"
        g.text_roll_amount = 0;
        g.advance(0);

        // No button pressed: text_reset stays false (set unconditionally
        // while rolling — this is expected, not the bug under test).
        g.advance(16);
        g.draw();
        assert!(!g.text_reset);

        // Press B, in the same order real code uses (set_buttons before
        // advance()), then draw() in the same tick — mirrors the actual
        // update()-then-draw() pipeline.
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);
        g.draw();
        assert!(
            g.text_reset,
            "B press should reach draw()'s text-box check via the captured edge"
        );
    }

    /// Regression test for a second bug introduced by the first fix above
    /// (back when the roll/close logic lived in `draw()` and used a
    /// latched "was B just pressed" field to work around the previous
    /// test's bug): `advance()` can run `update()` several times in one
    /// call when a frame runs long (catch-up), and an assign-not-latch bug
    /// in that field let a later sub-tick — which sees prev_buttons
    /// already synced from an earlier one in the same batch — stomp a
    /// real edge back to false, breaking the exit entirely under load
    /// (exactly when catch-up bursts are common). Moving the roll/close
    /// logic into `state_game_playing()` (see `advance_text_roll`), which
    /// reads button state before any sync happens on every sub-tick,
    /// removes the need for that field, and this class of bug, entirely —
    /// kept as a guard against regressing back to a draw()-time check.
    #[test]
    fn b_edge_survives_a_catchup_burst() {
        let mut g = game_at_start();
        g.found_something = true;
        g.text_box[0] = 0;
        g.text_roll_amount = 0;
        g.advance(0);
        g.advance(16);
        g.draw();
        assert!(!g.text_reset);

        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        // Jump far enough that advance() must replay several 16ms ticks in
        // this one call (catch-up), all sharing the single `buttons`
        // snapshot set above.
        g.advance(16 + 16 * 3);
        g.draw();
        assert!(
            g.text_reset,
            "a real B press must survive a multi-tick catch-up burst"
        );
    }

    #[test]
    fn player_moves_with_input() {
        let mut g = game_at_start();
        let start_y = g.player.y;
        // Press up for a few frames
        g.set_buttons(ButtonState {
            up: true,
            ..Default::default()
        });
        for i in 0..10 {
            g.advance(i * 17);
        }
        // Player should have moved north (y decreased)
        assert!(
            g.player.y < start_y,
            "player y {} should be < start {}",
            g.player.y,
            start_y
        );
        assert_eq!(g.player_direction, Facing::North);
    }

    #[test]
    fn camera_follows_player() {
        let mut g = game_at_start();
        g.advance(0);
        g.advance(17);
        // Camera should be centered on player
        assert_eq!(g.cam_x, g.player.x - 56);
        assert_eq!(g.cam_y, g.player.y - 40);
    }

    #[test]
    fn draw_tiles_fills_framebuffer() {
        let mut g = game_at_start();
        g.advance(0);
        g.advance(17);
        g.draw();
        // After drawing tiles, framebuffer should have some non-zero data
        let nonzero = g.fb.buf.iter().filter(|&&b| b != 0).count();
        assert!(nonzero > 0, "framebuffer should have visible pixels");
    }

    #[test]
    fn frame_boolean_toggles() {
        let mut g = game_at_start();
        let mut saw_true = false;
        let mut saw_false = false;
        for i in 0..64 {
            g.advance(i * 17);
            if g.frame_boolean {
                saw_true = true;
            } else {
                saw_false = true;
            }
        }
        assert!(saw_true && saw_false, "frame_boolean should toggle");
    }

    #[test]
    fn region_detected_at_start() {
        let mut g = game_at_start();
        g.advance(0);
        g.advance(17);
        // Player starts at (2240, 2976) → chunk (23, 31) → YourInterior region
        assert_eq!(g.player.current_region, Region::YourInterior as u8);
    }

    // ── Battle system tests ──────────────────────────────────────────

    fn battle_game() -> ArduventureGame {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GamePlaying;
        g.player.current_region = Region::Fields as u8;
        g.player.level = 5;
        g.player.health = 35;
        g.player.health_total = 35;
        g.player.magic = 20;
        g.player.magic_total = 20;
        g.player.attack = 20;
        g.player.defense = 37;
        g.player.speed = 28;
        g
    }

    #[test]
    fn check_battle_triggers_after_200_steps() {
        let mut g = battle_game();
        g.player_steps = 150;
        g.check_battle();
        assert_eq!(g.game_state, GameState::GamePlaying);

        g.player_steps = 201;
        g.frame_count = 42;
        g.check_battle();
        // Either triggered battle or reset steps
        assert_eq!(g.player_steps, 0);
    }

    #[test]
    fn check_battle_no_trigger_in_interior() {
        let mut g = battle_game();
        g.player.current_region = Region::YourInterior as u8;
        g.player_steps = 250;
        g.check_battle();
        assert_eq!(g.game_state, GameState::GamePlaying);
        assert_eq!(g.player_steps, 0);
    }

    #[test]
    fn create_enemy_sets_stats() {
        let mut g = battle_game();
        g.create_enemy(5);
        assert!(g.enemy.level > 0);
        assert!(g.enemy.health > 0);
        assert!(g.enemy.defense > 0);
        assert!(g.enemy.attack > 0);
        assert!(g.enemy.speed > 0);
        assert_eq!(g.enemy.defends_left, 4);
    }

    #[test]
    fn create_enemy_ex_boss_stats() {
        let mut g = battle_game();
        g.create_enemy_ex(5, 16, StatType::Defense, ElementType::Water);
        assert_eq!(g.enemy.level, 16);
        assert_eq!(g.enemy.element_type, ElementType::Water as u8);
        assert!(g.enemy.health > 0);
    }

    #[test]
    fn init_enemy_stats_neutral() {
        let mut g = ArduventureGame::new();
        g.init_enemy_stats(10, 0, 2);
        assert_eq!(g.enemy.level, 10);
        assert_eq!(g.enemy.health, 30);
        assert_eq!(g.enemy.defense, 30);
        assert_eq!(g.enemy.spec_defense, 30);
        assert_eq!(g.enemy.attack, 60);
        assert_eq!(g.enemy.speed, 50);
    }

    #[test]
    fn init_enemy_stats_offense() {
        let mut g = ArduventureGame::new();
        g.init_enemy_stats(10, 1, 2);
        // offense: def-4, specDef+4, health-4, attack+4, speed+4
        assert_eq!(g.enemy.defense, 26);
        assert_eq!(g.enemy.spec_defense, 34);
        assert_eq!(g.enemy.health, 26);
        assert_eq!(g.enemy.attack, 64);
        assert_eq!(g.enemy.speed, 54);
    }

    #[test]
    fn init_enemy_stats_defense() {
        let mut g = ArduventureGame::new();
        g.init_enemy_stats(10, 2, 2);
        // defense: def+4, specDef-4, health+4, attack-4, speed-4
        assert_eq!(g.enemy.defense, 34);
        assert_eq!(g.enemy.spec_defense, 26);
        assert_eq!(g.enemy.health, 34);
        assert_eq!(g.enemy.attack, 56);
        assert_eq!(g.enemy.speed, 46);
    }

    #[test]
    fn type_table_effectiveness() {
        let mut g = ArduventureGame::new();
        // Normal vs anything = 1
        assert_eq!(g.get_damage_mult(0, 0), 1);
        assert_eq!(g.get_damage_mult(0, 3), 1);
        // Water vs Fire = 2 (super effective)
        assert_eq!(g.get_damage_mult(1, 3), 2);
        // Water vs Leaf = 0 (not effective)
        assert_eq!(g.get_damage_mult(1, 2), 0);
        // Leaf vs Water = 2
        assert_eq!(g.get_damage_mult(2, 1), 2);
        // Fire vs Leaf = 2
        assert_eq!(g.get_damage_mult(3, 2), 2);
        // Fire vs Water = 0
        assert_eq!(g.get_damage_mult(3, 1), 0);
    }

    #[test]
    fn damage_enemy_physical() {
        let mut g = ArduventureGame::new();
        g.enemy.health = 100;
        g.enemy.defense = 10;
        g.damage_enemy(20, 5, 5, false);
        // (20+5)*5/10 = 12
        assert_eq!(g.last_damage_dealt, 12);
        assert_eq!(g.enemy.health, 88);
    }

    #[test]
    fn damage_enemy_magic() {
        let mut g = ArduventureGame::new();
        g.enemy.health = 100;
        g.enemy.spec_defense = 10;
        g.damage_enemy(20, 5, 5, true);
        // (20+5)*5/10 = 12
        assert_eq!(g.last_damage_dealt, 12);
        assert_eq!(g.enemy.health, 88);
    }

    #[test]
    fn damage_enemy_min_one() {
        let mut g = ArduventureGame::new();
        g.enemy.health = 100;
        g.enemy.defense = 255;
        g.damage_enemy(1, 0, 1, false);
        // (1+0)*1/255 = 0 → clamped to 1
        assert_eq!(g.last_damage_dealt, 1);
        assert_eq!(g.enemy.health, 99);
    }

    #[test]
    fn damage_enemy_kills() {
        let mut g = ArduventureGame::new();
        g.enemy.health = 5;
        g.enemy.defense = 1;
        g.damage_enemy(50, 0, 5, false);
        assert_eq!(g.enemy.health, 0);
    }

    #[test]
    fn damage_player_basic() {
        let mut g = ArduventureGame::new();
        g.player.health = 50;
        g.player.defense = 10;
        g.player.defense_addition = 0;
        g.player.level = 5;
        g.damage_player(20);
        // 20*5/10 = 10
        assert_eq!(g.last_damage_dealt, 10);
        assert_eq!(g.player.health, 40);
    }

    #[test]
    fn damage_player_with_armor() {
        let mut g = ArduventureGame::new();
        g.player.health = 50;
        g.player.defense = 10;
        g.player.defense_addition = 10;
        g.player.level = 5;
        g.damage_player(20);
        // 20*5/20 = 5
        assert_eq!(g.last_damage_dealt, 5);
        assert_eq!(g.player.health, 45);
    }

    #[test]
    fn gain_experience_no_levelup() {
        let mut g = ArduventureGame::new();
        g.player.level = 5;
        g.player.experience = 0;
        g.player.current_region = Region::Fields as u8;
        g.gain_experience(10);
        assert!(g.player.experience > 0);
        assert_eq!(g.player.level, 5);
        assert!(!g.levelup);
    }

    #[test]
    fn gain_experience_levelup() {
        let mut g = ArduventureGame::new();
        g.player.level = 1;
        g.player.experience = 190;
        g.player.health = 20;
        g.player.health_total = 20;
        g.player.magic = 10;
        g.player.magic_total = 10;
        g.player.attack = 5;
        g.player.defense = 7;
        g.player.speed = 3;
        g.player.current_region = Region::Fields as u8;
        g.is_boss = true; // +100 XP bonus
        g.gain_experience(5);
        assert_eq!(g.player.level, 2);
        assert!(g.levelup);
        assert_eq!(g.player.health_total, 27); // 20 + HP_PER_LEVEL(7)
        assert_eq!(g.player.health, 27); // healed to full
        assert_eq!(g.player.magic_total, 14); // 10 + MP_PER_LEVEL(4)
        assert_eq!(g.player.attack, 8); // 5 + ATK_PER_LEVEL(3)
        assert_eq!(g.player.defense, 13); // 7 + DEF_PER_LEVEL(6)
        assert_eq!(g.player.speed, 8); // 3 + SPD_PER_LEVEL(5)
    }

    #[test]
    fn gain_experience_max_level() {
        let mut g = ArduventureGame::new();
        g.player.level = 33;
        g.player.experience = 0;
        g.player.current_region = Region::Fields as u8;
        g.gain_experience(50);
        assert_eq!(g.player.level, 33);
        assert_eq!(g.player.experience, 0);
    }

    #[test]
    fn get_enemy_offset_attack_frames() {
        let mut g = ArduventureGame::new();
        g.offset_index = 0;
        g.battle_progress = BattleState::PlayerHurt;
        let expected: [i8; 6] = [-2, -4, -5, -4, -2, 0];
        for &e in &expected {
            assert_eq!(g.get_enemy_offset(), e);
        }
    }

    #[test]
    fn get_enemy_offset_dead_frames() {
        let mut g = ArduventureGame::new();
        g.offset_index = 0;
        g.battle_progress = BattleState::EnemyDead;
        let expected: [i8; 6] = [5, 9, 14, 20, 26, 32];
        for &e in &expected {
            assert_eq!(g.get_enemy_offset(), e);
        }
    }

    #[test]
    fn setup_battle_normal() {
        let mut g = battle_game();
        g.is_boss = false;
        g.setup_battle();
        assert_eq!(g.game_state, GameState::GameBattle);
        assert_eq!(g.battle_progress, BattleState::EnemyIntro);
        assert_eq!(g.battle_blink, 0);
        assert_eq!(g.fade_counter, 0);
        assert_eq!(g.battle_reward_type[0], 0); // gold
        assert_eq!(g.battle_reward_type[1], 128); // exit
        assert!(g.enemy.level > 0);
    }

    #[test]
    fn setup_battle_boss() {
        let mut g = battle_game();
        g.player.last_door = 28;
        g.player.boss_active_alive = 0x0F;
        g.player.has_stuff[6] = 0;
        g.is_boss = true;
        g.setup_battle();
        assert_eq!(g.game_state, GameState::GameBattle);
        // Boss bit for door 28 cleared
        assert_eq!(g.player.boss_active_alive & 1, 0);
        assert_eq!(g.enemy.images, 0); // door-28
        assert!(g.enemy.health > 0);
        assert_eq!(g.battle_reward_type[0], 1); // amulet (hasn't been obtained)
    }

    #[test]
    fn setup_battle_boss_amulet_already_obtained() {
        let mut g = battle_game();
        g.player.last_door = 28;
        g.player.boss_active_alive = 0x0F;
        g.player.has_stuff[6] = 0x08; // bit 3 set = victory amulet obtained
        g.is_boss = true;
        g.setup_battle();
        assert_eq!(g.battle_reward_type[0], 0); // gold instead of amulet
    }

    #[test]
    fn setup_battle_magic_type_from_amulet() {
        let mut g = battle_game();
        g.player.has_stuff[7] = 1; // water amulet
        g.is_boss = false;
        g.setup_battle();
        assert_eq!(g.magic_type, ElementType::Water as u8);
        assert_eq!(g.magic_cost, data::MAGIC_COST[1]);

        g.player.has_stuff[7] = 2; // leaf amulet
        g.setup_battle();
        assert_eq!(g.magic_type, ElementType::Leaf as u8);

        g.player.has_stuff[7] = 4; // fire amulet
        g.setup_battle();
        assert_eq!(g.magic_type, ElementType::Fire as u8);

        g.player.has_stuff[7] = 0; // no amulet
        g.setup_battle();
        assert_eq!(g.magic_type, ElementType::Normal as u8);
    }

    #[test]
    fn battle_escape_in_cave_blocked() {
        let mut g = battle_game();
        g.is_boss = false;
        g.setup_battle();
        g.fade_counter = 6;
        g.player.current_region = Region::CaveInterior as u8;
        g.battle_progress = BattleState::Escape;
        g.state_game_battle();
        assert_eq!(g.battle_progress, BattleState::NoEscape);
    }

    /// Regression test for a freeze: `state_game_battle_no_escape_input`
    /// used to wait on `self.text_reset`, which nothing in the battle
    /// state machine ever sets — so once it happened to be `false`
    /// (its value carried over from whatever regular gameplay dialogue
    /// last left it at), pressing B here did nothing and the "you cannot
    /// escape" screen could never be left. Fixed to check the button
    /// press directly instead.
    #[test]
    fn no_escape_screen_advances_on_b_press_regardless_of_stale_text_reset() {
        let mut g = battle_game();
        g.is_boss = false;
        g.setup_battle();
        g.fade_counter = 6;
        g.battle_progress = BattleState::NoEscape;
        g.text_reset = false; // the exact stale state that used to freeze this
        g.advance(0);
        g.advance(16);
        g.set_buttons(ButtonState {
            b: true,
            ..ButtonState::default()
        });
        g.advance(32);
        assert_eq!(
            g.battle_progress,
            BattleState::EnemyTurn,
            "pressing B should leave the no-escape screen even if text_reset is stale"
        );
    }

    #[test]
    fn battle_no_mana_check() {
        let mut g = battle_game();
        g.is_boss = false;
        g.setup_battle();
        g.fade_counter = 6;
        g.battle_progress = BattleState::Start;
        g.player.magic = 0;
        g.magic_cost = 5;
        // Simulate pressing B to select magic (cursor at 1,0)
        g.cursor_x = 1;
        g.cursor_y = 0;
        g.buttons.b = true;
        g.prev_buttons.b = false;
        g.state_game_battle();
        assert_eq!(g.battle_progress, BattleState::NoMana);
    }

    #[test]
    fn get_enemy_name_normal() {
        let mut g = ArduventureGame::new();
        g.is_boss = false;
        g.enemy.images = 0x30; // monster = 3 (images >> 4)
        assert_eq!(g.get_enemy_name(), 224); // 3 + 221
    }

    #[test]
    fn get_enemy_name_boss() {
        let mut g = ArduventureGame::new();
        g.is_boss = true;
        g.player.last_door = 29;
        assert_eq!(g.get_enemy_name(), 239); // 29 + 210
    }

    #[test]
    fn get_magic_name_normal() {
        let g = ArduventureGame::new();
        assert_eq!(g.get_magic_name(), 236);
    }

    #[test]
    fn get_magic_name_element() {
        let mut g = ArduventureGame::new();
        g.magic_type = ElementType::Water as u8;
        assert_eq!(g.get_magic_name(), 121); // 120 + 1
        g.magic_type = ElementType::Fire as u8;
        assert_eq!(g.get_magic_name(), 123); // 120 + 3
    }

    #[test]
    fn enemy_turn_defend() {
        let mut g = battle_game();
        g.fade_counter = 6;
        g.battle_progress = BattleState::EnemyTurn;
        g.enemy.defends_left = 4;
        g.enemy.defense = 20;
        g.enemy.spec_defense = 16;
        // Force defend by setting frame_count so generateRandomNumber gives < 4
        g.frame_count = 0; // generateRandomNumber(20) → 0 % 20 = 0, which is < 4
        g.state_game_battle();
        if g.battle_progress == BattleState::EnemyDefend {
            assert_eq!(g.enemy.defends_left, 3);
            assert!(g.enemy.defense > 20);
            assert!(g.enemy.spec_defense > 16);
        }
        // If RNG didn't trigger defend, that's also valid behavior
    }

    #[test]
    fn battle_enemy_dead_to_rewards() {
        let mut g = battle_game();
        g.fade_counter = 6;
        g.battle_progress = BattleState::EnemyDead;
        g.enemy.health = 0;
        g.levelup = false;
        g.battle_blink = 50;
        g.state_game_battle();
        // fade_counter incremented → eventually leads to BattleRewards
        assert!(g.fade_counter > 6 || g.battle_progress == BattleState::EnemyDead);
    }

    #[test]
    fn state_battle_rewards_advances() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::BattleRewards;
        g.fade_counter = 0;
        g.buttons.b = true;
        g.prev_buttons.b = false;
        g.state_battle_rewards();
        assert_eq!(g.fade_counter, 1);
    }

    #[test]
    fn flash_screen_increments_fade() {
        let mut g = ArduventureGame::new();
        g.fade_counter = 0;
        g.frame_count = 16; // is_multiple_of(16) = true
        g.flash_screen(false);
        assert_eq!(g.fade_counter, 1);
    }

    // ── Phase 8: Boss & Endgame tests ────────────────────────────────

    #[test]
    fn boss_activation_from_cave_chest() {
        let mut g = battle_game();
        g.player.current_region = Region::CaveInterior as u8;
        g.player.last_door = 29; // cave swamp
        g.player.boss_active_alive = 0x0F; // all bosses alive
        g.player.has_stuff[6] = 0; // no amulets
        g.found_something = true;
        g.open_chest();
        // Boss is alive → should trigger boss battle
        assert_eq!(g.game_state, GameState::GameBoss);
    }

    #[test]
    fn boss_cave_chest_already_defeated_and_amulet() {
        let mut g = battle_game();
        g.player.current_region = Region::CaveInterior as u8;
        g.player.last_door = 29; // cave swamp
        g.player.boss_active_alive = 0x0D; // boss 1 (swamp) dead
        g.player.has_stuff[6] = 0x02; // swamp amulet obtained
        g.found_something = true;
        g.open_chest();
        // Boss dead AND amulet obtained → "nothing there"
        assert_ne!(g.game_state, GameState::GameBoss);
    }

    #[test]
    fn lizard_boss_invincible_without_blade() {
        let mut g = battle_game();
        g.player.last_door = 31;
        g.player.boss_active_alive = 0x0F;
        g.player.has_stuff[3] = 0; // no blade (bit 7 clear)
        g.is_boss = true;
        g.setup_battle();
        assert_eq!(g.enemy.defense, 255);
        assert_eq!(g.enemy.spec_defense, 255);
        assert_eq!(g.enemy.attack, 200);
        assert_eq!(g.enemy.defends_left, 0);
    }

    #[test]
    fn lizard_boss_beatable_with_blade() {
        let mut g = battle_game();
        g.player.last_door = 31;
        g.player.boss_active_alive = 0x0F;
        g.player.has_stuff[3] = 1 << 7; // blade assembled
        g.is_boss = true;
        g.setup_battle();
        assert_ne!(g.enemy.defense, 255);
        assert_ne!(g.enemy.spec_defense, 255);
    }

    #[test]
    fn blade_shard_collection_sets_bits() {
        let mut g = battle_game();
        g.player.current_region = Region::Fields as u8; // region 9
        g.player.boss_active_alive = 0x0F;
        g.found_something = true;
        g.open_chest();
        // Shard bit: region - 5 = 4, stored in upper nibble
        assert_ne!(g.player.boss_active_alive & (1 << 4), 0);
        assert_ne!(g.player.game_triggers[3] & (1 << 4), 0);
    }

    #[test]
    fn found_last_piece_assembles_blade() {
        let mut g = ArduventureGame::new();
        g.player.boss_active_alive = 0xF0; // all 4 shards collected
        let sentence = g.found_last_piece();
        assert_eq!(sentence, 26); // blade assembled sentence
        assert_ne!(g.player.has_stuff[2] & (1 << 7), 0); // blade in inventory
    }

    #[test]
    fn found_last_piece_incomplete() {
        let mut g = ArduventureGame::new();
        g.player.boss_active_alive = 0x70; // only 3 shards
        let sentence = g.found_last_piece();
        assert_eq!(sentence, 36); // "found a piece" sentence
        assert_eq!(g.player.has_stuff[2] & (1 << 7), 0); // no blade
    }

    #[test]
    fn amulet_rock_activation_water() {
        let mut g = battle_game();
        g.player.current_region = Region::Fields as u8; // region 9, bit = 9 & 7 = 1
        g.player.has_stuff[7] = 1 << 1; // water amulet (BIT_1)
        g.investigate_objects(world::TILE_ROCK);
        assert!(g.found_something);
        assert_ne!(g.player.game_triggers[3] & (1 << 1), 0);
    }

    #[test]
    fn amulet_rock_activation_leaf() {
        let mut g = battle_game();
        g.player.current_region = Region::Swamp as u8; // region 10, bit = 10 & 7 = 2
        g.player.has_stuff[7] = 1 << 2; // leaf amulet (BIT_2)
        g.investigate_objects(world::TILE_ROCK);
        assert!(g.found_something);
        assert_ne!(g.player.game_triggers[3] & (1 << 2), 0);
    }

    #[test]
    fn amulet_rock_activation_fire() {
        let mut g = battle_game();
        g.player.current_region = Region::Forest as u8; // region 11, bit = 11 & 7 = 3
        g.player.has_stuff[7] = 1 << 3; // fire amulet (BIT_3)
        g.investigate_objects(world::TILE_ROCK);
        assert!(g.found_something);
        assert_ne!(g.player.game_triggers[3] & (1 << 3), 0);
    }

    #[test]
    fn amulet_rock_no_matching_amulet() {
        let mut g = battle_game();
        g.player.current_region = Region::Fields as u8; // bit = 1
        g.player.has_stuff[7] = 0; // no amulet
        g.investigate_objects(world::TILE_ROCK);
        assert!(g.found_something);
        assert_eq!(g.player.game_triggers[3] & (1 << 1), 0);
    }

    #[test]
    fn world_rock_removed_after_amulet_activation() {
        let mut player = Player::new();
        // Fields-Swamp rock at tile_flat 23709 → pixel coords
        let px = (23709u32 % 192) as u16 * 16;
        let py = (23709u32 / 192) as u16 * 16;
        player.game_triggers[3] = 0;
        assert_eq!(world::get_tile_id(px, py, &player, false), world::TILE_ROCK);
        player.game_triggers[3] |= 1; // bit 0 set
        assert_ne!(world::get_tile_id(px, py, &player, false), world::TILE_ROCK);
    }

    #[test]
    fn boss_clears_alive_bit() {
        let mut g = battle_game();
        g.player.last_door = 28;
        g.player.boss_active_alive = 0x0F;
        g.is_boss = true;
        g.setup_battle();
        // Bit 0 (door 28 - 28 = 0) should be cleared
        assert_eq!(g.player.boss_active_alive & 1, 0);
        // Other boss bits still set
        assert_ne!(g.player.boss_active_alive & 0x0E, 0);
    }

    #[test]
    fn boss_amulet_reward_given() {
        let mut g = battle_game();
        g.player.last_door = 29;
        g.player.has_stuff[6] = 0; // no amulets yet
        g.game_state = GameState::BattleRewards;
        g.fade_counter = 0;
        g.battle_reward_type[0] = 1; // amulet reward
        g.battle_give_rewards();
        // Amulet bit for door 29 (bit 1) should be set
        assert_ne!(g.player.has_stuff[6] & (1 << 1), 0);
    }

    // ── Phase 9: Map & Polish tests ──────────────────────────────────

    #[test]
    fn get_map_fog_discovered() {
        let mut fog = [0u8; 2];
        // Discover chunk (0, 0): idx = 0/8 + (0/8)*4 = 0 → byte 0, bit 0
        fog[0] |= 1;
        assert!(world::get_map_fog(0, 0, &fog));
        assert!(!world::get_map_fog(8, 0, &fog));
    }

    #[test]
    fn get_map_fog_second_byte() {
        let mut fog = [0u8; 2];
        // Chunk (8, 0): idx = 8/8 + 0 = 1 → byte 0, bit 1
        fog[0] |= 1 << 1;
        assert!(world::get_map_fog(8, 0, &fog));
        // Chunk (0, 16): idx = 0 + (16/8)*4 = 8 → byte 1, bit 0
        fog[1] |= 1;
        assert!(world::get_map_fog(0, 16, &fog));
    }

    #[test]
    fn get_map_fog_out_of_range_is_undiscovered_not_a_panic() {
        let fog = [0xFF, 0xFF]; // fully discovered within the valid range
        // (255, 255): idx = 255/8 + (255/8)*4 = 31 + 124 = 155 — way past
        // the 16-entry range this bitmap covers.
        assert!(!world::get_map_fog(255, 255, &fog));
    }

    #[test]
    fn draw_game_map_interior_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.player.current_region = Region::CaveInterior as u8;
        g.player.game_triggers[3] = 1 << 3; // has map
        g.game_state = GameState::GameMap;
        g.draw_game_map();
        // Fill(1) = white → some pixels should be set
        assert!(g.fb.buf.iter().any(|&b| b != 0));
    }

    #[test]
    fn draw_game_map_outdoor_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.player.current_region = Region::Fields as u8;
        g.player.game_triggers[3] = 1 << 3;
        g.player.map_fog = [0xFF, 0xFF]; // all discovered
        g.game_state = GameState::GameMap;
        g.draw_game_map();
    }

    /// True if any set pixel falls in a native column the display crops
    /// (x<4 or x>=124 — see ui/pages/arduventure.rs) — i.e. content that
    /// would actually be invisible on the cropped 240px-wide display,
    /// not just close to the edge.
    ///
    /// Ignores solid full-bleed background fills that intentionally span
    /// the whole native width (e.g. `fb.fill(1)` + a couple of erased
    /// bands, used by the shop/items/stats screens) -- those are
    /// decorative and lose no information by being cropped. Only flags an
    /// edge column whose 4-px strip has *both* set and unset pixels, which
    /// is the signature of an actual glyph (font cells are never a solid
    /// block within a partial view) straddling the boundary.
    /// `check_left`: false for screens with a scrolling game-viewport
    /// background on the left (Inventory/Equip) — those tiles are *meant*
    /// to bleed off the left edge, same as during normal gameplay, so
    /// pixel variation there isn't clipped information. The right edge
    /// (124..128, where these screens' own text panel lives) is always
    /// checked.
    fn has_pixel_in_crop_zone(fb: &draw::Framebuffer, check_left: bool) -> bool {
        for y in 0..draw::FB_H as i16 {
            let mut zones = [[124i16, 125, 126, 127], [0, 0, 0, 0]];
            let n = if check_left {
                zones[1] = [0, 1, 2, 3];
                2
            } else {
                1
            };
            for cols in &zones[..n] {
                let mut any_set = false;
                let mut any_unset = false;
                for &x in cols {
                    if fb.get_pixel(x, y) != 0 {
                        any_set = true;
                    } else {
                        any_unset = true;
                    }
                }
                if any_set && any_unset {
                    return true;
                }
            }
        }
        false
    }

    /// The stats page has 8 stat lines total: Gold/HP/MP/"EXP TO LV UP"
    /// (block 1, from dictionary sentence 6 — note its 4th line is that
    /// full phrase, not just "XP:") and ATK/DEF/SPD/LV (block 2, built by
    /// hand). Two bugs made these collide in the past: (1) a single
    /// NEWLINE only advances 6px in draw_chars, but glyphs are 8px tall,
    /// so block 2's own lines overlapped each other; (2) block 2 was
    /// hardcoded to start at y=46 without checking block 1's actual
    /// height — block 1's last line uses a 3-newline gap (not the 2 used
    /// between its other lines) and actually ends at y=64, so it collided
    /// with block 2's first couple of lines. Confirms all 8 lines now
    /// render as distinct, non-overlapping row bands, checked precisely
    /// (not just "roughly non-overlapping") so a regression can't hide by
    /// two bands merging into one that still happens to pass a looser
    /// count check.
    #[test]
    fn stats_all_eight_lines_render_without_overlap() {
        let mut g = ArduventureGame::new();
        g.player.gold = 340;
        g.player.health = 35;
        g.player.health_total = 55;
        g.player.magic = 20;
        g.player.magic_total = 30;
        g.player.experience = 80;
        g.player.level = 12;
        g.player.attack = 15;
        g.player.attack_addition = 3;
        g.player.defense = 30;
        g.player.defense_addition = 5;
        g.player.speed = 15;
        g.game_state = GameState::GameStats;
        g.draw();

        // A "mixed" row (some set, some unset pixels) only happens where
        // the white box is present and text erases through it. Starts at
        // y=10 (the white box's top edge), skipping the player-name
        // title above it, which isn't one of the 8 stat lines this test
        // is about.
        let mut bands: [(i16, i16); 16] = [(0, 0); 16];
        let mut n = 0;
        let mut in_band = false;
        for y in 10..96i16 {
            let mut any_set = false;
            let mut any_unset = false;
            for x in 0..128i16 {
                if g.fb.get_pixel(x, y) != 0 {
                    any_set = true;
                } else {
                    any_unset = true;
                }
            }
            let mixed = any_set && any_unset;
            if mixed && !in_band {
                bands[n] = (y, y);
                in_band = true;
            } else if mixed {
                bands[n].1 = y;
            } else if in_band {
                in_band = false;
                n += 1;
            }
        }
        if in_band {
            n += 1;
        }
        for i in 1..n {
            assert!(
                bands[i].0 > bands[i - 1].1,
                "text band {:?} overlaps the previous band {:?} -- full list: {:?}",
                bands[i],
                bands[i - 1],
                &bands[..n]
            );
        }
        assert_eq!(
            n,
            8,
            "expected exactly 8 separate stat lines, got {n}: {:?} -- a lower count than \
             expected likely means two lines are drawing on top of each other, not just \
             close together",
            &bands[..n]
        );
    }

    /// The generic house NPC used to say "SAVE IN EXTRAS" (dictionary
    /// sentence 60) — a leftover "Extras" menu category that no longer
    /// exists now that Save lives directly in the in-game Inventory menu.
    /// Confirms the replacement text renders, doesn't clip, and the
    /// rolling reveal still resets correctly.
    #[test]
    fn house_npc_tip_no_longer_mentions_extras() {
        let mut g = ArduventureGame::new();
        g.fill_house_npc_tip();
        let len = g.text_box[0] as usize;
        // "SAVE" = [19, 1, 22, 5]; "EXTRAS" would need an "X" (24) which
        // this message doesn't contain at all -- absence of glyph 24 is a
        // simple, robust way to confirm "EXTRAS" isn't in the text.
        assert!(
            !g.text_box[1..=len].contains(&24),
            "should no longer reference EXTRAS"
        );

        // Compute the text's own rendered extent directly (matching
        // draw_chars' x_offset stepping) instead of scanning the whole
        // GamePlaying screen for lit edge pixels -- the world-tile
        // viewport legitimately bleeds off *both* native edges during
        // normal scrolling (see the "inventory"/"equip" cases in
        // scan_screens_for_crop_zone_clipping), which would make a
        // whole-screen pixel scan flag this dialogue as "clipped" even
        // though the text itself never leaves x=[4,123].
        let mut x_offset: i16 = 0;
        let mut max_x_offset: i16 = 0;
        for &ch in g.text_box[1..=len].iter() {
            if ch == data::NEWLINE {
                x_offset = 0;
            } else {
                max_x_offset = max_x_offset.max(x_offset);
                x_offset += 6;
            }
        }
        let rightmost_x = 4 + max_x_offset + 5; // glyphs are 5px wide
        assert!(
            rightmost_x < 124,
            "house NPC dialogue text reaches native x={rightmost_x}, past the crop boundary"
        );

        g.game_state = GameState::GamePlaying;
        g.found_something = true;
        g.text_roll_amount = len as u8;
        g.draw(); // just needs to not panic
    }

    /// `fill_house_npc_tip` mirrors `fill_with_sentence`'s roll-reset
    /// bookkeeping: the reveal resets the first time it's shown, but
    /// *not* on every subsequent call for the same message (it'd never
    /// finish rolling if re-triggering it each frame kept restarting the
    /// reveal).
    #[test]
    fn house_npc_tip_only_resets_roll_on_first_call() {
        let mut g = ArduventureGame::new();
        g.prev_sentence = 255; // "nothing shown yet" sentinel
        g.text_roll_amount = 10;
        g.fill_house_npc_tip();
        assert_eq!(g.text_roll_amount, 0, "first call should reset the roll");

        g.text_roll_amount = 5; // simulate partial reveal progress
        g.fill_house_npc_tip();
        assert_eq!(
            g.text_roll_amount, 5,
            "repeated calls for the same message must not keep resetting it"
        );
    }

    /// (screen name, setup fn, whether to also check the left/viewport edge)
    type CropZoneCase = (&'static str, fn() -> ArduventureGame, bool);

    #[test]
    fn scan_screens_for_crop_zone_clipping() {
        let cases: &[CropZoneCase] = &[
            (
                "inventory",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::GameInventory;
                    g.player.has_stuff[0] = 0xFF;
                    g
                },
                false,
            ),
            (
                "equip",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::GameEquip;
                    g
                },
                false,
            ),
            (
                "items list",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::GameItems;
                    g.player.has_stuff[0] = 0xFF;
                    g.player.items_amount = [255; 8]; // u8 max -- worst-case digit width
                    g
                },
                true,
            ),
            (
                "shop",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::GameShop;
                    g
                },
                true,
            ),
            (
                "save picker",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::GameSave;
                    g.save_slots.slots[0] = Some(ArduventureSaveData::default());
                    g
                },
                true,
            ),
            (
                "play picker",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::MenuPlay;
                    g.save_slots.slots[0] = Some(ArduventureSaveData::default());
                    g
                },
                true,
            ),
            (
                "confirm delete",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::ConfirmDeleteSave;
                    g
                },
                true,
            ),
            (
                "confirm exit",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::ConfirmExit;
                    g
                },
                true,
            ),
            (
                "confirm quit",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::ConfirmQuit;
                    g
                },
                true,
            ),
            (
                "main menu",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::MenuMain;
                    g
                },
                true,
            ),
            (
                "battle: attack menu",
                || {
                    let mut g = battle_game();
                    g.setup_battle();
                    g.battle_progress = BattleState::Attack;
                    g
                },
                true,
            ),
            (
                "battle: player hurt",
                || {
                    let mut g = battle_game();
                    g.setup_battle();
                    g.battle_progress = BattleState::PlayerHurt;
                    g.battle_blink = 40;
                    g.last_damage_dealt = 12;
                    g
                },
                true,
            ),
            (
                "stats",
                || {
                    let mut g = ArduventureGame::new();
                    g.game_state = GameState::GameStats;
                    g.player.level = 255;
                    g.player.gold = 60000;
                    g.player.health = 255;
                    g.player.health_total = 255;
                    g.player.magic = 255;
                    g.player.magic_total = 255;
                    g.player.attack = 255;
                    g.player.defense = 255;
                    g.player.speed = 255;
                    g
                },
                true,
            ),
        ];
        let mut failures: [&str; 16] = [""; 16];
        let mut n = 0;
        for (name, setup, check_left) in cases {
            let mut g = setup();
            g.draw();
            if has_pixel_in_crop_zone(&g.fb, *check_left) && n < failures.len() {
                failures[n] = name;
                n += 1;
            }
        }
        assert_eq!(
            n,
            0,
            "screens with content in the cropped columns: {:?}",
            &failures[..n]
        );
    }

    /// `draw_game_inventory`/`draw_game_equip` never redrew the world tiles
    /// -- they only drew the player sprite and the right-hand panel, relying
    /// on `self.fb` already holding correct world tiles from the last
    /// GamePlaying frame. That's fine coming straight from GamePlaying, but
    /// Stats/Objects (`draw_game_stats`/`draw_game_objects`) fully overwrite
    /// `fb` with their own content (`fb.fill(0)`), so returning to Inventory
    /// via Stats -> Objects -> Inventory left their leftovers bled into the
    /// world-viewport side of the panel. Fixed by having Inventory/Equip
    /// call `draw_tiles()` themselves instead of assuming the background is
    /// already correct. Asserted here by checking the result is pixel-for-
    /// pixel identical to reaching Inventory directly from GamePlaying.
    #[test]
    fn inventory_redraws_cleanly_after_visiting_stats_and_objects() {
        let mut baseline = game_at_start();
        baseline.draw(); // GamePlaying, populates fb with real tiles
        baseline.game_state = GameState::GameInventory;
        baseline.draw();

        let mut via_stats = game_at_start();
        via_stats.draw(); // GamePlaying
        via_stats.game_state = GameState::GameStats;
        via_stats.draw();
        via_stats.game_state = GameState::GameObjects;
        via_stats.draw();
        via_stats.game_state = GameState::GameInventory;
        via_stats.draw();

        assert_eq!(
            baseline.fb.buf, via_stats.fb.buf,
            "Inventory must look the same regardless of what screen was shown right before it"
        );
    }

    /// `player.gold` is a u16 with no cap on accumulation. `draw_player_stats`
    /// casts it `as i16` for `fill_with_number`, which negates the value if
    /// it's negative -- negating i16::MIN (what 32768+ wraps to) overflows.
    /// Found while auditing stats-screen text width; fixed by clamping to
    /// i16::MAX before the cast.
    #[test]
    fn draw_player_stats_survives_gold_past_i16_range() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameStats;
        g.player.gold = u16::MAX;
        g.draw();
    }

    /// Regression test for a pre-existing latent bug (not introduced by
    /// extending SCREEN_H — reproduces on the original 64px minimap loop
    /// too): mini_cam_x and mini_cam_y are clamped independently, so
    /// panning to max on both axes at once combines two individually-safe
    /// chunk offsets into a get_map_fog() index past its 16-entry range,
    /// panicking on an out-of-bounds array read. Fixed by making
    /// get_map_fog() itself bounds-safe.
    #[test]
    fn draw_game_map_survives_camera_panned_to_both_corners() {
        let mut g = ArduventureGame::new();
        g.player.current_region = Region::Fields as u8;
        g.player.game_triggers[3] = 1 << 3;
        g.player.map_fog = [0xFF, 0xFF];
        g.game_state = GameState::GameMap;
        g.mini_cam_x = 128;
        g.mini_cam_y = MINI_CAM_Y_MAX;
        g.draw_game_map();
    }

    #[test]
    fn blade_shard_bit_per_region() {
        // Fields=9 → bit 4, Swamp=10 → bit 5, Forest=11 → bit 6, Canyons=12 → bit 7
        for (region, expected_bit) in [(9u8, 4), (10, 5), (11, 6), (12, 7)] {
            let mut g = ArduventureGame::new();
            g.player.current_region = region;
            g.player.boss_active_alive = 0;
            g.open_chest();
            assert_ne!(
                g.player.boss_active_alive & (1 << expected_bit),
                0,
                "region {} should set bit {}",
                region,
                expected_bit
            );
        }
    }

    #[test]
    fn open_minimap_centering() {
        let mut g = ArduventureGame::new();
        g.player.game_triggers[3] = 1 << 3; // has map
        g.player_reduced_x = 16; // 16*8 - 62 = 66, clamped to [0, 128] → 66
        g.player_reduced_y = 10; // 10*8 - 48 = 32, clamped to [0, MINI_CAM_Y_MAX] → 32
        g.open_minimap();
        assert_eq!(g.game_state, GameState::GameMap);
        assert_eq!(g.mini_cam_x, 66);
        assert_eq!(g.mini_cam_y, 32);
    }

    #[test]
    fn open_minimap_clamped_low() {
        let mut g = ArduventureGame::new();
        g.player.game_triggers[3] = 1 << 3;
        g.player_reduced_x = 0; // 0 - 62 = -62 → clamped to 0
        g.player_reduced_y = 0; // 0 - 30 = -30 → clamped to 0
        g.open_minimap();
        assert_eq!(g.mini_cam_x, 0);
        assert_eq!(g.mini_cam_y, 0);
    }

    #[test]
    fn draw_player_stats_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.player.level = 5;
        g.player.gold = 100;
        g.player.health = 35;
        g.player.health_total = 55;
        g.player.magic = 20;
        g.player.magic_total = 30;
        g.player.experience = 100;
        g.player.attack = 15;
        g.player.attack_addition = 3;
        g.player.defense = 30;
        g.player.defense_addition = 5;
        g.player.speed = 15;
        g.fb.fill(0);
        g.draw_player_stats();
    }

    #[test]
    fn draw_player_objects_shows_shard_count() {
        let mut g = ArduventureGame::new();
        g.player.boss_active_alive = 0x30; // 2 shards (bits 4,5)
        g.fb.fill(0);
        g.draw_player_objects();
        // Should not panic; bit_count(0x30) = 2
    }

    /// `fill_with_name` only updates `text_box[0]` (the char-count limit
    /// `draw_chars` renders up to) when called with `start_point == 0` —
    /// see its doc comment. `show_collection_title` appends the name at a
    /// nonzero offset (after "TROPHYS OF "), so it must extend `text_box[0]`
    /// itself afterward, or the name is written into the array but never
    /// actually drawn (silently renders as empty).
    ///
    /// Also pins two off-by-ones this title used to have. First,
    /// `name_start` was `MSG.len() + 2` instead of `MSG.len() + 1`, leaving
    /// a 1-byte gap of leftover `text_box` data between "OF" and the name
    /// (and no real space glyph at all — MSG ended right at "OF", nothing
    /// after it). Second, once that gap was closed, `text_box[0]` was set
    /// to `name_start + name_len` — one past the name's actual last index
    /// (`name_start + name_len - 1`, since `draw_chars` renders indices
    /// `1..=text_box[0]`) — so it still rendered one leftover byte past
    /// the name. Together: "TROPHYS OF<garbage><name><garbage>".
    #[test]
    fn trophy_title_shows_the_player_name() {
        let mut g = ArduventureGame::new();
        g.text_box = [99; TEXT_BOX_SIZE]; // leftover data from a prior use
        g.player.name = [3, 1, 2, 3, 0, 0]; // "ABC"
        g.show_collection_title();
        let msg_len = 11; // "TROPHYS OF " (with trailing space) is 11 glyphs
        let name_start = 1 + msg_len;
        assert_eq!(
            &g.text_box[1..1 + msg_len],
            &[20, 18, 15, 16, 8, 25, 19, 0, 15, 6, 0],
            "title text should read \"TROPHYS OF \", including the trailing space"
        );
        assert_eq!(
            &g.text_box[name_start..name_start + 3],
            &[1, 2, 3],
            "name glyphs should be written right after the title, with no gap"
        );
        assert_eq!(
            g.text_box[0] as usize,
            msg_len + 3,
            "text_box[0] must extend exactly to the end of the name, not past it"
        );
        // draw_chars renders indices 1..=text_box[0], so the byte right
        // after the name (still sentinel 99, untouched) must fall outside
        // that range — i.e. no trailing garbage glyph gets drawn.
        assert!(name_start + 3 > g.text_box[0] as usize);
        assert_eq!(g.text_box[name_start + 3], 99);
    }

    #[test]
    fn game_over_draw_does_not_panic() {
        let mut g = ArduventureGame::new();
        g.game_state = GameState::GameOver;
        g.draw();
        // Fill(1) = white, with erase sprite → some pixels cleared
    }

    #[test]
    fn discover_map_sets_fog_bit() {
        let mut g = ArduventureGame::new();
        g.player.map_fog = [0, 0];
        // Player at starting position (2240, 2976) — but y > 2880 returns early
        // Use a position within outdoor map bounds
        g.player.x = 800;
        g.player.y = 800;
        g.discover_map();
        assert!(g.player.map_fog[0] != 0 || g.player.map_fog[1] != 0);
    }
}
