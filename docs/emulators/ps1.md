<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# PS1 emulation plan

Status (2026-12-28): a work in progress runs on the frame, at about 5 frames a
second. See "First run on the frame" below.

Goal: run PS1 games on Kameno, then port the emulator to Rust a module at a
time until no C is left.

## Base

[midworld/pcsx-esp32](https://github.com/midworld/pcsx-esp32), looked at on
2026-12-28 at `dd84609`. It is PCSX ReARMed on ESP32-P4 with an RV32 recompiler.

- Its README reports 98-100% speed in Tekken 3, Gran Turismo 2 and Tony Hawk's
  Pro Skater 2 on other P4 boards. Not measured on our board or runtime.
- It is built on ESP-IDF and FreeRTOS. Take the emulator core only.
- The Unai GPU renderer is C++ templates, which c2rust cannot translate.
- BIOS `setjmp` and `longjmp` save and restore guest MIPS registers.

## Rules

- C only for emulated PS1 hardware, and only until it is ported.
- Everything that touches the board is Rust from the start: display, audio,
  input, SD, threads, P4 DMA and timers. Their ESP-IDF code is not compiled.
- PS1 DMA and root counters (`psxdma.c`, `psxcounters.c`) are emulator core,
  not drivers: they move emulated memory and count emulated cycles.
- Own crate, `firmware/emulators/ps1`, behind a feature that is off by default.

## Licence

The core is GPL; Kameno is MPL-2.0. A firmware binary with PS1 in it must ship
under the GPL with its source, and a Rust port of that code stays GPL. With the
feature off, releases do not change.

`AGENTS.md` asks for approval before C dependencies; this plan is that
exception, for this crate only.

## What is C and what is Rust at the start

| Piece | At first |
|---|---|
| CPU, GTE, memory, I/O registers, DMA, counters, events | C |
| CD controller, MDEC, SPU, GPU, HLE BIOS, SIO | C |
| `libretro.c`, `main.c`, `plugin.c` | Not used; a Rust host calls the core |
| Disc image (`cdriso.c`) | Rust |
| Video and sound output (`vout_pl.c`, `out.c`) | Rust |
| Memory card and save state files | Rust does the I/O, C sees buffers |
| `gpu_async.c` | Not compiled; later, core 1 work on Kameno's executor in Rust |
| PIE kernels (`.S`) | `global_asm!`; `kameno-pie` already uses these instructions |

libc shims in Rust should come down to memory, strings and logging; step 0
confirms this.

## Steps

| Step | Do | Done when |
|---|---|---|
| 0. Spike | Build the emulation files for riscv32 with clang, interpreter only. List unresolved symbols. Try c2rust on `gte.c` | The C/Rust boundary is known, c2rust verdict known |
| 1. Host oracle | The same C core on a PC, scripted input, hashes of RAM, VRAM and audio each frame | Hashes repeat |
| 2. Rust host | Disc, video, input; tested on the PC against the oracle | Hashes match |
| 3. Boot on board | Interpreter, one core, no sound, HLE BIOS | A game shows its picture, however slow |
| 4. Recompiler | `rv32rec` with executable PSRAM, as `games/jit_code.rs` | Large CPU gain measured |
| 5. Playable | GPU on core 1, sound, pad, memory card | One game at full speed |
| 6. Tune | Hot code in internal RAM (`main/overlay.x`), asm rows, PIE kernels | More games hold speed |

## Risks to check early

- **Disc streaming.** Other emulators load the ROM into PSRAM. A disc is too
  big, and the C core expects blocking reads inside an async runtime.
- **Internal RAM and cache.** The base uses a 512 KB L2 cache. Measure what
  Kameno has.
- **Static memory.** 340 KB of `.bss`; see the memory plan below.

## Step 0 results

Base at `dd84609`, clang 23.1.5, `rv32imafc`/`ilp32f`, `-O2`, interpreter,
declaration-only libc headers. Flags besides the base's defines:
`HAVE_LIBRETRO` (without it `misc.c` wants zlib).

- All emulation files compile, the C++ Unai renderer included, which needs no
  C++ runtime. Compiled: `libpcsxcore` (without `cdriso.c`), `emu_if.c`,
  DFSound (`dma`, `freeze`, `registers`, `spu`, `out`, `nullsnd`), `gpulib`
  (`gpu`, `prim`) and `gpulib_if.cpp`. `revision.h` must define `REV`.
- Size: 501 KB code, 340 KB `.bss`. `sio.o` has 262 KB of it (two memory cards),
  `cdrom.o` 38 KB, `spu.o` 19 KB.

The C code needs 75 symbols from outside, none of them hardware:

| Group | Symbols | Rust work |
|---|---|---|
| Memory, strings, characters | `mem*`, `str*`, `isalnum`, `toupper`, `trim`, `atoi`, `abs` | Small |
| Heap | `malloc`, `calloc`, `realloc`, `free` | Small |
| Formatting | `printf`, `sprintf`, `snprintf`, `fprintf`, `sscanf`, `SysPrintf`, `SysMessage` | C variadics, needs nightly `c_variadic` |
| Files | `fopen`, `fclose`, `fread`, `fwrite`, `fseek`, `ftell`, `fgetc`, `fgets`, `fputc`, `getchar`, `stat` | Find which paths are reached; stub the rest |
| Disc | `ISO*` | Rust disc reader |
| Host | `vout_*`, `pl_*`, `PAD*`, `in_keystate`, `plat_trigger_vibrate`, `spuUpdate`, `spuDelayedIrq`, `out_register_libretro`, `SaveFuncs`, `Sys*` | Rust host |
| Other | `mz_uncompress`, `time`, `errno`, `abort` | Stub or small |

c2rust on `gte.c`:

- Release 0.22.1 does not build against LLVM 23; upstream `0e4dd746` does.
- `__builtin_clrsb` is not supported; a force-included inline function replaces it.
- The 3,844 lines of output then build as `no_std` for our target with
  nightly-2026-11-23, no errors, 140 warnings. It imports `psxRegs` and `DIVIDE`.
- Not tested for behaviour; that needs the step 1 oracle.

## Memory plan

Only cold data goes to PSRAM. Hot data shares internal RAM with other games, as
one game runs at a time.

| Data | Size | Where |
|---|---|---|
| Two memory cards (`sio.o`), used only for saves over a slow emulated link | 256 KB | PSRAM |
| CD sector buffers (`cdr`, `read_buf`) | 37 KB | PSRAM |
| Other `.bss`, with SPU mix buffers, interpreter cache and GPU state | about 40 KB | Internal, shared |
| PS1 RAM, VRAM and sound RAM | 2 MB, 1 MB, 512 KB | PSRAM; too big for internal RAM |

- The shared space is `session::REGION` (50 KB) and the overlay area (191 KB).
  PS1 hot data and hot code must both fit; profile to split them. None of it may
  come out of core 0's stack.
- C globals keep their values between launches. Zero and re-initialise them at
  each game start.
- Measure the cost of the PSRAM data on the board.

## First run on the frame

`firmware/emulators/ps1`, feature `ps1`: the frame boots into the disc image
that the build names. It is part of the firmware, and nothing is written to the
card. From `firmware/`:

```sh
KAMENO_PS1_DISC=/path/to/game.bin cargo kameno --features ps1
```

Tried with [Notris](https://github.com/jbreckmckye/notris) (release `build`),
on the PC (`cargo run --example run`) and on one frame:

- The title and playfield draw (PC picture; on the frame, a text dump of an
  early picture and a count of pictures presented to the panel).
- At first about 4 frames a second: 198 ms to emulate a frame, 8 ms to convert it.
  The PC takes 1.6 ms. Core 0's stack keeps 32 KB.
- Why it is slow (counted on the frame, 2026-12-28): one PS1 frame (564k of
  its cycles, about 320k instructions) took 43 million instructions and 79
  million cycles. So it is the number of instructions, not memory stalls. The
  interpreter emulates load delays, calls each operation through a table and
  tests for events on every branch.
- That test walked the pending event bits one at a time from bit 0; it now
  jumps to the set ones (`psxevents.c`): 34 million instructions, 172 ms,
  about 5 frames a second. The rest of the way needs the recompiler (step 4).
- Moving the interpreter's files to internal RAM changed nothing.

## Speed: what upstream runs, added 2026-12-28

Notris on the frame, per picture:

| | Emulate | Convert | Pictures a second |
|---|---|---|---|
| Interpreter | 171 ms | 8 ms | 5 |
| RV32 recompiler (`rv32rec/`) | 10 ms | 8.8 ms | 52 |
| Vector drawing and colour conversion | 9.4 ms | 3.9 ms | 49 |
| Screen cleared only when its margins change | 7.8 ms | 3.9 ms | 59 |
| GPU on core 1 | 3.1 ms | 5.1 ms | 59 |

- Pictures were hashed on the frame and compared with the PC build
  (interpreter, plain C drawing) at each step: the same. Notris draws little,
  so most polygon routines have not run.
- The vector routines are upstream's assembly and need Espressif's GCC
  (`riscv32-esp-elf`, at `~/.espressif/tools/` or `KAMENO_RISCV_ESP_GCC`):
  clang does not know the instructions. Chip v3 needs `xespv2p2`.
- RAM: nothing of PS1 stays in internal RAM when no PS1 game runs. Its 9 KB
  of hot routines and its statics are in the overlay area that the emulators
  share; the translator's 48 KB of work arrays are on the heap.
- Not taken from upstream: "approximate" shading (two of its files do not
  assemble), its MDEC split and sound mixing (no sound yet), and its cache and
  PSRAM settings (512 KB L2, 128-byte lines), not compared with this firmware's.
- `gpu_async.c` is changed to return when its queue is empty, so that a core 1
  task runs it (`src/threads.rs`); upstream gives it a thread.
- Not tried: pads and touch buttons in a game, commercial games, long runs.
- Not there: sound, saves, CD audio, games from the card, the recompiler, GPU
  on the second core.

Differences from the plan:

- C that stayed, none of it touching hardware: the base's `plugin.c` and
  `vout_pl.c` (tables and calls between core parts) and a new `glue.c`
  (configuration, start order, callbacks).
- Memory cards are on the heap (`sio.c` changed). The rest of the core's `.bss`,
  78 KB, is in the overlay area (`main/overlay.x`).
- `malloc` and `free` are esp-alloc's.

## Playing from the card, 2026-12-28

Build with `cargo kameno --features ps1`. Put a game's `.cue` and the `.bin` it
names in `/ROMS`; it is listed on the PS1 tab. The disc is read while it plays
(24 blocks of 32 sectors in PSRAM). The memory card is `<name>.ps1.sav` beside it.

Checked on the frame with the Notris homebrew:

- starts from the card in 0.5 s, 60 frames a second, emulate 3.3 ms, picture 5.2 ms;
- stops and starts again three times, PSRAM free unchanged;
- memory card written, and found again at the next start;
- sound reaches the speaker path (Notris itself is silent).

On a PC, Tekken 3, Gran Turismo 2 (Arcade) and Tony Hawk's Pro Skater 2 boot on
the built-in BIOS, and the two tried for sound (Tekken 3, THPS2) produce it.
On the frame (first screens, no buttons pressed):

| Game | Frames a second | Emulate | Picture | Size |
|---|---|---|---|---|
| Tekken 3 | 33 | 19 ms | 9 ms | 256x240 |
| Tony Hawk's Pro Skater 2 | 28 | 17 ms | 12 ms | 320x240 |
| Gran Turismo 2 (Arcade) | 24 | 22 ms | 12 ms | 320x240 |

Upstream reports about 12, 10 and 12 ms of its first core in play.

CD audio tracks are read from the same image (their places come from the
`.cue`); none of the games tried has played one yet.

Controls: touch has the four symbols, L1, L2, R1, R2, Select and Start. A USB
controller also gives L2, R2, L3, R3 and, once a stick moves, a DualShock with
two analog sticks. Not yet tried with a controller on the frame.

The emulator task is held on core 0 only while a PS1 game runs (translated code
runs on the core that wrote it, and the other one draws).

## Sending games, 2026-12-28

`tools/protocol/ps1_upload.py game.cue <port or address>` renames the image to
`.img` and rewrites the sheet, as `.bin` means a firmware update to the frame.

- USB (the port used for flashing): 500-650 KiB/s, about 20 minutes a disc.
  A 1.5 MB file read back identical.
- Wi-Fi: with the factory radio firmware (reports 0.0.0) the radio stops
  transmitting after a few megabytes of upload. With ESP-Hosted 2.13.1 on the
  C6, 144 MB went up in twelve files at 0.6 to 1.2 MB/s without a stall.

## Reaching 60 fps without hurting SNES or GBA, 2026-12-28

First pass on Tekken 3 (`KAMENO_TEK_BENCH=1`, active 3D fights, `184x240` bob):

| Stage | FPS | Emulate | GPU (core 1) | Wait | JIT | Picture |
|---|---:|---:|---:|---:|---:|---:|
| Baseline | 31 | 25.1 ms | 30.8 ms | 1.2 ms | 20.0 ms | 3.3 ms |
| Paced DMA + auto frameskip + profile gate + 30 KB IRAM | 38-39 | 24.2 ms | 20.6 ms | 0 ms | 20.2 ms | 2.5 ms |
| `cdr` in PSRAM + 65 KB IRAM (interlaced Unai, GTE, HW/mem) | 40 | 23.2 ms | 18.8-19.3 ms | 0 ms | 19.5 ms | 2.5 ms |
| `CODE_IN_PSRAM=true` (256 KB L2) | 46-47 | 20.4 ms | 17.4-17.6 ms | 0 ms | 18.3 ms | 2.1 ms |
| `CODE_IN_PSRAM=true` + 512 KB L2 cache (30% vol audio on) | **59-60** | **15.3-15.5 ms** | **13.3-14.1 ms** | **0 ms** | **13.9 ms** | **1.1 ms** |

Both SNES (`Kirby Super Star`: 3.4 ms emulate, 8.9 ms painter, 0 gaps, 0 not
drawn) and GBA (`Final Fantasy VI Advance`: 6.1 ms emulate, 59.7 fps, 0 gaps,
0 not drawn) also got faster on 512 KB L2 + `CODE_IN_PSRAM=true`, and Core 0's
stack headroom grew from 32 KB to 47 KB. The 512 KB L2 switch runs inside
`esp-hal`'s early `.rwtext.checked` startup (`Cache_Set_L2_Cache_Mode`), so the
standard 2nd-stage bootloader and OTA updates keep working unchanged.

Changes already landed (all PS1-only, `.overlay.*` and `.stack` for other
emulators unchanged):

- PS1 enabled in `default` features of `firmware/main/Cargo.toml`.
- `platform::dma::Paced` held while PS1 is visible.
- Per-primitive GPU profiling gated behind `kameno-ps1/profile`.
- Auto frameskip (`pl_rearmed_cbs.frameskip = -1`) driven by `gpu_async_backlog()`,
  plus skipping BGR555->RGB565 conversion on core 1 when a newer flip is queued.
- PS1 display margins unified onto `GameMargins` in `runtime/src/ui/game.rs`.
- `cdr` (35 KB) moved to PSRAM; `.overlay.ps1` expanded to 65 KB (76 KB cap).

### Next: `CODE_IN_PSRAM` + 512 KB L2 cache plan

Because `rv32rec` inlines almost all GTE and memory ops into its 8 MB generated
code cache in PSRAM, Core 0's remaining ~7.5 ms gap vs upstream (~12 ms) is
dominated by 256 KB vs 512 KB L2 cache misses (compounded by 80 MHz QIO flash
instruction fetches and 1024x600@60 Hz DSI scanout).

1. **Enable `ESP_HAL_CONFIG_CODE_IN_PSRAM = "true"`**
   - Moves `.text` and `.rodata` from 80 MHz QIO Flash (40 MB/s) into 250 MHz
     Hex PSRAM (~1 GB/s) at early boot (`esp-hal` `code_in_psram`).
   - Measure Tekken 3 (PS1), Kirby SA-1 / Star Fox (SNES), and FF6 / Emerald
     (GBA) on the frame to confirm gains and zero regressions.
2. **Switch to 512 KB L2 cache (`ESP_HAL_CONFIG_L2_CACHE_SIZE = "512KB"`)**
   - Requires a matching ESP32-P4 2nd-stage bootloader built with
     `CONFIG_CACHE_L2_CACHE_512KB=y` (ESP-IDF v5.5).
   - Cuts HP SRAM from 512 KB to 256 KB: retire or shrink `kameno_overlay_area`
     (191 KB) since SNES (191 KB) and GBA (126 KB) hot code now fit inside the
     512 KB L2 cache backed by 250 MHz PSRAM; trim `APP_STACK` (72 KB -> 44 KB)
     so `.trap` + `.rwtext` + `.data` + `.bss` + stacks fit cleanly in 256 KB.
   - Re-verify SNES (Kirby SA-1, Star Fox) and GBA (FF6, Mario Kart, Emerald)
     hold full 60 fps alongside PS1.
3. **Core 1 GPU (`18.8 ms` -> `< 12 ms`):**
   - Port/fix upstream's `PCSX_GPU_APPROX` (`unai_poly_rows_ap.S` and
     `unai_poly_gt_ap.S`) if needed after the 512 KB L2 cache win.

## Speed in play, 2026-12-30

Scripted input (`KAMENO_TEK_BENCH=1 KAMENO_PS1_TEST=1 KAMENO_BENCH_PLAY=1`,
start the game over TCP, read UART0). Shown pictures a second, steady parts:
Tekken 3 fight about 50 of 60 (not full), Gran Turismo 2, Tony Hawk's Pro
Skater 2, Crash Bandicoot and Spyro 28-30 of 30, Driver 28-30 after stretches
of 1-3 that were not looked at.

- Disc blocks are read ahead while the console runs (`disc.rs`): Tekken 3 lost
  0.6 ms a frame to waiting, now 0.05 ms; emulated 56.7 -> 58 fps.
- A shortcut for BIOS callbacks in the Rust HLE BIOS hung Crash Bandicoot after
  its first screens; removed.
- Tekken 3's limit is drawing on core 1: 16.5 ms a frame. Without any colour
  conversion it shows 55. No gain from: a smaller picture, flat shading on
  textured polygons, hot drawing code in internal RAM (the main span loop was
  not moved), L2 preload of the next GPU list node.

Gameplay with the test scripts on the second frame (emulated/shown): Crash
Bandicoot and Spyro 59-60/29-30, Driver 59-60/29-30, Tony Hawk's Pro Skater 2
57-59/25-29. Each game draws 30 new pictures a second. Loading screens and
the changes between screens go lower.

Both main menus held 60 fps (Tekken 3, Gran Turismo 2). Line skipping is not
an open gain for Tekken 3 fights: they are interlaced and bob already draws one
field. A third queued frame with a 512 KB command buffer gained nothing.

Generated code runs with `sp` under `psxRegs`, and interrupt handlers use that
stack: keep nothing below `sp`. The registers kept for a resume are above
`psxRegs` (`jit_stack.S`); below `sp` they were overwritten with a USB
controller plugged in, and the frame reset. Such a crash reports itself as
"Stack overflow detected".

## Even pictures, 2026-12-31

A picture was put up whenever core 1 had drawn it, so a 30 fps game at full
speed still showed 9% of its pictures for one refresh and 9% for three. Now
each picture is numbered by the console's vertical blank and shown with the
SNES's `Cadence`, in order, and the display's frame interrupt swaps the buffer
(`Display::present_at`): the emulator holds core 0 too long for the UI task to
do it on time. In play, Crash Bandicoot, Spyro and Gran Turismo 2 keep almost
every picture up for two refreshes; Tony Hawk's Pro Skater 2 has about 10% at
one or three. Count it with the `Ps1 display:` log line.

Tekken 3 fights are unchanged in speed: 50 to 55 shown and about 55 emulated,
with about 13% of pictures up for two refreshes. Locking them to every other
picture ran the game at full speed and evenly, at 30 shown; rejected as too
few pictures.

Emulated CPU cycle cost: Tekken 3 (`TEKKEN3SL`) at 240 runs at full speed but
the game itself drops to 30 fps; rejected. At 200, Tekken fights are unchanged (17 ms a frame, 55 emulated).
A fight profile has about half of core 0 in translated game code and no other
large item (10 s of samples, 2026-12-31). Tony Hawk is now at the default
instead of 175: it runs at full speed (71% of pictures on time, not 86%), which
is preferred because below full speed the sound is stretched and lower.

## Stalls, 2026-12-31

- A game's disc reads waited for the file service, which ran in the picture
  frame's task, pinned to core 0, where the emulator yields about once a frame:
  75 KB took 20 to 350 ms instead of 6. That task now runs on either core and
  is urgent (`storage/card.rs`).
- Each jump around the disc opened the image again by name, 70 ms in `/ROMS`.
  A kept handle is now copied (`storage/files/read.rs`).
- A game paused off screen left about 600 KB of PSRAM, so videos failed to
  start and were marked broken. It now gives up its disc cache and pictures
  while off screen (6.7 MB free), and failed items are tried again.

Still open: a long seek in the card's cluster chain takes up to 170 ms the
first time.

Also open: a few single steps take 200 to 280 ms (seen in Tekken 3, Driver and
Tony Hawk, at the same point each run), with a gap in the sound. The time is in
the CPU part, not disc, SPU or GPU. Measured: about 90% is block translation
(Tekken 3 fight start: 836 blocks, 182 of 199 ms, `rv32rec_translate` 164 ms,
about 200 us a block). The PC samples are spread thinly over the translator, no
single hot spot. Building the crate with `opt-level = "s"` made it slower.

## Memory contention, 2026-12-31

A Tekken 3 fight frame takes 17.0 ms on core 0 (GPU 17.5 ms on core 1) at full
speed, and 14.6 ms (GPU 16 ms) with a 16 ms sleep after each frame: what the
rest of the system does costs core 0 about 2.4 ms. The build before the Rust
port (80e3e16b, resume registers fixed) took about 15.1 ms while itself running
at half rate, so the port is not the cause. Not measured: the screen refresh's
share. Halving the panel clock to 26 MHz to test it gives a black screen.

## Porting to Rust

After step 5, one module at a time: the Rust module exports the same C symbols,
shared state is `repr(C)`, and the C file is deleted once hashes match the
oracle.

1. **Done (2026-12-28):** `gte_divider` (52 lines -> `src/gte_divider.rs`),
   `decode_xa` (339 lines -> `src/decode_xa.rs`), `mdec` (848 lines ->
   `src/mdec.rs`), `gte` + `gte_nf` (1,384 lines -> `src/gte.rs`). All 4
   removed from `build.rs`, 12 host unit tests passing, verified on hardware
   with Tekken 3 and Tony Hawk's Pro Skater 2 at 59-60 fps (30% volume,
   `MDEC PIE matched scalar conversion`).
