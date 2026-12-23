#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <immintrin.h>
#include "aa_runtime.h"

AA_TARGET("avx2,bmi,bmi2,fma,lzcnt,popcnt") AA_KABI size_t aa_count_byte_x86_64_v3_intr(const uint8_t *buf, size_t len, uint8_t needle) {
    const __m256i n = _mm256_set1_epi8((char)needle), zero = _mm256_setzero_si256();
    __m256i total = zero;
    size_t i = 0;
    while (len - i >= 32) {
        size_t blocks = (len - i) / 32 > 255 ? 255 : (len - i) / 32;
        __m256i acc = zero;
        for (size_t b = 0; b < blocks; b++, i += 32)
            acc = _mm256_sub_epi8(acc, _mm256_cmpeq_epi8(_mm256_loadu_si256((const __m256i *)(buf + i)), n));
        total = _mm256_add_epi64(total, _mm256_sad_epu8(acc, zero));
    }
    uint64_t lanes[4];
    _mm256_storeu_si256((__m256i *)lanes, total);
    size_t count = (size_t)(lanes[0] + lanes[1] + lanes[2] + lanes[3]);
    for (; i < len; i++) count += buf[i] == needle;
    return count;
}
