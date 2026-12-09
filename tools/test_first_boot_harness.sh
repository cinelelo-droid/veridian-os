#!/usr/bin/env bash
# Fixture tests for tools/first_boot_harness.sh (fake qemu/OVMF/runner).
#
# Pins: absent QEMU/OVMF -> STATUS=BLOCKED + exact install command +
# exit 77 (distinct from RED 1 / usage 2 / timeout 124); present +
# --check-only -> STATUS=READY exit 0; present run mode delegates the
# runbook profile to the runner and marks the path UNVERIFIED.
# Backend label is derived (tools/boot_backend.sh), never hardcoded:
# WSL2-KVM / LINUX-TCG fixture branches, UNKNOWN fail-closed, and
# phase2_boot_run.sh env_string provenance (sidecar wins, else detect).
# No real QEMU is invoked and no boot evidence is claimed.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="$ROOT/tools/first_boot_harness.sh"
TMP=$(mktemp -d /tmp/first-boot-harness-tests.XXXXXX)
trap 'rm -rf "$TMP"' EXIT
pass=0
fail=0

ok() {
    echo "OK  $1"
    pass=$((pass + 1))
}

bad() {
    echo "FAIL $1" >&2
    fail=$((fail + 1))
}

# Fake qemu: only --version is exercised by --check-only.
mkdir -p "$TMP/bin" "$TMP/ovmf"
cat >"$TMP/bin/qemu-system-x86_64" <<'EOF'
#!/usr/bin/env bash
echo "QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)"
EOF
chmod +x "$TMP/bin/qemu-system-x86_64"
# Fake runner: records argv, exits with a chosen status.
cat >"$TMP/stub-runner.sh" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$RUNNER_ARGS_FILE"
echo "STUB_RUNNER_RAN"
exit "${STUB_RUNNER_RC:-0}"
EOF
chmod +x "$TMP/stub-runner.sh"
# Fake OVMF pflash pair (content unused; detection is by readability).
touch "$TMP/ovmf/OVMF_CODE_4M.fd" "$TMP/ovmf/OVMF_VARS_4M.fd"
# Fake backend probes: readable+writable regular file stands in for
# /dev/kvm; cpuinfo carries the svm flag word.
touch "$TMP/fake-kvm"
printf 'flags\t\t: fpu vme svm hypervisor\n' >"$TMP/cpuinfo-svm"
printf 'flags\t\t: fpu vme hypervisor\n' >"$TMP/cpuinfo-nosvm"

run_harness() {
    env FIRST_BOOT_OVMF_DIRS="$TMP/no-such-ovmf" \
        FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
        RUNNER_ARGS_FILE="$TMP/runner-args.txt" \
        "$@" bash "$H" --check-only
}

# 1. Absent QEMU -> BLOCKED, exact install command, exit 77.
out=$(run_harness FIRST_BOOT_QEMU_BIN=/nonexistent/qemu-system-x86_64 2>&1)
rc=$?
if [[ $rc -eq 77 ]] && grep -q '^STATUS=BLOCKED$' <<<"$out" \
    && grep -qF 'sudo apt install qemu-system-x86 ovmf' <<<"$out" \
    && grep -q 'missing: qemu-system-x86_64' <<<"$out"; then
    ok "absent qemu -> BLOCKED exit 77 with install command"
else
    bad "absent qemu (rc=$rc)"; echo "$out" >&2
fi

