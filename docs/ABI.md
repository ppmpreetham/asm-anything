# ABI cheat sheet

Kernels use one calling convention per architecture on every OS. x86_64 kernels are System V even on Windows: callers declare them `__attribute__((sysv_abi))` (C/C++) or `extern "sysv64"` (Rust). The compiler-generated `-O3` seed and the hand-tuned rewrite therefore share one ABI, and the verifier models one ABI per architecture.

| | x86_64 System V (every OS) | AAPCS64 (Linux, macOS, Windows) |
|---|---|---|
| Integer arguments | rdi rsi rdx rcx r8 r9 | x0–x7 |
| Float arguments | xmm0–7 | v0–v7 |
| Return | rax / xmm0 | x0 / v0 |
| Free to clobber | rax rcx rdx rsi rdi r8–r11, all xmm/ymm/zmm | x0–x17, v0–v7, v16–v31 |
| Callee-saved | rbx rbp r12–r15 | x19–x29, low 64 bits of v8–v15 |
| Never touch | | x18 (platform register on Apple and Windows) |
| Stack | 128-byte red zone below rsp | 16-byte aligned sp |

Narrow arguments (8, 16 and 32 bits) have undefined upper bits. Both the harness and the prover feed them garbage, so extend before use.

Return through `vzeroupper` after touching ymm/zmm0–15, or SSE code in the caller pays a transition penalty. zmm16–31 need none.

Mach-O prefixes symbols with `_`, and `.L` labels there are real symbols that break atom splitting. `AA_LBL`, `AA_SYM`, `AA_PAGE` and `AA_LO12` handle both.

On Windows, a caller using the native ABI saves rsi, rdi and xmm6–15 around a System V call. That costs a few nanoseconds per call and is negligible beyond a few hundred bytes of work.
