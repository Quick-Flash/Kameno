<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES raw-pointer cleanup inventory

> Superseded 2026-10-28: active direction is
> [NES idiomatic Rust migration](nes-rust-refactor-plan.md). Zero raw pointers
> is no longer an acceptance requirement. Preserve this inventory as historical
> evidence; its checklist and continuation instructions are inactive. XIP and
> synchronous-packing performance remain unverified until matched measurements.

This inventory tracks migration toward zero raw pointers in `supren-nes`.
End state: no `*mut` or `*const` types, raw pointer operations, or pointer
casts in emulator source, including adapters, callbacks, tests, and host tools.
Imported C layout, aliasing, allocation, and pinning were audited as possible
pointer sources. Keep intentional layout attributes where required; remove raw
pointer types, operations, and casts while preserving emulator behavior.

## Roles and invariants

| Role | Main locations | Invariants / treatment |
| --- | --- | --- |
| In-place initialization and storage | `instance.rs`; host-only `nes_init`/`nes_deinit` in `nes.rs` | Storage uses `MaybeUninit` references and owned `Box` data on host. No raw allocation, initialization, or destruction pointers remain. |
| C-shaped core, unions, and fixed arrays | `nes.rs`; `nes_mapper/nes_mapper1.rs`; `registers.rs`; `nes_rom.rs`; `output.rs` | Removed both union overlays. Intentional `#[repr(C)]` declarations remain for core layout; they do not create raw pointers. Mapped banks use indices and owned arrays. |
| Mapper and output callback ABI | `nes_mapper.rs`, mapper modules, `output.rs`, callback fields in `nes.rs` | Callbacks receive direct references and borrowed slices; no erased raw context or raw-pointer callback arguments remain. |
| Local field access in APU/CPU/PPU helpers | `nes_apu.rs`, `nes_cpu.rs`, `nes_ppu.rs`, `nes.rs` | Helpers use references for core and local state. Unsafe functions remain at legacy call boundaries, but their parameters no longer include raw pointers. |
| Mapped memory | `nes_mapper/*.rs`, `nes_rom.rs`, `nes_ppu.rs`, `nes_reference.rs` | PRG/CHR mappings use offsets, enums, owned ROM/RAM arrays, and host storage methods; no pointer arithmetic remains. |
| Test harness / bus adapters | `cpu_test_bus.rs`, `mapper_tests.rs`, `bench.rs` | Test buses own state with `Rc<RefCell<_>>`; emulator initialization uses `MaybeUninit` references. |

## Hotness and safe first targets

The M33 workload attributes most work to background rendering, CPU bus/opcode
execution, host ROM callbacks, and APU stepping. `nes_apu_frame`, envelope and
counter helpers, expansion-audio sample helpers, CPU reads, PPU scanline
rendering, and mapper fetch hooks are hot or called from hot loops. Initialization,
teardown, ROM parsing, and reference-runner reporting are cold.

First safe candidates are leaf functions whose pointer names one struct and
which do not pass that pointer onward: APU pulse/noise/triangle envelope and
sweep helpers; APU read-only level helpers; VRC6 pulse volume; fixed-array
accessors after their index invariant is clear. Their input pointer must be
valid for the call; mutable references additionally require exclusive access
for the duration of the helper.

Do not mechanically convert `nes_apu_play`, `nes_apu_render_expansion`, DMC
advance/tick, or mapper bank-update functions. They pass core or state pointers
to other helpers, touch callback-visible state, or coordinate separately
allocated memory. First map each call's lifetime and aliasing. VRC7 sample
generation is now an exception: its state is borrowed mutably for one call,
each channel uses a bounded slot-pair slice, and its lookup tables are immutable.

## Progress

- [x] Inventory roles, representative modules, and pointer invariants.
- [x] APU leaf helpers and VRC7 sample/envelope helpers use references for
  local state. VRC7 slot pairs use bounded slices; its ROM and lookup tables
  are immutable statics. Expansion renderer now takes state and output slices.
  M33 instruction counts, digests, and `.nes_ramfunc` size match the previous
  run.
- [x] APU frame IRQ update now takes `&mut nes`; its IRQ-line updater is safe
  and also takes `&mut nes`. The callback-facing `nes_apu_frame` entry point
  still carries raw core pointer, so this removes raw-pointer access from the
  local IRQ leaf but does not remove that boundary.
- [x] Pulse duty lookup uses immutable table references and bounded slice
  indexing; removed raw table-pointer arithmetic from `nes_apu_play`.
- [x] `nes_apu_play` now takes `&mut nes`, uses channel references and safe
  sample-buffer slicing, and stores channel phases through field references.
  DMC advance and tick also take `&mut nes`; CPU DMA read now accepts a
  reference. CPU read inner and PRG prefetch refill helpers now borrow the
  core; callback and mapped-bank pointer boundaries remain.
- [x] Expansion audio renderers now take `&mut [u8]` for output and index the
  sample buffer through the slice. The renderer receives mapper audio mode and
  expansion state separately; chip render helpers no longer receive core
  pointers. The timing wrapper now takes `&mut nes`; its caller still crosses
  the legacy raw core boundary.
- [x] N163 channel update/advance and S5B volume-table/clock helpers now take
  references and use safe field access. The expansion dispatcher now takes
  `&mut nes_apu_exp_t`; remaining work is to remove raw pointer use in its
  outer timing wrapper and mapper callbacks.
- [x] VRC7 register-write handler now accepts only `&mut vrc7_t`; instrument,
  increment, and key-on helpers receive that reference. Outer APU expansion
  mapper callbacks still cross the legacy raw core boundary.
- [x] VRC6 pulse and saw register helpers now take `&mut nes_apu_exp_t` and
  update channel state through references. Expansion-write state dispatcher
  now takes mapper mode, `&mut nes_apu_exp_t`, and register values directly;
  mapper callers now pass scoped `&mut nes` references to the expansion
  adapter.
- [x] Expansion read state logic now takes mapper mode, `&mut nes_apu_exp_t`,
  and address. N163 auto-increment and MMC5 status reads use safe state access;
  mapper callers pass scoped `&mut nes` references to the expansion adapter.
- [x] Expansion audio initialization now takes `&mut nes` and resets typed
  state through `Default`; removed its raw memset pointers. Wide arrays use
  explicit zero-filled defaults compatible with this crate's Rust toolchain.
- [x] APU initialization now takes `&mut nes`; DMC period selection is safe
  reference-based logic with immutable lookup table. Initialization callers
  reborrow core at existing lifecycle boundaries.
- [x] CPU vector test bus no longer stores or dereferences a raw bus pointer.
  Thread-local ownership uses `Rc<RefCell<FlatBus>>`; `BusGuard` restores
  nested activation state. Core's own raw pointers are outside this harness
  conversion.
- [x] PPU name-table mirroring uses an immutable table and computes mapped
  page pointers from the four-page VRAM array without raw pointer offsets. The
  mirror index is checked; invalid modes leave the current mapping unchanged.
  Stored name-table pointers remain raw because they are part of the C-shaped
  core data model. The CHR-ROM classifier now takes a shared core reference;
  its only unsafe operation reads the union's fixed CHR bank-pointer array.
  PPU CHR and mirrored nametable byte access now projects non-null mapped
  pointers to exact 1 KiB array references; safety relies on each mapped bank
  covering a full page, with offsets masked to that page.
  PPU memory helpers snapshot core fields and release references before host
  CHR callbacks, then borrow mutably only to publish buffer/palette changes.
  Background/sprite rendering no longer caches a raw pointer-to-pointer to the
  fixed pattern-table array; it reads the mapped bank by a bounded slot before
  each mapper fetch callback, preserving old-bank fetch order for MMC2.
  Host CHR-row capture snapshots its bus and offset state through `&nes`, then
  releases that reference before calling the host vtable.
  PPU register reads and writes now use scoped core/PPU references for local
  register updates, ending those borrows before CHR-memory or mapper callbacks.
- [ ] Mapper callbacks: classify callback ABI, embedded registers, owned
  registers, and separately allocated RAM; convert only scoped local access.
  Mapper 96 is the first stateful mapper batch: its update helper now uses a
  scoped core reference and a shared reference to its separately allocated
  register block, and computes CHR page pointers with bounded wrapping offsets.
  Mapper 93's bus-conflict leaf now takes `&nes` and views its selected mapped
  PRG window as an exact 8 KiB array; the unsafe conversion relies on CPU write
  dispatch selecting only `$8000..=$ffff` and each bank pointer covering a
  full window. Mapper 97's mirroring lookup is now immutable, with a scoped
  core reference ending before the mirroring callback. Mapper 99 now accesses
  its separately allocated register state through scoped references and ends
  its mutable latch borrow before reapplying banks. Mappers 94 and 107 snapshot
  cartridge metadata through short-lived core references before invoking bank
  loaders; their callback registration and mapper 97's registration now use a
  single scoped `&mut nes` for the callback slots. Mapper 97 also snapshots its
  initial PRG bank through `&nes`. The mapper ABI callbacks and owned raw
  pointers remain.
- [ ] PPU/CPU and fixed-array/pointer arithmetic: bounds audit, then slices or
  array references where they preserve the same checks and layout. CPU joypad
  read/write helpers now use references (reads take `&mut nes` because the
  serial state advances), and DMA bus-read detection is a safe shared-reference
  leaf. Remaining CPU bank reads and DMA source/destination pointers are still
  raw mapped-memory boundaries. The ordinary PRG read path now uses scoped
  core references for fetch-line metadata and host bus snapshots, and reads an
  embedded bank through an exact 8 KiB reference. The PRG prefetch-miss path
  snapshots bus state through references, scopes mutable access to the fetch
  line around the host refill callback, and uses a fixed 8 KiB reference for
  the mapped-bank fallback. The built-in SRAM read now snapshots the bus
  table/state and callback through references, then views the non-null SRAM
  pointer as an exact 8 KiB array. The size invariant comes from cartridge
  loading and mapper SRAM allocation sites (`SRAM_SIZE == 0x2000`); host-owned
  memory accesses go through the bus table. The write path uses the same
  bounded array view after mapper callbacks have run, retaining callback
  ordering and dirty-state publication. CPU internal RAM reads/writes and the
  write-burst counter now use short-lived CPU references.
- [x] CPU read dispatch wrapper now takes `&mut nes`; opcode/address helpers
  reborrow their core at this API boundary. Those callers still have raw core
  signatures, and mapped PRG/SRAM pointers remain.
- [x] Mapper PRG-read callback now takes `&mut nes`; Mapper 235 implementation
  and CPU read dispatch use this reference signature. Its register and mapped
  bank pointers remain raw.
- [x] Mapper 235 registers now live in a typed `nes_mapper_t` field rather
  than a separately allocated `mapper_register` block. Init resets embedded
  state; teardown no longer frees that state. PRG mapped-bank pointer remains.
- [ ] Anonymous union cleanup: add typed accessors or names without changing
  `repr(C)` layout; audit all external/test accesses first.
- [ ] Initialization and host glue: retain raw pointers where partial init,
  pinning, callbacks, or drop ordering require them; simplify local accesses.
- [ ] Keep this inventory updated with remaining boundary-required cases and
  evidence from each validation batch.

## Validation record

Validation (2026-10-27): `cargo check -p supren-nes --lib` is warning free;
`cargo test -p supren-nes --lib` passes 69 tests (one ignored). The M33
synthetic benchmark remains BG 3,811,592, SPR 4,139,920, and APU 3,862,311
instructions/frame, with matching digests `14f877f2`, `c1c82a7c`, and
`78f35010` respectively. PPU register access kept all three counts/digests and
`.nes_ramfunc` at 36,510 bytes. Exact-page CHR access initially measured
36,514 bytes; after removing safe-index bounds checks from masked hot offsets,
the final PPU memory helper batch matches the original instruction counts and
digests with `.nes_ramfunc` at 36,522 bytes.
The pattern-bank slot accessor keeps the same counts, digests, and code size.
The host CHR-row reference conversion and CPU joypad/DMA predicate batch also
leave all three unchanged. The PRG prefetch-miss reference batch preserves the
same M33 counts and digests. The ordinary PRG read conversion also keeps those
counts/digests, with `.nes_ramfunc` increasing 8 bytes to 36,530 bytes.
Formatting ran before the checks. The SRAM read conversion passes the host
check and 69 tests; M33 reports BG 3,826,804, SPR 4,155,022, and APU 3,877,265
instructions/frame, retaining state digests `14f877f2`, `c1c82a7c`, and
`78f35010`, with `.nes_ramfunc` at 36,506 bytes. These instruction totals
differ from the prior batch, so treat them as the current measurement rather
than evidence of a speedup. Internal CPU RAM reference access leaves those
benchmark results and `.nes_ramfunc` size unchanged. `git diff --check` passes,
and all modified tracked files remain LF.

Validation (2026-10-27): `cargo check -p supren-nes --lib` passes after the
APU IRQ and expansion-output slice conversions. Expansion output no longer
uses raw buffer pointers; core and mapper state pointers remain.

Validation (2026-10-27): `cargo check -p supren-nes --tests` passes after
replacing the CPU vector harness's thread-local raw bus pointer with owned
`Rc<RefCell<FlatBus>>` state. `cpu_test_bus.rs` now has no raw-pointer syntax
or unsafe operations.

Validation (2026-10-27): `cargo check -p supren-nes --tests` passes after the
N163 and S5B reference conversion. Their local helper APIs contain no raw
pointer parameters.

Validation (2026-10-27): `cargo check -p supren-nes --tests` passes after
removing raw core/state pointers from the expansion renderer and MMC5/VRC7
render helpers. `mmc5_duty_table` is immutable static data.

