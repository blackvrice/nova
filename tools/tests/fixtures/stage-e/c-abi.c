// No host headers. The same probe must compile for both supported x64 targets.
#define IDENTITY(name, T) T name(T value) { return value; }
IDENTITY(i8, signed char)
IDENTITY(u8, unsigned char)
IDENTITY(i16, short)
IDENTITY(u16, unsigned short)
IDENTITY(i32, int)
IDENTITY(u32, unsigned int)
IDENTITY(i64, long long)
IDENTITY(u64, unsigned long long)
IDENTITY(f32, float)
IDENTITY(f64, double)
void nothing(void) {}

struct Mixed { signed char a; unsigned short b; double c; int d; };
unsigned layout[] = {
    sizeof(struct Mixed), _Alignof(struct Mixed),
    __builtin_offsetof(struct Mixed, a), __builtin_offsetof(struct Mixed, b),
    __builtin_offsetof(struct Mixed, c), __builtin_offsetof(struct Mixed, d)
};
struct Mixed echo_mixed(struct Mixed value) { return value; }
