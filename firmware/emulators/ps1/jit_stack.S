/* SPDX-License-Identifier: GPL-3.0-or-later */

/* The recompiler's generated code runs with `sp` under psxRegs, and interrupts
   then take their stack there. After midworld/pcsx-esp32 (main/cpu0_stack.S):
   room for interrupts, the 64 bytes of generated code's slots, psxRegs (in its
   last 16 bytes two words that generated code also reaches from sp), and the
   registers kept for a resume. Those last must be above sp: an interrupt's
   handler runs on this stack and writes over whatever is below it. */

#define ROOM 16384
#define SLOTS 64
#define REGS 896
#define KNOWN_AT 880
#define RESUME 64

	.section .bss.ps1_jit_stack, "aw", @nobits
	.balign 16
	.global kameno_ps1_jit_room
kameno_ps1_jit_room:
	.skip ROOM + SLOTS
	.global psxRegs
	.type psxRegs, @object
	.size psxRegs, KNOWN_AT
psxRegs:
	.skip KNOWN_AT
	.global rv32rec_gte_known
	.type rv32rec_gte_known, @object
	.size rv32rec_gte_known, 4
rv32rec_gte_known:
	.skip 4
	.global rv32rec_gte_unr
	.type rv32rec_gte_unr, @object
	.size rv32rec_gte_unr, 4
rv32rec_gte_unr:
	.skip REGS - KNOWN_AT - 4
	.skip RESUME
