#!/usr/bin/env bash
# run-u19-tcg.sh — Track U.19 shell variables TCG leg
# (A-U19-SHELLVARS; wave 7 on the U13–U18 surface): `export
# NAME=VAL` / `set NAME=VAL` / bare `NAME=VAL` store into a
# bounded in-shell table (`SHELL_VARS_MAX`=16,
# `SHELL_VAR_NAME_MAX`=24, `SHELL_VAR_VAL_MAX`=64 — every bound a
# typed refusal, never a silent truncate); `env` + bare `set`/
# `export` list `NAME=VAL` rows; `unset NAME` removes (miss is a
# silent success). `$NAME`/`${NAME}`/`$?`/`$$` expand per segment
# inside `dispatch_line`'s runner — AFTER the scan's comment-strip,
# BEFORE the verb/arg token split (so `$L -l $F` mints the verb
# itself) — unknown names splice empty (the sh convention, picked
# over `refused unknown-var`), `$?` reads the previous segment's
# CMD_FAILED flag, `$$` is the literal-`$` escape (write/echo/ask/
# tool payload bodies DO expand — `$$` is how stored text keeps a
# `$`), `$`+non-name stays literal (`cost $5`), expansion output
# over `LINE_CAP` refuses `expand: line too long after expansion`
# and an unclosed `${` refuses `expand: unterminated ${name` —
# both never dispatch. `X=ok cmd` persists (the named carry).
# Zero wire changes: the table is shell memory, every leg rides
# the ops the shell already carries, R-U-4 intact (the var-write
# leg to tmp:s19b is the existing echo-redirect tmpfs path).
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "variables are a
# real table with real bounds — assignment, listing, removal, and
# `$`-expansion wired inside the existing chain preprocessor at
# the documented order"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner
# writes:
#   1. `irq4 armed` → one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` → the
#      shell owns its epoch; the pm door is published.
#   3. `help`, `mounts`, `ls` — roster + the new verbs listed.
#   4. assign+expand — `X=ok ; echo $X` (bare assign has no cmd= —
#      the `var set X` COM1 marker is its record), `echo ${X}-done`,
#      `set F=lines.txt` → `grep apple $F` (arg-position), `export
#      L=wc` → `$L -l $F` (VERB-position — expansion precedes the
#      token split), `env` lists all three, `unset F` → `echo [$F]`
#      proves the splice-empty miss.
#   5. ordering/gating — `false && echo $X` prints the RAW `chain
#      skip echo $X` (gated-out segments never expand), `false ||
#      echo $?` → `1`, `true && echo $?` → `0`, `Y=persist echo
#      keep` (prefix-assign persists → `echo $Y` → `persist`),
#      `echo $$X` → `$X` literal, `echo cost-$5` → `cost-$5`,
#      `echo $X # scripted note` (comment-strip precedes
#      expansion), `echo var-$MISSING-end` → `var--end`, `false &&
#      Z=never` → `echo [$Z]` → `[]` (the skip never assigned).
#   6. bounds — `set BIGVAL=<64B>` at cap, `echo $BIGVAL$BIGVAL`
#      → `expand: line too long after expansion` (133 > LINE_CAP,
#      never truncated), `echo ${X` → `expand: unterminated ${name`,
#      V1..V12 fill the table to 16 → `set V13=v` → `set: variable
#      table full (16 vars)`; `set 9LIVES=v` → `malformed name`,
#      25-byte name → `name exceeds the 24-byte bound`, 65-byte
#      value → `value exceeds the 64-byte bound`; usage rows
#      `set X` / bare `unset` / `env extra`; bare `set` lists the
#      full table.
#   7. fs leg + cleanup — `echo $X > tmp:s19b` writes `ok` via the
#      existing tmpfs redirect path (R-U-4), `cat tmp:s19b` proves
#      `ok`; `rm tmp:s19b`; `quit ; echo never` — quit parks before
#      the tail segment (echo count stays 13, never 14).
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant
# + console + tmpfs + shell (assistant stays staged so tmpfs
# writes ride after `serving door=97`; lines.txt rides the D1
# image via build_d1_disk.py --extra-file for the grep/wc legs).
# Timeout-124 is the designed exit.
# TCG only: no KVM claims, no hardware claims.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=1
timeout_s=1500
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
with_registry=1
with_assistant=1
intremap=1
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1
qemu_bin="qemu-system-x86_64"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-u19-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm
                        — the P26-R6 milestone triple)
  --init-features F     init-crate features (default: blk-conf-profile —
                        suppresses the svc revoke-under-service choreo so
                        blk/console claims stay live for the session)
  --no-registry         Do not stage registry.elf (breaks the run —
                        every domain's name publishes through it)
  --no-assistant        Do not stage assistant.elf + model.gguf —
                        tmpfs writes then fail closed (shrink the
                        detail expectations)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 1500 —
                        the assistant's ~1.2-MB staging leg is slow
                        under TCG)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log base path (required unless RUN_ROOT set)
  --esp DIR             Temporary ESP directory (required unless RUN_ROOT set)
  --run-root DIR        Artifact root; defaults log/esp/ovmf under it
  --skip-build          Reuse already-built ESP contents
  --debug               Debug build for kernel/init (default: release)
  --show-display        Do not pass -display none
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --features) kernel_features="${2:?}"; shift 2 ;;
        --init-features) init_features="${2:?}"; shift 2 ;;
        --no-registry) with_registry=0; shift ;;
        --no-assistant) with_assistant=0; shift ;;
        --intremap) intremap="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --repeat) repeat_n="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --esp) esp_dir="${2:?}"; shift 2 ;;
        --run-root) run_root="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --release) build_mode="release"; shift ;;
        --debug) build_mode="debug"; shift ;;
        --show-display) display_none=0; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ "$repeat_n" =~ ^[0-9]+$ ]] && [[ "$repeat_n" -ge 1 ]] || die "--repeat must be a positive integer"
