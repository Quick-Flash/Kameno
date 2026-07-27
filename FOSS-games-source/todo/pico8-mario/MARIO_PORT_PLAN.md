# PICO-8 Mario Port Plan

## Source Analysis

**File:** `mario.p8` — 43 KB, 18 logical lines of ultra-minified PICO-8 Lua  
**Author:** Unknown (FOSS PICO-8 cart)  
**Target:** `supren/crates/games/src/mario/` (same pattern as Celeste, Celeste2, JustOneBoss)

### Tools Used by the Original Author
- **Shrinko-8** (by Thisismypassword) — PICO-8 minifier. Responsible for all single-letter variable names and no-whitespace style. One-way transformation; original variable names are lost unless the author published the pre-minified source (check PICO-8 BBS / itch.io for this cart).
- **PX9** (by Zep) — PICO-8 Huffman compression library. The `dh()` function in mario.p8 *is* the canonical PX9 decompressor. Both the level tile data (`dg` blob) and sprite remap data are PX9-compressed.

### PX9 Extraction Strategy (replaces "run headless PICO-8" approach)
Instead of running PICO-8 headlessly to dump data, use PX9's standalone tooling:
1. Download `px9.lua` reference implementation (or a Python port) from the PICO-8 BBS / zep's repo.
2. Feed the raw `dg` string from mario.p8 into the decompressor with the known `dx` offset table.
3. Output: all 38 level tile maps as flat arrays → save as `const` in `levels.rs`.
4. Same tool handles the sprite remap decompression (the second `dh()` call in `_init`).

This eliminates any need to port `dh()` or `dc()` to Rust.

---

## Game Overview

Full Mario platformer: 8 worlds × ~5 levels each = ~38 levels total.  
Two playable characters (Mario, Luigi) selected at title screen.  
60fps update loop (`_update60`).

### Worlds & Themes
- World 1–4: Overground (palette 1)
- World 2: Underwater (palette 2)
- World 5–6: Underground/Castle
- World 9: Warp/bonus levels
- World 10: Luigi variant

### Gameplay Features
- Running, jumping, crouching, fireballs (fire flower)
- Power-ups: mushroom (small→big), fire flower (big→fire), starman (invincible)
- Lives system (start with 3), 1-ups from coins (100), enemies, or 1-up mushroom
- Score, time limit, coin counter
- Warp zones (pipes connecting worlds)
- Flagpole + castle end sequence
- Axe bridge + Bowser boss
- Vine/beanstalk secret areas

---

## Key Data Structures

### Global Game State
| Variable | Meaning |
|----------|---------|
| `a` | Player entity (`g[1]`) |
| `g` | All active entities (list) |
| `h` | Camera X pixel offset |
| `w` | Current world (1–10) |
| `c` | Current level/castle index (1–32) |
| `y` | Current sublevel index |
| `d` | Countdown timer (transitions, game over) |
| `m` | Star/big-mario timer |
| `nd` | Invincibility frames |
| `t` | Time remaining |
| `ni` | Lives |
| `ei` | Score |
| `nz` | Coins |
| `np` | Is Luigi (vs Mario) |
| `nh` | At flagpole/end-of-level |
| `n9` | In castle end sequence |
| `n0` | On title / game-over screen |
| `tc` | Gravity constant (0.2) |
| `nq` | Tile cache: `nq[layer][col]` — 14 layers |
| `ej` | Entity spawn queue (from level data) |
| `dq` | Entity class table (fn + props per type) |
| `dg` | Compressed level tile data (Huffman) |
| `dx` | Level data byte offsets into `dg` |
| `d_` | Music/SFX binary data |
| `tq` | Additional SFX patterns |
| `ff` | Pipe/warp connection data |
| `i6` | Screen-scroll warp table |

### Entity Object Fields
```
id        -- entity type number (string)
fn        -- update function reference
x, y      -- position
dx, dy    -- velocity
w, ht     -- width, height (hitbox)
flags     -- bitmask: 1=player,2=enemy,4=shell,8=?,...,64=harmful,128=?
hp        -- health (0=dead, 1=small, 2=big, 3=fire)
points    -- point value when killed
sprt      -- current sprite index (string, supports "a:b" for 2-frame anim)
col       -- color string (for palette swapping)
g         -- gravity multiplier
grnd      -- on ground flag
lyr       -- render layer (0=behind map, 1=in front)
t, t2, t3 -- timers (general, secondary, tertiary)
cdt       -- collision/death timer
bdy       -- bounce dy on stomp
xflip, yflip -- sprite flip flags
hit_timer -- invincibility after being hit
cx, cy    -- spawn position (for reset)
n, num    -- index helpers
```

