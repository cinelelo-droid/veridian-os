#!/usr/bin/env bash
# check-boot-smoke.sh — TCG boot-smoke gate (feat/tcg-gate, OPTIONAL).
#
# The lane program's host gates (r01a-host pins, check-abi-freeze, cargo
# check/test) all validate source shape — they cannot see runtime shape.
# Three consecutive critical findings (PM_PACK_SCRATCH_SLOT collision,
# GRANT-less sentinel, slot-498 dual claim) were runtime-only and
# invisible to every host gate. This script closes that gap: it boots
# the real image under QEMU TCG (no KVM needed) on the default manifest
# profile, captures the serial wire, and asserts the bring-up actually
# happened.
#
# THE UART-CLAIM REALITY (why this gate has two marker modes):
# kernel/src/serial.rs diverts SYS_PRINT output into an 8192-byte held
# ring the moment any live thread's allowed_io_ranges intersect COM1
# [0x3F8,0x3FF] — the console domain holds exactly that range for the
# life of the boot, so on the default profile `[uart] claimed by <tid>`
# fires mid-boot and every later `[X] ...` debug marker leaves the
# wire. What remains observable is the console domain's own UART
# writes: the `U3WIRE` banner, the `veridian> ` prompt, and shell
# command output. The gate therefore runs in one of two modes,
# auto-detected on the wire:
#
#   * claimed mode (current default profile): assert the pre-claim
#     init spine (initramfs -> registry -> vblk -> vfs -> console
#     spawns, program-ordered and provably before the claim can bind),
#     then prove the post-claim surfaces via the UART-direct path:
#     `U3WIRE`, `veridian> ` (console+shell serving), and injected
#     `ls`/`ps` answers — `vfs:`/processes rows mean the registry
#     lookup, vfs mount+serving, and pm door all work. bootcheck's
#     own markers are held in the ring in this mode — its evidence is
#     transitively the absence of forbidden lines plus a live prompt
#     (documented limit, see docs/tracku/TCG-GATE.md).
#   * unclaimed mode (profiles/kernels without a COM1 grant): assert
#     the full SYS_PRINT marker set — extended init spine through the
#     pm delegation prints, the pm trio (pack mapped -> door armed ->
#     registered as pm), profile-conditional choreo markers, and the
#     racing-domain presence set.
#
# Forbidden scan in BOTH modes: any line containing FATAL, PANIC,
# panic, FAIL, or unhandled fails the run even if markers completed —
# FATAL arms guard the pack build, the choreo doorbell retype/copy,
# and pm's pack mount, the exact wedge class this gate exists to
# catch. (Under claimed mode a post-claim FATAL is itself diverted —
# its wedge effect still fails the terminal markers.)
#
# Exit codes:
#   0  PASS — all mode-appropriate markers observed, no forbidden line.
#   2  BOOT-FAIL — QEMU ran but a marker went missing/out-of-order, a
#      forbidden line fired, or QEMU died early.
#   3  HARNESS-FAIL — build/tooling/environment error before evidence.
#
# Usage: tools/check-boot-smoke.sh [--timeout S] [--features F]
#        [--init-features F] [--with-assistant] [--skip-build]
#        [--esp DIR] [--disk IMG] [--log PATH] [--memory MiB]
#        [--display] [--keep] [-h|--help]
#
# NOT wired into check-abi-freeze or CI — TCG runtime cost + QEMU
# availability make that an orchestrator decision. Optional by design.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
project_root="$(cd -- "$script_dir/.." && pwd)"
cd "$project_root"

# --- configuration ----------------------------------------------------
timeout_s="${TCG_SMOKE_TIMEOUT:-900}"
kernel_features="${TCG_SMOKE_KERNEL_FEATURES:-r02b-i1-logical-topology,pci-program,iommu-program-confirm}"
init_features="${TCG_SMOKE_INIT_FEATURES:-blk-conf-profile}"
with_assistant=0
skip_build=0
keep_artifacts=0
show_display=0
memory_mib=256
esp_dir=""
blk_disk=""
log_path=""
run_root="${RUN_ROOT:-$project_root/target/runs}"
stamp="$(date +%Y%m%d-%H%M%S)"
boot_dir="$run_root/boot-smoke-$stamp"

EXIT_PASS=0
EXIT_BOOT_FAIL=2
EXIT_HARNESS_FAIL=3

