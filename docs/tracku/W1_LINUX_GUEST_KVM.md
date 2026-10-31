# W1-LINUX-GUEST-KVM — the KI-2 carrier on the Intel nested-VMX box (feat/w1-linux-guest-kvm)

**Mission** (`kernel/logs/r41-k/NOTES.md` KI-2): build the authored
`tools/linux-guest` Buildroot recipe and drive the domain-side
`vmm_smoke` machinery toward the Linux-guest `/init` marker under KVM
nested VMX — the `-accel kvm -cpu host` K-Intel launch on vmx silicon.
The terminal marker is the guest's
`veridian-ldd guest: /init reached (tools/linux-guest r38-6)`
(`tools/linux-guest/rootfs-overlay/init`).

**VERDICT: PARTIAL — carrier landed, every executed leg recorded;
the /init leg and all carried legs are `authored-run-ready-parked`.**
Two independent ceilings bound this box's K evidence: (a) a nested
KVM-Intel ring-3 dispatch stall (finding KV-U-1, reproduced at
`-smp 1`/`-smp 4`, 256/512 MiB — every committed serial shows
≥135 MiB usable; no ≤130 MiB run is committed) that stops `init` before its
first userspace print, and (b) the VMX run arm itself, which is a
typed refusal by construction — `Err(VmmError::UnsupportedBackend
Feature("VMX vmlaunch is host-gated in A3"))` at
`kernel/src/vm.rs` — so even a booted carrier domain can only reach
`[vmm_smoke] vm_create OK backend=VMX` and the `VCPU_RUN` refusal,
never a guest instruction. Nothing below claims a serial marker,
leg verdict, or gate that did not actually appear.

## Host / environment (verbatim probe)

```
/dev/kvm present, chmod 666; kvm_intel module loaded
grep -c vmx /proc/cpuinfo = 16; /sys/module/kvm_intel/parameters/nested = Y
qemu-system-x86_64 6.2.0 (Debian 1:6.2+dfsg-2ubuntu6.31); OVMF_CODE_4M/VARS_4M
nproc=8; Intel Xeon Platinum (nested VMX exposed to L1 by kvm_intel)
```

## What this lane authored

`tools/run-qemu-linux-kvm.sh` gained:

- `--vendor auto|amd|intel` — host-flag autodetect (`svm`→AMD shape
  verbatim: `-cpu host,+nx,+xsave,+svm,+npt,+nrip-save` plus the
  `svm/npt/nrip_save` gate and `kvm_amd nested` log; `vmx`→Intel shape:
  `-cpu host` per the K-Intel launch block, `vmx` flag gate, and the
  `kvm_intel nested` parameter read with a degrade-warning).
- `--linux-guest-carrier` — the BOOT-SPEC §3 staging shape:
  initramfs `{vmm_smoke.elf, bzImage, initramfs.cpio}` (the payload
  members ride the tar verbatim, `bzImage`/`initramfs.cpio` taken from
  `target/linux-guest/`), kernel features
  `r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor`
  (topology publishes the authored inventory incl. the VM_HOSTING
  authority record the vmm_smoke spec's DDENV request resolves
  against; `hypervisor` is the vendor-neutral both-backend probe).
  Stops on `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` or
  `--run-timeout` (default 300).

## Evidence

### E1 — guest image build (H-class, passed)

`tools/linux-guest/build.sh --jobs 8` on this box: buildroot-2026.08
(sha256 `87aaca4164ea…581c34` verified), linux 7.1.13, 20m25s wall.
Validation tail in `kernel/logs/kvm-linux-guest/` (build log committed):

```
[LINUX] bzImage bytes=14513152 boot_flag=0xaa55 magic=HdrS protocol=0x020f
        setup_sects=39 protected_offset=0x5000 protected_bytes=14492672
[LINUX] initramfs bytes=1881600 magic=070701 trailer_offset=857384
[LINUX] initramfs members: /init + busybox + usr/bin/vsock-probe
        (vbridge absent — recorded)
[LDD-GUEST] expected outputs: target/linux-guest/{bzImage,initramfs.cpio}
sha256 bzImage     cb96e81b3501ee54e65c61517e7b11431d8d09e9a902f7a154e9a09ec1749515
sha256 initramfs   a932d87293893e90f9fd4cc0bb609241d1e1c6dcca373ee83ab13dba080858ac
```

