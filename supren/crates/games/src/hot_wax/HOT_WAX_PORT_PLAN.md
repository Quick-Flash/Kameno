# Hot Wax Port Plan

1:1 port of the PICO-8 game **Hot Wax** (postjam version) by Remy, as
`GameId::HotWax`. Function-for-function fidelity first; cleanups only
after it runs.

## Source

`FOSS-games-source/todo/hot-wax-master/` —

| File | What |
| --- | --- |
| `hot_wax.p8` | 2169 lines / 36 542 bytes of Lua, 60 functions |
| `hot_wax.p8.png` | the authoritative cart |
| `extract_cart.py` | PNG → `gfx.bin`, `map.bin`, `sprite_flags.bin`, `sfx.bin`, and the Lua |
| `gfx.bin` | 8 KB sprite sheet, 4bpp packed |
| `map.bin` | 4 KB map, 128 bytes/row × 32 rows |
| `sprite_flags.bin` | 256 bytes |

**The `.p8` originally in this directory was not Hot Wax** — it was a
byte-identical copy of `pico-world-race-master/pico_world_race.p8`. The
real source was recovered by decompressing the cart PNG's PXA code
section; `extract_cart.py --selftest` validates that decoder against
`blood-moon-master/blood_moon.p8`, which it reproduces exactly. The old
(wrong) file is still in git's index if it is ever wanted.

Target: `supren/crates/games/src/hot_wax/`, drawn through the shared
PICO-8 layer in `crates/games/src/pico8/`.

## Game model

Falling-block puzzler crossed with fire propagation. Board is **9 wide ×
20 tall**; cells are **8 px wide × 6 px tall**, so sprites overlap
vertically. Pieces are candles/wicks; placed pieces burn, fire spreads
between neighbours, burnt tiles are removed and the stack falls under
connected-group gravity.

Turn state machine, driven by the flag globals in `update_game`
(`hot_wax.p8:97`):

```
TITLE → playing ⇄ dropping → bombing → burning → falling → new_turn → playing
                                                     ↘ wait (timed pause)
```

Three difficulties (`DIFF` 1–3) chosen on the title screen, mapping to
starting level 1 / 10 / 15. Level rises every 12 placements
(`new_turn`). One high score per difficulty.

### Board storage is PICO-8 map memory

This is the defining constraint of the port. Hot Wax does **not** keep
the board in Lua tables — it uses live map memory as its mutable game
state:

- `bget/bset(x,y)` → `mget/mset(x, y+12)` — tile ids, board rows at map
  rows 12–31, columns 0–8.
- `gget/gset(x,y)` → `mget/mset(x+16, y+12)` — connected-group ids, in
  map columns 16–24 of the same rows.
- `fbget` reads sprite flags through the tile id.
- Map **rows 0–3** hold the 32 piece definitions, read by `init_pieces`
  as 4×4 blocks at `mget(i*4+xx, yy)`.

Consequence: the port needs a mutable 4 KB map RAM initialised from the
cart ROM image, not the read-only `with_map` injection the other PICO-8
ports use.

Second consequence: `init_game` **does not clear the board** (the
clearing loop is commented out at `hot_wax.p8:80-86`), and the cart ROM's
map data is non-zero at board rows 17–19. Static reading of the ROM bytes
says there's leftover debris there; in actual play it isn't visible,
which most likely means something in the turn/camera flow resolves it
before it's ever seen (title-screen camera parks the board off-screen at
`transx=-40`, so it may be gone by the time the board slides into view)
— or means the byte offsets read here need rechecking once real gameplay
is running. Either way: reset map RAM from ROM on start exactly as
PICO-8's `run()` does, don't special-case a clear, and don't special-case
preserving specific cells either. Whatever the real cart does will fall
out of an exact copy; verify visually once phase 3 renders a title
screen rather than trusting this note.

### Runtime reads of the sprite sheet

`init_colors` and `init_pieces` derive the whole palette and piece tables
by reading pixels out of the sprite sheet with `sget`:

- `sget(i,7)` → `CVAL`, colour ranking.
- `sget(i,2)` / `sget(i,4)` → `DRK` / `LIT`, the darken/lighten ramps,
  then composed into `DDRK[0..8]` / `LLIT[0..8]`.
