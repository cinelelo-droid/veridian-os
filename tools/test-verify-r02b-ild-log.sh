#!/usr/bin/env bash
# Synthetic positive/negative tests for tools/verify-r02b-ild-log.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
verifier="$root/tools/verify-r02b-ild-log.sh"
tmpdir="$(mktemp -d /tmp/r02b-ild-verifier.XXXXXX)"
trap 'rm -rf "$tmpdir"' EXIT

pass=0
fail=0

expect_pass() {
    local name="$1"
    shift
    if "$@" >"$tmpdir/out.txt" 2>"$tmpdir/err.txt"; then
        pass=$((pass + 1))
        printf 'PASS %s\n' "$name"
    else
        fail=$((fail + 1))
        printf 'FAIL %s (expected pass)\n' "$name"
        cat "$tmpdir/err.txt" >&2 || true
    fi
}

expect_fail() {
    local name="$1"
    shift
    if "$@" >"$tmpdir/out.txt" 2>"$tmpdir/err.txt"; then
        fail=$((fail + 1))
        printf 'FAIL %s (expected reject)\n' "$name"
    else
        pass=$((pass + 1))
        printf 'PASS %s (rejected as expected)\n' "$name"
    fi
}

# Positive I.2 historical success
cat >"$tmpdir/i2-ok.log" <<'LOG'
[R02BI2] AP attempt published logical_id=1
[R02BI2] AP attempt published logical_id=2
[R02BI2] AP attempt published logical_id=3
[R02BILD] legacy wait entered target=Online budget=100000 initial_stage=4
[R02BILD] AP progress observed from=4 to=5 renewal=1 budget=100000
[R02BILD] AP progress observed from=5 to=8 renewal=2 budget=100000
[R02BILD] final Acquire observation target=Online observed=9
[R02BILD] target observed at final Acquire
[R02BILD] legacy wait passed target=Online
[R02BILD] corrective protocol passed
[R02BI2] AP online acknowledged logical_id=1
[SMP] AP Core 1 booted successfully.
[R02BILD] legacy wait entered target=Online budget=100000 initial_stage=4
[R02BILD] legacy wait passed target=Online
[R02BILD] corrective protocol passed
[R02BI2] AP online acknowledged logical_id=2
[SMP] AP Core 2 booted successfully.
[R02BILD] legacy wait entered target=Online budget=100000 initial_stage=4
[R02BILD] legacy wait passed target=Online
[R02BILD] corrective protocol passed
[R02BI2] AP online acknowledged logical_id=3
[SMP] AP Core 3 booted successfully.
[R02BI2] bootstrap slot protocol passed
LOG
expect_pass i2-success \
    "$verifier" --log "$tmpdir/i2-ok.log" --profile i2 --expected-aps 3 --expected-mask 0xf --expected-attempts 3

# Positive timeout terminal
cat >"$tmpdir/i2-timeout.log" <<'LOG'
[R02BILD] legacy wait entered target=Online budget=100000 initial_stage=4
[R02BILD] final Acquire observation target=Online observed=8
[R02BILD] legacy timeout target=Online last_stage=8 renewals=3
[SMP] ERROR: Timeout booting AP Core 1! Diagnostic flag: 5
KERNEL PANIC: [R02BI2] post-INIT AP timeout is terminal; slot quarantined
LOG
expect_pass i2-terminal-timeout \
    "$verifier" --log "$tmpdir/i2-timeout.log" --profile i2 --mode TerminalTimeout --expected-aps 0 --expected-attempts 0

# Negative: modern I.3A composition
cat >"$tmpdir/i3a-mixed.log" <<'LOG'
[R02BI3A] bootstrap clock selected
[R02BILD] legacy wait entered target=Online budget=100000
[R02BILD] corrective protocol passed
[R02BI2] AP online acknowledged logical_id=1
[SMP] AP Core 1 booted successfully.
[R02BI2] AP online acknowledged logical_id=2
[SMP] AP Core 2 booted successfully.
[R02BI2] AP online acknowledged logical_id=3
[SMP] AP Core 3 booted successfully.
LOG
expect_fail reject-i3a-composition \
    "$verifier" --log "$tmpdir/i3a-mixed.log" --profile i2 --expected-aps 3 --expected-attempts 3

# Negative: I.3A-F marker
cat >"$tmpdir/i3af.log" <<'LOG'
[R02BI3AF] hpet-calibrated frequency
[R02BILD] corrective protocol passed
LOG
expect_fail reject-i3af \
    "$verifier" --log "$tmpdir/i3af.log" --profile i2 --expected-aps 0 --expected-attempts 0

# Negative: panic on success mode
cat >"$tmpdir/panic.log" <<'LOG'
[R02BILD] legacy wait entered target=Online budget=100000
[R02BILD] corrective protocol passed
KERNEL PANIC: oops
[R02BI2] AP online acknowledged logical_id=1
[SMP] AP Core 1 booted successfully.
[R02BI2] AP online acknowledged logical_id=2
[SMP] AP Core 2 booted successfully.
[R02BI2] AP online acknowledged logical_id=3
[SMP] AP Core 3 booted successfully.
LOG
expect_fail reject-panic \
    "$verifier" --log "$tmpdir/panic.log" --profile i2 --expected-aps 3 --expected-attempts 3

# Negative: missing corrective marker
cat >"$tmpdir/no-ild.log" <<'LOG'
[R02BI2] AP online acknowledged logical_id=1
[SMP] AP Core 1 booted successfully.
[R02BI2] AP online acknowledged logical_id=2
[SMP] AP Core 2 booted successfully.
[R02BI2] AP online acknowledged logical_id=3
[SMP] AP Core 3 booted successfully.
[R02BI2] bootstrap slot protocol passed
LOG
expect_fail reject-missing-ild \
    "$verifier" --log "$tmpdir/no-ild.log" --profile i2 --expected-aps 3 --expected-attempts 3

# Negative: legacy timeout on success mode
cat >"$tmpdir/timeout-success-mode.log" <<'LOG'
[R02BILD] legacy wait entered target=Online budget=100000
[R02BILD] corrective protocol passed
[SMP] ERROR: Timeout booting AP Core 1!
[R02BI2] AP online acknowledged logical_id=1
[SMP] AP Core 1 booted successfully.
[R02BI2] AP online acknowledged logical_id=2
[SMP] AP Core 2 booted successfully.
[R02BI2] AP online acknowledged logical_id=3
[SMP] AP Core 3 booted successfully.
LOG
expect_fail reject-timeout-in-success \
    "$verifier" --log "$tmpdir/timeout-success-mode.log" --profile i2 --expected-aps 3 --expected-attempts 3

# Positive A.1 style
cat >"$tmpdir/a1-ok.log" <<'LOG'
[R02A1] topology reconciliation online_mask=0x3
[R02BILD] legacy wait entered target=Ready budget=100000 progress=4
[R02BILD] AP progress observed from=4 to=7 renewal=1 budget=100000
[R02BILD] legacy wait passed target=Ready
[R02BILD] corrective protocol passed
[SMP] AP Core 1 booted successfully.
OnlinePublished
LOG
expect_pass a1-success \
    "$verifier" --log "$tmpdir/a1-ok.log" --profile a1 --expected-aps 1 --expected-mask 0x3 --expected-attempts 1

printf '\n[R02BILD verifier tests] pass=%s fail=%s\n' "$pass" "$fail"
[[ "$fail" -eq 0 ]]
