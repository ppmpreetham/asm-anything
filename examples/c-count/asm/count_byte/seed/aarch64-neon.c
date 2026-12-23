#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

static inline __attribute__((always_inline)) size_t count_byte(const uint8_t *buf, size_t len, uint8_t needle) {
    size_t n = 0;
    for (size_t i = 0; i < len; i++) {
        n += buf[i] == needle;
    }
    return n;
}

size_t aa_count_byte_aarch64_neon(const uint8_t *buf, size_t len, uint8_t needle) {
    return count_byte((const uint8_t *)buf, (size_t)len, (uint8_t)needle);
}
