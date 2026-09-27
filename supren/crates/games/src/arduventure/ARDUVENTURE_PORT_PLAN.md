# Arduventure Port Plan

A faithful 1:1 port of **Arduventure** (TEAM a.r.g., Arduboy) to the `supren-games`
Rust crate. The game is a turn-based RPG with overworld exploration, a battle
system with elemental types, inventory/equipment, NPCs, shops, inns, boss
fights, and a fog-of-war minimap.

---

## 1  Source Overview

| File               | Lines | Purpose                                         |
|--------------------|------:|------------------------------------------------|
| `ARDU_AB.ino`      |    98 | Main loop, state dispatch, setup                |
| `globals.h`        |   299 | Constants, state IDs, global variables          |
| `player.h`         |   400 | Player struct, movement, collision, level-up, save/load |
| `worlddata.h`      |   375 | Chunk grid, region lookup, tile ID, door system |
| `battles.h`        |   655 | Turn-based battle engine, boss fights           |
| `enemies.h`        |   156 | Enemy struct, stat generation, damage calc      |
| `inputs.h`         |   417 | Per-state input handling                        |
| `items.h`          |   184 | Items, weapons, armor, shop buy/sell, equip     |
| `text.h`           |   166 | Dictionary text renderer, rolling text          |
| `dictionary.h`     | 1 129 | Word library + sentence templates               |
| `inventory.h`      |   189 | Inventory UI, object investigation (chests, signs, rocks) |
| `people.h`         |   168 | NPC struct, drawing, collision, dialogue         |
| `menu.h`           |   125 | Title, main menu, credits, name entry, reboot   |
| `game.h`           |   311 | Map, stats, equip, shop, inn, game-over screens |
| `bitmaps.h`        | 1 294 | All sprite & tile data (PROGMEM)                |
| `songs.h`          |   791 | ATMlib music data                               |
| **Total**          |**~4 760** |                                              |

---

## 2  Architecture

### 2.1  State Machine

The game uses a flat state machine with **28 top-level states** dispatched via a
function-pointer table each frame:

```
Menu:    Intro(0) Main(1) Continue(2) New(3) Sound(4) Credits(5)
Game:    Playing(6) Inventory(7) Equip(8) Stats(9) Map(10) GameOver(11)
SubMenu: Items(12) Weapon(13) Armor(14) Amulet(15)
Door:    WalkingThroughDoor(16)
Battle:  Battle(17) Boss(18)
Other:   Intro(19) NewGame(20) Save(21) Sound(22) End(23)
         Objects(24) Shop(25) Inn(26) BattleRewards(27) Reboot(28)
```

Battles have a **15-state sub-machine** (`battleProgress`): Start, Attack,
Magic, Escape, Items, NoEscape, EnemyTurn, BlinkEnemy, PlayerHurt, EnemyDead,
EnemyIntro, NextTurn, EnemyDefend, LevelUp, NoMana.

### 2.2  Main Loop (60 fps)

```
1. drawTiles()          — render visible tile grid (8×5 tiles)
2. updateEyes()         — player eye blink animation
3. stateFunction()      — run current state logic + draw
4. checkInputs()        — per-state input handling
5. drawQuestion()       — modal question overlay (if active)
6. drawYesNo()          — yes/no selector overlay (if active)
7. flashScreen()        — screen flash effect (battle transitions)
8. display()            — push framebuffer to screen
```

### 2.3  World System

- **Grid**: 32 × 33 chunks, each chunk = 6 × 6 tiles (96 × 96 px)
- **Total world**: 192 × 198 tiles = 3072 × 3168 pixels
- **Regions**: 20 (9 outdoor + 4 biome + 6 interior + 1 all-black)
- **Chunk types**: 49 unique chunks stored in PROGMEM (indices 0–48)
  - Chunks 0–14: procedural canyon variants (selected by region nibble bits)
  - Chunk 15: sand filler
  - Chunks 16–31: forest/transition (doubled for mirroring)
  - Chunk 32: special
  - Chunk 33: all-black
  - Chunks 34–48: specific buildings (house, shop, inn, cave, tree, bedroom, etc.)
- **Region data**: 4 bytes per region → chunk selection nibbles
- **Tiles**: 59 tile types (16 × 16 px each, monochrome)
- **Solid map**: 128-byte bitfield for tile walkability
- **Doors**: 51 door entries (x, y tile coordinates), linking exterior ↔ interior

### 2.4  Player

