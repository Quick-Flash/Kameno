<!-- This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# GBA host validation handoff

This directory contains a BIOS-free cartridge fixture, an output checker, and
small host reference adapters. The fixture exercises ARM instructions, a
switch to Thumb code, DMA3, bitmap mode 3, and RGB555 output. It is generated
locally by `fixture.py`; it does not contain commercial game data.

## Red Rescue Team battle regression

Run from `firmware` with a local USA/Australia cartridge (B24E). Both
commands use a blank in-memory save and leave the ROM and SD card alone.

```sh
export RED_RESCUE_ROM="/path/to/Red Rescue Team.gba"
cargo test --release --target x86_64-unknown-linux-gnu -p kameno-gba --lib tiny_woods -- --ignored --nocapture
cargo test --release --target x86_64-unknown-linux-gnu -p kameno-gba --lib --features jit tiny_woods -- --ignored --nocapture
```

The first run uses the interpreter. The second runs translated RV32 code
in a 2 MiB arena reused 256 KiB at a time. Both replay 14,401 frames and compare eight
screen hashes against the uncompressed interpreter. The script answers
the quiz, confirms both names, then attacks in place in Tiny Woods.
Frame 13,600 shows Wurmple and Sunkern together.

The test counts decompression work after frame 10,100. It fails at 8 MiB
decoded, independent of host speed. The original 16-slot cache decoded
665.4 MiB. With 56 slots of 32 KiB, the same replay decoded 2,144 KiB.
On the Waveshare P4, two fresh boots with those same inputs, save I/O
disabled and no learned JIT list gave these readings. FPS uses the GBA
frame counter and device uptime interpolated at the window boundaries.
Peak time is the highest 300-frame emulation maximum in each window.

| Frames | Scene | Old FPS | New FPS | Old peak | New peak |
| --- | --- | ---: | ---: | ---: | ---: |
| 7,800–9,000 | Player naming | 58.3 | 59.7 | 64 ms | 19 ms |
| 10,800–14,400 | Tiny Woods | 34.6 | 59.5 | 130 ms | 106 ms |
| 13,200–14,100 | Wurmple and Sunkern | 36.2 | 59.7 | 127 ms | 45 ms |

Each row compares one run per layout. The first fight still has a long
frame. The 32 KiB pages and larger cache cost about 1.65 MiB more PSRAM
for this cartridge, leaving less space for translated code.

FPS here counts emulated frames, not pictures shown. When the renderer on
the other core needs more than 16.7 ms a picture, frames go undrawn while
FPS stays near 60. For smoothness read the UART lines `gba renderer:
drawing`, `not drawn` and `new pictures presented`.

The same replay on 2026-12-23, frames 10,800–14,400, counting pictures:
of every 300 frames 0–15 were not drawn and 0–10 replaced before they were
shown (about 2 % together), with no audio gaps. Drawing takes 16–19 ms a
picture there: two render tasks draw alternate frames, each on whichever
core is free. The longest frame, when a scene's code is first translated,
is still 52–62 ms.

## Pinned source checkouts

The currently inspected checkouts were pinned to these commits:

| Project | Remote | Commit |
| --- | --- | --- |
| RustBoyAdvance-NG (RBA) | <https://github.com/michelhe/rustboyadvance-ng> | `1d7ff23a6adb42d803ebd393c3d27d94e4fea15e` |
| mGBA | <https://github.com/mgba-emu/mgba> | `26b7884bc25a5933960f3cdcd98bac1ae14d42e2` |
| Public GBA test ROMs | <https://github.com/jsmolka/gba-tests> | `a7113b67e63f83a9b321696ddd7042ccfad6c881` |
| mGBA test suite | <https://github.com/mgba-emu/suite> | `e6942030d25ffe3ba76c72b73a86da073ec857cc` |

For reproducible checkouts, clone and check out the full commit IDs rather than
using a moving branch or tag. For example:

```sh
git clone https://github.com/jsmolka/gba-tests.git /tmp/kameno-gba-jsmolka
git -C /tmp/kameno-gba-jsmolka checkout a7113b67e63f83a9b321696ddd7042ccfad6c881
```

Use the corresponding repository URL and commit from the table for the other
projects. The checker verifies the `gba-tests` checkout's `HEAD` before it
reads its public test images.

## Build the Supren host runner

From the Supren repository root, build the host example into a separate target
directory:

```sh
RUN_DIR="$(mktemp -d /tmp/kameno-gba-validation.XXXXXX)"
CARGO_TARGET_DIR="$RUN_DIR/target" cargo +nightly-2026-11-23 run \
  --manifest-path firmware/Cargo.toml -p kameno-gba --example headless
```

The no-argument run prints usage after building. The resulting executable is
`$RUN_DIR/target/debug/examples/headless`. The pinned toolchain matches
`firmware/rust-toolchain.toml`.

## Build the mGBA host oracle

The reference adapter uses the libretro core API. With CMake, a C compiler, and
the dependencies needed by mGBA installed, configure and build its GBA
libretro target from the pinned mGBA checkout:

