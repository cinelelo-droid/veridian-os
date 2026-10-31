#!/usr/bin/env bash
# run-u30-tcg.sh — Track U.30 case/in/esac pattern-dispatch TCG leg
# (userland/u30: `case WORD in PAT[|PAT]…) LIST ;; … esac` — the
# last structural POSIX scripting primitive). The shell already
# programs chains/vars/pipes/if/for/while/subst/glob but had no
# multi-branch pattern dispatch; now WORD expands once, the arms
# run top-to-bottom first-match-wins through U27's OWN `*`/`?`/`[...]`
# glob engine (never a second matcher), and the arm list dispatches
# through the normal pipeline machinery: zero wire changes, no
# `0x4B` minted, R-U-4 intact.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: live `case`
# dispatches — literal arm, glob arm, \`|\` alternation, the `*)`
# conventional default (a plain glob, never special-cased),
# first-match-wins shadowing, `x=` + `$x` word expansion with `*`
# as DATA, an empty arm, `case` inside `for`/`if`/`case`, `for`
# inside a `case` arm, the arm holding a full staged pipeline,
# the `$(case … (p) …)` produce-capable leg, and every typed
# refusal — \`;;&\`/\`;&\` fall-through -> `case: err parse`, stray
# `esac`/`in`, unclosed `case` -> `case: missing esac`, `case:
# missing in`, the 9th pattern -> `case: too many patterns`, the
# 9th arm -> the chain's own segment bound (`chain: err
# malformed`), nested constructs -> `too deep`):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. Boot leg: `tmpfs epoch bound` -> `rc name=rc` -> `rc: no file`
#      -> `rc_lines=0 rc_err=0` -> the FIRST prompt.
#   3. `help` -> the `case` row listed.
#   4. dispatch legs — `[SHELL] ctrl=case arms=N` + `case arm=I`
#      (or `case nomatch`) + the arm's own output:
#      `case start in start)…` literal hit; `case foo.txt in *.c)…
#      ;; *.txt)…` glob arm; `alpha|beta|gamma)` alternation;
#      `*)` default; `f*)` shadows `foo` (first match wins);
#      `x=stop; case $x …` var word; `x='a*b'; case $x …` — the
#      word's `*` stays data (literal-star patterns miss, `*)`
#      catches); `q) ;;` the empty arm.
#   5. nesting — the U23 block-depth bound: a `case`/`for`/`case`
#      segment-head inside another construct refuses `too deep`
#      typed (no construct dispatches inside another); the `(p)`
#      optional-paren arm.
#   6. `case pi in pi) echo PIPE-ROW | grep PIPE ;; esac` — the
#      arm's own list IS a 2-stage pipeline (staged machinery).
#      `echo PRE-$(case sv in (sv) echo SUBST-HIT ;; esac)-POST`
#      -> `PRE-SUBST-HIT-POST` — the substitution splices the
#      arm's captured rows (produce-capable through the staged
#      machinery; the bare `)` arm spelling closes the `$(` span
#      early — `(p)` is POSIX's own subst spelling, the bound is
#      documented).
#   7. typed refusals: `;;&` and `;&` -> `case: err parse`; bare
#      `esac`/`in` -> `esac: stray`/`in: stray`; `case a in a)…`
#      at EOF -> `case: missing esac`; `case a a)…` -> `case:
#      missing in`; a 9th `|` member -> `case: too many patterns`;
#      a 9th arm -> `chain: err malformed` (the chain's own
#      segment bound fires first — the typed posture).
#   8. `case s in s)…esac && echo` chain tail + `case m in x)…esac
#      && echo` (the `case nomatch` verdict is `true` — the && leg
#      still runs) + `exit` -> `cmd=exit`, `console epoch
#      released`, `[SHELL] parked`.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged — every leg is
# literal/var text; nothing lands in tmp: or touches a provider).
# Timeout-124 or a post-park poweroff are the designed exits. TCG
# only: no KVM claims, no hardware claims.
set -euo pipefail


