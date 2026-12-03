#!/bin/bash
# ============================================================================
# CANONICAL: how to boot the native userland under TCG on this Windows host.
# ============================================================================
#
# WHY THIS EXISTS
#   `tools/run-userland-tcg.sh` is the single evidence entry point for the
#   Track U.7 userland surface, but on this box it cannot run from Git Bash:
#
#     * `command -v objcopy` is empty in MSYS (no binutils on PATH), and the
#       runner needs `objcopy -O binary` to turn the kernel ELF into
#       kernel.bin for the ESP;
#     * its OVMF discovery looks for /usr/share/OVMF/OVMF_CODE_4M.fd and
#       friends; the Windows QEMU ships the split pair under
#       "C:/Program Files/qemu/share/edk2-{x86_64-code,i386-vars}.fd", which
#       is not one of the searched paths, so it dies at
#       "OVMF firmware not found";
#     * its COM1 backend is a `-chardev pipe` pair of host FIFOs (`mkfifo`),
#       which is a POSIX-ism.
#
#   All three are satisfied by the Ubuntu WSL distribution on this host, which
#   also carries the pinned toolchain (nightly-2026-09-02 with the
#   x86_64-unknown-none and x86_64-unknown-uefi std targets and rust-src),
#   /usr/bin/objcopy, /usr/bin/qemu-system-x86_64 and /usr/share/OVMF/*.
#
# USAGE (from Windows Git Bash — note MSYS_NO_PATHCONV, the path must not be
# rewritten to C:/Program Files/Git/...):
#
#   MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- \
#       bash /mnt/c/Users/leo1l/Haze/repos/veridian-wt/n5-linuxbridge/kernel/logs/l5-run-boot-tcg.sh
#
#   Optional: pass runner flags straight through, e.g. `--skip-build` (the
#   second boot of an already-staged ESP is minutes cheaper) or `--e2e-vfs`.
#   From inside WSL it is just: bash <this script> [runner flags].
#
# WHAT IT DOES
#   * Takes BOTH shared-resource mutexes for the duration of the run —
#     .lck-build (cargo builds inside the runner) and .lck-qemu (the QEMU
#     process) — with a trap that releases them on any exit path.  The
#     stale .lck-qemu-manual is never touched.
#   * Runs the runner unmodified, with the assistant member skipped
#     (`--no-assistant`): its ~150k-word model staging leg dominates a TCG
#     boot and is irrelevant to native-path regression evidence.  `run ask`
#     then reports its typed assistant-absent leg — still honest evidence.
#   * Writes the serial log to kernel/logs/l5-decoder-boot.log plus the
#     runner's own sidecar kernel/logs/l5-decoder-boot.cmd.txt, then prints
#     the marker counts a reviewer checks.
#
# KNOWN-RED (not this script's business; tracked by the architect):
#   r_audit_shared::lexical_spine_recount / census_re_derived_at_pin_point /
#   findings_rows_present, r_shared_audit1::twin_const_parity /
#   recount_cells_merged_truth.
# ============================================================================
set -u

SELF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="${L5_REPO:-$(cd "$SELF_DIR/../.." && pwd)}"

# The mutexes live one level above the lane worktrees, shared by all lanes.
LOCKS="${L5_LOCKS:-$(cd "$REPO/.." && pwd)}"   # .../veridian-wt, shared

# The serial backend is a `-chardev pipe` pair of host FIFOs. FIFOs cannot
# live on this repo's drvfs mount (/mnt/c): mkfifo there is unreliable and a
# previous lane's leftovers show up as "File exists". So the runner works
# entirely inside the WSL filesystem and the finished serial log is copied
# into the repo afterwards.
# Which runner to drive. Default: the userland boot. Any runner that takes
# --log/--esp and speaks the COM1 pipe backend works (e.g.
# `L5_RUNNER=tools/run-r30-1-tcg.sh` for the SVM refusal leg).
RUNNER="${L5_RUNNER:-tools/run-userland-tcg.sh}"
SERIAL_DIR="${L5_SERIAL_DIR:-/tmp/l5-serial}"
LOG_REPO="${L5_BOOT_LOG:-$REPO/kernel/logs/l5-decoder-boot.log}"
LOG="$SERIAL_DIR/com1.log"
ESP="${L5_BOOT_ESP:-/tmp/l5-esp}"
mkdir -p "$SERIAL_DIR"

