/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Emulator hot paths that run from internal RAM, as the ESP-IDF build's
   linker fragment placed them (p4/firmware/components/kameno_rust/linker.lf, branch crowpanel-idf).
   esp-hal includes this inside its `.rwtext` output section when
   ESP_HAL_CONFIG_USE_RWTEXT_LD_HOOK is set (.cargo/config.toml). */
*(.gb_ramfunc .gb_ramfunc.*)
*(.nes_ramfunc .nes_ramfunc.*)
*(.data.ramfunc .data.ramfunc.*)
/* The GBA block translator: run cold from PSRAM it took 2-3x as long, and
   a scene change translates hundreds of blocks in a few frames. */
*(.text.*kameno_gba3jit9translate*)
*(.text.*kameno_gba3jit2rv*)
/* The GBA interpreter, less its large per-opcode ARM families (ldr/str,
   data processing, ldm/stm: 280 KB of copies): the machine and bus, the
   Thumb instructions and the shared CPU paths, 56 KB. A scene change
   interprets 20k+ instructions of not-yet-translated ROM code in a frame;
   from PSRAM that cost up to three frames' time. */
*(.text.*kameno_gba7machine*)
*(.text.*kameno_gba8arm7tdmi3cpu*)
*(.text.*kameno_gba8arm7tdmi3alu*)
*(.text.*kameno_gba8arm7tdmi6memory*)
*(.text.*kameno_gba8arm7tdmi9exception*)
*(.text.*kameno_gba8arm7tdmi*exec_thumb*)
*(.text.*kameno_gba8arm7tdmi*branch_exchange*)
*(.text.*kameno_gba8arm7tdmi*exec_arm_b_bl*)
*(.text.*kameno_gba8arm7tdmi*exec_arm_mul*)
*(.text.*kameno_gba8arm7tdmi*exec_arm_swp*)
*(.text.*kameno_gba8arm7tdmi*exec_arm_transfer_to_status*)
/* What each line, sound sample and block change of a GBA game runs, 5 KB. */
*(.text.*kameno_gba5audio*5Audio6sample*)
*(.text.*kameno_gba3jit7runtime*7Runtime5block*)
*(.text.*kameno_gba5video*3Gpu7advance*)
*(.text.*kameno_gba5video*3Gpu*8write_16*)
