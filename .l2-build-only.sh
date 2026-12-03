#!/usr/bin/env bash
# run-userland-tcg.sh — Track U.7 userland surface, end-to-end
# (A-U7-DEMOS + A-U7-MANIFEST): THE single evidence entry point. The
# image composition is no longer a per-script list — it is READ from
# `manifest/userland.toml` via `tools/manifest.py members` (the
# declared roster: init + registry + virtio_blk_driver + vfs_server
# + tmpfs + console + shell + assistant services, and the six
# `user-*.elf` programs hello/bye/filereader/fetch/ask/bench). U10's
# quickstart consumes this runner verbatim.
#
# THE SESSION (the lane's claim — one scripted serial run exercises
# the whole userland surface, every marker checked in order):
#   banner → `help` → `ls` (vfs + tmpfs namespaces) →
#   `cat hello.txt` → `run fetch` → `run ask` → `run bench` →
# n-U-2 claimed-COM1 reality (e2e-userland-services re-key): once the
# console domain's ioport grant binds, kernel/src/serial.rs diverts
# every later SYS_PRINT marker into the 8192-byte UART_HELD ring —
# `[SHELL] cmd=`, `[X] alive/done/exit`, `[SPAWN] *`, `[SHELL] prompt
# up`/`parked` never reach the wire. What stays observable post-claim
# is the console's own UART surface: `U3WIRE`, `veridian> ` prompts,
# injected-command echoes, and command output — each `run`'s
# `spawned <name> pid=N state=live` ACK plus the pid-bound
# `wait pid=N exited code=K`/`wait pid=N running` verdict, `ps` rows
# + `bands used=`, `killed pid=N`, typed refusals, ask reply text.
# Injection gates on prompt counts (one prompt per completed command)
# and `wait pid=` counts (one verdict per successful `run`). Legacy
# SYS_PRINT chains are retained as CHAIN_HELD_* — the documented
# ring-held expectation set — and are NOT scanned; the scanned set is
# the pre-claim spine (CHAIN_A/R/B/V/G) plus CHAIN_WIRE door receipts.
#
#   `ask '<prompt>'` shell-side (the G5-deferred second client — real
#   tokens off the staged model) → `ps` → `write`/`cat` (tmpfs
#   verbatim) → typed refusals (`write blk:` = read-only,
#   `run missing`/`run registry` = no-such-program — M-U-1a binds
#   `run` to user-*.elf members only, `cat nosuch` = not-found) →
#   `run bye` (exit → reaped) → `run filereader` (parks epochs-held)
#   → `run hello` (parks live — 2/4 bands held) → `ps` → `kill <pid>` →
#   `ps` (the killed row beside the still-parked band) → `quit` —
#   every declared manifest member chain-covered: the U10
#   "recognizable OS" milestone.
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs; each command
# gates on the next `[SHELL] cmd=` marker or the spawned program's
# exit marker — never wall-clock — so TCG jitter can't desync it.
#
# Initramfs: manifest-driven — every declared member is staged from
# the workspace build (services spawn at boot; programs resolve
# door-side under M-U-1a). Timeout-124 is the designed exit. TCG
# only: no KVM claims, no hardware claims.
set -euo pipefail

project_root="/c/Users/leo1l/Haze/repos/veridian-wt/n2-vfs"
cd "$project_root"

manifest_path="${USERLAND_MANIFEST:-manifest/userland.toml}"
build_mode="release"
memory_mib=256
smp=1
timeout_s=1500
# diag: accel override for wedge forensics only -- committed runs stay TCG
accel_mode="${VERIDIAN_ACCEL:-tcg}"
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
with_assistant=1
intremap=1
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1
interactive=0
qemu_bin="qemu-system-x86_64"
e2e_vfs=0
e2e_soak=0
# e2e-lifecycle-soak: per-run cycle count, env-tunable. Set at top
# level so the inject subshell and the census block share the value.
soak_cycles="${E2E_SOAK_CYCLES:-20}"
[[ "$soak_cycles" =~ ^[0-9]+$ ]] && [[ "$soak_cycles" -ge 1 ]] || soak_cycles=20

