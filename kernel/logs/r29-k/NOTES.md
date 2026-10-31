# r29-k — the parked K legs (step 29.6): exact invocations for the AMD nested-KVM box's first session

**Class: K-pending (AMD box provisioning — user-owned).** Nothing in
this file is evidence. It is the run-ready record the plan requires:
when the box exists, these legs execute as the `29-k` evidence step
without re-planning (P29-R8). Serial logs + `.cmd.txt` sidecars land in
`kernel/logs/r29-k/` (force-add — `*.log` is gitignored).

## Why these legs are K-only (the DQ-29-1 bound)

QEMU TCG on this box (6.2.0; consistent with the roadmap lane's probes
on 6.2 and 9.2) advertises `svm`+`npt` to guests but **not**
`nrip-save` on the pinned profile CPU (`qemu64,+svm,+npt`; also `max`)
— `kernel/logs/r29-dq/` has the verbatim QMP transcript. The kernel's
standing ruling refuses SVM guests without NRIPS
(`svm.rs` → `MissingCapability("nrips")`, no byte-advance/shadow-paging
fallback — P29-R5). Every Devin box is Intel (`vmx` host flag,
`/dev/kvm` Intel-only; no `svm` in `/proc/cpuinfo`), so TCG *cannot*
fill `next_rip` and KVM-on-Intel has no SVM at all — **the runtime legs
cannot run on Devin boxes.** K requires an AMD host with:

```text
test -e /dev/kvm
grep -m1 '^flags' /proc/cpuinfo | grep -qw svm
grep -m1 '^flags' /proc/cpuinfo | grep -qw npt
grep -m1 '^flags' /proc/cpuinfo | grep -qw nrip_save
cat /sys/module/kvm_amd/parameters/nested   # must print 1 (or Y)
```

(VeridianOS runs as the outer guest; nested SVM is what exposes the
SVM/NPT/NRIPS the run arm probes.)

## The runner shape (one profile carries all four legs)

The K legs ride the r29-4 runner (`tools/run-r29-4-tcg.sh`) with KVM
substituted for TCG — same disk build, same ESP/OVMF-pflash staging,
initramfs carrying **only `vmm_smoke.elf`** (the `DRIVER_DOMAINS` spec
claims it and installs `VM_HOSTING` at cptr 32). Accel/CPU take the
`tools/run-qemu-linux-kvm.sh` KVM profile:

```text
accel:  -accel kvm
cpu:    -cpu host,+nx,+xsave,+svm,+npt,+nrip-save
machine: -machine q35 -m 256 -smp 4 -serial stdio -no-reboot -no-shutdown
firmware: OVMF_CODE_4M.fd (readonly pflash) + a per-run OVMF_VARS copy
drive:  -drive format=raw,file=fat:rw:<esp dir>   (BOOTX64.EFI, kernel.bin,
        init.elf, initramfs.tar = { vmm_smoke.elf })
kernel features: r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm
```

Exact build + launch block for the box's first session (the r29-4
recipe verbatim except accel/cpu/smp — write `tools/run-r29-k-kvm.sh`
from `run-r29-4-tcg.sh` with that swap, or run this directly):

