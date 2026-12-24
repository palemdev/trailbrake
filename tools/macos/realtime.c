// For the thread of the car, which has a tick each millisecond. See realtime.py.
#include <mach/mach.h>
#include <mach/mach_time.h>
#include <mach/thread_policy.h>
#include <pthread.h>

void tb_macos_realtime(void);

// If macOS refuses, the thread stays an ordinary one, and the game runs all the same.
void tb_macos_realtime(void) {
    mach_timebase_info_data_t base;
    if (mach_timebase_info(&base) != KERN_SUCCESS) return;
    const double per_us = 1000.0 * base.denom / base.numer;
    thread_time_constraint_policy_data_t policy = {
        .period = (uint32_t)(1000 * per_us),
        .computation = (uint32_t)(200 * per_us),
        .constraint = (uint32_t)(500 * per_us),
        .preemptible = TRUE,
    };
    (void)thread_policy_set(pthread_mach_thread_np(pthread_self()), THREAD_TIME_CONSTRAINT_POLICY,
                            (thread_policy_t)&policy, THREAD_TIME_CONSTRAINT_POLICY_COUNT);
}
