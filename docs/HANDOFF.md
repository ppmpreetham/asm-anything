# Handoff

## State (2026-12-23)

- **Seed-first workflow works end to end** for C, C++, Rust and Go. Kernels start from the compiler's `-O3` output (gc's for Go), and the agent rewrites only the hot loop.
- **One calling convention per architecture.** x86_64 kernels use System V on every OS; AArch64 uses AAPCS64. Go kernels keep Go's ABI0, and the verifier wraps them in a System V shim.
- **Our own verifier, `crates/aa-prove`, models:**
  - x86_64: scalar, SSE–AVX2, AVX-512 with opmasks (masked compares, moves and arithmetic, with fault suppression), BMI2 `bzhi`, and IEEE float SIMD (packed/scalar arithmetic, FMA, compares, shuffles);
  - AArch64: scalar, NEON integer and float (`fmla`, pairwise, across-lane reductions in architectural order), and SVE at 128, 256 and 512-bit vector lengths (predicates, `whilelo`, predicated loads/stores, `cnt*`/`inc*`/`rdvl`/`addvl`, `uaddv`);
  - Go Plan 9: both the hand-written ABI0 kernels and gc's `-S` listings are translated into the same model.
- **Equivalence** with the seed is bounded and exhaustive (every length `0..=bound` × 6 alignments plus boundary lengths). Data-dependent branches are merged at join points, not forked per path.
- **Floating point.** Floats are IEEE-exact opaque operations, NaN payloads are unspecified (as in C, Rust and LLVM), and `fadd`/`fmul` commute. C/C++ code is compiled with `-ffp-contract=off` everywhere, so the seed is exactly the source as written. FMA and reassociation are caught as counterexamples.
- **Memory safety for every length up to 2^40** (`unbounded`): loop invariants are inferred from runs (Daikon-style), checked inductively (Houdini) by our own linear-arithmetic procedure, with every access proved inside its buffer.
  - It works across loop nests, flush counters (`min(n >> 7, 63)`), two-buffer kernels, AVX-512 masked tails, and SVE predicated loops at every vector length (`p == whilelo(x, y)` invariants, sampled per vector length).
  - Equalities are eliminated by exact substitution before Fourier–Motzkin, so redundant scaled invariants no longer crowd out the needed rows. Rows are tightened over the integers (gcd), so `32q ≥ 33` gives `q ≥ 2`.
  - Three passes, each tried only if the one before fails: `Quick` (the original invariant language), `Rich` and `Wide`. Each runs with a small fuel budget per check (1M combinations) and is retried with 30M only if some check ran out.
    - `Rich` adds longer samples (up to 16 KiB), DIG-style sums and equalities, alignment `x = 2^b·q`, "unreachable" loop heads, negated register columns, and values read modulo 2^64.
    - `Wide` adds lower bounds on loop sums and parity relations between registers (`x − y ≡ 0 mod 2^b`). They are kept out of `Rich` because extra candidates crowd out needed ones in kernels that don't need them.
  - Houdini admits a header's assumption once per path and caches it across all candidate invariants.
- **Lean certificates** (`verify.lean = N`): `bv_decide` theorems over unnormalized terms. Floats are handled by Ackermann congruence premises.
- **Counterexamples are replayed** on the CPU (C, Rust and Go harnesses).
- **Mutation-tested.** Every injected bug class is caught (see README).
- **Borrowed, allocation-light prover:**
  - `Program<'a>` borrows the assembly text. Operands are `&'a str` slices in stack `ArrayVec`s, and `Op<'a>`, `A<'a>` and `Next<'a>` are `Copy`. No per-step allocation.
  - Terms live in one arena: `Copy` nodes with spans into a shared kids array, interned through a `HashTable`. Memory is a 16-ary persistent trie, so `State<'a>` is `Copy` and borrows its regions and rodata.
  - Linear arithmetic uses fixed-size `Copy` rows (`Lin`) and reused scratch buffers. Invariant samples sit in one flat buffer per loop head.
  - `canon` flattens a sum only where a non-sum consumes it, with multiplicities computed in one linear pass. It used to re-flatten running counts at every iteration (quadratic: 268M kids at 16 KB).
- **Quality:**
  - clippy pedantic clean, with no `unsafe`, `.clone()`, `Box`, `Rc`, `RefCell`, `Cell` or `Arc`;
  - no `as` casts;
  - every source file is at most 300 lines;
  - 56 workspace tests (38 in aa-prove).

## Verified in this session

`verify` with the release binary, 2026-12-23. Every proved variant is also equivalent to its seed for every length `0..=64` at 6 alignments, plus boundary lengths.