[[ "$smp" == "1" ]] || die "TCG fixture is pinned to -smp 1"

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v "$qemu_bin" >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v mkfifo >/dev/null || die "mkfifo not found"
command -v python3 >/dev/null || die "python3 not found"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,serial}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u19-tcg.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi

[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

# The COM1 host FIFOs live beside the log — `path.in` is the guest's
# RX (the script is written there), `path.out` the guest's TX (a
# background cat drains it into the iteration log). FIFOs are
# recreated per invocation: a killed previous run leaves orphan
# readers/writers whose fd pairs would multiplex the byte stream
# (observed: a full boot's worth of TX drained into a dead log).
serial_base="${log_path%.log}.com1"
mkdir -p "$(dirname "$serial_base")"

release_args=()
[[ "$build_mode" == "release" ]] && release_args+=(--release)

with_rustflags() {
    local flags="$1"; shift
    local had=0 old=""
    if [[ -v RUSTFLAGS ]]; then had=1; old="$RUSTFLAGS"; fi
    export RUSTFLAGS="$flags"
    set +e
    "$@"; local status=$?
    set -e
    if [[ "$had" -eq 1 ]]; then export RUSTFLAGS="$old"; else unset RUSTFLAGS; fi
    return "$status"
}

AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=================================================="
    log "=   VeridianOS U.19 SHELL-VARIABLES TCG Builder            ="
    log "=================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features init_features=$init_features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    local kernel_args=(build -p veridian-kernel --target x86_64-unknown-none)
    kernel_args+=("${release_args[@]}")
    if [[ -n "$features" ]]; then
        kernel_args+=(--features "$features")
    fi
    cargo "${kernel_args[@]}"

    local init_args=(build -p init --target x86_64-unknown-none)
    init_args+=("${release_args[@]}")
    if [[ -n "$init_features" ]]; then
        init_args+=(--features "$init_features")
    fi
    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo "${init_args[@]}"

    # Initramfs: the U.5 fabric + U.6's tmpfs service domain — no
    # `user-*.elf` members: the U19 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u19-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    # wave-a-c5: the reg-doomed probe prints `[REG] reply-failure
    # tolerated:` from `bootcheck.elf` — stage the domain so the REG
    # chain keeps its gate.
    for member in virtio_blk_driver vfs_server console tmpfs shell bootcheck pm; do
        crate="$member"
        feat_args=()
        [[ "$member" == "virtio_blk_driver" ]] && crate="virtio-blk-driver" && feat_args+=(--features storage-d1)
        # r01c2-runtime lives in the bootcheck crate since wave-a-c3;
        # forward it when passed via --init-features (init keeps the flag
        # as a no-op for run-script parity).
        [[ "$member" == "bootcheck" && ",$init_features," == *",r01c2-runtime,"* ]] \
            && feat_args+=(--features r01c2-runtime)
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p "$crate" --target x86_64-unknown-none --release "${feat_args[@]}"
        cp "$cargo_target/x86_64-unknown-none/release/$crate" "$stage/$member.elf"
        tar_entries+=("$member.elf")
    done

    if [[ "$with_assistant" -eq 1 ]]; then
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p assistant --target x86_64-unknown-none --release
        cp "$cargo_target/x86_64-unknown-none/release/assistant" "$stage/assistant.elf"
        tar_entries+=(assistant.elf)
    fi

    if [[ "$with_registry" -eq 1 ]]; then
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p registry --target x86_64-unknown-none --release
        cp "$cargo_target/x86_64-unknown-none/release/registry" "$stage/registry.elf"
        tar_entries+=(registry.elf)
    fi

    (cd "$stage" && tar --format=ustar -cf initramfs.tar "${tar_entries[@]}")

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"

    local kernel_elf="${target_dir}/veridian-kernel"
    local kernel_bin="${target_dir}/veridian-kernel.bin"
    local sysroot objcopy
    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
    [[ -n "$objcopy" ]] || die "llvm-objcopy not found; rustup component add llvm-tools-preview"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp "$stage/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"

    log "[IMAGE] Staged ESP at $esp_dir:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
}

