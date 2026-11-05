<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES mappers as types that own their state

Design note for task 8 of `docs/cleanup-phase4.md`. Behavior, RAM and cost
must not change; the trace baseline, the M33 bench and `cargo xtask build-release`
are the proof.

## Today

- `mappers.rs` lists every mapper once. Three macros read it: `hooks.rs`
  (14 hook enums, one per slot, each with an `#[inline(never)] call` that
  matches the variant to a free function), `mapper_state.rs` (the
  `MapperState` enum, `select`, and `unsafe` accessors `mapperN()` /
  `mapperN_ref()`), and `nes_mapper.rs` (module declarations and the loader).
- `Machine.mapper` (`Mapper`, `Copy`) holds 14 `Option<...Hook>` slots, the
  PPU-hook tile range, `mapper_chr_hi`, `mapper_audio` and `state:
  MapperState`.
- A mapper's `nes_mapperN_init` loader installs its hooks into the slots.
  Every hook is `fn(&mut Machine, ...)`; it reaches its registers through
  `state(&mut nes.mapper.state)`, an `unsafe` accessor whose only safety
  argument is "this mapper is selected".
- Call sites (`nes_cpu.rs`, `nes.rs`, `instance.rs`) test the slot's `Option`
  and call `hook.call(nes, ...)`. Two slots are dynamic: MMC3 arms and
  disarms `mapper_cpu_clock` as its A12 filter saturates, so the CPU skips the
  call entirely most of the time.
- A few places match on the `MapperState` variant directly: PPU nametable
  reads for mapper 5, the A12 notification for mapper 4, the WRAM gate for
  mapper 1, the PRG special cases for mappers 31 and 235.

## Target shape

**An enum of mapper types.** The table generates

```rust
pub enum MapperState {          // keeps its name until the last batch
    None,
    Mapper1(Mapper1),           // one variant per mapper that has a type
    Mapper4(Mapper4),
    Mapper5(Mapper5),
    // ... legacy variants (payload = register struct) until converted
}
```

