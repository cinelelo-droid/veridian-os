#!/usr/bin/env bash
# test_pre_push.sh -- stub-gate fixtures for tools/pre-push.sh tier
# logic (Lane 9, wave48 prep): all-green quick, tier FAIL fail-fast,
# --keep-going, INCOMPLETE never PASS, default-run tiers 2-3
# INCOMPLETE, --only validation, --list. No cargo, no real gates.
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
all_green() { stub check-all.sh 0; stub tier1-shared.sh 0; stub tier1-vfs-proto.sh 0; }
run() { bash "$pre_push" --gate-dir "$gates" --log-dir "$logs" "$@" >"$tmp/out" 2>&1; echo $?; }

# --list names tiers incl. unimplemented 2-3
bash "$pre_push" --list >"$tmp/out" 2>&1; rc=$?
check "--list rc=0" 0 "$rc"
check_grep "--list shows tier1 vfs-proto" "tier1 vfs-proto" "$tmp/out"
check_grep "--list shows tier3 not implemented" "tier3 r01a full (not implemented)" "$tmp/out"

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

# default run: tiers 0-1 green but 2-3 INCOMPLETE -> rc=2, never PASS
all_green; : > "$ran"
rc="$(run)"
check "default run rc=2 (tiers 2-3 unimplemented)" 2 "$rc"
check_grep "tier2 INCOMPLETE line" "INCOMPLETE tier2" "$tmp/out"
check_grep "INCOMPLETE is not PASS" "INCOMPLETE is not PASS" "$tmp/out"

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