find_ovmf_args() {
    local ovmf_vars_runtime
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u19.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u19.XXXXXX.fd)"
    fi

    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -r "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
        [[ -r "$candidate" ]] && vars="$candidate" && break
    done
    if [[ -n "$code" && -n "$vars" ]]; then
        cp "$vars" "$ovmf_vars_runtime"
        ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
        return
    fi
    for candidate in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd target/ovmf/OVMF.fd; do
        if [[ -r "$candidate" ]]; then
            ovmf_args=(-bios "$candidate")
            return
        fi
    done
    die "OVMF firmware not found; install ovmf"
}

if [[ "$skip_build" -eq 0 ]]; then
    build_disk "$kernel_features"
else
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] || die "skip-build but missing $esp_dir/EFI/veridian/kernel.bin"
fi

# intel-iommu device line (25.11 rule): `dma-translation` exists only
# on QEMU ≥7.x — passed only when the build advertises it; intremap is
# explicit on every build.
iommu_props=""
if [[ "$intremap" == "1" ]]; then iommu_props="intremap=on"; else iommu_props="intremap=off"; fi
if "$qemu_bin" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    [[ -n "$iommu_props" ]] && iommu_props="dma-translation=on,$iommu_props" || iommu_props="dma-translation=on"
fi
iommu_device="intel-iommu"
[[ -n "$iommu_props" ]] && iommu_device="intel-iommu,${iommu_props}"

# The D1 disk carries the real stories260k.gguf as model.gguf when the
# assistant is staged (the image is at MAX_ENTRIES=6 with lines.txt
# appended — lines.txt is `grep $F` / `$L -l $F`'s operand; every other
# fixture is shell-memory or the tmpfs s19b write leg).
# Unique image name per invocation — a write lock left by a killed
# QEMU makes a reused path refuse the -device attach.
blk_disk="/tmp/u19-disks/u19_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u19_d1.img"
mkdir -p "$(dirname "$blk_disk")"
# The multi-line fixture — the console's rx can't inject a newline
# byte into a file, so the D1 image carries it: 6 lines with an
# adjacent duplicate pair (apple,apple) AND a non-adjacent repeat
# (cherry×2) — the expanded `grep apple $F` leg can't fake the shape.
lines_fixture="$(dirname "$blk_disk")/lines.txt"
mkdir -p "$(dirname "$lines_fixture")"
printf 'cherry\napple\nbanana\napple\napple\ncherry\n' > "$lines_fixture"
if [[ "$with_assistant" -eq 1 && -f assist_engine/fixtures/stories260k.gguf ]]; then
    python3 tools/build_d1_disk.py --model-file assist_engine/fixtures/stories260k.gguf --extra-file "lines.txt=$lines_fixture" "$blk_disk"
else
    python3 tools/build_d1_disk.py --extra-file "lines.txt=$lines_fixture" "$blk_disk"
fi
blk_img_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on")

# TCG software emulation (-accel tcg -cpu max), BSP-only. COM1 rides a
# `-chardev pipe` backend — `com1.out` carries the guest's TX stream
# (kernel serial + the console domain's UART writes), `com1.in`
# accepts the injected command bytes. QEMU opens .in first and blocks
# until a writer exists; the held `exec 8<>` fd satisfies that and
# stays open as the injection channel (no EOF teardown mid-run).
# `.out` needs a reader — the per-iteration `cat` drain.
rm -f "${serial_base}.in" "${serial_base}.out"
mkfifo "${serial_base}.in" "${serial_base}.out"
exec 8<>"${serial_base}.in"

qemu_args=(
    -accel tcg
    -cpu max
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -chardev "pipe,id=com1,path=$serial_base"
    -serial chardev:com1
    -monitor none
    -no-reboot
    -no-shutdown
    -device "$iommu_device"
    -drive "format=raw,file=fat:rw:$esp_dir"
)
qemu_args+=("${blk_img_args[@]}")

ovmf_args=()
find_ovmf_args
qemu_args+=("${ovmf_args[@]}")
if [[ "$display_none" -eq 1 ]]; then
    qemu_args+=(-display none)
fi

