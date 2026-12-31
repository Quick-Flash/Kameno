/* Copyright (C) 2026 Midworld Kim
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

/* BGR555 to RGB565 with ESP PIE (RISC-V XespV), eight pixels per 128-bit
   register.
   ESP.VSLD.16 saturates left shifts, so red is masked and shifted in
   32-bit lanes by SAR instead. CFG is per core and not saved per task: the
   rounding mode is cleared (FLOOR) for the right shift, and the
   configuration read at entry is written back from a4. */

/* CFG bits 7:4: vxrm, the rounding mode of instructions with rm = DYNAMIC */
#define CFG_VXRM	0xf0

	.section .rodata.bgr555_to_rgb565_esp_pie, "a"
	.balign 16
consts:
	.rept 8
	.hword -10		/* ESP.VSLD.16 shift right 10 */
	.endr
	.rept 8
	.hword 0x001f
	.endr
	.rept 8
	.hword 0x03e0
	.endr

/* void bgr555_to_rgb565_esp_pie(void *dst, const void *src, int pixels)
   dst and src are 16-byte aligned; pixels is a positive multiple of 8. */
	.text
	.balign 4
	.global bgr555_to_rgb565_esp_pie
	.type bgr555_to_rgb565_esp_pie, @function
bgr555_to_rgb565_esp_pie:
	esp.movx.r.cfg	a4
	andi	a5, a4, ~CFG_VXRM
	esp.movx.w.cfg	a5
	la	a3, consts
	esp.vld.128.ip	q5, a3, 16
	esp.vld.128.ip	q6, a3, 16
	esp.vld.128.ip	q7, a3, 16
	li	a3, 11
	esp.movx.w.sar	a3
1:
	esp.vld.128.ip	q0, a1, 16
	esp.andq	q1, q0, q6
	esp.vsld.16	q2, q0, q5
	esp.vsl.32	q1, q1
	esp.andq	q0, q0, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q0, q0, q0
	esp.orq	q1, q1, q2
	esp.orq	q0, q0, q1
	addi	a2, a2, -8
	esp.vst.128.ip	q0, a0, 16
	bnez	a2, 1b
	esp.movx.w.cfg	a4
	ret
	.size bgr555_to_rgb565_esp_pie, . - bgr555_to_rgb565_esp_pie

/* void bgr555_to_rgb565_esp_pie_u(void *dst, const void *src, int pixels)
   dst is 16-byte aligned; src is 2-byte aligned; pixels is a positive multiple of 8. */
	.balign 4
	.global bgr555_to_rgb565_esp_pie_u
	.type bgr555_to_rgb565_esp_pie_u, @function
bgr555_to_rgb565_esp_pie_u:
	esp.movx.r.cfg	a4
	andi	a5, a4, ~CFG_VXRM
	esp.movx.w.cfg	a5
	la	a3, consts
	esp.vld.128.ip	q5, a3, 16
	esp.vld.128.ip	q6, a3, 16
	esp.vld.128.ip	q7, a3, 16
	andi	t3, a1, 15
	andi	a1, a1, -16
	esp.vld.128.ip	q4, a1, 16
	li	a3, 11
1:
	esp.movx.w.sar.bytes	t3
	esp.vld.128.ip	q1, a1, 16
	esp.src.q.qup	q0, q4, q1
	esp.movx.w.sar	a3
	esp.andq	q1, q0, q6
	esp.vsld.16	q2, q0, q5
	esp.vsl.32	q1, q1
	esp.andq	q0, q0, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q0, q0, q0
	esp.orq	q1, q1, q2
	esp.orq	q0, q0, q1
	addi	a2, a2, -8
	esp.vst.128.ip	q0, a0, 16
	bnez	a2, 1b
	esp.movx.w.cfg	a4
	ret
	.size bgr555_to_rgb565_esp_pie_u, . - bgr555_to_rgb565_esp_pie_u

/* Even pixels from a 480i field. Two source vectors per output vector. */
	.balign 4
	.global kameno_field_rgb565
	.type kameno_field_rgb565, @function