```bash
set -euo pipefail
cd <repo>                       # this tree, lane branch or its merge

cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release
cargo build -p veridian-kernel --target x86_64-unknown-none --release \
    --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm

RUSTFLAGS_INIT='-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_INIT" cargo build -p init --target x86_64-unknown-none --release

RUSTFLAGS_AGENT='-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_AGENT" cargo build -p vmm_smoke --target x86_64-unknown-none --release

# Stage the ESP + initramfs (r29-4 layout):
esp=target/esp-k
mkdir -p "$esp/EFI/BOOT" "$esp/EFI/veridian" target/r29-k-stage
objcopy="$(find "$(rustc --print sysroot)/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
"$objcopy" -O binary \
    target/x86_64-unknown-none/release/veridian-kernel \
    target/x86_64-unknown-none/release/veridian-kernel.bin
cp target/x86_64-unknown-uefi/release/veridian-bootloader.efi "$esp/EFI/BOOT/BOOTX64.EFI"
cp target/x86_64-unknown-none/release/veridian-kernel.bin    "$esp/EFI/veridian/kernel.bin"
cp target/x86_64-unknown-none/release/init                   "$esp/EFI/veridian/init.elf"
cp target/x86_64-unknown-none/release/vmm_smoke              target/r29-k-stage/vmm_smoke.elf
(cd target/r29-k-stage && tar --format=ustar -cf ../esp-k/EFI/veridian/initramfs.tar vmm_smoke.elf)

mkdir -p kernel/logs/r29-k
cp /usr/share/OVMF/OVMF_VARS_4M.fd kernel/logs/r29-k/OVMF_VARS.fd   # 4M pair preferred
qemu-system-x86_64 \
    -accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save \
    -machine q35 -m 256 -smp 4 \
    -serial stdio -no-reboot -no-shutdown -display none \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
    -drive if=pflash,format=raw,file=kernel/logs/r29-k/OVMF_VARS.fd \
    -drive format=raw,file=fat:rw:target/esp-k \
    2>&1 | tee kernel/logs/r29-k/r29-k-kvm.log
```

One boot produces the leg evidence below in order; `-smp 4` is the
`run-qemu-linux-kvm.sh` posture (more host ticks in flight than `-smp 1`
— better odds a tick lands inside a VMRUN window for leg K-3). If
`-smp 4` shows a profile artifact, `-smp 1` is an accepted fallback —
record whichever ran.

## The parked legs

### K-1 — the 29.4 refusal leg re-run under KVM (gate must NOT fire)

**K-pending (AMD box provisioning — user-owned).** On an NRIPS-capable
guest CPU the P29-R5 precondition must pass: `SYS_VCPU_RUN` returns
`Ok`, not `SYS_ERR_VM_UNSUPPORTED`. Expected serial delta vs
`kernel/logs/r29-4/`: the marker pair `[VM] SYS_VCPU_RUN: nrips` /
`[VMM] VCPU_RUN refused: nrips` is **absent**, replaced by real
`[vmm_smoke] vcpu_run[i] exit=...` records. This leg proves the gate
refuses on missing NRIPS only — no over-refusal. Invocation: the
runner block above; evidence line = the first `vcpu_run[0] exit=` row
lands (any kind), following `intercepts armed`.

### K-2 — real `vmrun` exit matrix (the closed table exercised live)

**K-pending (AMD box provisioning — user-owned).**
`svm_exitcode_to_vmexit` (`kernel/src/vm.rs`) is total and closed —
the r29_4 host enumeration test covers it abstractly; the K run
exercises it live. The checked-in 4 KiB blob
(`vmm_smoke/payload/blob.bin`, listing `blob.asm`) executes
`CPUID → OUT 0xE9 → RDMSR 0xC0010114 → WRMSR → mov ax,[0x2000] → HLT`,
one #VMEXIT per instruction under the armed intercepts.

Recorded honest expectation (per `blob.asm`'s own note and
`A-29-1-DRAFT.md`): without A-29-1 (`SYS_VCPU_REGS`, proposed row 71)
the VMM cannot advance guest RIP or write CPUID/IN/RDMSR results back,
so the exit program cannot progress past the first intercepting
instruction — this phase's expectation is repeated `exit=CPUID`
records (the instruction at RIP 0x06) up to `MAX_EXITS=8`, each one a
real hardware `VMRUN`→`#VMEXIT` through `svm_vmrun_stub` →
`svm_exitcode_to_vmexit` → the RDX/R8/R9 wire, closing on
`[vmm_smoke] guest exit matrix observed (K-class)`. The full
per-instruction traversal (`Cpuid→Io→Msr→Msr→Npf→Halt`) is a second
leg on the same invocation, gated on A-29-1 landing — record whichever
the box produces and promote neither way (P29-R8).

### K-3 — host-tick `ExternalInterrupt` preemption pin (DQ-29-8)