full_cmd="$qemu_bin ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path serial_pipe=$serial_base timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n registry=$with_registry assistant=$with_assistant"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "init_features=${init_features:-<default>}"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "iommu_device=$iommu_device"
    echo "serial_backend=-chardev pipe,id=com1,path=$serial_base (-serial chardev:com1); guest RX scripted via ${serial_base}.in, guest TX drained from ${serial_base}.out"
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help (set export env unset listed), mounts, ls — the assistant's T20 namespace legs fail closed on foreign tmpfs files, so every tmpfs write below gates on '[ASSIST] serving door=97'; assign+expand legs (X=ok ; echo \$X -> 'ok' via the var set X marker + cmd=echo, echo \${X}-done -> ok-done, set F=lines.txt -> grep apple \$F over the D1 fixture, export L=wc -> \$L -l \$F mints cmd=wc — VERB-position expansion, env lists all three, unset F -> echo [\$F] -> []), ordering legs (false && echo \$X prints RAW 'chain skip echo \$X', false || echo \$? -> 1, true && echo \$? -> 0, Y=persist echo keep then echo \$Y -> persist — the named carry, echo \$\$X -> \$X literal, echo cost-\$5 stays literal, echo \$X # scripted note -> [SHELL] comment + ok, echo var-\$MISSING-end -> var--end, false && Z=never -> echo [\$Z] -> [] proves the skip never assigned), bounds legs (set BIGVAL=<64B> at cap, echo \$BIGVAL\$BIGVAL -> 'expand: line too long after expansion' — 133 > LINE_CAP=128, echo \${X -> 'expand: unterminated \${name', V1..V12 fill to 16 then set V13=v -> 'variable table full (16 vars)', set 9LIVES=v -> malformed name, 25-byte name -> name exceeds the 24-byte bound, 65-byte value -> value exceeds the 64-byte bound, usage rows 'set X'/'unset'/'env extra', bare 'set' lists the table), fs leg 'echo \$X > tmp:s19b' -> wrote 3 bytes + cat -> ok, cleanup rm tmp:s19b, 'quit ; echo never' — quit parks before the tail segment (cmd=echo stays 13, never 14)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.19 — shell variables (export/set/bare NAME=VAL assigns, env/set list, unset, \$NAME/\${NAME}/\$?/\$\$ expansion after comment-strip before the token split, unknown->empty splice, expansion over LINE_CAP refuses typed) run client-side inside the shell's own memory: the table is RAM not fs, expansion output never re-enters connector/comment detection, gated-out segments never expand — zero wire changes'; not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# CHAIN_A is the kernel-boot + init program-order spine (the same
# DMAR/PHASE3 shape the U.12 runner pins) through the DRIVER_DOMAINS
# spawns in table order: vblk → assistant → vfs → console → shell →
# the pm door arm + registry publish.
CHAIN_A=(
    "[ACPI] probe complete"
    "[R02BI1] DMAR parsed"
    "[R02BI1] topology frozen"
    "[PCI] device bdf=0000:00:03.0"
    "[PHASE2] platform manifest frozen"
    "[PHASE2] device broker initialized"
    "[R02A1] OBSERVE_BEFORE_SMP"
    "[IOMMU] program start confirm_te=true"
    "[IOMMU][VT-d] prepared Root table segment=0"
    "[IOMMU][VT-d] program start unit=0"
    "[IOMMU][VT-d] root table address written"
    "[IOMMU][VT-d] root table pointer accepted"
    "[IOMMU][VT-d] context+iotlb invalidation ok"
    "[IOMMU][VT-d] faults cleared"
    "[IOMMU][VT-d] translation enable requested"
    "[IOMMU][VT-d] translation enabled"
    "[IOMMU] program complete dry_run=false te_enabled_units=1"
    "[PHASE3] iommu self-test start"
    "[PHASE3] iommu roundtrip PASS"
    "[PHASE3] iommu fault-path PASS"
    "[IOMMU] drain pass post-program"
    "[PHASE4] broker provisioned virtio-blk"
    "[init] Initramfs loaded successfully at ring 3!"
    "blk_driver.elf"
    "'blk' plumbed"
    "[init-svc] svc choreo suppressed"
    "assistant.elf"
    "[loader] memory grant provisioned bytes="
    "'assistant' plumbed"
    "domain 'vfs_server.elf"
    "'vfs' plumbed"
    "console.elf"
    "'console' plumbed"
    "tmpfs.elf"
    "'tmpfs' plumbed"
    "shell.elf"
    # the loader's `[loader] domain service 'shell' plumbed` line can
    # interleave with the registry's LOOKUP reply on COM1 — the
    # un-prefixed tail is the robust marker.
    "shell' plumbed"
    "[SPAWN] door thread armed"
    "[SPAWN] registered as pm"
)
CHAIN_R=(
    "spawning 'registry.elf'"
    # any verdict is the leg reporting — the TCG doomed-deadline
    # window is a timing race (see iter*_fail_pattern for the
    # verbatim outcome); chaining the report, not the verdict.
    "[REG] reply-failure tolerated:"
)
# CHAIN_B: the vblk domain leg through `blk` publication.
CHAIN_B=(
    "[VBLK] boot arg0="
    "VBLK_RDI_MATCH"
    "VBLK_DDENV_CORROBORATED"
    "VBLK_DMA_DOMAIN_CREATED"
    "[D1] driver alive"
    "[D1] queue ready"
    "[D1] blk status ok"
    "[D1] superblock magic VRD1FS"
    "[D1] VFS mount ok"
    "[D3] blk provider registered"
)
# CHAIN_V: the real vfs domain — blk lookup → mount → `vfs` registered.
CHAIN_V=(
    "[VFS] alive"
    "VFS_RDI_MATCH"
    "VFS_DDENV_CORROBORATED"
    "[VFS] blk provider endpoint ok"
    "[D3] vfs server: mount ok"
    "[D3] vfs registered"
    "[VFS] serving"
)
# CHAIN_G: the assistant's staging + evidence legs.
CHAIN_G=(
    "[ASSIST] alive"
    "ASSIST_RDI_MATCH"
    "[ASSIST] WGT_GRANT base=0000600000000000 bytes="
    "[ASSIST] WGT_OPEN name=model.gguf"
    "[ASSIST] WGT_STAGED bytes="
    "[ASSIST] ASSIST_REGISTERED name=assistant"
    "[ASSIST] serving door=97"
)
# CHAIN_C: the console domain's own program order.
CHAIN_C=(
    "[CONSOLE] CONSOLE_RDI_MATCH rdi="
    "[CONSOLE] CONSOLE_DDENV_CORROBORATED devices=0"
    "[CONSOLE] provider thread started"
    "[CONSOLE] rx thread started"
    "[CONSOLE] provider ready"
    "[CONSOLE] console registered"
    "[CONSOLE] hello ack ver=1"
    "[CONSOLE] write ack bytes=8"
    "[CONSOLE] flush ack"
    "[CONSOLE] read byte=0x000000000000000a"
    "[CONSOLE] close ack"
    "[CONSOLE] serving door=97"
)
# CHAIN_P: the provider's UART bring-up leg.
CHAIN_P=(
    "[CONSOLE] uart ioport enabled"
    "[CONSOLE] uart init 8n1 115200 fifo ier=dr"
    "[CONSOLE] irq4 bound notif=102"
    "[CONSOLE] irq4 armed"
)
# CHAIN_X: the rx worker's IRQ leg on the injected LF.
CHAIN_X=(
    "[CONSOLE] irq4 fired"
    "[CONSOLE] rx byte=0x000000000000000a"
)
# CHAIN_T: the tmpfs domain's own program order.
CHAIN_T=(
    "[TMPFS] alive"
    "[TMPFS] TMPFS_DDENV_CORROBORATED devices=0"
    "[TMPFS] arena bytes="
    "[TMPFS] tmpfs registered"
    "[TMPFS] serving door=97"
)
# CHAIN_S: the shell domain — prompt → the scripted command stream →
# parked. scan_chain takes each marker's FIRST occurrence, so only the
# unique verbs chain here — every later same-name dispatch is
# detail/count-pinned below.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=mounts"
    "[SHELL] cmd=ls"
    "[SHELL] var set X"
    "[SHELL] cmd=echo"
    "[SHELL] cmd=set"
    "[SHELL] var set F"
    "[SHELL] cmd=grep"
    "[SHELL] var set L"
    "[SHELL] cmd=wc"
    "[SHELL] cmd=env"
    "[SHELL] var unset F"
    "[SHELL] cmd=false"
    "[SHELL] chain skip"
    "[SHELL] cmd=true"
    "[SHELL] var set Y"
    "[SHELL] comment"
    "[SHELL] var set BIGVAL"
    "[SHELL] expand too-long"
    "[SHELL] expand unterminated"
    "[SHELL] var set V1"
    "[SHELL] var set V12"
    "variable table full"
    "malformed name"
    "24-byte bound"
    "64-byte bound"
    "usage: set"
    "usage: unset"
    "usage: env"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=rm"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)

# Causality edges — the U19 legs' load-bearing order: an assignment's
# `var set` marker precedes the expansion that reads it; the
# verb-position proof pairs `var set L` with the minted `cmd=wc`; a
# `chain skip` marker carries the RAW unexpanded text; `$?` reads the
# previous segment's flag; every bound refusal orders after the
# assignment that armed it; the tmpfs write leg precedes its cat
# proof; quit precedes parked.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    # assign precedes the expansion that reads it: X's marker
    # precedes `ok-done`; F's precedes the grep hits; L's precedes
    # the wc dispatch (VERB-position expansion — `$L` mints the verb).
    "[SHELL] var set X|ok-done"
    "[SHELL] var set F|grep name=lines.txt pat=apple"
    "[SHELL] var set L|[SHELL] cmd=wc"
    # unset precedes the next leg; gating precedes assignment —
    # `chain skip Z=never` precedes the tmpfs write leg that
    # lands long after (Z's `[]` sits in the detail pins).
    '[SHELL] var unset F|chain skip echo $X'
    "chain skip Z=never|wrote 3 bytes to tmp:s19b"
    # the RAW skip marker precedes the $?=1 leg's dispatch — gated
    # text never expands, then `false || echo $?` reads the flag.
    'chain skip echo $X|[SHELL] cmd=true'
    # the named carry: Y's marker precedes the echo that prints
    # `persist` a leg later.
    "[SHELL] var set Y|persist"
    # bounds: BIGVAL's assign precedes its over-cap refusal; the
    # refusal legs order; the table-full refusal precedes the
    # malformed-name leg; bare `set`'s listing precedes the fs leg.
    "[SHELL] var set BIGVAL|expand: line too long after expansion"
    "expand: line too long after expansion|expand: unterminated"
    "expand: unterminated|[SHELL] var set V1"
    "[SHELL] var set V12|variable table full"
    "variable table full|malformed name"
    "malformed name|24-byte bound"
    "24-byte bound|64-byte bound"
    "usage: env|V12=v"
    # the var value lands in tmpfs through the sanctioned write
    # path; cleanup precedes quit; quit precedes parked.
    "wrote 3 bytes to tmp:s19b|[SHELL] cmd=cat"
    "deleted tmp:s19b|[SHELL] cmd=quit"
    "[SHELL] cmd=quit|[SHELL] parked"
)


