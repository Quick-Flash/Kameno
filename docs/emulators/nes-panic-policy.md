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

1. **Mapper hooks as enums.** Done (`b305167`). Each slot holds
   `Option<SlotHook>` (`hooks.rs`), an enum with one variant per function
   installed there, gated like its mapper module; `SlotHook::call` matches
   to a direct call.
1a. **Edition 2024.** Done (`4921c7e`): `supren-nes` was the last crate on
   2021.
1b. **Every mapper in firmware.** Done (`7241f29`, `6158d72`). Mapper state
   was 140 side-by-side fields (379 KB with all mappers); `MapperState`
   (`mapper_state.rs`) is one enum, sized by the largest mapper (64 KiB).
   Linked RAM 440.01 KB -> 452.74 KB. Mapper 235's PRG-read pointer is gone:
   it follows from the selected variant.
2. **Output callbacks.** Replace the type-erased pointers with a direct path
   to the one firmware output (the games crate's NES host).
3. **Bus host.** Replace `&dyn BusHost` with static dispatch for the
   firmware host. Options, decided when this step starts: a host type
   parameter on the core, or a fixed host type selected at build time.
4. **Traps.** Remove the remaining panic sites: `RefCell` borrows in
   `instance.rs`, then bounds checks, by exact-size arrays and masks where
   the index range is known.
5. **Policy.** `cargo xtask no-panic` passes; record the result here.

## Progress

| After step              | Indirect calls | Traps | Prover failures |
| ----------------------- | -------------- | ----- | --------------- |
| start (7 mappers)       | 54             | 65    | 15              |
| 1: hook enums           | 37             | 64    |                 |
| 1b: all 195 mappers     | 37             | 720   |                 |

With every mapper linked, most traps are in ~30 MMC3-style
`mapperN_update_banks` functions (10-18 each), the same code repeated per
clone; step 4 fixes the shared patterns once each.
