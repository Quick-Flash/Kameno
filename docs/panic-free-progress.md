# Panic-free work: where things stand

Last updated 2026-10-08.

## Build note

`-Zmerge-functions=disabled` for the `no-panic` builds now lives in
`[profile.panic-check]` in the root `Cargo.toml` (nightly `profile-rustflags`;
`panic-check-diagnostics` inherits it). It used to be a
`--config target.thumbv8m.main-none-eabihf.rustflags=...` argument whose key had
to be spelled exactly like the table in `.cargo/config.toml`, and that spelling
(quoted or not) differed between machines. Spelled wrong it silently dropped
either this flag or the linker-script flags.

`.cargo/config.toml` still carries the linker-script rustflags under
`[target."thumbv8m.main-none-eabihf"]`. On the Windows PC the quoted form links and
the unquoted form fails (`undefined symbol: __sidata`, `__bi_entries_start`); an
earlier note says the reverse on the other machine. Not investigated further.

`llvm-objdump` must be on PATH for the stack report in `cargo xtask build-release`
(rustup's `llvm-tools` component; it lives under the toolchain's `lib/rustlib/*/bin`).

## Panic boundaries (third marker)

`#[panic_boundary(reason = "...")]` marks a function that is not proven but
whose direct callers are still proven. It is for calls into code outside the
panic policy that cannot be proven with reasonable work (card I/O through
`embedded-fatfs`/`sdspi`, the emulator cores), not a shortcut for provable code.
Place it on the smallest function that makes the call, so the logic around it
stays checked. The prover:

- resolves the boundary to its out-of-line symbol (its non-inlined DWARF
  ranges) and skips direct `bl`/tail-call edges into it, both when propagating
  "may panic" and when listing a caller's panic sites;
- leaves indirect calls unverified, so wrap a `dyn` call in a boundary function;
- errors if DWARF shows an inlined copy (the macro adds `#[inline(never)]`, the
  one marker that changes codegen);
- lists every boundary with file:line and reason, counts it in the coverage
  summary, and warns about boundaries no `#[no_panic]` function calls.

## Exact-size pixel rows (done, checked 2026-10-07)

- `render-engine/src/raw_pixels.rs`: `STRIP_WIDTH = 240`, `PixelRow = [[u8; 2]; 240]`,
  `RawPixelBytes::pixel_rows()` (default drops a partial row, debug-asserts width).
- `StripBuffer` stores `[PixelRow; HEIGHT]`; its width must be 240 (compile-time check).
- On rows: `render_strip`, `WindowedTarget`, `pipeline`, `ui/raster.rs`
  (`fill_rect`, `blit_mask`), the glyph writer in `draw_str_cached_direct`,
  `common.rs` background blit and translucent bar, `Ink::render_rows`,
  `stick_inputs::blend_line`.
- Fixed while checking: `fill_rect` with negative `x1` wrapped to a huge index and
  panicked; `category_of` no longer uses `str::split`; `Ink::inject` uses `get_mut`.
- All checks pass: no-panic 557 proven, 0 failing, 14 `panic_unproven`.

- Games draw through rows too: `StripBuf { rows, window_y0, display_w, display_h,
  back_idx }`, `GamesHost::draw_raw_strip(rows, ..)`, and the pico8/balmung
  `ScreenTarget { buf: &mut [PixelRow], .. }` (no `stride_px`). Native-resolution
  tests now use 240-wide rows; `plugin::test_rows::native_bytes` gives the old
  byte layout where a test needs it.
- `supren_render::fill_rect_rows` is the shared clipped fill (letterbox, pico8
  `fill_run`/`blend_pixel`, balmung `fill_run`/`rect`, `ui::raster::fill_rect`).
  Keep its shape (`max`/`min`, no early return): a `clamp` + early-return version
  made pico8 games ~40% slower on the host bench.
- `plugin::blit_mono_rows` replaces the Arduventure/Ardynia per-pixel blits; it
  visits only the strip's rows and copies upscale-repeated rows. Hot Wax's blit
  does the same.

Host bench (all games, 200 frames x 10 strips, before -> after): Arduventure -85%,
Ardynia -82%, Balmung -68%, Hot Wax -22%, PicoZelda -14%, other raw games within
noise (+-8%). Not measured on the device yet.

## Panic policy status (checked 2026-10-08)

`panic-policy.toml` marks as checked: `supren-core` `io`, `audio_codec`, `ui`;
`render-engine/src`; the entire `games/src` tree; `supren-math/src`; and
`task-runtime/src`.

Games migration is complete. Every game function has `#[no_panic]`; no games,
UI, or render-engine `#[panic_unproven]` exceptions remain. Constructors, input,
updates, draw preparation, strip rendering, and dirty-region entry points are
covered, including their instantiated render/initializer closures.

`cargo xtask no-panic` passes both firmware configurations:
- Shipping: 3,082 proven, 0 failing, 788 annotated functions absent from firmware.
- Diagnostics: 3,097 proven, 0 failing, 773 absent from firmware.
- 3,870 `#[no_panic]` functions overall; absent functions have no machine-code
  proof in that configuration.
- 8 `#[panic_unproven]` functions remain: 3 async WAV-stream functions,
  4 async task-runtime functions, and generic future polling.

All four `supren-math` primitives (`sqrt`, `floor`, `trunc`, `mul_add`) are
proven in both configurations. Their policy markers return function bodies
unchanged, adding no runtime checks. Shipping ARM disassembly retains identical
counts of `vsqrt.f32`, `vrintm.f32`, `vrintz.f32`, and `vfms.f32` instructions
before and after annotation. Full ELF bytes differ; release memory remains
2.07 MB flash and 260.58 KB RAM. Full pre-commit and math crate tests pass.

