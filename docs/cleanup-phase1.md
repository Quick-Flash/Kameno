# Cleanup phase 1: task specs

Phase 1 of `docs/cleanup-debt.md`: mechanical changes with no behavior
change. Each task below is written so a model or person without the
history can do it. Do the tasks in order; each is one commit.

## Rules for every task

- Work on branch `emulation`. Don't push.
- Commit messages: imperative subject under ~70 characters, then a body
  saying what changed and why. **No `Co-Authored-By` or other AI
  attribution lines.**
- Behavior must not change. If a step seems to need a behavior change,
  stop and report it instead.
- Files are LF. New source files start with the MPL-2.0 header used
  everywhere else. Don't add `heapless` collections.
- Run `cargo fmt --all` before committing.
- Work in batches (sizes below) and compile after each batch:
  `cargo check -p supren-nes --all-targets`. Don't continue with a
  broken build.

### Gates

Every task must pass all of these before its commit. Baselines as of
commit `6fa72a8`:

| Command | Must show |
| ------- | --------- |
| `cargo test -p supren-nes` | 82 passed, 1 ignored (plus 1 doc/bin test) |
| `cargo test -p supren-games` | 1811 passed, 19 ignored |
| `cargo check -p supren-nes --no-default-features --features mapper0,mapper1,mapper2,mapper3,mapper4,mapper7,mapper9 --all-targets` | no errors or warnings |
| `cargo xtask clippy` | exit 0 |
| `cargo xtask build-release` | builds; `RAM:` 440.05 KB or less; `max frame:` 10496 bytes or less |
| `cargo xtask no-panic` | at most 2 failing functions (`UiRenderer::update`, `UiRenderer::handle_input`) |

`no-panic` takes about 10 minutes; run it once per task, at the end.

## Task 1: one mapper table instead of generated files

**Problem.** Three places list every NES mapper, and two of them are large
generated files kept by hand:

- `supren/crates/supren-nes/src/hooks.rs` (3,398 lines): 14 enums
  (`InitHook`, `DeinitHook`, `VsyncHook`, `HsyncHook`, `StateReapplyHook`,
  `WriteHook`, `SramHook`, `ApuHook`, `IoWriteHook`, `ReadSramHook`,
  `ReadApuHook`, `CpuClockHook`, `PpuHook`, `RenderScreenHook`) with 606
  variants named `M{number}{Function}` (e.g. `M4Write`), each gated by its
  mapper's `#[cfg]`, and a `call` method per enum that matches each
  variant to a function.
- `supren/crates/supren-nes/src/mapper_state.rs` (4,570 lines): enum
  `MapperState` with `None` and one `Mapper{n}(state type)` variant per
  mapper that keeps state, `select(number)` with one arm per variant, and
  two accessors per variant (`mapper{n}`, `mapper{n}_ref`).
- `supren/crates/supren-nes/src/nes_mapper.rs`: one `#[cfg]` `use` of each
  `nes_mapper{n}_init`, one `#[cfg]` `pub mod nes_mapper{n};`, and one
  `#[cfg]` arm `n => nes_mapper{n}_init(nes),` in `nes_load_mapper`.

**Goal.** One `macro_rules!` table, in a new `src/mappers.rs`, from which
all of the above is generated. Adding a mapper becomes one table entry.

**Entry format.** One entry per mapper module. Slots are optional but
must appear in this fixed order: `state, init, deinit, vsync, hsync,
state_reapply, write, sram, apu, io_write, read_sram, read_apu, cpu_clock,
ppu, render_screen`.

```rust
mappers! {
    0 => nes_mapper0 if any(feature = "mapper-all", feature = "mapper0") {
        init: M0Init = nes_mapper_init,
        write: M0Write = nes_mapper_write,
    },
    4 => nes_mapper4 if any(feature = "mapper-all", feature = "mapper4") {
        state: mapper4_register_t,
        init: M4Init = nes_mapper_init,
        hsync: M4Hsync = nes_mapper_hsync,
        state_reapply: M4StateReapply = mapper4_state_reapply,
        write: M4Write = nes_mapper_write,
        apu: M4ApuWrite = nes_mapper_apu_write,
        cpu_clock: M4CpuClock = nes_mapper4_cpu_clock,
    },
    // ...
}
```

- A function name alone means `crate::nes_mapper::nes_mapper{n}::name`.
  A few hooks call a function from another module; for those, take the
  path from the current `hooks.rs` arm and allow a full path in the entry
  (`write: M75Write = crate::nes_mapper::other::f,`).
- `state:` types are relative to the mapper module, as in the current
  `MapperState` variants.
- The `if` clause is the exact `#[cfg(...)]` predicate on that module's
  `pub mod` line today.

