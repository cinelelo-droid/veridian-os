# r41-k — the silicon columns (Phase 41): the two-vendor run-ready record

**Class: K/HW-pending (user-provisioned silicon — DQ-RM-6's owner
answer: the user).** Nothing in this file is evidence. It is the
run-ready record the park doctrine requires (P41-R1 — the
P39-R1/P38-R1/P37-R1/P36-R1/P32-R8 shape carried): when the boxes
exist, these legs execute as the phase's silicon-columns evidence
without re-planning, every leg's kernel prerequisite re-named at the
surviving post-removal mechanism. Serial logs + `.cmd.txt` sidecars
land in `kernel/logs/r41-k/` (force-add — `*.log` is gitignored);
this lane's own sidecar is
`kernel/logs/solo-integration/r41-4-silicon.cmd.txt`. Final form at
lane **41.4 — DQ-41-4(a): one r41-k file with two named vendor
columns** (rather than per-vendor files or a verbatim single-column
carry-over):

- **AMD column** — `kernel/logs/r39-k/NOTES.md`'s inventory promoted
  verbatim at head `6a7c5f7`: **K-1..K-5** (+ the A-29-1 full
  traversal `Cpuid→Io→Msr→Msr→Npf→Halt`, the §9.5 currency pin, the
  F-22-9 wrapper table), **31-K1..31-K6** recorded closed-as-moot —
  never re-parked (P41-R5; the DQ-39-9(a) verdicts are never
  re-litigated), the re-pointed set — **32-K1..32-K5**,
  **33-K1..33-K3**, **34-K1**, **35-K1**, **36-K1**, **38-K-1** at
  their 39.8 re-pointed shapes (the DQ-39-9(a) disposition table is
  carried verbatim below), the unchanged mechanism legs —
  **38-K-2**, **36-K2**/**36-K3**/**36-K4**, **37-K1**/**37-K2**,
  **K-36-1**/**K-36-2**, **38-K-3**/**38-K-4** — and Phase-39's own
  **39-K-1..39-K-5**; plus **I.3B-AMD**, the AMD half of the
  roadmap's 41.4 I.3B re-attempt authored at this lane. Each leg's
  kernel prerequisite is the re-named one at the surviving
  post-removal mechanism — the r39-k carrier notes carry those names
  and are unchanged here; the roster below re-names them once more
  per leg.
- **Intel column** — the authored K-Intel set: the roadmap's 41.1
  legs verbatim (**KI-1** the bare-payload shape under VMX, **KI-2**
  the domain-side `tools/linux-guest` `/init` form under VMX — the
  in-kernel linux-guest consumer is gone at 39.4, so the carrier is
  the domain-side machinery, **KI-3** EPT identity-DMA + VT-d attach
  `intremap=1` on a newer QEMU), **KI-4** the cross-CPU `vmclear`
  doorbell (the R0_5 §9.6 `last_cpu` deferral verbatim), **KI-5**
  the VMX run-gate's typed refusal observed and **KI-6** the
  exit-matrix traversal mirroring K-2 keyed to the 41.2 decode table
  (the mechanism-level twins the 41.1 census maps), and **KI-7** the
  Intel half of the I.3B re-attempt. Every Intel leg carries trigger
  + carrier + verdict family + the provisioning gate verbatim:
  **"not run — gated on Intel silicon"** (nested-VMX KVM in a cloud
  instance or rented bare-metal Intel; logistics owner = the user —
  DQ-RM-6).
- **HW columns** — the r38-hw campaign (**38-HW-1..38-HW-4**)
  promoted verbatim into **HW-AMD**; **HW-Intel** names the roadmap's
  41.1 hardware halves (**HWI-1** EPT identity-DMA on real Intel
  silicon, **HWI-2** VT-d attach `intremap=1` on real VT-d).

The re-point doctrine is **P41-R5 verbatim**: the record assigns
every parked leg to its named vendor column; a leg whose subject
genuinely has no Intel twin records `no vendor twin — <reason>`,
never invents one; a leg that can only ever run on one vendor is
named single-vendor, never silently dropped. The roster below names
every leg's column disposition — zero silent drops vs the r39-k set.

## The column roster — every leg named, zero silent drops (P41-R5)

Every r39-k leg named; the Intel twin column records the authored
twin's leg id, the carrier it rides, or `no vendor twin — <reason>`
verbatim. Vendor-neutral mechanism legs whose only vendor-typed
input is the running guest ride the K-Intel carrier they name. The
moot set is recorded verbatim and never re-parked. `S` = single-vendor
by subject; `N` = vendor-neutral mechanism (twin rides the named
carrier).

| Leg | Class | Kernel prerequisite (post-removal mechanism) | Intel twin / disposition |
| --- | --- | --- | --- |
| **K-1** — the refusal leg re-run under KVM (gate must NOT fire) | K-AMD | `svm::ensure_bsp_host_svm` + `svm_vcpu_run`'s capability gates (`np`/`nrips` → `MissingCapability`, P29-R5's no-shadow-paging rule) | **KI-5** — the VMX arm's typed refusal is the expected verdict there; both legs probe their vendor's run-gate posture on real silicon |
| **K-2** — real `vmrun` exit matrix under a controlled guest | K-AMD | `svm_exitcode_to_vmexit` + `VmExit` + `SvmExitRecord` (vm.rs) + the SVM vmrun arm | **KI-6** — the traversal mirrored under VMX, keyed to `vmx_exit_reason_to_vmexit`'s expected table |
| **A-29-1** — the full traversal `Cpuid→Io→Msr→Msr→Npf→Halt` | K-AMD | the `VmExit` traversal set (K-2's carrier) | **KI-6** — the same traversal through the VMX alphabet |
| **K-3** — host-tick `ExternalInterrupt` preemption (DQ-29-8) | K-AMD | `set_intr_intercepts` MISC2 INTR + `VmExit::ExternalInterrupt` | **no vendor twin — PG-41-1-10: no VMX external-interrupt exiting is armed (INTR is never asked for, never delivered); the census names the divergence, it is not a defect — named **single-vendor** |
| **K-4** — live pause/teardown on a Vm that actually ran | K-AMD | `VcpuObject::detach` (the Svm arm) + ASID retire + the §9 teardown machinery | **KI-4** — the §9 teardown arm on VMX (`vmclear` + detach + the remote-call doorbell; PG-41-1-14/16's divergences named inside it) |
| **K-5** — bulk-map live-map sanity under KVM timing | K-AMD | `gmem_map_iomem` → `Npt::map_range_4k`/`map_leaf` (the bulk-map machinery) | rides **KI-1**'s carrier — vendor-neutral mechanism (N); the EPT second-level arm is the twin's subject |
| **§9.5** — per-vCPU currency cleanliness across pause/resume | K-AMD | `last_cpu`/`ever_entered` currency records (the §9.5 fields) | **KI-4** — the same currency reads on the VMX arm |
| **F-22-9** — `libveridian` wrapper coverage table | K-AMD | `libveridian` wrappers — a coverage census, not a silicon subject | vendor-neutral table (N) — rides whichever silicon column executes first; not a vendor leg |
| **31-K1..31-K6** | closed-as-moot | — (the subjects were the deleted in-kernel linux-guest model stack) | **closed-as-moot — ORPHANED (DQ-39-9(a)) — never re-parked; no twin authored** |
| **32-K1..32-K5** — the Phase-32 exit-criteria set | K-AMD (re-pointed at 39.8 — carrier changes) | `handoff.rs` + the vmm claim surface + `SYS_DEVICE_CLAIM`/`SYS_DMA_ATTACH_DEVICE` (the claim/release/drain machinery the subject survives on) | ride **KI-1**'s bare-payload carrier (N) — the claim machinery is vendor-neutral |
| **33-K1..33-K3** — the driver-grade surface | K-AMD (re-pointed at 39.8 — subject re-formed) | the claim + vmm surface driven by `tools/linux-guest` (the 38-K-2 carrier) | ride **KI-2**'s domain-side carrier (N) |
| **34-K1** — the LDD `net` provider / N1 frame-service contract | K-AMD (re-pointed at 39.8) | the `net` provider surface (the surviving LDD machinery) | rides **KI-2**'s carrier (N) |
| **35-K1** — lifecycle under live services | K-AMD (re-pointed at 39.8) | `SYS_DMA_DOMAIN_QUIESCE` + the claim-drain lifecycle chain (the P35 mechanism) | rides **KI-2**'s carrier (N) |
| **36-K1** — the roadmap's Phase-36 guest legs | K-AMD (re-pointed at 39.8) | the claim + vmm surface under the domain-side guest | rides **KI-1**/**KI-2**'s carriers (N) |
| **K-36-1** — resident kick interrupts an in-flight `vmrun` | K-AMD | `send_vcpu_kick_ipi`/`VCPU_KICK_IPI_VECTOR` + the kick fold | **no vendor twin — PG-41-1-15: the resident-kick producer is SVM-shaped; the VMX path has no kick producer (an IPI can still fold any pending exit) — named **single-vendor** |
| **K-36-2** — kick-under-load ordering | K-AMD | `send_vcpu_kick_ipi` + the fold discipline | **no vendor twin — PG-41-1-15: same named reason as K-36-1 — named **single-vendor** |
| **36-K2** — MSI/MSI-X delivery on real silicon | K-AMD | `SYS_INTERRUPT_MSI_BIND` + `SYS_DEVICE_CFG` msix-mc (the authored delivery machinery) | rides **KI-2**'s carrier (N) — the guest-driver MSI-X surface is vendor-neutral |
| **36-K3** — authored IRTEs under `intremap` on real VT-d | K-AMD→HW | the authored IRTE machinery (`SYS_INTERRUPT_MSI_BIND` + the VT-d IRTE program) | **HWI-2** — authored IRTEs are Intel-native (VT-d); the twin runs on the HW-Intel box |
| **36-K4** — INTx authored-trigger on a real APIC | K-AMD→HW | the authored RTE machinery (`rte=authored` + the ioapic authored legs) | the same authored-INTx leg on the HW-Intel box (vendor-neutral APIC subject) — rides whichever silicon arrives first, named there |
| **37-K1** — the contended fault-drain storm | K-AMD | the `[P37-FAULT]`/GETFAULT/drain-stats fault arc | rides **KI-2**'s carrier (N) — fault/drain machinery is vendor-neutral |
| **37-K2** — the domain-overlap storm | K-AMD | the same fault arc + domain machinery | rides **KI-2**'s carrier (N) |
| **38-K-1** — `virtio_gpu`/`virtio_input` → Buildroot framebuffer console | K-AMD (re-pointed at 39.8) | the `pt gpu`/`pt inp` machinery + the domain-side image | rides **KI-2**'s carrier (N) |
| **38-K-2** — the apps-layer run on the `tools/linux-guest` image | K-AMD | `tools/linux-guest` + `vmm_smoke` (already domain-side) | **KI-2** — the domain-side `/init` under VMX is the literal twin |
| **38-K-3** — MSI-X through the GPU's table on real silicon | K-AMD→HW | the authored MSI-X machinery on a GPU-class device | the HW-Intel box's real device (vendor-neutral subject — needs a GPU on the Intel box); named there |
| **38-K-4** — the 2 MiB/1 GiB PS-leaf path under a running guest | K-AMD | `Npt::map_leaf`/`unmap_leaf`/`translate` + `GmemMapping.granule_bits` | rides **KI-1**/**KI-2**'s carriers — the `Ept` leaf arm is the twin's subject (`ept_perms_for` + the EPT leaf machinery) |
| **39-K-1..39-K-5** — the lifecycle fault-injection campaign's live half | K-AMD | the lifecycle fault machinery (`[P35-DRAIN]`/`[P35-PROBE]`/the claim-generation lattice/Quiescing+fault interleave) | ride **KI-2**'s carrier (N) — the lifecycle machinery is vendor-neutral |
| **I.3B-AMD** — the I.3B re-attempt's AMD half (authored at 41.4) | K-AMD (multi-AP) | the R0_10 §6 (d)-row surface + the §9 teardown machinery | **KI-7** — the Intel column's separately-named half (the roadmap's verbatim "re-attempted on both vendors") |
| **KI-1..KI-7** | K-Intel | the VMX mechanism the 41.1 census/41.2 decode named | the authored column below |
| **38-HW-1..38-HW-4** | HW-AMD | the RX-7600 campaign's claim/reset surfaces | **HWI-1**/**HWI-2** — the roadmap's 41.1 hardware halves named in the HW-Intel column |

Counts: **AMD column — 42 legs** (36 active + 6 closed-as-moot);
**Intel column — 7 legs**; **HW-AMD — 4 legs**; **HW-Intel — 2 legs**. No-vendor-twin records: **K-3**, **K-36-1**, **K-36-2**
(verbatim `no vendor twin — <reason>` per P41-R5) — the
no-vendor-twin three are the named **single-vendor** legs;
**31-K1..31-K6** are closed-as-moot — recorded verbatim, never
re-parked.

## The Intel provisioning gate — verbatim

Every K-Intel leg below carries this gate verbatim:

> **not run — gated on Intel silicon** (nested-VMX KVM in a cloud
> instance or rented bare-metal Intel; logistics owner = the user —
> DQ-RM-6).

The Intel box's capability probe (the twin of the AMD gate's
cpuinfo block — the box must answer all of):

```text
test -e /dev/kvm
grep -m1 '^flags' /proc/cpuinfo | grep -qw vmx
cat /sys/module/kvm_intel/parameters/nested   # must print 1 (or Y)
```

(Nested VMX is what exposes vmx to the guest on a cloud instance;
a rented bare-metal Intel box exposes vmx natively and needs no
nested bit — the `nested` check applies to the nested-VMX carrier
only.)

## AMD column — the r39-k inventory promoted verbatim

The inventory below is `kernel/logs/r39-k/NOTES.md` verbatim —
headers, bodies, launch blocks, conventions, open items, carries —
spliced whole under this column banner. Its `kernel/logs/r3N-k/`
path references are the legs' own historical text and stay verbatim
(the DQ-39-9(a) disposition table and the DQ-29-1 AMD gate are part
of the carried record). **I.3B-AMD** — this lane's one authored AMD
leg — follows the Phase-39 legs.

## The 39.4 removal's effect on the carried inventory — DQ-39-9(a)

Phase 39.4 (**THE REMOVAL**, head `720ca22`) deleted the in-kernel
device-model set — `guest_control/`, the `linux-guest-*` /
`hypervisor-smoke` / `linux-guest-embedded-payload` features, the
svm.rs/vmx.rs in-kernel model regions (UART/CMOS/PCI-CF8/ACPI-PM/MTRR
+ the embedded bzImage payload) — and shrunk the hypervisor files to
R0_5 mechanism. Every K leg below whose *subject* was the deleted
in-kernel machinery, or whose *carrier* was the dead
`tools/run-qemu-linux-kvm.sh --linux-guest-smoke` /
`hypervisor-linux-smoke` profile, is dispositioned per DQ-39-9(a) —
**re-pointed at the domain-side equivalent where one exists, or
closed-as-moot where none does** — never silently dropped:

| Carried leg | 39.4 disposition |
| --- | --- |
| **31-K1..31-K6** (hvc0 console path, vsock connect/HELLO/reset, CF8/CFC enum, Npf-histogram gate) | **ORPHANED — closed-as-moot.** Every leg's subject was the in-kernel linux-guest model stack (the virtio-console model live in vmm_smoke's `linux-guest-smoke` mode, the embedded bzImage payload, the P31-R2 intercept program). No domain-side equivalent exists: the domain-side boot story is `tools/linux-guest` + `vmm_smoke/src/boot/` — the 38-K-2 form — and none of 31-K*'s legs map to it (they measure the deleted intercept machinery, not a domain surface). Recorded closed verbatim, not dropped. |
| **32-K1..32-K5** (the Phase-32 exit set) | **RE-POINTED — carrier changes.** The legs' subject (claim → real vmrun on a passed-through e1000 with authored caps) survives verbatim — the mechanism lives in `handoff.rs` + the vmm (Ring-0 device models were never part of it). Carrier: the phase-39 launch block below (r30-k carrier, the pt/ptvblk initramfs of `tools/run-r39-6-tcg.sh`'s build) — the linux-guest-smoke consumer profile is gone; the legs' own `-machine q35 -device intel-iommu` block is unchanged. |
| **33-K1..33-K3**, **34-K1**, **35-K1**, **36-K1**, **38-K-1** | **RE-POINTED — subject re-formed.** These legs ran a stock Linux guest against the in-kernel model surface. Under the domain-side doctrine the equivalent is: a Buildroot/`tools/linux-guest` image driven through the surviving claim + vmm surface (the 38-K-2 carrier) observing the same verdicts where a domain-side analogue exists (blk chain, e1000 probe, lifecycle under live services). Where a leg named an in-kernel model detail with no domain-side twin, the leg keeps its 38.4 text and records the orphaning honestly — the K run reports both readings verbatim. |
| **38-K-2** (apps-layer on `tools/linux-guest`) | **UNCHANGED** — already domain-side (the image recipe survived 39.4 verbatim — `tools/linux-guest/` kept). |
| **38-K-3/38-K-4**, **36-K2..4**, **37-K1/2**, **K-1..5**, **K-36-1/2** | **UNCHANGED** — subjects are mechanism/silicon legs (MSI/INTx delivery, authored IRTEs, fault storms, SVM exit matrices) — never dependent on the removed models. |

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

## The runner shape

