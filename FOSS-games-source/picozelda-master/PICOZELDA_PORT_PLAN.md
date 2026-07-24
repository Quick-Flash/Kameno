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
- ✅ **Phase 10 (tests + clippy clean)** — 949 tests pass. Clippy clean.
  `sspr_scaled` removed from `celeste::renderer` (the Lua source draws
  sprites at 2× in a 128×128 canvas; this port draws at 1× in the same
  canvas and lets FIT_SCALE=2 double physically — no stretch-blit needed).
  The one non-zoom use of `sspr_scaled` (state-6 fall-into-hole shrink
  animation) was approximated with a center-crop `sspr` instead.
- **Pending**: on-device verification only.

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