```sh
cmake -S /tmp/kameno-gba-mgba -B /tmp/kameno-gba-mgba-build \
  -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
  -DBUILD_LIBRETRO=ON -DBUILD_QT=OFF -DBUILD_SDL=OFF -DM_CORE_GBA=ON
cmake --build /tmp/kameno-gba-mgba-build --target mgba_libretro -j2
cc -O2 -std=c11 \
  -I/tmp/kameno-gba-mgba/src/platform/libretro \
  tools/emulators/gba/mgba_reference.c \
  -L/tmp/kameno-gba-mgba-build \
  -Wl,-rpath,/tmp/kameno-gba-mgba-build \
  -l:mgba_libretro.so -o /tmp/kameno-gba-mgba-reference
```

If using different checkout or build paths, update those path arguments. The
wrapper requests BIOS skip from mGBA and converts its RGB565 callback pixels to
the same little-endian RGB555 format written by the Supren runner.

## Reproduce the acceptance checks

Pass the host executable, mGBA reference executable, and pinned public ROM
checkout to the checker:

```sh
python3 tools/emulators/gba/check.py \
  "$RUN_DIR/target/debug/examples/headless" \
  --mgba /tmp/kameno-gba-mgba-reference \
  --jsmolka /tmp/kameno-gba-jsmolka
```

The checker synthesizes a fresh fixture in a temporary directory, renders it
for eight frames, and compares the complete output to its expected bitmap and
to mGBA. It then renders each of ten checked public cases for 120 frames and
checks the SHA-256 of the final frame against the constants in `check.py`.
Output frames are 240 × 160 little-endian RGB555 (76,800 bytes).

To run just the locally generated fixture without any external ROM checkout:

```sh
python3 tools/emulators/gba/check.py \
  "$RUN_DIR/target/debug/examples/headless" \
  --mgba /tmp/kameno-gba-mgba-reference
```

The fixture generator can also save a copy for inspection:

```sh
python3 tools/emulators/gba/fixture.py "$RUN_DIR/fixture.gba"
```

## mGBA's interactive suite

