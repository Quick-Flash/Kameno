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

## Critical fix (2026-07-27): missing title screen + wrong starting room

User reported "the map still has lots of issues, same as the artwork" —
investigation found the underlying `gfx.bin`/`tilemap.bin`/`tile_flags.bin`
data was **byte-perfect** (verified two independent ways: re-decoded
`fissure_blade.p8.png` from scratch and diffed byte-for-byte against the
committed `.bin` files — identical; and confirmed the bit-unpacking
formula itself via the `0x00 'p' 'x' 'a'` pxa magic header landing at
exactly the expected `0x4300` offset). Rendering the raw sprite sheet
and full tilemap through a from-scratch Python re-implementation of the
exact same decode this port's own `data.rs`/`pico8::renderer` use
produced fully coherent, recognizable pixel art and a real, sensible
cave/dungeon layout — ruling out any data-extraction bug entirely.

The real bug was in `mod.rs`'s game orchestration, found by building a
throwaway host-side binary (path-depends on `supren-games`, no changes
to the crate itself) that drives a real `FissureBladeLive` through
`ScreenTarget`/`Pico8Screen` and dumps the RGB565 framebuffer to a PNG —
letting the actual render pipeline be inspected directly instead of
guessed at. Two compounding issues, both now fixed:

1. **The entire title screen was missing.** `main.lua`'s `_update()`
   always boots to `title_screen = true`, gates `update_all_
   gameobjects()`/physics/colliders behind `not title_screen`, and only
   shows "fissure blade / by abhi sundu / press x to begin" (dismissed
   by `get_btn_pressed(5)`) — none of which existed in the port;
   `FissureBladeGame`/`FissureBladeLive` went straight into gameplay.
