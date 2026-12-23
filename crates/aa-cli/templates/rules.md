## Rules

- Start from the compiler's `-O3` output already in each kernel file. Find the hot loop in it and rewrite only that region with SIMD; leave the rest as the compiler wrote it.
- x86_64 kernels use the System V calling convention on every OS, including Windows (callers declare them `sysv_abi` / `extern "sysv64"`). Keep one leaf function per file between `AA_FUNC` and `AA_ENDFUNC`.
- Integer arguments arrive in rdi, rsi, rdx, rcx, r8, r9 (x86_64) or x0-x7 (AArch64); `ARG0`..`ARG5` and `ARGnd/w/b` name them too.
- Upper bits of narrow arguments (u8, u16, u32, i32) are garbage: the harness fills them with `0xdeadbeef`. Zero- or sign-extend before use.
- Constants go in `AA_RODATA`. Label them `AA_LBL(name)` and load with `[rip + AA_LBL(name)]` on x86 or `AA_ADR xN, AA_LBL(name)` on AArch64. Use `AA_LBL` for branch labels too, so Mach-O gets local labels.
- Use `#if AA_ELF`, `AA_MACHO` or `AA_COFF` only when an object format really differs.
- Run `vzeroupper` before `ret` after touching ymm/zmm0-15.
- Stay inside the target's ISA level. The linter rejects AVX2 in x86_64-v1, SDOT in aarch64-neon, and so on.
- Never read or write outside the buffers. The harness puts a guard page right after each buffer and right before it, and canaries around writable ones. For tails, use masked loads (AVX-512), an overlapping last vector when it is safe, or a scalar tail.
- Floats must match bit for bit unless `float_ulps` is set. Do not reassociate float reductions.
- Start from the compiler seed in `seed/` and beat it. `docs/TRICKS.md` lists what worked for FFmpeg, dav1d, x264, glibc, Go and Linux.
