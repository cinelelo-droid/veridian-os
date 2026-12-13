#!/usr/bin/env bash
# test_run_qemu_linux_kvm_vendor.sh -- fixture for the Intel VMX / AMD SVM
# vendor branch of tools/run-qemu-linux-kvm.sh (design:
# docs/validation/2026-12-13-lane4-wave48-intel-vmx-runner-design.md SS6).
#
# Stub cpuinfo/modules/nested/probe-log files only: no real QEMU, no KVM,
# no boot evidence claimed. Case 22 is pinned at the sourced-library
# function level (cpu model + accel composition): stubbing the runner's
# full build pipeline (cargo builds, ESP staging, OVMF) to reach QEMU argv
# would fake more than it proves, and /dev/kvm preflight cannot pass on a
# host without KVM. Recorded limitation, per design SS6 case 22.
set -uo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=tools/linux_kvm_vendor.sh
source "$project_root/tools/linux_kvm_vendor.sh"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

passed=0
failed=0
ok() { passed=$((passed + 1)); printf 'ok %s - %s\n' "$1" "$2"; }
bad() { failed=$((failed + 1)); printf 'FAIL %s - %s\n' "$1" "$2"; }

# run_case <num> <desc> <expected_rc> <expected_substring> <cmd...>
run_case() {
    local num="$1" desc="$2" want_rc="$3" want_sub="$4"
    shift 4
    local out rc
    out="$("$@" 2>&1)"
    rc=$?
    if [[ "$rc" -eq "$want_rc" && "$out" == *"$want_sub"* ]]; then
        ok "$num" "$desc"
    else
        bad "$num" "$desc (rc=$rc want=$want_rc, out: $out)"
    fi
}

mk_cpuinfo() { # <file> <vendor_id|-> <flags>
    {
        [[ "$2" == "-" ]] || printf 'vendor_id\t: %s\n' "$2"
        printf 'flags\t\t: fpu vme de pse tsc msr pae mce cx8 apic %s hypervisor\n' "$3"
    } > "$1"
}

intel_cpu="$tmp/cpuinfo-intel"; mk_cpuinfo "$intel_cpu" GenuineIntel "vmx ept vpid unrestricted_guest"
amd_cpu="$tmp/cpuinfo-amd";     mk_cpuinfo "$amd_cpu" AuthenticAMD "svm npt nrip_save"
unknown_cpu="$tmp/cpuinfo-unknown"; mk_cpuinfo "$unknown_cpu" CentaurHauls "vmx svm"
novendor_cpu="$tmp/cpuinfo-novendor"; mk_cpuinfo "$novendor_cpu" - "vmx"
intel_svm_cpu="$tmp/cpuinfo-intel-svm"; mk_cpuinfo "$intel_svm_cpu" GenuineIntel "svm npt nrip_save"
amd_vmx_cpu="$tmp/cpuinfo-amd-vmx"; mk_cpuinfo "$amd_vmx_cpu" AuthenticAMD "vmx ept vpid unrestricted_guest"

# Vendor detection (1-6)
run_case 1 "GenuineIntel + vmx flags -> intel" 0 "intel" linux_kvm_detect_vendor "$intel_cpu"
run_case 2 "AuthenticAMD + svm flags -> amd" 0 "amd" linux_kvm_detect_vendor "$amd_cpu"
run_case 3 "unknown vendor dies named" 1 "Unsupported host CPU vendor: 'CentaurHauls'" linux_kvm_detect_vendor "$unknown_cpu"
run_case 4 "missing vendor_id dies <none>" 1 "Unsupported host CPU vendor: '<none>'" linux_kvm_detect_vendor "$novendor_cpu"
run_case 5 "Intel vendor, svm only -> Missing vmx (no cross-branch)" 1 "Missing host CPU flag: vmx" linux_kvm_check_flags intel "$intel_svm_cpu"
run_case 6 "AMD vendor, vmx only -> Missing svm (no cross-branch)" 1 "Missing host CPU flag: svm" linux_kvm_check_flags amd "$amd_vmx_cpu"

# Preflight host state (7-11)
mkdir -p "$tmp/sys-intel/kvm_intel/parameters" "$tmp/sys-amd/kvm_amd/parameters"
printf 'kvm_intel 1 0 - Live 0x0\nkvm 1 0 - Live 0x0\n' > "$tmp/modules-intel"
printf 'kvm_amd 1 0 - Live 0x0\nkvm 1 0 - Live 0x0\n' > "$tmp/modules-amd"

