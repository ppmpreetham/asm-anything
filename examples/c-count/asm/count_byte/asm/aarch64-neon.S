#: fn aa_count_byte_aarch64_neon [v0, v1]
#:   in     x0: int(v0), x1: int(v1), x2: int
#:   borrow v0 |-> bytes[1*v1] ro
#:   where  0 <= v1 < 2^48
#:   out    x0: int
#:   stack  0
AA_FUNC
    dup v0.16b, w2
    mov x9, #0
AA_LBL(outer):
    cmp x1, #16
    b.lo AA_LBL(tail)
    lsr x10, x1, #4
    mov x11, #255
    cmp x10, x11
    csel x10, x10, x11, lo
    movi v2.16b, #0
AA_LBL(inner):
    ld1 {v1.16b}, [x0], #16
    cmeq v1.16b, v1.16b, v0.16b
    sub v2.16b, v2.16b, v1.16b
    sub x1, x1, #16
    subs x10, x10, #1
    b.ne AA_LBL(inner)
    uaddlv h3, v2.16b
    umov w12, v3.h[0]
    add x9, x9, x12
    b AA_LBL(outer)
AA_LBL(tail):
    cbz x1, AA_LBL(done)
AA_LBL(scalar):
    ldrb w12, [x0], #1
    cmp w12, w2, uxtb
    cinc x9, x9, eq
    subs x1, x1, #1
    b.ne AA_LBL(scalar)
AA_LBL(done):
    mov x0, x9
    ret
AA_ENDFUNC
