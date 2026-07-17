#!/usr/bin/env bash
# R0.2B-I.3A-R2 serial-log semantic verifier.
#
# Success requires --expect-aps and --expect-mask. Counts and mask tokens are
# validated numerically (hex case normalized only). Substring mask matches fail.
set -euo pipefail

mode=""
log=""
expect_aps=""
expect_mask=""
expect_stage=""

usage() {
  cat <<'EOF' >&2
Usage: verify-r02b-i3ar2-log.sh --log PATH --mode MODE [options]

Modes:
  Success                 requires --expect-aps N --expect-mask 0xH
  PostInitTerminal        optional --expect-stage NAME
  HelpingRecovery         requires --expect-aps N --expect-mask 0xH
  PreInitRejectedRestored

Options:
  --expect-aps N          exact AP OnlineCommitted count
  --expect-mask 0xH       exact final online mask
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

if [[ "$mode" != "PostInitTerminal" && "$mode" != "post-init-terminal" ]]; then
  for bad in '#PF' '#UD' 'KERNEL PANIC'; do
    has "$bad" && fail "forbidden: $bad"
  done
fi

normalize_mask() {
  local raw="$1"
  [[ "$raw" =~ ^[0Oo][xX][0-9a-fA-F]+$ ]] || return 1
  local hex="${raw:2}"
  hex=$(printf '%s' "$hex" | tr 'A-F' 'a-f')
  hex=$(printf '%s' "$hex" | sed 's/^0*//')
  [[ -n "$hex" ]] || hex="0"
  printf '0x%s' "$hex"
}

count_ap_committed() {
  if grep -qE '\[R02BI3AR2\] Online commit completed logical=[0-9]+ epoch=[0-9]+' "$log"; then
    grep -cE '\[R02BI3AR2\] Online commit completed logical=[0-9]+ epoch=[0-9]+' "$log"
  else
    printf '0'
  fi
}

last_final_mask() {
  if ! grep -qE '\[R02BI3AR2\] final online mask mask=0x[0-9a-fA-F]+' "$log"; then
    return 1
  fi
  local line
  line=$(grep -E '\[R02BI3AR2\] final online mask mask=0x[0-9a-fA-F]+' "$log" | tail -1)
  printf '%s' "$line" | grep -oE 'mask=0x[0-9a-fA-F]+' | head -1 | cut -d= -f2
}

assert_exact_aps() {
  local expected="$1"
  [[ "$expected" =~ ^[0-9]+$ ]] || fail "expect-aps not a non-negative integer: $expected"
  local actual
  actual=$(count_ap_committed)
  [[ "$actual" == "$expected" ]] || fail "AP OnlineCommitted count actual=$actual expected=$expected"
}

assert_exact_mask() {
  local expected_raw="$1"
  local expected actual_raw actual
  expected=$(normalize_mask "$expected_raw") || fail "invalid expect-mask: $expected_raw"
  actual_raw=$(last_final_mask) || fail "missing [R02BI3AR2] final online mask"
  actual=$(normalize_mask "$actual_raw") || fail "invalid observed mask: $actual_raw"
  [[ "$actual" == "$expected" ]] || fail "final mask actual=$actual expected=$expected"

  # Exactly one anchored final mask marker.
  local n
  n=$(grep -cE '\[R02BI3AR2\] final online mask mask=0x[0-9a-fA-F]+' "$log" || true)
  [[ "$n" == "1" ]] || fail "expected exactly one final online mask marker, got $n"
}

# Per unique logical/epoch: arbitration -> commit -> mask -> deadline honored, in order.
assert_per_ap_order() {
  local expected="$1"
  [[ "$expected" == "0" ]] && return 0
  # Extract logical ids from Online commit completed lines.
  local line logical epoch
  while read -r line; do
    logical=$(printf '%s' "$line" | grep -oE 'logical=[0-9]+' | head -1 | cut -d= -f2)
    epoch=$(printf '%s' "$line" | grep -oE 'epoch=[0-9]+' | head -1 | cut -d= -f2)
    [[ -n "$logical" && -n "$epoch" ]] || fail "malformed commit line: $line"
    local arb_n commit_n mask_n honor_n
    arb_n=$(grep -nF "[R02BI3AR2] AP Online arbitration won logical=${logical} epoch=${epoch}" "$log" | head -1 | cut -d: -f1 || true)
    commit_n=$(grep -nF "[R02BI3AR2] Online commit completed logical=${logical} epoch=${epoch}" "$log" | head -1 | cut -d: -f1 || true)
    mask_n=$(grep -nE "\[R02BI3AR2\] online mask updated logical=${logical} epoch=${epoch} mask=0x[0-9a-fA-F]+" "$log" | head -1 | cut -d: -f1 || true)
    honor_n=$(grep -nF "[R02BI3AR2] AP deadline honored logical=${logical} epoch=${epoch} target=OnlineAuthorized" "$log" | head -1 | cut -d: -f1 || true)
    [[ -n "$arb_n" ]] || fail "missing arbitration for logical=$logical epoch=$epoch"
    [[ -n "$commit_n" ]] || fail "missing commit for logical=$logical epoch=$epoch"
    [[ -n "$mask_n" ]] || fail "missing mask update for logical=$logical epoch=$epoch"
    [[ -n "$honor_n" ]] || fail "missing deadline honor for logical=$logical epoch=$epoch"
    [[ "$arb_n" -lt "$commit_n" ]] || fail "commit before arbitration logical=$logical"
    [[ "$commit_n" -lt "$mask_n" ]] || fail "mask before commit logical=$logical"
    [[ "$mask_n" -lt "$honor_n" ]] || fail "honor before mask logical=$logical"
  done < <(grep -E '\[R02BI3AR2\] Online commit completed logical=[0-9]+ epoch=[0-9]+' "$log")
}

assert_no_auth_without_commit() {
  # Every arbitration must have a matching commit for the same logical/epoch.
  local line logical epoch
  while read -r line; do
    logical=$(printf '%s' "$line" | grep -oE 'logical=[0-9]+' | head -1 | cut -d= -f2)
    epoch=$(printf '%s' "$line" | grep -oE 'epoch=[0-9]+' | head -1 | cut -d= -f2)
    has "[R02BI3AR2] Online commit completed logical=${logical} epoch=${epoch}" \
      || fail "authorization without commit logical=$logical epoch=$epoch"
  done < <(grep -E '\[R02BI3AR2\] AP Online arbitration won logical=[0-9]+ epoch=[0-9]+' "$log" || true)
}

assert_i3af_profile() {
  has '[R02BI3AF] frequency source selected source=' || fail "missing frequency source"
  has 'frequency_hz=' || fail "missing frequency_hz"
  if has 'source=hpet-calibrated'; then
    has '[R02BI3AF] HPET calibration required' || fail "missing HPET required"
    has '[R02BI3AF] temporary HPET calibration transaction entered' || fail "missing txn"
    has '[R02BI3AF] calibration samples stable samples=5' || fail "missing stable samples=5"
    has '[R02BI3AF] HPET configuration restore verified' || fail "missing restore verified"
    grep -E 'source=hpet-calibrated frequency_hz=[1-9][0-9]*' "$log" >/dev/null \
      || fail "zero or missing calibrated frequency"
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
  if has 'calibration rejected'; then fail "unexpected reject"; fi
  if has 'restore unproven'; then fail "unexpected restore unproven"; fi
  return 0
}

case "$mode" in
  Success|success)
    [[ -n "$expect_aps" ]] || fail "Success requires --expect-aps"
    [[ -n "$expect_mask" ]] || fail "Success requires --expect-mask"
    assert_i3af_profile
    assert_exact_aps "$expect_aps"
    assert_exact_mask "$expect_mask"
    assert_per_ap_order "$expect_aps"
    assert_no_auth_without_commit
    if has '[R02BI3AR2] BSP terminal arbitration won'; then
      fail "unexpected terminal arbitration on Success"
    fi
    if has '[R02BI3AR-TRACE]'; then fail "unexpected runtime trace marker"; fi
    pass "I.3A-R2 Success aps=$expect_aps mask=$expect_mask"
    ;;

  HelpingRecovery|helping-recovery)
    [[ -n "$expect_aps" ]] || fail "HelpingRecovery requires --expect-aps"
    [[ -n "$expect_mask" ]] || fail "HelpingRecovery requires --expect-mask"
    assert_i3af_profile
    assert_exact_aps "$expect_aps"
    assert_exact_mask "$expect_mask"
    assert_per_ap_order "$expect_aps"
    assert_no_auth_without_commit
    if has '[R02BI3AR2] BSP terminal arbitration won'; then
      fail "helping must not terminalize"
    fi
    pass "I.3A-R2 HelpingRecovery aps=$expect_aps mask=$expect_mask"
    ;;

  PostInitTerminal|post-init-terminal)
    has '[R02BI3AF] frequency source selected source=' || fail "missing frequency"
    if has 'source=hpet-calibrated'; then
      has '[R02BI3AF] HPET configuration restore verified' || fail "missing restore before INIT"
    fi
    has '[R02BI3AR2] BSP terminal arbitration won' || fail "missing terminal arbitration"
    if has '[R02BI3AR2] Online commit completed'; then
      fail "unexpected Online commit after terminal"
    fi
    if has '[R02BI3AR2] online mask updated'; then
      fail "unexpected mask update after terminal"
    fi
    if has '[R02BI3AR2] AP Online arbitration won'; then
      fail "unexpected Online arbitration after terminal path"
    fi
    if [[ -n "$expect_stage" ]]; then
      has "$expect_stage" || fail "missing expected stage token: $expect_stage"
    fi
    pass "I.3A-R2 PostInitTerminal"
    ;;

  PreInitRejectedRestored|pre-init-rejected-restored)
    has '[R02BI3AF] calibration rejected reason=' || fail "missing reject"
    has 'restore=verified' || fail "missing verified restore"
    has 'BSP-only before INIT' || fail "missing BSP-only"
    if has 'INIT deadline honored'; then fail "unexpected INIT"; fi
    if has 'SIPI deadline honored'; then fail "unexpected SIPI"; fi
    if has '[R02BI3AR2] Online commit completed'; then fail "unexpected Online commit"; fi
    pass "I.3A-R2 PreInitRejectedRestored"
    ;;

  *) fail "bad mode $mode" ;;
esac
