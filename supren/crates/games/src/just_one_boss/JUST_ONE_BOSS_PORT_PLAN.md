# Just One Boss — Port Plan

> Historical implementation plan. Completion marks below do not establish
> source parity. Current audit and repair order:
> `SOURCE_PARITY_PLAN.md`.

## Source
- **PICO-8 Lua**: `FOSS-games-source/just-one-boss-master/just_one_boss.p8` (~2,430 lines of Lua)
- **Author**: Ayla~Nonsense (formerly Bridgs)
- **Genre**: Boss duel — player on an 8×5 grid fights a magic mirror through 5 phases
- **License**: Open source (source published by author)

## Game Overview

Single-screen boss fight. The player moves on an **8×5 grid** (cells are 10px wide × 8px tall).
A magic mirror boss cycles through **5 phases** of increasingly complex attack patterns, each
ending when the player collects enough **magic tiles** to fill the boss health bar. The boss has
a **hard mode** that doubles pattern complexity. High scores (score + time) are persisted.

### Key Mechanics
- **Grid movement**: Player steps 1 tile at a time (4-frame step animation)
- **Teeter/bump**: Moving off-grid or into obstacles causes teeter/bump stun
- **Magic tiles**: Spawn randomly, player walks over them → particles fill boss HP bar
- **Boss phases**: 0 (intro) → 1 (cards) → 2 (flowers + reflection) → 3 (coins) → 4 (combined) → 5 (victory)
- **Boss attacks**: Card throws, flower patches, coin slams, laser beams, hat toss
- **Player reflection**: Phase 2+ mirrors player on opposite side of grid
- **Boss reflection**: Phase 3+ (normal) / various (hard) — clone of the boss
- **Score multiplier**: Consecutive tile pickups increase multiplier
- **Hard mode**: Unlocked after first clear, harder attack patterns

## Architecture Analysis

### Two Core Systems

1. **Entity System** (29 entity types)
   - Dynamic spawn/despawn into a flat list
   - Each entity: position, velocity, counters, hit channels, render layer
   - Update → hit detection → sort by render layer → draw
   - **Inheritance**: Some entity types extend others (loaded via sprite flag `fget(sid+3)`)
     - `title_screen` extends `screen`
     - `credit_screen` extends `screen`
     - `victory_screen` extends `screen`
     - `game_over_screen` extends `screen`
     - `player_reflection` extends `player`
     - `magic_mirror_reflection` extends `magic_mirror`

2. **Promise System** (async animation chains)
   - Promises chain: `entity:promise_sequence("move_here", 30, "shoot_laser", "return")`
   - Each promise: wait N frames, call a method, or wait for another promise
   - `and_then()`, `and_then_sequence()`, `and_then_repeat()`
   - Cancel propagation (parent → children)
   - **This is the biggest porting challenge** — it's essentially a coroutine system

### Entity Types (29)

| # | Name | Notes |
|---|------|-------|
| 1 | top_hat | Spawns bunnies every 15 frames |
| 2 | spinning_top_hat | Falls + wobbles, colored |
| 3 | bunny | Gravity-affected projectile |
| 4 | curtains | Open/close animation |
| 5 | screen | Base class for UI screens |
| 6 | title_screen | Extends screen, start/hard mode |
| 7 | credit_screen | Extends screen, thank you text |
| 8 | victory_screen | Extends screen, score display |
| 9 | game_over_screen | Extends screen, retry/quit |
| 10 | player_figment | Death animation ghost |
| 11 | player | Grid movement, hurt, input |
| 12 | player_health | 4 hearts display |
| 13 | boss_health | HP bar (0-60) |
| 14 | magic_tile_spawn | Spawn animation rectangle |
| 15 | magic_tile | Collectible tile, rainbow |
| 16 | player_reflection | Extends player, mirrors on X |
| 17 | playing_card | Spinning card projectile |
| 18 | flower_patch | Blooms → hitbox |
| 19 | coin | 3 HP, occupies tile |
| 20 | coin_slam | Directional slam hitbox |
| 21 | particle | Line particle with gravity/friction |
| 22 | magic_mirror | **THE BOSS** — mirror + 2 hands |
| 23 | magic_mirror_reflection | Extends boss, clone with colors |
| 24 | magic_mirror_hand | Left/right hand, poses, attacks |
| 25 | mirror_laser | Vertical laser beam |
| 26 | heart | Pickup, heals player |
| 27 | poof | 3-frame poof animation |
| 28 | pain | Hurt visual effect |
| 29 | points | Floating score text |

