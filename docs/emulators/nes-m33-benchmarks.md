<!-- This Source Code Form is subject to the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES Cortex-M33 baseline

Current-source refresh and matched device profiles:
[2026-10-26 performance report](nes-performance-2026-10-26.md).
Follow-up code changes and matched device gains:
[cached-read and tile optimization](nes-optimization-2026-10-26.md).
Latest callback, byte-row, and packed-rendering measurements:
[fast-read results](nes-fast-read-2026-10-26.md).
Current pipeline work and ongoing device comparisons:
[optimization loop](nes-optimization-loop.md).
The measurements below describe earlier revisions; the refresh preserves its
own ELF/JSON snapshots rather than treating this historical baseline as current.

D3 uses actual `thumbv8m.main-none-eabihf` machine code, opt-level 3, fat LTO,
two codegen units and panic abort. Standalone image maps 8 MiB XIP flash at
0x10000000 and 520 KiB SRAM at 0x20000000. Startup copies hot code/data and
clears BSS. VM uses static pinned storage; configuration/result words occupy
fixed scratch-bank addresses. Link assertions reserve 64 KiB stack space.

262 target-only function-section annotations place reachable core code in
`.nes_ramfunc.<module>.<function>`. Unique sections and ordinary linker GC
exclude unreachable legacy allocators and unused functions. Removing annotations
recovers identical source bodies in all 14 changed files; proof/hashes are in
`target/nes-type-probe/d3a-body-identity.json`. Host behavior remains unchanged.

Unicorn 2.1.2 runs Cortex-M33 model; Capstone 5.0.3 decodes each basic block
once and verifies full byte coverage. Code remains immutable after startup copy.
Two warmup runs and two warmup-plus-measured runs must produce identical counts
and state. Both frame and CPU/audio state digests match host at each frame count.
Unsupported instructions report PC/opcode; codegen flags are not changed to hide
model failures. Counts represent decoded instruction slots; CPI is an estimate.

```sh
python3 -m venv target/emulators/unicorn-venv
target/emulators/unicorn-venv/bin/python -m pip install unicorn==2.1.2 capstone==5.0.3
cargo xtask nes-m33-bench --case all --hot
```

Baseline uses three warmup frames and six measured frames, spanning complete
NTSC CPU-remainder periods. Hot section is 39,418 bytes at 0x20000000.
`nes_opcode` is at 0x20001104; `nes_apu_frame` at 0x20006d94. Actual SRAM
execution is counted, rather than inferred from a nonempty section.

| Case | Instructions/frame | SRAM instructions/frame | Estimated ms at 1.4 CPI / 275 MHz |
| --- | ---: | ---: | ---: |
| BG | 4,200,318.33 | 3,383,590 | 21.383 |
| SPR | 4,472,612.50 | 3,602,654.50 | 22.770 |
| APU | 4,251,497 | 3,461,101 | 21.644 |

ELF SHA-256: `0c4cb914721cbc5fec60e694030cda5dcd2f9e718fb27701f038bc40f56e1f0e`.
Full counters, repeated results, tool versions, digests and hot blocks:
`target/emulators/nes-m33/m33-bench-results.json`. Log:
`target/emulators/nes-run/d3-final-baseline.log`.

D4 decision: current estimate exceeds 16.639 ms NTSC budget and 2.0M headroom
instruction target. Do measured D5 optimizations without sound/support cuts.
If further gains need device evidence or show diminishing returns, retain
performance debt and finish integration under P1. No stutter-free claim.
Computed ROM access and output hashing are included; SD-cache misses, packed
strip conversion, display DMA, scheduler contention and real CPI need separate
integration/device measurements.

Largest sampled blocks are background tile expansion, CPU bus/host ROM access,
line output hashing and sprite evaluation. First low-complexity experiment:
force inline existing background tile expansion so caller can eliminate call/
stack argument overhead and optimize known field offsets. Record actual target
count and code-size delta before accepting it.

## D5.1 accepted: inline background tile expansion

Changed only `#[inline]` to `#[inline(always)]` on the existing tile helper.
M33 instruction counts fell by at least 1% in all workloads, repeated runs
matched, and host/M33 frame and state digests remained equal. Release hot code
grew 380 bytes to 39,814, leaving 186 bytes below the 40,000-byte D6 cap.

| Case | Before | After | Reduction |
| --- | ---: | ---: | ---: |
| BG | 4,200,318.33 | 4,148,103.33 | 1.243% |
| SPR | 4,472,612.50 | 4,421,213.50 | 1.149% |
| APU | 4,251,497 | 4,199,282 | 1.228% |

Host D2 frame/state traces matched for all three cases; SMB World smoke passed
1,200 frames. ELF SHA-256:
`f86a82b990a9ebfcc9eb751dc4073d3df0852dc208e3d8af14db3ee940aff4b9`.
Artifacts: `target/emulators/nes-m33/m33-bench-results.json` and
`target/emulators/nes-run/d5-inline-baseline.log`. Keep this measured change;
remaining 186-byte section margin makes the next hot-code increase budget-bound.
