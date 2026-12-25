#!/usr/bin/env bash
# check-boot-smoke.sh — boot-smoke gate (feat/tcg-gate, OPTIONAL).
# Default accel is TCG (evidence labelled TCG-local); --accel kvm runs
# the same image/markers under KVM where /dev/kvm is accessible
# (evidence labelled KVM-local). The accel never changes markers.
#
# The lane program's host gates (r01a-host pins, check-abi-freeze, cargo
# check/test) all validate source shape — they cannot see runtime shape.
# Three consecutive critical findings (PM_PACK_SCRATCH_SLOT collision,
# GRANT-less sentinel, slot-498 dual claim) were runtime-only and
# invisible to every host gate. This script closes that gap: it boots
# the real image under QEMU (TCG by default, no KVM needed; --accel kvm
# optional) on the default manifest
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
#     `ls`/`ps` answers — the `vfs:`/`tmpfs:` namespace header LINES
#     (success-only shape; the refusal `vfs: not registered` also
#     carries the bare `vfs:` substring and never satisfies them, see
#     M-TG-1 below) plus pm-door LIST rows mean the registry lookup,
#     vfs mount+serving, and pm door all work. feat/tcg-smoke-2 adds
#     the SHELL-PROBE phase on the same injection path: `ps` must
#     additionally print the live proc-table ROWS (the delegation-
#     pack seed census — one `pid N live <name>` per boot domain),
#     `run bye 7` must ride the pm door's RUNV end-to-end (member
#     resolve -> spawn -> ARG transport -> spawn_wait STATUS repoll
#     -> the kernel-carried exit code `wait pid=N exited code=7`,
#     pid-bound to the `spawned bye pid=N state=live` ACK),
#     and `run nosuchprobe` must earn the door's typed refusal
#     `no-such-program` — a wedge on the RUN path fails loud as a
#     `shell_probe_fail=<step>` class, never a silent pass. bootcheck's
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
#        [--stdout-probe (orch5-stdout: program output in the DEFAULT kernel profile, see stdout_probe_run)]
#        [--time-probe (orch5-time: fixed -rtc base, `run date`/`run sleep 2`/`run uptime` checks)]
#        [--init-features F] [--with-assistant] [--lifecycle-probe] [--svc-kill-probe] [--soak-probe [N]] [--skip-build]
#        [--esp DIR] [--disk IMG] [--log PATH] [--memory MiB]
#        [--accel tcg|kvm] [--smp N (opt-in, default 1)] [--display] [--keep] [-h|--help]
#        [--soak-probe [N]] (L3 3.2: N exit + N kill cycles in one boot; env SOAK_PMM_TOL,
#        SOAK_UT_BYTES_PER_SPAWN -- see docs/validation/2026-12-14-soak-ciclo-de-vida.md)
#        [--echo-readback] (also available via check-echo-readback.sh)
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
# init's feature set is declared by its manifest row (n-TG-3): derive
# the default from `manifest.py members` so manifest drift propagates
# to the gate build; the env override remains for experiments, and an
# unreadable row resolves empty (the choreo arm then fails closed).
init_features="${TCG_SMOKE_INIT_FEATURES:-$(python3 tools/manifest.py members 2>/dev/null | awk -F'|' '$1 == "init" {print $6}' || true)}"
with_assistant=0
lifecycle_probe=0
soak_probe=0
soak_n=50
soak_ran=0
lifecycle_probe_extra_rows=""
time_probe=0
time_ran=0
stdout_probe=0
stdout_ran=0
# orch5-time (--time-probe): fixed RTC base the probe asserts against.
TIME_PROBE_RTC_BASE="2026-12-25T10:00:00"
TIME_PROBE_BASE_EPOCH=1798192800
lifecycle_ran=0
svc_kill_probe=0
svc_kill_ran=0
skip_build=0
keep_artifacts=0
show_display=0
echo_readback=0
build_only=0
disk_probe=""
memory_mib=256
memory_explicit=0
accel="${SMOKE_ACCEL:-tcg}"
smp_cpus=1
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
    sed -n '2,74p' "$0"
    exit "${1:-0}"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --timeout)        timeout_s="$2"; shift 2 ;;
        --features)       kernel_features="$2"; shift 2 ;;
        --init-features)  init_features="$2"; shift 2 ;;
        --with-assistant) with_assistant=1; shift ;;
        --lifecycle-probe) lifecycle_probe=1; lifecycle_probe_extra_rows=hello; shift ;;
        --svc-kill-probe) svc_kill_probe=1; shift ;;
        --time-probe)     time_probe=1; shift ;;
        --stdout-probe)   stdout_probe=1; shift ;;
        --soak-probe)     soak_probe=1
                          if [[ "${2:-}" =~ ^[0-9]+$ ]]; then soak_n="$2"; shift; fi
                          shift ;;
        --skip-build)     skip_build=1; shift ;;
        --esp)            esp_dir="$2"; shift 2 ;;
        --disk)           blk_disk="$2"; shift 2 ;;
        --log)            log_path="$2"; shift 2 ;;
        --memory)         memory_mib="$2"; memory_explicit=1; shift 2 ;;
        --accel)          accel="$2"; shift 2 ;;
        --smp)            smp_cpus="$2"; shift 2 ;;
        --display)        show_display=1; shift ;;
        --echo-readback)  echo_readback=1; shift ;;
        --build-only)     build_only=1; shift ;;
        --disk-probe)     disk_probe="$2"; shift 2 ;;
        --keep)           keep_artifacts=1; shift ;;
        -h|--help)        usage 0 ;;
        *) echo "check-boot-smoke: unknown flag $1" >&2; usage 3 ;;
    esac
done

# L12: the assistant declares a 96 MiB ADR-0005 agent-memory grant
# (shared/src/syscall_abi.rs ASSISTANT_WEIGHT_BYTES). At 256 MiB the pool
# carve stops at 15-16/72 slots (60-64 MiB) and the loader denies the spawn
# fail-closed. 512 MiB is the lowest measured working profile, so
# --with-assistant defaults to it; an explicit lower --memory is a
# configuration error (harness-fail), not a boot verdict.
ASSISTANT_MIN_MEMORY_MIB=512
if [[ "$with_assistant" -eq 1 ]]; then
    if [[ "$memory_explicit" -eq 0 ]]; then
        memory_mib="$ASSISTANT_MIN_MEMORY_MIB"
    elif [[ "$memory_mib" =~ ^[0-9]+$ && "$memory_mib" -lt "$ASSISTANT_MIN_MEMORY_MIB" ]]; then
        echo "check-boot-smoke: --with-assistant needs --memory >= ${ASSISTANT_MIN_MEMORY_MIB} (96 MiB ADR-0005 grant; 256 MiB carves only 60-64 MiB)" >&2
        exit 3
    fi
fi

# Measured under TCG (2026-12-12): the assistant stages its 96 MiB grant and
# model for several minutes after the prompt and `run ask` leg t1 follows;
# the default 300 s probe window / 900 s budget are too short for that.
if [[ "$with_assistant" -eq 1 ]]; then
    [[ "$timeout_s" != 900 ]] || timeout_s=1800
    [[ -n "${TCG_SMOKE_PROBE_TIMEOUT:-}" ]] || probe_window_s_assistant=1200
fi

[[ -z "$esp_dir" ]]  && esp_dir="$boot_dir/esp"
[[ -z "$blk_disk" ]] && blk_disk="$boot_dir/d1.img"
[[ -z "$log_path" ]] && log_path="$boot_dir/serial.log"
cmd_side="$boot_dir/boot-smoke.cmd.txt"
serial_base="${log_path%.log}.com1"
mkdir -p "$boot_dir" "$esp_dir" "$(dirname "$serial_base")"

say() { echo "[check-boot-smoke] $*"; }
report_missing_run_exit_marker() {
    printf '%s\n' '[check-boot-smoke] MISSING marker: run exit verdict (pid-bound `wait pid=N exited code=7`)'
}
die_harness() { say "HARNESS-FAIL: $*"; echo "harness_fail=$*" >> "$cmd_side"; exit $EXIT_HARNESS_FAIL; }

# --- marker lists (mirror r_tcg_gate.rs — keep in lockstep) -----------
# Pre-claim init spine: init's spawn sweep is program-order single-
# threaded, and every entry is provably emitted before console's
# provider thread can bind COM1 — so an ordered scan is a strict
# proof regardless of claim mode.
# Multi-print markers: spawn_driver_domain composes its line from
# three print() calls ("[loader] Spawning driver domain '" + elf_name
# + "'..."), and a racing domain's serial write can land BETWEEN the
# calls — observed live as `'vfs_server.elf[VBLK] boot arg0=...`,
# which voids any marker that spans a call boundary. Each fragment of
# a `|`-joined entry below is exactly one print() call and therefore
# atomic on the wire; matching requires the fragments at non-
# decreasing line numbers (see wire_has_marker / scan_log).
SMOKE_SPINE=(
    # m-R1-1: the virtio-blk PCI slot is pinned, not emergent — the
    # kernel's enumeration print (`serial_println!`, ecam.rs) is a
    # single atomic SYS_PRINT line emitted before init runs (and long
    # before any UART claim can bind), so it is on the wire in BOTH
    # modes. Asserting the 00:03.0 BDF line in the ordered spine makes
    # a device/NIC/order drift fail with a named missing marker
    # instead of the silent claim-deny cascade that spawned the -vga
    # incident (parity with run-userland-tcg.sh CHAIN_A's bdf leg).
    "[PCI] device bdf=0000:00:03.0"
    "[init] Initramfs loaded successfully at ring 3!"
    "[init] Found and spawning 'registry.elf' (Naming Server)..."
    "[loader] Spawning driver domain '|virtio_blk_driver.elf|'..."
    "[loader] Spawning driver domain '|vfs_server.elf|'..."
    "[loader] Spawning driver domain '|console.elf|'..."
)