- `init_pieces` scans each piece's 8×8 tile for its two colours, and
  probes specific pixels (`sget(sx+1,sy+2)` etc.) to classify wick ends.

So `sget` must exist and read the same `gfx.bin` the renderer draws from.

### Persistence

`cartdata("hotwax_remy")`, `dget(DIFF)` / `dset(DIFF, ui_score)` for
`DIFF` in 1–3. Scores are PICO-8 16.16 fixed-point — `draw_ui` splits
them with `flr(disp)` and `(disp & 0x0.ffff) << 16`, so the fractional
part is displayed. Store as `[i32; 3]` raw 16.16, not as integers.

## Platform gaps

None of this touches `crates/games/src/pico8/` — see below for why it's
all built fresh, privately, inside `hot_wax/screen.rs`. This is the bulk
of the work and the main risk.

| Need | Uses | Notes |
| --- | --- | --- |
| **Indexed 128×128 4bpp framebuffer** | pervasive | private to Hot Wax — see below |
| `sget(x,y)` | 12 | reads `gfx.bin` |
| `pget(x,y)` | 1 | `init_circles` scans its own `circfill` output |
| `mset(x,y,v)` | 2 (via `bset`/`gset`) | mutable map RAM, private to Hot Wax |
| `fset(n,v)` | 1 | `init_pieces` writes flags for piece tiles |
| `fillp(pat)` | 6 | fill patterns, incl. the `0x.8` invert bit |
| `pal(c,v,1)` | 3 | **display** palette, distinct from the draw palette — see below |
| `poke`/`peek` on `0x6000` | 5 | per-pixel screen recolour, see below |
| `memcpy` into `0x6000` | 1 | deliberate glitch effect on restart |
| `camera(x,y)` | 1 | same semantics as the shared platform's, reimplemented locally |
| P8SCII glyphs `⬅️➡️⬆️⬇️🅾️❎` | 1 string | control legend, `hot_wax.p8:~1290` |

