#!/usr/bin/env bash
# Synthetic unit tests for tools/freeze_manifest.py (evid-r1-corr —
# F-EVID-REV-1-1: the FN_RE signature-span depth fix; F-EVID-REV-1-6/1-7
# note dispositions).
#
# The underflow class gets the adversarial leg the review named: a
# multi-line `pub fn` signature whose `{` lands on a LATE line, with
# `pub` items below — enumeration is asserted (the pre-fix deriver
# underflowed depth to -1 and left every item below unenumerated,
# incl. the live `SyscallFrame`/`RecvOutput` at HEAD).
#
# Fixtures are generated in a mktemp dir mirroring the watched tree;
# no source text, no broad token search, no `|| true`.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DERIVER="$ROOT/tools/freeze_manifest.py"
TMP=$(mktemp -d /tmp/freeze-manifest-tests.XXXXXX)
trap 'rm -rf "$TMP"' EXIT
pass=0
fail=0

expect_contains() {
  local name="$1" hay="$2" needle="$3"
  if grep -qF "$needle" "$hay"; then
    echo "OK  $name"
    pass=$((pass+1))
  else
    echo "FAIL $name (missing \`$needle\`)" >&2
    fail=$((fail+1))
  fi
}

expect_not_contains() {
  local name="$1" hay="$2" needle="$3"
  if grep -qF "$needle" "$hay"; then
    echo "FAIL $name (unwanted \`$needle\`)" >&2
    fail=$((fail+1))
  else
    echo "OK  $name"
    pass=$((pass+1))
  fi
}

expect_differs() {
  local name="$1" a="$2" b="$3"
  if cmp -s "$a" "$b"; then
    echo "FAIL $name (manifests byte-identical)" >&2
    fail=$((fail+1))
  else
    echo "OK  $name"
    pass=$((pass+1))
  fi
}

# Minimal watched-tree fixture: every WIRE_SOURCE + the two core twins
# + a dispatch block + the freeze doc's extracted sections + decisions/.
build_fixture() {
  local root="$1"
  mkdir -p "$root"/{shared/src,kernel/src/syscall,docs/ring0/decisions}
  cat >"$root/shared/src/syscall_abi.rs" <<'EOF'
pub const SYS_FOO: u64 = 1;
EOF
  for w in d3_contract d3_session spawn_contract assist_contract \
           console_contract vbridge_contract ddenv inventory \
           slot_layout g3_contract component_abi boot_info; do
    echo "pub const ${w^^}_V: u64 = 1;" >"$root/shared/src/$w.rs"
  done
  cat >"$root/kernel/src/syscall/mod.rs" <<'EOF'
pub fn dispatch() -> u64 {
    let ret = match syscall_num {
        SYS_FOO => 0,
        _ => u64::MAX,
    };
    ret
}
EOF
  cat >"$root/docs/ring0/ABI-FREEZE-1.0.md" <<'EOF'
# doc
## 3. rows
| N | K |
| 1 | v |
## 4. reserved
## 5. matrix
## 7. wires
## 8. gate
## 13. amendments
| R | L | S | D |
EOF
}

# The adversarial abi.rs: a multi-line `pub fn` signature whose `{`
# lands on a late line, then `pub` items BELOW it — the class the
# stale `bd(raw)` left permanently unenumerated.
build_fixture "$TMP/fix1"
cat >"$TMP/fix1/kernel/src/syscall/abi.rs" <<'EOF'
pub const KEEP_ABOVE: u64 = 1;

pub fn multi_line_sig(
    arg: u64,
    other: u64,
) -> u64 {
    arg + other
}

pub struct BelowSig {
    pub a: u64,
}

pub const BELOW_CONST: u64 = 2;

pub struct ImplT {
    pub x: u64,
}

impl ImplT {
    pub fn ml_member(
        &self,
        a: u64,
    ) -> u64 {
        a
    }

    pub fn after_member(&self) -> u64 {
        0
    }
}

pub struct BelowImpl {
    pub y: u64,
}
EOF

python3 "$DERIVER" --repo-root "$TMP/fix1" >"$TMP/m1.txt"

# 1. the multi-line sig itself is enumerated
expect_contains "multi-line sig enumerated" "$TMP/m1.txt" \
  "multi_line_sig(arg: u64, other: u64,) -> u64"
# 2. THE adversarial leg: the pub struct BELOW the multi-line sig is
#    enumerated (pre-fix: underflowed depth, invisible)
expect_contains "struct below multi-line sig enumerated" "$TMP/m1.txt" \
  "BelowSig {a: u64}"
# 3. the pub const below it too
expect_contains "const below multi-line sig enumerated" "$TMP/m1.txt" \
  "BELOW_CONST: u64 = 2"