# Unclaimed-mode extended spine: post-console spawn prints race the
# claim bind, so they are required only when the wire stays open.
SMOKE_SPINE_EXT=(
    "[loader] Spawning driver domain '|tmpfs.elf|'..."
    "[loader] Spawning driver domain '|shell.elf|'..."
    "[loader] Spawning driver domain '|bootcheck.elf|'..."
    "[init] Found and spawning 'pm.elf' (process manager)..."
    "[loader] Spawning driver domain '|pm.elf|'..."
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
# tmpfs serving; `ps` proves the pm door LIST path serves. M-TG-1:
# the ls markers are the namespace HEADER lines — cmd_ls writes the
# bare tag + ":\r\n" as a sole line ONLY on the serving path, while
# the refusal path composes "vfs: not registered" on one line (which
# still contains the bare "vfs:" substring). Answers therefore match
# the anchored header line, never the substring.
PROBE_LS_MARKERS=("vfs:" "tmpfs:")
PROBE_PS_MARKER="processes (pm door LIST):"
# feat/tcg-smoke-2 — shell-probe phase (claimed mode only, same
# injection path and the same bounded probe window): the gate now
# DRIVES the interactive shell instead of only asking read-only
# verbs. Three extra legs:
#   * ps rows — the LIST pull must decode real proc rows: one
#     `  pid N live <name>` line per delegation-pack seed. The
#     census is init's boot record order — every DRIVER_DOMAINS
#     spawn + the registry agent records `spec.elf_name`/agent name
#     with `.elf` stripped (pm itself has no row: it is the door
#     owner, not a seeded proc).
#   * run — `run bye 7` exercises the door's RUNV leg end-to-end:
#     member resolve -> pool-band acquire -> spawn_driver_domain ->
#     ARG transport -> spawn_wait's bounded STATUS repoll -> the
#     kernel-carried exit code back on the wire. `bye` is the probe
#     (not `hello`): it calls `exit(code)` so the verdict is a real
#     exit-status decode (`wait pid=N exited code=7`); hello parks
#     live and would only ever report `running`.
#   * bogus run — `run nosuchprobe` must earn the door's typed
#     `no-such-program` refusal on its own line. A door that hangs
#     or answers generic `malformed` is a wedge, not a pass.
# Leg answers are bound to the writes that produce them: the spawn
# ACK carries a ` state=live` fragment only the ACK tail write emits
# (m-TS2-1 — `spawned `/`bye`/` pid=` alone were borrowable from
# boot lines, the command echo, and the wait verdict), the exit
# verdict is matched on ONE line with its pid bound to a spawned
# pid (n-TS2-1 — the verdict is a single atomic con_write), and the
# bogus refusal is a single tail-anchored line (n-TS2-2 — its `: `/
# `no-such-program` fragments could previously float across lines).
# Each unanswered leg re-injects on the m-TG-1 retry cadence —
# pm spawns last, so under TCG a not-yet-registered door reads
# `pm: door absent or epoch busy` (transient), never the typed
# refusal the probe awaits.
PROBE_PS_ROWS=(
    "registry"
    "virtio_blk_driver"
    "vfs_server"
    "console"
    "tmpfs"
    "blkfs"
    "shell"
    "bootcheck"
)
# `assistant` is a seeded live domain in the --with-assistant census.
[[ "$with_assistant" -eq 1 ]] && PROBE_PS_ROWS+=("assistant")
PROBE_RUN_CMD="run bye 7"
# L12 (--with-assistant only): the assistant must be live in the census,
# print its serving door, and `run ask` must run to completion (the ask
# client prints `[ASK] t1 emitted=<N>` for its first live-model leg;
# `[ASK] FAIL` / `emitted=refused` is not an answer).
PROBE_ASK_CMD="run ask"
probe_assistant_serving() {
    grep -aqF "[ASSIST] serving door=" "$log_path"
}
probe_ask_answered() {
    # Leg t1 is the first live-model answer (`[ASK] t1 emitted=N`, N>0);
    # the full six-leg run takes > 10 min under TCG and is the
    # run-g11-tcg.sh gate's job, not the boot smoke's.
    grep -aqE "\[ASK\] t1 emitted=[1-9][0-9]*" "$log_path" \
        && ! grep -aqE "\[ASK\] (FAIL|emitted=refused)" "$log_path"
}
probe_assistant_answered() {
    [[ "$with_assistant" -eq 0 ]] || { probe_assistant_serving && probe_ask_answered; }
}
PROBE_BOGUS_CMD="run nosuchprobe"
# m-TS2-1: the spawn marker must carry a fragment only the ACK tail
# write produces — ` state=live` (sole producer: shell's
# `b" pid="…" state=live\r\n"` tail in cmd_run). Without it `spawned `
# matches pre-prompt boot lines, `bye` the injected command's own
# echo, and ` pid=` the wait verdict — a mangled or absent
# `spawned bye pid=N state=live` line still passed whenever any
# `wait pid=` landed, and shell_probe_fail=run-spawn could never
# name that shape.
PROBE_RUN_SPAWN_MARKER="spawned |bye| pid=| state=live"
# n-TS2-2: the typed refusal composes several con_writes but lands
# on ONE line — pin it tail-anchored so the command's own echo
# (`veridian> run nosuchprobe`), the transient `pm: door absent …`
# `: ` fragment, and a *different* run's `run <name>: no-such-program`
# tail can never satisfy the leg cross-line.
PROBE_BOGUS_LINE="run nosuchprobe: no-such-program"
# How long to wait for probe answers once injected. The RX path
# (UART DR IRQ -> rx drain -> ring -> shell READ) answers within a
# minute on a healthy boot; the window exists so a wedged input path
# surfaces as BOOT-FAIL quickly instead of riding the full timeout.
probe_window_s="${TCG_SMOKE_PROBE_TIMEOUT:-${probe_window_s_assistant:-300}}"
# m-TG-1: probes re-inject on this cadence inside the window until
# both answers land — under TCG a still-registering service (pm spawns
# last; vfs registers only after blk resolves + D1 mounts) is minutes
# behind the prompt and a one-shot probe cannot tell it from a wedge.
probe_retry_s="${TCG_SMOKE_PROBE_RETRY:-30}"

# M-TG-1: an `ls` answer counts only when every namespace header lands
# as its OWN line — "vfs:"/"tmpfs:" followed by nothing but CR. The
# refusal line "vfs: not registered" carries the bare substring and
# must never satisfy the probe.
probe_ls_answered() {
    local m
    for m in "${PROBE_LS_MARKERS[@]}"; do
        grep -aqE "^${m}[[:space:]]*$" "$log_path" || return 1
    done
}

# feat/tcg-smoke-2: the ps leg is answered only when the header AND
# every live seed row landed — each row is one con_write
# (`  pid N live <name>`), so an anchored line grep is the honest
# shape (a `live` row truncated mid-table or a dead domain's
# `exit`/`fault` row can never satisfy it).
probe_ps_rows_answered() {
    local n
    for n in "${PROBE_PS_ROWS[@]}"; do
        grep -aqE "  pid [0-9]+ live ${n}[[:space:]]*$" "$log_path" || return 1
    done
}

# n-TS2-3: the floor alone is a >=7 lower bound — bound the census
# too. Prints each distinct live-row name outside the seed set plus
# `bye` (legitimately live between a re-asked `run`'s spawn and its
# verdict). A pm self-row or a dead domain mis-recorded `live` now
# fails loud instead of passing inside the lower bound.
probe_ps_census_extra() {
    local name ok n
    while read -r name; do
        [[ -n "$name" ]] || continue
        ok=0
        # --lifecycle-probe spawns `hello` and lists it live before the
        # kill leg (L3 3.6), so it is part of the census in that mode.
        for n in "${PROBE_PS_ROWS[@]}" bye ask ${lifecycle_probe_extra_rows:-}; do
            [[ "$name" == "$n" ]] && { ok=1; break; }
        done
        if [[ "$ok" -eq 0 ]]; then echo "$name"; fi
    done < <(grep -aoE '  pid [0-9]+ live [^[:space:]]+' "$log_path" \
             | awk '{print $4}' | sort -u || true)
    # Always succeed: the caller reads stdout. A non-zero status here
    # (the last name matching) killed the script under `set -e` +
    # `pipefail` inside `ps_extra="$(... | paste)"`, exiting 1 silently.
    return 0
}
# n-TS2R1-2: the name-set bound detects foreign names, not foreign
# rows — a live row under an extra/duplicate pid carrying a seeded
# name (`  pid 99 live registry`, a domain recorded live twice)
# passes the name bound. Bound the pid set too: across DISTINCT live
# rows each pid must be unique (identical re-printed rows — a
# re-asked `ps` repeating the same table — dedupe first and stay
# legal). Prints each pid that carries two different live rows;
# surfaced as ps_census_dup_pid=.
probe_ps_census_dup_pid() {
    grep -aoE '  pid [0-9]+ live [^[:space:]]+' "$log_path" \
        | sort -u | awk '{print $2}' | sort | uniq -d || true
}
probe_ps_census_bounded() {
    [[ -z "$(probe_ps_census_extra)" && -z "$(probe_ps_census_dup_pid)" ]]
}

# Forbidden shapes: uppercase-only so OVMF's lowercase "failed to load
# Boot0001" probe noise cannot false-positive; FATAL/PANIC prints are
# the guarded wedge paths this gate exists to catch. m-TG-3: "This is
# fatal" covers the lowercase halting-exception discriminator prose
# that the uppercase convention deliberately omits.
FORBIDDEN_PATTERNS=(
    "FATAL"
    "PANIC"
    "panic"
    "FAIL"
    "unhandled"
    "This is fatal"
    # m-R1-2: the spawn spine markers print at spawn_driver_domain
    # ENTRY — they prove attempt, not success. A denial/deferral/claim
    # failure is therefore a forbidden line outright (runner parity:
    # run-userland-tcg.sh forbids the same three tokens). All pre-claim
    # spawns print these via SYS_PRINT, so the wire carries them in
    # both modes; on the default profile no denial is legitimate.
    "spawn denied"
    "spawn deferred"
    "claim failed"
)

# --- preflight --------------------------------------------------------
# n-TG-6: bound the stray exit-1 class — a non-numeric tunable (e.g.
# --timeout abc tripping $(( ))) is a HARNESS-FAIL (3), never an
# undocumented bare `set -e` exit.
for _numeric in timeout_s probe_window_s probe_retry_s memory_mib; do
    [[ "${!_numeric}" =~ ^[0-9]+$ ]] || die_harness "non-numeric ${_numeric}=${!_numeric}"
done
[[ "$smp_cpus" =~ ^[1-9][0-9]*$ ]] || die_harness "--smp must be a positive integer (got: $smp_cpus)"
[[ "$accel" == "tcg" || "$accel" == "kvm" ]] || die_harness "--accel must be tcg|kvm (got: $accel)"
evidence_label="TCG-local"
[[ "$accel" == "kvm" ]] && evidence_label="KVM-local"
command -v qemu-system-x86_64 >/dev/null || die_harness "qemu-system-x86_64 not found"
if [[ "$accel" == "kvm" ]]; then
    [[ -c /dev/kvm && -r /dev/kvm && -w /dev/kvm ]] \
        || die_harness "--accel kvm but /dev/kvm is not a readable+writable char device"
    qemu-system-x86_64 -accel help 2>&1 | grep -qE '^[[:space:]]*kvm([[:space:]]|$)' \
        || die_harness "--accel kvm but this qemu-system-x86_64 lists no kvm accelerator"
fi
command -v python3 >/dev/null            || die_harness "python3 not found"
[[ "$echo_readback" -eq 0 || -f tools/verify-echo-readback.py ]] || die_harness "echo serial verifier missing"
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
if [[ "$soak_probe" -eq 1 ]]; then
    kernel_features="${kernel_features:+$kernel_features,}soak-counters,uart-claim-mirror"
fi
if [[ "$time_probe" -eq 1 ]]; then
    # Program output (SYS_PRINT) is held off the wire once the console
    # claims COM1; the mirror feature keeps it visible for this probe only.
    kernel_features="${kernel_features:+$kernel_features,}uart-claim-mirror"
fi
say "kernel features: $kernel_features"
say "init features:   $init_features"
say "timeout:         ${timeout_s}s"
say "accel:           $accel (evidence: $evidence_label)"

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
# Reproducibility (criterion 9): mtime/owner/mode are pinned (the cp above
# stamps "now"); member order is the manifest's, already deterministic.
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
(cd "$initramfs_dir" && tar --format=ustar --mtime=@0 --owner=0 --group=0 --numeric-owner --mode=0755 -cf "$esp_dir/EFI/veridian/initramfs.tar" "${tar_entries[@]}") \
    || die_harness "initramfs tar failed"
say "staged ${#tar_entries[@]} initramfs members"

if [[ ! -f "$blk_disk" ]]; then
    d1_args=()
    # The assistant opens `model.gguf` from D1 (manifest note): stage the
    # G4 model blob only for --with-assistant so the default image is unchanged.
    # The real stories260k fixture is required: the G4 stub makes the
    # assistant's own boot self-test fail (`ASSIST_MODEL_ABSENT`, `FAIL reason=hello`).
    if [[ "$with_assistant" -eq 1 ]]; then
        [[ -f assist_engine/fixtures/stories260k.gguf ]] \
            || die_harness "assist_engine/fixtures/stories260k.gguf missing (needed for --with-assistant)"
        d1_args+=(--model-file assist_engine/fixtures/stories260k.gguf)
    fi
    python3 tools/build_d1_disk.py "$blk_disk" "${d1_args[@]}" >>"$boot_dir/build.log" 2>&1 \
        || die_harness "build_d1_disk failed"
fi

if [[ "$build_only" -eq 1 ]]; then
    say "build-only: ESP=$esp_dir disk=$blk_disk (no boot)"
    exit 0
fi

# --- boot under $accel (TCG default / KVM optional) -------------------
# `-chardev pipe` backend — com1.out carries the guest's TX stream
# (kernel serial while unclaimed + the console domain's UART writes),
# com1.in accepts injected command bytes (guest RX). QEMU opens .in
# first and blocks until a writer exists; the held `exec 8<>` fd
# satisfies that. .out needs a reader — the background `cat` drain.
rm -f "${serial_base}.in" "${serial_base}.out"
mkfifo "${serial_base}.in" "${serial_base}.out"
exec 8<>"${serial_base}.in"

# intel-iommu device props (n-TG-2): `dma-translation` exists only on
# QEMU >=7.x — probe `intel-iommu,help` exactly like
# run-userland-tcg.sh so the gate exercises the same device model as
# the lane's evidence runner on every QEMU build.
iommu_props="intremap=on,caching-mode=on"
if qemu-system-x86_64 -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    iommu_props="dma-translation=on,$iommu_props"
fi

# KVM + intel-iommu intremap: QEMU refuses kernel-irqchip=on with
# interrupt remapping ("Interrupt Remapping cannot work with
# kernel-irqchip=on, please use 'split|off'") and exits before any
# serial output — use split under KVM (found by L15, fixed here in
# 9.2). TCG keeps the plain q35 machine prop unchanged.
machine_prop="q35"
[[ "$accel" == "kvm" ]] && machine_prop="q35,kernel-irqchip=split"

qemu_args=(
    -accel "$accel"
    -cpu max
    -machine "$machine_prop"
    -m "${memory_mib}M"
    -smp "$smp_cpus"
    -no-reboot
    -no-shutdown
    -device "intel-iommu,$iommu_props"
    -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on
    -drive "if=none,id=testdrv,format=raw,file=$blk_disk"
    -drive "format=raw,file=fat:rw:$esp_dir"
    -chardev "pipe,id=com1,path=$serial_base"
    -serial chardev:com1
)
if [[ "$show_display" -eq 0 ]]; then
    # `-display none` alone: suppressing the VGA device deletes its
    # PCI function and shifts every auto-assigned slot down one
    # (virtio-blk lands at 00:02.0 instead of the 00:03.0 the
    # DRIVER_DOMAINS inventory record_id 0x1800 names — spawn then
    # fails "does not resolve against inventory"). Match
    # run-userland-tcg.sh's device layout.
    qemu_args+=(-display none)
fi
qemu_args+=("${ovmf_args[@]}")
[[ "$time_probe" -eq 0 ]] || qemu_args+=(-rtc "base=$TIME_PROBE_RTC_BASE")

{
    echo "TIMESTAMP: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "BRANCH: $(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
    echo "BASE: $(git rev-parse HEAD 2>/dev/null || echo unknown)"
    # n-TG-4: BASE is the checked-out commit, not the tested tree —
    # record dirty-tree state and the effective flags so a --skip-build
    # or dirty run cannot overclaim what actually ran.
    if [[ -n "$(git status --porcelain 2>/dev/null)" ]]; then
        echo "TREE: dirty"
    else
        echo "TREE: clean"
    fi
    echo "FLAGS: timeout=$timeout_s skip_build=$skip_build keep=$keep_artifacts memory=${memory_mib}M display=$show_display echo_readback=$echo_readback accel=$accel esp=$esp_dir disk=$blk_disk"
    echo "ACCEL: $accel"
    echo "EVIDENCE: $evidence_label"
    echo "COMMAND: qemu-system-x86_64 ${qemu_args[*]}"
    echo "TIMEOUT: ${timeout_s}s"
    echo "FEATURES: kernel=$kernel_features init=$init_features assistant=$with_assistant"
    echo "serial_backend=-chardev pipe,id=com1,path=$serial_base (-serial chardev:com1)"
} >> "$cmd_side"

say "booting under $accel [$evidence_label] (log: $log_path)"
: > "$log_path"
qemu-system-x86_64 "${qemu_args[@]}" &
qpid=$!
qemu_start_s="$(date +%s)"
echo "QEMU_PID: $qpid" >> "$cmd_side"
cat "${serial_base}.out" >> "$log_path" &
cat_pid=$!

kill_qemu() {
    kill "$qpid" 2>/dev/null || true
    kill "$cat_pid" 2>/dev/null || true
    # n-TG-1: bounded SIGTERM grace, then SIGKILL — a QEMU that ignores
    # TERM must not wedge `wait` outside the --timeout bound.
    for _ in 1 2 3 4 5 6 7 8 9 10; do
        kill -0 "$qpid" 2>/dev/null || break
        sleep 0.5
    done
    kill -9 "$qpid" 2>/dev/null || true
    wait "$qpid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true
}
trap kill_qemu EXIT INT TERM

# scan_log <kind> <markers...> — writes findings to the sidecar.
# kind=ordered: each marker must appear after the previous marker's
# line; kind=presence: each marker must appear anywhere.
# Fragment-aware marker matching: each `|`-joined fragment is one
# atomic print() call. Every fragment must appear at a line >= its
# predecessor's — an interleaved domain write lands strictly between
# them, so only the non-decreasing order is provable. Returns the
# matched span as "first_line last_line" on stdout (empty on miss).
marker_span() {
    local marker="$1" min_line="$2"
    local frag line first_line="" last_line="" prev="$min_line"
    # n-R1-3: split via `read -a`, not an unquoted `for` expansion —
    # the old form also pathname-globbed the bracketed fragments
    # ([loader], [init], ...) against the cwd, a confusing fail-closed
    # flake. read honors IFS and never glob-expands.
    local IFS='|'
    local -a frags
    read -ra frags <<< "$marker"
    for frag in "${frags[@]}"; do
        line="$(grep -anF "$frag" "$log_path" | awk -F: -v p="$prev" '$1>=p{print $1;exit}' || true)"
        [[ -n "$line" ]] || return 1
        [[ -z "$first_line" ]] && first_line="$line"
        last_line="$line"
        prev="$line"
    done
    echo "$first_line $last_line"
}

scan_log() {
    local kind="$1"; shift
    local -a markers=("$@")
    local prev_line=0 ok=1 m span first_line
    for m in "${markers[@]}"; do
        span="$(marker_span "$m" $((prev_line + 1)))"
        first_line="${span%% *}"
        if [[ -z "$span" ]]; then
            echo "marker_missing=${m//|/}" >> "$cmd_side"
            say "MISSING marker: ${m//|/}"
            ok=0
        elif [[ "$kind" == "ordered" && "$first_line" -le "$prev_line" ]]; then
            echo "marker_out_of_order=${m//|/}@$first_line" >> "$cmd_side"
            say "OUT-OF-ORDER marker: ${m//|/} (line $first_line <= $prev_line)"
            ok=0
        else
            prev_line="$first_line"
        fi
    done
    return $((1 - ok))
}

# m-TG-3: halting exception handlers print `[EXCEPTION] #XX` then
# halt_loop — but the unconditional int3 self-test emits exactly one
# benign `[EXCEPTION] #BP` per boot, so the bare token can never be a
# forbidden pattern (it would false-positive every healthy boot). The
# scoped rule: any [EXCEPTION] line that is not #BP, or a SECOND #BP
# (the self-test fires once), is a hit.
exception_hit() {
    grep -anF "[EXCEPTION]" "$log_path" | grep -avF "[EXCEPTION] #BP" | head -1 || true
    local bp_count
    bp_count="$(grep -acF "[EXCEPTION] #BP" "$log_path" || true)"
    if [[ "${bp_count:-0}" -gt 1 ]]; then
        grep -anF "[EXCEPTION] #BP" "$log_path" | head -1 || true
    fi
}

forbidden_hit() {
    {
        grep -anF -f <(printf '%s\n' "${FORBIDDEN_PATTERNS[@]}") "$log_path" || true
        exception_hit
    } | head -1 || true
}

wire_has() { grep -aqF "$1" "$log_path" 2>/dev/null; }
# Marker variant: tolerates the atomic-fragment `|` encoding (racing
# domain interleave) — presence only.
wire_has_marker() { [[ -n "$(marker_span "$1" 1)" ]]; }

# feat/tcg-smoke-2 shell-probe answer predicates. `run`'s ACK is
# composed across con_write calls (`spawned ` + name +
# ` pid=N state=live`), so it stays a fragment marker — now with the
# ACK-tail-only ` state=live` fragment bound (m-TS2-1). The wait
# verdict (`wait pid=N exited code=7`) is a single atomic write:
# n-TS2-1 asserts it on ONE line with the pid bound to a pid the
# spawn ACK actually carried — a `running`/`lapsed` verdict plus an
# unrelated later ` exited code=7` can no longer compose a pass,
# and every spawned pid that never reported `exited code=7` keeps
# the leg unanswered (retries spawn fresh pids).
probe_run_exit_answered() {
    local pid
    while read -r pid; do
        [[ -n "$pid" ]] || continue
        grep -aqE "wait pid=${pid} exited code=7[[:space:]]*$" "$log_path" && return 0
    done < <(grep -aoE 'spawned bye pid=[0-9]+ state=live[[:space:]]*$' "$log_path" \
             | grep -aoE '[0-9]+' || true)
    return 1
}
probe_run_answered() {
    wire_has_marker "$PROBE_RUN_SPAWN_MARKER" && probe_run_exit_answered
}
probe_bogus_answered() { grep -aqE "${PROBE_BOGUS_LINE}[[:space:]]*$" "$log_path"; }

# L1 (1.2) input-edit probe -- scripted check of the fixed line
# discipline on the same injection path (claimed mode, after the
# shell-probe legs answered). Five legs, each answered by a SOLE
# output line of the shell's builtin `echo`:
#   1 cursor    `cho L1ED1` Home `e` Enter       -> `L1ED1`  (D1)
#   2 edit keys `ZZ` DEL DEL ^U `echo L1E` Left Right Up Down `D2`
#               Enter                            -> `L1ED2`  (D1/D2)
#   3 paste     `echo` + 120x`Q` in ONE write    -> 120x`Q`  (D3: no loss)
#   4 over-cap  `echo` + 300x`R` in ONE write    -> `line too long` (D4)
#   5 ^C in run `run hello` Enter ^C `echo L1ED5` Enter in ONE write
#               -> `^C`, `killed pid=N` (pid bound to the `spawned hello`
#               ACK), then the type-ahead `L1ED5` answers (1.3: the
#               foreground wait is interrupted via the pm door, the
#               prompt returns, type-ahead is not eaten)
# Plus a wire-wide negative: no raw DEL/^U/^C byte after injection
# (the console used to echo control bytes verbatim, D2).
EDIT_Q120="$(printf 'Q%.0s' $(seq 1 120))"
EDIT_R300="$(printf 'R%.0s' $(seq 1 300))"
edit_leg_cmd() {
    case "$1" in
        1) printf 'cho L1ED1\033[He\n' ;;
        2) printf 'ZZ\177\177\025echo L1E\033[D\033[C\033[A\033[BD2\n' ;;
        3) printf 'echo %s\n' "$EDIT_Q120" ;;
        4) printf 'echo %s\n' "$EDIT_R300" ;;
        5) printf 'run hello\n\003echo L1ED5\n' ;;
    esac
}
edit_leg5_answered() {
    local pid
    grep -aqE '^L1ED5[[:space:]]*$' "$log_path" || return 1
    while read -r pid; do
        [[ -n "$pid" ]] || continue
        grep -aqE "^killed pid=${pid}[[:space:]]*$" "$log_path" && return 0
    done < <(grep -aoE 'spawned hello pid=[0-9]+ state=live' "$log_path" \
             | grep -aoE 'pid=[0-9]+' | grep -aoE '[0-9]+' || true)
    return 1
}
# Leg 4: the console's IRQ thread SYS_PRINTs `[CONSOLE] ...\n` diagnostics
# straight to the wire, so they can splice INTO the shell's answer
# (`line too[CONSOLE] irq4 fired\n long`). Drop those whole diagnostic lines
# (`[TAG] ...\n`) before matching; the shell's own text is untouched, so
# the proof (the shell answered `line too long`) is unchanged.
edit_leg4_answered() {
    tail -c +$((edit_offset + 1)) "$log_path" \
        | LC_ALL=C perl -0pe 's/\[[A-Z][A-Z0-9_-]*\] [^\n]*\n//g' \
        | grep -aqE 'line too long'
}
edit_leg_answered() {
    case "$1" in
        1) grep -aqE '^L1ED1[[:space:]]*$' "$log_path" ;;
        2) grep -aqE '^L1ED2[[:space:]]*$' "$log_path" ;;
        3) grep -aqE "^${EDIT_Q120}[[:space:]]*\$" "$log_path" ;;
        4) edit_leg4_answered ;;
        5) edit_leg5_answered ;;
    esac
}
edit_all_answered() {
    local n
    for n in 1 2 3 4 5; do edit_leg_answered "$n" || return 1; done
}
edit_inject_missing() {
    local n
    for n in 1 2 3 4 5; do
        edit_leg_answered "$n" && continue
        edit_leg_cmd "$n" >&8 || true
        sleep 2
    done
}
# D2 negative: raw control bytes on the wire after the probe window opened.
edit_raw_control_hit() {
    tail -c +$((edit_offset + 1)) "$log_path" | LC_ALL=C grep -aqP '[\x03\x15\x7f]'
}

