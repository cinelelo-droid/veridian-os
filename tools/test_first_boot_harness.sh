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
# --dry-run resolves backend/accel/command/profile and exits 0 without
# executing qemu or the runner, in present-fake and absent-real modes.
# run-iommu-kvm.sh's sidecar backend is pinned to the same derivation.
# Run-mode delegation ends in exec of the runner, so runner exit codes
# propagate verbatim (no translation or collapse); a missing configured
# runner instead hits the pre-exec guard exit 2.
# Section 24 pins the boot_backend.sh derivation grid directly: the
# function block is extracted verbatim (same pattern as the phase4
# section-7 fixture) and evaluated across kernel-release shapes,
# accel probe outcomes, qemu presence, and decoy WSL env vars.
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
printf 'flags\t\t: fpu vme vmx hypervisor\n' >"$TMP/cpuinfo-vmx"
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

# 12. --dry-run present-fake: resolves backend/accel/command/profile,
#     exit 0, qemu --version and runner NOT executed.
rm -f "$TMP/runner-args.txt"
out=$(BOOT_BACKEND_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" \
    BOOT_BACKEND_KERNEL_RELEASE="6.18.33.2-microsoft-standard-WSL2" \
    FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    RUNNER_ARGS_FILE="$TMP/runner-args.txt" \
    bash "$H" --dry-run --run-id cell-run01 --out "$TMP/boot-out" 2>&1)
rc=$?
if [[ $rc -eq 0 ]] && grep -q '^STATUS=DRY-RUN$' <<<"$out" \
    && grep -q '^backend=WSL2-KVM$' <<<"$out" \
    && grep -q '^accel=kvm$' <<<"$out" \
    && grep -q '^profile=tools/phase2_boot_run.sh run --smp 1' <<<"$out" \
    && grep -qF "command=$TMP/stub-runner.sh run --smp 1 --run-id cell-run01 --out $TMP/boot-out" <<<"$out" \
    && ! grep -q '^qemu_version=' <<<"$out" \
    && [[ ! -e "$TMP/runner-args.txt" ]]; then
    ok "dry-run present-fake -> backend/accel/command/profile exit 0, nothing executed"
else
    bad "dry-run present (rc=$rc)"; echo "$out" >&2
    cat "$TMP/runner-args.txt" >&2 2>/dev/null || true
fi

# 13. --dry-run absent-real: backend/accel=UNKNOWN fail-closed, command
#     + profile + install printed, exit 0 (not BLOCKED 77), runner not run.
rm -f "$TMP/runner-args.txt"
out=$(FIRST_BOOT_QEMU_BIN=/nonexistent/qemu-system-x86_64 \
    FIRST_BOOT_OVMF_DIRS="$TMP/no-such-ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    RUNNER_ARGS_FILE="$TMP/runner-args.txt" \
    bash "$H" --dry-run --run-id cell-run01 --out "$TMP/boot-out" 2>&1)
rc=$?
if [[ $rc -eq 0 ]] && grep -q '^STATUS=DRY-RUN$' <<<"$out" \
    && grep -q '^backend=UNKNOWN$' <<<"$out" \
    && grep -q '^accel=UNKNOWN$' <<<"$out" \
    && grep -q '^qemu=UNKNOWN$' <<<"$out" \
    && grep -q '^ovmf=UNKNOWN$' <<<"$out" \
    && grep -q 'missing: qemu-system-x86_64' <<<"$out" \
    && grep -qF 'sudo apt install qemu-system-x86 ovmf' <<<"$out" \
    && grep -qF "command=$TMP/stub-runner.sh run --smp 1 --run-id cell-run01 --out $TMP/boot-out" <<<"$out" \
    && [[ ! -e "$TMP/runner-args.txt" ]]; then
    ok "dry-run absent-real -> UNKNOWN fail-closed, command/profile, exit 0"
else
    bad "dry-run absent (rc=$rc)"; echo "$out" >&2
    cat "$TMP/runner-args.txt" >&2 2>/dev/null || true
fi

# 14. --dry-run without --run-id/--out: placeholders, still exit 0.
out=$(FIRST_BOOT_QEMU_BIN=/nonexistent/qemu-system-x86_64 \
    FIRST_BOOT_OVMF_DIRS="$TMP/no-such-ovmf" \
    FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
    bash "$H" --dry-run 2>&1)
rc=$?
if [[ $rc -eq 0 ]] && grep -qF -- '--run-id <cell>-<runNN> --out <DIR>' <<<"$out"; then
    ok "dry-run without --run-id/--out -> placeholders exit 0"
else
    bad "dry-run placeholders (rc=$rc)"; echo "$out" >&2
fi

# 15. run-iommu-kvm.sh derives its sidecar backend via boot_backend.sh
#     (no hardcoded WSL2-KVM label); the helper branches themselves are
#     pinned functionally by tests 6-9 above.
if grep -qF 'source "$project_root/tools/boot_backend.sh"' "$ROOT/tools/run-iommu-kvm.sh" \
    && grep -qF 'backend_label="$(detect_boot_backend)"' "$ROOT/tools/run-iommu-kvm.sh" \
    && grep -qF 'echo "backend=$backend_label"' "$ROOT/tools/run-iommu-kvm.sh" \
    && ! grep -qF 'echo "backend=WSL2-KVM"' "$ROOT/tools/run-iommu-kvm.sh"; then
    ok "run-iommu-kvm.sh backend derived via detect_boot_backend, no hardcode"
else
    bad "run-iommu backend derivation pin"
fi

# 16-22. Run-mode exit-code propagation: the harness ends with exec of
#     the runner, so the runner status reaches the caller verbatim with
#     no translation or collapse. Runner 77 stays 77 (set apart from the
#     harness BLOCKED 77 by the READY line plus runner output), runner
#     timeout 124 stays 124, and runner 126/127 stay distinct.
for want_rc in 0 1 77 124 126 127 2; do
    rm -f "$TMP/runner-args.txt"
    out=$(FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
        FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
        FIRST_BOOT_RUNNER="$TMP/stub-runner.sh" \
        STUB_RUNNER_RC="$want_rc" \
        RUNNER_ARGS_FILE="$TMP/runner-args.txt" \
        bash "$H" --run-id cell-run01 --out "$TMP/boot-out" 2>&1)
    rc=$?
    if [[ $rc -eq $want_rc ]] && grep -q '^STATUS=READY$' <<<"$out" \
        && grep -q 'STUB_RUNNER_RAN' <<<"$out"; then
        ok "runner rc $want_rc -> harness rc $want_rc via exec (no collapse)"
    else
        bad "runner rc propagation want=$want_rc got=$rc"; echo "$out" >&2
    fi
done

# 23. Configured runner missing -> pre-exec guard exit 2, runner never
#     runs (not 126/127 from a failed exec attempt).
out=$(FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" \
    FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    FIRST_BOOT_RUNNER="$TMP/no-such-runner.sh" \
    RUNNER_ARGS_FILE="$TMP/runner-args.txt" \
    bash "$H" --run-id cell-run01 --out "$TMP/boot-out" 2>&1)
rc=$?
if [[ $rc -eq 2 ]] && grep -qF 'runner not executable' <<<"$out" \
    && ! grep -q 'STUB_RUNNER_RAN' <<<"$out"; then
    ok "missing configured runner -> harness guard exit 2 (no exec)"
else
    bad "missing runner guard (rc=$rc)"; echo "$out" >&2
fi

# 24. boot_backend.sh derivation grid: extract the function block
#     verbatim (same extraction pattern as the phase4 section-7
#     fixture) and evaluate detect_boot_backend per combo. Verified
#     signature from the body: detect_boot_backend [qemu-bin] only;
#     accel is derived from the kvm/cpuinfo probes, never passed in.
#     Every emitted label stays in the sealed sidecar domain the
#     consumers accept (ENV-KVM / ENV-TCG for ENV in WSL2|LINUX, or
#     bare UNKNOWN): phase2_boot_run.sh maps *-KVM to accel kvm and
#     *-TCG to accel tcg, anything else collapses to UNKNOWN.
BACKEND_SNIPPET="$TMP/boot_backend_snippet.sh"
sed -n '/^_boot_backend_qemu_present()/,/^}$/p; /^_boot_backend_accel()/,/^}$/p; /^detect_boot_accel()/,/^}$/p; /^detect_boot_backend()/,/^}$/p' \
    "$ROOT/tools/boot_backend.sh" >"$BACKEND_SNIPPET"
if grep -qF '*WSL2*|*microsoft-standard*' "$BACKEND_SNIPPET" \
    && grep -qF 'BOOT_BACKEND_KERNEL_RELEASE-$(uname -r' "$BACKEND_SNIPPET" \
    && grep -qF 'svm|vmx' "$BACKEND_SNIPPET" \
    && grep -qF 'UNKNOWN' "$BACKEND_SNIPPET" \
    && grep -qF 'detect_boot_backend()' "$BACKEND_SNIPPET"; then
    ok "boot_backend.sh derivation block extractable verbatim"
else
    bad "boot_backend.sh derivation block extraction failed (block moved or reshaped)"
fi

derive_backend() {
    # $1 release mode (set|empty|unset), $2 release value,
    # $3 probes (kvm|kvm-vmx|tcg|tcg-nosvm), $4 stub uname -r value,
    # $5 decoys (set|unset), $6 qemu mode (arg-present|arg-empty|
    # env-present|arg-wins|arg-absent)
    local mode="$1" release="$2" probes="$3" stub_rel="$4" decoys="$5" qemu_mode="$6"
    (
        unset BOOT_BACKEND_QEMU_BIN
        case "$probes" in
            kvm) BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm"; BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" ;;
            kvm-vmx) BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm"; BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-vmx" ;;
            tcg) BOOT_BACKEND_KVM_DEV="$TMP/no-such-kvm"; BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" ;;
            tcg-nosvm) BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm"; BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-nosvm" ;;
        esac
        STUB_REL="$stub_rel"
        uname() { printf '%s\n' "$STUB_REL"; }
        case "$mode" in
            set) BOOT_BACKEND_KERNEL_RELEASE="$release" ;;
            empty) BOOT_BACKEND_KERNEL_RELEASE="" ;;
            unset) unset BOOT_BACKEND_KERNEL_RELEASE ;;
        esac
        case "$decoys" in
            set) WSL_DISTRO_NAME="Ubuntu"; WSL_INTEROP="/run/WSL/1_interop" ;;
            unset) unset WSL_DISTRO_NAME WSL_INTEROP ;;
        esac
        # shellcheck source=/dev/null
        source "$BACKEND_SNIPPET"
        case "$qemu_mode" in
            arg-present) detect_boot_backend "$TMP/bin/qemu-system-x86_64" ;;
            arg-empty) BOOT_BACKEND_QEMU_BIN="$TMP/bin/qemu-system-x86_64"; detect_boot_backend "" ;;
            env-present) BOOT_BACKEND_QEMU_BIN="$TMP/bin/qemu-system-x86_64"; detect_boot_backend ;;
            arg-wins) BOOT_BACKEND_QEMU_BIN="/nonexistent/qemu-system-x86_64"; detect_boot_backend "$TMP/bin/qemu-system-x86_64" ;;
            arg-absent) detect_boot_backend "/nonexistent/qemu-system-x86_64" ;;
        esac
    )
}

