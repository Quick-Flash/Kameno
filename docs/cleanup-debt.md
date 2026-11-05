# Where the code isn't clean yet

Written after the RAM consolidation and the NES panic-policy work, commits
`54ebcc6`..`70c1386` on `emulation`. Those changes improved the structure:
memory layout lives in Rust instead of `memory.x`, the emulators run on
their own task, the NES core dispatches through enums instead of function
pointers, and clippy passes. They also left code that is noisier, more
`unsafe`, or less verified than it should be. This note lists each case:
where it is, why it happened, what it costs, and what would fix it.

Ordered by payoff. Effort is a rough guide: **S** an hour or two,
**M** a day, **L** several days.

## Summary

| # | Problem | Where | Fix | Effort |
| - | ------- | ----- | --- | ------ |
| 1 | ~~About 8,000 lines of generated code maintained by hand~~ | `supren-nes`: `hooks.rs`, `mapper_state.rs` | Done (`d12ffab`): `mappers.rs` table | — |
| 2 | ~~3,547 long, `unsafe` state accessor calls~~ | All 139 mapper modules | Done (`6408cd8`): `state()`/`state_ref()` per mapper | — |
| 3 | ~~`unsafe` blocks 76 → 1,241~~ | Most of `supren-nes` | Done (`330f6a8`): 1,080 → 12 `unsafe fn`, 875 → 380 `unsafe {` | — |
| 4 | ~~Mapper identity in two places~~ | `nes_ppu.rs`, `nes.rs`, `nes_cpu.rs` | Done (`2818a86`): match on `MapperState` | — |
| 5 | ~~Two copies of the runner~~ | `gameboy/runner.rs`, `nes/runner.rs` | Done (`c57d256`): `Runner<M: Machine>` in `games/src/runner.rs` | — |
| 6 | Session lends `'static` borrows of itself | `gameboy/cart.rs`, `nes/live.rs` | Open: both designs fail the RAM or scope limit (`docs/session-storage.md`, `69e5765`) | L |
| 7 | ~~`NesLive` juggles 11 `Option` borrows~~ | `nes/live.rs` | Done (`374d61d`): one owned storage value | — |
| 8 | Line queue spins on the display task | `nes/queue.rs` | Measure on device; consider async waits | S–M |
| 9 | ~~Legacy host-less mode doubles CHR paths~~ | `supren-nes` | Mostly done (`6944615`); `rom_image` and the Storage pattern-bank path remain | S |
| 10 | ~~Board quirks that don't work on device~~ | Mappers 31, 176 | Done (`f6bce79`): kept out of the firmware until routed through the host | — |
| 11 | ~~Dead prover overlay support~~ in use again | `supren-build/src/no_panic*.rs` | Done: session RAM code | — |
| 12 | ~~`no-panic` still fails (2 functions)~~ | Game Boy and NES sessions | Done (`6791c03`, `8801701`): 21 `#[panic_boundary]` functions, 13 after phase 3 | — |
| 13 | ~~New lint suppressions~~ | `supren-games`, `supren-core` | Done (`1ee6eba`, `ee33d4e`); C-port allows go with item 3 | — |
| 14 | Not verified on device | NES runner, CHR RAM, Celeste | Device test pass | S |

## Phase 4 task 8 outcome (2026-11-05)

Every NES mapper is a type that owns its registers and implements its hooks
as `MapperHooks` methods (design and record: `docs/emulators/nes-mappers.md`).
Commits `95ec996` (mechanism, MMC1/3/5), 13 batches `Typed NES mappers
0-18` ... `244-255`, and the last one (hook enums, `Option` slots, accessors
and per-mapper `state()` helpers gone; dispatch is `#[inline(never)]`
`Machine::mapper_*` methods; the table has one entry form).

- `unsafe {` in `supren-nes`: 380 → 39; none left in `src/nes_mapper/`.
- M33 bench against `95ec996`: within -0.43% .. -0.01% on all five cases,
  digests and states identical; `ramfunc` 27,100 → 26,722 bytes.
- Firmware `RAM:` 435.27 KB against 435.26 KB (see below); FLASH 6.49 MB;
  `no-panic` 0 failing, 13 boundaries.
- Layout hazard found on the way: a hook enum gaining its first variant in the
  firmware subset grew `Mapper` by 2 bytes and misaligned `nes_draw_data`, so a
  256-byte copy per scanline fell back to the byte `memcpy` (+3.8% M33
  instructions). Slots used only by `mapper-all` mappers are absent from the
  subset. The copy's alignment still depends on `Machine`'s layout.
- Device check pending (no SWD probe).

## Phase 4 task 9 slices (2026-11-05)

