# NES output colors

B6 preserves frozen upstream 64-color ARGB palette when PPUMASK color bits
are clear. Core emits native six-bit indices and scanline PPUMASK; host converts
those values at output boundary. Firmware must use same conversion semantics
before packing pixels into existing display strips.

Grayscale selects `index & 0x30`. Emphasis bits 5/6/7 select red/green/blue;
PAL swaps red and green selections. References: [PPU registers](https://www.nesdev.org/wiki/PPU_registers),
[color emphasis](https://www.nesdev.org/wiki/Colour_emphasis), and
[NTSC video](https://www.nesdev.org/wiki/NTSC_video).

Emphasis uses explicit software RGB approximation, not measured analog output.
Each emphasized *other* channel attenuates channel by 3/4. Zero, one or two
other selections therefore use integer factors 16/16, 12/16 or 9/16, with
floor rounding. Alpha remains 255. Combined emphasis darkens all channels.
This approximation preserves emphasis behavior without adding palette assets
or analog signal simulation. Existing scanline renderer samples PPUMASK once
per line; sub-scanline color changes remain timing limitation.

Literal white output for NTSC emphasis masks 0..7:

```text
FFFFFFFF FFFFBFBF FFBFFFBF FFBFBF8F
FFBFBFFF FFBF8FBF FF8FBFBF FF8F8F8F
```

PAL swaps entries 1/2 and 5/6. Rust tests compare literal tables, all 64
grayscale indices, mask-zero palette preservation and combined grayscale/tint.
Pinned corrected C refreshes cached palette when PPUMASK bits 0/5/6/7 change;
Rust converts sampled indices directly at output boundary.

Reduced independent regression `tools/emulators/nes-regressions/palette-mask.c`
has 82 assertions: frozen source passes 7/fails 75; corrected source passes 82.
Corrected C normal and ASan/UBSan gates pass all six correction regressions,
17 reference fixtures and upstream unit tests (99 run, 95 pass, 4 skipped).
Evidence: `target/emulators/nes-run/b6-{check,sanitize}.log`.

Pre-change mask audit covered 17 fixtures plus 82 system ROMs and observed no
visible-scanline grayscale/emphasis use. Evidence:
`target/emulators/nes-colors-probe/summary.md`. This does not establish absence
of writes during blanking, later gameplay or other ROMs. Original goldens and
frozen vendor files remain unchanged. Rust debug/release tests, required CPU vectors, corrected replay 17/17 per
profile and system suite 43/43 pass after runner conversion. All 15 commercial
smoke runs pass; all 45 captured images remain identical. Ninja Gaiden changes
62 of 3,600 frame RGB hashes during frames 2796–2917; CPU, RAM and audio
fields remain identical throughout. Corrected C with same scripted input matches
new Rust full 3,600-line trace byte-for-byte. This is expected output correction,
not new gameplay divergence. Evidence: `target/nes-type-probe/b6-smoke-comparison.json`,
`target/emulators/nes-smoke/b6-release.json`,
`target/emulators/nes-run/b6-{unit-debug,unit-release,vectors,accept,suites}.log`.

Scripted comparison details: `target/emulators/nes-b6-diagnosis/summary.md`.