`pal(c,v,1)` (three call sites: `hot_wax.p8:24`, `:49`, `:1783`) is
PICO-8's *second* palette layer — remaps already-written screen indices
at scanout, separate from the *draw* palette (`pal(c,v)`, no third arg)
that remaps colors as they're written. Model both: draw palette applied
when a primitive writes an index into the buffer (same as the shared
renderer's `state.palette`), display palette applied once, at
`blit_to_rgb565` time.

### Why an indexed framebuffer is required — and why it must be private

`draw_fire`'s `light_up` (`hot_wax.p8:685`) walks spans of already-drawn
screen memory doing `poke(a, map[@a])` — mapping each *byte* (two pixels)
through a 256-entry LUT (`LIGHT0`/`LIGHT1`) to lighten whatever's already
there (board, UI, earlier particles) before flame sprites draw on top.
`boom_fx` (`hot_wax.p8:1787`) does the same. `init_circles` calls
`circfill` then `pget`s it back to build span tables. The restart glitch
`memcpy`s sprite-sheet bytes over the screen. All four need to see
already-rendered pixels — genuinely impossible against
`crates/games/src/pico8/renderer.rs`'s `Pico8Screen`, which fuses every
primitive straight into scaled, cropped, **strip-clipped** RGB565 bytes
(`fill_run`, used by `spr`/`rectfill`/`circfill`/`line`/`print`/`map`,
checks `visible_native_y_range` on every call — there is no whole finished
frame to read back, only whatever partial strip is currently being
drawn).

That module is shared by 9 already-shipped, pixel-tested games. Do not
modify it for this. Instead give Hot Wax its **own** private 128×128
4bpp buffer (`0x6000`-style, 64 bytes/row, low nibble = left pixel —
PICO-8's real screen/gfx packing, confirmed by `LIGHT0`/`LIGHT1`'s own
formula: `i%16` is the left pixel, `i\16` the right). Render the whole
native frame into it once per frame in `prepare_draw` (the same pattern
`ArduventureLive`/`ArdyniaLive` already use for their mono framebuffers),
then blit+scale it into the RGB565 strip in `draw_raw`, applying the
*display* palette (`pal(c,v,1)`) at that single point.

Because the buffer holds the whole native frame, individual drawing
primitives (`spr`, `rectfill`, `circfill`, `line`, `print`, `map`) need
**no strip-clipping at all** — just plain bounds checks against 128×128,
closer to the original untouched-by-scaling-concerns Lua than reusing
the shared renderer's strip-optimized path would have been anyway. Only
`blit_to_rgb565` needs `fit_geometry`/letterbox/scale (reused from
`pico8::renderer`, unchanged).

This also resolves `flip()` (16 uses, mostly the `_init` palette fade and
the glitch loop): with whole-frame rendering, `flip` is a frame boundary,
not something to interleave with strip rendering.

If a later port needs the same trick, lift this into `pico8/` then —
YAGNI for now; nothing else currently does.

### Audio

Stubbed, as in every other port. `sfx`/`music` are no-ops. Note
`draw_fire` pokes `0x3100+i*4+2` to switch the fire's SFX track — with
audio stubbed this is a no-op, but keep the `fire_track` bookkeeping so
the control flow matches.

## Rust structure

```
hot_wax/
  mod.rs         [done] HotWaxLive: GamePlugin impl, fixed-cadence tick,
                 placeholder draw (sprite sheet, not the real board yet)
  screen.rs      [done] IndexedFb (private 128×128 4bpp buffer) + MapRam/
                 SpriteFlagsRam + HotWaxScreen: spr/sspr/rectfill/circfill/
                 circ/line/print/mget/mset/bget/bset/gget/gset/fget/fset/
                 sget/pset/pget/pal/palt/pal_reset/camera/fillp/peek/poke/
                 memcpy, and blit_to_rgb565 for draw_raw
  tables.rs      [done] init_colors, init_pieces, init_circles
  camera.rs      [done] init/update/get/push_camera, add_shake
  game.rs        [done] init_game/update_game/end_turn/new_turn, HotWaxGame,
                 Player, the flag globals — ported ahead of its "phase 7"
                 slot below because update_game/init_game need it
  piece.rs       [done] attempt_move, check_move, place, new_piece, timer,
                 check_lock, get_piece_bounds, get_piece_pt
  fire.rs        [done, logic] spread_fire, burn, catch_fire, check_snuf,
                 check_catch, check_bombs, boom, update_fires. draw_flame/
                 draw_fire/flame_at deliberately deferred to phase 7 (see
                 this file's own module doc comment)
  gravity.rs     [done] update_gravity, count_group/check_group/drop_group
                 (three flood fills as explicit stacks) — ~9.6 KB peak
                 stack in drop_group, see the phase 6 status note
  particles.rs   [stub] update_particles, dust_clouds, score_txt, boom_fx —
                 real bodies are phase 7; also the particle pool/smoke,
                 still fully unported
  render.rs      [not started] draw_board, draw_fpiece, draw_stub, draw_ui —
                 phase 7 (add_score is done, ported into game.rs instead)
  save.rs        [done] HotWaxSave: [i32; 3] high scores in 16.16
  data.rs        [done] includes of data/*.bin
  data/          [done] gfx.bin, map.bin, sprite_flags.bin
```

Source line spans, for checking each function off against the original:

| Lua lines | Goes to |
| --- | --- |
| 14–74 | `mod.rs` (`_init`/`_update`/`_draw`) |
| 75–235 | `game.rs` |
| 236–550 | `piece.rs` |
| 550–804 | `fire.rs` |
| 804–1024 | `gravity.rs` |
| 1024–1081 | `piece.rs` (geometry) |
| 1081–1227 | `render.rs` |
| 1227–1528 | `render.rs` (`draw_ui`) |
| 1528–1819 | `particles.rs` |
| 1819–1877 | `camera.rs` |
| 1877–1994 | inherent helpers, spread by owner |
| 1994–2169 | `tables.rs` |

### Things that will bite

- **Lua tables as sparse maps.** `BURNIN[y*9+x]`, `GPN[groupid]`,
  `GFX_FLAMES[y*128+x]`, and `add_line`'s `tbl[y][xa]=xb` are all sparse
  and iterated with `pairs`, whose order PICO-8 does not define but which
  the visuals may depend on. Use fixed arrays with occupancy flags and
  iterate in index order; check against video of the original if a
  difference shows.
- **Recursive flood fills.** `update_gravity` nests `count`/`recurs`,
  `check`/`recurs`, `drop`/`recurs` over a 9×20 board. On a no-std target
  convert to explicit stacks — max depth is 180, so a fixed
  `[(u8,u8); 180]` stack is exact, not a guess.
- **Fixed-point.** PICO-8 numbers are 16.16 throughout. Score, timers
  (`player.tim`, `dt = 0.03`), `t`, and the lerps all need the shared
  fixed-point helpers rather than floats, or scores and drop timing will
  drift from the original.
- **`for i=0x8000, 0x7fff do` at `hot_wax.p8:2160`** never executes, so
  `DARK` stays empty. Dead code — port it as nothing, and leave a comment
  saying why, so it does not look like an omission.
- **`run()`** (`hot_wax.p8:1487`) restarts the cart. Model as a full
  re-init including map RAM restore from ROM.

## Phases

Each phase ends compiling, `cargo test -p supren-games` green, and — from
phase 3 on — visually checkable on device.

**Status (2026-08-01): all phases (1–7) done.** `render.rs` now has the
real `draw_board`/`draw_fpiece`/`draw_stub`/`draw_ui`/`draw_game`, wired
into `HotWaxLive::prepare_draw`, replacing the placeholder tiled sprite
sheet — the actual board, fire, particles, and UI are on screen for the
first time. `fire.rs` and `particles.rs` are both fully real, including
their rendering halves (`flame_at`/`draw_flame`/`draw_fire`/
`GfxFlames`/`Wick`, and `draw_particles`/`dust_clouds`/`score_txt`/
`smoke`/`boom_fx`). 96 hot_wax tests, plus 5 `pico8::math` tests
(`p8_atan2`/`p8_sqrt`/`p8_mid`) added across phases 4 and 7.

**One deliberate fidelity deviation, explicitly approved:** `draw_ui`'s
GAMEOVER portal finale (`hot_wax.p8:1444-1483`, reachable only at a very
high score) pokes through the `DARK` lookup table that's proven always
empty (see the `run()`/`DARK` note above) — reading it would crash real
hardware. This port always takes the branch's `else` (plain restart
prompt) instead, identical to the source for every player who never
reaches that score, and a permanent simple prompt instead of the portal
animation for players who would have. See `render.rs`'s module doc
comment.

