#include "tinyasr_gcd.h"
#include <dispatch/dispatch.h>
#include <sys/sysctl.h>

static void gcd_parallel_for(void *user, size_t n, tinyasr_task task, void *ctx) {
    (void)user;
    dispatch_apply_f(n, DISPATCH_APPLY_AUTO, ctx, task);
}

uint32_t tinyasr_enable_gcd(tinyasr_models *m) {
    uint32_t pcores = 0;
    size_t sz = sizeof(pcores);
    if (sysctlbyname("hw.perflevel0.physicalcpu", &pcores, &sz, NULL, 0) != 0 || pcores == 0) {
        if (sysctlbyname("hw.physicalcpu", &pcores, &sz, NULL, 0) != 0 || pcores == 0) {
            pcores = 4;
        }
    }
    if (pcores > 8) {
        pcores = 8;
    }
    if (m != NULL && pcores > 1) {
        tinyasr_set_parallel_for(m, gcd_parallel_for, NULL, pcores);
    }
    return pcores;
}
