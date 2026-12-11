// The C entry point must translate every exception before returning to Nova.
namespace {
struct KnownError { int code; };
int active;
int cleanups;
struct Guard {
    Guard() { ++active; }
    ~Guard() { --active; ++cleanups; }
};

int operation(int mode) {
    Guard guard;
    if (mode == 1) throw KnownError{7};
    if (mode != 0) throw 99;
    return 42;
}
}

extern "C" int host_attempt(int mode) noexcept {
    try {
        return operation(mode);
    } catch (const KnownError &error) {
        return -error.code;
    } catch (...) {
        return -9;
    }
}

extern "C" int host_cleanups() noexcept {
    return active == 0 ? cleanups : -1;
}
