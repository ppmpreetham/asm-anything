	.intel_syntax noprefix
	.file	"x86_64-v3.c"
	.section	.rodata.cst8,"aM",@progbits,8
	.p2align	3, 0x0                          # -- Begin function aa_count_byte_x86_64_v3
.LCPI0_0:
	.quad	1                               # 0x1
	.text
	.globl	aa_count_byte_x86_64_v3
	.p2align	4
	.type	aa_count_byte_x86_64_v3,@function
aa_count_byte_x86_64_v3:                # @aa_count_byte_x86_64_v3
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
	vmovd	xmm0, edx
	vpbroadcastb	xmm1, xmm0
	vpxor	xmm0, xmm0, xmm0
	xor	eax, eax
	vpbroadcastq	ymm2, qword ptr [rip + .LCPI0_0] # ymm2 = [1,1,1,1]
	vpxor	xmm3, xmm3, xmm3
	vpxor	xmm4, xmm4, xmm4
	vpxor	xmm5, xmm5, xmm5
	.p2align	4
.LBB0_8:                                # =>This Inner Loop Header: Depth=1
	vmovd	xmm6, dword ptr [rdi + rax]     # xmm6 = mem[0],zero,zero,zero
	vmovd	xmm7, dword ptr [rdi + rax + 4] # xmm7 = mem[0],zero,zero,zero
	vmovd	xmm8, dword ptr [rdi + rax + 8] # xmm8 = mem[0],zero,zero,zero
	vmovd	xmm9, dword ptr [rdi + rax + 12] # xmm9 = mem[0],zero,zero,zero
	vpcmpeqb	xmm6, xmm6, xmm1
	vpmovzxbq	ymm6, xmm6              # ymm6 = xmm6[0],zero,zero,zero,zero,zero,zero,zero,xmm6[1],zero,zero,zero,zero,zero,zero,zero,xmm6[2],zero,zero,zero,zero,zero,zero,zero,xmm6[3],zero,zero,zero,zero,zero,zero,zero
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm0, ymm0, ymm6
	vpcmpeqb	xmm6, xmm7, xmm1
	vpmovzxbq	ymm6, xmm6              # ymm6 = xmm6[0],zero,zero,zero,zero,zero,zero,zero,xmm6[1],zero,zero,zero,zero,zero,zero,zero,xmm6[2],zero,zero,zero,zero,zero,zero,zero,xmm6[3],zero,zero,zero,zero,zero,zero,zero
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm3, ymm3, ymm6
	vpcmpeqb	xmm6, xmm8, xmm1
	vpmovzxbq	ymm6, xmm6              # ymm6 = xmm6[0],zero,zero,zero,zero,zero,zero,zero,xmm6[1],zero,zero,zero,zero,zero,zero,zero,xmm6[2],zero,zero,zero,zero,zero,zero,zero,xmm6[3],zero,zero,zero,zero,zero,zero,zero
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm4, ymm4, ymm6
	vpcmpeqb	xmm6, xmm9, xmm1
	vpmovzxbq	ymm6, xmm6              # ymm6 = xmm6[0],zero,zero,zero,zero,zero,zero,zero,xmm6[1],zero,zero,zero,zero,zero,zero,zero,xmm6[2],zero,zero,zero,zero,zero,zero,zero,xmm6[3],zero,zero,zero,zero,zero,zero,zero
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm5, ymm5, ymm6
	add	rax, 16
	cmp	rcx, rax
	jne	.LBB0_8
# %bb.9:
	vpaddq	ymm0, ymm3, ymm0
	vpaddq	ymm0, ymm4, ymm0
	vpaddq	ymm0, ymm5, ymm0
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
	vmovd	xmm1, edx
	vpbroadcastb	xmm1, xmm1
	vpbroadcastq	ymm2, qword ptr [rip + .LCPI0_0] # ymm2 = [1,1,1,1]
	.p2align	4
.LBB0_12:                               # =>This Inner Loop Header: Depth=1
	vmovd	xmm3, dword ptr [rdi + r8]      # xmm3 = mem[0],zero,zero,zero
	vpcmpeqb	xmm3, xmm3, xmm1
	vpmovzxbq	ymm3, xmm3              # ymm3 = xmm3[0],zero,zero,zero,zero,zero,zero,zero,xmm3[1],zero,zero,zero,zero,zero,zero,zero,xmm3[2],zero,zero,zero,zero,zero,zero,zero,xmm3[3],zero,zero,zero,zero,zero,zero,zero
	vpand	ymm3, ymm3, ymm2
	vpaddq	ymm0, ymm0, ymm3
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
	.size	aa_count_byte_x86_64_v3, .Lfunc_end0-aa_count_byte_x86_64_v3
                                        # -- End function
	.ident	"clang version 22.1.8 (https://github.com/llvm/llvm-project ca7933e47d3a3451d81e72ac174dcb5aa28b59d1)"
	.section	".note.GNU-stack","",@progbits
	.addrsig
