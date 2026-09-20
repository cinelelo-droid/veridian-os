# r30-k — the parked K legs (step 30.6): exact invocations for the AMD nested-KVM box's first session

**Class: K-pending (AMD box provisioning — user-owned).** Nothing in
this file is evidence. It is the run-ready record the plan requires:
when the box exists, these legs execute as the `30-k` evidence step
without re-planning (P29-R8 / P30-R3). Serial logs + `.cmd.txt`
sidecars land in `kernel/logs/r30-k/` (force-add — `*.log` is
gitignored). This file carries `kernel/logs/r29-k/NOTES.md` forward:
K-1..K-4 are verbatim carries (the merged tree adds the 30.1/30.2/30.6
legs to the same boot — deltas noted per leg), K-5 is new, and the
F-22-9/F-29-06 rows are updated where 30.6 changed their state.

## Why these legs are K-only (the DQ-29-1 bound) — carried verbatim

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

## The runner shape (one profile carries all legs)

The K legs ride the r30-6 runner (`tools/run-r30-6-tcg.sh`) with KVM
substituted for TCG — same disk build, same ESP/OVMF-pflash staging,
initramfs carrying **only `vmm_smoke.elf`** (the `DRIVER_DOMAINS` spec
claims it and installs `VM_HOSTING` at cptr 32). The 30.6 runner is the
merged superset: its serial log also carries the bulk-map window, the
register-door chain, and the door-sweep markers — all of which stay
live under KVM. Accel/CPU take the `tools/run-qemu-linux-kvm.sh` KVM
profile:

```text
accel:  -accel kvm
cpu:    -cpu host,+nx,+xsave,+svm,+npt,+nrip-save
machine: -machine q35 -m 256 -smp 4 -serial stdio -no-reboot -no-shutdown
firmware: OVMF_CODE_4M.fd (readonly pflash) + a per-run OVMF_VARS copy
drive:  -drive format=raw,file=fat:rw:<esp dir>   (BOOTX64.EFI, kernel.bin,
        init.elf, initramfs.tar = { vmm_smoke.elf })
kernel features: r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm
```

Exact build + launch block for the box's first session (the r29-k
recipe verbatim except destination names — write
`tools/run-r30-k-kvm.sh` from `run-r30-6-tcg.sh` with the
accel/cpu/smp swap, or run this directly):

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

# Stage the ESP + initramfs (r30-6 layout):
esp=target/esp-k
mkdir -p "$esp/EFI/BOOT" "$esp/EFI/veridian" target/r30-k-stage
objcopy="$(find "$(rustc --print sysroot)/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
"$objcopy" -O binary \
    target/x86_64-unknown-none/release/veridian-kernel \
    target/x86_64-unknown-none/release/veridian-kernel.bin
cp target/x86_64-unknown-uefi/release/veridian-bootloader.efi "$esp/EFI/BOOT/BOOTX64.EFI"
cp target/x86_64-unknown-none/release/veridian-kernel.bin    "$esp/EFI/veridian/kernel.bin"
cp target/x86_64-unknown-none/release/init                   "$esp/EFI/veridian/init.elf"
cp target/x86_64-unknown-none/release/vmm_smoke              target/r30-k-stage/vmm_smoke.elf
(cd target/r30-k-stage && tar --format=ustar -cf ../esp-k/EFI/veridian/initramfs.tar vmm_smoke.elf)

mkdir -p kernel/logs/r30-k
cp /usr/share/OVMF/OVMF_VARS_4M.fd kernel/logs/r30-k/OVMF_VARS.fd   # 4M pair preferred
qemu-system-x86_64 \
    -accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save \
    -machine q35 -m 256 -smp 4 \
    -serial stdio -no-reboot -no-shutdown -display none \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
    -drive if=pflash,format=raw,file=kernel/logs/r30-k/OVMF_VARS.fd \
    -drive format=raw,file=fat:rw:target/esp-k \
    2>&1 | tee kernel/logs/r30-k/r30-k-kvm.log
