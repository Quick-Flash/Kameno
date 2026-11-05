# Cleanup phase 3: task specs

Phase 3 of `docs/cleanup-debt.md`: what is left after phase 2, ordered so
each task makes the next one smaller. Tasks 1–4 are mechanical and suit a
cheap model working in batches. Tasks 5–7 change structure and need a
stronger model, or review by one. Do the tasks in order; each is one
commit unless it says otherwise.

## Rules for every task

- Work on branch `emulation-rebased`. Don't push.
- Commit messages: imperative subject under ~70 characters, then a body
  saying what changed and why. **No `Co-Authored-By` or other AI
  attribution lines.** Never stage `.idea/Supren.iml`; never `git add -A`.
- Behavior must not change unless the task says so. If a step seems to
  need a behavior change, stop and report it.
- Files are LF. New source files start with the MPL-2.0 header. Don't add
  `heapless` collections, `#[allow]`s or new dependencies.
- Format with `cargo xtask fmt` (it also reaches the NES mapper files,
  which `cargo fmt` doesn't).
- Host checks don't build the firmware. Code under
  `#[cfg(target_os = "none")]` is checked only by `cargo xtask clippy`,
  `build-release` and `no-panic`, so run `cargo xtask clippy` before every
  commit.
- An `unsafe` block or `#[cfg]` you move must keep covering exactly what it
  covered. Removing a block's braces moves its attributes onto the first
  statement only; in phase 1 that broke mapper 31's firmware build.

### Gates

Every task must pass all of these before its commit. Baselines as of
commit `f48c314`:

| Command | Must show |
| ------- | --------- |
| `cargo xtask pre-commit` | passes (it runs fmt, clippy, unused-deps, tests, clean builds, no-panic and licenses) |
| `cargo test -p supren-nes` | 89 passed, 1 ignored (plus 1 bin test) |
| `cargo test -p supren-games` | 1813 passed, 19 ignored |
| `cargo test -p supren-build` | 92 passed, 1 ignored |
| `cargo check -p supren-nes --no-default-features --features mapper0,mapper1,mapper2,mapper3,mapper4,mapper7,mapper9 --all-targets` | no errors or warnings |
| `cargo xtask build-release` | `RAM:` 435.38 KB or less; `max frame:` 33024 bytes or less; FLASH within ±1% of 6.50 MB; "Session RAM code check" passes |
| `cargo xtask no-panic` | 0 failing functions; boundary count no higher than 21 |
| NES trace baseline (below) | every captured trace identical (tasks 3–5 only) |

**NES trace baseline (task 1).** Run, from the repo root:

```sh
cargo xtask emulator-fetch   # once: downloads the pinned test ROMs
CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console nes --corrected
(cd target/emulators/nes-corrected-accept && sha256sum -c --quiet ../../../tools/emulators/nes-rust-baseline.sha256)
```

The `sha256sum -c` must print nothing. `emulator-accept` itself exits 1
and reports `5/17 match corrected C` in debug and release; that is
expected. Since `c3f75d4` (APU audio quarter counter kept separate from
the frame sequencer) the Rust core's audio sample hash (`pcm_hash`, the
last hash on each checkpoint line) differs from the corrected C reference
on 12 cases. CPU state, memory and frame hashes still match. `c3f75d4^`
passes 17/17. The baseline file holds the digests of every captured trace
and serial output at `f48c314`, so any change to emulation output shows.
`CARGO_PROFILE_RELEASE_PANIC=abort` is needed because the workspace's
release profile uses `immediate-abort`, which host builds can't link.

`pre-commit` takes a while; run it once per task, at the end. While
working, use the narrower commands.

## Task 1: record the NES acceptance baseline

**Problem** (`docs/cleanup-debt.md` item 14). The byte-exact NES trace
check, `cargo xtask emulator-accept --console nes --corrected`, has never
been run on this branch (the machine had no `python3`; it has one now).
The edition migration, the enum hooks and phase 1's rewrites are covered
only by unit tests. Tasks 3–5 rewrite NES core code, so they need this
check as a gate.

**Change.** Run it, at `f48c314` before anything else. If it passes,
record the command and its summary output at the top of this file's
Gates section (replace "as recorded by task 1"). If it fails, don't fix
anything: bisect between `master` and `HEAD` for the first failing commit
(`git bisect run` with the command), record the result in
`docs/cleanup-debt.md` item 14, and stop the phase for a decision. If it
can't run at all (missing ROMs, tools or reference sources), record
exactly what is missing and continue without this gate.

**Done when.** The result is recorded. This task commits only docs.

## Task 2: remove the `expect`s behind panic boundaries

**Problem.** Phase 2 placed 21 `#[panic_boundary]` functions (listed in
`docs/cleanup-debt.md` item 12). Some are boundaries only because the
emulator core they call has a cheap panic site. For example,
`nes/battery.rs` `battery_len` exists because `Nes::battery_len` has an
`expect`, and `nes/live.rs` `cartridge_info` because `Nes::cartridge()`
has one. Card I/O (`gameboy/store.rs` wrappers) and core initialization
genuinely reach unprovable code and stay.

