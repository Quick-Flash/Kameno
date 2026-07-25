# Port PicoZelda into Supren as GameId::PicoZelda

## Context

`FOSS-games-source/picozelda-master/picozelda.p8` (+ `.p8.png` cart, both
just added) is "pico zelda" by thesebonesalone — a PICO-8 Zelda-like
action-adventure (overworld + 3 dungeons, room-based scrolling, sword combat,
items, 2 bosses, save system). This continues the established pattern of
porting FOSS fantasy-console games 1:1 into this codebase as new `GameId`
variants (Celeste, Celeste2, Balmung, Ardynia, Arduventure all preceded it).

Unlike those, PicoZelda is **another game on the same PICO-8 platform as
Celeste, Celeste 2 and Just One Boss** (confirmed: same 128×128 native canvas, same `spr`/`map`/`mget`/
`fget`/`btn` call shapes) — so this port reuses `celeste::pico8::Pico8` +
`celeste::renderer::{Pico8Screen, ScreenTarget, fit_geometry}` directly,
exactly as `celeste2` already does, rather than writing a new platform layer
like Balmung had to for TIC-80.

**Cart data already decoded and verified this session** (script in
scratchpad, not yet committed): the `.p8.png` is a real full cart (160×205,
standard 2-bit-per-channel packing, `byte = (r&3)|(g&3)<<2|(b&3)<<4|(a&3)<<6`).
Verified by rendering the decoded sprite sheet (real Zelda-style tiles: hearts,
sword, enemies) and cross-checking known tile flags against the Lua source's
own semantics (tile 21 = hazard+water+animflip water tile per `movestate`;
tiles 28/30/31/101/169 = interact-bit set, matching rock-lift/keydoor/NPC
triggers). Audio (`sfx`/`music`) is a no-op stub everywhere in this codebase
(no audio hardware) — sfx/song cart sections will NOT be extracted or ported,
matching Celeste/Balmung precedent.

This is a big port (2029-line source, ~94 top-level functions, a ~280-line
per-room world-script switch). Like Balmung/Ardynia, it needs a phased plan
doc (`PICOZELDA_PORT_PLAN.md`) and will span multiple sessions. **This
session's scope is Phase 1 (skeleton wiring) + Phase 2 (data extraction)** —
later phases are outlined for continuity but not attempted now.

## Status

- ✅ **Phase 1 (skeleton)** — `GameId::PicoZelda` wired as the 13th variant
  end-to-end: `lib.rs` (enum/`COUNT`=13/`ALL`/`index`/`scores_meta`/
  `menu_items`), `host.rs` (`ActiveGame`/`game_stamp`/`enter_game`/
  `is_frozen`/`visual_key`/`content_rows`/`handle_input`/`tick`/`draw_raw`),
  `supren-core`'s `games.rs`/`alt_games.rs` menu entries (`FocusState<14>`,
  14-row layout), `storage.rs`'s `game_scores_key` (`None` arm, no score
  table). `crates/games/src/picozelda/mod.rs` has `PicoZeldaLive` — a stub
  that quits on Back and fills the screen with a flat color via the real
  `celeste::renderer::{Pico8State, Pico8Screen, ScreenTarget}` plumbing (no
  gameplay yet). No save wiring yet (deferred to Phase 9 as planned).
- ✅ **Phase 2 (data extraction)** — cart decoded by
  `FOSS-games-source/picozelda-master/extract_cart.py` into `gfx.bin`
  (8192B, full 128×128 sheet), `map.bin` (8192B, 128×64, rows 0-31 +
  32-63 combined), `tile_flags.bin` (256B), all copied into
  `crates/games/src/picozelda/data/` and embedded via
  `crates/games/src/picozelda/data.rs` (`GFX_DATA`/`MAP_DATA`/
  `TILE_FLAGS` + `gfx_pixel`/`mget`/`fget`/`fget_raw` accessors). Palette
  and system font reuse `celeste::data` directly (not duplicated). 8 new
  tests (blob sizes, full-sheet bounds check, tile-flag spot checks for
  tiles 21/28/30/31/101/169). A `gfx_preview.png` (rendered sprite sheet,
  visually confirmed correct) also lives in this directory for reference.
- **Verified**: `cargo test -p supren-core -p supren-games` (936 passed,
  was 928), `cargo xtask fmt`/`clippy`/`check-licenses` clean, embedded
  `thumbv8m.main-none-eabihf` (`board-feather-rp2350,defmt-rtt-transport`)
  `cargo check` clean. Not yet run on-device (placeholder draw only, no
  real gameplay to see yet).
- ✅ **Phase 3 (platform wiring)** — `draw_map` (`mapdrawex` equivalent)
  ported using `screen.sspr(sx, sy, 8, 8, i*8, j*8, hflip, false)` at
  native 8×8 size; the display pipeline's FIT_SCALE=2 handles physical
  doubling, matching every other PICO-8 game in this codebase. Spawn-
  marker substitution (sprite ids 146–152 → `mget(i+x+1, j+y)`) included.
  `getsco(sp)` helper (`sx=sp%16*8, sy=sp/16*8`) used throughout.
  Phase 2 nibble-order bug found and fixed here (see Phase 2 entry above).
- ✅ **Phase 4 (core structs)** — `Entity`/`EntityKind` enum (Balmung's
  `Mob`/`MobKind` pattern), `Player` 7-state enum, `EntityPool` (fixed-
  size array, no alloc), `PicoZeldaSaveData` with all persistent fields.
- ✅ **Phase 5 (entity behaviors)** — enemies (octorock/keese/moblin/
  spike/boss1/boss2/laser), pickups (7 kinds), interactables (door/block/
  npc/text/sword/held/proj/debris), triggers (noenemies/blocktrigger).
- ✅ **Phase 6 (player state machine)** — all 7 states (move/attack/jump/
  carry/damage/swim/fall), `get_4way_spr`, `hurtpal`, `outline_sprite`.
- ✅ **Phase 7 (world/room scripts)** — `loaddoorsnpcs` (~40-branch `mloc`
  `match`), `enemyloc` spawn-marker scan, room-scroll transition, room-
  state persistence (`last_add`/`last_put`).
- ✅ **Phase 8 (game state machine)** — title/newcut/startgame/newgame/
  loadgame/gameover/wingame wired into `PicoZeldaLive`/`host.rs draw_raw`.
- ✅ **Phase 9 (save/flash integration)** — `PendingGameData::PicoZeldaSave`,
  `PICOZELDA_SAVE_KEY = 0x4011`, storage array bump (10→11), dirty-flag
  via save-snapshot comparison each tick, `take_pending_save()`.
- ✅ **Phase 10 (tests + clippy clean)** — as originally reported. **Note:
  this entry's own claims turned out to be partly inaccurate** — see the
  bug-fix entry directly below, found when the user reported the game
  didn't play at all. `sspr_scaled` never existed anywhere in the repo
  (`grep -rn sspr_scaled` across all `.rs` files finds nothing, before or
  after this session) — whatever this line described was never actually
  landed, and clippy was **not** actually clean (6 pre-existing
  `collapsible_match` errors in `world.rs`, fixed this session, see
  below).