2. **The initial room was wrong.** `FissureBladeGame::new()`
   unconditionally used `save.checkpoint_map_x/y` as the room to load —
   but that field defaults to `(0, 0)` as `reset_plr_stats`'s own "never
   actually checkpointed" sentinel, not a real room (confirmed: room
   `(0,0)` contains no checkpoint tile at all anywhere in the map).
   `maps.lua`'s own first line unconditionally sets `map_x, map_y = 0,
   48` — the source's real, hardcoded starting room, used both as the
   title screen's background *and* the actual spawn point, completely
   independent of `checkpoint_map_x/y` (which the source only ever reads
   on death-respawn, `player.lua` line 49). Every fresh save was loading
   into a random, disconnected room with no player-relevant content
   instead — exactly what "map issues" looks like on first boot.

Fix: `FissureBladeGame` gained a `title_screen: bool` field. As a
**deliberate, disclosed platform deviation** (the source cart has zero
cross-session persistence — no `cartdata`/`dget`/`dset` calls anywhere,
so *every* real PICO-8 launch replays the title screen; this platform
persists save data across power cycles, matching every other game port
here), the title screen only shows for a genuinely fresh save
(`checkpoint_x == 0 && checkpoint_y == 0`, the same sentinel already
used for choosing the entry position) — a save with real progress
resumes straight into its checkpoint room, same as Celeste/Ardynia/etc.
on this platform. `tick_frame()` skips all gameplay ticking while
`title_screen` is true (only checks for the dismiss button); `draw_game()`
draws the title text instead of the HUD, and suppresses the boss/player
healthbars during it (matching `game_utils.lua`'s own shared `healthbar()`
draw condition, which includes `not title_screen`). The tutorial-text
condition also picked up the `not title_screen` guard it was missing.
3 new regression tests pin this (`fresh_save_starts_on_title_screen_
in_the_real_starting_room`, `resumed_save_skips_title_screen_and_loads_
its_checkpoint_room`, `title_screen_blocks_gameplay_ticking_until_
dismissed`).

**Process note for any future "the map/artwork looks wrong" report**:
don't assume the binary cart data first — verify it independently (a
from-scratch PNG re-decode + a rendered PNG dump, both cheap, both done
in a scratchpad without touching the repo) before suspecting the
extraction. The actual bug here was entirely in game-state orchestration
(which room loads, when), not sprites or tiles — the "map/artwork"
symptom was really "wrong room," which reads identically to a data bug
from a screenshot alone.

## Critical fix (2026-07-27, part 2): missing `palt(15,true)/palt(0,false)`

Once the room bug above was fixed, user reported the room was now
correct but every *entity* (player, decorations/"tree", healthbar
icons) "looked wrong." Rendered a zoomed frame via the same throwaway
host-side PNG-dump binary and cross-checked individual sprites against
the independently-verified reference render: every sprite's own tan/peach
background (color 15) was showing as a solid block instead of the map
tile behind it, and black outline/detail pixels (color 0) were missing
entirely — consistent with an inverted transparency mask.

Root cause: `main.lua`'s very first executable lines are `palt(15,
true); palt(0, false)` — this cart's sprite sheet uses color 15 (not
PICO-8's default color 0) as its real transparent/background color, and
explicitly makes color 0 *opaque* (black outlines are real black
pixels, not holes). This call was never ported anywhere — `Pico8State`
was left at PICO-8's stock default (only color 0 transparent), so every
sprite drew its color-15 background as a solid peach block and silently
dropped every black detail pixel. This affected every sprite-drawn
entity uniformly (player, decorations, HUD icons) — exactly matching
"the entities all seem to look wrong."

Fix: `draw_game()` now calls `screen.palt(15, true); screen.palt(0,
false);` unconditionally at the top of every frame — matching this
platform's own established precedent (`blood_moon`/`just_one_boss` both
call `palt()` every draw call rather than assuming a one-time init call
"sticks"). Visually confirmed via before/after PNG renders: the player
sprite went from an unrecognizable peach blob to a clearly-readable
character, and the healthbar's heal-charge icons went from solid green
smears to distinct icon sprites. No dedicated unit test added (the
`Pico8` trait is large enough that a full mock would be disproportionate
for a self-contained, low-risk, already-visually-confirmed 2-line fix);
verification was the direct PNG-render comparison instead.

## Critical fix (2026-07-27, part 3): `spr()`'s cols/rows silently ignored + respawn hit the same room-(0,0) sentinel bug

After the `palt()` fix, user reported the room was closer but still
wrong, they were "stuck in a random room," the game didn't "restart me
back at the start," and they couldn't see their own sword swing. Two
independent bugs, found the same way (rendering real gameplay frames
through the throwaway PNG-dump binary and directly inspecting entity
state via a temporary debug accessor, since visual inspection alone
wasn't conclusive for the invisible-slash symptom):

1. **`crate::pico8::renderer::Pico8Screen::spr()` silently ignored its
   own `cols`/`rows` parameters** (`let _ = (cols, rows); // always 1×1
   on this platform`) — a documented simplification that was true right
   up until this port became the *first* game on this shared renderer to
   actually call `spr()` with anything but `cols=1, rows=1`.
   `player.rs`'s slash-hitbox entity uses `DrawMode::Big16` (a real 2×2
   sprite block in the source: `new_gameobject(32,32,104,1)`), so every
   activation only ever drew sprite 108 (or 110) alone — an
   almost-entirely-background single cell that, combined with the new
   `palt(15,true)` transparency, rendered as a barely-visible fragment
   instead of the actual multi-cell slash-swing graphic. Fixed by
   extracting the single-cell draw logic into a private `spr_cell`
   helper and having `spr()` loop it over the requested `cols`×`rows`
   grid, using PICO-8's real addressing (`sprite + col + row*16`) and
   correctly mirroring the *whole block's* cell order (not just each
   cell's own pixels) when flipped. This is shared, platform-wide code —
   verified via the full test suite (1310 tests, including every other
   game's pixel-for-pixel render comparison tests) that no other game
   was relying on the old cols/rows-ignored behavior; all passed
   unchanged, confirming fissure_blade really is the only caller
   affected. Visually confirmed: the slash went from invisible to a
   clearly-visible green swing effect next to the player.
2. **Death respawn hit the exact same "never actually checkpointed"
   room-(0,0) sentinel bug already fixed once for the initial spawn**
   (see part 1 above) — `tick_death_sequence`'s respawn step read
   `save.checkpoint_map_x/y` unconditionally, same as the source's own
   `player.lua` line 49. The source gets away with this because its
   starting room's checkpoint sits right at the spawn point, so
   `checkpoint_x/y` stops being `(0,0)` within the first few real frames
   of play, well before death is reachable — but this port's title
   screen alone delays real gameplay by several frames, and nothing
   guarantees the player walks straight onto the starting checkpoint
   tile immediately after dismissing it. Dying before ever touching a
   real checkpoint respawned into room `(0,0)` — a room with no
   checkpoint tile in it, matching "stuck in a random room" and "doesn't
   restart me back at the start" exactly. Fixed with the same sentinel
   check already used in `FissureBladeGame::new()`: `checkpoint_x == 0
   && checkpoint_y == 0` falls back to the real starting room `(0, 48)`
   at entry `(64, 64)` instead. New regression test:
   `death_before_any_checkpoint_respawns_at_the_real_starting_room`.

**Process note**: the `spr()` bug was only found by adding a *temporary*
debug accessor (`pub fn debug_state()` on `FissureBladeGame`/
`FissureBladeLive`, removed again once done) to directly inspect entity
state from the external PNG-dump binary — visual inspection alone
couldn't distinguish "the slash never activates" from "the slash
activates but draws wrong," and the two have very different fixes. When
a rendered frame doesn't show something that should be there, check the
actual game state before assuming it's a pure rendering issue (or vice
versa) — the debug-accessor round trip took a few minutes and
immediately pinpointed which layer the bug was actually in.

## Critical fix (2026-07-27, part 4): comprehensive re-audit — cutscene timing, healthbar lag, missing text outlines

User reported still being "stuck in this room" after part 3's fixes and
asked for a full line-by-line re-audit against source rather than
another one-off symptom fix. Read every remaining unaudited source file
in full (`player.lua`, `engine/physics.lua`, `engine/collision.lua`,
`maps.lua`, `npcs.lua`, `cutscenes.lua`, `game_utils.lua`,
`engine/animation.lua`, `engine/gameobjects.lua`, `engine/input.lua`,
`main.lua`) against their ports.

**The "stuck in the starting room" symptom itself was traced and ruled
out as a bug.** Direction-by-direction testing initially looked like a
severe movement bug (player stops after a few tiles in every direction),
but tracing the actual tile-flag grid for room `(0,48)` showed this is a
genuine water-hazard maze: short dead-end water traps in three
directions, with the real path being *up, then left, then up again* —
confirmed via a scripted `fb_preview` test showing a successful
`(0,48)→(0,32)` room transition along that exact path. Room transitions,
dash-through-water, and checkpoint respawn are all confirmed working.
The user's "stuck" reports were most likely explained by parts 1-3's
bugs (no title screen, wrong start room, invisible slash, broken
respawn) rather than an unfixed movement bug — though the starting
room's maze layout is genuinely unforgiving and easy to mistake for one.

Bugs found and fixed this round, all in `mod.rs`/`cutscenes.rs`:

1. **Cutscene reveal-to-pause transition dropped a frame.**
   `cutscenes.lua`'s `for k2=1,#line,3 do txt=sub(...); yield(1) end;
   yield(#line*1.5)` calls `yield(1)` after *every* iteration, including
   the last — the loop-exit check only happens on the *next* resume.
   `CutsceneState::tick` collapsed the final reveal step and the
   pause-transition into one tick, skipping that trailing `yield(1)`.
   Fixed by adding a `loop_exited` flag so the resume-after-final-reveal
   is its own tick (no `txt` change) before entering the pause phase,
   exactly mirroring the two-resume shape of the source.
2. **Boss healthbar's green "lag" underlay never reset at boss
   spawn.** Source's `healthbar()` sets `local lag_hp = obj.current_hp`
   fresh every time it's called, and `create_boss` calls it immediately
   after setting the boss's HP — so the bar always starts already
   correct, no fill-up animation. The port's `boss_lag_hp` field was
   only ever corrected via an ad hoc "if out of the valid HP range, snap
   to current HP" clamp that doesn't fire from its `0.0` default (0 is a
   valid fraction of any positive max HP), so the very first boss
   encountered each game would visibly animate its healthbar filling up
   from empty. Fixed with a `reset_boss_lag_hp()` call at each of the
   four boss-spawn sites, and simplified the per-frame update back to a
   pure lerp (the ad hoc clamp is no longer needed once spawn always
   seeds it correctly).
