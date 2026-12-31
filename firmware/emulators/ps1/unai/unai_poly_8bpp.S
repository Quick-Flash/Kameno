/* SPDX-License-Identifier: GPL-3.0-or-later */

/* Fast RV32 (Zba + Zbb) opaque 8bpp polygon-half row drawer with 2-pixel
   horizontal sampling for ESP32-P4. Saves/restores callee-saved registers
   once per polygon half (not per scanline). */

#define R_BASE		0
#define R_N		4
#define R_X3		8
#define R_X4		12
#define R_U3		16
#define R_V3		20
#define R_DX3		24
#define R_DX4		28
#define R_DU3		32
#define R_DV3		36
#define R_XMIN		40
#define R_XMAX		44
#define R_DU		48
#define R_DV		52
#define R_TBA		56
#define R_TABLE		60
#define R_UMASK		64
#define R_VMASK		68
#define R_STEP_BYTES	72
#define R_LT		76
#define R_CBA		80

/* Stack frame: ra, s0-s11 (52B) + row state (64B) */
#define F_SIZE		128
#define F_BASE		56
#define F_N		60
#define F_X3		64
#define F_X4		68
#define F_U3		72
#define F_V3		76
#define F_CMD		80
#define F_DREW		84
#define F_TROW		88
#define F_T3		92
#define F_T4		96

	.text
	.balign 4
	.global unai_poly_8bpp_rows_rv
	.type unai_poly_8bpp_rows_rv, @function
unai_poly_8bpp_rows_rv:
	addi	sp, sp, -F_SIZE
	sw	ra, 0(sp)
	sw	s0, 4(sp)
	sw	s1, 8(sp)
	sw	s2, 12(sp)
	sw	s3, 16(sp)
	sw	s4, 20(sp)
	sw	s5, 24(sp)
	sw	s6, 28(sp)
	sw	s7, 32(sp)
	sw	s8, 36(sp)
	sw	s9, 40(sp)
	sw	s10, 44(sp)
	sw	s11, 48(sp)

	sw	a0, F_CMD(sp)
	sw	zero, F_DREW(sp)

	/* Load row state into frame */
	lw	t0, R_BASE(a0)
	lw	t1, R_N(a0)
	lw	t2, R_X3(a0)
	lw	t3, R_X4(a0)
	lw	t4, R_U3(a0)
	lw	t5, R_V3(a0)
	addi	t4, t4, 512
	addi	t5, t5, 512
	slli	t5, t5, 1		/* v3 pre-shifted << 1 */
	sw	t0, F_BASE(sp)
	sw	t1, F_N(sp)
	sw	t2, F_X3(sp)
	sw	t3, F_X4(sp)
	sw	t4, F_U3(sp)
	sw	t5, F_V3(sp)

	/* Constant registers across all rows of this half */
	lw	s2, R_TBA(a0)
	lw	s3, R_TABLE(a0)
	lw	s6, R_DU(a0)
	lw	s7, R_DV(a0)
	slli	s6, s6, 1		/* u_inc2 = du * 2 */
	slli	s7, s7, 2		/* v_inc2 = (dv * 2) * 2 (v is << 1) */
	lw	s8, R_UMASK(a0)
	lw	s9, R_VMASK(a0)
	lw	s10, R_LT(a0)
	lw	s11, R_CBA(a0)

.Lrow:
	lw	a7, F_CMD(sp)
	lw	t2, F_X3(sp)		/* x3 */
	lw	t3, F_X4(sp)		/* x4 */
	addi	a1, t2, 1023
	srai	a1, a1, 10		/* xa */
	addi	a2, t3, 1023
	srai	a2, a2, 10		/* xb */
	lw	a3, R_XMIN(a7)
	lw	a4, R_XMAX(a7)
	min	a2, a2, a4		/* xb = min(xb, xmax) */
	max	a5, a1, a3		/* xa_clip = max(xa, xmin) */
	bge	a5, a2, .Lrow_next	/* empty span */

	li	t0, 1
	sw	t0, F_DREW(sp)

	/* Compute initial u, v for xa_clip (v3 already << 1, +512 applied) */
	lw	s4, F_U3(sp)		/* u */
	lw	s5, F_V3(sp)		/* v (<< 1) */
	lw	a6, R_DU(a7)
	lw	t4, R_DV(a7)
	slli	t4, t4, 1		/* dv_s = dv * 2 */
	sub	t0, a5, a1		/* clip = xa_clip - xa (>= 0) */
	beqz	t0, 2f
	mul	t1, a6, t0
	add	s4, s4, t1
	mul	t1, t4, t0
	add	s5, s5, t1
