<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES integration design

This note fixes firmware ownership and scheduling before implementation.
Host acceptance and remaining evidence live in [`nes.md`](nes.md) and
[`nes-suites.md`](nes-suites.md).

## Session and memory ownership

`GamePlugin` values live in `ActiveGame`, whose in-place slot can move. It
cannot contain `Nes<H>`: the core pins pointers into its own PPU, mapper and
callback context. `NesLive` stays small and holds a session-scratch lease plus
an address to the pinned instance. Construction initializes the VM in place
inside the lease. Drop destroys the VM there before releasing the lease.
No reference to scratch survives session teardown.

Use existing `session_scratch::BUFFERS` and its `TAKEN` lease, shared with the
drone simulator and Game Boy. Do not add a second static or grow
`SESSION_BYTES`. Place the NES scratch after `.nes_code`, which overlays the
same start of `.gb_session` as `.gb_code`. Link selected NES hot code at that
address and copy it from flash on NES lease acquisition, as GB does. Rename
the linker section and loader only if needed to make ownership explicit;
section rename must keep address and reservation unchanged.

Target probe-release measurements (2026-10-26), from ELF DWARF and section
headers. NES session layout uses aligned offsets:

| Region | Bytes | Owner and lifetime |
| --- | ---: | --- |
| `.nes_code` including alignment | 39,928 | Copied hot code; overlaps session start |
| `Nes<NesHost>` | 12,320 | Pinned VM, includes 96-byte host |
| Cache tables | 1,356 | Existing sector-cache metadata |
| PRG RAM | 8,192 | Battery bytes in place; no save staging copy |
| CHR RAM | 8,192 | Volatile cartridge RAM |
| Audio staging | 882 | One frame of unsigned mono samples |
| Audio ring | 8,192 | Exclusive emulator stream |
| ROM names and alignment | 4,850 | Remainder of `NesScratch` |
| ROM page pool | 65,536 | Existing page-cache mechanism |

`NesScratch` totals 43,984 bytes. NES uses 39,928 + 43,984 + 65,536 =
149,448 session bytes, leaving 21,664 bytes unused inside the existing
171,112-byte reservation. GB uses 40,240 bytes code + 27,064 bytes `GbScratch`
+ 103,808 bytes cartridge pool = 171,112 bytes. NES active session storage is
therefore 21,664 bytes below GB; combined reservation remains unchanged.
`DroneScratch` is 105,576 bytes, and `SESSION_BYTES` adds 65,536.
`ActiveGame` is 50,560 bytes for the whole game enum; NES keeps its VM in
session storage rather than adding that VM to the enum.

Reproduce sizes with `llvm-dwarfdump --debug-info
target/thumbv8m.main-none-eabihf/probe-release/supren` (`DW_AT_byte_size`),
and section placement with `llvm-readelf -S -l` on that ELF. GB and NES share
RAM VMA but require distinct flash LMAs. Explicit NES LMA after GB plus linker
assertions prevent the overlapping flash-image fault found during device
startup. Shared XIP cache-miss and NES copy calls use opaque function pointers
so bundled linker cannot reuse a veneer overwritten by the active image.
Image lengths include linker-added veneers. Stack scan currently reports an
8,448-byte maximum explicit frame;
this is not a call-chain or hardware high-water bound. Runtime stack margin
remains unverified.

`STRIP_BUF_A/B` remain the only display frame storage. The PPU's existing
256-byte native palette-index line is bounded working scratch. It is converted
to the current packed RGB444 `PixelRow` format directly into the strip rows;
no NES full-frame array is added. Crop source x=8..248 and y=8..232 (240×224),
center at screen y=48 on 320-pixel display. Preserve all PPUMASK emphasis bits
and use the tested NES palette conversion.

## ROM, saves and card ownership

Reuse GB's single registered `RomStore`, card lock and SD owner. The shared
`RomFolder` argument selects `/GB` or `/NES` for list, open and save; one card
pointer and one exclusive card lease serve both. Extension filtering follows
the selected folder (`.gb`/`.gbc` or `.nes`). Reuse the current single
100-byte USB autostart-name slot with a folder discriminator; do not add
another name buffer or card-owner static. The shared request slot and USB
StartGame routing now support both folders. GB's 512-byte page pool logic has
been extracted as `gameboy::cart::cache::SectorCache`. NES can use same cache
tables and pool with its own diagnostic callback; it remains coupled to the
shared `RomLayout` and `RomStore` types. The NES page cache stores 512-byte ROM
sectors and serves `Host::rom_read`; no whole-ROM copy. Optional host `--stats`
now records 512-byte page reads, distinct pages per frame and rolling 60-frame
working set. Fifteen commercial titles ran 3,600 scripted frames each with
trace equality against normal runs. Across54,000 frames, unique pages were
24 median,72 p95,85 max per frame; rolling60-frame unique set was28 median,
87 p95,135 max. Largest ROM was786,448 bytes (1,537 sectors). A64 KiB pool
leaves124 whole data slots after its map for that ROM and 8 KiB PRG RAM. The
observed 85-page per-frame ROM set plus at most16 PRG-RAM sectors fits; rolling
60-frame peaks show cache churn still needs the real E3 replacement-policy
test. These host counts do not measure SD miss latency.
CHR-ROM access is particularly frequent; E3 records per-title miss bursts and
cached-vs-direct equality for all library ROMs, then F2 measures device tail
latency. Raw counts, commands, ROM hashes and per-frame arrays:
`target/emulators/nes-rom-page-stats/results.json`; normal-run report:
`target/emulators/nes-rom-page-stats/smoke-results.json`.

