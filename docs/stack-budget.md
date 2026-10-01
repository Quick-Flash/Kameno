# Task stack budget

Current baseline: core-1 reservation **64 KiB**, release main RAM **258.18 KiB**.
Mario's three manual level-entry save slots and navigable pause menu add
32 bytes to linked main RAM (264,380 B versus 264,348 B). Largest reported
explicit stack frame remains 8,000 bytes. Saves use existing game-data flash
keys; no live actor snapshot or full-game stack copy is retained.
One Mario fault capture is recorded below; complete stress coverage remains pending. Dated sections below record
optimization history; older allocations and recommendations are superseded
by latest core-1 reservation section.

Firmware uses 8 KiB as target maximum for one synchronous function frame.
This limits stack consumed while an async task is being polled. It does not
count future storage or static game state.

Render command buffers use a 12,016-byte statically allocated scratch arena,
serialized by an atomic owner flag. Large `CommandSink<N>` arrays therefore do
not consume task stack. One render call owns arena; nested render calls are not
allowed.

Run:

```sh
cargo xtask build-release
```

Build prints explicit `sub.w sp, sp, ...` reservations, sorted largest first,
and counts frames over 8192 bytes. Report is non-fatal so work can proceed in
small passes. Fix largest application frames first; compiler/runtime frames
and hardware drivers may need separate treatment.

Probe builds retain symbols for mapping report addresses:

```sh
cargo build -Z build-std=core -p supren \
  --target thumbv8m.main-none-eabihf \
  --no-default-features --features board-feather-rp2350 \
  --profile probe-release
```

Then map an address with `llvm-addr2line -fip -e target/thumbv8m.main-none-eabihf/probe-release/supren ADDRESS`.

## Runtime high-water capture

### Mario fault capture, 2026-10-01

Captured both cores during Mario gameplay fault at 275 MHz, using matching
`probe-release` ELF and map. Captured main RAM before reset. This build's
static RAM span is 273,948 bytes; release baseline above uses different features.

| Core | Stack bounds (top exclusive) | Painted margin | Touched span |
| --- | --- | ---: | ---: |
| 0 | `0x20042e1c..0x20080000` | 241,460 bytes | 8,880 bytes |
| 1 | `0x2001f640..0x2002f640` | 41,276 bytes | 24,260 bytes |

Core-1 MSP was `0x2002d7a0`; MSPLIM was `0x2001f640`. Core 0 stopped
in HardFault handler, with CFSR `0x00020000` (INVSTATE), HFSR
`0x40000000`, stacked PC/LR `0x00003c00`, and xPSR `0x68100000`.
Frame starts at `0x2007ef68`; EXC_RETURN is `0xffffffe9`, and FPCAR
`0x2007ef88` identifies lazy floating-point context immediately above basic
frame. Backtrace address `0x10155a44` is HardFault trampoline, adjacent to
waker veneer; symbol proximity does not identify waker as fault cause.

Stack contains Mario HUD/text/rectangle draw return addresses. `0x3c00`
also equals strip buffer byte length. Compared all 52 RAM functions against
ELF and 8,960 bytes of flash covering rectangle/fill code; all matched.
These observations do not identify corrupting instruction or establish
clock instability. Captured paint shows ample margin for this workload;
it does not prove every game or interrupt path safe. Fault remains unresolved.

Local investigation artifacts are `/tmp/supren-mario-fault.elf`,
`/tmp/supren-mario-fault.map`, and `/tmp/supren-mario-core{0,1}.dump`
(probe-rs MessagePack, with decoded `.ram` files). Temporary files are not
durable repository artifacts; retain copies before cleanup or reboot.

### Second Mario fault: warp-zone deletion

Second capture traps at `ActorStore::at` (`0x100b3fb2` in matching
probe-release ELF), called from `Blocks::update` at `0x101064da`.
Basic exception frame at `0x2007dde8` contains actor index R2 = 0,
list length R0 = 0, and ActorStore pointer R1 = `0x2000699c`.
Decoded game state confirms map 2, selected level 2, and warp zone `Some(1)`.

Player's warp-zone path removes actors after update count was captured.
Lua `tg` uses `o=g[n]` followed by `if o`; Rust's unconditional `at(index)`
omitted this guard. Update now uses `get(index)` and skips missing entries,
checking each iteration so actors appended by earlier updates remain visible
under source's captured-count semantics. ActorStore bounds checks remain.
Regression enters warp zone with score popup, explosion, and debris present,
both with and without surviving Goomba. Old lookup reproduces
`actors.rs:95`: length 0, index 0. Fixed lookup passes both cases; surviving
Goomba advances exactly once. Full project tests (including 1,645 game tests),
firmware clippy, and diagnostics build pass.
This identifies second fault's software cause; first invalid-state fault above
remains unproven. Second capture is preserved under
`/tmp/supren-mario-fault2*` before rebuilding.

Core 0 uses `cortex-m-rt/paint-stack`: reset assembly paints unused stack RAM
with `0xcccccccc` before Rust entry. Core 1 paints `SUPREN_CORE1_STACK` with
same value before `spawn_core1`. Neither path paints a running executor stack.
Painting adds boot cost, not recurring IRQ work.

After stress workload, halt **both cores without reset** through debugger.
Capture raw binary dumps using bounds from the exact ELF that was flashed:

- Core 0: `__sheap` (same as `_stack_end`) through `_stack_start`, exclusive.
- Core 1: address of `SUPREN_CORE1_STACK` through address plus symbol size.
  Current size is 65536 bytes; derive bounds again after every build.

With GDB attached and both cores halted, use C expression syntax:

```gdb
set language c
info address __sheap
info address _stack_start
info address SUPREN_CORE1_STACK
dump binary memory /tmp/core0-stack.bin &__sheap &_stack_start
```

For core 1, use numeric bottom/top addresses from matching `memory.map`:
`SUPREN_CORE1_STACK` row gives start and hexadecimal size. Dump with
`dump binary memory /tmp/core1-stack.bin BOTTOM TOP`. Never reuse addresses
from another build. If symbols are stripped, use matching map for core 0 too:
`__euninit` row gives bottom, RAM region end gives top.

