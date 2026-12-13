#!/usr/bin/env bash
# check-manifest-features.sh -- compile every manifest member with the
# feature set `tools/manifest.py` declares, and fail loudly if any member
# does not compile in that configuration.
#
# WHY THIS EXISTS
# The boot image is not built by `cargo check -p <crate>`. It is built by
# `tools/run-userland-tcg.sh`, which reads `manifest/userland.toml` and
# calls, per member:
#
#     cargo build -p <package> --target x86_64-unknown-none --release [--features <member features>]
#
# plus the kernel, `init` and the UEFI bootloader with their own feature
# sets. Nothing in this repo compiles all of them unless someone starts an
# image build -- the slowest step in the loop -- so a member can sit broken
# through several "green" host suites. That is what happened on this lane:
# a warning prune dropped `D3_OP_ACK` from `vfs_server`'s import, the host
# suites stayed green (they build the `*-core` libraries, not the
# binaries), and the break surfaced only as `error[E0425]` inside a
# 20-minute image build. A plain `cargo check -p vfs_server` reproduces it
# in two seconds; what was missing was a routine that runs it for every
# member, in the manifest's own configuration, without being asked.
#
# This target runs that configuration with `cargo check` (no linking: the
# link flags live in the runner, and linking is the image build's job), so
# a broken member is caught in minutes, by name, with the exact command
# and the compiler's own words.
#
# It does NOT replace the image build; it front-runs it.
#
# USAGE
#   tools/check-manifest-features.sh [--offline] [--skip-optional]
#                                    [--kernel-features F] [--init-features F]
#                                    [-- <extra cargo args>]
#
# EXIT
#   0  every declared member compiled in its declared configuration
#   1  at least one member failed; each failure is named with its command
set -u

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

cargo_bin="${CARGO:-cargo}"
target="x86_64-unknown-none"
uefi_target="x86_64-unknown-uefi"
# The runner's defaults (tools/run-userland-tcg.sh:62-63).
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
offline=0
skip_optional=0
extra=()

die() { printf '[ERROR] %s\n' "$*" >&2; exit 2; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --offline) offline=1; shift ;;
        --skip-optional) skip_optional=1; shift ;;
        --kernel-features) kernel_features="${2:?}"; shift 2 ;;
        --init-features) init_features="${2:?}"; shift 2 ;;
        -h|--help) sed -n '2,40p' "$0"; exit 0 ;;
        --) shift; extra+=("$@"); break ;;
        *) die "unknown argument: $1" ;;
    esac
done

# The runner appends the UART claim mirror when a profile omits it
# (tools/run-userland-tcg.sh:180-182); mirror that rule so the check and
# the image agree.
case ",$kernel_features," in
    *,uart-claim-mirror,*) ;;
    *) kernel_features="$kernel_features,uart-claim-mirror" ;;
esac

log_dir="target/manifest-features"
mkdir -p "$log_dir"
summary=()
failures=()
checked=0

run_check() {  # <label> <log> <cargo args...>
    local label="$1" log="$2"
    shift 2
    local args=("$@")
    [[ "$offline" -eq 1 ]] && args+=(--offline)
    args+=("${extra[@]+"${extra[@]}"}")
    printf '[CHK] %-22s %s\n' "$label" "${args[*]}"
    if "$cargo_bin" "${args[@]}" >"$log" 2>&1; then
        summary+=("ok   $label")
        return 0
    fi
    summary+=("FAIL $label")
    failures+=("$label|$log|${args[*]}")
    return 1
}

# ---- The three non-member images ------------------------------------
run_check "kernel" "$log_dir/kernel.log" check --release -p veridian-kernel \
    --target "$target" --features "$kernel_features"
run_check "init" "$log_dir/init.log" check --release -p init \
    --target "$target" --features "$init_features"
run_check "bootloader" "$log_dir/bootloader.log" check --release \
    -p veridian-bootloader --target "$uefi_target"

# ---- Every declared member ------------------------------------------
rows=()
while IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional; do
    [[ -n "$m_name" ]] && rows+=("$m_name|$m_kind|$m_elf|$m_package|$m_run|$m_features|$m_optional")
done < <(python3 tools/manifest.py members)
[[ "${#rows[@]}" -gt 0 ]] || die "manifest declared no members"

for row in "${rows[@]}"; do
    IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional <<<"$row"
    [[ "$m_kind" == "init" ]] && continue     # checked above, ESP-staged
    if [[ "$m_optional" == "yes" && "$skip_optional" -eq 1 ]]; then
        summary+=("skip $m_name")
        continue
    fi
    feat_args=()
    [[ -n "$m_features" ]] && feat_args+=(--features "$m_features")
    # The runner forwards r01c2-runtime to bootcheck when it arrived as an
    # init feature (tools/run-userland-tcg.sh:299-301).
    if [[ "$m_package" == "bootcheck" && ",$init_features," == *",r01c2-runtime,"* ]]; then
        feat_args+=(--features r01c2-runtime)
    fi
    checked=$((checked + 1))
    run_check "$m_name" "$log_dir/$m_name.log" check --release -p "$m_package" \
        --target "$target" "${feat_args[@]+"${feat_args[@]}"}"
done

# ---- Verdict ---------------------------------------------------------
printf '\n================ manifest feature check ================\n'
for line in "${summary[@]}"; do printf '  %s\n' "$line"; done
printf '  members checked: %d\n' "$checked"

if [[ "${#failures[@]}" -eq 0 ]]; then
    printf 'RESULT: PASS -- every declared member compiles in its declared configuration\n'
    exit 0
fi

printf '\nRESULT: FAIL -- %d configuration(s) do not compile\n' "${#failures[@]}"
for entry in "${failures[@]}"; do
    IFS='|' read -r label log cmd <<<"$entry"
    printf '\n---- %s ----\n  cargo %s\n  log: %s\n' "$label" "$cmd" "$log"
    # The compiler's own words, not a paraphrase.
    grep -E "^(error|warning: unused)" "$log" | head -5 | sed 's/^/  /'
    if [[ -z "$(grep -E '^error' "$log")" ]]; then
        tail -5 "$log" | sed 's/^/  /'
    fi
done
printf '\nThis is the configuration the TCG image build uses. Fix the\nmember above before building an image: a boot build fails here first.\n'
exit 1
