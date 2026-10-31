#!/usr/bin/env bash
# Synthetic positive/negative tests for tools/verify-r02b-ilc-log.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
verifier="$root/tools/verify-r02b-ilc-log.sh"
tmpdir="$(mktemp -d /tmp/r02b-ilc-verifier.XXXXXX)"
trap 'rm -rf "$tmpdir"' EXIT

pass=0
fail=0

expect_pass() {
    local name="$1"; shift
    if "$@" >"$tmpdir/out.txt" 2>"$tmpdir/err.txt"; then
        pass=$((pass + 1)); printf 'PASS %s\n' "$name"
    else
        fail=$((fail + 1)); printf 'FAIL %s (expected pass)\n' "$name"
        cat "$tmpdir/err.txt" >&2 || true
    fi
}

expect_fail() {
    local name="$1"; shift
    if "$@" >"$tmpdir/out.txt" 2>"$tmpdir/err.txt"; then
        fail=$((fail + 1)); printf 'FAIL %s (expected reject)\n' "$name"
    else
        local rc=$?
        if [[ "$rc" -eq 1 ]] && grep -q '^\[R02BILC verifier\] FAIL:' "$tmpdir/err.txt"; then
            pass=$((pass + 1)); printf 'PASS %s (rejected as expected)\n' "$name"
        else
            fail=$((fail + 1)); printf 'FAIL %s (verifier did not run normally, rc=%s)\n' "$name" "$rc"
            cat "$tmpdir/err.txt" >&2 || true
        fi
    fi
}

# 1. smp=1 correct
cat >"$tmpdir/smp1-ok.log" <<'LOG'
[R02A1] OBSERVE_BEFORE_SMP pre-SMP topology observed selected_mask=0x1 tlb_online_mask=0x1 reconcile_online_mask=0x0
[R02BILC] A.1 selected-target snapshot mask=0x1 target_count=0
[R02BILC] no AP targets selected; BSP-only topology
[R02BILC] target iteration complete attempts=0
[R02BILC] selected-target protocol passed
[R02A1] stage sequence=4 logical_cpu_id=0 apic_id=0 stage=OnlinePublished online_mask=0x1
LOG
expect_pass smp1-ok bash "$verifier" --log "$tmpdir/smp1-ok.log" --smp 1

# 2. smp=1 with INIT indevido
cat >"$tmpdir/smp1-init.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0x1 target_count=0
[R02BILC] no AP targets selected; BSP-only topology
[R02BILC] target iteration complete attempts=0
[R02BILC] selected-target protocol passed
[R02A1] stage sequence=5 logical_cpu_id=1 apic_id=1 stage=InitSent online_mask=0x1
LOG
expect_fail smp1-init-forbidden bash "$verifier" --log "$tmpdir/smp1-init.log" --smp 1

# 3. smp=1 with attempt indevido
cat >"$tmpdir/smp1-attempt.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0x1 target_count=0
[R02BILC] no AP targets selected; BSP-only topology
[R02BILC] target iteration complete attempts=0
[R02BILC] selected-target protocol passed
[SMP] Booting AP Core 1...
LOG
expect_fail smp1-attempt-forbidden bash "$verifier" --log "$tmpdir/smp1-attempt.log" --smp 1

# 4. smp=2 correct
cat >"$tmpdir/smp2-ok.log" <<'LOG'
[R02A1] OBSERVE_BEFORE_SMP pre-SMP topology observed selected_mask=0x3
[R02BILC] A.1 selected-target snapshot mask=0x3 target_count=1
[R02BILC] selected AP target logical=1 apic=1
[SMP] Booting AP Core 1...
[R02A1] stage sequence=5 logical_cpu_id=1 apic_id=1 stage=InitSent
[R02A1] stage sequence=6 logical_cpu_id=1 apic_id=1 stage=SipiSent
[SMP] AP Core 1 booted successfully.
[R02BILC] target iteration complete attempts=1
[R02BILC] selected-target protocol passed
LOG
expect_pass smp2-ok bash "$verifier" --log "$tmpdir/smp2-ok.log" --smp 2

# 5. smp=2 trying logical 2
cat >"$tmpdir/smp2-l2.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0x3 target_count=1
[R02BILC] selected AP target logical=1 apic=1
[SMP] Booting AP Core 1...
[SMP] Booting AP Core 2...
[R02BILC] target iteration complete attempts=2
[R02BILC] selected-target protocol passed
LOG
expect_fail smp2-logical2-forbidden bash "$verifier" --log "$tmpdir/smp2-l2.log" --smp 2

