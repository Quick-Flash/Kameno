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

## Current layout and remaining hazards

S1a through S1d2 accepted. One canonical context in `src/nes.rs` replaces
203 generated declarations. Core holds one `[u32; 256]` working scanline;
PC runner separately owns full ARGB image for traces/screenshots. S1c removed
244,704 bytes from context. Subsequent bus fields add offsets/callback storage;
final owned type and firmware RAM report must measure complete footprint.

Per-context callbacks deliver native six-bit indices plus PPUMASK, audio and
frame completion. Runner output state belongs to each context. Two-context
unit test verifies independent ordered lines and audio/frame counts.

Approved mapper paths use host callbacks for CPU PRG/RAM, DMC/OAM DMA and
PPU pattern reads/CHR-RAM writes. Banking stores normalized offsets and null
pattern/PRG pointers in callback mode. Internal nametables and MMC3 protection
RAM still use direct pointers. MMC2 current tile captures precede latch changes.
Extra host mappers retain contiguous storage for their existing pointer paths.
Host callback mode currently still borrows legacy heap allocations; it does
not establish allocation-free owned initialization.

Remaining allocation sites include context, file-loader ROM storage, writable
CHR/SRAM backing, mapper 0/1 SRAM, mapper 1/4/9 register state and mapper 4
protection RAM. Raw image loader borrows caller ROM. Final `Nes<H>` must own
mapper state in place, let Host own ROM/CHR-RAM/PRG-RAM, and distinguish inline
ownership from legacy host-loader storage so teardown never frees inline RAM.
Review initializer order, pointer lifetimes and ROM database CRC paths before
replacing loader. No sentinel ROM pointers or allocation stubs.

`nes_state.rs` still contains legacy full-machine serialization. New safe API
must expose battery persistence only. Selected firmware build must eliminate
unneeded legacy file/heap paths and prove no_std target linkage.

Firmware must feed existing `STRIP_BUF_A/B` through current display pipeline;
no full NES image allocation. Planned S1e extracts resumable visible-line steps
with exact existing CPU/APU/mapper ordering, allowing strip-paced rendering.
This does not require separate emulator task unless measurements demand one.

GB precedent: [`supren-gb/src/core.rs`](../../supren/crates/supren-gb/src/core.rs)
owns `Gb<H>` and initializes it in place. The cartridge host in
[`gameboy/cart.rs`](../../supren/crates/games/src/gameboy/cart.rs) borrows the
existing page pool and serves ROM/RAM without copying full ROM into the core.
NES session memory must overlay GB session reservation and reuse existing
cache pools. P1 requires lower NES runtime RAM than the measured GBC runtime
footprint; E1 measurement is the comparison source.

## Memory accounting

Replacing full ARGB frame with one 1,024-byte line removed 244,704 bytes
from original context. Other known inline storage includes 2,048-byte CPU RAM, PPU VRAM,
OAM and line scratch, and an 882-byte APU sample buffer. ROM, CHR-RAM,
PRG-RAM, mapper state, line output storage, `Host`, and shared cache use also
belong in the runtime accounting.

Do not claim a target size from field arithmetic. Record exact
`size_of::<Nes<ConcreteHost>>()` on host and firmware targets after the
canonical layout exists. Also measure external per-session cache/RAM use
against E1 GBC footprint and shared reservations. S1's planned `<30 KB`
`Nes<_>` gate and P1's lower-than-GBC gate both require measured evidence;
passing `size_of` alone does not prove total runtime RAM.

## Original migration outline (historical)

Detailed accepted slices and next task contracts now live in port plan.
Outline below records original dependency concerns; it is not current status.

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
   `mapper-all`; compile firmware with only mapper0,1,2,3,4,7,9 (since
   superseded: firmware now builds `mapper-all`, see
   `nes-panic-policy.md`). Unknown mapper
   returns init error. Gate: exact S3 no-default-features build passes and
   mapper-all host acceptance/suite gates remain unchanged.

Acceptance commands and fixed counts live in
[`nes-port-plan.md`](nes-port-plan.md). Current host system-suite baseline is
43/43 required and 0/39 probes after accepted B2a/B2b corrections. S1 must
not change expected results to accommodate API migration.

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

## Next owned-storage boundaries (2026-10-25)

Read-only selected-mapper audit confirms initialization order constraints:

1. Pin wrapper before installing callback-data, internal PPU or mapper pointers.
2. Install bus before `nes_load_mapper`: it initializes CHR banks before mapper
   dispatch. Seed inline mapper register pointer **after** dispatch clears mapper
   record and **before** selected mapper's initialization callback.
3. Mappers 1/4/9 already skip register allocation when pointer exists. Mappers
   0/1/4 need explicit owned-storage handling for SRAM allocation; host callback
   mode alone does not imply inline ownership. Do not use fake SRAM pointers.