**K-pending (AMD box provisioning — user-owned).** `svm_vcpu_run` arms
`set_intr_intercepts` (MISC2 INTR|NMI) and runs the entry under masked
host interrupts; a host scheduler tick landing inside the guest window
must surface as `VmExit::ExternalInterrupt{vector}` with the physical
LAPIC vector — `Timer` stays reserved for a guest-visible timer
intercept (Phase 36). **Pin:** any host-interrupt exit in the log must
decode to `EXTERNAL_INTERRUPT` carrying the LAPIC vector (kernel-side
`[SVM] #VMEXIT` record with EXIT_INTR `0x60`/EXIT_NMI `0x61`, or
EXIT_VINTR `0x64` reporting the *delivered virtual* vector);
`exit=TIMER` anywhere is a failure. Zero observations is a timing
non-observation, not a failure — re-run or raise `-smp`. Invocation:
the runner block above (same boot as K-1/K-2).

### K-4 — live pause/teardown on a Vm that actually ran

**K-pending (AMD box provisioning — user-owned).** After the exit
records, `SYS_VCPU_PAUSE` on the run-latched vcpu (pause lands at the
next interceptable point — HLT intercept armed at set time, §9.4),
then both `gmem_unmap`s and `SYS_PROCESS_EXIT` run the §9 teardown pass
against a Vm/Vcpu that executed real `vmrun`s: quarantine → dissolve
ordering, CSpace destruction, ASID release — with no kernel fault or
panic inside the evidence window. Pinned tail markers:
`[vmm_smoke] vcpu paused` → `[vmm_smoke] exiting; teardown via
SYS_PROCESS_EXIT`. Invocation: the runner block above (same boot).

## F-22-9 — `libveridian` wrapper coverage of the Vm-family rows this phase touched

Sweep at 29.6 (2026-09-20). The Vm-family ABI block is R0_E1 rows
50–59; `vmm_smoke/src/main.rs` exercises every row except
`SYS_VM_INJECT_INTERRUPT` (interrupt injection is not part of the
refusal/payload leg). Every row has a `libveridian` wrapper
(`libveridian/src/syscalls.rs`):

| ABI row | Syscall | `libveridian` wrapper | Used by vmm_smoke |
|---|---|---|---|
| 50 | `SYS_VM_CREATE` | `vm_create` | yes |
| 51 | `SYS_VCPU_CREATE` | `vcpu_create` | yes |
| 52 | `SYS_VCPU_RUN` | `vcpu_run` | yes |
| 53 | `SYS_VCPU_PAUSE` | `vcpu_pause` | yes |
| 54 | `SYS_GMEM_MAP` | `gmem_map` | yes |
| 55 | `SYS_GMEM_UNMAP` | `gmem_unmap` | yes |
| 56 | `SYS_VM_INJECT_INTERRUPT` | `vm_inject_interrupt` | no (not on this leg) |
| 57 | `SYS_VM_SET_MSR_INTERCEPT` | `vm_set_msr_intercept` | yes |
| 58 | `SYS_VM_SET_IO_INTERCEPT` | `vm_set_io_intercept` | yes |
| 59 | `SYS_VM_DERIVE_GMEM` | `vm_derive_gmem` | yes |

**Missing wrappers: none.** A-29-1's `SYS_VCPU_REGS` (proposed row 71 —
`vmm_smoke/A-29-1-DRAFT.md`) is not yet allocated; its wrapper lands
with the amendment lane — no new wrapper this phase.

## Carries re-affirmed at 29.6 (sweep record — see PLAN-PHASE29.md)

- DQ-28-7/DQ-29-7: the e1000/raw-MMIO rulings (post-probe BAR authoring
  point under INV-DD-11; G3-scope for ring DMA; the 26.5 window-size
  restrict revisit; a non-colliding IRQ posture) stay **OPEN**, decided
  at the passthrough phase's planning (roadmap Phase 32, where a BAR
  window is actually guest-mapped). Re-affirmed verbatim — no
  pre-decision this phase.
- F-13 (IRQ-driven fault drain) and F-15 (IRQ bind/ack leg unexecuted —
  every authored line IsaCollides/PinAbsent on q35): carried open,
  unchanged.
- 28.6 deferrals — (a) `push_send`/`push_recv` dying-guard check-then-link
  TOCTOU and (b) ai_daemon migrate-to-offline-core under `-smp 1`:
  carried, not scheduled.
- I.3B multi-AP KVM HOLD: unchanged — the same missing K substrate as
  the legs above.
