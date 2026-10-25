<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES owned instance: S1/S3 audit

This note records current code shape and constraints for S1 and S3 in
[`nes-port-plan.md`](nes-port-plan.md). It does not approve an implementation
or change mapper scope.

## Required shape

`Nes<H>` must own one emulator context and its host. Initialization must write
the context in place so a large value never passes through a firmware task
stack. Host callbacks must receive instance-specific context. Two instances
must run independently.

Host gates and firmware must exercise the same selected-mapper core behavior.
Do not keep separate host and firmware emulation algorithms, or retain a
legacy algorithm as a host compatibility path. `mapper-all` may select
host-only storage for extra host mappers, but shared mappers must run the same
banking, bus, PPU, CPU, and APU logic in both builds. Update the reference
runner to use the owned-instance API, so host regressions cover that API.

P1 permits battery-backed PRG-RAM only. Do not expose full-machine snapshot
save/load or restore APIs. Regression traces and frame snapshots remain host
test outputs, not restorable emulator state.

## Current layout and hazards

- [`supren/crates/supren-nes/src/nes.rs`](../../supren/crates/supren-nes/src/nes.rs)
  defines `nes` with `nes_draw_data: [u32; 61_440]`: exactly 245,760 bytes.
  Rendering writes this full 256×240 ARGB frame; `nes_draw` receives it at
  frame end. The same file's `nes_init` allocates the context and `nes_deinit`
  frees it.
- The `pub struct nes` declaration is duplicated across 203 source files:
  seven library translation units (`nes.rs`, `nes_cpu.rs`, `nes_ppu.rs`,
  `nes_rom.rs`, `nes_apu.rs`, `nes_state.rs`, `nes_mapper.rs`), 195 mapper
  translation units under `src/nes_mapper/`, and `src/bin/nes_reference.rs`.
  These local C2Rust types are pointer views with matching C layouts. Do not
  shrink one allocation and cast it to old larger `nes_t` views. Unify or
  update all declarations before changing context layout, then prove offsets,
  size, and FFI use.
- An automated structural-equivalence pass could compare normalized field
  types, order, bitfield layout, and alignment across these declarations, then
  generate or substitute one canonical declaration. This is a candidate for
  reducing manual drift, not an approved implementation. It needs proof that
  every translation unit is covered and that host mapper regressions and FFI
  layout checks still pass.
- [`nes_rom.rs`](../../supren/crates/supren-nes/src/nes_rom.rs) file loader allocates complete PRG/CHR images; raw image loader borrows
  caller-owned PRG/CHR ROM and allocates only writable backing where needed. `nes_mapper.rs` banking helpers install
  raw pointers into CPU PRG banks and PPU CHR banks. CPU reads and DMA in
  `nes_cpu.rs`, and CHR reads/writes in `nes_ppu.rs`, dereference those
  pointers. DMA currently returns a direct PRG pointer, so host-backed ROM
  needs an explicit bus-read path there too.
- Allocation sites include context and full ROM loading, 8 KiB CHR-RAM and
  SRAM paths in `nes_rom.rs`, SRAM in mapper 0 and mapper 1, mapper-1 register
  state, and mapper-4 register state plus a separate 2 KiB protection RAM.
  Mapper 2, 3, and 7 have no `nes_malloc` call. Firmware mappers are 0, 1, 2,
  3, 4, 7, and 9. Give each RAM/state resource one owner. Do not duplicate inline
  RAM and host/page-cache RAM.
- `nes_draw` in `nes.rs` and `nes_sound_output` in `nes_apu.rs` have no instance
  argument. The reference runner in
  [`bin/nes_reference.rs`](../../supren/crates/supren-nes/src/bin/nes_reference.rs)
  ignores draw callback and hashes `nes_draw_data`; PCM hash and runner frame
  counters are global. Those callbacks cannot back a two-instance API. Move
  frame accumulation and trace hashing into runner-owned state, fed by
  per-line output; route audio to the matching host.
- `nes_state.rs` contains both battery persistence and full-machine
  serialization. Keep only interfaces needed for P1 battery saves; do not
  preserve a full snapshot API as part of the new instance surface.

GB precedent: [`supren-gb/src/core.rs`](../../supren/crates/supren-gb/src/core.rs)
owns `Gb<H>` and initializes it in place. The cartridge host in
[`gameboy/cart.rs`](../../supren/crates/games/src/gameboy/cart.rs) borrows the
existing page pool and serves ROM/RAM without copying full ROM into the core.
NES session memory must overlay GB session reservation and reuse existing
cache pools. P1 requires lower NES runtime RAM than the measured GBC runtime
footprint; E1 measurement is the comparison source.

## Memory accounting