3. **Player healthbar was missing the same green lag underlay
   entirely.** `healthbar()` is the exact same shared function for both
   bars — `player.lua`'s `create_player` calls
   `healthbar(plr_stats,4,4,2*plr_stats.max_hp,1)` the same way
   `create_boss` does for the boss bar — so the player's HP bar should
   show the identical fading "recent damage" trail. The port's
   `draw_player_healthbar` never had any lag-HP state at all, just a
   flat red fill. Added a `player_lag_hp` field, reset at all three
   sites where the player entity is (re)created (room load, room
   transition, respawn — matching `create_player` re-running each time),
   lerped every frame the same 0.2 factor as the boss bar, and drawn as
   a green underlay before the red fill.
4. **Three text draws were missing their outline entirely.** Source
   prefixes *every* on-screen text with PICO-8's `\^o0ff` control code
   (draws the text once per 8 neighbor offsets in black, then once more
   in the real color — see `cutscenes::print_outlined`'s own doc
   comment for why this platform's `print` can't just parse the escape
   code). Only the NPC/cutscene dialogue path used
   `print_outlined`; the starting-room tutorial text, the title screen's
   "fissure blade / by abhi sundu / press x to begin", and the boss
   name label all called the plain unoutlined `screen.print` instead —
   an oversight, not a disclosed deviation. All three now route through
   `print_outlined`.