Analyze on host:

```sh
cargo xtask stack-high-water /tmp/core0-stack.bin /tmp/core1-stack.bin
```

Tool reports contiguous painted margin and touched span, and fails below
8192-byte margin or for invalid/entirely unused dumps. Save dumps with build
revision and workload notes. Repeat after adding any interrupt priority.

Paint measures overwritten memory, not every stack-pointer reservation.
Unwritten frames or data matching paint can hide usage. Combine with function
frame report, call-chain review, and captured stack pointers; passing paint
check alone does not prove stack safety. Halted capture avoids concurrent reads
of live stack memory and adds no scan latency to ADC IRQs.

## RAM and stack pass, 2026-09-30

Release linker RAM remains 398.81 KiB out of 512 KiB, leaving 113.19 KiB
for core-0 stack. Core-1 stack separately reserves 128 KiB inside linker RAM.
No stack reservation was reduced. Runtime high-water captures and call-chain
review remain required before changing either core's stack budget.

Checkmate hash keys now occupy one immutable 5,716-byte flash table instead
of copies inside every Position. Compile-time generation uses unchanged seeded
RNG sequence; test compares every key against runtime generation. Native
PicoCheckmateLive shrinks from 57,080 to 39,920 bytes. Other games determine
shared active-game storage now; this change leaves embedded total RAM unchanged.

Checkmate random_move reuses resident root_moves instead of constructing local
256-move buffer. Release explicit sp reservation falls from 12,608 to 6,464
bytes, saving 6 KiB. Prologue also pushes 36 bytes and subtracts another 4 bytes;
6,504 bytes precede callees. RNG/move sequence and subsequent normal search pass
regression test. Oversized explicit reservations fall from ten to nine.

Mario audio reset copies initial memory into existing storage and clears voice
fields in place. Reset test compares memory and subsequent PCM against fresh
player. No measured reduction in largest audio frame; do not count this as
system RAM or stack saving.

Remaining release frames above 8 KiB:

| Function | Explicit reservation |
| --- | ---: |
| Audio SD-client task poll | 24,704 B |
| SD-card task body | 15,744 B |
| HotWax session initialization | 13,760 B |
| Bluetooth task poll | 11,712 B |
| SD filesystem initialization | 11,136 B |
| HotWax tick | 9,728 B |
| JustOneBoss player_get_hurt | 9,664 B |
| JustOneBoss start_game | 9,344 B |
| USB dispatch_request | 8,576 B |

Next stack target: PCM replies currently move 2,048-byte payloads through SD
reply ring and nested futures. Review ownership and copies before changing
buffer layout. Next RAM targets: shared active-game state and live task future
storage. Large fixed allocations include 128 KiB core-1 stack, 36,888-byte
INK buffer, 28,016-byte render scratch, two 15,360-byte display strip buffers,
12,540-byte glyph cache, and 8,208-byte audio chunk pool. Buffer reductions need
bounds or workload evidence; sizes above alone do not establish excess capacity.

Checks: 1,622 game tests, complete xtask test suite, release build, clippy,
format, and license checks pass. Firmware rebuilt; no firmware flashed.

## PCM ownership pass, 2026-09-30

Release RAM falls from 398.81 to 393.20 KiB, saving 5.61 KiB. Core-0 stack
margin rises to 118.80 KiB; core-1 reserve remains 128 KiB. Largest explicit
stack reservation falls from 24,704 to 13,760 bytes. No core stack was resized.

SD playback replies move one non-cloneable PcmBuffer handle instead of copying
2,048-byte PcmBytes into ring entries and async futures. One aligned static
buffer supports existing one-read-at-a-time protocol. Atomic acquire grants
exclusive ownership; SD fills buffer directly, audio decoder reads it, and
Drop releases it. Read errors, rejected replies, and cancelled futures release
same lease. Borrowed slices cannot outlive handle. SPSC queue transfers ownership
between tasks; buffers and audio chunk counts keep original capacity.

Reply ring falls from 4,124 to 284 bytes; new PCM storage occupies 2,048 bytes.
Additional RAM saving comes from smaller live task futures. Four-byte alignment
and 2,048-byte multi-sector reads remain unchanged.

| Function | Previous reservation | Current reservation |
| --- | ---: | ---: |
| Audio SD-client task poll | 24,704 B | 13,120 B |
| SD-card task body | 15,744 B | 13,696 B |
| HotWax session initialization | 13,760 B | 13,760 B |
| USB dispatch_request | 8,576 B | 8,512 B |

Nine reservations still exceed 8 KiB. HotWax initialization now leads report,
followed by SD task and audio task. These figures exclude pushed registers,
callee frames, interrupt nesting, and runtime high-water measurement.

Host service test covers exclusive lease acquisition, aligned address reuse,
rejected full-queue replies, two full decoded PCM chunks remaining intact after
buffer reuse, and cancellation while third PCM reply waits for chunk capacity.
Existing EOF, stale generation, SD failure, shuffle, and playback controls pass.
Complete xtask test suite (including 1,622 game tests), clippy on both firmware
transport variants, release build, format, and license checks pass. Firmware
rebuilt; no firmware flashed.

## HotWax initialization and restart pass, 2026-09-30

HotWax initializes framebuffer, map, flame entries, cached framebuffer, and
particle slots directly in their final fields. Typed per-entry writes preserve
Option validity; only IndexedFb's all-u8 storage uses zero-byte initialization.
No array capacity changes. Restart reuses init_from_rom with current RNG;
removed duplicate initializer that took large map/table values by value.

Release SessionSlot<HotWaxLive>::initialize explicit reservation falls from
13,760 bytes to 4 bytes. HotWax tick falls from 9,728 bytes to two small
reservations totaling 28 bytes. Tick additionally saves registers and VFP state.
Shared init_from_rom reserves 6,336 + 4 bytes, plus register pushes. These are
individual frames, not complete call-chain high-water measurements; constructors
still call table builders and restart still calls game start.

