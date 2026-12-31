/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* With CODE_IN_PSRAM + 512 KB L2 cache, all emulator code runs directly from 250 MHz PSRAM
   cached by the 512 KB L2 cache. This script keeps PS1's `.iram1` assembly in PSRAM (so it
   does not land in `.rwtext.wifi`), reloads PS1's initialized C statics on each launch into
   `kameno_overlay_area`, and places PS1's zeroed `.bss` in PSRAM (cleared on each launch by
   `kameno_ps1::clear_statics`). */
MEMORY
{
  OVERLAY_PS1 : ORIGIN = 0x4FF80000, LENGTH = 256K
}
SECTIONS
{
  /* Emulator hot sections (`.iram1`, `.gb_ramfunc`, `.nes_ramfunc`) run from 250 MHz
     PSRAM cached by the 512 KB L2 cache. Aligned to 16 bytes so `.overlay.ps1` follows
     with zero gap (keeping one single mapped PSRAM segment for the bootloader). */
  .ps1.text : ALIGN(4)
  {
    *(.iram1.unai_poly_rows .iram1.unai_poly_gt)
    *(.gb_ramfunc .gb_ramfunc.* .nes_ramfunc .nes_ramfunc.*)
    . = ALIGN(16);
  } > ROM

  /* PS1 initialized C statics, copied to `kameno_overlay_area` at each game start. */
  .overlay.ps1 kameno_overlay_area : ALIGN(4)
  {
    *libkameno_ps1*:*(.data .data.* .sdata .sdata.*)
    . = ALIGN(64);
  } > OVERLAY_PS1 AT> ROM
}
INSERT AFTER .text;

SECTIONS
{
  /* PS1 zeroed C statics in PSRAM, right after `.bss.psram`. `heap.rs` starts the
     PSRAM allocator after `kameno_ps1_bss_end`. */
  .ps1.bss (NOLOAD) : ALIGN(16)
  {
    kameno_ps1_bss = .;
    *libkameno_ps1*:*(.sbss .sbss.* .bss .bss.* .ext_ram.bss.* COMMON)
    . = ALIGN(16);
    kameno_ps1_bss_end = .;
  } > PSRAM_BSS
}
INSERT AFTER .bss.psram;

kameno_overlay_ps1 = LOADADDR(.overlay.ps1);
kameno_overlay_ps1_end = LOADADDR(.overlay.ps1) + SIZEOF(.overlay.ps1);
ASSERT(SIZEOF(.overlay.ps1) <= 4K, "PS1 initialized statics exceed session::CODE");