kameno_field_rgb565:
	esp.movx.r.cfg	a4
	andi	a5, a4, ~CFG_VXRM
	esp.movx.w.cfg	a5
	la	a3, consts
	esp.vld.128.ip	q5, a3, 16
	esp.vld.128.ip	q6, a3, 16
	esp.vld.128.ip	q7, a3, 16
	li	a3, 11
	esp.movx.w.sar	a3
1:
	esp.vld.128.ip	q0, a1, 16
	esp.vld.128.ip	q3, a1, 16
	esp.vunzip.16	q0, q3
	esp.andq	q1, q0, q6
	esp.vsld.16	q2, q0, q5
	esp.vsl.32	q1, q1
	esp.andq	q0, q0, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q0, q0, q0
	esp.orq	q1, q1, q2
	esp.orq	q0, q0, q1
	addi	a2, a2, -8
	esp.vst.128.ip	q0, a0, 16
	bnez	a2, 1b
	esp.movx.w.cfg	a4
	ret
	.size kameno_field_rgb565, . - kameno_field_rgb565

/* Even pixels from a 480i field with 16-byte aligned dst and 2-byte aligned src. */
	.balign 4
	.global kameno_field_rgb565_u
	.type kameno_field_rgb565_u, @function
kameno_field_rgb565_u:
	esp.movx.r.cfg	a4
	andi	a5, a4, ~CFG_VXRM
	esp.movx.w.cfg	a5
	la	a3, consts
	esp.vld.128.ip	q5, a3, 16
	esp.vld.128.ip	q6, a3, 16
	esp.vld.128.ip	q7, a3, 16
	andi	t3, a1, 15
	andi	a1, a1, -16
	esp.vld.128.ip	q4, a1, 16
	li	a3, 11
1:
	esp.movx.w.sar.bytes	t3
	esp.vld.128.ip	q1, a1, 16
	esp.src.q.qup	q0, q4, q1
	esp.vld.128.ip	q2, a1, 16
	esp.src.q.qup	q3, q4, q2
	esp.movx.w.sar	a3
	esp.vunzip.16	q0, q3
	esp.andq	q1, q0, q6
	esp.vsld.16	q2, q0, q5
	esp.vsl.32	q1, q1
	esp.andq	q0, q0, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q0, q0, q0
	esp.orq	q1, q1, q2
	esp.orq	q0, q0, q1
	addi	a2, a2, -8
	esp.vst.128.ip	q0, a0, 16
	bnez	a2, 1b
	esp.movx.w.cfg	a4
	ret
	.size kameno_field_rgb565_u, . - kameno_field_rgb565_u

/* void bgr555_to_rgb565_rect_esp_pie(void *dst, const void *src,
     int width, int height, int dst_stride_bytes, int src_stride_bytes)
   16-byte aligned dst/src and strides; width > 0 multiple of 8; height > 0.
   Unrolled 16 pixels/iteration with software-pipelined loads. */
	.balign 4
	.global bgr555_to_rgb565_rect_esp_pie
	.type bgr555_to_rgb565_rect_esp_pie, @function
bgr555_to_rgb565_rect_esp_pie:
	esp.movx.r.cfg	t6
	andi	t5, t6, ~CFG_VXRM
	esp.movx.w.cfg	t5
	la	t3, consts
	esp.vld.128.ip	q5, t3, 16
	esp.vld.128.ip	q6, t3, 16
	esp.vld.128.ip	q7, t3, 16
	li	t5, 11
	esp.movx.w.sar	t5
.Lrect_row:
	mv	t3, a0
	mv	t4, a1
	mv	t5, a2
	addi	t5, t5, -16
	bltz	t5, .Lrect_tail
.Lrect_16:
	esp.vld.128.ip	q0, t4, 16
	esp.vld.128.ip	q3, t4, 16
	esp.andq	q1, q0, q6
	esp.vsld.16	q2, q0, q5
	esp.vsl.32	q1, q1
	esp.andq	q0, q0, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q0, q0, q0
	esp.orq		q1, q1, q2
	esp.orq		q0, q0, q1
	esp.vst.128.ip	q0, t3, 16
	esp.andq	q1, q3, q6
	esp.vsld.16	q2, q3, q5
	esp.vsl.32	q1, q1
	esp.andq	q3, q3, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q3, q3, q3
	esp.orq		q1, q1, q2
	esp.orq		q3, q3, q1
	addi	t5, t5, -16
	esp.vst.128.ip	q3, t3, 16
	bgez	t5, .Lrect_16
