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
for field in language_version runtime_abi llvm_version; do
    old=$(sed -n "s/.*\"$field\":\([^,}]*\).*/\1/p" old.version.json)
    new=$(sed -n "s/.*\"$field\":\([^,}]*\).*/\1/p" new.version.json)
    test -n "$old"
    test "$old" = "$new"
done

# Fixture stdout includes drop traces and ownership-sensitive output.
for profile in debug release; do
    for compiler in "$baseline" "$candidate"; do
        "$compiler" test "$repo"/tools/tests/fixtures/stage-d/*.nova \
            "$repo/examples/utf8.nova" "$repo/examples/primitives.nova" \
            "$repo/examples/sums.nova" --profile "$profile" --jobs 2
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
printf '%s\n' "Compatibility checks passed. Results: $scratch"
