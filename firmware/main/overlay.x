/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* The hot code of the emulators, which runs from internal RAM. One game runs at a time, so all of it is
   linked for the same RAM (`CODE` in runtime/src/session.rs) and kept in flash; a game's code is copied
   when it starts. Only the emulators' own code may be here, as nothing else may call it. This script is
   the first one: its patterns come before those for `.text`. overlay-ld has the last step. */
MEMORY
{
  OVERLAY_GB : ORIGIN = 0x4FF40000, LENGTH = 512K
  OVERLAY_NES : ORIGIN = 0x4FF40000, LENGTH = 512K
  OVERLAY_GBA : ORIGIN = 0x4FF40000, LENGTH = 512K
  OVERLAY_SNES : ORIGIN = 0x4FF40000, LENGTH = 512K
  OVERLAY_SA1 : ORIGIN = 0x4FF40000, LENGTH = 512K
}
SECTIONS
{
  .overlay.gb kameno_overlay_area : ALIGN(4)
  {
    *(.gb_ramfunc .gb_ramfunc.*)
    . = ALIGN(4);
  } > OVERLAY_GB AT> ROM
  .overlay.nes kameno_overlay_area : ALIGN(4)
  {
    *(.nes_ramfunc .nes_ramfunc.*)
    . = ALIGN(4);
  } > OVERLAY_NES AT> ROM
  .overlay.gba kameno_overlay_area : ALIGN(4)
  {
    /* The GBA block translator: run cold from PSRAM it took 2-3x as long, and
       a scene change translates hundreds of blocks in a few frames. */
    *(.text.*kameno_gba3jit9translate*)
    *(.text.*kameno_gba3jit6own_rv*)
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
    . = ALIGN(4);
  } > OVERLAY_GBA AT> ROM
  .overlay.snes kameno_overlay_area : ALIGN(4)
  {
    /* All but the few hundred versions of rare instructions, what makes tiles, which are kept, and the SA-1 chip. */
    *(.text.*kameno_snes3ppu4draw*)
    *(.text.*kameno_snes3ppu5mode7*10draw_whole*)
    *(.text.*kameno_snes3ppu5strip*3add*)
    *(.text.*kameno_snes3ppu5strip*9add_movedKj2_*)
    *(.text.*kameno_snes3ppu5strip*4findKj2_*)
    *(.text.*kameno_snes3ppu7objects*)
    *(.text.*kameno_snes3ppu6window*)
    *(.text.*kameno_snes3ppu6colour*)
    *(.text.*kameno_snes3ppu5state*3Ppu4draw*)
    *(.text.*kameno_snes3ppu5state*3Ppu5write*)
    *(.text.*kameno_snes3ppu5state*11write_other*)
    *(.text.*kameno_snes3ppu5state*10begin_line*)
    *(.text.*kameno_snes3ppu5state*7advance*)
    *(.text.*kameno_snes3ppu5state*11write_block*)
    *(.text.*kameno_snes5sound4late*11catch_up_to*)
    *(.text.*kameno_snes5sound4late*6finish*)
    *(.text.*kameno_snes5sound4late*11before_read*)
    *(.text.*kameno_snes5sound*6run_to*)
    *(.text.*kameno_snes5sound*9run_ahead*)
    *(.text.*kameno_snes5sound7stretch*)
    *(.text.*kameno_snes5sound4wait*)
    *(.text.*kameno_snes3dsp*)
    /* The other instructions are only stepped now and then: most run in the stretch. */
    *(.text.*kameno_snes3cpu*3Cpu7stretchNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu7executeNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu10step_otherNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu9immediateNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu13direct_offsetNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu4loadNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu5storeNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu9last_idleNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu6branchNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu3jslNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3cpu*3Cpu3rtlNtNtB7_3bus3BusEB7_*)
    *(.text.*kameno_snes3bus4wait*5Waits*)
    *(.text.*kameno_snes3bus*3Bus3due*)
    *(.text.*kameno_snes3bus*9run_event*)
    *(.text.*kameno_snes3bus*3cpu3Bus*)
    *(.text.*kameno_snes3bus*9read_chip*)
    *(.text.*kameno_snes3bus*10write_chip*)
    *(.text.*kameno_snes3bus*12look_at_chip*)
    *(.text.*kameno_snes3bus*13read_register*)
    *(.text.*kameno_snes3bus*15fetch_elsewhere*)
    *(.text.*kameno_snes3bus*10load_other*)
    *(.text.*kameno_snes3bus*7write_b*)
    *(.text.*kameno_snes3bus*14write_register*)
    *(.text.*kameno_snes3bus*9pause_dma*)
    *(.text.*kameno_snes3bus4wait*8Recorder*16check_read_other*)
    *(.text.*kameno_snes3cpu*3Cpu4load*3bus4wait8Recorder*)
    *(.text.*kameno_snes3cpu*3Cpu6branch*3bus4wait8Recorder*)
    *(.text.*kameno_snes4chip*4Chip4read*)
    *(.text.*kameno_snes4chip*4Chip5write*)
    *(.text.*kameno_snes4chip*12is_still_now*)
    *(.text.*kameno_snes3bus*7dma_due*)
    *(.text.*kameno_snes3bus*8hdma_due*)
    *(.text.*kameno_snes3bus*14read_elsewhere*)
    *(.text.*kameno_snes3bus*15write_elsewhere*)
    *(.text.*kameno_snes3bus*13is_chip_ready*)
    *(.text.*kameno_snes3bus4wait*7stretch6Memory*)
    *(.text.*kameno_snes3bus*8find_irq*)
    *(.text.*kameno_snes3bus*11store_other*)
    *(.text.*kameno_snes3dma*10next_entry*)
    *(.text.*kameno_snes3dma*6read_a*)
    . = ALIGN(4);
  } > OVERLAY_SNES AT> ROM
  /* The second processor that some cartridges of the SNES have. It is behind the code of the console, where
     other games have video memory, so nothing may be here that they use too. */
  .overlay.sa1 kameno_overlay_area + 125K : ALIGN(4)
  {
    *(.text.*kameno_snes3sa1*)
    *(.text.*kameno_snes3cpu7stretch*3sa14chip*)
    *(.text.*kameno_snes3cpu*3Cpu7execute*3sa14chip4Side*)
    *(.text.*kameno_snes3cpu4scan6rounds*3sa14chip6Shared*)
    . = ALIGN(4);
  } > OVERLAY_SA1 AT> ROM
}
INSERT BEFORE .text;

kameno_overlay_gb = LOADADDR(.overlay.gb);
kameno_overlay_gb_end = LOADADDR(.overlay.gb) + SIZEOF(.overlay.gb);
kameno_overlay_nes = LOADADDR(.overlay.nes);
kameno_overlay_nes_end = LOADADDR(.overlay.nes) + SIZEOF(.overlay.nes);
kameno_overlay_gba = LOADADDR(.overlay.gba);
kameno_overlay_gba_end = LOADADDR(.overlay.gba) + SIZEOF(.overlay.gba);
kameno_overlay_snes = LOADADDR(.overlay.snes);
kameno_overlay_snes_end = LOADADDR(.overlay.snes) + SIZEOF(.overlay.snes);
kameno_overlay_sa1 = LOADADDR(.overlay.sa1);
kameno_overlay_sa1_end = LOADADDR(.overlay.sa1) + SIZEOF(.overlay.sa1);
ASSERT(SIZEOF(.overlay.gb) <= 191K && SIZEOF(.overlay.nes) <= 191K && SIZEOF(.overlay.gba) <= 191K && SIZEOF(.overlay.snes) <= 125K && SIZEOF(.overlay.sa1) <= 66K, "An overlay is larger than session.rs has room for");
