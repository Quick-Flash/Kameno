<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# G2e: STOP and CGB system coverage review

Status: coverage diagnosis complete. Seven new mapped-bus scratch tests run:
**3 pass and 4 fail**. The failures reproduce in the frozen C implementation.
They are additional system-coverage failures, not explained away by the
passing instruction vectors or G2d frame fixtures. No production core behavior
was changed in this card. Next is the scoped G2f STOP implementation.

## Primary evidence and bounded expectations

Pan Docs revision `abeda621759a8e2b322b368eacf4d31ec48eb4df` was resolved
through the upstream GitHub commit API. Exact fetched bytes and SHA-256s are
recorded in `target/emulators/gb-diagnosis/g2e-docs/sources.json`:

| Source | SHA-256 |
| --- | --- |
| `Reducing_Power_Consumption.md` | `04bd92bbccbac2fa6819b8f30f6d239ddd8f5e78fe477b7ce7fd89fd0154a7a2` |
| `CGB_Registers.md` | `df0c3b0885b5ee0b8068c88979dcfe65ff45d209023307d6014cebc74a005f9b` |
| `Timer_and_Divider_Registers.md` | `88b4bf1e8611a2c5fa6562732124e30f86a3487d6bc4691d7bfb08d87eb0c5b8` |
| `imgs/stop_diagram.svg` | `b90e7fd47020e1fe1c60151450c88744f212d3da6ef10dfc93d048b56b1c8dd8` |

