# Drone flight sim on Supren: research handoff

As of 2026-10-09. Written for an AI or engineer picking this up cold.

Every performance number below is an estimate unless marked **measured**. No 3D code has run on the board. Verify file and line references before relying on them; they drift.

## Goal

Run a flyable 3D world as a Supren game: 240×320 display, capped at 30 fps, flown with the gimbal sticks. Keep RAM close to the other games. Fly Pico3D's existing city first; no new world authoring yet.

## Recommendation

1. **Renderer: follow Jet's design, written in Rust.** Port the algorithms (span stepping, depth handling, near-plane clipping, culling, LOD). Do not port its C++ runtime, containers or ESP-IDF calls.
2. **World: Pico3D's existing city.** Convert its C data to Rust statics with a re-runnable script.
3. **Integration: the existing `GamePlugin` strip hooks.** No render-engine or display-task changes are needed for a serial first version.
4. **Serial first, parallel only if measured need.** Splitting one frame across both cores needs new scheduler work. Do it only after the single-core benchmark shows it is required.
5. **RP2350 interpolators: optional.** Adopt only if a benchmark beats plain software stepping.

## How a game draws today

This is the integration point. Both hooks are on `GamePlugin` in `supren/crates/games/src/plugin.rs`:

- `prepare_draw(&mut self)`: called once per frame, before the strip loop. Put transform, cull and triangle binning here.
- `draw_raw(&mut self, buf: StripBuf<'_>, data) -> bool`: called once per strip. `buf.rows` is `&mut [PixelRow]`, `buf.window_y0` is the strip's first screen row. Rasterize the strip's triangles here and return `true`.

Facts about the strip loop (`supren/src/tasks/display.rs`):

- `STRIP_HEIGHT = 32` (line 40): 10 strips per 320-row frame. The comment there records **measured** 42 fps with 32-row strips versus 29 fps with smaller strips.
- Two static strip buffers, ping-ponged. Rendering strip N is joined with the DMA send of strip N−1, so render and display transfer already overlap.
- `draw_raw` is synchronous and runs inside the display task's poll, on whichever core runs the display task.

Pixel format: `PixelRow = [[u8; 2]; 240]`, **big-endian** RGB565 (`supren/crates/render-engine/src/raw_pixels.rs`). Precedent: PICO-8 games, Arduboy ports and Balmung already render through `draw_raw`.

Per-strip budget for a serial renderer at 30 fps: 33.3 ms ÷ 10 strips ≈ 3.3 ms per strip, before game logic. A strip is 7,680 pixels.

## Firmware constraints

| Fact | Value | Source |
|---|---|---|
| Main RAM | 512 KiB (plus SRAM8/9, 4 KiB each) | `supren/memory.x` |
| Current release use | RAM 269.96 KB of 512 KB (52.7%); FLASH 2.04 MB of 8 MB (25.5%) | build memory report, 2026-10-09 |
| RAM left | About 242 KB, shared with core-0 stack | derived from the row above |
| Flash left | About 5.96 MB | derived from the row above |
| Stack limit | 8 KiB per synchronous function frame | `docs/stack-budget.md` |
| Game state storage | `ActiveGame` enum reserves its largest variant for every game | `docs/stack-budget.md` |
| Panic policy | Every game function needs `#[no_panic]`, proven by `cargo xtask no-panic` against traps in the ELF | `docs/panic-free-progress.md`, `supren/crates/supren-no-panic` |
| Math | `supren-math` replaces `libm`: `sqrt`, `floor`, `sin`, `cos`, `sincos`, `atan2`, etc. | `docs/math-benchmarks.md` |
| FPU cost (estimated) | `vdiv`/`vsqrt` 14 cycles, `vmla`/`vfma` 3, other FPU ops 1 | `docs/math-benchmarks.md` |
| Allocator | None | no `global_allocator` in `supren/` |
| C/C++ build | None | no `cc` crate in firmware |
| System clock | 150–275 MHz presets; 275 MHz seen in fault capture | `display.rs` backlight comment, `docs/stack-budget.md` |

Rules that follow:

- 3D buffers are statics, never fields of an `ActiveGame` variant.
- Rasterizer code must be panic-free: no unchecked indexing, no integer division by a value that can be zero, no `unwrap`.
- Use `supren-math`, not `libm` or `core` float methods that link libm.