- **go-count** (2 s): x86_64-v1, x86_64-v3 and NEON memory-safe for every length (66, 92 and 42 invariants).
- **c-count** (73 s, was about 27 min): all six variants memory-safe for every length and Lean-checked (0..=8):
  - asm: x86_64-v1, x86_64-v3, x86_64-v4 and NEON (50, 78, 7 and 41 invariants);
  - intrinsics: AVX2 (6 loops, 513 invariants) and NEON (6 loops, 328 invariants).
- **c-axpy** (AVX2 only): asm and intrinsics memory-safe for every length and Lean-checked (0..=3); the intrinsics have 5 loops and 461 invariants.
- **rust-count** (about 550–700 s, depending on machine load):
  - asm x86_64-v1, x86_64-v3 and NEON, and the rustc NEON intrinsics (2 loops, 206 invariants), are memory-safe for every length.
  - The rustc AVX2 intrinsics are proved equivalent, but not memory-safe for every length (line 38; see Open 2).
- In total, 18 of 19 variants are equivalent and memory-safe for every length; 56 workspace tests pass.
- Earlier in the session: SVE's predicated sum loop is memory-safe at 128, 256 and 512 bits. c-count and c-axpy passed `gate`. go-count's flipped-branch bug was found by the proof and confirmed by the Go harness.

## Behavior changes

