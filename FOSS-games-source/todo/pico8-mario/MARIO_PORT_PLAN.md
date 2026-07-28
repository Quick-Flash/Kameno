# PICO-8 Mario Port Plan

## Source Analysis

**File:** `mario.p8` / `smbp8.p8.png` — Super Mario Bros. PICO-8 V1.04 by **jakelomar**  
**Source:** `mario_readable.lua` — same code with newlines restored (~755 lines)  
**Target:** `supren/crates/games/src/mario/` (same pattern as Celeste, Celeste2, JustOneBoss)

### Strategy: 1:1 Port First
Port the Lua logic directly and literally. Use the same algorithms, same data blobs, same
runtime decode. **Do not pre-extract, do not rename, do not restructure.** Later passes
will decouple logic from the compression artifacts and rename everything.

This means:
- Port `dh()` and `dc()` to Rust — decode levels at game init, not offline
- Keep `dg` (Huffman blob) and `dx` (offset table) as static byte/string arrays
- Port every helper function as-is: `r()`, `ny()`, `n6()`, `ea()`, `n5()`, `nk()`, etc.
- Keep all single-letter variable names initially (map to named fields on `MarioGame`)
- Port `el[]` construction from GFX nibbles in `init()`
- Keep `nq` tile cache as `[[u8; 1080]; 14]` (levels reach ~col 1075 per `dx` offsets)

### Tools Used by the Original Author
- **Shrinko-8** — PICO-8 minifier. All single-letter names, no whitespace. One-way.
- **PX9** (`dh()` function) — custom Huffman decompressor embedded in the cart itself.
  `dh()` is called twice in `_init`: once for sprite remap, once for map tile data.
  **We port `dh()` to Rust** — it's ~20 lines of readable logic once formatted.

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

**1:1 Porting approach**: Port `dh()` and `dc()` to Rust. Include `dg` blob and `dx` offset table as static byte arrays. Decode at game init into `nq` exactly as the original does. Later pass can replace with pre-extracted `const` arrays.

---

## Render System

- PICO-8 128×128 screen, 16 colors, indexed palette
- World-specific palette remaps via `d9()` (different per world)
- 14-layer tile cache `nq` — `[[u8; 1080]; 14]` (levels up to ~col 1075 based on `dx` offset table)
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

## Porting Progress

> Last updated: **Phase 3 complete, Phase 4 started (mod.rs fields added).**

### Current file layout

```
supren/crates/games/src/mario/
  mod.rs          — MarioGame struct (all global state fields), input helpers, game_init/advance/draw stubs
  data.rs         — EL_SRC sprite nibble data, SPRITE_FLAGS, DG Huffman blob, DX offset table
  decode.rs       — build_el(), dc() tile RLE decoder, dh() Huffman decompressor (all ported)
  entity.rs       — Entity fat struct + SpriteStr/ColStr/EntityPool, UpdateFn enum (all 27 variants)
  helpers.rs      — All shared helper functions (l, e, e8, nr, n5, iu, ny, n6, k, e1_tile, e1_flag,
                    n1, d1, nk, pico8_sgn, r_apply, r_set_field, parse_r_str, anim_frame, th,
                    points_for_tier, d3, tf, n2, ti)
  physics.rs      — PhysCtx struct, apply_gravity, t0, fi, tn (tile+entity collision, block-hit)
  spawn.rs        — ClassDef, DQ class table (55 entries), s(), SpawnQueue, tp()
  plugin.rs       — GamePlugin stub
  session.rs      — MarioLive session stub
```

### Phase 1 — Scaffolding & Core Data ✅ COMPLETE
- `mod.rs` created with `MarioGame` struct and all global state
- `data.rs` contains `EL_SRC` (GFX nibble source), `SPRITE_FLAGS`, `DG` Huffman blob, `DX` offsets
- `decode.rs` ports `dh()` (Huffman decompressor) and `dc()` (tile RLE decoder)
- `entity.rs` provides `Entity` fat struct, `EntityPool`, `SpriteStr`, `ColStr`, `UpdateFn`

### Phase 2 — Helper Functions & Spawn System ✅ COMPLETE
- `helpers.rs` — all shared helpers ported 1:1 from Lua
- `spawn.rs` — `ClassDef`, `DQ` class table (all 55 entries), `s()`, `SpawnQueue`, `tp()`
- Clippy clean after fixes: `is_some_and`, `is_ok_and`, `let-else`, `strip_prefix`, `while let`