For battery cartridges, `.sav` contains only declared PRG-NVRAM bytes.
Read exact expected size into resident PRG RAM before publishing the live
session; absent file means initialized bytes. Wrong size or I/O error aborts
session construction without replacing current game. Saving writes resident
bytes and clears dirty state only after durable completion. Do not create a
second 8 KiB save snapshot. Unsupported mixed volatile/NVRAM layouts return a
specific board error until mapper address semantics can preserve both windows.

## Frame cadence and existing strip pipeline

The display task owns fixed-rate frame deadlines and calls renderer update,
`prepare_draw`, then `draw_raw` once per strip. NES advances simulation only
while rendering the NES viewport. `prepare_draw` starts one emulator frame and
resets strip progress. Each strip draws its intersection with screen rows
48..272 by stepping visible scanlines only up to that intersection. Strips
outside the viewport do not advance the VM. The last visible strip finishes
the frame's remaining PPU blanking and audio callback once. A render stamp
forces exactly one fresh viewport on each scheduled frame; repeated strips,
dirty-region retries and menu/UI redraws cannot advance an extra frame.
The Host line callback borrows a raw strip-row pointer only during that
synchronous draw call; clear pointer and height before returning, including
error paths. It must never survive an await, strip return or next frame.

NES needs a frame deadline independent of the user's general UI loop rate:
60.099 Hz NTSC or 50.007 Hz PAL. `GamePlugin` now has optional preferred
millihertz rate, defaults absent, and generated dispatch exposes it only on
the gameplay page. `FrameCadence` accumulates fractional microseconds; host
tests verify exact 60-frame NTSC and 50-frame PAL sequences and reset on rate
change. Existing games retain configured rate. The NES may use bounded
catch-up only after measured brief scheduling delays.
Normal-playback dropped frames or repeated emulator frames fail smoothness
acceptance. Startup may prebuffer audio; normal gameplay may not shed audio to
hide missed deadlines.

## Audio and input

Reuse GB's one 2,048-word stereo ring and `GameBoyStream` mixer lifecycle, but
parameterize producer rate and input format for NES mono unsigned 8-bit
samples. The current APU writes 0..255 with digital silence at 0, so subtracting
128 would create full negative DC during silence. E4 must choose and test the
signed conversion/DC-blocking path, then write the mono result to both ring
channels. Implementation uses per-session Q16 DC rejection and a 44.1 kHz
voice with existing proportional ring-fill correction, limited to 1%, to
track effective source rate. Host tests cover silence/DC and at least ten
simulated minutes of real APU output at each native region cadence, with
rational 44.1 kHz DAC consumption. No samples drop or voice refill occurs after
prebuffer. Device frame cadence remains below native rate and causes underruns.
Audio underrun/overrun counters and late frame
counts feed device diagnostics; any normal-gameplay audio loss fails
acceptance.

Map radio directions to NES directions, A/B to NES A/B, center to Start,
back to Select. Existing system-menu chord remains available. Input is sampled
once per emulated frame.

## Verification and unresolved evidence

Before tile inlining, D3 counted 4.20–4.47 million instructions/frame and
estimated 21.38–22.77 ms/frame at 1.4 CPI / 275 MHz. After the accepted D5.1
change, counts are 4.15–4.42 million and estimates are 21.12–22.51 ms/frame.
NTSC budget is 16.64 ms; PAL budget is 19.997 ms. These estimates exclude
actual SD misses, display DMA, other tasks and panel scheduling, so they cannot
certify smooth play. Keep sound and all approved games enabled. Continue
measured D5 optimizations; if the host-side baseline remains above budget after
low-risk gains, finish integration and make device deadline counters the next
evidence source.

D6's baseline measured 39,418 bytes; the accepted tile-inline experiment
measures 39,814 bytes, within the 40,000-byte cap. `llvm-objdump` found no
core hot-code veneer into flash, but found one SRAM veneer to synthetic
`BenchHost::rom_read`, whose switch table also resides in flash. This harness
path is not evidence about the firmware cache host. E5 must inspect the real
firmware ELF and place production host callbacks and lookup data to avoid
unexpected XIP work, or measure and resolve each exception before claiming the
firmware placement gate.

Device-only evidence remains in Phase F: SD miss latency distribution,
panel/SPI overlap, concurrent task interference, stack margin under worst
mapper/audio path, measured frame deadline misses, audio ring health and
long-run no-stutter play. Host H1 must label these as unverified.
