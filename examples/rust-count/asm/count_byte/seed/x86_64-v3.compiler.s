	.intel_syntax noprefix
	.file	"x86_64_v3.1bda991fbba550e4-cgu.0"
	.section	.rodata.cst8,"aM",@progbits,8
	.p2align	3, 0x0
.LCPI0_0:
	.quad	1
	.section	.text._RNvCs2ogta0ay5hw_9x86_64_v310count_byte,"ax",@progbits
	.globl	_RNvCs2ogta0ay5hw_9x86_64_v310count_byte
	.prefalign	4, .Lfunc_end0, nop
	.type	_RNvCs2ogta0ay5hw_9x86_64_v310count_byte,@function
_RNvCs2ogta0ay5hw_9x86_64_v310count_byte:
	.cfi_startproc
	test	rsi, rsi
	je	.LBB0_1
	cmp	rsi, 4
	jae	.LBB0_5
	xor	ecx, ecx
	xor	eax, eax
	jmp	.LBB0_4
.LBB0_1:
	xor	eax, eax
	ret
.LBB0_5:
	movabs	r8, 9223372036854775792
	cmp	rsi, 16
	jae	.LBB0_7
	xor	ecx, ecx
	xor	eax, eax
	jmp	.LBB0_11
.LBB0_7:
	mov	rcx, rsi
	and	rcx, r8
	vmovd	xmm0, edx
	vpbroadcastb	xmm1, xmm0
	vpxor	xmm0, xmm0, xmm0
	vpbroadcastq	ymm2, qword ptr [rip + .LCPI0_0]
	xor	eax, eax
	vpxor	xmm3, xmm3, xmm3
	vpxor	xmm4, xmm4, xmm4
	vpxor	xmm5, xmm5, xmm5
	.p2align	4
.LBB0_8:
	vmovd	xmm6, dword ptr [rdi + rax]
	vmovd	xmm7, dword ptr [rdi + rax + 4]
	vmovd	xmm8, dword ptr [rdi + rax + 8]
	vmovd	xmm9, dword ptr [rdi + rax + 12]
	vpcmpeqb	xmm6, xmm6, xmm1
	vpmovzxbq	ymm6, xmm6
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm0, ymm0, ymm6
	vpcmpeqb	xmm6, xmm7, xmm1
	vpmovzxbq	ymm6, xmm6
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm3, ymm3, ymm6
	vpcmpeqb	xmm6, xmm8, xmm1
	vpmovzxbq	ymm6, xmm6
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm4, ymm4, ymm6
	vpcmpeqb	xmm6, xmm9, xmm1
	vpmovzxbq	ymm6, xmm6
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm5, ymm5, ymm6
	add	rax, 16
	cmp	rcx, rax
	jne	.LBB0_8
	vpaddq	ymm0, ymm3, ymm0
	vpaddq	ymm0, ymm4, ymm0
	vpaddq	ymm0, ymm5, ymm0
	vextracti128	xmm1, ymm0, 1
	vpaddq	xmm0, xmm0, xmm1
	vpshufd	xmm1, xmm0, 238
	vpaddq	xmm0, xmm0, xmm1
	vmovq	rax, xmm0
	cmp	rsi, rcx
	je	.LBB0_15
	test	sil, 12
	je	.LBB0_4
.LBB0_11:
	mov	r9, rcx
	add	r8, 12
	mov	rcx, r8
	and	rcx, rsi
	vmovq	xmm0, rax
	vmovd	xmm1, edx
	vpbroadcastb	xmm1, xmm1
	vpbroadcastq	ymm2, qword ptr [rip + .LCPI0_0]
	.p2align	4
.LBB0_12:
	vmovd	xmm3, dword ptr [rdi + r9]
	vpcmpeqb	xmm3, xmm3, xmm1
	vpmovzxbq	ymm3, xmm3
	vpand	ymm3, ymm3, ymm2
	vpaddq	ymm0, ymm0, ymm3
	add	r9, 4
	cmp	rcx, r9
	jne	.LBB0_12
	vextracti128	xmm1, ymm0, 1
	vpaddq	xmm0, xmm0, xmm1
	vpshufd	xmm1, xmm0, 238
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
	.size	_RNvCs2ogta0ay5hw_9x86_64_v310count_byte, .Lfunc_end0-_RNvCs2ogta0ay5hw_9x86_64_v310count_byte
	.cfi_endproc

	.section	.rodata.cst8,"aM",@progbits,8
	.p2align	3, 0x0