# 2. Fake QEMU present but OVMF absent -> BLOCKED exit 77 naming OVMF.
out=$(run_harness FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" 2>&1)
rc=$?
if [[ $rc -eq 77 ]] && grep -q '^STATUS=BLOCKED$' <<<"$out" \
    && grep -qF 'sudo apt install qemu-system-x86 ovmf' <<<"$out" \
    && grep -q 'missing: OVMF firmware' <<<"$out"; then
    ok "qemu present, OVMF absent -> BLOCKED exit 77"
else
    bad "OVMF absent (rc=$rc)"; echo "$out" >&2
fi

# 3. Fake QEMU + fake OVMF pair + --check-only -> READY exit 0, UNVERIFIED note.
out=$(FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    bash "$H" --check-only 2>&1)
rc=$?
if [[ $rc -eq 0 ]] && grep -q '^STATUS=READY$' <<<"$out" \
    && grep -q "qemu_version=QEMU emulator version 8.2.2" <<<"$out" \
    && grep -q 'pflash code=' <<<"$out" \
    && grep -q 'UNVERIFIED' <<<"$out"; then
    ok "present + --check-only -> READY exit 0 with UNVERIFIED note"
else
    bad "check-only ready (rc=$rc)"; echo "$out" >&2
fi

# 4. Present run mode -> delegates runbook profile argv to runner.
rm -f "$TMP/runner-args.txt"
out=$(FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    RUNNER_ARGS_FILE="$TMP/runner-args.txt" \
    bash "$H" --run-id cell-run01 --out "$TMP/boot-out" 2>&1)
rc=$?
if [[ $rc -eq 0 ]] && grep -q 'STUB_RUNNER_RAN' <<<"$out" \
    && [[ "$(cat "$TMP/runner-args.txt" 2>/dev/null)" == $'run\n--smp\n1\n--run-id\ncell-run01\n--out\n'"$TMP/boot-out" ]]; then
    ok "present run mode delegates profile argv to runner"
else
    bad "runner delegation (rc=$rc)"; echo "$out" >&2
    cat "$TMP/runner-args.txt" >&2 2>/dev/null || true
fi

# 5. Run mode without --run-id/--out -> usage exit 2 (even when present).
out=$(FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    bash "$H" 2>&1)
rc=$?
if [[ $rc -eq 2 ]]; then
    ok "run mode without --run-id/--out -> exit 2"
else
    bad "run mode usage (rc=$rc)"; echo "$out" >&2
fi

# 6. READY + WSL2 kernel + usable fake KVM -> backend=WSL2-KVM (derived).
out=$(BOOT_BACKEND_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" \
    BOOT_BACKEND_KERNEL_RELEASE="6.18.33.2-microsoft-standard-WSL2" \
    FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    bash "$H" --check-only 2>&1)
rc=$?
if [[ $rc -eq 0 ]] && grep -q '^backend=WSL2-KVM$' <<<"$out" \
    && ! grep -q 'backend=LINUX' <<<"$out"; then
    ok "WSL2 kernel + fake KVM -> READY backend=WSL2-KVM"
else
    bad "WSL2-KVM branch (rc=$rc)"; echo "$out" >&2
fi

# 7. READY + bare-metal kernel + no KVM device -> backend=LINUX-TCG.
out=$(BOOT_BACKEND_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    BOOT_BACKEND_KVM_DEV="$TMP/no-such-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" \
    BOOT_BACKEND_KERNEL_RELEASE="6.8.0-31-generic" \
    FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    bash "$H" --check-only 2>&1)
rc=$?
if [[ $rc -eq 0 ]] && grep -q '^backend=LINUX-TCG$' <<<"$out"; then
    ok "bare-metal kernel + no KVM -> READY backend=LINUX-TCG"
else
    bad "LINUX-TCG branch (rc=$rc)"; echo "$out" >&2
fi

# 7b. Fake KVM present but CPU flag missing -> still TCG, not KVM.
out=$(BOOT_BACKEND_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-nosvm" \
    BOOT_BACKEND_KERNEL_RELEASE="6.8.0-31-generic" \
    FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    bash "$H" --check-only 2>&1)
rc=$?
if [[ $rc -eq 0 ]] && grep -q '^backend=LINUX-TCG$' <<<"$out"; then
    ok "KVM dev without svm/vmx flag -> backend=LINUX-TCG"
else
    bad "no-cpu-flag TCG branch (rc=$rc)"; echo "$out" >&2
fi

# 8. BLOCKED (absent QEMU) -> backend=UNKNOWN fail-closed.
out=$(run_harness FIRST_BOOT_QEMU_BIN=/nonexistent/qemu-system-x86_64 2>&1)
rc=$?
if [[ $rc -eq 77 ]] && grep -q '^backend=UNKNOWN$' <<<"$out"; then
    ok "absent qemu -> backend=UNKNOWN in BLOCKED output"
else
    bad "BLOCKED UNKNOWN (rc=$rc)"; echo "$out" >&2
fi

# 9. Direct detection unit pins: qemu absent / empty kernel -> UNKNOWN;
#    accel mirrors the same probes.
det=$(BOOT_BACKEND_QEMU_BIN=/nonexistent/qemu-system-x86_64 bash -c \
    'source "$1"; detect_boot_backend' _ "$ROOT/tools/boot_backend.sh" 2>&1)
det_empty_kernel=$(BOOT_BACKEND_KERNEL_RELEASE= bash -c \
    'source "$1"; detect_boot_backend "$2"' _ "$ROOT/tools/boot_backend.sh" "$TMP/bin/qemu-system-x86_64" 2>&1)
det_accel_kvm=$(BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" bash -c \
    'source "$1"; detect_boot_accel "$2"' _ "$ROOT/tools/boot_backend.sh" "$TMP/bin/qemu-system-x86_64" 2>&1)
det_accel_tcg=$(BOOT_BACKEND_KVM_DEV="$TMP/no-such-kvm" bash -c \
    'source "$1"; detect_boot_accel "$2"' _ "$ROOT/tools/boot_backend.sh" "$TMP/bin/qemu-system-x86_64" 2>&1)
if [[ "$det" == "UNKNOWN" && "$det_empty_kernel" == "UNKNOWN" \
    && "$det_accel_kvm" == "kvm" && "$det_accel_tcg" == "tcg" ]]; then
    ok "detect_boot_backend UNKNOWN fail-closed + detect_boot_accel kvm/tcg"
else
    bad "direct detection (absent=$det empty-kernel=$det_empty_kernel accel_kvm=$det_accel_kvm accel_tcg=$det_accel_tcg)"
fi

# 10/11. phase2_boot_run.sh finalize env_string provenance (fake qemu
# on PATH only answers --version; no boot is attempted).
p2_log_lines() {
    printf '%s\n' \
        '[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets' \
        '[R02BI3AF0] BSP-only before INIT' \
        '[R02BI1] topology frozen compatibility=BspOnly'
}
printf 'wall=1.00\n' >"$TMP/time.txt"
mkdir -p "$TMP/p2a/logs" "$TMP/p2b/logs"
p2_log_lines >"$TMP/p2a/logs/r02bi3ar2-smp1.log"
p2_log_lines >"$TMP/p2b/logs/r02bi3ar2-smp1.log"
printf 'iter1_exit_status=124\nbackend=LINUX-TCG\n' >"$TMP/p2a/logs/r02bi3ar2-smp1.cmd.txt"
printf 'iter1_exit_status=124\n' >"$TMP/p2b/logs/r02bi3ar2-smp1.cmd.txt"

# 10. Finished run's sidecar backend wins over live detection.
out=$(PATH="$TMP/bin:$PATH" \
    BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" \
    BOOT_BACKEND_KERNEL_RELEASE="6.18.33.2-microsoft-standard-WSL2" \
    bash "$ROOT/tools/phase2_boot_run.sh" finalize --smp 1 \
        --run-id t-run01 --out "$TMP/p2a" \
        --time-file "$TMP/time.txt" --runner-rc 124 2>&1)
rc=$?
if [[ $rc -eq 0 ]] \
    && grep -qE '^ws4_env_string=WS4-CANON-1\|qemu=[^|]+\|accel=tcg\|' "$TMP/p2a/logs/r02bi3ar2-smp1.cmd.txt" \
    && grep -qF '|backend=LINUX-TCG|' "$TMP/p2a/logs/r02bi3ar2-smp1.cmd.txt"; then
    ok "phase2 finalize: sidecar backend LINUX-TCG wins (accel=tcg)"
else
    bad "phase2 sidecar-wins (rc=$rc)"; echo "$out" >&2
    cat "$TMP/p2a/logs/r02bi3ar2-smp1.cmd.txt" >&2 2>/dev/null || true
fi

# 11. No sidecar backend -> live detection (bare-metal + fake KVM).
out=$(PATH="$TMP/bin:$PATH" \
    BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" \
    BOOT_BACKEND_KERNEL_RELEASE="6.8.0-31-generic" \
    bash "$ROOT/tools/phase2_boot_run.sh" finalize --smp 1 \
        --run-id t-run02 --out "$TMP/p2b" \
        --time-file "$TMP/time.txt" --runner-rc 124 2>&1)
rc=$?
if [[ $rc -eq 0 ]] \
    && grep -qE '^ws4_env_string=WS4-CANON-1\|qemu=[^|]+\|accel=kvm\|' "$TMP/p2b/logs/r02bi3ar2-smp1.cmd.txt" \
    && grep -qF '|backend=LINUX-KVM|' "$TMP/p2b/logs/r02bi3ar2-smp1.cmd.txt" \
    && ! grep -q 'WSL2-KVM' "$TMP/p2b/logs/r02bi3ar2-smp1.cmd.txt"; then
    ok "phase2 finalize: live detection LINUX-KVM (accel=kvm), no hardcode"
else
    bad "phase2 live-detect (rc=$rc)"; echo "$out" >&2
    cat "$TMP/p2b/logs/r02bi3ar2-smp1.cmd.txt" >&2 2>/dev/null || true
fi

echo
echo "first-boot harness self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
