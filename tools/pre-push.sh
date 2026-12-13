#!/usr/bin/env bash
# pre-push.sh -- one entry point for the pre-push gate tiers (Lane 9,
# wave48 prep). Plan: docs/validation/2026-12-13-lane9-wave48-pre-push-gate-plan.md
#
# Implemented so far (cheapest first):
#   tier 0  check-all     tools/check-all.sh (9 lightweight gates)
#   tier 1  shared        cargo test --manifest-path shared/Cargo.toml
#           vfs-proto     cargo test --manifest-path
#                         crates/veridian-vfs-core/Cargo.toml --lib
# Tiers 2 (bare-metal builds) and 3 (r01a full) are NOT implemented yet.
# A default run therefore reports INCOMPLETE (exit 2) even when tiers
# 0-1 pass: it must never read as a full pre-push pass. --quick is the
# intended tiers 0-1 scope and can exit 0, labelled QUICK.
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
#   tools/pre-push.sh [--quick] [--only TIER|GATE]... [--keep-going]
#                     [--list] [--gate-dir DIR] [--log-dir DIR]
#
#   --quick         tiers 0-1 only (the implemented scope), labelled
#   --only X        run only tier0|tier1|check-all|shared|vfs-proto
#                   (repeatable; validated before anything runs)
#   --keep-going    run every selected gate even after a FAIL
#                   (default: fail-fast between tiers/gates)
#   --list          print tiers/gates and exit 0
#   --gate-dir DIR  directory holding stub gate scripts named
#                   check-all.sh / tier1-shared.sh / tier1-vfs-proto.sh
#                   (fixture tests only; default: real gates)
#   --log-dir DIR   log/summary dir (default target/gate-pre-push)
#
# EXIT (same aggregate semantics as check-all.sh)
#   0  every selected gate PASS (only reachable with --quick/--only
#      until tiers 2-3 land)
#   1  at least one gate FAIL (FAIL outranks INCOMPLETE)
#   2  no FAIL but at least one INCOMPLETE (exit-2 gate, missing
#      cargo/toolchain, tiers 2-3 not implemented in a default run),
#      or usage error. INCOMPLETE is never folded into PASS.
#
# Passing is TESTED evidence only -- nothing here boots a guest, and
# ESP pin + guest boot stay manual (plan section 6).
set -u

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
gate_dir=""
log_dir="$project_root/target/gate-pre-push"
quick=0
keep_going=0
only=()

die() { printf '[ERROR] %s\n' "$*" >&2; exit 2; }

# Gate table: tier|name
gate_table=(
    "0|check-all"
    "1|shared"
    "1|vfs-proto"
)

while [[ $# -gt 0 ]]; do
    case "$1" in
        --quick) quick=1; shift ;;
        --keep-going) keep_going=1; shift ;;
        --only) [[ $# -ge 2 ]] || die "--only needs a tier or gate name"; only+=("$2"); shift 2 ;;
        --gate-dir) [[ $# -ge 2 ]] || die "--gate-dir needs a directory"; gate_dir="$2"; shift 2 ;;
        --log-dir) [[ $# -ge 2 ]] || die "--log-dir needs a directory"; log_dir="$2"; shift 2 ;;
        --list)
            printf 'tier0 check-all\ntier1 shared\ntier1 vfs-proto\n'
            printf 'tier2 bare-metal builds (not implemented)\n'
            printf 'tier3 r01a full (not implemented)\n'
            exit 0 ;;
        -h|--help) sed -n '2,52p' "$0"; exit 0 ;;
        *) die "unknown argument: $1 (see --help)" ;;
    esac
done

known() {
    case "$1" in
        tier0|tier1|check-all|shared|vfs-proto) return 0 ;;
        *) return 1 ;;
    esac
}
for name in "${only[@]+"${only[@]}"}"; do
    known "$name" || die "unknown tier/gate: $name (see --list)"
done

selected() { # tier name
    [[ "${#only[@]}" -eq 0 ]] && return 0
    local want
    for want in "${only[@]}"; do
        [[ "$want" == "$2" || "$want" == "tier$1" ]] && return 0
    done
    return 1
}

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
            shared)    stub="$gate_dir/tier1-shared.sh" ;;
            vfs-proto) stub="$gate_dir/tier1-vfs-proto.sh" ;;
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
            local scratch extra=() rc
            scratch="$(mktemp -d)" || return 2
            if [[ "$name" == "shared" ]]; then
                cp -r "$project_root/shared/src" "$scratch/src"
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
                cp -r "$project_root/crates/veridian-vfs-core/src" "$scratch/src"
                cp -r "$project_root/crates/veridian-vfs-core/examples" \
                      "$scratch/examples"
                cp "$project_root/crates/veridian-vfs-core/Cargo.toml" \
                   "$scratch/Cargo.toml"
                printf '\n[workspace]\n' >> "$scratch/Cargo.toml"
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

# Default run (no --quick/--only) cannot be a full pass until tiers
# 2-3 land; record that as INCOMPLETE rather than silently omitting.
if [[ "$quick" -eq 0 && "${#only[@]}" -eq 0 ]]; then
    summary+=("INCOMPLETE tier2 bare-metal builds (not implemented)")
    summary+=("INCOMPLETE tier3 r01a full (not implemented)")
    n_incomplete=$((n_incomplete + 2))
fi

printf '\n[PRE-PUSH] summary (%d passed, %d failed, %d incomplete)\n' \
    "$n_pass" "$n_fail" "$n_incomplete"
for line in "${summary[@]}"; do printf '  %s\n' "$line"; done
printf '[PRE-PUSH] logs: %s\n' "$log_dir"
if [[ -d "$log_dir/cargo-host" ]]; then
    printf '[PRE-PUSH] cargo-host target size: %s\n' \
        "$(du -sh "$log_dir/cargo-host" 2>/dev/null | cut -f1)"
fi
printf '[PRE-PUSH] TESTED evidence only -- nothing here boots a guest; ESP pin and boot stay manual.\n'

if [[ "$n_fail" -gt 0 ]]; then
    exit 1
elif [[ "$n_incomplete" -gt 0 ]]; then
    printf '[PRE-PUSH] INCOMPLETE is not PASS.\n'
    exit 2
fi
exit 0