Validation (2026-10-27): `cargo check -p supren-nes --tests` passes after
converting the expansion timing wrapper to `&mut nes`.

Validation (2026-10-27): `cargo check -p supren-nes --tests` passes after
replacing pulse-wave raw pointers with immutable table references.

Validation (2026-10-27): `cargo check -p supren-nes --tests` passes after the
APU playback and DMC-advance reference conversions.

Validation (2026-10-27): `cargo check -p supren-nes --tests` passes after
converting DMC tick and the CPU DMA read API to references. Raw CPU read
inner and prefetch refill helpers now use core references. Legacy read wrapper,
callbacks, and mapped-bank pointers remain.

Validation (2026-10-27): `cargo check -p supren-nes --tests` passes after
converting the CPU read wrapper to `&mut nes` and updating its opcode and
addressing call sites.

Validation (2026-10-27): default test-target check and all-feature check pass
after converting the mapper PRG-read callback signature.

Validation (2026-10-27): `cargo check -p supren-nes --all-features --tests`
passes after embedding Mapper 235 register state and removing its allocation,
cast, and deallocation path.

Validation (2026-10-27): all-feature test-target check passes after replacing
the VRC7 write handler's state pointer with a mutable reference.

Validation (2026-10-27): `cargo check -p supren-nes --all-features --tests`
passes after removing core pointer from the VRC7 write handler API.

Validation (2026-10-27): all-feature test-target check passes after converting
VRC6 pulse/saw write helpers to mutable references.

Validation (2026-10-27): all-feature test-target check passes after moving
VRC6/N163/S5B/VRC7/MMC5 write dispatch into a core-independent reference
helper and converting MMC5 square writes.

Validation (2026-10-27): all-feature test-target check passes after moving
N163/MMC5 expansion-read logic to the reference-based state helper.

Validation (2026-10-27): `cargo check -p supren-nes --all-features --tests`
passes after converting expansion read/write adapters to `&mut nes` and
updating mapper call sites.

Validation (2026-10-27): all-feature test-target check passes after converting
expansion audio initialization from raw memset pointers to typed defaults.

Validation (2026-10-27): all-feature test-target check passes after converting
APU initialization and DMC period lookup to references and immutable data.

Validation (2026-10-27): all-feature test-target check passes after converting
APU status-register reads to `&mut nes`; CPU read dispatch now passes its existing
mutable reference directly.

Validation (2026-10-27): all-feature test-target check passes after changing
audio callback data argument from `*mut ()` to `&mut ()`. Callback adapters
still cast opaque context at registration boundary.

Validation (2026-10-27): all-feature test-target check passes after making
Mapper 235 PRG read callback safe and bounding its mapped bank access to an
8 KiB window. Bank storage remains a raw pointer in core layout.

Mapper 235 read now uses checked slice indexing after the mapped-bank cast;
invalid or absent bank pointer yields open-bus byte `0xff` instead of unchecked
access.

Validation (2026-10-27): all-feature test-target check passes after making DMA
page source ranges checked. CPU RAM uses safe slicing; mapped PRG bank needs one
raw-pointer-to-array conversion, then safe range lookup.

Validation (2026-10-27): all-feature test-target check passes after changing
CPU write-bus handler to take `&mut nes`. Existing opcode callers still cross
the raw core boundary; mapper, PPU, and SRAM storage callbacks retain unsafe ABI.

Validation (2026-10-27): all-feature test-target check passes after changing
CPU word-read helper to accept `&mut nes`; interrupt/reset callers now reborrow
the existing core pointer explicitly.

Validation (2026-10-27): all-feature test-target check passes after converting
CPU addressing-mode helpers (immediate, relative, absolute, indexed, zero-page,
indirect) to `&mut nes`. Opcode dispatch still owns raw core boundary.

Validation (2026-10-27): all-feature test-target check passes after converting
CPU arithmetic, compare, load/store, and memory read/modify/write helpers to
`&mut nes`. Opcode dispatch still crosses raw core boundary.

Validation (2026-10-27): all-feature test-target check passes after converting
CPU initialization to `&mut nes`; ROM and host-instance setup now reborrow at
their existing raw allocation boundary.

Validation (2026-10-27): all-feature test-target check passes after making APU
IRQ query safe and changing CPU mapper-clock adapter to accept `&mut nes`.
Mapper callback ABI still receives raw core pointer at adapter boundary.

Validation (2026-10-27): all-feature test-target check passes after converting
CPU stack, branch, interrupt, return, and jump helpers to `&mut nes`. Opcode
dispatch reborrows at these helper calls.

Validation (2026-10-27): all-feature test-target check passes after converting
CPU ALU, BIT, load unofficial, and store unofficial handlers to `&mut nes`.
Opcode dispatch still owns raw core pointer.

Validation (2026-10-27): all-feature test-target check passes after converting
CPU NMI and reset helpers to `&mut nes`; direct callers reborrow at allocation
or dispatcher boundary.

Validation (2026-10-27): all-feature test-target check passes after removing
unused core pointer from CPU no-op instruction helper. CPU raw-core helper
parameters now remain only at opcode dispatcher and mapper IRQ callback.

Validation (2026-10-27): all-feature test-target check passes after changing
audio callback data argument from `*mut ()` to `&mut ()`. Callback adapters
still perform the context cast at registration boundary; output context and
other callback pointer fields remain.

Validation (2026-10-27): all-feature test-target check passes after converting
APU register writes to `&mut nes` and making length-counter data immutable.
APU frame tick also accepts `&mut nes`; its output and DMA callback chain still
requires unsafe boundaries.

Validation (2026-10-27): all-feature test-target check passes after making PAL
and NTSC timing setters safe `&mut nes` APIs. NES allocation initializer and
host setup reborrow at their raw allocation boundary.

Validation (2026-10-27): all-feature test-target check passes after changing
cartridge bus callback context parameters from `*mut ()` to `&mut ()`. The bus
registry still stores opaque raw context pointer; callback adapters cast that
borrow to host state.

Validation (2026-10-27): all-feature test-target check passes after changing
output line, line-job, frame, and audio callback context parameters to
`&mut ()`, and removing optional host line-buffer callback API. Core now renders
into its own draw buffer.

Validation (2026-10-27): all-feature test-target check passes after changing
`nes_opcode` entry to `&mut nes` and updating callers. Its implementation still
creates a local raw pointer for imported dispatch logic; next step is removing
that alias and resolving combined mutable borrows in operand dispatch.

Validation (2026-10-27): all-feature test-target check passes after changing
output frame callback core argument from `*mut nes` to `&mut nes`.

Validation (2026-10-27): all-feature test-target check passes after changing
palette-generation helper to accept `&mut nes`; its unsafe status remains for
union field access, but no raw core pointer remains in its API.

Validation (2026-10-27): all-feature test-target check passes after removing
unused raw `NULL` constant from CPU module.

Validation (2026-10-27): all-feature test-target check passes after removing
unreferenced raw `NULL` constants from core, ROM, and PPU modules. Mapper module
keeps its live allocator-failure sentinel.

Validation (2026-10-27): all-feature test-target check passes after removing ten
more unreferenced raw `NULL` declarations from mapper modules and reference
runner.


Validation (2026-10-27): all-feature test-target check and formatter pass after
removing 118 mapper-local `NULL` pointer aliases. Their assignments now construct
null pointers directly. This removes duplicated names, not raw pointer storage;
mapper callback signatures and mapper state still use raw pointers.


Validation (2026-10-27): all-feature test-target check passes after converting
`nes_mapper_ppu_tile_fetch` to a safe `&mut nes` API. Callers still reborrow the
legacy raw core pointer, and mapper callback invocation remains an unsafe
boundary; further renderer and callback migration remains required.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing `nes_cpu_irq` to a safe `&mut nes` API. Mapper callback implementations
still hold raw core pointers, so their calls perform the explicit reborrow at
that legacy boundary.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing CPU memory shift/logic helper `nes_rmw_shift_logic` to accept `&mut
nes`. Twenty opcode call sites now reborrow at the dispatcher boundary; helper
body no longer dereferences a raw core pointer.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper CPU-clock callback arguments from `*mut nes` to `&mut nes` in
callback storage and mapper implementations. This updates 30 mapper modules.
Callbacks remain `unsafe fn` because mapper state access still uses raw pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper write callback arguments from `*mut nes` to `&mut nes` across
163 mapper modules. Mapper 159 keeps a raw-pointer SRAM adapter because same
handler also serves a separate legacy SRAM callback. Mapper state and remaining
callback families still use raw pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper SRAM read/write callback arguments to `&mut nes` across 38 and
13 mapper modules respectively. CPU bus calls now pass borrowed core references.
Other mapper callbacks and mapper-owned allocations still retain raw pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper APU read/write callback arguments to `&mut nes` across 46 and
21 mapper modules respectively. CPU bus and instance test callbacks pass
references. Remaining callback families and mapper-owned state still use raw
pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper PPU, horizontal-sync, and vertical-sync callbacks to accept
`&mut nes` across 4, 45, and 1 mapper modules. Dispatchers reborrow core at the
remaining legacy raw-pointer rendering boundary. Other callback families and
mapper state still contain raw pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper IO-write callback to `&mut nes` in 1 mapper and render-screen
callback to `&mut nes` in 3 mappers. Mapper 96 null-core guard became unnecessary
with a reference parameter. Raw mapper-register pointers remain.


Validation (2026-10-27): all-feature test-target check and formatter pass after
converting PPU register and PPU memory read/write helpers to `&mut nes`, and
MMC1 WRAM-enabled query to `&mut nes`. CPU call paths no longer cast core
references for those APIs. PPU bank storage and mapper-address helper still use
raw pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
converting PPU mirror setup/init and MMC3 PPU-address hook to `&mut nes`.
Updated mapper mirror call sites across the emulator. Mapper 25 mirror selection
now uses a bounded table index instead of raw pointer arithmetic. PPU module no
longer takes raw core pointers; mapper4 mapper-register state remains raw.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper state-reapply callback arguments to `&mut nes` across 50 mapper
registrations (21 implementations). Mapper reapply test callers now reborrow the
core. Mapper init/deinit callbacks and state allocations remain raw-pointer
boundaries.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper init and deinit callback arguments to `&mut nes` across 195 and
132 mapper registrations. ROM load, unload, and pinned-instance drop now invoke
these callbacks with mutable references. Mapper implementation helpers and owned
mapper state still contain raw pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
converting mapper 10 PRG-bank update helper to accept `&mut nes`. Callback
implementations now pass borrowed core reference into this helper; its PRG ROM
loader calls still cross legacy raw-pointer APIs.


Validation (2026-10-27): all-feature test-target check and formatter pass after
converting six PRG/CHR bank-loading helpers to mutable-reference parameters.
Their reference argument follows bank indices so call arguments can read mapper
register state before borrowing core mutably. Mapper modules now call these
loaders without passing raw core pointers. ROM-bank storage still uses raw byte
pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper-state allocation helper to accept `&mut nes`; removed its null
check because reference guarantees a valid core. Mapper 13 raw init reborrows at
legacy public-init boundary. Allocator still returns raw storage pointer, and
mapper_register field still owns no typed state.


Validation (2026-10-27): all-feature test-target check and formatter pass after
changing mapper loader and all 195 public mapper initializer entrypoints to
accept `&mut nes`. ROM loader and instance initialization now pass borrowed core
references. Their internals and mapper-register storage still use raw pointers.


Validation (2026-10-27): all-feature test-target check and formatter pass after
moving Mapper 10's six-byte register state into typed `nes_mapper_t` storage.
Mapper 10 no longer allocates, frees, or casts `mapper_register`; its SRAM
allocation remains legacy raw storage. Core size grows by six bytes when
`mapper-all` is enabled.


Validation (2026-10-27): all-feature test-target check and formatter pass after
moving Mapper 9 register state into typed core storage, removing its allocation,
free callback, mapper-register cast, and pinned-instance storage pointer. Updated
MMC2 render test to seed typed state. Mapper 9 module now contains no raw pointer
syntax. Core storage grows by seven bytes when mapper 9 support is enabled.


Validation (2026-10-27): all-feature test-target check and formatter pass after
moving Mapper 1 state into typed `nes_mapper_t` storage. Removed Mapper 1
register allocation and casts, and removed its duplicate slot from pinned
`MapperStorage`. Mapper 1 module no longer refers to `mapper_register`; legacy
SRAM remains raw storage. Core state grows by the MMC1 register size when
mapper 1 is enabled.

Validation (2026-10-27): all-feature test-target check and formatter pass after
moving Mapper 4 state into typed `nes_mapper_t` storage and removing its
`MapperStorage` slot and mapper-register casts. Updated protection-RAM and IRQ
tests to access embedded state. Mapper 4 mapper-register allocation is gone;
SRAM and protection RAM still use raw pointers.

Mapper 104 and 111 register structs now live inline in `nes_mapper_t`; their
allocator calls, mapper-register casts, and deinit frees are removed. Both
mapper modules now use typed state references. Other raw pointers in shared
ROM/RAM/bank storage and legacy mappers remain.

Mapper 132 and 133 register structs now also live inline. Removed their
mapper-register allocations, casts, and deinit frees; Mapper 132 TXC helper
now takes a typed mutable state reference. All-feature test-target check and
formatter pass. Raw pointers remain throughout shared bus and cartridge
storage, so this is partial progress toward full pointer removal.

Mapper 149's one-byte CHR register now lives inline as well. Its mapper module
has no raw-pointer syntax or `mapper_register` references. Five mapper modules
now avoid allocated register pointers; the broader emulator still contains
many raw pointers in core memory and bank representations.

