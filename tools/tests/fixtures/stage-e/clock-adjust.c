#define _GNU_SOURCE
#include <errno.h>
#include <stdatomic.h>
#include <stdint.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

static _Atomic int64_t wall_seconds;

void clock_fixture_set_wall(int64_t seconds) {
    atomic_store_explicit(&wall_seconds, seconds, memory_order_relaxed);
}

void clock_fixture_pause(void) {
    struct timespec remaining = {.tv_sec = 0, .tv_nsec = 2000000};
    while (nanosleep(&remaining, &remaining) == -1 && errno == EINTR) {}
}

int clock_gettime(clockid_t clock, struct timespec *result) {
    int64_t seconds = atomic_load_explicit(&wall_seconds, memory_order_relaxed);
    if (clock == CLOCK_REALTIME && seconds != 0) {
        result->tv_sec = (time_t)seconds;
        result->tv_nsec = 123000000;
        return 0;
    }
    return (int)syscall(SYS_clock_gettime, clock, result);
}
