#!/usr/bin/env bash
# R0.2B-I.3A-F serial-log semantic verifier (hardened).
#
# Success mode requires --expect-aps and --expect-mask.
# AP count uses the exclusive I.3A marker:
#   [R02BI3A] AP progress deadlines honored ... stage=Online
# Final mask uses the last OBSERVE_BEFORE_USERLAND selected_mask=...
set -euo pipefail

mode=""
log=""
expect_aps=""
expect_mask=""
expect_stage=""

usage() {
  cat <<'EOF' >&2
Usage: verify-r02bi3af-log.sh --log PATH --mode MODE [options]

Modes:
  Success                 requires --expect-aps N --expect-mask 0xH
  PreInitRejectedRestored
  RestoreUnproven
  PostInitTerminal        optional --expect-stage NAME

Options:
  --expect-aps N          exact AP Online count (I.3A stage=Online honors)
  --expect-mask 0xH       exact final selected_mask / online topology mask
  --expect-stage NAME     post-INIT timeout stage token
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --log) log="${2:?}"; shift 2 ;;
    --mode) mode="${2:?}"; shift 2 ;;
    --expect-aps) expect_aps="${2:?}"; shift 2 ;;
    --expect-mask) expect_mask="${2:?}"; shift 2 ;;
    --expect-stage) expect_stage="${2:?}"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; usage; exit 2 ;;
  esac
done

[[ -n "$mode" ]] || { echo "missing --mode" >&2; exit 2; }
[[ -n "$log" ]] || { echo "missing --log" >&2; exit 2; }
[[ -f "$log" ]] || { echo "missing log: $log" >&2; exit 2; }

fail(){ echo "FAIL: $*" >&2; exit 1; }
pass(){ echo "PASS: $*"; }
has(){ grep -Fq "$1" "$log"; }

# Panic / hard faults forbidden except explicit post-INIT terminal mode.
if [[ "$mode" != "PostInitTerminal" && "$mode" != "post-init-terminal" ]]; then
  for bad in '#PF' '#UD' 'KERNEL PANIC' 'panic at'; do
    has "$bad" && fail "forbidden: $bad"
  done
fi

# Normalize hex mask: require 0x prefix, lowercase hex digits, no partial match.
normalize_mask() {
  local raw="$1"
  [[ "$raw" =~ ^[0Oo][xX][0-9a-fA-F]+$ ]] || return 1
  # strip 0x and lowercase
  local hex="${raw:2}"
  hex=$(printf '%s' "$hex" | tr 'A-F' 'a-f')
  # strip leading zeros but keep at least one digit
  hex=$(printf '%s' "$hex" | sed 's/^0*//')
  [[ -n "$hex" ]] || hex="0"
  printf '0x%s' "$hex"
}

count_ap_online() {
  # Exclusive I.3A AP Online honor line — does not count BSP OnlinePublished.
  # Zero matches is a valid count (smp=1), not a soft-skipped check.
  if grep -q 'AP progress deadlines honored .* stage=Online' "$log"; then
    grep -c 'AP progress deadlines honored .* stage=Online' "$log"
  else
    printf '0'
  fi
}

last_userland_mask() {
  # Last topology publication before userland.
  if ! grep -qE 'OBSERVE_BEFORE_USERLAND selected_mask=0x[0-9a-fA-F]+' "$log"; then
    return 1
  fi
  local line
  line=$(grep -E 'OBSERVE_BEFORE_USERLAND selected_mask=0x[0-9a-fA-F]+' "$log" | tail -1)
  printf '%s' "$line" | grep -oE 'selected_mask=0x[0-9a-fA-F]+' | head -1 | cut -d= -f2
}

assert_exact_aps() {
  local expected="$1"
  [[ "$expected" =~ ^[0-9]+$ ]] || fail "expect-aps not a non-negative integer: $expected"
  local actual
  actual=$(count_ap_online)
  [[ "$actual" == "$expected" ]] || fail "AP Online count actual=$actual expected=$expected"
}

assert_exact_mask() {
  local expected_raw="$1"
  local expected actual_raw actual
  expected=$(normalize_mask "$expected_raw") || fail "invalid expect-mask: $expected_raw"
  actual_raw=$(last_userland_mask) || fail "missing OBSERVE_BEFORE_USERLAND selected_mask"
  actual=$(normalize_mask "$actual_raw") || fail "invalid observed mask: $actual_raw"
  [[ "$actual" == "$expected" ]] || fail "final mask actual=$actual expected=$expected"

  # Contradictory final userland masks (multiple distinct normalized values).
  local seen="" m nm
  while read -r m; do
    [[ -n "$m" ]] || continue
    nm=$(normalize_mask "$m") || fail "invalid OBSERVE_BEFORE_USERLAND mask token: $m"
    if [[ -z "$seen" ]]; then
      seen="$nm"
    elif [[ "$seen" != "$nm" ]]; then
      fail "contradictory OBSERVE_BEFORE_USERLAND masks: $seen vs $nm"
    fi
  done < <(grep -oE 'OBSERVE_BEFORE_USERLAND selected_mask=0x[0-9a-fA-F]+' "$log" | sed 's/.*selected_mask=//')
}

