// Keep the fixture freestanding for the Clang-only Windows toolchain.
typedef signed char int8_t;
typedef unsigned short uint16_t;
typedef int int32_t;
_Static_assert(sizeof(int8_t) == 1 && sizeof(uint16_t) == 2 && sizeof(int32_t) == 4, "C scalar widths");

extern int8_t bridge_i8(int8_t);
extern uint16_t bridge_u16(uint16_t);
extern double bridge_f64(double, double, int32_t);
extern void bridge_notify(int32_t);
extern int32_t bridge_resource(int32_t, int32_t);
extern int32_t bridge_first(const int32_t *, int32_t);
extern void *bridge_address(void *);
extern int32_t bridge_run(int32_t);
extern int32_t bridge_parallel(void);
extern int32_t bridge_guarded(int32_t);
extern int32_t host_cleanups(void);
extern int32_t bridge_visit(void *, int8_t);

static int32_t payload, live, releases, reads, invalid, buffers;
static int32_t in_callback, visits;

int32_t host_step(void *ctx, int8_t step) {
    if (!in_callback || ctx != &payload || !live) {
        ++invalid;
        return -99;
    }
    ++visits;
    payload += step;
    return payload;
}

typedef int32_t (*visitor)(void *, int8_t);

// Synchronous borrow. Neither the callback nor the context is retained.
int32_t host_apply(int8_t step, visitor callback, void *ctx) {
    if (!live || ctx != &payload || callback != bridge_visit || step != -3) return -98;
    in_callback = 1;
    int32_t first = callback(ctx, step);
    int32_t second = callback(ctx, 7);
    in_callback = 0;
    if (first != second - 7 || !live) return -97;
    return second;
}

void *host_acquire(int32_t value) {
    if (value < 0) return 0;
    if (live) ++invalid;
    live = 1;
    payload = value;
    return &payload;
}

int32_t host_read(void *handle) {
    if (handle != &payload || !live) ++invalid;
    ++reads;
    return payload;
}

void host_release(void *handle) {
    if (handle != &payload || !live || in_callback) ++invalid;
    live = 0;
    ++releases;
}

int32_t host_first(const int32_t *buffer) {
    ++buffers;
    return *buffer;
}

static int32_t seen;

void host_observe(int32_t value) {
    seen = value;
}

int bridge_check(void) {
    if (bridge_i8(-128) != -128 || bridge_i8(127) != 127) return 1;
    if (bridge_u16(65535) != 65535 || bridge_u16(0) != 0) return 2;
    if (bridge_f64(-1.25, 4.5, 0) != -1.25) return 3;
    if (bridge_f64(-1.25, 4.5, 1) != 4.5) return 4;
    bridge_notify(-127);
    if (seen != -127) return 5;
    bridge_notify(100000);
    if (seen != 100000) return 6;
    if (bridge_resource(-1, 0) != -1 || live || reads || releases) return 7;
    if (bridge_resource(42, 0) != 42 || live || reads != 1 || releases != 1) return 8;
    if (bridge_resource(7, 1) != -2 || live || reads != 1 || releases != 2 || invalid) return 9;
    int32_t value = 89;
    if (bridge_first(0, 4) != -1 || bridge_first(&value, -1) != -2) return 10;
    if (bridge_first(&value, 3) != -2 || buffers) return 11;
    if (bridge_first(&value, 4) != 89 || buffers != 1) return 12;
    if (bridge_address(&value) != &value || bridge_address(0) != 0) return 13;
    if (bridge_visit(0, 1) != -3 || visits) return 14;
    if (bridge_run(-1) != -1 || visits || releases != 2) return 15;
    if (bridge_run(38) != 42 || visits != 2 || releases != 3 || live || invalid) return 16;
    if (bridge_guarded(0) != 52 || host_cleanups() != 1 || releases != 4 || live) return 17;
    if (bridge_guarded(1) != -7 || host_cleanups() != 2 || releases != 5 || live) return 18;
    if (bridge_guarded(2) != -9 || host_cleanups() != 3 || releases != 6 || live) return 19;
    if (reads != 2 || invalid) return 20;
    if (bridge_parallel() != 204) return 21;
    return 0;
}

// The real Nova runtime supplies main and the drop-depth guards.
extern void exit(int);
void nova_stage_a_entry(void) {
    int status = bridge_check();
    if (status) exit(status);
}