Firmware RAM remains 393.20 KiB. Largest explicit reservation is SD task at
13,696 bytes. Eight reservations exceed 8 KiB; current output includes
GamesHost::handle_input_block_dude at 12,480 bytes, which was absent from previous
oversized list. Record all compiled frames after each change; optimizer choices
can shift costs outside edited functions. BlockDude input becomes next game
stack target. Core stack sizes remain unchanged.

Poisoned-storage test verifies valid session initialization and rendering.
Restart test compares original map/table construction, carried RNG state, and
30 frames of rendered pixels. Existing in-place constructor comparison and all
HotWax/game tests pass. Complete xtask test suite includes 1,624 game tests;
release build, clippy, format, license checks, and diff whitespace checks pass.
Firmware rebuilt; no firmware flashed.

## Mario audio and BlockDude history pass, 2026-09-30

Release RAM falls from 393.20 to 391.17 KiB, saving 2.03 KiB. Core-0 remaining
stack region is 120.83 KiB; core-1 reserve remains 128 KiB. Six explicit frame
reservations exceed 8 KiB, down from eight. Largest remains SD task at 13,696 B.

Mario AudioMemory stores only source-written bytes: 76 pattern bytes, 32 music
records of 68 bytes (including all hurry-speed pokes), and four 68-byte effect
records. Storage falls from 4,608 to 2,524 bytes. Pattern tail and sound records
32..59 read unchanged initial flash bytes. Compile-time checks validate every
track payload fits mutable ranges; partial source writes retain previous tails.
No cart/audio assets changed. Lua oracle hashes reconstructed full 4,608-byte
address space for all 6,435 command cases; hashes remain identical.

Audio SD-client poll explicit reservation falls from 13,120 to 6,592 B, plus
28-byte small reservation and saved registers. This is an individual function
frame, not maximum complete call-chain/interrupt use.

BlockDude Snapshot coordinates use i8 instead of i16: signed values cover all
29x19 board cells, and checked conversion rejects values outside range. Live
coordinates remain i16. Snapshot shrinks from 8 to 6 bytes, reducing each Step
by four bytes and full 512-entry undo array by 2,048 bytes. Undo capacity stays
512; moves, orientation, held block, map edits, undo/redo logic remain unchanged.
Current GamesHost::handle_input_block_dude prologue reserves 1,788 B instead of
12,480 B; callees/register saves remain additional costs. Shared active-game
storage means BlockDude resident saving does not separately reduce linker RAM.

Remaining explicit frames above 8 KiB: SD task 13,696 B, Bluetooth poll
11,712 B, filesystem initialization 11,136 B, JustOneBoss player_get_hurt
9,664 B, JustOneBoss start_game 9,344 B, USB dispatch_request 8,512 B.
Next audit: SD task file-operation buffers and reply copies.

Complete xtask test suite includes 1,624 passing game tests, source audio hashes,
PCM playback/reset tests, and existing BlockDude undo/redo tests. Release build,
clippy, format, license checks, and diff whitespace checks pass. Firmware rebuilt;
no firmware flashed. Core stacks remain unchanged pending runtime measurements.

## Directory reply ownership pass, 2026-09-30

Release RAM falls from 391.17 to 385.31 KiB, saving 5.86 KiB. Core-0 stack
region grows to 126.69 KiB; core-1 remains 128 KiB. Four explicit reservations
remain above 8 KiB, down from six. Largest is Bluetooth poll at 11,712 B.

FileOpReply::List carries non-cloneable FileEntries owner instead of copying
32-entry Vec through signals, async return values, and dispatcher futures.
Two fixed slots preserve simultaneous USB and Music listings. Atomic acquisition
and Drop protect exclusive slot ownership; borrowed slices cannot outlive owner.
List capacity, entry format, pagination, USB encoding, and Music filters remain
unchanged. No heap or production std introduced.

SD clears stale reply signal for corresponding stream before serving new work.
One dispatcher per stream issues no next request until previous processing ends
or is cancelled. Clearing pending stale values therefore returns old slot before
next list build; actively held consumer data stays owned. Signal reset retains
registered current waiter. These contracts permit two slots without requiring
extra buffers for cancellation/reconnection. Failed list construction and
cancelled consumers return slots via Drop.

SD task explicit reservation falls from 13,696 to 6,912 B. USB dispatch_request
falls from 8,512 to 4,052 B (`subw` prologue), plus saved registers/callees.
Remaining oversized reservations: Bluetooth poll 11,712 B, filesystem init
11,136 B, JustOneBoss player_get_hurt 9,664 B, start_game 9,344 B. These are
function frames, not complete runtime high-water measurements. Core reserves
remain unchanged. Next audit: Bluetooth initialization and filesystem startup.

Host integration checks two full lists coexist; third acquisition fails;
resetting stale USB reply returns only its slot; Music entry metadata/names stay
intact; reuse clears list length; cancelled consumer releases buffer; and reset
preserves current waiter's wake notification. Existing stale request-ID and
playback tests pass. Complete xtask test suite includes 1,624 passing game tests.
Release build, clippy, format, licenses, and diff whitespace checks pass.
Firmware rebuilt; no firmware flashed.

## Bluetooth initialization and chess move storage pass, 2026-09-30

Release RAM falls from 385.31 to 385.20 KiB. Core-0 remaining stack region is
126.80 KiB; core-1 reserve stays 128 KiB. Three explicit reservations exceed
8 KiB: filesystem initialization 11,136 B, JustOneBoss player_get_hurt 9,664 B,
and start_game 9,344 B. These measurements describe individual frames only.

CYW43 State now uses const-initialized static storage instead of passing its
11 KiB constructor value through StaticCell::init at runtime. Private static
mut storage permits ConstStaticCell acquisition without declaring State Send.
Only boot-pinned Bluetooth task accesses the cell; take enforces single
acquisition, and state/runner remain on core 0. Bluetooth poll explicit stack
reservation falls from 11,712 to 308 B, plus 36 B of saved registers and callees.