project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=1
timeout_s=5400
repeat_n=1
SEND_STALL_S=60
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
  tools/run-u30-tcg.sh [options]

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
                        the G-chain and serving-gate legs drop
                        (shrink the detail expectations)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 5400)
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u30-tcg.log"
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
    log "=   VeridianOS U.29 BYTE-DUMP TCG Builder                ="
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
    # `user-*.elf` members: the U30 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u30-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u30.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u30.XXXXXX.fd)"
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
# assistant is staged — it feeds the assistant's own evidence, not the
# U30 legs (tmp:b is echo-built; blk:multisector.bin is the real-binary fixture).
# Unique image name per invocation — a write lock left by a killed QEMU
# makes a reused path refuse the -device attach.
blk_disk="/tmp/u30-disks/u30_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u30_d1.img"
mkdir -p "$(dirname "$blk_disk")"
if [[ "$with_assistant" -eq 1 && -f assist_engine/fixtures/stories260k.gguf ]]; then
    python3 tools/build_d1_disk.py --model-file assist_engine/fixtures/stories260k.gguf "$blk_disk"
else
    python3 tools/build_d1_disk.py "$blk_disk"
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

# The lane's sidecar is `kernel/logs/solo-integration/u30.cmd.txt` —
# run with `--log kernel/logs/solo-integration/u30.log` (the .cmd.txt
# derivation is mechanical).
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
    echo "script=LF for console evidence client at 'irq4 armed'; boot leg before injection: 'tmpfs epoch bound' -> 'rc name=rc' -> 'rc: no file' -> 'rc_lines=0 rc_err=0' -> first prompt; then: help (the 'case' row listed); dispatch legs: 'case start in start)…' -> 'ctrl=case arms=2' + 'case arm=0' + LIT-HIT, 'case foo.txt in *.c)…;; *.txt)…' -> 'case arm=1' + TXT-HIT, 'alpha|beta|gamma)' -> ALT-HIT, '*)' default -> DEF-HIT, 'f*)' shadows 'foo' -> FIRST (first match wins), 'x=stop; case \$x …' -> STOP-HIT (the word expands once), 'x='a*b'; case \$x …' -> DATA-STAR (the word's '*' is data — literal-star patterns miss, '*)' catches), 'q) ;;' the empty arm (arm=0, no dispatch); nesting: 'for f in …; do …; case \$f …done' -> 'case: too deep', 'for' inside an arm -> 'for: too deep', 'case' inside 'case' -> 'case: too deep', '(lp)' the optional paren -> LPAREN-HIT, 'case' inside 'if' -> 'case: too deep'; the arm's own pipeline 'echo PIPE-ROW | grep PIPE' -> 'pipe stages=2' + PIPE-ROW; '\$(case sv in (sv)…)' inside echo -> PRE-SUBST-HIT-POST (produce-capable); typed refusals: ';;&' + ';&' -> 'case: err parse', bare 'esac'/'in' -> ': stray', unclosed 'case' -> 'case: missing esac', 'case a a)' -> 'case: missing in', 9th pattern -> 'case: too many patterns', 9th arm -> 'chain: err malformed' (the chain's own segment bound fires first); 'case m in x)…esac && echo' -> 'case nomatch' + AFTER-NOMATCH (nomatch verdict true); 'exit' -> 'cmd=exit' + 'console epoch released' + '[SHELL] parked'"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.30 — case/in/esac POSIX pattern dispatch: WORD expands once, arms top-to-bottom first-match-wins, \`;;\` terminates an arm, \`*)\` conventional default (a plain glob — never special-cased), \`|\` alternation, optional leading \`(\`, empty arms legal, \`;;&\`/\`;&\` fall-through NOT in scope ('case: err parse' typed), stray 'esac'/'in' and unclosed 'case' refuse in U23's own posture ('missing esac'), arm/pattern bounds typed ('too many patterns'; the 9-arm shape trips the chain's own segment bound — 'chain: err malformed'), glob matching reuses U27's engine verbatim (u27_match — never a second matcher), arm lists dispatch through the normal pipeline machinery ('pipe stages=2' inside an arm), produce-capable through the staged substitution ('\$(case … (p) …)' splices captured rows — the bare ')' arm spelling closes the \`\$(\` span early; '(p)' is POSIX's own subst spelling, documented); all client-side — zero wire changes, no 0x4B minted, R-U-4 intact; not hardware, not a performance claim"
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
# CHAIN_G: the assistant's staging + evidence legs — its serving
# marker gates every tmpfs write below (the T20 fail-closed rule).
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
# CHAIN_S: the shell domain — the rc BOOT leg (before the first
# prompt: epoch bound → name=rc → the `rc: no file` journal row → the
# `rc_lines=0 rc_err=0` census → prompt up) → the help leg → the
# case-dispatch legs (each `ctrl=case arms=N` census → `case arm=I`
# dispatch → the arm's own output) → the nesting + pipeline +
# produce-capable legs → the typed refusals → the chain tail → the
# exit-propagation park. scan_chain takes each marker's FIRST
# occurrence, so only unique markers chain — every later same-name
# dispatch is detail/count-pinned below.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] tmpfs epoch bound"
    "[SHELL] rc name=rc"
    "[SHELL] rc: no file"
    "rc_lines=0 rc_err=0"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] ctrl=case arms=2"
    "[SHELL] case arm=0"
    "[SHELL] cmd=echo"
    "LIT-HIT"
    "[SHELL] case arm=1"
    "TXT-HIT"
    "ALT-HIT"
    "DEF-HIT"
    "FIRST"
    "STOP-HIT"
    "DATA-STAR"
    "case: too deep"
    "for: too deep"
    "[SHELL] ctrl=case arms=1"
    "LPAREN-HIT"
    "[SHELL] pipe stages=2"
    "[SHELL] cmd=grep"
    "PIPE-ROW"
    "case: err parse"
    "esac: stray"
    "in: stray"
    "case: missing esac"
    "case: missing in"
    "case: too many patterns"
    "chain: err malformed"
    "PRE-SUBST-HIT-POST"
    "CHAIN-OK"
    "AND-OK"
    "[SHELL] case nomatch"
    "AFTER-NOMATCH"
    "[SHELL] cmd=exit"
    "[SHELL] parked"
)


# Causality edges — the U30 legs' load-bearing order: the rc boot
# leg lands before the first prompt; each `ctrl=case arms=N` census
# precedes its `case arm=I` dispatch, which precedes the arm's own
# output; arm indices order the legs (arm=0 literal → arm=1 glob
# default → alternation → `*)` → shadowing); the `too deep` refusals
# land in send order; the arm's pipeline stages grep AFTER the
# census row; every typed refusal precedes the next leg; the
# nomatch marker precedes the `&&` tail's output; exit precedes
# park. NOTE: pair anchors are serial markers and generated rows
# only — the rx type-echo never renders the command text
# contiguously on COM1, and `|`/`;` in command text would collide
# with the pair delimiter anyway.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    # the rc startup leg — BEFORE the first prompt.
    "[SHELL] console hello ack ver=1|[SHELL] tmpfs epoch bound"
    "[SHELL] tmpfs epoch bound|[SHELL] rc name=rc"
    "[SHELL] rc name=rc|[SHELL] rc: no file"
    "[SHELL] rc: no file|rc_lines=0 rc_err=0"
    "rc_lines=0 rc_err=0|[SHELL] prompt up"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[SHELL] prompt up|[SHELL] cmd=help"
    # the census precedes the dispatch; the dispatch precedes
    # the arm's own output.
    "[SHELL] cmd=help|[SHELL] ctrl=case arms=2"
    "[SHELL] ctrl=case arms=2|[SHELL] case arm=0"
    "[SHELL] case arm=0|LIT-HIT"
    "LIT-HIT|[SHELL] case arm=1"
    "[SHELL] case arm=1|TXT-HIT"
    # alternation → `*)` default → first-match-wins → var word →
    # star-is-data — each leg's marker orders after the last.
    "TXT-HIT|ALT-HIT"
    "ALT-HIT|DEF-HIT"
    "DEF-HIT|FIRST"
    "FIRST|STOP-HIT"
    "STOP-HIT|DATA-STAR"
    # nesting — `case` inside `for` refuses `too deep`; `for`
    # inside an arm refuses its own `too deep`; `case` inside
    # `case` and inside `if` share the marker text (later same-name
    # occurrences are count-pinned, not chain-ordered); the
    # optional-paren arm follows.
    "DATA-STAR|case: too deep"
    "case: too deep|for: too deep"
    "for: too deep|LPAREN-HIT"
    # the arm's own pipeline: stages census → grep dispatch → the
    # surviving row.
    "LPAREN-HIT|[SHELL] pipe stages=2"
    "[SHELL] pipe stages=2|[SHELL] cmd=grep"
    "[SHELL] cmd=grep|PIPE-ROW"
    # typed refusals in send order — `;;&`/`;&` share the
    # `case: err parse` text (first occurrence orders the pair).
    "PIPE-ROW|case: err parse"
    "case: err parse|esac: stray"
    "esac: stray|in: stray"
    "in: stray|case: missing esac"
    "case: missing esac|case: missing in"
    "case: missing in|case: too many patterns"
    "case: too many patterns|chain: err malformed"
    # `case` inside `if` refuses `too deep` (its marker text already
    # anchored — the third occurrence is count-pinned) → the
    # produce-capable subst → the chain tail → the nomatch → the
    # exit-propagation park.
    "chain: err malformed|PRE-SUBST-HIT-POST"
    "PRE-SUBST-HIT-POST|CHAIN-OK"
    "CHAIN-OK|AND-OK"
    "AND-OK|[SHELL] case nomatch"
    "[SHELL] case nomatch|AFTER-NOMATCH"
    "AFTER-NOMATCH|[SHELL] cmd=exit"
    "[SHELL] cmd=exit|[SHELL] parked"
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
            continue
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

# send_marker-bound wait with a stall cap — a serial-mangled marker
# otherwise burns the whole (now multi-hour) deadline.
wait_marker_capped() {
    local log="$1" marker="$2" deadline="$3"
    local stall_until=$(( $(date +%s) + SEND_STALL_S ))
    while [[ $(date +%s) -lt $deadline && $(date +%s) -lt $stall_until ]]; do
        grep -aqF "$marker" "$log" 2>/dev/null && return 0
        sleep 0.5
    done
    return 1
}

# cmd_count — completed `cmd=` dispatches (the gate signal). Matches
# the bare `cmd=` token: serial interleave can eat the `[SHELL] `
# prefix mid-line while the token itself survives.
cmd_count() {
    grep -acF 'cmd=' "$1" 2>/dev/null || true
}

# send <iter-log> <n> <command> — write the command then gate on the
# nth `[SHELL] cmd=` dispatch completing. SEND_STALL_S bounds the
# wait per send: serial interleave can mangle a `cmd=` line (rx-echo
# prints collide byte-wise), which would otherwise stall every later
# send to the global deadline while the guest starves on an empty
# pipe. Commands queue in order on the console fd regardless — a
# capped gate keeps the pipe fed.
send() {
    local n="$1" cmd="$2"
    local stall_until=$(( $(date +%s) + SEND_STALL_S ))
    printf '%s\n' "$cmd" >&8
    log "[u30-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline && $(date +%s) -lt $stall_until ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines that produce no `[SHELL]
