<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# RAM code

Code runs from XIP flash unless it is placed in RAM. Flash fetches go through
a 16 KB cache, so hot code that is larger than that runs much faster from
SRAM. There are two places for RAM code.

## Resident: `.data.ramfunc`

Copied to RAM at boot with `.data`, and always there. Use it for code that
runs outside any one game: interrupt handlers, tasks, menus, and helpers
shared by several games (the ROM cache's slow paths). It costs its size in
RAM permanently. `memory.x` also keeps the compiler builtins (`memcpy`,
`memset`, division) resident in `.ram_text`.

## Session images

Games never run at the same time, so their hot code shares one RAM region.
Each image is linked to run at the region's start and stored in flash. A
game names its image in `GamePlugin::RAM_CODE`, and the default
`initialize_session` copies the image in before the session starts.

| Image | Code | Used by |
| --- | --- | --- |
| `.gb_code` | supren-gb hot path | Game Boy |
| `.nes_code` | supren-nes CPU/PPU path, MMC3 banking, `PpuHook` | NES |
| `.drone_code` | drone sim renderer | Drone City |
| `.pico8_code` | `pico8/renderer.rs` | the 14 games that draw through it |

The region is as large as the largest image (the Game Boy's, about 29.5 KB),
so an image that fits under that costs no RAM. A game uses one image at a
time.

### Adding code

- A function joins an image with
  `#[cfg_attr(target_os = "none", unsafe(link_section = ".<image>_ramfunc"))]`.
  Generic and `#[inline]` functions are fine; inlined copies follow their
  caller.
- A new image needs a member in the `OVERLAY` in `supren/memory.x` (plus its
  three `__<image>_code_*` symbols), a line in the `images!` table in
  `supren/crates/games/src/ram_code.rs`, and an entry in
  `no_panic::OVERLAY_SECTIONS`. Every game that calls into it must name it in
  `RAM_CODE`.
- Only code that runs during the session may join. `init_session` runs
  after the load, but menu, save, options and preview code runs while
  another image may be loaded, and must stay in flash or be resident.
- Check the image sizes in the build's map (`.<image>_code` sections) so the
  region doesn't grow.

### What guards it

LLD reuses any long-branch thunk within range and doesn't know the images
overlap. `supren_build::ram_code::check` runs after every firmware build
(from `memory.map`, so stripped release ELFs are covered). It fails the build
when an image branches into code that isn't its own, or resident code
branches into the region. The fix it suggests is to make the shared callee
resident.

The check can't see flash code calling into an image while a different image
is loaded. The rule above (only the declaring games call it) covers that.
When adding an image, list its flash callers from the probe ELF's
disassembly and confirm each belongs to a declaring game.

### Lessons

- Move hot code that exceeds the 16 KB XIP cache into an image; for the NES
  that was worth about 6 ms per frame ([speed notes](emulators/nes.md#speed-on-the-device)).
- Keep dispatch calls (the NES mapper hook `call` methods) `#[inline(never)]`.
  Inlined, each call site carries a `match` over every mapper, `nes_opcode`
  doubled in size and the hot set no longer fit.
- Keep `#[inline(never)]` on image functions that a flash-resident caller
  would otherwise inline (`step_scanline`); an inlined body takes the caller's
  link section.
- The region is as large as the largest image, so trimming the NES image to
  27 KB (release RAM 453 to 431 KB) cost only 0.5-0.8 ms per frame.
- The panic prover's overlay domains are the list `no_panic::OVERLAY_SECTIONS`.
