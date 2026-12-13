#!/usr/bin/env bash
# pre-push.sh -- one entry point for the pre-push gate tiers (Lane 9,
# wave48 prep). Plan: docs/validation/2026-12-13-lane9-wave48-pre-push-gate-plan.md
#
# Implemented so far (cheapest first):
#   tier 0  check-all     tools/check-all.sh (9 lightweight gates)
#   tier 1  shared        cargo test --manifest-path shared/Cargo.toml
#           vfs-proto     cargo test --manifest-path
#                         crates/veridian-vfs-core/Cargo.toml --lib
#   tier 2  init, kernel, kernel-hypervisor, llm_agent, libveridian
#           cargo build --target x86_64-unknown-none from repo root
#           (build-std wanted here); bootloader
#           (--target x86_64-unknown-uefi) only with --full or an
#           explicit --only bootloader. Each build records its
#           artifact size + sha256 in the gate log and summary
#           (kernel and kernel-hypervisor share one artifact path, so
#           the record is taken immediately after each build).
#   tier 3  r01a          tools/run-r01a-host.sh, unfiltered (full
#                         suite; wrapper cds out of the repo and sets
#                         RUST_MIN_STACK=64MiB). Dedicated
#                         CARGO_TARGET_DIR under target/gate-pre-push/
#                         and CARGO_NET_OFFLINE=true; the wrapper's
#                         TMPDIR cd is guarded (TMPDIR inside the repo
#                         would reintroduce the E0152 trap, so that is
#                         INCOMPLETE, not a misleading FAIL). The
#                         suite's own `test result:` line is recorded
#                         in the summary; no census count is hardcoded
#                         here (plan section 4).
# Default = tiers 0-3 (bootloader only with --full): the pre-push
# gate, exit 0 only when every selected gate passes. --quick is the
# intended tiers 0-1 scope, labelled QUICK; --only runs are labelled
# PARTIAL and can exit 0 for their stated scope only.
#
# Tier 1 runs cargo on a scratch copy of each crate OUTSIDE the repo
# tree (mktemp under ${TMPDIR:-/tmp}, source only, removed after) with
# a standalone manifest (empty [workspace] table): neither neutral CWD
# nor a scratch dir inside the repo escapes the repo .cargo/config.toml
# [unstable] build-std -- cargo config discovery walks manifest
# ancestors too. Measured 2026-12-13: both variants still compiled
# build-std core and died E0152; the wave47 lanes' /tmp scratch copy
# is the method that works. Build artifacts stay in a dedicated
# CARGO_TARGET_DIR under target/gate-pre-push/ (never the lanes'
# shared target, never the 512 MiB /tmp tmpfs).
# The pinned toolchain channel is exported from rust-toolchain.toml
# (neutral CWD escapes its discovery); cargo is found via PATH or the
# standard rustup bin dir. The gate never installs anything:
# RUSTUP_AUTO_INSTALL=0, missing cargo/toolchain is INCOMPLETE.
#
# USAGE
#   tools/pre-push.sh [--quick|--full] [--only TIER|GATE]...
#                     [--keep-going] [--list] [--gate-dir DIR]
#                     [--log-dir DIR]
#
#   --quick         tiers 0-1 only, labelled (never a full pass)
#   --full          default tiers plus tier2 bootloader (UEFI target)
#   --only X        run only tier0|tier1|tier2|tier3|check-all|shared|
#                   vfs-proto|init|kernel|kernel-hypervisor|llm_agent|
#                   libveridian|bootloader|r01a
#                   (repeatable; validated before anything runs)
#   --keep-going    run every selected gate even after a FAIL
#                   (default: fail-fast between tiers/gates)
#   --list          print tiers/gates and exit 0
#   --gate-dir DIR  directory holding stub gate scripts named
#                   check-all.sh / tier<N>-<gate>.sh
#                   (fixture tests only; default: real gates)
#   --log-dir DIR   log/summary dir (default target/gate-pre-push)
#
# EXIT (same aggregate semantics as check-all.sh)
#   0  every selected gate PASS
#   1  at least one gate FAIL (FAIL outranks INCOMPLETE)
#   2  no FAIL but at least one INCOMPLETE (exit-2 gate, missing
#      cargo/toolchain, unsafe TMPDIR for tier 3), or usage error.
#      INCOMPLETE is never folded into PASS.
#
# Passing is TESTED+BUILT evidence only -- nothing here boots a
# guest, and ESP pin + guest boot stay manual (plan section 6).
set -u

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
gate_dir=""
log_dir="$project_root/target/gate-pre-push"
quick=0
full=0
keep_going=0
only=()

