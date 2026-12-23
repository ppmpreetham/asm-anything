AA_FUNC
    stp x29, x30, [sp, #-176]!
    mov x29, sp
    stp x19, x20, [sp, #16]
    stp x21, x22, [sp, #32]
    stp x23, x24, [sp, #48]
    stp x25, x26, [sp, #64]
    stp x27, x28, [sp, #80]
    stp d8, d9, [sp, #96]
    stp d10, d11, [sp, #112]
    stp d12, d13, [sp, #128]
    stp d14, d15, [sp, #144]
    mov x19, #0x1913
    mov x20, #0x2014
    mov x21, #0x2115
    mov x22, #0x2216
    mov x23, #0x2317
    mov x24, #0x2418
    mov x25, #0x2519
    mov x26, #0x261a
    mov x27, #0x271b
    mov x28, #0x281c
    mov x16, #0x0808
    fmov d8, x16
    mov x16, #0x0909
    fmov d9, x16
    mov x16, #0x1010
    fmov d10, x16
    mov x16, #0x1111
    fmov d11, x16
    mov x16, #0x1212
    fmov d12, x16
    mov x16, #0x1313
    fmov d13, x16
    mov x16, #0x1414
    fmov d14, x16
    mov x16, #0x1515
    fmov d15, x16
    AA_ADR x16, AA_SYM(aa_check_target)
    ldr x16, [x16]
    blr x16
    mov x9, #0
    mov x10, #0x1913
    cmp x19, x10
    cset x11, ne
    orr x9, x9, x11
    mov x10, #0x2014
    cmp x20, x10
    cset x11, ne
    orr x9, x9, x11, lsl #1
    mov x10, #0x2115
    cmp x21, x10
    cset x11, ne
    orr x9, x9, x11, lsl #2
    mov x10, #0x2216
    cmp x22, x10
    cset x11, ne
    orr x9, x9, x11, lsl #3
    mov x10, #0x2317
    cmp x23, x10
    cset x11, ne
    orr x9, x9, x11, lsl #4
    mov x10, #0x2418
    cmp x24, x10
    cset x11, ne
    orr x9, x9, x11, lsl #5
    mov x10, #0x2519
    cmp x25, x10
    cset x11, ne
    orr x9, x9, x11, lsl #6
    mov x10, #0x261a
    cmp x26, x10
    cset x11, ne
    orr x9, x9, x11, lsl #7
    mov x10, #0x271b
    cmp x27, x10
    cset x11, ne
    orr x9, x9, x11, lsl #8
    mov x10, #0x281c
    cmp x28, x10
    cset x11, ne
    orr x9, x9, x11, lsl #9
    fmov x10, d8
    mov x12, #0x0808
    cmp x10, x12
    cset x11, ne
    orr x9, x9, x11, lsl #10
    fmov x10, d9
    mov x12, #0x0909
    cmp x10, x12
    cset x11, ne
    orr x9, x9, x11, lsl #11
    fmov x10, d10
    mov x12, #0x1010
    cmp x10, x12
    cset x11, ne
    orr x9, x9, x11, lsl #12
    fmov x10, d11
    mov x12, #0x1111
    cmp x10, x12
    cset x11, ne
    orr x9, x9, x11, lsl #13
    fmov x10, d12
    mov x12, #0x1212
    cmp x10, x12
    cset x11, ne
    orr x9, x9, x11, lsl #14
    fmov x10, d13
    mov x12, #0x1313
    cmp x10, x12
    cset x11, ne
    orr x9, x9, x11, lsl #15
    fmov x10, d14
    mov x12, #0x1414
    cmp x10, x12
    cset x11, ne
    orr x9, x9, x11, lsl #16
    fmov x10, d15
    mov x12, #0x1515
    cmp x10, x12
    cset x11, ne
    orr x9, x9, x11, lsl #17
    mov x10, sp
    cmp x29, x10
    cset x11, ne
    orr x9, x9, x11, lsl #18
    AA_ADR x10, AA_SYM(aa_check_clobbered)
    str x9, [x10]
    ldp d14, d15, [sp, #144]
    ldp d12, d13, [sp, #128]
    ldp d10, d11, [sp, #112]
    ldp d8, d9, [sp, #96]
    ldp x27, x28, [sp, #80]
    ldp x25, x26, [sp, #64]
    ldp x23, x24, [sp, #48]
    ldp x21, x22, [sp, #32]
    ldp x19, x20, [sp, #16]
    ldp x29, x30, [sp], #176
    ret
AA_ENDFUNC