ROM utility APIs now use slices for CRC input and a borrowed core for ROM DB
application and header-timing updates. CRC update helper itself is safe and
pointer-free. The legacy ROM loader still constructs slices from raw ROM
storage, and loader/core state still contains raw pointers.

The mapper-side ROM DB lookup now also takes `&mut nes`; raw ROM slices are
formed only at that legacy-storage boundary. All-feature test-target check and
formatter pass after ROM utility changes.

Mapper 136's register state now lives inline; allocation, free, and casts are
removed, and its module has no raw-pointer syntax. ROM mirror override now
takes `&mut nes`. Latest all-feature test-target check and formatter pass.

Mapper 143 and 147 register state now also live inline; removed mapper-register
allocations, frees, and casts. These modules and Mapper 136 contain no raw
pointer syntax. All-feature check and formatter pass after this batch.

Mapper 138 and 154 state now live inline too. Removed their register alloc,
free, and cast paths; both mapper modules contain no raw-pointer syntax.
All-feature check and formatter pass after this batch.

Mapper 151 state now lives inline; its register allocator, deinit free, and
typed raw casts are gone. Mapper 151 module also contains no raw-pointer
syntax. All-feature check and formatter pass; remaining pointers continue to
cluster in shared ROM/RAM/bank storage and legacy mapper modules.

Mapper 153 register state now lives inline, removing its register allocation,
deinit free, casts, and nullable-state branches. Mapper 153 still allocates
SRAM through legacy raw storage. All-feature check and formatter pass.

Mapper 150's register bank now lives inline; allocator and mapper-register
casts are removed. Its custom nametable mirroring still uses raw PPU pointers.
All-feature test-target check and formatter pass.

Mapper 155 MMC1-style shift and bank registers now live inline. Removed its
mapper-register allocation, deinit free, and raw casts. Module has no raw
pointer syntax. All-feature check and formatter pass.

CPU PRG bank slots now use `PrgBank` (`Rom(offset)`, `Mapper31(slot)`, or
`Unmapped`) instead of `*mut u8`. Mapper 31's 32 KiB buffer and register state
now live inline; it maps slots by index. CPU reads, DMA, and bus-conflict
mappers use shared bank-slice/byte accessors. Default and all-feature
test-target checks plus formatter pass. ROM backing still uses raw pointers.

Mapper 139's eight bank registers and counts now live inline. Removed its
mapper-register allocation/free/casts; module has no raw pointer syntax.
All-feature check and formatter pass.

Mapper 158 MMC3-style bank and IRQ state now lives inline. Removed its
mapper-register allocation/free/casts; module has no raw-pointer syntax.
Default and all-feature test-target checks plus formatter pass.

Mapper 137 bank registers and selection state now live inline. Removed
mapper-register allocation/free/casts; module has no raw-pointer syntax.
All-feature check and formatter pass.

Mapper 141's register bank and PRG/CHR counts now live inline. Removed its
mapper-register allocation/free/casts. All-feature check and formatter pass.

Mapper 142 register, IRQ, and 8 KiB SRAM state now live inline. Removed its
mapper-register and SRAM allocations, frees, and casts. Module still reads
PRG ROM through legacy raw backing pointer. All-feature check and formatter
pass.
Mapper 246 no longer retries SRAM allocation: `nes_load_rom` owns that
allocation and zeroing before mapper initialization. Mapper 246 source now has
no raw-pointer syntax. Current scan: 865 pointer-syntax lines across 213
existing NES Rust source files. Formatter and all-feature `cargo check` pass.
Mapper 207 bank and RAM-protection registers now live inline in
`nes_mapper_t`; removed mapper-register allocation and redundant SRAM retry.
Its custom nametable mapping still uses raw PPU pointers. Current scan: 656
lines with `*mut` or `*const` across 213 existing NES Rust source files.
Formatter and all-feature `cargo check` pass.
Mapper 119 bank, IRQ, and 8 KiB CHR RAM state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. One PPU CHR-RAM bank pointer expression remains. Current scan: 648
lines with `*mut` or `*const` across 213 existing NES Rust source files.
Formatter and all-feature `cargo check` pass.
Mapper 191 bank, mirroring, IRQ, and 2 KiB CHR RAM state now live inline in
`nes_mapper_t`; removed heap register allocation, memset, deinit free, and
casts. Its PPU CHR RAM bank mappings still use raw pointers. Current scan: 674
lines with `*mut` or `*const` across 213 existing NES Rust source files.
Formatter and all-feature `cargo check` pass.
Mapper 178 registers and 32 KiB WRAM now live inline in `nes_mapper_t`;
SRAM handlers use masked array indices. Removed both heap allocations,
memset, deinit free, and raw casts. Mapper 178 source is pointer-free.
Current scan: 705 lines with `*mut` or `*const` across 213 existing NES Rust
source files. Formatter and all-feature `cargo check` pass.
Mapper 18 PRG/CHR banks and IRQ registers now live inline in `nes_mapper_t`;
removed register allocation, memset, deinit free, casts, and redundant SRAM
retry. Mapper 18 source is pointer-free. Current scan: 693 lines with `*mut`
or `*const` across 213 existing NES Rust source files. Formatter and
all-feature `cargo check` pass.
Mapper 187 bank, expansion, mirroring, and IRQ state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Bank helpers take scalar bank counts and mode. Mapper 187 source is
pointer-free. Current scan: 680 lines with `*mut` or `*const` across 213
existing NES Rust source files. Formatter and all-feature `cargo check` pass.
Mapper 189 bank, expansion, mirroring, and IRQ state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Mapper 189 source is pointer-free. Current scan: 718 lines with `*mut`
or `*const` across 213 existing NES Rust source files. Formatter and
all-feature `cargo check` pass.
Mapper 114 bank, mirroring, EX, and IRQ state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. CHR helper now accepts a bank count instead of raw state pointer.
Mapper 114 source is pointer-free. Current scan: 799 lines with `*mut` or
`*const` across 213 existing NES Rust source files. Formatter and all-feature
`cargo check` pass.
Mapper 17 PRG/CHR banks, mirroring, IRQ, and shadow registers now live inline
in `nes_mapper_t`; removed register allocation, memset, deinit free, casts,
and redundant SRAM retry. Mapper 17 source is pointer-free. Current scan: 739
lines with `*mut` or `*const` across 213 existing NES Rust source files.
Formatter and all-feature `cargo check` pass.
Mapper 16 bank, EEPROM, mirroring, and IRQ state now live inline in
`nes_mapper_t`; removed register allocation, memset, deinit free, and casts.
EEPROM array initializes directly to erased `0xff` bytes. Mapper 16 source is
pointer-free. Current scan: 726 lines with `*mut` or `*const` across 213
existing NES Rust source files. Formatter and all-feature `cargo check` pass.
Mapper 159 bank, EEPROM, and IRQ state now live inline in `nes_mapper_t`;
removed mapper-register allocation, memset, deinit free, and casts. EEPROM
helpers now borrow register state. Mapper 159 source is pointer-free. Current
scan: 760 lines with `*mut` or `*const` across 213 existing NES Rust source
files. Formatter and all-feature `cargo check` pass.
Mapper 163 register state now lives inline in `nes_mapper_t`; removed mapper
register allocation and free. Remaining pointer syntax in that mapper handles
direct CHR ROM page mappings. Current scan: 752 lines with `*mut` or `*const`
across 213 existing NES Rust source files. Formatter and all-feature
`cargo check` pass.
Mapper 121 bank, expansion/protection, mirroring, and IRQ state now live
inline in `nes_mapper_t`; removed mapper-register allocation, memset, deinit
free, and casts. Sync helper borrows register state directly. Mapper 121
source is pointer-free. Current scan: 770 lines with `*mut` or `*const` across
213 existing NES Rust source files. Formatter and all-feature `cargo check`
pass.
Mapper 144 register now lives inline in `nes_mapper_t`; removed heap register
allocation, null checks, deinit free, and casts. Removed redundant SRAM retry
because `nes_load_rom` allocates and zeroes SRAM before mapper init. Mapper
144 source is pointer-free. Current scan: 779 lines with `*mut` or `*const`
across 213 existing NES Rust source files. Formatter and all-feature
`cargo check` pass.
Mapper 115 bank, protection, mirroring, extension, and IRQ state now live
inline in `nes_mapper_t`; removed mapper-register allocation, memset, deinit
free, and casts. CHR loader takes bank count instead of state pointer.
Mapper 115 source is pointer-free. Current scan: 788 lines with `*mut` or
`*const` across 213 existing NES Rust source files. Formatter and all-feature
`cargo check` pass.

Mapper 12 bank and IRQ registers now live inline in `nes_mapper_t`. Removed
its mapper-register allocation, free, and casts. Module contains no raw-pointer
syntax. All-feature test-target check and formatter pass.

Mapper 117 PRG/CHR bank and IRQ registers now live inline in `nes_mapper_t`.
Removed its mapper-register allocation, free, and casts. Module contains no
raw-pointer syntax. All-feature test-target check and formatter pass.

Mapper 112 register-select, PRG, and CHR bank state now lives inline in
`nes_mapper_t`. Removed mapper-register allocation, free, and casts. Module
contains no raw-pointer syntax. All-feature test-target check and formatter
pass.

Mapper 80 CHR/PRG bank and mirroring registers now live inline in
`nes_mapper_t`. Removed mapper-register allocation, free, and casts. Module
contains no raw-pointer syntax. All-feature test-target check and formatter
pass.

Mapper 116 bank, mirroring, MMC1, and IRQ registers now live inline in
`nes_mapper_t`. Removed mapper-register allocation, free, and casts; bank
update helper now accepts `&mut nes`. Module contains no raw-pointer syntax.
All-feature test-target check and formatter pass.

Mapper 162 register bank now lives inline in `nes_mapper_t`; mapper-register
allocation, free, and casts are removed. Its legacy SRAM allocation still
uses raw pointers. All-feature test-target check and formatter pass.

Mapper 72 PRG/CHR bank registers now live inline in `nes_mapper_t`. Removed
mapper-register allocation, free, and casts; module contains no raw-pointer
syntax. All-feature test-target check and formatter pass.

Mapper 171's two CHR bank registers now live inline in `nes_mapper_t`.
Removed mapper-register allocation and casts; bank apply helper uses `&mut
nes`. Module contains no raw-pointer syntax. All-feature check and formatter
pass.

Mapper 232 outer/inner PRG bank registers now live inline in `nes_mapper_t`.
Removed mapper-register allocation, free, and casts; bank update helper takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 244 PRG/CHR selections now live inline in `nes_mapper_t`. Replaced
mutable global permutation tables with immutable constants; removed
mapper-register allocation and pointer casts. Module contains no raw-pointer
syntax. All-feature check and formatter pass.

Mapper 36 bank register and PRG/CHR bank counts now live inline in
`nes_mapper_t`. Removed mapper-register allocation, free, and casts; bank
updater takes `&mut nes`. Module contains no raw-pointer syntax. All-feature
check and formatter pass.

Mapper 46 outer/inner PRG and CHR bank registers now live inline in
`nes_mapper_t`. Removed mapper-register allocation, free, and casts; bank
updater takes `&mut nes`. Module contains no raw-pointer syntax. All-feature
check and formatter pass.

Mapper 50 PRG bank register and bank count now live inline in `nes_mapper_t`.
Removed mapper-register allocation, free, and casts; bank updater takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 243 PRG/CHR bank register and counts now live inline in `nes_mapper_t`.
Removed mapper-register allocation, free, and casts; bank updater takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 247 PRG/CHR bank register and counts now live inline in `nes_mapper_t`.
Removed mapper-register allocation, free, and casts; bank updater takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 172 four registers, register selector, and bank counts now live inline
in `nes_mapper_t`. Removed mapper-register allocation, free, and casts; bank
updater takes `&mut nes`. Module contains no raw-pointer syntax. All-feature
check and formatter pass.

Mapper 70 mirroring-control state now lives inline in `nes_mapper_t`. Removed
mapper-register allocation, free, and casts; mirroring helper borrows `&nes`.
Module contains no raw-pointer syntax. All-feature check and formatter pass.

Mapper 173 four registers, selector, and PRG/CHR counts now live inline in
`nes_mapper_t`. Removed mapper-register allocation, free, and casts; bank
updater takes `&mut nes`. Module contains no raw-pointer syntax. All-feature
check and formatter pass.

Mapper 41 outer/inner CHR registers and PRG/CHR counts now live inline in
`nes_mapper_t`. Removed mapper-register allocation, free, and casts; bank
updater takes `&mut nes`. Module contains no raw-pointer syntax. All-feature
check and formatter pass.

Mapper 231's last write address now lives inline in `nes_mapper_t`. Removed
mapper-register allocation, free, null checks, and casts; bank updater takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 242's PRG page now lives inline in `nes_mapper_t`. Removed
mapper-register allocation, free, null checks, and casts; bank updater takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 164 PRG bank register now lives inline in `nes_mapper_t`; mapper
register allocation, free, and casts are removed. Legacy SRAM allocation still
uses raw pointers. All-feature check and formatter pass.

Mapper 230's Contra mode register now lives inline in `nes_mapper_t`. Removed
mapper-register allocation, free, null checks, and casts. All-feature check
and formatter pass.

Mapper 229's last write address now lives inline in `nes_mapper_t`. Removed
mapper-register allocation, free, null checks, and casts; update helper takes
`&mut nes`. All-feature check and formatter pass.

