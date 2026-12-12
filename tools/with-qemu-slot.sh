#!/usr/bin/env bash
# with-qemu-slot.sh — run one command holding a fixed QEMU concurrency slot.
#
# Orch3 resource budget (docs/orchestration/2026-12-10-plano.md §3.5):
# at most 4 QEMU TCG instances at once, one flock slot per group:
#   1 = native (L1/L2/L3/L17)   2 = Linux (L4/L5/L16)
#   3 = boot/campaigns (L6/L9/L10/L11/L18/L12/L15)
#   4 = L9/L18 miscellaneous
# The lock file is /tmp/veridian-qemu-<N>.lock. The lock is held for the
# whole command lifetime (build included when the command builds), which
# is conservative by design: slot 3 is the boot campaign slot.
#
# Usage:
#   tools/with-qemu-slot.sh <1|2|3|4> [--] <command> [args...]
#   QEMU_SLOT_WAIT=60 tools/with-qemu-slot.sh 3 tools/check-boot-smoke.sh ...
#
# Environment:
#   QEMU_SLOT_WAIT  seconds to wait for the slot before giving up
#                   (unset = wait forever). On timeout the wrapper exits
#                   4 without running the command, so callers can tell a
#                   slot timeout apart from a command failure.
#
# Exit codes: the command's own exit code; 3 = wrapper misuse or missing
# flock; 4 = slot wait timed out (QEMU_SLOT_WAIT only).
set -euo pipefail

die() { echo "with-qemu-slot: $*" >&2; exit 3; }

[[ $# -ge 1 ]] || die "usage: with-qemu-slot.sh <1|2|3|4> <command> [args...]"
slot="$1"; shift
[[ "$slot" =~ ^[1-4]$ ]] || die "slot must be 1, 2, 3 or 4 (got: $slot)"
[[ "${1:-}" == "--" ]] && shift
[[ $# -ge 1 ]] || die "no command given after slot $slot"
command -v flock >/dev/null 2>&1 || die "flock not found (util-linux)"

lock_file="/tmp/veridian-qemu-${slot}.lock"
if [[ -n "${QEMU_SLOT_WAIT:-}" ]]; then
    exec flock --timeout "$QEMU_SLOT_WAIT" --conflict-exit-code 4 \
        "$lock_file" "$@"
else
    exec flock "$lock_file" "$@"
fi
