# Port `CountByte` (count.go) to hand-written kernels

Unit `count_byte`. Contract: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\go-count\asm\count_byte\unit.toml`. Every variant must behave exactly like the original.

## Parameters

| # | name | kind | SysV | Win64 | AArch64 |
|---|---|---|---|---|---|
| 0 | `buf` | Ro buffer of buf_len x u8 | rdi | rcx | x0 |
| 1 | `buf_len` | length of `buf` | rsi | rdx | x1 |
| 2 | `needle` | u8 | rdx | r8 | x2 |

Returns: `isize`.

## Files to write

- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\go-count\asm\count_byte\go\asm_x86_64_v1_amd64.s`: asm for x86_64-v1 (features: [Sse2]); compiler seed: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\go-count\asm\count_byte\seed\x86_64-v1.s`
- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\go-count\asm\count_byte\go\asm_x86_64_v3_amd64.s`: asm for x86_64-v3 (features: [Sse2, Ssse3, Sse41, Sse42, Popcnt, Avx, Avx2, Bmi1, Bmi2, Fma, Lzcnt]); compiler seed: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\go-count\asm\count_byte\seed\x86_64-v3.s`
- `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\go-count\asm\count_byte\go\asm_aarch64_neon_arm64.s`: asm for aarch64-neon (features: [Neon]); compiler seed: `C:\Users\ppmpr\OneDrive\Documents\GitHub\asm-anything\examples\go-count\asm\count_byte\seed\aarch64-neon.s`

Go ABI0 frame ($40): buf_base+0(FP), buf_len+8(FP), buf_cap+16(FP), needle+24(FP), ret+32(FP)

## Rules

- Write one leaf function per file between `AA_FUNC` and `AA_ENDFUNC`. Do not touch the stack: Win64 needs unwind info for that.
- Name integer arguments `ARG0`..`ARG5`. The suffixes `ARGnd`, `ARGnw` and `ARGnb` give the 32-, 16- and 8-bit parts on x86. One source then assembles for SysV, Win64 and Mach-O.
- Upper bits of narrow arguments (u8, u16, u32, i32) are garbage: the harness fills them with `0xdeadbeef`. Zero- or sign-extend before use.
- Constants go in `AA_RODATA`. Label them `AA_LBL(name)` and load with `[rip + AA_LBL(name)]` on x86 or `AA_ADR xN, AA_LBL(name)` on AArch64. Use `AA_LBL` for branch labels too, so Mach-O gets local labels.
- Use `#if AA_WIN64`, `AA_SYSV`, `AA_ELF`, `AA_MACHO` or `AA_COFF` only when a flavor really differs.
- Run `vzeroupper` before `ret` after touching ymm/zmm0-15.
- Stay inside the target's ISA level. The linter rejects AVX2 in x86_64-v1, SDOT in aarch64-neon, and so on.
- Never read or write outside the buffers. The harness puts a guard page right after each buffer and right before it, and canaries around writable ones. For tails, use masked loads (AVX-512), an overlapping last vector when it is safe, or a scalar tail.
- Floats must match bit for bit unless `float_ulps` is set. Do not reassociate float reductions.
- Start from the compiler seed in `seed/` and beat it. `docs/TRICKS.md` lists what worked for FFmpeg, dav1d, x264, glibc, Go and Linux.

Scratch registers: x86_64: rax, rcx, rdx, r8, r9, r10, r11 and xmm0-5/ymm0-5 (also zmm16-31); rsi, rdi, xmm6-15 are callee-saved on Win64; AArch64: x0-x17 and v0-v7, v16-v31; never x18.

## Done means

`asm-anything gate count_byte` passes: lint + assemble on every ABI, every recorded case, fuzzing, guard pages, register clobber checks, speed >= 1.10x.