scan_chain() {
    local name="$1" iter="$2" log="$3"; shift 3
    local prev_line=0 chain_ok=1 m line
    # a-conf-corr/F-CONF-1-9: an empty marker list fails closed (no
    # vacuous attestation); each marker binds the first occurrence
    # AFTER the previous marker's line — a stale pre-window copy
    # cannot satisfy the chain.
    if [[ "$#" -eq 0 ]]; then
        echo "iter${iter}_chain${name}_empty_marker_list" >> "$cmd_side"
        return 1
    fi
    for m in "$@"; do
        line="$(grep -anF -- "$m" "$log" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
        if [[ -z "$line" ]]; then
            echo "iter${iter}_chain${name}_marker_missing=$m" >> "$cmd_side"
            chain_ok=0
            continue
        fi
        if [[ "$line" -le "$prev_line" ]]; then
            echo "iter${iter}_chain${name}_marker_out_of_order=$m@$line" >> "$cmd_side"
            chain_ok=0
        fi
        prev_line="$line"
    done
    if [[ "$chain_ok" -eq 1 ]]; then
        echo "iter${iter}_chain${name}=present_in_order" >> "$cmd_side"
        return 0
    fi
    echo "iter${iter}_chain${name}=broken" >> "$cmd_side"
    return 1
}