## Runtime model

Supren runs an SMP scheduler (`docs/embassy-smp-scheduler-plan.md`):

- One worker executor per core. Ready tasks run on either core; idle workers steal.
- One poll owner per task, no time slicing. Futures must yield.
- Core 1 also hosts the ADC interrupt executor on `SWI_IRQ_0`, priority P1 (`supren/src/runtime/radio_profile.rs`, `spawn_core1`). Its worker executor runs normal migratable tasks.

So neither core is free to dedicate to rasterizing. Pico3D's design (core 1 runs only the rasterizer) does not fit this runtime.

## Jet

Repo: https://github.com/CubeCoders/Jet, MIT. Read at commit `c56dfc0c012ba7a09a6e49b4123340ec24981441` (2026-09-25).

A fixed-function 3D software rasterizer in C++17. Listed targets: ESP32, STM32, desktop, Raspberry Pi. No RP2040 or RP2350 mention. Despite "dependency-free" in its README, `src/Scene.cpp` includes `esp_heap_caps.h` and `src/FastMath.hpp` uses ESP32 `IRAM_ATTR`.

Files to read:

- `src/TriangleSpans.hpp` (97 lines): exact integer edge stepping with remainders. No per-pixel divide.
- `src/Renderer.cpp`: span inner loop around lines 1700–1950. Edge functions advance by addition per pixel (`ew0 += dw0_dx_step`).
- `src/Scene.cpp`: `prepareFrame()` (line 555), `rasterizeBand(yMin, yMax)` (line 868), `render(RasterExecutor)` (line 916). A band re-walks the whole render queue and skips triangles outside its rows.
- `src/Scene.hpp`: `RenderTri` (three float vertices, material pointer, depth, flags; roughly 55–65 bytes by field count, not measured), `using RasterExecutor = void (*)(Scene&)`.
- `src/JetConfig.example.hpp`: compile-time switches.
- `docs/ESP32Performance.md`: benchmark.
- `docs/TiledTextures.md`: perspective by short segments.

Config defaults:

| Switch | Default | Effect |
|---|---|---|
| `Z_BUFFERING` | 0 | Painter's sort, no depth buffer |
| `SORT_TRIANGLES` | 1 | Sort by per-triangle depth |
| `FAST_Z` | 1 | One depth value per triangle (vertex average) |
| `HALF_WIDTH_BUFFERS` | 1 | Rasterize at half horizontal resolution; each cell covers two output pixels |
| `FIELD_BUFFERS` | 1 | Two half-height interlaced field buffers |
| `TEXTURE_MAPPING` | 0 | Off |
| `LIGHTING` | 0 | Off |
| `JET_PERSPECTIVE_DEPTH` | 0 | Opt-in; adds a divide per pixel |

Depth buffer size is `ZBUFFER_STRIDE(w) * h * 2` bytes. For one 240×32 strip that is 7,680 B at half width, 15,360 B at full width.

Published benchmark, **measured by Jet's authors**, not on our hardware: ESP32-S3, 480×320 output, half-width buffers, fields, two raster workers, textured and lit scene. Mean raster 14.9 ms and mean render 23.5 ms per field; 36.5 fields/s. One field is about 240×160 = 38,400 raster cells (derived, not stated).

Weaknesses here: `std::vector`, `shared_ptr` and `new` throughout `Scene`/`Object`; painter's sort by default, which misorders large overlapping triangles; many unneeded features (postFX, lens flare, particles, water, picking).

## Pico3D

Repo: https://github.com/bernhardstrobl/Pico3D, MIT. Read at commit `32e06dd4dc3af11f91b5ac27f83eee0990bf811e` (2025-03-11). A master's-thesis prototype for the RP2040 PicoSystem. The README mentions a 32blit fork by Daft-Freak that runs on RP2350; not opened.

Files to read:

