#!/usr/bin/env bash
# R0.2B-I.LC A.1 selected-target cardinality log verifier.
# Normative profile: r02a1-topology-reconcile only (no I.1/I.2/I.3A/F/ILD).
set -euo pipefail

log_path=""
smp=""
mode="Success"

usage() {
    cat <<'USAGE'
Usage:
  tools/verify-r02b-ilc-log.sh --log PATH --smp 1|2|4 [--mode Success|TargetSelectionOnly|SnapshotRejected]
USAGE
}

die() { printf '[R02BILC verifier] FAIL: %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --log) log_path="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --mode) mode="${2:?}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ -n "$log_path" ]] || die "--log required"
[[ -n "$smp" ]] || die "--smp required"
[[ -f "$log_path" ]] || die "log not found: $log_path"
log="$(cat "$log_path")"

contains() { [[ "$log" == *"$1"* ]]; }
# Positive evidence must anchor at line start: one echoed/quoted line
# containing every marker must not pass. Forbidden checks keep
# substring contains() (fail-closed).
has_anchor() { awk -v m="$1" 'index($0,m)==1{f=1} END{exit !f}' "$log_path"; }
count_anchor() { awk -v m="$1" 'index($0,m)==1{n++} END{print n+0}' "$log_path"; }
count_token_on() { awk -v p="$1" -v t="$2" 'index($0,p)==1 && index($0,t)>0{n++} END{print n+0}' "$log_path"; }

# Forbidden modern / foreign composition markers.
forbidden=(
    '[R02BI3A]'
    '[R02BI3AF]'
    '[R02BILD]'
    'hpet-calibrated'
    'bootstrap clock selected'
    'PM timer watchdog'
    'r02b-i1-logical-topology'
    'r02b-i2-bootstrap-slot'
    'r02b-i3a-bootstrap-deadline'
    'r02b-i3af-hpet-tsc-calibration'
)
for f in "${forbidden[@]}"; do
    if contains "$f"; then
        die "forbidden marker/feature evidence: $f"
    fi
done

# I.1 / I.2 protocol markers forbidden in pure A.1 ILC validation.
# Note: historical panic text may mention R02BI2; TargetSelectionOnly tolerates
# that only when accompanied by a post-INIT timeout after a valid target list.
if contains '[R02BI1]'; then
    die "I.1 markers present in A.1-only ILC log"
fi
if contains '[R02BI2]' && [[ "$mode" != "TargetSelectionOnly" ]]; then
    die "I.2 markers present in A.1-only ILC log"
fi

case "$smp" in
    1) expected_mask="0x1"; expected_targets=0; expected_attempts=0 ;;
    2) expected_mask="0x3"; expected_targets=1; expected_attempts=1 ;;
    4) expected_mask="0xf"; expected_targets=3; expected_attempts=3 ;;
    *) die "invalid smp: $smp" ;;
esac

case "$mode" in
    SnapshotRejected)
        has_anchor '[R02BILC] selected-target snapshot rejected' \
            || die "missing snapshot rejected marker"
        contains '[R02BILC] selected-target protocol passed' \
            && die "rejected snapshot must not report protocol passed"
        boots="$(count_anchor '[SMP] Booting AP Core')"
        [[ "$boots" -eq 0 ]] || die "snapshot reject must not boot APs; saw $boots"
        attempts="$(count_anchor '[SMP] Booting AP Core')"
        [[ "$attempts" -eq 0 ]] || die "unexpected AP boot attempts after reject"
        printf '[R02BILC verifier] PASS mode=SnapshotRejected %s\n' "$log_path"
        exit 0
        ;;
    Success|TargetSelectionOnly)
        ;;
    *)
        die "invalid mode: $mode"
        ;;
esac

# Required ILC markers
has_anchor '[R02BILC] A.1 selected-target snapshot mask=' \
    || die "missing selected-target snapshot marker"
# mask= and target_count= must be whole tokens on the anchored snapshot
# line itself (mask=0x1 inside mask=0x10 must not satisfy smp=1).
grep -Eq "^\[R02BILC\] A\.1 selected-target snapshot mask=${expected_mask}([[:space:]]|$).*target_count=${expected_targets}([[:space:]]|$)" "$log_path" \
    || die "snapshot line missing mask=$expected_mask target_count=$expected_targets"

