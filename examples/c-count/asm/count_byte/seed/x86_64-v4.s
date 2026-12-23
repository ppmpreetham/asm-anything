AA_FUNC
    test	rsi, rsi
    je	AA_LBL(BB0_1)
    cmp	rsi, 4
    jae	AA_LBL(BB0_5)
    xor	ecx, ecx
    xor	eax, eax
    jmp	AA_LBL(BB0_4)
AA_LBL(BB0_1):
    xor	eax, eax
    ret
AA_LBL(BB0_5):
    cmp	rsi, 16
    jae	AA_LBL(BB0_7)
    xor	ecx, ecx
    xor	eax, eax
    jmp	AA_LBL(BB0_11)
AA_LBL(BB0_7):
    mov	rcx, rsi
    and	rcx, -16
    vpbroadcastb	xmm1, edx
    vpxor	xmm0, xmm0, xmm0
    xor	eax, eax
    vpxor	xmm2, xmm2, xmm2
    vpxor	xmm3, xmm3, xmm3
    vpxor	xmm4, xmm4, xmm4
    .p2align	4
AA_LBL(BB0_8):
    vmovd	xmm5, dword ptr [rdi + rax]
    vmovd	xmm6, dword ptr [rdi + rax + 4]
    vmovd	xmm7, dword ptr [rdi + rax + 8]
    vmovd	xmm8, dword ptr [rdi + rax + 12]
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
    jne	AA_LBL(BB0_8)
    vpaddq	ymm0, ymm2, ymm0
    vpaddq	ymm1, ymm4, ymm3
    vpaddq	ymm0, ymm1, ymm0
    vextracti128	xmm1, ymm0, 1
    vpaddq	xmm0, xmm0, xmm1
    vpshufd	xmm1, xmm0, 238
    vpaddq	xmm0, xmm0, xmm1
    vmovq	rax, xmm0
    cmp	rsi, rcx
    je	AA_LBL(BB0_15)
    test	sil, 12
    je	AA_LBL(BB0_4)
AA_LBL(BB0_11):
    mov	r8, rcx
    mov	rcx, rsi
    and	rcx, -4
    vmovq	xmm0, rax
    vpbroadcastb	xmm1, edx
    .p2align	4
AA_LBL(BB0_12):
    vmovd	xmm2, dword ptr [rdi + r8]
    vpcmpeqb	k0, xmm2, xmm1
    vpmovm2q	ymm2, k0
    vpsubq	ymm0, ymm0, ymm2
    add	r8, 4
    cmp	rcx, r8
    jne	AA_LBL(BB0_12)
    vextracti128	xmm1, ymm0, 1
    vpaddq	xmm0, xmm0, xmm1
    vpshufd	xmm1, xmm0, 238
    vpaddq	xmm0, xmm0, xmm1
    vmovq	rax, xmm0
    jmp	AA_LBL(BB0_14)
AA_LBL(BB0_4):
    xor	r8d, r8d
    cmp	byte ptr [rdi + rcx], dl
    sete	r8b
    add	rax, r8
    inc	rcx
AA_LBL(BB0_14):
    cmp	rsi, rcx
    jne	AA_LBL(BB0_4)
AA_LBL(BB0_15):
    vzeroupper
    ret
AA_ENDFUNC
