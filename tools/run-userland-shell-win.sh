#!/usr/bin/env bash
# run-userland-shell-win.sh — Windows-native (MSYS) boot-to-prompt run of
# the Track-U userland image, for hosts where tools/run-userland-tcg.sh's
# COM1 leg cannot run: that runner pairs the guest UART to a POSIX FIFO
# pair (`-chardev pipe`), and native win32 QEMU cannot open MSYS FIFOs.
#
# Everything up to QEMU is the documented runner's own path — this script
# calls `tools/run-userland-tcg.sh --stage-only`, which builds the
# bootloader/kernel/init plus every `manifest/userland.toml` member and
# stages the ESP + initramfs + D1 disk exactly as the Linux run does.
# Only the transport differs: COM1 rides a TCP `-chardev socket`, and
# tools/qemu-serial-drive.py injects each command after the previous
# `veridian> ` prompt is on the wire (prompt-gated, never wall-clock) and
# appends the guest's TX verbatim to --log.
#
# Prerequisites on the host (checked below):
#   * target/ovmf/OVMF_CODE.fd + target/ovmf/OVMF_VARS.fd, copied from the
#     QEMU install (do not modify the originals):
#       cp "/c/Program Files/qemu/share/edk2-x86_64-code.fd" target/ovmf/OVMF_CODE.fd
#       cp "/c/Program Files/qemu/share/edk2-i386-vars.fd"  target/ovmf/OVMF_VARS.fd
#   * llvm-objcopy from the pinned toolchain's llvm-tools-preview bin dir
#     (rustup does not put it on PATH; this script adds it).
#   * QEMU at $QEMU_BIN or the Windows default below.
#
# Usage:
#   tools/run-userland-shell-win.sh --stage --tag run5 \
#       --commands $'help\nls\ncat hello.txt\nps\nquit'
#   tools/run-userland-shell-win.sh --tag rerun            # staged image
#   tools/run-userland-shell-win.sh --interactive          # stdin IS the session
#
# --interactive attaches this terminal's stdin/stdout to COM1: no command
# list exists, the guest's own line discipline takes the bytes, and the
# transcript lands in --log. Detach with EOF (Ctrl-D) on a pipe or Ctrl-]
# on a tty. The evidence is an OPERATOR OVER A PIPE/TTY -- not a claim of a
# human at a physical keyboard.
#
# Exit codes: 0 session completed, 2 timeout, 1 driver/setup failure.
set -uo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

tag="run"
do_stage=0
interactive=0
esp="target/esp"
disk="target/lane01/u7_d1.img"
log=""
commands=""
timeout_s=900
extra=()

die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --stage) do_stage=1; shift ;;
        --tag) tag="${2:?}"; shift 2 ;;
        --esp) esp="${2:?}"; shift 2 ;;
        --disk) disk="${2:?}"; shift 2 ;;
        --log) log="${2:?}"; shift 2 ;;
        --commands) commands="${2:?}"; shift 2 ;;
        --interactive) interactive=1; shift ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --ovmf-dir) OVMF_DIR="${2:?}"; export OVMF_DIR; shift 2 ;;
        --kick-marker) extra+=(--kick-marker "${2:?}"); shift 2 ;;
        --operator-port) extra+=(--operator-port "${2:?}"); shift 2 ;;
         -h|--help) sed -n '2,40p' "${BASH_SOURCE[0]}"; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

# The pinned toolchain's llvm-objcopy (the runner needs it; rustup keeps it
# out of PATH).
sysroot="$(rustc --print sysroot 2>/dev/null || true)"
llvm_bin="$sysroot/lib/rustlib/x86_64-pc-windows-msvc/bin"
[[ -d "$llvm_bin" ]] && export PATH="$llvm_bin:$PATH"
command -v llvm-objcopy >/dev/null || command -v objcopy >/dev/null \
    || die "llvm-objcopy not found (rustup component add llvm-tools-preview)"