2. **Done (2026-12-28):** `gpu.c`, `spu.c`, `psxevents.c` (`src/events.rs`),
   `psxdma.c` (`src/dma.rs`), `psxcounters.c` (`src/counters.rs`), `psxhw.c`
   (`src/hw.rs`), `psxmem.c` (`src/mem.rs`), `r3000a.c` (`src/r3000a.rs`),
   `sio.c` (`src/sio.rs`), `pad.c` (`src/pad_sio.rs`), plus shared `repr(C)`
   register layout (`src/regs.rs`). All 10 removed from `build.rs` (6,398 lines
   of C replaced across Phases 1–2), 14 host tests passing (including C/Rust
   struct layout assertions), verified on hardware with Tekken 3 and Gran
   Turismo 2 at 59-60 fps (30% volume, memory card saves working). Note:
   `psxinterpreter.c` remains in C for PC host runs (unused on the frame).
3. **Done (2026-12-28):** SPU (`plugins/dfsound/`: `dma.c`, `freeze.c`,
   `registers.c`, `spu.c`, `out.c`, `nullsnd.c` + included `adsr.c`, `reverb.c`,
   `xa.c` -> `src/spu/{mod,adsr,adpcm,xa,reverb}.rs`, 4,136 lines of C replaced,
   10,534 lines total across Phases 1–3). Heap-allocated `Box<Spu>` (512 KiB SPU
   RAM + buffers in PSRAM, freed in `SPUshutdown`), direct `ps1_host_sound`
   output. 18 host tests passing, verified on hardware with Tekken 3 (59–60 fps,
   SPU 239–245 µs/frame) and Tony Hawk's Pro Skater 2 (59–60 fps, SPU
   267–275 µs/frame) at 30% volume with clean PSRAM free across game switches.