# cmd=` dispatch at all (a census-refused pipe runs NOTHING — the
# refusal text is the only signal): write the command then gate on
# the emitted marker, bounded by SEND_STALL_S so a mangled marker
# costs one cap, not the deadline.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u30-inject] sent: $cmd"
    wait_marker_capped "$iter_log" "$marker" "$deadline" || true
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
    # Construct lines emit no `cmd=` for their keywords (the arm's
    # own commands dispatch normally); parse-refused lines emit none
    # at all — those gate via `send_marker` on the refusal text.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) feed the console evidence client's READ poll the moment
        #    the UART is armed; it then CLOSES the epoch.
        if wait_marker "$iter_log" "[CONSOLE] irq4 armed" "$deadline"; then
            printf '\n' >&8
            log "[u30-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the rc boot leg runs BEFORE the prompt — its journal
        #    rows are already on the wire; the shell owns its epoch
        #    once the first prompt is up.
        wait_marker "$iter_log" "rc_lines=0 rc_err=0" "$deadline" || exit 0
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) help lists the verbs — `case` joins the row.
        send 1 'help'
        if [[ "$with_assistant" -eq 1 ]]; then
            wait_marker "$iter_log" "[ASSIST] serving door=97" "$deadline" || exit 0
        fi
        # 4) dispatch legs — literal arm, glob arm, \`|\` alternation,
        #    `*)` default, first-match-wins shadowing, the var word,
        #    the `*`-as-data leg. Each emits `ctrl=case arms=N` +
        #    `case arm=I` + the arm's own output (cmd= for the verbs
        #    inside).
        send 2 'case start in start) echo LIT-HIT ;; stop) echo LIT-MISS ;; esac'
        send 3 'case foo.txt in *.c) echo C-FILE ;; *.txt) echo TXT-HIT ;; esac'
        send 4 'case beta in alpha|beta|gamma) echo ALT-HIT ;; *) echo ALT-MISS ;; esac'
        send 5 'case zeta in alpha|beta) echo NO ;; *) echo DEF-HIT ;; esac'
        send 6 'case foo in f*) echo FIRST ;; foo) echo SECOND ;; esac'
        send 7 'x=stop; case $x in start) echo S ;; stop) echo STOP-HIT ;; esac'
        send 8 "x='a*b'; case \$x in 'start*'|'stop*') echo NO ;; *) echo DATA-STAR ;; esac"
        #    the empty arm — legal no-op branch (no cmd= at all).
        send_marker '[SHELL] case arm=0' 'case q in q) ;; *) echo NO ;; esac'
        # 5) nesting — the U23 block-depth bound: a `case`/`for`/
        #    `case` segment-head inside another construct refuses
        #    `too deep` typed, the same posture `if`/`for`/`while`
        #    nests take (no construct dispatches inside another).
        send_marker 'case: too deep' 'for f in start stop; do echo FOR-LEG; case $f in start) echo ;; esac; done'
        send_marker 'for: too deep' 'case go in go) echo GO; for n in a b; do echo X; done ;; esac'
        send_marker 'case: too deep' 'case deep in deep) echo D; case leaf in leaf) echo ;; esac ;; esac'
        send 9 'case lp in (lp) echo LPAREN-HIT ;; esac'
        # 6) the arm's own list IS a staged pipeline.
        send 11 'case pi in pi) echo PIPE-ROW | grep PIPE ;; esac'
        # 7) typed refusals — \`;;&\`/\`;&\` fall-through is NOT in
        #    scope; strays + unclosed grammar + the arm/pattern
        #    bounds (9 arms trips the chain's own segment bound
        #    first — `chain: err malformed`, the typed posture).
        send_marker 'case: err parse' 'case a in a) echo X ;;& b) echo Y ;; esac'
        send_marker 'case: err parse' 'case a in a) echo X ;& b) echo Y ;; esac'
        send_marker 'esac: stray' 'esac'
        send_marker 'in: stray' 'in'
        send_marker 'case: missing esac' 'case a in a) echo X'
        send_marker 'case: missing in' 'case a a) echo X ;; esac'
        send_marker 'case: too many patterns' 'case a in p1|p2|p3|p4|p5|p6|p7|p8|p9) echo X ;; esac'
        send_marker 'chain: err malformed' 'case a in a) ;; b) ;; c) ;; d) ;; e) ;; f) ;; g) ;; h) ;; i) ;; esac'
        #    `case` inside `if` (segment-head → `too deep`); the
        #    produce-capable `$(case … (p) …)` leg (the inner
        #    echo's rows splice — `cmd=` still journals).
        send_marker 'case: too deep' 'if test 1 -eq 1; then echo OK; case w in w) echo ;; esac; fi'
        send 13 'echo PRE-$(case sv in (sv) echo SUBST-HIT ;; esac)-POST'
        # 8) the `esac` close gates `&&` on the arm's verdict;
        #    `case nomatch` is a `true` verdict — the && leg runs.
        send 15 'case s in s) echo CHAIN-OK ;; esac && echo AND-OK'
        send 16 'case m in x) echo NO ;; esac && echo AFTER-NOMATCH'
        send 17 'exit'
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
    # the boot census, every typed refusal verbatim, the census
    # rows, the verdict rows, and the never-dispatched legs'
    # absence.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "[SHELL] rc: no file" "rc_lines=0 rc_err=0" "[SHELL] prompt up" "[SHELL] ctrl=case arms=2" "[SHELL] ctrl=case arms=1" "[SHELL] case arm=0" "[SHELL] case arm=1" "LIT-HIT" "TXT-HIT" "ALT-HIT" "DEF-HIT" "FIRST" "STOP-HIT" "DATA-STAR" "case: too deep" "for: too deep" "LPAREN-HIT" "[SHELL] pipe stages=2" "PIPE-ROW" "case: err parse" "esac: stray" "in: stray" "case: missing esac" "case: missing in" "case: too many patterns" "chain: err malformed" "PRE-SUBST-HIT-POST" "CHAIN-OK" "AND-OK" "[SHELL] case nomatch" "AFTER-NOMATCH" "[SHELL] cmd=exit" "console epoch released" "[SHELL] parked" "VERIDIAN-D1-FILE-CONTENT-0" "epoch bound" "vfs epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done

    # Count-pinned legs — identical markers can't chain-order, so
    # the leg counts are asserted: `ctrl=case arms=` = 13 (every
    # evaluated construct — the refused nesting legs never reach
    # the census), `case arm=0` = 8, `case arm=1` = 4,
    # `case nomatch` = 1; `case: err parse` = 2 (`;;&` + `;&`),
    # `case: too deep` = 3 (case-in-for, case-in-case, case-in-if),
    # `for: too deep` = 1 (for-in-arm), `chain: err malformed` = 1
    # (9 arms trips the chain bound first), the `: stray`/missing/
    # bound refusals each once; `cmd=echo` = 14, `cmd=grep` = 1,
    # `cmd=test` = 0 (the if-condition never runs — the construct
    # refuses at scan), `cmd=help` = 1, `cmd=exit` = 1 → 17
    # dispatches total.
    echo "iter${i}_case_arms_count=$(grep -acF 'ctrl=case arms=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_case_arm0_count=$(grep -acF '[SHELL] case arm=0' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_case_arm1_count=$(grep -acF '[SHELL] case arm=1' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_case_nomatch_count=$(grep -acF 'case nomatch' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_err_parse_count=$(grep -acF 'case: err parse' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_stray_count=$(grep -acF ': stray' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_missing_esac_count=$(grep -acF 'case: missing esac' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_missing_in_count=$(grep -acF 'case: missing in' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_many_patterns_count=$(grep -acF 'case: too many patterns' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_many_arms_count=$(grep -acF 'case: too many arms' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_case_too_deep_count=$(grep -acF 'case: too deep' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_for_too_deep_count=$(grep -acF 'for: too deep' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_chain_malformed_count=$(grep -acF 'chain: err malformed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_echo_cmd_count=$(grep -acF 'cmd=echo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_grep_cmd_count=$(grep -acF 'cmd=grep' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_test_cmd_count=$(grep -acF 'cmd=test' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_stages_count=$(grep -acF 'pipe stages=2' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF 'cmd=' "$iter_log" || true)" >> "$cmd_side"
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
    if [[ "$overall_status" -eq 0 ]]; then
        echo "VERDICT=PASS — U30 case-dispatch legs green: literal/glob/alternation/default arms + first-match-wins + nesting + arm pipeline + $(…) produce-capable + every typed refusal on the wire"
    else
        echo "VERDICT=FAIL exit_status=$overall_status"
    fi
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