deadline=$(( $(date +%s) + timeout_s ))
verdict=""
claim_mode="pending"
ask_sent=0
# L2 2.3 persistence probe (optional, off by default): `--disk-probe write`
# injects `echo $DISK_PROBE_TEXT > disk:f` + `cat disk:f`; `--disk-probe read`
# injects only the `cat disk:f` (second boot, same disk image).
# `--disk-probe errors` (L2 2.4): cat of a missing name, a 33-byte name and 9
# creates; expects `cat: file not found`, `write: name too long`,
# `write: too many files` as single lines on the wire.
DISK_PROBE_TEXT="DISKPERSIST-OK-7"
disk_stage=""
disk_deadline=0
disk_next=0
disk_probe_answered() {
    if [[ "$disk_probe" == "errors" ]]; then
        # L2 2.4: the three typed one-line refusals on the wire.
        grep -aqE '^cat: file not found' "$log_path" \
            && grep -aqE '^write: name too long' "$log_path" \
            && grep -aqE '^write: too many files' "$log_path"
        return
    fi
    wire_has_marker "[SHELL] cat name=disk:f approx-bytes=" \
        && grep -aqE "^${DISK_PROBE_TEXT}[[:space:]]*$" "$log_path"
}
probes_sent=0
# L3 3.6 (--lifecycle-probe only): after the default probes are answered,
# drive the process lifecycle over the shell: run hello (live) -> ps (row)
# -> kill <pid> -> ps (kill row) -> relaunch run bye 7. Blocking; returns 0
# on success and records lifecycle_* lines in the sidecar. Default path
# (flag off) never calls it.
lifecycle_probe_run() {
    local win=$(( ${probe_window_s:-120} + 60 )) o pid kpid
    lp_wait() { # <marker> <offset>
        local until=$(( $(date +%s) + win ))
        while [[ $(date +%s) -lt $until ]]; do
            kill -0 "$qpid" 2>/dev/null || return 1
            tail -c +"$(( $2 + 1 ))" "$log_path" | grep -aqF -- "$1" && return 0
            sleep 1
        done
        return 1
    }
    lp_fail() { echo "lifecycle_probe_fail=$1" >> "$cmd_side"; say "lifecycle-probe FAIL at $1"; return 1; }
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'run hello\n' >&8
    lp_wait "wait pid=" "$o" || { lp_fail run-hello; return 1; }
    pid="$(tail -c +"$((o + 1))" "$log_path" | grep -aoE "wait pid=[0-9]+ running" | head -1 | grep -oE "[0-9]+")"
    [[ -n "$pid" ]] || { lp_fail hello-pid; return 1; }
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'ps\n' >&8
    lp_wait "pid $pid live hello" "$o" || { lp_fail ps-live; return 1; }
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'kill %s\n' "$pid" >&8
    lp_wait "killed pid=$pid" "$o" || { lp_fail kill; return 1; }
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'ps\n' >&8
    lp_wait "pid $pid kill hello" "$o" || { lp_fail ps-killed; return 1; }
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'run bye 7\n' >&8
    lp_wait "exited code=7" "$o" || { lp_fail relaunch-exit7; return 1; }
    kpid="$(tail -c +"$((o + 1))" "$log_path" | grep -aoE "wait pid=[0-9]+ exited code=7" | head -1 | grep -oE "[0-9]+" | head -1)"
    echo "lifecycle_probe=PASS hello=$pid relaunch=$kpid" >> "$cmd_side"
    say "lifecycle-probe PASS: hello pid=$pid live, killed, relaunch bye pid=$kpid exited 7"
    return 0
}