.Lrect_tail:
	andi	t5, a2, 8
	beqz	t5, .Lrect_next
	esp.vld.128.ip	q0, t4, 16
	esp.andq	q1, q0, q6
	esp.vsld.16	q2, q0, q5
	esp.vsl.32	q1, q1
	esp.andq	q0, q0, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q0, q0, q0
	esp.orq		q1, q1, q2
	esp.orq		q0, q0, q1
	esp.vst.128.ip	q0, t3, 16
.Lrect_next:
	add	a0, a0, a4
	add	a1, a1, a5
	addi	a3, a3, -1
	bnez	a3, .Lrect_row
	esp.movx.w.cfg	t6
	ret
	.size bgr555_to_rgb565_rect_esp_pie, . - bgr555_to_rgb565_rect_esp_pie

/* void kameno_field_rgb565_rect(void *dst, const void *src,
     int width, int height, int dst_stride_bytes, int src_stride_bytes)
   Even pixels from a 480i field across `height` rows in one call.
   16-byte aligned dst/src and strides; width > 0 multiple of 8; height > 0. */
	.balign 4
	.global kameno_field_rgb565_rect
	.type kameno_field_rgb565_rect, @function
kameno_field_rgb565_rect:
	esp.movx.r.cfg	t6
	andi	t5, t6, ~CFG_VXRM
	esp.movx.w.cfg	t5
	la	t3, consts
	esp.vld.128.ip	q5, t3, 16
	esp.vld.128.ip	q6, t3, 16
	esp.vld.128.ip	q7, t3, 16
	li	t5, 11
	esp.movx.w.sar	t5
.Lfrect_row:
	mv	t3, a0
	mv	t4, a1
	mv	t5, a2
	addi	t5, t5, -16
	bltz	t5, .Lfrect_tail
.Lfrect_16:
	esp.vld.128.ip	q0, t4, 16
	esp.vld.128.ip	q3, t4, 16
	esp.vld.128.ip	q4, t4, 16
	esp.vunzip.16	q0, q3
	esp.vld.128.ip	q3, t4, 16
	esp.andq	q1, q0, q6
	esp.vsld.16	q2, q0, q5
	esp.vsl.32	q1, q1
	esp.andq	q0, q0, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q0, q0, q0
	esp.orq		q1, q1, q2
	esp.orq		q0, q0, q1
	esp.vst.128.ip	q0, t3, 16
	esp.vunzip.16	q4, q3
	esp.andq	q1, q4, q6
	esp.vsld.16	q2, q4, q5
	esp.vsl.32	q1, q1
	esp.andq	q4, q4, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q4, q4, q4
	esp.orq		q1, q1, q2
	esp.orq		q4, q4, q1
	addi	t5, t5, -16
	esp.vst.128.ip	q4, t3, 16
	bgez	t5, .Lfrect_16
.Lfrect_tail:
	andi	t5, a2, 8
	beqz	t5, .Lfrect_next
	esp.vld.128.ip	q0, t4, 16
	esp.vld.128.ip	q3, t4, 16
	esp.vunzip.16	q0, q3
	esp.andq	q1, q0, q6
	esp.vsld.16	q2, q0, q5
	esp.vsl.32	q1, q1
	esp.andq	q0, q0, q7
	esp.andq	q2, q2, q6
	esp.vadd.u16	q0, q0, q0
	esp.orq		q1, q1, q2
	esp.orq		q0, q0, q1
	esp.vst.128.ip	q0, t3, 16
.Lfrect_next:
	add	a0, a0, a4
	add	a1, a1, a5
	addi	a3, a3, -1
	bnez	a3, .Lfrect_row
	esp.movx.w.cfg	t6
	ret
	.size kameno_field_rgb565_rect, . - kameno_field_rgb565_rect