4. MMC3 lazily allocates 2 KiB protection RAM on `$5010=$8c`; owned mode must
   choose pinned inline storage there while retaining same mapping algorithm.
5. Owned drop must avoid legacy ROM unload/context free and mapper frees of
   inline state. Resources belong to wrapper/Host; no full-machine snapshot API.

Firmware ROM resides behind SD page cache, so contiguous ROM slices cannot be
required by final Host contract. Existing ROM database lookup computes CRC over
contiguous PRG then CHR. Separate CRC acquisition from metadata override application;
stream Host ROM bytes during allowed load interval and preserve known overrides.
Validate effective mapper after overrides, before dispatch. Loader's pointer-based
CRC routine must not run on null ROM pointers in owned mode.

Current core RAM window masks to 8 KiB. Host storage must preserve observed RAM
semantics for approved boards without duplicating PRG/CHR RAM inside wrapper.
Final metadata/board validation must preserve selected NES 2.0 submappers and
PAL timing; general header parsing alone does not prove supported board behavior.

## S1f implementation under validation

`instance.rs` now owns canonical context, selected mapper register union,
2 KiB MMC3 protection backing, frame stepper and Host. Caller supplies pinned
uninitialized storage; initialization writes fields directly, never constructs
whole instance as stack temporary. Host supplies full-file ROM reads plus
PRG/CHR RAM and synchronous line/audio callbacks. Host callbacks receive only
HostContext pointer, separate from mutable emulation context.

Initialization validates header/length, enabled mapper, known submapper and
current bank-unit/RAM limits, then installs callbacks before mapper dispatch.
ROM CRC streams PRG then CHR through Host and reuses existing database overrides.
Effective mapper and region update instance metadata. Register pointer is seeded
after dispatch clears mapper table. Explicit owned-storage flag suppresses legacy
SRAM allocation; MMC3 lazy protection allocation selects pinned inline backing.
No sentinel pointers. ROM/SRAM direct pointers stay null in owned instance.

Pinned lifetime covers internal nametable/protection/register pointers and
callback data. `Pin<&mut Nes<_>>` serializes stepping and Host access; line/audio
slices expire before callbacks return. Host replacement preserves HostContext
address; Host implementation remains responsible for its own storage access.
Drop uses ordinary field destruction only: Host drops once, inline storage needs
no deallocation. Owned lifecycle never calls legacy unload/deinit functions.
Unsafe initializer consumes/drops Host on failure and leaves slot uninitialized.

Five focused tests pass debug/release: all seven enabled mapper constructors run
and drop with zero legacy malloc/free calls; MMC3 lazy protection uses inline
RAM; independent instances preserve RAM and partial frames; trainer bytes copy
exactly; insufficient RAM, unsupported mapper/submapper and disabled features
reject cleanly. Test Host includes 16 KiB inline RAM; complete host-sized wrapper
is 28,936 bytes. This is not target runtime accounting. Miri unavailable in
installed toolchain; no Miri claim. Full regression gates and runner migration
remain separate acceptance steps.

## S1g runner result

Selected-mapper host runner now uses owned lifecycle by default. Safe split
accessor borrows immutable core and mutable Host between steps for tracing.
Existing trace formatter receives explicit RAM; no context copies or fake SRAM
pointers. Extra host mappers retain legacy storage, with same execution code.
Direct198 outputs and all15 commercial trace/capture sets remain identical;
vector/replay/system gates pass. no_std/link proof still pending.

## S1h target proof

Actual Cortex-M33 no_std debug/release link succeeds with all seven mapper
features and computed ROM Host. VM symbol12,216 bytes; external cartridge RAM
16,384 bytes. Release text49,670 bytes, rodata3,078 bytes. Symbol scan finds no
allocator/std/soft-float routines. Bare-metal init excludes legacy allocation
and deinit registration; same bank/CPU/PPU/APU code remains. Repro command:
`python3 -B tools/emulators/nes-no-std-link.py`. Whole-firmware session/RAM and
stack comparisons remain E/D gates; standalone sizes do not establish those.

## Firmware placement constraint from pinned lifecycle

VM should live in shared session scratch, where address stays fixed even if
GamePlugin session value moves. Session stores pointer/handle; it must drop VM
in place before releasing shared scratch. Existing strip buffers receive output
through synchronous bounded callback target, cleared before any await/return.
No full NES image. Shared scratch holds hot code, pinned VM, cartridge RAM,
audio ring and cache; total reservation stays current SESSION_BYTES. Final E1
must measure available cache and compare runtime use with GBC, rather than
assuming ActiveGame's value storage supplies a pinning guarantee. This is
placement decision for actual self-references, not completed integration.
