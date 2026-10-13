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

## Implemented first benchmark

`Games → Drone City` now runs a deterministic 48-second camera orbit through
Pico3D's city. It uses existing `prepare_draw`/`draw_raw` hooks, full-width
RGB565 strips, six-plane frustum clipping, incremental integer edge functions
with a top-left fill rule, and linearly interpolated reciprocal depth. Depth is
`u16`: `near / z * 65535`, clear zero, greater values win. Near is 0.25 m;
far is 60 m. Geometry is two-sided for this first benchmark. Textured materials
use texture-average flat colors; vertex-colored materials use averaged colors.
No flight physics, stick controls, textures, interpolators or render workers.

Scratch has 512 projected triangles and one 240×32 depth buffer: **29,736
bytes on host**, including counters/alignment. Session holds exclusive scratch
ownership through an atomic acquisition at entry and release at destruction;
core migration does not transfer ownership to another session. A second live
session paints red rather than aliasing scratch. Game enum stores only small
session state. No allocation or full-frame buffer exists in firmware.

Triangle row masks occupy two bytes per triangle instead of duplicate per-strip
index lists. Each strip checks masks and rasterizes intersecting triangles.
Capacity exhaustion drops additional triangles and increments `dropped`, never
writes past storage. Near chunks are processed first. Host test samples all
1,440 nominal 30 Hz camera frames: peak **362 projected triangles**, zero drops.
This is a capacity test, not a hardware performance measurement.

City conversion is pinned to Pico3D revision
`32e06dd4dc3af11f91b5ac27f83eee0990bf811e`. It emits 5,528 unique triangles and
288 LOD chunk references, preserves original grid-axis placement, converts
GBAR4444 to RGB565, and retains original MIT notice next to generated data:

```sh
cargo xtask drone-city
```

(Source is now `assets/drone_city/world.blend`; see its README.)

Hardware test:

1. Build/deploy diagnostics firmware using existing workflow. Set display
   target FPS to 30. Open `Games → Drone City`; Back exits.
2. Run at least one full 48-second orbit. Capture steady `DIAG` windows plus
   `strip avg ...` and `drone triangles=...` lines.
3. `strip avg` reports complete render/transfer wall time and render CPU time.
   `drone` reports last frame's preparation/raster CPU times, longest strip,
   projected triangle count and capacity drops. `DIAG task DISPLAY max_poll_us`
   captures uninterrupted display poll duration, including work outside raster.
4. Check achieved FPS and complete frame cost, not strip time alone. Check
   audio underruns, DMA stop delays, playback violations and ADC counters
   against baseline. No target-cycle or frame-rate claim exists yet.

Host correctness coverage: clipping bounds, varying depth and order independence,
strip partition equivalence, overflow reporting and complete nominal camera path.
Optional preview from exact renderer:

```sh
DRONE_PREVIEW_PPM=/tmp/drone-city.ppm cargo test -p supren-games \
  drone_sim::renderer::tests::city_path_fits_capacity_and_produces_geometry -- --nocapture
```

Earlier 40–70 KB buffer budget and per-strip-only pass criterion are research
estimates superseded by implementation above. Free RAM must retain core-0 stack
margin; 8 KiB synchronous-frame target is not total stack budget. Current user
hardware diagnostics report 276 MHz; use emitted `clock_hz` for timing analysis.

Validation: `cargo xtask pre-commit` passed. Shipping proof: 3,205 proven,
zero failures; diagnostics: 3,226 proven, zero failures. Existing
`panic_unproven` count remains 48. Shipping release main RAM: 290.04 KiB /
512 KiB; flash: 2.13 MiB / 8 MiB. `cargo xtask build-diagnostics` also passed
and generated `supren.uf2` for hardware testing. Device execution remains
unmeasured.

### Hardware baseline and Jet span port

User's pre-span run at 276 MHz: reported 26–31 FPS, average render/transfer
28.69–37.263 ms, average render CPU 23.769–33.435 ms. Sampled preparation
3.593–7.882 ms, raster 19.971–32.847 ms, longest strip 3.184–5.705 ms.
Display maximum poll reached 12.329 ms. Provided excerpt covers about 17 seconds,
not a complete orbit. Geometry drops, audio underruns, ADC overruns and CRC
mismatches stayed zero; ADC stale rate matched earlier baseline. SD round-trip
averages rose to 4.925–6.807 ms, while PCM read averages stayed 2.271–2.332 ms.
These observations suggest scheduling pressure; they do not isolate its cause.

Rasterization now follows Jet's `TriangleSpans.hpp`: sorted vertices, long
edge plus switched short edge, exact quotient/remainder stepping. Adaptation
uses four subpixels and center samples, rounds both boundaries upward and
writes `[left, right)` to preserve existing top-left fill rule. Positive
`NonZeroU32` divisors eliminate zero/signed-overflow division traps. Only edge
setup/switching divides; rows advance through integer additions and carries.
Pixel loop no longer tests/advances three edge functions or visits the enclosing
rectangle's uncovered pixels. Jet's MIT notice is retained in LICENSE-Jet.txt.

Depth remains per-pixel interpolated reciprocal depth. Each row starts with a
barycentric evaluation at its first covered pixel, then advances by addition.
Starting depth by skipping from the old bounding-box origin exposed numerical
cancellation on very skinny triangles. New row start keeps weights nonnegative;
depth is checked against an f64 test oracle, within two u16 quantization units.
Coverage is compared exactly against original bounding-box implementation across
46,656 subpixel triangle combinations, 2,000 seeded viewport triangles/strip
origins, and targeted flat/full-screen/skinny cases. Original rasterizer exists
only in host tests. Strip partition and depth-order tests remain.

Scratch layout, camera path, culling/clipping and resolution stay unchanged for
this A/B test. Per-row setup changes, so reduced pixel work does not establish
net target speedup. Repeat same hardware orbit and collect identical timing and
health logs before deciding whether to retain this optimization. Saved original
renderer at `/tmp/drone-renderer-before-spans.rs` is temporary local A/B material,
not durable source history.

Final span setup uses documented nonhorizontal-edge invariants to construct
`NonZeroU32` directly, with no zero-height fallback branches. Unsafe constructor
contract requires viewport-bounded, nondegenerate vertices and a first row
center in `[top_y, bottom_y)`; projection and raster row selection establish
those conditions. Middle-edge switching preserves positive height.

Validation: full pre-commit passed before final invariant cleanup; final drone
correctness tests, workspace Clippy, shipping/diagnostics no-panic proofs and
diagnostics UF2 build all passed after cleanup. Proof counts: 3,211 shipping,
3,232 diagnostics, zero failures; existing marker count stays 48. Comparing
matching diagnostics release ELFs to pre-span build: `.text` decreases 844 B,
`.rodata` decreases 20 B; `.data`, `.bss` and `.uninit` sizes stay identical.
Target CPU gain remains unmeasured. Temporary reverse-checked source patch:
`/tmp/drone-jet-spans.patch`; saved pre-span ELF: `/tmp/drone-span-before.elf`.

### Longer view and preparation fast paths (2026-10-10)

Hardware samples after span port show 30–31 FPS, last-frame raster times
8.464–13.019 ms, and 60-frame mean CPU times 13.037–21.434 ms. Earlier
samples showed raster times 19.971–32.847 ms. Orbit phases differ, so these
ranges establish improvement without claiming an exact speedup. Preparation
still reaches 9.295 ms; maximum display poll reaches 12.736 ms. Audio underruns
and CRC mismatches remain zero.

Preparation now uses Jet-style triangle outcodes: reject triangles sharing an
outside plane, project fully inside triangles directly, and clip only crossed
planes. Imported chunk bounds cover every referenced vertex, including vertices
outside nominal 10 m cells. Eight transformed bounds corners conservatively
reject chunks sharing an outside frustum plane before triangle work.

Chunk search expands from radius 3 to radius 5 (7×7 to 11×11 cells); far plane
expands from 60 to 80 m. Geometry storage expands from 512 to 1,024 triangles,
adding 14 KiB RAM. Full 1,440-frame orbit peaks at 899 triangles with zero drops;
scratch size is 44,072 bytes on host. Nine drone tests pass, including imported
bounds containment and 4,000 exact comparisons against original full clipping.
Additional distance adds visible geometry: net RP2350 performance remains to
be measured. No claim that longer view itself costs zero CPU.

Final shipping and diagnostics no-panic proofs pass with zero failures;
diagnostics UF2 builds successfully. Embedded Clippy checks pass. Full Clippy
command fails in host tooling compilation on 72 existing warnings outside
drone sources; unrelated cleanup remains outside this change.