```rust
struct Player {
    x: i16, y: i16,                    // world position in pixels
    health: u8, health_total: u8,
    magic: u8, magic_total: u8,
    gold: u16,
    experience: u8,
    current_region: u8,
    level: u8,                          // max 40
    attack: u8, attack_addition: u8,    // base + weapon bonus
    defense: u8, defense_addition: u8,  // base + armor bonus
    speed: u8, speed_addition: u8,
    last_door: u8,
    boss_active_alive: u8,              // bit 0–3 = defeated, 4–7 = blade shards
    game_triggers: [u8; 4],             // 32 bits: chests opened, events
    has_stuff: [u8; 8],                 // bitfields: items/weapons/armor/amulets owned + equipped
    items_amount: [u8; 8],              // consumable quantities
    name: [u8; 6],                      // [0]=length, [1..5]=characters (1-indexed A=1..Z=26)
    map_fog: [u8; 2],                   // 16 bits for fog-of-war
}
```

- 4-directional walking, 1px/frame movement
- Collision: 2 points per direction checked against solid tiles + NPC rects
- Level-up: every 200 XP → HP+3, MP+3, ATK+1, DEF+1, SPD+1
- Start position: (2240, 2976) inside player's house

### 2.5  Battle System

- **Trigger**: random encounter after 200+ steps in outdoor regions
- **Turn order**: player speed vs enemy speed (with random factor)
- **Actions**: Attack (physical), Magic (amulet-based, costs MP), Escape (not in caves), Items
- **Type effectiveness**: 4×4 table (Normal/Water/Leaf/Fire)
  - Super effective = ×2, not very effective = ×0.5
- **Critical hits**: 1/18 chance
- **Miss chance**: based on speed comparison
- **Enemy defense**: can defend (doubles defense temporarily), limited to 4 defends
- **Boss battles**: 4 bosses (bird/turtle/tree/lizard) at doors 28–31
  - Final boss (lizard, door 31) requires all 3 previous amulets
- **Rewards**: gold + XP; bosses also drop amulets

### 2.6  Inventory

Bitfield-based system using `has_stuff[8]`:
- `[0]`/`[1]`: items owned / items "equipped" (last used)
- `[2]`/`[3]`: weapons owned / weapon equipped
- `[4]`/`[5]`: armor owned / armor equipped
- `[6]`/`[7]`: amulets owned / amulet equipped

8 items, 8 weapons, 8 armor, 8 amulets — each tracked by a single bit.
Consumables also have `items_amount[8]` for stack counts.

### 2.7  Text System

Dictionary-based: `library[]` contains ~200 words (length-prefixed byte
arrays where A=1..Z=26, digits=27..36, punctuation=37+). `sentences[]`
contains ~70 sentence templates that reference word indices. Text is rendered
character-by-character with a 5×8 bitmap font (57 glyphs). Rolling text
animates one character per frame with B-button skip.

### 2.8  Save/Load

EEPROM at offset 16. Saves the entire `Player` struct (around 40 bytes).
Game ID byte (46) written at EEPROM_START to detect existing save.

---

## 3  Data Inventory

| Asset               | Format                    | Size (bytes) | Count   |
|----------------------|--------------------------|-------------:|--------:|
| Tile sheet           | 16×16 1bpp, no mask      |        1 888 | 59      |
| Chunks               | 6×6 tile indices          |        1 764 | 49      |
| Regions              | 4 bytes each              |           80 | 20      |
| Solid map            | bitfield                  |          128 | 1       |
| Doors                | 2 bytes (x,y) each        |          102 | 51      |
| Font                 | 5×8 1bpp                  |          285 | 57      |
| Player head          | 12×8 plus_mask, 4 frames  |          384 | 4 dirs  |
| Player feet          | 12×8 plus_mask, 12 frames |          576 | 12      |
| Player dead          | 16×16 1bpp                |           32 | 1       |
| Enemy heads          | 14×8 1bpp, 12 frames      |          168 | 12      |
| Enemy feet           | 16×8 1bpp, 7 frames       |          112 | 7       |
| Boss sprites         | 24×24 1bpp, 4 frames      |          288 | 4       |
| NPC head (plus_mask) | 16×16, 4 frames           |          512 | 4       |
| NPC body (plus_mask) | 10×8, 4 frames            |          320 | 4       |
| NPC hands            | 12×8, 1 frame             |           24 | 1       |
| Title sprites        | various                   |         ~400 | 4       |
| Minimap tiles        | 8×8, 9 frames             |           72 | 9       |
| Minimap player       | 8×8, 4 frames             |           32 | 4       |
| Transition           | 8×8, 8 frames             |           64 | 8       |
| Eye blink            | 4×8, 3 frames             |           12 | 3       |
| NPC data             | 3 bytes each              |           12 | 4       |
| Word dictionary      | length-prefixed           |       ~1 500 | ~200    |
| Sentence templates   | length-prefixed           |         ~400 | ~70     |
| Songs (ATMlib)       | binary                    |       ~2 000 | 6       |
| **Total PROGMEM**    |                           |   **~10 KB** |         |