Each mapper module defines a type that owns its registers (today's register
struct, renamed to the mapper's name: `Mapper4Registers` becomes `Mapper4`)
and implements the hooks it uses as methods:

```rust
impl MapperHooks for Mapper4 {
    #[inline]
    fn write(&mut self, v: &mut MapperView, address: u16, data: u8) { ... }
    #[inline]
    fn hsync(&mut self, v: &mut MapperView) { ... }
    // init, apu, cpu_clock, state_reapply, ...
}
```

`MapperHooks` is a trait only to supply default no-op methods for every slot,
so a mapper writes just the slots it uses. It is never used as `dyn`; dispatch
is the generated enum.

**One method per slot on the enum**, generated from the table:

```rust
impl MapperState {
    fn write(&mut self, v: &mut MapperView, address: u16, data: u8) {
        match self {
            Self::Mapper1(m) => m.write(v, address, data),
            Self::Mapper4(m) => m.write(v, address, data),
            ...
            _ => {}
        }
    }
}
```

The 14 slots are `init, deinit, vsync, hsync, state_reapply, write, sram, apu,
io_write, read_sram, read_apu, cpu_clock, ppu, render_screen`. A mapper without
state (0, 2, 3, 7, ...) becomes a unit-like type in the same enum; its `write`
is the only method it implements.

**Narrow view.** A hook gets its own `&mut self` plus a `MapperView`, built by
splitting the machine, so the mapper state and the rest of the machine are
disjoint borrows:

```rust
pub(crate) struct MapperView<'a> {
    pub rom: &'a RomInfo,                  // sizes, mirroring, mmc1_strict, ...
    pub prg_base: u32, pub chr_base: u32,  // bus storage bases
    pub prg_offsets: &'a mut [u32; 4],
    pub chr_offsets: &'a mut [u32; 8],
    pub cpu: &'a mut Cpu,                  // irq_pending, prg_banks, fetch_base, write_burst
    pub ppu: &'a mut Ppu,                  // banks.pattern / banks.nametable, mask
    pub apu: &'a mut Apu,                  // exp_audio (MMC5 pulses/PCM)
    pub chr_hi: &'a mut u8,                // Mapper::mapper_chr_hi
    pub audio: &'a mut u8,                 // Mapper::mapper_audio
    pub cpu_clock: &'a mut Option<CpuClockHook>, // the dynamic cpu_clock slot
}
```

`Machine::mapper_parts(&mut self) -> (&mut MapperState, MapperView<'_>)` is the
only place that destructures `Machine`. The view has no `state`, no host, no
`cpu_ram`: a hook can't reach another mapper's registers or the whole machine.
`cpu`, `ppu` and `apu` are the whole component structs, not field lists; task 9
narrows them to bus views when it splits `Machine`.

The shared bank loaders (`nes_load_prgrom_8k/16k/32k`, `nes_load_chrrom_1k/4k/8k`)
and `nes_ppu_screen_mirrors` become methods on the view (`v.load_prgrom_8k(..)`,
`v.screen_mirrors(..)`). The old free functions stay as one-line wrappers
that build the view, so unconverted mappers still compile unchanged, and are
deleted with the last unconverted mapper.

**Inlining.** Dispatch stays out of line at the same points as the hook
`call`s today. `MapperState`'s slot methods and the mapper methods are
`#[inline]`; the out-of-line function is the one the call site invokes. During
migration that function is the hook enum's `call` (see below); in the end state
it is a `#[inline(never)]` method on `Machine` (`nes.mapper_write(a, d)`) that
splits the machine, matches `self`, and runs the mapper method inlined. A
call site never contains the `match` over every mapper
(`docs/emulators/nes.md`, "Speed on the device": inlining the hook `call`s once
doubled `nes_opcode`). `ppu` keeps its RAM `link_section`; MMC3's
`mapper4_update_banks` keeps its.

**Option slots.** The `Option<Hook>` fields exist only to say "this mapper
installed that hook". Once every mapper is a type, "installed" is "the arm
exists", so the fields and hook enums go. Two slots keep a runtime flag
because the call sites use it as a cheap filter: `cpu_clock` (a `bool`,
armed/disarmed by MMC3, set per mapper in `state_reapply`) and `ppu` (the
existing `mapper_ppu_tile_min/max` already gates it). Everything else is
called unconditionally and the empty arm returns.

## Loader, selection, reapply, save state

- **Selection.** `MapperState::select(number)` stays: it writes the variant in
  place, zeroed as on power-up, so no 64 KiB temporary exists. Mapper types
  contain only integers and arrays, as today (`Copy`, `repr(C)`); the one
  `unsafe` `zeroed` call is the same and is reviewed in task 10 (in-place
  construction), not here.
- **Loader.** `nes_load_mapper` is unchanged: deinit the old mapper, reset
  `Mapper`, select the variant, load CHR bank 0, run the number's `load`
  function. For a typed mapper the load function sets only what is dynamic
  (today: the slots; in the end state nothing).
- **Init and reapply.** `init` and `state_reapply` are two more slots
  (`v.init`, `v.state_reapply`) run by `instance.rs` and the state loader at
  the places that run them today, in the same order. `state_reapply` rebuilds
  everything derived from registers (banks, nametables, the MMC3 `cpu_clock`
  arming), so a restored `MapperState` is enough: save state keeps copying the
  enum bytes, and the enum is `Copy`, so nothing about it changes.
- **Battery.** SRAM persistence is in `RomInfo` and the bus, not in mapper
  state; untouched.
- **`Machine`.** `Machine.mapper.state` keeps its type name and place, so the
  few direct matches (PPU nametable reads for mapper 5, the A12 notification
  for mapper 4, the mapper 1 WRAM gate, mappers 31/235 PRG reads) keep
  `match &self.mapper.state { MapperState::Mapper5(m) => ... }` with a typed
  `m` and a method call (`m.wram_enabled(&nes.rom)`) instead of an
  `unsafe` accessor.

## Size

The enum has the same variants as today, each carrying the same bytes, so
`size_of::<MapperState>()` is unchanged: 32,816 bytes in the default build
(`mapper-all`; largest variant is the state of a 32 KiB mapper), `Mapper`
32,836, `Machine` 43,616. A converted type may not grow its register struct
(`Mapper4` keeps its 2 KiB protection RAM, `Mapper5` its 2 KiB of EXRAM and
fill nametable). Each batch re-measures the three sizes with a throwaway test
(`size_of::<MapperState>()`, `Mapper`, `Machine`) and reports them. Firmware RAM is bounded by the same figure plus the
unchanged `Machine`, and `cargo xtask build-release` must report `RAM:` no
higher than the baseline.

## Migration

Table entries gain a `typed [Type]` clause next to `state [...]`. A mapper is
either legacy (`state [Variant(Regs) acc acc_ref]` plus a hook list) or typed
(`state []`, `typed [Mapper4]`, empty hook list); a build has both kinds at
once, so every batch is one green commit.

- `MapperState` gets one variant per legacy `state` entry and one per `typed`
  entry. `select` zero-fills either.
- Each slot's hook enum gains a `Typed` variant whose body is
  `typed_<slot>(nes, ...)`: split the machine with `mapper_parts` and call the
  generated `MapperState::<slot>` method. A typed mapper's loader installs
  `Hook::Typed` in the slots it uses (dynamic ones too: MMC3 re-arms
  `cpu_clock` with `CpuClockHook::Typed`). Call sites do not change, so the
  existing out-of-line `call` and the `Option` filter keep working and the
  legacy mappers' dispatch is untouched.
- A slot's `Typed` variant is added when the first mapper needs it. Stage 1
  needs: `init, vsync, hsync, state_reapply, write, apu, read_apu, cpu_clock,
  render_screen`. `deinit`, `sram`, `io_write`, `read_sram` and `ppu` are added
  by the batch that first needs them (their call sites and `.nes_ramfunc`
  placement are the sensitive ones; the `ppu` one is converted with the
  mappers 9/10 batch).
- **Stage 1 (this commit pair):** mechanism, mappers 4, 1, 5. Review.
- **Batches of 15** in table order, each: move a mapper's `state`/hook entries
  to `typed`, rename its register struct, rewrite its functions as methods,
  delete its `mapperN()` accessors and fix tests that used them. Gates every
  batch: `cargo test -p supren-nes`, mapper-subset check, `cargo test -p
  supren-games`, clippy, the trace baseline, build-release, no-panic, the M33
  bench (instructions within +1%).
- **Last batch:** delete the hook enums and the `Option` slots (keep
  `cpu_clock` armed flag and the `ppu` tile gate), `hooks.rs`, the accessor
  macro, `with_mappers!`'s hook clause, `nes_mapper_*_in_place` machinery that
  only reset `Option`s, and the free `nes_load_*` wrappers; call sites call the
  `#[inline(never)]` `Machine` methods. Re-run the size check and the device
  run.

## How 4, 1 and 5 fit

- **MMC3 (4).** `Mapper4` is `Mapper4Registers`. Bank rebuilding
  (`update_banks`) takes `&self` and the view: PRG via `v.load_prgrom_8k`, CHR
  via `v.load_chrrom_1k`, the protection-RAM override on `v.chr_offsets` and
  `v.ppu.banks.pattern`. `write` and `apu` mutate `self` then call
  `update_banks`; `hsync` reads `v.ppu.mask` and raises the IRQ through
  `v.cpu.irq_pending`. `cpu_clock` and `ppu_address` use `v.cpu_clock`. The PPU's
  A12 notification (already a narrow call taking registers, `irq_pending` and
  the slot) becomes `Mapper4::ppu_address(&mut self, irq_pending, cpu_clock,
  address)`; the PPU still passes its own fields because it has no `Machine`.
- **MMC1 (1).** `Mapper1` owns the shift register and banks. Write handling,
  `apply_prgbank/chr/chrbank` take `&mut self`/`&self` and the view
  (`v.rom`, `v.cpu.write_burst`, the loaders, `v.screen_mirrors`). The WRAM
  gate used by `nes_cpu.rs` becomes `Mapper1::wram_enabled(&self, rom: &RomInfo)`.
- **MMC5 (5).** `Mapper5` owns the registers, EXRAM and fill nametable. The
  PPU keeps its direct nametable reads (`m.exram[..]`, `m.fill_nt[..]`), now
  typed fields. `apu`/`read_apu` call the APU expansion through
  `v.audio` and `v.apu.exp_audio` (the existing `_state` functions); `hsync`
  raises the IRQ via `v.cpu`; `render_screen` and `state_reapply` use the
  loaders and `v.ppu.banks.nametable`; `init` sets `*v.chr_hi` and `*v.audio`.

## Risks

- The view is built per hook call. Out of line it would be a dozen stores; it
  must be inlined into the one out-of-line dispatch function so the compiler
  drops the unused fields. The M33 bench decides; if a slot regresses, the
  fix is a narrower view for that slot, not an inline attribute on the call.
- The `cpu_clock` and `ppu` filters sit on the instruction and tile-fetch hot
  paths; they keep their runtime flag so the common case never leaves the
  caller.
- `Typed` hooks add one `match` on the state discriminant inside `call`, where
  today's `match` is on the hook variant: same arm count per slot, so no code
  size change is expected, which the `ramfunc` size in the bench confirms.

## Stage 1 as built

Mechanism plus mappers 4, 1 and 5 (`mapper_view.rs`, `typed [..]` table
clause, `Typed` hook variants for `init, vsync, hsync, state_reapply, write,
apu, read_apu, cpu_clock, render_screen`).

- `MapperView` fields `apu`, `chr_hi` and `audio` exist only under
  `mapper-all` (only mapper 5 reads them so far); the firmware's mapper subset
  builds without them. `MapperView::irq` and the `nes_cpu_irq` RAM function
  are `mapper-all` too: MMC3 now sets `irq_pending` through the view.
- `MapperState` size is unchanged (32,816 bytes; `Mapper` 32,836; `Machine`
  43,616). `ramfunc` grows 27,060 to 27,216 bytes; firmware `RAM:` stays at
  435.26 KB.
- M33 bench (mapper 0 cartridges): digests and states identical; instructions
  per frame 3.3% lower (4,377,490 / 4,984,792 / 4,413,866 against 4,527,529 /
  5,135,280 / 4,563,905). The bench does not run mappers 1, 4 or 5, so their
  own cost is not measured yet.
