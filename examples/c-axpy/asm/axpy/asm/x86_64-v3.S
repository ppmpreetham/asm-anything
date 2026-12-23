AA_FUNC
    vbroadcastss ymm0, xmm0
AA_LBL(pair):
    cmp ARG2, 16
    jb AA_LBL(single)
    vmulps ymm1, ymm0, ymmword ptr [ARG1]
    vmulps ymm2, ymm0, ymmword ptr [ARG1 + 32]
    vaddps ymm1, ymm1, ymmword ptr [ARG0]
    vaddps ymm2, ymm2, ymmword ptr [ARG0 + 32]
    vmovups ymmword ptr [ARG0], ymm1
    vmovups ymmword ptr [ARG0 + 32], ymm2
    add ARG1, 64
    add ARG0, 64
    sub ARG2, 16
    jmp AA_LBL(pair)
AA_LBL(single):
    cmp ARG2, 8
    jb AA_LBL(tail)
    vmulps ymm1, ymm0, ymmword ptr [ARG1]
    vaddps ymm1, ymm1, ymmword ptr [ARG0]
    vmovups ymmword ptr [ARG0], ymm1
    add ARG1, 32
    add ARG0, 32
    sub ARG2, 8
AA_LBL(tail):
    test ARG2, ARG2
    je AA_LBL(done)
AA_LBL(one):
    vmulss xmm1, xmm0, dword ptr [ARG1]
    vaddss xmm1, xmm1, dword ptr [ARG0]
    vmovss dword ptr [ARG0], xmm1
    add ARG1, 4
    add ARG0, 4
    dec ARG2
    jne AA_LBL(one)
AA_LBL(done):
    vzeroupper
    ret
AA_ENDFUNC
