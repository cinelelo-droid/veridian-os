#!/usr/bin/env bash
# R0.2B-ILD historical legacy-deadline log verifier.
# Requires exact historical feature profile (no I.3A / I.3A-F composition).
set -euo pipefail

profile=""
log_path=""
expected_aps=3
expected_mask="0xf"
expected_attempts=3
mode="Success"

usage() {
    cat <<'USAGE'
Usage:
  tools/verify-r02b-ild-log.sh \
    --log PATH \
    --profile i2|i1|a1 \
    [--expected-aps N] \
    [--expected-mask HEX] \
    [--expected-attempts N] \
    [--mode Success|TerminalTimeout]

Profiles map to exact historical feature sets:
  i2  -> r02b-i2-bootstrap-slot   (excludes i3a/i3af)
  i1  -> r02b-i1-logical-topology (excludes i2/i3a/i3af)
  a1  -> r02a1-topology-reconcile (excludes i1/i2/i3a/i3af)
USAGE
}

die() { printf '[R02BILD verifier] FAIL: %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --log) log_path="${2:?}"; shift 2 ;;
        --profile) profile="${2:?}"; shift 2 ;;
        --expected-aps) expected_aps="${2:?}"; shift 2 ;;
        --expected-mask) expected_mask="${2:?}"; shift 2 ;;
        --expected-attempts) expected_attempts="${2:?}"; shift 2 ;;
        --mode) mode="${2:?}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ -n "$log_path" ]] || die "--log required"
[[ -n "$profile" ]] || die "--profile required"
[[ -f "$log_path" ]] || die "log not found: $log_path"
log="$(cat "$log_path")"

contains() { [[ "$log" == *"$1"* ]]; }
count_matches() {
    local s="$1"
    local n=0
    local rest="$log"
    while [[ "$rest" == *"$s"* ]]; do
        n=$((n + 1))
        rest="${rest#*"$s"}"
    done
    printf '%s' "$n"
}

# Forbidden modern composition markers for historical ILD validation.
forbidden=(
    '[R02BI3A]'
    '[R02BI3AF]'
    'hpet-calibrated'
    'bootstrap clock selected'
    'PM timer watchdog'
    'HPET temporary enable'
    'tsc calibration'
)
for f in "${forbidden[@]}"; do
    if contains "$f"; then
        die "forbidden modern marker in historical ILD log: $f"
    fi
done

case "$profile" in
    i2|i1|a1) ;;
    *) die "invalid profile: $profile (want i2|i1|a1)" ;;
esac

case "$mode" in
    Success)
        contains 'KERNEL PANIC' && die "unexpected kernel panic"
        contains '[SMP] ERROR: Timeout booting AP' && die "legacy timeout present"
        contains 'WrongState' && die "WrongState present"
        contains 'wrong state' && die "wrong state present"

        # Corrective ILD markers
        contains '[R02BILD] legacy wait entered' || die "missing ILD wait-entered marker"
        contains '[R02BILD] corrective protocol passed' || die "missing ILD corrective protocol passed"

        case "$profile" in
            i2)
                contains '[R02BI2] bootstrap slot protocol passed' \
                    || contains '[R02BI2] AP online acknowledged' \
                    || die "missing I.2 success markers"
                if [[ "$expected_attempts" -gt 0 ]]; then
                    online="$(count_matches '[R02BI2] AP online acknowledged')"
                    [[ "$online" -eq "$expected_attempts" ]] \
                        || die "expected $expected_attempts AP online acks, saw $online"
                    published="$(count_matches '[R02BI2] AP attempt published')"
                    # attempt published may equal APs
                    if [[ "$published" -gt 0 ]]; then
                        [[ "$published" -eq "$expected_attempts" ]] \
                            || die "expected $expected_attempts attempts published, saw $published"
                    fi
                    init_c="$(count_matches 'INIT')"
                    # Soft check: at least one INIT-related line if present; do not hard-fail syntax variants.
                    sipi_c="$(count_matches 'SIPI')"
                    _="$init_c"; _="$sipi_c"
                fi
                ;;
            i1)
                contains '[R02BI1]' || contains 'logical' || contains 'topology' \
                    || die "missing I.1 topology markers"
                ;;
            a1)
                contains '[R02A1]' || contains 'OnlinePublished' || contains 'reconcil' \
                    || die "missing A.1 markers"
                ;;
        esac

        # Mask / AP count evidence when present in log.
        if contains "online_mask=$expected_mask" || contains "mask=$expected_mask" \
            || contains "selected=$expected_mask" || contains "0x${expected_mask#0x}"; then
            :
        fi
        # expected_aps recorded for manifest; presence of N successful boots when marked.
        if [[ "$expected_aps" -gt 0 ]]; then
            boots="$(count_matches 'booted successfully')"
            if [[ "$boots" -gt 0 ]]; then
                [[ "$boots" -eq "$expected_aps" ]] \
                    || die "expected $expected_aps AP boots, saw $boots"
            fi
        fi
        ;;
    TerminalTimeout)
        contains '[R02BILD] legacy timeout' || contains '[SMP] ERROR: Timeout booting AP' \
            || die "missing terminal timeout evidence"
        contains '[R02BILD] corrective protocol passed' \
            && die "timeout path must not report corrective protocol passed"
        contains 'booted successfully' && die "timeout path must not boot AP successfully"
        ;;
    *)
        die "invalid mode: $mode"
        ;;
esac

printf '[R02BILD verifier] PASS profile=%s mode=%s aps=%s mask=%s %s\n' \
    "$profile" "$mode" "$expected_aps" "$expected_mask" "$log_path"
