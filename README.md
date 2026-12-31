<p align="center">
  <img src="readme/logo.png" alt="asm-anything logo" width="160">
</p>

<h1 align="center">asm-anything</h1>

<p align="center"><em>Make your hot loops SIMD-fast. Prove they're still right.</em></p>

Make the hot paths of a C, C++, Rust or Go project faster with SIMD, without trusting the model that writes it.

The process is as follows:

1. IT compiles normally with best optimizations (x86_64 or AArch64)
2. Agent finds the hot loop and rewrites it as asm or SIMD intrinsics
3. Our proof engine decides if the result is right or wrong, it checks based off of:

- - memory-safety and ABI checks, every-length memory safety, optional Lean certificates, and replay of counterexamples on the CPU

- The compiler writes the baseline: every kernel starts as clang/rustc `-O3` output for its target, x86_64 or AArch64.
- Your coding agent finds the hot loop in that output and rewrites only that part, as hand-tuned assembly or as SIMD intrinsics that the compiler then lowers.
- asm-anything decides whether the result is done:
  - recorded behavior of the original, fuzzing, guard pages and register canaries on real hardware;
  - with verification on, a deterministic proof that the rewrite is equivalent to the `-O3` seed, memory-safe and ABI-correct, for every length up to a bound plus the code's boundary lengths. When it isn't, you get a concrete counterexample.
- The original function stays as the runtime fallback.

