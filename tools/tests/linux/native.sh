#!/bin/sh
# Run inside a fresh source tree with the network disabled.
set -eu
rustc --version
"$NOVA_CLANG" --version
cargo build --locked --offline -p nova-cli
cargo test --locked --offline -p nova-cli --test lsp
cargo test --locked --offline -p nova-cli --test native_linux -- --ignored process_streams_return_broken_pipe_on_linux
cargo test --locked --offline -p nova-cli --test native_profiles -- --ignored
install_root=$(mktemp -d "$PWD/target/linux-install.XXXXXXXX")
cargo install --locked --offline --path crates/nova-cli --root "$install_root" --target-dir target
cargo bench --locked --offline -p nova-cli --bench conformance -- 1
nova="$install_root/bin/nova"
mkdir "$install_root/release"
cp -- "$nova" "$install_root/release/nova"
"$nova" version --format json >"$install_root/release/version.json"
(cd "$install_root/release" && sha256sum nova version.json >SHA256SUMS && sha256sum -c SHA256SUMS)
mkdir -p "target/linux smoke/cache"
export NOVA_OBJECT_CACHE="$PWD/target/linux smoke/cache"
cd "target/linux smoke"
cp -R ../../examples/packages .
"$nova" lock --manifest-path packages/app/nova.toml --offline
"$nova" doc ../../examples/api.nova -o api.html
grep -F 'Counter::add' api.html >/dev/null
cat >lint-demo.nova <<'NOVA'
func report() -> int {
    print("initializer")
    return 42
}
func main() { let unused = report() }
NOVA
"$nova" run lint-demo.nova >lint.before
"$nova" lint lint-demo.nova --deny unused-local --fix
"$nova" fmt lint-demo.nova
"$nova" run lint-demo.nova >lint.after
cmp lint.before lint.after
grep -Fx 'initializer' lint.after >/dev/null
"$nova" test --manifest-path packages/verify/nova.toml --jobs 2 --offline
"$nova" run ../../examples/arguments.nova -- 'a b' '한글' --flag >args.actual
printf '3\na b\n한글\n--flag\n' >args.expected
cmp args.expected args.actual
sed 's/library "ucrt"/library "m"/' ../../tools/tests/fixtures/stage-e/foreign-math.nova >math.nova
cp ../../tools/tests/fixtures/stage-e/foreign-math.stdout.txt math.stdout.txt
"$NOVA_CLANG" -std=c11 -Wall -Wextra -Werror -fPIC -shared \
    ../../tools/tests/fixtures/stage-e/clock-adjust.c -o libnova_clock_fixture.so
for profile in debug release; do
    "$nova" build ../../examples/hello.nova -o "안녕 $profile" --profile "$profile"
    test -x "안녕 $profile"
    test "$(./"안녕 $profile")" = 'Hello, Nova'
    "$nova" test math.nova ../../examples/utf8.nova ../../examples/graphemes.nova ../../examples/primitives.nova ../../examples/sums.nova \
        ../../examples/integer_parse.nova ../../examples/clock.nova ../../examples/random_secure.nova \
        ../../examples/random_seeded.nova ../../examples/array_new.nova ../../examples/array_get.nova ../../examples/map.nova ../../examples/map_keys.nova ../../examples/iterable.nova ../../examples/overloads.nova ../../examples/atomics.nova ../../examples/threads.nova \
        ../../examples/mutex.nova \
        ../../examples/string_bytes.nova ../../examples/string_slice.nova ../../examples/string_from_utf8.nova \
        ../../tools/tests/fixtures/stage-c/drop-order.nova ../../tools/tests/fixtures/stage-c/initializers.nova \
        ../../tools/tests/fixtures/stage-d/*.nova --profile "$profile" --jobs 2
    env -u NOVA_TEST_ENV_UNSET NOVA_TEST_ENV_PRESENT='한🙂' NOVA_TEST_ENV_EMPTY='' \
        NOVA_TEST_ENV_NONUNICODE="$(printf '\377')" \
        "$nova" test ../../examples/environment.nova --profile "$profile"
    "$nova" run ../../examples/file_lifecycle.nova --profile "$profile" -- "한글 파일 $profile.txt" >file.actual
    cmp ../../examples/file_lifecycle.stdout.txt file.actual
    test -f "한글 파일 $profile.txt"
    "$nova" run ../../examples/file_transfer.nova --profile "$profile" -- "한글 바이트 $profile.bin" >transfer.actual
    cmp ../../examples/file_transfer.stdout.txt transfer.actual
    printf 'A\000한\n' >stream.input
    "$nova" run ../../examples/streams.nova --profile "$profile" <stream.input >stream.out 2>stream.err
    cmp ../../examples/streams.stdout.txt stream.out
    cmp ../../examples/streams.stderr.txt stream.err
    LIBRARY_PATH="$PWD${LIBRARY_PATH:+:$LIBRARY_PATH}" \
        "$nova" build ../../tools/tests/fixtures/stage-e/clock-adjust.nova -o "clock-$profile" --profile "$profile"
    LD_LIBRARY_PATH="$PWD${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" LD_PRELOAD=./libnova_clock_fixture.so \
        "./clock-$profile" >clock.actual
    cmp ../../tools/tests/fixtures/stage-e/clock-adjust.stdout.txt clock.actual
    for state in miss hit; do
        "$nova" run --manifest-path packages/app/nova.toml --locked --offline --profile "$profile" -v >actual 2>cache.log
        grep -Fx "object cache: $state" cache.log
        test "$(cat actual)" = result42
    done
    metadata=$(grep -lF "\"profile\":\"$profile\"" packages/app/target/nova-build-v1/*/module.metadata.json | head -n 1)
    pin=$(sha256sum "$metadata")
    NOVA_OBJECT_CACHE_PIN="${pin%% *}" "$nova" run --manifest-path packages/app/nova.toml --locked --offline --profile "$profile" -v >actual 2>cache.log
    grep -Fx 'object cache: hit' cache.log
    test "$(cat actual)" = result42
    NOVA_OBJECT_CACHE_PIN=invalid "$nova" run --manifest-path packages/app/nova.toml --locked --offline --profile "$profile" -v >actual 2>cache.log
    grep -Fx 'object cache: miss' cache.log
    test "$(cat actual)" = result42
