/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

# NES APU register conversion design

This note scopes a future APU register/state representation conversion. It is
not an APU algorithm rewrite. Keep the existing frame sequencer, channel
timers, length/envelope/sweep behavior, noise LFSR, DMC fetch/DMA and audio
mixing unchanged while changing names and accessors.

## Current representation and ownership

`nes_t` contains the whole `nes_apu` value; the APU owns two pulse channels,
triangle, noise, DMC, frame/status register unions, clock and IRQ state,
expansion audio state, and an 882-byte sample buffer (`supren/crates/supren-nes/src/nes.rs:37-53,107-123`).
The channel records and all their raw register unions are defined in the same
file (`nes.rs:224-469`). They are `#[repr(C)]` C2Rust layouts using
`c2rust_bitfields` (`nes.rs:7`); the crate depends on the no_std feature of
that macro crate (`supren/crates/supren-nes/Cargo.toml:17`).

The runtime owner is still the canonical translated APU record inside the
pinned `Nes<H>` core, not a separate Rust APU object. `nes_apu.rs` is the main
consumer: register read/write, oscillator mixing, frame clocks and DMC all
mutate it through `*mut nes_t` / raw pointers. CPU bus accesses route `$4000..=$4017`
through the APU and `$4020+` through mapper hooks (`nes_cpu.rs:186-203,388-400`).
Do not create simultaneous `&mut nes_apu` and `&mut nes_t` views as an interim
conversion technique.

State snapshots serialize the APU as one opaque native-size byte block:
`nes_state_write_apu` writes `size_of::<nes_apu_t>()` followed by the raw APU
bytes (`nes_state.rs:1131-1164`); `nes_state_apply_apu` reads directly into the
same storage (`nes_state.rs:2013-2026`). This format is layout-dependent. A
field conversion must preserve the serialized byte sequence and APU size, or
explicitly version and migrate the APU state section. Do not silently change
field order, padding, union size, or bytes retained for reserved bits.

Mapper modules repeat public aliases for the full `nes_apu`, expansion,
channel and anonymous C2Rust types; this is generated compatibility surface,
not independent APU ownership. Actual APU expansion integration is through
`nes_mapper_t.mapper_apu`, `.mapper_read_apu`, and `.mapper_audio`
(`nes.rs:56-86`), dispatched at the CPU bus boundary. Expansion state lives
inside `nes_apu.exp_audio`, and APU extension logic is in `nes_apu.rs`
(`nes_apu.rs:661-682,1219-1820,2705-2895`). Mapper 5/MMC5 has additional
square-channel state in `nes_apu_exp_t`; VRC6, N163, S5B and VRC7 also have
their own formats. Keep this expansion surface outside a first base-channel
register conversion.

## Recommended first slice: pulse and noise register wrappers

Start with the byte-wide pulse/noise control registers, because their current
consumers are local to the APU implementation and do not alter channel
algorithm state. Introduce `#[repr(transparent)]` integer-backed newtypes
whose sole stored field is `u8`; keep them `Copy` and provide named `const`
getters/setters for fields. Replace each C2Rust register union with the newtype
only when the owning struct's layout remains byte-for-byte compatible. Do not
store a second raw byte beside decoded booleans/fields. Preserve whole-byte
write/readback where the current code stores the original register.

Suggested named values and masks:

| Register type | Field bits | Required semantics |
| --- | --- | --- |
| `PulseControl` | volume/envelope 0–3; constant volume 4; length halt 5; duty 6–7 | Duty indexes the existing four 8-step wave patterns; volume remains 0–15. |
| `PulseSweep` | shift 0–2; negate 3; period 4–6; enabled 7 | Preserve zero-shift behavior, divider/reload order, and pulse-1 versus pulse-2 negate correction (`nes_apu.rs:275-305`). |
| `NoiseControl` | volume/envelope 0–3; constant volume 4; length halt 5; reserved 6–7 | Reserved bits are currently retained in the raw register byte; getters ignore them. |
| `NoisePeriod` | period index 0–3; reserved 4–6; loop/mode 7 | Preserve all 16 table indexes and region-specific period selection (`nes_apu.rs:221-246,546-550`). |

This makes the initial conversion bounded to four registers and their users in
`nes_apu.rs`: register writes around `$4000/$4001` and `$400c/$400e`, envelope
and length/sweep steps, and mixing (`nes_apu.rs:275-398,436-550,964-1121`). It
does not yet replace channel counters, phase accumulators, DMC, frame/status,
or expansion records. Keep field names/operations compatible until consumers
have moved; avoid parallel writable `raw` and decoded forms.

The next slice should cover triangle control/linear reload and high timer,
then pulse/triangle/noise timer-high plus length-load register values. Their
register behavior is entangled with length-counter reload/clock ordering and
the frame sequencer (`nes_apu.rs:311-424,839-875,977-1121`); land it separately
from the pulse/noise controls.

## Reserved bits, masks and state that must not be normalized away

The existing union bit layouts expose several fields with generated
`c2rust_unnamed` names. Unless register hardware has authoritative semantics,
replace those with explicitly named `reserved`/`unused` bit access only after
confirming the exact stored value and serialization use. Do not force them to
zero when reading a snapshot or rewriting a register.

- Frame counter register: bits 0–5 are unnamed, bit 6 IRQ inhibit, bit 7
  five-step mode (`nes.rs:224-235`). `$4017` writes retain the full byte, reset
  clock count, can clear frame IRQ, and in five-step mode immediately clock
  length/envelopes (`nes_apu.rs:1190-1210`).
