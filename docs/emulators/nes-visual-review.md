<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# B4 commercial smoke and visual review

2026-10-25: 15/15 selected NTSC library titles complete 3,600 frames in debug
and release, no timeout or process failure. Each has a nonblank capture by
frame 1,200. Exact full traces and all three raw capture hashes agree between
profiles. Reports include archive/ROM/candidate hashes and input schedule:
`target/emulators/nes-smoke/{debug,release}-all.json`.

Lead inspected cropped PNGs at frames 300/1200/3600 for every title. No obvious
garbled tiles or sprite corruption found. Table records observed scenes, not
proof of full game completion or accurate hardware timing.

| Title | Observed scenes |
| --- | --- |
| Super Mario Bros. | Title and world 1-1 playfield |
| Super Mario Bros. 3 | Animated title/menu |
| Zelda | File selection; naming/new-game route not covered |
| Mega Man 2 | Title/difficulty menu and story scroll |
| Mega Man 3 | Initial black transition, then title/menu |
| Kirby's Adventure | Title and Vegetable Valley entrance/playfield |
| Castlevania | Opening gate, outside and inside stage 1; HUD visible |
| Metroid | Start/continue menu; intermittent cropped black capture |
| Punch-Out!! | Title and boxing playfield; host mapper 9 works |
| Tetris | Copyright, title and populated gameplay field |
| Dr. Mario | Title and populated bottle/gameplay HUD |
| DuckTales | Amazon playfield/HUD, later title |
| Contra | Title and jungle/interior playfields |
| Ninja Gaiden | Title, logo transition and cutscene |
| Final Fantasy | Party creation, naming and overworld |

Metroid follow-up at 3500/3590/3600/3610/3660/4200 shows menu before and after
black cropped captures; frame 4200 recovers menu. Evidence under
`target/emulators/nes-smoke/metroid-followup/`. This rules out permanent blank
output in that interval, not every possible timing/scrolling defect.

Fixed eight-pixel side crop clips some edge HUD lettering (visible in
Castlevania); this follows approved crop, not newly introduced renderer change.
User panel review remains Phase F. Captures are regression evidence under
`target/`, not committed goldens or redistributed commercial assets.

Input script holds Start for six frames starting at 120, A for six frames every
120 frames, and Right during alternate 600-frame blocks. Some games remain in
menus or enter attract mode. This is smoke coverage only: active-play routes,
audio listening, frame pacing and ten-minute device tests remain Phase F.
PAL variants have separate B5 acceptance work.

Runner adds raw frame dumps and scripted input without changing default trace
behavior. Python uses standard-library PNG encoding; no dependencies added.
Targeted controls confirm unreadable input and capture-write failures exit 2.
Script rejects stale missing captures and wrong trace frame sequences. Default
runner paths still pass 17/17 corrected replay in both profiles after B2b.
