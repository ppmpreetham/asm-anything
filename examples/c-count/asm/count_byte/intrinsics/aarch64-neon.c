#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <arm_neon.h>
#include "aa_runtime.h"

AA_TARGET("neon") AA_KABI size_t aa_count_byte_aarch64_neon_intr(const uint8_t *buf, size_t len, uint8_t needle) {
    const uint8x16_t n = vdupq_n_u8(needle);
    size_t i = 0, count = 0;
    while (len - i >= 16) {
        size_t blocks = (len - i) / 16 > 255 ? 255 : (len - i) / 16;
        uint8x16_t acc = vdupq_n_u8(0);
        for (size_t b = 0; b < blocks; b++, i += 16) acc = vsubq_u8(acc, vceqq_u8(vld1q_u8(buf + i), n));
        count += vaddlvq_u8(acc);
    }
    for (; i < len; i++) count += buf[i] == needle;
    return count;
}