- `engine/render_rasterize.cpp` (446 lines): bounding-box rasterizer. Per covered pixel: three edge functions and **three integer divides** (`w1`, `w2`, and `z`), all before the depth test. Clears the sky and depth buffer with full-screen loops each frame. Runs from scratch RAM (`__scratch_x`).
- `engine/render_globals.h`: `SCREEN_WIDTH 120`, `SCREEN_HEIGHT 120`, `MAX_RENDER_TRIANGLES 1500`, `triangle_16` (28 bytes), `vertex_16` (±32 m, 10-bit fraction).
- `engine/chunk_globals.h`: `CHUNK_UNITS 10`, `LOD0_GRID_WIDTH 3`, `LOD1_GRID_WIDTH 2` (7×7 chunk cache), `MAX_CHUNK_CACHE_TRIANGLES 1800`.
- `engine/render_clipping.cpp` (163 lines): fixed-point near-plane clipping.
- `engine/render_chunk.cpp`, `render_culling.cpp`, `render_camera.cpp`: chunk cache, culling, float camera matrices.
- `main.cpp`: core 1 rasterizer loop with FIFO handshake.
- `chunk_data.cpp` (629,934 B of C source) and `chunk_data.h`: the city.
- `Blender/pico3d_blender_exporter.py` (684 lines): Blender add-on that writes C.
- `docs/tutorial_blender_export.md`: chunk naming `lod#_y_x` and `repeat_lod#_y1_y2_x1_x2`.
- `game/logic_physics.cpp`: chunk walkability mask only. No flight physics.

Limits: fixed 120×120; 16-bit camera-relative vertices; three divides per covered pixel; dedicated-core design; no published performance numbers.

## Comparison

| Aspect | Jet | Pico3D | Take |
|---|---|---|---|
| Inner loop | Additions per pixel | 3 divides per pixel | Jet |
| Depth | Painter's default, optional half-width z-buffer | Full-res int16 z-buffer | Z-buffer on strips |
| Coordinates | Float | 16-bit, ±32 m | Float or 32-bit |
| Band/strip support | `rasterizeBand(yMin, yMax)` | Full screen only | Jet's idea, via `draw_raw` |
| Culling, LOD | Objects, LOD meshes, instancing | Chunk grid LOD0/LOD1 | Pico3D's chunks for the city |
| Runtime needs | C++ std, heap, ESP-IDF | Static arrays, Pico SDK | Neither; rewrite in Rust |
| World | None | 12×12 city | Pico3D |

## RAM budget at 240×320 (estimates)

| Item | Size | Note |
|---|---|---|
| Color | 0 B extra | Existing strip buffers, written via `draw_raw` |
| Depth, one strip | 7,680 B half width, 15,360 B full width | Store 1/z |
| Triangle list | 30–45 KB | 1,000–1,500 triangles at about 30 B, single buffer |
| Per-strip bins | 2–6 KB | Triangle indices per strip, u16 |
| City data | Flash, not RAM | `const` statics |

Total new RAM: roughly 40–70 KB, against about 242 KB free.

Flash: Pico3D's city is about 5,550 triangles × 28 B ≈ 155 KB plus 11 textures (32×32 RGB565) ≈ 22 KB. With renderer and flight code, roughly 200–250 KB, against about 5.96 MB free. A full-frame z-buffer (153,600 B) or full-frame color buffer would not fit comfortably; strips avoid both.

## CPU estimates

None measured.

- Budget: about 3.3 ms per strip at 30 fps (see above).
- Pico3D-style loop: three divides plus edge math per covered pixel. At an assumed 60–80 cycles and 275 MHz, about 0.25 µs per pixel; a full strip at 2× overdraw is about 3.8 ms. Over budget.
- Jet-style incremental loop: a few adds and a compare per pixel. Expected well under budget, but unmeasured.
- Per-triangle setup: one `vdiv` per reciprocal at an estimated 14 cycles is negligible next to the pixel work.

## RP2350 interpolators

Each `INTERPn` block in the local PAC (`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/rp-pac-7.0.0/src/rp235x/sio.rs`, accessor `interp(n)`) has:

- `accum0_add`, `accum1_add`; `base0`, `base1`, `base2`, `base_1and0`.
- `pop_lane0`, `pop_lane1`, `pop_full`, `peek_lane0`, `peek_lane1`, `peek_full`.
- `ctrl_lane0`, `ctrl_lane1` with `shift`, `mask_lsb`, `mask_msb`, `signed`, `cross_input`.

From memory, not verified: each core has its own two interpolators, and a `pop` read advances the accumulators. Confirm both in the RP2350 datasheet before use.

Possible use: one accumulator per linear stream (1/z, shade, u/w, v/w). Each read is a bus access, so a software add on the M33 may be as fast. The benchmark decides.

## Design rules

