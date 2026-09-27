# Ardynia — Port Plan

A faithful 1:1 port of **Ardynia** (city41, https://github.com/city41/ardynia)
— a Zelda / Link's Awakening-style top-down action-adventure for the Arduboy —
into the `supren-games` Rust crate as `GameId::Ardynia`. Source cloned at
`FOSS-games-source/ardynia-master/ardynia-master/` in this repo's workspace
root (not committed — reference only).

Same philosophy as the [Arduventure](../arduventure/ARDUVENTURE_PORT_PLAN.md)
and [Celeste 2](../celeste2/CELESTE2_PORT_PLAN.md) ports: preserve formulas,
data, and state transitions exactly — including AVR integer-width quirks
(wraparound, implicit int-promotion-then-narrow) — rather than "fixing" them.
Screen-fitting and graphics polish are deferred until the game is functionally
complete.

---

## 1  Source Overview

~7,440 lines of C++, substantially bigger than any other port in this
codebase so far:

| Area                        | Purpose                                                          |
|------------------------------|-------------------------------------------------------------------|
| `entityTypes.h`              | 25 entity type IDs, room-clear-condition flags, byte-packing helpers |
| `entityTemplates.h`          | Packed per-type width/height/health/damage/duration + the `entityPointers[]` function-pointer table (25 × `update`/`onCollide`) |
| `entity.h`/`entity.cpp`      | Base `Entity` class: position/direction/collision/bounce, generic `update`/`onCollide` dispatch wrapper |
| `entities/*.{h,cpp}`         | 20 per-type behavior files (the other 5 IDs — Chest/Heart/Key/Teleporter/BossLock — have no bespoke `update`/`onCollide`) |
| `player.h`/`player.cpp`      | `Player : public Entity` — movement, sword/item use, chest pickup, damage |
| `game.h`/`game.cpp`          | Room/entity-array management, room-type puzzle logic, state machine |
| `tileRoom.h`/`tileRoom.cpp`  | RLE-compressed tile map storage + decompression, tile rendering decision logic |
| `overworldData.h`, `dungeonsData.h` | Verbatim room/entity/door/teleporter data (7×6 overworld, 5×8×8 dungeons) |
| `state.h`/`state.cpp`        | `GameState` (EEPROM save blob), room-triggered bitset, per-dungeon minimap bitset |
| `renderer.h`/`renderer.cpp`  | 1bpp `drawBitmap` with "plus mask" interlaced transparency, `Invert`/`Xor`/mirror draw modes, HUD, menu, toast |
| `strings.h`                  | Tiny custom font + canned UI strings |
| `sfx.h`                      | 8 Playtune scores — flash-backed playback and source gameplay cues |

---

## 2  Architecture Mapping (C++ → Rust) — decided, don't re-derive

- **Entity dispatch.** No `no_std` vtable-free equivalent worth fighting for
  the original's PROGMEM function-pointer table. Replaced with an
  `EntityKind` enum (25 variants, `entity.rs`) plus one free function per
  type (`entities::blob::update`, `entities::nemesis::on_collide`, etc.) —
  the actual match-based dispatch tying these together needs
  `detectEntityCollisions` (§9, Phase 6) to know the real calling
  convention first; see §7.
- **Entity templates.** `entityProperties[]` (nibble-packed AVR-flash-space
  trick) → a plain `const ENTITY_TEMPLATES: [EntityTemplate; 25]` array of
  *effective* (post-unpack) values — no packing needed once it's not
  PROGMEM-addressed. One exception preserved deliberately: `SUNKEN_BRIDGE`'s
  packed `widthAndHeight(0, 0)` genuinely underflows to 16×16 in the
  original's unpack step, verified in Python before committing to it.
- **Map data.** RLE nibble-compressed format copies verbatim as byte arrays
  (`OVERWORLD_MAP: [u8; 446]`, `DUNGEONS_MAP: [u8; 807]`); the decompressor
  (`TileRoom::loadRoom`) is ported line-for-line and cross-checked bit-exact
  against an independent Python reimplementation for 4 rooms. 3-level C++
  PROGMEM pointer-to-pointer-to-pointer entity/door-def tables collapse to
  plain 2D arrays of slices.
- **Save data.** Goes through this project's generic flash pipeline
  (`storage.rs`'s `PendingGameData`/`load_all_pending_game_data`/
  `write_pending_game_data`) instead of the original's raw `EEPROM.put` —
  not yet wired (Phase 8).
- **Rendering.** Owned 128×64 1bpp framebuffer (mirrors Arduboy's own
  `sBuffer`), blit to RGB565 via a new `ActiveGame::Ardynia` arm in
  `GamesHost::draw_raw`. New primitive work required that doesn't exist yet
  in this codebase: "plus mask" interlaced image+mask decode, and
  `Invert`/`Xor`/mirror draw modes (Arduventure's own `blit_to_rgb565` is
  plain-overwrite-with-mask only, no interlacing).
- **RNG.** No bespoke port RNG — reuses `crate::rng::XorShift64` +
  `crate::tetris::RandomGenerator` (already shared by Tetris/Snake/
  UncleWorm/2048) via a new `ardynia::rng::random_range(rng, min, max)`
  helper matching Arduino's `random(min, max)` semantics (min-inclusive,
  max-exclusive). `Game` owns the instance (`rng: XorShift64`); real seeding
  from uptime happens at session construction (Phase 6).