---

## 4  Display Adaptation

| Property       | Arduboy               | Supren                       |
|----------------|----------------------|------------------------------|
| Resolution     | 128 × 64             | 240 × 320                    |
| Color depth    | 1-bit (B&W)          | 16-bit RGB565                |
| Orientation    | Landscape            | Portrait                     |
| Tile size      | 16 × 16 px           | TBD (scaled)                 |
| Frame rate     | 60 fps               | 60 fps (match)               |

**Scaling strategy**: The Arduboy viewport is 128×64. The supren display is
240×320 (portrait). Options:

1. **2× integer scale** → 256×128, centered in 240×320 with black bars
   (16 px clipped horizontally, or letterboxed). Simple but loses 16 columns.
2. **Fit to width** → scale 128→240 = 1.875×, 64→120. Not integer-aligned,
   but fills width. Could round to nearest-neighbor.
3. **Viewport redesign** — render more tiles to fill the taller screen. This
   changes gameplay visibility but could look great.

**Recommended**: Start with option 1 (2× scale, 256×128 centered in 240×320)
for correctness, then iterate. The monochrome palette can be mapped to any two
RGB565 colors (e.g., dark green/light green for a Game Boy feel, or
white/black for original look). Consider a user-selectable palette.

### Sprite Format Conversion

Arduboy uses **column-major 1bpp**: each byte is 8 vertical pixels in a column,
LSB at top. `plus_mask` format interleaves sprite and mask bytes.

Conversion needed:
- Column-major 1bpp → row-major or whatever supren's drawing primitives expect
- Mask handling for transparency (plus_mask sprites)
- Can be done at compile-time via `const` functions or a build script

---

## 5  Module Structure

```
supren/crates/games/src/arduventure/
├── mod.rs              # ArduventureGame struct, public API (new/advance/draw)
├── data.rs             # All const game data (tiles, chunks, sprites, dictionary)
├── data/               # Raw data files if needed (optional)
├── state.rs            # GameState enum, state transitions
├── player.rs           # Player struct, movement, collision, leveling
├── world.rs            # World/chunk/region/door/tile system
├── battle.rs           # Battle engine, enemy creation, damage, rewards
├── inventory.rs        # Items, weapons, armor, amulets, shop/buy
├── text.rs             # Dictionary lookup, sentence builder, text rendering
├── npc.rs              # NPC struct, drawing, dialogue, investigation
├── renderer.rs         # Drawing helpers, tile renderer, sprite blitter, UI
├── save.rs             # Save/load serialization
└── ARDUVENTURE_PORT_PLAN.md
```

---

## 6  Phase Breakdown

### Phase 1: Skeleton & Data ✅ COMPLETE

**Goal**: Compilable module with all data converted, basic game struct, state enum.

- [x] Create module skeleton (`mod.rs`, register in `lib.rs`)
- [x] Define `GameState` enum (28 states) and `BattleState` enum (15 states)
- [x] Define `Player` struct with all fields
- [x] Define `Enemy` struct
- [x] Convert all PROGMEM data to `const` arrays in `data.rs`:
  - Tile sheet (59 tiles), Chunks (41 × 36 bytes), Regions (20 × 4 bytes)
  - Solid map (128 bytes), Doors (51 × 2 bytes), Font (57 × 5 bytes)
  - Player sprites, enemy sprites, boss sprites, NPC sprites
  - Transition, minimap, eye blink sprites
  - Word dictionary (244 entries, 1209 bytes) + sentence templates (85 entries, 753 bytes)
- [x] Define `ArduventureGame` struct with state, player, camera, counters
- [x] Add `GameId::Arduventure` variant to `lib.rs` (+ all match arms in renderer/storage)

### Phase 2: World & Rendering ✅ COMPLETE

**Goal**: Overworld renders correctly, player walks around.

