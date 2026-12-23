#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <arm_neon.h>
#include "aa_runtime.h"

AA_TARGET("neon") AA_KABI void aa_axpy_aarch64_neon_intr(float *y, const float *x, size_t n, float a) {
    const float32x4_t va = vdupq_n_f32(a);
    size_t i = 0;
    for (; n - i >= 4; i += 4) {
        float32x4_t p = vmulq_f32(va, vld1q_f32(x + i));
        vst1q_f32(y + i, vaddq_f32(p, vld1q_f32(y + i)));
    }
    for (; i < n; i++) y[i] = a * x[i] + y[i];
}