**Building the table.** Generate it once from the current `hooks.rs`
(variant, cfg and target of every `call` arm), `mapper_state.rs`
(variants and types) and `nes_mapper.rs` (module cfgs). A throwaway script
is fine; don't commit it. Every one of the 606 hook variants and 139 state
variants must appear exactly once.

**The macro.** `macro_rules!` handles optional slots with nested
repetitions. For example, each hook enum is
`pub enum WriteHook { Ignore, $( $( #[cfg($cfg)] $write_variant, )? )* }`,
with `$( write: $write_variant:ident = $write_fn:path, )?` in the entry
pattern. Generate:

1. the `#[cfg] pub mod nes_mapper{n};` declarations and the `use`s of
   each `nes_mapper{n}_init`;
2. the `match` arms in `nes_load_mapper`;
3. the 14 hook enums and their `call` methods;
4. the `MapperState` variants, `select` arms and accessors.

Keep these **hand-written**, outside the macro, in `hooks.rs` and
`mapper_state.rs`:

- `WriteHook::Ignore` (calls `crate::nes_mapper::nes_mapper_write_ignore`)
  and `DeinitHook::TestCount` (`#[cfg(test)]`, calls
  `crate::instance::tests::count_mapper_deinit`);
- `#![allow(unused_unsafe)]` and its comment;
- `MapperState::zeroed`, `chr_ram`, `chr_ram_mut`, `mapper31_prg_buf`,
  and the module docs.

If the macro can't express the two extra variants cleanly, give it an
`extra { ... }` section per enum, or keep them via a small wrapper enum;
say which in the commit message.

**Don't change** variant names, accessor names, or anything in the 194
`nes_mapper/*.rs` files. Install sites such as
`Some(crate::hooks::WriteHook::M4Write)` must compile unchanged.

**Keep `call` out of line.** Every generated `Hook::call` must stay
`#[inline(never)]`. Inlined, each hook site carries a `match` over every
mapper, and `nes_opcode` doubles in size. That pushed the NES hot code out
of RAM and cost about 6 ms per frame (`docs/emulators/nes-ram-code-plan.md`).

**Done when.** The three generated sections are gone; `hooks.rs` and
`mapper_state.rs` hold only the hand-written parts; the gates pass; and
`git diff --stat` shows no changes under `src/nes_mapper/`. Flash from
`build-release` within ±1% of 6.18 MB.

## Task 2: a short state helper per mapper

**Problem.** Mapper code reaches its own registers through 3,547 calls
like `nes.nes_mapper.state.mapper114().bank_values[...]` (write) and
`nes.nes_mapper.state.mapper114_ref().bank_select` (read). Each accessor is
`unsafe`, the chains are long, and 12 statements needed an extra
`{ let m = ...; }` block to avoid two `&mut` borrows.

**Goal.** In each of the 139 mapper modules with a `MapperState` variant
(the `state:` entries from task 1), add two private helpers at the top,
then rewrite that module's chains to use them.

```rust
use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper114_t {
    // SAFETY: see above.
    unsafe { s.mapper114() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper114_t {
    // SAFETY: see above.
    unsafe { s.mapper114_ref() }
}
```

**Rewrite rule.** Borrow `nes.nes_mapper.state` (not `nes`), so other
fields of `nes` stay usable:

```rust
// before
nes.nes_mapper.state.mapper114().ex_regs[1_usize] = 0_u8;
{
    let m = nes.nes_mapper.state.mapper114();
    m.bank_values[(m.bank_select as u32 & 0x7_u32) as usize] = data;
}
mapper114_update_banks(nes);

// after
let m = state(&mut nes.nes_mapper.state);
m.ex_regs[1_usize] = 0_u8;
m.bank_values[(m.bank_select as u32 & 0x7_u32) as usize] = data;
mapper114_update_banks(nes);
```

- Take one `m` at the start of each run of state accesses. After any call
  that takes `nes` (like `mapper114_update_banks(nes)` above), take it
  again before the next access; the borrow checker will show where.
- Use `state_ref` where a run only reads, or where a read sits in an
  argument next to a `&mut` borrow of `nes`.
- Keep whole-state copies as copies:
  `let regs = *nes.nes_mapper.state.mapper4_ref();` becomes
  `let regs = *state_ref(&nes.nes_mapper.state);`.
- Whole-state writes `*nes.nes_mapper.state.mapperN() = mapperN_t { .. };`
  become `*state(&mut nes.nes_mapper.state) = mapperN_t { .. };`.
- Only touch `src/nes_mapper/*.rs`. Core files, `mapper_state.rs` and
  tests keep calling the accessors.
- Don't change arithmetic, casts or control flow, even where they look
  odd; that is the C port's style and out of scope.