# orch5-time (--time-probe only): the RTC is fixed by -rtc base=2026-12-25T10:00:00.
#   1 `run date +%s`  -> epoch E1 with base <= E1 <= base + host-elapsed + slack
#   2 `run date`      -> `Fri Dec 25 10:MM:SS UTC 2026`
#   3 `run sleep 2` then, while it sleeps, `run bye 7` must finish (another
#     program makes progress) BEFORE sleep prints; sleep reports a monotonic
#     advance of 2.0..4.0 s
#   4 `run uptime`    -> `up ... (N s)` and `now 2026-12-25 10:...`
#   5 `run date +%s` again: E2 >= E1 + 2 (the sleep is visible on the wall clock)
#   6 `run sleep abc` -> typed refusal line.
time_probe_run() {
    local win=$(( ${probe_window_s:-120} + 60 )) o e1 e2 t_start slept req
    tp_wait() { # <regex> <offset>
        local until=$(( $(date +%s) + win ))
        while [[ $(date +%s) -lt $until ]]; do
            kill -0 "$qpid" 2>/dev/null || return 1
            tail -c +"$(( $2 + 1 ))" "$log_path" | tr -d '\r' | grep -aqE -- "$1" && return 0
            sleep 1
        done
        return 1
    }
    tp_fail() { echo "time_probe_fail=$1" >> "$cmd_side"; say "time-probe FAIL at $1"; return 1; }
    tp_seg() { tail -c +"$(( $1 + 1 ))" "$log_path" | tr -d '\r'; }
    t_start="$qemu_start_s"
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'run date +%%s\n' >&8
    tp_wait '^[0-9]{10}$' "$o" || { tp_fail date-epoch; return 1; }
    e1="$(tp_seg "$o" | grep -aE '^[0-9]{10}$' | head -1)"
    local host_el=$(( $(date +%s) - t_start ))
    if (( e1 < TIME_PROBE_BASE_EPOCH || e1 > TIME_PROBE_BASE_EPOCH + host_el + 30 )); then
        echo "time_probe_e1=$e1 base=$TIME_PROBE_BASE_EPOCH host_elapsed=$host_el" >> "$cmd_side"
        tp_fail date-epoch-range; return 1
    fi
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'run date\n' >&8
    tp_wait '^[A-Z][a-z]{2} Dec 25 10:[0-9]{2}:[0-9]{2} UTC 2026$' "$o" || { tp_fail date-format; return 1; }
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'run sleep 2\n' >&8
    sleep 1
    printf 'run bye 7\n' >&8
    tp_wait 'sleep: slept [0-9]+ us' "$o" || { tp_fail sleep-done; return 1; }
    local seg; seg="$(tp_seg "$o")"
    local ln_bye ln_slept
    ln_bye="$(grep -anE 'wait pid=[0-9]+ exited code=7' <<<"$seg" | head -1 | cut -d: -f1)"
    ln_slept="$(grep -anE 'sleep: slept [0-9]+ us' <<<"$seg" | head -1 | cut -d: -f1)"
    if [[ -z "$ln_bye" || "$ln_bye" -gt "$ln_slept" ]]; then
        echo "time_probe_order bye_line=${ln_bye:-none} slept_line=$ln_slept" >> "$cmd_side"
        tp_fail sleep-blocks-others; return 1
    fi
    slept="$(grep -aoE 'sleep: slept [0-9]+ us' <<<"$seg" | head -1 | grep -oE '[0-9]+')"
    req="$(grep -aoE 'requested [0-9]+' <<<"$seg" | head -1 | grep -oE '[0-9]+')"
    echo "time_probe_sleep slept_us=$slept requested_us=$req" >> "$cmd_side"
    if (( slept < 2000000 || slept > 4000000 )); then tp_fail sleep-duration; return 1; fi
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'run uptime\n' >&8
    tp_wait '^now 2026-12-25 10:[0-9]{2}:[0-9]{2} UTC$' "$o" || { tp_fail uptime; return 1; }
    tp_seg "$o" | grep -aqE '^up [0-9]+ days [0-9]{2}:[0-9]{2}:[0-9]{2} \([0-9]+ s\)$' || { tp_fail uptime-up-line; return 1; }
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'run date +%%s\n' >&8
    tp_wait '^[0-9]{10}$' "$o" || { tp_fail date-epoch2; return 1; }
    e2="$(tp_seg "$o" | grep -aE '^[0-9]{10}$' | head -1)"
    echo "time_probe_epochs e1=$e1 e2=$e2" >> "$cmd_side"
    if (( e2 < e1 + 2 )); then tp_fail wall-advance; return 1; fi
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf 'run sleep abc\n' >&8
    tp_wait 'sleep: invalid time interval' "$o" || { tp_fail sleep-refusal; return 1; }
    echo "time_probe=PASS e1=$e1 e2=$e2 slept_us=$slept" >> "$cmd_side"
    say "time-probe PASS: date epoch $e1 (base $TIME_PROBE_BASE_EPOCH), sleep 2 -> ${slept} us with bye 7 finishing meanwhile, wall +$(( e2 - e1 )) s"
    return 0
}