- **Self-managed game.** Like Arduventure/Celeste — owns its own
  title/game-over/save internally, no shared menu/scores/initials flow,
  `wants_game_over_flow = false`, no options page.
- **Audio.** Eight original Playtune scores run from flash through a two-channel
  square-wave player. All 17 source gameplay call sites plus detached-player
  damage dispatch emit cues. Title SFX toggle stops playback and mutes cues
  for the current session; leaving the game stops its audio. Hardware listening
  verification remains.
- **Input.** D-pad → arrows, A → sword, B → equipped item throw (confirmed
  against `player.cpp`'s actual button reads, matches `GameControls`'
  `a`/`b` fields).

## 3  Fidelity Rules

- Numeric data (map/tile/sprite arrays, entity stat tables, string/font
  tables) generated programmatically from the source `.h` files and
  byte-diffed, never hand-typed.
- AVR `int`/`int8_t`/`uint8_t` widths preserved exactly as `i16`/`i8`/`u8` —
  matters for wraparound-sensitive fields (`duration`, `health`, position
  deltas). Where C++ relies on implicit int-promotion-then-narrow (never
  trapping), the port either promotes to `i16` and casts back (`(x as i16 -
  y as i16) as i8`) or uses `wrapping_add`/`wrapping_sub`, to avoid Rust's
  checked-arithmetic debug-build panics on inputs the original handled
  silently.
- Every ported function carries a `// ardynia:<file>:<line> <fnName>`
  source-mapping comment.
- C++ UB / dispatch-table type mismatches in the original (e.g.
  `Lock::onCollide` declared with `Player&` instead of the `Entity&` its
  function-pointer typedef requires) are identified and documented, not
  replicated — Rust signatures take only the parameters the function body
  actually reads.
- Genuinely unreproducible bugs (see §8) are documented with their full
  derivation rather than silently "fixed" or silently guessed.

## 4  File Structure