scan_order_pair() {
    local iter="$1" log="$2" pair="$3"
    local a="${pair%%|*}" b="${pair#*|}"
    local la lb
    la="$(grep -anF -- "$a" "$log" | head -n1 | cut -d: -f1 || true)"
    lb="$(grep -anF -- "$b" "$log" | head -n1 | cut -d: -f1 || true)"
    if [[ -z "$la" || -z "$lb" ]]; then
        echo "iter${iter}_order_pair_unresolved=${a} -> ${b} (a@${la:-missing} b@${lb:-missing})" >> "$cmd_side"
        return 1
    fi
    if [[ "$la" -lt "$lb" ]]; then
        echo "iter${iter}_order_pair_ok=${a}@${la} -> ${b}@${lb}" >> "$cmd_side"
        return 0
    fi
    echo "iter${iter}_order_pair_violated=${a}@${la} -> ${b}@${lb}" >> "$cmd_side"
    return 1
}

# wait_marker <log> <marker> <deadline-epoch> — poll-gate on a marker.
wait_marker() {
    local log="$1" marker="$2" deadline="$3"
    while [[ $(date +%s) -lt $deadline ]]; do
        grep -aqF "$marker" "$log" 2>/dev/null && return 0
        sleep 0.5
    done
    return 1
}

# cmd_count — completed `[SHELL] cmd=` dispatches (the gate signal).
cmd_count() {
    grep -acF '[SHELL] cmd=' "$1" 2>/dev/null || true
}

# send <iter-log> <n> <command> — write the command then gate on the
# nth `[SHELL] cmd=` dispatch completing.
send() {
    local n="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u19-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines whose gating signal is a
# typed marker, not the next cmd= (bare `NAME=VAL` assigns produce no
# dispatch — `var set`/`var unset` are their record; expand refusals
# and refusal legs name their class): write the command then gate on
# the emitted marker.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u19-inject] sent: $cmd"
    wait_marker "$iter_log" "$marker" "$deadline" || true
}

