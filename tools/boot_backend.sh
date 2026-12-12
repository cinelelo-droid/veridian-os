# boot_backend.sh -- shared boot-backend provenance detection (sourced).
#
# Replaces the historical hardcoded `backend=WSL2-KVM` sidecar label
# (tools/run-r02bi3ar2-kvm.sh, tools/phase2_boot_run.sh) with a label
# derived from probes of the host actually running the boot:
#
#   detect_boot_backend [qemu-bin] -> <ENV>-<ACCEL> | UNKNOWN
#     ENV   = WSL2 when the kernel release names microsoft-standard-WSL2
#             (or otherwise carries WSL2), else LINUX.
#     ACCEL = KVM when /dev/kvm is readable+writable and /proc/cpuinfo
#             shows svm or vmx; else TCG (qemu present but hardware
#             accel unusable, e.g. /dev/kvm needs elevation).
#   UNKNOWN (fail-closed) when qemu is not found or the kernel release
#   cannot be determined -- never guess a backend.
#   detect_boot_accel [qemu-bin] -> kvm | tcg | UNKNOWN (same probes).
#   boot_qemu_cpu_model [qemu-bin] -> host,migratable=off | qemu64 | UNKNOWN
#     (kvm/tcg/UNKNOWN from detect_boot_accel; TCG never uses host CPU).
#
# Probe-path overrides (fixture tests; production defaults shown):
#   BOOT_BACKEND_QEMU_BIN=qemu-system-x86_64
#   BOOT_BACKEND_KVM_DEV=/dev/kvm
#   BOOT_BACKEND_CPUINFO=/proc/cpuinfo
#   BOOT_BACKEND_KERNEL_RELEASE=$(uname -r)   (set-but-empty => UNKNOWN)
# An explicit [qemu-bin] argument wins over BOOT_BACKEND_QEMU_BIN.

_boot_backend_qemu_present() {
    local qemu_bin="${1:-${BOOT_BACKEND_QEMU_BIN:-qemu-system-x86_64}}"
    [[ -n "$qemu_bin" ]] || return 1
    if [[ "$qemu_bin" == */* ]]; then
        [[ -x "$qemu_bin" ]]
    else
        command -v "$qemu_bin" >/dev/null 2>&1
    fi
}

_boot_backend_accel() {
    local qemu_bin="${1:-}"
    _boot_backend_qemu_present "$qemu_bin" || { echo "UNKNOWN"; return 0; }
    local kvm_dev="${BOOT_BACKEND_KVM_DEV:-/dev/kvm}"
    local cpuinfo="${BOOT_BACKEND_CPUINFO:-/proc/cpuinfo}"
    if [[ -r "$kvm_dev" && -w "$kvm_dev" ]] && grep -qEw 'svm|vmx' "$cpuinfo" 2>/dev/null; then
        echo "kvm"
    else
        echo "tcg"
    fi
}

detect_boot_accel() {
    _boot_backend_accel "${1:-}"
}

boot_qemu_cpu_model() {
    local accel
    accel="$(_boot_backend_accel "${1:-}")"
    case "$accel" in
        kvm) echo "host,migratable=off" ;;
        tcg) echo "qemu64" ;;
        *) echo "UNKNOWN" ;;
    esac
}

detect_boot_backend() {
    local qemu_bin="${1:-}"
    _boot_backend_qemu_present "$qemu_bin" || { echo "UNKNOWN"; return 0; }
    local kernel_release="${BOOT_BACKEND_KERNEL_RELEASE-$(uname -r 2>/dev/null)}"
    [[ -n "$kernel_release" ]] || { echo "UNKNOWN"; return 0; }
    local env_label="LINUX"
    case "$kernel_release" in
        *WSL2*|*microsoft-standard*) env_label="WSL2" ;;
    esac
    local accel
    accel="$(_boot_backend_accel "$qemu_bin")"
    case "$accel" in
        kvm) echo "${env_label}-KVM" ;;
        tcg) echo "${env_label}-TCG" ;;
        *) echo "UNKNOWN" ;;
    esac
}
