<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES PAL validation

B5a corrects header timing and PAL noise/DMC periods. iNES byte 9 bit 0
selects PAL; NES 2.0 byte 12 selects NTSC/PAL, dual defaults NTSC, Dendy rejects.
Loading NTSC after PAL resets timing. ROM database overrides apply before APU
initialization, preserving correct default DMC period after a region override.
Owned and legacy host loaders use the same region semantics.

PAL period facts come from [APU Noise](https://www.nesdev.org/wiki/APU_Noise)
and [APU DMC](https://www.nesdev.org/wiki/APU_DMC). Existing NTSC values remain
unchanged. New reduced regression is original MPL-2.0 test code; it does not
copy PAL test-ROM binaries with unresolved redistribution terms.

```text
PAL noise: 4 8 14 30 60 88 118 148 188 236 354 472 708 944 1890 3778
PAL DMC:   398 354 316 298 276 236 210 198 176 148 132 118 98 78 66 50
```

Independent literal tests check all DMC rates and noise shift-register states.
Noise expectations apply the hardware feedback rule to exact elapsed sample
intervals: 183 samples at NTSC CPU clock, 220 at PAL CPU clock. Expected shift
counts use rational CPU/sample/period division; selected cases do not cross a
fixed-point rounding boundary. Both rate selection and rendered state change
are exercised. Header cases include PAL, NTSC, dual, Dendy and context reuse.

Frozen C has 56 failures and 88 passing assertions. Corrected C passes all 143
assertions; frozen executes one extra unload assertion because it incorrectly
accepts Dendy. Normal and ASan/UBSan full C gates pass 17 fixtures, upstream
unit membership unchanged, and seven reduced correction regressions.
Evidence: `target/emulators/nes-run/b5a-{check,sanitize}.log` and
`target/emulators/nes-pal-probe/`.

LeakSanitizer is disabled by existing harness setting `ASAN_OPTIONS=detect_leaks=0`.
An initial standalone LSan attempt failed under ptrace; diagnostic retained in
`target/emulators/nes-pal-probe/lsan-abort.txt`. ASan/UBSan remain enabled;
no claim of LSan coverage. No sanitizer failure is treated as emulation success.

Owned-instance accounting test executes ten PAL frames of `JMP $8000` and
counts actual ROM reads, each instruction requiring three reads/three cycles.
Including initial/final CPU residual, it proves 332,475 CPU cycles, 2,400 visible
lines and 8,820 audio samples. Hardware budget is 10 × 312 × 341 ÷ (16/5).
Evidence: `target/emulators/nes-run/b5-pal-accounting.log`.

Current source retains scanline PPU and quarter-frame APU approximation.
PAL CPU clock is 1,662,607 Hz and frame budget 33,247.5 cycles, approximately
50.007 frames/s. Audio model emits 882 samples/frame using integer nominal
50 Hz divisor. Firmware pacing/resampling must account for that distinction.
These checks do not establish quarter-cycle APU accuracy or device audio quality.

`tools/emulators/nes/nes-pal.py` pins exact local Europe archives and ROM headers
for Super Mario Bros., Super Mario Bros. 3 and Mega Man 2. It runs scripted
3,600-frame smoke twice per candidate, compares repeatability and debug/release
traces/captures, and exports cropped 240×224 review PNGs. All three pass debug/release and repeat runs, with 864,000 visible lines and
3,175,200 samples per run. Corrected scripted C matches all 3,600 trace rows
for each title; profile hashes match. Evidence: `target/emulators/nes-pal/results.json`
and `target/emulators/nes-pal-probe/scripted/{summary,report}.json`.

Lead reviewed all nine debug captures; release/repeat captures match their
hashes. SMB1 shows title/demo scenes, SMB3 stays on player-select title, Mega
Man 2 shows title and intro scroll. Mega Man 2 has black transition at frame
1,200 and visible intro again at 3,600. No obvious tile/sprite corruption in
these captures. These paths are smoke coverage, not full-game compatibility.