### Phase 3 — Physics & Tile Collision ✅ COMPLETE
- `physics.rs` created with full `t0()`, `tn()`, `fi()`, `apply_gravity()` implementations
- `PhysCtx<'a>` struct carries mutable globals into collision routines (avoids circular borrows)
- Callback-based design: `fi_callback`, `spawn_callback`, `d3_callback` break circular deps
- Registered in `mod.rs` as `pub mod physics`
- Two `E0499` borrow errors fixed: coords extracted before spawn callback; redundant double-borrow removed
- `#![allow(dead_code, unused_variables, unused_imports)]` at top (clippy pass deferred)
- Unit tests for gravity cap (1.6 sparkle / 2.25 standard)

### Phase 4 — Player (IN PROGRESS)
- `MarioGame` struct expanded with ~50 new fields for player/level-flow state:

  **Player physics:** `player_idx`, `nb`, `nv`, `ev`, `em`, `nc`, `t2`, `eo`, `e3`, `e5`, `t7`, `nu`, `ds`

  **Timers/counters:** `n3`, `d_timer`, `ng`, `m`, `df`, `x`, `en`, `e0`

  **Level-flow flags:** `nh`, `n9`, `nn`, `f3`, `ek`, `nw`, `n0`, `n4`, `du`, `es`, `ew`

  **Camera/bounds:** `nx`, `dk`, `d6`, `dr`

  **Per-frame tg() accumulators:** `i8`, `t1`, `dn`, `i4`

  **Scoring/title:** `ei`, `e7`, `et`, `ey`, `eg`, `e9`, `d4`

  **Flagpole/castle:** `tr`, `f4`, `fh`

  **Pipe/warp:** `ed` (`HVec<i32,5>`), `er` (`heapless::String<64>`)

- **Next step:** create `player.rs` with `ia()`, `ir()`, `il()`, `i7()`

---

## Key Implementation Decisions (Accumulated)

### Entity system
- `Entity` is a fat struct; all 27 entity types share one type
- `flags` field is `f32` (mirrors Lua integer-in-float); cast to `u8` for bitmasking
- `SpriteStr` is a `heapless::String<32>` for colon-comma sprite specs
- `ColStr` is a `heapless::String<16>` for palette remap bytes
- `UpdateFn` enum replaces function pointers; variants named after minified Lua names
- `EntityPool` is `[Option<Entity>; 64]` with `get/get_mut/iter/iter_mut/len/remove`
- Player is always `g[1]` in Lua → `player_idx: usize` field on `MarioGame` (typically 0)

### Flags encoding
- Original Lua: `dq` stores flags as a combined f32 with integer + fractional bits
  - Integer part (floor) = bitmask: 128=solid, 64=collidable, 32=push, 16=stompable, 8=shell, 4=?, 2=vulnerable, 1=xflip-follows-dx
  - Fractional bits: `&.125` (=1/8) = singleton; `&.5` (=1/2) = Luigi-only; `&.25` = not used for spawn
- Rust: `ClassDef.flags: u8` (integer part), `ClassDef.frac: u8` (fractional part × 8)

### Tile system
- `nq: [[u8; 1080]; 14]` — layer 0-13, col 0-1079
- `k(nq, x, y)` → `nq[y/8][x/8]` (PICO-8 layer=row, col=x/8)
- Tile 0 = empty; 142 = coin; 175 = vine; 190-195 = vine speed tiles
- `e1_tile(nq, x, y)` for tile value; `e1_flag(nq, sf, x, y, bit)` for sprite flag check
- `n1(nq, x, y, tile)` to write tile

### Physics
- `d1()` gravity cap: 1.6 for sparkles (id=33), 2.25 for all others
- `t0()` tile probe: 3 passes (center offset, -half_w, +half_w) for vertical, then horizontal
- Coin tile 142: consumed by `d3_callback`, calls `n1` to clear tile
- Block hit `fi()`: checks `fget(t, 1)` for breakable; item type from `t % 1 / 0x.1 = (t as integer) & 0xF`
- `tn()` entity loop: AABB overlap `abs(Δx)*2 < w1+w2 && abs(Δy)*2 < ht1+ht2`
- Stomp detection: player `dy >= 0` and player bottom above enemy center
- Shell velocity = ±2.0 when kicked
- Callback pattern: callers pass closures for spawn/d3/fi to break circular module deps

