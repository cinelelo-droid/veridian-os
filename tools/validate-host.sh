#!/usr/bin/env bash
# Reproducible host/freestanding gates for the Solo-derived baseline.
set -euo pipefail
IFS=$'\n\t'

fail() {
    printf 'validate-host: %s\n' "$*" >&2
    exit 1
}

run() {
    printf '+'
    printf ' %q' "$@"
    printf '\n'
    "$@"
}

script_dir=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
root=$(CDPATH= cd -- "$script_dir/.." && pwd -P)
cd -- "$root"

[[ -f Cargo.toml && -f Cargo.lock ]] || fail 'repository root not found'
[[ -f rust-toolchain.toml ]] || fail 'rust-toolchain.toml not found'
[[ -f kernel/tests/r01a-host/Cargo.toml ]] || fail 'host harness not found'
[[ -f kernel/tests/r01a-host/Cargo.lock ]] || fail 'host harness lockfile not found'

# Read the repository pin instead of accepting whichever toolchain is default.
channel=''
while IFS= read -r line; do
    line=${line%$'\r'}
    case "$line" in
        'channel = "'*'"')
            channel=${line#'channel = "'}
            channel=${channel%'"'}
            ;;
    esac
done < rust-toolchain.toml
[[ -n "$channel" ]] || fail 'toolchain channel missing from rust-toolchain.toml'
readonly channel

# Caller-specific target/flag overrides must not change the validated profiles.
unset CARGO_BUILD_TARGET CARGO_ENCODED_RUSTFLAGS RUSTFLAGS
export CARGO_TARGET_DIR="$root/target"
export CARGO_NET_RETRY=3

for command in cargo rustup rustc; do
    command -v "$command" >/dev/null 2>&1 || fail "$command not found"
done

run rustc "+$channel" --version --verbose
run cargo "+$channel" --version
installed_targets=$(rustup target list --toolchain "$channel" --installed)
for target in x86_64-unknown-none x86_64-unknown-uefi; do
    case $'\n'"$installed_targets"$'\n' in
        *$'\n'"$target"$'\n'*) ;;
        *) fail "pinned toolchain lacks $target; install it with: rustup target add --toolchain $channel $target" ;;
    esac
done

# Cargo discovers configuration from the working directory, not the manifest.
# Canonical: cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --locked
# Run outside the checkout so this std-based, standalone workspace does not
# inherit the root [unstable] build-std setting. Keep the canonical test
# arguments and the 16 MiB stack required by the large host fixtures.
host_manifest="$root/kernel/tests/r01a-host/Cargo.toml"
host_target="$root/kernel/tests/r01a-host/target"
host_cwd=$(mktemp -d /tmp/veridian-host.XXXXXX)
trap 'rm -rf -- "$host_cwd"' EXIT
(
    cd -- "$host_cwd"
    run env RUST_MIN_STACK=16777216 CARGO_TARGET_DIR="$host_target" \
        cargo "+$channel" test --manifest-path "$host_manifest" --locked -- --test-threads=1

    run rustc "+$channel" --edition 2024 --test "$root/init/tests/shell_commands.rs" \
        -o "$host_target/shell_commands_host_tests.exe"
    run "$host_target/shell_commands_host_tests.exe"

    run rustc "+$channel" --edition 2024 --test "$root/init/tests/command_history.rs" \
        -o "$host_target/command_history_host_tests.exe"
    run "$host_target/command_history_host_tests.exe"

    run env CARGO_TARGET_DIR="$root/target" cargo "+$channel" test \
        --manifest-path "$root/crates/microtensor-kv-cache/Cargo.toml" --locked
)

# The bootloader's UEFI target keeps the root freestanding build policy.
run cargo "+$channel" build --manifest-path "$root/Cargo.toml" --locked \
    -p veridian-bootloader --target x86_64-unknown-uefi

# The kernel needs root build-std and its target-specific linker flags.
run cargo "+$channel" build --manifest-path "$root/Cargo.toml" --locked \
    -p veridian-kernel --target x86_64-unknown-none
run cargo "+$channel" check --manifest-path "$root/Cargo.toml" --locked \
    -p veridian-kernel --target x86_64-unknown-none --features component-manifest

# Match the real disk runner's init target and linker flags. RUSTFLAGS replaces
# the root kernel flags for this command; init must not use kernel/linker.ld.
init_rustflags='-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
run env RUSTFLAGS="$init_rustflags" cargo "+$channel" build \
    --manifest-path "$root/Cargo.toml" --locked \
    -p init --target x86_64-unknown-none --release

host_triple=''
while IFS= read -r line; do
    case "$line" in
        'host: '*) host_triple=${line#host: } ;;
    esac
done < <(rustc "+$channel" -vV)
[[ -n "$host_triple" ]] || fail 'rustc host triple unavailable'
llvm_nm="$(rustc "+$channel" --print sysroot)/lib/rustlib/$host_triple/bin/llvm-nm"
[[ -x "$llvm_nm" ]] || llvm_nm="$llvm_nm.exe"
[[ -x "$llvm_nm" ]] || fail "llvm-nm unavailable; install it with: rustup component add --toolchain $channel llvm-tools-preview"

init_release="$root/target/x86_64-unknown-none/release/init"
[[ -f "$init_release" ]] || fail "release init artifact missing at $init_release"
release_symbols=$("$llvm_nm" --defined-only --numeric-sort "$init_release")
symbol_value() {
    local wanted=$1 value kind symbol rest
    while IFS=' ' read -r value kind symbol rest; do
        symbol=${symbol%$'\r'}
        if [[ "$symbol" == "$wanted" ]]; then
            printf '%s\n' "$value"
            return 0
        fi
    done <<< "$release_symbols"
    return 1
}

shell_start_hex=$(symbol_value __shell_start) || fail '__shell_start symbol missing'
shell_end_hex=$(symbol_value __shell_end) || fail '__shell_end symbol missing'
rodata_start_hex=$(symbol_value __rodata_start) || fail '__rodata_start symbol missing'
rodata_end_hex=$(symbol_value __rodata_end) || fail '__rodata_end symbol missing'
shell_start=$((0x$shell_start_hex))
shell_end=$((0x$shell_end_hex))
rodata_start=$((0x$rodata_start_hex))
rodata_end=$((0x$rodata_end_hex))
shell_size=$((shell_end - shell_start))
rodata_size=$((rodata_end - rodata_start))
((shell_size > 0 && rodata_size > 0)) || fail 'invalid init release payload symbol range'
shell_pages=$(((shell_size + 4095) / 4096))
rodata_pages=$(((rodata_size + 4095) / 4096))
printf 'validate-host: init release payload: .shell.text=%s bytes (%s/10 pages), .rodata=%s bytes (%s/64 pages)\n' \
    "$shell_size" "$shell_pages" "$rodata_size" "$rodata_pages"
((shell_pages <= 10)) || fail "init .shell.text exceeds 10 pages: $shell_pages"
((rodata_pages <= 64)) || fail "init .rodata exceeds 64 pages: $rodata_pages"

printf 'validate-host: all host and freestanding gates passed\n'
