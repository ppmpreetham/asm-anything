	.intel_syntax noprefix
	.file	"x86_64-v3.c"
	.text
	.globl	aa_axpy_x86_64_v3               # -- Begin function aa_axpy_x86_64_v3
	.p2align	4
	.type	aa_axpy_x86_64_v3,@function
aa_axpy_x86_64_v3:                      # @aa_axpy_x86_64_v3
# %bb.0:
	test	rdx, rdx
	je	.LBB0_19
# %bb.1:
	cmp	rdx, 4
	jb	.LBB0_2
# %bb.3:
	lea	rax, [rdi + 4*rdx]
	lea	rcx, [rsi + 4*rdx]
	cmp	rdi, rcx
	setb	cl
	cmp	rsi, rax
	setb	al
	test	cl, al
	je	.LBB0_5
.LBB0_2:
	xor	eax, eax
.LBB0_14:
	mov	r8, rdx
	mov	rcx, rax
	and	r8, 3
	je	.LBB0_17
# %bb.15:
	mov	rcx, rax
	.p2align	4
.LBB0_16:                               # =>This Inner Loop Header: Depth=1
	vmulss	xmm1, xmm0, dword ptr [rsi + 4*rcx]
	vaddss	xmm1, xmm1, dword ptr [rdi + 4*rcx]
	vmovss	dword ptr [rdi + 4*rcx], xmm1
	inc	rcx
	dec	r8
	jne	.LBB0_16
.LBB0_17:
	sub	rax, rdx
	cmp	rax, -4
	ja	.LBB0_19
	.p2align	4
.LBB0_18:                               # =>This Inner Loop Header: Depth=1
	vmulss	xmm1, xmm0, dword ptr [rsi + 4*rcx]
	vaddss	xmm1, xmm1, dword ptr [rdi + 4*rcx]
	vmovss	dword ptr [rdi + 4*rcx], xmm1
	vmulss	xmm1, xmm0, dword ptr [rsi + 4*rcx + 4]
	vaddss	xmm1, xmm1, dword ptr [rdi + 4*rcx + 4]
	vmovss	dword ptr [rdi + 4*rcx + 4], xmm1
	vmulss	xmm1, xmm0, dword ptr [rsi + 4*rcx + 8]
	vaddss	xmm1, xmm1, dword ptr [rdi + 4*rcx + 8]
	vmovss	dword ptr [rdi + 4*rcx + 8], xmm1
	vmulss	xmm1, xmm0, dword ptr [rsi + 4*rcx + 12]
	vaddss	xmm1, xmm1, dword ptr [rdi + 4*rcx + 12]
	vmovss	dword ptr [rdi + 4*rcx + 12], xmm1
	add	rcx, 4
	cmp	rdx, rcx
	jne	.LBB0_18
.LBB0_19:
	vzeroupper
	ret
.LBB0_5:
	cmp	rdx, 32
	jae	.LBB0_7
# %bb.6:
	xor	eax, eax
	jmp	.LBB0_11
.LBB0_7:
	mov	rax, rdx
	and	rax, -32
	vbroadcastss	ymm1, xmm0
	xor	ecx, ecx
	.p2align	4
.LBB0_8:                                # =>This Inner Loop Header: Depth=1
	vmulps	ymm2, ymm1, ymmword ptr [rsi + 4*rcx]
	vmulps	ymm3, ymm1, ymmword ptr [rsi + 4*rcx + 32]
	vmulps	ymm4, ymm1, ymmword ptr [rsi + 4*rcx + 64]
	vmulps	ymm5, ymm1, ymmword ptr [rsi + 4*rcx + 96]
	vaddps	ymm2, ymm2, ymmword ptr [rdi + 4*rcx]
	vaddps	ymm3, ymm3, ymmword ptr [rdi + 4*rcx + 32]
	vaddps	ymm4, ymm4, ymmword ptr [rdi + 4*rcx + 64]
	vaddps	ymm5, ymm5, ymmword ptr [rdi + 4*rcx + 96]
	vmovups	ymmword ptr [rdi + 4*rcx], ymm2
	vmovups	ymmword ptr [rdi + 4*rcx + 32], ymm3
	vmovups	ymmword ptr [rdi + 4*rcx + 64], ymm4
	vmovups	ymmword ptr [rdi + 4*rcx + 96], ymm5
	add	rcx, 32
	cmp	rax, rcx
	jne	.LBB0_8
# %bb.9:
	cmp	rdx, rax
	je	.LBB0_19
# %bb.10:
	test	dl, 28
	je	.LBB0_14
.LBB0_11:
	mov	rcx, rax
	mov	rax, rdx
	and	rax, -4
	vbroadcastss	xmm1, xmm0
	.p2align	4
.LBB0_12:                               # =>This Inner Loop Header: Depth=1
	vmulps	xmm2, xmm1, xmmword ptr [rsi + 4*rcx]
	vaddps	xmm2, xmm2, xmmword ptr [rdi + 4*rcx]
	vmovups	xmmword ptr [rdi + 4*rcx], xmm2
	add	rcx, 4
	cmp	rax, rcx
	jne	.LBB0_12
# %bb.13:
	cmp	rdx, rax
	je	.LBB0_19
	jmp	.LBB0_14
.Lfunc_end0:
	.size	aa_axpy_x86_64_v3, .Lfunc_end0-aa_axpy_x86_64_v3
                                        # -- End function
	.ident	"clang version 22.1.8 (https://github.com/llvm/llvm-project ca7933e47d3a3451d81e72ac174dcb5aa28b59d1)"
	.section	".note.GNU-stack","",@progbits
	.addrsig
