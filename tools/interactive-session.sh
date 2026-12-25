#!/usr/bin/env bash
# interactive-session.sh -- ONE command: a human at the VeridianOS shell.
#
# Boots the image under QEMU TCG (no KVM needed) with COM1 tied to THIS
# terminal (via tools/run-userland-tcg.sh --interactive and
# tools/serial-attach.py). Type at `veridian> `; the guest's own line
# discipline does echo, backspace, arrows, Ctrl-C.
#
#   Exit key : Ctrl-]   (also: closing stdin). QEMU is killed on exit.
#   Transcript: target/interactive/transcript-<UTC>.log  (raw guest TX
#               stream, what your screen showed; sha256 printed on exit)
#
# Usage: tools/interactive-session.sh [--rebuild] [--no-slot] [--timeout S]
#                                     [--root DIR] [--raw] [--fresh-disk]
#                                     [--disk IMG]
#   --rebuild   rebuild + restage the image (default: reuse the staged
#               image under the root if present, else build it)
#   --no-slot   do not take the shared QEMU slot (orch3 hosts: slot 1)
#   --timeout S hard session limit in seconds (default 3600)
#   --root DIR  artifact root (default target/interactive)
#   --disk IMG  disk image (default: <root>/disk.img). It is created on the
#               first run and REUSED afterwards, so files written to `disk:`
#               persist across sessions
#   --fresh-disk delete and recreate the disk image (loses `disk:` files)
#   --raw       show the unfiltered guest stream (default: the attach tool types
#               `quiet on` after the first prompt and hides kernel debug rows;
#               the transcript file is always raw)
# Env: CARGO_TARGET_DIR, CARGO_BUILD_JOBS (build only), QEMU_SLOT (default 1).
set -euo pipefail

repo="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo"
fresh_disk=0; disk_img=""; rebuild=0; use_slot=1; timeout_s=3600; root="$repo/target/interactive"
while [[ $# -gt 0 ]]; do
    case "$1" in
        --rebuild) rebuild=1; shift ;;
        --no-slot) use_slot=0; shift ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --root) root="${2:?}"; shift 2 ;;
        --fresh-disk) fresh_disk=1; shift ;;
        --disk) disk_img="${2:?}"; shift 2 ;;
        --raw) export VERIDIAN_ATTACH_RAW=1; shift ;;
        -h|--help) sed -n '2,28p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "interactive-session: unknown option $1" >&2; exit 3 ;;
    esac
done

for t in qemu-system-x86_64 python3; do
    command -v "$t" >/dev/null || { echo "interactive-session: missing $t" >&2; exit 3; }
done
[[ -t 0 && -t 1 ]] || { echo "interactive-session: needs a terminal on stdin/stdout" >&2; exit 3; }

mkdir -p "$root" "$repo/target/interactive"
skip=(--skip-build)
if [[ "$rebuild" -eq 1 || ! -f "$root/esp/EFI/veridian/initramfs.tar" ]]; then
    skip=()
    echo "[interactive] building + staging the image (first run: several minutes)"
fi
[[ -n "$disk_img" ]] || disk_img="$root/disk.img"
# The disk is built by tools/build_d1_disk.py; remember which recipe made it so
# a reused image from an older recipe is flagged (never silently wiped).
recipe="$(sha256sum tools/build_d1_disk.py | cut -c1-16)"
if [[ "$fresh_disk" -eq 1 && -e "$disk_img" ]]; then
    rm -f "$disk_img" "$disk_img.recipe"
    echo "[interactive] --fresh-disk: removed $disk_img"
fi
if [[ -s "$disk_img" ]]; then
    if [[ "$(cat "$disk_img.recipe" 2>/dev/null)" != "$recipe" ]]; then
        echo "[interactive] note: $disk_img was made by an older tools/build_d1_disk.py;"
        echo "[interactive]       reusing it anyway (use --fresh-disk to recreate; that loses disk: files)"
    else
        echo "[interactive] reusing disk $disk_img (files on disk: persist; --fresh-disk recreates)"
    fi
else
    echo "$recipe" > "$disk_img.recipe"
    echo "[interactive] new disk $disk_img (reused by later sessions)"
fi
stamp="$(date -u +%Y%m%dT%H%M%SZ)"
transcript="$repo/target/interactive/transcript-$stamp.log"

runner=(tools/run-userland-tcg.sh --interactive --no-assistant "${skip[@]}"
        --run-root "$root" --disk "$disk_img" --log "$transcript" --timeout "$timeout_s")
wrap=()
[[ "$use_slot" -eq 1 ]] && wrap=(tools/with-qemu-slot.sh "${QEMU_SLOT:-1}" --)

cat <<MSG
[interactive] VeridianOS shell over COM1 (QEMU TCG). Boot takes minutes;
[interactive] wait for the shell prompt. Exit: Ctrl-]
[interactive] transcript: $transcript
MSG
rc=0
VERIDIAN_ACCEL=tcg "${wrap[@]}" "${runner[@]}" || rc=$?

# Belt and braces: the runner kills QEMU on exit; make sure none of ours survive.
if pgrep -f "qemu-system-x86_64.*$root" >/dev/null 2>&1; then
    pkill -f "qemu-system-x86_64.*$root" || true
    echo "[interactive] stray QEMU killed"
fi
if [[ -f "$transcript" ]]; then
    echo "[interactive] transcript: $transcript ($(wc -c < "$transcript") bytes, sha256 $(sha256sum "$transcript" | cut -c1-16)...)"
fi
echo "[interactive] session ended (runner exit $rc)"
exit "$rc"