### E2 — `--hypervisor-probe` (KVM-Intel, passed)

Serial `kernel/logs/kvm-linux-guest/hypervisor-probe.kvm-intel.log`
(exit 0, `--probe-timeout 120`, build+run 1m28s). The VMX MSR reads
below are the nested hypervisor's virtualized VMX controls — real
KVM-Intel evidence, not host flag echo:

```
[HYP] CPU vendor=GenuineIntel
[VMX] CPUID VMX: supported
[HYP] CPUID VMX: supported, revision=0x11e57ed0, true_ctls=true,
      ept=true, unrestricted_guest=true
[HYP] selected backend=VMX
[HYP] probe complete: HypervisorCapabilities { backend: IntelVmx,
      vendor: Intel, availability: Available, vmx_supported: true,
      svm_supported: false, svm_revision: 0, svm_nested_paging: false,
      svm_nrips: false }
```

### E3 — `--userland-kv-smoke` (KVM-Intel, NOT passed — finding KV-U-1)

Serial `kernel/logs/kvm-linux-guest/userland-kv-smoke.kvm-intel.log`
(300s window, exit 1 — marker absent). The kernel boots ring-0
completely (PMM/VMM self-tests pass, `[SCHED] Scheduler started`),
then emits nothing further: the init user process's first print
(`[init] Initramfs loaded successfully at ring 3!`) never arrives —
reproduced at `-smp 4 -m 256`, `-smp 1 -m 256`, `-smp 1 -m 512`, and
a 600s window (`userland-kv-smoke-long.kvm-intel.log`). A `-d int,
guest_errors` sideband showed a sustained MMIO-reject stream
(`Invalid read at addr 0xFED40000` — QEMU's unmapped TPM-TIS region —
~833 reads/s for the whole window). **Provenance note (uncommitted
local observation)**: that sideband stream was observed on the
in-session QEMU debug console; no capture of it is committed —
`grep -r 0xFED40000 kernel/logs/` is empty — so the "executing, not
dead" reading rests on the committed serials' scheduler-tick
progress alone.

**TCG control** (`-accel tcg -cpu max -smp 4`, same disk):
`[init] Initramfs loaded successfully at ring 3!` prints, registry
and llm_agent spawn — userspace dispatches fine. The control later
dies in an unrelated kernel `#PF` (RIP 0x2a8, supervisor I-fetch —
memory-pressure path at 256 MiB; separate class).

### E4 — `--linux-guest-carrier` under KVM-Intel

Debug build (`-smp 4 -m 256`): `[SMP] post-INIT AP timeout is
terminal` FATAL at `kernel/src/arch/x86_64/smp.rs:1230` — AP bring-up
under nested KVM gets `online_mask=0x3` (BSP+AP1) then a later AP
times out → halt (serial `linux-guest-carrier.kvm-intel.log`, first
pass). At `-smp 1 -m 256` the wall is instead
`Failed to create process CSpace root: "failed to allocate
agent-memory untyped"` (`kernel/src/loader/mod.rs:219` — the 22.8 MB
initramfs over the 256 MiB budget). At `-smp 1 -m 512` the alloc
clears and the run lands on the **same KV-U-1 ring-3 wall** as E3.
Release build identical (`linux-guest-carrier.kvm-intel.log`).

### E5 — `--linux-guest-carrier` under TCG (control, the carrier runs
its whole domain leg)

Same ESP under `-accel tcg -cpu max -smp 4` — QEMU `max` exposes SVM,
so `probe_auto` selected the SVM backend and the full 38-K-2 carrier
shape executed (serial
`kernel/logs/kvm-linux-guest/linux-guest-carrier-release.tcg.log`):

