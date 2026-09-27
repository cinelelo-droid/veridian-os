#!/usr/bin/env bash
# check-abi-freeze.sh — Phase 40.4: the amendment-gated ABI freeze guard.
#
# Re-derives the frozen surface (tools/freeze_manifest.py) and diffs it against
# the committed manifest (conformance/abi-freeze-1.0.manifest.txt):
#
#   * identical        -> the regen provenance leg: replay the LAST
#     manifest-touching commit's transition through the scope rules —
#     an identical pair can hide a drift+regen commit with zero
#     amendment, so provenance is verified, not assumed (F-CONF-1-1).
#     Requires full git history (actions/checkout fetch-depth: 0).
#   * differs          -> FAIL. Drift without a naming amendment marker is
#     a violation outright (F-CONF-1-1); drift WITH covering markers —
#     or marker rows landed without a bake — is a STALE manifest, itself
#     a violation: unbaked markers are indefinite standing cover for the
#     next drift (F-CONF-1-2). The bake rides the amendment commit via
#     the gated regen path:
#         python3 tools/freeze_manifest.py --amend \
#             -o conformance/abi-freeze-1.0.manifest.txt
#     (`freeze_manifest.py --amend` refuses to write when any drifted
#     row is not named by a new amendment marker — the scope rules in
#     tools/check_abi_scope.py are the oracle.)
#
# a-evid-corr (F-EVID-1-1): the marker check is no longer presence-only —
# a fabricated or unrelated marker cannot legitimize drift it does not name
# (the scope check lives in tools/check_abi_scope.py). The gate stays
# fail-closed: no marker -> FAIL, marker not covering -> FAIL.
#
# a-conf-corr (F-CONF-1-1/2): the identical-manifest short-circuit no
# longer precedes the scope check, and the covered-drift PASS state is
# gone — manifest regeneration is a separate gated action that REQUIRES
# amendment evidence, and any committed!=derived state FAILs.
#
# Standalone: run from anywhere, no arguments. CI: .github/workflows/abi-freeze.yml
# needs python3 and full git history (fetch-depth: 0). Exit 0 = pass, 1 = violation.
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
    # `.git` is a file in linked worktrees — ask git, not the
    # filesystem, whether provenance history is available.
    if command -v git >/dev/null 2>&1 \
        && git -C "$ROOT" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
        if ! python3 "$ROOT/tools/check_abi_scope.py" \
            --committed "$MANIFEST" --derived "$DERIVED" --repo-root "$ROOT" \
            --replay-last-regen; then
            exit 1
        fi
    else
        echo "note: no git history — regen provenance check skipped"
        echo "PASS: frozen surface identical to committed manifest"
    fi
    exit 0
fi

python3 "$ROOT/tools/check_abi_scope.py" \
    --committed "$MANIFEST" --derived "$DERIVED" --repo-root "$ROOT"
diff -u "$MANIFEST" "$DERIVED" | head -60
echo "FAIL: committed manifest is stale or the surface drifted without an"
echo "  amendment — bake landed markers through the gated regen path:"
echo "  python3 tools/freeze_manifest.py --amend -o conformance/abi-freeze-1.0.manifest.txt"
exit 1
