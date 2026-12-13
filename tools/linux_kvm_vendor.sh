# linux_kvm_vendor.sh -- host-vendor branch for run-qemu-linux-kvm.sh (sourced).
#
# Implements docs/validation/2026-12-13-lane4-wave48-intel-vmx-runner-design.md:
# the branch key is the host vendor_id from cpuinfo (mirroring the kernel's
# CPUID vendor dispatch), never flag presence and never a CLI flag. Unknown
# vendor or vendor/flag mismatch fails closed in preflight. The AMD branch
# reproduces the historical checks, QEMU argv, gate greps and log lines
# exactly; the Intel branch is additive.
#
# Pure functions (fixture-tested by tools/test_run_qemu_linux_kvm_vendor.sh):
#   linux_kvm_vendor_id <cpuinfo>          -> GenuineIntel|AuthenticAMD|<raw>
#   linux_kvm_detect_vendor <cpuinfo>      -> intel|amd (dies on unknown)
#   linux_kvm_required_flags <vendor>      -> space-separated flag list
#   linux_kvm_check_flags <vendor> <cpuinfo>  (dies naming the missing flag)
#   linux_kvm_cpu_model <vendor> <accel>   -> QEMU -cpu model string
#   linux_kvm_probe_gate <vendor> <probe_log> (dies naming the capability)
#   linux_kvm_log_host_state <vendor> <cpuinfo> <modules> <sys_module>
#       modules/nested/flags-echo logging; Intel nested=0/N or a missing
#       nested parameter file dies (fail closed). AMD nested stays
#       log-only, exactly as before (recorded asymmetry, design SS3.2).

if ! declare -F die >/dev/null 2>&1; then
    die() {
        printf '[ERROR] %s\n' "$*" >&2
        exit 1
    }
fi
if ! declare -F log >/dev/null 2>&1; then
    log() {
        printf '%s\n' "$*"
    }
fi

linux_kvm_vendor_id() {
    local cpuinfo="$1"
    grep -m1 '^vendor_id' "$cpuinfo" 2>/dev/null | awk '{print $3}'
}

linux_kvm_detect_vendor() {
    local cpuinfo="$1"
    local vendor_id
    vendor_id="$(linux_kvm_vendor_id "$cpuinfo")"
    case "$vendor_id" in
        GenuineIntel) printf 'intel\n' ;;
        AuthenticAMD) printf 'amd\n' ;;
        *) die "Unsupported host CPU vendor: '${vendor_id:-<none>}' (expected GenuineIntel or AuthenticAMD)" ;;
    esac
}

linux_kvm_required_flags() {
    case "$1" in
        amd) printf 'svm npt nrip_save\n' ;;
        intel) printf 'vmx ept vpid unrestricted_guest\n' ;;
        *) die "unknown host vendor branch: $1" ;;
    esac
}

linux_kvm_check_flags() {
    local vendor="$1"
    local cpuinfo="$2"
    local cpu_flags flag
    cpu_flags="$(grep -m1 '^flags' "$cpuinfo" || true)"
    for flag in $(linux_kvm_required_flags "$vendor"); do
        grep -qw "$flag" <<<"$cpu_flags" || die "Missing host CPU flag: $flag"
    done
}

linux_kvm_cpu_model() {
    local vendor="$1"
    local accel="$2"
    if [[ "$accel" == "tcg" ]]; then
        printf 'max\n'
        return
    fi
    case "$vendor" in
        amd) printf 'host,+nx,+xsave,+svm,+npt,+nrip-save\n' ;;
        intel) printf 'host,+nx,+xsave,+vmx\n' ;;
        *) die "unknown host vendor branch: $vendor" ;;
    esac
}

linux_kvm_probe_gate() {
    local vendor="$1"
    local probe_log="$2"
    case "$vendor" in
        amd)
            # Anchored at line start (wave47 Lane 9 evidence rule);
            # messages unchanged from historical gate.
            grep -q '^\[SVM\] CPUID 0x8000000A decoded: .*np=true' "$probe_log" \
                || die "probe did not confirm np=true"
            grep -q '^\[SVM\] CPUID 0x8000000A decoded: .*nrips=true' "$probe_log" \
                || die "probe did not confirm nrips=true; LinuxGuestSmoke not attempted"
            ;;
        intel)
            # Anchored at line start: substring matches on serial
            # evidence are forgeable (wave47 Lane 9 anchoring rule).
            grep -q '^\[HYP\] CPU vendor=GenuineIntel$' "$probe_log" \
                || die "probe did not confirm CPU vendor=GenuineIntel; LinuxGuestSmoke not attempted"
            grep -q '^\[HYP\] selected backend=VMX$' "$probe_log" \
                || die "probe did not confirm selected backend=VMX; LinuxGuestSmoke not attempted"
            grep -q '^\[HYP\] CPUID VMX: supported, .*ept=true' "$probe_log" \
                || die "probe did not confirm ept=true; LinuxGuestSmoke not attempted"
            grep -q '^\[HYP\] CPUID VMX: supported, .*unrestricted_guest=true' "$probe_log" \
                || die "probe did not confirm unrestricted_guest=true; LinuxGuestSmoke not attempted"
            ;;
        *)
            die "unknown host vendor branch: $vendor"
            ;;
    esac
}

linux_kvm_log_host_state() {
    local vendor="$1"
    local cpuinfo="$2"
    local modules="$3"
    local sys_module="$4"
    case "$vendor" in
        amd)
            # Historical logging, unchanged (nested log-only).
            if [[ -r "$modules" ]]; then
                log "[KVM] modules:"
                grep -E '^kvm|^kvm_amd' "$modules" || true
            fi
            if [[ -r "$sys_module/kvm_amd/parameters/nested" ]]; then
                log "[KVM] kvm_amd nested=$(cat "$sys_module/kvm_amd/parameters/nested")"
            fi
            log "[KVM] cpu flags:"
            grep -oE 'svm|npt|nrip_save' "$cpuinfo" | sort -u
            ;;
        intel)
            if [[ -r "$modules" ]]; then
                log "[KVM] modules:"
                grep -E '^kvm|^kvm_intel' "$modules" || true
            fi
            local nested_path="$sys_module/kvm_intel/parameters/nested"
            [[ -r "$nested_path" ]] \
                || die "kvm_intel nested parameter not readable: $nested_path (nested VMX state unknown; failing closed)"
            local nested_value
            nested_value="$(cat "$nested_path")"
            log "[KVM] kvm_intel nested=$nested_value"
            case "$nested_value" in
                1|Y) ;;
                *) die "kvm_intel nested=$nested_value: nested VMX is disabled; QEMU -cpu host,+vmx cannot expose VMX to the guest" ;;
            esac
            log "[KVM] cpu flags:"
            grep -oE 'vmx|ept|vpid|unrestricted_guest' "$cpuinfo" | sort -u
            ;;
        *)
            die "unknown host vendor branch: $vendor"
            ;;
    esac
}