usage() {
    cat <<'USAGE'
Usage:
  tools/run-userland-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — the declared member
                        roster; --manifest switches the whole image)
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm
                        — the P26-R6 milestone triple)
  --init-features F     init-crate features (default: blk-conf-profile —
                        suppresses the svc revoke-under-service choreo so
                        blk/console claims stay live for the session)
  --no-assistant        Do not stage the optional `assistant` member +
                        model.gguf — `run ask` then reports the typed
                        assistant-absent leg (still honest evidence)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 1500 —
                        the assistant's ~150k-word staging leg is slow
                        under TCG)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log base path (required unless RUN_ROOT set)
  --esp DIR             Temporary ESP directory (required unless RUN_ROOT set)
  --run-root DIR        Artifact root; defaults log/esp/ovmf under it
  --e2e-vfs             e2e-vfs-storage lane: after the U7 session,
                        drive the sustained-use VFS+tmpfs+blk+exec
                        block (write/cat/overwrite/append cycles, the
                        8-file/8KiB tmpfs bounds, populated ls, blk
                        reads interleaved with writes, run off both
                        backends, missing/corrupt-ELF exec, leaked
                        sessions, spawn-pool exhaustion + kill
                        recovery) and stage three corrupt
                        `user-*.elf` members for the malformed legs.
  --e2e-soak            e2e-lifecycle-soak lane: after the U7 session,
                        drive N cycles (E2E_SOAK_CYCLES, default 20) of
                        a lifecycle round - spawn a program, let it
                        complete or kill it, `ps` verification, tmpfs
                        write/read/delete round-trip, a `run` from
                        blk, a parked-session probe - followed by a
                        recovery check (kill-all cleanup, teardown
                        LIST, prompt still alive). Emits
                        `SOAK_CYCLE <n> PASS|FAIL` per cycle and a
                        final `SOAK_VERDICT` line; ends with the
                        pmprobe dead-epoch leg.
  --skip-build          Reuse already-built ESP contents
  --debug               Debug build for kernel/init (default: release)
  --show-display        Do not pass -display none
  --interactive         Attach the terminal to COM1 instead of the
                        scripted session -- a person sits at `veridian>`
                        and types (Ctrl-] detaches; the guest's own
                        line discipline handles echo/editing/keys).
                        The scripted session's gates all read
                        door-visible bytes only (post-claim wire).
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --manifest) manifest_path="${2:?}"; shift 2 ;;
        --features) kernel_features="${2:?}"; shift 2 ;;
        --init-features) init_features="${2:?}"; shift 2 ;;
        --no-assistant) with_assistant=0; shift ;;
        --intremap) intremap="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --repeat) repeat_n="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --esp) esp_dir="${2:?}"; shift 2 ;;
        --run-root) run_root="${2:?}"; shift 2 ;;
        --e2e-vfs) e2e_vfs=1; shift ;;
        --e2e-soak) e2e_soak=1; shift ;;
        --skip-build) skip_build=1; shift ;;
        --release) build_mode="release"; shift ;;
        --debug) build_mode="debug"; shift ;;
        --show-display) display_none=0; shift ;;
        --interactive) interactive=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ "$repeat_n" =~ ^[0-9]+$ ]] && [[ "$repeat_n" -ge 1 ]] || die "--repeat must be a positive integer"
[[ "$smp" == "1" ]] || die "TCG fixture is pinned to -smp 1"

# corr-e2e-vfs (F-E2E-VFS-2): the sustained-VFS chain gates on
# SYS_PRINT markers end-to-end — under the n-U-2 claimed-UART
# diversion the console's permanent COM1 grant strands every
# post-claim marker in the held ring and the whole inject stalls at
# its first deadline. The scripted build opts the kernel into
# `uart-claim-mirror`: transition markers still fire, the locked
# print path stays on the wire.
if [[ "$e2e_vfs" -eq 1 || "$e2e_soak" -eq 1 ]]; then
    case ",$kernel_features," in
        *,uart-claim-mirror,*) ;;
        *) kernel_features="$kernel_features,uart-claim-mirror" ;;
    esac
fi

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v "$qemu_bin" >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v mkfifo >/dev/null || die "mkfifo not found"
command -v python3 >/dev/null || die "python3 not found"
[[ -f "$manifest_path" ]] || die "manifest not found: $manifest_path"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,serial,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u7-userland-tcg.log"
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

# ── Manifest-driven staging ──────────────────────────────────────────
# The tar member list is READ from the manifest, not declared here —
# `manifest.py members` emits name|kind|elf|package|run|features|
# optional per member; the loop builds each package and stages it
# under its declared elf name. `optional = "yes"` members skipped by
# a profile flag (assistant) drop out without breaking the wire.
manifest_rows=()
while IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional; do
    manifest_rows+=("$m_name|$m_kind|$m_elf|$m_package|$m_run|$m_features|$m_optional")