# 6. smp=2 trying logical 3
cat >"$tmpdir/smp2-l3.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0x3 target_count=1
[R02BILC] selected AP target logical=1 apic=1
[SMP] Booting AP Core 1...
[SMP] Booting AP Core 3...
[R02BILC] target iteration complete attempts=2
[R02BILC] selected-target protocol passed
LOG
expect_fail smp2-logical3-forbidden bash "$verifier" --log "$tmpdir/smp2-l3.log" --smp 2

# 7. smp=4 correct
cat >"$tmpdir/smp4-ok.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0xf target_count=3
[R02BILC] selected AP target logical=1 apic=1
[R02BILC] selected AP target logical=2 apic=2
[R02BILC] selected AP target logical=3 apic=3
[SMP] Booting AP Core 1...
[SMP] AP Core 1 booted successfully.
[SMP] Booting AP Core 2...
[SMP] AP Core 2 booted successfully.
[SMP] Booting AP Core 3...
[SMP] AP Core 3 booted successfully.
[R02BILC] target iteration complete attempts=3
[R02BILC] selected-target protocol passed
LOG
expect_pass smp4-ok bash "$verifier" --log "$tmpdir/smp4-ok.log" --smp 4

# 8. target selected missing (count mismatch)
cat >"$tmpdir/missing-target.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0xf target_count=2
[R02BILC] selected AP target logical=1 apic=1
[R02BILC] selected AP target logical=2 apic=2
[SMP] Booting AP Core 1...
[SMP] Booting AP Core 2...
[R02BILC] target iteration complete attempts=2
[R02BILC] selected-target protocol passed
LOG
expect_fail missing-selected-target bash "$verifier" --log "$tmpdir/missing-target.log" --smp 4

# 9. target duplicated (extra boot of same)
cat >"$tmpdir/dup.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0x3 target_count=1
[R02BILC] selected AP target logical=1 apic=1
[SMP] Booting AP Core 1...
[SMP] Booting AP Core 1...
[R02BILC] target iteration complete attempts=2
[R02BILC] selected-target protocol passed
LOG
expect_fail duplicate-attempt bash "$verifier" --log "$tmpdir/dup.log" --smp 2

# 10. wrong mask
cat >"$tmpdir/wrong-mask.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0xf target_count=0
[R02BILC] no AP targets selected; BSP-only topology
[R02BILC] target iteration complete attempts=0
[R02BILC] selected-target protocol passed
LOG
expect_fail wrong-mask bash "$verifier" --log "$tmpdir/wrong-mask.log" --smp 1

# 11. modern feature present
cat >"$tmpdir/modern.log" <<'LOG'
[R02BI3A] bootstrap clock selected
[R02BILC] A.1 selected-target snapshot mask=0x1 target_count=0
[R02BILC] no AP targets selected; BSP-only topology
[R02BILC] target iteration complete attempts=0
[R02BILC] selected-target protocol passed
LOG
expect_fail modern-forbidden bash "$verifier" --log "$tmpdir/modern.log" --smp 1

# 12. ILD marker present
cat >"$tmpdir/ild.log" <<'LOG'
[R02BILD] legacy wait entered target=Ready budget=100000
[R02BILC] A.1 selected-target snapshot mask=0x1 target_count=0
[R02BILC] no AP targets selected; BSP-only topology
[R02BILC] target iteration complete attempts=0
[R02BILC] selected-target protocol passed
LOG
expect_fail ild-forbidden bash "$verifier" --log "$tmpdir/ild.log" --smp 1

# 13. ILD timeout after correct target iteration (smp=4 TargetSelectionOnly)
cat >"$tmpdir/ild-timeout-after.log" <<'LOG'
[R02BILC] A.1 selected-target snapshot mask=0xf target_count=3
[R02BILC] selected AP target logical=1 apic=1
[R02BILC] selected AP target logical=2 apic=2
[R02BILC] selected AP target logical=3 apic=3
[SMP] Booting AP Core 1...
[SMP] ERROR: Timeout booting AP Core 1! Diagnostic flag: 5
KERNEL PANIC: timeout
[R02BILC] target iteration complete attempts=3
[R02BILC] selected-target protocol passed
LOG
expect_pass ild-timeout-target-selection-only \
    bash "$verifier" --log "$tmpdir/ild-timeout-after.log" --smp 4 --mode TargetSelectionOnly
expect_fail ild-timeout-full-success \
    bash "$verifier" --log "$tmpdir/ild-timeout-after.log" --smp 4 --mode Success

# 14. snapshot rejected before any attempt
cat >"$tmpdir/reject.log" <<'LOG'
[R02BILC] selected-target snapshot rejected reason=MissingBsp; BSP-only before AP attempt
LOG
expect_pass snapshot-rejected \
    bash "$verifier" --log "$tmpdir/reject.log" --smp 1 --mode SnapshotRejected

printf '\n[R02BILC verifier tests] pass=%s fail=%s\n' "$pass" "$fail"
[[ "$fail" -eq 0 ]]
