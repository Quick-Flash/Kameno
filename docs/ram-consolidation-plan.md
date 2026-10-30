# RAM consolidation: one game arena, no linker overlays

## Goal

Game sessions share RAM through Rust enums instead of linker tricks.
`memory.x` describes hardware and plain placement only: no session overlay,
no `--no-check-sections`. Total linked main RAM goes down.

## Why

- `ActiveGame` (enum, capped at 57 KiB) and `session_scratch` (171 KiB arena,
  `.gb_session`) are never live at the same time, but both are reserved.
- `session_scratch` needs a lease (`TAKEN`/`LAST`/`release()`), `static mut`,
  "any bytes are valid" `unsafe`, and runtime offset math.
- Game Boy hot code is linked over the arena (`.gb_code`). That overlap forces
  `--no-check-sections`, which disables LLD's overlap check for the whole
  firmware.
- `UiRenderer` (holding `ScreenSession` → `GamesHost` → `ActiveGame`) is built
  by value at `supren/src/tasks/display.rs:237` and lives in the display task's
  future. That works only if the compiler builds it in place: `ActiveGame` is
  already larger than core 0's 32 KiB stack reserve.

## Steps

Each step builds, passes its checks, and is committed separately.

### 0. Revert the typed-union experiment

`git checkout` the uncommitted changes to `session_scratch.rs`, `cart.rs`,
`memory.x`, `build.rs` and `analyze.rs`. Record the baseline linked main RAM
from `cargo xtask build-release`.

### 1. Put `ScreenSession` in a static

- Hold the screen-session storage in a named `static` (initialized to
  `ScreenSession::Empty`), like `GLYPH_CACHE` and `STRIP_BUF_A/B` in
  `display.rs`.
- `UiRenderer` borrows it as `&'static mut ScreenSession` instead of owning it.
- No large value is ever built or moved by value. Variants are still filled
  through `InPlaceSlot`.

Done when: firmware works unchanged; the storage appears by name in
`memory.map`; the display task's future shrinks by about `ActiveGame`'s size.

### 2. Move session buffers into their games

- Drone sim: its renderer `Scratch` becomes a field of its live session type.
- Game Boy: `GbScratch` plus the ROM-cache pool become fields of the
  Game Boy's live type, with a named pool-size constant (currently what the
  arena leaves after code and `GbScratch`; pick an explicit size near today's).
- NES: `NesScratch` plus a `NES_CACHE_BYTES` (64 KiB) pool become fields of
  the NES live type.
- Large fields are initialized in place (`InPlaceSlot` / `init_in_place`),
  never built on the stack.
- Delete `session_scratch.rs`, `take_*`, `release()` and every caller's
  release bookkeeping (`drone_sim/mod.rs`, `gameboy/cart.rs` `Machine::drop`,
  `nes/live.rs`). Leaving the game drops the variant, which frees the memory.
- Raise the `ActiveGame` cap in `games/src/host.rs`
  (`active_game_size_is_known_and_bounded`) to the new largest variant.
- Remove the `.gb_session` block from `memory.x`.

Done when: no `static mut` session arena and no lease remain; the
`ActiveGame` size test passes with the new cap; linked main RAM is below the
step 0 baseline.

### 3. Game Boy code copied to RAM at boot

- Retag `.gb_ramfunc` functions to `.data.ramfunc`, the same as the existing
  RAM functions (`drone_sim/renderer.rs` `draw_band`, `ui/ink.rs`).
  cortex-m-rt copies `.data` to RAM at boot. The linker marks `.data`
  executable, so the panic prover already disassembles and checks it.
- Remove the `.gb_code` block from `memory.x`, `load_gb_code`,
  `diag::code_loaded`'s runtime base (the code address is now fixed at link
  time), and `--no-check-sections` from `supren/build.rs`.
- Leave `.nes_code` in flash as is.