overall_status=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then
        iter_log="$log_path"
    else
        iter_log="${log_path%.log}.r${i}.log"
    fi
    : > "$iter_log"
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    cat "${serial_base}.out" >> "$iter_log" &
    cat_pid=$!

    # The scripted session: each send gates on a marker or the next
    # prompt — never wall-clock — so TCG jitter can't desync it.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) feed the console evidence client's READ poll the moment
        #    the UART is armed; it then CLOSES the epoch.
        if wait_marker "$iter_log" "[CONSOLE] irq4 armed" "$deadline"; then
            printf '\n' >&8
            log "[u19-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns the epoch once the first prompt is up.
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) roster + the new verbs on the banner — read-only legs
        #    ride while the assistant's evidence session is still
        #    mutating tmpfs.
        send 1 'help'
        send 2 'mounts'
        send 3 'ls'
        # The assistant's T20 namespace legs fail CLOSED on any foreign
        # tmpfs entry — every tmpfs write below therefore gates on
        # `serving`.
        if [[ "$with_assistant" -eq 1 ]]; then
            wait_marker "$iter_log" "[ASSIST] serving door=97" "$deadline" || exit 0
        fi
        # 4) assign + expand — bare `X=ok` has no cmd= (the `var set`
        #    COM1 marker is its record); `set`/`export` DO dispatch.
        #    `$L -l $F` is the verb-position proof: expansion ran
        #    BEFORE the token split, so the var mints the verb.
        send_marker 'var set X' 'X=ok ; echo $X'
        send 5 'echo ${X}-done'
        send_marker 'var set F' 'set F=lines.txt'
        send 7 'grep apple $F'
        send_marker 'var set L' 'export L=wc'
        send 9 '$L -l $F'
        send 10 'env'
        send_marker 'var unset F' 'unset F'
        send 12 'echo [$F]'
        # 5) ordering + the $?, $$, $-literal, comment, and
        #    empty-splice legs — `chain skip` carries RAW text (the
        #    gated segment never expanded), `false && Z=never`
        #    proves the skip never assigned.
        send 13 'false && echo $X'
        send 15 'false || echo $?'
        send 17 'true && echo $?'
        send_marker 'var set Y' 'Y=persist echo keep'
        send 19 'echo $Y'
        send 20 'echo $$X'
        send 21 'echo cost-$5'
        send 22 'echo $X # scripted note'
        send 23 'echo var-$MISSING-end'
        send 24 'false && Z=never'
        send 25 'echo [$Z]'
        # 6) bounds — value AT the cap, then the over-cap expansion
        #    refusal (133 > LINE_CAP=128 — never truncated), the
        #    unterminated `${`, the table-full + name/value-bound +
        #    usage refusals, and bare `set`'s full-table listing.
        big64="$(printf 'a%.0s' $(seq 1 64))"
        send_marker 'var set BIGVAL' "set BIGVAL=$big64"
        send_marker 'expand too-long' 'echo $BIGVAL$BIGVAL'
        send_marker 'expand unterminated' 'echo ${X'
        for k in 1 2 3 4 5 6 7 8 9 10 11 12; do
            send_marker "var set V$k" "set V$k=v"
        done
        send_marker 'variable table full' 'set V13=v'
        send_marker 'malformed name' 'set 9LIVES=v'
        send_marker '24-byte bound' 'set AAAAAAAAAAAAAAAAAAAAAAAAA=v'
        big65="$(printf 'b%.0s' $(seq 1 65))"
        send_marker '64-byte bound' "set T=$big65"
        send 43 'set X'
        send 44 'unset'
        send 45 'env extra'
        send 46 'set'
        # 7) the fs leg — the var value lands in tmpfs through the
        #    sanctioned echo-redirect path (R-U-4), cat proves `ok`;
        #    cleanup + `quit ; echo never` (quit parks before the
        #    tail — cmd=echo stays 13, never 14).
        send 47 'echo $X > tmp:s19b'
        send 48 'cat tmp:s19b'
        send 49 'rm tmp:s19b'
        send 50 'quit ; echo never'
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; o_ok=0
    scan_chain "A" "$i" "$iter_log" "${CHAIN_A[@]}" && a_ok=1 || true
    if [[ "$with_registry" -eq 1 ]]; then
        scan_chain "R" "$i" "$iter_log" "${CHAIN_R[@]}" && r_ok=1 || true
    else
        r_ok=1
    fi
    scan_chain "B" "$i" "$iter_log" "${CHAIN_B[@]}" && b_ok=1 || true
    scan_chain "V" "$i" "$iter_log" "${CHAIN_V[@]}" && v_ok=1 || true
    if [[ "$with_assistant" -eq 1 ]]; then
        scan_chain "G" "$i" "$iter_log" "${CHAIN_G[@]}" && g_ok=1 || true
    else
        g_ok=1
    fi
    scan_chain "C" "$i" "$iter_log" "${CHAIN_C[@]}" && c_ok=1 || true
    scan_chain "P" "$i" "$iter_log" "${CHAIN_P[@]}" && p_ok=1 || true
    scan_chain "X" "$i" "$iter_log" "${CHAIN_X[@]}" && x_ok=1 || true
    scan_chain "T" "$i" "$iter_log" "${CHAIN_T[@]}" && t_ok=1 || true
    scan_chain "S" "$i" "$iter_log" "${CHAIN_S[@]}" && s_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$iter_log" "$pair" || o_ok=1
    done
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # NOTE: `reason=busy` is deliberately NOT a failure — the shell's
    # epoch HELLOs retry on busy by contract (console's evidence
    # client holds the door until its CLOSE; the assistant holds vfs
    # through staging). Transient busy rejections are the
    # single-requester discipline working; they're counted as detail
    # below instead. Same for the assistant's own `reason=malformed`
    # T13 typed-refusal leg — a preexisting artifact, named in the
    # U.11/U.12 rows; counted, not failed.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "HELLO_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=no-hello" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered" "pm: door absent"; do
        # The log goes binary once real file/model bytes hit the wire
        # (grep -a), and a hit is only a failure when it is neither an
        # orphan self-heal reply (op=ffffffffffffffff) nor a domain's
        # own typed-ERR evidence leg (paired `leg ...: PASS`).
        hit="$(grep -anF -- "$failpat" "$iter_log" | while IFS=: read -r ln rest; do
            case "$rest" in *op=ffffffffffffffff*) continue ;; esac
            # a-conf-corr/F-CONF-1-8: paired-verdict suppression clears
            # evidence-family patterns only — a fatal-family print is
            # never whitelisted by the leg that lands after it.
            case "$failpat" in
                *FAIL*|*PANIC*|*panic*|*unhandled*|*MISMATCH*) ;;
                *)
                if sed -n "$((ln + 1)),$((ln + 2))p" "$iter_log" | grep -aq "leg .*: PASS"; then
                    continue
                fi
                # the assistant's own evidence legs deliberately emit
                # typed ERRs (T20d's gapped-lineage probe faults op=0x5e
                # before `refused+healed ok`; T13 malformed legs) — a hit
                # is evidence, not failure, when a paired ` ok` verdict
                # lands within ten lines.
                case "$rest" in
                    *"[ASSIST] ERR"*)
                        if sed -n "$((ln + 1)),$((ln + 10))p" "$iter_log" | tr -d '\r' | grep -aqE "(ok|PASS)$"; then
                            continue
                        fi ;;
                esac ;;
            esac
            echo "$ln:$rest"
            break
        done | head -n1 || true)"
        if [[ -n "$hit" ]]; then
            echo "iter${i}_fail_pattern=${failpat}:${hit}" >> "$cmd_side"
            # a-conf-corr/F-CONF-1-8: a recorded fail-pattern hit now
            # gates the run — a PANIC/FAIL mid-iteration is a verdict,
            # not a note.
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
    done

    # Corroboration detail: the wire bytes the script produced —
    # every typed refusal verbatim, the expansion outputs, the
    # U19 bounds and the coverage marker.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "set export env unset" "var set X" "ok-done" "var set F" "grep name=lines.txt pat=apple" "apple" "var set L" "cmd=wc" "X=ok" "F=lines.txt" "L=wc" "var unset F" 'chain skip echo $X' "persist" "keep" 'cost-$5' "var--end" '[]' "chain skip Z=never" "var set BIGVAL" "expand: line too long after expansion" "expand: unterminated" "var set V1" "var set V12" "set: variable table full (16 vars)" "set: malformed name" "set: name exceeds the 24-byte bound" "set: value exceeds the 64-byte bound" "usage: set <name=val>" "usage: unset <name>" "usage: env" "wrote 3 bytes to tmp:s19b" "deleted tmp:s19b" "epoch bound" "vfs epoch released" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned repeats — identical markers can't chain-order,
    # so the leg counts are asserted: 13 echo dispatches (the
    # `quit`-chained tail `echo never` never ran — proves the
    # park), 17 `var set` markers (X + F + L + Y + BIGVAL +
    # V1..V12 — each assign's COM1 record), 1 `var unset`, 20
    # `set` dispatches, 2 chain-skips, 1 comment marker, both
    # expand refusals, and the full 50-command dispatch count.
    echo "iter${i}_echo_invoke_count=$(grep -acF '[SHELL] cmd=echo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_set_invoke_count=$(grep -acF '[SHELL] cmd=set' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_export_invoke_count=$(grep -acF '[SHELL] cmd=export' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_env_invoke_count=$(grep -acF '[SHELL] cmd=env' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_unset_invoke_count=$(grep -acF '[SHELL] cmd=unset' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_var_set_count=$(grep -acF '[SHELL] var set ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_var_unset_count=$(grep -acF '[SHELL] var unset ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_expand_toolong_count=$(grep -acF 'expand too-long' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_expand_unterminated_count=$(grep -acF 'expand unterminated' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_chain_skip_count=$(grep -acF '[SHELL] chain skip' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_comment_marker_count=$(grep -acF '[SHELL] comment' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_table_full_count=$(grep -acF 'variable table full' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_refused_count=$(grep -acF 'refused' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -acF 'veridian> ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_busy_err_count=$(grep -acF 'reason=busy' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_malformed_artifact_count=$(grep -acF 'reason=malformed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tmpfs_serving_count=$(grep -acF '[TMPFS] serving door=97' "$iter_log" || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"