The firmware outside checked paths still contains panic sites. These counts do
not mean the entire firmware is panic-free. Debug assertions and arithmetic
with release overflow checks disabled follow the existing policy.

## Games fixes and validation

- Replaced remaining formatting and font measurement/drawing paths with
  `PutText`, `PutField`, and `draw_text` while preserving valid-input pixels.
- Guarded entity pools, board/table lookups, vector removal, and Mario decoder
  indexing/division. Malformed decoder data returns existing `DecodeError`
  variants; missing entities are skipped.
- Removed the general `fmodf` implementation. Game timers use integer modulo;
  bounded coordinates/phases use floor arithmetic. See game-phase changes below.
- Checkmate search uses checked deadline addition. Balmung draw timing uses
  saturating elapsed durations.
- Mario's in-place constructor initializes every field before returning a map
  decoding error, so session initialization can retain valid storage without
  a release-mode `expect`. Debug builds still assert bundled maps decode.
- Host suite passes, including all 1,660 games tests. Clippy, unused dependency,
  and license checks pass.

Full `cargo xtask pre-commit` passes, including rebuilt detector fixture, clean
firmware build, both panic proofs, and GUI check.

## Runtime-cost audit (2026-10-07)

Reviewed pending migration changes, including game state, text, entity lookup,
decoder, raw rendering, and UI helpers. Panic freedom does not imply zero
runtime cost. The marker macros return their function tokens unchanged, but
algorithm and invalid-input behavior changes need separate assessment.

Removed avoidable costs found during review:

- `PutField` formats small integers through `put_u32`/`put_i32`, and `usize`
  through the platform's matching width. Previously every integer widened to
  64 bits. Shipping ARM disassembly drops calls to `put_u64` from 70 to 1;
  the remaining call formats a genuine 64-bit value. Integer boundary tests
  cover both widths and signs.
- Mario `ActorStore` no longer stores or clears a dummy `Actor` for invalid
  mutation. Mutable access returns `Option<&mut Actor>` (null-pointer niche,
  no separate tag or storage), saving 40 bytes per store on ARM. Callers
  propagate `MissingActor` through their
  existing `Result`; mutation tests cover empty and stale indexes. ARM code
  inlines the accessor instead of retaining the previous three calls.
- Tetris rendering iterates actual rows/cells instead of checking board
  indexes per cell. Row collapse copies only retained rows instead of rotating
  the discarded row back to the top.
- Balmung rendering reads its draw order directly instead of copying all
  64 entries. Ink validates its dye channel once before its nested loops.
- The audit initially chunked float remainder into eight-bit reductions. That
  implementation and its general IEEE tests have since been removed in favor
  of the game-specific arithmetic described below.

Shipping disassembly contains no calls to `text_ext` or `vec_ext` wrappers:
generic dispatch is erased, with no allocation or virtual dispatch introduced.
Checked access still performs bounds checks when the compiler cannot prove
indexes valid; the old indexing operations also required bounds checks, but
their failure branches aborted instead of returning a fallback/error. This
does not prove instruction-for-instruction equivalence for every call site.

Seven alternating host optimized render runs preserve earlier improvements
against pre-migration `HEAD`: roughly 6x Arduventure, 5x Ardynia, 3x Balmung.
Median aggregate rendering improves from 2.139 ms to 1.863 ms (13%); audit edits
alone leave that aggregate within 0.1%. Individual games vary, including small
regressions; aggregate timing does not prove every rewrite has zero cost.
Host timing is noisy and is not a device cycle benchmark. The now-removed
float remainder measured 2 ns versus libm's 4 ns for an eight-bit exponent gap,
and 67 ns versus 16 ns for a 240-bit gap. These synthetic host measurements do
not describe the replacements below or establish RP2350 performance. Device
cycles and XIP-cache effects remain unmeasured.

At the end of the initial cost audit, full `cargo xtask pre-commit` passed and
release reported 2.06 MB flash / 260.61 KB RAM. Shipping `panic-check` ELF text
then shrank by 28,024 bytes versus the pre-audit ELF. These figures precede the
game-phase changes below; proof profiles disable function merging and do not
measure release flash size.

## Game-phase arithmetic (2026-10-07)

Production games no longer call `fmodf`, and the custom general IEEE remainder
function is gone. Libm remains for other existing math, and in the fractional
movement regression test as a reference.

- Blood Moon boss countdowns are initialized to whole ticks and decrement by
  exactly one. Their 20/45-tick events now use integer modulo. Shared `s_time`
  stays `f32` because pickup entities use fractional animation; no timer field
  or extra entity state was added.
- Cryomancer's 60-frame animation uses `frame % 60` before float conversion.
  Balmung's day/night phase reduces integer frames into its 21,600-frame cycle
  before applying the offset and converting to float. This avoids loss of phase
  precision at long uptimes.
- `p8_modulo` wraps bounded coordinates/phases with floor-based arithmetic.
  Its positive periods are game constants, not arbitrary IEEE divisors.
  Eight-pixel tile wrapping is tested against 16.16 fixed-point coordinates on
  both sides of the 0/2/6/8 boundaries, including negative tile positions.
  Non-power-of-two visual periods can round; full IEEE remainder bit equivalence
  is deliberately no longer the contract.
