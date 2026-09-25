#!/usr/bin/env bash
# check-abi-freeze.sh — Phase 40.4: the amendment-gated ABI freeze guard.
#
# Re-derives the frozen surface (tools/freeze_manifest.py) and diffs it against
# the committed manifest (conformance/abi-freeze-1.0.manifest.txt):
#
#   * identical        -> PASS (the frozen surface is untouched)
#   * differs, and every drifted row is NAMED by a NEW amendment marker —
#     a new §13 record row whose "Surface touched" cell names the section's
#     file/§-ref and the row's key, or a new docs/ring0/decisions/ file whose
#     "Surface touched" / "Referenced rows" section names them (and no
#     committed marker was lost) —
#                        -> PASS (amendment-backed drift; the amendment flow
#                           then regenerates the manifest as bookkeeping)
#   * differs otherwise -> FAIL (frozen row set / frozen field changed without
#                          a ratified amendment naming it — see
#                          ABI-FREEZE-1.0.md §8/§13)
#
# a-evid-corr (F-EVID-1-1): the marker check is no longer presence-only —
# a fabricated or unrelated marker cannot legitimize drift it does not name
# (the scope check lives in tools/check_abi_scope.py). The gate stays
# fail-closed: no marker -> FAIL, marker not covering -> FAIL.
#
# Standalone: run from anywhere, no arguments. CI: .github/workflows/abi-freeze.yml
# needs only python3. Exit 0 = pass, 1 = violation.
set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MANIFEST="$ROOT/conformance/abi-freeze-1.0.manifest.txt"
DERIVED="$(mktemp)"
trap 'rm -f "$DERIVED"' EXIT

if [ ! -f "$MANIFEST" ]; then
    echo "FAIL: committed manifest missing: $MANIFEST"
    exit 1
fi
if ! python3 "$ROOT/tools/freeze_manifest.py" > "$DERIVED"; then
    echo "FAIL: freeze_manifest.py could not derive the surface"
    exit 1
fi

if cmp -s "$MANIFEST" "$DERIVED"; then
    echo "PASS: frozen surface identical to committed manifest"
    exit 0
fi

python3 "$ROOT/tools/check_abi_scope.py" \
    --committed "$MANIFEST" --derived "$DERIVED" --repo-root "$ROOT"
rc=$?
if [ "$rc" -ne 0 ]; then
    diff -u "$MANIFEST" "$DERIVED" | head -60
    exit 1
fi
exit 0
