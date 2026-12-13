#!/usr/bin/env bash
# check-inv-sym-parity.sh — the INV-SYM provider-parity gate (R-LDD-7 step 2).
#
# The rule this gate enforces (ARCH-DECISION-3 / CRIT-DECAY (d)):
#
#     A native provider is authorised for `F` iff its `F-CONF` verdict
#     table is identical to the LDD provider's (timing rows excluded).
#
# `conformance/parity` is the checker that decides it; this script is the
# **entry point** that makes it a gate rather than a one-off: it re-runs the
# checker's own tests, then compares every pair listed in
# `conformance/parity/pairs.txt` (one line per function, `<function> <a> <b>`)
# and prints the same PASS/FAIL vocabulary the other gates use.
#
# Usage:
#   tools/check-inv-sym-parity.sh                  # every pair in the manifest
#   tools/check-inv-sym-parity.sh --list           # show the manifest, compare nothing
#   tools/check-inv-sym-parity.sh A.txt B.txt      # explicit pair(s), even count
#   tools/check-inv-sym-parity.sh --manifest P     # another manifest
#   tools/check-inv-sym-parity.sh --self-test      # prove the gate's own exits
#   tools/check-inv-sym-parity.sh --strict-reason  # reason text must match too
#   tools/check-inv-sym-parity.sh --exclude PREFIX # extra exempt row prefix
#
# Exit codes (identical to the checker's, so CI needs no translation):
#   0  every pair IDENTICAL and the checker's tests pass
#   1  a pair DIVERGENT (or the checker's tests fail, or --self-test found a
#      mutant/negative pair the checker did not discriminate)
#   2  unusable input — unreadable/malformed table, two different suites, a
#      manifest line that does not name an existing table, or a declared
#      negative-control table that is missing from the tree (labelled
#      MISSING-NEGATIVE-CONTROL; the discrimination legs may all have passed,
#      but a control that cannot run is not a control — see pairs-negative.txt)
#
# `--self-test` is the reason this is a gate and not a formality: for every
# manifest pair it builds two mutated copies of the first table — a flipped
# verdict with a consistent summary, and a rewritten suite banner — and
# requires the checker to return 1 and 2 respectively. A comparator that
# cannot be made to fail is not measuring anything.
#
# Run in CI by `.github/workflows/host.yml` (job `inv-sym-parity`). Host-native
# on Windows and Linux — the crate is std-only with no target-specific code.
set -uo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

# Toolchain pin: cargo runs from a neutral directory below (to escape the
# repo-root .cargo/config.toml), which also escapes rust-toolchain.toml
# discovery — on a fresh host with no rustup default configured, the rustup
# proxy then fails with "no default toolchain configured" before the gate
# measures anything. Export the repo's pinned channel explicitly so the
# checker builds with the same toolchain as every other gate. An explicit
# caller-provided RUSTUP_TOOLCHAIN wins; a non-rustup cargo ignores the var.
if [[ -z "${RUSTUP_TOOLCHAIN:-}" && -f "$project_root/rust-toolchain.toml" ]]; then
    pinned_channel="$(sed -n 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' \
        "$project_root/rust-toolchain.toml" | head -n 1)"
    if [[ -n "$pinned_channel" ]]; then
        export RUSTUP_TOOLCHAIN="$pinned_channel"
    fi
fi

# Cargo discovery: a fresh shell may not have the rustup bin dir on PATH
# even though the toolchain is installed (check-all run 2026-12-13 failed
# this gate with exit 127 "cargo: command not found" while every other
# gate passed). Fall back to the standard rustup location; if cargo is
# genuinely absent the gate still fails closed below.
if ! command -v cargo >/dev/null 2>&1 && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi

checker_manifest="$project_root/conformance/parity/Cargo.toml"
manifest="$project_root/conformance/parity/pairs.txt"
negative_manifest="$project_root/conformance/parity/pairs-negative.txt"
declare -a passthrough=()
declare -a explicit=()
declare -a functions=()
declare -a firsts=()
declare -a seconds=()
mode="compare"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --strict-reason) passthrough+=("--strict-reason"); shift ;;
        --exclude) passthrough+=("--exclude" "${2:?--exclude needs a prefix}"); shift 2 ;;
        --manifest) manifest="$2"; shift 2 ;;
        --self-test) mode="self-test"; shift ;;
        --list) mode="list"; shift ;;
        -h|--help) sed -n '2,42p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
        --) shift; while [[ $# -gt 0 ]]; do explicit+=("$1"); shift; done ;;
        -*) echo "check-inv-sym-parity: unknown flag $1" >&2; exit 2 ;;
        *) explicit+=("$1"); shift ;;
    esac
done