```
[INVENTORY] published 3 devices + 1 authority records
[loader] Spawning driver domain 'vmm_smoke.elf'...
[vmm_smoke] vm_create OK backend=SVM
[vmm_smoke] gmem derived
[SVM] NPT map range gpa=0x0 hpa=0x1a83d000 len=0x1000 perms=0x7
[vmm_smoke] r30-2 window cnode minted (radix 10)
[vmm_smoke] r30-2 gmem_map_range mapped=960 intervals=1
[VM] SYS_GMEM_MAP_RANGE: gpa range overlaps a mapped interval
[vmm_smoke] r30-2 overlap refused
[vmm_smoke] r30-2 unmap head+tail+interior ok
[SVM] VMCB allocated pa=0x1c28e000
[vmm_smoke] vcpu created
[vmm_smoke] intercepts armed: io=0xe9/1b-out msr=0xc0010114/rw
[VM] SYS_VCPU_RUN: nrips
[VMM] VCPU_RUN refused: nrips
[vmm_smoke] vcpu_regs rax write+read-back 0xa1a1
[vmm_smoke] vcpu_regs rip write+read-back 0x1000
[vmm_smoke] vcpu_regs nrip read 0x0 / unallocated reg refused /
         nrip write refused (read-only) / unallocated op refused
[vmm_smoke] vm_inject_interrupt accepted vector=0x40 / refused on non-vm VM_DENIED
[vmm_smoke] vcpu paused (never-entered) / vcpu_pause refused on non-vcpu VM_DENIED
[vmm_smoke] vcpu_kick accepted / kicked run reports KICK (class 16) /
         double kick coalesced / kick consumed once: nrips refusal back /
         refused on non-vcpu VM_DENIED / refused on dead cap VM_INVALID
[vmm_smoke] gmem_unmap GPA 0x0 ok / GPA 0x1000 ok / re-unmap refused VM_INVALID
[vmm_smoke] window cnode revoked
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
[TEARDOWN] vCPU 1 freed ever_entered=false / Vm 1 freed run_cpu_mask=0x0 /
         GuestMemory 1 quarantined: SVM NPT flush (VMCB TLB_CONTROL)
         is host-gated in A4
[A3] process exit: thread 6 exiting
```

Every carrier door fired with its authored verdict — claim →
`vm_create` → `gmem_map`/`map_range` (incl. overlap + unmap ordering
refusals) → `vcpu_create` → intercept arms → the `VCPU_RUN` refusal
→ the regs/inject/pause/kick matrix → cnode revoke → §9 teardown.
Class label **TCG**: the backend is SVM (the KI-1-shaped refusal
family), not the Intel column's VMX arm — the VMX arm's own verdict
is host-pinned at `kernel/src/vm.rs` (`"VMX vmlaunch is host-gated
in A3"` → `SYS_ERR_VM_UNSUPPORTED`). Debug-build attempt recorded
verbatim: `[loader] staging demand 405 exceeds declared span
3888..3947; denied` — the declared `stage_span` bound enforcing on
the fat debug ELF (release demand is exactly 59).

**Orphan capture (`linux-guest-carrier.tcg.log`)**: an earlier
TCG-shape serial committed under `kernel/logs/kvm-linux-guest/`
shows a *different, pre-topology* denial — `[INVENTORY] published
0 devices + 0 authority records` → `request does not resolve
against inventory; spawn denied` — i.e. the carrier before the
`r02b-i1-logical-topology` feature arm. It is retained verbatim as
the counterexample to "TCG carrier always reaches the domain leg":
the E5 pass requires the topology feature (inventory denial
otherwise), and the committed file is that denial's serial.

**E1 digest provenance (uncommitted local observation)**: the
bzImage/initramfs sha256 pair quoted in E1's validation tail was
computed in-session from the built artifacts; the digest values are
not present in any committed capture — the artifacts themselves are
regenerable via `tools/linux-guest/build.sh`.

## Carried-leg verdicts (KI-2 roster, each verbatim)

Carrier attribution per the r41-k column roster. "The wall" = KV-U-1
(first ring-3 dispatch never emits under `-accel kvm -cpu host` on
this nested box) AND the host-gated VMX run arm — either is
sufficient; both are recorded.

