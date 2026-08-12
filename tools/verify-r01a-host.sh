#!/usr/bin/env bash
# Run the deterministic host harness (kernel/tests/r01a-host).
#
# The harness is a standalone workspace; the root .cargo/config.toml enables
# `build-std`, which must not apply to host builds (it produces a duplicate
# lang-item error). This runner temporarily sets the root config aside,
# runs `cargo test`, and restores it unconditionally.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

config="$project_root/.cargo/config.toml"
moved=0
if [[ -f "$config" ]]; then
    backup="$(mktemp /tmp/veridian-cargo-config.XXXXXX.toml)"
    cp "$config" "$backup"
    mv "$config" "$config.host-test-away"
    moved=1
    trap 'mv "$config.host-test-away" "$config"' EXIT
fi

cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml -- --test-threads=1

if [[ "$moved" -eq 1 ]]; then
    rm -f "$backup"
fi