Mapper 62 bank/mode registers now live inline in `nes_mapper_t`. Removed
mapper-register allocation, free, null checks, and casts; sync helper takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 166 four PRG registers, accumulator, selector, and bank counts now live
inline in `nes_mapper_t`. Removed mapper-register allocation, free, and casts.
Module contains no raw-pointer syntax. All-feature check and formatter pass.

Mapper 40 PRG bank and IRQ state now live inline in `nes_mapper_t`. Removed
mapper-register allocation, free, and casts; bank updater takes `&mut nes`.
Module contains no raw-pointer syntax. All-feature check and formatter pass.

Mapper 76 register selector and PRG/CHR bank registers now live inline in
`nes_mapper_t`. Removed mapper-register allocation, free, and casts; 2 KiB CHR
loader takes `&mut nes`. Module contains no raw-pointer syntax. All-feature
check and formatter pass.

Mapper 42 PRG/CHR bank and IRQ state now live inline in `nes_mapper_t`.
Removed mapper-register allocation, free, and casts; bank updater takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 167's four PRG registers, accumulator, and bank counts now live inline
in `nes_mapper_t`; mapper-register allocation, free, and casts are removed.
Its legacy SRAM allocation still uses raw pointers. All-feature check and
formatter pass.

Mapper 226's two bank registers now live inline in `nes_mapper_t`. Removed
mapper-register allocation, free, and casts; PRG page calculation now takes
the copied register value. Module contains no raw-pointer syntax. All-feature
check and formatter pass.

Mapper 13 CHR bank selection now lives inline in `nes_mapper_t`; removed its
mapper-register allocation and casts. Mapper 13 still uses raw pointers for
its separately allocated CHR RAM. All-feature check and formatter pass.

Mapper 57's two bank registers now live inline in `nes_mapper_t`. Removed
mapper-register allocation, free, null checks, and casts; update helper takes
`&mut nes`. Module contains no raw-pointer syntax. All-feature check and
formatter pass.

Mapper 99 latch and bank counts now live inline in `nes_mapper_t`; removed
mapper-register allocation, deinit free, and casts. Removed its redundant SRAM
allocation: `nes_load_rom` allocates and zeroes SRAM before mapper init, and
returns an error if allocation fails. The shared SRAM field still uses raw
pointers. Mapper 58's bank-apply helper now takes `&mut nes`, removing its
last raw-pointer line. Current scan: 1,004 source lines in 213 Rust files
match `*mut` or `*const`; this counts matching lines, not distinct pointer
fields. Mapper 79's write helper now takes `&mut nes`, removing its last raw
pointer line. Mapper 78's CRC predicate now takes `&nes`, removing its final
raw-pointer line. Mapper 227's bank-apply helper now takes `&mut nes`, removing
its last raw-pointer line. Current scan: 1,001 matching lines across 213 Rust
files. Mapper 33's single-byte control state now lives inline in
`nes_mapper_t`; removed register allocation, deinit free, null check, and cast.
Current scan: 1,000 matching lines across 213 Rust files. Mapper 164 and 167
no longer retry SRAM allocations during mapper init; `nes_load_rom` already
allocates and zeroes SRAM before mapper init. Current scan: 996 matching lines
across 213 Rust files. Mapper 235's sync helper now takes `&mut nes` instead
of a raw core pointer. Current scan: 995 matching lines across 213 Rust files.
Formatter and `cargo check -p supren-nes --all-features --tests` pass.
Mapper 206 registers now live inline in `nes_mapper_t`; removed heap
allocation, memset, deinit free, and raw casts. Its 2 KiB CHR helper now takes
`&mut nes`. Current scan: 978 matching lines across 213 Rust files. Formatter
and all-feature `cargo check` pass.
Mapper 65 register state now lives inline in `nes_mapper_t`; removed heap
register allocation, memset, deinit free, and mapper-register casts. Current
scan: 982 matching `*mut` / `*const` lines across 213 Rust files. Formatter
and all-feature `cargo check` pass.
Mapper 153, 162, and 10 no longer retry SRAM allocation during mapper init;
ROM loading creates and clears shared SRAM before mapper initialization.
Current scan: 989 matching `*mut` / `*const` lines across 213 Rust files.
Mapper 15's bank helper now takes `&mut nes`; removed its redundant SRAM
allocation retry. Current scan: 986 matching lines across 213 Rust files.
Formatter and `cargo check -p supren-nes --all-features --tests` pass.
Mapper 67 IRQ state now lives inline in `nes_mapper_t`; removed mapper-register
allocation, memset, free, and casts. CHR pair loader now takes `&mut nes`.
Current scan: 973 matching pointer-syntax lines across 213 Rust files.
Formatter and all-feature `cargo check` pass.
Mapper 215 bank, outer-bank, mirroring, and IRQ state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Mapper 215 source is pointer-free. Current scan: 823 lines with
`*mut` or `*const` across 213 existing NES Rust source files. Formatter and
all-feature `cargo check` pass.
Mapper 150 now uses existing `NES_MIRROR_MAPPER` mapping ([0, 0, 0, 1]) via
`nes_ppu_screen_mirrors`; removed eight raw VRAM pointer expressions while
preserving its custom mirroring. Current scan: 815 lines with `*mut` or
`*const` across 213 existing NES Rust source files. Formatter and all-feature
`cargo check` pass.
Mapper 105 shift, bank, and IRQ registers now live inline in `nes_mapper_t`;
removed mapper-register allocation and casts. Its separate SRAM ownership
path remains. Current scan: 809 lines with `*mut` or `*const` across 213
existing NES Rust source files. Formatter and all-feature `cargo check` pass.
Mapper 246 PRG/CHR registers now live inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Scan: 867 lines
with `*mut` or `*const` across 213 existing NES Rust source files. These are
existing files, not newly added files. Formatter and all-feature `cargo check`
pass.
Mapper 82 CHR bank and RAM permission state now live inline in `nes_mapper_t`;
removed register allocation, memset, free, null test, and casts. CHR update
helper takes `&mut nes`. Current scan: 947 pointer-syntax lines across 213
existing NES Rust source files. Formatter and all-feature `cargo check` pass.
Mapper 4 no longer retries shared SRAM allocation in mapper init; ROM load
already allocates and clears SRAM before mapper setup. Current scan: 963
matching `*mut` / `*const` lines across 213 Rust files. Formatter and
all-feature `cargo check` pass.
Mapper 75 PRG/CHR registers now live inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Also removed its
redundant SRAM allocation retry; `nes_load_rom` allocates and zeroes SRAM
before mapper initialization. Mapper 75 source is pointer-free. Current scan:
830 lines with `*mut` or `*const` across 213 existing NES Rust source files.
Formatter and all-feature `cargo check` pass.
Mapper 51 bank, mode, and window-page state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, and register
casts. Mapper 51 no longer has `*mut`/`*const` type syntax. Current scan: 837
lines with those type spellings across 213 existing NES Rust source files.
Formatter and all-feature `cargo check` pass.
Mapper 205 bank, outer-bank, mirroring, lock, and IRQ state now live inline
in `nes_mapper_t`; removed mapper-register allocation, memset, deinit free,
and casts. Mapper 205 source is pointer-free. Current scan: 844 lines with
`*mut` or `*const` across 213 existing NES Rust source files. Formatter and
all-feature `cargo check` pass.
Mapper 49 bank, outer-bank, mirroring, and IRQ state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Mapper 49 source is pointer-free. Current scan: 851 lines with `*mut`
or `*const` across 213 existing NES Rust source files. Formatter and all-feature
`cargo check` pass.
Mapper 37 bank, IRQ, outer-bank, and WRAM enable state now lives inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Current scan: 879 pointer-syntax lines across 213 existing NES Rust
source files. Formatter and all-feature `cargo check` pass.
Mapper 1 no longer allocates SRAM during init or frees it in mapper deinit;
ROM load/unload already owns both operations. Removed 3 mapper-local pointer
lines and duplicate ownership path. Current scan: 965 matching lines across
213 Rust files. Formatter and all-feature `cargo check` pass.
Mapper 28 register state now lives inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Bank updater takes
`&mut nes`. Current scan: 952 pointer-syntax lines across 213 existing Rust
source files under `supren-nes/src`. Formatter and all-feature `cargo check`
pass.
Mapper 210 PRG/CHR bank state now lives inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Bank update helper
now takes `&mut nes`. Current scan: 958 matching pointer-syntax lines across
213 Rust files. Formatter and all-feature `cargo check` pass.
Mapper 88's selector, CHR registers, and PRG registers now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Current scan: 968 matching pointer-syntax lines across 213 Rust files.
Formatter and all-feature `cargo check` pass.
Mapper 118 bank and IRQ state now lives inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Current scan:
941 pointer-syntax lines across 213 existing Rust source files. Formatter and
all-feature `cargo check` pass.
Mapper 252 PRG/CHR bank and IRQ registers now live inline in `nes_mapper_t`;
removed mapper-register allocation, memset, deinit free, and casts. Current
scan: 935 pointer-syntax lines across 213 existing Rust source files.
Formatter and all-feature `cargo check` pass.
Mapper 196 bank and IRQ state now lives inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Current scan: 929
pointer-syntax lines across 213 existing NES Rust source files. Formatter and
all-feature `cargo check` pass.
Mapper 255 bank, mode, mirroring, and extra RAM state now lives inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, null
checks, and casts. Current scan: 872 pointer-syntax lines across 213 existing
NES Rust source files. Formatter and all-feature `cargo check` pass.
Mapper 52 bank, mirroring, outer-bank, and IRQ state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Current scan: 858 lines with `*mut` or `*const` across 213 existing
NES Rust source files. Mapper 52 source is pointer-free. Formatter and
all-feature `cargo check` pass.
Mapper 44 bank, outer bank, mirroring, and IRQ state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Current scan: 886 pointer-syntax lines across 213 existing NES Rust
source files. Formatter and all-feature `cargo check` pass.
Mapper 250 bank and IRQ state now lives inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Current scan: 892
pointer-syntax lines across 213 existing NES Rust source files. Formatter and
all-feature `cargo check` pass.
Mapper 194 bank and IRQ state now lives inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Current scan: 898
pointer-syntax lines across 213 existing NES Rust source files. Formatter and
all-feature `cargo check` pass.
Mapper 251 bank, outer bank, mirroring, and IRQ state now lives inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, and
casts. Current scan: 904 pointer-syntax lines across 213 existing NES Rust
source files. Formatter and all-feature `cargo check` pass.
Mapper 48 PRG/CHR banks and IRQ state now live inline in `nes_mapper_t`;
removed register allocation, memset, deinit free, and casts. Current scan:
911 pointer-syntax lines across 213 existing NES Rust source files. Formatter
and all-feature `cargo check` pass.
Mapper 249 bank, EX register, mirroring, and IRQ state now live inline in
`nes_mapper_t`; removed mapper-register allocation, memset, deinit free, null
check, and casts. Current scan: 917 pointer-syntax lines across 213 existing
NES Rust source files. Formatter and all-feature `cargo check` pass.
Mapper 197 bank and IRQ state now lives inline in `nes_mapper_t`; removed
mapper-register allocation, memset, deinit free, and casts. Current scan: 923
pointer-syntax lines across 213 existing NES Rust source files. Formatter and
all-feature `cargo check` pass.

Mapper 208 bank, protection, and IRQ registers now live inline in `nes_mapper_t`; removed heap register allocation and deinit free. Current scan: 636 lines containing `*mut` or `*const` across 213 existing NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 13 CHR RAM now lives in inline mapper state; removed heap allocation, pointer ownership in `mapper_data`, and mapper deinit free. Current scan: 630 lines containing `*mut` or `*const` across 213 existing NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 13 mapping helpers now take safe `&mut nes` references; raw context pointers removed from those helper signatures. Mapper CHR page installation still uses pointers pending PPU bank-index migration. Current scan: 628 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Goal scope corrected: zero raw pointer types and operations across complete emulator source, including C-compatible layout, callbacks, tests, and host runner. Current measured baseline: 628 lines containing `*mut` or `*const` across 213 Rust source files. Existing earlier scan counts are historical snapshots with different intermediate trees; use fresh scans for comparisons.

