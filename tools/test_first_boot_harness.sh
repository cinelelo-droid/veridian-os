#!/usr/bin/env bash
# Fixture tests for tools/first_boot_harness.sh (fake qemu/OVMF/runner).
#
# Pins: absent QEMU/OVMF -> STATUS=BLOCKED + exact install command +
# exit 77 (distinct from RED 1 / usage 2 / timeout 124); present +
# --check-only -> STATUS=READY exit 0; present run mode delegates the
# runbook profile to the runner and marks the path UNVERIFIED.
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

echo
echo "first-boot harness self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