2:

	/* dst = base + xa_clip * 2; count = xb - xa_clip */
	lw	s0, F_BASE(sp)
	sh1add	s0, a5, s0
	sub	s1, a2, a5

	/* Align dst to 4 bytes if odd */
	andi	t0, s0, 2
	beqz	t0, .Laligned
	and	t0, s5, s9
	srli	t1, t0, 5
	add	t0, t0, t1
	srli	t1, s4, 10
	and	t1, t1, s8
	add	t0, t0, s2
	add	t0, t0, t1
	lbu	t0, 0(t0)
	add	s4, s4, a6
	add	s5, s5, t4
	sh2add	t1, t0, s3
	lw	t2, 0(t1)
	zext.h	t1, t2
	beqz	t1, .Llead_cold
	sh	t2, 0(s0)
.Llead_next:
	addi	s0, s0, 2
	addi	s1, s1, -1
	beqz	s1, .Lrow_next
	j	.Laligned

.Llead_cold:
	bnez	t2, .Llead_spec
	mv	a0, s10
	mv	a1, s11
	mv	a2, t0
	call	lit8_clut_fill_c
	mv	t2, a0
	zext.h	t1, t2
	bnez	t1, .Llead_store
.Llead_spec:
	lui	t1, 0x40000
	beq	t2, t1, .Llead_next
	sh	zero, 0(s0)
	j	.Llead_next
.Llead_store:
	sh	t2, 0(s0)
	j	.Llead_next

.Laligned:
	beqz	s7, .Lfixed_prep
	addi	s1, s1, -4
	bltz	s1, .Lpair2

.Lloop4:
	/* Pair 0 texture load */
	and	t0, s5, s9
	srli	t1, t0, 5
	add	t0, t0, t1
	srli	t1, s4, 10
	and	t1, t1, s8
	add	t0, t0, s2
	add	t0, t0, t1
	lbu	t0, 0(t0)
	add	s4, s4, s6
	add	s5, s5, s7
	/* Pair 1 texture load (in lbu 0 shadow) */
	and	t3, s5, s9
	srli	t1, t3, 5
	add	t3, t3, t1
	srli	t1, s4, 10
	and	t1, t1, s8
	add	t3, t3, s2
	add	t3, t3, t1
	lbu	t3, 0(t3)
	add	s4, s4, s6
	add	s5, s5, s7
	/* Lookups (interleaved) */
	sh2add	t1, t0, s3
	lw	t2, 0(t1)
	sh2add	t1, t3, s3
	lw	t4, 0(t1)
	addi	s0, s0, 8
	addi	s1, s1, -4
	zext.h	t1, t2
	beqz	t1, .Lcold4_0
	sw	t2, -8(s0)
.Lloop4_p1:
	zext.h	t1, t4
	beqz	t1, .Lcold4_1
	sw	t4, -4(s0)
.Lloop4_next:
	bgez	s1, .Lloop4
	j	.Lpair2

.Lcold4_0:
	bnez	t2, .Lspec4_0
	sw	t3, F_T3(sp)
	sw	t4, F_T4(sp)
	mv	a0, s10
	mv	a1, s11
	mv	a2, t0
	call	lit8_clut_fill_c
	mv	t2, a0
	lw	t3, F_T3(sp)
	lw	t4, F_T4(sp)
	/* Reload pair 1 in case pair 0 and pair 1 shared the same unfilled idx */
	sh2add	t1, t3, s3
	lw	t4, 0(t1)
	zext.h	t1, t2
	bnez	t1, .Lst4_0
.Lspec4_0:
	lui	t1, 0x40000
	beq	t2, t1, .Lloop4_p1
	sw	zero, -8(s0)
	j	.Lloop4_p1