echo 1 > "$tmp/sys-intel/kvm_intel/parameters/nested"
run_case 7 "Intel nested=1 passes, logged" 0 "[KVM] kvm_intel nested=1" \
    linux_kvm_log_host_state intel "$intel_cpu" "$tmp/modules-intel" "$tmp/sys-intel"
echo 0 > "$tmp/sys-intel/kvm_intel/parameters/nested"
run_case 8 "Intel nested=0 dies before QEMU" 1 "nested VMX is disabled" \
    linux_kvm_log_host_state intel "$intel_cpu" "$tmp/modules-intel" "$tmp/sys-intel"
echo N > "$tmp/sys-intel/kvm_intel/parameters/nested"
out="$(linux_kvm_log_host_state intel "$intel_cpu" "$tmp/modules-intel" "$tmp/sys-intel" 2>&1)"; rc=$?
[[ "$rc" -ne 0 && "$out" == *"nested=N"* ]] && ok 8b "Intel nested=N dies" || bad 8b "Intel nested=N dies (rc=$rc out: $out)"
mkdir -p "$tmp/sys-empty"
run_case 9 "Intel nested file absent dies fail-closed named path" 1 "kvm_intel nested parameter not readable: $tmp/sys-empty/kvm_intel/parameters/nested" \
    linux_kvm_log_host_state intel "$intel_cpu" "$tmp/modules-intel" "$tmp/sys-empty"
# AMD regression: historical lines, nested log-only (0 does not die).
echo 0 > "$tmp/sys-amd/kvm_amd/parameters/nested"
out="$(linux_kvm_log_host_state amd "$amd_cpu" "$tmp/modules-amd" "$tmp/sys-amd" 2>&1)"; rc=$?
if [[ "$rc" -eq 0 && "$out" == *"[KVM] modules:"* && "$out" == *"kvm_amd"* \
   && "$out" == *"[KVM] kvm_amd nested=0"* && "$out" == *"[KVM] cpu flags:"* \
   && "$out" == *$'npt\nnrip_save\nsvm'* ]]; then
    ok 10 "AMD host-state byte-identical shape, nested log-only"
else
    bad 10 "AMD host-state regression (rc=$rc out: $out)"
fi
# Override log lines live in the runner; pin their presence/absence shape.
if grep -q 'fixture override: cpuinfo=' "$project_root/tools/run-qemu-linux-kvm.sh" \
   && grep -q 'VERIDIAN_LINUX_KVM_CPUINFO' "$project_root/tools/run-qemu-linux-kvm.sh" \
   && grep -q 'VERIDIAN_LINUX_KVM_MODULES' "$project_root/tools/run-qemu-linux-kvm.sh" \
   && grep -q 'VERIDIAN_LINUX_KVM_SYS_MODULE' "$project_root/tools/run-qemu-linux-kvm.sh"; then
    ok 11 "runner logs fixture overrides when set (env-only)"
else
    bad 11 "runner override logging missing"
fi

# CPU model (12-14)
out="$(linux_kvm_cpu_model intel kvm)"
[[ "$out" == "host,+nx,+xsave,+vmx" && "$out" != *svm* && "$out" != *npt* && "$out" != *nrip* ]] \
    && ok 12 "Intel KVM cpu model, no svm/npt/nrip" || bad 12 "Intel cpu model: $out"
out="$(linux_kvm_cpu_model amd kvm)"
[[ "$out" == "host,+nx,+xsave,+svm,+npt,+nrip-save" ]] \
    && ok 13 "AMD KVM cpu model exactly historical" || bad 13 "AMD cpu model: $out"
out="$(linux_kvm_cpu_model intel tcg)"; out2="$(linux_kvm_cpu_model amd tcg)"; out3="$(linux_kvm_cpu_model '' tcg)"
[[ "$out" == "max" && "$out2" == "max" && "$out3" == "max" ]] \
    && ok 14 "TCG cpu model max, no vendor preflight needed" || bad 14 "TCG cpu model: $out/$out2/$out3"

# Probe gate (15-21)
intel_probe="$tmp/probe-intel.log"
cat > "$intel_probe" <<'EOF'
[HYP] CPU vendor=GenuineIntel
[VMX] CPUID VMX: supported
[HYP] CPUID VMX: supported, revision=0x1, true_ctls=true, ept=true, unrestricted_guest=true
[HYP] selected backend=VMX
[HYP] probe complete: HypervisorCapabilities { }
EOF
run_case 15 "Intel probe gate passes all anchored lines" 0 "" linux_kvm_probe_gate intel "$intel_probe"
sed 's/ept=true/ept=false/' "$intel_probe" > "$tmp/probe-intel-noept.log"
run_case 16 "Intel ept=false dies naming ept=true" 1 "probe did not confirm ept=true" \
    linux_kvm_probe_gate intel "$tmp/probe-intel-noept.log"
