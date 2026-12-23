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
    cmp	rsi, 16
    jae	AA_LBL(BB1_7)
    xor	ecx, ecx
    xor	eax, eax
    jmp	AA_LBL(BB1_11)
AA_LBL(BB1_7):
    mov	rcx, rsi
    and	rcx, -16
    vmovd	xmm0, edx
    vpbroadcastb	xmm1, xmm0
    vpxor	xmm0, xmm0, xmm0
    vpbroadcastq	ymm2, qword ptr [rip + AA_LBL(CPI1_0)]
    xor	eax, eax
    vpxor	xmm3, xmm3, xmm3
    vpxor	xmm4, xmm4, xmm4
    vpxor	xmm5, xmm5, xmm5
    .p2align	4
AA_LBL(BB1_8):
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
    jne	AA_LBL(BB1_8)
    vpaddq	ymm0, ymm3, ymm0
    vpaddq	ymm0, ymm4, ymm0
    vpaddq	ymm0, ymm5, ymm0
    vextracti128	xmm1, ymm0, 1
    vpaddq	xmm0, xmm0, xmm1
    vpshufd	xmm1, xmm0, 238
    vpaddq	xmm0, xmm0, xmm1
    vmovq	rax, xmm0
    cmp	rsi, rcx
    je	AA_LBL(BB1_15)
    test	sil, 12
    je	AA_LBL(BB1_4)
AA_LBL(BB1_11):
    mov	r8, rcx
    mov	rcx, rsi
    and	rcx, -4
    vmovq	xmm0, rax
    vmovd	xmm1, edx
    vpbroadcastb	xmm1, xmm1
    vpbroadcastq	ymm2, qword ptr [rip + AA_LBL(CPI1_0)]
    .p2align	4
AA_LBL(BB1_12):
    vmovd	xmm3, dword ptr [rdi + r8]
    vpcmpeqb	xmm3, xmm3, xmm1
    vpmovzxbq	ymm3, xmm3
    vpand	ymm3, ymm3, ymm2
    vpaddq	ymm0, ymm0, ymm3
    add	r8, 4
    cmp	rcx, r8
    jne	AA_LBL(BB1_12)
    vextracti128	xmm1, ymm0, 1
    vpaddq	xmm0, xmm0, xmm1
    vpshufd	xmm1, xmm0, 238
    vpaddq	xmm0, xmm0, xmm1
    vmovq	rax, xmm0
    jmp	AA_LBL(BB1_14)
AA_LBL(BB1_4):
    xor	r8d, r8d
    cmp	byte ptr [rdi + rcx], dl
    sete	r8b
    add	rax, r8
    inc	rcx
AA_LBL(BB1_14):
    cmp	rsi, rcx
    jne	AA_LBL(BB1_4)
AA_LBL(BB1_15):
    vzeroupper
    ret
AA_ENDFUNC
AA_RODATA
AA_ALIGN 3
AA_LBL(CPI0_0):
    .quad	1
AA_ALIGN 3
AA_LBL(CPI1_0):
    .quad	1