- Celeste 2 cloud wrapping uses truncation to preserve the previous signed
  placement rule. It does not switch negative cloud offsets to Euclidean wrap.
- Balmung fractional movement needs more care than ordinary visual wrapping:
  plain divide/floor/subtract changes speed-0.75 movement at frame 4. Fused
  multiply-add preserves the small residual, with quotient correction and
  residual reduction when long-uptime quotients exceed f32's integer precision.
  Tests compare actual movement with the old reference schedule across seven
  speeds, 4,096 consecutive frames, and long-uptime samples through `u64::MAX`.
- `supren-math` exposes core floor, truncation, and fused multiply-add primitives
  alongside its existing hardware square root. These avoid generic libm
  reductions and let the compiler select target floating-point instructions.

Additional behavior tests cover boss teleport boundaries and repeating day/night
colors at long uptimes. Full `cargo xtask pre-commit` passes with 1,660 games
tests and both firmware panic proofs. Decode ARM disassembly with
`llvm-objdump -d --mcpu=cortex-m33`: rounding emits `vrintm.f32` / `vrintz.f32`,
and fused subtraction emits `vfms.f32`; no `fmodf` implementation remains in
the firmware. The default objdump decoder leaves these FPU instructions unknown.

At the end of the phase rewrite, release reported 2.09 MB flash / 260.61 KB RAM: flash increased from
2.06 MB despite removing the general reducer; RAM stayed unchanged. Shipping
panic-check ELF text increased by 30,324 bytes versus the preceding audit build.
Source simplification and native instructions are not measured device speedups;
RP2350 cycles and cache behavior still need on-device measurement.

## Clipping and hot-path checks audit (2026-10-08)

The earlier 30 KB increase was not an isolated phase-math measurement. The
shared rectangle filler also acquired an inline hint between those builds.
Removing that hint alone reduces shipping panic-check ELF text by 49,948 bytes.
A tiny attribute had duplicated clipping/fill code across many renderers.

Final changes:

- `fill_rect_rows` explicitly stays shared with `#[inline(never)]`. Its rows
  are clipped into one slice before drawing, replacing `take/skip` state and
  out-of-line iterator calls. Invalid/reversed bounds yield an empty slice.
  ARM function size is 154 bytes and it makes no helper calls. Column-range
  validation is hoisted before the row loop by the compiler. Exhaustive tests
  compare pixel clipping across negative, reversed, oversized, and extreme
  integer coordinates.
- Ink injection validates stamp row and column slices, then zips the three
  fields. Per-pixel flattened-index checks disappear without unchecked access.
  DWARF-matched ARM injection code drops from 791 to 759 static instructions;
  twelve repeated index-shift/check sequences disappear. The complete `step`
  function shrinks from 8,552 to 8,476 bytes. Existing simulation/pixel hash
  tests remain bit-identical; 21 alternating host step runs change median
  timing from 16,025 to 16,091 ns (0.4%, within noise).
- Monochrome upscaling validates source rows only when decoding them. Repeated
  upscale rows reuse the preceding decoded row without repeating source bounds
  validation. Existing strip/crop/scale reference-pixel tests cover this path.
- Entity-pool and decoder validation remain because inputs can be invalid.
  Scalar table defaults and generic text/vector wrappers did not warrant new
  abstractions or unchecked indexing.

An early-return rectangle variant regressed Fissure rendering on the host and
was rejected. The retained empty-slice variant was compared with committed
pre-audit sources using 11 alternating optimized host runs. Every game's full
framebuffer hash is stable and identical across versions. Median aggregate
rendering changes from 1.687 to 1.629 ms (-3.4%). Selected raw games improve:
Arduventure -29.8%, Ardynia -29.1%, Balmung -31.5%, Fissure -14.9%, Cryomancer
-16.2%, Cursed Flail -19.6%. Largest observed median regression is 2.5%; timings
remain host measurements, not RP2350 cycle claims.

Combined changes reduce shipping panic-check ELF text by 54,596 bytes relative
to this audit's starting ELF. This profile disables function merging; release
flash size is checked separately. Final full `cargo xtask pre-commit` passes,
including 1,660 games tests, 47 render tests, and shipping/diagnostics panic
proofs. Clean release reports 2.07 MB flash / 260.58 KB RAM, down from this
audit's 2.09 MB / 260.61 KB baseline. Device cycles and XIP-cache effects remain
unmeasured.

## Next steps

Games work needs no further panic-policy migration. Future firmware coverage
can opt additional paths into `panic-policy.toml`. Async WAV exceptions remain
because state machines await external readers and contain resume traps.

## Tools and tricks

- `cargo xtask no-panic --verbose` shows every site; `--upgrades` lists unproven
  functions that no longer have panic sites. Verbose now prints instruction addresses.
- The prover now blames the branch into a shared trap tail rather than the code
  before the trap (LLVM merges identical trap blocks).
- To annotate a new path: add it to `panic-policy.toml`, add `#[no_panic]` to every
  function, run `cargo xtask no-panic`, fix reported sites.

## Behaviour changes to remember

- Release firmware no longer aborts on: PICO-8 `map`/`mget`/`fget` without
  `with_map()` (draws nothing / reads 0), a Hot Wax tile with no TILES entry
  (skipped), a Checkmate piece with no sprite (skipped). Debug builds and host
  tests still panic on all three (`debug_assert!`).
- `UncleWormLive::start_game` is `#[inline(never)]`: inlined, it put a
  9,024-byte frame in `GamesHost::handle_input_uncle_worm`.

