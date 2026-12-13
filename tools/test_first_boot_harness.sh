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
# Section 25 pins the producer side of the WS4 sidecar contract: the
# append_sidecar block is extracted verbatim from phase2_boot_run.sh
# (same pattern as section 24) and evaluated under a stub env across
# the kvm, tcg, and UNKNOWN backend domains and all three wall-time
# branches; every emitted ws4 line must satisfy the s10_matrix.sh
# consumer regexes mirrored inline. The producer body belongs here
# with tests 10/11 because test_s10_matrix.sh stubs the producer
# away to test the consumer in isolation.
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
    && [[ "$(cat "$TMP/runner-args.txt" 2>/dev/null)" == $'run\n--smp\n1\n--accel\nauto\n--run-id\ncell-run01\n--out\n'"$TMP/boot-out" ]]; then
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
    && grep -qF "command=$TMP/stub-runner.sh run --smp 1 --accel auto --run-id cell-run01 --out $TMP/boot-out" <<<"$out" \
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
    && grep -qF "command=$TMP/stub-runner.sh run --smp 1 --accel auto --run-id cell-run01 --out $TMP/boot-out" <<<"$out" \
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

# 25. append_sidecar producer fixture: extract the function block
#     verbatim from phase2_boot_run.sh and evaluate it under a stub
#     env (temp run dir, chosen runner rc, stub detect_boot_backend,
#     PATH-stubbed date with a frozen recorded_at). Verified from the
#     body: there is no separate timestamp-writer helper; the
#     recorded_at line is written inline by append_sidecar through
#     date -u, so the date stub freezes exactly that call while
#     delegating the -d timestamp parses to the real date binary.
SIDECAR_SNIPPET="$TMP/append_sidecar_snippet.sh"
sed -n '/^append_sidecar() {/,/^}$/p' "$ROOT/tools/phase2_boot_run.sh" >"$SIDECAR_SNIPPET"
if grep -qF 'ws4_run_id=${run_id}' "$SIDECAR_SNIPPET" \
    && grep -qF 'ws4_runner_exit=${runner_rc}' "$SIDECAR_SNIPPET" \
    && grep -qF 'ws4_wall_time_ns=${wall_ns}' "$SIDECAR_SNIPPET" \
    && grep -qF 'ws4_wall_time_ms=${wall_ms}' "$SIDECAR_SNIPPET" \
    && grep -qF 'ws4_env_string=${env_string}' "$SIDECAR_SNIPPET" \
    && grep -qF 'ws4_recorded_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)' "$SIDECAR_SNIPPET" \
    && grep -qF 'detect_boot_backend' "$SIDECAR_SNIPPET" \
    && grep -qF 'backend_label="UNKNOWN"' "$SIDECAR_SNIPPET"; then
    ok "append_sidecar block extractable verbatim (six ws4 keys, recorded_at date writer, backend derivation)"
else
    bad "append_sidecar block extraction failed (block moved or reshaped)"
fi

SIDECAR_BIN="$TMP/sidecar25-bin"
mkdir -p "$SIDECAR_BIN"
REAL_DATE_BIN="$(command -v date)"
cat >"$SIDECAR_BIN/date" <<'EOF'
#!/usr/bin/env bash
if [[ "$*" == "-u +%Y-%m-%dT%H:%M:%SZ" ]]; then
    printf '%s\n' "2026-01-01T00:01:30Z"
    exit 0
fi
if [[ "$*" == "+%s%N" ]]; then
    printf '%s\n' "1767225690000000000"
    exit 0
fi
exec __REAL_DATE_BIN__ "$@"
EOF
sed -i "s|__REAL_DATE_BIN__|$REAL_DATE_BIN|" "$SIDECAR_BIN/date"
chmod +x "$SIDECAR_BIN/date"