Chess Move stores mailbox square numbers as u8 instead of usize. All 120
mailbox squares fit; checked conversion at move creation rejects overflow.
Index/arithmetic accessors convert back to usize, preserving existing callers.
Embedded move record shrinks from 24 to 16 B. Each unchanged 256-entry search
move list therefore saves 2,048 B; history, root list, and PV entries also shrink.
Shared active-game storage means these resident savings do not separately
reduce linker RAM. Move ordering, RNG use, search depth, and capacities stay
unchanged. Existing game/search/undo tests pass.

Current release alpha-beta prologue uses 4,224 B total (4,160 + 28 explicit
reservation, 36 register saves); quiescence uses 4,208 B (4,160 + 12 + 36).
Each recursive call adds another frame. Quiescence continues capture search
beyond configured alpha-beta depth; time/node checks are not a proven bound on
simultaneous call depth. Thus largest single frame cannot establish core-1
stack requirement. 64 KiB is a future validation target, not a safe current
setting; 32 KiB has no supporting evidence. Keep 128 KiB until recursive paths
and conservative constructor estimates are resolved, then combine call-chain
analysis with hardware high-water measurements under maximum difficulty and
capture-heavy positions, including interrupt margin. Current 128 KiB reserve
is not itself a proof of worst-case sufficiency.

Complete xtask tests include 1,624 passing game tests. Release build, clippy,
format, license checks, and diff whitespace checks pass. Firmware rebuilt;
no firmware flashed. Core stack sizes remain unchanged.

## Nonrecursive chess and game reset pass, 2026-09-30

Release RAM falls from 385.20 to 384.91 KiB; core-0 remaining stack region is
127.09 KiB. Core-1 reserve remains 128 KiB. Only filesystem initialization has
an explicit reservation above 8 KiB (11,136 B). FissureBlade physics reserves
exactly 8,192 B. These are individual reservations, not full call chains.

Production chess alpha-beta and quiescence now run in one explicit loop.
Persistent frames hold score windows, pending/best moves, original PV/castling
state, and byte-sized move-order permutations. One local 256-entry move list
serves all depths. Returning from a child regenerates parent's original legal
moves and applies saved PV award; stored permutation preserves every prior
swap and RNG tie-break. Regeneration preserves source ply counter (source undo
does not decrement it) and current castling state. Beta cutoffs, leaf accounting,
avoid-move behavior, and make/undo order match previous algorithm.

Each frame is 306 B, with capacity 38: supported Expert depth is 5; classic
game starts with 32 pieces; promotion does not add pieces; each quiescence move
captures one piece. Frame storage is 11,628 B plus Vec length, inside existing
shared active-game storage. Chess still fits below largest game, so no separate
RAM allocation grows. Unsupported search depths above 5 are explicitly rejected.
Old recursive implementation remains compiled only for host tests.

Release search frame is now constant 5,008 B total (4,960 + 12 explicit
reservations and 36 register saves), instead of roughly 4.1 KiB per recursive
call. Stable in-place legal-move filtering removes second 256-entry list;
purgebadmoves now reserves 12 B plus 36 register saves. Root initialization
reserves 20 B plus 36 saves; processing root move reserves 76 B plus 36 saves.
Regenerating parent moves adds CPU work. Fixed-node-budget comparisons prove
algorithm equivalence; elapsed-time budget can stop at different nodes, so
hardware timing/responsiveness still needs measurement.

JustOneBoss resets promise slots and waiting list in place instead of replacing
9 KiB pool. Hurt handling explicit reservation falls from 9,664 to 468 B;
start_game falls from 9,344 to 156 B, each plus 36 register saves/callees.

BlockDude history uses existing heapless::Vec with unchanged 512-step capacity.
Only recorded entries are initialized. New action truncates redo tail before
append; full history shifts oldest entry out, preserving prior behavior.
Constant blank game is assigned to Option before loading level in place.
Startup's 9,216-byte initialized-array temporary disappears: start_game uses
32 B register saves with no explicit reservation; host input handler reserves
116 B plus 36 saves. No heap, production std, or reduced capacities introduced.

Recursive-oracle tests compare scores, complete board/undo state, all PV entries,
RNG sequence, node counts, and leaf counters at depths 0..5, varied budgets and
windows, seeded legal positions, captures, promotion, avoidance, and fifty-move
termination. History test covers 512-step rollover, complete undo/redo, branching,
and level reset. Complete xtask suite includes 1,627 passing game tests. Release,
clippy, format, licenses, and diff whitespace checks pass. Firmware not flashed.

Recursion no longer blocks a smaller core-1 stack. Conservative constructor
estimates and runtime high-water validation remain before reducing reserve;
largest single frame still cannot establish a safe complete stack size.

## Ink scratch overlay and glyph packing pass, 2026-10-01

Release RAM falls from 384.91 to 371.74 KiB, saving 13.17 KiB. Core-0 remaining
stack region is 140.26 KiB. Core-1 reserve remains 128 KiB. Only filesystem
initialization reserves more than 8 KiB explicitly (11,136 B).

Ink simulation scratch and cached render colors share one 9,216-byte union.
Simulation completes before colors are regenerated; render borrows cannot
coexist with mutable simulation access. Every view consists of fully initialized
32-bit scalar bits, valid as either f32 or i32. Curl, velocity advection,
divergence/Jacobi destinations, and dye advection write each used scratch cell
before reading it. Color generation overwrites all channels before rendering.
Pressure, velocity, dye, grid dimensions, interpolation precision, and update
math remain unchanged. Ink shrinks from 36,888 to 27,672 B.

Baseline hashes were captured from separate-buffer implementation before
applying overlay. Regression checks exact simulation f32 bits and all 240x320
RGB565 pixels at eight checkpoints: cold construction, reset, moving nozzles,
64 simulation frames with mixed time steps, and reset during movement. All hashes
match. Tests add no production std or heap use.

