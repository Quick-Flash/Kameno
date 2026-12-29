<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# kameno-ps1

GPL, unlike the rest of Kameno: `core/` is part of
[PCSX ReARMed](https://github.com/notaz/pcsx_rearmed) (GPL-2.0-or-later, see
`core/COPYING` and `core/AUTHORS`), taken from
[midworld/pcsx-esp32](https://github.com/midworld/pcsx-esp32) at `dd84609`
with its changes (GPL-3.0-or-later). The host (`src/`, `glue.c`) is
GPL-3.0-or-later too. Only built with the `ps1` feature. Needs clang and
llvm-ar; the frame build also needs Espressif's `riscv32-esp-elf-gcc` for the
vector assembly, at `~/.espressif/tools/riscv32-esp-elf/` or named by
`KAMENO_RISCV_ESP_GCC`. `rv32rec/`, `unai/`, `cspace/`, `vram/` and
`pie/pie_cfg.h` are upstream's; its changed files say `Kameno:` where they
differ. Plan: [docs/emulators/ps1.md](../../../docs/emulators/ps1.md).