### Data Sizes
- **Sprite sheet**: 128×128 4-bit indexed = 8,192 bytes
- **Sprite flags**: 256 bytes (encodes entity properties per 6-sprite group)
- **Map data**: 128×16 but sparse (just a background tile pattern) — small
- **Pico8Screen framebuffer**: 128×128 = 16,384 bytes
- **Font**: Reuse from Celeste port (PICO-8 standard font)
- **Palette**: Reuse from Celeste port (PICO-8 standard 16-color)

### RAM Estimate
- Entity array: ~200 bytes/entity × 128 max = **25 KB**
- Promise array: ~64 bytes/promise × 64 max = **4 KB**
- Pico8Screen: **16 KB**
- Sprite sheet: **8 KB**
- Game state: **~1 KB**
- Map data: **~2 KB**
- **Total: ~56 KB**

## Porting Decisions

### Reuse from Celeste ports
- `celeste::pico8::Pico8` trait (drawing primitives)
- `celeste::renderer::Pico8Screen` / `Pico8State` (128×128 indexed framebuffer)
- `celeste::math` (p8_rnd, p8_flr, p8_cos, p8_sin, trig, RNG)
- `celeste::data::PALETTE` (16-color PICO-8 palette)
- `celeste::data::FONT` (PICO-8 font)
- Strip rendering / blit infrastructure

### Promise System → State Machine + Action Queue

The Lua promise system is deeply dynamic. In Rust, we translate it to:

**Option A — Enum-based action queue per entity**:
Each entity that uses promises (boss, hands, screens) gets an action queue:
```rust
struct ActionQueue {
    steps: [Action; MAX_STEPS],
    len: usize,
    current: usize,
    wait_frames: u16,
}

enum Action {
    Wait(u16),
    MoveTo { x: f32, y: f32, dur: u16, easing: Easing, anchors: Option<[f32; 4]>, relative: bool },
    CallMethod(EntityMethod),
    SpawnEntity(EntityKind, ...),
    Die,
    // ...
}
```

This is simpler but can't represent the full generality of nested promise chains.

**Option B — Flattened promise array** (closer to original):
Keep a global promise array. Each promise stores an entity index + an action enum.
Promises chain via indices. This maps more closely to the original.

**Decision**: Option B — flattened promise pool. More faithful, handles the boss's
deeply nested `and_then_sequence` / `and_then_repeat` patterns.

### Entity Inheritance → Enum + Shared Base

```rust
struct Entity {
    // shared fields (position, velocity, counters, flags)
    kind: EntityKind,
    x: f32, y: f32,
    vx: f32, vy: f32,
    // ... (all base fields from spawn_entity)
    // per-kind extra data stored in EntityKind variant
}

enum EntityKind {
    TopHat,
    SpinningTopHat { /* parent index, colors */ },
    Player { facing: u8, step_frames: u8, ... },
    MagicMirror { left_hand: EntityIdx, right_hand: EntityIdx, expression: u8, ... },
    // ...
}
```

### Entity References → Index-Based

Entities reference each other by index into the entity array (e.g., boss.left_hand,
boss.right_hand, laser.parent). Use `EntityIdx = u8` (or Option<u8> for nullable).

### Grid System

Play area is 8 columns × 5 rows.
- `col(x) = 1 + floor(x / 10)` (1-indexed, cols 1..=8)
- `row(y) = 1 + floor(y / 8)` (1-indexed, rows 1..=5)
- Cell center: `x = 10*col - 5`, `y = 8*row - 4`
- Valid range: col ∈ [1,8], row ∈ [1,5]

### Rendering Coordinate System

The game uses a camera offset for the play area:
- Background drawn with `camera(shake_x - 1, -1)`
- Entities drawn with `camera(shake_x - 23, -65)`
- UI elements (curtains, score, timer) drawn with `camera(shake_x)` (entity render_layer ≥ 13)

So entities at grid position (45, 20) appear at screen pixel (45+23, 20+65) = (68, 85).

## Module Structure