The carried legs keep their r31-k carriers: the `linux-guest-smoke`
profile of `tools/run-qemu-linux-kvm.sh` for 31-K1..31-K6 (and the
guest-observing halves of 34-K1/35-K1/36-K1), and the r30-k launch
block (carried verbatim below) for K-1..K-5. The Phase-33 through
Phase-38 pt legs ride the **same carrier with the phase's runner
delta**: the TCG runner this delta parallels is
`tools/run-r38-2-tcg.sh` (**in flight at branch time** — the 38.2
ptgpu milestone's runner, absent when this record was written; the
r35-runner lineage copied with the phase's marker set — the carried
per-posture `P33-CHAIN` chains, the Phase-36 MSI program's markers
(`pt msi e1000/vblk` bind → `IRTE authored …
index … vector …` → `bound addr=… data=…` → `ack re-armed` → the
authored-cap writes (`verdict=MsiProgrammed` / `MsixMcForwarded`) →
the real MSI-X table write through the claim's IoMem (`msix table[1]
wrote … readback=…`) → the bounded door write (`SYS_DEVICE_CFG: msix
mc …` + `msix arm mc=… readback=…`) → `doorbell` → the `pt msi
observed badges=` floor verdict) and the Phase-37 fault arc's
markers (`pt fault domain cptr=…` → `dma_map` ×2 → the capless
preattach arm + `pt fault preattach none` none-verdict →
`attach=Ok` → `pt fault armed bogus=…` → the `[P37-FAULT]`
delivered/quarantine/lifecycle/drain journal →
`pt fault recorded reason=… iova=… id=…` → `pt fault refault …` →
`pt fault quiesce refused`/`settle quiesce refused` →
`p37_verdict=`) — **plus this phase's `pt gpu …`/`pt inp …`
family**: the GPU claim arc over record id 0x2000
(virtio-gpu-pci@addr=4.0 — the 256 MiB `max_hostmem` window
chunk-minted 128 × 2 MiB under A-38-1's {12,21,30} granule and DDENV
v2 occupancy, the `0x30` ROM probe authoring its option-ROM window
with decode-enable held CLEAR) and the input pair
(0x2800/0x3000 — virtio-keyboard-pci@5.0, virtio-tablet-pci@6.0);
the exact marker spellings are the 38.2 milestone's own when it
lands — recorded verbatim, never fabricated); both `intremap`
postures, N per convention). The INTx-authored legs' TCG carrier is
`tools/run-r36-5-tcg.sh` (the r35 runner with the `pt ioapic authored
…` leg set + the `[P36-ISO]`/`rte=authored(…)` journal captures). The
kick legs' TCG carrier is `tools/run-r36-1-tcg.sh` — initramfs
`{ vmm_smoke.elf }` only, no pt features (its own block below); under
KVM the parked-kick legs stay valid verbatim and the resident legs
open once real `vmrun`s run. The `run-qemu-linux-kvm.sh` KVM posture
(which defaults `-machine pc` — no DMAR → no endpoint records → no
claim surface — and carries no intel-iommu device and no pt
initramfs) gains, verbatim:

```text
-machine q35                                     # the DMAR-capable chipset (stock default `pc` has none)
-device intel-iommu,intremap={on|off}            # the DMAR the endpoint records come from; per the
                                                 # 25.11 rule `dma-translation` exists only on QEMU
                                                 # ≥7.x — probe `-device intel-iommu,help` on the box
                                                 # and prepend `dma-translation=on,` only if listed
                                                 # (this box's 6.2 lacks it; the TCG leg passed
                                                 # intremap only). Run both postures; label each log
                                                 # (IR-absent)/(IR-on) per P32-R8.
-netdev user,id=n0 -device e1000e,netdev=n0,addr=2.0
                                                 # the e1000 pinned at 00:02.0 — DMAR-joined record
                                                 # id 0x1000, the claim target (P32-R2/DQ-32-3)
-drive file=<blk.img>,if=none,id=testdrv,format=raw
-device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on,addr=3.0
                                                 # NEW at 33.4 — rides in BOTH profiles: the virtio-blk
                                                 # endpoint gives the DMAR its type-1 scope and authors
                                                 # the 0x1800 record the ptvblk variant claims
-device virtio-gpu-pci,addr=4.0 -device virtio-keyboard-pci,addr=5.0 -device virtio-tablet-pci,addr=6.0
                                                 # NEW at 38 — ptgpu profile only (drop these three
                                                 # under pt/ptvblk): the endpoints author the
                                                 # 0x2000/0x2800/0x3000 records the ptgpu variant
                                                 # claims; the GPU's 256 MiB max_hostmem window is
                                                 # the chunk-mint surface (128 × 2 MiB caps, DDENV
                                                 # v2) + the 0x30 ROM row; `-display none` stays on
                                                 # mechanism boots — the display legs (38-K-1) drop
                                                 # it for a real backend on the box
initramfs.tar: vmm_smoke.elf + e1000_claim_stub.elf (+ virtio_blk_driver.elf under ptvblk)
                                                 # the stub rides so the second claim resolves
                                                 # DEVICE_CLAIMED verbatim (P32-R7 — the 32.4 lane
                                                 # call, kept); under ptvblk the staged
                                                 # virtio_blk_driver's identical 0x1800 request
                                                 # resolves DEVICE_CLAIMED verbatim — blk evidence
                                                 # absent in that profile only (DQ-33-5(b))
init: --features pt | --features ptvblk | --features ptgpu
                                                 # DQ-32-9 — `pt` arms the vmm spec's e1000 request
                                                 # (id=0x1000, EXCLUSIVE — the grown claim window is
                                                 # slots 40..110: 68 per-page IoMem caps + irq@108 +
                                                 # dma@109 + handle@110; the pt spec band relocated
                                                 # to 112..119 at 33.4); `ptvblk` (= ["pt"]) adds the
                                                 # vmm's third request (id=0x1800, base_slot 120) and
                                                 # stages virtio_blk_driver.elf — every non-pt
                                                 # profile stays byte-identical. CHANGED at 34 —
                                                 # the attach now lands: under ptvblk+IR-on the vmm's
                                                 # attach door runs release(2→blocked) → attach
                                                 # (blocked→3) → `pt vblk attach=Ok` → `detach=Ok`
                                                 # (34.3, `kernel/logs/r34-3/`). CHANGED at 35 —
                                                 # the attach lands THROUGH THE DRAIN on the live
                                                 # fixture: the gen-1 claim drives the PHASE4-held
                                                 # binding live (`pt vblk live map`/`live armed`),
                                                 # the choreo anchor-revokes it, and gen-2's
                                                 # attach runs `[P35-DRAIN] … disarmed=true
                                                 # revoked=1 probe=true` → `attach=Ok` →
                                                 # `[P35-QUIESCE]` → `quiesce=Ok` → `detach=Ok`
                                                 # (35.3, `kernel/logs/r35-3/` — the milestone).
                                                 # CHANGED at 36 — the ptvblk leg also drives the vmm
                                                 # MSI program (post-teardown pre-choreo): e1000
                                                 # index-0 + vblk index-1 binds → `ack re-armed` →
                                                 # authored-cap writes → the real MSI-X table write
                                                 # via the claim's IoMem → the bounded msix-mc arm →
                                                 # `doorbell` → `pt msi observed badges=` floor; and
                                                 # `pt ioapic authored …` legs program authored RTEs
                                                 # CHANGED at 37 — the ptvblk leg also drives the
                                                 # fault arc on its own gen-2 domain (cptr 127):
                                                 # mint → dma_map ×2 → preattach edge cell →
                                                 # attach=Ok → bogus-IOVA queue arm → doorbell →
                                                 # FRCD → GETFAULT typed record → refault +
                                                 # quiesce-refused edge cells (37.2,
                                                 # `kernel/logs/r37-2/` — the milestone).
                                                 # CHANGED at 38 — A-38-1: the mint is
                                                 # chunk-granular (size_bits ∈ {12,21,30} only —
                                                 # a 256 MiB aligned window mints 128 × 2 MiB
                                                 # caps, never a size_bits=28 object; the
                                                 # e1000/vblk windows stay per-page
                                                 # byte-identical under the P38-R3 floor); DDENV
                                                 # v2 occupancy counts chunks
                                                 # (`DdenvMmio.chunk_count` — v1 readers refuse
                                                 # by version compare); `MAX_CLAIM_IOMEM_MINTS`
                                                 # =192, `MAX_DEVICE_BINDINGS`=256; the `0x30`
                                                 # ROM probe authors the option-ROM window
                                                 # with decode-enable held CLEAR; PS-bit
                                                 # leaves (PD 2 MiB / PDPTE 1 GiB) install
                                                 # where gpa AND phys leaf-align, typed
                                                 # `InvalidGpa` otherwise. `ptgpu` (= ["pt"],
                                                 # 38.2 in flight) adds the vmm's
                                                 # 0x2000/0x2800/0x3000 requests at base_slots
                                                 # ≥128 under a re-declared VMM_CLAIM_SPAN —
                                                 # the `pt gpu …`/`pt inp …` marker family is
                                                 # the TCG mechanism the silicon leg re-proves.
                                                 # `r38-k` destinations for the phase's own
                                                 # logs; `vmm_smoke` reconciliations pending
                                                 # at 38.2 (`MAX_CLAIM_WINDOWS`=72 under-
                                                 # covers the kernel's 192 bound; `pt_leg`'s
                                                 # `w.len/4096` per-page expansion pre-dates
                                                 # the chunk mint).
kernel features: r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm
                                                 # the TCG leg's set verbatim
```

The `run-qemu-linux-kvm.sh` `[GATE]` np/nrips probe (its
linux-guest-smoke precondition: `hypervisor`-feature boot →
`[HYP] probe complete` → `np=true`/`nrips=true` greps) rides first —
the same bound that makes these legs K-only. (The r30-k block below
derives from `tools/run-r30-6-tcg.sh` with the accel/cpu/smp swap —
the TCG runner this phase's delta parallels is
`tools/run-r38-2-tcg.sh`.) `-smp 4` stays the stock
KVM posture (K-3 wants host ticks in flight; the TCG pt runner's
`-smp 1` pin is a TCG limit, not a K limit). `-D <log>.qemu -d
int,cpu_reset` stays — the QEMU-side trace the stock script carries.

Exact build + launch block for the pt legs — executable-shaped, "not
evidence":

```bash
set -euo pipefail
cd <repo>                       # this tree, lane branch or its merge

cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release
cargo build -p veridian-kernel --target x86_64-unknown-none --release \
    --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm

RUSTFLAGS_INIT='-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_INIT" cargo build -p init --target x86_64-unknown-none --release \
    --features pt          # or: --features ptvblk — the DQ-33-5(b) variant
                           # (vmm claims 0x1800 too; virtio_blk_driver staged,
                           # its identical request resolves DEVICE_CLAIMED)

RUSTFLAGS_AGENT='-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_AGENT" cargo build -p vmm_smoke --target x86_64-unknown-none --release
RUSTFLAGS="$RUSTFLAGS_AGENT" cargo build -p e1000_claim_stub --target x86_64-unknown-none --release
RUSTFLAGS="$RUSTFLAGS_AGENT" cargo build -p virtio-blk-driver --target x86_64-unknown-none --release   # ptvblk only

# Stage the ESP + initramfs (r30-k layout; the pt pair in initramfs):
esp=target/esp-k
mkdir -p "$esp/EFI/BOOT" "$esp/EFI/veridian" target/r38-k-stage
objcopy="$(find "$(rustc --print sysroot)/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
"$objcopy" -O binary \
    target/x86_64-unknown-none/release/veridian-kernel \
    target/x86_64-unknown-none/release/veridian-kernel.bin
cp target/x86_64-unknown-uefi/release/veridian-bootloader.efi "$esp/EFI/BOOT/BOOTX64.EFI"
cp target/x86_64-unknown-none/release/veridian-kernel.bin    "$esp/EFI/veridian/kernel.bin"
cp target/x86_64-unknown-none/release/init                   "$esp/EFI/veridian/init.elf"
cp target/x86_64-unknown-none/release/vmm_smoke              target/r38-k-stage/vmm_smoke.elf
cp target/x86_64-unknown-none/release/e1000_claim_stub       target/r38-k-stage/e1000_claim_stub.elf
cp target/x86_64-unknown-none/release/virtio-blk-driver      target/r38-k-stage/virtio_blk_driver.elf   # ptvblk only
(cd target/r38-k-stage && tar --format=ustar -cf ../esp-k/EFI/veridian/initramfs.tar \
    vmm_smoke.elf e1000_claim_stub.elf virtio_blk_driver.elf)   # drop the last entry under `pt`

# Probe the box's QEMU for the intel-iommu dma-translation property
# (the 25.11 rule — pass it only if the help output lists it):
iommu_props="intremap=on"   # or intremap=off — run both postures
if qemu-system-x86_64 -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    iommu_props="dma-translation=on,$iommu_props"
fi

mkdir -p kernel/logs/r38-k
cp /usr/share/OVMF/OVMF_VARS_4M.fd kernel/logs/r38-k/OVMF_VARS.fd   # 4M pair preferred
qemu-system-x86_64 \
    -accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save \
    -machine q35 -m 256 -smp 4 \
    -device "intel-iommu,$iommu_props" \
    -netdev user,id=n0 -device e1000e,netdev=n0,addr=2.0 \
    -drive file=<blk.img>,if=none,id=testdrv,format=raw \
    -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on,addr=3.0 \
    -serial stdio -no-reboot -no-shutdown -display none \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
    -drive if=pflash,format=raw,file=kernel/logs/r38-k/OVMF_VARS.fd \
    -drive format=raw,file=fat:rw:target/esp-k \
    -D kernel/logs/r38-k/r38-k-kvm.log.qemu -d int,cpu_reset \
    2>&1 | tee kernel/logs/r38-k/r38-k-kvm.log
```

One boot produces the leg evidence below in order (the pt claim lands
at domain spawn; the extended payload's program carries the 32-K legs
inside the run loop; `pt_leg`'s door legs + the GCP-6 choreo close the
boot). The carried legs' invocations reference the r30-k launch block;
it is carried verbatim here so the record stays self-contained; the
36.4 MSI program legs ride post-teardown pre-choreo on the same
ptvblk boot, and the kick legs' own block below carries the
vmm-only profile. The r30-k..r36-k log destinations stay as written
— under the phase-38 evidence step a copy also lands in
`kernel/logs/r38-k/`; record whichever the box produces.

<details><summary><b>r30-k runner block (verbatim carry)</b></summary>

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

</details>

The kick legs' own carrier — the 36.1 block verbatim (vmm-only
initramfs; `tools/run-r36-1-tcg.sh` is its TCG base — write
`tools/run-r38-k-kvm.sh` from it with the accel/cpu/smp swap, or run
this directly):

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

esp=target/esp-k
mkdir -p "$esp/EFI/BOOT" "$esp/EFI/veridian" target/r38-k-stage
objcopy="$(find "$(rustc --print sysroot)/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
"$objcopy" -O binary \
    target/x86_64-unknown-none/release/veridian-kernel \
    target/x86_64-unknown-none/release/veridian-kernel.bin
cp target/x86_64-unknown-uefi/release/veridian-bootloader.efi "$esp/EFI/BOOT/BOOTX64.EFI"
cp target/x86_64-unknown-none/release/veridian-kernel.bin    "$esp/EFI/veridian/kernel.bin"
cp target/x86_64-unknown-none/release/init                   "$esp/EFI/veridian/init.elf"
cp target/x86_64-unknown-none/release/vmm_smoke              target/r38-k-stage/vmm_smoke.elf
(cd target/r38-k-stage && tar --format=ustar -cf ../esp-k/EFI/veridian/initramfs.tar vmm_smoke.elf)

mkdir -p kernel/logs/r38-k
cp /usr/share/OVMF/OVMF_VARS_4M.fd kernel/logs/r38-k/OVMF_VARS.fd
qemu-system-x86_64 \
    -accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save \
    -machine q35 -m 256 -smp 4 \
    -serial stdio -no-reboot -no-shutdown -display none \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
    -drive if=pflash,format=raw,file=kernel/logs/r38-k/OVMF_VARS.fd \
    -drive format=raw,file=fat:rw:target/esp-k \
    2>&1 | tee kernel/logs/r38-k/r38-k-kvm.log
```

`-smp 4` is the `run-qemu-linux-kvm.sh` posture — for the resident
legs it matters doubly: a second host core is where the kicker thread
runs while cpu0 sits inside `vmrun`.

## The carried r30-k/r31-k legs (verbatim carries — deltas noted per leg)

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

**31.9 delta:** none — carried verbatim. (31.8's
`MAX_IO_INTERCEPTS` 16→64 only widens headroom; K-1 arms the same
small intercept set.)

**32.5 delta:** under the `pt` profile the claim lands at spawn and
the pt door legs run after the run loop — the gate expectation is
unchanged (NRIPS present → `vcpu_run[0] exit=` lands). The pt-armed
intercept set (below, 32-K1) is additive to the run's armed program;
`MAX_IO_INTERCEPTS=64` stands as already recorded (31.8).

**33.5 delta:** none — carried verbatim. (The grown claim set +
the optional ptvblk second claim change what the vmm owns, not the
NRIPS gate; under `ptvblk` the vmm additionally holds the vblk claim
— the refusal-leg expectation is unchanged.)

**34.5 delta:** none — carried verbatim. (The vblk claim's door now
completes — `attach=Ok` under ptvblk+IR-on, the 34.3 milestone — but
the NRIPS gate is upstream of every DMA leg; the refusal-leg
expectation is unchanged.)

**35.5 delta:** none — carried verbatim. (The drain/quiesce arms are
downstream of the NRIPS gate; the refusal-leg expectation is
unchanged.)

**36.7 delta:** none — carried verbatim. (The kick door is
downstream of the NRIPS gate — a refused run never reaches the
kick surface; the refusal-leg expectation is unchanged.)

**37.4 delta:** none — carried verbatim. (The containment
machinery is downstream of the NRIPS gate — a refused run never
reaches the fault surface; the refusal-leg expectation is
unchanged.)

**38.4 delta:** none — carried verbatim. (The claim mint's
granule is downstream of the NRIPS gate; the refusal-leg
expectation is unchanged.)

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

**31.9 delta:** none — carried verbatim.

**32.5 delta:** the pt-armed profile adds the 32-K intercept program
(`0xCF8`/`0xCFC`, the logged port, the EOI MSR `0x80B`) to the armed
set — exits on those ports are the pt legs below, not matrix noise.
The extended payload keeps the Phase-29 exit program as its prefix
(32-K1 names it), so the traversal stays observable on the same boot;
`blob.bin` itself stays byte-pinned by `r29_4` — the pt variant is a
second checked-in file, never an in-place mutation.

**33.5 delta:** none — carried verbatim. (The curated cfg shadow
changes what the guest *reads* at `0xCF8`/`0xCFC` — the excised cap
chain — not the exit program's shape; the traversal prefix stands.)

**34.5 delta:** none — carried verbatim.

**35.5 delta:** none — carried verbatim.

**36.7 delta:** the exit-class table gained a row —
`VCPU_RUN_EXIT_KICK`=16 appended after `UNKNOWN`=15 (A-36-1).
A `Kick` row in the traversal stream is the kick surface doing
its job — it is a NAMED exit (the F-29-06 gate's `exit !=
VCPU_RUN_EXIT_UNKNOWN` accepts it), not a traversal break; the
pinned sequence itself is unchanged — record a KICK between legs
verbatim when a kick was in flight, never promoted.

**37.4 delta:** none — carried verbatim. (The exit-class table
gained no row this phase — `VCPU_RUN_EXIT_KICK`=16 stays the last
named class; a faulted *domain* is a DMA-lifecycle state, not a vcpu
exit class.)

**38.4 delta:** none — carried verbatim. (The exit-class table
gained no row this phase; a ptgpu device's NPFs are IoMem-leaf
behavior, not a new exit class.)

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

**31.9 delta:** none — carried verbatim.

**32.5 delta:** none — carried verbatim. (The bound e1000 line's
hardware IRQs are guest-directed deliveries through the bound
notification, not this leg's host-tick class — a stray
`EXTERNAL_INTERRUPT` carrying the e1000's host-side vector is still
recorded verbatim per the pin, not promoted.)

**33.5 delta:** none — carried verbatim. (The vblk line under
`ptvblk` is the same class note — a stray `EXTERNAL_INTERRUPT`
carrying its host-side vector is recorded verbatim, not promoted.)

**34.5 delta:** none — carried verbatim. (The vblk attach landing
changes the device's DMA domain, not the host-tick exit class — the
pin stands.)

**35.5 delta:** none — carried verbatim. (The drain changes the vblk
binding's lifecycle, not the host-tick exit class — the pin stands.)

**36.7 delta:** the kick IPI adds a second host-side vector to
the same recorded-verbatim class as the e1000 note — vector 254
(`VCPU_KICK_IPI_VECTOR`) is posted at the resident cpu by
`SYS_VCPU_KICK`; a stray `EXTERNAL_INTERRUPT` carrying 254 on the
box is recorded verbatim per the pin, never promoted (the kick's
own surface is the class-16 `Kick` exit the fold emits — K-36-2
records the ordering rule). The pin stands: a host tick decodes
`EXTERNAL_INTERRUPT` with the physical LAPIC vector; `exit=TIMER`
is a failure.

**37.4 delta:** none — carried verbatim. (The fault-drain path
is a DMA-door boundary affair — no new host-side vector;
`VCPU_KICK_IPI_VECTOR`=254 stays the posted kick vector.)

**38.4 delta:** none — carried verbatim. (No new host-side
vector this phase; the ptgpu claims are DMA-door affairs,
`VCPU_KICK_IPI_VECTOR`=254 stays the posted kick vector.)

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

**31.9 delta:** carried verbatim; the §9 teardown internals changed
under it (31.8 — N6/F-30-06-1): `destroy_cspace` Phase-2 sweeps into
the shared `DESTROY_CANDIDATES` static (`MAX_DESTROY_CANDIDATES=16384`,
so the 256-candidate preflight overflow the 30.6 record flagged is
discharged; the revoke-before-exit workaround stays as
belt-and-suspenders), and `unmap_4k`'s refuse-on-full is
contract-explicit transient with the orphan-sweep drain named. The
serial teardown text itself is unchanged (31.8 re-ran the r30-6 sweep
byte-identical modulo one serial-interleave artifact) — the markers
above stand.

**32.5 delta:** the §9 order gained "IoMem guest-unmaps precede
claim-anchor revoke" (A-32-1's text; R0_8 §9 — 32.5's 32-K5 names the
live case). Under the pt profile the gmem teardown also covers the UC
IoMem leaves the mirror installed; the `GuestMemory` flush now tears
down UC leaves too. The marker set above stands.

**33.5 delta:** the UC-leaf set the flush tears down is now the real
program — the mirror installs BAR0's full 32 pages (`leaves=32`, not
the Phase-32 4-page declared extent). The marker set stands; the leaf
count in the flush line grows accordingly — record the box's verbatim
line.

**34.5 delta:** none — carried verbatim.

**35.5 delta:** under `ptvblk` the teardown's QUIESCE step is now a
*real* door quiesce on an attached domain — `SYS_DMA_DOMAIN_QUIESCE`
runs the hardware leg (`[P35-QUIESCE] did=<n> cleared=<n>` → `pt vblk
quiesce=Ok`) where the pre-Phase-35 path refused attached domains
outright; the settle leg (`pt vblk gen2 quiesce=Ok`) exercises the
quiesce door on the gen-2 claim domain post-detach. The marker set
and the ever_entered/mask expectations are unchanged.

**36.7 delta:** none — carried verbatim. (Kick state never
survives the vcpu — teardown drops the latch with the object; the
teardown markers are unchanged.)

**37.4 delta:** the §9 teardown pass can now meet a *faulted*
domain — the 37.2 TCG milestone ended the fault arc at
confirmed-`Quarantined` with `pt fault quiesce refused
rc=0xfffffffffffffff8` → `detach=Ok` → `pt fault settle quiesce
refused rc=0xfffffffffffffff8` verbatim (`Quarantined` is not a
quiesceable pre-state — teardown rides the A-16-5 reclaim gate:
confirmed reclaims, unconfirmed wedges per DQ-37-3(a)); on the K
box the same markers plus the reclaim record on a real faulted
domain. The §9.4/§9.5 marker set and the ever_entered/mask
expectations are unchanged.

**38.4 delta:** the §9 teardown's IoMem unmaps are now
leaf-granular — post-A-38-1 `unmap_4k` does leaf-aware surgery in
the leaf's own units (whole-leaf, head, tail, interior-split at the
mapping's recorded `granule_bits`), so a GPU-class mirror (the
256 MiB `max_hostmem` band's 128 × 2 MiB leaves) tears down in
leaf units rather than as 4 KiB pages; the teardown plan's step
accounting and the `GuestMemory` flush line change shape
accordingly — record the box's verbatim lines. The
ever_entered/mask expectations are unchanged.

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

**31.9 delta:** carried verbatim; 31.8's `map_range` coalescing means
adjacent contiguous same-perms commits merge into the live interval —
the window may consume fewer tracker slots than the r30-6-era
accounting, with no change to the leg's expectation.

**32.5 delta:** the interval tracker now also carries UC IoMem leaves
(A-32-1 `gmem_map_iomem` shares it — the `GMAP`-vs-`IOMEM`
overlap/interior rules pinned in `r32_1`; IoMem leaves never coalesce
with WB RAM — `GmemMapping.uc` is in the merge predicate). The leg's
hole expectations are RAM-frame behaviour, unchanged; IoMem-leaf
coverage is 32-K1's own surface.

**33.5 delta:** none — carried verbatim. (The tracker now carries the
32-page BAR0 mirror's UC leaves; the merge predicate's `uc` rule is
unchanged — IoMem leaves still never coalesce with WB RAM.)

**34.5 delta:** none — carried verbatim.

**35.5 delta:** none — carried verbatim.

**36.7 delta:** none — carried verbatim.

**37.4 delta:** none — carried verbatim.

**38.4 delta:** the `map_range` coalescing predicate now also
compares `granule_bits` — equal-granule only, so a 2 MiB PS leaf
never merges into adjacent 4 KiB leaves either way; under the
ptgpu profile the tracker carries the GPU window's large leaves
beside the RAM intervals. The leg's RAM-window hole expectations
are unchanged.

### §9.5 currency cleanliness (30.6 extension of the P29-R5 pin) — carried verbatim

**T-evidenced at 30.6; K leg records the live counterpart.** Refused
RUN (`MissingCapability("nrips")`) + refused lifecycle ops
(`vm_inject_interrupt`/`vcpu_pause` on wrong-typed caps) write NO
currency records: `run_cpu_mask`/`flush_cpu_mask` read `0x0` at
teardown and `ever_entered=false` — the `result.is_ok()`-gated
`record_run_cpu` is the only writer (host pin: r30_6). On the K box
the masks are expected non-zero (real runs) — the pin is that they
carry exactly the CPUs the vcpu ran on.

**31.9 delta:** none — carried verbatim.

**32.5 delta:** none — carried verbatim. (32.4's T record re-confirmed
the rule on the pt legs' refused doors — `gmem_map_iomem` refused
exec/non-iomem/exclusive wrote no records.)

**33.5 delta:** none — carried verbatim. (33.4/33.4b's T record
re-confirmed it again: the refused attaches — e1000's `VirtioDevice
entry not found` and the vblk's pre-Phase-34 `re-point … refused
(not quiesced)` chain — wrote no currency records; the vblk claim
itself mints cleanly and re-claim lands `gen=4` under ptvblk.)

**34.5 delta:** re-confirmed on the landed door — under IR-off the
attach still refuses at the §5.1 IRTE gate (`rc=0xfffffffffffffff9`,
the release never fires — `p34_release_count=0` on all three 34.3
runs) and writes no currency records; under IR-on the attach now
*succeeds* — a successful door's records are the milestone's own
evidence, not a pin violation. The pin's domain (refused ops write
nothing) is unchanged.

**35.5 delta:** re-confirmed again on the landed door — under IR-off
the attach still refuses at the §5.1 IRTE gate
(`rc=0xfffffffffffffff9`) BEFORE the drain arm runs —
`p35_drain_count=0`, `p35_quiesce_count=0`, `p34_release_count=0` on
all three 35.3 runs — and writes no currency records; under IR-on the
attach succeeds THROUGH the drain (`p35_drain_count=1`,
`p35_quiesce_count=1`) — a successful door's records are the
milestone's evidence shape, not a pin violation. The pin's domain
(refused ops write nothing) is unchanged.

**36.7 delta:** re-confirmed on the landed doors — refused
`SYS_VCPU_KICK` / `SYS_INTERRUPT_MSI_BIND` calls write no currency
records (every refusal is result-gated: wrong-typed cap → VM_DENIED,
dead/unknown vcpu → VM_INVALID, the MSI typed refusals
`MAX-16..18`); an *entry-consumed* kick also writes no records
(`entered_backend` stays false through the consume — r36_1 pins
it), while a fold-consumed kick follows a real `vmrun` and the
masks carry the cpu that actually ran. The pin's domain (refused
ops write nothing) is unchanged.

**37.4 delta:** re-confirmed on the landed doors — the fault
arc's refused quiesce (`rc=0xfffffffffffffff8` on a `Quarantined`
domain, both cells) and the capless-preattach GETFAULT
none-verdicts wrote no currency records; every refusal stays
result-gated. The pin's domain (refused ops write nothing) is
unchanged.

**38.4 delta:** re-confirmed on the landed doors — post-A-38-1
`gmem_map_iomem` carries a new result-gated refusal:
`InvalidGpa` when gpa OR phys is misaligned to the claimed
object's granule (nothing committed, no records written); every
refusal stays result-gated. The pin's domain (refused ops write
nothing) is unchanged.

## The parked Phase-31 legs — carried verbatim

### 31-K1 — hvc0 console path: `console=hvc0` cmdline, `/init` arrival via hvc0 (lane 31.3)

**K-pending (AMD box provisioning — user-owned).** The 31.3
`vmm_smoke/src/virtio/console.rs` model is H-evidenced end to end on
host (cfg bounds, RX/TX packet shapes, feature set, reset, hostile
matrix — `r31_3`). The live leg boots the Linux payload through
`vmm_smoke` with the virtio-console device presented on the modeled
PCI slot (id `0x1043`, class `0x07_80_00`, BAR layout exactly the
31.1 transport's) and the model's `ConsoleSink` bound to the host-log
door that emits `[VMM][hvc0]`-prefixed lines. The guest's Linux
cmdline carries `console=hvc0` (the `LINUX_CMDLINE` const's
`console=ttyS0,115200` field swapped for the hvc0 device — the
payload validator's shape gates stay: NUL-terminated, ≤1 page,
UTF-8).

**Expected evidence** (serial log `kernel/logs/r31-k/r31-k-console.log`):

- the driver's probe line — the pci/virtio identification of the
  device (e.g. `virtio-pci`/`virtio_console` bind records) —
  following the 31.1-style enumeration the kernel already logs;
- `/init` console output arriving **via hvc0**, mirrored through the
  sink as `[VMM][hvc0]`-prefixed host-log lines — the arrival marker
  is `/init`'s banner line, byte-equal to the guest's own stream;
- an RX leg too where the recipe injects input: host bytes staged via
  `push_rx` land in the guest (e.g. an `init=` shell read echo), each
  leg's `used.len`/IRQ decision matching the host pin's shape;
- `Npf` dispatch stays page-local: every doorbell hits inside the
  queue's notify page (the P31-R2 check — no notification intercept
  outside BAR1's window; the histogram row 31.9 pins).

**Invocation (run-ready):**

```bash
set -euo pipefail
cd <repo>                       # this tree, the phase-31 merge or later

# 1. The outer-guest kernel carrying hypervisor-linux-smoke +
#    linux-guest-embedded-payload, the virtio-console model live in
#    vmm_smoke, and the Linux cmdline's console= field set to hvc0.
cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release
cargo build -p veridian-kernel --target x86_64-unknown-none --release \
    --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-linux-smoke,linux-guest-embedded-payload
# init + vmm_smoke use the phase-30 link flags (see r30-k NOTES.md
# "Exact build + launch block" — identical here, verbatim):
RUSTFLAGS_INIT='-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_INIT" cargo build -p init --target x86_64-unknown-none --release
RUSTFLAGS_AGENT='-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_AGENT" cargo build -p vmm_smoke --target x86_64-unknown-none --release

# 2. The Linux payload (tools/linux-guest recipe — DQ-31-8 carries it
#    to this first K-capable phase; produced at that phase, paths are
#    the runner's defaults):
#      target/linux-guest/bzImage      — guest kernel, cmdline carrying
#                                       console=hvc0
#      target/linux-guest/initramfs.cpio — /init payload

# 3. Stage + launch (the runner's [GATE] block np/nrips-probes first):
mkdir -p kernel/logs/r31-k
tools/run-qemu-linux-kvm.sh --linux-guest-smoke \
    --linux-kernel-path target/linux-guest/bzImage \
    --linux-initramfs-path target/linux-guest/initramfs.cpio \
    2>&1 | tee kernel/logs/r31-k/r31-k-console.log
```

**Verdict rule:** PASS = the device binds, `/init` output arrives via
hvc0 into `[VMM][hvc0]` host-log lines, and every doorbell GPA lands
inside the queue's notify page. Any `NEEDS_RESET` latch, a stuck
ring, or a byte that bypasses the sink is a finding — record verbatim,
promote nothing (P31-R6).

**32.5 delta:** none — carried verbatim. (The `pt` init feature is a
separate profile; the linux-guest-smoke invocation above is unchanged.
On the pt boot the same vmm additionally claims the e1000 — the two
device sets do not share a spec.)

**33.5 delta:** none — carried verbatim. (The ptvblk variant is a
third profile, not a change to this one; on it the same vmm also
claims the vblk record — still disjoint from the virtio-model spec.)

**34.5 delta:** none — carried verbatim.

**35.5 delta:** none — carried verbatim.

**36.7 delta:** none — carried verbatim.

**37.4 delta:** none — carried verbatim.

**38.4 delta:** none — carried verbatim.

### 31-K2 — AF_VSOCK stream connect CID 3 → 2:1024 (lane 31.4)

**K-pending (AMD box provisioning — user-owned).** The 31.4
`vmm_smoke/src/virtio/vsock.rs` model is H-evidenced end to end on
host (`r31_4` — identity, connect/refuse, credit accounting, teardown
races, the malformed-input battery). The live leg boots the same
Linux payload with the virtio-vsock device presented on the modeled
PCI slot (id `0x1053`, class `0x00_ff_00`, BAR layout exactly the
31.1 transport's). The guest's `virtio_vsock` module auto-assigns
CID 3 (the devcfg `guest_cid` leg pinned in r31_4) and userspace
opens `AF_VSOCK`/`SOCK_STREAM` to `(2, 1024)` — host CID
`VB_VSOCK_HOST_CID`, the VB1 bind port `VB_VSOCK_PORT` — where the
vmm endpoint accepts.

**Expected evidence** (serial log `kernel/logs/r31-k/r31-k-vsock.log`):

- the `virtio_vsock`/`virtio-pci` bind records for `0x1053` (the same
  enumeration leg as 31-K1's device — both can ride one boot);
- `connect(2, 1024)` returns success — the emitted packet is
  `op=RESPONSE` with `src_cid=2, src_port=1024` (never `RST` on the
  accept path — the host pin `connect_accept_path` is the table);
- a guest `write()` lands as an `RW` packet inside the advertised
  `buf_alloc` window — no `CreditExceeded`, no `NEEDS_RESET` latch;
- the conn's credit accounting on the wire matches the host pins:
  every emitted packet carries `buf_alloc = VSOCK_RX_CAP`, `fwd_cnt`
  advances exactly with consumed inbound bytes;
- `Npf` dispatch stays page-local on the notify doorbells (the
  P31-R2 check, same as 31-K1).

**Invocation (run-ready):** the 31-K1 launch block verbatim, with the
guest initramfs's tool set including the vsock probe
(`target/linux-guest/initramfs.cpio` carries it per the DQ-31-8
recipe) — e.g. `vsock-test --peer-cid 2 --peer-port 1024
--expect-connect` then a fixed-pattern write. The vmm-side serial
lines are authored with the runner; the pinned outcome is state-level
(RESPONSE on the wire, conn live, credit counters exact).

**Verdict rule:** PASS = connect succeeds with `RESPONSE`, the data
leg lands within the window, and teardown packets behave per the
host pins (duplicate `RST` absorbed; post-close packets answered
`RST`). Any `NEEDS_RESET` latch, `RST` on a fresh connect, or a
credit-violation acceptance is a finding — record verbatim, promote
nothing (P31-R6).

**32.5 delta:** none — carried verbatim.

**33.5 delta:** none — carried verbatim. (This conn is what 33-K2's
`vbridge` export rides — the blk-provider chain consumes an already-
established CID 3→2 stream; the leg itself is unchanged.)

**34.5 delta:** none — carried verbatim. (The chain this conn serves
now expects `attach=Ok` upstream — the boot-binding release landed at
34.3; this leg consumes that attach downstream and is itself
unchanged.)

**35.5 delta:** none — carried verbatim. (The chain this conn serves
now expects the *drained* attach upstream — `[P35-DRAIN]` →
`attach=Ok` on the live-binding cell at 35.3; this leg consumes that
attach downstream and is itself unchanged.)

**36.7 delta:** none — carried verbatim.

**37.4 delta:** none — carried verbatim.

**38.4 delta:** the roadmap's Phase-38 doc row (R-LDD-6's
reading) records the negative space on this conn: input/display
are never exported over the vsock wire — there is no native
consumer (VeridianOS's own UI surface stays the serial/`console`
service; a leg asking for display/input over this conn has no
landing place — recorded, never built). The conn's own
expectations stand.

### 31-K3 — VB1 HELLO → OPEN → PING/PONG over the vsock conn (lanes 31.4 + 31.5)

**K-pending.** The `vbridge` guest agent (the DQ-31-8-carried
`tools/linux-guest` recipe's connector — the 31.5 connector-double's
real counterpart) dials `(2, 1024)` as in 31-K2 and speaks the frozen
`shared/src/vbridge_contract.rs` wire over the established
`VsockConn`: `HELLO` → `HELLO_ACK` carrying the epoch (§3), then
`PING(nonce)` → `PONG(nonce)` echo. This is the in-process
`VsockEndpoint` binding the lanes defined — the VB1 accepter session
machine mounted behind the vsock conn — exercised over a real
stream.

**Expected evidence** (same log, later lines):

- the session reaches `OPEN` (HELLO_ACK carries the epoch base+1 —
  the `r31_5` epoch rule on the wire);
- the PONG nonce echoes the PING's verbatim
  (`pong_nonce_mismatch_is_malformed` is the host pin);
- a deliberately malformed guest frame draws the contract's typed
  ERR then close — the r31_5 legality matrix as the expectation
  table.

**Verdict rule:** PASS = OPEN reached + PONG echoes + malformed
input is answered ERR-then-close. Anything else is a finding —
record verbatim.

**32.5 delta:** none — carried verbatim.

**33.5 delta:** none — carried verbatim. (33-K2's `vbridge` export
speaks the same frozen wire over this session; the HELLO/PING-PONG
expectations stand.)

**34.5 delta:** none — carried verbatim. (Same downstream-consumer
note as 31-K2 — the session the export speaks over is unchanged.)

**35.5 delta:** none — carried verbatim. (Same downstream-consumer
note as 31-K2.)

**36.7 delta:** none — carried verbatim.

**37.4 delta:** none — carried verbatim.

**38.4 delta:** none — carried verbatim.

### 31-K4 — transport reset recovery (lane 31.4)

**K-pending.** A driver-issued reset (status-0 write — e.g. module
reload or a fault-inject reset on the guest side) drops every conn
and arms `VIRTIO_VSOCK_EVENT_TRANSPORT_RESET` (id 0): the next posted
event buffer is filled `{id = 0}` (4 bytes), and a fresh connect
re-opens. The host pin `event_queue_semantics` is the expectation
table.

**Verdict rule:** PASS = the reset event lands exactly once,
`{id=0}`, and the post-reset re-negotiation + re-connect completes.
`NEEDS_RESET` latching on a clean reset, or a stale conn surviving
it, is a finding.

**32.5 delta:** none — carried verbatim.

**33.5 delta:** none — carried verbatim.

**34.5 delta:** none — carried verbatim.

**35.5 delta:** none — carried verbatim.

**36.7 delta:** none — carried verbatim.

**37.4 delta:** none — carried verbatim.

**38.4 delta:** none — carried verbatim.

### 31-K5 — virtio-pci enumeration at CF8/CFC (lane 31.9 — the P31-R2 intercept program)

**K-pending (AMD box provisioning — user-owned).** The guest's PCI
enumeration drives config mechanism #1 at ports `0xCF8`/`0xCFC`, and
per P31-R2 every virtio configuration structure lives in an I/O BAR —
so the whole enumeration + config surface arrives as fully-decoded
`Io` exits (port|size|write in R8, value in R9), never as instruction
decodes. The intercept program the vmm arms via
`SYS_VM_SET_IO_INTERCEPT` (row 58) is:

```text
0xCF8 (4 B) + 0xCFC (4 B)                          — config addr/data
per virtio device, armed when the guest writes BAR0's base:
    common-cfg window  (56 B → ≤14 ×4B entries)
    ISR data port      (≤2 ×1/2B entries)
    device-cfg fields  (console 8 B / vsock 8 B → ≤2 entries each)
```

Two devices ⇒ ≲ 40 entries — inside the DQ-31-1(a) disposition
(`MAX_IO_INTERCEPTS=64`; a 65th call is still refused fail-closed).
Any undecoded config access or a missing intercept in that list means
the guest either stalls or silently reads wrong values — both show on
the serial record.

**Expected evidence** (same boots as 31-K1/31-K2, the early lines):

- `Io` exits at `0xCF8`/`0xCFC` carrying the guest's bus/device
  selects, then per-device BAR0 windows armed at BAR-write time;
- `virtio-pci`/`virtio_console`/`virtio_vsock` probe + bind records
  for `0x1043` and `0x1053` — enumeration completed through decoded
  exits alone;
- device-cfg reads returning the modeled values (`cols`/`rows` /
  `guest_cid=3`) with `size`/`write` fields byte-exact on the wire;
- zero `Npf` exits during the enumeration window (the notify BAR is
  never mapped; the MSI-X table lives in the RAM-backed BAR — writes
  land silently, observed lazily per P31-R3/DQ-31-5).

**Invocation (run-ready):** the 31-K1 launch block verbatim — the
enumeration window precedes every device leg in the same boot; the
serial record is `kernel/logs/r31-k/r31-k-enum.log` (a copy of the
boot log, or the boot log itself annotated).

**Verdict rule:** PASS = both devices bind with every config access
arriving as a decoded `Io` exit inside the armed program, and the
intercept count stays ≤ 64. An `Io` exit on an unarmed virtio window,
a guest-visible wrong value, or a 65th intercept demand is a finding
— record verbatim, promote nothing (P31-R6).

**32.5 delta:** the intercept budget note stands — `MAX_IO_INTERCEPTS=64`
is unchanged at 32. On the pt boot the armed set additionally carries
the pt program (0xCF8/0xCFC shared mechanism + the logged port +
MSR `0x80B` — the MSR is a separate intercept class, not an
`Io` entry). The virtio-side accounting is unchanged.

**33.5 delta:** none — carried verbatim. (The grown claim window
mints more IoMem caps but arms no new intercepts — the pt program is
unchanged; `MAX_IO_INTERCEPTS=64` still stands.)

**34.5 delta:** none — carried verbatim. (The release+attach lands
inside the DMA door — no intercept budget change; `MAX_IO_INTERCEPTS=64`
stands.)

**35.5 delta:** none — carried verbatim. (The drain lands inside the
same DMA door — no intercept budget change; `MAX_IO_INTERCEPTS=64`
stands.)

**36.7 delta:** the enumeration chain the guest walks is the
UN-EXCISED one — DQ-33-4's splice closed at 36.4: MSI(`0x05`) and
MSI-X(`0x11`) are authored caps served by the shadow
(`pt msi vblk chain cap@0x98:0x11 cap@0x84:0x9 …` is the committed
shape verbatim — MSI-X now *leads* the walked chain at its real
offset `0x98`). The intercept program/budget note stands
(`MAX_IO_INTERCEPTS=64`); the cap ids the guest observes change —
record the driver-visible chain verbatim.

**37.4 delta:** none — carried verbatim.

**38.4 delta:** under the ptgpu profile the pt device set
widens to the GPU + input pair (record ids 0x2000/0x2800/0x3000
— BDF packed `dev<<11`, addrs 4.0/5.0/6.0): the guest's CF8/CFC
enumeration walks them through the same decoded-`Io` mechanism
and their BAR windows arm at BAR-write time as usual; the
intercept budget note stands (`MAX_IO_INTERCEPTS=64`). The cap
sets the guest observes are the authored ones — the GPU carries
MSI + MSI-X both (`vectors=3` on QEMU's virtio-gpu-pci) — record
the driver-visible chain verbatim.

### 31-K6 — `Npf`-only-on-notify-pages histogram gate (lane 31.9 — the P31-R2 check)

**K-pending (AMD box provisioning — user-owned).** P31-R2 makes the
notify doorbell the *only* guest MMIO the vmm accepts: notify pages
are never `GMEM_MAP`ped, so a doorbell write is an `Npf` exit whose
GPA identifies the queue (`notify_off_multiplier` = one page per
queue). Everything else — descriptor/avail/used rings, the MSI-X
table/PBA — lives in guest RAM the vmm mapped itself, so a `Npf` on
any of it cannot occur by construction; any other `Npf` stays fatal.
This leg is the honesty gate on that claim: the K log must carry an
exit-kind histogram proving every `Npf` GPA lands inside a queue's
notify page (BAR1's window), and nothing else intercepts MMIO.

**Expected evidence** (histogram over the same boots' serial logs —
`r31-k-enum.log`/`r31-k-console.log`/`r31-k-vsock.log`):

- every `Npf` record's GPA satisfies `notify_base ≤ gpa <
  notify_base + queues·0x1000`, i.e. it decodes to a live queue's
  doorbell;
- zero `Npf` exits on data-page GPAs (descriptor/avail/used rings,
  MSI-X table/PBA, devcfg — none of those can intercept);
- the histogram closes on the boot's totals (Σ `Npf` = doorbell
  count recorded by the legs above).

**Invocation (run-ready):** post-pass over each serial log, e.g.

```bash
grep -o 'exit=Npf[^]]*' kernel/logs/r31-k/r31-k-console.log \
    | grep -o 'gpa=0x[0-9a-f]*' | sort | uniq -c
# every bucket must fall inside BAR1's notify window
```

**Verdict rule:** PASS = the `Npf` histogram is empty outside the
notify pages. A single `Npf` anywhere else — or an `Npf` whose GPA
decodes to no configured queue — is a P31-R2 violation: record
verbatim, promote nothing.

**32.5 delta:** on the pt boot the histogram's *other* allowed bucket
is the pt model's deliberate set: the guest's MMIO BAR GPAs are IoMem
leaves (mapped, not Npf); the RAM-backed IOAPIC page at
`0xFEC0_0000` is mapped guest RAM (writes land silently — the
select/window open item below). An `Npf` on an unmapped pt GPA
pre-mirror is the hole behaviour, not a violation. The virtio-leg
verdict is unchanged.

**33.5 delta:** the pt model's deliberate set is now the grown mirror
— BAR0's 32 installed UC leaves (the excised BAR1/BAR3 install no
leaves — a guest write to a curated-unassigned BAR window is an
`Excised` drop at the cfg shadow, not an `Npf` — see the n-32-2
convention in `kernel/logs/r32-7/config-write-histogram.md`). The
verdict rule is unchanged.

**34.5 delta:** none — carried verbatim.

**35.5 delta:** none — carried verbatim.

**36.7 delta:** none — carried verbatim. (The MSI-X table is
PASSTHROUGH by ruling (P36-R3) — the guest's table writes land in
RAM the vmm mapped itself, so the histogram's no-Npf rule is
unchanged; a `Npf` on the table window would be a finding of the
same class.)

**37.4 delta:** none — carried verbatim.

**38.4 delta:** the ptgpu devices follow the same rule: their
BAR windows — the 256 MiB `max_hostmem` band included — are IoMem
leaves once mirrored (mapped UC at object granule, not `Npf`); a
guest access to an unmapped ptgpu GPA pre-mirror is the hole
behaviour, not a violation. The histogram's
no-`Npf`-outside-the-notify-pages rule is unchanged.

## F-22-9 — `libveridian` wrapper coverage (carried from r31-k, current at 38.4)

The Vm-family ABI block is R0_E1 rows 50–59 plus the 30.1/30.2
allocations at rows 71/73. `vmm_smoke/src/main.rs` exercises EVERY
allocated row — unchanged this phase (A-31-0 verified: no new ABI
row was allocated, and the DQ-31-1 `MAX_IO_INTERCEPTS` bump is an
internal bound, not a row):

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

**Missing wrappers: none.**

**32.5 delta:** Phase 32 allocated rows 74/75 (A-32-1/A-32-4) —
`gmem_map_iomem` (74) and `device_cfg`/`device_cfg_read`/
`device_cfg_write_command` (75) exist in `libveridian` and are
exercised by `pt_leg`'s `RealDoor` over the live claim caps under T
(32.4). The Vm-family table above is unchanged; the row-74/75
wrappers ride the same K boot under the pt profile.

**33.5 delta:** Phase 33 allocated **no** ABI row (A-33-x stayed
conditional and unconsumed — the per-page IoMem mint landed without a
contract change). Rows 74/75 are exercised under the grown claim set
(68 per-page IoMem caps, slots 40..107) and, under `ptvblk`, the
vblk claim set at base 120. Row 72 stays parked (DQ-31-3's trigger
unmet — this phase is K-parked too). The Vm-family table above is
unchanged.

**34.5 delta:** Phase 34 allocated **no** ABI row either — DQ-34-3(a)
ruled the attach-internal release (no separate verb; the conditional
A-34-x stayed unconsumed). Rows 74/75 still ride the same K boot under
the pt profile; row 72 stays parked (DQ-31-3's trigger unmet — the
phase is K-parked like every phase since). The Vm-family table above
is unchanged.

**35.5 delta:** Phase 35 allocated **no** ABI row either — DQ-35-3(a)
ruled kernel-side disarm + fault-probe inside the existing attach
door (the conditional A-35-x stayed unconsumed). Rows 74/75 still ride
the same K boot under the pt profile; row 72 stays parked (DQ-31-3's
trigger unmet — the phase is K-parked like every phase since). The
Vm-family table above is unchanged.

**36.7 delta:** Phase 36 allocated **two** ABI rows — row 76
`SYS_VCPU_KICK` (A-36-1) and row 77 `SYS_INTERRUPT_MSI_BIND` (A-36-2) —
plus the bounded A-32-4 extension on row 75 (the MSI-X message-control
write target, Phase-36.4 architect ruling). The wrappers exist and are
exercised by `vmm_smoke`'s legs under T: `vcpu_kick` (36.1's kick
legs), `interrupt_msi_bind` (the row-77 bind legs), and
`device_cfg_write_msix_mc` (the bounded arm write); rows 74/75 still
ride the same K boot under the pt profile. Row 72 stays parked
(DQ-31-3's trigger unmet — the phase is K-parked like every phase
since); rows 78–79 stay reserved (never allocate without an
amendment). The Vm-family table above gains row 76/77 coverage by the
named wrappers.

**37.4 delta:** Phase 37 allocated **no** ABI row — DQ-37-2(a)
ratified GETFAULT-only (A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` stays
named-not-consumed); the DMA-reserved rows 67–69 and the 78–79
reserve are untouched. The wrapper table stands.

**38.4 delta:** Phase 38 allocated **no** ABI row — A-38-1
amended row 74's contract text in place (`SYS_GMEM_MAP_IOMEM`
now accepts `size_bits ∈ {12,21,30}` — a text revision on the
same row, never a new allocation); DDENV v2 is the shared-struct
version bump (`DDENV_VERSION`=2 — v1 readers refuse by version
compare), not a row. Rows 67–69, 72, 78–79 untouched. The
wrapper table stands.

## The promoted Phase-32 legs — this phase's exit-criteria set

These are the Phase-32 guest legs (plan row 32.5), **promoted at
33.5 into this phase's exit-criteria set verbatim** (plan row 33.5 —
the bare-payload STATUS read at the guest BAR GPA, the INTx chain
end-to-end, the attach-under-K typed verdict, the UC-leaf read-back,
and the live-guest teardown/re-claim are what the driver-grade
surface is *for*): each recorded run-ready, self-labeled "not
evidence", K-pending, with the Phase-33 landings noted as promotion
deltas. The carrier is the pt-delta runner block above; the guest is
the **Phase-29 bare payload, extended** — still data: a second
checked-in blob (`vmm_smoke/payload/blob_pt.{asm,bin}` — `blob.bin`
stays byte-pinned by `r29_4`). Its program = the Phase-29 exit
sequence verbatim as prefix (CPUID → OUT 0xE9 → RDMSR → WRMSR →
`mov ax,[0x2000]` — so K-2's traversal stays observable on the same
boot), then the pt sequence, then HLT:

```text
out  0xCF8 (dword select → e1000 cfg window)          ; Io exits, fully decoded (P31-R2 shape)
in/out 0xCFC (dword data)                             ; BAR0 write → guest-chosen GPA;
                                                     ; PCI_COMMAND MEM-enable bit via the
                                                     ; whitelisted masked write (P32-R4)
wr   flat IOAPIC page @0xFEC0_0000                    ; RTE pin-11 pair at offsets 0x98/0x9C:
                                                     ; vector 0x50, fixed, level, dest APIC0
wr   e1000 ICS via guest BAR (32-K2's self-assert)    ; optional trigger — see 32-K2
mov  eax, [bar_gpa + 0x08]                            ; STATUS read through the UC IoMem leaf —
                                                     ; no exit; the leaf IS the device
out  <logged port>, eax                               ; Io exit carries the value in R9 → the
                                                     ; vmm prints it
wrmsr 0x80B (x2APIC EOI)                              ; inside the vector-0x50 IVT stub the
                                                     ; payload installs at K-run time
hlt                                                   ; closes the program
```

(The IVT stub and the exact port/intercept set are authored at
K-run time per this recipe — the payload is hand-assembled data like
its twin; the vmm arms `0xCF8`/`0xCFC` + the logged port via
`SYS_VM_SET_IO_INTERCEPT` and `0x80B` via `SYS_VM_SET_MSR_INTERCEPT`,
and the run loop dispatches pt-model verbs through `RealDoor` on each
exit — the same `PtDoor` surface `r32_3` pins and `pt_leg` drives
under T.)

### 32-K1 — the bare payload reads the passed-through e1000 `STATUS` at the guest-chosen BAR GPA — **the phase's exit criterion**

**K-pending (AMD box provisioning — user-owned).** The guest programs
BAR0 through the shadowed config space (its `0xCFC` write lands the
guest-chosen GPA inside the model's aperture — `0x0800_4000..0x0801_0000`
per `pt_leg`'s `PT_APERTURE_*`), the cfg shadow returns
`BarProgram`, and the mirror installs the ≤4 declared IoMem windows
(`40@0xc10a0000..43@0xc10a3000` per the 32.4 DDENV) at that GPA via
`GMEM_MAP_IOMEM`. The payload then reads `STATUS` (BAR0+0x08) at the
guest GPA — the instruction completes against the real device with no
exit — and writes the value to a logged port, where the `Io` exit's
value field hands it to the vmm for the serial record.

**Expected evidence** (`kernel/logs/r32-k/r32-k-status.log`, or the
boot log annotated):

- the `Io` exits at `0xCF8`/`0xCFC` carrying the guest's config
  traffic — including the dword0 read returning the shadow's real
  `0x10d38086` (vendor `0x8086`, device `0x10d3` — the e1000's actual
  id, byte-equal to the host-side `dword0` the T leg logged) — then
  `[vmm_smoke] pt shadow bar0 write verdict=BarProgram` and
  `[vmm_smoke] pt mirror bar0 mapped leaves=4 gpa=<guest-chosen>`;
- the kernel's leaf-install read-back — `[SVM] NPT map range
  gpa=<guest-chosen> hpa=0xc10a0000 len=0x1000
  perms=0x800000000000001f` per page (the UC leaf bits — 32-K4);
- the logged-port `Io` exit whose value field IS the guest-observed
  `STATUS` — matching the vmm's own host-side read (`STATUS=0x80283`
  under TCG at 32.4; the box's live value is recorded verbatim, not
  pinned to that number);
- zero `Npf` on the mirrored GPA band (the leaves are installed), zero
  guest-visible wrong value.

**Verdict rule:** PASS = a guest instruction read the real e1000
`STATUS` through the guest BAR and the logged port carries the same
value the device returns to the host. Any refusal chain, an `Npf` on
the mirrored band, or a guest value ≠ the device value is a finding —
record verbatim, promote nothing (P32-R8).

**33.5 promotion delta:** the mirror now installs BAR0's real full
extent — 32 UC leaves (`pt mirror bar0 mapped leaves=32`, aperture
grown to `0x0800_4000..0x0802_4000` — the claim set is the grown
68 per-page IoMem caps at slots 40..107 + irq@108 + dma@109 +
handle@110). The guest-visible cfg chain is the 33.3-curated one:
MSI(`0x05`)/MSI-X(`0x11`) spliced out (`hidden=2 excised@0xd0
excised@0xa0`), `PCI_EXP` real-and-read-only, BAR1/BAR3
unassigned-zeroed (guest writes drop `Excised`), BAR2 `BarIo`
recorded un-mirrored with the real dword served read-only. The leg's
expectation is unchanged — it is now an exit criterion.

**34.5 promotion delta:** none — carried verbatim. (The BAR/mirror
surface is unchanged this phase — the milestone was the DMA-domain
handoff, not the guest's MMIO view.)

**35.5 promotion delta:** none — carried verbatim. (The BAR/mirror
surface is unchanged this phase — the milestone was the live-binding
lifecycle, not the guest's MMIO view.)

**36.7 promotion delta:** the guest-visible chain is un-excised
(36.4 — MSI-X `0x11` leads at `0x98`); the STATUS leg's expectation
is unchanged (the read does not touch the cap chain). The MSI
program legs (36-K2/36-K3) ride post-teardown on the same boot.

**37.4 promotion delta:** none — carried verbatim.

**38.4 promotion delta:** the mirror now installs IoMem at object
granule — where guest GPA AND device phys both leaf-align, a
window installs as 2 MiB (or 1 GiB) UC leaves instead of 4 KiB
pages; the e1000's BAR0 stays per-page under the P38-R3 floor
(its phys isn't leaf-aligned — the `leaves=32` shape stands on
that device), while a ptgpu-class window (the 256 MiB aligned
`max_hostmem` band) installs 128 leaves. DDENV v2's `chunk_count`
corroborates the install count — chunks==pages on the e1000,
leaf-counts on the GPU. The leg's expectation (a guest read
through a UC leaf returns the device's real value) is unchanged.

### 32-K2 — the INTx chain end-to-end (e1000 asserts → Interrupt notification → RTE decode → `VM_INJECT_INTERRUPT` → guest EOI → `IRQ_ACK`)

**K-pending (AMD box provisioning — user-owned).** The claim-minted
Interrupt singleton (line 11 — `Authored{11}` after the DQ-32-7
relocation freed it) binds to the domain's Notification
(`INTERRUPT_BIND`, badge `0x32` — the 32.4 T leg bound it; delivery
is what K adds). The e1000 asserts its line — the self-contained
trigger is the payload's `ICS` write through its own BAR window (a
real device register write through the IoMem leaf; needs no network
traffic — device traffic observed on the box is also a valid trigger,
record which fired) → kernel vector-43 dispatch →
`trigger_hardware_interrupt(11)` masks the line + `signal_and_consume`
on the bound notification → the vmm's `wait` returns the badge →
`IoApic::notify` re-decodes the RTE the guest wrote into the flat
page (P32-R6 — nothing cached) → `VM_INJECT_INTERRUPT(0x50)` → the
guest takes vector 0x50 → its IVT stub `wrmsr 0x80B` → the armed MSR
intercept surfaces `VmExit::Msr{index:0x80B, write:true}` → the vmm
calls `eoi(pin=11)` → `IRQ_ACK` re-arms the line.

**Expected evidence** (same boot's log):

- `[vmm_smoke] pt irq bound line=11 pin=11` + the kernel's
  `[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ 11 to Notification` —
  the pre-assert arm;
- the assertion's delivery: the bound notification's bits carry the
  badge when `wait` returns (the happy-path dispatch is silent — the
  wake + the model's own records are the signal);
- `[vmm_smoke] pt ioapic injected pin=11 vector=0x50` — the RTE the
  *guest* programmed was decoded (vector/mode/level from the page,
  not the model's word for it);
- the `IRQ_ACK` marker pair: the guest-side `Msr{index:0x80B,
  write:true}` exit record + `[vmm_smoke] pt ioapic eoi acked pins=`
  — with `SYS_IRQ_ACK` returning 0 (success is silent; any
  `[SYSCALL] SYS_IRQ_ACK:` line is a failure form);
- level-triggered behaviour: a second assertion before EOI coalesces
  (`pt ioapic second notify coalesced`); post-ACK re-assert re-injects
  (`pt ioapic re-inject ok`);
- no `exit=TIMER`, no unexpected `[SVM] #VMEXIT` storm.

**Verdict rule:** PASS = the full chain lands with real device
assertion → guest-observed vector → guest EOI → line re-armed. A
notification never delivered, an inject on a stale/absent RTE, a
missing EOI exit, or an `IRQ_ACK` refusal is a finding — record
verbatim, promote nothing.

**33.5 promotion delta:** the n-32-1 convention (K-leg conventions
section below) now binds this leg — `eoi` matches in-flight on the
*current* RTE vector and masked asserts don't latch `irr`; the guest
reprogramming the RTE between notify and eoi, or an edge assert
arriving masked, is a recorded-verbatim observation, not a fix target
this phase.

**34.5 promotion delta:** none — carried verbatim. (The INTx chain is
unchanged — the milestone touched the DMA-domain binding, not the
interrupt path.)

**35.5 promotion delta:** none — carried verbatim. (The INTx chain is
unchanged — the milestone touched the DMA-domain lifecycle, not the
interrupt path.)

**36.7 promotion delta — the RTE the guest programs is now
authored-shaped.** A-36-3 (36.5): the kernel-side
`SYS_INTERRUPT_BIND` on an authored line writes
`rte=authored(dest=,level=,low=)` — the e1000's GSI-11 ISO record
carries `ActiveHigh+Level`, so the committed RTE is
`rte=authored(dest=0,level=1,low=0)` (TCG verbatim at 36.5) instead
of the pre-36.5 fixed masked/physical/edge/high shape;
masked-on-bind is preserved either way. The leg's expectation
*shape* is unchanged (assert → badge → RTE re-decode → inject →
guest EOI → `IRQ_ACK` re-arm), but the delivery record now runs on
the authored configuration — the K observation confirms a real
driver's authored-trigger behavior end-to-end. n-32-1's conventions
got authored-behavior bindings at 36.5: a masked *level* assert
latches `pend` and delivers on unmask (`authored masked-level
pended pend=0x800` → `authored masked-level delivered pend=0x0`);
a masked *edge* assert drops outright (`authored masked-edge
dropped pend=0x0` → `authored edge re-assert injected`).

**37.4 promotion delta:** none — carried verbatim. (The fault
surface rides the DMA doors, not the interrupt chain; the
authored-RTE legs stand.)

**38.4 promotion delta:** none — carried verbatim. (The INTx
chain is unchanged — Phase 38's landings are the claim/mirror
granules and the ptgpu device set, not the interrupt path.)

### 32-K3 — the attach attempt under K + the §6.5 status question

**K-pending (AMD box provisioning — user-owned).** The leg issues
`SYS_DMA_ATTACH_DEVICE` on the claim-minted e1000 handle for real
under KVM — the same call the T leg drove at 32.4. Expected verdict,
verbatim: `[DMA] SYS_DMA_ATTACH_DEVICE: VirtioDevice entry not found`
+ `rc=0xfffffffffffffff8` — the tagged-inert handle resolution
(`InvalidState` at `with_entry`, upstream of every documented gate —
P32-R9). **The §6.5 status question** (named at plan): does the claim
path's broker-policy posture change under K? Expected: **no** — the
gap is kernel evidence-gathering (no PCIe capability-chain walk /
downstream-port topology, so the §6.5 honest-unknowns fail-closed
`Blocked(DownstreamPortNoP2pTranslation)` before `attach_gate_
program_irte` is ever reached — and the e1000's tagged-inert handle
refuses earlier still), not emulation. The refusal is identical under
TCG and K because it lives in the kernel, not the accelerator.
**DQ-32-5 names the owner:** the cap-chain/topology evidence work is
the recorded Phase-33-or-37 candidate; the G3
`attach_and_program_device` bypass stays kernel-internal (no §5.2
widening this phase).

**Expected evidence:** the refusal pair verbatim under each IR
posture (`intremap=on`/`intremap=off` — two runs); `DMA_DOMAIN_GETFAULT`
= none throughout (P32-R5's T leg under K).

**Verdict rule:** PASS = the same typed refusal under both postures,
recorded with its real gate named. An attach that *succeeds*, or a
refusal at a different gate, is a finding either way — record
verbatim; a success is not a promotion (the plan's honest record is
`attach=never gate=<the real gate>`).

**33.5 promotion delta — the question moved, and the leg is now
two-armed.** The §6.5 status question is **answered**: 33.1's
cap-chain walk retired the honest-unknowns, and on the q35 fixture
both endpoints verdict `RootComplexIntegrated` (`P33-CHAIN` journal
— the TCG legs `kernel/logs/r33-4{,v}/` carried it verbatim). The
e1000 attach's expectation is UNCHANGED — `VirtioDevice entry not
found` at `with_entry`, upstream of §6.5 (the tagged-inert handle is
the contract's row-64 shape, not an emulation gap). Under `ptvblk`
the working-handle vblk attach is the leg that now reaches the real
gates: post-33.4b the claim→broker issuance bridge admits the
claim-bound domain → IR-on programs the device-sid IRTE → then the
**honest frontier** fires: `re-point 00:03.0 2→3 refused (not
quiesced)` → `VT-d unit failed its enable guards` → `pt vblk attach
refused rc=0xfffffffffffffff8` — PHASE4's boot-transport provision
holds `00:03.0` in kernel DMA domain 2, and the boot-attachment
quiesce/detach protocol is Phase-34 scope (the prerequisite note
below is binding: no `attach=Ok` before that leg lands; under IR-off
the IRTE gate still refuses first — `rc=0xfffffffffffffff9`). Record
the verbatim chain under each posture; an `attach=Ok` before Phase 34
is a finding, not a success.

**34.5 promotion delta — the frontier resolved; the vblk arm's verdict
updates.** The boot-attachment quiesce/detach **landed** (Phase 34 —
the prerequisite note below is now the resolved record): the
claim-authorized release of the capless boot-held binding runs inside
`SYS_DMA_ATTACH_DEVICE` between issuance and the re-point
(DQ-34-1(a)/P34-R2 — `release_held_binding` after the capless survey
`dma_domain_by_iommu_did(live_did).is_none()`, the manager-side
liveness gate refusing live bindings), TCG-evidenced at 34.3
(`kernel/logs/r34-3/`, 3/3 IR-on, verbatim order): `IRTE
programmed+IEC` → issuance (`authorized guest-candidate domain id=3`)
→ `IRTE cleared+IEC` + `context cleared did=Some(2)` → `[P34-RELEASE]
bdf=0000:00:03.0 old_did=2 new_did=0` → IRTE re-programmed + `domain
id=3` + `context programmed did=3` → **`pt vblk attach=Ok`** → IRTE
+ context cleared → **`pt vblk detach=Ok`**. Under K this arm's
expectation is now that same landed chain — an `attach=Ok` is the
milestone's evidence shape, not a finding; a halt at `re-point …
refused (not quiesced)` is a regression. The e1000 arm is UNCHANGED
(`VirtioDevice entry not found` at `with_entry`), and under IR-off
the §5.1 IRTE gate still refuses first — `rc=0xfffffffffffffff9`,
`p34_release_count=0`, boot binding byte-identical (the
side-effect-free-refusal pin, asserted at 34.3).

**35.5 promotion delta — the live arm resolved; the vblk arm's verdict
updates again.** The P34-R2 liveness gate's held-open half **landed**
(Phase 35 — see the drain record below): a capless *live* held binding
under a live same-owner claim attempt now drains inside the attach
door (`drain_held_binding`: gate prefix → liveness pair
(`armed_notify_for_bdf` AND mappings non-empty) → idle→`P34-RELEASE`
delegate → provability gate (`UnsafeToEnable` before any leg) →
`disarm_queue_for_bdf` → `revoke_domain_mappings` → doorbell→bounded
FSTS fault-probe → `drain_faults` → `detach_and_deprogram` ALWAYS —
probe fail is `HardwareTimeout`, denied-but-intact), TCG-evidenced at
35.3 (`kernel/logs/r35-3/`, 3/3 IR-on). Under K the vblk arm's
expectation is now `[P35-PROBE] bdf=0000:00:03.0 … did=<held>
observed=true records=1` → `[P35-DRAIN] bdf=0000:00:03.0
old_did=<held> new_did=0 disarmed=true revoked=1 probe=true` → IRTE
re-programmed + `context programmed did=<claim>` → **`pt vblk
attach=Ok`** → `[P35-QUIESCE] did=<claim> cleared=1` → **`pt vblk
quiesce=Ok`** → IRTE + context cleared → **`pt vblk detach=Ok`** →
`pt vblk gen2 quiesce=Ok`. (The held DID is an allocator-order
artifact — `old_did=1` on the 35.3 tree, `old_did=2` at Phase 34;
record the box's verbatim value.) Under the DQ-35-4(a) choreo the
gen-1 claim drives the binding live before the anchor-revoke, so
`p34_release_count=0` on the drain cell is the expected shape — a
`P34-RELEASE` on this arm means the live-drive legs didn't land;
record verbatim. A refused-live `UnsafeToEnable` (armed-without-
notify / no-probe build) is the honest floor — byte-identical to
Phase 34's refusal, side-effect-free. The e1000 arm is UNCHANGED
(`VirtioDevice entry not found` at `with_entry`); under IR-off the
§5.1 IRTE gate still refuses first — `rc=0xfffffffffffffff9`, zero
P35 markers, boot binding byte-identical.

**36.7 promotion delta:** none — carried verbatim. (The MSI
surface lives beside the DMA-domain lifecycle; the e1000 arm's
`VirtioDevice entry not found` at `with_entry` and the vblk
drain→attach→quiesce→detach chain are unchanged by it.)

**37.4 promotion delta:** the attach surface's post-attach
posture now includes the fault arc — a device attached then
faulted lands `Quarantined`+`containment_confirmed` under the
default budget 1 (the 37.2 TCG milestone's verbatim chain); the
§6.5 status question is unchanged — record whichever the box
produces.

**38.4 promotion delta:** the claim sets the attach door surveys
are now chunk-minted — the e1000 arm's set is unchanged
(per-page under the floor), and a ptgpu-class claim carries
chunk-granular caps bounded by `MAX_CLAIM_IOMEM_MINTS`=192 (the
256 MiB window = 128 × 2 MiB + the ROM row's slack) with
`MAX_DEVICE_BINDINGS`=256 covering mints+irq+dma+handle+anchor;
a claim that can't fit the bound refuses `ClaimError::Failed`
typed, never an edge. The e1000 arm's `VirtioDevice entry not
found` verdict and the §5.1 gate chain are unchanged.

### 32-K4 — the UC-leaf read-back (32-rev's check that PWT|PCD landed)

**K-pending (AMD box provisioning — user-owned).** A-32-1's contract
is that `gmem_map_iomem` installs a **UC** leaf — `NptPerms::uc()`
emits PWT|PCD on the NPT PTE (the DQ-32-2 fix inside A-32-1 scope:
`pte_bits` had no memory-type parameter). The read-back is the
kernel's own leaf-install record — the same `[SVM] NPT map range`
line the T run already printed — captured against the *KVM-walked*
NPT: under K the hardware walks these tables for real, so a missing
PWT|PCD would make the guest's `STATUS` read go through a WB-cached
leaf (wrong memory type to a device — the failure surfaces as a
stale/wrong read at 32-K1, but the leaf bits are the direct check).

**Expected evidence:** every IoMem install prints
`perms=0x800000000000001f` — decode: `P|W|U|PWT|PCD|NX` (bit3 PWT +
bit4 PCD set; bit63 NX; the WB-RAM installs beside them read
`perms=0x8000000000000007` — `P|W|U|NX`, no PWT/PCD — the contrast is
the check). Pins: the per-page IoMem lines show `hpa=0xc10a0000..`
(the real BAR0 pages) AND the `0x18` bits set; any IoMem leaf without
them is a finding — DQ-32-2's gap would have regressed.

**Invocation (run-ready):** the runner block verbatim; the check is
the grep over the boot log — `grep 'NPT map range' ... | grep hpa=0xc10a`
must show `perms=0x800000000000001f` on every line. Post-pass only —
no door exists to walk the NPT; the install-time print IS the
read-back (recorded at 32-rev as the named check).

**Verdict rule:** PASS = every guest-mapped IoMem leaf shows PWT|PCD
in the kernel's install record. A missing bit — or a leaf installed
with WB semantics — is a DQ-32-2 regression: record verbatim.

**33.5 promotion delta:** the leaf set is the grown mirror — expect
`hpa=0xc10a0000..0xc10bf000` (BAR0's 32 real pages) each at
`perms=0x800000000000001f`. BAR1/BAR3 are curated-absent guest-side
(unassigned-zeroed — no mirror leaves installed for them; the claim
set still holds their pages' IoMem caps at slots 72..107, and the
vblk claim's own `mmio=2` window rides at base 120 under ptvblk).
Any installed IoMem leaf without PWT|PCD is the same DQ-32-2
regression — the grep just names more pages now.

**34.5 promotion delta:** none — carried verbatim.

**35.5 promotion delta:** none — carried verbatim.

**36.7 promotion delta:** none — carried verbatim.

**37.4 promotion delta:** none — carried verbatim.

**38.4 promotion delta:** the read-back line's shape now varies
by leaf level — a PS-leaf install prints the leaf-appropriate
extent (`len=0x200000` PD / `len=0x40000000` PDPTE) rather than
`len=0x1000`; the UC perm bits are unchanged
(`perms=0x800000000000001f` — PWT|PCD set on every IoMem leaf at
every level). The grep names leaf sizes now; an IoMem leaf at
any granule without PWT|PCD is the same DQ-32-2 regression
class.

### 32-K5 — teardown/re-claim under a live guest

**K-pending (AMD box provisioning — user-owned).** The 32.4 teardown
ran on a never-entered Vm (its masks read `0x0`). The K counterpart
runs the pt teardown orderer — `QUIESCE → DETACH → DMA_UNMAP →
GMEM_UNMAP` (IoMem leaves first) → Frame free → anchor revoke — while
the Vm has `ever_entered=true` and non-zero run/flush masks: the
`GuestMemory` teardown then carries real run-CPU bits into the SVM
NPT flush (which under K executes for real instead of printing the
host-gated quarantine line), followed by the GCP-6 re-claim
handshake: `LEGS_DONE` → anchor revoked → caps-dead probes → init
re-claims at `gen+1` → `pt gen2 caps live gen=N` → a live `STATUS`
read on the gen-2 caps proves the device is claimable twice with the
guest's BAR contents torn down between claims.

**Expected evidence:** the pt markers in order — `pt teardown plan
steps=12` → `pt teardown run ok` → `pt caps dead (cfg+irq+iomem
refused)` → `[init-pt] re-claim gen=` → `pt gen2 caps live gen=N
STATUS=0x...`; teardown-side `[TEARDOWN]` records now carry
`ever_entered=true` and `run_cpu_mask != 0x0`, and the gmem flush line
shows the real NPT flush outcome (not the A4 host-gated quarantine —
record whichever the box produces); the `0x0`-mask variant remains a
finding, not an accepted outcome, on a Vm that ran.

**Verdict rule:** PASS = the full order lands with a live-guest
currency set, no `RevokeIndeterminate`, gen-2 caps live. Any
out-of-order step, a surviving cap, or a lost mask is a finding —
record verbatim, promote nothing.

**33.5 promotion delta:** the teardown orderer is byte-identical-
pinned over the grown set under T (steps=12, both postures, both
profiles); under `ptvblk` the re-claim generation reads `gen=4`
(e1000 claim, vblk claim, choreo re-claim — the pt-only profile keeps
`gen=3`). The live-guest mask expectation is unchanged; 33-K3 below
extends the same leg to the driver-grade model.

**34.5 promotion delta:** under `ptvblk` the vblk record now genuinely
*attaches* (release 2→blocked → re-point blocked→3 — the claim domain
is a CSpace-stamped DID, so teardown's DETACH leg is a real door on
it, not a no-op); the orderer's shape, the gen=4 re-claim, and the
live-guest mask expectation are unchanged.

**35.5 promotion delta:** under `ptvblk` the vblk record's teardown
legs are now real doors over the live arc — the QUIESCE step runs the
row-61 hardware leg on the attached domain (`[P35-QUIESCE] did=<n>
cleared=1` → `pt vblk quiesce=Ok` → `pt vblk detach=Ok`), and the
gen-2 re-claim re-acquires a device whose prior claim attached
THROUGH A DRAIN (`[P35-DRAIN]` on the live PHASE4-held binding) — the
vblk re-claim reads `gen=5` under ptvblk (e1000 claim, vblk claim,
e1000 choreo re-claim `gen=4`, vblk re-claim `gen=5`; the pt-only
profile keeps `gen=3`). The teardown plan's step count grows over the
arc (the TCG run printed `pt teardown plan steps=40` — record the
box's verbatim count); the orderer's shape and the live-guest mask
expectation are unchanged.

**36.7 promotion delta:** the teardown plan now also retires any
live MSI bindings the choreo left bound — the minted cap's death
frees the band index + vector + IRTE (36.3's reap/unbind legs);
the `pt msi … cap dead=1` probes on the 36.4 runner are the
T-evidenced close-out. The orderer's shape and the live-guest mask
expectation are unchanged.

**37.4 promotion delta:** the re-claim cycle now has the
faulted-terminal arm — a domain driven to
`Quarantined`+`containment_confirmed` reclaims through the A-16-5
gate, never a quiesce door (the `quiesce refused`/`settle quiesce
refused` pair is the verbatim terminal posture, TCG-evidenced at
37.2); a `Quarantined`-unconfirmed domain wedges by design
(DQ-37-3(a) — retained + re-enqueued, never freed). Record
whichever the box's guest shape produces.

**38.4 promotion delta:** the teardown orderer's IoMem unmaps are
leaf-granular (whole/head/tail/interior-split at `granule_bits`
— the §9 pass cannot tear a leaf with a 4 KiB unmap), and the
gen-2 re-claim re-mints under DDENV v2 occupancy — a v1-era
reader refuses by version compare, fail-closed. Under the ptgpu
profile the re-claim generation covers the GPU + input claim
sets too — the choreo's verbatim gen count and the orderer's
step count grow accordingly; record the box's verbatim values.
The live-guest mask expectation is unchanged.

## The parked Phase-33 legs — the driver-grade surface (plan row 33.5)

### 33-K1 — stock-Linux `e1000e` probe under the curated model

**K-pending (AMD box provisioning — user-owned).** The 33.3 surface
work buys exactly this leg: a *stock* driver probing the
passed-through e1000. The guest is the DQ-31-8-carried
`tools/linux-guest/` Linux payload (same recipe as 31-K1 — produced
at this first K-capable phase); the vmm holds the pt claim and the
guest sees only the curated shadow: an **INTx-only function** —
MSI(`0x05`)/MSI-X(`0x11`) spliced out of the cap chain
(`hidden=2 excised@0xd0 excised@0xa0`, verified under TCG at 33.4),
`PCI_EXP` real-and-read-only, BAR0's real full 128 KiB extent (the
mirror installs all 32 UC leaves at the guest-chosen GPA), BAR1/BAR3
unassigned-zeroed (guest writes drop `Excised`), and BAR2's I/O-port
window `BarIo`-recorded — the shadow serves the real dword read-only
and e1000e never enables it (`pci_enable_device_mem` /
`IORESOURCE_MEM` only — the DQ-33-2 probe evidence).

**Expected evidence** (`kernel/logs/r35-k/r33-k-e1000e.log`):

- the guest's enumeration of `00:02.0` reading the real
  `0x8086:0x10d3` dword0 through the shadow's CF8/CFC-served chain —
  cap list terminating clean, no MSI/MSI-X cap reachable;
- `modprobe e1000e` → probe → **link up** — the driver binds on INTx
  alone and never requests MSI/MSI-X (they are absent — a request
  would be a model bug, not a driver choice);
- register I/O against BAR0's real pages — zero `Npf` on the mirrored
  band, zero `Excised`-wedge in the vmm's records (a BAR1/BAR3 probe
  write dropping `Excised` is expected, not a violation);
- the INTx chain end-to-end is 32-K2's — it rides the same boot under
  the real driver's RTE programming (the first unauthored writer —
  the n-32-1 convention below applies).

**Invocation (run-ready):** the pt-delta runner block above with the
Linux payload staged per the 31-K1 recipe; `modprobe e1000e` from the
guest's `/init` (or the initramfs tool set) after boot.

**Verdict rule:** PASS = the stock driver binds and brings the link
up against the real device with MSI/MSI-X never requested. A wedged
probe, a fallback caused by a capability the model excised, or an
`Npf` on the mirrored band is a finding — record verbatim, promote
nothing.

**34.5 delta:** none — carried verbatim.

**35.5 delta:** none — carried verbatim.

**36.7 delta — the excision is lifted; the leg's driver-choice
expectation updates.** DQ-33-4 closed at 36.4: the curated shadow
no longer splices MSI(`0x05`)/MSI-X(`0x11`) — the guest sees the
authored chain (`cap@0x98:0x11` leading, `PCI_EXP` still
real-and-read-only, the BAR policy unchanged). The stock `e1000e`
probe may therefore *select* MSI/MSI-X on the box — a driver taking
the MSI path against the authored caps is the leg's new evidence
shape, not a failure (the vmm's MSI program lands the bound
remappable pair into the table; delivery itself is 36-K2's floor).
The pinned verdict updates verbatim: PASS = the driver binds and
brings the link up against the real device — whichever IRQ mode it
selects is recorded verbatim; a wedged probe, an `Npf` on the
mirrored band, or a fallback caused by a cap the model serves
wrong is a finding. (An MSI-mode bind also exercises the n-32-1
conventions below under the real driver's RTE programming.)

**37.4 delta:** none — carried verbatim. (The driver-choice
question is unchanged; the authored MSI/MSI-X caps stand.)

**38.4 delta:** the stock-driver surface gains a device class —
the ptgpu profile's `virtio_gpu`/`virtio_input` probes against
the claimed GPU + input endpoints are 38-K-1's own legs; this
leg's e1000e expectations stand verbatim (authored MSI/MSI-X
caps served, driver-choice recorded verbatim).

### 33-K2 — the roadmap's blk-provider chain (the literal milestone, K-gated verbatim)

**K-pending (AMD box provisioning — user-owned).** The roadmap's
Phase-33 text verbatim — on the merged tree's devices: the `vmm`
claims the virtio-blk endpoint `0000:00:03.0` (record `0x1800` —
under `ptvblk` the vmm spec's third request at base_slot 120;
`virtio_blk_driver`'s identical request resolves `DEVICE_CLAIMED`
verbatim, blk evidence absent in that profile only) →
`SYS_DMA_ATTACH_DEVICE` → DMA-identity domain → Linux's stock
`virtio_blk` drives it as `/dev/vda` → `vbridge` exports it over the
vsock conn (the 31-K2/31-K3 wire) → the D3↔vsock thread serves it →
`vfs` mounts it.

**Expected evidence** (`kernel/logs/r35-k/r33-k-blk.log`): the chain
in order — `[loader] claim delivered … base=120` for the vblk record,
the attach verdict line verbatim — **now expected `pt vblk
attach=Ok`** (34.5 delta below; a refusal at the released binding is
a regression, not an expected halt) — `virtio_blk` probe/bind +
`/dev/vda` appearing in the guest, a known-pattern block read
round-tripping through `vbridge` export → D3 → `vfs` mount.

**Verdict rule:** PASS = the whole chain lands. **The attach step is
bound by the prerequisite note below** — until Phase 34's
boot-attachment quiesce/detach lands, the leg is expected to halt
verbatim at `re-point 00:03.0 2→3 refused (not quiesced)` and the
downstream steps stay unobserved: record where the chain stops,
promote nothing.

**34.5 delta — the prerequisite resolved; the chain's expectation
updates.** Phase 34 landed the boot-attachment quiesce/detach as the
claim-authorized release inside `SYS_DMA_ATTACH_DEVICE` (the
`[P34-RELEASE]` journal; DQ-34-1(a)/P34-R2), TCG-evidenced at 34.3 —
`pt vblk attach=Ok` / `pt vblk detach=Ok`, 3/3 under IR-on
(`kernel/logs/r34-3/`). The chain now expects **`attach=Ok` before
the `virtio_blk` probe evidence** — the prerequisite's binding clause
is discharged (see the re-pointed note below); a verbatim halt at the
old frontier is a regression to record, not the expectation. The
downstream steps (vbridge export → D3 → `vfs` mount) stay the leg's
own K-gated surface — they consume the attach, they are not
TCG-proven by it.

**35.5 delta — the chain's attach/quiesce expectations update.** The
attach step's expectation is now the DRAIN chain on a live held
binding — `[P35-PROBE] … observed=true` → `[P35-DRAIN] … disarmed=true
revoked=1 probe=true` → `attach=Ok` (35.3, IR-on, 3/3); the
kernel-side quiesce of an attached domain is a real hardware leg now
(`SYS_DMA_DOMAIN_QUIESCE` → `[P35-QUIESCE] … cleared=1`), and a
revoked attached domain drains through `claim_drain_entry`
(Quarantined+confirmed → freed — the permanent-wedge arm closed).
The idle-binding `P34-RELEASE` path remains the delegate where the
binding was never driven live — a `P34-RELEASE` on the ptvblk cell
means the live-drive legs didn't land; record verbatim. The
downstream steps (vbridge export → D3 → `vfs` mount) stay the leg's
own K-gated surface — they consume the attach, they are not
TCG-proven by it.

**36.7 delta:** none — carried verbatim. (The vblk MSI path is
36-K2's own leg; the provider chain's export/session shape is
unchanged.)

**37.4 delta:** the parked hardware campaign's 37-HW-4
(`kernel/logs/r37-hw/NOTES.md`) is this leg's silicon twin — `vmm`
LDD + sacrificial-device passthrough + Linux drive +
BLK-CONF-if-NVMe, verbatim from roadmap 37.4; the K leg's
virtio-model expectation is unchanged — the HW leg consumes the
real-device half.

**38.4 delta:** none — carried verbatim. (The blk chain's
attach/quiesce expectations stand; the ptgpu claims ride the
same drain machinery without touching this leg's wire.)

### 33-K3 — teardown/re-claim under the driver-grade model

**K-pending (AMD box provisioning — user-owned).** The 32-K5 sequence
re-run with the guest having run the driver-grade program (33-K1's
bound e1000e and/or 33-K2's vblk chain): the pt teardown orderer —
`QUIESCE → DETACH → DMA_UNMAP → GMEM_UNMAP` (IoMem leaves first) →
Frame free → anchor revoke — executes against a Vm whose driver had
real device state, then the GCP-6 re-claim at gen+1 and a fresh
probe re-binding the stock driver on the gen-2 caps.

**Expected evidence:** the 32-K5 marker set verbatim — `pt teardown
plan steps=12` → `pt teardown run ok` → `pt caps dead` → `[init-pt]
re-claim gen=` → `pt gen2 caps live gen=N` — plus the driver-grade
edges: the guest's unbind/rmmod ordering observed (record verbatim —
Linux's e1000e `remove` path is the first unauthored teardown
writer), no `RevokeIndeterminate`, and the re-claimed device serving
a second `modprobe` cleanly.

**Verdict rule:** PASS = the full order lands over a live
driver-loaded guest, gen-2 caps live, no indeterminate revokes. Any
out-of-order step, surviving cap, or wedged re-probe is a finding —
record verbatim, promote nothing.

**34.5 delta:** the gen-2 re-claim now re-acquires a device whose
prior claim *attached* (not merely held) — the detach on teardown
runs the real door over the CSpace-stamped claim domain; the marker
set and the orderer's shape are unchanged.

**35.5 delta:** the gen-2 re-claim now re-acquires a device whose
prior claim attached THROUGH A DRAIN and detached through a real
quiesce — the QUIESCE verb in the orderer runs the row-61 hardware
leg over the attached domain (`quiesce=Ok` precedes `detach=Ok`),
and the drain's disarm + fault-probe is what made the live re-point
provable. The marker set and the orderer's shape are unchanged.

**36.7 delta:** none — carried verbatim. (The MSI binding
teardown joins the re-claim cycle — see 32-K5's 36.7 delta.)

**37.4 delta:** none — carried verbatim. (The faulted-terminal
reclaim posture rides 32-K5's 37.4 delta; the driver-grade
re-claim expectations stand.)

**38.4 delta:** the driver-grade teardown/re-claim rides the
leaf-granular unmap machinery (32-K5's 38.4 delta) and the
ptgpu profile's additional claim generations; the marker set
and the orderer's shape are unchanged.

## The parked Phase-34 leg — the roadmap's N1/net-provider milestone (plan row 34.5)

### 34-K1 — the LDD `net` provider and the N1 frame-service contract (the roadmap's Phase-34 text verbatim, K-gated)

**K-pending (AMD box provisioning — user-owned).** The roadmap's
Phase-34 milestone is deferred wholesale — the merged tree's Phase 34
is the boot-attachment handoff it presumes (now landed); the net
milestone itself is recorded here run-ready, verbatim, every leg
guest-observing (the plan's carries table: "every leg is
guest-observing … This phase lands the prerequisite the milestone
presumes"). The roadmap text verbatim — Track-E, first *new* device
class, delivered by Linux per R-RM-1; **no native NIC driver is
written** (the `e1000` stub remains a claim fixture only):

- **R-34-1 N1 contract (`shared/src/n1_contract.rs`, additive):** a
  frame-level service (`HELLO`, `TX_FRAME`, `RX_FRAME`, `LINK`,
  `ERR`) over Endpoint IPC with a shared-frame ring for payloads
  (Frame delegation, no new kernel type — the R0_8 §7.3 pattern).
  Ethernet frames only; no IP awareness in the contract.
- **R-34-2 Where TCP/IP lives:** in Linux. INV-POSIX keeps sockets
  out of the kernel; the roadmap keeps them out of *native userland*
  too until a consumer exists. Native components needing the network
  consume N1 frames via a thin `net` client or — preferably — run
  *inside* Linux. Recorded as a CRIT-DECAY (a) watch-item.
- **R-34-3 Guest NIC = passthrough of the QEMU `e1000`/`virtio-net`
  endpoint** already claimable (Phase 26.8), driven by stock Linux.

Roadmap steps verbatim: **34.1** N1 contract + NET-CONF v1 harness
(loopback provider on H; frame echo, MTU bounds, ERR taxonomy) — H;
**34.2** `vbridge` net export (AF_PACKET raw socket on the
passed-through NIC; TX/RX over vsock; link state) — K; **34.3** the
`vmm` N1 provider thread (registry publication `net`; DOMAIN_SERVICE
slot reuse or a second service band — additive slot_layout extension,
disjointness pins) — H+K; **34.4** NET-CONF against the LDD provider
(QEMU user-net backend echo — `-netdev user` + guest ping/ARP visible
at N1) — K; **34.5** native `netecho` conformance client (test-only,
not a product) — H+K.

**Exit verbatim:** NET-CONF green against the LDD provider on **K**;
N1 ratified additively; zero native NIC code. Out of scope: IP/TCP in
native userland; Wi-Fi; multi-queue.

**Expected evidence** (`kernel/logs/r35-k/r34-k-net.log` — plus
whatever the future net phase names): the N1 contract exercised over
the vsock conn (the 31-K2/31-K3 wire — same downstream-consumer
posture as the blk export); the passed-through NIC claimed and
attached under the claim-domain mechanism Phase 34 landed — the
guest's NIC DMA domain is the K analog of the `ptvblk` `attach=Ok`
chain (`P34-RELEASE`-equivalent release → re-point → attach) — then
`vbridge` net export → NET-CONF green on K → `netecho` conformance.

**Verdict rule:** PASS = NET-CONF green against the LDD provider on
K with zero native NIC code. The boot-attachment prerequisite this
milestone presumes is LANDED (34.3); every guest-observing leg stays
K-pending until the box — record verbatim, promote nothing.

**35.5 delta:** none — carried verbatim. (The claim-domain mechanism
this milestone presumes is now the *full* lifecycle — attach can
retire a *live* held binding via the drain, and quiesce/detach are
real doors on the claimed domain; the `P34-RELEASE`-equivalent note
in the expected evidence reads `P35-DRAIN` where the binding is live.
Every guest-observing leg stays K-pending.)

**36.7 delta:** none — carried verbatim. (The net milestone's
presumed kernel machinery is complete — claim, attach-through-
drain, authored INTx, and now per-vector MSI mints; every
guest-observing leg stays K-pending.)

**37.4 delta:** none — carried verbatim.

**38.4 delta:** none — carried verbatim.

## The parked Phase-35 legs — the roadmap's lifecycle milestone (plan row 35.5)

### 35-K1 — lifecycle under live services (the roadmap's Phase-35 text verbatim, K-gated)

**K-pending (AMD box provisioning — user-owned).** The merged tree's
Phase 35 is the kernel live-binding lifecycle the roadmap's Phase-35
presumes — the quiesce/drain/re-provision arc **landed** (the drain
record below); the roadmap's own text is recorded here run-ready,
verbatim, every guest-observing leg K-gated (the plan's carries
table: the H/T portion is the kernel arc 35.1–35.4 proved; the
guest-observing portion is the box's). The roadmap text verbatim —
"Lifecycle under live services: LDD death, quiesce, revoke,
re-provision" (Track: R0.8 §4 lifecycle + Phase-19/20 carry-overs;
"the claim model's typestate … has only been exercised on a
synthetic driver"):

- **35.1** Fault matrix: guest panic, `vbridge` exit, `vmm`
  runner-thread fault, `vmm` control-thread fault,
  SystemManager-initiated revoke — expected typestate path for each,
  pinned as markers — **H+T+K**. *Kernel prerequisite re-pointed:*
  the revoke legs now land on the landed lifecycle — a revoked
  attached domain drains inside `claim_drain_entry`
  (Quarantined+confirmed → `complete_drain_entry` frees it — the
  permanent-wedge arm closed), and a revoked *live held* binding is
  retired by the next same-owner attach's `drain_held_binding`
  (disarm → revoke → probe → detach). The guest-panic / thread-fault
  legs' expected typestate paths ride these drain points
  (`SYS_PROCESS_EXIT` / `SYS_CNODE_REVOKE` — door-boundary contexts,
  DQ-35-2(a)); the guest-observing half of every row stays K.
- **35.2** Service withdrawal semantics: `blk`/`net` registry entries
  withdrawn on provider death; `vfs` client observes `D3_OP_ERR
  device-io` then reconnect-or-fail policy (client-side, no wire
  change) — **T+K**. The kernel half of provider death is the
  claim-drain arc above; the client-observing half stays K.
- **35.3** Device re-provision after LDD death: quiesce → detach →
  `IoMem` guest-unmap → revoke → reclaim → re-claim by a fresh `vmm`
  → Linux reboots and re-serves; `Failed`-needs-hardware-reset
  remains a named refusal on T — **T+K**. *Kernel prerequisite
  re-pointed — LANDED:* the kernel arc is the milestone itself —
  revoke-live → `drain_held_binding` → gen-2 re-claim → re-attach →
  `[P35-QUIESCE]` → `detach` (35.3, IR-on, 3/3, `kernel/logs/r35-3/`);
  `Failed`-needs-hardware-reset stays a named T refusal (the
  `UnsafeToEnable`/`HardwareTimeout` refusals are its kernel form).
  The fresh-`vmm` and Linux re-serve halves are guest-observing — K.
- **35.5** Teardown storms: N spawn/kill cycles under `-smp 4`; leak
  checks on Frames, IoMem windows, DmaDomain slots, Interrupt
  singletons — **T**. (Roadmap-classed T; under TCG the teardown
  storm runs the landed orderers over the real quiesce/drain verbs
  — `pt teardown plan steps=40` is the grown fixture shape.)
- **35.6** Deferred-teardown items from R0_5 §9 revisited live
  (live-`Vm`-count shutdown, cross-CPU `vmclear` doorbell stays
  Intel-gated) — **K**.

**Exit verbatim:** every row of 35.1 reaches its pinned terminal
state on T (native provider) and K (LDD); 35.5 leak-free over ≥ 50
cycles; G-19-1 closed. **Out of scope verbatim:** hardware reset of
a wedged device (HW, → 37).

**Expected evidence** (`kernel/logs/r35-k/r35-k-lifecycle.log` —
plus whatever the future LDD-death phase names): the fault-matrix
rows' pinned terminal states with the drain markers as the kernel
half — `[P35-DRAIN] … disarmed=true revoked=1 probe=true` on a
live-binding retire, `[P35-QUIESCE] did=<n> cleared=<n>` on the
attached-domain quiesce, `Quarantined`→freed on the claim-drain arm;
the `vfs`-observed `D3_OP_ERR device-io` and reconnect policy on the
provider-death rows; the fresh-`vmm` re-claim and Linux re-serve on
35.3; ≥50 teardown-storm cycles leak-free on 35.5; the deferred
items' live verdicts on 35.6.

**Verdict rule:** PASS = every 35.1 row reaches its pinned terminal
state on T AND K, 35.5 leak-free over ≥50 cycles, the re-serve chain
lands on 35.3. The kernel arc is TCG-evidenced (`kernel/logs/r35-3/`);
every guest-observing leg stays K-pending — record verbatim, promote
nothing.

**R-LDD-8's "one LDD" posture — the H/T half recorded.** AD-3's
R-LDD-8 (verbatim): *"A single LDD hosts all passed-through devices
until Phase 35 proves device re-provision across LDD death. Splitting
into per-class LDDs is a 1.x topic (DQ-RM-2), not a Phase-28..42
deliverable."* The proof's two halves split on the H/T-vs-K line this
phase: the **kernel re-provision arc** — revoke a live held binding →
drain it inside the attach door → re-claim → re-attach → quiesce →
detach — is H/T-proven (host pins + 3/3 TCG under IR-on); the
**across-LDD-death** half — a provider's death driving the same arc
while a *guest observes* withdrawal and re-serve — stays K-pending
(these legs). Until the box lands, the single-LDD posture holds
verbatim; the drain record below is what the arc now looks like from
the kernel side.

**36.7 delta:** none — carried verbatim. (The lifecycle arc
this phase rides is unchanged; the MSI bindings a live claim
accumulates retire inside the same teardown orderers — 32-K5's
36.7 delta.)

**37.4 delta:** the lifecycle set the guest legs can now meet
includes the faulted terminal — TCG-evidenced at 37.2 (`Active ->
Quarantined fault_count=1 containment_confirmed=true` under the
default budget); under K the storm legs (37-K1/37-K2 below)
exercise the same transitions under contention. The
service-withdrawal/re-serve expectations stand.

**38.4 delta:** the lifecycle set the guest legs can now meet
includes the ptgpu claims — the GPU + input endpoints ride the
same drain/quiesce/re-claim arc with chunk-granular claim sets;
and the roadmap-38.3 reset-policy proviso (no FLR-less
re-provision claims) is 38-HW-4's verbatim leg on silicon — the
`Failed`-needs-hardware-reset named refusal stays its kernel
form here.

## The parked Phase-36 legs — the interrupt-door completion surface (plan row 36.7)

### The 36.1 landed mechanism (T-evidenced elsewhere — carried verbatim from r36-k's first form)

`SYS_VCPU_KICK` (A-36-1, ABI row 76): the async vcpu interrupt door.
The door resolves a `Vcpu`+WRITE cap under the `SYS_VCPU_PAUSE`-shaped
owner gate and latches `kick_pending` on the vcpu object — never
spinning on the vcpu latch (`try_lock` only for the dying refusal).
The vcpu's `resident_cpu` mirror (published at `run` entry, cleared
at teardown of the arm) names the IPI target: `Parked` or mirror
`VCPU_RESIDENT_NONE` → flag only; mirror names a cpu →
`send_vcpu_kick_ipi(logical)` posts `VCPU_KICK_IPI_VECTOR` (254 —
250 = preemption, 251 = TLB shootdown, 252 = pull-task, 253 =
`IRTE_ATTACH_VECTOR` host side, 255 = APIC spurious). The IDT stub
`isr_254` EOI's only; the armed INTR intercept (DQ-29-8) forces the
`#VMEXIT`, and the `svm_vcpu_run` fold consumes the flag BEFORE the
exit-code translation — the run reports `VCPU_RUN_EXIT_KICK` (16),
never a host-vector `ExternalInterrupt` (DQ-36-2(a)). A parked kick
consumes at the next run entry, before backend dispatch — the same
chain TCG evidences verbatim.

### K-36-1 — resident kick interrupts an in-flight `vmrun` (new at 36.1 — carried verbatim)

**K-pending (AMD box provisioning — user-owned).** With the vcpu
resident (a `vmrun` in flight — the window that doesn't exist on
Devin hardware), `SYS_VCPU_KICK` must: latch `kick_pending`, read the
resident mirror, and post `VCPU_KICK_IPI_VECTOR` (254) at that cpu.
The armed INTR intercept forces the exit; the fold consumes the flag
and reports `VCPU_RUN_EXIT_KICK` (16) — never a host-vector
`ExternalInterrupt` carrying 254 (DQ-36-2(a)). **Pin:** a kicked
in-flight run returns `exit=KICK` and no `EXTERNAL_INTERRUPT` exit in
the log carries vector 254 (254 as an exit vector is a finding — the
fold consumed nothing). Invocation: the kick-legs' runner block
above; the kick legs in `vmm_smoke` drive it — under KVM the
parked-kick legs stay valid verbatim and the resident window opens
once real `vmrun`s run. If a dedicated resident-kick leg is wanted
beyond the natural ordering, `vmm_smoke` can kick from a second
thread while thread A sits in `vcpu_run` — the door's typed refusals
and flag semantics are already T-evidenced, so the K leg adds only
the IPI/fold observation.

**37.4 delta:** none — carried verbatim.

**38.4 delta:** none — carried verbatim.

### K-36-2 — kick-under-load ordering (new at 36.1 — carried verbatim)

**K-pending (AMD box provisioning — user-owned).** A kick issued
while the cpu is deep in the guest window must still surface class 16
promptly — the IPI lands on the resident cpu and the fold consumes at
the next `#VMEXIT`, so the contract is "the current or next run
observes the kick" (P36-R2: the door returns on latch+IPI, not on the
exit). Record: kick→exit latency if observable on serial ordering,
any coalesced-kick stream under repeated kicks, and ordering vs the
host-tick `ExternalInterrupt` leg (30-k K-3 — a kick that lands in
the same window as a tick reports KICK, not the tick's vector; the
tick is still observed on a subsequent run or a later window, never
lost — record whichever ordering the box produces and promote neither
way).

**37.4 delta:** none — carried verbatim.

**38.4 delta:** none — carried verbatim.

### 36-K1 — the roadmap's Phase-36 guest legs (the roadmap's Phase-36 text verbatim, K-gated)

**K-pending (AMD box provisioning — user-owned).** The roadmap's
Phase-36 is the interrupt-door completion phase — the kernel halves
landed this phase (kick door, per-vector mint, IRTE authoring,
authored RTE) and every guest-observing leg is the box's. The
roadmap's guest legs verbatim, each kernel prerequisite re-pointed at
the landed mechanism:

- **Resident kick under load / kick ordering vs injected
  interrupts** — *prerequisite LANDED:* `SYS_VCPU_KICK` (row 76)
  latches + posts the resident IPI; the consuming run reports
  `VCPU_RUN_EXIT_KICK`=16, never a host-vector `ExternalInterrupt`
  (DQ-36-2(a)). *Legs:* K-36-1/K-36-2 above — an injected interrupt
  racing a kick resolves to whichever the fold observes first (the
  kick consume precedes exit-code translation, so a kick+inject
  window reports KICK then the inject on the next run — record the
  ordering verbatim).
- **Guest-observed MSI-X delivery + `VM_INJECT` latency** —
  *prerequisite LANDED:* `SYS_INTERRUPT_MSI_BIND` (row 77) mints the
  per-vector singleton and authors the remappable IRTE; the vmm
  writes the pair into the real MSI-X table through the claim's
  IoMem and arms the function through the bounded `SYS_DEVICE_CFG`
  write (36.4). *Leg:* the guest's own arm + a real completion —
  the bound notification's badge delivered, then the kick→`VM_INJECT`
  latency observed. On TCG the floor is arm-only (36-K2's verbatim).
- **MSI-X storm** — *prerequisite LANDED:* the reserved vector band
  (`MSI_VECTOR_BASE`=152, `COUNT`=16) + `(claim,index)` dedupe +
  band-exhaustion refusals (H-pinned at 36.3). *Leg:* a multi-vector
  MSI-X device under sustained delivery — per-vector routing,
  dedupe under churn, band behavior at the `COUNT` edge.
- **The ptvblk/e1000 guest-visible cap-chain behavior** —
  *prerequisite LANDED:* DQ-33-4's excision lifted at 36.4 — the
  authored MSI/MSI-X caps serve in the guest-walked chain
  (`cap@0x98:0x11` leading). *Leg:* a real guest's enumeration of
  `00:02.0`/`00:03.0` — the chain it selects (INTx vs MSI vs MSI-X)
  recorded verbatim; 33-K1's e1000e probe carries the stock-driver
  half.
- **INTx authored-trigger behavior under a real guest** —
  *prerequisite LANDED:* A-36-3 authored trigger/polarity/dest
  (36.5) — `rte=authored(dest=0,level=1,low=0)` on the bound GSI-11.
  *Leg:* 36-K4 below.

**Verdict rule:** PASS = the guest legs land their pinned shapes on
the box; every guest-observing row stays K-pending — record verbatim,
promote nothing.

**37.4 delta:** none — carried verbatim.

**38.4 delta:** the cap-chain/device-set legs' class widens —
QEMU's virtio-gpu-pci carries MSI + MSI-X both (`vectors=3`),
so the MSI/MSI-X legs gain the GPU's table (38-K-3 is the
delivery leg's sibling subject); the m-36-2 MSI(0x05) dead
letter's re-disposition is pinned against the GPU's real cap
set at 38.8 — until then the legs ride the authored MSI-X path
unless a leg proves otherwise.

### 36-K2 — MSI/MSI-X delivery on real silicon (the 36.4 delivery floor)

**K-pending (AMD box provisioning — user-owned; the real-silicon leg
of the roadmap's MSI delivery exit — Phase 37/HW's front edge).**
Prerequisite — LANDED at 36.3/36.4: the bind door mints + authors,
the vmm programs the real MSI-X table through the claim's IoMem, and
the bounded `SYS_DEVICE_CFG` write arms the function's MSI-X engine —
**the arm reaches silicon state**. The TCG delivery floor, verbatim
(`kernel/logs/r36-4/ptvblk/intremap-1/`, 3/3):

```text
[IOMMU][VT-d] IRTE authored bdf=0000:00:03.0 sid=0x18 index=254 vector=0x99 table=0x…
[vmm_smoke] pt msi vblk bound addr=0xfee01fd0 data=0x0
[vmm_smoke] pt msi vblk msix table[1] wrote addr=0xfee01fd0 data=0x0 readback=0xfee01fd0
[SYSCALL] SYS_DEVICE_CFG: msix mc bdf=0000:00:03.0 off=0x98 enable=1 fmask=0
[vmm_smoke] pt msi vblk msix arm mc=0x80000000 readback=0x80018411
[vmm_smoke] pt msi vblk doorbell ok
[vmm_smoke] pt msi observed badges=0x0          # delivery never observed on TCG
[vmm_smoke] pt msi cap dead=1 / pt msi vblk cap dead=1
```

(e1000 MSI arm verbatim beside it: `IRTE authored bdf=0000:00:02.0
sid=0x10 index=255 vector=0x98` → `pt msi e1000 bound
addr=0xfee01ff0 data=0x0` → `ack re-armed` → `dup refused
rc=0xfffffffffffffff0` → `cap addr/data write
verdict=MsiProgrammed`. Zero `pt msi inject` records on any boot —
QEMU 6.2's emulated virtio-blk MSI-X delivery never fires the posted
write through its VT-d model; non-firing is the documented floor,
never a fabricated marker.) **Leg:** the same sequence on real
silicon — the doorbell's completion posts the remappable write, the
IDT entry (vector 0x99) resolves the binding, `signal_and_consume`
delivers the badge: the positive form prints `pt msi inject index=1
vector=0x99` + `pt msi observed badges=0x20000000000`-class bits
(badge `1<<41`). Runner/verdict shape: the pt-delta K runner above
under ptvblk+intremap=1; PASS = a bound badge observed — anything
else (a different vector, a VT-d fault record, silence) is recorded
verbatim, never promoted.

**37.4 delta:** the leg is now also the roadmap's 37.5 verbatim
— the parked hardware campaign records it as 37-HW-5
(`kernel/logs/r37-hw/NOTES.md`), consumed unchanged and
cross-referenced rather than duplicated; on the AMD box the IR
side binds against the AMD-Vi IR table once 37-HW-3's IR sub-leg
exists — until then the §5.1 absent-IR refusal is the verbatim
floor. The TCG floor text and the PASS shape stand.

**38.4 delta:** this leg's sibling subject for Phase 38 is
38-K-3 below — MSI-X delivery through the GPU's table on real
silicon; the TCG floor text stands verbatim (delivery was never
observed even on e1000/vblk), and on the ptgpu boot the GPU's
own `msix arm …` rows join the floor record when 38.2 lands.

### 36-K3 — `SYS_INTERRUPT_MSI_BIND` authored IRTEs under `intremap` on real VT-d

**K-pending (AMD box provisioning — user-owned; the mechanism is
TCG-evidenced, real-VT-d behavior is the K leg).** Prerequisite —
LANDED at 36.3: `IrteBand` (kernel-owned index band above the
direct-mapped sid ceiling, top-down free list) + `encode_irte_authored`
(SVT=ALL/SQ=FULL bound to the real sid) + `program_msi_irte` +
IEC invalidation + the sid-indexed parked entry untouched (P36-R3).
TCG floor verbatim: `IRTE authored bdf=0000:00:02.0 sid=0x10
index=255 vector=0x98` / `bdf=0000:00:03.0 sid=0x18 index=254
vector=0x99`, bound addrs `0xfee01ff0`/`0xfee01fd0`, the `intremap=0`
named refusal `pt msi e1000 refused rc=0xffffffffffffffef`
(`SYS_ERR_MSI_IR_ABSENT`, fail-closed — never a compat-format
message) with `irte_authored_count=0` pinned. **Leg:** on real VT-d
the authored entries must verify + deliver — (a) the doorbell's MSI
hits the authored remappable IRTE and posts (36-K2's evidence); (b)
a guest that guesses a foreign IRTE index faults on SID verification
(fail-closed by hardware — DQ-36-4(a)); (c) the sid-indexed parked
entry is untouched. Runner/verdict shape: the pt-delta K runner;
PASS = authored delivery + the foreign-index fault record; record
verbatim whatever the unit produces.

**37.4 delta:** on the campaign's AMD box this leg's IR half
binds against the AMD-Vi IR table — `IntRemapEn` absent from
`encode_control_enable` today (F-15-9) means the AMD twin first
needs 37-HW-3's IR sub-leg; the VT-d form stays the leg as
written. Record verbatim.

**38.4 delta:** none — carried verbatim. (The IRTE-authoring
mechanism is backend-locked; the AMD-box IR caveat in the 37.4
delta stands — the ptgpu devices' MSI-X binds ride the same
`SYS_INTERRUPT_MSI_BIND` door.)

### 36-K4 — INTx authored-trigger behavior on a real APIC

**K-pending (AMD box provisioning — user-owned; authored RTE
programming is TCG-evidenced, real-IOAPIC behavior is the K leg).**
Prerequisite — LANDED at 36.5 (A-36-3): MADT ISO records →
`AuthoredIrqConfig{dest,polarity,trigger}` → the `Interrupt` cap's
authored dword → `SYS_INTERRUPT_BIND` programs the authored RTE shape
(`configure_irq_shaped`), masked-on-bind preserved. TCG floor
verbatim (`kernel/logs/r36-5/`): `[P36-ISO] overrides=5` +
per-override lines, `[P27-IRQ] author … verdict=Authored { gsi: 11,
trigger: Level, polarity: ActiveHigh }`, `Bound IRQ 11 …
rte=authored(dest=0,level=1,low=0)`, and the authored-behavior legs
(`authored masked-level pended pend=0x800` → `delivered pend=0x0`;
`authored masked-edge dropped pend=0x0` → `edge re-assert injected`).
**Leg:** the authored RTE lands on a real IOAPIC — the e1000's GSI-11
line asserts level/high (not the ISA edge/high default), delivery
into the guest rides 32-K2's chain, and a real driver's RTE
programming (33-K1) is the first unauthored writer the n-32-1
conventions govern. Runner/verdict shape: the pt-delta K runner;
PASS = authored RTE observable + INTx delivery end-to-end under the
authored shape; record verbatim.

**37.4 delta:** none — carried verbatim. (The authored-RTE
mechanism is APIC-side, backend-neutral; the AMD box's IOAPIC is
the same surface.)

**38.4 delta:** none — carried verbatim.

## The parked Phase-37 legs — the storm evidence TCG cannot produce (plan row 37.4)

**Both legs are `-smp`-gated by construction — recorded run-ready,
never simulated.** The contended legs need real AP concurrency and
`-smp` is unreachable on this box: every SMP bringup chain fails
safe to BSP-only on `MissingInvariantTsc` (CPUID 0x80000007 EDX bit
8; QEMU TCG refuses `invtsc`; no `/dev/kvm` —
`kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt` verbatim).
The reclaim half of the storm surface stays the **G-19-1**
deferred-evidence carry verbatim (the dedicated reclaim thread,
R-20-1, stays deferred — the storm legs exercise the *door-boundary*
drain under contention, never a new reclaim context). Single-CPU
runs of either leg produce nothing — a `-smp 1` attempt is a
non-observation, not a floor.

### 37-K1 — the contended fault-drain storm (new at 37.4)

**K-pending (AMD box provisioning — user-owned).** The leg: while
vcpus run on multiple cpus, drive a storm of device faults against
the drain — multiple claim-minted domains faulting concurrently
(the 37.2 mechanism replicated across domains: armed queues at
unmapped IOVAs on live-attached claims + doorbells → the IOMMU's
fault registers), interleaved with the door-boundary drains
(`drain_faults` at every DMA-family door — rows 60–69, GETFAULT
first). Under contention the drain must keep its contract verbatim:

- each fault record delivered exactly once to the resolving DID —
  `dma_domain_by_iommu_did` (`space.rs:4493`) →
  `dma_domain_process_fault` (`space.rs:4512`) — never delivered to
  a foreign domain, never duplicated;
- `DrainStats` accounting honest under storm —
  delivered/marked/unresolved/deferred/overflows reconcile against
  the records the unit actually logged;
- the drain budgets honored — `FAULT_DRAIN_PASS_BUDGET`=8 /
  `FAULT_DRAIN_DOMAIN_BUDGET`=`MAX_DMA_FAULT_LOG`=4 (`fault.rs`),
  overflow recorded rather than silently dropped;
- the §4.5 order never reordered by concurrency — record →
  re-point → domain invalidate → log → ack
  (`drain_unit_faults`, `intel_vtd.rs:1698`);
- lifecycle transitions serialized — a domain racing its own
  second fault observes the `Quarantined` no-op arm with the flag
  preserved (the monotonic `|=` the 37.2 lane landed), never a
  double quarantine; `Quiescing`+fault resolves
  `Quarantined`+unconfirmed per R-16-3;
- the `[P37-FAULT]` journal keeps causal order under interleave —
  record → DID → domain → lifecycle → verdict → stats.

**Prerequisite chain — all landed on the merged tree:** the
delivered arm's journal (37.1), the TCG milestone's single-domain
chain (37.2, `kernel/logs/r37-2/ptvblk-ir1/`), the lattice pins
(37.3 `r37_3` ×18 — transition matrix, fault-log/GETFAULT
semantics, `DEFAULT_FAULT_BUDGET`=1, the reclaim gates, the
notification-absent arm, claim-drain ↔ fault interplay).
**Runner/verdict shape:** the pt-delta K runner block above under
`-smp 4` with N faulting domains driven across the claim window;
PASS = every delivered fault lands the pinned chain and the stats
reconcile — any lost record, foreign-domain delivery, or reordered
journal is a finding recorded verbatim, never promoted.

**38.4 delta:** none — carried verbatim.

### 37-K2 — the domain-overlap storm (new at 37.4)

**K-pending (AMD box provisioning — user-owned).** The sister leg:
overlapping domain lifecycle operations under contention — a fault
landing on domain A while domain B is mid-quiesce or mid-claim-
drain; claim/revoke churn against the claim-drain lattice
(`space.rs:4036-4305`) while faults land mid-flight (the pinned
cells: mid-flight `Quiescing`/`Faulted` Retain + re-enqueue,
claimed-entry generation-exact queue ownership, post-free fault
delivery absorbed silently); concurrent `SYS_DMA_DOMAIN_GETFAULT`
polls against mutating fault logs (first-record semantics +
`u64::MAX` none-verdict, never a torn read). On TCG `-smp 1` the
interleavings the pinned cells name are unreachable — the K leg is
the first substrate where both `live==pre` commit gates can fail
for real. **Runner/verdict shape:** the pt-delta K runner under
`-smp 4`, the storm driver overlapping claim/drain/fault/GETFAULT
across domains; PASS = generation-exact delivery everywhere, no
fault delivered to a freed domain, no stale-snapshot commit — the
claim-drain ↔ fault cells' semantics under real preemption; record
verbatim.

**38.4 delta:** none — carried verbatim.

**The G-19-1 boundary, verbatim:** neither leg evidences the
deferred reclaim-thread question — the reclaim half of the storm
surface stays carried (PLAN-PHASE37 carries: "the dedicated thread
stays deferred; K/HW-parked — now also co-located with this
phase's fault-drain storm legs in r37-k").

## The parked Phase-38 legs — the LDD-display surface's guest half (plan row 38.4)

**All four legs are guest-executing — recorded run-ready, never a
claimed result.** The roadmap's Phase-38 is the LDD-display phase:
QEMU's emulated GPU + input endpoint set claimed by the `vmm` LDD
and passed through the claim → DDENV → cfg-shadow → BAR-mirror →
DMA-domain → MSI-X chain the prior phases landed. The TCG half is
the 38.2 ptgpu milestone (**in flight at branch time** — the
`pt gpu …`/`pt inp …` marker family is the emulated mechanism the
silicon leg re-proves, never silicon evidence, R-LDD-9); the
guest-executing half is the box's. The shared prerequisites: the
§2 K bound (KVM + svm/npt/nrip_save + nested), the guest image
(`tools/linux-guest` — the recipe is 38.6's; the boot is K), the
ptgpu profile's device surface, and — for the silicon twins in
`kernel/logs/r38-hw/NOTES.md` — the P38-R6 provisioning answer
(38-HW-1).

### 38-K-1 — Linux drives `virtio_gpu`/`virtio_input` → the Buildroot framebuffer console (the roadmap's 38.1 guest half)

**K-pending (AMD box provisioning — user-owned).** The claimed
emulated GPU + input endpoints passed through to the Linux guest —
record ids `0x2000`/`0x2800`/`0x3000` (virtio-gpu-pci@addr=4.0,
virtio-keyboard-pci@5.0, virtio-tablet-pci@6.0; BDF packed
`dev<<11`, base_slots ≥128 under the re-declared `VMM_CLAIM_SPAN`)
— with stock `virtio_gpu` + `virtio_input` binding them and the
Buildroot rootfs bringing the framebuffer console up on the
emulated display path. The roadmap's own shape verbatim: Linux
drives `virtio_gpu`/`virtio_input`, a Buildroot framebuffer
console comes up — the guest half; the kernel half is the landed
claim arc + the 38.2 ptgpu milestone's TCG floor. TCG refuses
`invtsc` (MissingInvariantTsc) so no guest executes on Devin
hardware — the K bound.

**Prerequisite chain:** the §2 K bound (KVM + svm/npt/nrip_save +
nested); the guest image (`tools/linux-guest` recipe — 38.6
authors it; until it exists the leg records the missing image
verbatim); the ptgpu profile landed (the `pt gpu …`/`pt inp …`
arc TCG-evidenced); a display backend on the launch — the display
legs drop `-display none` for a real backend (`-display gtk` or
`-vnc :0` — record which the box produces; the framebuffer
evidence is the display's own pixels plus the guest's `fb0`
records).

**Expected evidence** (`kernel/logs/r38-k/r38-k-gpu.log`, or the
boot log annotated):

- the guest's enumeration of the three records reading real
  dword0s through the shadow — `0x1af4`-vendor virtio ids
  recorded verbatim (whatever the box serves — never pinned to a
  number);
- `virtio_gpu` probe/bind + `fb0` appearing (`[drm]`/`fbcon`
  dmesg lines verbatim), `virtio_input` binding the two input
  endpoints (`input: …` records);
- the framebuffer console live on the display backend — `/init`'s
  banner visible on the emulated monitor (screendump/vnc record;
  the serial record carries the same banner via the guest's
  `console=` ordering — record both);
- zero `Npf` on the mirrored bands — the `max_hostmem` band is
  UC IoMem leaves at object granule (the 128 × 2 MiB installs);
  the ROM window serves the `0x30` probe's authored extent with
  decode-enable held clear;
- the MSI-X arm rows for the GPU's table (`vectors=3` on QEMU's
  virtio-gpu-pci) — arm verbatim, delivery is 38-K-3's floor.

**Invocation (run-ready):** the pt-delta K runner block above
under `--features ptgpu` with the device triple on the launch and
a real display backend substituted for `-display none`; the
guest's cmdline/initramfs per the `tools/linux-guest` recipe.

**Verdict rule:** PASS = the stock drivers bind and the
framebuffer console comes up on the emulated display with zero
`Npf` on the mirrored bands. A wedged probe, a shadow value the
drivers can't use, an `Npf` inside the bands, or a console that
never lights is a finding — record verbatim, promote nothing.

### 38-K-2 — the apps-layer run on the `tools/linux-guest` image (the roadmap's 38.5 boot half — K)

**K-pending (AMD box provisioning — user-owned).** The roadmap's
Phase-38 exit half verbatim: the `tools/linux-guest` image booted
under the LDD arc — the apps layer runs on the linux-guest image
(the roadmap 38.5 boot half; **38.6 authors the recipe** per
DQ-38-5(a) — Buildroot; the recipe's host-side build is
evidence-of-recipe on H, the boot is K). The boot rides the ptgpu
claim set: the image's stock `virtio_gpu`/`virtio_input` probe is
38-K-1's surface; this leg is the boot + the apps-layer
invocations the recipe names.

**Prerequisite chain:** the §2 K bound; **the image exists**
(38.6 — until then the leg records `tools/linux-guest` absent
verbatim, never substitutes another rootfs); the ptgpu profile
landed; the recipe's own named invocation (its boot command +
expected markers are the recipe's text, recorded verbatim when it
lands — this record points at the recipe rather than inventing
one).

**Expected evidence** (`kernel/logs/r38-k/r38-k-apps.log`): the
bzImage + initramfs boot to `/init` under the claim set live; the
recipe's app-tier invocations land their pinned markers (the
recipe's own row — a shell session, a vsock round-trip where the
recipe names one, the apps it stages); the pt arc stays live
through the session (no `Npf` wedge, no lost claim).

**Invocation (run-ready):** the recipe's boot command verbatim —
the pt-delta K runner is its carrier class; the recipe names the
payload paths (`target/linux-guest/bzImage` + `initramfs.cpio`
per the DQ-31-8-era convention, or whatever 38.6 writes).

**Verdict rule:** PASS = the image boots and the recipe's
app-tier invocations land; anything else is a finding — record
verbatim, promote nothing.

### 38-K-3 — MSI-X delivery through the GPU's table on real silicon (36-K2's sibling subject)

**K-pending (AMD box provisioning — user-owned; the silicon leg
is the parked campaign's subject).** The 36-K2 leg verbatim —
above — with the subject swapped to the GPU's MSI-X table: bind →
authored remappable IRTE → the vmm writes the bound pair into the
real table through the claim's IoMem → the bounded
`SYS_DEVICE_CFG` msix-mc write arms the function → doorbell →
badge. The TCG arm is recorded (36-K2's floor: `msix arm
mc=0x80000000 readback=0x80018411`, `observed badges=0x0`, zero
`pt msi inject` — **delivery was never observed even on
e1000/vblk**, the documented TCG limit); the GPU's table adds a
second delivery subject (`vectors=3` on QEMU's virtio-gpu-pci —
multi-index where the card carries them). On the AMD box the IR
half still waits on 37-HW-3's IR sub-leg (`IntRemapEn` absent
from `encode_control_enable` — F-15-9); the §5.1 absent-IR
refusal is the verbatim floor until then.

**Runner/verdict shape:** the pt-delta K runner under the ptgpu
profile + `intremap=1` (the VT-d leg); on real silicon it is the
parked campaign's leg — `kernel/logs/r38-hw/NOTES.md`
cross-references it. PASS = a bound badge observed through the
GPU's table (`pt msi inject index=<n> vector=…` +
`observed badges=`-class bits). Anything else (a different
vector, a fault record, silence) is recorded verbatim, never
promoted; the arm-only TCG floor is never fabricated into
delivery.

### 38-K-4 — the 2 MiB/1 GiB leaf path under a running guest (the PS-bit machinery's live half)

**K-pending (AMD box provisioning — user-owned).** TCG proves the
machinery structurally — install/walk/translate/unmap at leaf
granule (the r38_1 pins: whole-leaf maps, head/tail/interior
splits, `granule_bits` accounting, `InvalidGpa` on misaligned
gpa-or-phys); a guest's live traffic through a PS-bit leaf is
the half TCG cannot produce. The leg: the GPU's 256 MiB
`max_hostmem` window claimed (128 × 2 MiB caps under DDENV v2
occupancy) and mirrored at a leaf-aligned guest GPA; the guest's
own reads/writes/DMA through the band exercise the PS leaves on
the KVM-walked NPT — plus the 1 GiB arm wherever a window admits
a 1 GiB-aligned span.

**Expected evidence:**

- the install-time records in leaf form — `NPT map range`
  lines with leaf-appropriate extents (`len=0x200000` PD leaves;
  `len=0x40000000` where a 1 GiB span admits) at
  `perms=0x800000000000001f` UC — record the box's verbatim
  shape (32-K4's 38.4 promotion delta is the read-back leg);
- live traffic through the band — the guest's writes land on
  the device (a VRAM-class window's reads return the device's own
  values through a 2 MiB leaf); zero `Npf` inside the mapped
  band; an `Npf` at a hole between leaf windows is the expected
  split behaviour — recorded verbatim;
- the leaf-surgery half on unmap: a 4 KiB unmap cannot tear a
  leaf — the orderer's unmaps land in leaf units
  (`granule_bits` recorded per mapping); a misaligned
  `gmem_map_iomem` draws the typed `InvalidGpa` with nothing
  committed.

**Runner/verdict shape:** the pt-delta K runner under ptgpu;
PASS = guest traffic through a real PS leaf lands byte-correct
with the leaf-level install records — a leaf torn by a 4 KiB
unmap, an `Npf` inside a leaf, or a missing PWT|PCD bit is a
finding — record verbatim, promote nothing.

## The attach-under-K prerequisite — RESOLVED at Phase 34 (the landed mechanism)

**The r33-k binding note, verbatim — now discharged.** Phase 33 ended
at —

```text
[IOMMU][VT-d] IRTE programmed+IEC bdf=0000:00:03.0 sid=0x18 index=24 table=0xbf0b000
[IOMMU] authorized guest-candidate domain id=3 root=deferred
[IOMMU] re-point bdf=0000:00:03.0 2→3 refused (not quiesced)
[IOMMU][VT-d] IRTE cleared+IEC bdf=0000:00:03.0 sid=0x18 index=24
[DMA] SYS_DMA_ATTACH_DEVICE: VT-d unit failed its enable guards
→ pt vblk attach refused rc=0xfffffffffffffff8
```

(`kernel/logs/r33-4b/ir1/` ×3 — deterministic across boots.) PHASE4's
boot-time virtio-transport provision already holds `00:03.0` in
kernel DMA domain 2 ("broker provisioned virtio-blk" via the §5.2
boot-fixed private broker); re-pointing the device context to the
vmm's claim-minted domain requires the device quiesced, and the
claim-side detach/quiesce protocol for the boot attachment **was**
Phase-34 scope — and it landed.

**The landed mechanism (34.1/34.2, ratified P34-R2 / DQ-34-1(a)).**
`SYS_DMA_ATTACH_DEVICE` now carries the release inline: after
`issue_dma_attachment` (the claim authorization — the 33.4b
live-same-owner-generation predicate, proven there) and after the
target DID resolves (`open_authorized_domain`), the door surveys the
live assignment — `assignment_domain(bdf)` naming a DID no CSpace
`DmaDomainObject` stamps is the capless boot-held proof — and runs
`release_held_binding(bdf, live_did)`: `detach_and_deprogram` —
`unprogram_device_context` (IRTE drop + blocked CE re-point +
domain-scoped invalidate) strictly before `set_blocked_domain` —
then journals `[P34-RELEASE] bdf=… old_did=… new_did=blocked`.
Hardware strictly before bookkeeping; the manager-side liveness gate
(domain `mappings` empty AND the handoff entry's `queue_armed` false)
refuses a live binding typed rather than approximating it (the
drain+fault-probe handoff is Phase-35's 35.3 shape); every refusal
upstream of the release leaves the boot binding byte-identical (an
IR-off `rc=0xfffffffffffffff9` never severs it — `p34_release_count=0`);
a released-then-failed attach parks the device in the blocked domain
+ journal (DQ-34-4(a) — no restore: a resurrected binding after a
retired claim is dishonest); `attach_and_program_device` re-programs
the IRTE the release dropped and `set_iommu_domain_for_bdf` re-stamps
the handoff entry on success (P34-R3).

**The milestone — TCG ptvblk under `intremap=1`, 3/3 identical**
(`kernel/logs/r34-3/ptvblk/intremap-1/`, `run-r35-pt-tcg.sh`):

```text
[IOMMU][VT-d] IRTE programmed+IEC bdf=0000:00:03.0 sid=0x18 index=24
[IOMMU] authorized guest-candidate domain id=3 root=deferred
[IOMMU][VT-d] IRTE cleared+IEC bdf=0000:00:03.0 sid=0x18 index=24
[IOMMU][VT-d] context cleared bdf=0000:00:03.0 sid=0x18 did=Some(2)
[P34-RELEASE] bdf=0000:00:03.0 old_did=2 new_did=0
[IOMMU][VT-d] IRTE programmed+IEC bdf=0000:00:03.0 sid=0x18 index=24
[IOMMU] domain id=3 root=0x… backend=IntelVtd
[IOMMU][VT-d] context programmed bdf=0000:00:03.0 did=3
[vmm_smoke] pt vblk attach=Ok
[IOMMU][VT-d] IRTE cleared+IEC / context cleared did=Some(3)
[vmm_smoke] pt vblk detach=Ok
```

**Binding rule, updated:** the K legs above now *expect* `attach=Ok`
on the vblk arm under IR-on — `attach=Ok` is the milestone's evidence
shape, not a finding; a halt at the old frontier (`re-point … refused
(not quiesced)`) is a regression to record, never the expectation.
Under IR-off the IRTE gate still refuses one gate earlier
(`rc=0xfffffffffffffff9`, the release never fires) — the
side-effect-free-refusal posture is pinned, not lifted. The e1000
arm's `VirtioDevice entry not found` at `with_entry` is unchanged.

**Release-semantics edge cases (named at 34.5, dispositioned in
PLAN-PHASE34's carries):** (i) a claim-revoke *between* release and
attach is unreachable — the whole door body runs under the single
`CAP_SPACE.lock()` (issuance → capless survey → release → attach →
DID stamp), so no claim or revoke verb can interleave inside the
window; a revoke after the completed attach composes with the
claim-anchor cascade unchanged (R0_8 §9 — post-handoff the device
sits in a CSpace-owned domain and the drain/revoke machinery applies
verbatim). (ii) Re-attach to the boot domain's identity is impossible
post-handoff by construction — kernel DMA domain 2 has no CSpace
`DmaDomainObject`, so no door can ever name it (the same caplessness
that made it releasable); domain 2 stays a kernel-held artifact — the
§5.2 documented exception, DQ-34-2(a).

## The live-binding drain prerequisite — RESOLVED at Phase 35 (the landed mechanism)

**The r34-era open half, verbatim — now discharged.** Phase 34 ended
with the manager-side liveness gate refusing *live* held bindings —
`release_held_binding` returned `UnsafeToEnable` when the domain's
`mappings` were non-empty OR the handoff entry's `queue_armed` was
set, and "the drain+fault-probe handoff is Phase-35's 35.3 shape"
was the named deferral. Two more arms the phase closed:
`SYS_DMA_DOMAIN_QUIESCE` on an *attached* domain refused outright
(`UnsupportedBackend` → `Quarantined`+unconfirmed — and a deferred
drain on that claim re-enqueued forever: the permanent wedge), and a
claim-revoked attached domain had no path to freed.

**The landed mechanism (35.1/35.2, ratified P35-R2/P35-R3, DQ-35-1(a)/
DQ-35-2(a)/DQ-35-3(a)/DQ-35-4(a)/DQ-35-5(a)).** The lifecycle arc is
three surfaces: (a) `SYS_DMA_DOMAIN_QUIESCE` on an attached domain now
runs the real §3.2 hardware leg — `quiesce_attached_hardware_leg`
(`cap/space.rs`: per-device CE→blocked re-point + the domain-scoped
flush via `quiesce_domain_devices`, `[P35-QUIESCE] did={} cleared={}`)
gated on `pre_lifecycle ∈ {Created,Active}` + attached, and the claim
records the verdict once in `DmaDomainClaim.hardware_quiesce`
(Ok→Quiesced+confirmed / Err→Quarantined+false — never re-decided);
(b) `claim_drain_entry` runs that same hardware leg inside the claim's
`CAP_SPACE.lock()` hold at the ratified drain points
(`SYS_PROCESS_EXIT`, `SYS_CNODE_REVOKE` — the door-boundary contexts
of DQ-35-2(a), not a new reclaim thread — the G-19-1 question is
dispositioned there), so a revoked attached domain drains to
`Quarantined`+confirmed → `complete_drain_entry` frees it and the
permanent-wedge arm is closed; (c) `SYS_DMA_ATTACH_DEVICE` threads
`space` into `drain_held_binding(bdf, live_did, space)` — the live
arm: liveness pair (`armed_notify_for_bdf` AND non-empty `mappings`)
→ an *idle* binding delegates to `release_held_binding` (the
`[P34-RELEASE]` path preserved) → the provability gate refuses
`UnsafeToEnable` BEFORE any leg when drain can't be proven (armed
without notify / no probe build) → `disarm_queue_for_bdf` clears
`queue_armed` + cuts `iommu_domain` in one `VIRTIO_DEVICES.lock()`
hold → `revoke_domain_mappings` → doorbell + the bounded 4M-iteration
FSTS fault-probe (`[P35-PROBE]`, the `drain_faults` pass) →
`detach_and_deprogram` ALWAYS (probe-fail is `HardwareTimeout`,
denied-but-intact) → the `[P35-DRAIN]` journal. Hardware strictly
before bookkeeping; every refusal upstream leaves the live binding
byte-identical.

**The milestone — TCG ptvblk under `intremap=1`, 3/3 identical**
(`kernel/logs/r35-3/ptvblk/intremap-1/`, `run-r35-pt-tcg.sh`):

```text
[vmm_smoke] pt vblk live map iova=0x40020000        # gen-1 drives the PHASE4-held binding live
[PHASE4] dma translation verified (IOVA != HPA)
[vmm_smoke] pt vblk live armed
…
[init-pt] vblk anchor revoked                     # the DQ-35-4(a) revoke mid-live
[init-pt] vblk re-claim gen=5                     # gen-2 re-claim re-mints the domain
[vmm_smoke] pt vblk gen2 dma_map iova=0x8000000 ok  # (×2)
[IOMMU][VT-d] IRTE programmed+IEC bdf=0000:00:03.0 sid=0x18 index=24 table=0xbf1c000
[IOMMU] authorized guest-candidate domain id=2 root=deferred
qemu-system-x86_64: vtd_iova_to_slpte: detected slpte permission error (iova=0x40020180, level=0x1, slpte=0x0, write=0)
qemu-system-x86_64: vtd_iommu_translate: detected translation failure (dev=00:03:00, iova=0x40020180)
[P35-PROBE] bdf=0000:00:03.0 fsts=0x00000002 frcd=0x40020000:0xc000000600000018
[IOMMU][VT-d] drain unresolved unit=0 frcd=0 did=Some(1) reason=0x0106 iova=0x40020000 sid=0x0018
[IOMMU][VT-d] drain pass records=1 delivered=0 unresolved=1 marked=0 deferred=0 overflow=0
[P35-PROBE] bdf=0000:00:03.0 did=1 observed=true records=1
[IOMMU][VT-d] IRTE cleared+IEC bdf=0000:00:03.0 sid=0x18 index=24
[IOMMU][VT-d] context cleared bdf=0000:00:03.0 sid=0x18 did=None unit=0
[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0 disarmed=true revoked=1 probe=true
[IOMMU][VT-d] IRTE programmed+IEC bdf=0000:00:03.0 sid=0x18 index=24
[IOMMU] domain id=2 root=0xfe40000 backend=IntelVtd
[IOMMU][VT-d] context programmed bdf=0000:00:03.0 did=2 aw=1 slpt=0xfe40000 ce@0xbf1b180
[vmm_smoke] pt vblk attach=Ok
[P35-QUIESCE] did=2 cleared=1
[vmm_smoke] pt vblk quiesce=Ok
[IOMMU][VT-d] IRTE cleared+IEC bdf=0000:00:03.0 sid=0x18 index=24
[IOMMU][VT-d] context cleared bdf=0000:00:03.0 sid=0x18 did=None unit=0
[vmm_smoke] pt vblk detach=Ok
[vmm_smoke] pt vblk gen2 quiesce=Ok
```

(`old_did=1`/`did=2` here vs `old_did=2`/`did=3` at 34.3 — the boot
held-domain id and the issued id are allocator-order artifacts; the
35.3 tree's orphan-reclaim of `id=1` shifted both. Record the box's
verbatim values.) The probe's `records=1 … unresolved=1` is a real
device-side translation fault observed mid-drain — the revoked
binding's last in-flight DMA landing in the FRCD, which is exactly
what the bounded probe + `drain_faults` exist to observe
(n-34-2's posted-write window: documented-unfenceable, dispositioned
at 35.4).

**Binding rule, updated:** the K legs above now *expect* the
`[P35-DRAIN]` chain on the vblk arm under IR-on wherever the held
binding was driven live — `drain → attach=Ok → [P35-QUIESCE] →
quiesce=Ok → detach=Ok` is the milestone's evidence shape, not a
finding; `P34-RELEASE` remains the expected journal only where the
binding was never armed (the idle delegate), so a `P34-RELEASE` on
the ptvblk live-drive cell means the drive legs didn't land — record
verbatim. Under IR-off the IRTE gate still refuses one gate earlier
(`rc=0xfffffffffffffff9`, the drain arm never runs —
`p35_drain_count=0`/`p35_quiesce_count=0`/`p34_release_count=0` on
all three refused runs) — the side-effect-free-refusal posture is
pinned, not lifted.

**Drain-semantics edge cases (named at 35.5, dispositioned in
PLAN-PHASE35's carries):** (i) a disarm-vs-fault race *inside* the
drain window is unreachable for door-side verbs — the whole attach
door body runs under the single `CAP_SPACE.lock()` (issuance →
capless survey → drain → re-point → DID stamp), so no claim/revoke/
arm verb can interleave; a *device-side* fault racing the window is
what the bounded probe + closing `drain_faults` exist to observe
(the 35.3 log's `unresolved=1` above) — n-34-2 documented-
unfenceable. (ii) Re-arm after a *refused* drain: a pre-leg refusal
is byte-identical side-effect-free; a post-leg refusal is
denied-but-intact — `disarm_queue_for_bdf` already cut
`iommu_domain`, and `mark_queue_armed` can re-set `queue_armed` but
never re-stamps the domain, so a later `dma_map_and_record`'s
Some-check refuses on `None` — only a claim-authorized attach
re-stamps (`set_iommu_domain_for_bdf`). (iii) A second claimant
mid-drain is unreachable — it serializes at the same
`CAP_SPACE.lock()` hold that owns the whole door.

## The parked Phase-39 legs — the lifecycle fault-injection campaign's live half (plan row 39.6)

The 39.6 lane runs the lifecycle surface under injected faults on the
post-removal tree. Its T half lands on TCG (`tools/run-r39-6-tcg.sh` —
the `pt fault2` marker family over `ptvblk`×{ir0,ir1}: the refused
attach/map on the quarantined domain, the re-provisioned second
domain's own delivered fault through its own GETFAULT, the settle and
re-detach verdicts — every verdict byte-verbatim under
`kernel/logs/r39-6/ptvblk-ir{0,1}/`) plus the host-side
injected-fault cells of `kernel/tests/r01a-host/src/r39_6.rs`. The
cells below are the ones TCG cannot produce: they need either real
concurrency (two cores interleaving the legs — `-smp` is unreachable
on TCG per the DQ-29-1 bound 37-K1/37-K2 carry) or a live silicon
IOMMU/programming sequence whose timing windows don't exist on the
emulated VT-d (QEMU services the fault + the door synchronously —
there is no real "device dies mid-leg" to observe). Each leg names
its trigger and the verdict family it records; none is evidence
until the box runs it.

The carrier is the Phase-39 launch block: the r30-k/r32-k carrier
verbatim (the `-machine q35 -device intel-iommu,intremap=…`
invocation of the conventions below) with the phase-39 kernel
feature set `r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm`
and the `ptvblk` init features — i.e. `tools/run-r39-6-tcg.sh`'s own
build/run shape with KVM enabled on the box and the `-accel tcg`
swapped for `-accel kvm`, `-cpu qemu64,+svm,+npt` for `-cpu host`.
The claim choreography (e1000 00:02.0 window 40..110, virtio-blk
00:03.0 record 0x1800) is unchanged; every leg below runs the same
`pt fault`/`pt fault2` arc the TCG cells run, plus the interleave
each names.

### 39-K-1 — drain begun, the device dies mid-leg (the mid-fail legs' live half)

**Trigger.** With the virtio-blk held binding armed and mapped (the
`pt vblk live` posture), issue the drain (`SYS_DMA_DOMAIN_QUIESCE` or
the release path) while a second actor force-removes the device —
QEMU monitor `device_del`/`device unplug` of the virtio-blk-pci at a
random point inside the drain's disarm→revoke→probe→detach window,
or the driver's own `VirtioDevice` teardown racing it. On TCG the
leg is un-forceable: the drain is a single-threaded bookkeeping pass
— no fault can arrive between its legs. On the box, the unplug's
register/MMIO failure lands mid-sequence.

**What it records.** Each seam's verbatim verdict — the leg in flight
fails with its own typed error (`leg=revoke` / `leg=probe` /
`leg=detach`), the `[P35-DRAIN-FAIL] bdf={} did={} leg={} …` journal
names the failed leg, and the binding resolves to a typed terminal
never a wedge: either the blocked-domain park (the drain's own
denied-but-intact landing) or the typed refusal with the idempotent
tail re-runnable on retry. The oracle is the same as the TCG cells' —
the journal shape + the post-state (`assignment_domain`, the armed
stamp, `mappings`) byte-identical expectations per leg.

**Verdict family.** `Err(RevokeFailed | HardwareTimeout | DetachFailed)`
at exactly one leg; the post-state is either fully blocked (probe-fail
path) or refused-with-binding-intact (revoke/detach-fail path); a
re-issued drain is the blocked no-op `Ok(())`.

### 39-K-2 — the bounded probe vs a still-armed queue (real-timing arm)

**Trigger.** Arm the queue (`pt vblk live` posture — the driver's
own queue live at drain time), then drain while the device is still
servicing the doorbell — the probe window's budget under a live
ring, on real silicon timing where the HW actually produces
completions. On TCG the probe arm either returns instantly
(bookkeeping) or can't produce a real timeout — the middle posture
(armed queue, real in-flight completions during the probe window)
is un-constructible. On the box the probe's bounded poll meets real
completions in flight.

**What it records.** Whether the probe observes the device go quiet
inside its bound (drain lands `Ok`) or the budget expires with the
ring still live (`probe_ok=false` → the shared detach tail runs
first — denied-but-intact — then `Err(HardwareTimeout)`); the
`[P35-DRAIN-FAIL] … leg=probe tail_ok={}` journal names the tail's
own verdict; the post-state is `blocked` either way — never a live
queue over a drained binding.

**Verdict family.** `Ok(())` with `probe=true` in the `[P35-DRAIN]`
journal, or `Err(HardwareTimeout)` with `leg=probe tail_ok=true` —
both leaves are sound; a `tail_ok=false` double-fault is its own
named outcome.

### 39-K-3 — gen-2 re-claim racing an in-flight drain (real-concurrency arm)

**Trigger.** Two cores: core A runs the drain (`SYS_DMA_DOMAIN_QUIESCE`
→ the full drain handshake); core B issues `SYS_DEVICE_CLAIM` on the
same device record at randomized points inside the drain's window —
the re-claim landing while the claim record is mid-tombstone
(`Indeterminate` between the revoked old gen and the minted new). On
TCG the host-side pins cover the lattice states (the r39_6 cell's
`Indeterminate`-then-`SYS_ERR_DEVICE_INDETERMINATE` verdict); the
interleave itself needs `-smp` — TCG cannot do SMP.

**What it records.** The generation-lattice verdict under a real
race: the re-claim observes exactly one of `Live(gen1)` (drain not
yet at the record), `Indeterminate` (drain mid-sever → typed refusal
`SYS_ERR_DEVICE_INDETERMINATE`, never a torn read), or `Failed`/new
`Live(gen2)` (drain committed). Never a torn generation, never a
claim granted against a half-severed binding, never a wedge —
`claim_state` is always one of the three lattice values verbatim.

**Verdict family.** `SYS_ERR_DEVICE_CLAIMED` (live gen1),
`SYS_ERR_DEVICE_INDETERMINATE` (mid-drain), or `Ok(gen2)` where
gen2 = gen1+1 (post-drain) — each a clean typed verdict; the failure
shape is any torn/indeterminate-read or a claim issued against a
binding whose `iommu_domain` stamp and `queue_armed` flags disagree.

### 39-K-4 — the teardown storm under recorded faults

**Trigger.** `-smp` cores all running the claim→map→fault→quiesce→
destroy→reclaim cycle concurrently over disjoint domains and devices
(the 37-K1 storm shape extended: each domain also processes its own
delivered fault before teardown). On TCG the single-core machine
serializes everything — the storm's contention is unreachable.

**What it records.** The drain stats' `delivered`/`unresolved`
arithmetic under the storm: delivered faults always land in exactly
one domain's `fault_log` (no double-count, no lost record), the
pending-reclaim queue's retain/re-enqueue discipline under churn
(an entry is never dropped, `pending_reclaim_len` never exceeds the
table bound), and teardown verdicts stay typed under contention —
a faulted domain's teardown refuses or waits, never half-frees.

**Verdict family.** `delivered == Σ per-domain fault_count` at every
observation; drain `Ok`/`Retain` verdicts typed; no panic, no leaked
domain, no stale `iommu_domain` stamp surviving a freed domain's
record.

### 39-K-5 — Quiescing + fault delivered in the transient window (m-35-3's live interleave)

**Trigger.** Issue `SYS_DMA_DOMAIN_QUIESCE` on a domain (lifecycle
enters `Quiescing` on the door), and have a second actor deliver a
fault (`SYS_DMA_DOMAIN_PROCESS_FAULT`-equivalent — on the box, a real
FRCD fault from the device mid-quiesce) inside the window between the
door's claim and its commit. The door's own discipline commits the
quiesce verdict only when `domain.lifecycle == claim.pre_lifecycle`
(the fault's transition wins — m-35-3's live_pre rule). On TCG the
fault leg is synchronous with the door — the window can't be hit.

**What it records.** The race's two legal leaves verbatim: (a) the
quiesce commits first — lifecycle lands `Quiesced`+confirmed, then
the fault upgrades it to `Quarantined`+confirmed (the delivered
record still lands — the fault's `|=` containment flag and the
typed transition journal); (b) the fault lands first — the domain is
`Quarantined`+unconfirmed, the quiesce's commit is suppressed
(lifecycle never regresses to `Quiesced`), and the door's caller
sees the quiesce `Ok` while the domain stands quarantined — the
transition is the fault's, not the door's. Never a lifecycle that
reads `Quiescing` after both legs complete, never a wedged
half-committed claim.

**Verdict family.** Terminal reads `Quarantined` (confirmed iff the
quiesce proof committed first) or `Quiesced` (only if the fault was
never delivered); the `[P37-FAULT]` journal + the door's own verdict
are each verbatim; a third outcome — a `Quiescing` residue or a
`containment_confirmed` cleared after being set — is its own named
failure (FINDING-39-6-2's door-side shape is the host-pin shape to
compare against).

## The I.3B re-attempt — the AMD column's half (roadmap-41.4 verbatim, authored at 41.4)

The roadmap's 41.4 line is verbatim: **"I.3B multi-AP KVM evidence
(the long-standing HOLD) re-attempted on both vendors — K"**. I.3B
is the standing R0.2B HOLD — `RING0_ROADMAP`'s R0.2B-I.3B row
("HOLD — host-gated; needs fresh multi-AP KVM runtime evidence not
producible in the QEMU/TCG sandbox") and `IOMMU_STATE.md`'s host-gated
open #2 verbatim: *"I.3B multi-AP KVM matrix (WS4-CANON-1 + T1
storm)"*. The re-attempt names a leg in each vendor column — this
one is the AMD half; KI-7 is the Intel half.

### I.3B-AMD — multi-AP KVM evidence re-attempted on the AMD box

**Trigger.** On the K-AMD box with `-smp` multi-vCPU SVM guests:
the R0_10 §6 matrix's (d)-classified rows re-run under real KVM —
**XCPU-7** (multi-AP real contention on the lock order as a whole —
TCG proves markers, not contention freedom), **L-IRQ-1** (real IRQ
injection under KVM — IRQ-taken locks never held at IF=1 by
preemptible kernel code), and the **multi-AP §9 teardown arcs**
(the `last_cpu`-≠-current teardown under real AP execution). The
fixture shape is the R0.2B R2 baseline's (WS4-CANON-1 + the T1
storm) run under KVM `-smp 4` — the TCG fail-safe
(`MissingInvariantTsc` → BSP-only fallback) is the floor, never the
evidence.

**Carrier.** The AMD column's launch blocks verbatim (the nested-SVM
KVM box, the DQ-29-1 gate above) plus `-smp 4`; the guests are the
SVM-arm vcpus the rest of the column drives.

**Verdict family.** Each (d) row's verdict lands verbatim —
contention evidence or its absence is recorded, never inferred;
`VALIDATION-ENVIRONMENT-LIMITATION` reclassification only on landed
runtime evidence; the HOLD's verdict trails the evidence and is
never the leg's assumption. A marker that fires under TCG but
cannot be produced under KVM multi-AP is recorded verbatim, not
promoted.

**Gate.** Not run — gated on the K-AMD box (the DQ-29-1 cpuinfo
block verbatim above) with multi-AP (`-smp`) execution.

## K-leg conventions (32-rev notes recorded at 33.5; n-32-2 + the authored bindings landed at 36.5)

### n-32-1 — IOAPIC `eoi` matches in-flight on the *current* RTE vector; masked asserts don't latch `irr`

Carried verbatim from `REVIEW-INTERNAL-PHASE32-2026-09-21.md`:
`vmm_smoke/src/pt/ioapic.rs` — `eoi` clears in-flight entries whose
recorded vector equals the vector decoded from the *current* RTE; a
guest that reprograms the RTE (vector, or a masked→unmasked+revector
sequence) between `notify` and `eoi` strands the in-flight entry —
every later `notify` hits the coalesce gate and the pin wedges until
`unbind`. Relatedly, `notify` returns `Masked` *before* latching
`irr`, so an edge-triggered assert arriving while masked is dropped
rather than pended (level-triggered self-heals on re-assert).
**Convention for the K legs:** both are model-semantics gaps on
guest-shaped writers the K legs exercise for the first time — record
the observed verdicts verbatim there before hardening; the flat-file
open item below is the landing place if a literal select/window
surface ever materializes. Applies to 32-K2's EOI leg and to 33-K1 —
the stock driver's IOAPIC programming is the first unauthored writer.


### n-32-1 — authored bindings landed at 36.5 (A-36-3)

The 36.5 INTx-authoring lane bound the convention's model arms: the
ioapic `notify` masked arm now keys on the *authored* trigger mode —
a masked level assert latches `pend` and delivers on the next
unmasked notify (`pt ioapic authored masked-level pended pend=0x800`
→ `authored masked-level delivered pend=0x0`); a masked edge assert
drops outright, `pend` untouched (`authored masked-edge dropped
pend=0x0` → `authored edge re-assert injected`). n-32-1's
masked-edge-drop and level-self-heal are thus authored-behavior legs
on `tools/run-r36-5-tcg.sh`. The `eoi` current-vector match is
unchanged — what hardening remains is still the K-leg observation
the convention names (a real driver's authored-trigger RTE
programming is 36-K4's surface).

### n-32-2 — the straddling-write flag convention (verbatim record, landed at 36.5)

The 32-rev noted that a write *straddling* a region boundary (e.g. a
dword at `0xFE` past the 256 B image, or a write spanning a BAR slot
edge) commits its in-region bytes and drops the rest **uncounted** —
the returned verdict is the acting class (`CommandForwarded`,
`MsixShadowed`, `BarProgram`, …), not a `DropClass`, so the histogram
shows a partially-applied write as fully applied. Convention adopted
(here and in `kernel/logs/r33-k/NOTES.md`): **flag-not-miss** — a
straddling write observed on a K leg is recorded verbatim as a
flagged observation (in-region bytes committed, out-of-region bytes
silently dropped), not scored as a histogram miss and not hardened
this phase; the model is mechanism, the authored writers don't
straddle. **36.5 binding:** unchanged — n-32-2 rides unchanged
because the IOAPIC RTE legs program whole lo/hi dwords
(`program_rte` writes the full pair); no straddling write exists on
the authored-trigger legs. The convention stays parked as the K-leg
rule.

### The 36.7 delivery-floor convention (new)

A leg whose mechanism lands but whose observable never fires on TCG
splits into **arm** (T-evidenced verbatim — the state write reaches
silicon shape) and **delivery** (K/HW — the guest-observed or
hardware-observed half). The 36.4 MSI floor is the standing example:
`msix arm mc=0x80000000 readback=0x80018411` is the arm's verbatim
floor; `observed badges=0x0` + zero `pt msi inject` is the delivery
half staying K. Convention: the floor text is recorded verbatim and
the delivery leg is named (36-K2) — never fabricated, never promoted
by the arm's landing.

## Open items the K phase settles at first boot

### The IOAPIC access-shape question — flat register file vs literal select/window

The model interprets the `0xFEC0_0000` page as the **indirect register
file laid flat** (index `i` at offset `i*4`; RTE pin n at `0x40+8n`/
`0x44+8n`) — a literal `IOREGSEL`/`IOWIN` select+window model is
*unexpressible* today: `Npf` exits deliver GPA+access-kind only (R0_8
§7.1), never the write value, and on the RAM-backed page the writes
land silently with only the last transaction surviving — a lo-then-hi
RTE burst would lose the lo half (the mod.rs note; flagged at 32.3).
The bare payload programs the flat layout because we author it — the
open question is what the *first real guest-shaped writer* does:
record at the first K boot whether the observed programming pattern
(the payload's flat writes are the authored baseline; any
select+window-shaped access observed — e.g. a future Linux driver's
`io_apic_write` pair — lands at offsets `0x00`/`0x10` as inert
scratch) matches the flat interpretation. **Candidate resolutions if
a literal select/window surface is ever needed:** (a) instruction
decode on the write-trap — the `Npf` lacks the value but the
faulting instruction's decode could recover it (heavier machinery;
the write must then fault — an unmapped shadow page, not the RAM page);
(b) authored-route bypass — the vmm authors the RTE itself (the pin
is already known: the authored line's vector policy is domain-side
state), making guest IOAPIC writes observational-only. **Decision
rule:** observed guest behaviour at first K boot decides; until then
the flat file is the contract (P32-R6 read through `mod.rs`).

### The R-LDD-5 order clarification (bookkeeping note — not a doc edit)

Recorded for K-run readers (flagged at 32.3, carried here): AD-3
R-LDD-5's prose orders the unmap leg "IoMem/GMEM→DMA→Frame free",
while **P32-R5's binding order governs** — `DMA_UNMAP` *before*
`GMEM_UNMAP` *before* Frame free (the order `teardown.rs` implements
and `r32_3` pins; IoMem guest-unmaps still precede the claim-anchor
revoke per A-32-1's §9 text). The AD-3 prose is descriptive; the
normative order is the ratified ruling's. **33.5 note:** the
status-tail append landed at 32.7 — AD-3 R-LDD-5's `*Status
(bookkeeping — Phase-32 32.7 sweep)*` block states the same order
clarification verbatim; the note here stays as the K-run reader's
pointer.

## Carries re-affirmed at 39.6 (see PLAN-PHASE39.md's carries table)

The 38.4 carries below stand verbatim except where noted — the
Phase-39 additions:

- **39-K-1..39-K-5** are this phase's own parked legs (the section
  above) — each named with its trigger; the TCG half of the campaign
  is `kernel/logs/r39-6/` evidence, never a substitute for these.
- **FINDING-39-6-1 / FINDING-39-6-2** (the campaign's two observed
  defects — the attach door's missing lifecycle gate; the refused
  quiesce stripping the monotonic `containment_confirmed` flag) are
  reported verbatim to the architect for corrective disposition —
  neither is fixed or papered over in this lane; the host pins record
  today's shape so a corrective lane flips them.
- The **31-K1..31-K6** legs close-as-moot under DQ-39-9(a) — the
  disposition table above names them; the other carried legs keep
  their subjects with the re-points recorded.
- The carried r38-k inventory's own carries (below) stand unchanged;
  the ptgpu milestone's TCG legs landed (39.4 re-ran the surviving
  grid byte-identical — `kernel/logs/r39-4-tcg/ptgpu-ir{0,1}/`).



- The carried legs' invocations keep their r30-k/r31-k/r32-k/r33-k/
  r34-k/r35-k/r36-k/r37-k destinations — under the phase-38 evidence
  step a copy also lands in `kernel/logs/r38-k/`; record whichever
  the box produces.
- `DECLARED_TEST_DEVICE_IRQ` 11→5 (32.2) stands — the freed GSI-11 is
  what minted the e1000's `Authored{11}` Interrupt cap the 32-K legs
  consume, now carrying authored `Level`/`ActiveHigh` config
  (A-36-3). The ptgpu devices' authored lines are whatever the box's
  MADT/ISO records name — recorded verbatim, never assumed.
- Row 72 (`SYS_VCPU_SREGS`, A-30-1) stays parked — DQ-31-3's trigger
  is "first K-capable phase opens"; this phase IS K-parked too, so
  the trigger is met only when the box lands — the allocation
  question re-opens at the K run, not before. Rows 78–79 stay
  reserved; the DMA-reserved rows 67–69 stay reserved verbatim —
  Phase 38 allocated **no** ABI row (A-38-1 amended row 74's
  contract text in place — `size_bits ∈ {12,21,30}` — never a new
  row; DDENV v2 is the shared-struct version bump, not a row).
- F-13/F-15 (IRQ fault drain / bind-ack leg unexecuted) — F-15's
  substance is twofold: the driver's IRQ loop stays K-pending
  (32-K2's end-to-end leg, carried unchanged), and the AMD-Vi
  backend gap is the parked campaign's substance — the emulated
  VT-d containment milestone landed at 37.2 without touching it
  (`kernel/logs/r38-hw/NOTES.md` re-points the DTE/IOTLB/IR legs via
  `kernel/logs/r37-hw/NOTES.md`; the emulated-AMD leg stays recorded
  as an option, never claimed — DQ-37-4(a)).
- **The containment verdict is T-evidenced end-to-end on the
  emulated backend** (37.2 milestone — `pt fault recorded` →
  `[P37-FAULT] delivered` → `Quarantined`+`containment_confirmed`
  → `drain delivered=1` + the refault/quiesce-refused edge cells);
  the real-silicon reading is 37-HW-3's verbatim via the parked
  campaign (`kernel/logs/r37-hw/NOTES.md`) and the contended form
  is 37-K1/37-K2 above. No leg promotes the emulated chain into a
  silicon claim (P37-R2/P37-R4, carried under P38).
- **36.4/36.5 + 37.1–37.3 + 38.1 records ride the K record
  verbatim** — delivery stayed unobserved on TCG and is the named
  K legs 36-K2 and now 38-K3 (the GPU's table — 37-HW-5 and the
  r38-hw GPU legs consume them, cross-referenced never duplicated);
  n-32-1's authored bindings + n-32-2's straddling-write rule + the
  §9.5 entry-consume currency note stand in the conventions block;
  `VCPU_KICK_IPI_VECTOR`=254's allocation is R0_E1-recorded; the
  monotonic `|=` `containment_confirmed` semantic and the
  Quarantined-unconfirmed fail-closed wedge (DQ-37-3(a)) are
  unchanged; A-38-1's machinery (chunk mint {12,21,30}, DDENV v2,
  the `0x30` ROM probe, PS-bit leaves) is H/T-evidenced by the
  r38_1 pin set — its guest-visible half is 38-K-4 and its silicon
  half is 38-HW-2.
- Open carries at 38.4 — the Phase-37 set verbatim plus this
  phase's own: **the roadmap's Phase-34 N1/net-provider milestone
  → the K phase** (34-K1 — every leg guest-observing); **the
  roadmap's Phase-35 lifecycle text → the K phase** (35-K1 — kernel
  arc H/T-evidenced); **the roadmap's Phase-36 guest legs → the K
  phase** (36-K1 + K-36-1/K-36-2 — kernel halves landed); **MSI
  delivery on real silicon → the campaign** (36-K2/36-K3 + 38-K3 —
  the arm is T-evidenced, delivery is the box's); **the bare-metal
  campaign → 37-HW + 38-HW** (`kernel/logs/r37-hw/NOTES.md` +
  `kernel/logs/r38-hw/NOTES.md` — the RX 7600 is r37-hw's named
  subject; r38-hw adds the GPU-specific shape and the P38-R6
  provisioning flag verbatim); **the contended fault-drain +
  domain-overlap storm evidence → the K phase** (37-K1/37-K2 —
  `-smp` unreachable on TCG; the G-19-1 deferred-evidence carry
  covers the reclaim half); **the ptgpu milestone → 38.2, in
  flight** (`pt gpu …`/`pt inp …` — absent at branch time; its
  marker spellings are the milestone's own when it lands); **the
  `tools/linux-guest` recipe → 38.6** (DQ-38-5(a) — Buildroot; the
  boot legs record the image absent until it exists); **the
  m-36-2 MSI(0x05) dead letter → re-dispositioned at 38.8**
  against the GPU's real cap set (MSI + MSI-X both on a GPU-class
  device); **vmm_smoke gaps flagged from 38.1 → 38.2's to
  reconcile** (`MAX_CLAIM_WINDOWS`=72 under-covers the kernel's 192
  bound; `pt_leg`'s `w.len/4096` per-page expansion pre-dates the
  chunk mint); **BLK-CONF stays out of scope** (no sacrificial
  block device provisioned — GPU + xHCI per the roadmap);
  **n-35-1's queue-index fix → a 37.x lane** (signature-touching);
  the `IPC_TIMEOUT_ARMED` COM1 print throttle → a hygiene carry;
  the in-init fb+PS/2 shell stays as the display-profile fixture
  (TRACK-U); `s5.1-ir` / A-30-1 / G-19-1 unchanged per the carries
  table.
## Intel column — the authored K-Intel set

Every leg below is authored at 41.4 per P41-R5: trigger + carrier +
verdict family + the provisioning gate verbatim (**"not run —
gated on Intel silicon"** — nested-VMX KVM or rented bare-metal;
logistics owner = the user, DQ-RM-6). The mechanism-level twins are
the ones the 41.1 census maps (a semantic twin exists only where
the census names one — no twin is invented); where a VMX mechanism
today is a typed refusal or absent provision, the leg records that
verdict verbatim as its floor. Nothing in this column is evidence.

### KI-1 — VMX runtime parity for `vmm` — the bare-payload shape (roadmap-41.1 verbatim)

**Trigger.** On the K-Intel box: the Phase-29-shape bare guest
payload — the no-OS guest blob that reads the passed-through
e1000's `STATUS` at the guest-chosen BAR GPA (the 32-K1 verdict
shape) — run under real VMX. The roadmap's leg is verbatim: "VMX
runtime parity for `vmm` — the bare-payload shape first".

**Carrier.** The K-Intel launch block — the AMD column's
`-machine q35 -device intel-iommu` shape with `-accel kvm -cpu
host` on vmx silicon (nested-VMX KVM or bare-metal) — through the
VMX run arm once it executes a `vmlaunch`. Today the arm is the
typed refusal — KI-5 records that floor verbatim.

**Verdict family.** The exit/decode verdicts per the 41.2 decode
contract: the payload's device reads land the expected `VmExit`
sequence (IO → `Io`, RDMSR/WRMSR → `Msr`, EPT faults →
`EptViolation`, halt → `Halt`, shutdown → `Shutdown`, anything else
→ `Unknown{raw}`) with the record's field semantics verbatim; the
leg's verdict is the observed stream vs the expected table, never a
pass/fail invented here.

**Gate.** Not run — gated on Intel silicon (nested-VMX KVM or
rented bare-metal; DQ-RM-6 owner: the user). Additionally gated on
the VMX run arm executing a `vmlaunch` — PG-41-1-2 names the arm's
current shape ("VMX vmlaunch is host-gated in A3" — a typed
refusal); this leg cannot produce exits until a vmlaunch lane
exists.

### KI-2 — VMX runtime parity for `vmm` — the domain-side `tools/linux-guest` `/init` form (roadmap-41.1 verbatim)

**Trigger.** The Buildroot/`tools/linux-guest` image booted to
`/init` under real VMX on the K-Intel box — the roadmap's "then the
domain-side `tools/linux-guest` `/init` form under VMX" verbatim.
The in-kernel linux-guest consumer is gone (39.4's removal), so the
carrier is the domain-side machinery verbatim — never a resurrected
in-kernel model.

**Carrier.** `tools/linux-guest` + `vmm_smoke` driven through the
surviving claim + vmm surface (the 38-K-2 carrier) on the K-Intel
launch block — `-machine q35 -device intel-iommu` under `-accel
kvm -cpu host` on vmx silicon.

**Verdict family.** Boot-to-`/init` + the domain-side probe
verdicts (the 38-K-2 shape under VMX): each observed exit decodes
per the 41.2 contract; the boot's markers land verbatim; a hang, an
untyped refusal, or a decode mismatch is a finding recorded
verbatim.

**Gate.** Not run — gated on Intel silicon (nested-VMX KVM or
rented bare-metal; DQ-RM-6 owner: the user); the same arm caveat as
KI-1 applies verbatim.

### KI-3 — EPT identity-DMA + VT-d attach `intremap=1` on a newer QEMU (the roadmap's K half)

**Trigger.** On the K-Intel box under a newer QEMU: (a) EPT
identity-DMA — a passed-through device DMA'ing through
identity-mapped EPT second-level tables; (b) a VT-d attach under
`intremap=1` — the `-device intel-iommu,intremap=on` arm with the
authored IRTE path.

**Carrier.** The K-Intel launch block with `-device
intel-iommu,intremap=on` on a QEMU new enough for the
dma-translation/intremap surface (probe `-device
intel-iommu,help` verbatim first — the probe output is part of the
leg's record); the EPT arm's identity map is the guest-physical
map verbatim.

**Verdict family.** `attach = Ok` + DMA lands through the identity
map + the IRTE/attach journal lines verbatim; a refusal, a fault,
or an absent QEMU surface is recorded verbatim — never coerced, and
the probe's own text is the named bound. The hardware half of this
subject is HWI-1/HWI-2 (the "and on hardware" legs).

**Gate.** Not run — gated on Intel silicon (nested-VMX KVM or
rented bare-metal; DQ-RM-6 owner: the user).

### KI-4 — the cross-CPU `vmclear` doorbell + the §9 teardown arm under VMX (roadmap-41.2 verbatim)

**Trigger.** On a multi-vCPU VMX run on the K-Intel box: teardown
of a vcpu whose `last_cpu` differs from the current CPU — R0_5
§9.6's remote-call case verbatim (the synchronous remote call
through the TLB-shootdown doorbell, request→ack; the direct
`vmclear` when `last_cpu == current`; never a per-`Vm` `vmxoff` —
the session-scoped EFER.SVME-set-for-lifetime ruling holds); plus
the live pause/teardown + detach legs (K-4's twin) and the §9.5
currency reads on the VMX arm (the VPID divergence — PG-41-1-14:
VPID is never captured — is a named cell, never a hidden one).

**Carrier.** `-smp ≥2` VMX guests on the K-Intel box driving the
§9 teardown path through the vcpu latch; the doorbell is the named
mechanism — today the cross-CPU path quarantines (the §7.4
review's named deferral), so the leg's *first* expected record is
the quarantine-keeps-object verdict verbatim.

**Verdict family.** The remote `vmclear` executes per §9.6 (the
doorbell request→ack journal + the teardown lands) or the recorded
quarantine-keeps-object verdict lands verbatim; `vmclear` failure
→ quarantine/leak-visibly, never panic (R0_5 §9.6 verbatim);
`last_cpu` currency reads verbatim after every arm.

**Gate.** Not run — gated on Intel silicon with multi-AP
(`-smp` ≥ 2 under nested-VMX, or bare-metal; DQ-RM-6 owner: the
user).

### KI-5 — the VMX run-gate typed refusal observed (the mechanism twin — census PG-41-1-2)

**Trigger.** On the K-Intel box (the hypervisor exposes `vmx`):
`SYS_VCPU_RUN` against a VMX-arm vcpu — the run arm's posture
observed on real VMX-capable silicon. This is the mechanism-level
twin the census maps for K-1's gate-posture leg: the AMD leg's
verdict is "the refusal must NOT fire under real NRIPS"; the Intel
arm is a refusal *by construction*, so the leg's verdict is the
refusal's own observation.

**Carrier.** The K-Intel boot (the vmx probe flags verified per
the gate block) + the vmm's run attempt verbatim — no carrier
machinery beyond the surviving vmm surface.

**Verdict family.** The typed refusal lands verbatim —
`"VMX vmlaunch is host-gated in A3"` → `SYS_ERR_VM_UNSUPPORTED`
— against real VMX-capable silicon. A different outcome (the arm
executing, an untyped error, a panic) is a finding recorded
verbatim. The refusal is the arm's honest shape today — the leg
proves the refusal is *typed and observed on the vendor's own
silicon*, never that the guest ran.

**Gate.** Not run — gated on Intel silicon (nested-VMX KVM or
rented bare-metal; DQ-RM-6 owner: the user).

### KI-6 — the exit-matrix traversal keyed to the 41.2 decode table (the mechanism twin — K-2's mirror)

**Trigger.** Under a VMX guest on the K-Intel box (once the arm
executes): the exit-matrix traversal — the K-2/A-29-1 shape under
VMX (the guest driving exits: CPUID/HLT/IO/RDMSR/WRMSR, the EPT
fault path, the shutdown path — the traversal the AMD column's
`Cpuid→Io→Msr→Msr→Npf→Halt` mirrors on the VMX alphabet).

**Carrier.** The K-Intel box + the VMX run arm + the 41.2 decode
contract (`vmx_exit_reason_to_vmexit` + `VmxExitRecord`) plugged
into `handle_vmexit` — the contract's named plug point (DQ-41-5);
the skeleton stays unwired until the carrier exists.

**Verdict family.** Each observed basic_reason decodes to the
census §4(h) expected map verbatim — CPUID 10→`Cpuid`, HLT 12→`Halt`,
IO 30→`Io` (the pinned qualification layout), RDMSR 31 / WRMSR
32→`Msr`, EPT_VIOLATION 48→`EptViolation` (incl. the access-bit →
`MemAccess` decode), reason 0 → the exception/NMI split on the
interruption-info word, 1→`ExternalInterrupt`, 2 (TRIPLE_FAULT)
→`Shutdown`, every unmapped/malformed reason → `Unknown{raw}`
carrying the full word — and the absent RO fields (0x4404 /
0x4406 / 0x640a — the PG-41-1-8/9 encodings) record `None`,
never fabricated. A mismatch against the 41.2 table is the leg's
finding verbatim; the expected table is the decode contract, never
re-derived at run time.

**Gate.** Not run — gated on Intel silicon (nested-VMX KVM or
rented bare-metal; DQ-RM-6 owner: the user) and on the VMX run arm
executing exits (PG-41-1-2 — this leg parks behind KI-1's arm).

### KI-7 — the I.3B re-attempt's Intel half (roadmap-41.4 verbatim — multi-AP KVM evidence)

**Trigger.** The standing I.3B HOLD's Intel-side re-attempt —
multi-AP KVM runtime evidence on the K-Intel box: the R0_10 §6
matrix's (d)-classified rows re-run under real KVM (XCPU-7 real
contention on the order as a whole; L-IRQ-1 real IRQ injection;
the multi-AP §9 teardown arcs) — the IOMMU_STATE host-gated line
verbatim: *"I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm)"*.

**Carrier.** `-smp` multi-vCPU KVM on vmx silicon — nested-VMX
or bare-metal; the fixture shape is the R0.2B R2 baseline's,
verbatim.

**Verdict family.** Each (d) row's verdict lands verbatim —
contention evidence or its absence recorded, never inferred; the
HOLD trails the evidence (reclassification only on landed runtime
evidence).

**Gate.** Not run — gated on Intel silicon with multi-AP
(`-smp` ≥ 2 under nested-VMX, or bare-metal; DQ-RM-6 owner: the
user).

## HW-AMD column — the r38-hw campaign promoted verbatim

`kernel/logs/r38-hw/NOTES.md`'s campaign — the provisioning flag
(P38-R6 verbatim), the named target, the honesty boundary, and legs
**38-HW-1..38-HW-4** — promoted verbatim below at head `6a7c5f7`
(the file of record stays `kernel/logs/r38-hw/NOTES.md`; its K-file
cross-references now name this file's roster where the legs live).
The RX 7600 Navi33 campaign box (Ryzen 5 7500F AM5, Windows/WSL2
dev env, boots removable media) and the `r37-hw` set stay
cross-referenced verbatim — nothing here is re-copied into a second
source of truth.

## The provisioning flag — P38-R6 binding, front and center

**The campaign box's single GPU is the owner's boot GPU.** The RX
7600 (Navi 33) drives the owner's console on the Ryzen 5 7500F AM5
box; a passthrough run against it strands that console. Per
P38-R6/DQ-38-6(a) — ratified: **no leg in this file ever plans a run
that takes the owner's display.** A real run needs one of:

- a **sacrificial dGPU** — a second PCIe display adapter the box
  owner is willing to lose to a buggy IOMMU table or a wedged guest
  (the honest subject for 38-HW-2..4's GPU legs; the kernel's
  candidate-discovery surface resolves whatever AMD display card is
  present — `kernel/src/pci/topology.rs`: `NAVI33_DEVICE_IDS` =
  {0x7480,0x7481,0x7483,0x7487,0x7489,0x7490,0x7491,0x7493},
  `discover_gpu_candidates`, `GpuConfidence::{ExactNavi33,
  AmdDisplayController,AssociatedFunction}` — a same-family or
  other AMD card is recorded by its own verbatim device-id, never
  claimed as Navi-33);
- a **USB-attached display adapter** — the display-plumbing
  substitute (not `amdgpu`'s subject; covers the monitor-output
  shape only, and only if the owner accepts the reduced class — the
  GPU claim legs still want a PCIe subject); or
- the **xHCI-only subset** — the companion half of "full GPU + xHCI"
  runs alone as a partial leg against the sacrificial xHCI function
  37-HW-1 already inventories (multiple onboard functions on AM5, or
  a cheap PCIe USB3 card), leaving the GPU legs recorded-not-run.

**This file records the question, never assumes the answer.** The
box owner decides at the bench; a leg that needs the GPU carries the
flag in its prerequisite chain verbatim.

## The named target — cross-referenced, never duplicated

The RX 7600 is `kernel/logs/r37-hw/NOTES.md`'s named subject — the
same campaign box (Ryzen 5 7500F AM5; dev environment Windows/WSL2,
so every bare-metal run boots removable media). Legs **37-HW-1..5**
are that campaign's: the logistics checklist (UEFI boot media,
console capture — no UART on consumer AM5 — firmware checklist with
IOMMU=Enabled / SVM=Enabled / boot-from-USB / the firmware version
recorded verbatim for the promote-exactly-what-ran policy), the
bare-metal boot + IVRS + `boot_selftest` leg, the AMD-Vi
DTE/IOTLB/IR legs, the `vmm`-LDD sacrificial-device passthrough leg
(xHCI: a USB stick enumerates in the guest), and the MSI-X-on-silicon
leg. **None of them is restated here** — where a leg below needs
one, the reference is by leg-id verbatim. This file adds only the
GPU-specific shape on top: the post-A-38-1 claim surface against a
VRAM-class BAR set, `amdgpu`'s expectations, the physical-monitor
plumbing, and the reset-behaviour policy.

## The honesty boundary

Every leg records legs, prerequisites, device asks, and
runner/verdict shape — **never a claimed result**. No silicon
evidence exists or is implied anywhere in this file; where a floor is
being established on TCG this phase — the 38.2 `ptgpu` milestone, in
flight at branch time — its marker family (`pt gpu …` / `pt inp …`)
is named as the emulated mechanism the silicon leg re-proves, and the
floor text is quoted verbatim when the milestone's logs exist, never
fabricated (P38-R4/R-LDD-9: emulated devices passed through are
mechanism tests; they say nothing about real silicon).

## Leg 38-HW-1 — the GPU provisioning delta (the P38-R6 question, recorded)

**HW-pending — the pre-flight leg; nothing here touches a device.**

The campaign's shared logistics are 37-HW-1's verbatim — media,
capture path, firmware checklist, the sacrificial ask's *classes*
(xHCI-function or spare-NVMe, never the boot disk, never the boot
GPU). Phase 38 adds the one delta that ask already excluded by name:
**the GPU itself**, per the provisioning flag above. The inventory
records the owner's answer when it exists — sacrificial dGPU /
USB-attached adapter / xHCI-only subset — and, where a substitute
card is provisioned, its verbatim device identity (the candidate-
discovery print `[GPU] AMD display candidate bdf=… vendor=…
device=… class=… confidence=…` is the kernel's own record —
`pci/topology.rs`; the card's ids and class land in the run log).

**Runner/verdict shape:** no runner — checklist + the provisioning
record. FAIL = no provisioned substitute the box can offer gets
recorded verbatim and the GPU legs hold; the xHCI-only subset stays
runnable on 37-HW-1's inventory regardless.

## Leg 38-HW-2 — the GPU claim surface on real silicon (the post-A-38-1 arc's twin)

**HW-pending — the campaign's mechanism leg.** The provisioned GPU's
real BAR set claimed by `vmm`, DDENV-corroborated, cfg-shadowed,
BAR-mirrored into the guest NPT, DMA-domain-minted, attached — the
same arc the TCG `ptgpu` milestone establishes on the emulated
`virtio-gpu-pci` + `virtio-keyboard-pci`/`virtio-tablet-pci` set
(38.2 — **in flight at branch time**; the marker family is `pt gpu
…` for the GPU and `pt inp …` for the input pair, per plan row
38.2). R-LDD-9's class honesty is intact: the emulated run proves
the mechanism; this leg is the mechanism against a real device.

**Prerequisite chain — re-pointed at landed mechanisms:**

- **The claim arc post-A-38-1** — `kernel/src/cap/space.rs` (:2846–
  2895) enumerates a declared window's chunks via
  `ddenv::iomem_chunk_size_bits`: one `ClaimSlot::IoMem` per maximal
  admitted aligned chunk, `size_bits ∈ {12,21,30}` (4 KiB / 2 MiB /
  1 GiB) only — a 256 MiB 2 MiB-aligned window mints **128 × 2 MiB
  caps**, never a `size_bits=28` object (the plan's stale sketch,
  superseded and pinned); `MAX_CLAIM_IOMEM_MINTS`=192 is the plan
  bound, sized for the 256 MiB `max_hostmem` claim (128) + ROM slack
  (64); `MAX_DEVICE_BINDINGS`=256 covers 192 mints + irq + dma +
  handle + anchor. Small windows mint per-page byte-identical — the
  e1000/vblk streams are the non-regression floor (P38-R3). A
  Navi33 BAR set that exceeds the bound refuses `ClaimError::Failed`
  typed — a recorded verdict, never an edge.
- **DDENV v2** — `shared/src/ddenv.rs` `DDENV_VERSION`=2: occupancy
  is one cap slot per **chunk** (`DdenvMmio.chunk_count`,
  `device_window_len` sums chunks — the same
  `window_chunk_count` enumerator the claim mint uses, so the span
  cannot diverge from the mint); v1 readers refuse by version
  compare, fail-closed. The silicon DDENV carries the GPU's real
  probe records, the ROM row included.
- **The ROM window** — the `0x30` probe joined the 33.3 arm/read/
  restore leg at 38.1 (`PCI_ROM_BAR_OFFSET=0x30`,
  `ROM_BAR_INDEX`=6; the armed write is `0xFFFF_FFFE` — all-ones
  with the decode-enable bit held **CLEAR**, so a transient
  ROM-decode never aliases a live window; originals restored
  verbatim; `BarAbsent`/`BarUnsized`/`BarUnaligned` typed). A
  Navi33 card's option ROM authors a window the claim mints and the
  mirror maps UC — the guest reads real VBIOS bytes.
- **The PS-bit leaf path** — `svm.rs`/`vmx.rs` large leaves (PD PS
  = 2 MiB, PDPTE PS = 1 GiB): `gmem_map_iomem` maps whole objects at
  their granule; **both** gpa and phys must leaf-align, else typed
  `InvalidGpa` with nothing committed; `GmemMapping.granule_bits`
  records the leaf shape; unmap does leaf-granular surgery
  (whole/head/tail/interior-split — a 4 KiB unmap cannot tear a
  leaf); translate walks every level. TCG proves the machinery
  structurally; the guest-visible half under live traffic is
  **38-K-4** (`kernel/logs/r38-k/NOTES.md`).
- **The pt surface** — the `vmm_smoke/src/pt/` model chain the
  `ptgpu` arc drives: the 256 B cfg shadow (authored
  MSI(`0x05`)/MSI-X(`0x11`) caps, Mem64 BARs, the ROM-BAR row the
  38.2 lane adds, curated-BAR excision) → `barmirror` at the
  guest-programmed GPA → DMA-domain mint + `attach=Ok` through the
  landed release/drain chain (34.3/35.3's mechanism verbatim; on the
  AMD box the attach arm first needs 37-HW-3's per-device DTE leg —
  the AmdVi backend's bookkeeping `Ok(())` arm is F-15-2's recorded
  gap) → MSI-X bind/program/arm → detach → teardown + gen-2
  re-claim.
- **The MSI-X legs** — `SYS_INTERRUPT_MSI_BIND` (row 77, per-vector
  lazy mint + authored remappable IRTE against the device's real
  sid) + the bounded `SYS_DEVICE_CFG` msix-mc write
  (`MSIX_MC_DOOR_MASK=0xC000_0000`, row 75's bounded extension) for
  the GPU's table — or the INTx authored-trigger path (A-36-3:
  MADT ISO → `rte=authored(dest=,level=,low=)`) on the GSI the box's
  tables author. The **delivery** half through the GPU's table is
  38-K-3's leg; the arm reaches silicon shape and is recorded
  verbatim either way (the 36.7 arm/delivery convention).

**Runner/verdict shape:** the campaign runner — the r38-k build
block verbatim on the bare-metal box with the provisioned GPU
claimed (record-id convention: PCI-BDF packed `dev<<11`, per
`init/src/loader.rs`; the BDF is whatever the box's topology
authors — never hard-coded). PASS = the full arc lands on the real
BAR set — claim (chunk-minted caps, occupancy corroborated) →
shadow → mirror at guest GPA (PS leaves where both ends align) →
domain → `attach=Ok` → MSI-X arm → detach → re-claim — each gate's
verdict recorded verbatim. A `ClaimError::Failed`, an `InvalidGpa`,
a refused attach, or a half-chain is recorded verbatim, never
promoted; the TCG floor text rides the 38.2 milestone's logs when
they exist — quoted, never fabricated.

## Leg 38-HW-3 — `amdgpu` in the guest + the physical monitor + the xHCI companion (the roadmap's literal)

**HW-pending — the user-visible leg.** The provisioned GPU passed
through to the Linux guest; stock `amdgpu` binds it; display output
reaches the physical monitor the card drives. The **xHCI companion
half** — the roadmap's "full GPU + xHCI" pairing — rides the same
leg per the plan (P38-R6's text: "the xHCI companion half rides the
same leg"): the sacrificial xHCI function from 37-HW-1's inventory
passed through on the same boot, a USB device enumerating inside the
guest per 37-HW-4's verbatim success signal.

**Prerequisite chain — re-pointed at landed mechanisms:**

- **The LDD** — ARCH-DECISION-3's single LDD (R-LDD-8): the GPU +
  xHCI claims land in the same `vmm` domain; the guest is the
  `tools/linux-guest` image (38.6 authors the recipe —
  DQ-38-5(a): Buildroot; its host-side build is
  evidence-of-recipe, the boot is K — **38-K-2**).
- **`amdgpu`'s wire needs** — the stock driver's probe reads the
  real cfg dword0 through the shadow (the `0x1002:0x74..` Navi33 id
  verbatim), walks the authored cap chain (MSI-X leading where the
  card carries it — the m-36-2 MSI(`0x05`) dead-letter's
  re-disposition is pinned against this device's real cap set at
  38.8), programs the BARs at guest-chosen GPAs (the mirror installs
  PS leaves where both ends align — 38-HW-2), arms interrupts on
  whichever mode it selects (MSI-X via row 77's bound path; INTx via
  the authored RTE — recorded verbatim, never steered).
- **The VBIOS half** — `amdgpu` consumes the card's option ROM; the
  authored ROM window serves the real bytes UC (the `0x30` probe
  leg). Whether the box's card posts a readable ROM is recorded
  verbatim — a `BarAbsent`/`BarUnsized` verdict is a recorded
  observation, not an assumption.
- **The display plumbing** — display output on the physical monitor
  is the roadmap's own success signal and this leg's verbatim exit.
  The kernel authors nothing display-side (R-LDD-1: claimed/passed,
  never driven natively); VeridianOS's own UI surface stays the
  serial/`console` service and input/display are never exported back
  over vsock (R-LDD-6, the roadmap 38.4 doc row's verbatim
  substance — there is no native consumer).
- **The xHCI half's mechanism** — 37-HW-4's verbatim chain on the
  companion function: claim → attach → the guest's `xhci_hcd` probe
  → a USB stick enumerates. (BLK-CONF and the other conformance legs
  stay **out of scope this phase** — no sacrificial block device is
  provisioned; the roadmap's subject is GPU + xHCI verbatim.)

**Runner/verdict shape:** the campaign runner's bare-metal boot with
the provisioned GPU + the sacrificial xHCI claimed by the `vmm` LDD
and the Linux guest driving both. PASS = `amdgpu` probe+bind +
modeset + lit output on the physical monitor + the xHCI enumeration
signal, every step recorded verbatim (the `dmesg`/`lspci` lines, the
claim's door results, the attach journal). A wedged probe, a shadow
value the driver can't use, an `Npf` on the mirrored band, a missing
IRQ delivery, or a display that never lights is a finding — record
verbatim, promote nothing.

## Leg 38-HW-4 — the reset-behaviour policy + the policy-row honour (roadmap 38.3's proviso verbatim)

**HW-pending — the policy leg.** The roadmap's own proviso:
"HARDWARE_SUPPORT_POLICY Navi-33 policy row honoured (reset
behaviour: no FLR-less re-provision claims)". Two halves:

1. **The reset rule.** The RX 7600's reset surface is whatever the
   silicon provides — the kernel authors no FLR, and a GPU-class
   function may offer no reset the claim lifecycle can invoke.
   Teardown/re-provision of a claimed GPU therefore ends at the
   honest terminal the claim lifecycle already owns: detach →
   teardown → gen-2 re-claim *succeeds only where the device
   genuinely re-serves*; a wedged device is recorded
   `Failed`-needs-hardware-reset verbatim (the
   `UnsafeToEnable`/`HardwareTimeout` refusal class — the named T
   refusal standing since 35.3) — **never a claim that an FLR-less
   reset re-provisioned it.** The lifecycle record this leg rides is
   the landed chain verbatim: 35.3's drain (`[P35-DRAIN]` →
   `attach=Ok` → `[P35-QUIESCE]` → `detach=Ok`) and 37.2's
   faulted-terminal reclaim posture (`Quarantined` is not
   quiesceable — confirmed reclaims through the A-16-5 gate,
   unconfirmed wedges per DQ-37-3(a)); on the AMD box the DTE-side
   mechanics are 37-HW-3's prerequisites first.
2. **The policy-row honour.** No literal "Navi-33 policy row"
   exists in `docs/ring0/HARDWARE_SUPPORT_POLICY.md` — DQ-38-7's
   flag, dispositioned (a): 38.7's doc tail records what exists —
   the kernel's candidate-discovery policy surface
   (`pci/topology.rs`: `NAVI33_DEVICE_IDS`,
   `discover_gpu_candidates`, `GpuConfidence`; RING0_SCOPE flags it
   as machine-specific policy that must leave the kernel —
   Phase-39/R0.11 territory, never silently folded here) plus this
   reset rule. The promote-exactly-what-ran convention stands
   verbatim (one board, one firmware version, one device — 37.6's
   shape): nothing ran → the row records the run-ready posture, not
   a tier claim.

**Runner/verdict shape:** rides 38-HW-2/38-HW-3's boot — the
teardown/re-claim leg closes it. PASS = the lifecycle verdicts land
verbatim and every reset claim carries the silicon's real reset
surface; any "re-provisioned" outcome without a real reset is a
finding — record verbatim.

## The legs the K file carries for the same boot

- **38-K-3 — MSI-X delivery through the GPU's table on real
  silicon** (`kernel/logs/r38-k/NOTES.md`) — the delivery half of
  this file's arm legs; 36-K2's verbatim leg on the new device
  class (the TCG arm is recorded; delivery was never observed even
  on e1000/vblk). On the AMD box the IR side still waits on
  37-HW-3's IR sub-leg (`IntRemapEn` absent from
  `encode_control_enable` — F-15-9); the §5.1 absent-IR refusal is
  the verbatim floor until then.
- **38-K-4 — the 2 MiB/1 GiB PS-bit leaf path under a running
  guest** — the guest-visible half of 38-HW-2's mirror installs:
  TCG proves install/walk/translate structurally; a guest's live
  traffic through a PS leaf is K.
- The shared guest legs — the guest boot itself (38-K-1's
  `virtio_gpu`/`virtio_input` → framebuffer console is the
  emulated-substrate form of 38-HW-3's silicon leg; 38-K-2's
  apps-layer boot is the image it loads) — live in r38-k verbatim.

## Carries this file absorbs (verbatim from PLAN-PHASE38's carries table)

- The roadmap's Phase-38 hardware leg → **38-HW-1..4** verbatim;
  HW-parked run-ready, cross-referenced to `r37-hw`'s campaign (the
  RX 7600 is its named subject), the single-boot-GPU provisioning
  flag recorded per P38-R6 — the TCG milestone is the mechanism
  half, recorded not conflated.
- MSI delivery on real silicon → 36-K2/37-HW-5 carries verbatim;
  the GPU's table is 38-K-3 — cross-referenced, never duplicated.
- F-15 — the AMD-Vi backend gaps (blocked-DTE `Ok(())`, no
  event-log drain, no `IntRemapEn`; `amd_vi.rs` targets the QEMU
  10.x model) — the campaign's substance unchanged; the emulated
  intel-iommu backend is the TCG venue, never a silicon answer.
- The `s5.1-ir` gate (`IR_TABLE_MAX_SID` widening) → the campaign
  decides whether IR space ever exceeds sid space; unchanged.
- F-22-12 (`DmarHwSmoke`) / F-22-1 (`SIGHW`) → the campaign's honest
  venue, unchanged.
- The m-36-2 MSI(`0x05`) dead letter → re-dispositioned at 38.8
  against the GPU's real cap set (MSI + MSI-X both present on a
  GPU-class device); the legs here ride the authored MSI-X path
  unless a leg proves otherwise.
- The roadmap's out-of-scope rows carry verbatim: GPU sharing
  between guests; native rendering of any kind; audio (deferred
  until a device exists).

## HW-Intel column — the named half (roadmap-41.1's hardware legs)

The HW-Intel column names the roadmap's 41.1 hardware halves — the
two legs the roadmap binds to Intel hardware. Each carries trigger +
carrier + verdict family + the gate verbatim. Nothing in this
column is evidence.

### HWI-1 — EPT identity-DMA on real Intel silicon (the roadmap's 41.1 "on hardware" half)

**Trigger.** EPT identity-DMA on a real Intel machine — a
passed-through device DMA'ing through identity-mapped EPT
second-level tables on bare-metal VT-x/EPT silicon (the roadmap's
"EPT identity-DMA ... and on hardware" verbatim).

**Carrier.** Rented bare-metal Intel (the nested-VMX carrier cannot
substitute for the "on hardware" cell — the matrix's HW-Intel column
is silicon-class, not KVM-class); the guest + device-attach shape
is KI-3's, carried onto the real box.

**Verdict family.** DMA lands through the identity-mapped EPT on
real silicon — the attach journal + the DMA verdicts verbatim; a
fault or refusal is recorded verbatim, never coerced.

**Gate.** Not run — gated on Intel silicon (rented bare-metal —
nested-VMX does not produce the HW column; logistics owner = the
user, DQ-RM-6).

### HWI-2 — VT-d attach `intremap=1` on real VT-d silicon (the roadmap's 41.1 "on hardware" half)

**Trigger.** A VT-d attach with `intremap=1` on real Intel VT-d
hardware — the authored IRTE path (36-K3's subject) executed against
real remapping silicon, plus the §5.1 absent-IR refusal read on
real silicon if the box's IR support is absent.

**Carrier.** The rented bare-metal Intel box's VT-d surface — the
attach + IRTE authoring machinery verbatim; the IRTE leg is
36-K3's twin.

**Verdict family.** `attach = Ok` + the IRTE authored and honored
(or the §5.1 verbatim refusal where the box lacks IR) — the
journal lines verbatim; a fault is recorded, never coerced.

**Gate.** Not run — gated on Intel silicon (rented bare-metal;
logistics owner = the user, DQ-RM-6).

## Carries re-affirmed at 41.4

- The r39-k file of record (`kernel/logs/r39-k/NOTES.md`) is
  unchanged; this file's AMD column is its verbatim promotion under
  the two-column shape — the disposition table and the K-only bound
  are the carried record, re-read against the matrix's vendor
  columns.
- The r38-hw file of record (`kernel/logs/r38-hw/NOTES.md`) is
  unchanged; HW-AMD is its verbatim promotion.
- **31-K1..31-K6** stay recorded closed-as-moot verbatim — the
  DQ-39-9(a) verdicts are never re-litigated, never re-parked
  (P41-R5).
- No-vendor-twin records verbatim: **K-3** (PG-41-1-10), **K-36-1**,
  **K-36-2** (PG-41-1-15) — named, never invented.
- The I.3B HOLD stands: both vendors' re-attempts are K-parked
  verbatim (I.3B-AMD + KI-7); the HOLD's verdict trails landed
  evidence and is never the leg's assumption.
- For **41.5** (the published matrix + `HARDWARE_SUPPORT_POLICY`
  rows): this file is the silicon-columns artifact — every Tier row
  is written from this roster only; no Tier 1 claim without both
  vendors on HW (today zero HW evidence exists anywhere — every
  silicon cell is "not run — gated on X" verbatim); the Intel
  column's H placeholder never claims the column (P41-R3). The
  roster table is the machine-readable leg list; the cell map reads
  KI-5's floor as "typed refusal observed" pending silicon.
- The phase never holds open waiting on a box (P41-R1): K/HW
  legs pending never block close — the matrix's unpromoted columns
  are its content, not its defect (P41-R8).