### Cached triangle area (2026-10-10)

Longer-view hardware run reaches 899 triangles without drops. Most supplied
60-frame windows hold 30–31 FPS; one reaches 28 FPS with last-frame raster
28.290 ms. Preparation ranges 2.123–4.392 ms. Audio underruns and CRC mismatches
remain zero. Raster work dominates, including a slow frame with only 356
triangles: projected coverage matters more than triangle count alone.

Each prepared triangle now stores its positive reciprocal area. Raster strips
reuse it instead of repeating integer edge evaluation and floating division.
One additional f32 per triangle costs 4 KiB static RAM; no per-pixel behavior,
view distance, or LOD changes. Expected gain needs hardware measurement.

Cached-area change: nine drone tests pass; shipping and diagnostics no-panic
proofs pass with zero failures; diagnostics UF2 builds successfully.

### Software fixed-point depth baseline (2026-10-10)

Cached-area hardware comparison shows no consistent gain: similar ~899-triangle
samples rasterize in 16.369 versus 16.363 ms; slow ~356-triangle samples in
28.290 versus 28.200 ms. Removed cached field to reclaim 4 KiB RAM.

Depth now retains float barycentric evaluation at each span start, then uses a
signed Q14 accumulator and slope. Pixel loop shifts depth to integer and adds
slope; no per-pixel float addition or float-to-integer conversion. Signed i32
has headroom for clipped u16 depths. Slope truncation contributes less than
240/16384 depth units across a full-width span; total geometric/float error is
checked against high-precision oracle. Final unused advance wraps harmlessly.
Geometry, LOD, view distance, pixel coverage, and strip scratch remain unchanged.
This is software baseline for later RP2350 interpolator comparison; interpolator
hardware is not used yet. Hardware gain remains unmeasured.

### RP2350 interpolator depth experiment (2026-10-10)

Software Q14 hardware samples remain roughly 14–17 ms raster in common scenes,
with one 27.691 ms sample. No clear improvement over float baseline; health
counters remain clean. Next build enables games' `rp2350-interpolator` feature
through firmware's `board-feather-rp2350` feature. Host always uses software.

INTERP0 on both cores is reserved exclusively for Drone City. No other current
task or interrupt accesses it. Setup and pixel reads are synchronous and never
await; scheduler migration cannot split active span setup/consumption. Each
triangle configures lane 0 ADD_RAW to retain Q14 accumulator and signed wrapping
slope, lane 1 CROSS_INPUT/SHIFT=14/MASK=0..15 to extract current depth, BASE1=0.
Each span writes ACCUM0, and each pixel reads POP_LANE1, updating both lanes.
ACCUM1 feedback is unused. No locks, IRQ masking, or extra static scratch.

Addresses and configuration follow Raspberry Pi's RP2350 register definitions:
https://github.com/raspberrypi/pico-sdk/blob/master/src/rp2350/hardware_regs/include/hardware/regs/sio.h

Host tests check software depth against configured lane arithmetic model,
including negative slopes and wrapping extremes. Host cannot validate actual
MMIO or timing. Hardware run must confirm image correctness and performance;
configuration writes and per-pixel MMIO can erase arithmetic savings.

Interpolator build: eleven host tests pass; shipping and diagnostics
no-panic proofs pass with zero failures. Diagnostics UF2 builds successfully.
RP2350 image correctness and timings await hardware test.
### Software span pairs; rejected culling experiment (2026-10-10)

Hardware interpolator comparison shows no consistent gain. Matching slow scene
raster changes from 27.691 to 28.096 ms, another from 17.001 to 18.613 ms.
Removed MMIO implementation and feature; firmware returns to software Q14.

Pico3D renderer rejects backfaces, but imported city contains open geometry.
Across 48 orbit views, blanket backface rejection creates 209,070 sky holes.
Offline identification of watertight, consistently outward-wound components
limits rejection to safe solids: projected triangles fall from 24,198 to
23,986 across those views, with zero sky holes and two changed pixels. Under
1% reduction does not justify asset metadata and runtime branches. Culling
experiment discarded; city remains two-sided.

Software raster spans now process two pixels per loop iteration, with separate
reciprocal-depth tests and conditional RGB565 writes for each pixel. Odd final
pixels use same operation. This follows Jet approach of specializing span work;
it preserves full resolution, depth precision, geometry, distance, and buffers.
No new static RAM. Intended saving is loop overhead; target gain requires same
orbit hardware comparison. Ten drone tests pass, including exhaustive span
coverage, depth oracle, strip partition invariance, and complete city orbit.

Final validation: formatting passes; shipping proof reports 3,215 proven and
diagnostics 3,236 proven, both zero failures. Existing 48 panic_unproven markers
unchanged. Diagnostics UF2 builds successfully; hardware timing pending.

### Four-pixel span experiment (2026-10-10)

Paired-loop hardware samples show common last-frame raster times 10–14 ms,
versus prior common 14–17 ms samples. Supplied windows hold 30–31 FPS, display
CPU 45–58.5% of one core, zero dropped triangles and audio underruns. Orbit
phases differ; these ranges do not establish an exact percentage speedup.

Next experiment unrolls four pixels per span iteration instead of two, retaining
independent depth tests and conditional writes. Remaining zero to three pixels
use scalar loop. No geometry, distance, depth precision, or static RAM changes.
Extra unrolling can increase register pressure and code size; keep only if
hardware comparison shows useful gain. Repeated RM2 probe logging is disabled
in both paired and four-pixel comparison builds.

Validation: ten drone tests and formatting pass. Shipping and diagnostics
no-panic proofs pass with zero failures; diagnostics UF2 builds. Assembly
contains four depth tests per group, but adds register spills, so target
comparison must establish whether reduced loop control outweighs those costs.

### Isolated paired span kernel (2026-10-10)

Four-pixel hardware run provides no consistent gain over pairs: common raster
10–14 ms, display CPU 46.9–58.6%, and 30–31 FPS. Reverted to pairs.

Reviewed Jet Renderer.cpp depth rejection: nearest-depth saturation skips
pixels, while painter and FAST_Z specializations remove accurate per-pixel
depth. Saturation offers little opportunity in this scene; painter/constant
depth would alter overlap correctness. Those paths remain unused.

New experiment puts paired span processing in a non-inlined synchronous helper.
Triangle and edge setup state no longer competes for pixel-loop registers.
One call per nonempty span trades call overhead for reduced register spilling.
No image, distance, depth, or static RAM changes; hardware result required.

Span helper owns a copy of Q14 accumulator and slope: caller resets depth at
each row, so no accumulator writeback is needed. This prevents reference
aliasing from forcing per-pair accumulator stores.

Final isolated-kernel build passes ten drone tests, formatting, shipping and
diagnostics no-panic proofs (zero failures). Diagnostics UF2 builds. Assembly
keeps depth accumulator in registers without per-pair writeback; target timing
must weigh this against per-span call overhead.

### Isolated span hardware result (2026-10-10)

Hardware sample after helper build: raster 11.0–15.2 ms in most frames, with
20.1 and 19.8 ms outliers; 30–31 FPS. DISPLAY varies 50.5–61.2% of one core.
No dropped triangles, audio underruns, or CRC mismatches. Different orbit phases
prevent direct matched-frame comparison; no consistent gain over inline paired
loop appears. Removed helper and restored inline paired loop.

### Incremental depth row weights (2026-10-10)

Adapted Jet incremental edge evaluation to span-start depth setup. Three
integer edge weights at column zero are computed once per triangle/strip.
Each row advances them by exact integer Y derivatives; first covered pixel
adds integer X derivative times its column. Only then are covered weights
converted to float in original evaluation order. This removes repeated edge
function products without float extrapolation or accumulated float drift.
Viewport bounds keep integer intermediates within i32. Pixel loop, geometry,
LOD, distance, and static buffers remain unchanged. Target gain is unmeasured.

Validation: ten drone tests, formatting, shipping/diagnostics no-panic proofs
(zero failures), and diagnostics UF2 build pass. Target performance awaits run.

### Two-delta depth interpolation (2026-10-10)

Using edge weights summing to triangle area, depth now interpolates from vertex
C with two depth deltas. This computes two normalized depth steps once, then
uses two weighted terms at each span start and for X slope. It removes one
multiply per setup and pixel interpolation while retaining per-pixel Q14 depth
and depth testing. Reassociation can shift floating-point rounding slightly;
depth oracle and frame tests pass within existing tolerance. Hardware speedup
awaits measurement.

### 100 m city view (2026-10-10)

