#!/usr/bin/env bash
# tools/build-esp.sh — Reproducible UEFI ESP initramfs.tar build.
#
# Lane 9 (host-side only; draft preserved as WIP 1affb6a8c, completed on
# orch2/lane9-ci2). Builds the ESP payload archive
# (EFI/veridian/initramfs.tar, consumed by the kernel ustar walker in
# kernel/src/component/ustar.rs) with normalised *archive metadata only*:
# the same payload bytes in the same ustar format, but with
#
#   --format=ustar        ustar magic ("ustar\0" at offset 257); the kernel
#                         walker rejects other formats, and ustar emits no
#                         pax atime/ctime extended headers
#   --sort=name           plus an explicit LC_ALL=C sort of the member list
#                         below (GNU tar --sort=name only reorders directory
#                         entries, not an explicit file list)
#   --mtime=@<epoch>     fixed mtime from SOURCE_DATE_EPOCH (default 0)
#   --owner=0 --group=0 --numeric-owner
#                         numeric uid/gid 0, empty uname/gname (builder-user
#                         independent)
#   --mode=0644           fixed mode bits for every member
#
# The script builds the archive TWICE from clean state — the second build
# from a freshly re-copied staging directory (new file mtimes, different
# creation order), so residual mtime/order leakage would show up — and
# aborts if the two digests differ. It prints path/bytes/sha256 for both
# builds plus the pinned environment.
#
# Payload bytes are pinned by digest, not by construction: the pin file
# (tools/esp-sha256.pin) records each payload's SHA-256 alongside the
# archive digest, and --check-pin aborts on any drift. The canonical
# payloads were rebuilt from clean (cargo clean -p <agent>) and came back
# byte-identical on this host/path/toolchain (see the doc), but rustc
# ELFs can embed source paths, so cross-path/cross-host generation
# reproducibility is NOT claimed. See
# docs/validation/reproducible-esp-lane9w10.md.
#
# Union plan: tools/build-image.sh (Lane 9 Wave-9 D1 disk image) is on
# this base. The ESP tar is a different artifact from the D1 image; a
# future `esp` step in build-image.sh should call this script rather
# than duplicate the tar flags in a second place. All boot-runner
# bare-tar sites were migrated to this script in waves 5-12 (the
# migration list is closed; tools/test_run_phase4_esp.sh section 3
# asserts zero remain in tools/run-*.sh). The one bare-tar site left
# in tools/ is the Windows/PowerShell shape in tools/create-disk.ps1,
# pinned -- not migrated -- by that fixture's section 6 (see the doc
# section 6).
#
# Usage:
#   tools/build-esp.sh OUTPUT.tar STAGE_DIR [MEMBER...]
#     OUTPUT.tar  destination archive (e.g. target/esp/EFI/veridian/initramfs.tar)
#     STAGE_DIR   directory holding the payload files
#     MEMBER...   payload file names inside STAGE_DIR; if omitted, every
#                 regular file directly inside STAGE_DIR (sorted)
#
#   tools/build-esp.sh --check-pin OUTPUT.tar STAGE_DIR [MEMBER...]
#     additionally compare against the expect rates in tools/esp-sha256.pin
#     (exact output and payload pins); abort on any mismatch
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

check_pin=0
if [[ "${1:-}" == "--check-pin" ]]; then
    check_pin=1
    shift
fi

output="${1:?usage: tools/build-esp.sh [--check-pin] OUTPUT.tar STAGE_DIR [MEMBER...]}"
stage_dir="${2:?usage: tools/build-esp.sh [--check-pin] OUTPUT.tar STAGE_DIR [MEMBER...]}"
shift 2

# --- Pinned deterministic environment -------------------------------------
export LC_ALL=C
export TZ=UTC
SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-0}"
export SOURCE_DATE_EPOCH
[[ "$SOURCE_DATE_EPOCH" =~ ^[0-9]+$ ]] || { echo "[ERROR] SOURCE_DATE_EPOCH must be a non-negative integer, got: $SOURCE_DATE_EPOCH" >&2; exit 1; }
export PYTHONNOUSERSITE=1

command -v tar >/dev/null || { echo "[ERROR] tar not found" >&2; exit 1; }
command -v sha256sum >/dev/null || { echo "[ERROR] sha256sum not found" >&2; exit 1; }
tar --version 2>/dev/null | grep -q "GNU tar" || { echo "[ERROR] GNU tar required (documented flags --sort/--numeric-owner/--mode)" >&2; exit 1; }

[[ -d "$stage_dir" ]] || { echo "[ERROR] stage dir not found: $stage_dir" >&2; exit 1; }