Removing the ARGB framebuffer saves exactly 245,760 bytes from the current
context. Other known inline storage includes 2,048-byte CPU RAM, PPU VRAM,
OAM and line scratch, and an 882-byte APU sample buffer. ROM, CHR-RAM,
PRG-RAM, mapper state, line output storage, `Host`, and shared cache use also
belong in the runtime accounting.

Do not claim a target size from field arithmetic. Record exact
`size_of::<Nes<ConcreteHost>>()` on host and firmware targets after the
canonical layout exists. Also measure external per-session cache/RAM use
against E1 GBC footprint and shared reservations. S1's planned `<30 KB`
`Nes<_>` gate and P1's lower-than-GBC gate both require measured evidence;
passing `size_of` alone does not prove total runtime RAM.

## Migration slices

Keep slices sequential. Each slice must preserve existing traces and host
mapper support. Do not start these before B2a/B2b complete.

1. **Canonical context and owned lifecycle.** Paths: `supren/crates/supren-nes/src/lib.rs`,
   `nes.rs`, `nes_cpu.rs`, `nes_ppu.rs`, `nes_rom.rs`, `nes_apu.rs`,
   `nes_state.rs`, `nes_mapper.rs`, `nes_mapper/nes_mapper*.rs`, and
   `bin/nes_reference.rs`. Unify/update all 203 context declarations before
   any layout shrink. Add the owned, in-place API and instance-aware callback
   context; remove context allocation from that API. Gate: layout/offset proof,
   two instances with independent hosts, `cargo test -p supren-nes --lib`, and
   corrected host trace gates unchanged.
2. **Host ROM/RAM and mapper state.** Paths: `nes_rom.rs`, `nes_mapper.rs`,
   `nes_cpu.rs`, `nes_ppu.rs`, `nes_mapper/nes_mapper0.rs`, `nes_mapper1.rs`,
   `nes_mapper2.rs`, `nes_mapper3.rs`, `nes_mapper4.rs`, `nes_mapper7.rs`,
   plus `nes_mapper/nes_mapper*.rs` only where the proved shared layout or
   host-only mapper storage requires it. Route PRG reads, DMA, CHR reads/writes,
   trainer bytes, and battery RAM through owned host storage. Preserve one
   banking algorithm for selected mappers in host and firmware. Gate:
   `cargo xtask emulator-accept --console nes --corrected` remains 17/17 in
   both profiles; system-suite results and all host-only mapper regressions
   remain unchanged; two-instance isolation still passes.
3. **Line and audio output.** Paths: `nes.rs`, `nes_apu.rs`,
   `bin/nes_reference.rs`. Replace full core framebuffer with host line output
   `[u32; 256]` preserving palette colors and emphasis; stream audio to owning
   host. Runner owns its ARGB frame and PCM/frame trace state. Gate: every
   corrected C-card trace, frame hash, and PCM hash stays byte-identical; exact
   context size is printed; S1 size and P1 RAM gates are measured.
4. **Mapper feature gates.** Paths: `supren/crates/supren-nes/Cargo.toml`,
   `src/nes_mapper.rs`, and mapper module declarations in
   `src/nes_mapper/nes_mapper*.rs` as required by cfgs. Keep host default
   `mapper-all`; compile firmware with only mapper0,1,2,3,4,7,9. Unknown mapper
   returns init error. Gate: exact S3 no-default-features build passes and
   mapper-all host acceptance/suite gates remain unchanged.

Acceptance commands and fixed counts live in
[`nes-port-plan.md`](nes-port-plan.md). Current host system-suite baseline is
36/42 required and 0/39 probes; B2a/B2b own correction of that baseline. S1
must not update expected counts to accommodate API migration.

## P2 update

User approved mapper9/MMC2 for firmware to keep Punch-Out!! playable. Include
its register/latch state, pattern fetch hooks, feature and T2 tests in S1/S3.

## S1a result

Canonicalization completed2026-10-25:202 noncanonical modules now alias71
shared types;14,342 aliases replace copied records. One `nes` definition remains.
Out-of-closure mapper/header records stay local. Exact17 fixture+82 suite
outputs match before/after in both profiles (198 pairs); full commercial smoke
hashes unchanged. Vector/replay/system gates and crate format check pass.
Context size unchanged254,952 bytes. This removes layout drift before shrinking
frame storage; owned lifetime, ROM bus and callbacks remain S1 work.

## Existing display buffers (user clarification)

Firmware reuses `STRIP_BUF_A/B` from `supren/src/tasks/display.rs`, not a new
full NES framebuffer. Shared GB/GBC session memory remains fixed. Streaming
core scanline and PC runner frame are distinct: only PC runner retains full
ARGB for regression evidence. Strip-paced VM execution/ownership belongs to
S1/E1 design and must preserve frame-level traces and audio behavior.
