#!/usr/bin/env bash
set -euo pipefail

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
fixtures="$repo/tools/tests/fixtures/stage-c"
nova=${NOVA_ASAN_NOVA:-"$repo/target/debug/nova"}
clang=${NOVA_ASAN_CLANG:-clang}
rustc=(rustc +nightly)
if [[ -n ${NOVA_ASAN_RUSTC:-} ]]; then
    rustc=("$NOVA_ASAN_RUSTC")
fi
out_root=${NOVA_ASAN_OUT:-"$repo/target/stage-c-asan"}
target=x86_64-unknown-linux-gnu

mkdir -p -- "$out_root"
out=$(mktemp -d "$out_root/run.XXXXXX")
printf 'Stage C AddressSanitizer output: %s\n' "$out"
"$clang" --version | sed -n '1p'
"${rustc[@]}" --version

assert_instrumented() {
    local object=$1
    nm -u -- "$object" >"$object.symbols"
    if ! awk '/[[:space:]]__asan_(report|load|store)/ { found = 1 } END { exit !found }' "$object.symbols"; then
        printf 'Missing AddressSanitizer instrumentation in %s\n' "$object" >&2
        return 1
    fi
}

# Exercise the runtime protocol independently of generated Nova code. The
# test harness owns its main function and includes concurrent upgrade/drop.
for optimization in 0 2; do
    prefix="$out/handle-runtime-O$optimization"
    "${rustc[@]}" --edition 2021 --test --target "$target" -Zsanitizer=address \
        -Ccodegen-units=1 "-Copt-level=$optimization" \
        "--emit=link=$prefix,obj=$prefix.o" "$repo/crates/nova-cli/runtime/stage_a.rs"
    assert_instrumented "$prefix.o"
    ASAN_OPTIONS=halt_on_error=1:detect_leaks=1:detect_stack_use_after_return=1 \
        timeout --kill-after=5s 40s "$prefix" map_tests shared_tests class_tests thread_tests mutex_tests clock_values random_failure file_close_ file_write_ atomic_orders_ array_storage_ owned_array_callbacks_
    printf 'Runtime O%s passed\n' "$optimization"
done

# C calls the exported Nova ABI, which calls back into the host.
bridge="$repo/tools/tests/fixtures/stage-e/bridge"
"$nova" emit-ir "$bridge.nova" --target "$target" -o "$out/bridge.ll"
sed -E '/^define / s/ \{$/ sanitize_address {/' "$out/bridge.ll" >"$out/bridge.asan.ll"
for optimization in 0 2; do
    prefix="$out/bridge-O$optimization"
    host_flags=(-fsanitize=address,undefined -fno-sanitize-recover=undefined -Werror)
    "$clang" --target="$target" "-O$optimization" "${host_flags[@]}" \
        -c "$bridge.c" -o "$prefix.host.o"
    assert_instrumented "$prefix.host.o"
    "$clang" --target="$target" "-O$optimization" "${host_flags[@]}" \
        -std=c++17 -fexceptions -fcxx-exceptions -c "$bridge.cpp" -o "$prefix.shim.o"
    for object in "$prefix.host.o" "$prefix.shim.o"; do
        nm -u -- "$object" >"$object.symbols"
        if ! grep -q '__ubsan_handle_.*_abort' "$object.symbols"; then
            printf 'Missing fatal UBSan instrumentation in %s\n' "$object" >&2
            exit 1
        fi
    done
    "$clang" --target="$target" "-O$optimization" -fsanitize=address -Werror \
        -c "$out/bridge.asan.ll" -o "$prefix.nova.o"
    "${rustc[@]}" --edition 2021 --target "$target" --crate-name nova_bridge_runtime \
        -Zsanitizer=address -Zexternal-clangrt -Cpanic=abort "-Copt-level=$optimization" \
        "-Clinker=$clang" -Clink-arg=-fsanitize=address,undefined "-Clink-arg=$prefix.nova.o" \
        "-Clink-arg=$prefix.host.o" "-Clink-arg=$prefix.shim.o" -Clink-arg=-lstdc++ \
        -o "$prefix" "$bridge.rs"
    ASAN_OPTIONS=halt_on_error=1:detect_leaks=1:detect_stack_use_after_return=1 \
        timeout --kill-after=5s 40s "$prefix"
    printf 'C bridge O%s passed\n' "$optimization"
done

sources=("$fixtures"/*.nova)
sources+=("$@")
for source in "${sources[@]}"; do
    name=$(basename -- "$source" .nova)
    expected="${source%.nova}.stdout.txt"
    "$nova" emit-ir "$source" --executable --target "$target" -o "$out/$name.ll"
    # Clang's ASan pass instruments definitions with this LLVM function attribute.
    sed -E '/^define / s/ \{$/ sanitize_address {/' "$out/$name.ll" >"$out/$name.asan.ll"

    for optimization in 0 2; do
        prefix="$out/$name-O$optimization"
        "$clang" --target="$target" "-O$optimization" -fsanitize=address -Werror \
            -c "$out/$name.asan.ll" -o "$prefix.nova.o"
        assert_instrumented "$prefix.nova.o"

        # Use Clang's runtime for both instrumented inputs, including Rust's allocations.
        "${rustc[@]}" --edition 2021 --target "$target" --crate-name nova_stage_c_runtime \
            -Zsanitizer=address -Zexternal-clangrt -Cpanic=abort "-Copt-level=$optimization" \
            "-Clinker=$clang" -Clink-arg=-fsanitize=address "-Clink-arg=$prefix.nova.o" \
            --out-dir "$out" "--emit=link=$prefix,obj=$prefix.runtime.o" "$repo/crates/nova-cli/runtime/stage_a.rs"
        assert_instrumented "$prefix.runtime.o"

        if ! ASAN_OPTIONS=halt_on_error=1:detect_leaks=1:detect_stack_use_after_return=1 \
            timeout --kill-after=5s 40s "$prefix" >"$prefix.stdout" 2>"$prefix.stderr" || [[ -s "$prefix.stderr" ]]; then
            cat -- "$prefix.stderr" >&2
            printf 'AddressSanitizer execution failed for %s at O%s\n' "$name" "$optimization" >&2
            exit 1
        fi
        diff -u -- "$expected" "$prefix.stdout"
        printf '%s O%s passed\n' "$name" "$optimization"
    done
done
