#ifndef AA_RUNTIME_H
#define AA_RUNTIME_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#if defined(_MSC_VER) && !defined(__clang__)
#include <string.h>
#define aa_memcpy memcpy
#else
#define aa_memcpy __builtin_memcpy
#endif

#if defined(__x86_64__) || defined(_M_X64)
#define AA_HOST_X86_64 1
#elif defined(__aarch64__) || defined(_M_ARM64)
#define AA_HOST_AARCH64 1
#endif

#if defined(_MSC_VER) && !defined(__clang__)
#define AA_TARGET(features)
#define AA_KABI
#include <intrin.h>
#else
#define AA_TARGET(features) __attribute__((target(features)))
#if defined(AA_HOST_X86_64)
#define AA_KABI __attribute__((sysv_abi))
#else
#define AA_KABI
#endif
#endif

typedef struct { int buffer, size, is_float, access; } aa_param;
typedef struct { const char *name; void *fn; uint64_t mask; int asm_kind, native; } aa_variant;

static inline uint64_t aa_bits_f32(float v) { uint32_t b; aa_memcpy(&b, &v, 4); return b; }
static inline uint64_t aa_bits_f64(double v) { uint64_t b; aa_memcpy(&b, &v, 8); return b; }
static inline float aa_f32(uint64_t b) { uint32_t w = (uint32_t)b; float v; aa_memcpy(&v, &w, 4); return v; }
static inline double aa_f64(uint64_t b) { double v; aa_memcpy(&v, &b, 8); return v; }

#if defined(AA_NO_DETECT)
static uint64_t aa_cpu_features(void) { return 0; }
static int aa_ymm_dirty(void) { return -1; }
#elif defined(AA_HOST_X86_64)
#if defined(_MSC_VER) && !defined(__clang__)
static void aa_cpuid(uint32_t leaf, uint32_t sub, uint32_t r[4]) { int o[4]; __cpuidex(o, (int)leaf, (int)sub); for (int i = 0; i < 4; i++) r[i] = (uint32_t)o[i]; }
static uint64_t aa_xgetbv(uint32_t idx) { return _xgetbv(idx); }
#else
static void aa_cpuid(uint32_t leaf, uint32_t sub, uint32_t r[4]) { __asm__ volatile("cpuid" : "=a"(r[0]), "=b"(r[1]), "=c"(r[2]), "=d"(r[3]) : "a"(leaf), "c"(sub)); }
static uint64_t aa_xgetbv(uint32_t idx) { uint32_t lo, hi; __asm__ volatile("xgetbv" : "=a"(lo), "=d"(hi) : "c"(idx)); return ((uint64_t)hi << 32) | lo; }
#endif

static uint64_t aa_cpu_features(void) {
    uint32_t r[4], max;
    uint64_t f = 0;
    aa_cpuid(0, 0, r);
    max = r[0];
    aa_cpuid(1, 0, r);
    bool osxsave = (r[2] >> 27) & 1;
    uint64_t xcr0 = osxsave ? aa_xgetbv(0) : 0;
    bool ymm = (xcr0 & 6) == 6, zmm = (xcr0 & 0xe6) == 0xe6;
    if ((r[3] >> 26) & 1) f |= AA_F_SSE2;
    if ((r[2] >> 9) & 1) f |= AA_F_SSSE3;
    if ((r[2] >> 19) & 1) f |= AA_F_SSE41;
    if ((r[2] >> 20) & 1) f |= AA_F_SSE42;
    if ((r[2] >> 23) & 1) f |= AA_F_POPCNT;
    if (((r[2] >> 28) & 1) && ymm) f |= AA_F_AVX;
    if (((r[2] >> 12) & 1) && ymm) f |= AA_F_FMA;
    if (max >= 7) {
        aa_cpuid(7, 0, r);
        if ((r[1] >> 3) & 1) f |= AA_F_BMI1;
        if ((r[1] >> 8) & 1) f |= AA_F_BMI2;
        if (((r[1] >> 5) & 1) && ymm) f |= AA_F_AVX2;
        if (zmm) {
            if ((r[1] >> 16) & 1) f |= AA_F_AVX512F;
            if ((r[1] >> 17) & 1) f |= AA_F_AVX512DQ;
            if ((r[1] >> 28) & 1) f |= AA_F_AVX512CD;
            if ((r[1] >> 30) & 1) f |= AA_F_AVX512BW;
            if ((r[1] >> 31) & 1) f |= AA_F_AVX512VL;
        }
    }
    aa_cpuid(0x80000000u, 0, r);
    if (r[0] >= 0x80000001u) {
        aa_cpuid(0x80000001u, 0, r);
        if ((r[2] >> 5) & 1) f |= AA_F_LZCNT;
    }
    return f;
}

static int aa_ymm_dirty(void) {
    uint32_t r[4];
    aa_cpuid(0, 0, r);
    if (r[0] < 0xd) return -1;
    aa_cpuid(0xd, 1, r);
    if (!((r[0] >> 2) & 1)) return -1;
    return (aa_xgetbv(1) & 4) != 0;
}

#elif defined(AA_HOST_AARCH64)
#if defined(__APPLE__)
#include <sys/sysctl.h>
static bool aa_sysctl(const char *name) { int v = 0; size_t n = sizeof v; return sysctlbyname(name, &v, &n, NULL, 0) == 0 && v; }
static uint64_t aa_cpu_features(void) { return AA_F_NEON | (aa_sysctl("hw.optional.arm.FEAT_DotProd") ? AA_F_DOTPROD : 0); }
#elif defined(_WIN32)
#include <windows.h>
static uint64_t aa_cpu_features(void) {
    uint64_t f = AA_F_NEON;
    if (IsProcessorFeaturePresent(43)) f |= AA_F_DOTPROD;
    if (IsProcessorFeaturePresent(46)) f |= AA_F_SVE;
    if (IsProcessorFeaturePresent(47)) f |= AA_F_SVE2;
    return f;
}
#else
#include <sys/auxv.h>
static uint64_t aa_cpu_features(void) {
    unsigned long h = getauxval(AT_HWCAP), h2 = getauxval(AT_HWCAP2);
    uint64_t f = AA_F_NEON;
    if (h & (1ul << 20)) f |= AA_F_DOTPROD;
    if (h & (1ul << 22)) f |= AA_F_SVE;
    if (h2 & (1ul << 1)) f |= AA_F_SVE2;
    return f;
}
#endif
static int aa_ymm_dirty(void) { return -1; }
#else
static uint64_t aa_cpu_features(void) { return 0; }
static int aa_ymm_dirty(void) { return -1; }
#endif

#endif