---

## Entity Types (27 unique update functions, ~54 entries in dq)

| ID | Fn | Entity |
|----|-----|--------|
| 1 | `ia` | Mario / Luigi (player) |
| 2 | `i9` | Goomba |
| 3–8 | `j` | Koopa variants (green walk, red walk, green shell, red shell, flying, etc.) |
| 9 | `ic` | Chain Chomp |
| 10 | `ib` | Bowser |
| 11 | `ij` | Thwomp / Spike Top |
| 12 | `is` | Lakitu |
| 13 | `ix` | Bullet Bill |
| 14 | `ip` | Spiny (thrown by Lakitu) |
| 15 | `ig` | Hammer Bro hammer |
| 16 | `t8` | Question block / Brick block |
| 17 | `iz` | Block item (bouncing: mushroom/flower/1up) |
| 18–21 | `n_` | Pipes (4 variants: green up, blue/underwater, direction variants) |
| 22 | `fd` | Fire bar |
| 23–29 | `na` | Moving platforms (7 types: static, L/R, U/D, wave, seesaw, cloud, bridge) |
| 30 | `ta` | Springboard / Trampoline |
| 31 | `i_` | Coin |
| 32 | `iy` | Starman |
| 33–37 | `nm` | Particles / sparkles (5 types) |
| 38 | `iv` | Balance seesaw |
| 39 | `td` | Bowser (final castle) |
| 40–41 | `t6` | Fireball small / large |
| 42 | `im` | Falling platform |
| 43 | `ik` | Cannon / Pipe cannon |
| 44 | `iq` | Cannonball |
| 45 | `fn` | Flagpole flag |
| 46 | `f1` | Rising flag indicator |
| 47 | `fe` | Score popup |
| 48 | `f0` | Mystery box tile cleanup |
| 49–50 | `t4` | Hammer Bro (2 variants) |
| 51–53 | `dt` | Buzzy beetle (ground, shell, winged) |
| 54 | `iw` | Lightning cloud (world 10) |

---

## Key Functions

### Main Loop
```
_init()       -- boot: decompress sprite data, load level 1, spawn player
_update60()   -- 60fps: input→camera→entities→timers
tu()          -- update: camera, input flags, score bar, pipe entry
t_()          -- draw: clear, map, entities (layer 0), entities (layer 1), UI
ts()          -- draw title/game-over screen
ty()          -- decrement all countdown timers
```

### Level System
```
nl(n)         -- new level: decode tiles (dc), place player, reset entity list
dc(level, t)  -- decode level tiles from compressed dg string into nq[][]
dh(...)       -- Huffman decompressor (used by dc)
tj()          -- tile renderer: copy nq scroll window into PICO-8 map RAM
tp()          -- process entity spawn queue (ej) — spawns when in camera range
s(id,x,y)     -- spawn entity into g[]
```

### Entity Core
```
tg()          -- update all entities: gravity→fn()→move→collision→timers
d7(layer)     -- render all entities on given layer
t0()          -- tile collision for current entity (floor/ceiling/walls)
tn()          -- entity-entity collision
d1()          -- apply gravity to entity
```

### Player (ia)
```
ia()          -- player update: input, run/jump physics, power-up states,
              --   fire balls (s(33,...)), flagpole/vine detection
ir()          -- pipe entry check (ff table) — teleports to warp destinations
il()          -- vine/axe climb logic
i7()          -- flagpole/castle end sequence
```

### Utilities
```
k(x,y)        -- get tile at pixel coords from nq cache
e1(x,y,flag)  -- get tile fget at pixel coords
n1(x,y,tile)  -- set tile in nq cache
r("e,field,val,...") -- bulk-set fields on entity o or player a
p(n,entity)   -- award points, show popup sprite
d9()          -- apply world-specific palette
e_()          -- reset palette + set transparency
_(anim,rate)  -- cycle animation frame from comma-separated sprite list
f(sfx,ch)     -- play sound effect
nf(n)         -- play music track sequence
```