`Machine` is split into components that are borrowed on their own. Each slice
is a commit `NES components: <slice>`; M33 bench in instructions per frame
(`bg / spr / apu / mmc1 / mmc3`), digests and states identical every time.
Task 8 final for reference: 4,783,939 / 5,495,134 / 4,840,749 / 6,315,498 /
5,101,134, `ramfunc` 26,722 bytes.

| Slice | bg | spr | apu | mmc1 | mmc3 | ramfunc |
| ----- | -: | --: | --: | ---: | ---: | ------: |
| cartridge | 4,730,291 | 5,442,660 | 4,785,172 | 6,272,463 | 5,059,075 | 26,910 |
| cpu bus | 4,744,693 | 5,465,072 | 4,799,964 | 6,276,601 | 5,079,014 | 27,946 |
| apu | 4,494,122 | 5,160,824 | 4,559,654 | 5,995,188 | 4,894,004 | 28,038 |
| setup | 4,494,122 | 5,160,824 | 4,559,654 | 5,995,188 | 4,894,004 | 28,038 |
| ppu | 4,518,547 | 5,184,810 | 4,584,079 | 6,027,331 | 4,925,313 | 28,042 |

- **cartridge**: `Cartridge` (PRG window with the fetch cache, CHR offsets,
  `write_burst`, host bases, `Mapper`, `RomInfo`) and `Interrupts` leave `Cpu`
  and `Machine`; `Joypad` is its own `Machine` field. `Cpu` is registers only
  (10 bytes). `MapperView` lost its `cpu: &mut Cpu` for `irq_pending`,
  `prg_banks`, `fetch_base` and `write_burst`; the `mapper_*` dispatch methods
  are on `Cartridge` and take `MapperLinks` (IRQ line, PPU, and APU and
  scanline in the all-mapper build). `Machine::mapper_*` are one-line wrappers
  for the system glue.
