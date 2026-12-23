	.intel_syntax noprefix
	.file	"x86_64_v1.9b2ba013ca2b31b4-cgu.0"
	.section	.rodata.cst16,"aM",@progbits,16
	.p2align	4, 0x0
.LCPI0_0:
	.quad	1
	.quad	1
	.section	.text._RNvCsdjY2KLGQWd4_9x86_64_v110count_byte,"ax",@progbits
	.globl	_RNvCsdjY2KLGQWd4_9x86_64_v110count_byte
	.prefalign	4, .Lfunc_end0, nop
	.type	_RNvCsdjY2KLGQWd4_9x86_64_v110count_byte,@function
_RNvCsdjY2KLGQWd4_9x86_64_v110count_byte:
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
	movabs	rcx, 9223372036854775804
	and	rcx, rsi
	movzx	eax, dl
	movd	xmm1, eax
	punpcklbw	xmm1, xmm1
	pxor	xmm0, xmm0
	xor	eax, eax
	movdqa	xmm3, xmmword ptr [rip + .LCPI0_0]
	pxor	xmm2, xmm2
	.p2align	4
.LBB0_6:
	movzx	r8d, word ptr [rdi + rax]
	movd	xmm4, r8d
	movzx	r8d, word ptr [rdi + rax + 2]
	movd	xmm5, r8d
	pcmpeqb	xmm4, xmm1
	punpcklbw	xmm4, xmm4
	punpcklwd	xmm4, xmm4
	pshufd	xmm4, xmm4, 212
	pand	xmm4, xmm3
	paddq	xmm2, xmm4
	pcmpeqb	xmm5, xmm1
	punpcklbw	xmm5, xmm5
	punpcklwd	xmm5, xmm5
	pshufd	xmm4, xmm5, 212
	pand	xmm4, xmm3
	paddq	xmm0, xmm4
	add	rax, 4
	cmp	rcx, rax
	jne	.LBB0_6
	paddq	xmm0, xmm2
	pshufd	xmm1, xmm0, 238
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
	ret
.Lfunc_end0:
	.size	_RNvCsdjY2KLGQWd4_9x86_64_v110count_byte, .Lfunc_end0-_RNvCsdjY2KLGQWd4_9x86_64_v110count_byte
	.cfi_endproc

	.section	.rodata.cst16,"aM",@progbits,16
	.p2align	4, 0x0
.LCPI1_0:
	.quad	1
	.quad	1
	.section	.text.aa_count_byte_x86_64_v1,"ax",@progbits
	.globl	aa_count_byte_x86_64_v1
	.prefalign	4, .Lfunc_end1, nop
	.type	aa_count_byte_x86_64_v1,@function
aa_count_byte_x86_64_v1:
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
	mov	rcx, rsi
	and	rcx, -4
	movzx	eax, dl
	movd	xmm1, eax
	punpcklbw	xmm1, xmm1
	pxor	xmm0, xmm0
	xor	eax, eax
	movdqa	xmm3, xmmword ptr [rip + .LCPI1_0]
	pxor	xmm2, xmm2
	.p2align	4
.LBB1_6:
	movzx	r8d, word ptr [rdi + rax]
	movd	xmm4, r8d
	movzx	r8d, word ptr [rdi + rax + 2]
	movd	xmm5, r8d
	pcmpeqb	xmm4, xmm1
	punpcklbw	xmm4, xmm4
	punpcklwd	xmm4, xmm4
	pshufd	xmm4, xmm4, 212
	pand	xmm4, xmm3
	paddq	xmm2, xmm4
	pcmpeqb	xmm5, xmm1
	punpcklbw	xmm5, xmm5
	punpcklwd	xmm5, xmm5
	pshufd	xmm4, xmm5, 212
	pand	xmm4, xmm3
	paddq	xmm0, xmm4
	add	rax, 4
	cmp	rcx, rax
	jne	.LBB1_6
	paddq	xmm0, xmm2
	pshufd	xmm1, xmm0, 238
	paddq	xmm1, xmm0
	movq	rax, xmm1
	jmp	.LBB1_8
.LBB1_4:
	xor	r8d, r8d
	cmp	byte ptr [rdi + rcx], dl
	sete	r8b
	add	rax, r8
	inc	rcx
.LBB1_8:
	cmp	rsi, rcx
	jne	.LBB1_4
	ret
.Lfunc_end1:
	.size	aa_count_byte_x86_64_v1, .Lfunc_end1-aa_count_byte_x86_64_v1
	.cfi_endproc

	.ident	"rustc version 1.100.1 (20ddd0171 2026-11-25)"
	.section	".note.GNU-stack","",@progbits