```
crates/games/src/ardynia/
  mod.rs               — module declarations, top-level doc
  session.rs            — ArdyniaLive (GamesHost seam), render-gated
  rng.rs                  — Arduino-style random(min,max) on the shared XorShift64
  entity.rs                — Direction, MirrorMode, util::{clamp,is_off_screen},
                              EntityKind + ENTITY_TEMPLATES, Entity struct + methods
  entity_types.rs            — raw entity-type/room-type-flag byte constants, xy()/misc_and_entity_type()
  entities/
    mod.rs                    — one module per type, all 20 ported
    sword.rs common_enemy.rs chest.rs explosion.rs pot.rs secret_wall.rs
    torch.rs lock.rs trigger_door.rs switch.rs blob.rs bat.rs skeleton.rs
    spike.rs snake.rs boomerang.rs bomb.rs blob_mother.rs nemesis.rs
    projectile.rs
  dispatch.rs             — match-based update/onCollide dispatch + generic wrapper
  player.rs               — Player struct, new/reset/on_collide/receive_item_from_chest/update/useSword/bButtonAction
  game.rs                — Game (core data + state-machine fields), RoomType, ChestState
  map.rs                   — TileRoom, RLE decompression, tile-render decision logic, entity-def decode
  overworld_data.rs         — OVERWORLD_MAP + room/entity/teleporter data (verbatim)
  dungeons_data.rs            — DUNGEONS_MAP + room/entity/teleporter data (verbatim)
  sprites.rs                    — tile/sprite bitmap byte arrays (verbatim)
  strings.rs                      — font_tiles + canned UI string arrays (verbatim)
  state.rs                          — ArdyniaSaveData, room-triggered bitset, map-visited bitset
```

Not yet created: `renderer.rs` (Phase 7), `render.rs` (Phase 7).

## 5  Object/Entity Types

25 IDs total (`entity_types.rs`), 20 with bespoke `update`/`onCollide`
behavior (`entities/`), 5 without (Chest/Heart/Key/Teleporter/BossLock use
only their generic template + tile/room-state logic).

| # | Type | Update | OnCollide |
|---|------|--------|-----------|
| 0 | Sword | ✅ | — |
| 1 | Boomerang | ✅ | ✅ |
| 2 | Bomb | ✅ | — |
| 3 | Chest | ✅ | — (handled by `Player::on_collide`) |
| 4 | Heart | — | — (handled by `Player::on_collide`) |
| 5 | Key | — | — (handled by `Player::on_collide`) |
| 6 | Blob | ✅ | ✅ (`common_enemy`) |
| 7 | Bat | ✅ | ✅ |
| 8 | Skeleton | ✅ | ✅ (`common_enemy`) |
| 9 | Spike | ✅ | ✅ |
| 10 | Snake | ✅ | ✅ (`common_enemy`) |
| 11 | GiantBat | ✅ (`bat`) | ✅ (`bat`) |
| 12 | BlobMother | ✅ | ✅ (`common_enemy`) |
| 13 | Nemesis (boss) | ✅ | ✅ |
| 14 | Teleporter | — | — |
| 15 | Lock | — | ✅ |
| 16 | BossLock | — | ✅ (`lock`) |
| 17 | Projectile | ✅ | — |
| 18 | Explosion | ✅ | — |
| 19 | SecretWall | — | ✅ |
| 20 | TriggerDoor | ✅ | ✅ |
| 21 | Switch | — | ✅ |
| 22 | Pot | — | ✅ |
| 23 | SunkenBridge | — | — |
| 24 | Torch | ✅ | ✅ |

## 6  Design Decisions Made Along the Way

- `Entity.kind` stays a raw `u8` (`entity_types::EntityType`), not the
  `EntityKind` enum — the original's sentinel values (`UNSET`=255 for "slot
  free", `PLAYER`=254, `ITEM_DROP`=253) fall outside `EntityKind`'s 25
  variants, and free-slot-scanning (`spawnNewEntity` et al.) depends on
  that exact sentinel range. `EntityKind` is a separate typed lookup
  (`EntityKind::from_raw`) used only where the original indexes
  `entityProperties`/`entityPointers`.
- `Player` doesn't hold a `Game*` back-pointer (the original does) —
  idiomatic Rust passes `&mut Game`/indices into whichever method needs
  them instead.