check_backend() {
    # $1 label, $2 expected backend, rest passed to derive_backend
    local label="$1" want="$2"; shift 2
    local got
    got=$(derive_backend "$@")
    if [[ "$got" == "$want" ]]; then
        ok "$label (backend=$got)"
    else
        bad "$label (got=$got want=$want)"
    fi
}

check_backend "backend fn: canonical microsoft-standard-WSL2 + kvm probes" "WSL2-KVM" set "6.18.33.2-microsoft-standard-WSL2" kvm "" unset arg-present
check_backend "backend fn: canonical microsoft-standard-WSL2 + tcg probes" "WSL2-TCG" set "6.18.33.2-microsoft-standard-WSL2" tcg "" unset arg-present
check_backend "backend fn: microsoft-standard without WSL2 token + kvm probes" "WSL2-KVM" set "6.8.0-microsoft-standard" kvm "" unset arg-present
check_backend "backend fn: microsoft-standard without WSL2 token + tcg probes" "WSL2-TCG" set "6.8.0-microsoft-standard" tcg "" unset arg-present
check_backend "backend fn: WSL2 token without microsoft-standard + kvm probes" "WSL2-KVM" set "6.8.0-customWSL2build" kvm "" unset arg-present
check_backend "backend fn: WSL2 token without microsoft-standard + tcg probes" "WSL2-TCG" set "6.8.0-customWSL2build" tcg "" unset arg-present
check_backend "backend fn: generic kernel + kvm probes (svm)" "LINUX-KVM" set "6.8.0-31-generic" kvm "" unset arg-present
check_backend "backend fn: generic kernel + kvm probes (vmx)" "LINUX-KVM" set "6.8.0-31-generic" kvm-vmx "" unset arg-present
check_backend "backend fn: generic kernel + tcg probes (no kvm dev)" "LINUX-TCG" set "6.8.0-31-generic" tcg "" unset arg-present
check_backend "backend fn: generic kernel + kvm dev without cpu flag stays tcg" "LINUX-TCG" set "6.8.0-31-generic" tcg-nosvm "" unset arg-present
check_backend "backend fn: WSL2 kernel + kvm dev without cpu flag stays WSL2-TCG" "WSL2-TCG" set "6.18.33.2-microsoft-standard-WSL2" tcg-nosvm "" unset arg-present
check_backend "backend fn: set-but-empty release + kvm probes fails closed" "UNKNOWN" empty "" kvm "" unset arg-present
check_backend "backend fn: set-but-empty release ignores uname stub (WSL2)" "UNKNOWN" empty "" kvm "6.18.33.2-microsoft-standard-WSL2" unset arg-present
check_backend "backend fn: unset override reads uname stub (generic) + kvm" "LINUX-KVM" unset "" kvm "6.8.0-31-generic" unset arg-present
check_backend "backend fn: unset override reads uname stub (WSL2) + tcg" "WSL2-TCG" unset "" tcg "6.18.33.2-microsoft-standard-WSL2" unset arg-present
check_backend "backend fn: unset override, empty uname stub fails closed" "UNKNOWN" unset "" kvm "" unset arg-present
check_backend "backend fn: qemu absent arg overrides WSL2 + kvm probes" "UNKNOWN" set "6.18.33.2-microsoft-standard-WSL2" kvm "" unset arg-absent
check_backend "backend fn: qemu absent arg overrides generic + tcg probes" "UNKNOWN" set "6.8.0-31-generic" tcg "" unset arg-absent
check_backend "backend fn: decoy WSL env set + generic kernel stays LINUX" "LINUX-KVM" set "6.8.0-31-generic" kvm "" set arg-present
check_backend "backend fn: decoy WSL env set + empty release still UNKNOWN" "UNKNOWN" empty "" kvm "" set arg-present
check_backend "backend fn: lowercase wsl2 only + kvm probes stays LINUX (case-sensitive glob)" "LINUX-KVM" set "6.8.0-wsl2" kvm "" unset arg-present
check_backend "backend fn: explicit qemu arg wins over absent env bin" "WSL2-KVM" set "6.18.33.2-microsoft-standard-WSL2" kvm "" unset arg-wins
check_backend "backend fn: no arg falls back to BOOT_BACKEND_QEMU_BIN" "LINUX-TCG" set "6.8.0-31-generic" tcg "" unset env-present
check_backend "backend fn: empty qemu arg falls back to BOOT_BACKEND_QEMU_BIN" "LINUX-TCG" set "6.8.0-31-generic" tcg "" unset arg-empty

accel_unknown=$(BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-svm" bash -c \
    'source "$1"; detect_boot_accel "$2"' _ "$BACKEND_SNIPPET" "/nonexistent/qemu-system-x86_64" 2>&1)
accel_vmx=$(BOOT_BACKEND_KVM_DEV="$TMP/fake-kvm" \
    BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-vmx" bash -c \
    'source "$1"; detect_boot_accel "$2"' _ "$BACKEND_SNIPPET" "$TMP/bin/qemu-system-x86_64" 2>&1)
if [[ "$accel_unknown" == "UNKNOWN" && "$accel_vmx" == "kvm" ]]; then
    ok "detect_boot_accel: absent qemu -> UNKNOWN, vmx flag -> kvm"
else
    bad "detect_boot_accel grid (absent=$accel_unknown vmx=$accel_vmx)"
fi

echo
echo "first-boot harness self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
