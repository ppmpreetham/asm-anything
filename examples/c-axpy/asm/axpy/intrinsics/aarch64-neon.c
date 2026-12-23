#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <arm_neon.h>
#include "aa_runtime.h"

AA_TARGET("neon") AA_KABI void aa_axpy_aarch64_neon_intr(float *y, const float *x, size_t n, float a) {
    const float32x4_t va = vdupq_n_f32(a);
    for (; n >= 16; n -= 16, x += 16, y += 16) {
        float32x4_t x0 = vld1q_f32(x), x1 = vld1q_f32(x + 4), x2 = vld1q_f32(x + 8), x3 = vld1q_f32(x + 12);
        float32x4_t y0 = vld1q_f32(y), y1 = vld1q_f32(y + 4), y2 = vld1q_f32(y + 8), y3 = vld1q_f32(y + 12);
        vst1q_f32(y, vaddq_f32(vmulq_f32(va, x0), y0));
        vst1q_f32(y + 4, vaddq_f32(vmulq_f32(va, x1), y1));
        vst1q_f32(y + 8, vaddq_f32(vmulq_f32(va, x2), y2));
        vst1q_f32(y + 12, vaddq_f32(vmulq_f32(va, x3), y3));
    }
    for (; n >= 4; n -= 4, x += 4, y += 4) {
        vst1q_f32(y, vaddq_f32(vmulq_f32(va, vld1q_f32(x)), vld1q_f32(y)));
    }
    for (; n; n--, x++, y++) *y = a * *x + *y;
}