if [ ! -x "$REPO/$RUNNER" ]; then
    echo "l5-run-boot-tcg: $REPO has no executable $RUNNER" >&2
    echo "set L5_REPO=/path/to/repo to override" >&2
    exit 2
fi
if ! command -v qemu-system-x86_64 >/dev/null; then
    echo "l5-run-boot-tcg: qemu-system-x86_64 not on PATH." >&2
    echo "This script is meant to run INSIDE WSL (Ubuntu), not in Git Bash:" >&2
    echo "  MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash $SELF_DIR/$(basename "$0")" >&2
    exit 2
fi

# One runner at a time, even if a lane re-invokes this script: two
# concurrent runs share the FIFO base and die on "mkfifo: File exists".
if pgrep -f 'tools/run-.*-tcg.sh' >/dev/null 2>&1; then
    echo "l5-run-boot-tcg: another TCG runner is already alive on this box:" >&2
    pgrep -af 'tools/run-.*-tcg.sh' >&2
    exit 3
fi

held_build=0
held_qemu=0
release() {
    [ "$held_qemu" = 1 ] && rmdir "$LOCKS/.lck-qemu" 2>/dev/null
    [ "$held_build" = 1 ] && rmdir "$LOCKS/.lck-build" 2>/dev/null
}
trap release EXIT INT TERM

echo "# repo:   $REPO"
echo "# locks:  $LOCKS"
echo "# log:    $LOG_REPO (serial pipe base $LOG)"
echo "# esp:    $ESP"
echo "# runner: $RUNNER"
echo "# qemu:   $(qemu-system-x86_64 --version | head -n 1)"
echo

# QEMU slot first, build second: the QEMU mutex is the one a lane waits on
# for minutes, so taking it first never parks the (shorter) build mutex in a
# queue behind somebody else's boot. Both are released by the trap.
echo "== waiting for .lck-qemu"
while ! mkdir "$LOCKS/.lck-qemu" 2>/dev/null; do sleep 15; done
held_qemu=1
echo "== .lck-qemu held ($(date -u +%H:%M:%SZ))"
echo "== waiting for .lck-build"
while ! mkdir "$LOCKS/.lck-build" 2>/dev/null; do sleep 15; done
held_build=1
echo "== .lck-build held ($(date -u +%H:%M:%SZ))"

# The runner builds every manifest member itself; a cap keeps nine lanes'
# rustc instances from thrashing this box. Cargo reuses whatever the last
# lane already built.
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"

cd "$REPO" || exit 1
set +u
runner_args=(--log "$LOG" --esp "$ESP")
# The userland runner's assistant member dominates a TCG boot and is
# irrelevant to regression evidence; other runners take no such flag.
if [ "$RUNNER" = "tools/run-userland-tcg.sh" ]; then
    runner_args=(--no-assistant "${runner_args[@]}")
fi
"./$RUNNER" "${runner_args[@]}" "$@"
rc=$?
set -u

echo
echo "=== verdict (rc=$rc; the runner's designed success exit is 124 --"
echo "=== the scripted session ends by holding the prompt, not by quitting)"
# repeat=1 writes the serial stream to --log itself; bring it home.
mkdir -p "$(dirname "$LOG_REPO")"
if [ -f "$LOG" ]; then
    cp "$LOG" "$LOG_REPO"
    [ -f "${LOG%.log}.cmd.txt" ] && cp "${LOG%.log}.cmd.txt" "${LOG_REPO%.log}.cmd.txt"
fi
serial="$LOG_REPO"
if [ -f "$serial" ]; then
    echo "serial:             $serial"
    echo "prompt 'veridian> ': $(grep -ac 'veridian> ' "$serial" || true)"
    echo "[SHELL] prompt up:  $(grep -ac '\[SHELL\] prompt up' "$serial" || true)"
    echo "banner:             $(grep -ac 'VeridianOS' "$serial" || true)"
    echo "last 5 guest lines:"
    grep -a 'veridian> \|\[SHELL\]' "$serial" | tail -n 5
else
    echo "serial log missing at $serial" >&2
fi
echo "qemu still running: $(pgrep -f qemu-system 2>/dev/null | wc -l)"
exit "$rc"