The [STOP description and decision diagram](https://github.com/gbdev/pandocs/blob/abeda621759a8e2b322b368eacf4d31ec48eb4df/src/Reducing_Power_Consumption.md)
make behavior conditional on selected/held input, pending enabled interrupts,
IME and speed-switch arming. A normal STOP with no selected button held and
no pending enabled interrupt consumes two bytes. Without an armed speed
switch, it enters STOP and wakes on a selected joypad input going low.
The [divider description](https://github.com/gbdev/pandocs/blob/abeda621759a8e2b322b368eacf4d31ec48eb4df/src/Timer_and_Divider_Registers.md)
requires DIV reset and suspended ticking during STOP.

[KEY1 and clock domains](https://github.com/gbdev/pandocs/blob/abeda621759a8e2b322b368eacf4d31ec48eb4df/src/CGB_Registers.md)
specify arming via bit0, a speed toggle on STOP, and automatic arm clearing.
CPU/divider/timer clocks scale with CGB speed; LCD timing remains in dots.
G2c's tests already cover scaled HALT/line boundaries. The new NOP test checks
the divider/TIMA and LCD clock domains independently of the transition itself.

Do not infer exact speed-switch pause timing from this review. The prose
mentions 2050 M-cycles/8200 T-cycles; the diagram separately mentions an
approximately `0x20000`-T-cycle automatic exit. These are different observable
claims and are insufficient to select one delay for every state/revision.
Interrupts during that pause are also marked TODO upstream. A timing-sensitive
implementation needs an independently identified test or stronger hardware
evidence; neither guessed constant is an accepted new expected result.

## Reduced probe and first checkpoints

The probe runs the actual mapped `__gb_step_cpu_x`, without activating the
flat-memory instruction adapter. Its immutable ROM is:

```text
0100: 10 00      STOP 00
0102: 3e 99      LD A,99
```

Initial PC=`0100`, A=`00`, IME/IE/IF=`0`, JOYP=`3f`, physical buttons=`ff`,
DIV=`ab`, divider phase=`e0`, LCD disabled, TAC disabled. No input is held or
selected and no interrupt is pending. CGB switch probes additionally set CGB
mode and KEY1 arm=1; both starting speeds are tested.

| Test | First checkpoint / independent expected | Actual | Reduced cause |
| --- | --- | --- | --- |
| Normal to double speed | First STOP: speed1, arm0, PC`0102` | speed1, arm0, PC`0101` | Padding byte is not consumed |
| Double to normal speed | First STOP: speed0, arm0, PC`0102` | speed0, arm0, PC`0101` | Same missing padding handling |
| DMG divider reset | First STOP: full divider`0000` | `abe4` (44004) | No STOP reset; ordinary 4T timer tail runs |
| STOP blocks execution until wake | Three step calls without input: A remains`00` | A=`99`, PC`0104` | No stopped state; padding executes as NOP, then LD executes |

Passing controls are KEY1 arm/disarm masking, unchanged speed for an unarmed
STOP (both speeds), and 64 NOPs in both speed modes: DIV advances 256 CPU
clocks, TIMA advances 16 at TAC05, LCD advances 256/128 dots. These controls
do not validate the failing STOP transition or claim all CGB timing is correct.

Frozen C reports the same first STOP state for DMG and both CGB directions:
PC`0101`, visible DIV`ab`, phase228 (`e4`). Its third DMG call also reaches
PC`0104`, A=`99`. This is an inherited source limitation, not a Rust-only
translation mismatch. The original source's active STOP branch only toggles
`doubleSpeed` and clears `doubleSpeedPrep`; it has no STOP/wake state.

## Commands and counts

Use the existing native toolchain/cache environment from G2a/G2d:

```powershell
python -B target/emulators/gb-diagnosis/fetch_g2e_docs.py
cargo test --manifest-path target/emulators/gb-diagnosis/g2e-probe/Cargo.toml --target-dir target/emulators/gb-diagnosis/g2e-build --offline
```

The Rust command intentionally exits **101**, with **3 passed, 4 failed,
0 ignored**, in 0.00s after compilation. Full failure values are in
`g2e-system-probe.log`. C compilation uses the exact frozen flags from
`target/emulators/gb/compile_commands.json`, the scratch
`g2e_stop_reference.c`, and frozen minigb APU. Exact argv is in
`g2e-c-command.json`; build/output logs are `g2e-c-build.log` and
`g2e-c-stop.log`. No C or Rust emulation source was edited for the probes.

The existing G2d gate remains passing: original C 16/16 frozen cases;
Rust 16/16 corrected-reference cases per profile, ordinary and sanitized C
builds; 13/13 corruption/input tests; 8/8 ordinary Rust tests per profile;
500,000 vectors per profile; Mooneye 25/25. These completed runs precede this
diagnostic-only addition. The four new STOP failures remain explicitly open.
No old tests were waived, no expected files regenerated, and no production
code changed after those runs.

## Test adapter boundary and next card

The pinned flat-memory SM83 STOP vectors observe an opcode fetch and PC+1;
they do not carry a hardware joypad/KEY1/interrupt/clock-domain environment.
Their elapsed-cycle comparison is already unspecified. They cannot substitute
for the mapped STOP tests above. Preserve every existing vector register,
memory and bus assertion when introducing a device-level STOP transition;
do not alter fixture data, skip STOP cases or rewrite their expected PC.

G2f must define the CPU-instruction versus device-transition boundary clearly,
implement independently justified normal STOP/wake and armed-switch effects,
and make stepping/frame execution bounded while stopped. Promote the reduced
tests into durable mapped-core regressions when implementing the fix. Test
input wake, pending interrupts, both CGB directions, divider behavior and
reset/reentry. Obtain a stronger timing oracle before accepting a guessed
speed-switch pause. Recheck both vector profiles, all 25 Mooneye cases and
the complete G2d gate. Keep unknown glitch/model-specific behavior explicit.

Changed durable files: this report and work-card/handoff updates. Diagnostic
crate, C runner, sources and logs stay under `target/emulators/gb-diagnosis/`.
Safe instance ownership, cartridge/RTC persistence, save states and idiomatic
cleanup remain later work. USB/Bluetooth link multiplayer is a possible later
feature, not part of this card or an accepted capability.