Extended far plane from 80 to 100 m and chunk search radius from 5 to 8, exposing
more of imported 120 m city. Full-orbit host test peaked at 1,683 projected
triangles with zero drops. Increased fixed triangle capacity from 1,024 to 2,048;
Scratch now uses 72,744 bytes, adding 28 KiB static RAM. Hardware frame cost and
image quality need measurement before extending view farther.

Correction: host test measures Scratch at 101,112 bytes at capacity 2,048
(40-byte `ScreenTriangle`), not 72,744.

### RAM-resident hot paths and slimmer triangles (2026-10-10)

Baseline, full 48 s orbit at 30 fps (`DRONE_BENCH_END run=1`): triangles
596/1,071/1,686 (min/avg/max), prepare 2,582/4,419/6,669 µs, raster
9,791/15,543/23,392 µs, CPU 12,506/19,963/26,903 µs, zero drops.

Disassembly before this change: whole draw path was inlined into the 7.2 KB
`GamesHost::draw_raw_strip` in flash. Pair loop reloaded depth step from stack
and triangle color from memory every pixel pair.

Changes, with geometry, LOD, view distance, resolution and depth precision
unchanged:

- `Scratch::draw` (with `rasterize` and span helpers inlined),
  `prepare_chunk` and `project_projected` are `#[inline(never)]` in
  `.data.ramfunc`, like `Ink::step`. Adds 6,462 bytes of RAM-resident code.
- Triangle color is copied to a local before the span loop. Pair loop now has
  no stack or color loads: one depth load per pixel, conditional depth and
  color stores.
- `ScreenTriangle` stores only vertex C depth (`qc`); raster never read the
  other two. Strip masks moved to a separate `bands: [u16; 2048]`, so strip
  scans read 2 bytes per triangle instead of striding 40. Triangle record
  falls from 40 to 32 bytes; Scratch from 101,112 to 88,824 bytes on target.
  Net RAM about 5.8 KB lower including the RAM code.

Validation: eleven drone tests pass (clipping test now recovers vertex depths
from stored plane; fast-path clipping compares `qc` and all slopes).
Shipping 3,223 and diagnostics 3,241 proven, zero failing; 48 markers
unchanged. Diagnostics UF2 builds. Hardware result pending: compare
`prep_us` and `raster_us` against baseline above.

Hardware result: prepare 2,193/3,514/5,047 µs (avg −20%), raster
8,599/13,508/19,991 µs (avg −13%), CPU 10,911/17,022/22,797 µs (avg −15%),
triangles 596/1,069/1,681, zero drops, 30 fps.

### Overdraw measurement and quad rasterization (2026-10-10)

Host counters (pose-determined, so equal to hardware) over the orbit: overdraw
1.42× average, 2.93× max; 11,368 spans per frame averaging 9.6 pixels. Per-row
setup (about 80 instructions with stack spills) costs as much as the pixels, so
pixel-loop tuning cannot fix the remaining raster time; fewer spans can.

The converter now merges triangle pairs that share an edge, have
the same color, are exactly coplanar (integer test) and strictly convex into
quads: 8,268 primitives become 6,164 (2,104 quads). `IndexedTriangle`/`TRIANGLES`
become `IndexedPolygon`/`POLYGONS` (`[u8; 4]`, triangles repeat their last
vertex). Converter output was first checked byte-identical to the previous
`city.rs` at the pinned Pico3D revision.

`spans::PolygonSpans` replaces `TriangleSpans`: same exact Jet edge stepping,
generalized to left/right chains walked from the top vertex. Each chain only
steps from vertices at or above the row, so every edge keeps positive height
regardless of convexity. Projection rejects quads that rounding made
non-convex and submits their two triangles instead. Clipping takes up to four
input vertices (at most ten after six planes) and still fan-triangulates.
Depth plane comes from the first three vertices.

Host results: spans per frame 11,368 → 9,283 (−18%); peak primitives 1,683 →
1,198 (−29%); overdraw unchanged (identical coverage). Across 48 orbit frames,
322 pixels differ (worst frame 31 of 76,800), all depth rounding where
coplanar surfaces meet. Raster counters now compile in host tests only.

Tests: 14 pass, including exhaustive quads on a 5×5 subpixel lattice and 2,000
viewport quads checking quad coverage equals its two triangles exactly, plus
non-convex fallback. `ScreenPolygon` is 36 bytes (Scratch 97,024 B, +8 KB);
`.rodata` falls 12.5 KB. Capacity stays 2,048 for 1,198 peak; 1,536 would
recover the RAM with 28% headroom if wanted. Proofs: 3,222 shipping and 3,240
diagnostics proven, zero failing.

Hardware (48 s orbit, avg/max): prep 3,514/5,047 → 3,547/5,091 µs (flat);
raster 13,508/19,991 → 13,202/19,784 µs (−2.3%); cpu 17,022/22,797 →
16,750/22,680 µs (−1.6%). Polygons per frame avg 808. Span cut saved ~0.3 ms,
so a span costs roughly 40–60 cycles, not the earlier "as much as the pixels"
claim. Disassembly estimate for draw (pixel loop ~13 cycles/px, row overhead,
per-strip polygon setup, sky/depth clear) sums to ~8 ms, leaving ~5 ms of
measured raster unexplained (candidates: IRQ preemption inside wall-clock
timing, bus contention). Next: confirm where that time goes before more
single-core micro-tuning; two-core strip split is the remaining large lever.

## Flight physics and bench mode (2026-10-10)

DIAG during the quad-round bench: DISPLAY 543‰ (~18 ms/frame at 30 fps);
interrupt-executor ADC task 26‰, ADC_PROCESS 33‰. Interrupts cannot explain the
~5 ms gap between the disassembly estimate and measured raster; the estimate
was low. Cores sit at 362‰ and 417‰ (task + scheduler), so the second core has
real headroom if parallel strips are ever needed.

`drone_sim/physics.rs` adds a rate-mode (acro) quad model:
- Body axes as world unit vectors, Gram-Schmidt each step (`right × forward = up`).
- 4 fixed 1/120 s steps per 30 Hz frame, driven by frame count, not wall time.
  Same sticks give the same flight.
- Rates: 600°/s full stick, 0.4 cubic expo, 2% deadband. Thrust 4 g (hover at
  25% throttle), linear + quadratic drag (~42 m/s terminal), ground plane only.
- FPV camera tilted 20° up from the body.
- `StickMode` 1–4 maps HID axes `[left x, left y, right x, right y]` (from
  `adc::hid_axes()`). Persisted as `DroneOptions` through the normal game
  options flash key.

Sticks reach the game through `GamesHost::set_sticks`, called before every
`tick` (game input is event-driven, so `GameControls` would go stale).

Renderer camera is now a full basis (`renderer::Camera`); orbit pose is
`Camera::orbit(ms)`. Orbit host counts are unchanged (spans 9,284 vs 9,283 from
rounding). Spawn moved off the 10 m wall along x≈0 to open ground (15, 0.3, 5)
facing −X.

Controls (superseded the same day by the menu below): Start ran the bench, X
cycled stick mode.

### Menu and settings

Drone City opens on a title menu (Fly, Benchmark, Settings, Back) drawn with
the shared game-menu widgets through `GamePlugin::draw`; flight and bench use
`draw_raw`. Settings page uses `ui::controls::edit_options` (confirm saves,
back cancels), persisted as `DroneOptions` (`options.rs`):
- Stick mode 1–4 (default 2).
- Camera tilt 0–60° in 5° steps (default 20°).
- Thrust-to-weight 1.5–8.0 g in 0.5 steps (default 4.0; hover = 1/TWR).
- Full-stick rate 200–1500°/s in 50 steps (default 600).
- Expo 0–100% in 5% steps (default 40%).
`DroneOptions::tuning()` converts to the physics `Tuning`.

In flight: A resets to spawn; Back or Start returns to the menu. The bench is
exactly 48 s of frames and returns to the menu; Back aborts it.
`DroneSim::stats()` is `Some` only on the bench page. The display task closes a
run at 48 s or when stats disappear: END if at least 47 s ran, else
`DRONE_BENCH_ABORT`. A new run starts only after stats have been absent once.

Host test `scripted_flight_fits_capacity` flies 60 s at 25 m with an altitude
hold and 180° turns through the real physics and renderer: peak 1,083 polygons,
no drops. Not yet hardware-flown; physics constants are first guesses.

#### Settings round 2 (2026-10-10)

