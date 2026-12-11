// Keep the fixture freestanding for the Clang-only Windows toolchain.
typedef signed char int8_t;
typedef unsigned short uint16_t;
typedef int int32_t;
_Static_assert(sizeof(int8_t) == 1 && sizeof(uint16_t) == 2 && sizeof(int32_t) == 4, "C scalar widths");

extern int8_t bridge_i8(int8_t);
extern uint16_t bridge_u16(uint16_t);
extern double bridge_f64(double, double, int32_t);
extern void bridge_notify(int32_t);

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
    return 0;
}

#ifdef BRIDGE_STANDALONE
int main(void) {
    return bridge_check();
}
#endif
