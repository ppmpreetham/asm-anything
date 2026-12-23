# Formal verification

asm-anything verifies each kernel against the compiler's own `-O3` translation of the original function, the seed. The proof is deterministic: the same inputs give the same verdict, and no model is involved.

```toml
[verify]
mode = "required"   # off | on | required
bound = 64          # every length 0..=bound is proved exhaustively
lean = 8            # 0 = off; lengths 0..=lean also get a Lean certificate
memory = "bounded"  # "unbounded": required gates also need memory safety for every length
```

- `off`: tested only (recordings, fuzzing, guard pages, register canaries).
- `on`: `gate` runs the prover and reports, and fuzzing grows to 20,000 cases.
- `required`: every variant must be proved, or `gate` fails.

## What is proved

For each variant (hand-written asm or compiled intrinsics) on x86_64 and AArch64, `asm-anything verify <unit>` proves the following.

1. **Functional equivalence with the seed.** The return value and every byte of every writable buffer are bit-identical for all inputs. All buffer contents, the scalar arguments, and the undefined upper bits of narrow arguments are fully symbolic. This holds:
   - for every length `0..=bound` at buffer alignments 0, 1, 3, 7, 15 and 31;
   - for boundary lengths derived from the code's own constants (block sizes, flush counts such as 63×128 = 8064, ±1) at an odd alignment.
2. **Memory safety.** On every path, every load and store stays inside the buffer it belongs to (reads inside any buffer, writes only into writable ones), or inside the kernel's own constants or its stack frame. A violation is reported with the instruction, the byte count, and the offset relative to the buffer.
3. **Calling convention.** On every path, callee-saved registers and the stack pointer are restored: rbx, rbp and r12–r15 on x86_64; x19–x29, x30 and sp on AArch64.

## How

- **Machine semantics:** a symbolic model of the instructions in `crates/aa-prove`.
  - x86_64: scalar, SSE/SSE2/SSSE3/SSE4, AVX/AVX2 integer, BMI2 `bzhi`, and AVX-512 integer with opmask registers: compares into `k`, `kmov`/`kand`/`kor`/`kxor`/`kshift`/`kortest`, `vpmovm2*`/`vpmov*2m`, and masked loads and stores with fault suppression. A masked-off element is never read, so a tail loaded under `bzhi` is memory-safe. Any other EVEX decorator, such as embedded broadcast, is refused rather than ignored.
  - x86_64 floating point: packed and scalar IEEE arithmetic, `vfmadd*`/`vfmsub*`/`vfnm*`, all 32 compare predicates, `shufps`, `unpck*`, `movhlps`, `haddps`, `cvtps2pd`.
  - AArch64: scalar, NEON integer and float (`fmla`/`fmls`, `fmadd` family, `faddp`, `fmaxv`/`fminv` in the architectural pairwise order, `fcm*`, `fcvtl`).
  - SVE at vector lengths of 128, 256 and 512 bits; a variant must pass at all three. Covered: predicates (`ptrue`, `whilelo`/`whilelt`, `punpk*`, `ptest`, the `b.first`/`b.none` conditions), predicated `ld1*`/`st1*`, `ldr`/`str` of `z` and `p` registers with `mul vl`, `cnt*`/`inc*`/`dec*`/`rdvl`/`addvl`/`cntp`, element arithmetic (predicated and not), `sel`, compares and `uaddv`.
  - Go: Plan 9 kernels (ABI0) and gc's `-S` listings (ABIInternal) are translated to the same model, inside a System V shim that maps the inputs into Go's frame or argument registers. Go's ABI rules apply: only SP and BP (amd64), or SP, x18, x28 and x29 (arm64), must be preserved.
  - Registers hold bitvector terms. Vector registers are arrays of byte terms. Flags are lazy, so every condition code is exact.
  - Memory is a set of concretely placed regions with symbolic contents.
  - Branches on input data fork the path, with the path condition tracked.
- **Normalization:** hash-consed terms with rewriting.
  - Sums are compared as sorted multisets.
  - Constant arithmetic is pushed into `ite`.
  - Widening is distributed over sums whose interval bound shows they cannot overflow. This is what lets a `psadbw` byte-counter reduction and a `vpmovzxbq` qword reduction meet in the same normal form, and it is also what catches a counter that can wrap.
- **Decision:** if normal forms differ, the difference is bit-blasted to SAT (the pure-Rust `varisat` solver). UNSAT is a proof. SAT gives a concrete counterexample, evaluated back through both programs.
- **Witness search:** when the bit-level problem is too large, adversarial concrete inputs are tried first: all zeros, all ones, uniform bytes, patterns. These expose overflow bugs immediately. Only if they fail is the verdict "undecided", which `required` treats as failure.

## Floating point

