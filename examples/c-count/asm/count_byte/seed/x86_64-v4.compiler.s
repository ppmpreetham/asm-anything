	.intel_syntax noprefix
	.file	"x86_64-v4.c"
	.text
	.globl	aa_count_byte_x86_64_v4         # -- Begin function aa_count_byte_x86_64_v4
	.p2align	4
	.type	aa_count_byte_x86_64_v4,@function
aa_count_byte_x86_64_v4:                # @aa_count_byte_x86_64_v4
# %bb.0:
	test	rsi, rsi
	je	.LBB0_1
# %bb.2:
	cmp	rsi, 4
	jae	.LBB0_5
# %bb.3:
	xor	ecx, ecx
	xor	eax, eax
	jmp	.LBB0_4
.LBB0_1:
	xor	eax, eax
	ret
.LBB0_5:
	cmp	rsi, 16
	jae	.LBB0_7
# %bb.6:
	xor	ecx, ecx
	xor	eax, eax
	jmp	.LBB0_11
.LBB0_7:
	mov	rcx, rsi
	and	rcx, -16
	vpbroadcastb	xmm1, edx
	vpxor	xmm0, xmm0, xmm0
	xor	eax, eax
	vpxor	xmm2, xmm2, xmm2
	vpxor	xmm3, xmm3, xmm3
	vpxor	xmm4, xmm4, xmm4
	.p2align	4
.LBB0_8:                                # =>This Inner Loop Header: Depth=1
	vmovd	xmm5, dword ptr [rdi + rax]     # xmm5 = mem[0],zero,zero,zero
	vmovd	xmm6, dword ptr [rdi + rax + 4] # xmm6 = mem[0],zero,zero,zero
	vmovd	xmm7, dword ptr [rdi + rax + 8] # xmm7 = mem[0],zero,zero,zero
	vmovd	xmm8, dword ptr [rdi + rax + 12] # xmm8 = mem[0],zero,zero,zero
	vpcmpeqb	k0, xmm5, xmm1
	vpcmpeqb	k1, xmm6, xmm1
	vpcmpeqb	k2, xmm7, xmm1
	vpcmpeqb	k3, xmm8, xmm1
	vpmovm2q	ymm5, k0
	vpsubq	ymm0, ymm0, ymm5
	vpmovm2q	ymm5, k1
	vpsubq	ymm2, ymm2, ymm5
	vpmovm2q	ymm5, k2
	vpsubq	ymm3, ymm3, ymm5
	vpmovm2q	ymm5, k3
	vpsubq	ymm4, ymm4, ymm5
	add	rax, 16
	cmp	rcx, rax
	jne	.LBB0_8
# %bb.9:
	vpaddq	ymm0, ymm2, ymm0
	vpaddq	ymm1, ymm4, ymm3
	vpaddq	ymm0, ymm1, ymm0
	vextracti128	xmm1, ymm0, 1
	vpaddq	xmm0, xmm0, xmm1
	vpshufd	xmm1, xmm0, 238                 # xmm1 = xmm0[2,3,2,3]
	vpaddq	xmm0, xmm0, xmm1
	vmovq	rax, xmm0
	cmp	rsi, rcx
	je	.LBB0_15
# %bb.10:
	test	sil, 12
	je	.LBB0_4
.LBB0_11:
	mov	r8, rcx
	mov	rcx, rsi
	and	rcx, -4
	vmovq	xmm0, rax
	vpbroadcastb	xmm1, edx
	.p2align	4
.LBB0_12:                               # =>This Inner Loop Header: Depth=1
	vmovd	xmm2, dword ptr [rdi + r8]      # xmm2 = mem[0],zero,zero,zero
	vpcmpeqb	k0, xmm2, xmm1
	vpmovm2q	ymm2, k0
	vpsubq	ymm0, ymm0, ymm2
	add	r8, 4
	cmp	rcx, r8
	jne	.LBB0_12
# %bb.13:
	vextracti128	xmm1, ymm0, 1
	vpaddq	xmm0, xmm0, xmm1
	vpshufd	xmm1, xmm0, 238                 # xmm1 = xmm0[2,3,2,3]
	vpaddq	xmm0, xmm0, xmm1
	vmovq	rax, xmm0
	jmp	.LBB0_14
.LBB0_4:
	xor	r8d, r8d
	cmp	byte ptr [rdi + rcx], dl
	sete	r8b
	add	rax, r8
	inc	rcx
.LBB0_14:
	cmp	rsi, rcx
	jne	.LBB0_4
.LBB0_15:
	vzeroupper
	ret
.Lfunc_end0:
	.size	aa_count_byte_x86_64_v4, .Lfunc_end0-aa_count_byte_x86_64_v4
                                        # -- End function
	.ident	"clang version 22.1.8 (https://github.com/llvm/llvm-project ca7933e47d3a3451d81e72ac174dcb5aa28b59d1)"
	.section	".note.GNU-stack","",@progbits
	.addrsig