Full audit status: `npcs.lua`, `engine/animation.lua`,
`engine/gameobjects.lua`, `engine/input.lua`, `engine/physics.lua`,
`engine/collision.lua`, `maps.lua`'s `get_from_cache`/`load_room`
dispatch, and `data.rs`'s NPC dialogue table were all re-verified
line-by-line against source with no further bugs found.

## Critical fix (2026-07-27, part 5): `bosses.lua` re-audit — 4 more choreography bugs, 1 disclosed gap

`bosses.lua`/`bosses/{mod,ape,wizard,sword}.rs` — the largest remaining
surface (870 source lines vs. ~4,500 ported lines, and where this same
round's part 4 already found one bug — `shoot_projectile`'s hardcoded
4.0/3.0 vs. the correct 8.0/2.0 speed/radius) — audited line-by-line,
every `yield(n)` boundary, every phase-2 scaling branch, and every
shared-helper call site's arguments. `bosses/mod.rs` itself had no bugs.

1. **`ape.rs` — `standing_slam`'s slam radius read at the wrong time.**
   Source reads `local s_slam_radius = boss.phase2 and 48 or 32` *before*
   the 30-frame charge-up wait, but reads `extra_time` *after* it — two
   deliberately different snapshots of `boss.phase2`. The port computed
   both from the live (post-wait) value, so a hit crossing the phase-2
   threshold mid-charge would use the wrong (larger) radius instead of
   the source's pre-charge one. Fixed by snapshotting `ss_radius` into
   `AttackState` at step 0 and consuming (not recomputing) it at step 1.