.LCPI1_0:
	.quad	1
	.section	.text.aa_count_byte_x86_64_v3,"ax",@progbits
	.globl	aa_count_byte_x86_64_v3
	.prefalign	4, .Lfunc_end1, nop
	.type	aa_count_byte_x86_64_v3,@function
aa_count_byte_x86_64_v3:
	.cfi_startproc
	test	rsi, rsi
	je	.LBB1_1
	cmp	rsi, 4
	jae	.LBB1_5
	xor	ecx, ecx
	xor	eax, eax
	jmp	.LBB1_4
.LBB1_1:
	xor	eax, eax
	ret
.LBB1_5:
	cmp	rsi, 16
	jae	.LBB1_7
	xor	ecx, ecx
	xor	eax, eax
	jmp	.LBB1_11
.LBB1_7:
	mov	rcx, rsi
	and	rcx, -16
	vmovd	xmm0, edx
	vpbroadcastb	xmm1, xmm0
	vpxor	xmm0, xmm0, xmm0
	vpbroadcastq	ymm2, qword ptr [rip + .LCPI1_0]
	xor	eax, eax
	vpxor	xmm3, xmm3, xmm3
	vpxor	xmm4, xmm4, xmm4
	vpxor	xmm5, xmm5, xmm5
	.p2align	4
.LBB1_8:
	vmovd	xmm6, dword ptr [rdi + rax]
	vmovd	xmm7, dword ptr [rdi + rax + 4]
	vmovd	xmm8, dword ptr [rdi + rax + 8]
	vmovd	xmm9, dword ptr [rdi + rax + 12]
	vpcmpeqb	xmm6, xmm6, xmm1
	vpmovzxbq	ymm6, xmm6
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm0, ymm0, ymm6
	vpcmpeqb	xmm6, xmm7, xmm1
	vpmovzxbq	ymm6, xmm6
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm3, ymm3, ymm6
	vpcmpeqb	xmm6, xmm8, xmm1
	vpmovzxbq	ymm6, xmm6
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm4, ymm4, ymm6
	vpcmpeqb	xmm6, xmm9, xmm1
	vpmovzxbq	ymm6, xmm6
	vpand	ymm6, ymm6, ymm2
	vpaddq	ymm5, ymm5, ymm6
	add	rax, 16
	cmp	rcx, rax
	jne	.LBB1_8
	vpaddq	ymm0, ymm3, ymm0
	vpaddq	ymm0, ymm4, ymm0
	vpaddq	ymm0, ymm5, ymm0
	vextracti128	xmm1, ymm0, 1
	vpaddq	xmm0, xmm0, xmm1
	vpshufd	xmm1, xmm0, 238
	vpaddq	xmm0, xmm0, xmm1
	vmovq	rax, xmm0
	cmp	rsi, rcx
	je	.LBB1_15
	test	sil, 12
	je	.LBB1_4
.LBB1_11:
	mov	r8, rcx
	mov	rcx, rsi
	and	rcx, -4
	vmovq	xmm0, rax
	vmovd	xmm1, edx
	vpbroadcastb	xmm1, xmm1
	vpbroadcastq	ymm2, qword ptr [rip + .LCPI1_0]
	.p2align	4
.LBB1_12:
	vmovd	xmm3, dword ptr [rdi + r8]
	vpcmpeqb	xmm3, xmm3, xmm1
	vpmovzxbq	ymm3, xmm3
	vpand	ymm3, ymm3, ymm2
	vpaddq	ymm0, ymm0, ymm3
	add	r8, 4
	cmp	rcx, r8
	jne	.LBB1_12
	vextracti128	xmm1, ymm0, 1
	vpaddq	xmm0, xmm0, xmm1
	vpshufd	xmm1, xmm0, 238
	vpaddq	xmm0, xmm0, xmm1
	vmovq	rax, xmm0
	jmp	.LBB1_14
.LBB1_4:
	xor	r8d, r8d
	cmp	byte ptr [rdi + rcx], dl
	sete	r8b
	add	rax, r8
	inc	rcx
.LBB1_14:
	cmp	rsi, rcx
	jne	.LBB1_4
.LBB1_15:
	vzeroupper
	ret
.Lfunc_end1:
	.size	aa_count_byte_x86_64_v3, .Lfunc_end1-aa_count_byte_x86_64_v3
	.cfi_endproc

	.ident	"rustc version 1.100.1 (20ddd0171 2026-11-25)"
	.section	".note.GNU-stack","",@progbits
