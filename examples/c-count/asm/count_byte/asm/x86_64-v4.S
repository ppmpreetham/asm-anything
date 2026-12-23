AA_FUNC
    mov r10, ARG0
    mov r11, ARG1
    movzx eax, ARG2b
    vpbroadcastb zmm0, eax
    xor eax, eax
AA_LBL(pair):
    cmp r11, 128
    jb AA_LBL(single)
    vpcmpeqb k1, zmm0, zmmword ptr [r10]
    vpcmpeqb k2, zmm0, zmmword ptr [r10 + 64]
    kmovq ARG0, k1
    kmovq ARG1, k2
    popcnt ARG0, ARG0
    popcnt ARG1, ARG1
    add rax, ARG0
    add rax, ARG1
    add r10, 128
    sub r11, 128
    jmp AA_LBL(pair)
AA_LBL(single):
    cmp r11, 64
    jb AA_LBL(tail)
    vpcmpeqb k1, zmm0, zmmword ptr [r10]
    kmovq ARG0, k1
    popcnt ARG0, ARG0
    add rax, ARG0
    add r10, 64
    sub r11, 64
AA_LBL(tail):
    test r11, r11
    jz AA_LBL(done)
    mov ARG0, -1
    bzhi ARG0, ARG0, r11
    kmovq k1, ARG0
    vmovdqu8 zmm1 {k1} {z}, zmmword ptr [r10]
    vpcmpeqb k2 {k1}, zmm0, zmm1
    kmovq ARG0, k2
    popcnt ARG0, ARG0
    add rax, ARG0
AA_LBL(done):
    vzeroupper
    ret
AA_ENDFUNC