2. **`wizard.rs` — `projectile_volley` dropped the last shot's
   inter-shot wait.** Source's `for k=1,num_projectiles do ...;
   yield(inter_shot_time) end; yield(45)` yields `inter_shot_time` after
   *every* shot including the last, then adds a separate `yield(45)` on
   top. The port jumped straight to `wait=45` on the final shot,
   shortening the attack's cooldown by `inter_shot_time` (4 or 12
   frames). Fixed by always waiting `pv_inter` after firing and adding
   an explicit step 3 for the closing 45-frame wait.
3. **`wizard.rs` — `radial_projectiles` step 3 re-read `phase2`
   live**, when the source's closing `yield(210)` is unconditional after
   the `if boss.phase2 ... else ... end` branch. A hit pushing the boss
   into phase 2 during the non-phase2 branch's own 30-frame spawn wait
   would make step 3 (incorrectly) think it was already on the laser
   path and skip the closing 210-frame wait, ending the attack ~210
   frames early. Fixed by giving the laser branch its own direct jump to
   the shared step 4, making step 3 (reachable only from the projectile
   branch) unconditional. Same function, also fixed in passing: the
   non-phase2 radial projectiles' orbit center was `(64,56)` instead of
   the source's actual `(64,64)` default (the source's own `deal(...)`
   list for this call omits `cx,cy` entirely, so `create_projectile`'s
   pool default applies) — a genuine, quirky source behavior, preserved
   rather than "corrected" to the more sensible-looking value.
4. **`sword.rs` — missing phase-2 music track override.** Source's
   `sword_boss` calls `play_track(phase2 and 52 or 0)` right after
   `create_boss`'s own internal `play_track(0)`, so the phase-2 fight
   should switch to track 52. `create_sword_boss` never applied this
   override, so `BossSpawnEvents.play_track` stayed `Some(0)` even for
   the phase-2 boss.
5. **`sword.rs` — disclosed (not fixed) a missing feature.**
   `create_sword_boss`'s early return for `beat_boss_3 && !true_phase2`
   silently returns `None`, but the source instead shows a short inline
   cutscene (`create_fake_boss` + `run_cutscene("let us finish this.",
   go_to_finalboss_phase2)` + `stop_music`) and transitions to the
   phase-2 room. This needs the not-yet-ported `run_cutscene`/dialogue
   system (`final_boss_transition_cutscene`/`ending_cutscene`, already
   tracked as a known gap) — left as-is with a doc comment disclosing
   the gap rather than a silent no-op.

Everything else checked out exactly against the Lua: `directed_slam`'s
phase2 snapshot, `dive`/`panning_slams` concurrent timing, `sword_slash`'s
dash/flip/spin-speed choreography, `diving_slams`' warning/slam symmetry,
`ultimate_lasers`' odd/even speed-flip logic, and every
`shoot_projectile`/`warn_and_explode_circle`/`shoot_arena_laser` call
site's arguments.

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
  mod.rs         — FissureBladeGame/FissureBladeLive, full per-frame tick/draw
                   orchestration (player/boss/physics/collision/particles/camera) [DONE, Phases 1+11]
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
  bosses/wizard.rs — shriv: teleport_to_edge/projectile_volley/explosion_volley/radial_projectiles [DONE, Phase 8]
  bosses/sword.rs — vishwa, fought twice: sword_slash/projectile_volley/diving_slams/
                   ultimate_lasers/quick_laser [DONE, Phase 9 -- transition/ending cutscenes still TODO]
  particles.rs    — particle/trail pools [DONE, Phase 9] (shadows/healthbar live in mod.rs's own draw fns)
  menu.rs         — pause overlay / difficulty-toggle discoverability [TODO, Phase 11 remainder]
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
8. **Wizard boss** (shriv) — [DONE] `wizard.rs`: 4 attacks
   (`teleport_to_edge`/`projectile_volley`/`explosion_volley`/
   `radial_projectiles`) plus a shared `teleport` sub-sequence, 8-state
   round-robin, phase2 numeric scaling.
9. **Sword boss** — [DONE] `sword.rs`: fought twice (`true_phase2`
   flag), 5 attacks in phase 1 / 12 in phase 2 (`sword_slash` repeated
   inline in the state list, matching the source's own
   `boss.states` string), `sword_t_dir`/`dive_index`-style persistent
   upvalues, 4 animated projectile-spawner entities.

   **Landed as one very large uncommitted-then-committed change (Phases
   8-11 all at once, ~3,600 lines across 19 files) that skipped this
   port's usual per-phase test-immediately/verify-immediately discipline
   — a full re-review against the Lua source afterward found a real
   cluster of bugs, all now fixed**:
   - `sword.rs` `diving_slams`: an extra, spurious dx/dy flip when
     handing off from the warning-circle loop to the slam loop caused
     the boss's damaging slam to land somewhere other than where its own
     warning circle telegraphed — a "the warning and the damage don't
     match" bug, exactly the kind of thing a real playtest would have
     caught immediately. The 2-iteration warning loop's own flips already
     restore dx/dy to their starting values by the time the slam loop
     begins (verified by hand-tracing the Lua); the slam loop uses those
     directly with no extra flip. Removed the extra flip.
   - **Animation speed halved almost everywhere in both new boss
     files**: `add_animation`'s own default `max_tic` (speed) is `3` when
     omitted, but every animation state in both `wizard.rs` and
     `sword.rs` that omits the speed argument in the source was hardcoded
     to `6` instead (only the few states that pass an *explicit* speed
     happened to be correct). Fixed both animation tables.
   - `sword.rs` `ultimate_lasers`: the source's `dirs[k%2+1]` indexing
     (`dirs = split("y,x")`) fires **"x" on odd 1-indexed k, "y" on
     even** — the port's 0-indexed check had the X/Y branches swapped.
     Fixed.
   - `sword.rs`: the source's `sword_boss:update()` does **not** call
     `show_boss_finish_on_death` at all (unlike ape/wizard) — it just
     checks `if boss.dying and freeze_time <= 0 then load_level=true`
     directly. The port was calling `show_boss_finish_on_death` anyway
     (an incorrect flash/shake/deactivate/stop-music sequence this boss
     never has in the source) *and* was missing the `freeze_time <= 0`
     gate on the level-load itself (firing the instant `dying` was set,
     mid-death-animation). Removed the `sword_finish` call entirely and
     threaded `freeze_time` into `tick_sword_boss` to gate the check
     literally.
   - `wizard.rs`'s own `create_boss` call passed `collider_size = 7.0` —
     a copy of `bodyblock_size` — where the source omits the argument
     entirely (defaults to `9.0`). Fixed.
   - `sword.rs` `diving_slams`: both `warn_and_explode_circle` calls omit
     the `shake` argument in the source (defaults `0.25`) but were
     hardcoded to `0.15` (the value from an unrelated call site
     elsewhere in the same file). Fixed both.
   - `sword.rs` `projectile_volley`'s "charge all 4 spawners" step fires
     4 simultaneous particle-charge events in one source frame; a single
     `Option` field silently kept only the last one. Added a bounded
     `Vec` (`particle_charges`), matching the same reasoning already
     applied to `PendingExplosions`' own multi-fire case.
   - `wizard.rs` `radial_projectiles`: the source's own `deal(...)` list
     for these projectiles omits `cx,cy` entirely, so they keep
     `create_projectile`'s pool-default `(64,64)` — never `(64,56)`
     (the projectiles' own *spawn* position) — a genuine, if minor,
     source quirk (one visible frame of snap once radial motion starts)
     that the port had "smoothed over" instead of preserving. Fixed.
   - `sword.rs` `sword_slash`'s one-time initial sword-spawn position
     uses `sword.compute_pos()` with no argument in the source (defaults
     radius `20`), distinct from the sword's own regular per-frame
     `sword:update()` (`compute_pos(18)`); the port used `18.0` for both.
     Fixed the one-time spawn to use `20.0`.
   - `sword.rs`'s 4 projectile-spawner entities have their own
     `add_animator` (idle/prep_quick_pulse/quick_pulse) in the source;
     the port left them as static `Deco`-like sprites, never animating.
     Added per-spawner animation state (reusing `SwordAnim`/
     `sword_anim_table`, since those 3 states are shared verbatim between
     the boss and its spawners) and wired the matching
     `change_animation` calls at each point the source calls them.
   - 16 pre-existing clippy findings across `mod.rs`/`particles.rs`
     (collapsible-if/-match, `map_or`→`is_some_and`, one
     too-many-arguments) fixed to bring the branch back to this
     project's usual fully-clean `cargo xtask fmt`/`clippy` state.

   The phase-1 re-entry path and transition trigger are now wired through
   `FissureBladeGame`'s cutscene state: the short "let us finish this"
   scene, full transition dialogue, HP/heal reset, and phase-2 room load
   match the source. The ending dialogue trigger is also wired. The source's
   post-dialogue seven-room ending montage remains a separate presentation
   gap; gameplay progression and ending text no longer stop at the trigger.
10. **Save/persistence wiring** — [DONE] `storage_size.rs` entry,
    `storage.rs` key + wiring (`FISSURE_BLADE_SAVE_KEY = 0x4013`).
11. **GameId/menu/plugin integration** — [DONE, pause overlay/difficulty-
    toggle discoverability still pending] `lib.rs`'s `GameId::
    FissureBlade` (self-managed-game pattern, matching Ardynia/Balmung/
    PicoZelda/BloodMoon), `host.rs`'s `ActiveGame`/`PendingGameData`/
    `PersistedGames` wiring — all mechanical, matches established
    precedent exactly, no issues found on review.
12. **Testing & polish** — unit tests exist per-boss; still needed: full
    scripted playthrough, post-ending room montage, on-device feel check,
    and the difficulty-toggle discoverability deviation from Phase 1's
    own notes.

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
