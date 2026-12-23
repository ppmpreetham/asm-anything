use aa_core::Arch;

use super::Unbounded;

fn safe(arch: Arch, kernel: &str) -> Unbounded {
    super::unbounded(&super::tests::contract(), arch, kernel)
}

const NEGATIVE_INDEX: &str = "
k:
    mov x9, #0
    and x8, x1, #0xfffffffffffffff8
    cbz x8, .Ldone
    add x12, x0, x9
    add x9, x9, x8
    sub x11, xzr, x8
.Lloop:
    ldr d6, [x12], #8
    adds x11, x11, #8
    b.ne .Lloop
.Ldone:
    mov x0, x9
    ret
";

#[test]
fn a_negative_index_counting_up_to_zero_is_memory_safe() {
    let u = safe(Arch::Aarch64, NEGATIVE_INDEX);
    assert!(matches!(u, Unbounded::Proved { .. }), "{u}");
}

const UNROLLED_CHUNKS: &str = "
k:
    cmp rsi, 32
    jb .Lsmall
    vmovd xmm0, edx
    vpbroadcastb ymm0, xmm0
    vpxor xmm1, xmm1, xmm1
    xor ecx, ecx
    mov eax, 255
    mov r9, rsi
    vpxor xmm2, xmm2, xmm2
    jmp .Lchunk
.Lflush:
    vpsadbw ymm3, ymm3, ymm1
    vpaddq ymm2, ymm3, ymm2
    mov r9, rsi
    sub r9, rcx
    cmp r9, 31
    jbe .Ldone
.Lchunk:
    shr r9, 5
    cmp r9, 255
    cmovae r9, rax
    lea r10, [r9 - 1]
    mov r8d, r9d
    and r8d, 3
    cmp r10, 3
    jae .Lwide
    vpxor xmm3, xmm3, xmm3
    jmp .Lrest
.Lwide:
    and r9d, 252
    vpxor xmm3, xmm3, xmm3
.Lfour:
    vpcmpeqb ymm4, ymm0, ymmword ptr [rdi + rcx]
    vpsubb ymm3, ymm3, ymm4
    vpcmpeqb ymm4, ymm0, ymmword ptr [rdi + rcx + 32]
    vpsubb ymm3, ymm3, ymm4
    vpcmpeqb ymm4, ymm0, ymmword ptr [rdi + rcx + 64]
    vpcmpeqb ymm5, ymm0, ymmword ptr [rdi + rcx + 96]
    vpsubb ymm3, ymm3, ymm4
    vpsubb ymm3, ymm3, ymm5
    sub rcx, -128
    add r9, -4
    jne .Lfour
    test r8, r8
    je .Lflush
.Lrest:
    vpcmpeqb ymm4, ymm0, ymmword ptr [rdi + rcx]
    vpsubb ymm3, ymm3, ymm4
    add rcx, 32
    dec r8
    jne .Lrest
    jmp .Lflush
.Lsmall:
    xor eax, eax
.Ldone:
    ret
";

#[test]
fn unrolled_chunks_with_a_remainder_are_memory_safe() {
    let u = safe(Arch::X86_64, UNROLLED_CHUNKS);
    assert!(matches!(u, Unbounded::Proved { .. }), "{u}");
}