- `RandomGenerator::bounded(0)` returns 0 (`n.max(1)`); the random sequences are unchanged.
- Characters outside printable ASCII in glyph-cache text draw as `?`.
- A 0 ms startup animation counts as finished.
- A multiply-shift `bounded` for `XorShift64` was tried and reverted: it changed
  sequences and an `uncleworm` pixel test failed (possible latent apple-draw
  mismatch for some layouts, not investigated).

- Invalid Mario palette/board indexes use bounded lookups; unknown tile writes
  leave the destination unchanged. Invalid optional sprite metadata draws no
  upper sprites instead of reaching `unreachable!`.

## Known unrelated

- Largest stack frame is 11,648 bytes in the main task's `poll` (board bring-up
  inlined). It was 11,520 at HEAD, over the 8 KiB goal before this work.

## Task runtime (checked 2026-10-08)

`task-runtime/src` now requires panic-policy markers. CPU sampling lives in an
always-inlined synchronous helper, so its arithmetic, task lookup, per-core
aggregation, and diagnostic accumulation get machine-code proof independently
of the async reporting loop. Four async functions and generic future polling
retain explicit proof limits. Task-pool spawn failures increment an atomic count
without calling the generic defmt logger, which remains unproven in the RTT
firmware configuration. USB transport discards nested log frames instead of
panicking on reentrant logger acquisition; dropped-frame diagnostics count them.

Full trace registration tables now use the existing linker-table lookup fallback.
Unmatched executor hooks and nesting beyond four tracked frames leave tracked
parents intact; unsupported samples are omitted. Invalid diagnostic indices
return without changing valid counters. No unchecked indexing or new buffers.
Task pool exhaustion logs failure and preserves already spawned tasks.

Timing uses raw wrapping ticks instead of Embassy's checked Add/Mul and elapsed
operators. Valid-input arithmetic stays identical; tick overflow wraps instead
of panicking. Zero loop rate maps to one second, using checked u32 division that
lowers to predicated hardware `udiv`, rather than a panic branch. Normal constant
rates still fold at compile time.

ARM shipping codegen comparison against the pre-change firmware:

| Trace hook | Instructions encountered, interrupts enabled | Interrupts masked |
| --- | --- | --- |
| Poll start | 40 → 38 | 39 → 38 |
| Task begin | 56 → 55 | 54 → 54 |
| Task end | 56 → 55 | 54 → 54 |
| Executor idle | 55 → 54 | 53 → 53 |

These count the local hook path with a stable timer read, matching executor,
registered task, and valid depth. Counts include predicated instruction slots;
callee bodies are excluded. Calls are unchanged, and the four hook bodies total
1,192 → 1,174 bytes. This establishes no added instructions on the audited valid
paths, not RP2350 cycle timings or identical whole-firmware layout. Tick rollover
retry paths retain the same timer-read loop. The synchronous sampling helper is
forced inline, so its extraction adds no call or allocation. Diagnostics CPU
sampling checks task-table size once at task startup, then uses the validated
fixed-size task table for each `from_fn` index. The sampled task callback has
197 encountered instructions versus 206 in the pre-change build (Cortex-M33
disassembly, valid task path), with no per-task bounds branch. This is
instruction evidence, not RP2350 cycle timing. ADC deadline helper DWARF ranges
total 166 → 140 bytes after removing checked overflow arithmetic.

Coverage exposed two checker bugs, both fixed in host tooling: feature-or-test
modules were incorrectly skipped, and trap-tail attribution walked backward
through conditional branches into completed inlined functions. Regression tests
and a rebuilt compiler-generated panic fixture cover both. Task-runtime tests
cover normal accounting, unmatched hooks, excess nesting, a full registration
table, invalid indices, loop rates, deadline slack, and tick overflow.

## Settings macros (2026-10-08, uncommitted)

The scanner ignores macro invocations, so functions that `define_settings!` and
`extend_registry!` generate (`dispatch_get`, `dispatch_get_default`,
`apply_*_setting`, `serialize_core_entity_default`, the setters) cannot be
annotated. They are proven only through annotated callers. Added to
`panic-policy.toml`: `supren/src/protocol_handler.rs`, `supren/src/board_settings.rs`
and `supren-core/src/settings.rs`. `supren` gained a `supren-no-panic` dependency.

Result: the synchronous protocol-handler functions (`hello_info`, `descriptors`,
`group_names`, `get_default`, `can_subscribe`, `storage_err_to_code`, ...) prove clean
in both configurations, which covers `dispatch_get_default`, `all_setting_descriptors`
and the descriptor tables. The async ones (`set`, `set_multiple`, `sync`, `reset_all`,
`set_instance`, `send_*`) are `panic_unproven` (async state machines). `SuprenApp::get`
is `panic_unproven`: `SettingsState::read` borrows a `RefCell`, whose borrow can
panic on re-entry in the diagnostics build only (release proves clean).

Not covered: the generated async `update_and_queue_*`, `set_active_*` and batch
dispatchers, which cannot be proven for the same reason.

## This PC's toolchain (2026-10-08)

On a PC with `rustc 1.101.0-nightly (c36f14571 2026-10-01)` the untouched HEAD fails
`cargo xtask no-panic` with 214 failing functions (shipping and diagnostics), almost
all callers of `libm::sinf`/`cosf` (they use soft-double `__aeabi_dmul`/`dadd` and
`rem_pio2f`) plus Celeste/Hot Wax/Fissure callers. The same tree passes on the other
PC, so it is a toolchain difference, not a code regression. Compare `rustc -V`
between the two PCs before chasing it. The settings-macros experiment adds no
failures on top of that baseline.

