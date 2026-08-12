#!/usr/bin/env bash
# Verify an audit-tests QEMU serial log against the [AUDIT] PASS markers.
#
# Usage: tools/verify-audit-tests-log.sh <log-path> [--allow-skip-smp]
#   --allow-skip-smp: T-SMP-STRESS may be skipped when fewer than 2 CPUs booted.
set -euo pipefail

LOG="${1:?usage: verify-audit-tests-log.sh <log-path> [--allow-skip-smp]}"
ALLOW_SKIP_SMP=0
[[ "${2:-}" == "--allow-skip-smp" ]] && ALLOW_SKIP_SMP=1

[[ -f "$LOG" ]] || { echo "[AUDIT] log not found: $LOG" >&2; exit 1; }

required=(
    '[AUDIT] all audit self-tests passed'
    '[AUDIT] T-V001 passed'
    '[AUDIT] T-ADV passed'
    '[AUDIT] T-IPC-STRESS passed'
)
missing=()
for m in "${required[@]}"; do
    if ! grep -Fq "$m" "$LOG"; then
        missing+=("$m")
    fi
done

# T-SMP-STRESS is allowed to skip on single-CPU boots.
if ! grep -Fq '[AUDIT] T-SMP-STRESS passed' "$LOG"; then
    if grep -Fq '[AUDIT] T-SMP-STRESS skipped' "$LOG" && [[ "$ALLOW_SKIP_SMP" -eq 1 ]]; then
        :
    else
        missing+=('[AUDIT] T-SMP-STRESS passed')
    fi
fi

if [[ ${#missing[@]} -ne 0 ]]; then
    echo "[AUDIT] missing marker(s): ${missing[*]}" >&2
    exit 1
fi

faults=$(grep -E '#PF|#GP|#DF|#UD|panic' "$LOG" | head -1 || true)
if [[ -n "$faults" ]]; then
    echo "[AUDIT] unexpected fault/panic in log: $faults" >&2
    exit 1
fi

echo "[AUDIT] log verification passed"