**Change.** For each boundary that isn't one of the six `store.rs`
`RomStore` wrappers or the two runner `wake`s:

1. Find why its body may panic (`cargo xtask no-panic` with the marker
   temporarily changed to `#[no_panic]` prints the sites).
2. If the cause is an `expect`, `unwrap`, index or slice in `supren-nes`
   or `supren-gb` that the project rules can remove (return an `Option`
   the caller already handles, `get`, exact-size arrays, slice
   patterns), remove it there, without changing behavior for valid input.
3. Mark the function `#[no_panic]`, or inline it back into its caller if
   it only existed as a boundary.

Leave a boundary in place when its callee does real work outside the
policy, such as core init or the card. Don't put `supren-nes` or
`supren-gb` under the policy here.

**Done when.** no-panic reports 0 failing functions and fewer
boundaries. Report the count before and after and which ones remain, with
the reason each stays. Update item 12's list.

## Task 3: fix what `supren-nes`'s blanket allows hide

**Problem.** `supren-nes/src/lib.rs` has seven crate-wide allows from the
C port. Four of them hide about 84 real warnings: `unused_mut` (42),
`unused_assignments` (18), `dead_code` (13 functions, plus a pair of
methods) and `unused_variables` (10).

**Change.** Delete `#![allow(dead_code)]`, `#![allow(unused_mut)]`,
`#![allow(unused_assignments)]` and `#![allow(unused_variables)]`, then
fix each warning:

- `unused_mut`: drop the `mut`.
- `unused_assignments`: drop the dead store, keeping any call with side
  effects that produced it.
- `unused_variables`: drop the binding, or prefix it with `_` where it's a
  parameter whose signature is fixed (hooks, the C-port API).
- `dead_code`: a function unused in every configuration is deleted. Check
  the firmware (`cargo xtask clippy`), the mapper-subset check and
  `--all-targets` first: something unused in one configuration and used
  in another gets a matching `#[cfg]`, not deletion.

Keep `non_camel_case_types`, `non_snake_case` and
`non_upper_case_globals`: they cover the C port's names (`nes`,
`mapper4_register_t`, ...), and renaming them across 194 files is churn
with no payoff. Add a comment above them saying so.

Batches: one lint at a time, compiling after each.

**Done when.** `lib.rs` keeps only the three naming allows, `cargo check
-p supren-nes --all-targets` and the mapper-subset check have no
warnings, and the gates pass.

## Task 4: make mapper functions safe

**Problem** (`docs/cleanup-debt.md` item 3). `supren-nes` has 1,080
`unsafe fn`s, 1,030 of them in `src/nes_mapper/`. They are `unsafe`
because the C port's were, and the 2024 edition migration wrapped each
body in one `unsafe { ... }` block. Since phase 1's state helpers and the
mapper helpers in `nes_mapper.rs` being safe, most mapper functions do no
unsafe operation at all. As written, nobody can see which ones do.

**Change.** Per mapper file, in file-name order, 15 files per batch:

1. Remove `unsafe` from every function signature in the file, and remove
   the whole-body `unsafe {` wrapper with its closing brace (dedent the
   body). Watch for attributes on the wrapper (see the rules above).
2. Compile (`cargo check -p supren-nes --all-targets`). Each error
   "call to unsafe function ... requires unsafe block" marks a real
   unsafe operation: wrap just that expression in `unsafe { }` with a
   `// SAFETY:` comment stating why it holds. If a function's whole job
   is unsafe, keep it `unsafe fn` with a `# Safety` doc section instead.
3. Hook `call`s in `hooks.rs` and `init_selected_mapper` in
   `nes_mapper.rs` call these functions inside `unsafe` blocks. Where
   that block now holds no unsafe operation, the `unused_unsafe` warning
   is expected while the work is in progress; once all mappers are
   converted, narrow or remove those blocks too, and drop
   `#![allow(unused_unsafe)]` from `hooks.rs` if nothing needs it.
4. The state helpers (`state`/`state_ref`) keep their `unsafe` block and
   SAFETY comment; that is the one real invariant per mapper.

Don't change logic, arithmetic or control flow.

**Done when.** Report the `unsafe fn` and `unsafe {` counts in
`supren-nes` before and after; every remaining `unsafe {` in
`src/nes_mapper/` has a `// SAFETY:` comment; the gates pass, including
the acceptance check; FLASH and RAM are unchanged within rounding.

## Task 5: retire the host-less memory mode

**Problem** (`docs/cleanup-debt.md` item 9). `supren-nes` still supports
running without a host: `nes_rom::nes_load_rom` loads a ROM image into
memory, and the PPU then reads CHR from each mapper's own `chr_ram`
array (37 `chr_ram:` fields under `src/nes_mapper/`). The firmware and
the instance API always run with a host (`nes.bus.host`). Only
`output.rs`'s test (line ~318) and the reference runner
(`src/bin/nes_reference.rs`, line ~652) use memory mode. It doubles the
CHR paths and hid broken CHR RAM over 8 KiB on the device.

