/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

# Cursed Flail Port Plan

Port PICO-8 **Cursed Flail** by Jusiv as `GameId::CursedFlail`.

## Source

- Logic: `FOSS-games-source/todo/cursed-flail-master/cursed_flail.p8`
- Cart image: `FOSS-games-source/todo/cursed-flail-master/cursed_flail.p8.png`
- Source is one Lua cart, about 1,160 lines.
- Game is an 8-room, single-screen platform/action game. Player moves and jumps while controlling a chained flail. Flail breaks blocks, toggles switches, kills enemies, and can kill player when stretched or left in hazards.
- Cart has no `cartdata`, `dget`, or `dset`. Save no progress or scores.

Use cart image as asset authority for sprite sheet, map, flags, and SFX/music data. Extract only data required by port. Keep extraction tooling outside firmware source unless later ports need same decoder.

## Fidelity target

Preserve source behavior:

- PICO-8 128×128 coordinate system and standard palette.
- Eight rooms from `room_data`, with room-local map coordinates and fixed spawn/flail coordinates.
- Mutable map tiles. Room reload restores original room tiles; advancing loads next room.
- Player movement, diagonal speed normalization, collision sampling, jump arc, pit death, flail tether distance, launch momentum, flail collision, block breaking, switch toggling, enemy bullets, boss path and four-hit defeat.
- 60 Hz-style frame progression. Source timers are frame counts; use fixed game ticks rather than wall-clock deltas.
- Intro, title chest, room transitions, death animation, screen shake, particles, credits, and ending restart flow.
- Audio calls remain no-ops through current game audio interface.

Do not add persistence, difficulty options, remappable controls, or new gameplay.

## Platform fit

Shared `pico8::Pico8Screen` already supports `spr`, `sspr`, `map`, `circfill`, `ovalfill`, `line`, `print`, `pal`, `camera`, `mget`, `fget`, input, and no-op audio.

Required Cursed Flail-specific support:

- Mutable map RAM for `mset` and room reset. Existing renderer map storage is read-only; keep mutable map state inside Cursed Flail.
- Runtime sprite flags from extracted cart data.
- PICO-8 `reload()` equivalent: copy room ROM map into mutable map when restarting current room.
- PICO-8 `rnd()` calls for shake, particles, and flail jitter using existing PICO-8 RNG helpers.

Do not change shared renderer until Cursed Flail proves another game needs same mutable-map behavior.

## Rust layout

```text
cursed_flail/
  CURSED_FLAIL_PORT_PLAN.md
  mod.rs          # CursedFlailLive, fixed tick, GamePlugin integration
  game.rs         # globals, room flow, player/flail update, transitions
  actors.rs       # particles, bullets, enemies, boss update/draw state
  collision.rs    # flag sampling, movement resolution, break/switch logic
  render.rs       # room, actors, chain, overlays, title/credits/transition
  screen.rs       # mutable map RAM and PICO-8 calls backed by shared renderer
  data.rs         # extracted gfx/map/flags/audio constants
  data/           # gfx.bin, map.bin, sprite_flags.bin as needed
```

Keep gameplay state separate from rendering state. Use explicit structs and `Option` only where Lua `nil` changes behavior. Avoid a generic actor framework; three actor collections match source directly: particles, overlay particles, enemies.

## Implementation phases

1. **Cart data**
   - Decode `cursed_flail.p8.png`.
   - Verify 8 KB gfx, 4 KB map, 256 sprite flags, and expected PICO-8 sections.
   - Add host-side extraction/self-test if decoding cannot be independently checked from existing tools.
   - Render raw sprite sheet and room map before porting gameplay.

2. **PICO-8 screen adapter**
   - Add mutable `MapRam` initialized from ROM.
   - Implement `mget`, `mset`, `fget`, `map`, room reset, and palette reset.
   - Test map mutation, flag reads, camera offsets, sprite flips, and `sspr`.

3. **Core game state**
   - Port `setup`, `load_room`, `next_room`, `respawn`, `check_move`, `collide`, and room flags.
   - Port player movement, jump, flail tether/launch state, pit checks, and room boundaries.
   - Add deterministic fixed-tick tests for jump, diagonal movement, collision stop, tether clamp, and room reload.

4. **Actors and interactions**
   - Port particle pools and update order.
   - Port bullets, enemies, boss path/invulnerability/hit count, and death checks.
   - Port breakable blocks, switches, animated tiles, and enemy-clear unlocks.
   - Test block mutation, switch debounce, enemy defeat, boss four-hit completion, and hazard deaths.

5. **Rendering and effects**
   - Port draw order exactly: map, shadows, particles, chain, flail, enemies, player, overlay particles, UI, title, transition, logo.
   - Port camera follow, shake, palette outlines, title chest overlay, credits, and radial transition mask.
   - Compare framebuffer dumps for initial room, flail pickup, enemy room, boss room, death, and ending.

6. **Framework integration**
   - Add module and `GameId::CursedFlail` entry in `games/src/lib.rs` and `host.rs`.
   - Add no-save `GamePlugin` implementation using existing self-managed game lifecycle.
   - Map arrows to movement and X/O to jump. Back/Start exits through existing game request path.
   - Add display name and menu registration.
   - Update game storage-size assertions only if macro-generated dispatch requires an explicit zero-size save entry.

7. **Validation**
   - `cargo xtask fmt`
   - `cargo test -p supren-games` or workspace equivalent.
   - `cargo xtask clippy`
   - `cargo xtask build-debug`
   - Host framebuffer smoke tests for every room and all title/transition states.
   - Device playtest: room boundaries, flail tether edge cases, switches, enemy clear, boss defeat, death/respawn, ending restart, and input latency.

## Main risks

- **Mutable map semantics:** room reload must restore tiles without losing static map data. Test current-room restart after breaking blocks and switch toggles.
- **Lua numeric behavior:** source uses fractional coordinates, `mid`, `atan2`, `rnd`, and integer division. Reuse PICO-8 math helpers; do not replace with Rust integer arithmetic without checking frame output.
- **Input edge behavior:** source uses held buttons for movement and `btn()` for pickup confirmation. Preserve held versus pressed semantics in `GameControls`.
- **Draw-state leakage:** `pal()` must reset after outline and chain rendering. Add a render test that checks following sprites retain normal colors.
- **Text encoding:** PICO-8 glyphs such as `❎` and `★` may not exist in shared font. Replace only unsupported glyphs with existing platform glyphs after visual check; preserve layout.
- **Cart image provenance:** do not trust `.p8` binary-looking sections if image and text export disagree. Verify extracted dimensions and map room contents before coding.

## Done definition

Port enters from games menu, displays title/credits, completes all eight rooms, supports original movement/flail/combat/puzzle rules, reaches ending, restarts after ending, passes host tests and clippy, builds for RP2350, and survives device playtest without renderer state leakage or map corruption.
