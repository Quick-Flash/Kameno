<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Rust emulator port plan: consolidated

This discussion checkpoint has been merged into the existing work documents.
Do not execute the original speculative Peanut-GB/InfoNES plan or restart import.

- [Authoritative work plan](emulator-port-plan.md): scope, source choices,
  persistence requirements, RGB444 record, and baseline/correction policy.
- [Host workflow and Luna prompt](emulators/README.md): reproducible commands,
  frozen inputs, toolchain, and current starting instructions.
- [GB/GBC work cards](emulators/gb.md): G1 complete; G2 incomplete;
  **G2f STOP transition/wake is the next task**; G2a/G2b/G2c/G2d and the
  instruction-test performance correction are complete. Mooneye passes 25/25;
  original C matches all frozen cases, and Rust matches the explicit corrected
  reference in both profiles. G2e finds four inherited STOP failures; those and
  broader coverage/API/persistence remain open.
- [NES work cards](emulators/nes.md): source-defect diagnosis precedes import.

Selected sources are Walnut-CGB with minigb_apu and provisional PeakRacing/nes.
GB's standalone Rust library and native packed RGB444 renderer already exist.
Current GB corrections improve independent tests but leave frozen-trace
mismatches; follow the authoritative correction policy instead of weakening
fixtures or reverting verified corrections merely to match the old C baseline.

Only the bounded host work cards are ready for Luna. Firmware integration, ownership cleanup,
persistence implementation and additional emulator features remain later work.