# --- Member list: sorted, de-duplicated, validated -------------------------
declare -a members=()
if [[ $# -gt 0 ]]; then
    while IFS= read -r m; do
        [[ -n "$m" ]] && members+=("$m")
    done < <(printf '%s\n' "$@" | LC_ALL=C sort -u)
else
    while IFS= read -r m; do
        [[ -n "$m" ]] && members+=("$m")
    done < <(find "$stage_dir" -maxdepth 1 -type f -printf '%f\n' | LC_ALL=C sort)
fi
[[ ${#members[@]} -gt 0 ]] || { echo "[ERROR] no payload files in stage dir: $stage_dir" >&2; exit 1; }
for m in "${members[@]}"; do
    [[ "$m" != */* && "$m" != "." && "$m" != ".." ]] || { echo "[ERROR] member must be a plain file name: $m" >&2; exit 1; }
    [[ -f "$stage_dir/$m" ]] || { echo "[ERROR] payload not found: $stage_dir/$m" >&2; exit 1; }
done

tar_normalised() {
    local out="$1" dir="$2"
    shift 2
    # GNU tar --sort=name does not reorder an explicit file list (verified
    # on GNU tar 1.35), so sort the member list here.
    local -a sorted=()
    while IFS= read -r m; do
        [[ -n "$m" ]] && sorted+=("$m")
    done < <(printf '%s\n' "$@" | LC_ALL=C sort -u)
    tar --format=ustar \
        --sort=name \
        --mtime="@$SOURCE_DATE_EPOCH" \
        --owner=0 --group=0 --numeric-owner \
        --mode=0644 \
        -cf "$out" -C "$dir" "${sorted[@]}"
}

tmpdir="$(mktemp -d /tmp/veridian-esp-repro.XXXXXX)"
trap 'rm -rf "$tmpdir"' EXIT

# --- Build 1 ---------------------------------------------------------------
mkdir -p "$(dirname "$output")"
tar_normalised "$output" "$stage_dir" "${members[@]}"
first="$(sha256sum "$output" | awk '{print $1}')"

# --- Build 2 from clean state: fresh copies (new mtimes), reversed order ---
# Members are passed in reverse order; the script's sort must neutralise it.
restage="$tmpdir/stage"
mkdir -p "$restage"
for m in "${members[@]}"; do
    cp "$stage_dir/$m" "$restage/$m"
done
sleep 2
touch "$restage"/*
declare -a reversed=()
for (( i=${#members[@]}-1; i>=0; i-- )); do
    reversed+=("${members[$i]}")
done
second_out="$tmpdir/second.tar"
tar_normalised "$second_out" "$restage" "${reversed[@]}"
second="$(sha256sum "$second_out" | awk '{print $1}')"

if [[ "$first" != "$second" ]]; then
    echo "[ERROR] ESP archive is NOT reproducible: build1=$first build2=$second" >&2
    echo "[ERROR] build1=$output build2=$second_out (kept in $tmpdir)" >&2
    trap - EXIT
    exit 1
fi

bytes="$(wc -c <"$output" | tr -d ' ')"
echo "path=$output"
echo "bytes=$bytes"
echo "sha256=$first"
echo "sha256_build2=$second"
echo "reproducible=twice-byte-identical"
echo "source_date_epoch=$SOURCE_DATE_EPOCH"
echo "tar=$(tar --version | head -n 1)"
echo "rustc=$(rustc --version 2>/dev/null || echo 'not-installed')"
echo "host=$(rustc -vV 2>/dev/null | sed -n 's/^host: //p' || echo unknown)"
for m in "${members[@]}"; do
    echo "payload.$m=$(sha256sum "$stage_dir/$m" | awk '{print $1}')"
done

# --- Optional pin check -----------------------------------------------------
if [[ "$check_pin" -eq 1 ]]; then
    pin_file="tools/esp-sha256.pin"
    [[ -r "$pin_file" ]] || { echo "[ERROR] pin file not found: $pin_file" >&2; exit 1; }
    expected="$(sed -n 's/^sha256=//p' "$pin_file" | head -n 1)"
    [[ -n "$expected" ]] || { echo "[ERROR] no sha256= line in $pin_file" >&2; exit 1; }
    if [[ "$first" != "$expected" ]]; then
        echo "[ERROR] pin mismatch: got $first expected $expected ($pin_file)" >&2
        exit 1
    fi
    while IFS= read -r line; do
        key="${line%%=*}"; want="${line#*=}"
        got="$(sha256sum "$stage_dir/${key#payload.}" 2>/dev/null | awk '{print $1}')"
        if [[ "$got" != "$want" ]]; then
            echo "[ERROR] payload pin mismatch for $key: got $got expected $want" >&2
            exit 1
        fi
    done < <(sed -n 's/^payload\.\([A-Za-z0-9_.-]*\)=\([0-9a-f]*\)$/payload.\1=\2/p' "$pin_file")
    echo "pin=match ($pin_file)"
fi