- **cpu bus**: `CpuBus` (internal RAM, PPU, APU, cartridge, interrupt lines,
  joypads) is built by `Machine::cpu_bus` next to `&mut Cpu`; `nes_opcode`,
  the addressing modes, read-modify-write, stack, interrupts, OAM DMA and the
  bus reads and writes take `(cpu, bus)` instead of `&mut Machine`. The old
  `CpuBus` trait over RAM is `Memory`. `Machine::run_cpu` and `reset_cpu` are
  the glue. Two pointers instead of one made `nes_opcode` 13.5 -> 17.6 KB
  (`ramfunc` 31.1 KB, over the Game Boy's 29.5 KB the overlay is sized by);
  `nes_abs` out of line (`#[inline(never)]`) brings it to 27.9 KB for +1.9%
  instructions, still below the task 8 numbers.
- **apu**: the frame step, sample rendering, expansion audio and the DMC take
  `(&mut Apu, &Timing, &mut Cartridge, pc)`; `Machine::step_apu` is the glue.
  The DMC reads PRG only (`nes_cpu_dma_read(cart, pc, address)`): its
  address is always $8000-$ffff, so the old general bus read was dead for
  other addresses, and the unit test of a DMC read at $6005 went with it.
  The split borrows let the compiler keep the APU state out of memory:
  -5% instructions on every case.
- **setup**: the 35 mapper `*_init` functions take `&mut Mapper` (they only
  set the tile range, audio chip and CPU-clock flag); `nes_load_mapper` takes
  `(&mut Cartridge, MapperLinks)`; `nes_timing_set_*`, `nes_romdb_apply`,
  `nes_ppu_init` and `nes_rom_apply_mirror_override` take the parts they set.
  Not in the hot image: counts and `ramfunc` unchanged.
- **ppu**: the tile and sprite fetch code takes `(&mut Ppu, &mut PpuBus)`;
  `PpuBus` is the cartridge plus the IRQ line and expansion audio a mapper
  hook may touch, and `Machine::ppu_bus` splits them. `MapperView` no longer
  holds a `Ppu` or `Apu`: `PpuLink` is the bank maps (mutable), the mask and
  the address register (shared), and `exp_audio` is the expansion chip.
  `BusHost::draw_line` and `frame` lost their unused machine argument.
  Narrowing the view cost +1.2% over the plain bus split, still below the
  task 8 numbers.

Whole-machine parameters (functions with a `Machine` parameter or `&self` on
`impl Machine`, outside `cfg(test)`): 135 before (35 mapper `*_init`, the CPU,
PPU, APU and mapper helpers, 14 `Machine::mapper_*`) and 19 after. What is
left is the system glue: `nes_init_in_place`, `nes_deinit`, `nes_run`,
`run_frame`, `step_scanline`, `begin_frame`, `step_visible_line` and
`finish_frame` (frame sequencing: they drive the CPU, the APU, the mapper
hooks and the host between lines), the `Machine` methods that split the
machine (`cpu_bus`, `ppu_bus`, `run_cpu`, `reset_cpu`, `step_apu`,
`load_mapper`, `mapper_init`, `mapper_vsync`, `mapper_hsync`,
`mapper_render_screen`), and `emit_frame` in `nes_reference`, which hashes
every component for the trace baseline. Test helpers (`nes_read_cpu`,
`nes_load_prgrom_8k`, ...) keep a `&mut Machine` wrapper over the split
functions.

Final numbers against task 8 (4,783,939 / 5,495,134 / 4,840,749 / 6,315,498 /
5,101,134): -5.5% / -5.6% / -5.3% / -4.6% / -3.4%, `ramfunc` 26,722 ->
28,042 bytes (under the Game Boy's 29.5 KB the shared overlay is sized by),
firmware `RAM:` 435.27 KB. Device check pending (no SWD probe).

## Phase 4 outcome (2026-11-05)

Phase 4 (`docs/cleanup-phase4.md`) turned the two emulator cores from C ports
into ordinary Rust: 82 commits from `fdd6dcc` to `565bb8a`, behavior frozen
(the NES trace baseline, the GB snapshot and the M33 digests and states never
changed).

| | `supren-nes` | `supren-gb` |
| - | - | - |
| Lines | 44,755 → 37,836 | 8,770 → 8,546 |
| `unsafe {` blocks | 379 → 29 | 5 → 4 |
| `static mut` | 19 → 0 | 0 |
| C type names (`*_t`) | 301 → 0 | 0 |
| `as` casts and `wrapping_*` | 8,077 → 3,562 (mappers 6,180 → 2,362) | 705 → 497 |
| Crate-level allows | 3 → 0 | 0 |

The cast row counts `\bas <type>` plus `wrapping_` in the source, measured the
same way at `2762718` and now (the phase 4 spec's 8,023 and 668 used a
slightly different count). Of the 29 remaining `unsafe {` blocks in
`supren-nes`, 17 are in tests and tools (`mapper_tests` 10, `nes_reference` 5,
`bench` 2), 6 in `instance.rs` (`Nes::init_in_place` and `NesStorage`), 4 in
`nes.rs` (`Machine::init`, the test-only `boxed`, and two in the line drawing), one in
`mapper_view.rs` and one in `mapper_state.rs` (the zero fill). The 4 in
`supren-gb` are `Gb::init_in_place`, `reinit`, the bench test and the SM83
test bus.

Commits per task:

| Task | Commits |
| ---- | ------: |
| Spec and doc folding | 4 (`fdd6dcc`..`0bae2d0`) |
| 1 baselines | 2 (`443211b`, `7ea1d9d`) |
| 2 `static mut` tables | 1 (`7160e9a`) |
| 3 promotion casts in mappers | 15 (`d678ed7`..`c8506ef`) |
| 4 promotion casts in the core | 6 (`967f98b`..`253bd8f`) |
| 5 Rust names | 12 (`cd9e43f`..`ef9d80d`: core, ten mapper batches, repin) |
| 6 GB small cleanups | 12 (`4e8514f`..`624442e`) |
| M33 baseline record | 1 (`ece58cb`) |
| 7 GB cartridge and I/O registers | 2 (`fffa8ae`, `f3b9c85`) |
| 8 mapper types | 17 (`b2b9776`..`0b89a93`) |
| 9 NES components | 6 (`529cfba`..`5e43926`) |
| 10 construction without `zeroed` | 4 (`f65099d`..`565bb8a`) plus this record |

**Task 10.** `Machine::init(&mut MaybeUninit<Machine>)` builds the machine from
the components' `Default`s field by field (one function, one `unsafe` block,
`#[inline(never)]` so no `Ppu` or `Cartridge` temporary lands in a caller's
frame); `nes_init`, `nes_deinit`, `nes_init_in_place`,
`nes_mapper_reset_in_place` and `nes_mapper_initialize_empty_in_place` are gone
(`Machine::boxed` is the test constructor). `MapperState::select` zero-fills
the selected variant in place through one generic `zeroed::<T: ZeroValid>()`,
where `ZeroValid` is a private unsafe marker implemented once for every mapper
type by the mapper table; no 32 KB temporary appears (firmware max frame is
32,768 bytes, same as before). Mapper 5 and 176 `init` no longer clear
themselves (`select` just did). `Gb::init_in_place` is a safe function over
`&mut MaybeUninit<Gb<H>>` that writes every field from its default.
`zeroed()` / `write_bytes` construction in `supren-nes` and `supren-gb`: 7
sites → the one function in `mapper_state.rs`. Dead C-API leftovers removed: `nes_run`, the `nes_quit`
field, `NES_FLAG_*`, the C header structs and flag registers in `nes_rom.rs`,
unused size and stream constants. The note in "Phase 4 task 9 slices" listing
`nes_init_in_place`, `nes_deinit`, `nes_run` among the glue is out of date.

Final M33 bench (instructions per frame, digests and states identical):
bg 4,518,066, spr 5,183,664, apu 4,583,598, mmc1 6,026,850, mmc3 4,924,167;
`ramfunc` 28,026 bytes. Firmware `RAM:` 435.27 KB, `no-panic` 0 failing with
13 boundaries, max stack frame 32,768 bytes.

Pending:

- **Device checks for tasks 7 to 10.** No SWD probe was available:
  `cargo xtask nes-play-device` and `gb-play-device` (Link's Awakening DX,
  Pokémon Crystal, Punch-Out!!, SMB3) must show no fps loss.
- **8-byte `.bss` padding.** Firmware `RAM:` reads 435.27 KB against 435.26 KB
  before task 8's last commit: alignment padding from a reordering of unrelated
  statics, not from the NES code. It goes away or moves with any layout change.
- Not in this phase: accuracy work and putting `supren-nes` and `supren-gb`
  under the panic policy (phase 5).

## Phase 1 outcome (2026-11-04)

Phase 1 is done:

- Task 1 `d12ffab`: `hooks.rs` 3,401 → 171 lines, `mapper_state.rs`
  4,570 → 148, `nes_mapper.rs` 1,536 → 208, plus the 1,606-line
  `mappers.rs` table. `cargo fmt` doesn't follow modules declared in a
  macro, so `xtask fmt` formats `src/nes_mapper/*.rs` directly (`3dc4048`).
- Task 2 `6408cd8`: no mapper module calls an accessor outside its two
  helpers; `unsafe {` blocks in `supren-nes`: 877 (817 after task 1).
- Task 3 `2818a86`, task 4 `1ee6eba`, task 5 `78dd7cb` (fixture names).

## Phase 3 outcome (2026-11-04)

Phase 3: `cargo xtask pre-commit` passes and the
NES trace baseline is unchanged throughout.

- Task 1 `ee42f4d`: the NES acceptance check runs again. It matches the
  corrected C reference on 5/17 cases; the rest differ only in the audio
  hash since `c3f75d4`'s APU fix. `tools/emulators/nes-rust-baseline.sha256`
  is the no-behavior-change gate.
- Task 2 `c3c3363`: 21 → 14 panic boundaries (13 after task 6 merged the
  runners' wakers).
- Task 3 `45e8dc3`: `supren-nes` keeps only the three C-port naming allows.
- Task 4 `330f6a8`: `unsafe fn` 1,080 → 12, `unsafe {` 875 → 380 in
  `supren-nes`; every remaining mapper block has a SAFETY comment.
- Task 5 `6944615`: memory mode gone; follow-ups in item 9.
- Task 6 `c57d256`: one `Runner<M: Machine>`.
- Task 7 `69e5765`: design note only. Storage outside the session grows
  RAM by tens of KiB (it no longer overlays other games' sessions); a
  pinned slot spreads a lifetime through supren-core and the games macros
  without removing the unsafe. Item 6 stays open for a decision.

Still open: item 6, item 8 (measured, not the cost), item 9's follow-ups,
and the device pass (item 14).

## Phase 2 outcome (2026-11-04)

Phase 2 is done; `cargo xtask pre-commit`
passes. Lint allows removed (`ee33d4e`), three functions promoted to
`#[no_panic]` (`52261b7`), mappers 31 and 176 kept off the firmware
(`f6bce79`), `NesLive` storage owned (`374d61d`), and the prover's
`#[panic_boundary]` (`6791c03`) placed on 21 card and core calls
(`8801701`). Not yet checked on the device: NES start/leave/start again,
and Game Boy and NES list/start/save/leave.

## 1. Generated code maintained by hand

`supren-nes/src/hooks.rs` (3,398 lines) and `mapper_state.rs` (4,570 lines)
were produced by one-off Python scripts that are not in the repo:

- `hooks.rs`: one enum per hook slot (`WriteHook`, `HsyncHook`, ...) with a
  variant per function a mapper installs, each `#[cfg]`-gated like its
  mapper module, plus a `call` that matches to the function.
- `mapper_state.rs`: one `MapperState` variant per mapper with state, a
  `select` arm for each, and two accessors each (`mapperN`, `mapperN_ref`).

**Cost.** Adding or removing a mapper means editing up to six places by
hand (module declaration, loader arm, hook variants and arms, state
variant, `select` arm, accessors). Removing mapper 168 needed a script.

**Fix.** A `define_mappers!` macro (the games crate already uses
`define_games!`) that takes one entry per mapper:
`168 => nes_mapper168 { state: mapper168_register, hooks: [init, write, cpu_clock] }`.
It would generate the module gating, loader, hook enums and state enum. The
two files shrink to the macro and its list.

**Update (2026-11-04).** Done. `supren-nes/src/mappers.rs` lists every
mapper once; `nes_mapper.rs`, `hooks.rs` and `mapper_state.rs` each pass
their own `macro_rules!` to `with_mappers!`. Because `macro_rules!` can't
build names from a number, an entry spells out its load function and its
state variant and accessor names (see the module docs). Adding a mapper is one
entry.

## 2. Mapper state accessor chains

Every access to a mapper's registers went from a field to an accessor:

```rust
// before
nes.nes_mapper.mapper4.irq_counter
// after
nes.nes_mapper.state.mapper4().irq_counter       // writes
nes.nes_mapper.state.mapper4_ref().irq_counter   // reads
```

That's 3,547 calls. Whether a site got `mapperN()` or `mapperN_ref()` was
decided by a compiler-error-driven rewrite, not by reading the code. Twelve
statements that index with a state field needed an extra
`{ let m = ...mapperN(); ... }` block to avoid double borrows. Each
accessor is `unsafe`: calling it while another mapper is selected is
undefined behavior, checked only in debug builds by `unreachable_unchecked`.

**Fix.** Most mapper functions only ever touch their own state. Give each
mapper module one helper at the top:

```rust
fn state(nes: &mut nes) -> &mut mapper4_register_t { unsafe { nes.nes_mapper.state.mapper4() } }
```

Functions then start with `let m = state(nes);` and use `m.irq_counter`.
That also removes most `_ref` calls and the twelve blocks, and keeps the
`unsafe` (and its invariant) in one place per mapper. Where a function
needs `nes` and the state together, split the state out first or pass
`&mut mapperN_t` (some mappers already do, e.g.
`nes_mapper4_ppu_address_state`).

## 3. `unsafe` everywhere in `supren-nes`

Before this work `supren-nes` had 76 `unsafe` blocks; now it has 1,241:

- ~420 are in `mapper_state.rs` (accessors and `select`, item 2);
- most of the rest come from `cargo fix --edition` for 2024, which
  satisfies `unsafe_op_in_unsafe_fn` by wrapping each `unsafe fn` body in
  one `unsafe { ... }` (158 mapper files alone), e.g.
  `pub(crate) unsafe fn nes_load_mapper(nes: &mut nes) -> i32 { unsafe {`.

**Cost.** Behavior is unchanged, but the blocks say nothing: every line of
a mapper function is now inside `unsafe`, so reviewers cannot see which
operations need it. Many of those `unsafe fn`s don't need to be `unsafe`
at all; they inherited it from the C port.

**Fix.** After item 2 most mapper functions only call safe code. Per file:
make functions safe where nothing inside needs `unsafe`, and shrink the
remaining blocks to the operations that do. Start with the mappers the
firmware's common games use (0, 1, 2, 3, 4, 7, 9).

**Update (2026-11-04).** Done (commit "Make NES mapper functions safe").
`unsafe fn` in `supren-nes` went from 1,080 to 13 and `unsafe {` from 875
to 381. Mapper functions, the hook `call` methods, `init_selected_mapper`
and the PPU/APU/ROM/render helpers that only called them are safe. What
remains: the two `state()`/`state_ref()` blocks per mapper (the
selected-mapper invariant), reads of read-only `static mut` tables (each
with a `SAFETY` comment), `MapperState` accessors, and the raw-pointer
in-place initializers.

## 4. Mapper identity in two places

The active mapper is now both `nes_rom.mapper_number` and the
`MapperState` variant. Code that served several mappers was partly
converted. `MapperState::chr_ram()` matches the variant, and mapper 5's
nametable RAM and mapper 4's A12 hook match on the variant. But
`nes_ppu.rs::inline_chr_ram_read`/`write` and `nes.rs::inline_chr_row`
still switch on `mapper_number` for mappers 4 and 19, and `nes_cpu.rs`
checks `mapper_number == 1` for mapper 1's WRAM gate.

**Fix.** Match on the variant everywhere state is involved; keep
`mapper_number` for header and loader logic only.

## 5. Two copies of the runner

`gameboy/runner.rs` and `nes/runner.rs` are near copies: an `AtomicPtr` to
the published machine, a `BUSY` flag that `revoke` spins on, a restart
flag, a deadline loop with catch-up, and a waker stored as a
`*mut ()` and `transmute`d back to `fn()`. The firmware's `emu_task` calls
both `step`s every time.

**Fix.** One `Runner<M: Machine>` with `publish`, `revoke` and `step`,
where `Machine` provides `run_frame` and the frame period. Keep a static
per emulator, and pass the firmware's waker in as a typed `fn()` instead
of a `transmute`d pointer.

**Update (2026-11-04).** Done (commit "One generic emulator runner").
`games/src/runner.rs` holds `Runner<M: Machine>` (`publish`, `revoke`,
`step`, the busy spin and a typed `fn()` waker, no `transmute`). A
`Machine` supplies the machine type, the runner's state, a `publish` hook
and `run`. `gameboy/runner.rs` keeps the deadline loop with catch-up;
`nes/runner.rs` keeps the display-paced line stepping and the profiler.
The two machine types stay separate, with one static runner each. RAM and
the Session RAM code check are unchanged. Per-frame cost not yet checked
on device.

## 6. Sessions lend `'static` borrows of themselves

The Game Boy's `Machine::init_in_place` (`gameboy/cart.rs`) and
`NesLive::install_own_scratch` (`nes/live.rs`) borrow their own `storage`
field as `&'static mut` and hand those borrows to the emulator. That is
sound only because the session is built in place in the static screen
session and never moves while the borrows live. The type system doesn't
know this; comments say it. The NES test `Harness` moves a `NesLive` by
value, which is fine only because tests lend separately leaked buffers.

**Fix.** Either make the borrow lifetime the slot's (`InPlaceSlot` handing
out `Pin<&mut T>`, with the emulator types generic over a lifetime instead
of `'static`), or keep the storage outside the session in the static that
owns the slot.

## 7. `NesLive` juggles eleven `Option` borrows

`NesLive` holds `vm_slot`, `host_slot`, `cache_tables`, `prg_ram`, `chr_ram`,
`audio_samples`, `audio_ring`, `profiler`, `roms`, `pool` and `queue`, each
an `Option<&'static mut ...>` lent from its storage. `start_named` `take()`s
and `unwrap()`s them, and `ensure_scratch` re-lends when any is missing.
This predates today and was carried through the move from the arena.

**Fix.** Now that the session owns its storage, hold it as one value and
borrow fields as needed, with a small enum for "idle / machine running".

**Update (2026-11-04).** Done (commit "Hold NesLive's buffers as one owned
value"). The eleven `Option` fields, `scratch_held`, `ensure_scratch` and
`clear_scratch` are gone. `init_empty` zeroes and resets `storage`; small
accessors borrow single fields (`vm_slot`, `host_slot`, `roms`, `queue`), and
`start_named` lends the long-lived `'static` borrows once (`lend`), which
`drop_vm` ends. A `running` flag replaces `vm_live`/`host_live` (the host
context was only live without the VM inside `start_named`). `start_named` and
`refresh_list` call the card through `dyn RomStore`, so they stay
`#[panic_unproven]`. The `'static` self-borrows themselves (item 6) are
unchanged.

## 8. The line queue spins on the display task

`nes/queue.rs` waits by spinning on `Instant::now()` with timeouts (2 ms
for the emulator when full, 10 ms for the display when empty), giving up
for the rest of a frame after one timeout, like `gameboy::beam`. Rules for
which frame the display draws (oldest queued) and for missing lines (row
keeps its old contents) are reasoned, not measured.

**Cost.** Spinning burns the core it runs on. If the emulator and display
share a core, a wait can only time out. Behavior on the device is unknown.

**Fix.** Measure first (`nes-play` diagnostics already report display
pack time). If it spins much, make the waits async (`embassy_sync`
signals) so the task yields.

**Update (2026-10-31).** Measured. The waits weren't the cost, but the
runner's own clock let it get ahead of the display and overrun the queue,
which rolled the picture. The display now paces the runner
(`docs/emulators/nes.md#frame-pacing-the-rolling-picture-bug`).
The waits still spin; `nes-play` reports their time, timeouts and stale
rows.

## 9. Legacy host-less mode doubles the CHR paths

`supren-nes` still supports a "memory mode" with no host (`nes_load_rom`,
used by tests and the reference runner's legacy path). In that mode PPU
CHR accesses go to each mapper's own `chr_ram` array. With a host
(firmware, instance API) they go to the host. So twenty mappers keep CHR
RAM arrays the firmware never uses, and boards over 8 KiB used to be
broken on the device without anyone noticing. `cartridge::board_chr_ram_bytes`
now sizes host CHR RAM, but the arrays remain for memory mode.

**Fix.** Move the remaining memory-mode users (reference runner legacy
path, core tests) onto a host, then delete the inline arrays and the
host-less branches. That also shrinks `MapperState`.

**Update (2026-11-04).** Mostly done ("Retire supren-nes's host-less memory
mode"). `nes_load_rom` and `nes_unload_rom` are gone; the `output.rs` tests
and `nes_reference` (all mappers) run on a host. Deleted: every mapper's
inline `chr_ram` array, `MapperState::chr_ram`/`chr_ram_mut`, `nes.protection_ram`,
the PPU's and `nes_capture_host_chr_row`'s inline-CHR branches, and the
`bus.host.is_some()` choices in the mapper loaders. `MapperState` stays
32816 bytes: its largest variants are mapper 31's `prg_buf` and mapper
178's `wram`, not CHR RAM. The `nes` core shrinks by 2048 bytes on the host.
The NES trace baseline is unchanged. Mappers 51, 69 and 142 (`$6000` PRG ROM)
and 31 (its PRG buffer) now read PRG ROM through `BusHost::prg_read`
("Read mapper PRG ROM bytes through the host"), with host tests; before that
they read `rom_image`, always `None`, so they returned 0xff or 0. Left over:
`bus.host` stays
an `Option` because `nes_init()` builds hostless cores for unit tests.

**Update 2 (2026-11-04).** `rom_image`, `loaded_rom()`, the inline `chr_ram` and
`sram` arrays (`INLINE_CARTRIDGE_RAM_BYTES`), `PpuPatternBank::Storage` and the
CPU/PPU rom-image parameters are gone ("Remove the dead ROM-image and inline
CHR fallback"). A test loads every mapper in the table, with and without CHR
ROM, and asserts no pattern bank stays off the host. MMC5 extended background
rows, mapper 19/68 CHR-ROM nametables, and mapper 69/207 cartridge RAM reads
now go through the host (they read the empty inline copies before).
`PpuPatternBank` keeps its one `Delegated` variant; removing the enum and the
`pattern` array means touching ~30 mapper files.

**Update 3 (2026-11-04).** `bus.host` is a required `&dyn BusHost`
("Make the NES bus host required"). A core built by `nes_init()` or
`nes_init_in_place` runs on a static `NullHost` (PRG open bus, CHR and RAM
zero, writes dropped) until the real host is attached. The hostless PRG slice
fallbacks and the DMA PRG-page copy (unreachable with a host) are deleted.
Two reads that never worked with a host are fixed: mapper 31's CPU reads
come from its `prg_buf` (they went to the host's PRG at stale offsets), and
mapper 235's mapped banks read through the host (they returned 0xff).

## 10. Board quirks that don't work on the device

- **Mapper 31** (fixed: "Read mapper PRG ROM bytes through the host") filled
  its 32 KiB `prg_buf` from the host-only ROM image, so on the device its
  PRG banks read as unmapped. It now fills `prg_buf` with `BusHost::prg_read`
  and is compiled into the firmware again. (The `Nes` instance API still
  accepts only mappers 0, 1, 2, 3, 4, 7 and 9 through `mapper_enabled`.)
- **Mapper 176** maps CHR into its 32 KiB WRAM through
  `MapperState::chr_ram()`, which the host path never consults.

**Fix.** Mapper 176 is kept out of the firmware until it is routed through
the host like other cartridge memory: its entry in `mappers.rs` requires
`not(target_os = "none")`, so the device's loader reports an unsupported
mapper. Host tests still cover it.

## 11. Dead prover overlay support

`supren-build/src/no_panic.rs` and `no_panic/dwarf.rs` still tag
addresses by overlay "domain" for `.gb_code`/`.nes_code`. Nothing shares
addresses any more, and `.gb_code` exists only in their unit tests. The
`analyze.rs` fixture still uses `.gb_session`/`.gb_code` names.

**Fix.** Kept deliberately for a future shared-RAM-code scheme. If that
isn't planned soon, remove it with its tests; otherwise rename the fixtures.

**Update (2026-10-30).** In use again: `.gb_code`, `.nes_code` and
`.drone_code` share RAM as session RAM code
(`docs/ram-code.md`), and the domain
list is `no_panic::OVERLAY_SECTIONS`. Only the `analyze.rs` fixture's old
`.gb_session` name remains.

## 12. `no-panic` still fails

`cargo xtask no-panic` reports 2 functions: `UiRenderer::update` (through
`GamesHost::tick`) and `UiRenderer::handle_input` (through
`GamesHost::handle_input`). Both Game Boy and NES sessions call the SD
card through `&'static dyn RomStore` from session code (listing, opening,
saving, `acquire`). The NES's `start_named` and `refresh_list` are
`#[panic_unproven]` with `unwrap()`s on the lent scratch.

**Fix.** A static store wouldn't help: the firmware's store runs
`embedded-fatfs` and `sdspi`, which the prover can't verify, so the call
graph would still reach panic sites. Moving card I/O to the SD task would
work, but costs a cross-task job system for menu-time I/O. Decided
(2026-11-04): a narrow `#[panic_boundary(reason)]` marker in the prover,
on the calls into card and core code (see `docs/panic-free-progress.md`).

**Update (2026-11-04).** Done. `cargo xtask no-panic` reports 0 failing
functions. The sessions' `tick`, `handle_input`, `refresh_list`, `start`,
`start_named`, `save`, `save_battery`, `leave` and the battery `load`/`save`
are now `#[no_panic]`, as are the runners' `publish`. 21
`#[panic_boundary]` functions were the first debt; Phase 3 task 2 proved
`chr_ram_needed`, `cartridge_info`, `battery_len`, `load_chunk`,
`save_chunk`, `mark_saved` and `init_lcd` (`Nes::battery_len` and the new
`Nes::cartridge_info` return a value instead of `expect`ing; the chunk
copies use `try_borrow_mut` and a `BatteryError::HostBusy`). 14
`#[panic_boundary]` functions remain as the debt, each a thin wrapper
around one call into the card or a core:

- Card (`gameboy/store.rs`, shared by both sessions): `acquire_card`,
  `list_roms`, `open_rom`, `open_save_file`, `read_card`, `write_card`
  (`dyn RomStore` calls).
- Game Boy: `gameboy/cart.rs` `CartHost::flush`, `CartHost::flush_one`
  (card writes); `gameboy/mod.rs` `init_core` (core init, ROM reads),
  `save_size` (reads the header through the card cache);
  `gameboy/runner.rs` `wake`.
- NES: `nes/battery.rs` `finish_load` (copies the trainer from ROM, a
  card-cache read); `nes/live.rs` `init_core`; `nes/runner.rs` `wake`.

Removing them belongs to proving the `supren-nes` and `supren-gb` entry
points (item 3 style work) or to card I/O on its own task.

## 13. New lint suppressions

Added while fixing clippy: `too_many_arguments` (3, matching existing
`celeste2` practice), `declare_interior_mutable_const` (2, for
`GbScratch::ZERO` and `AudioRing::EMPTY`, which are templates),
`needless_range_loop` (1, Celeste's `obj_collide`, where the index range is
what lets the prover drop bounds checks), and
`excessive_precision`/`approx_constant` on the generated race-field data.
The `obj_collide` one is a workaround for the prover's dependence on
optimizer range facts. The template consts could be `const fn`s.

## 14. Not verified on device

Host tests, firmware builds, clippy and the prover pass. Not yet run on
the device: the NES runner and line queue, CHR RAM over 8 KiB (mappers 6,
13, 30, 96), the Celeste save-picker fix, and the moved Game Boy hot code.
`cargo xtask emulator-accept --console nes --corrected` (byte-exact traces)
was not run because this machine has no `python3`; the edition migration
and enum conversions are covered only by unit tests until it is.

Update (2026-11-04): the NES corrected acceptance check runs (after
`cargo xtask emulator-fetch`, with `CARGO_PROFILE_RELEASE_PANIC=abort`). The
test-harness pins for `cpu_test_bus.rs` and `cpu_vectors.rs` were repinned:
`783911c` changed them only to follow API changes (an `Rc<RefCell>` bus,
`nes_init`), not the comparison. It matches the corrected C reference on
5/17 cases; the other 12 differ only in the audio sample hash, since
`c3f75d4`'s APU fix (`c3f75d4^` passes 17/17). The Rust output at `f48c314`
is recorded in `tools/emulators/nes-rust-baseline.sha256` as the regression
gate (`docs/emulators/nes.md#running-the-checks`).

Update (2026-11-05): device check pending for phase 4 task 7 (`gb-play-device`
with Link's Awakening DX and Pokemon Crystal; the SWD probe was not
connected). The Game Boy `Cartridge` type (`supren-gb/src/cartridge.rs`)
moved the MBC state out of `Gb`, and the named I/O registers (`Io` in
`core.rs`, one decode in `Io::reg_mut`) replaced `hram_io`; host gates
(snapshot, state bytes, bench 1.00x, RAM 435.26 KB) pass.