usage() {
    sed -n '2,60p' "$0"
    exit "${1:-0}"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --timeout)        timeout_s="$2"; shift 2 ;;
        --features)       kernel_features="$2"; shift 2 ;;
        --init-features)  init_features="$2"; shift 2 ;;
        --with-assistant) with_assistant=1; shift ;;
        --skip-build)     skip_build=1; shift ;;
        --esp)            esp_dir="$2"; shift 2 ;;
        --disk)           blk_disk="$2"; shift 2 ;;
        --log)            log_path="$2"; shift 2 ;;
        --memory)         memory_mib="$2"; shift 2 ;;
        --display)        show_display=1; shift ;;
        --keep)           keep_artifacts=1; shift ;;
        -h|--help)        usage 0 ;;
        *) echo "check-boot-smoke: unknown flag $1" >&2; usage 3 ;;
    esac
done

[[ -z "$esp_dir" ]]  && esp_dir="$boot_dir/esp"
[[ -z "$blk_disk" ]] && blk_disk="$boot_dir/d1.img"
[[ -z "$log_path" ]] && log_path="$boot_dir/serial.log"
cmd_side="$boot_dir/boot-smoke.cmd.txt"
serial_base="${log_path%.log}.com1"
mkdir -p "$boot_dir" "$esp_dir" "$(dirname "$serial_base")"

say() { echo "[check-boot-smoke] $*"; }
die_harness() { say "HARNESS-FAIL: $*"; echo "harness_fail=$*" >> "$cmd_side"; exit $EXIT_HARNESS_FAIL; }

# --- marker lists (mirror r_tcg_gate.rs — keep in lockstep) -----------
# Pre-claim init spine: init's spawn sweep is program-order single-
# threaded, and every entry is provably emitted before console's
# provider thread can bind COM1 — so an ordered scan is a strict
# proof regardless of claim mode.
SMOKE_SPINE=(
    "[init] Initramfs loaded successfully at ring 3!"
    "[init] Found and spawning 'registry.elf' (Naming Server)..."
    "[loader] Spawning driver domain 'virtio_blk_driver.elf'"
    "[loader] Spawning driver domain 'vfs_server.elf'"
    "[loader] Spawning driver domain 'console.elf'"
)

# Unclaimed-mode extended spine: post-console spawn prints race the
# claim bind, so they are required only when the wire stays open.
SMOKE_SPINE_EXT=(
    "[loader] Spawning driver domain 'tmpfs.elf'"
    "[loader] Spawning driver domain 'shell.elf'"
    "[loader] Spawning driver domain 'bootcheck.elf'"
    "[init] Found and spawning 'pm.elf' (process manager)..."
    "[loader] Spawning driver domain 'pm.elf'"
    "[SPAWN] delegation pack delivered"
    "[SPAWN] pm delegated (pack + registry endpoint)"
)

# pm/src/main.rs -> pack::mount() -> spawn_door::serve(): serial.
PM_CHAIN=(
    "[SPAWN] delegation pack mapped (frames+seeds)"
    "[SPAWN] door thread armed"
    "[SPAWN] registered as pm"
)

# Racing domains (unclaimed mode): presence-only, never ordered.
SMOKE_PRESENCE=(
    "[bootcheck] up"
    "[REG] reply-failure tolerated: PASS"
    "[D3] vfs server: mount ok"
    "[VFS] serving"
    "[CONSOLE] provider ready"
    "[SHELL] prompt up"
)

# Choreo expectations are profile-conditional (see script header).
CHOREO_EXPECT=()
if [[ ",${init_features}," == *",blk-conf-profile,"* ]]; then
    CHOREO_EXPECT+=(
        "[init-svc] svc choreo suppressed (blk-conf profile)"
        "[bootcheck] choreo: no doorbell cap - no program pending"
    )
else
    CHOREO_EXPECT+=(
        "bundle installed"
        "[init-svc] choreo up"
    )
fi