sed 's/unrestricted_guest=true/unrestricted_guest=false/' "$intel_probe" > "$tmp/probe-intel-noug.log"
run_case 17 "Intel unrestricted_guest=false dies naming it" 1 "probe did not confirm unrestricted_guest=true" \
    linux_kvm_probe_gate intel "$tmp/probe-intel-noug.log"
sed 's/selected backend=VMX/selected backend=Unsupported/' "$intel_probe" > "$tmp/probe-intel-nobackend.log"
run_case 18 "Intel missing selected backend=VMX dies" 1 "probe did not confirm selected backend=VMX" \
    linux_kvm_probe_gate intel "$tmp/probe-intel-nobackend.log"
cat > "$tmp/probe-forged.log" <<'EOF'
guest echo [HYP] CPU vendor=GenuineIntel
[HYP] CPU vendor=GenuineIntel trailing
x [HYP] selected backend=VMX
echo [HYP] CPUID VMX: supported, ept=true, unrestricted_guest=true
[HYP] probe complete: HypervisorCapabilities { }
EOF
run_case 19 "mid-line forged capability strings refused (anchoring)" 1 "probe did not confirm" \
    linux_kvm_probe_gate intel "$tmp/probe-forged.log"
amd_probe="$tmp/probe-amd.log"
cat > "$amd_probe" <<'EOF'
[HYP] CPU vendor=AuthenticAMD
[SVM] CPUID 0x8000000A decoded: revision=0x1 asid_count=1 np=true nrips=true decode_assist=false
[HYP] selected backend=SVM
[HYP] probe complete: HypervisorCapabilities { }
EOF
out="$(linux_kvm_probe_gate amd "$amd_probe" 2>&1)"; rc=$?
sed 's/nrips=true/nrips=false/' "$amd_probe" > "$tmp/probe-amd-nonrips.log"
out2="$(linux_kvm_probe_gate amd "$tmp/probe-amd-nonrips.log" 2>&1)"; rc2=$?
[[ "$rc" -eq 0 && "$rc2" -ne 0 && "$out2" == *"probe did not confirm nrips=true; LinuxGuestSmoke not attempted"* ]] \
    && ok 20 "AMD probe gate passes np/nrips, dies without nrips (regression)" \
    || bad 20 "AMD probe gate (rc=$rc rc2=$rc2 out2: $out2)"
out="$(linux_kvm_probe_gate intel "$amd_probe" 2>&1)"; rc=$?
out2="$(linux_kvm_probe_gate amd "$intel_probe" 2>&1)"; rc2=$?
[[ "$rc" -ne 0 && "$rc2" -ne 0 ]] \
    && ok 21 "cross-vendor probe logs refused both ways" \
    || bad 21 "cross-vendor gate (rc=$rc rc2=$rc2)"

# Wiring (22): function-level pin, limitation in header.
model="$(linux_kvm_cpu_model "$(linux_kvm_detect_vendor "$intel_cpu")" kvm)"
argv="-accel kvm -cpu $model"
[[ "$argv" == *"-accel kvm"* && "$argv" == *"-cpu host,+nx,+xsave,+vmx"* && "$argv" != *"+svm"* ]] \
    && grep -q 'linux_kvm_cpu_model "$host_vendor" "$accel_backend"' "$project_root/tools/run-qemu-linux-kvm.sh" \
    && grep -q 'linux_kvm_probe_gate "$host_vendor"' "$project_root/tools/run-qemu-linux-kvm.sh" \
    && ok 22 "Intel wiring: -accel kvm -cpu host,+nx,+xsave,+vmx, no +svm (function level)" \
    || bad 22 "Intel wiring argv: $argv"

# Syntax (23)
if bash -n "$project_root/tools/run-qemu-linux-kvm.sh" \
   && bash -n "$project_root/tools/linux_kvm_vendor.sh" \
   && bash -n "$project_root/tools/test_run_qemu_linux_kvm_vendor.sh"; then
    ok 23 "bash -n clean runner + library + fixture"
else
    bad 23 "bash -n failed"
fi

printf 'vendor fixture: %s passed, %s failed\n' "$passed" "$failed"
[[ "$failed" -eq 0 ]]
