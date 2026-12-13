#!/usr/bin/env bash
# R0.2B-I.3A-R2 strict serial-log semantic verifier.
#
# Validates the linearizable post-INIT admission markers in a serial log
# against the corrected verifier contract (handoff section 4.8 / "Corrected
# verifier contract"):
#
#   Success requires exactly one anchored final-mask marker, parsed as a whole
#   hexadecimal token (no substring satisfaction: 0x3 inside 0x30 fails), plus
#   for each unique logical ID/epoch, in order:
#       AP Online arbitration won
#       Online commit completed
#       online mask updated
#       AP deadline honored
#   with the current AP committing before the next attempt, exact AP count,
#   exact final mask, calibrated source, HPET restore before first INIT,
#   per-AP matching epoch (each AP's quadruple shares one attempt_epoch; APs are
#   separate serialized attempts, so epochs differ across APs by design), and no
#   duplicate logical/epoch or AP overlap.
#
# Modes:
#   Success           requires --expect-aps N --expect-mask 0xH
#   PostInitTerminal  optional --expect-previous STATE
#   PreInitRejectedRestored
#   ProductionProfile --profile NAME
#
# No `|| true`, no broad token search, no source text may satisfy evidence.
set -euo pipefail

mode=""
log=""
expect_aps=""
expect_mask=""
expect_previous=""
profile=""

usage() {
  cat <<'EOF' >&2
Usage: verify-r02bi3ar2-log.sh --log PATH --mode MODE [options]

Modes:
  Success                 requires --expect-aps N --expect-mask 0xH
  PostInitTerminal        optional --expect-previous STATE
  PreInitRejectedRestored
  ProductionProfile       --profile NAME

Options:
  --expect-aps N          exact number of APs (distinct logical IDs) that won
  --expect-mask 0xH       exact final online mask (whole-token compare)
  --expect-previous STATE post-INIT terminal previous-state token
  --profile NAME          production profile name
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --log) log="${2:?}"; shift 2 ;;
    --mode) mode="${2:?}"; shift 2 ;;
    --expect-aps) expect_aps="${2:?}"; shift 2 ;;
    --expect-mask) expect_mask="${2:?}"; shift 2 ;;
    --expect-previous) expect_previous="${2:?}"; shift 2 ;;
    --profile) profile="${2:?}"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; usage; exit 2 ;;
  esac
done

[[ -n "$mode" ]] || { echo "missing --mode" >&2; usage; exit 2; }
[[ -n "$log" ]] || { echo "missing --log" >&2; usage; exit 2; }
[[ -f "$log" ]] || { echo "missing log: $log" >&2; exit 2; }

fail(){ echo "FAIL: $*" >&2; exit 1; }
pass(){ echo "PASS: $*"; }
has(){ grep -Fq "$1" "$log"; }
# Positive evidence must anchor at line start: one echoed/quoted line
# containing every marker must not pass. Forbidden checks keep
# substring has() (fail-closed).
has_anchor(){ awk -v m="$1" 'index($0,m)==1{f=1} END{exit !f}' "$log"; }
has_token_on(){ awk -v p="$1" -v t="$2" 'index($0,p)==1 && index($0,t)>0{f=1} END{exit !f}' "$log"; }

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
  local hex="${raw:2}"
  hex=$(printf '%s' "$hex" | tr 'A-F' 'a-f')
  hex=$(printf '%s' "$hex" | sed 's/^0*//')
  [[ -n "$hex" ]] || hex="0"
  printf '0x%s' "$hex"
}

# Whole-token final-mask anchor. The mask token must be followed by a space or
# end-of-line, so `0x3` does NOT match inside `0x30`. Requires exactly one.
final_mask_matches() {
  # Exit status of grep is irrelevant here (we only use the count); ignore it
  # via a benign command wrapper so the count is always returned.
  set +e
  local n
  n=$(grep -Ec '^\[R02BI3AR2\] final online mask mask=0x[0-9a-fA-F]+([[:space:]]|$)' "$log")
  set -e
  printf '%s' "$n"
}

extract_final_mask() {
  local line
  line=$(grep -E '^\[R02BI3AR2\] final online mask mask=0x[0-9a-fA-F]+([[:space:]]|$)' "$log" | head -1)
  printf '%s' "$line" | grep -oE 'mask=0x[0-9a-fA-F]+' | head -1 | cut -d= -f2
}

extract_final_aps() {
  local line
  line=$(grep -E '^\[R02BI3AR2\] final online mask mask=0x[0-9a-fA-F]+([[:space:]]|$)' "$log" | head -1)
  printf '%s' "$line" | grep -oE 'expected_aps=[0-9]+' | head -1 | cut -d= -f2
}

