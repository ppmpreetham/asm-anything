#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

size_t count_byte(const uint8_t *buf, size_t len, uint8_t needle) {
    size_t n = 0;
    for (size_t i = 0; i < len; i++) {
        n += buf[i] == needle;
    }
    return n;
}

int main(void) {
    size_t len = 1 << 24;
    uint8_t *buf = malloc(len);
    for (size_t i = 0; i < len; i++) buf[i] = (uint8_t)(i * 2654435761u >> 13);
    size_t total = 0;
    for (int r = 0; r < 20; r++) total += count_byte(buf, len, (uint8_t)r);
    printf("%zu\n", total);
    free(buf);
    return 0;
}