---

## Level Data Format

The game uses a two-stage decode:

1. **`dh()` — Huffman decompressor**: reads `dg` (binary string) using offset table `dx`. Called twice in `_init` for sprite remap and tile data. Custom bit-stream reader with canonical Huffman codes.

2. **`dc(level, clear)` — Tile decoder**: interprets decompressed nibbles as run-length-encoded tile placements into `nq[layer][col]`. Supports tile mirroring, repeating patterns, and entity placement markers (`ne >= 75`).

3. **Entity placement** stored in `ej[]` — each entry has `{entnum, x, y, xv, yv}`. Spawned lazily by `tp()` as the camera scrolls right.

**Porting approach**: Run the original Lua offline in a headless PICO-8 to dump all decoded `nq` states for each level (38 levels). Store as `const` arrays. Eliminates need to port `dh`/`dc`.

---

## Render System

- PICO-8 128×128 screen, 16 colors, indexed palette
- World-specific palette remaps via `d9()` (different per world)
- 14-layer tile cache `nq` — each layer is a HashMap of column → tile
- Scrolling: camera `h` pixel → copy 17 cols from `nq` into PICO-8 map RAM → `map(111,0,-(h%8),12)`
- Sprites: multi-tile sprites stored as colon-separated lists (`"96:97"` = 2-wide sprite)
- Sprite flipping: `xflip`, `yflip` per entity

---

## Audio

- `d_` — array of 18 music tracks (binary PICO-8 SFX data)  
- `tq` — array of ~18 SFX patterns
- `f(id, ch)` — plays sound effect on given channel
- `nf(n)` — plays a music track pair (two SFX channels layered)
- `ec()` — plays world-appropriate background music

**Porting**: Map to DFPlayer MP3 track IDs like Celeste/JOB. ~18 music tracks + ~30 SFX. Need to compose/convert audio separately.

---

## Complexity vs Existing Ports

| Aspect | Celeste | Just One Boss | Mario |
|--------|---------|---------------|-------|
| Entity types | 18 | 29 | ~27 unique / 54 entries |
| Levels | 30 rooms | 1 screen | 38 levels (8 worlds) |
| Physics | Precise platformer | Grid-based | Standard Mario |
| Level data | Static const | Static const | **Huffman compressed** (biggest challenge) |
| Promise/animation system | No | Complex | Simple timers |
| Audio tracks | ~10 | ~8 | ~18 music + ~30 SFX |
| Estimated Rust lines | ~3,500 | ~7,000 | ~5,000–6,500 |

---

## Porting Phases

### Phase 1 — Scaffolding & Data Extraction (1 session)
- Create `supren/crates/games/src/mario/` module
- `mod.rs` — `MarioGame` struct, state, `Pico8` impl
- `data.rs` — sprite sheet (GFX from .p8 binary section), tile flags, font
- Run headless PICO-8 to extract all 38 decoded level tile maps → `levels.rs` const arrays
- Extract entity spawn lists per level → part of `levels.rs`

### Phase 2 — Entity System (1–2 sessions)
- `entity.rs` — `Entity` struct with all fields, `EntityPool` (64 slots), entity ID enum
- `entity.rs` — `EntityClass` table matching `dq` (ID → props struct)
- `spawn.rs` — `spawn_entity()`, entity queue `ej`, `process_spawn_queue()`
- Utility functions: `k()`, `e1()`, `n1()`, `r()` bulk-set macro

### Phase 3 — Physics & Tile Collision (1 session)
- `physics.rs` — gravity, `apply_velocity()`, floor/ceiling/wall detection (`t0`)
- Entity-entity collision (`tn`) — stomp detection, shell bouncing
- Player hitbox interaction

### Phase 4 — Player (1–2 sessions)
- `player.rs` — `player_update()` = `ia()` in Lua
  - Movement: run, accelerate, brake, turnaround
  - Jump: variable height, gravity
  - Power-up states: small / big / fire
  - Fireball shooting (`s(33,...)`)
  - Crouch
  - Death sequence
- `player.rs` — `pipe_check()` = `ir()`, `vine_check()` = `il()`, `flagpole()` = `i7()`

