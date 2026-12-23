use aa_core::Abi;

use super::{Output, expand};
use crate::snap_expand;

#[test]
fn x86_flavors() {
    let src = indoc::indoc! {"
        AA_FUNC
            mov rax, ARG0 // first
            mov ARG1d, 1
        #if AA_COFF
            nop
        #endif
            vmovdqu ymm0, [rip + AA_LBL(mask)]
            vzeroupper
            ret
        AA_ENDFUNC
        AA_RODATA
        AA_ALIGN 5
        AA_LBL(mask):
            .byte 1, 2
    "};
    snap_expand!(src, Abi::SysvCoff, Output::Asm);
    snap_expand!(src, Abi::SysvElf, Output::Asm);
    snap_expand!(src, Abi::SysvMacho, Output::Asm);
}

#[test]
fn aarch64_typed() {
    let src = indoc::indoc! {"
        #: fn aa_k [p, n]
        #:   in x0: int(p), x1: int(n)
        AA_FUNC
            AA_ADR x9, AA_LBL(t)
        .Lloop:  #: inv [k] x1: int(k) decreases k
            subs x1, x1, #1
            b.ne .Lloop
            ret
        AA_ENDFUNC
    "};
    snap_expand!(src, Abi::A64Elf, Output::Typed);
    snap_expand!(src, Abi::A64Macho, Output::Asm);
}

#[test]
fn rejects_two_functions() {
    assert!(expand("AA_FUNC\nAA_ENDFUNC\nAA_FUNC\nAA_ENDFUNC\n", Abi::SysvCoff, "k", Output::Asm).is_err());
}