```
supren/crates/games/src/just_one_boss/
  mod.rs          — JustOneBossGame struct, constants, public API, game state
  data.rs         — Sprite sheet, sprite flags, map data
  entity.rs       — Entity struct, EntityKind enum, spawn, update, draw dispatch
  promise.rs      — Promise system (pool, chaining, actions)
  movement.rs     — Bézier movement, easing functions, idle bobbing
  player.rs       — Player entity logic (input, step, teeter, bump, hurt)
  boss.rs         — Magic mirror + hands (phases, attacks, expressions)
  boss_patterns.rs — Boss attack choreography (decide_next_action per phase)
  screens.rs      — Title, victory, game_over, credit screens + curtains
  pickups.rs      — Magic tiles, hearts, coins, flowers
  particles.rs    — Particles, poof, pain, points, cards, bunnies, hats
  plugin.rs       — GamePlugin trait implementation
  session.rs      — Session lifecycle (render-gated)
  menu.rs         — Pause menu overlay (render-gated)
```

## Phase Plan

### Phase 1: Skeleton & Data (1 session)
- Create module directory and `mod.rs`
- Extract sprite sheet from `__gfx__` section → `data.rs`
- Extract sprite flags from `__gff__` section → `data.rs`
- Extract map data from `__map__` section → `data.rs`
- Parse entity properties from flag data (render_layer, frames_to_death, etc.)
- Constants (colors, grid dimensions, etc.)
- Empty `JustOneBossGame` struct

### Phase 2: Entity System (1-2 sessions)
- `Entity` struct with all base fields
- `EntityKind` enum (29 variants with per-kind data)
- Entity array (`[Option<Entity>; MAX_ENTITIES]`)
- `spawn_entity()` — flag-based property loading + kind-specific init
- `entity_update()` — counter decrements, velocity application, death
- `entity_draw()` — kind dispatch
- Hit detection loop (hitbox_channel & hurtbox_channel)
- Render sort (insertion sort by render_layer, then y)
- `filter_out_finished()` — remove dead entities

### Phase 3: Promise System (1-2 sessions)
- `Promise` struct (context entity, action, wait frames, chaining)
- `PromisePool` — fixed-size array of promises
- Actions: Wait, Move, CallMethod, Die, SpawnEntity
- `and_then()`, `and_then_sequence()`, `and_then_repeat()`
- Cancel propagation
- Integration with game update loop
- `entity.promise_sequence(...)` helper

### Phase 4: Movement & Drawing Helpers (1 session)
- Bézier curve movement (`entity.move()`)
- Easing functions: `linear`, `ease_in`, `ease_out`, `ease_out_in`
- `calc_idle_mult()` — idle bobbing for boss/hands
- `draw_sprite()` helper (sspr with offset)
- `color_wash()`, `print_centered()`
- `slide()` animation
- `poof()` spawning
- `spawn_particle_burst()`

### Phase 5: Player (1 session)
- Player entity kind data (facing, step system, teeter, bump, stun, invincibility)
- `check_inputs()` — d-pad → queue_step
- `step()` / `apply_step()` — 4-frame grid movement
- `undo_step()` — teeter/bump reversal
- `bump()` — wall/obstacle collision
- `get_hurt()` — damage, invincibility, stun, game over trigger
- Player reflection (mirror X, copy props)

### Phase 6: Boss — Core (1-2 sessions)
- Magic mirror entity kind (expression, hands, coins, flags)
- Hand entity kind (pose, dir, visibility, bouquet, wand)
- `init()` — spawn hands
- `appear()` / `disappear()`
- `set_expression()`, `set_pose()`
- `apply_colors()` — mirror/reflection palette swaps
- `return_to_ready_position()`
- `cancel_everything()` — cancel all boss promises, despawn boss entities

### Phase 7: Boss — Attack Patterns (2-3 sessions)
- `throw_cards()` — hand throws cards across rows
- `conjure_flowers()` — flower patch spawn + bloom
- `throw_coins()` — coin toss to player position
- `shoot_lasers()` / `shoot_laser()` — laser charge + fire
- `throw_hat()` — spinning top hat toss
- `pound()` — hand slam
- `cast_reflection()` — wand flourish + spawn reflection
- `reel()` — boss hurt reaction
- `phase_change()` — per-phase intro animations
- `decide_next_action()` — phase-based attack selection loop
- Hard mode variants for all patterns

