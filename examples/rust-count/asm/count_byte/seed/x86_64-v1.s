AA_FUNC
    test	rsi, rsi
    je	AA_LBL(BB1_1)
    cmp	rsi, 4
    jae	AA_LBL(BB1_5)
    xor	ecx, ecx
    xor	eax, eax
    jmp	AA_LBL(BB1_4)
AA_LBL(BB1_1):
    xor	eax, eax
    ret
AA_LBL(BB1_5):
    mov	rcx, rsi
    and	rcx, -4
    movzx	eax, dl
    movd	xmm1, eax
    punpcklbw	xmm1, xmm1
    pxor	xmm0, xmm0
    xor	eax, eax
    movdqa	xmm3, xmmword ptr [rip + AA_LBL(CPI1_0)]
    pxor	xmm2, xmm2
    .p2align	4
AA_LBL(BB1_6):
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
    jne	AA_LBL(BB1_6)
    paddq	xmm0, xmm2
    pshufd	xmm1, xmm0, 238
    paddq	xmm1, xmm0
    movq	rax, xmm1
    jmp	AA_LBL(BB1_8)
AA_LBL(BB1_4):
    xor	r8d, r8d
    cmp	byte ptr [rdi + rcx], dl
    sete	r8b
    add	rax, r8
    inc	rcx
AA_LBL(BB1_8):
    cmp	rsi, rcx
    jne	AA_LBL(BB1_4)
    ret
AA_ENDFUNC
AA_RODATA
AA_ALIGN 4
AA_LBL(CPI0_0):
    .quad	1
    .quad	1
AA_ALIGN 4
AA_LBL(CPI1_0):
    .quad	1
    .quad	1
