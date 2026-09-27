#!/usr/bin/env bash
# check-abi-freeze.sh — Phase 40.4: the amendment-gated ABI freeze guard.
#
# Re-derives the frozen surface (tools/freeze_manifest.py) and diffs it against
# the committed manifest (conformance/abi-freeze-1.0.manifest.txt):
#
#   * identical        -> the regen provenance leg: replay EVERY
#     manifest-touching transition since the last verified-green point
#     through the scope rules — an identical pair can hide a drift+regen
#     commit with zero amendment, and a depth-1 replay is laundered by
#     a two-commit sequence (ungated drift at C1, marker-only bake at
#     C2), so every transition in the unverified range must be
#     amendment-covered (F-CONF-1-1 + conf-corr-rev-1/R-CONFC-1).
#     The walk bound is $ABI_FREEZE_REPLAY_BASE (CI: the PR base tip or
#     the push's `before` SHA) merge-based with HEAD, else the newest
#     manifest-toucher already contained in a CI-gated integration ref,
#     else the baseline add — a truncated parent chain FAILs rather
#     than skip provenance. Requires full git history
#     (actions/checkout fetch-depth: 0).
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

# conf-r2-rev-1 / n-CONFR2-2: object-replacement refs must never warp the
# provenance read — `git replace`/`--graft` can mask a dirty commit's
# transition and misattribute which commit is dirty (fail-closed, but the
# report lies about who). One export covers every git subprocess below
# (the shell's own `git -C` calls and check_abi_scope.py's children).
export GIT_NO_REPLACE_OBJECTS=1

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
        # conf-corr-rev-1/R-CONFC-7: provenance cannot be skipped — an
        # identical manifest pair in a git-less checkout attests nothing.
        echo "FAIL: no git history — regen provenance cannot be skipped"
        echo "  run in a full clone (actions/checkout fetch-depth: 0)"
        exit 1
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