Mapper 96 registers and 32 KiB CHR RAM now live inline in `nes_mapper_t`; removed two heap allocations, register casts, and deinit frees. Mapper bank mapping still writes PPU raw bank pointers and remains debt. Current scan: 618 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 91 PRG/CHR registers and IRQ state now live inline in `nes_mapper_t`; removed mapper register allocation, zeroing, casts, and deinit free. Mapper 91 source has no `*mut` or `*const` syntax. Current workspace scan: 610 pointer-syntax lines across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 73 IRQ registers now live inline in `nes_mapper_t`; removed mapper register allocation, memset, casts, and deinit free. SRAM ownership remains in the core ROM state. Current scan: 603 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 83 PRG/CHR and IRQ registers now live inline in `nes_mapper_t`; removed mapper register allocation, casts, zeroing, and deinit free. Existing SRAM allocation remains separate. Current scan: 592 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 95 bank and mirroring registers now live inline in `nes_mapper_t`; removed mapper register allocation, memset, casts, and deinit free. Nametable aliasing still uses raw pointers and remains debt. Current scan: 583 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 85 PRG/CHR, mirroring, and IRQ registers now live inline in `nes_mapper_t`; removed mapper-register allocation, casts, and deinit free. SRAM allocation and VRC7 mirror table remain. Mapper 85 has no raw-pointer syntax. Current scan: 572 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 90 PRG/CHR, IRQ, multiplier, and register state now lives inline in `nes_mapper_t`; removed mapper-register allocation, memset, casts, and deinit free. Mapper 90 source contains no raw-pointer syntax. Current scan: 548 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 192 bank, protection, IRQ, and 4 KiB CHR RAM state now lives inline in `nes_mapper_t`; removed mapper-register allocation, memset, casts, and deinit free. Legacy SRAM allocation remains. Current scan: 539 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 74 bank, protection, IRQ, and 2 KiB CHR RAM state now lives inline in `nes_mapper_t`; removed mapper-register allocation, casts, memset, and deinit free. Legacy SRAM and PPU page pointers remain. Current scan: 530 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 77 latch and 6 KiB CHR RAM now live inline in `nes_mapper_t`; removed mapper-register allocation, memset, casts, and deinit free. CHR page installation still uses raw pointers. Current scan: 524 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 64 bank registers and IRQ timing state now live inline in `nes_mapper_t`; removed mapper-register allocation, memset, casts, and deinit free. Mapper 64 source contains no raw-pointer syntax. Current scan: 514 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 47 bank, WRAM control, and IRQ state now live inline in `nes_mapper_t`; removed mapper-register allocation, casts, memset, and deinit free. Mapper 47 source contains no raw-pointer syntax. Current scan: 506 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 254 bank, IRQ, security, and 8 KiB CHR RAM state now live inline in `nes_mapper_t`; removed mapper-register allocation, casts, memset, and deinit free. Pattern-table mapping still uses raw pointers. Current scan: 499 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 195 bank, protection, IRQ, and 4 KiB CHR RAM state now live inline in `nes_mapper_t`; removed mapper-register allocation, casts, zeroing, and deinit free. Pattern-table mapping still uses raw pointers. Current scan: 490 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 69 PRG/CHR and IRQ state now lives inline in `nes_mapper_t`; removed mapper-register allocation, casts, memset, and deinit free. Legacy SRAM allocation remains. Current scan: 482 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 30 bank registers and 32 KiB CHR RAM now live inline in `nes_mapper_t`; removed both heap allocations, `mapper_data` alias ownership, and mapper deinit frees. PPU pattern tables still hold pointers into CHR RAM. Current scan: 470 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 22 PRG/CHR and mirroring registers now live inline in `nes_mapper_t`; removed mapper-register allocation, pointer casts, and deinit free. Mapper 22 source contains no raw-pointer syntax. Current scan: 462 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 168 IRQ registers and 64 KiB CHR RAM now live inline in `nes_mapper_t`; removed heap allocations, register casts, memset, and deinit frees. Battery and PPU APIs still retain raw pointers into inline CHR RAM. Current scan: 444 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 165 IRQ/bank registers and 4 KiB CHR RAM now live inline in `nes_mapper_t`; removed register allocation, register casts, zeroing, and deinit free. SRAM allocation and PPU page pointers remain; mapper helper context still has raw pointers. Current scan: 433 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 165 helpers now borrow `&mut nes` and access inline mapper state directly; removed context pointers and `mapper_register` casts. SRAM allocation and PPU page pointers remain. Current scan: 429 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 176 registers and 32 KiB WRAM now live inline in `nes_mapper_t`; removed generic mapper-register allocation and WRAM heap allocation/free. Mapper access and PPU mapping helpers still use raw pointers. Current scan: 424 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 19 Namco sound/IRQ/CHR/PRG state now lives inline in `nes_mapper_t`; removed generic register allocation and deinit free. SRAM heap allocation and raw PPU bank pointers remain. Current scan: 423 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 198 bank/IRQ registers and 4 KiB WRAM now live inline in `nes_mapper_t`; removed register and WRAM heap allocation, generic register casts, and deinit frees. Mapper context helpers still use raw pointers. Current scan: 417 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 209 bank/IRQ registers now live inline in `nes_mapper_t`; removed generic mapper-register allocation, register casts, zeroing, and deinit free. Mapper helpers retain raw context/state pointers. Current scan: 416 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 211 PRG/CHR/IRQ registers now live inline in `nes_mapper_t`; removed generic register allocation, casts, zeroing, and deinit free. Mapper helpers retain raw context/state pointers. Current scan: 415 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 245 bank/IRQ registers now live inline in `nes_mapper_t`; removed generic mapper-register allocation, casts, zeroing, and deinit free. CHR aliasing and mapper helpers retain raw pointers. Current scan: 414 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 25 PRG/CHR/IRQ registers now live inline in `nes_mapper_t`; removed generic register allocation, register casts, zeroing, and deinit free. SRAM allocation and mapper helpers retain raw pointers. Current scan: 408 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 199 bank/IRQ state and 8 KiB CHR RAM now live inline in `nes_mapper_t`; removed both heap allocations, mapper-register casts, zeroing, and deinit frees. Mapper/PPU helper pointers remain. Current scan: 402 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 21 PRG/CHR/IRQ registers now live inline in `nes_mapper_t`; removed generic register allocation, casts, zeroing, and deinit free. SRAM and mapper helper pointers remain. Current scan: 396 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 24 VRC6 PRG/CHR/IRQ registers now live inline in `nes_mapper_t`; removed generic register allocation, casts, memset, and deinit free. Mapper context helpers still use raw pointers. Current scan: 390 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 23 VRC2/VRC4 PRG/CHR/IRQ registers now live inline in `nes_mapper_t`; removed generic register allocation, casts, zeroing, and deinit free. SRAM and mapper helper pointers remain. Current scan: 384 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 26 VRC6 PRG/CHR/IRQ registers now live inline in `nes_mapper_t`; removed generic mapper-register allocation, casts, zeroing, and deinit free. SRAM and mapper helpers retain raw pointers. Current scan: 378 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 32 PRG/CHR/mirroring state now lives inline in `nes_mapper_t`; removed generic mapper-register allocation, casts, memset, and deinit free. SRAM and mapper helper pointers remain. Current scan: 374 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 253 bank/IRQ state and 2 KiB CHR RAM now live inline in `nes_mapper_t`; removed generic mapper-register allocation, casts, zeroing, and deinit free. SRAM and PPU mapping pointers remain. Current scan: 373 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 45 registers now live inline in `nes_mapper_t`; removed generic mapper-register allocation, casts, zeroing, and deinit free. SRAM and mapper helper pointers remain. Current scan: 372 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 6 latch/mirroring/IRQ registers now live inline in `nes_mapper_t`; removed generic register allocation, casts, zeroing, and deinit free. CHR RAM/SRAM allocations and mapped raw pointers remain. Current scan: 370 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 68 bank/mirroring state now lives inline in `nes_mapper_t`; removed generic mapper-register allocation, casts, zeroing, and deinit free. SRAM and nametable alias raw pointers remain. Current scan: 369 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 5 MMC5 registers, 1 KiB ExRAM, and 1 KiB fill nametable now live inline in `nes_mapper_t`; removed generic mapper-register allocation, casts, zeroing, and deinit free. ExRAM/nametable aliases and SRAM still use raw pointers. Current scan: 368 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Current audit: generic `mapper_register` field, allocator, and size field are absent from Rust emulator source; Mapper 1 CPU fixture now initializes inline mapper state instead of assigning a raw register pointer. Fresh scan: 363 lines containing `*mut` or `*const` across 213 NES Rust files. Formatter and all-feature `cargo check` pass.

Mapper 5 APU reads, scanline/vsync state, and render-screen callback now access inline state through safe field borrows; removed raw mapper-state pointers from those callbacks. ExRAM/nametable aliases and other mapper helpers still contain raw pointers. Current scan: 355 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 5 PRG, sprite CHR, and background CHR bank updates now snapshot inline register arrays/counts through safe references before remapping; removed raw mapper-state pointers from these helpers. PPU/ExRAM aliases and other mapper pointers remain. Current scan: 349 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 5 nametable mapping now reads inline state directly, and fill nametable updater accepts `&mut mapper5_register_t` instead of raw mapper pointer. Raw nametable storage aliases remain by design pending bank-index migration. Current scan: 344 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 5 initialization and APU writes now access inline register fields directly; removed two unused raw mapper-state pointer locals. ExRAM/nametable aliases, SRAM allocation, and NES context pointers remain. Current scan: 338 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 19 PRG update and init/write/APU/clock callbacks now access inline registers directly; removed raw mapper-register pointer locals. Mapper context, PRG/CHR/nametable mappings, and SRAM pointers remain. Current scan: 332 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 19 CHR/nametable bank updates now read inline state directly; removed three more raw mapper-register pointers. Raw bank aliases and NES context pointers remain. Current scan: 329 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 6 and Mapper 198 now access inline mapper state directly in update, init, write, IRQ, and WRAM callbacks; removed 13 raw mapper-state pointer locals. NES context and memory-bank pointers remain. Current scan: 311 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 176 state accesses now use inline fields; replaced WRAM raw pointer offsets with fixed-array indexing and zeroed inline state without pointer casts. Mapper CHR bank alias and NES context pointers remain. Current scan: 297 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 45 bank helpers now accept safe references to copied inline state; init/write/SRAM/APU/IRQ callbacks access inline fields directly. Removed raw mapper-state pointer locals. SRAM and mapped bank pointers remain. Current scan: 288 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 45, Mapper 32, and Mapper 6 state accesses no longer use mapper-state pointer locals; Mapper 45 bank helpers use safe references to copied state. Mapper context, bank mappings, SRAM allocation, and nametable pointers remain. Current scan: 284 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mappers 25, 32, and 6 now access inline mapper state without raw register-pointer aliases; Mapper 25 CHR helper no longer takes mapper pointer. SRAM/memory mappings and NES context pointers remain. Current scan: 278 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mappers 21 and 23 now access VRC PRG/CHR/IRQ state through inline fields; CHR helper no longer accepts mapper pointer. Mirror values are copied before PPU calls. Raw SRAM/context/mapping pointers remain. Current scan: 266 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mappers 209 and 211 now access inline PRG/CHR/IRQ state directly; mirror modes are copied before PPU calls. Removed raw mapper-state pointer locals. Bank, SRAM, and NES context pointers remain. Current scan: 256 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mappers 245 and 24 now access inline mapper state directly; Mapper 245 CHR helper uses a safe reference to copied state, and mirror modes are staged before PPU calls. Removed raw mapper-state pointers. Bank mappings, NES context, and SRAM pointers remain. Current scan: 248 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mappers 253 and 26 now use inline register fields in sync, write, and IRQ callbacks; VRC6 mirror values are staged before PPU calls. Removed raw mapper-state aliases. CHR RAM/ROM mappings and NES context pointers remain. Current scan: 241 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 199 bank update snapshots inline state; CHR helper receives bank count by value and maps actual inline CHR RAM. Removed raw mapper-state aliases from update/init/write/IRQ paths. CHR bank alias and NES context pointers remain. Current scan: 236 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 68 now accesses mapper state directly and writes nametable slots/mirrors through safe array indexing; removed state and pointer-to-pointer table aliases. CHR bank pointers and NES context remain. Current scan: 229 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Mapper 198 WRAM/bank helpers and Mapper 253 synchronization helper now take `&mut nes`; removed raw NES context parameters. Mapper 253 CHR RAM, ROM/SRAM storage, mapped banks, and unrelated NES core pointers remain. Current scan: 225 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Converted Mapper 176/19/5/6 and VRC Mappers 21/23/25 internal context helpers from raw NES pointers to `&mut nes`. Mapper 198/253 context helpers also now use references. Memory storage and bank-map pointers remain. Current scan: 198 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Converted remaining raw NES context parameters across mapper helpers to `&mut nes`, including 45/68/199/245 and all other mapper modules. Memory storage and mapped bank pointers remain. Current scan: 181 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-feature `cargo check` pass.

Removed raw mapper_exram alias; MMC5 background rendering now reads ExRAM inline from mapper state when mapper-all is enabled. No mapper_exram pointer remains. Current scan: 167 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-features `cargo check` pass. `--no-default-features` check remains blocked by unrelated non-exhaustive Mapper31 match in nes_cpu.rs.

Replaced unused mapper_data and mapper_battery raw fields with `MapperBatteryStorage` tag; Mapper 168 now records inline storage kind. Mapper 207 fixed VRAM bank selection uses direct array indexing. Current scan: 165 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-features `cargo check` pass.

Removed unused `name_table_mirrors` raw-pointer cache; no reader existed, so PPU and mapper writers now maintain only active name_table mappings. Current scan: 164 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and all-features `cargo check` pass.

Removed PPU bank union alias; PPU accesses now select pattern and nametable bank arrays explicitly, with nametable mirrors folded into four slots. Current scan: 164 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and `cargo check -p supren-nes --all-features` pass.

OAM sprite reads now use safe fixed-array indexing instead of raw-pointer arithmetic. Raw bank, ROM, SRAM, and callback pointers remain. Pointer-type scan remains at 164 lines because this was a raw dereference, not a stored `*mut`/`*const` declaration. Formatter and all-feature crate check pass.

Nametable mapping now uses `PpuNameBank` descriptors for VRAM pages, CHR-ROM offsets, and MMC5 ExRAM/fill RAM. PPU reads/writes and background rendering resolve descriptors through arrays; mirroring and mappers 5, 19, 68, 95, and 207 no longer store nametable pointers. No nametable raw-pointer mappings remain. Current scan: 152 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and `cargo check -p supren-nes --all-features` pass.

Next migration is pattern-bank descriptors. Audit confirms pattern slots alias CHR ROM, host CHR callbacks, VRAM, legacy allocated CHR RAM, mapper-owned inline RAM, and MMC3 protection RAM. A direct field-type replacement touches about twenty mapper modules and requires reads/writes to resolve each backing owner. Keep the current pointer table until every source has an explicit descriptor; partially switching only the common ROM loader breaks mapper assignments and rendering. Priority remains removing `pattern_table: [*mut u8; 8]`, then `nes_rom_info` storage pointers, then callback/lifecycle contexts.