```

One boot produces the leg evidence below in order; `-smp 4` is the
`run-qemu-linux-kvm.sh` posture (more host ticks in flight than
`-smp 1` — better odds a tick lands inside a VMRUN window for leg
K-3). If `-smp 4` shows a profile artifact, `-smp 1` is an accepted
fallback — record whichever ran.

## The parked legs

### K-1 — the refusal leg re-run under KVM (gate must NOT fire) — carried verbatim

**K-pending (AMD box provisioning — user-owned).** On an NRIPS-capable
guest CPU the P29-R5 precondition must pass: `SYS_VCPU_RUN` returns
`Ok`, not `SYS_ERR_VM_UNSUPPORTED`. Expected serial delta vs the TCG
leg (`kernel/logs/r30-6/`): the marker pair `[VM] SYS_VCPU_RUN: nrips`
/ `[VMM] VCPU_RUN refused: nrips` is **absent**, replaced by real
`[vmm_smoke] vcpu_run[i] exit=...` records. This leg proves the gate
refuses on missing NRIPS only — no over-refusal. Invocation: the
runner block above; evidence line = the first `vcpu_run[0] exit=` row
lands (any kind), following `intercepts armed`. **30.6 delta:** on the
merged tree the door chain (7b) and the sweep legs (7c/8/8b) now sit
between the refusal site and exit — under KVM they run AFTER the live
run loop instead: `vcpu_regs` writes survive first entry (30.1's
host pin), inject lands on a vcpu that has run, pause latches on a
previously-entered vcpu, and the teardown masks read non-zero
(`ever_entered=true`, `run_cpu_mask != 0x0`) — record whichever set
the box produces; the TCG-valued assertions are the refusal-leg
substitute, not K claims.

### K-2 — real `vmrun` exit matrix (the closed table exercised live) — carried verbatim

**K-pending (AMD box provisioning — user-owned).**
`svm_exitcode_to_vmexit` (`kernel/src/vm.rs`) is total and closed —
the r29_4 host enumeration test covers it abstractly; the K run
exercises it live. The checked-in 4 KiB blob
(`vmm_smoke/payload/blob.bin`, listing `blob.asm`) executes
`CPUID → OUT 0xE9 → RDMSR 0xC0010114 → WRMSR → mov ax,[0x2000] → HLT`,
one #VMEXIT per instruction under the armed intercepts.

**30.6 update — the A-29-1 full-traversal variant is now answerable.**
Row 71 (`SYS_VCPU_REGS`) is allocated and TCG-evidenced (30.1): the
door can write CPUID/IN/RDMSR results back and advance guest RIP
(`SET_RIP`/write ops) between exits, so the leg's expectation upgrades
from the repeated-`exit=CPUID` outcome to the full traversal
`Cpuid→Io→Msr→Msr→Npf→Halt` — each exit a real hardware
`VMRUN`→`#VMEXIT` through `svm_vmrun_stub` → `svm_exitcode_to_vmexit`
→ the RDX/R8/R9 wire, closing on `[vmm_smoke] guest exit matrix
observed (K-class)`. A repeated-CPUID stream on the box would now be a
finding (the door exists to progress the program), not the expected
outcome — record whichever the box produces and promote neither way
(P29-R8). The 30.1 vmm_smoke leg already programs RAX/RIP through the
door on the parked vcpu; the traversal variant drives the same door
between exits.

**F-29-06 gate (pinned at 30.6):** `guest exit matrix observed`
requires **at least one NAMED exit kind** — `vmm_smoke` only prints
the matrix marker when `named_exit` (`exit != VCPU_RUN_EXIT_UNKNOWN`)
is true; an all-UNKNOWN stream prints `guest exits all-UNKNOWN —
consistency check?` and does not satisfy the gate (tightened by 29.7d;
verified in `vmm_smoke/src/main.rs` — no further change needed this
phase).

### K-3 — host-tick `ExternalInterrupt` preemption pin (DQ-29-8) — carried verbatim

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

### K-4 — live pause/teardown on a Vm that actually ran — carried verbatim

**K-pending (AMD box provisioning — user-owned).** After the exit
records, `SYS_VCPU_PAUSE` on the run-latched vcpu (pause lands at the
next interceptable point — HLT intercept armed at set time, §9.4),
then the unmaps and `SYS_PROCESS_EXIT` run the §9 teardown pass
against a Vm/Vcpu that executed real `vmrun`s: quarantine → dissolve
ordering, CSpace destruction, ASID release — with no kernel fault or
panic inside the evidence window. Pinned tail markers:
`[vmm_smoke] vcpu paused` → `[vmm_smoke] exiting; teardown via
SYS_PROCESS_EXIT`. Invocation: the runner block above (same boot).