# Claimed-mode UART-direct markers: written by the console domain via
# ioport writes, not SYS_PRINT — they survive the claim.
UART_MARKERS=(
    "U3WIRE"
    "veridian> "
)
# Injected-probe answers (claimed mode): `ls` proves registry + vfs +
# tmpfs serving; `ps` proves the pm door LIST path serves.
PROBE_LS_MARKER="vfs:"
PROBE_PS_MARKER="processes (pm door LIST):"
# How long to wait for probe answers once injected. The RX path
# (UART DR IRQ -> rx drain -> ring -> shell READ) answers within a
# minute on a healthy boot; the window exists so a wedged input path
# surfaces as BOOT-FAIL quickly instead of riding the full timeout.
probe_window_s="${TCG_SMOKE_PROBE_TIMEOUT:-300}"

# Forbidden shapes: uppercase-only so OVMF's lowercase "failed to load
# Boot0001" probe noise cannot false-positive; FATAL/PANIC prints are
# the guarded wedge paths this gate exists to catch.
FORBIDDEN_PATTERNS=(
    "FATAL"
    "PANIC"
    "panic"
    "FAIL"
    "unhandled"
)

# --- preflight --------------------------------------------------------
command -v qemu-system-x86_64 >/dev/null || die_harness "qemu-system-x86_64 not found"
command -v python3 >/dev/null            || die_harness "python3 not found"
objcopy="$(command -v llvm-objcopy || command -v objcopy || true)"
[[ -n "$objcopy" ]]                      || die_harness "objcopy/llvm-objcopy not found"
command -v cargo >/dev/null              || die_harness "cargo not found"
[[ -f manifest/userland.toml ]]          || die_harness "manifest/userland.toml missing"
[[ -f tools/build_d1_disk.py ]]          || die_harness "tools/build_d1_disk.py missing"

# OVMF: pflash pair preferred (matches run-userland-tcg.sh).
ovmf_code="${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}"
ovmf_vars_tmpl="${OVMF_VARS:-/usr/share/OVMF/OVMF_VARS_4M.fd}"
ovmf_args=()
if [[ -f "$ovmf_code" && -f "$ovmf_vars_tmpl" ]]; then
    cp "$ovmf_vars_tmpl" "$boot_dir/OVMF_VARS.fd"
    ovmf_args=(
        -drive "if=pflash,format=raw,unit=0,file=$ovmf_code,readonly=on"
        -drive "if=pflash,format=raw,unit=1,file=$boot_dir/OVMF_VARS.fd"
    )
else
    die_harness "OVMF pflash pair not found (set OVMF_CODE/OVMF_VARS)"
fi

say "run dir: $boot_dir"
say "kernel features: $kernel_features"
say "init features:   $init_features"
say "timeout:         ${timeout_s}s"

# --- build ------------------------------------------------------------
AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
INIT_RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

build_one() { # <package> <rustflags> <features>
    local pkg="$1" flags="$2" feats="$3"
    local args=(build --release -p "$pkg" --target x86_64-unknown-none)
    [[ -n "$feats" ]] && args+=(--features "$feats")
    if [[ -n "$flags" ]]; then
        RUSTFLAGS="$flags" cargo "${args[@]}" >>"$boot_dir/build.log" 2>&1 \
            || die_harness "cargo build failed for $pkg (see $boot_dir/build.log)"
    else
        cargo "${args[@]}" >>"$boot_dir/build.log" 2>&1 \
            || die_harness "cargo build failed for $pkg (see $boot_dir/build.log)"
    fi
}

