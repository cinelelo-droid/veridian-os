#!/bin/sh
# Lane 9 (Wave-1) runner: r01a-host invariant suite on the pinned SHA.
# Reproducible gate command — SHA, profile, backend and limits:
#   SHA:     beada4ab9a42d40a21b501592aa04f3e9c82b89b (solo-integration)
#   Profile: default test profile of kernel/tests/r01a-host (host, debug)
#   Backend: host x86_64 (no QEMU; suite is pure host-side invariants)
#   Limits:  RUST_MIN_STACK=64MiB (default 8MiB overflows one cspace test),
#            single lane at a time on the shared box.
# Two traps this wrapper exists for:
#   1. The repo .cargo/config.toml sets [unstable] build-std, which cargo
#      applies by CWD even though r01a-host is its own workspace. Running
#      cargo with a CWD inside the repo breaks the host build with
#      E0152 (duplicate lang item `sized`). So we cd out of the repo and
#      use --manifest-path.
#   2. tests::cspace_authorization_failures_and_rights_reduction_use_real_operations
#      needs more than the default 8MiB test-thread stack; 64MiB is green.
set -eu
REPO="$(cd "$(dirname "$0")/.." && pwd)"
export RUST_MIN_STACK="${RUST_MIN_STACK:-67108864}"
cd "${TMPDIR:-/tmp}"
exec cargo test --manifest-path "$REPO/kernel/tests/r01a-host/Cargo.toml" "$@"
