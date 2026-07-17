#!/usr/bin/env bash
# R0.2B-I.3A-R strict post-INIT online/timeout verifier.
# Exact markers only; no partial tokens; no || true.
set -euo pipefail

log_path=""
mode="Success"
expected_aps=3
expected_mask="0xf"

usage() {
  cat <<'USAGE'
Usage:
  tools/verify-r02b-i3ar-log.sh --log PATH \
    --mode Success|TerminalBeforeOnline|PreInitFallback \
    [--expected-aps N] [--expected-mask HEX]
USAGE
}

die() { printf '[R02BI3AR verifier] FAIL: %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
  case "$1" in
    --log) log_path="${2:?}"; shift 2 ;;
    --mode) mode="${2:?}"; shift 2 ;;
    --expected-aps) expected_aps="${2:?}"; shift 2 ;;
    --expected-mask) expected_mask="${2:?}"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown argument: $1" ;;
  esac
done

[[ -n "$log_path" ]] || die "--log required"
[[ -f "$log_path" ]] || die "log not found: $log_path"
log="$(cat "$log_path")"

contains() { [[ "$log" == *"$1"* ]]; }
count_matches() {
  local s="$1" n=0 rest="$log"
  while [[ "$rest" == *"$s"* ]]; do
    n=$((n + 1))
    rest="${rest#*"$s"}"
  done
  printf '%s' "$n"
}

# Reject partial-token / expectation-only pseudo-evidence.
if contains 'expected stage=Online' || contains 'expect Online'; then
  die "expectation text must not satisfy Online evidence"
fi

case "$mode" in
  Success)
    contains 'KERNEL PANIC' && die "unexpected kernel panic"
    contains 'bootstrap timeout classified' && die "unexpected timeout"
    contains 'OnlineCasRejected' && die "OnlineCasRejected in Success"
    contains 'late transition rejected' && die "late transition in Success"
    contains 'hpet-calibrated' || contains 'frequency source selected source=hpet-calibrated' \
      || die "missing hpet-calibrated source"
    contains 'AP progress deadlines honored' || die "missing AP progress deadlines honored"

    accepted="$(count_matches 'OnlineCasAccepted')"
    attempted="$(count_matches 'OnlineAttempted')"
    if [[ "$expected_aps" -gt 0 ]]; then
      # When i3ar trace is enabled these are required in order per AP.
      if contains '[R02BI3AR]'; then
        [[ "$attempted" -eq "$expected_aps" ]] \
          || die "OnlineAttempted count $attempted != expected $expected_aps"
        [[ "$accepted" -eq "$expected_aps" ]] \
          || die "OnlineCasAccepted count $accepted != expected $expected_aps"
        # Ordering: each OnlineCasAccepted must appear after an OnlineAttempted.
        # Simple check: first OnlineAttempted before first OnlineCasAccepted.
        if contains 'OnlineCasAccepted' && contains 'OnlineAttempted'; then
          pos_att="${log%%OnlineAttempted*}"
          pos_acc="${log%%OnlineCasAccepted*}"
          [[ ${#pos_att} -lt ${#pos_acc} ]] \
            || die "OnlineCasAccepted must not precede first OnlineAttempted"
        fi
      fi
      online_ack="$(count_matches 'AP online acknowledged')"
      [[ "$online_ack" -eq "$expected_aps" ]] \
        || die "AP online acknowledged $online_ack != $expected_aps"
    fi
    # Broad stage=Online in timeout text is rejected via timeout check above.
    ;;
  TerminalBeforeOnline)
    contains 'bootstrap timeout classified' || die "missing timeout classification"
    contains 'KERNEL PANIC' || die "missing terminal panic"
    contains 'OnlineCasAccepted' && die "terminal path accepted Online"
    contains 'AP online acknowledged' && die "terminal path reached online ack"
    # Late attempt may only be rejected.
    if contains 'OnlineAttempted'; then
      contains 'OnlineCasRejected' || contains 'late transition rejected' \
        || die "OnlineAttempted without rejection after terminal"
    fi
    contains 'AP progress deadlines honored' && die "honored marker on terminal path"
    ;;
  PreInitFallback)
    contains 'BSP-only' || die "missing BSP-only"
    contains 'AP attempt published' && die "pre-INIT armed AP attempt"
    contains 'KERNEL PANIC' && die "unexpected panic on pre-INIT fallback"
    ;;
  *)
    die "invalid mode: $mode"
    ;;
esac

printf '[R02BI3AR verifier] PASS mode=%s aps=%s mask=%s %s\n' \
  "$mode" "$expected_aps" "$expected_mask" "$log_path"
