#ifndef AA_HARNESS_H
#define AA_HARNESS_H

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(_WIN32)
#include <windows.h>
static size_t aa_page(void) { SYSTEM_INFO si; GetSystemInfo(&si); return si.dwPageSize; }
static uint8_t *aa_map(size_t n) { return (uint8_t *)VirtualAlloc(NULL, n, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE); }
static void aa_protect(uint8_t *p, size_t n) { DWORD old; VirtualProtect(p, n, PAGE_NOACCESS, &old); }
static void aa_unmap(uint8_t *p, size_t n) { (void)n; VirtualFree(p, 0, MEM_RELEASE); }
static uint64_t aa_now_ns(void) { LARGE_INTEGER c, f; QueryPerformanceCounter(&c); QueryPerformanceFrequency(&f); return (uint64_t)((double)c.QuadPart * 1e9 / (double)f.QuadPart); }
#else
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
static size_t aa_page(void) { return (size_t)sysconf(_SC_PAGESIZE); }
static uint8_t *aa_map(size_t n) { void *p = mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0); return p == MAP_FAILED ? NULL : (uint8_t *)p; }
static void aa_protect(uint8_t *p, size_t n) { mprotect(p, n, PROT_NONE); }
static void aa_unmap(uint8_t *p, size_t n) { munmap(p, n); }
static uint64_t aa_now_ns(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (uint64_t)t.tv_sec * 1000000000ull + (uint64_t)t.tv_nsec; }
#endif

#define AA_CANARY 64
#define AA_MAXP 16

enum { AA_FREE, AA_TAIL, AA_HEAD };

typedef struct { uint64_t s[AA_MAXP]; uint8_t *in[AA_MAXP]; size_t len[AA_MAXP]; uint64_t ret; uint8_t *out[AA_MAXP]; int expect; } aa_case;
typedef struct { uint8_t *base; size_t total; uint8_t *data; uint8_t *canary; } aa_region;

static int aa_hex(int c) { return c <= '9' ? c - '0' : (c | 32) - 'a' + 10; }

static char *aa_token(char **cur) {
    char *s = *cur;
    while (*s == ' ') s++;
    char *e = s;
    while (*e && *e != ' ' && *e != '\n' && *e != '\r') e++;
    *cur = *e ? e + 1 : e;
    *e = 0;
    return s;
}

static uint8_t *aa_bytes(const char *t, size_t *n) {
    *n = t[0] == '-' ? 0 : strlen(t) / 2;
    uint8_t *b = (uint8_t *)malloc(*n + 1);
    for (size_t i = 0; i < *n; i++) b[i] = (uint8_t)(aa_hex(t[2 * i]) << 4 | aa_hex(t[2 * i + 1]));
    return b;
}

static size_t aa_parse(char *text, aa_case **out) {
    size_t cap = 256, n = 0;
    aa_case *cs = (aa_case *)calloc(cap, sizeof *cs);
    for (char *line = strtok(text, "\n"); line; line = strtok(NULL, "\n")) {
        char *cur = line + 2;
        if (line[0] == 'C') {
            if (n == cap) { cs = (aa_case *)realloc(cs, (cap *= 2) * sizeof *cs); }
            aa_case *c = &cs[n++];
            memset(c, 0, sizeof *c);
            for (int i = 0; i < AA_NPARAMS; i++) {
                char *t = aa_token(&cur);
                if (aa_params[i].buffer) c->in[i] = aa_bytes(t, &c->len[i]);
                else c->s[i] = strtoull(t, NULL, 16);
            }
        } else if (line[0] == 'E' && n) {
            aa_case *c = &cs[n - 1];
            char *t = aa_token(&cur);
            c->ret = t[0] == '-' ? 0 : strtoull(t, NULL, 16);
            for (int i = 0; i < AA_NPARAMS; i++)
                if (aa_params[i].buffer && aa_params[i].access) { size_t k; c->out[i] = aa_bytes(aa_token(&cur), &k); }
            c->expect = 1;
        }
    }
    *out = cs;
    return n;
}