- [x] Implement `get_chunk()`, `get_region()`, `get_tile_id()` in `world.rs`
- [x] Implement tile rendering (camera-relative, 8×5 visible tiles + overlap)
- [x] Implement solid map lookup (`get_solid()`)
- [x] Implement player movement with collision detection (+ NPC collision)
- [x] Implement camera following (`check_cam()`)
- [x] Implement door detection and region transitions (`check_doors()`, `WalkingThroughDoor`)
- [x] Implement dither/fade transition effect (`show_fade_out_in()`)
- [x] Implement player sprite drawing (4 directions, walking animation)
- [x] Implement eye blink animation (`blinking_eyes()`)
- [x] Add 128×64 monochrome framebuffer + 4 Arduboy drawing modes (`draw.rs`)
- [x] Add `ButtonState` input handling with rising-edge detection
- [x] Add NPC position tracking for collision (`update_people()`)
- [x] Add map fog discovery (`discover_map()`)
- [x] Wire up `GamePlaying` and `WalkingThroughDoor` state dispatch

### Phase 3: Text & UI ✅ COMPLETE

**Goal**: Text system works, menus are navigable.

- [x] Implement dictionary lookup (`find_begin`, `fill_with_word`, `fill_with_sentence`)
- [x] Implement `fill_with_number` (integer to character conversion)
- [x] Implement `fill_with_name` (player name rendering)
- [x] Implement `draw_text_box` with font rendering
- [x] Implement rolling text with B-button skip
- [x] Implement question overlay and yes/no selector (`draw_yes_no_question`)
- [x] Implement rectangle drawing helper
- [x] Add `draw_font_glyph`, `draw_self_masked_wh`, `draw_erase_wh` for headerless font data
- [x] Add `DrawTextBoxParams`/`DrawTextBoxResult` structs for clean API
- [x] Handle Phase 1 remapped constants (250–255) in `fill_with_sentence`

### Phase 4: Menus & Game Flow ✅ COMPLETE

**Goal**: Full menu → new game → playing → save/load flow.

- [x] Implement title screen (`draw_menu_intro`: sword sprites, "press start" blink)
- [x] Implement main menu (`state_menu_main` + `draw_menu_main` with cursor arrows)
- [x] Implement name entry screen (`state_game_new` + `draw_game_new`: 5×9 letter grid)
- [x] Implement game intro sequence (`state_game_intro` + `draw_game_intro`: rolling text, fade)
- [x] Implement continue (load save) flow (stub → transitions to GamePlaying)
- [x] Implement save/sound/end menu chain (`state_game_save/sound/end` + `draw_yes_no_question`)
- [x] Implement game over screen
- [x] Implement credits screen (`state_menu_credits` + `draw_menu_credits`)
- [x] Add `GameState::from_u8()` conversion, directional `just_pressed_*` helpers
- [x] Add title screen sprite constants to `data.rs`
- [x] Deduplicate `COLLISION_POINTS`/`ANIM_SEQ`/`EYES_SEQ` (use `data::` versions)
- [x] Wire all states into `update()`/`draw()` dispatchers

### Phase 5: NPCs & Investigation ✅ COMPLETE

**Goal**: Player can interact with world objects and NPCs.

- [x] Implement NPC system (position lookup via `get_area()`, drawing with breath/hand animation, collision)
- [x] Implement `investigate_objects` (signs, chests, rocks, shelves) using correct `world::TILE_*` constants
- [x] Implement chest reward logic (`open_chest`: gold/items/weapons/armor/blade shards based on `last_door`)
- [x] Implement NPC dialogue (area-based: neighbor=63, house=60, shop→GameShop, inn→GameInn)
- [x] Implement shop state (`state_game_shop`, `draw_game_shop`, `buy_item`, `draw_shop`)
- [x] Implement inn state (`state_game_inn`, `draw_game_inn` with fade + HP/MP restore)
- [x] Implement blade shard collection (`found_last_piece`, blade assembly at 4 shards)
- [x] Implement amulet rock activation with `flash_white` trigger

### Phase 6: Inventory & Equipment ✅ COMPLETE

**Goal**: Full inventory, equipment, and stats screens.

- [x] Implement inventory menu (`draw_game_inventory` with player + right-side overlay)
- [x] Implement equip submenu (`state_game_equip`, `draw_game_equip`: weapon/armor/amulet)
- [x] Implement item list with bitfield iteration (`draw_list`, `bit_count`)
- [x] Implement item use (health/magic restore via `select_items_equipment`)
- [x] Implement weapon/armor equip (stat bonuses: `WEAPON_SCALAR=14`, `ARMOR_SCALAR=6`)
- [x] Implement stats display screen (`draw_player_stats`)
- [x] Implement objects display screen (`draw_player_objects`)
- [x] Implement sub-menu drawing (`draw_sub_menu_stuff`) for all 4 item categories

