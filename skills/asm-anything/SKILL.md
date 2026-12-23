---
name: asm-anything
description: Make a hot function in a C, C++, Rust or Go project faster with SIMD, starting from the compiler's -O3 output and rewriting only the hot loop as x86_64/AArch64 assembly or intrinsics, keeping the original as fallback, checked against recorded behavior and proved equivalent to the -O3 code. Use when asked to speed up a loop with SIMD/asm, vectorize a hot path, or write AVX/NEON kernels.
---

# asm-anything

Loop per unit: `analyze` → `extract` → `scaffold` → `record` → rewrite the hot loop → `verify` → `gate` → `enable`. A unit is not done until `asm-anything gate <unit>` passes. With `verify.mode = "required"`, that includes the proof.

1. `asm-anything analyze .` Pick a candidate with buffer parameters, a SIMD shape (reduction, search, map, bit twiddling, lookup) and no risks.
2. `asm-anything extract <file> <function>`. Check `asm/<unit>/unit.toml`:
   - fix any `len = "TODO"`;
   - tie related lengths;
   - trim `targets` and `intrinsics`;
   - set `[verify] mode = "required"`, and `lean = 8` when Lean 4 is installed.
3. `asm-anything scaffold <unit>`. Every `asm/<unit>/asm/<target>.S` now holds the compiler's `-O3` code for that target (an untouched copy stays in `seed/`). Read `PROMPT.md`.
4. `asm-anything record <unit>`.
5. In each kernel, find the hot loop and rewrite only that region with better SIMD. Keep the compiler's prologue, tail and epilogue unless you have a reason to change them. Prefer intrinsics (`intrinsics/<target>.c|.rs`) when they reach the target speed. The compiler then writes the machine code, and the proof covers what it emitted.
6. `asm-anything verify <unit>` after each change. Read the verdict:
   - `NOT equivalent` gives a concrete length, alignment, inputs and both results. On the host architecture, the next line says whether the CPU reproduced it. Fix the kernel.
   - `memory fault` names the instruction and the out-of-bounds access. Fix the tail handling.
   - `ABI violation`: restore or stop using callee-saved registers.
   - `cannot model`: use a different instruction for that step.
   - `Lean certificate failed`: treat it as a failed proof and read `verify/<symbol>.lean`.
   - `unbounded memory safety not established`: the access on that line is not provably in bounds for large lengths. Check the tail and flush logic. Set `memory = "unbounded"` to make this required.
7. `asm-anything gate <unit>` (lint on every object format, recordings, fuzzing, guard pages, clobber checks, speed, proof), then `asm-anything enable <unit>`. `disable` reverts byte for byte.

Rules:
- x86_64 kernels are System V on every OS: arguments in rdi, rsi, rdx, rcx, r8, r9; scratch rax, rcx, rdx, rsi, rdi, r8–r11 and every vector register; save rbx, rbp and r12–r15 if used.
- AArch64: x0–x17 and v0–v7, v16–v31 are scratch. Never touch x18.
- Run `vzeroupper` on every path that reaches `ret` after ymm/zmm use.
- AVX-512 tails: build the mask with `bzhi`, then load with `{k}{z}`. Masked-off bytes are never read.
- Floats: keep the source's operation order and don't fuse multiply-add unless the source does (C/C++ seeds use `-ffp-contract=off`). Reassociated reductions cannot be proved exact.
- Go: write Plan 9 kernels; they are proved against gc's own compilation of the function.
- Narrow arguments have garbage upper bits.

When the user corrects a behavior, run `asm-anything rules --add "<rule>"`. For ideas that worked in FFmpeg, dav1d, glibc, Go and Linux, read docs/TRICKS.md. Never claim a speedup or a proof without the `gate`/`verify` output.
