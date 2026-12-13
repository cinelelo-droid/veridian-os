#!/usr/bin/env bash
# Fixture tests for tools/s10_matrix.sh sidecar consumption (stub tools).
#
# Pins the WS4-CANON-1 sidecar contract that tools/phase2_boot_run.sh
# append_sidecar writes (ws4_run_id, ws4_runner_exit, ws4_wall_time_ns,
# ws4_wall_time_ms, ws4_env_string, ws4_recorded_at) plus the closure
# iter1_exit_status=124 invariant:
#   - a RED finalize on iterations 2+ must abort the matrix (the finalize
#     exit code must not be discarded),
#   - a sidecar missing ws4 keys must be RED, never silently green,
#   - an out-of-domain accel/backend spelling must be RED,
#   - iter1_exit_status other than 124 must be RED,
#   - an all-good stub matrix stays GREEN 23/23.
# Mutation coverage (one scenario per ws4 key/domain):
#   - a control cloned from the sealed smp2 sidecar values
#     (kernel/logs/ws4/matrix/smp2/run01.cmd.txt shape/domains) stays
#     GREEN; ws4_run_id follows the s10 --run-id contract (smp$S-m),
#   - run_id shape drift, non-integer runner_exit, negative or
#     non-integer wall_time_ns/ms, every accel/backend pair mismatch
#     direction, and malformed recorded_at must each be RED,
#   - dropping any single ws4 key must be RED.
# No QEMU or cargo is invoked; both runners are stubs in a temp tree.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TMP=$(mktemp -d /tmp/s10-matrix-tests.XXXXXX)
trap 'rm -rf "$TMP"' EXIT
pass=0
fail=0

ok() { echo "OK  $1"; pass=$((pass + 1)); }
bad() { echo "FAIL $1" >&2; fail=$((fail + 1)); }

write_stubs() {
    local repo="$1"
    mkdir -p "$repo/tools"
    cp "$ROOT/tools/s10_matrix.sh" "$repo/tools/s10_matrix.sh"
    cat >"$repo/tools/run-r02bi3ar2-kvm.sh" <<'EOF'
#!/usr/bin/env bash
set -uo pipefail
rr="" smp=1
while [[ $# -gt 0 ]]; do
    case "$1" in
        --run-root) rr="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --skip-build) shift ;;
        *) shift ;;
    esac
done
mkdir -p "$rr/logs"
{
    echo '[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets'
    echo '[PHASE2] platform manifest frozen ioapics=1 mask=0x1 installed=true'
    echo '[PHASE2] device broker initialized devices=1'
    echo '[PMM] reservation self-test passed (17 ranges)'
} >"$rr/logs/r02bi3ar2-smp${smp}.log"
{
    echo 'timestamp_start=2026-01-01T00:00:00+00:00'
    echo "backend=${STUB_BACKEND:-LINUX-KVM}"
    echo "iter1_exit_status=${STUB_ITER1:-124}"
    echo 'timestamp_end=2026-01-01T00:01:30+00:00'
} >"$rr/logs/r02bi3ar2-smp${smp}.cmd.txt"
exit "${STUB_BASE_RC:-124}"
EOF
    cat >"$repo/tools/phase2_boot_run.sh" <<'EOF'
#!/usr/bin/env bash
set -uo pipefail
mode="${1:?}"; shift
smp="" out="" runner_rc=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --smp) smp="${2:?}"; shift 2 ;;
        --run-id) shift 2 ;;
        --out) out="${2:?}"; shift 2 ;;
        --runner-rc) runner_rc="${2:?}"; shift 2 ;;
        *) shift ;;
    esac
done
sidecar="$out/logs/r02bi3ar2-smp${smp}.cmd.txt"
if [[ "$mode" == "run" ]]; then
    mkdir -p "$out/logs"
    {
        echo '[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets'
        echo '[PHASE2] platform manifest frozen ioapics=1 mask=0x1 installed=true'
        echo '[PHASE2] device broker initialized devices=1'
        echo '[PMM] reservation self-test passed (17 ranges)'
    } >"$out/logs/r02bi3ar2-smp${smp}.log"
    {
        echo 'timestamp_start=2026-01-01T00:00:00+00:00'
        echo "backend=${STUB_BACKEND:-LINUX-KVM}"
        echo "iter1_exit_status=${STUB_ITER1:-124}"
        echo 'timestamp_end=2026-01-01T00:01:30+00:00'
    } >"$sidecar"
    runner_rc="${runner_rc:-124}"
