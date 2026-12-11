/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Emulator hot paths that run from internal RAM, as the ESP-IDF build's
   linker fragment placed them (p4/firmware/components/supren_rust/linker.lf).
   esp-hal includes this inside its `.rwtext` output section when
   ESP_HAL_CONFIG_USE_RWTEXT_LD_HOOK is set (.cargo/config.toml). */
*(.gb_ramfunc .gb_ramfunc.*)
*(.nes_ramfunc .nes_ramfunc.*)
*(.data.ramfunc .data.ramfunc.*)
/* The GBA block translator: run cold from PSRAM it took 2-3x as long, and
   a scene change translates hundreds of blocks in a few frames. */
*(.text.*supren_gba3jit9translate*)
*(.text.*supren_gba3jit2rv*)