## libm replaced by supren-math (2026-10-08, uncommitted)

On this PC's nightly the only remaining prover failures were callers of
`libm::sinf`/`cosf` (libm does them in `f64`; the FPU is single precision, so every
call pulled in soft-double routines and `rem_pio2f`). `supren-math` now provides every
libm function the games used, `f32` only and panic-free, and `supren-games` no longer
depends on libm (`supren-math` keeps it as a dev-dependency for accuracy tests):

- FPU instructions: `sqrt`, `floor`, `ceil`, `trunc`, `round`, `abs`, `min`, `max`, `mul_add`.
- Stubs to replace with the tuned versions behind the same signatures: `sin`, `cos`
  (Cody-Waite reduction + degree-11 polynomial, tested within 3e-6 of libm over
  +-100 rad), `atan`/`atan2` (A&S 4.4.49, about 1e-5), `exp2` (replaces
  `powf(2.0, x)` in `ardynia/audio.rs`; relative error under 1e-6).
- `fmodf` is gone from production already; one balmung test uses the host `%`.

After this: `cargo xtask no-panic` passes on this PC, 3,103 proven / 0 failing in
shipping, 3,117 / 0 in diagnostics. All 1,660 games tests pass with the new math.
Next: swap in the tuned sin/cos/atan, and re-check flash size and pixel hashes.

## Fixed on this PC (2026-10-08, uncommitted)

Of the 214 failures, the roots that were not libm:
- `hot_wax/fire.rs` `LightMask::set_span` indexed a bit array per column; it now sets
  each of a row's two 32-bit words with a mask (fewer operations, no index).
- `celeste/objects.rs` `player_spawn_init` called `p8.sfx(4)` through `dyn Pico8`
  inside `init_object`, an indirect call the prover cannot follow. The sound now plays
  from `player_spawn_update`'s first frame (flagged by `delay == 1`), where the call is
  devirtualized; up to one frame later than before. `init_object`/`obj_type_init` no
  longer take `p8`.
- `balmung/game.rs` `(m.x / 2.0) as u64` became `as u32` then widened: the `u64`
  cast was a soft `__aeabi_f2ulz` libcall.

Also `balmung::mob::handle_mob_collisions` indexed `mobs[self_index]` three times; it
now uses `get`/`get_mut`. With libm gone nothing is left failing here.

## Removing the guards the no-panic work added (2026-10-08, uncommitted)

The prover reports 0 `panic_unproven` in `games/src`; what is left is the cost of the
checks themselves. Sizes below are `.text` of the games crate in the `panic-check` build
(relative numbers only, not release).

- `fissure_blade::EntityPool` stores `MaybeUninit<Entity>` plus `len` (invariant: `slots[..len]`
  initialized, entities only appended). `get`/`get_mut` are one slice `.get()`, iterators are
  plain slice loops, `reset`/`init` just set `len = 0`. fissure_blade -5.5 KB.
- `arduventure::Framebuffer` blits work a sprite byte at a time (one or two page updates)
  instead of eight `set_pixel` calls with range checks. arduventure -5.3 KB. A differential
  test (`bytewise_blits_match_the_per_pixel_reference`) checks 4,000 random sprites x 4 modes,
  including clipping and short data, against the old per-pixel code.
- `ardynia::Framebuffer::fill_rect` clips once and masks per page (differential test
  `fill_rect_matches_the_per_pixel_fill`). ardynia -2.9 KB.
- Games total: 828,642 -> 808,484 bytes (-20 KB).
- Checked and left alone: `blood_moon`/`picozelda` entity pools (entries are removed, so the
  `Option` is real); the `.max(1)` divisors (one instruction, per-strip not per-pixel); repeated
  `pool.get(boss_idx)` reads in `sword.rs` (LLVM already merges them).
- `pico8::sspr` no longer divides per pixel in the unstretched case (`dw == sw`, `dh == sh`).
- Looked at and left: the `set_pixel` calls in `pico8/renderer.rs` and `hot_wax/screen.rs` are
  circle/line plotting that already goes through `fill_run`; the balmung `spr` is already
  hoisted. The easy rendering wins are taken.

## The 17 `panic_unproven` (2026-10-08, uncommitted): 16 left

- `SuprenApp::get` is now `#[no_panic]` in both builds. `SettingsState` held its `AppCache`
  in a `RefCell` whose `borrow()` can panic; it is now a `critical_section::Mutex<UnsafeCell<T>>`.
  The borrow rule holds by construction: access only inside the critical section, the only
  writer is `Mutation::replace` behind the writer lock, and `read` closures only project fields
  (documented on the type).
