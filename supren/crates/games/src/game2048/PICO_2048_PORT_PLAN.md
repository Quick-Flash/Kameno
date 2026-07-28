/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

# PICO-8 2048 Port Plan

Source: `FOSS-games-source/todo/2048-master/2048.p8` by Steven Traversi.
Assets: `2048.p8.png`.

Goal: replace current `Game2048` implementation with functionally and
visually faithful PICO-8 behavior. Keep `GameId::Game2048` and existing host
selection stable during port. Remove old implementation only after parity
checks pass.

## Source contract

- PICO-8 `_update60()` and `_draw()` run at 60 Hz.
- `_init()` calls `reset_game()`, sets PICO-8 initial button-repeat delay to
  255, builds four animated title tiles, loads `cartdata`, and registers
  music/SFX system menu items.
- Title accepts `btnp(❎)` and enters game.
- Game accepts one edge-triggered directional input per update. A changed move
  starts a `0.1` second animation and spawns one random `2` or `4`.
- During animation, a new direction first calls `do_end_turn()` before applying
  the next move.
- End turn adds merged tiles, removes merged source tiles, resets positions,
  creates ripples and floating score text, updates score/high score, checks
  highest-tile freeze, then checks game-over.
- Reaching a new highest tile freezes gameplay/effects for `0.4` seconds.
- Game-over waits for `btnp(❎)` and resets the board.
- Source stores high score, music setting, and SFX setting in cartdata slots
  `0`, `1`, and `2`.
- PICO-8 system menu entries are:
  - item 1: `sfx: on/off`
  - item 2: `music: on/off`
  Both callbacks toggle state, persist it, update label, and return `true` so
  the menu remains open.

## Function-by-function port map

| Source function | Port target | Required behavior |
|---|---|---|
| `_init` | live/session constructor | Reset state, seed RNG, load settings, initialize title objects. |
| `_update60` | fixed 60 Hz live tick | Dispatch title/game update exactly once per simulated frame. |
| `_draw` | PICO-8 renderer entry | Clear screen and draw only current state. |
| `update_game` | game tick | Frame counter, freeze timer, edge input, animation timer, game-over input, ripple/score updates. |
| `draw_game` | game draw | Freeze path, effects, shake, board, game-over overlay, score, camera reset. |
| `do_end_turn` | board turn finalizer | Preserve exact ordering of merge, score, effects, high score, freeze, and game-over checks. |
| `update_title` | title tick | Update title objects; `❎` edge enters play. |
| `draw_title` | title draw | Animated title tiles, blinking prompt, high score. |
| `draw_game_over` | game-over draw | Blinking restart prompt using source timing. |
| `reset_game` | board reset | Initial animation state, score, freeze state, flags, and two spawned tiles. |
| `game:clr` | board clear | Empty tile list. |
| `game:dest` | board query | Return all tiles sharing destination cell, including merging tiles. |
| `game:draw` | board draw | Background cells, new-tile scale animation, moving sprites, freeze blink path. |
| `game:empties` | board query | Empty cells determined from `dest`, not only settled positions. |
| `game:any_changed` | animation trigger | Compare every tile `loc` against `dest`. |
| `game:add_2_or_4` | spawn | Source distribution `2,2,2,4`; directional off-screen start location; `is_new=true`. |
| `game:reset_dest` | turn preparation | Copy each tile location into destination. |
| `game:reset_loc` | turn finalization | Copy destination into location. |
| `game:remove_is_new` | animation finalization | Clear new flags after turn. |
| `game:add_doubles` | merge creation | Add one doubled tile for every destination with more than one source tile. |
| `game:remove_merged` | merge cleanup | Remove marked source tiles and return them for score/ripple effects. |
| `game:no_moves_left` | game-over query | Full board with no horizontal/vertical empty or equal neighbor. |
| `game:rotate_90` | directional transform | Rotate both `loc` and `dest` with source's exact 1-based formula. |
| `game:merge_up` | move algorithm | `reset_dest`, `move_up`, `join_up`, `move_up` for each column. |
| `move_up` | movement pass | Use `dest` occupancy and source loop order exactly. |
| `join_up` | merge pass | Merge adjacent equal destinations once, mark both source tiles. |
| `tile:new` | tile constructor | Preserve value, location, destination, merged, and new fields. |
| `ripple:update/draw` | effect object | Preserve growth equation, deletion threshold, color, and draw geometry. |
| `score:update/draw` | effect object | Preserve 25-frame lifetime, y movement, color transitions, and text position. |
| `tween` | animation helper | Linear interpolation with clamped alpha. |
| `shake` | camera effect | Direction bias, random offset, decay, and reset threshold. |
| `title_tile` | title effect | Source sprite crop, destination, and `t()` phase offsets. |

