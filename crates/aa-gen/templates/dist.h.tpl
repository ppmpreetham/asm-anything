#ifndef {{guard}}
#define {{guard}}
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
{{features}}
{{runtime}}
#ifdef __cplusplus
extern "C" {
#endif

typedef {{ret}} (AA_KABI *aa_{{unit}}_fn)({{params}});

#if !defined(_MSC_VER) || defined(__clang__)
{{asm}}#endif

{{intrinsics}}
static aa_{{unit}}_fn aa_{{unit}}_pick(void) {
    uint64_t cpu = aa_cpu_features();
    (void)cpu;
{{picks}}    return NULL;
}

static aa_{{unit}}_fn aa_{{unit}}_resolve(void) {
    static aa_{{unit}}_fn cached;
    static int ready;
    if (!ready) { cached = aa_{{unit}}_pick(); ready = 1; }
    return cached;
}

#ifdef __cplusplus
}
#endif
#endif
