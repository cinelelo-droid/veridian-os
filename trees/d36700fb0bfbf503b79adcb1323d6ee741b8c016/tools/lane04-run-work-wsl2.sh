#!/usr/bin/env bash
# lane04-run-work-wsl2.sh — bounded lane04 work-session run on WSL2-KVM.
#
# One command replaces the manual sequence used for the 2026-10-16
# baseline: acquire the shared ../.lck-qemu mutex (bounded wait — other
# lanes' ci-boot-smoke runs hold it legitimately), stage the COM2
# session driver inside the WSL distro, launch tools/run-qemu-wsl2-kvm.sh
# with a COM2 unix socket, drive the scripted work session, then copy
# the transcript back next to the serial log under kernel/logs/lane04/.
#
# Usage (Git Bash, repo root of your worktree):
#   tools/lane04-run-work-wsl2.sh [--label NAME] [--timeout SECS] \
<<<<<<< HEAD
#       [--distro Ubuntu] [--lock-wait SECS] [--memory MiB]
#
# --memory MiB is forwarded to run-qemu-wsl2-kvm.sh (default 256 there).
# The 96 MiB guest window plus a growing kernel BSS no longer fits the
# 256 MiB envelope: with 256 KiB kernel stacks (64 MiB KERNEL_STACKS) a
# 256 MiB VM exposes only ~70 MiB of order-10 PMM frames and the
# linux-guest-96m prep dies at OutOfMemory("linux-guest-ram"). Use 512.
=======
#       [--distro Ubuntu] [--lock-wait SECS]
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
#
# Artifacts (same timestamp on all three):
#   kernel/logs/lane04/wsl2-kvm-<label>-<ts>.serial.txt
#   kernel/logs/lane04/wsl2-kvm-<label>-<ts>.runner.txt
#   kernel/logs/lane04/wsl2-kvm-<label>-<ts>.com2-transcript.txt

set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"
parent_dir="$(cd "$project_root/.." && pwd)"
lock_dir="$parent_dir/.lck-qemu"

distro="Ubuntu"
timeout_s=200
lock_wait_s=900
<<<<<<< HEAD
memory_mib=512
=======
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
label="work"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --label)     label="${2:?missing label}"; shift 2 ;;
        --timeout)   timeout_s="${2:?missing seconds}"; shift 2 ;;
        --distro)    distro="${2:?missing distro}"; shift 2 ;;
        --lock-wait) lock_wait_s="${2:?missing seconds}"; shift 2 ;;
<<<<<<< HEAD
        --memory)    memory_mib="${2:?missing MiB}"; shift 2 ;;
        -h|--help)   sed -n '2,26p' "${BASH_SOURCE[0]}"; exit 0 ;;
=======
        -h|--help)   sed -n '2,22p' "${BASH_SOURCE[0]}"; exit 0 ;;
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
        *) echo "[ERROR] unknown argument: $1" >&2; exit 1 ;;
    esac
done

mkdir -p kernel/logs/lane04
ts="$(date +%Y%m%d-%H%M%S)"
serial_log="kernel/logs/lane04/wsl2-kvm-${label}-${ts}.serial.txt"
runner_log="kernel/logs/lane04/wsl2-kvm-${label}-${ts}.runner.txt"
transcript="kernel/logs/lane04/wsl2-kvm-${label}-${ts}.com2-transcript.txt"

# --- shared qemu mutex (lane notes: .lck-qemu next to the laneNN dirs) ---
deadline=$(( $(date +%s) + lock_wait_s ))
while ! mkdir "$lock_dir" 2>/dev/null; do
    if (( $(date +%s) > deadline )); then
        echo "[LOCK] timeout ${lock_wait_s}s waiting for $lock_dir" >&2
        exit 1
    fi
    holder="$(cat "$lock_dir/holder.txt" 2>/dev/null || echo unknown)"
    echo "[LOCK] .lck-qemu held ($holder); waiting..."
    sleep 5
done
printf 'pid=%s tool=lane04-run-work-wsl2 ts=%s\n' "$$" "$(date -Is)" \
    > "$lock_dir/holder.txt"
cleanup() { rm -rf "$lock_dir"; }
trap cleanup EXIT
echo "[LOCK] acquired $lock_dir"

# --- stage the session driver inside the distro --------------------------
win_script="$(cd tools && pwd -W)/lane04-work-session.py"
wsl_script="$(wsl -d "$distro" -- wslpath -u "$win_script" | tr -d '\r')"
wsl -d "$distro" -- bash -c "cp '$wsl_script' /tmp/lane04-work-session.py"
echo "[WSL2] session driver staged at /tmp/lane04-work-session.py"

# --- launch QEMU (background) + drive the COM2 session -------------------
./tools/run-qemu-wsl2-kvm.sh --distro "$distro" --timeout "$timeout_s" \
<<<<<<< HEAD
    --memory "$memory_mib" \
=======
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
    --log "$serial_log" --com2-socket /tmp/lane04-com2.sock \
    > "$runner_log" 2>&1 &
runner_pid=$!

set +e
wsl -d "$distro" -- bash -c "
    rm -f /tmp/lane04-work-transcript.txt
    python3 /tmp/lane04-work-session.py \
        /tmp/lane04-com2.sock /tmp/lane04-work-transcript.txt \
        $(( timeout_s - 10 ))
"
session_rc=$?
set -e
echo "[SESSION] driver rc=$session_rc"

wait "$runner_pid" || true

wsl -d "$distro" -- bash -c 'cat /tmp/lane04-work-transcript.txt' \
    > "$transcript" 2>/dev/null || true

echo "[DONE] serial=$serial_log"
echo "[DONE] runner=$runner_log"
echo "[DONE] transcript=$transcript"