- Stick mode moved to `GlobalSettings.stick_mode` (Settings > Global, Mode1..Mode4). Core maps HID axes to `supren_games::input::Sticks` and hands them to the game. Settings `VERSION` 3 -> 4: first boot wipes the storage region (settings, calibration, game data).
- Drone settings: camera tilt 0-75 deg in 1 deg steps; thrust 1.5-8.0 g in 0.1 g steps; quadratic drag 0.000-0.100 (default 0.020; linear 0.1 stays fixed); Betaflight-type rates per axis (RC rate 0.01-2.55, super rate 0.00-1.00, expo 0.00-1.00, 0.01 steps, defaults 1.00/0.70/0.00 = 666 deg/s).
- Rate math is `applyBetaflightRates`: expo `x*|x|^3*e + x*(1-e)`, RC rate above 2.0 gets `+14.54*(rc-2)`, super factor `1/clamp(1-|x|*sr, 0.01, 1)` on pre-expo stick, 1998 deg/s limit. 2% center deadband before it.
- Settings list scrolls, 8 rows visible.

#### Map round 1: bounds, horizon, grass (2026-10-10)

- Converter drops flat y=0 grass (color 0x13a0): 6,164 -> 5,945 polygons; pure-grass chunks now empty. `city::GROUND_COLOR` exported.
- Background fill per row splits sky / ground at the horizon from the view basis (`right.y, up.y, forward.y`), so ground runs to the horizon and rolls correctly. Same cost as the old flat clear.
- Drone clamped to |x|,|z| <= 59.7 m and y <= 40 m; velocity zeroed on contact. Orange fence at the map edge: posts every 20 m, rails every 10 m up to the ceiling, one quad each, built per frame in `prepare_fence`.
- Host orbit path vs previous: peak 1,198 -> 1,205 polygons; overdraw avg 1.42 -> 1.24; spans 9,284 -> 9,415. Grass removal alone: spans 8,746, overdraw 1.22. Posts every 10 m cost +13% spans (tall thin posts = one span per row), hence 20 m.
- Bench numbers are not comparable with earlier runs; new hardware baseline needed.

#### Map round 1 hardware result and ceiling box (2026-10-10)

- Hardware bench (round 1): raster 13,202 -> 12,721 us avg (-3.6%), prep 3,547 -> 4,084 us (+15%), cpu 16,750 -> 16,805 (flat).
- Prep regression cause, confirmed from symbols: the fence added a second caller of `clip_polygon_with_codes`, so it stopped inlining into `prepare_chunk` (RAM) and became a standalone flash function; `project` likewise. Without the fence, `prepare_chunk` is 0x1160 bytes with both inlined. Both now `#[inline(always)]`; `prepare_chunk` back to 0x1156 in RAM, fence code stays in flash.
- Ceiling 40 -> 60 m. Box: wall posts every 30 m, rails every 10 m, ceiling grid every 20 m; whole walls/ceiling skipped when outside one frustum plane. Host orbit: spans 9,690 (round 1 build 9,415), peak 1,218.

#### Map round 2: detail, HUD, roofs, collisions, sky (2026-10-10)

- Hardware bench after the inline fix: prep 3,759 us, raster 13,058 us, cpu 16,818 us (flat vs 16,750 before the map work). User accepted the CPU.
- Full detail (LOD0) out to chunk ring 2 (was 1) to stop lamp posts popping. Host orbit spans +5%.
- HUD setting (drone settings, default off): FPS (drawn frames per second, counted in `prepare_draw`), altitude, speed, drawn into the top strip through `WindowedTarget`.
- Roofs, in the converter: rasterize LOD0 from above at 0.25 m (highest surface per cell, wall tops marked along their edges), priority-flood from the map edge, then enclosed areas of 4-150 m2 get a flat roof at the flood level, shaped as the convex hull of wall-top corners at that height. The hull must cover 0.95-1.6x the open area, otherwise the area is reported and left open. Result: 5 roofs (16, 10, 15, 15, 14.16 m); the 21.4 m skybridge has sloped tops and is already covered, so it is skipped. Streets and the park inside walls are 409+ m2 and stay open. +14 polygons.
- Collisions (`collide.rs`): 0.3 m sphere against LOD0 polygons in the 3x3 chunks around the drone, chunk and polygon bounds rejected in map units first. Push out on the side the drone came from (no tunneling at 60 m/s), remove velocity into the surface (slide), floor contact (normal y > 0.7) gets ground friction.
- Sun disc drawn in the background fill (fixed direction, 11 px); 9 flat hexagon clouds at 45 m (two quads each), layer culled as a whole.
- Bench orbit now includes roofs, clouds and wider LOD0: host orbit peak 1,257, spans 10,458, overdraw 1.37. New hardware baseline needed.

#### Map round 3: culling, props, clouds (2026-10-10)