## Architecture

1. Add `pico2048` as separate module. Do not modify old board logic to fit
   source animation semantics.
2. Reuse `crate::pico8::{Pico8, Pico8Screen, Pico8State}` and PICO-8 system
   font/palette.
3. Keep source state in host-testable plain structs. Use fixed arrays or
   `heapless::Vec`; no allocator or dependency.
4. Keep `GameId::Game2048` stable. Host variant changes only at cutover.
5. Replace current 240x320 2048 render path with a PICO-8 128x128 path at
   cutover. Do not retain two selectable 2048 pages.
6. Map PICO-8 cartdata slots to current persistent settings/high-score storage
   without changing unrelated games. Music/SFX state remains per 2048 session
   setting and calls existing audio hooks; if backend is unavailable, calls are
   no-op but state and timing remain intact.
7. Emulate PICO-8 system menu settings in the platform pause/settings overlay,
   since this firmware does not expose PICO-8's native system menu. Toggling
   must not close overlay, matching callback return `true`.

## Asset parity

- Extract sprite data from `2048.p8.png` using an offline checked-in extractor.
- Verify raw sprite pixels against source `sspr` regions:
  - title tiles: `sx=0,24,48,72`, `sy=32`, `24x24`;
  - board tiles: `24x24` regions at `sy=32,64,96` with source x values from
    `spr_map`;
  - sprite ids from `spr_map`: `67,70,73,76,128,131,134,137,140,192,195,198`.
- Verify renderer pixel packing before visual work. Test at least one sprite
  against independently decoded PNG pixels to catch horizontal nibble swaps.
- Preserve source coordinates: `tw=27`, `ofs=-16`, 128x128 canvas.

## Implementation phases

### Phase 1 — source/data lock

- Add this plan and source inventory.
- Add extractor/data tests for sprite dimensions, pixel range, and selected
  sprite regions.
- Define source RNG adapter and deterministic test seed path.

### Phase 2 — exact board model

- Implement tile list with `loc`, `dest`, `val`, `merged`, `is_new`.
- Port every board function in table above without simplifying into a settled
  integer matrix.
- Add tests for rotations, movement, chained merges, merge ordering, empty
  cells, spawn distribution, and no-move detection.

### Phase 3 — exact effects and timing

- Implement animation timer, freeze timer, ripples, floating scores, shake,
  title tile phase, and frame counter.
- Add tests for `0.1s` animation, `0.4s` freeze, 25-frame score lifetime,
  ripple deletion, and freeze draw path.

### Phase 4 — title/game/game-over lifecycle

- Implement `_update60` dispatch, title input, game input, game-over restart,
  score/high-score persistence, and settings persistence.
- Match PICO-8 edge semantics: held directional buttons do not repeat during
  normal gameplay because source sets repeat delay to 255.
- Add lifecycle tests for start, animation interruption, freeze, game-over,
  restart, and settings toggles.

### Phase 5 — renderer

- Port draw order exactly: frozen tile path; ripples; floating score text;
  shake; board; game-over; total score; camera reset.
- Port title blink from `flr(t()*10)%5` and title tile animation from `t()`.
- Render on 128x128 PICO-8 target and verify all source sprite crops.
- Add framebuffer/pixel tests for title, initial board, moving tile, merged
  tile, freeze blink, game-over prompt, and score text.

### Phase 6 — host cutover

- Add new live/session wiring behind existing `GameId::Game2048`.
- Preserve old score storage key or add explicit migration only if serialized
  shape requires it.
- Remove old `game2048` pages/render/theme only after parity suite and device
  playtest pass.
- Run full `cargo xtask pre-commit` before deleting legacy code.

## Exit criteria

- Every source function has a port or documented platform mapping.
- Deterministic board replay matches source board, score, tile list, and effect
  state after every input/frame.
- Pixel comparison passes for source reference frames.
- 60 Hz timing remains stable under display polling/catch-up.
- Title, gameplay, pause/system settings, game-over, restart, high score,
  music, and SFX behavior verified on device.
- Old 2048 implementation has no remaining route or selectable page.