- `$4015` status: bits 0–4 channel enables, bit 5 unnamed, bit 6 frame IRQ, bit
  7 DMC IRQ (`nes.rs:238-255`). Writes also clear channel length counters,
  start/stop DMC and update the combined IRQ line (`nes_apu.rs:1151-1188`).
  Reads report active lengths/bytes remaining, then clear both IRQ latches and
  recalculate the CPU IRQ line (`nes_apu.rs:905-957`).
- DMC `$4010`: rate 0–3; bits 4–5 unnamed; loop bit 6; IRQ enable bit 7
  (`nes.rs:288-302`). Rate is NTSC/PAL table indexed and masked to four bits
  (`nes_apu.rs:702-732,1122-1138`). `$4011` stores the raw byte but its DAC
  level is `data & 0x7f`, so keep reserved bit 7 in the raw register view
  (`nes.rs:277-287,1140-1144`).
- Triangle `$4008`: linear reload 0–6 and length halt/control 7; `$400b` high
  timer 0–2 plus length index 3–7 (`nes.rs:385-409`). Length halt also controls
  linear-counter reload; do not conflate it with the pulse/noise envelope
  loop bit.
- Noise `$400e` bits 4–6 are unnamed; `$400f` bits 0–2 are unnamed and bits
  3–7 encode length table index (`nes.rs:332-357`). `length_counter_table` is
  indexed without additional masking after the bitfield getter, so ensure the
  replacement getter stays exactly 0–31 (`nes_apu.rs:111-145,1111-1120`).
- Noise LFSR is a 16-bit union: only bits 0, 1 and 6 have names; the current
  algorithm and state tests use the whole LFSR word (`nes.rs:316-331`,
  `nes_apu.rs:2986-3032`). Leave it untouched in register slices.
- Timer high fields use bits 0–2; the same register byte supplies length index
  from bits 3–7. Preserve period construction, timer reloads, write-triggered
  length loads, and length counter behavior, not just the bit decode
  (`nes_apu.rs:977-1101`).

## Coupled behavior and excluded state

Frame timing is clocked from the main machine and branches between four- and
five-step cadence; IRQ inhibit suppresses frame IRQ, not DMC IRQ. The APU
combines frame/DMC IRQ into `irq_line`, which CPU interrupt handling consumes
(`nes_apu.rs:248-269,684-700,839-875`; `nes_cpu.rs` calls `nes_apu_irq_pending`).
Keep the two pending sources and status read side effects distinct.

DMC is not a simple register record. `$4010` updates the region table period
and may clear the DMC IRQ flag; `$4015` controls restart/stop. Playback fetches
bytes through `nes_cpu_dma_read`, updates address/count/wrap and can assert IRQ
(`nes_apu.rs:702-832,1122-1188`; `nes_cpu.rs:236-275`). A DMC register cleanup
must leave the DMA bus path, cycle stealing, interrupt timing and output-level
mask unchanged. Do not include DMC in the first pulse/noise slice.

The APU output path mixes pulse, triangle and noise state and appends to the
fixed sample buffer before a synchronous output callback. Preserve the
existing output buffer, phase arithmetic, table lookup, clipping and callback
chunk sizes (`nes_apu.rs:436-660`; `nes.rs:110-123`). No allocation or second
sample buffer is appropriate.

## Coordination and dependency boundaries

R1b converts PPU-only register/scroll unions. Do not touch its PPU types or
`nes_ppu.rs` consumers from this APU card. R1a has already changed CPU status
and controller types, including the state codec; an APU card should not rewrite
those CPU sections. The shared APU type declarations live in `nes.rs`, so the
APU type owner must serialize edits there with any PPU or CPU owner. Mapper
source changes are not required for pulse/noise controls: mapper callbacks are
dispatched separately and only consume mapper/expansion state. Defer any
shared `nes_apu` layout change that touches MMC5 or mapper APU callbacks until
the owning mapper consumers can migrate together.

Keep public legacy aliases during the first conversion. They are repeated in
`nes_apu.rs`, `nes_state.rs`, and mapper modules; remove them only after callers
are inventoried, not as part of a register semantics change. The crate's
`mapper-all` default includes host-only mappers, while shipping `supren-games`
enables mapper0/1/2/3/4/7/9 explicitly (`supren/crates/supren-nes/Cargo.toml:19-28`,
`supren/crates/games/Cargo.toml:30`). The core APU path must compile under both
feature sets; expansion/audio callback compatibility remains required for the
additional host mappers.

## Focused validation and size risks

Before conversion, preserve the CPU-vector and generated-frame baselines. For
each APU register slice, add direct write/read edge tests covering every bit
mask, reserved-bit retention, zero/maximum field values, `$4015` read-clear
behavior, frame counter IRQ inhibit/mode behavior, both NTSC/PAL tables, and
noise LFSR outputs. Run the existing `nes_apu` region/DMC/noise test
(`nes_apu.rs:2981-3038`), CPU bus APU read/write tests in `nes_cpu.rs`, mapper
5/MMC5 and expansion audio tests, and repeated state save/load traces if
available. Compare exact sample hashes, IRQ/state digests, output sample counts,
and byte-for-byte saved APU section before and after. Keep existing probe
failures classified as probes, not new gates.

Use `size_of`/alignment checks for every affected register/channel/APU type and
record `nes_t` size, `.nes_ramfunc`/firmware ELF sizes, and state snapshot APU
section length. A transparent byte newtype should retain byte size/alignment;
removing C2Rust unions may change containing struct padding and can shift every
field following `nes_apu` inside `nes_t`. `nes_apu` also embeds expansion state
and an 882-byte sample buffer, so do not accept a layout or code-size increase
without measuring target output. Accessor inlining can change hot `$4000..=$4017`
code size and M33 instruction count; keep register wrappers `Copy`, simple and
inline, and compare matched host/M33 workloads after the behavior gate passes.
