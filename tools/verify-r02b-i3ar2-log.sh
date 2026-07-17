#!/usr/bin/env bash
# Strict semantic verifier for R0.2B-I.3A-R2 runtime evidence.
set -euo pipefail

log=""; mode=""; expected_aps=""; expected_mask=""; expect_late=0
usage() {
  cat <<'EOF' >&2
Usage: verify-r02b-i3ar2-log.sh --log PATH --mode MODE [options]
Modes: Success, HelpingRecovery, PostInitTerminal, PreInitRejectedRestored
Success/HelpingRecovery require --expected-aps N --expected-mask 0xH.
PostInitTerminal accepts --expect-late.
EOF
}
while (($#)); do
  case "$1" in
    --log) log="${2:?}"; shift 2;;
    --mode) mode="${2:?}"; shift 2;;
    --expected-aps) expected_aps="${2:?}"; shift 2;;
    --expected-mask) expected_mask="${2:?}"; shift 2;;
    --expect-late) expect_late=1; shift;;
    -h|--help) usage; exit 0;;
    *) usage; exit 2;;
  esac
done
fail() { printf 'FAIL: %s\n' "$*" >&2; exit 1; }
[[ -n "$log" && -f "$log" && -n "$mode" ]] || fail 'missing --log or --mode'
count() { awk -v marker="$1" 'index($0, marker) { n++ } END { print n+0 }' "$log"; }
line_of() { awk -v marker="$1" 'index($0, marker) { print NR; exit }' "$log"; }
has() { [[ "$(count "$1")" -gt 0 ]]; }
no() { [[ "$(count "$1")" -eq 0 ]]; }
require_once() { [[ "$(count "$1")" -eq 1 ]] || fail "expected exactly one: $1"; }
valid_mask() { [[ "$1" =~ ^0[xX][0-9a-fA-F]+$ ]]; }
normalize_mask() {
  valid_mask "$1" || return 1
  local h=${1:2}; h=$(printf '%s' "$h" | tr 'A-F' 'a-f' | sed 's/^0*//')
  [[ -n "$h" ]] || h=0; printf '0x%s' "$h"
}
[[ "$mode" == "Success" || "$mode" == "HelpingRecovery" || "$mode" == "PostInitTerminal" || "$mode" == "PreInitRejectedRestored" ]] || fail "unknown mode: $mode"

case "$mode" in
  Success|HelpingRecovery)
    [[ "$expected_aps" =~ ^[0-9]+$ ]] || fail 'Success requires decimal --expected-aps'
    valid_mask "$expected_mask" || fail 'Success requires hexadecimal --expected-mask'
    no '[R02BI3AR2] BSP terminal arbitration won' || fail 'terminal arbitration in success log'
    no 'late AP transition rejected' || fail 'late AP rejection in success log'
    no 'bootstrap timeout classified' || fail 'timeout classification in success log'
    require_once '[R02BI3AR2] final online mask '
    actual_final=$(awk '{ sub(/\r$/, "") } /\[R02BI3AR2\] final online mask / { for (i=1;i<=NF;i++) if ($i ~ /^mask=0x[0-9a-fA-F]+$/) { sub(/^mask=/,"",$i); print $i; exit } }' "$log")
    actual_aps=$(awk '{ sub(/\r$/, "") } /\[R02BI3AR2\] final online mask / { for (i=1;i<=NF;i++) if ($i ~ /^expected_aps=[0-9]+$/) { sub(/^expected_aps=/,"",$i); print $i; exit } }' "$log")
    [[ -n "$actual_final" && -n "$actual_aps" ]] || fail 'malformed final online marker'
    [[ "$(normalize_mask "$actual_final")" == "$(normalize_mask "$expected_mask")" ]] || fail "final mask $actual_final != $expected_mask"
    [[ "$actual_aps" == "$expected_aps" ]] || fail "final AP count $actual_aps != $expected_aps"
    [[ "$(count '[R02BI3AR2] AP Online commit logical=')" == "$expected_aps" ]] || fail 'wrong committed AP count'
    [[ "$(count '[R02BI3A] AP progress deadlines honored')" == "$expected_aps" ]] || fail 'wrong deadline-honored AP count'
    # Each serial attempt is closed before the following INIT.  The same AP
    # must commit and then have its deadline marker emitted after commit.
    awk -v want="$expected_aps" '
      { sub(/\r$/, "") }
      /\[R02BI3A\] INIT deadline honored/ {
        if (pending != "") { print "new INIT before previous attempt closed" > "/dev/stderr"; exit 1 }
        if (match($0,/logical_id=[0-9]+/)) { pending=substr($0,RSTART+11,RLENGTH-11) } else { exit 1 }
      }
      /\[R02BI3AR2\] AP Online commit logical=/ {
        if (match($0,/logical=[0-9]+/)) { id=substr($0,RSTART+8,RLENGTH-8) } else { exit 1 }
        if (pending == "" || id != pending || committed != "") { exit 1 }; committed=id
      }
      /\[R02BI3A\] AP progress deadlines honored/ {
        if (match($0,/logical_id=[0-9]+/)) { id=substr($0,RSTART+11,RLENGTH-11) } else { exit 1 }
        if (pending == "" || committed != pending || id != pending) { exit 1 }; pending=""; committed=""; done++
      }
      END { if (pending != "" || committed != "" || done != want) exit 1 }
    ' "$log" || fail 'per-AP Init → commit → deadline-honored ordering violated'
    ;;
  PostInitTerminal)
    has '[R02BI3A] INIT deadline honored' || fail 'post-INIT terminal lacks INIT'
    has '[R02BI3A] SIPI deadline honored' || fail 'post-INIT terminal lacks SIPI'
    has '[R02BI3A] bootstrap timeout classified' || fail 'missing timeout classification'
    require_once '[R02BI3AR2] BSP terminal arbitration won'
    no '[R02BI3AR2] AP Online commit logical=' || fail 'Online commit after terminal'
    no '[R02BI3AR2] final online mask ' || fail 'final mask after terminal'
    if ((expect_late)); then
      require_once '[R02BI3AR2] late AP transition rejected'
      [[ "$(line_of '[R02BI3AR2] BSP terminal arbitration won')" -lt "$(line_of '[R02BI3AR2] late AP transition rejected')" ]] || fail 'late AP marker precedes terminal winner'
    fi
    ;;
  PreInitRejectedRestored)
    has '[R02BI3AF] calibration rejected reason=' || fail 'missing pre-INIT rejection'
    has 'restore=verified' || fail 'pre-INIT rejection lacks verified restore'
    no '[R02BI3A] INIT deadline honored' || fail 'INIT occurred after pre-INIT rejection'
    no '[R02BI3AR2] AP Online commit logical=' || fail 'AP commit after pre-INIT rejection'
    ;;
esac
printf 'PASS: R0.2B-I.3A-R2 %s\n' "$mode"