.Lst4_0:
	sw	t2, -8(s0)
	j	.Lloop4_p1

.Lcold4_1:
	bnez	t4, .Lspec4_1
	mv	a0, s10
	mv	a1, s11
	mv	a2, t3
	call	lit8_clut_fill_c
	mv	t4, a0
	zext.h	t1, t4
	bnez	t1, .Lst4_1
.Lspec4_1:
	lui	t1, 0x40000
	beq	t4, t1, .Lloop4_next
	sw	zero, -4(s0)
	j	.Lloop4_next
.Lst4_1:
	sw	t4, -4(s0)
	j	.Lloop4_next

.Lpair2:
	andi	t0, s1, 2
	beqz	t0, .Ltail
	and	t0, s5, s9
	srli	t1, t0, 5
	add	t0, t0, t1
	srli	t1, s4, 10
	and	t1, t1, s8
	add	t0, t0, s2
	add	t0, t0, t1
	lbu	t0, 0(t0)
	add	s4, s4, s6
	add	s5, s5, s7
	sh2add	t1, t0, s3
	lw	t2, 0(t1)
	zext.h	t1, t2
	beqz	t1, .Lcold2
	sw	t2, 0(s0)
.Lnext2:
	addi	s0, s0, 4
	j	.Ltail

.Lcold2:
	bnez	t2, .Lspec2
	mv	a0, s10
	mv	a1, s11
	mv	a2, t0
	call	lit8_clut_fill_c
	mv	t2, a0
	zext.h	t1, t2
	bnez	t1, .Lst2
.Lspec2:
	lui	t1, 0x40000
	beq	t2, t1, .Lnext2
	sw	zero, 0(s0)
	j	.Lnext2
.Lst2:
	sw	t2, 0(s0)
	j	.Lnext2

.Lfixed_prep:
	and	t0, s5, s9
	srli	t1, t0, 5
	add	t0, t0, t1
	add	a5, s2, t0		/* trow = tba + texel_row(v & vmask) */
	sw	a5, F_TROW(sp)
	addi	s1, s1, -4
	bltz	s1, .Lfpair2

.Lfloop4:
	srli	t1, s4, 10
	and	t1, t1, s8
	add	t0, a5, t1
	lbu	t0, 0(t0)
	add	s4, s4, s6
	srli	t1, s4, 10
	and	t1, t1, s8
	add	t3, a5, t1
	lbu	t3, 0(t3)
	add	s4, s4, s6
	sh2add	t1, t0, s3
	lw	t2, 0(t1)
	sh2add	t1, t3, s3
	lw	t4, 0(t1)
	addi	s0, s0, 8
	addi	s1, s1, -4
	zext.h	t1, t2
	beqz	t1, .Lfcold4_0
	sw	t2, -8(s0)
.Lfloop4_p1:
	zext.h	t1, t4
	beqz	t1, .Lfcold4_1
	sw	t4, -4(s0)
.Lfloop4_next:
	bgez	s1, .Lfloop4
	j	.Lfpair2

.Lfcold4_0:
	bnez	t2, .Lfspec4_0
	sw	t3, F_T3(sp)
	mv	a0, s10
	mv	a1, s11
	mv	a2, t0
	call	lit8_clut_fill_c
	mv	t2, a0
	lw	a5, F_TROW(sp)
	lw	t3, F_T3(sp)
	sh2add	t1, t3, s3
	lw	t4, 0(t1)
	zext.h	t1, t2
	bnez	t1, .Lfst4_0
.Lfspec4_0:
	lui	t1, 0x40000
	beq	t2, t1, .Lfloop4_p1
	sw	zero, -8(s0)
	j	.Lfloop4_p1
.Lfst4_0:
	sw	t2, -8(s0)
	j	.Lfloop4_p1

.Lfcold4_1:
	bnez	t4, .Lfspec4_1
	mv	a0, s10
	mv	a1, s11
	mv	a2, t3
	call	lit8_clut_fill_c
	mv	t4, a0
	lw	a5, F_TROW(sp)
	zext.h	t1, t4
	bnez	t1, .Lfst4_1