### Helpers
- `r_apply(g, ih, pairs)` — runtime match-on-string dispatcher for bulk field set (`r"..."` in Lua)
- `parse_r_str(s)` — splits `"field,val,field,val"` into pairs via heapless vec
- `n2(buttons, b)` — `btn(b)` equivalent; `ti(buttons, prev, b)` — `btnp(b)` equivalent
- `anim_frame(anim, rate, frame)` — `_(anim, rate)` equivalent (picks comma-split frame)
- `pico8_sgn(x)` — returns `1.0` if x≥0, `-1.0` if x<0 (PICO-8 sgn, not Rust signum)
- `points_for_tier(n)` → score lookup matching Lua `p()` table

### Spawn system
- `DQ` class table: 55 entries, const array of `ClassDef` structs
- `s(game, id, x, y, dx_ov, dy_ov)` creates entity, copies `ClassDef` fields, applies dx/dy overrides
- `SpawnQueue` = `heapless::Vec<SpawnEntry, 256>` with `entnum, x, y, ents, xv, yv`
- `tp(game)` drains spawn queue as camera scrolls right; uses `dk` = 136 (or 384 world 4)

### Global-state naming (Lua → Rust field)
| Lua | Rust field | Notes |
|-----|-----------|-------|
| `g` | `game.g` | EntityPool |
| `h` | `game.h` | camera X |
| `w` | `game.w` | world |
| `c` | `game.c` | level |
| `y` | `game.y_screen` | sublevel |
| `tc` | `game.tc` | gravity constant |
| `ni` | `game.ni` | lives |
| `nz` | `game.nz` | coins |
| `ei` | `game.ei` | score (i64) |
| `d` | `game.d_timer` | transition timer (renamed to avoid keyword) |
| `m` | `game.m` | invincibility timer |
| `nd` | `game.nd` | star timer |
| `v` | `game.v` | pipe entry countdown |
| `nn` | `game.nn` | vine climb timer |
| `np` | `game.np` | is Luigi |
| `d8` | `game.d8` | run speed factor |
| `no` | `game.no` | last spawned index |
| `nb` | `game.nb` | direction intent |
| `nv` | `game.nv` | sprite index |

---

## Porting Phases

### Phase 1 — Scaffolding & Core Data (1 session)
- Create `supren/crates/games/src/mario/` module
- `mod.rs` — `MarioGame` struct with all global state fields (single-letter names preserved), `Pico8` impl stub
- `data.rs` — sprite sheet (GFX from `__gfx__` section), tile flags, `dg` Huffman blob, `dx` offset table
- `decode.rs` — port `dh()` (Huffman decompressor) and `dc()` (tile RLE decoder) to Rust
- `entity.rs` — `Entity` struct with **all possible fields** across all entity types (fat struct), `g: EntityPool`

### Phase 2 — Helper Functions & Spawn System (1 session)
- `helpers.rs` — all shared helpers ported 1:1: `r()`, `ny()`, `n6()`, `ea()`, `n5()`, `nk()`, `th()`, `nt()`, `n2()`, `ti()`, `l()`, `e()`, `e8()`, `nr()`, `d1()`, `_()`, `i5()`
  - `r()` is the most critical — implement as a match-on-field-name dispatcher (not a real macro yet)
  - `n2()`/`ti()` — stub the demo-playback `eh()` path; map directly to `btn()`/`btnp()`
- `spawn.rs` — `s()` (spawn entity), `ej` spawn queue, `tp()` (lazy spawn as camera scrolls), `dq` class table
- Utility: `k()`, `e1()`, `n1()`, `p()` (points popup), `f()` (sfx stub), `nf()` (music stub)

### Phase 3 — Physics & Tile Collision (1 session)
- `physics.rs` — `d1()` (gravity), `t0()` (floor/ceiling/wall tile collision), `tn()` (entity-entity collision)
- `physics.rs` — stomp detection, shell bouncing, bridge break (`fi()`)
- Port exactly including the `\8*8` integer snap logic and the `0x.1` fixed-point constants

### Phase 4 — Player (1–2 sessions)
- `player.rs` — `ia()` ported directly, preserving all the nested `if/do` structure
  - All the `r"e,..."` calls become `r(game, "e,...")` or inline field sets
  - `n8` sprite list, `nv` animation index, `ev`/`em` walk cycle
  - `nb` direction intent, `tt` acceleration, `dd` drag, `nc` jump counter
  - Power-up state: `hp` 1/2/3, `ht` hitbox height
- `player.rs` — `ir()` (pipe enter), `il()` (vine/flagpole climb), `i7()` (flagpole sequence)