### Phase 5 — Enemies (1–2 sessions)
- `enemies.rs` — Goomba (`i9`), Koopa + shell (`j` variants)
- `enemies.rs` — Bullet Bill (`ix`), Lakitu + Spiny (`is`, `ip`)
- `enemies.rs` — Chain Chomp (`ic`), Hammer Bro (`t4`)
- `enemies.rs` — Bowser (`ib`, `td`): movement, fireball throw, bridge axe
- `enemies.rs` — Thwomp (`ij`), Buzzy Beetle (`dt`), Lightning Cloud (`iw`)

### Phase 6 — Items & Objects (1 session)
- `items.rs` — Question block / Brick (`t8`), Block item (`iz`)
- `items.rs` — Mushroom/Fire Flower/Starman paths (via `iz` with tile flag decode)
- `items.rs` — Coin (`i_`), 1-Up mushroom
- `items.rs` — Fireball (`t6`), Cannonball (`iq`), Cannon (`ik`)
- `items.rs` — Fire bar (`fd`)

### Phase 7 — Platforms & Environment (1 session)
- `platforms.rs` — Moving platforms 7 types (`na`), Springboard (`ta`)
- `platforms.rs` — Falling platform (`im`), Balance seesaw (`iv`)
- `platforms.rs` — Pipes (`n_`), Flagpole (`fn`, `f1`)
- `particles.rs` — Score popup (`fe`), sparkles (`nm`)

### Phase 8 — Level Flow & Camera (1 session)
- `mod.rs` — `new_level()` = `nl()`: load level data, place player, reset entities
- `mod.rs` — Camera scroll, horizontal level bounds
- `mod.rs` — Warp zones (`n4`, `i6` table), underground/underwater transitions
- `mod.rs` — Flagpole end sequence, castle walk, next level trigger

### Phase 9 — Game Flow (1 session)
- `mod.rs` — Title screen (character select: Mario/Luigi)
- `mod.rs` — World/level progression (8 worlds, `c` counter, `w` world)
- `mod.rs` — Game over, continue, lives
- `mod.rs` — Score, coins (100 → 1-up), time limit
- `mod.rs` — Star invincibility, big mario timer

### Phase 10 — Drawing (1–2 sessions)
- `drawing.rs` — `draw_frame()`: clear, draw map (`tj`), draw entities
- `drawing.rs` — `draw_entity()`: sprite draw, palette swap, multi-tile (`i5`)
- `drawing.rs` — `draw_hud()`: score, world/time bar, lives
- `drawing.rs` — World palette (`d9`), transparency (`e_`)
- `drawing.rs` — Title screen render, game over screen

### Phase 11 — UI Integration (1 session)
- `plugin.rs` — `GamePlugin` impl (same pattern as other games)
- `session.rs` — `MarioLive` session wrapper
- Wire into `host.rs`, `lib.rs`, `games.rs`, `alt_games.rs`, `storage.rs`

### Phase 12 — Testing & Polish (1 session)
- Unit tests for physics, entity collision, level loading
- Playtesting all 8 worlds
- Fix sprite offsets, palette mapping

---

## RAM Estimate

| Component | Size |
|-----------|------|
| Entity pool (64 × ~80 bytes) | ~5 KB |
| Level tile cache (14 × 512 cols × 1 byte) | ~7 KB |
| Player + state | ~0.5 KB |
| 128×128 framebuffer (indexed u8) | 16 KB |
| Sprite sheet (128×128 × 4bpp) | 8 KB |
| Total | **~37 KB** |

Fits well within the RP2350's 520 KB RAM.

---

## Key Decisions

1. **Level data**: Pre-extract offline → `const` arrays in `levels.rs`. No Huffman port needed.
2. **Audio**: Map to DFPlayer tracks. ~18 BGM + ~30 SFX need to be sourced/composed separately (not in scope for code port).
3. **Sprite sheet**: Extract from `.p8` binary section (after `__gfx__` block). Same process as Celeste.
4. **Palette**: 10 world palettes hard-coded in `d9()` — replicate as const arrays.
5. **Two characters**: Mario/Luigi use same `ia()` logic, different sprite/color strings (`d4`, `e9`). Implement as an option on `MarioGame`.
6. **Screen size**: PICO-8 128×128 → center on 240×320 at 2× scale (256×256) like Celeste.