.Lfspec4_1:
	lui	t1, 0x40000
	beq	t4, t1, .Lfloop4_next
	sw	zero, -4(s0)
	j	.Lfloop4_next
.Lfst4_1:
	sw	t4, -4(s0)
	j	.Lfloop4_next

.Lfpair2:
	andi	t0, s1, 2
	beqz	t0, .Ltail
	srli	t1, s4, 10
	and	t1, t1, s8
	add	t0, a5, t1
	lbu	t0, 0(t0)
	add	s4, s4, s6
	sh2add	t1, t0, s3
	lw	t2, 0(t1)
	zext.h	t1, t2
	beqz	t1, .Lfcold2
	sw	t2, 0(s0)
.Lfnext2:
	addi	s0, s0, 4
	j	.Ltail

.Lfcold2:
	bnez	t2, .Lfspec2
	mv	a0, s10
	mv	a1, s11
	mv	a2, t0
	call	lit8_clut_fill_c
	mv	t2, a0
	lw	a5, F_TROW(sp)
	zext.h	t1, t2
	bnez	t1, .Lfst2
.Lfspec2:
	lui	t1, 0x40000
	beq	t2, t1, .Lfnext2
	sw	zero, 0(s0)
	j	.Lfnext2
.Lfst2:
	sw	t2, 0(s0)
	j	.Lfnext2

.Ltail:
	/* s1 low bit = 1 iff 1 pixel left */
	andi	t0, s1, 1
	beqz	t0, .Lrow_next
	and	t0, s5, s9
	srli	t1, t0, 5
	add	t0, t0, t1
	srli	t1, s4, 10
	and	t1, t1, s8
	add	t0, t0, s2
	add	t0, t0, t1
	lbu	t0, 0(t0)
	sh2add	t1, t0, s3
	lw	t2, 0(t1)
	zext.h	t1, t2
	beqz	t1, .Ltail_cold
	sh	t2, 0(s0)
	j	.Lrow_next

.Ltail_cold:
	bnez	t2, .Ltail_spec
	mv	a0, s10
	mv	a1, s11
	mv	a2, t0
	call	lit8_clut_fill_c
	mv	t2, a0
	zext.h	t1, t2
	bnez	t1, .Ltail_store
.Ltail_spec:
	lui	t1, 0x40000
	beq	t2, t1, .Lrow_next
	sh	zero, 0(s0)
	j	.Lrow_next
.Ltail_store:
	sh	t2, 0(s0)

.Lrow_next:
	lw	t0, F_N(sp)
	addi	t0, t0, -1
	beqz	t0, .Ldone
	sw	t0, F_N(sp)
	lw	a7, F_CMD(sp)
	lw	t1, F_BASE(sp)
	lw	t2, R_STEP_BYTES(a7)
	add	t1, t1, t2
	sw	t1, F_BASE(sp)
	lw	t1, F_X3(sp)
	lw	t2, R_DX3(a7)
	add	t1, t1, t2
	sw	t1, F_X3(sp)
	lw	t1, F_X4(sp)
	lw	t2, R_DX4(a7)
	add	t1, t1, t2
	sw	t1, F_X4(sp)
	lw	t1, F_U3(sp)
	lw	t2, R_DU3(a7)
	add	t1, t1, t2
	sw	t1, F_U3(sp)
	lw	t1, F_V3(sp)
	lw	t2, R_DV3(a7)
	sh1add	t1, t2, t1
	sw	t1, F_V3(sp)
	j	.Lrow

.Ldone:
	lw	a0, F_DREW(sp)
	lw	ra, 0(sp)
	lw	s0, 4(sp)
	lw	s1, 8(sp)
	lw	s2, 12(sp)
	lw	s3, 16(sp)
	lw	s4, 20(sp)
	lw	s5, 24(sp)
	lw	s6, 28(sp)
	lw	s7, 32(sp)
	lw	s8, 36(sp)
	lw	s9, 40(sp)
	lw	s10, 44(sp)
	lw	s11, 48(sp)
	addi	sp, sp, F_SIZE
	ret
	.size unai_poly_8bpp_rows_rv, . - unai_poly_8bpp_rows_rv
