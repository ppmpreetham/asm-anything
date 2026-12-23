#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <immintrin.h>
#include "aa_runtime.h"

AA_TARGET("avx2,bmi,bmi2,fma,lzcnt,popcnt") AA_KABI void aa_axpy_x86_64_v3_intr(float *y, const float *x, size_t n, float a) {
    const __m256 va = _mm256_set1_ps(a);
    size_t i = 0;
    for (; n - i >= 8; i += 8) {
        __m256 p = _mm256_mul_ps(va, _mm256_loadu_ps(x + i));
        _mm256_storeu_ps(y + i, _mm256_add_ps(p, _mm256_loadu_ps(y + i)));
    }
    for (; i < n; i++) y[i] = a * x[i] + y[i];
}