**One structural deviation, framework-driven rather than fidelity-driven:**
three of `draw_ui`'s side effects (`add_shake`, the `dset` new-high-score
write, and the `btnp(4)`-triggered `run()` restart) run in PICO-8's
`_draw()`, but this host's `prepare_draw` has no `GameData`/controls
access at all (only `tick` does) — so `HotWaxLive::update_ui_score`/
`update_gameover_effects`/`restart` (in `mod.rs`) run them once per logic
frame, right after `update_game`, matching the source's one-`_update`-
plus-one-`_draw`-per-frame cadence. `restart` reuses the *existing* RNG
(via the new `HotWaxGame::new_with_rng`) rather than reseeding, since
real PICO-8's `run()` never calls `srand()` either.

Not yet checked on real hardware.

**Stack-usage flag for phase 6 (measured, not guessed):** `drop_group`'s
local arrays (the flood-fill stack/queued set, plus `lst`/`drp`/`burns`
sized to the full 180-cell board for the two-phase remove-then-replace
that avoids an overlap hazard when a group shifts down) add up to
**~9.6 KB** of one function's stack frame (`size_of::<Option<BurnCell>>()
== 36`, confirmed by instrumenting the module directly rather than
estimated from field types alone). This repo already has
`src/stack_paint.rs` specifically because stack overflow is silent and
undebuggable on this no-probe hardware — worth checking `drop_group`'s
real headroom via that tool before shipping, rather than either assuming
512 KB of SRAM makes ~10 KB automatically safe or speculatively
rewriting already-tested code against an unconfirmed worst case. If it
does prove tight, `burns` is the single biggest piece (6.5 KB of the
9.6 KB) and is avoidable: processing cells in descending board-index
order lets each `BURNIN` entry move directly from `game.burnin[i]` to
`game.burnin[i+9]` in one pass with no buffer, since `far` is always
exactly 1 (see `drop_group`'s own comment on `far`) — not done here
since it trades a well-understood, already-passing two-phase copy for a
subtler shift-in-place invariant, purely on spec.

**Phase 5 scope note:** the plan originally bucketed
`draw_flame`/`draw_fire`/`flame_at` into this phase (they're in
`fire.rs` in the source). Deferred instead, for the same reason phase 3
deferred the title screen: they have nothing to call them until
`draw_board`/`draw_game` exist, and drawing code can't be meaningfully
verified before then. `fire.rs`'s own module doc comment flags this.

Phase 4 additions beyond the original per-function list, each because
something in scope calls into it unconditionally, not scope creep:
- `camera.rs` — `update_game`/`init_game` call `update_camera`/
  `init_camera` every frame; ported in full rather than stubbed since
  it's small and self-contained.
- `pico8::math::p8_atan2`/`p8_sqrt` — camera's spring-to-origin physics
  needs both; added to the *shared* platform module (not `hot_wax/`)
  since they're generic PICO-8 primitives, unlike the private
  framebuffer. Both verified against `p8_cos`/`p8_sin`'s own conventions
  via a round-trip test, not assumed from a textbook `atan2` definition.
- `fire.rs`/`gravity.rs`/`particles.rs` — explicit no-op stub modules
  (not inline TODOs) for `spread_fire`/`catch_fire`/`check_snuf`/
  `check_catch`/`check_bombs`/`update_fires`/`update_gravity`/
  `dust_clouds`/`update_particles`, all called by `place()`/
  `update_game()`. `update_fires`/`update_gravity` returning `false`
  collapses `bombing -> burning -> falling -> new_turn` in one frame
  once a piece locks — the documented, correct phase-4 placeholder
  behavior, not a guess.
- `MapRam::bget`/`bset`/`gget`/`gset` — board/group-id accessors needed
  by `check_move`/`place`; added alongside the raw `mget`/`mset` already
  in `screen.rs`.
- `PieceTables::lua_len()` — see the landmine below.

Three more landmines found this phase, on top of the two from phase 3
(documented further down):

**Landmine: `#PIECES` is 8, not 32 — and it's genuinely well-defined, not
an implementation quirk.** `new_piece`'s piece selection
(`irnd(#PIECES-1)+1` for normal pieces, `p.nxt=#PIECES` for the bomb)
depends on Lua's `#` length operator, which ignores index 0. The actual
map data (`data/map.bin`) defines piece slots 1-8 with **no gaps**, and
9-31 are all empty — so `#PIECES` is a genuine, unambiguous 8 (the border
where the leading contiguous run from index 1 ends), not one of several
valid-per-spec "borders" Lua's docs warn about for sparse tables.
Verified empirically against the real cart data before relying on it, not
assumed from a first reading of `new_piece`. `PieceTables::lua_len()`
computes this the same way Lua would (largest contiguous run from index
1), rather than hardcoding 8, so it can't silently go stale if the map
data changes. Pinned by `tables::tests::lua_len_matches_real_cart_data`.

