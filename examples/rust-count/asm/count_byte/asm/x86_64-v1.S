AA_FUNC
    mov r10, ARG0
    mov r11, ARG1
    movzx eax, ARG2b
    movd xmm0, eax
    punpcklbw xmm0, xmm0
    punpcklwd xmm0, xmm0
    pshufd xmm0, xmm0, 0
    pxor xmm3, xmm3
    pxor xmm4, xmm4
    xor eax, eax
AA_LBL(outer):
    cmp r11, 16
    jb AA_LBL(tail)
    mov ARG0, r11
    shr ARG0, 4
    mov ARG1d, 255
    cmp ARG0, ARG1
    cmova ARG0, ARG1
    pxor xmm2, xmm2
AA_LBL(inner):
    movdqu xmm1, [r10]
    pcmpeqb xmm1, xmm0
    psubb xmm2, xmm1
    add r10, 16
    sub r11, 16
    dec ARG0
    jnz AA_LBL(inner)
    psadbw xmm2, xmm3
    paddq xmm4, xmm2
    jmp AA_LBL(outer)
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
    pshufd xmm1, xmm4, 0xee
    paddq xmm4, xmm1
    movq ARG1, xmm4
    add rax, ARG1
    ret
AA_ENDFUNC