sidecar_case() {
    # $1 name $2 smp $3 run_id $4 sidecar backend (- = absent line)
    # $5 detect_boot_backend stub return $6 wall mode
    # (timefile|startns|timestamps) $7 runner rc (- = empty)
    # $8 qemu_ver $9 host_kernel ${10} snippet path
    local name="$1" smp_c="$2" run_id_c="$3" be="$4" det="$5" wall="$6" \
        rc_c="$7" qemu_c="$8" host_c="$9" snippet_c="${10:-$SIDECAR_SNIPPET}"
    local dir_c="$TMP/sidecar25/$name"
    local sc_c="$dir_c/r02bi3ar2-smp${smp_c}.cmd.txt"
    mkdir -p "$dir_c"
    printf 'wall=1.50\n' >"$dir_c/time.txt"
    {
        echo 'timestamp_start=2026-01-01T00:00:00+00:00'
        [[ "$be" != "-" ]] && echo "backend=$be"
        echo 'iter1_exit_status=124'
        echo 'timestamp_end=2026-01-01T00:01:30+00:00'
    } >"$sc_c"
    (
        PATH="$SIDECAR_BIN:$PATH"
        export LC_ALL=C
        sidecar="$sc_c"; smp="$smp_c"; run_id="$run_id_c"
        qemu_ver="$qemu_c"; host_kernel="$host_c"
        time_file=""; runner_rc=""; unset start_ns
        case "$wall" in
            timefile) time_file="$dir_c/time.txt" ;;
            startns) start_ns="1767225688500000000" ;;
            timestamps) ;;
        esac
        [[ "$rc_c" != "-" ]] && runner_rc="$rc_c"
        detect_ret="$det"
        detect_boot_backend() { printf '%s\n' "$detect_ret"; }
        source "$snippet_c"
        append_sidecar
    )
    SIDECAR_CASE_FILE="$sc_c"
}

S10_RECORDED_RE='^ws4_recorded_at=[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]Z$'