die() { printf '[ERROR] %s\n' "$*" >&2; exit 2; }

# Gate table: tier|name
gate_table=(
    "0|check-all"
    "1|shared"
    "1|vfs-proto"
    "2|init"
    "2|kernel"
    "2|kernel-hypervisor"
    "2|llm_agent"
    "2|libveridian"
    "2|bootloader"
    "3|r01a"
)

while [[ $# -gt 0 ]]; do
    case "$1" in
        --quick) quick=1; shift ;;
        --full) full=1; shift ;;
        --keep-going) keep_going=1; shift ;;
        --only) [[ $# -ge 2 ]] || die "--only needs a tier or gate name"; only+=("$2"); shift 2 ;;
        --gate-dir) [[ $# -ge 2 ]] || die "--gate-dir needs a directory"; gate_dir="$2"; shift 2 ;;
        --log-dir) [[ $# -ge 2 ]] || die "--log-dir needs a directory"; log_dir="$2"; shift 2 ;;
        --list)
            printf 'tier0 check-all\ntier1 shared\ntier1 vfs-proto\n'
            printf 'tier2 init\ntier2 kernel\ntier2 kernel-hypervisor\n'
            printf 'tier2 llm_agent\ntier2 libveridian\n'
            printf 'tier2 bootloader (--full only)\n'
            printf 'tier3 r01a\n'
            exit 0 ;;
        -h|--help) sed -n '2,75p' "$0"; exit 0 ;;
        *) die "unknown argument: $1 (see --help)" ;;
    esac
done

[[ "$quick" -eq 1 && "$full" -eq 1 ]] && die "--quick and --full are mutually exclusive"

known() {
    case "$1" in
        tier0|tier1|tier2|tier3|check-all|shared|vfs-proto|init|kernel|\
        kernel-hypervisor|llm_agent|libveridian|bootloader|r01a) return 0 ;;
        *) return 1 ;;
    esac
}
for name in "${only[@]+"${only[@]}"}"; do
    known "$name" || die "unknown tier/gate: $name (see --list)"
done

selected() { # tier name
    if [[ "${#only[@]}" -eq 0 ]]; then
        [[ "$quick" -eq 1 && "$1" -ge 2 ]] && return 1
        [[ "$2" == "bootloader" && "$full" -eq 0 ]] && return 1
        return 0
    fi
    local want
    for want in "${only[@]}"; do
        [[ "$want" == "$2" ]] && return 0
        # tier2 selection excludes bootloader (plan: --full only);
        # explicit --only bootloader above still runs it.
        if [[ "$want" == "tier$1" ]]; then
            [[ "$2" == "bootloader" && "$full" -eq 0 ]] || return 0
        fi
    done
    return 1
}

