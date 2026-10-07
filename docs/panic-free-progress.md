# Panic-free work: where things stand

Last updated 2026-10-07. Uncommitted when written; commit before switching PCs.

## First thing to do on the other PC

The last change (exact-size pixel rows) was never run through the checks.

```sh
cargo xtask test
cargo xtask no-panic --upgrades   # also lists #[panic_unproven] functions that now prove clean
cargo xtask clippy
cargo xtask unused-deps
cargo xtask check-licenses
```

Before that change: `no-panic` passed (430 proven, 0 failing, 13 `panic_unproven`), and
all other checks passed. Fix anything the exact-size-rows change broke first.

`llvm-objdump` must be on PATH for the stack report in `cargo xtask build-release`
(rustup's `llvm-tools` component; it lives under the toolchain's `lib/rustlib/*/bin`).

## Exact-size pixel rows (just finished, unchecked)

- `render-engine/src/raw_pixels.rs`: `STRIP_WIDTH = 240`, `PixelRow = [[u8; 2]; 240]`,
  `RawPixelBytes::pixel_rows()` (default drops a partial row, debug-asserts width).
- `StripBuffer` stores `[PixelRow; HEIGHT]`; its width must be 240 (compile-time check).
- `render_strip(commands, strip_y0, rows)`, `WindowedTarget`, `pipeline`,
  `ui/raster.rs` (`fill_rect`, `blit_mask`) and the glyph writer in
  `draw_str_cached_direct` use rows.
- Tests that used 4/8/12/64-wide buffers were changed to 240 wide.

### Still on the old `as_mut_rgb565_bytes` byte-slice path (not covered)

- `supren-core/src/ui/pages/common.rs`: background blit, translucent-bar blend
- `supren-core/src/ui/ink.rs`: `render_rows`
- `supren-core/src/ui/pages/stick_inputs.rs`: `blend_line`
- the games' raw-draw renderers (`GamesHost::draw_raw` and each game's `draw_raw`)

Move these to `pixel_rows()` for the same guarantee (no "buffer too short" branch).

## Panic policy status

`panic-policy.toml` marks as checked: `supren-core` `io`, `audio_codec`, `ui`;
`render-engine/src`; `games/src` `color`, `frame_clock`, `rng`, `scores`, `input`,
`audio`, `minesweeper/`, and the audio files of cryomancer, mario, ardynia, arduventure.

Remaining `#[panic_unproven]` (13):
- `render_via_commands`, `render_via_commands_windowed` (run a caller-supplied closure)
- `InPlaceSlot::initialize` (runs a whole game session's initializer)
- 3 WAV-stream functions (async)
- 7 `UiRenderer`/`ScreenSession` entry points that reach panics in game code:
  `handle_input`, `update`, `balmung_draw_timings`, `prepare_strip_frame`,
  `render_strip_window`, `strip_dirty_regions`, `enter_game`

## Next steps (in order)

1. Find which games' `tick`, `handle_input`, `prepare_draw`, `draw_raw`, `dirty_regions`
   still panic: mark the other embedded-graphics games (`snake`, `tetris`, `blockdude`,
   `game2048`, `uncleworm`) as checked in `panic-policy.toml`, annotate with
   `#[no_panic]`, and fix what the prover reports.
2. Convert their remaining `write!` calls to `supren_render::text::PutText`
   (`snake` also has 3 `Text::new` calls that were not converted).
3. Then the raw-draw games, smallest first.
4. After each batch run `cargo xtask no-panic --upgrades` and promote what proves clean.

## Tools and tricks

- `cargo xtask no-panic --verbose` shows every site; `--upgrades` lists unproven
  functions that no longer have panic sites. Verbose now prints instruction addresses.
- The prover now blames the branch into a shared trap tail rather than the code
  before the trap (LLVM merges identical trap blocks).
- To annotate a new path: add it to `panic-policy.toml`, add `#[no_panic]` to every
  function, run `cargo xtask no-panic`, fix reported sites.

## Behaviour changes to remember

- `RandomGenerator::bounded(0)` returns 0 (`n.max(1)`); the random sequences are unchanged.
- Characters outside printable ASCII in glyph-cache text draw as `?`.
- A 0 ms startup animation counts as finished.
- A multiply-shift `bounded` for `XorShift64` was tried and reverted: it changed
  sequences and an `uncleworm` pixel test failed (possible latent apple-draw
  mismatch for some layouts, not investigated).

## Known unrelated

- Largest stack frame is 11,648 bytes in the main task's `poll` (board bring-up
  inlined). It was 11,520 at HEAD, over the 8 KiB goal before this work.
- `.idea/Supren.iml` shows as modified; that is the IDE, not this work.
