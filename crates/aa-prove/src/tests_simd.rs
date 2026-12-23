use aa_core::{Arch, Contract, RawContract};

use super::tests::{A64_SCALAR, X86_NONZERO, X86_SCALAR, verdict};
use super::{Verdict, prove};

const AVX512_NONZERO: &str = "
k:
    mov rcx, -1
    bzhi rcx, rcx, rsi
    kmovq k1, rcx
    vmovdqu8 zmm1 {k1} {z}, zmmword ptr [rdi]
    vptestmb k2 {k1}, zmm1, zmm1
    kmovq rax, k2
    popcnt rax, rax
    vzeroupper
    ret
";

#[test]
fn avx512_masked_tail_is_proved() {
    assert!(matches!(verdict(Arch::X86_64, X86_NONZERO, AVX512_NONZERO), Verdict::Proved { .. }));
}

#[test]
fn avx512_load_without_mask_is_a_memory_fault() {
    let broken = AVX512_NONZERO.replace("zmm1 {k1} {z}, zmmword", "zmm1, zmmword");
    assert!(matches!(verdict(Arch::X86_64, X86_NONZERO, &broken), Verdict::Fault { length: 0, .. }));
}

const AVX512_MASKED_SUM: &str = "
k:
    mov rcx, -1
    bzhi rcx, rcx, rsi
    kmovq k1, rcx
    vmovdqu8 xmm2 {k1} {z}, xmmword ptr [rdi]
    vpcmpeqb xmm1, xmm1, xmm1
    vpxor xmm0, xmm0, xmm0
    vpaddb xmm1 {k1} {z}, xmm2, xmm0
    vpsadbw xmm1, xmm1, xmm0
    vpunpckhqdq xmm3, xmm1, xmm1
    vpaddq xmm1, xmm1, xmm3
    vmovq rax, xmm1
    ret
";

#[test]
fn avx512_zero_masked_add_is_proved() {
    assert!(matches!(verdict(Arch::X86_64, X86_SCALAR, AVX512_MASKED_SUM), Verdict::Proved { .. }));
}

#[test]
fn avx512_merge_masking_keeps_stale_lanes() {
    let broken = AVX512_MASKED_SUM.replace("vpaddb xmm1 {k1} {z}", "vpaddb xmm1 {k1}");
    assert!(matches!(verdict(Arch::X86_64, X86_SCALAR, &broken), Verdict::Counterexample(_)));
}

const AXPY: &str = "name = \"axpy\"\nlang = \"c\"\nsource = \"s.c\"\nfunction = \"axpy\"\nreturns = \"void\"\n[[param]]\nname = \"y\"\ntype = \"ptr<f32>\"\naccess = \"rw\"\nlen = \"n\"\n[[param]]\nname = \"x\"\ntype = \"ptr<f32>\"\naccess = \"ro\"\nlen = \"n\"\n[[param]]\nname = \"n\"\ntype = \"usize\"\n[[param]]\nname = \"a\"\ntype = \"f32\"\n";

const AXPY_SCALAR: &str = "
k:
    test rdx, rdx
    je .Ldone
.Lloop:
    movss xmm1, dword ptr [rsi]
    mulss xmm1, xmm0
    addss xmm1, dword ptr [rdi]
    movss dword ptr [rdi], xmm1
    add rsi, 4
    add rdi, 4
    dec rdx
    jne .Lloop
.Ldone:
    ret
";

const AXPY_SSE: &str = "
k:
    shufps xmm0, xmm0, 0
.Lquad:
    cmp rdx, 4
    jb .Ltail
    movups xmm1, xmmword ptr [rsi]
    mulps xmm1, xmm0
    movups xmm2, xmmword ptr [rdi]
    addps xmm1, xmm2
    movups xmmword ptr [rdi], xmm1
    add rsi, 16
    add rdi, 16
    sub rdx, 4
    jmp .Lquad
.Ltail:
    test rdx, rdx
    je .Ldone
.Lone:
    movss xmm1, dword ptr [rsi]
    mulss xmm1, xmm0
    addss xmm1, dword ptr [rdi]
    movss dword ptr [rdi], xmm1
    add rsi, 4
    add rdi, 4
    dec rdx
    jne .Lone
.Ldone:
    ret
";

fn axpy(kernel: &str) -> Verdict {
    let c = Contract::try_from(toml::from_str::<RawContract>(AXPY).expect("parses")).expect("valid");
    prove(&c, Arch::X86_64, AXPY_SCALAR, kernel, 9)
}

#[test]
fn vectorized_float_map_is_proved() {
    assert!(matches!(axpy(AXPY_SSE), Verdict::Proved { .. }));
}

#[test]
fn fused_multiply_add_is_not_the_same_as_mul_then_add() {
    let fused = AXPY_SSE.replace(
        "    mulps xmm1, xmm0\n    movups xmm2, xmmword ptr [rdi]\n    addps xmm1, xmm2\n",
        "    movups xmm2, xmmword ptr [rdi]\n    vfmadd213ps xmm1, xmm0, xmm2\n",
    );
    assert!(matches!(axpy(&fused), Verdict::Counterexample(_)));
}

const A64_AXPY_SCALAR: &str = "
k:
    cbz x2, .Ldone
.Lloop:
    ldr s1, [x1], #4
    ldr s2, [x0]
    fmul s1, s1, s0
    fadd s1, s1, s2
    str s1, [x0], #4
    subs x2, x2, #1
    b.ne .Lloop
.Ldone:
    ret
";

const A64_AXPY_NEON: &str = "
k:
    dup v3.4s, v0.s[0]
