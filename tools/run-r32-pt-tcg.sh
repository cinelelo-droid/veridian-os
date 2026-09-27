#!/usr/bin/env bash
# run-r32-pt-tcg.sh — Phase 32.4 TCG leg: the pt profile. The vmm
# domain claims the e1000 PCI endpoint (00:02.0, DMAR-joined record
# id 0x1000) like a driver domain — init's `pt` feature arms the vmm
# spec's second request (DQ-32-9) — and the staged vmm_smoke drives
# the 32.3 pt model's verbs through the real claim caps:
#
#   * kernel: [P32-MMIO]/[P27-IRQ] author verdicts for 00:02.0
#     (BarWindow/BarIo/WindowBound + Authored{gsi:11,...}) — the 32.2 journal
#     (36.5: verdict fields renamed to the authored `{gsi,trigger,polarity}` shape)
#     leg riding this run
#   * init: `[loader] claim delivered gen=N base=40 mmio=4 irq=11@44
#     dma@45 handle@46` + the pt choreography (anchor revoke → bounded
#     re-claim at gen+1 → RECLAIMED)
#   * vmm_smoke: DDENV corroboration (IoMem×4 + Interrupt + DEVICE_DMA
#     Authority + tagged-inert handle), SYS_DEVICE_CFG reads → real
#     0x8086:0x10d3, VSPACE_MAP_FRAME of the claim IoMem → a real
#     volatile read of e1000 STATUS (BAR0+0x08) under TCG (the host
#     half of passthrough — no guest), the GMEM_MAP_IOMEM accept +
#     typed refusals (exec / non-iomem-cap / same-hpa exclusivity —
#     the foreign-window arm is structurally unreachable in-domain,
#     recorded verbatim), DMA_DOMAIN_CREATE + DMA_MAP(iova=gpa), the
#     DMA_ATTACH_DEVICE door issued for real → the P32-R9 refusal
#     verbatim (`VirtioDevice entry not found`, SYS_ERR_DMA_DENIED),
#     Interrupt BIND on the authored line (delivery is K-parked), the
#     model's ordered teardown, then the GCP-6 re-claim handshake
#     (caps dead → gen-2 live) — run inside the domain.
#   * the e1000_claim_stub ELF is staged deliberately (lane call —
#     recorded in the sidecar): its second claim of the same record
#     resolves `DEVICE_CLAIMED` verbatim (P32-R7 exclusivity,
#     T-visible) and init denies the spawn.
#
# Runner shape (per the 32.4 row): TCG + `qemu64,+svm,+npt` +
# `-machine q35` + `-device intel-iommu,intremap={0,1}` (run both —
# the DMAR is what the endpoint records come from) + the default
# e1000 at addr=2.0. QEMU 6.2 has no `dma-translation` property —
# only intremap is passed (the r26 milestone rule). Timeout-124 is
# the designed exit; TCG only, no KVM claims.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=1
timeout_s=300
repeat_n=1
intremap=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm"
init_features="pt"
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1
qemu_bin="qemu-system-x86_64"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r32-pt-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm)
  --init-features F     init-crate features (default: pt)
  --intremap 0|1        intel-iommu intremap=on/off posture (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 300)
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
[[ "$intremap" == "0" || "$intremap" == "1" ]] || die "--intremap must be 0 or 1"
[[ "$smp" == "1" ]] || die "TCG fixture is pinned to -smp 1"

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v "$qemu_bin" >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"

if [[ "$build_mode" == "release" ]]; then
    release_args=(--release)
else
    release_args=()
fi

if [[ -n "$run_root" ]]; then
    esp_dir="${esp_dir:-$run_root/esp}"
    log_path="${log_path:-$run_root/r32-4-pttcg.log}"
    mkdir -p "$run_root" "$esp_dir"
else
    [[ -n "$log_path" ]] || die "--log PATH required (or set --run-root)"
    [[ -n "$esp_dir" ]] || die "--esp DIR required (or set --run-root)"
    mkdir -p "$esp_dir" "$(dirname "$log_path")"
fi
mkdir -p "$(dirname "$log_path")"

with_rustflags() {
    local flags="$1"; shift
    RUSTFLAGS="$flags" "$@"
}

AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=============================================================="
    log "=  VeridianOS R32-4 pt-profile TCG Evidence Builder            ="
    log "=============================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features init_features=$init_features intremap=$intremap"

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

    # Initramfs: vmm_smoke.elf + e1000_claim_stub.elf — the stub is
    # staged deliberately so its second claim of the e1000 record
    # resolves DEVICE_CLAIMED verbatim (P32-R7, marker 10).
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r32-4-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p vmm_smoke --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/vmm_smoke" "$stage/vmm_smoke.elf"
    tar_entries+=(vmm_smoke.elf)
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p e1000_claim_stub --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/e1000_claim_stub" "$stage/e1000_claim_stub.elf"
    tar_entries+=(e1000_claim_stub.elf)

    # wave-a-c4: the tcg/svc/pt choreo threads run inside the bootcheck
    # domain now — stage `bootcheck.elf` so the moved band produces its
    # markers ([init-tcg]/[init-svc]/[init-pt] print from bootcheck's
    # root; init's hooks only record the doorbell mask).
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p bootcheck --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/bootcheck" "$stage/bootcheck.elf"
    tar_entries+=(bootcheck.elf)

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r32-4.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r32-4.XXXXXX.fd)"
    fi

    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -r "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF_VARS.fd; do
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

# intel-iommu device line (25.11 rule): `dma-translation` exists only on
# QEMU ≥7.x — this box is 6.2, so only intremap is passed explicitly on
# every build (the QEMU default is auto — we never rely on it).
if [[ "$intremap" == "1" ]]; then iommu_props="intremap=on"; else iommu_props="intremap=off"; fi
if "$qemu_bin" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    iommu_props="dma-translation=on,$iommu_props"
fi
iommu_device="intel-iommu,${iommu_props}"

# The e1000e NIC at 00:02.0 — pinned explicitly (`addr=2.0`) so the
# DMAR-joined record_id 0x1000 is deterministic across runs. The
# explicit netdev suppresses QEMU's default NIC (which would land at
# this same BDF). No virtio-blk device this run — the only claimable
# PCI endpoint records are the chipset functions + this one.
nic_args=(-netdev "user,id=n0" -device "e1000e,netdev=n0,addr=2.0")

# The pinned TCG profile CPU (DQ-29-1): `qemu64,+svm,+npt` advertises
# SVM and nested paging but NOT nrip-save — the vmm_smoke 29.4 legs run
# before the pt legs and their refusal chain stays the pinned baseline.
qemu_args=(
    -accel tcg
    -cpu "qemu64,+svm,+npt"
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -device "$iommu_device"
)
qemu_args+=("${nic_args[@]}")
qemu_args+=(-drive "format=raw,file=fat:rw:$esp_dir")

ovmf_args=()
find_ovmf_args
qemu_args+=("${ovmf_args[@]}")
if [[ "$display_none" -eq 1 ]]; then
    qemu_args+=(-display none)
fi

full_cmd="$qemu_bin ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features init=$init_features intremap=$intremap smp=$smp repeat=$repeat_n"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "init_features=$init_features"
    echo "intremap=$intremap"
    echo "iommu_device=$iommu_device"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu qemu64,+svm,+npt, q35, intel-iommu intremap=$intremap, e1000e@00:02.0)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG serial-marker evidence for 32.4 (the pt profile): the vmm domain claims e1000 00:02.0 as a driver domain would (init feature pt, DQ-32-9) and the staged vmm_smoke drives the 32.3 pt model's verbs on the real claim caps — cfg reads (0x8086:0x10d3), VSPACE_MAP_FRAME + volatile e1000 STATUS read, GMEM_MAP_IOMEM accept + typed refusals, DMA domain+map+attach-refusal, IRQ bind, ordered teardown, GCP-6 re-claim. The stub is staged so the double-claim resolves DEVICE_CLAIMED verbatim. Interrupt delivery and guest-observation stay K-parked."
} > "$cmd_side"