# --- Per-AP ordered quadruple validator (awk, single pass over the log) ----
# Verifies, for each distinct logical_id that appears in the four marker types:
#   won < commit < mask-updated < deadline-honored  (strictly increasing lines)
#   commit-before-next-attempt (global monotonicity across APs)
#   no duplicate `won` per logical_id (AP overlap / duplicate logical rejection)
#   per-AP epoch consistency: each AP's own quadruple uses ONE attempt_epoch
#     (distinct APs are separate serialized attempts, so epochs legitimately
#     differ across APs; the BSP re-publishes a fresh epoch per AP)
# Prints exactly one line per violation; exits 0 (no violations) or 1.
verify_quadruple_order() {
  awk '
    BEGIN { fail=0; won_count=0; commit_count=0; n_aps=0; }
    function ep_ok(id, ep) {
      if (ep == "") { print "missing attempt_epoch"; fail=1; return; }
      if (first_epoch[id] == "") { first_epoch[id]=ep; }
      else if (first_epoch[id] != ep) { print "inconsistent attempt_epoch for logical_id " id; fail=1; }
    }
    /^\[R02BI3AR2\] AP Online arbitration won/ {
      id = match_id(); ep = match_epoch();
      if (id == "") { print "missing logical_id in won marker"; fail=1; next; }
      ep_ok(id, ep);
      if (won_seen[id]) { print "duplicate/overlap won for logical_id " id; fail=1; }
      won_seen[id]=1;
      # commit-before-next-attempt: before this new attempt, every prior won AP
      # (won_count) must already have committed (commit_count).
      if (commit_count < won_count) { print "commit after next attempt (logical_id " id ")"; fail=1; }
      next_expected[id]="commit";
      won_count++;
      n_aps++;
    }
    /^\[R02BI3AR2\] Online commit completed/ {
      id = match_id(); ep = match_epoch();
      if (id == "") { print "missing logical_id in commit marker"; fail=1; next; }
      ep_ok(id, ep);
      if (!won_seen[id]) { print "commit without authorization (logical_id " id ")"; fail=1; }
      else if (next_expected[id] != "commit") { print "out-of-order commit (logical_id " id ")"; fail=1; }
      next_expected[id]="mask";
      commit_count++;
    }
    /^\[R02BI3AR2\] online mask updated/ {
      id = match_id(); ep = match_epoch();
      if (id == "") { print "missing logical_id in mask marker"; fail=1; next; }
      ep_ok(id, ep);
      if (next_expected[id] != "mask") { print "effect/mask before commit (logical_id " id ")"; fail=1; }
      next_expected[id]="honor";
    }
    /^\[R02BI3AR2\] AP deadline honored/ {
      id = match_id(); ep = match_epoch();
      if (id == "") { print "missing logical_id in honored marker"; fail=1; next; }
      ep_ok(id, ep);
      if (next_expected[id] != "honor") { print "out-of-order deadline honored (logical_id " id ")"; fail=1; }
      next_expected[id]="done";
    }
    END {
      if (fail) exit 1;
      if (n_aps == 0) { print "no AP arbitration won markers"; exit 1; }
      # every won AP must complete the full quadruple (auth without commit fails)
      for (id in won_seen) {
        if (next_expected[id] != "done") { print "authorization without commit (logical_id " id ")"; fail=1; }
      }
      if (fail) exit 1;
    }
    function match_id() {
      if (match($0, /logical_id=[0-9]+/)) {
        s=substr($0, RSTART, RLENGTH); sub(/logical_id=/, "", s); return s;
      }
      return "";
    }
    function match_epoch() {
      if (match($0, /attempt_epoch=[0-9]+/)) {
        s=substr($0, RSTART, RLENGTH); sub(/attempt_epoch=/, "", s); return s;
      }
      return "";
    }
  ' "$log"
}

# --- Calibration + HPET restore before first INIT (reuse I.3A-F ordering) ---
check_calibration() {
  has_anchor '[R02BI3AF] frequency source selected source=' || fail "missing frequency source"
  has_token_on '[R02BI3AF] frequency source selected' 'frequency_hz=' || fail "missing frequency_hz"
  if has_token_on '[R02BI3AF] frequency source selected' 'source=hpet-calibrated'; then
    has_anchor '[R02BI3AF] HPET configuration restore verified' || fail "missing restore verified"
    restore_line=$(grep -n '^\[R02BI3AF\] HPET configuration restore verified' "$log" | head -1 | cut -d: -f1)
    if grep -qE '^\[R02BI3A\].*(INIT deadline honored|stage=InitSent)' "$log"; then
      init_line=$(grep -nE '^\[R02BI3A\].*(INIT deadline honored|stage=InitSent)' "$log" | head -1 | cut -d: -f1)
      [[ "$restore_line" -lt "$init_line" ]] || fail "INIT before HPET restore"
    fi
  else
    has_token_on '[R02BI3AF] frequency source selected' 'source=cpuid-0x15' || has_token_on '[R02BI3AF] frequency source selected' 'source=cpuid-0x16' || fail "unknown frequency source"
  fi
  has_anchor '[R02BI3AF] calibration protocol passed' || fail "missing calibration protocol passed"
  has 'calibration rejected' && fail "unexpected calibration rejected"
  has 'restore unproven' && fail "unexpected restore unproven"
  has 'clock unavailable' && fail "unexpected clock unavailable"
  has 'MissingFrequency' && fail "unexpected MissingFrequency"
  has 'CalibrationFailed' && fail "unexpected CalibrationFailed"
  return 0
}

