AA_FUNC
    mov r10, ARG0
    mov r11, ARG1
    movzx eax, ARG2b
    vmovd xmm0, eax
    vpbroadcastb ymm0, xmm0
    vpxor xmm3, xmm3, xmm3
    vpxor xmm4, xmm4, xmm4
    xor eax, eax
AA_LBL(outer):
    cmp r11, 128
    jb AA_LBL(single)
    mov ARG0, r11
    shr ARG0, 7
    mov ARG1d, 63
    cmp ARG0, ARG1
    cmova ARG0, ARG1
    vpxor xmm2, xmm2, xmm2
AA_LBL(inner):
    vpcmpeqb ymm1, ymm0, [r10]
    vpsubb ymm2, ymm2, ymm1
    vpcmpeqb ymm1, ymm0, [r10 + 32]
    vpsubb ymm2, ymm2, ymm1
    vpcmpeqb ymm1, ymm0, [r10 + 64]
    vpsubb ymm2, ymm2, ymm1
    vpcmpeqb ymm1, ymm0, [r10 + 96]
    vpsubb ymm2, ymm2, ymm1
    add r10, 128
    sub r11, 128
    dec ARG0
    jnz AA_LBL(inner)
    vpsadbw ymm2, ymm2, ymm3
    vpaddq ymm4, ymm4, ymm2
    jmp AA_LBL(outer)
AA_LBL(single):
    cmp r11, 32
    jb AA_LBL(tail)
    vpcmpeqb ymm1, ymm0, [r10]
    vpxor xmm2, xmm2, xmm2
    vpsubb ymm2, ymm2, ymm1
    vpsadbw ymm2, ymm2, ymm3
    vpaddq ymm4, ymm4, ymm2
    add r10, 32
    sub r11, 32
    jmp AA_LBL(single)
AA_LBL(tail):
    test r11, r11
    jz AA_LBL(done)
AA_LBL(scalar):
    xor ARG0d, ARG0d
    cmp byte ptr [r10], ARG2b
    sete ARG0b
    add rax, ARG0
    inc r10
    dec r11
    jnz AA_LBL(scalar)
AA_LBL(done):
    vextracti128 xmm1, ymm4, 1
    vpaddq xmm4, xmm4, xmm1
    vpshufd xmm1, xmm4, 0xee
    vpaddq xmm4, xmm4, xmm1
    vmovq ARG1, xmm4
    add rax, ARG1
    vzeroupper
    ret
AA_ENDFUNC
