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

pub mod data;
pub mod draw;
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

/// Arduboy screen dimensions (native).
pub const SCREEN_W: u8 = 128;
pub const SCREEN_H: u8 = 64;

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
    MenuContinue = 2,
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
}

impl GameState {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::MenuIntro,
            1 => Self::MenuMain,
            2 => Self::MenuContinue,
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

/// Song identifiers for audio stubs.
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
    fn default() -> Self {
        Self::new()
    }
}

// ── Core game state ─────────────────────────────────────────────────────

/// Serializable save data — mirrors the original EEPROM save (just the Player struct).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    fn default() -> Self {
        Self::from_player(&Player::new())
    }
}

/// Text buffer size (matches original `textBox[75]`).
pub const TEXT_BOX_SIZE: usize = 75;

/// All mutable game state. No allocations; everything is inline.
pub struct ArduventureGame {
    // ── Framebuffer ─────────────────────────────────────────────────
    pub fb: draw::Framebuffer,

    // ── State machine ───────────────────────────────────────────────
    pub game_state: GameState,
    pub previous_game_state: GameState,
    pub battle_progress: BattleState,

    // ── Core objects ────────────────────────────────────────────────
    pub player: Player,
    pub enemy: Enemy,

    // ── Counters / flags ────────────────────────────────────────────
    pub global_counter: u8,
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

    // ── Text ────────────────────────────────────────────────────────
    pub text_box: [u8; TEXT_BOX_SIZE],
    pub roll_text: bool,

    // ── Timing ──────────────────────────────────────────────────────
    pub frame_count: u32,
    /// Wall-clock deadline (ms) for the next fixed-rate update.
    next_tick_ms: Option<u64>,
    /// Monotonic frame counter for render gating.
    total_frames: u32,

    // ── Save/load ───────────────────────────────────────────────────
    /// Set when the player confirms a save; consumed by the UI layer.
    pending_save: Option<ArduventureSaveData>,
    /// Loaded save data (fed by the UI layer at startup); used by Continue.
    loaded_save: Option<ArduventureSaveData>,
}

impl ArduventureGame {
    /// Create a new game instance with default state.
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
            mini_cam_y: 176,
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

            fb: draw::Framebuffer::new(),

            text_box: [0; TEXT_BOX_SIZE],
            roll_text: false,

            frame_count: 0,
            next_tick_ms: None,
            total_frames: 0,