- AArch64 register lists must be consecutive and at most 4 long; an instruction with more than 6 operands is unsupported. Both used to be truncated silently.
- An AArch64 offset register with an unknown modifier is unsupported. It used to be zero-extended silently.
- `replay`: when the native run crashes, entries without their own failure record `crashed`, and the crash text is printed once.
- `unbounded` keeps more inductive invariants on x86 (go-count v1: 56 → 66, v3: 80 → 92), and now checks SVE kernels instead of refusing them.
- The linear procedure now reads values narrower than 64 bits (`zext(ite(…))`, top and low extracts) exactly. It also understands `¬(¬a ∧ ¬b)` disjunctions, uses sound bounds for any mask (`x & m ≤ x`, `x & m ≤ m`), and treats a false assumption or goal correctly.
- `AA_PROVE_TRACE` also prints each case's time and every unbounded pass's verdict, fuel included.
- `verify` checks the variants in parallel (`std::thread::scope`) and prints in order afterwards.
- A failed Lean check reports Lean's stdout and stderr, or its exit status if both are empty.
- On x86, loop heads also get the stack pointer's static offset (`frame.rs`), so loops inside a push/pop region keep a concrete `rsp`.
- `≠` goals are proved by either strict inequality; before, they could never be proved. An `=` goal now needs both of its rows.
- An assumption set that contradicts itself is detected once when it is prepared (cached with it), so every goal under it is proved. Before, the refutation only widened from the goal's own variables and could miss the contradiction, for example when splitting on `cmov(len ≠ 0, ptr, 1)`.
- Refutation stopped widening whenever *any* earlier check in the pass had run out of fuel (`starved` is sticky). It now looks at this check's remaining fuel.
- When the 4000-check budget runs out mid-round, Houdini used to drop every remaining invariant, and the pass ended with a misleading error such as "symbolic stack pointer". Now it reports the budget, counts as starved, and the deeper tier runs.
- Each goal literal now gets its own fuel. A three-literal goal used to share one budget, so later literals ran dry even when each was provable alone.
- When layered Fourier–Motzkin fails, the refutation falls back to an exact rational simplex (`simplex.rs`, Dutertre–de Moura general simplex with Bland's rule, checked `i128` fractions). Simplex is not hurt by irrelevant constraints, where elimination blows up. Rational infeasibility implies integer infeasibility, so this is sound; overflow or the pivot cap just means "unknown". It took rust AVX2 past its main loop: it now fails later, at line 72 (Rich) or line 118 (Wide), in the tail loops, which need bit-level reasoning across `len & ~31` and `len & 24`.
- A lean Rich pass (no Quick-pass templates) was tried and not kept: it halves the invariants, but c-axpy's AVX2 intrinsics then failed and c-count got slower.
- Four bugs in the linear procedure, each now covered by a test in `tests_linear.rs`:
  - a side whose 64-bit wrap couldn't be decided was dropped; it is now `form − 2^64·w` with an integer `w` and a value in `[0, 2^64)`, which is exact;
  - the wrap of the same term could be decided differently for the assumption and the goal; it is now fixed once per term and reused;
  - fact extraction pushed every child of a wide `and` onto a fixed stack and silently lost the rest; it now walks child slices;
  - elimination stops as soon as it derives a contradiction, and each refutation first tries only the goal's own variables.

## Open

1. **Every-length equivalence.** Only memory safety is unbounded; equivalence beyond `bound` is still testing. Next step: relational invariants between seed and kernel states at aligned cut points.
2. **Every-length safety for compiled intrinsics.** Done for c-count (AVX2, NEON) and c-axpy (AVX2; its NEON variants were later dropped for speed, see Open 5). Still open: rust-count's rustc AVX2 intrinsics.
   - **How it works:**
     - **DIG-style generation** (`sums.rs`, `relations.rs`). Frequent step vectors give a loop's moving registers, and their exact integer nullspace gives loop-constant combinations such as `rcx + 32·r9`. Each combination is bounded by at most 3 fixed or input columns.
     - The nullspace of all sampled rows gives exact equalities such as `rax + r8 = rdi + rsi`.
     - One invariant form, `Inv::Lin { Σ aᵢ·colᵢ ≤ c }`, with lead bounds on its positive terms; equalities are two of these.
     - **Linear procedure:**
       - exact contiguous-run masks, including masks of narrow values such as `test r8b, 12`;
       - bit slices; `x + k = c` rewritten as `x = c − k`;
       - rows tightened over the integers; Omega-style elimination order;
       - refutation layered from the goal's variables outward;
       - goal literals checked one at a time;
       - per-check fuel (see State).
     - Regression tests for each compiler pattern are in `tests_unbounded.rs`, `tests_linear.rs` and `tests_masks.rs`.
   - **rust-count:** the asm kernels (x86_64-v1, x86_64-v3, NEON) and the rustc NEON intrinsics are memory-safe for every length. The NEON intrinsics needed:
     - a fixed example kernel: it used to collect chunks into a `Vec` (`__rust_alloc` calls), and now flushes every 255 blocks like the x86 one;
     - regenerated seeds: the NEON seed was missing because it was produced before the AArch64 target was installed;
     - one representation per register in the equality solver: `x` when sampled values are below 2^63, otherwise `−x`. Having both made the nullspace pick relations with constants near 2^64, which were then discarded.
   - **rust-count AVX2 intrinsics (open).** The loop at `.LBB0_9`/`.LBB0_5` walks `rbx += 64` with a pair counter `r11 -= 2` and a 32-bit flush counter.
     - The needed invariant `rbx + 32·r11 ≤ rax + rdi` is generated, but Houdini drops it on the back edge.
     - A standalone copy of that step is proved (`a_pointer_pair_step_keeps_its_bound`). The same 131 facts are also proved when rebuilt as one flat conjunction, so the failure depends on the order of the facts.
     - Tried without success, all reverted:
       - larger row (6000), core (512) and atom (2048) caps;
       - settling to a fixpoint;
       - splitting on two open `ite`s;
       - sorting rows;
       - falling back one fact at a time;
       - retrying every failed check with exact wrap terms everywhere ("eager int-blasting", several times slower).
     - Leave-one-out over the 131 facts shows the proof sits just past a resource limit: removing almost any single fact makes it go through. The candidates are the 600-row elimination cap and the 4000-check budget. Raising either made the failing run take about an hour, so both are unchanged.
     - Later rounds (all reverted because none closed the gap):
       - a per-check deep-fuel retry, then a fresh-state retry;
       - not caching assumption sets that ran out of fuel;
       - sorting the assumption literals.
     - An overflow case split was also tried and reverted. When a check fails after some terms fell back to the exact wrap form, it re-checks with branch A (all those terms in range) plus one branch per term (above or below range). It is sound, but it did not prove the kernel and it ran out of the check budget.
     - Goal-directed slicing was also tried and reverted: retry with only the facts that add at most one new variable beyond the goal's. It still failed, and used up the check budget sooner.
     - Sorting did stop the key bound being dropped. A fresh deep check still fails the back edge and loop entry, though, and `verify` got slower.
     - What the failing obligation needs: `r11` even and `≠ 2` (both kept), `32·r11 ≤ len` (kept), and `rbx + 32·r11 ≤ rax + rdi` (the one dropped).
     - **Prior work to follow:** lazy int-blasting (Barth, Heizmann, Hoenicke) and modular-arithmetic abstraction-refinement (Kafle et al., SAT'17). Both solve over plain integers and add a wrap constraint only where a counterexample needs it, instead of committing each term's wrap choice the first time it is seen. That is the order-independent version of our `fixed` window table, and the next step here.
3. **Longer Lean certificates.** Raw terms grow with length; a Lean-checked replay of the normalizer's rewrites would certify every proved length.
4. **Float reductions.** Reassociated sums differ from the sequential seed by design. Within `float_ulps` they are reported as undecided, never as proved.
5. **CI on hardware: done (2026-12-23, branch `verifier-every-length`).** All 18 jobs pass: gate × {Linux x86, Linux ARM, Windows, macOS} × 4 examples, the tool job, and AVX-512 under Intel SDE. The first runs found these real problems:
   - **rust-count failed to link on Linux:** `cargo rustc --print native-static-libs` returned colored text, and `-lc\x1b[0m` reached the linker. Fixed with `--color never`.
   - **c-count failed on Windows:** that runner's clang compiles the NEON intrinsics with the immediate forms of `bic`/`orr`, which were not modelled. They are now, the register-form `mov` alias no longer catches `orr #imm`, and `neon_immediate_bic_and_orr_are_modelled` covers it.
   - **c-axpy NEON was slow on real ARM:** both NEON kernels ran at 0.87× the `-O3` seed, below the 1.10× gate. They now do 16 floats per iteration with paired loads and stores (the seed does 8), and both are still proved and memory-safe for every length.
   - **The AVX-512 job could not download Intel SDE:** the mirror returns 403 to scripts. It now uses `petarpetrovt/setup-sde@v7.0` (SDE 10.17.0).
   - **macOS jobs never ran:** `macos-14` is not available for this repository. CI now uses `macos-latest`.
   - **Second and third runs:** everything passes except c-axpy's speed gate. axpy is limited by memory bandwidth and `-O3` is near-optimal: ARM NEON reached 1.01–1.03× after unrolling, AVX2 1.09–1.10×, and Apple's NEON 0.89× with the two-branch loop.
     - The NEON asm loop now does 16 floats per iteration with one `subs`/`b.hs` per iteration and offset `ldp`/`stp`. It is still proved and memory-safe for every length.
     - c-axpy's `min_speedup` is 1.0 (agreed 2026-12-23). On Apple silicon the NEON kernels still measured 0.95–0.99×, and a kernel slower than `-O3` is not worth shipping. Following the gate's own rule ("speed it up or drop it"), c-axpy's NEON variants were dropped. NEON coverage stays in the count examples.
6. **Remaining owned data:**
   - `RawContract`/`RawParam` in aa-core own their strings (serde); borrowing them needs `Cow` through every consumer;
   - `Stop` messages are formatted `String`s (error path only).
7. **Performance backlog** (from an external review). Keep the code rules: no `unsafe`, no `.clone()`, no `Rc`/`Arc`/`Cell`. The review's hex writer uses `String::as_mut_vec`; build a `Vec<u8>` and convert once instead.
   - **Done:**
     - `write_if_changed` (`aa_exec/files.rs`), used by `native`, `assemble` and `listing`;
     - the hex lookup-table writer in `cases.rs`;
     - `Terms::var` skipping the hash table;
     - the early exit in `sums::bound`;
     - iterative, memoized `eval`;
     - parallel variants in `verify`;
     - `aa_exec::each` (scoped threads, results in order) over `assemble_all`, `compile_intrinsics`, `seeds`, the three `go vet` runs and `doctor`'s tool checks;
     - SAT encoding: `and`/`xor`/`mux` fold constant and repeated inputs, `mux` is 4 clauses with 1 fresh variable, `Add` starts from its first operand, and the term cache is a dense `Vec`;
     - cached constants `0`, `1` and all-ones per width (`konst.rs`);
     - loads from read-only regions skip the memory trie (stores there already fault).
   - **Prover core:**
     - pre-decode `Program` once: a mnemonic enum, operands in `ArrayVec<Op>`/`ArrayVec<A>`, branch targets as PCs, rodata symbols as offsets, and an SVE/float/SIMD/scalar tag so scalar code never runs `sve::step`;
     - execute in place on `&mut live[i]` in `run_observed`, instead of `swap_remove` then `push` of the 8.5 KB `State` (about 17 KB copied per step);
     - give each writable region its own `Mem` root (a shallower trie);
     - run `prove_cases`, `opened::samples` and the variants on scoped threads, with an early-exit flag.
     - With `eval`, the bit-blaster and `Translate::linear` iterative, the 512 MB `PROVER_STACK` can go.
   - **SAT and linear:**
     - `Lin` as struct-of-arrays (416 → 256 bytes);
     - a single pass to pick the cheapest variable in `infeasible`;
     - grouping obligations by `pre` so the cached `Base` stays hot;
     - deduplicated or subsampled sample rows before template search;
     - dense `Vec`s in `canon::Memo`.
   - **Source and asm:**
     - `TreeCursor` traversal in `aa_source/tree.rs`;
     - cached parsers, parallel per file, in `analyze.rs`;
     - `ArrayString`/`eq_ignore_ascii_case` in `insn::family`;
     - register bitmasks in `lint.rs`;
     - single-buffer output in `expand.rs` and `import.rs`.
