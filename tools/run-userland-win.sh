#!/usr/bin/env bash
# run-userland-win.sh — THE one-command VeridianOS boot on a Windows/MSYS host.
#
#   tools/run-userland-win.sh --log kernel/logs/lane06/run1.log
#
# It is the Windows counterpart of tools/run-userland-tcg.sh (which cannot
# run here: POSIX COM1 FIFOs, /usr/share/OVMF, and POSIX paths handed to a
# native Windows qemu-system-x86_64.exe that cannot open them). Same device
# model, same manifest, same image — different host plumbing:
#
#   1. build bootloader (x86_64-unknown-uefi) + kernel + init
#      (x86_64-unknown-none) + every manifest/userland.toml member,
#      assemble the ESP and the VRD1FS D1 disk, copy the QEMU-shipped
#      OVMF pair (edk2-x86_64-code.fd / edk2-i386-vars.fd) into
#      <out>/ovmf  [tools/build-image-win.sh]
#   2. boot headless under -accel tcg -cpu max -machine q35 with
#      intel-iommu, virtio-blk-pci and COM1 on a TCP chardev, draining
#      the guest's TX byte-exactly into --log  [tools/qemu-boot-win.py]
#   3. write <log>.stages.txt (ordered stage table + ceiling) and
#      <log>.cmd.txt (exact command line, firmware files, image hashes,
#      timings), and exit 0 only when the ceiling marker was observed.
#
# Options:
#   --log PATH            Serial log base (required; one file per run)
#   --repeats N           Boot the SAME image N times (default: 1). Each
#                         run writes <log-base>.runN.log plus sidecars.
#   --timeout SECONDS     Per-run wall-clock ceiling (default: 240)
#   --boot-wait SECONDS   Keep draining after the ceiling marker (default: 0)
#   --stall-window SEC    Stop a run after N s with no serial byte (0 = wait
#                         out --timeout; default 30)
#   --commands "a;b"      Inject lines after successive `veridian> ` prompts
#   --out DIR             Image root (default: target/win-image)
#   --no-assistant        Build/boot the profile without the optional
#                         assistant member + model.gguf
#   --skip-build          Reuse the ESP/disk already staged in --out
#   --memory MiB          QEMU RAM (default: 256); --smp is pinned to 1 (TCG)
#   --features F          Kernel features (default: build-image-win.sh default)
#   --debug               Debug kernel/init build
#   --keep-going          Do not stop the repeat loop on a non-zero run
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

log_base=""
repeats=1
timeout_s=240
boot_wait=0
stall_window=30
commands=""
out_dir="target/win-image"
no_assistant=0
skip_build=0
memory=256
features=""
debug=0
keep_going=0

usage() { sed -n '2,40p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --log) log_base="${2:?}"; shift 2 ;;
        --repeats) repeats="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --boot-wait) boot_wait="${2:?}"; shift 2 ;;
        --stall-window) stall_window="${2:?}"; shift 2 ;;
        --commands) commands="${2:?}"; shift 2 ;;
        --out) out_dir="${2:?}"; shift 2 ;;
        --no-assistant) no_assistant=1; shift ;;
        --skip-build) skip_build=1; shift ;;
        --memory) memory="${2:?}"; shift 2 ;;
        --features) features="${2:?}"; shift 2 ;;
        --debug) debug=1; shift ;;
        --keep-going) keep_going=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "[ERROR] unknown argument: $1" >&2; exit 1 ;;
    esac
done

[[ -n "$log_base" ]] || { echo "[ERROR] --log is required" >&2; exit 1; }
mkdir -p "$(dirname "$log_base")"

build_args=(--out "$out_dir")
[[ "$no_assistant" -eq 1 ]] && build_args+=(--no-assistant)
[[ "$skip_build" -eq 1 ]] && build_args+=(--skip-build)
[[ "$debug" -eq 1 ]] && build_args+=(--debug)
[[ -n "$features" ]] && build_args+=(--features "$features")

echo "== VeridianOS Windows boot: build =="
bash tools/build-image-win.sh "${build_args[@]}"

boot_args=(--image-root "$out_dir" --timeout "$timeout_s" --memory "$memory" --boot-wait "$boot_wait" --stall-window "$stall_window")
[[ "$no_assistant" -eq 1 ]] && boot_args+=(--no-assistant)
if [[ -n "$commands" ]]; then
    IFS=';' read -r -a cmds <<< "$commands"
    for c in "${cmds[@]}"; do
        [[ -n "$c" ]] && boot_args+=(--command "$c")
    done
fi

status_all=0
for ((i = 1; i <= repeats; i++)); do
    if [[ "$repeats" -eq 1 ]]; then
        run_log="$log_base"
    else
        run_log="${log_base%.log}.run${i}.log"
    fi
    # The QEMU lock is taken per run so other lanes can interleave.
    lk=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-qemu
    while ! mkdir "$lk" 2>/dev/null; do sleep 5; done
    echo "== VeridianOS Windows boot: run $i/$repeats -> $run_log =="
    set +e
    python3 tools/qemu-boot-win.py "${boot_args[@]}" --log "$run_log"
    st=$?
    set -e
    rmdir "$lk" 2>/dev/null || true
    echo "[RUN $i] exit=$st log=$run_log stages=$run_log.stages.txt"
    [[ "$st" -ne 0 ]] && status_all=$st
    if [[ "$st" -ne 0 && "$keep_going" -eq 0 ]]; then
        echo "[RUN $i] stopping repeat loop (use --keep-going to continue)"
        break
    fi
done

exit "$status_all"