**Change.**

1. Move `output.rs`'s test and `nes_reference.rs` onto a host, the way
   the instance API and the core tests built on it already run. Reuse
   the existing host types; don't write a new one.
2. Delete `nes_load_rom`, the host-less branches (`bus.host` being
   `None`: about six sites in the PPU, CPU and mapper helpers), and every
   mapper's inline `chr_ram` array with its uses. CHR RAM then lives
   only in the host (`cartridge::board_chr_ram_bytes` sizes it).
3. `MapperState::chr_ram`/`chr_ram_mut` and their callers go away if
   nothing is left to return. `MapperState` shrinks; report its size
   before and after (`size_of` in a test).
4. Make `nes.bus.host` non-optional if, after this, nothing ever
   constructs it as `None`, and only if that is a small change.
   Otherwise note it as follow-up.

**Done when.** `rg "nes_load_rom|chr_ram:" supren/crates/supren-nes/src`
finds nothing outside the host; the reference runner still produces the
same output (the acceptance check is the gate); the gates pass, with RAM
no worse.

## Task 6: one generic emulator runner

**Problem** (`docs/cleanup-debt.md` item 5). `games/src/gameboy/runner.rs`
(148 lines) and `games/src/nes/runner.rs` (201 lines) are near copies:
an `AtomicPtr` to the published machine, a `BUSY` flag that `revoke`
spins on, a restart flag, a deadline loop with catch-up, and a waker
stored as `*mut ()` and `transmute`d back to `fn()`. The firmware's
`emu_task` (`supren/src/tasks/emu.rs`) calls both `step`s every time.

**Change.** One `Runner<M: Machine>` in `games/src/runner.rs`, with
`publish`, `revoke` and `step`. `Machine` provides `run_frame` and the
frame period, and whatever per-emulator hooks the two runners differ in
(read both first; the NES one also paces against the display, see
`docs/emulators/nes-ram-code-plan.md#frame-pacing-the-rolling-picture-bug`).
Keep one static runner per emulator. Store the waker as a typed `fn()`,
not a `transmute`d pointer; it stays a `#[panic_boundary]` because it's
the firmware's. `emu_task` keeps calling both runners.

- The runners' `step` and `run_frame` are hot (session RAM code). Keep
  their `#[inline]` and `link_section` attributes, and check the Session
  RAM code check and the per-frame cost on the device (`nes-play`/`gb-play`
  diagnostics) or note it as not yet checked.
- Don't merge the two machines' types.

**Done when.** One runner type, the two modules reduced to their
`Machine` impls and statics, no `transmute` left in either, and the gates
pass with RAM no worse.

## Task 7: sessions that don't lend `'static` borrows of themselves

**Problem** (`docs/cleanup-debt.md` item 6). The Game Boy's
`Machine::init_in_place` (`gameboy/cart.rs`) and the NES's `start_named`
(`nes/live.rs`, via phase 2's `lend`) borrow their own `storage` field as
`&'static mut` and hand those borrows to the emulator. That is sound only
because the session is built in place in the static screen session and
never moves while the borrows live. The type system doesn't know this;
comments do.

**Design** (pick one, write down why in the commit):

- **A. Storage outside the session.** The static that owns the screen
  session slot also owns each emulator's storage, and the session borrows
  it, with the slot's lifetime. Simple, but storage for both emulators
  exists at once unless the slot is a union like the session slot.
- **B. A pinned slot.** The screen session slot hands out
  `Pin<&mut T>`, and the emulator types take a lifetime instead of
  `'static`. This is the precise fix, but it touches `supren-nes`'s
  `Nes<'static, ...>` and `supren-gb`'s equivalents.

Start with a short design note (`docs/session-storage.md`) comparing the
two against the actual types and RAM layout, and stop for review before
implementing if B's lifetime changes reach more than the two emulator
crates' top-level types.

**Done when.** No session borrows itself as `'static`; the static
session's RAM is no larger (Session RAM code check passes); the gates
pass. Device check (or noted as not yet checked): start, leave and start
again for both emulators.

## Not in this phase

- **Item 8, the line queue's spin waits.** Measured: the waits aren't
  the cost, so they stay until a device profile says otherwise.
- **Item 14, the device pass.** It needs the radio and its owner. Before
  merging to `master`, run through the device checks the phase 2 and 3
  commits list as not yet checked.
- **Card I/O on the SD task.** Rejected in phase 2 (`cleanup-phase2.md`
  task 5); the boundaries cover it.

## After phase 3

Update `docs/cleanup-debt.md`: mark items 3, 5, 6 and 9 done with their
commits, record the final `unsafe` counts and boundary count, and list
what is still open, which should be only the device pass and item 8.
