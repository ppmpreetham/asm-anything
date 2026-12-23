AA_FUNC
    test	rdx, rdx
    je	AA_LBL(BB0_19)
    cmp	rdx, 4
    jb	AA_LBL(BB0_2)
    lea	rax, [rdi + 4*rdx]
    lea	rcx, [rsi + 4*rdx]
    cmp	rdi, rcx
    setb	cl
    cmp	rsi, rax
    setb	al
    test	cl, al
    je	AA_LBL(BB0_5)
AA_LBL(BB0_2):
    xor	eax, eax
AA_LBL(BB0_14):
    mov	r8, rdx
    mov	rcx, rax
    and	r8, 3
    je	AA_LBL(BB0_17)
    mov	rcx, rax
    .p2align	4
AA_LBL(BB0_16):
    vmulss	xmm1, xmm0, dword ptr [rsi + 4*rcx]
    vaddss	xmm1, xmm1, dword ptr [rdi + 4*rcx]
    vmovss	dword ptr [rdi + 4*rcx], xmm1
    inc	rcx
    dec	r8
    jne	AA_LBL(BB0_16)
AA_LBL(BB0_17):
    sub	rax, rdx
    cmp	rax, -4
    ja	AA_LBL(BB0_19)
    .p2align	4
AA_LBL(BB0_18):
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
    jne	AA_LBL(BB0_18)
AA_LBL(BB0_19):
    vzeroupper
    ret
AA_LBL(BB0_5):
    cmp	rdx, 32
    jae	AA_LBL(BB0_7)
    xor	eax, eax
    jmp	AA_LBL(BB0_11)
AA_LBL(BB0_7):
    mov	rax, rdx
    and	rax, -32
    vbroadcastss	ymm1, xmm0
    xor	ecx, ecx
    .p2align	4
AA_LBL(BB0_8):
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
    jne	AA_LBL(BB0_8)
    cmp	rdx, rax
    je	AA_LBL(BB0_19)
    test	dl, 28
    je	AA_LBL(BB0_14)
AA_LBL(BB0_11):
    mov	rcx, rax
    mov	rax, rdx
    and	rax, -4
    vbroadcastss	xmm1, xmm0
    .p2align	4
AA_LBL(BB0_12):
    vmulps	xmm2, xmm1, xmmword ptr [rsi + 4*rcx]
    vaddps	xmm2, xmm2, xmmword ptr [rdi + 4*rcx]
    vmovups	xmmword ptr [rdi + 4*rcx], xmm2
    add	rcx, 4
    cmp	rax, rcx
    jne	AA_LBL(BB0_12)
    cmp	rdx, rax
    je	AA_LBL(BB0_19)
    jmp	AA_LBL(BB0_14)
AA_ENDFUNC
