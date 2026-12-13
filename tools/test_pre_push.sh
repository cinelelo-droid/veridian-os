#!/usr/bin/env bash
# test_pre_push.sh -- stub-gate fixtures for tools/pre-push.sh tier
# logic (Lane 9, wave48 prep): all-green quick/default/full, tier FAIL
# fail-fast (incl. tier3 SKIPPED), --keep-going, INCOMPLETE never PASS
# (incl. tier3 exit 2 / missing stub), tier2 selection (--only
# tier2/gate, bootloader --full-only, ELF record in summary), tier3
# selection (--only tier3/r01a, test-result record in summary),
# --only validation, --list. No cargo/real gates.
set -u

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
pre_push="$here/pre-push.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
gates="$tmp/gates"; logs="$tmp/logs"; ran="$tmp/ran"
mkdir -p "$gates" "$logs"

pass=0 fail=0
check() { # description expected_rc actual_rc
    if [[ "$2" -eq "$3" ]]; then
        printf 'ok: %s\n' "$1"; pass=$((pass + 1))
    else
        printf 'FAIL: %s (want rc=%d got rc=%d)\n' "$1" "$2" "$3"; fail=$((fail + 1))
    fi
}
check_grep() { # description pattern file
    if grep -q -- "$2" "$3"; then
        printf 'ok: %s\n' "$1"; pass=$((pass + 1))
    else
        printf 'FAIL: %s (pattern %q not in %s)\n' "$1" "$2" "$3"; fail=$((fail + 1))
    fi
}
stub() { # name exit_code
    printf '#!/usr/bin/env bash\necho %s >> %q\nexit %d\n' "$1" "$ran" "$2" > "$gates/$1"
}
all_green() {
    stub check-all.sh 0; stub tier1-shared.sh 0; stub tier1-vfs-proto.sh 0
    stub tier2-init.sh 0; stub tier2-kernel-hypervisor.sh 0
    stub tier2-llm_agent.sh 0; stub tier2-libveridian.sh 0
    stub tier2-bootloader.sh 0
    printf '#!/usr/bin/env bash\necho tier2-kernel.sh >> %q\necho "ELF kernel 123 bytes sha256=abc"\nexit 0\n' \
        "$ran" > "$gates/tier2-kernel.sh"
    printf '#!/usr/bin/env bash\necho tier3-r01a.sh >> %q\necho "test result: ok. 7 passed; 0 failed; 0 ignored"\nexit 0\n' \
        "$ran" > "$gates/tier3-r01a.sh"
}
run() { bash "$pre_push" --gate-dir "$gates" --log-dir "$logs" "$@" >"$tmp/out" 2>&1; echo $?; }

# --list names every tier/gate
bash "$pre_push" --list >"$tmp/out" 2>&1; rc=$?
check "--list rc=0" 0 "$rc"
check_grep "--list shows tier1 vfs-proto" "tier1 vfs-proto" "$tmp/out"
check_grep "--list shows tier2 kernel-hypervisor" "tier2 kernel-hypervisor" "$tmp/out"
check_grep "--list shows bootloader full-only" "tier2 bootloader (--full only)" "$tmp/out"
check_grep "--list shows tier3 r01a" "tier3 r01a" "$tmp/out"

# unknown --only validated before anything runs
all_green; : > "$ran"
rc="$(run --quick --only bogus)"
check "unknown --only rc=2" 2 "$rc"
check "unknown --only ran nothing" 0 "$(wc -l < "$ran")"

# all-green --quick: rc=0, QUICK label, all three gates ran
all_green; : > "$ran"
rc="$(run --quick)"
check "all-green --quick rc=0" 0 "$rc"
check_grep "QUICK label printed" "QUICK: tiers 2-3 not run" "$tmp/out"
check "all-green ran 3 gates" 3 "$(wc -l < "$ran")"
check_grep "summary 3 passed" "summary (3 passed, 0 failed, 0 incomplete)" "$tmp/out"

# default run: tiers 0-3 green, no bootloader, rc=0 full pass
all_green; : > "$ran"
rc="$(run)"
check "default all-green rc=0" 0 "$rc"
check "default ran 9 gates (no bootloader)" 9 "$(wc -l < "$ran")"
check_grep "summary 9 passed" "summary (9 passed, 0 failed, 0 incomplete)" "$tmp/out"
check_grep "ELF record in summary" "ELF kernel 123 bytes sha256=abc" "$tmp/out"
check_grep "r01a test result in summary" "test result: ok. 7 passed" "$tmp/out"

# --full adds bootloader: 10 gates, rc=0
: > "$ran"
rc="$(run --full)"
check "--full all-green rc=0" 0 "$rc"
check "--full ran 10 gates" 10 "$(wc -l < "$ran")"
check_grep "FULL label printed" "FULL: tier2 includes bootloader" "$tmp/out"

