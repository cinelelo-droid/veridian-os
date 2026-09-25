#!/usr/bin/env bash
# Synthetic unit tests for tools/check_abi_scope.py (evid-r1-corr —
# F-EVID-REV-1-2: doc-side under-binding fixes; F-EVID-REV-1-5 empty-what
# fallback).
#
# Fixture manifests are plain text pairs (committed vs derived) written
# in a mktemp dir; legs assert PASS/FAIL of the scope verdict — incl.
# the review's verbatim escapes: a generic `abi-freeze` marker and a
# malformed <3-cell §13 row must FAIL closed under the new binding.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CHECK="$ROOT/tools/check_abi_scope.py"
TMP=$(mktemp -d /tmp/abi-scope-tests.XXXXXX)
trap 'rm -rf "$TMP"' EXIT
pass=0
fail=0

run_check() {
  python3 "$CHECK" --committed "$1" --derived "$2" --repo-root "$TMP" \
    >/dev/null 2>&1
}

expect_ok() {
  local name="$1"; shift
  if run_check "$@"; then
    echo "OK  $name"
    pass=$((pass+1))
  else
    echo "FAIL $name (expected PASS)" >&2
    fail=$((fail+1))
  fi
}

expect_fail() {
  local name="$1"; shift
  if run_check "$@"; then
    echo "FAIL $name (expected rejection)" >&2
    fail=$((fail+1))
  else
    echo "OK  $name"
    pass=$((pass+1))
  fi
}

base() {  # committed skeleton: one const, one §N hash, one §N row
  cat >"$1" <<'EOF'
[consts shared/src/syscall_abi.rs]
FOO: u64 = 1

[doc-hashes docs/ring0/ABI-FREEZE-1.0.md]
§8 sha256:aaa

[rows docs/ring0/ABI-FREEZE-1.0.md §3]
row 1 = K1 | v

[amendments docs/ring0/ABI-FREEZE-1.0.md §13]
EOF
}

amend() {  # derived skeleton with a marker row appended
  base "$1"
  cat >>"$1" <<EOF
rec | landed | $2 | disp
EOF
}

# 1. identical manifests PASS
base "$TMP/c1"; cp "$TMP/c1" "$TMP/d1"
expect_ok "identical manifests pass" "$TMP/c1" "$TMP/d1"

# 2. unmarked drift FAILs
base "$TMP/c2"; base "$TMP/d2"
sed -i 's/FOO: u64 = 1/FOO: u64 = 2/' "$TMP/d2"
expect_fail "unmarked const drift fails" "$TMP/c2" "$TMP/d2"

# 3. marked drift PASSes (marker names file + item key)
base "$TMP/c3"; amend "$TMP/d3" "shared/src/syscall_abi.rs FOO"
sed -i 's/FOO: u64 = 1/FOO: u64 = 2/' "$TMP/d3"
expect_ok "marked const drift passes" "$TMP/c3" "$TMP/d3"

# 4. THE REVIEW'S VERBATIM ESCAPE: §8 prose drifts, marker names only
#    `conformance/abi-freeze-1.0.manifest.txt` (generic alt) → FAIL
base "$TMP/c4"; amend "$TMP/d4" "conformance/abi-freeze-1.0.manifest.txt bookkeeping"
sed -i 's/§8 sha256:aaa/§8 sha256:bbb/' "$TMP/d4"
expect_fail "generic-marker §8 drift fails (review leg)" "$TMP/c4" "$TMP/d4"

# 5. same drift, marker binds doc + real §8 → PASS
base "$TMP/c5"; amend "$TMP/d5" "ABI-FREEZE-1.0.md §8"
sed -i 's/§8 sha256:aaa/§8 sha256:bbb/' "$TMP/d5"
expect_ok "real-§ marker covers §8 drift" "$TMP/c5" "$TMP/d5"

# 6. §3 row drift + generic `abi-freeze` marker → FAIL (no §3 binding)
base "$TMP/c6"; amend "$TMP/d6" "the abi-freeze doc bookkeeping"
sed -i 's/row 1 = K1 | v/row 1 = K1 | w/' "$TMP/d6"
expect_fail "generic-marker §3 drift fails" "$TMP/c6" "$TMP/d6"

# 7. §3 row drift + marker naming §3 and the row key (its number) → PASS
base "$TMP/c7"; amend "$TMP/d7" "§3 row 1"
sed -i 's/row 1 = K1 | v/row 1 = K1 | w/' "$TMP/d7"
expect_ok "§N+key marker covers §3 drift" "$TMP/c7" "$TMP/d7"

# 8. §-boundary: a marker naming §30 must NOT cover §3 drift
base "$TMP/c8"; amend "$TMP/d8" "§30 K1"
sed -i 's/row 1 = K1 | v/row 1 = K1 | w/' "$TMP/d8"
expect_fail "§30 does not cover §3 drift" "$TMP/c8" "$TMP/d8"

# 9. THE REVIEW'S MALFORMED-ROW ESCAPE: a <3-cell §13 row is not a
#    marker — drift stays unmarked → FAIL
base "$TMP/c9"; base "$TMP/d9"
sed -i 's/FOO: u64 = 1/FOO: u64 = 2/' "$TMP/d9"
cat >>"$TMP/d9" <<'EOF'
truncated | row
EOF
expect_fail "malformed <3-cell §13 row fails closed" "$TMP/c9" "$TMP/d9"

# 10. F-EVID-REV-1-5: an arm-row with no SYS_* token falls back to its
#     name tokens — a marker naming the arm key covers it
cat >"$TMP/c10" <<'EOF'
[arms kernel/src/syscall/mod.rs]
arm 40 = K | v
EOF
cat >"$TMP/d10" <<'EOF'
[arms kernel/src/syscall/mod.rs]
arm 40 = K | w

[amendments docs/ring0/ABI-FREEZE-1.0.md §13]
rec | landed | syscall/mod.rs arm 40 K | disp
EOF
expect_ok "non-SYS arm key fallback covers drift" "$TMP/c10" "$TMP/d10"

# 11. and the same drift with NO marker still FAILs
cat >"$TMP/d11" <<'EOF'
[arms kernel/src/syscall/mod.rs]
arm 40 = K | w
EOF
expect_fail "unmarked non-SYS arm drift fails" "$TMP/c10" "$TMP/d11"

echo
echo "check-abi-scope self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