Glyph coverage packs a 10x20 box into 25 bytes instead of 20 u16 rows. Glyph
shrinks from 44 to 28 B; three-font cache falls from 12,540 to 7,980 B, saving
4,560 B. All 95 printable characters of each UI font (6x10, 9x15, 10x20) fit
and retain exact source-decoded ink coverage. No glyph eviction or font/character
slot reductions. Wider boxes keep existing uncached fallback. Drawing extracts
10-bit row masks from packed bytes; existing cold/warm pixel comparisons and
stitched strip tests pass. Compiler changes to task storage account for difference
between individual buffer savings and total linker-RAM reduction.

FissureBlade physics borrows immutable live map instead of copying all 8,192 B
before updating disjoint entity pool. Physics cannot change map during this pass,
so behavior and ordering remain unchanged. Release explicit reservation falls
from 8,192 to 36 B, plus integer/VFP saves and callees. No capacity reductions.

Constructor inspection confirms largest in-place session wrappers have small
individual prologues while default SESSION_ENTRY_STACK_BYTES still charges twice
resident size. Wrapper prologue alone cannot bound nested initialization calls;
keep conservative estimates until full constructor chains are assessed. Core
reserves remain unchanged pending complete bounds and hardware high-water data.

Complete xtask tests pass (1,627 games, 108 core unit tests, 41 render tests, plus
integration/protocol/runtime suites). Release build, clippy for both firmware
transports and host crates, format, licenses, and diff whitespace checks pass.
Firmware rebuilt; not flashed. Next targets: constructor call-chain bounds and
remaining filesystem initialization spill.

## Immutable tile cache, fire packing, and trail initialization, 2026-10-01

Release RAM falls from 371.74 to 369.96 KiB, saving 1.78 KiB. Core-0 remaining
stack region is 142.04 KiB; core-1 reserve remains 128 KiB. Shared game storage
is sized for largest session, so individual game savings do not add directly to
linker RAM savings.

FissureBlade reads original special sprites and their presence directly from
immutable ROM. Removes 8,192-byte sprite duplicate and 1,024-byte presence bitmap;
mutable live map and background replacement remain unchanged. Exhaustive test
checks all 8,192 original cache results, filled live cells, and cache results
after live edits. Resident session shrinks by 9,216 B.

HotWax stores four exact f32 fire-direction values with one presence mask instead
of four Option<f32> discriminants. BurnCell shrinks from 36 to 24 B; live and
snapshot arrays retain 180 cells each, saving 4,320 B. All 16 presence masks,
updates, signed zero, infinity, and NaN payload bits survive unchanged. Existing
fire, gravity, and rendering tests pass. No precision or capacity reductions.

UncleWorm trail uses existing heapless::Vec with unchanged 1,024-point capacity.
First circuit initializes successive ring slots; subsequent circuits overwrite
initialized slots. Reset initializes only starting point. Coordinates, ring
indexing, active length, and movement remain unchanged. Test covers initial
fill, two ring wraps, every retained point, and reset. Release host input
handler's largest explicit reservation falls from 9,024 to 4,480 B. Current
prologue also reserves 20 B and saves 36 B of registers, totaling 4,536 B before
callees. Vec adds one length word to resident game; no heap or production std.

Filesystem mounting helper experiment increased startup reservation from 11,136
to 13,696 B and was reverted. Final release has only one explicit reservation
over 8 KiB: existing 11,136-byte filesystem startup. Individual frames still do
not establish complete task call-chain bounds; stack reserves remain unchanged
pending hardware high-water measurements and constructor-chain assessment.

Complete xtask suite passes: 1,630 game tests, 108 core unit tests, 41 render
tests, plus integration/protocol/runtime suites. Release, clippy, format,
licenses, and diff whitespace checks pass. Firmware rebuilt; not flashed.

## Controls panel batching pass, 2026-10-01

Release RAM falls from 369.96 to 364.10 KiB, saving 6,000 B (5.86 KiB).
Shared renderer scratch falls from 28,016 to 22,016 B. Core-0 remaining stack
region is 147.90 KiB; core-1 reserve remains 128 KiB.

BlockDude controls header and five rows now render as six consecutive batches,
using existing draw functions and preserving command/pixel order. Each part has
400-command capacity; count test checks header and every row and proves sum
matches original whole-panel count. Shared arena now holds 1,100 commands,
matching remaining largest production batch, Minesweeper overlay. Compile-time
assertion continues rejecting callers whose batch capacity exceeds arena.
No text, pixels, game capacities, display strip sizes, or numeric precision change.

Existing complete-frame comparisons match original direct rendering. New test
also compares every RGB565 byte of 7-row and 32-row strips against original full
frame, including final partial strip. Splitting adds five short scratch-lock
acquisitions per controls draw; emitted commands and raster work remain same.
Hardware frame timing has not been measured for this change.

Release stack report still has one explicit reservation over 8 KiB: filesystem
startup at 11,136 B. Largest individual frame does not bound full call chain;
stack reserves remain unchanged. Complete xtask suite passes, including 1,631
game tests, 108 core unit tests, and 41 render tests. Release build, clippy,
format, licenses, and diff whitespace checks pass. Firmware rebuilt; not flashed.

## Direct initialization and smaller render batches, 2026-10-01

Release RAM falls from 364.10 to 355.32 KiB, saving 8.78 KiB in this pass.
Core-0 remaining stack region is 156.68 KiB; core-1 reserve remains 128 KiB.
Shared renderer scratch falls from 22,016 to 14,016 B (1,100 to 700 commands).
Largest remaining production batch is Snake's 700-command panel. Compile-time
capacity checks remain active.

BlockDude HUD and Minesweeper, UncleWorm, and legacy 2048 end overlays now use
separate consecutive batches for their existing text/panel parts. BlockDude
solved panel capacity falls to 600, with exhaustive u16 counter tests bounding
actual demand. Original command order and full-frame pixels remain unchanged;
Minesweeper and UncleWorm also match 7-row and 32-row strip rendering, including
partial final strips. Extra short scratch-lock acquisitions replace oversized
whole-panel batches; hardware timing has not been measured.

