	.intel_syntax noprefix
	.file	"x86_64-v1.c"
	.section	.rodata.cst16,"aM",@progbits,16
	.p2align	4, 0x0                          # -- Begin function aa_count_byte_x86_64_v1
.LCPI0_0:
	.quad	1                               # 0x1
	.quad	1                               # 0x1
	.text
	.globl	aa_count_byte_x86_64_v1
	.p2align	4
	.type	aa_count_byte_x86_64_v1,@function
aa_count_byte_x86_64_v1:                # @aa_count_byte_x86_64_v1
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
	mov	rcx, rsi
	and	rcx, -4
	movzx	eax, dl
	movd	xmm1, eax
	punpcklbw	xmm1, xmm1              # xmm1 = xmm1[0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7]
	pxor	xmm0, xmm0
	xor	eax, eax
	movdqa	xmm3, xmmword ptr [rip + .LCPI0_0] # xmm3 = [1,1]
	pxor	xmm2, xmm2
	.p2align	4
.LBB0_6:                                # =>This Inner Loop Header: Depth=1
	movzx	r8d, word ptr [rdi + rax]
	movd	xmm4, r8d
	movzx	r8d, word ptr [rdi + rax + 2]
	movd	xmm5, r8d
	pcmpeqb	xmm4, xmm1
	punpcklbw	xmm4, xmm4              # xmm4 = xmm4[0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7]
	pshuflw	xmm4, xmm4, 212                 # xmm4 = xmm4[0,1,1,3,4,5,6,7]
	pshufd	xmm4, xmm4, 212                 # xmm4 = xmm4[0,1,1,3]
	pand	xmm4, xmm3
	paddq	xmm2, xmm4
	pcmpeqb	xmm5, xmm1
	punpcklbw	xmm5, xmm5              # xmm5 = xmm5[0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7]
	pshuflw	xmm4, xmm5, 212                 # xmm4 = xmm5[0,1,1,3,4,5,6,7]
	pshufd	xmm4, xmm4, 212                 # xmm4 = xmm4[0,1,1,3]
	pand	xmm4, xmm3
	paddq	xmm0, xmm4
	add	rax, 4
	cmp	rcx, rax
	jne	.LBB0_6
# %bb.7:
	paddq	xmm0, xmm2
	pshufd	xmm1, xmm0, 238                 # xmm1 = xmm0[2,3,2,3]
	paddq	xmm1, xmm0
	movq	rax, xmm1
	jmp	.LBB0_8
.LBB0_4:
	xor	r8d, r8d
	cmp	byte ptr [rdi + rcx], dl
	sete	r8b
	add	rax, r8
	inc	rcx
.LBB0_8:
	cmp	rsi, rcx
	jne	.LBB0_4
# %bb.9:
	ret
.Lfunc_end0:
	.size	aa_count_byte_x86_64_v1, .Lfunc_end0-aa_count_byte_x86_64_v1
                                        # -- End function
	.ident	"clang version 22.1.8 (https://github.com/llvm/llvm-project ca7933e47d3a3451d81e72ac174dcb5aa28b59d1)"
	.section	".note.GNU-stack","",@progbits
	.addrsig
