# Celeste Classic 2 — Port Plan

A faithful port of **Celeste Classic 2** (Maddy Thorson, Noel Berry, Lena Raine)
to the `supren-games` Rust crate, leveraging the existing Celeste Classic 1 port's
infrastructure wherever possible.

---

## 1  Source Recommendation

**Primary source: PICO-8 Lua** (`Celeste2-main/`)

| Criterion                | PICO-8 Lua                        | GBA C                              |
|--------------------------|-----------------------------------|-------------------------------------|
| Fidelity to original     | Identical — *is* the original     | "Aims for accuracy", minor changes |
| Graphics                 | Original 16-color art             | Reduced quality, 4bpp GBA tiles    |
| Code clarity             | ~1 600 lines, readable Lua        | ~2 400 lines, scattered C structs  |
| Level data               | px9-compressed in .p8 cartridges  | Pre-extracted raw binary blobs     |
| Object system            | Dynamic Lua metatables            | Typed C structs                    |
| Audio                    | Original PICO-8 SFX/music         | "Could use improvement"           |

**Use PICO-8 Lua for all game logic.** Use GBA C source as a secondary reference for:
- Pre-extracted level tile/collision/ice binary data (saves writing a px9 decompressor)
- Typed struct definitions — helpful for designing Rust structs
- Object spawn data per level (`level_object_data[8]` in `gameobjects.h`)

---

## 2  Source Overview (PICO-8 Lua)

| File              | Lines | Purpose                                                |
|-------------------|------:|--------------------------------------------------------|
| `main.lua`        |  320  | Game loop, camera, particles, HUD, screen wipe, draw   |
| `gamestate.lua`   |  277  | Level definitions (8 levels), camera modes, load/begin |
| `input.lua`       |   66  | Input with grapple button, buffered press, axis turn   |
| `object.lua`      |  185  | Object base: type registry, collision, movement        |
| `objects.lua`     |  337  | All non-player object types                            |
| `player.lua`      |  779  | Player states, grapple, holding, scarf, death          |
| `px9_decomp.lua`  |  ~80  | px9 decompression (level tile data)                    |
| **Total**         |**~2 044** |                                                    |

---

## 3  What Can Be Reused from Celeste 1

### 3.1  Fully Reusable (shared crate-level code)