The pinned suite source is `/tmp/kameno-gba-suite` at
`e6942030d25ffe3ba76c72b73a86da073ec857cc`. The upstream repository has no
official release binaries ([releases page](https://github.com/mgba-emu/suite/releases)).
Its Makefile requires devkitARM and libgba; if `DEVKITARM` is already set up,
the source build is:

```sh
git -C /tmp/kameno-gba-suite rev-parse HEAD
make -C /tmp/kameno-gba-suite
```

It writes `/tmp/kameno-gba-suite/suite.gba`. Upstream's Docker build uses the
official `devkitpro/devkitarm` image; the equivalent build against the pinned
checkout is:

```sh
docker run --rm \
  -v /tmp/kameno-gba-suite:/root/suite \
  -w /root/suite devkitpro/devkitarm make
```

That image tag is mutable, so keep its digest alongside the result if a
toolchain-identical ROM rebuild is required. The suite source revision is
independently checked with `git rev-parse HEAD`.

There is also a non-upstream mirror, [scarletnx/mgba-suite-rom](https://github.com/scarletnx/mgba-suite-rom),
whose [package manifest](https://github.com/scarletnx/ScarletNX/blob/main/cpmfile.json)
associates `suite.gba` with `v0-e694203` and publishes SHA-512
`c30050f821b41212ce6baab646e620bd5c30813092c93bc1ef8c2640975fd73b0ef5e2b9e5327aa633eaa12931eb627079392e821e17a48239795ae4d4884b71`.
This provides a revision-checkable prebuilt fallback, but it is not an mGBA
release. Verify any copy with:

```sh
sha512sum -c <<'EOF'
c30050f821b41212ce6baab646e620bd5c30813092c93bc1ef8c2640975fd73b0ef5e2b9e5327aa633eaa12931eb627079392e821e17a48239795ae4d4884b71  suite.gba
EOF
```

To run the ROM through the mGBA headless adapter, build the core from the pinned
mGBA checkout. CMake 4.0 requires an explicit policy compatibility minimum for
this older source revision:

```sh
CMAKE="$HOME/.espressif/tools/cmake/4.0.3/bin/cmake"
"$CMAKE" -S /tmp/kameno-gba-mgba -B /tmp/kameno-gba-mgba-suite-build \
  -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
  -DBUILD_LIBRETRO=ON -DBUILD_QT=OFF -DBUILD_SDL=OFF -DM_CORE_GBA=ON \
  -DUSE_FFMPEG=OFF -DUSE_LUA=OFF -DUSE_SQLITE3=OFF \
  -DUSE_LIBZIP=OFF -DUSE_MINIZIP=OFF -DUSE_DISCORD_RPC=OFF \
  -DUSE_ELF=OFF -DUSE_ZLIB=OFF -DUSE_LZMA=OFF -DUSE_PNG=OFF \
  -DUSE_EDITLINE=OFF -DUSE_GDB_STUB=OFF -DUSE_DEBUGGERS=OFF
"$CMAKE" --build /tmp/kameno-gba-mgba-suite-build --target mgba_libretro -j2
python3 tools/emulators/gba/suite_run.py /tmp/kameno-gba-suite/suite.gba \
  --core /tmp/kameno-gba-mgba-suite-build/mgba_libretro.so \
  --log /tmp/kameno-gba-suite-results.log
```

`suite_run.py` builds `suite_headless.c` against that core in a temporary
directory. The adapter skips BIOS, captures the mGBA debug log, and sends a
fixed input sequence: press A to run the initially selected suite; after each
`END` record, press B to leave its results, Down once, then A to start the next
suite. It expects all 14 categories in the upstream order and stops at 36,000
frames by default; `--max-frames` changes the cap. The process prints each
suite's pass/total count and the log contains per-case `PASS`/`FAIL` records.
The exit status is nonzero on timeout, missing categories, or any logged
`FAIL` record.

This adapter is currently a deterministic mGBA reference runner. It is not a
Supren ROM-input harness: the `headless` example does not yet accept scripted
pad input. Use the mGBA suite run to establish a reference baseline, then run
the same ROM and input sequence against Supren after that host input path is
available.

In the current workspace, the checked suite source does not contain a built
ROM, and no `DEVKITARM`, `arm-none-eabi-gcc`, `gbafix`, or Docker executable is
available. A GitHub checkout attempt also failed because this environment could
not resolve `github.com`, so neither the mirror ROM nor a temporary devkitPro
toolchain could be fetched. The mirror's revision and SHA-512 are manifest
metadata only here; the ROM bytes have not been verified.

## Current results and limits

At the inspected Supren revision, the generated host fixture passes both its
expected-pixel comparison and the mGBA oracle. All ten checked `gba-tests`
cases pass in Supren at 120 frames: `arm/arm`, `thumb/thumb`, `memory/memory`,
`ppu/hello`, `ppu/shades`, `ppu/stripes`, `save/none`, `save/sram`,
`save/flash64`, and `save/flash128`.

The headless runner also takes scripted input and writes extra outputs:

```sh
headless ROM FRAMES OUT.rgb555 [BIOS] --keys "600-605:START;900-905:A" \
  --dump 700,1000 --save game.sav --audio out.pcm --time UNIX --deferred
```

`--keys` holds `FIRST-LAST:KEY+KEY` frame ranges, `--dump` writes `OUT.rgb555.N`
frames, `--audio` writes interleaved signed 16-bit PCM at 32768 Hz, `--time`
sets the cartridge clock, and `--deferred` draws each frame afterwards with a
`FrameRenderer`, as the two-core firmware does. With a locally supplied
Pokémon Emerald dump, a scripted run reaches the moving-truck scene (about
7000 frames); every dumped frame of the first 3000 is identical with inline
and deferred rendering and across the performance work, which kept the core
cycle-exact. `--features render-profile` (x86_64) prints time stamp cycles
per renderer stage.

Not covered yet: object and background mosaic, and the mGBA suite ROM (no
toolchain here to build it). Target-device results are in
`docs/p4-emulator-expansion.md`.

The files here do not include or reproduce a user's commercial ROM or BIOS.
Supply any private or licensed content yourself; do not add it to this
repository or distribute it with test results.

## Block translator checks

With `--features jit`, `headless ... --jit` runs the same ROM through the
block translator (generated RISC-V runs in a host emulator), and
`--frame-log` prints each frame's cycle count and pixel hash for a `diff`
against an interpreter run; `--bench-input` applies the P4 benchmark input.
`jit_lockstep ROM FRAMES [SLICE] [--bench-input]` runs both side by side in
`SLICE`-cycle steps and stops at the first difference in cycles, PC, CPSR or
registers (flag liveness is off unless `--liveness`). All checked
`gba-tests` cases, `nes`, `bios` and 3,300 scripted Emerald frames match.
`insn_mix` (`--features insn-trace`) reports the instruction mix.

## Emerald save round trip

A Flash128 save made in game survives a restart (checked November 2026
with the headless runner, which loads and writes `--save FILE`):

1. New game: press START twice at the title, then A every 24 frames from
   frame 1200 to 6400 (through Birch's introduction, name AAAAAAA), B a
   few times to close the moving truck's text.
2. START, DOWN, DOWN (SAVE), A, A (YES): "AAAAAAA saved the game."
3. Restart with the same save: the title menu offers CONTINUE with
   "PLAYER AAAAAAA, BADGES 0", and continuing returns to the truck.

The key script used for steps 1-2 (frames are 60 Hz):
`600-605:START;900-905:START;` then `F-(F+3):A` for F = 1200, 1224, ...,
6376, then
`6500-6503:B;6600-6603:B;6700-6703:B;6900-6905:START;7100-7103:DOWN;7160-7163:DOWN;7250-7253:A;7450-7453:A;8200-8203:A`.