### Phase 7: Battle System ✅ COMPLETE

**Goal**: Complete battle system with all mechanics.

- [x] Implement random encounter trigger (`check_battle`: step counter > 200, region Fields–Canyons, 70% chance)
- [x] Implement `create_enemy` + `create_enemy_ex` (level/stat/type generation, stat type adjustments)
- [x] Implement battle state machine (all 15 sub-states in `state_game_battle`)
- [x] Implement turn order calculation (`NextTurn`: speed-based chance 53%/65%)
- [x] Implement attack (physical damage formula, miss chance, critical hits via `CRIT_CHANCE`)
- [x] Implement magic (`get_damage_mult` type effectiveness, MP cost, amulet-based element)
- [x] Implement escape (gold penalty via `state_game_battle_escape_input`, cave restriction → NoEscape)
- [x] Implement enemy AI (`EnemyTurn`: 20% defend chance, defense boost, `PlayerHurt` attack)
- [x] Implement enemy blink/hurt animations (`BlinkEnemy` with sprite toggling, `get_enemy_offset`)
- [x] Implement player hurt state (`PlayerHurt` with miss chance, damage calculation, game over check)
- [x] Implement enemy death + rewards (`EnemyDead` → `BattleRewards`, `battle_give_rewards` gold/amulet)
- [x] Implement level-up mid-battle (`gain_experience` with HP/MP/ATK/DEF/SPD per level, max level 33)
- [x] Implement battle UI (`draw_game_battle`: HP/MP bars, enemy sprite, menu cursor, state text, magic cost)
- [x] Implement item use during battle (Items → GameItems with previous_game_state tracking)
- [x] Implement boss battle entry (`state_game_boss`, 4 bosses with specific stats/types/rewards)
- [x] Implement `flash_screen` for battle intro transition
- [x] Wire `GameBattle`, `GameBoss`, `BattleRewards` into update/draw dispatchers
- [x] 33 battle tests added (180 total), clippy clean

### Phase 8: Boss Battles & Endgame (est. 1–2 sessions)

**Goal**: Boss fights work, endgame content accessible.

- [x] Implement boss activation (cave chest investigation)
- [x] Implement 4 boss fights (bird, turtle, tree, lizard)
- [x] Implement boss-specific sprites (24×24)
- [x] Implement boss amulet rewards
- [x] Implement final boss gate (requires 3 amulets)
- [x] Implement blade shard collection + assembly
- [x] Implement rock/amulet activation puzzles

### Phase 9: Map & Polish (est. 1–2 sessions)

**Goal**: Minimap, fog-of-war, save/load, final polish.

- [x] Implement minimap rendering (8×8 tiles, scrollable)
- [x] Implement fog-of-war tracking and reveal
- [x] Implement minimap player indicator
- [x] Implement save/load serialization (map to supren storage or in-memory)
- [x] Implement screen flash effects (battle start/end)
- [x] Native ATMlib soundtrack integration through shared game-audio mixer
- [x] Test complete playthrough
- [x] Edge case testing (inventory full, max level, all bosses, etc.)

### Phase 10: Integration (est. 1 session)

**Goal**: Wire into supren UI system.

- [x] Add `GameId::Arduventure` variant and route in UI (done in Phase 1)
- [x] Create game page (start, gameplay, pause) — similar to Celeste's page
- [x] Handle input mapping: D-pad from MCP23017 buttons, encoder CW/CCW for A/B
      (temporary until dedicated A/B + Menu buttons are added to hardware)
- [x] Handle display output: render 128×64 monochrome → scale/center on 240×320
      (temporary; sprites will later be redrawn at higher resolution to fill 240px width)
- [x] Save/load via supren flash storage system (key 0x400C)
- [x] Audio: all nine original ATMlib scores, native playback, region/menu/battle cues, sound toggle, host exit cleanup

---

## 7  Key Challenges

### 7.1  Monochrome → Color
The original is 1-bit black & white. Every drawing call uses `drawOverwrite`,
`drawSelfMasked`, `drawErase`, or `drawPlusMask`. We need a sprite blitter that:
- Reads column-major 1bpp data
- Applies mask (for plus_mask sprites)
- Draws into an RGB565 buffer with configurable foreground/background colors
- Handles the 3 draw modes (overwrite, self-masked, erase)