- Hardware bench (round 2 build): prep 4,021 us, raster 14,728 us, cpu 18,749 us avg (max 27,288). +11.5% over the previous build.
- Pico3D culls back faces (`render_triangle.cpp`), so its map winds front faces consistently. The renderer now culls too: front faces have negative `edge` area (`FRONT_SIGN`). Fence stays two-sided (`Scratch::two_sided`). Host orbit: spans 10,458 -> 6,579, overdraw 1.37 -> 0.79.
- Culling made walls invisible from behind; from the air the city's outer facades vanished. Converter adds a reversed copy (same color) of every vertical triangle whose back faces open ground (surface under 0.5 m, 0.375 m behind its center): +952 polygons, host spans 8,321.
- Roof winding fixed (outline roofs were counter-clockwise from above, i.e. back faces).
- Lamp popping: LOD1 lacks small props (lamp posts, lamp heads with Pico3D's night-glow shaders 11-19, bollards). Converter copies every LOD0 object (triangles connected by shared vertices) with a footprint of at most 1 m that LOD1 has no vertex near into LOD1: 350 triangles. Widening LOD0 (round 2) only moved the pop.
- Clouds: 8 clouds of 3 puffs; a puff is a flattened hexagonal prism (white top, gray sides, blue-gray underside), outward-wound and culled; whole clouds culled by bounding box.
- Facade bodies tried and dropped: the city is a stage set (outer facades face inward with open fields directly behind), so "hollow block behind a facade" and "open land" cannot be told apart automatically. Extruded boxes landed in the park and cost +46% spans. Roofs for enclosed areas: still the 5 outline roofs plus the skybridge cell roof; the large enclosed areas are all streets (every cell has a road or sidewalk floor).
- Collision test retargeted: the old start point lay on another building's wall plane.
- Host orbit final: peak 1,044, spans 8,678, overdraw 1.09.

#### Map round 4: backfill to the border, far floors, wall caps, new orbit (2026-10-10)

- Hardware bench (round 3 build): prep 5,072 us, raster 12,255 us, cpu 17,328 us avg. Culling cut raster 17%; prep rose 26% (more polygons; cloud sincos per frame).
- Backfill (converter): every patch of open land (no floor polygon, nothing over 0.5 m) touching streets for under 20 m becomes one block out to the map edge, at the most common height of the facades (>= 4 m) nearest its cells along X or Z. The park (roads cross it, 70 m and 50 m of street edge) stays open. 4,806 m2. Roofs as cell rectangles (fewer of row- or column-merge per chunk); walls where a block stands above its neighbor, none on the map edge. Per-chunk heights were tried first: neighbors 1 cm apart (10.00/10.01 m) left a sub-pixel step that rasterized as a dotted hairline.
- Hairline cracks between roof rectangles: a corner of one rectangle on another's edge becomes a vertex of that edge too (all chunks, same height); such rectangles fan from a corner with clean sides, else the center. A 3 cm overlap instead broke vertex sharing and overflowed a chunk's 255 vertices.
- Far floors: LOD1 lacks some street/sidewalk floors (172 m2 of bare ground seen from above on the city side). Converter copies every upward-facing LOD0 triangle LOD1 covers none of. Bare after: LOD0 0 m2, LOD1 3.6 m2 (partial overlaps left out on purpose).
- Wall caps: building-height wall cells nothing covers from above get a cap at their height (thick wall tops, e.g. the 10 m wall at x = 0).
- Renderer: back faces rejected right after projection in `prepare_chunk`; cloud hexagon from a constant table; LOD0 chosen by 3D distance to the chunk bounds (20 m) instead of chunk ring, so high flight uses LOD1. Straight down from 59 m: 2,048 polygons with 103 dropped before, 1,893 with none after.
- Bench orbit moved: the old 8 m orbit around the origin flew through new blocks. Now centered on the city (-25, 0), radius 28 m, 26 m up, pitched down 0.7 rad. Heavier by design (whole city in view): host spans 14,857 avg vs 8,725 on the old path. Not comparable with earlier runs.
- Map: 8,926 polygons (LOD0 5,300, LOD1 3,626; original 4,143 / 2,021). Scratch 99,016 B (+2 KB, max 240 vertices per chunk).

#### Map round 5: per-facade blocks (2026-10-10)

- Hardware bench (round 4 build, new city orbit): cpu 26,134 us avg, 31,173 max; prep 7,435; raster 18,698; 1,438 of 1,440 frames.
- Review tool (scratchpad `planview.py`): orthographic top view of `city.rs`, topmost upward-facing polygon per 0.25 m cell, magenta where none. Both LODs cover the city half fully from above; the problem was shape: round 4 made the land around the street canyon one flat plateau at the patch's most common facade height (7-10 m), with taller facades left as thin planes.
- Backfill now per facade: each wall at least 2 m long and 4 m tall on a patch edge pushes a block straight back up to 10 m at its own height; overlaps go to the taller block (rectangles, no diagonal seams); cells no block reaches take the lowest block straight along their row or column; props and dividers lower than the block with no street beside them are absorbed. Facade heights within 1 m share the lowest (`block_levels`), so neighbors differ by a full step or not at all; facades stand up to 1 m above their block as parapets. Earlier attempts: nearest-facade-wins made 45-degree staircase seams and overflowed a chunk's vertex budget.
- Block walls take the block's most common facade color (per-cell facade color striped them), and start above any existing wall within 0.5 m beyond them (two walls that close interleave at a distance).
- Chunk-border cracks: each chunk's vertices are placed from its own origin, so a border point rounds differently on each side; generated roof and wall points on a border now reach 24 units (2.3 cm) past it.
- Host city orbit: spans 16,503 avg (round 4: 14,857), peak 1,840. Map 9,568 polygons. Expect the hardware bench over budget at its peaks until the next performance pass.

#### Performance round: second-core raster (2026-10-10)

- Hardware bench (round 5 build): cpu 28,771 us avg, 33,988 max (over the 33.3 ms budget); prep 8,302; raster 20,469; 1,385 of 1,440 frames.
- Cost model from the hardware runs: raster grew 7.3 ms for +7,200 spans but only +8,000 pixels, about 1 us per span, so spans (polygon rows) dominate, not pixels. Host experiments on the city orbit: dropping LOD1 props, far floors or back sides each cut spans only 1-3%; culling polygons under 2 px2 cut peak polygons 1,840 -> 1,402 but spans 2%. The high view simply holds the whole city.
- Second core: each strip splits in half. `Scratch::draw_shared` offers the bottom half (`parallel.rs`), rings the other core's SIO doorbell through the board hook `__supren_raster_doorbell`, and draws the top half. The doorbell interrupt (`SIO_IRQ_BELL`, priority P2, below the ADC executor at P1) claims and draws the offered half; if it has not claimed it when the top half is done, the drawing core draws it itself, so a busy or paused core never stalls a strip. Both halves run the same RAM function `draw_band`; each uses its own rows of the existing depth scratch, so no new RAM. Enabled on both cores at boot; `set_helper_ready` only after both.
- A helper task woken by `Signal` was tried first: waking a task from the verified draw path is an indirect `Waker::wake` call the no-panic checker cannot prove; the doorbell is a register write and a direct call.
- Host test runs the helper on a second thread and checks strips match single-core drawing exactly over the orbit and that the helper drew halves.
- Hardware bench (second-core raster): 1,458 frames, 30 fps; raster 20,469 -> 12,515 us avg (-39%, max 15,137); cpu 28,771 -> 20,849 avg, 33,988 -> 24,489 max, now inside the 33.3 ms budget with ~9 ms headroom. Prep unchanged at 8,334 avg, 10,500 max.

#### Map source in repo, converter in Rust (2026-10-10)

- `assets/drone_city/`: Pico3D's `world.blend` and Blender exporter, the exported `chunk_data.cpp`/`.h` (converter input, so building needs no Blender), MIT license, and `Textures/`. Upstream never committed the textures; the 11 PNGs were rebuilt from the 4-bit pixel data in `chunk_data.cpp` (values stored as v*17+8 so the exporter's `int(pixel * 15)` reads back v). One image path in the .blend pointed at the author's home directory (`firescroll.png`); rewritten in place to `//../Textures/firescroll.png`.
- `tools/convert_drone_city.py` replaced by `cargo xtask drone-city` (`xtask/src/drone_city.rs`). Python set iteration made a few tie-breaks (block colors, rectangle order) depend on hash order; the port uses sorted order instead. Verified by pinning the same order in the Python and comparing: city.rs byte-identical apart from the header. Polygon/vertex counts, colors and chunk bounds unchanged from the previous city.rs; only polygon order moved.

#### Blender world is the final world (2026-10-10)

- The converter's output (Pico3D chunks plus roofs, backfill blocks, wall caps, LOD1 props/floors, back sides, grass dropped) was baked once into a new `assets/drone_city/world.blend`: 208 chunk objects in collections LOD0/LOD1 (LOD1 hidden), a Ground plane, colors as a corner color attribute. Repeat chunks are expanded, so the Blender scene looks like the game. 336 KB, down from 2.6 MB.
- `cargo xtask drone-city` now runs Blender headless (`export_scene.gltf`, active colors, modifiers applied, collections as nodes), reads the glb, assigns each triangle to the chunk holding its center, and packs. The Pico3D exporter, `chunk_data.cpp`, textures and all patching code are gone.
- Back sides: a face and its reversed copy share vertices, which Blender drops on import (251 faces). They are now one face with material Two-sided (`doubleSided`); the converter adds the reverse.
- Round trip verified: all 13,678 baked triangles come back from Blender with identical positions, winding, colors and LOD. Rendered views match the previous city.rs apart from a few hundred pixels where quads pair differently.
- Identical chunks (any LOD) stored once: 70 shared. 9,568 -> 7,727 polygons, 15,215 -> 13,210 vertices; max 234 vertices per chunk.
- Map edits (2026-10-10): the 22 edge chunks' full-detail hills replaced with the LOD1 hills (hill colors 0x7321 0x82c1 0x8ba1 0x9361 0x9c42 0xa3e2; 26 faces fewer each), and the campfire chunks (x 40-50 m, z -50 to -30 m) use their full geometry in LOD1 too, so the hut roof, logs and fire no longer pop in. Chunk sharing now ignores triangle order: 82 chunks shared, 6,608 polygons, 11,983 vertices.
- One level of detail (2026-10-10): LOD switching removed. The renderer and collisions use one chunk table (`city::CHUNKS`); `world.blend` keeps only the former LOD1 geometry in a `Map` collection (3,534 polygons, 6,479 vertices). Collision tests every chunk's bounds instead of the 3x3 around the drone, so a large polygon is found however far it reaches past its chunk. The converter splits a triangle at chunk borders only when it cannot be stored relative to the chunk holding its center.
- `assets/drone_city/example.blend`: a generated example town (crossroads with sidewalks and lamp posts, nine-block quadrants of towers with window bands and pitched-roof houses, park with trees, pond and paths; baked side shading). 1,421 polygons. Copy over `world.blend` to fly it.

#### Selectable worlds (2026-10-11)

- `drone_sim/world.rs`: `World` (size in chunks, chunks, vertices, polygons, ground color, spawn and heading). The renderer, collision, physics edge clamp and fence take the selected world; the settings page has a World row (`DroneOptions::world`, wraps; a stale index falls back to the first world).
- `cargo xtask drone-city` converts every `assets/drone_city/*.blend` into `drone_sim/worlds/<name>.rs` plus a generated `worlds/mod.rs` list. The Ground collection's extent sets the map size; an empty named `Spawn` sets the start (facing its +Y). All worlds convert before any file is replaced.
- Heights use 1/512 m (x and z stay 1/1024 m), so stored vertices reach 64 m, above the 60 m ceiling.
- New generated worlds: `town` (200 m, 4,965 polygons, 11,615 vertices, 13 race gates) and `mountains` (160 m 5 m-grid terrain with valley floors left to the ground fill, 3,001 polygons, 9 gates). Mountains at 240 m was tried first: from the valley most peaks were past the ~85-100 m draw distance (8 chunk rings, FAR 100), so 160 m.
- Host orbit load (spans avg/max, peak polygons): city 16,084/20,638/1,852 (about 21 ms on hardware); town 9,057/11,081/806; mountains 2,874/4,571/511. World size does not change frame cost; only the density within the draw distance does.

#### Draw distance and bigger worlds (2026-10-11)