Float operations are IEEE-exact terms that the normalizer treats as opaque. Concrete evaluation (for witnesses) uses real IEEE arithmetic. SAT abstracts them as fresh values, and every model must replay on the real terms before it counts.

- NaN payloads are unspecified, as in C, C++, Rust and LLVM: every float output is compared after making NaNs canonical, and `fadd`/`fmul` commute.
- C and C++ are compiled with `-ffp-contract=off` everywhere (seeds, harness, intrinsics), so the seed is the source as written. A kernel that uses FMA where the source multiplies and adds is caught as a counterexample.
- Reassociated reductions (vector float sums) differ from the sequential seed. If the difference is within `float_ulps`, the verdict is undecided, never proved.

## Memory safety for every length

After the bounded proof, `verify` also checks that every access stays inside its buffer for every length up to 2^40 and every buffer address:

1. Loop headers are the targets of backward jumps. Concrete runs, including lengths around the kernel's own block sizes, record each register at each header.
2. Candidate invariants are those that hold in every sample:
   - affine equalities such as `ptr + 4·remaining = base + 4·n`;
   - scaled bounds such as `16·blocks ≤ remaining`;
   - lower bounds, and upper bounds taken from the code's immediates.
3. Each segment between cut points runs once from a fully symbolic state that satisfies the invariants, with lengths and base addresses symbolic. Invariants that are not re-established are dropped, until a fixpoint (Houdini).
4. Every access must then be provably inside a buffer. Masked and predicated accesses are checked only under their mask bit.

The checks use our own linear-arithmetic procedure (Fourier–Motzkin over affine forms), not SAT. It covers modular equalities, shifts and masks as quotient bounds, case splits on conditional moves, and comparisons that are admitted only after their operands are proved not to wrap. It is sound but incomplete: anything it cannot show is "not established", never "proved", and a work budget bounds its time.

Not yet covered: SVE loops that carry predicates across iterations, and compiled code with a frame whose stack pointer varies at loop headers.

## Lean certificates

With `lean = N`, every proved variant also gets `verify/<symbol>.lean`, which `verify` checks with `lean`:

- One theorem per case (lengths `0..=N` × 6 alignments), stating that for all inputs and all initial register values, the seed's outputs equal the kernel's. Each is closed by `bv_decide`, whose SAT proof is checked by Lean's kernel.
- The theorem's terms come from a second symbolic run with normalization switched off. Only constant folding and the syntactic identities `x ^ x = 0`, `x - x = 0`, `x == x` and `x < x` are applied. The normalizer, the canonicalizer and the SAT bridge are therefore not trusted for those cases: Lean re-proves the equivalence from the raw instruction semantics.
- Cases whose raw terms are already identical, node for node, need no theorem and are counted separately.
- Mutation-checked: a certificate generated for a wrong kernel is rejected by Lean with its own counterexample.

Certificates are limited to short lengths because the raw terms grow with the length. Larger lengths rely on the normalizer.

## Counterexample replay

A `NOT equivalent` verdict carries a structured witness: the exact bytes of every buffer and the value of every scalar, in parameter order. When the variant is for the host architecture, `verify` turns it into a harness case and runs it against the live original on the CPU:

- `confirmed on this CPU`: the hardware reproduces the difference (for example `ret want=1 got=0`).
- `did not reproduce natively`: the native run agrees. This is possible because the harness cannot force the proof's buffer alignment. It is reported, never hidden.

The witness and the replay result are also written to `verify/report.json`.

## Verdicts

| Verdict | Meaning |
|---|---|
| `proved` | Every case in the plan is equivalent, memory-safe and ABI-correct. |
| `NOT equivalent` | A concrete counterexample: length, alignment, inputs, both results. |
| `memory fault` | An out-of-bounds or read-only access, with its location. |
| `ABI violation` | A callee-saved register or the stack pointer is not restored. |
| `cannot model` | An instruction outside the modeled set. The kernel may be fine, but it is not proved. |
| `undecided` | Neither normalization, SAT within limits, nor witness search settled it. |

## Trust and limits

- **What you must trust.** For lengths covered by a Lean certificate: the instruction semantics, the term printer and Lean. For other lengths, add the normalizer and the SAT encoding. The seed is the compiler's translation of the original, so the compiler is trusted for that one step. The recorded-behavior tests check the seed against the original independently. The instruction semantics are hand-written and are checked against real hardware by the harness on every gate run (recordings plus fuzzing).
- **Bounded coverage.** Equivalence at lengths beyond `bound` that are not boundary lengths is covered by testing, not proof.
- **Modeling limits.** Instructions outside the lists above are refused with `cannot model`; unknown mnemonic suffixes and EVEX decorators are refused rather than guessed. Equivalence beyond `bound` is tested, not proved; memory safety is proved for every length where the invariant search succeeds.
