# NES under the panic policy

## Goal

`cargo xtask no-panic` passes with the NES linked. Today every one of its 15
failing `#[no_panic]` functions fails only because a path reaches NES code:
switching games drops the previous game (`NesLive::drop`), and `GamesHost`
ticks and draws whichever game is active.

## What the prover sees

Release firmware (`panic-check` profile) linked mappers 0, 1, 2, 3, 4, 7 and 9
when this started. Its `supren_nes` code held:

- 54 indirect calls in 11 functions (`step_scanline` 21, `nes_opcode` 15,
  `nes_cpu_reset` 5, ...). The prover cannot see an indirect call's target,
  so each one counts as a panic.
- 65 traps (panics: bounds checks, `unwrap`, `RefCell` borrows) in 18
  functions (`nes_apu_frame` 24, `step_scanline` 15, `mapper4_update_banks` 6,
  ...).

The indirect calls come from three places:

1. Mapper hooks: `nes_mapper_t`'s 15 `Option<unsafe fn>` slots (`mapper_write`,
   `mapper_hsync`, ...), installed by each mapper's `init` (614 sites in 195
   mapper files).
2. The bus host: `bus.host: Option<&dyn BusHost>`, called on every PRG/CHR
   read and write.
3. Output callbacks: `output.rs`'s type-erased `line`, `line_job`, `audio`
   and `frame` pointers.

## Steps

Each step builds, keeps `cargo test -p supren-nes` and the games tests
passing, and is committed separately. Progress is measured by the trap and
indirect-call counts above.

1. **Mapper hooks as enums.** Done (`7069bf6`). Each slot holds
   `Option<SlotHook>` (`hooks.rs`), an enum with one variant per function
   installed there, gated like its mapper module; `SlotHook::call` matches
   to a direct call.
1a. **Edition 2024.** Done (`a786db2`): `supren-nes` was the last crate on
   2021.
1b. **Every mapper in firmware.** Done (`22497b5`, `8d4dfcc`). Mapper state
   was 140 side-by-side fields (379 KB with all mappers); `MapperState`
   (`mapper_state.rs`) is one enum, sized by the largest mapper (64 KiB).
   Linked RAM 440.01 KB -> 452.74 KB. Mapper 235's PRG-read pointer is gone:
   it follows from the selected variant.
2. **Output callbacks.** Done (`ac4b986`): removed; frame output joined
   `BusHost`.
3. **Run the NES on the emulator task.** Done (`023b99a`), replacing the
   planned static bus host: making the core generic would not have removed
   the SD card's `dyn RomStore` calls on cache misses. `nes::runner` runs
   the machine like the Game Boy's runner and lines reach the display
   through `nes::queue::LineQueue`, so no `#[no_panic]` path reaches NES
   code. The core's traps become ordinary hardening work.
3a. **Board CHR RAM; mapper 168 dropped.** Done (`70c1386`). Linked RAM
   440.05 KB.
4. **Remaining failures.** `GamesHost::tick` and `handle_input` reach the
   SD card through `dyn RomStore` from Game Boy and NES session code; see
   `docs/cleanup-debt.md` item 12.

## Progress

| After step              | Indirect calls | Traps | Prover failures |
| ----------------------- | -------------- | ----- | --------------- |
| start (7 mappers)       | 54             | 65    | 15              |
| 1: hook enums           | 37             | 64    |                 |
| 1b: all 195 mappers     | 37             | 720   |                 |
| 2: no output callbacks  | 32             | 705   | 7               |
| 3: NES runner           | not on checked paths | | 2           |

With every mapper linked, most traps are in ~30 MMC3-style
`mapperN_update_banks` functions (10-18 each), the same code repeated per
clone; step 4 fixes the shared patterns once each.
