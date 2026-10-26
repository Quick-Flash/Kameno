<!-- This Source Code Form is subject to the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# PPU register representation design (R1b)

This is a source-analysis proposal following the R1a CPU/controller convention,
not an implementation or acceptance record. The lead must accept each bounded
phase and its measurements before dependent work starts. It preserves the
current PPU approximation, register side effects, mapper callbacks, scanline
ordering and rendering algorithm.

## First phase: register bytes and scroll state

Add the following `Copy` integer-backed `#[repr(transparent)]` types to
`supren-nes/src/registers.rs`. Their private integer is the only writable
representation. `from_bits` and `bits` preserve every raw bit. Tiny methods
should use the established `#[inline(always)]` convention, subject to target
code-size measurements.

| Existing representation | Proposed type and field in `nes_ppu` | Exact interpretation and methods |
| --- | --- | --- |
| `_45` / `_46`, `c2rust_unnamed` | `PpuControl(u8)`, `control` | `nametable() -> u16` reads bits 0..1; `address_increment() -> u16` returns 1/32 from bit 2; `sprite_pattern_high()`, `background_pattern_high()`, `large_sprites()`, `master_slave()`, `nmi_enabled()` read bits 3..7 as booleans. |
| `_43` / `_44`, `c2rust_unnamed_0` | `PpuMask(u8)`, `mask` | `grayscale()`, `show_background_left()`, `show_sprites_left()`, `show_background()`, `show_sprites()` read bits 0..4; `emphasis() -> u8` reads bits 5..7; `rendering_enabled()` tests bits 3/4. Raw output callbacks continue to receive `bits()`. |
| `_41` / `_42`, `c2rust_unnamed_1` | `PpuStatus(u8)`, `status` | Named `SPRITE_OVERFLOW=0x20`, `SPRITE_ZERO_HIT=0x40`, `VBLANK=0x80` masks; `contains(mask)` and `set(mask, bool)` follow `CpuStatus`. Bits 0..4 are retained even though execution mostly ignores them. |
| `_40`, `c2rust_unnamed_2` | `ScrollLatch(u8)`, `scroll_latch` | `fine_x() -> u8`, `set_fine_x(u8)` use bits 0..2; `second_write() -> bool`, `set_second_write(bool)` use bit 3. Both setters preserve bits 4..7. |
| `_38` / `_39`, `c2rust_unnamed_3` | `PpuAddress(u16)`, `v` | `coarse_x()`, `coarse_y()`, `nametable()`, `fine_y()` return `u16` from masks `0x001f`, `0x03e0`, `0x0c00`, `0x7000`; matching setters truncate incoming values to the field width and preserve every other bit. |
| `_36` / `_37`, `c2rust_unnamed_4` | `PpuAddress(u16)`, `t` | The same representation and methods as `v`; do not duplicate the type or introduce two writable representations. |

`PpuAddress` must retain bit 15. The translated generated fields occupy bits
0..14, but both unions expose the complete `u16` and state files retain it.
Read/write PPU memory masks `v` with `0x3fff` at the bus access boundary;
`from_bits`, field setters and `bits` must not normalize to a 14/15-bit value.

Initially keep scroll arithmetic at its existing call sites, expressed through
these methods and `from_bits`. Small hardware operations can subsequently be
named `increment_address(amount)` (wrapping `u16`), `write_address_high(data)`,
`write_address_low(data)` and `copy_horizontal_from(t)` if this reduces duplicated
expressions without changing callback placement. Their exact transformations
are:

- First `$2006` write: `(old & 0x00ff) | (u16::from(data & 0x3f) << 8)`;
  this clears bits 14 and 15 as the existing implementation does.
- Second `$2006` write: `(old & 0xff00) | u16::from(data)`, then copy all of
  `t` to `v` before the existing MMC3 address callback.
- `$2007` increments by 1/32 with full `u16` wrapping after the memory
  operation and before the existing MMC3 callback.
- Horizontal copy: `(v & 0xfbe0) | (t & 0x041f)`; preserve all other bits.
- Vertical advance: fine Y increments until 7; then clear fine Y and handle
  coarse Y 29 (wrap and toggle bit 11), 31 (wrap without toggling), or ordinary
  increment. Keep this algorithm and its scanline position unchanged.

Do not move `$2000` NMI edge handling into a generic setter. Its previous NMI
enable value, new value, current VBLANK and `irq_nmi_delay=1` behavior remain in
the existing register-write routine. `$2002` returns the original full status
byte before clearing VBLANK and resetting the write latch. Undefined-register
reads currently return `oam_addr`; preserve that behavior.

### State-file asymmetry

The raw controller/status policy established in R1a also applies to the three
PPU register bytes and both address words. Write using `bits`; read through
integer locals, preserving the legacy byte-reader mutation-on-error behavior
and word-reader commit-on-success behavior. No reference cast or transmute is
needed.

The scroll latch is an exception in the *existing format*: the writer emits
only `fine_x | (second_write << 3)`, dropping bits 4..7. The reader updates only
those low fields and preserves the destination's existing high nibble. Keep
that asymmetry explicitly, for example `serialized_bits()` returning
`bits() & 0x0f` and `apply_serialized_bits(value)` preserving `bits() & 0xf0`.
Replacing those operations with a whole-byte assignment would change state
restoration even if ordinary execution starts with zero high bits.

### Consumer and alias migration

The functional register/scroll consumers are `nes.rs` (renderer/orchestration),
`nes_ppu.rs` (register and memory access), `nes_state.rs`, `bench.rs` and
`output.rs` tests. Mapper 96 reads raw `v`; retain the full word there.
The following mapper files read background/sprite enable bits and need the
corresponding named `PpuMask` accessors:

