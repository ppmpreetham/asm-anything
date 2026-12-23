# Port `count_byte` (src/count.c) to hand-written kernels

Unit `count_byte`. Contract: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\unit.toml`. Every variant must behave exactly like the original.

## Parameters

| # | name | kind | x86_64 (SysV on every OS) | AArch64 |
|---|---|---|---|---|
| 0 | `buf` | Ro buffer of len x u8 | rdi | x0 |
| 1 | `len` | usize | rsi | x1 |
| 2 | `needle` | u8 | rdx | x2 |

Returns: `usize`.

## Files to write

- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\asm\x86_64-v1.S`: asm for x86_64-v1 (features: [Sse2]); compiler seed: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\seed\x86_64-v1.s`
- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\asm\x86_64-v3.S`: asm for x86_64-v3 (features: [Sse2, Ssse3, Sse41, Sse42, Popcnt, Avx, Avx2, Bmi1, Bmi2, Fma, Lzcnt]); compiler seed: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\seed\x86_64-v3.s`
- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\asm\x86_64-v4.S`: asm for x86_64-v4 (features: [Sse2, Ssse3, Sse41, Sse42, Popcnt, Avx, Avx2, Bmi1, Bmi2, Fma, Lzcnt, Avx512f, Avx512bw, Avx512cd, Avx512dq, Avx512vl]); compiler seed: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\seed\x86_64-v4.s`
- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\asm\aarch64-neon.S`: asm for aarch64-neon (features: [Neon]); compiler seed: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\seed\aarch64-neon.s`
- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\intrinsics\x86_64-v3.c`: intrinsics for x86_64-v3
- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\c-count\asm\count_byte\intrinsics\aarch64-neon.c`: intrinsics for aarch64-neon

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

Scratch registers: x86_64: rax, rcx, rdx, rsi, rdi, r8-r11 and every xmm/ymm/zmm register; rbx, rbp, r12-r15 are callee-saved; AArch64: x0-x17 and v0-v7, v16-v31; never x18.

## Formal verification is Required

`asm-anything verify count_byte` proves every variant equivalent to its `-O3` seed for every length 0..=64 at several alignments and at boundary lengths, memory-safe, and ABI-correct. It reports counterexamples with concrete inputs. Use integer SIMD it models (see docs/VERIFY.md); a `cannot model` verdict means rewrite that instruction.

## Done means

`asm-anything gate count_byte` passes: lint + assemble on every ABI, every recorded case, fuzzing, guard pages, register clobber checks, speed >= 1.10x, and the verification policy.
