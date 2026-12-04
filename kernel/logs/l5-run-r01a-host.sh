#!/bin/bash
# ============================================================================
# CANONICAL: how to run the r01a-host suite on this Windows host.
# ============================================================================
#
# WHY THIS EXISTS
#   The `kernel/tests/r01a-host` harness is Linux-only on this baseline:
#
#   * seven pin modules read a COMPILE-TIME path variable
#     (`env!("R01A_HOST_REPO_ROOT")`, e.g. r_rev_w25_fix_acpi_firmware.rs:34),
#     so the variable must be exported *before* cargo runs; and
#   * three pin modules use `std::os::unix`
#     (`r42_3.rs:30`, `r_e2e_shell_lifecycle.rs:232`, `PermissionsExt::mode`),
#     which does not exist on a Windows target — a Windows build cannot
#     finish at all.
#
#   Both are environment facts, not pin violations. Running the suite in
#   WSL with the variable exported is the working recipe.
#
# USAGE (from Windows Git Bash — note MSYS_NO_PATHCONV, the path must not
# be rewritten to C:/Program Files/Git/...):
#
#   MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- \
#       bash /c/Users/leo1l/Haze/repos/veridian-wt/n5-linuxbridge/kernel/logs/l5-run-r01a-host.sh
#   MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash <this script> r_l5_bridge      # one module
#   MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash <this script> --lib r_l5_      # prefix filter
#
#   From inside WSL it is just:  bash <this script> [cargo-test args...]
#
# WHAT IT DOES
#   cd /                       (outside the repo: the root .cargo/config.toml
#                               enables build-std, which breaks host targets)
#   R01A_HOST_REPO_ROOT=<repo> (compile-time anchor for the env! pins)
#   RUST_MIN_STACK=8388608     (capability fixtures are ~1.9 MiB; the default
#                               1 MiB test thread overflows — STATUS_STACK_OVERFLOW)
#   cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml "$@"
#
#   Output goes to stdout; the first cold build is ~3 min on /mnt/c, and
#   later runs are seconds. Only the requested filter's tests execute
#   (the whole 16 000-test suite runs if you pass no filter).
#
# KNOWN-RED (not this script's business; tracked by the architect):
#   r_audit_shared::lexical_spine_recount / census_re_derived_at_pin_point /
#   findings_rows_present, r_shared_audit1::twin_const_parity /
#   recount_cells_merged_truth — stale census cells in those lanes' pins.
# ============================================================================
set -u

export PATH="$HOME/.cargo/bin:$PATH"

# Resolve the repo from this script's own location, so the script keeps
# working if a lane copies it: <repo>/kernel/logs/<this file>.
SELF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="${L5_REPO:-$(cd "$SELF_DIR/../.." && pwd)}"

if [ ! -f "$REPO/kernel/tests/r01a-host/Cargo.toml" ]; then
    echo "l5-run-r01a-host: $REPO does not look like the repo (no kernel/tests/r01a-host/Cargo.toml)" >&2
    echo "set L5_REPO=/path/to/repo to override" >&2
    exit 2
fi

cd /
export R01A_HOST_REPO_ROOT="$REPO"
export RUST_MIN_STACK=8388608

# Memory frugality (this box is 16 GiB shared by nine lanes). Without these
# three, a cold `rustc --test` on this crate died with
#     rustc-LLVM ERROR: IO failure on output stream: Cannot allocate memory
# before a single test ran. None of them changes what the tests assert:
#   * one crate compiled at a time (no parallel rustc),
#   * no debuginfo for the test profile (it is the bulk of the memory),
#   * no incremental cache (it rewrites megabytes per crate).
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
export CARGO_PROFILE_TEST_DEBUG="${CARGO_PROFILE_TEST_DEBUG:-0}"
export CARGO_PROFILE_TEST_INCREMENTAL="${CARGO_PROFILE_TEST_INCREMENTAL:-false}"

echo "# repo:  $REPO"
echo "# rustc: $(rustc --version 2>/dev/null || echo 'rustc not on PATH')"
echo "# args:  ${*:-<none: whole suite>}"
echo

exec cargo test --manifest-path "$REPO/kernel/tests/r01a-host/Cargo.toml" "$@"