Done when: `memory.x` has no session or Game Boy blocks, and the link passes
with overlap checks on; the Game Boy runs at its current speed.

### 4. Tooling

- `supren-build` treats `.gb_code`/`.nes_code` as overlays sharing RAM
  addresses and tags addresses by "domain" (`no_panic.rs` around 1060–1150,
  `no_panic/dwarf.rs`, `nes_play_device.rs`, `analyze.rs` tests). With nothing
  sharing addresses, drop `.gb_code` (its functions are ordinary `.data`
  code now) and remove the domain tagging that existed only for the overlay.
  Check whether the Game Boy profiler (`gb_play_device.rs`, `diag.rs`) needs
  the Game Boy functions' addresses from somewhere other than `.gb_code`. Update the tests and
  fixtures that build overlay-shaped disassembly.

Done when: `cargo xtask no-panic` passes and still reports the Game Boy hot
functions (check they appear in its output, not just that it passes).

## Verification (whole change)

- `cargo xtask pre-commit` passes.
- Report linked main RAM before/after, `ActiveGame` size, and the size of
  the new RAM code section.
- On device: drone sim, a Game Boy title (Pokémon Puzzle Challenge for cache
  pressure) and an NES title start, run, exit, and switch between each other.

## Out of scope

- Deciding which functions deserve RAM (profile-driven hot set) and a shared
  RAM-function mechanism for GB/NES. All current GB hot code goes to RAM for
  now; the NES stays in flash.
- Removing the `.nes_ramfunc` attributes or the `.nes_code` section.

## Outcome

Commits on `emulation`: step 1 `54ebcc6`, step 3 `e1fc164` (done before step
2: the Game Boy code overlay sat on the arena step 2 deletes), step 2
`5f0728f`, step 4 `4643a3a`. Later NES work (all mappers, runner, board
CHR RAM; `docs/emulators/nes-panic-policy.md`) left linked RAM at
440.05 KB.

| Release build                | Before      | After       |
| ---------------------------- | ----------- | ----------- |
| Linked main RAM              | 440.19 KB   | 440.01 KB   |
| Flash                        | 6.02 MB     | 5.97 MB     |
| Display task future (`POOL`) | 61,184 B    | 10,616 B    |
| Screen session storage       | in `POOL`   | 192,328 B `.bss` static |
| Session arena (`.gb_session`) | 171,112 B  | gone        |
| Game Boy hot code            | 29,240 B overlay | 29,240 B in `.data` |
| Largest stack frame          | 10,496 B    | 10,496 B    |

RAM is about even, not lower. The Game Boy is the largest session and
already used both areas at once: its 50 KB machine in `ActiveGame` plus the
whole arena (scratch, pool and overlaid code). Folding the areas removes no
Game Boy bytes, and its code is now resident. RAM comes back from shrinking
`gameboy::cart::POOL_BYTES` (112 KiB, from the arena's 114,808-byte
remainder) or from loading emulator code into the session again.

`cargo xtask no-panic` reports the same 15 functions (35 sites) as the
commit before step 1, so it does not pass, but nothing new fails. The new
layout let the prover see Balmung's `drop_update` `unreachable!()`, which
inlining used to delete; it now returns `None` for a non-drop kind instead.
The prover disassembles the 23 `supren_gb` functions now in `.data`.

Deviations from the plan:

- Step 4 keeps the prover's overlay support (`no_panic.rs`, `dwarf.rs`): it
  is generic, harmless with no overlapping sections, and what a shared
  RAM-code mechanism would need again. `.gb_code` is now only a name in its
  unit tests.
- The Game Boy profiler covers `.data` from `__sdata` in 64-byte buckets
  (was 32 bytes from the session start), so the histogram stays 4 KiB.
- `ActiveGame`'s size test passes under `cargo xtask test`, which tests
  `supren-games` alone. Testing it together with `supren-nes` enables every
  mapper, and the NES session then exceeds the cap (it failed to compile
  before, as its pool length went negative).