**Landmine: the state machine is not a clean mutually-exclusive enum.**
`TITLE`/`GAMEOVER` are sticky overrides that can coexist underneath
`playing` (checked first in the dispatch chain, so they win regardless),
and `wait` is a pause *overlay* on whichever of `burning`/`falling` is
active — the source's own `if update_fires() then wait=wait or 0.25`
branch does not clear `burning`. Ported as independent fields
(`title`/`game_over`/`wait`/`playing`/`dropping`/`bombing`/`burning`/
`falling`/`locking`), not a compressed enum. Full writeup in
`game.rs`'s module doc comment — read it before touching the state
machine.

**Landmine: every state transition uses Lua's "fewer RHS values than LHS
vars" idiom to clear siblings, not set them all true.** `end_turn`'s
`bombing,burning,dropping,playing = true` sets **only** `bombing=true`;
the other three become `nil` (Lua doesn't repeat the last RHS value to
fill extra LHS vars). Same pattern at `hot_wax.p8:132,160,168,232`. Each
occurrence was individually re-verified against the source text — an
easy place to introduce a silent behavior change by reading it as "sets
all four to true" on a first pass.

**Landmine: `update_fires`'s iteration order over `BURNIN` is genuinely
unspecified in the source — unlike `#PIECES`.** `PieceTables::lua_len`
could be derived exactly because `PIECES`' keys are a dense `1..n` run
with nothing beyond it. `BURNIN`'s keys are scattered board positions set
in whatever order fire happens to spread — no such "only one possible
border" argument applies, so real Lua's `pairs()` order here is
implementation-defined and not worth chasing. `fire::update_fires` walks
ascending board index (0..180) as a deliberate, documented, deterministic
stand-in — different from a real cart's order in general, but the two
are only ever distinguishable if multiple cells become burnable in the
very same frame, and nothing about final board/score state depends on
*which* of them goes first (each burn only affects its own cell and its
own neighbors).