check_sidecar_case() {
    # env_string mirror below is copied from tools/s10_matrix.sh run_tier
    # (canonical anchored five-label backend form).
    # $1 label $2 sidecar file $3 smp $4 want rc $5 want ns $6 want ms
    # $7 want accel $8 want backend $9 qemu ${10} host
    local label="$1" f="$2" S="$3" want_rc="$4" want_ns="$5" want_ms="$6" \
        want_accel="$7" want_backend="$8" qemu_c="$9" host_c="${10}"
    local env_accel="" env_backend="" want_cpu=""
    case "$want_accel" in kvm) want_cpu="host,migratable=off" ;; tcg) want_cpu="max" ;; *) want_cpu="UNKNOWN" ;; esac
    env_accel="$(grep -m1 '^ws4_env_string=' "$f" 2>/dev/null | tr '|' '\n' | sed -n 's/^accel=//p' | head -n 1)"
    env_backend="$(grep -m1 '^ws4_env_string=' "$f" 2>/dev/null | tr '|' '\n' | sed -n 's/^backend=//p' | head -n 1)"
    if grep -q "^ws4_run_id=smp$S-m$" "$f" \
        && grep -qE '^ws4_runner_exit=[0-9]+$' "$f" \
        && grep -qxF "ws4_runner_exit=$want_rc" "$f" \
        && grep -qE '^ws4_wall_time_ns=[0-9]+$' "$f" \
        && grep -qxF "ws4_wall_time_ns=$want_ns" "$f" \
        && grep -qE '^ws4_wall_time_ms=[0-9]+$' "$f" \
        && grep -qxF "ws4_wall_time_ms=$want_ms" "$f" \
        && grep -qE "$S10_RECORDED_RE" "$f" \
        && grep -qxF 'ws4_recorded_at=2026-01-01T00:01:30Z' "$f" \
        && grep -qE "^ws4_env_string=WS4-CANON-1[|]qemu=[^|]+[|]accel=(kvm|tcg|UNKNOWN)[|]cpu=(host,migratable=off|max|UNKNOWN)[|]machine=q35[|]mem=256M[|]smp=$S[|]features=r02b-i3ar2-linearizable[|]timeout=90s[|]ovmf=4M[|]backend=(WSL2-KVM|WSL2-TCG|LINUX-KVM|LINUX-TCG|UNKNOWN)[|]host=[^|]+$" "$f" \
        && grep -qxF "ws4_env_string=WS4-CANON-1|qemu=$qemu_c|accel=$want_accel|cpu=$want_cpu|machine=q35|mem=256M|smp=$S|features=r02b-i3ar2-linearizable|timeout=90s|ovmf=4M|backend=$want_backend|host=$host_c" "$f" \
        && { case "$env_accel/$env_backend" in kvm/*-KVM|tcg/*-TCG|UNKNOWN/UNKNOWN) true ;; *) false ;; esac; }; then
        ok "$label"
    else
        bad "$label"; cat "$f" >&2 2>/dev/null || true
    fi
}
sidecar_case kvm-time 2 smp2-m WSL2-KVM WSL2-KVM timefile 124 "10.2.1(Debian 1:10.2.1+ds-1ubuntu3.1)" "6.18.33.2-microsoft-standard-WSL2"
check_sidecar_case "append_sidecar: WSL2-KVM sidecar + timefile -> s10-green kvm pair, exact wall and frozen recorded_at" "$SIDECAR_CASE_FILE" 2 124 1500000000 1500 kvm WSL2-KVM "10.2.1(Debian 1:10.2.1+ds-1ubuntu3.1)" "6.18.33.2-microsoft-standard-WSL2"

sidecar_case tcg-time 4 smp4-m LINUX-TCG LINUX-TCG timefile 124 "8.2.2" "6.8.0-test"
check_sidecar_case "append_sidecar: LINUX-TCG sidecar + timefile -> s10-green tcg pair" "$SIDECAR_CASE_FILE" 4 124 1500000000 1500 tcg LINUX-TCG "8.2.2" "6.8.0-test"

sidecar_case unknown-time 1 smp1-m UNKNOWN UNKNOWN timefile 124 "8.2.2" "6.8.0-test"
check_sidecar_case "append_sidecar: UNKNOWN sidecar backend -> s10-green UNKNOWN pair" "$SIDECAR_CASE_FILE" 1 124 1500000000 1500 UNKNOWN UNKNOWN "8.2.2" "6.8.0-test"

sidecar_case detect-kvm 2 smp2-m - WSL2-KVM timefile 124 "8.2.2" "6.8.0-test"
check_sidecar_case "append_sidecar: absent sidecar backend falls back to detect (WSL2-KVM)" "$SIDECAR_CASE_FILE" 2 124 1500000000 1500 kvm WSL2-KVM "8.2.2" "6.8.0-test"

sidecar_case detect-unknown 2 smp2-m - UNKNOWN timefile 124 "8.2.2" "6.8.0-test"
check_sidecar_case "append_sidecar: absent backend + detect UNKNOWN fails closed to UNKNOWN pair" "$SIDECAR_CASE_FILE" 2 124 1500000000 1500 UNKNOWN UNKNOWN "8.2.2" "6.8.0-test"

sidecar_case garbage-collapse 2 smp2-m FOO FOO timefile 124 "8.2.2" "6.8.0-test"
check_sidecar_case "append_sidecar: suffixless garbage backend collapses fail-closed to UNKNOWN pair" "$SIDECAR_CASE_FILE" 2 124 1500000000 1500 UNKNOWN UNKNOWN "8.2.2" "6.8.0-test"

sidecar_case default-rc 2 smp2-m LINUX-KVM LINUX-KVM timefile - "8.2.2" "6.8.0-test"
check_sidecar_case "append_sidecar: empty runner rc defaults to 124" "$SIDECAR_CASE_FILE" 2 124 1500000000 1500 kvm LINUX-KVM "8.2.2" "6.8.0-test"

sidecar_case startns-wall 2 smp2-m LINUX-KVM LINUX-KVM startns 124 "8.2.2" "6.8.0-test"
check_sidecar_case "append_sidecar: start_ns wall branch -> exact 1500000000 ns and 1500 ms" "$SIDECAR_CASE_FILE" 2 124 1500000000 1500 kvm LINUX-KVM "8.2.2" "6.8.0-test"

sidecar_case timestamps-wall 4 smp4-m WSL2-TCG WSL2-TCG timestamps 124 "8.2.2" "6.8.0-test"
check_sidecar_case "append_sidecar: sidecar-timestamp wall branch -> exact 90000000000 ns and 90000 ms" "$SIDECAR_CASE_FILE" 4 124 90000000000 90000 tcg WSL2-TCG "8.2.2" "6.8.0-test"

sidecar_case fookvm 2 smp2-m FOO-KVM FOO-KVM timefile 124 "8.2.2" "6.8.0-test"
# Writer preserves FOO-KVM verbatim (suffix derivation only), but the
# canonical s10 mirror from tools/s10_matrix.sh rejects it: backend must
# be one of the five canonical labels at its field boundary.
if grep -qxF "ws4_env_string=WS4-CANON-1|qemu=8.2.2|accel=kvm|cpu=host,migratable=off|machine=q35|mem=256M|smp=2|features=r02b-i3ar2-linearizable|timeout=90s|ovmf=4M|backend=FOO-KVM|host=6.8.0-test" "$SIDECAR_CASE_FILE" \
    && ! grep -qE "^ws4_env_string=WS4-CANON-1[|]qemu=[^|]+[|]accel=(kvm|tcg|UNKNOWN)[|]cpu=(host,migratable=off|max|UNKNOWN)[|]machine=q35[|]mem=256M[|]smp=2[|]features=r02b-i3ar2-linearizable[|]timeout=90s[|]ovmf=4M[|]backend=(WSL2-KVM|WSL2-TCG|LINUX-KVM|LINUX-TCG|UNKNOWN)[|]host=[^|]+$" "$SIDECAR_CASE_FILE"; then
    ok "append_sidecar: non-canonical FOO-KVM preserved verbatim by writer but rejected RED by canonical s10 mirror"
else
    bad "append_sidecar: FOO-KVM writer preservation or canonical s10 mirror rejection missing"
    cat "$SIDECAR_CASE_FILE" >&2 2>/dev/null || true
fi

# Mutation sensitivity: a temp copy of the extracted writer with the
# recorded_at format broken must go RED against the s10 regex mirror.
# The temp copy and its run dir are deleted right after the check.
MUT_SNIPPET="$TMP/append_sidecar_mutant.sh"
sed 's|%Y-%m-%dT%H:%M:%SZ|%Y/%m/%dT%H:%M:%SZ|' "$SIDECAR_SNIPPET" >"$MUT_SNIPPET"
sidecar_case mutant-rec 2 smp2-m WSL2-KVM WSL2-KVM timefile 124 "8.2.2" "6.8.0-test" "$MUT_SNIPPET"
mut_file="$SIDECAR_CASE_FILE"
if grep -qF '%Y/%m/%d' "$MUT_SNIPPET" \
    && grep -q '^ws4_recorded_at=' "$mut_file" \
    && ! grep -qE "$S10_RECORDED_RE" "$mut_file"; then
    ok "append_sidecar mutation: broken recorded_at format caught RED by s10 regex mirror"
else
    bad "append_sidecar mutation not caught by s10 regex mirror"
    grep '^ws4_recorded_at=' "$mut_file" >&2 2>/dev/null || true
fi
rm -f "$MUT_SNIPPET"
rm -rf "$TMP/sidecar25/mutant-rec"

# Section 26: --accel plumbing (wave47 TCG first boot). Harness validates
# and forwards accel; base runner validates before any host probing.
out=$(bash "$H" --accel bogus --check-only 2>&1); rc=$?
if [[ $rc -eq 2 ]] && grep -q -- "--accel must be auto|kvm|tcg" <<<"$out"; then
    ok "harness --accel bogus -> usage exit 2"
else
    bad "harness --accel bogus not rejected (rc=$rc)"; echo "$out" >&2
fi
out=$(env FIRST_BOOT_QEMU_BIN="$TMP/bin/qemu-system-x86_64" FIRST_BOOT_OVMF_DIRS="$TMP/ovmf" \
    BOOT_BACKEND_KVM_DEV="$TMP/no-kvm" BOOT_BACKEND_CPUINFO="$TMP/cpuinfo-nosvm" \
    bash "$H" --dry-run --accel tcg --run-id cell-run01 --out "$TMP/out" 2>&1); rc=$?
if [[ $rc -eq 0 ]] && grep -q "profile=.*-accel tcg" <<<"$out" \
    && grep -q "command=.*--accel tcg --run-id cell-run01" <<<"$out"; then
    ok "harness --dry-run --accel tcg prints tcg profile and forwarded command"
else
    bad "harness --dry-run --accel tcg profile/command wrong (rc=$rc)"; echo "$out" >&2
fi
out=$(bash "$ROOT/tools/run-r02bi3ar2-kvm.sh" --accel bogus --run-root "$TMP/rr" 2>&1); rc=$?
if [[ $rc -ne 0 ]] && grep -q -- "--accel must be auto|kvm|tcg" <<<"$out"; then
    ok "base runner --accel bogus rejected before host probing"
else
    bad "base runner --accel bogus not rejected (rc=$rc)"; echo "$out" >&2
fi
out=$(bash "$ROOT/tools/run-r02bi3ar2-kvm.sh" --help 2>&1); rc=$?
if [[ $rc -eq 0 ]] && grep -q -- "--accel auto|kvm|tcg" <<<"$out"; then
    ok "base runner --help documents --accel auto|kvm|tcg"
else
    bad "base runner --help missing --accel (rc=$rc)"; echo "$out" >&2
fi

echo
echo "first-boot harness self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