case "$mode" in
  Success|success)
    [[ -n "$expect_aps" ]] || fail "Success requires --expect-aps"
    [[ -n "$expect_mask" ]] || fail "Success requires --expect-mask"

    # Exactly one anchored final mask marker.
    n=$(final_mask_matches)
    [[ "$n" -eq 1 ]] || fail "expected exactly 1 final online mask marker, found $n"

    # Whole-token, numeric, case-normalized compare.
    expected=$(normalize_mask "$expect_mask") || fail "invalid expect-mask: $expect_mask"
    actual=$(normalize_mask "$(extract_final_mask)") || fail "invalid final mask token in log"
    [[ "$actual" == "$expected" ]] || fail "final mask actual=$actual expected=$expected"

    # expected_aps in the marker must equal --expect-aps.
    actual_aps=$(extract_final_aps)
    [[ "$actual_aps" == "$expect_aps" ]] || fail "final marker expected_aps=$actual_aps expected=$expect_aps"

    # Forbidden patterns in Success.
    has 'BSP terminal arbitration won' && fail "unexpected terminal arbitration"
    has 'post-INIT deadline timeout is terminal' && fail "unexpected terminal timeout"
    has 'late AP transition rejected' && fail "unexpected late rejection"
    has 'slot quarantined' && fail "unexpected quarantined slot"

    check_calibration

    # Per-AP ordered quadruple + count + epoch consistency.
    set +e
    quad_out=$(verify_quadruple_order)
    quad_status=$?
    set -e
    if [[ "$quad_status" -ne 0 ]]; then
      printf '%s\n' "$quad_out" >&2
      fail "ordered quadruple / epoch / overlap violation"
    fi

    # Exact AP count == number of distinct suffixed won markers.
    set +e
    actual_count=$(grep -cE '^\[R02BI3AR2\] AP Online arbitration won' "$log")
    set -e
    [[ "$actual_count" == "$expect_aps" ]] || fail "AP won count actual=$actual_count expected=$expect_aps"

    pass "R2 Success aps=$expect_aps mask=$expect_mask"
    ;;

  PostInitTerminal|post-init-terminal)
    has_anchor '[R02BI3AF] frequency source selected source=' || fail "missing frequency source"
    check_calibration
    has_anchor '[R02BI3AR2] BSP terminal arbitration won' || fail "missing terminal arbitration marker"
    has_anchor '[R02BI3AR2] post-INIT deadline timeout is terminal' || fail "missing terminal span marker"
    # After terminal, only exact late rejection is permitted.
    has 'AP Online arbitration won' && fail "authorization after terminal"
    has 'Online commit completed' && fail "commit after terminal"
    has 'final online mask' && fail "final mask after terminal"
    if [[ -n "$expect_previous" ]]; then
      has_token_on '[R02BI3AR2] BSP terminal arbitration won' "previous=$expect_previous" || has_token_on '[R02BI3AR2] BSP terminal arbitration won' "prior=$expect_previous" \
        || fail "missing expected previous state: $expect_previous"
    fi
    pass "R2 PostInitTerminal${expect_previous:+ previous=$expect_previous}"
    ;;

  PreInitRejectedRestored|pre-init-rejected-restored)
    has_anchor '[R02BI3AF] calibration rejected reason=' || fail "missing calibration reject"
    has_token_on '[R02BI3AF] calibration rejected' 'restore=verified' || fail "missing verified restore"
    has_token_on '[R02BI3AF] calibration rejected' 'BSP-only before INIT' || fail "missing BSP-only"
    # `bootstrap clock unavailable error=CalibrationFailed` is the legitimate
    # downstream report of a calibration-unstable rejection (the R02BI3A layer
    # reports no clock after the rejection), so it is permitted here — matching
    # the I.3A-F PreInitRejectedRestored contract (verify-r02bi3af-log.sh).
    has 'INIT deadline honored' && fail "unexpected INIT"
    has 'SIPI deadline honored' && fail "unexpected SIPI"
    has 'AP Online arbitration won' && fail "unexpected AP Online"
    pass "R2 PreInitRejectedRestored"
    ;;

  ProductionProfile|production-profile)
    [[ -n "$profile" ]] || fail "ProductionProfile requires --profile"
    has_anchor '[R02BI3AF] frequency source selected source=' || fail "missing frequency source"
    check_calibration
    case "$profile" in
      r02b-i3ar2-linearizable)
        has_anchor '[R02BI3AR2] final online mask' || fail "missing final online mask for profile $profile"
        ;;
      *)
        fail "unknown production profile: $profile"
        ;;
    esac
    pass "R2 ProductionProfile profile=$profile"
    ;;

  *) fail "bad mode $mode" ;;
esac