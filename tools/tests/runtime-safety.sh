#!/usr/bin/env bash
set -euo pipefail

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
target=x86_64-unknown-linux-gnu
# Build-std needs nightly's own dependencies outside Nova's vendored source
# replacement. Point Cargo at the actual runtime sources without copying them.
cd "$(mktemp -d "${RUNNER_TEMP:-/tmp}/nova-safety.XXXXXX")"
printf 'Runtime safety workspace: %s\n' "$PWD"
cat >Cargo.toml <<EOF
[package]
name = "nova-runtime-safety"
version = "0.0.0"
edition = "2021"

[lib]
path = "$repo/crates/nova-runtime/src/lib.rs"

[[test]]
name = "memory"
path = "$repo/crates/nova-cli/runtime/stage_a.rs"
EOF

case ${1:-} in
    miri)
        MIRIFLAGS=-Zmiri-strict-provenance cargo +nightly miri test --test memory -- \
            --exact tests::array_storage_preserves_aligned_pointer_values_after_detach_and_growth \
            map_tests::collision_replacement_and_removal_transfer_each_owner_once \
            map_tests::growth_preserves_value_storage_and_reuses_vacant_slots \
            shared_tests::weak_upgrade_races_the_last_strong_without_resurrection \
            shared_tests::concurrent_strong_and_weak_releases_drop_and_free_once \
            | tee memory.log
        grep -Fq 'test result: ok. 5 passed;' memory.log
        ;;
    tsan)
        TSAN_OPTIONS=halt_on_error=1 RUSTFLAGS=-Zsanitizer=thread \
            cargo +nightly test -Zbuild-std --target "$target" --lib -- --test-threads=1
        ;;
    *) echo "usage: $0 miri|tsan" >&2; exit 2 ;;
esac