# Absolutise dirs: tier 2 cds to the repo root, so a relative
# --log-dir/--gate-dir must not silently move mid-run.
case "$log_dir" in /*) ;; *) log_dir="$PWD/$log_dir" ;; esac
if [[ -n "$gate_dir" ]]; then
    case "$gate_dir" in /*) ;; *) gate_dir="$PWD/$gate_dir" ;; esac
fi
mkdir -p "$log_dir/neutral" || die "cannot create $log_dir"

# Toolchain discovery, inherited from check-inv-sym-parity.sh: pinned
# channel from rust-toolchain.toml, cargo via rustup bin fallback.
if [[ -z "${RUSTUP_TOOLCHAIN:-}" && -f "$project_root/rust-toolchain.toml" ]]; then
    pinned_channel="$(sed -n 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' \
        "$project_root/rust-toolchain.toml" | head -n 1)"
    [[ -n "$pinned_channel" ]] && export RUSTUP_TOOLCHAIN="$pinned_channel"
fi
if ! command -v cargo >/dev/null 2>&1 && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
export RUSTUP_AUTO_INSTALL=0
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"

run_gate() { # name -> exit code; output to stdout (redirected by caller)
    local name="$1"
    if [[ -n "$gate_dir" ]]; then
        local stub
        case "$name" in
            check-all) stub="$gate_dir/check-all.sh" ;;
            shared|vfs-proto) stub="$gate_dir/tier1-$name.sh" ;;
            r01a) stub="$gate_dir/tier3-r01a.sh" ;;
            *) stub="$gate_dir/tier2-$name.sh" ;;
        esac
        [[ -f "$stub" ]] || { printf 'stub gate missing: %s\n' "$stub"; return 2; }
        bash "$stub"
        return $?
    fi
    case "$name" in
        check-all)
            bash "$project_root/tools/check-all.sh" ;;
        shared|vfs-proto)
            if ! command -v cargo >/dev/null 2>&1; then
                printf 'cargo not found (PATH or %s): tier1 INCOMPLETE, nothing installed by this gate\n' \
                    "$HOME/.cargo/bin/cargo"
                return 2
            fi
            # Scratch copy outside repo tree (see header: E0152).
            # TMPDIR inside the repo would silently reintroduce the
            # build-std trap, so assert the scratch really is outside.
            local scratch extra=() rc
            scratch="$(mktemp -d)" || return 2
            scratch="$(cd "$scratch" && pwd -P)" || return 2
            case "$scratch" in
                "$project_root"|"$project_root"/*)
                    printf 'scratch %s is inside repo %s (TMPDIR?): E0152 trap, tier1 INCOMPLETE\n' \
                        "$scratch" "$project_root"
                    rm -rf "$scratch"; return 2 ;;
            esac
            if [[ "$name" == "shared" ]]; then
                # Hardcoded standalone manifest below (real one uses
                # workspace inheritance): pin it against drift.
                local m_name m_lib w_ver w_ed
                m_name="$(sed -n 's/^name = "\([^"]*\)"/\1/p' "$project_root/shared/Cargo.toml" | head -n1)"
                m_lib="$(sed -n '/^\[lib\]/,/^\[/s/^name = "\([^"]*\)"/\1/p' "$project_root/shared/Cargo.toml" | head -n1)"
                w_ver="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\([^"]*\)"/\1/p' "$project_root/Cargo.toml" | head -n1)"
                w_ed="$(sed -n '/^\[workspace.package\]/,/^\[/s/^edition = "\([^"]*\)"/\1/p' "$project_root/Cargo.toml" | head -n1)"
                if [[ "$m_name" != "veridian-shared" || "$m_lib" != "veridian_shared" \
                   || "$w_ver" != "0.1.0" || "$w_ed" != "2024" ]]; then
                    printf 'shared manifest drift: name=%s lib=%s version=%s edition=%s vs hardcoded veridian-shared/veridian_shared/0.1.0/2024 -- update pre-push.sh\n' \
                        "$m_name" "$m_lib" "$w_ver" "$w_ed"
                    rm -rf "$scratch"; return 2
                fi
                cp -r "$project_root/shared/src" "$scratch/src" \
                    || { rm -rf "$scratch"; return 2; }
                cat > "$scratch/Cargo.toml" <<'EOF'
[package]
name = "veridian-shared"
version = "0.1.0"
edition = "2024"

[lib]
name = "veridian_shared"

[workspace]
EOF
            else
                cp -r "$project_root/crates/veridian-vfs-core/src" "$scratch/src" \
                    && cp -r "$project_root/crates/veridian-vfs-core/examples" \
                          "$scratch/examples" \
                    && cp "$project_root/crates/veridian-vfs-core/Cargo.toml" \
                       "$scratch/Cargo.toml" \
                    && printf '\n[workspace]\n' >> "$scratch/Cargo.toml" \
                    || { printf 'scratch copy failed for %s\n' "$name"
                         rm -rf "$scratch"; return 2; }
                extra=(--lib)
            fi
            ( cd "$scratch" && \
              CARGO_TARGET_DIR="$log_dir/cargo-host" \
              cargo test --offline --manifest-path "$scratch/Cargo.toml" \
                  "${extra[@]}" )
            rc=$?
            rm -rf "$scratch"
            return $rc
            ;;
        init|kernel|kernel-hypervisor|llm_agent|libveridian|bootloader)
            if ! command -v cargo >/dev/null 2>&1; then
                printf 'cargo not found (PATH or %s): tier2 INCOMPLETE, nothing installed by this gate\n' \
                    "$HOME/.cargo/bin/cargo"
                return 2
            fi
            # Bare-metal builds run from the repo root, where the
            # .cargo/config.toml build-std is wanted (plan 2.4.1).
            # One dedicated target dir shared by tier 2 only, so the
            # hypervisor kernel reuses plain-kernel artifacts.
            # Per-package linker scripts, mirroring the boot runners:
            # .cargo/config.toml target rustflags link kernel/linker.ld
            # into EVERY x86_64-unknown-none binary, which breaks init
            # (undefined __init_image_end, measured 2026-12-13) and is
            # wrong for agents. RUSTFLAGS env replaces config rustflags.
            # Target dir per rustflags class (kernel pair shares, so
            # hypervisor reuses plain-kernel artifacts; switching
            # RUSTFLAGS in one dir would rebuild deps every gate).
            local pkg target artifact extra=() rustflags="" tclass="$name"
            local agent_flags="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
            case "$name" in
                init) pkg=init; target=x86_64-unknown-none; artifact=init
                        rustflags="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" ;;
                kernel) pkg=veridian-kernel; target=x86_64-unknown-none
                        artifact=veridian-kernel ;;
                kernel-hypervisor)
                        pkg=veridian-kernel; target=x86_64-unknown-none
                        artifact=veridian-kernel; tclass=kernel
                        extra=(--features hypervisor-linux-smoke,linux-guest-embedded-payload) ;;
                llm_agent) pkg=llm_agent; target=x86_64-unknown-none
                        artifact=llm_agent; rustflags="$agent_flags" ;;
                libveridian) pkg=libveridian; target=x86_64-unknown-none
                        artifact=liblibveridian.rlib ;;
                bootloader) pkg=veridian-bootloader
                        target=x86_64-unknown-uefi
                        artifact=veridian-bootloader.efi ;;
            esac
            local bare_target="$log_dir/cargo-baremetal/$tclass"
            printf 'RUSTFLAGS=%q cargo build --offline -p %s --target %s %s\n' \
                "$rustflags" "$pkg" "$target" "${extra[*]}"
            # Empty RUSTFLAGS env still replaces config rustflags
            # (kernel then links without kernel/linker.ld: undefined
            # __kernel_end, measured 2026-12-13) -- unset instead.
            ( cd "$project_root" && \
              if [[ -n "$rustflags" ]]; then export RUSTFLAGS="$rustflags"
              else unset RUSTFLAGS; fi && \
              CARGO_TARGET_DIR="$bare_target" \
              cargo build --offline -p "$pkg" --target "$target" \
                  "${extra[@]}" )
            local brc=$?
            [[ "$brc" -eq 0 ]] || return $brc
            local path="$bare_target/$target/debug/$artifact"
            if [[ ! -f "$path" ]]; then
                printf 'build succeeded but artifact missing: %s\n' "$path"
                return 1
            fi
            # Record size+sha NOW: kernel-hypervisor overwrites the
            # plain kernel artifact path on its own run.
            printf 'ELF %s %s bytes sha256=%s\n' "$name" \
                "$(stat -c %s "$path")" \
                "$(sha256sum "$path" | cut -d' ' -f1)"
            return 0
            ;;
        r01a)
            if ! command -v cargo >/dev/null 2>&1; then
                printf 'cargo not found (PATH or %s): tier3 INCOMPLETE, nothing installed by this gate\n' \
                    "$HOME/.cargo/bin/cargo"
                return 2
            fi
            # Wrapper cds to ${TMPDIR:-/tmp} to escape build-std; a
            # TMPDIR inside the repo silently reintroduces E0152, and
            # a missing one makes the cd fail as a misleading FAIL.
            local tmpdir="${TMPDIR:-/tmp}" tmpdir_abs
            if [[ ! -d "$tmpdir" ]]; then
                printf 'TMPDIR %s does not exist: tier3 INCOMPLETE (wrapper cds there)\n' \
                    "$tmpdir"
                return 2
            fi
            tmpdir_abs="$(cd "$tmpdir" && pwd -P)" || return 2
            case "$tmpdir_abs" in
                "$project_root"|"$project_root"/*)
                    printf 'TMPDIR %s is inside repo %s: E0152 trap, tier3 INCOMPLETE\n' \
                        "$tmpdir_abs" "$project_root"
                    return 2 ;;
            esac
            printf 'CARGO_TARGET_DIR=%s CARGO_NET_OFFLINE=true %s (full suite, no filter)\n' \
                "$log_dir/cargo-r01a" "$project_root/tools/run-r01a-host.sh"
            CARGO_TARGET_DIR="$log_dir/cargo-r01a" \
            CARGO_NET_OFFLINE=true \
                sh "$project_root/tools/run-r01a-host.sh"
            return $?
            ;;
    esac
}

head_sha="$(cd "$project_root" && git rev-parse --short HEAD 2>/dev/null || printf 'unknown')"
load_avg="$(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null || printf 'unknown')"
printf '[PRE-PUSH] HEAD %s toolchain %s CARGO_BUILD_JOBS=%s load %s\n' \
    "$head_sha" "${RUSTUP_TOOLCHAIN:-default}" "$CARGO_BUILD_JOBS" "$load_avg"
load1="${load_avg%% *}"
if awk "BEGIN{exit !($load1 > 6)}" 2>/dev/null; then
    printf '[PRE-PUSH] WARNING load > 6: contended run, durations/flakes not budgeted (plan section 5)\n'
fi
[[ "$quick" -eq 1 ]] && printf '[PRE-PUSH] QUICK: tiers 2-3 not run\n'
[[ "$full" -eq 1 ]] && printf '[PRE-PUSH] FULL: tier2 includes bootloader\n'
[[ "${#only[@]}" -gt 0 ]] && printf '[PRE-PUSH] PARTIAL: --only %s (not the full gate)\n' "${only[*]}"

summary=()
n_pass=0 n_fail=0 n_incomplete=0
stopped=0

for row in "${gate_table[@]}"; do
    tier="${row%%|*}"; name="${row##*|}"
    selected "$tier" "$name" || continue
    if [[ "$stopped" -eq 1 ]]; then
        summary+=("SKIPPED    tier$tier $name (fail-fast; --keep-going to run)")
        continue
    fi
    log="$log_dir/tier$tier-$name.log"
    printf '[PRE-PUSH] tier%s %s\n' "$tier" "$name"
    start="$(date +%s)"
    run_gate "$name" >"$log" 2>&1
    rc=$?
    dur=$(( $(date +%s) - start ))
    case "$rc" in
        0)
            summary+=("PASS       tier$tier $name (${dur}s)")
            elf_line="$(grep -m1 '^ELF ' "$log" 2>/dev/null || true)"
            [[ -n "$elf_line" ]] && summary+=("           $elf_line")
            result_line="$(grep '^test result:' "$log" 2>/dev/null | tail -n1 || true)"
            [[ -n "$result_line" ]] && summary+=("           $result_line")
            n_pass=$((n_pass + 1)) ;;
        2)
            summary+=("INCOMPLETE tier$tier $name (${dur}s, exit 2 -- see log)")
            n_incomplete=$((n_incomplete + 1))
            printf -- '--- tail of %s ---\n' "$log"; tail -n 15 "$log" ;;
        *)
            summary+=("FAIL       tier$tier $name (${dur}s, exit $rc)")
            n_fail=$((n_fail + 1))
            printf -- '--- tail of %s ---\n' "$log"; tail -n 15 "$log"
            [[ "$keep_going" -eq 0 ]] && stopped=1 ;;
    esac
done

printf '\n[PRE-PUSH] summary (%d passed, %d failed, %d incomplete)\n' \
    "$n_pass" "$n_fail" "$n_incomplete"
for line in "${summary[@]}"; do printf '  %s\n' "$line"; done
printf '[PRE-PUSH] logs: %s\n' "$log_dir"
for d in cargo-host cargo-baremetal cargo-r01a; do
    if [[ -d "$log_dir/$d" ]]; then
        printf '[PRE-PUSH] %s target size: %s\n' "$d" \
            "$(du -sh "$log_dir/$d" 2>/dev/null | cut -f1)"
    fi
done
printf '[PRE-PUSH] TESTED+BUILT evidence only -- nothing here boots a guest; ESP pin and boot stay manual.\n'

if [[ "$n_fail" -gt 0 ]]; then
    exit 1
elif [[ "$n_incomplete" -gt 0 ]]; then
    printf '[PRE-PUSH] INCOMPLETE is not PASS.\n'
    exit 2
fi
exit 0
