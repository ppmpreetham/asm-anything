#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#define AA_REFERENCE 1
#define main aa_original_main
#include "{{source}}"
#undef main

#ifdef __cplusplus
extern "C"
#endif
{{prototype}} {
    {{body}}
}