### 7.2  World Chunk System
The chunk selection is surprisingly complex: `getChunk()` uses region data
nibbles with bit manipulation to select from 49 chunks. `getTileID()` has
hardcoded special-case tile positions (signs, chests) by absolute world
coordinate. This needs careful 1:1 translation.

### 7.3  Bitfield-Heavy Inventory
`has_stuff[8]` uses `bitSet`/`bitRead`/`bitCount` extensively. Rust doesn't
have these as builtins, so we need helper functions or a small bitfield utility.

### 7.4  Global Mutable State
The original uses ~40 global variables. The Rust port should bundle these into
the `ArduventureGame` struct. Careful mapping needed to ensure no globals are
missed.

### 7.5  Implicit C Behavior
- `byte` wrapping arithmetic (Rust `u8` wraps with `wrapping_*` or in debug panics)
- Signed/unsigned casts in damage formulas
- `pgm_read_byte` → direct const array indexing
- Arduino `min`/`max` macros → `core::cmp::min`/`max`
- `_BV(n)` → `1u8 << n`

### 7.6  Sound
`cargo xtask extract-arduventure-audio` extracts all nine original scores from
`FOSS-games-source/in-progress/ID-46-Arduventure-master/ARDU_AB/songs.h`.
Generated score bytes total 855 bytes and remain in flash; no PCM asset buffers.

`audio::MusicVoice` interprets the commands used by those scores, including
nested track calls, repeats, tempo changes, slides, transposition, note cut,
tremolo/vibrato and long delays. Four oscillators reproduce ATMlib's pulse,
square, triangle and noise channels at 31,250 Hz, resampled to 44,100 Hz.
Unsupported/malformed commands stop playback instead of reading outside scores.
Reference implementation: [ATMlib](https://github.com/MrBlinky/Arduboy-homemade-package/blob/master/board-package-source/libraries/ATMlib/src/ATMlib.cpp).

Game events restore title, naming, intro, region, battle and death music.
Sound menu displays ON/OFF; confirm toggles and returns, cancel returns unchanged.
Mute lasts for current game session. Re-enabling starts current state's song.
Firmware mixes into existing PCM slots and resets player on `StopGameAudio`.

Host tests cover all nine tracks, nested calls, timing, oscillators, malformed
scores, region/battle transitions and mute. Hardware listening remains required.

---

## 8  Memory Estimate

| Component             | Estimated Size |
|-----------------------|---------------:|
| Game struct (state)   |        ~200 B  |
| Player struct         |         ~50 B  |
| Enemy struct          |         ~12 B  |
| Text buffer           |         ~80 B  |
| Tile data (const)     |      ~1 900 B  |
| Chunk data (const)    |      ~1 800 B  |
| Sprite data (const)   |      ~3 000 B  |
| Dictionary (const)    |      ~2 000 B  |
| Other const data      |        ~500 B  |
| **Total RAM**         |      **~350 B**|
| **Total Flash/const** |    **~9 200 B**|

Very manageable for the RP2350. The game state is small; nearly all data is
const (PROGMEM in the original).

---

## 9  Comparison with Celeste Port

| Aspect           | Celeste Classic           | Arduventure                    |
|------------------|---------------------------|--------------------------------|
| Source lines     | ~2 000                    | ~4 760                         |
| Game type        | Platformer                | Turn-based RPG                 |
| Original display | 128×128 indexed (16 col)  | 128×64 monochrome              |
| State complexity | 1 main loop               | 28 states + 15 battle states   |
| Data volume      | ~8 KB (tilemap+sprites)   | ~10 KB (world+sprites+dict)    |
| Save data        | Checkpoint + berries      | Full player state (~40 bytes)  |
| Physics          | Continuous (30 fps)       | Discrete (tile-based, 60 fps)  |
| Rendering        | Sprite objects + tilemap  | Tile grid + sprite overlays    |
| Difficulty       | Medium                    | Medium-High (more systems)     |
| Est. sessions    | ~8                        | ~16–20                         |

---

## 10  Resolved Questions

1. **Palette/Sprites**: Monochrome for now; all assets will be redrawn later in
   color at higher resolution to fill the 240px-wide screen.
2. **Audio**: Original ATMlib scores play through the shared game-audio mixer; see §7.6.
3. **Save**: Use supren's flash storage system.
4. **Input**: D-pad from MCP23017 buttons. Encoder CW/CCW mapped to A/B
   temporarily. Dedicated A/B + Menu buttons will be added to the hardware later.