if [[ "$skip_build" -eq 0 ]]; then
    say "building bootloader + kernel + init + manifest members (release)"
    cargo build --release -p veridian-bootloader --target x86_64-unknown-uefi \
        >>"$boot_dir/build.log" 2>&1 \
        || die_harness "bootloader build failed (see $boot_dir/build.log)"
    build_one veridian-kernel "" "$kernel_features"
    build_one init "$INIT_RUSTFLAGS" "$init_features"

    # Manifest members: every service + program in the default profile;
    # optional members only when asked for. init ships via its own
    # linker script (built above), not the agent recipe.
    while IFS='|' read -r m_name m_kind m_elf m_pkg m_run m_feats m_opt; do
        [[ "$m_name" =~ ^#.*$ || -z "$m_name" ]] && continue
        [[ "$m_name" == "init" ]] && continue
        if [[ "$m_opt" == "yes" && "$with_assistant" -eq 0 ]]; then
            say "  skip optional member: $m_name"
            continue
        fi
        feats="$m_feats"
        say "  build $m_name ($m_pkg)${feats:+ features=$feats}"
        build_one "$m_pkg" "$AGENT_RUSTFLAGS" "$feats"
    done < <(python3 tools/manifest.py members)
fi

# --- stage ESP + D1 disk ----------------------------------------------
say "staging ESP"
mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
BOOTLOADER_EFI="$cargo_target/x86_64-unknown-uefi/release/veridian-bootloader.efi"
KERNEL_ELF="$cargo_target/x86_64-unknown-none/release/veridian-kernel"
INIT_ELF="$cargo_target/x86_64-unknown-none/release/init"
for f in "$BOOTLOADER_EFI" "$KERNEL_ELF" "$INIT_ELF"; do
    [[ -f "$f" ]] || die_harness "missing build artifact $f (drop --skip-build?)"
done
cp "$BOOTLOADER_EFI" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
"$objcopy" -O binary "$KERNEL_ELF" "$esp_dir/EFI/veridian/kernel.bin" \
    || die_harness "objcopy kernel.bin failed"
cp "$INIT_ELF" "$esp_dir/EFI/veridian/init.elf"

# initramfs.tar: every manifest member EXCEPT init (ESP-staged, not a
# tar member). Tar carries each binary under its declared elf name —
# the package name is the build artifact, not the elf name.
initramfs_dir="$boot_dir/initramfs"
rm -rf "$initramfs_dir"; mkdir -p "$initramfs_dir"
tar_entries=()
while IFS='|' read -r m_name m_kind m_elf m_pkg m_run m_feats m_opt; do
    [[ "$m_name" =~ ^#.*$ || -z "$m_name" ]] && continue
    [[ "$m_kind" == "init" ]] && continue
    [[ "$m_opt" == "yes" && "$with_assistant" -eq 0 ]] && continue
    elf_base="$(basename "$m_elf")"
    built="$cargo_target/x86_64-unknown-none/release/$m_pkg"
    [[ -f "$built" ]] || die_harness "missing member ELF $built (package $m_pkg)"
    cp "$built" "$initramfs_dir/$elf_base"
    tar_entries+=("$elf_base")
done < <(python3 tools/manifest.py members)
[[ "${#tar_entries[@]}" -gt 0 ]] || die_harness "manifest staged no members"
(cd "$initramfs_dir" && tar --format=ustar -cf "$esp_dir/EFI/veridian/initramfs.tar" "${tar_entries[@]}") \
    || die_harness "initramfs tar failed"
say "staged ${#tar_entries[@]} initramfs members"

if [[ ! -f "$blk_disk" ]]; then
    python3 tools/build_d1_disk.py "$blk_disk" >>"$boot_dir/build.log" 2>&1 \
        || die_harness "build_d1_disk failed"
fi

# --- boot under TCG ---------------------------------------------------
# `-chardev pipe` backend — com1.out carries the guest's TX stream
# (kernel serial while unclaimed + the console domain's UART writes),
# com1.in accepts injected command bytes (guest RX). QEMU opens .in
# first and blocks until a writer exists; the held `exec 8<>` fd
# satisfies that. .out needs a reader — the background `cat` drain.
rm -f "${serial_base}.in" "${serial_base}.out"
mkfifo "${serial_base}.in" "${serial_base}.out"
exec 8<>"${serial_base}.in"

qemu_args=(
    -accel tcg
    -cpu max
    -machine q35
    -m "${memory_mib}M"
    -smp 1
    -no-reboot
    -no-shutdown
    -device intel-iommu,intremap=on,caching-mode=on
    -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on
    -drive "if=none,id=testdrv,format=raw,file=$blk_disk"
    -drive "format=raw,file=fat:rw:$esp_dir"
    -chardev "pipe,id=com1,path=$serial_base"
    -serial chardev:com1
)
if [[ "$show_display" -eq 0 ]]; then
    qemu_args+=(-display none -vga none)
fi
qemu_args+=("${ovmf_args[@]}")

{
    echo "TIMESTAMP: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "BRANCH: $(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
    echo "BASE: $(git rev-parse HEAD 2>/dev/null || echo unknown)"
    echo "COMMAND: qemu-system-x86_64 ${qemu_args[*]}"
    echo "TIMEOUT: ${timeout_s}s"
    echo "FEATURES: kernel=$kernel_features init=$init_features assistant=$with_assistant"
    echo "serial_backend=-chardev pipe,id=com1,path=$serial_base (-serial chardev:com1)"
} >> "$cmd_side"

say "booting under TCG (log: $log_path)"
: > "$log_path"
qemu-system-x86_64 "${qemu_args[@]}" &
qpid=$!
echo "QEMU_PID: $qpid" >> "$cmd_side"
cat "${serial_base}.out" >> "$log_path" &
cat_pid=$!

kill_qemu() {
    kill "$qpid" 2>/dev/null || true
    kill "$cat_pid" 2>/dev/null || true
    wait "$qpid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true
}
trap kill_qemu EXIT INT TERM

# scan_log <kind> <markers...> — writes findings to the sidecar.
# kind=ordered: each marker must appear after the previous marker's
# line; kind=presence: each marker must appear anywhere.
scan_log() {
    local kind="$1"; shift
    local -a markers=("$@")
    local prev_line=0 ok=1 m line
    for m in "${markers[@]}"; do
        line="$(grep -anF "$m" "$log_path" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
        if [[ -z "$line" ]]; then
            echo "marker_missing=$m" >> "$cmd_side"
            say "MISSING marker: $m"
            ok=0
        elif [[ "$kind" == "ordered" && "$line" -le "$prev_line" ]]; then
            echo "marker_out_of_order=$m@$line" >> "$cmd_side"
            say "OUT-OF-ORDER marker: $m (line $line <= $prev_line)"
            ok=0
        else
            prev_line="$line"
        fi
    done
    return $((1 - ok))
}

forbidden_hit() {
    grep -anF -f <(printf '%s\n' "${FORBIDDEN_PATTERNS[@]}") "$log_path" | head -1 || true
}

wire_has() { grep -aqF "$1" "$log_path" 2>/dev/null; }

deadline=$(( $(date +%s) + timeout_s ))
verdict=""
claim_mode="pending"
probes_sent=0
probe_deadline=0
lf_sent=0
while [[ $(date +%s) -lt $deadline ]]; do
    if ! kill -0 "$qpid" 2>/dev/null; then
        wait "$qpid" || true
        verdict="qemu-exited"
        break
    fi
    if [[ -n "$(forbidden_hit)" ]]; then
        verdict="forbidden-line"
        break
    fi
    # The console evidence client holds the door epoch in a
    # 1<<22-iteration READ poll until a byte arrives; U3WIRE on the
    # wire proves the provider write leg is live and the poll is
    # imminent — feed LF now so the epoch closes fast and the shell
    # isn't queued behind ~4M TCG IPC rounds. Harmless at the prompt
    # (a bare LF re-prompts).
    if [[ "$lf_sent" -eq 0 ]] && wire_has "U3WIRE"; then
        printf '\n' >&8 || true
        lf_sent=1
        echo "lf_injected=1" >> "$cmd_side"
        say "fed LF to console evidence client (closes the READ-poll epoch)"
    fi
    # Mode detection: once the claim marker lands, post-claim SYS_PRINT
    # markers are gone for good — commit to the UART-direct evidence set.
    if [[ "$claim_mode" == "pending" ]] && wire_has "[uart] claimed by"; then
        claim_mode="claimed"
        say "UART claimed — switching to UART-direct evidence set"
        echo "mode=claimed" >> "$cmd_side"
    fi
    if [[ "$claim_mode" == "claimed" ]]; then
        all_seen=1
        for m in "${SMOKE_SPINE[@]}" "${UART_MARKERS[@]}"; do
            wire_has "$m" || { all_seen=0; break; }
        done
        if [[ "$all_seen" -eq 1 && "$probes_sent" -eq 0 ]]; then
            # Prompt is up — inject the pm/vfs probes. Commands ride the
            # console rx path; answers come back via console UART writes.
            printf 'ls\n' >&8 || true
            sleep 2
            printf 'ps\n' >&8 || true
            probes_sent=1
            probe_deadline=$(( $(date +%s) + probe_window_s ))
            echo "probes_injected=ls,ps" >> "$cmd_side"
            say "probes injected: ls, ps"
        fi
        if [[ "$probes_sent" -eq 1 ]] && wire_has "$PROBE_LS_MARKER" && wire_has "$PROBE_PS_MARKER"; then
            verdict="markers-complete"
            break
        fi
        if [[ "$probe_deadline" -gt 0 && $(date +%s) -ge $probe_deadline ]]; then
            verdict="probes-unanswered"
            break
        fi
    else
        all_seen=1
        for m in "${SMOKE_SPINE[@]}" "${SMOKE_SPINE_EXT[@]}" "${PM_CHAIN[@]}" "${SMOKE_PRESENCE[@]}" "${CHOREO_EXPECT[@]}" "veridian> "; do
            wire_has "$m" || { all_seen=0; break; }
        done
        if [[ "$all_seen" -eq 1 ]]; then
            claim_mode="unclaimed"
            echo "mode=unclaimed" >> "$cmd_side"
            verdict="markers-complete"
            break
        fi
    fi
    sleep 2
done
[[ -z "$verdict" ]] && verdict="timeout"
kill_qemu
trap - EXIT INT TERM
exec 8>&- || true

say "qemu stop reason: $verdict (mode: $claim_mode)"
echo "stop_reason=$verdict" >> "$cmd_side"
echo "log_bytes=$(wc -c < "$log_path" | tr -d ' ')" >> "$cmd_side"
echo "log_sha256=$(sha256sum "$log_path" | awk '{print $1}')" >> "$cmd_side"

# --- evaluate ---------------------------------------------------------
fail=0
hit="$(forbidden_hit)"
if [[ -n "$hit" ]]; then
    say "FORBIDDEN line: $hit"
    echo "forbidden=$hit" >> "$cmd_side"
    fail=1
fi

scan_log ordered "${SMOKE_SPINE[@]}" || fail=1

if [[ "$claim_mode" == "claimed" ]]; then
    scan_log presence "${UART_MARKERS[@]}" || fail=1
    scan_log presence "$PROBE_LS_MARKER" "$PROBE_PS_MARKER" || fail=1
else
    # Unclaimed (or the claim never bound): the full SYS_PRINT set is
    # required, plus the prompt.
    scan_log ordered  "${SMOKE_SPINE_EXT[@]}" || fail=1
    scan_log ordered  "${PM_CHAIN[@]}"         || fail=1
    scan_log presence "${SMOKE_PRESENCE[@]}"   || fail=1
    scan_log presence "${CHOREO_EXPECT[@]}"    || fail=1
    scan_log presence "veridian> "             || fail=1
fi

if [[ "$verdict" == "qemu-exited" ]]; then
    say "QEMU exited on its own before markers completed"
    echo "qemu_early_exit=1" >> "$cmd_side"
    fail=1
fi
if [[ "$verdict" == "probes-unanswered" ]]; then
    say "probes unanswered for ${probe_window_s}s — guest UART RX path silent"
    say "(console-side TX proved live by U3WIRE/prompt; suspect the IRQ4 -> rx-thread drain path)"
    echo "rx_silent=1" >> "$cmd_side"
    fail=1
fi

if [[ "$fail" -eq 0 ]]; then
    echo "VERDICT: PASS" >> "$cmd_side"
    say "PASS — boot smoke markers verified (mode=$claim_mode), no forbidden lines"
    [[ "$keep_artifacts" -eq 0 ]] && rm -rf "$initramfs_dir"
    exit $EXIT_PASS
fi

# Failure surfacing: which marker was expected vs what the wire last
# printed — the wedge point sits between the last spine hit and EOF.
say "BOOT-FAIL — expected markers vs last wire state:"
if [[ "$claim_mode" == "claimed" ]]; then
    report_markers=("${SMOKE_SPINE[@]}" "${UART_MARKERS[@]}" "$PROBE_LS_MARKER" "$PROBE_PS_MARKER")
else
    report_markers=("${SMOKE_SPINE[@]}" "${SMOKE_SPINE_EXT[@]}" "${PM_CHAIN[@]}"
                    "${SMOKE_PRESENCE[@]}" "${CHOREO_EXPECT[@]}" "veridian> ")
fi
for m in "${report_markers[@]}"; do
    grep -aqF "$m" "$log_path" || say "  expected-but-absent: $m"
done
say "  last 10 lines on the wire:"
tail -10 "$log_path" | sed 's/^/    | /'
echo "VERDICT: BOOT-FAIL (mode=$claim_mode)" >> "$cmd_side"
exit $EXIT_BOOT_FAIL
