<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES mappers as types that own their state

Design note and record for task 8 of `docs/cleanup-phase4.md`. Behavior, RAM
and cost did not change; the trace baseline, the M33 bench and
`cargo xtask build-release` were the proof at every step.

## Shape

**One type per mapper.** Each mapper module defines a type named after the
mapper (`Mapper4`, `Mapper235`; a mapper without registers is a unit struct)
that owns its registers and on-cartridge memory, and implements the hooks it
uses as methods of `MapperHooks` (`mapper_view.rs`). The trait only supplies
no-op defaults, so a mapper writes just the slots it uses; it is never used as
`dyn`. Helpers are inherent methods taking `&self`/`&mut self` and the view.

```rust
impl MapperHooks for Mapper4 {
    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) { ... }
    fn hsync(&mut self, v: &mut MapperView<'_>) { ... }
}
```

**One enum over the types.** `mappers.rs` lists every mapper once (number,
module and type, `cfg`, how it loads). `mapper_state.rs` generates
`MapperState`, one variant per type plus `None`, `select`, and one method per
slot that matches the variant and calls the type's method. Only one mapper
runs at a time, so the enum costs the largest mapper, not the sum.

**Dispatch.** Each slot has an `#[inline(never)]` method on `Cartridge`
(`cart.mapper_write(links, a, d)`, `mapper_hsync`, ...) that splits the
cartridge with `mapper_parts`, matches the state and runs the type's method
inlined. A call
site never contains the `match` over every mapper (`docs/emulators/nes.md`,
"Speed on the device": inlining the hook dispatch once doubled `nes_opcode`).
`mapper_ppu` keeps its `.nes_ramfunc.hooks.ppu` link section, and the PPU
methods of the mappers that use it stay `#[inline(never)]` so the RAM
dispatch calls out to flash as before.

The 14 slots are `init, deinit, vsync, hsync, state_reapply, write, sram, apu,
io_write, read_sram, read_apu, cpu_clock, ppu, render_screen`.

- Seven are compiled only with `mapper-all` (`deinit, vsync, io_write, sram,
  read_sram, read_apu, render_screen`): no mapper of the firmware's subset
  (0, 1, 2, 3, 4, 7, 9) uses them, so their call sites, trait methods and
  `MapperState` arms don't exist there.
- `state_reapply` has no caller outside tests (the NES has no save state yet);
  it is `cfg(test)`.
- `read_sram` returns `Option<u8>`: `None` unless the type sets
  `READS_SRAM`, in which case the read doesn't reach the cartridge's RAM.
- An unused slot does nothing: the default method is empty, and `Machine`
  calls it unconditionally.

**Runtime flags.** Two cheap filters stay because the call sites sit on the
instruction and tile-fetch hot paths: `Mapper::cpu_clock_armed` (the CPU
skips `mapper_cpu_clock` unless it is set; boards that count CPU cycles set it
when they load, MMC3 arms and disarms it as its A12 filter saturates) and the
PPU tile range `mapper_ppu_tile_min/max` (empty unless the mapper sets one).

## The view

A hook gets its own `&mut self` plus a `MapperView` built by splitting the
cartridge and the links it has to the rest of the machine, so the registers and
everything else are disjoint borrows:

```rust
pub(crate) struct MapperView<'a> {
    pub rom: &'a RomInfo,                  // sizes, mirroring, ...
    pub prg_base: u32, pub chr_base: u32,  // bus storage bases
    pub prg_offsets: &'a mut [u32; 4],
    pub chr_offsets: &'a mut [u32; 8],
    pub irq_pending: &'a mut u8,           // the CPU's IRQ line
    pub prg_banks: &'a mut [PrgBank; 4],   // PRG window kinds
    pub fetch_base: &'a mut u16,           // instruction fetch cache tag
    pub write_burst: u8,                   // CPU writes this instruction
    pub ppu: PpuLink<'a>,                  // bank maps, mask, address
    pub cpu_clock: &'a mut bool,           // Mapper::cpu_clock_armed
    // mapper-all only: host, scanline, exp_audio, chr_hi, audio
}
```

