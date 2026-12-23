use aa_core::{Arch, Contract, RawContract};

use super::{Verdict, prove};

const SUM: &str = "name = \"sum\"\nlang = \"c\"\nsource = \"s.c\"\nfunction = \"sum\"\nreturns = \"u64\"\n[[param]]\nname = \"p\"\ntype = \"ptr<u8>\"\nlen = \"n\"\n[[param]]\nname = \"n\"\ntype = \"usize\"\n";

pub(super) fn contract() -> Contract {
    Contract::try_from(toml::from_str::<RawContract>(SUM).expect("parses")).expect("valid")
}

pub(super) const X86_SCALAR: &str = "
k:
    xor eax, eax
    test rsi, rsi
    je .Ldone
.Lloop:
    movzx ecx, byte ptr [rdi]
    add rax, rcx
    inc rdi
    dec rsi
    jne .Lloop
.Ldone:
    ret
";

const X86_TWO_AT_A_TIME: &str = "
k:
    xor eax, eax
.Lpairs:
    cmp rsi, 2
    jb .Ltail
    movzx ecx, byte ptr [rdi]
    movzx edx, byte ptr [rdi + 1]
    add rax, rdx
    add rax, rcx
    add rdi, 2
    sub rsi, 2
    jmp .Lpairs
.Ltail:
    test rsi, rsi
    je .Ldone
    movzx ecx, byte ptr [rdi]
    add rax, rcx
.Ldone:
    ret
";

pub(super) fn verdict(arch: Arch, seed: &str, kernel: &str) -> Verdict {
    prove(&contract(), arch, seed, kernel, 12)
}

#[test]
fn unrolled_sum_is_proved_equal_to_scalar_sum() {
    assert!(matches!(verdict(Arch::X86_64, X86_SCALAR, X86_TWO_AT_A_TIME), Verdict::Proved { .. }));
}

#[test]
fn dropped_tail_is_a_counterexample() {
    let broken = X86_TWO_AT_A_TIME.replace("    add rax, rcx\n.Ldone:", ".Ldone:");
    assert!(matches!(
        verdict(Arch::X86_64, X86_SCALAR, &broken),
        Verdict::Counterexample(super::Witness { length: 1, .. })
    ));
}

#[test]
fn reading_one_pair_too_far_is_a_memory_fault() {
    let broken = X86_TWO_AT_A_TIME.replace("cmp rsi, 2\n    jb .Ltail", "cmp rsi, 1\n    jb .Ltail");
    assert!(matches!(verdict(Arch::X86_64, X86_SCALAR, &broken), Verdict::Fault { length: 1, .. }));
}

#[test]
fn clobbering_a_callee_saved_register_is_an_abi_violation() {
    let broken = X86_TWO_AT_A_TIME.replace("    xor eax, eax", "    xor eax, eax\n    xor ebx, ebx");
    assert!(matches!(verdict(Arch::X86_64, X86_SCALAR, &broken), Verdict::Abi { .. }));
}

pub(super) const A64_SCALAR: &str = "
k:
    mov x9, #0
    cbz x1, .Ldone
.Lloop:
    ldrb w10, [x0], #1
    add x9, x9, x10
    subs x1, x1, #1
    b.ne .Lloop
.Ldone:
    mov x0, x9
    ret
";

const A64_WIDENED: &str = "
k:
    mov x9, #0
    cbz x1, .Ldone
.Lloop:
    ldrb w10, [x0], #1
    add x9, x9, w10, uxtb
    sub x1, x1, #1
    cbnz x1, .Lloop
.Ldone:
    mov x0, x9
    ret
";

#[test]
fn aarch64_extended_register_add_is_proved() {
    assert!(matches!(verdict(Arch::Aarch64, A64_SCALAR, A64_WIDENED), Verdict::Proved { .. }));
}

#[test]
fn lean_certificate_states_each_case_over_unnormalized_terms() {
    let cert = super::certificate(&contract(), Arch::X86_64, X86_SCALAR, X86_TWO_AT_A_TIME, 3).expect("builds");
    assert_eq!(cert.cases, 24);
    assert!(cert.text.contains("theorem length_3_align_0"));
}

pub(super) const X86_NONZERO: &str = "
k:
    xor eax, eax
    test rsi, rsi
    je .Ldone
.Lloop:
    cmp byte ptr [rdi], 0
    setne cl
    movzx ecx, cl
    add rax, rcx
    inc rdi
    dec rsi
    jne .Lloop
.Ldone:
    ret
";

const X86_INDEXED: &str = "
k:
    xor eax, eax
    xor edx, edx
.Lloop:
    cmp rdx, rsi
    jae .Ldone
    movzx ecx, byte ptr [rdi + 1*rdx]
    add rax, rcx
    inc rdx
    jmp .Lloop
.Ldone:
    ret
";

#[test]
fn scale_first_index_is_honored() {
    assert!(matches!(verdict(Arch::X86_64, X86_SCALAR, X86_INDEXED), Verdict::Proved { .. }));
    let doubled = X86_INDEXED.replace("1*rdx", "2*rdx");
    assert!(matches!(verdict(Arch::X86_64, X86_SCALAR, &doubled), Verdict::Fault { length: 2, .. }));
}

const X86_BRANCHY_NONZERO: &str = "
k:
    xor eax, eax
    test rsi, rsi
    je .Ldone
.Lloop:
    cmp byte ptr [rdi], 0
    je .Lskip
    inc rax
.Lskip:
    inc rdi
    dec rsi
    jne .Lloop
.Ldone:
    ret
";

#[test]
fn data_dependent_branches_merge_instead_of_exploding() {
    assert!(matches!(verdict(Arch::X86_64, X86_NONZERO, X86_BRANCHY_NONZERO), Verdict::Proved { .. }));
    let wrong = X86_BRANCHY_NONZERO.replace("je .Lskip", "jne .Lskip");
    assert!(matches!(verdict(Arch::X86_64, X86_NONZERO, &wrong), Verdict::Counterexample(_)));
}

#[test]
fn loops_are_memory_safe_for_every_length() {
    let proved = |arch, k: &str| matches!(super::unbounded(&contract(), arch, k), super::Unbounded::Proved { .. });
    assert!(proved(Arch::X86_64, X86_TWO_AT_A_TIME));
    assert!(proved(Arch::Aarch64, A64_WIDENED));
    let over = X86_TWO_AT_A_TIME.replace("cmp rsi, 2\n    jb .Ltail", "cmp rsi, 1\n    jb .Ltail");
    assert!(!proved(Arch::X86_64, &over));
}
