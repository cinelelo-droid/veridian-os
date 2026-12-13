#!/usr/bin/env bash
# lifecycle-boot.sh — L3 task 3.1: process lifecycle in boot (plano-v2 §3 L3).
#
# Boots the real image (same device layout as tools/check-boot-smoke.sh:
# q35, intel-iommu, virtio-blk at the pinned slot, fat ESP, pipe serial)
# and drives the pm-door lifecycle over the shell console:
#
#   run hello      -> spawned hello pid=N state=live, wait pid=N running
#                     (hello parks in a yield loop, user/hello; the
#                     shell's bounded spawn_wait lapses to `running`)
#   run bye 7      -> spawned bye pid=M state=live, wait pid=M exited code=7
#   ps             -> row `pid N live hello` + budget footer
#   kill N         -> killed pid=N  (pm SPAWN_OP_KILL, checked TCB_DELETE)
#   ps             -> row `pid N kill hello`, bands used back down
#   run bye 7      -> relaunch: new pid, exited code=7
#
# Every marker is a console-domain UART write (single con_write in the
# shell), so the set survives the COM1 claim exactly like the smoke
# probes. The `ps` budget footers (`spawn bands used=L/T ...`) are
# copied into the sidecar as the task-3.2 band-counter readings.
#
# Resource budget (plano v1 §3.5 / plano-v2 §0.6): run under the QEMU
# slot flock (slot 1 for the native group) and keep
# CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-native +
# CARGO_BUILD_JOBS=3 for the build leg. The caller owns the slot:
#
#   flock /tmp/veridian-qemu-1.lock \
#     env RUN_ROOT=/path/runs pm/lifecycle-boot.sh --accel kvm
#   (or: tools/with-qemu-slot.sh 1 pm/lifecycle-boot.sh --accel kvm,
#    once lane9's wrapper lands on integration-next)
#
# Build leg (--build, default when no --esp is given) mirrors the
# recipe in tools/check-boot-smoke.sh @ 5eb7e7b75 (lane9 owns the
# canonical builder; this copy exists so the L3 scenario does not
# fork the smoke gate). --esp DIR reuses a staged ESP from a smoke
# --keep run and skips cargo entirely.
#
# Exit codes mirror check-boot-smoke.sh: 0 PASS, 2 BOOT-FAIL, 3 HARNESS-FAIL.
# A BOOT-FAIL whose log shows the banner + CONSOLE ERR streak with no
# prompt is classified signature=P0 (the known local-TCG block, plano-v2
# §1) in the sidecar; any other missing marker is signature=lifecycle.
set -uo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
project_root="$(cd -- "$script_dir/.." && pwd)"
cd "$project_root"

accel="${ACCEL:-}"
esp_dir=""
blk_disk=""
timeout_s=900
cycles=0
exhaust=0
step_timeout_s=120
memory_mib=256
do_build=1
kernel_features="${TCG_SMOKE_KERNEL_FEATURES:-r02b-i1-logical-topology,pci-program,iommu-program-confirm}"

usage() { sed -n '2,45p' "$0"; exit "${1:-0}"; }
while [[ $# -gt 0 ]]; do
    case "$1" in
        --accel) accel="$2"; shift 2 ;;
        --esp) esp_dir="$2"; do_build=0; shift 2 ;;
        --disk) blk_disk="$2"; shift 2 ;;
        --timeout) timeout_s="$2"; shift 2 ;;
        --step-timeout) step_timeout_s="$2"; shift 2 ;;
        --memory) memory_mib="$2"; shift 2 ;;
        --cycles) cycles="$2"; shift 2 ;;
        --exhaust) exhaust=1; shift ;;
        --build) do_build=1; shift ;;
        -h|--help) usage 0 ;;
        *) echo "lifecycle-boot: unknown flag $1" >&2; usage 3 ;;
    esac
done
[[ "$accel" == "kvm" || "$accel" == "tcg" ]] || {
    if python3 -c "import os,sys; sys.exit(0 if os.access('/dev/kvm', os.R_OK|os.W_OK) else 1)"; then
        accel="kvm"
    else
        accel="tcg"
    fi
}
[[ "$timeout_s" =~ ^[0-9]+$ && "$cycles" =~ ^[0-9]+$ && "$step_timeout_s" =~ ^[0-9]+$ && "$memory_mib" =~ ^[0-9]+$ ]] \
    || { echo "lifecycle-boot: HARNESS-FAIL non-numeric argument" >&2; exit 3; }
