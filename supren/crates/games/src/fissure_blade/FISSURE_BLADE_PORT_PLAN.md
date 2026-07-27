# Fissure Blade — Port Plan

## Source

- **PICO-8 Lua**: `FOSS-games-source/todo/Fissure Blade - Full Source Code/`
  — both `fissureblade.p8` (text export) and `fissure_blade.p8.png` (a
  later, complete cart image). **Use the PNG for gfx/map/flags — see
  "Data provenance" below, this is not optional.** ~1,900 real Lua lines
  across `main.lua`, `player.lua`, `maps.lua`, `npcs.lua`, `cutscenes.lua`,
  `bosses.lua`, `game_utils.lua`, `engine/*.lua`. `engine/extras.lua` and
  `possibleTokenSaves.txt` are the author's own dead-code/scratch files
  (`extras.lua`'s own header comment says as much), not real source.
- **Author**: Abhi Sundu
- **Genre**: Single-screen, room-based, top-down Zelda-like boss-rush
  action game — 4-directional melee/ranged combat, checkpoints, three
  multi-attack bosses, a two-phase finale, light dialogue/cutscenes.

## Data provenance — read this before touching `data.rs`

The `.p8` text export's map is **missing two boss encounters**: tile
value 44 (wizard-boss trigger) and tile value 60 (first sword-boss
trigger) do not occur anywhere in its `__map__`/`__gfx__` sections —
confirmed via a raw byte-frequency count over the whole section, not a
decode bug. `bosses.lua` fully implements both `wizard_boss` and
`sword_boss_phase1`, but the shipped `.p8` text export's level has no
tile that ever calls them: dead code in that exact cart, most likely
because it's a work-in-progress export (it was sitting in a `todo/`
folder).