fi
ws4_mode="full"
fin_rc=0
if [[ "$mode" == "finalize" ]]; then
    ws4_mode="${STUB_WS4_MODE:-full}"
    fin_rc="${STUB_FINALIZE_RC:-0}"
fi
accel="kvm"
if [[ "$ws4_mode" == "badaccel" ]]; then
    accel="KVM"
fi
if [[ -n "${STUB_WS4_ACCEL:-}" ]]; then
    accel="$STUB_WS4_ACCEL"
fi
env_backend="${STUB_WS4_ENV_BACKEND:-${STUB_BACKEND:-LINUX-KVM}}"
case "$accel" in kvm) stub_cpu="host,migratable=off" ;; tcg) stub_cpu="max" ;; *) stub_cpu="UNKNOWN" ;; esac
drop_list=" ${STUB_WS4_DROP:-} "
drop_list="${drop_list//,/ }"
emit_ws4() {
    case "$drop_list" in
        *" $1 "*) return 0 ;;
    esac
    echo "$2"
}
if [[ "$ws4_mode" != "none" ]]; then
    {
        emit_ws4 run_id "ws4_run_id=${STUB_WS4_RUN_ID:-smp${smp}-m}"
        emit_ws4 runner_exit "ws4_runner_exit=${STUB_WS4_RUNNER_EXIT:-${runner_rc:-124}}"
        emit_ws4 wall_time_ns "ws4_wall_time_ns=${STUB_WS4_NS:-90000000000}"
        emit_ws4 wall_time_ms "ws4_wall_time_ms=${STUB_WS4_MS:-90000}"
        emit_ws4 env_string "ws4_env_string=WS4-CANON-1|qemu=${STUB_WS4_QEMU:-8.2.2}|accel=${accel}|cpu=${stub_cpu}|machine=q35|mem=256M|smp=${smp}|features=r02b-i3ar2-linearizable|timeout=90s|ovmf=4M|backend=${env_backend}|host=${STUB_WS4_HOST:-6.8.0-test}"
        emit_ws4 recorded_at "ws4_recorded_at=${STUB_WS4_RECORDED_AT:-2026-01-01T00:01:30Z}"
    } >>"$sidecar"
fi
if [[ "$smp" == "1" ]]; then
    printf 'CLASSIFICATION=BspOnly\n' >"$out/smp${smp}-m.classify.txt"
else
    printf 'PASS: R2 Success aps=1 mask=0x3\n' >"$out/smp${smp}-m.verify.txt"
fi
exit "$fin_rc"
EOF
    chmod +x "$repo/tools/run-r02bi3ar2-kvm.sh" "$repo/tools/phase2_boot_run.sh"
}

run_scenario() { # name [KNOB=value ...]; extra knobs passed via env
    local name="$1"; shift
    local repo="$TMP/$name/repo" rr="$TMP/$name/runroot" mroot="$TMP/$name/matrix"
    mkdir -p "$repo" "$rr"
    write_stubs "$repo"
    env RR="$rr" MROOT="$mroot" "$@" bash "$repo/tools/s10_matrix.sh" >"$TMP/$name.out" 2>&1
    return $?
}

expect_red() { # name label [KNOB=value ...]; mutation applies from run01
    local name="$1" label="$2"; shift 2
    run_scenario "$name" "$@"
    local rc=$?
    if [[ $rc -ne 0 ]] && grep -q 'RED at smp1 run01' "$TMP/$name/matrix/RESULT.txt" 2>/dev/null; then
        ok "$label -> RED"
    else
        bad "$label silently green (rc=$rc)"; cat "$TMP/$name.out" >&2 2>/dev/null || true
    fi
}

