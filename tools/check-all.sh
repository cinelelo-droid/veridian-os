#!/usr/bin/env bash
# check-all.sh -- the one documented gate-matrix entry point for the
# solo-integration lineage (Lane 9, wave47). Runs, in sequence, every
# lightweight host gate that does not need a guest boot:
#
#   fixtures-first-boot   tools/test_first_boot_harness.sh  (fake QEMU/OVMF)
#   fixtures-s10          tools/test_s10_matrix.sh          (sidecar stubs)
#   fixtures-phase4-esp   tools/test_run_phase4_esp.sh      (ESP archives)
#   fixtures-serial       tools/test_serial_log_markers.py  (parser fixtures)
#   fixtures-anchored-evidence
#                         tools/test-verify-anchored-markers.sh
#                         (forged echo-line evidence refused, anchored
#                         markers pass, across verify-*/matrix/validate_*)
#   abi-freeze            tools/check-abi-freeze.sh
#   cspace-slots          tools/check-cspace-slots.sh
#   inv-sym-parity        tools/check-inv-sym-parity.sh
#   image-pin             tools/build-image.sh --check-pin (D1 double-build
#                         + tools/image-sha256.pin; python3 only, no cargo)
#
# The ESP pin (tools/build-esp.sh --check-pin) is deliberately NOT a gate
# here: it needs cargo-built payloads staged, which is heavy and
# path/toolchain-bound (see docs/validation/reproducible-esp-lane9w10.md).
# Run it manually when payloads are staged.
#
# This is deliberately NOT the alpha/integration check-all.sh: that one is
# a cargo-heavy host-suite matrix for a different lineage. The cargo host
# suites (r01a, vfs-core, shared) stay separate commands; this matrix is
# the fast pre-integration sweep. Passing it is TESTED evidence only --
# nothing here boots a guest.
#
# USAGE
#   tools/check-all.sh [--only GATE]... [--with-self-test] [--list]
#                      [--gate-dir DIR]
#
#   --only GATE       run only GATE (repeatable; see --list for names)
#   --with-self-test  also run inv-sym-parity --self-test as its own gate
#   --list            print gate names and exit 0
#   --gate-dir DIR    directory holding the gate scripts (default: tools/
#                     next to this script; exists so the matrix logic can
#                     be exercised against stub gates)
#
# EXIT (aggregate; per-gate results are always all reported)
#   0  every selected gate passed
#   1  at least one gate FAILED (exit 1 or any other unexpected code)
#   2  no gate failed, but at least one gate is INCOMPLETE: it exited 2
#      (unusable input). For inv-sym-parity that includes the labelled
#      MISSING-NEGATIVE-CONTROL state -- declared negative-control tables
#      absent from this tree (see conformance/parity/pairs-negative.txt).
#      INCOMPLETE is reported as its own summary state, never folded
#      into PASS, and never masks a FAIL: FAIL outranks INCOMPLETE.
#   2  also: usage error (unknown flag/gate, missing gate script)
#
# Logs: target/gate-check-all/<gate>.log under the repo root; the tail of
# a non-passing gate's log is printed inline.
set -u

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
gate_dir="$project_root/tools"
log_dir="$project_root/target/gate-check-all"
with_self_test=0
only=()

die() { printf '[ERROR] %s\n' "$*" >&2; exit 2; }

# Gate table: name|script|interpreter|extra args...
gate_table=(
    "fixtures-first-boot|test_first_boot_harness.sh|bash|"
    "fixtures-s10|test_s10_matrix.sh|bash|"
    "fixtures-phase4-esp|test_run_phase4_esp.sh|bash|"
    "fixtures-serial|test_serial_log_markers.py|python3|"
    "fixtures-anchored-evidence|test-verify-anchored-markers.sh|bash|"
    "abi-freeze|check-abi-freeze.sh|bash|"
    "cspace-slots|check-cspace-slots.sh|bash|"
    "inv-sym-parity|check-inv-sym-parity.sh|bash|"
    "image-pin|build-image.sh|bash|--check-pin"
)

while [[ $# -gt 0 ]]; do
    case "$1" in
        --only) [[ $# -ge 2 ]] || die "--only needs a gate name"; only+=("$2"); shift 2 ;;
        --with-self-test) with_self_test=1; shift ;;
        --gate-dir) [[ $# -ge 2 ]] || die "--gate-dir needs a directory"; gate_dir="$2"; shift 2 ;;
        --list)
            for row in "${gate_table[@]}"; do printf '%s\n' "${row%%|*}"; done
            printf '%s\n' "inv-sym-parity-self-test (only with --with-self-test)"
            exit 0 ;;
        -h|--help) sed -n '2,54p' "$0"; exit 0 ;;
        *) die "unknown argument: $1 (see --help)" ;;
    esac
done

if [[ "$with_self_test" -eq 1 ]]; then
    gate_table+=("inv-sym-parity-self-test|check-inv-sym-parity.sh|bash|--self-test")
fi

# Validate --only names up front so a typo fails before anything runs.
known() {
    local row
    for row in "${gate_table[@]}"; do
        [[ "${row%%|*}" == "$1" ]] && return 0
    done
    return 1
}
for name in "${only[@]+"${only[@]}"}"; do
    known "$name" || die "unknown gate: $name (see --list)"
done

selected() {
    [[ "${#only[@]}" -eq 0 ]] && return 0
    local name
    for name in "${only[@]}"; do
        [[ "$name" == "$1" ]] && return 0
    done
    return 1
}

mkdir -p "$log_dir" || die "cannot create $log_dir"

summary=()
n_pass=0 n_fail=0 n_incomplete=0

for row in "${gate_table[@]}"; do
    IFS='|' read -r name script interp extra <<<"$row"
    selected "$name" || continue
    path="$gate_dir/$script"
    [[ -f "$path" ]] || die "gate script missing: $path"
    log="$log_dir/$name.log"
    printf '[GATE] %s\n' "$name"
    # shellcheck disable=SC2086 # $extra is a fixed table field, not user input
    ( cd "$project_root" && "$interp" "$path" $extra ) >"$log" 2>&1
    rc=$?
    case "$rc" in
        0)
            summary+=("PASS       $name")
            n_pass=$((n_pass + 1)) ;;
        2)
            summary+=("INCOMPLETE $name (exit 2, unusable input -- see log)")
            n_incomplete=$((n_incomplete + 1))
            printf -- '--- tail of %s ---\n' "$log"
            tail -n 15 "$log" ;;
        *)
            summary+=("FAIL       $name (exit $rc)")
            n_fail=$((n_fail + 1))
            printf -- '--- tail of %s ---\n' "$log"
            tail -n 15 "$log" ;;
    esac
done

printf '\n[GATE] summary (%d passed, %d failed, %d incomplete)\n' \
    "$n_pass" "$n_fail" "$n_incomplete"
for line in "${summary[@]}"; do printf '  %s\n' "$line"; done
printf '[GATE] logs: %s\n' "$log_dir"

if [[ "$n_fail" -gt 0 ]]; then
    exit 1
elif [[ "$n_incomplete" -gt 0 ]]; then
    printf '[GATE] INCOMPLETE is not PASS: resolve the exit-2 gate(s) above.\n'
    exit 2
fi
exit 0
