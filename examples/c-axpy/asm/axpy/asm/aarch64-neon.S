AA_FUNC
    dup v16.4s, v0.s[0]
AA_LBL(wide):
    cmp x2, #16
    b.lo AA_LBL(quad)
    ldp q1, q2, [x1], #32
    ldp q3, q4, [x1], #32
    ldp q5, q6, [x0]
    ldp q7, q17, [x0, #32]
    fmul v1.4s, v1.4s, v16.4s
    fmul v2.4s, v2.4s, v16.4s
    fmul v3.4s, v3.4s, v16.4s
    fmul v4.4s, v4.4s, v16.4s
    fadd v1.4s, v1.4s, v5.4s
    fadd v2.4s, v2.4s, v6.4s
    fadd v3.4s, v3.4s, v7.4s
    fadd v4.4s, v4.4s, v17.4s
    stp q1, q2, [x0], #32
    stp q3, q4, [x0], #32
    sub x2, x2, #16
    b AA_LBL(wide)
AA_LBL(quad):
    cmp x2, #4
    b.lo AA_LBL(tail)
    ldr q1, [x1], #16
    ldr q2, [x0]
    fmul v1.4s, v16.4s, v1.4s
    fadd v1.4s, v1.4s, v2.4s
    str q1, [x0], #16
    sub x2, x2, #4
    b AA_LBL(quad)
AA_LBL(tail):
    cbz x2, AA_LBL(done)
AA_LBL(one):
    ldr s1, [x1], #4
    ldr s2, [x0]
    fmul s1, s0, s1
    fadd s1, s1, s2
    str s1, [x0], #4
    subs x2, x2, #1
    b.ne AA_LBL(one)
AA_LBL(done):
    ret
AA_ENDFUNC