4. **Done (2026-12-28)**

   - `gpulib`, asynchronous GPU processing, color conversion and Unai now use
     Rust in `src/gpu/`. Unai handles GP0 commands, clipping, rasterization,
     interlace and pixel spans. ESP32-P4 uses existing C and assembly
     accelerators in `unai/` through `src/gpu/unai/fast.rs`.
   - Removed `gpulib_if.cpp` and C++ build step. Host comparison against
     original renderer matched VRAM, extended registers, field parity, command
     consumption and timing across 907 GP0 batches. Lit 4-bit sprites
     reuse a shaded palette when texture, CLUT and destination are disjoint.
     Another 270 sprite draws matched original VRAM. 24 host tests passed.
   - Gran Turismo 2 Arcade initially ran at 41 and 48 fps during first two
     five-second windows. CPU waited for space behind two queued flips.
     With automatic frameskip, a full queue now defers presentation until
     next vblank. Draw commands stay queued and blanking still waits.
   - ESP32-P4 v3.2 fresh boot from SD measured 54, 59 and 58 fps across
     first three windows with zero GPU wait. Phase 4a measured 54, 59 and
     59 fps. After switching games, Tekken 3 reached 60 fps and Tony Hawk's
     Pro Skater 2 reached 59–60 fps. Samples cover startup and intros.
