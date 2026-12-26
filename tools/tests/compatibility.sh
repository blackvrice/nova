#!/bin/sh
# Compare two Nova executables on the same source and package inputs.
set -eu
if [ "$#" -ne 2 ]; then
    printf '%s\n' 'usage: sh tools/tests/compatibility.sh <old-nova> <new-nova>' >&2
    exit 2
fi
repo=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
baseline=$(realpath -- "$1")
candidate=$(realpath -- "$2")
mkdir -p "$repo/target"
scratch=$(mktemp -d "$repo/target/compat.XXXXXXXX")
cp -R "$repo/examples/packages" "$scratch/packages"
mkdir "$scratch/cache"
export NOVA_OBJECT_CACHE="$scratch/cache"
cd "$scratch"

"$baseline" version --format json >old.version.json
"$candidate" version --format json >new.version.json
for field in language_version llvm_version; do
    old=$(sed -n "s/.*\"$field\":\([^,}]*\).*/\1/p" old.version.json)
    new=$(sed -n "s/.*\"$field\":\([^,}]*\).*/\1/p" new.version.json)
    test -n "$old"
    if [ "$field" = language_version ] && [ "$old" = '"0.1"' ] && [ "$new" = '"0.2"' ]; then
        grep -Fq '"default_edition":"0.1"' new.version.json
        grep -Fq '"supported_editions":["0.1","0.2"]' new.version.json
    else
        test "$old" = "$new"
    fi
done

# These fixtures run on the pinned baseline in CI, including ownership traces.
stage_d="$repo/tools/tests/fixtures/stage-d"
set -- "$stage_d/classes.nova" "$stage_d/generic-enums.nova" "$stage_d/generic-structs.nova" \
    "$stage_d/generics.nova" "$stage_d/interfaces.nova" "$stage_d/lambdas.nova" \
    "$stage_d/pure.nova" "$stage_d/shared.nova" \
    "$repo/examples/utf8.nova" "$repo/examples/primitives.nova" "$repo/examples/sums.nova"
# The 0.2 examples require the edition marker and its output semantics.
if grep -Fq '"language_version":"0.2"' old.version.json; then
    case $(uname -s) in
        Linux) host=linux ;;
        MINGW*|MSYS*) host=windows ;;
        *) echo "unsupported native host" >&2; exit 2 ;;
    esac
    v02="$repo/examples/v02"
    for name in calculator captured_visits collections file_processor game_simulation \
        generic_library generic_visits inventory_system list_visits map_visits \
        mutual_visits object_oriented recursive_visits span_visits student_management \
        todo_list vector_math "c_interop/$host"; do
        set -- "$@" "$v02/$name.nova"
    done
    cp -R "$v02/package" "$scratch/checkout"
fi
for input do
    test -f "${input%.nova}.stdout.txt"
done
printf 'Checking %s fixtures per compiler and profile.\n' "$#"
for profile in debug release; do
    for compiler in "$baseline" "$candidate"; do
        "$compiler" test "$@" --profile "$profile" --jobs 2
        if [ -d checkout ]; then
            "$compiler" run --manifest-path checkout/nova.toml --offline --profile "$profile" >checkout.out
            cmp checkout/src/main.stdout.txt checkout.out
        fi
    done
done

printf 'func f() -> int { return false }\n' >reject.nova
for epoch in old new; do
    if [ "$epoch" = old ]; then compiler="$baseline"; else compiler="$candidate"; fi
    status=0
    "$compiler" check reject.nova --diagnostic-format json >"$epoch.reject.out" 2>"$epoch.reject.json" || status=$?
    test "$status" -eq 1
    test ! -s "$epoch.reject.out"
    grep -F '"code":"N2101"' "$epoch.reject.json" >/dev/null
done
cmp old.reject.json new.reject.json

"$baseline" lock --manifest-path packages/app/nova.toml --offline
cp packages/app/nova.lock old.nova.lock
"$candidate" lock --manifest-path packages/app/nova.toml --locked --offline
cmp old.nova.lock packages/app/nova.lock
for epoch in old new; do
    if [ "$epoch" = old ]; then compiler="$baseline"; else compiler="$candidate"; fi
    for state in miss hit; do
        "$compiler" run --manifest-path packages/app/nova.toml --locked --offline -v >"$epoch.$state.out" 2>"$epoch.$state.err"
        grep -Fx "object cache: $state" "$epoch.$state.err" >/dev/null
        test "$(cat "$epoch.$state.out")" = result42
    done
done
grep -F '"compiler_build":"' packages/app/target/nova-build-v1/*/module.metadata.json >/dev/null
"$candidate" clean --manifest-path packages/app/nova.toml
test -z "$(find packages/app/target/nova-build-v1 -mindepth 1 -print -quit)"
cmp old.nova.lock packages/app/nova.lock

# Compile the actual build script and exercise it on a clean source snapshot.
rustc --edition 2021 "$repo/crates/nova-cli/build.rs" -o "$scratch/fingerprint"
identity="$scratch/identity"
crate="$identity/crates/nova-cli"
mkdir -p "$crate/src/target" "$crate/target/native" "$identity/.cargo" "$identity/vendor"
cp -R "$repo/crates/nova-cli/runtime" "$crate/runtime"
mkdir "$scratch/out"
touch "$identity/Cargo.toml" "$identity/Cargo.lock" "$identity/.cargo/config.toml" "$crate/Cargo.toml"
printf '%s\n' 'fn old_source() {}' >"$crate/src/target/abi.rs"
fingerprint() {
    OUT_DIR="$scratch/out" CARGO_MANIFEST_DIR="$crate" "$scratch/fingerprint" | sed -n 's/^cargo:rustc-env=NOVA_COMPILER_BUILD=//p'
}
before=$(fingerprint)
test -n "$before"
grep -F "static TRANSITIONS:" "$scratch/out/runtime.rs" >/dev/null
printf '%s\n' 'fn generated_runtime() {}' >"$crate/target/native/runtime.rs"
test "$(fingerprint)" = "$before"
printf '%s\n' 'fn new_source() {}' >"$crate/src/target/abi.rs"
after=$(fingerprint)
test -n "$after"
test "$after" != "$before"
printf '%s\n' "Compatibility checks passed. Results: $scratch"
