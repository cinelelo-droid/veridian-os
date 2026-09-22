#!/usr/bin/env bash
# check-abi-freeze.sh — Phase 40.4: the amendment-gated ABI freeze guard.
#
# Re-derives the frozen surface (tools/freeze_manifest.py) and diffs it against
# the committed manifest (conformance/abi-freeze-1.0.manifest.txt):
#
#   * identical        -> PASS (the frozen surface is untouched)
#   * differs, and the derived manifest carries a NEW amendment marker —
#     a new row in the freeze doc's §13 amendment-record table or a new file
#     under docs/ring0/decisions/ (and no committed marker was lost) —
#                        -> PASS (amendment-backed drift; the amendment flow
#                           then regenerates the manifest as bookkeeping)
#   * differs otherwise -> FAIL (frozen row set / frozen field changed without
#                          a ratified amendment — see ABI-FREEZE-1.0.md §8/§13)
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

section() { # file name -> sorted data lines of [name ...]
    awk -v sec="[$2" '
        /^\[/ { on = (index($0, sec) == 1) }
        on && $0 !~ /^\[/ && NF { print }
    ' "$1" | LC_ALL=C sort
}

markers_lost=0
markers_new=""
for sec in amendments decisions; do
    new="$(comm -13 <(section "$MANIFEST" "$sec") <(section "$DERIVED" "$sec"))"
    lost="$(comm -23 <(section "$MANIFEST" "$sec") <(section "$DERIVED" "$sec"))"
    [ -n "$new" ] && markers_new="$markers_new$new\n"
    [ -n "$lost" ] && markers_lost=$((markers_lost + 1))
done

if [ "$markers_lost" -gt 0 ]; then
    echo "FAIL: committed amendment/decision record was removed or rewritten"
    diff -u "$MANIFEST" "$DERIVED" | head -60
    exit 1
fi

if [ -n "$markers_new" ]; then
    echo "PASS (amendment-backed drift): new amendment marker(s):"
    printf "%b" "$markers_new"
    echo "Amendment path honored — regenerate the committed manifest:"
    echo "  python3 tools/freeze_manifest.py -o conformance/abi-freeze-1.0.manifest.txt"
    exit 0
fi

echo "FAIL: frozen surface drifted with NO amendment marker"
echo "  An ABI amendment is required (ABI-FREEZE-1.0.md §8): add a row to the"
echo "  §13 amendment record or a file under docs/ring0/decisions/."
diff -u "$MANIFEST" "$DERIVED" | head -60
exit 1