5. **Done** — Rust HLE BIOS in `src/bios.rs` and `src/bios/hle.rs`.
   - Removed `psxbios.c` from firmware. Rust handles A0, B0 and C0 calls,
     boot, exceptions, memory cards and save states. B0 shares C0 storage
     starting at slot 128. Compressed Shinonome fonts match original bytes.
   - All 25 host tests passed. Boot RAM and ROM hashes, A0 results and
     heap cycle counts matched original C. Tests also cover B0 and C0
     dispatch and BIOS save-state round trips.
   - ESP32-P4 startup measured 54, 59 and 59 fps in Gran Turismo 2 Arcade
     with zero GPU wait. Tekken 3 reached 60 fps after switching games.
     Tony Hawk's Pro Skater 2 reached 60 fps on the next switch.
6. **Done** — `rv32rec` (~16,000 lines of C removed).
   - Ported RV32C and Zcb expansion (`src/rvc.rs`), R3000A instruction decoder
     (`src/rv32_decode.rs`), fast GTE handlers (`src/rv32_gte.rs`), jump/branch
     slot patcher (`src/rv32_link.rs`), RV32 code generator (`src/rv32_gen.rs`),
     and the recompiler dispatcher, block/span cache, dormant/saved-word
     allocator, link manager, T1 guards, runtime helpers, lazy slow-path builder,
     and loop fast-forward (`src/rv32rec/{mod,cache,runtime,ff}.rs`).
   - Cleaned up `src/rv32_gen.rs`: shared C ABI structs from `crate::rv32rec`,
     moved read-only tables to immutable `static`, switched ~264 internal
     functions to Rust ABI, fixed 22 `unused_parens` warnings, 52 mangled
     `PsxRegisters` offsets, and 4 hex address literals missing `0x`. Also fixed
     `R3000Anote` enum values in `src/rv32rec/mod.rs` and `src/mem.rs`.
   - Removed the entire `rv32rec/` C directory from the crate and `build.rs`.
   - All 34 host tests pass and `cargo kameno` release firmware links cleanly
     with zero warnings in `kameno-ps1`.
   - Verified on ESP32-P4 v3.2 (all 64 random JIT self-tests passed, 30% audio,
     backlight 85%): Gran Turismo 2 Arcade measured **54, 59, 57 fps** during
     boot/FMV startup and then locked at **60 fps** across 5 consecutive 5-second
     windows (0 µs GPU wait, 14.4–14.6 ms emulate), Tekken 3 **58–59 fps**
     (0 µs GPU wait, 12.0–12.7 ms emulate), and Tony Hawk's Pro Skater 2
     **59–60 fps** (0 µs GPU wait, 10.2–10.6 ms emulate), with clean PSRAM free
     across game switches (17,913 KiB).
