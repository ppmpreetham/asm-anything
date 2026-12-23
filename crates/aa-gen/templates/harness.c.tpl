#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
{{features}}#include "aa_runtime.h"

void *aa_check_target;
uint64_t aa_check_clobbered;
void aa_checked_call(void);

{{decls}}

#define AA_NPARAMS {{nparams}}
#define AA_NVARIANTS {{nvariants}}
#define AA_RET_SIZE {{ret_size}}
#define AA_RET_FLOAT {{ret_float}}
#define AA_FLOAT_ULPS {{ulps}}
#define AA_CHECKABLE {{checkable}}

static const aa_param aa_params[] = {{{params}}};
static const aa_variant aa_variants[] = {
    {{variants}}
};

{{invoke}}
#include "aa_harness.h"