# 1. RED finalize on iterations 2+ aborts (finalize rc must propagate).
STUB_FINALIZE_RC=1 STUB_WS4_MODE=full STUB_ITER1=124 run_scenario finred
rc=$?
if [[ $rc -ne 0 ]] && grep -q 'RED at smp1 run02' "$TMP/finred/matrix/RESULT.txt" 2>/dev/null; then
    ok "finalize RED (exit 1) on iteration 2 aborts matrix"
else
    bad "finalize RED swallowed (rc=$rc)"; cat "$TMP/finred.out" >&2 2>/dev/null || true
fi

# 2. Missing ws4 keys on finalize -> RED, not silently green.
STUB_FINALIZE_RC=0 STUB_WS4_MODE=none STUB_ITER1=124 run_scenario nows4
rc=$?
if [[ $rc -ne 0 ]] && grep -q 'RED at smp1 run02' "$TMP/nows4/matrix/RESULT.txt" 2>/dev/null; then
    ok "missing ws4 keys -> RED"
else
    bad "missing ws4 keys silently green (rc=$rc)"; cat "$TMP/nows4.out" >&2 2>/dev/null || true
fi

# 3. Out-of-domain accel spelling (KVM uppercase) -> RED.
STUB_FINALIZE_RC=0 STUB_WS4_MODE=badaccel STUB_ITER1=124 run_scenario badaccel
rc=$?
if [[ $rc -ne 0 ]] && grep -q 'RED at smp1 run02' "$TMP/badaccel/matrix/RESULT.txt" 2>/dev/null; then
    ok "accel=KVM uppercase drift -> RED"
else
    bad "accel domain drift silently green (rc=$rc)"; cat "$TMP/badaccel.out" >&2 2>/dev/null || true
fi

# 4. iter1_exit_status != 124 -> RED even when wrapper exits 0.
STUB_FINALIZE_RC=0 STUB_WS4_MODE=full STUB_ITER1=1 run_scenario baditer
rc=$?
if [[ $rc -ne 0 ]] && grep -q 'RED at smp1' "$TMP/baditer/matrix/RESULT.txt" 2>/dev/null; then
    ok "iter1_exit_status=1 -> RED"
else
    bad "iter1 drift silently green (rc=$rc)"; cat "$TMP/baditer.out" >&2 2>/dev/null || true
fi

# 5. All-good control: full matrix GREEN 23/23, exit 0.
STUB_FINALIZE_RC=0 STUB_WS4_MODE=full STUB_ITER1=124 run_scenario allgood
rc=$?
if [[ $rc -eq 0 ]] && grep -q 'matrix-total-green=23/23' "$TMP/allgood/matrix/RESULT.txt" 2>/dev/null; then
    ok "all-good stub matrix -> GREEN 23/23 exit 0"
else
    bad "all-good control (rc=$rc)"; cat "$TMP/allgood.out" >&2 2>/dev/null || true
fi

# 6. Sealed-shape control: values cloned from the sealed smp2 sidecar
#    (qemu/host spellings, WSL2-KVM + accel=kvm pair, ns/ms pair,
#    recorded_at) stay GREEN 23/23.
run_scenario sealedgood STUB_BACKEND=WSL2-KVM STUB_WS4_ENV_BACKEND=WSL2-KVM STUB_WS4_QEMU="10.2.1(Debian 1:10.2.1+ds-1ubuntu3.1)" STUB_WS4_HOST=6.18.33.2-microsoft-standard-WSL2 STUB_WS4_NS=90243596346 STUB_WS4_MS=90243 STUB_WS4_RECORDED_AT=2026-08-11T15:15:56Z
rc=$?
if [[ $rc -eq 0 ]] && grep -q 'matrix-total-green=23/23' "$TMP/sealedgood/matrix/RESULT.txt" 2>/dev/null; then
    ok "sealed-shape control -> GREEN 23/23 exit 0"
else
    bad "sealed-shape control (rc=$rc)"; cat "$TMP/sealedgood.out" >&2 2>/dev/null || true
fi

