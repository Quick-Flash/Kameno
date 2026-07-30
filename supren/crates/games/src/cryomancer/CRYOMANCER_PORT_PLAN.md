# Cryomancer Port Plan

## Source

`FOSS-games-source/todo/cyromancer-master/cryomancer.p8` — Cryomancer by
Suezou. Cart contains code, map, sprite flags, SFX, and music. PNG companion is
`cryomancer.p8.png`.

Target: `supren/crates/games/src/cryomancer/` through shared PICO-8 renderer.

## Game model

Cryomancer is grid puzzle game. Player moves one 8×8 cell per action. X creates
or removes ice in facing cell. X against ice or stone kicks block one cell and
launches it until wall, hole, enemy, or boss floor. O undoes latest action.

31 levels use cart map data:

- Levels 1–10: map origin `(0, 0)` through `(91, 0)`.
- Levels 11–20: map origin `(0, 9)` through `(75, 10)`.
- Levels 21–31: map origin `(60, 21)` through `(1, 49)`.
- Level dimensions are in `leveldata` (`cryomancer.p8:19-49`).
- Level 10, 20, 30, and 31 are boss/event levels.

Persistent state is `dget`/`dset` slots 0–64:

- Slot 0: initialized flag. `_init()` clears slots 1–64 once.
- Slots 1–31: best action count per level; zero means incomplete.
- Slot 32: all 30 ice blocks achievement.
- Slot 33: long-shot achievement.
- Slot 34: 400-action achievement.
- Slot 35: off-screen ball achievement.
- Slot 36: all levels under 1600 total actions achievement.

## Rust state

`CryomancerSaveData` stores `[u16; 37]`: initialization flag, 31 best counts,
and five achievement flags. Use fixed tuple serde helper if postcard cannot
derive the array directly. `CryomancerGame` owns:

- `Pico8State` and current input bits.
- Current mode: title, select, playing, event, achievements.
- Current level, level unlock limit, frame/timer counters.
- Current level dimensions/origin and `[[u8; 14]; 14]` mutable tile grid.
- Initial tile grid for retry and undo snapshots.
- Player cell, facing, movement interpolation, action state.
- One moving object (ice/stone), up to five devil records, boss state.
- Undo stack capped at 800 entries. Each entry stores 14×14 tiles plus player
  state. Level dimensions cap actual storage; unused cells stay zero.

Do not model PICO-8 global map as mutable runtime memory. Copy level slice from
static cart map into fixed grid at level start. Convert sprite flag checks into
explicit tile predicates after data extraction.

## Phases

1. Extract cart map, GFX, and sprite flags into Rust constants. Add save type,
   level table, and host wiring with title placeholder.
2. Implement level load, tile predicates, player cell movement, action count,
   completion, retry, and save updates. Add host tests for all 31 level
   descriptors and unlock progression.
3. Implement ice generation/removal, block launch, enemy movement, collision,
   boss events, and 800-entry undo snapshots. Port source algorithms literally
   before cleanup.
4. Port title, select, achievements, event, and gameplay drawing through
   `Pico8Screen`. Use extracted cart GFX and map-derived tile rendering.
5. Wire persistent save through `PendingGameData`, firmware storage key, boot
   load, game list, and storage-size accounting. Run host tests, clippy, and
   size checks.

## First implementation slice

Add static level descriptors and `CryomancerSaveData`; implement `new_game`,
`has_save`, completion counting, and unlock calculation. This gives verified
state behavior before importing 128×128 cart assets or puzzle physics.