.Lquad:
    cmp x2, #4
    b.lo .Ltail
    ldr q1, [x1], #16
    ldr q2, [x0]
    fmul v1.4s, v1.4s, v3.4s
    fadd v1.4s, v1.4s, v2.4s
    str q1, [x0], #16
    sub x2, x2, #4
    b .Lquad
.Ltail:
    cbz x2, .Ldone
.Lone:
    ldr s1, [x1], #4
    ldr s2, [x0]
    fmul s1, s1, s0
    fadd s1, s1, s2
    str s1, [x0], #4
    subs x2, x2, #1
    b.ne .Lone
.Ldone:
    ret
";

fn a64_axpy(kernel: &str) -> Verdict {
    let c = Contract::try_from(toml::from_str::<RawContract>(AXPY).expect("parses")).expect("valid");
    prove(&c, Arch::Aarch64, A64_AXPY_SCALAR, kernel, 9)
}

#[test]
fn neon_float_map_is_proved() {
    assert!(matches!(a64_axpy(A64_AXPY_NEON), Verdict::Proved { .. }));
}

#[test]
fn neon_fmla_is_not_mul_then_add() {
    let fused = A64_AXPY_NEON.replace(
        "    fmul v1.4s, v1.4s, v3.4s\n    fadd v1.4s, v1.4s, v2.4s\n    str q1,",
        "    fmla v2.4s, v1.4s, v3.4s\n    str q2,",
    );
    assert!(matches!(a64_axpy(&fused), Verdict::Counterexample(_)));
}

const SVE_SUM: &str = "
k:
    mov x9, #0
    mov x8, #0
    whilelo p0.b, x8, x1
    b.none .Ldone
.Lloop:
    ld1b {z0.b}, p0/z, [x0, x8]
    uaddv d1, p0, z0.b
    fmov x10, d1
    add x9, x9, x10
    incb x8
    whilelo p0.b, x8, x1
    b.first .Lloop
.Ldone:
    mov x0, x9
    ret
";

#[test]
fn sve_predicated_loop_is_proved_at_every_vector_length() {
    let v = verdict(Arch::Aarch64, A64_SCALAR, SVE_SUM);
    assert!(matches!(&v, Verdict::Proved { vector_bits, .. } if vector_bits == &[128, 256, 512]), "{v}");
}

#[test]
fn sve_load_without_its_predicate_is_a_memory_fault() {
    let broken = SVE_SUM.replace("ld1b {z0.b}, p0/z", "ptrue p1.b\n    ld1b {z0.b}, p1/z");
    assert!(matches!(verdict(Arch::Aarch64, A64_SCALAR, &broken), Verdict::Fault { .. }));
}

#[test]
fn sve_loop_is_memory_safe_for_every_length_and_vector_length() {
    let c = super::tests::contract();
    let u = super::unbounded(&c, Arch::Aarch64, SVE_SUM);
    assert!(matches!(u, super::Unbounded::Proved { .. }), "{u}");
}

#[test]
fn sve_load_past_the_predicate_is_not_proved_safe() {
    let c = super::tests::contract();
    let broken = SVE_SUM.replace(
        "ld1b {z0.b}, p0/z",
        "ptrue p1.b
    ld1b {z0.b}, p1/z",
    );
    assert!(matches!(super::unbounded(&c, Arch::Aarch64, &broken), super::Unbounded::NotEstablished { .. }));
}

#[test]
fn equalities_and_a_bounded_index_keep_an_access_in_bounds() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let (x0, x8, x1, buf, len) = (t.var(64), t.var(64), t.var(64), t.var(64), t.var(64));
    let ule = |t: &mut Terms, a, b| {
        let g = t.cmp(Cmp::Ult, b, a);
        t.not(g)
    };
    let nb = t.neg(buf);
    let d0 = t.add(x0, nb);
    let z = t.c(0, 64);
    let e0 = t.eq(d0, z);
    let nl = t.neg(len);
    let d1 = t.add(x1, nl);
    let e1 = t.eq(d1, z);
    let one = t.c(1, 64);
    let x8p = t.add(x8, one);
    let g = t.cmp(Cmp::Ult, x8p, x1);
    let lim = t.c(1 << 40, 64);
    let l = ule(&mut t, len, lim);
    let (lo, hi) = (t.c(1 << 32, 64), t.c(1 << 44, 64));
    let (a1, a2) = (ule(&mut t, lo, buf), ule(&mut t, buf, hi));
    let mut pre = t.c(1, 1);
    let b8 = ule(&mut t, x8, len);
    for f in [e0, e1, g, l, a1, a2, b8] {
        pre = t.bits(Bit::And, pre, f);
    }
    let addr = t.add_n(&[x0, x8, one]);
    let end = t.add(addr, one);
    let top = t.add(buf, len);
    let (g1, g2, g3) = (ule(&mut t, buf, addr), ule(&mut t, addr, top), ule(&mut t, end, top));
    let mut s = Scratch::default();
    assert!([g1, g2, g3].into_iter().all(|g| entails(&t, &mut s, pre, g)));
}

#[test]
fn neon_immediate_bic_and_orr_are_modelled() {
    let kernel = A64_SCALAR.replace(
        "    mov x9, #0\n",
        "    mov x9, #0\n    movi v1.16b, #0xff\n    bic v1.8h, #0xff, lsl #8\n    orr v1.4s, #0x1\n",
    );
    let v = verdict(Arch::Aarch64, A64_SCALAR, &kernel);
    assert!(matches!(v, Verdict::Proved { .. }), "{v:?}");
}