# Ordered marker chains — per-domain (prints across domains interleave
# freely; only intra-chain ordering is asserted). The kernel's
# [P32-MMIO]/[P27-IRQ] verdicts precede spawn; the loader's claim line
# names the delivered window; vmm_smoke's pt legs then run in script
# order; the choreo close is ordered on both sides of the handshake.
KERNEL_MARKERS=(
    "[IOMMU][VT-d] device scope type=1 bus=0x00 dev=0x02 fn=0"
    "[P32-MMIO] probe 0000:00:02.0 bars=0x"
    "[P27-IRQ] author bdf seg=0 bus=0x00 dev=0x02 fn=0 verdict=Authored { gsi: 11, trigger: Level, polarity: ActiveHigh }"
    "[P32-MMIO] author bdf seg=0 bus=0x00 dev=0x02 fn=0 verdict=BarWindow { bar: 0"
    "verdict=WindowBound { bar: 1"
    "verdict=BarIo { bar: 2"
    "verdict=WindowBound { bar: 3"
)
LOADER_MARKERS=(
    "[loader] Spawning driver domain 'vmm_smoke.elf"
    "[loader] claim delivered gen="
    " base=40 mmio="
    "handle@46"
    "[init-pt] choreo thread started"
)
VMM_MARKERS=(
    "[vmm_smoke] vm_create OK backend=SVM"
    "[vmm_smoke] pt ddenv corroborated dev=0x1000"
    "[vmm_smoke] pt cfg dword0=0x10d38086 vendor=0x8086 device=0x10d3 (e1000 real)"
    "[vmm_smoke] pt cfg command write ok"
    "[vmm_smoke] pt cfg write refused off=0x00 rc="
    "[vmm_smoke] pt cfg read refused off=0x1000 rc="
    "[vmm_smoke] pt cfg shadow built caps="
    "[vmm_smoke] pt iomem vspace map ok phys=0xc10a0000"
    "[vmm_smoke] pt iomem STATUS=0x"
    "[vmm_smoke] pt gmem_map_iomem refused exec rc="
    "[vmm_smoke] pt gmem_map_iomem refused non-iomem rc="
    "[vmm_smoke] pt gmem_map_iomem foreign-window UNREACHABLE"
    "[vmm_smoke] pt shadow bar0 write verdict=BarProgram"
    "[vmm_smoke] pt mirror bar0 mapped leaves=4"
    "[vmm_smoke] pt gmem_map_iomem refused exclusive rc="
    "[vmm_smoke] pt gmem_map ram gpa=0x8000000 ok"
    "[vmm_smoke] pt gmem_map ram gpa=0x8001000 ok"
    "[vmm_smoke] pt dma domain created cptr=51"
    "[vmm_smoke] pt dma_map iova=gpa ok gpa=0x8000000"
    "[vmm_smoke] pt dma_map iova=gpa ok gpa=0x8001000"
    "[vmm_smoke] pt dma getfault none"
    "[DMA] SYS_DMA_ATTACH_DEVICE: VirtioDevice entry not found"
    "[vmm_smoke] pt attach refused Door rc="
    "[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ 11 to Notification"
    "[vmm_smoke] pt irq bound line=11 pin=11"
    "[vmm_smoke] pt ioapic injected pin=11 vector=0x50"
    "[vmm_smoke] pt ioapic second notify coalesced"
    "[vmm_smoke] pt ioapic eoi acked pins="
    "[vmm_smoke] pt ioapic re-inject ok"
    "[vmm_smoke] pt teardown plan steps="
    "[vmm_smoke] pt teardown run ok"
    "[vmm_smoke] pt teardown order="
    "[vmm_smoke] pt legs done"
    "[vmm_smoke] pt caps dead (cfg+irq+iomem refused)"
    "[vmm_smoke] pt gen2 caps live gen="
    "[vmm_smoke] pt leg complete"
)
INITPT_MARKERS=(
    "[init-pt] choreo up"
    "[init-pt] anchor revoked"
    "[init-pt] re-claim gen="
    "[init-pt] choreography complete"
)
STUB_MARKERS=(
    "[loader] Spawning driver domain 'e1000_claim_stub.elf"
    "[loader] device claim failed"
    "DEVICE_CLAIMED"
    "; spawn denied"
)
# 32.6 — the teardown/kill-switch order pin. The teardown→re-claim
# sequence crosses the vmm/init domain boundary, so it needs its own
# chain (the per-domain chains above can't pin the interleave).
TD_ORDER_MARKERS=(
    "[vmm_smoke] pt teardown plan steps=12"
    "[vmm_smoke] pt teardown run ok"
    "[vmm_smoke] pt teardown order="
    "[vmm_smoke] pt legs done"
    "[init-pt] anchor revoked"
    "[vmm_smoke] pt caps dead (cfg+irq+iomem refused)"
    "[init-pt] re-claim gen="
    "[vmm_smoke] pt gen2 caps live gen="
    "[init-pt] choreography complete"
)

check_chain() {
    local name="$1"; shift
    local log_file="$1"; shift
    local prev_line=0 ok=1
    # a-conf-corr/F-CONF-1-9: an empty marker list fails closed (no
    # vacuous attestation); each marker binds the first occurrence
    # AFTER the previous marker's line — a stale pre-window copy
    # cannot satisfy the chain.
    if [[ "$#" -eq 0 ]]; then
        echo "  ${name}_empty_marker_list"
        return 1
    fi
    for m in "$@"; do
        local line
        line="$(grep -nF "$m" "$log_file" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
        if [[ -z "$line" ]]; then
            echo "  ${name}_marker_missing=$m"
            ok=0
            continue
        fi
        if [[ "$line" -lt "$prev_line" ]]; then
            echo "  ${name}_marker_out_of_order=$m@$line"
            ok=0
        fi
        prev_line="$line"
    done
    # 0 = chain intact, 1 = broken (shell-truthy return convention).
    return $((1 - ok))
}