| Component                | File            | Notes                                     |
|--------------------------|-----------------|-------------------------------------------|
| `Pico8` trait            | `pico8.rs`      | All 15 methods work as-is. Button 5 already mapped (was "dash", becomes "grapple"). No changes needed. |
| `Pico8Screen` renderer   | `renderer.rs`   | Every drawing primitive (`spr`, `rectfill`, `circfill`, `line`, `print`, `map`, `pal`, `camera`) works unchanged. The existing `ScreenTarget` scaling/cropping system handles our display. |
| `Pico8State`             | `renderer.rs`   | Palette, camera, button state — identical model. |
| `Pico8Rng`               | `math.rs`       | Same PICO-8 RNG. |
| Math helpers             | `math.rs`       | `p8_rnd`, `p8_sin`, `p8_cos`, `p8_flr`, `p8_abs`, `p8_max`, `p8_min`, `p8_modulo`, `clamp`, `appr` (= Celeste 2's `approach`), `sign`, `maybe` — all identical. |
| `PALETTE_RGB565`         | `data.rs`       | Same 16-color PICO-8 palette. |
| Module pattern           | `mod.rs`        | `advance()`/`draw()` split, `state_only` vs `with_target` — same pattern applies. |

### 3.2  Pattern Reusable (copy & adapt)

| Component             | C1 File       | Adaptation Needed                                    |
|-----------------------|---------------|------------------------------------------------------|
| Object struct         | `objects.rs`   | New fields: `grapple_mode`, `hazard`, `holding`, `grapple_*` state. Remove C1-specific fields (`djump`, `dash_*`, `p_jump`/`p_dash`, hair). |
| Object dispatch       | `objects.rs`   | Same `match obj_type` pattern, but all-new type variants. |
| Tile queries          | `game.rs`      | `solid_at` works nearly identically. `ice_at` still needed. `spikes_at` is replaced by per-object hazard checking. Add `check_solid` on objects. |
| `init_object`         | `game.rs`      | Same object-pool allocation, but new types. |
| Save/checkpoint       | `save.rs`      | Different fields: level_index instead of room_x/y, per-level collected array, timer. |

### 3.3  Not Reusable (fully new)

- Player logic (completely different — grapple states, holding, scarf)
- All object behaviors (snowball, springboard, grappler, bridge, crumble, spawner)
- Camera system (8 distinct modes vs. simple room-following)
- Level loading / data format (variable-size levels vs. fixed 16×16 rooms)
- Input system (grapple buffering, axis turn detection)
- Visual effects (fog, columns, clouds, screen wipes, snow particles)

---

## 4  Architecture

### 4.1  Module Structure

```
supren/crates/games/src/celeste2/
├── mod.rs              # Public API: advance(), draw(), Celeste2Game
├── game.rs             # Game loop, camera, particles, HUD, wipe
├── player.rs           # Player states (0-100), grapple, scarf
├── objects.rs          # Object types + init/update/draw dispatch
├── input.rs            # Input state: axis, jump buffer, grapple buffer
├── levels.rs           # Level definitions, load, camera modes
├── data.rs             # Sprites, tiles, collision, level maps (binary)
├── data/               # Binary assets (extracted from PICO-8/.p8 or GBA)
│   ├── gfx.bin         # Sprite sheet (from core.p8 __gfx__ section)
│   ├── tile_flags.bin  # Per-tile collision/ice flags
│   ├── map1.bin .. map8.bin  # Per-level tile maps
│   ├── collision1.bin .. collision8.bin
│   └── ice1.bin .. (levels with ice)
└── CELESTE2_PORT_PLAN.md
```

### 4.2  Key Design Decisions

**Separate module from Celeste 1** — don't try to share game logic between the two.
The only shared code is the platform layer (`Pico8` trait, renderer, math) which
already lives in the `celeste` module and can be re-exported or moved to a shared
location.

**Fixed-point or float?** — Use `f32` like Celeste 1 port. The PICO-8 Lua source
uses floats natively; the GBA port uses `FIXED_16` because GBA lacks an FPU. The
RP2350 has hardware float, so `f32` is both simpler and faster.

**Object pool** — Same approach as Celeste 1: a fixed-size array of `Object` structs
with an `active` flag. Celeste 2 has fewer simultaneous objects than C1 in most
levels, but snowball spawners can create many. `MAX_OBJECTS = 32` should suffice
(GBA uses `MAX_SNOWBALL_COUNT = 10`).

**Level data** — Use the GBA port's pre-extracted binary tile/collision/ice data
rather than implementing px9 decompression. Each level has a different size (e.g.,
level 1 = 96×16 tiles, level 8 = 16×62 tiles), so maps are stored per-level rather
than in a single tilemap.

---

## 5  Object Types

### 5.1  Type Enum

```rust
enum ObjType {
    Player,         // sprite 2-5, state machine (0-100)
    GrapplePickup,  // sprite 6, powerup that gives grapple ability
    Snowball,       // sprite 14, holdable/throwable, HP=6
    Springboard,    // sprite 11-12, holdable platform, bounces player
    Grappler,       // sprite 7, red air anchor for grapple attachment
    Bridge,         // falling tile segments
    Crumble,        // breakable/respawning blocks
    Berry,          // collectible strawberry
    Checkpoint,     // respawn point marker
    Spawner,        // creates snowballs on a timer
    SpikeGroup,     // directional hazard (up/down/left/right)
    Smoke,          // particle effect
    Columns,        // background visual (parallax columns)
    Cloud,          // background cloud particle
    Snow,           // foreground snow particle
}
```

### 5.2  Grapple Mode

Each object type has a `grapple_mode`:
- `0` — no grapple interaction
- `1` — solid (grapple attaches, player pulls toward it) — e.g., crumble blocks
- `2` — solid centered (attach point is center) — e.g., grappler
- `3` — holdable (grapple pulls object to player) — e.g., snowball, springboard

### 5.3  Hazard Types

Spikes use directional hazard flags rather than tile-based detection:
- `0` = not hazardous
- `1` = up spikes
- `2` = left spikes
- `3` = down spikes
- `4` = right spikes
- `5` = omnidirectional (used for sawblades or similar)

---

## 6  Player State Machine

The player has a `state: i32` field with these states:

| State | Name              | Description                                          |
|-------|-------------------|------------------------------------------------------|
| 0     | Normal            | Walk, run, jump, wall-slide, gravity                 |
| 1     | Lift              | Riding a moving platform                             |
| 2     | Springboard       | Bouncing from a springboard                          |
| 10    | Grapple Throw     | Throwing grapple hook outward                        |
| 11    | Grapple Attached  | Attached to solid/centered grapple target, pull self |
| 12    | Grapple Pull      | Pulling holdable object toward self                  |
| 50    | Grapple Pickup    | Collecting the grapple powerup                       |
| 99    | Dead              | Death animation, respawn wipe                        |
| 100   | Finished          | Level complete, walk off screen                      |

### 6.1  Grapple Mechanics (State 10 → 11 or 12)

1. Player presses grapple button → enter state 10
2. `grapple_x/y` travel outward from player in `grapple_dir` at 4px/frame
3. Each frame, check what the grapple tip hits:
   - Solid tile → attach (state 11), pull player toward attach point
   - Object with `grapple_mode=1` (solid) → same as solid tile
   - Object with `grapple_mode=2` (centered) → attach to center
   - Object with `grapple_mode=3` (holdable) → state 12, pull object to player
   - Nothing after 24px travel → retract
4. State 11: player accelerates toward grapple point, can jump off for boost
5. State 12: holdable object is pulled; once close, player picks it up

### 6.2  Scarf Rendering

5 segments that trail behind the player with spring physics:
```
scarf[0] follows player neck position
scarf[i] follows scarf[i-1] with lerp + oscillation
```
Drawn as colored line segments using `line()` primitive.

---

## 7  Level System

### 7.1  Level Definitions

8 levels with variable dimensions and unique properties:

| Level | Size (tiles) | Camera Mode | Music | Special Effects              |
|-------|-------------|-------------|-------|------------------------------|
| 1     | 96 × 16    | Intro       | 0     | Clouds                       |
| 2     | 128 × 16   | Room-snap   | 10    | Columns                      |
| 3     | 128 × 44   | Barrier     | 20    | Fog mode 1                   |
| 4     | 128 × 64   | Offset      | 20    | Fog mode 2, palette swap     |
| 5     | 128 × 32   | Follow      | 30    | Background color change      |
| 6     | 128 × 32   | Follow      | 30    | Clouds                       |
| 7     | 128 × 32   | Follow      | 40    | Fog mode 3                   |
| 8     | 16 × 62    | Vertical    | 50    | Vertical level, final climb  |

### 7.2  Camera Modes

Each level has a unique camera behavior (function index in `gamestate.lua`):
1. **Intro** — scripted pan, then follow
2. **Room-snap** — PICO-8-style snap to 128px rooms
3. **Barrier** — follow with barriers at section boundaries
4. **Offset** — follow with vertical offset
5. **Follow** — smooth follow with look-ahead
6. **Follow variant** — similar with different bounds
7. **Follow variant** — with fog interaction
8. **Vertical** — clamp to narrow horizontal, follow vertical

---

## 8  Data Extraction Strategy

### 8.1  Sprite Sheet

The PICO-8 `__gfx__` section in `core.p8` contains the sprite data in hex nibbles.
Extract the same way as Celeste 1: parse hex → 4-bit packed binary.

Celeste 2 uses sprites 0-63 (8 rows × 8 cols of 8×8 sprites). Key sprites:
- 0: empty
- 2-5: player walk frames
- 6: grapple pickup
- 7: grappler (red)
- 8-9: bridge tiles
- 10: berry
- 11-12: springboard (normal/pressed)
- 14: snowball
- 15: checkpoint

### 8.2  Tile Data

**Option A (recommended):** Use GBA port's pre-extracted `map*.png.bin` and
`*.collision.bin` / `*.ice.bin` files. These are already in a usable binary format.
Write a small conversion script if the format doesn't match our needs exactly.

**Option B:** Write a px9 decompressor to read directly from `.p8` cartridge files.
More faithful but significantly more work for the same result.

### 8.3  Object Spawn Data

Each level has spawn positions for all objects. The GBA port encodes these in
`level_object_data[8]` (see `gameobjects.h` lines 205-228). Extract these as
const arrays in Rust.

---

## 9  Implementation Phases

### Phase 1: Scaffolding & Data ✅
- [x] Create `celeste2/` module with `mod.rs`, `game.rs`, `data.rs`
- [x] Extract sprite sheet from `core.p8` → `data/gfx.bin` (4096 bytes)
- [x] Extract tile flags → `data/tile_flags.bin` (128 bytes)
- [x] Offline px9 decompression → `data/level1.bin` … `level8.bin` (16608 bytes)
- [x] Define `Celeste2Game` struct, wire up `advance()`/`draw()`
- [x] Implement `input.rs` (grapple buffering, axis turn detection)
- [x] Add `celeste2` module to `lib.rs`

### Phase 2: Object System & Tile Rendering ✅
- [x] Define `Object` struct with grapple/hazard/player/holdable fields
- [x] Implement object pool, `create_object`, `destroy_object`
- [x] Port `check_solid`, `move_x`, `move_y` with subpixel remainders
- [x] Port `overlaps`, `contains` collision helpers
- [x] Implement `levels.rs` — 8 levels with all metadata
- [x] Draw tiles on screen with camera offset + palette swaps

### Phase 3: Player — All States ✅
- [x] Port player state 0 (walk, run, jump, wall-slide, gravity — correct Lua values)
- [x] Port `corner_correct_with_hazard` for player collision callbacks
- [x] Port `move_x_player`/`move_y_player` with state-aware corner correction
- [x] Port `check_hazards_at` (directional spike collision)
- [x] Port death state (99) with freeze, shake, death FX (circfill particles)
- [x] Port level-complete state (100) with screen wipe
- [x] Implement scarf rendering (5 segments, distance-clamped spring physics)

### Phase 4: Grapple System ✅
- [x] Port `start_grapple` (state 10 — throw, 6px/frame, 64px range, 3-row sweep)
- [x] Port state 11 (attached to solid, 8x initial boost, accel to 5x, y-correction)
- [x] Port state 12 (pull holdable, `move_x_pull` with corner_correct)
- [x] Port grapple boost mechanics (wall jump off grapple, grapple jump)
- [x] Port grapple retraction animation
- [x] Port `grapple_jump_grace` timing (4-frame window)
- [x] Port state 1 (lift — pull holdable to carrying position)
- [x] Port state 2 (springboard bounce — compress + spring, speed_y=-5)
- [x] Port state 50 (grapple pickup — gravity + music sequence)

### Phase 5: Objects ✅
- [x] Port `snowball` (holdable, throwable, friction, gravity, speed approach)
- [x] Port `springboard` (holdable, friction, gravity, sb_player tracking)
- [x] Port `grappler` (centered grapple target, hitbox -1/-1/10/10)
- [x] Port `bridge` (falling tile segments)
- [x] Port `crumble` (break + respawn timer, overlap respawn check)
- [x] Port `berry` (collect, timer, fly up, mark_collected)
- [x] Port `spawner` (create snowballs on 32-frame timer, camera range check)
- [x] Port `grapple_pickup` (bob animation, collection → state 50)
- [x] Port `checkpoint` (respawn location, level_checkpoint tracking)
- [x] Port `spikes` (V/H init with grounded/wall detection, hazard directions)
- [x] Port object interactions in shared player update (all 8 object types)

### Phase 6: Camera & Levels ✅
- [x] Port all 8 camera modes from `gamestate.lua`
- [x] Port `camera_x_barrier` helper
- [x] Port level transitions (death wipe out, fade-in wipe)
- [x] Port level intro cards (level name display, timer)
- [x] Port camera shake (randomized offset)
- [x] Port bounds checking (left/right/top edges, right_edge flag)

### Phase 7: Visual Effects & HUD ✅
- [x] Port snow particles
- [x] Port title screen (flash, text, snow)
- [x] Port palette swaps per level
- [x] Port timer HUD (HH:MM:SS display)
- [x] Port cloud system (parallax background — `draw_clouds`)
- [x] Port column rendering (background columns with parallax)
- [x] Port fog modes (foreground clouds via `draw_clouds`)
- [x] Port end-game score display (`show_score` at level 8 bottom)
- [x] Port `draw_sine_h` for wavy grapple line rendering
- [x] Port scarf frame persistence (update positions during `player_update`)
- [x] Port level 1 bridge music trigger + level 8 ending music
- [x] Port level intro end SFX (`psfx(17)`)

### Phase 8: Polish & Save System — In Progress
- [x] Port `psfx` lock parameter (`psfx_lock` with `sfx_timer` gating)
- [x] In-session checkpoint + berry collection persistence (checkpoint_init, is_collected)
- [x] `show_score` correctly scoped to level 8 only, reset in game_start (matches Lua)
- [x] Fix per-tile palette swap (flag 7 check, reset after each tile — matches Lua)
- [x] Add `sspr`, `pset`, `rect`, `clip`/`clip_reset` to Pico8 trait
- [x] Title screen: `sspr` logo + border `rect` + pal flash
- [x] Implement `sspr` rendering in renderer (camera-aware, transparency, palette-swapped)
- [x] Flash save system: `Celeste2Checkpoint`, `Celeste2SaveSlots`, `checkpoint()`, `load_checkpoint()`
- [x] Fix `titlescreen_flash` sentinel: use -100 (Lua nil equivalent) instead of -1, `!= -100` instead of `>= 0`
- [ ] Verify all object types spawn correctly in each level (playtest)
- [ ] Verify camera mode behavior across all 8 levels (playtest)

### Phase 9: Audio (Future — pending Supren audio system)
- [ ] Map SFX IDs to DFPlayer tracks
- [ ] Map music track IDs to DFPlayer tracks
- [ ] Add `psfx` note-offset/length parameters if needed
- [ ] Integrate with Supren audio driver once available

---

## 10  Shared Code Refactoring (Optional)

If both Celeste 1 and 2 will coexist in the codebase, consider extracting shared
infrastructure to a common location:

```
games/src/
├── pico8/              # Shared PICO-8 platform layer
│   ├── mod.rs          # Pico8 trait
│   ├── renderer.rs     # Pico8Screen, Pico8State, ScreenTarget
│   ├── math.rs         # p8_rnd, p8_sin, appr, sign, etc.
│   └── rng.rs          # Pico8Rng
├── celeste/            # Celeste Classic 1 (game-specific only)
└── celeste2/           # Celeste Classic 2 (game-specific only)
```

This is not blocking — Celeste 2 can initially duplicate the `use super::` imports
from the `celeste` module and refactor later.

---

## 11  Key Differences from Celeste 1 Port

| Aspect              | Celeste 1                           | Celeste 2                                |
|---------------------|-------------------------------------|------------------------------------------|
| Levels              | 30 fixed 16×16-tile rooms           | 8 variable-size scrolling levels         |
| Player mechanic     | Dash (air-dash with djump)          | Grapple hook + holdable objects          |
| Object count        | 18 types                            | 15 types (but more complex behaviors)    |
| Camera              | Room-snap (128×128 viewport)        | 8 distinct scrolling/snapping modes      |
| Input               | 6 buttons (L/R/U/D/O/X)             | Same 6 but X=grapple, buffered presses   |
| Visual effects      | Clouds, snow, particles             | +Fog, columns, scarf, grapple line       |
| Death               | Burst particles → respawn same room | Screen wipe → respawn at checkpoint      |
| Progression         | Linear room sequence                | Checkpoint-based within large levels     |
| Save                | Room reached + fruit bitmask        | Level + checkpoint + berry collection    |

---

## 12  Risk Areas

1. **Level data extraction** — px9 decompression is non-trivial. Mitigation: use
   GBA port's pre-extracted binary data.

2. **Camera modes** — 8 complex, level-specific behaviors. Test each independently.

3. **Grapple physics** — Precise feel depends on exact frame timings. Port 1:1
   from Lua, don't try to "improve" the math.

4. **Object holding/throwing** — Interaction between player, held object, and
   world collision is intricate. Port incrementally, test with snowballs first.

5. **Memory** — Variable-size level maps are larger than C1's fixed tilemap.
   Largest level (level 4) is 128×64 = 8 KB of tiles + collision. Pre-allocate
   for the largest level or use per-level static data.

6. **Sprite sheet differences** — Celeste 2 uses a different sprite sheet than C1.
   Must extract from `core.p8`'s `__gfx__` section, not reuse C1 data.