Mario draw snapshots retain every nonvelocity actor field, omitting dx/dy that
drawing never reads. Live actors, capacities, and numeric precision remain
unchanged. DrawActor is 32 B instead of Actor's 40 B; DrawFrame shrinks by 976 B.
Raw-field round trips and actor-render pixel comparisons cover actor definitions,
draw kinds, animation ages, flips, fractional positions, and camera offsets.
Capture's explicit reservation falls from 5,248 to 4,288 B. Current prologue also
reserves 4 B and saves 36 B of registers: 4,328 B before callees.

SD sector cache/driver now has one StaticCell owner. Startup moves its exclusive
reference through partition/FAT wrappers, avoiding whole-storage copies through
mount futures. Sole SD service still owns filesystem access. Net static cost of
this ownership change is 32 B; former 11,136-byte initialization reservation
disappears. Final merged SD task poll explicitly reserves 8,000 B plus 20 B and
36 B saved registers: 8,056 B before callees. Mount/error handling and 512-byte
sector cache capacity remain unchanged. Hardware mounting has not been exercised.

Minesweeper cascade replaces 5,000-byte coordinate queue with 400-byte pending
bitset. All 50 x 50 cells remain supported. Cells are marked before enqueueing;
only internal visitation order changes, with no intermediate rendering, audio,
or RNG effects. Original BFS oracle matches every cell and revealed count across
64 maximum-size boards, flags, and corner/center starts, including empty board.
Reveal's explicit reservation falls from 5,056 to 444 B; saved registers add
36 B, totaling 480 B before callees. No new resident scratch storage.

HotWax circle and piece tables initialize directly in destination storage, then
run existing population algorithms. Valid field values are written before whole
references form. Piece bounds use exact u8 coordinates (0..=3), saving 544 B of
session storage. Poisoned-destination tests compare all table fields and mutated
sprite flags against returned builders. Initialization reservation falls from
6,336 to 804 B, plus 36 B registers. Circle/piece population prologues total
120/168 B before their callees; these are nested costs, not whole-chain bounds.

Game audio initializes directly in its final future storage. Mario audio ROM
bytes and voice defaults are written before borrowing initialized mixer; no new
static mixer or heap allocation. Compile-time needs_drop assertion enforces
cancellation safety of MaybeUninit storage. Poisoned mixer matches default
initialization across multiple games' commands, mixed PCM chunks, and active
voice states. Former 6,912-byte startup reservation disappears.

Blood Moon copies constant blank session directly from ROM, then applies dynamic
save slots. Poisoned initialization matches normal construction over 64 input,
tick, rendering, save-state, and audio frames. Former 5,568-byte reservation
disappears; session initialization wrapper now saves 24 B of registers without
local stack reservation. Lazy entity-pool experiment increased startup frame and
was reverted; existing fixed 48-entity array remains.

Directory name length uses u8 under compile-time 64-byte name bound; two existing
32-entry slots save 256 B. Flash request length uses u16 under compile-time
payload-size bound; existing eight-entry queue saves 32 B. Payloads, capacities,
serialization, and rejection behavior remain unchanged.

Final release report has no explicit reservation over 8 KiB; largest is SD poll
at 8,000 B. Complete task call chains, scheduler/interrupt nesting, and physical
core migrations remain unbounded by this individual-frame report. Core-1 reserve
must not shrink based solely on these results. Hardware stack high-water capture
is next substantial low-impact savings opportunity. Display's two 32-row DMA
buffers retain measured throughput advantage; audio chunks retain current
service capacity. Further reductions there, ink precision, game capacities, or
more elaborate packing require separate performance/behavior tradeoff decisions.

Complete xtask suite passes: 1,640 game tests, 108 core unit tests, 41 render
tests, plus integration/protocol/runtime suites. Release, clippy, format,
licenses, and diff whitespace checks pass. Firmware rebuilt; not flashed.

## Glyph bounds, list staging, and DMA alignment, 2026-10-01

Final main-RAM footprint is 357,524 B (349.14 KiB), including allocation gaps
and unchanged 128 KiB core-1 reserve. Core-0 remaining stack region is
166,764 B (162.86 KiB), measured from __euninit = 0x20057494 to RAM end.
Memory reporting now counts allocated RAM span instead of summing section sizes:
alignment holes before/between sections cannot extend contiguous core-0 stack.
Historical reported RAM/free-stack figures may omit those holes and should not
be treated as exact physical bounds. New parser regression covers both leading
and inter-section gaps without counting nested symbols twice.

All 95 printable glyphs across three UI fonts have at most 9 x 15 pixels of
ink, excluding empty font-cell margins. Exhaustive original-font decode and
coverage comparisons prove new box fits every glyph without fallback. Glyph
shrinks from 28 to 20 B; 285-glyph cache falls from 7,980 to 5,700 B, saving
2,280 B. Font advances, bearings, baselines, cache capacity, and pixels remain
unchanged. Existing full-frame/strip reference comparisons pass.

Snake panel, score label, and numeric score now render in separate consecutive
batches. Label/number positioning uses same font metrics and center offset as
original Text, with label drawing returning exact numeric start position.
Ten repeated digits of every value bound numeric batch over full u32 range;
complete pixels and 7/32-row strips match original direct rendering. Separate
batches avoid old whole-line overflow on oversized score strings. UncleWorm HUD
also splits after score, retaining level/best draw order. Bounds cover full u32
scores and u16 levels; pixel tests include maximum counters. Shared arena falls
from 700 to 600 commands, saving 2,000 B (14,016 to 12,016 B). Extra short lock
acquisitions and font measurements have not been timed on hardware.

Music refresh copies filtered directory entries directly into renderer storage
through iterator; removes 2,080-byte names/lengths staging arrays. Profile refresh
copies each loaded name directly while renderer is exclusively borrowed, removing
1,024-byte staging table. No frame exposes partially refreshed names between
loads. Empty/error lists clear stale entries; track ordering, extension filtering,
32-track capacity, and all 64 profile labels remain unchanged. Tests cover capped
iterator, shrinking/empty lists, stale names, and zero-padded/truncated profiles.

