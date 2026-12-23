	.file	"aarch64-neon.c"
	.text
	.globl	aa_count_byte_aarch64_neon      // -- Begin function aa_count_byte_aarch64_neon
	.p2align	2
	.type	aa_count_byte_aarch64_neon,@function
aa_count_byte_aarch64_neon:             // @aa_count_byte_aarch64_neon
// %bb.0:
	cbz	x1, .LBB0_3
// %bb.1:
	str	d10, [sp, #-32]!                // 8-byte Folded Spill
	cmp	x1, #8
	stp	d9, d8, [sp, #16]               // 16-byte Folded Spill
	b.hs	.LBB0_4
// %bb.2:
	mov	x9, xzr
	mov	x8, xzr
	b	.LBB0_13
.LBB0_3:
	mov	x0, xzr
	ret
.LBB0_4:
	cmp	x1, #32
	b.hs	.LBB0_6
// %bb.5:
	mov	x9, xzr
	mov	x8, xzr
	b	.LBB0_10
.LBB0_6:
	movi	v0.2d, #0000000000000000
	movi	v1.2d, #0000000000000000
	mov	w8, #1                          // =0x1
	movi	v6.2d, #0000000000000000
	movi	v2.2d, #0000000000000000
	and	x10, x1, #0x18
	movi	v17.2d, #0000000000000000
	movi	v4.2d, #0000000000000000
	and	x9, x1, #0xffffffffffffffe0
	movi	v5.2d, #0000000000000000
	movi	v3.2d, #0000000000000000
	and	x11, x1, #0xffffffffffffffe0
	movi	v21.2d, #0000000000000000
	movi	v16.2d, #0000000000000000
	movi	v7.2d, #0000000000000000
	movi	v22.2d, #0000000000000000
	movi	v19.2d, #0000000000000000
	movi	v20.2d, #0000000000000000
	movi	v18.2d, #0000000000000000
	movi	v23.2d, #0000000000000000
	dup	v24.16b, w2
	dup	v25.2d, x8
	add	x8, x0, #16
.LBB0_7:                                // =>This Inner Loop Header: Depth=1
	ldp	q26, q27, [x8, #-16]
	subs	x11, x11, #32
	add	x8, x8, #32
	cmeq	v26.16b, v26.16b, v24.16b
	cmeq	v27.16b, v27.16b, v24.16b
	ushll2	v28.8h, v26.16b, #0
	ushll	v26.8h, v26.8b, #0
	ushll2	v9.8h, v27.16b, #0
	ushll	v27.8h, v27.8b, #0
	ushll2	v29.4s, v28.8h, #0
	ushll	v28.4s, v28.4h, #0
	ushll2	v31.4s, v26.8h, #0
	ushll	v26.4s, v26.4h, #0
	ushll2	v30.2d, v29.4s, #0
	ushll	v29.2d, v29.2s, #0
	ushll2	v8.2d, v28.4s, #0
	ushll	v28.2d, v28.2s, #0
	ushll2	v10.2d, v31.4s, #0
	ushll	v31.2d, v31.2s, #0
	and	v29.16b, v29.16b, v25.16b
	and	v30.16b, v30.16b, v25.16b
	and	v8.16b, v8.16b, v25.16b
	and	v28.16b, v28.16b, v25.16b
	and	v10.16b, v10.16b, v25.16b
	and	v31.16b, v31.16b, v25.16b
	add	v3.2d, v3.2d, v29.2d
	ushll2	v29.2d, v26.4s, #0
	add	v21.2d, v21.2d, v30.2d
	ushll	v30.4s, v9.4h, #0
	add	v5.2d, v5.2d, v8.2d
	ushll	v8.4s, v27.4h, #0
	ushll2	v9.4s, v9.8h, #0
	ushll2	v27.4s, v27.8h, #0
	ushll	v26.2d, v26.2s, #0
	and	v29.16b, v29.16b, v25.16b
	add	v17.2d, v17.2d, v10.2d
	add	v4.2d, v4.2d, v28.2d
	ushll	v10.2d, v30.2s, #0
	add	v2.2d, v2.2d, v31.2d
	ushll2	v30.2d, v30.4s, #0
	ushll	v28.2d, v9.2s, #0
	ushll2	v9.2d, v9.4s, #0
	ushll2	v31.2d, v27.4s, #0
	add	v6.2d, v6.2d, v29.2d
	ushll	v29.2d, v8.2s, #0
	ushll2	v8.2d, v8.4s, #0
	ushll	v27.2d, v27.2s, #0
	and	v26.16b, v26.16b, v25.16b
	and	v10.16b, v10.16b, v25.16b
	and	v28.16b, v28.16b, v25.16b
	and	v9.16b, v9.16b, v25.16b
	and	v31.16b, v31.16b, v25.16b
	and	v30.16b, v30.16b, v25.16b
	and	v29.16b, v29.16b, v25.16b
	and	v8.16b, v8.16b, v25.16b
	and	v27.16b, v27.16b, v25.16b
	add	v1.2d, v1.2d, v26.2d
	add	v19.2d, v19.2d, v10.2d
	add	v23.2d, v23.2d, v9.2d
	add	v18.2d, v18.2d, v28.2d
	add	v22.2d, v22.2d, v31.2d
	add	v20.2d, v20.2d, v30.2d
	add	v0.2d, v0.2d, v8.2d
	add	v16.2d, v16.2d, v29.2d
	add	v7.2d, v7.2d, v27.2d
	b.ne	.LBB0_7
// %bb.8:
	add	v17.2d, v22.2d, v17.2d
	add	v21.2d, v23.2d, v21.2d
	cmp	x1, x9
	add	v0.2d, v0.2d, v6.2d
	add	v1.2d, v16.2d, v1.2d
	add	v4.2d, v19.2d, v4.2d
	add	v5.2d, v20.2d, v5.2d
	add	v2.2d, v7.2d, v2.2d
	add	v3.2d, v18.2d, v3.2d
	add	v1.2d, v1.2d, v4.2d
	add	v2.2d, v2.2d, v3.2d
	add	v0.2d, v0.2d, v5.2d
	add	v3.2d, v17.2d, v21.2d
	add	v1.2d, v1.2d, v2.2d
	add	v0.2d, v0.2d, v3.2d
	add	v0.2d, v1.2d, v0.2d
	addp	d0, v0.2d
	fmov	x8, d0
	b.eq	.LBB0_15
// %bb.9:
	cbz	x10, .LBB0_13
.LBB0_10:
	movi	v0.2d, #0000000000000000
	movi	v1.2d, #0000000000000000
	mov	x10, x9
	dup	v2.8b, w2
	movi	v3.2d, #0000000000000000
	and	x9, x1, #0xfffffffffffffff8
	movi	v4.2d, #0000000000000000
	mov	v0.d[0], x8
	mov	w8, #1                          // =0x1
	dup	v5.2d, x8
	sub	x8, x10, x9
	add	x10, x0, x10
.LBB0_11:                               // =>This Inner Loop Header: Depth=1
	ldr	d6, [x10], #8
	adds	x8, x8, #8
	cmeq	v6.8b, v6.8b, v2.8b
	ushll	v6.8h, v6.8b, #0
	ushll2	v7.4s, v6.8h, #0
	ushll	v6.4s, v6.4h, #0
	ushll2	v16.2d, v7.4s, #0
	ushll	v17.2d, v6.2s, #0
	ushll2	v6.2d, v6.4s, #0
	ushll	v7.2d, v7.2s, #0
	and	v16.16b, v16.16b, v5.16b
	and	v17.16b, v17.16b, v5.16b
	and	v6.16b, v6.16b, v5.16b
	and	v7.16b, v7.16b, v5.16b
	add	v4.2d, v4.2d, v16.2d
	add	v3.2d, v3.2d, v6.2d
	add	v0.2d, v0.2d, v17.2d
	add	v1.2d, v1.2d, v7.2d
	b.ne	.LBB0_11
// %bb.12:
	add	v0.2d, v0.2d, v1.2d
	add	v1.2d, v3.2d, v4.2d
	cmp	x1, x9
	add	v0.2d, v0.2d, v1.2d
	addp	d0, v0.2d
	fmov	x8, d0
	b.eq	.LBB0_15
.LBB0_13:
	add	x10, x0, x9
	sub	x9, x1, x9
.LBB0_14:                               // =>This Inner Loop Header: Depth=1
	ldrb	w11, [x10], #1
	cmp	w11, w2, uxtb
	cinc	x8, x8, eq
	subs	x9, x9, #1
	b.ne	.LBB0_14
.LBB0_15:
	ldp	d9, d8, [sp, #16]               // 16-byte Folded Reload
	ldr	d10, [sp], #32                  // 8-byte Folded Reload
	mov	x0, x8
	ret
.Lfunc_end0:
	.size	aa_count_byte_aarch64_neon, .Lfunc_end0-aa_count_byte_aarch64_neon
                                        // -- End function
	.ident	"clang version 22.1.8 (https://github.com/llvm/llvm-project ca7933e47d3a3451d81e72ac174dcb5aa28b59d1)"
	.section	".note.GNU-stack","",@progbits
	.addrsig