MMC3 protection RAM now lives inline in mapper state, with an enable tag replacing `mapper4.prot_ram: *mut u8`. Removed separate instance/core protection-RAM pointers, allocation, and teardown path. Current scan: 149 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and `cargo check -p supren-nes --all-features` pass.

Removed `Copy`/`Clone` from core `nes`, `nes_ppu`, nametable table container, and `nes_rom_info`. These types hold mutable raw aliases; implicit copies could duplicate those aliases. Current raw-pointer scan unchanged at 149 lines. `cargo check -p supren-nes --all-features` passes. Remaining goal still requires replacing pointer fields and operations, not only preventing copies.

Background and sprite render loops now keep decoded CHR rows as `(u8, u8)` pairs instead of `*const u8` aliases. Extended-background helper returns row bytes instead of a pointer. Mapper latch callback still sees same bank selected for current tile. Current scan: 146 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and `cargo check -p supren-nes --all-features` pass.

Extended-background row reader now accepts `&nes`; it no longer takes a raw NES context pointer. Current scan: 145 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and `cargo check -p supren-nes --all-features` pass.

Mapper 96 CHR RAM now stores selected 4 KiB bank offsets in `chr_offsets`; PPU reads, writes, and renderer fetches resolve its inline 32 KiB RAM by index. Mapper 96 no longer creates pointer aliases into `chr_ram`. Current scan remains 145 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and `cargo check -p supren-nes --all-features` pass.

Mappers 13 and 119 now map inline CHR RAM with `chr_offsets`; shared PPU read/write and row-fetch paths resolve those mapper arrays by index. Removed raw aliases into both arrays. Current scan: 144 lines containing `*mut` or `*const` across 213 NES Rust source files. Formatter and `cargo check -p supren-nes --all-features` pass.

Mappers 168 and 192 now map inline CHR RAM with `chr_offsets`; PPU access and row fetch resolve the corresponding arrays by index. Mapper 192 SRAM pointer remains separate debt. Type-token scan remains 144 lines; it undercounts pointer-producing methods such as `as_mut_ptr`, so migration tracking also audits mapper mapping sites directly. Formatter and `cargo check -p supren-nes --all-features` pass.

Mappers 195 and 199 now map inline CHR RAM through `chr_offsets`; PPU reads/writes and rendered rows resolve mapper arrays by index. Their CHR mapper functions no longer call `as_mut_ptr` or store RAM aliases in pattern slots. Type-token scan remains 144 lines and does not count those removed method calls. Formatter and `cargo check -p supren-nes --all-features` pass.

Mappers 74 and 165 now map their inline CHR RAM by offsets; PPU and renderer resolve arrays by mapper ID. Their remaining `*mut` uses are SRAM allocation, not CHR aliases. Type-token scan remains 144 lines. Formatter and all-feature crate check pass.

Mappers 30 and 253 now map inline CHR RAM by `chr_offsets`; PPU access and renderer fetch resolve arrays directly. Mapper 253 retains SRAM allocation pointers. Current token scan: 143 lines containing `*mut` or `*const` across 213 NES Rust files. Formatter and all-feature crate check pass.

Mapper 176 CHR pages backed by inline WRAM now store offsets in `chr_offsets`; PPU reads, writes, and renderer fetch resolve its WRAM array directly. Removed mapper 176's raw CHR bank aliases. Current token scan remains 143 lines containing `*mut` or `*const` across 213 NES Rust files; this count tracks lines, not pointer-producing methods or unsafe operations. `cargo fmt --all` and `cargo check -p supren-nes --all-features` pass.

Mapper 191 CHR RAM banks now store offsets in `chr_offsets`; PPU and renderer resolve its inline 2 KiB RAM by index. Removed all pointer arithmetic and raw aliases from Mapper 191. Current token scan: 133 lines containing `*mut` or `*const` across 213 NES Rust files. `cargo fmt --all` and all-feature crate check pass.

Mapper 77 CHR RAM pages now use `chr_offsets`; PPU and renderer resolve its inline RAM by index. Removed mapper-local pointer construction and pointer arithmetic. Current token scan: 130 lines containing `*mut` or `*const` across 213 NES Rust files. `cargo fmt --all` and `cargo check -p supren-nes --all-features` pass.

Mapper 254's 1 KiB CHR bank mappings now use `chr_offsets`; PPU reads, writes, and renderer fetch resolve its inline 8 KiB RAM by index. Bank numbers are constrained to the available eight 1 KiB pages. Removed mapper-local pointer arithmetic. Current token scan: 120 lines containing `*mut` or `*const` across 213 NES Rust files. Formatting and all-feature crate check pass.

Mapper 85 CHR-RAM carts now use mapper-owned 8 KiB RAM and `chr_offsets` instead of aliasing the ROM storage pointer. PPU and renderer resolve that array by index; CHR-ROM carts still map ROM banks through existing loader. Current token scan remains 120 pointer-token lines across 213 files; mapper 85 no longer uses pointer arithmetic. Formatting and all-feature crate check pass.

Mapper 163's CHR-RAM path now stores its 4 KiB bank selection in `chr_offsets` and resolves an owned 8 KiB array through PPU and renderer. Removed mapper-local CHR pointer arithmetic. Current token scan: 119 lines containing `*mut` or `*const` across 213 NES Rust files. Formatting and all-feature crate check pass.

Mapper 4 protection RAM CHR slots now store offsets rather than pointers into the core's inline protection array. PPU reads/writes and renderer fetch use indexed access. Token count remains 119 lines because the table still uses raw pointers as null sentinels; actual protection-RAM aliases are removed. Formatting and all-feature crate check pass.

Mapper 245 now owns its 8 KiB CHR RAM and maps its two 4 KiB halves with `chr_offsets`; PPU and renderer access RAM by index. Removed aliases into `nes_rom.chr_rom` and dropped redundant CHR-RAM allocation. Current token scan: 118 lines containing `*mut` or `*const` across 213 NES Rust files. Formatting and all-feature crate check pass.

Mapper 6 now owns its 32 KiB CHR RAM; selected 8 KiB bank maps through `chr_offsets`, and PPU/renderer access array by index. Removed its allocation, free, and raw aliases through `nes_rom.chr_rom`. Current token scan: 115 lines containing `*mut` or `*const` across 213 NES Rust files. Formatting and all-feature crate check pass.

Mapper 19 CHR slots backed by CIRAM now store VRAM page offsets instead of pointers into `ppu_vram`. PPU reads/writes and renderer fetch resolve the selected inline page by index. Current token scan: 113 lines containing `*mut` or `*const` across 213 NES Rust files. Formatting and all-feature crate check pass.

Mapper 1 now owns its 8 KiB CHR RAM and selects 4 KiB windows or the full 8 KiB through offsets; PPU and renderer read/write by index. Removed aliases into `nes_rom.chr_rom`. Pointer-token count remains 113 lines because null raw-pointer sentinels remain. Formatting and all-feature crate check pass.

Replaced PPU `pattern_table: [*mut u8; 8]` with `PpuPatternBank::{Storage, Delegated}`. CHR loaders now record mapping state; PPU and renderer resolve storage through `chr_offsets` or dispatch delegated accesses to host/mapper RAM. Migrated mapper assignments and reference runner to enum states. No raw pattern-bank pointers remain. Current pointer-token scan: 110 lines across 213 Rust files. `cargo fmt --all` and all-target crate check pass.

Bench assertions now snapshot scalar state instead of copying the full non-Copy emulator context and its pointer-bearing fields. `cargo check -p supren-nes --all-features --all-targets` passes. Pointer-token scan remains 110 lines across 213 files.

Pattern-bank lookup now uses safe fixed-array indexing; removed unchecked array access and its unsafe helper contract. The major remaining pointer owner is `nes_rom_info` (`prg_rom`, `chr_rom`, `sram`), shared by host ROM loading and mapper SRAM paths; replacing it requires migrating variable-sized ROM ownership and battery-backed RAM together. All-target crate check passes.

ROM header parsing now reads fixed byte offsets from a header slice instead of casting to mutable iNES/NES 2.0 header pointers. Header field access no longer depends on struct alignment or raw pointer dereferences. ROM payload ownership still uses raw pointers. Current token scan: 103 lines across 213 Rust files. Formatting and all-target crate check pass.

`nes_load_rom` and `nes_unload_rom` now take `&mut nes` instead of raw context pointers; removed raw context dereferences throughout ROM lifecycle code. ROM input/payload pointers remain. Current token scan: 102 lines across 213 files. Formatting and all-target crate check pass.

Mapper test helpers now pass `&mut nes` / `&nes` references for bank offsets, register writes, and mirror inspection instead of raw context pointers and dereferences. In-place test initialization still uses raw pointers. Current token scan: 99 lines across 213 Rust files. Formatting and all-target crate check pass.

Reference runner now owns PRG ROM, PRG RAM, and CHR buffers as `Vec<u8>` in `RunnerState`; callbacks and frame summaries use checked indexing and slices instead of stored buffer pointers or pointer arithmetic. Copy-in still crosses the legacy core ROM pointers once via `from_raw_parts`; runner context callbacks still use erased raw context pointers. Current token scan: 95 lines across 213 files. Formatting and all-target crate check pass.

Removed unused `nes_memcmp`, which exposed two raw byte pointers and constructed unchecked slices; no callsites existed. Current scan finds 94 lines containing `*mut` or `*const` across 213 Rust files (token scan only; not a count of all unsafe pointer operations). No tests or checks run for this deletion.

Mapper 207 now uses its existing `&mut nes` parameter directly instead of repeatedly dereferencing it as a raw pointer. SRAM access still dereferences the legacy raw SRAM pointer; the mapper’s context raw dereferences are gone. Pointer-token count is unchanged. No tests or checks run.

Mapper 69 now accesses its context through existing `&mut nes` parameters instead of `(*nes)` raw dereferences. Its PRG and SRAM backing fields remain raw pointers. No tests or checks run.

Mapper 10 now passes existing mutable references directly to bank and mirror helpers; removed its `&mut *nes` conversions and `(*nes)` context dereferences. No tests or checks run.

Mapper 11 now accesses context through its `&mut nes` parameters and passes references directly to bank loaders; removed raw context dereferences and reborrows. No tests or checks run.

Mapper 101 now passes its mutable reference directly to PRG/CHR loaders and accesses mapper fields through that reference; removed raw context dereferences and reborrows. No tests or checks run.

Mapper 111 now accesses mapper hooks through its existing mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 104 now installs mapper hooks through its existing mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 113 now passes its existing mutable reference directly to PRG/CHR loaders and accesses hook fields by reference; removed raw context dereferences and reborrows. No tests or checks run.

Mapper 1 now uses `&mut nes` directly across register, bank, and mapper hook operations; removed raw context dereferences and reborrows. CHR mapping still uses existing storage-bank abstraction. No tests or checks run.

Mapper 165 now accesses core fields and helper APIs through its existing mutable reference; removed raw context dereferences and reborrows. Its legacy SRAM allocation pointer remains. No tests or checks run.

Mapper 4 now uses its mutable context reference directly for bank loads, IRQ handling, and mapper hooks; removed raw context dereferences and `&mut *nes` reborrows. CHR storage mapping uses existing bank abstraction. No tests or checks run.

Mapper 17 now accesses CPU/mapper state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 187 now accesses IRQ, mirroring, PPU, and hook state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 115 now accesses IRQ, mirroring, PPU, and hook state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 83 now accesses PRG/CHR, IRQ, and mapper state through its mutable reference; removed raw context dereferences. SRAM allocation remains legacy raw-pointer storage. No tests or checks run.

Mapper 90 now accesses IRQ, mirroring, PPU, and mapper state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 208 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 246 now accesses mapper registers and ROM metadata through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 75 now accesses mapper registers and ROM metadata through its mutable reference and passes that reference directly to bank loaders; removed raw context dereferences/reborrows. No tests or checks run.

Mapper 95 now accesses PPU nametable state, ROM metadata, and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 189 now accesses mirroring, IRQ, PPU, and mapper state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 119 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 118 now installs hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 132 now installs hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 136 now installs mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 133 now installs mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 114 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 16 now accesses ROM, CPU, and mapper state through its mutable reference; removed raw context dereferences. EEPROM logic still uses mapper-owned state. No tests or checks run.

Mapper 18 now accesses PRG/CHR and IRQ state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 121 now accesses mirroring, IRQ, PPU, and hook state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 64 now accesses PRG/CHR, IRQ, and mapper state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 51 now accesses mapper state and ROM metadata through its mutable reference; removed raw context dereferences. Its PRG read still dereferences and offsets the legacy ROM pointer. No tests or checks run.

Mapper 105 now accesses IRQ, mirroring, and hook state through its mutable reference; removed raw context dereferences. SRAM allocation/deallocation still use legacy raw pointers. No tests or checks run.

Mapper 144 now accesses mapper and ROM state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 117 now accesses IRQ and mapper state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 235 now accesses its bank state, PRG hook, and mapper hooks through its mutable reference; removed raw context dereferences and loader reborrow. No tests or checks run.

Mapper 49 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 193 now passes its mutable reference directly to PRG/CHR loaders and mapper hooks; removed raw context dereferences and reborrows. No tests or checks run.

Mapper 9 now passes its mutable reference directly to PRG/CHR loaders and accesses mapper state through references; removed raw context dereferences and reborrows. No tests or checks run.