- `Entity` keeps a per-instance `tiles: Option<&'static [u8]>` field
  (not template-derived) — `SecretWall`/`TriggerDoor` mutate it at runtime
  (nulling it out, switching vertical/horizontal art), which a
  template-only lookup can't represent.
- **The `Switch`/`Nemesis` aliasing pattern.** Most `on_collide`/`update`
  functions take plain `me: &mut Entity` (and `other`, `game`, etc.) as
  separate parameters — fine as long as `me` is a detached reference. Two
  cases needed something different because they must simultaneously
  mutate *and* rescan/reference the same backing array:
  - `switch::on_collide(game: &mut Game, me_index: usize, other_kind: EntityType)`
    — needs to rescan all of `game.entities[]` (`are_all_switches_triggered`)
    immediately after flipping its own slot, so its own mutation has to land
    in the same array the scan reads.
  - `nemesis::update`/`on_collide` take `mode: &mut NemesisMode` and
    `sword: &mut Entity` as fully detached parameters instead of
    `&mut Game` — `Game` owns both (`nemesis_mode`/`nemesis_sword` fields,
    the boss's file-scope `static` state in the original), but a `&mut
    Game` parameter here would alias against `me` once a real caller passes
    `&mut game.entities[i]` for the boss's own room slot; three disjoint
    field borrows from the caller's side don't.

  Every other `on_collide` currently takes `&mut Game`/`&Game` alongside a
  `me`/`other` — correct and unit-tested in isolation today, but **will
  need the same reconciliation once Phase 6's `detectEntityCollisions`
  provides real call sites** (see §7). Use these two as the template, not
  a one-off.

## 7  A Note on What "Phase 5 Complete" Does *Not* Include

The match-based dispatch that replaces `entityTemplates.h`'s
`entityPointers[]` table (`update_entity`/`on_collide` functions doing
`match EntityKind::from_raw(kind) { ... }`), plus the generic
`Entity::update`/`Entity::onCollide` wrapper behavior (stun-count gating,
death-poof (`deathCount`) triggering, the `ITEM_DROP` dice roll based on
`numAcquiredItems`) are **deliberately not built yet**. This was
investigated, not overlooked: `Game::detectEntityCollisions` (part of
Phase 6) is what actually determines which two entities — and from which
array, the room-shared `entities[MAX_ENTITIES]` or the player's own two
item slots (`player.entities[0]`/`[1]`, which hold Sword/Boomerang/Bomb/
Projectile and are never room-resident) — ever get passed to `onCollide`
together, in what order, and how results (respawns, item drops) get
applied. Building a generic dispatcher ahead of that would mean guessing at
a calling convention Phase 6 might contradict, and several functions
(anything taking `&mut Game` alongside a `me`/`other`) would need
rewriting anyway once real call sites exist — see §6's `Switch`/`Nemesis`
note for the two cases that already had to be resolved this way.

## 8  Known Unreproducible Bug (documented, not "fixed")

`Skeleton::update`'s `skeleton_vels` PROGMEM table is declared as
`int8_t[10]` but read with `pgm_read_word` (a **2-byte** read) at a
**1-byte** stride (`skeleton_vels + roll * 2`). Simulating this byte-for-
byte and letting the result narrow back into `int8_t vx`/`vy` (as this
port's fidelity rules would normally require) reproduces the *intended*
table values for every roll **except** `roll == 4`'s `vy`, which reads one
element past the 10-element array's end — undefined content dependent on
whatever the AVR linker happened to place next in flash. Not derivable
from source, and not reproducible on a different target (this Cortex-M33
build) even in principle. Ported as `0` — the value the non-buggy,
*intended* table would have produced there — and documented in
`entities/skeleton.rs`'s `SKELETON_VEL_TABLE` doc comment with the full
byte-level derivation.

## 9  Implementation Phases

### Phase 1: Skeleton ✅
- [x] `GameId::Ardynia` (10th variant), `COUNT`/`ALL`/`index`/`scores_meta`
- [x] Stub `ArdyniaLive` (back button → quit, does nothing else yet)
- [x] `GamesHost` wiring (`ActiveGame::Ardynia`, dispatch arms)
- [x] Games-list entry (`supren-core`'s `pages/games.rs`, `FocusState`)
- [x] Confirmed A→sword, B→item-throw input mapping against `player.cpp`

### Phase 2: Data Layer ✅
- [x] `strings.rs` — font tiles + canned UI strings, verbatim
- [x] `sprites.rs` — all tile/sprite bitmaps, verbatim, generated + byte-diffed
- [x] `entity_types.rs` — entity-type IDs, room-type flags, packing helpers
- [x] `overworld_data.rs` — 7×6 rooms, entity/door/teleporter data
- [x] `dungeons_data.rs` — 5×8×8 rooms, entity/door/teleporter data

### Phase 3: Core Structs ✅
- [x] `entity.rs` — Direction, MirrorMode, `util::{clamp, is_off_screen}`,
      `EntityKind` + `ENTITY_TEMPLATES`, `Entity` struct + self-contained
      methods (`move_to`, `stay_inside`, `overlaps`, `bounce_back`,
      `rotate_via_mirror`, `move_towards_other_entity`)
- [x] `player.rs` — `Player` struct, `new`/`reset` (rest deferred to Phase 5/6)
- [x] `state.rs` — `ArdyniaSaveData`, `is_triggered`/`set_triggered`

### Phase 4: Map Engine ✅
- [x] `map.rs` — `TileRoom`, RLE decompression (`load_room`, bit-exact vs.
      an independent Python reference decoder for 4 rooms)
- [x] Tile-render decision logic (`resolve_tile_render`, mirrored-tile
      lookup, blank-tile flower decoration)
- [x] Entity-def decoding (`decode_room_entities`)
- [x] `state.rs` extended — `has_visited_room`/`visit_room` (minimap)

### Phase 5: Entity Behaviors ✅
- [x] All 20 entity types (see §5's table)
- [x] `Player::on_collide`/`receive_item_from_chest` (needed —
      `Boomerang::onCollide` delegates pickups into `Player::on_collide`)
- [x] `game.rs` created — `Game`'s core *data* pulled forward from Phase 6
      (`entities[]`, `room_type`, `is_boss_room`, `TileRoom`,
      `rng`, `nemesis_mode`, `nemesis_sword`) plus the query/action methods
      entity behaviors need (`spawn_new_entity`, `remove_all_trigger_doors`,
      `emerge_all_bridges`, `are_all_switches_triggered`,
      `are_all_torches_lit`, `spawn_chest`, `load_entities_in_room`, ...)
- [x] `rng.rs` created — `random_range` on the shared `XorShift64`
- [x] 110 unit tests, `cargo xtask pre-commit` clean
- [x] Match-based dispatch + generic `update`/`onCollide` wrapper —
      completed in Phase 6 (see `dispatch.rs`)

### Phase 6: Game State Machine ✅
- [x] `dispatch.rs` — `update_game_entity`/`update_player_entity`
      (stun-count gating, death-poof, `ITEM_DROP` dice roll), copy-out/
      copy-back pattern for boomerang aliasing
- [x] `detect_entity_collisions` — player↔entity, player-entity↔entity,
      player↔tile collision; returns `bool` for teleport trigger;
      reconciled `bat`/`common_enemy`/`torch`/`secret_wall`/`lock`
      signatures using `Switch`/`Nemesis` as template (§6)
- [x] `Player::update` (d-pad from `raw`, A/B from `Pressed`, sword-attack
      blocks movement), `use_sword`, `b_button_action` (bomb consumption,
      RING→PROJECTILE mapping)
- [x] `session.rs` — full `SessionState` enum (Title/Play/Menu/
      RoomTransition/TeleportTransition/GameOver), push/pop state stack,
      `load_save`, `go_to_next_room`, `update_play` (boss delay, hold-A
      menu, entity dispatch loop, collision, off-screen→transition,
      death→GameOver, room-clear conditions), `update_room_transition`,
      `update_teleport_transition` (map swap, dungeon-index logic),
      `update_menu` (item selection → `b_button_entity_type`),
      `update_game_over`, `room_is_lit`
- [x] `game.rs` — `RoomType` gains `PartialOrd`/`Ord`; `load_entities_in_room`
      now sets `boss_delay_count = 100` for undefeated boss rooms and
      resets `nemesis_sword`
- [x] `state.rs` — `has_user_saved()` (checks room/map state bits)
- [x] 138 tests (126 base + 12 session), all passing

### Phase 7: Rendering — Complete ✓
- [x] `render.rs` — 128×64 monochrome `Framebuffer` (Arduboy page-addressed
      format), `fill_rect`/`draw_rect`/`draw_bitmap` (plus-mask/invert/xor/
      mirror modes — faithful port of `drawBitmap.cpp`), `draw_string`
      (custom font with upper/lower mask), `Renderer` wrapper with
      `translate_x`/`translate_y`, `blit_to_rgb565`, `fit_geometry`
      (2× scale, 256×128 output)
- [x] `session.rs` rendering methods: `draw()` top-level dispatcher,
      `render_entity` (damage flash, death poof, dungeon invert/xor),
      `render_player` (sprite table, walk animation, receive-item cutscene),
      `render_room` (tile grid via `resolve_tile_render`), `render_hud`
      (health hearts, B-item, keys, bombs, boss key), `draw_toast`,
      `render_minimap` (visited-room tracking), `render_play`, `render_title`,
      `render_game_over`, `render_menu` (equip screen + minimap),
      `render_room_transition` (scroll effect with dual-room drawing),
      `render_teleport_transition` (expanding/contracting black rectangle)
- [x] `game.rs` additions: `toast_count`, `toast_string` fields, `toast()`
      method
- [x] `GamesHost::draw_raw` — Ardynia arm with `fit_geometry`, letterbox
      borders, `blit_to_rgb565`
- [x] 12 render primitive tests, 150 ardynia tests total, 445 full suite

### Phase 8: Save/Flash Integration — Complete ✓
- [x] `ARDYNIA_SAVE_KEY` constant (`0x400E`) in `storage.rs`
- [x] `PendingGameData::ArdyniaSave(ArdyniaSaveData)` variant in `host.rs`
- [x] `ardynia` field in both `PersistedGames` structs (render / non-render)
- [x] `ArdyniaLive::new(&ArdyniaSaveData)` — loads persisted save from flash
- [x] `save_dirty` flag + snapshot comparison — marks dirty on death,
      delete-save, and any `set_current_room_triggered`/collision mutation
- [x] `take_pending_save()` drains dirty flag for flash write
- [x] `set_ardynia_save` / `take_pending_ardynia_save` host methods
- [x] Wired into `load_game_data` / `take_next_pending_game_data`
- [x] Wired into `load_all_pending_game_data` (array size 8→9) /
      `write_pending_game_data`
- [x] 4 new tests (death dirty, delete dirty, drain, persisted load),
      449 ardynia tests total, 449 full suite

### Phase 9: Polish Pass — Complete ✓
- [x] Full `cargo xtask pre-commit` (fmt + clippy + test + clean builds +
      licenses) — all passing
- [ ] Real on-device visual check — first raw-draw game with transparency/
      mirroring/invert draw modes, worth confirming visually before
      considering this done

---

## 10  Verification

Per phase: `cargo check`/`test -p supren-core -p supren-games`,
`cargo check -p supren --target thumbv8m.main-none-eabihf`, `cargo xtask
clippy` (both embedded feature sets). Full `cargo xtask pre-commit` at the
end of each major phase. Real on-device testing once Phase 7 lands.
