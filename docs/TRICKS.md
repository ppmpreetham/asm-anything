# Hand-written assembly / SIMD tricks that made real code faster

Every figure below is quoted from a primary source: a commit message, a mailing-list patch, a project README or paper, or an official FFmpeg post. Benchmark figures are what the authors measured on the hardware they name. "Nx" means speedup over the project's own C reference unless stated otherwise. Commit links use the GitHub mirrors: FFmpeg/FFmpeg, videolan/dav1d, mirror/x264, torvalds/linux, bminor/glibc and golang/go.

---

## 0. The two headline FFmpeg claims, with context

**"94x" (FFmpeg on X, 2 Nov 2024).** The [post](https://x.com/FFmpeg/status/1852542388851601913) says "A 94x speed improvement demonstrated using handwritten assembly". It is a photo of a conference slide showing `tests/checkasm -f mc_8tap_regular_w64*_8bpc -b`.
- The function names (`_8bpc`) are dav1d's naming style, so this looks like the AV1 decoder dav1d rather than FFmpeg's own code. That is an inference from the names.
- Numbers on the slide for `mc_8tap_regular_w64_v_8bpc`: C 20660.6, SSSE3 512.8 (40.29x), AVX2 305.6 (67.61x), AVX-512ICL 218.0 (94.78x).
- AVX-512 over AVX2 is therefore about 1.4x. Almost all of the "94x" is SIMD versus scalar C, not AVX-512 itself.
- The same slide shows the plain-copy case `w64_0`: AVX2 reaches 4.38x and AVX-512ICL 4.24x. Wider vectors do not help a memory-bound copy.

**"100x" (FFmpeg on X, 16 Jul 2025).** The [post](https://x.com/FFmpeg/status/1945478331077374335) quotes `rangedetect8_avx512: 121.2 (100.18x)` from Niklas Haas's patch [avfilter/vf_colordetect: add x86 SIMD implementation](https://ffmpeg.org/pipermail/ffmpeg-devel/2025-July/346726.html).
- Patch numbers for rangedetect8: C 12117.3, AVX2 188.1 (64.43x), AVX-512 120.3 (100.73x).
- It was merged as [8b647b3f8a](https://github.com/FFmpeg/FFmpeg/commit/8b647b3f8a).
- It covers one function in one filter, and the C baseline is a plain per-pixel loop.

---

## 1. Data parallelism and SIMD width

- **Scalar loop to packed min/max plus one test per vector.** FFmpeg vf_colordetect, 2025 ([patch](https://ffmpeg.org/pipermail/ffmpeg-devel/2025-July/346726.html)).
  - How: keep running `pminub`/`pmaxub` (byte min/max) across each row, then check once whether any sample left the allowed range: `ptest` on AVX2, mask registers plus `kortestb` on AVX-512.
  - Speedup: rangedetect8 64x (AVX2) and 100x (AVX-512). alphadetect8_full 30x and 51x.
- **Drop-in YMM to ZMM widening, gated to Ice Lake.** FFmpeg vf_bwdif, 2025 ([7f00e24d70](https://github.com/FFmpeg/FFmpeg/commit/7f00e24d70)).
  - How: the AVX2 code is reused with 512-bit registers. The author tried mask-register rewrites and found no gain worth keeping two code paths.
  - Speedup: bwdif8 13.31x (AVX2) to 23.28x (AVX-512). A 4K realtime test went from 3370 to 5077 fps.
- **AVX-512ICL HEVC luma interpolation.** FFmpeg, Intel's Wu Jianhua, 2022 ([c1790b60d6](https://github.com/FFmpeg/FFmpeg/commit/c1790b60d6)).
  - Speedup: `qpel_h16_8` went from 3290870 (SSE4) to 1730033 (AVX-512ICL), about 1.9x.
- **v210 (10-bit packed) decode and encode with AVX-512ICL.** FFmpeg, James Darnley, 2022.
  - Decode ([6af453ca38](https://github.com/FFmpeg/FFmpeg/commit/6af453ca38)): 2.01x faster than AVX2 on Ice Lake.
  - Encode ([c3d36e1b3d](https://github.com/FFmpeg/FFmpeg/commit/c3d36e1b3d)): 1.22x over AVX2 with baseline AVX-512 on Skylake-X, 1.77x with AVX-512ICL on Ice Lake, and negligible change for the new AVX2 version on Zen 2 and Broadwell.
- **Wider is not free: high bit depth SAD.** FFmpeg scene_sad, 2025 ([e44a1aaeecc1](https://github.com/FFmpeg/FFmpeg/commit/e44a1aaeecc1)).
  - Speedup: scene_sad10 11.87x (AVX2) and 21.92x (AVX-512).
- **Packing two 8-byte rows into one XMM register.** FFmpeg me_cmp, 2026 ([57f9d96cacd2](https://github.com/FFmpeg/FFmpeg/commit/57f9d96cacd2)).
  - How: `movh` plus `movhps` loads two rows into one register, a single `psadbw` produces both row sums of absolute differences, and they are combined at the end. This replaced MMXEXT code.
- **RISC-V Vector (RVV) ports.** FFmpeg, Rémi Denis-Courmont, measured on a SpacemiT X60 core.
  - blackdetect8: 40.35x ([570908af0963](https://github.com/FFmpeg/FFmpeg/commit/570908af0963), 2025).
  - H.263 DCT unquantize, inter: 6.33x ([f222eb2b0805](https://github.com/FFmpeg/FFmpeg/commit/f222eb2b0805), 2024).
- **Compiler auto-vectorization versus hand-written code.** The FFmpeg asm-lessons ([lesson 1](https://github.com/FFmpeg/asm-lessons/blob/main/lesson_01/index.md)) cite dav1d tests: "around a 2x speedup from this automatic vectorisation, while the hand-written versions could reach 8x."

## 2. Special-purpose instructions

- **`pshufb` and `vpermb` for byte shuffles.** The asm-lessons ([lesson 3](https://github.com/FFmpeg/asm-lessons/blob/main/lesson_03/index.md)) call `pshufb` "arguably the most important instruction in video processing".
  - FFmpeg rgb2rgb `shuffle_bytes_3210` ([59f9dbaa31](https://github.com/FFmpeg/FFmpeg/commit/59f9dbaa31), 2025, Zen 4): 3.68x (SSSE3), 5.49x (AVX2), 9.65x (AVX-512ICL).
  - FFmpeg swscale ([a785ff4ca2a7](https://github.com/FFmpeg/FFmpeg/commit/a785ff4ca2a7), 2026): uses `vpermb` when the shuffle crosses 128-bit lanes and zero-masking `{k1}{z}` to copy `pshufb`'s zeroing. rgb24 to rgba is 1.372x faster.
- **VBMI byte permutes plus an exact-width masked load.** FFmpeg bitpacked decoder, 2026 ([af25036ac0](https://github.com/FFmpeg/FFmpeg/commit/af25036ac0)).
  - How: a masked load reads exactly one 40-byte group, then `vpermb` expands it.
  - Speedup: 3.93x (SSSE3), 6.07x (AVX2), 11.93x (AVX-512ICL).
- **`vpermt2b` (byte gather from two registers) instead of AND plus pack.** FFmpeg `uyvytoyuv422`, 2025 ([e18f87ed9f](https://github.com/FFmpeg/FFmpeg/commit/e18f87ed9f)).
  - Speedup: 10.98x (AVX2) to 18.02x (AVX-512ICL). This commit also replaced the scalar tail with masked instructions.
  - Follow-up ([26f2f03e0d](https://github.com/FFmpeg/FFmpeg/commit/26f2f03e0d)): the same idea backported to AVX2 replaced 8 lane-fixup instructions with 2 `vpermq` plus 2 `vpermd`. Intel MBP 2019 went from 14.08x to 15.37x.
- **`psadbw` as a horizontal byte summer.** Used in FFmpeg's SAD and scene-change code ([e44a1aaeecc1](https://github.com/FFmpeg/FFmpeg/commit/e44a1aaeecc1)). Go uses it for adler32 ([64ec0fd89991](https://github.com/golang/go/commit/64ec0fd89991), 2026): `VPSADBW` for s1 and `VPMADDUBSW` with descending weights plus `VPMADDWD` for s2. Geomean +89.52%, measured under Rosetta emulation.
- **`pmaddubsw` for unsigned-by-signed 8-bit filter taps.** FFmpeg VP8 loop filter, 2010 ([ab4d031889](https://github.com/FFmpeg/FFmpeg/commit/ab4d031889)): "Use pmaddubsw for the mbedge_filter (>=ssse3), 6-10 cycles faster."
- **`vpternlog`: any 3-input boolean function in one instruction.**
  - FFmpeg colordetect fuses XOR plus OR into one `vpternlogq` ([patch](https://ffmpeg.org/pipermail/ffmpeg-devel/2025-July/346726.html)).
  - glibc EVEX memchr uses `vpcmpeq` plus `vpternlogd` in its 4x loop ([104c7b1967c3](https://github.com/bminor/glibc/commit/104c7b1967c3), 2021). On Tiger Lake, size 2048 went from 37.49 to 34.51.
  - zlib-ng CRC32 ([bc3725117a36](https://github.com/zlib-ng/zlib-ng/commit/bc3725117a36), 2026).
- **GFNI `gf2p8affineqb` for byte-granular shifts.** dav1d deblock, 2023 ([47107e384bd1](https://github.com/videolan/dav1d/commit/47107e384bd1), Ronald Bultje): "convert byte-shifts to gf2p8affineqb". x86 has no per-byte shift, and one affine-matrix instruction replaces the emulation sequence.
- **VNNI dot product (`vpdpbusd`).** FFmpeg Sobel filter, Intel, 2022 ([3ab11dc5bb](https://github.com/FFmpeg/FFmpeg/commit/3ab11dc5bb)): sobel_c 4537 versus 2136 for AVX-512 VNNI.
- **Arm DotProd `SDOT` for 4- and 8-tap filters.** dav1d, 2024 ([9d77b6336a5f](https://github.com/videolan/dav1d/commit/9d77b6336a5f), Arm's Arpad Panyik).
  - Speedup: "up-to 7-29% FPS increase". On a Cortex-X1, regular w4 hv went from 10.75x (NEON) to 16.84x (DotProd).
  - Caveat from the commit: on the small A55 core, DotProd is slightly slower for some cases (8.27x versus 8.09x).
- **Crypto instructions: AES on Arm.** FFmpeg ported its x86 AES-NI code to the aarch64 AES extension, 2026 ([bdc6a848f0b9](https://github.com/FFmpeg/FFmpeg/commit/bdc6a848f0b9)). Roughly 54x to 62x over C on an A720 core.
- **Crypto instructions: SHA-NI.** Go `crypto/sha256`, 2022 ([1a64574f42b9](https://github.com/golang/go/commit/1a64574f42b9)). Hash8K throughput went from 445.7 MiB/s to 1735.9 MiB/s (+289%), and the geomean time fell 70%.
- **Carry-less multiply (PCLMULQDQ) CRC folding.**
  - The method is from Intel's [whitepaper](https://www.intel.com/content/dam/www/public/us/en/documents/white-papers/fast-crc-computation-generic-polynomials-pclmulqdq-paper.pdf), which libdeflate cites in [crc32_pclmul_template.h](https://github.com/ebiggers/libdeflate/blob/master/lib/x86/crc32_pclmul_template.h).
  - libdeflate added PCLMUL CRC-32 in 2016 ([0c043dd60249](https://github.com/ebiggers/libdeflate/commit/0c043dd60249)) and 256-bit and 512-bit VPCLMULQDQ versions in 2024 ([5f2a0b4beca9](https://github.com/ebiggers/libdeflate/commit/5f2a0b4beca9)).
  - Linux kernel `crc32_le` moved to a shared PCLMUL/VPCLMULQDQ template in 2025 ([a03fda967eb3](https://github.com/torvalds/linux/commit/a03fda967eb3)). On Zen 5: 16 B went from 710 to 3631 MB/s, and 16 KiB from 22018 to 85106 MB/s.
- **Carry-less multiply as a prefix-XOR.** simdjson's `prefix_xor` ([haswell/bitmask.h](https://github.com/simdjson/simdjson/blob/master/include/simdjson/haswell/bitmask.h)) does a carry-less multiply of the quote bitmask by all-ones. That turns 64 quote positions into an "inside string" mask in one instruction.
  - Paper: [Parsing Gigabytes of JSON per Second](https://arxiv.org/abs/1902.08318), 2019. It reports "a quarter or fewer instructions than ... RapidJSON".
  - The [README](https://github.com/simdjson/simdjson) claims "4x faster than RapidJSON".
- **Vector AES plus vector carry-less multiply for AES-GCM.** Linux, Eric Biggers.
  - 2024 ([b06affb1cb58](https://github.com/torvalds/linux/commit/b06affb1cb58)): the main loop does 4 vectors at a time with AES and GHASH instructions interleaved. Up to +162% AES-256-GCM encryption on Sapphire Rapids. The binary is under 8 KB, against 696 KB for OpenSSL's Intel code.
  - 2025 ([fae3b96ba601](https://github.com/torvalds/linux/commit/fae3b96ba601)): a VAES plus AVX2 version for CPUs without AVX-512 gives up to +74% on Zen 3.
- **Table lookups via `pshufb` / `vtbl` for classification.** The UTF-8 validation "lookup algorithm" ([Keiser and Lemire, 2020](https://arxiv.org/abs/2010.03090)) "outperforms UTF-8 validation routines ... by more than 10 times". simdutf ([README](https://github.com/simdutf/simdutf)) claims about 3 to 10 times faster than ICU on non-ASCII text and about 20 times on ASCII.

## 3. Memory access, tails and alignment

- **Negative-offset loop counter.** Point the base pointers at the end of the buffer and count a negative width up to 0. The counter is then both the loop index and the address offset, and `add` sets the flags so no `cmp` is needed. Taught in [asm-lessons lesson 3](https://github.com/FFmpeg/asm-lessons/blob/main/lesson_03/index.md) and reused in FFmpeg's v210 and bitpacked code ([af25036ac0](https://github.com/FFmpeg/FFmpeg/commit/af25036ac0)).
- **Overlapping final vector instead of a scalar tail.** FFmpeg colordetect, 2026 ([d241c80e59](https://github.com/FFmpeg/FFmpeg/commit/d241c80e59)).
  - How: run the SIMD body once more on the last full vector. Re-reading a few pixels is safe because the function only reads and gives the same result. Fall back to C only if the whole width is smaller than one vector.
  - Speedup: detect_alpha_8_full on Zen 5: 17.88x (AVX2) and 30.00x (AVX-512ICL).
- **Masked loads and stores for tails (AVX-512).** Used in:
  - FFmpeg `uyvytoyuv422` ([e18f87ed9f](https://github.com/FFmpeg/FFmpeg/commit/e18f87ed9f)): "The scalar loop is replaced with masked AVX512 instructions."
  - zlib-ng CRC partial folding ([9b0330e1928a](https://github.com/zlib-ng/zlib-ng/commit/9b0330e1928a)).
  - Linux AES-GCM, whose remainder loop uses masking ([b06affb1cb58](https://github.com/torvalds/linux/commit/b06affb1cb58)).
- **Avoid store-forwarding stalls in tail code.** libdeflate adler32, 2026 ([d9561232b4c1](https://github.com/ebiggers/libdeflate/commit/d9561232b4c1)).
  - Problem: the tail was `memcpy`'d into a zeroed vector, then read with one wide load. A wide load cannot be forwarded from the narrower stores, so it waits for them to reach the cache.
  - Fix: load the last 32 bytes directly and zero the bytes already processed.
  - Speedup: +181% at 8 B and +18% at 1000 B on an i5-12400T.
- **Aligned buffers for `mova`.** FFmpeg allocates with `av_malloc` / `DECLARE_ALIGNED` so it can use aligned loads. The alignment must match the vector size: 16, 32 or 64 bytes ([lesson 3](https://github.com/FFmpeg/asm-lessons/blob/main/lesson_03/index.md)). x264 commit "Correctly align buffers for AVX and AVX-512" ([9384a7389b25](https://github.com/mirror/x264/commit/9384a7389b25), 2018).
- **Misaligned inputs and lengths that are not a multiple of 16.** The Linux CRC rewrite lists "Support for lengths not a multiple of 16 bytes" and "Support for misaligned buffers" as performance wins ([a03fda967eb3](https://github.com/torvalds/linux/commit/a03fda967eb3)). 127 B went from 3610 to 9710 MB/s.
- **Copy thresholds for `rep movsb`.** glibc:
  - Uses `rep movsb` (Enhanced REP MOVSB, ERMS) only above a tunable threshold ([3f4b61a0b8de](https://github.com/bminor/glibc/commit/3f4b61a0b8de)).
  - Caps it at L2 size on Zen 3, where vector moves win above that ([6e02b3e9327b](https://github.com/bminor/glibc/commit/6e02b3e9327b), 2021).
  - Avoids it when source and destination are N*4GB+[1..63] bytes apart, which "may be very slow" ([3ec5d83d2a23](https://github.com/bminor/glibc/commit/3ec5d83d2a23)).
- **Avoid RVV segmented loads.** FFmpeg `diff_pixels_unaligned` on a SpacemiT core, 2025 ([39abb1ac9421](https://github.com/FFmpeg/FFmpeg/commit/39abb1ac9421)). Before the change the RVV version ran at 0.59x, slower than C. After dropping segmented loads it ran at 2.60x.

## 4. Branch elimination and arithmetic restructuring

- **Replace table gathers with an approximate reciprocal.** dav1d self-guided restoration (SGR), 2024 ([7072e79faa8b](https://github.com/videolan/dav1d/commit/7072e79faa8b), Henrik Gramner).
  - How: `sgr_x_by_x[min(z,255)]` is computed as 256/(z+1) in floating point using `rcpps`, with clipping, instead of a table gather.
  - Why: "Gather instructions are slow on all AMD CPU:s, and on most Intel CPU:s" since the Gather Data Sampling (GDS) microcode fix.
- **Specialize for the common case.** dav1d, 2024 ([9849ede1304d](https://github.com/videolan/dav1d/commit/9849ede1304d)): "6-taps filters are sufficient in the majority of cases, and are quite a bit faster than the equivalent 8-tap filters". It added 6-tap AVX2 variants of the 8-tap MC functions.
  - So part of a "94x"-style number versus C can come from specialization rather than vector width. That is an inference.
- **Fewer, fused instructions per iteration.** The asm-lessons ([lesson 2](https://github.com/FFmpeg/asm-lessons/blob/main/lesson_02/index.md)) teach letting arithmetic set the flags, `lea` for multiply-add addressing, and `xor reg, reg` for zeroing.
- **Separate offset and non-offset kernels.** FFmpeg colordetect, 2026 ([4bf82ad8df](https://github.com/FFmpeg/FFmpeg/commit/4bf82ad8df)). The choice is made once in `*_init_x86` instead of per pixel.
- **Defer modular reduction.** Go adler32 ([64ec0fd89991](https://github.com/golang/go/commit/64ec0fd89991)): "modular reduction deferred across each nmax-bounded run of blocks."
- **Interleave independent instruction streams.** Linux AES-GCM interleaves AES rounds with GHASH multiplies to hide latency ([b06affb1cb58](https://github.com/torvalds/linux/commit/b06affb1cb58)).
- **Reorder loads relative to `psadbw`.** FFmpeg pixelutils, 2014 ([45c7f3997ea1](https://github.com/FFmpeg/FFmpeg/commit/45c7f3997ea1)): about 560 to about 500 decicycles. A second accumulator did not help.

## 5. Infrastructure and testing

- **x86inc.asm.** A NASM macro layer from x264, used by x264, FFmpeg and dav1d ([libavutil/x86/x86inc.asm](https://github.com/FFmpeg/FFmpeg/blob/master/libavutil/x86/x86inc.asm)). Its header says it provides "easy abstraction between different calling conventions (x86_32, win64, linux64)".
- **checkasm.** By Henrik Gramner, 2015 ([8bc67ec2c0d2](https://github.com/FFmpeg/FFmpeg/commit/8bc67ec2c0d2)). The commit lists:
  - "verify correctness by comparing output to the C version"
  - "detect failure to save and restore clobbered callee-saved registers"
  - "detect 32-bit parameters being used as if they were 64-bit"
  - "easy benchmarking" via `--bench`
- **checkasm in FATE plus more architectures.** In 2015 FATE gained a checkasm target ([c9f8cfb6d9b3](https://github.com/FFmpeg/FFmpeg/commit/c9f8cfb6d9b3)) and checkasm was extended to all architectures ([82e6ac85ff9a](https://github.com/FFmpeg/FFmpeg/commit/82e6ac85ff9a)). An aarch64 stack-clobber fix followed in 2016 ([dd5d4a0e1e3a](https://github.com/FFmpeg/FFmpeg/commit/dd5d4a0e1e3a)).
- **Verification standard for a modern patch.** The bitpacked AVX-512ICL commit ([af25036ac0](https://github.com/FFmpeg/FFmpeg/commit/af25036ac0)) "passed 300 consecutive checkasm seeds and assembled as ELF, Windows COFF, and Mach-O in both 32- and 64-bit modes".
- **Benchmark on realistic sizes.** FFmpeg changed checkasm to benchmark colordetect on an aligned width ([adacc96aa7](https://github.com/FFmpeg/FFmpeg/commit/adacc96aa7)) and to test non-aligned widths separately ([6450e01446](https://github.com/FFmpeg/FFmpeg/commit/6450e01446)).

## 6. Dispatch and fallback

- **Runtime CPU flags plus per-arch init functions.** In FFmpeg, `ff_*_dsp_init` installs the C function, then `ff_*_init_x86` calls `av_get_cpu_flags()` and overwrites function pointers in increasing ISA order. Example: [vf_colordetect_init.c](https://github.com/FFmpeg/FFmpeg/blob/master/libavfilter/x86/vf_colordetect_init.c) checks `EXTERNAL_AVX2_FAST`, then `EXTERNAL_AVX512ICL`.
- **"Fast" and "slow" CPU sub-flags.** `AV_CPU_FLAG_AVXSLOW` means "slow when using YMM registers (e.g. Bulldozer)"; there is also `AV_CPU_FLAG_SLOW_GATHER` ([cpu.h](https://github.com/FFmpeg/FFmpeg/blob/master/libavutil/cpu.h)).
  - Lynne marked FFT AVX2 code as AVXSLOW because on Bulldozer it was 64% slower than AVX: 193385 versus 117653 decicycles ([35080149ef50](https://github.com/FFmpeg/FFmpeg/commit/35080149ef50), 2022).
  - She did not mark it SLOW_GATHER, "since gathers are still faster on Haswell/Zen 2/3".
- **Gate 512-bit code on Ice Lake or newer.** Several projects avoid ZMM registers on CPUs that downclock:
  - FFmpeg colordetect ([c62813a057](https://github.com/FFmpeg/FFmpeg/commit/c62813a057)): "we don't want ZMM instructions downclocking old CPUs".
  - FFmpeg bwdif ([7f00e24d70](https://github.com/FFmpeg/FFmpeg/commit/7f00e24d70)): "gated behind avx512icl so that it doesn't downclock on Skylake".
  - libdeflate does not use 512-bit CRC "on Intel CPUs 10th generation and older" ([5f2a0b4beca9](https://github.com/ebiggers/libdeflate/commit/5f2a0b4beca9)).
  - Linux uses VAES plus AVX2 as the 256-bit path for Ice Lake and Tiger Lake ([fae3b96ba601](https://github.com/torvalds/linux/commit/fae3b96ba601)).
- **Group ISA extensions into tiers.** x264 groups F/CD/BW/DQ/VL into one AVX-512 flag ([472ce3648aea](https://github.com/mirror/x264/commit/472ce3648aea), 2017). It added an Ice Lake subset flag to x86inc in 2024 ([87476b4c4d50](https://github.com/mirror/x264/commit/87476b4c4d50)). FFmpeg's `AV_CPU_FLAG_AVX512ICL` covers "F/CD/BW/DQ/VL/VNNI/IFMA/VBMI/VBMI2/VPOPCNTDQ/BITALG/GFNI/VAES/VPCLMULQDQ".
- **Use AVX-512's extra registers to skip `vzeroupper`.** x264 ([472ce3648aea](https://github.com/mirror/x264/commit/472ce3648aea)): prefer the 16 new vector registers "since it allows us to avoid using `vzeroupper`". They are also volatile on Win64, so nothing needs saving "unless more than 22 vector registers are required".
- **Upper-half cleanup versus transactional memory.** glibc ([7ebba91361ba](https://github.com/bminor/glibc/commit/7ebba91361ba), 2021): "VZEROUPPER triggers RTM abort while VZEROALL won't". So inside a transaction (`xtest`) it returns via `vzeroall`.
- **Runtime-selected kernels in libraries.**
  - simdjson "Selects a CPU-tailored parser at runtime" ([README](https://github.com/simdjson/simdjson)).
  - Rust memchr: "AVX2 accelerated implementations will be used if the CPU is determined to support it at runtime", with SSE2 as the no-std baseline and a SWAR fallback ([README](https://github.com/BurntSushi/memchr)). Its memmem uses Rabin-Karp for tiny haystacks, a "Generic SIMD" prefilter with byte-frequency heuristics, and Two-Way otherwise.
- **Drop dead tiers.**
  - Go removed its pre-AVX2 SHA assembly in 2025 ([272262750fe7](https://github.com/golang/go/commit/272262750fe7)).
  - FFmpeg removed MMX/MMXEXT functions always overridden by SSE2 ([1f9ef6a8dc](https://github.com/FFmpeg/FFmpeg/commit/1f9ef6a8dc), [8157aa1a3f](https://github.com/FFmpeg/FFmpeg/commit/8157aa1a3f)).
  - FFmpeg converted the last H.264 MMX IDCTs to SSE2 with "identical performances" ([a497ab4d07](https://github.com/FFmpeg/FFmpeg/commit/a497ab4d07)).

## 7. Pitfalls: when assembly did not win

- **MMXEXT slower than C on x86-64.** FFmpeg `rgb24toyv12`, 2024 ([caaec2ea95](https://github.com/FFmpeg/FFmpeg/commit/caaec2ea95)). It ran at 1.40x on 32-bit but 0.85x to 0.90x on 64-bit, where the compiler has more registers and SSE2. The asm was disabled for x86_64.
- **RVV slower than scalar on real hardware.** FFmpeg ([1a4bd76ea5](https://github.com/FFmpeg/FFmpeg/commit/1a4bd76ea5), 2023) removed RVV `shuffle_bytes_3012`: "slower than the Zbb version on real hardware due to register strides".
- **Enabled where known to be slower.** FFmpeg colordetect follow-up ([70fc4e5909](https://github.com/FFmpeg/FFmpeg/commit/70fc4e5909)): "don't enable ASM functions on targets where it's known they will be slower".
- **Wrong-ISA instruction slipped into a lower tier.** FFmpeg colordetect: an AVX-512 instruction was used inside the AVX2 function on non-Unix64 targets ([14f4478354](https://github.com/FFmpeg/FFmpeg/commit/14f4478354)). The `vpbroadcastb/w` forms needed AVX512BW ([c62813a057](https://github.com/FFmpeg/FFmpeg/commit/c62813a057)).
- **Fixed-point shortcuts that overflow.** FFmpeg VP9 ([96d30c34951b](https://github.com/FFmpeg/FFmpeg/commit/96d30c34951b), 2015) disabled all `pmulhrsw` use in the 8/16 inverse ADST: "They all overflow in various samples that are considered valid input."
- **Emulated instructions limit input range.** FFmpeg scene_sad 16-bit ([e44a1aaeecc1](https://github.com/FFmpeg/FFmpeg/commit/e44a1aaeecc1)). `psadbw` exists only for 8 bits, and plain subtraction is safe only up to 15 bits, so the 16-bit SIMD path was skipped.
- **Small inputs regress.** Go adler32 AVX2 ([64ec0fd89991](https://github.com/golang/go/commit/64ec0fd89991)) was -18% at 16 B, paying the dispatch check, and +168% at 512 KB.
- **Wider is not always faster.**
  - On the dav1d "94x" slide, the copy kernel was slower in AVX-512ICL (4.24x) than AVX2 (4.38x).
  - FFmpeg `shuffle_bytes_1230` AVX2 (5.54x) was slower than SSSE3 (5.93x) on Zen 4 ([59f9dbaa31](https://github.com/FFmpeg/FFmpeg/commit/59f9dbaa31)).
  - The new AVX2 v210enc showed "Negligible speed difference" ([c3d36e1b3d](https://github.com/FFmpeg/FFmpeg/commit/c3d36e1b3d)).
- **New instructions that help big cores but not small ones.** dav1d DotProd ([9d77b6336a5f](https://github.com/videolan/dav1d/commit/9d77b6336a5f)) is slightly slower than NEON on Cortex-A55 for some filters, because of `TBL` latency and the SDOT to MLA throughput ratio.
- **Gathers.** These became slow after the GDS microcode fix (dav1d [7072e79faa8b](https://github.com/videolan/dav1d/commit/7072e79faa8b)) and on Bulldozer (FFmpeg [35080149ef50](https://github.com/FFmpeg/FFmpeg/commit/35080149ef50)).
- **Misleading C baselines.** Speedups are measured against the project's C reference, which may be unoptimized. dav1d made its C Wiener filter "more optimizable for the compiler": 1.3x to 2.0x faster on Clang ([a149f5c3c098](https://github.com/videolan/dav1d/commit/a149f5c3c098), 2024). The FFmpeg colordetect C code was later optimized as well ([e6635ada64](https://github.com/FFmpeg/FFmpeg/commit/e6635ada64)).
- **Vendor asm bloat.** Linux rejected Intel's AVX-512 AES-GCM (696 KB of binary in OpenSSL, 200 KB proposed for Linux) in favour of a rewrite under 8 KB that "Usually ... is actually slightly faster" ([b06affb1cb58](https://github.com/torvalds/linux/commit/b06affb1cb58)).

---

## 8. FFmpeg's methodology in brief

- **x86inc.asm macro layer.** It comes from x264, and FFmpeg syncs it periodically ([afa471d0ef](https://github.com/FFmpeg/FFmpeg/commit/afa471d0ef), 2024; first imports around 2009, e.g. [3f87f39cb898](https://github.com/FFmpeg/FFmpeg/commit/3f87f39cb898) "Update x264 asm code to latest to add support for 64-bit Windows").
  - `cglobal name, nargs, ngprs, nvecregs, argnames...` writes the prologue and epilogue.
    - It names arguments as `r0..rN`, or `srcq`, `widthq` and so on.
    - It loads stack arguments on x86_32.
    - It saves only the callee-saved GPRs that are used, and on Win64 also the used XMM6-15.
    - It aligns the stack when asked.
  - One source therefore assembles for Win64, SysV x86-64 and x86_32 ([header](https://github.com/FFmpeg/FFmpeg/blob/master/libavutil/x86/x86inc.asm); [lesson 1](https://github.com/FFmpeg/asm-lessons/blob/main/lesson_01/index.md)).
  - `INIT_XMM sse2`, `INIT_YMM avx2` and `INIT_ZMM avx512icl` set `m0..mN` to the right register width, set `mmsize`, and suffix symbols with the ISA. The same macro body is instantiated once per ISA. Code is written in 3-operand AVX style: x86inc emits VEX encodings on AVX targets and emulates them as `mov` plus a 2-operand SSE op on older ones ([33cbfa6fa37d](https://github.com/FFmpeg/FFmpeg/commit/33cbfa6fa37d), 2011, "allow AVX emulation using SSE and MMX").
  - Recent upkeep includes "let x86inc set up the stack" ([62234b7832](https://github.com/FFmpeg/FFmpeg/commit/62234b7832), 2026) and removing hand-rolled stack alignment ([111fabf5b4](https://github.com/FFmpeg/FFmpeg/commit/111fabf5b4)).
- **checkasm** ([8bc67ec2c0d2](https://github.com/FFmpeg/FFmpeg/commit/8bc67ec2c0d2), 2015, Henrik Gramner, based on x264).
  - Every SIMD function is called on random inputs and compared against the C reference.
  - Callee-saved register clobbers are detected, along with dirty upper halves of 32-bit arguments.
  - The MMX `emms` state is checked through `declare_func_emms`.
  - `--bench` prints cycles with the "(Nx)" ratio against C, which is the format every commit above quotes. `--test=` and a seed argument make runs reproducible.
  - It runs in FATE on many CPU, OS and compiler combinations; lesson 3 says "Every single commit is run on hundreds of machines".
  - Since 2026 FFmpeg vendors an external checkasm under `tests/checkasm/ext` ([566dd2024702](https://github.com/FFmpeg/FFmpeg/commit/566dd2024702)).
- **Runtime dispatch.** `av_get_cpu_flags()` returns the CPU feature flags, including the "slow" variants. Per-arch init functions (`ff_*_init_x86`, `_aarch64`, `_riscv`) override the C pointers in rising ISA order. Macros such as `EXTERNAL_AVX2_FAST` exclude AVXSLOW CPUs ([libavutil/x86/cpu.h](https://github.com/FFmpeg/FFmpeg/blob/master/libavutil/x86/cpu.h)).
  - Lesson 3 explains why detection must happen at runtime: AVX-512 was "removed, controversially, in 12th Generation Intel CPUs".
- **C reference always kept.** The C function is installed first and remains the fallback for any CPU without the ISA. It is also checkasm's oracle, and the denominator of every "Nx" figure.
- **NASM, not inline asm or intrinsics.** Lesson 1:
  - "In FFmpeg we don't use intrinsics but instead write assembly code by hand ... intrinsics are typically around 10-15% slower than hand-written assembly (intrinsics supporters would disagree)."
  - Inline asm remains "in a few places ... for historical reasons" and is considered "hard to read, not widely supported by compilers and unmaintainable".
  - Ongoing cleanup removes MMX and the `emms_c` calls it required ([888b7731b6](https://github.com/FFmpeg/FFmpeg/commit/888b7731b6), [dc601f8ca4](https://github.com/FFmpeg/FFmpeg/commit/dc601f8ca4)).
- **AArch64 NEON and extensions.** There is a large NEON codebase:
  - Recent work includes the lavu/tx NEON FFT and MDCT ([a122b3c3b66f](https://github.com/FFmpeg/FFmpeg/commit/a122b3c3b66f), 2026), AES using the crypto extension (about 60x), and swscale aarch64 code generation ([d1fd9c7b9cc5](https://github.com/FFmpeg/FFmpeg/commit/d1fd9c7b9cc5)).
  - Flags for `AV_CPU_FLAG_DOTPROD` and `AV_CPU_FLAG_I8MM` exist.
  - checkasm tests PMULL and CRC separately on aarch64 ([aa63c63b85](https://github.com/FFmpeg/FFmpeg/commit/aa63c63b85)).
- **RISC-V Vector.** Mostly by Rémi Denis-Courmont, written against `AV_CPU_FLAG_RVV_I32/F32/I64/F64`.
  - It is benchmarked on real silicon (SpacemiT X60), and ports are removed or reworked when real hardware shows them slower ([1a4bd76ea5](https://github.com/FFmpeg/FFmpeg/commit/1a4bd76ea5), [39abb1ac9421](https://github.com/FFmpeg/FFmpeg/commit/39abb1ac9421)).
  - dav1d also has RVV MC work ([29c80ca095e1](https://github.com/videolan/dav1d/commit/29c80ca095e1), 2026).
- **Recent AVX-512ICL work.** Ice Lake is treated as the baseline 512-bit tier because there is no heavy downclocking: lesson 3 says "AVX512ICL - Launched 2019, no more clock frequency downscaling".
  - Typical tools: `vpermb` and `vpermt2b` (VBMI), masked loads and stores for tails, `vpternlog`, `k`-register compares, and VNNI.
  - Examples from 2022 to 2026:
    - HEVC qpel ([c1790b60d6](https://github.com/FFmpeg/FFmpeg/commit/c1790b60d6))
    - v210 decode and encode ([6af453ca38](https://github.com/FFmpeg/FFmpeg/commit/6af453ca38), [c3d36e1b3d](https://github.com/FFmpeg/FFmpeg/commit/c3d36e1b3d))
    - Sobel with VNNI ([3ab11dc5bb](https://github.com/FFmpeg/FFmpeg/commit/3ab11dc5bb))
    - rgb2rgb shuffles and `uyvytoyuv422` ([59f9dbaa31](https://github.com/FFmpeg/FFmpeg/commit/59f9dbaa31), [e18f87ed9f](https://github.com/FFmpeg/FFmpeg/commit/e18f87ed9f))
    - bwdif ([7f00e24d70](https://github.com/FFmpeg/FFmpeg/commit/7f00e24d70))
    - colordetect ([8b647b3f8a](https://github.com/FFmpeg/FFmpeg/commit/8b647b3f8a))
    - bitpacked ([af25036ac0](https://github.com/FFmpeg/FFmpeg/commit/af25036ac0))
    - swscale `vpermb` ([a785ff4ca2a7](https://github.com/FFmpeg/FFmpeg/commit/a785ff4ca2a7))
  - An AVX-VNNI flag (VNNI without AVX-512) was added in 2026 ([38519047ce](https://github.com/FFmpeg/FFmpeg/commit/38519047ce)).

### Sources not commit-based
- FFmpeg asm-lessons: https://github.com/FFmpeg/asm-lessons (lessons 1 to 3)
- FFmpeg on X: https://x.com/FFmpeg/status/1852542388851601913 and https://x.com/FFmpeg/status/1945478331077374335
- ffmpeg-devel colordetect patch: https://ffmpeg.org/pipermail/ffmpeg-devel/2025-July/346726.html
- Papers: arXiv 1902.08318 (simdjson), 2010.03090 (UTF-8 validation), 2109.10433 (simdutf transcoding)
- Intel PCLMULQDQ CRC whitepaper (linked above)
