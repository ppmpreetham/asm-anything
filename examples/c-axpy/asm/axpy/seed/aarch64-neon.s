AA_FUNC
    cbz	x2, AA_LBL(BB0_7)
    cmp	x2, #8
    b.lo	AA_LBL(BB0_4)
    lsl	x8, x2, #2
    add	x9, x1, x8
    cmp	x0, x9
    b.hs	AA_LBL(BB0_8)
    add	x8, x0, x8
    cmp	x1, x8
    b.hs	AA_LBL(BB0_8)
AA_LBL(BB0_4):
    mov	x8, xzr
AA_LBL(BB0_5):
    lsl	x10, x8, #2
    sub	x8, x2, x8
    add	x9, x1, x10
    add	x10, x0, x10
AA_LBL(BB0_6):
    ldr	s1, [x9], #4
    ldr	s2, [x10]
    subs	x8, x8, #1
    fmul	s1, s0, s1
    fadd	s1, s1, s2
    str	s1, [x10], #4
    b.ne	AA_LBL(BB0_6)
AA_LBL(BB0_7):
    ret
AA_LBL(BB0_8):
    and	x8, x2, #0xfffffffffffffff8
    add	x9, x0, #16
    add	x10, x1, #16
    and	x11, x2, #0xfffffffffffffff8
AA_LBL(BB0_9):
    ldp	q1, q2, [x10, #-16]
    subs	x11, x11, #8
    ldp	q3, q4, [x9, #-16]
    add	x10, x10, #32
    fmul	v1.4s, v1.4s, v0.s[0]
    fmul	v2.4s, v2.4s, v0.s[0]
    fadd	v1.4s, v1.4s, v3.4s
    fadd	v2.4s, v2.4s, v4.4s
    stp	q1, q2, [x9, #-16]
    add	x9, x9, #32
    b.ne	AA_LBL(BB0_9)
    cmp	x2, x8
    b.eq	AA_LBL(BB0_7)
    b	AA_LBL(BB0_5)
AA_ENDFUNC