# orch5-stdout (--stdout-probe only): what a spawned program prints reaches
# the console wire, on the kernel features the caller asked for (no feature is
# added: the default profile holds COM1 claimed and has no uart-claim-mirror).
#   1 `run date`           -> date line before its own `wait pid=` line
#   2 `run flood 400`      -> 400 numbered 64-byte lines (25 KiB), complete, in
#                             order, last bytes before `wait`
#   3 `run flood 40 crash` -> all bytes up to the fault, then `faulted`
#   4 `run flood 40 park` + ^C -> all bytes, then `killed`
#   5 flood 3 / bye 7 back to back in band 0 -> the second run's segment
#     holds no byte of the first
# `[TAG] ...\n` service rows can splice between two program writes; they are
# removed before matching and counted (stdout_probe_spliced_rows=).
stdout_probe_run() {
    local win=$(( ${probe_window_s:-120} + 60 )) o seg pid rows=0
    op_fail() { echo "stdout_probe_fail=$1" >> "$cmd_side"; say "stdout-probe FAIL at $1"; return 1; }
    op_run() { # <command> <verdict-regex>: seg = clean wire up to the next prompt
        o="$(wc -c < "$log_path" | tr -d ' ')"
        printf '%s\n' "$1" >&8
        op_until "$2"
    }
    op_until() {
        local until=$(( $(date +%s) + win )) raw
        while [[ $(date +%s) -lt $until ]]; do
            kill -0 "$qpid" 2>/dev/null || return 1
            raw="$(tail -c +"$(( o + 1 ))" "$log_path" | tr -d '\r')"
            if grep -aqE -- "$1" <<<"$raw"; then
                rows=$(( rows + $(grep -aoE '\[[A-Za-z][A-Za-z0-9_-]*\] ' <<<"$raw" | grep -avcE 'BYE' || true) ))
                seg="$(LC_ALL=C perl -0pe 's/\[(?!BYE)[A-Za-z][A-Za-z0-9_-]*\] [^\n]*\n//g' <<<"$raw")"
                return 0
            fi
            sleep 1
        done
        return 1
    }
    op_lines() { # <n>: exactly the lines 0..n-1, whole and in order
        cmp -s <(grep -a '^flood [0-9]' <<<"$seg") \
            <(for ((i = 0; i < $1; i++)); do printf 'flood %05d abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNO\n' "$i"; done)
    }
    op_before() { # <regex a> <regex b>: first a is on an earlier line than first b
        local a b
        a="$(grep -anE -- "$1" <<<"$seg" | head -1 | cut -d: -f1)"
        b="$(grep -anE -- "$2" <<<"$seg" | head -1 | cut -d: -f1)"
        [[ -n "$a" && -n "$b" && "$a" -lt "$b" ]]
    }
    op_run 'run date' '^wait pid=[0-9]+ exited code=0$' || { op_fail date-wait; return 1; }
    op_before '^[A-Z][a-z]{2} [A-Z][a-z]{2} [0-9]{2} [0-9:]{8} UTC [0-9]{4}$' '^wait pid=' || { op_fail date-line; return 1; }
    op_run 'run flood 400' '^wait pid=[0-9]+ (exited|running)' || { op_fail flood-wait; return 1; }
    op_lines 400 || { op_fail flood-lines; return 1; }
    op_before '^flood: last-bytes exit$' '^wait pid=[0-9]+ exited code=0$' || { op_fail flood-order; return 1; }
    op_run 'run flood 40 crash' '^wait pid=[0-9]+ ' || { op_fail crash-wait; return 1; }
    op_lines 40 || { op_fail crash-lines; return 1; }
    op_before '^flood: last-bytes crash$' '^wait pid=[0-9]+ faulted' || { op_fail crash-last-bytes; return 1; }
    op_run 'run flood 40 park' '^flood: last-bytes park$' || { op_fail kill-output; return 1; }
    printf '\003' >&8
    op_until '^killed pid=[0-9]+$' || { op_fail kill-verdict; return 1; }
    op_lines 40 && op_before '^flood: last-bytes park$' '^killed pid=' || { op_fail kill-last-bytes; return 1; }
    op_run 'run flood 3' '^wait pid=[0-9]+ exited code=0$' && op_lines 3 || { op_fail tenant-a; return 1; }
    op_run 'run bye 7' '^wait pid=[0-9]+ exited code=7$' || { op_fail tenant-b; return 1; }
    ! grep -aqE '^flood' <<<"$seg" && grep -aqE '^\[BYE\] exit code=7$' <<<"$seg" || { op_fail tenant-mix; return 1; }
    echo "stdout_probe_spliced_rows=$rows" >> "$cmd_side"
    echo "stdout_probe=PASS" >> "$cmd_side"
    say "stdout-probe PASS: date, flood 400 complete+ordered, crash and kill keep the last bytes, no cross-run bytes ($rows service rows spliced around the output)"
    return 0
}

