#!/usr/bin/env bash
# tools/build-image.sh — Reproducible VeridianOS bootable disk image build.
#
# Builds the canonical D1 raw disk image end-to-end from a clean state and
# prints its SHA-256. The image layout and contents are fixed by
# tools/build_d1_disk.py (see docs/ring0/decisions/ADR-0006-D1-FIXED-LAYOUT-BLOCK-FS.md);
# this wrapper only pins the build environment and self-verifies
# byte-reproducibility by building TWICE and asserting identical digests.
#
# Usage:
#   tools/build-image.sh [output]
#     output defaults to target/d1/storage-d1.img
#
# Host-side only: needs python3 + sha256sum. No QEMU, no cargo required.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

output="${1:-target/d1/storage-d1.img}"

# --- Pinned deterministic environment -------------------------------------
# The D1 builder is pure Python over fixed constants (no timestamps, UUIDs,
# ordering variance, or embedded paths — see docs/validation/
# reproducible-image-lane9w9.md), but we pin the environment anyway so the
# build is hermetic against locale/timezone/hash-seed influences.
export LC_ALL=C
export TZ=UTC
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-0}"
export PYTHONHASHSEED=0
export PYTHONNOUSERSITE=1

command -v python3 >/dev/null || { echo "[ERROR] python3 not found" >&2; exit 1; }
command -v sha256sum >/dev/null || { echo "[ERROR] sha256sum not found" >&2; exit 1; }

# --- Clean-state build ------------------------------------------------------
rm -f "$output"
python3 tools/build_d1_disk.py "$output" >/dev/null
first="$(sha256sum "$output" | awk '{print $1}')"

# --- Second build from clean state; assert byte-identical ------------------
second_tmp="$(mktemp /tmp/veridian-d1-repro.XXXXXX.img)"
trap 'rm -f "$second_tmp"' EXIT
rm -f "$second_tmp"
python3 tools/build_d1_disk.py "$second_tmp" >/dev/null
second="$(sha256sum "$second_tmp" | awk '{print $1}')"
rm -f "$second_tmp"
trap - EXIT

if [[ "$first" != "$second" ]]; then
    echo "[ERROR] image is NOT reproducible: $first != $second" >&2
    exit 1
fi

bytes="$(wc -c <"$output" | tr -d ' ')"
echo "path=$output"
echo "bytes=$bytes"
echo "sha256=$first"
echo "reproducible=twice-byte-identical"
echo "python=$(python3 --version 2>&1)"
echo "rustc=$(rustc --version 2>/dev/null || echo 'not-installed')"
echo "host=$(rustc -vV 2>/dev/null | sed -n 's/^host: //p' || echo unknown)"
echo "source_date_epoch=$SOURCE_DATE_EPOCH"
