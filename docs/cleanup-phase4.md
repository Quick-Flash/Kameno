# Cleanup phase 4: idiomatic emulator cores

Phases 1–3 made the emulator cores safe to change: one mapper table, no
blanket allows, safe mapper functions, no memory mode, one runner, and
byte-exact regression gates. What is left is turning the C ports into
ordinary Rust. This phase carries the unfinished work of the earlier NES
idiomatic-Rust plan and the GB cleanup goals, which have been removed.

Where the code stands (at `2762718`):

| | `supren-nes` | `supren-gb` |
| - | - | - |
| Lines | 44,755 | 8,770 |
| `unsafe {` blocks | 379 (mostly the per-mapper `state()` helpers) | 5 (`link_section` attributes) |
| `static mut` | 19 (lookup tables, never written) | 0 |
| C type names (`*_t`) | 301 | 0 |
| `wrapping_*` and `as` casts | 8,023 (6,180 in mappers) | 668 |
| Crate-level allows | 3 (C naming) | 0 |

`supren-nes` is C with Rust syntax. The main problems:

1. **One machine struct, `nes`, passed as `&mut nes` to nearly everything.**
   CPU, PPU, APU, mapper and cartridge are fields of one struct, so no
   component can be borrowed apart from the others.
2. **C names**: `mapper4_register_t`, `nes.nes_cpu.PC`, `nes_` prefixes.
3. **C integer promotion spelled out**:
   `((x as u32 & 0x7_u32) as u8)` for `x & 7`.
4. **Mapper state as one enum with `unsafe` accessors**, plus hook enums
   that stand in for C function pointers.
5. **Zeroed construction** (`zeroed()`, `*_init_in_place`).

`supren-gb` is much closer: its remaining issues are a flat `Gb<H>` with
loose cartridge/MBC fields, `u8` flags, register accessor boilerplate, and
C names in the APU.

Tasks 1–6 are mechanical and suit a cheap model working in batches. Tasks
7–10 change structure and hot paths and need a stronger model, measured
on target. Do the tasks in order; each is one commit unless it says
otherwise. Within a task, large mechanical work may be several commits,
one per batch.

## Rules for every task

- Work on branch `emulation-rebased`. Don't push.
- Commit messages: imperative subject under ~70 characters, then a body
  saying what changed and why. **No `Co-Authored-By` or other AI
  attribution lines.** Never stage `.idea/Supren.iml`; never `git add -A`.
- **Behavior must not change.** Every task is a refactor. The trace gates
  below are the proof; never update a baseline or expected file to make a
  task pass.