Mapper 65 now passes its mutable reference directly to bank loaders and IRQ handling; removed raw context dereferences and reborrows. No tests or checks run.

Mapper 47 now accesses mirroring, IRQ, PPU, and mapper state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 205 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 52 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 85 now accesses ROM, IRQ, and mapper state through its mutable reference; removed raw context dereferences. Its legacy SRAM allocation pointer remains. No tests or checks run.

Mapper 254 now accesses mirroring, IRQ, PPU, and mapper state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 191 now accesses mirroring, IRQ, PPU, and mapper state through its mutable reference; removed raw context dereferences. Its CHR RAM offset mapping remains pointer-free. No tests or checks run.

Mapper 195 now accesses mirroring, IRQ, PPU, and mapper state through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 150 now installs and accesses mapper callbacks through its mutable reference; removed raw context dereferences. This module has no remaining raw pointer tokens in source scan. No tests or checks run.

Mapper 60 now passes its mutable reference directly to PRG/CHR loaders; removed raw context dereferences and reborrows. This module has no remaining raw pointer tokens in source scan. No tests or checks run.

Mapper 88 now passes its mutable reference directly to PRG/CHR loaders and mirror helpers; removed raw context dereferences and reborrows. This module has no remaining raw pointer tokens in source scan. No tests or checks run.

Mapper 152 now passes its mutable reference directly to PRG/CHR and mirror helpers; removed raw context dereferences and reborrows. This module has no remaining raw pointer tokens in source scan. No tests or checks run.

Mapper 221 now passes its mutable reference directly to PRG/CHR and mirror helpers; removed raw context dereferences and reborrows. This module has no remaining raw pointer tokens in source scan. No tests or checks run.

Mapper 210 now passes its mutable reference directly to APU and CHR helpers and installs hooks by reference; removed raw context dereferences and reborrows. No raw pointer tokens remain in this module’s source scan. No tests or checks run.

Mapper 0 now accesses core fields and passes references directly to PRG/CHR loaders; removed raw context dereferences and reborrows. SRAM allocation still returns and stores a raw pointer despite no explicit `*mut` token in mapper source. No tests or checks run.

Mapper 168 now passes its mutable reference directly to PRG, IRQ, and CHR helpers; removed raw context dereferences and reborrows. Its mapper-owned battery data remains pointer-free. No tests or checks run.

Mapper 153 now passes its mutable reference directly to mirror helpers and accesses IRQ/mapper fields through it; removed raw context dereferences and reborrows. No raw pointer tokens remain in this module’s scan. No tests or checks run.

Mapper 225 now passes its mutable reference directly to ROM and mirror helpers; removed raw context dereferences and reborrows. No raw pointer tokens remain in this module’s scan. No tests or checks run.

Mapper 200 now passes its mutable reference directly to PRG/CHR and mirror helpers; removed raw context dereferences and reborrows. No raw pointer tokens remain in this module’s scan. No tests or checks run.

Mapper 202 now passes its mutable reference directly to PRG/CHR and mirror helpers; removed raw context dereferences and reborrows. No raw pointer tokens remain in this module’s scan. No tests or checks run.

Mapper 33 now passes its mutable reference directly to PRG/CHR and mirror helpers; removed raw context dereferences and reborrows. No raw pointer tokens remain in this module’s scan. No tests or checks run.

Mapper 228 now passes its mutable reference directly to ROM, PPU, and mirror helpers; removed raw context dereferences and reborrows. No tests or checks run.

Mapper 67 now passes its mutable reference directly to PRG, mirror, and IRQ helpers; removed raw context dereferences and reborrows. No tests or checks run.

Mapper 159 now accesses IRQ and mapper state through its mutable reference; removed raw context dereferences. EEPROM state remains mapper-owned. No tests or checks run.

Mapper 178 now accesses mirroring and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 192 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. Its legacy SRAM allocation path remains. No tests or checks run.

Mapper 74 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. Its SRAM allocation pointer remains. No tests or checks run.

Mapper 215 now accesses mirroring, IRQ, PPU, and mapper hooks through its mutable reference; removed raw context dereferences. No tests or checks run.

Mapper 255 now installs hooks through its mutable reference; removed raw context dereferences. No raw pointer tokens remain in this module’s source scan. No tests or checks run.

Mapper 30 now accesses CHR mapping, mirroring, and mapper state through its mutable reference; removed raw context dereferences. No raw pointer tokens remain in this module’s source scan. No tests or checks run.

Mapper 82 now accesses ROM, mirroring, and mapper state through its mutable reference and passes it directly to bank loaders; removed raw context dereferences/reborrows. No raw pointer tokens remain in this module’s scan. No tests or checks run.

Mapper 89 now passes its mutable reference directly to PRG/CHR and mirror helpers; removed raw context dereferences and reborrows. No raw pointer tokens remain in this module’s scan. No tests or checks run.

Mapper 147 now installs hooks through its mutable reference; removed raw context dereferences. No raw pointer tokens remain in this module’s scan. No tests or checks run.

Core frame helpers (`begin_frame`, `step_visible_line`, `finish_frame`, background and sprite rendering) now take `&mut nes`; removed raw context pointer operations from frame stepping. Line rendering uses a local 256-byte buffer to avoid aliasing context and output borrows. Legacy heap lifecycle and storage pointers remain. No tests or checks run.

Background tile rendering and cache now use checked slice windows for palette colors and eight-pixel writes; removed raw array pointer casts and arithmetic from these render helpers. Legacy heap lifecycle, cartridge storage pointers, type-erased callback data pointers, and unsafe in-place instance initialization remain. No tests or checks run.

Converted `(*nes)` field dereferences across 79 mapper modules and direct `&mut *nes` reborrows in four more. Mapper source scan now has no context-pointer dereference/reborrow matches; SRAM/ROM pointer fields and mapper-specific pointer arithmetic remain. No tests or checks run.

Mapper 207 SRAM reads now use the exact 8 KiB SRAM array view and bounded indexed access; removed direct pointer offset arithmetic. SRAM pointer field remains. No tests or checks run.

Mapper 69 SRAM reads now use the same exact 8 KiB array view and bounded indexing; removed SRAM pointer offset arithmetic. Its switched PRG ROM read still uses raw pointer arithmetic. No tests or checks run.

Added checked `nes_prg_rom_slice`/`nes_prg_rom_byte` accessors for legacy contiguous PRG storage. Mappers 31, 51, 69, and 142 now use bounded slice/byte access instead of direct ROM pointer arithmetic; helper takes only `nes_rom_info` to keep ROM and mapper buffer borrows disjoint. It still converts legacy raw pointer to a slice and remains a migration boundary. No tests or checks run.

Background line capture now writes fetched tile rows through its fixed array index instead of `as_mut_ptr().add().write()`. The array holds 33 rows, matching the scanline fetch count. No tests or checks run.

Added checked CHR row accessor for legacy contiguous storage; background, sprite, and extended-background fetches now use bounded slices instead of raw `chr_rom.add()` reads. The accessor still borrows from raw CHR storage field and is a migration boundary. Invalid rows return no data and render as zero planes. No tests or checks run.

PPU nametable/pattern reads and CHR RAM writes now use checked CHR storage byte helpers; removed direct `.add()` dereferences from `nes_ppu.rs`. Helpers retain the raw-storage boundary and enforce declared page bounds. No tests or checks run.

CPU legacy PRG bank slices now use `nes_prg_rom_slice` instead of pointer addition plus `from_raw_parts`; invalid ranges return `None`. Raw storage conversion remains centralized in `nes_rom`. No tests or checks run.

CPU and Mapper 69 SRAM accesses now use checked `nes_sram_read`/`nes_sram_write`; removed direct pointer casts and unchecked SRAM indexing from those call sites. The helpers retain the raw SRAM field boundary and check each requested index against 8 KiB. No tests or checks run.

PPU register and mirroring production helpers now access core through their existing `&mut nes` arguments; removed redundant raw-style core dereferences. PPU test harness still uses raw callback data pointers. No tests or checks run.

CPU execution, addressing, and bus helpers now use their existing `&mut nes` directly; removed redundant core dereferences/reborrows from production `nes_cpu.rs`. CPU tests still use raw context and bus pointers. No tests or checks run.

Mapper initialization now resets embedded state with a typed zero value and installs defaults through `&mut nes`; removed raw address-of and `nes_memset` use from `nes_load_mapper`. Mapper state still uses unsafe callback function pointers. No tests or checks run.

All 20 mapper paths and legacy ROM load now allocate and clear SRAM through `nes_sram_alloc`; removed per-caller allocator casts and `nes_memset` calls. The helper retains the legacy 8 KiB SRAM pointer boundary. No tests or checks run.

Mapper 105 and ROM unload now release SRAM through `nes_sram_free`; legacy ROM load also clears it through `nes_sram_fill`. Removed per-caller casts and null resets. Allocator boundary remains centralized. No tests or checks run.

ROM load/unload now initialize and release allocated CHR RAM through `nes_chr_storage_fill`/`nes_chr_ram_free`; removed raw `nes_memset`/deallocation casts from those paths. CHR allocator field remains raw. No tests or checks run.

Legacy `nes_load_rom` now accepts a byte slice, validates header/PRG/CHR extents, and copies trainer bytes through checked SRAM slices; removed raw input pointer arithmetic and `nes_memcpy` trainer path. PRG/CHR fields still store raw pointers into caller ROM slice, so caller must keep ROM alive. No tests or checks run.

`nes_rom_info.prg_rom` is now `*const u8`; PRG ROM is read-only, and slice loader no longer casts it mutable. Raw pointer storage remains pending ownership redesign. No tests or checks run.

Split `nes_rom_info` CHR storage into read-only `chr_rom` and CHR RAM storage. CHR read helpers select by CHR ROM size; writes target RAM only. Loader and reference snapshot updated. ROM slices still borrow caller-owned storage. No tests or checks run.

Replaced heap-backed PRG SRAM and CHR RAM pointers with inline 8 KiB arrays in `nes_rom_info`. CPU, mapper 207, ROM trainer loading, reference snapshot, and lifecycle now access fixed arrays; removed SRAM and CHR RAM allocation/free/null checks. `cargo check -p supren-nes --lib` passes. PRG/CHR ROM, callback data, emulator allocation, and instance initialization still contain raw pointers. No tests run.

Removed unused raw-pointer `nes_memcpy`; the NES game host now copies audio samples with bounded slice iteration. Removed stale `line_buffer` method that no longer belongs to `Host`; added non-`mapper-all` fallback for `PrgBank::Mapper31`. `cargo check -p supren-nes --lib --no-default-features` and `cargo check -p supren-games` pass. Current source scan finds `*mut`/`*const` on 33 lines across 8 of the 213 existing NES Rust files; raw-pointer operations and unsafe APIs need separate audit. No tests run.

Removed PRG/CHR raw pointer fields from `nes_rom_info`. Host legacy loader now owns ROM bytes in `Option<Box<[u8]>>`, records PRG/CHR offsets, and uses checked slices; `nes_init_in_place` initializes the optional owner explicitly. Firmware Host bus remains separate and has no ROM allocation. Updated CPU/PPU readers, Mapper 31/51/69/142, CRC, snapshots, and tests. `cargo fmt -p supren-nes`, host all-target check, thumbv8m firmware check, and `cargo check -p supren-games` pass. `*mut`/`*const` scan: 31 lines across 8 NES source files. Remaining pointers are callbacks, legacy context allocation/initialization, and test/reference adapters. No tests run.

Host `nes_init`/`nes_deinit` now return and consume `Box<nes>`; removed raw allocation APIs and deleted `nes_default.rs` after migrating audio copy to slices. Converted host tests and reference-runner core lifecycle to owned Box. Checks pass for NES all targets, thumbv8m firmware, and games. Current `*mut`/`*const` scan: 15 lines across 7 files. Remaining raw pointers are bus/output callback data, in-place `Nes::init_in_place`, test buses, and reference-runner callback state. No tests run.

`BusCallbacks` now holds a borrowed `dyn BusHost` and PRG/CHR bases; CPU PRG/RAM access, PPU CHR access, mapper bank classification, CHR row fetch, audio, and scanline output call typed host methods. `HostContext` implements `BusHost` through `RefCell<H>` and cell-backed cartridge/battery metadata. Removed type-erased `*mut ()` callback adapters from `instance.rs`, and fixed host output dispatch so empty legacy output callbacks do not suppress typed output. `cargo check -p supren-nes --all-features --lib` passes. `--all-targets` does not pass: the reference runner and test buses still use removed `BusVtable` fields, and `Nes::init_in_place` callers still need external `HostContext` migration. Raw pointer operations remain in lifecycle tests, APU initialization, mapper/test adapters, and other documented areas. No tests run.

The reference runner CPU bus now implements `BusHost`; removed its old vtable, null data pointer assignments, and raw slot drops. Migrated runner-owned emulator initialization to an external `HostContext`; benchmark harness follows same context ownership and drops `MaybeUninit` safely. Mapper bank tests now use references, typed mapper state, and name-table enum values instead of raw core/VRAM pointers. Library check passes. All-target check still fails in legacy test bus adapters and instance tests that have not migrated to `HostContext`. Explicit `*mut`/`*const` and pointer-operation token scan currently finds 11 source lines in `supren-nes/src`; this does not count raw dereferences hidden in expressions or unsafe APIs. No tests run.