7. **Done** — CD-ROM controller and async reader pass-through (`cdrom.c` +
   `cdrom-async.c`, 2,374 lines -> `src/cdrom.rs`).
   - Removed both C files from `core/libpcsxcore/` and `build.rs`.
   - Implements CD-ROM registers (`0x1f801800..0x1f801803`), command state
     machine, SubQ/autopause/report, XA-ADPCM/CDDA playback, DMA3 (`psxDma3`),
     save-state freeze (`cdrFreeze`), and `cdra_*` forwarding to `src/disc.rs`.
   - All 36 host tests pass and `cargo kameno` release firmware links cleanly
     with zero warnings in `kameno-ps1`.
   - Verified on ESP32-P4 v3.2: Gran Turismo 2 Arcade reached **60 fps**
     (54, 59, 57, 60 fps; 0 µs GPU wait), Tekken 3 reached **60 fps** (58, 60
     fps; 0 µs GPU wait), and Tony Hawk's Pro Skater 2 locked at **60, 60 fps**
     (0 µs GPU wait), with clean PSRAM free across game switches (17,913 KiB).
8. **Done** — R3000A CPU interpreter (`psxinterpreter.c`, 1,441 lines ->
   `src/interpreter.rs`).
   - Removed `psxinterpreter.c` from `core/libpcsxcore/` and `build.rs`.
   - Exports `psxInt`, `execI`, `execIOne`, `execIHle`, `intFakeFetch`,
     `intApplyConfig`, and `MTC0`, with `ICACHE` (5 KiB) placed in
     `.bss.psram`.
   - All 39 host tests pass and `cargo kameno` release firmware links cleanly
     with zero warnings in `kameno-ps1`.
   - Verified on ESP32-P4 v3.2: all 64 JIT-vs-interpreter self-tests passed on
     every boot; Gran Turismo 2 Arcade reached **60 fps** (54, 59, 57, 60 fps;
     0 µs GPU wait), Tekken 3 reached **60 fps** (38, 59, 60 fps; 0 µs GPU wait
     in steady state), and Tony Hawk's Pro Skater 2 reached **60 fps** (47, 59,
     60 fps; 0 µs GPU wait), with clean PSRAM free across game switches
     (17,913 KiB).
