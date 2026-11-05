# Cleanup phase 2: task specs

Phase 2 of `docs/cleanup-debt.md`. Tasks 1–3 are small and mechanical;
task 4 changes structure and task 5 extends the panic prover. The goal of the phase is a green
`cargo xtask pre-commit`, which today fails only on no-panic (item 12).
Each task is written so a model or person without the history can do it.
Do the tasks in order; each is one commit.

Tasks 1–3 suit a cheap model working in batches. Tasks 4 and 5 need design
judgment and should be done by a stronger model, or reviewed by one.

## Rules for every task

- Work on branch `emulation-rebased`. Don't push.
- Commit messages: imperative subject under ~70 characters, then a body
  saying what changed and why. **No `Co-Authored-By` or other AI
  attribution lines.**
- Behavior must not change unless the task says so. If a step seems to
  need a behavior change, stop and report it.
- Files are LF. New source files start with the MPL-2.0 header. Don't add
  `heapless` collections, `#[allow]`s or new dependencies.
- Format with `cargo xtask fmt`, not `cargo fmt`: `cargo fmt` doesn't reach
  `supren-nes/src/nes_mapper/*.rs` (the modules are declared in a macro).
- Compile after each batch. Host checks don't build the firmware: anything
  under `#[cfg(target_os = "none")]` is only checked by `cargo xtask
  clippy`, `build-release` and `no-panic`, so run `cargo xtask clippy`
  before committing.