PPU CHR and MMC1 CHR-window test buses now implement `BusHost`; removed their `BusVtable` tables, null data pointer setup, and boxed-core raw dereferences. CPU bus tests now use typed `BusHost` adapters with explicit prefetch capability, preserving the no-prefetch call path. NES MMC2 render test bus uses typed CHR callbacks. `cargo check -p supren-nes --all-features --lib` passes. All-target check now reaches remaining instance tests: those still pass owned hosts where `HostContext` references are required, and use raw pointer drops/context casts. The mapper-one/PPU test adapter migration is in progress. No tests run.

`Nes::init_in_place` now accepts `&mut MaybeUninit<Self>` and returns a borrow-tied `Pin<&mut Self>`; updated emulator, game, and test callers. Internal self-reference setup still uses raw pointers. Host `cargo check -p supren-games` passes. No tests run.

Instance initialization now constructs `Nes` with `MaybeUninit::write`, pins its returned reference, and initializes core/context through disjoint mutable references. Removed raw slot/core pointers and `addr_of_mut!` from production initialization. `cargo check -p supren-nes --all-features --all-targets` passes. Raw pointer type scan across `supren-nes/src` now finds 13 lines, mostly callback `data` fields and test/reference adapters; callback erasure remains the main production boundary. No tests run.

Current source scan finds raw pointer types only in `bus.rs` and `output.rs` callback payload fields, tests in `nes.rs`, `nes_cpu.rs`, `nes_ppu.rs`, `output.rs`, and the `nes_reference` host tool. Production callback payloads point into `Nes::context`; CPU/PPU/APU/output dispatch currently copies the non-generic `nes` core while host state lives in generic `Nes<H>`. Removing these payload pointers requires moving host dispatch out of `nes` core into generic `Nes<H>` call paths (or replacing the erased host boundary with a typed storage model); changing pointer syntax to integer handles or references without restructuring dispatch would preserve the same aliasing/lifetime problem and does not meet this cleanup goal.

Mapper 93, 94, 97, and 107 now read through their existing `&mut nes` argument directly; removed redundant raw-reference reborrows. `cargo check -p supren-nes --all-features --lib` passes. The callback payload redesign remains outstanding.

CPU opcode dispatcher still converts its `&mut nes` input to a raw pointer to sequence nested addressing and operation calls that borrow the whole machine mutably. A direct-reference conversion exposed overlapping mutable borrows at combined calls such as `operation(nes, address_mode(nes))`; reverted that incomplete conversion and kept the build green. Correct migration must stage each address-mode result and any CPU flags before borrowing the machine for the operation. Host and opcode callback payloads remain raw-pointer debt.

CPU opcode dispatch now keeps its `&mut nes` input as a reference; staged 81 addressing-mode and dependent argument results before passing the mutable machine to operation helpers. Removed `core::ptr::from_mut` and raw-pointer field dereferences from `nes_opcode`. `cargo fmt -p supren-nes` and `cargo check -p supren-nes --all-features --all-targets` pass. Callback payloads and raw test bus state remain.

CPU bus callback tests now keep `MockBus` in per-thread `Rc<RefCell<_>>`; callback functions read the active owned state, and bus setup no longer casts a `MockBus` address to `*mut ()`. `nes_cpu.rs` has no raw pointer type or conversion remaining. Format and all-target check pass. Raw pointers remain in production `BusCallbacks`/`OutputCallbacks`, PPU/CHR and output tests, and the reference runner.

CHR and output test callbacks now use per-thread owned `Rc<RefCell<_>>` state. Removed test casts and raw-pointer payload setup from `nes.rs`, `nes_ppu.rs`, and `output.rs`; test callbacks are safe functions. `cargo fmt -p supren-nes` and all-target check pass. Current raw pointer types are limited to production callback payload fields and `nes_reference` runner state.

`nes_reference` now owns `RunnerState` in `Rc<RefCell<_>>` for legacy callback dispatch; callbacks use per-thread owned state, and output hashing is shared through typed `&mut RunnerState` helpers with `OwnedRunnerHost`. Removed `Box::into_raw`/`Box::from_raw` and all raw pointer use from the reference runner. `cargo fmt -p supren-nes` and all-target check pass. Raw pointer type inventory now contains only `BusCallbacks.data` and `OutputCallbacks.data`; eliminating these requires generic host dispatch changes described above.

Removed `OutputCallbacks.data`; output callbacks now reuse the bus callback payload, avoiding a duplicate raw pointer field. Null payloads route through a local unit for fixtures and runner callbacks that use owned thread-local state. Formatting and all-target check pass. `BusCallbacks.data` remains the sole raw pointer field and is still dereferenced by bus and output dispatch; safe removal still requires moving generic host state out of the pinned core and threading typed host access through CPU/PPU/APU paths.

CPU vector harness now allocates zeroed `nes` with `Box::new(core::mem::zeroed())`; removed `alloc_zeroed`, raw allocation cast, and `Box::from_raw` from `cpu_vectors.rs`. All-target check passes. `BusCallbacks.data` remains the only raw pointer type in NES source scan.

Progress count clarification (2026-10-27): `213` in earlier notes meant an estimate of existing NES Rust files in scan scope, not newly created files. Current `rg --files supren/crates/supren-nes/src` count is 212 Rust files. Latest git status has 232 tracked changed paths plus this untracked progress document; no new emulator source files. Initial integration scan counted 47 raw-pointer-pattern lines; latest scan counts 0 in `supren-nes/src` and `games/src/nes`. These are token scans, not proof of semantic absence.

Rechecked `cargo check -p supren-nes --all-features --all-targets`: passes with five existing unnecessary-`unsafe` warnings in legacy tests/helpers. The core raw-pointer scan is narrower than the full objective; NES game host and scratch integration still contain raw pointers and remain in scope.

`NesLive` no longer stores session scratch and pool addresses as integers or casts those handles back to pointers. It splits static scratch into disjoint typed leases, extends `HostContext` borrow only while session storage stays exclusively held, and pins/tears down VM through `MaybeUninit`; removed `vm_ptr` and the test harness's `as_mut_ptr`/`drop_in_place`. `NesHost` has a compile-time no-drop assertion because its borrowed context slot uses `ManuallyDrop`. `cargo check -p supren-games --all-targets` passes. Remaining raw-pointer sites are in the shared session allocator, NES scratch initialization, scanline ring synchronization, and the generic `GamePlugin::init_session` destination API.

Replaced `NesScratch::reset_in_place(*mut NesScratch)` with typed `reset(&mut self)`; initialization clears large arrays in place with slice `fill`, `AudioRing::EMPTY`, and typed cache/ROM defaults. `take_nes` now contains the one byte-buffer-to-scratch conversion and documents why arbitrary buffer bytes are valid for every scratch field. `cargo check -p supren-games --all-targets` passes. Pattern scan now finds 21 integration hits; remaining concentration is `host.rs` async line ring and shared session allocator.

Removed the cross-core line-packer API and its global ring pointers. The active rendering path stages lines and packs them synchronously at strip completion; it now passes caller-owned rows directly to `end_strip`, eliminating stored row addresses and `UnsafeCell` ring storage. Migrated line job and pixel handling to typed variants. The initial note incorrectly called this path unreferenced; a later firmware build found `tasks/nes_pack.rs` still wired to the old API. That production task is now removed from runtime and task accounting; synchronous output remains, with packing work moved onto render core. See the later build note before treating this as fully verified. Host all-target check passed; firmware checks have not yet succeeded. No tests run.

Replaced `PendingPixels` union with a tagged enum. Line-job publication and packing now select initialized variants through safe pattern matching; removed raw union write/read and `is_job` tag. `cargo fmt -p supren-games`, `cargo check -p supren-games --all-targets`, and `git diff --check` pass. Current broad pattern scan shows no pointer-pattern matches in `supren-nes/src`; integration still has 10 hits: shared session scratch/linker copying and `NesLive`'s generic session destination. Tests not run.

Moved NES session setup into `GamePlugin::new_session` and removed `NesLive`'s `init_session(*mut Self)` override. `cargo fmt -p supren-games`, `cargo check -p supren-games --all-targets`, and `git diff --check` pass. Current NES integration source has no explicit `*mut Self` destination; shared `InPlaceSlot` default construction still writes through its generic raw destination, and shared scratch still casts bytes to `NesScratch` and forms its pool slice. Other NES integration unsafe blocks remain for pinning, lifecycle, and linker symbols; those are separate from raw-pointer migration and still need audit against the full end state. Tests not run.

Shared scratch allocator now returns a borrowed fixed-size byte array instead of `*mut u8`; GB and NES pools use checked `split_at_mut` slices instead of `from_raw_parts_mut`. `load_nes_code` also receives the borrowed array; its linker-symbol copy still needs target-specific raw pointers. NES scratch byte-to-type conversion remains the raw cast. `cargo fmt -p supren-games`, `cargo check -p supren-games --all-targets`, and `git diff --check` pass. Tests not run.

Removed `NES_PACK` from the core-1 runtime and deleted its module; adjusted total task count to 12. Synchronous strip packing keeps pixel output on render completion but shifts work to core 0 and loses asynchronous overlap, a performance risk requiring device measurement. Host `cargo check -p supren-games --all-targets` passes. Firmware `cargo check -Z build-std=core,alloc ...` reaches the binary but fails on existing/configuration issues: no global allocator and `GamesHost: Send` failure in display task. `cargo xtask build-debug` also fails earlier with duplicate `core` lang item. These failures leave linker section sizes and runtime performance unverified. Shared NES scratch cast and linker raw pointers remain.

Moved `NesScratch` into its own typed static in `.bss.nes_scratch`, placed after shared byte arena inside `.gb_session`; linker now asserts NES code ends before that scratch. `take_nes` leases typed static directly, removing NES byte-to-struct raw cast and preserving full byte arena for ROM cache. Added one static-mutable borrow guarded by the existing exclusive atomic lease. `cargo check -p supren-games --all-targets` and `git diff --check` pass. Firmware cannot currently reach link validation because of the errors above, so memory fit and linker assertion remain unverified. Remaining NES raw pointer operations in integration are linker symbol address/copy operations; shared Game Boy/Drone scratch still has its own casts. The previous entry saying NES scratch cast remained is superseded by this change.

Moved `.nes_ramfunc.*` output section from SRAM overlay to XIP Flash, removed `load_nes_code` and its flash-to-RAM raw-pointer copy, and removed obsolete code-loaded hook during scratch acquisition. NES scratch remains typed after shared arena. Preserved `#profile` diagnostics by retaining one linker-symbol address read in `NesLive::set_nes_code_base`; this is the remaining NES-specific raw-pointer expression in integration. Linker asserts Game Boy code ends before typed NES scratch. Host all-target check and diff check pass; firmware link still cannot validate layout because binary check currently fails earlier. Flash execution and frame timing require device measurement; no tests run.

Replaced separate NES scratch static with a `Buffers` union variant containing typed `NesScratch` plus adjacent pool. NES and byte-arena views share existing exclusive lease and arena size; removed extra static RAM and linker scratch section. Removed `set_nes_code_base` raw linker-symbol read; NES `#profile` still reports aggregate Flash share, without function hotspot buckets. `cargo check -p supren-games --all-targets`, `git diff --check`, and `cargo xtask build-debug` pass. Firmware linker confirms `.nes_code` in Flash and total RAM use 428.64/512 KiB (83.72%). Pointer-pattern scan finds none in `supren-nes/src` or `games/src/nes`; remaining `session_scratch.rs` matches belong to Game Boy/Drone views and GB code relocation. Generic `GamePlugin::init_session(*mut Self)` still initializes NES through shared slot machinery, so full integration scope is not yet pointer-free. Device frame-rate impact of XIP execution and synchronous packing remains unmeasured. Earlier entries saying a separate static or one NES diagnostic pointer remained are superseded.

NES integration now overrides `GamePlugin::initialize_session` and writes the constructed session through safe `InPlaceSlot::initialize_value`; generated game dispatch passes `&mut ActiveGame`. Kept generic pointer-based initialization for games using optimized field-wise constructors, and retained `GamesHost::init_in_place` for its large host slot. `cargo check -p supren-games --all-targets` and `cargo xtask build-debug` pass; firmware reports 5.63/8 MB Flash and 428.64/512 KiB RAM. Pointer-pattern scan returns zero matches in `supren-nes/src` and `games/src/nes`; shared scratch hits are Game Boy/Drone-only. Current inventory has 212 Rust files in `supren-nes/src`; none are new files. Git status has 233 changed paths, mostly modified NES emulator sources, one deleted obsolete allocator, and this untracked inventory. Device frame-rate impact of XIP execution and synchronous packing remains unmeasured. Full semantic audit for hidden pointer operations and device performance remains before calling cleanup complete.

Current audit (2026-10-27): replaced PPU palette overlay union with two 16-entry arrays and MMC1 control overlay union with one canonical byte plus bit accessors. Removed PhantomPinned; Nes stores no self-reference, so safe Pin::new/Pin::get_mut replace unchecked pin projections. Removed unnecessary unsafe wrappers from Box-backed test access. Raw-pointer type/API scan, &raw scan, and union scan return zero matches across supren-nes/src; NES adapter scan also returns zero. Reviewed remaining &mut *value and (*value) syntax: those are Box or ordinary-reference reborrows, not raw-pointer dereferences. cargo check -p supren-nes --all-features --all-targets, cargo check -p supren-games --all-targets, cargo fmt --check -p supren-nes -p supren-games, git diff --check, and cargo xtask build-debug pass. No tests run. Unsafe APIs remain for MaybeUninit, mapper callbacks, and firmware section attributes; these do not use raw pointers. Device frame-rate impact of XIP execution and synchronous strip packing remains unmeasured. This audit supersedes earlier entries saying unions, pin-only unsafe projections, or raw pointers remained.