- FAR 100 -> 160 m; chunk rings now follow FAR (`CHUNK_RINGS = FAR / 10 + 1` = 17; before, 8 rings stopped at about 80 m, short of FAR 100). Clouds spread with the map size.
- Level of detail without switching: polygons whose projected area is under 1 px (`MIN_AREA`, in the back-face test) are skipped. At FAR 160 it cuts orbit peaks city 1,983 -> 1,679, town (200 m) 1,609 -> 1,089; a town aerial view 1,927 -> 1,267 polygons with 32 pixels different from drawing them all.
- Town and mountains regenerated at 300 m (town 5x5 roads, 36 blocks, 20 gates: 10,727 polygons, 23,932 vertices; mountains 14 peaks, two lakes, 15 gates: 8,623 polygons, 10,709 vertices).
- Host orbit at FAR 160 (vertices transformed avg, spans avg, peak polygons): city 4,872 / 16,514 / 1,679 (about 21 ms on hardware); town 8,445 / 11,381 / 1,340; mountains 2,903 / 8,930 / 1,600. Ceiling-corner and center views of the 300 m worlds stay at or below 1,404 polygons and 11,400 spans. Not yet measured on hardware.

#### Races, picker, flicker, dual-core prep (2026-10-11)

- World is no longer a setting: the title menu is Fly / Race / Benchmark / Settings, and the first three open a world picker (Race lists worlds with gates).
- Race: `World::gates` from Blender Cube empties `Gate NN` (center, half width/height axes, way through). `race.rs`: a gate counts when a frame's flight segment crosses its plane forward inside the opening (plus the drone's radius); the clock starts at the start gate and stops on crossing it again after all others; best lap per session. The drone starts 10 m before the start gate. HUD shows gate n/N and time; a finish banner shows lap and best (A again, Back menu). The renderer draws the course as a camera-facing Catmull-Rom ribbon through the gate centers (about 2 px wide at any distance), with the stretch into the next gate and its outline in yellow. City gets a 10-gate course (two gates stand on roofs, heights from the map data); mountains 15 gates.
- Town flicker: windows were faces 3 cm in front of walls, paths and ponds 2 cm above lot tops, dashes 2 cm above roads; with 16-bit 1/z depth that is under one depth step past ~20 m. Rebuilt with nothing stacked: walls are alternating wall/window strips, roads are lanes plus dash/gap pieces, lot interiors are the ground fill with paths, ponds and field lines laid on it, gate bars stop at the posts without end faces.
- Mountains terrain 5 m -> 10 m grid: 8,623 -> 4,527 polygons; orbit spans 8,930 -> 5,986, peak polygons 1,600 -> 828.
- Dual-core prepare: `Scratch` holds two `Part`s (each half the polygon capacity plus its own vertex scratch, +6 KB RAM). Chunks split as a checkerboard; the odd part is offered to the other core through the same doorbell job slot as raster halves (now `Job::Band` / `Job::Prepare`), taken back if unclaimed, so output is identical either way (host test compares one- and two-core frames pixel for pixel in every world, with the course on). Not yet measured on hardware.

#### Big race worlds (2026-10-11)

- Clouds: the 120 m cloud layout tiles over the whole map, skipping clouds past FAR, instead of stretching 8 clouds over it. Clouds go to the second core's share (fence and course stay on the first) so neither half of the polygon capacity fills first.
- Collisions search the drone's chunk and neighbors widened by `World::reach` (the converter's largest polygon overhang past its chunk, in chunks: city 2, town 1, mountains 3) instead of every chunk; a 600 m map would otherwise test 3,600 chunk bounds per physics step.
- Benchmark orbit per world (`World::orbit`, from an `Orbit` empty; default is the city's circle).
- New worlds (all raceable): canyon (600 m; 3,581 polygons, 2,415 of 3,600 chunks shared because the plateau is flat; 22 gates incl. a dive gate), archipelago (600 m ocean, 5,089 polygons, 21 gates incl. a dive into the volcano), skylands (500 m, floating islands, 3,792 polygons, 14 floating gates through the castle gateway). Dive gates: generator `dive_gate`, marker +Y down; crossing test is orientation-free.
- Host orbit load (spans avg/max, peak polygons): canyon 5,885/7,285/662, archipelago 3,563/4,535/426, skylands 3,533/5,585/636 (city 16,773/20,997/1,730 for reference). Firmware 3.24 MB of 8 MB.

#### Garage, 1 km canyon, island ponds (2026-10-11)

- Converter: triangles too big for one chunk are cut at every third chunk border (pieces up to 30 m always fit the i16 range) instead of every border. Fewer pieces: garage 5,250 -> 4,880 polygons, canyon and archipelago about 100 fewer. Each piece's corners all count against its center chunk's 256-vertex limit, so the generator cuts long faces in crowded places (garage slabs, parapets, ramps) into 10 m pieces itself.
- Garage (300 m): four-level garage (ground plus three 5 m decks), three ramps in a side lane with holes in the deck above each, cars, stair tower, downtown towers and a skybridge; 16 gates, inside ones standing on the floor (4 m x 2.6 m) and each in its own chunk. From 58 m up the whole map is in view, so the polygon budget set the detail: no stall lines (two polygons a stall; stall rows are a darker shade instead), five-face wedge cars, column sides only, low-rise blocks at the edge. Orbit spans 9,864/13,888, peak 1,544; worst top-down view 1,785 polygons without the course.
- Canyon rebuilt at 1000 m: 2.2 km main loop, four tapering side canyons, a rolling 17-37 m plateau with 2-3 step terraces and buttes. Natural arches are swept rock tubes (elliptic underside from the wall feet, crowned top below the rim, hexagonal section thickening toward ends buried in the walls); six span the canyon and two stand free on the plateau. 30 gates: under every arch, and over the rim through a free-standing arch, then a dive gate. 21,054 polygons, 43,354 vertices; orbit spans 6,500/8,730, peak 829.
- Skylands: twelve islands dip to a pond whose stream (cut into the island top) runs to the rim and falls off it as a three-segment waterfall that widens and fades to spray.
- Firmware 3.48 MB of 8 MB. Not yet measured on hardware.

#### Course lines, open-sky worlds, moving clouds, automatic draw distance (2026-10-11)

- Course line: `World::path` (gate centers plus points between) replaces drawing through gate centers only; `Gate::point` is a gate's index in it. The converter lays the path: a point 4 m before and after each gate (straight through it); A* on a 2 m lattice (2 m margin, 1 m in tight spaces such as garage decks; climbing costs double, so around before over) for stretches that are blocked, string-pulled to few points; then midpoints until the curve clears geometry by 1 m. `Via <n>.<k>` empties add designer points. Uniform Catmull-Rom looped far off course where points bunch up; the renderer and converter use centripetal Catmull-Rom (Barry-Goldman). Ribbon pieces per stretch now follow its length (one per 8 m, up to 6). Test `course_lines_clear_obstacles` sweeps every world's drawn line through collision.
- Heights stored at 1/256 m (was 1/512): geometry to 128 m. `World::ceiling` = max(60, tallest geometry or gate + 15, in 10 m steps); fence, physics clamp and clouds follow it.
- `World::far`: each world draws as far as its density allows, 160-250 m: the farthest radius at which no chunk has more polygons around it than the whole city (3,813). Archipelago 200, canyon 210, skylands 230, others 160. The far clip plane is 250 m; chunks past `far` are skipped.
- Race start (`World::start`) and Spawn sit on the surface under them (converter ray cast); archipelago started under an island and skylands on the floor.
- Ground fill equal to the sky color draws the boundary grid on the floor as well (skylands).
- Clouds drift with the wind (1.5 m/s, wrapping in their 120 m tile), mirror differently per tile, have a fourth puff, and float higher under higher ceilings. A flat cloud deck (16 m cells from a 16 x 16 pattern, merged into runs, bottoms only, about 40 polygons) drifts 30 m above the ceiling. `Scratch::prepare` takes a clock; the benchmark's starts at its first frame.
- Skylands: islands from just above the floor to 95 m, mostly low (top = r + 3 + (92 - r) u^2), may stack where heights differ; course starts through the castle gateway; ceiling 120 m.
- Town: the outer ring of lots (about 180 houses) is countryside (crop fields, a farm, cone-tree forest, a lake, an orchard): 12,095 -> 10,166 polygons.
- Known: in the 120 m city, views from about 45 m up see the whole map and need about 2,200 polygons, past the 2,048 capacity; the farthest are dropped. This predates these changes.

#### Prop-aware drag (2026-10-11)

- Drag split in the drone's frame. Constants come from a typical 5-inch quad (5x4.3 props, 30,000 rpm, 650 g): pitch speed 54.6 m/s; windmilling-disc brake 0.5 rho Cd A / m with Cd 0.5 over four prop discs = 0.024 per m.
- Prop speed (`Drone::spin`, share of full rpm) lags the throttle with a 30 ms time constant and never drops below Betaflight's 5.5% idle. Still-air thrust goes with spin squared, so throttle still maps linearly to still-air thrust (hover throttle = 1 / thrust-to-weight).
- Along the up axis, with inflow = velocity . up:
  - 0 <= inflow <= pitch speed: thrust x (1 - inflow / pitch speed);
  - inflow past the pitch speed: -brake x (inflow - pitch speed)^2;
  - falling (inflow < 0): thrust + brake x inflow^2.
- Every drag force is quadratic in airspeed: the frame's (the player's drag setting, on the whole velocity, the same at any throttle) and the windmilling props' brake. No linear drag remains (the old 0.1/s is gone; a linear rotor drag term was tried and removed). Only the up axis depends on prop speed. Test `drag_grows_with_the_square_of_speed`.
- Effect: a throttle cut out of a 23 m/s climb decelerates at about 2.1 g at first and much less a second later (test `throttle_cut_after_a_punch_out_brakes_hardest_at_first`); falls at idle level off; sideways drag ignores throttle (`sideways_drag_ignores_throttle`).
- With the default thrust-to-weight of 4, a full-throttle climb levels off near 23 m/s; real freestyle quads (thrust-to-weight 8-12) climb faster. Not yet flown on hardware.