overall_status=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then
        iter_log="$log_path"
    else
        iter_log="${log_path%.log}.r${i}.log"
    fi
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >"$iter_log" 2>&1
    status=$?
    set -e

    chain_ok=1
    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
    } >> "$cmd_side"

    for chain in KERNEL LOADER VMM INITPT STUB TD_ORDER; do
        eval "markers=(\"\${${chain}_MARKERS[@]}\")"
        if ! out="$(check_chain "$chain" "$iter_log" "${markers[@]}")"; then
            chain_ok=0
        fi
        if [[ -n "$out" ]]; then
            printf '%s\n' "$out" | sed "s/^  /iter${i}_/" >> "$cmd_side"
        fi
    done

    # The DDENV corroborate line's slot-map content — checked on the
    # vmm's own line (multi-write lines can split on interleave, so the
    # window echo is content-pinned, not chain-pinned).
    ddenv_line="$(grep -F 'pt ddenv corroborated dev=0x1000' "$iter_log" | head -n1)"
    if [[ -z "$ddenv_line" ]]; then
        chain_ok=0
        echo "iter${i}_VMM_ddenv_line=missing" >> "$cmd_side"
    else
        for tok in "mmio=4" "40@0xc10a0000" "irq=11@44" "dma@45" "handle@46"; do
            case "$ddenv_line" in
                *"$tok"*) ;;
                *)
                    chain_ok=0
                    echo "iter${i}_VMM_ddenv_line_missing_tok=$tok" >> "$cmd_side"
                    ;;
            esac
        done
    fi

    # 32.6 — the observed teardown order, exact-pinned (the run's
    # GPAs and leg slots are constants): DMA unmaps of the two RAM
    # pages → IoMem mirror leaves → RAM leaves → frame frees. The
    # quiesce control leg precedes them (unwitnessed); attach refused
    # → no detach; anchor init-owned → no revoke leg.
    order_line="$(grep -F 'pt teardown order=' "$iter_log" | head -n1)"
    order_line="${order_line%$'\r'}" # serial stream is CRLF
    want_order="[vmm_smoke] pt teardown order=D@0x8000000,D@0x8001000,I@0x8004000,I@0x8005000,I@0x8006000,I@0x8007000,R@0x8000000,R@0x8001000,F@0x34,F@0x35,F@0x36"
    if [[ "$order_line" != "$want_order" ]]; then
        chain_ok=0
        echo "iter${i}_teardown_order_unexpected=${order_line:-missing}" >> "$cmd_side"
    fi

    # 32.6 / GCP-6 — the re-claim succeeded with no RevokeIndeterminate
    # surfaced: each claim retry drains pending_reclaim via one extra
    # CNODE_REVOKE on the (always empty) PT_DRAIN_SLOT, and the kernel
    # prints `target slot is empty` per attempt. Exactly one such line
    # exists — the choreo's standing post-revoke drain — so the claim
    # that printed `re-claim gen=N` went through first-attempt.
    drains="$(grep -cF 'SYS_CNODE_REVOKE: target slot is empty' "$iter_log")"
    if [[ "$drains" != "1" ]]; then
        chain_ok=0
        echo "iter${i}_reclaim_drain_lines=$drains" >> "$cmd_side"
    fi

    # Absence checks: no FAILED/NOT-refused/panic noise on the pt leg —
    # any of these breaks the run's evidence claim.
    for bad in \
        "[vmm_smoke] pt FAIL" \
        "[vmm_smoke] pt cfg dword0" \
        "NOT refused" \
        "NOT coalesced" \
        "NOT acked" \
        "cap death INCOMPLETE" \
        "gen2 BAD" \
        "attach COMMITTED (unexpected)" \
        "[init-pt] re-claim FAILED" \
        "PANIC"; do
        # dword0 is asserted by the VMM chain; a UNEXPECTED suffix is the
        # failure form — handled below.
        if [[ "$bad" == "[vmm_smoke] pt cfg dword0" ]]; then
            if grep -qF "pt cfg dword0" "$iter_log" && ! grep -qF "dword0=0x10d38086" "$iter_log"; then
                chain_ok=0
                echo "iter${i}_unexpected_marker=wrong devid dword" >> "$cmd_side"
            fi
            continue
        fi
        if grep -qF "$bad" "$iter_log"; then
            chain_ok=0
            echo "iter${i}_unexpected_marker=$(grep -nF "$bad" "$iter_log" | head -n1)" >> "$cmd_side"
        fi
    done

    {
        if [[ "$chain_ok" -eq 1 ]]; then
            echo "iter${i}_marker_chains=present_in_order"
        else
            echo "iter${i}_marker_chains=broken"
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status marker_chains=$([[ $chain_ok -eq 1 ]] && echo OK || echo BROKEN) log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