Stick trail stores full 32-bit sequence as four bytes, removing two padding
bytes per point. Two ring indices use bounded u8 values; compile-time assertion
guards unchanged 64-point capacity. TrailPoint shrinks from 8 to 6 B, Trail from
528 to 392 B on firmware (two trails save 272 B). Regression checks every point
over three complete ring circuits, full clock values across u32 rollover, and
fade expiry. No coordinate/time precision change. Display task pool shrinks from
59,920 to 58,640 B across staging/trail changes; individual savings overlap async
future storage and must not be summed naively.

I2S ring remains 512 words / 2,048 B, aligned to unchanged DMA wrap boundary.
Dedicated NOLOAD section at main-RAM origin removes alignment demand from .bss.
Existing audio owner clears whole ring before first DMA start and each subsequent
stream/rebuffer; no dependency on reset zeroing. Linker assertions enforce first
RAM address and exact ring size; type assertions retain size/alignment checks.
Measured physical span falls from 360,732 to 357,524 B for this placement alone,
recovering 3,208 B (3.13 KiB) of padding. Service intervals and audio capacities
remain unchanged. Release ELF confirms ring at 0x20000000, .data at 0x20000800,
and .bss alignment reduced from 2,048 to 32 B. Hardware playback not exercised.

Largest explicit reservation remains SD poll at 8,000 B; complete prologue is
8,056 B before callees. Display poll reserves 3,168 + 4 B and saves 36 B integer
and 16 B floating-point registers, totaling 3,224 B before callees. Individual
frames do not bound nested calls, IRQs, or migrations. Core-1 reserve stays
128 KiB pending hardware high-water validation. Remaining large resident costs
are active game pool, ink fields, display DMA buffers, radio driver, and audio
chunks; reducing their capacities/precision or changing service behavior needs
separate tradeoff decisions.

Complete xtask suite passes: 1,642 game tests, 111 core unit tests, 41 render
tests, 25 build-tool tests, plus integration/protocol/runtime suites. Release,
clippy, format, licenses, and diff whitespace checks pass. Rebuilt, not flashed.


## Ink/game overlay and static stack analysis, 2026-10-01

Release main-RAM span drops from **357,524 B (349.14 KiB)** to
**330,012 B (322.28 KiB)**, recovering **27,512 B (26.87 KiB)**.
Core-0 remaining stack space becomes 194,276 B (189.72 KiB). Core-1 reserve
remains 131,072 B. These figures include alignment gaps and core-1 reservation.

Ink's 27,672-byte simulation now occupies `ActiveGame::Ink` inside existing
largest-game storage. Display task pool remains 58,640 B. Enum reserves largest
variant throughout its lifetime; saving comes from removing separate static,
not resizing enum at runtime. Persisted options/scores/saves stay outside active
storage. Game session survives navigation menu; stick-page entry drops session,
initializes Ink in place, then resets simulation. Ink survives successive stick
frames and resets on page reentry. Core's previous Ink import path reexports
implementation from games crate; firmware stays `no_std`.

Tests cover initialization over poisoned memory, original simulation/pixel
hashes, every game's first rendered frame after Ink storage reuse, round trips
back to Ink, nonzero scores/progress and pending writes, and renderer page
transitions. Release explicit reservation maximum is 7,904 B. This scanner
still omits pushes, small reservations, callees, and interrupt nesting.

### Retired call-graph experiment

Dirbaio's cargo-call-stack fork was evaluated during this RAM/stack pass.
LLVM 22 compatibility required a local patch, and graph still contained
unresolved indirect calls, assembly paths, and cycles. Experiment helped find
optimization candidates but did not establish a complete stack bound.

Experimental runner and patch have been removed to avoid maintaining an
analyzer fork. Normal build frame reports and reset-painted runtime stacks
remain available. `cargo xtask stack-high-water` checks halted-target dumps
using Rust host tooling; no Python or patched LLVM analyzer is required.
Use exact flashed ELF bounds, workload coverage, and interrupt/call-chain
review together when assessing stack reservations.

## Screen ownership and concrete stack audit, 2026-10-01

Current screen storage belongs to UI renderer:

```text
UiRenderer
  game_data: GameDataStore       # persisted options, scores, saves, pending writes
  screen_session: ScreenSession
    Empty
    Game(InPlaceSlot<GamesHost>) # live game only
    Ink(InPlaceSlot<Ink>)        # background, not game
```

`GamesHost` has no Ink variant or persisted data. `GameDataStore` survives
screen switches. Generic `InPlaceSlot<T>` owns initialization/drop safety;
new screen variants and their contents initialize directly at final address.
This avoids creating whole enum/session stack temporaries. Menu retains live
game for resume; leaving game for Stick Inputs reuses storage for Ink.
Tests render all twenty games after Ink reuse and check pending persistence,
resume/reentry, Ink pixel output, and initialized/uninitialized slot drop.

Screen refactor release RAM is 329,884 B (322.15 KiB), versus 330,012 B
before refactor. Core-1 reservation remains 128 KiB inside this total.
Current analysis reports Ink entry local frame 16 B and direct chain 48 B;
game entry wrapper local frame 64 B.

### What unresolved paths actually mean

Latest graph: 1,519 nodes, fourteen unknown leaves, 412 propagated uncertain
chain estimates, six cycles. Unknown leaves are synthetic indirect targets,
not hundreds of missing functions. `analysis.txt` now lists each signature
and immediate callers so uncertainty can be audited concretely.