`Cartridge::mapper_parts` is the only place that builds the view; its dispatch
methods (`Cartridge::mapper_write`, ...) take a `MapperLinks` (IRQ line, PPU and
in the all-mapper build the expansion audio and scanline). `CpuBus` and `PpuBus`
(see "Phase 4 task 9 slices" in `docs/cleanup-debt.md`) build the links, and
`Machine::mapper_*` are one-line wrappers for the system glue and the tests. The
view has no registers of another mapper and no `cpu_ram`. The shared bank
loaders (`load_prgrom_8k/16k/32k`, `load_chrrom_1k/4k/8k`), `screen_mirrors`,
`irq`, `prg_rom_byte`, `prg_bank_byte` and the expansion audio access are
methods on the view. A body that uses a local named `v` names the view `view`
instead.

## Loading, selection, size

`nes_load_mapper` runs the old mapper's `deinit` (`mapper-all`), clears the
`Mapper`, selects the number's variant (`MapperState::select`, written in
place and zeroed as on power-up, so no state up to 64 KiB passes through a
temporary; the one `unsafe` `zeroed` call is reviewed in task 10), loads CHR
bank 0 and runs the table's load clause: `loads` (nothing to set up),
`loads_with(f)` (a function for what is not registers: the CPU-clock arming,
the PPU tile range, the expansion audio chip) or `unloadable` (mapper 81 is in
the table but was never reachable, and stays so). `init` then builds the
banks. Mapper types contain only integers and arrays (`Copy`, `repr(C)`).

`size_of::<MapperState>()` is unchanged in the default build (32,816 bytes;
`Mapper` 32,824, `Machine` 43,600 after the hook slots went; task 9 then moved
`Mapper` into `Cartridge`) and the firmware subset's `Machine` was 12,856 bytes
(12,872 before).

## How history went

Stage 1 (`95ec996`) built the mechanism and converted mappers 4, 1 and 5.
Thirteen batches of 15 converted the rest (commits `Typed NES mappers 0-18`
... `244-255`); during them each hook enum had a `Typed` variant so typed and
untyped mappers coexisted. The last commit removed the hook enums, the
`Option` slots, the accessors, the per-mapper `state()` helpers and the free
bank-loader wrappers.

**Layout hazard.** Adding a `Typed` variant to a hook enum that no mapper of
the firmware subset used (sram, read_sram) made its `Option` slot one byte
instead of zero, grew `Mapper` by 2 bytes and moved `Machine.nes_draw_data`
from a 4-byte-aligned offset to a 2-byte-aligned one, so the 256-byte copy
into it went through the generic byte `memcpy` instead of `memcpy4`: +3.8% M33
instructions per frame from nothing the mappers did. The slots used only by
`mapper-all` mappers are therefore absent from the subset. Any change to
`Machine`'s layout needs the M33 bench, and `nes_draw_data` is only ever
written (a test reads it), so a layout-proof copy is a possible follow-up.

## Measurements

M33 bench (instructions per frame), `95ec996` against the last commit:

| Case | `95ec996` | final | Change |
| ---- | --------: | ----: | -----: |
| `nes-busy-bg` | 4,784,794 | 4,783,939 | -0.02% |
| `nes-busy-spr` | 5,495,990 | 5,495,134 | -0.02% |
| `nes-busy-apu` | 4,841,472 | 4,840,749 | -0.01% |
| `nes-busy-mmc1` | 6,340,744 | 6,315,498 | -0.40% |
| `nes-busy-mmc3` | 5,123,054 | 5,101,134 | -0.43% |

Digests and states identical. `ramfunc` 27,100 to 26,722 bytes. The batches
before the last ran within 0.15% of `95ec996`. Device check pending (no SWD
probe).