The user supplied `fissure_blade.p8.png` as a fresher cart image.
Decoding it (PICO-8's PNG pixel-bit-packing: `byte = (B&3) | (G&3)<<2 |
(R&3)<<4 | (A&3)<<6` per pixel) and cross-checking:

- **Map**: has both missing triggers, plus more NPCs (14 vs 6) and
  checkpoints (6 vs 3) — a later, complete build.
- **Gfx**: ~27% of sprite-sheet bytes differ (touched-up art).
- **Sprite flags**: byte-identical between both carts.
- **Code**: the PNG's compressed code section (`0x4300..0x8000`, PICO-8's
  `pxa` format — decoded via a literal Python port of Lexaloffle's own
  reference `pxa_decompress`,
  <https://github.com/dansanderson/lexaloffle/blob/main/pxa_compress_snippets.c>,
  since the locally-available `picotool` checkout never implemented the
  post-0.2.0 `pxa` format, only the older `:c:` one) decompresses to
  **byte-identical** Lua source vs. the unpacked `.lua` tabs concatenated
  in `#include` order — the only diff was blank-line/EOF artifacts from a
  naive `cat`, not real content.

Conclusion: **the `.lua` tabs are the correct, complete, and final source
for all game *logic*** (nothing to reconcile there) — only the binary
gfx/map/flags blobs must come from the PNG, not the `.p8` text file's
own (incomplete) copies. `data.rs`'s own module doc repeats this; if the
data ever needs re-extracting, the extraction + `pxa_decompress` scripts
were scratch Python (not committed — same as this project's other ports'
one-off `extract_data.py` scripts) and would need to be rewritten from
this doc's description if that ever comes up again.

## Game Overview

World is a static 128×64-tile map split into 16×16-tile rooms (8×4 grid),
scrolled one room at a time on screen-edge exit — mechanically the same
as Celeste Classic's room system, generalized to all four directions.
Player: 4-directional movement, a 2-hit melee slash combo, a charged
ranged shot gated by ammo (refilled by landing melee hits on the current
boss), a dash with i-frames and an afterimage trail, a charged heal (3
charges, refilled at checkpoints), water tiles that instant-kill unless
dashing through. Checkpoints save HP/heal-charges/position; death
respawns at the last checkpoint. Three bosses — a mechanical ape
(dhriti), a teleporting wizard (shriv), and a sword-wielding finale boss
(vishwa) fought twice — each cycle round-robin through a fixed list of
attack "coroutines": PICO-8 functions that repeatedly `yield(n)` to
choreograph timed charge→telegraph→strike→cooldown sequences. NPC tiles
trigger one-shot dialogue; a shared typewriter-text cutscene system
drives the finale's two dialogue scenes and an ending montage. A single
global normal/easy difficulty toggle (PICO-8 `menuitem()`) scales damage
and a few attack timings, and is not persisted (per-run only).

## Deliberate deviation planned for the menu/integration phase

**Difficulty toggle should NOT stay as hidden as the source's own
`menuitem()`** (a single pause-menu line the player must think to open
and click, easy to never notice exists). User's explicit request: make
it easier to find/change than the source's own UX — surface it
somewhere more discoverable in this port's own menu/pause-overlay
(Phase 11's job, once `pico8::menu`/pause-overlay integration lands).
Not a fidelity concern (`Difficulty` itself — normal/easy, per-run,
unpersisted — stays exactly as the source defines it) — this is purely
about *how the player reaches the toggle*, a conscious, disclosed
deviation like the earlier Blood Moon delete-bar color change, not a
silent one.

## Known judgment calls requiring on-device verification

**`engine/physics.lua`'s `map_collision(x, y, flag)` solid-tile check
(ported in `entity.rs`'s `map_collision`/`update_physics`)**: every call
site in the source omits the `flag` argument, so it's always `nil`
inside `map_collision`, forwarded as `fget(map_ind, flag)`. This is
genuinely ambiguous — PICO-8's documented behavior for an *omitted* flag
is "return the whole bitfield," and since Lua treats `0` as truthy (only
`nil`/`false` are falsy — verified empirically with a local `lua`
interpreter), a literal "nil forwarded = omitted = bitfield" reading
would make *every* tile register as "hit," freezing the player
permanently. That can't be right for a real, released, playable game.
Ported instead as: **bit 0 (the module's own "flag 1", "solid for any
reason") is the effective default** — i.e. as if every call site passed
`flag = 0` explicitly. Reasoning (all in `entity.rs`'s `map_collision`
doc comment too): PICO-8's real C `fget` almost certainly distinguishes
"argument slot present" (`lua_gettop`) from "argument value is nil" —
since `map_collision` always forwards exactly two syntactic arguments to
`fget` regardless of whether `flag` holds a number or nil, the slot *is*
present, so it likely takes the boolean branch and coerces nil to `0`
(the standard `luaL_optinteger` idiom). This reading is also the only
one consistent with the module's own doc comment ("flag 1 is solid",
"flag 1+2 is water") and the actual tile-flag data (5 sprites flag-1-only,
6 flag-3 "solid water", 117 flag-0 walkable — a real, intentional
distinction, not decoration). **Not yet confirmed against real
hardware/PICO-8** — if wrong, it will show up unmistakably as either
"walks through walls" or "frozen, can't move" on first playtest;
revisit then.

The y-axis collision check in the same function probes the *identical*
point twice (`hit_left_vert`/`hit_right_vert` both read `gm.x, gm.y +
y_size*dy`) — almost certainly a copy-paste bug (the x-axis check
genuinely probes two different points) — but ported verbatim per the
1:1 requirement, with a comment flagging it. Net effect: the y-axis
check only ever tests one side, not two. Do not silently fix.

## Architecture Decisions

### Reuse `pico8/` as-is

`crate::pico8::{Pico8, renderer, math, menu}` already covers every
primitive this game's engine layer needs — no changes required.

### Boss attack choreography: a flat per-boss step machine, not a promise pool

`just_one_boss/promise.rs`'s flattened promise pool exists for *dynamic*
graph construction (runtime-branching attack chains, cross-entity cancel
propagation) that Fissure Blade's bosses don't need — `state_selector`
just round-robins a static, comma-separated attack list, and every attack
body is a single straight-line Lua function with at most two nested
loops. Model each boss on `blood_moon/bosses.rs`'s `state: i32` +
countdown-timer pattern instead: a `step: u8` + `wait: i32` per attack,
advanced by one `match` per attack, with named loop-counter fields
mirroring the Lua `for`-loop upvalues directly (nothing here nests more
than two loops deep).

### Room/world: Celeste's `load_room`/`next_room`, not Ardynia's `TileRoom`

`maps.lua`'s `map_x`/`map_y` + `player.lua`'s `map_entry_exit` are
functionally identical to Celeste's own room system, just generalized
from 2 directions to 4 — no RLE compression or per-room persistent
trigger state needed (Ardynia's `TileRoom` solves a different problem).
One wrinkle: `pre_read_map()` is a **one-time global pass** (not
per-room) caching special tiles and overwriting them with a
zone-dependent background-fill tile (`data::background_fill_tile`,
already ported) — port as `map.rs::precompute_special_tiles()`, run once
at game-init, not per room-load.

### Save data: automatic `MaxSize`, no hand-measured sizes — DONE (Phase 1)

`save::FissureBladeSaveData` (single save, no slots — matches
Ardynia/Balmung, not Celeste/Blood Moon's slot arrays), sourced from
`plr_stats`, excluding `entry_x`/`entry_y` (recomputed room-transition
scratch, not durable). Derives `postcard::MaxSize`; folds into
`storage_size.rs` automatically once wired (Phase 10).

### GameId / integration: the "self-managed game" pattern

Own title screen, own checkpoint/save flow, no shared score table → the
`ActiveGame`-enum pattern (`host.rs`, like Celeste/Ardynia/Balmung/
PicoZelda/BloodMoon), not `GamePlugin`. Touch points (not yet wired,
Phase 11): `lib.rs`'s `GameId` (`COUNT`, `ALL`, `index`, `scores_meta`,
empty `menu_items` arm), `host.rs`'s `ActiveGame`/`PendingGameData`/
`PersistedGames`, `supren/src/tasks/storage.rs`'s key + load/write arms,
`storage_size.rs`'s size entry.

## Module Structure

```
supren/crates/games/src/fissure_blade/
  mod.rs         — FissureBladeGame/FissureBladeLive [DONE, Phase 1 skeleton]
  data.rs        — gfx/map/flags blobs, NPC dialogue, room/zone constants [DONE]
  save.rs        — FissureBladeSaveData [DONE]
  entity.rs       — gameobject pool + physics/collision/animation (engine/*.lua port) [DONE, Phase 2]
  camera.rs       — screen shake decay + flash-color countdown (engine/camera.lua port) [DONE, Phase 3]
  player.rs       — movement, slash/shoot/dash/heal, hurt/death/respawn [DONE, Phase 3]
  world.rs        — room load, precompute_special_tiles, map_entry_exit application [DONE, Phase 4]
  npcs.rs         — one-shot dialogue trigger tiles [DONE, Phase 5]
  cutscenes.rs    — shared typewriter-text step machine [DONE, Phase 5]
  bosses/mod.rs   — create_boss, boss_collision, telegraph/projectile/laser helpers [DONE, Phase 6]
  bosses/ape.rs   — dhriti: standing_slam/dive(+panning_slams)/directed_slam [DONE, Phase 7]
  bosses/wizard.rs — shriv [TODO]
  bosses/sword.rs — vishwa, fought twice, + transition/ending cutscenes [TODO]
  particles.rs    — particle/trail pools, shadows, healthbar [TODO]
  menu.rs         — pause overlay (likely a thin pico8::menu::render_pause_overlay call) [TODO]
```

## Phase Plan

1. **Skeleton & data** — [DONE] module dir, `mod.rs` skeleton,
   `FissureBladeLive` (30 Hz tick, save-dirty tracking, input→quit
   plumbing), `data.rs` (gfx/map/flags from the PNG, NPC dialogue, zone
   constants, all special-trigger-tile tests), `save.rs`
   (`FissureBladeSaveData`). 17 new tests, workspace `clippy`/`fmt`/embedded
   `cargo check` all clean.
2. **Entity system + physics/collision** — [DONE] `EntityPool` (fixed
   256-entry pool, append-only + `reset()`, matching the source's
   per-room-reset gameobject array), `DrawMode`/`draw_entity` (the 3
   sprite-draw branches), tile-flag map collision + `update_physics`
   (see "Known judgment calls" above for the `flag`-argument reasoning),
   circle-circle `Collider`/`update_colliders` with layer masks +
   enter/exit/overlapping events (a sparse tracked-pairs list, not the
   source's dense `collision_map` table — same observable behavior),
   generic `animate_tick` (frame-list-agnostic; per-kind animation state
   enums land with their own kinds in later phases). 12 new tests,
   `clippy`/`fmt`/embedded `cargo check` all clean.
3. **Player** — [DONE] movement/animation, slash combo + hitbox
   (`create_slash_obj`, including the "activate sets an offset position
   then an immediately-following source line overwrites it back to the
   player's plain position for one frame" quirk — ported verbatim, see
   `activate_slash_obj`'s own doc comment), charged shoot (ammo-gated,
   auto-aim target threaded through as a parameter since bosses don't
   exist yet), dash + i-frames + water-entry timing, charged heal,
   hurt/death/respawn (the death sequence's independent Lua coroutine
   folded into one `update_player` call, advanced via a `step`/`wait`
   pair matching the boss-choreography pattern established in the
   master plan), water hazard, checkpoints, difficulty-scaled damage
   (`player_hit`). Also ported `engine/camera.lua` in full now
   (`camera.rs`, small/self-contained) rather than deferring it, since
   the player's own heal/hurt/checkpoint reactions need it. Systems that
   genuinely don't exist yet — particle pool, projectile pool, room
   reload — are captured as `PlayerFrameEvents` fields (a documented,
   typed list of every deferred side effect) for later phases to consume,
   not silently dropped. 22 new tests (several catching real off-by-one
   subtleties in the source itself — e.g. a timer set and then
   unconditionally decremented later in the *same* frame, and
   `heal_charge_time`'s completion check losing to its own `% 15 == 0`
   particle-tick branch on the exact frame it would otherwise complete,
   since 60 is divisible by 15 — both are genuine source behavior, not
   bugs in the port). `clippy`/`fmt`/embedded `cargo check` all clean.
4. **Room/world system** — [DONE] `World` (128×64 grid, a *live*, mutable
   copy of `data::TILEMAP_DATA` — required refactoring `entity::
   map_collision`/`update_physics` to read from this live map instead of
   the static compiled data directly, since `precompute_special_tiles`
   mutates it once at startup), `precompute_special_tiles`
   (`pre_read_map`, caches special tiles + background-fills them),
   `load_room` (`read_map`: spawns the player + checkpoints, records
   boss/NPC/cutscene triggers as deferred `RoomTriggerEvent`s for Phases
   5-9), `apply_room_transition`/`apply_respawn` (consuming `player.rs`'s
   `RoomTransition`/`RespawnTarget` events). 9 new tests, `clippy`/`fmt`/
   embedded `cargo check` all clean.

   **Second major source-bug finding this port, disclosed exception to
   1:1**: `read_map`'s tile-spawn branch is `elseif map_spr > 118 or
   is_top_layer then` — `is_top_layer` referenced bare, not called
   (`is_top_layer(map_spr)`) as `pre_read_map` correctly does two lines
   earlier. A function value is always truthy in Lua, so this `elseif`
   fires for literally every one of a room's 256 tiles that isn't a
   `map_map` trigger, spawning ~250 inert (`spr = -1`, invisible, no
   collider/update) placeholder gameobjects per room load. Harmless in
   the source (Lua tables grow unboundedly) but would exhaust this
   port's *fixed 256-slot* entity pool on the very first room load,
   leaving no room for the player. Ported as the evidently-intended
   *called* form instead — exactly matches `pre_read_map`'s own caching
   condition, so the only tiles affected are ones that were never cached
   (ordinary floor) and would've spawned 100% invisible, non-colliding
   junk either way. Zero visible/gameplay difference; the only choice
   that's actually playable on bounded memory. Full reasoning in
   `world.rs`'s own module doc comment.
5. **NPCs & cutscenes** — [DONE] `cutscenes.rs`'s `CutsceneState`
   (`run_cutscene`'s typewriter reveal, ported as a `step`/`wait`
   machine matching the same pattern as boss choreography/the player's
   death sequence — its own coroutine in the source too), `npcs.rs`
   (`create_npc`/`touch_npc`, dialogue-box positioning via a
   directly-computed text-width measurement instead of replicating the
   source's side-effecting `print(txt,0,0)`-for-its-return-value trick).
   `world.rs`'s `load_room` now spawns NPCs directly (like checkpoints)
   instead of deferring them as `RoomTriggerEvent`s.

   **Real correctness bug found and fixed mid-phase, in already-shipped
   Phase 3 code**: `cutscenes.lua`'s `run_cutscene` sets `plr.dying =
   colors ~= "3"` — i.e. *any* multi-speaker cutscene freezes the player
   by reusing the exact same boolean a real lethal hit sets. Phase 3's
   `update_player` only checked `pd.dying` to decide whether to advance
   the respawn coroutine, so a cutscene setting that flag would have
   made every ordinary NPC-adjacent multi-speaker scene fire a fake
   respawn/`load_level` sequence. Fixed by splitting the source's single
   overloaded boolean into `dying` (freeze `update()`, matches the
   source exactly, set by 3 different call sites: real death, any
   cutscene, and `create_fake_boss`) and a new `death_sequence_active`
   (only set by a real lethal hit) — the respawn coroutine now only
   advances when both are true. A regression test
   (`cutscene_style_dying_without_death_sequence_just_freezes`) pins
   this. Full reasoning in `player.rs`'s `dying` field doc comment.

   Also implemented `print_outlined` (the source's `\^o0ff` P8SCII
   control code — outline color 0, all 8 neighbor directions — applied
   on every text draw in this cart) as an 8-offset-plus-center draw
   helper, since the shared `pico8::renderer::print` (used by all 6
   games on this platform) doesn't parse P8SCII control codes and none
   of the other 5 needed it.
6. **Boss shared helpers** — [DONE] `create_boss`/`boss_collision`
   (melee vs. projectile damage split, phase-2 threshold, ammo refill)/
   `boss_death`/`show_boss_finish_on_death`/`spawn_boss_finish_obj`, the
   5 attack-effect pools (explosions/warnings/projectiles/swords/arena
   lasers, `populate_attack_pools` — called once per room load, matching
   the source's own `reset()`), `shoot_projectile` (+ radial-motion mode
   for wizard's Phase 8 attack), sword/arena-laser position+collision
   update ticks, `create_fake_boss` (ending montage stand-in),
   `advance_boss_state`/`BossData::tick_go_timer` (the attack-cycling
   machinery, minus actually starting each attack's own step machine —
   boss-specific, Phase 7-9). `warn_and_explode_circle` (itself a
   `start_coroutine` in the source) is split into
   `activate_circle_warning`/`activate_explosion` rather than a new
   generic step-machine type, left for each boss's own attack code to
   interleave into its existing step/wait sequence.

   **Capacity decision, resolving an open question from the master
   plan**: the source's pools (20 explosions + 20 warnings + 30
   projectiles + 10 swords + 10 arena lasers × 9 sub-entities = 160,
   repopulated on *every* room load) come close to Phase 2's original
   256-slot `entity::MAX_ENTITIES`. Measured `Entity` at 116 bytes
   (`entity::size_probe`), so raised `MAX_ENTITIES` to 384 (~45 KB total,
   affordable) and widened `EntityIdx` from `u8` to `u16` accordingly —
   keeping the source's own pool sizes faithful rather than shrinking
   them, unlike the `is_top_layer` bug (that one had no way to avoid
   *hundreds of extra, unintended* entities every room; this is a
   one-time, intentional, fixed budget — a genuinely different
   situation, not the same tradeoff).

   **Bug caught during implementation (own code, not the source)**: the
   arena-laser pool's 10 "get first inactive slot" scans initially
   walked the wrong entities, because each laser's main entity + its 8
   hitboxes were spawned interleaved (main, 8 hitboxes, main, 8
   hitboxes, ...) while `PoolRange::get_from_pool` assumes one pool
   "slot" is one consecutive entity. Fixed by spawning all 10 main
   entities contiguously first, then all 80 hitboxes after (hitboxes are
   never independently pool-scanned — only ever reached via their
   owning main entity's own stored indices, so their placement doesn't
   need to be contiguous). Caught by `pools_populate_expected_counts`
   and two arena-laser tests failing immediately.
7. **Ape boss** (dhriti) — [DONE] `ape.rs`: `ApeBoss` (attack-choreography
   state kept as a plain struct alongside the generic `EntityKind::
   Boss(BossData)`, not folded into it — `BossData` stays boss-type-
   agnostic; `dive_index`/`panning_slam_dir` live directly on `ApeBoss`
   since they're Lua upvalues that persist across repeated `dive` calls,
   never reset per-attack). Three attacks as `step`/`wait` machines
   (`standing_slam`, `directed_slam`, `dive`), each looping internally
   within one `tick_ape_boss` call whenever a transition leaves `wait ==
   0` on the same tick (matches `coresume`'s own same-frame, multi-
   statement resumption — e.g. `directed_slam`'s outer volley loop
   restarting, or one attack finishing and immediately starting the
   next's own step 0). `directed_slam` snapshots `boss.phase2` once at
   attack-start (a hit that crosses the phase-2 threshold mid-attack must
   not retroactively rescale it — matches the Lua closure's own upvalue
   capture), while `dive` reads it live at its own one decision point
   (matches the source too). Phase-2 `dive` conditionally starts
   `panning_slams`, a genuinely independent/parallel attack (never calls
   back into `state_selector`, ends on its own after 4 outer iterations)
   — modeled as its own small ticker (`PanningSlams`), not folded into
   `dive`'s own step machine. 13 new tests, `clippy`/`fmt`/embedded
   `cargo check` all clean.

   **Real source-behavior finding, confirmed via a live `lua` interpreter
   call**: `dive`'s `shake_camera(0.2, 0)` passes `0` as the `zx`
   argument — `0` is truthy in Lua (`lua -e 'z=0; print(z and 0 or 1)'`
   prints `0`), so the shake-decay formula `camzx and 0 or 1` evaluates
   to `0`, meaning this call actually **suppresses x-axis shake** — the
   same effect as passing `zx = true`, the opposite of a literal "0 looks
   like false" reading. Ported as `camera.shake(0.2, true, false)`.
   Flagged in `ape.rs`'s own doc comment at that call site.

   **Two real bugs found and fixed while implementing this phase** (both
   caught by tests immediately, not by inspection):
   1. *Own-code bug, pre-existing in shipped Phase 6*: `bosses/mod.rs`'s
      `create_boss` never modeled the source's `big` parameter
      (`new_gameobject(x, y, spr, big)` — `nil`/`1`/`2`, selecting the
      16×16 vs. 8×8-stretched-to-16×16 draw mode). `ape_boss`/
      `wizard_boss` both call `create_boss(..., 2, ...)`; the finale boss
      passes `nil`. Since Phase 6 had no boss with a real sprite yet,
      this gap was invisible until Ape's own `DrawMode::Big8Scaled2x`
      requirement exposed it. Fixed by adding a `draw_mode: DrawMode`
      parameter to `create_boss` (threaded through `Entity::
      with_draw_mode`), updating its 6 existing test call sites to pass
      `DrawMode::Normal` explicitly.
   2. *Own-code bug, this phase*: `tick_ape_boss`'s `go_just_fired`
      branch called `start_next_attack` with the `BossData` snapshot
      captured at the *top* of the function — i.e. **before**
      `tick_go_timer()` ran and set `go_wait = -1` on the pool's real
      copy. `start_next_attack` overwrites the whole `BossData` (`*bd =
      boss_data`), so this stomped the just-fired `-1` back to the stale
      pre-fire value (`0`), making `go` re-fire on *every single
      subsequent tick* — the boss cycled through all 3 attacks in ~3
      frames forever, never actually running any attack's real timing.
      Fixed by re-fetching a fresh `BossData` from the pool (post-
      `tick_go_timer`) before calling `start_next_attack` from that one
      call site. Caught by `dive_index_persists_and_wraps_across_
      multiple_dives` failing (`dive_index` never incremented — because
      `dive` itself never ran long enough to reach its own step 3). A
      general lesson for Phases 8-9's own `go`/state-advance wiring:
      always re-fetch pool state after any call that itself mutates the
      pool, never reuse a pre-call snapshot for a post-call `*bd =`
      overwrite.

   Also uncovered a **test-authoring pitfall** worth flagging for Phases
   8-9's own tests: several tests manually jump `ape.attack` past
   `standing_slam` to test a later attack directly, but `BossData`'s own
   `go_wait` timer keeps counting down underneath that override
   regardless — once it reaches its natural 60-frame fire point, it
   clobbers the manually-set attack via the same `start_next_attack`
   path. Fixed via a `force_started` test helper that also marks
   `go_wait` as already-fired. Any Phase 8/9 test using the same
   "jump straight to attack N" pattern needs the same helper.
8. **Wizard boss** (shriv) — 4 attack step machines (shared teleport
   sub-sequence) + phase2 scaling/variant.
9. **Sword boss** — finale fought twice, 5 attack step machines,
   transition + ending cutscenes. (2 sessions — largest single boss.)
10. **Save/persistence wiring** — `storage_size.rs` entry, `storage.rs`
    key + wiring.
11. **GameId/menu/plugin integration** — `lib.rs`/`host.rs` wiring, pause
    overlay.
12. **Testing & polish** — unit tests, full scripted playthrough
    (title→3 bosses→finale phase1→transition→finale phase2→ending),
    on-device feel check.

**Estimated effort**: ~13-16 sessions total. ~1,900 Lua lines → ~4,500-
6,500 Rust lines. Complexity driver is the three bosses' choreography
(870 Lua lines, the largest single source file) and the entity/physics/
collision layer — not the room/save/GameId plumbing, which closely
mirrors existing Celeste/Ardynia/Balmung precedent.

## Verification

Per phase: `cargo test -p supren-games`; `cargo xtask fmt`/`clippy` (both
embedded feature combos); `cargo check -p supren --target
thumbv8m.main-none-eabihf` once phases 10-11 touch `host.rs`/`storage.rs`.

At major milestones (end of phase 9, end of phase 11): `cargo xtask
build-debug`; full `cargo xtask pre-commit`.

Before calling the port done: a real on-device playthrough — telegraph
timing, hitbox offsets, and dash i-frame windows read fine in a unit test
but can feel wrong at 30 FPS on real hardware.