free_kb="$(df --output=avail -k / 2>/dev/null | tail -1 | tr -d ' ')"
if [[ "${free_kb:-0}" -lt 8388608 ]]; then
    echo "lifecycle-boot: HARNESS-FAIL disk ${free_kb}KB free < 8GB floor (plano-v2 s0.6)" >&2
    exit 3
fi

run_root="${RUN_ROOT:-$project_root/target/runs}"
stamp="$(date +%Y%m%d-%H%M%S)"
boot_dir="$run_root/lifecycle-$stamp"
mkdir -p "$boot_dir"
[[ -z "$esp_dir" ]] && esp_dir="$boot_dir/esp"
[[ -z "$blk_disk" ]] && blk_disk="$boot_dir/d1.img"
log_path="$boot_dir/serial.log"
cmd_side="$boot_dir/lifecycle.cmd.txt"
serial_base="${log_path%.log}.com1"

say() { echo "[lifecycle-boot] $*"; }
die_harness() { say "HARNESS-FAIL: $*"; echo "harness_fail=$*" >> "$cmd_side"; exit 3; }

{
    echo "TIMESTAMP: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "BRANCH: $(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
    echo "SHA: $(git rev-parse HEAD 2>/dev/null || echo unknown)"
    if [[ -n "$(git status --porcelain 2>/dev/null)" ]]; then echo "TREE: dirty"; else echo "TREE: clean"; fi
    echo "FLAGS: accel=$accel timeout=${timeout_s}s step_timeout=${step_timeout_s}s memory=${memory_mib}M build=$do_build esp=$esp_dir disk=$blk_disk cargo_target=${CARGO_TARGET_DIR:-unset}"
} > "$cmd_side"

command -v qemu-system-x86_64 >/dev/null || die_harness "qemu-system-x86_64 not found"
command -v python3 >/dev/null || die_harness "python3 not found"
objcopy="$(command -v llvm-objcopy || command -v objcopy || true)"
[[ -n "$objcopy" ]] || die_harness "objcopy/llvm-objcopy not found"
ovmf_code="${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}"
ovmf_vars_tmpl="${OVMF_VARS:-/usr/share/OVMF/OVMF_VARS_4M.fd}"
[[ -f "$ovmf_code" && -f "$ovmf_vars_tmpl" ]] || die_harness "OVMF pflash pair not found (set OVMF_CODE/OVMF_VARS)"

# --- build leg (mirrors check-boot-smoke.sh @ 5eb7e7b75) --------------
cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"
if [[ "$do_build" -eq 1 ]]; then
    command -v cargo >/dev/null || die_harness "cargo not found"
    [[ -f manifest/userland.toml && -f tools/build_d1_disk.py ]] || die_harness "manifest/tools missing"
    init_features="${TCG_SMOKE_INIT_FEATURES:-$(python3 tools/manifest.py members 2>/dev/null | awk -F'|' '$1 == "init" {print $6}' || true)}"
    AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
    INIT_RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
    say "building bootloader + kernel + init + manifest members (release)"
    cargo build --release -p veridian-bootloader --target x86_64-unknown-uefi >>"$boot_dir/build.log" 2>&1 \
        || die_harness "bootloader build failed (see $boot_dir/build.log)"
    env -u RUSTFLAGS cargo build --release -p veridian-kernel --target x86_64-unknown-none --features "$kernel_features" >>"$boot_dir/build.log" 2>&1 \
        || die_harness "kernel build failed (see $boot_dir/build.log)"
    RUSTFLAGS="$INIT_RUSTFLAGS" cargo build --release -p init --target x86_64-unknown-none ${init_features:+--features "$init_features"} >>"$boot_dir/build.log" 2>&1 \
        || die_harness "init build failed (see $boot_dir/build.log)"
    while IFS='|' read -r m_name m_kind m_elf m_pkg m_run m_feats m_opt; do
        [[ "$m_name" =~ ^#.*$ || -z "$m_name" || "$m_name" == "init" ]] && continue
        [[ "$m_opt" == "yes" ]] && continue
        say "  build $m_name ($m_pkg)"
        RUSTFLAGS="$AGENT_RUSTFLAGS" cargo build --release -p "$m_pkg" --target x86_64-unknown-none ${m_feats:+--features "$m_feats"} >>"$boot_dir/build.log" 2>&1 \
            || die_harness "build failed for $m_name (see $boot_dir/build.log)"
    done < <(python3 tools/manifest.py members)
fi

# --- stage ESP + D1 disk (same as smoke) -------------------------------
say "staging ESP"
mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
BOOTLOADER_EFI="$cargo_target/x86_64-unknown-uefi/release/veridian-bootloader.efi"
KERNEL_ELF="$cargo_target/x86_64-unknown-none/release/veridian-kernel"
INIT_ELF="$cargo_target/x86_64-unknown-none/release/init"
for f in "$BOOTLOADER_EFI" "$KERNEL_ELF" "$INIT_ELF"; do
    [[ -f "$f" ]] || die_harness "missing build artifact $f (drop --esp or build first)"
done
cp "$BOOTLOADER_EFI" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
"$objcopy" -O binary "$KERNEL_ELF" "$esp_dir/EFI/veridian/kernel.bin" || die_harness "objcopy kernel.bin failed"
cp "$INIT_ELF" "$esp_dir/EFI/veridian/init.elf"
initramfs_dir="$boot_dir/initramfs"
rm -rf "$initramfs_dir"; mkdir -p "$initramfs_dir"
tar_entries=()
while IFS='|' read -r m_name m_kind m_elf m_pkg m_run m_feats m_opt; do
    [[ "$m_name" =~ ^#.*$ || -z "$m_name" || "$m_kind" == "init" || "$m_opt" == "yes" ]] && continue
    elf_base="$(basename "$m_elf")"
    built="$cargo_target/x86_64-unknown-none/release/$m_pkg"
    [[ -f "$built" ]] || die_harness "missing member ELF $built (package $m_pkg)"
    cp "$built" "$initramfs_dir/$elf_base"
    tar_entries+=("$elf_base")
done < <(python3 tools/manifest.py members)
(cd "$initramfs_dir" && tar --format=ustar -cf "$esp_dir/EFI/veridian/initramfs.tar" "${tar_entries[@]}") \
    || die_harness "initramfs tar failed"
if [[ ! -f "$blk_disk" ]]; then
    python3 tools/build_d1_disk.py "$blk_disk" >>"$boot_dir/build.log" 2>&1 || die_harness "build_d1_disk failed"
fi

# --- boot ----------------------------------------------------------------
cp "$ovmf_vars_tmpl" "$boot_dir/OVMF_VARS.fd"
iommu_props="intremap=on,caching-mode=on"
if qemu-system-x86_64 -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    iommu_props="dma-translation=on,$iommu_props"
fi
rm -f "${serial_base}.in" "${serial_base}.out"
mkfifo "${serial_base}.in" "${serial_base}.out"
exec 8<>"${serial_base}.in"

# KVM + intel-iommu intremap: QEMU refuses kernel-irqchip=on with
# interrupt remapping and exits before any serial output — use
# split under KVM (L15 finding, L9 9.2 fix in check-boot-smoke.sh).
machine_prop="q35"
[[ "$accel" == "kvm" ]] && machine_prop="q35,kernel-irqchip=split"

qemu-system-x86_64 \
    -accel "$accel" -cpu max -machine "$machine_prop" -m "${memory_mib}M" -smp 1 \
    -no-reboot -no-shutdown \
    -device "intel-iommu,$iommu_props" \
    -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on \
    -drive "if=none,id=testdrv,format=raw,file=$blk_disk" \
    -drive "format=raw,file=fat:rw:$esp_dir" \
    -chardev "pipe,id=com1,path=$serial_base" -serial chardev:com1 \
    -display none \
    -drive "if=pflash,format=raw,unit=0,file=$ovmf_code,readonly=on" \
    -drive "if=pflash,format=raw,unit=1,file=$boot_dir/OVMF_VARS.fd" &
qpid=$!
cat "${serial_base}.out" >> "$log_path" &
cat_pid=$!
: > "$log_path"
echo "QEMU_PID: $qpid" >> "$cmd_side"
say "booting accel=$accel (log: $log_path)"

cleanup() {
    kill "$qpid" 2>/dev/null || true
    kill "$cat_pid" 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$qpid" 2>/dev/null || break; sleep 0.5; done
    kill -9 "$qpid" 2>/dev/null || true
    wait "$qpid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

deadline=$(( $(date +%s) + timeout_s ))
# wait_marker <fixed-string> <deadline-secs>: 0 when seen in the log tail.
wait_marker() {
    local marker="$1" until="$2"
    while [[ $(date +%s) -lt $until ]]; do
        kill -0 "$qpid" 2>/dev/null || return 1
        grep -aqF -- "$marker" "$log_path" 2>/dev/null && return 0
        sleep 1
    done
    return 1
}
# marker_after <fixed-string> <byte-offset>: first match strictly after offset.
marker_after() {
    tail -c +"$(( $2 + 1 ))" "$log_path" 2>/dev/null | grep -aqF -- "$1"
}
log_size() { wc -c < "$log_path" 2>/dev/null | tr -d ' '; }
send_cmd() { printf '%s\n' "$1" >&8 || true; say ">> $1"; sleep 2; }

fail_step() {
    local step="$1" sig="lifecycle"
    if grep -aq "veridian shell (u4)" "$log_path" && ! grep -aqF "veridian> " "$log_path" \
       && grep -aq "CONSOLE.*ERR streak" "$log_path"; then
        sig="P0"
    fi
    echo "verdict=BOOT-FAIL step=$step signature=$sig accel=$accel" >> "$cmd_side"
    say "BOOT-FAIL step=$step signature=$sig (see $log_path)"
    exit 2
}

# Feed LF once U3WIRE proves the console provider write leg is live
# (same settle trick as check-boot-smoke.sh: closes the evidence
# client's READ-poll epoch fast; harmless at a bare prompt).
lf_until=$(( $(date +%s) + step_timeout_s ))
while [[ $(date +%s) -lt $lf_until ]] && [[ $(date +%s) -lt $deadline ]]; do
    grep -aq "U3WIRE" "$log_path" 2>/dev/null && break
    kill -0 "$qpid" 2>/dev/null || fail_step "boot-qemu-exited"
    sleep 1
done
printf '\n' >&8 || true
wait_marker "veridian> " "$(( $(date +%s) + step_timeout_s ))" || fail_step "prompt"
say "prompt up; driving lifecycle"

# Step 1: run hello (parks live) -> spawned + running.
off0="$(log_size)"
send_cmd "run hello"
wait_marker "spawned hello pid=" "$(( $(date +%s) + step_timeout_s ))" || fail_step "run-hello-spawned"
hello_pid="$(tail -c +"$((off0 + 1))" "$log_path" | grep -aoE "spawned hello pid=[0-9]+" | head -1 | grep -oE "[0-9]+$")"
[[ -n "$hello_pid" ]] || fail_step "run-hello-pid-parse"
wait_marker "wait pid=$hello_pid running" "$(( $(date +%s) + step_timeout_s ))" || fail_step "run-hello-running"
echo "hello_pid=$hello_pid" >> "$cmd_side"
say "hello live pid=$hello_pid"

# Step 2: run bye 7 (exits 7 through the same door).
off1="$(log_size)"
send_cmd "run bye 7"
wait_marker "wait pid=" "$(( $(date +%s) + step_timeout_s ))" || fail_step "run-bye-wait"
bye_pid="$(tail -c +"$((off1 + 1))" "$log_path" | grep -aoE "spawned bye pid=[0-9]+" | head -1 | grep -oE "[0-9]+$")"
[[ -n "$bye_pid" ]] || fail_step "run-bye-pid-parse"
wait_marker "wait pid=$bye_pid exited code=7" "$(( $(date +%s) + step_timeout_s ))" || fail_step "run-bye-exited7"
echo "bye_pid=$bye_pid" >> "$cmd_side"
say "bye exited7 pid=$bye_pid"

# Step 3: ps shows hello live; record the band footer (3.2 reading 1).
off2="$(log_size)"
send_cmd "ps"
wait_marker "processes (pm door LIST):" "$(( $(date +%s) + step_timeout_s ))" || fail_step "ps1-header"
for _ in 1 2 3; do
    marker_after "pid $hello_pid live hello" "$off2" && break
    sleep 3; send_cmd "ps"; off2="$(log_size)"
done
marker_after "pid $hello_pid live hello" "$off2" || fail_step "ps1-hello-live"
grep -a "spawn bands used=" "$log_path" | tail -1 >> "$cmd_side" || true
say "ps1: hello live"

# Step 4: kill the live hello.
off3="$(log_size)"
send_cmd "kill $hello_pid"
wait_marker "killed pid=$hello_pid" "$(( $(date +%s) + step_timeout_s ))" || fail_step "kill-acked"
say "kill acked pid=$hello_pid"

# Step 5: ps shows the kill record; bands back down (3.2 reading 2).
off4="$(log_size)"
send_cmd "ps"
wait_marker "processes (pm door LIST):" "$(( $(date +%s) + step_timeout_s ))" || fail_step "ps2-header"
for _ in 1 2 3; do
    marker_after "pid $hello_pid kill hello" "$off4" && break
    sleep 3; send_cmd "ps"; off4="$(log_size)"
done
marker_after "pid $hello_pid kill hello" "$off4" || fail_step "ps2-hello-kill"
grep -a "spawn bands used=" "$log_path" | tail -1 >> "$cmd_side" || true
say "ps2: hello kill recorded"

# Step 6: relaunch after kill.
off5="$(log_size)"
send_cmd "run bye 7"
wait_marker "spawned bye pid=" "$(( $(date +%s) + step_timeout_s ))" || fail_step "relaunch-spawned"
relaunch_pid="$(tail -c +"$((off5 + 1))" "$log_path" | grep -aoE "spawned bye pid=[0-9]+" | head -1 | grep -oE "[0-9]+$")"
[[ -n "$relaunch_pid" ]] || fail_step "relaunch-pid-parse"
wait_marker "wait pid=$relaunch_pid exited code=7" "$(( $(date +%s) + step_timeout_s ))" || fail_step "relaunch-exited7"
echo "relaunch_pid=$relaunch_pid" >> "$cmd_side"
say "relaunch exited7 pid=$relaunch_pid"

# --- task 3.2/3.3 phases (optional): --cycles N, --exhaust ------------------
# bands_footer: last `spawn bands used=` footer in the log (3.2 counter).
bands_footer() { grep -a "spawn bands used=" "$log_path" | tail -1; }
# ps_snapshot <tag>: run ps, record footer + row count in the sidecar.
ps_snapshot() {
    local tag="$1" o
    o="$(log_size)"
    send_cmd "ps"
    wait_marker "processes (pm door LIST):" "$(( $(date +%s) + step_timeout_s ))" || fail_step "ps-$tag-header"
    sleep 3
    local rows
    rows="$(tail -c +"$((o + 1))" "$log_path" | grep -acE "^  pid [0-9]+ ")"
    echo "ps_$tag rows=$rows $(bands_footer)" >> "$cmd_side"
    say "ps $tag rows=$rows $(bands_footer)"
}
# spawn_one <name> [args]: run it; sets SPAWN_PID or SPAWN_REFUSAL (tag).
spawn_one() {
    local o line
    o="$(log_size)"; SPAWN_PID=""; SPAWN_REFUSAL=""
    send_cmd "run $*"
    local until=$(( $(date +%s) + step_timeout_s ))
    while [[ $(date +%s) -lt $until ]]; do
        kill -0 "$qpid" 2>/dev/null || fail_step "spawn-qemu-exited"
        line="$(tail -c +"$((o + 1))" "$log_path" | grep -aoE "spawned [a-z0-9_]+ pid=[0-9]+" | head -1)"
        if [[ -n "$line" ]]; then SPAWN_PID="${line##*=}"; return 0; fi
        # The ACK line is composed over several con_writes and can be
        # split by interleaved service output (seen: `spawned h[registry]...
        # ello pid=46`); the wait verdict is one atomic write — fall back.
        line="$(tail -c +"$((o + 1))" "$log_path" | grep -aoE "wait pid=[0-9]+ (running|exited|killed|faulted)" | head -1)"
        if [[ -n "$line" ]]; then line="${line#wait pid=}"; SPAWN_PID="${line%% *}"; return 0; fi
        line="$(tail -c +"$((o + 1))" "$log_path" | grep -aoE "leg run-[a-z-]+: PASS" | head -1)"
        if [[ -n "$line" ]]; then line="${line#leg run-}"; SPAWN_REFUSAL="${line%%:*}"; return 1; fi
        sleep 1
    done
    fail_step "spawn-no-answer"
}

if [[ "$cycles" -gt 0 || "$exhaust" -eq 1 ]]; then
    ps_snapshot base
fi
if [[ "$cycles" -gt 0 ]]; then
    say "exit cycles: $cycles x run bye 0"
    for ((c = 1; c <= cycles; c++)); do
        spawn_one bye 0 || { echo "cycle_exit_refused n=$c tag=$SPAWN_REFUSAL" >> "$cmd_side"; fail_step "exit-cycle-$c-refused-$SPAWN_REFUSAL"; }
        wait_marker "wait pid=$SPAWN_PID exited code=0" "$(( $(date +%s) + step_timeout_s ))" || fail_step "exit-cycle-$c-wait"
    done
    echo "exit_cycles_ok=$cycles" >> "$cmd_side"
    ps_snapshot after-exit-cycles
    say "kill cycles: $cycles x run hello + kill"
    for ((c = 1; c <= cycles; c++)); do
        spawn_one hello || { echo "cycle_kill_refused n=$c tag=$SPAWN_REFUSAL" >> "$cmd_side"; fail_step "kill-cycle-$c-refused-$SPAWN_REFUSAL"; }
        kp="$SPAWN_PID"
        send_cmd "kill $kp"
        wait_marker "killed pid=$kp" "$(( $(date +%s) + step_timeout_s ))" || fail_step "kill-cycle-$c-ack"
    done
    echo "kill_cycles_ok=$cycles" >> "$cmd_side"
    ps_snapshot after-kill-cycles
fi
if [[ "$exhaust" -eq 1 ]]; then
    say "exhaustion: run hello until typed refusal"
    live_pids=()
    for ((c = 1; c <= 8; c++)); do
        if spawn_one hello; then live_pids+=("$SPAWN_PID"); else break; fi
    done
    [[ -n "$SPAWN_REFUSAL" ]] || fail_step "exhaust-no-refusal"
    echo "exhaust_spawned=${#live_pids[@]} exhaust_refusal=$SPAWN_REFUSAL pids=${live_pids[*]}" >> "$cmd_side"
    say "refused after ${#live_pids[@]} live: $SPAWN_REFUSAL"
    ps_snapshot exhausted
    kp="${live_pids[0]}"
    send_cmd "kill $kp"
    wait_marker "killed pid=$kp" "$(( $(date +%s) + step_timeout_s ))" || fail_step "exhaust-kill-ack"
    spawn_one hello || fail_step "exhaust-respawn-refused-$SPAWN_REFUSAL"
    echo "exhaust_recovered_pid=$SPAWN_PID" >> "$cmd_side"
    say "recovered: spawned pid=$SPAWN_PID after kill $kp"
    live_pids=("${live_pids[@]:1}" "$SPAWN_PID")
    for kp in "${live_pids[@]}"; do
        send_cmd "kill $kp"
        wait_marker "killed pid=$kp" "$(( $(date +%s) + step_timeout_s ))" || fail_step "exhaust-cleanup-kill"
    done
    ps_snapshot after-exhaust
fi

echo "verdict=PASS accel=$accel hello=$hello_pid bye=$bye_pid relaunch=$relaunch_pid" >> "$cmd_side"
say "PASS: run hello (live) / run bye 7 (exited 7) / ps / kill $hello_pid / ps (kill row) / relaunch bye 7"
say "log: $log_path  sidecar: $cmd_side"
exit 0