# L3 3.2 (--soak-probe [N] only): N x `run bye 7` (spawn->exit) then N x
# `run hello` + `kill <pid>` (spawn->kill) in ONE boot. A warm-up cycle of
# each kind runs first (lazy one-time allocations), then the counters are
# snapshotted (last `[SOAK]` serial line = PMM free frames + typed registry
# occupancy incl. tcbs/cnodes/frames; plus the pm `ps` row count and budget
# footer) and compared after the N+N cycles. Tolerance: registries and pm
# rows 0; PMM free frames SOAK_PMM_TOL (default 0). Opt-in; default path
# never calls it.
soak_probe_run() {
    local spawn_failed=0 win=$(( ${probe_window_s:-120} + 60 )) o i pid before after brow arow bbud abud t0 tol="${SOAK_PMM_TOL:-0}"
    sp_fail() {
        local t="$1"
        [[ "$spawn_failed" -eq 0 ]] || t="$t(typed spawn-failed: spawn Untyped exhausted)"
        echo "soak_probe_fail=$t" >> "$cmd_side"
        echo "soak_last_counters=$(grep -a '^\[SOAK\]' "$log_path" | tail -1 | tr -d '\r') $(grep -a '^\[SOAKUT\]' "$log_path" | tail -1 | tr -d '\r')" >> "$cmd_side"
        say "soak-probe FAIL at $t"; return 1
    }
    sp_wait() { # <marker> <offset>
        local until=$(( $(date +%s) + win ))
        while [[ $(date +%s) -lt $until ]]; do
            kill -0 "$qpid" 2>/dev/null || return 1
            tail -c +"$(( $2 + 1 ))" "$log_path" | grep -aqF -- "$1" && return 0
            # typed capacity refusal (spawn Untyped exhausted): not a wedge, a finding
            tail -c +"$(( $2 + 1 ))" "$log_path" | grep -aqE '^run [a-z]+: spawn-failed' && { spawn_failed=1; return 3; }
            sleep 0.2
        done
        return 1
    }
    sp_prompt() { # send $1, wait for the prompt (also leaves $o at the send offset)
        local until n0
        o="$(wc -c < "$log_path" | tr -d ' ')"
        printf '%s\n' "$1" >&8
        until=$(( $(date +%s) + win ))
        while [[ $(date +%s) -lt $until ]]; do
            kill -0 "$qpid" 2>/dev/null || return 1
            n0="$(tail -c +"$(( o + 1 ))" "$log_path" | grep -acF 'veridian> ' || true)"
            [[ "$n0" -ge 1 ]] && return 0
            sleep 0.2
        done
        return 1
    }
    sp_cycle_exit() {
        o="$(wc -c < "$log_path" | tr -d ' ')"
        printf 'run bye 7\n' >&8
        sp_wait "exited code=7" "$o"
    }
    sp_cycle_kill() {
        o="$(wc -c < "$log_path" | tr -d ' ')"
        printf 'run hello\n' >&8
        sp_wait "wait pid=" "$o" || return 1
        pid="$(tail -c +"$((o + 1))" "$log_path" | grep -aoE "wait pid=[0-9]+ running" | head -1 | grep -oE "[0-9]+")"
        [[ -n "$pid" ]] || return 2
        o="$(wc -c < "$log_path" | tr -d ' ')"
        printf 'kill %s\n' "$pid" >&8
        sp_wait "killed pid=$pid" "$o"
    }
    sp_snap() { # <tag>: settle, ps for a sync point, then print "soakline|rows|budget"
        sleep 4
        sp_prompt ps || return 1
        sleep 2
        local seg soak
        seg="$(tail -c +"$((o + 1))" "$log_path" | tr -d '\r')"
        # pm rows: "<live>/<total>" -- the table is bounded (PROC_TABLE_MAX=20,
        # oldest dead row recycled), so total saturates; live must not move.
        brow="$(grep -acE '^ *pid [0-9]+ live ' <<<"$seg" || true)/$(grep -acE '^ *pid [0-9]+ ' <<<"$seg" || true)"
        bbud="$(grep -aE '^ *(spawn bands|band [0-9]|untyped watermark)' <<<"$seg" | tr -s ' ' | tr '\n' ';')"
        soak="$(grep -a '^\[SOAK\]' "$log_path" | tail -1 | tr -d '\r') $(grep -a '^\[SOAKUT\]' "$log_path" | tail -1 | tr -d '\r')"
        printf '%s|%s|%s' "$soak" "$brow" "$bbud"
    }
    t0=$(date +%s)
    sp_cycle_exit || { sp_fail warmup-exit; return 1; }
    sp_cycle_kill || { sp_fail warmup-kill; return 1; }
    before="$(sp_snap before)" || { sp_fail snap-before; return 1; }
    [[ "$before" == \[SOAK\]* ]] || { sp_fail "no-soak-counter-line(before)"; return 1; }
    for ((i = 1; i <= soak_n; i++)); do
        sp_cycle_exit || { sp_fail "exit-cycle-$i"; return 1; }
    done
    say "soak-probe: $soak_n exit cycles done in $(( $(date +%s) - t0 ))s"
    for ((i = 1; i <= soak_n; i++)); do
        sp_cycle_kill || { sp_fail "kill-cycle-$i"; return 1; }
    done
    after="$(sp_snap after)" || { sp_fail snap-after; return 1; }
    echo "soak_before=$before" >> "$cmd_side"
    echo "soak_after=$after" >> "$cmd_side"
    echo "soak_runtime_s=$(( $(date +%s) - t0 )) n=$soak_n" >> "$cmd_side"
    say "soak-probe before: $before"
    say "soak-probe after:  $after"
    local bs as bf af k drift=0
    bs="${before%%|*}"; as="${after%%|*}"
    for k in cnodes untypeds endpoints notifs tcbs frames vms vcpus gmems; do
        bf="$(grep -oE " $k=[0-9]+" <<<"$bs" | cut -d= -f2)"; af="$(grep -oE " $k=[0-9]+" <<<"$as" | cut -d= -f2)"
        if [[ "$bf" != "$af" ]]; then echo "soak_drift_$k=$bf->$af" >> "$cmd_side"; say "soak drift $k: $bf -> $af"; drift=1; fi
    done
    # Untyped carve watermarks: the kernel Untyped is a bump allocator with
    # no production rewind (cap/untyped.rs), so every spawn burns its frames
    # for good. Budget (bytes per spawn, 2N spawns) default 0 = strict.
    bf="${bs#*\[SOAKUT\]}"; af="${as#*\[SOAKUT\]}"
    local wsum_b wsum_a ut_budget="${SOAK_UT_BYTES_PER_SPAWN:-0}"
    wsum_b="$(tr ' ' '\n' <<<"$bf" | awk -F'[:/]' '$1>=0 && NF==3{s+=$2} END{print s+0}')"
    wsum_a="$(tr ' ' '\n' <<<"$af" | awk -F'[:/]' '$1>=0 && NF==3{s+=$2} END{print s+0}')"
    echo "soak_untyped_watermark_sum=$wsum_b->$wsum_a delta=$(( wsum_a - wsum_b )) per_spawn=$(( (wsum_a - wsum_b) / (2 * soak_n) )) budget=$ut_budget" >> "$cmd_side"
    say "soak untyped watermark sum: $wsum_b -> $wsum_a (delta $(( wsum_a - wsum_b )) B over $(( 2 * soak_n )) spawns, budget $ut_budget B/spawn)"
    if (( wsum_a - wsum_b > ut_budget * 2 * soak_n )); then echo "soak_drift_untyped_watermarks=[$bf]->[$af]" >> "$cmd_side"; say "soak drift untyped watermarks: [$bf] -> [$af]"; drift=1; fi
    bf="$(grep -oE 'pmm_free=[0-9]+' <<<"$bs" | cut -d= -f2)"; af="$(grep -oE 'pmm_free=[0-9]+' <<<"$as" | cut -d= -f2)"
    if (( bf - af > tol || af - bf > tol )); then echo "soak_drift_pmm_free=$bf->$af" >> "$cmd_side"; say "soak drift pmm_free: $bf -> $af (tol $tol)"; drift=1; fi
    brow="$(cut -d'|' -f2 <<<"$before")"; arow="$(cut -d'|' -f2 <<<"$after")"
    if [[ "${brow%/*}" != "${arow%/*}" || "${arow#*/}" -gt 20 ]]; then echo "soak_drift_pm_rows=$brow->$arow" >> "$cmd_side"; say "soak drift pm ps rows (live/total, total<=20): $brow -> $arow"; drift=1; fi
    bbud="$(cut -d'|' -f3 <<<"$before")"; abud="$(cut -d'|' -f3 <<<"$after")"
    [[ "$bbud" == "$abud" ]] || { echo "soak_drift_pm_budget=[$bbud]->[$abud]" >> "$cmd_side"; say "soak drift pm budget: [$bbud] -> [$abud]"; drift=1; }
    [[ "$drift" -eq 0 ]] || { sp_fail counter-drift; return 1; }
    echo "soak_probe=PASS n=$soak_n" >> "$cmd_side"
    say "soak-probe PASS: $soak_n exit + $soak_n kill cycles; PMM, registries, pm live rows, bands unchanged; untyped watermark within budget ${ut_budget} B/spawn"
    return 0
}

# L3 3.4 (--svc-kill-probe only): from the shell `kill` the system
# services `tmpfs`, then `vfs_server` (pids read from `ps`), and prove
# the shell stays usable after each: every follow-up command (`ls`,
# `ls tmp:`, `ps`, `run bye 7`) must bring the prompt back. The kill
# verdict itself (`killed pid=N` or a typed `kill N: <tag>`) is recorded
# in the sidecar; either is acceptable, a wedge is not. Default path
# (flag off) never calls it.
svc_kill_probe_run() {
    local win=$(( ${probe_window_s:-120} + 60 )) o svc pid verdict_line
    sk_prompt() { # <label> <command...> : send, wait for the prompt to come back
        local label="$1" cmd="$2" until n0
        o="$(wc -c < "$log_path" | tr -d ' ')"
        printf '%s\n' "$cmd" >&8
        until=$(( $(date +%s) + win ))
        while [[ $(date +%s) -lt $until ]]; do
            kill -0 "$qpid" 2>/dev/null || { sk_fail "$label-qemu-died"; return 1; }
            n0="$(tail -c +"$(( o + 1 ))" "$log_path" | grep -acF 'veridian> ' || true)"
            [[ "$n0" -ge 1 ]] && return 0
            sleep 1
        done
        sk_fail "$label-wedged"; return 1
    }
    sk_fail() { echo "svc_kill_probe_fail=$1" >> "$cmd_side"; say "svc-kill-probe FAIL at $1"; return 1; }
    for svc in tmpfs vfs_server; do
        sk_prompt "$svc-ps-before" ps || return 1
        pid="$(tail -c +"$((o + 1))" "$log_path" | grep -aoE "pid [0-9]+ live $svc" | head -1 | awk '{print $2}')"
        [[ -n "$pid" ]] || { sk_fail "$svc-pid-not-listed"; return 1; }
        sk_prompt "$svc-kill" "kill $pid" || return 1
        verdict_line="$(tail -c +"$((o + 1))" "$log_path" | grep -aE "killed pid=$pid|kill $pid: " | head -1 | tr -d '\r')"
        [[ -n "$verdict_line" ]] || { sk_fail "$svc-kill-no-typed-verdict"; return 1; }
        echo "svc_kill_${svc}=pid=$pid verdict=[$verdict_line]" >> "$cmd_side"
        sk_prompt "$svc-ls" ls || return 1
        sk_prompt "$svc-ls-tmp" "ls tmp:" || return 1
        sk_prompt "$svc-ps-after" ps || return 1
        sk_prompt "$svc-run-bye" "run bye 7" || return 1
        tail -c +"$((o + 1))" "$log_path" | grep -aqE "wait pid=[0-9]+ exited code=7" \
            || { sk_fail "$svc-run-bye-no-exit7"; return 1; }
        say "svc-kill-probe: $svc pid=$pid -> [$verdict_line]; shell usable after"
    done
    echo "svc_kill_probe=PASS" >> "$cmd_side"
    say "svc-kill-probe PASS"
    return 0
}