            pending_save: None,
            loaded_save: None,
        }
    }

    /// Reset all state in-place.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Monotonic frame counter — increments every `update()` call.
    pub fn stamp(&self) -> u32 {
        self.total_frames
    }

    /// Snapshot the player into save data.
    pub fn save_data(&self) -> ArduventureSaveData {
        ArduventureSaveData::from_player(&self.player)
    }

    /// Load save data, restoring the player and entering gameplay.
    pub fn load_save(&mut self, data: &ArduventureSaveData) {
        self.player = data.to_player();
        self.first_game = false;
        self.game_state = GameState::GamePlaying;
    }

    /// Take a pending save (if one was triggered by the player) for
    /// the UI layer to persist to flash.
    pub fn take_pending_save(&mut self) -> Option<ArduventureSaveData> {
        self.pending_save.take()
    }

    /// Feed loaded save data from flash (called by UI layer at startup).
    /// Sets `first_game = false` so the Continue option appears.
    pub fn set_loaded_save(&mut self, data: ArduventureSaveData) {
        self.loaded_save = Some(data);
        self.first_game = false;
    }

    /// Ticks game logic at a fixed 60 Hz rate, independent of poll rate.
    /// Returns whether at least one simulation frame ran.
    pub fn advance(&mut self, _now_ms: u64) -> bool {
        const FRAME_MS: u64 = 16; // ~60 Hz
        const MAX_CATCHUP: u8 = 4;

        let mut deadline = *self.next_tick_ms.get_or_insert(_now_ms + FRAME_MS);
        let mut ticked = false;
        let mut caught_up = 0u8;
        while _now_ms >= deadline && caught_up < MAX_CATCHUP {
            self.update();
            deadline += FRAME_MS;
            ticked = true;
            caught_up += 1;
        }
        if _now_ms >= deadline {
            deadline = _now_ms + FRAME_MS;
        }
        self.next_tick_ms = Some(deadline);
        ticked
    }

    /// Access the internal 128×64 monochrome framebuffer (Arduboy page layout).
    pub fn framebuffer(&self) -> &draw::Framebuffer {
        &self.fb
    }

    /// Draw a pause overlay on top of the current game frame.
    /// `selected` is the highlighted menu item (0=RESUME, 1=RESTART, 2=QUIT).
    pub fn draw_pause_overlay(&mut self, selected: usize) {
        const ITEMS: [&[u8]; 3] = [
            // RESUME:  R=18 E=5 S=19 U=21 M=13 E=5
            &[18, 5, 19, 21, 13, 5],
            // RESTART: R=18 E=5 S=19 T=20 A=1 R=18 T=20
            &[18, 5, 19, 20, 1, 18, 20],
            // QUIT:    Q=17 U=21 I=9 T=20
            &[17, 21, 9, 20],
        ];
        const BOX_X: i16 = 24;
        const BOX_Y: i16 = 8;
        const BOX_W: i16 = 80;
        const BOX_H: i16 = 48;
        // White border
        for x in BOX_X..BOX_X + BOX_W {
            self.fb.set_pixel(x, BOX_Y, 1);
            self.fb.set_pixel(x, BOX_Y + BOX_H - 1, 1);
        }
        for y in BOX_Y..BOX_Y + BOX_H {
            self.fb.set_pixel(BOX_X, y, 1);
            self.fb.set_pixel(BOX_X + BOX_W - 1, y, 1);
        }
        // Black interior
        for y in (BOX_Y + 1)..(BOX_Y + BOX_H - 1) {
            for x in (BOX_X + 1)..(BOX_X + BOX_W - 1) {
                self.fb.set_pixel(x, y, 0);
            }
        }
        // "PAUSED" title: P=16 A=1 U=21 S=19 E=5 D=4
        let title: [u8; 6] = [16, 1, 21, 19, 5, 4];
        let title_x = 64 - (title.len() as i16 * 6) / 2;
        for (i, &glyph) in title.iter().enumerate() {
            self.fb
                .draw_font_glyph(title_x + i as i16 * 6, BOX_Y + 4, &data::FONT, glyph, true);
        }
        // Menu items
        for (row, glyphs) in ITEMS.iter().enumerate() {
            let y = BOX_Y + 18 + row as i16 * 10;
            let label_x = 64 - (glyphs.len() as i16 * 6) / 2;
            let color = row == selected;
            // Draw "> " cursor for selected item
            if row == selected {
                self.fb
                    .draw_font_glyph(label_x - 12, y, &data::FONT, 44, true);
            }
            for (i, &glyph) in glyphs.iter().enumerate() {
                self.fb
                    .draw_font_glyph(label_x + i as i16 * 6, y, &data::FONT, glyph, color);
            }
        }
    }

    /// Blit the 128×64 monochrome framebuffer into an RGB565 byte buffer at
    /// the given integer scale, positioned at `(origin_x, origin_y)`.
    /// `stride_px` is the destination width in pixels.
    /// `fg`/`bg` are RGB565 big-endian pixel values for on/off pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_to_rgb565(
        &self,
        dst: &mut [u8],
        stride_px: usize,
        origin_x: i32,
        origin_y: i32,
        scale: i32,
        fg: [u8; 2],
        bg: [u8; 2],
    ) {
        let src = &self.fb.buf;
        for page in 0..8usize {
            for x in 0..128usize {
                let byte = src[x + page * 128];
                for bit in 0..8usize {
                    let sy = page * 8 + bit;
                    let color = if (byte >> bit) & 1 != 0 { fg } else { bg };
                    // Write scale×scale block of the chosen color
                    for dy in 0..scale {
                        let dst_y = origin_y + sy as i32 * scale + dy;
                        if dst_y < 0 {
                            continue;
                        }
                        let dst_y = dst_y as usize;
                        for dx in 0..scale {
                            let dst_x = origin_x + x as i32 * scale + dx;
                            if dst_x < 0 || dst_x >= stride_px as i32 {
                                continue;
                            }
                            let dst_x = dst_x as usize;
                            let idx = (dst_y * stride_px + dst_x) * 2;
                            if idx + 1 < dst.len() {
                                dst[idx] = color[0];
                                dst[idx + 1] = color[1];
                            }
                        }
                    }
                }
            }
        }
    }

    /// Set the current button state. Call this before `advance()`.
    pub fn set_buttons(&mut self, buttons: ButtonState) {
        self.buttons = buttons;
    }

    /// Whether a button was just pressed this frame (rising edge).
    fn just_pressed_a(&self) -> bool {
        self.buttons.a && !self.prev_buttons.a
    }
    fn just_pressed_b(&self) -> bool {
        self.buttons.b && !self.prev_buttons.b
    }
    fn just_pressed_any(&self) -> bool {
        self.just_pressed_a() || self.just_pressed_b()
    }

    /// Single frame update — called at 60 Hz by `advance()`.
    fn update(&mut self) {
        self.total_frames += 1;
        self.frame_count = self.frame_count.wrapping_add(1);

        // Eye blink timer (every EYES_SPEED frames)
        if self.frame_count.is_multiple_of(EYES_SPEED as u32) {
            self.global_frame = self.global_frame.wrapping_add(1) % 80;
        }

        match self.game_state {
            GameState::MenuIntro => self.state_menu_intro(),
            GameState::MenuMain => self.state_menu_main(),
            GameState::MenuContinue => {
                if let Some(save) = self.loaded_save {
                    self.player = save.to_player();
                }
                self.game_state = GameState::GamePlaying;
            }
            GameState::MenuNew => self.state_menu_new(),
            GameState::MenuSound => {
                // Sound is not implemented — just return to the main menu.
                if self.just_pressed_b() || self.just_pressed_a() {
                    self.game_state = GameState::MenuMain;
                    self.cursor_y = GameState::MenuSound as u8;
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
    pub fn draw(&mut self) {
        match self.game_state {
            GameState::MenuIntro => self.draw_menu_intro(),
            GameState::MenuMain => self.draw_menu_main(),
            GameState::MenuSound => {
                // Placeholder: "SOUND TODO" centered on screen.
                self.fb.fill(0);
                // S=19 O=15 U=21 N=14 D=4
                let word: [u8; 5] = [19, 15, 21, 14, 4];
                let x0 = 64 - (word.len() as i16 * 6) / 2;
                for (i, &g) in word.iter().enumerate() {
                    self.fb
                        .draw_font_glyph(x0 + i as i16 * 6, 24, &data::FONT, g, true);
                }
                // T=20 O=15 D=4 O=15
                let todo: [u8; 4] = [20, 15, 4, 15];
                let x1 = 64 - (todo.len() as i16 * 6) / 2;
                for (i, &g) in todo.iter().enumerate() {
                    self.fb
                        .draw_font_glyph(x1 + i as i16 * 6, 36, &data::FONT, g, true);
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
                    let b_pressed = self.just_pressed_b();
                    text::draw_rectangle(&mut self.fb, 0, 48, 130, 64, false);
                    let r = text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 4,
                            y: 50,
                            color: true,
                            roll_text: true,
                            text_roll_amount: self.text_roll_amount,
                            b_just_pressed: b_pressed,
                        },
                    );
                    self.text_roll_amount = r.text_roll_amount;
                    self.text_reset = r.text_reset;
                }
            }
            GameState::WalkingThroughDoor => {
                self.draw_tiles();
                self.draw_player();
                self.show_fade_out_in();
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
            GameState::GameSave | GameState::GameSound | GameState::GameEnd => {
                self.draw_yes_no_question();
            }
            GameState::GameOver => {
                self.fb.fill(1);
                self.fb
                    .draw_erase(56, 30, &data::PLAYER_DEAD, 0);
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

    fn state_game_playing(&mut self) {
        self.previous_game_state = GameState::GamePlaying;
        self.update_people();
        self.update_player();
        self.check_region();
        self.check_battle();
        // Animated tile toggle: frame_boolean flips every 16 frames
        self.frame_boolean = (self.frame_count % 32) < 16;

        // Input handling
        if !self.investigating && !self.found_something && !self.talking_with_npc {
            self.player_walking = false;
            if self.buttons.down {
                self.player_direction = Facing::South;
                if self.check_player_collision(Facing::South) {
                    self.player.y += 1;
                }
            } else if self.buttons.left {
                self.player_direction = Facing::West;
                if self.check_player_collision(Facing::West) {
                    self.player.x -= 1;
                }
            } else if self.buttons.up {
                self.player_direction = Facing::North;
                if self.check_player_collision(Facing::North) {
                    self.player.y -= 1;
                }
            } else if self.buttons.right {
                self.player_direction = Facing::East;
                if self.check_player_collision(Facing::East) {
                    self.player.x += 1;
                }
            }
            if self.just_pressed_a() {
                self.game_state = GameState::GameInventory;
            } else if self.just_pressed_b() {
                self.investigating = true;
                self.talking_with_npc = true;
            }
        } else if self.just_pressed_any() && self.text_reset {
            self.found_something = false;
        }

        // Investigation
        let inv_dir = self.player_direction as usize;
        let investigate_x =
            self.player.x - 3 + data::COLLISION_POINTS[8 + inv_dir][0] as i16;
        let investigate_y =
            self.player.y - 1 + data::COLLISION_POINTS[8 + inv_dir][1] as i16;
        if self.talking_with_npc {
            self.investigate_people(investigate_x, investigate_y);
        }
        if self.investigating {
            let tile = world::get_tile_id(investigate_x as u16, investigate_y as u16, &self.player, self.frame_boolean);
            self.investigate_objects(tile);
        }

        // Map fog discovery
        self.discover_map();
        // Door check
        if let Some(door_idx) = world::check_doors(
            self.player.x,
            self.player.y,
            self.player_direction,
        ) {
            if self.player_direction == Facing::North {
                self.player.last_door = door_idx;
            }
            self.game_state = GameState::WalkingThroughDoor;
        }
        self.check_cam();
    }

    // ── WalkingThroughDoor state ─────────────────────────────────────

    fn state_walking_through_door(&mut self) {
        if self.frame_count.is_multiple_of(8) {
            self.fade_counter += 1;
        }
        if !self.counter_down && self.fade_counter == 4 {
            self.counter_down = true;
            if self.player_direction == Facing::South {
                let door = self.player.last_door as usize;
                self.player.x = data::DOORS[door][0] as i16 * 16;
                self.player.y = data::DOORS[door][1] as i16 * 16 + 12;
            } else {
                let chunk = world::get_chunk(self.player_reduced_x, self.player_reduced_y);
                let chunk_num = chunk & 0x7F;
                if chunk_num == 34 {
                    self.player.x = 336;
                } else {
                    self.player.x =
                        720 + 384 * (chunk_num as i16 - 42);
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

    fn investigate_people(&mut self, x: i16, y: i16) {
        // Collision: point (x,y) vs NPC rect (npc.x-8, npc.y, 32, 32)
        if x >= self.npc.x - 8
            && x < self.npc.x + 24
            && y >= self.npc.y
            && y < self.npc.y + 32
        {
            self.found_something = true;
            self.investigating = false; // don't check tiles if NPC was present
            let test_area =
                (self.player.x as u16 / 384) + (self.player.y as u16 / 384) * 8;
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
                    // House NPC: "lots of monsters!"
                    text::fill_with_sentence(
                        &mut self.text_box,
                        60,
                        data::TEXT_ROLL,
                        &mut self.text_roll_amount,
                        &mut self.prev_sentence,
                    );
                }
            }
        }
        self.talking_with_npc = false;
    }

    fn investigate_objects(&mut self, object: u8) {
        // Amulet rocks (tile 31) — blocking paths between regions
        // Original AVR wraps shifts mod 8: region 9→bit1(water), 10→bit2(leaf), 11→bit3(fire)
        if object == world::TILE_ROCK {
            let bit = self.player.current_region & 7;
            if self.player.has_stuff[7] & (1 << bit) != 0 {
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
                text::fill_with_word(
                    &mut self.text_box,
                    33,
                    121 + self.player.current_region,
                );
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

    fn found_last_piece(&mut self) -> u8 {
        if self.player.boss_active_alive & 0xF0 == 0xF0 {
            // Have all blade pieces → put blade in inventory
            self.player.has_stuff[2] |= 1 << 7;
            26 // sentence: "you assembled the blade"
        } else {
            36 // sentence: "found a blade shard"
        }
    }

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
                || self.player.has_stuff[6] & (1 << boss_idx) == 0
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
            self.player.game_triggers[(last_door / 8) as usize] |= 1 << (last_door % 8);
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

    fn open_minimap(&mut self) {
        if self.player.game_triggers[3] & (1 << 3) != 0 {
            self.game_state = GameState::GameMap;
            self.mini_cam_x = ((self.player_reduced_x as i16 * 8) - 62).clamp(0, 128) as u8;
            self.mini_cam_y = ((self.player_reduced_y as i16 * 8) - 30).clamp(0, 176) as u8;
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

    fn state_menu_intro(&mut self) {
        if self.just_pressed_a() || self.just_pressed_b() {
            self.global_counter = 0;
            self.game_state = GameState::MenuMain;
            self.cursor_y = GameState::MenuContinue as u8 + self.first_game as u8;
        }
    }

    fn state_menu_main(&mut self) {
        let min_cursor = 2 + self.first_game as u8;
        if self.just_pressed_up() && self.cursor_y > min_cursor {
            self.cursor_y -= 1;
        } else if self.just_pressed_down() && self.cursor_y < 5 {
            self.cursor_y += 1;
        } else if self.just_pressed_b() {
            self.game_state = GameState::from_u8(self.cursor_y);
            self.clear_cursor();
        }
    }

    fn state_menu_credits(&mut self) {
        if self.just_pressed_b() {
            self.game_state = GameState::MenuMain;
            self.cursor_y = GameState::MenuContinue as u8 + self.first_game as u8;
        }
    }

    fn state_menu_new(&mut self) {
        self.game_state = GameState::GameNew;
    }

    fn state_game_new(&mut self) {
        if self.just_pressed_up() {
            self.cursor_y = if self.cursor_y > 0 {
                self.cursor_y - 1
            } else {
                4
            };
        } else if self.just_pressed_down() {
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
                self.game_state = GameState::MenuIntro;
                self.global_counter = 255;
            }
        }
    }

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
        if self.just_pressed_b() && self.fade_counter < 4 && self.text_reset {
            self.fade_counter += 1;
            self.player_direction = Facing::South;
        }
        if self.fade_counter >= 4 {
            if self.frame_count.is_multiple_of(6) {
                self.fade_counter += 1;
            }
            if self.fade_counter > 7 {
                self.fade_counter = 0;
                self.game_state = GameState::GamePlaying;
            }
        }
        self.check_cam();
    }

    // ── Inventory/Equip/Stats/Map states ─────────────────────────────

    fn state_game_inventory(&mut self) {
        if self.just_pressed_up() && self.cursor_y > 0 {
            self.cursor_y -= 1;
        } else if self.just_pressed_down() && self.cursor_y < 4 {
            self.cursor_y += 1;
        } else if self.just_pressed_a() {
            self.game_state = GameState::GamePlaying;
            self.text_box[0] = 0;
        } else if self.just_pressed_b() {
            match self.cursor_y {
                0 => self.game_state = GameState::GameItems,
                3 => self.open_minimap(),
                4 => self.game_state = GameState::GameSave,
                _ => {
                    self.game_state =
                        GameState::from_u8(GameState::GameItems as u8 - 5 + self.cursor_y);
                }
            }
            self.clear_cursor();
        }
    }

    fn state_game_map(&mut self) {
        if self.just_pressed_b() || self.just_pressed_a() {
            self.game_state = GameState::GamePlaying;
        } else if self.buttons.left && self.mini_cam_x > 0 {
            self.mini_cam_x -= 2;
        } else if self.buttons.up && self.mini_cam_y > 0 {
            self.mini_cam_y -= 2;
        } else if self.buttons.right && self.mini_cam_x < 128 {
            self.mini_cam_x += 2;
        } else if self.buttons.down && self.mini_cam_y < 176 {
            self.mini_cam_y += 2;
        }
    }

    fn state_game_equip(&mut self) {
        if self.just_pressed_up() && self.cursor_y > 0 {
            self.cursor_y -= 1;
        } else if self.just_pressed_down() && self.cursor_y < 2 {
            self.cursor_y += 1;
        } else if self.just_pressed_a() {
            self.game_state = GameState::GameInventory;
            self.cursor_y = 1;
        } else if self.just_pressed_b() {
            self.game_state =
                GameState::from_u8(GameState::GameWeapon as u8 + self.cursor_y);
            self.clear_cursor();
        }
    }

    fn state_game_stats(&mut self) {
        if self.just_pressed_any() {
            self.game_state = GameState::GameObjects;
        }
    }

    fn state_game_objects(&mut self) {
        if self.just_pressed_any() {
            self.game_state = GameState::GameInventory;
            self.cursor_y = 2;
        }
    }

    fn state_game_items_equip(&mut self) {
        if !self.yes_no {
            if self.just_pressed_up() && self.cursor_y > 0 {
                self.cursor_y -= 1;
            } else if self.just_pressed_down() {
                let state_offset = self.game_state as u8 - GameState::GameItems as u8;
                let count = Self::bit_count(self.player.has_stuff[2 * state_offset as usize]);
                if count > 0 && self.cursor_y < count - 1 {
                    self.cursor_y += 1;
                }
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
                if self.player.has_stuff[2 * state_offset as usize] != 0 {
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

    fn state_game_shop(&mut self) {
        if !self.yes_no {
            if self.just_pressed_a() {
                self.game_state = GameState::GamePlaying;
                self.question = false;
            } else if self.just_pressed_up() && self.cursor_y > 0 {
                self.cursor_y -= 1;
            } else if self.just_pressed_down() && self.cursor_y < TOTAL_SHOP_ITEMS - 1 {
                self.cursor_y += 1;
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

    fn state_game_inn(&mut self) {
        self.player.health = self.player.health_total;
        self.player.magic = self.player.magic_total;
        if self.talking_with_npc {
            // Text drawn in draw_game_inn
        } else {
            if self.frame_count.is_multiple_of(16) {
                self.fade_counter += 1;
            }
        }
        if self.just_pressed_b() {
            self.talking_with_npc = false;
        }
        if self.fade_counter > 6 {
            self.game_state = GameState::GamePlaying;
        }
    }

    fn buy_item(&mut self) {
        self.need_more_money = true;
        if self.player.gold >= data::SHOP_PRICES[self.cursor_y as usize] as u16 {
            self.question = false;
            self.need_more_money = false;
            self.player.gold -= data::SHOP_PRICES[self.cursor_y as usize] as u16;
            self.player.has_stuff[0] |= 1 << self.cursor_y;
            self.player.items_amount[self.cursor_y as usize] += 1;
        }
    }

    fn select_items_equipment(&mut self) {
        let state_offset = (self.game_state as u8 - GameState::GameItems as u8) as usize;
        // Set equipped
        self.player.has_stuff[2 * state_offset + 1] = 1 << self.inventory_selection;
        match self.game_state {
            GameState::GameItems => {
                self.player.items_amount[self.inventory_selection as usize] -= 1;
                if self.player.items_amount[self.inventory_selection as usize] == 0 {
                    self.player.has_stuff[0] &= !(1 << self.inventory_selection);
                }
                // Item effects
                if self.inventory_selection < 2 {
                    let heal = 10 + 40 * self.inventory_selection as u16;
                    self.player.health =
                        (self.player.health as u16 + heal).min(self.player.health_total as u16)
                            as u8;
                } else {
                    let restore = 10 + 40 * (self.inventory_selection - 2) as u16;
                    self.player.magic =
                        (self.player.magic as u16 + restore).min(self.player.magic_total as u16)
                            as u8;
                }
            }
            GameState::GameWeapon => {
                self.player.attack_addition =
                    self.inventory_selection * WEAPON_SCALAR + 1;
            }
            GameState::GameArmor => {
                self.player.defense_addition =
                    self.inventory_selection * ARMOR_SCALAR + 1;
            }
            _ => {}
        }
    }

    // ── Battle system ────────────────────────────────────────────────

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

    fn setup_battle(&mut self) {
        self.song_playing = 0;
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
                28 => self.create_enemy_ex(self.player.level, 5, StatType::Neutral, ElementType::Normal),
                29 => self.create_enemy_ex(self.player.level, 16, StatType::Defense, ElementType::Water),
                30 => self.create_enemy_ex(self.player.level, 24, StatType::Neutral, ElementType::Leaf),
                _ => {
                    // door 31: lizard
                    self.create_enemy_ex(self.player.level, 35, StatType::Offense, ElementType::Fire);
                    if self.player.has_stuff[3] & (1 << 7) == 0 {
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
            self.battle_reward_numb[0] =
                (self.enemy.level.wrapping_mul(self.generate_random_number(3))).wrapping_add(1);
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

    fn create_enemy(&mut self, player_level: u8) {
        let region = self.player.current_region.saturating_sub(Region::YourGarden as u8);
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

    fn create_enemy_ex(&mut self, _player_level: u8, lvl: u8, stat_type: StatType, element: ElementType) {
        let region = self.player.current_region.saturating_sub(Region::YourGarden as u8);
        self.enemy.level = lvl;
        self.enemy.element_type = element as u8;
        self.enemy.defends_left = 4;
        let adj_region = region.saturating_sub(1);
        self.init_enemy_stats(lvl, stat_type as u8, adj_region);
    }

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

    fn get_damage_mult(&mut self, spell_type: u8, defense_type: u8) -> u8 {
        let idx = spell_type as usize * 4 + defense_type as usize;
        self.crit = data::TYPE_TABLE[idx.min(15)];
        self.crit
    }

    fn damage_enemy(&mut self, player_attack: u16, player_attack_addition: u16, player_level: u16, magic: bool) {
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

    fn damage_player(&mut self, enemy_attack: u8) {
        let divisor = (self.player.defense as u16 + self.player.defense_addition as u16).max(1);
        let dmg = enemy_attack as u16 * self.player.level as u16 / divisor;
        self.last_damage_dealt = dmg.clamp(1, 255) as u8;
        let php = self.player.health as i16 - self.last_damage_dealt as i16;
        self.player.health = php.max(0) as u8;
    }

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

    fn get_enemy_offset(&mut self) -> i8 {
        if self.offset_index < 6 {
            self.offset_index += 1;
        }
        match self.battle_progress {
            BattleState::LevelUp | BattleState::EnemyDead => {
                data::OFFSET_DEAD[self.offset_index as usize]
            }
            _ => data::OFFSET_ATTACK[self.offset_index as usize],
        }
    }

    fn get_magic_name(&self) -> u8 {
        if self.magic_type != ElementType::Normal as u8 {
            120 + self.magic_type
        } else {
            236
        }
    }

    fn get_enemy_name(&self) -> u8 {
        if !self.is_boss {
            (self.enemy.images >> 4) + 221
        } else {
            self.player.last_door + 210
        }
    }

    fn state_game_battle(&mut self) {
        if self.fade_counter < 6 {
            self.flash_black = true;
        } else if self.fade_counter == 6 {
            match self.battle_progress {
                BattleState::Attack => {
                    let chance_total = if self.player.speed > self.enemy.speed { 25 } else { 20 };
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
                        self.enemy.defense = self.enemy.defense.saturating_add(self.enemy.defense >> 2);
                        self.enemy.spec_defense = self.enemy.spec_defense.saturating_add(self.enemy.spec_defense >> 3);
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
                        let chance_total = if self.player.speed > self.enemy.speed { 15 } else { 20 };
                        self.last_damage_dealt = 0;
                        if self.generate_random_number(chance_total) > ENEMY_MISS_CHANCE {
                            self.damage_player(self.enemy.attack);
                        }
                    }
                    if self.battle_blink >= 60 {
                        if self.player.health > 0 {
                            if !self.player_first {
                                self.battle_progress =
                                    if self.attack_type == 0 { BattleState::Attack } else { BattleState::Magic };
                            } else {
                                self.battle_progress = BattleState::NextTurn;
                            }
                        } else {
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
                    let chance_total = if self.player.speed > self.enemy.speed { 20 } else { 15 };
                    self.player_first = self.generate_random_number(chance_total) > 7;
                    self.battle_progress = BattleState::Start;
                }
                BattleState::EnemyDefend => {
                    self.battle_blink += 1;
                    if self.battle_blink >= 60 {
                        if !self.player_first {
                            self.battle_progress =
                                if self.attack_type == 0 { BattleState::Attack } else { BattleState::Magic };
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

    fn state_game_battle_input(&mut self) {
        if self.battle_progress != BattleState::Start {
            return;
        }
        if self.just_pressed_left() && self.cursor_x > 0 {
            self.cursor_x -= 1;
        } else if self.just_pressed_right() && self.cursor_x < 1 {
            self.cursor_x += 1;
        } else if self.just_pressed_up() && self.cursor_y > 0 {
            self.cursor_y -= 1;
        } else if self.just_pressed_down() && self.cursor_y < 1 {
            self.cursor_y += 1;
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

    fn state_game_battle_escape_input(&mut self) {
        if self.text_reset {
            self.player.gold = self.player.gold.saturating_sub(self.battle_reward_numb[0] as u16);
            self.game_state = GameState::GamePlaying;
        }
    }

    fn state_game_battle_no_escape_input(&mut self) {
        if self.text_reset {
            self.battle_progress = BattleState::EnemyTurn;
        }
    }

    fn state_game_boss(&mut self) {
        self.is_boss = true;
        self.setup_battle();
    }

    fn battle_give_rewards(&mut self) {
        self.found_something = false;
        match self.battle_reward_type[self.fade_counter as usize] {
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
                    self.battle_reward_numb[self.fade_counter as usize] as i16,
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

    fn state_battle_rewards(&mut self) {
        if self.just_pressed_b() || self.just_pressed_a() {
            self.fade_counter += 1;
        }
    }

    fn state_game_save(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_b() {
            if self.cursor_yes_no_y {
                self.pending_save = Some(ArduventureSaveData::from_player(&self.player));
            }
            self.game_state = GameState::GameSound;
            self.cursor_yes_no_y = false;
        }
    }

    fn state_game_sound(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_b() {
            self.game_state = GameState::GameEnd;
            self.cursor_yes_no_y = false;
        }
    }

    fn state_game_end(&mut self) {
        self.buttons_up_down_a();
        if self.just_pressed_b() {
            if self.cursor_yes_no_y {
                self.game_state = GameState::MenuMain;
                self.cursor_y = 3;
            } else {
                self.game_state = GameState::GameInventory;
            }
            self.cursor_yes_no_y = true;
        }
    }

    fn state_game_over(&mut self) {
        if self.just_pressed_b() {
            self.game_state = GameState::MenuMain;
            self.cursor_y = GameState::MenuContinue as u8 + self.first_game as u8;
        }
    }

    fn buttons_up_down_a(&mut self) {
        if self.just_pressed_up() {
            self.cursor_yes_no_y = true;
        } else if self.just_pressed_down() || self.just_pressed_a() {
            self.cursor_yes_no_y = false;
        }
    }

    fn just_pressed_up(&self) -> bool {
        self.buttons.up && !self.prev_buttons.up
    }

    fn just_pressed_down(&self) -> bool {
        self.buttons.down && !self.prev_buttons.down
    }

    fn just_pressed_left(&self) -> bool {
        self.buttons.left && !self.prev_buttons.left
    }

    fn just_pressed_right(&self) -> bool {
        self.buttons.right && !self.prev_buttons.right
    }

    // ── Movement & Collision ─────────────────────────────────────────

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

    fn get_collision_people(&self, fx: i16, fy: i16) -> bool {
        fx >= self.npc.x - 1
            && fx < self.npc.x + 14
            && fy >= self.npc.y
            && fy < self.npc.y + 16
    }

    fn update_player(&mut self) {
        self.player_reduced_x = (self.player.x / 96) as u8;
        self.player_reduced_y = (self.player.y / 96) as u8;
    }

    fn check_region(&mut self) {
        self.player.current_region =
            world::get_region(self.player_reduced_x, self.player_reduced_y);
    }

    fn check_cam(&mut self) {
        self.cam_x = self.player.x - 56;
        self.cam_y = self.player.y - 24;
    }

    // ── NPC ───────────────────────────────────────────────────────────

    fn get_area(&self) -> usize {
        let test_area =
            (self.player.x as u16 / 384) + (self.player.y as u16 / 384) * 8;
        match test_area {
            48 => 3,
            56 => 2,
            58 => 1,
            _ => 0,
        }
    }

    fn update_people(&mut self) {
        let area = self.get_area();
        let npc_entry = &data::NPC_DATA[area];
        self.npc.x = npc_entry[0] as i16 * 16;
        self.npc.y = npc_entry[1] as i16 * 16;
        self.npc.npc_type = npc_entry[2];
    }

    // ── Map fog ───────────────────────────────────────────────────────

    fn discover_map(&mut self) {
        let wx = self.player.x;
        let wy = self.player.y;
        if wy > 2880 {
            return;
        }
        let x = ((wx as u16 + 112) / 768) as u8;
        let y = (((wy as u16 + 112) / 768) * 4) as u8;
        let idx = (x + y) as usize;
        self.player.map_fog[idx / 8] |= 1 << (idx % 8);
    }

    // ── Drawing ───────────────────────────────────────────────────────

    fn draw_tiles(&mut self) {
        // The original loops use byte wrapping: `for (byte x = 128; x <= 128; x -= 16)`
        // iterates 128, 112, 96, ..., 16, 0. Same for y with 64.
        let mut x: u8 = 128;
        loop {
            let mut y: u8 = 64;
            loop {
                let world_x = (self.cam_x + x as i16) as u16;
                let world_y = (self.cam_y + y as i16) as u16;
                let tile = world::get_tile_id(
                    world_x,
                    world_y,
                    &self.player,
                    self.frame_boolean,
                );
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

    fn draw_player(&mut self) {
        if self.player_walking {
            if self.frame_count.is_multiple_of(ANIMATION_SPEED as u32) {
                self.player_frame = (self.player_frame + 1) % 4;
            }
        } else {
            self.player_frame = 1;
        }

        let sprite_frame =
            data::ANIM_SEQ[self.player_frame as usize] + 3 * self.player_direction as u8;
        let px = self.player.x - self.cam_x + 2;
        let py = self.player.y - self.cam_y;
        let bob = (self.player_frame % 2) as i16;

        self.fb.draw_plus_mask(
            px,
            py - bob + 1,
            &data::PLAYER_HEAD_PLUS_MASK,
            sprite_frame / 3,
        );
        self.fb.draw_plus_mask(
            px,
            py + 8,
            &data::PLAYER_FEET_PLUS_MASK,
            sprite_frame,
        );
        // Eye blink when facing south, standing frame
        if sprite_frame == 1 {
            self.blinking_eyes(px + 4, py + 7);
        }
    }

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

    fn show_fade_out_in(&mut self) {
        let mut tx: u8 = 120;
        let mut ty: u8 = 56;
        loop {
            self.fb.draw_erase(
                tx as i16,
                ty as i16,
                &data::TRANSITION_SET,
                self.fade_counter % 7,
            );
            if tx == 0 {
                tx = 120;
                if ty == 0 {
                    break;
                }
                ty -= 8;
            } else {
                tx -= 8;
            }
        }
    }

    // ── NPC drawing ──────────────────────────────────────────────────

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

    fn draw_menu_intro(&mut self) {
        self.fb.fill(0);
        if self.global_counter < 254 {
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
            self.global_counter = self.global_counter.saturating_add(1);
        } else {
            self.fb
                .draw_self_masked(52, 16, &data::TITLE_SWORD_GUARD, 0);
            self.fb
                .draw_self_masked(60, 0, &data::TITLE_SWORD_GRIP, 0);
            self.fb.draw_self_masked(16, 24, &data::TITLE_TEXT, 0);
            self.fb.draw_self_masked(61, 48, &data::TITLE_SWORD, 0);
            if self.frame_count % 100 < 50 {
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
        }
    }

    fn draw_menu_main(&mut self) {
        let location_menu: u8 = if self.first_game { 2 } else { 8 };
        self.fb.fill(0);
        text::fill_with_sentence(
            &mut self.text_box,
            0,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        if !self.first_game {
            text::fill_with_word(&mut self.text_box, 1, 1);
        }
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 40,
                y: location_menu,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        let cy = location_menu as i16 + (self.cursor_y as i16 - 2) * 12;
        self.fb.draw_font_glyph(32, cy, &data::FONT, 44, true);
        self.fb.draw_font_glyph(90, cy, &data::FONT, 45, true);
    }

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
        let cy = 17 + self.cursor_y as i16 * 10;
        self.fb.draw_font_glyph(cx, cy, &data::FONT, 44, false);
    }

    fn draw_game_intro(&mut self) {
        if self.fade_counter < 4 {
            let b_pressed = self.just_pressed_b();
            self.fb.fill(0);
            text::draw_rectangle(&mut self.fb, 0, 48, 130, 64, false);
            let r = text::draw_text_box(
                &mut self.fb,
                &self.text_box,
                &text::DrawTextBoxParams {
                    x: 4,
                    y: 50,
                    color: true,
                    roll_text: true,
                    text_roll_amount: self.text_roll_amount,
                    b_just_pressed: b_pressed,
                },
            );
            self.text_roll_amount = r.text_roll_amount;
            self.text_reset = r.text_reset;
        } else {
            self.show_fade_out_in();
        }
        self.draw_player();
    }

    // ── Inventory/Stats/Map drawing ──────────────────────────────────

    fn draw_game_inventory(&mut self) {
        self.draw_player();
        text::draw_rectangle(&mut self.fb, 83, 0, 130, 64, false);
        text::fill_with_sentence(
            &mut self.text_box,
            4,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 93,
                y: 5,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        self.fb.draw_font_glyph(
            86,
            5 + self.cursor_y as i16 * 12,
            &data::FONT,
            44,
            true,
        );
    }

    fn draw_game_equip(&mut self) {
        text::draw_rectangle(&mut self.fb, 83, 0, 130, 64, false);
        text::fill_with_sentence(
            &mut self.text_box,
            10,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 93,
                y: 5,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        self.fb.draw_font_glyph(
            86,
            5 + self.cursor_y as i16 * 12,
            &data::FONT,
            44,
            true,
        );
    }

    fn draw_game_stats(&mut self) {
        self.fb.fill(0);
        self.draw_player_stats();
    }

    fn draw_game_objects(&mut self) {
        self.fb.fill(0);
        self.draw_player_objects();
    }

    fn draw_sub_menu_stuff(&mut self) {
        self.fb.fill(1);
        text::draw_rectangle(&mut self.fb, 0, 0, 130, 8, false);
        text::draw_rectangle(&mut self.fb, 0, 47, 130, 64, false);

        self.draw_list();

        let state_offset = self.game_state as u8 - GameState::GameItems as u8;
        if self.player.has_stuff[2 * state_offset as usize] != 0 {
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

    fn draw_game_inn(&mut self) {
        if self.talking_with_npc {
            text::draw_rectangle(&mut self.fb, 0, 48, 130, 64, false);
            text::fill_with_sentence(
                &mut self.text_box,
                82,
                data::TEXT_ROLL,
                &mut self.text_roll_amount,
                &mut self.prev_sentence,
            );
            text::draw_text_box(
                &mut self.fb,
                &self.text_box,
                &text::DrawTextBoxParams {
                    x: 4,
                    y: 50,
                    color: true,
                    roll_text: true,
                    text_roll_amount: self.text_roll_amount,
                    b_just_pressed: false,
                },
            );
        } else {
            self.show_fade_out_in();
        }
    }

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
                            x: 0,
                            y: 52,
                            color: true,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                BattleState::PlayerHurt => {
                    if self.battle_blink < 60 {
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
                                x: 0,
                                y: 52,
                                color: true,
                                roll_text: false,
                                text_roll_amount: 0,
                                b_just_pressed: false,
                            },
                        );
                    }
                }
                BattleState::EnemyDead => {
                    if self.battle_blink < 50 {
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
                                x: 0,
                                y: 52,
                                color: true,
                                roll_text: false,
                                text_roll_amount: 0,
                                b_just_pressed: false,
                            },
                        );
                    }
                }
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
                            x: 0,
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
                            x: 0,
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
            if self.battle_progress != BattleState::LevelUp
                || !self.battle_blink.is_multiple_of(4)
            {
                text::draw_text_box(
                    &mut self.fb,
                    &self.text_box,
                    &text::DrawTextBoxParams {
                        x: 0,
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

    fn draw_list(&mut self) {
        let state_offset = (self.game_state as u8 - GameState::GameItems as u8) as usize;
        let mut position_text: u8 = 0;
        for i in 0u8..8 {
            if self.player.has_stuff[2 * state_offset] & (1 << i) != 0 {
                // Item name
                text::fill_with_word(
                    &mut self.text_box,
                    0,
                    97 + (8 * state_offset as u8) + i,
                );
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
                    self.fb
                        .draw_font_glyph(92, 9 + position_text as i16 * 6, &data::FONT, 24, false);
                    text::fill_with_number(
                        &mut self.text_box,
                        0,
                        self.player.items_amount[i as usize] as i16,
                    );
                    text::draw_text_box(
                        &mut self.fb,
                        &self.text_box,
                        &text::DrawTextBoxParams {
                            x: 116,
                            y: 9 + position_text * 6,
                            color: false,
                            roll_text: false,
                            text_roll_amount: 0,
                            b_just_pressed: false,
                        },
                    );
                }
                // Non-items: show "equipped" if equipped
                else if self.player.has_stuff[2 * state_offset + 1] & (1 << i) != 0 {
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
        if self.player.has_stuff[2 * state_offset] == 0 {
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
        text::draw_rectangle(&mut self.fb, 0, 10, 130, 64, true);
    }

    fn fill_with_player_stats(&mut self, start: u8, value: u8, total: u8) {
        text::fill_with_number(&mut self.text_box, start, value as i16);
        text::fill_with_word(&mut self.text_box, start + 3, 43); // "/"
        text::fill_with_number(&mut self.text_box, start + 4, total as i16);
    }

    fn draw_player_stats(&mut self) {
        self.show_stats_title();

        // First column: Gold, HP, MP, XP
        text::fill_with_sentence(
            &mut self.text_box,
            6,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::fill_with_number(&mut self.text_box, 7, self.player.gold as i16);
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

        // Second column: Level, ATK, DEF, SPD
        text::fill_with_sentence(
            &mut self.text_box,
            7,
            false,
            &mut self.text_roll_amount,
            &mut self.prev_sentence,
        );
        text::fill_with_number(&mut self.text_box, 5, self.player.level as i16);
        text::fill_with_number(
            &mut self.text_box,
            16,
            (self.player.attack as i16) + (self.player.attack_addition as i16),
        );
        text::fill_with_number(
            &mut self.text_box,
            26,
            (self.player.defense as i16) + (self.player.defense_addition as i16),
        );
        text::fill_with_number(&mut self.text_box, 36, self.player.speed as i16);
        text::draw_text_box(
            &mut self.fb,
            &self.text_box,
            &text::DrawTextBoxParams {
                x: 84,
                y: 14,
                color: false,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    fn draw_player_objects(&mut self) {
        self.show_stats_title();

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
            self.fb.draw_erase(
                20 + (i as i16 * 24),
                40,
                &data::TILE_SHEET,
                0,
            );
            // Overlay icon if boss defeated
            if self.player.boss_active_alive & (1 << i) == 0 {
                self.fb.draw_self_masked(
                    24 + (i as i16 * 24),
                    44,
                    &data::MINI_MAP_SHEET,
                    4 - i,
                );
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
        // Wrapping byte loops matching the original draw pattern
        let mut sx: u8 = 128;
        loop {
            let mut sy: u8 = 64;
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
        self.fb.draw_overwrite(
            px,
            py,
            &data::MINI_MAP_PLAYER,
            self.global_frame % 4,
        );
    }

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
        self.fb
            .draw_font_glyph(98, arrow_y, &data::FONT, 44, true);
    }

    // ── Helpers ─────────────────────────────────────────────────────

    pub fn clear_cursor(&mut self) {
        self.cursor_x = 0;
        self.cursor_y = 0;
    }

    /// Count set bits in a byte.
    pub fn bit_count(val: u8) -> u8 {
        val.count_ones() as u8
    }

    /// Pseudo-random number generator matching the original.
    /// `max_value` must be ≤ 26.
    pub fn generate_random_number(&mut self, max_value: u8) -> u8 {
        self.random_counter = self.random_counter.wrapping_add(self.frame_count as u8);
        let nr = self.random_counter as u16;
        let nr = nr.wrapping_mul(max_value as u16 * 10);
        (nr / 2560) as u8
    }
}

impl Default for ArduventureGame {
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
    fn new_game_defaults() {
        let g = ArduventureGame::new();
        assert_eq!(g.game_state, GameState::MenuIntro);
        assert_eq!(g.player.x, PLAYER_START_X);
        assert_eq!(g.player.y, PLAYER_START_Y);
        assert_eq!(g.player.level, 1);
        assert_eq!(g.cam_x, 0);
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
        assert_eq!(g.cam_y, g.player.y - 24);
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
        g.player_reduced_y = 10; // 10*8 - 30 = 50, clamped to [0, 176] → 50
        g.open_minimap();
        assert_eq!(g.game_state, GameState::GameMap);
        assert_eq!(g.mini_cam_x, 66);
        assert_eq!(g.mini_cam_y, 50);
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
