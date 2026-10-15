# VeridianOS - CI Merge Gate (Lane 17 / ci-e2e)
#
# Canonical "gate before integration" preset: a thin wrapper over
# ci-boot-smoke.ps1 composite mode fixing the merge bar at the
# default + storage rows. Every argument is forwarded verbatim, so the
# full gate surface remains reachable:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-merge-gate.ps1
#   powershell -File tools\ci-merge-gate.ps1 -ScriptedShell
#   powershell -File tools\ci-merge-gate.ps1 -SkipBuild -QemuTimeoutSec 90
#   powershell -File tools\ci-merge-gate.ps1 -TargetRoot C:\path\to\other-worktree
#
# Output contract (consumed by lane18's merge-gate): one
#   PROFILE <name> <PASS|FAIL> markers=<n>/<m>
# line per row plus 'worst row exit: <n>'; process exit code = worst row
# exit (0 PASS / 1 BOOT_FAIL / 2 LOCK_TIMEOUT / 3 FATAL_MARKER). See
# kernel\docs\phase7\GATE-DEFINITIONS.md "Native Alpha CI gates".
#
# Note: -Profile is owned by this preset; do not pass it here (pick rows by
# invoking ci-boot-smoke.ps1 directly instead).

& (Join-Path $PSScriptRoot "ci-boot-smoke.ps1") -Profile default,storage @args
exit $LASTEXITCODE