1. Store 1/z in the depth buffer. It is linear in screen space, so no per-pixel divide.
2. Use a z-buffer per strip, not painter's sort; city walls and ground overlap.
3. Bin triangles by strip in `prepare_draw`; each `draw_raw` walks only its bin.
4. World positions in float or 32-bit; convert Pico3D's chunk-relative 16-bit vertices on load.
5. Textures, if added: perspective-correct per 8-pixel segment, linear between (Jet's approach).
6. Half-width rasterizing (Jet's default) halves pixel work at the cost of 2-pixel-wide cells. Keep it as a fallback option.

## Parallel rendering (later, only if needed)

`draw_raw` is synchronous inside the display task, so only one core renders a frame today. Using both cores needs new code in the display task or a helper it awaits. Sketch:

1. `prepare_draw` bins triangles as before.
2. The display task splits each strip into two 120-column halves. One half runs inline; the other is posted as a job.
3. A worker on the other core takes the job; its depth and color writes cannot overlap the inline half.
4. The display task awaits the job's completion signal (not a spin), then sends the strip.

Open problems: no existing primitive for "help me with part of this poll"; work stealing may land the helper on the same core; the ADC IRQ preempts core 1 briefly; cross-core atomics need hardware verification (the ADC path already uses a dedicated hardware spinlock).

## World and flight

- City data: convert `chunk_data.cpp` (C initializers, 12×12 chunks of 10 m, a 120 m square) to Rust statics.
- Flight ignores `chunk_physics`; that mask only limits walking.
- Flight model: rate-mode quadcopter, about 200 lines. Sticks set target body rates and throttle; first-order motor lag, gravity, drag, collision with ground and chunk geometry.
- Sticks: current Feather firmware reads ADC on GPIO26–29 (`supren/src/tasks/adc.rs`). The rev-A board moves gimbals to GPIO40–43 (GIMBAL_L1/L2, GIMBAL_R1/R2).
- Physics runs at a fixed step (500 Hz–1 kHz) in game logic; rendering at 30 fps.

## Next steps

1. **Single-core benchmark.** One 240×32 strip inside a test `draw_raw`, flat shaded, about 500 triangles with 2× overdraw. Variants: Pico3D-style divides, Jet-style incremental adds, interpolator lanes. Record µs per strip and µs per covered pixel. Pass: ≤ 3 ms per strip.
2. If step 1 passes, skip parallel work. Build the renderer serially in `prepare_draw` and `draw_raw`.
3. Convert the city data and fly it with a fixed camera path.
4. Add the flight model and stick input.
5. Only if step 1 fails: half-width rasterizing first, then the two-core split.

## Open questions

- Is the 120 m city large enough, or is a bigger world needed later?
- Do the RP2350 interpolators beat software adds here?
- Does a `pop` advance the interpolator accumulators? (RP2350 datasheet)
- Is half-width (2-pixel cells) acceptable visually if full width misses budget?

## Sources

Opened:

- Jet: https://github.com/CubeCoders/Jet (README, `src/TriangleSpans.hpp`, `src/Renderer.cpp`, `src/Scene.cpp`, `src/Scene.hpp`, `src/JetConfig.example.hpp`, `docs/ESP32Performance.md`, `docs/TiledTextures.md`).
- Pico3D: https://github.com/bernhardstrobl/Pico3D (README, `engine/render_rasterize.cpp`, `engine/render_globals.h`, `engine/chunk_globals.h`, `engine/render_clipping.cpp`, `game/logic_physics.cpp`, `Blender/pico3d_blender_exporter.py`, `docs/tutorial_blender_export.md`).

Local:

- `supren/crates/games/src/plugin.rs`, `supren/src/tasks/display.rs`, `supren/crates/render-engine/src/raw_pixels.rs`, `supren/src/runtime/radio_profile.rs`, `supren/src/tasks/adc.rs`, `supren/memory.x`.
- `docs/stack-budget.md`, `docs/embassy-smp-scheduler-plan.md`, `docs/panic-free-progress.md`, `docs/math-benchmarks.md`.
- `rp-pac-7.0.0/src/rp235x/sio.rs` in the local cargo registry.

Not opened:

- RP2350 datasheet: https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf (interpolator semantics, per-core layout, atomics).
- Daft-Freak's 32blit fork of Pico3D, and JetExamples. Named in the READMEs; links not verified.