case "$mode" in
  Success|success)
    [[ -n "$expect_aps" ]] || fail "Success requires --expect-aps"
    [[ -n "$expect_mask" ]] || fail "Success requires --expect-mask"

    has '[R02BI3AF] frequency source selected source=' || fail "missing frequency source"
    has 'frequency_hz=' || fail "missing frequency_hz"

    if has 'source=hpet-calibrated'; then
      has '[R02BI3AF] HPET calibration required' || fail "missing HPET required"
      has '[R02BI3AF] temporary HPET calibration transaction entered' || fail "missing txn"
      has '[R02BI3AF] calibration samples stable samples=5' || fail "missing stable samples=5"
      has '[R02BI3AF] HPET configuration restore verified' || fail "missing restore verified"
      # Frequency non-zero in hpet-calibrated selection line
      grep -E 'source=hpet-calibrated frequency_hz=[1-9][0-9]*' "$log" >/dev/null \
        || fail "zero or missing calibrated frequency"
      # Restore before first INIT honor / InitSent (when INIT appears).
      restore_line=$(grep -n 'HPET configuration restore verified' "$log" | head -1 | cut -d: -f1)
      if grep -qE 'INIT deadline honored|stage=InitSent' "$log"; then
        init_line=$(grep -nE 'INIT deadline honored|stage=InitSent' "$log" | head -1 | cut -d: -f1)
        [[ "$restore_line" -lt "$init_line" ]] || fail "INIT before restore"
      fi
    elif has 'source=cpuid-0x15' || has 'source=cpuid-0x16'; then
      :
    else
      fail "unknown frequency source"
    fi

    has '[R02BI3AF] calibration protocol passed' || fail "missing protocol passed"
    has 'calibration rejected' && fail "unexpected reject"
    has 'restore unproven' && fail "unexpected restore unproven"
    has 'clock unavailable' && fail "unexpected clock unavailable"
    has 'MissingFrequency' && fail "unexpected MissingFrequency"
    has 'CalibrationFailed' && fail "unexpected CalibrationFailed"

    assert_exact_aps "$expect_aps"
    assert_exact_mask "$expect_mask"
    pass "I.3A-F Success aps=$expect_aps mask=$expect_mask"
    ;;

  PreInitRejectedRestored|pre-init-rejected-restored|RejectedRestored)
    has '[R02BI3AF] calibration rejected reason=' || fail "missing reject"
    has 'restore=verified' || fail "missing verified restore"
    has 'BSP-only before INIT' || fail "missing BSP-only"
    has 'restore unproven' && fail "unexpected restore unproven"
    has 'INIT deadline honored' && fail "unexpected INIT"
    has 'SIPI deadline honored' && fail "unexpected SIPI"
    has 'stage=InitSent' && fail "unexpected InitSent"
    has 'AP progress deadlines honored' && fail "unexpected AP Online"
    pass "I.3A-F PreInitRejectedRestored"
    ;;

  RestoreUnproven|restore-unproven)
    has '[R02BI3AF] calibration restore unproven' || fail "missing restore unproven"
    has 'BSP-only before INIT' || fail "missing BSP-only"
    has 'restore=verified' && fail "unexpected verified restore path"
    has 'INIT deadline honored' && fail "unexpected INIT"
    has 'SIPI deadline honored' && fail "unexpected SIPI"
    has 'stage=InitSent' && fail "unexpected InitSent"
    has 'AP progress deadlines honored' && fail "unexpected AP Online"
    pass "I.3A-F RestoreUnproven"
    ;;

  PostInitTerminal|post-init-terminal)
    has '[R02BI3AF] frequency source selected source=' || fail "missing frequency"
    # Prefer HPET path evidence when present
    if has 'source=hpet-calibrated'; then
      has '[R02BI3AF] HPET configuration restore verified' || fail "missing restore before INIT"
      restore_line=$(grep -n 'HPET configuration restore verified' "$log" | head -1 | cut -d: -f1)
      grep -qE 'INIT deadline honored|stage=InitSent' "$log" || fail "missing INIT for post-INIT fault"
      init_line=$(grep -nE 'INIT deadline honored|stage=InitSent' "$log" | head -1 | cut -d: -f1)
      [[ "$restore_line" -lt "$init_line" ]] || fail "INIT before restore"
    fi
    if [[ -n "$expect_stage" ]]; then
      has "$expect_stage" || fail "missing expected stage token: $expect_stage"
    fi
    pass "I.3A-F PostInitTerminal"
    ;;

  *) fail "bad mode $mode" ;;
esac