`4, 5, 12, 37, 44, 45, 47, 49, 52, 74, 90, 114, 115, 117, 118, 119, 121,
165, 176, 187, 189, 191, 192, 194, 195, 196, 197, 198, 199, 205, 208, 209,
211, 215, 245, 249, 250, 251, 254`.

No functional PPU register consumer was found in the host runner, tools or NES
games integration. The runner does use bank-table storage described below.
Avoid conflating unrelated Mario `attributes` fields with NES sprite fields.

Remove definitions `_36`..`_46` and their copied aliases together. Each of
these types currently appears in 202 source files: the main definition plus
copied aliases across translated CPU/PPU/APU/ROM/state/mapper modules. Alias-only
edits do not authorize changes to those modules' execution. Re-run a whole-tree
search after conversion, including multiline field accesses and tests.

## Second phase: sprite byte fields and OAM storage

Remove `_32`/`_33` and `_34`/`_35` using `SpriteAttributes(u8)` and
`SpriteTile(u8)` in a four-byte copied `Sprite` record. Retain the current
`sprite_info_t` name as a temporary alias if needed by the existing sprite-line
types; API renaming can finish with orchestration cleanup.

- `SpriteAttributes`: `palette() -> u8` reads bits 0..1; `behind_background()`,
  `flip_horizontal()` and `flip_vertical()` read bits 5..7. Preserve unused bits
  2..4 in `from_bits`, `bits` and any setters.
- `SpriteTile`: `pattern_8x16() -> bool` reads bit 0 and
  `tile_index_8x16() -> u8` reads bits 1..7. `bits()` remains the complete tile
  index for 8x8 sprites. The 8x16 even tile is `bits() & 0xfe`.

Remove OAM union `_31` using one `Oam([u8; 256])` with integer-addressed
`read(u8)`, `write(u8, u8)`, `bytes()` and `bytes_mut()` access. Preserve raw
256-byte storage for OAMDATA, DMA and serializers. A copied `sprite(index)`
decodes `[y, tile, attributes, x]` from an exact four-byte array chunk, rather
than reinterpreting memory as `Sprite`. The existing sprite loop already copies
each selected sprite, so this does not require a second OAM array, allocation,
changed selection order or a rendering-algorithm change. Use a bounded sprite
index (e.g. `u8 & 63`) where it makes the index invariant explicit and removes
unnecessary bounds checks. No OAM or sprite references should span mapper/bus
callbacks.

Consumers: `nes.rs` sprite selection/composition, `nes_cpu.rs` DMA and tests,
`nes_ppu.rs` OAMDATA, `nes_state.rs` raw transfers and `bench.rs` tests. Keep
existing bulk DMA memory copies and address-wrap behavior; replacing a bulk copy
with per-byte field dispatch is an avoidable performance risk. Remove the five
old types and copied aliases in the same phase (each also appears in 202 files).

## Separate storage work: bank and palette unions

`_27`/`_28` overlay `[pointer; 16]` with pattern (8), nametable (4), mirror (4)
arrays. `_29`/`_30` overlay `[u32; 32]` with background/sprite palettes of 16
entries each. They do not encode register bitfields and need not block the
first two phases. Migrate them in cartridge/renderer ownership work with one
flat array and named indexed views; never rely on adjacent struct fields to
implement flat indexing. They have broader pointer users in mapper modules,
`nes_mapper.rs`, `instance.rs`, mapper tests, the runner and state bank rebuild
code. Preserve exactly which bank/palette slots alias each named view.

## Validation and measurement

Add tests only for conversion boundaries not already covered:

- Exhaust all 256 raw values for register, latch, sprite-attribute and tile
  getters; exhaust setter inputs and verify that unrelated/unused bits survive.
- Exhaust all 65,536 `PpuAddress` words for getters and raw round trips. Check
  setter preservation over all base words and legal field values; cover every
  `u16` input on representative base patterns to verify oversized-input
  truncation without a four-billion-case Cartesian product.
- Exercise `$2005`/`$2006` alternating writes, `$2002` latch reset, status-read
  pre-clear return, NMI-enable rising edges during VBLANK, address wrap at
  `0xffff`, increments 1/32, vertical Y 29/31 and horizontal-copy masks.
- Test the scroll-latch state format independently: writes drop the high
  nibble, reads retain the destination high nibble. Compare existing serialized
  PPU byte/word order and exact values, including status low bits and bit 15.
- OAM tests cover all byte addresses and sprite records, ignored attribute
  bits, flip/palette/8x16 extraction, DMA wrap and byte-identical serialization.

Run the existing core/mapper, cached/direct, strip-output and NTSC/PAL frame,
audio and state comparisons against preserved artifacts. Migrate all mapper
feature variants together and build selected-mapper and mapper-all forms.
Use the repository xtasks for firmware/benchmark producers; do not overlap
producers sharing outputs.

Check host and target sizes/alignments, field offsets, full `Nes`/session RAM,
stack evidence, hot-section size and M33 counts. Transparent replacements should
retain byte/word size and alignment; `Sprite` remains four bytes/alignment one
and OAM remains 256 bytes/alignment one. Measure actual enclosing layouts rather
than inferring acceptance from newtype sizes. OAM record decoding may change
load selection/alignment, and inlining methods can duplicate hot code. Existing
R1a baseline hot-code size already exceeds the historical 40,000-byte threshold
under the current toolchain, so document the baseline and compare deltas; a
budget increase requires explicit lead resolution. Do not turn a representation
change into a new rendering or timing model to recover bytes.