probe_deadline=0
probe_next=0
probe_retries=0
probe_rx_bytes=0
lf_sent=0
echo_stage=""
echo_deadline=0
echo_injection_offset=0
edit_stage=""
edit_deadline=0
edit_next=0
edit_offset=0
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
            wire_has_marker "$m" || { all_seen=0; break; }
        done
        now_s="$(date +%s)"
        if [[ "$all_seen" -eq 1 && "$probes_sent" -eq 0 ]]; then
            # Prompt is up — inject the pm/vfs probes. Commands ride the
            # console rx path; answers come back via console UART writes.
            # rx_bytes is the m-TG-2 silence reference: RX is "silent"
            # only if the log grows by zero bytes post-injection.
            probe_rx_bytes="$(wc -c < "$log_path" | tr -d ' ')"
            printf 'ls\n' >&8 || true
            sleep 2
            printf 'ps\n' >&8 || true
            sleep 2
            # feat/tcg-smoke-2 shell-probe: drive the pm door's RUNV
            # path — `run bye 7` must spawn and report the carried
            # exit code; `run nosuchprobe` must earn the typed
            # `no-such-program` refusal. Queued bytes ride the same
            # RX ring; the shell drains them line-wise.
            printf '%s\n' "$PROBE_RUN_CMD" >&8 || true
            sleep 2
            printf '%s\n' "$PROBE_BOGUS_CMD" >&8 || true
            probes_sent=1
            probe_deadline=$(( now_s + probe_window_s ))
            probe_next=$(( now_s + probe_retry_s ))
            echo "probes_injected=ls,ps,$PROBE_RUN_CMD,$PROBE_BOGUS_CMD rx_bytes=$probe_rx_bytes" >> "$cmd_side"
            say "probes injected: ls, ps, $PROBE_RUN_CMD, $PROBE_BOGUS_CMD"
        elif [[ "$probes_sent" -eq 1 && "$now_s" -ge "$probe_next" && "$now_s" -lt "$probe_deadline" ]]; then
            # m-TG-1: bounded re-injection — re-ask whichever probe is
            # still unanswered so TCG-slow registration resolves inside
            # the window instead of reading as a wedge.
            probe_next=$(( now_s + probe_retry_s ))
            probe_retries=$(( probe_retries + 1 ))
            if ! probe_ls_answered; then
                printf 'ls\n' >&8 || true
                sleep 1
            fi
            if ! wire_has "$PROBE_PS_MARKER"; then
                printf 'ps\n' >&8 || true
            fi
            # feat/tcg-smoke-2: the shell-probe legs re-ask on the
            # same cadence. A header-present/rows-missing ps is a
            # live-table miss — re-ask in case the door's census
            # was still seeding. A `run` that answered `pm: door
            # absent` (pm still registering under TCG) re-asks until
            # the door serves RUNV or the window lapses.
            if wire_has "$PROBE_PS_MARKER" && ! probe_ps_rows_answered; then
                printf 'ps\n' >&8 || true
                sleep 1
            fi
            if ! probe_run_answered; then
                printf '%s\n' "$PROBE_RUN_CMD" >&8 || true
                sleep 1
            fi
            if ! probe_bogus_answered; then
                printf '%s\n' "$PROBE_BOGUS_CMD" >&8 || true
            fi
            echo "probe_retry=$probe_retries" >> "$cmd_side"
        fi
        # `run ask` is gated on `[ASSIST] serving door=`: the assistant
        # stages its 96 MiB grant + model under TCG minutes after the
        # prompt, and an ask before that reads `assistant-absent`. Sent
        # once; a started client is never re-spawned.
        if [[ "$with_assistant" -eq 1 && "$probes_sent" -eq 1 && "$ask_sent" -eq 0 ]] \
            && probe_assistant_serving; then
            printf '%s\n' "$PROBE_ASK_CMD" >&8 || true
            ask_sent=1
            say "assistant serving — injected: $PROBE_ASK_CMD"
            echo "ask_injected=1" >> "$cmd_side"
        fi
        if [[ "$probes_sent" -eq 1 ]] && probe_ls_answered && wire_has "$PROBE_PS_MARKER" \
            && probe_ps_rows_answered && probe_ps_census_bounded \
            && probe_run_answered && probe_bogus_answered && probe_assistant_answered; then
            if [[ "$lifecycle_probe" -eq 1 && "$lifecycle_ran" -eq 0 ]]; then
                lifecycle_ran=1
                lifecycle_probe_run || { verdict="lifecycle-probe-fail"; break; }
            fi
            if [[ "$time_probe" -eq 1 && "$time_ran" -eq 0 ]]; then
                time_ran=1
                time_probe_run || { verdict="time-probe-fail"; break; }
            fi
            if [[ "$stdout_probe" -eq 1 && "$stdout_ran" -eq 0 ]]; then
                stdout_ran=1
                stdout_probe_run || { verdict="stdout-probe-fail"; break; }
            fi
            if [[ "$soak_probe" -eq 1 && "$soak_ran" -eq 0 ]]; then
                soak_ran=1
                soak_probe_run || { verdict="soak-probe-fail"; break; }
            fi
            if [[ "$svc_kill_probe" -eq 1 && "$svc_kill_ran" -eq 0 ]]; then
                svc_kill_ran=1
                svc_kill_probe_run || { verdict="svc-kill-probe-fail"; break; }
            fi
            if [[ -n "$disk_probe" ]]; then
                if [[ -z "$disk_stage" ]]; then
                    disk_stage="sent"
                    disk_deadline=$(( now_s + probe_window_s ))
                    disk_next=$(( now_s + probe_retry_s ))
                    if [[ "$disk_probe" == "errors" ]]; then
                        # L2 2.4: not-found, name-too-long, then 9 creates
                        # (table holds 8) -> too-many-files. The per-file
                        # cap (~500 KiB) is host-tested: a 128-byte shell
                        # line cannot fill it in a boot window.
                        printf 'cat disk:nosuchfile\n' >&8 || true
                        sleep 5
                        printf 'write disk:%s x\n' "$(printf 'n%.0s' $(seq 1 33))" >&8 || true
                        sleep 5
                        for i in 1 2 3 4 5 6 7 8 9; do
                            printf 'write disk:e%s x\n' "$i" >&8 || true
                            sleep 8
                        done
                    elif [[ "$disk_probe" == "write" ]]; then
                        printf 'echo %s > disk:f\n' "$DISK_PROBE_TEXT" >&8 || true
                        sleep 20
                    fi
                    [[ "$disk_probe" == "errors" ]] || printf 'cat disk:f\n' >&8 || true
                    echo "disk_probe=$disk_probe injected" >> "$cmd_side"
                    say "disk probe injected ($disk_probe)"
                elif disk_probe_answered; then
                    say "disk probe answered ($disk_probe)"
                    verdict="markers-complete"
                    break
                elif [[ "$now_s" -ge "$disk_deadline" ]]; then
                    verdict="disk-probe-unanswered"
                    break
                elif [[ "$now_s" -ge "$disk_next" ]]; then
                    disk_next=$(( now_s + probe_retry_s ))
                    [[ "$disk_probe" == "errors" ]] || printf 'cat disk:f\n' >&8 || true
                fi
            elif [[ ( "$lifecycle_probe" -eq 1 || "$svc_kill_probe" -eq 1 || "$soak_probe" -eq 1 || "$time_probe" -eq 1 || "$stdout_probe" -eq 1 ) && "$echo_readback" -eq 0 ]]; then
                # L3 --lifecycle-probe owns the post-probe window; the
                # input-edit legs (L1) are neither injected nor required.
                verdict="markers-complete"
                break
            elif [[ "$echo_readback" -eq 0 ]]; then
                if [[ -z "$edit_stage" ]]; then
                    edit_stage="sent"
                    edit_offset="$(wc -c < "$log_path" | tr -d ' ')"
                    edit_deadline=$(( now_s + probe_window_s ))
                    edit_next=$(( now_s + probe_retry_s ))
                    echo "edit_probe_offset=$edit_offset" >> "$cmd_side"
                    edit_inject_missing
                    say "input-edit probes injected (cursor, edit keys, paste, over-cap)"
                elif edit_all_answered; then
                    verdict="markers-complete"
                    break
                elif [[ "$now_s" -ge "$edit_deadline" ]]; then
                    verdict="edit-unanswered"
                    break
                elif [[ "$now_s" -ge "$edit_next" ]]; then
                    edit_next=$(( now_s + probe_retry_s ))
                    edit_inject_missing
                fi
            fi
            if [[ -z "$echo_stage" ]]; then
                echo_stage="export"
                echo_deadline=$(( now_s + probe_window_s ))
                echo_injection_offset="$(wc -c < "$log_path" | tr -d ' ')"
                echo "echo_injection_offset=$echo_injection_offset" >> "$cmd_side"
                printf 'export ECHO_V=lit\n' >&8
                echo "echo_injected=export ECHO_V=lit" >> "$cmd_side"
            elif [[ "$echo_stage" == "export" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage export --quiet; then
                echo_stage="args"
                printf 'run echo a b\n' >&8
                echo "echo_injected=run echo a b" >> "$cmd_side"
            elif [[ "$echo_stage" == "args" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage args --quiet; then
                echo_stage="bare"
                printf 'run echo\n' >&8
                echo "echo_injected=run echo" >> "$cmd_side"
            elif [[ "$echo_stage" == "bare" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage bare --quiet; then
                echo_stage="envp-pos"
                printf 'run echo --envp ECHO_V=lit\n' >&8
                echo "echo_injected=run echo --envp ECHO_V=lit" >> "$cmd_side"
            elif [[ "$echo_stage" == "envp-pos" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage envp-pos --quiet; then
                echo_stage="envp-neg"
                printf 'run echo --envp ECHO_V=zzz\n' >&8
                echo "echo_injected=run echo --envp ECHO_V=zzz" >> "$cmd_side"
            elif [[ "$echo_stage" == "envp-neg" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage envp-neg --quiet; then
                echo_stage="bare0"
                printf 'run --bare echo\n' >&8
                echo "echo_injected=run --bare echo" >> "$cmd_side"
            elif [[ "$echo_stage" == "bare0" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage bare0 --quiet; then
                echo_stage="argv-bound"
                printf 'run echo a b c d e f g h\n' >&8
                echo "echo_injected=run echo a b c d e f g h" >> "$cmd_side"
            elif [[ "$echo_stage" == "argv-bound" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage argv-bound --quiet; then
                echo_stage="envp-missing"
                printf 'run echo --envp\n' >&8
                echo "echo_injected=run echo --envp" >> "$cmd_side"
            elif [[ "$echo_stage" == "envp-missing" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage envp-missing --quiet; then
                echo_stage="envp-over"
                printf 'for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\n' >&8
                echo "echo_injected=for v in 1 2 3 4 5 6 7 8; do export EN_V\$v=x; done" >> "$cmd_side"
                printf 'run echo\n' >&8
                echo "echo_injected=run echo" >> "$cmd_side"
            elif [[ "$echo_stage" == "envp-over" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage envp-over --quiet; then
                echo_stage="envp-recover"
                printf 'for v in 1 2 3 4 5 6 7 8; do unset EN_V$v; done\n' >&8
                echo "echo_injected=for v in 1 2 3 4 5 6 7 8; do unset EN_V\$v; done" >> "$cmd_side"
                printf 'run echo\n' >&8
                echo "echo_injected=run echo" >> "$cmd_side"
            elif [[ "$echo_stage" == "envp-recover" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage envp-recover --quiet; then
                verdict="echo-readback-complete"
                break
            fi
            if [[ "$echo_deadline" -gt 0 && "$now_s" -ge "$echo_deadline" ]]; then
                verdict="echo-unanswered"
                break
            fi
        fi
        if [[ "$probe_deadline" -gt 0 && $(date +%s) -ge $probe_deadline ]]; then
            if [[ -z "$echo_stage" && -z "$disk_stage" && -z "$edit_stage" ]]; then
                verdict="probes-unanswered"
                break
            fi
        fi
    else
        all_seen=1
        for m in "${SMOKE_SPINE[@]}" "${SMOKE_SPINE_EXT[@]}" "${PM_CHAIN[@]}" "${SMOKE_PRESENCE[@]}" "${CHOREO_EXPECT[@]}" "veridian> "; do
            wire_has_marker "$m" || { all_seen=0; break; }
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
if [[ "$echo_readback" -eq 1 ]]; then
    if [[ "$claim_mode" == "claimed" ]] && python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage envp-recover >> "$cmd_side"; then
        echo "echo_gate=pid-bound-3-1-30-31-9-32+bounds-refusals+recover" >> "$cmd_side"
    else
        echo "echo_gate=FAIL stage=${echo_stage:-pre-probe}" >> "$cmd_side"
    fi
fi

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
    # M-TG-1: the ls leg asserts the namespace header LINES, not the
    # bare "vfs:" substring a refusal also emits.
    if ! probe_ls_answered; then
        echo "marker_missing=ls namespace headers (${PROBE_LS_MARKERS[*]} each as a sole line)" >> "$cmd_side"
        say "MISSING marker: ls namespace header lines (${PROBE_LS_MARKERS[*]})"
        fail=1
    fi
    scan_log presence "$PROBE_PS_MARKER" || fail=1
    # feat/tcg-smoke-2 shell-probe legs: the LIST pull must have
    # decoded every live seed row, and both `run` answers must be on
    # the wire in fragment order.
    if ! probe_ps_rows_answered; then
        echo "marker_missing=ps live seed rows (${PROBE_PS_ROWS[*]})" >> "$cmd_side"
        say "MISSING marker: ps live proc rows (${PROBE_PS_ROWS[*]})"
        fail=1
    fi
    scan_log presence "$PROBE_RUN_SPAWN_MARKER" || fail=1
    # n-TS2-1/n-TS2-2: pid-bound exit verdict + single-line typed
    # refusal are predicate legs, not fragment markers.
    if ! probe_run_exit_answered; then
        echo "marker_missing=run exit verdict (wait pid=N exited code=7 bound to a spawned pid)" >> "$cmd_side"
        report_missing_run_exit_marker
        fail=1
    fi
    if ! probe_bogus_answered; then
        echo "marker_missing=bogus refusal line ($PROBE_BOGUS_LINE)" >> "$cmd_side"
        say "MISSING marker: bogus refusal line ($PROBE_BOGUS_LINE)"
        fail=1
    fi
    if [[ "$with_assistant" -eq 1 ]]; then
        if ! probe_assistant_serving; then
            echo "marker_missing=[ASSIST] serving door=" >> "$cmd_side"
            say "MISSING marker: [ASSIST] serving door="
            fail=1
        fi
        if ! probe_ask_answered; then
            echo "marker_missing=run ask answer ([ASK] t1 emitted=N)" >> "$cmd_side"
            say "MISSING marker: run ask answer ([ASK] t1 emitted=N)"
            fail=1
        fi
    fi
    # n-TS2-3: the ps census is bounded, not just floored — a live
    # row outside the seed set + `bye` (pm self-row, a dead domain
    # mis-recorded `live`) fails loud instead of passing silently.
    if ! probe_ps_census_bounded; then
        ps_extra="$(probe_ps_census_extra | paste -sd, -)"
        if [[ -n "$ps_extra" ]]; then
            say "UNEXPECTED ps live rows outside seed census: $ps_extra"
            echo "ps_census_extra=$ps_extra" >> "$cmd_side"
        fi
        # n-TS2R1-2: a pid shared by two distinct live rows fails the
        # same `ps` class under its own sidecar key.
        ps_dup="$(probe_ps_census_dup_pid | paste -sd, -)"
        if [[ -n "$ps_dup" ]]; then
            say "UNEXPECTED ps live rows sharing a pid: $ps_dup"
            echo "ps_census_dup_pid=$ps_dup" >> "$cmd_side"
        fi
        fail=1
    fi
    if [[ "$echo_readback" -eq 0 && -z "$disk_probe" && "$lifecycle_probe" -eq 0 && "$svc_kill_probe" -eq 0 && "$soak_probe" -eq 0 && "$time_probe" -eq 0 && "$stdout_probe" -eq 0 ]]; then
        # L1 (1.2): the input-edit legs (see edit_leg_cmd). Not injected
        # in --disk-probe mode (that leg owns the post-probe window), so
        # not required there either (architect merge, 13/12).
        for _n in 1 2 3 4 5; do
            if ! edit_leg_answered "$_n"; then
                echo "marker_missing=input-edit leg $_n" >> "$cmd_side"
                say "MISSING marker: input-edit probe leg $_n"
                fail=1
            fi
        done
        if edit_raw_control_hit; then
            echo "raw_control_echo=1" >> "$cmd_side"
            say "raw control byte (DEL/^U/^C) on the wire after input-edit injection"
            fail=1
        fi
    fi
    if [[ "$echo_readback" -eq 1 ]] && { [[ "$verdict" != "echo-readback-complete" ]] \
        || ! python3 tools/verify-echo-readback.py "$log_path" --from-offset "$echo_injection_offset" --stage envp-recover; }; then
        echo "marker_missing=echo readback stage=${echo_stage:-pre-probe}" >> "$cmd_side"
        fail=1
    fi
else
    # Unclaimed (or the claim never bound): the full SYS_PRINT set is
    # required, plus the prompt.
    scan_log ordered  "${SMOKE_SPINE_EXT[@]}" || fail=1
    scan_log ordered  "${PM_CHAIN[@]}"         || fail=1
    scan_log presence "${SMOKE_PRESENCE[@]}"   || fail=1
    scan_log presence "${CHOREO_EXPECT[@]}"    || fail=1
    scan_log presence "veridian> "             || fail=1
    [[ "$echo_readback" -eq 0 ]] || fail=1
fi

if [[ "$verdict" == "lifecycle-probe-fail" ]]; then
    say "lifecycle probe failed (see lifecycle_probe_fail in the sidecar)"
    fail=1
fi
if [[ "$verdict" == "time-probe-fail" ]]; then
    say "time probe failed (see time_probe_fail in the sidecar)"
    fail=1
fi
if [[ "$verdict" == "stdout-probe-fail" ]]; then
    say "stdout probe failed (see stdout_probe_fail in the sidecar)"
    fail=1
fi
if [[ "$verdict" == "soak-probe-fail" ]]; then
    say "soak probe failed (see soak_probe_fail / soak_drift_* in the sidecar)"
    fail=1
fi
if [[ "$verdict" == "svc-kill-probe-fail" ]]; then
    say "svc kill probe failed (see svc_kill_probe_fail in the sidecar)"
    fail=1
fi
if [[ "$verdict" == "qemu-exited" ]]; then
    say "QEMU exited on its own before markers completed"
    echo "qemu_early_exit=1" >> "$cmd_side"
    fail=1
fi
if [[ "$verdict" == "probes-unanswered" ]]; then
    # m-TG-2: rx_silent is reserved for a wire that grew by ZERO bytes
    # post-injection — an answered-but-unmatched run (service absent,
    # fallback path, renamed marker) is a distinct sidecar class.
    log_now="$(wc -c < "$log_path" | tr -d ' ')"
    if [[ "$log_now" -le "$probe_rx_bytes" ]]; then
        say "probes unanswered for ${probe_window_s}s — guest UART RX path silent"
        say "(console-side TX proved live by U3WIRE/prompt; suspect the IRQ4 -> rx-thread drain path)"
        echo "rx_silent=1" >> "$cmd_side"
    else
        say "probes unanswered for ${probe_window_s}s — RX answered but expected probe markers absent"
        say "(post-injection traffic rules out a silent RX path; suspect service readiness — pm/vfs/blk registration under TCG, or a wedged domain masked by the held ring)"
        echo "probe_answers_unmatched=1" >> "$cmd_side"
        # feat/tcg-smoke-2: typed per-step classes — a wedged leg
        # names itself so `shell-probe:run-exit` (spawn ACK'd, wait
        # verdict never landed) reads distinct from
        # `shell-probe:bogus-refusal` (the door never typed its
        # no-such-program line). shell_probe_fail rows repeat per
        # unanswered step.
        if ! probe_ls_answered; then
            echo "shell_probe_fail=ls" >> "$cmd_side"
        fi
        if ! { wire_has "$PROBE_PS_MARKER" && probe_ps_rows_answered && probe_ps_census_bounded; }; then
            echo "shell_probe_fail=ps" >> "$cmd_side"
        fi
        if ! wire_has_marker "$PROBE_RUN_SPAWN_MARKER"; then
            echo "shell_probe_fail=run-spawn" >> "$cmd_side"
        elif ! probe_run_exit_answered; then
            echo "shell_probe_fail=run-exit" >> "$cmd_side"
        fi
        if ! probe_bogus_answered; then
            echo "shell_probe_fail=bogus-refusal" >> "$cmd_side"
        fi
        if ! probe_assistant_answered; then
            echo "shell_probe_fail=assistant-ask" >> "$cmd_side"
        fi
    fi
    fail=1
fi
if [[ "$echo_readback" -eq 1 && "$verdict" != "echo-readback-complete" ]]; then
    fail=1
fi
if [[ "$verdict" == "disk-probe-unanswered" ]]; then
    say "disk probe ($disk_probe) unanswered for ${probe_window_s}s"
    echo "disk_probe_fail=1" >> "$cmd_side"
    fail=1
fi

if [[ "$fail" -eq 0 ]]; then
    echo "VERDICT: PASS" >> "$cmd_side"
    say "PASS — boot smoke markers verified (mode=$claim_mode, accel=$accel [$evidence_label]), no forbidden lines"
    [[ "$keep_artifacts" -eq 0 ]] && rm -rf "$initramfs_dir"
    exit $EXIT_PASS
fi

# Failure surfacing: which marker was expected vs what the wire last
# printed — the wedge point sits between the last spine hit and EOF.
say "BOOT-FAIL — expected markers vs last wire state:"
if [[ "$claim_mode" == "claimed" ]]; then
    report_markers=("${SMOKE_SPINE[@]}" "${UART_MARKERS[@]}" "$PROBE_PS_MARKER"
                    "$PROBE_RUN_SPAWN_MARKER")
    probe_ls_answered || say "  expected-but-absent: ls namespace headers (${PROBE_LS_MARKERS[*]} each as a sole line)"
    probe_ps_rows_answered || say "  expected-but-absent: ps live proc rows (${PROBE_PS_ROWS[*]})"
    probe_run_exit_answered || say "  expected-but-absent: wait pid=N exited code=7 (pid-bound to a spawned ACK)"
    probe_bogus_answered || say "  expected-but-absent: $PROBE_BOGUS_LINE"
    probe_ps_census_bounded || say "  unexpected-present: ps live rows $(probe_ps_census_extra | paste -sd, -) dup-pids $(probe_ps_census_dup_pid | paste -sd, -)"
else
    report_markers=("${SMOKE_SPINE[@]}" "${SMOKE_SPINE_EXT[@]}" "${PM_CHAIN[@]}"
                    "${SMOKE_PRESENCE[@]}" "${CHOREO_EXPECT[@]}" "veridian> ")
fi
for m in "${report_markers[@]}"; do
    wire_has_marker "$m" || say "  expected-but-absent: ${m//|/}"
done
say "  last 10 lines on the wire:"
tail -10 "$log_path" | sed 's/^/    | /'
echo "VERDICT: BOOT-FAIL (mode=$claim_mode)" >> "$cmd_side"
exit $EXIT_BOOT_FAIL
