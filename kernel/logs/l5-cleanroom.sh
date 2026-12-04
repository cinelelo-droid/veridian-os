#!/bin/bash
# Clean-room criterion 7/8: cold build + documented boot, twice.
# Locks: .lck-qemu then .lck-build (documented order), bounded waits, logged.
set -u
ROOT=/mnt/c/Users/leo1l/Haze/repos/veridian-wt/n5-cleanroom
LOCKS=/mnt/c/Users/leo1l/Haze/repos/veridian-wt
WAITLOG=/tmp/clean-waits.log; : > "$WAITLOG"
SUM=/tmp/clean-summary.txt; : > "$SUM"
q=0; b=0
release() { [ "$b" = 1 ] && { rmdir "$LOCKS/.lck-build" 2>/dev/null; b=0; }; [ "$q" = 1 ] && { rmdir "$LOCKS/.lck-qemu" 2>/dev/null; q=0; }; }
trap release EXIT INT TERM

acquire() { # $1 = lock dir name
    local n=0
    until mkdir "$LOCKS/$1" 2>/dev/null; do
        n=$((n+1))
        if [ "$n" -gt 240 ]; then echo "$(date -u +%H:%M:%SZ) TIMEOUT waiting for $1 after $n attempts" >> "$WAITLOG"; return 1; fi
        [ $((n % 6)) -eq 1 ] && echo "$(date -u +%H:%M:%SZ) waiting for $1 (attempt $n)" >> "$WAITLOG"
        sleep 10
    done
    echo "$(date -u +%H:%M:%SZ) acquired $1 after $n wait(s)" >> "$WAITLOG"
    return 0
}

run_once() {
    local id="$1" rc start end qline build_s boot_s
    local target="/tmp/clean-target-$id" cold="yes"
    rm -rf "$target"
    [ -e "$target" ] && cold="no(could-not-remove)"
    export CARGO_TARGET_DIR="$target"
    acquire .lck-qemu || { echo "run=$id VERDICT=SKIP reason=qemu-mutex-busy" >> "$SUM"; return 9; }; q=1
    acquire .lck-build || { release; echo "run=$id VERDICT=SKIP reason=build-mutex-busy" >> "$SUM"; return 9; }; b=1
    start=$(date +%s)
    # GAP FOUND: the serial backend is a FIFO pair derived from --log
    # (${log_path%.log}.com1), and drvfs (/mnt/c) cannot create FIFOs — the
    # documented example writes --log into kernel/logs/, which fails on WSL
    # with "mkfifo: Operation not supported". Keep the FIFO base on the Linux
    # filesystem; copy the artifacts into the worktree afterwards.
    ( cd "$ROOT" && tools/run-userland-tcg.sh --no-assistant \
        --log "/tmp/clean$id.log" --esp "/tmp/clean-esp-$id" ) 2>&1 \
      | while IFS= read -r l; do printf '%s %s\n' "$(date +%s)" "$l"; done > "/tmp/clean-run-$id.out"
    rc=${PIPESTATUS[0]}
    end=$(date +%s)
    release
    qline=$(grep -m1 '\[QEMU\] iteration 1' "/tmp/clean-run-$id.out" | cut -d' ' -f1)
    if [ -n "${qline:-}" ]; then build_s=$((qline - start)); boot_s=$((end - qline)); else build_s=$((end - start)); boot_s=0; fi
    {
        echo "run=$id rc=$rc wall_s=$((end - start)) build_s=$build_s boot_s=$boot_s cold_target=$target"
        echo "run=$id cold_before_build=$cold target=$target"
    } >> "$SUM"
    mkdir -p "$ROOT/kernel/logs"
    [ -f "/tmp/clean$id.log" ] && cp "/tmp/clean$id.log" "$ROOT/kernel/logs/clean$id.log"
    [ -f "/tmp/clean$id.cmd.txt" ] && cp "/tmp/clean$id.cmd.txt" "$ROOT/kernel/logs/clean$id.cmd.txt"
    local serial="/tmp/clean$id.log"
    if [ -f "$serial" ]; then
        grep -ao '\[SHELL\] cmd=[a-z]*' "$serial" | sed 's/.*cmd=//' > "/tmp/clean-chain-$id.txt"
        printf 'run=%s chain_len=%s prompts=%s prompt_up=%s\n' "$id" \
            "$(wc -l < "/tmp/clean-chain-$id.txt")" \
            "$(grep -ac 'veridian> ' "$serial")" \
            "$(grep -ac '\[SHELL\] prompt up' "$serial")" >> "$SUM"
        printf 'run=%s chain=' "$id" >> "$SUM"
        paste -sd' ' "/tmp/clean-chain-$id.txt" >> "$SUM"
    else
        echo "run=$id no-serial-log" >> "$SUM"
    fi
    local side="$ROOT/kernel/logs/clean$id.cmd.txt"
    if [ -f "$side" ]; then
        grep -a '^image_\|^timestamp_start\|^features=' "$side" >> "$SUM"
    else
        echo "run=$id no-sidecar" >> "$SUM"
    fi
    echo "---" >> "$SUM"
}

run_once 1
run_once 2
echo "DONE" >> "$SUM"