# 4. impl members after a multi-line member sig keep `Self::`
expect_contains "impl member after multi-line member qualified" "$TMP/m1.txt" \
  "ImplT::fn after_member(&self) -> u64"
expect_contains "multi-line impl member qualified" "$TMP/m1.txt" \
  "ImplT::fn ml_member(&self, a: u64,) -> u64"
# 5. items below the impl's `}` survive
expect_contains "item below impl enumerated" "$TMP/m1.txt" \
  "BelowImpl {y: u64}"

# 6. escape-field leg (the review's verbatim proof): a pub field added
#    inside the struct below the multi-line sig MUST drift the manifest
sed -i 's/    pub a: u64,/    pub a: u64,\n    pub escape_field: u64,/' \
  "$TMP/fix1/kernel/src/syscall/abi.rs"
python3 "$DERIVER" --repo-root "$TMP/fix1" >"$TMP/m1b.txt"
expect_differs "pub field below multi-line sig drifts manifest" \
  "$TMP/m1.txt" "$TMP/m1b.txt"
expect_contains "escape_field surfaced" "$TMP/m1b.txt" \
  "BelowSig {a: u64; escape_field: u64}"

# 7. single-line sigs still enumerate (no over-counting: a `{` on the
#    sig's own line was always counted)
build_fixture "$TMP/fix2"
echo 'pub const X: u64 = 0;' >"$TMP/fix2/kernel/src/syscall/abi.rs"
cat >"$TMP/fix2/kernel/src/syscall/abi.rs" <<'EOF'
pub fn single_line(a: u64) -> u64 {
    a
}
pub struct Tail {
    pub z: u64,
}
EOF
python3 "$DERIVER" --repo-root "$TMP/fix2" >"$TMP/m2.txt"
expect_contains "single-line sig enumerated" "$TMP/m2.txt" \
  "single_line(a: u64) -> u64"
expect_contains "struct below single-line sig enumerated" "$TMP/m2.txt" \
  "Tail {z: u64}"

# 8. `;`-terminated decl inside an impl does not add depth — members
#    below still qualify (term `;` counted but net-zero)
build_fixture "$TMP/fix3"
cat >"$TMP/fix3/kernel/src/syscall/abi.rs" <<'EOF'
pub struct SemiT {
    pub q: u64,
}
impl SemiT {
    pub fn decl_multi(
        &self,
        b: u64,
    ) -> u64;
    pub fn after_semi(&self) -> u64 {
        7
    }
}
EOF
python3 "$DERIVER" --repo-root "$TMP/fix3" >"$TMP/m3.txt"
expect_contains "member after ;-decl qualified" "$TMP/m3.txt" \
  "SemiT::fn after_semi(&self) -> u64"

# 9. F-EVID-REV-1-7: a `//`-comment mention of `match syscall_num`
#    does not inflate match-sites (only the real dispatch site counts)
build_fixture "$TMP/fix4"
echo 'pub const X: u64 = 0;' >"$TMP/fix4/kernel/src/syscall/abi.rs"
cat >"$TMP/fix4/kernel/src/syscall/mod.rs" <<'EOF'
// the second dispatch must be a real `match syscall_num`, not this note
pub fn dispatch() -> u64 {
    let ret = match syscall_num {
        SYS_FOO => 0,
        _ => u64::MAX,
    };
    ret
}
EOF
python3 "$DERIVER" --repo-root "$TMP/fix4" >"$TMP/m4.txt"
expect_contains "match-sites counts code not comments" "$TMP/m4.txt" \
  "match-sites = 1"
expect_not_contains "comment did not inflate match-sites" "$TMP/m4.txt" \
  "match-sites = 2"

# 10. F-EVID-REV-1-6: a decision file in a SUBDIRECTORY is hashed under
#     its relative path — the flat iterdir left subtrees invisible
build_fixture "$TMP/fix5"
echo 'pub const X: u64 = 0;' >"$TMP/fix5/kernel/src/syscall/abi.rs"
mkdir -p "$TMP/fix5/docs/ring0/decisions/nested"
echo "nested marker" >"$TMP/fix5/docs/ring0/decisions/nested/SUB-0001.md"
echo "flat marker" >"$TMP/fix5/docs/ring0/decisions/ADR-0001.md"
python3 "$DERIVER" --repo-root "$TMP/fix5" >"$TMP/m5.txt"
expect_contains "subdir decision hashed by relative path" "$TMP/m5.txt" \
  "nested/SUB-0001.md sha256:"
expect_contains "flat decision still hashed" "$TMP/m5.txt" \
  "ADR-0001.md sha256:"

echo
echo "freeze-manifest self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