9. **Done** — Core support, game hack DB, plugin bindings, and ISO/EXE loader
   (`psxcommon.c`, `plugins.c`, `frontend/plugin.c`, `database.c`, `misc.c`,
   plus retiring unused `cheat.c` and `ppf.c`; 3,791 lines -> `src/database.rs`,
   `src/system.rs`).
10. **Done** — Retired `glue.c` (416 lines), `gpu_layout.c`, and host-only
    `emu_if.c` (917 lines). Host `kameno-ps1` now builds with zero C files and
    passes all 41 unit tests with zero warnings.
11. **Done** — ESP32-P4 Unai PIE C wrappers (`unai/unai_fill.c`,
    `unai/unai_sprite.c`, `unai/unai_poly.c`, 2,258 lines ->
    `src/gpu/unai/sprite.rs`, `src/gpu/unai/poly.rs`) with compile-time ABI
    offset assertions matching the `.S` PIE assembly kernels.
    - **Zero C/C++ files remain in `firmware/emulators/ps1/build.rs`** (only
      the ESP32-P4 `.S` assembly kernels and `jit_stack.S` are assembled).
    - Release firmware shrank by 26 KiB (`4,892,192` bytes), free PSRAM grew by
      64 KiB (`17,977 KiB` steady across game switches), and game boot times
      dropped ~75 ms.
    - Verified on ESP32-P4 v3.2 (backlight 85%, 30% audio): Gran Turismo 2
      Arcade booted in 305 ms and reached **60 fps** (55, 59, 57, 60 fps;
      0 µs GPU wait), Tekken 3 booted in 363 ms and ran at **59 fps** (41, 59,
      59 fps; 0 µs GPU wait in steady state), and Tony Hawk's Pro Skater 2
      booted in 327 ms and reached **60 fps** (48, 60, 59 fps; 0 µs GPU wait).

