<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# CLAUDE.md

Kameno: firmware for a touchscreen home screen (photo frame, games and
emulators, recipe helper, more) on ESP32-P4 HMI panels. Fork of Supren (RC
radio firmware for the RP2350).

Read before working:

- `PLAN.md`: decisions and open work for the pure-Rust firmware on the
  Waveshare ESP32-P4-WIFI6-Touch-LCD-7B (chip v3). Tick off its tasks as
  they finish; finished steps are in `docs/plan-done.md`. For unattended
  work, follow its "How to run this plan" section (loop, model tiers, when
  to stop and ask).
- `AGENTS.md`: repo conventions and constraints (MPL-2.0 headers, LF line
  endings, panic policy, no unused dependencies, no `libm`).
- `p4/README.md`: build, flash, updates, Wi-Fi.
- `docs/esp32p4-port-plan.md`: the ESP-IDF spike and its Phase 0 results.

Branches: `main` is Kameno work. `crowpanel-idf` is the frozen ESP-IDF build
for the Elecrow CrowPanel 7" (chip v1.3); don't change it. Remote `supren`
is the upstream Supren repo, fetch only.