# 7-8. run_id shape drift and non-integer runner_exit -> RED.
expect_red badrunid "ws4_run_id=smp1-run01 shape" STUB_WS4_RUN_ID=smp1-run01
expect_red badrexit "ws4_runner_exit=124x non-integer" STUB_WS4_RUNNER_EXIT=124x

# 9-12. wall_time_ns/ms negative or non-integer -> RED.
expect_red nsneg "ws4_wall_time_ns=-1 negative" STUB_WS4_NS=-1
expect_red nsdec "ws4_wall_time_ns decimal non-integer" STUB_WS4_NS=90243596346.5
expect_red msneg "ws4_wall_time_ms negative" STUB_WS4_MS=-90243
expect_red msdec "ws4_wall_time_ms decimal non-integer" STUB_WS4_MS=90243.5

# 13-18. accel/backend pair mismatch, every direction -> RED.
expect_red pair_kt "accel=kvm backend=WSL2-TCG mismatch" STUB_WS4_ACCEL=kvm STUB_WS4_ENV_BACKEND=WSL2-TCG
expect_red pair_tk "accel=tcg backend=WSL2-KVM mismatch" STUB_WS4_ACCEL=tcg STUB_WS4_ENV_BACKEND=WSL2-KVM
expect_red pair_ku "accel=kvm backend=UNKNOWN mismatch" STUB_WS4_ACCEL=kvm STUB_WS4_ENV_BACKEND=UNKNOWN
expect_red pair_tu "accel=tcg backend=UNKNOWN mismatch" STUB_WS4_ACCEL=tcg STUB_WS4_ENV_BACKEND=UNKNOWN
expect_red pair_uk "accel=UNKNOWN backend=WSL2-KVM mismatch" STUB_WS4_ACCEL=UNKNOWN STUB_WS4_ENV_BACKEND=WSL2-KVM
expect_red pair_ut "accel=UNKNOWN backend=WSL2-TCG mismatch" STUB_WS4_ACCEL=UNKNOWN STUB_WS4_ENV_BACKEND=WSL2-TCG

# 19-20. recorded_at malformed (shape, then out-of-range fields) -> RED.
expect_red recshape "ws4_recorded_at space separator malformed" STUB_WS4_RECORDED_AT="2026-08-11 15:15:56Z"
expect_red recrange "ws4_recorded_at out-of-range fields malformed" STUB_WS4_RECORDED_AT=2026-13-45T99:99:99Z

# 21-26. Missing ws4 key, one per key -> RED.
expect_red drop_runid "missing ws4_run_id" STUB_WS4_DROP=run_id
expect_red drop_rexit "missing ws4_runner_exit" STUB_WS4_DROP=runner_exit
expect_red drop_ns "missing ws4_wall_time_ns" STUB_WS4_DROP=wall_time_ns
expect_red drop_ms "missing ws4_wall_time_ms" STUB_WS4_DROP=wall_time_ms
expect_red drop_env "missing ws4_env_string" STUB_WS4_DROP=env_string
expect_red drop_rec "missing ws4_recorded_at" STUB_WS4_DROP=recorded_at

# 27-29. Non-canonical env backend prefix with pair-consistent accel ->
# RED. The former loose env_string alternation admitted any fragment
# match, and the pair check accepted any backend ending in -KVM/-TCG,
# so FOO-KVM (accel=kvm), FOO-TCG (accel=tcg) and the empty-prefix -KVM
# pair were silently green. Canonical domain is only WSL2-KVM,
# WSL2-TCG, LINUX-KVM, LINUX-TCG and bare UNKNOWN (phase2 emission).
expect_red env_foo_kvm "accel=kvm backend=FOO-KVM non-canonical" STUB_WS4_ACCEL=kvm STUB_WS4_ENV_BACKEND=FOO-KVM
expect_red env_foo_tcg "accel=tcg backend=FOO-TCG non-canonical" STUB_WS4_ACCEL=tcg STUB_WS4_ENV_BACKEND=FOO-TCG
expect_red env_empty_kvm "accel=kvm backend=-KVM empty prefix" STUB_WS4_ACCEL=kvm STUB_WS4_ENV_BACKEND=-KVM

echo
echo "s10 matrix self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
