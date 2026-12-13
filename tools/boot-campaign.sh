#!/usr/bin/env bash
# boot-campaign.sh — one build, N boots, boot rate + failure signatures.
#
# Orch3 Native Alpha objectives O1/O2/O9 (docs/orchestration/
# 2026-12-10-plano.md §2, Lane 9 §4.1, Lane 6 §4): measure the boot rate
# on a pinned SHA with an affordable command, and keep the serial log of
# every failure so the failure signature can be classified from evidence
# instead of anecdote.
#
# Modes:
#   build (default)  Boot 1 is also the build boot: check-boot-smoke.sh
#                    --keep builds the ESP once; boots 2..N reuse it via
#                    --skip-build --esp <esp>. A BOOT-FAIL (exit 2) on
#                    the build boot still yields an ESP and the campaign
#                    continues; a HARNESS-FAIL (exit 3) with no ESP
#                    aborts the campaign.
#   --esp DIR        Skip compilation and boot DIR N times. Note the
#                    smoke script's staging is unconditional: every run
#                    re-stages DIR (BOOTX64.EFI, kernel.bin, init.elf,
#                    initramfs.tar) from the artifacts in the effective
#                    CARGO_TARGET_DIR before booting. So --esp reuses
#                    the esp DIR plus its provenance artifacts together;
#                    point CARGO_TARGET_DIR at the directory that built
#                    DIR (the tool checks the three key artifacts up
#                    front and aborts as harness-fail if they are gone).
#                    The campaign SHA is then a label: the actual HEAD
#                    is recorded too.
#
# Every boot runs under tools/with-qemu-slot.sh (default slot 3, the
# boot/campaign slot), sequentially. Sequential is deliberate: the P0
# prompt hang is load-sensitive, so a campaign measures one variable.
#
# Build-mode evidence rules: --sha must resolve to HEAD and the tree
# must be clean, otherwise the built image is not the labelled SHA and
# the campaign aborts as a harness failure. In --esp mode a dirty tree
# is allowed (the image is prebuilt) and HEAD is recorded alongside.
# Untracked build outputs under the effective CARGO_TARGET_DIR (and the
# in-tree group defaults target-boot/ and target/) do not count as a
# dirty tree: they are outputs, not source (fix for the 9.1 clean-tree
# test, 2026-12-10; tracked changes always count).
#
# --accel tcg|kvm (default tcg) is forwarded to check-boot-smoke.sh and
# labelled in the summary as TCG-local or KVM-local evidence; the accel
# never changes the marker set.
#
# --qemu-extra "ARGS" is forwarded to check-boot-smoke.sh (recorded in
# each run's sidecar and in campaign-summary.txt). --p0-icount is the
# named regression mode for the Lane 6 P0 (intermittent banner-no-prompt
# hang, `[CONSOLE] ERR streak`): it is --qemu-extra
# "-icount shift=2,sleep=off", under which the pre-fix kernel fails
# deterministically (0/5 boots) and the fixed one passes (10/10). Root
# cause: a pending LAPIC tick was postponed; see
# docs/validation/2026-12-12-l6-p0.md (merge 7d3fd5339). Expect 100%;
# any banner-no-prompt+busy-streak there is a regression of that fix.
#
# Output (default: <CARGO_TARGET_DIR>/campaigns/<sha12>-<stamp>/):
#   campaign-summary.txt   counts, rate, signature table, failure list
#   results.tsv            run / class / exit / duration_s / mode
#   runs/run-NNN/          smoke.txt, serial.log, boot-smoke.cmd.txt,
#                          signature.txt (failures only)
#
# Failure signatures (from the serial wire + smoke sidecar):
#   harness-fail                    smoke exited 3/4 (tooling/env, not a
#                                   guest verdict; detail from smoke.txt)
#   panic-or-fatal                  PANIC/FATAL on the wire
#   banner-no-prompt+busy-streak    shell banner, no prompt, and a
#                                   [CONSOLE] ERR streak suppressed=N
#                                   (the known P0 signature, §L6.2)
#   banner-no-prompt                shell banner but no prompt
#   other                           anything else (see signature.txt)
#
# Exit codes (campaign level):
#   0  every completed boot passed
#   2  campaign completed with at least one boot-fail/harness-fail run
#   3  harness abort before evidence (bad args, SHA/tree mismatch in
#      build mode, build produced no ESP, missing tools)
#
# Usage:
#   tools/boot-campaign.sh --sha <sha> -n <N> [--esp DIR] [--out DIR]
#                          [--timeout S] [--memory MiB] [--slot 1-4]
#                          [--accel tcg|kvm] [--qemu-extra "ARGS"]
#                          [--p0-icount]
# CARGO_TARGET_DIR defaults to <root>/target-boot (plan §3.5 group dir
# for L6/L9) and is exported to the smoke runs; CARGO_BUILD_JOBS is
# inherited from the caller (plan budget: 3).
set -uo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
project_root="$(cd -- "$script_dir/.." && pwd)"
cd "$project_root"

