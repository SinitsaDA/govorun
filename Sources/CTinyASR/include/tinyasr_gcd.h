#ifndef TINYASR_GCD_H
#define TINYASR_GCD_H

#include "tinyasr.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Enables Grand Central Dispatch parallel_for on Apple Silicon performance cores.
 * Returns the number of performance cores configured (at least 1). */
uint32_t tinyasr_enable_gcd(tinyasr_models *m);

#ifdef __cplusplus
}
#endif

#endif