**Note (not quite a landmine): `init_game`'s two `BURNIN` presets use
Lua's default 1-based array-literal indexing, one layer removed from how
`spread_fire`/`catch_fire` index `BURNIN[a]` entries at runtime.**
`BURNIN=ptbl(split"169,159",{{0,2},{0,2}})` sets `BURNIN[169]` and
`BURNIN[159]` to `{0,2}` — a plain Lua array literal, so
key`1`=`0`,key`2`=`2`. But every *other* `BURNIN[a]` entry in the game
indexes its per-direction slots 0-3 (`DIRS`' own index range). So these
two presets have `dirs[0]=None` (the literal has no key 0),
`dirs[1]=Some(0.0)`, `dirs[2]=Some(2.0)`, `dirs[3]=None` — ported exactly
that way in `HotWaxGame::new`. Not exercised by anything yet (`check_snuf`/
`check_bombs`/`update_fires` all treat these like any other entry, and
happen to interact with them correctly per this session's tests, since
the real board tiles at those two positions have ids ≥0x10 and are
therefore excluded from `check_bombs`), but worth knowing if a future
phase's behavior involving these two specific cells looks surprising.

Two landmines from phase 3, still relevant:

**Landmine: `init_pieces`'s `stubs` gates are dead code.**
`hot_wax.p8:2087-2124`'s `if f&1 then stubs[0]=0 end` (and the three
siblings for bits 1/2/3) are **unconditionally true** in real PICO-8: `0`
is truthy in Lua, only `nil`/`false` are falsy, and `f&N` always returns a
number. So `f` (`fget(tl+i)`) is fetched but never actually gates
anything — all four `stubs` slots are always populated regardless of
which flag bits are set. Ported faithfully as always-populated
`[i8; 4]`, with the dead condition removed rather than translated
literally (translating `if f&1 != 0` would have been the *intended*, not
actual, behavior). See `tables.rs`'s `init_pieces` doc comment.

**Landmine: `PLT`'s title-fade literals use PICO-8's real hardware
"secret dark palette".** `hot_wax.p8:24,49,1783`'s `pal(j, PLT[...], 1)`
calls pass values like `0x8c` (140 = 128+12) — real PICO-8 color values
128-143, the hidden dark-palette bank `poke(0x5f2e, 1)` unlocks, not a
made-up encoding. `HotWaxState::pal_screen` now translates 128+ into an
internal 16-31 range (mirroring `Pico8Screen::pal`'s already-established
convention for the same feature) and `blit_to_rgb565` resolves it through
`pico8::data::PALETTE_RGB565_DARK`, the same table the shared renderer
uses.

**Deviation candidate (not yet decided, presentation phase territory):**
`_init()`'s own palette-fade loop (`for i=0,3 do ... flip() end`,
`hot_wax.p8:20-27`) synchronously calls `flip()` four times — no
equivalent exists in this host's async strip-rendering model (same
category as the `run()` restart-glitch `memcpy` loop, already flagged).
Not implemented; `_draw()`'s own per-frame fade
(`pal(j,PLT[DDRK[3-n][j]],1)` keyed off elapsed time `t`, not this
boot-time loop) is the one that actually matters for steady-state
visuals and is deferred to the phase that ports `draw_game`.