Driver's city drive was slow because of a wait, not the recompiler. Each frame
the game copies 16x10 pixels of the picture being drawn to a spare corner of
VRAM and reads them back, and a read waits for all queued drawing (about 7 ms
there). For Driver, small reads take what is there (`STALE_SMALL_READS`, set in
`database.rs`), so the game sees the previous frame's pixels. The same drive
went from 52.6 to 58.2 emulated and 23.9 to 27.1 shown frames a second. A PC
profile (`--features pc-profile`, `KAMENO_PROFILE_WARMUP` to reach gameplay)
showed it as `gpu_async_sync_nocheck` on the emulating core. Tekken 3 fights
show no such wait.

## Open work

- **Multi-disc support:** add `.m3u` playlist parsing (or a disc-swap action in
  the in-game pause menu) that opens the virtual CD lid (`SetCdOpenCaseTime` /
  `cdra_close`), swaps the active `.cue`/`.img` image in `src/disc.rs`, closes
  the lid so the game detects the new disc, and shares a single memory card
  (`.ps1.sav`) across all discs of the same title.

c2rust is for big, branchy, cold code. Its output is unsafe, so a module counts
as done only after clean up. Small or hot code is ported by hand.

Stripes test, same day: the panel DMA read one fixed word in internal RAM instead of the frame buffer
(temporary patch, not kept), so that the screen refresh took no PSRAM bandwidth. Tekken 3 fights on
frame 2: core 0 emulate 17.0 → 15.2 ms, GPU 17.4 → 16.0 ms, 52-56 → 59-60 emulated fps, no sound
gaps in the fight. The refresh reads (1024×600×2 bytes × 60, 74 MB/s) are what keeps fights under
full speed. Not tried: scaling band by band into internal RAM while the panel reads.

Also tried on the same fights, no change (core 0 emulate stayed 17.0-17.2 ms): CPU and cache masters
at top priority in AXI_ICM (arbitration, read and write QoS; all were 0), and panel DMA bursts with
ARLEN 64 in place of 16.

Scaling the picture strip by strip with the PPA while the panel reads is too slow: one 4-row slice to
10 lines (260 µs on screen) took 259 µs for 184 wide and 402 µs for 320 wide; with 16-row PPA blocks
209 and 336 µs; with the 4 rows in internal RAM 200 and 311 µs.
Next to try: the PPA widens each picture only (240 lines into PSRAM), and the panel DMA reads lines
copied into internal RAM, repeating each 2 or 3 times through its linked list.

Line-repeat prototype (20 line LLIs over 8 lines in internal RAM, refilled by a second VDMA channel):
core 0 emulate 13.8 ms and 60 emulated fps in Tekken 3 fights, but the panel got no picture, so that
is the cost with no refresh at all, not a result. The DSI bridge, with the DMA as flow controller,
takes `dma_flow_multiblk_num` blocks per refresh (4 bits, so 15 at most) when multi-block is on; with
0 it took all 600 line blocks once and never started the next frame. Restart writes at vertical blank
did not help.