# ── Which pairs? explicit tables win; otherwise the manifest ──────────────
if [[ ${#explicit[@]} -gt 0 ]]; then
    if (( ${#explicit[@]} % 2 != 0 )); then
        echo "check-inv-sym-parity: tables must be given in pairs (got ${#explicit[@]})" >&2
        exit 2
    fi
    for ((i = 0; i < ${#explicit[@]}; i += 2)); do
        functions+=("explicit-$((i / 2 + 1))")
        firsts+=("${explicit[$i]}")
        seconds+=("${explicit[$((i + 1))]}")
    done
else
    [[ -f "$manifest" ]] || { echo "check-inv-sym-parity: no manifest at $manifest" >&2; exit 2; }
    while IFS= read -r line; do
        line="${line%%#*}"
        read -r fn a b extra <<<"$line"
        [[ -z "${fn:-}" ]] && continue
        if [[ -z "${b:-}" || -n "${extra:-}" ]]; then
            echo "check-inv-sym-parity: $manifest: expected '<function> <a> <b>', got: $line" >&2
            exit 2
        fi
        functions+=("$fn")
        firsts+=("$a")
        seconds+=("$b")
    done < "$manifest"
    if (( ${#functions[@]} == 0 )); then
        echo "check-inv-sym-parity: $manifest lists no pairs" >&2
        exit 2
    fi
fi

# Resolve tables to absolute paths now: cargo runs from a neutral working
# directory (see below), so relative paths must not depend on it.
for i in "${!functions[@]}"; do
    for column in firsts seconds; do
        path="${!column[$i]}"
        if [[ ! -f "$path" ]]; then
            echo "check-inv-sym-parity: [$column] no such table: $path" >&2
            exit 2
        fi
        abs_dir="$(cd "$(dirname "$path")" && pwd)"
        eval "$column[$i]=\"\$abs_dir/\$(basename \"\$path\")\""
    done
done

if [[ "$mode" == "list" ]]; then
    printf '%-10s %-52s %s\n' "FUNCTION" "PROVIDER-A TABLE" "PROVIDER-B TABLE"
    for i in "${!functions[@]}"; do
        a="${firsts[$i]#"$project_root"/}"
        b="${seconds[$i]#"$project_root"/}"
        printf '%-10s %-52s %s\n' "${functions[$i]}" "$a" "$b"
    done
    echo "functions=$(( ${#functions[@]} ))  manifest=${manifest#"$project_root"/}"
    exit 0
fi

# Neutral working directory: the repo-root `.cargo/config.toml` sets
# `[unstable] build-std`, and cargo discovers config from the *current*
# directory — running from the repo root would drag that into this host-native
# crate (the same E0152 workaround the workflows use).
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

run_checker() {
    (cd "$workdir" && cargo run --quiet --manifest-path "$checker_manifest" -- "$@")
}

echo "== INV-SYM parity gate"
echo "   checker:  $checker_manifest"
echo "   manifest: ${manifest#"$project_root"/}"
echo "   functions: ${functions[*]}"
echo

if [[ "$mode" == "compare" ]]; then
    echo "== checker tests"
    (cd "$workdir" && cargo test --quiet --manifest-path "$checker_manifest") 2>&1 | tail -n 20
    test_status=${PIPESTATUS[0]}
    if [[ $test_status -ne 0 ]]; then
        echo "FAIL: the parity checker's own tests are red (exit $test_status)" >&2
        exit 1
    fi
    echo
fi

# ── self-test: mutate the first table of each pair and require the failure ─
if [[ "$mode" == "self-test" ]]; then
    command -v python3 >/dev/null || { echo "check-inv-sym-parity: --self-test needs python3" >&2; exit 2; }
    echo "== gate self-test (mutated inputs must be caught, not averaged in)"
    failures=0
    for i in "${!functions[@]}"; do
        fn="${functions[$i]}"
        src="${firsts[$i]}"
        other="${seconds[$i]}"
        python3 - "$src" "$workdir" "$fn" <<'PY'
import re, sys
src, workdir, fn = sys.argv[1], sys.argv[2], sys.argv[3]
lines = open(src, encoding='utf-8').read().split('\n')

# (1) divergence: flip the first PASS verdict, keep the summary honest.
div = list(lines)
done = False
for k, line in enumerate(div):
    if not done and line.endswith('\tPASS'):
        div[k] = line[: -len('PASS')] + 'FAIL:gate-self-test'
        done = True
    elif done and line.startswith('summary'):
        m = re.search(r'pass=(\d+) fail=(\d+) skip=(\d+)', line)
        if m:
            p, f, s = (int(g) for g in m.groups())
            div[k] = f'summary\tpass={p-1} fail={f+1} skip={s}'
        break
assert done, 'no PASS row to flip'
open(f'{workdir}/{fn}-divergent.txt', 'w', encoding='utf-8').write('\n'.join(div))

# (2) refusal: a table from a different suite cannot be compared at all.
ref = list(lines)
for k, line in enumerate(ref):
    m = re.match(r'^([A-Z0-9][A-Z0-9-]*) v(\d+)$', line)
    if m:
        ref[k] = f'OTHER-CONF v{m.group(2)}'
        break
else:
    raise SystemExit('no banner to rewrite')
open(f'{workdir}/{fn}-refused.txt', 'w', encoding='utf-8').write('\n'.join(ref))
PY
        [[ $? -eq 0 ]] || { echo "   $fn: could not build the mutants" >&2; failures=$((failures + 1)); continue; }

        out="$(run_checker "$other" "$workdir/$fn-divergent.txt" "${passthrough[@]+"${passthrough[@]}"}" 2>&1)"
        status=$?
        if [[ $status -eq 1 ]]; then
            echo "   $fn: divergent input -> exit 1 PASS ($(printf '%s' "$out" | head -n 1))"
        else
            echo "   $fn: divergent input -> exit $status, expected 1 FAIL" >&2
            printf '%s\n' "$out" | sed 's/^/      /' >&2
            failures=$((failures + 1))
        fi

        out="$(run_checker "$other" "$workdir/$fn-refused.txt" "${passthrough[@]+"${passthrough[@]}"}" 2>&1)"
        status=$?
        if [[ $status -eq 2 ]]; then
            echo "   $fn: different suite -> exit 2 PASS"
        else
            echo "   $fn: different suite -> exit $status, expected 2 FAIL" >&2
            printf '%s\n' "$out" | sed 's/^/      /' >&2
            failures=$((failures + 1))
        fi
    done
    # Declared negative-control pairs: real tables that must diverge.
    missing_negative=0
    if [[ -f "$negative_manifest" ]]; then
        while IFS= read -r line; do
            line="${line%%#*}"
            read -r fn a b extra <<<"$line"
            [[ -z "${fn:-}" ]] && continue
            if [[ -z "${b:-}" || -n "${extra:-}" ]]; then
                echo "check-inv-sym-parity: $negative_manifest: expected '<function> <a> <b>', got: $line" >&2
                failures=$((failures + 1)); continue
            fi
            # negative-manifest paths are repo-root relative too
            [[ "$a" = /* ]] || a="$project_root/$a"
            [[ "$b" = /* ]] || b="$project_root/$b"
            for path in "$a" "$b"; do
                if [[ ! -f "$path" ]]; then
                    echo "   $fn: MISSING-NEGATIVE-CONTROL table: ${path#"$project_root"/}" >&2
                    missing_negative=$((missing_negative + 1))
                fi
            done
            [[ -f "$a" && -f "$b" ]] || continue
            out="$(run_checker "$a" "$b" "${passthrough[@]+"${passthrough[@]}"}" 2>&1)"
            status=$?
            if [[ $status -eq 1 ]] && printf '%s' "$out" | grep -q 'findings=[1-9]'; then
                echo "   $fn: declared negative pair -> exit 1 PASS ($(printf '%s' "$out" | head -n 1))"
            else
                echo "   $fn: declared negative pair -> exit $status, expected 1 with findings FAIL" >&2
                printf '%s
' "$out" | sed 's/^/      /' >&2
                failures=$((failures + 1))
            fi
        done < "$negative_manifest"
    fi

    echo
    if (( failures > 0 )); then
        echo "FAIL: gate self-test — $failures check(s) did not catch what they must" >&2
        (( missing_negative > 0 )) && \
            echo "FAIL: gate self-test — additionally $missing_negative declared negative-control table(s) missing (MISSING-NEGATIVE-CONTROL)" >&2
        exit 1
    fi
    if (( missing_negative > 0 )); then
        # Distinct from a discrimination failure: every mutant leg above was
        # caught, but a declared control could not run at all because its
        # tables are absent from the tree. That is unusable input (exit 2),
        # not evidence the checker is blind — and not a pass either. What the
        # owning lane must land is documented in pairs-negative.txt.
        echo "FAIL: gate self-test — MISSING-NEGATIVE-CONTROL: $missing_negative declared table(s) absent from the tree; discrimination legs passed but the declared control did not run (see conformance/parity/pairs-negative.txt)" >&2
        exit 2
    fi
    echo "PASS: gate self-test — every listed function is discriminated (1 divergent, 2 refused, negative pairs divergent)"
    exit 0
fi

# ── the comparisons ───────────────────────────────────────────────────────
echo "== comparisons"
failures=0
refusals=0
for i in "${!functions[@]}"; do
    fn="${functions[$i]}"
    first="${firsts[$i]}"
    second="${seconds[$i]}"
    echo "-- [$((i + 1))/${#functions[@]}] function=$fn"
    echo "   a: ${first#"$project_root"/}"
    echo "   b: ${second#"$project_root"/}"
    out="$(run_checker "$first" "$second" "${passthrough[@]+"${passthrough[@]}"}" 2>&1)"
    status=$?
    printf '%s\n' "$out" | sed 's/^/   /'
    case $status in
        0) echo "   PASS: verdict-identical" ;;
        1) echo "   FAIL: DIVERGENT — a provider swap is not authorised" >&2; failures=$((failures + 1)) ;;
        *) echo "   FAIL: REFUSED (exit $status) — a table that cannot be compared is not parity" >&2
           refusals=$((refusals + 1)) ;;
    esac
    echo
done

if (( failures > 0 || refusals > 0 )); then
    echo "FAIL: INV-SYM parity — $failures divergent, $refusals refused, of ${#functions[@]} function(s)" >&2
    (( refusals > 0 )) && exit 2
    exit 1
fi

echo "PASS: INV-SYM parity identical across ${#functions[@]} function(s) (${functions[*]}; timing rows exempt-and-counted)"
exit 0