1. **`hot_wax/screen.rs`: the private framebuffer.** `IndexedFb` (8 KB,
   low-nibble-left packing) plus `spr`/`sspr`/`rectfill`/`circfill`/
   `circ`/`line`/`print`/`map` writing into it with plain bounds checks
   (no strip-clipping needed — see the plan's "why it must be private"
   note). Unit-test each against hand-computed pixel expectations, the
   same style as `pico8/renderer.rs`'s own tests.
2. **`screen.rs`: the rest of the gaps.** `mget`/`mset`/`fget`/`fset`
   over mutable map RAM seeded from `map.bin`, `sget`/`pset`/`pget` over
   the framebuffer and `gfx.bin`, draw-palette `pal`/`palt`/`pal_reset`,
   the separate display-palette layer for `pal(c,v,1)`, `fillp`, `camera`,
   `peek`/`poke`/`memcpy`, and `blit_to_rgb565` (reusing
   `pico8::renderer::fit_geometry` + `StripBuf::letterbox`).
3. ✅ **Data and skeleton.** Wire `gfx.bin`/`map.bin`/`sprite_flags.bin`,
   add `GameId::HotWax` to `define_games!`, `HotWaxLive` with a
   `GamePlugin` impl, `HotWaxSave`. Port `init_colors`, `init_pieces`,
   `init_circles`. Title screen itself deferred to phase 6/7 (it's
   `draw_game`'s `TITLE` branch, not part of the three init functions) —
   the on-screen placeholder is still the tiled sprite sheet.
4. ✅ **Turn loop.** `init_game`, `update_game`'s state machine,
   `new_piece`, `attempt_move`, `check_move`, `place`, `timer`,
   `check_lock`, `get_piece_bounds`, `get_piece_pt`, plus `camera.rs`
   (needed unconditionally by `update_game`/`init_game`, not originally
   scoped here — see the phase 4 status note above). Fire/gravity/
   particles are explicit no-op stubs (`fire.rs`/`gravity.rs`/
   `particles.rs`), as planned — logic is real and tested, but nothing
   new is visible on screen yet since `draw_board` (phase 6) doesn't
   exist.
5. ✅ **Fire (logic).** `spread_fire`, `burn`, `catch_fire`, `check_snuf`,
   `check_catch`, `check_bombs`, `boom`, `update_fires`, plus `rem_tile`/
   `add_score` (small enough and needed unconditionally, ported into
   `game.rs` rather than stubbed — same reasoning as phase 4's camera).
   `flame_at`, `draw_flame`, `draw_fire` (including the `light_up`
   screen-memory pass) deferred — see the phase 5 scope note above.
6. ✅ **Gravity.** `update_gravity` (the "verify g integrity" pass plus
   the main scan) with the three flood fills (`count`/`check`/`drop`)
   converted to explicit stacks; `HotWaxGame::gravdrop` now genuinely
   populated (and drained the same call, via `check_catch` — see
   `drop_group`'s own note) rather than permanently empty as phase 5 left
   it. See the stack-usage flag above before shipping.
7. **Presentation.** `draw_board`, `draw_fpiece`, `draw_stub`, `draw_ui`,
   particles, camera shake, `boom_fx`, the level-up and game-over flows,
   the restart glitch, and the deferred fire-rendering trio from phase 5.
   This is also where the placeholder sprite-sheet screen finally gets
   replaced with the real board.
8. **Persistence and integration.** `dget`/`dset` → `HotWaxSave` through
   `GameData`, flash key, storage-size accounting, then clippy and a size
   check on `ActiveGame`.

## Fidelity rules

- Port function by function, keeping the original names, and cite the
  source line in a comment on each (`hot_wax.p8:NNN`), as the Ardynia and
  Fissure Blade ports do.
- No behavioural "improvements" until the whole thing runs — including
  the leftover board debris, the dead `DARK` loop, and any timing that
  looks wrong.
- Where a deviation is unavoidable (audio, `pairs` iteration order),
  comment it at the site and record it in this file.