**30.6 delta:** the never-entered variant is now T-evidenced —
`kernel/logs/r30-6/r30-6-tcg.log` carries `[TEARDOWN] vCPU 1 freed
ever_entered=false` → `Vm 1 freed run_cpu_mask=0x0` → `GuestMemory 1
flush_cpu_mask=0x0` → the host-gated SVM quarantine → `[A3] process
exit` in rank order, and the runner fails on a non-zero mask
(§9.5: refused RUN + refused lifecycle ops write NO records —
extends the P29-R5 pin). The K leg is the live counterpart: same
markers on a Vm whose `ever_entered=true` and masks are non-zero —
the flush mask then carries the real run-CPU set into the (still
host-gated) gmem teardown.

### K-5 — bulk-map live-map sanity (new at 30.6)

**K-pending (AMD box provisioning — user-owned).** The A-30-2
`SYS_GMEM_MAP_RANGE` window is TCG-evidenced as door mechanics
(window cnode → intervals → overlap refusal → shrink/split); the live
leg checks the bulk-mapped range under real `vmrun`: a bulk-mapped GPA
serves reads/writes/executions identically to a single-mapped page (no
NPF on a covered GPA; an NPF on an uncovered interior GPA after the
head/tail/interior unmaps is the expected hole). Invocation: the
runner block above (same boot) — the 30.2 window stays mapped through
the run loop under KVM since `vcpu_run` precedes the revoke leg; record
the first access through a bulk-mapped GPA and the hole behaviour.

### §9.5 currency cleanliness (30.6 extension of the P29-R5 pin)

**T-evidenced at 30.6; K leg records the live counterpart.** Refused
RUN (`MissingCapability("nrips")`) + refused lifecycle ops
(`vm_inject_interrupt`/`vcpu_pause` on wrong-typed caps) write NO
currency records: `run_cpu_mask`/`flush_cpu_mask` read `0x0` at
teardown and `ever_entered=false` — the `result.is_ok()`-gated
`record_run_cpu` is the only writer (host pin: r30_6). On the K box
the masks are expected non-zero (real runs) — the pin is that they
carry exactly the CPUs the vcpu ran on.

## F-22-9 — `libveridian` wrapper coverage, updated at 30.6

The Vm-family ABI block is R0_E1 rows 50–59 plus the 30.1/30.2
allocations at rows 71/73. `vmm_smoke/src/main.rs` now exercises EVERY
allocated row — the 30.6 sweep closed the `SYS_VM_INJECT_INTERRUPT`
gap (row 56, TCG callable leg landed):

| ABI row | Syscall | `libveridian` wrapper | Used by vmm_smoke |
|---|---|---|---|
| 50 | `SYS_VM_CREATE` | `vm_create` | yes |
| 51 | `SYS_VCPU_CREATE` | `vcpu_create` | yes |
| 52 | `SYS_VCPU_RUN` | `vcpu_run` | yes |
| 53 | `SYS_VCPU_PAUSE` | `vcpu_pause` | yes (never-entered leg) |
| 54 | `SYS_GMEM_MAP` | `gmem_map` | yes |
| 55 | `SYS_GMEM_UNMAP` | `gmem_unmap` | yes (ordered + re-unmap refusal) |
| 56 | `SYS_VM_INJECT_INTERRUPT` | `vm_inject_interrupt` | **yes — landed at 30.6** |
| 57 | `SYS_VM_SET_MSR_INTERCEPT` | `vm_set_msr_intercept` | yes |
| 58 | `SYS_VM_SET_IO_INTERCEPT` | `vm_set_io_intercept` | yes |
| 59 | `SYS_VM_DERIVE_GMEM` | `vm_derive_gmem` | yes |
| 71 | `SYS_VCPU_REGS` | `vcpu_regs`/`vcpu_reg_read`/`vcpu_reg_write`/`vcpu_set_rip`/`vcpu_read_nrip` | yes (30.1) |
| 73 | `SYS_GMEM_MAP_RANGE` | `gmem_map_range` | yes (30.2) |

**Missing wrappers: none.** `SYS_VM_INJECT_INTERRUPT`'s gap is
discharged — the F-22-9 row carries its disposition in
PLAN-PHASE30.md.

## Carries re-affirmed at 30.6 (sweep record — see PLAN-PHASE30.md)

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
- 30.6 observation (recorded, not a K item): the destroy pass's
  256-candidate preflight overflows when a domain exits holding a
  bulk-mapped window (~1 Ki frame caps — the DQ-30-6 TCG ceiling).
  The 30.6 runner revokes the transient window CNode before exit so
  the §9 teardown leg runs inside the bound; on the K box the same
  revoke runs and the observation stands — a candidate-table sizing or
  a drain-into-revoke contract note belongs to the architect's
  Phase-31+ dispositions.