done
mkdir permission-case
printf 'test data\n' >permission-case/blocked
chmod 000 permission-case/blocked
cat >permission-case/check.nova <<'NOVA'
func main() {
    match File::open("permission-case/blocked", FileMode::Read) {
        Result::Error(IoError::OpenFailed(IoErrorKind::PermissionDenied, _)) => { print("permission denied") }
        _ => { print("unexpected result") }
    }
}
NOVA
"$nova" build permission-case/check.nova -o permission-case/check
if [ "$(id -u)" -eq 0 ]; then
    test "$(runuser -u nobody -- ./permission-case/check)" = 'permission denied'
else
    test "$(./permission-case/check)" = 'permission denied'
fi
for dir in packages/app/target/nova-build-v1/*; do
    test -x "$dir/nova-program"
    readelf -h "$dir/module.o" | grep -F ELF64
    grep -F 'x86_64-unknown-linux-gnu' "$dir/module.metadata.json" >/dev/null
done
"$nova" clean --manifest-path packages/app/nova.toml --dry-run
"$nova" clean --manifest-path packages/app/nova.toml
test -z "$(find packages/app/target/nova-build-v1 -mindepth 1 -print -quit)"
test -s packages/app/nova.lock
cargo uninstall --offline --root "$install_root" nova-cli
test ! -e "$nova"
archive=nova-linux-x64-gnu.tar.gz
(
    cd "$install_root"
    pack_release() {
        chmod 755 "$1/nova"
        chmod 644 "$1/SHA256SUMS" "$1/version.json"
        tar --format=gnu --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner \
            -C "$1" -cf "$2.tar" SHA256SUMS nova version.json
        gzip -n "$2.tar"
    }
    pack_release release nova-linux-x64-gnu
    mkdir repeat
    cp release/version.json release/nova release/SHA256SUMS repeat/
    touch -d @946684800 repeat/*
    chmod 600 repeat/*
    pack_release repeat repeat
    cmp "$archive" repeat.tar.gz
    sha256sum "$archive" >"$archive.sha256"
    sha256sum -c "$archive.sha256"
    mkdir unpacked
    tar -xf "$archive" -C unpacked
    cd unpacked
    sha256sum -c SHA256SUMS
    ./nova version --format json >version.actual
    cmp version.json version.actual
    cp ../../../examples/hello.nova hello.nova
    test "$(./nova run hello.nova --profile release)" = 'Hello, Nova'
)
if [ -n "${NOVA_RELEASE_EVIDENCE:-}" ]; then
    cp "$install_root/$archive" "$install_root/$archive.sha256" "$install_root/unpacked/version.json" "$NOVA_RELEASE_EVIDENCE/"
fi
printf '%s\n' 'Linux x86_64 GNU native checks and offline installation passed'
