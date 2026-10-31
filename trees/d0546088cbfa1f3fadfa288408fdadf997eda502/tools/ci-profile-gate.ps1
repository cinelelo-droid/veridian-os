# VeridianOS - CI Profile-All Gate (Lane 17 / ci-e2e)
#
# Canonical "gate before integration" preset: a thin wrapper over
# ci-boot-smoke.ps1 composite mode running the FULL sweep (-Profile all).
# Every argument is forwarded verbatim, so the full gate surface remains
# reachable:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-profile-gate.ps1
#   powershell -File tools\ci-profile-gate.ps1 -ScriptedShell
#   powershell -File tools\ci-profile-gate.ps1 -SkipBuild -QemuTimeoutSec 90
#   powershell -File tools\ci-profile-gate.ps1 -TargetRoot C:\path\to\other-worktree
#
# Rows (-Profile all): default, default-shell (scripted-shell variant),
# storage, storage-d2, linux-guest-96m, r01b. Blocking rows = default,
# default-shell — exit code = worst blocking row (0 PASS / 1 BOOT_FAIL
# / 2 LOCK_TIMEOUT / 3 FATAL_MARKER). Rows flagged Advisory in $GateProfiles
# (today: storage, storage-d2, linux-guest-96m, r01b) run and report
# honestly but never drag the exit — the known-fail mechanism for bugs
# owned by other lanes (storage/storage-d2's mid-chain kernel bugs,
# linux-guest-96m's SVM-only reachability on this TCG host, r01b's
# tip regression in the same racy null-RIP/cap-space family). Flip
# r01b back to blocking alongside storage-d2 when lane13/lane02 land.
#
# Output contract (consumed by lane18's merge gate): one
#   PROFILE <name> <PASS|FAIL> markers=<n>/<m> advisory=<0|1>
# line per row, plus 'worst row exit: <n>' / 'worst row exit incl.
# advisory: <n>' rollups, plus a structured result file at
#   <LogDir>\profile-matrix.result.json
# See kernel\docs\phase7\GATE-DEFINITIONS.md "Native Alpha CI gates".
#
# Note: -Profile is owned by this preset; do not pass it here (pick rows by
# invoking ci-boot-smoke.ps1 directly instead).

& (Join-Path $PSScriptRoot "ci-boot-smoke.ps1") -Profile all @args
exit $LASTEXITCODE
