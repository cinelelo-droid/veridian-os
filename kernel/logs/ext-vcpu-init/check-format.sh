#!/usr/bin/env bash
set -euo pipefail
root=$(git rev-parse --show-toplevel)
out="$root/target/ext-vcpu-init-format"
mkdir -p "$out"
cd "$root"
files=(
    kernel/src/vm.rs kernel/src/cap/space.rs
    kernel/src/arch/x86_64/vmxrun.rs kernel/src/arch/x86_64/svm.rs
    kernel/src/syscall/abi.rs kernel/src/syscall/mod.rs
    shared/src/syscall_abi.rs libveridian/src/syscalls.rs
    vmm_smoke/src/boot/smp.rs vmm_smoke/src/linux_leg.rs
    vmm_smoke/src/linux_leg/smp_entry.rs kernel/tests/r01a-host/src/lib.rs
    kernel/tests/r01a-host/src/r_ext_smp_ipi.rs
)
for file in "${files[@]}"; do
    key=${file//\//_}
    cp "$file" "$out/$key"
    rustfmt +nightly-2026-09-02 --edition 2021 --config skip_children=true "$out/$key"
    git diff --unified=0 origin/wave1/integration -- "$file" |
        awk '/^@@/{split($0,a,"+");split(a[2],b," ");split(b[1],c,",");n=(c[2]==""?1:c[2]+0);for(i=0;i<n;i++)print c[1]+i}' |
        sort -nu > "$out/$key.owned"
    { diff --unchanged-group-format='' --old-group-format='%df %dl\n' \
        --new-group-format='' --changed-group-format='%df %dl\n' \
        "$file" "$out/$key" || [[ $? == 1 ]]; } |
        awk '{for(i=$1;i<=$2;i++)print i}' | sort -nu > "$out/$key.needs"
    if awk 'NR==FNR{a[$1]=1;next} ($1 in a){bad=1} END{exit !bad}' \
        "$out/$key.owned" "$out/$key.needs"; then
        echo "FAIL $file: owned lines need formatting"
        exit 1
    fi
    echo "PASS $file: owned lines are formatted (pre-existing file drift ignored)"
done
rustfmt +nightly-2026-09-02 --edition 2021 --check \
    kernel/tests/r01a-host/src/r_ext_vcpu_init.rs \
    kernel/logs/ext-vcpu-init/{adapters,products,init-roundtrip}.rs
echo 'PASS: new Rust files pass full rustfmt check'
