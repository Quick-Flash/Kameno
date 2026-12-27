<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Game Boy and Game Boy Color

## Library design

- **Instance API.** `Gb<H: Host>` owns its host. `Host` is a trait:
  `rom_read` and `rom_len` are required; cartridge RAM, errors, boot ROM, line
  output (`draws_lines`/`draw_line`, which receives the CGB palette state) and
  serial default to "callback absent". Static dispatch, so calls inline (about
  3% faster than `fn` pointers, identical traces). Two instances are two `Gb`
  values.
- **Persistence.** `state.rs`: `save_state`/`load_state` (full machine plus
  cartridge RAM) and `save_battery`/`load_battery` (cartridge RAM, RTC
  registers and sub-second counter). Format: magic, `u16` version, ROM
  identity (title, header and global checksums, length), explicit
  little-endian fields, FNV-1a-64 trailer. Saves stream through `StateSink`;
  loads check length, magic, version, ROM, checksum and every bool/enum before
  any field changes. Field lists destructure each struct without `..`, so a
  new field fails to compile until the format covers it.
  `gb-state-roundtrip.py` restores at four frames on 42 ROMs in both profiles
  and requires the uninterrupted trace. MBC2 internal RAM is not saved, but
  `init` clears `cart_ram` for MBC2 headers (no declared RAM), so it is also
  unusable: an inherited emulation gap, not lost save data.
- **Speed (host, 2026-10-22, Ryzen 9 7900X, release).** The timing corrections
  cost about 2.3x versus the original C (the original is fast because it is
  inaccurate; comparing Rust against it compares different emulators). Rust is
  about 14% slower than equally corrected C (7.61 s vs 6.70 s over six
  fixtures x 6000 frames), with identical traces. The host runs 50-160x faster
  than real time, which says little about the RP2350 (XIP cache dominates);
  measure on the device. The next lever is batching timer/LCD catch-up to
  event deadlines with identical traces. `tools/emulators/gb/gb-bench.py
  --candidate NAME=PATH ...` reproduces it (first candidate is the baseline;
  the stock runners hash about 230 KB per frame, which compresses ratios).

## Timing and validation

- Timer reads sample one T-cycle before end of data M-cycle to match TIMA writes. Instruction completion advances remaining cycle.
- HALT recomputes deadlines after each event. LCD mode boundaries use dots 80, 252 and 456. Double speed converts LCD dots to CPU cycles.
- CGB-C speed switching uses two-byte STOP and a `0x20004` pause. Unarmed and button-held wake paths have Rust tests only.
- Compare both original and corrected C references. The [timing patch](../../tools/emulators/corrections/gb-timing.patch) applies to a scratch copy.

See [hardware results](gb-validation.md), [public suite](gb-public-testing.md)
and [SM83 performance](gb-validation.md#sm83-instruction-test-performance).
