<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# G2f: STOP device transition and wake

Status: **complete for the scoped STOP/device-transition card.** All gates pass on
this tree: mapped regressions, 500,000 SM83 vectors per profile, Mooneye 25/25,
the pinned CGB-C hardware STOP/KEY1 gate (11/11 per profile), and the G2d
corrected-reference gate (16/16 debug and release). The reference now includes
a reviewed STOP correction (`tools/emulators/corrections/gb-timing.patch`,
ledger entry `stop-device-transition`). No frozen source, fixture or golden
changed. Remaining limits are listed at the end.

## Scope of the Rust change

`supren/crates/supren-gb/src/system.rs` (new) is the device boundary around
the shared SM83 instruction step. `core.rs` changes are limited to:

- the STOP opcode requests a device transition instead of toggling speed inline;
- `__gb_step_cpu_x` ends by calling `__gb_advance_peripherals`, the existing
  peripheral loop split out unchanged;
- `gb_run_frame` calls `system::step` and returns while the CPU is stopped;
- KEY1 reads return `0x7e | speed<<7 | armed` in CGB mode and `0xff` in DMG
  mode (the unused bits are read as 1, as on hardware);
- reset clears the new device-state fields.

`system_tests.rs` (new) contains the mapped-bus regressions. The SM83 vector
adapter and its frozen comparisons are unchanged.

Device behavior, all in `system.rs`:

| Condition at STOP | Behavior |
| --- | --- |
| no pending enabled interrupt | consume the padding byte through the mapped bus (STOP is 2 bytes) |
| selected joypad line held | enter a button-halt state until input changes or an enabled interrupt arrives |
| any STOP | reset DIV through the normal write path |
| CGB and KEY1 armed | toggle speed, clear the arm bit, and pause the CPU for `0x20004` clocks, interrupted by a pending enabled interrupt |
| otherwise | enter stopped state; only a selected joypad low line wakes it |

Stopped and paused states consume bounded device slices (≤256 clocks, clipped
to the current LCD mode endpoint); they never fetch or retire opcodes.

## Speed-switch timing evidence

The pause constant is supported by the pinned Gambatte CGB-C hardware-result
tests (`tools/emulators/gb-stop-cgb-tests.json`, pokemon-speedrunning/gambatte-core
`5a41a68c25402421fb1983ddadc9faf2418ddb0f`, `speedchange*`, `key1*`). Their
expected values are the CGB-C hardware outputs encoded in the filenames.

| Build | Hardware STOP/KEY1 gate |
| --- | --- |
| before G2f device model | 2/11 pass |
| G2f device model | 11/11 pass per profile |

Pan Docs (`abeda621…`) documents the 2-byte STOP, DIV reset and KEY1 arming.
Its prose (2050 M-cycles) and diagram (≈`0x20000` T-cycles) describe different
observable delays, so this card takes the constant from the hardware-result
tests rather than either prose claim. The interrupt-during-pause behavior is
marked TODO upstream and is not claimed as hardware-verified; the model
interrupts the pause on any pending enabled interrupt. The revision dependence
(CGB-C tested only) is an explicit limit.

## Reduced regression and first event

Command (debug and release candidates, corrected gate):

```sh
python -B tools/emulators/gb-corrections.py \
  --candidate target/emulators/gb-rust/debug/gb_reference.exe \
  --candidate target/emulators/gb-rust/release/gb_reference.exe
```

Result: `RuntimeError: gb-cpu-03: checkpoint 23`, expected
`PC=c464 AF=ed40 DIV=164`, actual `PC=c304 AF=0180 DIV=128`.

Instrumented scratch runs (scratch copy only, under
`target/emulators/gb-diagnosis/bisect/`) show the first event: an armed CGB
STOP at `PC=c302`, `IF=e0 IE=00 IME=0`, buttons released, `JOYP=3f`. Nine of
the sixteen corrected cases (`gb-cpu-03`…`gb-cpu-11`) execute the same event.
The other seven execute no STOP instruction in the instrumented runs.

Each STOP effect was disabled alone in a scratch copy:

| Disabled effect | Checkpoint 23 result |
| --- | --- |
| none (G2f model) | PC `c304`, DIV `128`, registers differ |
| padding consumption | PC `c303` (differs) |
| DIV reset | DIV `156` (differs) |
| speed-switch pause | PC/AF/BC/DE/HL/SP match reference; only DIV `132` and hashes differ |

With the original STOP handling restored, the gate passes 16/16 debug and
16/16 release. The old corrected reference therefore encodes all three pre-G2f
STOP effects implicitly; the corrected C reference did not model the new device
behavior. Each G2f effect is independently supported (hardware tests for the
pause and DIV reset; Pan Docs for the 2-byte STOP), so the reference is stale,
not the device model.

## Reference correction and the JOYP fix

The corrected C reference now models the STOP device rules. Its
reference-only helpers use the same bounded idle slices as `system::advance_idle`,
and an idle entry skips the opcode path but runs the peripheral loop. The
first attempt failed on checkpoint 23 memory. Dumping WRAM, VRAM, HRAM/IO, OAM
and cartridge RAM from both runners isolated one byte: `JOYP` (`0xFF00`),
which the Rust device step wrote back to memory (`0xff` vs C `0x3f`). The
device step now only reads the selected lines, as C does. The memory-hash
difference was that single byte, not a timing effect.

## Verification on this tree

| Command | Result |
| --- | --- |
| `cargo test -p supren-gb --lib` (debug, log `h-now-tests-debug.log`) | 23 passed, 0 failed, 1 ignored |
| `cargo test -p supren-gb --lib --release` | 23 passed, 0 failed, 1 ignored |
| `CARGO_PROFILE_TEST_OPT_LEVEL=3 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true python -B tools/emulators/sm83.py test` | 500,000/500,000 in debug and release |
| `python -B tools/emulators/mooneye.py target/emulators/gb-rust/release/gb_reference.exe` | 25/25 pass |
| `python -B tools/emulators/gb-stop-cgb.py test --candidate …debug… --candidate …release…` | 11/11 per profile pass |
| `python -B tools/emulators/test_gb_corrections.py` | 13 tests OK |
| `python -B tools/emulators/gb-corrections.py …debug… …release…` | 16/16 debug and 16/16 release PASS; original C 14/14 + 2/2 |

Not rerun in this card: original-C `check.py` replay, ASan/UBSan builds, and
the full `cargo xtask` pre-commit set.

## Remaining limits

- The reference models the STOP device rules only for the armed CGB path that the
  corpus executes; unarmed and button-held STOP wake stay Rust-only tests.
- Button-held and unarmed-DMG STOP wake are covered only by mapped Rust tests;
  no pinned hardware ROM exercises them here.
- The 2-byte STOP and the `0x20004` pause are CGB-C evidence; other CGB
  revisions and interrupt coincidence during a pause are not established.
- Safe instance API, persistence, idiomatic cleanup, the C-free `no_std`
  reference boundary and firmware integration remain unstarted.