#### Ground clipping, town race (2026-10-11)

- The converter cuts every map triangle at y = 0 and keeps the part above: the ground is only a background fill, so geometry below it (canyon arch legs, sunk trunks, terrain dipping under lakes) showed through. Mountains 4,522 -> 4,838 polygons from the cut pieces; city 3,813 -> 3,930.
- Town gates are a real course now: 20 gates on the roads (north up the middle, around the east, a zigzag through the center, down the west, back to the start from the south). Two of the old decorative gates stood inside lots.

### Tunable physics

All flight physics are settings, listed after the rates (defaults in brackets):

- Thrust-to-weight [4.0 g].
- Thrust curve [0.00]: throttle to thrust, `t(1-c) + c t^2`. At 0 throttle is linear in thrust; at 1 throttle sets rpm, so thrust goes with its square.
- Idle [0.2%] of full thrust at zero throttle. That is about 5 g, Betaflight's idle: it barely pushes, but the props keep spinning and drag. This replaces the earlier 5.5%, which was wrong.
- Motor lag [30 ms] spin-up time constant.
- Pitch speed [55 m/s, from 5x4.3 props at 30k rpm]: the climb speed at which full rpm makes no thrust.
- Inflow curve [0.00]: thrust fade with climb speed, `(1-r)(1-c r)`, with `r` the inflow over the current pitch speed. 0 is linear; 1 is squared, falling off sooner.
- XY drag [0.020] and Z drag [0.030]: quadratic frame drag along the body's right/forward axes and its up axis. Z is higher for the belly's larger area, but only a little, since the props add their own drag.
- Prop drag [0.024, from four discs at Cd 0.5]: windmilling-prop drag (props slower than the inflow, or falling).
- Air [1.23 kg/m^3]: scales thrust and every drag.

Edgewise flow adds no lift, only frame drag. Tests: `thrust_curve_and_idle_shape_throttle`, `z_drag_and_air_density`, `inflow_curve_bends_the_thrust_fade`.

### Field of view, motor unloading, signed inflow curve

- FOV [90 deg] across the 240-pixel width; range 60–120. The projection is written for focal 160 (74 deg). Other fields of view scale the camera's right and up axes by focal/160, so projection, frustum planes and chunk culling follow unchanged. The sky fill casts rays out through pixels, so it takes the inverse scale (`Camera::view`). The benchmark orbit keeps 74 deg so its numbers stay comparable. Test `sky_horizon_follows_field_of_view`.
- Unload [25%]: once air rushing through the props takes their load, the motors spin faster at the same throttle. The target rpm is the static rpm × (1 + unload × (1 − fade)), where fade is the thrust share left at this inflow. A hover is unchanged. This lets pitch speed stay near the geometric 55 m/s instead of being raised to fake the effect. Test `unloaded_motors_spin_up`.
- Inflow curve is now −1..1: negative holds thrust longer before it drops (`1 − r²` at −1), closer to measured prop curves.

### Falling into the props

Compared with Liftoff, throttle-up and the stop after a cut matched, but the fall afterwards was too fast. Two fixes, both affecting only air from below:

- Cushion: air from below meets the blades at a steeper angle, so thrust grows along the same line it fades along when climbing, `still_air (1 - inflow / pitch speed)`. This term scales with prop speed: strong when falling at part throttle, small at idle.
- PROP DRAG is split. PROP BRAKE [0.024, Cd 0.5] is for air from above, the windmilling brake after a punch-out. PROP FALL [0.057, Cd 1.2] is for air from below, where the slowed discs stall like a flat plate or parachute.

Test `falling_props_cushion`.

### Tuned defaults

Tuned on the device against Liftoff, matching throttle-up, the stop after a punch-out, and the fall: thrust 7.5 g, thrust curve 0.70, idle 0.2%, motor lag 30 ms, unload 25%, pitch speed 55 m/s, inflow curve -0.50, XY drag 0.011, Z drag 0.022, prop brake 0.022, prop fall 0.070, air 1.23. `BRAKE` and `FALL` in `physics.rs`, the disc estimates (Cd 0.5 / 1.2), remain only as test references.

### Laps and records

- Races run lap after lap until the pilot leaves. Each crossing of the start line after every other gate finishes a lap and starts the next.
- HUD: lap number, gate, and lap time on the first line; the session's best lap and the world record on the second.
- For 3 s after each lap, a banner shows the lap time, then either its record place or its gap to the best lap before it (green faster, red slower), then the last three laps' total once there are three.
- Records (title menu, then a world): per world, the 5 fastest laps and the 5 fastest three-laps-in-a-row (FPV leaderboards rank both). Saved as the game's scores, written only when a time places.
- Worlds are keyed by an FNV hash of their name in 8 slots, so adding, removing or reordering worlds keeps the others' records. A removed world's slot is reused.
- 12 slots made the largest stack frame in the firmware about 2 KB bigger, through copies of the scores in the storage path. 8 slots keep it near its earlier size.
- XY drag default is now 0.020.

### Tracks, gate styles, skylands and archipelago