### Phase 5 — Enemies (1–2 sessions)
- Keep all enemy update fns in one `enemies.rs` initially — they share helpers heavily
- Goomba (`i9`), Koopa/shell (`j`), Bullet Bill (`ix`), Lakitu (`is`), Spiny (`ip`)
- Chain Chomp (`ic`), Hammer Bro (`t4`), Thwomp (`ij`), Buzzy Beetle (`dt`), Lightning Cloud (`iw`)
- Bowser (`ib`) + Bowser fire (`td`) — note `ib` uses `nw` (Bowser alive flag) shared globally
- Note: `o.fn` stored as `UpdateFn` enum; `dq` table maps entity ID → `(UpdateFn, flags_byte, width, height, gravity)`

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

1. **Level data**: Port `dh()` + `dc()` to Rust; ship `dg`/`dx` as `static` byte arrays; decode into `nq` at init. Pre-extraction is a **Phase 2** refactor.  
2. **`r()` helper**: Implement as a runtime match-on-string-key dispatcher — ugly but 1:1. Later pass makes it a macro or inlines it.  
3. **`sprt` field**: Store as a `heapless::String<32>` (same colon-comma format as Lua). `i5()` and `_()` parse it at draw time exactly as original.  
4. **`o.fn` entity update**: `UpdateFn` enum with one variant per update function (~27). Dispatch in the main entity loop.  
5. **`nq` dimensions**: `[[u8; 1080]; 14]` — covers max level width from `dx` table (last offset 8619 ÷ 8 nibbles/col ≈ 1077 cols).  
6. **`el[]` nibble array**: Build in `mario_init()` from GFX byte data (mirroring the `_init` memcpy + nibble loop). ~630 entries.  
7. **`n2()`/`ti()`**: Stub demo-playback path (`eh()` → always `false`). Just call `btn()`/`btnp()` directly.  
8. **Audio**: Stub `f()` and `nf()` with DFPlayer call signatures. Track mapping deferred.  
9. **Sprite sheet**: Extract from `__gfx__` section — same process as Celeste.  
10. **Screen size**: 128×128 → 240×320 at 2× scale centered, like Celeste.  
11. **Two characters**: `a.sprt` string `d4`/`e9` stored as an enum on `MarioGame`. Same `ia()` logic for both.  
12. **`nq` tile 0 = empty**: Use 0 as "no tile". Tiles are 1-indexed in original; keep that convention.

---

## Code Quirks & Gotchas

Things that will bite you if you don't know them.

### PICO-8 fixed-point math
- **`0x.1` = 1/16 = 0.0625**, not 0.1. `0x.5` = 0.5, `0x1.5` = 1.3125. All hex literals in the Lua source are 16.16 fixed-point.
- **`ei += d >> 16`** — in PICO-8, `>>16` on a number just extracts the integer part (since numbers are 16.16 fixed point). In Rust this is just a cast to `i32`. Score values in the Lua are always whole numbers.
- **`t%1\0x.1`** — "remainder of t divided by 1, then floor-divide by 0.0625" = extract the low nibble of the fractional part = item type index stored in a tile's fractional component.

### `pico8_sgn` is NOT `f32::signum`
- PICO-8 `sgn(0) = 1` (positive). Rust `0f32.signum() = 0.0`. Every direction/snap calculation that uses `sgn` in the Lua **must** use `pico8_sgn`, not `.signum()`. Wrong function = entities teleporting or walls not snapping. This comes up constantly — physics, direction flipping, tile snap, spawn offsets.

### Lua `for n=-0.5, 5` with step 1
- PICO-8 `for n=-.5,5` iterates: **-0.5, 0.5, 1.5, 2.5, 3.5, 4.5** (6 steps). The step is always 1 when not specified, even from a fractional start. The vine-tile check in `ia()` relies on this to produce tile IDs 190–195.

### `nq` indexing is (layer=y/8, col=x/8), not (x, y)
- `k(nq, x, y)` = `nq[y/8][x/8]`. The *first* index is the **row** (y-divided), the second is the **column** (x-divided). Getting these backwards produces silent wrong tile reads — no panic, just wrong game logic.

### `flags` is `f32`, not an integer
- In Lua everything is a number. `o.flags` is stored as `f32` on `Entity` to match. Always cast with `o.flags as u8` before bitmasking. Writing `o.flags & 64 != 0` **will not compile** — you need `(o.flags as u8) & 64 != 0`.
- The fractional part of `flags` in `dq` encodes spawn behaviour (singleton/Luigi-only), not collision. Split on spawn into `ClassDef.flags` (integer, `u8`) and `ClassDef.frac` (fractional×8, `u8`).