- Preserve arithmetic widths and wraparound. A cast or `wrapping_*`
  removed must be provably redundant (the value already fits, or the
  operation can't overflow at that width). When unsure, keep it.
- Files are LF. New source files start with the MPL-2.0 header. No
  `heapless` collections, no new `#[allow]`s, no new dependencies.
- Format with `cargo xtask fmt` (it reaches the NES mapper files, which
  `cargo fmt` doesn't).
- Host checks don't build the firmware. Run `cargo xtask clippy` before
  every commit.
- An `unsafe` block or `#[cfg]` you move must keep covering exactly what it
  covered. Removing a block's braces moves its attributes onto the first
  statement only.
- Hot code runs from RAM (session RAM code: `docs/ram-code.md`). Keep
  `#[inline]`, `#[inline(never)]` and `link_section` attributes, and the
  hook `call`s out of line; inlining them once doubled `nes_opcode` and cost
  about 6 ms per frame.

### Gates

Every task must pass all of these before its commit. Baselines as of
`2762718`; task 1 confirms them.

| Command | Must show |
| ------- | --------- |
| `cargo xtask pre-commit` | passes |
| `cargo test -p supren-nes` | 93 passed, 1 ignored (lib); 1 passed (second target); 0 failed |
| `cargo test -p supren-gb --lib` and `--lib --release` | 73 passed, 2 ignored in each; 0 failed |
| `cargo test -p supren-games` | 1814 passed, 19 ignored |
| mapper-subset `cargo check` (`docs/emulators/nes.md#running-the-checks`) | no errors or warnings |
| `cargo xtask build-release` | `RAM:` 435.38 KB (85.03%); FLASH 6.49 MB (81.10%); "Session RAM code check" passes |
| `cargo xtask no-panic` | 0 failing (shipping and diagnostics); 13 boundaries |
| NES trace baseline | identical (below) |
| GB snapshot | identical (below) |

**NES trace baseline.** The commands, the expected `5/17 match corrected C`
exit and the mapper tests that go with it are in
`docs/emulators/nes.md#running-the-checks`. The `sha256sum` must print
nothing.

**GB snapshot.** The full trace of every GB/GBC fixture from the release
runner, compared before and after:

```sh
CARGO_PROFILE_RELEASE_PANIC=abort cargo build --release -p supren-gb --bin gb_reference
mkdir -p target/emulators/gb-cleanup/$SIDE
for rom in target/emulators/fixtures/*.gb target/emulators/fixtures/*.gbc; do
  target/release/gb_reference "$rom" 3000 > "target/emulators/gb-cleanup/$SIDE/$(basename "$rom").trace"
done
```

Run it with `SIDE=before` before editing and `SIDE=after` after editing.
`diff -r target/emulators/gb-cleanup/before target/emulators/gb-cleanup/after`
must print nothing. Also run the GB suites task 1 records (SM83 vectors,
mooneye, STOP/CGB, corrections, state round trip).

**Target cost (tasks 7–10 only).** `cargo xtask nes-m33-bench` (needs the
Python `capstone` module) reports instructions per frame for background,
sprites and APU on the Cortex-M33. These tasks must not raise them more
than 1%. They also need a device run (`cargo xtask nes-play-device` and
`gb-play-device`, with the SWD probe) showing no fps loss, or the commit
says the device check is pending.

**Task 1 results** (run at `0bae2d0`, which adds only docs over `2762718`).
`cargo xtask pre-commit` passes. Build-release also reports one frame over
the 8 KB stack goal (`1010e660`, 33,024 bytes, not a gate). No-panic is 3693
proven and 0 failing in shipping, 3714 proven and 0 failing in diagnostics.
NES trace baseline is identical (`sha256sum -c` silent; `emulator-accept`
5/17 match corrected C, as expected). GB `before` snapshot is in
`target/emulators/gb-cleanup/before/` (16 traces, SHA-256 of the sorted
per-file hashes `09745b7e56eb…`).

GB suites:

- SM83 vectors: 500,000 pass, debug and release (after `sm83.py fetch`).
- Mooneye: 25/25.
- STOP/CGB: 11/11 per profile, after `gb-stop-cgb.py fetch` (13 sources).
- Corrections: 16/16 debug + 16/16 release. The ledger
  (`tools/emulators/corrections/gb-timing.json`) pinned the whole of
  `tools/emulators/sources.sha256.json`, which went stale when the NES work
  started adding its own entries (from `6881fce`); every GB entry is
  unchanged since the ledger was written (`6b1c7c9`), so the pin was
  updated.
- State round trip: 328/328 match (41 ROMs x 4 points x 2 profiles).
- Bench (`before` and `after` both the release runner): total 8.43 s vs 8.41 s,
  1.00x. Gate `after >= 0.95x` met.

M33 baseline (after task 6, `0afb272`+): create the venv once with
`python3 -m venv target/emulators/unicorn-venv &&
target/emulators/unicorn-venv/bin/pip install unicorn==2.1.2 capstone==5.0.3`,
build `CARGO_PROFILE_RELEASE_PANIC=abort cargo build --release -p supren-nes
--bin nes_reference`, then run `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask
nes-m33-bench`:

| Case | Instructions/frame | ms/frame (1.4 CPI, 275 MHz) | digest / state |
| ---- | -----------------: | --------------------------: | -------------- |
| `nes-busy-bg` | 4,527,529 | 23.049 | `6acbfa65` / `14f877f2` |
| `nes-busy-spr` | 5,135,280 | 26.143 | `6acbfa65` / `c1c82a7c` |
| `nes-busy-apu` | 4,563,905 | 23.234 | `6acbfa65` / `78f35010` |

`ramfunc` 27,060 bytes. Digests and states must stay identical; instruction
counts may not rise more than 1%.

Mapper cases (added after Task 8 stage 1; `nes-busy-mmc1` serially writes all
four MMC1 registers from a busy loop, `nes-busy-mmc3` writes bank
select/data each frame and takes a scanline IRQ every 8 lines with
background and sprites on). Measured with the same bench at `b2b9776` (before
stage 1, bench cases copied in) and at `95ec996` (after stage 1). The
existing cases are shown too because the table above predates tasks 7-8:

| Case | `b2b9776` | `95ec996` | Change | digest / state |
| ---- | --------: | --------: | -----: | -------------- |
| `nes-busy-bg` | 4,941,095 | 4,784,794 | -3.16% | `6acbfa65` / `14f877f2` |
| `nes-busy-spr` | 5,652,740 | 5,495,990 | -2.77% | `6acbfa65` / `c1c82a7c` |
| `nes-busy-apu` | 4,997,773 | 4,841,472 | -3.13% | `6acbfa65` / `78f35010` |
| `nes-busy-mmc1` | 6,449,033 | 6,340,744 | -1.68% | `b2a1be91` / `b43bdb0e` |
| `nes-busy-mmc3` | 5,240,718 | 5,123,054 | -2.25% | `265a47e5` / `559f9fb4` |

Digests and states are identical before and after stage 1. Tasks that touch a
mapper hook compare against the `95ec996` column.

## Task 1: record the baselines

Run every gate at `2762718` (or at the latest commit, if task 1 runs
later) and write the results into this file's Gates section: test counts,
RAM, GB suite counts, and whether the M33 bench runs. Install nothing. If
`capstone` is missing, record that tasks 7–10 can't be accepted until it
is installed. Save the GB `before` snapshot. This task commits only docs.

## Task 2: `static mut` tables to `static`

The 19 `static mut` items in `supren-nes` (`rg "static mut"
supren/crates/supren-nes/src`) are lookup tables that are never written:
mirror tables, protection and security tables, `romdb`. Make each a
`static` (or `const` if it is small and used by value), and remove the
`unsafe` blocks and SAFETY comments that only existed to read them. If one
is written anywhere, stop and report it.

**Done when.** `rg "static mut" supren/crates/supren-nes/src` finds nothing
and the gates pass. Report the `unsafe {` count.

## Task 3: integer-promotion casts in the mappers

Most of `supren-nes`'s casts are C's integer promotion written out. For
example, `(address as u32 & 0x7_u32) as usize` is `usize::from(address & 7)`,
`(x as i32 + 1_i32) as u8` is `x.wrapping_add(1)` on a `u8`, and
`0x1f_u32 as u8` is `0x1f`.

**Change.** Per mapper file, in file-name order, 15 files per batch:
rewrite casts and literal suffixes that only reproduce promotion, using
the narrowest type that holds the value, `From`/`into` for widening, and
`wrapping_*` only where the original wraps at the narrow width. Keep every
cast that truncates or sign-extends on purpose. Keep the order of
evaluation and every side effect.

Batches commit separately ("Drop C promotion casts in mappers N–M").

**Done when.** All mapper files are done; the cast count under
`src/nes_mapper/` is reported before and after; the gates pass after each
batch.

## Task 4: integer-promotion casts in the core

As task 3, for `nes_cpu.rs` (790), `nes_apu.rs` (762), `nes.rs`, `nes_ppu.rs`,
`instance.rs`, `nes_rom.rs` and `nes_mapper.rs`, one file per commit. These
are hot. Check `build-release`'s Session RAM code check, and keep
`nes_opcode`'s size within 1%: compare `llvm-nm --size-sort` on the
firmware ELF before and after.

**Done when.** As task 3; report each file's count.

## Task 5: Rust naming in `supren-nes`

Rename C identifiers to Rust conventions, one module per commit, then
delete the three naming allows in `lib.rs`:

- types: `mapper4_register_t` → `Mapper4Registers`, `nes_rom_info` →
  `RomInfo`, `nes` → `Nes` (the existing generic `Nes` wrapper in the
  instance API keeps its name; rename the core struct to `Machine` if it
  clashes, and say which in the commit);
- fields: `PC`, `A`, `SP` → `pc`, `a`, `sp`; `nes.nes_cpu` → `nes.cpu`;
- functions: drop `nes_` prefixes inside the crate (`nes_read_cpu` →
  `cpu::read`). Turn free functions whose first parameter is the struct
  they work on into methods only when that doesn't change borrows.

Mapper module names (`nes_mapper4`) and the mapper table entries stay, as
do public API names other crates use (`supren-games` imports). Rename those
in the same commit as their callers if they must change.

Order: one mapper-free core module at a time (`registers`, `nes_rom`,
`nes_apu`, `nes_ppu`, `nes_cpu`, `nes`), then mapper types in 15-file
batches.

**Done when.** `lib.rs` has no `#![allow(non_*)]` and the gates pass.

## Task 6: Game Boy small cleanups

In `supren-gb`:

- `u8` fields used as flags (`enable_cart_ram`, `cart_mode_select`, and
  others in `Gb`, `DirectIo` and the APU) become `bool`, where every write
  stores 0 or 1. Check the state format (`state.rs`): it must keep the
  same bytes, so convert at the save/load boundary.
- APU types and fields get Rust names (`ApuCtx` → `Apu`, `ChanLenCtr` →
  `LengthCounter`, ...).
- Promotion casts, as task 3, one file per commit.

**Done when.** The gates pass, including the GB snapshot and state round
trip, and every save state loads unchanged (`gb-state-roundtrip.py`).

## Task 7: Game Boy cartridge and I/O registers (stronger model)

- **Cartridge.** The MBC state is loose `Gb` fields (`mbc`,
  `selected_rom_bank`, `cart_ram_bank`, `enable_cart_ram`,
  `cart_mode_select`, `num_rom_banks_mask`, `num_ram_banks`, `rtc_*`).
  Move it into a `Cartridge` struct that owns MBC register writes and bank
  mapping (`write`, `rom_bank`, `ram_bank`), so the bus calls methods.
- **I/O registers.** `hram_io: [IoReg; 256]` with dozens of `joyp`/
  `set_joyp`-style accessors in `core.rs`. Group them by owner (timer,
  serial, joypad, LCD, APU) as named fields, with the address decode in one
  `match` in the bus. Keep the state format's bytes (save/load map fields
  to the same offsets).

The bus and timing code are hot (`.gb_ramfunc`). Measure with
`gb-play-device` (Link's Awakening DX and Pokémon Crystal) before and
after, or mark the device check pending.

**Done when.** The gates pass, the GB snapshot and state round trips are
unchanged, and RAM is no higher.

## Task 8: NES mapper types own their state (stronger model)

Today each mapper's registers live in a `MapperState` enum variant reached
through `unsafe` accessors, and its behavior is spread over free functions
installed into hook enums. The idiomatic shape: each mapper is a type that
owns its registers and implements its hooks as methods.

**Design.** Keep enum dispatch, not `dyn`. An enum over the mapper types,
generated by the `mappers!` table (`supren-nes/src/mappers.rs`), with one method per hook slot that matches on `self`. That makes
the hook enums, `MapperState`'s accessors and the per-mapper `state()`
helpers unnecessary. A mapper method receives its own `&mut self` plus a
narrow view of what it touches (PRG/CHR bank tables, the IRQ line, the
host), not the whole machine. Where a mapper needs more, pass it
explicitly. Keep each method `#[inline(never)]` where the hook `call`s are
today.

Start with a design note in `docs/emulators/nes-mappers.md`: the trait or
enum shape, the view types, and how mappers 4, 1 and 5 (the most involved)
fit. Stop for review before converting more than those three. Then convert
the rest in 15-mapper batches.

**Done when.** No `MapperState` accessors and no hook enums remain;
`unsafe {` in `src/nes_mapper/` is near 0; the gates pass, including the
M33 cost and a device run.

## Task 9: NES components instead of one machine struct (stronger model)

Split `nes` into `Cpu`, `Ppu`, `Apu`, `Cartridge` (ROM info, mapper and
host) and the system glue, each borrowed on its own. The CPU reaches memory
through a `CpuBus` view (internal RAM, PPU/APU registers, cartridge), and
the PPU reaches CHR through a `PpuBus` view. The existing `CpuBus` slice over
CPU internal RAM (used for zero-page instructions) is the pattern to extend:
absolute/indexed addressing, then RMW, then interrupts and DMA.

Do it in slices, each a commit that passes every gate including the M33
cost. Expect many slices; record each in `docs/cleanup-debt.md` (a new
item) with its M33 numbers.

**Done when.** No function outside the system glue takes the whole
machine, and the gates pass with M33 cost and device fps unchanged.

Done except the device check: slices and numbers in `docs/cleanup-debt.md`
("Phase 4 task 9 slices").

## Task 10: construction without `zeroed`

Replace `nes_init`/`nes_init_in_place`/`zeroed()` construction in
`supren-nes`, and the remaining in-place initializers, with constructors.
Where the value is too large for the stack (firmware session storage), keep
in-place initialization behind one safe function taking `&mut
MaybeUninit<T>` and documenting what it initializes. Then delete the
compatibility code left from the C API (callers of old entry points,
unused exports, translated aliases, obsolete loaders).

**Done when.** No `zeroed()` outside that one function per type, and the
gates pass.

## Not in this phase

- Accuracy work (Game Boy STOP and speed switch on other revisions, NES
  APU against hardware). Behavior stays frozen here.
- `supren-gb` and `supren-nes` under the panic policy. Possible once
  tasks 8–9 remove the whole-machine borrows, as a phase 5.
- The device pass and item 8 (line-queue waits): they need the radio.

## After phase 4

Update `docs/cleanup-debt.md` with the final counts in the table at the
top of this file, and delete the superseded plans if the docs cleanup
hasn't already.