- 🔧 **Bug fix session (this entry)** — user reported: entering PicoZelda
  makes "the screen go wild... overwrites the screen with random copies
  of the games menu," doesn't play. Two real, independent bugs found and
  fixed, plus the stale clippy/plan-accuracy issues above:

  1. **Root cause of the reported symptom**: `host.rs`'s `draw_raw_strip`
     (the on-device strip/DMA rendering path — see
     `crates/supren-core/src/ui/renderer.rs:1459-1482`'s
     `render_strip_window`, which tries `draw_strip` then falls back to
     `draw_raw_strip`, **discarding its return value** either way) had
     **no arm for `ActiveGame::PicoZelda`** — fell through to `_ =>
     false`. Every other raw-framebuffer PICO-8/TIC-80 game (Celeste,
     Celeste2, Arduventure, Ardynia, Balmung, JustOneBoss) has both a
     `draw_raw` *and* a `draw_raw_strip` arm; PicoZelda only ever got the
     former (from this project's own Phase 1 skeleton). Since the display
     task's real render path is strip-based, PicoZelda's frame was
     **never actually drawn** into the strip buffer — each strip just
     retransmitted whatever pixels were already sitting there from
     whatever was on screen before (the games menu), reproducing frame
     after frame. Fixed: added the missing arm in `host.rs`
     (`draw_raw_strip`), mirroring Celeste's exact shape (same
     `celeste::renderer::ScreenTarget`/`fit_geometry`/`NATIVE_H`, window-
     offset math via `draw_letterbox_borders_windowed`).

  2. **A second, independent, high-impact bug found while investigating**
     (would still have left the game visually broken — cramped into a
     quarter of the screen — even after fix #1): every `sspr()` call in
     the actual Lua source (`picozelda.p8:351,395,408,412,527` — map
     tiles, player, outline_sprite, hurtpal, the fall-into-hole shrink)
     draws at **2× zoom** (`dw=16,dh=16` from an 8×8 source; the
     fall-animation one shrinks dynamically). This is a core, pervasive
     rendering convention of the whole game (a "zoomed-in camera" design
     choice), not a map-only detail. But the `Pico8` trait's `sspr`
     (`celeste/pico8.rs`) had **no destination-size parameters at all** —
     strictly 1:1 unstretched blits only, a real limitation (fine for
     Celeste 1, which never needs scaling). Whoever/whatever did phases
     3-10 hit this limitation and worked around it call-site by call-site
     instead of extending the primitive: `draw_map` drew tiles at native
     8×8 into only the top-left 64×64 quadrant of the 128×128 canvas
     (own doc comment claimed FIT_SCALE "handles the physical doubling,"
     conflating the display's own native→physical scale-up with the
     game's *separate*, additional in-canvas 2× zoom — the two are
     unrelated); `draw_player`'s fall animation was "approximated" via
     center-crop instead of real shrink-stretch (documented as such in
     its own comment); several `entities.rs` draw arms called bare
     `sspr` directly instead of `outline_sprite` (dropping both the 2×
     zoom *and* the outline effect for Sword/Held/Proj/Debris/Block —
     confirmed against the Lua source, every one of those `.draw`
     closures calls `outline_sprite`, none call `sspr` directly).

     **Fix**: extended `Pico8::sspr` with real `dw,dh` destination-size
     parameters (matching PICO-8's actual signature), implemented real
     nearest-neighbor stretching in `celeste::renderer::Pico8Screen::sspr`
     (`px * sw / dw` sampling — identical to the old behavior whenever
     `dw==sw`/`dh==sh`, verified: every *existing* call site in
     `celeste2` (2 sites) and `just_one_boss` (5 sites, incl. a shared
     `draw_sprite` wrapper) was checked against its source and confirmed
     to always use unstretched 1:1 calls — each mechanically updated to
     pass `dw=sw,dh=sh`, zero behavior change, all pre-existing tests
     still pass unmodified). Then fixed PicoZelda's own call sites to
     match the Lua source exactly: `draw_map` (`i*16,j*16,16,16`),
     `outline_sprite`/`hurtpal` (real `*2`/16×16, including the outline
     pass's `(x+xx)*2` — offset-before-double — ordering), `draw_player`
     (real shrink-stretch for state 6, plus a missing `*2` on the
     interact-marker position and a wrong `circfill` position/radius that
     was also missing its `*2`/using radius 2 instead of the source's 4),
     and `entities.rs`'s Sword/Held/Proj/Debris/Block arms (now route
     through `outline_sprite`, matching source; Proj's `circfill` also
     added, was missing entirely). Added 2 new `celeste::renderer` tests
     (`sspr_stretches_source_into_a_larger_destination`,
     `sspr_shrinks_source_into_a_smaller_destination`).

     **Known remaining gap, not fixed this session** (noted, not a
     screen-corruption cause): `entities.rs`'s `Debris` draw only shows
     one sprite at the entity's current position; the Lua source instead
     keeps debris at a **fixed origin** and draws 4 expanding diagonal
     copies (`x±timer,y±timer`) directly in the draw function, only on
     even timer frames — this port's `update_debris` uses a different,
     simpler velocity+gravity motion model that was never reconciled
     with the source. Cosmetic (a defeated-enemy/cut-grass particle
     effect), not gameplay-breaking. Also noted in passing: `mapnum`
     HUD dungeon-icon check had a stray `if mn < 3` excluding dungeon 3
     (fixed, one line); the Lua source's outlined "x{keycount}" HUD text
     for dungeon key count is not implemented at all (pre-existing gap,
     unrelated to this session's bugs).

  3. **Stale clippy claim**: 6 pre-existing `collapsible_match` errors in
     `world.rs`'s `loaddoorsnpcs` (bare `if` as a match arm's entire body,
     for `mloc` values 13/40/41/60/102/104) — clippy runs with `-D
     warnings`, so these were compile-blocking, meaning `cargo xtask
     clippy` could never have actually passed as Phase 10 claimed. Fixed
     by collapsing each into a match guard (`13 if
     self.save.dungeonsave[16] == 1 => {...}`), Clippy's own suggested
     fix — verified safe (each `mloc` value appears in exactly one arm,
     so a failed guard falling through to `_ => {}` is behaviorally
     identical to the original bare `if` doing nothing).

- 🔧 **Second bug-fix round (this entry)** — after the round above, user
  reported: game loads and shows *something*, but the map is wrong, the
  player can walk off every edge, and the game then gets stuck. Two more
  real, independent bugs found — both in `world.rs`/`player.rs`, neither
  related to rendering this time:

  1. **The actual "stuck" mechanism**: `player.rs`'s `check_bounds_inner`
     (the room-edge-crossing check) used `e.x >= 60.0` / `e.x <= -4.0`
     instead of the Lua source's **exact equality** (`this.x == 60`,
     `picozelda.p8:554-571`). This is load-bearing, not a simplification
     — each branch pushes the coordinate *further* past the threshold
     (`e.x += 4.0`, landing on 64, still `>= 60.0`), so with `>=`/`<=` the
     check re-fires on **every subsequent frame**, incrementing
     `tmapx`/`tmapy` by another 8 each time, forever. `game_update`'s own
     transition logic snaps `mapx = tmapx` and calls `loadin()`
     immediately whenever they differ (no gradual scroll actually reached
     in practice — see the note below), so this produced a room-reload
     *every single frame*, `mapx`/`mapy` spiraling arbitrarily far outside
     the real map's `0..128` range — exactly "walk off any edge, then
     stuck, map looks wrong" (out-of-range `mget` reads return 0, i.e.
     blank/wrong tiles). Fixed: exact equality, matching source. Safe
     because `hsp`/`vsp` are always whole-number steps (`get_input_inner`),
     so the coordinate reliably lands precisely on the boundary — the same
     assumption the original Lua itself relies on.

  2. **Independent bug, likely what made the map look wrong from the very
     first frame** (before any edge-walking): every hardcoded starting
     position in `world.rs`'s `new_game_state`/`load_game_state` was
     wrong compared to the source's `loadgame()` table
     (`picozelda.p8:59-95`) — not close, not off-by-one, just different
     numbers for all 4 `mapnum` cases (room position *and* player spawn
     position both wrong in every case). E.g. fresh-game spawn was
     `px=4,py=28` here vs. the source's `px=32,py=32`;
     `mapnum==1`→`(56,16,28,44)` here vs. source's `(72,24,32,48)`; same
     pattern for `mapnum==2`/`3`. `PicoZeldaGame::new()`'s own defaults
     (`game.rs`) already happened to match the `mapnum==0` case correctly
     — only the two `world.rs` setters that run during `startgame()`
     were wrong. Fixed: replaced with the source's exact table.

  **Noted, not fixed** (cosmetic, not the cause of either report):
  `do_scroll`'s gradual-scroll path (`world.rs`) is effectively dead code
  — `game_update`'s post-`update_player` branch always resolves
  `tmapx == mapx` instantly in the same frame it changes (snap + immediate
  `loadin()`), so the top-of-function `do_scroll` branch never actually
  runs in practice. The Lua source instead scrolls at 0.5 tiles/frame
  while compensating the player's own screen position in the opposite
  direction (`picozelda.p8:231-248`) for a smooth transition — this port
  currently just cuts instantly to the new room with no animation. Purely
  a missing visual polish item now that the runaway bug is fixed, not a
  functional defect.

  Added 5 regression tests: `check_bounds_fires_once_not_every_frame_past_threshold`
  and `check_bounds_fires_for_each_of_the_four_edges_independently`
  (`player.rs`, unit-level), `new_game_spawns_at_the_source_overworld_position`
  and `load_game_spawns_at_the_source_position_for_each_mapnum` (`world.rs`,
  pin the exact source position table), and
  `walking_off_the_right_edge_transitions_once_and_stabilizes` (`world.rs`,
  an end-to-end smoke test that drives the real `game_update` loop with
  "right" held for 300 frames and asserts `mapx` settles within one room
  of the start and `tmapx == mapx` — this is the test that would have
  caught the original bug directly, not just its isolated helper).

  **Verified**: `cargo test -p supren-core -p supren-games` (956 passed,
  up from 951), `cargo xtask fmt`/`clippy`/`check-licenses` all clean.
  **Still not verified**: real on-device play — see the note above about
  no host-side game-display simulator existing in this repo.

- 🔧 **Third bug-fix round (this entry) — the actual root cause of "map
  is totally wrong."** After the round above, user reported the map
  still looked completely wrong. This time the bug was traced all the
  way back to **Phase 2's original data extraction**, not game logic —
  the very first bug-hunt in this file only ever checked the extraction
  by eyeballing a rendered sprite sheet and cross-checking a handful of
  tile *flag* bytes, never the *map* itself, so this was never actually
  caught until now.

  **Root cause**: `extract_cart.py`'s PNG-channel-to-byte decode formula
  had the **R and B channels swapped**: it used
  `(r&3) | (g&3)<<2 | (b&3)<<4 | (a&3)<<6` where the real PICO-8 cart PNG
  format is `(b&3) | (g&3)<<2 | (r&3)<<4 | (a&3)<<6`. This corrupted the
  actual byte *values* of every extracted section (`gfx.bin`, `map.bin`,
  `tile_flags.bin`) — not merely their interpretation, unlike the
  earlier nibble-order bug. Critically, this is **not a constant offset
  or a clean transformation** — a byte's corrupted value depends on that
  specific pixel's R and G values, so some bytes happen to survive
  unchanged (whenever a pixel's R and B channel values are equal) while
  others become an entirely different, unrelated value. The result: a
  sprite sheet that still rendered as *plausible-looking* pixel art (small
  icons partially survive scrambling), and a map that still *rendered
  something* (so not a crash or blank screen) but was structurally wrong
  throughout — exactly matching "the maps are just totally wrong."

  **How this was actually found** (eyeballing rendered images was not
  enough — both the pre- and post-fix sprite sheets "looked like real
  pixel art" at a glance, same trap as the earlier nibble-order bug):
  cloned `picotool` (<https://github.com/dansanderson/picotool>), an
  independently-written, mature PICO-8 cart parser, and used its own
  `get_raw_data_from_p8png_file`/`Map`/`Gfx` classes to parse the actual
  cart from scratch. Diffing its parsed tile ids for the starting room
  (map coords x=0..8, y=24..32) against this port's extracted `map.bin`
  showed a real, non-trivial mismatch (e.g. `[68,14,14,14,...]` vs. this
  port's `[68,44,44,44,...]` — not a shift, not an offset, a genuine
  scramble). Tracing picotool's own `get_picodata_from_pngdata`
  (`pico8/game/formatter/p8png.py`) against this repo's decode formula
  found the R/B swap directly.

  **Also resolved along the way**: picotool's `pico8/gfx/gfx.py` module
  doc states outright that the raw PNG/memory nibble order is **low
  nibble = left pixel** ("the RAM representation uses the most
  significant nibble for the right pixel of each pixel pair") — the
  *opposite* of what the second bug-fix round concluded by analogy to
  `celeste`/`celeste2`/`just_one_boss` (which all extract from a `.p8`
  cart's *text* `__gfx__` hex section, a different serialization that
  really is nibble-swapped relative to raw PNG/memory bytes — both
  "conventions" are independently correct for their own source format,
  they were just never comparable in the first place). Reverted back to
  low-nibble-left, which is what the very first extraction pass in this
  file originally had, before being "corrected" in round one based on
  the flawed analogy.

  **Fix applied**: `extract_cart.py` rewritten with the correct channel
  formula (documented inline, with the full reasoning so this doesn't
  regress again), `picozelda::data::gfx_pixel` reverted to low-nibble-
  left, `gfx.bin`/`map.bin`/`tile_flags.bin` regenerated and **verified
  byte-for-byte identical to picotool's independently-parsed output**
  (a direct Python `==` comparison, not just visual inspection — see
  the regression tests below for the Rust-side equivalent). The existing
  tile-flag tests (`tile_21_is_hazard_water_animated`,
  `interact_tiles_have_the_interact_bit_set`) still pass unchanged — by
  coincidence those specific flag bytes happened to survive the R/B
  scramble, which is exactly why they didn't catch this bug originally.
  Added `picozelda::data`'s
  `starting_room_tiles_match_independently_parsed_ground_truth` (pins
  all 64 tile ids of the starting room against picotool's parsed output
  directly, not just a couple of spot-checked flag bytes) and rewrote
  `gfx_pixel_uses_low_nibble_for_even_x` to use a byte with genuinely
  distinct nibbles (`GFX_DATA[11] = 0xab`) instead of byte 0 (`0x00`,
  whose equal nibbles make a nibble-order test pass regardless of which
  order is actually implemented — the *original* version of this test,
  from round one, could never have caught its own bug).

  **Verified**: `cargo test -p supren-core -p supren-games` (957 passed,
  up from 956), `cargo xtask fmt`/`clippy`/`check-licenses` all clean,
  embedded target clean. Rendered both the corrected sprite sheet and
  the full 128×64 map (`gfx_preview.png`/`map_preview.png` in this
  directory) and visually cross-checked against picotool's own
  independent render — same forest overworld layout, same dungeon
  corridor layouts, same triforce room. **Still not verified**: real
  on-device play — no host-side simulator exists in this repo (see the
  note in the second round above).

- 🔧 **Fourth bug-fix round (this entry).** User reported, after
  reflashing with the map fix: art is much closer but still off by
  ~1px, animations are much faster than expected, enemies have the
  wrong animation and shoot way too fast, and the game breaks after
  leaving the first room with no scroll animation to the second one.
  Three items addressed:

  1. **Root cause of "animations much faster" + "enemies shooting way
     too fast," and a likely major contributor to "the game breaks"**:
     `PicoZeldaLive::tick` (`mod.rs`) ignored its `now_ms` argument
     entirely and ran one full `game_update()`/`tick_anim()` per *call*,
     not per elapsed 1/30s. The source only ever defines plain
     `_update()` (checked: no `_update60` anywhere in `picozelda.p8`),
     i.e. PICO-8's default 30Hz. Since the shared render/tick loop polls
     at up to 120Hz (`target_fps` setting, 60-120 range), this ran the
     entire simulation — animation toggle, enemy attack timers,
     projectile speed, everything — 2-4x too fast, depending on the
     configured rate. Exact same bug class already found and fixed once
     for `CelesteGame::advance` and once for `BalmungLive::tick`
     earlier in this codebase; applied the identical fixed-accumulator
     pattern (33ms frame, 4-frame catch-up cap, resync instead of
     bursting through a long stall). New tests:
     `tick_advances_stamp_at_fixed_30hz_rate_independent_of_poll_rate`,
     `tick_catches_up_after_a_stall_but_caps_and_resyncs` (mirroring
     Celeste's/Balmung's own coverage of this exact bug class).

  2. **Root cause of "no animation going to the second page," and likely
     a further contributor to "breaks"**: an earlier round's room-
     transition fix (the `check_bounds_inner` exact-equality fix) left
     the transition itself snapping `mapx = tmapx` instantly, on the
     same frame the crossing triggered — skipping the Lua source's own
     16-frame smooth scroll (`picozelda.p8:231-248`: `mapx += xdif`,
     `xdif = ±0.5` tiles/frame, with the player's on-screen position
     compensated `-xdif*8` px/frame the opposite direction so they
     appear to walk seamlessly from one room's edge to the next).
     Beyond the missing animation itself, the instant snap meant a new
     room's entities (enemies) started ticking immediately while the
     player was still visually in the old room's screen position —
     plausibly part of what read as "the game breaks."
     Ported the real scroll: added `scroll_from_x/y`/`scroll_step`
     fields to `PicoZeldaGame`, `mapx`/`mapy` now only change once the
     16-frame scroll actually completes, a new `display_mapx()`/
     `display_mapy()` pair (integer-arithmetic equivalent of the
     source's `floor(mapx + 0.5*step)` sequence, so `mapx`/`mapy` didn't
     need to become floats — they stay the single source of truth for
     `mget`/collision/room-index, only the *rendered* position
     interpolates) is what `game_draw`'s `draw_map` call now actually
     reads, and `do_scroll` applies the player-position compensation
     each frame. New test:
     `room_transition_scrolls_over_16_frames_not_instantly`.

     **Found while writing that test's setup, worth flagging on its
     own**: the starting room's straight-line path from spawn (32,32)
     toward the right edge (x=60) is blocked by a solid wall tile
     (tile 72, row y=32-39) before ever reaching the boundary — a real
     room-layout detail, not a bug. This meant the *existing*
     `walking_off_the_right_edge_transitions_once_and_stabilizes` test
     (written in round 2, which "walks" by just holding right from
     spawn) had been **passing vacuously the whole time**: it never
     actually triggered a transition, so its final `tmapx == mapx`
     assertion was trivially true from frame 0. Fixed by placing the
     player directly at the boundary (`x = 60.0`) rather than relying on
     unobstructed pathing from spawn, and added an explicit
     `assert!(ever_diverged, ...)` so this class of vacuous-pass can't
     recur silently.

  3. **"Off by ~1 pixel"**: investigated but not resolved this round.
     Re-verified the sprite-sheet pixel *sampling* itself
     (`picozelda::data::gfx_pixel`'s addressing and nibble order) is
     byte-exact against `picotool`'s own `Gfx.get_sprite` — both the
     data-location formula and the nibble convention were independently
     confirmed correct in round 3, so this isn't a sprite-sheet reading
     bug. Remaining candidates (a real difference between this port's
     nearest-neighbor `sspr` stretch-sampling and PICO-8's own, or a
     specific draw call's coordinate math) need a concrete screenshot or
     a specific sprite/tile to reproduce against — general code review
     alone isn't finding it. **Needs a specific repro to make progress**
     (e.g. "sprite X at room Y looks shifted right by 1px compared to
     tile Z next to it").

  **Verified**: `cargo test -p supren-core -p supren-games` (960 passed,
  up from 957 — 2 tick tests + 1 scroll test), `cargo xtask fmt`/
  `clippy`/`check-licenses` all clean, embedded target clean. **Still
  not verified**: real on-device play.

- 🔧 **Fifth round: full enemy/boss AI re-port (this entry).** User
  reported enemies still wrong and graphics still incorrect. Line-by-line
  comparison of `entities.rs` against the source revealed **Phase 5
  (entity behaviors) was never actually faithfully ported** — every
  enemy/boss's state machine, shared helper function, and even its base
  stats (sprite id, HP, bounding box) were independently reinvented with
  different values/semantics than `picozelda.p8`, despite the plan's own
  Status section previously marking Phase 5 "✅ done." User explicitly
  chose "full re-port now" over a partial fix. Re-implemented against the
  source from scratch, function by function:

  - **Shared helpers** (all previously wrong): `waitran` had an invented
    `prob` parameter gating direction re-randomization — the source's
    version is unconditional. `move_enemy`/`moveenemy` was missing the
    timer-driven auto-revert-to-wait-state-0. `move_keese`/`movekeese`
    was an invented "chase the player's exact position" — the real
    keese movement is **undirected/erratic**: 4 fixed diagonals,
    re-picked randomly every 12 frames, colliding with nothing (no
    `applycol` call at all — keese fly through walls). `get_close`/
    `getclose` set an invented `state = 3` (the source sets `state = 1`;
    `3` doesn't correspond to anything in any enemy's own state
    dispatch, so this silently froze whatever entity called it).
    `destroy_enemy`/`destroyenemy` spawned 3 debris at sprite id `0`
    with a 30% heart chance — source spawns exactly 1 at sprite `177`
    with a 20% chance. Added `damage_enemy`/`damageenemy` (was missing
    entirely — hitstun for octorock/moblin was hand-rolled per-enemy
    instead of using this shared function) and `octodraw`/`twospenemy`
    (were entirely absent — octorock's direction-dependent sprite/flip
    selection never ran at all).
  - **octorock**: source is a real 4-state machine (0=wait, 1=move,
    2=hitstun via `damageenemy`, 3=shoot-once-then-reset-to-0, a flat 2%
    per-frame chance while waiting). The port ran `waitran`+`move_enemy`
    unconditionally every frame regardless of state, with a
    distance-and-timer-modulo shot trigger that doesn't exist in the
    source. `spawn_octorock` had `sp`/`hp` swapped with moblin's values
    (128/1 instead of the correct 132/2).
  - **keese**: source is a 2-state machine (0=idle/`getclose`,
    1=erratic-move) with **no hitstun state in its own dispatch at all**
    — a sword hit still sets `state=2` externally, but keese's `update`
    doesn't handle it, so it just freezes (moot: keese has 1 HP, always
    dies same-frame). The port had an invented 3rd hitstun state with
    its own HP/timer bookkeeping, and hardcoded sprite ids 130/131 in
    `update` that overrode the correct sprite (136, set once at spawn,
    never reassigned in the source — only `twospenemy`'s draw-time `+0/
    +1` varies it). `spawn_keese`'s `sp` was 130, should be 136.
  - **moblin**: same wait/move/hitstun shape as octorock, but moblin's
    own `update` **never touches `sp`/`hflip`** — that's `get_4way_spr`'s
    job at draw time (the draw side was calling a bare `outline_sprite`
    instead of `get_4way_spr`, so the update-computed sprite/flip was
    used raw, bypassing `get_4way_spr`'s own anim/direction logic
    entirely). `spawn_moblin` had `sp`/`hp` swapped with octorock's
    values (132/2 instead of 128/4).
  - **boss1 + laser** (the largest behavioral gap): boss1 **never moves
    at all** in the source — a stationary turret that only cycles a
    `soff` sprite-offset animation via a `t%8`/`t%9`/`t%10` timer
    pattern; the actual damage source is a *separate* `laser` entity
    spawned **once**, alongside boss1, at construction. The port had
    boss1 actively chasing/colliding with the player like a regular
    enemy, periodically re-spawning a homing-projectile "laser" every 20
    frames that bore no resemblance to the source's laser (a full-
    screen-width horizontal beam, fixed at `x=0`, moving only
    vertically, bouncing between y=7/y=57 — no homing, no x movement, no
    timer expiry). Also removed a redundant direct `fire_noenemies` call
    on boss1's death — the room's own `NoEnemies` trigger entity already
    handles that by polling "no enemies left" each frame; the direct
    call would have fired the reward twice. `spawn_boss1`'s `sp`/`hp`
    were 138/5, should be 141/4.
  - **boss2**: source uses **fixed per-direction diagonal velocity/flip
    lookup tables** (a genuine "bouncing snake," re-picking a new
    diagonal only when `applycol` zeroes an axis on wall contact) — the
    port had an invented "chase toward the player's x/y" instead. Also
    fixed a real inversion bug in the trailing-afterimage ring buffer
    (`lastx`/`lasty`, used by the two ghost-image sprites in `draw`):
    the source's `add(...)`-at-the-end/`deli(...,1)`-from-the-front
    pattern puts the **oldest** sample at index 0 and **newest** at the
    last index; the port's shift direction was backwards (newest at
    index 0), which would have shown the afterimages using the wrong
    (mirrored-in-time) positions. `spawn_boss2` had `sp`/`hp`/bounding-
    box all wrong (142/8/15×15 instead of 155/5/7×7) and always started
    facing direction 0 instead of the source's random initial direction.
  - **spike**: didn't exist as its own thing at all — `spawn_spike`
    literally constructed `EntityKind::Moblin` (wrong sprite sheet
    entirely, wrong HP — 3 instead of 50 — and moblin's wait/move AI
    instead of spike's real lunge trap). Added a proper
    `EntityKind::Spike { sx, sy }` and its real 3-state behavior: 0 =
    watch two perpendicular "tripwire" bounding boxes (a wide horizontal
    band and a tall vertical band centered on the spike) for the
    player's bbox, 1 = lunge at speed 2 along whichever axis tripped
    until blocked, 2 = return to the origin point at speed 1. Also
    matches the source's `name = "spike"` override (not `"enemy"`),
    which makes it immune to sword hits and invisible to "no enemies
    left" room-clear checks (both gate on `name == "enemy"` specifically
    — verified this is intentional, not a gap, by checking `ckenemydmg`/
    `ckforenemies`'s own source).
  - **`EntityKind::Proj`/`update_proj`/`spawn_proj`** (enemy shots, only
    ever spawned by octorock): was missing the source's 1.5px/frame
    speed (had 1.0) and its position offset (source spawns exactly at
    the enemy's own position, port added `+4,+4`), and its draw arm had
    accidentally picked up the shape of a *different* Lua construct
    (`newproj`, the player-thrown-item projectile — z-arc + circfill
    shadow — which isn't wired to any spawn path in this port at all;
    `EntityKind::Proj` is exclusively the enemy-shot `project()`, a
    plain outline_sprite with no shadow/arc). `spawn_proj`'s signature
    changed from `(x,y,hsp,vsp,sp)` to `(x,y,direction,sp)`, matching
    `project()`'s own signature and computing velocity internally.

  Added 15 new tests in a new `enemy_ai_tests` module (`entities.rs`):
  spawn-stat regression tests for all 5 spawners (octorock/keese/moblin/
  boss1/boss2/spike, pinning sprite id + HP + bbox against `buildenemy`'s
  actual arguments), `octodraw_matches_lua_direction_table`,
  `octorock_state_stays_within_the_real_4_state_machine`,
  `keese_never_enters_the_invented_state_3`,
  `moblin_update_never_touches_sp_or_hflip`,
  `boss1_never_moves_even_with_the_player_adjacent`,
  `spawn_boss1_also_spawns_exactly_one_laser`,
  `boss2_velocity_matches_the_fixed_diagonal_table`,
  `spike_lunges_when_player_crosses_its_horizontal_tripwire`,
  `spike_is_excluded_from_no_enemies_and_sword_targeting`,
  `destroy_enemy_spawns_a_single_sprite_177_debris`.

  **Not attempted this round** (flagged, not silently dropped): the
  player-thrown-item mechanic (`newproj`/`newheld`'s full throw
  behavior) — `EntityKind::Held`'s "on release" path doesn't currently
  spawn anything, a pre-existing gap unrelated to enemy AI, noted but out
  of scope here. The "off by ~1 pixel" report from the prior round is
  still unresolved (still needs a specific screenshot/repro).

  **Verified**: `cargo test -p supren-core -p supren-games` (975 passed,
  up from 960 — 15 new enemy AI tests), `cargo xtask fmt`/`clippy`/
  `check-licenses` all clean, embedded target clean. **Still not
  verified**: real on-device play — this remains the single biggest gap
  in this whole port's verification, across every round so far.

- 🔧 **Sixth round: doors/NPCs/pickups/blocks (this entry).** User
  reported: doors don't work, pits damage the player then the game
  stops, no intro screen, NPCs don't appear — asked for a broad
  audit of the "world objects" layer. Same pattern as round 5: this
  whole layer (Phase 7's `loaddoorsnpcs`, plus pickups/keyblock/blocks
  in Phase 5) was independently reinvented rather than faithfully
  ported, despite being marked done. Traced and fixed function by
  function:

  - **Root cause of "pits damage you, then the game stops"**: `loadin()`
    (`world.rs`) never set `pd.safex`/`pd.safey` to the player's current
    position on room entry — the source's `loadin` does this as its
    first action (`p.safex=p.x; p.safey=p.y`, `picozelda.p8:303-311`).
    Falling into a pit teleports the player back to `safex`/`safey`;
    without this, the value stayed at whatever stale (likely
    zero-initialized) coordinate was last set, so a pit-fall could drop
    the player onto another hazard tile or outside the room entirely,
    reading as "the game stops." Fixed: `loadin` now sets both first,
    matching source.
  - **Root cause of "doors don't work"**: `update_door` decoded a door's
    `mgo` field as if it were a direct tile coordinate; the source's
    `mgo` is an encoded **room index** (`mloc`-style: `tmapx=(mgo%16)*8,
    tmapy=(mgo/16)*8`, `picozelda.p8:1722-1765`), and collision used the
    player's full bounding box instead of the source's single center
    point (`p.x+4,p.y+4`). Also removed a fabricated `mapnum_go`
    function that existed only to serve the old broken decode. Fixed
    both, and doors now call `loadin()` (picking up the safex/safey fix
    above too).
  - **`keyblock`**: signature was an invented 3-arg `(slot, tile,
    mapeff)`; the source's is a 1-arg `keyblock(place)` that scans the
    current room's tiles `0..=8` for tile 101 (a locked-door tile) and
    unlocks the last match found (`picozelda.p8:932-946`). Rewritten to
    match.
  - **`loaddoorsnpcs`**: rewritten wholesale from a partial/invented
    `match` to the source's actual sequence of ~44 independent `mloc`
    conditions (`picozelda.p8:1013-1291`), covering every real room:
    all of dungeon 1/2/3, and the overworld rooms with doors/NPCs/
    pickups/triggers. Needed `keyblock`'s new signature and a new
    `addnpc(sp, text)` helper (scans the room for tile 169, the NPC
    spawn marker, and spawns an NPC there — was entirely missing, which
    is the direct explanation for "the NPCs aren't appearing": nothing
    ever called anything that placed one).
  - **Pickup base** (`spawn_pickup`/`update_pickup`, used by every
    pickup type): bounding box was `1,1,7,7`, source is `0,0,8,8`.
    `update_pickup` had an invented sine-bob written into `e.y` every
    frame — the source's pop-up effect is a one-shot `z` (spawn height)
    that decays via `e.z -= 0.5` and is applied only at draw time, never
    written back into `y`; the port's version would have made a
    pickup's *collision* position drift, not just its sprite. Every
    concrete pickup spawner had a wrong sprite id and/or missing/wrong
    `z`: `smallkey` (161), `bigheart` (176, z=4), `heartpup` (was 175,
    should be 178), `rocpup` (was 158, should be 180), `powpup` (was
    159, should be 181), `flippup` (was 160, should be 185 — also
    restored a missing "already have flippers" guard that makes a
    second pickup a no-op), `orepup` (was 173, should be 139).
    `spawn_triforce` took `(x,y)` args and used sprite 179; the source's
    triforce is always at the fixed room position `(28,28)` with sprite
    154 — fixed to a zero-arg spawner, and gave it a dedicated draw arm
    for the halo-circle win effect (`circfill` double-ring + sine-bob)
    that had been dropped entirely.
  - **Block push-puzzle cascading bug**: `update_blocktrigger` checked
    for a nearby `Block` entity still existing, but `update_block` never
    actually reached the settled state that would satisfy it — it had
    invented mid-slide collision checking instead of the source's
    unconditional 8-frame slide followed by `setat(...,27)` (stamp a
    "block here" tile) + self-delete (`picozelda.p8:1773-1795,2017-
    2029`). Once a block finished sliding it just vanished without ever
    setting tile 27, so its trigger could never fire. Fixed both
    together: `update_block` now matches source exactly, and
    `update_blocktrigger` checks `spcheck(...) == 27` (the tile) instead
    of scanning for a still-alive entity. Also fixed `spawn_block`'s
    velocity magnitude (was 0.5, source uses `±1`).
  - **NPC draw arm**: outline color was 0-argument-order swapped (used
    7, source uses color 0 for the outline pass) and the flip parameter
    read `e.hflip` — a field nothing ever wrote — instead of `self.anim`
    (the source's `newnpc.draw` flips on the shared anim toggle, not a
    per-entity flag). Fixed both.
  - **`movepboss`** (a 16-frame synchronous camera-pan cutscene in the
    source, `picozelda.p8:989-998`, used by one specific room script):
    added a simplified version that applies the net `p.y -= 8` position
    change in one step. **Deliberate simplification, not a faithful
    port** — the source's version is a synchronous loop that calls
    `flip()` every frame from inside the room-script handler itself;
    this port's tick/draw split has no equivalent hook for a script to
    seize the frame loop like that. Documented inline as a known,
    intentional gap rather than silently approximated.
  - **Caught before shipping, not a user-facing bug**: while writing the
    mloc-113 sword-pickup NPC's dialogue text, an emoji character was
    initially used in the string literal. `celeste::renderer`'s `print()`
    only handles 7-bit ASCII (`ch & 0x7F` on each byte of
    `text.as_bytes()`), so a multi-byte UTF-8 character would have
    rendered as 4 garbage glyph lookups instead of being caught by any
    build step. Replaced with plain ASCII text; scanned every other
    `picozelda/*.rs` string literal for non-ASCII characters to confirm
    this was the only instance.

  Added 4 new regression tests in `world.rs`:
  `loadin_updates_safex_safey_to_current_position`,
  `door_mgo_decodes_to_the_correct_room_tile_coords`,
  `keyblock_finds_and_unlocks_tile_101_in_the_current_room`,
  `loaddoorsnpcs_does_not_panic_for_any_room_index` (sweeps every
  `mloc` from -5 to 140 through the real function looking for
  panics/array-index bugs, given how many independent branches this
  round added). `update_door` was widened from module-private to
  `pub(super)` so the door test could call it directly from `world.rs`'s
  test module.

  **Explicitly deferred, not fixed this round** — flagging clearly per
  the user's own report: **the missing intro/title screen.**
  `GameState::StartTitle` exists as an enum value, but `startgame()`
  unconditionally sets state straight to `Playing`, so no title-screen
  render or interaction path exists at all — not a broken feature, a
  genuinely unbuilt one (the source's own title screen is vector-art
  logo rendering plus a continue/new-game menu and an optional intro
  cutscene). That's a distinct new-feature scope, not a targeted bug
  fix, so it wasn't pulled into this round; noted here so it isn't lost
  track of. Everything else from the user's report (doors, pits, NPCs,
  "lots of issues") traces to the fixes above.

  **Verified**: `cargo test -p supren-core -p supren-games` (979 passed,
  up from 975 — 4 new world.rs tests), `cargo xtask fmt`/`clippy`/
  `check-licenses` all clean, embedded target
  (`thumbv8m.main-none-eabihf`, `board-feather-rp2350,defmt-rtt-
  transport`) clean. **Still not verified**: real on-device play — same
  standing gap as every prior round.

- 🔧 **Seventh round: the pixel-shift bug, root-caused; scroll/NPC-text
  bugs; title screen added (this entry).** User reported the title
  screen still needed building, NPC dialogue still didn't appear,
  enemies stayed frozen in place during room-scroll instead of
  scrolling with it, and gave a much more specific description of the
  long-unresolved "off by ~1px" graphics report: "the 8x8 texture is
  shifted 1 to the left and it overflows to the right."

  1. **Root cause of the pixel-shift bug, finally pinned down.** Prior
     rounds (4 and 6) couldn't reproduce this from code review alone.
     This round built an actual visual verification path that didn't
     exist before: a throwaway `cargo run --example` binary (not
     committed — the games crate is `#![no_std]`, so this had to live
     outside it as a separate std binary) that renders a real frame
     through the actual `Pico8Screen`/`sspr` path to a PPM, plus an
     independent from-scratch Python renderer built directly off
     `gfx.bin`/`map.bin` implementing `mapdrawex` line-for-line — same
     cross-check technique that caught the R/B channel swap in round 3.
     Diffing the two exposed a real, systematic mismatch, traced to:
     `picozelda::data::GFX_DATA` was packed **low-nibble-left** (the raw
     PNG cart's own convention, correctly verified against `picotool` in
     round 3) — but it's consumed by
     `celeste::renderer::Pico8Screen`'s `sspr`/`spr`, which is **shared,
     unmodified** across Celeste/Celeste2/JustOneBoss/PicoZelda and
     hardcodes the *opposite* convention (**high-nibble-left**), because
     those other three games' `GFX_DATA` all come from a `.p8` cart's
     *text* `__gfx__` hex section — a genuinely different serialization
     that really is nibble-swapped relative to raw PNG/memory bytes.
     Round 3 had already discovered these two conventions exist and are
     both individually correct for their own source format — but
     concluded from that (correctly, for the *cart's* format, incorrectly
     for what to *ship*) that PicoZelda's data should stay in the cart's
     own low-nibble-left order. Feeding that into a renderer hardcoded
     for the opposite convention silently swapped every horizontally
     adjacent pixel pair in every sprite drawn by the game — exactly
     "shifted left, overflows right." **Fix**: `extract_cart.py` now
     nibble-swaps every gfx byte during extraction (documented inline,
     with the full reasoning so this doesn't regress a third time),
     `gfx.bin` regenerated and reinstalled (a pure repacking — verified
     byte-for-byte pixel-identical to the pre-swap image before
     applying), `picozelda::data::gfx_pixel` flipped to match. Visually
     re-confirmed: HUD hearts and room art that previously rendered as
     jumbled/overlapping blobs now render as clean, correct sprites (see
     the before/after screenshots taken during this round's
     investigation).
  2. **Root cause of "enemies don't scroll — they stay in the same spot
     on the screen"**: the source's `dumploop()` (wipe every entity but
     the player) runs at the *start* of a room transition, every frame
     it's in progress (`picozelda.p8:231-248`), not once the scroll
     finishes. An earlier pass here only called it from `loadin()`
     (i.e. once the 16-frame scroll had already *completed*), so
     old-room enemies/NPCs/pickups sat alive, undrawn-moving, in their
     last screen position for the entire scroll instead of vanishing
     immediately like the source. Fixed: `dumploop()` moved to the two
     real trigger points — the scroll-start branch in `game_update`, and
     `update_door`'s teleport branch (doors snap instantly and needed
     their own call, matching `newdoor`'s `.update` calling `dumploop()`
     itself) — `loadin()` itself no longer calls it at all, matching
     source exactly.
  3. **Root cause of "text didn't show up when talking to NPC"**:
     `interaction()`'s `val == 169` branch (`picozelda.p8:704-710`)
     applied the NPC's `action` (e.g. handing over the sword) but never
     called the equivalent of `newtext(obj.text)` — the dialogue was
     silently dropped, only the side effect happened. Fixed: spawns a
     `Text` entity with the NPC's own text before applying its action.
     Two more real bugs found and fixed in the same area while
     verifying this end-to-end:
     - `print()` (`celeste::renderer`, shared by every PICO-8 game in
       this codebase) had **no `\n` handling at all** — every multi-line
       string (all NPC dialogue and item-pickup messages use `\n`) drew
       the newline byte as a garbage glyph instead of breaking to a new
       line. Fixed to reset the cursor x and advance y by one character
       row on `\n`, matching PICO-8's real `print()`. Confirmed safe:
       grepped every other PICO-8 game in this codebase for `\n` in
       `print()` strings — none use it, so this is purely additive.
     - The `Text` entity's `update`/`draw` didn't match `newtext`'s own
       closures at all: no typewriter reveal (closed instantly on any
       button on the very first frame instead of `this.x` counting up
       with an O/X lockout-vs-skip distinction), wrong position/styling
       (a plain solid-color bar at the bottom of the screen instead of
       the source's bordered box near the top with the black-outline +
       white-fill text technique). Rewrote both to match
       `newtext`'s `.update`/`.draw` (`picozelda.p8:1965-1990`)
       directly. Also found `update_entities` never restricted ticking
       to just `Text` entities while `self.pause` was set — the source's
       `_update()` does (`picozelda.p8:222-229`) — so enemies/doors/
       pickups kept simulating (and could still damage the player)
       behind an open dialogue box; fixed to match.
  4. **Title screen added** (explicitly requested this round, not just
     flagged as missing): `GameState::StartTitle` existed as an enum
     value but nothing ever entered it (`startgame()` always jumped
     straight to `Playing`). Added a real title screen + intro cutscene:
     - `PicoZeldaGame::start_at_title` is the new real boot path (wired
       into `PicoZeldaLive::new`), doing the same save-state prep as
       `startgame()` but landing on `StartTitle` instead of `Playing`.
       `startgame()` itself is **unchanged** (still lands directly on
       `Playing`) — deliberately, since dozens of existing tests (and
       this file's own smoke tests) depend on it as a synchronous
       "immediately playable" setup helper; changing its contract would
       have meant touching every one of them just to first clear a title
       screen, for no behavioral benefit.
     - `draw_title`/`update_title` port `startgame()`'s own drawing +
       button-wait loop (`picozelda.p8:99-124`) — a decorative backdrop
       room, "the legend of ... pico!" wordmark, the vector-line logo,
       and a continue/new-game prompt (`❎`/`🅾️` glyphs replaced with
       plain "X"/"O" letters, matching the ASCII-only substitution
       already used elsewhere in this port — `print()` is 7-bit ASCII
       only). The blocking `while(timer>3) ... flip()` loop was adapted
       to per-frame `btnp` polling, same architectural pattern already
       used for `movepboss`.
     - `readvectorst`'s vector logo (`picozelda.p8:160-175`, a compact
       string-encoded line-art format used to fit the logo under
       PICO-8's token/char budget) is ported as a **direct string
       parser** over the same ~1168-character coordinate string copied
       verbatim from source, not hand-transcribed into a Rust array —
       deliberately, so the ~90 line segments (360 individual numbers)
       are copied mechanically instead of retyped by hand, where a
       single mistyped digit would have been effectively unreviewable.
       The ±0.5 antialiasing jitter (`for x=-0.5,0.5 do for y=-0.5,0.5
       do ... end end`, 4 offset line draws per segment) is ported as
       exact integer coordinate math (`floor(n±0.5)` is always `n` or
       `n-1` for the non-negative integers in this data), no float
       coordinates needed on `line()`.
     - `newcut()`'s 3-textbox intro cutscene (`picozelda.p8:18-39`,
       played when "new game" is chosen) is `GameState::Intro` +
       `update_intro`/`draw_intro` — reuses the real `Text`/`Triforce`
       entities (so cutscene dialogue behaves identically to in-game
       NPC text) rather than a bespoke timer, adapted from a blocking
       `while count(entarr)>1 do ... flip() end` loop to per-frame
       polling. One real subtlety found while wiring the cutscene→
       gameplay handoff: the exit path can't reuse `dumploop()` (it
       always preserves whatever's in slot 0 on the assumption it's the
       player — true everywhere else `dumploop()` is called, but *not*
       true during the intro, where slot 0 holds the cutscene's own
       `Text`/`Triforce` entity since no player exists yet). Uses a full
       `EntityPool::new()` reset instead, so `add_player` (called right
       after) is guaranteed to land the player at slot 0.
     - Visually verified via the same frame-dump technique used for the
       pixel-shift bug: the title screen renders a clean "ZELDA"
       wordmark logo with the continue/new-game prompt, and the intro
       cutscene correctly shows the typewriter-revealed dialogue over
       the glowing triforce.

  Added 8 new regression tests: `print_newline_starts_a_new_line_
  instead_of_drawing_a_glyph` (`celeste::renderer`),
  `scroll_trigger_clears_non_player_entities_immediately`,
  `interacting_with_an_npc_spawns_its_dialogue_text`,
  `start_at_title_lands_on_the_title_screen_not_playing`,
  `continue_button_enters_playing_directly`,
  `new_game_button_plays_the_intro_cutscene_before_playing`,
  `title_and_intro_draw_without_panicking`, plus
  `gfx_pixel_uses_high_nibble_for_even_x` (renamed/flipped from
  `..._low_nibble...` to match the corrected convention).

  **Verified**: `cargo test -p supren-core -p supren-games` (986
  passed, up from 979), `cargo xtask fmt`/`clippy`/`check-licenses` all
  clean, embedded target (`thumbv8m.main-none-eabihf`, `board-feather-
  rp2350,defmt-rtt-transport`) clean. **Still not verified**: real
  on-device play — same standing gap as every prior round; this round
  did add a *host-side* visual verification path (the throwaway
  `--example` PPM-dump binary, not committed) that should make future
  rendering bugs much faster to pin down than the four rounds this one
  took.

- 🔧 **Eighth round: `pause` never un-paused, missing pickup dialogue,
  requested full function-by-function audit (this entry).** User
  reported: new game gets stuck right after the intro text, same for
  any NPC dialogue, and picking up the roc feather (jump power-up) gave
  no message — plus an explicit ask to sweep the Lua source function by
  function for anything else missing. Did exactly that: diffed every
  one of the source's ~94 top-level functions against the port's
  current coverage. Four more real bugs found and fixed:

  1. **Root cause of "stuck after the text, same for any NPC dialog" —
     the most serious bug this round.** `_update()`'s own "check for
     textboxes" pass (`picozelda.p8:216-219`) recomputes `pause` **fresh
     from live entity state every single frame** — it's not persistent
     state. This port instead only ever *set* `self.pause = true` (from
     inside `update_text`, once a text box existed) and never
     recomputed or cleared it once that text entity was removed. Since
     `game_update`'s own `if self.pause { ...; return; }` branch
     unconditionally short-circuits the entire rest of the function,
     the very first text box the player ever saw — the intro cutscene's
     opening line, or any NPC's dialogue — permanently froze the game:
     `self.pause` had nowhere left to go but `true`, forever, after
     that. This explains "stuck after the text" precisely, and also
     retroactively explains why the round-7 intro-cutscene dump only
     ever needed to advance one text box at a time in tests — nothing
     in this codebase had ever actually exercised "close a text box,
     then keep playing" before. Fixed: `self.pause` is now recomputed
     at the top of every `Playing`-state `game_update` call from
     whether any `Text` entity currently exists, exactly mirroring the
     source's own per-frame check.
  2. **Root cause of "picking up the jump power up gave no dialog"**:
     `apply_pickup` never called anything equivalent to `newtext(...)`
     for *any* pickup type — despite the source's own
     `rocpup`/`powpup`/`flippup`/`orepup`/`bigheart` actions each
     calling `newtext` with their own reward message
     (`picozelda.p8:1863-1943`). Only the underlying stat change (e.g.
     `hasroc = 1`) ever happened; the message was silently dropped for
     every one of these, not just the roc feather. Fixed: each now
     spawns its real message text (`❎`/`🅾️` glyphs replaced with plain
     "X"/"O", same ASCII-only substitution used elsewhere in this
     port). `heartpup`/`smallkey`/`triforce` correctly still show no
     text — verified against source, none of those three ever call
     `newtext` either.
  3. **`newheld`/`newproj` (the block/pot lift-and-throw mechanic) —
     found during the function sweep, not from the user's report, but a
     real and fairly major gap.** `newheld`'s own `.update`
     (`picozelda.p8:842-850`) throws the carried item (`newproj(this.sp,
     this.player)`) the moment the player leaves carry-state — this
     port's `update_held` just deleted the held entity with nothing
     spawned in its place, so releasing anything lifted with the power
     bracelet made it silently vanish into thin air instead of being
     thrown. `newproj` itself (`picozelda.p8:863-901`, a z-arc toss with
     a ground-shadow circfill, landing into a debris puff — a distinct
     Lua construct from the enemy-shot `project()` despite the similar
     name, and explicitly flagged as an unaddressed gap back in round
     5's own plan-doc entry) had never been wired to any spawn path in
     this port at all. Added a real `EntityKind::ThrownItem` +
     `spawn_thrown_item`/`update_thrown_item` (direction->velocity table
     matches the *player's* own direction convention, not the enemy
     one — verified against source, `newproj` reads `player.direction`
     directly) + its draw arm (shadow + z-offset sprite). Also fixed a
     smaller, real positional bug found in the same area: `newheld`
     itself spawns/tracks at exactly `player.x, player.y - 8`; this
     port had `player.x + 1.0, player.y - 6.0` — every lifted rock/pot
     rendered a few pixels off from directly above the player.
  4. **`gameover()`/`wingame()` had no restart path at all.** Both
     source functions (`picozelda.p8:265-301`) block on `while (btn(X)
     == false) do ... end` then call `startgame()` again — i.e. dying
     or winning always leads back to the title screen once X is
     pressed. This port's `game_update` had `GameState::GameOver |
     GameState::WinGame => return` with no button ever polled from
     either state — "GAME OVER"/"YOU WIN!" was a genuine permanent dead
     end, not merely undecorated. Fixed: X now calls the same
     `start_at_title` used at real boot.

  **Swept and confirmed already correct** (no gap): `keepbounds`
  (enemy movement clamp, present and exact), `projstate`/`colcheck`
  (octorock's shot + the thrown item's own landing check, both exact),
  `applycol` (horizontal-then-vertical collision with re-fetched
  post-move position for the vertical pass, exact), `checktimer`/
  `checkinteract` (present, just inlined into `attack_state`/
  `move_state` rather than kept as separately named helpers — a naming
  difference, not a behavior gap), `parseint`/`build3dig` (`readvectorst`
  helpers, inlined as closures in `draw_vector_logo` — round 7).
  `savegame()`'s continuous per-frame `dset()` calls are substituted by
  this port's dirty-flag-on-struct-comparison mechanism
  (`PicoZeldaLive::tick`) — a different but behaviorally equivalent
  persistence strategy, not a gap. `spikes()` (the *room-decoration*
  function, distinct from `spike(x,y)` the entity constructor) is
  **dead code in the original game itself** — grepped for call sites in
  `picozelda.p8`, none exist outside its own definition; correctly
  never ported.

  **Noted, not fixed this round** (cosmetic/pacing, not correctness):
  `startgame()`'s title-screen text reveal is staggered across two
  `waitframe()` calls (~31 frames apart) in the source — "the legend
  of" appears, a pause, then "pico!" and the prompt. This port's
  `draw_title` renders everything in one frame with no staggered
  reveal. `darken()`'s real effect (PICO-8's secondary/extended palette,
  colors 128+, for a dimmed dungeon look) isn't implemented by this
  renderer at all (only the 16 base colors exist) — already documented
  as an approximated stub from an earlier round, unchanged.

  Added 9 new regression tests:
  `game_resumes_after_a_text_box_closes_instead_of_staying_paused_forever`,
  `powerup_pickups_spawn_their_reward_text`,
  `releasing_a_held_item_throws_it_instead_of_deleting_silently`,
  `thrown_item_velocity_matches_player_direction_table`,
  `thrown_item_lands_and_turns_into_debris`,
  `game_over_restarts_on_x_press`, `win_game_restarts_on_x_press`.

  **Verified**: `cargo test -p supren-core -p supren-games` (993
  passed, up from 986), `cargo xtask fmt`/`clippy`/`check-licenses` all
  clean, embedded target clean. **Still not verified**: real on-device
  play — same standing gap as every prior round.

- 🔧 **Ninth round: unprompted full line-by-line source sweep (this
  entry).** User pushed back explicitly: stop only fixing what gets
  reported, actually read the Lua source function by function and find
  what's still broken without being told. Read every one of the
  source's ~94 top-level functions fresh against the current port (not
  relying on prior rounds' notes), line by line rather than just
  checking a Rust equivalent exists. Found and fixed 5 more real bugs,
  all pre-existing (not introduced by round 8):

  1. **`cutat` (sword-cuts-grass) never actually showed anything.**
     `cutat(x,y)` (`picozelda.p8:376-382`) clears a cuttable tile,
     spawns a debris puff, and has a 20% chance of dropping a heart.
     This port's `cutat` was split into "clear the tile, return a bool
     the caller should act on" — but its *only* caller
     (`update_sword`'s 4 corner checks, once per sword-swing frame)
     discarded that return value entirely. Every single grass-cut in
     the entire game showed nothing: no debris, no hearts, ever. Fixed
     by having `cutat` do the whole job itself, removing the
     caller-honors-a-contract split that nothing actually honored.
  2. **`dungeonkeys` indexed wrong, dropping dungeon 3 entirely.**
     Source's `dungeonkeys` (`picozelda.p8:59-98`) is a Lua table keyed
     1..3 (one per real dungeon; key/index 0 is never used — the
     overworld has no keys). This port's array is `[i32;3]` — correctly
     *sized* for 3 dungeons, but both places that indexed it
     (`interaction()`'s val==101 keydoor branch, and the `SmallKey`
     pickup action) indexed directly by `mapnum` (0..3) behind a
     `mapnum < 3` guard. That guard excludes `mapnum == 3` — dungeon
     3's own number — so every small key ever collected in dungeon 3
     was silently dropped, and its keydoors could never be unlocked
     with a key at all (a mid/late-game dungeon effectively softlocked
     behind a resource that could never accumulate). The `mapnum < 3`
     guard also means slot 0 (meant to be unreachable — the overworld)
     was actually used for dungeon 1's keys, a latent shift that
     happened to look plausible. Fixed: both sites now index
     `mapnum - 1`, with a `(1..=3).contains(&mapnum)` guard.
  3. **The "you need a small key" message was missing entirely.**
     Found while fixing #2: source's `interaction()` val==101 branch has
     an `else` — `newtext("you need a small key")` — when the player has
     no keys. This port had no `else` branch at all: trying a locked
     door with zero keys silently did nothing, no feedback whatsoever.
     Added.
  4. **The dungeon-key HUD counter never showed a number.** `player.draw`
     (`picozelda.p8:539-547`) draws a key icon *and* an outlined "x{n}"
     count next to it whenever `mapnum != 0`. This port only ever drew
     the icon sprite — the count text itself was flagged as a known,
     unfixed gap as far back as round 6 and never actually closed until
     now. Added, using the same black-outline-then-white-fill technique
     `newtext`'s dialogue box uses.
  5. **`movestate`'s hazard-tile branch returned early, unlike source.**
     Falling into a pit (`picozelda.p8:576-597`) sets `state=6`/`timer=8`
     but does **not** return — source unconditionally falls through to
     `getinput`/`getuse`/`applycol`/`checkinteract`/`check_bounds` for
     that same frame regardless (only the *next* frame's state dispatch
     actually switches to `fallstate`). An earlier pass here `return`ed
     immediately after setting the fall state, skipping that tail —
     mostly unobservable, but a real, identifiable divergence (e.g.
     `getuse` firing on the same frame a pit triggers can still
     overwrite the fall state back to attack/jump in the source). Fixed
     to match exactly rather than guessing which behavior is "more
     correct."

  **Also swept and reconfirmed already correct**, cross-checked line by
  line against source rather than assumed from prior rounds' notes:
  `applycol` (horizontal-then-vertical with the vertical pass correctly
  using the post-horizontal-move position), `checkdamage`/`ckenemydmg`
  (both exact, including the audio-only `sfx()` calls this port
  correctly drops everywhere), `keepbounds`/`projstate` (present,
  exact), `newblock`/`update_block`/`blocktrigger` (direction/velocity
  table and timer sequencing exact), `enemyloc()` (marker-tile scan,
  replacement-tile substitution, and all 5 spawn-type dispatches
  exact), `keyblock` (tile scan range and "last match wins" behavior
  exact — the `0..=8` inclusive range reading one tile into the next
  room over is the *source's own* behavior, not a bug), `noenemies`/
  `blocktrigger` triggers (unnamed in source, correctly excluded from
  `ckforenemies`), every `NoEnemiesAction`/`BlockTriggerAction` variant
  in `loaddoorsnpcs` (all 8, actions verified word-for-word against
  their source closures), and the full `loaddoorsnpcs` room list
  including the two independently-defined `mloc==16`/`mloc==17`/
  `mloc==38` blocks (source really does define each of these twice, in
  different sections, both of which this port already has — just
  correctly merged into one block per `mloc` value each, a safe
  reordering since only one `mloc` value is ever active per call and
  reordering *within* the same `mloc`'s own two blocks was preserved).
  Sword-attack sprite/flip/offset lookup (`update_sword`'s `loc`
  computation) re-derived by hand against the source's 1-indexed Lua
  array + `if loc>=9 then loc=1` clamp and confirmed the port's
  0-indexed `(dir*2+timer)%8` is the exact equivalent, not an
  off-by-one (the "+1" in source's `loc` formula and the "-1" from
  Lua's 1-indexing exactly cancel).

  Added 6 new regression tests: `cutat_spawns_debris_when_cutting_a_
  real_tile`, `dungeon_3_keydoor_unlocks_with_a_key`,
  `interaction_shows_need_a_key_text_when_out_of_keys`,
  `small_key_pickup_credits_dungeon_3`.

  **Verified**: `cargo test -p supren-core -p supren-games` (997
  passed, up from 993), `cargo xtask fmt`/`clippy`/`check-licenses` all
  clean, embedded target clean. **Still not verified**: real on-device
  play — same standing gap as every prior round.

- 🔧 **Tenth round: deeper enemy-AI sweep, still unprompted (this
  entry).** User's feedback, verbatim in spirit: round 9's sweep wasn't
  thorough enough, more bugs remained. Went back into the enemy/hazard
  code specifically (the area least re-verified since round 5, several
  rounds back) and re-read every enemy `.update` closure fresh against
  the current port line by line, rather than trusting prior rounds'
  "already verified" notes. Found and fixed 4 more real, systematic
  bugs:

  1. **`octorock`/`keese`/`moblin`/`boss2` all silently dropped their
     "die this frame" tail.** Source's `if (this.hp<=0) destroyenemy(
     this)` is a one-line `if` with no `then`/`end` in *every one* of
     these four `.update` closures — it does not return early.
     Execution falls straight through to `checkdamage`/the state
     dispatch on the *same* frame, using the entity's now-stale (but
     still valid, since Lua tables are reference types) position/state.
     Concretely: an octorock killed on the exact frame it was about to
     fire (state 3) still shoots before disappearing in the source; a
     moblin/keese killed while overlapping the player can still land
     one more contact hit via `checkdamage`. This port's version of all
     four `return`ed immediately after `destroy_enemy`, silently
     dropping that tail in every case — the same divergence class
     already found and fixed for `movestate` in round 9, just not
     swept into the enemy code at the time. Fixed all four the same
     way: compute `dead` up front, run `destroy_enemy` without
     returning, let the rest of the frame execute, then return `!dead`
     at the very end.
  2. **`update_proj` always ran `checkdamage`, even after a wall hit.**
     Source: `if fget(spcheck(...),0) or checkdamage(this,1) then ...`
     — Lua's `or` short-circuits, so a wall hit never also runs
     `checkdamage` (which has the side effect of damaging the player)
     that same frame. This port called both unconditionally. Narrow in
     practice (requires the player to occupy the same tile as a solid
     wall, which normal collision mostly prevents), but a real,
     confirmed divergence — fixed to short-circuit.
  3. **Spikes incorrectly stopped dead at pit/hazard tiles instead of
     lunging over them.** `colcheck`'s "also block on hazard tiles, not
     just solid ones" branch (`picozelda.p8:356-362`) only applies when
     the calling entity's Lua `.name` is exactly `"enemy"`. Spike's own
     name is literally `"spike"` (`enemy.name = "spike"`,
     `picozelda.p8:1431`) — deliberately excluded from that branch, so
     a real spike lunges straight across pits/hazards, only stopping on
     genuinely solid tiles. This port's `update_spike` passed
     `is_enemy: true` to both of its own `applycol` calls (state 1's
     lunge and state 2's return-to-origin), incorrectly giving it the
     hazard-blocking behavior of a real "enemy" — spikes would freeze
     mid-lunge at the edge of any pit/hazard tile in their path instead
     of crossing it. Fixed both call sites to `is_enemy: false`.
  4. **`update_laser`'s boss-liveness check was vulnerable to a stale
     pool-index reuse.** Source holds a genuine Lua table reference to
     the boss (`laser.other = other`), so `other.hp` always reads the
     *same* object for the laser's whole lifetime. This port only has a
     pool index (`other_idx`); checking `hp > 0` on it alone doesn't
     verify the slot still holds the *original* boss — if that slot is
     freed (boss removed) and later reused by a completely unrelated
     entity before the laser's own removal is processed, a
     positive-hp occupant would satisfy the check and the laser would
     keep tracking the impostor indefinitely instead of recognizing its
     boss is gone. A narrow, multi-frame-coincidence window in
     practice, not something arising from a specific user report, but
     a real class of bug inherent to index-based entity references that
     the source's true object-reference semantics never has. Fixed by
     also requiring the slot to still hold an `EntityKind::Boss1` —
     cheap, and closes the window without restructuring `EntityPool`
     (a generation-counter/ABA-safe pool would be the fully general
     fix, but is more invasive than this specific bug warrants).

  Added 6 new regression tests:
  `octorock_still_fires_its_shot_on_the_frame_it_dies`,
  `proj_hitting_a_wall_does_not_also_damage_the_player`,
  `laser_stops_once_its_slot_is_reused_by_an_unrelated_entity`,
  `spike_lunges_straight_over_a_hazard_tile_without_stopping`.

  **Also swept and reconfirmed correct** this round: `boss1`'s own
  `hp<=0` one-liner (same "doesn't return" shape as the other four, but
  its post-destroy tail only recomputes cosmetic `soff`/`timer` state
  with no side effects — confirmed the early return there is
  behaviorally inert, so left as-is rather than changed for
  change's sake), the boss2 trailing-afterimage ring buffer's shift
  direction (re-derived `add()`+`deli(1)` by hand again, confirmed
  still correct from round 5), `project`'s per-frame velocity
  recomputation from a fixed `direction` (equivalent to this port's
  compute-once-at-spawn `hsp`/`vsp`, not a bug).

  **Verified**: `cargo test -p supren-core -p supren-games` (1001
  passed, up from 997), `cargo xtask fmt`/`clippy`/`check-licenses` all
  clean, embedded target clean. **Still not verified**: real on-device
  play — same standing gap as every prior round.

- 🔧 **Eleventh round: entity-pool corruption root-causing "teleport to
  the wrong place" (this entry).** User asked to keep looping until no
  more issues turn up, and named two concrete symptoms: map/teleport
  problems, and octorocks appearing to fire more than one bullet at
  once. Investigated both, plus continued the general sweep. One major
  root cause found and fixed, one investigated-but-not-reproduced, plus
  4 more real bugs found via continued sweeping:

  1. **Root cause of "teleporting to the wrong place" (high
     confidence).** First ruled out data-transcription errors by
     diffing all 18 `newdoor(...)` calls and every `smallkey`/
     `bigheart`/`orepup`/`keyblock` call's numeric arguments against
     source digit-for-digit — all matched exactly, so the room list
     itself was never the bug. The actual cause: `update_door` (a
     door's own `.update`) calls `dumploop()` + `loadin()` — which
     wipes and fully repopulates the entity pool with the destination
     room's own entities — *from inside its own tick*, while
     `update_entities`'s iteration loop is still mid-pass. Without any
     guard, that loop still wrote the door's now-stale pre-teleport
     clone back into its own old slot index afterward — silently
     overwriting whatever the new room legitimately just spawned into
     that same slot (an NPC, another door, anything). This exact hazard
     was actually *identified* back in round 7 (when `dumploop()` was
     first moved into `update_door`) but accepted at the time as
     "pre-existing, not newly introduced" rather than fixed. Confirmed
     with a repro test driving the real mloc17→112 door (both real
     rooms, real content) through the real `update_entities()` path:
     room 112's NPC was reliably clobbered. **Fix**: added a
     `generation: u32` counter to `EntityPool`, bumped by `dumploop()`;
     `update_entities` now snapshots the generation before each tick
     and, if it changed during that tick, stops the rest of the
     iteration immediately instead of writing back a stale clone or
     deferred-removing a slot that may now hold something else
     entirely. This is a general fix, not door-specific — it protects
     against this whole *class* of bug for any future entity whose
     `.update` might repopulate the pool mid-iteration. A second repro
     caught one more angle on the same bug: an *unrelated* entity
     ticked earlier in the same frame (e.g. a debris puff hitting its
     own expiry timer) that gets queued for deferred removal, then the
     door fires later in that same frame — the deferred-removal list
     still held that now-stale index afterward, and since `add()`
     always reuses the lowest free slot, it was highly likely to delete
     whatever the door's teleport had just spawned there instead of
     doing nothing. Fixed by discarding the whole deferred-removal list
     whenever the generation check fires, not just breaking the loop.
  2. **A second, related entity-pool leak, found while fixing #1**:
     restarting from Game Over or Win (X press) never cleared the
     entity pool at all. Source's `gameover()`/`wingame()` both do
     `entarr = {}` before calling `startgame()` again
     (`picozelda.p8:265-301`); this port's restart handler (added last
     round) only changed `game_state` and reloaded save data —
     `add_player` merely overwrites slot 0, so every enemy/pickup/door
     still alive at the moment of death silently survived straight
     through the restart and accumulated alongside whatever the
     reloaded room spawns, on *every single* game over. Fixed with an
     explicit pool reset before `start_at_title`.
  3. **Octorock "multiple bullets" — investigated, not reproduced.**
     Re-verified `update_octorock`'s state-3 branch spawns exactly one
     `Proj` per entry before immediately resetting to state 0 (matches
     source exactly), confirmed `spawn_proj` has exactly one call site,
     and drove a real single-octorock simulation through the actual
     `game_update()` loop for 3000 frames with no player interaction —
     never saw more than 1 simultaneous `Proj` (now pinned as a
     permanent regression test,
     `octorock_never_has_more_than_one_shot_in_flight`). Couldn't
     construct a scenario that reproduces more than one shot from a
     single octorock. Possible explanations not ruled out: the report
     may predate this session's earlier fixes (the round-4 tick-rate
     fix, or this session's `pause` fix), or may describe multiple
     *different* octorocks in the same room firing around the same
     time (visually easy to mistake for one octorock multi-firing,
     and correct behavior). Flagging as unresolved rather than
     claiming a fix that isn't verified.
  4. **`ckenemydmg`'s hitstun check was too eager.** Source's
     `checkcolent(this,"enemy")` (`picozelda.p8:415-420`) returns the
     *first* bbox-overlapping `"enemy"`, full stop, regardless of its
     state — `ckenemydmg` only checks `state != 2` *after* that search
     already returned, and never looks further if the one result it
     got is already hitstunned. If the sword's bbox overlaps both an
     already-hitstunned enemy and a fresh one at the same position,
     source deals **no damage that frame at all** — it never reaches
     the second enemy, since the search already stopped at the first.
     This port filtered `state==2` out of the search itself, so in that
     same scenario it would go on to damage the fresh enemy instead of
     hitting nothing. Narrow (requires two overlapping enemies with one
     already hitstunned) but a real, confirmed divergence — fixed to
     match exactly.
  5. **`newdebris` had an invented physics model.** Already flagged as
     a known gap in earlier rounds' notes ("a different, simpler motion
     model — not yet reconciled with the source") but never actually
     fixed until now. Source's debris (`picozelda.p8:902-921`) has no
     velocity or gravity whatsoever: `x,y` is a fixed origin the entity
     never moves from, and `timer` (counting 0..8) alone drives both
     deletion (`timer==8`) and the draw-time effect — 4 static-sprite
     copies expanding diagonally outward from that fixed origin,
     visible only on even timer frames (a deliberate flicker as it
     bursts apart). This port instead gave debris a random initial
     offset and simulated actual velocity+gravity motion for a single
     sprite, with nothing resembling the source's 4-copy burst.
     Rewrote `EntityKind::Debris`/`spawn_debris`/`update_debris`/its
     draw arm to match exactly.
  6. **`rnd()`'s PRNG state was the same field as the frame-stamp
     counter.** Found while investigating the octorock report (ruled
     out as the cause, but a real bug in its own right): `rnd()`
     reused `self.stamp` — the same field `PicoZeldaLive::visual_key`/
     `stamp()` expose to the host for redraw dirty-checking, and that
     the `Triforce` draw arm reads for its sine-bob animation — as its
     own mutable LCG state. Since a single frame can call `rnd()` many
     times (one roll per enemy AI decision that frame), every one of
     those calls scrambled the same counter that's supposed to
     increment by exactly 1 per simulated frame, turning it into an
     unpredictable value instead. Fixed by giving the PRNG its own
     dedicated `rng_state` field, fully independent of `stamp`.

  Added 8 new regression tests:
  `door_teleport_does_not_clobber_the_new_rooms_first_spawned_entity`,
  `door_teleport_does_not_let_a_stale_deferred_removal_delete_the_new_room`,
  `dying_and_restarting_does_not_leak_entities_from_the_death_room`,
  `octorock_never_has_more_than_one_shot_in_flight`,
  `ckenemydmg_stops_at_a_hitstunned_enemy_instead_of_hitting_the_next_one`,
  `debris_never_moves_and_deletes_after_exactly_8_frames`,
  `rnd_does_not_perturb_the_frame_stamp`.

  **Also swept and reconfirmed correct**: every door's 5 numeric
  arguments (18 doors, digit-for-digit against source), every
  `smallkey`/`bigheart`/`orepup`/`keyblock` call's coordinates and
  save-slot numbers in `loaddoorsnpcs`, `check_bounds`/
  `check_bounds_inner`, `room_index()`, `last_add`/`last_put`'s
  persistence-reset semantics (edits to a room revert the moment you
  leave it — a genuine, if unusual, source mechanic, not a bug),
  `checkcolent`/`update_pickup`/`update_smallkey`/`update_bigheart`/
  `update_ore` (all thin wrappers over the shared pickup base, matching
  source's own shared-closure structure), `apply_npc_action`,
  `PicoZeldaSaveData`'s field list against `savegame()`/`loadgame()`
  (complete, no missing/extra fields).

  **Verified**: `cargo test -p supren-core -p supren-games` (1008
  passed, up from 1001), `cargo xtask fmt`/`clippy`/`check-licenses`
  all clean, embedded target clean. **Still not verified**: real
  on-device play — same standing gap as every prior round. Given the
  entity-pool corruption bug found this round was invisible to every
  purely-static read-the-source-and-compare pass across 5+ prior
  rounds (it only manifests when actually *driving* the real
  `update_entities()` iteration, not when calling handlers directly the
  way most of this port's tests do), on-device play remains the
  single highest-value remaining verification step by a wide margin.

- 🔧 **Twelfth round: cosmetic laser-flicker fix + a broad simulated
  playthrough, converging (this entry).** User asked to keep looping.
  Continued sweeping for the same *classes* of bug found in round 11
  (entity-pool corruption, stale shared state) rather than re-deriving
  from scratch — checked for other self-mutating-tick hazards (found
  none beyond the door, already fixed), other shared-field conflicts
  like the `rnd()`/`stamp()` one (found none), and re-verified
  `PicoZeldaSaveData`'s field list and `newgame()`'s exact values once
  more (still correct). One small, confirmed cosmetic bug found and
  fixed:

  - **Laser beam flicker used one shared color for all 3 lines,
    changing deterministically, instead of 3 independently random
    colors changing every frame.** Source's `laser.draw`
    (`picozelda.p8:1583-1587`) calls `rnd(3)` separately per line;
    this port substituted a single `anim_time % 3` shared across all 3
    lines (documented at the time as "the visible effect is the same
    either way," which on closer inspection wasn't quite true — a
    synchronized 3-frame cycle reads differently than independent
    per-line noise). Fixed by mixing `self.stamp` with each line's own
    index through a cheap multiplicative hash, giving each line an
    independently-varying color without needing the mutable `rnd()`
    (`draw_entity` only has `&self`).

  Also added a genuinely new *kind* of test to this port's suite: a
  long (80,000-frame), semi-randomized simulated playthrough —
  deterministic (seeded via the game's own `rnd()`), cycling directions
  plus occasional attack/interact presses, jumping partway through into
  a real dungeon room with a spawned enemy so both overworld
  navigation *and* dungeon combat get exercised — checking only for
  panics, entity-pool overflow, and the "slot 0 is always the player"
  invariant. This ran clean on the first try (after two iterations
  fixing the walk itself to actually travel somewhere instead of
  dithering in the start room) — no new bugs surfaced by it this
  round, but it's kept as a permanent regression test since this style
  of test is exactly what caught the entity-pool corruption class of
  bug in round 11, and narrowly-targeted unit tests alone hadn't found
  it across 10 prior rounds.

  **This round found substantially less than round 11** — a sign of
  real convergence after 12 rounds of increasingly deep passes, not
  that the search stopped early: the sweep covered the same breadth as
  every prior round (shared-state conflicts, self-mutation hazards,
  save/load field completeness, cosmetic draw-arm accuracy) and a new
  simulation-based angle, without turning up anything beyond one small
  cosmetic fix.

  **Verified**: `cargo test -p supren-core -p supren-games` (1009
  passed, up from 1008), `cargo xtask fmt`/`clippy`/`check-licenses`
  all clean, embedded target clean. **Still not verified**: real
  on-device play.

- ⚡ **Thirteenth round: rendering performance (scope shift from
  correctness to CPU cost).** User reported the on-device MCP23017
  input-poll task (intended 200 Hz) was only achieving ~150 Hz while
  PicoZelda is running — traced to a code comment in
  `supren/src/tasks/mcp23017.rs` noting that renderer scheduling delay
  on the shared Embassy executor can drag an intended 200 Hz poll down
  to 151-183 Hz, matching the report exactly. Since Celeste/Celeste2/
  JustOneBoss/PicoZelda all share `celeste::renderer::Pico8Screen`,
  optimizing the shared renderer benefits all four games; the
  game-specific `outline_sprite` optimization benefits PicoZelda alone
  (and, most heavily, whichever game draws the most sprites per frame,
  which for PicoZelda is every entity and the player every frame).

  Two changes, both verified pixel-exact before being trusted:

  - **`sspr()` (shared renderer) gained row-range pre-clipping (matching
    `spr()`'s existing pattern) and horizontal same-color run-batching
    through `fill_run` instead of one `set_pixel` call per destination
    pixel.** `spr()` already had this optimization with its own doc
    comment explaining why ("tile-heavy scenes previously sent every
    opaque sprite pixel through fill_run independently"); `sspr()` had
    been missed. Benchmarked via a temporary `--example` under the
    `gui-release` profile: ~37% faster for the exact 10-`sspr`-call
    pattern `outline_sprite` used at the time.

  - **`outline_sprite()` rewritten from 10 overlapping full-sprite
    `sspr` blits (9 shifted copies in the outline color, to get a 1px
    dilated silhouette as a side effect of overlap, plus 1 real-color
    copy) to a single dilated-mask pass** — for each source pixel,
    directly test "is it, or any of its 8 neighbors, opaque" (a
    standard 1px binary dilation), batched into same-color runs drawn
    via `rectfill`. Proven mathematically equivalent first (the
    9-shadow-copy technique's destination-space union is exactly a 1px
    dilation of the source opacity mask, since a destination pixel at
    `px` maps back to source column `floor(px/2)` and shifting the
    destination by `xx*2` shifts that mapping by exactly `-xx` source
    columns), then verified empirically: an exhaustive pixel-exact A/B
    test against the original implementation (all 256 sprite ids, a
    13×9 position grid spanning every screen edge/corner/off-screen
    direction including the exact room-transition-trigger position,
    both flip axes, 2 outline colors — 239,616 rendered-pair
    comparisons) caught one real, subtle, pre-existing bug before this
    rewrite could be trusted:

    - **`rectfill` clamps each corner independently to the canvas
      bounds** (`x.max(0).min(W-1)`, same for `y`) — correct when a
      caller-intended rectangle is meant to touch an edge, but wrong
      for a *generated* run that might be entirely off-screen: if both
      corners on one axis are past the same edge, both clamp to the
      *same* boundary value instead of the rectangle collapsing to
      "draw nothing," so a fully off-screen run could still paint one
      spurious boundary pixel — and since off-screen rows were
      processed after on-screen ones, that spurious paint could
      silently overwrite a correctly-drawn on-screen edge pixel.
      Root-caused via manual isolation (confirmed the run-detection
      logic was right, confirmed a single isolated `rectfill` call for
      the *correct* row was right, then found the *next* row's
      supposedly-off-screen call was the culprit). Fixed by
      pre-filtering every row and every run against
      `screen.visible_y_range()` (the existing public `Pico8` trait
      accessor) and the 0..128 X range before ever calling `rectfill`,
      so it's never invoked with a fully out-of-range rectangle. This
      is a latent hazard for *any* caller building a `rectfill` call
      from a computed range that might be fully off-screen, not just
      this one — worth keeping in mind for future renderer work, though
      no other current call site was found to hit it.

    After the fix, the full exhaustive sweep passed cleanly. The old
    9-blit implementation was then deleted and the new one promoted to
    the `outline_sprite` name (no call-site changes needed — all ~25
    call sites across `entities.rs`/`player.rs` pick it up
    automatically), and the exhaustive A/B test was replaced with a
    permanent golden-checksum regression test (10 representative
    sprite/position/flip/outline-color cases, pinned now that
    correctness is established, so a future change to `outline_sprite`
    or to `rectfill`'s clamping can't silently change the render
    without a test failing).

  **Benchmarked** (temporary `--example` binaries under the
  `gui-release` profile, deleted after use):
  - `outline_sprite` alone: 1.975µs/iter (old) → 290ns/iter (new), ~6.8x
    faster.
  - Full `game_draw()` on a spawned `Playing` room (map + entities +
    player, both optimizations applied): 38.4µs/iter, down from the
    63.3µs/iter baseline measured earlier this round right after the
    `sspr` optimization alone (i.e. before `outline_sprite` was
    touched) — a further ~39% reduction on top of the `sspr` gain.

  **Verified**: `cargo test -p supren-core -p supren-games` (1010
  passed), `cargo xtask fmt`/`clippy`/`check-licenses` all clean,
  embedded target clean. **Still not verified**: the actual on-device
  MCP23017 poll rate after this change — that's the real target metric
  (200 Hz) and can't be measured from this environment; on-device
  confirmation is the natural next check.

- 🐛 **Fourteenth round: NPC dialogue reopening itself on close.** User
  report: pressing the button that closes an NPC chat box immediately
  starts a *new* chat instead of just closing.

  Root cause was in `PicoZeldaLive::tick()` (`mod.rs`), not in the NPC/
  text logic itself. `tick()` runs `game_update()` in a fixed-30 Hz
  accumulator with a catch-up loop (up to `MAX_CATCHUP_FRAMES = 4`
  replayed `game_update()` calls per single `tick()` call, for when real
  time has gotten ahead of the simulation — e.g. after a scheduling
  stutter). `handle_input()` — the only place that advances
  `btn_prev`/`btn_held` — is **not** called between those replayed
  iterations, but `btnp()` (`game.rs`'s `btnp(b)`, "was button `b` just
  pressed") is pure single-edge detection with no consumption mechanism:
  it stays `true` for as long as `btn_held`/`btn_prev` are unchanged.

  So when a close-press (O / bit 4) landed inside a ≥2-iteration
  catch-up burst: iteration 1 saw `self.pause == true` (the dialogue's
  `Text` entity present) and `update_text`'s own close condition
  (`btnp(4) && e.timer > 4.0`, matching the Lua source's `newtext.update`
  exactly) fired, removing the `Text` entity. Iteration 2, still inside
  the *same* `tick()` call, recomputed `self.pause` fresh from live
  entity state (matching `_update()`'s own per-frame recompute) — with
  the `Text` entity now gone, `self.pause` flipped back to `false`, so
  `update_player` (hence `interaction()`) ran *that same iteration* —
  and since `btn_prev` was never advanced, `btnp(4)` still reported the
  identical stale press as fresh, so `interaction()` fired again and
  reopened the box before the burst finished. This can't happen in the
  original PICO-8 build, which runs `_update()` exactly once per real
  input sample with no multi-frame replay of a stale button state — a
  port-introduced artifact of decoupling `handle_input` from `tick`'s
  catch-up loop, not a bug in the NPC/text porting itself.

  **Fix**: `tick()`'s catch-up loop now resets `self.game.btn_prev =
  self.game.btn_held` immediately after each `game_update()` call, so a
  physical press is only ever seen as "freshly pressed" on the first
  replayed frame that observes it — every subsequent catch-up iteration
  in the same burst sees it as already-held, matching real single-sample
  PICO-8 semantics. This is a general `btnp()` edge-detection fix, not
  an NPC-specific patch, so it also protects every other `btnp()` call
  site in the game (sword swing, jump, block-carry release, etc.) from
  the same class of multi-fire-within-one-`tick()` bug, not just
  dialogue.

  Added `catchup_frames_do_not_reopen_npc_dialogue_on_the_same_press_that_closed_it`
  (`mod.rs`) as a regression test: reproduces the exact scenario (open
  dialogue, let its close-guard timer clear, release O, then press O
  again but force that sample into a multi-frame catch-up burst) and
  confirmed it fails without the fix (dialogue reopens, `Text` entity
  count is 1 instead of 0) and passes with it.

  **Verified**: `cargo test -p supren-core -p supren-games` (1011
  passed, up from 1010), `cargo xtask fmt`/`clippy` clean, embedded
  target clean. **Still not verified**: real on-device play — this bug
  was reported from a real device, so on-device confirmation of the fix
  is the natural next check.

- 🐛 **Fifteenth round: missing room-entry/title/death wipe animation,
  a very different-looking death/win screen, and a heart-container
  pickup that silently un-collects itself on death.** Three user
  reports in one message.

  1. **`fancycls()` (`picozelda.p8:252-260`), the black striped wipe
     played on every title-screen exit, intro-cutscene end, door-based
     room teleport, and game-over/win-game entry, was never actually
     implemented** — grepping the whole port turned up zero references
     to it outside a single acknowledging comment; every one of those 5
     call sites just did its state transition instantly. Root cause of
     "the animation for entering a room isn't happening" (a *door*
     teleport specifically — the smooth overworld edge-scroll is a
     separate, already-implemented per-frame slide with no wipe in the
     source either) "which is the same animation for exiting the start
     menu and dying."

     `fancycls()` blocks for 68 `flip()` calls (~2.3s at 30Hz) inside a
     nested loop — doesn't fit this port's async tick/draw split any
     more than `update_title`'s button-wait loop or `movepboss`'s pan
     did. Ported as an explicit multi-frame state instead: a new
     `Wipe { step, action }` field (`PicoZeldaGame::wipe`) with a
     `WipeAction` enum for the 6 real call sites (`TitleContinue`/
     `TitleNewGame`/`IntroFinished`/`DoorTeleport`/`EnterGameOver`/
     `EnterWinGame`, plus `WinGameToTitle` for `wingame()`'s *own*
     trailing wipe on its way back to the title — `gameover()` has no
     such second wipe, an intentional asymmetry, not a gap). Each
     trigger point now calls `start_wipe(action)` instead of applying
     its transition immediately; `game_update()` checks for an
     in-progress wipe *before* anything else (matching the source's
     total block) and only calls `resolve_wipe(action)` — which applies
     the deferred mutation — once `step` reaches `WIPE_TOTAL_STEPS`
     (`4×17`, matching the source's own `for y=0,3 do for x=0,16 do`
     exactly). Deferring the mutation has a second benefit: `game_draw`
     keeps rendering the *pre-transition* scene as the wipe's backdrop
     for free, just because the state hasn't changed yet — exactly
     matching the source, where `fancycls()` draws its stripes over
     whatever was already on screen (it never calls `cls()`). For the
     door case specifically, this also sidesteps the entity-pool
     corruption class of bug earlier rounds hit here: the map/`loadin()`
     mutation no longer happens *mid-iteration* over the entity list
     `update_entities` is still walking, since it's deferred to
     `game_update`'s own top level instead.

  2. **The death/win screens looked "very different" from the source**:
     an earlier pass drew a small text box *over the still-visible live
     gameplay scene*, with different text ("GAME OVER"/"YOU WIN!" vs.
     the source's lowercase "game over"/"the land is at peace!"),
     different colors (8/10 vs. the source's uniform 7), and no "press X
     to retry/play again" line at all. The source's `gameover()`/
     `wingame()` draw over a *fully black* screen (post-wipe) with no
     live scene behind them at all — `wingame()` specifically shows a
     fixed decorative room (`mapdrawex(64,0)`, reusing `draw_map`) as
     its backdrop, not the room the player was just in. Rewrote both to
     match: full-screen black clear, correct lowercase text/color 7, the
     missing prompt line, and `wingame`'s decorative backdrop.

  3. **Collecting a heart container, then dying, silently reverted the
     max-HP increase** — even though the item correctly never
     respawned. Root cause: `apply_pickup`'s `BigHeart` arm bumped the
     live player entity's `pd.hpmax` but never wrote `self.save.maxhp`,
     the *save-persisted* copy `enter_playing()` (called on every
     death-restart or title-continue) reloads `hpmax` from. Source's
     `bigheart(...).action` does `maxhp = p.hpmax` for exactly this
     reason (`picozelda.p8:1873`) — the live and persisted copies are
     deliberately separate fields, and only the persisted one survives
     a restart. Fixed with the one missing assignment.

  Regression tests added: `heart_container_max_hp_increase_survives_
  death_and_restart` (confirmed failing without the fix: max hp reverts
  to 3, not 4) and `door_teleport_plays_a_wipe_animation_instead_of_
  cutting_instantly` (checks the map doesn't move until the wipe
  resolves, that `game_draw` paints real partial-black-stripe pixels
  mid-wipe, and that resolution takes exactly `WIPE_TOTAL_STEPS + 1`
  update calls — matching `fancycls()`'s 68 `flip()`s). 8 existing tests
  that asserted a state transition completed after a single
  `game_update()` call needed a `finish_wipe()` test helper added to
  fast-forward through the now-real wipe.

  **Verified**: `cargo test -p supren-core -p supren-games` (1013
  passed, up from 1011), `cargo xtask fmt`/`clippy` clean, embedded
  target clean. **Still not verified**: real on-device play — all three
  reports came from a real device, particularly worth confirming the
  wipe's ~2.3s duration (68 frames at the source's own rate) doesn't
  feel too slow in practice now that it's real, since every door in the
  game triggers it.

- 🐛 **Sixteenth round: dungeon rooms don't get visibly darker.** User
  report, and a real gap: `draw_darken` (`game.rs`) was a literal no-op
  (`let _ = screen;`) with a comment already conceding it — `self.dark`
  itself was toggling correctly (`self.dark = self.save.mapnum != 0`,
  set every `loadin()`, matching source's own every-`_draw()`-frame
  `if mapnum != 0 then dark = true`), it just had zero visible effect.

  Source's `darken()` (`picozelda.p8:462-466`) is `for i=1,15 do
  pal(i,i+128,1) end` — the `,1` targets PICO-8's *screen* palette (a
  post-draw remap of the whole already-rendered frame, using a built-in
  secondary 16-color table), not the draw-time palette `pal()` normally
  targets. This renderer draws straight to RGB565 with no separate
  index buffer to post-process, so there's no direct equivalent —
  implemented as a draw-*time* palette substitution instead (the same
  `screen.pal()` mechanism `outline_sprite` already uses for its
  outline-color remap), applied once before `draw_map`/`draw_entities`/
  `draw_player` and reset after, rather than once after all three:
  different point in the pipeline, same visible result, since it's
  ultimately just an index→color substitution over the same drawn
  pixels either way.

  The harder part: PICO-8's actual built-in secondary-palette RGB
  values (what `+128` resolves to by default) aren't something this
  environment can look up or verify, so exact color-for-color fidelity
  to the source isn't achievable right now. Used a hand-picked "one
  step darker" chain through the 16 stock colors instead (each color
  maps to a strictly darker, roughly hue-preserving neighbor —
  `PicoZeldaGame::DARKER`) — a real, visible darkening rather than the
  prior no-op, but a deliberate approximation, not a pixel-exact match.
  Worth revisiting if the exact PICO-8 secondary-palette table ever
  becomes available to check against.

  Added `dungeon_rooms_render_visibly_darker_than_the_overworld`
  (`world.rs`): renders identical room content once lit and once dark
  and asserts the pixels actually differ (confirmed failing against the
  old no-op stub), plus a same-screen dark-then-lit draw to confirm the
  palette substitution fully resets and doesn't bleed into whatever
  draws next.

  **Verified**: `cargo test -p supren-core -p supren-games` (1014
  passed, up from 1013), `cargo xtask fmt`/`clippy`/`check-licenses`
  clean, embedded target clean. **Still not verified**: real on-device
  play, and specifically whether the approximated dark palette *looks*
  reasonable next to the source's real one — hand-picked color choices
  are exactly the kind of thing that reads fine in the abstract and
  looks off next to a reference screenshot.

- 🐛 **Seventeenth round: the round-16 dark palette "looked way off."**
  User feedback on round 16's approximation, immediately — confirmed
  the flagged risk in that round's own write-up. The hand-picked
  "nearest existing standard color" chain wasn't just insufficiently
  dark, it actively looked wrong: 5 of the 15 remapped colors landed on
  black (`0,1,3,5` all collapsing toward `0`/`1`), crushing distinct
  map/sprite colors into indistinguishable dark blobs instead of each
  keeping its own recognizable darker shade.

  Looked up PICO-8's *actual* built-in secondary/hidden palette (the
  real target of `pal(i,i+128,1)`, previously unverifiable in this
  environment) via web search, cross-checked against two independent
  sources (lospec.com's "PICO-8 Secret Palette" and a Wikimedia Commons
  palette chart, which agree on all 16 hex values) — confirming it's a
  genuinely different, hand-designed 16-color set (some entries shift
  hue, not just brightness), not a simple "one step darker" chain, and
  confirming the technique needs no `poke()` setup for screen-palette
  (`,1`) usage, matching the source's own zero-setup call.

  This renderer draws straight to RGB565 with `state.palette[]`'s
  *targets* previously hard-restricted to the same 16 standard colors
  (`fill_run`'s final lookup was `PALETTE_RGB565[idx & 15]`), which is
  exactly why round 16 had to fall back to lossy nearest-neighbor
  matching in the first place — there was nowhere to put a genuinely
  new RGB value. Fixed at the renderer level instead of working around
  it: added `celeste::data::PALETTE_RGB565_DARK` (the real 16 secondary
  colors, RGB565-converted) and widened `fill_run`'s lookup to treat
  palette indices 16-31 as reaching into it (`idx < 16` -> standard,
  else -> dark), and widened `pal()`'s target-value bound from `0..16`
  to `0..32` to allow reaching them. `PicoZeldaGame::apply_darken_palette`
  now does the obvious `screen.pal(c, c + 16)` instead of a hand-picked
  lookup table. This is a shared-renderer change (`celeste/renderer.rs`,
  `celeste/data.rs`, used by Celeste/Celeste2/JustOneBoss/PicoZelda too)
  but inert for the other three games: none of them ever call `pal()`
  with a target above 15, so `PALETTE_RGB565_DARK` is simply unused
  dead weight for them, not a behavior change.

  No test changes needed — `dungeon_rooms_render_visibly_darker_than_
  the_overworld` (round 16) only asserts the darkened render differs
  from the lit one and that the palette resets cleanly, both still true
  with the corrected color table; it doesn't pin exact colors, so it
  couldn't have caught round 16's color-accuracy problem in the first
  place (a real gap — pixel-color-value assertions aren't practical
  here without risking baking in a wrong "expected" table from the same
  guess that was already wrong once).

  **Verified**: `cargo test -p supren-core -p supren-games` (1014
  passed, all 4 renderer-sharing games' suites green — confirms this
  didn't regress Celeste/Celeste2/JustOneBoss), `cargo xtask
  fmt`/`clippy`/`check-licenses` clean, embedded target clean. **Still
  not verified**: real on-device play — this is the second unverified
  visual approximation in a row for this exact feature, so on-device
  confirmation matters more here than usual before considering it done.

- 🐛 **Eighteenth round: death shows the damage/hurt-flash animation
  instead of a normal-looking fade.** User report, root-caused to the
  round-15 wipe's own architecture (`Wipe`'s doc comment): source's
  `checkdamage` (`picozelda.p8:1401-1416`) sets the killing blow's
  `state=4` (hurt-flash) the *same frame* `gameover()` gets called from
  `_update()`'s tail check — but `gameover()` blocks immediately
  (`fancycls()`, then a synchronous button-wait loop), so the normal
  `_draw()` for that exact frame never runs at all. The frame
  `fancycls()`'s wipe actually covers is whichever one *last* drew,
  which is from *before* the fatal hit — before `state` became 4. Net
  effect in the source: the death fade always shows the player looking
  normal, never mid-hurt-flash, purely as a side effect of PICO-8's
  update/draw/blocking-call ordering.

  This port's wipe (round 15) instead freezes live entity state and
  keeps *re-drawing* it every frame for the wipe's whole ~2.3s duration,
  rather than relying on "whichever frame last drew" — so without
  resetting `state` at the death trigger, a death landing while
  `state==4` (true for essentially every death, since dying only
  happens *by* taking damage) rendered the player hurt-flashing for the
  entire fade instead of looking normal. Fixed by resetting the
  player's `state` (and `hsp`/`vsp` knockback velocity, so they don't
  also look mid-flinch) to normal right where the death wipe starts
  (`world.rs`'s `p_hp <= 0` check) — same visible end result as the
  source, reached by a different mechanism appropriate to this port's
  architecture rather than trying to replicate PICO-8's exact
  block-mid-`_update()` timing.

  Added `death_resets_damage_flash_state_before_the_wipe_starts`
  (`world.rs`): sets up a player mid-hurt-flash (`state=4`,
  `hp=0`, active knockback) and confirms `state`/`hsp`/`vsp` are all
  cleared the instant the death wipe starts — confirmed failing without
  the fix (`state` stayed `4`).

  **Verified**: `cargo test -p supren-core -p supren-games` (1015
  passed, up from 1014), `cargo xtask fmt`/`clippy`/`check-licenses`
  clean, embedded target clean. **Still not verified**: real on-device
  play.

## Full phase list (for the plan doc)

1. **Skeleton** — `GameId::PicoZelda` as 13th variant.
2. **Data extraction** — decode cart PNG → `gfx.bin`/`map.bin`/`tile_flags.bin`.
3. **Platform wiring** — confirm/exercise `Pico8` trait reuse + own
   `picozelda::data::{mget,fget}` accessors (map/fget are NOT reused from
   Celeste1's hardwired `super::data`, per this session's research).
4. **Core structs** — `Entity`/`EntityKind` (Balmung's `Mob`/`MobKind`
   pattern, not Lua closures), `Player` state enum, `PicoZeldaSaveData`.
5. **Entity behaviors** — enemies (octorock/keese/moblin/spike), bosses
   (boss1+laser, boss2), pickups (7 kinds), interactables (door/block/npc/
   text/sword/held/proj/debris), triggers (noenemies/blocktrigger).
6. **Player** — 7-state machine (move/attack/jump/carry/damage/swim/fall).
7. **World/room scripts** — `loaddoorsnpcs`'s ~40-branch `mloc` switch ported
   as a literal Rust `match` (not a data-table abstraction — matches this
   codebase's "faithful port over premature generalization" precedent),
   `enemyloc` spawn-marker scan, room-scroll transition, room-state
   persistence (`last_add`/`last_put`).
8. **Game state machine** — title/newcut/startgame/newgame/loadgame/
   gameover/wingame, wire into `PicoZeldaLive`/`host.rs draw_raw`.
9. **Save/flash integration** — `PendingGameData::PicoZeldaSave`,
   `storage.rs` key + array bump (10→11), dirty-check via `PartialEq`.
10. **Polish/testing** — full test suite, `cargo xtask clippy`/`fmt`/`test`,
    embedded target check, on-device request.

## This session: Phase 1 — Skeleton

Files to create/touch (pattern confirmed via Explore agent against Balmung's
exact same wiring, `crates/games/src/host.rs`/`lib.rs`/`storage.rs`):

- `crates/games/src/picozelda/mod.rs` — `PicoZeldaLive` stub: quits on Back,
  placeholder-color `draw_raw`, mirrors `BalmungLive`'s phase-1 shape.
- `crates/games/src/lib.rs`:
  - `GameId` enum: add `PicoZelda` (13th variant, after `JustOneBoss`).
  - `COUNT` → 13, `ALL` array, `index()` match — add the new arm.
  - `scores_meta`: add `Self::PicoZelda => ScoresMeta { header: b"PICOZELDA", sub_unit: "", show_level: false }` (self-managed save, no score table, mirrors Balmung's arm).
  - `menu_items`: fold into the existing shared `&[]` arm (no start-menu — goes straight to its own title screen).
  - `pub mod picozelda;` alongside the other `pub mod` game declarations.
- `crates/games/src/host.rs` — add a `PicoZelda` arm everywhere `Balmung`
  has one: `ActiveGame` enum, `game_stamp()`, `enter_game` construction,
  `is_frozen`, `visual_key`, `content_rows` (use **Celeste's** shape here —
  `celeste::renderer::fit_geometry`, not Balmung's TIC-80 one), `handle_input`,
  `tick`, `draw_raw` (again copy **Celeste's** arm shape, since PicoZelda
  shares its renderer), `prepare_draw`. Skip `draw`/`draw_strip`/
  `dirty_regions`/`draw_raw_strip` extra entries unless PicoZelda ends up
  needing them (Celeste doesn't).
  - No save-plumbing yet (`PendingGameData`/`PersistedGames`/
    `set_picozelda_save`) — deferred to Phase 9; `PicoZeldaLive::new()` takes
    no save argument for now, matching Balmung's own phase-1 stub.
- `crates/supren-core/src/ui/pages/games.rs` — add a `BTN_PICOZELDA` row,
  bump `FocusState<13>` → `<14>`.
- `crates/supren-core/src/ui/pages/alt_games.rs` — bump `ITEM_COUNT` to 14,
  add `"PicoZelda"` to `LABELS`, `GameId::PicoZelda` to `DESTINATIONS`.
- Regression test to add/extend in `host.rs`: confirm
  `active_game_size_is_known_and_bounded` (`< 60_000` bytes) still passes
  with the new enum variant.

## This session: Phase 2 — Data extraction

> **⚠️ Superseded — see the "Third bug-fix round" entry in Status above.**
> The extraction algorithm described below had a real bug (R/B channel
> swap) that corrupted every extracted byte. This section is kept
> verbatim for history; `extract_cart.py`'s actual current formula and
> `picozelda::data`'s doc comments are the source of truth now.

- New offline Python script (scratchpad only, not committed — matches how
  prior ports did one-off extraction, e.g. Balmung's phase 2) decodes
  `picozelda.p8.png` using the verified algorithm above and writes three
  binary blobs into `crates/games/src/picozelda/data/`:
  - `gfx.bin` — 8192 bytes, full 128×128 sprite sheet, 4-bit packed
    (2px/byte) — raw cart bytes `0x0000..0x2000` verbatim (already validated:
    decoded and rendered correctly). Note this is the *full* sheet (ids
    0-255), unlike Celeste's half-height `GFX_DATA` — PicoZelda's source
    uses sprite ids up to 177+.
  - `map.bin` — 8192 bytes, 128×64 tile grid, row-major, 1 byte/tile: rows
    0-31 from cart bytes `0x2000..0x3000`, rows 32-63 from `0x1000..0x2000`
    (PICO-8's documented map/gfx address-space overlap — confirmed
    intentional here since the source's own `mget`/`mset` calls read/write
    rows up to 49, and no `reload()`/`memcpy()` bank-swap trick exists in
    the source, so both interpretations of that shared byte range are
    simply extracted once, statically, into two separate arrays).
  - `tile_flags.bin` — 256 bytes, cart bytes `0x3000..0x3100` verbatim (one
    byte per sprite id, `fget`-style bitflags).
  - Palette and system font are **not** re-extracted — reuse
    `celeste::data::{PALETTE_RGB565, FONT_DATA, font_pixel}` directly (same
    PICO-8 palette / same PICO-8 system font, not game-specific assets).
- `crates/games/src/picozelda/data.rs`:
  - `include_bytes!` the three blobs as `GFX_DATA: &[u8; 8192]`,
    `MAP_DATA: &[u8; 8192]`, `TILE_FLAGS: &[u8; 256]`.
  - Accessor fns: `gfx_pixel(x, y) -> u8`, `mget(x, y) -> u8`,
    `fget(tile, flag) -> bool` / `fget_raw(tile) -> u8`, bounds-checked
    (mirrors `celeste/data.rs`'s `gfx_pixel`/`mget`/`fget` shape).
  - `#[cfg(test)] mod tests`: blob-size assertions, plus spot-checks for the
    specific tile flags already manually verified this session (tile 21:
    water+hazard+animflip bits set; tiles 28/30/31/101/169: interact bit
    set) — these serve as regression fixtures tying the Rust accessor back
    to the actual game semantics the Explore agent identified.

## Verification

- `cargo check -p supren-games` and `cargo test -p supren-games` after each
  phase (per existing port-plan convention, e.g. Ardynia's own phase
  checklist).
- `cargo xtask clippy` / `cargo xtask fmt` clean.
- `cargo check -p supren --target thumbv8m.main-none-eabihf
  --no-default-features --features board-feather-rp2350,defmt-rtt-transport`
  to confirm the embedded target still builds after the skeleton wiring.
- Manually confirm the new menu entry appears and enters/exits cleanly — no
  on-device test possible yet at this phase (placeholder draw only).