### Phase 8: Supporting Entities (1 session)
- Screens: title_screen, victory_screen, game_over_screen, credit_screen
- `check_for_activation()`, `draw_prompt()`
- `on_activated()` callbacks
- Curtains (open/close animation)
- Magic tiles (spawn animation, collection, boss HP fill)
- Playing cards, flowers, coins, coin slams
- Heart pickup
- Particles, poof, pain, points, bunnies, top hats

### Phase 9: Game Flow (1 session)
- `_init()` → `init()`
- `_update()` → `update()` — freeze frames, timer, rainbow color, promise tick, entity tick, hit check
- `_draw()` → `draw()` — clear, camera shake, background map, entity draw, UI (score/timer/multiplier)
- `start_game(phase)` — spawn player, health bars, boss
- `show_title_screen()`
- Score tracking, timer, hard mode toggle
- High score persistence (cart data → save system)

### Phase 10: UI Integration (1 session)
- `JustOneBossGame` public API: `new()`, `init()`, `advance()`, `draw()`
- GamePlugin trait implementation
- Session lifecycle (render-gated)
- Input mapping (d-pad → grid movement, button → start/confirm)
- Strip rendering via Pico8Screen
- Pause menu overlay
- High score save/load wiring

### Phase 11: Testing & Polish (1 session)
- Unit tests for grid math, easing, movement
- Entity spawn/despawn tests
- Promise chain tests
- Boss phase transition tests
- On-device testing
- Performance tuning

## Remaining Work

### Playable-loop blockers
- [x] **Boss-health particle completion** — Particle arrival increments visible
  boss health and starts rainbow feedback.
- [x] **Boss-health threshold/phase transition wiring** — Health milestones
  drive tutorial reveal, phase choreography, bar drain, and phases 1-5.
- [x] **Victory transition** — Final phase creates victory screen, then credits
  and title continuation.
- [x] **Game-over retry progression** — Combat pauses while pause-immune screen
  entities and promises continue accepting retry/give-up input.
- [x] **Frame-pacing epoch** — Session-relative deadline uses bounded catch-up
  and resynchronizes after stalls.
- [x] **Scene cleanup/reset** — Restart retains title/curtains, clears stale
  entities/promises, named references, and terminal flags.

### Integration correctness
- [x] **End-to-end scripted test** — Drive title activation, phase 0 pickup,
  phases 1-5, victory, credits, title return, player death, retry, and give-up.
  Existing 159 tests validate pieces but never prove complete playable loop.
- [x] **Promise-pool exhaustion behavior** — Long choreography ignores many
  returned promise/entity indices. Verify full fight stays below 64 promises and
  128 entities; failed spawns must not silently stall progression.
- [x] **Real entry timestamp/RNG seed** — `GamesHost` constructs
  `JustOneBossLive::new(0)`. Pass current time so pacing epoch and RNG do not
  always start at zero.
- [x] **Pause/game-over state ownership** — `session.paused`,
  `game.is_paused`, `game.game_over`, and plugin `is_frozen()` overlap. Define
  which states stop combat, which keep screen entities moving, and which report
  score once.

### Gameplay Bugs
- [x] **MirrorLaser `is_hitting` override** — Fixed: column-only check for vertical beam.

### Audio (deferred)
- [ ] **SFX/music stubs** — 23 `sfx()`/`music()` comment stubs across 4 files. `Action::Music` handler is a no-op. Cosmetic until audio integration.

### Polish / Edge Cases
- [x] **CoinSlam spawn on hard mode** — Fixed: `CoinLand` now spawns 4 directional slams on hard mode, clamped to grid bounds.
- [x] **Flower `bloom()` activation** — Fixed: added `BloomFlowers` action, wired into conjure_flowers sequence after delay.
- [x] **High score persistence** — Victory results use shared flash-backed score pipeline; stored best score/time unlock hard mode and render on victory screen.
- [ ] **On-device testing** — Phase 11 calls for hardware testing and performance tuning.

## Estimated Effort
- **~12-15 sessions** total
- **~2,500 lines of Lua** → estimated **~5,000-7,000 lines of Rust**
- Complexity driver: Promise system translation + boss choreography
