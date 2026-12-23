AA_FUNC
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    sub rsp, 8
    mov rbx, 0x5aa5000000000000
    mov rbp, 0x5aa5000000000001
    mov r12, 0x5aa5000000000004
    mov r13, 0x5aa5000000000005
    mov r14, 0x5aa5000000000006
    mov r15, 0x5aa5000000000007
    mov rax, [rip + AA_SYM(aa_check_target)]
    call rax
    xor r10d, r10d
    mov r11, 0x5aa5000000000000
    xor r11, rbx
    neg r11
    sbb r11, r11
    and r11, 0x1
    or r10, r11
    mov r11, 0x5aa5000000000001
    xor r11, rbp
    neg r11
    sbb r11, r11
    and r11, 0x2
    or r10, r11
    mov r11, 0x5aa5000000000004
    xor r11, r12
    neg r11
    sbb r11, r11
    and r11, 0x10
    or r10, r11
    mov r11, 0x5aa5000000000005
    xor r11, r13
    neg r11
    sbb r11, r11
    and r11, 0x20
    or r10, r11
    mov r11, 0x5aa5000000000006
    xor r11, r14
    neg r11
    sbb r11, r11
    and r11, 0x40
    or r10, r11
    mov r11, 0x5aa5000000000007
    xor r11, r15
    neg r11
    sbb r11, r11
    and r11, 0x80
    or r10, r11
    mov [rip + AA_SYM(aa_check_clobbered)], r10
    add rsp, 8
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
AA_ENDFUNC
