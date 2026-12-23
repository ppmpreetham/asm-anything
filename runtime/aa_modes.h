static void aa_hexout(const uint8_t *b, size_t n) {
    if (!n) { fputs(" -", stdout); return; }
    putchar(' ');
    for (size_t i = 0; i < n; i++) printf("%02x", b[i]);
}

static int aa_available(const aa_variant *v, uint64_t cpu) { return (v->mask & cpu) == v->mask; }

static void aa_mode_list(uint64_t cpu) {
    for (int k = 0; k < AA_NVARIANTS; k++) printf("VARIANT %s %d\n", aa_variants[k].name, aa_available(&aa_variants[k], cpu));
}

static void aa_mode_record(aa_case *cs, size_t n) {
    for (size_t i = 0; i < n; i++) {
        aa_result r = aa_run(&aa_variants[0], &cs[i], AA_FREE);
        printf("E ");
        if (AA_RET_SIZE) printf("%llx", (unsigned long long)r.ret); else putchar('-');
        for (int p = 0; p < AA_NPARAMS; p++) if (aa_params[p].buffer && aa_params[p].access) aa_hexout(r.out[p], cs[i].len[p]);
        putchar('\n');
    }
}

#define AA_FAIL(...) do { if (loud) printf(__VA_ARGS__); return 0; } while (0)

static int aa_judge(size_t i, const aa_variant *v, const aa_case *c, const aa_result *want, const aa_result *got, int mode, int loud) {
    const char *where = mode == AA_TAIL ? "tail" : "head";
    if (got->clobbered) { AA_FAIL("FAIL %zu %s abi clobbered-callee-saved-mask=%llx\n", i, v->name, (unsigned long long)got->clobbered); }
    if (got->canary_bad) { AA_FAIL("FAIL %zu %s canary wrote-outside-buffer(%s)\n", i, v->name, where); }
    if (got->ymm_dirty) { AA_FAIL("FAIL %zu %s ymm missing-vzeroupper\n", i, v->name); }
    if (AA_RET_SIZE && !aa_ret_eq(want->ret, got->ret)) { AA_FAIL("FAIL %zu %s ret want=%llx got=%llx\n", i, v->name, (unsigned long long)want->ret, (unsigned long long)got->ret); }
    for (int p = 0; p < AA_NPARAMS; p++)
        if (aa_params[p].buffer && aa_params[p].access && !aa_out_eq(p, want->out[p], got->out[p], c->len[p])) { AA_FAIL("FAIL %zu %s out param=%d\n", i, v->name, p); }
    return 1;
}

static void aa_release(aa_result *r) { for (int p = 0; p < AA_NPARAMS; p++) free(r->out[p]); }

static void aa_mode_compare(aa_case *cs, size_t n, uint64_t cpu, int live) {
    for (int k = 1; k < AA_NVARIANTS; k++) {
        const aa_variant *v = &aa_variants[k];
        if (!aa_available(v, cpu)) { printf("SKIP %s cpu\n", v->name); continue; }
        size_t ok = 0, fails = 0;
        for (size_t i = 0; i < n; i++) {
            aa_result want = {0};
            if (live) want = aa_run(&aa_variants[0], &cs[i], AA_FREE);
            else { want.ret = cs[i].ret; memcpy(want.out, cs[i].out, sizeof want.out); }
            int good = 1;
            for (int mode = AA_TAIL; mode <= AA_HEAD && good; mode++) {
                fprintf(stderr, "AT %zu %s %d\n", i, v->name, mode);
                aa_result got = aa_run(v, &cs[i], mode);
                good = aa_judge(i, v, &cs[i], &want, &got, mode, fails < 20);
                aa_release(&got);
            }
            if (live) aa_release(&want);
            ok += (size_t)good;
            fails += (size_t)!good;
        }
        printf("PASS %s %zu %zu\n", v->name, ok, n);
    }
}

static void aa_mode_bench(aa_case *cs, size_t n, uint64_t cpu, double ms) {
    void **ptrs = (void **)calloc(n * AA_MAXP, sizeof(void *));
    for (size_t i = 0; i < n; i++)
        for (int p = 0; p < AA_NPARAMS; p++)
            if (aa_params[p].buffer) {
                uint8_t *b = (uint8_t *)malloc(cs[i].len[p] + 64);
                if (cs[i].len[p]) memcpy(b, cs[i].in[p], cs[i].len[p]);
                ptrs[i * AA_MAXP + p] = b;
            }
    volatile uint64_t sink = 0;
    for (int k = 0; k < AA_NVARIANTS; k++) {
        const aa_variant *v = &aa_variants[k];
        if (!aa_available(v, cpu)) { printf("SKIP %s cpu\n", v->name); continue; }
        double best = 1e300;
        uint64_t sweeps = 0;
        for (int rep = 0; rep < 5; rep++) {
            uint64_t start = aa_now_ns(), end = start, count = 0;
            while ((double)(end - start) < ms * 2e5) {
                for (size_t i = 0; i < n; i++) sink += aa_invoke(v->fn, cs[i].s, &ptrs[i * AA_MAXP], 0, v->native);
                count++;
                end = aa_now_ns();
            }
            double per = (double)(end - start) / (double)count;
            if (per < best) best = per;
            sweeps += count;
        }
        printf("BENCH %s %.1f %llu\n", v->name, best, (unsigned long long)sweeps);
    }
    (void)sink;
}

static char *aa_slurp(const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) { fprintf(stderr, "cannot open %s\n", path); exit(2); }
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    fseek(f, 0, SEEK_SET);
    char *s = (char *)malloc((size_t)n + 1);
    s[fread(s, 1, (size_t)n, f)] = 0;
    fclose(f);
    return s;
}

int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IOFBF, 1 << 16);
    uint64_t cpu = aa_cpu_features();
    if (argc < 2 || !strcmp(argv[1], "list")) { aa_mode_list(cpu); return 0; }
    if (argc < 3) { fprintf(stderr, "usage: harness list|record|check|live|bench FILE [MS]\n"); return 2; }
    aa_case *cs;
    size_t n = aa_parse(aa_slurp(argv[2]), &cs);
    if (!strcmp(argv[1], "record")) aa_mode_record(cs, n);
    else if (!strcmp(argv[1], "check")) aa_mode_compare(cs, n, cpu, 0);
    else if (!strcmp(argv[1], "live")) aa_mode_compare(cs, n, cpu, 1);
    else if (!strcmp(argv[1], "bench")) aa_mode_bench(cs, n, cpu, argc > 3 ? atof(argv[3]) : 200.0);
    else { fprintf(stderr, "unknown mode %s\n", argv[1]); return 2; }
    return 0;
}