static aa_region aa_alloc(size_t len, int mode) {
    size_t pg = aa_page(), body = (len + AA_CANARY + pg - 1) / pg * pg;
    aa_region r = {0};
    if (mode == AA_FREE) {
        r.total = len + 2 * AA_CANARY;
        r.base = (uint8_t *)malloc(r.total + 64);
        r.data = r.base + AA_CANARY;
        return r;
    }
    r.total = body + pg;
    r.base = aa_map(r.total);
    if (mode == AA_TAIL) { aa_protect(r.base + body, pg); r.data = r.base + body - len; r.canary = r.data - AA_CANARY; }
    else { aa_protect(r.base, pg); r.data = r.base + pg; r.canary = r.data + len; }
    memset(r.canary, 0xcd, AA_CANARY);
    return r;
}

static int aa_canary_ok(const aa_region *r) {
    for (int i = 0; r->canary && i < AA_CANARY; i++) if (r->canary[i] != 0xcd) return 0;
    return 1;
}

static void aa_free(aa_region *r, int mode) { if (mode == AA_FREE) free(r->base); else aa_unmap(r->base, r->total); }

typedef struct { uint64_t ret; uint8_t *out[AA_MAXP]; int canary_bad, ymm_dirty; uint64_t clobbered; } aa_result;

static aa_result aa_run(const aa_variant *v, const aa_case *c, int mode) {
    aa_region rg[AA_MAXP];
    void *p[AA_MAXP] = {0};
    aa_result res = {0};
    for (int i = 0; i < AA_NPARAMS; i++) {
        if (!aa_params[i].buffer) continue;
        rg[i] = aa_alloc(c->len[i], mode);
        if (aa_params[i].access == 2) memset(rg[i].data, 0xa5, c->len[i]);
        else if (c->len[i]) memcpy(rg[i].data, c->in[i], c->len[i]);
        p[i] = rg[i].data;
    }
    int checked = AA_CHECKABLE && mode != AA_FREE;
    aa_check_clobbered = 0;
    res.ret = aa_invoke(v->fn, c->s, p, checked, v->native);
    res.clobbered = checked ? aa_check_clobbered : 0;
    res.ymm_dirty = v->asm_kind && mode != AA_FREE ? aa_ymm_dirty() == 1 : 0;
    for (int i = 0; i < AA_NPARAMS; i++) {
        if (!aa_params[i].buffer) continue;
        res.canary_bad |= !aa_canary_ok(&rg[i]);
        if (aa_params[i].access) { res.out[i] = (uint8_t *)malloc(c->len[i] + 1); memcpy(res.out[i], rg[i].data, c->len[i]); }
        aa_free(&rg[i], mode);
    }
    return res;
}

static int aa_float_eq(uint64_t a, uint64_t b, int is64) {
    double x = is64 ? aa_f64(a) : aa_f32(a), y = is64 ? aa_f64(b) : aa_f32(b);
    if (isnan(x) && isnan(y)) return 1;
    if (a == b) return 1;
    if (AA_FLOAT_ULPS == 0) return 0;
    int64_t ia = is64 ? (int64_t)a : (int64_t)(int32_t)(uint32_t)a, ib = is64 ? (int64_t)b : (int64_t)(int32_t)(uint32_t)b;
    if ((ia < 0) != (ib < 0)) return x == y;
    return llabs(ia - ib) <= AA_FLOAT_ULPS;
}

static int aa_ret_eq(uint64_t a, uint64_t b) {
    if (AA_RET_FLOAT) return aa_float_eq(a, b, AA_RET_FLOAT == 8);
    uint64_t mask = AA_RET_SIZE >= 8 ? ~0ull : (1ull << (8 * AA_RET_SIZE)) - 1;
    return (a & mask) == (b & mask);
}

static int aa_out_eq(int i, const uint8_t *a, const uint8_t *b, size_t n) {
    int sz = aa_params[i].size;
    if (!aa_params[i].is_float || AA_FLOAT_ULPS == 0) return memcmp(a, b, n) == 0;
    for (size_t k = 0; k + (size_t)sz <= n; k += (size_t)sz) {
        uint64_t x = 0, y = 0;
        memcpy(&x, a + k, (size_t)sz);
        memcpy(&y, b + k, (size_t)sz);
        if (!aa_float_eq(x, y, sz == 8)) return 0;
    }
    return 1;
}

#include "aa_modes.h"

#endif