# --only tier3 / --only r01a: one gate, PARTIAL, rc=0 for stated scope
: > "$ran"
rc="$(run --only tier3)"
check "--only tier3 rc=0" 0 "$rc"
check "--only tier3 ran 1 gate" 1 "$(wc -l < "$ran")"
check_grep "PARTIAL label for tier3" "PARTIAL: --only tier3" "$tmp/out"
: > "$ran"
rc="$(run --only r01a)"
check "--only r01a rc=0" 0 "$rc"
check "--only r01a ran 1 gate" 1 "$(wc -l < "$ran")"

# tier3 FAIL: rc=1
all_green; stub tier3-r01a.sh 1; : > "$ran"
rc="$(run --only tier3)"
check "tier3 FAIL rc=1" 1 "$rc"

# tier3 INCOMPLETE (exit 2): rc=2, never PASS
stub tier3-r01a.sh 2
rc="$(run --only tier3)"
check "tier3 INCOMPLETE rc=2" 2 "$rc"
check_grep "tier3 INCOMPLETE line" "INCOMPLETE tier3 r01a" "$tmp/out"
check_grep "INCOMPLETE is not PASS" "INCOMPLETE is not PASS" "$tmp/out"

# missing tier3 stub: INCOMPLETE rc=2, not PASS
rm -f "$gates/tier3-r01a.sh"
rc="$(run --only tier3)"
check "missing tier3 stub rc=2" 2 "$rc"

# tier0 FAIL on default run: tier3 SKIPPED by fail-fast
all_green; stub check-all.sh 1; : > "$ran"
rc="$(run)"
check "default tier0 FAIL rc=1" 1 "$rc"
check "default fail-fast ran only tier0" 1 "$(wc -l < "$ran")"
check_grep "tier3 SKIPPED line" "SKIPPED    tier3 r01a" "$tmp/out"

# --quick --full conflict is usage error, runs nothing
: > "$ran"
rc="$(run --quick --full)"
check "--quick --full rc=2" 2 "$rc"
check "--quick --full ran nothing" 0 "$(wc -l < "$ran")"

# --only tier2: 5 builds, no bootloader, rc=0 for stated scope
all_green; : > "$ran"
rc="$(run --only tier2)"
check "--only tier2 rc=0" 0 "$rc"
check "--only tier2 ran 5 gates" 5 "$(wc -l < "$ran")"
check_grep "PARTIAL label for --only" "PARTIAL: --only tier2" "$tmp/out"

# --only bootloader explicit runs it without --full
: > "$ran"
rc="$(run --only bootloader)"
check "--only bootloader rc=0" 0 "$rc"
check "--only bootloader ran 1 gate" 1 "$(wc -l < "$ran")"

# tier2 FAIL fail-fast: later tier2 gates SKIPPED, rc=1
all_green; stub tier2-kernel.sh 1; : > "$ran"
rc="$(run --only tier2)"
check "tier2 FAIL rc=1" 1 "$rc"
check "tier2 fail-fast ran init+kernel" 2 "$(wc -l < "$ran")"
check_grep "later tier2 SKIPPED" "SKIPPED    tier2 llm_agent" "$tmp/out"

# tier0 FAIL: fail-fast stops tier1, rc=1
stub check-all.sh 1; stub tier1-shared.sh 0; stub tier1-vfs-proto.sh 0; : > "$ran"
rc="$(run --quick)"
check "tier0 FAIL rc=1" 1 "$rc"
check "fail-fast ran only tier0" 1 "$(wc -l < "$ran")"
check_grep "tier1 SKIPPED lines" "SKIPPED    tier1 shared" "$tmp/out"

# --keep-going: every gate runs despite FAIL, rc=1
: > "$ran"
rc="$(run --quick --keep-going)"
check "--keep-going rc=1" 1 "$rc"
check "--keep-going ran 3 gates" 3 "$(wc -l < "$ran")"

# INCOMPLETE gate (exit 2): rc=2, not folded into PASS, tier1 still runs
stub check-all.sh 2; stub tier1-shared.sh 0; stub tier1-vfs-proto.sh 0; : > "$ran"
rc="$(run --quick)"
check "INCOMPLETE gate rc=2" 2 "$rc"
check_grep "summary counts incomplete" "summary (2 passed, 0 failed, 1 incomplete)" "$tmp/out"

# FAIL outranks INCOMPLETE
stub check-all.sh 2; stub tier1-shared.sh 1; stub tier1-vfs-proto.sh 0
rc="$(run --quick --keep-going)"
check "FAIL outranks INCOMPLETE rc=1" 1 "$rc"

# --only tier1 runs shared+vfs only
all_green; : > "$ran"
rc="$(run --only tier1)"
check "--only tier1 rc=0" 0 "$rc"
check "--only tier1 ran 2 gates" 2 "$(wc -l < "$ran")"

# --only shared runs one gate
: > "$ran"
rc="$(run --only shared)"
check "--only shared rc=0" 0 "$rc"
check "--only shared ran 1 gate" 1 "$(wc -l < "$ran")"

printf '%d passed, %d failed\n' "$pass" "$fail"
[[ "$fail" -eq 0 ]]