# QEMU: $QEMU_BIN, else the Windows default install.
qemu_bin="${QEMU_BIN:-/c/Program Files/qemu/qemu-system-x86_64.exe}"
[[ -x "$qemu_bin" ]] || command -v qemu-system-x86_64 >/dev/null \
    || die "qemu-system-x86_64 not found (set QEMU_BIN)"

ovmf_dir="${OVMF_DIR:-$project_root/target/ovmf}"
[[ -f "$ovmf_dir/OVMF_CODE.fd" && -f "$ovmf_dir/OVMF_VARS.fd" ]] \
    || die "OVMF pair missing under $ovmf_dir (see this script's header)"

[[ -n "$log" ]] || log="kernel/logs/lane01/lane01-${tag}-serial.log"
mkdir -p "$(dirname "$log")"

if [[ "$do_stage" -eq 1 ]]; then
    # MANDATORY resource protocol: one compile at a time across the lanes
    # sharing this host. The runner does not take the lock itself.
    build_lock="${VERIDIAN_BUILD_LOCK:-$project_root/../.lck-build}"
    while ! mkdir "$build_lock" 2>/dev/null; do sleep 5; done
    build_lock_held=1
    echo "[run] build lock acquired: $build_lock"
    # The runner's own build+stage half. Its qemu-binary presence check is
    # satisfied by a shim so a stage-only host needs no QEMU on PATH.
    shim_dir="$(mktemp -d)"
    printf '#!/usr/bin/env bash\nexec "%s" "$@"\n' "$qemu_bin" > "$shim_dir/qemu-system-x86_64"
    chmod +x "$shim_dir/qemu-system-x86_64"
    PATH="$shim_dir:$PATH" bash tools/run-userland-tcg.sh \
        --log "kernel/logs/lane01/stage.log" --esp "$esp" --stage-only
    stage_rc=$?
    rm -rf "$shim_dir"
    rmdir "$build_lock" 2>/dev/null
    build_lock_held=0
    [[ "$stage_rc" -eq 0 ]] || die "staging failed rc=$stage_rc (see kernel/logs/lane01/stage.log)"
    # --stage-only writes the D1 image under /tmp; pin a stable copy.
    latest_disk="$(ls -t /tmp/u7-disks/u7_d1.*.img 2>/dev/null | head -n1)"
    if [[ -n "$latest_disk" ]]; then
        mkdir -p "$(dirname "$disk")"
        cp "$latest_disk" "$disk"
    fi
fi

[[ -d "$esp/EFI/veridian" ]] || die "no staged ESP at $esp (run with --stage)"
[[ -f "$disk" ]] || die "no D1 disk at $disk (run with --stage)"

echo "[run] tag=$tag esp=$esp disk=$disk log=$log"

# MANDATORY resource protocol: one QEMU at a time across the lanes that
# share this host (the lock lives beside the worktrees, not in the repo).
lock_dir="${VERIDIAN_QEMU_LOCK:-$project_root/../.lck-qemu}"
while ! mkdir "$lock_dir" 2>/dev/null; do sleep 5; done
cleanup() {
    rmdir "$lock_dir" 2>/dev/null
    [[ "${build_lock_held:-0}" -eq 1 ]] && rmdir "$build_lock" 2>/dev/null
    return 0
}
trap cleanup EXIT
echo "[run] qemu lock acquired: $lock_dir"

driver_args=(--esp "$esp" --disk "$disk"
    --ovmf-code "$ovmf_dir/OVMF_CODE.fd" --ovmf-vars "$ovmf_dir/OVMF_VARS.fd"
    --log "$log" --funcs-log "${log%.log}.driver.txt" --qemu "$qemu_bin")
if [[ "$interactive" -eq 1 ]]; then
    # No command list: the host's stdin IS the session (a person, or an
    # operator feeding a pipe -- the log records which, see the driver).
    driver_args+=(--interactive --timeout "$timeout_s")
else
    driver_args+=(--commands "${commands:-help
ls
cat hello.txt
ps
quit}" --timeout "$timeout_s")
fi

python3 tools/qemu-serial-drive.py "${driver_args[@]}" "${extra[@]}"
rc=$?
echo "[run] driver exit=$rc log=$log"
exit "$rc"