**Batches.** 15 modules at a time, in file-name order, with
`cargo check -p supren-nes --all-targets` after each. Run
`cargo test -p supren-nes` after every 45 modules.

**Done when.**
`grep -cE "state\.mapper[0-9]+(_ref)?\(\)" src/nes_mapper/*.rs` reports 2
per module with state (the helpers) and 0 elsewhere; the 12
`{ let m = ...; }` blocks are gone; the gates pass. Report the new `unsafe`
block count for `supren-nes`
(`grep -rc "unsafe {" src --include=*.rs`, summed); it was 1,241.

## Task 3: match the mapper's state, not its number

**Problem.** Where code reaches a mapper's state through its exported
functions, it decides by `mapper_number`, while the state's actual
identity is the `MapperState` variant. They agree today (both come from
the cartridge header), but only by convention.

**Change these sites** (line numbers at `6fa72a8`) to test the variant,
keeping their `#[cfg]`:

| File | Line | Now | Becomes |
| ---- | ---- | --- | ------- |
| `src/nes_ppu.rs` | 370 | `if nes.nes_rom.mapper_number == 4 {` | `if matches!(nes.nes_mapper.state, MapperState::Mapper4(_)) {` |
| `src/nes_ppu.rs` | 509 | `if mapper_update && nes.nes_rom.mapper_number == 4 {` | same pattern |
| `src/nes_ppu.rs` | 524 | `if nes.nes_rom.mapper_number == 4 {` | same pattern |
| `src/nes_cpu.rs` | 211, 524 | `mapper_number == 1 && unsafe { nes_mapper1_wram_enabled(nes) } == 0` | `matches!(nes.nes_mapper.state, MapperState::Mapper1(_)) && ...` |

**Leave** checks that don't touch mapper state: `nes.rs` near line 2527
(MMC3 scanline timing), and the `4 =>`/`19 =>` arms in
`nes_ppu.rs::inline_chr_ram_read`/`write` and `nes.rs::inline_chr_row`
(they read core fields `protection_ram` and `ppu_vram`).

**Done when.** The five sites are changed and the gates pass.

## Task 4: template consts as `const fn`s

**Problem.** Two consts hold interior mutability and carry
`#[allow(clippy::declare_interior_mutable_const)]`:
`GbScratch::ZERO` (`supren/crates/games/src/gameboy/cart.rs`) and
`AudioRing::EMPTY` (`supren/crates/games/src/gameboy/audio.rs`). They are
templates for fresh values, which `const fn`s express without the allow.

**Change.** Replace each with a `pub const fn zero() -> Self` /
`pub const fn empty() -> Self` holding the same body, update every use
(`GbScratch::ZERO` → `GbScratch::zero()`, `AudioRing::EMPTY` →
`AudioRing::empty()`; about 10 sites, including const initializers such
as `NesScratch::EMPTY`), and remove both allows. Mark the functions
`#[no_panic]` like their neighbours.

**Leave** the other new allows; `docs/cleanup-debt.md` item 13 explains
each.

**Done when.** `rg "declare_interior_mutable_const" supren` finds nothing
and the gates pass.

## Task 5: stale overlay names in the build tooling

**Update (2026-10-30).** Mostly superseded: the firmware overlaps
`.gb_code`, `.nes_code` and `.drone_code` again (session RAM code, see
`docs/emulators/nes-ram-code-plan.md`), and the prover's domains come from
`no_panic::OVERLAY_SECTIONS`. Only the `analyze.rs` fixture rename still
applies; skip the doc-comment sentence below.

**Problem.** Nothing in the firmware overlaps any more, but the build
tooling still names the old sections:

- `supren-build/src/analyze.rs` test fixture uses `.gb_session`,
  `.gb_code`, `.nes_code` to model overlapping sections;
- `supren-build/src/no_panic.rs` and `src/no_panic/dwarf.rs` tag
  `.gb_code`/`.nes_code` as overlay "domains"; `.gb_code` exists only in
  their unit tests.

**Change.** Keep the overlay support; it is deliberate, for a future
shared RAM-code scheme. Rename the `analyze.rs` fixture sections to neutral
names (`.overlay_data`, `.overlay_a`, `.overlay_b`) and adjust its
assertion comments. Add one sentence to the doc comment above the
overlay-domain code in `no_panic.rs` saying no firmware section overlaps
today, and that `.nes_code` is the only named domain the firmware still
emits. Don't change the prover's logic.

**Done when.** `cargo test -p supren-build` passes (82 passed, 1 ignored)
and the gates pass.

## After phase 1

Update `docs/cleanup-debt.md`: mark items 1, 2, 4, 11 and 13 done with
their commits, and record the new line counts for `hooks.rs` and
`mapper_state.rs` and the new `unsafe` count.