- An `unsafe` block or `#[cfg]` you move must keep covering exactly what it
  covered: removing a block's braces moves its attributes onto the first
  statement only (this broke mapper 31's firmware build in phase 1).

### Gates

Every task must pass all of these before its commit. Baselines as of
commit `25fbf77`:

| Command | Must show |
| ------- | --------- |
| `cargo test -p supren-nes` | 89 passed, 1 ignored (plus 1 bin test) |
| `cargo test -p supren-games` | 1813 passed, 19 ignored |
| `cargo test -p supren-build` | 90 passed, 1 ignored |
| `cargo check -p supren-nes --no-default-features --features mapper0,mapper1,mapper2,mapper3,mapper4,mapper7,mapper9 --all-targets` | no errors or warnings |
| `cargo xtask clippy` | exit 0 |
| `cargo xtask build-release` | builds; `RAM:` 435.38 KB or less; `max frame:` 33536 bytes or less; FLASH within ±1% of 6.51 MB; "Session RAM code check" passes |
| `cargo xtask no-panic` | at most 2 failing functions (`UiRenderer::update`, `UiRenderer::handle_input`); after task 5, none |

`no-panic` takes 1–10 minutes; run it once per task, at the end.

## Task 1: remove the lint allows this branch added

**Problem.** `git diff master...HEAD` adds these allows; they should go
(project rule: make the lint unnecessary, don't silence it):

| File | Allow | Fix |
| ---- | ----- | --- |
| `supren-core/src/ui/pages/widgets.rs` (6) | `too_many_arguments` | see below |
| `supren-core/src/ui/pages/elrs.rs` (1, near line 637) | `too_many_arguments` | see below |
| `games/src/host.rs` (1) | `too_many_arguments` | see below |
| `games/src/hot_wax/fire.rs` (1), `hot_wax/particles.rs` (1) | `too_many_arguments` | see below |
| `games/src/celeste/game.rs` (`obj_collide`) | `needless_range_loop` | iterate; keep the proof |
| `games/src/drone_sim/race_field.rs` | `excessive_precision`, `approx_constant` | fix the literals |
| `games/src/gameboy/cache.rs` (`dirty`) | `dead_code` | delete the function |
| `supren-build/src/ram_code.rs` (`images`) | `reversed_empty_ranges` | track the bounds as `Option<(u64, u64)>` |

Leave allows that predate the branch (`celeste2` and others not listed),
and these branch allows, which have reasons outside this task:

- `supren-nes/src/lib.rs` crate-level allows (`dead_code`,
  `non_camel_case_types`, `unused_mut`, ...): the C port's style; they go
  with phase 3 (item 3).
- `supren-nes/src/hooks.rs` `#![allow(unused_unsafe)]`: builds without any
  mapper that installs a hook leave that hook's `call` with no unsafe
  operation.
- `manual_async_fn` in `supren/src/tasks/emu.rs` and
  `task-runtime/src/manifest.rs`: the `impl Future + Send` signature
  states the `Send` bound the cross-core scheduler relies on.

Check with
`git diff master...HEAD | grep -E '^\+.*#!?\[allow\('`: when done it
prints only the allows in that list.

**`too_many_arguments`.** Clippy allows 7. Bring each function to 7 or
fewer by grouping parameters that always travel together into one value
that already exists: an `(x, y)` pair becomes
`embedded_graphics::prelude::Point` (or `(i32, i32)` if the crate doesn't
already use `Point` there), `(w, h)` becomes `Size`. Don't add a context
struct or builder. Update every call site. `widgets::text` and its
siblings have many callers across `supren-core/src/ui/pages/`; change one
function and all its callers per batch, and compile.

**`obj_collide`.** It is an index loop because the prover needed the
optimizer's range facts to drop a bounds check. Rewrite it with
`iter()`/`iter_mut()`/`zip`/`enumerate`, keeping `#[no_panic]`. If the
prover then fails on it (`cargo xtask no-panic`), try slice patterns or
`get`, and if nothing proves, stop and report instead of restoring the
allow.

**`race_field.rs`.** Generated data. `excessive_precision`: shorten each
flagged literal to the digits `f32` keeps (clippy's suggestion), which
doesn't change the value. `approx_constant`: replace the flagged literal
with the named constant (`core::f32::consts::PI` etc.) only if the value
is exactly that constant in `f32`; otherwise report it.

**Done when.** The grep prints nothing and the gates pass.

## Task 2: promote provable `#[panic_unproven]` functions

**Problem.** `cargo xtask no-panic` reports "3 #[panic_unproven]
function(s) look provable".

**Change.** Run `cargo xtask no-panic --upgrades`, which lists them. For
each, replace `#[panic_unproven(reason = ...)]` with `#[no_panic]` (import
`no_panic` if the file doesn't). Don't change the function bodies.

**Done when.** `no-panic` reports 0 provable `#[panic_unproven]` functions
and still at most the 2 known failures.

## Task 3: keep mappers 31 and 176 out of the firmware

**Problem** (`docs/cleanup-debt.md` item 10). Neither board works on the
device:

- Mapper 31 fills a 32 KiB `prg_buf` from the ROM image, which exists only
  on the host (`#[cfg(not(target_os = "none"))]` in `mapper31_load_4k`).
  On the device its PRG banks are never loaded.
- Mapper 176 maps CHR into its WRAM through `MapperState::chr_ram()`,
  which the host path the firmware uses never consults.

**Change.** In `supren-nes/src/mappers.rs`, change both entries' predicate
from `feature = "mapper-all"` to
`all(feature = "mapper-all", not(target_os = "none"))`. The firmware's
loader then returns `NES_ERROR` for them, which the session reports as an
unsupported mapper. Then fix what no longer compiles on the firmware:

- `MapperState::mapper31_prg_buf` and the `chr_ram`/`chr_ram_mut` arms for
  176 (`mapper_state.rs`) take the same predicate.
- `nes_cpu.rs` matches `MapperState::Mapper31` and passes a `mapper31`
  slice through the PRG read path (lines ~26–60, 157, 245–400, 517).
  Give the `Mapper31` match arms the same `#[cfg]`; where a `mapper31`
  slice is built from `mapper31_prg_buf()`, use the existing `&[]`
  fallback on the firmware. Don't restructure the PRG read path: it is
  NES hot code in RAM.
- `PrgBank::Mapper31` (in `nes.rs`) may stay; if it becomes unused on the
  firmware and warns, gate it too.

Host tests keep both mappers.

**Done when.** `cargo xtask clippy` and the gates pass; `build-release`
RAM and the Session RAM code check are no worse; `cargo test -p
supren-nes` still runs the mapper 31/176 tests. Update item 10 in
`docs/cleanup-debt.md`: "kept out of the firmware until routed through
the host".

## Task 4: hold `NesLive`'s storage as one value

**Problem** (`docs/cleanup-debt.md` item 7). `NesLive`
(`games/src/nes/live.rs`) owns its buffers in `storage:
MaybeUninit<Storage>` but reaches them through eleven fields of
`Option<&'static mut ...>` (`vm_slot`, `host_slot`, `cache_tables`,
`prg_ram`, `chr_ram`, `audio_samples`, `audio_ring`, `profiler`, `roms`,
`pool`, `queue`), lent by `install_own_scratch` and re-lent by
`ensure_scratch`. `start_named` `take()`s and `unwrap()`s them;
`clear_scratch` and `scratch_held` track which are out.

**Change.** Delete the eleven `Option` fields, `scratch_held`,
`ensure_scratch` and `clear_scratch`. Code that needs a buffer borrows it
from `storage` where it needs it (a private accessor per buffer, or one
`fn storage(&mut self) -> &mut Storage`). The borrows the emulator keeps
while a game runs (`Nes<'static, NesHost>`, the host context, cache
tables, RAM, pool, queue) are still handed out once in `start_named`;
`drop_vm` ends them. Make the two states explicit with a small enum
(for example `Machine::Idle` / `Machine::Running`) instead of the
`vm_live`/`host_live` pair, if that removes checks.

- `storage` must stay where it is: the session is built in place in the
  static screen session and doesn't move (item 6 covers the `'static`
  borrows themselves; don't fix that here).
- Keep `#[no_panic]` where it is today. The `unwrap()`s in `start_named`
  should disappear; if `start_named` and `refresh_list` then prove, make
  them `#[no_panic]`.
- The NES test `Harness` builds a `NesLive` with separately leaked
  buffers; keep the tests working, adapting the harness to lend through
  the same storage if that is simpler.

**Done when.** No `Option<&'static mut` remains in `NesLive`, no
`unwrap()` remains in `live.rs` outside tests, and the gates pass. On the
device (or noted as not yet checked): start a ROM, leave, start another.

## Task 5: a panic boundary for the emulator sessions

**Problem** (`docs/cleanup-debt.md` item 12). `no-panic` fails
`UiRenderer::update` and `UiRenderer::handle_input`. From
`GamesHost::tick`/`handle_input` they reach the Game Boy and NES
sessions, which call the SD card through `&'static dyn RomStore` (the
firmware's `gb_card::Store`: `embedded-fatfs` and `sdspi` under
`block_on`) and start the emulator cores (`supren-gb`, `supren-nes`). That
code is outside the panic policy and has panic sites. A static store would
still reach it. Moving card I/O to the SD task was considered and
rejected: it costs a cross-task job system and a busy gate on the session
to fix two proofs, while card I/O happens only at menu time.

**Decision.** Give the prover a narrow, documented trust boundary. A
function marked `#[panic_boundary(reason = "...")]` is not proven, but
calls *into* it don't make the caller fail. The callers' own bodies, and
everything else they call, stay proven. Boundaries are reported
separately, so the debt stays visible.

**Changes.**

1. **Macro** (`supren/crates/supren-no-panic/src/lib.rs`): add
   `panic_boundary`, validating `reason` like `panic_unproven`. Unlike the
   other two markers it changes codegen: it emits the function with
   `#[inline(never)]` added. Inlined, the boundary's body and its traps
   would land inside the caller's DWARF ranges and fail the caller anyway.
   Say so in the module docs.
2. **Scanner** (`supren-build/src/no_panic.rs`, `Scanner::record`): a third
   `Policy::Boundary`. Having more than one of the three attributes is an
   error, as `no_panic` + `panic_unproven` is today. Boundaries satisfy the
   "every function in a checked path has a marker" rule.
3. **Propagation** (the loop after "Propagate through call graph until
   stable"): resolve each boundary function to its ELF symbol(s), the same
   way `#[no_panic]` functions are matched to DWARF. Ignore call edges
   whose callee is a boundary symbol, both when propagating `may_panic`
   and when listing a caller's panic sites. Only direct calls (`bl`) to the
   boundary's out-of-line symbol are trusted; an indirect call stays
   unverified.
4. **Checks the prover enforces:**
   - a boundary function with an inlined copy (a DWARF inlined
     subroutine) is an error naming it, since `#[inline(never)]` should
     prevent that;
   - a boundary that no `#[no_panic]` function calls is reported as
     unused, so stale boundaries get removed.
5. **Report:** a "panic boundaries" section listing each boundary with
   file:line and reason, and its count in the coverage summary next to
   `#[panic_unproven]`.
6. **Tests.**
   - `supren-build/tests/fixtures/panic_fixture`: add a
     `boundary_card_io` that panics, marked `#[panic_boundary]`, and an
     `ok_calls_boundary` that calls it and must be proven. Call both from
     `_start`, then run `cargo xtask regen-panic-fixture`.
   - `fixture_tests.rs`: assert `ok_calls_boundary` is proven and the
     boundary is listed as one.
   - A scanner unit test for the attribute conflicts.
7. **Use it** in `supren/crates/games/src`. Place boundaries as deep as
   possible, on the functions that actually go into card or core code, so
   the session logic above them stays proven. Candidates are the
   `#[panic_unproven]` functions reached from the sessions'
   `tick`/`handle_input` (`rg 'panic_unproven\(reason' nes/live.rs
   nes/battery.rs gameboy/mod.rs gameboy/cart.rs`): `refresh_list`,
   `start_named`, the battery-save and leave paths, `board_chr_ram`, and
   the Game Boy equivalents. Where a function mixes session logic with one
   card call, prefer splitting the call into a small boundary function
   (for example `fn list_roms(store, roms) -> Option<usize>`) over marking
   the whole function. Calls to `RomStore::acquire` are indirect, so wrap
   them in a boundary as well. Iterate with `cargo xtask no-panic`: each
   failing site it prints names the next call to put behind a boundary or
   prove.
8. **Docs:** the panic-policy paragraph in `AGENTS.md` and
   `docs/panic-free-progress.md` describe the third marker and when it is
   acceptable: calls into code outside the policy that can't be proven,
   not as a shortcut for provable code.

**Don't.** Don't mark `UiRenderer`, `GamesHost` or session `draw` paths as
boundaries. Don't change the runners. Don't use a boundary where the
callee could be proven with reasonable work.

**Done when.** `cargo xtask no-panic` reports 0 failing functions and
lists every boundary with its reason; `cargo xtask pre-commit` passes; the
gates pass, including `cargo test -p supren-build` with the new fixture
cases. Report the number of boundaries. In `docs/cleanup-debt.md`, mark
item 12 done and record the boundaries as the remaining debt. Removing
them belongs to item 6/7-style work, or to card I/O on its own task if
that is ever wanted for its own sake.

## After phase 2

Update `docs/cleanup-debt.md`: mark items 7, 10, 12 and 13 done with their
commits. Phase 3 candidates, by payoff: item 3 (narrow `unsafe` in
`supren-nes`; mechanical, suits batches like phase 1 task 2), item 5 (one
generic runner), item 6 (pinned session storage instead of `'static`
self-borrows), item 9 (retire memory mode), and the item 14 device pass.