| Callback family | Concrete source and remaining limitation |
| --- | --- |
| Task polling | `TaskStorage<F>::poll` stored in task header; executor runs one task at a time. Same `void(ptr)` signature also used by wakers/drop handlers, so raw graph invents reentrant task paths. |
| Waker clone/wake/drop | Embassy waker vtable and waitqueue registration. Wake queues task and pends executor; it does not synchronously poll thread task. Typed vtable provenance still needs graph resolution. |
| USB handlers | Registered `Handler` trait vtables for bus/control callbacks; signature matching supplies unrelated functions with same ABI. |
| Formatting/settings | `fmt::Write`/`Display` vtables and generated setting descriptor callback tables. Concrete implementations are in ELF; signature matching cannot distinguish their domains. |
| Flash ROM callbacks | `write_flash_inner` receives ROM lookup table and boot-RAM XIP thunk. Code outside ELF remains genuinely unknown. Vendor `flash::in_ram` checks CPUID and rejects core 1; storage future is non-Send. ROM callbacks therefore do not add to core-1 normal task chain. |

ROM `void()` signature currently admits `Reset` from vector table, creating
false cycle through boot, task spawning, and executor. That edge is graph
artifact, not possible reset call from flash operation. No source-audited
edge has been silently removed from raw graph, and ROM stack has not been
assigned zero. Address-taking filter reduced original large cycle from 301
to 235 nodes; per-callback provenance remains needed for automatic bounds.

All nine previously unresolved inline-assembly sites in this build contain
only exact `sev`, `wfe`, or `dsb`/`isb` templates. These neither adjust SP nor
call functions. Other assembly remains uncertain by default.

### Recursion and interrupt audit

| Cycle | Concrete bound or resolution |
| --- | --- |
| Promise cancellation | Replaced recursion with sixteen-byte pending bitset. Local compiler frame 84 B, whole analyzed chain 84 B. Previous worst-depth allowance was 129 × 80 = 10,320 B. Cancellation modifies flags only; traversal order has no observable actions. Full-pool cyclic-link regression preserves unrelated component. |
| Promise completion | Marks finished before following links. `start` handles only Noop/Wait here and allocates no slots. At most 128 productive visits plus terminal guard; 129 × 72 = 9,288 B in recursive completion frames, before enclosing game/executor/IRQ costs. |
| Hot Wax `check_move` | Recursive calls set `rec=true`; recursive branch only runs with `rec=false`. At most two 56 B frames. |
| Celeste 2 checkpoint creation | Checkpoint initializer creates Player; Player initializer never creates Checkpoint. Finite extra creation level. |
| Fissure ending montage | Checked all seven montage rooms in embedded `tilemap.bin`: none contains ending trigger tile 63. Room events therefore cannot recursively restart montage. Bound depends on current map. |
| String split `next_back` | Core source sets `allow_trailing_empty=true` before self-call. One recursive extra frame, then ordinary search. Native assembly confirms flag write before `bl`. |
| Executor/ROM aggregate | False cycles from incompatible callback domains described above; raw aggregate has no physical interpretation. |

IRQ audit: ADC software executor runs on core 1 at P1 and polls ADC sampler
only. DMA and GPIO IRQs use P3; other enabled handlers retain P0 where no
priority override is set. Thread → P3 → P1 → P0 is possible nesting;
equal-priority handlers do not preempt each other. Add software handler and
callee frames plus hardware exception frames for each nesting level.
Basic exception frame is 32 B; FP extension adds 72 B plus possible alignment.
SIO pause IRQ disables interrupts while waiting for core-0 flash operation;
it does not run flash ROM calls on core 1. Fault/NMI recovery is separate from
normal IRQ budget; this audit does not claim recoverable stack exhaustion.

### Engineering estimate, not proved bound

Direct-edge path sums from current metadata (stop at indirect callback nodes,
so these omit callbacks and are not complete bounds):

| Path | Frames counted |
| --- | ---: |
| Display poll → Checkmate tick → update_game → update_human → begin_move_animation → memcpy | 16,756 B |
| SD task poll → filesystem/block adapter/SPI stack | 15,696 B |
| CYW43 runner poll → IRQ/read/status path | 4,948 B |
| ADC sampler poll → adc_poll_once → memcpy | 1,212 B |

Task paths are alternatives; add peak task path to executor, actual callback,
IRQ nesting and exception overhead, not every task's stack sum. Promise
completion depth is separate candidate beneath display and must be included
when selecting peak. A **32–40 KiB working estimate** allows roughly 16–24 KiB
for foreground chain/finite recursion, up to 8 KiB for executor/callback/IRQ
allowance, and rounding margin. Allowances are engineering estimates; they
are not all derived static maxima. **64 KiB is practical next hardware-test
allocation**, providing 24–32 KiB beyond estimated peak. Current reservation
remains 128 KiB; no hardware stack capture or smaller-stack stress run has
been performed. Measurement is next evidence needed to turn estimate into
shipping allocation, not unresolved-node count alone.

Use exact flashed ELF and high-water procedure above. Stress all game entry,
chess animation/search, long promise chains, SD playback and directory reads,
USB settings/MSC, radio/ADC, and flash pause/resume while both cores run.
Require at least 8 KiB painted headroom, inspect captured SP, and compare
with static reservation/call chains. Compiler/save-temp changes alter codegen;
rerun after any proposed allocation change.

Validation: xtask tests (1,644 game, 114 core, 43 render, 27 build-tool unit
tests), plus screen switching/persistence regressions and stack report parser.


## Core-1 reservation reduced to 64 KiB, 2026-10-01

Core-1 stack now reserves 65,536 B, down from 131,072 B. Existing game-entry
budget assertion remains enabled. Stale resident-size estimates corrected for
in-place Checkmate, Hot Wax, Balmung, Just One Boss and Fissure Blade entry:
each reserves 8 KiB estimate; audited release construction chains span
156–1,120 B. Other games retain existing estimates. Stack painting and debugger symbol use
new allocation automatically. Earlier sections record historical 128 KiB
builds; use latest map for current bounds.

Release main RAM now 264,348 B (258.15 KiB), down from 329,884 B
(322.15 KiB): exactly 64 KiB freed. Linker confirms `SUPREN_CORE1_STACK`
size 0x10000. Release report still has zero explicit frames above 8 KiB.
Release build, clippy and refreshed stack analysis pass.

Static audit's 32–40 KiB estimate remains
engineering estimate; hardware high-water stress capture has not yet been
performed. No firmware deployment performed by this change.
