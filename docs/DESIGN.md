# Design

## Seed-first

`scaffold` compiles the original function at `-O3` for each target and imports clang's output into the kernel format: labels are scoped, constant pools move to `AA_RODATA`, and relocations become format-neutral. The editable kernel starts as that seed, and the agent rewrites only the hot region. `verify` proves the rewrite against the untouched seed in `asm/<unit>/seed/`.

## Pipeline

```
analyze → extract → scaffold → record → (agent writes kernels) → gate → enable / disable
                                             lint · check · fuzz · bench · verify
```

The pipeline follows rust-anything:

- The plan costs no tokens.
- The agent writes the code.
- "Done" means the code behaves the same as the original, not that it compiles.
- Every switch can be undone.

## Crates

| Crate | Owns |
|---|---|
| `aa-core` | The unit contract (`unit.toml`, parsed and validated at the boundary), scalars, buffers, length expressions, targets, ISA features, ABIs, repo paths, constants. |
| `aa-asm` | The preprocessor (one source to every ABI flavor) and the ABI/ISA linter. |
| `aa-source` | tree-sitter for C, C++, Rust and Go: analysis, contract extraction, fingerprints, marker injection and stripping, the Rust item closure. |
| `aa-gen` | Pure code generators: the C harness, references, stubs, C/Rust/Go distribution files, the runtime sources. |
| `aa-exec` | The toolchain runner and `Session<Fresh → Built → Ready>` typestate: build, record, check, fuzz, bench, cross-assembly, seeds. |
| `aa-prove` | The verifier: x86_64 and AArch64 symbolic semantics, hash-consed normalizing terms, SAT fallback, bounded equivalence, memory safety and ABI proofs. |
| `aa-cli` | The `asm-anything` binary, the MCP server and the agent autopilot. |

The workspace forbids `unsafe`. The only `unsafe` is in code generated into user projects: Rust FFI glue calling asm, and intrinsics stubs.

## The kernel contract

A unit is one function. `unit.toml` describes its C-ABI kernel signature:

- scalars: `u8`..`u64`, `i8`..`i64`, `usize`, `isize`, `f32`, `f64`, `bool`
- buffers: `ptr<T>`, with `access = ro | rw | wo` and `len` (a parameter, `n*K`, `n/K` or a constant)

A Rust or Go slice becomes a pointer plus a `len_of` length parameter, so one asm source serves every language. `orig` records the source type so wrappers can cast it or rebuild the slice.

## Source syntax (asm)

One file per ISA target: `asm/<unit>/asm/<target>.S`.

| Construct | Meaning |
|---|---|
| `AA_FUNC` / `AA_ENDFUNC` | The kernel, named `aa_<unit>_<target>` and emitted with each format's directives (`.type`/`.size`, `.def`, a `_` prefix on Mach-O). |
| `ARG0`..`ARG5`, `ARGnd/w/b` | Integer argument registers. x86_64 kernels are System V on every OS, so these are rdi, rsi, rdx, rcx, r8, r9. |
| `AA_LBL(x)` | A local label scoped to the variant (`.L<sym>_x`, or `L<sym>_x` on Mach-O). |
| `AA_SYM(x)` | An external symbol with the format's prefix. |
| `AA_RODATA`, `AA_TEXT`, `AA_ALIGN n` | Sections and alignment. |
| `AA_ADR xN, AA_LBL(x)` | AArch64 address of a label (`adrp` + `:lo12:` or `@PAGE`/`@PAGEOFF`). |
| `#if AA_ELF / AA_MACHO / AA_COFF` | Object-format conditionals, nestable, with `!` and `#else`. |
| `AA_PAGE(x)`, `AA_LO12(x)` | AArch64 page and low-12 relocations of a local label, per object format (used by imported seeds). |
| `AA_TODO` | The stub marker; the gate refuses it. |

x86 is Intel syntax. The expander adds `.intel_syntax noprefix` and restores `.att_syntax` so the asm can be embedded in a C file.

## The harness

The harness is generated per unit and compiled for the host. Its pieces live in `runtime/`:

- `aa_runtime.h`: CPU feature detection (cpuid/xgetbv, getauxval, sysctl, IsProcessorFeaturePresent). The feature bits are generated from the Rust `Feature` enum, which is the one source of truth.
- `aa_harness.h`: the case parser, guard-page allocator (head and tail modes), canaries, and comparisons (bit-exact, NaN-aware, optional ULPs).
- `aa_modes.h`: the `list`, `record`, `check`, `live` and `bench` modes. They write `PASS`, `FAIL`, `SKIP`, `BENCH` and `E` lines on stdout, and `AT` lines on stderr so crashes can be attributed.
- `aa_check_x86_64.S`, `aa_check_aarch64.S`: callee-saved clobber trampolines (System V, AAPCS64), written in the same preprocessor syntax.

The reference build defines `AA_REFERENCE`, so an enabled source still compiles as the original. For Rust, the reference is the function plus the same-file items it uses, taken from the marker-stripped source. Go's harness sets `Impl = nil`.

## Dispatch

`gate` stores the variant order in `gate.json`: host variants ranked by measured speed first, then the others by ISA level, asm before intrinsics. `enable` emits:

- **C/C++:** `asm/<unit>/dist/aa_<unit>.h`. It holds top-level `__asm__` for each OS and architecture, the intrinsics, and `aa_<unit>_resolve()`, which checks `cpu & mask` once and caches the result. The function body tries the resolved kernel first.
- **Rust:** `asm_anything_<unit>.rs`. It holds `global_asm!(..., options(raw))` per `cfg`, `unsafe extern "C"` declarations, the intrinsics modules, and `OnceLock<Option<Kernel>>` chosen with `is_*_feature_detected!`.
- **Go:** a kernel package `asm/<unit>/go` with per-arch files, cpuid in Plan 9, and a `Variants` table. A generated `aa_<unit>_enable.go` returns `Impl`.

All edits to user files sit between `asm-anything:begin` and `asm-anything:end` markers. `disable` restores the file byte for byte and removes the side files.