done < <(python3 tools/manifest.py members)
[[ "${#manifest_rows[@]}" -gt 0 ]] || die "manifest declared no members: $manifest_path"
log "[MANIFEST] $manifest_path declares ${#manifest_rows[@]} members"
tar_entries=()

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=================================================="
    log "=   VeridianOS U.7 userland TCG Builder (manifest)      ="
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

    # Initramfs: every declared member — services boot-spawn off
    # DRIVER_DOMAINS / the registry probe; programs stage as
    # `user-*.elf` DATA members under M-U-1a's operand bound (the
    # static loop never spawns them; only the pm door's RUN resolves
    # `user-<name>.elf`).
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u7-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    tar_entries=()
    local row m_name m_kind m_elf m_package m_run m_features m_optional
    for row in "${manifest_rows[@]}"; do
        IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional <<< "$row"
        [[ "$m_kind" == "init" ]] && continue   # ESP-staged, not a tar member
        if [[ "$m_optional" == "yes" && "$m_name" == "assistant" && "$with_assistant" -eq 0 ]]; then
            log "[BUILD] optional member skipped: $m_name"
            continue
        fi
        local feat_args=()
        [[ -n "$m_features" ]] && feat_args+=(--features "$m_features")
        # wave-a-c3: r01c2-runtime moved to the bootcheck crate — forward
        # it when it arrived as an init feature (init keeps the flag as
        # a no-op for run-script parity).
        [[ "$m_package" == "bootcheck" && ",$init_features," == *",r01c2-runtime,"* ]] \
            && feat_args+=(--features r01c2-runtime)
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p "$m_package" --target x86_64-unknown-none --release "${feat_args[@]}"
        cp "$cargo_target/x86_64-unknown-none/release/$m_package" "$stage/$m_elf"
        tar_entries+=("$m_elf")
        log "[BUILD] staged $m_elf <- package $m_package (kind=$m_kind)"
    done

    # e2e-vfs-storage / e2e-lifecycle-soak: three corrupt `user-*.elf`
    # DATA members -- the missing/corrupt-ELF exec legs. pm's RUN
    # resolve binds them by name (M-U-1a's user- operand), then the
    # ELF preflight's own typed alphabet answers: bad magic ->
    # malformed, < ehdr -> malformed, a phdr table past EOF ->
    # malformed. None of them is a manifest member -- the member
    # census stays honest, the tar carries them like any DATA
    # payload.
    if [[ "$e2e_vfs" -eq 1 || "$e2e_soak" -eq 1 ]]; then
        python3 - "$stage" <<'PYEOF'
import struct, sys
stage = sys.argv[1]
# bad magic — 512B of 0xAA
open(f"{stage}/user-corrupt.elf", "wb").write(b"\xaa" * 512)
# shorter than Elf64_Ehdr — ELF magic + padding to 32B
open(f"{stage}/user-tiny.elf", "wb").write(b"\x7fELF" + b"\x00" * 28)
# valid magic + e_phoff/e_phnum naming a phdr table past EOF
eh = bytearray(64)
eh[0:4] = b"\x7fELF"
eh[4] = 2   # ELFCLASS64
eh[5] = 1   # little-endian
eh[6] = 1   # version
struct.pack_into("<H", eh, 16, 2)        # e_type EXEC
struct.pack_into("<H", eh, 18, 0x3E)     # e_machine x86_64
struct.pack_into("<I", eh, 20, 1)        # e_version
struct.pack_into("<Q", eh, 24, 0x400000) # e_entry
struct.pack_into("<Q", eh, 32, 0x1000)   # e_phoff (past EOF)
struct.pack_into("<H", eh, 54, 64)       # e_ehsize
struct.pack_into("<H", eh, 56, 56)       # e_phentsize
struct.pack_into("<H", eh, 58, 1)        # e_phnum
open(f"{stage}/user-phdr.elf", "wb").write(bytes(eh) + b"\x00" * 256)
PYEOF
        tar_entries+=("user-corrupt.elf" "user-tiny.elf" "user-phdr.elf")
        log "[BUILD] staged 3 corrupt user-*.elf members (e2e-vfs malformed legs)"
    fi

    # e2e-platform: two consecutive builds must produce the same
    # initramfs bytes -- ustar members carry mtime/uid/gid/uname of
    # the freshly `cp`'d ELFs otherwise, so pin them all.
    (cd "$stage" && tar --format=ustar --sort=name --mtime='@0' --owner=0 --group=0 --numeric-owner -cf initramfs.tar "${tar_entries[@]}")

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"

    local kernel_elf="${target_dir}/veridian-kernel"
    local kernel_bin="${target_dir}/veridian-kernel.bin"
    local objcopy
    objcopy="$(command -v llvm-objcopy || command -v objcopy)"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp "$stage/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"
    log "[BUILD] esp staged: BOOTX64.EFI kernel.bin init.elf initramfs.tar (${#tar_entries[@]} members)"

    # e2e-platform: the image digests land in the sidecar -- the
    # reproducibility evidence is recorded where the run is judged.
    image_bootx64_sha256="$(sha256sum "$esp_dir/EFI/BOOT/BOOTX64.EFI" | awk '{print $1}')"
    image_kernel_bin_sha256="$(sha256sum "$esp_dir/EFI/veridian/kernel.bin" | awk '{print $1}')"
    image_init_elf_sha256="$(sha256sum "$esp_dir/EFI/veridian/init.elf" | awk '{print $1}')"
    image_initramfs_sha256="$(sha256sum "$esp_dir/EFI/veridian/initramfs.tar" | awk '{print $1}')"
}

find_ovmf_args() {
    local ovmf_vars_runtime
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u7.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u7.XXXXXX.fd)"
    fi
    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -f "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF_VARS.fd; do
        [[ -f "$candidate" ]] && vars="$candidate" && break
    done
    if [[ -n "$code" && -n "$vars" ]]; then
        cp "$vars" "$ovmf_vars_runtime"
        ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
        return
    fi
    for candidate in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd target/ovmf/OVMF.fd; do
        if [[ -f "$candidate" ]]; then
            ovmf_args=(-bios "$candidate")
            return
        fi
    done
    die "OVMF firmware not found; install ovmf"
}


build_disk "$kernel_features"
echo "BUILD_ONLY_DONE tar_members=${#tar_entries[@]}"