### Reserved keywords in Rust that clash with Lua names
- **`fn`** (entity update function field) → `update_fn` on `Entity`, `UpdateFn::FlagpoleFn` for the flagpole function variant.
- **`d`** (transition timer) → `d_timer` on `MarioGame`.
- **`y`** (sublevel index) → `y_screen` on `MarioGame` (also conflicts with `Entity.y`).
- **`type`**, **`loop`**, **`match`** — not used in entity fields but watch out in future.

### `r"e,..."` vs `r"l,..."` vs `r"o,..."`
- In the Lua, `r"e,field,val"` targets the current entity (`o`), `r"l,field,val"` targets the **player** (`a = g[1]`). Some calls mix both prefixes in one string. `r_apply` in Rust currently only operates on one entity index — callers must split mixed-prefix strings manually.

### `del(g, n)` removes and **shifts** indices in Lua
- In the original Lua `g` is a list; `del` removes and slides everything left. In Rust `EntityPool` uses `[Option<Entity>; 64]` with tombstoning — removal leaves a gap, iteration skips `None` slots. Any code that assumes `g[n]` is still the same entity after any removal must be re-examined.

### Entity ID 1 = player, but `ih` (current loop index) ≠ 1 necessarily
- In Lua, `l"1"` checks `o.id == "1"` (entity type 1 = player). In Rust this is `entity.id == 1u8`. The entity's pool slot index is separate from its `id`. Don't confuse `player_idx` (slot index) with `id == 1` (entity type). They happen to match on init but don't have to.

### `e2` singleton counter is only incremented, never decremented
- `s()` increments `e2` by `ClassDef.frac` for singleton-flagged entities and blocks spawning if the limit would be exceeded. But `e2` is **never decremented when a singleton entity dies**. This matches the original Lua — once a boss or singleton is spawned, the slot stays "used" for the level lifetime. It resets in `nl()` (new level).

### The `t0()` probe order is vertical-first, then horizontal
- Gravity + vertical probing happens before horizontal wall probing. Swapping the order produces subtle corner-clipping bugs where entities clip into floors at walls. The Lua does vertical in the first `for i=1,3` pass, horizontal in the second. Keep it that way.

### `o.t3` used as an `Option`-like sentinel
- In Lua, `o.t3` starts as `nil` for most entities and is only set to a number for entities that use it (Buzzy Beetle shell timer, etc.). The guard is `o.t3 and o.t3>=0`. In Rust `t3` is `i32`, so use `-1` as the "not initialised" sentinel and check `o.t3 >= 0`.

### `e8"128"` and `e8"64"` are collision-enable flags, not values
- Flag bit 128 (`0x80`) on an entity = **tile collision active** (`t0` runs). Flag bit 64 (`0x40`) = **entity-entity collision active** (`tn` runs). Most enemies have both. Dead entities and particles typically have neither. Check `ClassDef.flags` values in `spawn.rs` if an entity isn't colliding as expected.

### Lua `and`/`or` used as ternary expressions
- `a and b or c` = ternary `b if a else c`. This pattern is everywhere. It breaks if `b` is falsy (0 or false) — but the Lua author mostly avoided that case. When porting, a Lua `x = a and b or c` becomes `let x = if a { b } else { c };` in Rust.

### The fireball count `i8` / `dz`
- In `tg()`, `dz` and `d0` are reset to 0 at the start of the entity loop. Individual entity update functions increment them during their own frame. After the loop, `i8 = dz` and `t1 = d0`. In `ia()`, `i8 < 3` is the fireball spawn limit — it counts **live** fireball entities that incremented `dz` during this frame's entity loop. The fireball entity function (`t6` / `Nm` sparkle variant) is what increments `dz`.

### Warp data `ff[c]` is a colon-separated list of pipe connections
- Each entry in `ff` is `"sublevel,col:sublevel,col:..."`. `ir()` splits on `:` to get each connection pair, then splits each pair on `,`. Destination encoding: if dest > 100, `c = dest % 100` (new level); otherwise `y = dest` (new sublevel in same level).

### Audio is fully stubbed — `f()` and `nf()` are no-ops
- Every `f"N"` (SFX) and `nf"N"` (music) call in the Lua has a corresponding stub call in the Rust port. They do nothing until DFPlayer track mapping is done. The stubs are intentional — don't remove them, they mark where audio cues should fire.

### `col` field encodes raw palette bytes, not colour names
- `o.col = "ai"` means remap palette index 1 → `ord('a') = 97` and index 2 → `ord('i') = 105`. These are PICO-8 palette colour codes stored as raw chars. The draw function iterates `o.col` char by char and calls `pal(n, char_value)`. Zero-length `col` = no remap.
