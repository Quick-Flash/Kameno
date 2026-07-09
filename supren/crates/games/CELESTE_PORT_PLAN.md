# Celeste Classic Port Plan

Port of [ccleste](https://github.com/lemon-sherbet/ccleste) (C source port of PICO-8 Celeste Classic)
to Supren's `supren-games` crate as a 1:1 faithful Rust translation.

## Source Analysis

- `celeste.c`: 2033 lines of pure game logic, no allocations, callback-based PICO-8 API
- `celeste.h`: Public API — `init()`, `update()`, `draw()`, plus state save/load
- `sdl12main.c`: SDL frontend implementing 14 PICO-8 callbacks (rendering, input, audio)
- `tilemap.h`: `tilemap_data[8192]` (8 KB) + `tile_flags[128]` — tile map & collision flags
- `data/gfx.bmp`: 128×128 sprite sheet (16×16 grid of 8×8 sprites, 4-bit indexed color)
- `data/font.bmp`: 128×128 bitmap font (16×8 grid, 8×8 chars, 4-px advance)
- Screen: 128×128 pixels, 16-color PICO-8 palette, 30 fps

## Target Platform

- 240×320 RGB565 display (ST7789)
- RP2350 @ 275 MHz, 520 KB RAM
- Input: MCP23017 GPIO expanders (D-pad + buttons)
- Audio: DFPlayer Mini (stub for now)
- `f32` math (no fixed-point needed for casual play)

## Display Strategy

128×128 → centered on 240×320 with **integer 1× scaling** initially (128×128 centered).
Leaves 112px horizontal and 192px vertical border (filled with black frame: TEMPORARY).
Later: upgrade sprites to 15×15 or 16×16 to fill 240 wide (Phase 2, not this plan).

## File Structure

```
supren/crates/games/src/celeste/
├── mod.rs           # Public API: CelesteGame, re-exports
├── game.rs          # Core game state + update/draw (translated from celeste.c)
├── objects.rs       # Object types, init/update/draw per type
├── pico8.rs         # PICO-8 API trait + virtual framebuffer renderer
├── data.rs          # tilemap_data, tile_flags, gfx sprite sheet, font, palette
└── math.rs          # P8sin, P8cos, P8rnd, pico8_srand, pico8_random, helpers
```

## Phases

### Phase 1: Module skeleton + PICO-8 abstraction
- [x] Write this plan
- [x] Create `celeste/mod.rs` with `CelesteGame` struct (public API)
- [x] Create `celeste/pico8.rs` with `Pico8` trait:
  - Rendering: `spr`, `map`, `rectfill`, `circfill`, `line`, `print`, `pal`, `pal_reset`, `camera`
  - Data: `mget`, `fget`
  - Input: `btn`
  - Audio: `music`, `sfx` (stubs)
- [x] Create `celeste/math.rs`: `P8sin`, `P8cos`, `P8rnd`, `P8flr`, `P8max`, `P8min`, `P8abs`, `P8modulo`, `pico8_random`, `pico8_srand`, `sign`, `clamp`, `appr`, `maybe`
- [x] Add `pub mod celeste;` to `lib.rs`, add `Celeste` to `GameId`

### Phase 2: Data translation
- [x] Create `celeste/data.rs`:
  - `TILEMAP_DATA: &[u8; 8192]` — from tilemap.h via include_bytes!
  - `TILE_FLAGS: &[u8; 128]` — from tilemap.h via include_bytes!
  - `PALETTE_RGB565: [u16; 16]` — PICO-8 16-color palette mapped to RGB565
  - `PALETTE_RGB888: [(u8,u8,u8); 16]` — reference palette
  - `GFX_DATA: &[u8; 4096]` — sprite sheet from gfx.bmp (128×64, 4-bit packed)
  - `FONT_DATA: &[u8; 1360]` — font bitmap from font.bmp (128×85, 1-bit packed)
  - `gfx_pixel()`, `font_pixel()`, `mget()`, `fget()` accessor functions
- [x] Extract gfx.bmp → raw indexed bytes (PowerShell, rows flipped top-to-bottom)
- [x] Extract font.bmp → 1-bit bitmap (PowerShell, rows flipped top-to-bottom)
- [x] Extract tilemap + tile_flags → .bin files (PowerShell from tilemap.h)

### Phase 3: Game state + core logic
- [x] Create `celeste/game.rs`:
  - Types in mod.rs: `CelesteGame`, `Vec2`/`Vec2i`, `Hitbox`, `Cloud`, `Particle`, `Hair`, `Object`, `ObjType`
  - `CelesteGame::init()` → `Celeste_P8_init`
  - `CelesteGame::update()` → `Celeste_P8_update` (with loading jank simulation)
  - `CelesteGame::draw()` → `Celeste_P8_draw` (palette effects, clouds, terrain, particles)
  - Helper functions: `solid_at`, `ice_at`, `tile_flag_at`, `tile_at`, `spikes_at`
  - Object collision/movement: `obj_is_solid`, `obj_is_ice`, `obj_collide`, `obj_check`, `obj_move`, `obj_move_x`, `obj_move_y`
  - Room functions: `load_room`, `next_room`, `restart_room`
  - Object lifecycle: `init_object`, `destroy_object`, `kill_player`
  - DummyP8 for tile-only lookups in collision code

### Phase 4: Object implementations (port from celeste.c)
- [x] `PLAYER` — init, update (movement/physics/dash/jump), draw (hair + sprite)
- [x] `PLAYER_SPAWN` — init, update (jump-up/fall/land animation), draw
- [x] `SPRING` — init, update (bounce player, break)
- [x] `BALLOON` — init, update (float, collect), draw (string + balloon)
- [x] `SMOKE` — init, update (animate, destroy)
- [x] `PLATFORM` — init, update (move, carry player), draw (two sprites)
- [x] `FALL_FLOOR` — init, update (shake/hide/reset), draw
- [x] `FRUIT` — init, update (bob, collect)
- [x] `FLY_FRUIT` — init, update (fly away, collect), draw (wings)
- [x] `FAKE_WALL` — update (dash-through), draw (2×2 sprites)
- [x] `KEY` — update (animate, collect)
- [x] `CHEST` — init, update (open with key)
- [x] `LIFEUP` — init, update (timer), draw ("1000" text)
- [x] `MESSAGE` — draw (typewriter text)
- [x] `BIG_CHEST` — init, draw (cutscene with particles)
- [x] `ORB` — init, draw (collect, grant double dash)
- [x] `FLAG` — init, draw (end screen with stats)
- [x] `ROOM_TITLE` — init, draw (level name overlay)

### Phase 5: PICO-8 framebuffer renderer
- [x] Implement `Pico8Screen` in `celeste/renderer.rs`: 128×128 `u8` indexed framebuffer
- [x] Implement all Pico8 trait methods drawing into the framebuffer:
  - `rectfill` — rectangle fill with clipping
  - `circfill` — filled circle (optimized for r≤3 like SDL version)
  - `line` — Bresenham line drawing
  - `spr` — blit 8×8 sprite from GFX_DATA with palette swap, flip, transparency (color 0)
  - `map` — draw tile map region using mget + spr, with PICO-8 bitmask flag filtering
  - `print` — draw text from FONT_DATA, 4px advance per char
  - `pal` / `pal_reset` — palette swap table
  - `camera` — offset for all drawing
  - `btn`, `mget`, `fget` — input + data accessors
  - `music`, `sfx` — audio stubs (no-op)
- [x] Implement `render_to_rgb565()`: convert 128×128 indexed framebuffer → RGB565

### Phase 6: Audio stubs
- [x] Audio stubs implemented in `Pico8Screen` (no-op `music()` and `sfx()`)
- [x] Sound/music IDs documented for future DFPlayer implementation:
  - Music tracks: 0, 10, 20, 30, 40 (5 tracks)
  - SFX: 0–9, 13–16, 23, 35, 37, 38, 40, 50, 51, 54, 55 (23 sounds)

### Phase 7: UI integration
- [x] Create `supren-core/src/ui/pages/celeste.rs` — gameplay page
  - Blits 128×128 indexed framebuffer centered on 240×320 display (56px side, 96px top/bottom borders)
  - Row-by-row conversion to big-endian RGB565 via `ImageRawBE`
  - `update()` + `draw()` called every frame in the GamePlay update loop
- [x] Create `supren-core/src/ui/pages/celeste_menu.rs` — minimal start screen (START GAME / BACK)
- [x] Wire into `renderer.rs`:
  - `GameSession::Celeste(CelesteGame, Pico8Screen)` variant with `stamp()`-based render gating
  - `celeste_input()` — latches button state into `Pico8Screen` for the game to read
  - `ensure_session()` — creates and inits `CelesteGame` + `Pico8Screen`
  - All match arms updated: `is_over`, `visual_key`, `game_menu_items`, `handle_game_endings`, etc.
- [x] Wire into `games.rs` menu page — "Celeste" button added
- [x] Wire into `game_decor.rs` — no-op decoration for Celeste

### Phase 8: Input mapping
- [x] Map buttons (implemented in `celeste_input()` in renderer.rs):
  - D-pad left/right/up/down → PICO-8 buttons 0–3 (held state)
  - Center button / Up → jump (PICO-8 button 4)
  - Down / encoder detent → dash (PICO-8 button 5)
  - Center while paused → pause/resume (shared flow)

### Phase 9: Testing & validation
- [ ] Unit tests for math functions (P8sin, pico8_random, P8modulo)
- [ ] Unit tests for collision helpers (solid_at, spikes_at, tile_flag_at)
- [ ] Test room loading (verify object counts per room match original)
- [ ] Test player physics (gravity, dash, wall jump)
- [ ] Visual comparison: run both versions side-by-side, compare frame output
- [ ] All 30 rooms playable, all strawberries collectible
- [ ] Timer, death counter, end screen match original

## Key Design Decisions

1. **f32 math** — matches the default ccleste mode; sufficient for gameplay accuracy.
2. **No allocations** — all state is inline in `CelesteState`, matching the original.
3. **Indexed framebuffer** — draw to a 128×128 `u8` buffer, convert to RGB565 at blit time. This naturally handles palette swaps and matches the PICO-8 model.
4. **Line-by-line port** — preserve the original's quirks (loading jank simulation, object slot shifting on destroy, dummy player copy on death). These are intentional for accuracy.
5. **Object as a flat struct** — mirrors the C `OBJ` union. Wastes ~200 bytes per unused field per object, but with MAX_OBJECTS=30 that's only ~6 KB total. Fine for 520 KB RAM.
6. **30 fps tick** — the game runs update+draw once per frame at 30 fps, matching PICO-8.

## Memory Budget

| Item | Size |
|------|------|
| Framebuffer (128×128 u8) | 16,384 bytes |
| Tilemap data | 8,192 bytes |
| Tile flags | 128 bytes |
| GFX sprite sheet | 8,192 bytes |
| Font data | ~1,024 bytes |
| Game state (objects, particles, clouds, globals) | ~6,000 bytes |
| **Total** | **~40 KB** |

Well within the RP2350's 520 KB RAM.
