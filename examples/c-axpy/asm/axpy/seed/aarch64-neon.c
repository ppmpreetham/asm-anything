#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

static inline __attribute__((always_inline)) void axpy(float *y, const float *x, size_t n, float a) {
    for (size_t i = 0; i < n; i++) {
        y[i] = a * x[i] + y[i];
    }
}

void aa_axpy_aarch64_neon(float *y, const float *x, size_t n, float a) {
    axpy((float *)y, (const float *)x, (size_t)n, (float)a);
}