- A world holds several tracks (`World::tracks`). Each `Track` has a name, gates, a course line and a start. Markers are named `Gate <track> NN` / `Via <track> NN.K`; a world with one track may leave the name out. Race and Records pick the world, then the track when there are several. Records are keyed by a hash of `world/track`, in tenths of a second (u16, as the HUD shows them), with 12 slots. 16 slots pushed the largest stack frame from under the 8 KB goal to 9.3 KB; 12 keep it there.
- Generator gate styles (only the empty matters to the game): standing frame, hung frame (ropes to a balloon basket or an island's underside), hung dive frame, ladder (stacked openings, alternating ways), flags, dive frame, and natural openings with no frame (rock arch, rock ring, sea cave, sea-stack pair, under a rope bridge).
- Skylands: island tops and undersides are kept as triangles, so trees, ruins, bridges and gates stand on, or hang from, the real surface (trees used to float at a fixed height). Castle walls run into the towers (there was a gap where each wall met an octagonal tower). Two tracks, Balloons and Islands:
  - Islands visits every island by a nearest-neighbor tour improved with 2-opt.
  - It adds a balloon gate halfway along any hop over 85 m: average spacing 61 m, 42 gates.
- Archipelago: the 21-gate, 1.8 km lap (gates about 85 m apart) is replaced by three tracks of 540-630 m, with gates about 45 m apart. Gates face halfway between the ways in and out.

### Draw distance and tracks for every world

- Skylands' extra gates, balloons and rocks had cut its draw distance from 230 m to 170 m. Cheaper geometry brought it back to 220 m:
  - island trees are pines of 8 faces (were 16);
  - ropes are one two-sided strip (were 5-face boxes);
  - rope-bridge decks are one two-sided strip per span (were 6-face planks);
  - rock rings and arches have fewer segments;
  - islands without a pond rise from rim to peak in one ring of triangles.
- Every world has two or more tracks:
  - town: Roads, Rooftops;
  - mountains: Valleys, Summit;
  - canyon: Loop, Rim;
  - garage: Garage, Rooftops;
  - city: Streets, Reverse;
  - archipelago: three;
  - skylands: two.
- New tracks use ladders, flags, dive gates, roof-top frames and natural openings: water-tower legs, rock arches, a canyon free-standing arch, under the skybridge. Frames stand only where another track's frames don't. Canyon Rim reuses Loop's frames through markers of its own, and city Reverse reuses Streets'.
- Records: 16 slots, 5 best laps and 3 best three-lap streaks each (u16 tenths). This is less memory than 12 slots with two 5-deep tables, and the largest stack frame stays where it was.

### Flags, same-way ladders, repeat gates, tight tracks

- Flag (generator style `flag`): one pole to pass on a given side. Its empty covers everything beside the pole on that side, out to `reach` (6-12 m) and up to `height`, so passing anywhere on the correct side counts. The pennant points to that side, and the next-gate highlight outlines the area. These replace the flag pairs on every track. `pole: False` uses an existing object, such as the plaza fountain.
- Ladders can be flown the same way every rung (`same`), looping round between rungs. Some tracks keep alternating ladders.
- Repeat gates (`repeat`, optionally `reverse`): another empty in the same place, next in number. Used for the plaza's start frame twice a lap, the castle gateway and wall frame twice, and the side canyon's flags and mouth on the way back out.
- Natural openings now count across the whole opening: rock arches 9-12 m by 8-10 m; the bridge underpass 30 m by 7 m; under the skybridge 11 m by 16 m; the water-tower legs up to the tank.
- Tight tracks: skylands Castle, town Plaza, archipelago Slalom, canyon Side canyon, garage Ground floor. That makes 20 tracks.
- Records: 22 slots of 14 bytes (u16 key, top 3 laps and top 3 three-lap streaks). Test `every_track_has_its_own_slot` checks that keys are distinct and there are enough slots.

### Clouds and the castle gateway

- The low puff clouds you could fly through are gone, along with their 10-face puffs, which were up to a few hundred polygons a frame.
- The high clouds, 30 m above the ceiling, were square 16 m cells and looked blocky. Each is now 3 or 4 overlapping hexagons stretched along the wind: 26 hexagons in a 256 m tile, two quads each, all one color, so overlaps don't show.
- Skylands castle gateway: the gateway walls were boxes without end faces, so their ends were open and the drone could fly into them. Both now have their end faces.

### Feather flags, island gates

- Flags look like race feather flags: a dark pole with a tall banner rounded at the top, on the side not to pass, with a white stripe along the pole. Two two-sided faces plus the stripe. The region that counts is 20 m tall. The converter keeps the drawn course line at most `LINE_HEIGHT` (4 m) above the bottom of a tall upright opening (`line_point`), so flags and high arches don't lift it.
- The castle flags were on the island's nominal 40 m radius. The rim wanders 34-44 m, so one stood off the island; they now stand at 29.5 m. The plaza fountain's flag had no pole, so you couldn't see it; it now stands on the fountain's column.
- Skylands island gates keep the way in and out clear: no part of the gate's own island within 6 m before or after the opening, or 0.5 m to either side of it. Standing gates go up on legs where the top rises. Hanging gates now hang just past the rim from two beams reaching out from the top, below the beams and below any underside on the way in. They used to hang under the rim with the island's cone in front.
- The check looks at the gate's own island only. Including neighbors raised one gate onto 50 m legs and dropped another to the floor.
- Where a rope bridge joins two islands one after the other on the tour, the bridge underpass is the first island's gate. Its own gate would have stood in the bridge.
- Skylands now converts with no warnings, and draws 200 m.

### Taller worlds, portals, the first journey worlds (2026-10-12)

- Heights stored at 1/128 m (was 1/256 m): geometry to 240 m, ceilings to 255 m. All worlds regenerated; polygon counts move by a few from quad merging.
- `World::portals`: a `Portal` is an opening (a `Gate`) linked to the matching portal in another world. Crossing it either way carries position, velocity and attitude through the two openings' frames (`Portal::carry_point`/`carry_vector`, `Drone::carry`) and switches the world drawn and flown. The race keeps its track in the picked world (`home`); gates count only there.
- Converter: `Portal <name>` empties pair across worlds by name (exactly two, same size, else an error). `Enclosed` empty: no clouds or fence.
- Generator: `Cells` (4 m cell tunnels and rooms), `s_bend` (the shared piece around a portal: each world keeps its own leg and a sealed stub of the other, out of sight from the portal), cave ceilings as a height field over the floor with a frame wall where a cell tunnel breaks into a cave.
- Worlds: `journey_city` (6,457 polygons), `journey_subway` (1,537), `journey_caves` (2,739). Release flash 3.53 -> 3.77 MB; RAM unchanged.
- Test: around every portal, a sphere is pushed the same way in both worlds (0.1 m tolerance: faces split into different triangles in each world give a sphere touching a flat face near an inner diagonal a small sideways push). Host renders from the same spot relative to the portal match pixel for pixel.

### Cave floors, tubes, movers (2026-10-13)

- Caves have rock floors: a floor height field under the ceiling one (ceiling = floor + open height), meeting where the open height falls to 0. Grid 6.25 m: at 5 m a view down the gallery overflowed the 2,048-polygon frame (4,545 polygons now, peak 1,697 in a sweep of every 10 m at three heights and eight headings; city 1,794).
- `tube` sweeps a passage along a spline with a ten-corner cross-section that morphs from the box tunnel's rectangle (joining a cell tunnel exactly) to rough rock; `mouth` walls its end where it opens into a cave. The subway's tunnel turns to rock over 70 m into the caves.
- `movers.rs`: `Mover` (f32 mesh, motion, period, phase, box colliders), poses for path (closed, by distance, upright, facing along), slide (eased), spin and swing (Rodrigues). Drawn in the even part after the course; pushed out of colliders each physics step after the map, shoved by the box's own velocity. `Drone::frame_at` takes the clock.
- Converter: `Mover <name>` meshes leave the map's triangles; custom properties via `export_extras`; `Path`/`Collider` empties; path loops smoothed to 2 m points.
- First movers: city cars on three loops and a blimp (collider), the subway's works train (slide, collider), the caves' turning crystal slab (spin, collider), a wisp and bats. Release flash 3.84 MB; RAM unchanged.

### The whole journey network, first versions (2026-10-13)

- `World::fogs`: boxes that fill the view with one color while the camera is inside (prepare skips everything; the background reads as ground in the fog's color, no sun). Portals inside a fog need no matching surroundings; the portal test only checks the other end is in fog too. Converter: `Fog <name>` empties with a `color` property.
- Generator builders: `exit_piece` (an S-bend piece at a given edge and heading, for either side), `cave_shell` (floor and ceiling height fields with mouths cut out), `cave_exit` (tube from cave rock to a tunnel piece, with a mouth), `rock_block` (a block with tunnel openings), `sky_island`, `still` (scenery drawn, never collided), `fog`/`fog_portal`.
- Ten new worlds, all linked: grotto, canyon, falls, skylands, smoke, volcano, seam, mine, freight, lava tube; the caves gained the grotto and lava tube exits, the city the freight line. Portals: four S-bend tunnels more, five fog links.
- Sweep (every 10 m, five heights, eight headings) of all thirteen: worst 1,665 polygons (caves), no drops after thinning the city towers' window bands (5,966 polygons).
- Ceiling check: the ceiling rounds up to 10 m, so geometry may reach 235 m, not 241 m; the converter's message now says so.
- Release flash 4.41 MB; RAM unchanged.

### Journey QA, collision fixes, second pass on the worlds (2026-10-13)

- `qa.rs` (ignored tests, run on demand): `journey_qa` searches each journey world from its spawn on a 3 m grid (steps checked with the real collision code), checks every portal is reached, in enclosed worlds checks nothing reached has open sky overhead and renders around (with the sky shown) for holes; `journey_budget` sweeps polygons and spans; `journey_trace_check` lists the triangles a path crosses.
- Collision fixes found by it, both affecting every map: (1) a step that crosses a polygon's plane was tested at the end point's projection, which misses steep faces the step went straight through; it is now tested where it crosses; (2) a point on an edge two triangles share could fall outside both by rounding; the inside test has 1 mm of slack.
- Cave holes found and fixed: tube mouths tilted by the spline; shells trimmed a grid row short of mouths; passages running behind a mouth; floors skipped under water beyond the water disc; a passage off the map's edge. Mouths now stand on grid lines, square, the cave's space zeroed behind them, and the wall around a tube is the cave's own outline on that line filled round the tube's end (`mouth_wall`, `fill_between`).
- Enclosed worlds fill the background with the floor color (tests can show the sky): sub-pixel polygons skipped far away no longer let daylight through.
- Movers: a negative period runs backwards.
- Second pass: multi-level `Cells` (spans per column); `terrain_mouths` (tunnel mouths in a wall on a grid line of a height field, cheeks at its ends); city, subway, seam, mine, freight, canyon, skylands, volcano and falls rebuilt. Release flash 4.70 MB; RAM unchanged.