- `emit_zones`/`emit_stats` divided by values guarded only by an `if`/`max(1)`; the arithmetic
  is now in a proven `zone_row` using `NonZero` divisors. The two async fns stay unproven (a
  future's resume trap cannot be proven) but contain no arithmetic.
- The remaining 16 are `async fn` glue (protocol handler x8, WAV reader x3, task-runtime x5
  including `PollTimed::poll`, which delegates to an arbitrary future). None has logic left to extract.

## Prover: tail merging hid real sites (2026-10-08, uncommitted)

LLVM folds identical panic blocks inside one function, so a site shared by two inlined
functions was reported against only one of them. `[profile.panic-check]` now also sets
`-Cllvm-args=-enable-tail-merge=false` (analysis builds only). It exposed two sites in
code the prover had called proven, both a defmt `unwrap!` inside `Instant - Instant`:
`MenuSystem::transition` (`elapsed()`) and `UiRenderer::advance_background` (`now - last`).
Both now use `InstantExt::wrapping_duration_since`. Firmware-wide site counts roughly double
because the merged blocks are separate again; the checked-path result is unchanged
(3,116 / 3,132 proven, 0 failing).

Async functions: marking all 16 `#[no_panic]` shows what blocks them. Each coroutine has a
resume-after-completion trap (a branch from the state dispatch to `trap`, on the `async fn`
line, with no inlined panic frame to recognize it by), the vendored `embassy-sync` `Mutex`
and `Channel` use `unwrap!(try_borrow_mut())`, and futures' drop glue and defmt add more.

## supren-protocol under the policy (2026-10-08, uncommitted)

`supren/crates/supren-protocol/src` is now `checked`. Every function has `#[no_panic]`
except 7 async ones in `session.rs` (`panic_unproven`, same resume-trap reason as the other 16;
23 in all). Six sync functions needed changes:
- `encode_frame` uses `cobs::try_encode` and checked slices instead of `cobs::encode`
  (which panics when the output is short).
- `decode_frame` uses an in-crate `cobs_decode_in_place` (the crate's `decode_in_place` indexes
  with `[]`); a differential test checks it against the crate on 20,000 random inputs.
- `decode_request` parses `SetMultiple` with `as_chunks::<11>()` instead of offset arithmetic.
- `encode_entity_info` writes through a small `Out` cursor and returns 0 if the buffer is
  too small (`ENTITY_INFO_MAX_SIZE` always fits).
- `encode_error` takes `&mut [u8; ERROR_MAX_SIZE]`; three callers in `usb_serial.rs` updated.
- `entity_key` no longer panics: a missing, out-of-range or unexpected instance index returns
  `INVALID_KEY` (`u16::MAX`) in release builds, so a caller bug touches a scratch key rather
  than another entity's data. Debug builds and the `should_panic` tests still panic.

### Protocol rework since then (2026-10-08, uncommitted)

The wire format moved to postcard message bodies (`supren-protocol/src/body.rs`), described in
`docs/protocol-improvements.md`. Panic-policy effects:
- `decode_request` and the `encode_*` wrappers call postcard's `from_bytes`, `take_from_bytes`
  and `to_slice`; the prover proves them as instantiated in the firmware (3,175 release /
  3,191 diagnostics proven, 0 failing). No postcard panic sites reach the checked path.
- `encode_body` and `decode_body` are generic `#[no_panic]` functions; a host-only `Vec`
  helper was dropped because the prover scans feature-gated code and an allocating function
  cannot be proven. `supren-gui` uses an `encode_body_vec!` macro instead.
- `heapless` is gone from `supren-protocol` (`CobsDecoder` and the value-chunk buffer are
  arrays with a length) and from `protocol_handler.rs`.
- Frames carry a CRC-16, so a corrupt frame is rejected in `decode_frame` before any body is
  parsed.
- The number of `panic_unproven` functions is unchanged at 23 (the 16 older async functions
  plus 7 in `session.rs`).


### Protocol callback and request lengths (2026-10-08)

Found real bounds-panic paths inside the unproven async session code: public
`Request` values carry an independently supplied length, as do `AppDispatch::get`
and `get_default`. An oversized length reached `&buffer[..len]` in Get, Read,
Set, SetInstance, Reset, and byte-value streaming.

Replaced those slices with the shared inlined `#[no_panic]` `value_bytes` helper.
The successful path keeps the slice bounds check; failure produces a protocol
error instead of a trap. Application lengths report `BufferOverflow`, request
lengths `OutOfRange`. Streaming emits an error before returning failure, without
a malformed value or a success terminator. No allocation or second scan added.

Tests exercise lengths 65 and `usize::MAX`, manually constructed requests,
invalid application/default callbacks, stream failure, and empty/full buffers.
Seven async session markers remain honest debt: generated resume traps and
external transport/storage futures are still outside the synchronous proof.

Validation of length-error handling: `cargo xtask pre-commit` passes, including
67 protocol tests and both firmware proof profiles. Release build reports
2.01 MB flash and 260.93 KB RAM versus 2.02 MB / 260.80 KB before this change.
Static RAM grows by approximately 0.13 KB; added async error paths can change
future layout. No firmware allocation or second validation scan is added, but
binary-wide zero-cost or unchanged RP2350 CPU cycles are not claimed.

## Driver audit (2026-10-08)

All of `supren/src/driver` now falls under panic policy: MCP23017, PIO I2S,
PIO display SPI, SD initialization/SPI adapter, and LED conversion. There are
22 synchronous `#[no_panic]` annotations. Functions absent from either firmware
ELF remain unproved for that configuration.

Changes:

- I2S DMA start takes `*const [u32; WORDS]`. Power-of-two size and the DMA
  15-bit maximum wrap span are checked at compile time. Caller still must
  guarantee initialized storage, byte-span alignment, exclusive DMA ownership,
  and lifetime until abort completes. Existing 512-word allocation and alignment
  stay unchanged; no runtime size validation remains.
- Sealed Embassy DMA channel tokens cover RP235x channels 0..15. Masking the
  already-valid channel number to four bits exposes this invariant to PAC
  bounds checking. RP2040 behavior stays unchanged.
- Sealed GPIO tokens cover pins 0..47; bit 5 selects one of two SIO words.
  Explicitly selecting this bit removes redundant PAC bounds checking from
  output writes. No extra storage, allocations, or unsafe code were introduced.
- Display SPI frequency is board configuration expressed as a const parameter.
  Exact integer 24.8 divider arithmetic replaces fixed-point division and
  conversion. Frequency range checks run at compile time; Embassy still checks
  hardware divider limits during setup. Every valid old divider bit is preserved.
- MCP initialization uses a bounded retry counter with a returning loop instead
  of an `unreachable!()` tail. Ten attempts and nine failure delays remain.
  Counter updates occur only after failure. Bit helpers use explicit wrapping
  shifts, matching release behavior and avoiding debug shift panics.

Remaining driver debt is explicit: 24 async functions (resume traps and external
hardware/timer futures), two Embassy PIO constructors (program allocation,
pin/configuration assertions), and SD diagnostic logging (external defmt
encoder/channel internals). These markers document existing unproved paths;
they do not certify entire drivers panic-free. Setup safety checks were retained.

Validation: all 48 GPIO and 16 DMA register mappings checked against old formulas;
100,000 clock-divider inputs checked against old fixed-point integer calculation.
Existing MCP tests cover every partially failed setup step and persistent failure
with exactly ten attempts and nine delays. ARM disassembly is compared against
`/tmp/drivers-before.elf`; device cycles have not been measured.

Final validation: `cargo xtask pre-commit` passes (format, clippy, unused
dependencies, host tests, clean firmware builds, rebuilt panic-detector fixture,
shipping/diagnostic panic proofs, GUI check, licenses). Shipping proof reports
3,182 proven / zero failing; diagnostics 3,198 proven / zero failing. Entire
policy now records 50 unproved functions, including the 27 newly covered
driver boundaries.

Against baseline shipping panic-check ELF, `.text` shrank 2,256 bytes,
`.data` shrank 16 bytes, `.bss` and the 2 KiB DMA allocation stayed the same.
MCP retry poll function shrank from 3,514 to 3,430 bytes; display `send_command`
from 730 to 728 bytes. Disassembly confirms the GPIO panic branch was removed.
These are codegen/resource results, not measured RP2350 cycle savings or a
claim of instruction-for-instruction equivalence across every driver call.

## SD CRC validation diagnostics (2026-10-09)

`DIAG sd_crc` now reports `rx_checks_left`, `tx_checks_left`, `failed`,
`hardware_blocks_total`, `software_fallbacks_total`, and `mismatches_total`.
Counters are lifetime totals; only diagnostics builds maintain event counters.
RX and TX each compare their first four 512-byte hardware CRCs with software.
Either mismatch disables sniffing for both directions until reboot. Register
payloads shorter than 512 bytes use software normally, so a nonzero fallback
count alone does not mean sniffing failed. Hardware totals include blocks whose
hardware CRC matched during validation; validation also computes software CRC.

PIO SPI CRC transfers now keep a drop guard across DMA awaits. Cancellation
first drops/aborts the nested DMA transfers, then disables the sniffer and clears
channel sniff flags. Normal completion uses the same cleanup. No additional
unsafe code was introduced. Sniffer setup and cleanup have fixed CPU costs;
only the per-byte software CRC loop disappears after validation.

Device check:

1. Build RTT diagnostics with `cargo xtask build-diagnostics`, or USB diagnostics
   with `cargo xtask build-diagnostics-usb`; deploy through `cargo xtask deploy`.
2. Play a track. Expect `rx_checks_left=0`, `failed=false`,
   `mismatches_total=0`, and increasing `hardware_blocks_total`. TX checks can
   remain 4 until writes occur. Exercise writes, flush, reboot and compare readback
   hashes to verify write integrity and TX validation separately.
3. Compare parent of `33c7d8f` (software CRC) against instrumented build with
   identical track, card, screen, system clock, and diagnostics transport.
   Capture multiple steady windows after startup. Compare SD_CARD cpu_pm,
   sd_read_pcm timings, audio underruns, and minimum buffer levels. Do not credit
   changes caused by different display workload to SD CRC acceleration.

Device measurements and hardware cancellation tests require attached RP2350;
firmware builds and panic proofs do not substitute for those tests.

Validation: full `cargo xtask pre-commit` passes. Shipping panic proof: 3,185
proven, zero failing; diagnostics: 3,203 proven, zero failing. Shipping ELF
contains none of the diagnostic counter/status symbols. No device benchmark
or hardware cancellation test was run for this patch.

SD CRC A/B result (2026-10-09): DMA CRC restored and retained after device
comparison. Five steady six-second windows at 276 MHz produced these means:

| Metric | Software CRC | DMA CRC | Observed reduction |
| --- | --- | --- | --- |
| SD_CARD CPU, one-core basis | 3.54% | 2.58% | 27.1% |
| PCM read time | 2.122 ms | 1.907 ms | 10.1% |
| SD read round trip | 2.231 ms | 2.012 ms | 9.8% |

Both runs processed 4,137 blocks over the 24-second counter interval. Audio
underruns stayed zero and buffer margins stayed unchanged. Hardware CRC passed
RX validation; mismatches stayed zero and software fallback count stayed two.
These are observed SD-task improvements; other task loads differed between
runs, so whole-firmware CPU savings are not attributed to this change. TX
validation and write/flush/reboot/readback integrity remain untested.

## Driver follow-up: SD DMA and PIO instructions (2026-10-09)

Removed eight redundant `Option::unwrap` checks from Embassy async PIO SPI
read/write/transfer and CRC transfer paths. The sole public `Spi<Async>`
constructor installs both channels as `Some`; private channel fields are never
cleared or exposed, and no Blocking-to-Async conversion exists. Documented
`unwrap_unchecked` accesses rely on this invariant. Sniffer drop cleanup uses
same invariant, removing two conditional channel checks while retaining
cancellation cleanup. No runtime guard or channel storage was added.

`exec_jmp` directly encodes JMP Always as its five-bit address, replacing the
assembler operand encoder and its range checks. Opcode, condition, delay and
side-set bits remain zero; valid addresses 0..31 encode identically. Higher
address bits are masked to the hardware field width.

Shipping panic-check `.text` shrank 2,288 bytes against the pre-change ELF;
`.data`, `.bss` and the audio DMA allocation are unchanged. No device cycle
comparison was performed for this follow-up. Both firmware panic proofs pass;
async functions retain their honest resume-trap/external-future proof debt.

SD error logger proof was attempted and failed specifically through RTT
`acquire`/`release` panic paths. Its marker now names that boundary accurately.
The RTT reentrancy checks and PIO constructor allocation/configuration checks
were retained; neither was bypassed to make a proof pass. Driver-level debt
remains 24 async functions, two PIO constructors and one error logger.

Full `cargo xtask pre-commit` passes for this follow-up, including clean builds,
host tests, rebuilt panic detector fixture and both firmware panic proofs.

## Driver follow-up: fallible PIO program allocation (2026-10-09)

I2S construction and display state-machine setup now use Embassy's existing
`try_load_program`, returning `LoadError` before pin claiming/configuration
when instruction memory is unavailable. No allocator checks were added or
bypassed. Board startup handles these errors by logging and sleeping in WFI
before radio tasks start. Essential audio/display setup has no degraded-mode
implementation; allocation failure stops boot rather than panicking or
continuing with incomplete hardware. RTT logging retains its existing boundary.

I2S program explicitly requires origin zero. Its stop/reset sequence executes
JMP 0 with side-set bits; allowing relocation previously made that reset jump
outside the I2S program if earlier PIO1 allocations occupied instruction zero.
An occupied origin now returns `AddressInUse` instead of silently relocating.
Existing board loads I2S first, so successful hardware configuration is unchanged.

Shipping panic-check `.text` shrank 4,244 bytes against the preceding driver
follow-up ELF (1,394,128 to 1,389,884 bytes). `.data`, `.bss`, and audio DMA
allocation remain unchanged. Streaming/DMA paths gain no checks or state.
This measures code size, not RP2350 cycle savings. Allocation failure behavior
has not been injected on hardware.

Both constructors remain `panic_unproven`: Embassy pin-layout/state-machine
configuration and I2S clock-divider assertions remain. Driver debt stays at
24 async functions, two constructors, and one RTT-backed error logger.

Full `cargo xtask pre-commit` passes, including clean firmware builds, host
tests, rebuilt panic detector fixture, Clippy, and both firmware panic proofs.

## Driver follow-up: fallible PIO configuration (2026-10-09)

User A/B of preceding startup changes showed matching windows 11–14 averaging
SD CPU 3.025% before and 3.050% after, PCM reads 2,012.75 versus 1,989.5 us,
and SD round trips 2,123.75 versus 2,094.5 us. Neither run had underruns, CRC
mismatches, DMA-stop delays, or playback violations. User reports hardware
working. These measurements concern preceding allocation/origin changes,
not the configuration changes below.

Embassy PIO now exposes `try_use_program` and `try_set_config`, returning
`ConfigError` for the same side-set layout, clock divider, output-enable,
shift-threshold, and RP235x pin-bank conditions previously enforced by asserts.
Original panicking APIs delegate to these fallible APIs. Pin-bank validation
runs before hardware writes, so rejected state-machine configurations leave
registers unchanged. No validation was bypassed or added to streaming paths.

Display setup and I2S construction use these APIs and share `PioSetupError`
for allocation/configuration errors. Failed configuration releases newly
allocated program memory, which was never installed in a state machine.
Board startup logs errors and sleeps before task spawning, as before.

I2S rate and bit depth become const parameters (44,100 Hz and 16 bits on
Feather). Invalid format constants fail compilation. Scaled integer clock
division replaces runtime frequency multiplication and assert-bearing divider
calculation. Divider bits match the preceding algorithm for board clock presets,
u32 endpoints, and 10,000 seeded random clock inputs; 276 MHz yields 25,034.

Both constructors are now `#[no_panic]`. They retain explicit non-inlined
startup boundaries: otherwise inlined error returns branch into caller's
panic-capable RTT logging and prevent proof. This introduces explicit startup
calls; it is not a claim that every startup instruction is zero-cost. Streaming
and DMA operations gain no checks or state. Driver proof debt is now 24 async
functions plus the RTT-backed SD error logger; project-wide debt drops 50 to 48.

Final shipping panic-check `.text` shrinks 2,888 bytes versus preceding ELF
(1,389,884 to 1,386,996); `.data` stays unchanged and `.bss` shrinks eight bytes.
These are matched proof-build sizes, not measurements of device cycles or peak
stack usage. Full `cargo xtask pre-commit` passes, including clean builds,
Clippy, host tests, rebuilt detector fixture, licenses, and both panic proofs
(shipping 3,187 proven; diagnostics 3,205 proven; zero failing).
New configuration error paths and startup timing remain untested on hardware.