Solved the same day: the bridge starts a refresh only after a block end matched
`dma_flow_multiblk_num`, and its block counter has 4 bits. With multi-block on and the number 0, block
ends are ignored; writing 600 % 16 = 8 after block 590 makes block 600 end the frame, and writing 0
after it lets the next one run. 60 Hz, 0 underruns. Tekken 3 fights with the prototype (on-screen
buttons hidden, unlike the earlier runs): core 0 emulate 14.8-15.4 ms, 59-60 emulated and 57-60 shown
fps, no sound gaps in the fights.

## Cold code is interpreted, 2026-12-31

A block is now interpreted until it has been reached 16 times, and only then translated
(`warm` in `rv32rec/runtime.rs`). Screen changes run mostly once-only code. Same scripted runs on
frame 2, before → after:

| Game | Longest frame | Sound gaps |
|---|---|---|
| Tekken 3, fight load | 199 → 112 ms | 339 → 248 ms |
| Tony Hawk 2 | 244 → 125 ms | 722 → 497 ms |
| Gran Turismo 2 | 197 → 110 ms | 1027 → 877 ms |
| Driver | 92 → 80 ms | 75 → 63 ms |

Average emulated fps did not change. A threshold of 64 was worse (Tekken load 133 ms). In the
112 ms Tekken frame, translation still took 55 ms (208 blocks).

## Lines from internal RAM, 2026-12-31

A picture of up to 240 lines is no longer stretched to 600 lines in
PSRAM. The panel's DMA reads each line 2 or 3 times from 16 KB of internal RAM instead
(`DsiDpi::commit_lines_at`, `Display::present_lines_at`). The RAM is the session region, which PS1
does not use. Touch buttons are drawn into those lines, squeezed: the panel stretches them back
(`GameMargins`). Their text and curves are 2 or 3 pixels coarse from top to bottom. A higher picture
is sent as whole frames, as before. The change between the two comes at the end of a frame.

Same scripts, in play:

| Game | Emulated fps | Shown fps | Emulation per frame |
|---|---|---|---|
| Tekken 3 fights | 54-57 -> 59-60 | 51-55 -> 59 | 16.5 -> 14.5 ms |
| Driver, city | 57 -> 59 | 27 -> 28 | 16.5 -> 15.5 ms |
| Tony Hawk 2 | 59 -> 59-60 | 27-28 -> 27 | 14.4 -> 13.7 ms |
| Gran Turismo 2 | 59 -> 59 | 29 -> 29 | no clear change |

The 110-150 ms freezes when the screen changes are not affected.

What to know before changing it:

- The DSI bridge stops for good if it does not know the end of a frame in time, and a restart of the
  DMA does not free it. So the last line's descriptor stays locked until the interrupt told the bridge.
- Halves of the ring are counted from the DMA's address, not from interrupts. A late interrupt stands
  for two halves, and the next one may come for a half that was counted already.
- Writing to a VDMA channel that runs is a bus fault. In recompiled code it shows as "Stack overflow".
- The interrupt may be 0.26 ms late, then the panel flashes. Three things kept interrupts off for
  longer, 524 times in 3 minutes of Tekken and Tony Hawk: cache writeback of a whole frame (now in parts of 8 KB),
  the 8 battery samples, and I2C for touch and sound. After that: 0 in all four games. The log line
  "Ps1 display" counts them ("lines late since boot").
- The interrupt has normal priority. The highest was not needed, and a timer at Priority3 crashed in
  recompiled code before.

## Code translated ahead, 2026-12-31

The freezes that were left came from translation: a new screen or part of a level runs 100 to 450 new
blocks in one frame, at 0.2 ms each. The console now remembers the blocks that a game used
(`rv32rec/ahead.rs`): address, hash of the instructions, and where the translator guessed that the
loads and stores go. `<name>.ps1.jit` beside the memory card keeps them (196 KB, written when the game
is left). When a remembered block is in RAM again, it is translated in the time that a frame has left.
The first play of a game, or of a new part of it, still freezes as before.

Longest frame in play, same scripts:

| Game | Before | After |
|---|---|---|
| Gran Turismo 2 | 70-127 ms | 20 ms |
| Tony Hawk 2 | 130-204 ms | 26 ms |
| Driver, city | 32 ms | 21 ms |

What made it slower at first, each with the same translated code:

- **Guesses.** They come from the registers at the time of translation. With other registers, Tekken 3
  ran at 11 fps. So they are stored, as 2 bits for each load or store. One in the scratchpad has to be
  passed on as such (`SP_SPAD`): the lowest access of its group may be below the address made up for it.
- **The switch for fast loads and stores** (`REC_T1_OFF`) goes off for good after too many failed
  checks in 1024 translations. With all translated ahead, few translations follow, so the count never
  started again: Tony Hawk 2 at 9 fps. It now starts again each second, too.
- **Room in the region.** The slow path of a load or store is built when it first runs, in its block's
  region. In a full region it is built in a scratch area, again for each run: 1100 times a frame in
  Driver, 20 fps. Blocks translated ahead leave 96 KB of each region free (`CURSOR_MIN`).
- **Room in the cache.** In 4 MB, 1000 to 1700 remembered blocks found no place, and new ones dropped
  1 MB of others in play. It is 5.5 MB now. The disc cache gave the memory (48 -> 24 blocks of 75 KB);
  8 and 6 MB do not fit.

To look for such things, count what runs: a profile (`pc-profile`) showed the translator at work in
frames where the count of translated blocks was 0.