If porting from another language which is interpreted, use [rust-anything](https://github.com/erkamyaman/rust-anything) on it first, then run asm-anything

## Status

| Asm type                        | Progress            |
| ------------------------------- | ------------------- |
| x86_64 scalar / SSE2 (v1)       | 🟢 Proved           |
| x86_64 AVX2 (v3)                | 🟢 Proved           |
| x86_64 AVX-512 (v4)             | 🟢 Proved           |
| AArch64 NEON                    | 🟢 Proved           |
| AArch64 SVE (128/256/512-bit)   | 🟡 Tests only       |
| Go Plan 9 (amd64, arm64)        | 🟢 Proved           |
| C intrinsics (AVX2, NEON)       | 🟢 Proved           |
| Rust intrinsics (NEON)          | 🟢 Proved           |
| Rust intrinsics (AVX2)          | 🟡 Equivalence only |
| Float reductions (reassociated) | 🟡 Undecided        |
| Equivalence beyond the bound    | 🔴 Not started      |

"Proved" means equivalent to the `-O3` seed for every length up to the bound plus boundary lengths, and memory-safe for every length up to 2^40, on every example that uses it. "Tests only": SVE is proved in the verifier's tests but no example or CI runner exercises it yet. Rust's AVX2 intrinsics are proved equivalent but not yet memory-safe for every length (see `docs/HANDOFF.md`).

## Results

AMD Ryzen 7 5800U, Windows 11 and WSL. Kernel: count the bytes equal to a needle. The baseline is the original function compiled with clang/gcc `-O2`, `rustc --release` or `go build`. The geomean is over buffer lengths 64, 4 KiB and 64 KiB, and every variant also passed 400 recorded cases and 2,000 fuzz cases first.

| Original                 | SSE2 asm | AVX2 asm | AVX2 intrinsics       | Whole program               |
| ------------------------ | -------- | -------- | --------------------- | --------------------------- |
| C (clang -O2, Windows)   | 10.9x    | 16.2x    | 15.4x                 | 16 MiB scan: 3.0 to 21 GB/s |
| C (gcc -O2, Linux SysV)¹ | 11.0x    | 35.9x    | 30.3x                 |                             |
| Rust (release)           | 11.1x    | 16.1x    | 12.1x                 | 2.8 to 12.9 GB/s            |
| Go (gc)                  | 15.5x    | 23.5x    | (no intrinsics in Go) | 2.0 to 21.8 GB/s            |

¹ The harness was built by hand with gcc under WSL and timed on the recorded case mix (lengths 0–4096), not on the three fixed lengths.

### Proofs

`asm-anything verify` on the C unit: every variant against the compiler's own `-O3` translation of `count_byte`.

| Variant                                                           | Verdict | Coverage                                                                   |
| ----------------------------------------------------------------- | ------- | -------------------------------------------------------------------------- |
| SSE2 asm (`psadbw`, flush every 255 blocks)                       | proved  | lengths 0–64 × 6 alignments, plus 23 boundary lengths incl. 4,080 = 255×16 |
| AVX2 asm (4× unrolled, flush every 63×128 bytes)                  | proved  | lengths 0–64 × 6 alignments, plus 32 boundary lengths incl. 8,064          |
| AVX-512BW asm (`vpcmpeqb` into `k`, `popcnt`, `bzhi`-masked tail) | proved  | lengths 0–64 × 6 alignments, plus 18 boundary lengths incl. 8,193          |
| NEON asm (`cmeq`/`uaddlv`)                                        | proved  | lengths 0–64 × 6 alignments, plus 19 boundary lengths incl. 4,080          |
| AVX2 intrinsics, compiled by clang                                | proved  | lengths 0–64 × 6 alignments, plus 27 boundary lengths                      |
| NEON intrinsics, compiled by clang                                | proved  | lengths 0–64 × 6 alignments, plus 31 boundary lengths                      |

All six are closed by normalization without SAT. The SSE2, AVX2, AVX-512 (with its `bzhi`-masked tail) and NEON asm kernels are also proved memory-safe for every length up to 2^40, by inductive loop invariants. With `lean = 8`, each one also has a Lean certificate for lengths 0–8 (48 `bv_decide` theorems per x86 asm variant), checked by Lean's kernel over unnormalized terms. `gate` takes about 105 seconds in all. The AVX-512 kernel is proved but not executed on this CPU (Zen 3 has no AVX-512). The Rust unit's SSE2/AVX2 asm and `core::arch` AVX2 intrinsics are proved the same way against rustc's `-O3` output.

The verifier was mutation-tested: each injected bug is refused with a concrete reason.

| Injected bug                                                               | Verdict                                                                                                                  |
| -------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| tail compares with `!=`                                                    | NOT equivalent at length 1, needle 0: original 1, kernel 0; replayed natively: confirmed on this CPU, `ret want=1 got=0` |
| flush limit 64 instead of 63 (byte counters wrap)                          | NOT equivalent at length 8,193, all-zero buffer: original 0x2001, kernel 0x1                                             |
| vector loop entered with 31 bytes left                                     | memory fault: reads 32 bytes at buffer+0, length 31                                                                      |
| writes `rbx`                                                               | ABI violation: rbx not preserved                                                                                         |
| NEON flush limit 256                                                       | NOT equivalent at length 4,096                                                                                           |
| NEON vector loop with 15 bytes left                                        | memory fault: reads 16 bytes, length 15                                                                                  |
| NEON tail counts mismatches                                                | NOT equivalent at length 1                                                                                               |
| writes `x19`                                                               | ABI violation: x19 not preserved                                                                                         |
| AVX-512 tail loaded without its `{k1}{z}` mask                             | memory fault: reads 64 bytes at buffer+0, length 1                                                                       |
| Lean certificate for a kernel that drops a byte                            | rejected by Lean's `bv_decide` with a counterexample                                                                     |
| AVX-512 merge-masking where zero-masking was meant                         | NOT equivalent at length 0                                                                                               |
| float kernel uses FMA where the source multiplies then adds (x86 and NEON) | NOT equivalent (different rounding)                                                                                      |
| SVE load issued with `ptrue` instead of the loop predicate                 | memory fault                                                                                                             |
| Go kernel: scalar tail branch flipped                                      | NOT equivalent at length 1; confirmed by the Go harness on this CPU                                                      |
| two-at-a-time loop that reads one pair too far                             | not memory-safe for every length                                                                                         |

### More examples

- `examples/c-axpy` (`y[i] = a*x[i] + y[i]`, f32): the AVX2 asm and intrinsics are proved bit-exact and memory-safe for every length. NEON was dropped: axpy is bandwidth-bound and on real ARM hardware (Neoverse, Apple silicon) the compiler's `-O3` NEON loop was as fast as any hand-written kernel, so no NEON variant cleared the gate.
- `examples/go-count`: the SSE2, AVX2 and NEON Plan 9 kernels are proved against gc's own code.

The same `.S` sources served the C and Rust units unchanged, because the kernel contract is language-neutral.

## Install

```sh
cargo install --path crates/aa-cli
asm-anything doctor
```

You need clang (it compiles seeds, assembles every ABI and builds the harness). Rust units need cargo and Go units need go. Verification is built in; Lean 4 is needed only for `verify.lean` certificates. To execute variants your CPU lacks (such as AVX-512), set `AA_RUNNER` to an emulator prefix, for example `sde64 -spr --`.

## Workflow

```sh
asm-anything analyze .                       # rank loops by SIMD shape and risk; no model, no tokens
asm-anything extract src/hist.c count_byte   # write asm/count_byte/unit.toml, the kernel contract
asm-anything scaffold count_byte             # kernels start as the -O3 compiler output; intrinsics stubs; PROMPT.md
asm-anything record count_byte               # run the original on generated inputs, save cases.aac
# the agent rewrites the hot loop in asm/count_byte/asm/*.S, or writes intrinsics/*
asm-anything verify count_byte               # prove each rewrite equivalent to its -O3 seed
asm-anything gate count_byte                 # the definition of done
asm-anything enable count_byte               # callers dispatch to the fastest passing variant
asm-anything disable count_byte              # byte-for-byte back to the original
```

`asm-anything auto <file> <function> --agent "claude -p"` runs the whole loop. It extracts, scaffolds and records, hands `PROMPT.md` to the agent, gates, and feeds failures back for up to `--rounds` rounds. `asm-anything mcp` serves the same commands over MCP, and [skills/asm-anything/SKILL.md](skills/asm-anything/SKILL.md) is the agent skill.

## What `gate` checks

| Check                                                        | How                                                                                                                                                                                                                                                                                                                                                                                                                             |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Every object format assembles                                | One source expands to ELF, Mach-O and COFF for x86_64 (System V calling convention everywhere) and AArch64 (AAPCS64), and each expansion is assembled with clang.                                                                                                                                                                                                                                                               |
| ABI and ISA lint                                             | Path-sensitive checks: callee-saved writes without a save, x18, `vzeroupper` before every `ret` reachable from ymm/zmm use, and instructions above the target's ISA level (AVX2 in x86_64-v1, SDOT in aarch64-neon).                                                                                                                                                                                                            |
| Same behavior                                                | Every recorded case, replayed against every variant the CPU supports.                                                                                                                                                                                                                                                                                                                                                           |
| Memory safety at runtime                                     | Each buffer runs twice: once ending at a guard page, once starting after one. Writable buffers are fenced with canaries.                                                                                                                                                                                                                                                                                                        |
| Calling convention at runtime                                | Calls go through a checkasm-style trampoline that seeds callee-saved registers with canaries and verifies them after. Narrow arguments arrive with garbage upper bits (`0xdeadbeef`). On x86, `xgetbv(1)` catches a missing `vzeroupper`.                                                                                                                                                                                       |
| Fresh inputs                                                 | Thousands of fuzz cases compared with the live original (20,000 when verification is on).                                                                                                                                                                                                                                                                                                                                       |
| Worth it                                                     | Each variant must beat the original by `min_speedup` (default 1.10x); the geomean is reported.                                                                                                                                                                                                                                                                                                                                  |
| Proof (`verify.mode = "on"` reports, `"required"` must pass) | Equivalence with the `-O3` seed, memory safety on every path, callee-saved registers and stack pointer restored. Covers every length `0..=bound` at 6 alignments plus boundary lengths, on x86_64 (through AVX-512 with opmasks) and AArch64, including compiled intrinsics. With `verify.lean = N`, lengths `0..=N` are also certified by Lean. Counterexamples are replayed on the CPU. See [docs/VERIFY.md](docs/VERIFY.md). |

Variants for an architecture the host can't run are assembled, linted and verified, and the gate says plainly that they were not executed. Run the gate on that hardware too; see `.github/workflows/ci.yml`.

The harness was mutation-tested against each bug class it claims to catch:

- a clobbered `rsi`
- a read past the end of the buffer
- a missing `vzeroupper`
- a wrong tail result

## Languages

| Language | Asm variants                                                                                           | Intrinsics                            | Enable mechanism                                 |
| -------- | ------------------------------------------------------------------------------------------------------ | ------------------------------------- | ------------------------------------------------ |
| C        | GAS via the asm-anything preprocessor                                                                  | C intrinsics with `AA_TARGET(...)`    | single-header include, guarded by `AA_REFERENCE` |
| C++      | same                                                                                                   | same                                  | same                                             |
| Rust     | same, embedded with `global_asm!`                                                                      | `core::arch` with `#[target_feature]` | `#[path]` module + `OnceLock` dispatch           |
| Go       | Plan 9 asm in a kernel package (`go vet` asmdecl for amd64 and arm64), proved against gc's `-S` output | n/a                                   | generated `aa_<unit>_enable.go` accessor         |

## Docs

- [docs/DESIGN.md](docs/DESIGN.md): architecture, the source syntax, the harness and dispatch.
- [docs/VERIFY.md](docs/VERIFY.md): formal verification, and what is proved where.
- [docs/ABI.md](docs/ABI.md): calling-convention cheat sheet.
- [docs/TRICKS.md](docs/TRICKS.md): about 45 sourced tricks from FFmpeg, dav1d, x264, glibc, Go, Linux, simdjson and zlib-ng.

## Limits

- Kernels must be leaf functions with no stack frame.
- Arguments are limited to scalars and pointer + length buffers.
- Buffers in one unit get independent lengths unless `unit.toml` ties them (`len = "src_len"`).
- Equivalence proofs are exhaustive up to `verify.bound` plus boundary lengths; beyond that, coverage is testing. Memory safety is proved for every length where the invariant search succeeds. See [docs/VERIFY.md](docs/VERIFY.md).
- x86_64 kernels use the System V calling convention on every OS (callers declare `sysv_abi` / `extern "sysv64"`). On Windows the caller saves rsi, rdi and xmm6–15 around the call, which costs a little on very short inputs.
- MSVC `cl.exe` gets intrinsics but not asm, because it has no GNU top-level asm; clang-cl gets both.

## License

MIT
