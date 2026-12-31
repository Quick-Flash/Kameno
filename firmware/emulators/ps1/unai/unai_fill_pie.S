/* Copyright (C) 2026 Midworld Kim
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

/* void unai_poly_fill_esp_pie(uint16_t *dst, uint32_t count, uint32_t color)
   Fills `count` 16-bit pixels at `dst` with `color` using 128-bit PIE vector
   stores (8 pixels per store, 32 pixels per unrolled loop iteration).
   Clobbers q0, t0, t1. Does not touch CFG or SAR. */

	.section .iram1.unai_fill_pie, "ax", @progbits
	.balign 4
	.global unai_poly_fill_esp_pie
	.type unai_poly_fill_esp_pie, @function
unai_poly_fill_esp_pie:
	/* Broadcast 16-bit color in a2 to all 8 lanes of q0 (no stack needed). */
	zext.h	a2, a2
	slli	a3, a2, 16
	or	a3, a3, a2
	esp.movi.32.q	q0, a3, 0
	esp.movi.32.q	q0, a3, 1
	esp.movi.32.q	q0, a3, 2
	esp.movi.32.q	q0, a3, 3

	/* Align dst (a0) to 16 bytes. */
	andi	t0, a0, 15
	beqz	t0, 2f
	li	t1, 16
	sub	t0, t1, t0
	srli	t0, t0, 1		/* halfwords needed to reach 16B alignment */
	bltu	a1, t0, 4f
	sub	a1, a1, t0
1:	sh	a2, 0(a0)
	addi	a0, a0, 2
	addi	t0, t0, -1
	bnez	t0, 1b

	/* 32 pixels (64 bytes) per iteration. */
2:	li	t0, 32
	bltu	a1, t0, 3f
20:	esp.vst.128.ip	q0, a0, 16
	esp.vst.128.ip	q0, a0, 16
	esp.vst.128.ip	q0, a0, 16
	esp.vst.128.ip	q0, a0, 16
	addi	a1, a1, -32
	bgeu	a1, t0, 20b

	/* 8 pixels (16 bytes) per iteration. */
3:	li	t0, 8
	bltu	a1, t0, 4f
30:	esp.vst.128.ip	q0, a0, 16
	addi	a1, a1, -8
	bgeu	a1, t0, 30b

	/* Remaining 0..7 pixels. */
4:	beqz	a1, 5f
40:	sh	a2, 0(a0)
	addi	a0, a0, 2
	addi	a1, a1, -1
	bnez	a1, 40b
5:	ret
	.size unai_poly_fill_esp_pie, . - unai_poly_fill_esp_pie
