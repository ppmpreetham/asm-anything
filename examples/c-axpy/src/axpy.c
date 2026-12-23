#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>

void axpy(float *y, const float *x, size_t n, float a) {
    for (size_t i = 0; i < n; i++) {
        y[i] = a * x[i] + y[i];
    }
}

int main(void) {
    size_t n = 1 << 22;
    float *x = malloc(n * sizeof *x);
    float *y = malloc(n * sizeof *y);
    for (size_t i = 0; i < n; i++) {
        x[i] = (float)(i % 1000) * 0.001f;
        y[i] = 1.0f;
    }
    for (int r = 0; r < 50; r++) axpy(y, x, n, 0.5f);
    printf("%f\n", y[n - 1]);
    free(x);
    free(y);
    return 0;
}