smoke="$project_root/tools/check-boot-smoke.sh"
slot_tool="$project_root/tools/with-qemu-slot.sh"

say() { echo "[boot-campaign] $*"; }
die_harness() { say "HARNESS-FAIL: $*" >&2; exit 3; }

# tree_dirty_after_build_outputs — `git status --porcelain` minus
# untracked entries under build-output dirs: the effective
# CARGO_TARGET_DIR when it sits inside the tree, plus the in-tree
# group defaults target-boot/ and target/. Tracked changes always
# count. (9.1 defect: a leftover untracked wt/target-boot/ made a
# clean tree read dirty while CARGO_TARGET_DIR pointed at the shared
# external group dir.)
tree_dirty_after_build_outputs() {
    local line path cargo_rel=""
    if [[ "${CARGO_TARGET_DIR:-}" == "$project_root"/* ]]; then
        cargo_rel="${CARGO_TARGET_DIR#$project_root/}"
    fi
    while IFS= read -r line; do
        [[ -n "$line" ]] || continue
        if [[ "$line" == "?? "* ]]; then
            path="${line:3}"
            path="${path#[\"}"; path="${path%\"}"
            if [[ -n "$cargo_rel" && ( "$path" == "$cargo_rel/"* || "$path" == "$cargo_rel" ) ]]; then
                continue
            fi
            [[ "$path" == target-boot/* || "$path" == target/* || "$path" == target-boot || "$path" == target ]] && continue
        fi
        printf '%s\n' "$line"
    done < <(git status --porcelain)
}

n=50
sha_arg=""
esp_arg=""
out_arg=""
timeout_s=""
memory_mib=""
slot=3
accel="tcg"
qemu_extra="${SMOKE_QEMU_EXTRA:-}"
P0_ICOUNT_ARGS="-icount shift=2,sleep=off"

usage() { sed -n '2,85p' "$0"; exit "${1:-0}"; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        -n|--count)   n="$2"; shift 2 ;;
        --sha)        sha_arg="$2"; shift 2 ;;
        --esp)        esp_arg="$2"; shift 2 ;;
        --out)        out_arg="$2"; shift 2 ;;
        --timeout)    timeout_s="$2"; shift 2 ;;
        --memory)     memory_mib="$2"; shift 2 ;;
        --slot)       slot="$2"; shift 2 ;;
        --accel)      accel="$2"; shift 2 ;;
        --qemu-extra) qemu_extra="$2"; shift 2 ;;
        --p0-icount)  qemu_extra="$P0_ICOUNT_ARGS"; shift ;;
        -h|--help)    usage 0 ;;
        *) echo "boot-campaign: unknown flag $1" >&2; usage 3 ;;
    esac
done

[[ "$n" =~ ^[1-9][0-9]*$ ]] || die_harness "-n must be a positive integer (got: $n)"
[[ "$slot" =~ ^[1-4]$ ]] || die_harness "--slot must be 1..4 (got: $slot)"
[[ "$accel" == "tcg" || "$accel" == "kvm" ]] || die_harness "--accel must be tcg|kvm (got: $accel)"
evidence_label="TCG-local"
[[ "$accel" == "kvm" ]] && evidence_label="KVM-local"
[[ -x "$smoke" ]] || die_harness "smoke script not executable: $smoke"
[[ -x "$slot_tool" ]] || die_harness "slot wrapper not executable: $slot_tool"
command -v git >/dev/null 2>&1 || die_harness "git not found"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$project_root/target-boot}"

head_sha="$(git rev-parse HEAD)"
if [[ -n "$sha_arg" ]]; then
    campaign_sha="$(git rev-parse --verify "${sha_arg}^{commit}" 2>/dev/null)" \
        || die_harness "--sha does not resolve: $sha_arg"
else
    campaign_sha="$head_sha"
fi

esp=""
build_mode=1
if [[ -n "$esp_arg" ]]; then
    build_mode=0
    esp="$esp_arg"
    [[ "$esp" == /* ]] || esp="$project_root/$esp"
    [[ -f "$esp/EFI/BOOT/BOOTX64.EFI" ]] \
        || die_harness "--esp has no EFI/BOOT/BOOTX64.EFI: $esp"
    # --skip-build still re-stages the ESP from CARGO_TARGET_DIR on
    # every boot (smoke script staging is unconditional), so the
    # provenance artifacts must be present or every run is harness-fail.
    for art in "x86_64-unknown-uefi/release/veridian-bootloader.efi" \
               "x86_64-unknown-none/release/veridian-kernel" \
               "x86_64-unknown-none/release/init"; do
        [[ -f "$CARGO_TARGET_DIR/$art" ]] \
            || die_harness "--esp mode needs artifacts in CARGO_TARGET_DIR ($CARGO_TARGET_DIR/$art missing); set CARGO_TARGET_DIR to the directory that built $esp"
    done
else
    [[ "$campaign_sha" == "$head_sha" ]] \
        || die_harness "build mode requires --sha == HEAD ($head_sha), got $campaign_sha; pass --esp for a prebuilt image of another SHA"
    dirty_tree="$(tree_dirty_after_build_outputs)"
    [[ -z "$dirty_tree" ]] \
        || die_harness "dirty tree in build mode: the image would not be $campaign_sha (commit/stash, or use --esp); status: $dirty_tree"
fi

stamp="$(date +%Y%m%d-%H%M%S)"
out="${out_arg:-$CARGO_TARGET_DIR/campaigns/${campaign_sha:0:12}-$stamp}"
mkdir -p "$out/runs" || die_harness "cannot create output dir: $out"
results_tsv="$out/results.tsv"
summary_txt="$out/campaign-summary.txt"
failures_txt="$out/failures.txt"
printf 'run\tclass\texit\tduration_s\tmode\n' > "$results_tsv"
printf '' > "$failures_txt"

start_iso="$(date -Is)"
say "campaign sha=${campaign_sha} head=${head_sha} n=${n} slot=${slot} accel=${accel} qemu_extra="${qemu_extra:-none}" [${evidence_label}] mode=$([[ $build_mode -eq 1 ]] && echo build || echo esp)"
say "esp: ${esp:-<built by boot 1>}"
say "out: $out"

pass_n=0; boot_n=0; harness_n=0; completed=0
declare -A sig_counts=()
built_esp=""

classify() {
    # classify <serial.log> <cmd.txt|->  sets SIG_KEY and SIG_DETAIL
    local serial="$1" cmd="$2"
    SIG_KEY="other"; SIG_DETAIL=""
    [[ -f "$serial" ]] || { SIG_DETAIL="no serial log"; return; }
    local banner prompt suppressed detail
    banner="$(grep -acF 'veridian shell (u4)' "$serial" 2>/dev/null || true)"
    prompt="$(grep -acF 'veridian> ' "$serial" 2>/dev/null || true)"
    suppressed="$(grep -aoE 'streak suppressed=[0-9]+' "$serial" 2>/dev/null | tail -n 1 || true)"
    if grep -aqE 'PANIC|FATAL' "$serial" 2>/dev/null; then
        SIG_KEY="panic-or-fatal"
        SIG_DETAIL="$(grep -aE 'PANIC|FATAL' "$serial" | head -n 1)"
    elif [[ "${banner:-0}" -gt 0 && "${prompt:-0}" -eq 0 && -n "$suppressed" ]]; then
        SIG_KEY="banner-no-prompt+busy-streak"
        SIG_DETAIL="banner=1 prompt=0 ${suppressed}"
    elif [[ "${banner:-0}" -gt 0 && "${prompt:-0}" -eq 0 ]]; then
        SIG_KEY="banner-no-prompt"
        SIG_DETAIL="banner=1 prompt=0"
    fi
    if [[ -n "$cmd" && -f "$cmd" ]]; then
        detail="$(grep -aE 'marker_missing=|shell_probe_fail=|stop_reason=' "$cmd" | tr '\n' ' ' || true)"
        [[ -n "$detail" ]] && SIG_DETAIL="${SIG_DETAIL:+$SIG_DETAIL }$detail"
    fi
    [[ -n "$SIG_DETAIL" ]] || SIG_DETAIL="$(tail -n 1 "$serial" 2>/dev/null || true)"
}

write_summary() {
    local end_iso rate
    end_iso="$(date -Is)"
    if [[ $completed -gt 0 ]]; then
        rate="$(LC_ALL=C awk -v p="$pass_n" -v c="$completed" 'BEGIN{printf "%.1f%%", 100*p/c}')"
    else
        rate="n/a"
    fi
    {
        echo "boot-campaign summary"
        echo "campaign_sha: $campaign_sha"
        echo "head_sha: $head_sha"
        echo "esp: ${built_esp:-$esp}"
        echo "slot: $slot"
        echo "accel: $accel"
        echo "qemu_extra: ${qemu_extra:-none}"
        echo "evidence: $evidence_label"
        echo "started: $start_iso"
        echo "finished: $end_iso"
        echo "requested_boots: $n"
        echo "completed_boots: $completed"
        echo "pass: $pass_n"
        echo "boot_fail: $boot_n"
        echo "harness_fail: $harness_n"
        echo "pass_rate: $rate"
        echo "failure_signatures:"
        if [[ ${#sig_counts[@]} -eq 0 ]]; then
            echo "  none"
        else
            printf '%s\n' "${!sig_counts[@]}" | sort | while IFS= read -r k; do
                echo "  $k: ${sig_counts[$k]}"
            done
        fi
        echo "failures (run class signature serial_log):"
        if [[ -s "$failures_txt" ]]; then
            cat "$failures_txt"
        else
            echo "  none"
        fi
        echo "results_tsv: $results_tsv"
    } > "$summary_txt"
    cat "$summary_txt"
}

run_one() {
    # run_one <index> <build|skip>
    local idx="$1" mode="$2"
    local run_id run_dir
    run_id="$(printf 'run-%03d' "$idx")"
    run_dir="$out/runs/$run_id"
    mkdir -p "$run_dir/runs-root"

    local -a smoke_args=(--log "$run_dir/serial.log")
    if [[ "$mode" == "build" ]]; then
        smoke_args+=(--keep)
    else
        smoke_args+=(--skip-build --esp "$esp")
    fi
    [[ -n "$timeout_s" ]] && smoke_args+=(--timeout "$timeout_s")
    [[ -n "$memory_mib" ]] && smoke_args+=(--memory "$memory_mib")
    smoke_args+=(--accel "$accel")
    [[ -n "$qemu_extra" ]] && smoke_args+=(--qemu-extra "$qemu_extra")

    local t0 t1 rc dur cls boot_dir cmd_txt
    t0="$(date +%s)"
    say "$run_id ($mode) booting..."
    "$slot_tool" "$slot" env RUN_ROOT="$run_dir/runs-root" \
        "$smoke" "${smoke_args[@]}" > "$run_dir/smoke.txt" 2>&1
    rc=$?
    t1="$(date +%s)"; dur=$((t1 - t0))

    case $rc in
        0) cls="pass"; pass_n=$((pass_n + 1)) ;;
        2) cls="boot-fail"; boot_n=$((boot_n + 1)) ;;
        4) cls="harness-fail"; harness_n=$((harness_n + 1)) ;;
        *) cls="harness-fail"; harness_n=$((harness_n + 1)) ;;
    esac
    completed=$((completed + 1))
    printf '%s\t%s\t%s\t%s\t%s\n' "$run_id" "$cls" "$rc" "$dur" "$mode" >> "$results_tsv"
    say "$run_id $cls exit=$rc ${dur}s (log: $run_dir/serial.log)"

    boot_dir="$(sed -n 's/^\[check-boot-smoke\] run dir: //p' "$run_dir/smoke.txt" | tail -n 1)"
    cmd_txt=""
    if [[ -n "$boot_dir" && -f "$boot_dir/boot-smoke.cmd.txt" ]]; then
        cmd_txt="$run_dir/boot-smoke.cmd.txt"
        cp -a "$boot_dir/boot-smoke.cmd.txt" "$cmd_txt" 2>/dev/null || cmd_txt=""
    fi
    if [[ "$mode" == "build" && -n "$boot_dir" && -f "$boot_dir/esp/EFI/BOOT/BOOTX64.EFI" ]]; then
        built_esp="$boot_dir/esp"
        esp="$built_esp"
    fi

    if [[ "$cls" != "pass" ]]; then
        if [[ "$cls" == "harness-fail" ]]; then
            SIG_KEY="harness-fail"
            SIG_DETAIL="$(grep -a 'HARNESS-FAIL' "$run_dir/smoke.txt" 2>/dev/null | tail -n 1 || true)"
            [[ -n "$SIG_DETAIL" ]] || SIG_DETAIL="smoke exit=$rc (see smoke.txt)"
        else
            classify "$run_dir/serial.log" "$cmd_txt"
        fi
        sig_counts["$SIG_KEY"]=$(( ${sig_counts["$SIG_KEY"]:-0} + 1 ))
        {
            echo "signature: $SIG_KEY"
            echo "detail: $SIG_DETAIL"
            echo "exit: $rc class: $cls duration_s: $dur"
            echo "--- refusal/marker lines ---"
            grep -aE '\[CONSOLE\] ERR|veridian shell|VERDICT|PANIC|FATAL|\[EXCEPTION\]' "$run_dir/serial.log" 2>/dev/null | head -n 20 || true
            echo "--- last 10 serial lines ---"
            tail -n 10 "$run_dir/serial.log" 2>/dev/null || true
        } > "$run_dir/signature.txt"
        echo "$run_id $cls $SIG_KEY $run_dir/serial.log" >> "$failures_txt"
    fi
}

if [[ $build_mode -eq 1 ]]; then
    run_one 1 build
    if [[ -z "$built_esp" ]]; then
        say "build boot produced no ESP; campaign aborted" >&2
        write_summary
        exit 3
    fi
    first_skip=2
else
    first_skip=1
fi

for ((i = first_skip; i <= n; i++)); do
    run_one "$i" skip
done

write_summary
if [[ $boot_n -gt 0 || $harness_n -gt 0 ]]; then
    exit 2
fi
exit 0