| Leg | Carrier | Verdict |
|---|---|---|
| **KI-2 boot-to-`/init`** (38-K-2 literal twin) | this lane | **authored-run-ready-parked** — image validated (E1); carrier stalled at the KV-U-1 ring-3 wall before `init` dispatched (E4); the marker `veridian-ldd guest: /init reached (tools/linux-guest r38-6)` never emitted; behind it the run arm is `VMX vmlaunch is host-gated in A3` regardless |
| 33-K1..33-K3 | KI-2 | **authored-run-ready-parked** — same wall |
| 34-K1 | KI-2 | **authored-run-ready-parked** — same wall |
| 35-K1 | KI-2 | **authored-run-ready-parked** — same wall |
| 36-K1 | KI-1/KI-2 | **authored-run-ready-parked** — same wall |
| 36-K2 | KI-2 | **authored-run-ready-parked** — same wall |
| 37-K1, 37-K2 | KI-2 | **authored-run-ready-parked** — same wall |
| 38-K-1 | KI-2 | **authored-run-ready-parked** — same wall |
| 38-K-4 | KI-1/KI-2 | **authored-run-ready-parked** — same wall |
| 39-K-1..39-K-5 | KI-2 | **authored-run-ready-parked** — same wall |
| 32-K1..32-K5 | KI-1 bare-payload | **authored-run-ready-parked** — KI-1's carrier shares the ring-3 dispatch path; same wall |

## Findings for the integrator

- **KV-U-1 (KVM-Intel)**: ring-3 dispatch produces no output under
  `-accel kvm -cpu host` on this nested-VMX box — `-smp 1` or `4`,
  256/512 MiB, topology on or off, 600s window. TCG control boots the
  same disks to userspace. Sideband: sustained guest MMIO-reject
  reads at `0xFED40000`. Suspect the guest's first userspace entry
  path (IRET frame → init-tx dispatch), not timer/interrupt delivery
  (BSP PIT ticks fire; the MMIO poll shows an executing CPU).
- **KV-SMP-1 (KVM-Intel)**: with the topology feature, AP bring-up
  partially times out under nested KVM (`online_mask=0x3` of `0xf`)
  → `[SMP] post-INIT AP timeout is terminal` FATAL. The committed
  serial (`linux-guest-carrier.kvm-intel.log`) shows this is **not
  purely environmental**: AP1 completes bring-up stages 17–19 and
  publishes `OnlinePublished`, and the BSP scheduler reaches its
  idle loop **after** the "terminal" panic — the 100k-spin
  `LegacyBootstrapDeadline` fired on a progressing AP, i.e. the
  deadline policy itself is marginal under nested-KVM AP latency
  (the same defect class the wave-1 `vmx-exec-kvm` lane patched in
  `kernel/src/arch/x86_64/smp.rs`).
- **OVMF_VARS poisoning**: reusing a mutated `OVMF_VARS` file across
  differing machine types makes OVMF fall to the UEFI shell (stale
  boot device path). The runner's per-run VARS copy is correct; any
  hand-run QEMU must copy fresh VARS.
- **QEMU 6.2 `-cpu` quirk**: non-`host` models (`qemu64`,
  `Skylake-Server`, `host,-vmx`) did not enumerate the `fat:rw:` ESP
  as a boot device on this build; only bare `-cpu host` boots — which
  the K-Intel block specifies anyway.
- **Staging-shape note**: debug `vmm_smoke` exceeds the declared
  `stage_span 3888..3947` (demand 405 vs 59); the authored carrier is
  release-shaped (`--release` → demand exactly 59). The bound worked
  as designed.

## Reproduce

```
sudo -n apt-get update && sudo -n apt-get install -y qemu-system-x86 ovmf mtools \
  bison flex bc rsync cpio unzip file libelf-dev
sudo -n chmod 666 /dev/kvm
tools/linux-guest/build.sh --jobs 8
tools/run-qemu-linux-kvm.sh --hypervisor-probe --vendor intel      # E2 PASS
tools/run-qemu-linux-kvm.sh --userland-kv-smoke --vendor intel --run-timeout 300   # E3: KV-U-1
tools/run-qemu-linux-kvm.sh --linux-guest-carrier --vendor intel --release --run-timeout 240  # E4: same wall
# TCG control of the carrier disk (re-copy fresh OVMF VARS first):
qemu-system-x86_64 -m 512M -serial stdio -no-reboot -no-shutdown \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=target/ovmf/OVMF_VARS-linux-kvm.fd \
  -drive format=raw,file=fat:rw:$PWD/target/esp -display none -accel tcg -cpu max -smp 4
```
