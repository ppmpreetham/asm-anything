	.file	"aarch64-neon.c"
	.text
	.globl	aa_axpy_aarch64_neon            // -- Begin function aa_axpy_aarch64_neon
	.p2align	2
	.type	aa_axpy_aarch64_neon,@function
aa_axpy_aarch64_neon:                   // @aa_axpy_aarch64_neon
// %bb.0:
                                        // kill: def $s0 killed $s0 def $q0
	cbz	x2, .LBB0_7
// %bb.1:
	cmp	x2, #8
	b.lo	.LBB0_4
// %bb.2:
	lsl	x8, x2, #2
	add	x9, x1, x8
	cmp	x0, x9
	b.hs	.LBB0_8
// %bb.3:
	add	x8, x0, x8
	cmp	x1, x8
	b.hs	.LBB0_8
.LBB0_4:
	mov	x8, xzr
.LBB0_5:
	lsl	x10, x8, #2
	sub	x8, x2, x8
	add	x9, x1, x10
	add	x10, x0, x10
.LBB0_6:                                // =>This Inner Loop Header: Depth=1
	ldr	s1, [x9], #4
	ldr	s2, [x10]
	subs	x8, x8, #1
	fmul	s1, s0, s1
	fadd	s1, s1, s2
	str	s1, [x10], #4
	b.ne	.LBB0_6
.LBB0_7:
	ret
.LBB0_8:
	and	x8, x2, #0xfffffffffffffff8
	add	x9, x0, #16
	add	x10, x1, #16
	and	x11, x2, #0xfffffffffffffff8
.LBB0_9:                                // =>This Inner Loop Header: Depth=1
	ldp	q1, q2, [x10, #-16]
	subs	x11, x11, #8
	ldp	q3, q4, [x9, #-16]
	add	x10, x10, #32
	fmul	v1.4s, v1.4s, v0.s[0]
	fmul	v2.4s, v2.4s, v0.s[0]
	fadd	v1.4s, v1.4s, v3.4s
	fadd	v2.4s, v2.4s, v4.4s
	stp	q1, q2, [x9, #-16]
	add	x9, x9, #32
	b.ne	.LBB0_9
// %bb.10:
	cmp	x2, x8
	b.eq	.LBB0_7
	b	.LBB0_5
.Lfunc_end0:
	.size	aa_axpy_aarch64_neon, .Lfunc_end0-aa_axpy_aarch64_neon
                                        // -- End function
	.ident	"clang version 22.1.8 (https://github.com/llvm/llvm-project ca7933e47d3a3451d81e72ac174dcb5aa28b59d1)"
	.section	".note.GNU-stack","",@progbits
	.addrsig
