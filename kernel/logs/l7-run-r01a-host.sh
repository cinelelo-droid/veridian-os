#!/bin/bash
# ============================================================================
# LANE 7 — run the r01a-host suite on this Windows host (WSL Ubuntu).
# ============================================================================
# Mechanism reused verbatim from the canonical lane-5 recipe
# (n5-linuxbridge/kernel/logs/l5-run-r01a-host.sh). Why it is needed:
#
#   * seven pin modules read a COMPILE-TIME `R01A_HOST_REPO_ROOT`
#     (`env!`), so it must be exported *before* cargo runs; and
#   * three pin modules use `std::os::unix`
#     (`r42_3.rs:30`, `r_e2e_shell_lifecycle.rs:232`,
#     `PermissionsExt::mode`), which does not exist on a Windows target —
#     a Windows build cannot finish at all.
#
#   `cd /` is load-bearing: the repo's root `.cargo/config.toml` enables
#   build-std, and cargo discovers config by walking up from the CWD. A
#   build started inside the repo dies with
#   "duplicate lang item in crate `core`".
#
# USAGE (from Windows Git Bash — MSYS_NO_PATHCONV keeps the path intact):
#
#   MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- \
#       bash /c/Users/leo1l/Haze/repos/veridian-wt/n7-sec/kernel/logs/l7-run-r01a-host.sh
#   MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash <this script> r_bootcheck_iomem_gate
#
# WHAT IT DOES
#   cd /                       (outside the repo: avoid build-std)
#   R01A_HOST_REPO_ROOT=<repo> (compile-time anchor for the env! pins)
#   RUST_MIN_STACK=8388608     (capability fixtures are ~1.9 MiB; the
#                               default 1 MiB test thread overflows)
#   cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml "$@"
#
# KNOWN-RED (pre-existing, not this lane's; tracked by the architect):
#   r_audit_shared::lexical_spine_recount / census_re_derived_at_pin_point /
#   findings_rows_present, r_shared_audit1::twin_const_parity /
#   recount_cells_merged_truth — stale census cells in those lanes' pins.
# ============================================================================
set -u

export PATH="$HOME/.cargo/bin:$PATH"

SELF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="${L7_REPO:-$(cd "$SELF_DIR/../.." && pwd)}"

if [ ! -f "$REPO/kernel/tests/r01a-host/Cargo.toml" ]; then
    echo "l7-run-r01a-host: $REPO does not look like the repo (no kernel/tests/r01a-host/Cargo.toml)" >&2
    echo "set L7_REPO=/path/to/repo to override" >&2
    exit 2
fi

cd /
export R01A_HOST_REPO_ROOT="$REPO"
export RUST_MIN_STACK=8388608

echo "# repo:  $REPO"
echo "# rustc: $(rustc --version 2>/dev/null || echo 'rustc not on PATH')"
echo "# args:  ${*:-<none: whole suite>}"
echo

exec cargo test --manifest-path "$REPO/kernel/tests/r01a-host/Cargo.toml" "$@"