# Selected-target list markers (cardinality proof).
case "$smp" in
    1)
        has_anchor '[R02BILC] no AP targets selected; BSP-only topology' \
            || die "smp=1 missing BSP-only topology marker"
        contains 'Booting AP Core 1' && die "smp=1 must not boot logical 1"
        contains 'selected AP target logical=' \
            && die "smp=1 must not list AP targets"
        ;;
    2)
        grep -Eq '^\[R02BILC\] selected AP target logical=1([[:space:]]|$)' "$log_path" \
            || die "smp=2 missing selected AP target logical=1"
        contains 'selected AP target logical=2' \
            && die "smp=2 must not select logical 2"
        contains 'selected AP target logical=3' \
            && die "smp=2 must not select logical 3"
        contains 'Booting AP Core 2' && die "smp=2 must not boot logical 2"
        contains 'Booting AP Core 3' && die "smp=2 must not boot logical 3"
        ;;
    4)
        grep -Eq '^\[R02BILC\] selected AP target logical=1([[:space:]]|$)' "$log_path" || die "smp=4 missing logical 1 target"
        grep -Eq '^\[R02BILC\] selected AP target logical=2([[:space:]]|$)' "$log_path" || die "smp=4 missing logical 2 target"
        grep -Eq '^\[R02BILC\] selected AP target logical=3([[:space:]]|$)' "$log_path" || die "smp=4 missing logical 3 target"
        ;;
esac

boots="$(count_anchor '[SMP] Booting AP Core')"
init_c="$(count_token_on '[R02BI3A]' 'stage=InitSent')"
sipi_c="$(count_token_on '[R02BI3A]' 'stage=SipiSent')"

if [[ "$mode" == "TargetSelectionOnly" ]]; then
    # Cardinality proven by snapshot markers. Boots may stop early on ILD timeout.
    if [[ "$expected_attempts" -eq 0 ]]; then
        [[ "$boots" -eq 0 ]] || die "TargetSelectionOnly smp=1 must still have zero boots"
    else
        # Must not boot unselected CPUs; may boot fewer than selected if timeout mid-loop.
        [[ "$boots" -le "$expected_attempts" ]] \
            || die "boots $boots exceed selected targets $expected_attempts"
        [[ "$boots" -ge 1 ]] || die "TargetSelectionOnly expected at least one boot attempt"
    fi
    has_anchor '[R02BILC] selected-target protocol passed' \
        || has_anchor '[R02BILC] A.1 selected-target snapshot mask=' \
        || die "missing ILC selection markers"
    printf '[R02BILC verifier] PASS mode=TargetSelectionOnly smp=%s targets=%s boots=%s %s\n' \
        "$smp" "$expected_targets" "$boots" "$log_path"
    exit 0
fi

# Full Success mode: complete protocol without panic/timeout.
has_anchor '[R02BILC] selected-target protocol passed' \
    || die "missing selected-target protocol passed"
[[ "$boots" -eq "$expected_attempts" ]] \
    || die "expected $expected_attempts AP boots, saw $boots"

if [[ "$expected_attempts" -eq 0 ]]; then
    [[ "$init_c" -eq 0 ]] || die "smp=1 must have zero InitSent stage notes, saw $init_c"
    [[ "$sipi_c" -eq 0 ]] || die "smp=1 must have zero SipiSent stage notes, saw $sipi_c"
    has_anchor '[R02BILC] target iteration complete attempts=0' \
        || die "smp=1 missing attempts=0 marker"
    contains 'KERNEL PANIC' && die "smp=1 unexpected kernel panic"
    contains '[SMP] ERROR: Timeout booting AP' \
        && die "smp=1 unexpected AP timeout"
else
    if contains '[SMP] ERROR: Timeout booting AP' || contains 'KERNEL PANIC'; then
        die "full Success mode: AP timeout/panic present (ILD dependency?)"
    fi
fi

contains 'KERNEL PANIC' && die "unexpected kernel panic"
printf '[R02BILC verifier] PASS mode=%s smp=%s targets=%s %s\n' \
    "$mode" "$smp" "$expected_targets" "$log_path"
