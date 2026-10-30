<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES speed after the 2026-10-30 rebase

The local `emulation` work (RAM consolidation, NES on the emulator task) was
rebased onto upstream `14792a4`. Upstream's `c3f75d4` had two speed changes
that conflicted with our design, and both were left out:

1. **NES hot code in SRAM.** Upstream copied `.nes_ramfunc.*` from flash into
   the shared `.gb_session` overlay at session start. Our
   [RAM consolidation](../ram-consolidation-plan.md) removed that overlay, and
   its plan already kept `.nes_code` in XIP flash. The NES runs from flash
   again.
2. **Line jobs composed off the emulating core.** Upstream's core emitted line
   jobs (captured tile rows, sprites, palette ids) into a `LineRing`, and a
   core-1 `nes_pack` task composed and packed them while core 0 kept
   emulating. Our `nes::runner` composes whole lines on the emulator task
   (`LINE_JOBS` off) and queues them through `LineQueue`; `draw_raw` packs only.

Upstream's correctness fixes in that commit (sprite priority, the APU quarter
counter, the 8-slot palette ring, center-button exit) were all kept.

Compared with the branch before the rebase, nothing got slower. Compared with
upstream, the NES probably did, by an amount nobody has measured. Measure
before choosing between the steps below.

## Step 1: measure

Use the existing device flow on the same ROMs and input as the
[2026-10-26 report](nes-performance-2026-10-26.md#frame-measurements)
(sampling after frame 600, 300 frames, first window discarded):

```sh
cargo xtask build-release
cargo xtask nes-play-device 'Punch-Out!! (USA).nes#profile#input' 40
cargo xtask nes-play-device 'Super Mario Bros. 3 (USA) (Rev 1).nes#profile#input' 40
```

Record for each build: FPS, `core` mean and maximum, `pixels`, `display`
minus `render`, deadline misses, and the PC-profile share of samples in the
`.nes_code` range. Builds to compare:

| Build | Code | Lines |
| --- | --- | --- |
| A: upstream `14792a4` | SRAM overlay | line jobs, core-1 packer |
| B: `emulation-rebased` | XIP flash | whole lines, runner |
| C: B + step 2 | `.data` SRAM | whole lines, runner |
| D: C + step 3 | `.data` SRAM | line jobs through `LineQueue` |

A against B gives the total regression. C isolates what code placement is
worth, and D isolates the line jobs.

## Step 2: NES hot code in `.data`

This is the same move `e1fc164` made for the Game Boy: the
`.nes_ramfunc.<module>.<fn>` link sections become
`.data.ramfunc.nes_<module>.<fn>`, cortex-m-rt copies them at boot, and the
`.nes_code` section and its symbols go away (also update `nes_play_device.rs`
and the profiler ranges that read them). The cost is resident RAM equal to the
section size. The 2026-10 M33 baseline measured 39,418 bytes, and compiling
every mapper in makes it larger, so read the real size from `memory.map` first.

Keep the change if it is worth its RAM. If the whole section is too big, the
PC profile from step 1 shows which functions to move: the CPU dispatch
(`nes_opcode`), the PPU line functions, and `nes_apu_frame` are the likely
candidates. Mappers other than the active one can stay in flash.

## Step 3: line jobs through the queue

`supren-nes` still has `LineJob`, `nes_background_line::<true>` and
`render_line_job`; only the host path is off. Let `NesHost` report
`supports_line_jobs()`, have `draw_line_job` copy the job into a `LineQueue`
slot instead of a composed row, and compose in `draw_raw` (which must stay
`#[no_panic]`, so composition needs a proven or documented path). This moves
background/sprite composition onto the display task, which can run on the
other core. Do this only if step 1 shows the runner is busy with composition
(`core` close to the frame budget while `display` waits).

## Later: shared RAM code

If both emulators need more SRAM code than resident `.data` can hold, design
one shared RAM-code mechanism for GB and NES inside the folded session layout
(the prover's overlay support in `supren-build` is still there for it). This
plan does not decide that; steps 1–2 show whether it is needed.
